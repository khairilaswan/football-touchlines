//! The board: season objectives, confidence over time, budget requests and
//! job security for the career's club.
//!
//! Every club keeps its single `board_confidence` number (results move it
//! after each match, see `apply_result`). For the career's club this module
//! adds what sits around it:
//!
//! - season objectives (league, cups, money, youth) set at the start of each
//!   season, judged live and graded when the season ends;
//! - a job-security ladder for a manager or director who does not own the
//!   club: a warning, then an ultimatum over the next league matches, then
//!   dismissal (and dismissal in the summer when the season went badly);
//! - budget requests: a manager or director asks the board for more
//!   transfer or wage budget; an owner answers the AI manager's requests;
//! - an owner or director without the manager's job can judge and sack the
//!   AI manager.
//!
//! The owner's patience moves the thresholds and the owner's ambition moves
//! the targets.

use serde::{Deserialize, Serialize};

use super::{market, ordinal, Career, FixtureKind};
use crate::date::Date;
use crate::model::{Id, StaffRole, World};
use crate::talk::Who;

crate::knobs! {
    KNOBS in "board", group "board", section "Board patience";
    /// Days after an appointment before the board judges the job.
    GRACE_DAYS: i64 = 45;
    /// Days between two requests of the same kind.
    REQUEST_COOLDOWN: i64 = 30;
    /// Days an owner has to answer the manager before the request lapses.
    ANSWER_DAYS: i64 = 14;
    /// League matches an ultimatum covers.
    ULTIMATUM_MATCHES: u8 = 5;
    /// League games played before the board starts warning.
    SETTLE_GAMES: usize = 8;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Board {
    /// The season the objectives belong to.
    pub year: i32,
    pub objectives: Vec<Objective>,
    pub next_id: u32,
    pub stage: Stage,
    pub ultimatum: Option<Ultimatum>,
    pub requests: Vec<BudgetRequest>,
    /// Weekly confidence samples (Sundays), oldest first.
    pub history: Vec<(Date, f32)>,
    /// What the board said and did, newest last.
    pub notes: Vec<BoardNote>,
    /// When the person being judged took the job: the player for a
    /// manager or director seat, the AI manager for an owner.
    pub appointed: Option<Date>,
    /// The directors already told the owner the manager is failing.
    #[serde(default)]
    pub advised: bool,
    /// Last season's objectives as graded: (season, objective, achieved).
    #[serde(default)]
    pub last: Vec<(i32, String, bool)>,
    /// Recent confidence movements with their source and size (newest last).
    #[serde(default)]
    pub ledger: Vec<ConfidenceEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConfidenceEntry {
    pub date: Date,
    pub delta: f32,
    pub source: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Normal,
    /// A formal warning was given.
    Warned,
    /// The next league matches decide the job.
    Ultimatum,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Ultimatum {
    pub from: Date,
    pub matches: u8,
    pub points_needed: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BoardNote {
    pub date: Date,
    pub text: String,
    /// "good", "bad" or "".
    pub tone: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Importance {
    Minor,
    Important,
    Critical,
}

impl Importance {
    fn weight(self) -> f32 {
        match self {
            Importance::Minor => 1.0,
            Importance::Important => 2.0,
            Importance::Critical => 3.0,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Importance::Minor => "Nice to have",
            Importance::Important => "Important",
            Importance::Critical => "Must achieve",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LeagueAim {
    Title,
    Promotion,
    Playoffs,
    Finish,
    Survive,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ObjectiveKind {
    /// Finish `target` or higher in the club's league.
    League { aim: LeagueAim, target: u8 },
    /// Reach round index `target` (0-based) of a cup; the number of rounds
    /// means winning it.
    Cup { competition_id: Id, target: u8 },
    /// Keep the weekly wage bill inside the wage budget.
    Wages,
    /// End the season with income at least equal to spending.
    BreakEven,
    /// League and cup appearances by players aged 21 or under.
    Youth { apps: u16 },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pending,
    OnCourse,
    Behind,
    AtRisk,
    Met,
    Failed,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Status::Pending => "Not started",
            Status::OnCourse => "On course",
            Status::Behind => "Slightly behind",
            Status::AtRisk => "At risk",
            Status::Met => "Achieved",
            Status::Failed => "Failed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Objective {
    pub id: u32,
    pub kind: ObjectiveKind,
    pub importance: Importance,
    /// Set once graded at the end of the season.
    #[serde(default)]
    pub graded: Option<Status>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BudgetKind {
    Transfer,
    Wage,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RequestOutcome {
    Pending,
    Approved,
    Partial,
    Declined,
    Lapsed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BudgetRequest {
    pub id: u32,
    pub date: Date,
    /// None for the player's own request; the AI manager's staff id for a
    /// request an owner must answer.
    pub from: Option<Id>,
    pub kind: BudgetKind,
    /// Extra transfer budget, or extra weekly wage budget.
    pub amount: i64,
    pub granted: i64,
    pub outcome: RequestOutcome,
    pub reason: String,
    pub reply: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Approve,
    Half,
    Decline,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum BoardAction {
    Request { kind: BudgetKind, amount: i64, reason: String },
    Answer { id: u32, answer: Answer },
    SetTarget { id: u32, target: u8 },
    SackManager,
}

// ------------------------------------------------------------------ helpers

/// The player can lose the job: a manager or director who is not the owner.
pub fn sackable(career: &Career) -> bool {
    (career.seat.manager || career.seat.director) && !career.seat.owner && career.seat.person.is_none()
}

/// An owner or director who does not manage judges an AI manager.
fn judges_manager(career: &Career) -> bool {
    (career.seat.owner || career.seat.director) && !career.seat.manager && career.seat.person.is_none()
}

fn owner_traits(world: &World, career: &Career) -> (u8, u8, String) {
    let club = world.club(career.club_id);
    let owner = club.and_then(|c| world.owners.iter().find(|o| o.id == c.owner_id));
    match owner {
        Some(o) => (o.personality.patience, o.personality.ambition, o.person.full_name()),
        None => (50, 50, "The chairman".into()),
    }
}

/// Confidence lines: (warning, ultimatum, dismissal, all-clear).
fn thresholds(world: &World, career: &Career) -> (f32, f32, f32, f32) {
    let (patience, _, _) = owner_traits(world, career);
    let shift = (f32::from(patience) - 50.0) / 10.0;
    (32.0 - shift, 20.0 - shift, 9.0 - shift / 2.0, 42.0 - shift)
}

fn confidence(career: &Career) -> f32 {
    career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0)
}

/// Moves the career club's confidence; returns how far it actually moved
/// (it stays within 0 to 100).
fn nudge(career: &mut Career, delta: f32) -> f32 {
    let club = career.club_id;
    shift(career, club, delta)
}

fn shift(career: &mut Career, club: Id, delta: f32) -> f32 {
    let Some(cs) = career.clubs.get_mut(&club) else { return 0.0 };
    let before = cs.board_confidence;
    cs.board_confidence = (before + delta).clamp(0.0, 100.0);
    cs.board_confidence - before
}

/// Moves any club's board confidence. A move at the career club is written
/// to the board's ledger with its source, so the player can always see why
/// the board feels as it does. Every change to confidence goes through here
/// or `record_confidence`.
pub fn shift_confidence(career: &mut Career, club: Id, delta: f32, source: impl Into<String>) {
    let moved = shift(career, club, delta);
    if club == career.club_id && career.seat.at_club() {
        log_confidence(career, moved, source);
    }
}

/// Logs a board confidence movement for the career club without applying it again.
pub fn log_confidence(career: &mut Career, delta: f32, source: impl Into<String>) {
    if delta.abs() < 0.05 {
        return;
    }
    let date = career.date;
    let ledger = &mut career.board.ledger;
    ledger.push(ConfidenceEntry { date, delta, source: source.into() });
    if ledger.len() > 60 {
        let extra = ledger.len() - 60;
        ledger.drain(..extra);
    }
}

/// Applies a board confidence delta to the career club and records its source in the ledger.
pub fn record_confidence(career: &mut Career, delta: f32, source: impl Into<String>) {
    let moved = nudge(career, delta);
    log_confidence(career, moved, source);
}

fn note(career: &mut Career, text: impl Into<String>, tone: &str) {
    let date = career.date;
    let b = &mut career.board;
    b.notes.push(BoardNote { date, text: text.into(), tone: tone.into() });
    if b.notes.len() > 40 {
        b.notes.remove(0);
    }
}

fn manager_of(world: &World, club: Id) -> Option<&crate::model::Staff> {
    world.club_staff(club).find(|s| s.role == StaffRole::Manager)
}

fn round_money(v: i64, step: i64) -> i64 {
    (v + step / 2) / step * step
}

fn cup_round_label(rounds: usize, index: usize) -> String {
    if index >= rounds {
        return "Win the cup".into();
    }
    match rounds - index {
        1 => "the final".into(),
        2 => "the semi-finals".into(),
        3 => "the quarter-finals".into(),
        _ => format!("round {}", index + 1),
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

fn days_since(career: &Career, d: Option<Date>) -> i64 {
    d.map(|d| d.days_until(career.date)).unwrap_or(i64::MAX)
}

// ----------------------------------------------------------- the objectives

/// Sets the season's objectives (at the start of every season).
pub fn new_season(world: &World, career: &mut Career) {
    let year = career.season.year;
    career.board.year = year;
    career.board.objectives.clear();
    career.board.ultimatum = None;
    career.board.advised = false;
    if career.board.stage == Stage::Ultimatum {
        career.board.stage = Stage::Warned;
    }
    if !career.seat.at_club() || career.sacked {
        return;
    }
    if career.board.appointed.is_none() {
        career.board.appointed = Some(career.date);
    }
    let Some(club) = world.club(career.club_id) else { return };
    let (_, ambition, _) = owner_traits(world, career);
    let comp = world.competition(club.competition_id);
    let expected = career.clubs.get(&club.id).map(|c| c.expected_position).unwrap_or(10).max(1);
    let size = career.season.leagues.get(&club.competition_id).map(|c| c.len() as u8).unwrap_or(20);
    let tier = comp.and_then(|c| c.tier).unwrap_or(club.tier);
    let relegation = comp.map(|c| c.relegation).unwrap_or(3);
    let auto = comp.map(|c| c.auto_promotion).unwrap_or(0);
    let playoff_hi = comp.and_then(|c| c.playoff_places).map(|p| p.1).unwrap_or(0);
    let safe = size.saturating_sub(relegation).max(1);

    let push = |career: &mut Career, kind: ObjectiveKind, importance: Importance| {
        let id = career.board.next_id;
        career.board.next_id += 1;
        career.board.objectives.push(Objective { id, kind, importance, graded: None });
    };

    let embargoed = under_embargo(career);

    // League.
    let (aim, target) = if expected == 1 && tier == 1 {
        if embargoed {
            // Under a transfer fee embargo, qualify for top European football
            // rather than demanding an unconditional title defence.
            (LeagueAim::Finish, 4.min(size))
        } else {
            (LeagueAim::Title, 1)
        }
    } else if tier > 1 && auto > 0 && expected <= auto {
        if embargoed && playoff_hi > 0 {
            (LeagueAim::Playoffs, playoff_hi)
        } else {
            (LeagueAim::Promotion, auto)
        }
    } else if tier > 1 && playoff_hi > 0 && expected <= playoff_hi {
        (LeagueAim::Playoffs, playoff_hi)
    } else if relegation > 0 && expected + 2 > safe {
        (LeagueAim::Survive, safe)
    } else {
        let t = if ambition >= 75 && !embargoed { expected.saturating_sub(1).max(1) } else { expected };
        (LeagueAim::Finish, t)
    };
    push(career, ObjectiveKind::League { aim, target }, Importance::Critical);

    // Cups the club enters (not super cups), the main one first.
    let mut cups: Vec<(Id, usize, usize)> = career
        .season
        .cups
        .iter()
        .filter_map(|c| {
            let entry = c.rounds.iter().position(|r| r.entrants.contains(&club.id))?;
            let super_cup = world.competition(c.competition_id).map(|k| k.is_super_cup()).unwrap_or(false);
            (!super_cup).then_some((c.competition_id, entry, c.rounds.len()))
        })
        .collect();
    cups.truncate(2);
    for (i, (comp_id, entry, rounds)) in cups.into_iter().enumerate() {
        let (target, importance) = if tier == 1 && expected <= 2 {
            (rounds.saturating_sub(1), Importance::Important)
        } else if tier == 1 && expected <= 6 {
            (rounds.saturating_sub(3), Importance::Important)
        } else {
            (entry + 1, Importance::Minor)
        };
        let target = target.max(entry + 1).min(rounds);
        let importance = if i > 0 { Importance::Minor } else { importance };
        push(career, ObjectiveKind::Cup { competition_id: comp_id, target: target as u8 }, importance);
    }

    // Money.
    let (pw, sw) = market::weekly_wages(world, club.id);
    let wages = pw + sw;
    if club.finances.balance < wages * 12 {
        let importance = if embargoed { Importance::Minor } else { Importance::Important };
        push(career, ObjectiveKind::BreakEven, importance);
    } else {
        let importance = if wages > club.finances.wage_budget_weekly { Importance::Important } else { Importance::Minor };
        push(career, ObjectiveKind::Wages, importance);
    }

    // Youth: smaller clubs and patient owners care more.
    let young = world.squad(club.id).filter(|p| p.person.birth_date.age_on(career.date) <= 21).count();
    if young >= 3 {
        let apps = if tier == 1 { 12 } else { 25 };
        push(career, ObjectiveKind::Youth { apps }, Importance::Minor);
    }

    let lines: Vec<String> = career.board.objectives.clone().iter().map(|o| format!("- {} ({})", title(world, career, o), o.importance.label())).collect();
    let (_, _, chair) = owner_traits(world, career);
    let body = if career.seat.owner {
        format!(
            "The directors have drawn up the targets for the {}–{} season. As owner you can change them on the Board screen until six league games are played.\n{}",
            year,
            (year + 1) % 100,
            lines.join("\n")
        )
    } else {
        format!("{chair} and the board have set your objectives for the {}–{} season:\n{}", year, (year + 1) % 100, lines.join("\n"))
    };
    career.message("Board", "Season objectives", body);
    note(career, "Season objectives set.", "");
}

/// Makes sure an older save has this season's objectives.
pub fn ensure(world: &World, career: &mut Career) {
    if career.seat.at_club() && career.board.year != career.season.year {
        new_season(world, career);
    }
}

fn title(world: &World, career: &Career, o: &Objective) -> String {
    match &o.kind {
        ObjectiveKind::League { aim, target } => {
            let comp = world.club(career.club_id).and_then(|c| world.competition(c.competition_id)).map(|c| c.short_name.clone()).unwrap_or_default();
            match aim {
                LeagueAim::Title => format!("Win {comp}"),
                LeagueAim::Promotion => format!("Win promotion from {comp}"),
                LeagueAim::Playoffs => format!("Reach the play-offs ({} or higher)", ordinal(*target)),
                LeagueAim::Survive => format!("Avoid relegation from {comp}"),
                LeagueAim::Finish => format!("Finish {} or higher in {comp}", ordinal(*target)),
            }
        }
        ObjectiveKind::Cup { competition_id, target } => {
            let name = world.competition(*competition_id).map(|c| c.name.clone()).unwrap_or_default();
            let rounds = cup_rounds(career, *competition_id);
            if usize::from(*target) >= rounds {
                format!("Win the {name}")
            } else {
                format!("Reach {} of the {name}", cup_round_label(rounds, usize::from(*target)))
            }
        }
        ObjectiveKind::Wages => "Keep the wage bill within the wage budget".into(),
        ObjectiveKind::BreakEven => "Do not lose money this season".into(),
        ObjectiveKind::Youth { apps } => format!("Give young players a chance ({apps} games by players aged 21 or under)"),
    }
}

fn cup_rounds(career: &Career, comp: Id) -> usize {
    career.season.cups.iter().find(|c| c.competition_id == comp).map(|c| c.rounds.len()).unwrap_or(0)
}

/// Judges an objective now: its status and a line on progress.
fn judge(world: &World, career: &Career, o: &Objective) -> (Status, String) {
    if let Some(g) = o.graded {
        let text = match g {
            Status::Met => "Achieved at the end of the season.",
            _ => "Not achieved this season.",
        };
        return (g, text.into());
    }
    let club_id = career.club_id;
    let Some(club) = world.club(club_id) else { return (Status::Pending, String::new()) };
    match &o.kind {
        ObjectiveKind::League { aim, target } => {
            let comp = club.competition_id;
            let table = career.table(comp);
            let Some(pos) = table.iter().position(|r| r.club_id == club_id) else { return (Status::Pending, String::new()) };
            let pos = pos as u8 + 1;
            let played = table[pos as usize - 1].played;
            let done = career.season.fixtures.iter().filter(|f| f.competition_id == comp && f.kind == FixtureKind::League).all(|f| f.result.is_some());
            if played == 0 {
                return (Status::Pending, "The league season has not started.".into());
            }
            let now = format!("{} after {played} games", ordinal(pos));
            let playoff_won = career.season.playoffs.iter().find(|p| p.competition_id == comp).and_then(|p| p.winner) == Some(club_id);
            let in_playoffs = career.season.playoffs.iter().any(|p| p.competition_id == comp && p.clubs.contains(&club_id) && p.winner.is_none());
            if done {
                let met = pos <= *target || (*aim == LeagueAim::Promotion && playoff_won);
                if !met && *aim == LeagueAim::Promotion && in_playoffs {
                    return (Status::OnCourse, format!("Finished {}; the play-offs decide it.", ordinal(pos)));
                }
                return (if met { Status::Met } else { Status::Failed }, format!("Finished {}.", ordinal(pos)));
            }
            let status = if played < 4 || pos <= *target {
                Status::OnCourse
            } else if pos <= target.saturating_add(2) {
                Status::Behind
            } else {
                Status::AtRisk
            };
            (status, now)
        }
        ObjectiveKind::Cup { competition_id, target } => {
            let Some(cup) = career.season.cups.iter().find(|c| c.competition_id == *competition_id) else {
                return (Status::Pending, String::new());
            };
            let rounds = cup.rounds.len();
            if cup.winner == Some(club_id) {
                return (Status::Met, "Won the cup.".into());
            }
            let mine: Vec<&super::Fixture> = career
                .season
                .fixtures
                .iter()
                .filter(|f| f.competition_id == *competition_id && f.kind == FixtureKind::Cup && (f.home == club_id || f.away == club_id))
                .collect();
            let reached = mine.iter().map(|f| f.round.saturating_sub(1)).max();
            let out = mine.iter().find(|f| f.result.as_ref().and_then(|r| r.winner()).map(|w| (w == 0) != (f.home == club_id)).unwrap_or(false) && f.knockout);
            let target = usize::from(*target);
            if let Some(r) = reached {
                if target < rounds && usize::from(r) >= target {
                    return (Status::Met, format!("Reached {}.", cup_round_label(rounds, usize::from(r))));
                }
            }
            if let Some(f) = out {
                return (Status::Failed, format!("Knocked out in the {}.", f.round_name.to_lowercase()));
            }
            match reached {
                Some(r) => (Status::OnCourse, format!("Through to {}.", cup_round_label(rounds, usize::from(r)))),
                None => (Status::Pending, "Waiting for the club's first tie.".into()),
            }
        }
        ObjectiveKind::Wages => {
            let (pw, sw) = market::weekly_wages(world, club_id);
            let bill = pw + sw;
            let budget = club.finances.wage_budget_weekly;
            let text = format!("{} a week against a budget of {}.", market::money(bill), market::money(budget));
            let status = if bill <= budget {
                Status::OnCourse
            } else if bill <= budget * 105 / 100 {
                Status::Behind
            } else {
                Status::AtRisk
            };
            (status, text)
        }
        ObjectiveKind::BreakEven => {
            let l = &career.clubs[&club_id].ledger;
            let net = l.income() - l.expenses();
            let text = format!("{} so far this season.", if net >= 0 { format!("{} up", market::money(net)) } else { format!("{} down", market::money(-net)) });
            let status = if net >= 0 {
                Status::OnCourse
            } else if net > -(l.expenses() / 20) {
                Status::Behind
            } else {
                Status::AtRisk
            };
            (status, text)
        }
        ObjectiveKind::Youth { apps } => {
            let count = youth_apps(world, career);
            let league = club.competition_id;
            let total = career.season.fixtures.iter().filter(|f| f.competition_id == league && (f.home == club_id || f.away == club_id)).count().max(1);
            let played =
                career.season.fixtures.iter().filter(|f| f.competition_id == league && (f.home == club_id || f.away == club_id) && f.result.is_some()).count();
            let due = (f32::from(*apps) * played as f32 / total as f32) as u16;
            let text = format!("{count} of {apps} games so far.");
            let status = if count >= *apps {
                Status::Met
            } else if played == 0 {
                Status::Pending
            } else if count + 2 >= due {
                Status::OnCourse
            } else if count * 2 >= due {
                Status::Behind
            } else {
                Status::AtRisk
            };
            (status, text)
        }
    }
}

/// Appearances this season for the club by players aged 21 or under.
fn youth_apps(world: &World, career: &Career) -> u16 {
    let mut n = 0;
    for comp in career.season.stats.values() {
        for (pid, line) in comp {
            if line.club_id != career.club_id {
                continue;
            }
            let young = world.player(*pid).map(|p| p.person.birth_date.age_on(career.date) <= 21).unwrap_or(false);
            if young {
                n += line.apps;
            }
        }
    }
    n
}

/// Extra credit when an objective is not just met, but beaten well past target.
fn overachievement_bonus(world: &World, career: &Career, o: &Objective) -> f32 {
    let club_id = career.club_id;
    let Some(club) = world.club(club_id) else { return 0.0 };
    match &o.kind {
        ObjectiveKind::League { target, .. } => {
            let table = career.table(club.competition_id);
            let Some(pos) = table.iter().position(|r| r.club_id == club_id).map(|i| i as u8 + 1) else {
                return 0.0;
            };
            if pos >= *target {
                return 0.0;
            }
            let places = f32::from(target.saturating_sub(pos));
            let title_extra = if pos == 1 && *target > 1 { 6.0 } else { 0.0 };
            (places * 1.5).min(12.0) + title_extra
        }
        ObjectiveKind::Cup { competition_id, target } => {
            let Some(cup) = career.season.cups.iter().find(|c| c.competition_id == *competition_id) else {
                return 0.0;
            };
            let rounds = cup.rounds.len() as u16;
            let reached = if cup.winner == Some(club_id) {
                rounds
            } else {
                career
                    .season
                    .fixtures
                    .iter()
                    .filter(|f| f.competition_id == *competition_id && f.kind == FixtureKind::Cup && (f.home == club_id || f.away == club_id))
                    .map(|f| f.round.saturating_sub(1))
                    .max()
                    .unwrap_or(0)
            };
            let tgt = u16::from(*target);
            if reached <= tgt {
                0.0
            } else {
                (f32::from(reached - tgt) * 2.5).min(10.0)
            }
        }
        _ => 0.0,
    }
}

/// True while the career club is operating under a transfer fee embargo.
fn under_embargo(career: &Career) -> bool {
    super::extra::fairplay::embargo(career).is_some()
}

/// Goodwill earned from silverware won at this club over the current and past
/// three seasons (decays with age, capped at +28.0). Prevents knee-jerk
/// sackings of managers who recently delivered league titles or major cups.
pub(crate) fn recent_silverware_credit(world: &World, career: &Career) -> f32 {
    let club = career.club_id;
    let now_year = career.season.year;
    let mut credit = 0.0_f32;

    // Completed seasons in the last three years.
    for h in &career.history {
        let age = now_year - h.year;
        if !(1..=3).contains(&age) {
            continue;
        }
        let decay = 1.0 - 0.25 * (age as f32);
        for &(comp_id, winner) in &h.champions {
            if winner == club {
                let tier = world.competition(comp_id).and_then(|c| c.tier).unwrap_or(2);
                credit += if tier == 1 { 14.0 } else { 8.0 } * decay;
            }
        }
        for &(comp_id, winner) in &h.cup_winners {
            if winner == club {
                let Some(comp) = world.competition(comp_id) else { continue };
                if comp.is_super_cup() || comp.is_continental_super() {
                    continue;
                }
                let pts = if comp.is_continental() && comp.level <= 1 { 12.0 } else { 7.0 };
                credit += pts * decay;
            }
        }
    }

    // Current season trophies already secured.
    if let Some(cl) = world.club(club) {
        let pos = career.table(cl.competition_id).iter().position(|r| r.club_id == club).map(|i| i as u8 + 1);
        if pos == Some(1) {
            credit += if cl.tier == 1 { 14.0 } else { 8.0 };
        }
    }
    for cup in &career.season.cups {
        if cup.winner == Some(club) && !world.competition(cup.competition_id).is_some_and(|c| c.is_super_cup()) {
            credit += 7.0;
        }
    }
    for eu in career.season.euro.iter().filter(|e| e.level > 0) {
        if eu.winner == Some(club) {
            credit += if eu.level <= 1 { 12.0 } else { 8.0 };
        }
    }
    for co in &career.season.continental {
        if co.winner == Some(club) {
            let lvl = world.competition(co.competition_id).map(|c| c.level).unwrap_or(1);
            credit += if lvl <= 1 { 12.0 } else { 8.0 };
        }
    }

    credit.min(28.0)
}

/// Grades the season's objectives (called on the day before the rollover)
/// and decides a manager's or director's future.
pub fn grade_season(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked || career.board.year != career.season.year {
        return;
    }
    let embargoed = under_embargo(career);
    let silverware = recent_silverware_credit(world, career);
    let fail_scale = if embargoed { 2.6 } else { 4.0 };
    let mut lines = Vec::new();
    let mut delta = 0.0;
    let mut failed_critical = false;
    career.board.last.clear();
    for i in 0..career.board.objectives.len() {
        let o = career.board.objectives[i].clone();
        let (status, _) = judge(world, career, &o);
        let met = matches!(status, Status::Met);
        let graded = if met { Status::Met } else { Status::Failed };
        career.board.objectives[i].graded = Some(graded);
        let w = o.importance.weight();
        let base_met = if o.importance == Importance::Critical { w * 4.0 } else { w * 3.0 };
        let bonus = if met { overachievement_bonus(world, career, &o) } else { 0.0 };
        delta += if met { base_met + bonus } else { -w * fail_scale };
        if !met && o.importance == Importance::Critical {
            failed_critical = true;
        }
        let name = title(world, career, &o);
        let tag = if !met {
            "not achieved"
        } else if bonus >= 3.0 {
            "exceeded"
        } else {
            "achieved"
        };
        lines.push(format!("- {name}: {tag}"));
        let year = career.season.year;
        career.board.last.push((year, name, met));
    }
    record_confidence(career, delta, "End-of-season objectives review");
    let c = confidence(career);
    let verdict = if delta >= 14.0 {
        "The board is thrilled with an outstanding season."
    } else if delta >= 6.0 {
        "The board is pleased with the season."
    } else if delta >= 0.0 {
        "The board considers the season acceptable."
    } else {
        "The board is disappointed with the season."
    };
    career.message("Board", "Objectives review", format!("{verdict} Confidence is now {}%.\n{}", c.round(), lines.join("\n")));
    note(career, format!("Season graded: {verdict}"), if delta >= 0.0 { "good" } else { "bad" });

    if sackable(career) && days_since(career, career.board.appointed) > GRACE_DAYS() * 2 {
        let (warn, _, _, _) = thresholds(world, career);
        let strong_finish = world.club(career.club_id).is_some_and(|cl| {
            let pos = career.table(cl.competition_id).iter().position(|r| r.club_id == cl.id).map(|i| i as u8 + 1).unwrap_or(99);
            let exp = career.clubs.get(&cl.id).map(|cs| cs.expected_position).unwrap_or(10);
            (cl.tier == 1 && pos <= 4) || pos <= exp.saturating_add(1)
        });
        // Recent major silverware buys patience when the club still finishes near its target.
        if silverware >= 10.0 && strong_finish && c >= 32.0 {
            return;
        }
        let bar = (warn - silverware * 0.55 - if embargoed { 6.0 } else { 0.0 }).max(18.0);
        if c < bar - 4.0 || (failed_critical && c < bar + 4.0) {
            dismiss(world, career, "After reviewing the season the board has decided to make a change before the new campaign.");
        }
    }
}

// ----------------------------------------------------------------- the tick

/// Daily upkeep for the career's club (called from `end_day`).
pub fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    ensure(world, career);
    if career.date.weekday() == 0 {
        let c = confidence(career);
        career.board.history.push((career.date, c));
        if career.board.history.len() > 80 {
            career.board.history.remove(0);
        }
    }
    lapse_requests(world, career);
    if sackable(career) {
        security(world, career);
    } else if judges_manager(career) {
        advise_owner(world, career);
        if career.date.day == 1 {
            manager_requests(world, career);
        }
    }
}

/// Monthly: the board weighs the objectives (October to April, as for the
/// league table judgement in `monthly_board`).
pub fn monthly(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let month = career.date.month;
    if !(10..=12).contains(&month) && !(1..=4).contains(&month) {
        return;
    }
    let mut delta = 0.0;
    for o in career.board.objectives.clone() {
        // The league table is already judged monthly; weigh the rest.
        if matches!(o.kind, ObjectiveKind::League { .. }) {
            continue;
        }
        let (status, _) = judge(world, career, &o);
        let w = o.importance.weight();
        delta += match status {
            Status::OnCourse | Status::Met => 0.3 * w,
            Status::AtRisk | Status::Failed => -0.6 * w,
            _ => 0.0,
        };
    }
    record_confidence(career, delta, "Monthly objectives check");
    // Supporter pressure and terrace goodwill also weigh on the board,
    // especially under an impatient owner.
    let (patience, _, _) = owner_traits(world, career);
    let impatience = (1.5 - f32::from(patience) / 100.0).clamp(0.5, 1.4);
    let fan_mood = career.kickfeed.fan_mood;
    let fan_conf = world.club(career.club_id).map(|c| c.record.supporters.culture.confidence).unwrap_or(50);
    let credit = super::supporters::credit_in_the_bank(career, career.club_id);
    if fan_mood <= -45 || fan_conf < 30 {
        let hit = -1.5 * impatience;
        record_confidence(career, hit, "Supporter unrest weighing on the board");
    } else if credit >= 18 && fan_mood >= 15 {
        record_confidence(career, 1.0, "Strong supporter goodwill");
    }
}

fn security(world: &mut World, career: &mut Career) {
    let c = confidence(career);
    let (warn, ultimatum_at, sack_at, clear) = thresholds(world, career);
    // The board judges once the job has had time: past the honeymoon and
    // eight league games into the season.
    let settled = days_since(career, career.board.appointed) > GRACE_DAYS() && league_played(career) >= SETTLE_GAMES();
    let (_, _, chair) = owner_traits(world, career);

    // An ultimatum running: lift it early if confidence has clearly recovered;
    // otherwise count league points (plus big cup/European wins) since it began.
    if let Some(u) = career.board.ultimatum.clone() {
        if c >= clear {
            career.board.ultimatum = None;
            career.board.stage = if c >= clear + 6.0 { Stage::Normal } else { Stage::Warned };
            career.message(
                "Board",
                "Ultimatum lifted",
                format!("{chair}: results and confidence have turned around strongly enough to lift the ultimatum."),
            );
            note(career, "Ultimatum lifted early after confidence recovered.", "good");
            return;
        }
        let (played, points, left) = ultimatum_progress(world, career, &u);
        if played >= u.matches || (left == 0 && played > 0) {
            career.board.ultimatum = None;
            if points >= u.points_needed {
                career.board.stage = Stage::Warned;
                record_confidence(career, 8.0, "Ultimatum target met");
                career.message(
                    "Board",
                    "Ultimatum met",
                    format!("{chair}: you took {points} points from {played} games. The board is satisfied for now, but the pressure stays on."),
                );
                note(career, format!("Ultimatum met: {points} points from {played} games."), "good");
            } else if c >= warn.max(50.0) {
                career.board.stage = Stage::Warned;
                career.message(
                    "Board",
                    "Ultimatum lifted",
                    format!("{chair}: you fell short of the points target ({points} from {played} games), but confidence has recovered enough for the board to give you more time."),
                );
                note(career, format!("Ultimatum cleared on recovered confidence ({:.0}%).", c), "good");
            } else {
                dismiss(world, career, &format!("The board asked for {} points from {} league games and got {points}.", u.points_needed, u.matches));
            }
            return;
        }
        if left == 0 && played == 0 {
            career.board.ultimatum = None;
        } else {
            // The board keeps its word: while the ultimatum can still be met,
            // it waits for the games it asked for rather than sacking on
            // confidence alone. Once the target is out of reach it acts.
            let remaining = u.matches.saturating_sub(played).min(left);
            if u16::from(points) + 3 * u16::from(remaining) < u16::from(u.points_needed) {
                career.board.ultimatum = None;
                dismiss(
                    world,
                    career,
                    &format!(
                        "The board asked for {} points from {} league games. With {points} from {played} and {remaining} to play, the target can no longer be met.",
                        u.points_needed, u.matches
                    ),
                );
            }
            return;
        }
    }

    if !settled {
        return;
    }
    if c < sack_at {
        dismiss(world, career, "The board has lost all confidence in your work.");
        return;
    }
    match career.board.stage {
        Stage::Normal if c < warn => {
            career.board.stage = Stage::Warned;
            career.message(
                "Board",
                "A warning from the board",
                format!(
                    "{chair} has asked to put on record that the board is unhappy. Confidence has fallen to {}%. Results must improve, or the board will have to consider your position.",
                    c.round()
                ),
            );
            note(career, "Formal warning given.", "bad");
        }
        Stage::Warned if c < ultimatum_at && career.board.ultimatum.is_none() => {
            let left = league_matches_left(career);
            if left == 0 {
                return;
            }
            let matches = ULTIMATUM_MATCHES().min(left);
            let needed = (matches + 1).min(matches * 3);
            career.board.stage = Stage::Ultimatum;
            career.board.ultimatum = Some(Ultimatum { from: career.date, matches, points_needed: needed });
            career.message(
                "Board",
                "Your job is under review",
                format!(
                    "{chair}: the board expects at least {needed} points from the next {matches} league games. If that does not happen, we will make a change."
                ),
            );
            note(career, format!("Ultimatum: {needed} points from the next {matches} league games."), "bad");
        }
        Stage::Warned if c >= clear => {
            career.board.stage = Stage::Normal;
            career.message("Board", "The board is reassured", format!("{chair}: results have turned. The board's worries are behind us for now."));
            note(career, "Warning lifted.", "good");
        }
        _ => {}
    }
}

fn league_played(career: &Career) -> usize {
    let club = career.club_id;
    career.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && f.result.is_some() && (f.home == club || f.away == club)).count()
}

fn league_matches_left(career: &Career) -> u8 {
    let club = career.club_id;
    career.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && f.result.is_none() && (f.home == club || f.away == club)).count().min(255) as u8
}

/// League games played and points taken since the ultimatum (plus bonus credit
/// from big cup or European wins during the spell), and league games left.
fn ultimatum_progress(world: &World, career: &Career, u: &Ultimatum) -> (u8, u8, u8) {
    let club = career.club_id;
    let mut games: Vec<&super::Fixture> =
        career.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && f.date > u.from && (f.home == club || f.away == club)).collect();
    games.sort_by_key(|f| (f.date, f.id));
    let mut played = 0u8;
    let mut points = 0u8;
    for f in games.iter().take(usize::from(u.matches)) {
        let Some(r) = &f.result else { continue };
        played += 1;
        let (gf, ga) = if f.home == club { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
        points += match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => 3,
            std::cmp::Ordering::Equal => 1,
            std::cmp::Ordering::Less => 0,
        };
    }
    // Major non-league victories during the ultimatum (European wins, knockout
    // wins over equal/stronger clubs, or winning a final) earn credit toward
    // the board's target.
    let my_rep = world.club(club).map(|c| c.reputation).unwrap_or(50);
    let mut cup_bonus = 0u8;
    for f in career.season.fixtures.iter().filter(|f| f.kind != FixtureKind::League && f.kind != FixtureKind::Friendly && f.date > u.from && (f.home == club || f.away == club)) {
        let Some(r) = &f.result else { continue };
        let won = r.winner().is_some_and(|w| (w == 0) == (f.home == club));
        if !won {
            continue;
        }
        let opp = if f.home == club { f.away } else { f.home };
        let opp_rep = world.club(opp).map(|c| c.reputation).unwrap_or(50);
        let is_euro = career.season.euro.iter().any(|e| e.competition_id == f.competition_id);
        let round_lc = f.round_name.to_ascii_lowercase();
        let is_final = round_lc.contains("final") && !round_lc.contains("quarter") && !round_lc.contains("semi");
        if is_final || (f.knockout && opp_rep >= my_rep + 5) {
            cup_bonus = cup_bonus.saturating_add(2);
        } else if is_euro || (f.knockout && opp_rep >= my_rep.saturating_sub(5)) {
            cup_bonus = cup_bonus.saturating_add(1);
        }
    }
    points = points.saturating_add(cup_bonus.min(3));
    let left = games.iter().filter(|f| f.result.is_none()).count().min(255) as u8;
    (played, points, left)
}

/// Ends the player's job at the club. The career goes on in the job market.
fn dismiss(world: &mut World, career: &mut Career, reason: &str) {
    if career.sacked {
        return;
    }
    let club = career.club_id;
    let name = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
    let (_, _, chair) = owner_traits(world, career);
    let mut failing: Vec<String> = Vec::new();
    for o in career.board.objectives.clone() {
        let (s, _) = judge(world, career, &o);
        if matches!(s, Status::AtRisk | Status::Failed) {
            failing.push(lower_first(&title(world, career, &o)));
        }
    }
    let detail = if failing.is_empty() { String::new() } else { format!(" Objectives the board saw slipping: {}.", failing.join("; ")) };
    career.sacked = true;
    career.board.ultimatum = None;
    career.message(
        "Board",
        "You have been dismissed",
        format!("{chair}, on behalf of the board of {name}: {reason}{detail} Your contract has been ended. Thank you for your work."),
    );
    note(career, format!("Dismissed: {reason}"), "bad");
    super::extra::jobs::dismissed(world, career);
}

/// Tells an owner (or director) when the AI manager is failing.
fn advise_owner(world: &World, career: &mut Career) {
    let c = confidence(career);
    let (warn, _, _, clear) = thresholds(world, career);
    let Some(m) = manager_of(world, career.club_id) else { return };
    let name = m.person.full_name();
    if !career.board.advised && c < warn && days_since(career, career.board.appointed) > GRACE_DAYS() {
        career.board.advised = true;
        let who = if career.seat.owner { "The directors think" } else { "The board thinks" };
        career.message(
            "Board",
            "The manager's position",
            format!("{who} {name} is failing: confidence is {}%. You can keep faith, or replace the manager from the Board screen.", c.round()),
        );
        note(career, format!("The board questioned {name}'s position."), "bad");
    } else if career.board.advised && c >= clear {
        career.board.advised = false;
    }
}

// ------------------------------------------------------------ budget money

fn has_cooldown(career: &Career, kind: BudgetKind, from: Option<Id>) -> Option<i64> {
    career
        .board
        .requests
        .iter()
        .rev()
        .find(|r| r.kind == kind && r.from.is_none() == from.is_none())
        .map(|r| REQUEST_COOLDOWN() - r.date.days_until(career.date))
        .filter(|d| *d > 0)
}

/// What the board would grant now, for a request of this kind.
fn board_limit(world: &World, career: &Career, kind: BudgetKind) -> (i64, String) {
    let Some(club) = world.club(career.club_id) else { return (0, String::new()) };
    let c = confidence(career);
    let (_, ambition, _) = owner_traits(world, career);
    let owner_wealth = world.owners.iter().find(|o| o.id == club.owner_id).map(|o| o.wealth).unwrap_or(0);
    let balance = club.finances.balance;
    let share = if c >= 70.0 {
        1.0
    } else if c >= 55.0 {
        0.6
    } else if c >= 40.0 {
        0.3
    } else {
        0.0
    };
    if share == 0.0 {
        return (0, "The board will not discuss more money until results improve.".into());
    }
    match kind {
        BudgetKind::Transfer => {
            let spare = (balance - club.finances.transfer_budget).max(0) as f64 * 0.35;
            let backing = owner_wealth.max(0) as f64 * 0.04 * f64::from(ambition) / 100.0;
            let limit = round_money(((spare + backing) * share) as i64, 10_000);
            let why = if limit == 0 { "There is no spare money in the accounts.".to_string() } else { String::new() };
            (limit, why)
        }
        BudgetKind::Wage => {
            if balance <= 0 {
                return (0, "The club is in debt; wages cannot rise.".into());
            }
            let pct = 0.04 + 0.12 * share;
            let limit = round_money((club.finances.wage_budget_weekly.max(1_000) as f64 * pct) as i64, 100);
            (limit, String::new())
        }
    }
}

/// The player (manager or director) asks the board for more budget.
fn request(world: &mut World, career: &mut Career, kind: BudgetKind, amount: i64, reason: String) -> Result<String, String> {
    if !sackable(career) {
        return Err(if career.seat.owner {
            "As owner you set the budgets yourself, on the Club and money screen.".into()
        } else {
            "Only the manager or director asks the board for money.".into()
        });
    }
    if amount <= 0 {
        return Err("Ask for a positive amount.".into());
    }
    if career.board.stage == Stage::Ultimatum {
        return Err("The board will not discuss money while your job is under review.".into());
    }
    if kind == BudgetKind::Transfer {
        if let Some(until) = super::extra::fairplay::embargo(career) {
            return Err(format!("The club is under a transfer embargo until {until}. The board cannot add to the transfer budget."));
        }
        if let Some(b) = super::extra::clubhouse::takeover_freeze(career) {
            return Err(format!(
                "Transfer spending is frozen while takeover talks with {} continue (decision expected by {}).",
                b.name, b.completes
            ));
        }
    }
    if let Some(days) = has_cooldown(career, kind, None) {
        return Err(format!("You asked recently. The board will hear another request in {days} days."));
    }
    let (limit, why) = board_limit(world, career, kind);
    let (_, _, chair) = owner_traits(world, career);
    let (outcome, granted, reply) = if limit >= amount {
        (RequestOutcome::Approved, amount, format!("{chair}: agreed. The extra {} is yours.", money_kind(kind, amount)))
    } else if limit * 4 >= amount && limit > 0 {
        (RequestOutcome::Partial, limit, format!("{chair}: we cannot find all of it, but you can have {}.", money_kind(kind, limit)))
    } else {
        let why = if why.is_empty() { "The amount is more than the club can find right now.".to_string() } else { why };
        (RequestOutcome::Declined, 0, format!("{chair}: no. {why}"))
    };
    if outcome == RequestOutcome::Declined && amount > limit.max(1) * 3 && confidence(career) < 50.0 {
        nudge(career, -2.0);
    }
    grant(world, career, kind, granted);
    let id = career.board.next_id;
    career.board.next_id += 1;
    career.board.requests.push(BudgetRequest { id, date: career.date, from: None, kind, amount, granted, outcome, reason, reply: reply.clone() });
    let subject = match outcome {
        RequestOutcome::Approved => "Budget request approved",
        RequestOutcome::Partial => "Budget request partly approved",
        _ => "Budget request declined",
    };
    career.message("Board", subject, reply.clone());
    note(career, reply.clone(), if granted > 0 { "good" } else { "bad" });
    Ok(reply)
}

fn money_kind(kind: BudgetKind, v: i64) -> String {
    match kind {
        BudgetKind::Transfer => format!("{} of transfer budget", market::money(v)),
        BudgetKind::Wage => format!("{} a week of wage budget", market::money(v)),
    }
}

fn grant(world: &mut World, career: &mut Career, kind: BudgetKind, amount: i64) {
    if amount <= 0 {
        return;
    }
    let club_id = career.club_id;
    let Some(club) = world.clubs.iter().find(|c| c.id == club_id) else { return };
    // When the accounts cannot cover a transfer grant, the owner puts in
    // the rest from private wealth.
    if kind == BudgetKind::Transfer && !career.seat.owner {
        let short = (club.finances.transfer_budget + amount - club.finances.balance.max(0)).clamp(0, amount);
        let owner_id = club.owner_id;
        if short > 0 {
            if let Some(o) = world.owners.iter_mut().find(|o| o.id == owner_id) {
                let paid = short.min(o.wealth.max(0));
                o.wealth -= paid;
                super::credit(world, career, club_id, paid, |l, v| l.owner_funding += v);
            }
        }
    }
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club_id) {
        match kind {
            BudgetKind::Transfer => c.finances.transfer_budget += amount,
            BudgetKind::Wage => c.finances.wage_budget_weekly += amount,
        }
    }
}

/// The AI manager asks the owner for money, now and then.
fn manager_requests(world: &World, career: &mut Career) {
    if !career.seat.owner {
        return;
    }
    let month = career.date.month;
    let Some(m) = manager_of(world, career.club_id) else { return };
    if career.board.requests.iter().any(|r| r.outcome == RequestOutcome::Pending) {
        return;
    }
    let Some(club) = world.club(career.club_id) else { return };
    let (pw, sw) = market::weekly_wages(world, club.id);
    let mut rng = career.rng("board-ask");
    let (kind, amount, reason) = if (pw + sw) * 100 > club.finances.wage_budget_weekly * 97 && rng.chance(0.6) {
        let amount = round_money((club.finances.wage_budget_weekly.max(1_000) as f64 * rng.uniform(0.05, 0.12)) as i64, 100);
        (BudgetKind::Wage, amount, "The wage bill is right at the limit; I can't offer new contracts or renewals without more room.")
    } else if !under_embargo(career) && career.extra.clubhouse.takeover.is_none() && matches!(month, 6 | 7 | 8 | 1) && rng.chance(0.55) {
        let base = club.finances.transfer_budget.max(club.finances.balance.max(0) / 20).max(50_000);
        let amount = round_money((base as f64 * rng.uniform(0.25, 0.6)) as i64, 10_000);
        let reasons = [
            "We need another body in defence before the window shuts.",
            "There's a forward I like who would make us better straight away.",
            "The squad is thin in midfield; one more signing would cover us.",
            "We're short of cover if injuries come; I'd like room for one more signing.",
        ];
        (BudgetKind::Transfer, amount, *rng.pick(&reasons))
    } else {
        return;
    };
    if has_cooldown(career, kind, Some(m.id)).is_some() {
        return;
    }
    let name = m.person.full_name();
    let id = career.board.next_id;
    career.board.next_id += 1;
    career.board.requests.push(BudgetRequest {
        id,
        date: career.date,
        from: Some(m.id),
        kind,
        amount,
        granted: 0,
        outcome: RequestOutcome::Pending,
        reason: reason.into(),
        reply: String::new(),
    });
    career.message(
        &name,
        "A request for more budget",
        format!("{name}: could you find me {}? {reason} You can answer on the Board screen.", money_kind(kind, amount)),
    );
}

fn lapse_requests(world: &World, career: &mut Career) {
    let today = career.date;
    let mut lapsed = Vec::new();
    for r in career.board.requests.iter_mut().filter(|r| r.outcome == RequestOutcome::Pending) {
        if r.date.days_until(today) > ANSWER_DAYS() {
            r.outcome = RequestOutcome::Lapsed;
            r.reply = "No answer was given.".into();
            lapsed.push(r.from);
        }
    }
    for from in lapsed.into_iter().flatten() {
        if world.staff.iter().any(|s| s.id == from) {
            crate::talk::relations::adjust(career, Who::Staff(from), Who::User, -3, -2, 0);
        }
    }
}

/// The owner answers the AI manager.
fn answer(world: &mut World, career: &mut Career, id: u32, a: Answer) -> Result<String, String> {
    if !career.seat.owner {
        return Err("Only the owner answers the manager's requests.".into());
    }
    let r = career.board.requests.iter().find(|r| r.id == id && r.outcome == RequestOutcome::Pending).cloned().ok_or("That request is no longer waiting.")?;
    let granted = match a {
        Answer::Approve => r.amount,
        Answer::Half => {
            let step = if r.kind == BudgetKind::Transfer { 10_000 } else { 100 };
            round_money(r.amount / 2, step)
        }
        Answer::Decline => 0,
    };
    if granted > 0 && r.kind == BudgetKind::Transfer {
        if let Some(until) = super::extra::fairplay::embargo(career) {
            return Err(format!("The club is under a transfer embargo until {until}. Transfer budget cannot be increased."));
        }
        if let Some(b) = career.extra.clubhouse.takeover.as_ref() {
            return Err(format!(
                "Transfer budget is frozen while takeover talks with {} continue (expected by {}).",
                b.name, b.completes
            ));
        }
    }
    grant(world, career, r.kind, granted);
    let name = r.from.and_then(|s| world.staff.iter().find(|x| x.id == s)).map(|s| s.person.full_name()).unwrap_or_else(|| "The manager".into());
    let (outcome, reply, trust) = match a {
        Answer::Approve => (RequestOutcome::Approved, format!("{name} thanks you for the extra {}.", money_kind(r.kind, granted)), 4),
        Answer::Half => (RequestOutcome::Partial, format!("{name} accepts {} and will make it work.", money_kind(r.kind, granted)), 1),
        Answer::Decline => (RequestOutcome::Declined, format!("{name} is disappointed but accepts the decision."), -3),
    };
    if let Some(staff) = r.from {
        crate::talk::relations::adjust(career, Who::Staff(staff), Who::User, trust, 0, 0);
    }
    if let Some(x) = career.board.requests.iter_mut().find(|x| x.id == id) {
        x.outcome = outcome;
        x.granted = granted;
        x.reply = reply.clone();
    }
    note(career, reply.clone(), if granted > 0 { "good" } else { "" });
    Ok(reply)
}

/// Owners can change the targets early in the season.
fn set_target(world: &World, career: &mut Career, id: u32, target: u8) -> Result<String, String> {
    if !career.seat.owner {
        return Err("Only the owner sets the season's objectives.".into());
    }
    if !editable(world, career) {
        return Err("The objectives are fixed once six league games are played.".into());
    }
    let size = world.club(career.club_id).and_then(|c| career.season.leagues.get(&c.competition_id)).map(|v| v.len() as u8).unwrap_or(20);
    let o = career.board.objectives.iter_mut().find(|o| o.id == id).ok_or("unknown objective")?;
    match &mut o.kind {
        ObjectiveKind::League { aim, target: t } => {
            if target == 0 || target > size {
                return Err("Pick a league position.".into());
            }
            *t = target;
            *aim = if target == 1 { LeagueAim::Title } else { LeagueAim::Finish };
        }
        ObjectiveKind::Cup { competition_id, target: t } => {
            let rounds = career.season.cups.iter().find(|c| c.competition_id == *competition_id).map(|c| c.rounds.len()).unwrap_or(0);
            if usize::from(target) > rounds {
                return Err("Pick a round.".into());
            }
            *t = target;
        }
        ObjectiveKind::Youth { apps } => *apps = u16::from(target),
        _ => return Err("That objective has no target to change.".into()),
    }
    let o = o.clone();
    let text = format!("Objective changed: {}.", title(world, career, &o));
    note(career, text.clone(), "");
    Ok(text)
}

fn editable(world: &World, career: &Career) -> bool {
    let Some(club) = world.club(career.club_id) else { return false };
    let played = career.table(club.competition_id).iter().find(|r| r.club_id == club.id).map(|r| r.played).unwrap_or(0);
    played < 6
}

/// The owner or director sacks the AI manager; the best available manager
/// takes over. The departing manager is paid up to six months.
fn sack_manager(world: &mut World, career: &mut Career) -> Result<String, String> {
    if !judges_manager(career) {
        return Err("Only an owner or director who does not manage the team can sack the manager.".into());
    }
    let club = career.club_id;
    let m = manager_of(world, club).ok_or("The club has no manager.")?;
    let old = m.person.full_name();
    let weeks = m.contract.as_ref().map(|c| (career.date.days_until(c.expires) / 7).clamp(0, 26)).unwrap_or(0);
    let pay = m.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0) * weeks;
    let before = confidence(career);
    let new = super::replace_manager(world, career, club, None).ok_or("No manager is free to take over.")?;
    let new_name = world.staff.iter().find(|s| s.id == new).map(|s| s.person.full_name()).unwrap_or_default();
    if pay > 0 {
        super::credit(world, career, club, -pay, |l, v| l.fees_and_bonuses -= v);
    }
    // A new manager lifts the mood a little; it does not wipe the slate.
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.board_confidence = (before + 6.0).clamp(0.0, 100.0);
    }
    career.board.appointed = Some(career.date);
    career.board.advised = false;
    let text = format!(
        "{old} has been sacked{}. {new_name} is the new manager.",
        if pay > 0 { format!(" and paid {} in compensation", market::money(pay)) } else { String::new() }
    );
    career.message("Club secretary", "Manager replaced", text.clone());
    note(career, text.clone(), "");
    Ok(text)
}

/// Called when the owner or director appoints a manager by hand.
pub fn on_manager_appointed(career: &mut Career) {
    if judges_manager(career) {
        career.board.appointed = Some(career.date);
        career.board.advised = false;
    }
}

pub fn act(world: &mut World, career: &mut Career, action: BoardAction) -> Result<String, String> {
    if career.sacked {
        return Err("Your time at the club is over.".into());
    }
    if !career.seat.at_club() {
        return Err("Only club seats deal with the board.".into());
    }
    ensure(world, career);
    match action {
        BoardAction::Request { kind, amount, reason } => request(world, career, kind, amount, reason),
        BoardAction::Answer { id, answer: a } => answer(world, career, id, a),
        BoardAction::SetTarget { id, target } => set_target(world, career, id, target),
        BoardAction::SackManager => sack_manager(world, career),
    }
}

// --------------------------------------------------------------------- view

#[derive(Debug, Clone, Serialize)]
pub struct ObjectiveView {
    pub id: u32,
    pub title: String,
    pub importance: Importance,
    pub importance_label: String,
    pub status: Status,
    pub status_label: String,
    pub progress: String,
    /// Targets the owner can pick: (value, label).
    pub options: Vec<(u8, String)>,
    pub target: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct Factor {
    pub label: String,
    pub value: String,
    /// "good", "ok" or "bad".
    pub tone: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UltimatumView {
    pub matches: u8,
    pub played: u8,
    pub points: u8,
    pub points_needed: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct RequestView {
    pub id: u32,
    pub date: Date,
    pub from: String,
    pub kind: BudgetKind,
    pub amount: i64,
    pub granted: i64,
    pub outcome: RequestOutcome,
    pub reason: String,
    pub reply: String,
    /// Waiting for the player's answer.
    pub waiting: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManagerView {
    pub id: Id,
    pub name: String,
    pub since: Option<Date>,
    pub security: String,
    pub tone: String,
    pub compensation: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BoardView {
    pub chair: String,
    pub patience: String,
    pub ambition: String,
    pub confidence: f32,
    /// Change over the last four weeks.
    pub trend: f32,
    pub history: Vec<(Date, f32)>,
    /// Who the board judges: "you", "manager" or "none".
    pub judged: String,
    pub security: String,
    pub security_tone: String,
    pub security_text: String,
    pub warn_at: f32,
    pub ultimatum_at: f32,
    pub sack_at: f32,
    pub stage: Stage,
    pub ultimatum: Option<UltimatumView>,
    pub factors: Vec<Factor>,
    pub objectives: Vec<ObjectiveView>,
    pub objectives_editable: bool,
    pub can_request: bool,
    pub request_note: String,
    pub cooldown_transfer: i64,
    pub cooldown_wage: i64,
    pub transfer_budget: i64,
    pub wage_budget: i64,
    pub wage_bill: i64,
    pub balance: i64,
    pub requests: Vec<RequestView>,
    pub waiting: usize,
    pub manager: Option<ManagerView>,
    pub can_sack: bool,
    pub notes: Vec<BoardNote>,
    pub ledger: Vec<ConfidenceEntry>,
    pub last_season: Vec<(i32, String, bool)>,
    pub sacked: bool,
}

fn level(c: f32, t: (f32, f32, f32, f32)) -> (&'static str, &'static str) {
    let (warn, ult, _, clear) = t;
    if c >= clear + 18.0 {
        ("Very secure", "good")
    } else if c >= clear {
        ("Secure", "good")
    } else if c >= warn {
        ("Under pressure", "ok")
    } else if c >= ult {
        ("At risk", "bad")
    } else {
        ("Critical", "bad")
    }
}

fn trait_word(v: u8, words: [&'static str; 3]) -> String {
    match v {
        0..=34 => words[0],
        35..=69 => words[1],
        _ => words[2],
    }
    .into()
}

/// Items waiting for the player: requests to answer, or a running ultimatum.
pub fn alerts(career: &Career) -> usize {
    let waiting = career.board.requests.iter().filter(|r| r.outcome == RequestOutcome::Pending && r.from.is_some()).count();
    waiting + usize::from(career.board.ultimatum.is_some() && !career.sacked)
}

pub fn view(world: &World, career: &Career) -> BoardView {
    let (patience, ambition, chair) = owner_traits(world, career);
    let c = confidence(career);
    let t = thresholds(world, career);
    let four_weeks = career.date.add_days(-28);
    let past = career.board.history.iter().rev().find(|(d, _)| *d <= four_weeks).map(|(_, v)| *v).or(career.board.history.first().map(|(_, v)| *v));
    let trend = past.map(|p| c - p).unwrap_or(0.0);
    let club = world.club(career.club_id);
    let (level_label, tone) = level(c, t);
    let judged = if sackable(career) {
        "you"
    } else if judges_manager(career) && club.map(|c| manager_of(world, c.id).is_some()).unwrap_or(false) {
        "manager"
    } else {
        "none"
    };
    let security_text = match (judged, career.board.stage) {
        _ if career.sacked => "You have been dismissed. You can apply for other jobs from the job market.".to_string(),
        ("you", Stage::Ultimatum) => "The board has given you an ultimatum. The next league results decide your job.".into(),
        ("you", Stage::Warned) => format!("You have had a formal warning. Get confidence back above {:.0}% to lift it.", t.3),
        ("you", _) if c < t.0 => "The board is losing patience. A formal warning is close.".into(),
        ("you", _) => "The board backs you.".into(),
        ("manager", _) if c < t.0 => "The board thinks the manager is failing. The decision is yours.".into(),
        ("manager", _) => "The board is content with the manager.".into(),
        _ => "You own and run the club: nobody can sack you. The board's mood still shows how the club sees the season.".into(),
    };

    let ultimatum = career.board.ultimatum.as_ref().map(|u| {
        let (played, points, _) = ultimatum_progress(world, career, u);
        UltimatumView { matches: u.matches, played, points, points_needed: u.points_needed }
    });

    // What the board looks at.
    let mut factors = Vec::new();
    if let Some(club) = club {
        let table = career.table(club.competition_id);
        let expected = career.clubs.get(&club.id).map(|c| c.expected_position).unwrap_or(0);
        if let Some(pos) = table.iter().position(|r| r.club_id == club.id).filter(|_| table.iter().any(|r| r.played > 0)) {
            let pos = pos as u8 + 1;
            let gap = i32::from(expected) - i32::from(pos);
            let tone = if gap >= 0 {
                "good"
            } else if gap >= -3 {
                "ok"
            } else {
                "bad"
            };
            factors.push(Factor { label: "League position".into(), value: format!("{} (expected {})", ordinal(pos), ordinal(expected)), tone: tone.into() });
        } else {
            factors.push(Factor { label: "League position".into(), value: format!("Expected {}", ordinal(expected)), tone: "ok".into() });
        }
        let mut recent: Vec<&super::Fixture> =
            career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club.id || f.away == club.id)).collect();
        recent.sort_by_key(|f| (f.date, f.id));
        let form: String = recent
            .iter()
            .rev()
            .take(5)
            .rev()
            .map(|f| match f.result.as_ref().and_then(|r| r.winner()) {
                Some(w) if (w == 0) == (f.home == club.id) => 'W',
                Some(_) => 'L',
                None => 'D',
            })
            .collect();
        if !form.is_empty() {
            let pts: u32 = form
                .chars()
                .map(|c| {
                    if c == 'W' {
                        3
                    } else if c == 'D' {
                        1
                    } else {
                        0
                    }
                })
                .sum();
            let tone = if pts * 5 >= 8 * form.len() as u32 {
                "good"
            } else if pts * 5 >= 4 * form.len() as u32 {
                "ok"
            } else {
                "bad"
            };
            factors.push(Factor { label: "Recent form".into(), value: form, tone: tone.into() });
        }
        let (pw, sw) = market::weekly_wages(world, club.id);
        let tone = if club.finances.balance < 0 {
            "bad"
        } else if pw + sw > club.finances.wage_budget_weekly {
            "ok"
        } else {
            "good"
        };
        factors.push(Factor { label: "Finances".into(), value: format!("{} in the bank", market::money(club.finances.balance)), tone: tone.into() });
    }

    let editable_now = career.seat.owner && editable(world, career) && !career.sacked;
    let size = club.and_then(|c| career.season.leagues.get(&c.competition_id)).map(|v| v.len() as u8).unwrap_or(20);
    let mut objectives = Vec::new();
    let (mut on, mut bad) = (0, 0);
    for o in &career.board.objectives {
        let (status, progress) = judge(world, career, o);
        match status {
            Status::OnCourse | Status::Met => on += 1,
            Status::AtRisk | Status::Failed => bad += 1,
            _ => {}
        }
        let (options, target) = match &o.kind {
            ObjectiveKind::League { target, .. } if editable_now => ((1..=size).map(|p| (p, format!("{} or higher", ordinal(p)))).collect(), *target),
            ObjectiveKind::Cup { competition_id, target } if editable_now => {
                let rounds = cup_rounds(career, *competition_id);
                (
                    (1..=rounds)
                        .map(|r| (r as u8, if r >= rounds { "Win the cup".to_string() } else { format!("Reach {}", cup_round_label(rounds, r)) }))
                        .collect(),
                    *target,
                )
            }
            ObjectiveKind::Youth { apps } if editable_now => {
                ([5u8, 10, 15, 20, 25, 30, 40].iter().map(|&n| (n, format!("{n} games"))).collect(), (*apps).min(255) as u8)
            }
            _ => (Vec::new(), 0),
        };
        objectives.push(ObjectiveView {
            id: o.id,
            title: title(world, career, o),
            importance: o.importance,
            importance_label: o.importance.label().into(),
            status,
            status_label: status.label().into(),
            progress,
            options,
            target,
        });
    }
    if !objectives.is_empty() {
        let tone = if bad == 0 {
            "good"
        } else if bad <= on {
            "ok"
        } else {
            "bad"
        };
        factors.push(Factor { label: "Objectives".into(), value: format!("{on} of {} on course", objectives.len()), tone: tone.into() });
    }

    let mut requests: Vec<RequestView> = career
        .board
        .requests
        .iter()
        .rev()
        .take(20)
        .map(|r| RequestView {
            id: r.id,
            date: r.date,
            from: match r.from {
                Some(s) => world.staff.iter().find(|x| x.id == s).map(|x| x.person.full_name()).unwrap_or_else(|| "The manager".into()),
                None => "You".into(),
            },
            kind: r.kind,
            amount: r.amount,
            granted: r.granted,
            outcome: r.outcome,
            reason: r.reason.clone(),
            reply: r.reply.clone(),
            waiting: r.outcome == RequestOutcome::Pending && r.from.is_some(),
        })
        .collect();
    requests.sort_by_key(|r| !r.waiting);
    let waiting = requests.iter().filter(|r| r.waiting).count();

    let can_request = sackable(career) && !career.sacked && career.board.stage != Stage::Ultimatum;
    let request_note = if career.seat.owner {
        "As owner you set the budgets yourself on the Club and money screen.".to_string()
    } else if !sackable(career) {
        "Only a manager or director asks the board for money.".into()
    } else if career.board.stage == Stage::Ultimatum {
        "The board will not discuss money while your job is under review.".into()
    } else {
        board_limit(world, career, BudgetKind::Transfer).1
    };

    let manager = if judges_manager(career) {
        club.and_then(|cl| manager_of(world, cl.id)).map(|m| {
            let weeks = m.contract.as_ref().map(|c| (career.date.days_until(c.expires) / 7).clamp(0, 26)).unwrap_or(0);
            ManagerView {
                id: m.id,
                name: m.person.full_name(),
                since: career.board.appointed,
                security: level_label.into(),
                tone: tone.into(),
                compensation: m.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0) * weeks,
            }
        })
    } else {
        None
    };
    let (pw, sw) = club.map(|c| market::weekly_wages(world, c.id)).unwrap_or_default();

    BoardView {
        chair,
        patience: trait_word(patience, ["Impatient", "Fair", "Patient"]),
        ambition: trait_word(ambition, ["Modest", "Steady", "Ambitious"]),
        confidence: c,
        trend,
        history: career.board.history.iter().rev().take(40).rev().copied().collect(),
        judged: judged.into(),
        security: if career.sacked { "Dismissed".into() } else { level_label.into() },
        security_tone: tone.into(),
        security_text,
        warn_at: t.0,
        ultimatum_at: t.1,
        sack_at: t.2,
        stage: career.board.stage,
        ultimatum,
        factors,
        objectives,
        objectives_editable: editable_now,
        can_request,
        request_note,
        cooldown_transfer: has_cooldown(career, BudgetKind::Transfer, None).unwrap_or(0),
        cooldown_wage: has_cooldown(career, BudgetKind::Wage, None).unwrap_or(0),
        transfer_budget: club.map(|c| c.finances.transfer_budget).unwrap_or(0),
        wage_budget: club.map(|c| c.finances.wage_budget_weekly).unwrap_or(0),
        wage_bill: pw + sw,
        balance: club.map(|c| c.finances.balance).unwrap_or(0),
        requests,
        waiting,
        can_sack: judges_manager(career) && manager.is_some() && !career.sacked,
        manager,
        notes: career.board.notes.iter().rev().take(15).cloned().collect(),
        ledger: career.board.ledger.iter().rev().take(20).cloned().collect(),
        last_season: career.board.last.clone(),
        sacked: career.sacked,
    }
}

/// One line for the assistant: objectives and job security.
pub fn summary(world: &World, career: &Career) -> String {
    let v = view(world, career);
    let objectives: Vec<String> = v.objectives.iter().map(|o| format!("{} ({})", lower_first(&o.title), o.status_label.to_lowercase())).collect();
    let mut s = format!("Board confidence is {}%. ", v.confidence.round());
    if v.judged == "you" {
        s.push_str(&format!("Your job security: {}. ", v.security.to_lowercase()));
    } else if let Some(m) = &v.manager {
        s.push_str(&format!("{}'s job security: {}. ", m.name, m.security.to_lowercase()));
    }
    if let Some(u) = &v.ultimatum {
        s.push_str(&format!("The board wants {} points from {} league games; you have {} from {}. ", u.points_needed, u.matches, u.points, u.played));
    }
    if !objectives.is_empty() {
        s.push_str(&format!("This season's objectives: {}.", objectives.join("; ")));
    }
    s
}
