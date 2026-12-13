//! Post-match film room: ground-truth match-moment retrieval, anti-sycophancy
//! verdicts, manager tape credibility, decaying coaching imprints, Coach's Tape
//! highlights, and player-initiated tape reviews.
//!
//! Everything here is deterministic and runs with AI switched on or off. When an
//! LLM is configured, [`analyze_turn`] injects a concise `[Match Moment Facts]`
//! block and anti-sycophancy directive into the prompt so players push back
//! realistically if the manager misremembers and own genuine mistakes in character.

use serde::{Deserialize, Serialize};

use super::chat::{Conversation, Kind};
use super::comms::{Method, Subject};
use super::facts::{Draft, Group, Scope, Topic};
use super::initiative::{self, Ask};
use super::memory::{self, Kind as MemKind};
use super::{mentions, relations, Who};
use crate::career::calendar::Fixture;
use crate::career::statlab::{detail::MatchDetail, BookMatch, Venue};
use crate::career::Career;
use crate::matchsim::analysis::{DecisionAction, DecisionMoment, FrameRing, OpenOption};
use crate::matchsim::{CoachingImprint, MatchOutcome};
use crate::model::{Id, Player, Position, StaffRole, World};

/// Structured reference to a specific match moment attached from the Film Room,
/// Coach's Tape, or interactive 2D Telestrator.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct FilmMomentRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture_id: Option<u32>,
    pub minute: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

/// Deterministic Rust-side ground-truth verdict for a discussed match moment.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FilmVerdict {
    ClearMiss,
    Debatable5050,
    ManagerWrongFactual,
    GoodDecisionOrScored,
    OffBallLapse,
    PraiseGrounded,
}

impl FilmVerdict {
    pub fn tag(self) -> &'static str {
        match self {
            FilmVerdict::ClearMiss => "CLEAR_MISS",
            FilmVerdict::Debatable5050 => "DEBATABLE_50_50",
            FilmVerdict::ManagerWrongFactual => "MANAGER_WRONG_FACTUAL",
            FilmVerdict::GoodDecisionOrScored => "GOOD_DECISION_OR_SCORED",
            FilmVerdict::OffBallLapse => "OFF_BALL_LAPSE",
            FilmVerdict::PraiseGrounded => "PRAISE_GROUNDED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilmTone {
    Constructive,
    Harsh,
    Praise,
    Neutral,
}

/// Ground-truth analysis of a manager's turn referencing a match moment.
#[derive(Debug, Clone)]
pub struct FilmAnalysis {
    pub fixture_id: u32,
    pub opponent: String,
    pub minute: u16,
    pub verdict: FilmVerdict,
    pub target_id: Option<Id>,
    pub target_name: Option<String>,
    pub tone: FilmTone,
    pub prompt_block: String,
    pub classic_reply: String,
    pub imprint_candidate: Option<CoachingImprint>,
    pub credibility_delta: i8,
}

/// Auto-flagged post-match highlight for the "Coach's Tape" UI panel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TapeHighlight {
    pub fixture_id: u32,
    pub minute: u16,
    pub second: u8,
    /// `"missed_pass"`, `"wasteful_shot"`, `"off_ball_lapse"`, or `"standout_play"`.
    pub category: String,
    pub verdict_tag: String,
    pub actor_id: Id,
    pub actor_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_name: Option<String>,
    pub title: String,
    pub detail: String,
    pub starter_question: String,
    /// 1 = notable, 2 = important, 3 = critical coaching moment.
    pub severity: u8,
    pub can_mediate: bool,
    /// Actor pitch position normalized `(x, y)` in `0..=1` (attacking left -> right).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_pos: Option<[f32; 2]>,
    /// Unmarked teammate / target pitch position normalized `(x, y)` in `0..=1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_pos: Option<[f32; 2]>,
    /// Nearest defender distance to the open target in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_space_m: Option<f32>,
    /// Short action label (`"shot"`, `"pass"`, `"dribble"`, `"cross"`, `"key_pass"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_kind: Option<String>,
    /// Exact replay frame index when available (avoids minute/stoppage rounding drift).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u32>,
    /// Short role title of the club staff member who flagged this clip (e.g. "Asst. Manager").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staff_role: Option<String>,
    /// Surname of the club staff member who flagged this clip (e.g. "Parrilla").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staff_name: Option<String>,
}

/// Maps one of the 22 replay slots to player info for the 2D Telestrator.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SlotPlayerInfo {
    pub slot: u8,
    pub id: Id,
    pub name: String,
    pub number: u8,
    pub us: bool,
}

/// Active coaching imprint view for one player.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerImprintView {
    pub player_id: Id,
    pub player_name: String,
    pub imprints: Vec<CoachingImprint>,
}

/// Post-match Film Room bundle served to the frontend.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MatchFilmView {
    pub fixture_id: u32,
    pub opponent: String,
    pub score: String,
    pub has_film_data: bool,
    pub manager_credibility: i8,
    pub credibility_label: String,
    pub highlights: Vec<TapeHighlight>,
    pub slot_players: Vec<SlotPlayerInfo>,
    pub active_imprints: Vec<PlayerImprintView>,
}

pub fn credibility_label(score: i8) -> &'static str {
    match score {
        25.. => "Sharp eye for detail",
        8..=24 => "Respected on tape",
        -7..=7 => "Unproven in the film room",
        -24..=-8 => "Questioned on details",
        _ => "Known to misread footage",
    }
}

fn player_name(world: &World, career: &Career, id: Id) -> String {
    world
        .player(id)
        .map(|p| p.person.full_name())
        .or_else(|| career.statlab.names.get(&id).cloned())
        .unwrap_or_else(|| format!("Player #{id}"))
}

fn surname(full: &str) -> String {
    full.split_whitespace().last().unwrap_or(full).to_string()
}

fn club_name(world: &World, career: &Career, id: Id) -> String {
    world
        .club(id)
        .map(|c| c.name.clone())
        .or_else(|| career.statlab.clubs.get(&id).cloned())
        .unwrap_or_else(|| "the opposition".into())
}

/// Finds the relevant match from `career.statlab.matches` (preferring an explicit
/// `fixture_id`, otherwise the most recent match with `detail`).
pub fn find_match<'a>(career: &'a Career, fixture_id: Option<u32>) -> Option<&'a BookMatch> {
    let club = career.club_id;
    if let Some(fid) = fixture_id {
        if let Some(m) = career.statlab.matches.iter().rev().find(|m| m.club_id == club && m.fixture_id == fid) {
            return Some(m);
        }
    }
    career.statlab.matches.iter().rev().find(|m| m.club_id == club && m.detail.is_some())
}

/// Parses an explicit minute or semantic time window `(center_minute, window_radius)`
/// from free-text manager speech.
pub fn parse_minute_window(text: &str, m: &BookMatch) -> Option<(u16, u16)> {
    let lower = text.to_lowercase();

    // 1. Explicit numeric minute patterns: "16'", "minute 16", "min 16", "16th minute", "16th min", "at 16", "around 16"
    if let Some(min) = extract_explicit_minute(&lower) {
        return Some((min, 2));
    }

    // 2. Semantic match-event anchors using actual goal timestamps.
    if lower.contains("equalizer") || lower.contains("equaliser") {
        let mut us = 0u8;
        let mut them = 0u8;
        let mut eq_min: Option<u16> = None;
        for g in &m.goals {
            if g.ours {
                us += 1;
            } else {
                them += 1;
            }
            if us == them {
                eq_min = Some(g.minute);
            }
        }
        if let Some(min) = eq_min {
            return Some((min.saturating_add(2), 5));
        }
    }
    if lower.contains("after their goal") || lower.contains("when they scored") || lower.contains("their winner") {
        if let Some(g) = m.goals.iter().rev().find(|g| !g.ours) {
            return Some((g.minute.saturating_add(1), 5));
        }
    }
    if lower.contains("after our goal") || lower.contains("when we scored") {
        if let Some(g) = m.goals.iter().rev().find(|g| g.ours) {
            return Some((g.minute.saturating_add(1), 5));
        }
    }
    if lower.contains("before halftime") || lower.contains("before half-time") || lower.contains("before half time") || lower.contains("before the break") {
        return Some((42, 5));
    }
    if lower.contains("after halftime") || lower.contains("after the break") || lower.contains("start of the second") {
        return Some((50, 6));
    }
    if lower.contains("early on") || lower.contains("opening minutes") || lower.contains("early in the game") {
        return Some((10, 10));
    }
    if lower.contains("late on") || lower.contains("at the end") || lower.contains("closing minutes") || lower.contains("stoppage time") || lower.contains("injury time") {
        return Some((85, 8));
    }
    if lower.contains("first half") {
        return Some((23, 23));
    }
    if lower.contains("second half") {
        return Some((68, 25));
    }

    None
}

fn extract_explicit_minute(lower: &str) -> Option<u16> {
    let bytes = lower.as_bytes();
    let len = bytes.len();

    // Pattern A: digits immediately followed by `'`, `’`, `′`, or ordinal suffix + " min"
    let mut i = 0;
    while i < len {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < len && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let num_str = &lower[start..i];
            if let Ok(val) = num_str.parse::<u16>() {
                if (1..=125).contains(&val) {
                    let rest = &lower[i..];
                    if rest.starts_with('\'') || rest.starts_with('’') || rest.starts_with('′') {
                        return Some(val);
                    }
                    let rest_trim = rest.trim_start();
                    if rest_trim.starts_with("min") {
                        return Some(val);
                    }
                    for suf in ["st", "nd", "rd", "th"] {
                        if let Some(after) = rest.strip_prefix(suf) {
                            let a = after.trim_start();
                            if a.is_empty() || a.starts_with("min") || a.starts_with("in ") || a.starts_with(',') || a.starts_with('.') || a.starts_with('?') {
                                // Require football/minute context somewhere in the sentence for bare ordinals
                                if lower.contains("min") || lower.contains("pass") || lower.contains("shot") || lower.contains("shoot") || lower.contains("ball") || lower.contains("chance") || lower.contains("track") || lower.contains("game") || lower.contains("match") {
                                    return Some(val);
                                }
                            }
                        }
                    }
                    // Preceded by "minute ", "min ", "at ", "around "
                    let before = lower[..start].trim_end();
                    if before.ends_with("minute") || before.ends_with("min") || before.ends_with("min.") {
                        return Some(val);
                    }
                    if (before.ends_with("at") || before.ends_with("around") || before.ends_with("in the"))
                        && (lower.contains("pass") || lower.contains("shot") || lower.contains("shoot") || lower.contains("unmarked") || lower.contains("open") || lower.contains("track") || lower.contains("ball") || lower.contains("last game") || lower.contains("match"))
                    {
                        return Some(val);
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Checks whether the manager's free text appears to ask about a match moment
/// even without an explicit minute number.
fn mentions_match_decision(text: &str) -> bool {
    let l = text.to_lowercase();
    let has_match = l.contains("last game")
        || l.contains("last match")
        || l.contains("yesterday")
        || l.contains("against ")
        || l.contains("on the tape")
        || l.contains("film")
        || l.contains("replay")
        || l.contains("clip")
        || l.contains("first half")
        || l.contains("second half");
    let has_action = l.contains("pass")
        || l.contains("shoot")
        || l.contains("shot")
        || l.contains("square")
        || l.contains("cutback")
        || l.contains("unmarked")
        || l.contains("wide open")
        || l.contains("track back")
        || l.contains("tracking")
        || l.contains("jogging")
        || l.contains("lost the ball")
        || l.contains("gave it away");
    (has_match && has_action) || l.contains("why didn't you pass") || l.contains("why didnt you pass") || l.contains("why did you shoot") || l.contains("was unmarked") || l.contains("wide open")
}

fn asks_about_on_ball(text: &str) -> bool {
    let l = text.to_lowercase();
    l.contains("pass")
        || l.contains("passed")
        || l.contains("passing")
        || l.contains("shoot")
        || l.contains("shot")
        || l.contains("square")
        || l.contains("cutback")
        || l.contains("cross")
        || l.contains("dribble")
        || l.contains("unmarked")
        || l.contains("wide open")
        || l.contains("on the ball")
}

fn asks_about_off_ball(text: &str) -> bool {
    let l = text.to_lowercase();
    // Never treat an explicit passing/shooting question (e.g. "Why didn't you pass... He was unmarked")
    // as an off-ball jogging/marking complaint.
    if asks_about_on_ball(&l)
        && !(l.contains("track back") || l.contains("jogging") || l.contains("switched off") || l.contains("work rate"))
    {
        return false;
    }
    l.contains("track back")
        || l.contains("tracking")
        || l.contains("jogging")
        || l.contains("switched off")
        || l.contains("not marking")
        || l.contains("failed to mark")
        || l.contains("didn't mark")
        || l.contains("didnt mark")
        || l.contains("tight marking")
        || l.contains("lost your man")
        || l.contains("lost his man")
        || l.contains("lost your marker")
        || l.contains("closing down")
        || l.contains("press")
        || l.contains("run back")
        || l.contains("defend")
        || l.contains("back post")
        || l.contains("work rate")
}

fn classify_tone(text: &str, user_tone: Option<&str>) -> FilmTone {
    if let Some(t) = user_tone {
        match t.to_lowercase().as_str() {
            "encouraging" | "warm" => return FilmTone::Praise,
            "assertive" | "passionate" | "harsh" | "angry" => {
                let l = text.to_lowercase();
                if l.contains("great") || l.contains("brilliant") || l.contains("well done") || l.contains("loved") {
                    return FilmTone::Praise;
                }
                return FilmTone::Harsh;
            }
            "calm" | "cautious" => {
                let l = text.to_lowercase();
                if l.contains("great") || l.contains("brilliant") || l.contains("well done") || l.contains("superb") || l.contains("loved that pass") {
                    return FilmTone::Praise;
                }
                return FilmTone::Constructive;
            }
            _ => {}
        }
    }
    let l = text.to_lowercase();
    if l.contains("selfish")
        || l.contains("unacceptable")
        || l.contains("terrible")
        || l.contains("lazy")
        || l.contains("cost us")
        || l.contains("idiot")
        || l.contains("stupid")
        || l.contains("horrible")
        || l.contains("wtf")
        || l.contains("useless")
    {
        FilmTone::Harsh
    } else if l.contains("brilliant")
        || l.contains("great pass")
        || l.contains("great decision")
        || l.contains("great vision")
        || l.contains("loved that")
        || l.contains("well done")
        || l.contains("superb")
        || l.contains("credit to you")
        || l.contains("spot on")
    {
        FilmTone::Praise
    } else if l.contains("next time")
        || l.contains("look up")
        || l.contains("let's work on")
        || l.contains("scan")
        || l.contains("option")
        || l.contains("why didn't")
        || l.contains("why didnt")
        || l.contains("why did you")
    {
        FilmTone::Constructive
    } else {
        FilmTone::Neutral
    }
}

/// Extracts a teammate mentioned either via `@[Name](player:id)` or plain surname/name in text.
fn extract_target_teammate(world: &World, career: &Career, actor_id: Id, m: &BookMatch, text: &str, film_ref: Option<&FilmMomentRef>) -> Option<Id> {
    if let Some(tid) = film_ref.and_then(|r| r.target_id).filter(|&id| id != actor_id && id > 0) {
        return Some(tid);
    }
    for men in mentions::parse(world, career, text) {
        if men.kind == mentions::MentionKind::Player && men.id != actor_id {
            return Some(men.id);
        }
    }
    let lower = text.to_lowercase();
    // Match against match-day teammates by surname or full name (longest match first to avoid collisions).
    let mut candidates: Vec<(usize, Id)> = Vec::new();
    for bp in &m.players {
        if bp.id == actor_id {
            continue;
        }
        let full = player_name(world, career, bp.id).to_lowercase();
        let last = surname(&full);
        if full.len() >= 4 && lower.contains(&full) {
            candidates.push((full.len(), bp.id));
        } else if last.len() >= 3 && contains_word(&lower, &last) {
            candidates.push((last.len(), bp.id));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates.first().map(|c| c.1)
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let left_ok = abs == 0 || !haystack.as_bytes()[abs - 1].is_ascii_alphabetic();
        let end = abs + needle.len();
        let right_ok = end >= haystack.len() || !haystack.as_bytes()[end].is_ascii_alphabetic();
        if left_ok && right_ok {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

/// Computes nearest-opponent distance and passing-lane clearance from a `FrameRing`
/// around `minute ± window` when `decisions` did not log an explicit event.
struct RingCheck {
    actor_held_ball: bool,
    actual_holder_id: Option<Id>,
    target_nearest_opp: Option<f32>,
    lane_clear: bool,
    actor_jogged_defending: bool,
    actor_avg_speed: f32,
}

fn inspect_ring(ring: &FrameRing, our_home: bool, actor_id: Id, target_id: Option<Id>, minute: u16, window: u16) -> Option<RingCheck> {
    let lo = minute.saturating_sub(window);
    let hi = minute.saturating_add(window);
    let samples: Vec<_> = ring.samples.iter().filter(|s| s.minute >= lo && s.minute <= hi).collect();
    if samples.is_empty() {
        return None;
    }

    let actor_slot = ring.slot_of(actor_id, minute);
    let target_slot = target_id.and_then(|tid| ring.slot_of(tid, minute));
    let opp_range = if our_home { 11..22 } else { 0..11 };
    let our_range = if our_home { 0..11 } else { 11..22 };

    let mut actor_held_ball = false;
    let mut last_our_holder: Option<Id> = None;
    let mut best_target_opp: Option<f32> = None;
    let mut best_lane_clear = false;

    let pos_m = |pos: &[u8], slot: usize| -> Option<(f32, f32)> {
        let x = FrameRing::decode(*pos.get(slot * 2)?, ring.pitch_length)?;
        let y = FrameRing::decode(*pos.get(slot * 2 + 1)?, ring.pitch_width)?;
        Some((x, y))
    };

    for s in &samples {
        let holder = usize::from(s.holder);
        if actor_slot == Some(holder) {
            actor_held_ball = true;
        }
        if our_range.contains(&holder) {
            last_our_holder = ring.player_at(holder, s.minute);
        }
        if let (Some(ts), true) = (target_slot, our_range.contains(&holder)) {
            if let (Some(tp), Some(hp)) = (pos_m(&s.pos, ts), pos_m(&s.pos, holder)) {
                let mut nearest = 30.0f32;
                let mut clear = true;
                for os in opp_range.clone() {
                    if let Some(op) = pos_m(&s.pos, os) {
                        let od = ((tp.0 - op.0).powi(2) + (tp.1 - op.1).powi(2)).sqrt();
                        if od < nearest {
                            nearest = od;
                        }
                        if point_segment_dist(op, hp, tp) < 2.1 {
                            clear = false;
                        }
                    }
                }
                if best_target_opp.is_none_or(|prev| nearest > prev) {
                    best_target_opp = Some(nearest);
                    best_lane_clear = clear;
                }
            }
        }
    }

    // Off-the-ball tracking check: when opposition holds the ball in our half, how fast did actor move?
    let mut def_speeds: Vec<f32> = Vec::new();
    if let Some(aslot) = actor_slot {
        for pair in samples.windows(2) {
            let (s0, s1) = (pair[0], pair[1]);
            let opp_has_ball = opp_range.contains(&usize::from(s0.holder));
            let bx = FrameRing::decode(s0.ball[0], ring.pitch_length).unwrap_or(ring.pitch_length * 0.5);
            let in_our_half = if our_home { bx < ring.pitch_length * 0.55 } else { bx > ring.pitch_length * 0.45 };
            if opp_has_ball && in_our_half {
                if let (Some(p0), Some(p1)) = (pos_m(&s0.pos, aslot), pos_m(&s1.pos, aslot)) {
                    let dist_m = ((p1.0 - p0.0).powi(2) + (p1.1 - p0.1).powi(2)).sqrt();
                    if dist_m < 22.0 {
                        def_speeds.push(dist_m / 2.0);
                    }
                }
            }
        }
    }
    let avg_speed = if def_speeds.is_empty() {
        0.0
    } else {
        def_speeds.iter().sum::<f32>() / def_speeds.len() as f32
    };
    let actor_jogged_defending = def_speeds.len() >= 2 && avg_speed < 2.7;

    Some(RingCheck {
        actor_held_ball,
        actual_holder_id: last_our_holder,
        target_nearest_opp: best_target_opp,
        lane_clear: best_lane_clear,
        actor_jogged_defending,
        actor_avg_speed: (avg_speed * 10.0).round() / 10.0,
    })
}

fn point_segment_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let abx = b.0 - a.0;
    let aby = b.1 - a.1;
    let len2 = abx * abx + aby * aby;
    if len2 < 0.01 {
        return ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt();
    }
    let t = (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / len2).clamp(0.08, 0.92);
    let px = a.0 + t * abx;
    let py = a.1 + t * aby;
    ((p.0 - px).powi(2) + (p.1 - py).powi(2)).sqrt()
}

fn zone_word(pos: (f32, f32)) -> &'static str {
    let side = if pos.1 < 0.30 {
        "on the left"
    } else if pos.1 > 0.70 {
        "on the right"
    } else {
        "centrally"
    };
    if pos.0 >= 0.84 {
        match side {
            "on the left" => "in the left side of the box",
            "on the right" => "in the right side of the box",
            _ => "inside the penalty area",
        }
    } else if pos.0 >= 0.68 {
        match side {
            "on the left" => "near the left edge of the box",
            "on the right" => "near the right edge of the box",
            _ => "on the edge of the area",
        }
    } else {
        side
    }
}

fn action_verb(a: DecisionAction) -> &'static str {
    match a {
        DecisionAction::Shot => "shot",
        DecisionAction::Pass => "passed",
        DecisionAction::Cross => "crossed",
        DecisionAction::Dribble => "dribbled",
        DecisionAction::Hold => "held onto the ball",
        DecisionAction::Clear => "cleared it",
    }
}

/// Core query-time retriever: checks whether this player turn discusses a specific
/// match moment (either via explicit `film_ref` or parsed from free text), evaluates
/// ground truth from `MatchDetail`, and builds the prompt facts + classic fallback.
pub fn analyze_turn(
    world: &World,
    career: &Career,
    conv: &Conversation,
    text: &str,
    user_tone: Option<&str>,
    film_ref: Option<&FilmMomentRef>,
) -> Option<FilmAnalysis> {
    let actor_id = match conv.kind {
        Kind::Player { player } => player,
        _ => match conv.with {
            Who::Player(player) => player,
            _ => return None,
        },
    };
    let player = world.player(actor_id)?;
    if player.club_id != Some(career.club_id) {
        return None;
    }

    let m = find_match(career, film_ref.and_then(|r| r.fixture_id))?;
    let detail = m.detail.as_deref()?;

    // Determine whether this turn is actually about a match moment.
    let parsed_window = parse_minute_window(text, m);
    let has_ref = film_ref.is_some();
    if !has_ref && parsed_window.is_none() && !mentions_match_decision(text) {
        return None;
    }

    let (minute, window) = match film_ref {
        Some(r) if r.minute > 0 => (r.minute, 2),
        _ => parsed_window.unwrap_or((45, 50)),
    };
    let target_id = extract_target_teammate(world, career, actor_id, m, text, film_ref);
    let target_name = target_id.map(|tid| player_name(world, career, tid));
    let opponent = club_name(world, career, m.opponent_id);
    let tone = classify_tone(text, user_tone);
    let our_home = matches!(m.venue, Venue::Home | Venue::Neutral);
    let cred = career.talk.film_credibility;

    // 1. Check whether the player was even on the pitch at this minute!
    let bp = m.players.iter().find(|p| p.id == actor_id);
    let played_at_min = match bp {
        Some(b) if window <= 5 => b.on_at(minute),
        Some(b) => b.played(),
        None => detail.players.iter().any(|p| p.id == actor_id && p.us && p.minutes > 0),
    };
    if !played_at_min {
        let why = match bp {
            None => "you were not in the matchday squad for that fixture".to_string(),
            Some(b) if !b.played() => "you were an unused substitute in that match".to_string(),
            Some(b) if b.on >= minute => format!("you did not come off the bench until {}'", b.on),
            Some(b) if b.off.is_some_and(|o| o < minute) => format!("you had already been substituted off at {}'", b.off.unwrap()),
            _ => format!("you were not on the pitch around {}'", minute),
        };
        let prompt_block = format!(
            "[Match Moment Facts — vs {opponent} ({}-{}), around {minute}']\n\
             VERDICT: MANAGER_WRONG_FACTUAL.\n\
             Ground truth: {why}. The manager has misremembered who was involved.\n\
             Anti-sycophancy rule: DO NOT apologise or pretend you were there. Gently or firmly correct the boss in character (respectful if professional, wry/defensive if high-ego).\n\
             Manager's film-room reputation: {} ({cred}).",
            m.gf,
            m.ga,
            credibility_label(cred)
        );
        let classic_reply = format!("Boss, I think you've got the wrong clip — {why} against {opponent}.");
        return Some(FilmAnalysis {
            fixture_id: m.fixture_id,
            opponent,
            minute,
            verdict: FilmVerdict::ManagerWrongFactual,
            target_id,
            target_name,
            tone,
            prompt_block,
            classic_reply,
            imprint_candidate: None,
            credibility_delta: -4,
        });
    }

    // 2. Search logged DecisionMoments for this player around `minute ± window`.
    let lo = minute.saturating_sub(window);
    let hi = minute.saturating_add(window);
    let mut matching_decisions: Vec<&DecisionMoment> = detail
        .decisions
        .iter()
        .filter(|d| d.team == 0 && d.actor_id == actor_id && d.minute >= lo && d.minute <= hi)
        .collect();
    matching_decisions.sort_by_key(|d| {
        let target_hit = target_id.is_some_and(|tid| d.open_teammates.iter().any(|o| o.id == tid) || d.target_id == Some(tid));
        let dist_m = d.minute.abs_diff(minute);
        (u8::from(!target_hit), dist_m)
    });

    // 3. Inspect 0.5 Hz FrameRing only when a specific minute was actually requested or attached.
    let has_specific_minute = has_ref || parsed_window.is_some();
    let ring_info = if has_specific_minute {
        detail
            .ring
            .as_ref()
            .and_then(|ring| inspect_ring(ring, our_home, actor_id, target_id, minute, window.min(3)))
    } else {
        None
    };

    // 4. Evaluate Praise case first if manager is praising a real positive moment.
    if tone == FilmTone::Praise {
        let scored_or_assisted = detail.shots.iter().any(|s| s.us && s.player == actor_id && s.goal && s.minute >= lo && s.minute <= hi)
            || detail.chances.iter().any(|c| c.us && c.creator == actor_id && c.minute >= lo && c.minute <= hi)
            || matching_decisions.iter().any(|d| d.outcome_goal || (d.action == DecisionAction::Pass && d.succeeded));
        if scored_or_assisted {
            let prompt_block = format!(
                "[Match Moment Facts — vs {opponent} ({}-{}), around {minute}']\n\
                 VERDICT: PRAISE_GROUNDED.\n\
                 Ground truth: You genuinely delivered a sharp positive play around {minute}' (completed key action/finish). The manager's praise is backed by the tape.\n\
                 Your attributes: Vision {}, Teamwork {}, Decisions {}. Respond naturally with pride/professionalism.",
                m.gf, m.ga, player.attributes.vision, player.attributes.teamwork, player.attributes.decisions
            );
            let classic_reply = format!("Appreciate you noticing that, boss. Everything opened up around {minute}' and I just trusted my instinct.");
            return Some(FilmAnalysis {
                fixture_id: m.fixture_id,
                opponent,
                minute,
                verdict: FilmVerdict::PraiseGrounded,
                target_id,
                target_name,
                tone,
                prompt_block,
                classic_reply,
                imprint_candidate: None,
                credibility_delta: 2,
            });
        }
    }

    // 5. Off-the-ball tracking / defending check when manager asks about off-ball work
    // (skip when a passing-lane clip with target_id is attached or an on-ball decision question is asked).
    let has_passing_ref = film_ref.and_then(|r| r.target_id).is_some();
    if asks_about_off_ball(text) && !has_passing_ref {
        if let Some(ref rc) = ring_info {
            let verdict = if rc.actor_jogged_defending {
                FilmVerdict::OffBallLapse
            } else {
                FilmVerdict::ManagerWrongFactual
            };
            let work_rate = player.attributes.work_rate;
            let cond = detail.player(actor_id).map(|p| (p.condition_after * 100.0).round() as u8).unwrap_or(75);
            let (prompt_block, classic_reply, imprint, cred_delta) = if verdict == FilmVerdict::OffBallLapse {
                let pb = format!(
                    "[Match Moment Facts — vs {opponent} ({}-{}), around {minute}']\n\
                     VERDICT: OFF_BALL_LAPSE.\n\
                     Ground truth: On the 0.5 Hz tracking tape around {minute}', while {opponent} carried the ball into our half, your recovery speed dropped to {:.1} m/s (jogging/ball-watching). Your Work Rate is {work_rate}, end-of-match fitness was {cond}%.\n\
                     Guidance: Own the lapse or cite tired legs if late in the match; do not deny the tracking data. Manager film-room credibility: {} ({cred}).",
                    m.gf,
                    m.ga,
                    rc.actor_avg_speed,
                    credibility_label(cred)
                );
                let cr = if minute >= 70 {
                    format!("Fair point on {minute}', boss — my legs were heavy by then, I know I have to get back quicker.")
                } else {
                    format!("Hands up on {minute}', boss. I switched off for a couple seconds there — won't happen again.")
                };
                let imp = CoachingImprint {
                    target: None,
                    pass_bias: 0.0,
                    shot_bias: 0.0,
                    hesitation: 0.0,
                    track_bias: 0.14,
                    matches_left: 4,
                    label: "Track runners back sharply".into(),
                    source_fixture: Some(m.fixture_id),
                };
                (pb, cr, Some(imp), 3)
            } else {
                let pb = format!(
                    "[Match Moment Facts — vs {opponent} ({}-{}), around {minute}']\n\
                     VERDICT: MANAGER_WRONG_FACTUAL.\n\
                     Ground truth: Tracking tape around {minute}' shows you were actively moving ({:.1} m/s) and holding your shape — not jogging or switching off.\n\
                     Anti-sycophancy rule: Push back politely or firmly in character; do not accept unfair blame.",
                    m.gf, m.ga, rc.actor_avg_speed
                );
                let cr = format!("With respect, boss, look at the tape again around {minute}' — I was busting a gut getting back into shape there.");
                (pb, cr, None, -3)
            };
            return Some(FilmAnalysis {
                fixture_id: m.fixture_id,
                opponent,
                minute,
                verdict,
                target_id,
                target_name,
                tone,
                prompt_block,
                classic_reply,
                imprint_candidate: imprint,
                credibility_delta: cred_delta,
            });
        }
    }

    // 6. On-ball DecisionMoment ground-truth evaluation (the core "why didn't you pass to Sanchez at 16'?" loop).
    if let Some(dm) = matching_decisions.first().copied() {
        return Some(evaluate_decision(
            world,
            career,
            player,
            m,
            detail,
            dm,
            target_id,
            target_name.as_deref(),
            &opponent,
            tone,
        ));
    }

    // 7. No DecisionMoment for this player in that window — check DShot / DPass / FrameRing to see what REALLY happened!
    let other_decision = detail
        .decisions
        .iter()
        .find(|d| d.team == 0 && d.actor_id != actor_id && d.minute >= lo && d.minute <= hi);

    let mut truth_parts: Vec<String> = Vec::new();
    let actor_shot = detail.shots.iter().find(|s| s.us && s.player == actor_id && s.minute >= lo && s.minute <= hi);
    let actor_pass = detail.passes.iter().find(|p| p.player == actor_id && p.minute >= lo && p.minute <= hi);

    if let Some(sh) = actor_shot {
        let outcome_str = if sh.goal { "scored" } else if sh.on_target { "forced a save" } else { "went off target" };
        truth_parts.push(format!("At {}', you took a shot ({:.2} xG, {outcome_str})", sh.minute, sh.xg));
        if let Some(ref rc) = ring_info {
            if let (Some(tn), Some(od)) = (target_name.as_deref(), rc.target_nearest_opp) {
                if od < 2.6 || !rc.lane_clear {
                    truth_parts.push(format!("{tn} was tightly marked ({od:.1}m from nearest defender{})", if rc.lane_clear { "" } else { ", passing lane blocked" }));
                } else {
                    truth_parts.push(format!("{tn} had space ({od:.1}m from nearest defender, lane clear)"));
                }
            }
        }
        let verdict = if sh.goal {
            FilmVerdict::GoodDecisionOrScored
        } else if ring_info.as_ref().is_some_and(|rc| rc.lane_clear && rc.target_nearest_opp.is_some_and(|d| d >= 3.8)) {
            FilmVerdict::ClearMiss
        } else {
            FilmVerdict::Debatable5050
        };
        let prompt_block = build_generic_prompt(player, m, &opponent, sh.minute, verdict, &truth_parts.join(". "), cred);
        let classic_reply = build_classic_reply(player, verdict, sh.minute, target_name.as_deref(), &truth_parts.join(". "));
        let cred_delta = match verdict {
            FilmVerdict::ClearMiss => 3,
            FilmVerdict::Debatable5050 => 1,
            FilmVerdict::GoodDecisionOrScored => -1,
            _ => 0,
        };
        return Some(FilmAnalysis {
            fixture_id: m.fixture_id,
            opponent,
            minute: sh.minute,
            verdict,
            target_id,
            target_name,
            tone,
            prompt_block,
            classic_reply,
            imprint_candidate: (verdict == FilmVerdict::ClearMiss).then(|| CoachingImprint {
                target: target_id,
                pass_bias: if target_id.is_some() { 0.16 } else { 0.10 },
                shot_bias: -0.14,
                hesitation: 0.0,
                track_bias: 0.0,
                matches_left: 4,
                label: match target_id.map(|id| surname(&player_name(world, career, id))) {
                    Some(n) => format!("Look for {n} before shooting"),
                    None => "Pick the higher-percentage pass".into(),
                },
                source_fixture: Some(m.fixture_id),
            }),
            credibility_delta: cred_delta,
        });
    }

    if has_specific_minute && actor_pass.is_none() && !ring_info.as_ref().is_some_and(|r| r.actor_held_ball) {
        // Player genuinely wasn't on the ball around that minute!
        let culprit = other_decision
            .map(|d| (d.actor_id, d.minute, action_verb(d.action)))
            .or_else(|| {
                ring_info
                    .as_ref()
                    .and_then(|rc| rc.actual_holder_id)
                    .filter(|&id| id != actor_id)
                    .map(|id| (id, minute, "had the ball"))
            });
        let detail_str = match culprit {
            Some((cid, cm, verb)) => {
                let cname = player_name(world, career, cid);
                let extra_target = match (target_name.as_deref(), ring_info.as_ref().and_then(|r| r.target_nearest_opp)) {
                    (Some(tn), Some(od)) if od < 2.8 => format!(" and {tn} was tightly marked ({od:.1}m)"),
                    _ => String::new(),
                };
                format!("Around {lo}'–{hi}', you had no attacking-third touch on the ball; {cname} {verb} at {cm}'{extra_target}")
            }
            None => format!("Around {lo}'–{hi}', you did not have an attacking-third decision on the ball"),
        };
        let prompt_block = build_generic_prompt(player, m, &opponent, minute, FilmVerdict::ManagerWrongFactual, &detail_str, cred);
        let classic_reply = build_classic_reply(player, FilmVerdict::ManagerWrongFactual, minute, target_name.as_deref(), &detail_str);
        return Some(FilmAnalysis {
            fixture_id: m.fixture_id,
            opponent,
            minute,
            verdict: FilmVerdict::ManagerWrongFactual,
            target_id,
            target_name,
            tone,
            prompt_block,
            classic_reply,
            imprint_candidate: None,
            credibility_delta: -4,
        });
    }

    None
}

#[allow(clippy::too_many_arguments)]
fn evaluate_decision(
    world: &World,
    career: &Career,
    player: &Player,
    m: &BookMatch,
    detail: &MatchDetail,
    dm: &DecisionMoment,
    target_id: Option<Id>,
    _target_name: Option<&str>,
    opponent: &str,
    tone: FilmTone,
) -> FilmAnalysis {
    let cred = career.talk.film_credibility;
    let p = &player.hidden.personality;
    let high_ego = p.self_confidence >= 72 || p.independence >= 72;
    let professional = p.professionalism >= 68 && p.cooperativeness >= 58;

    // Pick the relevant open option: explicit target if mentioned, else the #1 open option.
    let chosen_opt: Option<&OpenOption> = match target_id {
        Some(tid) => dm.open_teammates.iter().find(|o| o.id == tid),
        None => dm.open_teammates.first(),
    };
    let eff_target_id = target_id.or_else(|| chosen_opt.map(|o| o.id));
    let eff_target_name = eff_target_id.map(|id| player_name(world, career, id));
    let t_label = eff_target_name.as_deref().unwrap_or("your teammate");

    // Check teammate-to-teammate chemistry/rivalry if a target is involved.
    let mate_rel = eff_target_id.map(|tid| relations::get(world, career, Who::Player(player.id), Who::Player(tid)));
    let mate_friction = mate_rel.is_some_and(|r| r.rivalry >= 25 || r.trust <= -15);
    let mate_bond = mate_rel.is_some_and(|r| r.trust >= 30);

    // Did the actor actually pass to the mentioned teammate?
    if target_id.is_some() && dm.target_id == target_id && dm.action == DecisionAction::Pass {
        let outcome = if dm.succeeded { "and completed the pass" } else { "and tried to find him, though it was cut out" };
        let fact = format!("At {}', you DID play the ball to {t_label} ({outcome}).", dm.minute);
        let prompt_block = build_generic_prompt(player, m, opponent, dm.minute, FilmVerdict::ManagerWrongFactual, &fact, cred);
        let classic_reply = format!("Boss, I did play it to {} at {}' — {}.", surname(t_label), dm.minute, if dm.succeeded { "it reached him cleanly" } else { "the defender just got a toe to it" });
        return FilmAnalysis {
            fixture_id: m.fixture_id,
            opponent: opponent.into(),
            minute: dm.minute,
            verdict: FilmVerdict::ManagerWrongFactual,
            target_id: eff_target_id,
            target_name: eff_target_name,
            tone,
            prompt_block,
            classic_reply,
            imprint_candidate: None,
            credibility_delta: -3,
        };
    }

    // Outcome bias check: did the shot go in?!
    if dm.action == DecisionAction::Shot && dm.outcome_goal {
        let opt_note = chosen_opt
            .map(|o| format!(" ({t_label} was also open at {:.1}m space)", o.nearest_opp_dist))
            .unwrap_or_default();
        let fact = format!(
            "At {}', you shot from {} ({:.2} xG) AND SCORED{opt_note}.",
            dm.minute,
            zone_word(dm.actor_pos),
            dm.xg
        );
        let prompt_block = format!(
            "[Match Moment Facts — vs {opponent} ({}-{}), {}']\n\
             VERDICT: GOOD_DECISION_OR_SCORED.\n\
             Ground truth: {fact}\n\
             Anti-sycophancy rule: You literally scored from that strike! Push back with confidence/humour if the boss nitpicks a goal, while acknowledging the tactical point if you're humble.",
            m.gf, m.ga, dm.minute
        );
        let classic_reply = if high_ego {
            format!("Come on boss, I stuck it in the net at {}'! If I see the corner like that, I'm backing myself every time.", dm.minute)
        } else {
            format!("Fair enough if {} had space at {}', boss, though I'm glad that one hit the back of the net!", surname(t_label), dm.minute)
        };
        return FilmAnalysis {
            fixture_id: m.fixture_id,
            opponent: opponent.into(),
            minute: dm.minute,
            verdict: FilmVerdict::GoodDecisionOrScored,
            target_id: eff_target_id,
            target_name: eff_target_name,
            tone,
            prompt_block,
            classic_reply,
            imprint_candidate: None,
            credibility_delta: -1,
        };
    }

    // Evaluate whether the missed option was genuinely clear, debatable, or factually marked/blocked.
    let mut excuses: Vec<String> = Vec::new();
    let verdict = match chosen_opt {
        None => {
            // Mentioned teammate wasn't even among the top open options!
            excuses.push(format!("{t_label} was not an open passing option in the attacking half at {}'", dm.minute));
            FilmVerdict::ManagerWrongFactual
        }
        Some(opt) => {
            if !opt.lane_clear || opt.nearest_opp_dist < 2.5 {
                if !opt.lane_clear {
                    excuses.push(format!("the passing lane to {t_label} was blocked by a defender"));
                }
                if opt.nearest_opp_dist < 2.5 {
                    excuses.push(format!("{t_label} had a marker tight on him ({:.1}m away)", opt.nearest_opp_dist));
                }
                FilmVerdict::ManagerWrongFactual
            } else {
                if opt.facing_dot < -0.15 {
                    excuses.push(format!("your body was facing away from {t_label} (blind side)"));
                }
                if dm.pressure >= 0.62 {
                    excuses.push("you were under heavy immediate pressure".into());
                }
                if dm.weak_foot {
                    excuses.push("the defender forced you onto your weaker foot".into());
                }
                if dm.stamina < 0.62 {
                    excuses.push(format!("you were tiring ({}% fitness)", (dm.stamina * 100.0).round() as u8));
                }
                if opt.window_ms < 580 {
                    excuses.push(format!("the window was tiny (~{}ms before a defender closed)", opt.window_ms));
                }
                let clearly_better = opt.nearest_opp_dist >= 3.8
                    && opt.pass_prob >= 0.65
                    && (dm.action != DecisionAction::Shot || opt.receiver_xg >= dm.xg + 0.05 || (!dm.succeeded && dm.xg < 0.14));

                if clearly_better && excuses.len() <= 1 && opt.facing_dot >= -0.15 {
                    FilmVerdict::ClearMiss
                } else {
                    FilmVerdict::Debatable5050
                }
            }
        }
    };

    let action_desc = match dm.action {
        DecisionAction::Shot => format!(
            "shot from {} ({:.2} xG, {})",
            zone_word(dm.actor_pos),
            dm.xg,
            if dm.succeeded { "saved/on target" } else { "off target/blocked" }
        ),
        DecisionAction::Pass => {
            let actual_to = dm.target_id.map(|id| player_name(world, career, id)).unwrap_or_else(|| "another teammate".into());
            format!(
                "passed to {actual_to} ({})",
                if dm.succeeded { "completed" } else { "intercepted/misplaced" }
            )
        }
        _ => format!("{} {}", action_verb(dm.action), zone_word(dm.actor_pos)),
    };

    let opt_desc = match chosen_opt {
        Some(o) => format!(
            "{t_label} was {} ({:.1}m away, nearest defender {:.1}m, lane {}, pass prob {}%, est. receiver xG {:.2}, window ~{}ms)",
            zone_word(o.pos),
            o.dist,
            o.nearest_opp_dist,
            if o.lane_clear { "clear" } else { "blocked" },
            (o.pass_prob * 100.0).round() as u8,
            o.receiver_xg,
            o.window_ms
        ),
        None => format!("{t_label} was either marked out of the play or too deep to be a realistic option"),
    };

    let score_ctx = match dm.score_diff {
        d if d > 0 => format!("leading by {d}"),
        d if d < 0 => format!("trailing by {}", -d),
        _ => "level".into(),
    };
    let tactic_ctx = if detail.mentality >= 70 {
        format!("Tactic: {} (high attacking mentality {} — encouraged to take risks)", detail.tactic, detail.mentality)
    } else if detail.mentality <= 35 {
        format!("Tactic: {} (cautious mentality {} — asked to protect possession)", detail.tactic, detail.mentality)
    } else {
        format!("Tactic: {} (balanced mentality {})", detail.tactic, detail.mentality)
    };
    let rel_note = if mate_friction {
        format!("Relationship with {t_label}: strained/frosty — you may subtly question his movement or trust in him.")
    } else if mate_bond {
        format!("Relationship with {t_label}: strong chemistry — you feel bad if you missed him.")
    } else {
        String::new()
    };
    let excuse_note = if excuses.is_empty() {
        "No strong physical excuse: light pressure, good body angle.".into()
    } else {
        format!("Mitigating context: {}.", excuses.join("; "))
    };
    let reaction_guide = match verdict {
        FilmVerdict::ClearMiss => {
            if high_ego && !professional {
                "Anti-sycophancy rule: The boss is right on the tape, so don't deny the facts — but stay true to your confident/stubborn streak ('I backed myself there') unless the manager is calm and has strong film credibility."
            } else {
                "The boss caught a real missed option on tape. Own it honestly in character; if they coach you constructively, commit to looking for that pass next match (you may set \"coaching_imprint\")."
            }
        }
        FilmVerdict::Debatable5050 => "Anti-sycophancy rule: This was a genuine 50/50 split-second call. Defend your read using the real mitigating context above (body angle/pressure/weak foot/window) rather than blindly rolling over.",
        FilmVerdict::ManagerWrongFactual => "Anti-sycophancy rule: The manager is factually wrong about the tape. Push back respectfully or sharply in character using the exact facts (blocked lane / tight marker / not open).",
        _ => "Respond naturally in character grounded in the exact match facts.",
    };

    let prompt_block = format!(
        "[Match Moment Facts — vs {opponent} ({}-{}), {}':{:02} (score {score_ctx})]\n\
         VERDICT: {}.\n\
         What happened: You {action_desc} under {} pressure (stamina {}%).\n\
         Option check: {opt_desc}.\n\
         {excuse_note}\n\
         {tactic_ctx}. Your attributes: Vision {}, Teamwork {}, Decisions {}, Flair {}.\n\
         {rel_note}\n\
         Manager film-room credibility: {} ({cred}).\n\
         {reaction_guide}",
        m.gf,
        m.ga,
        dm.minute,
        dm.second,
        verdict.tag(),
        if dm.pressure >= 0.62 { "heavy" } else if dm.pressure >= 0.32 { "moderate" } else { "light" },
        (dm.stamina * 100.0).round() as u8,
        player.attributes.vision,
        player.attributes.teamwork,
        player.attributes.decisions,
        player.attributes.flair,
        credibility_label(cred),
    );

    let classic_reply = match verdict {
        FilmVerdict::ClearMiss => {
            if tone == FilmTone::Harsh && high_ego {
                format!("Easy to say from the touchline, boss. At {}' I fancied my chances — I'm not going to stop backing myself just because one didn't come off.", dm.minute)
            } else if mate_friction {
                format!("Yeah, looking at {}' {} had space, I just wasn't sure he was going to stay onside for it. I'll look up earlier next time.", dm.minute, surname(t_label))
            } else {
                format!("Fair play boss, I see it now on the {}' clip — {} was completely free there. I'll scan earlier and find him next match.", dm.minute, surname(t_label))
            }
        }
        FilmVerdict::Debatable5050 => {
            let reason = excuses.first().cloned().unwrap_or_else(|| "it happened in half a second".into());
            format!("I hear you on {}', boss, but {reason}. In real time that pass was a lot tighter than it looks frozen on screen.", dm.minute)
        }
        FilmVerdict::ManagerWrongFactual => {
            let reason = excuses.first().cloned().unwrap_or_else(|| format!("{t_label} wasn't open"));
            format!("Hold on boss — look again at {}', {reason}. If I force that pass there, they counter straight through us.", dm.minute)
        }
        _ => format!("I remember that spell around {}' against {opponent}, boss — we can definitely sharpen it up.", dm.minute),
    };

    let imprint_candidate = if matches!(verdict, FilmVerdict::ClearMiss | FilmVerdict::Debatable5050) && tone != FilmTone::Harsh {
        Some(CoachingImprint {
            target: eff_target_id,
            pass_bias: if eff_target_id.is_some() { 0.18 } else { 0.10 },
            shot_bias: if dm.action == DecisionAction::Shot { -0.14 } else { 0.0 },
            hesitation: 0.0,
            track_bias: 0.0,
            matches_left: 4,
            label: match eff_target_id.map(|id| surname(&player_name(world, career, id))) {
                Some(n) if dm.action == DecisionAction::Shot => format!("Look for {n} before shooting"),
                Some(n) => format!("Scan early for {n}"),
                None => "Choose the higher-percentage pass".into(),
            },
            source_fixture: Some(m.fixture_id),
        })
    } else {
        None
    };

    let credibility_delta = match verdict {
        FilmVerdict::ClearMiss => 3,
        FilmVerdict::Debatable5050 => 1,
        FilmVerdict::ManagerWrongFactual => -4,
        FilmVerdict::GoodDecisionOrScored => -1,
        FilmVerdict::OffBallLapse => 3,
        FilmVerdict::PraiseGrounded => 2,
    };

    FilmAnalysis {
        fixture_id: m.fixture_id,
        opponent: opponent.into(),
        minute: dm.minute,
        verdict,
        target_id: eff_target_id,
        target_name: eff_target_name,
        tone,
        prompt_block,
        classic_reply,
        imprint_candidate,
        credibility_delta,
    }
}

fn build_generic_prompt(player: &Player, m: &BookMatch, opponent: &str, minute: u16, verdict: FilmVerdict, fact: &str, cred: i8) -> String {
    format!(
        "[Match Moment Facts — vs {opponent} ({}-{}), around {minute}']\n\
         VERDICT: {}.\n\
         Ground truth: {fact}.\n\
         Your attributes: Vision {}, Teamwork {}, Decisions {}. Manager film-room credibility: {} ({cred}).\n\
         Anti-sycophancy rule: Stick strictly to the ground truth above; push back realistically if the manager misremembered.",
        m.gf,
        m.ga,
        verdict.tag(),
        player.attributes.vision,
        player.attributes.teamwork,
        player.attributes.decisions,
        credibility_label(cred),
    )
}

fn build_classic_reply(_player: &Player, verdict: FilmVerdict, minute: u16, target_name: Option<&str>, fact: &str) -> String {
    match verdict {
        FilmVerdict::ManagerWrongFactual => format!("Boss, check the tape around {minute}' — {fact}."),
        FilmVerdict::ClearMiss => match target_name {
            Some(t) => format!("You've got me there on {minute}', boss — {} was open and I missed him. I'll fix that next game.", surname(t)),
            None => format!("Fair call on {minute}', boss. I should have picked the better pass there."),
        },
        FilmVerdict::Debatable5050 => format!("That {minute}' moment was tight in real time, boss — {fact}."),
        _ => format!("I take your point on {minute}', boss."),
    }
}

/// Applies deterministic film-room consequences after a turn:
/// - shifts `career.talk.film_credibility` (-50..=50)
/// - records a memory receipt
/// - installs a decaying `CoachingImprint` (with flair over-coaching guard)
/// - in classic (non-AI-led) mode, applies the tone-vs-truth trust/respect/morale deltas.
pub fn apply_consequences(
    world: &World,
    career: &mut Career,
    player_id: Id,
    analysis: &FilmAnalysis,
    ai_led: bool,
    explicit_imprint: Option<&str>,
    notes: &mut Vec<String>,
) -> (i32, i32, i32) {
    // 1. Update Manager Credibility ("Ball Knowledge").
    let before_cred = career.talk.film_credibility;
    career.talk.film_credibility = (i16::from(before_cred) + i16::from(analysis.credibility_delta)).clamp(-50, 50) as i8;
    if analysis.credibility_delta >= 3 {
        notes.push(format!("Sharp tape call ({}') — your tactical credibility rose.", analysis.minute));
    } else if analysis.credibility_delta <= -3 {
        notes.push(format!("Factual slip on the {}' footage — players notice when the tape doesn't match.", analysis.minute));
    }

    // 2. Tone-vs-truth matrix (applied directly in Classic mode; AI-led mode lets the LLM adjust
    //    relationship/morale while Rust guarantees factual credibility + coaching imprints).
    let (mut trust, mut respect, mut mood) = (0i32, 0i32, 0i32);
    let high_ego = world.player(player_id).is_some_and(|p| p.hidden.personality.self_confidence >= 72 || p.hidden.personality.independence >= 72);

    if !ai_led {
        match (analysis.verdict, analysis.tone) {
            (FilmVerdict::ClearMiss | FilmVerdict::OffBallLapse, FilmTone::Constructive | FilmTone::Neutral) => {
                trust = 2;
                respect = 3;
                mood = 0;
            }
            (FilmVerdict::ClearMiss | FilmVerdict::OffBallLapse, FilmTone::Harsh) => {
                trust = if high_ego { -3 } else { -1 };
                respect = 1;
                mood = if high_ego { -4 } else { -2 };
            }
            (FilmVerdict::ManagerWrongFactual, FilmTone::Harsh) => {
                trust = -4;
                respect = -4;
                mood = -3;
            }
            (FilmVerdict::ManagerWrongFactual, _) => {
                trust = -1;
                respect = -2;
                mood = -1;
            }
            (FilmVerdict::PraiseGrounded, _) => {
                trust = 2;
                respect = 1;
                mood = 3;
            }
            (FilmVerdict::GoodDecisionOrScored, FilmTone::Harsh) => {
                trust = -2;
                respect = -2;
                mood = -2;
            }
            _ => {}
        }
    }

    // 3. Install coaching imprint when warranted (explicit AI verdict OR constructive ClearMiss / OffBallLapse).
    let imprint_to_add = if let Some(code) = explicit_imprint {
        parse_imprint_verdict(world, career, code, analysis)
    } else if matches!(analysis.verdict, FilmVerdict::ClearMiss | FilmVerdict::OffBallLapse) && analysis.tone != FilmTone::Harsh {
        analysis.imprint_candidate.clone()
    } else {
        None
    };

    if let Some(mut imp) = imprint_to_add {
        let flair = world.player(player_id).map(|p| p.attributes.flair).unwrap_or(50);
        let existing_count = career.talk.coaching_imprints.get(&player_id).map(|v| v.len()).unwrap_or(0);
        if flair >= 72 && existing_count >= 2 {
            imp.hesitation = 0.08;
            notes.push("Over-coaching warning: heavy tape instructions are making this flair player second-guess his instincts.".into());
        }
        let label = imp.label.clone();
        let entry = career.talk.coaching_imprints.entry(player_id).or_default();
        // Deduplicate by target + shot/track intent so stacking stays clean.
        entry.retain(|e| !(e.target == imp.target && (e.shot_bias < 0.0) == (imp.shot_bias < 0.0) && (e.track_bias > 0.0) == (imp.track_bias > 0.0)));
        if entry.len() >= 3 {
            entry.remove(0);
        }
        entry.push(imp);
        notes.push(format!("Film-room imprint set (next 4 games): {label}."));
    }

    // 4. Record memory receipt so the player remembers this tape review.
    let (mem_text, emotion) = match analysis.verdict {
        FilmVerdict::ClearMiss => (
            format!("reviewed the {}' clip against {} in the film room", analysis.minute, analysis.opponent),
            if analysis.tone == FilmTone::Harsh { -1 } else { 1 },
        ),
        FilmVerdict::OffBallLapse => (
            format!("went over off-the-ball tracking from {}' against {}", analysis.minute, analysis.opponent),
            if analysis.tone == FilmTone::Harsh { -1 } else { 1 },
        ),
        FilmVerdict::ManagerWrongFactual => (
            format!("pushed back after being blamed unfairly over {}' against {}", analysis.minute, analysis.opponent),
            -2,
        ),
        FilmVerdict::PraiseGrounded => (
            format!("was praised for his {}' play against {}", analysis.minute, analysis.opponent),
            2,
        ),
        _ => (format!("discussed the {}' moment against {}", analysis.minute, analysis.opponent), 0),
    };
    memory::remember(career, Who::Player(player_id), MemKind::Talk, &[Who::User], &mem_text, emotion, 4);

    (trust, respect, mood)
}

fn parse_imprint_verdict(world: &World, career: &Career, code: &str, analysis: &FilmAnalysis) -> Option<CoachingImprint> {
    let raw = code.trim();
    let lower = raw.to_lowercase();
    if lower == "shoot_less" {
        return Some(CoachingImprint {
            target: analysis.target_id,
            pass_bias: 0.12,
            shot_bias: -0.16,
            hesitation: 0.0,
            track_bias: 0.0,
            matches_left: 4,
            label: "Be more selective with long shots".into(),
            source_fixture: Some(analysis.fixture_id),
        });
    }
    if lower == "track_back" {
        return Some(CoachingImprint {
            target: None,
            pass_bias: 0.0,
            shot_bias: 0.0,
            hesitation: 0.0,
            track_bias: 0.15,
            matches_left: 4,
            label: "Track runners back sharply".into(),
            source_fixture: Some(analysis.fixture_id),
        });
    }
    if let Some(name_part) = raw.strip_prefix("pass_to:").or_else(|| raw.strip_prefix("PASS_TO:")) {
        let q = name_part.trim().to_lowercase();
        let tid = world
            .squad(career.club_id)
            .find(|p| p.person.full_name().to_lowercase().contains(&q))
            .map(|p| p.id)
            .or(analysis.target_id);
        let label = match tid {
            Some(id) => format!("Look for {} in space", surname(&player_name(world, career, id))),
            None => "Scan earlier for open teammates".into(),
        };
        return Some(CoachingImprint {
            target: tid,
            pass_bias: 0.18,
            shot_bias: -0.06,
            hesitation: 0.0,
            track_bias: 0.0,
            matches_left: 4,
            label,
            source_fixture: Some(analysis.fixture_id),
        });
    }
    None
}

#[derive(Debug, Clone, Copy)]
enum StaffVoiceKind {
    Assistant,
    Analyst,
    AttackingCoach,
}

#[derive(Debug, Clone)]
struct StaffVoice {
    role: String,
    surname: Option<String>,
    /// Formatted "Role Surname" (e.g. "Asst. Manager Parrilla") or role fallback if vacant.
    byline: String,
    /// Analytical/tactical reliability (1..=100) driving tape accuracy and clip count.
    reliability: u8,
    /// Data presentation clarity (1..=100) driving how detailed the staff notes are.
    clarity: u8,
}

fn short_staff_role(role: StaffRole) -> &'static str {
    match role {
        StaffRole::AssistantManager => "Asst. Manager",
        StaffRole::HeadPerformanceAnalyst => "Lead Analyst",
        StaffRole::Analyst => "Performance Analyst",
        StaffRole::Coach => "Coach",
        StaffRole::SetPieceCoach => "Set-Piece Coach",
        _ => role.title(),
    }
}

fn staff_attr_or(v: u8, fallback: u8) -> u32 {
    if v > 0 { u32::from(v) } else { u32::from(fallback) }
}

fn pick_staff_voice(world: &World, club_id: Id, kind: StaffVoiceKind) -> StaffVoice {
    let staff: Vec<_> = world.club_staff(club_id).collect();
    let picked = match kind {
        StaffVoiceKind::Assistant => staff
            .iter()
            .copied()
            .find(|s| s.role == StaffRole::AssistantManager)
            .or_else(|| {
                staff
                    .iter()
                    .copied()
                    .filter(|s| s.role == StaffRole::Coach)
                    .max_by_key(|s| s.attributes.tactical)
            }),
        StaffVoiceKind::Analyst => staff
            .iter()
            .copied()
            .filter(|s| matches!(s.role, StaffRole::HeadPerformanceAnalyst | StaffRole::Analyst))
            .max_by_key(|s| (u8::from(s.role == StaffRole::HeadPerformanceAnalyst), s.attributes.analysing_data))
            .or_else(|| staff.iter().copied().find(|s| s.role == StaffRole::AssistantManager)),
        StaffVoiceKind::AttackingCoach => staff
            .iter()
            .copied()
            .filter(|s| s.role == StaffRole::Coach)
            .max_by_key(|s| s.attributes.attacking)
            .or_else(|| staff.iter().copied().find(|s| s.role == StaffRole::AssistantManager)),
    };

    if let Some(s) = picked {
        let a = &s.attributes;
        let base = staff_attr_or(a.coaching, 55) as u8;
        let tac = staff_attr_or(a.tactical, base);
        let ja = staff_attr_or(a.judging_ability, base);
        let ad = staff_attr_or(a.analysing_data, tac as u8);
        let jpd = staff_attr_or(a.judging_player_data, ja as u8);
        let pd = staff_attr_or(a.presenting_data, ad as u8);
        let att = staff_attr_or(a.attacking, base);
        let mm = staff_attr_or(a.man_management, base);
        let (rel, clar) = match kind {
            StaffVoiceKind::Assistant => (
                (tac * 3 + ja * 2 + ad * 2 + jpd) / 8,
                (pd * 2 + tac + mm) / 4,
            ),
            StaffVoiceKind::Analyst => (
                (ad * 3 + jpd * 3 + tac * 2) / 8,
                (pd * 3 + ad) / 4,
            ),
            StaffVoiceKind::AttackingCoach => (
                (att * 3 + tac * 2 + ja * 2 + ad) / 8,
                (pd * 2 + staff_attr_or(a.coaching, base) + tac) / 4,
            ),
        };
        let role = short_staff_role(s.role).to_string();
        let sn = surname(&s.person.full_name());
        let byline = format!("{role} {sn}");
        StaffVoice {
            role,
            surname: Some(sn),
            byline,
            reliability: rel.clamp(1, 100) as u8,
            clarity: clar.clamp(1, 100) as u8,
        }
    } else {
        let role = match kind {
            StaffVoiceKind::Assistant => "Asst. Manager",
            StaffVoiceKind::Analyst => "Performance Analyst",
            StaffVoiceKind::AttackingCoach => "Coach",
        }
        .to_string();
        StaffVoice { byline: role.clone(), role, surname: None, reliability: 42, clarity: 40 }
    }
}

/// Option A filter: only treat a teammate as a genuine missed attacking option when
/// they are in the final third / box, ahead of the carrier (or a box cutback), in
/// clear sight, and with a realistic pass probability.
fn is_dangerous_final_third_option(actor_pos: (f32, f32), opt: &OpenOption) -> bool {
    if !opt.lane_clear || opt.pass_prob < 0.58 || opt.facing_dot < -0.10 || opt.dist > 34.0 {
        return false;
    }
    if opt.pos.0 < 0.67 {
        return false;
    }
    let min_prog = if actor_pos.0 >= 0.80 && opt.pos.0 >= 0.76 {
        actor_pos.0 - 0.06
    } else {
        actor_pos.0 + 0.03
    };
    if opt.pos.0 < min_prog {
        return false;
    }
    opt.receiver_xg >= 0.08 || (opt.pos.0 >= 0.78 && opt.nearest_opp_dist >= 3.8)
}

fn failed_action_phrase(a: DecisionAction) -> &'static str {
    match a {
        DecisionAction::Dribble => "was dispossessed dribbling",
        DecisionAction::Pass => "misplaced the pass",
        DecisionAction::Cross => "failed to connect on the cross",
        DecisionAction::Hold => "held onto the ball too long",
        DecisionAction::Clear => "cleared it hurriedly",
        DecisionAction::Shot => "shot",
    }
}

/// Scans the 0.5 Hz position ring for moments where an outfield player switched off
/// (slow recovery jogging) while the opposition carried the ball into our half.
fn find_off_ball_lapses(
    world: &World,
    career: &Career,
    m: &BookMatch,
    ring: &FrameRing,
    our_home: bool,
    analyst: &StaffVoice,
) -> Vec<(f32, TapeHighlight)> {
    let len = ring.pitch_length.max(1.0);
    let wid = ring.pitch_width.max(1.0);
    let our_range = if our_home { 0..11 } else { 11..22 };
    let opp_range = if our_home { 11..22 } else { 0..11 };
    let gk_slot = our_range.start;

    let pos_m = |pos: &[u8], slot: usize| -> Option<(f32, f32)> {
        let x = FrameRing::decode(*pos.get(slot * 2)?, len)?;
        let y = FrameRing::decode(*pos.get(slot * 2 + 1)?, wid)?;
        Some((x, y))
    };
    let to_team_frame = |p: (f32, f32)| -> (f32, f32) {
        if our_home {
            ((p.0 / len).clamp(0.0, 1.0), (p.1 / wid).clamp(0.0, 1.0))
        } else {
            ((1.0 - p.0 / len).clamp(0.0, 1.0), (1.0 - p.1 / wid).clamp(0.0, 1.0))
        }
    };

    let mut out: Vec<(f32, TapeHighlight)> = Vec::new();
    for slot in our_range.clone() {
        if slot == gk_slot {
            continue;
        }
        let mut streak_speeds: Vec<f32> = Vec::new();
        let mut streak_mid_sample: Option<(u16, u8, (f32, f32))> = None;
        let mut best_for_slot: Option<(f32, u16, u8, f32, (f32, f32), Id)> = None;

        for pair in ring.samples.windows(2) {
            let (s0, s1) = (&pair[0], &pair[1]);
            let opp_has_ball = opp_range.contains(&usize::from(s0.holder));
            let bx = FrameRing::decode(s0.ball[0], len).unwrap_or(len * 0.5);
            let by = FrameRing::decode(s0.ball[1], wid).unwrap_or(wid * 0.5);
            let ball_tf = to_team_frame((bx, by));
            let in_our_half = ball_tf.0 < 0.50;
            let dt_ok = s1.minute.abs_diff(s0.minute) <= 1;

            let mut pushed = false;
            if opp_has_ball && in_our_half && dt_ok {
                if let (Some(p0), Some(p1)) = (pos_m(&s0.pos, slot), pos_m(&s1.pos, slot)) {
                    let tf0 = to_team_frame(p0);
                    let d_ball = ((p0.0 - bx).powi(2) + (p0.1 - by).powi(2)).sqrt();
                    let d_move = ((p1.0 - p0.0).powi(2) + (p1.1 - p0.1).powi(2)).sqrt();
                    // Focus on players who should be defending in/around the play
                    // (not an isolated striker staying high as an outlet).
                    if tf0.0 <= 0.62 && d_ball <= 32.0 && d_move < 20.0 {
                        let speed = d_move / 2.0;
                        if speed < 2.35 {
                            streak_speeds.push(speed);
                            if streak_speeds.len() == 2 {
                                streak_mid_sample = Some((s0.minute, s0.second, tf0));
                            }
                            pushed = true;
                        }
                    }
                }
            }

            if !pushed {
                if streak_speeds.len() >= 3 {
                    if let Some((min, sec, tf)) = streak_mid_sample {
                        if let Some(pid) = ring
                            .player_at(slot, min)
                            .filter(|&pid| world.player(pid).is_none_or(|p| p.position != Position::ST))
                        {
                            let avg_speed = streak_speeds.iter().sum::<f32>() / streak_speeds.len() as f32;
                            let score = 2.1 + (2.4 - avg_speed).max(0.0) * 1.1 + (streak_speeds.len() as f32 * 0.15).min(0.6);
                            if best_for_slot.as_ref().is_none_or(|prev| score > prev.0) {
                                best_for_slot = Some((score, min, sec, avg_speed, tf, pid));
                            }
                        }
                    }
                }
                streak_speeds.clear();
                streak_mid_sample = None;
            }
        }
        if streak_speeds.len() >= 3 {
            if let Some((min, sec, tf)) = streak_mid_sample {
                if let Some(pid) = ring
                    .player_at(slot, min)
                    .filter(|&pid| world.player(pid).is_none_or(|p| p.position != Position::ST))
                {
                    let avg_speed = streak_speeds.iter().sum::<f32>() / streak_speeds.len() as f32;
                    let score = 2.1 + (2.4 - avg_speed).max(0.0) * 1.1 + (streak_speeds.len() as f32 * 0.15).min(0.6);
                    if best_for_slot.as_ref().is_none_or(|prev| score > prev.0) {
                        best_for_slot = Some((score, min, sec, avg_speed, tf, pid));
                    }
                }
            }
        }

        if let Some((score, min, sec, avg_speed, tf, pid)) = best_for_slot {
            let actor_name = player_name(world, career, pid);
            let actor_short = surname(&actor_name);
            let detail_text = if analyst.clarity < 52 {
                format!("Looked off the pace getting back as the opposition moved into our half.")
            } else {
                format!(
                    "Opposition broke into our half while {actor_short} jogged at {:.1} m/s instead of recovering shape.",
                    avg_speed
                )
            };
            out.push((
                score,
                TapeHighlight {
                    fixture_id: m.fixture_id,
                    minute: min,
                    second: sec,
                    category: "off_ball_lapse".into(),
                    verdict_tag: FilmVerdict::OffBallLapse.tag().into(),
                    actor_id: pid,
                    actor_name: actor_name.clone(),
                    target_id: None,
                    target_name: None,
                    title: format!("{} thinks {actor_short} was slow to track back in minute {min}", analyst.byline),
                    detail: detail_text,
                    starter_question: format!(
                        "{} flagged this minute {min} clip — when they carried into our half, why did your recovery speed drop off?",
                        analyst.byline
                    ),
                    severity: 2,
                    can_mediate: false,
                    actor_pos: Some([(tf.0 * 100.0).round() / 100.0, (tf.1 * 100.0).round() / 100.0]),
                    target_pos: None,
                    open_space_m: None,
                    action_kind: Some("tracking".into()),
                    frame: None,
                    staff_role: Some(analyst.role.clone()),
                    staff_name: analyst.surname.clone(),
                },
            ));
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.truncate(2);
    out
}

/// Builds the auto-flagged "Coach's Tape" view (balanced 1–5 highest-leverage
/// staff-attributed moments, replay slot player map for the 2D Telestrator, and
/// active coaching imprints).
pub fn match_film_view(world: &World, career: &Career, fixture_id: Option<u32>) -> MatchFilmView {
    let cred = career.talk.film_credibility;
    let active_imprints: Vec<PlayerImprintView> = career
        .talk
        .coaching_imprints
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(&pid, v)| PlayerImprintView {
            player_id: pid,
            player_name: player_name(world, career, pid),
            imprints: v.clone(),
        })
        .collect();

    let Some(m) = find_match(career, fixture_id) else {
        return MatchFilmView {
            manager_credibility: cred,
            credibility_label: credibility_label(cred).into(),
            active_imprints,
            ..MatchFilmView::default()
        };
    };

    let opponent = club_name(world, career, m.opponent_id);
    let score = format!("{}-{}", m.gf, m.ga);
    let Some(detail) = m.detail.as_deref() else {
        return MatchFilmView {
            fixture_id: m.fixture_id,
            opponent,
            score,
            has_film_data: false,
            manager_credibility: cred,
            credibility_label: credibility_label(cred).into(),
            highlights: Vec::new(),
            slot_players: Vec::new(),
            active_imprints,
        };
    };

    // Build 22-slot player lookup for the Telestrator (preferring DClips.slot_ids, falling back to FrameRing.slot_ids).
    let our_home = matches!(m.venue, Venue::Home | Venue::Neutral);
    let raw_slots: &[Id] = detail
        .clips
        .as_ref()
        .filter(|c| !c.slot_ids.is_empty())
        .map(|c| c.slot_ids.as_slice())
        .or_else(|| detail.ring.as_ref().map(|r| r.slot_ids.as_slice()))
        .unwrap_or(&[]);

    let slot_players: Vec<SlotPlayerInfo> = raw_slots
        .iter()
        .enumerate()
        .filter_map(|(idx, &id)| {
            if id == 0 {
                return None;
            }
            let is_home_slot = idx < 11;
            let us = is_home_slot == our_home;
            let p = world.player(id);
            let name = p.map(|x| x.person.full_name()).unwrap_or_else(|| player_name(world, career, id));
            let number = p.and_then(|x| x.contract.as_ref()).and_then(|c| c.squad_number).unwrap_or((idx % 11 + 1) as u8);
            Some(SlotPlayerInfo { slot: idx as u8, id, name, number, us })
        })
        .collect();

    let asst_voice = pick_staff_voice(world, career.club_id, StaffVoiceKind::Assistant);
    let analyst_voice = pick_staff_voice(world, career.club_id, StaffVoiceKind::Analyst);
    let coach_voice = pick_staff_voice(world, career.club_id, StaffVoiceKind::AttackingCoach);

    let mut issues: Vec<(f32, TapeHighlight)> = Vec::new();
    let mut misleading_issues: Vec<(f32, TapeHighlight)> = Vec::new();
    let mut positives: Vec<(f32, TapeHighlight)> = Vec::new();

    // Staff reliability & clarity drive both tape depth and whether weak staff
    // slip plausible-but-misleading reads into Coach's Tape (catching managers
    // who confront players without checking the 2D replay first).
    let team_reliability = ((u16::from(asst_voice.reliability)
        + u16::from(analyst_voice.reliability) * 2
        + u16::from(coach_voice.reliability))
        / 4) as u8;
    let max_total_clips: usize = if team_reliability >= 72 {
        5
    } else if team_reliability >= 54 {
        4
    } else if team_reliability >= 38 {
        3
    } else {
        2
    };
    let max_misleading: usize = if team_reliability >= 68 {
        0
    } else if team_reliability >= 50 {
        1
    } else {
        2
    };

    // 1. Mine DecisionMoments for Option A final-third/box issues, standout finishes,
    //    and (when staff reliability is weak) plausible-sounding misleading reads.
    for dm in detail.decisions.iter().filter(|d| d.team == 0) {
        let actor_name = player_name(world, career, dm.actor_id);
        let actor_short = surname(&actor_name);
        if dm.action == DecisionAction::Shot && dm.outcome_goal {
            let detail_text = if coach_voice.clarity < 52 {
                format!("Well-taken finish from {}.", zone_word(dm.actor_pos))
            } else {
                format!("Converted a {:.2} xG chance from {}.", dm.xg, zone_word(dm.actor_pos))
            };
            positives.push((
                2.4 + dm.xg * 2.0,
                TapeHighlight {
                    fixture_id: m.fixture_id,
                    minute: dm.minute,
                    second: dm.second,
                    category: "standout_play".into(),
                    verdict_tag: FilmVerdict::PraiseGrounded.tag().into(),
                    actor_id: dm.actor_id,
                    actor_name: actor_name.clone(),
                    target_id: None,
                    target_name: None,
                    title: format!("{} highlights clinical finish by {actor_short} in minute {}", coach_voice.byline, dm.minute),
                    detail: detail_text,
                    starter_question: format!(
                        "{} pulled this minute {} clip — brilliant finish, loved how you took that chance.",
                        coach_voice.byline, dm.minute
                    ),
                    severity: 1,
                    can_mediate: false,
                    actor_pos: Some([dm.actor_pos.0, dm.actor_pos.1]),
                    target_pos: None,
                    open_space_m: None,
                    action_kind: Some("shot".into()),
                    frame: (dm.frame > 0).then_some(dm.frame),
                    staff_role: Some(coach_voice.role.clone()),
                    staff_name: coach_voice.surname.clone(),
                },
            ));
            continue;
        }
        if let Some(best_opt) = dm
            .open_teammates
            .iter()
            .find(|o| is_dangerous_final_third_option(dm.actor_pos, o) && o.nearest_opp_dist >= 3.6)
        {
            let target_name = player_name(world, career, best_opt.id);
            let target_short = surname(&target_name);
            let is_shot = dm.action == DecisionAction::Shot;
            let xg_gap = best_opt.receiver_xg - dm.xg;
            let capped_space = best_opt.nearest_opp_dist.min(8.0);
            if is_shot && !dm.outcome_goal && (xg_gap >= 0.05 || (dm.xg < 0.14 && best_opt.receiver_xg >= 0.09)) {
                let weight = 3.2 + xg_gap.max(0.0) * 8.0 + best_opt.receiver_xg * 2.5 + (capped_space / 8.0) * 0.6;
                let detail_text = if asst_voice.clarity < 52 {
                    format!("Forced the shot instead of looking for {target_short} {}.", zone_word(best_opt.pos))
                } else {
                    format!(
                        "Took a {:.2} xG shot while {target_short} was unmarked {} ({:.1}m space, {:.2} est. xG, clear lane).",
                        dm.xg,
                        zone_word(best_opt.pos),
                        best_opt.nearest_opp_dist,
                        best_opt.receiver_xg
                    )
                };
                issues.push((
                    weight,
                    TapeHighlight {
                        fixture_id: m.fixture_id,
                        minute: dm.minute,
                        second: dm.second,
                        category: "wasteful_shot".into(),
                        verdict_tag: FilmVerdict::ClearMiss.tag().into(),
                        actor_id: dm.actor_id,
                        actor_name: actor_name.clone(),
                        target_id: Some(best_opt.id),
                        target_name: Some(target_name.clone()),
                        title: format!(
                            "{} suggests {actor_short} shot instead of squaring to {target_short} in minute {}",
                            asst_voice.byline, dm.minute
                        ),
                        detail: detail_text,
                        starter_question: format!(
                            "{} flagged this minute {} clip — why did you shoot instead of squaring to {target_short}? He was unmarked with a clear lane.",
                            asst_voice.byline, dm.minute
                        ),
                        severity: if xg_gap >= 0.12 { 3 } else { 2 },
                        can_mediate: true,
                        actor_pos: Some([dm.actor_pos.0, dm.actor_pos.1]),
                        target_pos: Some([best_opt.pos.0, best_opt.pos.1]),
                        open_space_m: Some(best_opt.nearest_opp_dist),
                        action_kind: Some("shot".into()),
                        frame: (dm.frame > 0).then_some(dm.frame),
                        staff_role: Some(asst_voice.role.clone()),
                        staff_name: asst_voice.surname.clone(),
                    },
                ));
            } else if !is_shot && !dm.succeeded && best_opt.nearest_opp_dist >= 3.8 {
                let weight = 2.4 + best_opt.receiver_xg * 6.0 + (best_opt.pos.0 - 0.65).max(0.0) * 1.4 + (capped_space / 8.0) * 0.6;
                let act_kind = match dm.action {
                    DecisionAction::Shot => "shot",
                    DecisionAction::Pass => "pass",
                    DecisionAction::Cross => "cross",
                    DecisionAction::Dribble => "dribble",
                    DecisionAction::Hold => "hold",
                    DecisionAction::Clear => "clear",
                };
                let miss_phrase = if best_opt.pos.0 >= 0.84 {
                    format!("missed {target_short} free in the box")
                } else {
                    format!("missed a final-third ball to {target_short}")
                };
                let detail_text = if analyst_voice.clarity < 52 {
                    format!("{actor_short} {} when {target_short} looked open {}.", failed_action_phrase(dm.action), zone_word(best_opt.pos))
                } else {
                    format!(
                        "{actor_short} {} while {target_short} was open {} ({:.1}m space, clear passing lane).",
                        failed_action_phrase(dm.action),
                        zone_word(best_opt.pos),
                        best_opt.nearest_opp_dist
                    )
                };
                issues.push((
                    weight,
                    TapeHighlight {
                        fixture_id: m.fixture_id,
                        minute: dm.minute,
                        second: dm.second,
                        category: "missed_pass".into(),
                        verdict_tag: FilmVerdict::ClearMiss.tag().into(),
                        actor_id: dm.actor_id,
                        actor_name: actor_name.clone(),
                        target_id: Some(best_opt.id),
                        target_name: Some(target_name.clone()),
                        title: format!("{} thinks {actor_short} {miss_phrase} in minute {}", analyst_voice.byline, dm.minute),
                        detail: detail_text,
                        starter_question: format!(
                            "{} pulled this minute {} clip — why didn't you play {target_short} in? He was free {}.",
                            analyst_voice.byline,
                            dm.minute,
                            zone_word(best_opt.pos)
                        ),
                        severity: if best_opt.receiver_xg >= 0.16 { 3 } else { 2 },
                        can_mediate: true,
                        actor_pos: Some([dm.actor_pos.0, dm.actor_pos.1]),
                        target_pos: Some([best_opt.pos.0, best_opt.pos.1]),
                        open_space_m: Some(best_opt.nearest_opp_dist),
                        action_kind: Some(act_kind.into()),
                        frame: (dm.frame > 0).then_some(dm.frame),
                        staff_role: Some(analyst_voice.role.clone()),
                        staff_name: analyst_voice.surname.clone(),
                    },
                ));
            }
        } else if max_misleading > 0 {
            // Weak staff can misread a tightly marked or blocked teammate as "wide open".
            // Ground-truth coordinates & replay frame remain exact so managers who watch
            // the clip can spot the bad advice before confronting the player.
            if let Some(marked_opt) = dm
                .open_teammates
                .iter()
                .find(|o| !is_dangerous_final_third_option(dm.actor_pos, o) && (!o.lane_clear || o.nearest_opp_dist < 2.9 || o.pass_prob < 0.50))
            {
                let h_seed = m.fixture_id.wrapping_mul(2654435761)
                    ^ (u32::from(dm.minute) << 9)
                    ^ (dm.actor_id as u32).wrapping_mul(31);
                let trigger_pct = (78u32.saturating_sub(u32::from(team_reliability))).min(65);
                if (h_seed % 100) < trigger_pct {
                    let voice = if dm.action == DecisionAction::Shot { &asst_voice } else { &analyst_voice };
                    let target_name = player_name(world, career, marked_opt.id);
                    let target_short = surname(&target_name);
                    let is_shot = dm.action == DecisionAction::Shot;
                    let act_kind = match dm.action {
                        DecisionAction::Shot => "shot",
                        DecisionAction::Pass => "pass",
                        DecisionAction::Cross => "cross",
                        DecisionAction::Dribble => "dribble",
                        DecisionAction::Hold => "hold",
                        DecisionAction::Clear => "clear",
                    };
                    let verdict = if !marked_opt.lane_clear || marked_opt.nearest_opp_dist < 2.1 {
                        FilmVerdict::ManagerWrongFactual
                    } else {
                        FilmVerdict::Debatable5050
                    };
                    let title = if is_shot {
                        format!(
                            "{} suggests {actor_short} should have passed to {target_short} instead of shooting in minute {}",
                            voice.byline, dm.minute
                        )
                    } else {
                        format!(
                            "{} thinks {actor_short} missed an easy ball to {target_short} in minute {}",
                            voice.byline, dm.minute
                        )
                    };
                    let detail_text = format!(
                        "{} felt {target_short} was on {} — worth checking the clip before raising it.",
                        voice.byline,
                        zone_word(marked_opt.pos)
                    );
                    let starter_question = if is_shot {
                        format!(
                            "{} flagged this minute {} clip — why didn't you square it to {target_short} instead of shooting?",
                            voice.byline, dm.minute
                        )
                    } else {
                        format!(
                            "{} pulled this minute {} clip — why didn't you play {target_short} in when he showed {}?",
                            voice.byline,
                            dm.minute,
                            zone_word(marked_opt.pos)
                        )
                    };
                    misleading_issues.push((
                        2.5 + (h_seed % 100) as f32 * 0.005,
                        TapeHighlight {
                            fixture_id: m.fixture_id,
                            minute: dm.minute,
                            second: dm.second,
                            category: if is_shot { "wasteful_shot".into() } else { "missed_pass".into() },
                            verdict_tag: verdict.tag().into(),
                            actor_id: dm.actor_id,
                            actor_name: actor_name.clone(),
                            target_id: Some(marked_opt.id),
                            target_name: Some(target_name),
                            title,
                            detail: detail_text,
                            starter_question,
                            severity: 2,
                            can_mediate: true,
                            actor_pos: Some([dm.actor_pos.0, dm.actor_pos.1]),
                            target_pos: Some([marked_opt.pos.0, marked_opt.pos.1]),
                            open_space_m: Some(marked_opt.nearest_opp_dist),
                            action_kind: Some(act_kind.into()),
                            frame: (dm.frame > 0).then_some(dm.frame),
                            staff_role: Some(voice.role.clone()),
                            staff_name: voice.surname.clone(),
                        },
                    ));
                }
            }
        }
    }

    // 2. Mine Performance Analyst off-ball tracking lapses from the 0.5 Hz FrameRing.
    if let Some(ring) = detail.ring.as_ref() {
        issues.extend(find_off_ball_lapses(world, career, m, ring, our_home, &analyst_voice));
    }

    // 3. Mine key chances / assists for balanced match-review positives (including 2nd-half goals/assists).
    for ch in detail.chances.iter().filter(|c| c.us && (c.assist || c.xg >= 0.22)) {
        let creator_name = player_name(world, career, ch.creator);
        let shooter_name = player_name(world, career, ch.shooter);
        let creator_short = surname(&creator_name);
        let shooter_short = surname(&shooter_name);
        positives.push((
            1.7 + ch.xg * 2.0 + if ch.assist { 0.5 } else { 0.0 },
            TapeHighlight {
                fixture_id: m.fixture_id,
                minute: ch.minute,
                second: 0,
                category: "standout_play".into(),
                verdict_tag: FilmVerdict::PraiseGrounded.tag().into(),
                actor_id: ch.creator,
                actor_name: creator_name.clone(),
                target_id: (ch.shooter > 0 && ch.shooter != ch.creator).then_some(ch.shooter),
                target_name: (ch.shooter > 0 && ch.shooter != ch.creator).then_some(shooter_name.clone()),
                title: format!(
                    "{} highlights key pass from {creator_short} to {shooter_short} in minute {}",
                    coach_voice.byline, ch.minute
                ),
                detail: format!("Created a {:.2} xG chance{}.", ch.xg, if ch.assist { " (assist)" } else { "" }),
                starter_question: format!(
                    "{} picked out this minute {} pass to {shooter_short} — great vision, keep playing those balls.",
                    coach_voice.byline, ch.minute
                ),
                severity: 1,
                can_mediate: false,
                actor_pos: None,
                target_pos: None,
                open_space_m: None,
                action_kind: Some("key_pass".into()),
                frame: None,
                staff_role: Some(coach_voice.role.clone()),
                staff_name: coach_voice.surname.clone(),
            },
        ));
    }

    // Also include goals scored after the decision buffer or without a logged DecisionMoment.
    for sh in detail.shots.iter().filter(|s| s.us && s.goal) {
        let already = positives.iter().any(|(_, h)| h.actor_id == sh.player && h.minute.abs_diff(sh.minute) <= 1);
        if already {
            continue;
        }
        let actor_name = player_name(world, career, sh.player);
        let actor_short = surname(&actor_name);
        positives.push((
            2.3 + sh.xg * 2.0,
            TapeHighlight {
                fixture_id: m.fixture_id,
                minute: sh.minute,
                second: 0,
                category: "standout_play".into(),
                verdict_tag: FilmVerdict::PraiseGrounded.tag().into(),
                actor_id: sh.player,
                actor_name: actor_name.clone(),
                target_id: None,
                target_name: None,
                title: format!("{} highlights clinical finish by {actor_short} in minute {}", coach_voice.byline, sh.minute),
                detail: format!("Converted a {:.2} xG chance from {}.", sh.xg, zone_word((sh.x, sh.y))),
                starter_question: format!(
                    "{} pulled this minute {} clip — clinical finish, loved the composure.",
                    coach_voice.byline, sh.minute
                ),
                severity: 1,
                can_mediate: false,
                actor_pos: Some([(sh.x * 100.0).round() / 100.0, (sh.y * 100.0).round() / 100.0]),
                target_pos: None,
                open_space_m: None,
                action_kind: Some("shot".into()),
                frame: None,
                staff_role: Some(coach_voice.role.clone()),
                staff_name: coach_voice.surname.clone(),
            },
        ));
    }

    // Balanced match review curation scaled by staff reliability (2..=5 clips).
    // Weak staff surface fewer clips and may slip 1-2 genuinely misleading reads
    // into the mix, rewarding managers who check the 2D replay before confronting players.
    issues.sort_by(|a, b| b.0.total_cmp(&a.0));
    misleading_issues.sort_by(|a, b| b.0.total_cmp(&a.0));
    positives.sort_by(|a, b| b.0.total_cmp(&a.0));

    let max_positives = if max_total_clips >= 4 { 2 } else { 1 };
    let mut chosen_positives: Vec<TapeHighlight> = Vec::new();
    for (_, h) in positives {
        if chosen_positives.iter().any(|x| (x.actor_id == h.actor_id && x.minute.abs_diff(h.minute) <= 3) || x.minute.abs_diff(h.minute) <= 1) {
            continue;
        }
        chosen_positives.push(h);
        if chosen_positives.len() >= max_positives {
            break;
        }
    }

    let max_issues = max_total_clips.saturating_sub(chosen_positives.len().min(max_positives)).max(1);
    let mut chosen_issues: Vec<TapeHighlight> = Vec::new();
    let mut misleading_used = 0usize;
    for (_, h) in misleading_issues {
        if misleading_used >= max_misleading || chosen_issues.len() >= max_issues {
            break;
        }
        if chosen_issues.iter().any(|x| x.actor_id == h.actor_id && x.minute.abs_diff(h.minute) <= 3) {
            continue;
        }
        chosen_issues.push(h);
        misleading_used += 1;
    }

    let mut off_ball_count = 0usize;
    for (_, h) in issues {
        if chosen_issues.len() >= max_issues {
            break;
        }
        if h.category == "off_ball_lapse" && off_ball_count >= 2 {
            continue;
        }
        if chosen_issues.iter().any(|x| x.actor_id == h.actor_id && x.minute.abs_diff(h.minute) <= 3) {
            continue;
        }
        if h.category == "off_ball_lapse" {
            off_ball_count += 1;
        }
        chosen_issues.push(h);
    }

    let mut highlights: Vec<TapeHighlight> = chosen_issues;
    for h in chosen_positives {
        if highlights.len() >= max_total_clips {
            break;
        }
        if highlights.iter().any(|x| x.minute.abs_diff(h.minute) <= 1 && x.actor_id == h.actor_id) {
            continue;
        }
        highlights.push(h);
    }
    highlights.sort_by_key(|h| (h.minute, h.second));

    let has_film_data = !detail.decisions.is_empty() || detail.ring.is_some() || !highlights.is_empty();

    MatchFilmView {
        fixture_id: m.fixture_id,
        opponent,
        score,
        has_film_data,
        manager_credibility: cred,
        credibility_label: credibility_label(cred).into(),
        highlights,
        slot_players,
        active_imprints,
    }
}

/// Identifies which player should answer a match-film question in a multi-person room
/// (e.g. when a Coach's Tape clip is attached or a match minute is referenced without `@mention`).
pub fn clip_actor_for_text(
    world: &World,
    career: &Career,
    text: &str,
    film_ref: Option<&FilmMomentRef>,
) -> Option<Id> {
    if let Some(id) = film_ref.and_then(|r| r.actor_id).filter(|&id| id > 0) {
        return Some(id);
    }
    let m = find_match(career, film_ref.and_then(|r| r.fixture_id))?;
    let detail = m.detail.as_deref()?;
    let (minute, window) = parse_minute_window(text, m)?;
    let lo = minute.saturating_sub(window);
    let hi = minute.saturating_add(window);
    let lower = text.to_lowercase();

    let mut candidates: Vec<&DecisionMoment> = detail
        .decisions
        .iter()
        .filter(|d| d.team == 0 && d.minute >= lo && d.minute <= hi)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by_key(|d| d.minute.abs_diff(minute));

    // If the manager asks "Why didn't you pass to <Target> at minute X?", prefer the decision
    // where <Target> was an open teammate option (not the actor themselves).
    for dm in &candidates {
        let matches_open_target = dm.open_teammates.iter().any(|opt| {
            let full = player_name(world, career, opt.id).to_lowercase();
            let sur = surname(&full);
            (full.len() >= 3 && lower.contains(&full)) || (sur.len() >= 3 && lower.contains(&sur))
        });
        if matches_open_target {
            return Some(dm.actor_id);
        }
    }
    Some(candidates[0].actor_id)
}

/// Returns the player IDs who actually played in the referenced match whenever the manager's
/// line discusses match film or a specific minute, so unused subs aren't picked to answer.
pub fn match_participants(
    career: &Career,
    text: &str,
    film_ref: Option<&FilmMomentRef>,
) -> Option<Vec<Id>> {
    let m = find_match(career, film_ref.and_then(|r| r.fixture_id))?;
    let is_film_turn = film_ref.is_some()
        || parse_minute_window(text, m).is_some()
        || mentions_match_decision(text);
    if !is_film_turn {
        return None;
    }
    let played: Vec<Id> = m.players.iter().filter(|p| p.minutes > 0).map(|p| p.id).collect();
    if played.is_empty() { None } else { Some(played) }
}

/// Post-match lifecycle hook:
/// 1. Checks whether players with active `coaching_imprints` followed through on the pitch.
/// 2. Decays `matches_left` on active coaching imprints.
/// 3. Triggers occasional **Player-Initiated Tape Reviews** when an unmarked player was
///    repeatedly ignored on clear attacking-half runs.
pub fn after_match(world: &World, career: &mut Career, f: &Fixture, outcome: &MatchOutcome) {
    let user = career.club_id;
    let side = if f.home == user {
        0usize
    } else if f.away == user {
        1usize
    } else {
        return;
    };
    let opp_id = if side == 0 { f.away } else { f.home };
    let opp_name = club_name(world, career, opp_id);
    let today = career.date;

    // 1. Check follow-through & decay active coaching imprints.
    if let Some(an) = outcome.analysis.as_deref() {
        let mut praise_hits: Vec<(Id, Id, u16)> = Vec::new();
        let played_ids: Vec<Id> = outcome.players.iter().filter(|l| usize::from(l.team) == side && l.minutes >= 25).map(|l| l.id).collect();

        for (&pid, imps) in career.talk.coaching_imprints.iter_mut() {
            if !played_ids.contains(&pid) {
                continue;
            }
            for imp in imps.iter_mut() {
                if let Some(tid) = imp.target {
                    let completed_to_target = an.teams[side]
                        .network
                        .iter()
                        .find(|&&(a, b, _)| a == pid && b == tid)
                        .map(|&(_, _, c)| c)
                        .unwrap_or(0);
                    if completed_to_target >= 4 {
                        praise_hits.push((pid, tid, completed_to_target));
                    }
                }
                imp.matches_left = imp.matches_left.saturating_sub(1);
            }
            imps.retain(|imp| imp.matches_left > 0);
        }
        career.talk.coaching_imprints.retain(|_, v| !v.is_empty());

        for (pid, tid, completed_to_target) in praise_hits {
            let pname = player_name(world, career, pid);
            let tname = surname(&player_name(world, career, tid));
            let text = format!("followed up on film-room coaching by finding {tname} {completed_to_target} times against {opp_name}");
            memory::remember(career, Who::Player(pid), MemKind::Starred, &[Who::User], &text, 2, 4);
            career.talk.add(
                today,
                Draft::new(Topic::Result, Scope::Group(Group::Club(user)), 2, format!("{pname} {text}."))
                    .about(Who::Player(pid))
                    .club(user),
            );
        }

        // 2. Player-Initiated Tape Review: if we failed to win (or barely scraped by) and
        //    one of our players made 2+ completely open runs that were ignored, they may ask
        //    to look at the tape with the manager!
        let (gf, ga) = match f.result.as_ref() {
            Some(r) if side == 0 => (r.home_goals, r.away_goals),
            Some(r) => (r.away_goals, r.home_goals),
            None => (0, 0),
        };
        if gf <= ga + 1 {
            // Count ignored high-value open runs per teammate: target_id -> Vec<(minute, carrier_id)>
            let mut ignored: std::collections::BTreeMap<Id, Vec<(u16, Id)>> = std::collections::BTreeMap::new();
            for dm in an.decisions.iter().filter(|d| usize::from(d.team) == side && !d.outcome_goal) {
                for opt in &dm.open_teammates {
                    if opt.lane_clear && opt.nearest_opp_dist >= 4.4 && opt.receiver_xg >= 0.13 {
                        ignored.entry(opt.id).or_default().push((dm.minute, dm.actor_id));
                    }
                }
            }
            // Pick the most vocal / ambitious player who was ignored 2+ times.
            let candidate = ignored
                .into_iter()
                .filter(|(_, hits)| hits.len() >= 2)
                .filter_map(|(tid, hits)| {
                    let p = world.player(tid)?;
                    if p.club_id != Some(user) {
                        return None;
                    }
                    let vocal = i32::from(p.hidden.personality.ambition) + i32::from(p.hidden.personality.self_confidence) - i32::from(p.hidden.personality.patience);
                    Some((vocal + (hits.len() as i32) * 15, tid, hits))
                })
                .max_by_key(|x| x.0);

            if let Some((score, tid, hits)) = candidate {
                if score >= 80 {
                    let (min0, carrier_id) = hits[0];
                    let carrier_short = surname(&player_name(world, career, carrier_id));
                    let reason = format!(
                        "Wants to review the {opp_name} tape — feels he was wide open at {min0}' (and {} other time{}) when {carrier_short} didn't square it.",
                        hits.len() - 1,
                        if hits.len() - 1 == 1 { "" } else { "s" }
                    );
                    let key = format!("film_review:{}:{tid}", f.id);
                    let ask = Ask::new(Who::Player(tid), Subject::Performance, &reason, key)
                        .days(3)
                        .method(Method::FaceToFace);
                    initiative::ask(world, career, ask);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_match() -> BookMatch {
        BookMatch {
            fixture_id: 42,
            club_id: 1,
            season: 2026,
            date: crate::date::Date::new(2026, 9, 12),
            competition_id: 1,
            cat: crate::career::statlab::Cat::League,
            round: "MD4".into(),
            opponent_id: 2,
            venue: Venue::Home,
            gf: 1,
            ga: 1,
            extra_time: false,
            penalties: None,
            formation: "4-3-3".into(),
            oop_formation: None,
            opp_formation: "4-4-2".into(),
            style: None,
            our_rep: 70,
            opp_rep: 70,
            xg_for: 1.4,
            xg_against: 1.1,
            shots_for: 12,
            shots_against: 9,
            possession: 54.0,
            goals: vec![
                crate::career::statlab::BookGoal { minute: 22, stoppage: 0, ours: true, scorer: 10, assist: None, penalty: false, own_goal: false },
                crate::career::statlab::BookGoal { minute: 67, stoppage: 0, ours: false, scorer: 99, assist: None, penalty: false, own_goal: false },
            ],
            players: vec![],
            reds: vec![],
            lineups: true,
            detail: None,
        }
    }

    #[test]
    fn parses_explicit_and_semantic_minutes() {
        let m = dummy_match();
        assert_eq!(parse_minute_window("why didn't you pass to sanchez at minute 16?", &m), Some((16, 2)));
        assert_eq!(parse_minute_window("Look at 16' — he was unmarked", &m), Some((16, 2)));
        assert_eq!(parse_minute_window("In the 74th minute you shot from 25 yards", &m), Some((74, 2)));
        assert_eq!(parse_minute_window("Right after their equalizer you switched off", &m), Some((69, 5)));
        assert_eq!(parse_minute_window("Just before halftime you had an easy square ball", &m), Some((42, 5)));
    }

    #[test]
    fn ring_check_detects_space_and_off_ball_jogging() {
        let mut ring = FrameRing {
            pitch_length: 105.0,
            pitch_width: 68.0,
            slot_ids: (1..=22).collect(),
            subs: vec![],
            samples: vec![],
        };
        // Three samples 2s apart give the two speeds required before judging effort.
        // Opponent slot 12 has the ball in our half. Our player in slot 7 barely moves.
        let make_pos = |p8_x: u8, p9_x: u8| {
            let mut pos = vec![100u8; 44];
            pos[7 * 2] = p8_x;
            pos[7 * 2 + 1] = 100;
            pos[8 * 2] = p9_x;
            pos[8 * 2 + 1] = 160;
            // Put all away defenders far from slot 8 (y = 40)
            for s in 11..22 {
                pos[s * 2] = 60;
                pos[s * 2 + 1] = 40;
            }
            pos
        };
        ring.samples.push(crate::matchsim::analysis::RingSample { minute: 16, second: 0, ball: [60, 100], holder: 12, pos: make_pos(90, 150) });
        ring.samples.push(crate::matchsim::analysis::RingSample { minute: 16, second: 2, ball: [58, 100], holder: 12, pos: make_pos(92, 150) });
        let first = inspect_ring(&ring, true, 8, Some(9), 16, 2).expect("ring check");
        assert!(!first.actor_jogged_defending, "one interval is insufficient evidence");
        ring.samples.push(crate::matchsim::analysis::RingSample { minute: 16, second: 4, ball: [56, 100], holder: 12, pos: make_pos(94, 150) });
        let rc = inspect_ring(&ring, true, 8, Some(9), 16, 2).expect("ring check");
        assert!(rc.actor_jogged_defending, "slow recovery speed should flag off-ball jogging");
        // On regaining possession the passing lane to player 9 is open.
        ring.samples.push(crate::matchsim::analysis::RingSample { minute: 16, second: 6, ball: [96, 100], holder: 7, pos: make_pos(96, 150) });
        let attack = inspect_ring(&ring, true, 8, Some(9), 16, 2).expect("ring check");
        assert!(attack.actor_held_ball && attack.lane_clear && attack.target_nearest_opp.unwrap() > 5.0);
    }
}
