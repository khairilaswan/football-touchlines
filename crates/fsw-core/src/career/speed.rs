//! How much of the world is simulated in detail, Football Manager–style Match
//! Detail Levels, and fast-forward.
//!
//! **Two independent axes of detail:**
//! 1. **Active leagues & world build-up (`active_leagues`, `Detail`).**
//!    Controls career-world depth: squads, transfers, Performance Dynamics,
//!    opposition plans, and pre-match preparation. Leagues you follow get the
//!    full build-up (`Level::Standard`); leagues outside that set skip it
//!    (`Level::Light`) unless `Detail::Full` is chosen.
//! 2. **Match Detail Level (`match_detail`, `comp_detail`, `intl_detail`).**
//!    Controls which AI-vs-AI fixtures run on the full 2D match engine
//!    (`record = false`) instead of the fast statistical quick sim. Your own
//!    club and national-team matches always use the full 2D engine.
//!    Competitions inherit from a high-level preset (`Fast`,
//!    `DivisionAndKeyTies`, `NationAndMajors`, or `Custom`) and can each be
//!    overridden individually (e.g. Quick sim, Finals, Late knockouts, All
//!    knockouts, or Every match).
//!
//! **Fast-forward.** While a holiday (or another long skip) runs, the game
//! turns off what nobody is there to see: Kickfeed posts and reactions, the
//! pictures that go with them, and people asking you for a word (they wait
//! until you are back). Optionally, `holiday_quick` drops AI full-engine
//! matches to quick sim while fast-forwarding.
//!
//! **Only wake what changed.** Daily jobs skip players and clubs with nothing
//! going on (fully fit players with no injury, clubs with no deals).
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::intl::IntlFixture;
use super::{profile, Career, Fixture, FixtureKind};
use crate::model::{Competition, CompetitionKind, Id, World};

/// How much build-up fixtures far from you get.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    /// Leagues you do not follow get the light build-up (the default).
    #[default]
    Balanced,
    /// Every fixture in the world gets the full build-up.
    Full,
}

/// Which fixtures of a competition run on the full 2D match engine instead of
/// quick sim (your own matches always run on the full 2D engine regardless).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EngineScope {
    /// Quick sim only for AI-vs-AI matches.
    #[default]
    None,
    /// Finals only (cup finals, play-off finals, continental finals, super cups).
    Finals,
    /// Late knockout rounds: quarter-finals, semi-finals, play-offs and finals.
    LateKnockouts,
    /// Every main knockout round (skips league, group and early qualifying stages).
    Knockouts,
    /// Every competitive match in the competition runs on the full 2D engine.
    All,
}

impl EngineScope {
    pub fn key(self) -> &'static str {
        match self {
            EngineScope::None => "none",
            EngineScope::Finals => "finals",
            EngineScope::LateKnockouts => "late_knockouts",
            EngineScope::Knockouts => "knockouts",
            EngineScope::All => "all",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "none" => Some(EngineScope::None),
            "finals" => Some(EngineScope::Finals),
            "late_knockouts" => Some(EngineScope::LateKnockouts),
            "knockouts" => Some(EngineScope::Knockouts),
            "all" => Some(EngineScope::All),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EngineScope::None => "Quick sim",
            EngineScope::Finals => "Finals only (Full 2D)",
            EngineScope::LateKnockouts => "QF / SF / Finals (Full 2D)",
            EngineScope::Knockouts => "All knockouts (Full 2D)",
            EngineScope::All => "Full 2D (every match)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            EngineScope::None => "Quick sim",
            EngineScope::Finals => "Finals only",
            EngineScope::LateKnockouts => "QF & up",
            EngineScope::Knockouts => "All knockouts",
            EngineScope::All => "Every match",
        }
    }
}

/// High-level Football Manager–style preset for AI match simulation detail.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MatchDetailPreset {
    /// Only your own matches use the full 2D engine (fastest; default for
    /// legacy saves and automated benchmarks).
    #[default]
    Fast,
    /// Recommended FM-style detail: your current league division runs in full
    /// 2D, plus late knockouts (QF, SF, play-offs and finals) of domestic cups
    /// in your nation, continental cups, and major international tournaments.
    DivisionAndKeyTies,
    /// Home pyramid + major knockouts: every active league in your club's
    /// nation runs in full 2D, plus domestic cup late knockouts and all main
    /// knockout rounds of continental and major international tournaments.
    NationAndMajors,
    /// Starts from Quick sim everywhere and applies only your per-competition
    /// overrides.
    Custom,
}

impl MatchDetailPreset {
    pub fn key(self) -> &'static str {
        match self {
            MatchDetailPreset::Fast => "fast",
            MatchDetailPreset::DivisionAndKeyTies => "division_and_key_ties",
            MatchDetailPreset::NationAndMajors => "nation_and_majors",
            MatchDetailPreset::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "fast" => Some(MatchDetailPreset::Fast),
            "division_and_key_ties" => Some(MatchDetailPreset::DivisionAndKeyTies),
            "nation_and_majors" => Some(MatchDetailPreset::NationAndMajors),
            "custom" => Some(MatchDetailPreset::Custom),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            MatchDetailPreset::Fast => "Fast (own matches only)",
            MatchDetailPreset::DivisionAndKeyTies => "Your division + key ties (Recommended)",
            MatchDetailPreset::NationAndMajors => "Home nation + major knockouts",
            MatchDetailPreset::Custom => "Custom per-competition",
        }
    }
}

/// The speed and Match Detail Level options saved with a career.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Speed {
    pub detail: Detail,
    /// Turn off Kickfeed, pictures and requests for a word on holidays.
    #[serde(default = "yes")]
    pub fast_forward: bool,
    /// True while a holiday or long skip is running (never saved).
    #[serde(skip)]
    pub skipping: bool,
    /// Preset for which non-user fixtures use the full 2D match engine.
    #[serde(default)]
    pub match_detail: MatchDetailPreset,
    /// Explicit per-competition Match Detail overrides (club leagues & cups).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub comp_detail: BTreeMap<Id, EngineScope>,
    /// Optional explicit override for major international tournaments (`None`
    /// inherits from `match_detail`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intl_detail: Option<EngineScope>,
    /// When true, AI full-engine matches fall back to quick sim while
    /// fast-forwarding through a holiday.
    #[serde(default)]
    pub holiday_quick: bool,
}

fn yes() -> bool {
    true
}

impl Default for Speed {
    fn default() -> Self {
        Speed {
            detail: Detail::Balanced,
            fast_forward: true,
            skipping: false,
            match_detail: MatchDetailPreset::Fast,
            comp_detail: BTreeMap::new(),
            intl_detail: None,
            holiday_quick: false,
        }
    }
}

/// How a fixture is simulated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// The full 2D engine (your own match, or an AI match covered by Match Detail Level).
    Engine,
    /// The instant model after the full build-up.
    Standard,
    /// The instant model straight from the team sheets.
    Light,
}

/// The player's current domestic league division, when managing/owning a club.
pub fn user_league(world: &World, career: &Career) -> Option<Id> {
    if !career.seat.at_club() || career.sacked {
        return None;
    }
    world.club(career.club_id).map(|c| c.competition_id)
}

/// The nation of the player's current club, when managing/owning a club.
pub fn user_nation<'a>(world: &'a World, career: &Career) -> Option<&'a str> {
    if !career.seat.at_club() || career.sacked {
        return None;
    }
    world.club(career.club_id).map(|c| c.nation.as_str()).filter(|s| !s.is_empty())
}

fn league_is_active(career: &Career, comp_id: Id) -> bool {
    career.active_leagues.is_empty() || career.active_leagues.contains(&comp_id)
}

/// Effective Match Detail scope inherited from `career.speed.match_detail`
/// (before checking per-competition overrides).
pub fn preset_comp_scope(world: &World, career: &Career, comp_id: Id) -> EngineScope {
    match career.speed.match_detail {
        MatchDetailPreset::Fast | MatchDetailPreset::Custom => EngineScope::None,
        MatchDetailPreset::DivisionAndKeyTies => {
            if Some(comp_id) == user_league(world, career) {
                return EngineScope::All;
            }
            let Some(comp) = world.competition(comp_id) else {
                return EngineScope::None;
            };
            if comp.is_continental() {
                return EngineScope::LateKnockouts;
            }
            if comp.kind == CompetitionKind::Cup && user_nation(world, career).is_some_and(|n| comp.nation == n) {
                return EngineScope::LateKnockouts;
            }
            EngineScope::None
        }
        MatchDetailPreset::NationAndMajors => {
            if Some(comp_id) == user_league(world, career) {
                return EngineScope::All;
            }
            let Some(comp) = world.competition(comp_id) else {
                return EngineScope::None;
            };
            if comp.is_continental() {
                return EngineScope::Knockouts;
            }
            if comp.kind == CompetitionKind::League && user_nation(world, career).is_some_and(|n| comp.nation == n) && league_is_active(career, comp_id) {
                return EngineScope::All;
            }
            if comp.kind == CompetitionKind::Cup && user_nation(world, career).is_some_and(|n| comp.nation == n) {
                return EngineScope::LateKnockouts;
            }
            EngineScope::None
        }
    }
}

/// Effective Match Detail scope for a club competition (override if set, else preset).
pub fn comp_scope(world: &World, career: &Career, comp_id: Id) -> EngineScope {
    career.speed.comp_detail.get(&comp_id).copied().unwrap_or_else(|| preset_comp_scope(world, career, comp_id))
}

/// Effective Match Detail scope inherited from the preset for major international tournaments.
pub fn preset_intl_scope(preset: MatchDetailPreset) -> EngineScope {
    match preset {
        MatchDetailPreset::Fast | MatchDetailPreset::Custom => EngineScope::None,
        MatchDetailPreset::DivisionAndKeyTies => EngineScope::LateKnockouts,
        MatchDetailPreset::NationAndMajors => EngineScope::Knockouts,
    }
}

/// Effective Match Detail scope for major international tournaments.
pub fn intl_scope(career: &Career) -> EngineScope {
    career.speed.intl_detail.unwrap_or_else(|| preset_intl_scope(career.speed.match_detail))
}

fn is_qualifying_round(round_lc: &str) -> bool {
    round_lc.contains("qualifying") || round_lc.starts_with("play-off round")
}

fn is_final_round(round_lc: &str) -> bool {
    round_lc.contains("final") && !round_lc.contains("semi") && !round_lc.contains("quarter")
}

fn is_semi_round(round_lc: &str) -> bool {
    round_lc.contains("semi")
}

fn is_quarter_round(round_lc: &str) -> bool {
    round_lc.contains("quarter")
}

/// Whether a club fixture falls within `scope` for full-engine simulation.
pub fn fixture_matches_scope(f: &Fixture, scope: EngineScope) -> bool {
    if f.kind == FixtureKind::Friendly {
        return false;
    }
    match scope {
        EngineScope::None => false,
        EngineScope::All => true,
        EngineScope::Finals => {
            let rn = f.round_name.to_ascii_lowercase();
            is_final_round(&rn)
        }
        EngineScope::LateKnockouts => {
            let rn = f.round_name.to_ascii_lowercase();
            f.kind == FixtureKind::Playoff || is_final_round(&rn) || is_semi_round(&rn) || is_quarter_round(&rn)
        }
        EngineScope::Knockouts => {
            let rn = f.round_name.to_ascii_lowercase();
            if is_qualifying_round(&rn) {
                return false;
            }
            f.kind == FixtureKind::Playoff
                || f.knockout
                || f.leg > 0
                || is_final_round(&rn)
                || is_semi_round(&rn)
                || is_quarter_round(&rn)
                || rn.contains("round of")
                || rn.contains("knockout")
        }
    }
}

/// Whether an AI-vs-AI international fixture should run on the full 2D engine.
pub fn intl_fixture_uses_engine(career: &Career, f: &IntlFixture) -> bool {
    if career.speed.skipping && career.speed.holiday_quick {
        return false;
    }
    if f.edition == "friendly" || f.weight < 15 {
        return false;
    }
    // Qualifying campaigns (e.g. `euro_crown_q-2028`, `globe_cup_q-2030`) stay on quick sim.
    if f.edition.contains("_q-") {
        return false;
    }
    let scope = intl_scope(career);
    match scope {
        EngineScope::None => false,
        EngineScope::All => true,
        EngineScope::Finals => {
            let st = f.stage.to_ascii_lowercase();
            let lb = f.label.to_ascii_lowercase();
            st == "final" || is_final_round(&lb)
        }
        EngineScope::LateKnockouts => {
            let st = f.stage.to_ascii_lowercase();
            let lb = f.label.to_ascii_lowercase();
            matches!(st.as_str(), "final" | "sf" | "qf" | "third")
                || is_final_round(&lb)
                || is_semi_round(&lb)
                || is_quarter_round(&lb)
        }
        EngineScope::Knockouts => {
            let st = f.stage.to_ascii_lowercase();
            let lb = f.label.to_ascii_lowercase();
            f.knockout
                || matches!(st.as_str(), "final" | "sf" | "qf" | "r16" | "r32" | "third" | "po-sf" | "po-final")
                || is_final_round(&lb)
                || is_semi_round(&lb)
                || is_quarter_round(&lb)
                || lb.contains("round of")
        }
    }
}

pub fn level(world: &World, career: &Career, f: &Fixture) -> Level {
    if f.home == career.club_id || f.away == career.club_id {
        return Level::Engine;
    }
    if !(career.speed.skipping && career.speed.holiday_quick) && fixture_matches_scope(f, comp_scope(world, career, f.competition_id)) {
        return Level::Engine;
    }
    if career.speed.detail == Detail::Full || profile::is_active(world, career, f.home) || profile::is_active(world, career, f.away) {
        Level::Standard
    } else {
        Level::Light
    }
}

/// True while fast-forward is on: Kickfeed, pictures and chatter rest.
pub fn quiet(career: &Career) -> bool {
    career.speed.skipping && career.speed.fast_forward
}

/// Estimated full-engine workload for a single club competition per season.
pub fn estimated_comp_matches(comp: &Competition, scope: EngineScope) -> u32 {
    let clubs = comp.club_ids.len() as u32;
    match scope {
        EngineScope::None => 0,
        EngineScope::Finals => 1,
        EngineScope::LateKnockouts => {
            if comp.is_continental() {
                13 // 8 QF legs + 4 SF legs + 1 Final (roughly)
            } else if comp.kind == CompetitionKind::Cup {
                7 // 4 QF + 2 SF + 1 Final
            } else {
                5 // Play-off semi-finals + final
            }
        }
        EngineScope::Knockouts => {
            if comp.is_continental() {
                45 // KO play-offs + R16 + QF + SF + Final
            } else if comp.kind == CompetitionKind::Cup {
                clubs.saturating_sub(1).max(7)
            } else {
                5
            }
        }
        EngineScope::All => {
            if comp.is_continental() {
                189 // Full European league phase + knockouts
            } else if comp.kind == CompetitionKind::Cup {
                clubs.saturating_sub(1).max(1)
            } else {
                clubs.saturating_mul(clubs.saturating_sub(1))
            }
        }
    }
}

/// Estimated full-engine matches on a busy matchday for a single competition.
pub fn estimated_comp_matchday(comp: &Competition, scope: EngineScope) -> u32 {
    let clubs = comp.club_ids.len() as u32;
    match scope {
        EngineScope::None => 0,
        EngineScope::Finals => 1,
        EngineScope::LateKnockouts => 4,
        EngineScope::Knockouts => {
            if comp.is_continental() {
                8
            } else if comp.kind == CompetitionKind::Cup {
                (clubs / 4).clamp(4, 16)
            } else {
                2
            }
        }
        EngineScope::All => {
            if comp.is_continental() {
                18
            } else {
                (clubs / 2).max(1)
            }
        }
    }
}

/// Summary of the current Match Detail Level load for the UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LoadEstimate {
    /// Number of club competitions with any full-engine scope active.
    pub full_comps: usize,
    /// Estimated AI full-engine matches across a season (club competitions).
    pub season_matches: u32,
    /// Estimated AI full-engine matches on a busy league weekend.
    pub weekend_matches: u32,
    /// Estimated wall-clock seconds on a busy league weekend on this PC's threads.
    pub weekend_secs: f32,
    /// 0..=100 load meter value.
    pub meter: f32,
    /// "Low", "Moderate", "Heavy" or "Extreme".
    pub label: &'static str,
    /// Page tone: "good", "ok" or "bad".
    pub tone: &'static str,
}

/// Estimates CPU load from the current Match Detail settings on this machine.
pub fn estimate_load(world: &World, career: &Career) -> LoadEstimate {
    let mut full_comps = 0usize;
    let mut season_matches = 0u32;
    let mut weekend_matches = 0u32;
    let user_comp = user_league(world, career);
    for comp in &world.competitions {
        if comp.kind == CompetitionKind::International {
            continue;
        }
        let scope = comp_scope(world, career, comp.id);
        if scope == EngineScope::None {
            continue;
        }
        full_comps += 1;
        let mut s = estimated_comp_matches(comp, scope);
        // Subtract the user's own matches in their league (already run on the full engine).
        if Some(comp.id) == user_comp && scope == EngineScope::All {
            let own = (comp.club_ids.len() as u32).saturating_sub(1).saturating_mul(2);
            s = s.saturating_sub(own);
        }
        season_matches = season_matches.saturating_add(s);
        // Busy league weekend load comes primarily from full-season leagues.
        if comp.kind == CompetitionKind::League && scope == EngineScope::All {
            let mut per_day = estimated_comp_matchday(comp, scope);
            if Some(comp.id) == user_comp {
                per_day = per_day.saturating_sub(1);
            }
            weekend_matches = weekend_matches.saturating_add(per_day);
        }
    }
    let threads = crate::par::threads().max(1) as f32;
    // Roughly ~1.1 core-seconds per headless full-engine match (`record = false`) in release.
    const CORE_SECS_PER_MATCH: f32 = 1.1;
    let weekend_secs = if weekend_matches == 0 { 0.0 } else { (weekend_matches as f32 * CORE_SECS_PER_MATCH) / threads };
    let (label, tone, meter) = if weekend_secs <= 0.5 && season_matches <= 60 {
        ("Minimal", "good", 8.0)
    } else if weekend_secs <= 3.5 {
        ("Low", "good", (18.0 + weekend_secs * 9.0).min(45.0))
    } else if weekend_secs <= 10.0 {
        ("Moderate", "ok", (45.0 + (weekend_secs - 3.5) * 4.5).min(75.0))
    } else if weekend_secs <= 25.0 {
        ("Heavy", "bad", (75.0 + (weekend_secs - 10.0) * 1.3).min(95.0))
    } else {
        ("Extreme", "bad", 100.0)
    };
    LoadEstimate { full_comps, season_matches, weekend_matches, weekend_secs, meter, label, tone }
}

/// What the options screen shows and sets.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpeedView {
    pub detail: Detail,
    pub fast_forward: bool,
    /// Cores the simulation uses.
    pub threads: usize,
    /// Leagues followed in full (0 when every league is).
    pub followed: usize,
    /// Current Match Detail preset.
    #[serde(default)]
    pub match_detail: MatchDetailPreset,
    /// Number of custom competition overrides.
    #[serde(default)]
    pub custom_overrides: usize,
    /// Drop AI full-engine matches to quick sim during holidays.
    #[serde(default)]
    pub holiday_quick: bool,
}

pub fn view(career: &Career) -> SpeedView {
    SpeedView {
        detail: career.speed.detail,
        fast_forward: career.speed.fast_forward,
        threads: crate::par::threads(),
        followed: career.active_leagues.len(),
        match_detail: career.speed.match_detail,
        custom_overrides: career.speed.comp_detail.len() + usize::from(career.speed.intl_detail.is_some()),
        holiday_quick: career.speed.holiday_quick,
    }
}

pub fn set(career: &mut Career, detail: Detail, fast_forward: bool) -> SpeedView {
    career.speed.detail = detail;
    career.speed.fast_forward = fast_forward;
    view(career)
}

pub fn set_general(career: &mut Career, detail: Detail, fast_forward: bool, holiday_quick: bool) -> SpeedView {
    career.speed.detail = detail;
    career.speed.fast_forward = fast_forward;
    career.speed.holiday_quick = holiday_quick;
    view(career)
}

/// Applies a Match Detail preset and clears per-competition overrides.
pub fn set_preset(career: &mut Career, preset: MatchDetailPreset) -> SpeedView {
    career.speed.match_detail = preset;
    career.speed.comp_detail.clear();
    career.speed.intl_detail = None;
    view(career)
}

/// Sets or clears (`None`) an explicit Match Detail override for one club competition.
pub fn set_comp_override(career: &mut Career, comp_id: Id, scope: Option<EngineScope>) -> SpeedView {
    match scope {
        Some(s) => {
            career.speed.comp_detail.insert(comp_id, s);
        }
        None => {
            career.speed.comp_detail.remove(&comp_id);
        }
    }
    view(career)
}

/// Sets or clears (`None`) an explicit Match Detail override for international tournaments.
pub fn set_intl_override(career: &mut Career, scope: Option<EngineScope>) -> SpeedView {
    career.speed.intl_detail = scope;
    view(career)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{self, Seat};
    use crate::date::Date;
    use crate::pack::Pack;
    use crate::worldgen::generate;

    fn sample_fixture(comp_id: Id, kind: FixtureKind, home: Id, away: Id, round_name: &str, knockout: bool, leg: u8) -> Fixture {
        Fixture {
            id: 1,
            competition_id: comp_id,
            kind,
            round: 1,
            round_name: round_name.into(),
            date: Date::new(2026, 10, 1),
            home,
            away,
            neutral: false,
            knockout,
            result: None,
            leg,
            venue: None,
            kickoff: 15 * 60,
            televised: false,
        }
    }

    #[test]
    fn legacy_speed_json_deserializes_to_fast_preset() {
        let legacy = r#"{"detail":"balanced","fast_forward":true}"#;
        let s: Speed = serde_json::from_str(legacy).unwrap();
        assert_eq!(s.detail, Detail::Balanced);
        assert!(s.fast_forward);
        assert_eq!(s.match_detail, MatchDetailPreset::Fast);
        assert!(s.comp_detail.is_empty());
        assert_eq!(s.intl_detail, None);
        assert!(!s.holiday_quick);
    }

    #[test]
    fn scope_matching_handles_rounds_and_qualifiers() {
        let f_league = sample_fixture(1, FixtureKind::League, 10, 11, "Matchday 12", false, 0);
        let f_friendly = sample_fixture(1, FixtureKind::Friendly, 10, 11, "Pre-season friendly", false, 0);
        let f_r2 = sample_fixture(2, FixtureKind::Cup, 10, 11, "Round 2", true, 0);
        let f_qual = sample_fixture(3, FixtureKind::Cup, 10, 11, "Second qualifying round", false, 1);
        let f_qual_po = sample_fixture(3, FixtureKind::Cup, 10, 11, "Play-off round", false, 1);
        let f_ko_po = sample_fixture(3, FixtureKind::Cup, 10, 11, "Knockout phase play-offs", false, 1);
        let f_r16 = sample_fixture(3, FixtureKind::Cup, 10, 11, "Round of 16", false, 1);
        let f_qf_leg1 = sample_fixture(3, FixtureKind::Cup, 10, 11, "Quarter-finals", false, 1);
        let f_sf = sample_fixture(2, FixtureKind::Cup, 10, 11, "Semi-final", true, 0);
        let f_final = sample_fixture(2, FixtureKind::Cup, 10, 11, "Final", true, 0);
        let f_po_final = sample_fixture(1, FixtureKind::Playoff, 10, 11, "Play-off final", true, 0);

        // Friendlies never trigger AI full-engine scopes.
        assert!(!fixture_matches_scope(&f_friendly, EngineScope::All));

        // Finals only excludes semi-finals and quarter-finals.
        assert!(fixture_matches_scope(&f_final, EngineScope::Finals));
        assert!(fixture_matches_scope(&f_po_final, EngineScope::Finals));
        assert!(!fixture_matches_scope(&f_sf, EngineScope::Finals));
        assert!(!fixture_matches_scope(&f_qf_leg1, EngineScope::Finals));

        // Late knockouts includes QF (even leg 1), SF, Finals and play-offs, not R16 or early rounds.
        assert!(fixture_matches_scope(&f_qf_leg1, EngineScope::LateKnockouts));
        assert!(fixture_matches_scope(&f_sf, EngineScope::LateKnockouts));
        assert!(fixture_matches_scope(&f_final, EngineScope::LateKnockouts));
        assert!(fixture_matches_scope(&f_po_final, EngineScope::LateKnockouts));
        assert!(!fixture_matches_scope(&f_r16, EngineScope::LateKnockouts));
        assert!(!fixture_matches_scope(&f_r2, EngineScope::LateKnockouts));
        assert!(!fixture_matches_scope(&f_league, EngineScope::LateKnockouts));

        // All knockouts includes R2, R16, Knockout phase play-offs, QF, SF, Final, but skips European qualifying.
        assert!(fixture_matches_scope(&f_r2, EngineScope::Knockouts));
        assert!(fixture_matches_scope(&f_ko_po, EngineScope::Knockouts));
        assert!(fixture_matches_scope(&f_r16, EngineScope::Knockouts));
        assert!(!fixture_matches_scope(&f_qual, EngineScope::Knockouts));
        assert!(!fixture_matches_scope(&f_qual_po, EngineScope::Knockouts));
        assert!(!fixture_matches_scope(&f_league, EngineScope::Knockouts));

        // All covers league and cup fixtures.
        assert!(fixture_matches_scope(&f_league, EngineScope::All));
        assert!(fixture_matches_scope(&f_qual, EngineScope::All));
    }

    #[test]
    fn division_and_key_ties_preset_and_overrides_work() {
        let pack = Pack::england();
        let mut world = generate(&pack, 2026);
        let tier1_clubs: Vec<Id> = world.clubs.iter().filter(|c| c.tier == 1).map(|c| c.id).collect();
        let tier2_clubs: Vec<Id> = world.clubs.iter().filter(|c| c.tier == 2).map(|c| c.id).collect();
        let user_club = tier1_clubs[0];
        let mut career = career::new_career(&mut world, user_club, Seat::club(true, false)).unwrap();
        let t1_comp = world.club(user_club).unwrap().competition_id;
        let t2_comp = world.club(tier2_clubs[0]).unwrap().competition_id;
        let cup_comp = world.competitions.iter().find(|c| c.kind == CompetitionKind::Cup && !c.is_continental()).unwrap().id;

        let ai_t1 = sample_fixture(t1_comp, FixtureKind::League, tier1_clubs[1], tier1_clubs[2], "Matchday 1", false, 0);
        let ai_t2 = sample_fixture(t2_comp, FixtureKind::League, tier2_clubs[0], tier2_clubs[1], "Matchday 1", false, 0);
        let cup_r2 = sample_fixture(cup_comp, FixtureKind::Cup, tier1_clubs[1], tier2_clubs[0], "Round 2", true, 0);
        let cup_qf = sample_fixture(cup_comp, FixtureKind::Cup, tier1_clubs[1], tier1_clubs[2], "Quarter-final", true, 0);

        // Default Fast: AI matches stay Standard.
        assert_eq!(level(&world, &career, &ai_t1), Level::Standard);
        assert_eq!(level(&world, &career, &cup_qf), Level::Standard);

        // DivisionAndKeyTies: own division + domestic cup QF use Engine; tier 2 & cup R2 stay Standard.
        set_preset(&mut career, MatchDetailPreset::DivisionAndKeyTies);
        assert_eq!(level(&world, &career, &ai_t1), Level::Engine);
        assert_eq!(level(&world, &career, &ai_t2), Level::Standard);
        assert_eq!(level(&world, &career, &cup_r2), Level::Standard);
        assert_eq!(level(&world, &career, &cup_qf), Level::Engine);

        // Custom per-competition override turns tier 2 on and own division off.
        set_comp_override(&mut career, t2_comp, Some(EngineScope::All));
        set_comp_override(&mut career, t1_comp, Some(EngineScope::None));
        assert_eq!(level(&world, &career, &ai_t1), Level::Standard);
        assert_eq!(level(&world, &career, &ai_t2), Level::Engine);

        // Holiday quick fallback only applies when skipping && holiday_quick.
        career.speed.skipping = true;
        assert_eq!(level(&world, &career, &ai_t2), Level::Engine);
        career.speed.holiday_quick = true;
        assert_eq!(level(&world, &career, &ai_t2), Level::Standard);
    }
}

