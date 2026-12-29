//! Free will: what people at the club do in their own time.
//!
//! Every evening each player, coach and the owner at the career's club picks
//! something to do from their personality, mood, fitness and the fixtures:
//! rest, family, extra work on the training pitch, the gym, a night out, a
//! meal with teammates, charity work, a podcast, a quiet meeting with an
//! agent. It is all rules and dice, with no language model, so it costs no
//! tokens. What they do has real effects (condition, training progress,
//! mood, friendships, stories in the papers) and leaves memories.
//!
//! The player is not told live. Staff notice some of it and report on
//! Mondays, the papers print some of it, rumours carry some of it, and the
//! rest only shows in its consequences. [`Life::log`] keeps what happened;
//! `heard` says whether and how the player found out.
//!
//! Other clubs in the league run a lighter version once a week: a few public
//! stories and no saved state.

use serde::{Deserialize, Serialize};

use super::comms::{Method, Subject};
use super::facts::{Draft, Group, Scope, Topic, Truth};
use super::initiative::{self, Ask};
use super::life_tune as tune;
use super::memory::{self, Kind as MemKind};
use super::{name, relations, Who};
use crate::career::agenda::{self, Place};
use crate::career::training;
use crate::career::{Career, FixtureKind};
use crate::date::Date;
use crate::model::{Id, Personality, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};

/// Entries kept in the log.
const KEEP_LOG: usize = 300;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    Rest,
    Family,
    Hobby,
    Gym,
    /// Rehab or the spa: recovery work.
    Recovery,
    /// Staying late for extra work on the training pitch.
    ExtraTraining,
    NightOut,
    /// A meal, golf or a games night with teammates or colleagues.
    Social,
    Charity,
    /// An interview, a podcast, a sponsor event.
    Media,
    /// A quiet meeting with his agent.
    Agent,
    /// Coaches: courses, reading, watching other teams.
    Study,
    /// Staff: late at the office on analysis or reports.
    ExtraWork,
    /// Something in their life away from football.
    Personal,
    /// Free time out and about: a gaming night, a throwback, a photo with
    /// fans, a coaching course, a padel game... (see [`PASTIMES`]).
    Leisure,
}

impl Activity {
    pub fn label(self) -> &'static str {
        match self {
            Activity::Rest => "Rest",
            Activity::Family => "Family time",
            Activity::Hobby => "Hobby",
            Activity::Gym => "Gym",
            Activity::Recovery => "Recovery work",
            Activity::ExtraTraining => "Extra training",
            Activity::NightOut => "Night out",
            Activity::Social => "With teammates",
            Activity::Charity => "Charity work",
            Activity::Media => "Media",
            Activity::Agent => "Agent meeting",
            Activity::Study => "Study",
            Activity::ExtraWork => "Extra work",
            Activity::Personal => "Personal life",
            Activity::Leisure => "Free time",
        }
    }
}

/// How the player found out.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Heard {
    /// A coach or the physio noticed and reported it.
    Staff,
    /// Word got round the club.
    Rumour,
    /// It was in the papers.
    Press,
    /// They told the player themselves.
    Told,
    /// They posted it on Kickfeed.
    Social,
}

impl Heard {
    pub fn label(self) -> &'static str {
        match self {
            Heard::Staff => "Staff report",
            Heard::Rumour => "Word around the club",
            Heard::Press => "In the papers",
            Heard::Told => "They told you",
            Heard::Social => "On Kickfeed",
        }
    }
}

/// Something someone did in their own time.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Act {
    pub d: Date,
    pub who: Who,
    pub a: Activity,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<Who>,
    /// What happened, in a few words.
    pub note: String,
    /// None while the player does not know.
    #[serde(default)]
    pub heard: Option<Heard>,
    /// Already in a staff report.
    #[serde(default)]
    pub reported: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArcKind {
    Homesick,
    PartySpiral,
    ExtraGrind,
    AgentPush,
}

impl ArcKind {
    pub fn label(self) -> &'static str {
        match self {
            ArcKind::Homesick => "Homesickness",
            ArcKind::PartySpiral => "Late-night spiral",
            ArcKind::ExtraGrind => "Extra self-training",
            ArcKind::AgentPush => "Agent pushing move",
        }
    }
}

/// A multi-week autonomous personal storyline for a player at the club.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersonalArc {
    pub player: Id,
    pub kind: ArcKind,
    /// 1 = brewing privately, 2 = visible to staff/rumours, 3 = climax / action needed.
    pub stage: u8,
    pub started: Date,
    pub note: String,
    #[serde(default)]
    pub heard: Option<Heard>,
}

/// Free-time state saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Life {
    #[serde(default)]
    pub log: Vec<Act>,
    /// Most new requests for a word a day (0 = the default).
    #[serde(default)]
    pub cap: u8,
    /// Requests held back by the daily cap, asked on a later day.
    #[serde(default)]
    pub queue: Vec<Ask>,
    /// Off: nobody does anything in their own time.
    #[serde(default)]
    pub off: bool,
    /// What people mean to do tonight (and tomorrow night once today is
    /// over), so the day can show where they are before the evening runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plans: Vec<Plan>,
    /// Ongoing multi-week autonomous player arcs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arcs: Vec<PersonalArc>,
}

/// Resolution status when a last-minute training edit clashes with a player's booked personal plan.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClashStatus {
    #[default]
    None,
    /// Player messaged the manager asking to be excused from the clashing session.
    Requested,
    /// Manager excused the player from that training hour to attend his personal event.
    Excused,
    /// Manager required training; the player cancelled his personal event.
    Cancelled,
}

/// One chronological block on a player's daily schedule (used when the optional profile schedule view is enabled).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NpcScheduleBlock {
    /// Start time in minutes after midnight (supports :00 and :30 starts, plus exact transit times).
    pub start_min: u16,
    /// End time in minutes after midnight.
    pub end_min: u16,
    pub label: String,
    /// "training" | "match" | "travel" | "personal"
    pub kind: String,
    pub place_key: String,
    pub place_label: String,
    /// Minutes late arriving to this block due to insufficient travel buffer from the previous block.
    #[serde(default)]
    pub late_minutes: u16,
    /// Travel time in minutes from the previous venue to this block.
    #[serde(default)]
    pub travel_minutes: u16,
    #[serde(default)]
    pub clash_status: ClashStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<Activity>,
    #[serde(default)]
    pub duration_hours: u8,
}

fn default_plan_start() -> u16 {
    18 * 60 + 30
}

fn default_plan_duration() -> u8 {
    2
}

fn default_plan_place() -> Place {
    Place::Home
}

/// Canonical 1-hour increment duration for an NPC personal activity (1h, 2h, or 3h).
pub fn activity_duration_hours(a: Activity, rng: &mut Rng) -> u8 {
    match a {
        Activity::Charity | Activity::Media => {
            if rng.chance(0.42) {
                3
            } else {
                2
            }
        }
        Activity::NightOut => 3,
        Activity::Social | Activity::Family | Activity::Leisure | Activity::Personal | Activity::Rest => 2,
        Activity::Gym | Activity::Recovery | Activity::ExtraTraining | Activity::Agent | Activity::Study | Activity::ExtraWork | Activity::Hobby => 1,
    }
}

/// Where an NPC personal activity takes place.
pub fn activity_place(a: Activity) -> Place {
    match a {
        Activity::ExtraTraining | Activity::Gym | Activity::Recovery => Place::TrainingGround,
        Activity::NightOut | Activity::Social | Activity::Charity | Activity::Media | Activity::Agent | Activity::Leisure => Place::Town,
        Activity::ExtraWork => Place::Office,
        Activity::Rest | Activity::Family | Activity::Hobby | Activity::Study | Activity::Personal => Place::Home,
    }
}

/// Important pre-booked commitments where a last-minute training clash triggers a permission request.
pub fn activity_is_important(a: Activity) -> bool {
    matches!(a, Activity::Charity | Activity::Media | Activity::Family | Activity::Personal | Activity::Social)
}

/// What someone means to do in their free time on a day (1-hour increments, :00 or :30 starts).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub d: Date,
    pub who: Who,
    pub a: Activity,
    /// Teammates who come along (nights out, meals).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<Who>,
    /// Going along with someone else's plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<Who>,
    /// Scheduled start time in minutes after midnight (on :00 or :30).
    #[serde(default = "default_plan_start")]
    pub start_min: u16,
    /// Duration in whole hours (1, 2, or 3).
    #[serde(default = "default_plan_duration")]
    pub duration_hours: u8,
    /// Venue where this activity takes place.
    #[serde(default = "default_plan_place")]
    pub place: Place,
    /// Minutes late arriving to this activity after leaving the preceding club session.
    #[serde(default)]
    pub late_minutes: u16,
    /// Minutes late arriving to a subsequent club training session after this activity.
    #[serde(default)]
    pub club_late_minutes: u16,
    /// Permission status if a last-minute training change overlapped this plan.
    #[serde(default)]
    pub clash_status: ClashStatus,
}

impl Plan {
    pub fn end_min(&self) -> u16 {
        self.start_min.saturating_add(u16::from(self.duration_hours.max(1)) * 60)
    }
}

/// Tonight's plan for someone at the career's club.
pub fn plan_for(career: &Career, who: Who) -> Option<&Plan> {
    plan_for_on(career, who, career.date)
}

/// Plan for someone at the career's club on a specific date.
pub fn plan_for_on(career: &Career, who: Who, d: Date) -> Option<&Plan> {
    if career.talk.life.off {
        return None;
    }
    career.talk.life.plans.iter().find(|p| p.d == d && p.who == who)
}

/// Tonight `who` goes along with a teammate: the activity and the teammate.
pub fn joined(career: &Career, who: Who) -> Option<(Activity, Who)> {
    plan_for(career, who).and_then(|p| p.host.map(|h| (p.a, h)))
}

impl Life {
    pub fn heard(&self) -> impl DoubleEndedIterator<Item = &Act> {
        self.log.iter().filter(|a| a.heard.is_some())
    }
}

fn personality(world: &World, who: Who) -> Option<Personality> {
    match who {
        Who::Player(i) => world.player(i).map(|x| x.hidden.personality.clone()),
        Who::Staff(i) => world.staff.iter().find(|x| x.id == i).map(|x| x.personality.clone()),
        Who::Owner(i) => world.owner(i).map(|x| x.personality.clone()),
        _ => None,
    }
}

fn f(v: u8) -> f64 {
    f64::from(v) / 100.0
}

fn first(world: &World, career: &Career, who: Who) -> String {
    let n = name(world, career, who);
    n.split(' ').next_back().unwrap_or(&n).to_string()
}

fn weekday(d: Date) -> &'static str {
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][usize::from(d.weekday().min(6))]
}

/// Days until the club's next match, and whether it played today.
fn fixtures(career: &Career) -> (Option<i64>, Option<bool>) {
    fixtures_on(career, career.date)
}

/// The same, seen from another day.
fn fixtures_on(career: &Career, today: Date) -> (Option<i64>, Option<bool>) {
    let club = career.club_id;
    let mut next = None;
    let mut played = None;
    for fx in career.season.fixtures.iter().filter(|x| x.home == club || x.away == club) {
        if fx.date == today {
            if let Some(r) = &fx.result {
                let (us, them) = if fx.home == club { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
                played = Some(us > them);
            }
        }
        if fx.date > today && fx.kind != FixtureKind::Friendly {
            let d = today.days_until(fx.date);
            next = Some(next.map_or(d, |n: i64| n.min(d)));
        }
    }
    (next, played)
}

fn log(career: &mut Career, act: Act) {
    career.talk.life.log.push(act);
    let n = career.talk.life.log.len();
    if n > KEEP_LOG {
        career.talk.life.log.drain(0..n - KEEP_LOG);
    }
}

fn outlet(world: &World, rng: &mut Rng) -> String {
    if world.media_outlets.is_empty() {
        "Local press".into()
    } else {
        rng.pick(&world.media_outlets).name.clone()
    }
}

/// Teammates someone would go out with: the ones they get on with best.
fn pals(world: &World, career: &Career, who: Id, rng: &mut Rng, n: usize) -> Vec<Id> {
    pals_except(world, career, who, rng, n, &[])
}

fn pals_except(world: &World, career: &Career, who: Id, rng: &mut Rng, n: usize, except: &[Id]) -> Vec<Id> {
    let mut v: Vec<(i32, Id)> = world
        .squad(career.club_id)
        .filter(|p| p.id != who && p.squad == SquadRole::Senior && !except.contains(&p.id))
        .filter(|p| career.players.get(&p.id).is_none_or(|s| s.injury_days == 0))
        .filter(|p| !super::comms::on_leave(career, p.id))
        .map(|p| {
            let rel = relations::get(world, career, Who::Player(who), Who::Player(p.id));
            let s = i32::from(rel.trust) + i32::from(p.hidden.personality.sociability) / 2 + rng.range_i64(0, 30) as i32;
            (s, p.id)
        })
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v.into_iter().take(n).map(|(_, id)| id).collect()
}

// ------------------------------------------------------------ the evening

/// Runs every evening for the career's club, and weekly for the rest of the league.
pub fn daily(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked || career.talk.life.off {
        career.talk.life.plans.clear();
        return;
    }
    let club = career.club_id;
    let today = career.date;
    ensure_plans(world, career);
    let (next, played) = fixtures(career);
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("life-{}", career.date)));

    // A match today changes the evening: re-plan the squad now the result is in.
    if played.is_some() {
        career.talk.life.plans.retain(|p| p.d != today || !matches!(p.who, Who::Player(_)));
        let plans = plan_players(world, career, today);
        career.talk.life.plans.extend(plans);
    }
    let players: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    for id in players {
        if super::comms::on_leave(career, id) {
            continue;
        }
        let plan = plan_for(career, Who::Player(id)).cloned();
        if plan.as_ref().is_some_and(|p| p.host.is_some()) {
            // Out with a teammate: his evening runs with the host's.
            continue;
        }
        player_evening(world, career, id, next, played, plan, &mut rng);
    }
    let staff: Vec<(Id, StaffRole)> = world.club_staff(club).map(|s| (s.id, s.role)).collect();
    for (id, role) in staff {
        // The career's own seat is not an NPC.
        if career.seat.person.is_some_and(|p| p.who() == Who::Staff(id)) {
            continue;
        }
        if role == StaffRole::Manager && career.seat.manager {
            continue;
        }
        staff_evening(world, career, id, role, &mut rng);
    }
    if !career.seat.owner {
        if let Some(o) = world.club(club).map(|c| c.owner_id) {
            owner_evening(world, career, o, &mut rng);
        }
    }
    if career.date.weekday() == 0 {
        weekly_free_will(world, career, &mut rng);
        staff_report(world, career);
        league_lives(world, career, &mut rng);
    }
    // Tomorrow evening's plans, so tomorrow shows where people are.
    // Reuse existing tomorrow plans if they were already pre-generated (e.g. for clash detection).
    let tomorrow = today.add_days(1);
    career.talk.life.plans.retain(|p| p.d >= tomorrow);
    ensure_plans_for(world, career, tomorrow);
}

/// Makes today's plans if there are none yet (the first day of a career).
pub fn ensure_plans(world: &World, career: &mut Career) {
    ensure_plans_for(world, career, career.date);
}

/// Makes plans for `date` if there are none yet, without duplicating existing plans.
pub fn ensure_plans_for(world: &World, career: &mut Career, date: Date) {
    if !career.seat.at_club() || career.talk.life.off {
        return;
    }
    if career.talk.life.plans.iter().any(|p| p.d == date) {
        return;
    }
    let mut plans = plan_players(world, career, date);
    plans.extend(plan_staff(world, career, date));
    career.talk.life.plans.extend(plans);
}

/// Active player training intervals `[(start_min, end_min)]` on date `d`, respecting date overrides and rest days.
fn active_training_intervals(world: &World, career: &Career, d: Date) -> Vec<(u16, u16)> {
    let dp = training::day_plan(world, career, d);
    if dp.rest_day || dp.match_today.is_some() {
        return Vec::new();
    }
    let mut blocks = Vec::new();
    for (idx, &st) in training::HOUR_STARTS.iter().enumerate() {
        if let Some(&sess) = dp.hourly.get(idx) {
            if sess.is_active_player() {
                blocks.push((st, st + 60));
            }
        }
    }
    blocks
}

/// Computes travel-aware lateness `(late_to_personal, late_to_club)` for a planned activity against club training intervals.
fn compute_plan_lateness(blocks: &[(u16, u16)], start_min: u16, end_min: u16, place: Place) -> (u16, u16) {
    let mut late_personal: u16 = 0;
    let mut late_club: u16 = 0;
    let travel_from_tg = agenda::local_minutes(Place::TrainingGround, place);
    let travel_to_tg = agenda::local_minutes(place, Place::TrainingGround);
    for &(ts, te) in blocks {
        if te <= start_min && travel_from_tg > 0 {
            let arrive = te.saturating_add(travel_from_tg);
            if arrive > start_min {
                late_personal = late_personal.max(arrive - start_min);
            }
        }
        if end_min <= ts && travel_to_tg > 0 {
            let arrive = end_min.saturating_add(travel_to_tg);
            if arrive > ts {
                late_club = late_club.max(arrive - ts);
            }
        }
    }
    (late_personal, late_club)
}

/// Schedules an NPC player's 1h/2h/3h personal activity onto a real `:00` or `:30` start time around club training.
fn schedule_player_slot(
    world: &World,
    career: &Career,
    d: Date,
    id: Id,
    a: Activity,
    blocks: &[(u16, u16)],
    rng: &mut Rng,
) -> (u16, u8, Place, u16, u16) {
    let dur = activity_duration_hours(a, rng);
    let dur_min = u16::from(dur) * 60;
    let place = activity_place(a);
    let prof = world.player(id).map(|p| p.hidden.personality.professionalism).unwrap_or(55);
    let imp = world.player(id).map(|p| p.hidden.personality.impulsiveness).unwrap_or(50);

    // Match day or full rest day: daytime commitments can sit cleanly in the afternoon.
    if blocks.is_empty() {
        let start = match a {
            Activity::NightOut => 20 * 60,
            Activity::Charity | Activity::Media | Activity::Family | Activity::Leisure => {
                if rng.chance(0.55) {
                    14 * 60
                } else {
                    18 * 60
                }
            }
            Activity::Agent | Activity::Hobby | Activity::Personal => 13 * 60,
            Activity::Gym | Activity::Recovery | Activity::ExtraTraining => 11 * 60,
            _ => 18 * 60,
        };
        return (start, dur, place, 0, 0);
    }

    // Low-professionalism players doing a 1h errand can occasionally squeeze it into the 13:00 midday break
    // right before 14:00 afternoon training -> arrives 15m late back to the training ground (both-ways lateness).
    let has_1400_training = blocks.iter().any(|&(s, _)| s == 14 * 60);
    let midday_clear = !blocks.iter().any(|&(s, e)| s < 14 * 60 && e > 13 * 60);
    if dur == 1
        && place == Place::Town
        && has_1400_training
        && midday_clear
        && matches!(a, Activity::Agent | Activity::Media | Activity::Personal)
        && prof < 52
        && rng.chance(0.28)
    {
        let start = 13 * 60;
        let (late_p, late_c) = compute_plan_lateness(blocks, start, start + dur_min, place);
        return (start, dur, place, late_p, late_c);
    }

    let last_end = blocks.iter().map(|&(_, e)| e).max().unwrap_or(17 * 60);
    let travel = agenda::local_minutes(Place::TrainingGround, place);

    let start = if a == Activity::NightOut {
        (last_end + 60).max(20 * 60).min(21 * 60)
    } else if travel == 0 {
        // Staying at the training ground (ExtraTraining / Gym / Recovery): starts immediately on the hour.
        last_end.min(21 * 60)
    } else {
        // High professionalism leaves a 30m travel buffer (:30 start); reckless/low-prof players sometimes book back-to-back (:00) and arrive late.
        let squeeze_chance = if prof >= 68 {
            0.05
        } else if prof >= 50 {
            0.20
        } else {
            0.45 + if imp >= 65 { 0.15 } else { 0.0 }
        };
        if rng.chance(squeeze_chance) {
            last_end.min(21 * 60)
        } else {
            last_end.saturating_add(30).min(21 * 60 + 30)
        }
    };

    let (late_p, late_c) = compute_plan_lateness(blocks, start, start + dur_min, place);
    let _ = (world, career, d);
    (start, dur, place, late_p, late_c)
}

/// Every senior player's plan for day `d`. Teammates taken along
/// on a night out or a meal get a plan that follows the host's exact slot and venue.
fn plan_players(world: &World, career: &Career, d: Date) -> Vec<Plan> {
    let club = career.club_id;
    let (next, played) = fixtures_on(career, d);
    let played = if d == career.date { played } else { None };
    let blocks = active_training_intervals(world, career, d);
    let ids: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    let mut out: Vec<Plan> = Vec::new();
    let mut taken: Vec<Id> = Vec::new();
    let mut hosts: Vec<Id> = Vec::new();
    for id in ids {
        if taken.contains(&id) {
            continue;
        }
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("plan-{d}-{id}")));
        let a = choose(world, career, id, next, played, &mut rng);
        let (start_min, duration_hours, place, late_minutes, club_late_minutes) =
            schedule_player_slot(world, career, d, id, a, &blocks, &mut rng);
        let mut with = Vec::new();
        if matches!(a, Activity::NightOut | Activity::Social) {
            let n = 1 + rng.range_u32(0, 2) as usize;
            let go = a == Activity::Social || rng.chance(0.6);
            if go {
                let mut except = taken.clone();
                except.extend(hosts.iter().copied());
                // Players already planning their own evening keep it.
                except.extend(out.iter().filter(|p| p.host.is_none()).filter_map(|p| if let Who::Player(x) = p.who { Some(x) } else { None }));
                with = pals_except(world, career, id, &mut rng, n, &except);
            }
            hosts.push(id);
        }
        for m in &with {
            taken.push(*m);
            out.push(Plan {
                d,
                who: Who::Player(*m),
                a,
                with: vec![],
                host: Some(Who::Player(id)),
                start_min,
                duration_hours,
                place,
                late_minutes,
                club_late_minutes,
                clash_status: ClashStatus::None,
            });
        }
        out.push(Plan {
            d,
            who: Who::Player(id),
            a,
            with: with.into_iter().map(Who::Player).collect(),
            host: None,
            start_min,
            duration_hours,
            place,
            late_minutes,
            club_late_minutes,
            clash_status: ClashStatus::None,
        });
    }
    out
}

/// Staff plans for the evening of `d`.
fn plan_staff(world: &World, career: &Career, d: Date) -> Vec<Plan> {
    let mut out = Vec::new();
    for s in world.club_staff(career.club_id) {
        if career.seat.person.is_some_and(|p| p.who() == Who::Staff(s.id)) || (s.role == StaffRole::Manager && career.seat.manager) {
            continue;
        }
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("plan-{d}-staff-{}", s.id)));
        let a = choose_staff(&s.personality, s.role, &mut rng);
        let duration_hours = activity_duration_hours(a, &mut rng);
        let place = activity_place(a);
        let start_min = if a == Activity::ExtraWork { 18 * 60 } else { 18 * 60 + 30 };
        out.push(Plan {
            d,
            who: Who::Staff(s.id),
            a,
            with: vec![],
            host: None,
            start_min,
            duration_hours,
            place,
            late_minutes: 0,
            club_late_minutes: 0,
            clash_status: ClashStatus::None,
        });
    }
    out
}

/// Called when the manager edits an hourly training slot on `date` (today or tomorrow).
/// Detects clashes against players' already-planned personal commitments and sends permission asks.
pub fn detect_training_clashes(world: &World, career: &mut Career, date: Date) {
    if !career.seat.at_club() || career.talk.life.off {
        return;
    }
    let today = career.date;
    if date != today && date != today.add_days(1) {
        return;
    }
    ensure_plans_for(world, career, date);
    let blocks = active_training_intervals(world, career, date);
    let last_end = blocks.iter().map(|&(_, e)| e).max().unwrap_or(17 * 60);

    let mut asks_to_send: Vec<(Id, Activity, u16, u8, bool)> = Vec::new();

    for plan in career.talk.life.plans.iter_mut() {
        if plan.d != date {
            continue;
        }
        let Who::Player(pid) = plan.who else { continue };
        if matches!(plan.clash_status, ClashStatus::Excused | ClashStatus::Cancelled) {
            continue;
        }
        let p_end = plan.end_min();
        let overlaps = blocks.iter().any(|&(ts, te)| ts < p_end && plan.start_min < te);
        let (late_p, late_c) = compute_plan_lateness(&blocks, plan.start_min, p_end, plan.place);
        plan.late_minutes = late_p;
        plan.club_late_minutes = late_c;

        if overlaps || (late_p >= 15 && activity_is_important(plan.a)) {
            if activity_is_important(plan.a) {
                if plan.clash_status == ClashStatus::None {
                    plan.clash_status = ClashStatus::Requested;
                    asks_to_send.push((pid, plan.a, plan.start_min, plan.duration_hours, overlaps));
                }
            } else if overlaps {
                // Casual activity: quietly push back after training with a 30m travel buffer.
                let travel = agenda::local_minutes(Place::TrainingGround, plan.place);
                plan.start_min = last_end.saturating_add(if travel > 0 { 30 } else { 0 }).min(21 * 60 + 30);
                let (lp, lc) = compute_plan_lateness(&blocks, plan.start_min, plan.end_min(), plan.place);
                plan.late_minutes = lp;
                plan.club_late_minutes = lc;
            }
        }
    }

    for (pid, act, start_min, dur_h, overlaps) in asks_to_send {
        let when_day = if date == today { "today" } else { "tomorrow" };
        let clock_str = agenda::clock(start_min);
        let what = act.label().to_lowercase();
        let reason = if overlaps {
            format!(
                "Boss, I already had {what} ({dur_h}h) booked at {clock_str} {when_day} before the new training slot went in. Can I be excused from that session, or should I cancel it?"
            )
        } else {
            format!(
                "Boss, the extra training slot {when_day} leaves me late getting across town for my {what} at {clock_str}. Can I leave a touch early or be excused?"
            )
        };
        initiative::ask(
            world,
            career,
            Ask::new(Who::Player(pid), Subject::Leave, &reason, format!("clash-{pid}-{date}"))
                .method(Method::KickChat)
                .urgent()
                .days(1),
        );
    }
}

/// Manager's ruling on a player's training-vs-personal-event clash request.
pub fn resolve_training_clash(world: &World, career: &mut Career, player_id: Id, date: Date, excuse: bool) {
    let who = Who::Player(player_id);
    let mut act_label = String::new();
    let mut cancelled_host: Option<Who> = None;
    let mut was_host = false;
    for plan in career.talk.life.plans.iter_mut() {
        if plan.d == date && plan.who == who {
            plan.clash_status = if excuse { ClashStatus::Excused } else { ClashStatus::Cancelled };
            if excuse {
                plan.late_minutes = 0;
                plan.club_late_minutes = 0;
            } else {
                cancelled_host = plan.host.take();
                if !plan.with.is_empty() {
                    was_host = true;
                    plan.with.clear();
                }
            }
            act_label = plan.a.label().to_lowercase();
        }
    }
    if act_label.is_empty() {
        return;
    }
    // Keep linked host/guest plans coherent when one participant is cancelled.
    if !excuse {
        if let Some(host_who) = cancelled_host {
            for plan in career.talk.life.plans.iter_mut() {
                if plan.d == date && plan.who == host_who {
                    plan.with.retain(|w| *w != who);
                }
            }
        }
        if was_host {
            let remaining_guests: Vec<Who> = career
                .talk
                .life
                .plans
                .iter()
                .filter(|p| p.d == date && p.host == Some(who) && p.clash_status != ClashStatus::Cancelled)
                .map(|p| p.who)
                .collect();
            if let Some((&new_host, rest)) = remaining_guests.split_first() {
                for plan in career.talk.life.plans.iter_mut() {
                    if plan.d == date && plan.who == new_host {
                        plan.host = None;
                        plan.with = rest.to_vec();
                    } else if plan.d == date && plan.host == Some(who) {
                        if plan.clash_status == ClashStatus::Cancelled {
                            plan.host = None;
                        } else {
                            plan.host = Some(new_host);
                        }
                    }
                }
            } else {
                for plan in career.talk.life.plans.iter_mut() {
                    if plan.d == date && plan.host == Some(who) {
                        plan.host = None;
                    }
                }
            }
        }
    }
    // Mark the corresponding KickChat clash request answered so it cannot expire into ignored().
    let clash_key = format!("clash-{player_id}-{date}");
    let clash_prefix = format!("{clash_key}~");
    for req in career.talk.comms.requests.iter_mut() {
        if req.answered.is_none() && (req.key == clash_key || req.key.starts_with(&clash_prefix)) {
            req.answered = Some(true);
        }
    }
    career.talk.life.queue.retain(|q| q.key != clash_key && !q.key.starts_with(&clash_prefix));

    if excuse {
        career.talk.shift_mood(player_id, 2);
        memory::remember(career, who, MemKind::Activity, &[], &format!("excused from training to attend {act_label}"), 2, 4);
    } else {
        career.talk.shift_mood(player_id, -1);
        memory::remember(career, who, MemKind::Activity, &[], &format!("had to cancel {act_label} for last-minute training"), -1, 3);
    }
    let _ = world;
}

/// Builds a player's full daily schedule (club training/match blocks, transit windows, and personal plan)
/// for the optional player-profile schedule card.
pub fn player_day_schedule(world: &World, career: &Career, player_id: Id, date: Date) -> Vec<NpcScheduleBlock> {
    let mut blocks: Vec<NpcScheduleBlock> = Vec::new();
    let dp = training::day_plan(world, career, date);
    let plan = plan_for_on(career, Who::Player(player_id), date).cloned();

    if let Some(ref opp) = dp.match_today {
        let ko = dp.match_kickoff.unwrap_or(15 * 60);
        let place = if dp.match_away { Place::Stadium } else { Place::Stadium };
        blocks.push(NpcScheduleBlock {
            start_min: ko.saturating_sub(90),
            end_min: ko.saturating_add(120),
            label: format!("Matchday: {opp}"),
            kind: "match".into(),
            place_key: place.key().into(),
            place_label: place.title().into(),
            late_minutes: 0,
            travel_minutes: 0,
            clash_status: ClashStatus::None,
            activity: None,
            duration_hours: 3,
        });
    } else if !dp.rest_day {
        for (idx, &st) in training::HOUR_STARTS.iter().enumerate() {
            let Some(&sess) = dp.hourly.get(idx) else { continue };
            if !sess.is_active_player() {
                continue;
            }
            let end = st + 60;
            let excused = plan.as_ref().is_some_and(|p| {
                p.clash_status == ClashStatus::Excused && st < p.end_min() && p.start_min < end
            });
            let club_late = plan.as_ref().map_or(0, |p| {
                if p.club_late_minutes > 0 && p.end_min() <= st && st - p.end_min() <= 30 {
                    p.club_late_minutes
                } else {
                    0
                }
            });
            blocks.push(NpcScheduleBlock {
                start_min: st,
                end_min: end,
                label: if excused { format!("{} (Excused)", sess.name()) } else { sess.name().to_string() },
                kind: "training".into(),
                place_key: Place::TrainingGround.key().into(),
                place_label: Place::TrainingGround.title().into(),
                late_minutes: club_late,
                travel_minutes: 0,
                clash_status: if excused { ClashStatus::Excused } else { ClashStatus::None },
                activity: None,
                duration_hours: 1,
            });
        }
    }

    if let Some(p) = plan {
        if p.a != Activity::Rest || p.clash_status != ClashStatus::None {
            let p_end = p.end_min();
            // Compute travel time from preceding training session if any.
            let prev_training_end = blocks
                .iter()
                .filter(|b| b.kind == "training" && b.clash_status != ClashStatus::Excused && b.end_min <= p.start_min)
                .map(|b| b.end_min)
                .max();
            let travel_min = if let Some(prev_end) = prev_training_end {
                let tm = agenda::local_minutes(Place::TrainingGround, p.place);
                if tm > 0 && p.start_min.saturating_sub(prev_end) <= 60 {
                    blocks.push(NpcScheduleBlock {
                        start_min: prev_end,
                        end_min: prev_end.saturating_add(tm),
                        label: format!("Transit to {}", p.place.title()),
                        kind: "travel".into(),
                        place_key: p.place.key().into(),
                        place_label: p.place.title().into(),
                        late_minutes: p.late_minutes,
                        travel_minutes: tm,
                        clash_status: ClashStatus::None,
                        activity: None,
                        duration_hours: 0,
                    });
                }
                tm
            } else {
                0
            };
            blocks.push(NpcScheduleBlock {
                start_min: p.start_min,
                end_min: p_end,
                label: p.a.label().to_string(),
                kind: "personal".into(),
                place_key: p.place.key().into(),
                place_label: p.place.title().into(),
                late_minutes: p.late_minutes,
                travel_minutes: travel_min,
                clash_status: p.clash_status,
                activity: Some(p.a),
                duration_hours: p.duration_hours,
            });
        }
    }

    blocks.sort_by_key(|b| (b.start_min, if b.kind == "travel" { 0u8 } else { 1u8 }));
    blocks
}

/// What a player chooses to do with an evening.
fn choose(world: &World, career: &Career, id: Id, next: Option<i64>, played: Option<bool>, rng: &mut Rng) -> Activity {
    let Some(p) = world.player(id) else { return Activity::Rest };
    let t = &p.hidden.personality;
    let state = career.players.get(&id).cloned().unwrap_or_default();
    let injured = state.injury_days > 0;
    let mood = i32::from(career.talk.mood(id));
    let age = world.age(&p.person);
    let soon = next.is_some_and(|d| d <= 1);
    let short_contract = p.contract.as_ref().is_some_and(|c| career.date.days_until(c.expires) < 365);

    use Activity::*;
    let mut w: Vec<(Activity, f64)> = vec![(Rest, 3.0), (Family, 1.2 + if age >= 27 { 1.2 } else { 0.0 } + f(t.loyalty) * 0.5), (Hobby, 0.4 + f(t.curiosity))];
    if injured {
        w.push((Recovery, 2.0 + 3.0 * f(t.professionalism)));
        w.push((NightOut, (f(t.impulsiveness) - 0.5).max(0.0) * 1.2));
    } else {
        let tired = state.condition < 0.8;
        w.push((Gym, 0.5 + f(t.professionalism)));
        w.push((Recovery, if tired { 2.5 } else { 0.3 }));
        if !soon && !tired && played.is_none() {
            w.push((ExtraTraining, 2.2 * f(t.professionalism) * (0.5 + f(t.ambition)) + if mood <= -20 { 0.6 * f(t.resilience) } else { 0.0 }));
        }
        let party = (f(t.sociability) * 1.2 + f(t.extroversion) * 0.8 + f(t.impulsiveness) - f(t.professionalism) * 1.2).max(0.05);
        // Professionals go out when the next day is free: after a match
        // (a recovery morning at most), hardly ever with training in the
        // morning, almost never the night before a game.
        let party = match (soon, played) {
            (_, Some(true)) => party * tune::night::AFTER_MATCH(),
            (true, _) => party * if t.impulsiveness >= 80 && t.professionalism < 35 { tune::night::BEFORE_MATCH_WILD() } else { tune::night::BEFORE_MATCH() },
            _ => party * tune::night::TRAINING_NEXT(),
        };
        w.push((NightOut, party));
        w.push((Social, f(t.sociability) * 0.9 + f(t.cooperativeness) * 0.4));
        w.push((Charity, f(t.empathy) * 0.25));
        w.push((Media, (f(t.extroversion) + f(t.controversy)) * 0.15 + if mood <= -30 { 0.5 } else { 0.0 }));
    }
    if p.agent_id.is_some() {
        let unsettled = if mood <= -20 { 1.2 } else { 0.08 };
        w.push((Agent, f(t.ambition) * unsettled + if short_contract { 0.35 } else { 0.0 }));
    }
    if !injured || rng.chance(0.5) {
        w.push((Leisure, 1.4 + f(t.extroversion) * 0.6 + f(t.curiosity) * 0.4));
    }
    // Nobody does the same thing every evening: what he did in the last
    // week counts against it.
    let recent = recent_acts(career, Who::Player(id), 7);
    for (a, x) in w.iter_mut() {
        if matches!(a, Rest | Recovery) {
            continue;
        }
        let n = recent.iter().filter(|r| *r == a).count() as i32;
        *x *= tune::variety::REPEAT().powi(n);
    }
    w[rng.weighted_index(&w.iter().map(|x| x.1.max(0.0)).collect::<Vec<_>>())].0
}

/// What someone did in the last `days` days, from the life log.
fn recent_acts(career: &Career, who: Who, days: i64) -> Vec<Activity> {
    let today = career.date;
    career.talk.life.log.iter().rev().take(400).filter(|a| a.who == who && a.d.days_until(today) <= days).map(|a| a.a).collect()
}

/// Something to do with free time. `note` is what the log says (with
/// `{mates}` when teammates came along); `post` is the Kickfeed post kind
/// it can become ("hobby", "family", "social", "charity", "media",
/// "status"); `scene` is the photo.
#[derive(Debug, Clone, Copy)]
pub struct Pastime {
    pub key: &'static str,
    pub note: &'static str,
    pub post: &'static str,
    pub scene: &'static str,
    /// Brings one or two teammates along.
    pub mates: bool,
}

const fn pt(key: &'static str, note: &'static str, post: &'static str, scene: &'static str, mates: bool) -> Pastime {
    Pastime { key, note, post, scene, mates }
}

pub const PASTIMES: [Pastime; 28] = [
    pt("gaming", "Hosted a PlayStation night{mates}", "hobby", "teammates on a sofa playing a football video game, controllers in hand, laughing", true),
    pt("throwback", "Posted a throwback to his first club", "status", "an old photo of him as a young boy in a junior team kit, slightly faded", false),
    pt("family_day", "A day out with his family", "family", "with his family at a park on a sunny afternoon, candid", false),
    pt("partner", "Dinner out with his partner", "family", "a candid dinner for two at a smart restaurant, warm light", false),
    pt("famous", "Met a well-known singer at a charity gala", "social", "posing at a gala with a famous singer, smart suit, flash photography", false),
    pt("fans", "Stopped for photos with fans in town", "social", "a selfie with smiling fans on a city street, club scarf", false),
    pt("cafe", "Signed autographs at a local café", "charity", "signing a shirt for a young fan in a cosy café", false),
    pt("shoot", "A photo shoot for his boot sponsor", "media", "a studio photo shoot holding new football boots, bright backdrop", false),
    pt("stream", "Streamed a gaming session for his fans", "media", "at a gaming desk with a microphone and headset, colourful lights", false),
    pt("barber", "A fresh cut at the barber", "status", "in a barber's chair with a fresh haircut, mirror selfie", false),
    pt("worship", "Went to a religious service with his family", "family", "outside a place of worship with family, smart clothes, peaceful", false),
    pt("badges", "Studied for his coaching badges", "status", "at a desk with coaching notes and a tactics board", false),
    pt("language", "A language class", "status", "in a small classroom with a language textbook, smiling", false),
    pt("business", "Checked on his restaurant business", "status", "standing in his own restaurant with the chef, proud", false),
    pt("courtside", "Watched a basketball game courtside", "social", "courtside at a basketball game, arena lights", false),
    pt("mentor", "Spent the evening with the academy players", "charity", "talking to a group of academy youngsters on a training pitch", false),
    pt("cooking", "A cooking class{mates}", "hobby", "in a cooking class wearing an apron, chopping vegetables", true),
    pt("padel", "Played padel{mates}", "social", "on a padel court with rackets, sweaty and smiling", true),
    pt("fishing", "Went fishing by the lake", "hobby", "fishing by a lake at sunset, calm water", false),
    pt("golf_staff", "A round of golf with the coaching staff", "social", "on a golf course with a club, blue sky", false),
    pt("car", "Picked up a new car", "status", "leaning on a shiny new car outside a dealership", false),
    pt("hometown", "Visited his hometown", "family", "back in his hometown street with old friends, nostalgic", false),
    pt("reading", "A quiet night in with a book", "hobby", "reading a book on a sofa, cosy lamp light", false),
    pt("cinema", "Went to the cinema{mates}", "social", "outside a cinema with popcorn, evening lights", true),
    pt("dog", "Walked the dog in the park", "family", "walking a dog in a park, autumn leaves", false),
    pt("concert", "Went to a concert", "social", "in the crowd at a concert, stage lights behind", false),
    pt("cards", "Card games at the hotel{mates}", "social", "teammates playing cards around a table, relaxed", true),
    pt("hospital", "Visited a children's hospital", "charity", "visiting smiling children in a hospital ward, club tracksuit", false),
];

/// The pastime a log note came from (for Kickfeed posts and photos).
pub fn pastime_of(note: &str) -> Option<&'static Pastime> {
    let n = note.to_lowercase();
    PASTIMES.iter().find(|p| {
        let head = p.note.split('{').next().unwrap_or(p.note).trim().to_lowercase();
        !head.is_empty() && n.starts_with(&head)
    })
}

/// True when `p` is foreign to `club_id`'s nation, checking both nation code and
/// full nation name across all of the player's nationalities (handles dual-nationals
/// and packs storing either codes or full names).
pub(crate) fn player_is_foreign(world: &World, club_id: Id, p: &crate::model::Player) -> bool {
    let Some(c) = world.club(club_id) else { return false };
    if c.nation.is_empty() {
        return false;
    }
    let club_code = c.nation.as_str();
    let club_name = world.nations.iter().find(|n| n.code == club_code).map(|n| n.name.as_str()).unwrap_or("");
    !p.person
        .nationalities()
        .any(|nat| nat.eq_ignore_ascii_case(club_code) || (!club_name.is_empty() && nat.eq_ignore_ascii_case(club_name)))
}

/// Picks a pastime that fits him and that he has not done lately.
fn pick_pastime(world: &World, career: &Career, id: Id, rng: &mut Rng) -> &'static Pastime {
    let Some(p) = world.player(id) else { return &PASTIMES[0] };
    let t = &p.hidden.personality;
    let age = world.age(&p.person);
    let foreign = player_is_foreign(world, career.club_id, p);
    let today = career.date;
    let done: Vec<&str> = career
        .talk
        .life
        .log
        .iter()
        .rev()
        .take(600)
        .filter(|a| a.who == Who::Player(id) && a.a == Activity::Leisure && a.d.days_until(today) <= tune::variety::PASTIME_DAYS())
        .filter_map(|a| pastime_of(&a.note).map(|x| x.key))
        .collect();
    let weight = |x: &Pastime| -> f64 {
        let base = match x.key {
            "gaming" | "cards" => 0.6 + f(t.sociability),
            "throwback" => 0.3 + f(t.extroversion) * 0.6,
            "family_day" | "partner" | "dog" => 0.5 + f(t.loyalty) * 0.5 + if age >= 26 { 0.4 } else { 0.0 },
            "famous" => 0.1 + f(t.extroversion) * 0.3 + f(p.reputation.current) * 0.3,
            "fans" | "cafe" => 0.3 + f(t.empathy) * 0.4,
            "shoot" => 0.1 + f(p.reputation.current) * 0.5,
            "stream" => {
                if age <= 27 {
                    0.2 + f(t.extroversion) * 0.5
                } else {
                    0.05
                }
            }
            "barber" => 0.4,
            "worship" => 0.25,
            "badges" => {
                if age >= 28 {
                    0.2 + f(t.professionalism) * 0.5
                } else {
                    0.0
                }
            }
            "language" => {
                if foreign {
                    0.6 + f(t.curiosity) * 0.5
                } else {
                    0.0
                }
            }
            "business" => {
                if age >= 26 {
                    0.1 + f(t.ambition) * 0.3
                } else {
                    0.0
                }
            }
            "courtside" | "concert" | "cinema" => 0.3 + f(t.extroversion) * 0.3,
            "mentor" => {
                if age >= 27 {
                    0.1 + f(t.empathy) * 0.4 + f(t.self_confidence) * 0.3
                } else {
                    0.0
                }
            }
            "cooking" | "reading" | "fishing" => 0.2 + f(t.curiosity) * 0.4,
            "padel" | "golf_staff" => 0.3 + f(t.sociability) * 0.3,
            "car" => 0.05 + f(t.controversy) * 0.2,
            "hometown" => {
                if foreign {
                    0.3
                } else {
                    0.2
                }
            }
            "hospital" => 0.05 + f(t.empathy) * 0.2,
            _ => 0.2,
        };
        if done.contains(&x.key) {
            base * 0.05
        } else {
            base
        }
    };
    let weights: Vec<f64> = PASTIMES.iter().map(|x| weight(x).max(0.0)).collect();
    &PASTIMES[rng.weighted_index(&weights)]
}

fn player_evening(world: &World, career: &mut Career, id: Id, next: Option<i64>, played: Option<bool>, plan: Option<Plan>, rng: &mut Rng) {
    let Some(p) = world.player(id) else { return };
    let who = Who::Player(id);
    let t = &p.hidden.personality;
    let state = career.players.get(&id).cloned().unwrap_or_default();
    let injured = state.injury_days > 0;
    let mood = i32::from(career.talk.mood(id));
    let age = world.age(&p.person);
    let soon = next.is_some_and(|d| d <= 1);
    let short_contract = p.contract.as_ref().is_some_and(|c| career.date.days_until(c.expires) < 365);
    use Activity::*;
    let plan_late_personal = plan.as_ref().map_or(0, |pl| pl.late_minutes);
    let plan_late_club = plan.as_ref().map_or(0, |pl| pl.club_late_minutes);
    let plan_cancelled = plan.as_ref().is_some_and(|pl| pl.clash_status == ClashStatus::Cancelled);
    let plan_place = plan.as_ref().map(|pl| pl.place).unwrap_or(Place::Home);
    let today = career.date;

    // Both-ways lateness: arrived late to club training after a personal midday errand.
    if plan_late_club > 0 {
        memory::remember(
            career,
            who,
            MemKind::Activity,
            &[],
            &format!("arrived {plan_late_club}m late to training from a personal errand"),
            -1,
            3,
        );
        log(
            career,
            Act {
                d: today,
                who,
                a: Personal,
                with: vec![],
                note: format!("Arrived {plan_late_club}m late to afternoon training after a trip into town"),
                heard: Some(Heard::Staff),
                reported: false,
            },
        );
        if plan_late_club >= 15 && rng.chance(0.45) {
            crate::career::extra::discipline::queue(career, id, crate::career::extra::discipline::Kind::Late);
        }
    }

    if plan_cancelled {
        return;
    }

    let (pick, planned_with) = match plan {
        Some(pl) => (pl.a, Some(pl.with)),
        None => (choose(world, career, id, next, played, rng), None),
    };
    // Hurt since the plan was made: the plan gives way.
    let (pick, planned_with) = if injured && matches!(pick, Gym | ExtraTraining | Social | Charity | Media) {
        (choose(world, career, id, next, played, rng), None)
    } else {
        (pick, planned_with)
    };
    // Both-ways lateness: rushed across town from training and arrived late to a personal/public commitment.
    if plan_late_personal > 0 && plan_place != Place::TrainingGround {
        career.talk.shift_mood(id, -1);
        if plan_late_personal >= 15 && matches!(pick, Charity | Media) {
            memory::remember(
                career,
                who,
                MemKind::Activity,
                &[],
                &format!("arrived {plan_late_personal}m late to {} after training", pick.label().to_lowercase()),
                -1,
                2,
            );
        }
    }
    let day = weekday(today);
    let me = first(world, career, who);
    match pick {
        Rest | Hobby => {
            if let Some(s) = career.players.get_mut(&id) {
                s.condition = (s.condition + 0.01).min(1.0);
            }
        }
        Gym => gym(world, career, id, rng),
        Family => {
            career.talk.shift_mood(id, 1);
            // Now and then, real news from home.
            let roll = rng.f64();
            if roll < 0.0006 && (23..=38).contains(&age) {
                career.talk.shift_mood(id, 8);
                memory::remember(career, who, MemKind::Personal, &[], "became a father", 5, 9);
                log(career, Act { d: today, who, a: Personal, with: vec![], note: "Became a father".into(), heard: Some(Heard::Told), reported: true });
                initiative::ask(
                    world,
                    career,
                    Ask::new(who, Subject::Celebration, "Big news, boss: I'm a dad! I wanted you to hear it from me.", format!("baby-{id}-{}", today.year))
                        .method(Method::Phone)
                        .days(4),
                );
            } else if roll < 0.0014 {
                career.talk.shift_mood(id, -6);
                memory::remember(career, who, MemKind::Personal, &[], "family member taken ill", -4, 8);
                log(career, Act { d: today, who, a: Personal, with: vec![], note: "A family member is ill".into(), heard: Some(Heard::Told), reported: true });
                initiative::ask(
                    world,
                    career,
                    Ask::new(
                        who,
                        Subject::Leave,
                        "Someone in my family is ill. Could I have a few days at home?",
                        format!("family-{id}-{}", today.to_days() / 60),
                    )
                    .urgent()
                    .days(3),
                );
            }
        }
        Recovery => {
            if let Some(s) = career.players.get_mut(&id) {
                s.condition = (s.condition + 0.03).min(1.0);
                if s.injury_days > 3 && t.professionalism >= 70 && rng.chance(0.12) {
                    s.injury_days -= 1;
                }
            }
            if injured {
                let heard = rng.chance(0.6).then_some(Heard::Staff);
                log(career, Act { d: today, who, a: Recovery, with: vec![], note: format!("Extra rehab work on {day} evening"), heard, reported: false });
            }
        }
        ExtraTraining => {
            extra_training(world, career, id, rng);
            if state.condition < tune::overwork::TIRED() && rng.chance(tune::overwork::KNOCK() * injury_factor(p)) {
                let days = rng.range_u32(tune::overwork::DAYS().0, tune::overwork::DAYS().1) as u16;
                hurt(world, career, id, days, "picked up a knock doing extra work on tired legs", rng);
            }
            if let Some(s) = career.players.get_mut(&id) {
                s.condition = (s.condition - 0.03).max(0.3);
            }
            if t.ambition >= 60 {
                career.talk.shift_mood(id, 1);
            }
            if let Some(coach) = world.club_staff(career.club_id).find(|s| s.role.base() == StaffRole::Coach) {
                relations::adjust(career, Who::Staff(coach.id), who, 1, 1, 0);
            }
            memory::remember(career, who, MemKind::Activity, &[], "stayed late for extra training", 1, 2);
            let heard = rng.chance(0.65).then_some(Heard::Staff);
            log(career, Act { d: today, who, a: ExtraTraining, with: vec![], note: format!("Stayed late on {day} for extra work"), heard, reported: false });
        }
        NightOut => night_out(world, career, id, soon, played == Some(true), planned_with, rng),
        Leisure => {
            let pt = pick_pastime(world, career, id, rng);
            let mates: Vec<Id> = if pt.mates {
                match planned_with {
                    Some(v) => v.iter().filter_map(|w| if let Who::Player(x) = w { Some(*x) } else { None }).collect(),
                    None => {
                        let n = 1 + rng.range_u32(0, 1) as usize;
                        pals(world, career, id, rng, n)
                    }
                }
            } else {
                vec![]
            };
            let names: Vec<String> = mates.iter().map(|m| first(world, career, Who::Player(*m))).collect();
            let company = if names.is_empty() { String::new() } else { format!(" with {}", names.join(" and ")) };
            let note = pt.note.replace("{mates}", &company);
            let with: Vec<Who> = mates.iter().map(|m| Who::Player(*m)).collect();
            for m in &mates {
                relations::adjust(career, who, Who::Player(*m), 2, 1, 0);
                relations::adjust(career, Who::Player(*m), who, 2, 1, 0);
            }
            career.talk.shift_mood(id, 1);
            if pt.key == "mentor" {
                memory::remember(career, who, MemKind::Activity, &[], "gave his evening to the academy players", 2, 3);
            }
            if let Some(s) = career.players.get_mut(&id) {
                s.condition = (s.condition + 0.005).min(1.0);
            }
            let heard = if rng.chance(0.2) { Some(Heard::Staff) } else { None };
            log(career, Act { d: today, who, a: Leisure, with, note, heard, reported: false });
        }
        Social => {
            let n = 1 + rng.range_u32(0, 2) as usize;
            let mates: Vec<Id> = match planned_with {
                Some(v) => v.iter().filter_map(|w| if let Who::Player(x) = w { Some(*x) } else { None }).collect(),
                None => pals(world, career, id, rng, n),
            };
            if mates.is_empty() {
                return;
            }
            let what = *rng.pick(&["dinner", "a round of golf", "a games night", "a film night", "a barbecue"]);
            let mut with = Vec::new();
            for m in &mates {
                relations::adjust(career, who, Who::Player(*m), 3, 1, 0);
                relations::adjust(career, Who::Player(*m), who, 3, 1, 0);
                with.push(Who::Player(*m));
            }
            for m in &mates {
                memory::remember(career, Who::Player(*m), MemKind::Friendship, &[who], &format!("{what} with {me}"), 2, 3);
            }
            let names: Vec<String> = mates.iter().map(|m| first(world, career, Who::Player(*m))).collect();
            memory::remember(career, who, MemKind::Friendship, &with, &format!("{what} with {}", names.join(" and ")), 2, 3);
            career.talk.shift_mood(id, 1);
            let heard = if rng.chance(0.25) {
                Some(Heard::Staff)
            } else if rng.chance(0.2) {
                Some(Heard::Rumour)
            } else {
                None
            };
            log(career, Act { d: today, who, a: Social, with, note: capital(&format!("{what} with {}", names.join(" and "))), heard, reported: false });
        }
        Charity => {
            career.talk.shift_mood(id, 2);
            let what = *rng.pick(&[
                "visited the children's hospital",
                "ran a coaching session at a local school",
                "helped at a food bank",
                "opened a community pitch",
            ]);
            let text = format!("{} {what}.", p.person.full_name());
            career.talk.add(today, Draft::new(Topic::Media, Scope::Public, 1, text.clone()).about(who).club(career.club_id));
            let o = outlet(world, rng);
            crate::career::news::press(world, career, &o, &text, vec![career.club_id], vec![id]);
            memory::remember(career, who, MemKind::Activity, &[], what, 2, 4);
            log(career, Act { d: today, who, a: Charity, with: vec![], note: capital(what), heard: Some(Heard::Press), reported: true });
        }
        Media => media(world, career, id, mood, rng),
        Agent => agent_meeting(world, career, id, mood, short_contract, rng),
        _ => {}
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(x) => x.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(x) => x.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Extra work on the training pitch: progress on his focus attribute, or a
/// random one, through the training system's own counters.
fn extra_training(world: &World, career: &mut Career, id: Id, rng: &mut Rng) {
    let Some(p) = world.player(id) else { return };
    if p.ability >= p.hidden.potential {
        return;
    }
    let Some(pt) = career.training.players.get_mut(&id) else { return };
    let names = crate::model::Attributes::NAMES;
    let idx =
        pt.focus.as_ref().and_then(|f| names.iter().position(|n| n == f)).unwrap_or_else(|| rng.range_u32(0, crate::model::Attributes::CORE as u32) as usize);
    if let Some(v) = pt.progress.get_mut(idx) {
        *v += 0.05;
    }
    pt.acute += 0.05;
    pt.sharpness = (pt.sharpness + 0.005).min(1.0);
}

/// Injury proneness as a multiplier, 0.5 to 1.5.
fn injury_factor(p: &crate::model::Player) -> f64 {
    0.5 + f(p.hidden.injury_proneness)
}

/// Someone hurt away from the pitch: out for some days, the medical team tells you.
fn hurt(world: &World, career: &mut Career, id: Id, days: u16, how: &str, rng: &mut Rng) {
    let _ = rng;
    let Some(p) = world.player(id) else { return };
    let full = p.person.full_name();
    if let Some(s) = career.players.get_mut(&id) {
        if s.injury_days > 0 {
            return;
        }
        s.injury_days = days;
    }
    let me = first(world, career, Who::Player(id));
    memory::remember(career, Who::Player(id), MemKind::Injury, &[], how, -2, 5);
    log(
        career,
        Act { d: career.date, who: Who::Player(id), a: Activity::Personal, with: vec![], note: capital(how), heard: Some(Heard::Staff), reported: true },
    );
    career.message("Medical team", &format!("{full} hurt away from training"), format!("{me} {how} and will miss about {days} days."));
}

/// A session in the gym: a little more tired, a little stronger, and now
/// and then a strain.
fn gym(world: &World, career: &mut Career, id: Id, rng: &mut Rng) {
    let Some(p) = world.player(id) else { return };
    let condition = career.players.get(&id).map(|s| s.condition).unwrap_or(1.0);
    if let Some(s) = career.players.get_mut(&id) {
        s.condition = (s.condition + tune::gym::CONDITION()).clamp(0.3, 1.0);
    }
    let names = crate::model::Attributes::NAMES;
    let phys = crate::model::Attributes::PHYSICAL;
    let pickname = *rng.pick(&phys);
    if p.ability < p.hidden.potential {
        if let Some(pt) = career.training.players.get_mut(&id) {
            if let Some(i) = names.iter().position(|n| *n == pickname) {
                if let Some(v) = pt.progress.get_mut(i) {
                    *v += tune::gym::PROGRESS();
                }
            }
        }
    }
    let coach = world.club_staff(career.club_id).any(|s| s.role.base() == StaffRole::FitnessCoach);
    let strain =
        tune::gym::STRAIN() * (1.0 + 2.0 * f64::from(1.0 - condition).max(0.0)) * injury_factor(p) * if coach { tune::gym::FITNESS_COACH_CUT() } else { 1.0 };
    let day = weekday(career.date);
    if rng.chance(strain) {
        let days = rng.range_u32(tune::gym::STRAIN_DAYS().0, tune::gym::STRAIN_DAYS().1) as u16;
        hurt(world, career, id, days, "strained a muscle in the gym", rng);
        return;
    }
    let what = pickname.replace('_', " ");
    let heard = rng.chance(tune::gym::NOTICED()).then_some(Heard::Staff);
    log(
        career,
        Act {
            d: career.date,
            who: Who::Player(id),
            a: Activity::Gym,
            with: vec![],
            note: format!("Worked on his {what} in the gym on {day}"),
            heard,
            reported: false,
        },
    );
}

/// True when tomorrow has no early-morning training session to be late for
/// (e.g. a rest day, +1MD recovery morning, or a day with no morning active sessions).
/// Match days are never a free morning.
fn next_morning_is_free(world: &World, career: &Career, today: Date) -> bool {
    let next_dp = training::day_plan(world, career, today.add_days(1));
    if next_dp.match_today.is_some() {
        return false;
    }
    if next_dp.rest_day || next_dp.after_match {
        return true;
    }
    if !next_dp.hourly.is_empty() {
        !next_dp
            .hourly
            .iter()
            .enumerate()
            .any(|(idx, s)| training::HOUR_STARTS.get(idx).is_some_and(|&st| st < 13 * 60) && s.is_active_player())
    } else {
        !next_dp.sessions.first().is_some_and(|s| s.is_active_player())
    }
}

fn night_out(world: &World, career: &mut Career, id: Id, soon: bool, after_win: bool, planned: Option<Vec<Who>>, rng: &mut Rng) {
    let Some(p) = world.player(id) else { return };
    let who = Who::Player(id);
    let t = &p.hidden.personality;
    let today = career.date;
    let day = weekday(today);
    let n = 1 + rng.range_u32(0, 2) as usize;
    let mates: Vec<Id> = match planned {
        Some(v) => v.iter().filter_map(|w| if let Who::Player(x) = w { Some(*x) } else { None }).collect(),
        None if rng.chance(0.6) => pals(world, career, id, rng, n),
        None => vec![],
    };
    let with: Vec<Who> = mates.iter().map(|m| Who::Player(*m)).collect();
    let hit = if soon { 0.1 } else { 0.04 };
    for x in std::iter::once(id).chain(mates.iter().copied()) {
        if let Some(s) = career.players.get_mut(&x) {
            s.condition = (s.condition - hit).max(0.3);
        }
        career.talk.shift_mood(x, 2);
    }
    for m in &mates {
        relations::adjust(career, who, Who::Player(*m), 2, 0, 0);
        relations::adjust(career, Who::Player(*m), who, 2, 0, 0);
    }
    let names: Vec<String> = mates.iter().map(|m| first(world, career, Who::Player(*m))).collect();
    let company = if names.is_empty() { String::new() } else { format!(" with {}", names.join(" and ")) };
    let why = if after_win { "celebrating the win" } else { "out late" };
    let note = format!("{why} on {day}{company}");
    // The dressing room knows; the manager may not.
    career.talk.add(
        today,
        Draft::new(Topic::Discipline, Scope::Group(Group::Dressing(career.club_id)), 1, format!("{} was {note}.", p.person.full_name()))
            .about(who)
            .club(career.club_id)
            .secret(30),
    );
    // Trouble: a photo in the papers, or a row.
    let risk = (f(t.impulsiveness) + f(t.controversy) + (1.0 - f(t.temperament))) / 3.0;
    let free_morning = next_morning_is_free(world, career, today);
    // The morning after: late for training, or hurt.
    for x in std::iter::once(id).chain(mates.iter().copied()) {
        let Some(q) = world.player(x) else { continue };
        let qt = &q.hidden.personality;
        // Late the next morning: mostly the unprofessional; a squad with a
        // free morning (rest day, +1MD recovery, or no morning session) has nothing to be late for.
        let slack = (1.0 - f(qt.professionalism)).powi(2);
        let late = if free_morning || qt.professionalism >= 75 {
            0.0
        } else {
            tune::night::LATE() * slack * if soon { tune::night::LATE_BEFORE_MATCH() } else { 1.0 }
        };
        if rng.chance(late) {
            crate::career::extra::discipline::queue(career, x, crate::career::extra::discipline::Kind::Late);
            memory::remember(career, Who::Player(x), MemKind::Activity, &[], "late for training after a night out", -1, 4);
            log(
                career,
                Act {
                    d: today,
                    who: Who::Player(x),
                    a: Activity::NightOut,
                    with: vec![],
                    note: "Late in the next morning after a night out".into(),
                    heard: Some(Heard::Staff),
                    reported: true,
                },
            );
        }
        let qrisk = (f(qt.impulsiveness) + f(qt.controversy) + (1.0 - f(qt.temperament))) / 3.0;
        if rng.chance((tune::night::INJURY_BASE() + tune::night::INJURY_RISK() * qrisk) * injury_factor(q)) {
            let days = rng.range_u32(tune::night::INJURY_DAYS().0, tune::night::INJURY_DAYS().1) as u16;
            let how = *rng.pick(&["turned an ankle on a night out", "hurt his hand in a scuffle on a night out", "slipped on the way home from a night out"]);
            hurt(world, career, x, days, how, rng);
        }
    }
    let trouble = rng.chance(risk * risk * 0.35);
    if trouble {
        let row = !mates.is_empty() && rng.chance(0.4);
        if row {
            let m = mates[0];
            relations::adjust(career, who, Who::Player(m), -8, -3, 6);
            relations::adjust(career, Who::Player(m), who, -8, -3, 6);
            let them = first(world, career, Who::Player(m));
            let me = first(world, career, who);
            memory::remember(career, who, MemKind::Row, &[Who::Player(m)], &format!("row with {them} on a night out"), -3, 7);
            memory::remember(career, Who::Player(m), MemKind::Row, &[who], &format!("row with {me} on a night out"), -3, 7);
            if tune::night::ROW_IS_INCIDENT {
                crate::career::extra::discipline::queue(career, id, crate::career::extra::discipline::Kind::BustUp);
            }
            log(
                career,
                Act {
                    d: today,
                    who,
                    a: Activity::NightOut,
                    with: with.clone(),
                    note: format!("Row with {them} on a night out ({day})"),
                    heard: None,
                    reported: false,
                },
            );
            // The captain comes to tell the manager.
            if let Some(cap) = crate::career::dynamics::captain(world, career).filter(|c| *c != id && *c != m) {
                let reason = format!("There was a bust-up between {me} and {them} on {day} night. You should hear it from me before it gets round.");
                initiative::ask(world, career, Ask::new(Who::Player(cap), Subject::Discipline, &reason, format!("row-{id}-{m}-{}", today.to_days())).days(4));
                if let Some(a) = career.talk.life.log.last_mut() {
                    a.heard = Some(Heard::Told);
                }
            }
        } else {
            let text = format!(
                "{} pictured leaving a nightclub in the early hours on {day}{}.",
                p.person.full_name(),
                if soon { ", days before a match" } else { "" }
            );
            career.talk.add(today, Draft::new(Topic::Discipline, Scope::Public, 2, text.clone()).about(who).club(career.club_id));
            let o = outlet(world, rng);
            crate::career::news::press(world, career, &o, &text, vec![career.club_id], vec![id]);
            memory::remember(career, who, MemKind::Activity, &[], "in the papers after a night out", -2, 5);
            let club = career.club_id;
            crate::career::board::shift_confidence(career, club, -tune::night::BOARD_HIT(), "A player's night out in the papers");
            log(
                career,
                Act {
                    d: today,
                    who,
                    a: Activity::NightOut,
                    with: with.clone(),
                    note: format!("In the papers after a night out on {day}"),
                    heard: Some(Heard::Press),
                    reported: true,
                },
            );
            career.message(&o, "Story in the papers", text);
        }
        return;
    }
    memory::remember(career, who, MemKind::Activity, &with, &note, 2, 2);
    let heard = rng.chance(if soon { 0.35 } else { 0.15 }).then_some(Heard::Rumour);
    log(career, Act { d: today, who, a: Activity::NightOut, with, note: capital(&note), heard, reported: false });
}

fn media(world: &World, career: &mut Career, id: Id, mood: i32, rng: &mut Rng) {
    let Some(p) = world.player(id) else { return };
    let who = Who::Player(id);
    let today = career.date;
    let full = p.person.full_name();
    let club = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();
    let o = outlet(world, rng);
    let (text, effect) = if mood <= -25 {
        (format!("{full} hints at unhappiness at {club} in a podcast interview: \"I just want to play football.\""), -1)
    } else if mood >= 25 {
        (format!("{full} on {club}: \"The best dressing room I've been in. The manager believes in us.\""), 1)
    } else {
        (format!("{full} talks about life at {club} on a fan podcast."), 0)
    };
    let truth = if effect < 0 { Truth::Rumour } else { Truth::True };
    career.talk.add(today, Draft::new(Topic::Media, Scope::Public, 2, text.clone()).about(who).club(career.club_id).truth(truth));
    if effect != 0 {
        crate::career::news::press(world, career, &o, &text, vec![career.club_id], vec![id]);
        relations::adjust(career, who, Who::User, effect * 2, 0, 0);
    }
    let what = match effect {
        -1 => "hinted at unhappiness in a podcast",
        1 => "praised the club in an interview",
        _ => "went on a fan podcast",
    };
    memory::remember(career, who, MemKind::Activity, &[], what, effect as i8, 3);
    let heard = if effect != 0 { Some(Heard::Press) } else { rng.chance(0.4).then_some(Heard::Rumour) };
    log(career, Act { d: today, who, a: Activity::Media, with: vec![], note: capital(what), heard, reported: true });
}

fn agent_meeting(world: &World, career: &mut Career, id: Id, mood: i32, short_contract: bool, rng: &mut Rng) {
    let Some(p) = world.player(id) else { return };
    let Some(agent) = p.agent_id else { return };
    let who = Who::Player(id);
    let today = career.date;
    let full = p.person.full_name();
    let unsettled = mood <= -20;
    let what = if unsettled { "met his agent to talk about a move" } else { "met his agent about his contract" };
    memory::remember(career, who, MemKind::Activity, &[Who::Agent(agent)], what, if unsettled { -1 } else { 0 }, 4);
    // Only the two of them know, unless word gets out.
    career.talk.add(
        today,
        Draft::new(Topic::Transfer, Scope::Private, 2, format!("{full} {what}.")).about(who).club(career.club_id).holder(who, "himself", Some(35)).holder(
            Who::Agent(agent),
            "the meeting",
            Some(60),
        ),
    );
    let mut heard = None;
    if unsettled && rng.chance(0.3) {
        let text = format!("{full}'s agent is said to be sounding out other clubs.");
        career.talk.add(today, Draft::new(Topic::Transfer, Scope::Public, 2, text.clone()).about(who).club(career.club_id).truth(Truth::Rumour));
        let o = outlet(world, rng);
        crate::career::news::press(world, career, &o, &text, vec![career.club_id], vec![id]);
        heard = Some(Heard::Press);
    }
    log(career, Act { d: today, who, a: Activity::Agent, with: vec![Who::Agent(agent)], note: capital(what), heard, reported: heard.is_some() });
    // Afterwards he, or the agent, may come to the player.
    if unsettled {
        initiative::ask(
            world,
            career,
            Ask::new(
                who,
                Subject::Transfer,
                "I've spoken to my agent. There is interest elsewhere and I need to know where I stand here.",
                format!("stand-{id}"),
            )
            .days(6),
        );
    } else if short_contract && !career.talk.negotiations.iter().any(|n| n.player == id && n.live()) {
        let reason = format!("I've sat down with {}. His contract is running down and we'd like to know your plans.", first(world, career, who));
        initiative::ask(world, career, Ask::new(Who::Agent(agent), Subject::Contract, &reason, format!("contract-{id}")).method(Method::Phone).days(8));
    }
}

/// What a member of staff does with an evening.
fn choose_staff(t: &Personality, role: StaffRole, rng: &mut Rng) -> Activity {
    use Activity::*;
    let coach = matches!(role.base(), StaffRole::Coach | StaffRole::Manager | StaffRole::AssistantManager);
    let w: Vec<(Activity, f64)> = vec![
        (Rest, 3.0),
        (Family, 1.5),
        (Hobby, 0.5 + f(t.curiosity) * 0.5),
        (Study, if coach { 0.3 + f(t.curiosity) * 0.6 + f(t.ambition) * 0.4 } else { 0.2 }),
        (ExtraWork, 0.2 + f(t.professionalism) * 0.6),
        (Social, f(t.sociability) * 0.5),
    ];
    w[rng.weighted_index(&w.iter().map(|x| x.1).collect::<Vec<_>>())].0
}

fn staff_evening(world: &World, career: &mut Career, id: Id, role: StaffRole, rng: &mut Rng) {
    let who = Who::Staff(id);
    let Some(t) = personality(world, who) else { return };
    use Activity::*;
    let coach = matches!(role.base(), StaffRole::Coach | StaffRole::Manager | StaffRole::AssistantManager);
    let pick = match plan_for(career, who) {
        Some(p) => p.a,
        None => choose_staff(&t, role, rng),
    };
    let today = career.date;
    let day = weekday(today);
    match pick {
        Study => {
            let has_tired = world
                .squad(career.club_id)
                .filter(|p| p.squad == crate::model::SquadRole::Senior)
                .any(|p| career.players.get(&p.id).is_some_and(|s| s.condition < 0.82 && s.injury_days == 0));
            let topic = if has_tired {
                *rng.pick(&["pressing triggers", "set pieces", "build-up play", "the next opponent", "recovery sessions"])
            } else {
                *rng.pick(&["pressing triggers", "set pieces", "build-up play", "the next opponent"])
            };
            memory::remember(career, who, MemKind::Activity, &[], &format!("studied {topic}"), 1, 2);
            let heard = rng.chance(0.3).then_some(Heard::Staff);
            log(career, Act { d: today, who, a: Study, with: vec![], note: format!("Spent {day} evening studying {topic}"), heard, reported: false });
            // Sometimes an idea worth bringing to the manager.
            if coach && career.seat.manager && rng.chance(0.08) {
                let subject = if topic == "recovery sessions" { Subject::Training } else { Subject::Tactics };
                let reason = format!("I've been looking hard at {topic}. I have an idea I'd like to show you.");
                initiative::ask(world, career, Ask::new(who, subject, &reason, format!("idea-{id}-{}", today.to_days() / 21)).days(7));
            }
        }
        ExtraWork => {
            let note = late_work(world, career, id, role, rng).unwrap_or_else(|| format!("Worked late on {day}"));
            let heard = rng.chance(0.25).then_some(Heard::Staff);
            log(career, Act { d: today, who, a: ExtraWork, with: vec![], note, heard, reported: false });
        }
        Social => {
            let others: Vec<Id> = world.club_staff(career.club_id).filter(|s| s.id != id).map(|s| s.id).collect();
            if others.is_empty() {
                return;
            }
            let o = *rng.pick(&others);
            relations::adjust(career, who, Who::Staff(o), 2, 1, 0);
            relations::adjust(career, Who::Staff(o), who, 2, 1, 0);
            let them = first(world, career, Who::Staff(o));
            // A drink can end in a disagreement about the work.
            if rng.chance(tune::staff::SOCIAL_ROW() * (1.0 - f(t.temperament))) {
                relations::adjust(career, who, Who::Staff(o), -6, -2, 4);
                relations::adjust(career, Who::Staff(o), who, -6, -2, 4);
                memory::remember(career, who, MemKind::Row, &[Who::Staff(o)], &format!("fell out with {them} over a drink"), -2, 5);
                let heard = rng.chance(0.5).then_some(Heard::Staff);
                log(
                    career,
                    Act {
                        d: today,
                        who,
                        a: Social,
                        with: vec![Who::Staff(o)],
                        note: format!("Fell out with {them} over a drink on {day}"),
                        heard,
                        reported: false,
                    },
                );
            } else {
                memory::remember(career, who, MemKind::Friendship, &[Who::Staff(o)], &format!("a drink with {them}"), 1, 2);
                let heard = rng.chance(0.15).then_some(Heard::Rumour);
                log(career, Act { d: today, who, a: Social, with: vec![Who::Staff(o)], note: format!("A drink with {them} on {day}"), heard, reported: false });
            }
        }
        Family if rng.chance(tune::staff::FAMILY_SETTLES()) => {
            // A quiet evening at home takes the edge off a hard week.
            let rel = relations::get(world, career, who, Who::User);
            if rel.trust < 50 {
                relations::adjust(career, who, Who::User, 1, 0, 0);
            }
        }
        _ => {}
    }
}

/// What working late gets done, by role. Returns the line for the log.
fn late_work(world: &World, career: &mut Career, id: Id, role: StaffRole, rng: &mut Rng) -> Option<String> {
    let club = career.club_id;
    let me = first(world, career, Who::Staff(id));
    let squad: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    match role.base() {
        StaffRole::Physio => {
            let hurt: Vec<Id> = squad.iter().copied().filter(|p| career.players.get(p).is_some_and(|s| s.injury_days > 1)).collect();
            if hurt.is_empty() || !rng.chance(tune::staff::PHYSIO_DAY_OFF()) {
                return None;
            }
            let p = *rng.pick(&hurt);
            if let Some(s) = career.players.get_mut(&p) {
                s.injury_days -= 1;
            }
            relations::adjust(career, Who::Player(p), Who::Staff(id), 2, 1, 0);
            Some(format!("Stayed late treating {}", first(world, career, Who::Player(p))))
        }
        StaffRole::Coach | StaffRole::AssistantManager | StaffRole::GoalkeepingCoach => {
            let keepers = role == StaffRole::GoalkeepingCoach;
            let pool: Vec<Id> = squad
                .iter()
                .copied()
                .filter(|p| world.player(*p).is_some_and(|x| (x.position == crate::model::Position::GK) == keepers && x.ability < x.hidden.potential))
                .filter(|p| career.players.get(p).is_none_or(|s| s.injury_days == 0))
                .collect();
            if pool.is_empty() {
                return None;
            }
            let p = *rng.pick(&pool);
            if let Some(pt) = career.training.players.get_mut(&p) {
                let names = crate::model::Attributes::NAMES;
                let idx = pt
                    .focus
                    .as_ref()
                    .and_then(|f| names.iter().position(|n| n == f))
                    .unwrap_or_else(|| rng.range_u32(0, crate::model::Attributes::CORE as u32) as usize);
                if let Some(v) = pt.progress.get_mut(idx) {
                    *v += tune::staff::COACH_PROGRESS();
                }
            }
            relations::adjust(career, Who::Player(p), Who::Staff(id), 2, 1, 0);
            relations::adjust(career, Who::Staff(id), Who::Player(p), 1, 1, 0);
            let them = first(world, career, Who::Player(p));
            memory::remember(career, Who::Player(p), MemKind::Activity, &[Who::Staff(id)], &format!("one-to-one session with {me}"), 1, 2);
            Some(format!("A one-to-one session with {them} after hours"))
        }
        StaffRole::FitnessCoach => {
            let mut tired: Vec<(f32, Id)> =
                squad.iter().filter_map(|p| career.players.get(p).filter(|s| s.injury_days == 0).map(|s| (s.condition, *p))).collect();
            tired.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let n = tired.iter().take(tune::staff::FITNESS_PLAYERS()).filter(|x| x.0 < 0.95).count();
            if n == 0 {
                return None;
            }
            for (_, p) in tired.into_iter().take(n) {
                if let Some(s) = career.players.get_mut(&p) {
                    s.condition = (s.condition + tune::staff::FITNESS_CONDITION()).min(1.0);
                }
            }
            Some(format!("Stayed late planning recovery for the {n} most tired players"))
        }
        StaffRole::Scout => {
            let known: Vec<Id> = career.recruit.knowledge.iter().filter(|(_, k)| **k < 100).map(|(p, _)| *p).collect();
            if known.is_empty() {
                return None;
            }
            let p = *rng.pick(&known);
            if let Some(k) = career.recruit.knowledge.get_mut(&p) {
                *k = k.saturating_add(tune::staff::SCOUT_KNOWLEDGE()).min(100);
            }
            let who = world.player(p).map(|x| x.person.full_name()).unwrap_or_default();
            Some(format!("Watched extra footage of {who}"))
        }
        StaffRole::Analyst => {
            let next = career.next_fixture()?;
            let opp = if next.home == club { next.away } else { next.home };
            let them = world.club(opp).map(|c| c.name.clone()).unwrap_or_default();
            if career.seat.manager && rng.chance(tune::staff::ANALYST_NOTE()) {
                let full = name(world, career, Who::Staff(id));
                career.message(
                    &full,
                    &format!("A few notes on {them}"),
                    format!(
                        "I stayed late going through {them}'s last few games. {} The full report is with the coaches.",
                        rng.pick(&[
                            "They are open on the counter when their full-backs push on.",
                            "Their centre-backs struggle against runs in behind.",
                            "They fade badly in the last twenty minutes.",
                            "They mark zonally at corners and leave the near post empty.",
                        ])
                    ),
                );
            }
            Some(format!("Stayed late breaking down {them}'s recent games"))
        }
        _ => None,
    }
}

fn owner_evening(world: &World, career: &mut Career, id: Id, rng: &mut Rng) {
    let who = Who::Owner(id);
    if !rng.chance(0.02) {
        return;
    }
    let conf = career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0);
    let full = name(world, career, who);
    let club = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();
    let (text, e) = if conf < 35.0 {
        (format!("{full} at a business dinner: \"Nobody at {club} is safe if results don't improve.\""), -2)
    } else if conf > 70.0 {
        (format!("{full}: \"We have the right people in charge at {club}.\""), 2)
    } else {
        return;
    };
    career.talk.add(career.date, Draft::new(Topic::Board, Scope::Public, 2, text.clone()).about(who).about(Who::User).club(career.club_id));
    let o = outlet(world, rng);
    crate::career::news::press(world, career, &o, &text, vec![career.club_id], vec![]);
    memory::remember(career, who, MemKind::Activity, &[Who::User], if e < 0 { "spoke publicly about results" } else { "backed the staff in public" }, e, 4);
    log(
        career,
        Act {
            d: career.date,
            who,
            a: Activity::Media,
            with: vec![],
            note: "Spoke to the press about the club".into(),
            heard: Some(Heard::Press),
            reported: true,
        },
    );
}

/// Mondays: a coach reports what the staff noticed last week.
fn staff_report(world: &World, career: &mut Career) {
    let today = career.date;
    let lines: Vec<String> = career
        .talk
        .life
        .log
        .iter()
        .filter(|a| a.heard == Some(Heard::Staff) && !a.reported && a.d.days_until(today) <= 8)
        .map(|a| format!("- {}: {}", name(world, career, a.who), lower_first(&a.note)))
        .take(12)
        .collect();
    for a in career.talk.life.log.iter_mut().filter(|a| a.heard == Some(Heard::Staff)) {
        a.reported = true;
    }
    if lines.is_empty() {
        return;
    }
    let from = world
        .club_staff(career.club_id)
        .find(|s| s.role == StaffRole::AssistantManager)
        .or_else(|| world.club_staff(career.club_id).find(|s| s.role.base() == StaffRole::Coach))
        .map(|s| s.person.full_name())
        .unwrap_or_else(|| "Your staff".into());
    career.message(
        &from,
        "Around the club this week",
        format!("A few things the staff noticed away from the sessions:\n{}\n\nMore in Home > Around the club.", lines.join("\n")),
    );
}

/// Weekly autonomous Free Will progression: multi-week personal arcs,
/// peer-to-peer dressing-room influence, and self-driven player initiative.
fn weekly_free_will(world: &World, career: &mut Career, rng: &mut Rng) {
    let club = career.club_id;
    let today = career.date;
    let squad: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    if squad.is_empty() {
        return;
    }

    // 1. Advance existing personal arcs (stage 1 -> 2 -> 3, then resolve).
    let mut escalations: Vec<(Id, ArcKind, u8, String)> = Vec::new();
    for arc in career.talk.life.arcs.iter_mut() {
        if arc.started.days_until(today) < 6 {
            continue;
        }
        if !squad.contains(&arc.player) {
            arc.stage = 9;
            continue;
        }
        let pname = world.player(arc.player).map(|p| p.person.full_name()).unwrap_or_default();
        if arc.stage == 1 && rng.chance(0.55) {
            arc.stage = 2;
            arc.heard = Some(match arc.kind {
                ArcKind::Homesick | ArcKind::ExtraGrind => Heard::Staff,
                ArcKind::PartySpiral => Heard::Rumour,
                ArcKind::AgentPush => Heard::Press,
            });
            arc.note = match arc.kind {
                ArcKind::Homesick => format!("{pname} has been withdrawn around the training ground and missing home."),
                ArcKind::PartySpiral => format!("Word around the club is {pname} has been out late several nights running."),
                ArcKind::ExtraGrind => format!("{pname} has hired a private coach and is staying late after sessions."),
                ArcKind::AgentPush => format!("{pname}'s agent has been quietly sounding out rival clubs."),
            };
            escalations.push((arc.player, arc.kind, 2, arc.note.clone()));
        } else if arc.stage == 2 && rng.chance(0.45) {
            arc.stage = 3;
            arc.note = match arc.kind {
                ArcKind::Homesick => format!("{pname} is struggling badly with homesickness — a chat, mentor or language class could help."),
                ArcKind::PartySpiral => format!("{pname}'s late nights are affecting recovery — discipline or a word is needed."),
                ArcKind::ExtraGrind => format!("{pname}'s extra self-driven training is paying off with sharper match fitness!"),
                ArcKind::AgentPush => format!("{pname}'s camp is pushing for talks over his role and future."),
            };
            escalations.push((arc.player, arc.kind, 3, arc.note.clone()));
        } else if arc.stage >= 3 && arc.started.days_until(today) > 28 {
            arc.stage = 9;
        }
    }
    career.talk.life.arcs.retain(|a| a.stage < 9);

    for (pid, kind, stage, note) in escalations {
        let (act, heard) = match kind {
            ArcKind::Homesick => (Activity::Personal, Heard::Staff),
            ArcKind::PartySpiral => (Activity::NightOut, Heard::Rumour),
            ArcKind::ExtraGrind => (Activity::ExtraTraining, Heard::Staff),
            ArcKind::AgentPush => (Activity::Agent, Heard::Press),
        };
        log(
            career,
            Act { d: today, who: Who::Player(pid), a: act, with: vec![], note: note.clone(), heard: Some(heard), reported: false },
        );
        if stage == 3 {
            match kind {
                ArcKind::ExtraGrind => {
                    if let Some(st) = career.players.get_mut(&pid) {
                        st.condition = (st.condition + 0.05).min(1.0);
                    }
                    career.talk.shift_mood(pid, 8);
                }
                ArcKind::Homesick | ArcKind::PartySpiral => {
                    career.talk.shift_mood(pid, -6);
                }
                ArcKind::AgentPush => {
                    career.talk.add(
                        today,
                        Draft::new(Topic::Transfer, Scope::Public, 1, note).about(Who::Player(pid)).club(club).truth(Truth::Rumour),
                    );
                }
            }
        }
    }

    // 2. Start at most one new personal arc if fewer than 3 active.
    if career.talk.life.arcs.len() < 3 && rng.chance(0.35) {
        let pid = *rng.pick(&squad);
        if !career.talk.life.arcs.iter().any(|a| a.player == pid) {
            if let Some(p) = world.player(pid) {
                let t = &p.hidden.personality;
                let mood = career.talk.mood(pid);
                let foreign = player_is_foreign(world, club, p);
                let chosen = if foreign && mood < 0 && t.adaptability < 55 {
                    Some((ArcKind::Homesick, format!("{} has seemed quiet lately.", p.person.first_name)))
                } else if t.professionalism < 45 && t.extroversion >= 62 {
                    Some((ArcKind::PartySpiral, format!("{} has been burning the candle at both ends.", p.person.first_name)))
                } else if t.ambition >= 72 && t.professionalism >= 68 {
                    Some((ArcKind::ExtraGrind, format!("{} started extra private sessions on his own.", p.person.first_name)))
                } else if t.ambition >= 75 && mood < -10 {
                    Some((ArcKind::AgentPush, format!("{} spoke quietly with his agent.", p.person.first_name)))
                } else {
                    None
                };
                if let Some((kind, note)) = chosen {
                    career.talk.life.arcs.push(PersonalArc { player: pid, kind, stage: 1, started: today, note, heard: None });
                }
            }
        }
    }

    // 3. Peer-to-peer dressing-room influence (senior party-lover OR model-pro captain pulling a youngster).
    let youths: Vec<Id> = squad
        .iter()
        .copied()
        .filter(|&id| world.player(id).is_some_and(|p| p.person.birth_date.age_on(today) <= 21))
        .collect();
    if !youths.is_empty() && rng.chance(0.30) {
        let kid = *rng.pick(&youths);
        let kid_name = world.player(kid).map(|p| p.person.full_name()).unwrap_or_default();
        let leader = squad
            .iter()
            .copied()
            .filter(|&id| id != kid)
            .find(|&id| world.player(id).is_some_and(|p| p.attributes.leadership >= 72 && p.hidden.personality.professionalism >= 72));
        let partier = squad
            .iter()
            .copied()
            .filter(|&id| id != kid)
            .find(|&id| world.player(id).is_some_and(|p| p.person.birth_date.age_on(today) >= 24 && p.hidden.personality.professionalism < 45 && p.hidden.personality.extroversion >= 65));
        if let Some(sen) = partier.filter(|_| rng.chance(0.5)) {
            let sname = world.player(sen).map(|p| p.person.full_name()).unwrap_or_default();
            let note = format!("{sname} dragged youngster {kid_name} along on a late night out.");
            log(career, Act { d: today, who: Who::Player(kid), a: Activity::NightOut, with: vec![Who::Player(sen)], note, heard: Some(Heard::Rumour), reported: false });
            if let Some(st) = career.players.get_mut(&kid) {
                st.condition = (st.condition - 0.04).max(0.4);
            }
        } else if let Some(cap) = leader {
            let cname = world.player(cap).map(|p| p.person.full_name()).unwrap_or_default();
            let note = format!("{cname} stayed behind with {kid_name} for extra finishing and tactical drills.");
            log(career, Act { d: today, who: Who::Player(kid), a: Activity::ExtraTraining, with: vec![Who::Player(cap)], note, heard: Some(Heard::Staff), reported: false });
            career.talk.shift_mood(kid, 5);
        }
    }
}

/// How the manager intervened on a player's active [`PersonalArc`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArcIntervention {
    /// Supportive 1-to-1 chat (reassurance, playing-time promise, future talk, or granted leave).
    TalkSupport,
    /// Praising the player's commitment/form in a 1-to-1 talk.
    TalkPraise,
    /// Firm/critical 1-to-1 word over standards or behaviour.
    TalkFirm,
    /// Club-funded language classes.
    LanguageClass,
    /// Assigning a senior mentor (Dynamics mentoring group or Training mentor).
    Mentor,
    /// Formal disciplinary warning or fine.
    Discipline,
    /// Opening contract renewal talks.
    ContractTalk,
}

/// Returns the player's currently active personal arc, if any.
pub fn active_arc(career: &Career, player_id: Id) -> Option<&PersonalArc> {
    career.talk.life.arcs.iter().find(|a| a.player == player_id)
}

/// Attempts to resolve `player_id`'s active [`PersonalArc`] via `via`.
///
/// Talk interventions require the arc to have surfaced (`stage >= 2`) so casual
/// chats don't silently clear unseen stage-1 arcs; direct club actions
/// (`LanguageClass`, `Mentor`, `Discipline`, `ContractTalk`) also nip stage-1 arcs early.
/// Returns a short confirmation note when an arc was resolved.
pub fn resolve_arc(world: &World, career: &mut Career, player_id: Id, via: ArcIntervention) -> Option<String> {
    let idx = career.talk.life.arcs.iter().position(|a| a.player == player_id)?;
    let arc = career.talk.life.arcs[idx].clone();
    let surfaced = arc.stage >= 2;
    let matches = match (arc.kind, via) {
        (ArcKind::Homesick, ArcIntervention::LanguageClass | ArcIntervention::Mentor) => true,
        (ArcKind::Homesick, ArcIntervention::TalkSupport) => surfaced,
        (ArcKind::PartySpiral, ArcIntervention::Discipline | ArcIntervention::Mentor) => true,
        (ArcKind::PartySpiral, ArcIntervention::TalkFirm) => surfaced,
        (ArcKind::AgentPush, ArcIntervention::ContractTalk) => true,
        (ArcKind::AgentPush, ArcIntervention::TalkSupport) => surfaced,
        (ArcKind::ExtraGrind, ArcIntervention::TalkPraise) => surfaced,
        _ => false,
    };
    if !matches {
        return None;
    }
    career.talk.life.arcs.remove(idx);
    let who = Who::Player(player_id);
    let today = career.date;
    let pname = world.player(player_id).map(|p| p.person.first_name.clone()).unwrap_or_else(|| "He".into());

    let (activity, heard, log_note, mem_text, summary) = match (arc.kind, via) {
        (ArcKind::Homesick, ArcIntervention::LanguageClass) => {
            career.talk.shift_mood(player_id, 6);
            relations::adjust(career, who, Who::User, 3, 1, 0);
            (
                Activity::Personal,
                Heard::Staff,
                format!("Settling in much better after starting club language classes"),
                "backed with language classes while homesick",
                format!("{pname} looks much more settled now that language classes are underway."),
            )
        }
        (ArcKind::Homesick, ArcIntervention::Mentor) => {
            career.talk.shift_mood(player_id, 6);
            relations::adjust(career, who, Who::User, 3, 1, 0);
            (
                Activity::Social,
                Heard::Staff,
                format!("Settling in better with a senior mentor looking out for him"),
                "paired with a mentor while homesick",
                format!("{pname}'s homesickness is easing with a mentor around him."),
            )
        }
        (ArcKind::Homesick, _) => {
            career.talk.shift_mood(player_id, 5);
            relations::adjust(career, who, Who::User, 3, 1, 0);
            (
                Activity::Personal,
                Heard::Told,
                format!("Feeling more settled after a supportive chat with the manager"),
                "felt supported through homesickness",
                format!("{pname} feels supported and his homesickness has eased."),
            )
        }
        (ArcKind::PartySpiral, ArcIntervention::Mentor) => {
            career.talk.shift_mood(player_id, 2);
            relations::adjust(career, who, Who::User, 2, 1, 0);
            (
                Activity::Social,
                Heard::Staff,
                format!("Calmed down off the pitch with guidance from his mentor"),
                "steadied by a senior mentor",
                format!("{pname} has quietened down off the pitch under his mentor's guidance."),
            )
        }
        (ArcKind::PartySpiral, ArcIntervention::Discipline) => {
            relations::adjust(career, who, Who::User, 0, 2, 0);
            (
                Activity::NightOut,
                Heard::Staff,
                format!("Reined in his late nights after being pulled up by the club"),
                "pulled into line over late nights",
                format!("{pname} has cut out the late nights after being disciplined."),
            )
        }
        (ArcKind::PartySpiral, _) => {
            relations::adjust(career, who, Who::User, 0, 2, 0);
            (
                Activity::NightOut,
                Heard::Told,
                format!("Agreed to rein in his late nights after a firm word from the manager"),
                "took a firm word about late nights on board",
                format!("{pname} got the message and promised to rein in the late nights."),
            )
        }
        (ArcKind::AgentPush, ArcIntervention::ContractTalk) => {
            career.talk.shift_mood(player_id, 4);
            relations::adjust(career, who, Who::User, 3, 1, 0);
            (
                Activity::Agent,
                Heard::Told,
                format!("Camp quietened down once contract talks opened"),
                "sat down for contract talks instead of letting rumours fester",
                format!("{pname}'s camp has backed off now that contract talks are open."),
            )
        }
        (ArcKind::AgentPush, _) => {
            career.talk.shift_mood(player_id, 4);
            relations::adjust(career, who, Who::User, 3, 1, 0);
            (
                Activity::Agent,
                Heard::Told,
                format!("Cleared the air with the manager over his role and future"),
                "cleared the air over his future",
                format!("{pname} cleared the air over his future and told his agent to cool it."),
            )
        }
        (ArcKind::ExtraGrind, _) => {
            if let Some(st) = career.players.get_mut(&player_id) {
                st.condition = (st.condition + 0.03).min(1.0);
            }
            if let Some(pt) = career.training.players.get_mut(&player_id) {
                pt.sharpness = (pt.sharpness + 0.04).min(1.0);
            }
            career.talk.shift_mood(player_id, 6);
            relations::adjust(career, who, Who::User, 3, 2, 0);
            (
                Activity::ExtraTraining,
                Heard::Told,
                format!("Thriving after the manager praised his extra self-training"),
                "had his extra self-training noticed and praised",
                format!("{pname} is buzzing that you noticed his extra private work."),
            )
        }
    };

    memory::remember(career, who, MemKind::Activity, &[Who::User], mem_text, 2, 5);
    log(career, Act { d: today, who, a: activity, with: vec![], note: log_note, heard: Some(heard), reported: true });
    Some(summary)
}

/// The rest of the league, lightly: a few public stories a week + rival star fallout scoops.
fn league_lives(world: &World, career: &mut Career, rng: &mut Rng) {
    let Some(league) = world.club(career.club_id).map(|c| c.competition_id) else { return };
    let clubs: Vec<Id> = career.season.leagues.get(&league).cloned().unwrap_or_default();
    let mut stories = 0;
    let own = career.club_id;
    for c in clubs.into_iter().filter(|c| *c != own) {
        if stories >= 3 || !rng.chance(0.18) {
            continue;
        }
        let squad: Vec<&crate::model::Player> = world.squad(c).filter(|p| p.squad == SquadRole::Senior).collect();
        if squad.is_empty() {
            continue;
        }
        let p = *rng.pick(&squad);
        let t = &p.hidden.personality;
        let club = world.club(c).map(|x| x.name.clone()).unwrap_or_default();
        let full = p.person.full_name();
        let (text, topic, truth) = if p.ability >= 68 && (t.ambition >= 72 || t.temperament < 40) && rng.chance(0.42) {
            (
                format!("Rival fallout: {full} has reportedly clashed with {club}'s manager and could be open to a move!"),
                Topic::Transfer,
                Truth::Rumour,
            )
        } else if u16::from(t.impulsiveness) + u16::from(t.controversy) > 110 && rng.chance(0.5) {
            (format!("{club}'s {full} pictured out late in the city."), Topic::Discipline, Truth::True)
        } else if t.ambition >= 70 && rng.chance(0.5) {
            (format!("{full} is said to feel he has outgrown {club}."), Topic::Transfer, Truth::Rumour)
        } else {
            (format!("{full} of {club} spent the week visiting local schools."), Topic::Media, Truth::True)
        };
        career.talk.add(career.date, Draft::new(topic, Scope::Public, 1, text.clone()).about(Who::Player(p.id)).club(c).truth(truth));
        let o = outlet(world, rng);
        crate::career::news::press(world, career, &o, &text, vec![c], vec![p.id]);
        stories += 1;
    }
}

/// When the career moves to another club.
pub fn reset_club(career: &mut Career) {
    career.talk.life.log.clear();
    career.talk.life.queue.clear();
    career.talk.life.plans.clear();
    career.talk.life.arcs.clear();
    career.talk.memory.last_xi.clear();
    career.talk.summons.clear();
    career.talk.language_courses.clear();
}

/// What someone has been up to, as far as the player knows: for an NPC card.
pub fn known_lately(career: &Career, who: Who, days: i64) -> Vec<&Act> {
    let today = career.date;
    career
        .talk
        .life
        .log
        .iter()
        .rev()
        .filter(|a| (a.who == who || a.with.contains(&who)) && a.heard.is_some() && a.d.days_until(today) <= days)
        .take(5)
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct PulseArcRow {
    pub player_id: Id,
    pub player_name: String,
    pub kind: ArcKind,
    pub stage: u8,
    pub note: String,
    pub channel: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PulseActivityRow {
    pub date: Date,
    pub who_name: String,
    pub player_id: Option<Id>,
    pub activity: String,
    pub note: String,
    pub channel: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FreeWillPulseView {
    pub arcs: Vec<PulseArcRow>,
    pub recent: Vec<PulseActivityRow>,
    pub objections: Vec<crate::career::will::Objection>,
    pub hidden_count: usize,
}

/// Fog-of-war Club Pulse: shows only observed personal arcs and heard free-will
/// activities, alongside current tactical objections for the starting XI.
pub fn free_will_pulse(world: &World, career: &Career) -> FreeWillPulseView {
    let today = career.date;
    let arcs: Vec<PulseArcRow> = career
        .talk
        .life
        .arcs
        .iter()
        .filter(|a| a.stage >= 2 && a.heard.is_some())
        .map(|a| PulseArcRow {
            player_id: a.player,
            player_name: world.player(a.player).map(|p| p.person.full_name()).unwrap_or_else(|| "Player".into()),
            kind: a.kind,
            stage: a.stage,
            note: a.note.clone(),
            channel: a.heard.map(|h| h.label()).unwrap_or("Rumour").into(),
        })
        .collect();
    let recent: Vec<PulseActivityRow> = career
        .talk
        .life
        .log
        .iter()
        .rev()
        .filter(|a| a.heard.is_some() && a.d.days_until(today) <= 21)
        .take(20)
        .map(|a| PulseActivityRow {
            date: a.d,
            who_name: name(world, career, a.who),
            player_id: match a.who {
                Who::Player(id) => Some(id),
                _ => None,
            },
            activity: a.a.label().into(),
            note: a.note.clone(),
            channel: a.heard.map(|h| h.label()).unwrap_or("Staff").into(),
        })
        .collect();
    let hidden_count = career
        .talk
        .life
        .log
        .iter()
        .filter(|a| a.heard.is_none() && a.d.days_until(today) <= 14)
        .count();
    let objections = if career.seat.at_club() && !career.sacked && world.club(career.club_id).is_some() {
        let club = career.club_id;
        let t = crate::career::sheets::club_tactic(world, career, club);
        let sheet = crate::career::sheets::build_sheet(world, career, club, false);
        let slots = t.slots();
        let mut lineup: Vec<Option<Id>> = vec![None; slots.len()];
        let mut used = vec![false; sheet.slots.len()];
        for (i, slot) in slots.iter().enumerate() {
            if let Some(k) = (0..sheet.slots.len()).find(|&k| !used[k] && sheet.slots[k] == *slot) {
                used[k] = true;
                lineup[i] = Some(sheet.starters[k].id);
            }
        }
        let plans = t.effective_plans(&lineup);
        crate::career::will::objections(world, career, club, &slots, &plans, &t.instructions, &t.takers, &lineup)
    } else {
        Vec::new()
    };
    FreeWillPulseView { arcs, recent, objections, hidden_count }
}
