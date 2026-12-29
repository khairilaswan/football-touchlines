//! Global football awards:
//! - Annual **Ballon d'Or Gala** (early-September 30-man shortlist -> last
//!   Monday of October ceremony, covering the prior club season plus any
//!   summer Euro Crown / Globe Cup / Euro Nations Series Finals):
//!   Ballon d'Or (Top 30, 100-journalist jury vote), Kopa Trophy (U21),
//!   Yashin Trophy (GK), Gerd Müller Trophy (top scorer), Johan Cruyff Trophy
//!   (manager), Club of the Year, and FIFPRO World XI.
//! - **European Golden Shoe** (season-end + live race with UEFA 2.0/1.5/1.0
//!   association multipliers).
//! - **Continental & International Tournament Awards** (Supereuro / Premieuro /
//!   Segundoeuro League and Globe Cup / Euro Crown / Euro Nations Series MVP,
//!   Golden Boot, Golden Glove, Best Young Player, and Best XI).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::awards::{avg, line_of, AwardLine, Nominee, Pick, StatTable, KEEP_SEASONS, YOUNG_AGE};
use crate::career::elo;
use crate::career::continents;
use crate::career::euro::{self, Stage as EuroStage};
use crate::career::intl::comps::comp_of;
use crate::career::intl::crowns;
use crate::career::intl::setup::STAND_IN_BASE;
use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
use crate::career::news;
use crate::career::pages::{act, actions, card, cards, ccell, cell, note, pcell, row, select, table, toned, Block, Card, Row};
use crate::career::{ordinal, speed, Career, SeasonRecord, StatLine};
use crate::database::Fact;
use crate::date::Date;
use crate::model::{CompetitionKind, Id, Position, StaffRole, World};
use crate::rng::{hash_str, Rng};

/// Ballot points awarded by each journalist (real 2024+ Ballon d'Or scale).
const BALLOT_POINTS: [u32; 10] = [15, 12, 10, 8, 7, 5, 4, 3, 2, 1];
/// Number of journalists on the international voting jury.
const JURY_SIZE: usize = 100;

/// Early September shortlist date: first Monday of September of `year` (Sept 1–7).
pub fn shortlist_date(year: i32) -> Date {
    Date::new(year, 9, 1).next_weekday(0)
}

/// Last Monday of October of `year` (Oct 25–31), matching the real Ballon d'Or ceremony.
pub fn ceremony_date(year: i32) -> Date {
    let oct31 = Date::new(year, 10, 31);
    oct31.add_days(-i64::from(oct31.weekday()))
}

// ------------------------------------------------------------------ data

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShoeEntry {
    pub player: Id,
    pub name: String,
    pub club: Id,
    pub club_name: String,
    pub nation: String,
    pub competition: String,
    pub goals: u16,
    pub minutes: u32,
    pub multiplier: f32,
    pub points: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GoldenShoeRecord {
    /// Season starting year (e.g. 2026 for 2026–27).
    pub year: i32,
    pub entries: Vec<ShoeEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TournamentAwardRecord {
    pub key: String,
    pub year: i32,
    pub name: String,
    /// `"continental"` or `"international"`.
    pub scope: String,
    #[serde(default)]
    pub winner_team: String,
    #[serde(default)]
    pub awards: Vec<AwardLine>,
    #[serde(default)]
    pub team: Vec<Pick>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BallonVote {
    pub rank: u8,
    pub player: Id,
    pub name: String,
    pub club: Id,
    #[serde(default)]
    pub club_name: String,
    #[serde(default)]
    pub nation: String,
    #[serde(default)]
    pub position: String,
    pub points: u32,
    #[serde(default)]
    pub first_place_votes: u16,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GalaNominee {
    pub rank: u8,
    #[serde(default)]
    pub player: Option<Id>,
    #[serde(default)]
    pub staff: Option<Id>,
    #[serde(default)]
    pub club: Option<Id>,
    pub name: String,
    #[serde(default)]
    pub team: String,
    #[serde(default)]
    pub nation: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShortlistRecord {
    /// Ceremony year (e.g. 2027).
    pub year: i32,
    pub date: Date,
    pub nominees: Vec<BallonVote>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GalaRecord {
    /// Ceremony year (e.g. 2027, covering 2026–27 club season + summer 2027 internationals).
    pub year: i32,
    pub season_year: i32,
    pub date: Date,
    #[serde(default)]
    pub ballon_dor: Vec<BallonVote>,
    #[serde(default)]
    pub kopa: Vec<GalaNominee>,
    #[serde(default)]
    pub yashin: Vec<GalaNominee>,
    #[serde(default)]
    pub gerd_muller: Vec<GalaNominee>,
    #[serde(default)]
    pub johan_cruyff: Vec<GalaNominee>,
    #[serde(default)]
    pub club_of_year: Vec<GalaNominee>,
    #[serde(default)]
    pub world_xi: Vec<Pick>,
}

/// Snapshot of a finished club season kept until the autumn Ballon d'Or ceremony.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CycleSnapshot {
    pub season_year: i32,
    /// Per competition: `(mean_rating, std_rating)`.
    #[serde(default)]
    pub comp_baselines: BTreeMap<Id, (f32, f32)>,
    /// Clubs that reached each European cup milestone: `(level, stage_weight, club_id)`.
    #[serde(default)]
    pub euro_runs: Vec<(u8, u8, Id)>,
    /// Club Elo season gain for each club at rollover.
    #[serde(default)]
    pub elo_gains: BTreeMap<Id, f32>,
    /// Club expected positions in that season.
    #[serde(default)]
    pub expected_positions: BTreeMap<Id, u8>,
    /// Club managers at the end of that season: `club_id -> (staff_id, staff_name)`.
    #[serde(default)]
    pub managers: BTreeMap<Id, (Option<Id>, String)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GlobalAwards {
    #[serde(default)]
    pub galas: Vec<GalaRecord>,
    #[serde(default)]
    pub shortlist: Option<ShortlistRecord>,
    #[serde(default)]
    pub golden_shoes: Vec<GoldenShoeRecord>,
    #[serde(default)]
    pub tournaments: Vec<TournamentAwardRecord>,
    #[serde(default)]
    pub pending_cycle: Option<CycleSnapshot>,
    /// Last date a major gala event happened (shortlist or ceremony), for badge display.
    #[serde(default)]
    pub last_event_date: Option<Date>,
}

// ------------------------------------------------------------------ helpers

fn club_short(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.short_name.clone()).unwrap_or_default()
}

fn club_name(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.name.clone()).unwrap_or_default()
}

fn player_nation(world: &World, id: Id) -> String {
    world
        .player(id)
        .map(|p| p.person.identity.international_nation.clone().unwrap_or_else(|| p.person.nationality.clone()))
        .unwrap_or_default()
}

fn golden_shoe_multiplier(world: &World, nation: &str) -> f32 {
    let ranked = euro::ranking(world);
    if let Some(pos) = ranked.iter().position(|n| n == nation) {
        match pos + 1 {
            1..=5 => 2.0,
            6..=22 => 1.5,
            _ => 1.0,
        }
    } else {
        // Non-European top flights or single-nation packs: fall back to nation reputation.
        let rep = world.nations.iter().find(|n| n.code == nation).map(|n| n.record.reputation).unwrap_or(50);
        if rep >= 80 {
            2.0
        } else if rep >= 58 {
            1.5
        } else {
            1.0
        }
    }
}

fn comp_rating_stats(table: &StatTable) -> (f32, f32) {
    let vals: Vec<f32> = table.values().filter(|l| l.apps >= 5).map(avg).collect();
    if vals.is_empty() {
        return (6.75, 0.35);
    }
    let n = vals.len() as f32;
    let mean = vals.iter().sum::<f32>() / n;
    let var = vals.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n;
    (mean, var.sqrt().clamp(0.22, 0.75))
}

fn grant_gala_boost(career: &mut Career, player_id: Id, today: Date, cause: &str) {
    if career.pds.off {
        return;
    }
    let list = career.pds.players.entry(player_id).or_default();
    if !list.iter().any(|s| s.kind == crate::pds::Kind::ConfidenceBoost) {
        list.push(crate::career::pds::State {
            kind: crate::pds::Kind::ConfidenceBoost,
            stacks: 1,
            power: 1.0,
            from: today,
            until: Some(today.add_days(28)),
            matches: None,
            cause: cause.into(),
            known: true,
            with: None,
            by: None,
        });
    }
}

// ------------------------------------------------------------------ European Golden Shoe

/// Computes the European Golden Shoe table (top 10) from a season's league stats.
pub fn compute_golden_shoe(world: &World, career: &Career, year: i32) -> GoldenShoeRecord {
    let mut entries: Vec<ShoeEntry> = Vec::new();
    for (&comp_id, table) in &career.season.stats {
        let Some(comp) = world.competition(comp_id) else { continue };
        if comp.kind != CompetitionKind::League || comp.tier != Some(1) {
            continue;
        }
        let mult = golden_shoe_multiplier(world, &comp.nation);
        for (&pid, line) in table {
            if line.goals == 0 {
                continue;
            }
            let pts = (f32::from(line.goals) * mult * 10.0).round() / 10.0;
            entries.push(ShoeEntry {
                player: pid,
                name: career.player_name(world, pid),
                club: line.club_id,
                club_name: club_short(world, line.club_id),
                nation: player_nation(world, pid),
                competition: comp.short_name.clone(),
                goals: line.goals,
                minutes: line.minutes,
                multiplier: mult,
                points: pts,
            });
        }
    }
    entries.sort_by(|a, b| b.points.total_cmp(&a.points).then(b.goals.cmp(&a.goals)).then(a.minutes.cmp(&b.minutes)).then(a.player.cmp(&b.player)));
    entries.truncate(10);
    GoldenShoeRecord { year, entries }
}

// ------------------------------------------------------------------ Continental & Intl Tournament Awards

fn tournament_awards_from_table(
    world: &World,
    career: &Career,
    table: &StatTable,
    today: Date,
    mvp_title: &str,
    boot_title: &str,
    glove_title: &str,
    young_title: &str,
    min_apps_floor: u16,
    with_nation: bool,
) -> (Vec<AwardLine>, Vec<Pick>) {
    let most = table.values().map(|l| l.apps).max().unwrap_or(0);
    let min_apps = ((f32::from(most) * 0.45).ceil() as u16).max(min_apps_floor).min(most.max(1));
    let young = |id: Id| world.player(id).is_some_and(|p| p.person.birth_date.age_on(today) <= YOUNG_AGE());
    let keeper = |id: Id| world.player(id).is_some_and(|p| p.position == Position::GK);
    let mk_nom = |id: Id, l: &StatLine, detail: String| Nominee {
        player: Some(id),
        staff: None,
        name: career.player_name(world, id),
        club: l.club_id,
        nation: if with_nation { player_nation(world, id) } else { String::new() },
        detail,
    };

    // MVP / Golden Ball: average rating + modest goal/assist impact for regulars.
    let mvp_score = |l: &StatLine| avg(l) + 0.04 * f32::from(l.goals) + 0.025 * f32::from(l.assists) + 0.015 * f32::from(l.clean_sheets);
    let mut mvp_list: Vec<(Id, &StatLine, f32)> =
        table.iter().filter(|(_, l)| l.apps >= min_apps).map(|(&id, l)| (id, l, mvp_score(l))).collect();
    mvp_list.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));

    let mut young_list: Vec<(Id, &StatLine, f32)> =
        table.iter().filter(|(&id, l)| l.apps >= min_apps && young(id)).map(|(&id, l)| (id, l, mvp_score(l))).collect();
    young_list.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));

    let mut boot_list: Vec<(Id, &StatLine)> = table.iter().filter(|(_, l)| l.goals > 0).map(|(&id, l)| (id, l)).collect();
    boot_list.sort_by(|a, b| b.1.goals.cmp(&a.1.goals).then(b.1.assists.cmp(&a.1.assists)).then(a.1.minutes.cmp(&b.1.minutes)).then(a.0.cmp(&b.0)));

    let mut glove_list: Vec<(Id, &StatLine)> = table.iter().filter(|(&id, l)| keeper(id) && l.apps >= min_apps).map(|(&id, l)| (id, l)).collect();
    glove_list.sort_by(|a, b| b.1.clean_sheets.cmp(&a.1.clean_sheets).then(avg(b.1).total_cmp(&avg(a.1))).then(a.0.cmp(&b.0)));

    let mut awards = vec![
        AwardLine {
            title: mvp_title.into(),
            shortlist: mvp_list
                .into_iter()
                .take(3)
                .map(|(id, l, _)| mk_nom(id, l, format!("{:.2} avg ({}G {}A in {} apps)", avg(l), l.goals, l.assists, l.apps)))
                .collect(),
        },
        AwardLine {
            title: boot_title.into(),
            shortlist: boot_list
                .into_iter()
                .take(3)
                .map(|(id, l)| mk_nom(id, l, format!("{} goal{} ({}A, {} mins)", l.goals, if l.goals == 1 { "" } else { "s" }, l.assists, l.minutes)))
                .collect(),
        },
        AwardLine {
            title: glove_title.into(),
            shortlist: glove_list
                .into_iter()
                .take(3)
                .map(|(id, l)| mk_nom(id, l, format!("{} clean sheet{} ({:.2} avg)", l.clean_sheets, if l.clean_sheets == 1 { "" } else { "s" }, avg(l))))
                .collect(),
        },
        AwardLine {
            title: young_title.into(),
            shortlist: young_list
                .into_iter()
                .take(3)
                .map(|(id, l, _)| mk_nom(id, l, format!("{:.2} avg ({}G {}A in {} apps)", avg(l), l.goals, l.assists, l.apps)))
                .collect(),
        },
    ];
    awards.retain(|a| !a.shortlist.is_empty());

    // Team of the Tournament (1-4-3-3)
    let mut team = Vec::new();
    for (line, n) in [(0usize, 1usize), (1, 4), (2, 3), (3, 3)] {
        let mut v: Vec<(Id, &StatLine)> = table
            .iter()
            .filter(|(&id, l)| l.apps >= min_apps && world.player(id).is_some_and(|p| line_of(p.position) == line))
            .map(|(&id, l)| (id, l))
            .collect();
        v.sort_by(|a, b| mvp_score(b.1).total_cmp(&mvp_score(a.1)).then(a.0.cmp(&b.0)));
        for (id, l) in v.into_iter().take(n) {
            team.push(Pick {
                player: id,
                name: career.player_name(world, id),
                club: l.club_id,
                nation: if with_nation { player_nation(world, id) } else { String::new() },
                position: world.player(id).map(|p| format!("{:?}", p.position)).unwrap_or_default(),
                line: line as u8,
                detail: format!("{:.2} in {} games", avg(l), l.apps),
            });
        }
    }

    (awards, team)
}

/// Called when an international finals tournament (the Globe Cup, a
/// continental crown or the Euro Nations Series) finishes.
pub fn on_intl_tournament_finished(world: &World, career: &mut Career, edition_key: &str) {
    let Some(ed) = career.intl.edition(edition_key).cloned() else { return };
    if ed.comp != "ens" && !crowns::is_finals(edition_key) {
        return;
    }
    if career.extra.awards.global.tournaments.iter().any(|t| t.key == edition_key) {
        return;
    }
    // Aggregate player stats from this edition's fixtures (skipping stand-in players).
    let mut table: StatTable = BTreeMap::new();
    for f in career.intl.fixtures.iter().filter(|f| f.edition == edition_key) {
        let Some(r) = &f.result else { continue };
        let conceded = [r.away_goals, r.home_goals];
        let mut goal_counts: BTreeMap<Id, u16> = BTreeMap::new();
        let mut assist_counts: BTreeMap<Id, u16> = BTreeMap::new();
        for g in &r.goals {
            if !g.own_goal {
                *goal_counts.entry(g.player).or_default() += 1;
                if let Some(a) = g.assist {
                    *assist_counts.entry(a).or_default() += 1;
                }
            }
        }
        for line in &r.players {
            let pid = line.id();
            let mins = line.minutes();
            if mins == 0 || pid >= STAND_IN_BASE || world.player(pid).is_none() {
                continue;
            }
            let club = world.player(pid).and_then(|p| p.club_id).unwrap_or(0);
            let e = table.entry(pid).or_insert_with(|| StatLine { club_id: club, ..Default::default() });
            e.apps += 1;
            if line.started() {
                e.starts += 1;
            }
            e.minutes += u32::from(mins);
            e.goals += goal_counts.get(&pid).copied().unwrap_or(0);
            e.assists += assist_counts.get(&pid).copied().unwrap_or(0);
            e.rating_sum += line.rating();
            if line.started() && conceded[usize::from(line.team().min(1))] == 0 {
                e.clean_sheets += 1;
            }
        }
    }
    if table.is_empty() {
        return;
    }
    let min_apps = if ed.comp == "ens" { 3 } else { 3 };
    let (awards, team) = tournament_awards_from_table(
        world,
        career,
        &table,
        career.date,
        "Golden Ball",
        "Golden Boot",
        "Golden Glove",
        "Best Young Player",
        min_apps,
        true,
    );
    let winner_team = ed
        .winner
        .as_deref()
        .map(|c| crate::career::intl::play::nation_name(world, c))
        .unwrap_or_default();

    let rec = TournamentAwardRecord {
        key: edition_key.to_string(),
        year: ed.year,
        name: ed.name.clone(),
        scope: "international".into(),
        winner_team: winner_team.clone(),
        awards: awards.clone(),
        team,
    };

    // Publish news + mood boost for the Golden Ball winner.
    if let Some(gb) = awards.iter().find(|a| a.title == "Golden Ball").and_then(|a| a.winner()) {
        let nat = if gb.nation.is_empty() { String::new() } else { format!(" ({})", world.nation_name(&gb.nation)) };
        let boot_note = awards
            .iter()
            .find(|a| a.title == "Golden Boot")
            .and_then(|a| a.winner())
            .map(|b| format!(" Golden Boot: {} ({}).", b.name, b.detail))
            .unwrap_or_default();
        let clubs: Vec<Id> = (gb.club > 0).then_some(gb.club).into_iter().collect();
        let players: Vec<Id> = gb.player.into_iter().collect();
        news::award_story(
            career,
            format!("{} wins {} Golden Ball", gb.name, ed.name),
            format!("{}{nat} has been named Player of the Tournament at {} ({}).{boot_note}", gb.name, ed.name, gb.detail),
            clubs,
            players,
            if gb.club == career.club_id { 5 } else { 4 },
        );
        if let Some(pid) = gb.player {
            grant_gala_boost(career, pid, career.date, &format!("won {} Golden Ball", ed.name));
            if gb.club == career.club_id && career.seat.at_club() {
                career.message("International desk", &format!("{} Golden Ball!", ed.name), format!("{} has won the {} Golden Ball ({}).", gb.name, ed.name, gb.detail));
            }
        }
    }

    let list = &mut career.extra.awards.global.tournaments;
    list.push(rec);
    let keep = KEEP_SEASONS() * 6;
    if list.len() > keep {
        let cut = list.len() - keep;
        list.drain(0..cut);
    }
}

/// Runs at season rollover (before `season.stats` is cleared) for ALL managers:
/// records European Golden Shoe, continental cup awards, and the season snapshot
/// that feeds autumn's Ballon d'Or gala.
pub fn season_closed(world: &World, career: &mut Career, record: &SeasonRecord) {
    let year = record.year;
    let today = career.date;

    // 1. European Golden Shoe
    let shoe = compute_golden_shoe(world, career, year);
    if let Some(winner) = shoe.entries.first().cloned() {
        let season_label = format!("{}–{:02}", year, (year + 1) % 100);
        news::award_story(
            career,
            format!("{} wins the European Golden Shoe", winner.name),
            format!(
                "{} of {} claimed the {season_label} European Golden Shoe with {} league goals in {} ({:.1} pts, {:.1}× multiplier).",
                winner.name, winner.club_name, winner.goals, winner.competition, winner.points, winner.multiplier
            ),
            vec![winner.club],
            vec![winner.player],
            if winner.club == career.club_id { 5 } else { 4 },
        );
        grant_gala_boost(career, winner.player, today, "won the European Golden Shoe");
        if winner.club == career.club_id && career.seat.at_club() {
            career.message(
                "European Sports Media",
                "European Golden Shoe!",
                format!("{} has won the {season_label} European Golden Shoe with {} league goals ({:.1} points).", winner.name, winner.goals, winner.points),
            );
        }
        let shoes = &mut career.extra.awards.global.golden_shoes;
        shoes.retain(|s| s.year != year);
        shoes.push(shoe);
        if shoes.len() > KEEP_SEASONS() {
            let cut = shoes.len() - KEEP_SEASONS();
            shoes.drain(0..cut);
        }
    }

    // 2. Continental club competition awards (Supereuro, Premieuro, Segundoeuro)
    let euro_cups: Vec<(Id, u8, Option<Id>)> = career.season.euro.iter().filter(|c| c.level > 0).map(|c| (c.competition_id, c.level, c.winner)).collect();
    let season_label = format!("{}–{:02}", year, (year + 1) % 100);
    for (comp_id, level, winner) in euro_cups {
        let Some(stats) = career.season.stats.get(&comp_id).cloned() else { continue };
        if stats.is_empty() {
            continue;
        }
        let comp_name = world.competition(comp_id).map(|c| c.name.clone()).unwrap_or_default();
        let ours = world.competition(comp_id).is_none_or(|c| continents::european(c) || c.key == continents::WORLD);
        // Other continents' cups are kept by their own key.
        let key = match world.competition(comp_id).filter(|c| !continents::european(c)) {
            Some(c) => format!("euro:{}:{year}", c.key),
            None => format!("euro:{level}:{year}"),
        };
        let (awards, team) = tournament_awards_from_table(
            world,
            career,
            &stats,
            today,
            "Player of the Season",
            "Top Scorer",
            "Goalkeeper of the Season",
            "Young Player of the Season",
            4,
            false,
        );
        if awards.is_empty() {
            continue;
        }
        if level == 1 && ours {
            if let Some(p) = awards.iter().find(|a| a.title == "Player of the Season").and_then(|a| a.winner()) {
                news::award_story(
                    career,
                    format!("{} named {comp_name} Player of the Season", p.name),
                    format!("{} of {} has been voted the {season_label} {comp_name} Player of the Season ({}).", p.name, club_short(world, p.club), p.detail),
                    vec![p.club],
                    p.player.into_iter().collect(),
                    if p.club == career.club_id { 5 } else { 4 },
                );
                if let Some(pid) = p.player {
                    grant_gala_boost(career, pid, today, &format!("named {comp_name} Player of the Season"));
                }
            }
        }
        let rec = TournamentAwardRecord {
            key: key.clone(),
            year,
            name: format!("{comp_name} {season_label}"),
            scope: "continental".into(),
            winner_team: winner.map(|w| club_name(world, w)).unwrap_or_default(),
            awards,
            team,
        };
        let list = &mut career.extra.awards.global.tournaments;
        list.retain(|t| t.key != key);
        list.push(rec);
    }

    // 3. Capture CycleSnapshot for the upcoming autumn Ballon d'Or gala (year + 1).
    let mut comp_baselines = BTreeMap::new();
    for (&comp_id, table) in &career.season.stats {
        comp_baselines.insert(comp_id, comp_rating_stats(table));
    }
    let mut euro_runs = Vec::new();
    for cup in career.season.euro.iter().filter(|c| c.european() || c.region == "world") {
        if let Some(w) = cup.winner {
            euro_runs.push((cup.level, 4, w)); // Winner
        }
        if let Some(ru) = cup.runner_up {
            euro_runs.push((cup.level, 3, ru)); // Runner-up
        }
        if let Some(sf) = cup.knockout.iter().find(|r| r.stage == EuroStage::Semi) {
            for &c in &sf.entrants {
                euro_runs.push((cup.level, 2, c)); // Semi-final
            }
        }
        if let Some(qf) = cup.knockout.iter().find(|r| r.stage == EuroStage::Quarter) {
            for &c in &qf.entrants {
                euro_runs.push((cup.level, 1, c)); // Quarter-final
            }
        }
    }
    let mut elo_gains = BTreeMap::new();
    for (&cid, entry) in &career.club_elo.clubs {
        elo_gains.insert(cid, ((entry.rating - entry.season_start) * 10.0).round() / 10.0);
    }
    let mut expected_positions = BTreeMap::new();
    for (&cid, cs) in &career.clubs {
        if cs.expected_position > 0 {
            expected_positions.insert(cid, cs.expected_position);
        }
    }
    let mut managers: BTreeMap<Id, (Option<Id>, String)> = BTreeMap::new();
    for c in &world.clubs {
        if c.id == career.club_id && career.seat.manager && !career.sacked {
            let name = career.profile.name().unwrap_or_else(|| "You".into());
            managers.insert(c.id, (None, name));
        } else if let Some(m) = world.club_staff(c.id).find(|s| s.role == StaffRole::Manager) {
            managers.insert(c.id, (Some(m.id), m.person.full_name()));
        }
    }
    career.extra.awards.global.pending_cycle = Some(CycleSnapshot {
        season_year: year,
        comp_baselines,
        euro_runs,
        elo_gains,
        expected_positions,
        managers,
    });
}

// ------------------------------------------------------------------ Ballon d'Or Scoring & Jury Vote

#[derive(Clone)]
struct Candidate {
    player: Id,
    name: String,
    club: Id,
    club_name: String,
    nation: String,
    pos: Position,
    age: u32,
    minutes: u32,
    goals: u16,
    /// Four Ballon d'Or pillars for simulated jury voting:
    individual: f32,
    european: f32,
    international: f32,
    silverware: f32,
    /// Total scalar score (for sorting & live power rankings).
    total: f32,
    summary: String,
}

/// How much a continental championship outside Europe counts towards the
/// individual awards, against the Euro Crown's 1.
fn crown_weight(comp: &str) -> Option<f32> {
    match comp {
        "americas_crown" => Some(0.9),
        "africa_crown" => Some(0.7),
        "asia_crown" => Some(0.55),
        "north_crown" => Some(0.45),
        "oceania_crown" => Some(0.15),
        _ => None,
    }
}

/// The season (by the year it starts in) whose awards an international
/// tournament counts for: the one its last match falls in, a summer's
/// tournaments belonging to the season just played.
fn award_season(career: &Career, ed: &crate::career::intl::Edition) -> i32 {
    let last = career.intl.fixtures.iter().filter(|f| f.edition == ed.key).map(|f| f.date).max();
    last.map_or(ed.year - 1, |d| if d.month >= 9 { d.year } else { d.year - 1 })
}

/// Aggregates senior international performance in `[from, to]` for each real player.
fn intl_window_stats(world: &World, career: &Career, from: Date, to: Date) -> BTreeMap<Id, (StatLine, f32, Vec<String>)> {
    let mut out: BTreeMap<Id, (StatLine, f32, Vec<String>)> = BTreeMap::new();
    for f in &career.intl.fixtures {
        if f.date < from || f.date > to {
            continue;
        }
        let Some(r) = &f.result else { continue };
        let stage_mult = if f.edition.starts_with("globe_cup-") && !f.edition.starts_with("globe_po") {
            if f.knockout { 2.2 } else { 1.5 }
        } else if f.edition.starts_with("euro_crown-") {
            if f.knockout { 1.8 } else { 1.25 }
        } else if let Some(w) = crown_weight(comp_of(&f.edition)) {
            if f.knockout { 1.8 * w } else { 1.25 * w }
        } else if f.edition.starts_with("ens-") {
            if f.knockout { 0.85 } else { 0.45 }
        } else if f.weight >= 25 {
            0.4
        } else {
            0.15
        };
        let conceded = [r.away_goals, r.home_goals];
        let mut goal_counts: BTreeMap<Id, u16> = BTreeMap::new();
        let mut assist_counts: BTreeMap<Id, u16> = BTreeMap::new();
        for g in &r.goals {
            if !g.own_goal {
                *goal_counts.entry(g.player).or_default() += 1;
                if let Some(a) = g.assist {
                    *assist_counts.entry(a).or_default() += 1;
                }
            }
        }
        for line in &r.players {
            let pid = line.id();
            let mins = line.minutes();
            if mins == 0 || pid >= STAND_IN_BASE || world.player(pid).is_none() {
                continue;
            }
            let g = goal_counts.get(&pid).copied().unwrap_or(0);
            let a = assist_counts.get(&pid).copied().unwrap_or(0);
            let rating = line.rating();
            let e = out.entry(pid).or_default();
            e.0.apps += 1;
            if line.started() {
                e.0.starts += 1;
            }
            e.0.minutes += u32::from(mins);
            e.0.goals += g;
            e.0.assists += a;
            e.0.rating_sum += rating;
            let cs = u16::from(line.started() && conceded[usize::from(line.team().min(1))] == 0);
            e.0.clean_sheets += cs;
            let game_impact = ((rating - 6.5).max(-0.5) * 1.4 + f32::from(g) * 1.35 + f32::from(a) * 0.85 + f32::from(cs) * 0.4) * stage_mult;
            e.1 += game_impact;
        }
    }
    // Add international tournament silverware & Golden Ball bonuses.
    for ed in career.intl.editions.iter().filter(|e| e.done && !e.key.starts_with("globe_po") && award_season(career, e) == from.year) {
        let (win_b, ru_b, label) = match ed.comp.as_str() {
            "globe_cup" => (28.0f32, 14.0f32, format!("{} winner", ed.name)),
            "euro_crown" => (22.0, 11.0, format!("{} winner", ed.name)),
            "ens" => (6.0, 2.5, format!("{} winner", ed.name)),
            c => match crown_weight(c) {
                Some(w) => (22.0 * w, 11.0 * w, format!("{} winner", ed.name)),
                None => continue,
            },
        };
        // Identify players who actually played for the winning / runner-up nation in this edition.
        let mut played_ed: BTreeSet<(Id, String)> = BTreeSet::new();
        for f in career.intl.fixtures.iter().filter(|f| f.edition == ed.key && f.result.is_some()) {
            let r = f.result.as_ref().unwrap();
            for line in r.players.iter().filter(|l| l.minutes() > 0 && l.id() < STAND_IN_BASE) {
                let nat = if line.team() == 0 { &f.home } else { &f.away };
                played_ed.insert((line.id(), nat.clone()));
            }
        }
        for (pid, nat) in played_ed {
            if ed.winner.as_deref() == Some(nat.as_str()) {
                let e = out.entry(pid).or_default();
                e.1 += win_b;
                if !e.2.contains(&label) {
                    e.2.push(label.clone());
                }
            } else if ed.runner_up.as_deref() == Some(nat.as_str()) {
                let e = out.entry(pid).or_default();
                e.1 += ru_b;
            }
        }
    }
    out
}

/// Evaluates all Ballon d'Or candidates for a completed season `season_year` (ceremony in `season_year + 1`),
/// or for the live in-progress season (`live = true`).
fn evaluate_candidates(world: &World, career: &Career, season_year: i32, ref_date: Date, live: bool) -> Vec<Candidate> {
    let snapshot = if !live { career.extra.awards.global.pending_cycle.as_ref().filter(|s| s.season_year == season_year) } else { None };
    let record = if !live { career.history.iter().find(|h| h.year == season_year) } else { None };

    // Per-competition rating mean/std baselines.
    let baselines: BTreeMap<Id, (f32, f32)> = if let Some(snap) = snapshot {
        snap.comp_baselines.clone()
    } else if live {
        career.season.stats.iter().map(|(&cid, t)| (cid, comp_rating_stats(t))).collect()
    } else {
        BTreeMap::new()
    };

    // Build club trophy bonuses for this cycle.
    let mut club_trophy_pts: BTreeMap<Id, (f32, Vec<String>)> = BTreeMap::new();
    let add_club_honour = |map: &mut BTreeMap<Id, (f32, Vec<String>)>, cid: Id, pts: f32, tag: String| {
        let e = map.entry(cid).or_default();
        e.0 += pts;
        if !tag.is_empty() && !e.1.contains(&tag) {
            e.1.push(tag);
        }
    };

    if let Some(rec) = record {
        for &(comp_id, cid) in &rec.champions {
            if let Some(comp) = world.competition(comp_id) {
                if comp.kind == CompetitionKind::League && comp.tier == Some(1) {
                    let prestige = (f32::from(comp.record.reputation) / 100.0).powf(1.5);
                    add_club_honour(&mut club_trophy_pts, cid, 14.0 * prestige, format!("{} champion", comp.short_name));
                }
            }
        }
        for &(comp_id, cid) in &rec.cup_winners {
            if let Some(comp) = world.competition(comp_id) {
                if comp.is_continental() {
                    let pts = match comp.level {
                        1 => 24.0,
                        2 => 9.0,
                        _ => 4.5,
                    } * continents::weight(comp);
                    add_club_honour(&mut club_trophy_pts, cid, pts, format!("{} winner", comp.short_name));
                } else if comp.is_national_cup() {
                    let prestige = (f32::from(comp.record.reputation) / 100.0).powf(1.3);
                    add_club_honour(&mut club_trophy_pts, cid, 4.0 * prestige, String::new());
                }
            }
        }
    }
    if let Some(snap) = snapshot {
        for &(level, stage_w, cid) in &snap.euro_runs {
            if level == 1 {
                let extra = match stage_w {
                    3 => 11.0, // Finalist
                    2 => 5.5,  // Semi-finalist
                    1 => 2.5,  // Quarter-finalist
                    _ => 0.0,
                };
                if extra > 0.0 {
                    add_club_honour(&mut club_trophy_pts, cid, extra, String::new());
                }
            }
        }
    }

    // International cycle window: Jul 1 of `season_year` to Aug 31 of `season_year + 1`.
    let intl_from = Date::new(season_year, 7, 1);
    let intl_to = if live { ref_date } else { Date::new(season_year + 1, 8, 31) };
    let intl_map = intl_window_stats(world, career, intl_from, intl_to);

    // Gather club stats per player: `pid -> (primary_club, Vec<(comp_id, apps, minutes, goals, assists, clean_sheets, avg_rating)>)`.
    let mut per_player: BTreeMap<Id, (Id, Vec<(Id, u16, u32, u16, u16, u16, f32)>)> = BTreeMap::new();
    if live {
        for (&comp_id, table) in &career.season.stats {
            for (&pid, l) in table {
                if l.apps == 0 {
                    continue;
                }
                let e = per_player.entry(pid).or_insert_with(|| (l.club_id, Vec::new()));
                e.0 = l.club_id;
                e.1.push((comp_id, l.apps, l.minutes, l.goals, l.assists, l.clean_sheets, avg(l)));
            }
        }
    } else {
        for (&pid, seasons) in &career.player_history {
            let mut club_apps: BTreeMap<Id, u16> = BTreeMap::new();
            let mut lines = Vec::new();
            for s in seasons.iter().filter(|s| s.year == season_year) {
                *club_apps.entry(s.club_id).or_default() += s.apps;
                for c in &s.by_competition {
                    if c.apps > 0 {
                        lines.push((c.competition_id, c.apps, c.minutes, c.goals, c.assists, c.clean_sheets, c.average_rating.unwrap_or(6.7)));
                    }
                }
            }
            if !lines.is_empty() {
                let main_club = club_apps.into_iter().max_by_key(|x| x.1).map(|x| x.0).unwrap_or(0);
                per_player.insert(pid, (main_club, lines));
            }
        }
    }

    // Minimum games threshold: full cycle requires 15 apps (or 1100 mins); live scales with season progress.
    let min_apps = if live {
        let max_apps = per_player.values().map(|(_, v)| v.iter().map(|x| x.1).sum::<u16>()).max().unwrap_or(0);
        ((f32::from(max_apps) * 0.4).ceil() as u16).clamp(4, 15)
    } else {
        15
    };

    let mut out = Vec::new();
    for (pid, (club_id, lines)) in per_player {
        let Some(p) = world.player(pid) else { continue };
        let total_apps: u16 = lines.iter().map(|x| x.1).sum();
        let total_mins: u32 = lines.iter().map(|x| x.2).sum();
        if total_apps < min_apps && total_mins < u32::from(min_apps) * 70 {
            continue;
        }
        let total_goals: u16 = lines.iter().map(|x| x.3).sum();
        let total_assists: u16 = lines.iter().map(|x| x.4).sum();
        let total_cs: u16 = lines.iter().map(|x| x.5).sum();
        let weighted_rating_sum: f32 = lines.iter().map(|x| x.6 * f32::from(x.1)).sum();
        let overall_avg = weighted_rating_sum / f32::from(total_apps.max(1));

        let mut dom_score = 0.0f32;
        let mut euro_score = 0.0f32;
        let mut top_prestige = 0.0f32;
        let mut league_goals = 0u16;
        let mut euro_goals = 0u16;

        for &(comp_id, apps, mins, goals, assists, cs, ar) in &lines {
            let Some(comp) = world.competition(comp_id) else { continue };
            let (mean, std) = baselines.get(&comp_id).copied().unwrap_or((6.75, 0.35));
            let z = ((ar - mean) / std).clamp(-2.5, 4.0);
            let per90_scale = (mins as f32 / 90.0).max(1.0);
            let g90 = f32::from(goals) / per90_scale;
            let a90 = f32::from(assists) / per90_scale;
            let cs_rate = f32::from(cs) / f32::from(apps.max(1));

            // Position-balanced individual brilliance (so GKs, CBs, CMs, and STs can all contend).
            let pos_output = match p.position {
                Position::GK => z * 6.5 + cs_rate * 9.0,
                Position::CB | Position::LB | Position::RB => z * 6.2 + cs_rate * 5.0 + g90 * 5.0 + a90 * 5.5,
                Position::DM | Position::CM | Position::AM => z * 6.0 + g90 * 7.5 + a90 * 7.5 + cs_rate * 1.5,
                Position::LW | Position::RW | Position::ST => z * 5.2 + g90 * 10.5 + a90 * 7.5,
            };

            if comp.is_continental() {
                euro_goals += goals;
                let lvl_mult = match comp.level {
                    1 => 1.45,
                    2 => 0.72,
                    _ => 0.42,
                } * continents::weight(comp);
                let app_factor = (f32::from(apps) / 10.0).clamp(0.25, 1.5);
                euro_score += (pos_output.max(0.0) + 4.0) * lvl_mult * app_factor;
                top_prestige = top_prestige.max(if comp.level == 1 { 1.0 } else { 0.75 });
            } else if comp.kind == CompetitionKind::League {
                league_goals += goals;
                let tier_mult = match comp.tier.unwrap_or(1) {
                    1 => 1.0,
                    2 => 0.25,
                    _ => 0.08,
                };
                let rep_factor = (f32::from(comp.record.reputation) / 90.0).clamp(0.25, 1.12).powf(1.65);
                let app_factor = (f32::from(apps) / 28.0).clamp(0.35, 1.15);
                dom_score += (pos_output + 5.0).max(0.0) * tier_mult * rep_factor * app_factor;
                top_prestige = top_prestige.max(tier_mult * rep_factor);
            } else if comp.is_national_cup() {
                let rep_factor = (f32::from(comp.record.reputation) / 100.0).clamp(0.2, 1.0);
                dom_score += pos_output.max(0.0) * 0.14 * rep_factor * (f32::from(apps) / 5.0).min(1.0);
            }
        }

        // Club Elo stature bonus (rewards starring for an elite club competing at the summit).
        let club_elo_val = elo::rating(world, career, club_id);
        let elo_bonus = ((club_elo_val - 1650.0) / 80.0).clamp(0.0, 5.5) * top_prestige;

        // International performance & trophies.
        let (intl_line, intl_score, intl_tags) = intl_map.get(&pid).cloned().unwrap_or_default();
        let all_goals = total_goals + intl_line.goals;
        let all_assists = total_assists + intl_line.assists;

        // Silverware bonus (scaled by player's involvement so fringe players don't ride coattails).
        let involvement = (f32::from(total_apps) / 26.0).clamp(0.25, 1.0);
        let (club_t_pts, club_tags) = club_trophy_pts.get(&club_id).cloned().unwrap_or_default();
        let silverware = club_t_pts * involvement;

        // Ability anchor (subtle tie-breaker reflecting world-class reputation/standing without overshadowing stats).
        let standing = (f32::from(p.ability) - 65.0).max(0.0) * 0.16 * top_prestige;

        let individual = dom_score + elo_bonus + standing;
        let total = individual + euro_score + intl_score + silverware;

        let mut tags = club_tags;
        tags.extend(intl_tags);
        let tag_str = if tags.is_empty() { String::new() } else { format!(" · {}", tags.into_iter().take(2).collect::<Vec<_>>().join(", ")) };
        let summary = if p.position == Position::GK {
            format!("{total_apps} apps, {total_cs} CS, {overall_avg:.2} avg{tag_str}")
        } else {
            let extra_e = if euro_goals > 0 { format!(" ({euro_goals} Eur)") } else { String::new() };
            let extra_i = if intl_line.goals > 0 { format!(", {} Intl", intl_line.goals) } else { String::new() };
            let _ = league_goals;
            format!("{all_goals}G {all_assists}A{extra_e}{extra_i} · {overall_avg:.2} avg{tag_str}")
        };

        out.push(Candidate {
            player: pid,
            name: career.player_name(world, pid),
            club: club_id,
            club_name: club_short(world, club_id),
            nation: player_nation(world, pid),
            pos: p.position,
            age: p.person.birth_date.age_on(ref_date),
            minutes: total_mins + intl_line.minutes,
            goals: all_goals,
            individual,
            european: euro_score,
            international: intl_score,
            silverware,
            total,
            summary,
        });
    }

    out.sort_by(|a, b| b.total.total_cmp(&a.total).then(a.player.cmp(&b.player)));
    out
}

/// Runs the simulated 100-journalist Ballon d'Or vote over the Top 30 shortlisted candidates.
fn run_jury_vote(cands: &[Candidate], seed: u64) -> Vec<BallonVote> {
    let top30: Vec<&Candidate> = cands.iter().take(30).collect();
    if top30.is_empty() {
        return Vec::new();
    }
    let mut rng = Rng::new(seed);
    let mut pts = vec![0u32; top30.len()];
    let mut firsts = vec![0u16; top30.len()];

    for _ in 0..JURY_SIZE {
        // Each journalist has their own weighting across the 4 Ballon d'Or pillars + modest noise.
        let w_ind = 0.80 + rng.f64() as f32 * 0.45;
        let w_eur = 0.75 + rng.f64() as f32 * 0.55;
        let w_int = 0.75 + rng.f64() as f32 * 0.60;
        let w_sil = 0.70 + rng.f64() as f32 * 0.65;
        let mut ballot: Vec<(usize, f32)> = top30
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let noise = rng.normal(0.0, 2.2) as f32;
                let s = c.individual * w_ind + c.european * w_eur + c.international * w_int + c.silverware * w_sil + noise;
                (i, s)
            })
            .collect();
        ballot.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (pos, &(idx, _)) in ballot.iter().take(10).enumerate() {
            pts[idx] += BALLOT_POINTS[pos];
            if pos == 0 {
                firsts[idx] += 1;
            }
        }
    }

    let mut order: Vec<usize> = (0..top30.len()).collect();
    order.sort_by(|&a, &b| pts[b].cmp(&pts[a]).then(firsts[b].cmp(&firsts[a])).then(top30[b].total.total_cmp(&top30[a].total)));

    order
        .into_iter()
        .enumerate()
        .map(|(rank, i)| {
            let c = top30[i];
            BallonVote {
                rank: (rank + 1) as u8,
                player: c.player,
                name: c.name.clone(),
                club: c.club,
                club_name: c.club_name.clone(),
                nation: c.nation.clone(),
                position: format!("{:?}", c.pos),
                points: pts[i],
                first_place_votes: firsts[i],
                summary: c.summary.clone(),
            }
        })
        .collect()
}

fn build_manager_and_club_awards(world: &World, career: &Career, season_year: i32) -> (Vec<GalaNominee>, Vec<GalaNominee>) {
    let snapshot = career.extra.awards.global.pending_cycle.as_ref().filter(|s| s.season_year == season_year);
    let record = career.history.iter().find(|h| h.year == season_year);
    let Some(rec) = record else { return (Vec::new(), Vec::new()) };

    let mut club_scores: BTreeMap<Id, (f32, Vec<String>)> = BTreeMap::new();
    for (&cid, &(comp_id, pos)) in &rec.positions {
        let Some(comp) = world.competition(comp_id) else { continue };
        if comp.kind != CompetitionKind::League || comp.tier != Some(1) {
            continue;
        }
        let size = rec.positions.values().filter(|(c, _)| *c == comp_id).count().max(1) as f32;
        let expected = snapshot
            .and_then(|s| s.expected_positions.get(&cid).copied())
            .or_else(|| career.clubs.get(&cid).map(|cs| cs.expected_position).filter(|&e| e > 0))
            .unwrap_or((size as u8).div_ceil(2));
        let prestige = (f32::from(comp.record.reputation) / 100.0).powf(1.4);
        let overperf = ((f32::from(expected) - f32::from(pos)) / size).clamp(-0.6, 0.9) * 18.0 * prestige;
        let finish_pts = ((size - f32::from(pos) + 1.0) / size) * 14.0 * prestige;
        let elo_gain = snapshot.and_then(|s| s.elo_gains.get(&cid).copied()).unwrap_or(0.0).clamp(-40.0, 80.0) * 0.14;
        let mut s = finish_pts + overperf + elo_gain;
        let mut tags = Vec::new();
        if pos == 1 {
            s += 18.0 * prestige;
            tags.push(format!("{} champions", comp.short_name));
        }
        club_scores.insert(cid, (s, tags));
    }

    for &(comp_id, cid) in &rec.cup_winners {
        let Some(comp) = world.competition(comp_id) else { continue };
        let e = club_scores.entry(cid).or_default();
        if comp.is_continental() {
            let w = continents::weight(comp);
            match comp.level {
                1 => {
                    e.0 += 32.0 * w;
                    e.1.push(format!("{} winners", comp.short_name));
                }
                2 => {
                    e.0 += 14.0 * w;
                    e.1.push(format!("{} winners", comp.short_name));
                }
                _ => {
                    e.0 += 8.0 * w;
                    e.1.push(format!("{} winners", comp.short_name));
                }
            }
        } else if comp.is_national_cup() {
            let prestige = (f32::from(comp.record.reputation) / 100.0).powf(1.2);
            e.0 += 7.0 * prestige;
            e.1.push(format!("{} winners", comp.short_name));
        }
    }
    if let Some(snap) = snapshot {
        for &(level, stage_w, cid) in &snap.euro_runs {
            if level == 1 {
                let e = club_scores.entry(cid).or_default();
                e.0 += match stage_w {
                    3 => 13.0,
                    2 => 6.0,
                    1 => 2.5,
                    _ => 0.0,
                };
            }
        }
    }

    // Club of the Year (top 5)
    let mut clubs_ranked: Vec<(Id, f32, Vec<String>)> = club_scores.iter().map(|(&cid, (s, tags))| (cid, *s, tags.clone())).collect();
    clubs_ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let club_of_year: Vec<GalaNominee> = clubs_ranked
        .iter()
        .take(5)
        .enumerate()
        .map(|(i, (cid, sc, tags))| {
            let elo_val = elo::rating(world, career, *cid);
            let detail = if tags.is_empty() {
                format!("Club Elo {elo_val:.0}")
            } else {
                format!("{} · Elo {elo_val:.0}", tags.join(", "))
            };
            GalaNominee {
                rank: (i + 1) as u8,
                player: None,
                staff: None,
                club: Some(*cid),
                name: club_name(world, *cid),
                team: world.club(*cid).map(|c| world.nation_name(&c.nation)).unwrap_or_default(),
                nation: world.club_nation(*cid).to_string(),
                detail,
                score: (*sc * 10.0).round() / 10.0,
            }
        })
        .collect();

    // Johan Cruyff Trophy (Men's Coach of the Year): club managers + summer tournament winning national coaches!
    let mut coach_cands: Vec<(Option<Id>, Option<Id>, String, String, String, String, f32)> = Vec::new();
    for (cid, sc, tags) in clubs_ranked.iter().take(20) {
        let mgr = snapshot
            .and_then(|s| s.managers.get(cid).cloned())
            .or_else(|| {
                if *cid == career.club_id && career.seat.manager && !career.sacked {
                    Some((None, career.profile.name().unwrap_or_else(|| "You".into())))
                } else {
                    world.club_staff(*cid).find(|s| s.role == StaffRole::Manager).map(|s| (Some(s.id), s.person.full_name()))
                }
            });
        let Some((staff_id, name)) = mgr else { continue };
        let detail = if tags.is_empty() {
            format!("Led {} to strong campaign", club_short(world, *cid))
        } else {
            tags.join(", ")
        };
        coach_cands.push((staff_id, Some(*cid), name, club_name(world, *cid), world.club_nation(*cid).to_string(), detail, *sc));
    }
    // Head coaches who won an international tournament compete directly!
    for ed in career.intl.editions.iter().filter(|e| e.done && crowns::is_finals(&e.key) && award_season(career, e) == season_year) {
        let Some(winner) = ed.winner.as_deref() else { continue };
        let bonus = if ed.comp == "globe_cup" { 52.0 } else { 44.0 * crown_weight(&ed.comp).unwrap_or(1.0) };
        let nat_name = crate::career::intl::play::nation_name(world, winner);
        let (staff_id, name) = if career.intl.user_nation.as_deref() == Some(winner) {
            (None, career.profile.name().unwrap_or_else(|| "You".into()))
        } else if let Some(c) = crate::career::intl::play::coach(world, winner) {
            (Some(c.id), c.person.full_name())
        } else {
            continue;
        };
        coach_cands.push((staff_id, None, name, nat_name, winner.to_string(), format!("Won {}", ed.name), bonus));
    }
    coach_cands.sort_by(|a, b| b.6.total_cmp(&a.6).then(a.2.cmp(&b.2)));
    let johan_cruyff: Vec<GalaNominee> = coach_cands
        .into_iter()
        .take(5)
        .enumerate()
        .map(|(i, (staff, club, name, team, nation, detail, score))| GalaNominee {
            rank: (i + 1) as u8,
            player: None,
            staff,
            club,
            name,
            team,
            nation,
            detail,
            score: (score * 10.0).round() / 10.0,
        })
        .collect();

    (johan_cruyff, club_of_year)
}

fn announce_shortlist(world: &World, career: &mut Career, ceremony_year: i32) {
    let season_year = ceremony_year - 1;
    let cands = evaluate_candidates(world, career, season_year, career.date, false);
    if cands.is_empty() {
        return;
    }
    let nominees: Vec<BallonVote> = cands
        .iter()
        .take(30)
        .enumerate()
        .map(|(i, c)| BallonVote {
            rank: (i + 1) as u8,
            player: c.player,
            name: c.name.clone(),
            club: c.club,
            club_name: c.club_name.clone(),
            nation: c.nation.clone(),
            position: format!("{:?}", c.pos),
            points: (c.total * 10.0).round().max(0.0) as u32,
            first_place_votes: 0,
            summary: c.summary.clone(),
        })
        .collect();

    let top5: Vec<String> = nominees.iter().take(5).map(|n| format!("{} ({})", n.name, n.club_name)).collect();
    let ours: Vec<&BallonVote> = nominees.iter().filter(|n| n.club == career.club_id).collect();
    let cer = ceremony_date(ceremony_year);

    news::award_story(
        career,
        format!("{ceremony_year} Ballon d'Or 30-man shortlist announced"),
        format!(
            "France Football has revealed the 30 nominees for the {ceremony_year} Ballon d'Or. Leading contenders include {}. The winner will be crowned at the gala on {}.",
            top5.join(", "),
            crate::talk::day_text(cer)
        ),
        nominees.iter().take(5).map(|n| n.club).collect(),
        nominees.iter().take(5).map(|n| n.player).collect(),
        if ours.is_empty() { 4 } else { 5 },
    );

    if career.seat.at_club() && !ours.is_empty() {
        let list: Vec<String> = ours.iter().map(|n| format!("{} ({})", n.name, n.summary)).collect();
        career.message(
            "France Football",
            &format!("{ceremony_year} Ballon d'Or nominations!"),
            format!(
                "{} {} made the 30-man shortlist for the {ceremony_year} Ballon d'Or:\n{}\n\nThe ceremony takes place on {}.",
                if ours.len() == 1 { "One of your players has" } else { "Players from your squad have" },
                if ours.len() == 1 { "" } else { "" },
                list.join("\n"),
                crate::talk::day_text(cer)
            ),
        );
    }

    if !speed::quiet(career) {
        if let Some(fav) = nominees.first() {
            let text = format!(
                "The {ceremony_year} Ballon d'Or 30-man shortlist is out! {} ({}) is the early favourite ahead of {}. Who's your pick? #BallonDor",
                fav.name,
                fav.club_name,
                nominees.get(1).map(|n| n.name.as_str()).unwrap_or("the field")
            );
            if let Some(j) = world.journalists.first() {
                kickfeed::publish(world, career, Draft::new(Author::Journalist(j.id), PostKind::Story, Tone::Neutral, text, 4).topic("ballon-dor"));
            }
        }
    }

    career.extra.awards.global.shortlist = Some(ShortlistRecord { year: ceremony_year, date: career.date, nominees });
    career.extra.awards.global.last_event_date = Some(career.date);
}

fn hold_ceremony(world: &World, career: &mut Career, ceremony_year: i32) {
    let season_year = ceremony_year - 1;
    let today = career.date;
    let cands = evaluate_candidates(world, career, season_year, today, false);
    if cands.is_empty() {
        return;
    }
    let seed = career.seed ^ hash_str(&format!("ballon-dor-jury-{ceremony_year}"));
    let ballon_dor = run_jury_vote(&cands, seed);

    // Kopa Trophy (Best U21)
    let kopa: Vec<GalaNominee> = cands
        .iter()
        .filter(|c| c.age <= YOUNG_AGE())
        .take(10)
        .enumerate()
        .map(|(i, c)| GalaNominee {
            rank: (i + 1) as u8,
            player: Some(c.player),
            staff: None,
            club: Some(c.club),
            name: c.name.clone(),
            team: c.club_name.clone(),
            nation: c.nation.clone(),
            detail: format!("Age {} · {}", c.age, c.summary),
            score: (c.total * 10.0).round() / 10.0,
        })
        .collect();

    // Yashin Trophy (Best Goalkeeper)
    let yashin: Vec<GalaNominee> = cands
        .iter()
        .filter(|c| c.pos == Position::GK)
        .take(10)
        .enumerate()
        .map(|(i, c)| GalaNominee {
            rank: (i + 1) as u8,
            player: Some(c.player),
            staff: None,
            club: Some(c.club),
            name: c.name.clone(),
            team: c.club_name.clone(),
            nation: c.nation.clone(),
            detail: c.summary.clone(),
            score: (c.total * 10.0).round() / 10.0,
        })
        .collect();

    // Gerd Müller Trophy (Top Goalscorer across club + senior international in the cycle)
    let mut scorers: Vec<&Candidate> = cands.iter().filter(|c| c.goals > 0).collect();
    scorers.sort_by(|a, b| b.goals.cmp(&a.goals).then(a.minutes.cmp(&b.minutes)).then(a.player.cmp(&b.player)));
    let gerd_muller: Vec<GalaNominee> = scorers
        .into_iter()
        .take(5)
        .enumerate()
        .map(|(i, c)| GalaNominee {
            rank: (i + 1) as u8,
            player: Some(c.player),
            staff: None,
            club: Some(c.club),
            name: c.name.clone(),
            team: c.club_name.clone(),
            nation: c.nation.clone(),
            detail: format!("{} goals in {} mins", c.goals, c.minutes),
            score: f32::from(c.goals),
        })
        .collect();

    // Johan Cruyff Trophy & Club of the Year
    let (johan_cruyff, club_of_year) = build_manager_and_club_awards(world, career, season_year);

    // FIFPRO World XI (1-4-3-3)
    let mut world_xi = Vec::new();
    for (line, n) in [(0usize, 1usize), (1, 4), (2, 3), (3, 3)] {
        for c in cands.iter().filter(|c| line_of(c.pos) == line).take(n) {
            world_xi.push(Pick {
                player: c.player,
                name: c.name.clone(),
                club: c.club,
                nation: c.nation.clone(),
                position: format!("{:?}", c.pos),
                line: line as u8,
                detail: c.summary.clone(),
            });
        }
    }

    let gala = GalaRecord {
        year: ceremony_year,
        season_year,
        date: today,
        ballon_dor: ballon_dor.clone(),
        kopa: kopa.clone(),
        yashin: yashin.clone(),
        gerd_muller: gerd_muller.clone(),
        johan_cruyff: johan_cruyff.clone(),
        club_of_year: club_of_year.clone(),
        world_xi,
    };

    // Headlines, inbox, PDS boosts, Kickfeed
    if let Some(winner) = ballon_dor.first() {
        let runner = ballon_dor.get(1);
        let third = ballon_dor.get(2);
        let podium_line = match (runner, third) {
            (Some(r), Some(t)) => format!(
                "{} ({}, {} pts) finished ahead of {} ({}, {} pts) and {} ({}, {} pts).",
                winner.name, winner.club_name, winner.points, r.name, r.club_name, r.points, t.name, t.club_name, t.points
            ),
            _ => format!("{} ({}) won with {} jury points.", winner.name, winner.club_name, winner.points),
        };
        let mut extras = Vec::new();
        if let Some(k) = kopa.first() {
            extras.push(format!("Kopa Trophy: {} ({})", k.name, k.team));
        }
        if let Some(y) = yashin.first() {
            extras.push(format!("Yashin Trophy: {} ({})", y.name, y.team));
        }
        if let Some(gm) = gerd_muller.first() {
            extras.push(format!("Gerd Müller Trophy: {} ({})", gm.name, gm.detail));
        }
        if let Some(jc) = johan_cruyff.first() {
            extras.push(format!("Johan Cruyff Trophy: {} ({})", jc.name, jc.team));
        }
        if let Some(cy) = club_of_year.first() {
            extras.push(format!("Club of the Year: {}", cy.name));
        }
        let body = format!("{podium_line} {}", extras.join(" · "));
        news::award_story(
            career,
            format!("{} wins the {ceremony_year} Ballon d'Or!", winner.name),
            body.clone(),
            ballon_dor.iter().take(3).map(|b| b.club).collect(),
            ballon_dor.iter().take(3).map(|b| b.player).collect(),
            5,
        );

        for b in ballon_dor.iter().take(3) {
            grant_gala_boost(
                career,
                b.player,
                today,
                if b.rank == 1 { "won the Ballon d'Or" } else { "finished on the Ballon d'Or podium" },
            );
        }
        if let Some(k) = kopa.first().and_then(|x| x.player) {
            grant_gala_boost(career, k, today, "won the Kopa Trophy");
        }
        if let Some(y) = yashin.first().and_then(|x| x.player) {
            grant_gala_boost(career, y, today, "won the Yashin Trophy");
        }

        // Inbox message to the player (always highlighted if user's club/player/manager won anything).
        let user_club = career.club_id;
        let our_ballon = ballon_dor.iter().find(|b| b.club == user_club && b.rank <= 3);
        let our_club_won = club_of_year.first().is_some_and(|c| c.club == Some(user_club));
        let our_coach_won = johan_cruyff.first().is_some_and(|c| c.club == Some(user_club) && c.staff.is_none());
        let subject = if our_ballon.is_some_and(|b| b.rank == 1) {
            format!("BALLON D'OR WINNER: {}!", winner.name)
        } else if our_coach_won {
            format!("You won the {ceremony_year} Johan Cruyff Trophy!")
        } else if our_club_won {
            format!("Club of the Year ({ceremony_year})!")
        } else {
            format!("{ceremony_year} Ballon d'Or Gala results")
        };
        career.message(
            "France Football",
            &subject,
            format!("{podium_line}\n\n{}\n\nSee the full Top 30 vote, trophy shortlists and FIFPRO World XI on the Awards page.", extras.join("\n")),
        );

        // Kickfeed gala buzz (including close-race controversy if margin <= 60 pts!).
        if !speed::quiet(career) {
            let close = runner.is_some_and(|r| winner.points.saturating_sub(r.points) <= 60);
            let text = if let (true, Some(r)) = (close, runner) {
                format!(
                    "DRAMA IN PARIS! {} wins the {ceremony_year} Ballon d'Or by just {} points over {}! Deserved or robbed?! #BallonDor",
                    winner.name,
                    winner.points.saturating_sub(r.points),
                    r.name
                )
            } else {
                format!(
                    "{} IS THE {ceremony_year} BALLON D'OR WINNER! {} jury points ({} first-place votes) for the {} star. #BallonDor",
                    winner.name, winner.points, winner.first_place_votes, winner.club_name
                )
            };
            if let Some(j) = world.journalists.first() {
                kickfeed::publish(
                    world,
                    career,
                    Draft::new(Author::Journalist(j.id), PostKind::Story, Tone::Proud, text, 5).topic("ballon-dor"),
                );
            }
            if winner.club == user_club {
                if let Some(&fan) = kickfeed::fans_of(world, career, user_club).first() {
                    let ftext = format!("OUR BOY {} JUST WON THE BALLON D'OR!! Best player on the planet, tears in my eyes 🏆✨ #BallonDor", winner.name);
                    kickfeed::publish(world, career, Draft::new(Author::Fan(fan), PostKind::FanTalk, Tone::Happy, ftext, 4).topic("ballon-dor"));
                }
            }
        }
    }

    let g = &mut career.extra.awards.global;
    g.galas.retain(|x| x.year != ceremony_year);
    g.galas.push(gala);
    if g.galas.len() > KEEP_SEASONS() {
        let cut = g.galas.len() - KEEP_SEASONS();
        g.galas.drain(0..cut);
    }
    g.last_event_date = Some(today);
}

/// Daily hook: triggers the early-September 30-man shortlist and late-October Ballon d'Or ceremony.
pub fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    let y = today.year;
    let has_cycle = career.history.iter().any(|h| h.year == y - 1);
    if !has_cycle {
        return;
    }
    if today == shortlist_date(y) {
        let already = career.extra.awards.global.shortlist.as_ref().is_some_and(|s| s.year == y);
        if !already {
            announce_shortlist(world, career, y);
        }
    } else if today == ceremony_date(y) {
        let already = career.extra.awards.global.galas.iter().any(|g| g.year == y);
        if !already {
            hold_ceremony(world, career, y);
        }
    }
}

/// Badge helper: highlights Awards for 14 days after a Ballon d'Or shortlist or ceremony.
pub fn badge(career: &Career) -> usize {
    usize::from(
        career
            .extra
            .awards
            .global
            .last_event_date
            .is_some_and(|d| d <= career.date && d.days_until(career.date) <= 14),
    )
}

// ------------------------------------------------------------------ Player Profile Honours

/// Global / continental / international honours for a player's profile facts.
pub fn player_global_facts(career: &Career, player_id: Id) -> Vec<Fact> {
    let g = &career.extra.awards.global;
    let mut out = Vec::new();
    let push = |out: &mut Vec<Fact>, label: String, value: String| {
        out.push(Fact { group: "Honours".into(), label, value });
    };
    for gala in &g.galas {
        if let Some(b) = gala.ballon_dor.iter().find(|b| b.player == player_id && b.rank <= 3) {
            let label = match b.rank {
                1 => format!("{} Ballon d'Or", gala.year),
                2 => format!("{} Ballon d'Or (2nd)", gala.year),
                _ => format!("{} Ballon d'Or (3rd)", gala.year),
            };
            push(&mut out, label, format!("{}, {} pts ({})", b.club_name, b.points, b.summary));
        }
        if let Some(k) = gala.kopa.first().filter(|x| x.player == Some(player_id)) {
            push(&mut out, format!("{} Kopa Trophy", gala.year), format!("{} ({})", k.team, k.detail));
        }
        if let Some(y) = gala.yashin.first().filter(|x| x.player == Some(player_id)) {
            push(&mut out, format!("{} Yashin Trophy", gala.year), format!("{} ({})", y.team, y.detail));
        }
        if let Some(gm) = gala.gerd_muller.first().filter(|x| x.player == Some(player_id)) {
            push(&mut out, format!("{} Gerd Müller Trophy", gala.year), format!("{} ({})", gm.team, gm.detail));
        }
        if let Some(xi) = gala.world_xi.iter().find(|p| p.player == player_id) {
            push(&mut out, format!("{} FIFPRO World XI", gala.year), xi.detail.clone());
        }
    }
    for shoe in &g.golden_shoes {
        if let Some(w) = shoe.entries.first().filter(|e| e.player == player_id) {
            push(
                &mut out,
                format!("{}–{:02} European Golden Shoe", shoe.year, (shoe.year + 1) % 100),
                format!("{}, {} goals ({:.1} pts)", w.club_name, w.goals, w.points),
            );
        }
    }
    for t in &g.tournaments {
        for a in &t.awards {
            if let Some(w) = a.winner().filter(|w| w.player == Some(player_id)) {
                push(&mut out, format!("{} {}", t.name, a.title), w.detail.clone());
            }
        }
        if let Some(p) = t.team.iter().find(|p| p.player == player_id) {
            push(&mut out, format!("{} Best XI", t.name), p.detail.clone());
        }
    }
    out
}

/// Count of global / continental / international individual awards won by `player_id`.
pub fn player_global_award_count(career: &Career, player_id: Id) -> usize {
    let g = &career.extra.awards.global;
    let mut n = 0usize;
    for gala in &g.galas {
        if gala.ballon_dor.first().is_some_and(|b| b.player == player_id) {
            n += 1;
        }
        if gala.kopa.first().is_some_and(|k| k.player == Some(player_id)) {
            n += 1;
        }
        if gala.yashin.first().is_some_and(|y| y.player == Some(player_id)) {
            n += 1;
        }
        if gala.gerd_muller.first().is_some_and(|gm| gm.player == Some(player_id)) {
            n += 1;
        }
        if gala.world_xi.iter().any(|p| p.player == player_id) {
            n += 1;
        }
    }
    for shoe in &g.golden_shoes {
        if shoe.entries.first().is_some_and(|e| e.player == player_id) {
            n += 1;
        }
    }
    for t in &g.tournaments {
        for a in &t.awards {
            if a.winner().is_some_and(|w| w.player == Some(player_id)) {
                n += 1;
            }
        }
        if t.team.iter().any(|p| p.player == player_id) {
            n += 1;
        }
    }
    n
}

// ------------------------------------------------------------------ Page Blocks

fn ncell_opt(world: &World, code: &str) -> crate::career::pages::Cell {
    if code.is_empty() {
        cell("")
    } else {
        crate::career::pages::Cell { text: world.nation_name(code), nation: Some(code.to_string()), ..Default::default() }
    }
}

fn lineup_block(world: &World, team: &[Pick], mine: Id, title: &str) -> Block {
    let order = |p: &Pick| -> u8 {
        match p.position.as_str() {
            "LB" | "LW" => 0,
            "RB" | "RW" => 2,
            _ => 1,
        }
    };
    let mut lines: Vec<Vec<Card>> = vec![Vec::new(); 4];
    let mut sorted: Vec<&Pick> = team.iter().collect();
    sorted.sort_by_key(|p| (p.line, order(p), p.player));
    for p in sorted {
        let place = if !p.nation.is_empty() && p.club == 0 {
            world.nation_name(&p.nation)
        } else {
            club_short(world, p.club)
        };
        let mut c = card(p.position.clone(), p.name.clone(), format!("{place} · {}", p.detail)).player(p.player);
        if p.club == mine && mine != 0 {
            c = c.tone("good");
        }
        lines[usize::from(p.line.min(3))].push(c);
    }
    Block::Lineup { title: title.into(), lines }
}

fn gala_nominee_rows(world: &World, list: &[GalaNominee], mine: Id) -> Vec<Row> {
    list.iter()
        .map(|n| {
            let who = match (n.player, n.club) {
                (Some(pid), _) => pcell(world, pid),
                (None, Some(cid)) if n.staff.is_none() => ccell(world, cid),
                _ => cell(n.name.clone()),
            };
            let team_cell = match (n.player.is_some() || n.staff.is_some(), n.club) {
                (true, Some(cid)) if cid > 0 => ccell(world, cid),
                _ => cell(n.team.clone()),
            };
            let mut r = row(vec![
                cell(if n.rank == 1 { "Winner".into() } else { ordinal(n.rank) }).tone(if n.rank == 1 { "good" } else { "" }),
                who,
                team_cell,
                ncell_opt(world, &n.nation),
                cell(n.detail.clone()),
            ]);
            if n.club == Some(mine) && mine != 0 {
                r = r.tone("good");
            }
            r
        })
        .collect()
}

/// The flagship **Ballon d'Or** tab on `page:awards`.
pub fn gala_tab(world: &World, career: &Career, args: &Value) -> Vec<Block> {
    let g = &career.extra.awards.global;
    let mine = career.club_id;
    let pick_year = args.get("gala_year").and_then(|v| v.as_i64()).map(|y| y as i32);
    let mut out = Vec::new();

    // If a shortlist is currently active ahead of this year's ceremony, feature it up top!
    if let Some(sl) = &g.shortlist {
        let held = g.galas.iter().any(|x| x.year == sl.year);
        if !held {
            let cer = ceremony_date(sl.year);
            out.push(toned(
                format!("{} Ballon d'Or 30-Man Shortlist Announced — Ceremony on {}", sl.year, crate::talk::day_text(cer)),
                "good",
            ));
            let rows: Vec<Row> = sl
                .nominees
                .iter()
                .map(|n| {
                    let mut r = row(vec![
                        cell(n.rank.to_string()),
                        pcell(world, n.player),
                        cell(n.position.clone()),
                        ccell(world, n.club),
                        ncell_opt(world, &n.nation),
                        cell(n.summary.clone()),
                    ]);
                    if n.club == mine && mine != 0 {
                        r = r.tone("good");
                    }
                    r
                })
                .collect();
            out.push(table(
                &format!("{} Ballon d'Or 30-Man Shortlist (by form & prestige)", sl.year),
                &["#", "Player", "Pos", "Club", "Nation", "Cycle summary"],
                rows,
                "",
            ));
        }
    }

    if g.galas.is_empty() {
        let next_y = if career.history.iter().any(|h| h.year == career.date.year - 1) {
            career.date.year
        } else {
            career.season.year + 1
        };
        out.push(note(format!(
            "The Ballon d'Or Gala runs every autumn: the 30-man shortlist is announced in early September ({}), and the ceremony takes place on the last Monday of October ({}), judging the previous club season plus any summer Euro Crown or Globe Cup. Follow the live Ballon d'Or Power Rankings on the Race so far tab.",
            crate::talk::day_text(shortlist_date(next_y)),
            crate::talk::day_text(ceremony_date(next_y)),
        )));
        return out;
    }

    let chosen = pick_year.and_then(|y| g.galas.iter().find(|x| x.year == y)).or_else(|| g.galas.last()).unwrap();
    if g.galas.len() > 1 {
        let opts: Vec<(String, String)> = g.galas.iter().rev().map(|x| (x.year.to_string(), format!("{} Ballon d'Or Gala", x.year))).collect();
        out.push(actions("", vec![act("Show gala", "show").input(select("gala_year", "Ceremony", opts, &chosen.year.to_string())).primary()]));
    }

    // Headline cards for all major gala trophies
    let mut headline_cards = Vec::new();
    if let Some(b) = chosen.ballon_dor.first() {
        let mut c = card("Ballon d'Or", b.name.clone(), format!("{} · {} pts ({} 1st-place votes)", b.club_name, b.points, b.first_place_votes)).player(b.player);
        if b.club == mine && mine != 0 {
            c = c.tone("good");
        }
        headline_cards.push(c);
    }
    if let Some(k) = chosen.kopa.first() {
        let mut c = card("Kopa Trophy (U21)", k.name.clone(), format!("{} · {}", k.team, k.detail));
        if let Some(pid) = k.player {
            c = c.player(pid);
        }
        if k.club == Some(mine) && mine != 0 {
            c = c.tone("good");
        }
        headline_cards.push(c);
    }
    if let Some(y) = chosen.yashin.first() {
        let mut c = card("Yashin Trophy (GK)", y.name.clone(), format!("{} · {}", y.team, y.detail));
        if let Some(pid) = y.player {
            c = c.player(pid);
        }
        if y.club == Some(mine) && mine != 0 {
            c = c.tone("good");
        }
        headline_cards.push(c);
    }
    if let Some(gm) = chosen.gerd_muller.first() {
        let mut c = card("Gerd Müller Trophy", gm.name.clone(), format!("{} · {}", gm.team, gm.detail));
        if let Some(pid) = gm.player {
            c = c.player(pid);
        }
        if gm.club == Some(mine) && mine != 0 {
            c = c.tone("good");
        }
        headline_cards.push(c);
    }
    if let Some(jc) = chosen.johan_cruyff.first() {
        let mut c = card("Johan Cruyff Trophy", jc.name.clone(), format!("{} · {}", jc.team, jc.detail));
        if jc.club == Some(mine) && mine != 0 {
            c = c.tone("good");
        }
        headline_cards.push(c);
    }
    if let Some(cy) = chosen.club_of_year.first() {
        let mut c = card("Club of the Year", cy.name.clone(), cy.detail.clone());
        if let Some(cid) = cy.club {
            c = c.club(cid);
            if cid == mine && mine != 0 {
                c = c.tone("good");
            }
        }
        headline_cards.push(c);
    }
    out.push(cards(
        &format!("{} Ballon d'Or Gala ({}–{:02} cycle)", chosen.year, chosen.season_year, (chosen.season_year + 1) % 100),
        headline_cards,
    ));

    // Full Ballon d'Or Top 30 jury vote table
    let b_rows: Vec<Row> = chosen
        .ballon_dor
        .iter()
        .map(|b| {
            let mut r = row(vec![
                cell(b.rank.to_string()).tone(if b.rank == 1 { "good" } else { "" }),
                pcell(world, b.player),
                cell(b.position.clone()),
                ccell(world, b.club),
                ncell_opt(world, &b.nation),
                cell(b.points.to_string()).tone(if b.rank <= 3 { "good" } else { "" }),
                cell(b.first_place_votes.to_string()),
                cell(b.summary.clone()),
            ]);
            if b.club == mine && mine != 0 {
                r = r.tone("good");
            }
            r
        })
        .collect();
    out.push(table(
        &format!("{} Ballon d'Or — Full Top 30 Vote (100-journalist jury)", chosen.year),
        &["#", "Player", "Pos", "Club", "Nation", "Pts", "1st", "Cycle summary"],
        b_rows,
        "",
    ));

    // FIFPRO World XI
    if !chosen.world_xi.is_empty() {
        out.push(lineup_block(world, &chosen.world_xi, mine, &format!("{} FIFPRO World XI", chosen.year)));
    }

    // Companion trophy shortlists
    if !chosen.kopa.is_empty() {
        out.push(table("Kopa Trophy (Best U21)", &["", "Player", "Club", "Nation", "Cycle"], gala_nominee_rows(world, &chosen.kopa, mine), ""));
    }
    if !chosen.yashin.is_empty() {
        out.push(table("Yashin Trophy (Best Goalkeeper)", &["", "Player", "Club", "Nation", "Cycle"], gala_nominee_rows(world, &chosen.yashin, mine), ""));
    }
    if !chosen.gerd_muller.is_empty() {
        out.push(table("Gerd Müller Trophy (Top Scorer)", &["", "Player", "Club", "Nation", "Goals"], gala_nominee_rows(world, &chosen.gerd_muller, mine), ""));
    }
    if !chosen.johan_cruyff.is_empty() {
        out.push(table("Johan Cruyff Trophy (Coach of the Year)", &["", "Coach", "Team", "Nation", "Achievements"], gala_nominee_rows(world, &chosen.johan_cruyff, mine), ""));
    }
    if !chosen.club_of_year.is_empty() {
        out.push(table("Club of the Year", &["", "Club", "Country", "Nation", "Honours & Elo"], gala_nominee_rows(world, &chosen.club_of_year, mine), ""));
    }

    // Roll of Honour across years
    if g.galas.len() > 1 {
        let roll: Vec<Row> = g
            .galas
            .iter()
            .rev()
            .map(|x| {
                let b1 = x.ballon_dor.first();
                let b2 = x.ballon_dor.get(1);
                let k1 = x.kopa.first().map(|k| k.name.clone()).unwrap_or_else(|| "-".into());
                let y1 = x.yashin.first().map(|y| y.name.clone()).unwrap_or_else(|| "-".into());
                let mut r = row(vec![
                    cell(x.year.to_string()),
                    b1.map(|b| pcell(world, b.player)).unwrap_or_else(|| cell("-")),
                    b1.map(|b| ccell(world, b.club)).unwrap_or_else(|| cell("-")),
                    b2.map(|b| cell(format!("{} ({} pts)", b.name, b.points))).unwrap_or_else(|| cell("-")),
                    cell(k1),
                    cell(y1),
                ]);
                if x.year != chosen.year {
                    r = r.act(act("Show", "show").arg("gala_year", x.year));
                }
                r
            })
            .collect();
        out.push(table("Ballon d'Or Roll of Honour", &["Year", "Ballon d'Or", "Club", "Runner-up", "Kopa Trophy", "Yashin Trophy"], roll, ""));
    }

    out
}

/// The **World & Europe** tab on `page:awards`: European Golden Shoe + Continental & International Tournament Awards.
pub fn world_europe_tab(world: &World, career: &Career, args: &Value) -> Vec<Block> {
    let g = &career.extra.awards.global;
    let mine = career.club_id;
    let mut out = Vec::new();

    // 1. European Golden Shoe
    if let Some(latest_shoe) = g.golden_shoes.last() {
        let season_label = format!("{}–{:02}", latest_shoe.year, (latest_shoe.year + 1) % 100);
        if let Some(w) = latest_shoe.entries.first() {
            let mut c = card(
                &format!("European Golden Shoe ({season_label})"),
                w.name.clone(),
                format!("{} · {} goals ({:.1} pts, {:.1}×)", w.club_name, w.goals, w.points, w.multiplier),
            )
            .player(w.player);
            if w.club == mine && mine != 0 {
                c = c.tone("good");
            }
            out.push(cards("European Golden Shoe", vec![c]));
        }
        let rows: Vec<Row> = latest_shoe
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let mut r = row(vec![
                    cell((i + 1).to_string()).tone(if i == 0 { "good" } else { "" }),
                    pcell(world, e.player),
                    ccell(world, e.club),
                    cell(e.competition.clone()),
                    cell(e.goals.to_string()),
                    cell(format!("{:.1}×", e.multiplier)),
                    cell(format!("{:.1}", e.points)).tone(if i == 0 { "good" } else { "" }),
                ]);
                if e.club == mine && mine != 0 {
                    r = r.tone("good");
                }
                r
            })
            .collect();
        out.push(table(
            &format!("European Golden Shoe {season_label} (Top 10)"),
            &["#", "Player", "Club", "League", "Goals", "Mult", "Points"],
            rows,
            "",
        ));
        if g.golden_shoes.len() > 1 {
            let past: Vec<Row> = g
                .golden_shoes
                .iter()
                .rev()
                .filter_map(|s| {
                    let w = s.entries.first()?;
                    Some(row(vec![
                        cell(format!("{}–{:02}", s.year, (s.year + 1) % 100)),
                        pcell(world, w.player),
                        ccell(world, w.club),
                        cell(w.competition.clone()),
                        cell(w.goals.to_string()),
                        cell(format!("{:.1}", w.points)),
                    ]))
                })
                .collect();
            out.push(table("Past European Golden Shoe winners", &["Season", "Winner", "Club", "League", "Goals", "Points"], past, ""));
        }
    } else {
        out.push(note("The European Golden Shoe is awarded at the end of each season to Europe's leading top-flight goalscorer (2.0× for top-5 nations, 1.5× for ranks 6–22, 1.0× for others). Follow the live race on the Race so far tab."));
    }

    // 2. Continental & International Tournament Awards
    if g.tournaments.is_empty() {
        out.push(note("Continental club (Supereuro, Premieuro, Segundoeuro) and international tournament (Globe Cup, Euro Crown, Euro Nations Series) awards and Best XIs appear here once each tournament finishes."));
        return out;
    }

    let pick_key = args.get("tournament").and_then(|v| v.as_str()).unwrap_or("");
    let chosen = if pick_key.is_empty() {
        g.tournaments.last()
    } else {
        g.tournaments.iter().find(|t| t.key == pick_key).or_else(|| g.tournaments.last())
    };
    let opts: Vec<(String, String)> = g.tournaments.iter().rev().map(|t| (t.key.clone(), t.name.clone())).collect();
    if let Some(t) = chosen {
        out.push(actions("Tournament awards", vec![act("Show", "show").input(select("tournament", "Tournament", opts, &t.key)).primary()]));
        let winner_cards: Vec<Card> = t
            .awards
            .iter()
            .filter_map(|a| {
                let w = a.winner()?;
                let place = if t.scope == "international" && !w.nation.is_empty() {
                    world.nation_name(&w.nation)
                } else {
                    club_short(world, w.club)
                };
                let mut c = card(&a.title, w.name.clone(), format!("{place} · {}", w.detail));
                if let Some(pid) = w.player {
                    c = c.player(pid);
                }
                if w.club == mine && mine != 0 {
                    c = c.tone("good");
                }
                Some(c)
            })
            .collect();
        let sub = if t.winner_team.is_empty() { t.name.clone() } else { format!("{} · Champions: {}", t.name, t.winner_team) };
        out.push(cards(&sub, winner_cards));

        let mut rows = Vec::new();
        for a in &t.awards {
            for (i, n) in a.shortlist.iter().enumerate() {
                let who = n.player.map(|pid| pcell(world, pid)).unwrap_or_else(|| cell(n.name.clone()));
                let team_c = if t.scope == "international" && !n.nation.is_empty() {
                    ncell_opt(world, &n.nation)
                } else if n.club > 0 {
                    ccell(world, n.club)
                } else {
                    cell("-")
                };
                let mut r = row(vec![
                    cell(if i == 0 { a.title.clone() } else { String::new() }),
                    cell(if i == 0 { "Winner".into() } else { ordinal(i as u8 + 1) }).tone(if i == 0 { "good" } else { "" }),
                    who,
                    team_c,
                    cell(n.detail.clone()),
                ]);
                if n.club == mine && mine != 0 {
                    r = r.tone("good");
                }
                rows.push(r);
            }
        }
        out.push(table(&format!("{} — Shortlists", t.name), &["Award", "", "Player", if t.scope == "international" { "Nation" } else { "Club" }, "Notes"], rows, ""));
        if !t.team.is_empty() {
            out.push(lineup_block(world, &t.team, mine, &format!("{} — Team of the Tournament", t.name)));
        }
    }

    out
}

/// Live global races shown at the top of the **Race so far** tab on `page:awards`.
pub fn live_global_race_blocks(world: &World, career: &Career) -> Vec<Block> {
    let mine = career.club_id;
    let mut out = Vec::new();

    // 1. Live Ballon d'Or Power Rankings (Top 10)
    // Between season rollover and October ceremony (if a finished cycle is waiting), show the live race for that ceremony!
    let pending_year = career.extra.awards.global.pending_cycle.as_ref().map(|c| c.season_year);
    let waiting_for_ceremony = pending_year.is_some_and(|sy| !career.extra.awards.global.galas.iter().any(|g| g.year == sy + 1));

    let (title, cands) = if waiting_for_ceremony {
        let sy = pending_year.unwrap();
        (format!("{} Ballon d'Or Power Rankings (Top 10)", sy + 1), evaluate_candidates(world, career, sy, career.date, false))
    } else {
        (
            format!("{} Ballon d'Or Power Rankings — Early Race (Top 10)", career.season.year + 1),
            evaluate_candidates(world, career, career.season.year, career.date, true),
        )
    };
    if !cands.is_empty() {
        let rows: Vec<Row> = cands
            .iter()
            .take(10)
            .enumerate()
            .map(|(i, c)| {
                let mut r = row(vec![
                    cell((i + 1).to_string()).tone(if i == 0 { "good" } else { "" }),
                    pcell(world, c.player),
                    cell(format!("{:?}", c.pos)),
                    ccell(world, c.club),
                    ncell_opt(world, &c.nation),
                    cell(format!("{:.1}", c.total)),
                    cell(c.summary.clone()),
                ]);
                if c.club == mine && mine != 0 {
                    r = r.tone("good");
                }
                r
            })
            .collect();
        out.push(table(&title, &["#", "Player", "Pos", "Club", "Nation", "Index", "Season"], rows, ""));
    }

    // 2. Live European Golden Shoe Race (Top 10)
    let shoe = compute_golden_shoe(world, career, career.season.year);
    if !shoe.entries.is_empty() {
        let rows: Vec<Row> = shoe
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let mut r = row(vec![
                    cell((i + 1).to_string()).tone(if i == 0 { "good" } else { "" }),
                    pcell(world, e.player),
                    ccell(world, e.club),
                    cell(e.competition.clone()),
                    cell(e.goals.to_string()),
                    cell(format!("{:.1}×", e.multiplier)),
                    cell(format!("{:.1}", e.points)).tone(if i == 0 { "good" } else { "" }),
                ]);
                if e.club == mine && mine != 0 {
                    r = r.tone("good");
                }
                r
            })
            .collect();
        out.push(table("European Golden Shoe Race (Top 10)", &["#", "Player", "Club", "League", "Goals", "Mult", "Points"], rows, ""));
    }

    out
}
