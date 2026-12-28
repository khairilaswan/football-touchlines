//! Stat Finder: every match the club plays, kept in enough detail (line-ups,
//! substitutions, goal minutes, shapes) to answer questions such as "have we
//! ever lost when X started?" or "have we conceded in the first 15 minutes
//! with a back five this season?". `query` runs one question, `insights`
//! looks for the notable ones by itself.

pub mod detail;
pub mod hub;
pub mod insights;
pub mod query;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::career::calendar::{Fixture, FixtureKind};
use crate::career::Career;
use crate::date::Date;
use crate::matchsim::{EventKind, MatchOutcome, TeamSheet};
use crate::model::{Id, World};

pub use query::{Query, QueryResult};

/// Everything the Stat Finder keeps. Saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StatLab {
    /// Every match of the player's club, oldest first.
    pub matches: Vec<BookMatch>,
    /// Names of the players and clubs in the book, so old entries still read
    /// well after a player retires.
    pub names: BTreeMap<Id, String>,
    pub clubs: BTreeMap<Id, String>,
    pub comps: BTreeMap<Id, String>,
    /// Questions the player pinned.
    pub saved: Vec<SavedQuery>,
    pub next_saved: u32,
    /// This season's earlier results were copied in (saves from before the
    /// Stat Finder).
    pub backfilled: bool,
    /// Weekly squad snapshots (values, ability, moods), oldest first.
    pub weeks: Vec<detail::Snapshot>,
    /// Market values of players the club is watching (shortlist, scout
    /// reports, live deals), every other week, for value trends.
    pub watched: BTreeMap<Id, Vec<(Date, i64)>>,
    /// Analytics panels pinned to the dashboard.
    pub pins: Vec<hub::Pin>,
    /// Watches that post to the inbox when they trigger.
    pub alerts: Vec<hub::Alert>,
    pub next_alert: u32,
    /// Shouts and talks of the live match being played, for its record.
    #[serde(skip)]
    pub pending_talks: Vec<crate::matchsim::engine::ShoutMark>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedQuery {
    pub id: u32,
    pub name: String,
    pub query: Query,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Cat {
    League,
    Cup,
    Continental,
    Playoff,
    Friendly,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Venue {
    Home,
    Away,
    Neutral,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Start,
    Sub,
    Unused,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BookGoal {
    pub minute: u16,
    #[serde(default)]
    pub stoppage: u16,
    /// Scored for the player's club.
    pub ours: bool,
    pub scorer: Id,
    #[serde(default)]
    pub assist: Option<Id>,
    #[serde(default)]
    pub penalty: bool,
    #[serde(default)]
    pub own_goal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BookPlayer {
    pub id: Id,
    pub part: Part,
    /// Minute he came on (0 for starters).
    pub on: u16,
    /// Minute he went off (substituted or sent off).
    #[serde(default)]
    pub off: Option<u16>,
    pub minutes: u16,
    #[serde(default)]
    pub goals: u8,
    #[serde(default)]
    pub assists: u8,
    #[serde(default)]
    pub rating: f32,
    #[serde(default)]
    pub red: bool,
}

impl BookPlayer {
    pub fn played(&self) -> bool {
        self.part == Part::Start || self.minutes > 0
    }

    /// On the pitch during match minute `m` (the minute ending at m).
    pub fn on_at(&self, m: u16) -> bool {
        self.played() && self.on < m.max(1) && self.off.is_none_or(|o| m <= o)
    }
}

/// One match of the player's club.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BookMatch {
    pub fixture_id: u32,
    pub club_id: Id,
    /// The season's starting year.
    pub season: i32,
    pub date: Date,
    pub competition_id: Id,
    pub cat: Cat,
    #[serde(default)]
    pub round: String,
    pub opponent_id: Id,
    pub venue: Venue,
    pub gf: u8,
    pub ga: u8,
    #[serde(default)]
    pub extra_time: bool,
    /// Shoot-out score, ours first.
    #[serde(default)]
    pub penalties: Option<(u8, u8)>,
    /// Our shape at kick-off ("" when not known).
    #[serde(default)]
    pub formation: String,
    /// Our shape without the ball, when it differs.
    #[serde(default)]
    pub oop_formation: Option<String>,
    #[serde(default)]
    pub opp_formation: String,
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub our_rep: u8,
    #[serde(default)]
    pub opp_rep: u8,
    #[serde(default)]
    pub xg_for: f32,
    #[serde(default)]
    pub xg_against: f32,
    #[serde(default)]
    pub shots_for: u16,
    #[serde(default)]
    pub shots_against: u16,
    #[serde(default)]
    pub possession: f32,
    pub goals: Vec<BookGoal>,
    /// Our match-day squad; empty when `lineups` is false.
    #[serde(default)]
    pub players: Vec<BookPlayer>,
    /// Red cards: minute and whether it was ours.
    #[serde(default)]
    pub reds: Vec<(u16, bool)>,
    /// The line-ups were recorded (false for results copied in later).
    #[serde(default)]
    pub lineups: bool,
    /// Shots, players' numbers, network, talks and clips (matches played
    /// with the full engine since Analytics).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Box<detail::MatchDetail>>,
}

impl BookMatch {
    pub fn length(&self) -> u16 {
        if self.extra_time {
            120
        } else {
            90
        }
    }

    pub fn player(&self, id: Id) -> Option<&BookPlayer> {
        self.players.iter().find(|p| p.id == id)
    }

    /// Goals for and against by half-time.
    pub fn half_time(&self) -> (u8, u8) {
        let first = self.goals.iter().filter(|g| g.minute <= 45);
        first.fold((0, 0), |(f, a), g| if g.ours { (f + 1, a) } else { (f, a + 1) })
    }

    /// The shape the back line is counted from: the one without the ball.
    pub fn defending_shape(&self) -> &str {
        match &self.oop_formation {
            Some(f) if !f.is_empty() => f,
            _ => &self.formation,
        }
    }

    /// 1 win, 0 draw, -1 loss (a shoot-out counts as a draw).
    pub fn outcome(&self) -> i8 {
        match self.gf.cmp(&self.ga) {
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Less => -1,
        }
    }
}

/// Defenders in a shape name: "5-3-2" has a back five.
pub fn back_line(formation: &str) -> Option<u8> {
    formation.split('-').next().and_then(|s| s.trim().parse().ok()).filter(|n| (2..=6).contains(n))
}

pub fn season_label(year: i32) -> String {
    format!("{}/{:02}", year, (year + 1).rem_euclid(100))
}

fn cat_of(career: &Career, fixture: &Fixture) -> Cat {
    match fixture.kind {
        FixtureKind::Friendly => Cat::Friendly,
        FixtureKind::Playoff => Cat::Playoff,
        _ if career.season.continental.iter().any(|s| s.competition_id == fixture.competition_id) => Cat::Continental,
        FixtureKind::Cup => Cat::Cup,
        FixtureKind::League => Cat::League,
    }
}

fn remember(world: &World, lab: &mut StatLab, fixture: &Fixture, opp: Id) {
    if let Some(c) = world.club(opp) {
        lab.clubs.insert(opp, c.short_name.clone());
    }
    if let Some(c) = world.competition(fixture.competition_id) {
        lab.comps.insert(c.id, c.name.clone());
    }
}

fn name_player(world: &World, lab: &mut StatLab, id: Id) {
    if let Some(p) = world.player(id) {
        lab.names.insert(id, p.person.display_name());
    }
}

/// Keeps a match the player's club has just played (any seat, any kind).
pub(crate) fn record(world: &World, career: &mut Career, fixture: &Fixture, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome) {
    let club = career.club_id;
    let side: u8 = if home.club_id == club {
        0
    } else if away.club_id == club {
        1
    } else {
        return;
    };
    let (us, them) = if side == 0 { (home, away) } else { (away, home) };
    let opp = them.club_id;
    let cat = cat_of(career, fixture);
    let tactic = career.clubs.get(&club).map(|c| c.tactic.clone());

    let mut goals: Vec<BookGoal> = outcome
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Goal { scorer, assist, penalty, own_goal } => Some(BookGoal {
                minute: e.minute,
                stoppage: e.stoppage,
                ours: e.team == side,
                scorer: *scorer,
                assist: *assist,
                penalty: *penalty,
                own_goal: *own_goal,
            }),
            _ => None,
        })
        .collect();
    goals.sort_by_key(|g| (g.minute, g.stoppage));

    // Who came on and went off, and when.
    let mut on: BTreeMap<Id, u16> = BTreeMap::new();
    let mut off: BTreeMap<Id, u16> = BTreeMap::new();
    let mut injured_at: BTreeMap<Id, u16> = BTreeMap::new();
    let mut reds = Vec::new();
    for e in &outcome.events {
        match &e.kind {
            EventKind::Substitution { off: o, on: n } if e.team == side => {
                off.entry(*o).or_insert(e.minute);
                on.entry(*n).or_insert(e.minute);
            }
            EventKind::Red { player } => {
                if e.team == side {
                    off.entry(*player).or_insert(e.minute);
                }
                reds.push((e.minute, e.team == side));
            }
            EventKind::Injury { player } if e.team == side => {
                injured_at.entry(*player).or_insert(e.minute);
            }
            _ => {}
        }
    }
    let match_len: u16 = if outcome.extra_time { 120 } else { 90 };
    let stats: BTreeMap<Id, _> = outcome.players.iter().filter(|l| l.team == side).map(|l| (l.id, l)).collect();
    let mut players = Vec::new();
    for (p, start) in us.starters.iter().map(|p| (p, true)).chain(us.bench.iter().map(|p| (p, false))) {
        let line = stats.get(&p.id);
        let minutes = line.map(|l| l.minutes).unwrap_or(0);
        let part = if start {
            Part::Start
        } else if on.contains_key(&p.id) || minutes > 0 {
            Part::Sub
        } else {
            Part::Unused
        };
        let on_min = if start { 0 } else { on.get(&p.id).copied().unwrap_or(0) };
        let off_min = off.get(&p.id).copied().or_else(|| {
            // Forced off injured with no replacement: mark departure minute so `on_at()` stops counting him.
            if (start || minutes > 0) && minutes > 0 && on_min.saturating_add(minutes) < match_len {
                Some(injured_at.get(&p.id).copied().unwrap_or_else(|| on_min.saturating_add(minutes)))
            } else {
                None
            }
        });
        players.push(BookPlayer {
            id: p.id,
            part,
            on: on_min,
            off: off_min,
            minutes,
            goals: line.map(|l| l.goals).unwrap_or(0),
            assists: line.map(|l| l.assists).unwrap_or(0),
            rating: line.map(|l| l.rating).unwrap_or(0.0),
            red: line.is_some_and(|l| l.red),
        });
    }

    let s = usize::from(side);
    let rep = |id: Id| world.club(id).map(|c| c.reputation).unwrap_or(40);
    let entry = BookMatch {
        fixture_id: fixture.id,
        club_id: club,
        season: career.season.year,
        date: fixture.date,
        competition_id: fixture.competition_id,
        cat,
        round: fixture.round_name.clone(),
        opponent_id: opp,
        venue: if fixture.neutral {
            Venue::Neutral
        } else if side == 0 {
            Venue::Home
        } else {
            Venue::Away
        },
        gf: if side == 0 { outcome.home_goals } else { outcome.away_goals },
        ga: if side == 0 { outcome.away_goals } else { outcome.home_goals },
        extra_time: outcome.extra_time,
        penalties: outcome.penalties.map(|(h, a)| if side == 0 { (h, a) } else { (a, h) }),
        formation: us.formation.clone(),
        oop_formation: tactic.as_ref().and_then(|t| t.oop_formation.clone()).filter(|f| *f != us.formation),
        opp_formation: them.formation.clone(),
        style: tactic.as_ref().and_then(|t| t.style.clone()),
        our_rep: rep(club),
        opp_rep: rep(opp),
        xg_for: outcome.stats[s].xg,
        xg_against: outcome.stats[1 - s].xg,
        shots_for: outcome.stats[s].shots,
        shots_against: outcome.stats[1 - s].shots,
        possession: outcome.stats[s].possession,
        goals,
        players,
        reds,
        lineups: true,
        detail: None,
    };
    let talks = std::mem::take(&mut career.statlab.pending_talks);
    let mut entry = entry;
    entry.detail = detail::build(world, career, home, away, outcome, side, &talks).map(Box::new);

    let lab = &mut career.statlab;
    remember(world, lab, fixture, opp);
    let ids: Vec<Id> = entry.players.iter().map(|p| p.id).chain(entry.goals.iter().flat_map(|g| std::iter::once(g.scorer).chain(g.assist))).collect();
    for id in ids {
        name_player(world, lab, id);
    }
    lab.matches.retain(|m| !(m.fixture_id == entry.fixture_id && m.season == entry.season && m.club_id == club));
    if let Some(d) = entry.detail.as_ref() {
        let opp_ids: Vec<Id> = d.players.iter().filter(|p| !p.us).map(|p| p.id).collect();
        for id in opp_ids {
            name_player(world, lab, id);
        }
    }
    lab.matches.push(entry);
    detail::prune(career);
    hub::check_alerts(world, career);
}

/// Copies this season's earlier results into the book (once per save), for
/// careers started before the Stat Finder. Line-ups are not known for them.
pub fn backfill(world: &World, career: &mut Career) {
    if career.statlab.backfilled {
        return;
    }
    career.statlab.backfilled = true;
    let club = career.club_id;
    let year = career.season.year;
    let fixtures: Vec<Fixture> = career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club || f.away == club)).cloned().collect();
    for f in fixtures {
        if career.statlab.matches.iter().any(|m| m.fixture_id == f.id && m.season == year && m.club_id == club) {
            continue;
        }
        let Some(r) = f.result.as_ref() else { continue };
        let side: u8 = u8::from(f.away == club);
        let opp = if side == 0 { f.away } else { f.home };
        let shape = career.tactics_lab.matches.iter().find(|m| m.date == f.date && m.opponent_id == opp);
        let rep = |id: Id| world.club(id).map(|c| c.reputation).unwrap_or(40);
        let mut goals: Vec<BookGoal> = r
            .goals
            .iter()
            .map(|g| BookGoal {
                minute: g.minute,
                stoppage: g.stoppage,
                ours: g.team == side,
                scorer: g.player,
                assist: g.assist,
                penalty: g.penalty,
                own_goal: g.own_goal,
            })
            .collect();
        goals.sort_by_key(|g| (g.minute, g.stoppage));
        let entry = BookMatch {
            fixture_id: f.id,
            club_id: club,
            season: year,
            date: f.date,
            competition_id: f.competition_id,
            cat: cat_of(career, &f),
            round: f.round_name.clone(),
            opponent_id: opp,
            venue: if f.neutral {
                Venue::Neutral
            } else if side == 0 {
                Venue::Home
            } else {
                Venue::Away
            },
            gf: if side == 0 { r.home_goals } else { r.away_goals },
            ga: if side == 0 { r.away_goals } else { r.home_goals },
            extra_time: r.extra_time,
            penalties: r.penalties.map(|(h, a)| if side == 0 { (h, a) } else { (a, h) }),
            formation: shape.map(|m| m.formation.clone()).unwrap_or_default(),
            oop_formation: shape.and_then(|m| m.oop_formation.clone()),
            opp_formation: String::new(),
            style: shape.and_then(|m| m.style.clone()),
            our_rep: rep(club),
            opp_rep: rep(opp),
            xg_for: shape.map(|m| m.xg_for).unwrap_or(0.0),
            xg_against: shape.map(|m| m.xg_against).unwrap_or(0.0),
            shots_for: shape.map(|m| m.shots_for).unwrap_or(0),
            shots_against: shape.map(|m| m.shots_against).unwrap_or(0),
            possession: shape.map(|m| m.possession).unwrap_or(0.0),
            goals,
            players: Vec::new(),
            reds: Vec::new(),
            lineups: false,
            detail: None,
        };
        let lab = &mut career.statlab;
        remember(world, lab, &f, opp);
        for g in &entry.goals {
            name_player(world, lab, g.scorer);
            if let Some(a) = g.assist {
                name_player(world, lab, a);
            }
        }
        lab.matches.push(entry);
    }
    career.statlab.matches.sort_by_key(|m| (m.date, m.fixture_id));
}

/// Resets club-bound StatLab state when the manager moves to a new club,
/// and strips heavy detail payloads left behind by previous clubs.
pub(crate) fn reset_club(career: &mut Career, old_club: Id) {
    if old_club != 0 {
        for w in &mut career.statlab.weeks {
            if w.club_id == 0 {
                w.club_id = old_club;
            }
        }
    }
    career.statlab.pending_talks.clear();
    career.statlab.watched.clear();
    career.statlab.alerts.clear();
    career.statlab.pins.clear();
    career.statlab.saved.clear();
    career.statlab.backfilled = false;
    detail::prune(career);
}

/// Weekly snapshots belonging to the current club (legacy snapshots with
/// `club_id == 0` are treated as belonging to the current club until a club switch).
pub(crate) fn club_weeks(career: &Career) -> impl Iterator<Item = &detail::Snapshot> {
    let club = career.club_id;
    career.statlab.weeks.iter().filter(move |w| w.club_id == club || w.club_id == 0)
}

/// Keeps save size bounded across long careers by stripping heavy spatial/replay
/// blobs after a season closes and dropping detailed telemetry older than 3 seasons.
pub(crate) fn season_end(career: &mut Career) {
    detail::season_prune(career);
}

// ------------------------------------------------------------------ view

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Opt {
    pub value: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

fn opt(value: impl Into<String>, label: impl Into<String>) -> Opt {
    Opt { value: value.into(), label: label.into(), detail: None }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerOpt {
    pub id: Id,
    pub name: String,
    pub position: String,
    pub apps: u32,
    pub starts: u32,
    pub goals: u32,
    /// Still at the club.
    pub current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedView {
    pub id: u32,
    pub name: String,
    pub query: Query,
    pub headline: String,
    pub tone: String,
    pub n: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatLabView {
    pub club: String,
    pub season: i32,
    pub season_label: String,
    /// Matches in the book for the current club.
    pub total: u32,
    /// Matches this season.
    pub this_season: u32,
    /// Matches without recorded line-ups.
    pub no_lineups: u32,
    pub seasons: Vec<Opt>,
    pub competitions: Vec<Opt>,
    pub opponents: Vec<Opt>,
    pub formations: Vec<Opt>,
    pub opp_formations: Vec<Opt>,
    pub players: Vec<PlayerOpt>,
    pub insights: Vec<insights::Insight>,
    pub saved: Vec<SavedView>,
}

/// The current club's matches.
pub(crate) fn ours(career: &Career) -> impl Iterator<Item = &BookMatch> {
    let club = career.club_id;
    career.statlab.matches.iter().filter(move |m| m.club_id == club)
}

pub fn ensure(world: &World, career: &mut Career) {
    backfill(world, career);
}

pub fn saved_views(world: &World, career: &Career) -> Vec<SavedView> {
    career
        .statlab
        .saved
        .iter()
        .map(|s| {
            let r = query::run(world, career, &s.query);
            SavedView { id: s.id, name: s.name.clone(), query: s.query.clone(), headline: r.headline, tone: r.tone, n: r.n }
        })
        .collect()
}

pub fn view(world: &World, career: &Career) -> StatLabView {
    let lab = &career.statlab;
    let year = career.season.year;
    let all: Vec<&BookMatch> = ours(career).collect();

    let mut seasons: Vec<i32> = all.iter().map(|m| m.season).collect();
    seasons.push(year);
    seasons.sort_unstable();
    seasons.dedup();
    let mut season_opts = vec![opt("this", format!("This season ({})", season_label(year))), opt("all", "All seasons")];
    for y in seasons.iter().rev().filter(|y| **y != year) {
        season_opts.push(opt(y.to_string(), season_label(*y)));
    }

    let mut comps: BTreeMap<Id, u32> = BTreeMap::new();
    let mut opps: BTreeMap<Id, u32> = BTreeMap::new();
    let mut forms: BTreeMap<String, u32> = BTreeMap::new();
    let mut opp_forms: BTreeMap<String, u32> = BTreeMap::new();
    for m in &all {
        *comps.entry(m.competition_id).or_default() += 1;
        *opps.entry(m.opponent_id).or_default() += 1;
        if !m.formation.is_empty() {
            *forms.entry(m.formation.clone()).or_default() += 1;
        }
        if !m.opp_formation.is_empty() {
            *opp_forms.entry(m.opp_formation.clone()).or_default() += 1;
        }
    }
    let comp_name = |id: Id| lab.comps.get(&id).cloned().or_else(|| world.competition(id).map(|c| c.name.clone())).unwrap_or_else(|| "Competition".into());
    let club_name = |id: Id| lab.clubs.get(&id).cloned().or_else(|| world.club(id).map(|c| c.short_name.clone())).unwrap_or_else(|| "Unknown".into());
    let plural = |n: u32| if n == 1 { "1 match".to_string() } else { format!("{n} matches") };
    let competitions = comps.iter().map(|(id, n)| Opt { value: format!("c:{id}"), label: comp_name(*id), detail: Some(plural(*n)) }).collect();
    let mut opponents: Vec<Opt> = opps.iter().map(|(id, n)| Opt { value: format!("c:{id}"), label: club_name(*id), detail: Some(plural(*n)) }).collect();
    opponents.sort_by(|a, b| a.label.cmp(&b.label));
    let shape_opts =
        |m: &BTreeMap<String, u32>| m.iter().map(|(f, n)| Opt { value: format!("f:{f}"), label: f.clone(), detail: Some(plural(*n)) }).collect::<Vec<_>>();

    // Everyone who has played for the club in the book, plus the current squad.
    let mut apps: BTreeMap<Id, (u32, u32, u32)> = BTreeMap::new();
    for m in &all {
        for p in m.players.iter().filter(|p| p.played()) {
            let e = apps.entry(p.id).or_default();
            e.0 += 1;
            e.1 += u32::from(p.part == Part::Start);
        }
        for g in m.goals.iter().filter(|g| g.ours && !g.own_goal) {
            apps.entry(g.scorer).or_default().2 += 1;
        }
    }
    for p in world.players.iter().filter(|p| p.club_id == Some(career.club_id)) {
        apps.entry(p.id).or_default();
    }
    let mut players: Vec<PlayerOpt> = apps
        .into_iter()
        .map(|(id, (a, s, g))| {
            let p = world.player(id);
            PlayerOpt {
                id,
                name: p
                    .map(|p| p.person.display_name())
                    .or_else(|| lab.names.get(&id).cloned())
                    .or_else(|| career.departed.get(&id).cloned())
                    .unwrap_or_else(|| career.player_name(world, id)),
                position: p.map(|p| format!("{:?}", p.position)).unwrap_or_default(),
                apps: a,
                starts: s,
                goals: g,
                current: p.is_some_and(|p| p.club_id == Some(career.club_id)),
            }
        })
        .collect();
    players.sort_by(|a, b| b.current.cmp(&a.current).then(b.apps.cmp(&a.apps)).then(a.name.cmp(&b.name)));

    StatLabView {
        club: world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default(),
        season: year,
        season_label: season_label(year),
        total: all.len() as u32,
        this_season: all.iter().filter(|m| m.season == year).count() as u32,
        no_lineups: all.iter().filter(|m| !m.lineups).count() as u32,
        seasons: season_opts,
        competitions,
        opponents,
        formations: shape_opts(&forms),
        opp_formations: shape_opts(&opp_forms),
        players,
        insights: insights::find(world, career),
        saved: saved_views(world, career),
    }
}

/// Pins a question. Returns the new list.
pub fn save(world: &World, career: &mut Career, name: &str, query: Query) -> Result<Vec<SavedView>, String> {
    let lab = &mut career.statlab;
    if lab.saved.len() >= 40 {
        return Err("You can keep up to 40 saved stats. Remove one first.".into());
    }
    lab.next_saved += 1;
    let name = name.trim();
    let name = if name.is_empty() { format!("Saved stat {}", lab.next_saved) } else { name.chars().take(80).collect() };
    lab.saved.push(SavedQuery { id: lab.next_saved, name, query });
    Ok(saved_views(world, career))
}

pub fn unsave(world: &World, career: &mut Career, id: u32) -> Vec<SavedView> {
    career.statlab.saved.retain(|s| s.id != id);
    saved_views(world, career)
}
