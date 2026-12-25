//! End-of-season awards and the season in review.
//!
//! The award rules live here and are shared with the history book
//! (`chronicle`) and the analytics hub, so every screen names the same
//! winners. At the season's end the career keeps a review of its own season:
//! where the club finished against the board's target, the cup runs, the
//! best results, the club's own awards, the league's awards with their
//! shortlists, and the team of the season.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{act, card, cards, ccell, cell, fact, facts, note, pcell, row, tab, table, toned, Block, Card, Page, Row};
use crate::career::{ordinal, Career, FixtureKind, SeasonRecord, StatLine};
use crate::date::Date;
use crate::model::{AwardKind, Id, Position, StaffRole, World};

crate::knobs! {
    KNOBS in "awards", group "board", section "Season awards";
    /// A player must have played at least this share of the most appearances in the division to be up for the rating awards.
    pub REGULAR_SHARE: f32 = 0.5;
    /// ... and at least this many games.
    pub MIN_APPS: u16 = 5;
    /// Oldest age for the young player award.
    pub YOUNG_AGE: u32 = 21;
    /// Nominees on each shortlist (the winner first).
    pub SHORTLIST: usize = 3;
    /// Manager of the season: the champion's manager gets this much on top of beating expectations (a share of the division).
    pub MANAGER_TITLE_BONUS: f32 = 0.25;
    /// Season reviews kept.
    pub KEEP_SEASONS: usize = 40;
}

pub type StatTable = BTreeMap<Id, StatLine>;

pub fn avg(l: &StatLine) -> f32 {
    l.rating_sum / f32::from(l.apps.max(1))
}

fn regular(most: u16, l: &StatLine) -> bool {
    f32::from(l.apps) >= f32::from(most) * REGULAR_SHARE() && l.apps >= MIN_APPS()
}

/// The player awards' nominees, best first: (player, his line, why).
pub fn ranked(world: &World, table: &StatTable, kind: AwardKind, today: Date) -> Vec<(Id, StatLine, String)> {
    let most = table.values().map(|l| l.apps).max().unwrap_or(0);
    let young = |id: Id| world.player(id).is_some_and(|p| p.person.birth_date.age_on(today) <= YOUNG_AGE());
    let keeper = |id: Id| world.player(id).is_some_and(|p| p.position == Position::GK);
    let (filter, key, detail): (Box<dyn Fn(Id, &StatLine) -> bool>, Box<dyn Fn(&StatLine) -> f32>, Box<dyn Fn(&StatLine) -> String>) = match kind {
        AwardKind::PlayerOfSeason => (Box::new(|_, l| regular(most, l)), Box::new(avg), Box::new(|l| format!("{:.2} average rating", avg(l)))),
        AwardKind::YoungPlayer => (Box::new(|id, l| regular(most, l) && young(id)), Box::new(avg), Box::new(|l| format!("{:.2} average rating", avg(l)))),
        AwardKind::GoldenBoot => (
            Box::new(|_, l| l.goals > 0),
            Box::new(|l| f32::from(l.goals) * 1000.0 - l.minutes as f32 / 1000.0),
            Box::new(|l| format!("{} goal{}", l.goals, if l.goals == 1 { "" } else { "s" })),
        ),
        AwardKind::Playmaker => (
            Box::new(|_, l| l.assists > 0),
            Box::new(|l| f32::from(l.assists) * 1000.0 - l.minutes as f32 / 1000.0),
            Box::new(|l| format!("{} assist{}", l.assists, if l.assists == 1 { "" } else { "s" })),
        ),
        AwardKind::GoldenGlove => (
            Box::new(|id, l| keeper(id) && l.clean_sheets > 0),
            Box::new(|l| f32::from(l.clean_sheets) * 100.0 + avg(l)),
            Box::new(|l| format!("{} clean sheet{}", l.clean_sheets, if l.clean_sheets == 1 { "" } else { "s" })),
        ),
        _ => return Vec::new(),
    };
    let mut v: Vec<(Id, &StatLine, f32)> = table.iter().filter(|(id, l)| filter(**id, l)).map(|(id, l)| (*id, l, key(l))).collect();
    v.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    v.into_iter().map(|(id, l, _)| (id, l.clone(), detail(l))).collect()
}

/// Which line of the team a position plays in (0 keeper .. 3 forwards).
pub fn line_of(pos: Position) -> usize {
    match pos {
        Position::GK => 0,
        Position::LB | Position::CB | Position::RB => 1,
        Position::DM | Position::CM | Position::AM => 2,
        Position::LW | Position::ST | Position::RW => 3,
    }
}

/// The division's eleven: a goalkeeper, four defenders, three midfielders
/// and three forwards, the regulars with the best average rating.
pub fn team_of_season(world: &World, table: &StatTable) -> Vec<(Id, usize, StatLine)> {
    let most = table.values().map(|l| l.apps).max().unwrap_or(0);
    let mut out = Vec::new();
    for (line, n) in [(0usize, 1usize), (1, 4), (2, 3), (3, 3)] {
        let mut v: Vec<(Id, &StatLine)> = table
            .iter()
            .filter(|(id, l)| regular(most, l) && world.player(**id).is_some_and(|p| line_of(p.position) == line))
            .map(|(id, l)| (*id, l))
            .collect();
        v.sort_by(|a, b| avg(b.1).total_cmp(&avg(a.1)).then(a.0.cmp(&b.0)));
        out.extend(v.into_iter().take(n).map(|(id, l)| (id, line, l.clone())));
    }
    out
}

/// Manager of the season, best first: (manager, club, why). Judged on how far
/// each club finished above (or below) what was expected of it, with a bonus
/// for the title. `places` is every club's final position.
pub fn managers_ranked(world: &World, career: &Career, places: &[(Id, u8)]) -> Vec<(Id, Id, String)> {
    let size = places.len().max(1);
    let mut v: Vec<(Id, Id, String, f32)> = places
        .iter()
        .filter_map(|&(club, pos)| {
            let m = world.staff.iter().find(|s| s.club_id == Some(club) && s.role == StaffRole::Manager)?;
            let expected = career.clubs.get(&club).map(|c| c.expected_position).filter(|&e| e > 0).unwrap_or((size as u8).div_ceil(2));
            let mut score = (f32::from(expected) - f32::from(pos)) / size as f32;
            if pos == 1 {
                score += MANAGER_TITLE_BONUS();
            }
            let why = if pos == 1 {
                format!("League champions (expected {})", ordinal(expected))
            } else {
                format!("Finished {}, expected {}", ordinal(pos), ordinal(expected))
            };
            Some((m.id, club, why, score))
        })
        .collect();
    v.sort_by(|a, b| b.3.total_cmp(&a.3).then(a.1.cmp(&b.1)));
    v.into_iter().map(|(m, c, w, _)| (m, c, w)).collect()
}

// ------------------------------------------------------------- the review

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Nominee {
    #[serde(default)]
    pub player: Option<Id>,
    #[serde(default)]
    pub staff: Option<Id>,
    pub name: String,
    pub club: Id,
    #[serde(default)]
    pub nation: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AwardLine {
    pub title: String,
    /// The winner first.
    pub shortlist: Vec<Nominee>,
}

impl AwardLine {
    pub fn winner(&self) -> Option<&Nominee> {
        self.shortlist.first()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Pick {
    pub player: Id,
    pub name: String,
    pub club: Id,
    #[serde(default)]
    pub nation: String,
    pub position: String,
    /// 0 keeper .. 3 forwards.
    pub line: u8,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CupRun {
    pub competition: Id,
    pub name: String,
    pub reached: String,
    pub won: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Review {
    pub year: i32,
    pub club: Id,
    pub competition: Id,
    pub competition_name: String,
    pub position: u8,
    pub size: u8,
    pub expected: u8,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub points: u16,
    #[serde(default)]
    pub champion: Option<Id>,
    #[serde(default)]
    pub promoted: bool,
    #[serde(default)]
    pub relegated: bool,
    #[serde(default)]
    pub cups: Vec<CupRun>,
    #[serde(default)]
    pub biggest_win: String,
    #[serde(default)]
    pub worst_defeat: String,
    #[serde(default)]
    pub unbeaten_run: u16,
    #[serde(default)]
    pub clean_sheets: u16,
    /// The league's awards.
    #[serde(default)]
    pub awards: Vec<AwardLine>,
    #[serde(default)]
    pub team: Vec<Pick>,
    /// The club's own awards.
    #[serde(default)]
    pub club_awards: Vec<AwardLine>,
    /// One line for the season ("Promoted as runners-up").
    pub headline: String,
    /// The season told in a few sentences.
    #[serde(default)]
    pub story: Vec<String>,
    /// Above, on or below the board's target: "good", "" or "bad".
    #[serde(default)]
    pub verdict: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MonthlyAward {
    pub month: String,
    pub competition: String,
    pub award: String,
    pub winner: String,
    pub club: String,
    pub detail: String,
    #[serde(default)]
    pub player_id: Option<Id>,
    #[serde(default)]
    pub club_id: Option<Id>,
    #[serde(default)]
    pub year: i32,
    #[serde(default)]
    pub month_num: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Awards {
    #[serde(default)]
    pub reviews: Vec<Review>,
    #[serde(default)]
    pub monthly: Vec<MonthlyAward>,
    #[serde(default)]
    pub global: super::gala::GlobalAwards,
}

fn player_name(world: &World, career: &Career, id: Id) -> String {
    career.player_name(world, id)
}

fn staff_name(world: &World, id: Id) -> String {
    world.staff.iter().find(|s| s.id == id).map(|s| s.person.full_name()).unwrap_or_else(|| "Unknown".into())
}

fn club_short(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.short_name.clone()).unwrap_or_default()
}

const PLAYER_AWARDS: [AwardKind; 5] = [AwardKind::PlayerOfSeason, AwardKind::YoungPlayer, AwardKind::GoldenBoot, AwardKind::Playmaker, AwardKind::GoldenGlove];

/// The league's awards from a stats table (and final places, for the
/// manager award; empty during the season).
fn league_awards(world: &World, career: &Career, table: &StatTable, places: &[(Id, u8)], today: Date) -> Vec<AwardLine> {
    let n = SHORTLIST();
    let mut out: Vec<AwardLine> = PLAYER_AWARDS
        .iter()
        .map(|&k| AwardLine {
            title: k.label().to_string(),
            shortlist: ranked(world, table, k, today)
                .into_iter()
                .take(n)
                .map(|(id, l, d)| Nominee { player: Some(id), staff: None, name: player_name(world, career, id), club: l.club_id, nation: String::new(), detail: d })
                .collect(),
        })
        .collect();
    if !places.is_empty() {
        out.insert(
            1,
            AwardLine {
                title: AwardKind::ManagerOfSeason.label().to_string(),
                shortlist: managers_ranked(world, career, places)
                    .into_iter()
                    .take(n)
                    .map(|(m, c, d)| Nominee { player: None, staff: Some(m), name: staff_name(world, m), club: c, nation: String::new(), detail: d })
                    .collect(),
            },
        );
    }
    out.retain(|a| !a.shortlist.is_empty());
    out
}

fn picks(world: &World, career: &Career, table: &StatTable) -> Vec<Pick> {
    team_of_season(world, table)
        .into_iter()
        .map(|(id, line, l)| Pick {
            player: id,
            name: player_name(world, career, id),
            club: l.club_id,
            nation: String::new(),
            position: world.player(id).map(|p| format!("{:?}", p.position)).unwrap_or_default(),
            line: line as u8,
            detail: format!("{:.2} in {} games", avg(&l), l.apps),
        })
        .collect()
}

/// The club's players' numbers over every competition.
fn club_table(career: &Career, club: Id) -> StatTable {
    let mut t: StatTable = BTreeMap::new();
    for comp in career.season.stats.values() {
        for (id, l) in comp.iter().filter(|(_, l)| l.club_id == club) {
            let e = t.entry(*id).or_insert_with(|| StatLine { club_id: club, ..Default::default() });
            e.apps += l.apps;
            e.starts += l.starts;
            e.minutes += l.minutes;
            e.goals += l.goals;
            e.assists += l.assists;
            e.rating_sum += l.rating_sum;
            e.yellow += l.yellow;
            e.red += l.red;
            e.clean_sheets += l.clean_sheets;
            e.best += l.best;
        }
    }
    t
}

fn club_awards(world: &World, club: Id, career: &Career, today: Date) -> Vec<AwardLine> {
    let t = club_table(career, club);
    let n = SHORTLIST();
    let line = |title: &str, kind: AwardKind| AwardLine {
        title: title.into(),
        shortlist: ranked(world, &t, kind, today)
            .into_iter()
            .take(n)
            .map(|(id, _, d)| Nominee { player: Some(id), staff: None, name: player_name(world, career, id), club, nation: String::new(), detail: d })
            .collect(),
    };
    let mut apps: Vec<(&Id, &StatLine)> = t.iter().filter(|(_, l)| l.apps > 0).collect();
    apps.sort_by(|a, b| b.1.apps.cmp(&a.1.apps).then(b.1.minutes.cmp(&a.1.minutes)).then(a.0.cmp(b.0)));
    let mut out = vec![
        line("Club player of the season", AwardKind::PlayerOfSeason),
        line("Young player of the season", AwardKind::YoungPlayer),
        line("Top scorer", AwardKind::GoldenBoot),
        line("Most assists", AwardKind::Playmaker),
        AwardLine {
            title: "Most appearances".into(),
            shortlist: apps
                .into_iter()
                .take(n)
                .map(|(id, l)| Nominee {
                    player: Some(*id),
                    staff: None,
                    name: player_name(world, career, *id),
                    club,
                    nation: String::new(),
                    detail: format!("{} games, {} minutes", l.apps, l.minutes),
                })
                .collect(),
        },
    ];
    out.retain(|a| !a.shortlist.is_empty());
    out
}

fn result_line(world: &World, f: &crate::career::Fixture, club: Id) -> (i32, i32, String) {
    let r = f.result.as_ref().unwrap();
    let home = f.home == club;
    let (us, them) = if home { (i32::from(r.home_goals), i32::from(r.away_goals)) } else { (i32::from(r.away_goals), i32::from(r.home_goals)) };
    let opp = if home { f.away } else { f.home };
    let comp = world.competition(f.competition_id).map(|c| c.short_name.clone()).unwrap_or_default();
    (us, them, format!("{us}–{them} {} {} ({comp}, {})", if home { "v" } else { "at" }, club_short(world, opp), crate::talk::day_text(f.date)))
}

/// Daily awards hook (Ballon d'Or 30-man shortlist in early September & Gala on last Monday of October).
pub fn daily(world: &World, career: &mut Career) {
    super::gala::daily(world, career);
}

/// Builds global/continental awards and the season's review for the career club.
/// Runs at the rollover, after the history book's awards.
pub fn season_closed(world: &World, career: &mut Career, record: &SeasonRecord) {
    // Global awards (European Golden Shoe, continental cup awards, Ballon d'Or cycle snapshot)
    // run regardless of the player's seat.
    super::gala::season_closed(world, career, record);
    if !career.seat.at_club() {
        return;
    }
    let club = career.club_id;
    let comp = record.user_competition;
    let today = career.date;
    let mut places: Vec<(Id, u8)> = record.positions.iter().filter(|(_, (c, _))| *c == comp).map(|(club, (_, p))| (*club, *p)).collect();
    places.sort_by_key(|x| x.1);
    let table = career.table(comp);
    let Some(me) = table.iter().find(|r| r.club_id == club).cloned() else { return };
    let position = record.user_position.max(1);
    let size = table.len() as u8;
    let expected = career.clubs.get(&club).map(|c| c.expected_position).filter(|&e| e > 0).unwrap_or(size.div_ceil(2));
    let stats = career.season.stats.get(&comp).cloned().unwrap_or_default();
    let comp_name = world.competition(comp).map(|c| c.name.clone()).unwrap_or_default();
    let champion = record.champions.iter().find(|(c, _)| *c == comp).map(|(_, w)| *w);

    // Cup runs.
    let mut by_comp: BTreeMap<Id, Vec<&crate::career::Fixture>> = BTreeMap::new();
    for f in career
        .season
        .fixtures
        .iter()
        .filter(|f| (f.home == club || f.away == club) && f.result.is_some() && matches!(f.kind, FixtureKind::Cup | FixtureKind::Playoff))
    {
        by_comp.entry(f.competition_id).or_default().push(f);
    }
    let mut cups: Vec<CupRun> = by_comp
        .iter()
        .map(|(&c, fs)| {
            let last = fs.iter().max_by_key(|f| (f.date, f.id)).unwrap();
            let playoff = last.kind == FixtureKind::Playoff;
            let won = record.cup_winners.iter().any(|&(cc, w)| cc == c && w == club)
                || (playoff && record.promoted.contains(&club) && last.round_name.to_lowercase().contains("final"));
            let name = if playoff {
                format!("{} play-offs", world.competition(c).map(|x| x.short_name.clone()).unwrap_or_default())
            } else {
                world.competition(c).map(|x| x.name.clone()).unwrap_or_default()
            };
            let reached = if won {
                "Winners".to_string()
            } else if last.round_name.eq_ignore_ascii_case("final") {
                "Runners-up".to_string()
            } else if last.round_name.to_lowercase().starts_with("round") || last.round_name.to_lowercase().starts_with("group") {
                format!("Reached {}", last.round_name)
            } else {
                format!("Reached the {}", last.round_name.to_lowercase())
            };
            CupRun { competition: c, name, reached, won }
        })
        .collect();
    cups.sort_by(|a, b| b.won.cmp(&a.won).then(a.name.cmp(&b.name)));

    // Best and worst results, unbeaten run, clean sheets.
    let mut mine: Vec<&crate::career::Fixture> =
        career.season.fixtures.iter().filter(|f| (f.home == club || f.away == club) && f.result.is_some() && f.kind != FixtureKind::Friendly).collect();
    mine.sort_by_key(|f| (f.date, f.id));
    let mut best: Option<(i32, i32, String)> = None;
    let mut worst: Option<(i32, i32, String)> = None;
    let (mut run, mut longest, mut sheets) = (0u16, 0u16, 0u16);
    for f in &mine {
        let (us, them, text) = result_line(world, f, club);
        if us > them && best.as_ref().is_none_or(|b| (us - them, us) > (b.0 - b.1, b.0)) {
            best = Some((us, them, text.clone()));
        }
        if us < them && worst.as_ref().is_none_or(|w| (them - us, them) > (w.1 - w.0, w.1)) {
            worst = Some((us, them, text));
        }
        if us < them {
            run = 0;
        } else {
            run += 1;
            longest = longest.max(run);
        }
        if them == 0 {
            sheets += 1;
        }
    }

    let awards = league_awards(world, career, &stats, &places, today);
    let team = picks(world, career, &stats);
    let club_awards = club_awards(world, club, career, today);
    let promoted = record.promoted.contains(&club);
    let relegated = record.relegated.contains(&club);
    let short = club_short(world, club);

    let headline = if champion == Some(club) {
        format!("Champions of {comp_name}!")
    } else if promoted {
        format!("Promoted from {comp_name} after finishing {}", ordinal(position))
    } else if relegated {
        format!("Relegated from {comp_name} after finishing {}", ordinal(position))
    } else {
        format!("Finished {} in {comp_name}", ordinal(position))
    };
    let verdict = if position < expected {
        "good"
    } else if position == expected {
        ""
    } else {
        "bad"
    };
    let mut story = Vec::new();
    story.push(format!(
        "{short} finished {} of {size}, {} the board's target of {}: {} won, {} drawn, {} lost, {} points, {} scored and {} conceded.",
        ordinal(position),
        match verdict {
            "good" => "ahead of",
            "" => "exactly on",
            _ => "behind",
        },
        ordinal(expected),
        me.won,
        me.drawn,
        me.lost,
        me.points,
        me.goals_for,
        me.goals_against
    ));
    if let Some(c) = champion.filter(|&c| c != club) {
        story.push(format!("{} won the title.", club_short(world, c)));
    }
    for c in &cups {
        story.push(if c.won { format!("Won the {}.", c.name) } else { format!("{}: {}.", c.name, c.reached) });
    }
    if let Some(top) = club_awards.iter().find(|a| a.title == "Top scorer").and_then(|a| a.winner()) {
        story.push(format!("{} was the top scorer with {} in all competitions.", top.name, top.detail));
    }
    let ours: Vec<String> =
        awards.iter().filter_map(|a| a.winner().filter(|w| w.club == club).map(|w| format!("{} ({})", w.name, a.title.to_lowercase()))).collect();
    if !ours.is_empty() {
        story.push(format!("League awards: {}.", ours.join(", ")));
    }
    let in_team: Vec<String> = team.iter().filter(|p| p.club == club).map(|p| p.name.clone()).collect();
    if !in_team.is_empty() {
        story.push(format!("In the team of the season: {}.", in_team.join(", ")));
    }

    let review = Review {
        year: record.year,
        club,
        competition: comp,
        competition_name: comp_name.clone(),
        position,
        size,
        expected,
        played: me.played,
        won: me.won,
        drawn: me.drawn,
        lost: me.lost,
        goals_for: me.goals_for,
        goals_against: me.goals_against,
        points: me.points,
        champion,
        promoted,
        relegated,
        cups,
        biggest_win: best.map(|b| b.2).unwrap_or_default(),
        worst_defeat: worst.map(|w| w.2).unwrap_or_default(),
        unbeaten_run: longest,
        clean_sheets: sheets,
        awards,
        team,
        club_awards,
        headline: headline.clone(),
        story,
        verdict: verdict.into(),
    };

    // The history book has the league's winners only where the league
    // names awards; write them in for the career's league otherwise.
    let listed = world.competition(comp).is_some_and(|c| !c.record.detail.awards.is_empty());
    if !listed {
        let mut add = Vec::new();
        for a in &review.awards {
            let kind = [
                AwardKind::PlayerOfSeason,
                AwardKind::YoungPlayer,
                AwardKind::GoldenBoot,
                AwardKind::Playmaker,
                AwardKind::GoldenGlove,
                AwardKind::ManagerOfSeason,
            ]
            .into_iter()
            .find(|k| k.label() == a.title);
            if let (Some(kind), Some(w)) = (kind, a.winner()) {
                let person = match (w.player, w.staff) {
                    (Some(p), _) => crate::model::PersonRef { kind: crate::model::PersonKind::Player, id: p },
                    (_, Some(s)) => crate::model::PersonRef { kind: crate::model::PersonKind::Staff, id: s },
                    _ => continue,
                };
                add.push(crate::career::chronicle::AwardEntry {
                    year: record.year,
                    competition_id: comp,
                    kind,
                    person,
                    club_id: w.club,
                    detail: w.detail.clone(),
                });
            }
        }
        for p in &review.team {
            add.push(crate::career::chronicle::AwardEntry {
                year: record.year,
                competition_id: comp,
                kind: AwardKind::TeamOfSeason,
                person: crate::model::PersonRef { kind: crate::model::PersonKind::Player, id: p.player },
                club_id: p.club,
                detail: p.detail.clone(),
            });
        }
        career.chronicle.awards.extend(add);
    }

    // The news and one message.
    let season = format!("{}–{:02}", record.year, (record.year + 1) % 100);
    if let Some(w) = review.awards.iter().find(|a| a.title == AwardKind::PlayerOfSeason.label()).and_then(|a| a.winner()) {
        crate::career::news::award_story(
            career,
            format!("{} is the {comp_name} player of the season", w.name),
            format!("{} of {} is named the {comp_name} player of the {season} season ({}).", w.name, club_short(world, w.club), w.detail),
            vec![w.club],
            w.player.into_iter().collect(),
            if w.club == club { 5 } else { 3 },
        );
    }
    if !review.team.is_empty() {
        let names: Vec<String> = review.team.iter().map(|p| format!("{} ({})", p.name, club_short(world, p.club))).collect();
        crate::career::news::award_story(
            career,
            format!("{comp_name} team of the season named"),
            format!("The {season} team of the season: {}.", names.join(", ")),
            review.team.iter().map(|p| p.club).collect::<std::collections::BTreeSet<_>>().into_iter().collect(),
            review.team.iter().map(|p| p.player).collect(),
            if in_team.is_empty() { 2 } else { 4 },
        );
    }
    let mut body = format!("{headline}.\n\n{}", review.story.join("\n"));
    body.push_str("\n\nThe full review, the awards with their shortlists and the team of the season are on the Awards and season review page.");
    career.message("League office", &format!("Season {season} in review"), body);

    let keep = KEEP_SEASONS();
    let reviews = &mut career.extra.awards.reviews;
    reviews.retain(|r| r.year != record.year);
    reviews.push(review);
    if reviews.len() > keep {
        let n = reviews.len() - keep;
        reviews.drain(0..n);
    }
}

// ------------------------------------------------------------------ page

fn nominee_card(world: &World, title: &str, w: &Nominee, mine: Option<Id>) -> Card {
    let mut c = card(title, w.name.clone(), format!("{}, {}", club_short(world, w.club), w.detail));
    if let Some(p) = w.player {
        c = c.player(p);
    }
    if Some(w.club) == mine {
        c = c.tone("good");
    }
    c
}

fn shortlist_rows(world: &World, awards: &[AwardLine], mine: Option<Id>) -> Vec<Row> {
    let mut rows = Vec::new();
    for a in awards {
        for (i, n) in a.shortlist.iter().enumerate() {
            let who = match n.player {
                Some(p) => pcell(world, p),
                None => cell(n.name.clone()),
            };
            let mut r = row(vec![
                cell(if i == 0 { a.title.clone() } else { String::new() }),
                cell(if i == 0 { "Winner".to_string() } else { ordinal(i as u8 + 1) }).tone(if i == 0 { "good" } else { "" }),
                who,
                ccell(world, n.club),
                cell(n.detail.clone()),
            ]);
            if Some(n.club) == mine {
                r = r.tone("good");
            }
            rows.push(r);
        }
    }
    rows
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
        let mut c = card(p.position.clone(), p.name.clone(), format!("{} · {}", club_short(world, p.club), p.detail)).player(p.player);
        if p.club == mine {
            c = c.tone("good");
        }
        lines[usize::from(p.line.min(3))].push(c);
    }
    crate::career::pages::Block::Lineup { title: title.into(), lines }
}

fn review_blocks(world: &World, r: &Review) -> Vec<Block> {
    let mut b = vec![toned(
        r.headline.clone(),
        if r.verdict == "bad" {
            "bad"
        } else if r.verdict == "good" || r.promoted || r.champion == Some(r.club) {
            "good"
        } else {
            ""
        },
    )];
    let target_tone = match r.verdict.as_str() {
        "good" => "good",
        "bad" => "bad",
        _ => "ok",
    };
    b.push(cards(
        "",
        vec![
            card("League finish", ordinal(r.position), format!("of {} in {}", r.size, r.competition_name)).tone(target_tone),
            card(
                "Board's target",
                ordinal(r.expected),
                match r.verdict.as_str() {
                    "good" => "Beaten",
                    "bad" => "Missed",
                    _ => "Met",
                },
            )
            .tone(target_tone),
            card("Points", r.points.to_string(), format!("{} played: {}W {}D {}L", r.played, r.won, r.drawn, r.lost)),
            card("Goals", format!("{}–{}", r.goals_for, r.goals_against), format!("Goal difference {:+}", i32::from(r.goals_for) - i32::from(r.goals_against))),
        ],
    ));
    b.push(note(r.story.join(" ")));
    if !r.cups.is_empty() {
        b.push(table(
            "Cups",
            &["Competition", "How far"],
            r.cups.iter().map(|c| row(vec![cell(c.name.clone()), cell(c.reached.clone()).tone(if c.won { "good" } else { "" })])).collect(),
            "",
        ));
    }
    b.push(facts(
        "Results",
        vec![
            fact("Biggest win", if r.biggest_win.is_empty() { "None".to_string() } else { r.biggest_win.clone() }),
            fact("Heaviest defeat", if r.worst_defeat.is_empty() { "Never beaten".to_string() } else { r.worst_defeat.clone() }),
            fact("Longest unbeaten run", format!("{} games", r.unbeaten_run)),
            fact("Clean sheets", r.clean_sheets.to_string()),
        ],
    ));
    if !r.club_awards.is_empty() {
        b.push(cards("The club's awards", r.club_awards.iter().filter_map(|a| a.winner().map(|w| nominee_card(world, &a.title, w, None))).collect()));
    }
    b
}

fn race(world: &World, career: &Career) -> Vec<Block> {
    let club = career.club_id;
    let mut b = super::gala::live_global_race_blocks(world, career);
    let Some(comp) = world.club(club).map(|c| c.competition_id) else {
        b.push(note("The club is not in a league."));
        return b;
    };
    let stats = career.season.stats.get(&comp).cloned().unwrap_or_default();
    if stats.values().all(|l| l.apps == 0) {
        b.push(note("No league games yet. The race for the league awards starts with the first match."));
        return b;
    }
    let table = career.table(comp);
    let places: Vec<(Id, u8)> = table.iter().enumerate().filter(|(_, r)| r.played > 0).map(|(i, r)| (r.club_id, i as u8 + 1)).collect();
    let awards = league_awards(world, career, &stats, &places, career.date);
    let team = picks(world, career, &stats);
    b.push(note(
        "If the season ended today. League awards are decided after the last league game; players need at least half as many games as the most-used player to qualify for rating awards.",
    ));
    b.push(cards("Leading now (your league)", awards.iter().filter_map(|a| a.winner().map(|w| nominee_card(world, &a.title, w, Some(club)))).collect()));
    b.push(table_block("League shortlists so far", shortlist_rows(world, &awards, Some(club))));
    if team.len() == 11 {
        b.push(lineup_block(world, &team, club, "Team of the season so far"));
    }
    b
}

fn table_block(title: &str, rows: Vec<Row>) -> Block {
    table(title, &["Award", "", "Nominee", "Club", "Why"], rows, "Nobody qualifies yet.")
}

pub fn page(world: &World, career: &Career, args: &Value) -> Page {
    let club = career.club_id;
    let reviews = &career.extra.awards.reviews;
    let year = args.get("year").and_then(|v| v.as_i64()).map(|y| y as i32);
    let chosen = year.and_then(|y| reviews.iter().find(|r| r.year == y)).or_else(|| reviews.last());
    let mut tabs = vec![
        tab("gala", "Ballon d'Or Gala", super::gala::gala_tab(world, career, args)),
        tab("global", "World & Europe", super::gala::world_europe_tab(world, career, args)),
        tab("race", "Race so far", race(world, career)),
    ];
    match chosen {
        Some(r) => {
            let season = format!("{}–{:02}", r.year, (r.year + 1) % 100);
            tabs.push(tab("review", &format!("Season in review {season}"), review_blocks(world, r)));
            let mut aw = vec![cards("Winners", r.awards.iter().filter_map(|a| a.winner().map(|w| nominee_card(world, &a.title, w, Some(club)))).collect())];
            aw.push(table_block("Shortlists", shortlist_rows(world, &r.awards, Some(club))));
            aw.push(table_block("The club's awards", shortlist_rows(world, &r.club_awards, None)));
            tabs.push(tab("awards", "League & club awards", aw));
            let mut team = Vec::new();
            if r.team.is_empty() {
                team.push(note("Not enough regulars played for a full team of the season."));
            } else {
                team.push(lineup_block(world, &r.team, club, &format!("{} team of the season {season}", r.competition_name)));
                team.push(table(
                    "",
                    &["Pos", "Player", "Club", "Rating"],
                    r.team
                        .iter()
                        .map(|p| {
                            row(vec![cell(p.position.clone()), pcell(world, p.player), ccell(world, p.club), cell(p.detail.clone())]).tone(if p.club == club {
                                "good"
                            } else {
                                ""
                            })
                        })
                        .collect(),
                    "",
                ));
            }
            tabs.push(tab("team", "Team of the season", team));
        }
        None => {
            tabs.push(tab(
                "review",
                "Season in review",
                vec![note("The first review comes when this season ends: where the club finished against the board's target, the cup runs, the best and worst results, the club's own awards, the league's awards with their shortlists, and the team of the season. Until then, follow the race on the Race so far tab.")],
            ));
        }
    }
    let monthly_rows: Vec<Row> = career
        .extra
        .awards
        .monthly
        .iter()
        .rev()
        .map(|m| {
            let who = match m.player_id.filter(|id| world.player(*id).is_some()) {
                Some(id) => pcell(world, id),
                None => cell(m.winner.clone()).tone(if m.winner == "You" { "good" } else { "" }),
            };
            let club_c = match m.club_id.filter(|id| world.club(*id).is_some()) {
                Some(id) => ccell(world, id),
                None => cell(m.club.clone()),
            };
            let mut r = row(vec![
                cell(m.month.clone()),
                cell(m.competition.clone()),
                cell(m.award.clone()),
                who,
                club_c,
                cell(m.detail.clone()),
            ]);
            if m.club_id == Some(club) || m.winner == "You" {
                r = r.tone("good");
            }
            r
        })
        .collect();
    tabs.push(tab(
        "monthly",
        "Monthly awards",
        vec![table("Monthly league awards", &["Month", "League", "Award", "Winner", "Club", "Notes"], monthly_rows, "Monthly awards are announced on the 1st of each month from September to May.")],
    ));
    let past: Vec<Row> = reviews
        .iter()
        .rev()
        .map(|r| {
            let pots = r
                .awards
                .iter()
                .find(|a| a.title == AwardKind::PlayerOfSeason.label())
                .and_then(|a| a.winner())
                .map(|w| w.name.clone())
                .unwrap_or_else(|| "-".into());
            let mut x = row(vec![
                cell(format!("{}–{:02}", r.year, (r.year + 1) % 100)),
                ccell(world, r.club),
                cell(r.competition_name.clone()),
                cell(ordinal(r.position)).tone(match r.verdict.as_str() {
                    "good" => "good",
                    "bad" => "bad",
                    _ => "",
                }),
                cell(r.points.to_string()),
                cell(r.cups.iter().filter(|c| c.won).map(|c| c.name.clone()).collect::<Vec<_>>().join(", ")),
                cell(pots),
            ]);
            if Some(r.year) != chosen.map(|c| c.year) {
                x = x.act(act("Show", "show").arg("year", r.year).tip("Show this season's review, awards and team of the season."));
            }
            x
        })
        .collect();
    tabs.push(tab(
        "past",
        "Past seasons",
        vec![table("Your seasons", &["Season", "Club", "League", "Finish", "Points", "Trophies", "Player of the season"], past, "No seasons finished yet.")],
    ));
    // Honour deep-link tab argument (e.g. from Past seasons "Show" -> review, or tournament selector -> global).
    let open = if args.get("year").is_some() {
        "review"
    } else if args.get("tournament").is_some() {
        "global"
    } else if args.get("gala_year").is_some() {
        "gala"
    } else {
        args.get("tab").and_then(|v| v.as_str()).unwrap_or("")
    };
    if let Some(i) = tabs.iter().position(|t| t.key == open) {
        let t = tabs.remove(i);
        tabs.insert(0, t);
    }
    Page {
        key: "awards".into(),
        title: "World & League Awards".into(),
        intro:
            "The Ballon d'Or gala (Ballon d'Or, Kopa, Yashin, Gerd Müller, Johan Cruyff, Club of the Year & FIFPRO World XI), European Golden Shoe, continental & international tournament honours, live races, and your league and club awards."
                .into(),
        tabs,
    }
}

pub fn run(_world: &mut World, _career: &mut Career, command: &str, _args: &Value) -> Result<String, String> {
    Err(format!("The awards page has no command {command}."))
}

/// Unified individual awards count for a player across monthly, league (all divisions),
/// club, continental/international tournaments, European Golden Shoe, and Ballon d'Or gala.
pub fn player_awards_count(world: &World, career: &Career, player_id: Id) -> u16 {
    let full = world.player(player_id).map(|p| p.person.full_name()).unwrap_or_default();
    let monthly = career
        .extra
        .awards
        .monthly
        .iter()
        .filter(|a| {
            a.award != "Manager of the Month"
                && match a.player_id {
                    Some(pid) => pid == player_id,
                    None => !full.is_empty() && a.winner == full,
                }
        })
        .count();
    // League awards from chronicle (covers every division in the world, deduplicated from reviews).
    let league_chronicle = career
        .chronicle
        .awards
        .iter()
        .filter(|a| a.person.kind == crate::model::PersonKind::Player && a.person.id == player_id)
        .count();
    // Club-specific awards from season reviews (not stored in chronicle.awards).
    let club_only = career
        .extra
        .awards
        .reviews
        .iter()
        .flat_map(|r| r.club_awards.iter())
        .filter(|a| a.winner().is_some_and(|w| w.player == Some(player_id)))
        .count();
    let global = super::gala::player_global_award_count(career, player_id);
    (monthly + league_chronicle + club_only + global).min(u16::MAX as usize) as u16
}

/// Unread season review (July) or recent Ballon d'Or shortlist/gala (within 14 days).
pub fn badge(career: &Career) -> usize {
    let review = usize::from(
        career
            .extra
            .awards
            .reviews
            .last()
            .is_some_and(|r| r.year + 1 == career.season.year && career.date <= Date::new(career.season.year, 7, 31)),
    );
    (review + super::gala::badge(career)).min(1)
}
