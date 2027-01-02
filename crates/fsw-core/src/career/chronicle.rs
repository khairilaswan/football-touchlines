//! The career's long memory: injuries and cards, season awards, club
//! records, the hall of fame, milestones, every club's yearly accounts,
//! attribute changes for the player's own squad, and the yearly drift of
//! nation coefficients and competition reputations.
//!
//! The player's own club is logged in full. Other clubs keep only what is
//! worth remembering (red cards, long injuries, records), so saves stay small
//! and the daily loop stays cheap.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{AwardKind, Id, PersonKind, PersonRef, World};

use super::{Career, Fixture, SeasonRecord};

crate::knobs! {
    KNOBS in "chronicle", group "medical", section "History";
    /// Injuries shorter than this are kept only for the player's own club.
    LONG_INJURY_DAYS: u16 = 28;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InjuryEntry {
    pub player_id: Id,
    pub club_id: Id,
    pub date: Date,
    pub days: u16,
    pub competition_id: Id,
}

impl InjuryEntry {
    pub fn label(&self) -> &'static str {
        match self.days {
            0..=6 => "Knock",
            7..=20 => "Strain",
            21..=55 => "Muscle tear",
            56..=120 => "Ligament damage",
            _ => "Serious injury",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CardEntry {
    pub player_id: Id,
    pub club_id: Id,
    pub date: Date,
    pub competition_id: Id,
    pub red: bool,
    /// Matches banned as a result (0 for a yellow that brought no ban).
    pub ban: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AwardEntry {
    pub year: i32,
    pub competition_id: Id,
    pub kind: AwardKind,
    pub person: PersonRef,
    pub club_id: Id,
    /// "24 goals", "7.41 average rating".
    pub detail: String,
}

/// A notable match for a club's record book.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchMark {
    pub date: Date,
    pub opponent: Id,
    pub competition_id: Id,
    pub goals_for: u8,
    pub goals_against: u8,
    pub attendance: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubRecords {
    pub biggest_win: Option<MatchMark>,
    pub heaviest_defeat: Option<MatchMark>,
    pub record_attendance: Option<MatchMark>,
    pub most_goals_in_match: Option<MatchMark>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Legend {
    pub club_id: Id,
    pub player_id: Id,
    pub name: String,
    pub inducted: i32,
    pub apps: u16,
    pub goals: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Milestone {
    pub year: i32,
    pub player_id: Id,
    pub club_id: Id,
    pub text: String,
}

/// A club's accounts for one season.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FinanceYear {
    pub year: i32,
    pub income: i64,
    pub expenses: i64,
    pub balance: i64,
    pub debt: i64,
    pub wage_bill_weekly: i64,
    pub transfers_in: i64,
    pub transfers_out: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AttrChange {
    pub date: Date,
    pub attribute: String,
    pub from: u8,
    pub to: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Chronicle {
    #[serde(default)]
    pub injuries: Vec<InjuryEntry>,
    #[serde(default)]
    pub discipline: Vec<CardEntry>,
    #[serde(default)]
    pub awards: Vec<AwardEntry>,
    #[serde(default)]
    pub records: BTreeMap<Id, ClubRecords>,
    #[serde(default)]
    pub hall_of_fame: Vec<Legend>,
    #[serde(default)]
    pub milestones: Vec<Milestone>,
    #[serde(default)]
    pub finances: BTreeMap<Id, Vec<FinanceYear>>,
    /// Attribute changes for the player's own squad, month by month.
    #[serde(default)]
    pub attribute_log: BTreeMap<Id, Vec<AttrChange>>,
    /// Last month's attributes of the own squad, to compare against.
    #[serde(default)]
    pub attribute_snapshot: BTreeMap<Id, BTreeMap<String, u8>>,
}

// ------------------------------------------------------------- per match

/// Notes a match's injuries, cards and records. Called once per result.
pub(super) fn after_match(career: &mut Career, fixture: &Fixture, line: &crate::matchsim::PlayerMatchStats, club_id: Id, ban: u8) {
    let own = club_id == career.club_id;
    if let Some(days) = line.injury_days {
        if own || days >= LONG_INJURY_DAYS() {
            career.chronicle.injuries.push(InjuryEntry { player_id: line.id, club_id, date: fixture.date, days, competition_id: fixture.competition_id });
        }
    }
    if line.red || (own && line.yellow > 0) {
        career.chronicle.discipline.push(CardEntry {
            player_id: line.id,
            club_id,
            date: fixture.date,
            competition_id: fixture.competition_id,
            red: line.red,
            ban,
        });
    }
}

/// Keeps each club's record book up to date.
pub(super) fn record_book(career: &mut Career, fixture: &Fixture, home_goals: u8, away_goals: u8, attendance: u32) {
    for (club, opp, gf, ga) in [(fixture.home, fixture.away, home_goals, away_goals), (fixture.away, fixture.home, away_goals, home_goals)] {
        let mark = MatchMark { date: fixture.date, opponent: opp, competition_id: fixture.competition_id, goals_for: gf, goals_against: ga, attendance };
        let r = career.chronicle.records.entry(club).or_default();
        let margin = |m: &MatchMark| i16::from(m.goals_for) - i16::from(m.goals_against);
        if gf > ga && r.biggest_win.as_ref().is_none_or(|b| margin(&mark) > margin(b) || (margin(&mark) == margin(b) && gf > b.goals_for)) {
            r.biggest_win = Some(mark.clone());
        }
        if ga > gf && r.heaviest_defeat.as_ref().is_none_or(|b| margin(&mark) < margin(b) || (margin(&mark) == margin(b) && ga > b.goals_against)) {
            r.heaviest_defeat = Some(mark.clone());
        }
        if gf >= 5 && r.most_goals_in_match.as_ref().is_none_or(|b| gf > b.goals_for) {
            r.most_goals_in_match = Some(mark.clone());
        }
        if club == fixture.home && !fixture.neutral && attendance > 0 && r.record_attendance.as_ref().is_none_or(|b| attendance > b.attendance) {
            r.record_attendance = Some(mark);
        }
    }
}

// ------------------------------------------------------------- monthly

/// Supporters' confidence follows the league position against what they
/// expect; their mood follows recent form.
pub(super) fn fan_mood(world: &mut World, career: &Career) {
    let mut place: BTreeMap<Id, (u8, usize, Vec<char>)> = BTreeMap::new();
    for &comp in career.season.leagues.keys() {
        let table = career.table(comp);
        let n = table.len();
        for (i, row) in table.into_iter().enumerate() {
            if row.played > 0 {
                place.insert(row.club_id, (i as u8 + 1, n, row.form));
            }
        }
    }
    for club in world.clubs.iter_mut() {
        let Some((pos, size, form)) = place.get(&club.id) else { continue };
        let expected = career.clubs.get(&club.id).map(|c| c.expected_position).filter(|&e| e > 0).unwrap_or((*size as u8).div_ceil(2));
        let f = &mut club.record.supporters.culture;
        let gap = (i32::from(expected) - i32::from(*pos)) as f32 / (*size).max(1) as f32; // +ve: doing better than expected
        let credit = f32::from(super::supporters::credit_in_the_bank(career, club.id));
        let target = (55.0 + gap * 80.0 + credit * 0.4).clamp(5.0, 98.0);
        let now = f32::from(f.confidence.max(1));
        f.confidence = (now + (target - now) * 0.35).round().clamp(1.0, 99.0) as u8;
        let score: i32 = form
            .iter()
            .map(|c| match c {
                'W' => 12,
                'D' => 2,
                _ => -12,
            })
            .sum();
        let buzz = if club.id == career.club_id { i32::from(career.kickfeed.fan_mood) / 3 } else { 0 };
        let memory_pull = i32::from(super::supporters::credit_in_the_bank(career, club.id)) / 2;
        f.sentiment = ((i32::from(f.sentiment) + score + buzz + memory_pull) / 2).clamp(-100, 100) as i8;
    }
}

/// Compares the own squad's attributes with last month's and logs changes.
pub(super) fn track_attributes(world: &World, career: &mut Career) {
    let date = career.date;
    let own: Vec<Id> = world.squad(career.club_id).map(|p| p.id).collect();
    let mut snapshot = BTreeMap::new();
    for id in own {
        let Some(p) = world.player(id) else { continue };
        let Ok(v) = serde_json::to_value(&p.attributes) else { continue };
        let now: BTreeMap<String, u8> = crate::editor::flatten(&v).into_iter().filter_map(|(k, v)| v.as_u64().map(|x| (k, x.min(255) as u8))).collect();
        if let Some(before) = career.chronicle.attribute_snapshot.get(&id) {
            let log = career.chronicle.attribute_log.entry(id).or_default();
            for (k, &to) in &now {
                if let Some(&from) = before.get(k) {
                    if from != to {
                        log.push(AttrChange { date, attribute: k.clone(), from, to });
                    }
                }
            }
            // Keep the last three seasons or so.
            if log.len() > 400 {
                let cut = log.len() - 400;
                log.drain(..cut);
            }
        }
        snapshot.insert(id, now);
    }
    career.chronicle.attribute_snapshot = snapshot;
}

// ------------------------------------------------------------- season end

/// Awards, club accounts, contract clauses, coefficients and reputation
/// drift, after the final tables are settled.
pub(super) fn season_end(world: &mut World, career: &mut Career, record: &SeasonRecord) {
    awards(world, career, record);
    finances(world, career, record.year);
    wage_clauses(world, career, record);
    coefficients(world, career, record.year);
    super::elo::season_end(world, career, record);
    reputation_drift(world, record);
}

/// The league awards for every division that names them, by the shared
/// rules in `extra::awards` (the career's own league gets its review and
/// message there).
fn awards(world: &World, career: &mut Career, record: &SeasonRecord) {
    use super::extra::awards as rules;
    let today = world.today();
    let mut out = Vec::new();
    for (&comp, table) in &career.season.stats {
        let Some(c) = world.competition(comp) else { continue };
        if c.record.detail.awards.is_empty() || !career.season.leagues.contains_key(&comp) {
            continue;
        }
        let wants = |k: AwardKind| c.record.detail.awards.contains(&k);
        let mut push = |kind: AwardKind, person: PersonRef, club: Id, detail: String| {
            out.push(AwardEntry { year: record.year, competition_id: comp, kind, person, club_id: club, detail });
        };
        for kind in [AwardKind::PlayerOfSeason, AwardKind::YoungPlayer, AwardKind::GoldenBoot, AwardKind::Playmaker, AwardKind::GoldenGlove] {
            if wants(kind) {
                if let Some((id, l, detail)) = rules::ranked(world, table, kind, today).into_iter().next() {
                    push(kind, PersonRef { kind: PersonKind::Player, id }, l.club_id, detail);
                }
            }
        }
        if wants(AwardKind::TeamOfSeason) {
            for (id, _, l) in rules::team_of_season(world, table) {
                push(AwardKind::TeamOfSeason, PersonRef { kind: PersonKind::Player, id }, l.club_id, format!("{:.2} average rating", rules::avg(&l)));
            }
        }
        if wants(AwardKind::ManagerOfSeason) {
            let mut places: Vec<(Id, u8)> = record.positions.iter().filter(|(_, (c, _))| *c == comp).map(|(club, (_, p))| (*club, *p)).collect();
            places.sort_by_key(|x| x.1);
            if let Some((m, club, detail)) = rules::managers_ranked(world, career, &places).into_iter().next() {
                push(AwardKind::ManagerOfSeason, PersonRef { kind: PersonKind::Staff, id: m }, club, detail);
            }
        }
    }
    career.chronicle.awards.extend(out);
}

fn finances(world: &World, career: &mut Career, year: i32) {
    let wages: BTreeMap<Id, i64> = {
        let mut m = BTreeMap::new();
        for p in &world.players {
            if let (Some(c), Some(k)) = (p.club_id, &p.contract) {
                *m.entry(c).or_insert(0) += k.wage_weekly;
            }
        }
        m
    };
    for club in &world.clubs {
        let Some(cs) = career.clubs.get(&club.id) else { continue };
        let l = &cs.ledger;
        career.chronicle.finances.entry(club.id).or_default().push(FinanceYear {
            year,
            income: l.income(),
            expenses: l.expenses(),
            balance: club.finances.balance,
            debt: club.finances.total_debt(),
            wage_bill_weekly: wages.get(&club.id).copied().unwrap_or(0),
            transfers_in: l.transfers_in,
            transfers_out: l.transfers_out,
        });
    }
}

/// Promotion rises, relegation cuts and the release fees that come alive on
/// relegation or a missed promotion.
fn wage_clauses(world: &mut World, career: &mut Career, record: &SeasonRecord) {
    let tier: BTreeMap<Id, u8> = world.clubs.iter().map(|c| (c.id, c.tier)).collect();
    // A conditional release fee stays open through the summer window.
    let open_until = crate::date::Date::new(record.year + 1, 8, 31);
    let season_end_cutoff = crate::date::Date::new(record.year + 1, 7, 1);
    let mut notes = Vec::new();
    for p in world.players.iter_mut() {
        // The contract is with the parent club while he is out on loan.
        let Some(club) = p.loan.as_ref().map(|l| l.parent_id).or(p.club_id) else { continue };
        let Some(c) = p.contract.as_mut() else { continue };
        let cl = c.terms.clauses.clone();
        // Contracts expiring right at season end without an extension option do
        // not trigger next-season wage rises, cuts, or summer release clauses.
        if c.expires < season_end_cutoff && cl.club_option_years == 0 && cl.player_option_years == 0 {
            continue;
        }
        let name = p.person.display_name();
        let promoted = record.promoted.contains(&club);
        let relegated = record.relegated.contains(&club);
        if promoted && cl.promotion_rise_pct > 0 {
            c.wage_weekly += c.wage_weekly * i64::from(cl.promotion_rise_pct) / 100;
            if club == career.club_id {
                notes.push(format!("{name}'s wage rises {}% for promotion.", cl.promotion_rise_pct));
            }
        }
        if relegated && cl.relegation_cut_pct > 0 {
            c.wage_weekly -= c.wage_weekly * i64::from(cl.relegation_cut_pct.min(90)) / 100;
            if club == career.club_id {
                notes.push(format!("{name}'s wage falls {}% after relegation.", cl.relegation_cut_pct));
            }
        }
        let fee = if relegated {
            cl.release_on_relegation
        } else if !promoted && tier.get(&club).is_some_and(|&t| t > 1) {
            cl.release_non_promotion
        } else {
            None
        };
        if let Some(fee) = fee {
            if c.release_clause.is_none_or(|r| fee < r) {
                c.terms.clauses.live_release = Some(fee);
                c.terms.clauses.live_release_until = Some(open_until);
                if club == career.club_id {
                    notes.push(format!(
                        "{name} can now leave for {} under a release clause, until {}.",
                        super::market::money(fee),
                        crate::talk::day_text(open_until)
                    ));
                }
            }
        }
    }
    if !notes.is_empty() && career.seat.at_club() {
        career.message("Club secretary", "Contract clauses triggered", notes.join("\n"));
    }
}

/// European club points and association coefficients (five seasons).
fn coefficients(world: &mut World, career: &mut Career, year: i32) {
    super::euro::record_season(world, career, year);
}

/// Nations and competitions gain or lose a point of reputation a season,
/// following their clubs: nations by coefficient against the others in
/// Europe, leagues by the average standing of their clubs.
fn reputation_drift(world: &mut World, record: &SeasonRecord) {
    let ranked: Vec<(String, f32)> = {
        let mut v: Vec<(String, f32)> = world
            .nations
            .iter()
            .filter(|n| n.record.profile.coefficient_history.last().is_some_and(|h| h.0 == record.year))
            .map(|n| (n.code.clone(), n.record.profile.coefficient))
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    };
    let n = ranked.len();
    if n >= 2 {
        let mut by_rep: Vec<(String, u8)> =
            world.nations.iter().filter(|x| ranked.iter().any(|r| r.0 == x.code)).map(|x| (x.code.clone(), x.record.reputation)).collect();
        by_rep.sort_by(|a, b| b.1.cmp(&a.1));
        for (i, (code, _)) in ranked.iter().enumerate() {
            let expected = by_rep.iter().position(|x| &x.0 == code).unwrap_or(i);
            if let Some(nation) = world.nations.iter_mut().find(|x| &x.code == code) {
                let rep = &mut nation.record.reputation;
                if i + 2 <= expected {
                    *rep = (*rep + 1).min(99);
                } else if i >= expected + 2 {
                    *rep = rep.saturating_sub(1).max(1);
                }
            }
        }
    }
    let club_rep: BTreeMap<Id, u8> = world.clubs.iter().map(|c| (c.id, c.reputation)).collect();
    for c in world.competitions.iter_mut().filter(|c| c.kind == crate::model::CompetitionKind::League && !c.club_ids.is_empty()) {
        let avg = c.club_ids.iter().filter_map(|id| club_rep.get(id)).map(|&r| u32::from(r)).sum::<u32>() / c.club_ids.len() as u32;
        // A league stands a little above its average club.
        let target = (avg + 8).min(99) as u8;
        let rep = &mut c.record.reputation;
        if *rep + 3 < target {
            *rep += 1;
        } else if *rep > target + 3 {
            *rep -= 1;
        }
    }
}

// ------------------------------------------------------------- new season

/// Milestones and hall of fame entries from the season just archived.
pub(super) fn after_archive(world: &mut World, career: &mut Career, year: i32) {
    let mut notes = Vec::new();
    for (&pid, seasons) in &career.player_history {
        let Some(this) = seasons.iter().filter(|s| s.year == year).max_by_key(|s| s.apps) else { continue };
        let club_id = this.club_id;
        let total_apps: u32 = seasons.iter().map(|s| u32::from(s.apps)).sum();
        let total_goals: u32 = seasons.iter().map(|s| u32::from(s.goals)).sum();
        let season_apps: u32 = seasons.iter().filter(|s| s.year == year).map(|s| u32::from(s.apps)).sum();
        let season_goals: u32 = seasons.iter().filter(|s| s.year == year).map(|s| u32::from(s.goals)).sum();
        let name = world
            .player(pid)
            .map(|p| p.person.display_name())
            .or_else(|| career.departed.get(&pid).cloned())
            .or_else(|| career.statlab.names.get(&pid).cloned())
            .unwrap_or_else(|| format!("Player #{pid}"));
        let mut marks = Vec::new();
        for m in [100, 200, 300, 400, 500, 600] {
            if total_apps >= m && total_apps - season_apps < m {
                marks.push(format!("{name} passed {m} career appearances."));
            }
        }
        for m in [50, 100, 150, 200, 250, 300] {
            if total_goals >= m && total_goals - season_goals < m {
                marks.push(format!("{name} reached {m} career goals."));
            }
        }
        for text in marks {
            if club_id == career.club_id {
                notes.push(text.clone());
            }
            career.chronicle.milestones.push(Milestone { year, player_id: pid, club_id, text });
        }
        // The hall of fame: long service or a lot of goals for one club.
        let mut at: BTreeMap<Id, (u16, u16)> = BTreeMap::new();
        for s in seasons {
            let e = at.entry(s.club_id).or_default();
            e.0 += s.apps;
            e.1 += s.goals;
        }
        for (club, (apps, goals)) in at {
            if (apps >= 250 || goals >= 100) && !career.chronicle.hall_of_fame.iter().any(|l| l.club_id == club && l.player_id == pid) {
                career.chronicle.hall_of_fame.push(Legend { club_id: club, player_id: pid, name: name.clone(), inducted: year, apps, goals });
                if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                    if !c.record.heritage.legends.contains(&name) {
                        c.record.heritage.legends.push(name.clone());
                    }
                }
                if club == career.club_id {
                    notes.push(format!("{name} enters the club's hall of fame ({apps} appearances, {goals} goals)."));
                }
            }
        }
    }
    if !notes.is_empty() && career.seat.at_club() {
        career.message("Club historian", "Milestones", notes.join("\n"));
    }
}

// ------------------------------------------------------------- display

use crate::database::Fact;

fn add(out: &mut Vec<Fact>, group: &str, label: impl Into<String>, value: impl Into<String>) {
    let value = value.into();
    if !value.is_empty() {
        out.push(Fact { group: group.into(), label: label.into(), value });
    }
}

/// Honours, milestones, injuries, cards and attribute changes for a player.
pub fn player_facts(world: &World, career: &Career, player_id: Id) -> Vec<Fact> {
    let ch = &career.chronicle;
    let comp = |id: Id| world.competition(id).map(|c| c.short_name.clone()).unwrap_or_default();
    let club = |id: Id| world.club(id).map(|c| c.short_name.clone()).unwrap_or_default();
    let mut out = Vec::new();
    for a in ch.awards.iter().filter(|a| a.person.kind == PersonKind::Player && a.person.id == player_id) {
        add(&mut out, "Honours", format!("{} {}", a.year, a.kind.label()), format!("{}, {} ({})", comp(a.competition_id), club(a.club_id), a.detail));
    }
    out.extend(super::extra::gala::player_global_facts(career, player_id));
    for l in ch.hall_of_fame.iter().filter(|l| l.player_id == player_id) {
        add(&mut out, "Honours", format!("Hall of fame, {}", club(l.club_id)), format!("Inducted {} ({} appearances, {} goals)", l.inducted, l.apps, l.goals));
    }
    for m in ch.milestones.iter().filter(|m| m.player_id == player_id) {
        add(&mut out, "Honours", format!("{} milestone", m.year), m.text.clone());
    }
    for (i, inj) in ch.injuries.iter().filter(|x| x.player_id == player_id).rev().take(8).enumerate() {
        add(&mut out, "Medical history", format!("{} #{}", inj.date, i + 1), format!("{}, {} days out ({})", inj.label(), inj.days, comp(inj.competition_id)));
    }
    let cards: Vec<&CardEntry> = ch.discipline.iter().filter(|x| x.player_id == player_id).collect();
    if !cards.is_empty() {
        let reds = cards.iter().filter(|c| c.red).count();
        add(&mut out, "Discipline", "Logged cards", format!("{} yellow, {reds} red", cards.len() - reds));
        let bans: u32 = cards.iter().map(|c| u32::from(c.ban)).sum();
        if bans > 0 {
            add(&mut out, "Discipline", "Matches banned", bans.to_string());
        }
        for c in cards.iter().filter(|c| c.red).rev().take(4) {
            add(&mut out, "Discipline", format!("Red card, {}", c.date), format!("{}, {}-match ban", comp(c.competition_id), c.ban));
        }
    }
    if let Some(log) = ch.attribute_log.get(&player_id) {
        for c in log.iter().rev().take(10) {
            let arrow = if c.to > c.from { "up" } else { "down" };
            add(&mut out, "Development", format!("{} {}", c.date, crate::editor::flatten_label(&c.attribute)), format!("{arrow} {} to {}", c.from, c.to));
        }
    }
    out
}

/// Record book, global rankings, hall of fame and money history for a club.
pub fn club_facts(world: &World, career: &Career, club_id: Id) -> Vec<Fact> {
    let ch = &career.chronicle;
    let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    let mut out = Vec::new();
    if !world.is_reserve_club(club_id) {
        let elo_val = super::elo::rating(world, career, club_id);
        let elo_rank = super::elo::rank_of(world, career, club_id).map(|r| format!(" (#{r} world)")).unwrap_or_default();
        let peak = career.club_elo.clubs.get(&club_id).map(|e| e.peak).unwrap_or(elo_val);
        add(&mut out, "Rankings", "Global Club Elo", format!("{elo_val:.1}{elo_rank} · peak {peak:.1}"));
        let coeff = super::euro::club_coefficient(world, career, club_id);
        if coeff > 0.0 {
            add(&mut out, "Rankings", "European club coefficient", format!("{coeff:.3}"));
        }
    }
    if let Some(r) = ch.records.get(&club_id) {
        let show = |m: &MatchMark| format!("{}-{} v {}, {}", m.goals_for, m.goals_against, name(m.opponent), m.date);
        add(&mut out, "Records", "Biggest win", r.biggest_win.as_ref().map(show).unwrap_or_default());
        add(&mut out, "Records", "Heaviest defeat", r.heaviest_defeat.as_ref().map(show).unwrap_or_default());
        add(&mut out, "Records", "Most goals in a match", r.most_goals_in_match.as_ref().map(show).unwrap_or_default());
        add(
            &mut out,
            "Records",
            "Record crowd",
            r.record_attendance.as_ref().map(|m| format!("{} v {}, {}", m.attendance, name(m.opponent), m.date)).unwrap_or_default(),
        );
    }
    // Most appearances and goals for the club across the career.
    let mut apps: Vec<(Id, u32, u32)> = career
        .player_history
        .iter()
        .map(|(&id, seasons)| {
            let (a, g) = seasons.iter().filter(|s| s.club_id == club_id).fold((0u32, 0u32), |(a, g), s| (a + u32::from(s.apps), g + u32::from(s.goals)));
            (id, a, g)
        })
        .filter(|x| x.1 > 0)
        .collect();
    let pname = |id: Id| {
        world
            .player(id)
            .map(|p| p.person.display_name())
            .unwrap_or_else(|| career.player_name(world, id))
    };
    apps.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    if let Some(top) = apps.first() {
        add(&mut out, "Records", "Most appearances", format!("{} ({})", pname(top.0), top.1));
    }
    apps.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    if let Some(top) = apps.first().filter(|t| t.2 > 0) {
        add(&mut out, "Records", "Top scorer", format!("{} ({})", pname(top.0), top.2));
    }
    for l in ch.hall_of_fame.iter().filter(|l| l.club_id == club_id) {
        add(&mut out, "Hall of fame", l.name.clone(), format!("Inducted {}, {} appearances, {} goals", l.inducted, l.apps, l.goals));
    }
    let money = super::market::money;
    if let Some(years) = ch.finances.get(&club_id) {
        for y in years.iter().rev().take(5) {
            add(
                &mut out,
                "Finance history",
                y.year.to_string(),
                format!("Income {}, spending {}, balance {}, debt {}", money(y.income), money(y.expenses), money(y.balance), money(y.debt)),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{new_career, Seat};
    use crate::date::Date;
    use crate::model::{Loan, LoanClauses, SquadRole};
    use crate::{generate, Pack};

    #[test]
    fn wage_clauses_use_parent_club_for_loaned_players() {
        let pack = Pack::england();
        let mut world = generate(&pack, 115);
        let parent = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
        let borrower = world.clubs.iter().find(|c| c.id != parent && c.tier == 2).unwrap().id;
        let mut career = new_career(&mut world, parent, Seat::club(true, true)).unwrap();

        let pid = world.squad(parent).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
        let orig_wage = {
            let p = world.players.iter_mut().find(|x| x.id == pid).unwrap();
            p.club_id = Some(borrower);
            p.loan = Some(Loan {
                parent_id: parent,
                until: Date::new(career.season.year + 1, 6, 30),
                wage_pct: 50,
                option_to_buy: None,
                clauses: LoanClauses::default(),
            });
            let c = p.contract.as_mut().unwrap();
            c.expires = Date::new(career.season.year + 2, 6, 30);
            c.wage_weekly = 10_000;
            c.release_clause = None;
            c.terms.clauses.promotion_rise_pct = 20;
            c.terms.clauses.relegation_cut_pct = 25;
            c.terms.clauses.release_on_relegation = Some(1_000_000);
            c.wage_weekly
        };

        // Case 1: Borrower is relegated while parent is promoted -> parent's promotion rise triggers,
        // NOT borrower's relegation cut or relegation release clause.
        let rec = SeasonRecord {
            year: career.season.year,
            champions: vec![],
            cup_winners: vec![],
            promoted: vec![parent],
            relegated: vec![borrower],
            user_club: 0,
            user_competition: 0,
            user_position: 1,
            ledger: Default::default(),
            positions: Default::default(),
        };
        wage_clauses(&mut world, &mut career, &rec);

        let c = world.player(pid).unwrap().contract.as_ref().unwrap();
        assert_eq!(c.wage_weekly, orig_wage + orig_wage * 20 / 100, "parent promotion rise should apply");
        assert!(c.release_clause.is_none(), "borrower relegation must not trigger parent player's relegation release clause");
    }

    #[test]
    fn wage_clauses_skips_expiring_contracts_without_options() {
        let pack = Pack::england();
        let mut world = generate(&pack, 116);
        let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
        let mut career = new_career(&mut world, club, Seat::club(true, true)).unwrap();

        let pids: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).take(2).map(|p| p.id).collect();
        let expiring = pids[0];
        let with_option = pids[1];

        for &(pid, opt) in &[(expiring, 0u8), (with_option, 1u8)] {
            let p = world.players.iter_mut().find(|x| x.id == pid).unwrap();
            let c = p.contract.as_mut().unwrap();
            c.expires = Date::new(career.season.year + 1, 6, 30);
            c.wage_weekly = 10_000;
            c.release_clause = None;
            c.terms.clauses.promotion_rise_pct = 20;
            c.terms.clauses.release_on_relegation = Some(500_000);
            c.terms.clauses.club_option_years = opt;
            c.terms.clauses.player_option_years = 0;
            c.terms.clauses.live_release = None;
            c.terms.clauses.live_release_until = None;
        }

        let rec = SeasonRecord {
            year: career.season.year,
            champions: vec![],
            cup_winners: vec![],
            promoted: vec![club],
            relegated: vec![],
            user_club: 0,
            user_competition: 0,
            user_position: 1,
            ledger: Default::default(),
            positions: Default::default(),
        };
        wage_clauses(&mut world, &mut career, &rec);

        assert_eq!(
            world.player(expiring).unwrap().contract.as_ref().unwrap().wage_weekly,
            10_000,
            "expiring contract without extension option must not trigger next-season promotion rise"
        );
        assert_eq!(
            world.player(with_option).unwrap().contract.as_ref().unwrap().wage_weekly,
            12_000,
            "expiring contract with extension option should still trigger promotion rise"
        );
    }
}

