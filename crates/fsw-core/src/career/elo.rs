//! Global match-by-match Club Elo rating and real-world club reputation drift.
//!
//! Every senior club in the world holds a live Elo rating (ClubElo scale,
//! roughly 1050–2100) updated after every competitive domestic and continental
//! fixture. Cross-nation continental matches also carry a small inter-league
//! calibration ripple (like ClubElo) so leagues stay accurately calibrated
//! relative to each other over multi-season saves.
//!
//! At season end, sustained Club Elo over-/under-performance and major trophies
//! gently nudge each club's static reputation in line with real-world stature.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::euro::Stage as EuroStage;
use super::{Career, Fixture, FixtureKind, SeasonRecord};
use crate::model::{CompetitionKind, Id, World};

/// Rating floor and ceiling.
const ELO_MIN: f32 = 750.0;
const ELO_MAX: f32 = 2400.0;
/// Standard home-field advantage in Elo points (neutral venues = 0).
const HOME_ADV: f32 = 65.0;
/// Seasons of top-25 Club Elo snapshots kept.
const KEEP_HISTORY: usize = 40;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubEloEntry {
    pub rating: f32,
    pub peak: f32,
    /// Rating on the 1st of the current month (for Δ Month display).
    #[serde(default)]
    pub month_start: f32,
    /// Global rank on the 1st of the current month (0 = not yet recorded).
    #[serde(default)]
    pub month_start_rank: u16,
    #[serde(default)]
    pub matches: u32,
    /// Rating at the start of the current season (for season gain & drift).
    #[serde(default)]
    pub season_start: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubEloBook {
    #[serde(default)]
    pub clubs: BTreeMap<Id, ClubEloEntry>,
    /// End-of-season top-25 Club Elo snapshots: `(season_year, vec[(club_id, rating)])`.
    #[serde(default)]
    pub history: Vec<(i32, Vec<(Id, f32)>)>,
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

/// Starting Elo for a club from its reputation, league strength, and nation coefficient.
pub fn seed_rating(world: &World, club_id: Id) -> f32 {
    let Some(c) = world.club(club_id) else {
        return 1300.0;
    };
    let league_rep = world
        .competition(c.competition_id)
        .map(|k| f32::from(k.record.reputation))
        .unwrap_or_else(|| f32::from(c.reputation));
    let nation_coeff = super::euro::nation_coefficient(world, &c.nation);
    let base = 1050.0 + f32::from(c.reputation) * 9.0;
    let league_adj = (league_rep - 60.0) * 2.4;
    let coeff_adj = (nation_coeff / 100.0).clamp(0.0, 1.0) * 40.0;
    round1((base + league_adj + coeff_adj).clamp(950.0, 2080.0))
}

/// Ensures every non-reserve club in `world` has an Elo entry and initial rank snapshot.
pub fn ensure(world: &World, career: &mut Career) {
    let mut added = false;
    for c in &world.clubs {
        if world.is_reserve_club(c.id) {
            continue;
        }
        career.club_elo.clubs.entry(c.id).or_insert_with(|| {
            added = true;
            let r = seed_rating(world, c.id);
            ClubEloEntry { rating: r, peak: r, month_start: r, month_start_rank: 0, matches: 0, season_start: r }
        });
    }
    if added || career.club_elo.clubs.values().all(|e| e.month_start_rank == 0) {
        stamp_ranks(world, career);
    }
}

fn stamp_ranks(world: &World, career: &mut Career) {
    let order = ranked(world, career);
    for (i, (cid, _)) in order.iter().enumerate() {
        if let Some(e) = career.club_elo.clubs.get_mut(cid) {
            e.month_start_rank = (i + 1).min(u16::MAX as usize) as u16;
            if e.month_start <= 0.0 {
                e.month_start = e.rating;
            }
            if e.season_start <= 0.0 {
                e.season_start = e.rating;
            }
        }
    }
}

/// Current Elo rating for a club (falls back to `seed_rating` for uninitialized saves).
pub fn rating(world: &World, career: &Career, club_id: Id) -> f32 {
    career.club_elo.clubs.get(&club_id).map(|e| e.rating).unwrap_or_else(|| seed_rating(world, club_id))
}

/// All senior (non-reserve) clubs ordered by global Club Elo, best first.
pub fn ranked(world: &World, career: &Career) -> Vec<(Id, f32)> {
    let mut list: Vec<(Id, f32, u8)> = world
        .clubs
        .iter()
        .filter(|c| !world.is_reserve_club(c.id))
        .map(|c| (c.id, rating(world, career, c.id), c.reputation))
        .collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));
    list.into_iter().map(|(id, r, _)| (id, r)).collect()
}

/// 1-based global Club Elo rank for `club_id`.
pub fn rank_of(world: &World, career: &Career, club_id: Id) -> Option<usize> {
    ranked(world, career).iter().position(|(id, _)| *id == club_id).map(|i| i + 1)
}

/// Competition K-factor reflecting match importance.
fn k_factor(world: &World, career: &Career, fixture: &Fixture) -> f32 {
    let comp = world.competition(fixture.competition_id);
    if let Some(c) = comp {
        if c.is_continental() {
            let euro = career.season.euro.iter().any(|e| e.competition_id == c.id);
            if euro {
                let stage = EuroStage::of_round(fixture.round);
                if stage.qualifying() {
                    return 20.0;
                }
                let knockout = stage > EuroStage::League;
                return match (c.level, knockout) {
                    (1, true) => 34.0,
                    (1, false) => 28.0,
                    (2, true) => 28.0,
                    (2, false) => 24.0,
                    (_, true) => 24.0,
                    (_, false) => 21.0,
                };
            }
            return if c.level <= 1 { 30.0 } else { 24.0 };
        }
        if c.is_continental_super() {
            return 24.0;
        }
        if c.kind == CompetitionKind::League {
            return match c.tier.unwrap_or(1) {
                1 => 20.0,
                2 => 17.0,
                _ => 15.0,
            };
        }
    }
    match fixture.kind {
        FixtureKind::League => 20.0,
        FixtureKind::Playoff => 22.0,
        FixtureKind::Cup => 18.0,
        FixtureKind::Friendly => 0.0,
    }
}

/// Margin-of-victory multiplier (standard damped Elo GD factor).
fn margin_mult(home_goals: u8, away_goals: u8) -> f32 {
    let gd = (i32::from(home_goals) - i32::from(away_goals)).abs();
    match gd {
        0 | 1 => 1.0,
        2 => 1.5,
        _ => ((11.0 + gd as f32) / 8.0).min(2.5),
    }
}

/// Updates both clubs' Elo after a single competitive fixture result.
pub fn on_result(world: &World, career: &mut Career, fixture: &Fixture, home_goals: u8, away_goals: u8, penalties: Option<(u8, u8)>) {
    if fixture.kind == FixtureKind::Friendly {
        return;
    }
    if world.is_reserve_club(fixture.home) || world.is_reserve_club(fixture.away) {
        return;
    }
    let k = k_factor(world, career, fixture);
    if k <= 0.0 {
        return;
    }
    // Lazily ensure both clubs exist in the Elo book.
    for cid in [fixture.home, fixture.away] {
        career.club_elo.clubs.entry(cid).or_insert_with(|| {
            let r = seed_rating(world, cid);
            ClubEloEntry { rating: r, peak: r, month_start: r, month_start_rank: 0, matches: 0, season_start: r }
        });
    }
    let rh = career.club_elo.clubs[&fixture.home].rating;
    let ra = career.club_elo.clubs[&fixture.away].rating;
    let home_adv = if fixture.neutral { 0.0 } else { HOME_ADV };
    let we = 1.0 / (1.0 + 10f32.powf(-(rh + home_adv - ra) / 400.0));
    let w = match (home_goals.cmp(&away_goals), penalties) {
        (std::cmp::Ordering::Greater, _) => 1.0,
        (std::cmp::Ordering::Less, _) => 0.0,
        (std::cmp::Ordering::Equal, Some((ph, pa))) if ph > pa => 0.65,
        (std::cmp::Ordering::Equal, Some((ph, pa))) if pa > ph => 0.35,
        _ => 0.5,
    };
    let g = margin_mult(home_goals, away_goals);
    let delta = k * g * (w - we);

    if let Some(h) = career.club_elo.clubs.get_mut(&fixture.home) {
        h.rating = round1((h.rating + delta).clamp(ELO_MIN, ELO_MAX));
        h.peak = h.peak.max(h.rating);
        h.matches = h.matches.saturating_add(1);
    }
    if let Some(a) = career.club_elo.clubs.get_mut(&fixture.away) {
        a.rating = round1((a.rating - delta).clamp(ELO_MIN, ELO_MAX));
        a.peak = a.peak.max(a.rating);
        a.matches = a.matches.saturating_add(1);
    }

    // Inter-league calibration ripple (ClubElo style) on cross-nation continental matches:
    // transfers a tiny share of the Elo exchange to the other top-flight clubs of each nation
    // so domestic leagues stay accurately calibrated against each other.
    let is_continental = world.competition(fixture.competition_id).is_some_and(|c| c.is_continental() || c.is_continental_super());
    if is_continental && delta.abs() >= 1.0 {
        let nh = world.club_nation(fixture.home);
        let na = world.club_nation(fixture.away);
        if !nh.is_empty() && !na.is_empty() && nh != na {
            let pool = delta * 0.15;
            for (nation, skip, sign) in [(nh, fixture.home, 1.0f32), (na, fixture.away, -1.0f32)] {
                let peers: Vec<Id> = world
                    .clubs
                    .iter()
                    .filter(|c| c.nation == nation && c.tier == 1 && c.id != skip && !world.is_reserve_club(c.id))
                    .map(|c| c.id)
                    .collect();
                if peers.is_empty() {
                    continue;
                }
                let share = (pool * sign / peers.len() as f32).clamp(-1.5, 1.5);
                if share.abs() < 0.05 {
                    continue;
                }
                for cid in peers {
                    if let Some(e) = career.club_elo.clubs.get_mut(&cid) {
                        e.rating = round1((e.rating + share).clamp(ELO_MIN, ELO_MAX));
                        e.peak = e.peak.max(e.rating);
                    }
                }
            }
        }
    }
}

/// Snapshots each club's rating and global rank on the 1st of the month.
pub fn monthly_snapshot(world: &World, career: &mut Career) {
    ensure(world, career);
    let order = ranked(world, career);
    for (i, (cid, _)) in order.iter().enumerate() {
        if let Some(e) = career.club_elo.clubs.get_mut(cid) {
            e.month_start = e.rating;
            e.month_start_rank = (i + 1).min(u16::MAX as usize) as u16;
        }
    }
}

/// Season-end archival and real-world club reputation drift:
/// - Major trophies (Supereuro League, Premieuro League, top-flight title, deep European runs)
///   build club stature gradually, just like real football.
/// - Sustained Club Elo divergence from reputation gently drifts reputation ±1 per season
///   so rising projects climb and fading giants slowly decline without knee-jerk swings.
pub fn season_end(world: &mut World, career: &mut Career, record: &SeasonRecord) {
    ensure(world, career);

    // 1. Archive top-25 Club Elo snapshot for this season.
    let order = ranked(world, career);
    let snap: Vec<(Id, f32)> = order.iter().take(25).copied().collect();
    career.club_elo.history.retain(|(y, _)| *y != record.year);
    career.club_elo.history.push((record.year, snap));
    if career.club_elo.history.len() > KEEP_HISTORY {
        let cut = career.club_elo.history.len() - KEEP_HISTORY;
        career.club_elo.history.drain(0..cut);
    }

    // 2. Gather major honours & deep European runs from this season.
    let mut euro_l1_winner: Option<Id> = None;
    let mut euro_l1_runner: Option<Id> = None;
    let mut euro_l1_semis: BTreeSet<Id> = BTreeSet::new();
    let mut euro_l2_winner: Option<Id> = None;
    let mut euro_l3_winner: Option<Id> = None;
    for cup in career.season.euro.iter().filter(|c| c.european()) {
        match cup.level {
            1 => {
                euro_l1_winner = cup.winner;
                euro_l1_runner = cup.runner_up;
                if let Some(sf) = cup.knockout.iter().find(|r| r.stage == EuroStage::Semi) {
                    euro_l1_semis.extend(sf.entrants.iter().copied());
                }
            }
            2 => euro_l2_winner = cup.winner,
            _ => euro_l3_winner = cup.winner,
        }
    }
    // Also support legacy continental cup winners in `record.cup_winners`.
    if euro_l1_winner.is_none() {
        euro_l1_winner = record
            .cup_winners
            .iter()
            .find(|(cid, _)| world.competition(*cid).is_some_and(|c| super::continents::european(c) && c.level == 1))
            .map(|(_, w)| *w);
    }
    if euro_l2_winner.is_none() {
        euro_l2_winner = record
            .cup_winners
            .iter()
            .find(|(cid, _)| world.competition(*cid).is_some_and(|c| super::continents::european(c) && c.level == 2))
            .map(|(_, w)| *w);
    }

    let top_champions: BTreeSet<Id> = record
        .champions
        .iter()
        .filter(|(cid, _)| world.competition(*cid).is_some_and(|c| c.kind == CompetitionKind::League && c.tier == Some(1)))
        .map(|(_, w)| *w)
        .collect();
    let promoted: BTreeSet<Id> = record.promoted.iter().copied().collect();
    let relegated: BTreeSet<Id> = record.relegated.iter().copied().collect();

    // 3. Real-world club reputation drift.
    // Precompute league reputation per club so implied-rep comparison is league-aware.
    let league_rep_of: BTreeMap<Id, f32> = world
        .clubs
        .iter()
        .map(|c| {
            let lr = world.competition(c.competition_id).map(|k| f32::from(k.record.reputation)).unwrap_or(f32::from(c.reputation));
            (c.id, lr)
        })
        .collect();
    let nation_coeff_of: BTreeMap<String, f32> = world.nations.iter().map(|n| (n.code.clone(), n.record.profile.coefficient)).collect();

    for c in world.clubs.iter_mut() {
        if c.tier == 0 {
            continue;
        }
        // Promotion/relegation already adjusts club reputation by ±3 in season_end.rs.
        let mut delta: i16 = 0;
        let won_major = euro_l1_winner == Some(c.id) || euro_l2_winner == Some(c.id) || top_champions.contains(&c.id);

        if euro_l1_winner == Some(c.id) {
            delta += if c.reputation < 93 { 2 } else { 1 };
        } else if euro_l1_runner == Some(c.id) && c.reputation < 95 {
            delta += 1;
        } else if euro_l1_semis.contains(&c.id) && c.reputation < 82 {
            delta += 1;
        }
        if euro_l2_winner == Some(c.id) && c.reputation < 91 {
            delta += 1;
        }
        if euro_l3_winner == Some(c.id) && c.reputation < 84 {
            delta += 1;
        }
        if top_champions.contains(&c.id) {
            let expected = career.clubs.get(&c.id).map(|cs| cs.expected_position).unwrap_or(1);
            if expected >= 5 && c.reputation < 92 {
                delta += 2; // Underdog title miracle
            } else if c.reputation < 95 {
                delta += 1;
            }
        }

        // Sustained Elo equilibrium nudge (only when not promoted/relegated this season).
        if !promoted.contains(&c.id) && !relegated.contains(&c.id) {
            if let Some(entry) = career.club_elo.clubs.get(&c.id) {
                if entry.matches >= 20 {
                    let lr = league_rep_of.get(&c.id).copied().unwrap_or(60.0);
                    let nc = nation_coeff_of.get(&c.nation).copied().unwrap_or(0.0);
                    let baseline = 1050.0 + f32::from(c.reputation) * 9.0 + (lr - 60.0) * 2.4 + (nc / 100.0).clamp(0.0, 1.0) * 40.0;
                    let gap = entry.rating - baseline;
                    let season_gain = entry.rating - entry.season_start;
                    if gap >= 45.0 && season_gain >= -5.0 && delta == 0 {
                        delta += 1;
                    } else if gap <= -55.0 && !won_major && season_gain <= 5.0 {
                        delta -= 1;
                    }
                }
            }
        }

        let clamped = delta.clamp(-1, 2);
        if clamped > 0 {
            c.reputation = c.reputation.saturating_add(clamped as u8).min(99);
        } else if clamped < 0 {
            c.reputation = c.reputation.saturating_sub((-clamped) as u8).max(5);
        }
    }

    // 4. Reset season_start for the upcoming season.
    for e in career.club_elo.clubs.values_mut() {
        e.season_start = e.rating;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{new_career, Seat};
    use crate::date::Date;
    use crate::{generate, Pack};

    #[test]
    fn club_elo_seeds_and_updates_on_results() {
        let pack = Pack::england();
        let mut world = generate(&pack, 7);
        let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
        let opp = world.clubs.iter().find(|c| c.tier == 1 && c.id != club).unwrap().id;
        let mut career = new_career(&mut world, club, Seat::club(true, true)).unwrap();
        ensure(&world, &mut career);
        let r_before = rating(&world, &career, club);
        let o_before = rating(&world, &career, opp);
        let comp = world.club(club).unwrap().competition_id;
        let fx = Fixture {
            id: 999,
            competition_id: comp,
            kind: FixtureKind::League,
            round: 1,
            round_name: "Matchday 1".into(),
            date: Date::new(2026, 8, 15),
            home: club,
            away: opp,
            neutral: false,
            knockout: false,
            result: None,
            leg: 0,
            venue: None,
            kickoff: 15 * 60,
            televised: false,
        };
        on_result(&world, &mut career, &fx, 3, 0, None);
        let r_after = rating(&world, &career, club);
        let o_after = rating(&world, &career, opp);
        assert!(r_after > r_before, "winner Elo should rise");
        assert!(o_after < o_before, "loser Elo should drop");
        assert!(((r_after - r_before) + (o_after - o_before)).abs() < 0.25, "domestic league Elo exchange is zero-sum");
    }

    #[test]
    fn friendlies_do_not_change_club_elo() {
        let pack = Pack::england();
        let mut world = generate(&pack, 11);
        let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
        let opp = world.clubs.iter().find(|c| c.tier == 1 && c.id != club).unwrap().id;
        let mut career = new_career(&mut world, club, Seat::club(true, true)).unwrap();
        ensure(&world, &mut career);
        let before = rating(&world, &career, club);
        let fx = Fixture {
            id: 1000,
            competition_id: 0,
            kind: FixtureKind::Friendly,
            round: 0,
            round_name: "Friendly".into(),
            date: Date::new(2026, 7, 20),
            home: club,
            away: opp,
            neutral: false,
            knockout: false,
            result: None,
            leg: 0,
            venue: None,
            kickoff: 15 * 60,
            televised: false,
        };
        on_result(&world, &mut career, &fx, 5, 0, None);
        assert_eq!(rating(&world, &career, club), before);
    }
}
