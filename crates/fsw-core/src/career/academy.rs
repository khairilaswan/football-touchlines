//! The youth academy: facilities, the head of youth development, academy
//! training and the yearly intake.
//!
//! Every effect is measured from the level a club of its tier normally has,
//! so a club at its tier's level (every AI club, and the career's club until
//! it builds) gets the same intake and growth as before the academy existed.
//!
//! - Facilities: youth training (how fast academy players grow), youth
//!   recruitment (how many youngsters arrive and how high they can go) and
//!   junior coaching (how good they are on arrival). Levels 1 to 5. The owner
//!   pays for an upgrade; a manager or director asks the board.
//! - Youth coaches take academy training. Their quality, the squad size per
//!   coach and the training facilities set the coaching factor that
//!   [`super::training::weekly`] uses for academy players. A youngster moved
//!   up to train with the first team uses the first-team coaches instead.
//! - The head of youth development (the best youth coach, or the one the
//!   player names) previews the intake on 1 February, judges every
//!   youngster's potential, and runs intake day on 15 March for every club in
//!   a playable league.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Id, Player, Position, SquadRole, Staff, StaffRole, World};
use crate::pack::Pack;
use crate::rng::Rng;
use crate::worldgen::{tier_index, PlayerFactory};

use super::training::{self, Session};
use super::Career;

const LOG_KEPT: usize = 40;
const INTAKES_KEPT: usize = 12;
crate::knobs! {
    KNOBS in "academy", group "youth", section "Academy";
    /// A youth coach looks after this many academy players before he is
    /// stretched (clubs start with one youth coach and 14 to 18 youngsters).
    PLAYERS_PER_COACH: f32 = 20.0;
    /// The youth coach rating a club of each tier usually has (the world
    /// generator's staff quality plus the youth coach's specialist boost).
    COACH_REF: [f32; 5] = [80.0, 70.0, 62.0, 55.0, 48.0];
    /// Building cost per level, by tier.
    BUILD_COST: [i64; 5] = [1_500_000, 500_000, 200_000, 90_000, 40_000];
    /// Weekly running cost of each level above the tier's usual one.
    UPKEEP: [i64; 5] = [6_000, 2_000, 800, 400, 150];
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Facility {
    Training,
    Recruitment,
    Junior,
}

impl Facility {
    pub const ALL: [Facility; 3] = [Facility::Training, Facility::Recruitment, Facility::Junior];

    pub fn name(self) -> &'static str {
        match self {
            Facility::Training => "Youth training facilities",
            Facility::Recruitment => "Youth recruitment",
            Facility::Junior => "Junior coaching",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Facility::Training => "Pitches, gym and classrooms at the academy. Better facilities make academy players grow faster.",
            Facility::Recruitment => "How far the club's network reaches for local talent. More youngsters arrive each intake, with higher ceilings.",
            Facility::Junior => "Coaching for the under-12s to under-16s. Intake players arrive more developed.",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Facility::Training => "training",
            Facility::Recruitment => "recruitment",
            Facility::Junior => "junior",
        }
    }
}

pub const LEVEL_NAMES: [&str; 5] = ["Basic", "Adequate", "Good", "Excellent", "Elite"];

pub fn level_name(level: u8) -> &'static str {
    LEVEL_NAMES[usize::from(level.clamp(1, 5)) - 1]
}

/// The level a club of this tier usually has: the neutral reference.
pub fn tier_level(tier: u8) -> u8 {
    match tier {
        1 => 4,
        2 | 3 => 3,
        4 => 2,
        _ => 1,
    }
}

/// How the head of youth development rates a year's intake.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    Weak,
    Average,
    Promising,
    Golden,
}

impl Grade {
    pub fn label(self) -> &'static str {
        match self {
            Grade::Weak => "Weak",
            Grade::Average => "Average",
            Grade::Promising => "Promising",
            Grade::Golden => "Golden generation",
        }
    }

    fn from_roll(g: f64) -> Grade {
        if g < -0.8 {
            Grade::Weak
        } else if g < 0.6 {
            Grade::Average
        } else if g < 1.4 {
            Grade::Promising
        } else {
            Grade::Golden
        }
    }

    fn step(self, up: bool) -> Grade {
        use Grade::*;
        match (self, up) {
            (Weak, true) => Average,
            (Average, true) => Promising,
            (Promising, true) | (Golden, _) => Golden,
            (Weak, false) | (Average, false) => Weak,
            (Promising, false) => Average,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub facility: Facility,
    pub level: u8,
    pub cost: i64,
    pub started: Date,
    pub done: Date,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Request {
    pub facility: Facility,
    pub level: u8,
    pub cost: i64,
    pub asked: Date,
    pub decide_on: Date,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Preview {
    /// The calendar year of the intake.
    pub year: i32,
    pub date: Date,
    /// What the head of youth development expects; he can be wrong.
    pub grade: Grade,
    pub by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Intake {
    pub year: i32,
    pub date: Date,
    /// How good the year really was.
    pub grade: Grade,
    pub players: Vec<Id>,
    /// Names, in case players leave.
    pub names: BTreeMap<Id, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Academy {
    /// Facility levels of the career's club(s); other clubs sit at their
    /// tier's level.
    pub levels: BTreeMap<Id, BTreeMap<Facility, u8>>,
    pub project: Option<Project>,
    pub request: Option<Request>,
    /// The board will not hear another request before this date.
    pub refused_until: Option<Date>,
    /// The head of youth development the player named; `None` picks the
    /// best youth coach.
    pub head_id: Option<Id>,
    /// Training preset key for the academy; empty means "youth".
    pub plan: String,
    /// Academy players who train with the first team.
    pub with_first_team: BTreeSet<Id>,
    pub preview: Option<Preview>,
    pub intakes: Vec<Intake>,
    /// Calendar year of the last intake day that ran.
    pub last_intake: i32,
    pub log: Vec<(Date, String)>,
}

// ---------------------------------------------------------------- dates

pub fn preview_date(intake_year: i32) -> Date {
    Date::new(intake_year, 2, 1)
}

pub fn intake_date(intake_year: i32) -> Date {
    Date::new(intake_year, 3, 15)
}

/// The calendar year of this season's intake.
pub fn intake_year(career: &Career) -> i32 {
    career.season.year + 1
}

// ---------------------------------------------------------------- levels

pub fn level(world: &World, career: &Career, club_id: Id, f: Facility) -> u8 {
    career.academy.levels.get(&club_id).and_then(|m| m.get(&f)).copied().unwrap_or_else(|| reference(world, club_id))
}

fn reference(world: &World, club_id: Id) -> u8 {
    tier_level(world.club(club_id).map(|c| c.tier).unwrap_or(4))
}

/// Levels above (positive) or below the tier's usual level.
fn delta(world: &World, career: &Career, club_id: Id, f: Facility) -> i32 {
    i32::from(level(world, career, club_id, f)) - i32::from(reference(world, club_id))
}

fn tier_of(world: &World, club_id: Id) -> usize {
    tier_index(world.club(club_id).map(|c| c.tier).unwrap_or(4))
}

pub fn build_cost(world: &World, club_id: Id, to_level: u8) -> i64 {
    BUILD_COST()[tier_of(world, club_id)] * i64::from(to_level)
}

pub fn build_days(to_level: u8) -> i64 {
    45 + 30 * i64::from(to_level)
}

/// Weekly running cost of the career club's academy above its tier's usual.
pub fn upkeep(world: &World, career: &Career, club_id: Id) -> i64 {
    let above: i32 = Facility::ALL.iter().map(|&f| delta(world, career, club_id, f).max(0)).sum();
    UPKEEP()[tier_of(world, club_id)] * i64::from(above)
}

/// Runs an academy: clubs in background leagues have none.
pub fn has_academy(world: &World, club_id: Id) -> bool {
    world.club(club_id).and_then(|c| world.competition(c.competition_id)).map(|l| l.playable).unwrap_or(false)
}

// ---------------------------------------------------------------- staff

/// A youth coach's rating for academy work, 1 to 100.
pub fn youth_rating(s: &Staff) -> f32 {
    0.6 * f32::from(s.attributes.youth_development) + 0.4 * f32::from(s.attributes.coaching)
}

pub fn youth_coaches(world: &World, club_id: Id) -> Vec<&Staff> {
    let mut v: Vec<&Staff> = world.club_staff(club_id).filter(|s| s.role.base() == StaffRole::YouthCoach).collect();
    v.sort_by(|a, b| youth_rating(b).total_cmp(&youth_rating(a)).then(a.id.cmp(&b.id)));
    v
}

/// The head of youth development: the one named, else the best youth coach.
pub fn head<'w>(world: &'w World, career: &Career, club_id: Id) -> Option<&'w Staff> {
    let coaches = youth_coaches(world, club_id);
    if club_id == career.club_id {
        if let Some(named) = career.academy.head_id.and_then(|id| coaches.iter().find(|s| s.id == id)) {
            return Some(named);
        }
    }
    coaches.first().copied()
}

fn academy_players(world: &World, career: &Career, club_id: Id) -> Vec<Id> {
    world.squad(club_id).filter(|p| p.squad == SquadRole::Youth && !career.academy.with_first_team.contains(&p.id)).map(|p| p.id).collect()
}

/// Quality of academy coaching, 1 to 100: the head leads, other youth
/// coaches add a little, and too many players per coach dilutes it.
pub fn coaching_quality(world: &World, career: &Career, club_id: Id) -> f32 {
    let coaches = youth_coaches(world, club_id);
    if coaches.is_empty() {
        return 25.0;
    }
    let lead = head(world, career, club_id).map(youth_rating).unwrap_or(25.0);
    let others: f32 = coaches.iter().filter(|s| Some(s.id) != head(world, career, club_id).map(|h| h.id)).map(|s| youth_rating(s) * 0.15).sum();
    let players = academy_players(world, career, club_id).len() as f32;
    let per_coach = players / coaches.len() as f32;
    let stretch = if per_coach > PLAYERS_PER_COACH() { (PLAYERS_PER_COACH() / per_coach).sqrt() } else { 1.0 };
    ((lead + others) * stretch).clamp(1.0, 100.0)
}

/// The coaching factor academy players grow with, on the first team's
/// scale ([`training`]'s 0.75 + 0.5 q). A tier's usual youth coach rates
/// about what its first-team coaches do, so youngsters grow as they did when
/// they trained with the first team; facilities above or below the tier's
/// usual level add or take 6% a level.
pub fn growth_factor(world: &World, career: &Career, club_id: Id) -> f64 {
    let q = coaching_quality(world, career, club_id);
    let coach = 0.75 + 0.5 * f64::from(q) / 100.0;
    let facilities = 1.0 + 0.06 * f64::from(delta(world, career, club_id, Facility::Training));
    coach * facilities
}

/// The academy's training week.
pub fn plan_key(career: &Career) -> &str {
    if career.academy.plan.is_empty() {
        "youth"
    } else {
        &career.academy.plan
    }
}

/// Today's academy sessions.
pub fn sessions_on(career: &Career, date: Date) -> [Session; training::SLOTS] {
    let week = training::preset(plan_key(career)).or_else(|| training::preset("youth")).unwrap();
    week[usize::from(date.weekday())]
}

/// Whether a player trains with the academy rather than the first team.
pub fn trains_in_academy(career: &Career, p: &Player) -> bool {
    p.club_id == Some(career.club_id) && p.squad == SquadRole::Youth && !career.academy.with_first_team.contains(&p.id)
}

// ---------------------------------------------------------------- judging

/// The head of youth development's view of a youngster's potential, in
/// stars (1 to 5) against the club's level. A poor judge is often out by
/// a star; the same judge always says the same about the same player.
pub fn stars(world: &World, career: &Career, club_id: Id, p: &Player) -> u8 {
    let judge = head(world, career, club_id);
    let skill = judge.map(|s| f64::from(s.attributes.judging_potential)).unwrap_or(30.0);
    let mut rng = Rng::new(career.seed).fork(&format!("stars-{}-{}", p.id, judge.map(|s| s.id).unwrap_or(0)));
    let error = rng.normal(0.0, (100.0 - skill).max(5.0) / 9.0);
    let tier = world.club(club_id).map(|c| c.tier).unwrap_or(4);
    let level = PlayerFactory::tier_ability(tier) + f64::from(world.league_strength(club_id));
    let seen = f64::from(p.hidden.potential) + error - level;
    match seen {
        x if x >= 12.0 => 5,
        x if x >= 5.0 => 4,
        x if x >= -2.0 => 3,
        x if x >= -9.0 => 2,
        _ => 1,
    }
}

pub fn stars_text(n: u8) -> &'static str {
    match n {
        5 => "could become a star here",
        4 => "should make our first team",
        3 => "could be a squad player",
        2 => "may play at a lower level",
        _ => "unlikely to make it",
    }
}

// ---------------------------------------------------------------- days

fn note(career: &mut Career, text: String) {
    let date = career.date;
    // The club's people hear about academy news, so youth staff (and the
    // rest of the dressing room) can talk about it.
    let club = career.club_id;
    let fact =
        crate::talk::facts::Draft::new(crate::talk::Topic::Academy, crate::talk::Scope::Group(crate::talk::Group::Dressing(club)), 2, text.clone()).club(club);
    career.talk.add(date, fact);
    career.academy.log.push((date, text));
    while career.academy.log.len() > LOG_KEPT {
        career.academy.log.remove(0);
    }
}

fn head_name(world: &World, career: &Career) -> String {
    head(world, career, career.club_id).map(|s| s.person.full_name()).unwrap_or_else(|| "Academy staff".into())
}

/// Drops stale state: players who left, a named head who left.
pub fn ensure(world: &World, career: &mut Career) {
    let club = career.club_id;
    career.academy.with_first_team.retain(|id| world.player(*id).map(|p| p.club_id == Some(club) && p.squad == SquadRole::Youth).unwrap_or(false));
    if let Some(h) = career.academy.head_id {
        if !world.staff.iter().any(|s| s.id == h && s.club_id == Some(club) && s.role.base() == StaffRole::YouthCoach) {
            career.academy.head_id = None;
        }
    }
}

/// The academy's day: board answers, building work, running costs, the
/// intake preview and intake day.
pub fn daily(world: &mut World, career: &mut Career, pack: &Pack) {
    ensure(world, career);
    let today = career.date;
    let club = career.club_id;
    if career.seat.at_club() {
        board_answer(world, career);
        if let Some(p) = career.academy.project.clone() {
            if p.done <= today {
                career.academy.project = None;
                career.academy.levels.entry(club).or_default().insert(p.facility, p.level);
                let text = format!("{} are now {} (level {}).", p.facility.name(), level_name(p.level).to_lowercase(), p.level);
                note(career, text.clone());
                let from = head_name(world, career);
                career.message(&from, "Academy work finished", format!("The builders have finished. {text}"));
            }
        }
        if today.weekday() == 0 {
            let cost = upkeep(world, career, club);
            if cost > 0 {
                if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                    c.finances.balance -= cost;
                }
                if let Some(cs) = career.clubs.get_mut(&club) {
                    cs.ledger.academy += cost;
                }
            }
        }
    }
    let year = intake_year(career);
    if today == preview_date(year) && has_academy(world, club) && career.seat.at_club() {
        preview(world, career, year);
    }
    if today == intake_date(year) && career.academy.last_intake < year {
        intake(world, career, pack, year);
    }
}

/// A season whose intake day passed before the academy existed (older
/// saves) gets its intake at the season's end.
pub fn catch_up(world: &mut World, career: &mut Career, pack: &Pack) {
    let year = intake_year(career);
    if career.academy.last_intake < year {
        intake(world, career, pack, year);
    }
}

/// How good a club's intake is this year, before anyone sees it.
fn generation(career: &Career, club_id: Id, year: i32) -> f64 {
    Rng::new(career.seed).fork(&format!("generation-{year}-{club_id}")).normal(0.0, 1.0)
}

fn preview(world: &World, career: &mut Career, year: i32) {
    let club = career.club_id;
    let truth = Grade::from_roll(generation(career, club, year));
    let judge = head(world, career, club);
    let skill = judge.map(|s| f64::from(s.attributes.judging_potential)).unwrap_or(30.0);
    let mut rng = Rng::new(career.seed).fork(&format!("preview-{year}"));
    // A good judge is right most of the time; a poor one is out by a grade.
    let grade = if rng.chance((0.35 + skill / 140.0).min(0.95)) { truth } else { truth.step(rng.chance(0.5)) };
    let by = judge.map(|s| s.person.full_name()).unwrap_or_else(|| "Academy staff".into());
    career.academy.preview = Some(Preview { year, date: career.date, grade, by: by.clone() });
    let rec = level(world, career, club, Facility::Recruitment);
    let body = match grade {
        Grade::Golden => {
            "I have seen nothing like this group. There are two or three in the under-16s who could go all the way, and the rest are not far behind."
        }
        Grade::Promising => "A promising group. One or two have a real chance of making the first team if they keep working.",
        Grade::Average => "A normal year. Some honest players and maybe one who surprises us.",
        Grade::Weak => "I will be straight with you: it is a thin year. I would not expect anyone in this group to play for the first team.",
    };
    let staff_note = if judge.is_none() { " We have no youth coach, so this is a guess from the academy staff." } else { "" };
    career.message(
        &by,
        "Youth intake preview",
        format!(
            "Intake day is {}. My view of this year's group: {}. {body} Our youth recruitment is {} (level {rec}).{staff_note}",
            crate::talk::day_text(intake_date(year)),
            grade.label().to_lowercase(),
            level_name(rec).to_lowercase(),
        ),
    );
    note(career, format!("{by} previewed the {year} intake as {}.", grade.label().to_lowercase()));
}

/// Staff who should know the academy in detail: youth coaches, the head of
/// youth development and the football directors.
pub fn knows_academy(s: &Staff) -> bool {
    matches!(s.role.base(), StaffRole::YouthCoach | StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector)
}

/// What an academy-minded staff member of the career's club knows without
/// being told: facility levels, building work, the best prospects, the next
/// intake and the last one. Empty for anyone else.
pub fn talk_lines(world: &World, career: &Career, staff_id: Id) -> Vec<String> {
    let club = career.club_id;
    let Some(s) = world.staff.iter().find(|s| s.id == staff_id) else { return Vec::new() };
    if s.club_id != Some(club) || !knows_academy(s) || !has_academy(world, club) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let levels: Vec<String> = Facility::ALL
        .iter()
        .map(|&f| {
            let l = level(world, career, club, f);
            format!("{} {} ({l} of 5)", f.name().to_lowercase(), level_name(l).to_lowercase())
        })
        .collect();
    let head = head(world, career, club).map(|h| if h.id == staff_id { "you".to_string() } else { h.person.full_name() }).unwrap_or_else(|| "nobody".into());
    out.push(format!("- Academy: {}. Head of youth development: {head}.", levels.join(", ")));
    if let Some(p) = &career.academy.project {
        out.push(format!("- Academy building work: {} to level {}, done {}.", p.facility.name().to_lowercase(), p.level, crate::talk::day_text(p.done)));
    }
    let mut prospects: Vec<(u8, u8, &Player)> = academy_players(world, career, club)
        .into_iter()
        .chain(career.academy.with_first_team.iter().copied())
        .filter_map(|id| world.player(id))
        .filter(|p| p.club_id == Some(club))
        .map(|p| (stars(world, career, club, p), p.ability, p))
        .collect();
    prospects.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.id.cmp(&b.2.id)));
    if !prospects.is_empty() {
        let today = career.date;
        let names: Vec<String> = prospects
            .iter()
            .take(4)
            .map(|(st, _, p)| {
                format!("{} ({}, {}, {} stars, {})", p.person.full_name(), p.person.birth_date.age_on(today), pos_short(p.position), st, stars_text(*st))
            })
            .collect();
        out.push(format!("- {} academy players. Best prospects: {}.", prospects.len(), names.join("; ")));
    }
    let year = intake_year(career);
    if career.academy.last_intake < year {
        let preview =
            career.academy.preview.as_ref().filter(|p| p.year == year).map(|p| format!(" {} previewed it as {}.", p.by, p.grade.label().to_lowercase()));
        out.push(format!(
            "- Next intake day: {} {year} (preview on {}).{}",
            crate::talk::day_text(intake_date(year)),
            crate::talk::day_text(preview_date(year)),
            preview.unwrap_or_default()
        ));
    } else {
        out.push(format!("- Next intake day: {} {}.", crate::talk::day_text(intake_date(year + 1)), year + 1));
    }
    if let Some(last) = career.academy.intakes.last() {
        out.push(format!("- Last intake ({}): {}, {} youngsters joined.", last.year, last.grade.label().to_lowercase(), last.players.len()));
    }
    out
}

fn pos_short(p: Position) -> &'static str {
    use Position::*;
    match p {
        GK => "GK",
        LB => "LB",
        CB => "CB",
        RB => "RB",
        DM => "DM",
        CM => "CM",
        LW => "LW",
        AM => "AM",
        RW => "RW",
        ST => "ST",
    }
}

fn random_position(rng: &mut Rng) -> Position {
    use Position::*;
    let all = [GK, LB, CB, CB, RB, DM, CM, CM, LW, AM, RW, ST, ST];
    *rng.pick(&all)
}

fn random_outfield_position(rng: &mut Rng) -> Position {
    use Position::*;
    let all = [LB, CB, CB, RB, DM, CM, CM, LW, AM, RW, ST, ST];
    *rng.pick(&all)
}

crate::knobs! {
    KNOBS_2 in "academy", group "youth", section "Academy";
    /// The fewest youngsters an academy should have at the start of a career.
    pub START_MIN: usize = 10;
    /// How many a thin academy is filled up to.
    pub START_FILL: usize = 16;
}

/// An academy with (almost) nobody in it when a career starts or a game is
/// loaded gets a squad of youngsters, aged 15 to 18 and spread across the
/// positions, as if they had come through earlier intakes. Returns who
/// joined. Does nothing for clubs without an academy or one already stocked.
pub fn top_up(world: &mut World, career: &mut Career, pack: &Pack) -> Vec<Id> {
    let club = career.club_id;
    if !has_academy(world, club) {
        return Vec::new();
    }
    let have = academy_players(world, career, club).len();
    if have >= START_MIN() {
        return Vec::new();
    }
    let Some((tier, nation)) = world.club(club).map(|c| (c.tier, c.nation.clone())) else { return Vec::new() };
    let league = f64::from(world.league_strength(club));
    let today = career.date;
    let factory = PlayerFactory::new(pack, today);
    let mut next_id = world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let mut rng = Rng::new(career.seed).fork(&format!("academy-start-{club}-{}", today.year));
    use Position::*;
    let spread = [GK, CB, CM, ST, LB, RB, CB, DM, AM, LW, RW, CM, ST, LB, CB, CM];
    let mut ids = Vec::new();
    let club_rep = world.club(club).map(|c| c.reputation);
    let first_new = next_id;
    for i in 0..START_FILL().saturating_sub(have) {
        let pos = spread[i % spread.len()];
        let age = rng.range_u32(15, 18);
        // Older youngsters are a little further on, capped to realistic U18 ceilings.
        let target = (PlayerFactory::tier_ability(tier) + league - 22.0 + 2.2 * f64::from(age - 15) + rng.normal(0.0, 5.0)).clamp(25.0, 66.0);
        let mut p = factory.player_in(&nation, &mut rng, next_id, tier, pos, target, age, Some(club), true);
        p.value = crate::worldgen::market_value_with_rep(&p, age, club_rep);
        ids.push(p.id);
        career.players.insert(p.id, super::PlayerState::default());
        world.players.push(p);
        next_id += 1;
    }
    crate::tidy::localise_new_people(world, first_new, Id::MAX);
    super::economy::localise_new_contracts(world, first_new, Id::MAX);
    if !ids.is_empty() {
        let lines: Vec<String> = ids
            .iter()
            .filter_map(|id| world.player(*id))
            .map(|p| format!("{} ({}, {}): {}", p.person.full_name(), pos_short(p.position), world.age(&p.person), stars_text(stars(world, career, club, p))))
            .collect();
        let by = head_name(world, career);
        career.message(
            &by,
            "The academy squad",
            format!(
                "The academy was short of players, so we have brought in {} youngsters from the local area and our partner schools. My first view of each:\n{}\nThey train with the academy; you can promote, release or move any of them up on the Youth academy screen.",
                ids.len(),
                lines.join("\n")
            ),
        );
        note(career, format!("{} youngsters joined to fill the academy.", ids.len()));
    }
    ids
}

/// Intake day: every club in a playable league signs its new youngsters.
pub fn intake(world: &mut World, career: &mut Career, pack: &Pack, year: i32) {
    career.academy.last_intake = year;
    let today = career.date;
    let factory = PlayerFactory::new(pack, today);
    let mut next_id = world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let intake_from = next_id;
    let clubs: Vec<(Id, u8, String, u8)> = world.clubs.iter().filter(|c| has_academy(world, c.id)).map(|c| (c.id, c.tier, c.nation.clone(), c.reputation)).collect();
    let user = career.club_id;
    let mut mine = Vec::new();
    for (club, tier, nation, club_rep) in clubs {
        let league = f64::from(world.league_strength(club));
        let mut rng = Rng::new(career.seed).fork(&format!("intake-{year}-{club}"));
        let recruit = delta(world, career, club, Facility::Recruitment);
        let junior = delta(world, career, club, Facility::Junior);
        let head_skill = head(world, career, club).map(youth_rating).unwrap_or(25.0);
        let head_bonus = f64::from(((head_skill - COACH_REF()[tier_index(tier)]) * 0.08).clamp(-3.0, 3.0));
        let gen = generation(career, club, year);
        let mut count = rng.range_i64(3, 5);
        for _ in 0..recruit.unsigned_abs() {
            if rng.chance(0.5) {
                count += i64::from(recruit.signum());
            }
        }
        // The schools network adds youngsters to the career club's intake.
        let (extra, school_lift) = if club == user { super::scouting::network::school_bonus(career) } else { (0, 0) };
        let school_positions = if club == user { super::scouting::work::due_school_positions(career, year) } else { Vec::new() };
        let count = (count + extra).clamp(2, 8);
        let mut ids = Vec::new();
        let first_new = next_id;
        let mut intake_gks = 0usize;
        for slot in 0..count as usize {
            let pos = if let Some(&school_pos) = school_positions.get(slot) {
                school_pos
            } else if intake_gks >= 1 {
                random_outfield_position(&mut rng)
            } else {
                random_position(&mut rng)
            };
            if pos == Position::GK {
                intake_gks += 1;
            }
            let age = rng.range_u32(15, 16);
            let target = (PlayerFactory::tier_ability(tier) + league - 22.0 + rng.normal(0.0, 5.0) + 1.2 * f64::from(junior) + head_bonus).clamp(25.0, 62.0);
            let mut p = factory.player_in(&nation, &mut rng, next_id, tier, pos, target, age, Some(club), true);
            let lift = (gen * 2.0 + f64::from(recruit) * 0.75).round() as i32 + school_lift;
            let raw_pot = f64::from(p.hidden.potential) + f64::from(lift);
            p.hidden.potential = crate::worldgen::players::compress_potential(p.ability, raw_pot);
            p.value = crate::worldgen::market_value_with_rep(&p, age, Some(club_rep));
            ids.push(p.id);
            career.players.insert(p.id, super::PlayerState::default());
            world.players.push(p);
            next_id += 1;
        }
        let domestic_ids = ids.clone();
        // Named like the club's nation when it has a name pool (satellite
        // prospects below keep their own nation's names).
        crate::tidy::localise_new_people(world, first_new, Id::MAX);
        // Overseas / out-of-city satellite youth academies feed local prospects into the intake.
        if club == user && !career.facilities.satellites.is_empty() {
            let sats = career.facilities.satellites.clone();
            for sat in sats {
                let n_prospects = if rng.chance(0.45) { 2 } else { 1 };
                let yr_bonus = world.nations.iter().find(|n| n.code == sat.nation).map(|n| f64::from(n.record.youth_rating) / 25.0).unwrap_or(2.0);
                for _ in 0..n_prospects {
                    let pos = if intake_gks >= 1 { random_outfield_position(&mut rng) } else { random_position(&mut rng) };
                    if pos == Position::GK {
                        intake_gks += 1;
                    }
                    let age = rng.range_u32(15, 16);
                    let target = (PlayerFactory::tier_ability(tier) + league - 21.0 + rng.normal(0.0, 4.8) + yr_bonus).clamp(25.0, 64.0);
                    let mut p = factory.player_in(&sat.nation, &mut rng, next_id, tier, pos, target, age, Some(club), true);
                    let lift = (gen * 2.0 + f64::from(recruit) * 0.75 + yr_bonus * 0.75).round() as i32;
                    let raw_pot = f64::from(p.hidden.potential) + f64::from(lift);
                    p.hidden.potential = crate::worldgen::players::compress_potential(p.ability, raw_pot);
                    p.value = crate::worldgen::market_value_with_rep(&p, age, Some(club_rep));
                    ids.push(p.id);
                    career.players.insert(p.id, super::PlayerState::default());
                    world.players.push(p);
                    next_id += 1;
                }
            }
        }
        // Foreign affiliated / partner / sister clubs can feed local prospects into the intake.
        let aff_nations = super::extra::clubhouse::youth_pipeline_nations(world, career, club);
        for (partner_nation, _partner_name) in aff_nations {
            if !rng.chance(0.55) {
                continue;
            }
            let pos = if intake_gks >= 1 { random_outfield_position(&mut rng) } else { random_position(&mut rng) };
            if pos == Position::GK {
                intake_gks += 1;
            }
            let age = rng.range_u32(15, 16);
            let yr_bonus = world.nations.iter().find(|n| n.code == partner_nation).map(|n| f64::from(n.record.youth_rating) / 28.0).unwrap_or(1.8);
            let target = (PlayerFactory::tier_ability(tier) + league - 21.5 + rng.normal(0.0, 4.8) + yr_bonus).clamp(25.0, 64.0);
            let mut p = factory.player_in(&partner_nation, &mut rng, next_id, tier, pos, target, age, Some(club), true);
            let lift = (gen * 2.0 + f64::from(recruit) * 0.75 + yr_bonus * 0.65).round() as i32;
            let raw_pot = f64::from(p.hidden.potential) + f64::from(lift);
            p.hidden.potential = crate::worldgen::players::compress_potential(p.ability, raw_pot);
            p.value = crate::worldgen::market_value_with_rep(&p, age, Some(club_rep));
            ids.push(p.id);
            career.players.insert(p.id, super::PlayerState::default());
            world.players.push(p);
            next_id += 1;
        }
        // A golden generation has a standout.
        if Grade::from_roll(gen) == Grade::Golden {
            if let Some(best) = world.players.iter_mut().filter(|p| ids.contains(&p.id)).max_by_key(|p| p.hidden.potential) {
                let bonus = if best.hidden.potential >= 86 { 2 } else { 4 };
                best.hidden.potential = best.hidden.potential.saturating_add(bonus).min(96);
                best.value = crate::worldgen::market_value_with_rep(best, 16, Some(club_rep));
            }
        }
        if club == user {
            super::scouting::work::intake_names(world, career, year, &domestic_ids, club_rep);
            mine = ids;
        }
    }
    // Youth contracts in each club's nation's money.
    super::economy::localise_new_contracts(world, intake_from, Id::MAX);
    if mine.is_empty() || !career.seat.at_club() {
        return;
    }
    let grade = Grade::from_roll(generation(career, user, year));
    let names: BTreeMap<Id, String> = mine.iter().filter_map(|id| world.player(*id)).map(|p| (p.id, p.person.full_name())).collect();
    let lines: Vec<String> = mine
        .iter()
        .filter_map(|id| world.player(*id))
        .map(|p| {
            let s = stars(world, career, user, p);
            format!("{} ({}, {}): {}", p.person.full_name(), pos_short(p.position), world.age(&p.person), stars_text(s))
        })
        .collect();
    let by = head_name(world, career);
    career.message(
        &by,
        "Youth intake day",
        format!(
            "{} youngsters joined the academy today on youth contracts. My first view of each:\n{}\nYou can promote, release or move any of them up to first-team training on the Academy screen.",
            mine.len(),
            lines.join("\n")
        ),
    );
    note(career, format!("Intake day: {} youngsters joined.", mine.len()));
    career.academy.intakes.push(Intake { year, date: today, grade, players: mine, names });
    while career.academy.intakes.len() > INTAKES_KEPT {
        career.academy.intakes.remove(0);
    }
}

fn board_answer(world: &mut World, career: &mut Career) {
    let today = career.date;
    let Some(r) = career.academy.request.clone() else { return };
    if r.decide_on > today {
        return;
    }
    career.academy.request = None;
    let club = career.club_id;
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    let confidence = career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(50.0);
    // A rich, ambitious owner pays for it when the club cannot.
    let owner = world.club(club).and_then(|c| world.owner(c.owner_id));
    let owner_backs = owner.map(|o| o.wealth >= r.cost * 20 && o.personality.ambition >= 50).unwrap_or(false);
    let reason = if career.academy.project.is_some() {
        Some("other building work is still going on at the academy")
    } else if balance < r.cost * 3 && !owner_backs {
        Some("the club cannot spare the money at the moment")
    } else if confidence < 45.0 {
        Some("the board wants to see results on the pitch before investing more")
    } else {
        None
    };
    match reason {
        Some(why) => {
            career.academy.refused_until = Some(today.add_days(60));
            note(career, format!("The board turned down the {} upgrade: {why}.", r.facility.name().to_lowercase()));
            career.message(
                "Board",
                "Academy request turned down",
                format!(
                    "The board has said no to upgrading the {} to {} for {}: {why}. You can ask again after {}.",
                    r.facility.name().to_lowercase(),
                    level_name(r.level).to_lowercase(),
                    super::market::money(r.cost),
                    crate::talk::day_text(today.add_days(60))
                ),
            );
        }
        None => {
            if balance < r.cost * 3 {
                let owner_id = world.club(club).map(|c| c.owner_id);
                if let Some(o) = world.owners.iter_mut().find(|o| Some(o.id) == owner_id) {
                    o.wealth -= r.cost;
                }
                if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                    c.finances.balance += r.cost;
                }
                if let Some(cs) = career.clubs.get_mut(&club) {
                    cs.ledger.owner_funding += r.cost;
                }
            }
            start_project(world, career, r.facility, r.level, r.cost);
            career.message(
                "Board",
                "Academy request approved",
                format!(
                    "The board has approved {} to bring the {} up to {}. Work starts today.",
                    super::market::money(r.cost),
                    r.facility.name().to_lowercase(),
                    level_name(r.level).to_lowercase()
                ),
            );
        }
    }
}

fn start_project(world: &mut World, career: &mut Career, facility: Facility, level: u8, cost: i64) {
    let club = career.club_id;
    let today = career.date;
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= cost;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.academy += cost;
    }
    let done = today.add_days(build_days(level));
    career.academy.project = Some(Project { facility, level, cost, started: today, done });
    note(
        career,
        format!("Work started on the {} (to {}), ready {}.", facility.name().to_lowercase(), level_name(level).to_lowercase(), crate::talk::day_text(done)),
    );
}

// ---------------------------------------------------------------- changes

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    /// Build (owner) or ask the board to build (manager, director).
    Upgrade {
        facility: Facility,
    },
    /// Name the head of youth development; `None` lets the best coach lead.
    Head {
        staff_id: Option<Id>,
    },
    Plan {
        key: String,
    },
    FirstTeam {
        player_id: Id,
        on: bool,
    },
    Promote {
        player_id: Id,
    },
    Release {
        player_id: Id,
    },
}

fn youth_at_club(world: &World, career: &Career, id: Id) -> Result<(), String> {
    match world.player(id) {
        Some(p) if p.club_id == Some(career.club_id) && p.squad == SquadRole::Youth => Ok(()),
        _ => Err("That player is not in the academy.".into()),
    }
}

pub fn apply(world: &mut World, career: &mut Career, change: Change) -> Result<String, String> {
    ensure(world, career);
    if career.sacked {
        return Err("The career is over.".into());
    }
    let club = career.club_id;
    match change {
        Change::Upgrade { facility } => {
            if !career.seat.at_club() {
                return Err("Only the owner, director or manager can change the academy.".into());
            }
            if career.academy.project.is_some() {
                return Err("Building work is already going on at the academy.".into());
            }
            if career.academy.request.is_some() {
                return Err("The board is still looking at your last request.".into());
            }
            let now = level(world, career, club, facility);
            if now >= 5 {
                return Err("That is already as good as it gets.".into());
            }
            let to = now + 1;
            let cost = build_cost(world, club, to);
            if career.seat.owner {
                let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
                let owner_id = world.club(club).map(|c| c.owner_id);
                let wealth = owner_id.and_then(|o| world.owner(o)).map(|o| o.wealth).unwrap_or(0);
                // The club pays when it can; otherwise the owner puts the money in.
                let from_pocket = balance < cost;
                if from_pocket && wealth < cost {
                    return Err(format!(
                        "The club has {}, you have {} of your own, and the work costs {}.",
                        super::market::money(balance),
                        super::market::money(wealth),
                        super::market::money(cost)
                    ));
                }
                if from_pocket {
                    if let Some(o) = world.owners.iter_mut().find(|o| Some(o.id) == owner_id) {
                        o.wealth -= cost;
                    }
                    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                        c.finances.balance += cost;
                    }
                    if let Some(cs) = career.clubs.get_mut(&club) {
                        cs.ledger.owner_funding += cost;
                    }
                }
                start_project(world, career, facility, to, cost);
                let paid = if from_pocket { " You paid from your own money, as the club could not." } else { "" };
                Ok(format!(
                    "Work has started. The {} will be {} in {} days.{paid}",
                    facility.name().to_lowercase(),
                    level_name(to).to_lowercase(),
                    build_days(to)
                ))
            } else {
                if let Some(until) = career.academy.refused_until.filter(|d| *d > career.date) {
                    return Err(format!("The board said no recently. You can ask again after {}.", crate::talk::day_text(until)));
                }
                let today = career.date;
                career.academy.request = Some(Request { facility, level: to, cost, asked: today, decide_on: today.add_days(3) });
                note(career, format!("Asked the board for {} to upgrade the {}.", super::market::money(cost), facility.name().to_lowercase()));
                Ok("Your request is with the board. They will answer within three days.".into())
            }
        }
        Change::Head { staff_id } => {
            if !(career.seat.manager || career.seat.director) {
                return Err("The manager or director names the head of youth development.".into());
            }
            if let Some(id) = staff_id {
                if !youth_coaches(world, club).iter().any(|s| s.id == id) {
                    return Err("Only a youth coach at the club can lead the academy.".into());
                }
            }
            career.academy.head_id = staff_id;
            let name = head_name(world, career);
            note(career, format!("{name} leads the academy."));
            Ok(format!("{name} is now head of youth development."))
        }
        Change::Plan { key } => {
            if !career.seat.manager {
                return Err("The manager sets the academy's training.".into());
            }
            if training::preset(&key).is_none() {
                return Err("Unknown training plan.".into());
            }
            career.academy.plan = key.clone();
            let name = training::PRESETS.iter().find(|p| p.0 == key).map(|p| p.1).unwrap_or("");
            Ok(format!("The academy now follows the {} plan.", name.to_lowercase()))
        }
        Change::FirstTeam { player_id, on } => {
            if !career.seat.manager {
                return Err("The manager decides who trains with the first team.".into());
            }
            youth_at_club(world, career, player_id)?;
            let name = world.player(player_id).map(|p| p.person.full_name()).unwrap_or_default();
            if on {
                career.academy.with_first_team.insert(player_id);
                Ok(format!("{name} will train with the first team."))
            } else {
                career.academy.with_first_team.remove(&player_id);
                Ok(format!("{name} goes back to academy training."))
            }
        }
        Change::Promote { player_id } => {
            if !career.seat.trades() {
                return Err("The manager or director decides who joins the senior squad.".into());
            }
            youth_at_club(world, career, player_id)?;
            let club_rep = world.club(club).map(|c| c.reputation);
            let tier = world.club(club).map(|c| c.tier).unwrap_or(4);
            let year = career.date.year + if career.date.month > 6 { 2 } else { 1 };
            let ability = world.player(player_id).map(|p| p.ability).unwrap_or(0);
            let going = super::economy::going_wage(world, club, tier, ability);
            let p = world.players.iter_mut().find(|p| p.id == player_id).unwrap();
            p.squad = SquadRole::Senior;
            if let Some(c) = p.contract.as_mut() {
                c.wage_weekly = c.wage_weekly.max(going / 2);
                c.expires = c.expires.max(Date::new(year, 6, 30));
            }
            let age = p.person.birth_date.age_on(career.date);
            p.value = crate::worldgen::market_value_with_rep(p, age, club_rep);
            let name = p.person.full_name();
            career.academy.with_first_team.remove(&player_id);
            note(career, format!("{name} was promoted to the senior squad."));
            Ok(format!("{name} joins the senior squad on a first professional contract."))
        }
        Change::Release { player_id } => {
            if !career.seat.trades() {
                return Err("The manager or director decides who leaves the academy.".into());
            }
            youth_at_club(world, career, player_id)?;
            let p = world.players.iter_mut().find(|p| p.id == player_id).unwrap();
            p.club_id = None;
            p.contract = None;
            p.squad = SquadRole::Senior;
            let name = p.person.full_name();
            career.academy.with_first_team.remove(&player_id);
            note(career, format!("{name} was released from the academy."));
            Ok(format!("{name} has been released."))
        }
    }
}

/// Moves one of the user's own-club players between First Team (`Senior`),
/// U21 / Reserves (`Reserve`), and U18 (`Youth`). Enforces U18 age eligibility
/// and triggers morale / trust / initiative reactions when a senior regular is
/// demoted.
pub fn move_player_squad(world: &mut World, career: &mut Career, player_id: Id, target: SquadRole) -> Result<String, String> {
    if (!career.seat.manager && !career.seat.trades()) || career.sacked {
        return Err("Only the manager or director can move players between squads.".into());
    }
    let club = career.club_id;
    let idx = world
        .players
        .iter()
        .position(|p| p.id == player_id && p.club_id == Some(club))
        .ok_or("That player is not at your club.")?;
    if world.players[idx].loan.is_some() {
        return Err("Cannot change the squad of a player currently on loan.".into());
    }
    let prev = world.players[idx].squad;
    if prev == target {
        let label = match target {
            SquadRole::Senior => "the First Team",
            SquadRole::Reserve => "the U21 / Reserves",
            SquadRole::Youth => "the U18 squad",
        };
        return Ok(format!("{} is already in {label}.", world.players[idx].person.full_name()));
    }
    let age = world.players[idx].person.birth_date.age_on(career.date);
    if target == SquadRole::Youth && age > 18 {
        return Err(format!("{} is {age} — only players aged 18 or under can be moved to the U18 squad.", world.players[idx].person.full_name()));
    }
    let name = world.players[idx].person.full_name();
    let ability = world.players[idx].ability;
    world.players[idx].squad = target;
    career.academy.with_first_team.remove(&player_id);

    // Keep squad registration consistent:
    // - Demoting out of Senior clears stale left_out membership (over-21 Reserve/Youth players
    //   remain ineligible for senior matches via `registration::senior_match_eligible`).
    // - Promoting an over-21 player into Senior while registration is closed (or when adding
    //   them would breach the club's quota) places them in `left_out` instead of letting
    //   them sneak onto the registered list or auto-dropping a registered senior.
    let mut left_unregistered = false;
    if prev == SquadRole::Senior && target != SquadRole::Senior {
        career.extra.registration.left_out.remove(&player_id);
        career.extra.registration.ai_left_out.remove(&player_id);
    } else if prev != SquadRole::Senior && target == SquadRole::Senior {
        if crate::career::extra::registration::needs_place_for_season(&world.players[idx], career.season.year) {
            if !crate::career::extra::registration::open(career) || crate::career::extra::registration::problem(world, career).is_some() {
                career.extra.registration.left_out.insert(player_id);
                left_unregistered = true;
            }
        }
    }

    // Clear the player from any stale lineup/bench on the tactic of the squad they are leaving.
    let strip_from = |t: &mut crate::tactics::Tactic| {
        for slot in &mut t.lineup {
            if *slot == Some(player_id) {
                *slot = None;
            }
        }
        t.bench.retain(|&id| id != player_id);
    };
    if prev == SquadRole::Senior && target != SquadRole::Senior {
        if let Some(cs) = career.clubs.get_mut(&club) {
            strip_from(&mut cs.tactic);
        }
    } else if prev == SquadRole::Reserve && target != SquadRole::Reserve {
        if let Some(t) = career.extra.develop.u21_tactic.as_mut() {
            strip_from(t);
        }
        career.extra.develop.u21_available.remove(&player_id);
    } else if prev == SquadRole::Youth && target != SquadRole::Youth {
        if let Some(t) = career.extra.develop.u18_tactic.as_mut() {
            strip_from(t);
        }
    }

    let who = crate::talk::Who::Player(player_id);
    let label = match target {
        SquadRole::Senior => "First Team",
        SquadRole::Reserve => "U21 / Reserves",
        SquadRole::Youth => "U18 squad",
    };

    // Promotion lift vs demotion fallout.
    if prev != SquadRole::Senior && target == SquadRole::Senior {
        career.talk.shift_mood(player_id, 6);
        crate::talk::relations::adjust(career, who, crate::talk::Who::User, 3, 2, 0);
        crate::talk::memory::remember(
            career,
            who,
            crate::talk::memory::Kind::Praise,
            &[crate::talk::Who::User],
            "promoted to the first-team squad",
            3,
            6,
        );
        note(career, format!("{name} was moved up to the {label}."));
        if left_unregistered {
            Ok(format!("{name} moved to the {label} (unregistered until a squad place is open)."))
        } else {
            Ok(format!("{name} moved to the {label}. He is delighted with the call-up."))
        }
    } else if prev == SquadRole::Senior && (ability >= 62 || age >= 21) {
        let drop = if target == SquadRole::Youth { -14 } else { -10 };
        career.talk.shift_mood(player_id, drop);
        crate::talk::relations::adjust(career, who, crate::talk::Who::User, -5, -4, 0);
        crate::talk::memory::remember(
            career,
            who,
            crate::talk::memory::Kind::Row,
            &[crate::talk::Who::User],
            &format!("demoted to the {label}"),
            -4,
            7,
        );
        let reason = format!("{name} is unhappy about being demoted to the {label} and wants an explanation.");
        crate::talk::initiative::ask(
            world,
            career,
            crate::talk::initiative::Ask::new(who, crate::talk::comms::Subject::Performance, &reason, format!("demoted-{player_id}-{}", career.date.to_days())),
        );
        Ok(format!("{name} moved to the {label}. He did not take the demotion well."))
    } else {
        Ok(format!("{name} moved to the {label}."))
    }
}

// ---------------------------------------------------------------- view

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FacilityRow {
    pub key: String,
    pub name: String,
    pub description: String,
    pub level: u8,
    pub level_name: String,
    /// The usual level for the club's tier.
    pub usual: u8,
    pub effect: String,
    pub next_cost: Option<i64>,
    pub next_days: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoachRow {
    pub id: Id,
    pub name: String,
    pub rating: u8,
    pub youth_development: u8,
    pub coaching: u8,
    pub judging_potential: u8,
    pub head: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct YouthRow {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub position: String,
    pub nationality: String,
    pub ability: u8,
    pub stars: u8,
    pub view: String,
    pub first_team: bool,
    /// Turns 19 by the summer: the club must decide on him then.
    pub decision_due: bool,
    pub intake_year: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IntakeRow {
    pub year: i32,
    pub date: Date,
    pub grade: String,
    /// (id, name, still at the club, in the senior squad)
    pub players: Vec<(Id, String, bool, bool)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AcademyView {
    pub club: String,
    pub has_academy: bool,
    pub can_build: bool,
    pub owner: bool,
    pub can_coach: bool,
    pub can_decide: bool,
    pub can_name_head: bool,
    pub balance: i64,
    pub upkeep: i64,
    pub facilities: Vec<FacilityRow>,
    pub project: Option<Project>,
    pub project_days_left: i64,
    pub request: Option<Request>,
    pub refused_until: Option<Date>,
    pub head: Option<CoachRow>,
    pub head_named: bool,
    pub coaches: Vec<CoachRow>,
    pub quality: u8,
    /// Academy growth against a usual academy in the division, in percent.
    pub growth_pct: i32,
    pub players_per_coach: f32,
    pub plan: String,
    pub plans: Vec<(String, String, String)>,
    pub sessions: Vec<Vec<String>>,
    pub players: Vec<YouthRow>,
    pub preview: Option<Preview>,
    pub preview_label: Option<String>,
    pub next_preview: Date,
    pub next_intake: Date,
    pub intakes: Vec<IntakeRow>,
    pub log: Vec<(Date, String)>,
}

fn coach_row(world: &World, career: &Career, s: &Staff) -> CoachRow {
    let a = &s.attributes;
    CoachRow {
        id: s.id,
        name: s.person.full_name(),
        rating: youth_rating(s).round() as u8,
        youth_development: a.youth_development,
        coaching: a.coaching,
        judging_potential: a.judging_potential,
        head: head(world, career, career.club_id).map(|h| h.id) == Some(s.id),
    }
}

fn effect_text(f: Facility, d: i32) -> String {
    if d == 0 {
        return "Usual for the division".into();
    }
    let sign = if d > 0 { "+" } else { "" };
    match f {
        Facility::Training => format!("{sign}{}% academy growth", 6 * d),
        Facility::Recruitment => format!("{sign}{d} youngster{} every other year, higher ceilings", if d.abs() == 1 { "" } else { "s" }),
        Facility::Junior => format!("{sign}{:.1} ability on arrival", 1.5 * f64::from(d)),
    }
}

pub fn view(world: &World, career: &Career) -> AcademyView {
    let club = career.club_id;
    let today = career.date;
    let seat = career.seat;
    let facilities = Facility::ALL
        .iter()
        .map(|&f| {
            let l = level(world, career, club, f);
            let next = (l < 5).then(|| l + 1);
            FacilityRow {
                key: f.key().into(),
                name: f.name().into(),
                description: f.description().into(),
                level: l,
                level_name: level_name(l).into(),
                usual: reference(world, club),
                effect: effect_text(f, delta(world, career, club, f)),
                next_cost: next.map(|n| build_cost(world, club, n)),
                next_days: next.map(build_days),
            }
        })
        .collect();
    let coaches: Vec<CoachRow> = youth_coaches(world, club).into_iter().map(|s| coach_row(world, career, s)).collect();
    let head_row = head(world, career, club).map(|s| coach_row(world, career, s));
    let intake_of: BTreeMap<Id, i32> = career.academy.intakes.iter().flat_map(|i| i.players.iter().map(move |id| (*id, i.year))).collect();
    let summer = Date::new(if today.month > 6 { today.year + 1 } else { today.year }, 7, 1);
    let mut players: Vec<YouthRow> = world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Youth)
        .map(|p| {
            let s = stars(world, career, club, p);
            YouthRow {
                id: p.id,
                name: p.person.full_name(),
                age: world.age(&p.person),
                position: pos_short(p.position).into(),
                nationality: p.person.nationality.clone(),
                ability: p.ability,
                stars: s,
                view: stars_text(s).into(),
                first_team: career.academy.with_first_team.contains(&p.id),
                decision_due: p.person.birth_date.age_on(summer) >= 19,
                intake_year: intake_of.get(&p.id).copied(),
            }
        })
        .collect();
    players.sort_by(|a, b| b.stars.cmp(&a.stars).then(b.ability.cmp(&a.ability)).then(a.name.cmp(&b.name)));
    let intakes = career
        .academy
        .intakes
        .iter()
        .rev()
        .map(|i| IntakeRow {
            year: i.year,
            date: i.date,
            grade: i.grade.label().into(),
            players: i
                .players
                .iter()
                .map(|id| {
                    let p = world.player(*id).filter(|p| p.club_id == Some(club));
                    (*id, i.names.get(id).cloned().unwrap_or_default(), p.is_some(), p.map(|p| p.squad == SquadRole::Senior).unwrap_or(false))
                })
                .collect(),
        })
        .collect();
    let year = intake_year(career);
    let n_coaches = coaches.len().max(1) as f32;
    // The preview is shown until intake day.
    let preview = career.academy.preview.clone().filter(|p| p.year == year && career.academy.last_intake < year);
    AcademyView {
        club: world.club(club).map(|c| c.name.clone()).unwrap_or_default(),
        has_academy: has_academy(world, club),
        can_build: seat.at_club() && !career.sacked,
        owner: seat.owner,
        can_coach: seat.manager && !career.sacked,
        can_decide: seat.trades() && !career.sacked,
        can_name_head: (seat.manager || seat.director) && !career.sacked,
        balance: world.club(club).map(|c| c.finances.balance).unwrap_or(0),
        upkeep: upkeep(world, career, club),
        facilities,
        project_days_left: career.academy.project.as_ref().map(|p| today.days_until(p.done).max(0)).unwrap_or(0),
        project: career.academy.project.clone(),
        request: career.academy.request.clone(),
        refused_until: career.academy.refused_until.filter(|d| *d > today),
        head: head_row,
        head_named: career.academy.head_id.is_some(),
        coaches,
        quality: coaching_quality(world, career, club).round() as u8,
        growth_pct: ((growth_factor(world, career, club) / (0.75 + 0.5 * f64::from(COACH_REF()[tier_of(world, club)]) / 100.0) - 1.0) * 100.0).round() as i32,
        players_per_coach: academy_players(world, career, club).len() as f32 / n_coaches,
        plan: plan_key(career).into(),
        plans: training::PRESETS.iter().map(|(k, n, d)| (k.to_string(), n.to_string(), d.to_string())).collect(),
        sessions: training::preset(plan_key(career))
            .unwrap_or_else(|| training::preset("youth").unwrap())
            .iter()
            .map(|day| day.iter().filter(|s| **s != Session::Rest).map(|s| s.name().to_string()).collect())
            .collect(),
        players,
        preview_label: preview.as_ref().map(|p| p.grade.label().to_string()),
        preview,
        next_preview: if today <= preview_date(year) { preview_date(year) } else { preview_date(year + 1) },
        next_intake: if career.academy.last_intake < year { intake_date(year) } else { intake_date(year + 1) },
        intakes,
        log: career.academy.log.iter().rev().cloned().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_step_and_order() {
        assert_eq!(Grade::Weak.step(false), Grade::Weak);
        assert_eq!(Grade::Golden.step(true), Grade::Golden);
        assert_eq!(Grade::Average.step(true), Grade::Promising);
        assert!(Grade::Golden > Grade::Weak);
    }

    #[test]
    fn tier_levels_fall_with_tier() {
        assert!((1..=5).map(tier_level).collect::<Vec<_>>().windows(2).all(|w| w[0] >= w[1]));
    }
}
