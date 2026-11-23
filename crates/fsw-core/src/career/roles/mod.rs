//! The seats beyond owner and manager (phase 4): director of football,
//! club staff, footballer, agent and journalist. Every seat is a person in
//! the same world; the game hands that person's decisions to the player
//! and keeps simulating everyone else.

pub mod agent;
pub mod footballer;
pub mod journalist;
pub mod staff;
pub mod view;

use serde::{Deserialize, Serialize};

use crate::model::{Attributes, Id, Player, Position, StaffRole, World};
use crate::rng::Rng;
use crate::talk::Who;
use crate::worldgen::ability_for;

use super::{Career, SeasonRecord};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StaffJob {
    Coach,
    Scout,
    Physio,
    Analyst,
}

impl StaffJob {
    pub fn staff_role(self) -> StaffRole {
        match self {
            StaffJob::Coach => StaffRole::Coach,
            StaffJob::Scout => StaffRole::Scout,
            StaffJob::Physio => StaffRole::Physio,
            StaffJob::Analyst => StaffRole::Analyst,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            StaffJob::Coach => "First-team coach",
            StaffJob::Scout => "Chief scout",
            StaffJob::Physio => "Head physio",
            StaffJob::Analyst => "Performance analyst",
        }
    }
}

/// A seat that is one person rather than a club role.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PersonSeat {
    Staff { id: Id, job: StaffJob },
    Footballer { id: Id },
    Agent { id: Id },
    Journalist { id: Id },
}

impl PersonSeat {
    pub fn title(self) -> &'static str {
        match self {
            PersonSeat::Staff { job, .. } => job.title(),
            PersonSeat::Footballer { .. } => "Footballer",
            PersonSeat::Agent { .. } => "Agent",
            PersonSeat::Journalist { .. } => "Journalist",
        }
    }

    /// The person record the player occupies.
    pub fn who(self) -> Who {
        match self {
            PersonSeat::Staff { id, .. } => Who::Staff(id),
            PersonSeat::Footballer { id } => Who::Player(id),
            PersonSeat::Agent { id } => Who::Agent(id),
            PersonSeat::Journalist { id } => Who::Journalist(id),
        }
    }
}

/// What a training week works on, for a coach's squad or a footballer.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrainingFocus {
    #[default]
    Balanced,
    Attacking,
    Defending,
    Playmaking,
    Physical,
    Goalkeeping,
    /// Lighter sessions: players recover faster and get injured less.
    Fitness,
}

impl TrainingFocus {
    pub const ALL: [TrainingFocus; 7] = [
        TrainingFocus::Balanced,
        TrainingFocus::Attacking,
        TrainingFocus::Defending,
        TrainingFocus::Playmaking,
        TrainingFocus::Physical,
        TrainingFocus::Goalkeeping,
        TrainingFocus::Fitness,
    ];

    pub fn attributes(self) -> &'static [&'static str] {
        match self {
            TrainingFocus::Balanced => &["passing", "first_touch", "decisions", "positioning", "stamina", "teamwork", "composure", "work_rate"],
            TrainingFocus::Attacking => &["finishing", "dribbling", "first_touch", "off_ball", "composure", "long_shots"],
            TrainingFocus::Defending => &["tackling", "marking", "positioning", "heading", "concentration", "bravery"],
            TrainingFocus::Playmaking => &["passing", "vision", "decisions", "crossing", "first_touch", "teamwork"],
            TrainingFocus::Physical => &["pace", "acceleration", "stamina", "strength", "agility", "jumping"],
            TrainingFocus::Goalkeeping => &Attributes::GOALKEEPING,
            TrainingFocus::Fitness => &[],
        }
    }

    /// Whether this focus suits a player's position.
    pub fn suits(self, pos: Position) -> bool {
        match self {
            TrainingFocus::Goalkeeping => pos == Position::GK,
            TrainingFocus::Attacking | TrainingFocus::Playmaking | TrainingFocus::Defending => pos != Position::GK,
            _ => true,
        }
    }
}

/// One training gain: a point in an attribute from the focus, if the player
/// has room to grow. Returns the attribute's name.
pub(crate) fn train(p: &mut Player, focus: TrainingFocus, rng: &mut Rng) -> Option<&'static str> {
    let names = focus.attributes();
    if names.is_empty() || !focus.suits(p.position) || p.ability >= p.hidden.potential {
        return None;
    }
    let name = *rng.pick(names);
    let i = Attributes::NAMES.iter().position(|n| *n == name)?;
    let mut values = p.attributes.values();
    if values[i] >= 99 {
        return None;
    }
    values[i] += 1;
    p.attributes = Attributes::from_values(&values);
    p.ability = ability_for(p.position, &p.attributes).min(p.hidden.potential);
    Some(name)
}

/// One line of a season summary: ("Clients", "6").
pub type Line = (String, String);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoleSeason {
    pub year: i32,
    pub lines: Vec<Line>,
}

/// Everything the person seats keep between days.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RoleState {
    #[serde(default)]
    pub staff: staff::StaffState,
    #[serde(default)]
    pub footballer: footballer::FootballerState,
    #[serde(default)]
    pub agent: agent::AgentState,
    #[serde(default)]
    pub journalist: journalist::JournalistState,
    /// Season summaries for the seat (win conditions).
    #[serde(default)]
    pub seasons: Vec<RoleSeason>,
    /// Something needs the player's decision: stop the calendar.
    #[serde(default)]
    pub wake: bool,
}

/// The person record the player is, when the seat is a person.
pub fn me(career: &Career) -> Option<Who> {
    career.seat.person.map(|p| p.who())
}

/// Checks a seat can be taken at this club (the club is the "home" club of
/// the career: the employer, the footballer's club, or the club a
/// journalist or agent follows).
pub fn validate(world: &World, club_id: Id, seat: &super::Seat) -> Result<(), String> {
    let Some(person) = seat.person else {
        if !seat.at_club() {
            return Err("pick owner, director, manager or both".into());
        }
        return Ok(());
    };
    if seat.at_club() {
        return Err("a person seat cannot be combined with a club seat".into());
    }
    match person {
        PersonSeat::Staff { id, job } => {
            let s = world.staff.iter().find(|s| s.id == id).ok_or("unknown staff member")?;
            if s.club_id != Some(club_id) || s.role != job.staff_role() {
                return Err(format!("{} is not the {} at this club", s.person.full_name(), job.title().to_lowercase()));
            }
        }
        PersonSeat::Footballer { id } => {
            let p = world.player(id).ok_or("unknown player")?;
            if p.club_id != Some(club_id) {
                return Err(format!("{} does not play for this club", p.person.full_name()));
            }
        }
        PersonSeat::Agent { id } => {
            world.agents.iter().find(|a| a.id == id).ok_or("unknown agent")?;
        }
        PersonSeat::Journalist { id } => {
            world.journalists.iter().find(|j| j.id == id).ok_or("unknown journalist")?;
        }
    }
    Ok(())
}

/// The people a club seat can be taken by, for the new-career dialog.
pub fn staff_for(world: &World, club_id: Id, job: StaffJob) -> Option<Id> {
    let mut v: Vec<&crate::model::Staff> = world.club_staff(club_id).filter(|s| s.role == job.staff_role()).collect();
    v.sort_by(|a, b| b.reputation.cmp(&a.reputation).then(a.id.cmp(&b.id)));
    v.first().map(|s| s.id)
}

/// Sets up a new person seat and writes the welcome message.
pub(crate) fn on_start(world: &World, career: &mut Career) {
    let Some(person) = career.seat.person else {
        if career.seat.director && !career.seat.manager {
            let club = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();
            career.message(
                "Owner",
                "Welcome, director",
                format!(
                    "Welcome to {club}. You run recruitment, contracts and the wage structure; the manager picks the team. You can appoint a new manager from the Club screen. Keep the squad value up and wages under control."
                ),
            );
        }
        return;
    };
    match person {
        PersonSeat::Staff { id, job } => staff::start(world, career, id, job),
        PersonSeat::Footballer { id } => footballer::start(world, career, id),
        PersonSeat::Agent { id } => agent::start(world, career, id),
        PersonSeat::Journalist { id } => journalist::start(world, career, id),
    }
}

/// Daily upkeep for the seat, after the market and talk.
pub(crate) fn daily(world: &mut World, career: &mut Career) {
    let Some(person) = career.seat.person else { return };
    let weekly = career.date.weekday() == 0;
    match person {
        PersonSeat::Staff { id, job } => staff::daily(world, career, id, job, weekly),
        PersonSeat::Footballer { id } => footballer::daily(world, career, id, weekly),
        PersonSeat::Agent { id } => agent::daily(world, career, id, weekly),
        PersonSeat::Journalist { id } => journalist::daily(world, career, id, weekly),
    }
}

/// Whether `advance` stops today for a seat without its own match days.
pub(crate) fn stop_today(world: &World, career: &mut Career) -> bool {
    if std::mem::take(&mut career.role.wake) {
        return true;
    }
    match career.seat.person {
        Some(PersonSeat::Agent { .. }) => career.date.weekday() == 0,
        Some(PersonSeat::Footballer { id }) => world.player(id).is_some_and(|p| p.club_id.is_none()) && career.date.weekday() == 0,
        _ => false,
    }
}

/// True when the seat follows its club's matches (and so stops on match days).
pub(crate) fn follows_matches(career: &Career) -> bool {
    !matches!(career.seat.person, Some(PersonSeat::Agent { .. }))
}

/// Writes the season's summary for the seat, before the new season starts.
pub(crate) fn season_closed(world: &mut World, career: &mut Career, record: &SeasonRecord) {
    let lines: Vec<Line> = match career.seat.person {
        Some(PersonSeat::Staff { id, job }) => staff::season_closed(world, career, id, job, record),
        Some(PersonSeat::Footballer { id }) => footballer::season_closed(world, career, id, record),
        Some(PersonSeat::Agent { id }) => agent::season_closed(world, career, id),
        Some(PersonSeat::Journalist { id }) => journalist::season_closed(world, career, id),
        None if career.seat.director => director_lines(world, career),
        None => return,
    };
    let year = record.year;
    let body = lines.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(". ");
    career.message("Season review", &format!("Your {}–{} season", year, (year + 1) % 100), format!("{body}."));
    career.role.seasons.push(RoleSeason { year, lines });
}

/// The director is judged on squad value and the wage bill against income.
pub fn director_lines(world: &World, career: &Career) -> Vec<Line> {
    let club = career.club_id;
    let value: i64 = world.squad(club).map(|p| p.value).sum();
    let (pw, sw) = super::market::weekly_wages(world, club);
    let ledger = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
    let income = ledger.gate + ledger.tv + ledger.commercial + ledger.sponsorship + ledger.prize;
    let ratio = if income > 0 { (pw + sw) as f64 * 52.0 / income as f64 * 100.0 } else { 0.0 };
    vec![
        ("Squad value".into(), super::market::money(value)),
        ("Wage bill".into(), format!("{} a week", super::market::money(pw + sw))),
        ("Wages to revenue".into(), if income > 0 { format!("{ratio:.0}%") } else { "no income yet".into() }),
        ("Board confidence".into(), format!("{:.0}", career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(50.0))),
    ]
}

/// Live scores for the seat's home screen (the same lines as the season review).
pub fn scoreboard(world: &World, career: &Career) -> Vec<Line> {
    match career.seat.person {
        Some(PersonSeat::Staff { id, job }) => staff::lines(world, career, id, job),
        Some(PersonSeat::Footballer { id }) => footballer::lines(world, career, id),
        Some(PersonSeat::Agent { id }) => agent::lines(world, career, id),
        Some(PersonSeat::Journalist { id }) => journalist::lines(world, career, id),
        None if career.seat.director => director_lines(world, career),
        None => vec![],
    }
}
