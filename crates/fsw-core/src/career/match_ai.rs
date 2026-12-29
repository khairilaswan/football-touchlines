//! AI-led match day. With AI on, the language model reads the moment and
//! what the manager said, writes the answers, and decides how it lands:
//! team talks before kick-off, at half time and after the final whistle,
//! typed touchline shouts, someone else's speech to the team, and a word with
//! a substitute. The game says what may change and how far (the caps here,
//! editable in the Developer Studio) and applies the verdict inside them. A
//! verdict it cannot read changes nothing; a model that does not answer
//! leaves the game's own rules in charge, as with AI off.
//!
//! What changes uses the surfaces FM players know: the team's mood (plus
//! fire and focus during a match) and each player's morale. The numbers stay
//! hidden. Quick shout buttons and the bench buttons stay instant, on rules.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::bench::Ask;
use super::live::LiveSession;
use super::teamtalk::{self as tt, Extra, Guest, Phase, Said};
use super::Career;
use crate::matchsim::engine::{MatchCommand, Shout};
use crate::model::{Id, World};
use crate::talk::prompt::{self, Prompt};
use crate::talk::{voice, Who};

crate::knobs! {
    KNOBS in "verdict_match", group "ai", section "AI-led match day";
    /// 1 = with AI on, the model decides how team talks, typed shouts, guest speeches and words with substitutes land (inside the caps here); 0 = the game's own rules decide, as with AI off.
    pub AI_DECIDES: u8 = 1 => [0, 1];
    /// Most one line of a dressing-room talk can move the team's mood, fire or focus, in tenths of the full scale.
    pub TALK_TEAM_LINE: i32 = 6 => [0, 10];
    /// Most a whole dressing-room talk (one break) can move the team's mood, fire or focus, in tenths.
    pub TALK_TEAM_BREAK: i32 = 9 => [0, 20];
    /// Most one line can move a single player's morale in a talk, in tenths.
    pub TALK_PLAYER_LINE: i32 = 6 => [0, 10];
    /// Most a whole break can move a single player's morale, in tenths.
    pub TALK_PLAYER_BREAK: i32 = 8 => [0, 20];
    /// Most a typed touchline shout can move the team's mood, fire or focus, in tenths (less when the last shout was recent).
    pub SHOUT_TEAM: i32 = 5 => [0, 10];
    /// Most a typed touchline shout can move one player's morale, in tenths.
    pub SHOUT_PLAYER: i32 = 5 => [0, 10];
    /// Most the post-match talk can move the team's morale for the week ahead (mood points, -100..100), per line.
    pub FULL_TIME_TEAM_LINE: i32 = 4 => [0, 20];
    /// Most the whole post-match talk can move the team's morale (mood points).
    pub FULL_TIME_TEAM: i32 = 6 => [0, 30];
    /// Most the post-match talk can move one player's morale (mood points), over the whole talk.
    pub FULL_TIME_PLAYER: i32 = 9 => [0, 30];
    /// Most someone else's speech can move the team's mood, in tenths, before his weight in the room scales it.
    pub GUEST_TEAM: i32 = 6 => [0, 10];
    /// Most someone else's speech can move one player's morale, in tenths, before his weight scales it.
    pub GUEST_PLAYER: i32 = 4 => [0, 10];
    /// Most a word before going on can lift (or knock) a substitute, in tenths.
    pub SUB_LIFT: i32 = 6 => [0, 10];
}

/// Whether the model decides (when AI is on).
pub fn ai_decides() -> bool {
    AI_DECIDES() == 1
}

fn tone_key(s: Shout) -> &'static str {
    match s {
        Shout::Encourage => "encourage",
        Shout::Praise => "praise",
        Shout::DemandMore => "demand_more",
        Shout::Rage => "rage",
        Shout::FireUp => "fire_up",
        Shout::CalmDown => "calm_down",
        Shout::Focus => "focus",
    }
}

fn read_tone_key(v: &Value) -> Option<Shout> {
    let t = v.as_str()?.trim().to_lowercase().replace([' ', '-'], "_");
    [Shout::Encourage, Shout::Praise, Shout::DemandMore, Shout::FireUp, Shout::CalmDown, Shout::Focus, Shout::Rage].into_iter().find(|s| tone_key(*s) == t)
}

fn num(v: &Value) -> Option<f32> {
    match v {
        Value::Number(n) => n.as_f64().map(|x| x as f32),
        Value::String(s) => s.trim().trim_start_matches('+').parse::<f32>().ok(),
        _ => None,
    }
    .filter(|x| x.is_finite())
}

/// The JSON object in a model's answer (thinking stripped), if any.
pub fn json_in(raw: &str) -> Option<Value> {
    let s = crate::talk::model_text::strip_thinking(raw);
    crate::talk::model_text::find_json::<Value>(&s, Value::is_object)
}

/// Finds a player in the roster by a name the model wrote (full name or
/// surname, any case).
fn find(roster: &[(Id, String)], name: &str) -> Option<Id> {
    let n = name.trim().trim_matches('@').trim();
    roster
        .iter()
        .find(|(_, r)| r.eq_ignore_ascii_case(n))
        .or_else(|| roster.iter().find(|(_, r)| r.split_whitespace().last().is_some_and(|l| l.eq_ignore_ascii_case(n))))
        .map(|(id, _)| *id)
}

/// The players the talk reaches, by name, for the model's per-player
/// changes: one player for a one-to-one, otherwise everyone who has played
/// (and at a break, the substitutes too).
pub fn roster(world: &World, career: &Career, session: &LiveSession, phase: Phase, player: Option<Id>) -> Vec<(Id, String)> {
    let ids: Vec<Id> = match player {
        Some(p) => vec![p],
        None => {
            let snap = session.snapshot();
            let side = session.side();
            let mut v: Vec<Id> = snap.players.iter().filter(|p| usize::from(p.team) == side && (p.on_pitch || p.minutes > 0)).map(|p| p.id).collect();
            if matches!(phase, Phase::PreMatch | Phase::HalfTime) {
                for id in tt::squad(session) {
                    if !v.contains(&id) {
                        v.push(id);
                    }
                }
            }
            if v.is_empty() {
                v = tt::squad(session);
            }
            v
        }
    };
    ids.into_iter().map(|i| (i, crate::talk::name(world, career, Who::Player(i)))).collect()
}

/// One short line per player for the model: role, today's game, character
/// and how he feels.
fn roster_lines(world: &World, career: &Career, session: &LiveSession, phase: Phase, roster: &[(Id, String)]) -> String {
    roster_lines_at(world, career, session, phase, roster, None)
}

fn roster_lines_at(world: &World, career: &Career, session: &LiveSession, phase: Phase, roster: &[(Id, String)], at_frame: Option<u32>) -> String {
    let snap = session.snapshot_at(at_frame);
    let mut out = String::new();
    for (id, name) in roster.iter().take(20) {
        let mut bits: Vec<String> = Vec::new();
        if let Some(p) = world.player(*id) {
            bits.push(format!("{:?}", p.position));
        }
        if let Some(lp) = snap.players.iter().find(|p| p.id == *id) {
            if phase != Phase::PreMatch && (lp.minutes > 0 || lp.on_pitch) {
                bits.push(format!("rating {:.1}", lp.rating));
                if lp.goals > 0 {
                    bits.push(format!("{} goal(s)", lp.goals));
                }
                if lp.assists > 0 {
                    bits.push(format!("{} assist(s)", lp.assists));
                }
                if lp.yellow > 0 {
                    bits.push("booked".into());
                }
            }
        } else if phase != Phase::PreMatch {
            bits.push("on the bench".into());
        }
        bits.push(tt::temper_text(tt::temper(world, career, *id)).to_string());
        bits.push(tt::mood_text(career.talk.mood(*id)).to_string());
        out.push_str(&format!("- {name} ({})\n", bits.join("; ")));
    }
    out
}

// ------------------------------------------------------------------ team talks and typed shouts

/// The model's verdict on a talk, in tenths (during a match) or mood points
/// (after it), before the caps, plus any tactical or dark-arts player orders.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TalkVerdict {
    pub tone: Option<Shout>,
    pub team_mood: f32,
    pub fire: f32,
    pub focus: f32,
    pub players: Vec<(Id, f32)>,
    #[serde(default)]
    pub orders: Vec<(Id, crate::tactics::PlayerOrder)>,
}

/// On-pitch opposition players `(id, name, shirt_number, yellow_cards)` for targeted shouts.
pub fn opp_roster(world: &World, career: &Career, session: &LiveSession) -> Vec<(Id, String, u8, u8)> {
    let snap = session.snapshot();
    let opp_side = 1 - session.side();
    snap.players
        .iter()
        .filter(|p| usize::from(p.team) == opp_side && p.on_pitch)
        .map(|p| (p.id, crate::talk::name(world, career, Who::Player(p.id)), p.number, p.yellow))
        .collect()
}

fn find_opp(opps: &[(Id, String, u8, u8)], raw: &str) -> Option<Id> {
    let q = raw.trim();
    if q.is_empty() {
        return None;
    }
    // Match by shirt number like "#10", "no. 6", or "10".
    let digits: String = q.chars().filter(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() && (q.contains('#') || q.to_lowercase().contains("no") || q.chars().all(|c| c.is_ascii_digit())) {
        if let Ok(num) = digits.parse::<u8>() {
            if let Some(hit) = opps.iter().find(|o| o.2 == num) {
                return Some(hit.0);
            }
        }
    }
    let ql = q.to_lowercase();
    opps.iter()
        .find(|o| o.1.to_lowercase() == ql)
        .or_else(|| opps.iter().find(|o| o.1.split_whitespace().last().is_some_and(|s| s.to_lowercase() == ql)))
        .or_else(|| opps.iter().find(|o| o.1.to_lowercase().contains(&ql) || ql.contains(&o.1.split_whitespace().last().unwrap_or("").to_lowercase())))
        .map(|o| o.0)
}

fn parse_order_kind(kind: &str, target: Option<Id>) -> Option<crate::tactics::PlayerOrder> {
    use crate::tactics::PlayerOrder as O;
    match kind.trim().to_lowercase().replace([' ', '-'], "_").as_str() {
        "man_mark" | "mark" | "mark_player" => Some(O::ManMark { target: target? }),
        "close_down" | "press_player" => Some(O::CloseDown { target: target? }),
        "provoke" | "wind_up" | "bait" => Some(O::Provoke { target: target? }),
        "rough_up" | "physical" | "hard_on" => Some(O::RoughUp { target: target? }),
        "reckless" | "injure" | "hurt" | "hunt" | "take_out" => Some(O::Reckless { target: target? }),
        "isolate" | "target_weak_link" | "target" => Some(O::Isolate { target: target? }),
        "shoot_on_sight" | "shoot" => Some(O::ShootOnSight),
        "take_them_on" | "dribble" => Some(O::TakeThemOn),
        "keep_it_simple" | "simple" => Some(O::KeepItSimple),
        "get_forward" | "attack" | "push_up" => Some(O::GetForward),
        "hold_position" | "hold" => Some(O::HoldPosition),
        "stay_back" | "sit_back" | "defend" => Some(O::StayBack),
        "press_more" | "press" => Some(O::PressMore),
        "tackle_harder" | "get_stuck_in" => Some(O::TackleHarder),
        "ease_off" | "stay_on_feet" | "be_careful" => Some(O::EaseOff),
        "draw_fouls" | "dive" | "go_down" => Some(O::DrawFouls),
        "time_waste" | "waste_time" | "kill_clock" => Some(O::TimeWaste),
        "switch_wings" | "swap_wings" => Some(O::SwitchWings),
        "push_hard" | "burst" | "all_out" | "give_everything" => Some(O::PushHard),
        "conserve_energy" | "conserve" | "save_legs" | "pace_yourself" => Some(O::ConserveEnergy),
        "clear" | "reset" => Some(O::Clear),
        _ => None,
    }
}

/// Deterministic parser for clear natural-language tactical & dark-arts shouts so
/// typed orders work even with AI off (or when the model forgets structured JSON).
pub fn parse_natural_orders(
    roster: &[(Id, String)],
    opps: &[(Id, String, u8, u8)],
    one: Option<Id>,
    text: &str,
) -> Vec<(Id, crate::tactics::PlayerOrder)> {
    use crate::tactics::PlayerOrder as O;
    let low = text.to_lowercase();
    // Pick own player: explicit one-to-one target, or named in text, else first outfielder if clear single target.
    let mut actor = one;
    if actor.is_none() {
        for (id, name) in roster {
            let nl = name.to_lowercase();
            let last = nl.split_whitespace().last().unwrap_or(&nl);
            if (!nl.is_empty() && low.contains(&nl)) || (last.len() >= 3 && low.contains(last)) {
                actor = Some(*id);
                break;
            }
        }
    }
    // Find opponent mentioned by #number or surname/full name (or fallback to booked opponent when provoking).
    let mut opp_target: Option<Id> = None;
    for (id, name, num, _) in opps {
        let nl = name.to_lowercase();
        let last = nl.split_whitespace().last().unwrap_or(&nl);
        let hash = format!("#{num}");
        let no_space = format!("no {num}");
        let no_dot = format!("no.{num}");
        if low.contains(&hash) || low.contains(&no_space) || low.contains(&no_dot) || (!nl.is_empty() && low.contains(&nl)) || (last.len() >= 3 && low.contains(last)) {
            opp_target = Some(*id);
            break;
        }
    }
    let want_reckless = low.contains("injure") || low.contains("break his leg") || low.contains("hurt ") || low.contains("take him out") || low.contains("crock ");
    let want_provoke = low.contains("provoke") || low.contains("wind up") || low.contains("bait") || (low.contains("yellow") && (low.contains("foul") || low.contains("red") || low.contains("sent off")));
    let want_rough = low.contains("rough up") || low.contains("leave one on") || low.contains("kick him") || low.contains("clatter");
    let want_mark = low.contains("man mark") || low.contains("man-mark") || low.contains("follow him") || low.contains("stick to ") || low.contains("mark ");
    let want_close = low.contains("close down") || low.contains("close him down") || low.contains("press him");
    let want_isolate = low.contains("isolate") || low.contains("target their") || low.contains("run at their");

    if opp_target.is_none() && want_provoke {
        // Default to a booked opponent if the manager says "provoke the guy on a yellow".
        opp_target = opps.iter().find(|o| o.3 > 0).map(|o| o.0);
    }

    let order = if let Some(target) = opp_target {
        if want_reckless {
            Some(O::Reckless { target })
        } else if want_provoke {
            Some(O::Provoke { target })
        } else if want_rough {
            Some(O::RoughUp { target })
        } else if want_mark {
            Some(O::ManMark { target })
        } else if want_close {
            Some(O::CloseDown { target })
        } else if want_isolate {
            Some(O::Isolate { target })
        } else {
            None
        }
    } else if low.contains("waste time") || low.contains("kill the clock") || low.contains("corner flag") {
        Some(O::TimeWaste)
    } else if low.contains("draw foul") || low.contains("go down") || low.contains("look for a foul") || low.contains("dive") {
        Some(O::DrawFouls)
    } else if low.contains("switch wing") || low.contains("swap wing") || low.contains("switch flank") {
        Some(O::SwitchWings)
    } else if low.contains("shoot on sight") {
        Some(O::ShootOnSight)
    } else if low.contains("ease off") || low.contains("stay on your feet") {
        Some(O::EaseOff)
    } else if low.contains("stay back") {
        Some(O::StayBack)
    } else if low.contains("hold your position") || low.contains("hold position") {
        Some(O::HoldPosition)
    } else if low.contains("get forward") {
        Some(O::GetForward)
    } else if low.contains("take them on") {
        Some(O::TakeThemOn)
    } else if low.contains("keep it simple") {
        Some(O::KeepItSimple)
    } else if low.contains("get stuck in") || low.contains("tackle harder") {
        Some(O::TackleHarder)
    } else if low.contains("conserve energy") || low.contains("save your legs") || low.contains("save legs") || low.contains("pace yourself") {
        Some(O::ConserveEnergy)
    } else if low.contains("push hard") || low.contains("empty the tank") || low.contains("give everything") || low.contains("go all out") {
        Some(O::PushHard)
    } else {
        None
    };

    let Some(order) = order else { return Vec::new() };
    let target_actor = actor.or_else(|| roster.get(1).or_else(|| roster.first()).map(|r| r.0));
    match target_actor {
        Some(pid) => vec![(pid, order)],
        None => Vec::new(),
    }
}

/// The prompt for an AI-led talk: the scene, who is listening and how they
/// feel, what the model decides and the JSON to answer with. `hint` is a
/// tone the manager picked, if any.
#[allow(clippy::too_many_arguments)]
pub fn talk_prompt(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    hint: Option<Shout>,
    text: &str,
    history: &[(bool, String)],
    extra: &Extra,
) -> (Prompt, Vec<(Id, String)>) {
    talk_prompt_at_with_options(world, career, session, phase, player, hint, text, history, extra, None, None, None)
}

#[allow(clippy::too_many_arguments)]
pub fn talk_prompt_at(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    hint: Option<Shout>,
    text: &str,
    history: &[(bool, String)],
    extra: &Extra,
    at_frame: Option<u32>,
) -> (Prompt, Vec<(Id, String)>) {
    talk_prompt_at_with_options(world, career, session, phase, player, hint, text, history, extra, None, None, at_frame)
}

/// Like [`talk_prompt`], respecting `budget` and `history_turns` so tight
/// 2K–4K live-match local contexts trim secondary roster/opponent lines and
/// history cleanly instead of severing the JSON verdict schema.
#[allow(clippy::too_many_arguments)]
pub fn talk_prompt_with_options(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    hint: Option<Shout>,
    text: &str,
    history: &[(bool, String)],
    extra: &Extra,
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> (Prompt, Vec<(Id, String)>) {
    talk_prompt_at_with_options(world, career, session, phase, player, hint, text, history, extra, budget, history_turns, None)
}

#[allow(clippy::too_many_arguments)]
pub fn talk_prompt_at_with_options(
    world: &World,
    career: &Career,
    session: &LiveSession,
    phase: Phase,
    player: Option<Id>,
    hint: Option<Shout>,
    text: &str,
    history: &[(bool, String)],
    extra: &Extra,
    budget: Option<u32>,
    history_turns: Option<u32>,
    at_frame: Option<u32>,
) -> (Prompt, Vec<(Id, String)>) {
    let roster = roster(world, career, session, phase, player);
    let opps = opp_roster(world, career, session);
    let compact = budget.is_some_and(|b| b < 2200);
    let mut system = tt::talk_scene_at(world, career, session, phase, player, hint.unwrap_or(Shout::Encourage), extra, at_frame);
    if player.is_none() {
        let mut r_lines: Vec<String> = roster_lines_at(world, career, session, phase, &roster, at_frame).lines().map(String::from).collect();
        if compact && r_lines.len() > 11 {
            r_lines.truncate(11);
        }
        system.push_str(&format!("\nThe squad, for judging who it reaches:\n{}", r_lines.join("\n")));
    }
    if phase != Phase::FullTime && !opps.is_empty() {
        let opp_txt: Vec<String> = opps
            .iter()
            .take(if compact { 6 } else { opps.len() })
            .map(|(_, n, num, y)| if *y > 0 { format!("#{num} {n} [YELLOW CARD]") } else { format!("#{num} {n}") })
            .collect();
        system.push_str(&format!("\nOpposition currently on the pitch: {}", opp_txt.join(", ")));
    }
    if let Some(h) = hint {
        system.push_str(&format!("\nThe manager means it as {} (judge whether it fits the moment).", tone_key(h).replace('_', " ")));
    }
    let r = |k: i32| format!("-{k} to {k}");
    let orders_spec = if phase != Phase::FullTime {
        ", \"orders\": [{\"player\": \"Own Player Name\", \"kind\": \"man_mark|close_down|provoke|rough_up|reckless|isolate|shoot_on_sight|take_them_on|keep_it_simple|get_forward|hold_position|stay_back|press_more|tackle_harder|ease_off|draw_fouls|time_waste|switch_wings|clear\", \"target\": \"Opponent Name or #number (only for man_mark/close_down/provoke/rough_up/reckless/isolate)\"}] (ONLY include when the manager gave a real tactical or dark-arts instruction)"
    } else {
        ""
    };
    let changes = match (phase, player) {
        (Phase::FullTime, Some(_)) => format!("\"morale\": {} (his mood for the week ahead)", r(FULL_TIME_PLAYER())),
        (Phase::FullTime, None) => format!(
            "\"team_mood\": {} (the whole squad's morale for the week ahead), \"players\": {{\"Name\": {}}} (only players it really reaches or hurts)",
            r(FULL_TIME_TEAM_LINE()),
            r(FULL_TIME_PLAYER())
        ),
        (Phase::InPlay, Some(_)) => format!("\"morale\": {} (his mood on the pitch right now){orders_spec}", r(SHOUT_PLAYER())),
        (Phase::InPlay, None) => format!(
            "\"team_mood\": {k}, \"fire\": {k} (aggression, + fired up, - calmer), \"focus\": {k} (concentration), \"players\": {{\"Name\": {p}}} (only players it really reaches){orders_spec}",
            k = r(SHOUT_TEAM()),
            p = r(SHOUT_PLAYER())
        ),
        (_, Some(_)) => format!("\"morale\": {} (his mood for the match){orders_spec}", r(TALK_PLAYER_LINE())),
        (_, None) => format!(
            "\"team_mood\": {k}, \"fire\": {k} (aggression, + fired up, - calmer), \"focus\": {k} (concentration), \"players\": {{\"Name\": {p}}} (only players it really reaches or stings){orders_spec}",
            k = r(TALK_TEAM_LINE()),
            p = r(TALK_PLAYER_LINE())
        ),
    };
    let lines = match (phase, player) {
        (_, Some(_)) => "\"lines\": [{\"speaker\": \"his name\", \"text\": \"...\"}]",
        _ => "\"lines\": [{\"speaker\": \"Name\", \"text\": \"...\"}, ...]",
    };
    system.push_str(&format!(
        "\nYou decide how it lands, from the score, the moment, what was actually said and who these players are. Judge the meaning, not single words: \
         praise after a poor display rings hollow, a rant at players who gave everything stings, the right words at the right time lift a room. \
         If the manager gives a real tactical or dark-arts order (man-mark someone, provoke a booked opponent, rough up a star, waste time, draw fouls, switch wings, etc.), emit it in \"orders\" so the match engine executes it. \
         If the manager orders a reckless foul to injure an opponent, emit \"reckless\" in \"orders\" AND have professional players react with shock or refusal in character. \
         Saying the same thing again works less. Most lines change a little; big swings are for big moments. \
         Talk like real footballers: natural, specific to this match and these names, emotional, never generic. Any action must be a brief beat in [square brackets] only — never use *asterisks* or third-person narration. Never repeat an earlier line. Never mention being an AI.\n\
         Answer with JSON only: {{{lines}, \"tone\": \"encourage|praise|demand_more|fire_up|calm_down|focus|rage\" (how the manager came across), \"changes\": {{{changes}}}}}. Use 0 or leave keys out when nothing changed."
    ));
    (tt::finish_prompt_with_options(system, text, history, budget, history_turns), roster)
}

/// Reads an AI-led talk without opponent roster (kept for tests & full-time).
pub fn parse_talk(raw: &str, speakers: &[String], roster: &[(Id, String)], one: Option<Id>) -> Option<(Vec<Said>, Option<TalkVerdict>)> {
    parse_talk_with_opps(raw, speakers, roster, &[], one)
}

/// Reads an AI-led talk: spoken lines plus mood/tactical/dark-arts verdict.
pub fn parse_talk_with_opps(
    raw: &str,
    speakers: &[String],
    roster: &[(Id, String)],
    opps: &[(Id, String, u8, u8)],
    one: Option<Id>,
) -> Option<(Vec<Said>, Option<TalkVerdict>)> {
    let v = json_in(raw)?;
    let mut said = Vec::new();
    for l in v.get("lines").and_then(Value::as_array).into_iter().flatten() {
        let raw_text = l.get("text").and_then(Value::as_str).unwrap_or("").trim();
        let text = tt::strip_asterisk_actions(raw_text);
        if text.is_empty() {
            continue;
        }
        let who = l.get("speaker").and_then(Value::as_str).unwrap_or("").trim();
        let speaker =
            speakers.iter().find(|n| n.eq_ignore_ascii_case(who) || n.split_whitespace().last().is_some_and(|s| s.eq_ignore_ascii_case(who))).cloned();
        said.push(Said { speaker, text: text.chars().take(400).collect() });
        if said.len() >= 4 {
            break;
        }
    }
    if said.is_empty() {
        return None;
    }
    Some((said, read_verdict(&v, roster, opps, one)))
}

fn read_verdict(v: &Value, roster: &[(Id, String)], opps: &[(Id, String, u8, u8)], one: Option<Id>) -> Option<TalkVerdict> {
    let tone = match v.get("tone") {
        None | Some(Value::Null) => None,
        Some(t) => Some(read_tone_key(t)?),
    };
    let ch = match v.get("changes") {
        None | Some(Value::Null) => return Some(TalkVerdict { tone, ..Default::default() }),
        Some(c) => c.as_object()?,
    };
    let mut out = TalkVerdict { tone, ..Default::default() };
    let get = |k: &str| -> Option<Option<f32>> {
        match ch.get(k) {
            None | Some(Value::Null) => Some(None),
            Some(x) => num(x).map(Some),
        }
    };
    out.team_mood = get("team_mood")?.unwrap_or(0.0);
    out.fire = get("fire")?.unwrap_or(0.0);
    out.focus = get("focus")?.unwrap_or(0.0);
    if let (Some(id), Some(m)) = (one, get("morale")?) {
        out.players.push((id, m));
    }
    match ch.get("players") {
        None | Some(Value::Null) => {}
        Some(Value::Object(m)) => {
            for (name, x) in m {
                let d = num(x)?;
                // Names the talk does not reach are dropped, not fatal.
                if let Some(id) = find(roster, name) {
                    if one.is_none_or(|o| o == id) && !out.players.iter().any(|p| p.0 == id) {
                        out.players.push((id, d));
                    }
                }
            }
        }
        Some(_) => return None,
    }
    if let Some(arr) = ch.get("orders").and_then(Value::as_array) {
        for item in arr.iter().take(4) {
            let Some(obj) = item.as_object() else { continue };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("");
            let pid = obj
                .get("player")
                .and_then(Value::as_str)
                .and_then(|n| find(roster, n))
                .or(one);
            let target = obj.get("target").and_then(Value::as_str).and_then(|t| find_opp(opps, t));
            if let (Some(pid), Some(order)) = (pid, parse_order_kind(kind, target)) {
                if !out.orders.iter().any(|(p, o)| *p == pid && *o == order) {
                    out.orders.push((pid, order));
                }
            }
        }
    }
    Some(out)
}

/// What an AI-led talk did, once capped and applied.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Landed {
    /// How it landed, in words.
    pub line: String,
    /// Players it reached personally, with how (for the talk log).
    pub singled: Vec<(Id, String)>,
}

fn player_word(name: &str, d: f32) -> String {
    let first = name.split_whitespace().last().unwrap_or(name);
    if d >= 0.4 {
        format!("{first} is visibly lifted.")
    } else if d > 0.05 {
        format!("{first} takes it on board.")
    } else if d <= -0.3 {
        format!("{first} does not take it well.")
    } else if d < -0.05 {
        format!("{first} looks a little stung.")
    } else {
        format!("{first} listens.")
    }
}

/// Caps an AI-led talk's verdict and applies it to the match (including any
/// validated tactical or dark-arts player orders).
pub fn apply_talk(world: &World, career: &Career, session: &mut LiveSession, phase: Phase, player: Option<Id>, v: &TalkVerdict) -> Result<Landed, String> {
    let tone = v.tone.unwrap_or(Shout::Encourage);
    let tenth = |x: i32| x as f32;
    let name = |id: Id| crate::talk::name(world, career, Who::Player(id));
    let mut singled = Vec::new();
    if phase == Phase::FullTime {
        let team =
            if player.is_none() { session.allow("ft:team", v.team_mood, tenth(FULL_TIME_TEAM_LINE()), tenth(FULL_TIME_TEAM())).round() as i32 } else { 0 };
        let mut moves = Vec::new();
        for &(id, d) in &v.players {
            let x = session.allow(&format!("ft:{id}"), d, tenth(FULL_TIME_PLAYER()), tenth(FULL_TIME_PLAYER())).round() as i32;
            if x != 0 {
                moves.push((id, x));
                singled.push((id, player_word(&name(id), x as f32 / 10.0)));
            }
        }
        session.post_verdict(team, &moves)?;
        let all = team + moves.iter().map(|m| m.1).sum::<i32>() / 3;
        let line = if all >= 4 {
            "The players leave the dressing room in good spirits."
        } else if all > 0 {
            "The players take it on board."
        } else if all <= -3 {
            "It goes down badly in the dressing room."
        } else if all < 0 {
            "A few of the players look unhappy with that."
        } else {
            "The players listen; it changes little."
        };
        return Ok(Landed { line: line.into(), singled });
    }
    let in_play = phase == Phase::InPlay;
    let (team_line, team_total, pl_line, pl_total) = if in_play {
        (SHOUT_TEAM(), SHOUT_TEAM() * 2, SHOUT_PLAYER(), SHOUT_PLAYER() * 2)
    } else {
        (TALK_TEAM_LINE(), TALK_TEAM_BREAK(), TALK_PLAYER_LINE(), TALK_PLAYER_BREAK())
    };
    let pre = if in_play { "shout" } else { "talk" };
    let (mut mood, mut fire, mut focus) = (0.0, 0.0, 0.0);
    if player.is_none() {
        mood = session.allow(&format!("{pre}:mood"), v.team_mood, tenth(team_line), tenth(team_total)) / 10.0;
        fire = session.allow(&format!("{pre}:fire"), v.fire, tenth(team_line), tenth(team_total)) / 10.0;
        focus = session.allow(&format!("{pre}:focus"), v.focus, tenth(team_line), tenth(team_total)) / 10.0;
    }
    let mut players = Vec::new();
    for &(id, d) in &v.players {
        let x = session.allow(&format!("{pre}:{id}"), d, tenth(pl_line), tenth(pl_total)) / 10.0;
        if x != 0.0 {
            players.push((id, x));
            if player.is_none() {
                singled.push((id, player_word(&name(id), x)));
            }
        }
    }
    let mut line = session.command(MatchCommand::Verdict { tone, team_talk: !in_play, mood, fire, focus, players: players.clone() })?.0;
    if let Some(p) = player {
        let d = players.first().map(|x| x.1).unwrap_or(0.0);
        line = player_word(&name(p), d);
    }
    // Execute any tactical or dark-arts player orders emitted by the talk/shout!
    let mut order_notes = Vec::new();
    for &(pid, order) in &v.orders {
        if let Ok((reply, _)) = session.command(MatchCommand::Order { player: pid, order }) {
            order_notes.push(reply.clone());
            singled.push((pid, reply));
        }
    }
    if !order_notes.is_empty() {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&order_notes.join(" "));
    }
    Ok(Landed { line, singled })
}

// ------------------------------------------------------------------ guest speaker

/// The prompt for someone else's speech, AI-led: the model writes his
/// speech and the room's answer, and judges how it lands with each player.
pub fn guest_prompt(world: &World, career: &Career, session: &LiveSession, phase: Phase, g: &Guest) -> (Prompt, Vec<(Id, String)>) {
    let snap = session.snapshot();
    let side = session.side();
    let (gf, ga) = (snap.score[side], snap.score[1 - side]);
    let [home, away] = session.sheets();
    let (us, them) = if side == 0 { (&home.name, &away.name) } else { (&away.name, &home.name) };
    let story = if phase == Phase::PreMatch { String::new() } else { tt::match_story(world, career, session) };
    let roster: Vec<(Id, String)> = roster(world, career, session, phase, None).into_iter().filter(|(id, _)| g.who != Who::Player(*id)).collect();
    let weight = if g.power >= 0.7 {
        "the room hangs on his every word"
    } else if g.power >= 0.4 {
        "the players respect him"
    } else {
        "his words do not carry much weight in this room"
    };
    let match_state = if phase == Phase::PreMatch {
        format!("{us} are about to play {them} at {}.", session.stadium())
    } else {
        format!("against {them}; the score is {gf}-{ga}.")
    };
    let mut system = format!(
        "Scene: the {us} dressing room {}, {match_state} {story}\nThe manager has asked {} to speak to the team. You are {}. {} {}\nHow much he counts in this room: {weight}.\nThe squad:\n{}",
        match phase {
            Phase::PreMatch => "just before kick-off",
            Phase::HalfTime => "at half-time",
            _ => "straight after the final whistle",
        },
        g.name,
        g.name,
        prompt::persona(world, career, g.who),
        voice::line(&voice::of(world, career, g.who)),
        roster_lines(world, career, session, phase, &roster),
    );
    let (team, pl) = (GUEST_TEAM(), GUEST_PLAYER());
    system.push_str(&format!(
        "Write his speech in his own voice (two to four short spoken sentences about this match and these team-mates), then one or two players answering. \
         Decide how it lands with the room and with single players, from who he is and what he says. Any action must be a brief beat in [square brackets] only — never use *asterisks* or third-person narration. No lists. Never mention being an AI.\n\
         Answer with JSON only: {{\"lines\": [{{\"speaker\": \"{}\", \"text\": \"his speech\"}}, {{\"speaker\": \"Name\", \"text\": \"...\"}}], \"tone\": \"encourage|praise|demand_more|fire_up|calm_down|focus|rage\", \"changes\": {{\"team_mood\": -{team} to {team}, \"players\": {{\"Name\": -{pl} to {pl}}}}}}}.",
        g.name
    ));
    let user = "Speak to the team.".to_string();
    let tokens = prompt::estimate(&system) + prompt::estimate(&user);
    (Prompt { system: crate::talk::grounding::with_rule(system), history: Vec::new(), user, tokens, big: false }, roster)
}

/// Caps a guest speech's verdict by his weight in the room and applies it.
pub fn apply_guest(world: &World, career: &Career, session: &mut LiveSession, phase: Phase, g: &Guest, v: &TalkVerdict) -> Result<Landed, String> {
    let w = g.power.clamp(0.0, 1.0);
    let team = v.team_mood.clamp(-GUEST_TEAM() as f32, GUEST_TEAM() as f32) * w;
    let name = |id: Id| crate::talk::name(world, career, Who::Player(id));
    let players: Vec<(Id, f32)> = v.players.iter().map(|&(id, d)| (id, d.clamp(-GUEST_PLAYER() as f32, GUEST_PLAYER() as f32) * w)).collect();
    let singled: Vec<(Id, String)> = players.iter().filter(|p| p.1.abs() >= 0.5).map(|&(id, d)| (id, player_word(&name(id), d / 10.0))).collect();
    let first = g.name.split_whitespace().next().unwrap_or(&g.name).to_string();
    let line = if team >= 3.0 {
        format!("{first}'s words hit home; the room is with him.")
    } else if team > 0.5 {
        format!("The players listen to {first}.")
    } else if team < -0.5 {
        format!("{first}'s words go down badly.")
    } else {
        format!("{first}'s words do not change much.")
    };
    if phase == Phase::FullTime {
        // Mood points after the match: a tenth of the scale is about 1.5 points.
        let moves: Vec<(Id, i32)> = players.iter().map(|&(id, d)| (id, (d * 1.5).round() as i32)).collect();
        session.post_verdict((team * 1.5).round() as i32, &moves)?;
        return Ok(Landed { line, singled });
    }
    let tone = v.tone.unwrap_or(g.tone);
    let players: Vec<(Id, f32)> = players.into_iter().map(|(id, d)| (id, d / 10.0)).collect();
    let effect = session.command(MatchCommand::Verdict { tone, team_talk: true, mood: team / 10.0, fire: 0.0, focus: 0.0, players })?.0;
    Ok(Landed { line: format!("{line} {effect}"), singled })
}

// ------------------------------------------------------------------ bench

/// Everything a staff member can tell from the match, on every topic (a poor
/// judge still sees less). With AI on, the model works out what was asked
/// and answers from these only.
pub fn staff_facts(world: &World, career: &Career, session: &LiveSession, staff: Id) -> Vec<String> {
    staff_facts_at(world, career, session, staff, None)
}

pub fn staff_facts_at(world: &World, career: &Career, session: &LiveSession, staff: Id, at_frame: Option<u32>) -> Vec<String> {
    use super::bench::{read_game_at, Topic};
    let mut out: Vec<String> = Vec::new();
    for t in [Topic::General, Topic::Subs, Topic::Shape, Topic::Fitness, Topic::Opponent, Topic::Keeper] {
        for f in read_game_at(world, career, session, staff, t, at_frame) {
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    out.truncate(18);
    // The analyst also has the engine's numbers for both teams.
    if world.staff.iter().any(|s| s.id == staff && super::analyst::is_analyst(s.role)) {
        out.extend(super::analyst::match_numbers_at(world, career, session, staff, at_frame));
    }
    out
}

/// Numbers in a text (digit runs, with a decimal point kept).
fn numbers(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_digit() || (c == '.' && !cur.is_empty() && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit())) {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Drops every sentence of a staff reply that quotes a number the game did
/// not give him (staff never invent stats). Shirt numbers and the like
/// that are in `known` are fine; "one" or "two" in words are not checked.
pub fn only_real_numbers(reply: &str, known: &str) -> String {
    let have = numbers(known);
    let mut kept = Vec::new();
    for sentence in split_sentences(reply) {
        if numbers(&sentence).iter().all(|n| have.contains(n)) {
            kept.push(sentence);
        }
    }
    kept.join(" ").trim().to_string()
}

fn split_sentences(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        cur.push(c);
        let end = matches!(c, '.' | '!' | '?') && chars.get(i + 1).is_none_or(|n| n.is_whitespace());
        if end {
            out.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// The rule a staff prompt adds in AI-led mode.
pub const STAFF_RULE: &str = " Work out what the manager is asking and answer that, from these observations only. Quote a number only if it appears in them; never make up a statistic, a distance, a percentage or a count.";

/// What a substitute does when the manager talks to him, as the model
/// judged it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubVerdict {
    pub ask: Ask,
    pub tone: Option<Shout>,
    /// Lift for a word before going on, in tenths, before the cap.
    pub lift: f32,
}

/// The extra prompt text for an AI-led word with a substitute.
pub fn sub_rule() -> String {
    let k = SUB_LIFT();
    format!(
        " Work out what the manager wants from you: to start warming up (warm_up), to sit back down (sit_down), whether you are ready (ready), a word before you go on (brief), or just a chat (chat). \
         Answer with JSON only: {{\"reply\": \"your words\", \"ask\": \"warm_up|sit_down|ready|brief|chat\", \"tone\": \"encourage|praise|demand_more|fire_up|calm_down|focus|rage\", \"changes\": {{\"lift\": -{k} to {k} (only for a word before going on: how much it fires you up or knocks you)}}}}."
    )
}

/// Reads a substitute's AI-led answer: his words and what he does. `None`
/// when unreadable (the classic rules answer); a broken `changes` keeps the
/// words and the ask but lifts nothing.
pub fn parse_sub(raw: &str) -> Option<(String, SubVerdict)> {
    let v = json_in(raw)?;
    let reply = tt::strip_asterisk_actions(v.get("reply").and_then(Value::as_str)?.trim());
    if reply.is_empty() {
        return None;
    }
    let ask = match v.get("ask").and_then(Value::as_str).map(|s| s.trim().to_lowercase()) {
        Some(a) => match a.as_str() {
            "warm_up" | "warmup" => Ask::WarmUp,
            "sit_down" => Ask::SitDown,
            "ready" => Ask::Ready,
            "brief" => Ask::Brief,
            _ => Ask::Chat,
        },
        None => Ask::Chat,
    };
    let tone = v.get("tone").and_then(read_tone_key);
    let lift = v.get("changes").and_then(|c| c.get("lift")).and_then(num).unwrap_or(0.0);
    Some((reply.chars().take(400).collect(), SubVerdict { ask, tone, lift }))
}

/// A substitute's capped lift, on the engine's scale.
pub fn sub_lift(v: &SubVerdict) -> f32 {
    let k = SUB_LIFT() as f32;
    v.lift.clamp(-k, k) / 10.0
}

/// The tone value for the classic rules from a model's verdict.
pub fn tone_or(v: Option<Shout>, text: &str) -> Shout {
    v.unwrap_or_else(|| tt::read_tone(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roster() -> Vec<(Id, String)> {
        vec![(1, "Sam Okafor".into()), (2, "Lee Park".into())]
    }

    #[test]
    fn reads_lines_and_verdict() {
        let raw = r#"Sure: {"lines":[{"speaker":"Okafor","text":"We go again."}],"tone":"fire_up","changes":{"team_mood":4,"fire":"+3","players":{"Lee Park":-2,"Nobody":5}}}"#;
        let names = vec!["Sam Okafor".to_string(), "Lee Park".to_string()];
        let (said, v) = parse_talk(raw, &names, &roster(), None).unwrap();
        assert_eq!(said[0].speaker.as_deref(), Some("Sam Okafor"));
        let v = v.unwrap();
        assert_eq!(v.tone, Some(Shout::FireUp));
        assert_eq!(v.team_mood, 4.0);
        assert_eq!(v.fire, 3.0);
        assert_eq!(v.players, vec![(2, -2.0)]);
    }

    #[test]
    fn talk_parser_strips_asterisk_stage_directions_but_keeps_brackets() {
        let raw = r#"{"lines":[{"speaker":"Okafor","text":"*looks down at his boots, then meets the manager's gaze* I won't drift. I'll find the gap."},{"speaker":"Park","text":"[nods] Got it, boss."}],"tone":"focus","changes":{"focus":4}}"#;
        let names = vec!["Sam Okafor".to_string(), "Lee Park".to_string()];
        let (said, _) = parse_talk(raw, &names, &roster(), None).unwrap();
        assert_eq!(said[0].text, "I won't drift. I'll find the gap.");
        assert_eq!(said[1].text, "[nods] Got it, boss.");
    }

    #[test]
    fn broken_verdict_keeps_words_changes_nothing() {
        let names = vec!["Sam Okafor".to_string()];
        let raw = r#"{"lines":[{"speaker":"Sam Okafor","text":"Fine."}],"changes":{"team_mood":"loads"}}"#;
        let (said, v) = parse_talk(raw, &names, &roster(), None).unwrap();
        assert_eq!(said.len(), 1);
        assert!(v.is_none());
        assert!(parse_talk("no json here", &names, &roster(), None).is_none());
    }

    #[test]
    fn one_to_one_reads_morale() {
        let raw = r#"{"lines":[{"speaker":"Park","text":"Thanks boss."}],"changes":{"morale":5}}"#;
        let (_, v) = parse_talk(raw, &["Lee Park".into()], &roster()[1..], Some(2)).unwrap();
        assert_eq!(v.unwrap().players, vec![(2, 5.0)]);
    }

    #[test]
    fn staff_cannot_invent_numbers() {
        let known = "we've had 7 shots to their 3; their number 9 is on a yellow";
        let r = only_real_numbers("We've had 7 shots. Their 9 is booked. We've run 112 km more than them!", known);
        assert_eq!(r, "We've had 7 shots. Their 9 is booked.");
        assert_eq!(only_real_numbers("Keep going, we're fine.", known), "Keep going, we're fine.");
    }

    #[test]
    fn sub_reads_ask_and_lift() {
        let (reply, v) = parse_sub(r#"{"reply":"[jumps up] On it!","ask":"warm_up","changes":{"lift":9}}"#).unwrap();
        assert_eq!(reply, "[jumps up] On it!");
        assert_eq!(v.ask, Ask::WarmUp);
        assert!(sub_lift(&v) <= SUB_LIFT() as f32 / 10.0);
    }

    #[test]
    fn natural_orders_and_ai_orders_parse_cleanly() {
        use crate::tactics::PlayerOrder as O;
        let opps = vec![(10, "Cole Palmer".into(), 10, 0), (11, "Rodri Hernandez".into(), 6, 1)];
        let r = roster();
        assert_eq!(parse_natural_orders(&r, &opps, None, "Okafor, man-mark Palmer!"), vec![(1, O::ManMark { target: 10 })]);
        assert_eq!(parse_natural_orders(&r, &opps, None, "Park, provoke #6 he's on a yellow!"), vec![(2, O::Provoke { target: 11 })]);
        assert_eq!(parse_natural_orders(&r, &opps, Some(1), "Injure #10 now!"), vec![(1, O::Reckless { target: 10 })]);
        assert_eq!(parse_natural_orders(&r, &opps, Some(2), "Waste time near the corner flag"), vec![(2, O::TimeWaste)]);
        let raw = r##"{"lines":[{"speaker":"Park","text":"I'll wind him up, boss."}],"tone":"fire_up","changes":{"orders":[{"player":"Lee Park","kind":"provoke","target":"#6"}]}}"##;
        let (_, v) = parse_talk_with_opps(raw, &["Lee Park".into()], &r, &opps, None).unwrap();
        assert_eq!(v.unwrap().orders, vec![(2, O::Provoke { target: 11 })]);
    }
}
