//! Building a prompt for one NPC reply, inside a fixed token budget.
//!
//! A prompt holds a persona card (about 100 tokens), the scene (about 50),
//! up to eight facts the NPC actually knows (about 250), a summary of past
//! talks with the player (about 80), the rules for the reply, the last few
//! lines of the conversation and the player's message. [`build`] trims it
//! until the estimate is under [`MAX_TOKENS`].

use serde::Serialize;

use super::chat::{Conversation, Kind};
use super::facts::{knowledge, Fact, Knows, Scope, Topic};
use super::{club_of, name, relations, role_text, Who};
use crate::career::Career;
use crate::model::{Id, World};

crate::knobs! {
    KNOBS in "prompt", group "ai", section "Prompt size";
    /// Upper context budget for one NPC reply, in tokens (scaled down automatically for smaller local context windows).
    pub MAX_TOKENS: u32 = 6000 => [600, 8000];
    /// Most facts the person is reminded of in one reply.
    MAX_FACTS: usize = 12;
    /// Longest line from the manager sent to the model, in characters.
    MAX_USER_CHARS: usize = 400;
    /// Longest earlier line of the chat sent to the model, in characters.
    MAX_TURN_CHARS: usize = 220;
    /// Earlier lines of the chat sent with each reply (oldest dropped first when over budget).
    HISTORY_TURNS: usize = 10 => [2, 30];
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Prompt {
    pub system: String,
    /// Earlier lines, oldest first: (from the player, text).
    pub history: Vec<(bool, String)>,
    pub user: String,
    /// Estimated tokens for the whole prompt.
    pub tokens: u32,
    /// Use the stronger model profile (press, contract talks).
    pub big: bool,
}

/// A conservative token estimate aligned with `fsw_ai::fit::estimate`:
/// accounts for structured JSON punctuation and non-ASCII characters.
pub fn estimate(text: &str) -> u32 {
    let mut chars = 0u32;
    let mut dense = 0u32;
    for c in text.chars() {
        chars += 1;
        if !c.is_ascii() || matches!(c, '{' | '}' | '[' | ']' | '"' | ':' | ',') {
            dense += 1;
        }
    }
    let words = text.split_whitespace().count() as f64;
    let eff_chars = f64::from(chars) + 0.5 * f64::from(dense);
    (eff_chars / 3.5).max(words * 1.33).ceil() as u32
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut s: String = text.chars().take(max).collect();
    if let Some(i) = s.rfind(' ') {
        s.truncate(i);
    }
    s.push('…');
    s
}

/// The person's character traits, if they have a record.
pub fn personality(world: &World, who: Who) -> Option<&crate::model::Personality> {
    match who {
        Who::Player(i) => world.player(i).map(|x| &x.hidden.personality),
        Who::Staff(i) => world.staff.iter().find(|x| x.id == i).map(|x| &x.personality),
        Who::Owner(i) => world.owner(i).map(|x| &x.personality),
        Who::Agent(i) => world.agents.iter().find(|x| x.id == i).map(|x| &x.personality),
        Who::Journalist(i) => world.journalists.iter().find(|x| x.id == i).map(|x| &x.personality),
        Who::Referee(i) => world.referees.iter().find(|x| x.id == i).map(|x| &x.personality),
        Who::Guardian(i) => world.player(i).map(|x| &x.hidden.personality),
        Who::User => None,
    }
}

/// Up to four words for how someone comes across: up to two role-specific ones,
/// then their most marked personality traits (so staff coaching attributes never
/// crowd out core character traits like honest/ambitious).
fn trait_words(world: &World, who: Who) -> Vec<&'static str> {
    let mut words: Vec<&'static str> = role_words(world, who).into_iter().take(2).collect();
    if let Some(p) = personality(world, who) {
        let mut marked: Vec<(&str, u8)> = crate::model::Personality::NAMES.iter().map(|n| (*n, p.get(n).unwrap_or(0))).filter(|(_, v)| *v > 0).collect();
        marked.sort_by_key(|(n, v)| (std::cmp::Reverse((i32::from(*v) - 50).abs()), *n));
        for (n, v) in marked.into_iter().filter(|(_, v)| (i32::from(*v) - 50).abs() >= 20) {
            let w = crate::attrs::trait_word(n, v >= 50);
            if words.len() >= 4 {
                break;
            }
            if !w.is_empty() && !words.contains(&w) {
                words.push(w);
            }
        }
    }
    words
}

fn role_words(world: &World, who: Who) -> Vec<&'static str> {
    let hi = |v: u8, w: &'static str| if v >= 70 { Some(w) } else { None };
    let lo = |v: u8, w: &'static str| if v <= 30 { Some(w) } else { None };
    match who {
        Who::Player(i) => world
            .player(i)
            .map(|p| {
                let h = &p.hidden;
                [
                    lo(h.personality.temperament, "hot-headed"),
                    hi(h.personality.temperament, "calm"),
                    hi(h.personality.professionalism, "very professional"),
                    lo(h.personality.professionalism, "casual about training"),
                    hi(h.personality.ambition, "ambitious"),
                    lo(h.personality.ambition, "content"),
                    hi(h.personality.loyalty, "loyal"),
                    lo(h.personality.loyalty, "mercenary"),
                ]
                .into_iter()
                .flatten()
                .take(3)
                .collect()
            })
            .unwrap_or_default(),
        Who::Agent(i) => world
            .agents
            .iter()
            .find(|a| a.id == i)
            .map(|a| {
                [
                    hi(a.greed, "greedy"),
                    lo(a.personality.honesty, "slippery"),
                    hi(a.personality.honesty, "straight-talking"),
                    hi(a.negotiation, "a hard negotiator"),
                    lo(a.negotiation, "eager to close"),
                ]
                .into_iter()
                .flatten()
                .take(3)
                .collect()
            })
            .unwrap_or_default(),
        Who::Journalist(i) => world
            .journalists
            .iter()
            .find(|j| j.id == i)
            .map(|j| {
                let tabloid = world.media_outlets.iter().find(|o| o.id == j.outlet_id).map(|o| o.sensationalism >= 60).unwrap_or(false);
                [Some(if tabloid { "after a headline" } else { "measured" }), hi(j.credibility, "respected"), hi(j.contacts, "well connected")]
                    .into_iter()
                    .flatten()
                    .collect()
            })
            .unwrap_or_default(),
        Who::Owner(i) => world
            .owner(i)
            .map(|o| {
                [hi(o.personality.ambition, "ambitious"), lo(o.personality.patience, "impatient"), hi(o.personality.patience, "patient")]
                    .into_iter()
                    .flatten()
                    .collect()
            })
            .unwrap_or_default(),
        Who::Staff(i) => world
            .staff
            .iter()
            .find(|s| s.id == i)
            .map(|s| {
                let a = &s.attributes;
                [
                    hi(a.man_management, "good with people"),
                    lo(a.man_management, "blunt with players"),
                    hi(a.tactical, "tactically sharp"),
                    lo(a.tactical, "basic on tactics"),
                    hi(a.set_pieces, "a dead-ball specialist"),
                    hi(a.analysing_data, "data-minded"),
                    hi(a.judging_ability, "a keen judge of a player"),
                    lo(a.judging_ability, "sometimes wide of the mark judging players"),
                    hi(a.coaching, "a strong training-ground coach"),
                    hi(a.discipline, "strict"),
                ]
                .into_iter()
                .flatten()
                .collect()
            })
            .unwrap_or_default(),
        Who::Guardian(_) => vec!["protective", "focused on their child's development and welfare"],
        _ => vec![],
    }
}

fn person_line(world: &World, who: Who) -> Option<(String, u32, String)> {
    if let Who::Guardian(i) = who {
        let p = world.player(i)?;
        let title = if i % 2 == 0 { "Mr." } else { "Mrs." };
        let nation = world.nations.iter().find(|n| n.code == p.person.nationality).map(|n| n.name.clone()).unwrap_or_else(|| p.person.nationality.clone());
        return Some((format!("{title} {}", p.person.last_name), world.age(&p.person) + 27, nation));
    }
    let p = match who {
        Who::Player(i) => world.player(i).map(|x| &x.person),
        Who::Staff(i) => world.staff.iter().find(|x| x.id == i).map(|x| &x.person),
        Who::Owner(i) => world.owner(i).map(|x| &x.person),
        Who::Agent(i) => world.agents.iter().find(|x| x.id == i).map(|x| &x.person),
        Who::Journalist(i) => world.journalists.iter().find(|x| x.id == i).map(|x| &x.person),
        Who::Referee(i) => world.referees.iter().find(|x| x.id == i).map(|x| &x.person),
        Who::User | Who::Guardian(_) => None,
    }?;
    let nation = world.nations.iter().find(|n| n.code == p.nationality).map(|n| n.name.clone()).unwrap_or_else(|| p.nationality.clone());
    Some((p.full_name(), world.age(p), nation))
}

fn feeling(r: relations::Rel) -> &'static str {
    match (r.trust, r.rivalry) {
        (_, 40..) => "you see them as a rival",
        (40.., _) => "you trust them",
        (15..=39, _) => "you get on with them",
        (-14..=14, _) => "you are neutral about them",
        (-39..=-15, _) => "you are wary of them",
        _ => "you distrust them",
    }
}

fn with_article(s: &str) -> String {
    if s.starts_with("the ") || s.starts_with("owner") {
        return s.to_string();
    }
    let vowel = s.chars().next().is_some_and(|c| "aeiou".contains(c));
    format!("{} {s}", if vowel { "an" } else { "a" })
}

/// Behavioural pushback cues matching the personality tells surfaced in the UI
/// (`quick::build_standing`), so small local LLMs react in character across
/// players, staff, owners, and agents instead of nodding along flatly.
fn trait_behavior_cues(world: &World, who: Who) -> String {
    let Some(h) = personality(world, who) else { return String::new() };
    let mut cues: Vec<&'static str> = Vec::new();
    if h.professionalism > 0 && h.professionalism <= 32 {
        cues.push("You have a casual streak and hate heavy lectures or rigid micromanagement: if lectured sternly, bristle, push back, or get defensive — do NOT fold meekly with 'Understood, sir', set tone \"annoyed\" or \"angry\", and lower morale/patience.");
    }
    if h.loyalty > 0 && h.loyalty <= 32 {
        cues.push("You are self-interested: team-first speeches leave you cold, and you put your own game first.");
    }
    if h.temperament > 0 && h.temperament <= 35 {
        cues.push("You have a fiery temperament: blunt criticism stings and makes you answer back sharply (use tone \"annoyed\" or \"angry\").");
    }
    if h.controversy >= 68 {
        cues.push("You are outspoken and say what you really think rather than placating authority.");
    }
    if h.honesty >= 72 {
        cues.push("You are a straight-talker who hates evasion, vague cliches, or empty spin: if the manager feeds you hollow platitudes (like 'one game at a time'), call it out bluntly rather than nodding along.");
    }
    if h.ambition >= 75 {
        cues.push("You are highly ambitious: concrete big club targets fire you up, while cautious or unambitious talk leaves you unimpressed.");
    }
    if cues.is_empty() {
        String::new()
    } else {
        format!(" Character stance: {}", cues.join(" "))
    }
}

/// About 100 tokens describing who is speaking.
pub fn persona(world: &World, career: &Career, who: Who) -> String {
    persona_for_conv(world, career, who, &[])
}

/// Immutable identity block for `who` (name, role, traits, speech style, fixed
/// voice card, character stance, language). Placed in the static prompt prefix
/// so local LLM KV-cache prefix reuse survives across turns.
fn persona_static(world: &World, career: &Career, who: Who) -> String {
    let Some((n, age, nation)) = person_line(world, who) else { return "You are a member of the football club.".into() };
    let mut s = format!("You are {n} ({age}, from {nation}), {}.", with_article(&role_text(world, career, who)));
    let traits = trait_words(world, who);
    if !traits.is_empty() {
        s.push_str(&format!(" You are {}.", traits.join(", ")));
    }
    let style = match who {
        Who::Player(_) if age <= 21 => "casually, in short sentences",
        Who::Player(_) => "plainly, like a footballer",
        Who::Agent(_) => "smoothly and commercially",
        Who::Journalist(_) => "briskly, asking pointed questions",
        Who::Owner(_) => "like a businessman",
        Who::Guardian(_) => "thoughtfully and protectively, like a parent looking out for their son",
        _ => "plainly",
    };
    s.push_str(&format!(" You speak {style}."));
    s.push(' ');
    s.push_str(&super::voice::line(&super::voice::of(world, career, who)));
    let stance = trait_behavior_cues(world, who);
    if !stance.is_empty() {
        s.push_str(&stance);
    }
    let lang = super::shared_language_clarity(world, career, who);
    match lang.status {
        "limited" => {
            s.push_str(&format!(
                " Language note: your {} is still limited ({}% fluency) — speak in shorter, slightly broken sentences and occasionally search for a word.",
                lang.language, lang.fluency
            ));
        }
        "barrier" => {
            if let Some(tr) = &lang.translator {
                s.push_str(&format!(
                    " Language note: you barely speak {} ({}% fluency), so {} is translating for you in this conversation.",
                    lang.language, lang.fluency, tr
                ));
            } else {
                s.push_str(&format!(
                    " Language note: you speak almost no {} ({}% fluency) and there is no translator here — struggle visibly to understand and reply in very broken phrases or ask them to repeat slowly.",
                    lang.language, lang.fluency
                ));
            }
        }
        _ => {}
    }
    s
}

/// Turn-dynamic persona lines (live mood, trust, complaints, and catchphrase
/// suppression once used) kept below the static prefix for KV-cache reuse.
fn persona_dynamic(world: &World, career: &Career, who: Who, earlier_lines: &[&str]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let v = super::voice::of(world, career, who);
    if super::voice::habit_already_used(v.habit, earlier_lines) {
        parts.push("Voice note: do NOT reuse your verbal catchphrase again in this conversation.".into());
    }
    if let Who::Player(i) = who {
        if club_of(world, career, who) == Some(career.club_id) {
            parts.push(format!("Right now you are {}.", super::events::mood_word(career.talk.mood(i))));
            if let Some(b) = crate::career::dynamics::briefing(world, career, i) {
                parts.push(format!("In the squad you are {b}."));
            }
            if let Some(c) = crate::career::extra::tactics_plus::complaints::persona_line(world, career, i) {
                parts.push(c);
            }
        }
        let trust = relations::get(world, career, who, Who::User).trust;
        if let Some(st) = crate::career::pds::view::own_line(world, career, i) {
            if trust >= crate::pds::tuning::reveal::CHAT_PRIVATE_TRUST() as i8 {
                parts.push(format!("Lately: {}; you may mention it if it comes up.", st.chars().take(180).collect::<String>()));
            } else if let Some(k) = crate::career::pds::view::known_line(world, career, i) {
                parts.push(format!("Lately (and they know it): {k}."));
            }
        }
    }
    let rel = relations::get(world, career, who, Who::User);
    parts.push(format!("You are talking to {}; {}.", super::user_title(world, career), feeling(rel)));
    parts.join(" ")
}

/// Like [`persona`], suppressing quoted verbal catchphrases once the speaker
/// has already used them in earlier lines of the same conversation.
pub fn persona_for_conv(world: &World, career: &Career, who: Who, earlier_lines: &[&str]) -> String {
    let mut s = persona_static(world, career, who);
    let dyn_part = persona_dynamic(world, career, who, earlier_lines);
    if !dyn_part.is_empty() {
        s.push(' ');
        s.push_str(&dyn_part);
    }
    s
}

/// About 50 tokens: who, where and why.
fn scene(world: &World, career: &Career, conv: &Conversation, brief_focus: super::role_brief::BriefFocus) -> String {
    let date = super::date_with_weekday(career.date);
    let clock = crate::career::agenda::clock(super::whereabouts::current_minute(career));
    let user_club = world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("the club");
    let face_to_face = conv.method == super::comms::Method::FaceToFace;
    let append_now = |s: &mut String, who: Who, include_match: bool| {
        let now_note = super::whereabouts::describe_for_conv(world, career, who, conv.place, face_to_face);
        s.push(' ');
        s.push_str(&now_note);
        if include_match {
            if let Some(m) = super::relative_match_line(world, career) {
                s.push(' ');
                s.push_str(&m);
            }
        }
    };
    match conv.kind {
        Kind::Press { fixture } => {
            let about = fixture.and_then(|f| career.fixture(f)).map(|f| {
                let opp = if f.home == career.club_id { f.away } else { f.home };
                let opp_name = world.club(opp).map(|c| c.name.as_str()).unwrap_or("them");
                if f.result.is_some() {
                    format!(" after the game against {opp_name}")
                } else {
                    format!(" ahead of the game against {opp_name}")
                }
            });
            let mut s = format!("Scene: a press conference on {date} at {clock}{}. You ask the manager questions for your story.", about.unwrap_or_default());
            if let Some(m) = super::relative_match_line(world, career) {
                s.push(' ');
                s.push_str(&m);
            }
            s
        }
        Kind::Agent { player } => {
            let p_obj = world.player(player);
            let p = p_obj.map(|p| p.person.full_name()).unwrap_or_default();
            let ours = p_obj.is_some_and(|x| x.club_id == Some(career.club_id) && x.loan.is_none());
            let deal = career.market.deals.iter().find(|d| d.player_id == player && d.to == career.club_id && d.open());
            let fit_note = if !ours {
                p_obj
                    .and_then(|po| crate::career::market::tac1_role_fit_for_club(world, career, po))
                    .map(|f| {
                        format!(
                            " Tactically, in {user_club}'s {} he projects as {} ({}% fit{}).",
                            f.formation,
                            f.best_role,
                            f.fit_score,
                            if f.dislikes_role { ", a role he dislikes" } else { "" }
                        )
                    })
                    .unwrap_or_default()
            } else {
                String::new()
            };
            if deal.is_some() {
                format!("Scene: a phone call on {date} ({clock}) about personal terms for a move for your client {p}. Welcome formal contract terms on the table.{fit_note}")
            } else if ours {
                format!("Scene: a phone call on {date} ({clock}) about a new contract or future plans for your client {p}. Welcome genuine pay-rise or contract interest and ask for formal terms on the table.")
            } else {
                let their_club = p_obj.and_then(|x| x.club_id).and_then(|c| world.club(c)).map(|c| c.name.as_str()).unwrap_or("his current club");
                format!("Scene: a phone call on {date} ({clock}) — an exploratory recruitment enquiry from {user_club} about your client {p} (currently under contract at {their_club}).{fit_note} Discuss his interest and what role would tempt him; remind them {user_club} must submit a transfer bid to {their_club} before personal terms can open. If the manager promises to submit a bid, set changes.promise to \"make_bid\".")
            }
        }
        Kind::ClubRep { player, club } => {
            let p_obj = world.player(player);
            let pname = p_obj.map(|p| p.person.full_name()).unwrap_or_else(|| "the player".into());
            let rep_club = world.club(club).map(|c| c.name.as_str()).unwrap_or("your club");
            let ours = p_obj.is_some_and(|x| x.club_id == Some(career.club_id));
            let live = career
                .market
                .deals
                .iter()
                .find(|d| d.player_id == player && d.open() && (d.from == Some(club) || d.to == club));
            if ours {
                let bid_info = live
                    .map(|d| format!(" Your club has an active bid of £{} on the table ({:?}).", d.offer.fee, d.stage))
                    .unwrap_or_default();
                format!(
                    "Scene: a club-to-club transfer call on {date} ({clock}). You represent {rep_club}, who want to sign {pname} from {user_club}.{bid_info} Negotiate firmly but professionally; if you propose concrete revised terms, include changes.suggest_offer."
                )
            } else {
                let asking = p_obj.map(|po| crate::career::market::asking_price(world, career, po)).unwrap_or(0);
                let clause = p_obj
                    .and_then(|po| po.contract.as_ref().and_then(|c| c.release_clause))
                    .map(|rc| format!(" Release clause: £{rc}."))
                    .unwrap_or_default();
                let deal_info = live
                    .map(|d| {
                        let c_txt = d.counter.as_ref().map(|c| format!(", your counter is £{}", c.fee)).unwrap_or_default();
                        format!(" Live talks: their bid £{} ({:?}{c_txt}).", d.offer.fee, d.stage)
                    })
                    .unwrap_or_default();
                let adj = career.talk.fee_adj(player);
                let adj_txt = if adj > 0 {
                    format!(" You are still annoyed by recent bad faith / tapping-up (+{adj}% stance).")
                } else if adj < 0 {
                    format!(" You have already softened slightly ({adj}%).")
                } else {
                    String::new()
                };
                format!(
                    "Scene: a club-to-club transfer phone call on {date} ({clock}). You represent {rep_club} regarding {user_club}'s interest in {pname}. Current valuation is around £{asking}.{clause}{deal_info}{adj_txt} Protect {rep_club}'s interests: discuss structure (upfront cash, 2-3 yearly instalments, sell-on %, or loans). If persuaded by fair structure, soften changes.asking_price (-1 to -4) and optionally propose concrete numbers in changes.suggest_offer so they can load them into the Offer Form. If insulted by an unrealistic lowball, harden changes.asking_price (+1 to +4)."
                )
            }
        }
        Kind::Player { player } => {
            let p_obj = world.player(player);
            let ours = p_obj.is_some_and(|x| x.club_id == Some(career.club_id));
            if ours {
                let mut s = format!("Scene: {} on {date}{}.", setting(conv, "a one-to-one chat"), about(conv));
                append_now(&mut s, conv.with, true);
                if conv.method == super::comms::Method::Phone {
                    s.push_str(" If the manager asks you to come to their office or training ground and you are available, agree and set changes.summon to \"office\" or \"training_ground\".");
                }
                s
            } else {
                let legal = super::chat::external_approach_legal(world, career, player);
                let fit_note = p_obj
                    .and_then(|po| crate::career::market::tac1_role_fit_for_club(world, career, po))
                    .map(|f| {
                        format!(
                            " In {user_club}'s {} shape your best tactical role is {} ({}% fit{}).",
                            f.formation,
                            f.best_role,
                            f.fit_score,
                            if f.dislikes_role { ", though you dislike playing that role" } else { "" }
                        )
                    })
                    .unwrap_or_default();
                if conv.small_talk {
                    let their_club = p_obj.and_then(|x| x.club_id).and_then(|c| world.club(c)).map(|c| c.name.as_str()).unwrap_or("your club");
                    format!("Scene: {} on {date} ({clock}). You play for {their_club} and met somebody from {user_club} by chance. This is small talk between two people in football, not an approach: nobody has mentioned a move and your club has nothing against it. Talk about life, the city and the season. Do not bring up a transfer yourself and leave changes.transfer_interest out. If they ask you to join them, you know that your club may hear of it.", setting(conv, "a friendly chat"))
                } else if legal {
                    format!("Scene: an official, club-permitted recruitment conversation on {date} ({clock}) with {user_club} about joining them{}.{fit_note} Weigh their tactical role pitch and project — adjust changes.transfer_interest accordingly.", about(conv))
                } else {
                    let their_club = p_obj.and_then(|x| x.club_id).and_then(|c| world.club(c)).map(|c| c.name.as_str()).unwrap_or("your club");
                    format!("Scene: a quiet, off-the-record approach on {date} ({clock}) from {user_club} while you are under contract at {their_club} without formal club permission.{fit_note} Weigh their tactical pitch against your loyalty and the risk of this leaking.")
                }
            }
        }
        Kind::Guardian { player } => {
            let p_obj = world.player(player);
            let pname = p_obj.map(|p| p.person.full_name()).unwrap_or_else(|| "your son".into());
            let ours = p_obj.is_some_and(|x| x.club_id == Some(career.club_id));
            if ours {
                format!("Scene: {} on {date} ({clock}) about your son {pname}'s development, welfare, and pathway at {user_club}.", setting(conv, "a family chat"))
            } else {
                let their_club = p_obj.and_then(|x| x.club_id).and_then(|c| world.club(c)).map(|c| c.name.as_str()).unwrap_or("his current club");
                let fit_note = p_obj
                    .and_then(|po| crate::career::market::tac1_role_fit_for_club(world, career, po))
                    .map(|f| format!(" {user_club} envision him developing as a {} ({}% fit in {}).", f.best_role, f.fit_score, f.formation))
                    .unwrap_or_default();
                format!("Scene: {} on {date} ({clock}) where {user_club} are sounding you out about your son {pname} (currently at {their_club}).{fit_note} You care deeply about his first-team pathway, academy coaching, education, and staying settled.", setting(conv, "an informal family call"))
            }
        }
        Kind::Staff { staff } => {
            let s_opt = world.staff.iter().find(|s| s.id == staff);
            let own = s_opt.is_some_and(|s| s.club_id == Some(career.club_id));
            if !own {
                let their_club = s_opt.and_then(|s| s.club_id).and_then(|c| world.club(c)).map(|c| c.name.as_str()).unwrap_or("another club");
                let role_lbl = s_opt.map(|s| s.role.title()).unwrap_or("staff member");
                let mut s = format!(
                    "Scene: {} on {date} ({clock}) with the manager of {user_club}. You are {role_lbl} at {their_club} (an opposing/external club — NOT on {user_club}'s staff). Keep it collegial and realistic; never reveal {their_club}'s private tactics or transfer secrets.",
                    setting(conv, "a football-world chat")
                );
                let playing_them_today = s_opt
                    .and_then(|st| st.club_id)
                    .is_some_and(|cid| super::today_fixture(career).is_some_and(|f| f.home == cid || f.away == cid));
                append_now(&mut s, conv.with, playing_them_today);
                return s;
            }
            let is_recruitment_or_board = s_opt.is_some_and(|s| {
                use crate::model::StaffRole::*;
                matches!(
                    s.role,
                    DirectorOfFootball
                        | TechnicalDirector
                        | LoanManager
                        | Scout
                        | ChiefScout
                        | RecruitmentAnalyst
                        | ViceChairman
                        | ChiefExecutive
                        | FinanceDirector
                        | CommercialDirector
                        | NonExecutiveDirector
                )
            });
            let include_match = if is_recruitment_or_board {
                brief_focus.match_talk
            } else {
                brief_focus.match_talk || brief_focus.tactics || brief_focus.medical || super::today_fixture(career).is_some()
            };
            let mut s = format!("Scene: {} with a colleague on {date}{}.", setting(conv, "a work chat"), about(conv));
            append_now(&mut s, conv.with, include_match);
            if conv.method == super::comms::Method::Phone {
                s.push_str(" If the manager asks you to come to their office or training ground and you are not away scouting, agree and set changes.summon to \"office\" or \"training_ground\".");
            }
            s
        }
        Kind::Owner { owner } => {
            let own = world.club(career.club_id).map(|c| c.owner_id) == Some(owner);
            if !own {
                let their_club = world.clubs.iter().find(|c| c.owner_id == owner).map(|c| c.name.as_str()).unwrap_or("another club");
                let mut s = format!(
                    "Scene: {} on {date} ({clock}) with the manager of {user_club}. You are the owner of {their_club} (a rival/external club — NOT {user_club}'s owner). Be courteous, guarded about club business, and speak from {their_club}'s perspective.",
                    setting(conv, "a directors' box chat")
                );
                append_now(&mut s, conv.with, false);
                return s;
            }
            let face = if conv.place == super::comms::Place::Office {
                "a meeting in the owner's office"
            } else {
                "a face-to-face chat"
            };
            let include_match = brief_focus.match_talk || super::today_fixture(career).is_some();
            let mut s = format!("Scene: {} with the club owner on {date}{}.", setting(conv, face), about(conv));
            append_now(&mut s, conv.with, include_match);
            s
        }
        Kind::Team => {
            let is_captain = super::chat::captain(world, career).map(Who::Player) == Some(conv.with);
            let is_lead = conv.room.as_ref().is_none_or(|r| r.lead == conv.with);
            let role_note = if is_captain {
                "You are the team captain and speak with authority for the dressing room."
            } else if is_lead {
                "You are a senior voice speaking up in the dressing room."
            } else {
                "You are a member of the squad speaking for yourself in the team meeting."
            };
            let mut s = format!("Scene: a team meeting with the whole squad on {date}{}. {role_note}", about(conv));
            append_now(&mut s, conv.with, true);
            s
        }
    }
}

/// "a telephone call", "a face-to-face chat at the training ground".
fn setting(conv: &Conversation, face: &str) -> String {
    use super::comms::{Method, Place};
    match conv.method {
        Method::Phone => "a telephone call".into(),
        Method::KickChat => "a KickChat instant message exchange".into(),
        _ => match conv.place {
            Place::TrainingGround => format!("{face} at the training ground"),
            Place::Stadium => format!("{face} at the stadium"),
            Place::Town => format!("{face} over coffee or dinner in town"),
            Place::Away => format!("{face} away from the club"),
            Place::Office => format!("{face} in the office"),
        },
    }
}

fn about(conv: &Conversation) -> String {
    use super::comms::Subject;
    let mut s = if conv.subject == Subject::General { String::new() } else { format!(", about {}", conv.subject.label().to_lowercase()) };
    if conv.urgent {
        s.push_str("; they said it was urgent");
    }
    s
}

/// Facts the speaker knows, best first: about the people and clubs in focus,
/// important, and recent.
pub fn ranked_facts(world: &World, career: &Career, who: Who, people: &[Who], clubs: &[Id], topics: &[Topic]) -> Vec<(Fact, Knows)> {
    let today = career.date;
    let mut v: Vec<(f64, Fact, Knows)> = career
        .talk
        .facts
        .iter()
        .filter_map(|f| {
            let k = knowledge(world, career, f, who)?;
            let mut score = f64::from(f.importance) * 2.0;
            score += 4.0 * f.about.iter().filter(|a| people.contains(a)).count() as f64;
            score += 2.0 * f.clubs.iter().filter(|c| clubs.contains(c)).count() as f64;
            if topics.contains(&f.topic) {
                score += 3.0;
            }
            if f.about.contains(&who) {
                score += 3.0;
            }
            score -= f64::from(f.date.days_until(today).max(0) as i32) / 10.0;
            (score > 3.0).then(|| (score, f.clone(), k))
        })
        .collect();
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then(b.1.id.cmp(&a.1.id)));
    // No more than three of a kind, so one busy topic cannot crowd out the rest.
    let mut per_topic: std::collections::BTreeMap<Topic, usize> = Default::default();
    v.into_iter()
        .filter(|(_, f, _)| {
            let n = per_topic.entry(f.topic).or_default();
            *n += 1;
            *n <= 3
        })
        .take(MAX_FACTS())
        .map(|(_, f, k)| (f, k))
        .collect()
}

/// What everyone at the club knows without being told: the club and its
/// ground, the next match and the squad. Own-club people get these in every
/// talk, so they never have to guess (or make it up).
fn club_lines(world: &World, career: &Career, who: Who, focus: super::role_brief::BriefFocus, include_roster: bool) -> Vec<String> {
    let club_id = career.club_id;
    let member = super::facts::in_group(world, career, who, super::facts::Group::Dressing(club_id))
        || super::facts::in_group(world, career, who, super::facts::Group::Board(club_id));
    if !member {
        return Vec::new();
    }
    let Some(club) = world.club(club_id) else { return Vec::new() };
    let mut out = Vec::new();
    let ground = world.stadium(club.stadium_id).map(|s| format!(" They play at {} (capacity {}).", s.name, s.capacity)).unwrap_or_default();
    let owner_part = world
        .owner(club.owner_id)
        .map(|o| format!(" Club owner: {}.", o.person.full_name()))
        .unwrap_or_default();
    let captain_part = super::chat::captain(world, career)
        .and_then(|pid| world.player(pid))
        .map(|p| format!(" Club captain: {}.", p.person.full_name()))
        .unwrap_or_default();
    out.push(format!("- Club: {}, founded {} in {}.{ground}{owner_part}{captain_part}", club.name, club.founded, club.town));
    if include_roster || focus.tactics || focus.recruitment || focus.morale || focus.match_talk || focus.medical {
        use crate::model::Position;
        let mut squad: Vec<&crate::model::Player> = world.squad(club_id).collect();
        squad.sort_by(|a, b| b.ability.cmp(&a.ability));
        if !squad.is_empty() {
            let count = squad.len();
            let top: Vec<&crate::model::Player> = squad.into_iter().take(28).collect();
            let fmt_p = |p: &crate::model::Player| -> String {
                let init = p.person.first_name.chars().next().map(|c| format!("{c}. ")).unwrap_or_default();
                if let Some(sec) = p.other_positions.first() {
                    format!("{init}{} ({:?}/{:?})", p.person.last_name, p.position, sec)
                } else {
                    format!("{init}{} ({:?})", p.person.last_name, p.position)
                }
            };
            let gk: Vec<String> = top.iter().filter(|p| p.position == Position::GK).map(|p| fmt_p(p)).collect();
            let def: Vec<String> = top
                .iter()
                .filter(|p| matches!(p.position, Position::LB | Position::CB | Position::RB))
                .map(|p| fmt_p(p))
                .collect();
            let mid: Vec<String> = top
                .iter()
                .filter(|p| matches!(p.position, Position::DM | Position::CM | Position::AM))
                .map(|p| fmt_p(p))
                .collect();
            let fwd: Vec<String> = top
                .iter()
                .filter(|p| matches!(p.position, Position::LW | Position::RW | Position::ST))
                .map(|p| fmt_p(p))
                .collect();
            let mut groups: Vec<String> = Vec::new();
            if !gk.is_empty() {
                groups.push(format!("GK: {}", gk.join(", ")));
            }
            if !def.is_empty() {
                groups.push(format!("DEF: {}", def.join(", ")));
            }
            if !mid.is_empty() {
                groups.push(format!("MID: {}", mid.join(", ")));
            }
            if !fwd.is_empty() {
                groups.push(format!("FWD: {}", fwd.join(", ")));
            }
            out.push(format!(
                "- Best players here / Full squad roster ({count} players — ONLY players at the club; match players strictly to their listed position group and NEVER recommend a ST/FWD for midfield or a DEF for attack): {}.",
                groups.join(" | ")
            ));
        }
    }
    // Recent squad KickFeed posts — only when social media or dressing-room morale is relevant.
    if focus.social || focus.morale {
        let buzz: Vec<String> = career
            .kickfeed
            .posts
            .iter()
            .rev()
            .filter_map(|post| match post.by {
                crate::career::kickfeed::Author::Player(pid) if world.player(pid).is_some_and(|p| p.club_id == Some(club_id)) => {
                    let pname = world.player(pid).map(|p| p.person.full_name()).unwrap_or_default();
                    Some(format!("{pname}: \"{}\"", cut(&post.text, 65)))
                }
                _ => None,
            })
            .take(3)
            .collect();
        if !buzz.is_empty() {
            out.push(format!("- Recent squad KickFeed posts: {}.", buzz.join("; ")));
        }
    }
    out
}

/// Whether the speaker would share a secret with the player now.
pub fn would_share(world: &World, career: &Career, who: Who, k: &Knows) -> bool {
    match k.share_at {
        None => true,
        Some(t) => relations::get(world, career, who, Who::User).trust >= t,
    }
}

fn focus(world: &World, career: &Career, conv: &Conversation) -> (Vec<Who>, Vec<Id>, Vec<Topic>) {
    let user_club = career.club_id;
    match conv.kind {
        Kind::Press { .. } => (vec![Who::User], vec![user_club], vec![Topic::Result, Topic::Table, Topic::Transfer, Topic::Morale]),
        Kind::Agent { player } => {
            let mut clubs = vec![user_club];
            if let Some(c) = world.player(player).and_then(|p| p.club_id) {
                clubs.push(c);
            }
            (vec![Who::Player(player)], clubs, vec![Topic::Transfer, Topic::Contract, Topic::Morale])
        }
        Kind::ClubRep { player, club } => {
            let mut clubs = vec![user_club];
            if club != user_club {
                clubs.push(club);
            }
            (vec![Who::Player(player), Who::User], clubs, vec![Topic::Transfer, Topic::Finance, Topic::Contract])
        }
        Kind::Player { player } => {
            let mut clubs = vec![user_club];
            if let Some(c) = world.player(player).and_then(|p| p.club_id) {
                if c != user_club {
                    clubs.push(c);
                }
            }
            (vec![Who::Player(player), Who::User], clubs, vec![Topic::Morale, Topic::Promise, Topic::Result, Topic::Injury, Topic::Transfer])
        }
        Kind::Guardian { player } => {
            let mut clubs = vec![user_club];
            if let Some(c) = world.player(player).and_then(|p| p.club_id) {
                if c != user_club {
                    clubs.push(c);
                }
            }
            (vec![Who::Player(player), Who::User], clubs, vec![Topic::Academy, Topic::Transfer, Topic::Morale, Topic::Promise])
        }
        Kind::Staff { staff } => {
            let mut people: Vec<Who> = conv.mentions.iter().filter_map(|m| m.who()).collect();
            people.push(Who::User);
            let mut clubs = vec![user_club];
            if let Some(their) = world.staff.iter().find(|s| s.id == staff).and_then(|s| s.club_id) {
                if their != user_club {
                    clubs.push(their);
                }
            }
            let topics = super::role_brief::build_focused(world, career, conv.with, super::role_brief::BriefFocus::casual()).topics;
            (people, clubs, topics)
        }
        Kind::Team => {
            let mut people: Vec<Who> = conv.mentions.iter().filter_map(|m| m.who()).collect();
            people.push(Who::User);
            (people, vec![user_club], vec![Topic::Result, Topic::Injury, Topic::Morale, Topic::Scouting, Topic::Transfer])
        }
        Kind::Owner { owner } => {
            let mut clubs = vec![user_club];
            if let Some(their) = world.clubs.iter().find(|c| c.owner_id == owner).map(|c| c.id) {
                if their != user_club {
                    clubs.push(their);
                }
            }
            (vec![Who::User], clubs, vec![Topic::Board, Topic::Finance, Topic::Result, Topic::Table])
        }
    }
}

/// Past talks with the player, newest first, about 80 tokens.
fn summary(career: &Career, who: Who) -> String {
    let lines: Vec<String> = career
        .talk
        .facts
        .iter()
        .rev()
        .filter(|f| f.topic == Topic::Conversation && f.about.contains(&who) && f.about.contains(&Who::User))
        .take(3)
        .map(|f| cut(&f.text, 110))
        .collect();
    if lines.is_empty() {
        String::new()
    } else {
        format!("Earlier talks: {}", lines.join(" "))
    }
}

/// The speaker's own memories that matter for this talk (about 40 tokens),
/// and why they asked for it when they did.
fn memories(career: &Career, conv: &Conversation, people: &[Who]) -> String {
    let mut out = super::memory::recall(career, conv.with, people);
    if let Some(r) = conv.request.and_then(|id| career.talk.comms.requests.iter().find(|r| r.id == id)) {
        let why = cut(r.reason.trim_start_matches("Came to your office: "), 140);
        let line = format!("You asked for this talk: {why}");
        out = if out.is_empty() { line } else { format!("{out}\n{line}") };
    }
    out
}

/// Recent openings used by this speaker in this talk, so local models vary their
/// sentence starters and never repeat back-to-back openings ("To be fair,", "That's a...").
fn said_before(conv: &Conversation, speaker_name: &str) -> String {
    let theirs: Vec<&str> = conv
        .turns
        .iter()
        .rev()
        .filter(|t| {
            !t.user
                && t.by_ai
                && t.tone.as_deref() != Some("room")
                && t.speaker.as_deref().is_none_or(|sp| sp == speaker_name)
        })
        .map(|t| t.text.as_str())
        .take(4)
        .collect();
    if theirs.is_empty() {
        return String::new();
    }
    let openings: Vec<String> = theirs
        .iter()
        .map(|t| {
            let words: Vec<&str> = t.split_whitespace().take(4).collect();
            format!("\"{}\"", words.join(" "))
        })
        .collect();
    format!("Do NOT reuse these earlier openings: {}", openings.join(", "))
}

fn base_rules(first_name: &str) -> String {
    let ground = super::grounding::rule();
    format!(
        "Reply as {first_name} in one to three short sentences of British English. Be a real person, never an assistant: show feeling and opinions, \
         react to exactly what was just said, and use your natural football voice. Match the manager's register: if they only say hello or ask how you are, reply naturally without reciting unsolicited transfer targets, loan lists, contracts, fitness sheets, or tactical briefs. Keep personal hobbies subtle—never shoehorn gaming or unrelated hobby metaphors into tactical or training briefings. \
         Never repeat a sentence, opening or idea you have already used in this chat; start each reply differently, and avoid filler phrases like 'Honestly', 'to be honest', or repeated 'To be fair,'. \
         Use only the facts above and do not invent fees, wages, injuries, body-part diagnoses, recall dates, transfer bids, club plans, people, or tasks you supposedly just finished. Never confirm, evaluate, or invent positions or match performances for any player name not present in the squad roster or match facts above — if asked about an unfamiliar player, say plainly they are not in the squad. If the manager questions or challenges something you said, clarify plainly rather than doubling down or inventing an excuse. {ground}\
         {}Facts marked [keep] stay secret. If offered a pay rise or new contract, react naturally as a real person (pleased, keen, cautious, or negotiating based on your character and happiness — do not unrealistically refuse a raise unless you truly want to leave or distrust them) and ask for formal terms on the table; do not invent exact £ figures yourself. ",
        if ground.is_empty() { "" } else { " " }
    )
}

fn format_rules_classic(intents: &str) -> String {
    format!(
        "Answer with JSON only: {{\"reply\": \"...\", \"tone\": \"calm|warm|annoyed|angry|evasive|excited\", \"pace\": \"slow|normal|fast\", \"intent\": null}} (use \"annoyed\" for blunt or sarcastic pushback; use \"evasive\" ONLY when dodging a question). {intents}"
    )
}

/// One-line context for a player's surfaced (`stage >= 2`) personal arc.
fn personal_arc_line(career: &Career, who: Who) -> Option<String> {
    let Who::Player(i) = who else { return None };
    let arc = super::life::active_arc(career, i).filter(|a| a.stage >= 2)?;
    Some(match arc.kind {
        super::life::ArcKind::Homesick => format!(
            "Personal situation (stage {}/3): You have been struggling with homesickness away from home ({}). A supportive word, time off, a mentor, or language classes would mean a lot.",
            arc.stage,
            cut(&arc.note, 110)
        ),
        super::life::ArcKind::PartySpiral => format!(
            "Personal situation (stage {}/3): Word has got round about your late nights out ({}). You know the manager may pull you up on it.",
            arc.stage,
            cut(&arc.note, 110)
        ),
        super::life::ArcKind::ExtraGrind => format!(
            "Personal situation (stage {}/3): You have been putting in extra private training off your own bat ({}) and would appreciate the manager noticing.",
            arc.stage,
            cut(&arc.note, 110)
        ),
        super::life::ArcKind::AgentPush => format!(
            "Personal situation (stage {}/3): Your camp has been sounding out other clubs about your role and future ({}).",
            arc.stage,
            cut(&arc.note, 110)
        ),
    })
}

pub(crate) fn situation_focused(world: &World, career: &Career, who: Who, focus: super::role_brief::BriefFocus, has_request: bool) -> String {
    let mut out = Vec::new();
    let user_label = super::user_title(world, career);
    let rel = relations::get(world, career, who, Who::User);
    out.push(format!(
        "Your relationship with {user_label}: {}; respect: {}.",
        rel_word(rel.trust),
        match rel.respect {
            40.. => "high",
            10..=39 => "decent",
            -9..=9 => "neutral",
            -39..=-10 => "low",
            _ => "very low",
        }
    ));
    match career.talk.regard_of(who) {
        1 => out.push(format!("{user_label} is one of your favoured people.")),
        -1 => out.push(format!("{user_label} is one of the people you dislike.")),
        _ => {}
    }
    match who {
        Who::Player(i) => {
        if let Some(p) = world.player(i).filter(|p| p.club_id == Some(career.club_id)) {
            if focus.tactics {
                if let Some(fit) = super::screen::player_tactic_fit_note(world, career, p, None) {
                    let formation = career.clubs.get(&career.club_id).map(|cs| cs.tactic.formation.as_str()).unwrap_or("current shape");
                    out.push(format!("Your tactical fit in {formation}: {fit}."));
                }
            }
            if focus.morale || focus.contracts || focus.recruitment || focus.medical || has_request || career.talk.mood(i) <= -15 {
                let ctx = crate::career::dynamics::Context::new(world, career);
                let mut f = crate::career::dynamics::factors(world, career, &ctx, p);
                f.retain(|x| x.value != 0);
                f.sort_by_key(|x| std::cmp::Reverse(x.value.abs()));
                let lines: Vec<String> =
                    f.iter().take(6).map(|x| format!("{} ({}{}): {}", x.label, if x.value > 0 { "+" } else { "" }, x.value, cut(&x.note, 90))).collect();
                if !lines.is_empty() {
                    out.push(format!("What drives your happiness: {}", lines.join("; ")));
                }
            }
            // Recent KickFeed posts by this player — only when social media or a specific meeting request is active.
            if focus.social || has_request {
                let kf: Vec<String> = career
                    .kickfeed
                    .posts
                    .iter()
                    .rev()
                    .filter(|post| post.by == crate::career::kickfeed::Author::Player(i))
                    .take(4)
                    .map(|post| {
                        let photo = post
                            .photo
                            .as_ref()
                            .map(|ph| format!(" [photo: {}]", cut(&ph.scene, 48)))
                            .unwrap_or_default();
                        format!("({}) \"{}\"{photo} ({} likes)", post.d, cut(&post.text, 90), post.likes.len())
                    })
                    .collect();
                if !kf.is_empty() {
                    out.push(format!("Your recent KickFeed posts: {}", kf.join(" | ")));
                }
            }
            let open: Vec<String> = career
                .talk
                .comms
                .commitments
                .iter()
                .filter(|c| c.who == who && c.kind == super::comms::CommitKind::Promise && c.status == super::comms::CommitStatus::Open)
                .take(3)
                .map(|c| {
                    let base = cut(&c.text, 70);
                    if let Some(super::comms::PromiseSpec::PerformanceTarget { player, metric, target, games, apps_then, metric_then, .. }) = c.spec {
                        let st = career.players.get(&player);
                        let apps_now = st.map(|s| s.apps).unwrap_or(0).saturating_sub(apps_then);
                        let val_now = match metric {
                            super::comms::TargetMetric::Goals => st.map(|s| s.goals).unwrap_or(0),
                            super::comms::TargetMetric::Assists => st.map(|s| s.assists).unwrap_or(0),
                            super::comms::TargetMetric::CleanSheets => career
                                .season
                                .stats
                                .values()
                                .filter_map(|t| t.get(&player))
                                .map(|l| l.clean_sheets)
                                .sum(),
                        }
                        .saturating_sub(metric_then);
                        let unit = match metric {
                            super::comms::TargetMetric::Goals => "goals",
                            super::comms::TargetMetric::Assists => "assists",
                            super::comms::TargetMetric::CleanSheets => "clean sheets",
                        };
                        format!("{base} (progress so far: {val_now}/{target} {unit} in {apps_now}/{games} games)")
                    } else {
                        base
                    }
                })
                .collect();
            if !open.is_empty() {
                out.push(format!("Promises the manager made you, still open: {}.", open.join("; ")));
            }
            if let Some(t) = career.training.players.get(&i) {
                match crate::career::training::Freshness::of(t.jaded) {
                    crate::career::training::Freshness::Jaded => {
                        out.push("You feel jaded: too many games without a break, heavy legs, and you would welcome a rest.".into())
                    }
                    crate::career::training::Freshness::Tiring => out.push("All the games are starting to catch up with you.".into()),
                    _ => {}
                }
            }
            if let Some(line) = personal_arc_line(career, who) {
                out.push(line);
            }
        }
        }
        Who::Staff(sid) => {
            let staff_opt = world.staff.iter().find(|s| s.id == sid);
            if !staff_opt.is_some_and(|s| s.club_id == Some(career.club_id)) {
                return out.join(" ");
            }
            let handles_pitch_or_fitness = staff_opt.is_some_and(|s| {
                use crate::model::StaffRole::*;
                matches!(
                    s.role,
                    Manager
                        | AssistantManager
                        | Coach
                        | GoalkeepingCoach
                        | FitnessCoach
                        | Physio
                        | HeadPhysio
                        | SportsScientist
                        | HeadOfSportsScience
                        | SetPieceCoach
                        | YouthCoach
                )
            });
            // Ground pitch/medical/fitness staff talks in actual squad fitness and tomorrow's training schedule (U7.1).
            // Scouts, DoF, Recruitment Analysts, and Board members do NOT get daily fitness/training dumps unless relevant.
            if handles_pitch_or_fitness {
                let today_match = super::today_fixture(career);
                let pitch_topic = focus.medical || focus.tactics || focus.match_talk || has_request;
                if pitch_topic {
                    let mut tired: Vec<(f32, String)> = world
                        .squad(career.club_id)
                        .filter_map(|p| {
                            let cond = career.players.get(&p.id).map(|s| s.condition).unwrap_or(1.0);
                            let jaded = career.training.players.get(&p.id).map(|t| t.jaded).unwrap_or(0.0);
                            if cond < 0.82 || jaded >= 0.55 {
                                Some((cond, format!("{} ({:?}, {}% fitness)", p.person.full_name(), p.position, (cond * 100.0).round() as u32)))
                            } else {
                                None
                            }
                        })
                        .collect();
                    tired.sort_by(|a, b| a.0.total_cmp(&b.0));
                    if tired.is_empty() {
                        out.push("Squad fitness: all senior players are fresh (82%+ fitness) — do not invent tired players.".into());
                    } else {
                        let list: Vec<String> = tired.into_iter().take(5).map(|(_, s)| s).collect();
                        out.push(format!("Currently fatigued players: {}.", list.join(", ")));
                    }
                }
                if today_match.is_some_and(|f| f.result.is_none()) {
                    out.push("Today's schedule: MATCHDAY — there is NO regular training or recovery session today (do not claim the squad just finished training or recovery today).".into());
                } else if pitch_topic {
                    if let Some(sched) = super::whereabouts::today_schedule_summary(world, career) {
                        out.push(sched);
                    }
                    out.push(super::whereabouts::tomorrow_schedule_summary(world, career, today_match.is_some()));
                }
            }
            // Attribute-filtered tactical, formation, opposition, and set-piece knowledge (topic-gated).
            if let Some(staff) = staff_opt {
                use crate::model::StaffRole;
                let tactical_role = matches!(
                    staff.role,
                    StaffRole::AssistantManager
                        | StaffRole::Coach
                        | StaffRole::Analyst
                        | StaffRole::HeadPerformanceAnalyst
                        | StaffRole::SetPieceCoach
                        | StaffRole::TechnicalDirector
                );
                if tactical_role && (focus.tactics || focus.set_pieces || focus.match_talk || has_request) {
                    let tac = staff.attributes.tactical;
                    let ana = staff.attributes.analysing_data.max(staff.attributes.judging_team_data);
                    let sp_skill = staff.attributes.set_pieces;
                    if let Some(cs) = career.clubs.get(&career.club_id) {
                        let t = &cs.tactic;
                        let style = t.style.as_deref().unwrap_or("custom");
                        let fam = (career.training.familiarity.get(&t.formation).copied().unwrap_or(0.5) * 100.0).round() as u32;
                        out.push(format!(
                            "Current tactic: {} ({}, mentality {}, familiarity {}%).",
                            t.formation,
                            style,
                            crate::tactics::mentality_name(t.instructions.mentality).to_lowercase(),
                            fam,
                        ));
                        out.push(format!(
                            "Coaching discipline: work within {} by default (player picks, roles, team/opposition instructions); only suggest changing formation if asked, hit by injuries, or stuck in a poor run. You CANNOT silently edit the club's formation or tactics yourself — when the manager orders or asks for a tactical switch, accept their direction, populate changes.suggest_tactic so they can apply it with one click, and tell them you've set it up on the board for them to confirm (never claim you need their approval after they just ordered it, and never claim the switch is already saved).",
                            t.formation
                        ));
                        let opp_heading = |f: &crate::career::Fixture| -> (&'static str, String) {
                            let days = career.date.days_until(f.date);
                            let when = match days {
                                ..=0 => "Today's opponent",
                                1 => "Tomorrow's opponent",
                                _ => "Next opponent",
                            };
                            let venue = world
                                .club(f.home)
                                .and_then(|c| world.stadium(c.stadium_id))
                                .map(|s| s.name.as_str())
                                .unwrap_or("the stadium");
                            let loc_base = if f.neutral {
                                format!("neutral at {venue}")
                            } else if f.home == career.club_id {
                                format!("HOME at {venue}")
                            } else {
                                format!("AWAY at {venue}")
                            };
                            let loc = if f.kind == crate::career::FixtureKind::Friendly {
                                format!("{loc_base}, NON-COMPETITIVE FRIENDLY — fitness & rotation run-out")
                            } else {
                                loc_base
                            };
                            (when, loc)
                        };
                        if tac < 42 {
                            out.push(format!(
                                "Your tactical grasp is basic (tactical {tac}/100): keep advice simple, lean on gut feel (your own taste leans {:?} / {}), and avoid pretending to have deep analytical insight.",
                                staff.preferred_style,
                                staff.preferred_formation
                            ));
                        } else if tac >= 65 || ana >= 65 {
                            if let Some(f) = career.next_fixture() {
                                let opp = if f.home == career.club_id { f.away } else { f.home };
                                let (when, loc) = opp_heading(f);
                                if let Some(rep) = crate::career::tactics_lab::opposition_report(world, career, opp) {
                                    let weak = rep.weaknesses.first().cloned().unwrap_or_default();
                                    let strg = rep.strengths.first().cloned().unwrap_or_default();
                                    let opp_tip = rep
                                        .suggested
                                        .first()
                                        .and_then(|s| {
                                            let who_s = s
                                                .player
                                                .and_then(|pid| world.player(pid))
                                                .map(|p| p.person.full_name())
                                                .or_else(|| s.position.map(|pos| format!("their {pos:?}")))?;
                                            let mut acts = Vec::new();
                                            if s.tight {
                                                acts.push("mark tightly");
                                            }
                                            if s.press > 0 {
                                                acts.push("press hard");
                                            }
                                            if s.tackle > 0 {
                                                acts.push("tackle harder");
                                            }
                                            if acts.is_empty() { None } else { Some(format!(" Key opposition idea: {} on {who_s}.", acts.join(" and "))) }
                                        })
                                        .unwrap_or_default();
                                    out.push(format!(
                                        "{when} ({}, {loc}, {}, form {}): strength — {} weakness — {} pressing — {}.{}",
                                        rep.name, rep.formation, rep.form, strg, weak, rep.pressing, opp_tip
                                    ));
                                }
                            }
                        } else if let Some(f) = career.next_fixture() {
                            let opp = if f.home == career.club_id { f.away } else { f.home };
                            let (when, loc) = opp_heading(f);
                            if let Some(rep) = crate::career::tactics_lab::opposition_report(world, career, opp) {
                                out.push(format!("{when}: {} ({loc}) play {}.", rep.name, rep.formation));
                            }
                        }
                        if staff.role == StaffRole::SetPieceCoach || sp_skill >= 60 {
                            let taker_name = |id: Option<crate::model::Id>| {
                                id.and_then(|pid| world.player(pid)).map(|p| p.person.last_name.clone()).unwrap_or_else(|| "unassigned".into())
                            };
                            let routines = t.set_pieces.routines.len();
                            out.push(format!(
                                "Set pieces (your rating {sp_skill}/100): {routines} planned routines; penalties {}, free kicks {}, corners {}/{}.",
                                taker_name(t.takers.penalties),
                                taker_name(t.takers.free_kicks),
                                taker_name(t.takers.corners_left),
                                taker_name(t.takers.corners_right)
                            ));
                        } else if staff.role == StaffRole::AssistantManager {
                            out.push(format!("Set pieces are not your strength ({sp_skill}/100) — defer detailed dead-ball routines to a set-piece specialist."));
                        }
                    }
                }
            }
        }
        _ => {}
    }
    out.join(" ")
}

pub(crate) fn rel_word(trust: i8) -> &'static str {
    match trust {
        50.. => "very good",
        25..=49 => "good",
        8..=24 => "fine",
        -7..=7 => "neutral",
        -24..=-8 => "poor",
        _ => "very poor",
    }
}

fn intents_text(conv: &Conversation, shareable: &[u32]) -> String {
    let share = if shareable.is_empty() { String::new() } else { " or {\"kind\": \"share\", \"fact\": id} to reveal a fact marked [may share]".to_string() };
    match conv.kind {
        Kind::Player { .. } => format!("intent may be {{\"kind\": \"mood\", \"value\": -5 to 5}} for how the chat changed your mood{share}."),
        Kind::Agent { .. } => format!("intent may be {{\"kind\": \"lower_demand\", \"value\": 1 to 3}} if they truly persuaded you{share}."),
        Kind::Press { .. } => "Keep intent null; end your reply with your next question if one is given.".into(),
        _ => format!("intent may be {{\"kind\": \"end\"}} if you want to end the conversation{share}."),
    }
}

/// The full prompt for the NPC's next reply. `extra` is a line of
/// instructions for this turn (the next press question, what the rules
/// decided).
pub fn build(world: &World, career: &Career, conv: &Conversation, user_text: &str, extra: &str) -> (Prompt, Vec<u32>) {
    build_with(world, career, conv, user_text, extra, false)
}

/// [`build`], or with `led` the AI-led form: the model is given the
/// person's situation and decides the reaction and a verdict of changes
/// (see [`super::verdict`]) instead of wording an outcome the game chose.
pub fn build_with(world: &World, career: &Career, conv: &Conversation, user_text: &str, extra: &str, led: bool) -> (Prompt, Vec<u32>) {
    build_with_budget(world, career, conv, user_text, extra, led, None)
}

/// [`build_with`] with an explicit per-call token budget (for scaling dynamically
/// to the player's local model context window while capping at [`MAX_TOKENS`]).
pub fn build_with_budget(
    world: &World,
    career: &Career,
    conv: &Conversation,
    user_text: &str,
    extra: &str,
    led: bool,
    budget: Option<u32>,
) -> (Prompt, Vec<u32>) {
    build_with_options(world, career, conv, user_text, extra, led, budget, None)
}

/// [`build_with_budget`] with an optional `history_turns` cap (honored even when
/// `fresh::on()` folds chat history into a labelled transcript inside `system`).
#[allow(clippy::too_many_arguments)]
pub fn build_with_options(
    world: &World,
    career: &Career,
    conv: &Conversation,
    user_text: &str,
    extra: &str,
    led: bool,
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> (Prompt, Vec<u32>) {
    let limit = budget.unwrap_or_else(MAX_TOKENS).max(600);
    let compact_budget = limit < 2200;
    let who = conv.with;
    let first = person_line(world, who).map(|(n, _, _)| n.split(' ').next().unwrap_or("them").to_string()).unwrap_or_else(|| name(world, career, who));
    let (people, clubs, topics) = focus(world, career, conv);
    let mut shareable = Vec::new();
    let reason: Option<String> = conv
        .request
        .and_then(|id| career.talk.comms.requests.iter().find(|r| r.id == id))
        .map(|r| r.reason.clone());
    let has_request = reason.is_some();
    let recent_texts: Vec<&str> = conv.turns.iter().rev().take(4).map(|t| t.text.as_str()).collect();
    let brief_focus = super::role_brief::BriefFocus::for_conversation(
        world,
        career,
        who,
        Some(conv.subject),
        reason.as_deref(),
        &recent_texts,
        user_text,
    );
    let include_world_facts = brief_focus.any()
        || has_request
        || matches!(conv.kind, Kind::Press { .. } | Kind::Agent { .. } | Kind::ClubRep { .. });
    let mut facts = if include_world_facts {
        ranked_facts(world, career, who, &people, &clubs, &topics)
    } else {
        Vec::new()
    };
    if compact_budget && facts.len() > 6 {
        facts.truncate(6);
    }
    let brief = super::role_brief::build_focused(world, career, who, brief_focus);
    let scene = scene(world, career, conv, brief_focus);
    let scene_has_match = scene.contains("MATCHDAY TODAY") || scene.contains("MATCH ALREADY PLAYED TODAY") || scene.contains("NEXT MATCH (");
    let fixture_slot = format!("next-fixture-{}", career.club_id);
    // Role-specific facts go first so tight token budgets never trim them behind generic club lines.
    let mut fact_lines: Vec<String> = brief
        .facts
        .iter()
        .filter(|l| !(scene_has_match && (l.starts_with("- MATCHDAY TODAY") || l.starts_with("- MATCH ALREADY PLAYED TODAY") || l.starts_with("- NEXT MATCH ("))))
        .cloned()
        .collect();
    let trimmed_u = user_text.trim().to_lowercase();
    let is_greeting = trimmed_u.is_empty()
        || matches!(
            trimmed_u.trim_end_matches(|c: char| !c.is_alphanumeric()),
            "hi" | "hello" | "hey" | "morning" | "good morning" | "afternoon" | "good afternoon" | "evening" | "how are you" | "how are things" | "alright" | "you alright" | "hi sir"
        );
    let include_roster = if compact_budget {
        extra.contains("Fact check:") || extra.contains("Mentioned:") || brief_focus.tactics || brief_focus.recruitment
    } else {
        !is_greeting || extra.contains("Fact check:") || extra.contains("Mentioned:")
    };
    for line in club_lines(world, career, who, brief_focus, include_roster) {
        if !fact_lines.iter().any(|existing| existing == &line) {
            fact_lines.push(line);
        }
    }
    fact_lines.extend(
        facts
            .iter()
            .filter(|(f, _)| !(scene_has_match && f.slot.as_deref() == Some(fixture_slot.as_str())))
            .map(|(f, k)| {
                let mark = if k.share_at.is_some() || f.scope == Scope::Private && f.known.len() <= 2 {
                    if would_share(world, career, who, k) {
                        shareable.push(f.id);
                        " [may share]"
                    } else {
                        " [keep]"
                    }
                } else {
                    ""
                };
                let truth = match f.truth {
                    super::Truth::True => "",
                    _ => " (rumour)",
                };
                format!("- [{}] {}{truth}{mark}", f.id, cut(&f.text, 150))
            }),
    );
    let earlier_npc_lines: Vec<&str> = conv
        .turns
        .iter()
        .filter(|t| {
            !t.user
                && t.tone.as_deref() != Some("room")
                && t.speaker.as_deref().is_none_or(|sp| sp == conv.with_name)
        })
        .map(|t| t.text.as_str())
        .collect();

    // Static prefix (invariant across turns of the same conversation for llama.cpp KV-cache reuse):
    // 1. Static speaking & grounding rules
    // 2. Immutable persona card + affiliation + boundary rules
    let static_rules = base_rules(&first);
    let mut static_persona = persona_static(world, career, who);
    static_persona.push('\n');
    static_persona.push_str(&brief.affiliation);
    static_persona.push('\n');
    static_persona.push_str(&brief.boundary_rule);

    // Dynamic per-turn state (live mood/trust/catchphrase reminder, scene with clock, focused situation):
    let mut dynamic_state = persona_dynamic(world, career, who, &earlier_npc_lines);
    if !dynamic_state.is_empty() {
        dynamic_state.push('\n');
    }
    dynamic_state.push_str(&scene);
    if led {
        let sit = situation_focused(world, career, who, brief_focus, has_request);
        if !sit.is_empty() {
            dynamic_state.push('\n');
            dynamic_state.push_str(&sit);
        }
    } else if let Some(arc_line) = personal_arc_line(career, who) {
        dynamic_state.push('\n');
        dynamic_state.push_str(&arc_line);
    }

    let mut summary = summary(career, who);
    let mut memories = memories(career, conv, &people);
    let mut said = said_before(conv, &conv.with_name);
    let has_film = extra.contains("[Match Moment Facts") || extra.contains("COACH'S TAPE") || extra.contains("MATCH FILM") || extra.contains("coaching_imprint");
    let format_rules = if led {
        super::verdict::instructions_for_context(world, career, conv, &shareable, user_text, has_film)
    } else {
        format_rules_classic(&intents_text(conv, &shareable))
    };
    let user = cut(user_text, MAX_USER_CHARS());
    let base_keep = if compact_budget {
        HISTORY_TURNS().min(4)
    } else if led {
        HISTORY_TURNS()
    } else {
        4
    };
    let keep = match history_turns {
        Some(n) => base_keep.min(n as usize),
        None => base_keep,
    };
    let joined_at = conv
        .room
        .as_ref()
        .and_then(|r| r.members.iter().find(|m| m.who == conv.with))
        .map(|m| m.joined_at_turn)
        .unwrap_or(0)
        .min(conv.turns.len());
    let visible_turns = &conv.turns[joined_at..];
    let mut history: Vec<(bool, String)> = visible_turns.iter().rev().take(keep).map(|t| (t.user, cut(&t.text, MAX_TURN_CHARS()))).collect();
    // Who said each line, for the record of the chat (a meeting has several voices).
    let mut speakers: Vec<Option<String>> = visible_turns.iter().rev().take(keep).map(|t| t.speaker.clone()).collect();
    history.reverse();
    speakers.reverse();
    // The player's newest line is sent as `user`, not twice.
    if history.last().is_some_and(|(u, t)| *u && *t == user) {
        history.pop();
        speakers.pop();
    }

    let fresh_on = super::fresh::on();
    let me = career.profile.name().unwrap_or_else(|| "Manager".to_string());

    // Place truly static blocks first (base_rules, static_persona, summary,
    // memories) and per-turn dynamic blocks last (dynamic_state, facts,
    // turn-specific format_rules, said_before, extra, transcript) so local LLM
    // KV-cache prefix reuse survives across turns.
    let assemble = |facts: &[String], summary: &str, memories: &str, said_before: &str, hist: &[(bool, String)], spks: &[Option<String>]| {
        let mut s = format!("{static_rules}\n{static_persona}\n");
        if !summary.is_empty() {
            s.push_str(summary);
            s.push('\n');
        }
        if !memories.is_empty() {
            s.push_str(memories);
            s.push('\n');
        }
        s.push_str(&dynamic_state);
        s.push('\n');
        if !facts.is_empty() {
            s.push_str("What you know:\n");
            s.push_str(&facts.join("\n"));
            s.push('\n');
        }
        s.push_str(&format_rules);
        if !said_before.is_empty() {
            s.push('\n');
            s.push_str(said_before);
        }
        if !extra.is_empty() {
            s.push('\n');
            s.push_str(extra);
        }
        // The chat so far goes in as a labelled record, not as the model's own
        // turns: small models copy their earlier replies word for word otherwise.
        if fresh_on && !hist.is_empty() {
            let skip = spks.len().saturating_sub(hist.len());
            let lines: Vec<(String, String)> = hist
                .iter()
                .zip(spks.iter().skip(skip))
                .map(|((u, t), sp)| (if *u { me.clone() } else { sp.clone().unwrap_or_else(|| first.clone()) }, t.clone()))
                .collect();
            s.push_str(&super::fresh::transcript_with_limit("The conversation so far", &lines, history_turns.map(|n| n as usize)));
        }
        s
    };
    let total = |system: &str, hist: &[(bool, String)]| {
        let hist_toks: u32 = if fresh_on { 0 } else { hist.iter().map(|(_, t)| estimate(t) + 4).sum() };
        estimate(system) + hist_toks + estimate(&user) + 24
    };

    let mut system = assemble(&fact_lines, &summary, &memories, &said, &history, &speakers);
    while total(&system, &history) > limit {
        if !history.is_empty() && history.len() > 2 {
            history.remove(0);
            if !speakers.is_empty() {
                speakers.remove(0);
            }
        } else if fact_lines.len() > 2 {
            fact_lines.pop();
        } else if !said.is_empty() {
            said.clear();
        } else if !summary.is_empty() {
            summary.clear();
        } else if !memories.is_empty() {
            memories.clear();
        } else if !history.is_empty() {
            history.remove(0);
            if !speakers.is_empty() {
                speakers.remove(0);
            }
        } else if !fact_lines.is_empty() {
            fact_lines.pop();
        } else {
            break;
        }
        system = assemble(&fact_lines, &summary, &memories, &said, &history, &speakers);
    }
    // Facts that were cut are no longer shareable.
    shareable.retain(|id| fact_lines.iter().any(|l| l.starts_with(&format!("- [{id}]"))));
    let tokens = total(&system, &history);
    if fresh_on {
        history.clear();
    }
    let big = matches!(conv.kind, Kind::Press { .. } | Kind::Agent { .. } | Kind::ClubRep { .. } | Kind::Owner { .. });
    (Prompt { system, history, user, tokens, big }, shareable)
}
