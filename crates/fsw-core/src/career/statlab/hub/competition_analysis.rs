//! Opta Analyst–style Competition Analysis ("STATS" workspace):
//! Full sortable, filterable statistical tables across Attacking, Passing,
//! Defending, Carrying and Goalkeeping for:
//! - **Players** (in any domestic league, domestic cup, continental cup,
//!   friendly, or international tournament)
//! - **Clubs** (team match stats in any club competition, or club
//!   representation breakdown in international tournaments)
//! - **Nations** (national team match stats in any international competition,
//!   or player nationality breakdown in any club competition)
//!
//! Combines exact `MatchDetail` per-player telemetry (for analysed club
//! matches) with exact `FixtureResult` / `ResultStats` / `GoalNote` /
//! `ResultPlayer` / `ResultEvent` records across every club and international
//! fixture in the world, conserving team match totals deterministically.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::player_analysis::KitBadge;
use super::{r1, r2};
use crate::career::calendar::{Fixture, FixtureKind, FixtureResult, ResultEvent, ResultStats};
use crate::career::intl::{self, IntlFixture};
use crate::career::statlab::detail::MatchDetail;
use crate::career::statlab::season_label;
use crate::career::view as cview;
use crate::career::Career;
use crate::matchsim::analysis::Phase;
use crate::model::{Attributes, CompetitionKind, Id, Position, World};

// ------------------------------------------------------------ DTOs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompChoice {
    /// Stable selector key: "all_club", "all_intl", "comp:<id>",
    /// "club_friendlies", "intl:<edition_key>", "intl_friendlies".
    pub key: String,
    pub name: String,
    pub short_name: String,
    pub subtitle: String,
    /// Grouping bucket for dropdown: "overview", "domestic_league",
    /// "domestic_cup", "continental", "international", "friendly".
    pub group: String,
    /// Kind: "all_club", "all_intl", "league", "cup", "continental",
    /// "international", "friendly".
    pub kind: String,
    pub nation: String,
    pub nation_name: String,
    pub tier: Option<u8>,
    pub level: u8,
    pub user_in: bool,
    pub matches_played: u32,
    pub is_international: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerStatRow {
    pub player_id: Id,
    pub name: String,
    pub position: String,
    /// "GK", "DEF", "MID" or "FWD".
    pub pos_group: String,
    pub age: u8,
    pub club_id: Option<Id>,
    pub club: String,
    pub club_code: String,
    pub kit: Option<KitBadge>,
    pub nation: String,
    pub nation_name: String,
    pub is_user_club: bool,

    pub apps: u16,
    pub starts: u16,
    pub minutes: u32,
    pub avg_rating: f32,
    pub tracked_matches: u16,

    // Attacking
    pub goals: u16,
    pub pen_goals: u16,
    pub np_goals: u16,
    pub xg: f32,
    pub np_xg: f32,
    pub shots: u16,
    pub np_shots: u16,
    pub shots_on_target: u16,

    // Passing
    pub passes: u32,
    pub passes_completed: u32,
    pub progressive_passes: u16,
    pub key_passes: u16,
    pub assists: u16,
    pub xa: f32,

    // Defending
    pub tackles: u16,
    pub tackles_attempted: u16,
    pub interceptions: u16,
    pub clearances: u16,
    pub poss_won: u16,
    pub aerials_won: u16,
    pub aerials_lost: u16,
    pub fouls: u16,
    pub yellow: u16,
    pub red: u16,

    // Carrying
    pub touches: u32,
    pub touches_in_box: u16,
    pub dribbles: u16,
    pub dribbles_attempted: u16,
    pub distance_km: f32,
    pub sprints: u16,

    // Goalkeeping
    pub clean_sheets: u16,
    pub goals_conceded: u16,
    pub shots_faced: u16,
    pub saves: u16,
    pub xg_faced: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamStatRow {
    pub club_id: Option<Id>,
    pub code: String,
    pub name: String,
    pub subtitle: String,
    pub nation: String,
    pub confed: String,
    pub rank: Option<u16>,
    pub kit: Option<KitBadge>,
    pub is_user: bool,
    pub players_count: u16,

    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub minutes: u32,

    // Attacking (For & Against)
    pub goals: u16,
    pub pen_goals: u16,
    pub np_goals: u16,
    pub xg: f32,
    pub np_xg: f32,
    pub shots: u32,
    pub np_shots: u32,
    pub shots_on_target: u32,
    pub corners: u32,
    pub goals_against: u16,
    pub xga: f32,
    pub shots_against: u32,
    pub sot_against: u32,

    // Passing
    pub possession: f32,
    pub passes: u32,
    pub passes_completed: u32,
    pub progressive_passes: u32,
    pub key_passes: u32,
    pub assists: u16,
    pub xa: f32,

    // Defending
    pub tackles: u32,
    pub tackles_attempted: u32,
    pub interceptions: u32,
    pub clearances: u32,
    pub poss_won: u32,
    pub aerials_won: u32,
    pub aerials_lost: u32,
    pub fouls: u32,
    pub yellow: u16,
    pub red: u16,

    // Carrying
    pub touches: u32,
    pub touches_in_box: u32,
    pub dribbles: u32,
    pub dribbles_attempted: u32,

    // Goalkeeping
    pub clean_sheets: u16,
    pub shots_faced: u32,
    pub saves: u32,
    pub xg_faced: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompetitionAnalysisView {
    pub season_label: String,
    pub selected_key: String,
    pub selected_name: String,
    pub selected_subtitle: String,
    pub selected_kind: String,
    pub selected_nation: String,
    pub selected_level: u8,
    pub is_international: bool,
    /// "club_teams" for club competitions; "club_representation" for international comps.
    pub clubs_mode: String,
    /// "national_teams" for international comps; "nationality_breakdown" for club comps.
    pub nations_mode: String,
    pub matches_played: u32,
    pub user_club_id: Id,
    pub user_nation: Option<String>,
    pub competitions: Vec<CompChoice>,
    pub players: Vec<PlayerStatRow>,
    pub clubs: Vec<TeamStatRow>,
    pub nations: Vec<TeamStatRow>,
}

// ------------------------------------------------------------ Helpers

fn nz(v: u8) -> f32 {
    f32::from(if v == 0 { 50 } else { v }) / 100.0
}

fn pos_code(p: Position) -> &'static str {
    match p {
        Position::GK => "GK",
        Position::CB => "CB",
        Position::LB => "LB",
        Position::RB => "RB",
        Position::DM => "DM",
        Position::CM => "CM",
        Position::AM => "AM",
        Position::LW => "LW",
        Position::RW => "RW",
        Position::ST => "ST",
    }
}

fn pos_bucket(p: Position) -> &'static str {
    match p {
        Position::GK => "GK",
        Position::CB | Position::LB | Position::RB => "DEF",
        Position::DM | Position::CM | Position::AM => "MID",
        Position::LW | Position::RW | Position::ST => "FWD",
    }
}

fn parse_pos_str(s: &str, fallback: Position) -> Position {
    match s {
        "GK" => Position::GK,
        "CB" => Position::CB,
        "LB" => Position::LB,
        "RB" => Position::RB,
        "DM" => Position::DM,
        "CM" => Position::CM,
        "AM" => Position::AM,
        "LW" => Position::LW,
        "RW" => Position::RW,
        "ST" => Position::ST,
        _ => fallback,
    }
}

fn shot_weight(pos: Position, a: &Attributes) -> f32 {
    let base = match pos {
        Position::ST => 3.3,
        Position::LW | Position::RW => 2.2,
        Position::AM => 2.0,
        Position::CM => 1.05,
        Position::DM => 0.55,
        Position::LB | Position::RB => 0.45,
        Position::CB => 0.35,
        Position::GK => 0.0,
    };
    base * (0.45 + 1.15 * (0.42 * nz(a.finishing) + 0.33 * nz(a.off_ball) + 0.25 * nz(a.long_shots)))
}

fn pass_weight(pos: Position, a: &Attributes) -> f32 {
    let base = match pos {
        Position::CM | Position::DM => 1.55,
        Position::CB => 1.38,
        Position::LB | Position::RB => 1.18,
        Position::AM => 1.12,
        Position::LW | Position::RW => 0.90,
        Position::GK => 0.65,
        Position::ST => 0.56,
    };
    base * (0.60 + 0.80 * (0.50 * nz(a.passing) + 0.25 * nz(a.vision) + 0.25 * nz(a.decisions)))
}

fn pass_acc_bias(pos: Position, a: &Attributes) -> f32 {
    let pos_adj = match pos {
        Position::CB => 4.5,
        Position::DM => 3.5,
        Position::CM => 1.8,
        Position::LB | Position::RB => -0.5,
        Position::AM => -1.5,
        Position::LW | Position::RW => -3.0,
        Position::ST => -4.5,
        Position::GK => -6.5,
    };
    let attr_adj = (0.50 * nz(a.passing) + 0.30 * nz(a.composure) + 0.20 * nz(a.first_touch) - 0.55) * 12.0;
    pos_adj + attr_adj
}

fn tackle_weight(pos: Position, a: &Attributes) -> f32 {
    let base = match pos {
        Position::DM => 1.75,
        Position::LB | Position::RB => 1.55,
        Position::CB => 1.45,
        Position::CM => 1.25,
        Position::LW | Position::RW | Position::AM => 0.68,
        Position::ST => 0.42,
        Position::GK => 0.05,
    };
    base * (0.45 + 1.15 * (0.50 * nz(a.tackling) + 0.25 * nz(a.positioning) + 0.25 * nz(a.aggression)))
}

fn foul_weight(pos: Position, a: &Attributes) -> f32 {
    let base = match pos {
        Position::DM | Position::CB => 1.35,
        Position::LB | Position::RB | Position::CM => 1.15,
        Position::ST => 1.05,
        Position::LW | Position::RW | Position::AM => 0.78,
        Position::GK => 0.06,
    };
    base * (0.50 + 1.10 * (0.55 * nz(a.aggression) + 0.25 * (1.0 - nz(a.tackling)) + 0.20 * nz(a.bravery)))
}

/// Deterministic largest-remainder integer distribution conserving `total`.
fn distribute_u32(total: u32, weights: &[f32]) -> Vec<u32> {
    let n = weights.len();
    if n == 0 || total == 0 {
        return vec![0; n];
    }
    let sum: f32 = weights.iter().copied().filter(|w| w.is_finite() && *w > 0.0).sum();
    if sum <= 1e-6 {
        let mut out = vec![0u32; n];
        out[0] = total;
        return out;
    }
    let mut floors = vec![0u32; n];
    let mut fracs: Vec<(usize, f32)> = Vec::with_capacity(n);
    let mut used = 0u32;
    for (i, &w) in weights.iter().enumerate() {
        let exact = total as f32 * (w.max(0.0) / sum);
        let fl = exact.floor().max(0.0) as u32;
        floors[i] = fl;
        used += fl;
        fracs.push((i, exact - fl as f32));
    }
    let mut rem = total.saturating_sub(used);
    fracs.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    for (idx, _) in fracs {
        if rem == 0 {
            break;
        }
        floors[idx] += 1;
        rem -= 1;
    }
    floors
}

// ------------------------------------------------------------ Accumulators

#[derive(Default)]
struct PlayerAcc {
    apps: u16,
    starts: u16,
    minutes: u32,
    rating_sum: f32,
    tracked_matches: u16,
    gk_minutes: u32,
    pos_mins: BTreeMap<u8, u32>,
    last_club: Option<Id>,
    last_nation: Option<String>,

    goals: u16,
    pen_goals: u16,
    np_goals: u16,
    xg: f32,
    np_xg: f32,
    shots: u32,
    np_shots: u32,
    shots_on_target: u32,

    passes: u32,
    passes_completed: u32,
    progressive_passes: u32,
    key_passes: u32,
    assists: u16,
    xa: f32,

    tackles: u32,
    tackles_attempted: u32,
    interceptions: u32,
    clearances: u32,
    poss_won: u32,
    aerials_won: u32,
    aerials_lost: u32,
    fouls: u32,
    yellow: u16,
    red: u16,

    touches: u32,
    touches_in_box: u32,
    dribbles: u32,
    dribbles_attempted: u32,
    distance_km: f32,
    sprints: u32,

    clean_sheets: u16,
    goals_conceded: u16,
    shots_faced: u32,
    saves: u32,
    xg_faced: f32,
}

#[derive(Default)]
struct TeamAcc {
    played: u16,
    won: u16,
    drawn: u16,
    lost: u16,
    minutes: u32,
    players_seen: HashSet<Id>,

    goals: u16,
    pen_goals: u16,
    np_goals: u16,
    xg: f32,
    np_xg: f32,
    shots: u32,
    np_shots: u32,
    shots_on_target: u32,
    corners: u32,
    goals_against: u16,
    xga: f32,
    shots_against: u32,
    sot_against: u32,

    possession_sum: f32,
    possession_n: u16,
    passes: u32,
    passes_completed: u32,
    progressive_passes: u32,
    key_passes: u32,
    assists: u16,
    xa: f32,

    tackles: u32,
    tackles_attempted: u32,
    interceptions: u32,
    clearances: u32,
    poss_won: u32,
    aerials_won: u32,
    aerials_lost: u32,
    fouls: u32,
    yellow: u16,
    red: u16,

    touches: u32,
    touches_in_box: u32,
    dribbles: u32,
    dribbles_attempted: u32,

    clean_sheets: u16,
    shots_faced: u32,
    saves: u32,
    xg_faced: f32,
}

/// Per-match contribution for one team side (aggregated into TeamAcc).
#[derive(Default)]
struct SideSupp {
    progressive_passes: u32,
    key_passes: u32,
    xa: f32,
    tackles_attempted: u32,
    interceptions: u32,
    clearances: u32,
    poss_won: u32,
    aerials_won: u32,
    aerials_lost: u32,
    touches: u32,
    touches_in_box: u32,
    dribbles: u32,
    dribbles_attempted: u32,
}

// ------------------------------------------------------------ Core match ingestion

fn fallback_stats(gf: u8, ga: u8) -> ResultStats {
    let shots = (u16::from(gf) * 3 + 7).min(24);
    let on_target = (u16::from(gf) + (shots / 3)).min(shots).max(u16::from(gf));
    let xg = (f32::from(gf) * 0.72 + f32::from(shots) * 0.05).max(0.25);
    let _ = ga;
    ResultStats {
        possession: 50.0,
        shots,
        on_target,
        xg,
        passes: 410,
        pass_pct: 79.0,
        tackles: 16,
        fouls: 11,
        corners: 5,
    }
}

/// Processes one side (`side_idx`: 0 = home, 1 = away) of a played match
/// into both `players` and `team_acc`.
#[derive(Clone, Copy)]
enum Telemetry<'a> {
    Detail(&'a MatchDetail, bool),
    Tracked(&'a crate::career::calendar::TrackedMatch, u8),
}

#[allow(clippy::too_many_arguments)]
fn ingest_side(
    world: &World,
    r: &FixtureResult,
    side_idx: usize,
    club_id: Option<Id>,
    nation_code: Option<&str>,
    telemetry: Option<Telemetry<'_>>,
    players: &mut HashMap<Id, PlayerAcc>,
    team_acc: Option<&mut TeamAcc>,
) {
    let team_goals = if side_idx == 0 { r.home_goals } else { r.away_goals };
    let opp_goals = if side_idx == 0 { r.away_goals } else { r.home_goals };

    let st = r.stats.map(|s| s[side_idx]).unwrap_or_else(|| fallback_stats(team_goals, opp_goals));
    let opp_st = r.stats.map(|s| s[1 - side_idx]).unwrap_or_else(|| fallback_stats(opp_goals, team_goals));

    // Exact per-player goals, penalties, assists, and cards from FixtureResult.
    let mut p_goals: HashMap<Id, u16> = HashMap::new();
    let mut p_pens: HashMap<Id, u16> = HashMap::new();
    let mut p_assists: HashMap<Id, u16> = HashMap::new();
    let mut side_pens: u16 = 0;
    let mut side_assists: u16 = 0;
    let mut side_own_goals_for: u16 = 0;

    for g in &r.goals {
        if usize::from(g.team) != side_idx {
            continue;
        }
        if g.own_goal {
            side_own_goals_for += 1;
        } else {
            *p_goals.entry(g.player).or_default() += 1;
            if g.penalty {
                *p_pens.entry(g.player).or_default() += 1;
                side_pens += 1;
            }
        }
        if let Some(a) = g.assist {
            *p_assists.entry(a).or_default() += 1;
            side_assists += 1;
        }
    }

    let mut p_yellow: HashMap<Id, u16> = HashMap::new();
    let mut p_red: HashMap<Id, u16> = HashMap::new();
    let mut side_yellow: u16 = 0;
    let mut side_red: u16 = 0;
    for ev in &r.events {
        if usize::from(ev.1) != side_idx {
            continue;
        }
        match ev.2 {
            ResultEvent::YELLOW => {
                *p_yellow.entry(ev.3).or_default() += 1;
                side_yellow += 1;
            }
            ResultEvent::RED => {
                *p_red.entry(ev.3).or_default() += 1;
                side_red += 1;
            }
            _ => {}
        }
    }

    let non_og_goals = u16::from(team_goals).saturating_sub(side_own_goals_for);
    let team_shots = u32::from(st.shots).max(u32::from(non_og_goals));
    let team_sot = u32::from(st.on_target).max(u32::from(non_og_goals)).min(team_shots);
    let team_xg = st.xg.max(0.0);
    let team_passes = u32::from(st.passes);
    let team_passes_comp = ((team_passes as f32 * st.pass_pct.clamp(0.0, 100.0) / 100.0).round() as u32).min(team_passes);
    let team_tackles = u32::from(st.tackles);
    let team_fouls = u32::from(st.fouls);
    let team_corners = u32::from(st.corners);

    let opp_shots = u32::from(opp_st.shots).max(u32::from(opp_goals));
    let opp_sot = u32::from(opp_st.on_target).max(u32::from(opp_goals)).min(opp_shots);
    let opp_xg = opp_st.xg.max(0.0);
    let team_saves = opp_sot.saturating_sub(u32::from(opp_goals));

    let mut side_supp = SideSupp::default();
    let mut side_players_seen: Vec<Id> = Vec::new();
    let mut side_pen_shots: u32 = u32::from(side_pens);
    let mut side_pen_xg: f32 = f32::from(side_pens) * 0.78;

    // ---- Path A: Exact full-engine telemetry (MatchDetail or compact TrackedMatch) ----
    if let Some(tel) = telemetry {
        let mut tplayers: Vec<crate::career::calendar::TrackedPlayer> = Vec::new();
        let mut total_pen_shots = 0u32;
        let mut total_pen_xg = 0.0f32;
        match tel {
            Telemetry::Detail(d, want_us) => {
                let mut dp_pen_shots: HashMap<Id, u8> = HashMap::new();
                let mut dp_pen_xg: HashMap<Id, f32> = HashMap::new();
                let mut dp_pen_goals: HashMap<Id, u8> = HashMap::new();
                for sh in &d.shots {
                    if sh.us == want_us && matches!(sh.phase, Phase::Penalty) {
                        *dp_pen_shots.entry(sh.player).or_default() += 1;
                        *dp_pen_xg.entry(sh.player).or_default() += sh.xg;
                        if sh.goal {
                            *dp_pen_goals.entry(sh.player).or_default() += 1;
                        }
                        total_pen_shots += 1;
                        total_pen_xg += sh.xg;
                    }
                }
                for dp in d.players.iter().filter(|dp| dp.us == want_us && dp.minutes > 0) {
                    let pos = if dp.pos.is_empty() {
                        255
                    } else {
                        let natural = world.player(dp.id).map(|p| p.position).unwrap_or(Position::CM);
                        let p = parse_pos_str(&dp.pos, natural);
                        Position::ALL.iter().position(|x| *x == p).map(|i| i as u8).unwrap_or(255)
                    };
                    tplayers.push(crate::career::calendar::TrackedPlayer {
                        id: dp.id,
                        team: side_idx as u8,
                        pos,
                        minutes: dp.minutes,
                        rating: dp.rating,
                        goals: dp.goals,
                        assists: dp.assists,
                        shots: dp.shots,
                        shots_on_target: dp.shots_on_target,
                        xg: dp.xg,
                        pen_shots: dp_pen_shots.get(&dp.id).copied().unwrap_or(0),
                        pen_goals: dp_pen_goals.get(&dp.id).copied().unwrap_or(0),
                        pen_xg: dp_pen_xg.get(&dp.id).copied().unwrap_or(0.0),
                        passes: dp.passes,
                        passes_completed: dp.passes_completed,
                        progressive: dp.progressive,
                        key_passes: dp.key_passes,
                        xa: dp.xa,
                        tackles: dp.tackles,
                        tackles_attempted: dp.tackles_attempted,
                        interceptions: dp.interceptions,
                        clearances: dp.clearances,
                        poss_won: dp.poss_won,
                        aerials_won: dp.aerials_won,
                        aerials_lost: dp.aerials_lost,
                        fouls: dp.fouls,
                        touches: dp.touches,
                        touches_in_box: dp.touches_in_box,
                        dribbles: dp.dribbles,
                        dribbles_attempted: dp.dribbles_attempted,
                        distance_m: dp.distance.round().clamp(0.0, 60000.0) as u16,
                        sprints: dp.sprints,
                        yellow: dp.yellow,
                        red: dp.red,
                    });
                }
            }
            Telemetry::Tracked(tm, want_team) => {
                for tp in tm.players.iter().filter(|tp| tp.team == want_team && tp.minutes > 0) {
                    total_pen_shots += u32::from(tp.pen_shots);
                    total_pen_xg += tp.pen_xg;
                    tplayers.push(tp.clone());
                }
            }
        }
        if !tplayers.is_empty() {
            if total_pen_shots > 0 {
                side_pen_shots = total_pen_shots;
                side_pen_xg = total_pen_xg;
            }

            // Determine GK minutes share on this side.
            let gk_entries: Vec<(Id, u16)> = tplayers
                .iter()
                .filter_map(|tp| {
                    let wp = world.player(tp.id);
                    let pos = Position::ALL.get(usize::from(tp.pos)).copied().unwrap_or_else(|| wp.map(|p| p.position).unwrap_or(Position::CM));
                    (pos == Position::GK).then_some((tp.id, tp.minutes))
                })
                .collect();
            let gk_mins_total: u32 = gk_entries.iter().map(|(_, m)| u32::from(*m)).sum();

            for tp in &tplayers {
                let wp = world.player(tp.id);
                let natural = wp.map(|p| p.position).unwrap_or(Position::CM);
                let pos = Position::ALL.get(usize::from(tp.pos)).copied().unwrap_or(natural);
                let mins = u32::from(tp.minutes);
                side_players_seen.push(tp.id);

                let goals = p_goals.get(&tp.id).copied().unwrap_or(u16::from(tp.goals));
                let pen_g = if tp.pen_goals > 0 {
                    u16::from(tp.pen_goals)
                } else {
                    p_pens.get(&tp.id).copied().unwrap_or(0)
                }
                .min(goals);
                let np_g = goals.saturating_sub(pen_g);
                let assists = p_assists.get(&tp.id).copied().unwrap_or(u16::from(tp.assists));

                let pen_sh = if tp.pen_shots > 0 { u32::from(tp.pen_shots) } else { u32::from(pen_g) };
                let shots = u32::from(tp.shots).max(u32::from(goals)).max(pen_sh);
                let np_shots = shots.saturating_sub(pen_sh);
                let raw_sot = if tp.shots_on_target > 0 || tp.shots == 0 {
                    u32::from(tp.shots_on_target)
                } else {
                    ((f32::from(tp.shots) * 0.36).round() as u32).max(u32::from(goals))
                };
                let sot = raw_sot.max(u32::from(goals)).min(shots);

                let pen_xg_p = if tp.pen_xg > 0.0 { tp.pen_xg } else { f32::from(pen_g) * 0.78 };
                let xg = tp.xg.max(pen_xg_p);
                let np_xg = (xg - pen_xg_p).max(0.0);

                let passes = u32::from(tp.passes);
                let passes_comp = u32::from(tp.passes_completed).min(passes);
                let key_p = u32::from(tp.key_passes).max(u32::from(assists));
                let xa = if tp.xa > 0.0 {
                    tp.xa
                } else {
                    f32::from(assists) * 0.24 + (key_p.saturating_sub(u32::from(assists))) as f32 * 0.09
                };
                let prog = u32::from(tp.progressive);

                let tkl = u32::from(tp.tackles);
                let tkl_att = u32::from(tp.tackles_attempted).max(tkl);
                let intr = u32::from(tp.interceptions);
                let clr = u32::from(tp.clearances);
                let pw = if tp.poss_won > 0 { u32::from(tp.poss_won) } else { tkl + intr };
                let aw = u32::from(tp.aerials_won);
                let al = u32::from(tp.aerials_lost);
                let fls = u32::from(tp.fouls);

                let drib = u32::from(tp.dribbles);
                let drib_att = u32::from(tp.dribbles_attempted).max(drib);
                let touches = u32::from(tp.touches).max(passes + shots);
                let tib = u32::from(tp.touches_in_box).min(touches);

                let acc = players.entry(tp.id).or_default();
                acc.apps += 1;
                if usize::from(tp.pos) < Position::ALL.len() {
                    acc.starts += 1;
                }
                acc.minutes += mins;
                acc.rating_sum += if tp.rating > 0.0 { tp.rating } else { 6.5 };
                acc.tracked_matches += 1;
                if let Some(cid) = club_id {
                    acc.last_club = Some(cid);
                }
                if let Some(nc) = nation_code {
                    acc.last_nation = Some(nc.to_string());
                }
                let pidx = Position::ALL.iter().position(|x| *x == pos).unwrap_or(5) as u8;
                *acc.pos_mins.entry(pidx).or_default() += mins;

                acc.goals += goals;
                acc.pen_goals += pen_g;
                acc.np_goals += np_g;
                acc.xg += xg;
                acc.np_xg += np_xg;
                acc.shots += shots;
                acc.np_shots += np_shots;
                acc.shots_on_target += sot;

                acc.passes += passes;
                acc.passes_completed += passes_comp;
                acc.progressive_passes += prog;
                acc.key_passes += key_p;
                acc.assists += assists;
                acc.xa += xa;

                acc.tackles += tkl;
                acc.tackles_attempted += tkl_att;
                acc.interceptions += intr;
                acc.clearances += clr;
                acc.poss_won += pw;
                acc.aerials_won += aw;
                acc.aerials_lost += al;
                acc.fouls += fls;
                acc.yellow += p_yellow.get(&tp.id).copied().unwrap_or(u16::from(tp.yellow));
                acc.red += p_red.get(&tp.id).copied().unwrap_or(u16::from(tp.red));

                acc.touches += touches;
                acc.touches_in_box += tib;
                acc.dribbles += drib;
                acc.dribbles_attempted += drib_att;
                acc.distance_km += f32::from(tp.distance_m) / 1000.0;
                acc.sprints += u32::from(tp.sprints);

                if opp_goals == 0 && mins >= 60 {
                    acc.clean_sheets += 1;
                }
                if pos == Position::GK && gk_mins_total > 0 {
                    acc.gk_minutes += mins;
                    let share = mins as f32 / gk_mins_total as f32;
                    let gc = (f32::from(opp_goals) * share).round() as u16;
                    let sf = ((opp_sot as f32 * share).round() as u32).max(u32::from(gc));
                    acc.goals_conceded += gc;
                    acc.shots_faced += sf;
                    acc.saves += sf.saturating_sub(u32::from(gc));
                    acc.xg_faced += opp_xg * share;
                }

                side_supp.progressive_passes += prog;
                side_supp.key_passes += key_p;
                side_supp.xa += xa;
                side_supp.tackles_attempted += tkl_att;
                side_supp.interceptions += intr;
                side_supp.clearances += clr;
                side_supp.poss_won += pw;
                side_supp.aerials_won += aw;
                side_supp.aerials_lost += al;
                side_supp.touches += touches;
                side_supp.touches_in_box += tib;
                side_supp.dribbles += drib;
                side_supp.dribbles_attempted += drib_att;
            }

            if let Some(t) = team_acc {
                record_team_match(
                    t,
                    team_goals,
                    opp_goals,
                    side_pens,
                    team_xg,
                    (team_xg - side_pen_xg).max(0.0),
                    team_shots,
                    team_shots.saturating_sub(side_pen_shots),
                    team_sot,
                    team_corners,
                    opp_xg,
                    opp_shots,
                    opp_sot,
                    st.possession,
                    team_passes,
                    team_passes_comp,
                    side_assists,
                    team_tackles,
                    team_fouls,
                    side_yellow,
                    side_red,
                    team_saves,
                    &side_supp,
                    &side_players_seen,
                );
            }
            return;
        }
    }

    // ---- Path B: FixtureResult + ResultStats deterministic conservation ----
    struct RowInfo<'a> {
        id: Id,
        pos: Position,
        started: bool,
        mins: u32,
        rating: f32,
        attrs: &'a Attributes,
        goals: u16,
        pen_goals: u16,
        np_goals: u16,
        assists: u16,
    }

    let default_attrs = Attributes::from_values(&vec![50u8; Attributes::NAMES.len()]);
    let mut rows: Vec<RowInfo> = Vec::with_capacity(16);
    for rp in &r.players {
        if usize::from(rp.team()) != side_idx || rp.minutes() == 0 {
            continue;
        }
        let wp = world.player(rp.id());
        let attrs = wp.map(|p| &p.attributes).unwrap_or(&default_attrs);
        let goals = p_goals.get(&rp.id()).copied().unwrap_or(0);
        let pen_g = p_pens.get(&rp.id()).copied().unwrap_or(0).min(goals);
        let assists = p_assists.get(&rp.id()).copied().unwrap_or(0);
        rows.push(RowInfo {
            id: rp.id(),
            pos: rp.position(),
            started: rp.started(),
            mins: u32::from(rp.minutes()),
            rating: if rp.rating() > 0.0 { rp.rating() } else { 6.5 },
            attrs,
            goals,
            pen_goals: pen_g,
            np_goals: goals.saturating_sub(pen_g),
            assists,
        });
    }

    if rows.is_empty() {
        // Legacy fixture without ResultPlayer records: still update TeamAcc cleanly.
        if let Some(t) = team_acc {
            record_team_match(
                t,
                team_goals,
                opp_goals,
                side_pens,
                team_xg,
                (team_xg - side_pen_xg).max(0.0),
                team_shots,
                team_shots.saturating_sub(side_pen_shots),
                team_sot,
                team_corners,
                opp_xg,
                opp_shots,
                opp_sot,
                st.possession,
                team_passes,
                team_passes_comp,
                side_assists,
                team_tackles,
                team_fouls,
                side_yellow,
                side_red,
                team_saves,
                &side_supp,
                &side_players_seen,
            );
        }
        return;
    }

    let n = rows.len();
    let total_player_goals: u32 = rows.iter().map(|x| u32::from(x.goals)).sum();
    let rem_shots = team_shots.saturating_sub(total_player_goals);
    let rem_sot = team_sot.saturating_sub(total_player_goals).min(rem_shots);

    // 1. Distribute non-goal shots & SoT deterministically by position + attacking attrs + minutes.
    let s_weights: Vec<f32> = rows
        .iter()
        .map(|x| {
            let min_f = x.mins as f32 / 90.0;
            let rating_f = (0.75 + (x.rating - 6.0).clamp(-1.5, 2.5) * 0.14).max(0.4);
            shot_weight(x.pos, x.attrs) * min_f * rating_f
        })
        .collect();
    let extra_shots = distribute_u32(rem_shots, &s_weights);
    let sot_weights: Vec<f32> = rows
        .iter()
        .enumerate()
        .map(|(i, x)| {
            if extra_shots[i] == 0 {
                0.0
            } else {
                extra_shots[i] as f32 * (0.55 + 0.90 * (0.55 * nz(x.attrs.finishing) + 0.45 * nz(x.attrs.composure)))
            }
        })
        .collect();
    let mut extra_sot = distribute_u32(rem_sot, &sot_weights);
    for i in 0..n {
        if extra_sot[i] > extra_shots[i] {
            extra_sot[i] = extra_shots[i];
        }
    }

    // 2. Distribute non-penalty xG across non-penalty shots (goals weighted higher than missed shots).
    let team_np_xg = (team_xg - side_pen_xg).max(0.0);
    let mut xg_weights = vec![0.0f32; n];
    for (i, x) in rows.iter().enumerate() {
        let np_sh = u32::from(x.np_goals) + extra_shots[i];
        if np_sh == 0 {
            continue;
        }
        let pos_q = match x.pos {
            Position::ST => 1.38,
            Position::LW | Position::RW => 1.10,
            Position::AM => 1.02,
            Position::CB => 1.05, // headers from corners/set pieces
            Position::CM => 0.78,
            Position::LB | Position::RB => 0.72,
            Position::DM => 0.62,
            Position::GK => 0.20,
        };
        let goal_w = f32::from(x.np_goals) * 2.25;
        let miss_w = extra_shots[i] as f32 * (0.65 + 0.55 * nz(x.attrs.off_ball));
        xg_weights[i] = (goal_w + miss_w) * pos_q;
    }
    let xg_w_sum: f32 = xg_weights.iter().sum();

    // 3. Distribute team passes & completed passes conserving team totals.
    let p_weights: Vec<f32> = rows.iter().map(|x| pass_weight(x.pos, x.attrs) * (x.mins as f32 / 90.0)).collect();
    let dist_passes = distribute_u32(team_passes, &p_weights);
    let comp_weights: Vec<f32> = rows
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let pct = (st.pass_pct + pass_acc_bias(x.pos, x.attrs)).clamp(42.0, 96.0);
            dist_passes[i] as f32 * pct
        })
        .collect();
    let mut dist_passes_comp = distribute_u32(team_passes_comp, &comp_weights);
    // Clamp individually so completed <= attempted.
    let mut overflow = 0u32;
    for i in 0..n {
        if dist_passes_comp[i] > dist_passes[i] {
            overflow += dist_passes_comp[i] - dist_passes[i];
            dist_passes_comp[i] = dist_passes[i];
        }
    }
    if overflow > 0 {
        for i in 0..n {
            if overflow == 0 {
                break;
            }
            let room = dist_passes[i].saturating_sub(dist_passes_comp[i]);
            let add = room.min(overflow);
            dist_passes_comp[i] += add;
            overflow -= add;
        }
    }

    // 4. Distribute key passes (chances created) scaled by team shots (~75% of shots are assisted/created).
    let target_kp = ((team_shots as f32 * 0.74).round() as u32).max(u32::from(side_assists));
    let rem_kp = target_kp.saturating_sub(u32::from(side_assists));
    let kp_weights: Vec<f32> = rows
        .iter()
        .map(|x| {
            let base = match x.pos {
                Position::AM => 2.2,
                Position::LW | Position::RW => 1.85,
                Position::CM => 1.35,
                Position::LB | Position::RB => 1.15,
                Position::ST => 0.85,
                Position::DM => 0.75,
                Position::CB => 0.28,
                Position::GK => 0.06,
            };
            base * (x.mins as f32 / 90.0) * (0.45 + 1.15 * (0.45 * nz(x.attrs.vision) + 0.30 * nz(x.attrs.passing) + 0.25 * nz(x.attrs.crossing)))
        })
        .collect();
    let extra_kp = distribute_u32(rem_kp, &kp_weights);

    // 5. Distribute team tackles & fouls conserving team totals.
    let tkl_weights: Vec<f32> = rows.iter().map(|x| tackle_weight(x.pos, x.attrs) * (x.mins as f32 / 90.0)).collect();
    let dist_tackles = distribute_u32(team_tackles, &tkl_weights);
    let fl_weights: Vec<f32> = rows.iter().map(|x| foul_weight(x.pos, x.attrs) * (x.mins as f32 / 90.0)).collect();
    let dist_fouls = distribute_u32(team_fouls, &fl_weights);

    // 6. GK minutes pool for exact goals conceded / saves / xG faced.
    let gk_mins_total: u32 = rows.iter().filter(|x| x.pos == Position::GK).map(|x| x.mins).sum();

    // Defensive workload multiplier based on opponent activity.
    let def_load = ((100.0 - st.possession.clamp(25.0, 75.0)) / 50.0).clamp(0.6, 1.5);
    let att_load = (st.possession.clamp(25.0, 75.0) / 50.0).clamp(0.6, 1.5);

    for (i, x) in rows.iter().enumerate() {
        side_players_seen.push(x.id);
        let min_f = x.mins as f32 / 90.0;

        let pen_sh = u32::from(x.pen_goals);
        let shots = u32::from(x.goals) + extra_shots[i];
        let np_shots = shots.saturating_sub(pen_sh);
        let sot = (u32::from(x.goals) + extra_sot[i]).min(shots);

        let pen_xg_p = f32::from(x.pen_goals) * 0.78;
        let np_xg_p = if xg_w_sum > 1e-6 { team_np_xg * (xg_weights[i] / xg_w_sum) } else { 0.0 };
        let xg_p = pen_xg_p + np_xg_p;

        let passes = dist_passes[i];
        let passes_comp = dist_passes_comp[i];
        let kp = u32::from(x.assists) + extra_kp[i];
        let xa = if target_kp > 0 {
            let share = (f32::from(x.assists) * 1.9 + extra_kp[i] as f32 * 0.85)
                / (f32::from(side_assists) * 1.9 + rem_kp as f32 * 0.85).max(1.0);
            (team_np_xg * 0.82 * share).max(0.0)
        } else {
            0.0
        };
        let prog_ratio = match x.pos {
            Position::AM | Position::CM => 0.145,
            Position::DM | Position::LB | Position::RB => 0.125,
            Position::LW | Position::RW => 0.115,
            Position::CB => 0.095,
            Position::ST => 0.085,
            Position::GK => 0.070,
        };
        let prog = (passes_comp as f32 * prog_ratio * (0.65 + 0.75 * (0.55 * nz(x.attrs.vision) + 0.45 * nz(x.attrs.passing)))).round() as u32;

        let tkl = dist_tackles[i];
        let tkl_rate = (0.52 + 0.30 * (0.55 * nz(x.attrs.tackling) + 0.25 * nz(x.attrs.anticipation) + 0.20 * nz(x.attrs.decisions))).clamp(0.45, 0.86);
        let tkl_att = if tkl > 0 { ((tkl as f32 / tkl_rate).round() as u32).max(tkl) } else { 0 };

        let int_base = match x.pos {
            Position::DM => 1.7,
            Position::CB => 1.5,
            Position::LB | Position::RB => 1.35,
            Position::CM => 1.15,
            Position::LW | Position::RW | Position::AM => 0.55,
            Position::ST => 0.28,
            Position::GK => 0.15,
        };
        let intr = (int_base * min_f * def_load * (0.50 + 1.0 * (0.50 * nz(x.attrs.anticipation) + 0.50 * nz(x.attrs.positioning)))).round() as u32;

        let clr_base = match x.pos {
            Position::CB => 4.2,
            Position::LB | Position::RB => 2.1,
            Position::DM => 1.6,
            Position::GK => 0.8,
            Position::CM => 0.85,
            Position::ST => 0.45,
            Position::LW | Position::RW | Position::AM => 0.35,
        };
        let clr = (clr_base * min_f * def_load * (0.55 + 0.90 * (0.45 * nz(x.attrs.heading) + 0.35 * nz(x.attrs.positioning) + 0.20 * nz(x.attrs.bravery)))).round() as u32;

        let pw_base = match x.pos {
            Position::DM | Position::CM => 4.2,
            Position::CB | Position::LB | Position::RB => 3.5,
            Position::AM | Position::LW | Position::RW => 2.2,
            Position::ST => 1.2,
            Position::GK => 1.4,
        };
        let pw = tkl + intr + (pw_base * min_f * (0.60 + 0.80 * (0.50 * nz(x.attrs.work_rate) + 0.50 * nz(x.attrs.anticipation)))).round() as u32;

        let aer_base = match x.pos {
            Position::CB => 4.6,
            Position::ST => 4.2,
            Position::DM => 2.8,
            Position::LB | Position::RB | Position::CM => 2.1,
            Position::LW | Position::RW | Position::AM => 1.2,
            Position::GK => 0.6,
        };
        let aer_tot = (aer_base * min_f * (0.60 + 0.80 * (0.45 * nz(x.attrs.jumping) + 0.35 * nz(x.attrs.strength) + 0.20 * nz(x.attrs.bravery)))).round() as u32;
        let aer_rate = (0.34 + 0.44 * (0.40 * nz(x.attrs.jumping) + 0.35 * nz(x.attrs.heading) + 0.25 * nz(x.attrs.strength))).clamp(0.25, 0.82);
        let aw = ((aer_tot as f32 * aer_rate).round() as u32).min(aer_tot);
        let al = aer_tot.saturating_sub(aw);

        let fls = dist_fouls[i];

        let drib_base = match x.pos {
            Position::LW | Position::RW => 3.6,
            Position::AM => 2.8,
            Position::ST => 2.0,
            Position::LB | Position::RB => 1.9,
            Position::CM => 1.6,
            Position::DM => 1.0,
            Position::CB => 0.5,
            Position::GK => 0.05,
        };
        let drib_att = (drib_base * min_f * att_load * (0.45 + 1.15 * (0.45 * nz(x.attrs.dribbling) + 0.30 * nz(x.attrs.flair) + 0.25 * nz(x.attrs.agility)))).round() as u32;
        let drib_rate = (0.36 + 0.40 * (0.45 * nz(x.attrs.dribbling) + 0.30 * nz(x.attrs.balance) + 0.25 * nz(x.attrs.technique))).clamp(0.25, 0.82);
        let drib = ((drib_att as f32 * drib_rate).round() as u32).min(drib_att);

        let touches = (passes + shots + tkl + intr + clr + drib_att + ((6.0 * min_f).round() as u32)).max(passes + shots);
        let tib_base = match x.pos {
            Position::ST => 5.4,
            Position::LW | Position::RW => 4.2,
            Position::AM => 3.0,
            Position::CM => 1.4,
            Position::LB | Position::RB => 1.1,
            Position::CB => 0.7,
            Position::DM => 0.5,
            Position::GK => 0.0,
        };
        let tib = ((tib_base * min_f * att_load * (0.55 + 0.90 * nz(x.attrs.off_ball)) + shots as f32 * 0.75).round() as u32).min(touches);

        let dist_base = match x.pos {
            Position::CM | Position::DM => 11.4,
            Position::LB | Position::RB | Position::AM => 10.9,
            Position::LW | Position::RW => 10.5,
            Position::ST => 9.9,
            Position::CB => 9.6,
            Position::GK => 4.6,
        };
        let dist_km = dist_base * min_f * (0.86 + 0.28 * (0.55 * nz(x.attrs.stamina) + 0.45 * nz(x.attrs.work_rate)));
        let spr_base = match x.pos {
            Position::LW | Position::RW => 21.0,
            Position::LB | Position::RB => 18.0,
            Position::ST | Position::AM => 16.5,
            Position::CM => 14.5,
            Position::DM => 12.5,
            Position::CB => 10.0,
            Position::GK => 2.0,
        };
        let sprints = (spr_base * min_f * (0.62 + 0.76 * (0.45 * nz(x.attrs.pace) + 0.35 * nz(x.attrs.acceleration) + 0.20 * nz(x.attrs.work_rate)))).round() as u32;

        let acc = players.entry(x.id).or_default();
        acc.apps += 1;
        if x.started {
            acc.starts += 1;
        }
        acc.minutes += x.mins;
        acc.rating_sum += x.rating;
        if let Some(cid) = club_id {
            acc.last_club = Some(cid);
        }
        if let Some(nc) = nation_code {
            acc.last_nation = Some(nc.to_string());
        }
        let pidx = Position::ALL.iter().position(|p| *p == x.pos).unwrap_or(5) as u8;
        *acc.pos_mins.entry(pidx).or_default() += x.mins;

        acc.goals += x.goals;
        acc.pen_goals += x.pen_goals;
        acc.np_goals += x.np_goals;
        acc.xg += xg_p;
        acc.np_xg += np_xg_p;
        acc.shots += shots;
        acc.np_shots += np_shots;
        acc.shots_on_target += sot;

        acc.passes += passes;
        acc.passes_completed += passes_comp;
        acc.progressive_passes += prog;
        acc.key_passes += kp;
        acc.assists += x.assists;
        acc.xa += xa;

        acc.tackles += tkl;
        acc.tackles_attempted += tkl_att;
        acc.interceptions += intr;
        acc.clearances += clr;
        acc.poss_won += pw;
        acc.aerials_won += aw;
        acc.aerials_lost += al;
        acc.fouls += fls;
        acc.yellow += p_yellow.get(&x.id).copied().unwrap_or(0);
        acc.red += p_red.get(&x.id).copied().unwrap_or(0);

        acc.touches += touches;
        acc.touches_in_box += tib;
        acc.dribbles += drib;
        acc.dribbles_attempted += drib_att;
        acc.distance_km += dist_km;
        acc.sprints += sprints;

        if opp_goals == 0 && x.mins >= 60 {
            acc.clean_sheets += 1;
        }
        if x.pos == Position::GK && gk_mins_total > 0 {
            acc.gk_minutes += x.mins;
            let share = x.mins as f32 / gk_mins_total as f32;
            let gc = (f32::from(opp_goals) * share).round() as u16;
            let sf = ((opp_sot as f32 * share).round() as u32).max(u32::from(gc));
            acc.goals_conceded += gc;
            acc.shots_faced += sf;
            acc.saves += sf.saturating_sub(u32::from(gc));
            acc.xg_faced += opp_xg * share;
        }

        side_supp.progressive_passes += prog;
        side_supp.key_passes += kp;
        side_supp.xa += xa;
        side_supp.tackles_attempted += tkl_att;
        side_supp.interceptions += intr;
        side_supp.clearances += clr;
        side_supp.poss_won += pw;
        side_supp.aerials_won += aw;
        side_supp.aerials_lost += al;
        side_supp.touches += touches;
        side_supp.touches_in_box += tib;
        side_supp.dribbles += drib;
        side_supp.dribbles_attempted += drib_att;
    }

    if let Some(t) = team_acc {
        record_team_match(
            t,
            team_goals,
            opp_goals,
            side_pens,
            team_xg,
            team_np_xg,
            team_shots,
            team_shots.saturating_sub(side_pen_shots),
            team_sot,
            team_corners,
            opp_xg,
            opp_shots,
            opp_sot,
            st.possession,
            team_passes,
            team_passes_comp,
            side_assists,
            team_tackles,
            team_fouls,
            side_yellow,
            side_red,
            team_saves,
            &side_supp,
            &side_players_seen,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn record_team_match(
    t: &mut TeamAcc,
    gf: u8,
    ga: u8,
    pens: u16,
    xg: f32,
    np_xg: f32,
    shots: u32,
    np_shots: u32,
    sot: u32,
    corners: u32,
    xga: f32,
    shots_against: u32,
    sot_against: u32,
    possession: f32,
    passes: u32,
    passes_comp: u32,
    assists: u16,
    tackles: u32,
    fouls: u32,
    yellow: u16,
    red: u16,
    saves: u32,
    supp: &SideSupp,
    seen: &[Id],
) {
    t.played += 1;
    t.minutes += 90;
    match gf.cmp(&ga) {
        std::cmp::Ordering::Greater => t.won += 1,
        std::cmp::Ordering::Equal => t.drawn += 1,
        std::cmp::Ordering::Less => t.lost += 1,
    }
    for &pid in seen {
        t.players_seen.insert(pid);
    }

    let g = u16::from(gf);
    let p = pens.min(g);
    t.goals += g;
    t.pen_goals += p;
    t.np_goals += g.saturating_sub(p);
    t.xg += xg;
    t.np_xg += np_xg;
    t.shots += shots;
    t.np_shots += np_shots;
    t.shots_on_target += sot;
    t.corners += corners;
    t.goals_against += u16::from(ga);
    t.xga += xga;
    t.shots_against += shots_against;
    t.sot_against += sot_against;

    if possession > 0.0 {
        t.possession_sum += possession;
        t.possession_n += 1;
    }
    t.passes += passes;
    t.passes_completed += passes_comp;
    t.progressive_passes += supp.progressive_passes;
    t.key_passes += supp.key_passes.max(u32::from(assists));
    t.assists += assists;
    t.xa += supp.xa;

    t.tackles += tackles;
    t.tackles_attempted += supp.tackles_attempted.max(tackles);
    t.interceptions += supp.interceptions;
    t.clearances += supp.clearances;
    t.poss_won += supp.poss_won;
    t.aerials_won += supp.aerials_won;
    t.aerials_lost += supp.aerials_lost;
    t.fouls += fouls;
    t.yellow += yellow;
    t.red += red;

    t.touches += supp.touches.max(passes + shots);
    t.touches_in_box += supp.touches_in_box;
    t.dribbles += supp.dribbles;
    t.dribbles_attempted += supp.dribbles_attempted.max(supp.dribbles);

    if ga == 0 {
        t.clean_sheets += 1;
    }
    t.shots_faced += sot_against;
    t.saves += saves;
    t.xg_faced += xga;
}

// ------------------------------------------------------------ Competitions catalog

fn build_choices(world: &World, career: &Career) -> Vec<CompChoice> {
    let own_nation = world.club_nation(career.club_id).to_string();
    let user_club = world.club(career.club_id);

    // Pre-count played fixtures per club competition id in a single pass.
    let mut club_played: HashMap<Id, u32> = HashMap::new();
    let mut club_user_in: HashSet<Id> = HashSet::new();
    let mut all_club_played = 0u32;
    let mut friendly_played = 0u32;
    let mut friendly_user = false;
    for f in &career.season.fixtures {
        let user_here = f.home == career.club_id || f.away == career.club_id;
        if f.kind == FixtureKind::Friendly {
            if f.result.is_some() {
                friendly_played += 1;
            }
            if user_here {
                friendly_user = true;
            }
        } else {
            if f.result.is_some() {
                *club_played.entry(f.competition_id).or_default() += 1;
                all_club_played += 1;
            }
            if user_here {
                club_user_in.insert(f.competition_id);
            }
        }
    }
    if let Some(uc) = user_club {
        club_user_in.insert(uc.competition_id);
    }

    // Pre-count international fixtures by edition key.
    let mut intl_played: HashMap<&str, u32> = HashMap::new();
    let mut intl_user_in: HashSet<&str> = HashSet::new();
    let mut all_intl_played = 0u32;
    let mut intl_friendly_played = 0u32;
    let user_nat = career.intl.user_nation.as_deref();
    for f in &career.intl.fixtures {
        let is_fr = f.edition.is_empty() || f.edition.contains("friendly");
        if f.result.is_some() {
            all_intl_played += 1;
            if is_fr {
                intl_friendly_played += 1;
            } else {
                *intl_played.entry(f.edition.as_str()).or_default() += 1;
            }
        }
        if let Some(un) = user_nat {
            if f.home == un || f.away == un {
                intl_user_in.insert(f.edition.as_str());
            }
        }
    }

    let mut out: Vec<CompChoice> = Vec::new();

    // 1. Overview scopes
    out.push(CompChoice {
        key: "all_club".into(),
        name: "All Club Competitions".into(),
        short_name: "All Club".into(),
        subtitle: "All domestic leagues, cups & continental club matches".into(),
        group: "overview".into(),
        kind: "all_club".into(),
        nation: String::new(),
        nation_name: "All Club".into(),
        tier: None,
        level: 0,
        user_in: true,
        matches_played: all_club_played,
        is_international: false,
    });
    out.push(CompChoice {
        key: "all_intl".into(),
        name: "All International Competitions".into(),
        short_name: "All International".into(),
        subtitle: "All national team tournaments, qualifiers & friendlies".into(),
        group: "overview".into(),
        kind: "all_intl".into(),
        nation: "INT".into(),
        nation_name: "International".into(),
        tier: None,
        level: 0,
        user_in: user_nat.is_some(),
        matches_played: all_intl_played,
        is_international: true,
    });

    // 2. Domestic Leagues, Domestic Cups, Continental Club Competitions
    let mut dom_leagues: Vec<CompChoice> = Vec::new();
    let mut dom_cups: Vec<CompChoice> = Vec::new();
    let mut cont_clubs: Vec<CompChoice> = Vec::new();

    for c in &world.competitions {
        if c.kind == CompetitionKind::International || c.nation == intl::setup::INTL {
            continue;
        }
        let nation_name = world.nation_name(&c.nation);
        let played = club_played.get(&c.id).copied().unwrap_or(0);
        let user_in = club_user_in.contains(&c.id);
        let short = if c.short_name.is_empty() { c.name.clone() } else { c.short_name.clone() };

        if c.is_continental() || c.is_continental_super() {
            let subtitle = match c.level {
                _ if crate::career::continents::format_of(&c.key).is_some() => format!("{} club competition", crate::career::continents::continent_word(&c.key)),
                1 => "Continental Club · Tier 1".into(),
                2 => "Continental Club · Tier 2".into(),
                3 => "Continental Club · Tier 3".into(),
                4 => "Continental Super Cup".into(),
                _ => "Continental Club Competition".into(),
            };
            cont_clubs.push(CompChoice {
                key: format!("comp:{}", c.id),
                name: c.name.clone(),
                short_name: short,
                subtitle,
                group: "continental".into(),
                kind: "continental".into(),
                nation: c.nation.clone(),
                nation_name,
                tier: None,
                level: if crate::career::continents::european(c) { c.level } else { 0 },
                user_in,
                matches_played: played,
                is_international: false,
            });
        } else if c.kind == CompetitionKind::League {
            dom_leagues.push(CompChoice {
                key: format!("comp:{}", c.id),
                name: c.name.clone(),
                short_name: short,
                subtitle: format!("{nation_name} · Tier {}", c.tier.unwrap_or(1)),
                group: "domestic_league".into(),
                kind: "league".into(),
                nation: c.nation.clone(),
                nation_name,
                tier: c.tier,
                level: 0,
                user_in,
                matches_played: played,
                is_international: false,
            });
        } else {
            dom_cups.push(CompChoice {
                key: format!("comp:{}", c.id),
                name: c.name.clone(),
                short_name: short,
                subtitle: format!("{nation_name} · Domestic Cup"),
                group: "domestic_cup".into(),
                kind: "cup".into(),
                nation: c.nation.clone(),
                nation_name,
                tier: c.tier,
                level: 0,
                user_in,
                matches_played: played,
                is_international: false,
            });
        }
    }

    dom_leagues.sort_by_key(|e| (!e.user_in, e.nation != own_nation, e.nation_name.clone(), e.tier.unwrap_or(99), e.name.clone()));
    dom_cups.sort_by_key(|e| (!e.user_in, e.nation != own_nation, e.nation_name.clone(), e.name.clone()));
    cont_clubs.sort_by_key(|e| (e.level, e.name.clone()));

    out.extend(dom_leagues);
    out.extend(dom_cups);
    out.extend(cont_clubs);

    // 3. International editions (newest first, deduplicated by key).
    let mut intl_editions: Vec<CompChoice> = Vec::new();
    let mut seen_ed = HashSet::new();
    for ed in career.intl.editions.iter().rev() {
        if !seen_ed.insert(ed.key.clone()) {
            continue;
        }
        let played = intl_played.get(ed.key.as_str()).copied().unwrap_or(0);
        let region = intl::crowns::region_label(&ed.comp);
        intl_editions.push(CompChoice {
            key: format!("intl:{}", ed.key),
            name: ed.name.clone(),
            short_name: ed.name.clone(),
            subtitle: if ed.comp.contains("_q") {
                format!("International Qualifying · {}", ed.year)
            } else {
                format!("International Tournament · {}", ed.year)
            },
            group: "international".into(),
            kind: "international".into(),
            nation: region.0.into(),
            nation_name: region.1.into(),
            tier: if ed.comp.contains("_q") { Some(2) } else { Some(1) },
            level: 0,
            user_in: intl_user_in.contains(ed.key.as_str()),
            matches_played: played,
            is_international: true,
        });
    }
    intl_editions.sort_by_key(|e| (e.matches_played == 0, e.tier.unwrap_or(9), e.name.clone()));
    out.extend(intl_editions);

    // 4. Friendlies
    out.push(CompChoice {
        key: "club_friendlies".into(),
        name: "Club Friendlies".into(),
        short_name: "Club Friendlies".into(),
        subtitle: "Pre-season exhibitions & testimonials".into(),
        group: "friendly".into(),
        kind: "friendly".into(),
        nation: String::new(),
        nation_name: "Club".into(),
        tier: None,
        level: 0,
        user_in: friendly_user,
        matches_played: friendly_played,
        is_international: false,
    });
    out.push(CompChoice {
        key: "intl_friendlies".into(),
        name: "International Friendlies".into(),
        short_name: "Intl Friendlies".into(),
        subtitle: "Senior national team friendly matches".into(),
        group: "friendly".into(),
        kind: "friendly".into(),
        nation: "INT".into(),
        nation_name: "International".into(),
        tier: None,
        level: 0,
        user_in: user_nat.is_some(),
        matches_played: intl_friendly_played,
        is_international: true,
    });

    out
}

// ------------------------------------------------------------ Finalization helpers

fn finalize_player(
    world: &World,
    career: &Career,
    pid: Id,
    acc: PlayerAcc,
    kit_cache: &mut HashMap<Id, KitBadge>,
) -> PlayerStatRow {
    let wp = world.player(pid);
    let name = career.player_name(world, pid);
    let age = wp.map(|p| world.age(&p.person).clamp(15, 55) as u8).unwrap_or(24);
    let natural = wp.map(|p| p.position).unwrap_or(Position::CM);
    let main_pos = acc
        .pos_mins
        .iter()
        .max_by_key(|(_, &m)| m)
        .map(|(&idx, _)| Position::ALL[usize::from(idx).min(9)])
        .unwrap_or(natural);

    let club_id = wp.and_then(|p| p.club_id).or(acc.last_club);
    let (club, club_code, kit) = match club_id.and_then(|cid| world.club(cid).map(|c| (cid, c))) {
        Some((cid, c)) => {
            let kb = kit_cache.entry(cid).or_insert_with(|| KitBadge::from(cview::kit(world, cid, false))).clone();
            (c.name.clone(), kb.code.clone(), Some(kb))
        }
        None => ("Free agent".into(), "FA".into(), None),
    };

    let nation = acc
        .last_nation
        .or_else(|| wp.map(|p| p.person.nationality.clone()))
        .unwrap_or_default();
    let nation_name = if nation.is_empty() {
        String::new()
    } else {
        intl::play::nation_name(world, &nation)
    };

    let avg_rating = if acc.apps > 0 { r2(acc.rating_sum / f32::from(acc.apps)) } else { 0.0 };

    PlayerStatRow {
        player_id: pid,
        name,
        position: pos_code(main_pos).into(),
        pos_group: pos_bucket(main_pos).into(),
        age,
        club_id,
        club,
        club_code,
        kit,
        nation,
        nation_name,
        is_user_club: club_id == Some(career.club_id),
        apps: acc.apps,
        starts: acc.starts,
        minutes: acc.minutes,
        avg_rating,
        tracked_matches: acc.tracked_matches,
        goals: acc.goals,
        pen_goals: acc.pen_goals,
        np_goals: acc.np_goals,
        xg: r2(acc.xg),
        np_xg: r2(acc.np_xg),
        shots: acc.shots.min(u32::from(u16::MAX)) as u16,
        np_shots: acc.np_shots.min(u32::from(u16::MAX)) as u16,
        shots_on_target: acc.shots_on_target.min(u32::from(u16::MAX)) as u16,
        passes: acc.passes,
        passes_completed: acc.passes_completed,
        progressive_passes: acc.progressive_passes.min(u32::from(u16::MAX)) as u16,
        key_passes: acc.key_passes.min(u32::from(u16::MAX)) as u16,
        assists: acc.assists,
        xa: r2(acc.xa),
        tackles: acc.tackles.min(u32::from(u16::MAX)) as u16,
        tackles_attempted: acc.tackles_attempted.min(u32::from(u16::MAX)) as u16,
        interceptions: acc.interceptions.min(u32::from(u16::MAX)) as u16,
        clearances: acc.clearances.min(u32::from(u16::MAX)) as u16,
        poss_won: acc.poss_won.min(u32::from(u16::MAX)) as u16,
        aerials_won: acc.aerials_won.min(u32::from(u16::MAX)) as u16,
        aerials_lost: acc.aerials_lost.min(u32::from(u16::MAX)) as u16,
        fouls: acc.fouls.min(u32::from(u16::MAX)) as u16,
        yellow: acc.yellow,
        red: acc.red,
        touches: acc.touches,
        touches_in_box: acc.touches_in_box.min(u32::from(u16::MAX)) as u16,
        dribbles: acc.dribbles.min(u32::from(u16::MAX)) as u16,
        dribbles_attempted: acc.dribbles_attempted.min(u32::from(u16::MAX)) as u16,
        distance_km: r1(acc.distance_km),
        sprints: acc.sprints.min(u32::from(u16::MAX)) as u16,
        clean_sheets: acc.clean_sheets,
        goals_conceded: acc.goals_conceded,
        shots_faced: acc.shots_faced.min(u32::from(u16::MAX)) as u16,
        saves: acc.saves.min(u32::from(u16::MAX)) as u16,
        xg_faced: r2(acc.xg_faced),
    }
}

fn finalize_club_team(world: &World, career: &Career, cid: Id, acc: TeamAcc) -> TeamStatRow {
    let kb = KitBadge::from(cview::kit(world, cid, false));
    let (name, nation, league_name) = match world.club(cid) {
        Some(c) => {
            let nat = world.club_nation(cid).to_string();
            let comp = world.competition(c.competition_id).map(|co| co.name.clone()).unwrap_or_default();
            (c.name.clone(), nat, comp)
        }
        None => (format!("Club #{cid}"), String::new(), String::new()),
    };
    let possession = if acc.possession_n > 0 { r1(acc.possession_sum / f32::from(acc.possession_n)) } else { 50.0 };

    TeamStatRow {
        club_id: Some(cid),
        code: kb.code.clone(),
        name,
        subtitle: league_name,
        nation,
        confed: String::new(),
        rank: None,
        kit: Some(kb),
        is_user: cid == career.club_id,
        players_count: acc.players_seen.len().min(usize::from(u16::MAX)) as u16,
        played: acc.played,
        won: acc.won,
        drawn: acc.drawn,
        lost: acc.lost,
        minutes: acc.minutes,
        goals: acc.goals,
        pen_goals: acc.pen_goals,
        np_goals: acc.np_goals,
        xg: r2(acc.xg),
        np_xg: r2(acc.np_xg),
        shots: acc.shots,
        np_shots: acc.np_shots,
        shots_on_target: acc.shots_on_target,
        corners: acc.corners,
        goals_against: acc.goals_against,
        xga: r2(acc.xga),
        shots_against: acc.shots_against,
        sot_against: acc.sot_against,
        possession,
        passes: acc.passes,
        passes_completed: acc.passes_completed,
        progressive_passes: acc.progressive_passes,
        key_passes: acc.key_passes,
        assists: acc.assists,
        xa: r2(acc.xa),
        tackles: acc.tackles,
        tackles_attempted: acc.tackles_attempted,
        interceptions: acc.interceptions,
        clearances: acc.clearances,
        poss_won: acc.poss_won,
        aerials_won: acc.aerials_won,
        aerials_lost: acc.aerials_lost,
        fouls: acc.fouls,
        yellow: acc.yellow,
        red: acc.red,
        touches: acc.touches,
        touches_in_box: acc.touches_in_box,
        dribbles: acc.dribbles,
        dribbles_attempted: acc.dribbles_attempted,
        clean_sheets: acc.clean_sheets,
        shots_faced: acc.shots_faced,
        saves: acc.saves,
        xg_faced: r2(acc.xg_faced),
    }
}

fn finalize_nation_team(world: &World, career: &Career, code: &str, acc: TeamAcc, rank_map: &HashMap<String, u16>) -> TeamStatRow {
    let name = intl::play::nation_name(world, code);
    let confed = intl::data::confed_of(code).to_string();
    let rank = rank_map.get(code).copied();
    let subtitle = match rank {
        Some(rk) if !confed.is_empty() => format!("{confed} · World #{rk}"),
        _ => confed.clone(),
    };
    let possession = if acc.possession_n > 0 { r1(acc.possession_sum / f32::from(acc.possession_n)) } else { 50.0 };

    TeamStatRow {
        club_id: None,
        code: code.to_string(),
        name,
        subtitle,
        nation: code.to_string(),
        confed,
        rank,
        kit: None,
        is_user: career.intl.user_nation.as_deref() == Some(code),
        players_count: acc.players_seen.len().min(usize::from(u16::MAX)) as u16,
        played: acc.played,
        won: acc.won,
        drawn: acc.drawn,
        lost: acc.lost,
        minutes: acc.minutes,
        goals: acc.goals,
        pen_goals: acc.pen_goals,
        np_goals: acc.np_goals,
        xg: r2(acc.xg),
        np_xg: r2(acc.np_xg),
        shots: acc.shots,
        np_shots: acc.np_shots,
        shots_on_target: acc.shots_on_target,
        corners: acc.corners,
        goals_against: acc.goals_against,
        xga: r2(acc.xga),
        shots_against: acc.shots_against,
        sot_against: acc.sot_against,
        possession,
        passes: acc.passes,
        passes_completed: acc.passes_completed,
        progressive_passes: acc.progressive_passes,
        key_passes: acc.key_passes,
        assists: acc.assists,
        xa: r2(acc.xa),
        tackles: acc.tackles,
        tackles_attempted: acc.tackles_attempted,
        interceptions: acc.interceptions,
        clearances: acc.clearances,
        poss_won: acc.poss_won,
        aerials_won: acc.aerials_won,
        aerials_lost: acc.aerials_lost,
        fouls: acc.fouls,
        yellow: acc.yellow,
        red: acc.red,
        touches: acc.touches,
        touches_in_box: acc.touches_in_box,
        dribbles: acc.dribbles,
        dribbles_attempted: acc.dribbles_attempted,
        clean_sheets: acc.clean_sheets,
        shots_faced: acc.shots_faced,
        saves: acc.saves,
        xg_faced: r2(acc.xg_faced),
    }
}

/// Aggregates players by nationality (when viewing Nations tab for a club competition)
/// or by club (when viewing Clubs tab for an international competition).
fn aggregate_players_into_groups(
    players: &[PlayerStatRow],
    world: &World,
    career: &Career,
    by_club: bool,
    rank_map: &HashMap<String, u16>,
) -> Vec<TeamStatRow> {
    #[derive(Default)]
    struct GroupAgg {
        club_id: Option<Id>,
        code: String,
        name: String,
        nation: String,
        kit: Option<KitBadge>,
        is_user: bool,
        players_count: u16,
        apps: u16,
        minutes: u32,
        goals: u16,
        pen_goals: u16,
        np_goals: u16,
        xg: f32,
        np_xg: f32,
        shots: u32,
        np_shots: u32,
        sot: u32,
        passes: u32,
        passes_comp: u32,
        prog: u32,
        kp: u32,
        assists: u16,
        xa: f32,
        tackles: u32,
        tkl_att: u32,
        intr: u32,
        clr: u32,
        pw: u32,
        aw: u32,
        al: u32,
        fouls: u32,
        yellow: u16,
        red: u16,
        touches: u32,
        tib: u32,
        drib: u32,
        drib_att: u32,
        cs: u16,
        gc: u16,
        sf: u32,
        saves: u32,
        xg_faced: f32,
    }

    let mut groups: HashMap<String, GroupAgg> = HashMap::new();
    for p in players {
        let key = if by_club {
            let Some(cid) = p.club_id else { continue };
            format!("c:{cid}")
        } else {
            if p.nation.is_empty() {
                continue;
            }
            p.nation.clone()
        };

        let g = groups.entry(key).or_insert_with(|| {
            if by_club {
                let cid = p.club_id.unwrap();
                GroupAgg {
                    club_id: Some(cid),
                    code: p.club_code.clone(),
                    name: p.club.clone(),
                    nation: world.club_nation(cid).to_string(),
                    kit: p.kit.clone(),
                    is_user: cid == career.club_id,
                    ..Default::default()
                }
            } else {
                GroupAgg {
                    club_id: None,
                    code: p.nation.clone(),
                    name: p.nation_name.clone(),
                    nation: p.nation.clone(),
                    kit: None,
                    is_user: career.intl.user_nation.as_deref() == Some(p.nation.as_str()),
                    ..Default::default()
                }
            }
        });

        g.players_count += 1;
        g.apps = g.apps.saturating_add(p.apps);
        g.minutes = g.minutes.saturating_add(p.minutes);
        g.goals = g.goals.saturating_add(p.goals);
        g.pen_goals = g.pen_goals.saturating_add(p.pen_goals);
        g.np_goals = g.np_goals.saturating_add(p.np_goals);
        g.xg += p.xg;
        g.np_xg += p.np_xg;
        g.shots += u32::from(p.shots);
        g.np_shots += u32::from(p.np_shots);
        g.sot += u32::from(p.shots_on_target);
        g.passes += p.passes;
        g.passes_comp += p.passes_completed;
        g.prog += u32::from(p.progressive_passes);
        g.kp += u32::from(p.key_passes);
        g.assists = g.assists.saturating_add(p.assists);
        g.xa += p.xa;
        g.tackles += u32::from(p.tackles);
        g.tkl_att += u32::from(p.tackles_attempted);
        g.intr += u32::from(p.interceptions);
        g.clr += u32::from(p.clearances);
        g.pw += u32::from(p.poss_won);
        g.aw += u32::from(p.aerials_won);
        g.al += u32::from(p.aerials_lost);
        g.fouls += u32::from(p.fouls);
        g.yellow = g.yellow.saturating_add(p.yellow);
        g.red = g.red.saturating_add(p.red);
        g.touches += p.touches;
        g.tib += u32::from(p.touches_in_box);
        g.drib += u32::from(p.dribbles);
        g.drib_att += u32::from(p.dribbles_attempted);
        if p.position == "GK" {
            g.cs = g.cs.saturating_add(p.clean_sheets);
            g.gc = g.gc.saturating_add(p.goals_conceded);
            g.sf += u32::from(p.shots_faced);
            g.saves += u32::from(p.saves);
            g.xg_faced += p.xg_faced;
        }
    }

    let mut out: Vec<TeamStatRow> = groups
        .into_values()
        .map(|g| {
            let confed = if by_club { String::new() } else { intl::data::confed_of(&g.code).to_string() };
            let rank = if by_club { None } else { rank_map.get(&g.code).copied() };
            let subtitle = if by_club {
                format!("{} {} called up", g.players_count, if g.players_count == 1 { "player" } else { "players" })
            } else {
                format!("{} {} · {}", g.players_count, if g.players_count == 1 { "player" } else { "players" }, confed)
            };
            TeamStatRow {
                club_id: g.club_id,
                code: g.code,
                name: g.name,
                subtitle,
                nation: g.nation,
                confed,
                rank,
                kit: g.kit,
                is_user: g.is_user,
                players_count: g.players_count,
                played: g.apps,
                won: 0,
                drawn: 0,
                lost: 0,
                minutes: g.minutes,
                goals: g.goals,
                pen_goals: g.pen_goals,
                np_goals: g.np_goals,
                xg: r2(g.xg),
                np_xg: r2(g.np_xg),
                shots: g.shots,
                np_shots: g.np_shots,
                shots_on_target: g.sot,
                corners: 0,
                goals_against: g.gc,
                xga: r2(g.xg_faced),
                shots_against: g.sf,
                sot_against: g.sf,
                possession: 0.0,
                passes: g.passes,
                passes_completed: g.passes_comp,
                progressive_passes: g.prog,
                key_passes: g.kp,
                assists: g.assists,
                xa: r2(g.xa),
                tackles: g.tackles,
                tackles_attempted: g.tkl_att,
                interceptions: g.intr,
                clearances: g.clr,
                poss_won: g.pw,
                aerials_won: g.aw,
                aerials_lost: g.al,
                fouls: g.fouls,
                yellow: g.yellow,
                red: g.red,
                touches: g.touches,
                touches_in_box: g.tib,
                dribbles: g.drib,
                dribbles_attempted: g.drib_att,
                clean_sheets: g.cs,
                shots_faced: g.sf,
                saves: g.saves,
                xg_faced: r2(g.xg_faced),
            }
        })
        .collect();
    out.sort_by(|a, b| b.xg.total_cmp(&a.xg).then(b.goals.cmp(&a.goals)).then(a.name.cmp(&b.name)));
    out
}

// ------------------------------------------------------------ Public builder

/// Builds the Opta-style Competition Analysis payload for `comp_key` and
/// optional `entity` ("players", "clubs", "nations", or `None` for all three).
pub fn build(world: &World, career: &Career, comp_key: Option<&str>, entity: Option<&str>) -> Result<CompetitionAnalysisView, String> {
    let competitions = build_choices(world, career);

    let default_key = world
        .club(career.club_id)
        .map(|c| format!("comp:{}", c.competition_id))
        .filter(|k| competitions.iter().any(|c| c.key == *k))
        .or_else(|| competitions.iter().find(|c| c.group == "domestic_league").map(|c| c.key.clone()))
        .unwrap_or_else(|| "all_club".into());

    let selected_key = comp_key
        .filter(|k| !k.is_empty() && competitions.iter().any(|c| c.key == *k))
        .map(String::from)
        .unwrap_or(default_key);

    let choice = competitions
        .iter()
        .find(|c| c.key == selected_key)
        .cloned()
        .ok_or_else(|| "No competitions available".to_string())?;

    let want_players = entity.is_none() || entity == Some("players");
    let want_clubs = entity.is_none() || entity == Some("clubs");
    let want_nations = entity.is_none() || entity == Some("nations");

    // World ranking lookup for nations.
    let rank_map: HashMap<String, u16> = career
        .intl
        .ranked()
        .into_iter()
        .enumerate()
        .map(|(i, code)| (code, (i + 1) as u16))
        .collect();

    let mut players_out: Vec<PlayerStatRow> = Vec::new();
    let mut clubs_out: Vec<TeamStatRow> = Vec::new();
    let mut nations_out: Vec<TeamStatRow> = Vec::new();
    let matches_played: u32;

    if choice.is_international {
        // ---- International competitions ----
        let edition_filter = selected_key.strip_prefix("intl:");
        let matching: Vec<&IntlFixture> = career
            .intl
            .fixtures
            .iter()
            .filter(|f| f.result.is_some())
            .filter(|f| match selected_key.as_str() {
                "all_intl" => true,
                "intl_friendlies" => f.edition.is_empty() || f.edition.contains("friendly"),
                _ => edition_filter.is_some_and(|ek| f.edition == ek),
            })
            .collect();
        matches_played = matching.len() as u32;

        let mut p_acc: HashMap<Id, PlayerAcc> = HashMap::new();
        let mut n_acc: HashMap<String, TeamAcc> = HashMap::new();
        let need_p = want_players || want_clubs;

        for f in &matching {
            let Some(r) = &f.result else { continue };
            let tracked = career.intl.tracked.get(&f.id);
            for (side_idx, code) in [(0usize, f.home.as_str()), (1usize, f.away.as_str())] {
                let tel = tracked.map(|tm| Telemetry::Tracked(tm, side_idx as u8));
                let t = if want_nations { Some(n_acc.entry(code.to_string()).or_default()) } else { None };
                if need_p || t.is_some() {
                    ingest_side(world, r, side_idx, None, Some(code), tel, &mut p_acc, t);
                }
            }
        }

        if need_p {
            let mut kit_cache: HashMap<Id, KitBadge> = HashMap::new();
            let mut built: Vec<PlayerStatRow> = p_acc
                .into_iter()
                .filter(|(_, a)| a.apps > 0)
                .map(|(pid, a)| finalize_player(world, career, pid, a, &mut kit_cache))
                .collect();
            built.sort_by(|a, b| b.xg.total_cmp(&a.xg).then(b.goals.cmp(&a.goals)).then(b.minutes.cmp(&a.minutes)).then(a.name.cmp(&b.name)));
            if want_clubs {
                clubs_out = aggregate_players_into_groups(&built, world, career, true, &rank_map);
            }
            if want_players {
                players_out = built;
            }
        }

        if want_nations {
            nations_out = n_acc
                .into_iter()
                .filter(|(_, a)| a.played > 0)
                .map(|(code, a)| finalize_nation_team(world, career, &code, a, &rank_map))
                .collect();
            nations_out.sort_by(|a, b| b.xg.total_cmp(&a.xg).then(b.goals.cmp(&a.goals)).then(a.name.cmp(&b.name)));
        }
    } else {
        // ---- Club competitions ----
        let comp_id_filter: Option<Id> = selected_key.strip_prefix("comp:").and_then(|s| s.parse::<Id>().ok());
        let matching: Vec<&Fixture> = career
            .season
            .fixtures
            .iter()
            .filter(|f| f.result.is_some())
            .filter(|f| match selected_key.as_str() {
                "all_club" => f.kind != FixtureKind::Friendly,
                "club_friendlies" => f.kind == FixtureKind::Friendly,
                _ => comp_id_filter.is_some_and(|cid| f.competition_id == cid && f.kind != FixtureKind::Friendly),
            })
            .collect();
        matches_played = matching.len() as u32;

        // Index full MatchDetail records by fixture_id for exact telemetry.
        let detail_map: HashMap<u32, (&MatchDetail, Id)> = career
            .statlab
            .matches
            .iter()
            .filter(|m| m.season == career.season.year)
            .filter_map(|m| m.detail.as_deref().map(|d| (m.fixture_id, (d, m.club_id))))
            .collect();

        let mut p_acc: HashMap<Id, PlayerAcc> = HashMap::new();
        let mut c_acc: HashMap<Id, TeamAcc> = HashMap::new();
        let need_p = want_players || want_nations;

        for f in &matching {
            let Some(r) = &f.result else { continue };
            let d_info = detail_map.get(&f.id).copied();
            let tracked = career.season.tracked.get(&f.id);
            for (side_idx, cid) in [(0usize, f.home), (1usize, f.away)] {
                let tel = d_info
                    .map(|(d, book_club)| Telemetry::Detail(d, book_club == cid))
                    .or_else(|| tracked.map(|tm| Telemetry::Tracked(tm, side_idx as u8)));
                let t = if want_clubs { Some(c_acc.entry(cid).or_default()) } else { None };
                if need_p || t.is_some() {
                    ingest_side(world, r, side_idx, Some(cid), None, tel, &mut p_acc, t);
                }
            }
        }

        if need_p {
            let mut kit_cache: HashMap<Id, KitBadge> = HashMap::new();
            let mut built: Vec<PlayerStatRow> = p_acc
                .into_iter()
                .filter(|(_, a)| a.apps > 0)
                .map(|(pid, a)| finalize_player(world, career, pid, a, &mut kit_cache))
                .collect();
            built.sort_by(|a, b| b.xg.total_cmp(&a.xg).then(b.goals.cmp(&a.goals)).then(b.minutes.cmp(&a.minutes)).then(a.name.cmp(&b.name)));
            if want_nations {
                nations_out = aggregate_players_into_groups(&built, world, career, false, &rank_map);
            }
            if want_players {
                players_out = built;
            }
        }

        if want_clubs {
            clubs_out = c_acc
                .into_iter()
                .filter(|(_, a)| a.played > 0)
                .map(|(cid, a)| finalize_club_team(world, career, cid, a))
                .collect();
            clubs_out.sort_by(|a, b| b.xg.total_cmp(&a.xg).then(b.goals.cmp(&a.goals)).then(a.name.cmp(&b.name)));
        }
    }

    Ok(CompetitionAnalysisView {
        season_label: season_label(career.season.year),
        selected_key,
        selected_name: choice.name,
        selected_subtitle: choice.subtitle,
        selected_kind: choice.kind,
        selected_nation: choice.nation,
        selected_level: choice.level,
        is_international: choice.is_international,
        clubs_mode: if choice.is_international { "club_representation".into() } else { "club_teams".into() },
        nations_mode: if choice.is_international { "national_teams".into() } else { "nationality_breakdown".into() },
        matches_played,
        user_club_id: career.club_id,
        user_nation: career.intl.user_nation.clone(),
        competitions,
        players: players_out,
        clubs: clubs_out,
        nations: nations_out,
    })
}
