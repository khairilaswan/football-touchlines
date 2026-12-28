//! Opta-style player analysis for the Player Profile modal:
//! - Interactive pitch maps (xG Map, Chances Created, Touch Map, Heat Map,
//!   Pass Map, Position Map) filterable by competition and match.
//! - Six-page Player Radars (9-wedge polar area percentile charts) with
//!   head-to-head Compare mode.
//! - Complete Match Log across all competitions (including starts, subs and
//!   unused bench appearances).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::matches::phase_word;
use super::players::{self, Season};
use super::{analyst, pos_group, r1, r2, Ctx};
use crate::career::calendar::{FixtureKind, ResultEvent};
use crate::career::statlab::detail::{DPass, MatchDetail};
use crate::career::statlab::{season_label, BookMatch, Cat, Part, Venue};
use crate::career::view::{self as cview, KitView};
use crate::career::Career;
use crate::date::Date;
use crate::matchsim::analysis::{ActionKind, GRID_X, GRID_Y};
use crate::model::{Attributes, Id, Player, Position, World};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn short_date(d: Date) -> String {
    format!("{} {}", MONTHS[usize::from(d.month.clamp(1, 12)) - 1], d.day)
}

fn in_opp_box(x: f32, y: f32) -> bool {
    x >= 1.0 - 16.5 / 105.0 && (y - 0.5).abs() <= 20.15 / 68.0
}

fn per90(v: f32, minutes: u32) -> f32 {
    if minutes == 0 {
        0.0
    } else {
        v / minutes as f32 * 90.0
    }
}

fn pct_rank(sorted: &[f32], v: f32) -> u8 {
    if sorted.is_empty() {
        return 50;
    }
    let below = sorted.iter().filter(|x| **x < v).count() as f32;
    let eq = sorted.iter().filter(|x| **x == v).count() as f32;
    (((below + eq * 0.5) / sorted.len() as f32) * 100.0).round().clamp(1.0, 99.0) as u8
}

// ------------------------------------------------------------ DTOs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitBadge {
    pub primary: String,
    pub secondary: String,
    pub crest: u32,
    pub code: String,
}

impl From<KitView> for KitBadge {
    fn from(k: KitView) -> Self {
        KitBadge { primary: k.primary, secondary: k.secondary, crest: k.crest, code: k.code }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompOpt {
    pub id: Id,
    pub name: String,
    pub kind: String,
    pub matches: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchOpt {
    pub fixture_id: u32,
    pub season: i32,
    pub competition_id: Id,
    pub date: String,
    pub date_short: String,
    pub label: String,
    pub opponent_code: String,
    pub result: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotEvent {
    pub x: f32,
    pub y: f32,
    pub xg: f32,
    pub goal: bool,
    pub on_target: bool,
    pub header: bool,
    pub phase: String,
    pub minute: u16,
    pub competition_id: Id,
    pub fixture_id: u32,
    pub opponent: String,
    pub date_short: String,
    pub result: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChanceEvent {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub xg: f32,
    pub assist: bool,
    pub shooter: String,
    pub minute: u16,
    pub competition_id: Id,
    pub fixture_id: u32,
    pub opponent: String,
    pub date_short: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassEvent {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub completed: bool,
    pub progressive: bool,
    pub key_pass: bool,
    pub assist: bool,
    pub minute: u16,
    pub competition_id: Id,
    pub fixture_id: u32,
    pub opponent: String,
    pub date_short: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TouchPoint {
    pub x: f32,
    pub y: f32,
    pub in_box: bool,
    pub competition_id: Id,
    pub fixture_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchHeat {
    pub competition_id: Id,
    pub fixture_id: u32,
    pub cols: usize,
    pub rows: usize,
    pub heat_in: Vec<u16>,
    pub heat_out: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchPos {
    pub competition_id: Id,
    pub fixture_id: u32,
    pub date_short: String,
    pub opponent: String,
    pub pos: String,
    pub minutes: u16,
    pub avg_in: (f32, f32),
    pub avg_out: (f32, f32),
    pub distance: f32,
    pub sprints: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchMapSummary {
    pub competition_id: Id,
    pub fixture_id: u32,
    pub minutes: u16,
    pub goals: u8,
    pub assists: u8,
    pub shots: u16,
    pub shots_on_target: u16,
    pub xg: f32,
    pub xa: f32,
    pub key_passes: u16,
    pub touches: u16,
    pub touches_in_box: u16,
    pub passes: u16,
    pub passes_completed: u16,
    pub progressive: u16,
    pub distance: f32,
    pub sprints: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadarMetric {
    pub key: String,
    pub label: String,
    pub full_label: String,
    /// 0, 1 or 2 — drives the 3-group Opta wedge colour palette.
    pub group: u8,
    pub group_name: String,
    pub percentile: u8,
    pub display_value: String,
    pub raw_detail: String,
    pub per90: f32,
    /// "match" when measured from match stats, "projected" when estimated from attributes.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadarPage {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub groups: [String; 3],
    pub metrics: Vec<RadarMetric>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareCandidate {
    pub id: Id,
    pub name: String,
    pub position: String,
    pub club: String,
    pub club_code: String,
    pub kit: Option<KitBadge>,
    pub apps: u32,
    pub minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchLogRow {
    pub fixture_id: u32,
    pub season: i32,
    pub date: String,
    pub date_short: String,
    pub competition_id: Id,
    pub competition: String,
    pub comp_kind: String,
    pub home_id: Id,
    pub home_name: String,
    pub home_code: String,
    pub home_kit: KitBadge,
    pub away_id: Id,
    pub away_name: String,
    pub away_code: String,
    pub away_kit: KitBadge,
    pub home_goals: u8,
    pub away_goals: u8,
    /// 0 = home, 1 = away.
    pub player_team: u8,
    /// "W", "D" or "L" from the player's team's perspective.
    pub outcome: String,
    /// e.g. "W 2-3", "D 2-2", "L 3-1".
    pub result_text: String,
    /// "Start", "Sub" or "Bench".
    pub app: String,
    pub minutes: u16,
    pub played: bool,
    pub detailed: bool,
    pub goals: Option<u8>,
    pub assists: Option<u8>,
    pub shots: Option<u16>,
    pub shots_on_target: Option<u16>,
    pub tackles_won: Option<u16>,
    pub tackles_att: Option<u16>,
    pub passes_completed: Option<u16>,
    pub passes_att: Option<u16>,
    pub fouls_committed: Option<u16>,
    pub yellow: u8,
    pub red: bool,
    pub rating: Option<f32>,
    pub xg: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerAnalysisView {
    pub player_id: Id,
    pub player_name: String,
    pub position: String,
    pub pos_group: String,
    pub club_id: Option<Id>,
    pub club_name: String,
    pub club_code: String,
    pub club_kit: Option<KitBadge>,
    pub division_name: String,
    pub season_label: String,
    pub analysed_matches: u32,
    /// "analysed", "hybrid" or "projected".
    pub data_source: String,
    pub competitions: Vec<CompOpt>,
    pub matches: Vec<MatchOpt>,
    pub shots: Vec<ShotEvent>,
    pub chances: Vec<ChanceEvent>,
    pub passes: Vec<PassEvent>,
    pub touches: Vec<TouchPoint>,
    pub heats: Vec<MatchHeat>,
    pub positions: Vec<MatchPos>,
    pub summary_by_match: Vec<MatchMapSummary>,
    pub radar_pages: Vec<RadarPage>,
    pub radar_footnote: String,
    pub radar_explainer: String,
    pub compare_candidates: Vec<CompareCandidate>,
    pub match_log: Vec<MatchLogRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareRadarView {
    pub player_id: Id,
    pub player_name: String,
    pub position: String,
    pub club_name: String,
    pub club_code: String,
    pub club_kit: Option<KitBadge>,
    pub analysed_matches: u32,
    pub data_source: String,
    pub radar_pages: Vec<RadarPage>,
}

// ------------------------------------------------------------ aggregated seen stats

#[derive(Debug, Clone, Default)]
struct SeenFull {
    matches: u32,
    minutes: u32,
    goals: u32,
    np_goals: u32,
    headers: u32,
    assists: u32,
    shots: u32,
    shots_on_target: u32,
    xg: f32,
    xa: f32,
    key_passes: u32,
    touches: u32,
    touches_in_box: u32,
    passes: u32,
    passes_completed: u32,
    progressive: u32,
    dribbles: u32,
    dribbles_attempted: u32,
    tackles: u32,
    tackles_attempted: u32,
    interceptions: u32,
    clearances: u32,
    aerials_won: u32,
    aerials_lost: u32,
    poss_won: u32,
    fouls: u32,
    distance: f32,
    sprints: u32,
    rating_sum: f32,
}

fn collect_seen_full(career: &Career, season: Option<i32>) -> BTreeMap<Id, SeenFull> {
    let mut out: BTreeMap<Id, SeenFull> = BTreeMap::new();
    for m in &career.statlab.matches {
        if m.club_id != career.club_id {
            continue;
        }
        if season.is_some_and(|y| y != m.season) || m.cat == Cat::Friendly {
            continue;
        }
        let Some(d) = m.detail.as_deref() else { continue };
        for dp in &d.players {
            let s = out.entry(dp.id).or_default();
            s.matches += 1;
            s.minutes += u32::from(dp.minutes);
            s.goals += u32::from(dp.goals);
            s.assists += u32::from(dp.assists);
            s.shots += u32::from(dp.shots);
            let sot = if dp.shots_on_target > 0 {
                u32::from(dp.shots_on_target)
            } else {
                d.shots.iter().filter(|sh| sh.player == dp.id && sh.on_target).count() as u32
            };
            s.shots_on_target += sot;
            s.xg += dp.xg;
            let kp = u32::from(dp.key_passes).max(u32::from(dp.assists));
            s.key_passes += kp;
            s.xa += if dp.xa > 0.0 {
                dp.xa
            } else {
                d.chances.iter().filter(|ch| ch.creator == dp.id).map(|ch| ch.xg).sum::<f32>()
            };
            s.touches += u32::from(dp.touches);
            let tib = if dp.touches_in_box > 0 {
                u32::from(dp.touches_in_box)
            } else {
                d.shots.iter().filter(|sh| sh.player == dp.id && in_opp_box(sh.x, sh.y)).count() as u32
            };
            s.touches_in_box += tib;
            s.passes += u32::from(dp.passes);
            s.passes_completed += u32::from(dp.passes_completed);
            s.progressive += u32::from(dp.progressive);
            s.dribbles += u32::from(dp.dribbles);
            s.dribbles_attempted += u32::from(dp.dribbles_attempted.max(dp.dribbles));
            s.tackles += u32::from(dp.tackles);
            s.tackles_attempted += u32::from(dp.tackles_attempted.max(dp.tackles));
            s.interceptions += u32::from(dp.interceptions);
            let clr = if dp.clearances > 0 {
                u32::from(dp.clearances)
            } else {
                d.actions.iter().filter(|a| a.player == dp.id && a.kind == ActionKind::Clearance).count() as u32
            };
            s.clearances += clr;
            let fouls = if dp.fouls > 0 {
                u32::from(dp.fouls)
            } else {
                d.actions.iter().filter(|a| a.player == dp.id && a.kind == ActionKind::Foul).count() as u32
            };
            s.fouls += fouls;
            s.aerials_won += u32::from(dp.aerials_won);
            s.aerials_lost += u32::from(dp.aerials_lost);
            s.poss_won += if dp.poss_won > 0 { u32::from(dp.poss_won) } else { u32::from(dp.tackles + dp.interceptions) };
            s.distance += dp.distance;
            s.sprints += u32::from(dp.sprints);
            s.rating_sum += dp.rating;

            let pens = d.shots.iter().filter(|sh| sh.player == dp.id && sh.goal && matches!(sh.phase, crate::matchsim::analysis::Phase::Penalty)).count() as u32;
            let heads = d.shots.iter().filter(|sh| sh.player == dp.id && sh.header).count() as u32;
            s.np_goals += u32::from(dp.goals).saturating_sub(pens);
            s.headers += heads;
        }
    }
    out
}

// ------------------------------------------------------------ calibrated baselines

fn a01(a: &Attributes, name: &str) -> f32 {
    f32::from(a.get(name).unwrap_or(50)) / 100.0
}

fn avg_attr(a: &Attributes, names: &[&str]) -> f32 {
    let sum: f32 = names.iter().map(|n| f32::from(a.get(n).unwrap_or(50))).sum();
    sum / names.len().max(1) as f32
}

#[derive(Debug, Clone, Copy)]
struct PosScale {
    shots: f32,
    xg: f32,
    touches: f32,
    tib: f32,
    aerials: f32,
    poss_won: f32,
    def_acts: f32,
    dribbles: f32,
    chances: f32,
    passes: f32,
    prog: f32,
    tackles: f32,
    interceptions: f32,
    clearances: f32,
    dist_km: f32,
    sprints: f32,
}

fn pos_scale(pos: Position) -> PosScale {
    match pos {
        Position::ST => PosScale {
            shots: 2.8,
            xg: 0.42,
            touches: 28.0,
            tib: 5.8,
            aerials: 2.6,
            poss_won: 2.2,
            def_acts: 1.4,
            dribbles: 2.1,
            chances: 1.1,
            passes: 16.0,
            prog: 1.6,
            tackles: 0.7,
            interceptions: 0.4,
            clearances: 0.3,
            dist_km: 9.8,
            sprints: 16.0,
        },
        Position::LW | Position::RW | Position::AM => PosScale {
            shots: 2.1,
            xg: 0.25,
            touches: 44.0,
            tib: 4.1,
            aerials: 1.2,
            poss_won: 3.6,
            def_acts: 2.6,
            dribbles: 3.8,
            chances: 2.2,
            passes: 30.0,
            prog: 3.8,
            tackles: 1.4,
            interceptions: 0.8,
            clearances: 0.4,
            dist_km: 10.6,
            sprints: 19.0,
        },
        Position::CM | Position::DM => PosScale {
            shots: 1.1,
            xg: 0.11,
            touches: 58.0,
            tib: 1.5,
            aerials: 1.8,
            poss_won: 6.2,
            def_acts: 5.0,
            dribbles: 2.0,
            chances: 1.5,
            passes: 48.0,
            prog: 5.2,
            tackles: 2.6,
            interceptions: 1.6,
            clearances: 1.0,
            dist_km: 11.2,
            sprints: 14.0,
        },
        Position::LB | Position::RB => PosScale {
            shots: 0.7,
            xg: 0.06,
            touches: 52.0,
            tib: 1.4,
            aerials: 1.8,
            poss_won: 5.8,
            def_acts: 5.6,
            dribbles: 2.2,
            chances: 1.3,
            passes: 40.0,
            prog: 4.2,
            tackles: 2.5,
            interceptions: 1.5,
            clearances: 2.0,
            dist_km: 10.8,
            sprints: 18.0,
        },
        Position::CB => PosScale {
            shots: 0.5,
            xg: 0.06,
            touches: 50.0,
            tib: 0.9,
            aerials: 3.6,
            poss_won: 6.0,
            def_acts: 7.2,
            dribbles: 0.7,
            chances: 0.4,
            passes: 44.0,
            prog: 3.4,
            tackles: 2.2,
            interceptions: 1.8,
            clearances: 4.0,
            dist_km: 9.6,
            sprints: 10.0,
        },
        Position::GK => PosScale {
            shots: 0.0,
            xg: 0.0,
            touches: 32.0,
            tib: 0.0,
            aerials: 0.5,
            poss_won: 2.0,
            def_acts: 1.2,
            dribbles: 0.1,
            chances: 0.1,
            passes: 26.0,
            prog: 2.5,
            tackles: 0.1,
            interceptions: 0.3,
            clearances: 1.0,
            dist_km: 4.5,
            sprints: 2.0,
        },
    }
}

/// Shrinks a noisy small-sample per-90 rate toward the attribute-projected prior
/// so a 1–2 match sample does not produce extreme 1st/99th percentile spikes
/// against smooth projected peers.
fn shrink_rate(obs: f32, mins: u32, prior: f32) -> f32 {
    const PRIOR_MINS: f32 = 360.0;
    let m = mins as f32;
    (m * obs + PRIOR_MINS * prior) / (m + PRIOR_MINS)
}

/// Shrinks a small-sample ratio/percentage toward its projected prior using
/// attempt count `n` and pseudo-count `prior_n`.
fn shrink_ratio(obs: f32, n: u32, prior: f32, prior_n: f32) -> f32 {
    let k = n as f32;
    (k * obs + prior_n * prior) / (k + prior_n)
}

/// Evaluates one radar metric for a player: `(rank_value, is_match_measured, display_string, raw_detail)`.
/// `rank_value` uses minute/attempt-weighted Bayesian shrinkage toward the projected prior
/// for small samples while `display_string` keeps the honest observed figure.
fn eval_metric(
    key: &str,
    pos: Position,
    a: &Attributes,
    s: &SeenFull,
    l: &Season,
) -> (f32, bool, String, String) {
    let sc = pos_scale(pos);
    let has_seen = s.minutes >= 45;
    let has_season = l.minutes >= 45;

    let fmt_p90 = |v: f32| format!("{v:.2} / 90");
    let fmt_pct = |v: f32| format!("{v:.0}%");

    match key {
        // ---- Season-wide real stats (available for every player in the league)
        "goals" => {
            let prior = sc.xg * (0.45 + 1.15 * (0.55 * a01(a, "finishing") + 0.25 * a01(a, "off_ball") + 0.2 * a01(a, "composure")));
            if has_season {
                let v = per90(l.goals as f32, l.minutes);
                (shrink_rate(v, l.minutes, prior), true, fmt_p90(v), format!("{} goals in {} mins", l.goals, l.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Attribute-projected rate".into())
            }
        }
        "assists" => {
            let prior = sc.chances * 0.16 * (0.45 + 1.1 * (0.45 * a01(a, "vision") + 0.35 * a01(a, "passing") + 0.2 * a01(a, "crossing")));
            if has_season {
                let v = per90(l.assists as f32, l.minutes);
                (shrink_rate(v, l.minutes, prior), true, fmt_p90(v), format!("{} assists in {} mins", l.assists, l.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Attribute-projected rate".into())
            }
        }
        "ga" => {
            let g = sc.xg * (0.5 + a01(a, "finishing"));
            let asst = sc.chances * 0.16 * (0.5 + a01(a, "vision"));
            let prior = g + asst;
            if has_season {
                let v = per90((l.goals + l.assists) as f32, l.minutes);
                (shrink_rate(v, l.minutes, prior), true, fmt_p90(v), format!("{} G + {} A in {} mins", l.goals, l.assists, l.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Attribute-projected rate".into())
            }
        }
        "rating" => {
            let prior = 6.2 + 1.4 * (avg_attr(a, &["decisions", "composure", "technique", "anticipation"]) / 100.0);
            if l.apps > 0 {
                let v = l.rating_sum / l.apps as f32;
                (shrink_ratio(v, l.apps, prior, 4.0), true, format!("{v:.2}"), format!("Over {} appearances", l.apps))
            } else {
                (prior, false, format!("~{prior:.2}"), "Projected from attributes".into())
            }
        }
        "minutes" => {
            let v = l.minutes as f32;
            (v, l.apps > 0, format!("{}'", l.minutes), format!("{} appearances this season", l.apps))
        }
        "potm" => {
            let prior = 0.15 * (0.4 * a01(a, "flair") + 0.3 * a01(a, "composure") + 0.3 * a01(a, "determination"));
            if has_season {
                let v = per90(l.best as f32, l.minutes);
                (shrink_rate(v, l.minutes, prior), true, fmt_p90(v), format!("{} Player of the Match awards", l.best))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from attributes".into())
            }
        }
        "clean_sheets" => {
            let prior = 0.2 + 0.35 * (0.5 * a01(a, "reflexes") + 0.5 * a01(a, "gk_positioning"));
            if has_season {
                let v = per90(l.clean_sheets as f32, l.minutes);
                (shrink_rate(v, l.minutes, prior), true, fmt_p90(v), format!("{} clean sheets in {} mins", l.clean_sheets, l.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from attributes".into())
            }
        }

        // ---- Analysed match-event per-90 stats (shrunk toward calibrated prior for small samples)
        "shots" => {
            let boost = if has_season { (per90(l.goals as f32, l.minutes) * 2.4).clamp(0.0, 2.0) * 0.35 } else { 0.0 };
            let prior = sc.shots * (0.45 + 1.05 * (0.4 * a01(a, "finishing") + 0.35 * a01(a, "off_ball") + 0.25 * a01(a, "long_shots"))) + boost;
            if has_seen {
                let v = per90(s.shots as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} shots in {} mins", s.shots, s.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "xg" => {
            let g_hint = if has_season { per90(l.goals as f32, l.minutes) * 0.45 } else { 0.0 };
            let prior = sc.xg * (0.45 + 1.0 * (0.45 * a01(a, "off_ball") + 0.35 * a01(a, "finishing") + 0.2 * a01(a, "anticipation"))) + g_hint * 0.4;
            if has_seen {
                let v = per90(s.xg, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{:.2} xG in {} mins", s.xg, s.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "sot" => {
            let prior = sc.shots * 0.38 * (0.45 + 1.1 * (0.5 * a01(a, "finishing") + 0.3 * a01(a, "composure") + 0.2 * a01(a, "technique")));
            if has_seen {
                let v = per90(s.shots_on_target as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} on target ({} shots)", s.shots_on_target, s.shots))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "xg_per_shot" => {
            let prior = 0.08 + 0.14 * (0.5 * a01(a, "off_ball") + 0.3 * a01(a, "anticipation") + 0.2 * a01(a, "decisions"));
            if has_seen && s.shots >= 3 {
                let v = s.xg / s.shots as f32;
                (shrink_ratio(v, s.shots, prior, 12.0), true, format!("{v:.2}"), format!("{:.2} xG across {} shots", s.xg, s.shots))
            } else {
                (prior, false, format!("~{prior:.2}"), "Projected from profile".into())
            }
        }
        "goals_per_shot" => {
            let prior = 0.07 + 0.18 * (0.55 * a01(a, "finishing") + 0.3 * a01(a, "composure") + 0.15 * a01(a, "technique"));
            if has_seen && s.shots >= 3 {
                let v = s.goals as f32 / s.shots as f32;
                (shrink_ratio(v, s.shots, prior, 12.0), true, format!("{v:.2}"), format!("{} goals from {} shots", s.goals, s.shots))
            } else {
                (prior, false, format!("~{prior:.2}"), "Projected from profile".into())
            }
        }
        "np_goals" => {
            let prior = sc.xg * 0.9 * (0.45 + 1.05 * (0.55 * a01(a, "finishing") + 0.45 * a01(a, "off_ball")));
            if has_seen {
                let v = per90(s.np_goals as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} non-pen goals in {} mins", s.np_goals, s.minutes))
            } else if has_season {
                let v = per90(l.goals as f32, l.minutes) * 0.88;
                (shrink_rate(v, l.minutes, prior), true, fmt_p90(v), format!("{} total goals in {} mins", l.goals, l.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "touches_in_box" => {
            let prior = sc.tib * (0.45 + 1.1 * (0.45 * a01(a, "off_ball") + 0.3 * a01(a, "anticipation") + 0.25 * a01(a, "dribbling")));
            if has_seen {
                let v = per90(s.touches_in_box as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} box touches in {} mins", s.touches_in_box, s.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "aerials_won" => {
            let prior = sc.aerials * (0.35 + 1.3 * (0.4 * a01(a, "jumping") + 0.35 * a01(a, "heading") + 0.25 * a01(a, "strength")));
            if has_seen && (s.aerials_won + s.aerials_lost > 0) {
                let v = per90(s.aerials_won as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} won of {} aerial duels", s.aerials_won, s.aerials_won + s.aerials_lost))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "aerial_pct" => {
            let prior = 32.0 + 46.0 * (0.4 * a01(a, "jumping") + 0.35 * a01(a, "heading") + 0.25 * a01(a, "bravery"));
            let att = s.aerials_won + s.aerials_lost;
            if has_seen && att >= 3 {
                let v = s.aerials_won as f32 / att as f32 * 100.0;
                (shrink_ratio(v, att, prior, 12.0), true, fmt_pct(v), format!("{} / {} aerial duels won", s.aerials_won, att))
            } else {
                (prior, false, format!("~{prior:.0}%"), "Projected from profile".into())
            }
        }
        "poss_won" => {
            let prior = sc.poss_won * (0.4 + 1.2 * (0.35 * a01(a, "work_rate") + 0.35 * a01(a, "anticipation") + 0.3 * a01(a, "tackling")));
            if has_seen {
                let v = per90(s.poss_won as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} recoveries in {} mins", s.poss_won, s.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "def_actions" => {
            let prior = sc.def_acts * (0.35 + 1.25 * (0.35 * a01(a, "tackling") + 0.35 * a01(a, "positioning") + 0.3 * a01(a, "marking")));
            if has_seen {
                let tot = s.tackles + s.interceptions + s.clearances;
                let v = per90(tot as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} tkl, {} int, {} clr", s.tackles, s.interceptions, s.clearances))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "touches" => {
            let prior = sc.touches * (0.55 + 0.9 * (0.35 * a01(a, "passing") + 0.35 * a01(a, "first_touch") + 0.3 * a01(a, "work_rate")));
            if has_seen {
                let v = per90(s.touches as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} touches in {} mins", s.touches, s.minutes))
            } else {
                (prior, false, format!("~{prior:.1} / 90"), "Projected from profile".into())
            }
        }
        "dribbles_att" => {
            let prior = sc.dribbles * (0.35 + 1.3 * (0.45 * a01(a, "dribbling") + 0.3 * a01(a, "flair") + 0.25 * a01(a, "agility")));
            if has_seen {
                let v = per90(s.dribbles_attempted as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} attempted ({} won)", s.dribbles_attempted, s.dribbles))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "dribbles_won" => {
            let prior = sc.dribbles * 0.58 * (0.35 + 1.3 * (0.5 * a01(a, "dribbling") + 0.25 * a01(a, "balance") + 0.25 * a01(a, "agility")));
            if has_seen {
                let v = per90(s.dribbles as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} completed in {} mins", s.dribbles, s.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "dribble_pct" => {
            let prior = 35.0 + 42.0 * (0.45 * a01(a, "dribbling") + 0.3 * a01(a, "balance") + 0.25 * a01(a, "technique"));
            if has_seen && s.dribbles_attempted >= 3 {
                let v = s.dribbles as f32 / s.dribbles_attempted as f32 * 100.0;
                (shrink_ratio(v, s.dribbles_attempted, prior, 12.0), true, fmt_pct(v), format!("{} / {} dribbles won", s.dribbles, s.dribbles_attempted))
            } else {
                (prior, false, format!("~{prior:.0}%"), "Projected from profile".into())
            }
        }
        "chances" => {
            let prior = sc.chances * (0.4 + 1.2 * (0.45 * a01(a, "vision") + 0.35 * a01(a, "passing") + 0.2 * a01(a, "flair")));
            if has_seen {
                let v = per90(s.key_passes as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} chances created ({} assists)", s.key_passes, s.assists))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "xa" => {
            let prior = sc.chances * 0.13 * (0.4 + 1.2 * (0.45 * a01(a, "vision") + 0.35 * a01(a, "crossing") + 0.2 * a01(a, "passing")));
            if has_seen {
                let v = per90(s.xa, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{:.2} xA in {} mins", s.xa, s.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "passes" => {
            let prior = sc.passes * (0.55 + 0.9 * (0.45 * a01(a, "passing") + 0.3 * a01(a, "vision") + 0.25 * a01(a, "decisions")));
            if has_seen {
                let v = per90(s.passes as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, format!("{v:.1} / 90"), format!("{} / {} completed", s.passes_completed, s.passes))
            } else {
                (prior, false, format!("~{prior:.1} / 90"), "Projected from profile".into())
            }
        }
        "pass_acc" => {
            let prior = 64.0 + 26.0 * (0.5 * a01(a, "passing") + 0.3 * a01(a, "composure") + 0.2 * a01(a, "first_touch"));
            if has_seen && s.passes >= 10 {
                let v = s.passes_completed as f32 / s.passes as f32 * 100.0;
                (shrink_ratio(v, s.passes, prior, 60.0), true, fmt_pct(v), format!("{} / {} passes completed", s.passes_completed, s.passes))
            } else {
                (prior, false, format!("~{prior:.0}%"), "Projected from profile".into())
            }
        }
        "prog_passes" => {
            let prior = sc.prog * (0.4 + 1.2 * (0.45 * a01(a, "passing") + 0.35 * a01(a, "vision") + 0.2 * a01(a, "technique")));
            if has_seen {
                let v = per90(s.progressive as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} progressive passes", s.progressive))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "tackles" => {
            let prior = sc.tackles * (0.35 + 1.3 * (0.5 * a01(a, "tackling") + 0.25 * a01(a, "aggression") + 0.25 * a01(a, "positioning")));
            if has_seen {
                let v = per90(s.tackles as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} / {} tackles won", s.tackles, s.tackles_attempted))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "tackle_pct" => {
            let prior = 42.0 + 38.0 * (0.55 * a01(a, "tackling") + 0.25 * a01(a, "anticipation") + 0.2 * a01(a, "decisions"));
            if has_seen && s.tackles_attempted >= 3 {
                let v = s.tackles as f32 / s.tackles_attempted as f32 * 100.0;
                (shrink_ratio(v, s.tackles_attempted, prior, 12.0), true, fmt_pct(v), format!("{} / {} tackles won", s.tackles, s.tackles_attempted))
            } else {
                (prior, false, format!("~{prior:.0}%"), "Projected from profile".into())
            }
        }
        "interceptions" => {
            let prior = sc.interceptions * (0.35 + 1.3 * (0.45 * a01(a, "anticipation") + 0.35 * a01(a, "positioning") + 0.2 * a01(a, "concentration")));
            if has_seen {
                let v = per90(s.interceptions as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} interceptions in {} mins", s.interceptions, s.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "clearances" => {
            let prior = sc.clearances * (0.4 + 1.2 * (0.4 * a01(a, "heading") + 0.3 * a01(a, "positioning") + 0.3 * a01(a, "bravery")));
            if has_seen {
                let v = per90(s.clearances as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} clearances in {} mins", s.clearances, s.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }
        "distance" => {
            let prior = sc.dist_km * (0.8 + 0.35 * (0.55 * a01(a, "stamina") + 0.45 * a01(a, "work_rate")));
            if has_seen && s.distance > 0.0 {
                let v = per90(s.distance / 1000.0, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, format!("{v:.1} km"), format!("{:.1} km total in {} mins", s.distance / 1000.0, s.minutes))
            } else {
                (prior, false, format!("~{prior:.1} km"), "Projected from profile".into())
            }
        }
        "sprints" => {
            let prior = sc.sprints * (0.55 + 0.9 * (0.45 * a01(a, "pace") + 0.35 * a01(a, "acceleration") + 0.2 * a01(a, "work_rate")));
            if has_seen && s.sprints > 0 {
                let v = per90(s.sprints as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, format!("{v:.1} / 90"), format!("{} sprints in {} mins", s.sprints, s.minutes))
            } else {
                (prior, false, format!("~{prior:.1} / 90"), "Projected from profile".into())
            }
        }
        "header_threat" => {
            // Keep observed and projected values in the same headed-shots-per-90 unit.
            let prior = sc.shots * 0.22 * (0.35 + 1.3 * (0.45 * a01(a, "heading") + 0.35 * a01(a, "jumping") + 0.2 * a01(a, "strength")));
            if has_seen && s.headers > 0 {
                let v = per90(s.headers as f32, s.minutes);
                (shrink_rate(v, s.minutes, prior), true, fmt_p90(v), format!("{} headed shots in {} mins", s.headers, s.minutes))
            } else {
                (prior, false, format!("~{prior:.2} / 90"), "Projected from profile".into())
            }
        }

        // ---- Attribute-profile dimensions (1-100)
        "vision" => attr_eval(a, &["vision", "decisions"], "Vision · Decisions"),
        "crossing" => attr_eval(a, &["crossing", "corners"], "Crossing · Corners"),
        "technique" => attr_eval(a, &["technique", "first_touch"], "Technique · First touch"),
        "first_touch" => attr_eval(a, &["first_touch", "balance"], "First touch · Balance"),
        "agility" => attr_eval(a, &["agility", "acceleration"], "Agility · Acceleration"),
        "composure" => attr_eval(a, &["composure", "decisions"], "Composure · Decisions"),
        "work_rate" => attr_eval(a, &["work_rate", "teamwork"], "Work rate · Teamwork"),
        "pace" => attr_eval(a, &["pace", "acceleration"], "Pace · Acceleration"),
        "stamina" => attr_eval(a, &["stamina", "natural_fitness"], "Stamina · Natural fitness"),
        "strength" => attr_eval(a, &["strength", "balance"], "Strength · Balance"),
        "reflexes" => attr_eval(a, &["reflexes"], "Reflexes attribute"),
        "handling" => attr_eval(a, &["handling"], "Handling attribute"),
        "aerial_reach" => attr_eval(a, &["aerial_reach"], "Aerial reach attribute"),
        "command" => attr_eval(a, &["command_of_area", "communication"], "Command · Communication"),
        "one_on_ones" => attr_eval(a, &["one_on_ones", "bravery"], "One-on-ones · Bravery"),
        "kicking" => attr_eval(a, &["kicking", "throwing"], "Kicking · Throwing"),
        "rushing_out" => attr_eval(a, &["rushing_out", "anticipation"], "Rushing out · Anticipation"),
        "gk_positioning" => attr_eval(a, &["gk_positioning", "concentration"], "GK Positioning · Concentration"),
        "determination" => attr_eval(a, &["determination", "leadership"], "Determination · Leadership"),
        _ => attr_eval(a, &["decisions"], "Decisions"),
    }
}

fn attr_eval(a: &Attributes, names: &[&str], detail: &str) -> (f32, bool, String, String) {
    let v = avg_attr(a, names);
    (v, false, format!("{v:.0}"), detail.into())
}

// ------------------------------------------------------------ 6 Opta radar page definitions

struct PageSpec {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    groups: [&'static str; 3],
    /// 9 entries: (metric_key, short_ring_label, full_label, group_idx 0..3)
    metrics: [(&'static str, &'static str, &'static str, u8); 9],
}

fn radar_specs(pos: Position) -> Vec<PageSpec> {
    if pos == Position::GK {
        return vec![
            PageSpec {
                id: "overview",
                title: "Goalkeeper Overview",
                subtitle: "Shot stopping, box command and distribution",
                groups: ["Shot Stopping", "Command & Aerial", "Distribution"],
                metrics: [
                    ("clean_sheets", "CLEAN SHEETS", "Clean Sheets per 90", 0),
                    ("reflexes", "REFLEXES", "Reflexes", 0),
                    ("handling", "HANDLING", "Handling", 0),
                    ("command", "COMMAND", "Command of Area", 1),
                    ("aerial_reach", "AERIAL REACH", "Aerial Reach", 1),
                    ("one_on_ones", "1-ON-1S", "One-on-Ones", 1),
                    ("pass_acc", "PASS ACC.", "Pass Accuracy %", 2),
                    ("kicking", "DISTRIBUTION", "Kicking & Throwing", 2),
                    ("rushing_out", "SWEEPING", "Rushing Out", 2),
                ],
            },
            PageSpec {
                id: "shot_stopping",
                title: "Shot Stopping",
                subtitle: "Save craft, positioning and composure",
                groups: ["Stopping", "Positioning", "Mentality"],
                metrics: [
                    ("clean_sheets", "CLEAN SHEETS", "Clean Sheets per 90", 0),
                    ("reflexes", "REFLEXES", "Reflexes", 0),
                    ("handling", "HANDLING", "Handling", 0),
                    ("gk_positioning", "POSITIONING", "GK Positioning", 1),
                    ("one_on_ones", "1-ON-1S", "One-on-Ones", 1),
                    ("agility", "AGILITY", "Agility", 1),
                    ("composure", "COMPOSURE", "Composure", 2),
                    ("determination", "MENTALITY", "Determination & Leadership", 2),
                    ("rating", "AVG RATING", "Average Match Rating", 2),
                ],
            },
            PageSpec {
                id: "distribution",
                title: "Distribution & Build-up",
                subtitle: "Passing accuracy, volume and progression",
                groups: ["Passing", "Progression", "Ball Craft"],
                metrics: [
                    ("passes", "PASSES", "Passes per 90", 0),
                    ("pass_acc", "PASS ACC.", "Pass Accuracy %", 0),
                    ("kicking", "KICKING", "Kicking & Throwing", 0),
                    ("prog_passes", "PROG. PASSES", "Progressive Passes per 90", 1),
                    ("vision", "VISION", "Vision & Decisions", 1),
                    ("touches", "TOUCHES", "Touches per 90", 1),
                    ("first_touch", "FIRST TOUCH", "First Touch", 2),
                    ("composure", "COMPOSURE", "Composure", 2),
                    ("technique", "TECHNIQUE", "Technique", 2),
                ],
            },
            PageSpec {
                id: "sweeping",
                title: "Command & Sweeping",
                subtitle: "Claiming crosses, sweeping and recoveries",
                groups: ["Box Control", "Sweeping", "Physical"],
                metrics: [
                    ("command", "COMMAND", "Command of Area", 0),
                    ("aerial_reach", "AERIAL REACH", "Aerial Reach", 0),
                    ("clearances", "CLEARANCES", "Clearances per 90", 0),
                    ("rushing_out", "RUSHING OUT", "Rushing Out", 1),
                    ("poss_won", "POSS. WON", "Possession Won per 90", 1),
                    ("interceptions", "INTERCEPTIONS", "Interceptions per 90", 1),
                    ("agility", "AGILITY", "Agility", 2),
                    ("strength", "STRENGTH", "Strength", 2),
                    ("stamina", "FITNESS", "Stamina & Fitness", 2),
                ],
            },
            PageSpec {
                id: "match_impact",
                title: "Season Output",
                subtitle: "Consistency, workload and match impact",
                groups: ["Impact", "Availability", "Control"],
                metrics: [
                    ("rating", "AVG RATING", "Average Match Rating", 0),
                    ("clean_sheets", "CLEAN SHEETS", "Clean Sheets per 90", 0),
                    ("potm", "POTM", "Player of the Match per 90", 0),
                    ("minutes", "MINUTES", "Season Minutes", 1),
                    ("distance", "DISTANCE", "Distance Covered per 90", 1),
                    ("touches", "TOUCHES", "Touches per 90", 1),
                    ("gk_positioning", "POSITIONING", "GK Positioning", 2),
                    ("composure", "COMPOSURE", "Composure", 2),
                    ("determination", "LEADERSHIP", "Determination & Leadership", 2),
                ],
            },
            PageSpec {
                id: "physical_mental",
                title: "Physical & Mental",
                subtitle: "Athletic base and decision making",
                groups: ["Mental", "Physical", "Technical"],
                metrics: [
                    ("composure", "COMPOSURE", "Composure", 0),
                    ("determination", "MENTALITY", "Determination & Leadership", 0),
                    ("vision", "DECISIONS", "Vision & Decisions", 0),
                    ("agility", "AGILITY", "Agility", 1),
                    ("strength", "STRENGTH", "Strength", 1),
                    ("stamina", "STAMINA", "Stamina & Fitness", 1),
                    ("reflexes", "REFLEXES", "Reflexes", 2),
                    ("handling", "HANDLING", "Handling", 2),
                    ("kicking", "KICKING", "Kicking & Throwing", 2),
                ],
            },
        ];
    }

    vec![
        // Page 1: Exact Opta Analyst template from reference image!
        PageSpec {
            id: "overview",
            title: "Player Overview",
            subtitle: "Attacking threat, duels & defending, and on-ball creativity",
            groups: ["Attacking", "Duels & Defending", "Possession & Creation"],
            metrics: [
                ("goals", "GOALS", "Goals per 90", 0),
                ("shots", "SHOTS", "Shots per 90", 0),
                ("touches_in_box", "TOUCHES IN BOX", "Touches in Opp. Box per 90", 0),
                ("aerials_won", "AERIALS WON", "Aerial Duels Won per 90", 1),
                ("poss_won", "POSS. WON", "Possession Won per 90", 1),
                ("def_actions", "DEF. ACTIONS", "Defensive Actions per 90", 1),
                ("touches", "TOUCHES", "Touches per 90", 2),
                ("dribbles_att", "DRIBBLES ATT.", "Dribbles Attempted per 90", 2),
                ("chances", "CHANCES", "Chances Created per 90", 2),
            ],
        },
        PageSpec {
            id: "shooting",
            title: "Shooting & Finishing",
            subtitle: "Goalscoring output, chance quality and box presence",
            groups: ["Volume", "Efficiency", "Box Threat"],
            metrics: [
                ("goals", "GOALS", "Goals per 90", 0),
                ("xg", "XG", "Expected Goals per 90", 0),
                ("shots", "SHOTS", "Shots per 90", 0),
                ("sot", "ON TARGET", "Shots on Target per 90", 1),
                ("xg_per_shot", "XG / SHOT", "Expected Goals per Shot", 1),
                ("goals_per_shot", "GOALS / SHOT", "Goals per Shot", 1),
                ("touches_in_box", "BOX TOUCHES", "Touches in Opp. Box per 90", 2),
                ("np_goals", "NP GOALS", "Non-Penalty Goals per 90", 2),
                ("header_threat", "AERIAL THREAT", "Headed Shot & Aerial Threat", 2),
            ],
        },
        PageSpec {
            id: "passing",
            title: "Passing & Creation",
            subtitle: "Chance creation, passing volume and progressive play",
            groups: ["Creation", "Passing", "Playmaking"],
            metrics: [
                ("assists", "ASSISTS", "Assists per 90", 0),
                ("xa", "XA", "Expected Assists per 90", 0),
                ("chances", "CHANCES", "Chances Created per 90", 0),
                ("passes", "PASSES", "Passes per 90", 1),
                ("pass_acc", "PASS ACC.", "Pass Completion %", 1),
                ("prog_passes", "PROG. PASSES", "Progressive Passes per 90", 1),
                ("vision", "VISION", "Vision & Decisions", 2),
                ("crossing", "CROSSING", "Crossing & Set-Piece Delivery", 2),
                ("technique", "TECHNIQUE", "Technique & Control", 2),
            ],
        },
        PageSpec {
            id: "possession",
            title: "Possession & Carrying",
            subtitle: "Ball involvement, take-ons and close control",
            groups: ["Involvement", "Take-Ons", "Ball Control"],
            metrics: [
                ("touches", "TOUCHES", "Touches per 90", 0),
                ("touches_in_box", "BOX TOUCHES", "Touches in Opp. Box per 90", 0),
                ("passes", "PASSES", "Passes per 90", 0),
                ("dribbles_att", "DRIBBLES ATT.", "Dribbles Attempted per 90", 1),
                ("dribbles_won", "DRIBBLES WON", "Dribbles Completed per 90", 1),
                ("dribble_pct", "DRIBBLE %", "Dribble Success %", 1),
                ("first_touch", "FIRST TOUCH", "First Touch & Balance", 2),
                ("agility", "AGILITY", "Agility & Acceleration", 2),
                ("composure", "COMPOSURE", "Composure", 2),
            ],
        },
        PageSpec {
            id: "defending",
            title: "Defending & Pressing",
            subtitle: "Tackling, ball recovery and aerial dominance",
            groups: ["Tackling", "Ball Recovery", "Duels"],
            metrics: [
                ("tackles", "TACKLES", "Tackles Won per 90", 0),
                ("tackle_pct", "TACKLE %", "Tackle Success %", 0),
                ("def_actions", "DEF. ACTIONS", "Defensive Actions per 90", 0),
                ("interceptions", "INTERCEPTIONS", "Interceptions per 90", 1),
                ("clearances", "CLEARANCES", "Clearances per 90", 1),
                ("poss_won", "POSS. WON", "Possession Won per 90", 1),
                ("aerials_won", "AERIALS WON", "Aerial Duels Won per 90", 2),
                ("aerial_pct", "AERIAL %", "Aerial Duel Win %", 2),
                ("work_rate", "PRESSING", "Work Rate & Teamwork", 2),
            ],
        },
        PageSpec {
            id: "physical",
            title: "Physical & Output",
            subtitle: "Match impact, running load and athletic profile",
            groups: ["Match Impact", "Running Load", "Athleticism"],
            metrics: [
                ("rating", "AVG RATING", "Average Match Rating", 0),
                ("ga", "G + A", "Goals + Assists per 90", 0),
                ("potm", "POTM", "Player of the Match per 90", 0),
                ("distance", "DISTANCE", "Distance Covered per 90", 1),
                ("sprints", "SPRINTS", "Sprints per 90", 1),
                ("minutes", "MINUTES", "Season Minutes", 1),
                ("pace", "PACE", "Pace & Acceleration", 2),
                ("stamina", "STAMINA", "Stamina & Fitness", 2),
                ("strength", "STRENGTH", "Strength & Balance", 2),
            ],
        },
    ]
}

fn build_radar_pages(
    ctx: &Ctx,
    target: &Player,
    ref_pos: Position,
    pool: &[&Player],
    seen_map: &BTreeMap<Id, SeenFull>,
    season_map: &BTreeMap<Id, Season>,
) -> Vec<RadarPage> {
    let zero_seen = SeenFull::default();
    let zero_season = Season::default();
    let target_attrs = players::seen_attrs(ctx, target);
    let target_seen = seen_map.get(&target.id).unwrap_or(&zero_seen);
    let target_season = season_map.get(&target.id).unwrap_or(&zero_season);

    let specs = radar_specs(ref_pos);
    let mut pages = Vec::with_capacity(specs.len());

    for spec in specs {
        let mut metrics = Vec::with_capacity(9);
        for (key, short_lbl, full_lbl, grp) in spec.metrics {
            let (my_val, measured, display, raw_detail) = eval_metric(key, target.position, &target_attrs, target_seen, target_season);
            let mut peer_vals: Vec<f32> = pool
                .iter()
                .map(|q| {
                    let qs = seen_map.get(&q.id).unwrap_or(&zero_seen);
                    let ql = season_map.get(&q.id).unwrap_or(&zero_season);
                    eval_metric(key, q.position, &q.attributes, qs, ql).0
                })
                .collect();
            if peer_vals.is_empty() {
                peer_vals.push(my_val);
            }
            peer_vals.sort_by(f32::total_cmp);
            let percentile = pct_rank(&peer_vals, my_val);
            metrics.push(RadarMetric {
                key: key.into(),
                label: short_lbl.into(),
                full_label: full_lbl.into(),
                group: grp,
                group_name: spec.groups[usize::from(grp)].into(),
                percentile,
                display_value: display,
                raw_detail,
                per90: r2(my_val),
                source: if measured { "match".into() } else { "projected".into() },
            });
        }
        pages.push(RadarPage {
            id: spec.id.into(),
            title: spec.title.into(),
            subtitle: spec.subtitle.into(),
            groups: [spec.groups[0].into(), spec.groups[1].into(), spec.groups[2].into()],
            metrics,
        });
    }
    pages
}

fn peer_pool<'a>(ctx: &Ctx<'a>, p: &Player) -> Vec<&'a Player> {
    let mut pool = players::peers(ctx, p);
    if pool.len() < 8 {
        let group = pos_group(p.position);
        let tier = p.club_id.and_then(|c| ctx.world.club(c)).map(|c| c.tier).unwrap_or(1);
        pool = ctx
            .world
            .players
            .iter()
            .filter(|q| pos_group(q.position) == group && q.club_id.and_then(|c| ctx.world.club(c)).is_some_and(|c| c.tier == tier))
            .collect();
    }
    pool
}

// ------------------------------------------------------------ spatial maps + match log

fn cat_word(cat: Cat) -> &'static str {
    match cat {
        Cat::League => "league",
        Cat::Cup => "cup",
        Cat::Continental => "continental",
        Cat::Playoff => "playoff",
        Cat::Friendly => "friendly",
    }
}

fn fixture_kind_word(career: &Career, kind: FixtureKind, comp_id: Id) -> &'static str {
    match kind {
        FixtureKind::Friendly => "friendly",
        FixtureKind::Playoff => "playoff",
        _ if career.season.continental.iter().any(|s| s.competition_id == comp_id) => "continental",
        FixtureKind::Cup => "cup",
        FixtureKind::League => "league",
    }
}

fn club_code(world: &World, id: Id) -> String {
    world
        .club(id)
        .map(|c| {
            if !c.code.is_empty() {
                c.code.clone()
            } else {
                c.short_name.chars().filter(|ch| ch.is_ascii_alphabetic()).take(3).collect::<String>().to_uppercase()
            }
        })
        .unwrap_or_else(|| "CLB".into())
}

fn outcome_char(gf: u8, ga: u8) -> &'static str {
    match gf.cmp(&ga) {
        std::cmp::Ordering::Greater => "W",
        std::cmp::Ordering::Equal => "D",
        std::cmp::Ordering::Less => "L",
    }
}

/// Deterministic fallback touch points when a pre-update MatchDetail lacks `touches`.
fn fallback_touches(d: &MatchDetail, player_id: Id, comp_id: Id, fixture_id: u32) -> Vec<TouchPoint> {
    let mut pts = Vec::new();
    for sh in d.shots.iter().filter(|s| s.player == player_id) {
        pts.push(TouchPoint { x: sh.x, y: sh.y, in_box: in_opp_box(sh.x, sh.y), competition_id: comp_id, fixture_id });
    }
    for act in d.actions.iter().filter(|a| a.player == player_id) {
        pts.push(TouchPoint { x: act.x, y: act.y, in_box: in_opp_box(act.x, act.y), competition_id: comp_id, fixture_id });
    }
    if let Some(h) = d.heat.as_ref() {
        if let Some((_, hin, _)) = h.players.iter().find(|x| x.0 == player_id) {
            let max = hin.iter().copied().max().unwrap_or(0).max(1) as f32;
            for (idx, &v) in hin.iter().enumerate() {
                if v == 0 {
                    continue;
                }
                let cx = idx % GRID_X;
                let cy = idx / GRID_X;
                let count = ((v as f32 / max) * 3.0).ceil().clamp(1.0, 4.0) as usize;
                for k in 0..count {
                    let seed = (fixture_id as u64).wrapping_mul(31) ^ (player_id as u64).wrapping_mul(17) ^ ((idx * 7 + k) as u64);
                    let jx = ((seed.wrapping_mul(6364136223846793005) >> 33) % 100) as f32 / 100.0;
                    let jy = ((seed.wrapping_mul(1442695040888963407) >> 33) % 100) as f32 / 100.0;
                    let x = (cx as f32 + 0.15 + 0.7 * jx) / GRID_X as f32;
                    let y = (cy as f32 + 0.15 + 0.7 * jy) / GRID_Y as f32;
                    pts.push(TouchPoint { x, y, in_box: in_opp_box(x, y), competition_id: comp_id, fixture_id });
                }
            }
        }
    }
    pts
}

/// Builds a lightweight 12x8 heat grid from spatial points when `d.heat` was pruned.
fn heat_from_events(d: &MatchDetail, player_id: Id, comp_id: Id, fixture_id: u32) -> Option<MatchHeat> {
    let mut grid = vec![0u16; GRID_X * GRID_Y];
    let mut hits = 0u32;
    let mut add = |x: f32, y: f32, w: u16| {
        let cell = crate::matchsim::analysis::cell(x, y);
        if let Some(slot) = grid.get_mut(cell) {
            *slot = slot.saturating_add(w);
            hits += u32::from(w);
        }
    };
    if let Some((_, raw)) = d.touches.iter().find(|(id, _)| *id == player_id) {
        for pair in raw.chunks_exact(2) {
            add(DPass::dequant(pair[0]), DPass::dequant(pair[1]), 2);
        }
    }
    for pr in d.passes.iter().filter(|p| p.player == player_id) {
        add(DPass::dequant(pr.x0), DPass::dequant(pr.y0), 1);
    }
    for sh in d.shots.iter().filter(|s| s.player == player_id) {
        add(sh.x, sh.y, 2);
    }
    for a in d.actions.iter().filter(|a| a.player == player_id) {
        add(a.x, a.y, 2);
    }
    let mut out_grid = vec![0u16; GRID_X * GRID_Y];
    if let Some(dp) = d.player(player_id) {
        if dp.avg_in.0 > 0.0 || dp.avg_in.1 > 0.0 {
            add(dp.avg_in.0, dp.avg_in.1, 3);
        }
        if dp.avg_out.0 > 0.0 || dp.avg_out.1 > 0.0 {
            let cell = crate::matchsim::analysis::cell(dp.avg_out.0, dp.avg_out.1);
            if let Some(slot) = out_grid.get_mut(cell) {
                *slot = slot.saturating_add(3);
            }
        }
    }
    (hits > 0).then_some(MatchHeat { competition_id: comp_id, fixture_id, cols: GRID_X, rows: GRID_Y, heat_in: grid, heat_out: out_grid })
}

// ------------------------------------------------------------ public entry points

/// Full Opta-style player analysis payload for the Player Profile tabs.
pub fn build(world: &World, career: &Career, player_id: Id) -> Result<PlayerAnalysisView, String> {
    let p = world.player(player_id).ok_or_else(|| "There is no such player.".to_string())?;
    let an = analyst(world, career);
    let args = serde_json::Value::Null;
    let ctx = Ctx::new(world, career, an, &args);

    let year = career.season.year;
    let seen_map = collect_seen_full(career, Some(year));
    let season_map = players::season_lines(&ctx);
    let pool = peer_pool(&ctx, p);

    let comp_name = |id: Id| {
        career
            .statlab
            .comps
            .get(&id)
            .cloned()
            .or_else(|| world.competition(id).map(|c| c.name.clone()))
            .unwrap_or_else(|| "Competition".into())
    };
    let club_short = |id: Id| {
        world
            .club(id)
            .map(|c| if c.short_name.is_empty() { c.name.clone() } else { c.short_name.clone() })
            .or_else(|| career.statlab.clubs.get(&id).cloned())
            .unwrap_or_else(|| "Club".into())
    };

    // ---- Spatial maps & detailed match records from statlab
    let mut shots = Vec::new();
    let mut chances = Vec::new();
    let mut passes = Vec::new();
    let mut touches = Vec::new();
    let mut heats = Vec::new();
    let mut positions = Vec::new();
    let mut summary_by_match = Vec::new();
    let mut match_opts = Vec::new();
    let mut match_log: Vec<MatchLogRow> = Vec::new();
    let mut seen_fixtures: std::collections::BTreeSet<(i32, u32)> = std::collections::BTreeSet::new();

    // Scan statlab matches (newest first for Match Log, current season first for maps)
    let book_matches: Vec<&BookMatch> = career.statlab.matches.iter().filter(|m| m.club_id == career.club_id).collect();
    for m in book_matches.iter().rev() {
        let bp = m.player(player_id);
        let dp = m.detail.as_deref().and_then(|d| d.player(player_id));
        if bp.is_none() && dp.is_none() {
            continue;
        }
        seen_fixtures.insert((m.season, m.fixture_id));
        let is_ours = bp.is_some() || dp.is_some_and(|x| x.us);
        let (home_id, away_id, home_goals, away_goals, player_team) = match m.venue {
            Venue::Away => (m.opponent_id, m.club_id, m.ga, m.gf, if is_ours { 1u8 } else { 0u8 }),
            Venue::Home | Venue::Neutral => (m.club_id, m.opponent_id, m.gf, m.ga, if is_ours { 0u8 } else { 1u8 }),
        };
        let (my_gf, my_ga) = if player_team == 0 { (home_goals, away_goals) } else { (away_goals, home_goals) };
        let outcome = outcome_char(my_gf, my_ga).to_string();
        let result_text = format!("{outcome} {home_goals}-{away_goals}");
        let opp_id = if player_team == 0 { away_id } else { home_id };
        let opp_name = club_short(opp_id);
        let opp_code = club_code(world, opp_id);
        let ds = short_date(m.date);

        let app = if let Some(b) = bp {
            match b.part {
                Part::Start => "Start",
                Part::Sub => "Sub",
                Part::Unused => "Bench",
            }
        } else if dp.is_some_and(|x| !x.pos.is_empty()) {
            "Start"
        } else {
            "Sub"
        };
        let minutes = bp.map(|b| b.minutes).or_else(|| dp.map(|x| x.minutes)).unwrap_or(0);
        let played = bp.map(|b| b.played()).unwrap_or(minutes > 0);
        let detailed = dp.is_some();

        let (goals, assists, sh_cnt, sot_cnt, tkl_w, tkl_a, p_comp, p_att, fouls_c, yc, rc, rating, xg) = if !played {
            (None, None, None, None, None, None, None, None, None, 0, false, None, None)
        } else if let (Some(d), Some(x)) = (m.detail.as_deref(), dp) {
            let sot = if x.shots_on_target > 0 {
                x.shots_on_target
            } else {
                d.shots.iter().filter(|sh| sh.player == player_id && sh.on_target).count() as u16
            };
            let fc = if x.fouls > 0 {
                x.fouls
            } else {
                d.actions.iter().filter(|a| a.player == player_id && a.kind == ActionKind::Foul).count() as u16
            };
            let tkl_att = x.tackles_attempted.max(x.tackles);
            (
                Some(x.goals),
                Some(x.assists),
                Some(x.shots),
                Some(sot),
                Some(x.tackles),
                Some(tkl_att),
                Some(x.passes_completed),
                Some(x.passes),
                Some(fc),
                x.yellow,
                x.red,
                (x.rating > 0.0).then(|| r1(x.rating)),
                Some(r2(x.xg)),
            )
        } else if let Some(b) = bp {
            (
                Some(b.goals),
                Some(b.assists),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                0,
                b.red,
                (b.rating > 0.0).then(|| r1(b.rating)),
                None,
            )
        } else {
            (None, None, None, None, None, None, None, None, None, 0, false, None, None)
        };

        match_log.push(MatchLogRow {
            fixture_id: m.fixture_id,
            season: m.season,
            date: m.date.to_string(),
            date_short: ds.clone(),
            competition_id: m.competition_id,
            competition: comp_name(m.competition_id),
            comp_kind: cat_word(m.cat).into(),
            home_id,
            home_name: club_short(home_id),
            home_code: club_code(world, home_id),
            home_kit: cview::kit(world, home_id, false).into(),
            away_id,
            away_name: club_short(away_id),
            away_code: club_code(world, away_id),
            away_kit: cview::kit(world, away_id, false).into(),
            home_goals,
            away_goals,
            player_team,
            outcome: outcome.clone(),
            result_text: result_text.clone(),
            app: app.into(),
            minutes,
            played,
            detailed,
            goals,
            assists,
            shots: sh_cnt,
            shots_on_target: sot_cnt,
            tackles_won: tkl_w,
            tackles_att: tkl_a,
            passes_completed: p_comp,
            passes_att: p_att,
            fouls_committed: fouls_c,
            yellow: yc,
            red: rc,
            rating,
            xg,
        });

        // Spatial maps focus on current season (or all if played in previous seasons too; filterable by comp & match).
        if m.season != year || !played {
            continue;
        }
        let Some(d) = m.detail.as_deref() else { continue };
        let Some(x) = dp else { continue };

        let venue_tag = match m.venue {
            Venue::Home => "H",
            Venue::Away => "A",
            Venue::Neutral => "N",
        };
        match_opts.push(MatchOpt {
            fixture_id: m.fixture_id,
            season: m.season,
            competition_id: m.competition_id,
            date: m.date.to_string(),
            date_short: ds.clone(),
            label: format!("{ds} · vs {opp_code} ({venue_tag}) {result_text}"),
            opponent_code: opp_code.clone(),
            result: result_text.clone(),
        });

        // Shots (xG Map)
        for sh in d.shots.iter().filter(|s| s.player == player_id) {
            shots.push(ShotEvent {
                x: sh.x,
                y: sh.y,
                xg: r2(sh.xg),
                goal: sh.goal,
                on_target: sh.on_target,
                header: sh.header,
                phase: phase_word(sh.phase).into(),
                minute: sh.minute,
                competition_id: m.competition_id,
                fixture_id: m.fixture_id,
                opponent: opp_name.clone(),
                date_short: ds.clone(),
                result: result_text.clone(),
            });
        }

        // Chances Created
        let mut match_chances = 0usize;
        for ch in d.chances.iter().filter(|c| c.creator == player_id) {
            match_chances += 1;
            chances.push(ChanceEvent {
                x0: ch.x0,
                y0: ch.y0,
                x1: ch.x1,
                y1: ch.y1,
                xg: r2(ch.xg),
                assist: ch.assist,
                shooter: if ch.shooter > 0 { ctx.name(ch.shooter) } else { String::new() },
                minute: ch.minute,
                competition_id: m.competition_id,
                fixture_id: m.fixture_id,
                opponent: opp_name.clone(),
                date_short: ds.clone(),
            });
        }
        // Fallback for pre-update saves: synthesize assist arrows from goals + shots.
        if match_chances == 0 && x.assists > 0 {
            for g in m.goals.iter().filter(|g| g.assist == Some(player_id)) {
                if let Some(sh) = d.shots.iter().find(|s| s.player == g.scorer && s.goal && s.minute.abs_diff(g.minute) <= 1) {
                    let from = if x.avg_in.0 > 0.0 { x.avg_in } else { ((sh.x - 0.14).max(0.25), (sh.y + 0.12).clamp(0.1, 0.9)) };
                    chances.push(ChanceEvent {
                        x0: from.0,
                        y0: from.1,
                        x1: sh.x,
                        y1: sh.y,
                        xg: r2(sh.xg),
                        assist: true,
                        shooter: ctx.name(g.scorer),
                        minute: g.minute,
                        competition_id: m.competition_id,
                        fixture_id: m.fixture_id,
                        opponent: opp_name.clone(),
                        date_short: ds.clone(),
                    });
                }
            }
        }

        // Passes (Pass Map)
        let mut match_passes = 0usize;
        for pr in d.passes.iter().filter(|pr| pr.player == player_id) {
            match_passes += 1;
            passes.push(PassEvent {
                x0: DPass::dequant(pr.x0),
                y0: DPass::dequant(pr.y0),
                x1: DPass::dequant(pr.x1),
                y1: DPass::dequant(pr.y1),
                completed: (pr.flags & DPass::COMPLETED) != 0,
                progressive: (pr.flags & DPass::PROGRESSIVE) != 0,
                key_pass: (pr.flags & DPass::KEY_PASS) != 0,
                assist: (pr.flags & DPass::ASSIST) != 0,
                minute: pr.minute,
                competition_id: m.competition_id,
                fixture_id: m.fixture_id,
                opponent: opp_name.clone(),
                date_short: ds.clone(),
            });
        }
        // Fallback for pre-update saves: project network links between avg_in positions.
        if match_passes == 0 && x.passes_completed > 0 && (x.avg_in.0 > 0.0 || x.avg_in.1 > 0.0) {
            let net = if x.us { &d.network } else { &d.opp_network };
            for &(_from, to, cnt) in net.iter().filter(|e| e.0 == player_id) {
                if let Some(recv) = d.player(to).filter(|r| r.avg_in.0 > 0.0 || r.avg_in.1 > 0.0) {
                    let rep = usize::from(cnt.min(4));
                    for k in 0..rep {
                        let off = (k as f32 - (rep as f32 - 1.0) * 0.5) * 0.015;
                        let x0 = (x.avg_in.0 + off).clamp(0.02, 0.98);
                        let y0 = (x.avg_in.1 + off * 0.8).clamp(0.02, 0.98);
                        let x1 = (recv.avg_in.0 + off * 0.6).clamp(0.02, 0.98);
                        let y1 = (recv.avg_in.1 - off * 0.6).clamp(0.02, 0.98);
                        passes.push(PassEvent {
                            x0,
                            y0,
                            x1,
                            y1,
                            completed: true,
                            progressive: (x1 - x0) >= 0.1 && x1 >= 0.4,
                            key_pass: false,
                            assist: false,
                            minute: (k as u16 + 1) * 18,
                            competition_id: m.competition_id,
                            fixture_id: m.fixture_id,
                            opponent: opp_name.clone(),
                            date_short: ds.clone(),
                        });
                    }
                }
            }
        }

        // Touches (Touch Map)
        if let Some((_, raw)) = d.touches.iter().find(|(id, _)| *id == player_id) {
            for pair in raw.chunks_exact(2) {
                let tx = DPass::dequant(pair[0]);
                let ty = DPass::dequant(pair[1]);
                touches.push(TouchPoint { x: tx, y: ty, in_box: in_opp_box(tx, ty), competition_id: m.competition_id, fixture_id: m.fixture_id });
            }
        } else {
            touches.extend(fallback_touches(d, player_id, m.competition_id, m.fixture_id));
        }

        // Heat Map
        if let Some((_, hin, hout)) = d.heat.as_ref().and_then(|h| h.players.iter().find(|hp| hp.0 == player_id)) {
            heats.push(MatchHeat {
                competition_id: m.competition_id,
                fixture_id: m.fixture_id,
                cols: GRID_X,
                rows: GRID_Y,
                heat_in: hin.clone(),
                heat_out: hout.clone(),
            });
        } else if let Some(h) = heat_from_events(d, player_id, m.competition_id, m.fixture_id) {
            heats.push(h);
        }

        // Position Map
        if x.avg_in.0 > 0.0 || x.avg_in.1 > 0.0 || x.avg_out.0 > 0.0 || x.avg_out.1 > 0.0 {
            let pos_str = if !x.pos.is_empty() { x.pos.clone() } else { format!("{:?}", p.position) };
            positions.push(MatchPos {
                competition_id: m.competition_id,
                fixture_id: m.fixture_id,
                date_short: ds.clone(),
                opponent: opp_name.clone(),
                pos: pos_str,
                minutes: x.minutes,
                avg_in: x.avg_in,
                avg_out: x.avg_out,
                distance: x.distance,
                sprints: x.sprints,
            });
        }

        // Per-match summary for exact KPI stat cards under Competition / Match filters
        let sot = if x.shots_on_target > 0 {
            x.shots_on_target
        } else {
            d.shots.iter().filter(|sh| sh.player == player_id && sh.on_target).count() as u16
        };
        let tib = if x.touches_in_box > 0 {
            x.touches_in_box
        } else {
            touches.iter().filter(|t| t.fixture_id == m.fixture_id && t.in_box).count() as u16
        };
        let kp = x.key_passes.max(u16::from(x.assists));
        let xa = if x.xa > 0.0 {
            x.xa
        } else {
            d.chances.iter().filter(|c| c.creator == player_id).map(|c| c.xg).sum::<f32>()
        };
        summary_by_match.push(MatchMapSummary {
            competition_id: m.competition_id,
            fixture_id: m.fixture_id,
            minutes: x.minutes,
            goals: x.goals,
            assists: x.assists,
            shots: x.shots,
            shots_on_target: sot,
            xg: r2(x.xg),
            xa: r2(xa),
            key_passes: kp,
            touches: x.touches,
            touches_in_box: tib,
            passes: x.passes,
            passes_completed: x.passes_completed,
            progressive: x.progressive,
            distance: x.distance,
            sprints: x.sprints,
        });
    }

    // ---- Also pull current season fixtures from `career.season.fixtures`
    // so EVERY player in the world (rival clubs, loans, cup matches) gets a full Match Log!
    for f in career.season.fixtures.iter() {
        if seen_fixtures.contains(&(year, f.id)) {
            continue;
        }
        let Some(r) = f.result.as_ref() else { continue };
        let Some(rp) = r.players.iter().find(|x| x.id() == player_id) else { continue };
        let player_team = rp.team();
        let (my_gf, my_ga) = if player_team == 0 { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
        let outcome = outcome_char(my_gf, my_ga).to_string();
        let result_text = format!("{outcome} {}-{}", r.home_goals, r.away_goals);
        let mins = u16::from(rp.minutes());
        let played = mins > 0 || rp.started();
        let app = if rp.started() {
            "Start"
        } else if played {
            "Sub"
        } else {
            "Bench"
        };
        let g = r.goals.iter().filter(|g| g.player == player_id && !g.own_goal).count() as u8;
        let a = r.goals.iter().filter(|g| g.assist == Some(player_id)).count() as u8;
        let yc = r.events.iter().filter(|e| e.2 == ResultEvent::YELLOW && e.3 == player_id).count() as u8;
        let rc = r.events.iter().any(|e| e.2 == ResultEvent::RED && e.3 == player_id);

        match_log.push(MatchLogRow {
            fixture_id: f.id,
            season: year,
            date: f.date.to_string(),
            date_short: short_date(f.date),
            competition_id: f.competition_id,
            competition: comp_name(f.competition_id),
            comp_kind: fixture_kind_word(career, f.kind, f.competition_id).into(),
            home_id: f.home,
            home_name: club_short(f.home),
            home_code: club_code(world, f.home),
            home_kit: cview::kit(world, f.home, false).into(),
            away_id: f.away,
            away_name: club_short(f.away),
            away_code: club_code(world, f.away),
            away_kit: cview::kit(world, f.away, false).into(),
            home_goals: r.home_goals,
            away_goals: r.away_goals,
            player_team,
            outcome,
            result_text,
            app: app.into(),
            minutes: mins,
            played,
            detailed: false,
            goals: played.then_some(g),
            assists: played.then_some(a),
            shots: None,
            shots_on_target: None,
            tackles_won: None,
            tackles_att: None,
            passes_completed: None,
            passes_att: None,
            fouls_committed: None,
            yellow: yc,
            red: rc,
            rating: played.then(|| r1(rp.rating())),
            xg: None,
        });
    }

    // Newest match first in Match Log.
    match_log.sort_by(|a, b| b.date.cmp(&a.date).then(b.fixture_id.cmp(&a.fixture_id)));

    // Build Competition filter options from Match Log (ordered by count desc, league first).
    let mut comp_counts: BTreeMap<Id, (String, String, u32)> = BTreeMap::new();
    for row in &match_log {
        let e = comp_counts.entry(row.competition_id).or_insert_with(|| (row.competition.clone(), row.comp_kind.clone(), 0));
        e.2 += 1;
    }
    let mut competitions: Vec<CompOpt> = comp_counts
        .into_iter()
        .map(|(id, (name, kind, matches))| CompOpt { id, name, kind, matches })
        .collect();
    competitions.sort_by(|a, b| {
        let rank = |k: &str| match k {
            "league" => 0,
            "continental" => 1,
            "cup" => 2,
            "playoff" => 3,
            _ => 4,
        };
        rank(&a.kind).cmp(&rank(&b.kind)).then(b.matches.cmp(&a.matches)).then(a.name.cmp(&b.name))
    });

    // ---- Radars
    let radar_pages = build_radar_pages(&ctx, p, p.position, &pool, &seen_map, &season_map);
    let my_seen = seen_map.get(&p.id).cloned().unwrap_or_default();
    let my_season = season_map.get(&p.id).cloned().unwrap_or_default();
    let data_source = if my_seen.minutes >= 45 {
        "analysed"
    } else if my_season.minutes >= 45 {
        "hybrid"
    } else {
        "projected"
    };

    let division_name = p
        .club_id
        .and_then(|cid| world.club(cid))
        .and_then(|c| world.competition(c.competition_id))
        .map(|comp| comp.name.clone())
        .unwrap_or_else(|| "Division peers".into());
    let group_label = pos_group(p.position);
    let radar_footnote = match data_source {
        "analysed" => format!(
            "{division_name} ({}) · {} analysed match{}. Numbers shown are percentile ranks.",
            group_label.to_lowercase(),
            my_seen.matches,
            if my_seen.matches == 1 { "" } else { "es" }
        ),
        "hybrid" => format!(
            "{division_name} ({}) · season output + scouted profile. Numbers shown are percentile ranks.",
            group_label.to_lowercase()
        ),
        _ => format!(
            "{division_name} ({}) · projected from attributes (no analysed matches yet). Numbers shown are percentile ranks.",
            group_label.to_lowercase()
        ),
    };
    let radar_explainer = format!(
        "Each wedge shows {}'s percentile rank (1–99) compared against {} {} in {}. \
         Metrics with real match minutes use per-90 rates from analysed matches and league records; \
         unanalysed dimensions are calibrated from scouted attributes so every player can be compared fairly.",
        p.person.display_name(),
        pool.len(),
        group_label.to_lowercase(),
        division_name,
    );

    // ---- Compare candidates (same position peers from club + division, top by apps/known level/value)
    let mut cands: Vec<(&Player, u8)> = pool
        .iter()
        .copied()
        .filter(|q| q.id != p.id)
        .map(|q| {
            let est = if q.club_id == Some(career.club_id) { q.ability } else { crate::career::market::known_ability(world, career, q).0 };
            (q, est)
        })
        .collect();
    cands.sort_by_key(|(q, est)| {
        let ours = q.club_id == Some(career.club_id);
        let same_exact = q.position == p.position;
        let mins = season_map.get(&q.id).map(|l| l.minutes).unwrap_or(0);
        (std::cmp::Reverse(ours), std::cmp::Reverse(same_exact), std::cmp::Reverse(mins), std::cmp::Reverse(*est), std::cmp::Reverse(q.value), q.id)
    });
    let compare_candidates: Vec<CompareCandidate> = cands
        .into_iter()
        .take(30)
        .map(|(q, _)| {
            let sl = season_map.get(&q.id);
            CompareCandidate {
                id: q.id,
                name: q.person.display_name(),
                position: format!("{:?}", q.position),
                club: q.club_id.map(&club_short).unwrap_or_else(|| "Free agent".into()),
                club_code: q.club_id.map(|cid| club_code(world, cid)).unwrap_or_default(),
                kit: q.club_id.map(|cid| cview::kit(world, cid, false).into()),
                apps: sl.map(|l| l.apps).unwrap_or(0),
                minutes: sl.map(|l| l.minutes).unwrap_or(0),
            }
        })
        .collect();

    Ok(PlayerAnalysisView {
        player_id,
        player_name: p.person.display_name(),
        position: format!("{:?}", p.position),
        pos_group: group_label.into(),
        club_id: p.club_id,
        club_name: p.club_id.map(&club_short).unwrap_or_else(|| "Free agent".into()),
        club_code: p.club_id.map(|cid| club_code(world, cid)).unwrap_or_default(),
        club_kit: p.club_id.map(|cid| cview::kit(world, cid, false).into()),
        division_name,
        season_label: season_label(year),
        analysed_matches: my_seen.matches,
        data_source: data_source.into(),
        competitions,
        matches: match_opts,
        shots,
        chances,
        passes,
        touches,
        heats,
        positions,
        summary_by_match,
        radar_pages,
        radar_footnote,
        radar_explainer,
        compare_candidates,
        match_log,
    })
}

/// Computes a second player's radar pages on the exact same peer scale as `base_player_id`
/// for head-to-head comparison inside the Player Radars card.
pub fn radar_compare(world: &World, career: &Career, base_player_id: Id, other_player_id: Id) -> Result<CompareRadarView, String> {
    let base = world.player(base_player_id).ok_or_else(|| "Base player not found.".to_string())?;
    let other = world.player(other_player_id).ok_or_else(|| "Comparison player not found.".to_string())?;
    let an = analyst(world, career);
    let args = serde_json::Value::Null;
    let ctx = Ctx::new(world, career, an, &args);

    let year = career.season.year;
    let seen_map = collect_seen_full(career, Some(year));
    let season_map = players::season_lines(&ctx);
    let pool = peer_pool(&ctx, base);

    let radar_pages = build_radar_pages(&ctx, other, base.position, &pool, &seen_map, &season_map);
    let other_seen = seen_map.get(&other.id).cloned().unwrap_or_default();
    let other_season = season_map.get(&other.id).cloned().unwrap_or_default();
    let data_source = if other_seen.minutes >= 45 {
        "analysed"
    } else if other_season.minutes >= 45 {
        "hybrid"
    } else {
        "projected"
    };
    let club_name = other
        .club_id
        .and_then(|cid| world.club(cid))
        .map(|c| if c.short_name.is_empty() { c.name.clone() } else { c.short_name.clone() })
        .unwrap_or_else(|| "Free agent".into());
    let club_code = other.club_id.map(|cid| club_code(world, cid)).unwrap_or_default();
    let club_kit = other.club_id.map(|cid| cview::kit(world, cid, false).into());

    Ok(CompareRadarView {
        player_id: other.id,
        player_name: other.person.display_name(),
        position: format!("{:?}", other.position),
        club_name,
        club_code,
        club_kit,
        analysed_matches: other_seen.matches,
        data_source: data_source.into(),
        radar_pages,
    })
}
