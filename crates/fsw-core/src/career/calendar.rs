//! Building a season: league fixtures, cup plans and play-offs.

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{CompetitionKind, CupStyle, Id, World};
use crate::rng::Rng;

const SAT: u8 = 5;
const TUE: u8 = 1;
const WED: u8 = 2;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FixtureKind {
    League,
    Cup,
    Playoff,
    /// Arranged by the clubs; counts for nothing but fitness.
    Friendly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GoalNote {
    pub minute: u16,
    /// Added time: a goal at 90+3 is minute 90, stoppage 3.
    #[serde(default, skip_serializing_if = "is_zero16")]
    pub stoppage: u16,
    /// 0 home, 1 away.
    pub team: u8,
    pub player: Id,
    pub penalty: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assist: Option<Id>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_goal: bool,
}

/// One player who took part in a match, kept small because every result in
/// the world holds them: (player, side 0/1, started 0/1, position index in
/// `Position::ALL`, shirt number, minutes, rating x10).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ResultPlayer(pub Id, pub u8, pub u8, pub u8, pub u8, pub u8, pub u8);

impl ResultPlayer {
    pub fn id(&self) -> Id {
        self.0
    }
    pub fn team(&self) -> u8 {
        self.1
    }
    pub fn started(&self) -> bool {
        self.2 == 1
    }
    pub fn position(&self) -> crate::model::Position {
        crate::model::Position::ALL[usize::from(self.3).min(9)]
    }
    pub fn number(&self) -> u8 {
        self.4
    }
    pub fn minutes(&self) -> u8 {
        self.5
    }
    pub fn rating(&self) -> f32 {
        f32::from(self.6) / 10.0
    }
}

/// A card, substitution or injury in a result: (minute, side, kind, player,
/// other player). Kind: 1 yellow, 2 red, 3 substitution (player off, other
/// on), 4 injury. Other is 0 when there is none.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ResultEvent(pub u16, pub u8, pub u8, pub Id, pub Id);

impl ResultEvent {
    pub const YELLOW: u8 = 1;
    pub const RED: u8 = 2;
    pub const SUB: u8 = 3;
    pub const INJURY: u8 = 4;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FixtureResult {
    pub home_goals: u8,
    pub away_goals: u8,
    pub extra_time: bool,
    pub penalties: Option<(u8, u8)>,
    pub goals: Vec<GoalNote>,
    pub attendance: u32,
    /// Travelling away supporters included in `attendance`.
    #[serde(default)]
    pub away_attendance: u32,
    /// Both sides' numbers (home first), for the league-wide analytics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<[ResultStats; 2]>,
    /// Who played, with ratings (results from before these were kept have
    /// none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub players: Vec<ResultPlayer>,
    /// Cards, substitutions and injuries, in match order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<ResultEvent>,
    /// Both formations (home first), when kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formations: Option<[String; 2]>,
}

/// One side's numbers in a result.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ResultStats {
    pub possession: f32,
    pub shots: u16,
    pub on_target: u16,
    pub xg: f32,
    pub passes: u16,
    pub pass_pct: f32,
    pub tackles: u16,
    pub fouls: u16,
    pub corners: u16,
}

impl ResultStats {
    pub fn of(s: &crate::matchsim::TeamStats) -> Self {
        ResultStats {
            possession: s.possession,
            shots: s.shots,
            on_target: s.on_target,
            xg: (s.xg * 100.0).round() / 100.0,
            passes: s.passes,
            pass_pct: if s.passes > 0 { (f32::from(s.passes_completed) / f32::from(s.passes) * 100.0).round() } else { 0.0 },
            tackles: s.tackles,
            fouls: s.fouls,
            corners: s.corners,
        }
    }
}

impl FixtureResult {
    /// 0 home win, 1 away win, None for a draw.
    pub fn winner(&self) -> Option<usize> {
        if self.home_goals != self.away_goals {
            return Some(usize::from(self.away_goals > self.home_goals));
        }
        self.penalties.map(|(h, a)| usize::from(a > h))
    }
}

/// Compact per-player telemetry from a full-engine AI fixture (no heatmaps,
/// replays or pass coordinates), feeding Competition Analysis (`STATS`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TrackedPlayer {
    pub id: Id,
    /// 0 home, 1 away.
    pub team: u8,
    /// Index in `Position::ALL` for starters; `255` for substitutes.
    pub pos: u8,
    pub minutes: u16,
    pub rating: f32,
    pub goals: u8,
    pub assists: u8,
    pub shots: u16,
    pub shots_on_target: u16,
    pub xg: f32,
    pub pen_shots: u8,
    pub pen_goals: u8,
    pub pen_xg: f32,
    pub passes: u16,
    pub passes_completed: u16,
    pub progressive: u16,
    pub key_passes: u16,
    pub xa: f32,
    pub tackles: u16,
    pub tackles_attempted: u16,
    pub interceptions: u16,
    pub clearances: u16,
    pub poss_won: u16,
    pub aerials_won: u16,
    pub aerials_lost: u16,
    pub fouls: u16,
    pub touches: u16,
    pub touches_in_box: u16,
    pub dribbles: u16,
    pub dribbles_attempted: u16,
    /// Metres covered in the match.
    pub distance_m: u16,
    pub sprints: u16,
    pub yellow: u8,
    pub red: bool,
}

/// Compact full-engine telemetry kept for AI fixtures simulated on the 2D engine.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TrackedMatch {
    pub players: Vec<TrackedPlayer>,
}

impl TrackedMatch {
    /// Extracts compact per-player telemetry from a full-engine `MatchOutcome`.
    pub fn from_outcome(
        home: &crate::matchsim::TeamSheet,
        away: &crate::matchsim::TeamSheet,
        outcome: &crate::matchsim::MatchOutcome,
    ) -> Option<Self> {
        let a = outcome.analysis.as_deref()?;
        let mut pen_shots: std::collections::HashMap<(u8, Id), (u8, u8, f32)> = std::collections::HashMap::new();
        for sh in &a.shots {
            if matches!(sh.phase, crate::matchsim::analysis::Phase::Penalty) {
                let e = pen_shots.entry((sh.team, sh.player)).or_default();
                e.0 = e.0.saturating_add(1);
                if sh.goal {
                    e.1 = e.1.saturating_add(1);
                }
                e.2 += sh.xg;
            }
        }
        let pos_of = |sheet: &crate::matchsim::TeamSheet, id: Id| -> u8 {
            sheet
                .starters
                .iter()
                .position(|m| m.id == id)
                .and_then(|i| sheet.slots.get(i))
                .and_then(|sl| crate::model::Position::ALL.iter().position(|p| *p == sl.position))
                .map(|i| i as u8)
                .unwrap_or(255)
        };
        let r3 = |v: f32| (v * 1000.0).round() / 1000.0;
        let mut players = Vec::with_capacity(outcome.players.len());
        for l in &outcome.players {
            if l.minutes == 0 {
                continue;
            }
            let pa = a.players.iter().find(|p| p.id == l.id);
            let sheet = if l.team == 0 { home } else { away };
            let (ps, pg, pxg) = pen_shots.get(&(l.team, l.id)).copied().unwrap_or((0, 0, 0.0));
            players.push(TrackedPlayer {
                id: l.id,
                team: l.team,
                pos: pos_of(sheet, l.id),
                minutes: l.minutes,
                rating: l.rating,
                goals: l.goals,
                assists: l.assists,
                shots: pa.map(|p| p.shots).unwrap_or(0),
                shots_on_target: pa.map(|p| p.shots_on_target).unwrap_or(0),
                xg: r3(pa.map(|p| p.xg).unwrap_or(0.0)),
                pen_shots: ps,
                pen_goals: pg,
                pen_xg: r3(pxg),
                passes: pa.map(|p| p.passes).unwrap_or(0),
                passes_completed: pa.map(|p| p.passes_completed).unwrap_or(0),
                progressive: pa.map(|p| p.progressive).unwrap_or(0),
                key_passes: pa.map(|p| p.key_passes).unwrap_or(0),
                xa: r3(pa.map(|p| p.xa).unwrap_or(0.0)),
                tackles: pa.map(|p| p.tackles).unwrap_or(0),
                tackles_attempted: pa.map(|p| p.tackles_attempted).unwrap_or(0),
                interceptions: pa.map(|p| p.interceptions).unwrap_or(0),
                clearances: pa.map(|p| p.clearances).unwrap_or(0),
                poss_won: pa.map(|p| p.poss_won).unwrap_or(0),
                aerials_won: pa.map(|p| p.aerials_won).unwrap_or(0),
                aerials_lost: pa.map(|p| p.aerials_lost).unwrap_or(0),
                fouls: pa.map(|p| p.fouls).unwrap_or(0),
                touches: pa.map(|p| p.touches).unwrap_or(0),
                touches_in_box: pa.map(|p| p.touches_in_box).unwrap_or(0),
                dribbles: pa.map(|p| p.dribbles).unwrap_or(0),
                dribbles_attempted: pa.map(|p| p.dribbles_attempted).unwrap_or(0),
                distance_m: pa.map(|p| p.distance.round().clamp(0.0, 60000.0) as u16).unwrap_or(0),
                sprints: pa.map(|p| p.sprints).unwrap_or(0),
                yellow: l.yellow,
                red: l.red,
            });
        }
        Some(TrackedMatch { players })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fixture {
    pub id: u32,
    pub competition_id: Id,
    pub kind: FixtureKind,
    pub round: u16,
    pub round_name: String,
    pub date: Date,
    pub home: Id,
    pub away: Id,
    /// Played at the National Stadium.
    pub neutral: bool,
    pub knockout: bool,
    pub result: Option<FixtureResult>,
    /// 1 or 2 for the legs of a two-legged tie, 0 for a single match.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub leg: u8,
    /// Where a neutral match is played, when that is not the home club's
    /// national stadium (continental finals).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub venue: Option<String>,
    /// Kick-off, minutes after midnight, once the league has set it (TV
    /// picks); 0 while still to be confirmed. Read it with `ko()`.
    #[serde(default, skip_serializing_if = "is_zero16")]
    pub kickoff: u16,
    /// Picked for live television broadcast by `tv::pick()` (earns a TV facility fee).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub televised: bool,
}

/// A match minute as printed: "57", or "90+3" in added time.
/// No football is played on Christmas Eve or Christmas Day.
pub fn no_match_day(d: Date) -> bool {
    d.month == 12 && (d.day == 24 || d.day == 25)
}

/// Moves league dates off Christmas to Boxing Day, then keeps two days
/// between each date and the one before.
fn clear_christmas(mut dates: Vec<Date>) -> Vec<Date> {
    if !dates.iter().any(|d| no_match_day(*d)) {
        return dates;
    }
    for d in dates.iter_mut() {
        if no_match_day(*d) {
            *d = Date::new(d.year, 12, 26);
        }
    }
    dates.sort();
    for i in 1..dates.len() {
        if dates[i - 1].days_until(dates[i]) < 2 {
            dates[i] = dates[i - 1].add_days(2);
        }
    }
    dates
}

pub fn minute_text(minute: u16, stoppage: u16) -> String {
    if stoppage > 0 {
        format!("{minute}+{stoppage}")
    } else {
        minute.to_string()
    }
}

fn is_zero16(v: &u16) -> bool {
    *v == 0
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

impl Fixture {
    /// One word for the kind of match: "league", "cup", "play-off" or
    /// "friendly".
    pub fn kind_word(&self) -> &'static str {
        match self.kind {
            FixtureKind::League => "league",
            FixtureKind::Cup => "cup",
            FixtureKind::Playoff => "play-off",
            FixtureKind::Friendly => "friendly",
        }
    }

    /// What kind of match this is, in words for everyone who talks about it
    /// (NPCs, the press, the assistant, the AI): "a friendly (only fitness
    /// and match sharpness are at stake; the result counts for nothing)",
    /// "a league match in the Premier Division", "a cup tie in the FA
    /// Trophy (Quarter-final)".
    pub fn occasion(&self, world: &World) -> String {
        let comp = world.competition(self.competition_id).map(|c| c.name.clone()).filter(|n| !n.is_empty());
        let round = if self.round_name.is_empty() { String::new() } else { format!(" ({})", self.round_name) };
        match self.kind {
            FixtureKind::Friendly => "a friendly (only fitness and match sharpness are at stake; the result counts for nothing)".into(),
            FixtureKind::League => match comp {
                Some(c) => format!("a league match in the {c}"),
                None => "a league match".into(),
            },
            FixtureKind::Cup => match comp {
                Some(c) => format!("a cup tie in the {c}{round}"),
                None => format!("a cup tie{round}"),
            },
            FixtureKind::Playoff => match comp {
                Some(c) => format!("a play-off in the {c}{round}"),
                None => format!("a play-off{round}"),
            },
        }
    }

    /// The first leg of a second leg: the same tie with venues swapped.
    pub fn first_leg<'a>(&self, all: &'a [Fixture]) -> Option<&'a Fixture> {
        if self.leg != 2 {
            return None;
        }
        all.iter().find(|f| f.competition_id == self.competition_id && f.leg == 1 && f.round + 1 == self.round && f.home == self.away && f.away == self.home)
    }

    /// Goals the home and away sides carry into this match from a first leg.
    pub fn carried(&self, all: &[Fixture]) -> [u8; 2] {
        match self.first_leg(all).and_then(|f| f.result.as_ref()) {
            Some(r) => [r.away_goals, r.home_goals],
            None => [0, 0],
        }
    }

    /// Aggregate score of a played second leg: home side's, away side's.
    pub fn aggregate(&self, all: &[Fixture]) -> Option<(u16, u16)> {
        let r = self.result.as_ref()?;
        let first = self.first_leg(all)?.result.as_ref()?;
        Some((u16::from(r.home_goals) + u16::from(first.away_goals), u16::from(r.away_goals) + u16::from(first.home_goals)))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CupRound {
    pub date: Date,
    /// Clubs that join the cup in this round.
    pub entrants: Vec<Id>,
    /// Draw within north and south sections.
    pub regional: bool,
    /// Play only enough ties to bring the field down to a power of two.
    pub trim: bool,
    pub drawn: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CupState {
    pub competition_id: Id,
    pub rounds: Vec<CupRound>,
    /// Clubs still in the cup (including those waiting to enter is not counted).
    pub alive: Vec<Id>,
    pub winner: Option<Id>,
    pub runner_up: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayoffState {
    pub competition_id: Id,
    /// Seeded by final league position.
    pub clubs: Vec<Id>,
    pub semi_date: Date,
    pub final_date: Date,
    pub winner: Option<Id>,
}

/// Round-robin pairings (circle method), each club once per round. Venues
/// are then chosen so clubs alternate home and away as far as possible; the
/// second half of the season replays every pairing with venues swapped.
pub fn round_robin(clubs: &[Id], rng: &mut Rng) -> Vec<Vec<(Id, Id)>> {
    use std::collections::HashMap;
    let mut teams: Vec<Option<Id>> = clubs.iter().copied().map(Some).collect();
    rng.shuffle(&mut teams);
    if teams.len() % 2 == 1 {
        teams.push(None);
    }
    let n = teams.len();
    // Last venue (true = home) and how many in a row.
    let mut last: HashMap<Id, (bool, u32)> = HashMap::new();
    let mut homes: HashMap<Id, u32> = HashMap::new();
    let mut first_half = Vec::new();
    for _ in 0..n - 1 {
        let mut round = Vec::new();
        for i in 0..n / 2 {
            if let (Some(a), Some(b)) = (teams[i], teams[n - 1 - i]) {
                // Whoever has been away longest plays at home.
                let score = |t: Id| -> i64 {
                    let (was_home, streak) = last.get(&t).copied().unwrap_or((false, 0));
                    let s = if was_home { -(streak as i64) } else { streak as i64 };
                    s * 100 - i64::from(*homes.get(&t).unwrap_or(&0))
                };
                let (h, aw) = match score(a).cmp(&score(b)) {
                    std::cmp::Ordering::Greater => (a, b),
                    std::cmp::Ordering::Less => (b, a),
                    std::cmp::Ordering::Equal => {
                        if rng.chance(0.5) {
                            (a, b)
                        } else {
                            (b, a)
                        }
                    }
                };
                for (t, home) in [(h, true), (aw, false)] {
                    let e = last.entry(t).or_insert((home, 0));
                    if e.0 == home {
                        e.1 += 1;
                    } else {
                        *e = (home, 1);
                    }
                }
                *homes.entry(h).or_default() += 1;
                round.push((h, aw));
            }
        }
        first_half.push(round);
        let last_team = teams.pop().unwrap();
        teams.insert(1, last_team);
    }
    // The return fixtures run in reverse order, so the turn of the year
    // never strings home or away games together.
    let second: Vec<Vec<(Id, Id)>> = first_half.iter().rev().map(|r| r.iter().map(|&(h, a)| (a, h)).collect()).collect();
    let mut all = first_half;
    all.extend(second);
    all
}

/// The Saturday on or after a date.
fn saturday_on_or_after(d: Date) -> Date {
    d.next_weekday(SAT)
}

/// Dates for a season's fixtures, computed once per season.
pub struct SeasonDates {
    pub year: i32,
    pub shield: Date,
    pub league_start: Date,
    /// Wednesdays reserved for cup rounds.
    pub cup_weeks: Vec<Date>,
    pub league_end: Date,
    /// The international windows of the season (September, October,
    /// November, March and June): the two match days of each, a Thursday
    /// and the Sunday after. Top divisions do not play on the Saturday in
    /// between, and European club football keeps clear of them.
    pub windows: Vec<[Date; 2]>,
}

impl SeasonDates {
    pub fn new(year: i32) -> Self {
        let league_start = saturday_on_or_after(Date::new(year, 8, 8));
        let shield = league_start.add_days(-7);
        let league_end = saturday_on_or_after(Date::new(year + 1, 5, 2));
        let wed = |m: u8, d: u8, y: i32| Date::new(y, m, d).next_weekday(WED);
        let cup_weeks = vec![
            wed(8, 19, year),
            wed(9, 16, year),
            wed(10, 21, year),
            wed(11, 11, year),
            wed(12, 2, year),
            wed(1, 6, year + 1),
            wed(1, 27, year + 1),
            wed(2, 17, year + 1),
            wed(3, 10, year + 1),
            wed(4, 7, year + 1),
        ];
        let windows = intl_windows(year, &cup_weeks, league_end);
        SeasonDates { year, shield, league_start, cup_weeks, league_end, windows }
    }

    /// Whether a date is a Saturday inside an international window.
    pub fn in_window(&self, d: Date) -> bool {
        self.windows.iter().any(|w| w[0] < d && d < w[1])
    }

    /// League match dates as [`SeasonDates::league_dates`]; a top division
    /// (`top`) rests on the international windows' Saturdays and, when it
    /// needs midweek dates, takes them in weeks with no cup round, no
    /// European club football and no international football.
    pub fn league_dates_for(&self, rounds: usize, top: bool) -> Vec<Date> {
        if !top {
            return self.league_dates(rounds);
        }
        let mut saturdays = Vec::new();
        let mut d = self.league_start;
        while d <= self.league_end {
            if !self.in_window(d) {
                saturdays.push(d);
            }
            d = d.add_days(7);
        }
        if rounds < SPREAD_BELOW && rounds > 1 && rounds < saturdays.len() {
            let last = saturdays.len() - 1;
            return clear_christmas((0..rounds).map(|k| saturdays[(k * last + (rounds - 1) / 2) / (rounds - 1)]).collect());
        }
        let mut dates: Vec<Date> = saturdays.iter().copied().take(rounds).collect();
        if rounds > saturdays.len() {
            let mut busy = self.domestic_dates();
            for level in 1..=3u8 {
                let e = self.euro(level);
                busy.extend(e.qualifying.iter().flatten().copied());
                busy.extend(e.league.iter().copied());
                busy.extend(e.playoff.iter().chain(&e.last16).chain(&e.quarter).chain(&e.semi).copied());
            }
            let tuesdays: Vec<Date> =
                saturdays.iter().skip(2).map(|s| s.add_days(3)).filter(|t| *t < self.league_end && busy.iter().all(|b| t.days_until(*b).abs() >= 2)).collect();
            let extra = rounds - saturdays.len();
            for k in 0..extra.min(tuesdays.len()) {
                let idx = (k * tuesdays.len()) / extra + tuesdays.len() / (2 * extra);
                dates.push(tuesdays[idx.min(tuesdays.len() - 1)]);
            }
            dates.sort();
            dates.dedup();
            let mut i = 0;
            while dates.len() < rounds && i < tuesdays.len() {
                if !dates.contains(&tuesdays[i]) {
                    dates.push(tuesdays[i]);
                }
                i += 1;
            }
            dates.sort();
            // Short of free midweeks: the windows' Saturdays after all.
            let mut d = self.league_start;
            while dates.len() < rounds && d <= self.league_end {
                if self.in_window(d) && !dates.contains(&d) {
                    dates.push(d);
                }
                d = d.add_days(7);
            }
            dates.sort();
        }
        clear_christmas(dates)
    }

    /// Match dates for `rounds` league rounds: Saturdays, plus Tuesdays in
    /// weeks without a cup round when a league needs more dates.
    pub fn league_dates(&self, rounds: usize) -> Vec<Date> {
        let mut saturdays = Vec::new();
        let mut d = self.league_start;
        while d <= self.league_end {
            saturdays.push(d);
            d = d.add_days(7);
        }
        // Short leagues (small divisions abroad) spread their rounds over the
        // whole season and finish on the last Saturday with everyone else.
        if rounds < SPREAD_BELOW && rounds > 1 && rounds < saturdays.len() {
            let last = saturdays.len() - 1;
            return clear_christmas((0..rounds).map(|k| saturdays[(k * last + (rounds - 1) / 2) / (rounds - 1)]).collect());
        }
        let mut dates: Vec<Date> = saturdays.iter().copied().take(rounds).collect();
        if rounds > saturdays.len() {
            let extra = rounds - saturdays.len();
            let tuesdays: Vec<Date> = saturdays
                .iter()
                .skip(2)
                .map(|s| s.add_days(3))
                .filter(|t| t.weekday() == TUE && !self.cup_weeks.iter().any(|w| w.add_days(-1) == *t))
                .filter(|t| *t < self.league_end)
                .collect();
            // Spread the extra Tuesdays evenly through the season.
            for k in 0..extra {
                let idx = (k * tuesdays.len()) / extra + tuesdays.len() / (2 * extra);
                dates.push(tuesdays[idx.min(tuesdays.len() - 1)]);
            }
            dates.sort();
            dates.dedup();
            // In case of a collision, add later Tuesdays.
            let mut i = 0;
            while dates.len() < rounds && i < tuesdays.len() {
                if !dates.contains(&tuesdays[i]) {
                    dates.push(tuesdays[i]);
                }
                i += 1;
            }
            dates.sort();
        }
        clear_christmas(dates)
    }

    /// A midweek for cup rounds that only clubs below the top division play
    /// (the lower-league trophy, the main cup's early rounds): the Wednesday
    /// nearest `want` with no shared cup week, no round in `taken` and no
    /// midweek league round of a long league beside it. European weeks are
    /// fine, since none of these clubs play in Europe.
    fn lower_midweek(&self, want: Date, taken: &[Date]) -> Date {
        let first = want.next_weekday(WED);
        let league: Vec<Date> = self.league_dates(LONG_LEAGUE).into_iter().filter(|d| d.weekday() < 5).collect();
        let free = |d: Date| {
            !no_match_day(d)
                && d > self.league_start
                && self.cup_weeks.iter().chain(taken).all(|c| d.days_until(*c).abs() >= 4)
                && league.iter().all(|l| d.days_until(*l).abs() >= 2)
        };
        (0..=6i64).flat_map(|k| [7 * k, -7 * k]).map(|k| first.add_days(k)).find(|&d| free(d)).unwrap_or(first)
    }

    /// The home nation's three cups, on the real pattern, so that no club
    /// can have two cup ties in one week.
    fn home_cups(&self) -> HomeCups {
        let w = &self.cup_weeks;
        let y = self.year;
        // The main cup starts in November with clubs from the third tier
        // down, before the big clubs join in January. Its second round
        // leaves the shared week in early December to the league cup.
        let main_second = self.lower_midweek(w[4].add_days(-9), &[w[3]]);
        let main = vec![w[3], main_second, w[5], w[7], w[8], w[9], w[9].add_days(17), self.cup_final()];
        // The league cup: a first round between the opening weekends, then
        // shared weeks to a semi-final in late January and a final on a
        // Sunday in late February.
        let league = vec![self.league_start.add_days(4), w[0], w[1], w[2], w[4], w[6], w[7].add_days(11)];
        // The lower-league trophy takes free midweeks around both, and has
        // its final on a Sunday in April.
        let mut taken = main.clone();
        taken.extend(&league);
        let mut trophy = Vec::new();
        for want in [Date::new(y, 9, 30), Date::new(y, 11, 4), Date::new(y, 12, 15), Date::new(y + 1, 1, 13), Date::new(y + 1, 2, 24)] {
            let d = self.lower_midweek(want, &taken);
            taken.push(d);
            trophy.push(d);
        }
        trophy.push(w[9].add_days(11));
        HomeCups { main, league, trophy }
    }

    pub fn playoff_semi(&self) -> Date {
        self.league_end.add_days(4)
    }

    pub fn cup_final(&self) -> Date {
        self.league_end.add_days(7)
    }

    pub fn playoff_final(&self) -> Date {
        self.league_end.add_days(14)
    }

    pub fn rollover(&self) -> Date {
        Date::new(self.year + 1, 7, 1)
    }

    /// Dates of a continental competition: Tuesdays for the senior one
    /// (level 1), Thursdays for the next, always in weeks without a domestic
    /// cup round. Finals come after the domestic finals.
    pub fn continental(&self, level: u8) -> ContinentalDates {
        let y = self.year;
        let shift = if level <= 1 { 0 } else { 2 };
        let day = |m: u8, d: u8, yy: i32| Date::new(yy, m, d).next_weekday(TUE).add_days(shift);
        ContinentalDates {
            groups: vec![day(9, 22, y), day(10, 6, y), day(10, 27, y), day(11, 17, y), day(11, 24, y), day(12, 8, y)],
            quarter: [day(2, 23, y + 1), day(3, 16, y + 1)],
            semi: [day(4, 13, y + 1), day(4, 27, y + 1)],
            final_day: if level <= 1 { self.league_end.add_days(21) } else { self.league_end.add_days(11) },
        }
    }

    /// The continental super cup: the Wednesday after the first league weekend.
    pub fn continental_super(&self) -> Date {
        self.league_start.add_days(4)
    }
}

impl SeasonDates {
    /// Every domestic date a European match must keep two days clear of:
    /// cup weeks, the super cups and the cup finals (promotion play-offs
    /// are for clubs below the top division).
    pub fn domestic_dates(&self) -> Vec<Date> {
        let mut d = self.cup_weeks.clone();
        d.extend([self.shield, self.cup_final()]);
        // International windows: both match days and the Monday after.
        for w in &self.windows {
            d.extend([w[0], w[1], w[1].add_days(1)]);
        }
        if self.cup_weeks.len() >= 10 {
            d.extend([self.cup_weeks[7].add_days(11), self.cup_weeks[9].add_days(17)]);
        }
        d
    }

    /// The European calendar of one competition, on the real pattern:
    /// four two-legged qualifying rounds in July and August, eight league
    /// phase matchdays from mid-September to late January, knockout
    /// play-offs in February, the round of 16 in March, quarter-finals in
    /// April, semi-finals at the turn of April and May, and the final after
    /// the domestic finals. Level 1 (Supereuro League) plays on Tuesdays,
    /// levels 2 and 3 on Thursdays. A date that would fall within two days
    /// of a domestic cup round slides on a week.
    pub fn euro(&self, level: u8) -> EuroDates {
        let mut d = self.euro_rounds(level);
        // Finals after the domestic ones: Premieuro on the second Wednesday
        // after the league ends, Segundoeuro a week later, Supereuro on the
        // Saturday after that; all a week on when a semi-final is too close.
        let last_semi = [1u8, 2, 3].iter().map(|&l| if l == level { d.semi[1] } else { self.euro_rounds(l).semi[1] }).max().unwrap();
        let mut base = [self.league_end.add_days(21), self.league_end.add_days(11), self.league_end.add_days(18)];
        while base.iter().any(|f| last_semi.days_until(*f) < 7) {
            base = base.map(|f| f.add_days(7));
        }
        d.final_day = base[usize::from(level.clamp(1, 3)) - 1];
        d
    }

    fn euro_rounds(&self, level: u8) -> EuroDates {
        let y = self.year;
        let thursday = level >= 2;
        let clash = self.domestic_dates();
        // The Tuesday of the week of a date, or that week's Thursday.
        let day = |d: Date| {
            let t = d.add_days(i64::from(TUE) - i64::from(d.weekday()));
            if thursday {
                t.add_days(2)
            } else {
                t
            }
        };
        let free = |d: Date| clash.iter().all(|c| d.days_until(*c).abs() >= 2);
        let step = |last: &mut Option<Date>, want: Date| {
            let mut d = day(want);
            if let Some(l) = *last {
                while l.days_until(d) < 7 {
                    d = d.add_days(7);
                }
            }
            while !free(d) {
                d = d.add_days(7);
            }
            *last = Some(d);
            d
        };
        // Qualifying: Q1 three and a half weeks before the domestic super
        // cups, the play-off round in the second half of August, over
        // before the September international window as the real one is.
        let qualify = |s: Date| {
            let mut last = None;
            let mut q = [[s; 2]; 4];
            for (r, legs) in q.iter_mut().enumerate() {
                for (l, leg) in legs.iter_mut().enumerate() {
                    *leg = step(&mut last, s.add_days(14 * r as i64 + 7 * l as i64));
                }
            }
            q
        };
        let mut s = self.shield.add_days(-25);
        let mut qualifying = qualify(s);
        if let Some(w) = self.windows.first() {
            for _ in 0..4 {
                if qualifying[3][1].days_until(w[0]) >= 2 {
                    break;
                }
                s = s.add_days(-7);
                qualifying = qualify(s);
            }
        }
        let mut last: Option<Date> = Some(qualifying[3][1]);
        let mut next = |want: Date| step(&mut last, want);
        let m = |mo: u8, d: u8, yy: i32| Date::new(yy, mo, d);
        // Level 3 plays six matchdays, October to mid-December.
        let league: Vec<Date> = if level >= 3 {
            vec![m(10, 13, y), m(10, 20, y), m(11, 3, y), m(11, 24, y), m(12, 8, y), m(12, 15, y)]
        } else {
            vec![m(9, 15, y), m(9, 29, y), m(10, 20, y), m(11, 3, y), m(11, 24, y), m(12, 8, y), m(1, 19, y + 1), m(1, 26, y + 1)]
        }
        .into_iter()
        .map(&mut next)
        .collect();
        let playoff = [next(m(2, 16, y + 1)), next(m(2, 23, y + 1))];
        let last16 = [next(m(3, 9, y + 1)), next(m(3, 16, y + 1))];
        let quarter = [next(m(4, 6, y + 1)), next(m(4, 13, y + 1))];
        let semi = [next(m(4, 20, y + 1)), next(m(4, 27, y + 1))];
        // Premieuro final on the Wednesday after the domestic cup final,
        // Segundoeuro a week later, Supereuro on the Saturday after that.
        let final_day = semi[1];
        EuroDates { qualifying, league, playoff, last16, quarter, semi, final_day }
    }

    /// The Supereuro Cup: the Wednesday after the first league weekend.
    pub fn euro_super(&self) -> Date {
        self.league_start.add_days(4)
    }
}

/// Round dates of the home nation's three cups, first round to final.
struct HomeCups {
    main: Vec<Date>,
    league: Vec<Date>,
    trophy: Vec<Date>,
}

/// When a European competition's rounds are played.
#[derive(Debug, Clone)]
pub struct EuroDates {
    /// First and second legs of Q1, Q2, Q3 and the play-off round.
    pub qualifying: [[Date; 2]; 4],
    /// Eight league phase matchdays (six at level 3).
    pub league: Vec<Date>,
    /// Knockout phase play-offs.
    pub playoff: [Date; 2],
    pub last16: [Date; 2],
    pub quarter: [Date; 2],
    pub semi: [Date; 2],
    pub final_day: Date,
}

/// When a continental competition's rounds are played.
#[derive(Debug, Clone)]
pub struct ContinentalDates {
    /// Six group matchdays.
    pub groups: Vec<Date>,
    /// First and second legs.
    pub quarter: [Date; 2],
    pub semi: [Date; 2],
    pub final_day: Date,
}

/// The international windows of the season starting in `year`: two match
/// days each (a Thursday and the Sunday after), in September, October and
/// November, then March and June. A window slides a week on when a domestic
/// cup round falls within two days of it; June waits for the club season.
pub fn intl_windows(year: i32, cup_weeks: &[Date], league_end: Date) -> Vec<[Date; 2]> {
    const THU: u8 = 3;
    let clash = |w: [Date; 2]| cup_weeks.iter().any(|c| w[0].days_until(*c) >= -2 && c.days_until(w[1]) >= -2);
    let window = |start: Date| {
        let mut w = [start.next_weekday(THU), start.next_weekday(THU).add_days(3)];
        for _ in 0..3 {
            if !clash(w) {
                break;
            }
            w = [w[0].add_days(7), w[1].add_days(7)];
        }
        w
    };
    let june = {
        let earliest = league_end.add_days(26).max(Date::new(year + 1, 6, 1));
        let thu = earliest.next_weekday(THU);
        [thu, thu.add_days(3)]
    };
    vec![window(Date::new(year, 9, 3)), window(Date::new(year, 10, 8)), window(Date::new(year, 11, 12)), window(Date::new(year + 1, 3, 22)), june]
}

/// Leagues with fewer rounds than this spread them over the season; longer
/// ones play every Saturday from the start (and add Tuesdays when needed).
const SPREAD_BELOW: usize = 34;

/// Rounds of the longest leagues (24 clubs), which need midweek dates.
const LONG_LEAGUE: usize = 46;

/// The rounds of a league whose clubs meet `robins` times: the double round
/// robin, then again from its start for a third or fourth meeting.
pub fn league_rounds(clubs: &[Id], robins: usize, rng: &mut Rng) -> Vec<Vec<(Id, Id)>> {
    let double = round_robin(clubs, rng);
    if robins == 2 || double.is_empty() {
        return double;
    }
    let half = double.len() / 2;
    (0..robins.max(1) * half).map(|i| double[i % double.len()].clone()).collect()
}

/// League fixtures for every league competition.
pub fn league_fixtures(world: &World, dates: &SeasonDates, rng: &mut Rng, next_id: &mut u32) -> Vec<Fixture> {
    let mut out = Vec::new();
    for comp in world.competitions.iter().filter(|c| c.kind == CompetitionKind::League) {
        let mut r = rng.fork(&comp.key);
        let rounds = league_rounds(&comp.club_ids, comp.robins(), &mut r);
        let days = dates.league_dates_for(rounds.len(), comp.tier == Some(1));
        for (ri, round) in rounds.iter().enumerate() {
            for &(home, away) in round {
                out.push(Fixture {
                    id: *next_id,
                    competition_id: comp.id,
                    kind: FixtureKind::League,
                    round: ri as u16 + 1,
                    round_name: format!("Matchday {}", ri + 1),
                    date: days[ri.min(days.len() - 1)],
                    home,
                    away,
                    neutral: false,
                    knockout: false,
                    result: None,
                    leg: 0,
                    venue: None,
                    kickoff: 0,
                    televised: false,
                });
                *next_id += 1;
            }
        }
    }
    out
}

/// Cup plans: which clubs enter which round and when each round is played.
pub fn cup_plans(world: &World, dates: &SeasonDates) -> Vec<CupState> {
    let w = &dates.cup_weeks;
    let home = dates.home_cups();
    let round = |date: Date, entrants: Vec<Id>, regional: bool, trim: bool| CupRound { date, entrants, regional, trim, drawn: false };
    let mut out = Vec::new();
    for comp in world.competitions.iter().filter(|c| c.kind == CompetitionKind::Cup) {
        // Only clubs of the cup's own nation enter.
        // B teams stay out of their nation's cups, so the number of rounds
        // is counted without them (unless there are too few other clubs).
        let clubs_in = |tiers: &[u8]| -> Vec<Id> {
            let all: Vec<Id> = world.clubs.iter().filter(|c| c.nation == comp.nation && tiers.contains(&c.tier)).map(|c| c.id).collect();
            let first_teams: Vec<Id> = all.iter().copied().filter(|&c| !world.is_reserve_club(c)).collect();
            if first_teams.len() >= 2 {
                first_teams
            } else {
                all
            }
        };
        let rounds = match comp.key.as_str() {
            "kingdom_cup" => home
                .main
                .iter()
                .enumerate()
                .map(|(i, &d)| {
                    let entrants = match i {
                        0 => clubs_in(&[3, 4, 5]),
                        2 => clubs_in(&[1, 2]),
                        _ => vec![],
                    };
                    round(d, entrants, false, false)
                })
                .collect(),
            "pyramid_cup" => home
                .league
                .iter()
                .enumerate()
                .map(|(i, &d)| round(d, if i == 0 { clubs_in(&[1, 2, 3, 4]) } else { vec![] }, false, i == 0))
                .collect(),
            "lower_trophy" => home
                .trophy
                .iter()
                .enumerate()
                .map(|(i, &d)| round(d, if i == 0 { clubs_in(&[3, 4]) } else { vec![] }, i < 2, i == 0))
                .collect(),
            // A nation's main cup abroad: the field is trimmed to a power
            // of two in the first round (the strongest clubs get byes), then
            // one-off ties to a final.
            // Smaller nations (two short divisions) need fewer rounds: they
            // start later and keep the same final day.
            _ if comp.cup_style == Some(CupStyle::National) => {
                let field = clubs_in(&comp.eligible_tiers);
                let needed = (usize::BITS - field.len().saturating_sub(1).leading_zeros()) as usize;
                let mut days = vec![w[0], w[1], w[2], w[4], w[6], w[8], dates.cup_final()];
                let keep = needed.clamp(1, days.len());
                days.drain(..days.len() - keep);
                let mut out: Vec<CupRound> = days.iter().map(|d| round(*d, vec![], false, false)).collect();
                out[0] = round(days[0], field, false, true);
                out
            }
            // Super cups are set up separately; unknown cups are skipped.
            _ => continue,
        };
        out.push(CupState { competition_id: comp.id, rounds, alive: Vec::new(), winner: None, runner_up: None });
    }
    out
}

/// Name of a knockout round from the number of clubs in it.
pub fn round_name(clubs_in_round: usize, index: usize) -> String {
    match clubs_in_round {
        0..=2 => "Final".into(),
        3..=4 => "Semi-final".into(),
        5..=8 => "Quarter-final".into(),
        _ => format!("Round {}", index + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_robin_is_complete_and_balanced() {
        let clubs: Vec<Id> = (1..=24).collect();
        let rounds = round_robin(&clubs, &mut Rng::new(4));
        assert_eq!(rounds.len(), 46);
        let mut pairs = std::collections::HashSet::new();
        for r in &rounds {
            let mut seen = std::collections::HashSet::new();
            for &(h, a) in r {
                assert!(seen.insert(h) && seen.insert(a), "club twice in a round");
                assert!(pairs.insert((h, a)), "repeated fixture");
            }
            assert_eq!(r.len(), 12);
        }
        assert_eq!(pairs.len(), 24 * 23);
        for c in &clubs {
            let home = pairs.iter().filter(|(h, _)| h == c).count();
            assert_eq!(home, 23);
            // No long runs of home or away games.
            let venues: Vec<bool> = rounds.iter().map(|r| r.iter().any(|(h, _)| h == c)).collect();
            let mut run = 1;
            let mut worst = 1;
            for w in venues.windows(2) {
                run = if w[0] == w[1] { run + 1 } else { 1 };
                worst = worst.max(run);
            }
            assert!(worst <= 3, "club {c} has {worst} in a row: {:?}", venues.iter().map(|v| if *v { "H" } else { "A" }).collect::<String>());
        }
    }

    #[test]
    fn continental_dates_keep_clear_of_domestic_rounds() {
        for year in 2026..2070 {
            let d = SeasonDates::new(year);
            let mut domestic: Vec<Date> = d.cup_weeks.clone();
            domestic.extend([d.shield, d.cup_final(), d.playoff_semi(), d.playoff_final(), d.cup_weeks[7].add_days(11), d.cup_weeks[9].add_days(17)]);
            for level in [1, 2] {
                let c = d.continental(level);
                let all: Vec<Date> = c.groups.iter().copied().chain(c.quarter).chain(c.semi).chain([c.final_day]).collect();
                assert!(all.windows(2).all(|w| w[0].days_until(w[1]) >= 7), "{year} level {level}: {all:?}");
                assert!(all[0] > d.league_start && c.final_day < d.rollover());
                for x in all.iter().copied().chain([d.continental_super()]) {
                    for y in &domestic {
                        assert!(x.days_until(*y).abs() >= 2, "{year} level {level}: {x} is too close to {y}");
                    }
                    // Top divisions play on Saturdays only.
                    assert!(x.weekday() != SAT || x == c.final_day, "{year}: {x} is a Saturday");
                }
                assert_eq!(c.groups[0].weekday(), if level == 1 { TUE } else { 3 });
            }
        }
    }

    #[test]
    fn euro_dates_keep_clear_of_domestic_rounds() {
        for year in 2026..2070 {
            let d = SeasonDates::new(year);
            let domestic = d.domestic_dates();
            for level in [1, 2, 3] {
                let e = d.euro(level);
                let mut all: Vec<Date> = e.qualifying.iter().flatten().copied().collect();
                all.extend(e.league.iter().copied());
                all.extend(e.playoff.iter().chain(&e.last16).chain(&e.quarter).chain(&e.semi).copied());
                all.push(e.final_day);
                assert!(all.windows(2).all(|w| w[0].days_until(w[1]) >= 7), "{year} level {level}: {all:?}");
                assert!(all[0] > Date::new(year, 7, 1) && e.final_day < d.rollover(), "{year} level {level}");
                assert!(e.qualifying[3][1] < e.league[0] && *e.league.last().unwrap() < e.playoff[0], "{year} level {level}");
                // Qualifying ends before the league phase of every level starts.
                for x in &all[..all.len() - 1] {
                    for y in &domestic {
                        assert!(x.days_until(*y).abs() >= 2, "{year} level {level}: {x} is too close to {y}");
                    }
                    assert_eq!(x.weekday(), if level == 1 { TUE } else { 3 }, "{year} level {level}: {x}");
                }
            }
            // Losers drop into the competition below in time.
            let (a, b, c) = (d.euro(1), d.euro(2), d.euro(3));
            assert!(a.qualifying[0][1] < c.qualifying[1][0], "{year}: CL Q1 -> SGL Q2");
            assert!(a.qualifying[1][1] < b.qualifying[2][0], "{year}: CL Q2 -> PEL Q3");
            assert!(a.qualifying[2][1] < b.qualifying[3][0], "{year}: CL Q3 -> PEL PO");
            assert!(a.qualifying[3][1] < b.league[0] && b.qualifying[3][1] < c.league[0], "{year}: PO -> league phases");
            assert!(b.qualifying[1][1] < c.qualifying[2][0] && b.qualifying[2][1] < c.qualifying[3][0], "{year}: PEL -> SGL");
            assert!(b.final_day < c.final_day && c.final_day < a.final_day);
            assert!(a.semi[1] < b.final_day);
        }
    }

    #[test]
    fn short_and_triple_leagues_fill_the_season() {
        let d = SeasonDates::new(2026);
        let full = d.league_dates(38);
        for rounds in [18, 22, 26, 30] {
            let dates = d.league_dates(rounds);
            assert_eq!(dates.len(), rounds);
            let mut sorted = dates.clone();
            sorted.dedup();
            assert_eq!(sorted.len(), rounds, "duplicate dates for {rounds} rounds");
            assert_eq!(dates[0], d.league_start);
            assert!(*dates.last().unwrap() >= *full.last().unwrap(), "{rounds} rounds finish early");
        }
        let clubs: Vec<Id> = (1..=12).collect();
        let rounds = league_rounds(&clubs, 3, &mut Rng::new(9));
        assert_eq!(rounds.len(), 33);
        let mut meetings = std::collections::HashMap::new();
        for r in &rounds {
            assert_eq!(r.len(), 6);
            for &(h, a) in r {
                *meetings.entry((h.min(a), h.max(a))).or_insert(0) += 1;
            }
        }
        assert!(meetings.values().all(|&n| n == 3));
        let rounds = league_rounds(&(1..=10).collect::<Vec<Id>>(), 4, &mut Rng::new(9));
        assert_eq!(rounds.len(), 36);
    }

    #[test]
    fn no_league_match_on_christmas() {
        for year in 2024..2040 {
            let d = SeasonDates::new(year);
            for (rounds, top) in [(38, true), (46, false), (30, false), (22, true)] {
                let dates = d.league_dates_for(rounds, top);
                assert_eq!(dates.len(), rounds);
                assert!(dates.iter().all(|x| !no_match_day(*x)), "{year}: {rounds} rounds on Christmas");
                assert!(dates.windows(2).all(|w| w[0].days_until(w[1]) >= 2), "{year}: two league dates in two days");
            }
        }
    }

    #[test]
    fn league_dates_fit_the_season() {
        let d = SeasonDates::new(2026);
        for rounds in [38, 46] {
            let dates = d.league_dates(rounds);
            assert_eq!(dates.len(), rounds);
            let mut sorted = dates.clone();
            sorted.dedup();
            assert_eq!(sorted.len(), rounds, "duplicate dates");
            assert!(dates.iter().all(|x| *x >= d.league_start && *x <= d.league_end));
            assert!(dates.iter().all(|x| !d.cup_weeks.contains(x)));
        }
    }
}
