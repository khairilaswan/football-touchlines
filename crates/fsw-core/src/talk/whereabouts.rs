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
    if let Some(s) = career.talk.summons.get(&who.key()) {
        if s.date == d && minute < s.until {
            return w(Some(s.place), &s.doing, Some(s.until));
        }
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

/// Current clock minute (defaults to 10:00 if the agenda clock is inactive).
pub fn current_minute(career: &Career) -> u16 {
    career.agenda.now.as_ref().map(|n| n.minute).unwrap_or(10 * 60)
}

/// Current agenda place for the manager (defaults to Office).
pub fn manager_place(career: &Career) -> Place {
    career.agenda.now.as_ref().map(|n| n.place).unwrap_or(Place::Office)
}

fn place_words(p: Place) -> &'static str {
    match p {
        Place::Office => "the Office",
        Place::TrainingGround => "the Training Ground",
        Place::Boardroom => "the Boardroom",
        Place::Academy => "the Academy",
        Place::PressRoom => "the Press Room",
        Place::Stadium => "the Stadium",
        Place::Hotel => "the team hotel",
        Place::Home => "home",
    }
}

/// Grounded 1-line whereabouts note for the NPC's prompt so they never hallucinate their location.
pub fn describe_now(world: &World, career: &Career, who: Who) -> Option<String> {
    let min = current_minute(career);
    let clock_str = crate::career::agenda::clock(min);
    let wb = whereabouts(world, career, who, min)?;
    let where_str = match wb.at {
        Some(p) => format!("at {} ({})", place_words(p), wb.doing.to_lowercase()),
        None => wb.doing.to_lowercase(),
    };
    let mgr_at = place_words(manager_place(career));
    Some(format!(
        "Right now it is {clock_str}. You are currently {where_str} (never invent a different location). The manager is currently at {mgr_at}."
    ))
}

/// Checks whether `who` can realistically be called in to meet right now.
pub fn can_summon(world: &World, career: &Career, who: Who) -> Result<(), String> {
    if !career.seat.at_club() {
        return Err("You are not currently at a club.".into());
    }
    let club = career.club_id;
    match who {
        Who::Staff(id) => {
            if !world.staff.iter().any(|s| s.id == id && s.club_id == Some(club)) {
                return Err("They do not work at your club.".into());
            }
        }
        Who::Player(id) => {
            let Some(p) = world.player(id) else { return Err("Unknown player.".into()) };
            if p.club_id != Some(club) || p.loan.is_some() {
                return Err("He is not currently at your club.".into());
            }
            if super::comms::on_leave(career, id) {
                return Err("He is currently away on leave.".into());
            }
        }
        _ => return Err("Only your club's staff and players can be called into the office.".into()),
    }
    let min = current_minute(career);
    if let Some(wb) = whereabouts(world, career, who, min) {
        let low = wb.doing.to_lowercase();
        if low.contains("away scouting") {
            return Err("He is away scouting a match today and cannot come in right now.".into());
        }
        if low.contains("away for the weekend") {
            return Err("They are away for the weekend.".into());
        }
    }
    Ok(())
}

/// Calls a club staff member or player in to `target` (Office, TrainingGround, or Boardroom)
/// and pins their whereabouts there for the next 2.5 hours.
pub fn summon(world: &World, career: &mut Career, who: Who, target: Place) -> Result<String, String> {
    can_summon(world, career, who)?;
    let dest = match target {
        Place::Office | Place::TrainingGround | Place::Boardroom | Place::Academy => target,
        _ => Place::Office,
    };
    let min = current_minute(career);
    let until = (min + 150).min(23 * 60);
    career.talk.summons.insert(
        who.key(),
        super::SummonOverride {
            date: career.date,
            place: dest,
            until,
            doing: format!("Meeting the manager at {}", place_words(dest)),
        },
    );
    if let Some(now) = career.agenda.now.as_mut() {
        if !now.day_over && now.minute + 10 < 23 * 60 {
            now.minute += 10;
        }
    }
    let person = super::name(world, career, who);
    Ok(format!("{person} came to {} — you are now speaking face to face.", place_words(dest)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{self, Seat};
    use crate::talk::chat::{self, Kind, NpcReply, Opening};
    use crate::talk::comms::{CommitStatus, Method, PromiseSpec, Subject};
    use crate::{generate, Pack};

    #[test]
    fn grounded_whereabouts_and_phone_summon_work_for_club_staff() {
        let pack = Pack::england();
        let mut w = generate(&pack, 77);
        let cid = w.clubs[0].id;
        let mut c = career::new_career(&mut w, cid, Seat::club(false, true)).unwrap();
        // Force a deterministic morning clock so staff are at work.
        if let Some(now) = c.agenda.now.as_mut() {
            now.minute = 10 * 60;
            now.place = Place::Office;
        }
        let staff = w
            .club_staff(cid)
            .find(|s| can_summon(&w, &c, Who::Staff(s.id)).is_ok())
            .expect("available club staff")
            .id;
        let note = describe_now(&w, &c, Who::Staff(staff)).expect("whereabouts note");
        assert!(note.contains("10:00"), "includes clock time: {note}");
        assert!(!note.to_lowercase().contains("gym"), "staff not at gym during office hours: {note}");

        let conv_id = chat::start_with(
            &w,
            &mut c,
            Kind::Staff { staff },
            Opening { method: Method::Phone, subject: Subject::General, urgent: false },
        )
        .unwrap();
        let ai = NpcReply {
            reply: "On my way to your office now, boss.".into(),
            changes: Some(serde_json::json!({ "summon": "office" })),
            ..NpcReply::default()
        };
        let v = chat::apply_led(&w, &mut c, conv_id, "Come to my office please", None, Some(ai), true).unwrap();
        assert_eq!(v.conv.method, Method::FaceToFace, "phone call transitions to face-to-face");
        let wb = whereabouts(&w, &c, Who::Staff(staff), current_minute(&c)).expect("overridden whereabouts");
        assert_eq!(wb.at, Some(Place::Office), "staff pinned to manager's office");
    }

    #[test]
    fn promising_to_bid_with_external_agent_logs_make_bid_promise() {
        let pack = Pack::england();
        let mut w = generate(&pack, 78);
        let cid = w.clubs[0].id;
        let mut c = career::new_career(&mut w, cid, Seat::club(false, true)).unwrap();
        let target = w
            .players
            .iter()
            .find(|p| p.club_id.is_some() && p.club_id != Some(cid) && p.agent_id.is_some())
            .expect("external player with agent")
            .id;
        let conv_id = chat::start(&w, &mut c, Kind::Agent { player: target }).unwrap();
        // Even if the local LLM omits changes.promise, saying "i will make a bid" logs MakeBid!
        let ai = NpcReply {
            reply: "Put a proper number on the table and we'll talk.".into(),
            changes: Some(serde_json::json!({ "relationship": 1 })),
            ..NpcReply::default()
        };
        chat::apply_led(&w, &mut c, conv_id, "i will make a bid", None, Some(ai), true).unwrap();
        assert!(
            c.talk.comms.commitments.iter().any(|cm| {
                cm.status == CommitStatus::Open && matches!(cm.spec, Some(PromiseSpec::MakeBid { player }) if player == target)
            }),
            "MakeBid promise should be logged and open"
        );
    }
}


