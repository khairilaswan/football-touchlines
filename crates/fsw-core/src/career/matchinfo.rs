//! Match details: everything the game knows about one fixture, played or
//! not. A played match shows the goals, cards, substitutions, both line-ups
//! with ratings and the team numbers; a match still to come shows when and
//! where it is, the forecast and referee when they are known, both clubs'
//! league place and form, earlier meetings and who is missing.

use serde::Serialize;

use super::calendar::{ResultEvent, ResultStats};
use super::extra::conditions;
use super::statlab::Venue;
use super::view::{fixture_row_in, FixtureRow};
use super::{tv, Career, Fixture, FixtureKind};
use crate::model::{Id, World};

#[derive(Debug, Clone, Serialize)]
pub struct MatchDetails {
    pub fixture: FixtureRow,
    pub played: bool,
    /// "Premier Division", the full competition name.
    pub competition: String,
    /// "Saturday 16 August".
    pub day: String,
    pub kickoff: String,
    /// What the kick-off time means: confirmed, picked for TV, or still to
    /// be confirmed.
    pub kickoff_note: String,
    pub venue: String,
    pub capacity: u32,
    /// Days from today (negative when played).
    pub days_away: i64,
    pub conditions: Option<conditions::Conditions>,
    /// For a match still to come: how sure the weather forecast is, 0 to 100.
    pub forecast_confidence: Option<u8>,
    /// The referee is named two days before; earlier this is false and the
    /// referee fields are empty.
    pub referee_known: bool,
    pub half_time: Option<(u8, u8)>,
    pub goals: Vec<GoalLine>,
    pub events: Vec<EventLine>,
    pub stats: Option<[ResultStats; 2]>,
    pub cards: [(u8, u8); 2],
    pub formations: Option<[String; 2]>,
    pub lineups: [Vec<LineupLine>; 2],
    pub player_of_match: Option<LineupLine>,
    /// Both sides' league place and form (home first), when they are in the
    /// same league table.
    pub standing: [Option<Standing>; 2],
    pub meetings: Vec<Meeting>,
    /// Each side's leading scorers this season (all competitions).
    pub scorers: [Vec<Scorer>; 2],
    /// Injured and suspended players, for a match still to come.
    pub absent: [Vec<Absent>; 2],
    /// Plain notes on what is not known ("Line-ups were not kept for
    /// matches played before this update").
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GoalLine {
    pub minute: u16,
    /// Added time minutes (90+3 is minute 90, stoppage 3).
    pub stoppage: u16,
    pub team: u8,
    pub player_id: Id,
    pub player: String,
    pub assist_id: Option<Id>,
    pub assist: Option<String>,
    pub penalty: bool,
    pub own_goal: bool,
    /// The score straight after this goal (home, away).
    pub score: (u8, u8),
}

#[derive(Debug, Clone, Serialize)]
pub struct EventLine {
    pub minute: u16,
    pub team: u8,
    /// "yellow", "red", "sub" or "injury".
    pub kind: &'static str,
    pub player_id: Id,
    pub player: String,
    /// The player coming on, for a substitution.
    pub other_id: Option<Id>,
    pub other: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LineupLine {
    pub id: Id,
    pub name: String,
    pub number: u8,
    pub position: String,
    pub started: bool,
    pub minutes: u8,
    pub rating: f32,
    pub goals: u8,
    pub assists: u8,
    pub yellow: bool,
    pub red: bool,
    /// Minute he came on (substitutes) or went off.
    pub on: Option<u16>,
    pub off: Option<u16>,
    pub team: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct Standing {
    pub position: u8,
    pub played: u16,
    pub points: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    /// Last five league results, oldest first: "WDLWW".
    pub form: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Meeting {
    pub fixture_id: Option<u32>,
    pub date: crate::date::Date,
    pub competition_id: Option<Id>,
    pub intl_key: Option<String>,
    pub competition: String,
    pub home_id: Id,
    pub home: String,
    pub away_id: Id,
    pub away: String,
    pub home_goals: u8,
    pub away_goals: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct Scorer {
    pub id: Id,
    pub name: String,
    pub goals: u16,
    pub assists: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct Absent {
    pub id: Id,
    pub name: String,
    /// "Injured, about 2 weeks" or "Suspended, 1 match".
    pub reason: String,
}

fn name(world: &World, id: Id) -> String {
    world.player(id).map(|p| p.person.display_name()).unwrap_or_else(|| "Unknown player".into())
}

/// "Saturday 16 August".
fn long_day(d: crate::date::Date) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    format!("{} {} {}", tv::weekday_name(d), d.day, MONTHS[usize::from(d.month.clamp(1, 12)) - 1])
}

fn club_name(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.name.clone()).unwrap_or_default()
}

/// Everything known about one fixture of the current season.
pub fn details(world: &World, career: &Career, fixture_id: u32) -> Option<MatchDetails> {
    let f = career.fixture(fixture_id)?;
    Some(build(world, career, f))
}

fn build(world: &World, career: &Career, f: &Fixture) -> MatchDetails {
    let row = fixture_row_in(world, career, f);
    let played = f.result.is_some();
    let competition = world.competition(f.competition_id).map(|c| c.name.clone()).unwrap_or_else(|| f.round_name.clone());
    let days_away = career.date.days_until(f.date);
    let day = long_day(f.date);
    let kickoff_note = if played {
        String::new()
    } else if f.kickoff == 0 {
        "Still to be confirmed: the league sets times for TV about five weeks ahead".into()
    } else if f.kickoff != tv::default_kickoff(f.date) {
        "Picked for a TV slot".into()
    } else {
        "Confirmed by the league".into()
    };
    let capacity = if f.neutral { 0 } else { world.club(f.home).and_then(|c| world.stadium(c.stadium_id)).map(|s| s.capacity).unwrap_or(0) };

    // Weather and referee: what happened, or the forecast.
    let mut notes = Vec::new();
    let (conditions, forecast_confidence, referee_known) = if played {
        let c = conditions::of(world, career, f);
        let known = c.referee.is_some();
        (Some(c), None, known)
    } else if days_away <= 14 {
        let fc = conditions::forecast(world, career, f);
        let mut c = fc.conditions;
        if !fc.referee_named {
            c.referee = None;
            c.referee_name.clear();
            c.referee_type.clear();
            c.referee_strictness = 0;
        }
        (Some(c), Some(fc.confidence), fc.referee_named)
    } else {
        notes.push("The weather forecast and the referee come nearer the day (the referee is named two days before).".into());
        (None, None, false)
    };

    let Played { goals, events, half_time, lineups, cards, stats, formations, player_of_match } = played_parts(world, f.result.as_ref(), &mut notes, &[]);

    // League place and form (league matches, or both sides in one league).
    let standing = [f.home, f.away].map(|club| {
        let comp = world.club(club)?.competition_id;
        let table = career.table(comp);
        let i = table.iter().position(|r| r.club_id == club)?;
        let r = &table[i];
        Some(Standing {
            position: i as u8 + 1,
            played: r.played,
            points: r.points,
            goals_for: r.goals_for,
            goals_against: r.goals_against,
            form: r.form.iter().collect(),
        })
    });

    let meetings = meetings(world, career, f);

    let scorers = [f.home, f.away].map(|club| {
        let mut v: Vec<Scorer> = world
            .squad(club)
            .filter_map(|p| {
                let s = career.players.get(&p.id)?;
                (s.goals > 0 || s.assists > 0).then(|| Scorer { id: p.id, name: p.person.display_name(), goals: s.goals, assists: s.assists })
            })
            .collect();
        v.sort_by(|a, b| b.goals.cmp(&a.goals).then(b.assists.cmp(&a.assists)).then(a.id.cmp(&b.id)));
        v.truncate(3);
        v
    });

    let absent = if played {
        [Vec::new(), Vec::new()]
    } else {
        [f.home, f.away].map(|club| {
            let mut v: Vec<Absent> = world
                .squad(club)
                .filter_map(|p| {
                    let s = career.players.get(&p.id)?;
                    let reason = if s.injury_days > 0 && i64::from(s.injury_days) > days_away {
                        let weeks = (s.injury_days + 6) / 7;
                        if weeks <= 1 {
                            "Injured, about a week".to_string()
                        } else {
                            format!("Injured, about {weeks} weeks")
                        }
                    } else if s.bans_left_in_scope(Some(f.competition_id), super::is_continental_comp(world, f.competition_id)) > 0 {
                        let n = s.bans_left_in_scope(Some(f.competition_id), super::is_continental_comp(world, f.competition_id));
                        format!("Suspended, {} match{}", n, if n == 1 { "" } else { "es" })
                    } else {
                        return None;
                    };
                    Some(Absent { id: p.id, name: p.person.display_name(), reason })
                })
                .collect();
            v.sort_by(|a, b| a.name.cmp(&b.name));
            v
        })
    };

    MatchDetails {
        fixture: row,
        played,
        competition,
        day,
        kickoff: tv::clock(f.ko()),
        kickoff_note,
        venue: if f.neutral {
            super::neutral_venue(world, f)
        } else {
            world.club(f.home).and_then(|c| world.stadium(c.stadium_id)).map(|s| s.name.clone()).unwrap_or_default()
        },
        capacity,
        days_away,
        conditions,
        forecast_confidence,
        referee_known,
        half_time,
        goals,
        events,
        stats,
        cards,
        formations,
        lineups,
        player_of_match,
        standing,
        meetings,
        scorers,
        absent,
        notes,
    }
}

/// What a played match leaves: goals, cards, changes, line-ups, numbers.
pub(crate) struct Played {
    pub goals: Vec<GoalLine>,
    pub events: Vec<EventLine>,
    pub half_time: Option<(u8, u8)>,
    pub lineups: [Vec<LineupLine>; 2],
    pub cards: [(u8, u8); 2],
    pub stats: Option<[ResultStats; 2]>,
    pub formations: Option<[String; 2]>,
    pub player_of_match: Option<LineupLine>,
}

pub(crate) fn played_parts(world: &World, result: Option<&super::calendar::FixtureResult>, notes: &mut Vec<String>, extra: &[crate::model::Player]) -> Played {
    // Players outside the world (a nation's stand-ins) by name.
    let name = |world: &World, id: Id| extra.iter().find(|p| p.id == id).map(|p| p.person.display_name()).unwrap_or_else(|| name(world, id));
    let mut goals = Vec::new();
    let mut events = Vec::new();
    let mut half_time = None;
    let mut lineups: [Vec<LineupLine>; 2] = [Vec::new(), Vec::new()];
    let mut cards = [(0u8, 0u8); 2];
    let mut stats = None;
    let mut formations = None;
    let mut player_of_match = None;
    if let Some(r) = result {
        stats = r.stats;
        formations = r.formations.clone();
        let mut score = (0u8, 0u8);
        let mut ht = (0u8, 0u8);
        for g in &r.goals {
            if g.team == 0 {
                score.0 += 1;
            } else {
                score.1 += 1;
            }
            if g.minute <= 45 {
                ht = score;
            }
            goals.push(GoalLine {
                minute: g.minute,
                stoppage: g.stoppage,
                team: g.team,
                player_id: g.player,
                player: name(world, g.player),
                assist_id: g.assist,
                assist: g.assist.map(|a| name(world, a)),
                penalty: g.penalty,
                own_goal: g.own_goal,
                score,
            });
        }
        half_time = Some(ht);
        for e in &r.events {
            let kind = match e.2 {
                ResultEvent::YELLOW => "yellow",
                ResultEvent::RED => "red",
                ResultEvent::SUB => "sub",
                _ => "injury",
            };
            let team = e.1.min(1);
            if kind == "yellow" {
                cards[usize::from(team)].0 += 1;
            } else if kind == "red" {
                cards[usize::from(team)].1 += 1;
            }
            events.push(EventLine {
                minute: e.0,
                team,
                kind,
                player_id: e.3,
                player: name(world, e.3),
                other_id: (e.4 != 0).then_some(e.4),
                other: (e.4 != 0).then(|| name(world, e.4)),
            });
        }
        for p in &r.players {
            let id = p.id();
            let team = p.team().min(1);
            let scored = r.goals.iter().filter(|g| g.player == id && !g.own_goal).count() as u8;
            let assists = r.goals.iter().filter(|g| g.assist == Some(id)).count() as u8;
            let yellow = r.events.iter().any(|e| e.2 == ResultEvent::YELLOW && e.3 == id);
            let red = r.events.iter().any(|e| e.2 == ResultEvent::RED && e.3 == id);
            let on = r.events.iter().find(|e| e.2 == ResultEvent::SUB && e.4 == id).map(|e| e.0);
            let off = r.events.iter().find(|e| e.2 == ResultEvent::SUB && e.3 == id).map(|e| e.0);
            lineups[usize::from(team)].push(LineupLine {
                id,
                name: name(world, id),
                number: p.number(),
                position: format!("{:?}", p.position()),
                started: p.started(),
                // A substitute taken off again soon can come back with no
                // minutes counted; use the clock.
                minutes: if p.minutes() == 0 { on.map(|m| off.unwrap_or(90).saturating_sub(m).min(255) as u8).unwrap_or(0) } else { p.minutes() },
                rating: p.rating(),
                goals: scored,
                assists,
                yellow,
                red,
                on,
                off,
                team,
            });
        }
        player_of_match =
            lineups.iter().flatten().filter(|l| l.minutes > 0).max_by(|a, b| a.rating.partial_cmp(&b.rating).unwrap_or(std::cmp::Ordering::Equal)).cloned();
        if r.players.is_empty() {
            notes.push("Line-ups, ratings and cards were not kept for matches played before this update; the goals and team numbers are.".into());
        }
    }

    Played { goals, events, half_time, lineups, cards, stats, formations, player_of_match }
}

/// Earlier meetings of the two clubs: this season's, then (when one of them
/// is the career club) older ones from the club's match book. Newest first.
fn meetings(world: &World, career: &Career, f: &Fixture) -> Vec<Meeting> {
    let pair = |a: Id, b: Id| (a == f.home && b == f.away) || (a == f.away && b == f.home);
    let comp = |id: Id| world.competition(id).map(|c| c.short_name.clone()).unwrap_or_default();
    let mut out: Vec<Meeting> = career
        .season
        .fixtures
        .iter()
        .filter(|x| x.id != f.id && pair(x.home, x.away))
        .filter_map(|x| {
            let r = x.result.as_ref()?;
            Some(Meeting {
                fixture_id: Some(x.id),
                date: x.date,
                competition_id: (x.kind != FixtureKind::Friendly).then_some(x.competition_id),
                intl_key: None,
                competition: if x.kind == FixtureKind::Friendly { "Friendly".into() } else { comp(x.competition_id) },
                home_id: x.home,
                home: club_name(world, x.home),
                away_id: x.away,
                away: club_name(world, x.away),
                home_goals: r.home_goals,
                away_goals: r.away_goals,
            })
        })
        .collect();
    let mine = career.club_id;
    if f.home == mine || f.away == mine {
        let opp = if f.home == mine { f.away } else { f.home };
        for b in career.statlab.matches.iter().filter(|b| b.club_id == mine && b.opponent_id == opp && b.season < career.season.year) {
            let at_home = matches!(b.venue, Venue::Home);
            let (h, a, hg, ag) = if at_home { (mine, opp, b.gf, b.ga) } else { (opp, mine, b.ga, b.gf) };
            out.push(Meeting {
                fixture_id: None,
                date: b.date,
                competition_id: Some(b.competition_id),
                intl_key: None,
                competition: comp(b.competition_id),
                home_id: h,
                home: club_name(world, h),
                away_id: a,
                away: club_name(world, a),
                home_goals: hg,
                away_goals: ag,
            });
        }
    }
    out.sort_by(|a, b| b.date.cmp(&a.date));
    out.truncate(10);
    out
}

/// One line on a fixture for the assistant: the score with scorers, or when
/// and where it is.
pub fn summary_line(world: &World, career: &Career, f: &Fixture) -> String {
    let d = build(world, career, f);
    let (h, a) = (&d.fixture.home, &d.fixture.away);
    match &f.result {
        Some(r) => {
            let scorers: Vec<String> = d
                .goals
                .iter()
                .map(|g| {
                    format!(
                        "{} {}'{}",
                        g.player,
                        crate::career::calendar::minute_text(g.minute, g.stoppage),
                        if g.own_goal {
                            " (og)"
                        } else if g.penalty {
                            " (pen)"
                        } else {
                            ""
                        }
                    )
                })
                .collect();
            let mut s = format!("{h} {}-{} {a} ({}, {})", r.home_goals, r.away_goals, d.competition, d.fixture.round_name);
            if !scorers.is_empty() {
                s.push_str(&format!(". Goals: {}", scorers.join(", ")));
            }
            if let Some(p) = &d.player_of_match {
                s.push_str(&format!(". Player of the match: {} ({:.1})", p.name, p.rating));
            }
            s
        }
        None => format!("{h} v {a}, {} {} at {} ({}, {})", d.day, d.kickoff, d.venue, d.competition, d.fixture.round_name),
    }
}

/// Match details for an international match. The two sides are national
/// teams: their ids are 0 and `home_kit.code` / `away_kit.code` carry the
/// nation codes.
pub fn intl_details(world: &World, career: &Career, id: u32) -> Option<MatchDetails> {
    use super::intl::play::nation_name;
    let intl = &career.intl;
    let f = intl.fixture(id)?;
    let kit = |code: &str| {
        let (p, s) = super::intl::data::colours(code);
        super::view::KitView {
            primary: p,
            secondary: s,
            pattern: crate::model::KitPattern::Plain,
            crest: (crate::rng::hash_str(code) & 0xffff_ffff) as u32,
            code: code.to_string(),
        }
    };
    let aggregate = if f.leg == 2 {
        let first = intl.fixtures.iter().find(|g| g.edition == f.edition && g.stage == f.stage && g.tie == f.tie && g.leg == 1).and_then(|g| g.result.as_ref());
        match (first, &f.result) {
            (Some(a), Some(b)) => Some((u16::from(a.away_goals) + u16::from(b.home_goals), u16::from(a.home_goals) + u16::from(b.away_goals))),
            _ => None,
        }
    } else {
        None
    };
    let competition =
        if f.edition == "friendly" { "International friendly".to_string() } else { intl.edition(&f.edition).map(|e| e.name.clone()).unwrap_or_default() };
    let r = f.result.as_ref();
    let row = FixtureRow {
        id: f.id,
        date: f.date,
        competition_id: 0,
        competition: competition.clone(),
        kind: if f.edition == "friendly" {
            FixtureKind::Friendly
        } else if f.knockout {
            FixtureKind::Cup
        } else {
            FixtureKind::League
        },
        round_name: f.label.clone(),
        round: 0,
        home_id: 0,
        home: nation_name(world, &f.home),
        home_kit: kit(&f.home),
        away_id: 0,
        away: nation_name(world, &f.away),
        away_kit: kit(&f.away),
        neutral: f.neutral,
        venue: f.venue.clone(),
        home_goals: r.map(|r| r.home_goals),
        away_goals: r.map(|r| r.away_goals),
        penalties: r.and_then(|r| r.penalties),
        extra_time: r.is_some_and(|r| r.extra_time),
        attendance: r.map(|r| r.attendance),
        away_attendance: r.map(|r| r.away_attendance),
        leg: f.leg,
        aggregate,
        kickoff: "20:45".into(),
        kickoff_set: true,
    };
    let mut notes = Vec::new();
    let stand_ins: Vec<crate::model::Player> = [&f.home, &f.away].iter().filter_map(|c| intl.stand_ins.get(*c)).flatten().cloned().collect();
    let Played { goals, events, half_time, lineups, cards, stats, formations, player_of_match } = played_parts(world, r, &mut notes, &stand_ins);
    let meetings = intl
        .fixtures
        .iter()
        .filter(|x| x.id != f.id && x.result.is_some() && ((x.home == f.home && x.away == f.away) || (x.home == f.away && x.away == f.home)))
        .rev()
        .take(10)
        .map(|x| {
            let r = x.result.as_ref().unwrap();
            Meeting {
                fixture_id: Some(x.id),
                date: x.date,
                competition_id: None,
                intl_key: (x.edition != "friendly").then(|| x.edition.clone()),
                competition: if x.edition == "friendly" { "Friendly".into() } else { intl.edition(&x.edition).map(|e| e.name.clone()).unwrap_or_default() },
                home_id: 0,
                home: nation_name(world, &x.home),
                away_id: 0,
                away: nation_name(world, &x.away),
                home_goals: r.home_goals,
                away_goals: r.away_goals,
            }
        })
        .collect();
    // Who is missing: called-up squad players carrying an injury.
    let absent = [&f.home, &f.away].map(|code| {
        if r.is_some() {
            return Vec::new();
        }
        intl.teams
            .get(code.as_str())
            .map(|t| {
                t.squad
                    .iter()
                    .filter_map(|id| {
                        let s = career.players.get(id)?;
                        (s.injury_days > 0).then(|| Absent { id: *id, name: name(world, *id), reason: format!("Injured, about {} days", s.injury_days) })
                    })
                    .collect()
            })
            .unwrap_or_default()
    });
    if r.is_none() {
        notes.push(format!(
            "{} are ranked {} in the world, {} {}.",
            nation_name(world, &f.home),
            intl.rank_of(&f.home),
            nation_name(world, &f.away),
            intl.rank_of(&f.away)
        ));
    }
    Some(MatchDetails {
        fixture: row,
        played: r.is_some(),
        competition,
        day: long_day(f.date),
        kickoff: "20:45".into(),
        kickoff_note: String::new(),
        venue: f.venue.clone(),
        capacity: 0,
        days_away: career.date.days_until(f.date),
        conditions: None,
        forecast_confidence: None,
        referee_known: false,
        half_time,
        goals,
        events,
        stats,
        cards,
        formations,
        lineups,
        player_of_match,
        standing: [None, None],
        meetings,
        scorers: [Vec::new(), Vec::new()],
        absent,
        notes,
    })
}
