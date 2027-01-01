//! Where people are at a time of day.
//!
//! - First-team squad and coaching/medical staff are at the training ground in
//!   working hours (morning recovery only on the day after a match).
//! - Working executives (CEO, Finance/Commercial Directors), scouts, loan
//!   managers and analysts work from the club office.
//! - The Director of Football and Technical Director split their day between
//!   the training ground (mornings) and the club office (afternoons); analysts
//!   join the training ground for video review before and after matches.
//! - The boardroom is only occupied for board meetings and home matchdays;
//!   non-executive directors only come in for those.
//! - The press room is only occupied around press conferences, media spots,
//!   home matchdays, or club crises. Beat reporters otherwise work from the
//!   newsroom, occasionally dropping by the training ground gates, club office,
//!   or pubs in town.
//! - Owner presence follows their `involvement` and `interference`.
//! - In the evening, players and staff follow their personal plans: extra work
//!   keeps them at the club, while nights out, socialising, charity, media and
//!   agent meetings put them in town (`Place::Town`).

use serde::Serialize;

use super::life::{self, Activity};
use super::life_tune::{clock, SCOUT_AWAY};
use super::Who;
use crate::career::agenda::{self, Kind, Place, Status};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, SquadRole, StaffRole, World};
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

/// The club plays at home today, returning kick-off minute.
fn home_match_ko(career: &Career, d: Date) -> Option<u16> {
    let club = career.club_id;
    career.season.fixtures.iter().find(|f| f.date == d && f.home == club && !f.neutral).map(|f| f.ko())
}

/// The club plays tomorrow.
fn pre_match_day(career: &Career, d: Date) -> bool {
    match_day(career, d.add_days(1))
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

/// True when today is a non-match day with no active squad training sessions scheduled
/// (covers explicit +2MD auto rest days, date overrides, and weekly template rest days).
pub(crate) fn is_squad_rest_day(dp: &crate::career::training::DayPlan) -> bool {
    dp.match_today.is_none() && (dp.rest_day || !dp.hourly.iter().any(|s| s.is_active_player()))
}

/// Returns the planned hourly session at `minute` from a resolved `DayPlan`.
fn planned_hourly_session(
    dp: &crate::career::training::DayPlan,
    minute: u16,
) -> Option<crate::career::training::Session> {
    if is_squad_rest_day(dp) || dp.match_today.is_some() {
        return None;
    }
    let idx = crate::career::training::HOUR_STARTS
        .iter()
        .position(|&st| minute >= st && minute < st + 60)?;
    dp.hourly.get(idx).copied()
}

const LUNCH: &str = "Lunch in the canteen";

/// When lunch in the canteen ends, if the first team eats there at `minute`.
fn lunch_until(world: &World, career: &Career, dp: &crate::career::training::DayPlan, minute: u16) -> Option<u16> {
    let start = dp.lunch.filter(|start| (*start..*start + 60).contains(&minute))?;
    (crate::career::canteen::level(world, career, career.club_id) > 0).then_some(start + 60)
}

fn active_training_window_from_plan(dp: &crate::career::training::DayPlan, minute: u16) -> Option<u16> {
    if is_squad_rest_day(dp) || dp.match_today.is_some() {
        return None;
    }
    let mut blocks: Vec<(u16, u16)> = Vec::new();
    for (idx, &st) in crate::career::training::HOUR_STARTS.iter().enumerate() {
        if dp.hourly.get(idx).is_some_and(|s| s.is_active_player() && !s.is_meeting()) {
            let end = st + 60;
            if let Some(last) = blocks.last_mut() {
                if last.1 == st {
                    last.1 = end;
                    continue;
                }
            }
            blocks.push((st, end));
        }
    }
    blocks
        .into_iter()
        .find(|&(start, end)| minute >= start.saturating_sub(15) && minute < end)
        .map(|(_, end)| end)
}

/// Returns the end minute of the active squad pitch/field training block covering `minute`
/// (allowing a 15-minute pre-session arrival window), or `None` on rest days, matchdays,
/// closed indoor meetings, or outside active squad training hours.
pub fn active_training_window(world: &World, career: &Career, d: Date, minute: u16) -> Option<u16> {
    let dp = crate::career::training::day_plan(world, career, d);
    active_training_window_from_plan(&dp, minute)
}

/// True when an evening activity puts the person out in town.
fn is_town_activity(a: Activity) -> bool {
    matches!(
        a,
        Activity::NightOut | Activity::Social | Activity::Charity | Activity::Media | Activity::Agent | Activity::Leisure
    )
}

/// Whether the boardroom is currently active (board meeting window or home matchday hospitality).
pub fn boardroom_open(career: &Career, d: Date, minute: u16) -> Option<String> {
    for e in &career.agenda.entries {
        if e.date == d && e.kind == Kind::BoardMeeting && matches!(e.status, Status::Planned | Status::Done) {
            let start = e.start().saturating_sub(45);
            let end = e.start().saturating_add(e.kind.minutes().max(60) + 45);
            if minute >= start && minute <= end {
                return Some(format!("Board meeting ({})", agenda::clock(e.start())));
            }
        }
    }
    if let Some(ko) = home_match_ko(career, d) {
        if minute >= ko.saturating_sub(120) {
            return Some("Matchday hospitality".into());
        }
    }
    None
}

/// Whether the press room is currently active (press conference, media spot, home matchday, or club crisis).
pub fn press_room_open(world: &World, career: &Career, d: Date, minute: u16) -> Option<String> {
    for e in &career.agenda.entries {
        if e.date == d && matches!(e.kind, Kind::PressConference | Kind::MediaSpot) && matches!(e.status, Status::Planned | Status::Done) {
            let start = e.start().saturating_sub(60);
            let end = e.start().saturating_add(e.kind.minutes().max(45) + 60);
            if minute >= start && minute <= end {
                let label = if e.kind == Kind::MediaSpot { "Media interview" } else { "Press conference" };
                return Some(format!("{label} ({})", agenda::clock(e.start())));
            }
        }
    }
    if let Some(ko) = home_match_ko(career, d) {
        if minute >= ko.saturating_sub(90) {
            return Some("Matchday press".into());
        }
    }
    if agenda::crisis(world, career).is_some() && !weekend(d) && (12 * 60..16 * 60).contains(&minute) {
        return Some("Waiting for comment on club news".into());
    }
    None
}

/// The press pack (up to 4 journalists) who regularly cover this club.
/// Index 0 is the primary local beat reporter.
pub fn club_press_pack(world: &World, career: &Career) -> Vec<Id> {
    let club_name = world.club(career.club_id).map(|c| c.name.to_lowercase()).unwrap_or_default();
    let club_town = world.club(career.club_id).map(|c| c.town.to_lowercase()).unwrap_or_default();
    let mut scored: Vec<(u8, u8, u8, u64, Id)> = world
        .journalists
        .iter()
        .map(|j| {
            let nation_tier = super::press::journalist_nation_tier(world, career.club_id, j);
            let placeholder_pen = u8::from(
                crate::database::depth::is_placeholder_journalist_name(&j.person.last_name)
                    || crate::database::depth::is_placeholder_journalist_name(&j.person.first_name),
            );
            let b = j.beat.to_lowercase();
            let priority = if !club_name.is_empty() && b.contains(&club_name) {
                0
            } else if !club_town.is_empty() && b.contains(&club_town) {
                1
            } else {
                2
            };
            let tie = hash_str(&format!("beat-{}-{}", career.club_id, j.id));
            (placeholder_pen, nation_tier, priority, tie, j.id)
        })
        .collect();
    scored.sort_by_key(|&(ph, nt, p, t, _)| (ph, nt, p, t));
    scored.into_iter().take(4).map(|(_, _, _, _, id)| id).collect()
}

/// Agents currently relevant to the club (represent a club player or shortlisted target).
pub fn relevant_agents(world: &World, career: &Career) -> Vec<Id> {
    let club = career.club_id;
    let mut ids: Vec<Id> = Vec::new();
    for p in world.squad(club) {
        if let Some(a) = p.agent_id {
            if !ids.contains(&a) {
                ids.push(a);
            }
        }
    }
    for &pid in &career.market.shortlist {
        if let Some(a) = world.player(pid).and_then(|p| p.agent_id) {
            if !ids.contains(&a) {
                ids.push(a);
            }
        }
    }
    ids
}

/// Precomputed per-day/per-club lookup context so bulk whereabouts queries
/// (`agenda::everyone_at_cached`, `agenda::view_inner`, `phone::view`) avoid repeated
/// O(world) scans for `day_plan`, `club_press_pack`, `relevant_agents`,
/// `world.players`, and `world.staff`.
pub(crate) struct WhereaboutsCache<'a> {
    minute: u16,
    day_plan: crate::career::training::DayPlan,
    u21_day_plan: Option<crate::career::training::DayPlan>,
    pub(crate) press_pack: Vec<Id>,
    pub(crate) relevant_agents: Vec<Id>,
    pub(crate) club_players: Vec<&'a crate::model::Player>,
    pub(crate) club_staff_list: Vec<&'a crate::model::Staff>,
    pub(crate) club_board_list: Vec<&'a crate::model::Staff>,
    club_staff_by_id: std::collections::HashMap<Id, &'a crate::model::Staff>,
    pub(crate) club_board_ids: std::collections::HashSet<Id>,
    pub(crate) club_agent_ids: std::collections::HashSet<Id>,
    match_day: bool,
    pre_match_day: bool,
    day_after_match: bool,
    boardroom_open: Option<String>,
    press_room_open: Option<String>,
    active_training_window: Option<u16>,
}

impl<'a> WhereaboutsCache<'a> {
    pub(crate) fn new(world: &'a World, career: &Career, minute: u16) -> Self {
        let club = career.club_id;
        let d = career.date;
        let day_index = crate::career::training::DayPlanIndex::new(career);
        let day_plan = crate::career::training::day_plan_indexed(world, career, d, &day_index);
        let u21_day_plan = career
            .extra
            .develop
            .u21_training
            .is_some()
            .then(|| crate::career::training::team_day_plan(world, career, SquadRole::Reserve, d));
        let press_pack = club_press_pack(world, career);

        let club_players: Vec<&'a crate::model::Player> = world.squad(club).collect();
        let mut relevant_agents_list: Vec<Id> = Vec::new();
        let mut club_agent_ids: std::collections::HashSet<Id> = std::collections::HashSet::new();
        for p in &club_players {
            if let Some(a) = p.agent_id {
                if club_agent_ids.insert(a) {
                    relevant_agents_list.push(a);
                }
            }
        }
        for &pid in &career.market.shortlist {
            if let Some(a) = world.player(pid).and_then(|p| p.agent_id) {
                if !relevant_agents_list.contains(&a) {
                    relevant_agents_list.push(a);
                }
            }
        }

        let mut club_staff_list: Vec<&'a crate::model::Staff> = Vec::new();
        let mut club_board_list: Vec<&'a crate::model::Staff> = Vec::new();
        let mut club_staff_by_id: std::collections::HashMap<Id, &'a crate::model::Staff> = std::collections::HashMap::new();
        let mut club_board_ids: std::collections::HashSet<Id> = std::collections::HashSet::new();
        for s in &world.staff {
            if s.club_id == Some(club) {
                club_staff_by_id.insert(s.id, s);
                if s.role.is_board() {
                    club_board_ids.insert(s.id);
                    club_board_list.push(s);
                } else {
                    club_staff_list.push(s);
                }
            }
        }

        let match_day_flag = day_index.has_match_on(d);
        let pre_match_day_flag = day_index.has_match_on(d.add_days(1));
        let day_after_match_flag = day_after_match(career, d);
        let boardroom = boardroom_open(career, d, minute);
        let press_room = press_room_open(world, career, d, minute);
        let active_window = active_training_window_from_plan(&day_plan, minute);

        Self {
            minute,
            day_plan,
            u21_day_plan,
            press_pack,
            relevant_agents: relevant_agents_list,
            club_players,
            club_staff_list,
            club_board_list,
            club_staff_by_id,
            club_board_ids,
            club_agent_ids,
            match_day: match_day_flag,
            pre_match_day: pre_match_day_flag,
            day_after_match: day_after_match_flag,
            boardroom_open: boardroom,
            press_room_open: press_room,
            active_training_window: active_window,
        }
    }
}

/// Where `who` is at `minute` today. None means the usual rules apply (the
/// agenda decides: match days, people from other clubs, external visitors).
pub fn whereabouts(world: &World, career: &Career, who: Who, minute: u16) -> Option<Whereabouts> {
    whereabouts_inner(world, career, who, minute, None, None)
}

/// As [`whereabouts`]. Who asks about the whole squad gives today's `plan`, which takes long to work out.
pub(crate) fn whereabouts_on(
    world: &World,
    career: &Career,
    who: Who,
    minute: u16,
    plan: Option<&crate::career::training::DayPlan>,
) -> Option<Whereabouts> {
    whereabouts_inner(world, career, who, minute, plan, None)
}

/// Cached variant of [`whereabouts`] for bulk callers (`agenda`, `phone`) that query many people at once.
pub(crate) fn whereabouts_cached(
    world: &World,
    career: &Career,
    who: Who,
    minute: u16,
    cache: &WhereaboutsCache<'_>,
) -> Option<Whereabouts> {
    whereabouts_inner(world, career, who, minute, Some(&cache.day_plan), Some(cache))
}

fn whereabouts_inner(
    world: &World,
    career: &Career,
    who: Who,
    minute: u16,
    plan: Option<&crate::career::training::DayPlan>,
    cache: Option<&WhereaboutsCache<'_>>,
) -> Option<Whereabouts> {
    let d = career.date;
    if !career.seat.at_club() {
        return None;
    }
    if let Some(s) = career.talk.summons.get(&who.key()) {
        if s.date == d && minute < s.until {
            return w(Some(s.place), &s.doing, Some(s.until));
        }
    }
    let club = career.club_id;
    let is_match_day = cache.map_or_else(|| match_day(career, d), |c| c.match_day);
    let get_boardroom_open = || -> Option<String> {
        match cache {
            Some(c) if c.minute == minute => c.boardroom_open.clone(),
            _ => boardroom_open(career, d, minute),
        }
    };
    let get_press_room_open = || -> Option<String> {
        match cache {
            Some(c) if c.minute == minute => c.press_room_open.clone(),
            _ => press_room_open(world, career, d, minute),
        }
    };
    // On match days, players & first-team staff are handled by the matchday agenda,
    // while boardroom/press room/town still follow matchday hospitality & press rules.
    if is_match_day {
        return match who {
            Who::Owner(id) => {
                let c = world.club(club)?;
                if c.owner_id != id || career.seat.owner {
                    return None;
                }
                if let Some(reason) = get_boardroom_open() {
                    w(Some(Place::Boardroom), &reason, None)
                } else {
                    w(None, "Travelling for the match", None)
                }
            }
            Who::Staff(id) => {
                let s = match cache {
                    Some(c) => c.club_staff_by_id.get(&id).copied(),
                    None => world.staff_member(id).filter(|s| s.club_id == Some(club)),
                }?;
                if s.role.is_board() {
                    if let Some(reason) = get_boardroom_open() {
                        return w(Some(Place::Boardroom), &reason, None);
                    }
                    return w(None, "Away from the club", None);
                }
                None
            }
            Who::Journalist(id) => {
                let owned_pack;
                let pack: &[Id] = match cache {
                    Some(c) => &c.press_pack,
                    None => {
                        owned_pack = club_press_pack(world, career);
                        &owned_pack
                    }
                };
                if pack.contains(&id) {
                    if let Some(reason) = get_press_room_open() {
                        return w(Some(Place::PressRoom), &reason, None);
                    }
                }
                w(None, "Covering the matchday", None)
            }
            _ => None,
        };
    }

    let is_pre_match_day = || cache.map_or_else(|| pre_match_day(career, d), |c| c.pre_match_day);
    let is_day_after_match = || cache.map_or_else(|| day_after_match(career, d), |c| c.day_after_match);

    match who {
        Who::Player(id) => {
            let p = world.player(id).filter(|p| p.club_id == Some(club))?;
            if let Some((from, until, nation)) = career.intl.away.get(&id) {
                if d >= *from && d <= *until {
                    return w(None, &format!("Away on international duty ({nation})"), None);
                }
            }
            if super::comms::on_leave(career, id) {
                return w(None, "Away on personal leave", None);
            }
            if crate::career::academy::trains_in_academy(career, p) {
                return if (clock::TRAINING_IN()..clock::EVENING()).contains(&minute) {
                    w(Some(Place::Academy), "With the academy", Some(clock::EVENING()))
                } else {
                    w(None, "Away from the club", None)
                };
            }
            let injured = career.players.get(&id).is_some_and(|s| s.injury_days > 0);
            let b = career.training.daily_blocks;
            // The U21s follow the first team's plan until the manager gives them their own.
            let own_week = p.squad == crate::model::SquadRole::Reserve && career.extra.develop.u21_training.is_some();
            let own;
            let dp = if own_week {
                if let Some(u21) = cache.and_then(|c| c.u21_day_plan.as_ref()) {
                    u21
                } else if let Some(plan) = plan.filter(|_| cache.is_none()) {
                    plan
                } else {
                    own = crate::career::training::team_day_plan(world, career, p.squad, d);
                    &own
                }
            } else if let Some(c) = cache {
                &c.day_plan
            } else if let Some(plan) = plan {
                plan
            } else {
                own = crate::career::training::day_plan(world, career, d);
                &own
            };
            let rest_day = is_squad_rest_day(dp);
            let plan = life::plan_for_on(career, who, d);

            // If the player has an active personal plan covering this minute (e.g. rest day, midday errand, or excused clash), show it with transit/lateness.
            if let Some(pl) = plan {
                if pl.clash_status != life::ClashStatus::Cancelled
                    && (rest_day
                        || pl.clash_status == life::ClashStatus::Excused
                        || pl.start_min < b.afternoon_end)
                {
                    if let Some(pw) = player_plan_whereabouts(world, career, who, pl, minute, None) {
                        return Some(pw);
                    }
                }
            }

            if minute < b.morning_start {
                return w(None, "At home", Some(b.morning_start));
            }
            let squad_dp = cache.map(|c| &c.day_plan).or_else(|| (!own_week).then_some(dp));
            if rest_day && !injured {
                if minute < b.afternoon_end {
                    let rest_label = if dp.md_tag.as_deref() == Some("+2MD") {
                        "Squad rest day (+2MD)"
                    } else {
                        "Squad rest day"
                    };
                    return w(None, rest_label, Some(b.afternoon_end));
                }
                return evening_with_plan(world, career, who, minute, squad_dp);
            }
            if minute < b.afternoon_end {
                // The U21s eat later than the first team.
                let lunch = lunch_until(world, career, dp, minute).filter(|_| p.squad != crate::model::SquadRole::Reserve);
                if injured {
                    return match lunch {
                        Some(until) => w(Some(Place::TrainingGround), LUNCH, Some(until)),
                        None => w(Some(Place::TrainingGround), "Treatment with the physio", Some(b.afternoon_end)),
                    };
                }
                if is_day_after_match() && !own_week {
                    return if minute < b.morning_end {
                        w(Some(Place::TrainingGround), "Recovery session", Some(b.morning_end))
                    } else if coin(career, who, d, "recovery_town") < 0.25 {
                        w(Some(Place::Town), "Having lunch in town", Some(b.afternoon_end))
                    } else {
                        w(None, "Afternoon off after the match", Some(b.afternoon_end))
                    };
                }
                // Check if arriving late to club training from a midday personal errand.
                if let Some(pl) = plan {
                    if pl.club_late_minutes > 0 && pl.clash_status != life::ClashStatus::Cancelled {
                        let arrive = pl.end_min().saturating_add(pl.club_late_minutes);
                        if minute >= pl.end_min() && minute < arrive {
                            return w(
                                None,
                                &format!(
                                    "Travelling back to Training Ground — arriving {} ({}m late)",
                                    agenda::clock(arrive),
                                    pl.club_late_minutes
                                ),
                                Some(arrive),
                            );
                        }
                    }
                }
                if let Some(until) = lunch {
                    return w(Some(Place::TrainingGround), LUNCH, Some(until));
                }
                if minute < b.morning_end {
                    let doing = match planned_hourly_session(dp, minute) {
                        Some(crate::career::training::Session::Rest) => "Rest period at the training ground".to_string(),
                        Some(crate::career::training::Session::FreeEasy) => "Free & easy (lunch & recovery)".to_string(),
                        Some(crate::career::training::Session::StaffBriefing) => "Free between sessions".to_string(),
                        Some(s) => format!("{} session", s.name()),
                        None => "Morning training on the pitch".to_string(),
                    };
                    return w(Some(Place::TrainingGround), &doing, Some(b.morning_end));
                }
                if minute < b.afternoon_start {
                    let doing = match planned_hourly_session(dp, minute) {
                        Some(s) if s.is_active_player() => format!("{} session", s.name()),
                        _ => "Free & easy (lunch & recovery)".to_string(),
                    };
                    return w(Some(Place::TrainingGround), &doing, Some(b.afternoon_start));
                }
                let doing = match planned_hourly_session(dp, minute) {
                    Some(crate::career::training::Session::Rest) => "Rest period at the training ground".to_string(),
                    Some(crate::career::training::Session::FreeEasy) => "Free & easy (recovery)".to_string(),
                    Some(crate::career::training::Session::StaffBriefing) => "Free between sessions".to_string(),
                    Some(s) => format!("{} session", s.name()),
                    None => "Afternoon training session".to_string(),
                };
                return w(Some(Place::TrainingGround), &doing, Some(b.afternoon_end));
            }
            if !injured
                && !rest_day
                && (own_week || !is_day_after_match())
                && (b.extra_start..b.extra_end).contains(&minute)
                && planned_hourly_session(dp, minute).is_some_and(|s| s.is_active_player())
            {
                let doing = planned_hourly_session(dp, minute)
                    .map(|s| format!("Extra {} session", s.name().to_lowercase()))
                    .unwrap_or_else(|| "Extra training session".to_string());
                return w(Some(Place::TrainingGround), &doing, Some(b.extra_end));
            }
            evening_with_plan(world, career, who, minute, squad_dp)
        }
        Who::Staff(id) => {
            let s = match cache {
                Some(c) => c.club_staff_by_id.get(&id).copied(),
                None => world.staff_member(id).filter(|s| s.club_id == Some(club)),
            }?;
            let role = s.role;
            let base = role.base();

            // Board members: non-execs only come in for board meetings & matchdays;
            // working executives sit in the club office unless a board meeting is on.
            if role.is_board() {
                if let Some(reason) = get_boardroom_open() {
                    return w(Some(Place::Boardroom), &reason, None);
                }
                if matches!(role, StaffRole::ViceChairman | StaffRole::NonExecutiveDirector) {
                    return w(None, "Only attends board meetings", None);
                }
                if weekend(d) {
                    return w(None, "Away for the weekend", None);
                }
                if minute < clock::OFFICE_IN() {
                    return w(None, "Not in yet", Some(clock::OFFICE_IN()));
                }
                if minute < clock::OFFICE_OUT() {
                    let doing = match role {
                        StaffRole::ChiefExecutive => "Running club operations",
                        StaffRole::FinanceDirector => "Reviewing club accounts",
                        StaffRole::CommercialDirector => "Commercial & sponsor work",
                        _ => "At his desk",
                    };
                    return w(Some(Place::Office), doing, Some(clock::OFFICE_OUT()));
                }
                return staff_evening(career, who, Place::Office, minute);
            }

            // Director of Football & Technical Director split their day:
            // morning at the training ground, afternoon in the club office.
            if matches!(role, StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector) {
                if d.weekday() == 6 {
                    return w(None, "Away for the weekend", None);
                }
                if minute < clock::TRAINING_IN() {
                    return w(None, "Not in yet", Some(clock::TRAINING_IN()));
                }
                if minute < 12 * 60 + 30 {
                    return w(Some(Place::TrainingGround), "With the coaching staff", Some(12 * 60 + 30));
                }
                if minute < clock::OFFICE_OUT() {
                    return w(Some(Place::Office), "Football operations & deals", Some(clock::OFFICE_OUT()));
                }
                return staff_evening(career, who, Place::Office, minute);
            }

            // Analysts join the training ground on pre-match & day-after-match mornings for video review.
            if base == StaffRole::Analyst {
                let analyst_tg = is_pre_match_day() || is_day_after_match();
                if analyst_tg && (clock::TRAINING_IN()..14 * 60).contains(&minute) {
                    return w(Some(Place::TrainingGround), "Video review & match prep", Some(14 * 60));
                }
                if weekend(d) && !analyst_tg {
                    return w(None, "Away for the weekend", None);
                }
                if minute < clock::OFFICE_IN() {
                    return w(None, "Not in yet", Some(clock::OFFICE_IN()));
                }
                if minute < clock::OFFICE_OUT() {
                    return w(Some(Place::Office), "Analysing match data", Some(clock::OFFICE_OUT()));
                }
                return staff_evening(career, who, Place::Office, minute);
            }

            let owned_dp;
            let (place, label, from, to) = match base {
                StaffRole::Scout => {
                    if role == StaffRole::Scout && !weekend(d) && coin(career, who, d, "scouting") < SCOUT_AWAY() && minute < clock::EVENING() {
                        return w(None, "Away scouting", None);
                    }
                    if weekend(d) {
                        return w(None, "Away watching games", None);
                    }
                    let doing = match role {
                        StaffRole::ChiefScout => "Coordinating scouting reports",
                        StaffRole::LoanManager => "Checking on loaned-out players",
                        StaffRole::RecruitmentAnalyst => "Shortlist & recruitment data",
                        _ => "Writing scouting reports",
                    };
                    (Place::Office, doing.to_string(), clock::OFFICE_IN(), clock::OFFICE_OUT())
                }
                StaffRole::YouthCoach => {
                    let doing = if role == StaffRole::HeadOfYouthDevelopment {
                        "Overseeing the academy"
                    } else {
                        "Coaching the youngsters"
                    };
                    (Place::Academy, doing.to_string(), clock::TRAINING_IN(), clock::EVENING())
                }
                StaffRole::Physio => {
                    let b = career.training.daily_blocks;
                    (Place::TrainingGround, "In the treatment room".to_string(), b.morning_start, b.afternoon_end)
                }
                StaffRole::FitnessCoach => {
                    let b = career.training.daily_blocks;
                    let dp = match cache {
                        Some(c) => &c.day_plan,
                        None => match plan {
                            Some(p) => p,
                            None => {
                                owned_dp = crate::career::training::day_plan(world, career, d);
                                &owned_dp
                            }
                        },
                    };
                    let doing = if is_squad_rest_day(dp) {
                        if matches!(role, StaffRole::SportsScientist | StaffRole::HeadOfSportsScience) {
                            "Reviewing player load & recovery data (rest day)"
                        } else {
                            "Planning conditioning & recovery loads (rest day)"
                        }
                    } else if lunch_until(world, career, dp, minute).is_some() {
                        LUNCH
                    } else if matches!(role, StaffRole::SportsScientist | StaffRole::HeadOfSportsScience) {
                        "Monitoring load & gym work"
                    } else {
                        "Gym & conditioning"
                    };
                    (Place::TrainingGround, doing.to_string(), b.morning_start, b.afternoon_end)
                }
                StaffRole::Manager | StaffRole::AssistantManager | StaffRole::Coach | StaffRole::GoalkeepingCoach => {
                    let b = career.training.daily_blocks;
                    let dp = match cache {
                        Some(c) => &c.day_plan,
                        None => match plan {
                            Some(p) => p,
                            None => {
                                owned_dp = crate::career::training::day_plan(world, career, d);
                                &owned_dp
                            }
                        },
                    };
                    let doing = if is_squad_rest_day(dp) {
                        match role {
                            StaffRole::SetPieceCoach => "Studying opponent set pieces (rest day)".to_string(),
                            StaffRole::GoalkeepingCoach => "Reviewing goalkeeper footage (rest day)".to_string(),
                            StaffRole::AssistantManager => "Planning upcoming sessions (rest day)".to_string(),
                            _ => "Reviewing footage & planning sessions (rest day)".to_string(),
                        }
                    } else if is_day_after_match() && minute >= b.morning_end {
                        "Reviewing the match".to_string()
                    } else if let Some(sess) = planned_hourly_session(dp, minute) {
                        match sess {
                            crate::career::training::Session::Rest => "Planning & reviewing notes (rest period)".to_string(),
                            _ if lunch_until(world, career, dp, minute).is_some() => LUNCH.to_string(),
                            crate::career::training::Session::FreeEasy => "Between sessions (lunch & prep)".to_string(),
                            crate::career::training::Session::StaffBriefing => "In a staff briefing".to_string(),
                            crate::career::training::Session::PostMatchReview => "Leading post-match video review".to_string(),
                            crate::career::training::Session::GamePlanMeeting => "Leading game-plan meeting".to_string(),
                            crate::career::training::Session::SquadMeeting => "In the squad meeting".to_string(),
                            crate::career::training::Session::MatchPractice => "Running practice match".to_string(),
                            s if role == StaffRole::GoalkeepingCoach && s.is_active_player() => {
                                format!("Working with goalkeepers ({})", s.name().to_lowercase())
                            }
                            s if role == StaffRole::SetPieceCoach && s == crate::career::training::Session::SetPieces => {
                                "Leading the set pieces session".to_string()
                            }
                            s => {
                                let name_low = s.name().to_lowercase();
                                if name_low.ends_with("session") {
                                    format!("Running {name_low}")
                                } else {
                                    format!("Running {name_low} session")
                                }
                            }
                        }
                    } else if role == StaffRole::SetPieceCoach {
                        "Working on set pieces".to_string()
                    } else if role == StaffRole::GoalkeepingCoach {
                        "Drilling the goalkeepers".to_string()
                    } else {
                        "On the training pitch".to_string()
                    };
                    (Place::TrainingGround, doing, b.morning_start, b.afternoon_end)
                }
                _ => return None,
            };

            if minute < from {
                return w(None, "Not in yet", Some(from));
            }
            if minute < to {
                return w(Some(place), &label, Some(to));
            }
            if place == Place::TrainingGround {
                let b = career.training.daily_blocks;
                let extra_owned;
                let dp = match cache {
                    Some(c) => &c.day_plan,
                    None => match plan {
                        Some(p) => p,
                        None => {
                            extra_owned = crate::career::training::day_plan(world, career, d);
                            &extra_owned
                        }
                    },
                };
                if !is_squad_rest_day(dp)
                    && !is_day_after_match()
                    && (b.extra_start..b.extra_end).contains(&minute)
                    && planned_hourly_session(dp, minute).is_some_and(|s| s.is_active_player())
                {
                    let doing = planned_hourly_session(dp, minute)
                        .map(|s| format!("Running extra {} session", s.name().to_lowercase()))
                        .unwrap_or_else(|| "Running extra training session".to_string());
                    return w(Some(Place::TrainingGround), &doing, Some(b.extra_end));
                }
            }
            staff_evening(career, who, place, minute)
        }
        Who::Owner(id) => {
            let c = world.club(club)?;
            if c.owner_id != id || career.seat.owner {
                return None;
            }
            if let Some(reason) = get_boardroom_open() {
                return w(Some(Place::Boardroom), &reason, None);
            }
            let owner = world.owner(id);
            let involvement = owner.map(|o| o.involvement).unwrap_or(50);
            let interference = owner.map(|o| o.interference).unwrap_or(40);
            if !weekend(d) && (clock::OFFICE_IN()..clock::OFFICE_OUT()).contains(&minute) {
                let present_chance = if involvement >= 75 {
                    0.72
                } else if involvement >= 45 {
                    0.35
                } else {
                    0.10
                };
                if coin(career, who, d, "owner_in") < present_chance {
                    // Option A: Owner only visits the training ground to watch training when an active
                    // squad training session is genuinely scheduled at this time (never on rest days).
                    if interference >= 65 && coin(career, who, d, "owner_tg") < 0.40 {
                        let window = match cache {
                            Some(c) if c.minute == minute => c.active_training_window,
                            Some(c) => active_training_window_from_plan(&c.day_plan, minute),
                            None => active_training_window(world, career, d, minute),
                        };
                        if let Some(session_end) = window {
                            return w(Some(Place::TrainingGround), "Watching training closely", Some(session_end));
                        }
                    }
                    return w(Some(Place::Office), "Visiting the club office", Some(clock::OFFICE_OUT()));
                }
                return w(None, "Away on other business", None);
            }
            if (clock::EVENING()..21 * 60 + 30).contains(&minute) && involvement >= 65 && coin(career, who, d, "owner_town") < 0.15 {
                return w(Some(Place::Town), "Dining in town", Some(21 * 60 + 30));
            }
            w(None, "Away from the club", None)
        }
        Who::Journalist(id) => {
            let owned_pack;
            let pack: &[Id] = match cache {
                Some(c) => &c.press_pack,
                None => {
                    owned_pack = club_press_pack(world, career);
                    &owned_pack
                }
            };
            if pack.contains(&id) {
                if let Some(reason) = get_press_room_open() {
                    return w(Some(Place::PressRoom), &reason, None);
                }
            }
            let is_beat = pack.first() == Some(&id);
            let persistence = world.journalist(id).map(|j| f64::from(j.persistence) / 100.0).unwrap_or(0.5);
            if is_beat {
                if is_pre_match_day() && (9 * 60 + 30..12 * 60).contains(&minute) {
                    return w(Some(Place::TrainingGround), "Waiting by the training ground gates", Some(12 * 60));
                }
                if !weekend(d) && (10 * 60..13 * 60).contains(&minute) && coin(career, who, d, "beat_office") < 0.22 + persistence * 0.15 {
                    return w(Some(Place::Office), "Dropping by for a quick word", Some(13 * 60));
                }
                if (clock::EVENING()..21 * 60 + 30).contains(&minute) && coin(career, who, d, "beat_town") < 0.35 {
                    return w(Some(Place::Town), "At a pub in town, looking for a lead", Some(21 * 60 + 30));
                }
            } else if pack.contains(&id) && (clock::EVENING()..21 * 60 + 30).contains(&minute) && coin(career, who, d, "press_town") < 0.15 {
                return w(Some(Place::Town), "Having a drink in town", Some(21 * 60 + 30));
            }
            if (clock::OFFICE_IN()..clock::OFFICE_OUT()).contains(&minute) {
                w(None, "At the newsroom", None)
            } else {
                w(None, "Filed for the day", None)
            }
        }
        Who::Agent(id) => {
            // One of them is in town on about one day in three, however many there are.
            let owned_agents;
            let agents: &[Id] = match cache {
                Some(c) => &c.relevant_agents,
                None => {
                    owned_agents = relevant_agents(world, career);
                    &owned_agents
                }
            };
            if agents.contains(&id) && (12 * 60..20 * 60).contains(&minute) && coin(career, who, d, "agent_town") < (0.35 / agents.len() as f64).min(0.18) {
                return w(Some(Place::Town), "At a café in town", Some(20 * 60));
            }
            w(None, "Working the phones", None)
        }
        _ => None,
    }
}

fn staff_evening(career: &Career, who: Who, work_place: Place, minute: u16) -> Option<Whereabouts> {
    if minute >= clock::EVENING() {
        if let Some(plan) = life::plan_for(career, who) {
            if plan.a == Activity::ExtraWork && minute < clock::LATE_WORK_END() {
                return w(Some(work_place), "Working late", Some(clock::LATE_WORK_END()));
            }
            if is_town_activity(plan.a) && minute < 22 * 60 {
                if plan.a == Activity::NightOut && minute < clock::NIGHT_OUT_FROM() {
                    return w(None, "Getting ready to go out", Some(clock::NIGHT_OUT_FROM()));
                }
                return w(Some(Place::Town), evening_label(plan.a), Some(22 * 60));
            }
            return w(None, evening_label(plan.a), None);
        }
    }
    w(None, "Gone home", None)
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
        Activity::Leisure => "Out and about in town",
    }
}

/// Resolves exact transit and activity whereabouts for a player's scheduled `Plan`.
fn player_plan_whereabouts(
    world: &World,
    career: &Career,
    _who: Who,
    plan: &life::Plan,
    minute: u16,
    prev_end: Option<u16>,
) -> Option<Whereabouts> {
    if plan.clash_status == life::ClashStatus::Cancelled {
        return None;
    }
    let end = plan.end_min();
    let travel = agenda::local_minutes(Place::TrainingGround, plan.place);
    let arrive = plan.start_min.saturating_add(plan.late_minutes);
    let depart = prev_end.unwrap_or_else(|| plan.start_min.saturating_sub(travel));
    if travel > 0 && minute >= depart && minute < arrive && arrive <= end {
        let doing = if plan.late_minutes > 0 {
            format!(
                "Travelling to {} — arriving {} ({}m late)",
                plan.place.title(),
                agenda::clock(arrive),
                plan.late_minutes
            )
        } else {
            format!("Travelling to {}", plan.place.title())
        };
        return w(None, &doing, Some(arrive));
    }
    if minute >= arrive && minute < end {
        let base_doing = if let Some(host) = plan.host {
            format!("{} with {}", evening_label(plan.a), super::name(world, career, host))
        } else {
            evening_label(plan.a).to_string()
        };
        let doing = if plan.late_minutes > 0 {
            format!("{base_doing} ({}m late)", plan.late_minutes)
        } else {
            base_doing
        };
        let at = match plan.place {
            Place::Home => None,
            p => Some(p),
        };
        return Some(Whereabouts { at, doing, until: Some(end) });
    }
    None
}

/// A player's evening, from his plan for tonight (respecting 1h/2h/3h timing and travel buffers).
fn evening_with_plan(
    world: &World,
    career: &Career,
    who: Who,
    minute: u16,
    plan_hint: Option<&crate::career::training::DayPlan>,
) -> Option<Whereabouts> {
    if let Some(plan) = life::plan_for(career, who) {
        if plan.clash_status == life::ClashStatus::Cancelled {
            return w(None, "Resting at home", None);
        }
        let owned;
        let dp = match plan_hint {
            Some(p) => p,
            None => {
                owned = crate::career::training::day_plan(world, career, career.date);
                &owned
            }
        };
        let prev_end = if is_squad_rest_day(dp) || dp.match_today.is_some() {
            None
        } else {
            crate::career::training::HOUR_STARTS
                .iter()
                .enumerate()
                .filter_map(|(i, &st)| dp.hourly.get(i).filter(|s| s.is_active_player()).map(|_| st + 60))
                .filter(|&e| e <= plan.start_min)
                .max()
        };
        if let Some(pw) = player_plan_whereabouts(world, career, who, plan, minute, prev_end) {
            return Some(pw);
        }
        if minute < plan.start_min {
            return w(None, "Getting ready", Some(plan.start_min));
        }
        return w(None, "Gone home", None);
    }
    // Fallback if no plan exists yet.
    if let Some((a, host)) = life::joined(career, who) {
        let doing = format!("{} with {}", evening_label(a), super::name(world, career, host));
        let at = if is_town_activity(a) && minute < 22 * 60 + 30 && (a != Activity::NightOut || minute >= clock::NIGHT_OUT_FROM()) {
            Some(Place::Town)
        } else {
            None
        };
        return Some(Whereabouts { at, doing, until: at.map(|_| 22 * 60 + 30) });
    }
    w(None, "Resting at home", None)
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
    let cache = WhereaboutsCache::new(world, career, minute);
    let mut out = Vec::new();
    let mut add = |who: Who| {
        if let Some(x) = whereabouts_cached(world, career, who, minute, &cache) {
            out.push((who, x));
        }
    };
    for s in &cache.club_staff_list {
        if career.seat.manager && s.role == StaffRole::Manager {
            continue;
        }
        add(Who::Staff(s.id));
    }
    for s in &cache.club_board_list {
        add(Who::Staff(s.id));
    }
    for p in cache.club_players.iter().filter(|p| p.squad == SquadRole::Senior) {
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
        Place::Town => "town",
        Place::Hotel => "the team hotel",
        Place::Home => "home",
    }
}

fn at_place_words(p: Place) -> &'static str {
    match p {
        Place::Town => "in town",
        Place::Home => "at home",
        Place::Office => "at the Office",
        Place::TrainingGround => "at the Training Ground",
        Place::Boardroom => "in the Boardroom",
        Place::Academy => "at the Academy",
        Place::PressRoom => "in the Press Room",
        Place::Stadium => "at the Stadium",
        Place::Hotel => "at the team hotel",
    }
}

/// Natural phrase for where the manager is right now, including actual stadium name
/// and away-trip town when travelling.
pub fn manager_location_phrase(world: &World, career: &Career) -> String {
    let place = manager_place(career);
    let away_town = career.agenda.now.as_ref().and_then(|n| n.away.as_ref()).map(|s| s.town.as_str());
    match (place, away_town) {
        (Place::Stadium, Some(town)) => {
            if let Some(f) = super::today_fixture(career) {
                if let Some(st) = world.club(f.home).and_then(|c| world.stadium(c.stadium_id)) {
                    return format!("at {} (away in {town})", st.name);
                }
            }
            format!("at the stadium in {town}")
        }
        (Place::Stadium, None) => {
            if let Some(st) = world.club(career.club_id).and_then(|c| world.stadium(c.stadium_id)) {
                return format!("at {} (home stadium)", st.name);
            }
            "at the Stadium".into()
        }
        (Place::Hotel, Some(town)) => format!("at the team hotel in {town}"),
        (p, Some(town)) => format!("{} (in {town})", at_place_words(p)),
        (p, None) => at_place_words(p).to_string(),
    }
}

fn part_of_day(minute: u16) -> &'static str {
    match crate::career::agenda::Slot::at(minute) {
        crate::career::agenda::Slot::Morning => "morning",
        crate::career::agenda::Slot::Afternoon => "afternoon",
        crate::career::agenda::Slot::Evening => "evening",
    }
}

/// Grounded 1-line date/clock/manager-location header for scenes without NPC whereabouts.
pub fn now_clock_line(world: &World, career: &Career) -> String {
    let min = current_minute(career);
    let clock_str = crate::career::agenda::clock(min);
    let part = part_of_day(min);
    let date_str = super::date_with_weekday(career.date);
    let mgr_at = manager_location_phrase(world, career);
    format!("Right now it is {date_str}, {clock_str} ({part}). The manager is currently {mgr_at}.")
}

/// Returns the scheduled hourly training session at `minute` today (respecting per-date overrides).
pub fn active_hourly_session(career: &Career, minute: u16) -> Option<crate::career::training::Session> {
    let idx = crate::career::training::HOUR_STARTS
        .iter()
        .position(|&st| minute >= st && minute < st + 60)?;
    if let Some(custom) = career.training.date_overrides.get(&career.date) {
        if let Some(&sess) = custom.get(idx) {
            return Some(sess);
        }
    }
    let wd = usize::from(career.date.weekday()) % 7;
    career.training.hourly.get(wd).and_then(|row| row.get(idx)).copied()
}

/// Concise 1-line summary of today's remaining scheduled training sessions and booked diary events.
pub fn today_schedule_summary(world: &World, career: &Career) -> Option<String> {
    let min = current_minute(career);
    let mut items: Vec<(u16, String)> = Vec::new();

    // Remaining active training sessions today (skipped on matchday; explicitly noted on rest days).
    if !match_day(career, career.date) {
        let dp = crate::career::training::day_plan(world, career, career.date);
        if is_squad_rest_day(&dp) {
            items.push((0, "Squad rest day (no team training session today)".to_string()));
        } else {
            for (idx, &st) in crate::career::training::HOUR_STARTS.iter().enumerate() {
                if st + 60 <= min {
                    continue;
                }
                if let Some(&sess) = dp.hourly.get(idx) {
                    if !matches!(sess, crate::career::training::Session::Rest | crate::career::training::Session::FreeEasy) {
                        let tag = if min >= st && min < st + 60 { "now" } else { "" };
                        let label = if tag.is_empty() {
                            format!("{} {}", agenda::clock(st), sess.name())
                        } else {
                            format!("{} {} (now)", agenda::clock(st), sess.name())
                        };
                        items.push((st, label));
                    }
                }
            }
        }
    }

    // Remaining booked club diary entries today (press conferences, board/team/staff meetings, trips).
    for e in &career.agenda.entries {
        if e.date == career.date && e.status == Status::Planned {
            let st = e.start();
            if st + e.kind.minutes().max(30) > min && !matches!(e.kind, Kind::Training | Kind::Office | Kind::DayOff) {
                let title = if e.invitees.len() == 1 {
                    format!("{} {} ({})", agenda::clock(st), e.title(), super::name(world, career, e.invitees[0]))
                } else {
                    format!("{} {}", agenda::clock(st), e.title())
                };
                items.push((st, title));
            }
        }
    }

    if items.is_empty() {
        return None;
    }
    items.sort_by_key(|(t, _)| *t);
    items.dedup_by(|a, b| a.1 == b.1);
    let shown: Vec<String> = items.into_iter().take(4).map(|(_, s)| s).collect();
    Some(format!("Today's schedule from now: {}.", shown.join(", ")))
}

/// Concise, resolved 1-line summary of tomorrow's schedule (using `training::day_plan`
/// so matchdays, +1MD recovery, +2MD rest days, and date overrides are always accurate).
pub fn tomorrow_schedule_summary(world: &World, career: &Career, after_today_match: bool) -> String {
    let tomorrow = career.date.add_days(1);
    let dp = crate::career::training::day_plan(world, career, tomorrow);
    let prefix = if after_today_match {
        "Today's match is finished. Tomorrow's post-match schedule"
    } else {
        "Tomorrow's scheduled training"
    };
    if let Some(m) = &dp.match_today {
        return format!("{prefix}: MATCHDAY ({m}) — no regular training session.");
    }
    if is_squad_rest_day(&dp) {
        return format!("{prefix}: Squad rest day (no team training).");
    }
    let mut sessions: Vec<String> = Vec::new();
    for (idx, &st) in crate::career::training::HOUR_STARTS.iter().enumerate() {
        if let Some(&sess) = dp.hourly.get(idx) {
            if !matches!(sess, crate::career::training::Session::Rest | crate::career::training::Session::FreeEasy) {
                let lbl = format!("{} {}", agenda::clock(st), sess.name());
                if !sessions.contains(&lbl) {
                    sessions.push(lbl);
                }
            }
        }
    }
    if sessions.is_empty() {
        format!("{prefix}: Squad rest day (no team training).")
    } else {
        let shown: Vec<String> = sessions.into_iter().take(4).collect();
        format!("{prefix}: {}.", shown.join(", "))
    }
}

fn comms_place_phrase(world: &World, career: &Career, place: super::comms::Place) -> String {
    use super::comms::Place as CP;
    let away_town = career.agenda.now.as_ref().and_then(|n| n.away.as_ref()).map(|s| s.town.as_str());
    match place {
        CP::Office => "at the Club Office".into(),
        CP::TrainingGround => "at the Training Ground".into(),
        CP::Stadium => {
            if let Some(f) = super::today_fixture(career) {
                if let Some(st) = world.club(f.home).and_then(|c| world.stadium(c.stadium_id)) {
                    if let Some(town) = away_town {
                        return format!("at {} (away in {town})", st.name);
                    }
                    return format!("at {} (home stadium)", st.name);
                }
            }
            if let Some(st) = world.club(career.club_id).and_then(|c| world.stadium(c.stadium_id)) {
                return format!("at {} (home stadium)", st.name);
            }
            "at the Stadium".into()
        }
        CP::Town => match away_town {
            Some(town) => format!("in town ({town})"),
            None => "in town".into(),
        },
        CP::Away => match away_town {
            Some(town) => format!("away from the club (in {town})"),
            None => "away from the club".into(),
        },
    }
}

/// Conversation-aware NOW header:
/// - For face-to-face talks, `conv_place` is the ground truth so the NPC and manager are
///   always placed in the same room (eliminating `conv.place` vs routine `whereabouts` conflicts).
/// - For remote talks (Phone / KickChat), delegates to `describe_now` so both the NPC's
///   and the manager's separate locations are grounded accurately.
pub fn describe_for_conv(world: &World, career: &Career, who: Who, conv_place: super::comms::Place, face_to_face: bool) -> String {
    if !face_to_face {
        return describe_now(world, career, who).unwrap_or_else(|| now_clock_line(world, career));
    }
    let min = current_minute(career);
    let clock_str = crate::career::agenda::clock(min);
    let part = part_of_day(min);
    let date_str = super::date_with_weekday(career.date);
    let room_phrase = comms_place_phrase(world, career, conv_place);

    // Preserve relevant current activity context (matchday build-up or active session) without contradicting the room.
    let activity = if let Some(f) = super::today_fixture(career) {
        let club = career.club_id;
        let opp_id = if f.home == club { f.away } else { f.home };
        let opp = world.club(opp_id).map(|c| c.name.as_str()).unwrap_or("the opposition");
        let ko = f.ko();
        let ko_str = crate::career::tv::clock(ko);
        if f.result.is_some() {
            Some(format!("post-match after today's game against {opp}"))
        } else if min + 90 >= ko {
            Some(format!("in matchday build-up for today's game against {opp}, kick-off {ko_str}"))
        } else if f.home == club && !f.neutral {
            Some(format!("preparing for today's HOME game against {opp}, kick-off {ko_str}"))
        } else {
            Some(format!("preparing for today's AWAY game against {opp}, kick-off {ko_str}"))
        }
    } else if let Some(wb) = whereabouts(world, career, who, min) {
        let same_place = matches!(
            (conv_place, wb.at),
            (super::comms::Place::Office, Some(Place::Office | Place::Boardroom))
                | (super::comms::Place::TrainingGround, Some(Place::TrainingGround | Place::Academy))
                | (super::comms::Place::Stadium, Some(Place::Stadium | Place::PressRoom))
                | (super::comms::Place::Town, Some(Place::Town))
        );
        if same_place {
            Some(wb.doing.to_lowercase())
        } else {
            None
        }
    } else {
        None
    };

    let rest_day_note = if super::today_fixture(career).is_none()
        && is_squad_rest_day(&crate::career::training::day_plan(world, career, career.date))
    {
        " Today is a squad rest day — there is NO team training session and the first-team squad is off."
    } else {
        ""
    };

    match activity {
        Some(act) => format!(
            "Right now it is {date_str}, {clock_str} ({part}). You are right here face to face with the manager {room_phrase} ({act}; never invent a different location).{rest_day_note}"
        ),
        None => format!(
            "Right now it is {date_str}, {clock_str} ({part}). You are right here face to face with the manager {room_phrase} (never invent a different location).{rest_day_note}"
        ),
    }
}

/// Grounded 1-line whereabouts note for the NPC's prompt so they never hallucinate their time or location
/// (including on matchdays, where `whereabouts()` defers to the matchday agenda).
pub fn describe_now(world: &World, career: &Career, who: Who) -> Option<String> {
    let min = current_minute(career);
    let clock_str = crate::career::agenda::clock(min);
    let part = part_of_day(min);
    let date_str = super::date_with_weekday(career.date);
    let mgr_at = manager_location_phrase(world, career);
    let rest_day_note = if super::today_fixture(career).is_none()
        && is_squad_rest_day(&crate::career::training::day_plan(world, career, career.date))
    {
        " Today is a squad rest day — there is NO team training session and the first-team squad is off."
    } else {
        ""
    };

    if let Some(wb) = whereabouts(world, career, who, min) {
        let where_str = match wb.at {
            Some(Place::Stadium) => {
                if let Some(st) = world.club(career.club_id).and_then(|c| world.stadium(c.stadium_id)) {
                    format!("at {} ({})", st.name, wb.doing.to_lowercase())
                } else {
                    format!("{} ({})", at_place_words(Place::Stadium), wb.doing.to_lowercase())
                }
            }
            Some(p) => format!("{} ({})", at_place_words(p), wb.doing.to_lowercase()),
            None => wb.doing.to_lowercase(),
        };
        return Some(format!(
            "Right now it is {date_str}, {clock_str} ({part}). You are currently {where_str} (never invent a different location). The manager is currently {mgr_at}.{rest_day_note}"
        ));
    }

    // Matchday fallback: players & first-team staff are handled by the matchday agenda,
    // so ground them explicitly in today's fixture venue, kick-off phase, and clock.
    if let Some(f) = super::today_fixture(career) {
        let club = career.club_id;
        let insider = match who {
            Who::Player(id) => world.player(id).is_some_and(|p| p.club_id == Some(club)),
            Who::Staff(id) => world.staff.iter().any(|s| s.id == id && s.club_id == Some(club)),
            _ => false,
        };
        if insider {
            let opp_id = if f.home == club { f.away } else { f.home };
            let opp = world.club(opp_id).map(|c| c.name.as_str()).unwrap_or("the opposition");
            let venue = world
                .club(f.home)
                .and_then(|c| world.stadium(c.stadium_id))
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "the stadium".into());
            let ko = f.ko();
            let ko_str = crate::career::tv::clock(ko);
            let where_str = if f.result.is_some() {
                format!("at {venue} (post-match after today's game against {opp})")
            } else if min + 90 >= ko {
                format!("at {venue} (in the dressing room / matchday warm-up for today's game against {opp}, kick-off {ko_str})")
            } else if f.home == club && !f.neutral {
                format!("at {venue} with the matchday group (pre-match build-up for today's HOME game against {opp}, kick-off {ko_str})")
            } else {
                format!("with the travelling matchday squad for today's AWAY game at {venue} against {opp} (kick-off {ko_str})")
            };
            return Some(format!(
                "Right now it is {date_str}, {clock_str} ({part}). You are currently {where_str} (never invent a different location). The manager is currently {mgr_at}."
            ));
        }
    }

    None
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
            if p.club_id != Some(club) {
                return Err("He is not currently at your club.".into());
            }
            if super::comms::on_leave(career, id) {
                return Err("He is currently away on leave.".into());
            }
            if let Some((from, until, nation)) = career.intl.away.get(&id) {
                if career.date >= *from && career.date <= *until {
                    return Err(format!("He is currently away on international duty with {nation}."));
                }
            }
        }
        Who::Agent(id) => {
            if !world.agents.iter().any(|a| a.id == id) {
                return Err("Unknown agent.".into());
            }
        }
        Who::Journalist(id) => {
            if !world.journalists.iter().any(|j| j.id == id) {
                return Err("Unknown journalist.".into());
            }
        }
        _ => return Err("Only club staff, players, agents or reporters can be invited to meet.".into()),
    }
    let min = current_minute(career);
    if let Some(wb) = whereabouts(world, career, who, min) {
        let low = wb.doing.to_lowercase();
        if low.contains("away scouting") || low.contains("away watching") {
            return Err("He is away scouting a match today and cannot come in right now.".into());
        }
        if low.contains("away for the weekend") {
            return Err("They are away for the weekend.".into());
        }
        if low.contains("only attends board meetings") {
            return Err("They are a non-executive director and only attend board meetings.".into());
        }
    }
    Ok(())
}

/// Calls a club staff member, player, agent or journalist to `target`
/// (`Office`, `TrainingGround`, `Boardroom`, `Academy`, or `Town`)
/// and pins their whereabouts there for the next 2.5 hours.
pub fn summon(world: &World, career: &mut Career, who: Who, target: Place) -> Result<String, String> {
    can_summon(world, career, who)?;
    if target == Place::Town && crate::career::agenda::away(career).is_some_and(|a| !crate::career::city::at_home(world, career, &a)) {
        return Err("You are in another town, and they are not.".into());
    }
    let dest = match target {
        Place::Office | Place::TrainingGround | Place::Boardroom | Place::Academy | Place::Town => target,
        _ => Place::Office,
    };
    let min = current_minute(career);
    let until = (min + 150).min(23 * 60);
    let doing = if dest == Place::Town {
        "Meeting you in town".to_string()
    } else {
        format!("Meeting you at {}", place_words(dest))
    };
    career.talk.summons.insert(
        who.key(),
        super::SummonOverride {
            date: career.date,
            place: dest,
            until,
            doing,
            town: None,
        },
    );
    if let Some(now) = career.agenda.now.as_mut() {
        if !now.day_over && now.minute + 10 < 23 * 60 {
            now.minute += 10;
        }
    }
    let person = super::name(world, career, who);
    let warn = crate::career::agenda::schedule_warning(world, career);
    if dest == Place::Town {
        Ok(format!("{person} met you in town — you are now speaking face to face.{warn}"))
    } else {
        Ok(format!("{person} came to {} — you are now speaking face to face.{warn}", place_words(dest)))
    }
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
            Opening { method: Method::Phone, subject: Subject::General, urgent: false, ..Default::default() },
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

    #[test]
    fn owner_and_coaches_respect_rest_day_and_training_window() {
        let pack = Pack::england();
        let mut w = generate(&pack, 79);
        let cid = w.clubs[0].id;
        let owner_id = w.clubs[0].owner_id;
        if let Some(o) = w.owners.iter_mut().find(|o| o.id == owner_id) {
            o.involvement = 95;
            o.interference = 95;
        }
        let mut c = career::new_career(&mut w, cid, Seat::club(false, true)).unwrap();
        // Force today to be an explicit all-rest day via date override.
        let rest_row = vec![crate::career::training::Session::Rest; crate::career::training::HOURLY_SLOTS];
        c.training.date_overrides.insert(c.date, rest_row);

        assert_eq!(active_training_window(&w, &c, c.date, 10 * 60), None, "no training window on a rest day");
        if let Some(wb) = whereabouts(&w, &c, Who::Owner(owner_id), 10 * 60) {
            assert_ne!(wb.at, Some(Place::TrainingGround), "owner must not watch training on a rest day");
            assert!(!wb.doing.to_lowercase().contains("watching training"), "owner activity must not claim training: {}", wb.doing);
        }
        if let Some(coach) = w.club_staff(cid).find(|s| s.role == StaffRole::AssistantManager) {
            let wb = whereabouts(&w, &c, Who::Staff(coach.id), 10 * 60).expect("coach whereabouts");
            assert!(
                wb.doing.to_lowercase().contains("rest day"),
                "coach should reflect rest-day planning instead of running a session: {}",
                wb.doing
            );
        }
        let sched = today_schedule_summary(&w, &c).unwrap_or_default();
        assert!(sched.to_lowercase().contains("rest day"), "AI schedule summary should state rest day: {sched}");
    }

    #[test]
    fn loaned_in_youth_first_team_leave_and_intl_whereabouts() {
        let pack = Pack::england();
        let mut w = generate(&pack, 83);
        let cid = w.clubs[0].id;
        let other_cid = w.clubs[1].id;
        let mut c = career::new_career(&mut w, cid, Seat::club(false, true)).unwrap();
        // Force a deterministic active training morning (09:30) at the training ground.
        let mut active_row = vec![crate::career::training::Session::Rest; crate::career::training::HOURLY_SLOTS];
        active_row[0] = crate::career::training::Session::AttackingPlay;
        active_row[1] = crate::career::training::Session::AttackingPlay;
        c.training.date_overrides.insert(c.date, active_row);
        if let Some(now) = c.agenda.now.as_mut() {
            now.minute = 9 * 60 + 30;
            now.place = Place::TrainingGround;
        }

        // 1. Loaned-in player (club_id == cid, loan.is_some()) must be at TrainingGround and summonable.
        let loaned_in_id = w
            .players
            .iter_mut()
            .find(|p| p.club_id == Some(cid) && p.squad == SquadRole::Senior)
            .expect("senior player")
            .id;
        if let Some(p) = w.players.iter_mut().find(|p| p.id == loaned_in_id) {
            p.loan = Some(crate::model::Loan {
                parent_id: other_cid,
                until: c.date.add_days(180),
                wage_pct: 50,
                option_to_buy: None,
                clauses: Default::default(),
            });
        }
        let wb_in = whereabouts(&w, &c, Who::Player(loaned_in_id), 9 * 60 + 30).expect("loaned-in whereabouts");
        assert_eq!(wb_in.at, Some(Place::TrainingGround), "loaned-in player trains with the club");
        assert!(can_summon(&w, &c, Who::Player(loaned_in_id)).is_ok(), "loaned-in player can be summoned");
        assert!(
            agenda::people_at(&w, &c, Place::TrainingGround).contains(&Who::Player(loaned_in_id)),
            "loaned-in player appears at TrainingGround"
        );

        // 2. Loaned-out player (club_id == other_cid, parent_id == cid) must NOT be at TrainingGround.
        let loaned_out_id = w
            .players
            .iter_mut()
            .find(|p| p.club_id == Some(cid) && p.squad == SquadRole::Senior && p.id != loaned_in_id)
            .expect("second senior player")
            .id;
        if let Some(p) = w.players.iter_mut().find(|p| p.id == loaned_out_id) {
            p.club_id = Some(other_cid);
            p.loan = Some(crate::model::Loan {
                parent_id: cid,
                until: c.date.add_days(180),
                wage_pct: 50,
                option_to_buy: None,
                clauses: Default::default(),
            });
        }
        assert!(whereabouts(&w, &c, Who::Player(loaned_out_id), 9 * 60 + 30).is_none());
        assert!(can_summon(&w, &c, Who::Player(loaned_out_id)).is_err());

        // 3. Youth player: trains at Academy by default, moves to TrainingGround when in with_first_team.
        if let Some(youth_id) = w.squad(cid).find(|p| p.squad == SquadRole::Youth).map(|p| p.id) {
            let wb_acad = whereabouts(&w, &c, Who::Player(youth_id), 9 * 60 + 30).expect("youth academy whereabouts");
            assert_eq!(wb_acad.at, Some(Place::Academy));
            c.academy.with_first_team.insert(youth_id);
            let wb_ft = whereabouts(&w, &c, Who::Player(youth_id), 9 * 60 + 30).expect("youth first-team whereabouts");
            assert_eq!(wb_ft.at, Some(Place::TrainingGround));
            assert!(agenda::people_at(&w, &c, Place::TrainingGround).contains(&Who::Player(youth_id)));
            c.academy.with_first_team.remove(&youth_id);
        }

        // 4. Personal leave & international duty keep players off the training ground and list them in not_here.
        let away_leave_id = w
            .squad(cid)
            .find(|p| p.squad == SquadRole::Senior && p.id != loaned_in_id)
            .expect("third senior player")
            .id;
        let away_intl_id = w
            .squad(cid)
            .find(|p| p.squad == SquadRole::Senior && p.id != loaned_in_id && p.id != away_leave_id)
            .expect("fourth senior player")
            .id;
        c.talk.comms.leave.insert(away_leave_id, c.date.add_days(3));
        c.intl.away.insert(away_intl_id, (c.date, c.date.add_days(5), "England".into()));

        let wb_leave = whereabouts(&w, &c, Who::Player(away_leave_id), 9 * 60 + 30).expect("leave whereabouts");
        assert_eq!(wb_leave.at, None);
        assert!(wb_leave.doing.to_lowercase().contains("leave"));
        assert!(can_summon(&w, &c, Who::Player(away_leave_id)).is_err());

        let wb_intl = whereabouts(&w, &c, Who::Player(away_intl_id), 9 * 60 + 30).expect("intl whereabouts");
        assert_eq!(wb_intl.at, None);
        assert!(wb_intl.doing.contains("England"));
        assert!(can_summon(&w, &c, Who::Player(away_intl_id)).is_err());

        let av = agenda::view(&w, &mut c);
        assert!(
            av.not_here.iter().any(|r| r.who == Who::Player(away_leave_id) && r.doing.to_lowercase().contains("leave")),
            "player on leave should appear in not_here"
        );
        assert!(
            av.not_here.iter().any(|r| r.who == Who::Player(away_intl_id) && r.doing.contains("England")),
            "player on international duty should appear in not_here"
        );
    }

    #[test]
    fn whereabouts_cache_matches_uncached_across_club_and_times() {
        let pack = Pack::england();
        let mut w = generate(&pack, 101);
        let cid = w.clubs[0].id;
        let c = career::new_career(&mut w, cid, Seat::club(false, true)).unwrap();

        let mut people: Vec<Who> = Vec::new();
        if let Some(club) = w.club(cid) {
            people.push(Who::Owner(club.owner_id));
        }
        people.extend(w.squad(cid).map(|p| Who::Player(p.id)));
        people.extend(w.club_staff(cid).map(|s| Who::Staff(s.id)));
        people.extend(w.club_board(cid).map(|s| Who::Staff(s.id)));
        people.extend(club_press_pack(&w, &c).into_iter().map(Who::Journalist));
        people.extend(relevant_agents(&w, &c).into_iter().map(Who::Agent));

        for minute in [8 * 60, 10 * 60 + 30, 14 * 60, 19 * 60] {
            let cache = WhereaboutsCache::new(&w, &c, minute);
            for &who in &people {
                let uncached = whereabouts(&w, &c, who, minute);
                let cached = whereabouts_cached(&w, &c, who, minute, &cache);
                assert_eq!(
                    uncached.as_ref().map(|x| (x.at, &x.doing, x.until)),
                    cached.as_ref().map(|x| (x.at, &x.doing, x.until)),
                    "mismatch for {who:?} at minute {minute}"
                );
            }
        }
    }
}


