//! Where people are at a time of day. The squad and the coaches are at the
//! training ground in working hours (only in the morning the day after a
//! match), office staff at the office, directors in the boardroom, and in
//! the evening everyone follows their own plan: a player staying late for
//! extra work is still at the training ground at seven, one on a night out
//! is in town, most are at home.
//!
//! [`crate::career::agenda::people_at`] asks [`here`] for everyone it would
//! otherwise list, so this is what makes a visit at the wrong time of day
//! find an empty building. Match days are left to the agenda (the squad is
//! together at the ground or the hotel).

use serde::Serialize;

use super::life::{self, Activity};
use super::life_tune::{clock, SCOUT_AWAY};
use super::Who;
use crate::career::agenda::Place;
use crate::career::Career;
use crate::date::Date;
use crate::model::{SquadRole, StaffRole, World};
use crate::rng::hash_str;

/// Where someone is, and what they are doing there.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Whereabouts {
    /// A place the player can go to, or None when they are away from the club.
    pub at: Option<Place>,
    /// "Training", "Extra work on the pitch", "At home", "Out in town".
    pub doing: String,
    /// Until when, in minutes after midnight, if it ends today.
    pub until: Option<u16>,
}

fn w(at: Option<Place>, doing: &str, until: Option<u16>) -> Option<Whereabouts> {
    Some(Whereabouts { at, doing: doing.to_string(), until })
}

/// The club plays today.
fn match_day(career: &Career, d: Date) -> bool {
    let club = career.club_id;
    career.season.fixtures.iter().any(|f| f.date == d && (f.home == club || f.away == club))
}

/// The club played a competitive match yesterday.
fn day_after_match(career: &Career, d: Date) -> bool {
    let club = career.club_id;
    let y = d.add_days(-1);
    career.season.fixtures.iter().any(|f| f.date == y && (f.home == club || f.away == club) && f.kind != crate::career::FixtureKind::Friendly)
}

/// A fixed coin per person and day (the same answer all day).
fn coin(career: &Career, who: Who, d: Date, salt: &str) -> f64 {
    let h = hash_str(&format!("{}-{}-{salt}-{}", career.seed, who.key(), d));
    (h % 10_000) as f64 / 10_000.0
}

fn weekend(d: Date) -> bool {
    d.weekday() >= 5
}

/// Where `who` is at `minute` today. None means the usual rules apply (the
/// agenda decides: match days, people from other clubs, agents).
pub fn whereabouts(world: &World, career: &Career, who: Who, minute: u16) -> Option<Whereabouts> {
    let d = career.date;
    if !career.seat.at_club() || match_day(career, d) {
        return None;
    }
    let club = career.club_id;
    match who {
        Who::Player(id) => {
            let p = world.player(id).filter(|p| p.club_id == Some(club))?;
            if p.squad == SquadRole::Youth {
                return if (clock::TRAINING_IN()..clock::EVENING()).contains(&minute) {
                    w(Some(Place::Academy), "With the academy", Some(clock::EVENING()))
                } else {
                    w(None, "Away from the club", None)
                };
            }
            if p.loan.is_some() {
                return None;
            }
            let injured = career.players.get(&id).is_some_and(|s| s.injury_days > 0);
            if minute < clock::TRAINING_IN() {
                return w(None, "At home", Some(clock::TRAINING_IN()));
            }
            if minute < clock::EVENING() {
                if injured {
                    return w(Some(Place::TrainingGround), "Treatment with the physio", Some(clock::EVENING()));
                }
                if day_after_match(career, d) {
                    return if minute < clock::RECOVERY_DAY_OUT() {
                        w(Some(Place::TrainingGround), "Recovery session", Some(clock::RECOVERY_DAY_OUT()))
                    } else {
                        w(None, "Afternoon off after the match", Some(clock::EVENING()))
                    };
                }
                return w(Some(Place::TrainingGround), "Training", Some(clock::EVENING()));
            }
            evening(world, career, who, minute)
        }
        Who::Staff(id) => {
            let s = world.staff.iter().find(|s| s.id == id && s.club_id == Some(club))?;
            let role = s.role;
            let base = role.base();
            let board = matches!(
                role,
                StaffRole::ViceChairman
                    | StaffRole::ChiefExecutive
                    | StaffRole::FinanceDirector
                    | StaffRole::CommercialDirector
                    | StaffRole::NonExecutiveDirector
            );
            let (place, label, from, to) = if board {
                if weekend(d) {
                    return w(None, "Away for the weekend", None);
                }
                (Place::Boardroom, "At work", clock::OFFICE_IN(), clock::OFFICE_OUT())
            } else {
                match base {
                    StaffRole::Scout | StaffRole::Analyst => {
                        if base == StaffRole::Scout && !weekend(d) && coin(career, who, d, "scouting") < SCOUT_AWAY() && minute < clock::EVENING() {
                            return w(None, "Away scouting", None);
                        }
                        (Place::Office, "At his desk", clock::OFFICE_IN(), clock::OFFICE_OUT())
                    }
                    StaffRole::YouthCoach => (Place::Academy, "Coaching the youngsters", clock::TRAINING_IN(), clock::EVENING()),
                    StaffRole::Manager
                    | StaffRole::AssistantManager
                    | StaffRole::Coach
                    | StaffRole::GoalkeepingCoach
                    | StaffRole::FitnessCoach
                    | StaffRole::Physio => {
                        let doing = if day_after_match(career, d) && minute >= clock::RECOVERY_DAY_OUT() { "Reviewing the match" } else { "With the squad" };
                        (Place::TrainingGround, doing, clock::TRAINING_IN(), clock::EVENING())
                    }
                    _ => return None,
                }
            };
            if minute < from {
                return w(None, "Not in yet", Some(from));
            }
            if minute < to {
                return w(Some(place), label, Some(to));
            }
            if minute >= clock::EVENING() {
                if let Some(plan) = life::plan_for(career, who) {
                    if plan.a == Activity::ExtraWork && minute < clock::LATE_WORK_END() {
                        return w(Some(place), "Working late", Some(clock::LATE_WORK_END()));
                    }
                    return w(None, evening_label(plan.a), None);
                }
            }
            w(None, "Gone home", None)
        }
        Who::Owner(id) => {
            let c = world.club(club)?;
            if c.owner_id != id || career.seat.owner {
                return None;
            }
            if d.weekday() == 6 {
                return w(None, "Away for the weekend", None);
            }
            if (clock::OFFICE_IN()..clock::OFFICE_OUT()).contains(&minute) {
                w(Some(Place::Boardroom), "At the club", Some(clock::OFFICE_OUT()))
            } else {
                w(None, "Away from the club", None)
            }
        }
        Who::Journalist(_) => {
            if (clock::OFFICE_IN()..clock::OFFICE_OUT()).contains(&minute) {
                w(Some(Place::PressRoom), "Waiting for a story", Some(clock::OFFICE_OUT()))
            } else {
                w(None, "Filed for the day", None)
            }
        }
        _ => None,
    }
}

fn evening_label(a: Activity) -> &'static str {
    match a {
        Activity::Rest => "Resting at home",
        Activity::Family => "With his family",
        Activity::Hobby => "On a hobby",
        Activity::Gym => "In the gym",
        Activity::Recovery => "Recovery work",
        Activity::ExtraTraining => "Extra work on the pitch",
        Activity::NightOut => "Out in town",
        Activity::Social => "Out with teammates",
        Activity::Charity => "At a charity event",
        Activity::Media => "Doing an interview",
        Activity::Agent => "Meeting his agent",
        Activity::Study => "Studying at home",
        Activity::ExtraWork => "Working late",
        Activity::Personal => "Away on personal matters",
        Activity::Leisure => "Out and about",
    }
}

/// A player's evening, from his plan for tonight.
fn evening(world: &World, career: &Career, who: Who, minute: u16) -> Option<Whereabouts> {
    // Taken along by a teammate.
    if let Some((a, host)) = life::joined(career, who) {
        let doing = format!("{} with {}", evening_label(a), super::name(world, career, host));
        return Some(Whereabouts { at: None, doing, until: None });
    }
    let a = life::plan_for(career, who).map(|p| p.a).unwrap_or(Activity::Rest);
    match a {
        Activity::ExtraTraining if minute < clock::EXTRA_TRAINING_END() => {
            w(Some(Place::TrainingGround), "Extra work on the pitch", Some(clock::EXTRA_TRAINING_END()))
        }
        Activity::Gym if minute < clock::GYM_END() => w(Some(Place::TrainingGround), "In the gym", Some(clock::GYM_END())),
        Activity::Recovery if minute < clock::TREATMENT_END() => w(Some(Place::TrainingGround), "Recovery work", Some(clock::TREATMENT_END())),
        Activity::NightOut if minute < clock::NIGHT_OUT_FROM() => w(None, "Getting ready to go out", Some(clock::NIGHT_OUT_FROM())),
        Activity::ExtraTraining | Activity::Gym | Activity::Recovery => w(None, "Gone home", None),
        other => w(None, evening_label(other), None),
    }
}

/// True if `who` is at `at` at `minute` (true when the usual rules apply).
pub fn here(world: &World, career: &Career, who: Who, at: Place, minute: u16) -> bool {
    match whereabouts(world, career, who, minute) {
        None => true,
        Some(x) => x.at == Some(at),
    }
}

/// Everyone at the career's club and where they are now, for the page.
pub fn everyone(world: &World, career: &Career, minute: u16) -> Vec<(Who, Whereabouts)> {
    let club = career.club_id;
    let mut out = Vec::new();
    let mut add = |who: Who| {
        if let Some(x) = whereabouts(world, career, who, minute) {
            out.push((who, x));
        }
    };
    for s in world.club_staff(club) {
        if career.seat.manager && s.role == StaffRole::Manager {
            continue;
        }
        add(Who::Staff(s.id));
    }
    for p in world.squad(club).filter(|p| p.squad == SquadRole::Senior) {
        add(Who::Player(p.id));
    }
    out
}
