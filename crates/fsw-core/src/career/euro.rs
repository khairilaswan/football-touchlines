//! The three European club competitions in their real-world format; only
//! the names are the game's own.
//!
//! * Level 1, the **Supereuro League** (Tuesdays): a Champions Path and a
//!   League Path through four two-legged qualifying rounds (Q1, Q2, Q3 and
//!   the play-off round), then a 36-club league phase.
//! * Level 2, the **Premieuro League** (Thursdays): Q2, Q3 (with a
//!   Champions Path for clubs knocked out of the Supereuro League) and the
//!   play-off round, then a 36-club league phase.
//! * Level 3, the **Segundoeuro League** (Thursdays): Q1 to the play-off
//!   round on a Champions Path and a Main Path, then a 36-club league phase.
//!
//! In each league phase the clubs are drawn from four pots of nine (by club
//! coefficient; the Supereuro holders head pot 1) and play two clubs from
//! every pot, one at home and one away, eight matches in all, never a club
//! of their own nation and at most two of any other. The Segundoeuro League
//! has six pots of six and six matches, one against a club from every pot,
//! with one at home and one away in each pair of pots. One table: 1st to 8th
//! go straight into the round of 16, 9th to 24th play two-legged knockout
//! play-offs (9th-16th seeded), 25th to 36th are out. From the round of 16
//! the bracket is fixed by league position (1st and 2nd can only meet in
//! the final), every tie is over two legs with the better-placed club at
//! home second, extra time and penalties after a level aggregate (no away
//! goals), and the final is one match at a host nation's national stadium.
//!
//! Places come from the association ranking (nation coefficients over five
//! seasons) through the real access list: who is champion, runner-up,
//! cup winner and so on decides the competition and the round a club starts
//! in. Clubs knocked out of the qualifying rounds drop into the competition
//! below, as they do in the real thing. The two associations with the best
//! last season get a European Performance Spot in the Supereuro League.
//! With fewer nations than the real continent, the league phases are still
//! filled to 36 by moving the best-placed clubs up from the competition
//! below; with very few clubs the league phases shrink (never below 24) and
//! a competition with too few clubs is not played.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::calendar::{EuroDates, SeasonDates};
use super::{continents, news, Career, Fixture, FixtureKind, TableRow};
use crate::date::Date;
use crate::model::{Competition, CompetitionKind, Id, World};
use crate::rng::Rng;

/// Clubs in a full league phase.
pub const LEAGUE_SIZE: usize = 36;
/// The smallest league phase worth playing (1st-8th, then 9th-24th).
pub const MIN_LEAGUE: usize = 24;
/// League phase matchdays.
pub const MATCHDAYS: usize = 8;

/// Matchdays of the Segundoeuro League's league phase: one match against a
/// club from each of six pots, three at home.
pub const MATCHDAYS_LOWEST: usize = 6;

/// Matches each club plays in the league phase of a competition.
pub fn matchday_count(level: u8) -> usize {
    if level >= 3 {
        MATCHDAYS_LOWEST
    } else {
        MATCHDAYS
    }
}

/// How many pots a league phase is drawn from: four with two opponents
/// from each, or at the lowest level six with one opponent from each.
fn pot_count(level: u8) -> usize {
    if level >= 3 {
        6
    } else {
        4
    }
}

/// What a league phase's number of clubs must divide by: full pots, of an
/// even number of clubs where clubs of one pot meet in single matches.
fn size_step(level: u8) -> usize {
    if level >= 3 {
        12
    } else {
        4
    }
}
/// Fixture round of league phase matchday 1.
pub const LEAGUE_ROUND: u16 = 11;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Q1,
    Q2,
    Q3,
    Playoff,
    League,
    KnockoutPlayoff,
    Last16,
    Quarter,
    Semi,
    Final,
}

impl Stage {
    pub const QUALIFYING: [Stage; 4] = [Stage::Q1, Stage::Q2, Stage::Q3, Stage::Playoff];
    pub const KNOCKOUT: [Stage; 5] = [Stage::KnockoutPlayoff, Stage::Last16, Stage::Quarter, Stage::Semi, Stage::Final];

    /// Fixture round of the first (or only) match.
    pub fn round(self) -> u16 {
        match self {
            Stage::Q1 => 1,
            Stage::Q2 => 3,
            Stage::Q3 => 5,
            Stage::Playoff => 7,
            Stage::League => LEAGUE_ROUND,
            Stage::KnockoutPlayoff => 21,
            Stage::Last16 => 23,
            Stage::Quarter => 25,
            Stage::Semi => 27,
            Stage::Final => 29,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Stage::Q1 => "First qualifying round",
            Stage::Q2 => "Second qualifying round",
            Stage::Q3 => "Third qualifying round",
            Stage::Playoff => "Play-off round",
            Stage::League => "League phase",
            Stage::KnockoutPlayoff => "Knockout phase play-offs",
            Stage::Last16 => "Round of 16",
            Stage::Quarter => "Quarter-finals",
            Stage::Semi => "Semi-finals",
            Stage::Final => "Final",
        }
    }

    pub fn qualifying(self) -> bool {
        self < Stage::League
    }

    fn next(self) -> Stage {
        match self {
            Stage::Q1 => Stage::Q2,
            Stage::Q2 => Stage::Q3,
            Stage::Q3 => Stage::Playoff,
            Stage::Playoff => Stage::League,
            Stage::League => Stage::KnockoutPlayoff,
            Stage::KnockoutPlayoff => Stage::Last16,
            Stage::Last16 => Stage::Quarter,
            Stage::Quarter => Stage::Semi,
            Stage::Semi | Stage::Final => Stage::Final,
        }
    }

    /// The stage a fixture round belongs to.
    pub fn of_round(round: u16) -> Stage {
        match round {
            1 | 2 => Stage::Q1,
            3 | 4 => Stage::Q2,
            5 | 6 => Stage::Q3,
            7 | 8 => Stage::Playoff,
            11..=20 => Stage::League,
            21 | 22 => Stage::KnockoutPlayoff,
            23 | 24 => Stage::Last16,
            25 | 26 => Stage::Quarter,
            27 | 28 => Stage::Semi,
            _ => Stage::Final,
        }
    }
}

/// The qualifying paths.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Path {
    Main,
    Champions,
    League,
}

impl Path {
    pub fn label(self) -> &'static str {
        match self {
            Path::Main => "",
            Path::Champions => "Champions Path",
            Path::League => "League Path",
        }
    }
}

/// Where a club in the access list comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Src {
    /// The next best-placed club in the final table not yet placed.
    Pos(u8),
    /// The national cup winner (or, when it is already placed, the next
    /// best-placed club).
    Cup,
}

type Slot = (u8, Stage, Path, Src);

/// The access list: where each association's clubs enter, by association
/// rank, best competition first. This is the real-world list (2024-27
/// cycle) as the game models it.
fn access(rank: usize) -> Vec<Slot> {
    use Path as P;
    use Src::*;
    use Stage::*;
    let mut s: Vec<Slot> = Vec::new();
    match rank {
        1..=4 => {
            s.extend([(1, League, P::Main, Pos(1)), (1, League, P::Main, Pos(2)), (1, League, P::Main, Pos(3)), (1, League, P::Main, Pos(4))]);
            s.extend([(2, League, P::Main, Cup), (2, League, P::Main, Pos(5)), (3, Playoff, P::Main, Pos(6))]);
        }
        5 => {
            s.extend([(1, League, P::Main, Pos(1)), (1, League, P::Main, Pos(2)), (1, League, P::Main, Pos(3)), (1, Q3, P::League, Pos(4))]);
            s.extend([(2, League, P::Main, Cup), (2, Q3, P::Main, Pos(5)), (3, Playoff, P::Main, Pos(6))]);
        }
        6 => {
            s.extend([(1, League, P::Main, Pos(1)), (1, League, P::Main, Pos(2)), (1, Q3, P::League, Pos(3))]);
            s.extend([(2, League, P::Main, Cup), (2, Q3, P::Main, Pos(4)), (3, Q3, P::Main, Pos(5))]);
        }
        7..=9 => {
            s.extend([(1, League, P::Main, Pos(1)), (1, Q3, P::League, Pos(2))]);
            s.extend([(2, League, P::Main, Cup), (3, Q3, P::Main, Pos(3)), (3, Q2, P::Main, Pos(4))]);
        }
        10 => {
            s.extend([(1, League, P::Main, Pos(1)), (1, Q2, P::League, Pos(2))]);
            s.extend([(2, League, P::Main, Cup), (3, Q3, P::Main, Pos(3)), (3, Q2, P::Main, Pos(4))]);
        }
        11..=12 => {
            s.extend([(1, Playoff, P::Champions, Pos(1)), (1, Q2, P::League, Pos(2))]);
            s.extend([(2, Q3, P::Main, Cup), (3, Q2, P::Main, Pos(3)), (3, Q2, P::Main, Pos(4))]);
        }
        13..=14 => {
            s.extend([(1, Playoff, P::Champions, Pos(1)), (1, Q2, P::League, Pos(2))]);
            s.extend([(2, Q3, P::Main, Cup), (3, Q2, P::Main, Pos(3)), (3, Q1, P::Main, Pos(4))]);
        }
        15 => {
            s.extend([(1, Q2, P::Champions, Pos(1)), (1, Q2, P::League, Pos(2))]);
            s.extend([(2, Q3, P::Main, Cup), (3, Q2, P::Main, Pos(3))]);
        }
        16..=21 => {
            s.extend([(1, Q2, P::Champions, Pos(1))]);
            s.extend([(2, Q2, P::Main, Cup), (3, Q2, P::Main, Pos(2)), (3, Q1, P::Main, Pos(3))]);
        }
        22..=24 => {
            s.extend([(1, Q2, P::Champions, Pos(1))]);
            s.extend([(3, Q2, P::Main, Cup), (3, Q1, P::Main, Pos(2)), (3, Q1, P::Main, Pos(3))]);
        }
        25..=33 => {
            s.extend([(1, Q1, P::Champions, Pos(1))]);
            s.extend([(3, Q1, P::Main, Cup), (3, Q1, P::Main, Pos(2)), (3, Q1, P::Main, Pos(3))]);
        }
        _ => {
            s.extend([(1, Q1, P::Champions, Pos(1))]);
            s.extend([(3, Q1, P::Main, Cup), (3, Q1, P::Main, Pos(2))]);
        }
    }
    s
}

/// What an association rank earns, in words: "Supereuro League: 4 (league
/// phase 4); Premieuro League: 2; Segundoeuro League: 1".
pub fn places_text(rank: usize) -> String {
    let names = ["Supereuro", "Premieuro", "Segundoeuro"];
    let slots = access(rank);
    let mut parts = Vec::new();
    for level in 1..=3u8 {
        let mine: Vec<&Slot> = slots.iter().filter(|s| s.0 == level).collect();
        if mine.is_empty() {
            continue;
        }
        let direct = mine.iter().filter(|s| s.1 == Stage::League).count();
        let first = mine.iter().map(|s| s.1).filter(|s| *s != Stage::League).min();
        let detail = match (direct, first) {
            (d, None) => format!("{d} in the league phase"),
            (0, Some(st)) => format!("from the {}", st.name().to_lowercase()),
            (d, Some(st)) => format!("{d} in the league phase, the rest from the {}", st.name().to_lowercase()),
        };
        parts.push(format!("{} {} ({detail})", names[usize::from(level) - 1], mine.len()));
    }
    parts.join("; ")
}

/// The qualifying rounds each competition has.
fn qualifying_rounds(level: u8) -> Vec<(Stage, Path)> {
    use Path as P;
    use Stage::*;
    match level {
        1 => vec![(Q1, P::Champions), (Q2, P::Champions), (Q2, P::League), (Q3, P::Champions), (Q3, P::League), (Playoff, P::Champions), (Playoff, P::League)],
        2 => vec![(Q2, P::Main), (Q3, P::Champions), (Q3, P::Main), (Playoff, P::Main)],
        _ => vec![(Q1, P::Main), (Q2, P::Champions), (Q2, P::Main), (Q3, P::Champions), (Q3, P::Main), (Playoff, P::Champions), (Playoff, P::Main)],
    }
}

/// Where the winners of a qualifying round go next.
fn winners_to(level: u8, stage: Stage, path: Path) -> (u8, Stage, Path) {
    let next = stage.next();
    if next == Stage::League {
        return (level, Stage::League, Path::Main);
    }
    // The Premieuro play-off round is one draw.
    if level == 2 && next == Stage::Playoff {
        return (level, next, Path::Main);
    }
    (level, next, path)
}

/// Where the losers of a qualifying round drop to, as in the real thing.
fn losers_to(level: u8, stage: Stage, path: Path) -> Option<(u8, Stage, Path)> {
    use Path as P;
    use Stage::*;
    Some(match (level, stage, path) {
        (1, Q1, P::Champions) => (3, Q2, P::Champions),
        (1, Q2, P::Champions) => (2, Q3, P::Champions),
        (1, Q2, P::League) => (2, Q3, P::Main),
        (1, Q3, P::Champions) => (2, Playoff, P::Main),
        (1, Q3, P::League) | (1, Playoff, _) => (2, League, P::Main),
        (2, Q2, P::Main) => (3, Q3, P::Main),
        (2, Q3, P::Champions) => (3, Playoff, P::Champions),
        (2, Q3, P::Main) => (3, Playoff, P::Main),
        (2, Playoff, _) => (3, League, P::Main),
        _ => return None,
    })
}

/// Every round (of any competition) whose winners or losers arrive in
/// this one.
fn feeders(level: u8, stage: Stage, path: Path) -> Vec<(u8, Stage, Path)> {
    let mut out = Vec::new();
    for l in 1..=3u8 {
        for (s, p) in qualifying_rounds(l) {
            if winners_to(l, s, p) == (level, stage, path) || losers_to(l, s, p) == Some((level, stage, path)) {
                out.push((l, s, p));
            }
        }
    }
    out
}

/// One round of two-legged ties (or a one-off final).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Round {
    pub stage: Stage,
    #[serde(default = "main_path")]
    pub path: Path,
    /// Two dates for a two-legged round, one for the final.
    pub dates: Vec<Date>,
    /// Everyone due in this round (direct entrants and arrivals).
    #[serde(default)]
    pub entrants: Vec<Id>,
    /// (first-leg home, second-leg home); (home, away) for a final.
    #[serde(default)]
    pub ties: Vec<(Id, Id)>,
    /// Clubs through without playing (an odd number of entrants).
    #[serde(default)]
    pub byes: Vec<Id>,
    #[serde(default)]
    pub drawn: bool,
    /// Every tie is decided and the clubs have moved on.
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub winners: Vec<Id>,
    #[serde(default)]
    pub losers: Vec<Id>,
    /// The round's own name, where a cup of another continent has one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Single matches at the first club's ground, not a neutral one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_home: bool,
}

fn main_path() -> Path {
    Path::Main
}

impl Round {
    pub(super) fn new(stage: Stage, path: Path, dates: Vec<Date>) -> Self {
        Round {
            stage,
            path,
            dates,
            entrants: Vec::new(),
            ties: Vec::new(),
            byes: Vec::new(),
            drawn: false,
            done: false,
            winners: Vec::new(),
            losers: Vec::new(),
            name: String::new(),
            at_home: false,
        }
    }

    pub fn two_legged(&self) -> bool {
        self.dates.len() == 2
    }

    /// "Third qualifying round (Champions Path)".
    pub fn title(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        match self.path {
            Path::Main => self.stage.name().to_string(),
            p => format!("{} ({})", self.stage.name(), p.label()),
        }
    }
}

/// A group of a cup outside Europe, or one of its league tables.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CupGroup {
    pub name: String,
    /// The part of the draw it belongs to ("West"), when there are several.
    #[serde(default)]
    pub zone: String,
    /// Its clubs, in final order once every match is played.
    pub clubs: Vec<Id>,
}

/// A continental competition this season: one of the European three, or
/// (with `region` set) a cup of another continent (see [`super::continents`]).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EuroCup {
    pub competition_id: Id,
    pub level: u8,
    /// Clubs in the league phase (36, fewer in a small world).
    pub size: usize,
    pub qualifying: Vec<Round>,
    /// League phase clubs: direct entrants, then qualifiers and arrivals.
    pub league_clubs: Vec<Id>,
    /// The four pots, once drawn.
    #[serde(default)]
    pub pots: Vec<Vec<Id>>,
    pub league_dates: Vec<Date>,
    #[serde(default)]
    pub league_drawn: bool,
    /// The final league phase table, once every match is played.
    #[serde(default)]
    pub standings: Vec<Id>,
    /// Knockout play-offs, round of 16, quarter-finals, semi-finals, final.
    pub knockout: Vec<Round>,
    /// Round of 16 in bracket order: (top-eight club, the knockout play-off
    /// tie whose winner it meets). Neighbours meet in the quarter-finals.
    #[serde(default)]
    pub bracket: Vec<(Id, usize)>,
    /// Nation whose national stadium hosts the final.
    pub host: String,
    /// Everyone who took part this season.
    #[serde(default)]
    pub entrants: Vec<Id>,
    pub winner: Option<Id>,
    pub runner_up: Option<Id>,
    /// Empty for the European competitions.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub region: String,
    /// Groups or zone tables of a cup outside Europe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<CupGroup>,
}

impl EuroCup {
    /// Whether this is one of the three European competitions.
    pub fn european(&self) -> bool {
        self.region.is_empty()
    }

    pub fn round(&self, stage: Stage, path: Path) -> Option<&Round> {
        if stage.qualifying() {
            self.qualifying.iter().find(|r| r.stage == stage && r.path == path)
        } else {
            self.knockout.iter().find(|r| r.stage == stage)
        }
    }

    /// The club's league phase position (1-based), once the table is final.
    pub fn league_position(&self, club: Id) -> Option<usize> {
        self.standings.iter().position(|&c| c == club).map(|p| p + 1)
    }
}

/// Club coefficient points by season, kept across seasons.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EuroRecord {
    #[serde(default)]
    pub club_points: BTreeMap<Id, Vec<(i32, f32)>>,
    /// Seasons with European football recorded.
    #[serde(default)]
    pub seasons: Vec<i32>,
}

/// Who enters a competition where.
#[derive(Debug, Clone, Default)]
pub struct CupEntry {
    pub competition_id: Id,
    pub level: u8,
    pub size: usize,
    pub direct: Vec<(Stage, Path, Id)>,
}

/// Who plays in next season's European competitions.
#[derive(Debug, Clone, Default)]
pub struct Entries {
    pub cups: Vec<CupEntry>,
    /// Supereuro Cup: competition and the two holders.
    pub super_cup: Option<(Id, Id, Id)>,
}

// ------------------------------------------------------------ rankings

/// The European competitions, by level.
pub fn competitions(world: &World) -> Vec<&Competition> {
    let mut out: Vec<&Competition> = world.competitions.iter().filter(|c| continents::european(c)).collect();
    out.sort_by_key(|c| (c.level, c.id));
    out
}

/// The super cup between the winners of the two senior European cups.
pub fn european_super(c: &Competition) -> bool {
    c.is_continental_super() && continents::format_of(&c.key).is_none()
}

fn top_division(world: &World, nation: &str) -> Option<Id> {
    world.competitions.iter().find(|c| c.kind == CompetitionKind::League && c.tier == Some(1) && c.nation == nation).map(|c| c.id)
}

/// An association's coefficient (five seasons of club results).
pub fn nation_coefficient(world: &World, code: &str) -> f32 {
    world.nations.iter().find(|n| n.code == code).map(|n| n.record.profile.coefficient).unwrap_or(0.0)
}

/// Whether a nation belongs to the home nation's confederation. Worlds
/// that span several confederations (real-data packs) enter only the home
/// confederation's associations; when either side records none, all do.
fn in_home_confederation(world: &World, code: &str) -> bool {
    let conf = |pick: &dyn Fn(&crate::model::Nation) -> bool| world.nations.iter().find(|n| pick(n)).and_then(|n| n.record.profile.confederation);
    match (conf(&|n| n.name == world.meta.country), conf(&|n| n.code == code)) {
        (Some(home), Some(theirs)) => home == theirs,
        _ => true,
    }
}

/// The associations with a top division, best coefficient first.
pub fn ranking(world: &World) -> Vec<String> {
    let mut nations: Vec<String> =
        world.league_nations().into_iter().filter(|n| top_division(world, n).is_some() && in_home_confederation(world, n) && !continents::plays_elsewhere(world, n)).collect();
    let rep = |code: &str| world.nations.iter().find(|n| n.code == code).map(|n| n.record.reputation).unwrap_or(0);
    nations.sort_by(|a, b| nation_coefficient(world, b).total_cmp(&nation_coefficient(world, a)).then(rep(b).cmp(&rep(a))).then(a.cmp(b)));
    nations
}

/// A club's coefficient: its points over the last five seasons (seasons
/// before the career started are estimated from its reputation), and never
/// less than a fifth of its association's coefficient.
pub fn club_coefficient(world: &World, career: &Career, club: Id) -> f32 {
    let Some(c) = world.club(club) else { return 0.0 };
    let pts = career.euro_record.club_points.get(&club);
    let recent: Vec<i32> = career.euro_record.seasons.iter().rev().take(5).copied().collect();
    let own: f32 = pts.map(|v| v.iter().filter(|(y, _)| recent.contains(y)).map(|(_, p)| p).sum()).unwrap_or(0.0);
    let missing = 5usize.saturating_sub(recent.len()) as f32;
    let base = (f32::from(c.reputation) - 45.0).max(0.0) * 1.6 * missing / 5.0;
    let floor = nation_coefficient(world, &c.nation) * 0.2;
    ((own + base).max(floor) * 1000.0).round() / 1000.0
}

/// The European Performance Spots: the two associations whose clubs did
/// best last season (best coefficients before any season is recorded).
fn performance_spots(world: &World, ranked: &[String]) -> Vec<String> {
    // Only the ranked nations: another confederation's record may run on.
    let last = world.nations.iter().filter(|n| ranked.contains(&n.code)).filter_map(|n| n.record.profile.coefficient_history.last().map(|h| h.0)).max();
    let mut v: Vec<(String, f32)> = ranked
        .iter()
        .map(|code| {
            let n = world.nations.iter().find(|n| &n.code == code);
            let season = match (last, n.and_then(|n| n.record.profile.coefficient_history.last())) {
                (Some(y), Some(h)) if h.0 == y => h.1,
                (Some(_), _) => 0.0,
                (None, _) => nation_coefficient(world, code),
            };
            (code.clone(), season)
        })
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.into_iter().take(2).map(|(c, _)| c).collect()
}

// ------------------------------------------------------------ entries

/// League phase sizes for a world with `pool` top-division clubs in its
/// ranked associations: 36 each while there are clubs enough, else as many
/// as fill the pots evenly (at least 24), else none.
pub fn league_sizes(pool: usize) -> [usize; 3] {
    let mut left = pool;
    let mut out = [0; 3];
    for (i, o) in out.iter_mut().enumerate() {
        let step = size_step(i as u8 + 1);
        let n = (left.min(LEAGUE_SIZE) / step) * step;
        if n >= MIN_LEAGUE {
            *o = n;
            left -= n;
        }
    }
    out
}

/// Whether `club` passes European financial licensing (clubs hit with a
/// severe FFP points deduction for next season, or under both an active
/// deduction and transfer embargo, are excluded from European qualification).
pub fn financially_licensed(career: Option<&Career>, club: Id) -> bool {
    let Some(c) = career else { return true };
    if super::extra::fairplay::next_deduction(c, club) > 0 {
        return false;
    }
    if super::extra::fairplay::deduction(c, club) > 0 && super::extra::fairplay::club_embargo(c, club).is_some() {
        return false;
    }
    true
}

/// Multi-club ownership rule: two clubs sharing the same controlling owner
/// (`owner_id != 0`) cannot compete in the same European competition tier.
/// The higher-priority club keeps its tier; the second club drops to the next
/// lower live European tier without an owner clash, or yields its place to the
/// next eligible club from its nation.
fn enforce_mco(
    world: &World,
    placed: &mut Vec<(u8, Stage, Path, Id)>,
    taken: &mut BTreeSet<Id>,
    live: &[bool; 4],
    orders: &BTreeMap<String, Vec<Id>>,
) {
    let owner_of = |cid: Id| world.club(cid).map(|c| c.owner_id).unwrap_or(0);
    // Track owners already occupying each competition level (1..=3).
    let mut level_owners: [BTreeSet<Id>; 4] = Default::default();
    let mut kept: Vec<(u8, Stage, Path, Id)> = Vec::with_capacity(placed.len());
    let mut clashes: Vec<(u8, Stage, Path, Id)> = Vec::new();
    for &(level, stage, path, club) in placed.iter() {
        let oid = owner_of(club);
        if oid == 0 || level_owners[usize::from(level)].insert(oid) {
            kept.push((level, stage, path, club));
        } else {
            clashes.push((level, stage, path, club));
        }
    }
    if clashes.is_empty() {
        return;
    }
    for (orig_level, stage, path, club) in clashes {
        let oid = owner_of(club);
        // Try dropping the clashing club to the next lower live European tier
        // that doesn't already contain a club under the same owner.
        let mut demoted = false;
        for lower in (orig_level + 1)..=3 {
            if live[usize::from(lower)] && !level_owners[usize::from(lower)].contains(&oid) {
                level_owners[usize::from(lower)].insert(oid);
                kept.push((lower, stage, Path::Main, club));
                demoted = true;
                break;
            }
        }
        // Backfill the vacated original slot with the next eligible club from
        // the same nation that has no owner clash at `orig_level`.
        if let Some(nation) = world.club(club).map(|c| c.nation.as_str()) {
            if let Some(rep) = orders.get(nation).and_then(|ord| {
                ord.iter().copied().find(|&cand| {
                    let coid = owner_of(cand);
                    !taken.contains(&cand) && (coid == 0 || !level_owners[usize::from(orig_level)].contains(&coid))
                })
            }) {
                let roid = owner_of(rep);
                if roid != 0 {
                    level_owners[usize::from(orig_level)].insert(roid);
                }
                taken.insert(rep);
                kept.push((orig_level, stage, path, rep));
            }
        }
        if !demoted {
            taken.remove(&club);
        }
    }
    *placed = kept;
}

/// Builds the entries from each association's final order and cup winner.
fn build_entries(world: &World, career: Option<&Career>, order: &dyn Fn(&str) -> Vec<Id>, cup_winner: &dyn Fn(&str) -> Option<Id>, holders: [Option<Id>; 3]) -> Entries {
    let comps = competitions(world);
    let mut entries = Entries::default();
    if comps.is_empty() {
        return entries;
    }
    let ranked = ranking(world);
    let pool: usize = ranked.iter().map(|n| world.clubs.iter().filter(|c| &c.nation == n && c.tier == 1).count()).sum();
    let sizes = league_sizes(pool);
    for c in &comps {
        let level = c.level.clamp(1, 3);
        entries.cups.push(CupEntry { competition_id: c.id, level, size: sizes[usize::from(level) - 1], direct: Vec::new() });
    }
    let live = |level: u8| entries.cups.iter().any(|e| e.level == level && e.size > 0);
    let live: [bool; 4] = [false, live(1), live(2), live(3)];
    let mut taken: BTreeSet<Id> = BTreeSet::new();
    let mut placed: Vec<(u8, Stage, Path, Id)> = Vec::new();
    let eligible = |c: Id| world.club(c).is_some() && !world.is_reserve_club(c) && financially_licensed(career, c);
    let orders: BTreeMap<String, Vec<Id>> = ranked.iter().map(|n| (n.clone(), order(n).into_iter().filter(|&c| eligible(c)).collect())).collect();
    let next_in = |nation: &str, taken: &BTreeSet<Id>| orders.get(nation).and_then(|o| o.iter().copied().find(|c| !taken.contains(c)));
    // Pass 1: the Supereuro League places and the performance spots.
    for (ri, nation) in ranked.iter().enumerate() {
        for (level, stage, path, _) in access(ri + 1).into_iter().filter(|s| s.0 == 1) {
            if !live[1] {
                break;
            }
            if let Some(club) = next_in(nation, &taken) {
                taken.insert(club);
                placed.push((level, stage, path, club));
            }
        }
    }
    if live[1] {
        for nation in performance_spots(world, &ranked) {
            if let Some(club) = next_in(&nation, &taken) {
                taken.insert(club);
                placed.push((1, Stage::League, Path::Main, club));
            }
        }
    }
    // Pass 2: the holders. The Supereuro and Premieuro holders go into the
    // Supereuro league phase, the Segundoeuro holders into the Premieuro one,
    // unless they are already in the Supereuro League.
    for (i, h) in holders.iter().enumerate() {
        let Some(h) = h.filter(|h| eligible(*h) && !taken.contains(h)) else { continue };
        let level = if i < 2 { 1 } else { 2 };
        if live[usize::from(level)] {
            taken.insert(h);
            placed.push((level, Stage::League, Path::Main, h));
        }
    }
    // Pass 3: everything else, cup winners first in their turn.
    for (ri, nation) in ranked.iter().enumerate() {
        for (level, stage, path, src) in access(ri + 1).into_iter().filter(|s| s.0 > 1) {
            if !live[usize::from(level)] {
                continue;
            }
            let club = match src {
                Src::Cup => cup_winner(nation).filter(|w| !taken.contains(w) && eligible(*w)).or_else(|| next_in(nation, &taken)),
                Src::Pos(_) => next_in(nation, &taken),
            };
            if let Some(club) = club {
                taken.insert(club);
                placed.push((level, stage, path, club));
            }
        }
    }
    enforce_mco(world, &mut placed, &mut taken, &live, &orders);
    for e in entries.cups.iter_mut() {
        e.direct = placed.iter().filter(|p| p.0 == e.level).map(|&(_, s, p, c)| (s, p, c)).collect();
    }
    balance(world, career, &mut entries, &ranked, &orders, &mut taken);
    entries
}

/// How many clubs each round would hold, playing the qualifying rounds out
/// on paper (odd numbers give the best club a bye).
fn counts(entries: &Entries) -> BTreeMap<(u8, Stage, Path), usize> {
    let mut n: BTreeMap<(u8, Stage, Path), usize> = BTreeMap::new();
    let live = |level: u8| entries.cups.iter().any(|e| e.level == level && e.size > 0);
    for e in &entries.cups {
        for &(s, p, _) in &e.direct {
            *n.entry((e.level, s, p)).or_default() += 1;
        }
    }
    for stage in Stage::QUALIFYING {
        for level in 1..=3u8 {
            for (s, p) in qualifying_rounds(level).into_iter().filter(|r| r.0 == stage) {
                let k = n.get(&(level, s, p)).copied().unwrap_or(0);
                let ties = k / 2;
                *n.entry(winners_to(level, s, p)).or_default() += ties + k % 2;
                if let Some(to) = losers_to(level, s, p).filter(|t| live(t.0)) {
                    *n.entry(to).or_default() += ties;
                }
            }
        }
    }
    n
}

/// Moves clubs between competitions until every league phase will hold
/// exactly its number of clubs. In the Supereuro League free places (the
/// holders got in by their league place, or some associations have no clubs
/// here) go to the best clubs of its own qualifying, from the Champions
/// Path and the League Path in turn. After that, short ones take the best-placed clubs of
/// the competition below (the lowest takes clubs not yet placed), full
/// ones send their last direct entrants to the play-off round.
fn balance(world: &World, career: Option<&Career>, entries: &mut Entries, ranked: &[String], orders: &BTreeMap<String, Vec<Id>>, taken: &mut BTreeSet<Id>) {
    let coeff = |c: Id| career.map(|k| club_coefficient(world, k, c)).unwrap_or_else(|| world.club(c).map(|x| f32::from(x.reputation)).unwrap_or(0.0));
    for level in 1..=3u8 {
        let Some(size) = entries.cups.iter().find(|e| e.level == level).map(|e| e.size) else { continue };
        if size == 0 {
            continue;
        }
        let arriving = |e: &Entries| counts(e).get(&(level, Stage::League, Path::Main)).copied().unwrap_or(0);
        let mut turn = [Path::Champions, Path::League];
        for _ in 0..200 {
            let arrive = arriving(entries);
            if arrive == size {
                break;
            }
            let me = entries.cups.iter().position(|e| e.level == level).unwrap();
            if arrive > size {
                // The last direct entrant starts in the play-off round.
                let Some(i) = entries.cups[me].direct.iter().rposition(|d| d.0 == Stage::League) else { break };
                let path = if level == 1 { Path::League } else { Path::Main };
                entries.cups[me].direct[i].0 = Stage::Playoff;
                entries.cups[me].direct[i].1 = path;
                continue;
            }
            // The best club of a qualifying path whose move fills a place
            // (one that only leaves a bye behind it does not).
            if level == 1 {
                let promoted = turn.iter().find_map(|&path| {
                    let direct = &entries.cups[me].direct;
                    let mut order: Vec<usize> = (0..direct.len()).filter(|&i| direct[i].0 != Stage::League && direct[i].1 == path).collect();
                    order.sort_by(|&a, &b| coeff(direct[b].2).total_cmp(&coeff(direct[a].2)).then(a.cmp(&b)));
                    order.into_iter().find_map(|i| {
                        let mut trial = entries.clone();
                        trial.cups[me].direct[i].0 = Stage::League;
                        trial.cups[me].direct[i].1 = Path::Main;
                        (arriving(&trial) > arrive).then_some(trial)
                    })
                });
                if let Some(e) = promoted {
                    *entries = e;
                    turn.reverse();
                    continue;
                }
            }
            // Short: the best club starting lower down moves up (without
            // introducing a multi-club ownership clash in `level`).
            let owner_of = |cid: Id| world.club(cid).map(|c| c.owner_id).unwrap_or(0);
            let taken_owners: BTreeSet<Id> = entries.cups[me].direct.iter().map(|d| owner_of(d.2)).filter(|&o| o != 0).collect();
            let owner_ok = |cid: Id| {
                let oid = owner_of(cid);
                oid == 0 || !taken_owners.contains(&oid)
            };
            let mut moved = None;
            for lower in level + 1..=3 {
                let Some(li) = entries.cups.iter().position(|e| e.level == lower) else { continue };
                // Latest stage first (league phase, play-offs, Q3, ...),
                // then the best coefficient.
                let pick = entries.cups[li]
                    .direct
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| owner_ok(d.2))
                    .max_by(|a, b| a.1 .0.cmp(&b.1 .0).then(coeff(a.1 .2).total_cmp(&coeff(b.1 .2))).then(b.0.cmp(&a.0)));
                if let Some((i, _)) = pick {
                    moved = Some(entries.cups[li].direct.remove(i).2);
                    break;
                }
            }
            let club = moved.or_else(|| {
                // Nobody below: the best-placed club not yet placed, taking
                // the associations in rank order.
                let depth = orders.values().map(Vec::len).max().unwrap_or(0);
                (0..depth).find_map(|d| {
                    ranked
                        .iter()
                        .find_map(|n| orders.get(n).and_then(|o| o.get(d)).copied().filter(|&c| !taken.contains(&c) && owner_ok(c)))
                })
            });
            let Some(club) = club else { break };
            taken.insert(club);
            entries.cups[me].direct.push((Stage::League, Path::Main, club));
        }
    }
}

/// The first season: each association's clubs by reputation stand in for
/// last season's table, and the next club after the league places for its
/// cup winner.
pub(crate) fn initial_entries(world: &World) -> Entries {
    let order = |nation: &str| -> Vec<Id> {
        let mut clubs: Vec<&crate::model::Club> = world.clubs.iter().filter(|c| c.tier == 1 && c.nation == nation && !world.is_reserve_club(c.id)).collect();
        clubs.sort_by(|a, b| b.reputation.cmp(&a.reputation).then(a.id.cmp(&b.id)));
        clubs.iter().map(|c| c.id).collect()
    };
    let mut e = build_entries(world, None, &order, &|_| None, [None, None, None]);
    e.cups.extend(continents::entries(world, None, &order, &|_| None));
    // The Supereuro Cup: the two best-known clubs of different nations.
    if let Some(sc) = world.competitions.iter().find(|c| european_super(c)) {
        let ranked = ranking(world);
        let mut clubs: Vec<&crate::model::Club> = world.clubs.iter().filter(|c| c.tier == 1 && ranked.contains(&c.nation) && !world.is_reserve_club(c.id)).collect();
        clubs.sort_by(|a, b| b.reputation.cmp(&a.reputation).then(a.id.cmp(&b.id)));
        if let Some(a) = clubs.first() {
            if let Some(b) = clubs.iter().find(|c| c.nation != a.nation) {
                e.super_cup = Some((sc.id, a.id, b.id));
            }
        }
    }
    e
}

/// This season's winner of the competition at a level.
fn winner_at(world: &World, career: &Career, level: u8) -> Option<Id> {
    career
        .season
        .euro
        .iter()
        .find(|s| s.european() && s.level == level)
        .and_then(|s| s.winner)
        .or_else(|| career.season.continental.iter().find(|s| world.competition(s.competition_id).is_some_and(|c| c.level == level)).and_then(|s| s.winner))
}

/// Next season's entries from this season's final tables (competition ->
/// clubs in finishing order), the national cup winners and the holders.
pub(crate) fn qualify(world: &World, career: &Career, tables: &BTreeMap<Id, Vec<Id>>, cup_winners: &[(Id, Id)]) -> Entries {
    let order = |nation: &str| -> Vec<Id> { top_division(world, nation).and_then(|t| tables.get(&t)).cloned().unwrap_or_default() };
    let cup = |nation: &str| -> Option<Id> {
        let cup = world.competitions.iter().find(|c| c.nation == nation && c.is_national_cup()).map(|c| c.id)?;
        cup_winners.iter().find(|(c, _)| *c == cup).map(|(_, w)| *w)
    };
    let holders = [winner_at(world, career, 1), winner_at(world, career, 2), winner_at(world, career, 3)];
    let mut e = build_entries(world, Some(career), &order, &cup, holders);
    e.cups.extend(continents::entries(world, Some(career), &order, &cup));
    if let Some(sc) = world.competitions.iter().find(|c| european_super(c)) {
        if let (Some(a), Some(b)) = (holders[0], holders[1]) {
            if a != b && world.club(a).is_some() && world.club(b).is_some() && !world.is_reserve_club(a) && !world.is_reserve_club(b) {
                e.super_cup = Some((sc.id, a, b));
            }
        }
    }
    e
}

/// Maps each European competition level (`1..=3`) to its qualified club ids
/// for next season (for qualification inspection and testing).
pub fn qualify_clubs_by_level(world: &World, career: &Career, tables: &BTreeMap<Id, Vec<Id>>, cup_winners: &[(Id, Id)]) -> BTreeMap<u8, Vec<Id>> {
    let e = qualify(world, career, tables, cup_winners);
    let ours = |id: Id| world.competition(id).is_some_and(continents::european);
    e.cups.into_iter().filter(|c| ours(c.competition_id)).map(|c| (c.level, c.direct.into_iter().map(|(_, _, id)| id).collect())).collect()
}

// ------------------------------------------------------------ season start

/// The nation hosting a final this season, in turn.
fn host(world: &World, year: i32, offset: usize) -> String {
    let nations = ranking(world);
    if nations.is_empty() {
        return String::new();
    }
    // Finals go to the bigger associations more often than the smaller.
    let pool: Vec<&String> = nations.iter().take(12).collect();
    pool[(year.rem_euclid(pool.len() as i32) as usize + offset * 5) % pool.len()].clone()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn add_fixture(career: &mut Career, comp: Id, round: u16, name: String, date: Date, home: Id, away: Id, leg: u8, knockout: bool, venue: Option<String>) {
    career.season.fixtures.push(Fixture {
        id: career.next_fixture_id,
        competition_id: comp,
        kind: FixtureKind::Cup,
        round,
        round_name: name,
        date,
        home,
        away,
        neutral: venue.is_some(),
        knockout,
        result: None,
        leg,
        venue,
        // European nights.
        kickoff: 20 * 60,
        televised: false,
    });
    career.next_fixture_id += 1;
}

/// The number of league phase matches, in words.
fn count_word(level: u8) -> &'static str {
    if level >= 3 {
        "six"
    } else {
        "eight"
    }
}

fn round_dates(d: &EuroDates, stage: Stage) -> Vec<Date> {
    match stage {
        Stage::Q1 => d.qualifying[0].to_vec(),
        Stage::Q2 => d.qualifying[1].to_vec(),
        Stage::Q3 => d.qualifying[2].to_vec(),
        Stage::Playoff => d.qualifying[3].to_vec(),
        Stage::League => d.league.clone(),
        Stage::KnockoutPlayoff => d.playoff.to_vec(),
        Stage::Last16 => d.last16.to_vec(),
        Stage::Quarter => d.quarter.to_vec(),
        Stage::Semi => d.semi.to_vec(),
        Stage::Final => vec![d.final_day],
    }
}

/// Sets up the season's European competitions and the Supereuro Cup.
pub(crate) fn start(world: &World, career: &mut Career, dates: &SeasonDates, entries: Entries) {
    let year = dates.year;
    let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    for e in entries.cups {
        let Some(comp) = world.competition(e.competition_id) else { continue };
        if e.size == 0 {
            continue;
        }
        if let Some(f) = continents::format_of(&comp.key) {
            continents::start(world, career, dates, &e, f);
            continue;
        }
        let d = dates.euro(e.level);
        let mut cup = EuroCup {
            competition_id: e.competition_id,
            level: e.level,
            size: e.size,
            qualifying: qualifying_rounds(e.level).into_iter().map(|(s, p)| Round::new(s, p, round_dates(&d, s))).collect(),
            league_clubs: Vec::new(),
            pots: Vec::new(),
            league_dates: d.league.clone(),
            league_drawn: false,
            standings: Vec::new(),
            knockout: Stage::KNOCKOUT.into_iter().map(|s| Round::new(s, Path::Main, round_dates(&d, s))).collect(),
            bracket: Vec::new(),
            host: host(world, year, usize::from(e.level)),
            entrants: Vec::new(),
            winner: None,
            runner_up: None,
            region: String::new(),
            groups: Vec::new(),
        };
        for &(stage, path, club) in &e.direct {
            if world.club(club).is_none() || cup.entrants.contains(&club) {
                continue;
            }
            cup.entrants.push(club);
            if stage == Stage::League {
                cup.league_clubs.push(club);
            } else if let Some(r) = cup.qualifying.iter_mut().find(|r| r.stage == stage && r.path == path) {
                r.entrants.push(club);
            }
        }
        // Tell the player where their club starts.
        let user = career.club_id;
        if let Some(&(stage, path, _)) = e.direct.iter().find(|d| d.2 == user) {
            let start = if stage == Stage::League {
                format!("go straight into the league phase, {} matches from {}", count_word(e.level), d.league[0])
            } else {
                let r = Round::new(stage, path, round_dates(&d, stage));
                format!("start in the {} on {}", r.title().to_lowercase(), r.dates[0])
            };
            let body = format!(
                "{} are in the {} this season and {start}. The top eight of the 36-club league phase reach the round of 16; 9th to 24th play the knockout play-offs. The final is at the {}.",
                name(user),
                comp.name,
                world.national_stadium(&cup.host)
            );
            career.message("Competitions", &format!("{} place", comp.name), body);
        }
        career.season.euro.push(cup);
    }
    if let Some((comp, a, b)) = entries.super_cup {
        if world.club(a).is_some() && world.club(b).is_some() {
            let venue = world.national_stadium(&host(world, year, 0));
            add_fixture(career, comp, 1, "Final".into(), dates.euro_super(), a, b, 0, true, Some(venue));
        }
    }
    continents::start_world(world, career, dates);
}

// ------------------------------------------------------------ the draws

fn round_done(career: &Career, level: u8, stage: Stage, path: Path) -> bool {
    match career.season.euro.iter().find(|c| c.european() && c.level == level) {
        None => true,
        Some(c) => c.qualifying.iter().find(|r| r.stage == stage && r.path == path).is_none_or(|r| r.done),
    }
}

/// The winner of a tie once it is decided.
pub(super) fn tie_winner(career: &Career, comp: Id, round: &Round, tie: (Id, Id)) -> Option<Id> {
    let fixtures = &career.season.fixtures;
    let r0 = round.stage.round();
    if round.two_legged() {
        let second = fixtures.iter().find(|f| f.competition_id == comp && f.round == r0 + 1 && f.home == tie.1 && f.away == tie.0)?;
        let r = second.result.as_ref()?;
        let (h, a) = second.aggregate(fixtures)?;
        Some(match h.cmp(&a) {
            std::cmp::Ordering::Greater => second.home,
            std::cmp::Ordering::Less => second.away,
            std::cmp::Ordering::Equal => match r.penalties {
                Some((ph, pa)) if pa > ph => second.away,
                _ => second.home,
            },
        })
    } else {
        let f = fixtures.iter().find(|f| f.competition_id == comp && f.round == r0 && f.home == tie.0 && f.away == tie.1)?;
        let r = f.result.as_ref()?;
        Some(if r.winner() == Some(1) { f.away } else { f.home })
    }
}

/// Seeded draw for a qualifying or play-off round: the stronger half by
/// club coefficient against the weaker, never two clubs of one nation when
/// that can be avoided. An odd club out (the best) goes through on a bye.
pub(super) fn draw_ties(world: &World, career: &Career, clubs: &[Id], rng: &mut Rng) -> (Vec<(Id, Id)>, Vec<Id>) {
    let mut sorted: Vec<Id> = clubs.to_vec();
    sorted.sort_by(|a, b| club_coefficient(world, career, *b).total_cmp(&club_coefficient(world, career, *a)).then(a.cmp(b)));
    let mut byes = Vec::new();
    if sorted.len() % 2 == 1 {
        byes.push(sorted.remove(0));
    }
    let half = sorted.len() / 2;
    let (seeded, unseeded) = sorted.split_at(half);
    let nation = |id: Id| world.club_nation(id).to_string();
    let mut best: Option<(usize, Vec<(Id, Id)>)> = None;
    for _ in 0..300 {
        let mut u = unseeded.to_vec();
        rng.shuffle(&mut u);
        let clashes = seeded.iter().zip(&u).filter(|(a, b)| nation(**a) == nation(**b)).count();
        let ties: Vec<(Id, Id)> = seeded.iter().zip(&u).map(|(&s, &x)| if rng.chance(0.5) { (s, x) } else { (x, s) }).collect();
        if best.as_ref().is_none_or(|(c, _)| clashes < *c) {
            best = Some((clashes, ties));
        }
        if clashes == 0 {
            break;
        }
    }
    (best.map(|b| b.1).unwrap_or_default(), byes)
}

pub(super) fn add_ties(career: &mut Career, comp: Id, round: &Round, host: &str, world: &World) {
    let r0 = round.stage.round();
    let title = round.title();
    for &(a, b) in &round.ties {
        if round.two_legged() {
            add_fixture(career, comp, r0, format!("{title}, first leg"), round.dates[0], a, b, 1, false, None);
            add_fixture(career, comp, r0 + 1, format!("{title}, second leg"), round.dates[1], b, a, 2, true, None);
        } else {
            let venue = (!round.at_home).then(|| world.national_stadium(host));
            add_fixture(career, comp, r0, title.clone(), round.dates[0], a, b, 0, true, venue);
        }
    }
}

pub(super) fn announce(world: &World, career: &mut Career, comp: Id, round: &Round) {
    let first = if round.two_legged() { format!("{}, first leg", round.title()) } else { round.title() };
    super::notify_draw(world, career, comp, &first);
    let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    let comp_name = world.competition(comp).map(|c| c.name.clone()).unwrap_or_default();
    let clubs: Vec<Id> = round.ties.iter().flat_map(|&(a, b)| [a, b]).collect();
    if round.ties.is_empty() || clubs.contains(&career.club_id) {
        return;
    }
    let list: Vec<String> = round.ties.iter().take(12).map(|&(a, b)| format!("{} v {}", name(a), name(b))).collect();
    let more = if round.ties.len() > 12 { format!(" and {} more ties", round.ties.len() - 12) } else { String::new() };
    news::draw(career, format!("{comp_name} {} draw", round.title().to_lowercase()), format!("{comp_name} {}: {}{more}.", round.title().to_lowercase(), list.join("; ")), clubs);
}

/// Sends a decided round's clubs on: winners to the next round, losers to
/// the competition below when the access list says so.
fn route(career: &mut Career, level: u8, stage: Stage, path: Path, winners: &[Id], losers: &[Id]) {
    let send = |career: &mut Career, (l, s, p): (u8, Stage, Path), clubs: &[Id]| {
        let Some(cup) = career.season.euro.iter_mut().find(|c| c.european() && c.level == l) else { return };
        for &club in clubs {
            if !cup.entrants.contains(&club) {
                cup.entrants.push(club);
            }
            if s == Stage::League {
                if !cup.league_clubs.contains(&club) {
                    cup.league_clubs.push(club);
                }
            } else if let Some(r) = cup.qualifying.iter_mut().find(|r| r.stage == s && r.path == p) {
                if !r.entrants.contains(&club) {
                    r.entrants.push(club);
                }
            }
        }
    };
    send(career, winners_to(level, stage, path), winners);
    if let Some(to) = losers_to(level, stage, path) {
        send(career, to, losers);
    }
}

/// Runs the draws and moves clubs on. Called every day before and after
/// the day's matches.
pub(crate) fn run(world: &World, career: &mut Career) {
    for _ in 0..12 {
        let mut progress = false;
        for ci in 0..career.season.euro.len() {
            if !career.season.euro[ci].european() {
                progress |= continents::step(world, career, ci);
                continue;
            }
            progress |= step_qualifying(world, career, ci);
            progress |= step_league(world, career, ci);
            progress |= step_knockout(world, career, ci);
        }
        if !progress {
            break;
        }
    }
}

fn step_qualifying(world: &World, career: &mut Career, ci: usize) -> bool {
    let mut progress = false;
    let (level, comp) = (career.season.euro[ci].level, career.season.euro[ci].competition_id);
    for ri in 0..career.season.euro[ci].qualifying.len() {
        let round = career.season.euro[ci].qualifying[ri].clone();
        if round.done {
            continue;
        }
        if !round.drawn {
            if !feeders(level, round.stage, round.path).into_iter().all(|(l, s, p)| round_done(career, l, s, p)) {
                continue;
            }
            let mut rng = career.rng(&format!("euro-{comp}-{:?}-{:?}", round.stage, round.path));
            let (ties, byes) = draw_ties(world, career, &round.entrants, &mut rng);
            let host = career.season.euro[ci].host.clone();
            let r = &mut career.season.euro[ci].qualifying[ri];
            r.ties = ties;
            r.byes = byes;
            r.drawn = true;
            let r = r.clone();
            add_ties(career, comp, &r, &host, world);
            if !r.ties.is_empty() {
                announce(world, career, comp, &r);
                // Entering a qualifying round pays a fixed sum.
                for &c in r.entrants.iter() {
                    pay(world, career, c, prize(level).qualifying, "qualifying");
                }
            }
            progress = true;
        }
        let round = career.season.euro[ci].qualifying[ri].clone();
        let results: Option<Vec<Id>> = round.ties.iter().map(|&t| tie_winner(career, comp, &round, t)).collect();
        let Some(won) = results else { continue };
        let mut winners = round.byes.clone();
        winners.extend(&won);
        let losers: Vec<Id> = round.ties.iter().zip(&won).map(|(&(a, b), &w)| if w == a { b } else { a }).collect();
        let r = &mut career.season.euro[ci].qualifying[ri];
        r.winners = winners.clone();
        r.losers = losers.clone();
        r.done = true;
        route(career, level, round.stage, round.path, &winners, &losers);
        progress = true;
    }
    progress
}

/// Nations with more than half of some pot: their clubs cannot all be
/// kept apart, since each club plays two from its own pot and every pot
/// club takes two of them.
pub fn crowded_nations(world: &World, pots: &[Vec<Id>]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for pot in pots {
        let mut n: BTreeMap<&str, usize> = BTreeMap::new();
        for &c in pot {
            *n.entry(world.club_nation(c)).or_default() += 1;
        }
        out.extend(n.into_iter().filter(|&(_, k)| 2 * k > pot.len()).map(|(nation, _)| nation.to_string()));
    }
    out
}

/// League phase opponents: two from each pot, one at home and one away,
/// none from the club's own nation and at most two from any other nation
/// (relaxed only when the clubs on offer leave no other way). `strict`: 3
/// keeps both rules, 2 only the first, 1 lets clubs of a nation that
/// crowds a pot meet each other, 0 drops both.
pub(super) fn league_pairings(world: &World, pots: &[Vec<Id>], rng: &mut Rng, strict: u8) -> Option<Vec<(Id, Id)>> {
    let nation = |id: Id| world.club_nation(id).to_string();
    let crowded = crowded_nations(world, pots);
    let mut games: Vec<(Id, Id)> = Vec::new();
    let mut vs: BTreeMap<(Id, String), u8> = BTreeMap::new();
    let ok = |vs: &BTreeMap<(Id, String), u8>, a: Id, b: Id| {
        if nation(a) == nation(b) && (strict >= 2 || (strict == 1 && !crowded.contains(&nation(a)))) {
            return false;
        }
        strict < 3 || (vs.get(&(a, nation(b))).copied().unwrap_or(0) < 2 && vs.get(&(b, nation(a))).copied().unwrap_or(0) < 2)
    };
    let add = |vs: &mut BTreeMap<(Id, String), u8>, games: &mut Vec<(Id, Id)>, h: Id, a: Id| {
        *vs.entry((h, nation(a))).or_default() += 1;
        *vs.entry((a, nation(h))).or_default() += 1;
        games.push((h, a));
    };
    let n = pots[0].len();
    for i in 0..pots.len() {
        for j in i..pots.len() {
            let mut placed = false;
            for _ in 0..400 {
                let mut trial_vs = vs.clone();
                let mut trial: Vec<(Id, Id)> = Vec::new();
                let mut good = true;
                if i == j {
                    // Within a pot: a ring, each club at home to the next.
                    let mut ring = pots[i].clone();
                    rng.shuffle(&mut ring);
                    for k in 0..n {
                        let (h, a) = (ring[k], ring[(k + 1) % n]);
                        if !ok(&trial_vs, h, a) {
                            good = false;
                            break;
                        }
                        add(&mut trial_vs, &mut trial, h, a);
                    }
                } else {
                    // Two pots: each club of pot i at home to one of pot j
                    // and away at another.
                    let mut home = pots[j].clone();
                    let mut away = pots[j].clone();
                    rng.shuffle(&mut home);
                    rng.shuffle(&mut away);
                    for k in 0..n {
                        let (c, h, a) = (pots[i][k], home[k], away[k]);
                        if h == a || !ok(&trial_vs, c, h) {
                            good = false;
                            break;
                        }
                        add(&mut trial_vs, &mut trial, c, h);
                        if !ok(&trial_vs, a, c) {
                            good = false;
                            break;
                        }
                        add(&mut trial_vs, &mut trial, a, c);
                    }
                }
                if good {
                    vs = trial_vs;
                    games.extend(trial);
                    placed = true;
                    break;
                }
            }
            if !placed {
                return None;
            }
        }
    }
    Some(games)
}

/// The Segundoeuro League's opponents: one from each pot, its own pot
/// included, under the same nation rules as [`league_pairings`]; of the two
/// matches against each pair of pots (1 and 2, 3 and 4, 5 and 6) one is at
/// home and one away.
fn single_pairings(world: &World, pots: &[Vec<Id>], rng: &mut Rng, strict: u8) -> Option<Vec<(Id, Id)>> {
    let nation = |id: Id| world.club_nation(id).to_string();
    let crowded = crowded_nations(world, pots);
    let mut vs: BTreeMap<(Id, String), u8> = BTreeMap::new();
    let mut games: Vec<(Id, Id)> = Vec::new();
    for i in 0..pots.len() {
        for j in i..pots.len() {
            let mut placed = false;
            for _ in 0..400 {
                let mut other = pots[j].clone();
                rng.shuffle(&mut other);
                // Clubs of one pot pair up; two pots are matched one to one.
                let pairs: Vec<(Id, Id)> =
                    if i == j { other.chunks_exact(2).map(|p| (p[0], p[1])).collect() } else { pots[i].iter().copied().zip(other).collect() };
                let good = pairs.iter().all(|&(a, b)| {
                    let (na, nb) = (nation(a), nation(b));
                    if na == nb {
                        return strict == 0 || (strict == 1 && crowded.contains(&na));
                    }
                    let seen = |c: Id, n: String| vs.get(&(c, n)).copied().unwrap_or(0);
                    strict < 3 || (seen(a, nb) < 2 && seen(b, na) < 2)
                });
                if good {
                    for &(a, b) in &pairs {
                        *vs.entry((a, nation(b))).or_default() += 1;
                        *vs.entry((b, nation(a))).or_default() += 1;
                    }
                    games.extend(pairs);
                    placed = true;
                    break;
                }
            }
            if !placed {
                return None;
            }
        }
    }
    // Home and away: every club has two matches in each pair of pots, so
    // following a match to a club and leaving by that club's other match in
    // the same pair of pots runs in closed loops. Playing each loop in one
    // direction gives every club one home and one away match per pair.
    let pot_of: BTreeMap<Id, usize> = pots.iter().enumerate().flat_map(|(k, p)| p.iter().map(move |&c| (c, k))).collect();
    let mut by_pair: BTreeMap<(Id, usize), Vec<usize>> = BTreeMap::new();
    for (g, &(a, b)) in games.iter().enumerate() {
        by_pair.entry((a, pot_of[&b] / 2)).or_default().push(g);
        by_pair.entry((b, pot_of[&a] / 2)).or_default().push(g);
    }
    let mut out: Vec<Option<(Id, Id)>> = vec![None; games.len()];
    for start in 0..games.len() {
        let (mut g, mut home) = (start, games[start].0);
        while out[g].is_none() {
            let (a, b) = games[g];
            let away = if home == a { b } else { a };
            out[g] = Some((home, away));
            // The club that was away here is at home in its other match.
            let two = &by_pair[&(away, pot_of[&home] / 2)];
            g = if two[0] == g { two[1] } else { two[0] };
            home = away;
        }
    }
    out.into_iter().collect()
}

/// Splits league phase games into matchdays, every club once a matchday.
pub(super) fn matchdays(clubs: &[Id], games: &[(Id, Id)], days: usize, rng: &mut Rng) -> Option<Vec<Vec<(Id, Id)>>> {
    for _ in 0..60 {
        let mut left: Vec<(Id, Id)> = games.to_vec();
        let mut out = Vec::new();
        let mut failed = false;
        for _ in 0..days {
            rng.shuffle(&mut left);
            let mut pick: Vec<usize> = Vec::new();
            let mut budget = 20_000u32;
            if !perfect(clubs, &left, &mut pick, &mut BTreeSet::new(), &mut budget) {
                failed = true;
                break;
            }
            pick.sort_unstable_by(|a, b| b.cmp(a));
            let day: Vec<(Id, Id)> = pick.iter().map(|&i| left.remove(i)).collect();
            out.push(day);
        }
        if !failed && left.is_empty() {
            return Some(out);
        }
    }
    None
}

/// Backtracking search for games covering every club once.
fn perfect(clubs: &[Id], games: &[(Id, Id)], pick: &mut Vec<usize>, used: &mut BTreeSet<Id>, budget: &mut u32) -> bool {
    let Some(&c) = clubs.iter().find(|c| !used.contains(c)) else { return true };
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    for (i, &(h, a)) in games.iter().enumerate() {
        if (h == c || a == c) && !used.contains(&h) && !used.contains(&a) {
            used.insert(h);
            used.insert(a);
            pick.push(i);
            if perfect(clubs, games, pick, used, budget) {
                return true;
            }
            pick.pop();
            used.remove(&h);
            used.remove(&a);
        }
    }
    false
}

/// The league phase table: points, goal difference, goals scored.
pub fn league_table(career: &Career, cup: &EuroCup) -> Vec<TableRow> {
    let played = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.competition_id == cup.competition_id && Stage::of_round(f.round) == Stage::League && f.result.is_some());
    super::table_from(played, &cup.league_clubs)
}

fn step_league(world: &World, career: &mut Career, ci: usize) -> bool {
    let cup = career.season.euro[ci].clone();
    let comp = cup.competition_id;
    if !cup.league_drawn {
        let ready = feeders(cup.level, Stage::League, Path::Main).into_iter().all(|(l, s, p)| round_done(career, l, s, p));
        if !ready {
            return false;
        }
        let mut clubs = cup.league_clubs.clone();
        // Safety: a short field takes the best clubs not in Europe.
        if clubs.len() < cup.size {
            let busy: BTreeSet<Id> = career.season.euro.iter().flat_map(|c| c.entrants.iter().copied()).collect();
            let ranked = ranking(world);
            let mut spare: Vec<&crate::model::Club> = world.clubs.iter().filter(|c| c.tier == 1 && ranked.contains(&c.nation) && !busy.contains(&c.id)).collect();
            spare.sort_by(|a, b| b.reputation.cmp(&a.reputation).then(a.id.cmp(&b.id)));
            for c in spare.into_iter().take(cup.size - clubs.len()) {
                clubs.push(c.id);
            }
        }
        // Too many (never by the access list): the weakest drop out.
        let mut by_coeff = clubs.clone();
        by_coeff.sort_by(|a, b| club_coefficient(world, career, *b).total_cmp(&club_coefficient(world, career, *a)).then(a.cmp(b)));
        let step = size_step(cup.level);
        let n = by_coeff.len().min(cup.size) / step * step;
        by_coeff.truncate(n);
        // Pot 1: the Supereuro holders, then the best coefficients.
        let holder = if cup.level == 1 { holders_in(world, career, &by_coeff) } else { None };
        if let Some(h) = holder {
            by_coeff.retain(|&c| c != h);
            by_coeff.insert(0, h);
        }
        let per = by_coeff.len() / pot_count(cup.level);
        if by_coeff.len() < MIN_LEAGUE {
            // Too few clubs to play it this season.
            let st = &mut career.season.euro[ci];
            st.league_drawn = true;
            st.size = 0;
            st.league_clubs.clear();
            return true;
        }
        let pots: Vec<Vec<Id>> = by_coeff.chunks(per).map(|c| c.to_vec()).collect();
        let mut rng = career.rng(&format!("euro-league-{comp}"));
        let mut schedule = None;
        let crowded = !crowded_nations(world, &pots).is_empty();
        'outer: for strict in [3u8, 2, 1, 0] {
            let tries = match strict {
                3 | 0 => 30,
                1 if !crowded => 0,
                _ => 150,
            };
            for _ in 0..tries {
                let drawn = if cup.level >= 3 { single_pairings(world, &pots, &mut rng, strict) } else { league_pairings(world, &pots, &mut rng, strict) };
                if let Some(games) = drawn {
                    if let Some(days) = matchdays(&by_coeff, &games, matchday_count(cup.level), &mut rng) {
                        schedule = Some(days);
                        break 'outer;
                    }
                }
            }
        }
        let Some(days) = schedule else {
            career.season.euro[ci].league_drawn = true;
            return true;
        };
        for (d, games) in days.iter().enumerate() {
            for &(h, a) in games {
                add_fixture(career, comp, LEAGUE_ROUND + d as u16, format!("League phase, matchday {}", d + 1), cup.league_dates[d], h, a, 0, false, None);
            }
        }
        let st = &mut career.season.euro[ci];
        st.size = by_coeff.len();
        st.league_clubs = by_coeff.clone();
        st.pots = pots.clone();
        st.league_drawn = true;
        for &c in &by_coeff {
            if !st.entrants.contains(&c) {
                st.entrants.push(c);
            }
        }
        for &c in &by_coeff {
            pay(world, career, c, prize(cup.level).participation, "league phase");
        }
        // The draw: the player's opponents, and the pot heads for everyone.
        let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
        let comp_name = world.competition(comp).map(|c| c.name.clone()).unwrap_or_default();
        let user = career.club_id;
        if by_coeff.contains(&user) {
            let mut lines: Vec<String> = Vec::new();
            for (d, games) in days.iter().enumerate() {
                if let Some(&(h, a)) = games.iter().find(|g| g.0 == user || g.1 == user) {
                    let (opp, venue) = if h == user { (a, "home") } else { (h, "away") };
                    lines.push(format!("Matchday {} ({}): {} ({venue})", d + 1, cup.league_dates[d], name(opp)));
                }
            }
            career.message(
                "Competitions",
                &format!("{comp_name} league phase draw"),
                format!(
                    "{} have their {} league phase opponents:\n{}\nThe top eight go straight into the round of 16; 9th to 24th play the knockout play-offs.",
                    name(user),
                    count_word(cup.level),
                    lines.join("\n")
                ),
            );
        }
        let heads: Vec<String> = pots[0].iter().take(4).map(|&c| name(c)).collect();
        news::draw(
            career,
            format!("{comp_name} league phase drawn"),
            format!("The {comp_name} league phase is set: {} clubs, {} matches each. Pot 1 includes {}.", by_coeff.len(), count_word(cup.level), heads.join(", ")),
            by_coeff,
        );
        return true;
    }
    if !cup.standings.is_empty() || cup.league_clubs.is_empty() {
        return false;
    }
    let lp: Vec<&Fixture> = career.season.fixtures.iter().filter(|f| f.competition_id == comp && Stage::of_round(f.round) == Stage::League).collect();
    if lp.is_empty() || lp.iter().any(|f| f.result.is_none()) {
        return false;
    }
    let table: Vec<Id> = league_table(career, &cup).iter().map(|r| r.club_id).collect();
    let p = prize(cup.level);
    for (i, &c) in table.iter().enumerate() {
        pay(world, career, c, p.position * (table.len() - i) as i64, "league position");
    }
    career.season.euro[ci].standings = table.clone();
    // Knockout play-offs: 9th/10th v 23rd/24th, 11th/12th v 21st/22nd,
    // 13th/14th v 19th/20th, 15th/16th v 17th/18th; seeded clubs at home in
    // the second leg. The round of 16 bracket is fixed at the same time.
    let mut rng = career.rng(&format!("euro-ko-{comp}"));
    let mut ties: Vec<(Id, Id)> = Vec::new();
    let mut groups: Vec<[usize; 2]> = Vec::new();
    for g in 0..4 {
        let mut seeded = [table[8 + 2 * g], table[9 + 2 * g]];
        let unseeded = [table[23 - 2 * g], table[22 - 2 * g]];
        if rng.chance(0.5) {
            seeded.swap(0, 1);
        }
        let i = ties.len();
        ties.push((unseeded[0], seeded[0]));
        ties.push((unseeded[1], seeded[1]));
        groups.push([i, i + 1]);
    }
    // 1st/2nd meet the winners from 15th/16th v 17th/18th, 3rd/4th those
    // from 13th/14th v 19th/20th and so on; one of each pair per half.
    let mut half_a: Vec<(Id, usize)> = Vec::new();
    let mut half_b: Vec<(Id, usize)> = Vec::new();
    for k in [0usize, 3, 1, 2] {
        let mut top = [table[2 * k], table[2 * k + 1]];
        if rng.chance(0.5) {
            top.swap(0, 1);
        }
        let mut g = groups[3 - k];
        if rng.chance(0.5) {
            g.swap(0, 1);
        }
        half_a.push((top[0], g[0]));
        half_b.push((top[1], g[1]));
    }
    let st = &mut career.season.euro[ci];
    st.bracket = half_a.into_iter().chain(half_b).collect();
    let r = &mut st.knockout[0];
    r.entrants = table[8..24].to_vec();
    r.ties = ties;
    r.drawn = true;
    let r = r.clone();
    let host = st.host.clone();
    add_ties(career, comp, &r, &host, world);
    announce(world, career, comp, &r);
    for &c in &r.entrants {
        pay(world, career, c, p.playoff, "knockout play-offs");
    }
    // Top eight: straight into the round of 16.
    for &c in &table[..8] {
        pay(world, career, c, p.last16, "round of 16");
    }
    let comp_name = world.competition(comp).map(|c| c.name.clone()).unwrap_or_default();
    let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    let user = career.club_id;
    if let Some(pos) = table.iter().position(|&c| c == user) {
        let what = match pos {
            0..=7 => "straight into the round of 16".to_string(),
            8..=23 => "into the knockout play-offs".to_string(),
            _ => "out of Europe".to_string(),
        };
        career.message(
            "Competitions",
            &format!("{comp_name} league phase over"),
            format!("{} finished {} of {} in the {comp_name} league phase and go {what}.", name(user), super::ordinal(pos as u8 + 1), table.len()),
        );
    }
    true
}

/// Last season's Supereuro League winners, when they are in this field.
fn holders_in(world: &World, career: &Career, clubs: &[Id]) -> Option<Id> {
    let last = career.history.last()?;
    last.cup_winners
        .iter()
        .find(|(comp, _)| world.competition(*comp).is_some_and(|c| continents::european(c) && c.level == 1))
        .map(|(_, w)| *w)
        .filter(|w| clubs.contains(w))
}

fn step_knockout(world: &World, career: &mut Career, ci: usize) -> bool {
    let cup = career.season.euro[ci].clone();
    if cup.winner.is_some() || cup.standings.is_empty() {
        return false;
    }
    let comp = cup.competition_id;
    let pos = |c: Id| cup.league_position(c).unwrap_or(99);
    let p = prize(cup.level);
    for ri in 0..cup.knockout.len() {
        let round = cup.knockout[ri].clone();
        if round.done {
            continue;
        }
        if round.drawn {
            let results: Option<Vec<Id>> = round.ties.iter().map(|&t| tie_winner(career, comp, &round, t)).collect();
            let Some(won) = results else { return false };
            let losers: Vec<Id> = round.ties.iter().zip(&won).map(|(&(a, b), &w)| if w == a { b } else { a }).collect();
            let r = &mut career.season.euro[ci].knockout[ri];
            r.winners = won.clone();
            r.losers = losers.clone();
            r.done = true;
            if round.stage == Stage::Final {
                let w = won[0];
                let st = &mut career.season.euro[ci];
                st.winner = Some(w);
                st.runner_up = losers.first().copied();
                pay(world, career, w, p.winner, "winners");
            }
            return true;
        }
        // Draw this round from the one before.
        let prev = &cup.knockout[ri - 1];
        let ties: Vec<(Id, Id)> = match round.stage {
            Stage::Last16 => cup.bracket.iter().map(|&(top, t)| (prev.winners[t], top)).collect(),
            _ => prev
                .winners
                .chunks(2)
                .filter(|c| c.len() == 2)
                .map(|c| {
                    let (a, b) = (c[0], c[1]);
                    // The better-placed club is at home in the second leg.
                    if round.stage == Stage::Final {
                        (a, b)
                    } else if pos(a) < pos(b) {
                        (b, a)
                    } else {
                        (a, b)
                    }
                })
                .collect(),
        };
        let r = &mut career.season.euro[ci].knockout[ri];
        r.entrants = ties.iter().flat_map(|&(a, b)| [a, b]).collect();
        r.ties = ties;
        r.drawn = true;
        let r = r.clone();
        add_ties(career, comp, &r, &cup.host, world);
        announce(world, career, comp, &r);
        let bonus = match round.stage {
            Stage::Last16 => p.last16,
            Stage::Quarter => p.quarter,
            Stage::Semi => p.semi,
            Stage::Final => p.final_,
            _ => 0,
        };
        // Top-eight clubs were paid for the round of 16 already.
        for &c in &r.entrants {
            if round.stage != Stage::Last16 || pos(c) > 8 {
                pay(world, career, c, bonus, round.stage.name());
            }
        }
        return true;
    }
    false
}

/// Whether a club is still in a European competition.
pub fn still_in(career: &Career, cup: &EuroCup, club: Id) -> bool {
    if !cup.european() {
        return continents::still_in(career, cup, club);
    }
    if cup.winner.is_some() || !cup.entrants.contains(&club) {
        return false;
    }
    let comp = cup.competition_id;
    if career.season.fixtures.iter().any(|f| f.competition_id == comp && f.result.is_none() && (f.home == club || f.away == club)) {
        return true;
    }
    // Waiting for a draw.
    if cup.qualifying.iter().any(|r| !r.drawn && r.entrants.contains(&club)) {
        return true;
    }
    if !cup.league_drawn {
        return cup.league_clubs.contains(&club);
    }
    if cup.standings.is_empty() {
        return cup.league_clubs.contains(&club);
    }
    match cup.knockout.iter().rposition(|r| r.drawn) {
        None => cup.league_position(club).is_some_and(|p| p <= 24),
        Some(ri) => {
            let r = &cup.knockout[ri];
            r.winners.contains(&club) || (!r.done && r.entrants.contains(&club)) || (r.stage == Stage::KnockoutPlayoff && cup.league_position(club).is_some_and(|p| p <= 8))
        }
    }
}

/// The winners of this season's European competitions.
pub(crate) fn winners(career: &Career) -> Vec<(Id, Id)> {
    career.season.euro.iter().filter_map(|s| s.winner.map(|w| (s.competition_id, w))).collect()
}

/// Dates a club may still play on that are not fixtures yet.
pub(crate) fn maybe_busy(career: &Career, club: Id) -> Vec<Date> {
    let mut out = Vec::new();
    for c in career.season.euro.iter().filter(|c| c.winner.is_none() && c.entrants.contains(&club)) {
        // A club with a bye, or whose tie is over, in a round still being
        // played goes on (or down to the competition below) once the round
        // is settled.
        let settling = c.qualifying.iter().any(|r| r.drawn && !r.done && r.entrants.contains(&club));
        if !settling && !still_in(career, c, club) {
            continue;
        }
        for r in c.qualifying.iter().chain(&c.knockout).filter(|r| !r.drawn) {
            out.extend(r.dates.iter().copied());
        }
        if !c.league_drawn {
            // Knocked out of qualifying, a club drops into the league phase
            // or qualifying of a competition below.
            for lower in career.season.euro.iter().filter(|l| l.region == c.region && l.level >= c.level && !l.league_drawn) {
                out.extend(lower.league_dates.iter().copied());
                if lower.level > c.level {
                    for r in lower.qualifying.iter().filter(|r| !r.drawn) {
                        out.extend(r.dates.iter().copied());
                    }
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

// ------------------------------------------------------------ money and points

/// Prize money by competition (pounds), on the real distribution.
#[derive(Debug, Clone, Copy)]
pub struct Prize {
    pub qualifying: i64,
    pub participation: i64,
    pub win: i64,
    pub draw: i64,
    /// For each place from the bottom of the league phase table.
    pub position: i64,
    pub playoff: i64,
    pub last16: i64,
    pub quarter: i64,
    pub semi: i64,
    pub final_: i64,
    pub winner: i64,
}

/// The prize money of a competition under way.
pub fn prize_of(world: &World, cup: &EuroCup) -> Prize {
    continents::prize(world, cup.competition_id).unwrap_or_else(|| prize(cup.level))
}

pub fn prize(level: u8) -> Prize {
    match level {
        1 => Prize {
            qualifying: 400_000,
            participation: 16_000_000,
            win: 1_800_000,
            draw: 600_000,
            position: 240_000,
            playoff: 850_000,
            last16: 9_500_000,
            quarter: 10_700_000,
            semi: 12_800_000,
            final_: 15_800_000,
            winner: 5_500_000,
        },
        2 => Prize {
            qualifying: 300_000,
            participation: 3_700_000,
            win: 385_000,
            draw: 128_000,
            position: 55_000,
            playoff: 250_000,
            last16: 1_500_000,
            quarter: 2_150_000,
            semi: 3_400_000,
            final_: 5_100_000,
            winner: 5_100_000,
        },
        _ => Prize {
            qualifying: 200_000,
            participation: 2_700_000,
            win: 340_000,
            draw: 113_000,
            position: 30_000,
            playoff: 170_000,
            last16: 690_000,
            quarter: 1_100_000,
            semi: 2_150_000,
            final_: 3_400_000,
            winner: 2_550_000,
        },
    }
}

/// The Supereuro Cup: winners and runners-up.
pub const SUPER_CUP_PRIZE: (i64, i64) = (4_300_000, 3_400_000);

pub(super) fn pay(world: &World, career: &mut Career, club: Id, amount: i64, _what: &str) {
    if amount > 0 && world.club(club).is_some() {
        career.pending_prizes.push((club, amount));
    }
}

/// Pays the prize money owed from the day's draws.
pub(crate) fn settle(world: &mut World, career: &mut Career) {
    let owed = std::mem::take(&mut career.pending_prizes);
    for (club, amount) in owed {
        super::extra::finance::continental_bonus(world, career, club, amount);
    }
}

/// Club coefficient points from this season: two for a win, one for a
/// draw (half in qualifying), and bonuses for the league phase and every
/// knockout round reached.
pub fn season_points(world: &World, career: &Career) -> BTreeMap<Id, f32> {
    let mut pts: BTreeMap<Id, f32> = BTreeMap::new();
    for f in &career.season.fixtures {
        let Some(comp) = world.competition(f.competition_id).filter(|c| c.is_continental() && c.key != continents::WORLD) else { continue };
        let Some(r) = &f.result else { continue };
        let euro = career.season.euro.iter().any(|c| c.competition_id == comp.id);
        let scale = if euro && Stage::of_round(f.round).qualifying() { 0.5 } else { 1.0 };
        let win = comp.record.money.more.coefficient_win.unwrap_or(2.0) * scale;
        let draw = comp.record.money.more.coefficient_draw.unwrap_or(1.0) * scale;
        for (club, gf, ga) in [(f.home, r.home_goals, r.away_goals), (f.away, r.away_goals, r.home_goals)] {
            *pts.entry(club).or_default() += match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => win,
                std::cmp::Ordering::Equal => draw,
                std::cmp::Ordering::Less => 0.0,
            };
        }
    }
    for cup in career.season.euro.iter().filter(|c| c.level > 0 && c.region != "world") {
        let (lp, ko) = match cup.level {
            1 => (6.0, 1.5),
            2 => (2.0, 1.0),
            _ => (1.0, 0.5),
        };
        for &c in cup.league_clubs.iter().filter(|_| cup.league_drawn) {
            *pts.entry(c).or_default() += lp;
        }
        for r in cup.knockout.iter().filter(|r| r.drawn && r.stage != Stage::KnockoutPlayoff) {
            for &c in &r.entrants {
                *pts.entry(c).or_default() += ko;
            }
        }
        if let Some(w) = cup.winner {
            *pts.entry(w).or_default() += ko;
        }
    }
    pts
}

/// Records the season's club points and updates every association's
/// coefficient: the season's points of its clubs over the number of clubs
/// it entered, summed over the last five seasons.
pub(crate) fn record_season(world: &mut World, career: &mut Career, year: i32) {
    let pts = season_points(world, career);
    if pts.is_empty() {
        return;
    }
    for (&club, &p) in &pts {
        career.euro_record.club_points.entry(club).or_default().push((year, (p * 100.0).round() / 100.0));
    }
    if !career.euro_record.seasons.contains(&year) {
        career.euro_record.seasons.push(year);
    }
    // Old points beyond five seasons are not needed.
    let keep: Vec<i32> = career.euro_record.seasons.iter().rev().take(5).copied().collect();
    for v in career.euro_record.club_points.values_mut() {
        v.retain(|(y, _)| keep.contains(y));
    }
    career.euro_record.club_points.retain(|_, v| !v.is_empty());
    let mut per: BTreeMap<String, (f32, usize)> = BTreeMap::new();
    for (&club, &p) in &pts {
        let n = world.club_nation(club).to_string();
        let e = per.entry(n).or_default();
        e.0 += p;
        e.1 += 1;
    }
    for n in world.nations.iter_mut() {
        let Some(&(sum, clubs)) = per.get(&n.code) else { continue };
        let season = sum / clubs.max(1) as f32;
        let p = &mut n.record.profile;
        if p.coefficient_history.is_empty() && p.coefficient_start == 0.0 {
            p.coefficient_start = p.coefficient;
        }
        p.coefficient_history.push((year, (season * 1000.0).round() / 1000.0));
        let recent: Vec<f32> = p.coefficient_history.iter().rev().take(5).map(|h| h.1).collect();
        let missing = 5usize.saturating_sub(recent.len()) as f32;
        p.coefficient = ((recent.iter().sum::<f32>() + p.coefficient_start * missing / 5.0) * 1000.0).round() / 1000.0;
    }
}

// ------------------------------------------------------------ old worlds

/// Worlds made before the three competitions: the old two become the
/// Supereuro and Premieuro Leagues, the old super cup the Supereuro Cup,
/// and the Segundoeuro League is added. Ids are kept, so a season under
/// way finishes in the old format and the next one starts in the new.
pub fn upgrade(world: &mut World) {
    // Real-data worlds bring their own competitions, already in the new
    // format: renaming them to the bundled names would undo the pack.
    if !world.meta.provenance.fictional {
        return;
    }
    let def = crate::pack::embedded_continental();
    let Some(def) = def else { return };
    if !world.competitions.iter().any(|c| c.is_continental()) {
        return;
    }
    for cd in &def.competitions {
        match world.competitions.iter_mut().find(|c| c.is_continental() && c.level == cd.level) {
            Some(c) => {
                c.name = cd.name.clone();
                c.short_name = cd.short_name.clone();
                c.format = cd.format.clone();
                c.size = Some(LEAGUE_SIZE as u8);
            }
            None => {
                let template = world.competitions.iter().find(|c| c.is_continental()).cloned().unwrap();
                let id = world.competitions.iter().map(|c| c.id).max().unwrap_or(0) + 1;
                world.competitions.push(Competition {
                    id,
                    key: cd.key.clone(),
                    name: cd.name.clone(),
                    short_name: cd.short_name.clone(),
                    format: cd.format.clone(),
                    level: cd.level,
                    places: Default::default(),
                    cup_winner_enters: false,
                    size: Some(LEAGUE_SIZE as u8),
                    record: Default::default(),
                    ..template
                });
            }
        }
    }
    if let (Some(sd), Some(c)) = (&def.super_cup, world.competitions.iter_mut().find(|c| c.is_continental_super())) {
        c.name = sd.name.clone();
        c.short_name = sd.short_name.clone();
        c.format = sd.format.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate, Pack};

    #[test]
    fn sizes_scale_down() {
        assert_eq!(league_sizes(400), [36, 36, 36]);
        assert_eq!(league_sizes(96), [36, 36, 24]);
        assert_eq!(league_sizes(60), [36, 24, 0]);
        assert_eq!(league_sizes(40), [36, 0, 0]);
        assert_eq!(league_sizes(20), [0, 0, 0]);
    }

    #[test]
    fn routing_feeds_later_rounds() {
        for l in 1..=3u8 {
            for (s, p) in qualifying_rounds(l) {
                let (wl, ws, wp) = winners_to(l, s, p);
                assert!(ws > s && wl == l);
                assert!(ws == Stage::League || qualifying_rounds(wl).contains(&(ws, wp)), "{l} {s:?} {p:?} -> {ws:?} {wp:?}");
                if let Some((ll, ls, lp)) = losers_to(l, s, p) {
                    assert!(ll > l && ls > s);
                    assert!(ls == Stage::League || qualifying_rounds(ll).contains(&(ls, lp)), "{l} {s:?} {p:?} losers");
                }
            }
        }
        for rank in 1..=55 {
            for (l, s, p, _) in access(rank) {
                assert!(s == Stage::League || qualifying_rounds(l).contains(&(s, p)), "rank {rank}: {l} {s:?} {p:?}");
            }
        }
    }

    #[test]
    fn first_season_fills_every_league_phase() {
        let world = generate(&Pack::standard(), 3);
        let e = initial_entries(&world);
        let counts = counts(&e);
        let mut all: Vec<Id> = Vec::new();
        for c in &e.cups {
            if c.size > 0 {
                assert_eq!(counts.get(&(c.level, Stage::League, Path::Main)).copied().unwrap_or(0), c.size, "level {}", c.level);
            }
            all.extend(c.direct.iter().map(|d| d.2));
        }
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(n, all.len(), "a club entered twice");
        assert!(e.super_cup.is_some());
    }

    #[test]
    fn england_alone_has_no_european_cups() {
        let world = generate(&Pack::england(), 3);
        assert!(competitions(&world).is_empty());
        let e = initial_entries(&world);
        assert!(e.cups.is_empty() && e.super_cup.is_none());
    }
}
