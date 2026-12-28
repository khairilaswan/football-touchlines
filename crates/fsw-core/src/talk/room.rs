//! What makes a meeting feel like a room full of people rather than a chat
//! with whoever leads it:
//!
//! - [`address`] works out who the manager is talking to: a name or @mention
//!   said to someone ("Dave, what do you think?"), a role ("skipper",
//!   "coach", "the keepers"), a person the player pinned, the flow of the
//!   talk ("why?" goes back to whoever just answered), or the whole room
//!   ("lads", "anyone?"), when the most fitting voice answers rather than
//!   always the captain. Someone named in the third person ("Dave was poor")
//!   is not being addressed, but may well chip in.
//! - [`aside`] lets a second person chip in: the player who was just
//!   criticised in front of everyone, a senior pro backing the manager, the
//!   joker of the group.
//! - [`react`] decides what someone does when their patience runs out. It
//!   depends on how serious the meeting is and on who they are: a polite
//!   "boss, shall we wrap up?", going quiet and sulking, excusing themselves,
//!   or storming out. Every step costs some happiness.
//!
//! All rules and dice, the same with or without AI; a model only words the
//! lines.

use serde::{Deserialize, Serialize};

use super::chat::{Approach, Conversation, Kind};
use super::comms::{Method, Subject};
use super::mentions::{self, MentionKind};
use super::{memory, relations, Who};
use crate::career::{agenda, Career};
use crate::model::{Person, Personality, Position, StaffRole, World};
use crate::rng::{hash_str, Rng};

/// A person's record, for names.
pub fn person(world: &World, who: Who) -> Option<&Person> {
    match who {
        Who::Player(i) => world.player(i).map(|x| &x.person),
        Who::Staff(i) => world.staff.iter().find(|x| x.id == i).map(|x| &x.person),
        Who::Owner(i) => world.owner(i).map(|x| &x.person),
        Who::Agent(i) => world.agents.iter().find(|x| x.id == i).map(|x| &x.person),
        Who::Journalist(i) => world.journalists.iter().find(|x| x.id == i).map(|x| &x.person),
        Who::Referee(i) => world.referees.iter().find(|x| x.id == i).map(|x| &x.person),
        Who::User | Who::Guardian(_) => None,
    }
}

fn traits(world: &World, who: Who) -> Personality {
    super::prompt::personality(world, who).cloned().unwrap_or_default()
}

/// A trait, with 50 for people who have none recorded.
fn t(p: &Personality, v: fn(&Personality) -> u8) -> i32 {
    let x = i32::from(v(p));
    if x == 0 {
        50
    } else {
        x
    }
}

// ------------------------------------------------------------ addressee

/// How the speaker was chosen, for the "Talking to" line.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// An @mention said to them.
    Mention,
    /// Their name, said to them.
    Name,
    /// Their role or position ("skipper", "the keepers").
    Role,
    /// The player picked them in the room list.
    Pinned,
    /// Carrying on with whoever the player was just talking to.
    Flow,
    /// Said to everyone; this is who spoke up.
    Group,
    /// The subject suits their job (a scout for a report).
    Subject,
    /// Nobody in particular: whoever leads answers.
    Lead,
}

impl How {
    pub fn label(self) -> &'static str {
        match self {
            How::Mention | How::Name => "you addressed them",
            How::Role => "you asked for them by role",
            How::Pinned => "you are talking to them",
            How::Flow => "carrying on with them",
            How::Group => "spoke up for the room",
            How::Subject => "it is their area",
            How::Lead => "leads for the room",
        }
    }

    /// Said to this person in particular (so the next vague line goes back to them).
    pub fn personal(self) -> bool {
        matches!(self, How::Mention | How::Name | How::Role | How::Pinned | How::Flow)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Addressed {
    /// Index in the room's members.
    pub speaker: usize,
    pub how: How,
    /// Members talked about in the third person.
    pub referenced: Vec<usize>,
    /// The line was meant for the whole room.
    pub group: bool,
}

const LEAD_WORDS: &[&str] = &[
    "hey",
    "ok",
    "okay",
    "right",
    "so",
    "now",
    "and",
    "listen",
    "well",
    "oi",
    "look",
    "then",
    "yes",
    "yeah",
    "cheers",
    "thanks",
    "thank you",
    "and you",
    "but",
];
/// Words straight after a name that show he is being talked about.
const THIRD_AFTER: &[&str] = &[
    "is", "was", "has", "had", "did", "does", "played", "looked", "seems", "seemed", "isn't", "wasn't", "hasn't", "didn't", "doesn't", "will", "won't",
    "should", "needs", "and", "'s", "’s", "said", "told", "got", "keeps", "can't", "could",
];
const GROUP_WORDS: &[&str] = &[
    "lads",
    "guys",
    "everyone",
    "everybody",
    "all of you",
    "you all",
    "boys",
    "gents",
    "gentlemen",
    "folks",
    "anyone",
    "anybody",
    "someone",
    "somebody",
    "who wants",
    "any thoughts",
    "any questions",
    "team,",
    "ladies",
    "you lot",
    "each of you",
    "every one of you",
    "the group",
    "all of us",
];
const SECOND: &[&str] = &["you", "your", "you're", "youre", "yourself", "you've", "you'd", "you'll", "u"];
const FOLLOW_UPS: &[&str] = &[
    "why",
    "why?",
    "how",
    "how?",
    "really",
    "really?",
    "go on",
    "and?",
    "such as",
    "like what",
    "meaning",
    "explain",
    "what else",
    "anything else",
    "and then",
    "sure?",
    "are you sure",
    "is that so",
    "since when",
    "come on",
];

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect()
}

fn has_word(ws: &[String], w: &str) -> bool {
    ws.iter().any(|x| x == w)
}

fn has_phrase(t: &str, p: &str) -> bool {
    // Phrase at word boundaries.
    let mut from = 0;
    while let Some(i) = t[from..].find(p) {
        let s = from + i;
        let e = s + p.len();
        let ok_before = s == 0 || !t[..s].chars().last().is_some_and(|c| c.is_alphanumeric());
        let ok_after = e >= t.len() || !t[e..].chars().next().is_some_and(|c| c.is_alphanumeric());
        if ok_before && ok_after {
            return true;
        }
        from = e;
        if from >= t.len() {
            break;
        }
    }
    false
}

/// Finds all word-boundary occurrences of `name` in `t` (both lower case): Vec<(start, end)>.
fn find_all_names(t: &str, name: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if name.len() < 2 {
        return out;
    }
    let mut from = 0;
    while let Some(i) = t[from..].find(name) {
        let s = from + i;
        let e = s + name.len();
        let ok_before = s == 0 || !t[..s].chars().last().is_some_and(|c| c.is_alphanumeric());
        let ok_after = e >= t.len() || !t[e..].chars().next().is_some_and(|c| c.is_alphanumeric());
        if ok_before && ok_after {
            out.push((s, e));
        }
        from = e;
        if from >= t.len() {
            break;
        }
    }
    out
}

/// Finds `name` in `t` (both lower case) at word boundaries: (start, end).
fn find_name(t: &str, name: &str) -> Option<(usize, usize)> {
    find_all_names(t, name).into_iter().next()
}

/// True when the name at `start..end` is said *to* someone rather than
/// about them: "Dave, what do you think?", "What do you reckon, Dave?",
/// "Dave what's your view", "over to you, Dave", "—and Leo, are you fine with that?".
pub fn vocative(t: &str, start: usize, end: usize) -> bool {
    let before = t[..start].trim_end();
    let after = t[end..].trim_start();
    let ws = words(t);
    let you = SECOND.iter().any(|w| has_word(&ws, w));
    let bare_before = before.trim_end_matches([',', ':']).trim();
    let at_start = before.is_empty()
        || LEAD_WORDS.contains(&bare_before)
        || before.ends_with(['.', '!', '?'])
        || LEAD_WORDS.iter().any(|w| bare_before.ends_with(&format!(". {w}")));
    let after_ws = words(after);
    let first_after = after_ws.first().map(String::as_str).unwrap_or_default();
    let third = THIRD_AFTER.contains(&first_after) || after.starts_with("'s") || after.starts_with("’s");
    let punct_after = after.is_empty() || after.starts_with([',', '?', '!', ':', '.', '-', '—']);
    if at_start && (punct_after || !third) {
        return true;
    }
    // Clause-initial direct address after a dash, semicolon, or conjunction:
    // "—and Leo, are you fine with that?", ", and Leo, what do you reckon?"
    let after_clause_break = before.ends_with(['.', '!', '?', ';', '—', '–'])
        || [" and", ", and", "—and", "–and", "-and", "; and", " but", ", but", "—but", "–but"]
            .iter()
            .any(|p| bare_before.ends_with(p));
    if after_clause_break && !third {
        if after.starts_with(['?', '!', ':']) {
            return true;
        }
        if after.starts_with(',') {
            let after_you = SECOND.iter().any(|w| has_word(&after_ws, w));
            let starts_third_pronoun = matches!(first_after, "he" | "him" | "his" | "she" | "her" | "they" | "them" | "their");
            if !starts_third_pronoun && (after_you || after.contains('?')) {
                return true;
            }
        }
    }
    // "..., Dave?" at the end of a sentence.
    if before.ends_with(',') && (after.is_empty() || after.starts_with(['?', '!', '.'])) {
        return true;
    }
    // "over to you Dave", "what about you, Dave", "I want to hear from Dave".
    if ["to you", "about you", "hear from", "ask", "turn", "with you"].iter().any(|p| bare_before.ends_with(p)) {
        return true;
    }
    // A question with "you" in it that names one person and no "he/his".
    if you && t.contains('?') && !third && !["he", "him", "his", "she", "her"].iter().any(|w| has_word(&ws, w)) {
        return true;
    }
    false
}

/// The roles a word asks for.
fn role_hit(world: &World, career: &Career, conv: &Conversation, t: &str) -> Vec<(usize, usize, Vec<usize>)> {
    let Some(room) = &conv.room else { return vec![] };
    let live: Vec<usize> = room.members.iter().enumerate().filter(|(_, m)| !m.left).map(|(i, _)| i).collect();
    let captain = super::chat::captain(world, career).map(Who::Player);
    let staff = |roles: &[StaffRole]| -> Vec<usize> {
        live.iter()
            .copied()
            .filter(|&i| matches!(room.members[i].who, Who::Staff(id) if world.staff.iter().any(|s| s.id == id && roles.contains(&s.role))))
            .collect()
    };
    let players = |pos: &[Position]| -> Vec<usize> {
        live.iter()
            .copied()
            .filter(|&i| matches!(room.members[i].who, Who::Player(id) if world.player(id).is_some_and(|p| pos.contains(&p.position))))
            .collect()
    };
    let by_age = |youngest: bool| -> Vec<usize> {
        let mut ps: Vec<(u32, usize)> = live
            .iter()
            .filter_map(|&i| if let Who::Player(id) = room.members[i].who { world.player(id).map(|p| (world.age(&p.person), i)) } else { None })
            .collect();
        ps.sort();
        if !youngest {
            ps.reverse();
        }
        ps.into_iter().take(1).map(|(_, i)| i).collect()
    };
    use Position::*;
    let table: Vec<(&[&str], Vec<usize>)> = vec![
        (&["captain", "skipper", "skip", "cap'n", "club captain"], live.iter().copied().filter(|&i| Some(room.members[i].who) == captain).collect()),
        (&["assistant", "assistant manager", "number two", "no. 2", "my number two"], staff(&[StaffRole::AssistantManager])),
        (&["coach", "coaches", "first-team coach"], staff(&[StaffRole::Coach, StaffRole::SetPieceCoach, StaffRole::FitnessCoach, StaffRole::GoalkeepingCoach])),
        (&["goalkeeping coach", "keeper coach", "gk coach"], staff(&[StaffRole::GoalkeepingCoach])),
        (&["fitness coach", "sports scientist", "fitness"], staff(&[StaffRole::FitnessCoach, StaffRole::SportsScientist, StaffRole::HeadOfSportsScience])),
        (&["physio", "physios", "medical", "doc", "doctor"], staff(&[StaffRole::Physio, StaffRole::HeadPhysio])),
        (&["scout", "scouts", "chief scout", "recruitment"], staff(&[StaffRole::Scout, StaffRole::ChiefScout, StaffRole::RecruitmentAnalyst])),
        (&["analyst", "analysts", "data", "numbers guy"], staff(&[StaffRole::Analyst, StaffRole::HeadPerformanceAnalyst, StaffRole::RecruitmentAnalyst])),
        (
            &["director", "director of football", "dof", "sporting director", "technical director"],
            staff(&[StaffRole::DirectorOfFootball, StaffRole::TechnicalDirector]),
        ),
        (&["youth coach", "academy", "head of youth"], staff(&[StaffRole::YouthCoach, StaffRole::HeadOfYouthDevelopment])),
        (&["set piece coach", "set-piece coach"], staff(&[StaffRole::SetPieceCoach])),
        (
            &["chairman", "chairwoman", "chair", "owner", "president", "mr chairman", "madam chair"],
            live.iter().copied().filter(|&i| matches!(room.members[i].who, Who::Owner(_))).collect(),
        ),
        (&["keeper", "keepers", "goalkeeper", "goalkeepers", "goalie", "gk"], players(&[GK])),
        (&["defenders", "back four", "back line", "centre-backs", "centre backs", "full-backs", "fullbacks", "defence"], players(&[LB, CB, RB])),
        (&["midfielders", "midfield", "engine room"], players(&[DM, CM, AM])),
        (&["strikers", "forwards", "attackers", "front line", "front three", "wingers"], players(&[LW, RW, ST])),
        (&["young lads", "youngsters", "kids", "young ones", "youngest"], by_age(true)),
        (&["senior players", "senior pros", "old heads", "veterans", "experienced lads"], by_age(false)),
    ];
    let mut out = Vec::new();
    for (words, members) in table {
        if members.is_empty() {
            continue;
        }
        for w in words {
            if let Some((s, e)) = find_name(t, w) {
                out.push((s, e, members.clone()));
                break;
            }
        }
    }
    out
}

/// The names someone answers to, longest first.
fn names_of(world: &World, career: &Career, who: Who) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(p) = person(world, who) {
        out.push(p.full_name().to_lowercase());
        out.push(p.last_name.to_lowercase());
        out.push(p.first_name.to_lowercase());
        for a in &p.aliases {
            out.push(a.to_lowercase());
        }
    } else {
        out.push(super::name(world, career, who).to_lowercase());
    }
    out.retain(|n| n.chars().count() >= 3);
    out.sort_by_key(|n| std::cmp::Reverse(n.len()));
    out.dedup();
    out
}

/// Who answers the player's line in a meeting. None outside a meeting.
pub fn address(world: &World, career: &Career, conv: &Conversation, text: &str, a: Approach) -> Option<Addressed> {
    address_with_film(world, career, conv, text, a, None)
}

/// Film-aware variant of [`address`]: routes attached Coach's Tape clips or minute-specific
/// questions to the clip's actor (if present) and prevents unused bench players from answering
/// questions about on-pitch match moments.
pub fn address_with_film(
    world: &World,
    career: &Career,
    conv: &Conversation,
    text: &str,
    a: Approach,
    film_ref: Option<&super::film::FilmMomentRef>,
) -> Option<Addressed> {
    let room = conv.room.as_ref()?;
    let live: Vec<usize> = room.members.iter().enumerate().filter(|(_, m)| !m.left).map(|(i, _)| i).collect();
    if live.is_empty() {
        return None;
    }
    let plain = mentions::plain(text);
    let t = plain.to_lowercase();
    let ws = words(&t);

    // Everyone named, with whether it was said to them.
    let mut named: Vec<(usize, usize, bool, How)> = Vec::new(); // (member, position, vocative, how)
    for m in mentions::parse(world, career, text) {
        let w = match m.kind {
            MentionKind::Player => Who::Player(m.id),
            MentionKind::Staff => Who::Staff(m.id),
            MentionKind::Owner => Who::Owner(m.id),
            _ => continue,
        };
        let Some(&i) = live.iter().find(|&&i| room.members[i].who == w) else { continue };
        let hits = find_all_names(&t, &m.label.to_lowercase());
        if let Some((s, _)) = hits.iter().copied().find(|&(s, e)| vocative(&t, s, e)) {
            if let Some(existing) = named.iter_mut().find(|(j, ..)| *j == i) {
                if !existing.2 {
                    *existing = (i, s, true, How::Mention);
                }
            } else {
                named.push((i, s, true, How::Mention));
            }
        } else if let Some((s, _)) = hits.first().copied() {
            if !named.iter().any(|(j, ..)| *j == i) {
                named.push((i, s, false, How::Mention));
            }
        } else if !named.iter().any(|(j, ..)| *j == i) {
            named.push((i, 0, true, How::Mention));
        }
    }
    // Plain names. A first name two people share is not enough.
    // Scan every occurrence so an earlier third-person reference ("since Leo's taking...")
    // never masks a later direct vocative ("—and Leo, are you fine with that?").
    let all_names: Vec<(usize, Vec<String>)> = live.iter().map(|&i| (i, names_of(world, career, room.members[i].who))).collect();
    for (i, names) in &all_names {
        if named.iter().any(|(j, _, v, _)| j == i && *v) {
            continue;
        }
        let mut best_voc: Option<usize> = None;
        let mut first_ref: Option<usize> = None;
        for n in names {
            let shared = all_names.iter().filter(|(j, ns)| j != i && ns.contains(n)).count() > 0;
            if shared {
                continue;
            }
            for (s, e) in find_all_names(&t, n) {
                if vocative(&t, s, e) {
                    best_voc = Some(best_voc.map_or(s, |prev| prev.min(s)));
                } else if first_ref.is_none() {
                    first_ref = Some(s);
                }
            }
        }
        if let Some(s) = best_voc {
            if let Some(existing) = named.iter_mut().find(|(j, ..)| j == i) {
                *existing = (*i, s, true, How::Name);
            } else {
                named.push((*i, s, true, How::Name));
            }
        } else if let Some(s) = first_ref {
            if !named.iter().any(|(j, ..)| j == i) {
                named.push((*i, s, false, How::Name));
            }
        }
    }
    // Roles and positions.
    for (s, e, members) in role_hit(world, career, conv, &t) {
        let voc = vocative(&t, s, e) || t.starts_with("the ") && t.contains('?');
        // Of a group ("the defenders"), the most outspoken answers.
        let pick = voice(world, career, conv, &members, &[], a);
        if !named.iter().any(|(j, ..)| *j == pick) {
            named.push((pick, s, voc, How::Role));
        }
    }
    named.sort_by_key(|(_, pos, ..)| *pos);
    let said_to: Vec<&(usize, usize, bool, How)> = named.iter().filter(|(_, _, v, _)| *v).collect();
    let referenced: Vec<usize> = named.iter().filter(|(_, _, v, _)| !*v).map(|(i, ..)| *i).collect();
    let group = GROUP_WORDS.iter().any(|g| has_phrase(&t, g.trim_end_matches(','))) && said_to.is_empty();

    // 1. Said to someone by name, @mention or role.
    //    - Two-part multi-person prompts ("Tyler, does he miss it — and Leo, are you fine?"):
    //      first vocative answers Question 1 first, then 1-hop handoff handles the second.
    //    - Back-to-back vocatives on one shared question ("Dave, Mike, what do you think?"):
    //      last vocative answers first.
    if !said_to.is_empty() {
        let two_part = said_to.len() >= 2 && {
            let p1 = said_to[0].1.min(t.len());
            let p2 = said_to[1].1.min(t.len());
            let between = if p2 >= p1 { &t[p1..p2] } else { "" };
            between.contains(['?', '.', '!', ';', '—', '–']) || words(between).len() >= 4
        };
        let &(i, _, _, how) = if two_part { said_to[0] } else { *said_to.last().unwrap() };
        return Some(Addressed { speaker: i, how, referenced, group: false });
    }
    // 2. Pinned in the room list.
    if !group {
        if let Some(i) = room.pinned.and_then(|w| live.iter().copied().find(|&i| room.members[i].who == w)) {
            return Some(Addressed { speaker: i, how: How::Pinned, referenced, group: false });
        }
    }
    // 2b. Attached Coach's Tape clip or referenced match-minute decision actor.
    if !group {
        if let Some(actor_id) = super::film::clip_actor_for_text(world, career, text, film_ref) {
            if let Some(i) = live.iter().copied().find(|&i| room.members[i].who == Who::Player(actor_id)) {
                return Some(Addressed { speaker: i, how: How::Subject, referenced, group: false });
            }
        }
    }
    // 3. The flow: a follow-up to whoever the player was just talking to, or
    //    an answer to the question someone just asked.
    if !group {
        let short = ws.len() <= 6;
        let follow = FOLLOW_UPS.iter().any(|f| t.trim().starts_with(f)) || (short && SECOND.iter().any(|w| has_word(&ws, w)));
        let asked_us = conv.turns.last().filter(|tu| !tu.user && tu.text.trim_end().ends_with('?')).and_then(|tu| tu.speaker.clone());
        if let Some(name) = asked_us {
            if let Some(&i) = live.iter().find(|&&i| room.members[i].name == name) {
                if referenced.is_empty() || referenced.contains(&i) {
                    return Some(Addressed { speaker: i, how: How::Flow, referenced, group: false });
                }
            }
        }
        if follow || SECOND.iter().any(|w| has_word(&ws, w)) && referenced.is_empty() {
            if let Some(i) = room.addressed.and_then(|w| live.iter().copied().find(|&i| room.members[i].who == w)) {
                return Some(Addressed { speaker: i, how: How::Flow, referenced, group: false });
            }
        }
    }
    // 4. The subject suits someone's job.
    if !group {
        let wanted: &[StaffRole] = match a {
            Approach::AskReport | Approach::ScoutRequest => &[StaffRole::Scout, StaffRole::ChiefScout, StaffRole::Analyst, StaffRole::RecruitmentAnalyst],
            Approach::DiscussTactics => &[StaffRole::AssistantManager, StaffRole::Manager, StaffRole::Coach, StaffRole::SetPieceCoach],
            Approach::AskBudget => &[StaffRole::DirectorOfFootball, StaffRole::TechnicalDirector],
            _ => &[],
        };
        let fits: Vec<usize> = live
            .iter()
            .copied()
            .filter(|&i| matches!(room.members[i].who, Who::Staff(id) if world.staff.iter().any(|s| s.id == id && wanted.contains(&s.role))))
            .collect();
        if !fits.is_empty() {
            let i = voice(world, career, conv, &fits, &referenced, a);
            return Some(Addressed { speaker: i, how: How::Subject, referenced, group: false });
        }
        // The owner fields money questions in a board meeting.
        if matches!(a, Approach::AskBudget | Approach::AskSupport | Approach::Confident) {
            if let Some(&i) = live.iter().find(|&&i| matches!(room.members[i].who, Who::Owner(_))) {
                return Some(Addressed { speaker: i, how: How::Subject, referenced, group: false });
            }
        }
    }
    // 5. To the room: whoever has most to say answers, the lead more often
    //    than not, but not every time. Someone just talked about is keen to
    //    answer. On match-film questions, restrict to players who actually played.
    let pool: Vec<usize> = if let Some(played_ids) = super::film::match_participants(career, text, film_ref) {
        let played_live: Vec<usize> = live
            .iter()
            .copied()
            .filter(|&i| matches!(room.members[i].who, Who::Player(id) if played_ids.contains(&id)))
            .collect();
        if played_live.is_empty() { live.clone() } else { played_live }
    } else {
        live.clone()
    };
    let i = voice(world, career, conv, &pool, &referenced, a);
    let how = if live.len() > 1 && (group || matches!(room.base, Kind::Team)) { How::Group } else { How::Lead };
    Some(Addressed { speaker: i, how, referenced, group })
}

/// Of `among`, who speaks up: the outspoken, the confident and whoever
/// leads, less so whoever just spoke, more so anyone just talked about.
pub fn voice(world: &World, career: &Career, conv: &Conversation, among: &[usize], referenced: &[usize], a: Approach) -> usize {
    let Some(room) = &conv.room else { return among.first().copied().unwrap_or(0) };
    if among.len() <= 1 {
        return among.first().copied().unwrap_or(0);
    }
    let last = room.last_speaker;
    let weights: Vec<f64> = among
        .iter()
        .map(|&i| {
            let m = &room.members[i];
            let p = traits(world, m.who);
            let mut w = 1.0 + f64::from(t(&p, |p| p.extroversion)) / 30.0 + f64::from(t(&p, |p| p.self_confidence)) / 40.0;
            if m.who == room.lead {
                w += 2.0;
            }
            if referenced.contains(&i) {
                w += 3.0;
            }
            if last == Some(m.who) {
                w *= 0.3;
            }
            if m.strain >= 2 {
                w *= 0.2;
            }
            // Criticism of the group: the hot-heads answer back.
            if matches!(a, Approach::Demand | Approach::Criticise) && t(&p, |p| p.temperament) <= 35 {
                w += 1.5;
            }
            w
        })
        .collect();
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("voice-{}-{}", conv.id, conv.turns.len())));
    among[rng.weighted_index(&weights)]
}

// --------------------------------------------------------------- asides

/// Someone else chipping in after the answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Aside {
    pub member: usize,
    /// Template key, and what the line should say (for a model).
    pub key: &'static str,
    pub gist: &'static str,
    /// Their happiness change.
    pub mood: i32,
}

fn positive(t: &str) -> bool {
    ["well done", "great", "proud", "brilliant", "excellent", "good job", "impressed", "fantastic", "superb", "outstanding", "class", "credit to", "player of"]
        .iter()
        .any(|w| t.contains(w))
}

fn negative(t: &str) -> bool {
    [
        "poor",
        "lazy",
        "not good enough",
        "disappoint",
        "sloppy",
        "unacceptable",
        "useless",
        "awful",
        "terrible",
        "let us down",
        "let me down",
        "mistake",
        "error",
        "embarrass",
        "dropped",
        "drop him",
        "drop her",
    ]
    .iter()
    .any(|w| t.contains(w))
}

/// Whether someone else chips in after `speaker` answered.
pub fn aside(world: &World, career: &Career, conv: &Conversation, who: &Addressed, text: &str, a: Approach) -> Option<Aside> {
    let room = conv.room.as_ref()?;
    if conv.patience <= 1 {
        return None;
    }
    let live: Vec<usize> = room.members.iter().enumerate().filter(|(i, m)| !m.left && *i != who.speaker && m.strain < 2).map(|(i, _)| i).collect();
    if live.is_empty() {
        return None;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("aside-{}-{}", conv.id, conv.turns.len())));
    let tl = mentions::plain(text).to_lowercase();
    let bad = matches!(a, Approach::Criticise | Approach::Demand | Approach::BlamePlayers) || negative(&tl);
    let good = matches!(a, Approach::Praise) || positive(&tl);
    let last_aside = conv.turns.iter().rev().take(2).any(|t| !t.user && t.tone.as_deref() == Some("aside"));
    if last_aside {
        return None;
    }
    // Someone talked about in front of everyone.
    for &i in &who.referenced {
        if !live.contains(&i) {
            continue;
        }
        let p = traits(world, room.members[i].who);
        if bad && rng.chance(0.55 + f64::from(100 - t(&p, |p| p.temperament)) / 200.0) {
            return Some(Aside { member: i, key: "aside_defend", gist: "stung at being criticised in front of everyone, defends themselves", mood: -3 });
        }
        if good && rng.chance(0.45) {
            return Some(Aside { member: i, key: "aside_thanks", gist: "pleased at the praise, a little embarrassed", mood: 2 });
        }
    }
    let pick = |rng: &mut Rng, test: &dyn Fn(&Personality) -> f64| -> Option<usize> {
        let w: Vec<f64> = live.iter().map(|&i| test(&traits(world, room.members[i].who)).max(0.0)).collect();
        (w.iter().sum::<f64>() > 0.0).then(|| live[rng.weighted_index(&w)])
    };
    let team = matches!(room.base, Kind::Team);
    if team && matches!(a, Approach::Demand) {
        if rng.chance(0.25) {
            if let Some(i) = pick(&mut rng, &|p| f64::from((45 - t(p, |p| p.temperament)).max(0) + (t(p, |p| p.competitiveness) - 60).max(0))) {
                return Some(Aside { member: i, key: "aside_push", gist: "pushes back a little: it is not all on the players", mood: -1 });
            }
        }
        if rng.chance(0.35) {
            if let Some(i) = pick(&mut rng, &|p| f64::from((t(p, |p| p.professionalism) - 55).max(0) + (t(p, |p| p.self_confidence) - 55).max(0))) {
                return Some(Aside { member: i, key: "aside_back", gist: "backs the manager and tells the others to listen", mood: 0 });
            }
        }
    }
    if team && matches!(a, Approach::Motivate | Approach::Praise) && rng.chance(0.35) {
        if let Some(i) = pick(&mut rng, &|p| f64::from((t(p, |p| p.extroversion) - 45).max(0))) {
            return Some(Aside { member: i, key: "aside_rally", gist: "rallies the others, full of energy", mood: 1 });
        }
    }
    if !team && matches!(a, Approach::AskBudget | Approach::AskSupport | Approach::DiscussTactics | Approach::AskReport | Approach::ChallengeRating) {
        if rng.chance(0.24) {
            if let Some(i) = pick(&mut rng, &|p| f64::from((t(p, |p| p.self_confidence) - 50).max(0) + (60 - t(p, |p| p.cooperativeness)).max(0) + 5)) {
                return Some(Aside {
                    member: i,
                    key: "aside_counter",
                    gist: "respectfully pushes back or offers a contrasting perspective to what the previous speaker just said",
                    mood: 0,
                });
            }
        }
        if rng.chance(0.32) {
            if let Some(i) = pick(&mut rng, &|p| f64::from((t(p, |p| p.cooperativeness) - 45).max(0) + 5)) {
                return Some(Aside { member: i, key: "aside_support_tactical", gist: "adds a supporting point from their own area, building on the previous speaker", mood: 0 });
            }
        }
    }
    // Two-player mediation or small-group office chat: let the other person react directly to what was just said.
    if !team && room.members.len() == 2 && live.len() == 1 && rng.chance(0.55) {
        let other = live[0];
        let gist = if bad {
            "reacts directly to the tension between them and the speaker"
        } else {
            "chimes in directly in response to what their teammate just said"
        };
        return Some(Aside { member: other, key: if bad { "aside_counter" } else { "aside_support" }, gist, mood: 0 });
    }
    // The joker, now and then, when things are not serious.
    if gravity(world, career, conv) <= 1 && rng.chance(0.1) {
        if let Some(i) = pick(&mut rng, &|p| f64::from((t(p, |p| p.extroversion) - 60).max(0) + (55 - t(p, |p| p.professionalism)).max(0))) {
            return Some(Aside { member: i, key: "aside_joke", gist: "cracks a light joke to ease the mood", mood: 1 });
        }
    }
    None
}

// ------------------------------------------------------------- patience

/// How serious the talk is, 0 to 3. People sit through more of a serious
/// meeting before they show they have had enough.
pub fn gravity(world: &World, career: &Career, conv: &Conversation) -> i32 {
    let mut g = 0;
    if conv.urgent {
        g += 1;
    }
    if agenda::crisis(world, career).is_some() {
        g += 1;
    }
    if matches!(conv.room.as_ref().map(|r| r.base), Some(Kind::Owner { .. })) {
        g += 1;
    }
    if conv.request.is_some() {
        g += 1;
    }
    if matches!(conv.subject, Subject::Contract | Subject::Discipline | Subject::Welfare | Subject::Transfer) {
        g += 1;
    }
    g.min(3)
}

/// How many more exchanges past empty someone sits through before they go.
pub fn tolerance(world: &World, career: &Career, who: Who, gravity: i32) -> i32 {
    let p = traits(world, who);
    let mut tol = 1 + gravity;
    if t(&p, |p| p.patience) >= 65 {
        tol += 1;
    }
    if t(&p, |p| p.patience) <= 30 {
        tol -= 1;
    }
    if t(&p, |p| p.professionalism) >= 70 {
        tol += 1;
    }
    if t(&p, |p| p.temperament) <= 30 {
        tol -= 1;
    }
    let rel = relations::get(world, career, who, Who::User);
    if rel.trust >= 40 {
        tol += 1;
    } else if rel.trust <= -30 {
        tol -= 1;
    }
    tol.clamp(0, 5)
}

/// True when patience is genuinely running low (proportional to max and with a
/// 1-turn grace period so short talks like phone calls do not warn on turn 1
/// unless tension is already high).
pub fn is_running_low(patience: i32, patience_max: i32, user_turns: usize, tension: i32) -> bool {
    if tension >= 3 {
        return true;
    }
    if user_turns < 2 {
        return false;
    }
    let max = patience_max.max(1);
    patience <= 1 || patience * 4 <= max
}

/// What someone does once their patience has run out.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Reaction {
    /// "Good chat boss, I'll let you get on." (Amicable time wrap-up, no penalty.)
    WarmWrap,
    /// "Boss, I think we should wrap this up."
    Nudge,
    /// Asks again, more firmly.
    Insist,
    /// Goes quiet: arms folded, one-word answers.
    Sulk,
    /// Politely excuses themselves and leaves.
    Excuse,
    /// Walks out angrily.
    Storm,
    /// The chair (the owner, the lead) closes the meeting.
    Close,
    /// On the phone: wraps up the call politely.
    HangUp,
}

impl Reaction {
    /// The person leaves (or the talk ends).
    pub fn leaves(self) -> bool {
        matches!(self, Reaction::Excuse | Reaction::Storm | Reaction::Close | Reaction::HangUp)
    }

    /// Their state, for the room list.
    pub fn state(self) -> &'static str {
        match self {
            Reaction::WarmWrap => "ready to wrap up",
            Reaction::Nudge | Reaction::Insist => "wants to wrap up",
            Reaction::Sulk => "sulking",
            Reaction::Excuse => "excused themselves",
            Reaction::Storm => "stormed out",
            Reaction::Close => "closed the meeting",
            Reaction::HangUp => "ended the call",
        }
    }
}

/// `strain`: how many exchanges past empty (1 = it just ran out).
pub fn react(world: &World, career: &Career, who: Who, strain: u8, gravity: i32, phone: bool, chair: bool) -> Reaction {
    let p = traits(world, who);
    let tol = tolerance(world, career, who, gravity);
    let hot = t(&p, |p| p.temperament) <= 38;
    let strain = i32::from(strain);
    if phone {
        return if strain == 1 && tol > 0 { Reaction::Nudge } else { Reaction::HangUp };
    }
    if strain == 1 {
        return if tol > 0 {
            Reaction::Nudge
        } else if chair {
            Reaction::Close
        } else if hot {
            Reaction::Storm
        } else {
            Reaction::Excuse
        };
    }
    if strain <= tol {
        return if hot || t(&p, |p| p.professionalism) < 50 || t(&p, |p| p.resilience) < 40 { Reaction::Sulk } else { Reaction::Insist };
    }
    if chair {
        Reaction::Close
    } else if hot || t(&p, |p| p.impulsiveness) >= 70 {
        Reaction::Storm
    } else {
        Reaction::Excuse
    }
}

/// What the reaction costs: happiness for players, trust for everyone, a
/// memory when they leave. Returns a note for the transcript.
pub fn cost(world: &World, career: &mut Career, who: Who, r: Reaction, meeting: Option<&str>) {
    if r == Reaction::WarmWrap {
        return;
    }
    let (mood, trust, respect) = match r {
        Reaction::WarmWrap => (0, 0, 0),
        Reaction::Nudge => (-1, 0, 0),
        Reaction::Insist => (-1, -1, 0),
        Reaction::Sulk => (-3, -1, 0),
        Reaction::Excuse | Reaction::HangUp => (-3, -2, 0),
        Reaction::Close => (0, -2, -1),
        Reaction::Storm => (-7, -5, -2),
    };
    if let Who::Player(p) = who {
        career.talk.shift_mood(p, mood);
    }
    if trust != 0 || respect != 0 {
        relations::adjust(career, who, Who::User, trust, respect, 0);
    }
    let what = meeting.map(|m| m.to_lowercase()).unwrap_or_else(|| "a talk".into());
    match r {
        Reaction::Storm => memory::note(world, career, who, memory::Kind::Row, &[Who::User], &format!("walked out of {what}; it dragged on and on"), -4, 7),
        Reaction::Excuse | Reaction::HangUp | Reaction::Close => {
            memory::note(world, career, who, memory::Kind::Talk, &[Who::User], &format!("{what} went on far too long"), -2, 4)
        }
        Reaction::Sulk => memory::note(world, career, who, memory::Kind::Talk, &[Who::User], &format!("sat through {what} fed up"), -1, 3),
        _ => {}
    }
    if r == Reaction::Storm {
        if let Some(m) = meeting {
            let name = super::name(world, career, who);
            let club = career.club_id;
            let d = super::facts::Draft::new(
                super::facts::Topic::Morale,
                super::facts::Scope::Group(super::facts::Group::Dressing(club)),
                3,
                format!("{name} stormed out of a {}.", m.to_lowercase()),
            )
            .about(who)
            .club(club);
            career.talk.add(career.date, d);
        }
    }
}

/// A line for the reaction, said by the person.
pub fn line(r: Reaction, who: Who, room: bool, seed: u64) -> &'static str {
    let player = matches!(who, Who::Player(_));
    let lines: &[&str] = match (r, room, player) {
        (Reaction::WarmWrap, true, true) => &[
            "Good chat, boss — I think we're all on the same page. Shall we get back out to the pitch?",
            "Appreciate that, gaffer. Plenty to work with — happy to wrap up there whenever you are.",
        ],
        (Reaction::WarmWrap, true, false) => &[
            "Productive session. I think we have our actions clear — happy to wrap up whenever you're ready.",
            "Good talk, boss. We've covered the key points if you'd like to draw a line under it.",
        ],
        (Reaction::WarmWrap, false, true) => &[
            "Appreciate you making time, boss. I'll get back out to the lads whenever you're done.",
            "Good chat, gaffer — feel much clearer now. Ready to wrap up if that's everything.",
        ],
        (Reaction::WarmWrap, false, false) => &[
            "Good chat — happy to leave it there whenever you're ready.",
            "Thanks for the time. Let me know if there's anything else before I head off.",
        ],
        (Reaction::Nudge, true, true) => &[
            "Boss, I think we should conclude the meeting now. The lads are flagging.",
            "Gaffer, with respect, can we wrap this up? We've been here a while.",
            "Boss, I think everyone's got the message. Shall we call it there?",
        ],
        (Reaction::Nudge, true, false) => &[
            "I think we've covered the ground. Shall we draw a line under it?",
            "Can I suggest we wrap up? We're starting to go round in circles.",
            "Let's agree the actions and finish there, shall we?",
        ],
        (Reaction::Nudge, false, true) => {
            &["Boss, can we leave it there? I need to get to the physio.", "Is that everything, gaffer? I've got a session in a bit."]
        }
        (Reaction::Nudge, false, false) => {
            &["I'll need to get on shortly, just so you know.", "Can we start wrapping up? I've got something at the top of the hour."]
        }
        (Reaction::Insist, _, _) => &["I really think we should finish now.", "Seriously, we need to stop here.", "We're going over old ground. Let's finish."],
        (Reaction::Sulk, _, true) => &["Fine.", "Whatever you say, boss.", "Yeah. Okay.", "If you say so."],
        (Reaction::Sulk, _, false) => &["Noted.", "If that's what you want.", "Fine."],
        (Reaction::Excuse, true, _) => &[
            "Sorry, I'm going to have to excuse myself. I'll catch up with you after.",
            "I'll leave you to it. There's somewhere I need to be.",
            "You'll have to excuse me. I'll pick up the rest later.",
        ],
        (Reaction::Excuse, false, _) => {
            &["Look, I need to get on. Let's pick this up another time.", "I've got to go. We'll talk again.", "I'm sorry, I have to leave it there."]
        }
        (Reaction::Storm, _, _) => &["I've heard enough of this.", "No. I'm not sitting here for this.", "Unbelievable. I'm done."],
        (Reaction::Close, _, _) => &[
            "Right. I think we'll leave it there for today.",
            "That's enough for one sitting. We'll stop here.",
            "Let's close the meeting. We've all got work to do.",
        ],
        (Reaction::HangUp, _, _) => &[
            "Listen, I've got another call coming in. Let's speak soon.",
            "I'm going to have to go, sorry. We'll talk again.",
            "Right, I need to jump off. Speak later.",
        ],
    };
    lines[(seed % lines.len() as u64) as usize]
}

/// What the player sees when someone reacts (face to face only; a call
/// has no body language).
pub fn sight(r: Reaction, name: &str, phone: bool) -> String {
    match (r, phone) {
        (Reaction::WarmWrap, true) => format!("{name} sounds satisfied and ready to wrap up the call."),
        (Reaction::WarmWrap, false) => format!("{name} looks content and ready to wrap things up."),
        (Reaction::Nudge, true) => format!("{name} sounds keen to get off the phone."),
        (Reaction::Insist, true) => format!("{name} is clearly trying to end the call."),
        (Reaction::Nudge, false) => format!("{name} wants to wrap things up."),
        (Reaction::Insist, false) => format!("{name} insists it is time to finish."),
        (Reaction::Sulk, _) => format!("{name} has gone quiet and is sulking."),
        (Reaction::Excuse, _) => format!("{name} excused themselves and left."),
        (Reaction::Storm, _) => format!("{name} stormed out."),
        (Reaction::Close, _) => format!("{name} closed the meeting."),
        (Reaction::HangUp, _) => format!("{name} ended the call."),
    }
}

/// A hint that patience is running low, face to face, picked to suit the
/// person. On the phone the player only hears it.
pub fn running_low(world: &World, who: Who, name: &str, phone: bool, seed: u64) -> String {
    if phone {
        let l = ["{n} sounds a little hurried.", "{n}'s answers are getting shorter.", "You can hear {n} is busy."];
        return l[(seed % l.len() as u64) as usize].replace("{n}", name);
    }
    let p = traits(world, who);
    let l: &[&str] = if t(&p, |p| p.temperament) <= 38 {
        &["{n} is drumming their fingers on the table.", "{n} is starting to look irritated.", "{n} sighs loudly."]
    } else if t(&p, |p| p.extroversion) >= 60 {
        &["{n} keeps glancing at the door.", "{n} is shifting in their seat.", "{n} checks their phone."]
    } else {
        &["{n} is glancing at the clock.", "{n}'s attention is drifting.", "{n} has started tidying their notes."]
    };
    l[(seed % l.len() as u64) as usize].replace("{n}", name)
}

/// A room-level hint, once the whole room is getting restless.
pub fn restless(seed: u64) -> &'static str {
    let l = ["There is some shuffling of chairs.", "The room is getting restless.", "A few people exchange looks.", "Someone stifles a yawn."];
    l[(seed % l.len() as u64) as usize]
}

/// The fallback line for an aside.
pub fn aside_line(key: &str, seed: u64) -> &'static str {
    let l: &[&str] = match key {
        "aside_defend" => &[
            "With respect, boss, I wasn't the only one out there.",
            "That's a bit harsh. I've been giving everything.",
            "Can we talk about that one to one, gaffer? Not like this.",
            "I know I can do better. I don't need it in front of everyone, though.",
        ],
        "aside_thanks" => &["Cheers, boss. Means a lot.", "Thanks, gaffer. I'll keep it going.", "Appreciate that. The lads helped, to be fair."],
        "aside_push" => &["It's not all on us, though, is it?", "We're doing what we're told, boss.", "Some of that's fair. Not all of it."],
        "aside_back" => &["He's right, lads. We all know it.", "Listen to the gaffer. We've been off it.", "No excuses. It's on us to fix it."],
        "aside_rally" => &["Come on then! Let's have it!", "That's it, lads. Saturday, we go for them!", "Yes! Let's show them!"],
        "aside_support" => {
            &["For what it's worth, I'd back that.", "I agree with that — we all need to pull the same way.", "Fair point. We need to be clear on our standards."]
        }
        "aside_support_tactical" => {
            &["For what it's worth, I'd back that.", "From my side, I agree. The numbers say the same.", "I'd add one thing: we need to plan it properly."]
        }
        "aside_counter" => &[
            "I see it slightly differently — we shouldn't rush that.",
            "Hold on, from my side there's another angle to consider.",
            "With respect, I'm not completely sure that's the whole picture.",
        ],
        "aside_joke" => &[
            "Does this mean double sessions? Asking for a friend.",
            "As long as nobody makes me run the hill again.",
            "Can we get the coffee machine fixed while we're at it?",
        ],
        _ => &["Hm."],
    };
    l[(seed % l.len() as u64) as usize]
}

/// Whether a meeting member is the chair (owner in a board meeting, the lead
/// in a club meeting).
pub fn chair(conv: &Conversation, who: Who) -> bool {
    match &conv.room {
        Some(r) => r.lead == who && !matches!(r.base, Kind::Team),
        None => matches!(conv.kind, Kind::Owner { .. }),
    }
}

pub fn phone(conv: &Conversation) -> bool {
    conv.method == Method::Phone
}
