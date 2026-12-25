//! The club's staff: who works where, how good they are at their job and at
//! the others, their contracts, and how the departments compare with the
//! rest of the division.
//!
//! Hiring and the staff search live in `recruit`; who does which job lives in
//! `duties`. This module adds contract renewals, moving someone to another
//! job, the end-of-contract rules and the overview the Staff screen shows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Contract, Id, Staff, StaffAttributes, StaffRole, World};

use super::duties::{self, Duty, Holder};
use super::market::{self, money};
use super::recruit::{self, role_limit, role_rating};
use super::training::Category;
use super::Career;

crate::knobs! {
    KNOBS in "staffing", group "club", section "Staff hiring";
    /// Failed renewal offers before a member of staff stops talking this season.
    MAX_ROUNDS: u8 = 2;
}

pub const ROLES: [StaffRole; 20] = StaffRole::ALL;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Staffing {
    /// The club secretary renews expiring staff contracts on the same
    /// terms. Off, staff whose contracts run out leave.
    #[serde(default = "yes")]
    pub auto_renew: bool,
    /// Failed renewal offers this season, by staff member.
    #[serde(default)]
    pub rounds: BTreeMap<Id, u8>,
    /// Set once clubs in an older world have filled their specialist jobs.
    #[serde(default)]
    pub populated: bool,
}

fn yes() -> bool {
    true
}

impl Default for Staffing {
    fn default() -> Self {
        Staffing { auto_renew: true, rounds: BTreeMap::new(), populated: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Department {
    Management,
    Coaching,
    Medical,
    Recruitment,
    Youth,
}

impl Department {
    pub const ALL: [Department; 5] = [Department::Management, Department::Coaching, Department::Medical, Department::Recruitment, Department::Youth];

    pub fn of(role: StaffRole) -> Department {
        if matches!(role, StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector) {
            return Department::Management;
        }
        if matches!(role, StaffRole::SportsScientist | StaffRole::HeadOfSportsScience) {
            return Department::Medical;
        }
        match role.base() {
            StaffRole::Manager | StaffRole::AssistantManager => Department::Management,
            StaffRole::Coach | StaffRole::GoalkeepingCoach | StaffRole::FitnessCoach => Department::Coaching,
            StaffRole::Physio => Department::Medical,
            StaffRole::Scout | StaffRole::Analyst => Department::Recruitment,
            StaffRole::YouthCoach => Department::Youth,
            _ => Department::Coaching,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Department::Management => "Management",
            Department::Coaching => "Coaching",
            Department::Medical => "Medical",
            Department::Recruitment => "Scouting and analysis",
            Department::Youth => "Youth development",
        }
    }
}

pub fn role_title(role: StaffRole) -> &'static str {
    duties::role_name(role)
}

fn staff_of(world: &World, id: Id) -> Option<&Staff> {
    world.staff.iter().find(|s| s.id == id)
}

/// The job someone would do best, other than manager.
pub fn best_role(a: &StaffAttributes) -> (StaffRole, u8) {
    ROLES.iter().filter(|r| **r != StaffRole::Manager).map(|&r| (r, role_rating(r, a))).max_by_key(|&(r, v)| (v, std::cmp::Reverse(r as u8))).unwrap()
}

fn can_manage(career: &Career) -> Result<Id, String> {
    if career.sacked {
        return Err("the career is over".into());
    }
    if !career.seat.at_club() {
        return Err("only the club's owner, director or manager manages the staff".into());
    }
    Ok(career.club_id)
}

fn own(world: &World, career: &Career, id: Id) -> Result<Staff, String> {
    let s = staff_of(world, id).ok_or("unknown member of staff")?;
    if s.club_id != Some(career.club_id) {
        return Err("not one of your staff".into());
    }
    if s.role == StaffRole::Manager {
        return Err("The manager's job is handled from the Club screen.".into());
    }
    if !s.role.is_backroom() {
        return Err("Board directors and national team coaches are not managed here.".into());
    }
    Ok(s.clone())
}

// ------------------------------------------------------------- contracts

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ask {
    pub wage: i64,
    pub years: u8,
    /// Offers left before they stop talking this season.
    pub rounds_left: u8,
}

/// What a member of staff wants to stay: the going rate for the job at this
/// club, but no less than a small rise and no more than a big one on what
/// they earn now.
pub fn ask(world: &World, career: &Career, s: &Staff) -> Ask {
    let tier = world.club(career.club_id).map(|c| c.tier).unwrap_or(4);
    let base = [40_000.0, 9_000.0, 3_500.0, 1_800.0, 500.0][crate::worldgen::tier_index(tier)];
    let going = base * s.role.wage_share() * (0.6 + f64::from(s.reputation) / 100.0) * recruit::badge_wage_mult(s);
    let current = s.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0) as f64;
    let want = if current > 0.0 { going.clamp(current * 1.05, current * 1.3) } else { going };
    let wage = ((want / 50.0).round() as i64 * 50).max(100);
    let age = world.age(&s.person);
    let years = if age >= 60 {
        1
    } else if age >= 50 {
        2
    } else {
        3
    };
    let used = career.staffing.rounds.get(&s.id).copied().unwrap_or(0);
    Ask { wage, years, rounds_left: MAX_ROUNDS().saturating_sub(used) }
}

/// Offers a member of staff a new contract.
pub fn renew(world: &mut World, career: &mut Career, staff_id: Id, wage: i64, years: u8) -> Result<String, String> {
    let club = can_manage(career)?;
    let s = own(world, career, staff_id)?;
    let name = s.person.full_name();
    if !(1..=4).contains(&years) {
        return Err("a staff contract runs 1 to 4 years".into());
    }
    let a = ask(world, career, &s);
    if a.rounds_left == 0 {
        return Err(format!("{name} will not discuss a new contract again this season."));
    }
    let current = s.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
    if (wage - current).max(0) > market::wage_room(world, club) {
        return Err(format!("That rise would break the wage budget ({} a week free).", money(market::wage_room(world, club).max(0))));
    }
    // A longer deal than they want is worth a little to them, a shorter one costs.
    let want = a.wage as f64 * (1.0 + 0.04 * (f64::from(a.years) - f64::from(years)));
    if (wage as f64) < want * 0.95 {
        let used = career.staffing.rounds.entry(staff_id).or_insert(0);
        *used += 1;
        let left = MAX_ROUNDS().saturating_sub(*used);
        return Ok(if left == 0 {
            format!("{name} turned it down and will not talk again this season.")
        } else {
            format!("{name} turned it down. He wants about {} a week over {} years.", money((want / 50.0).round() as i64 * 50), years)
        });
    }
    let mut expires = recruit::staff_contract_end(career.date, years);
    // A renewal always extends an existing contract by at least one season.
    if let Some(cur_exp) = s.contract.as_ref().map(|c| c.expires) {
        if expires <= cur_exp {
            expires = Date::new(cur_exp.year + 1, 6, 30);
        }
    }
    if let Some(x) = world.staff.iter_mut().find(|x| x.id == staff_id) {
        x.contract = Some(Contract { wage_weekly: wage, expires, squad_number: None, release_clause: None, terms: Default::default() });
    }
    career.staffing.rounds.remove(&staff_id);
    Ok(format!("{name} signed until {expires} on {} a week.", money(wage)))
}

/// Cleans up all career state tied to a staff member who has left the user's club
/// (released, contract expired, retired, or poached).
pub(crate) fn on_staff_departed(world: &World, career: &mut Career, staff_id: Id) {
    career.recruit.assignments.retain(|a| a.scout_id != staff_id);
    super::scouting::on_scout_left(career, staff_id);
    for ids in career.training.coaches.values_mut() {
        ids.retain(|&i| i != staff_id);
    }
    career.staffing.rounds.remove(&staff_id);
    career.extra.staffroom.courses.retain(|c| c.staff != Some(staff_id));
    career.extra.staffroom.retiring.retain(|&i| i != staff_id);
    duties::ensure(world, career);
}

/// Moves a member of staff to another job.
pub fn change_role(world: &mut World, career: &mut Career, staff_id: Id, role: StaffRole) -> Result<String, String> {
    let club = can_manage(career)?;
    let s = own(world, career, staff_id)?;
    if role == StaffRole::Manager {
        return Err("The manager is appointed from the Club screen.".into());
    }
    if !role.is_backroom() {
        return Err("Staff cannot be moved into board or national team roles.".into());
    }
    if role == s.role {
        return Err("that is already his job".into());
    }
    let have = world.club_staff(club).filter(|x| x.role == role).count();
    if have >= role_limit(role) {
        return Err(format!("The club already has {have} in that job, the most it can employ."));
    }
    if let Some(x) = world.staff.iter_mut().find(|x| x.id == staff_id) {
        x.role = role;
    }
    // A scout who leaves scouting drops his assignments and scouting state.
    if s.role.base() == StaffRole::Scout && role.base() != StaffRole::Scout {
        career.recruit.assignments.retain(|a| a.scout_id != staff_id);
        super::scouting::on_scout_left(career, staff_id);
    }
    // A coach who moves to a non-training role leaves his training groups.
    let can_coach = matches!(
        role.base(),
        StaffRole::Manager | StaffRole::AssistantManager | StaffRole::Coach | StaffRole::FitnessCoach | StaffRole::GoalkeepingCoach
    );
    if !can_coach {
        for ids in career.training.coaches.values_mut() {
            ids.retain(|&i| i != staff_id);
        }
    }
    // Active coaching courses are cancelled if they move to a non-coaching role.
    if !super::extra::staffroom::is_coaching_role(role) {
        career.extra.staffroom.courses.retain(|c| c.staff != Some(staff_id));
    }
    duties::ensure(world, career);
    let text = format!("{} is now the club's {}, at {} for the job.", s.person.full_name(), role_title(role).to_lowercase(), role_rating(role, &s.attributes));
    career.message("Club secretary", "Staff change", text.clone());
    Ok(text)
}

pub fn set_auto_renew(career: &mut Career, on: bool) -> Result<(), String> {
    can_manage(career)?;
    career.staffing.auto_renew = on;
    Ok(())
}

/// Run when a career starts (and once for a save from before this existed):
/// clubs with empty staff jobs get new random people in them (core jobs by tier, specialists by
/// stature, so small clubs still leave most specialist jobs empty), and the
/// unattached pool is restocked. The player's own club is filled only the
/// first time, so jobs the player leaves empty stay empty, and it never gets
/// a new manager.
pub fn catch_up(world: &mut World, career: &mut Career, pack: &crate::pack::Pack) {
    let own = career.club_id;
    if career.staffing.populated {
        // Filled when the career began (other clubs refill their jobs each
        // month as the game runs): loading a save changes nothing here.
        return;
    }
    let first = career.seat.at_club();
    career.staffing.populated = true;
    let before = world.staff.iter().map(|s| s.id).max().unwrap_or(0);
    // The player's club is skipped here and filled below without a manager.
    crate::worldgen::top_up_staff(pack, world, world.meta.seed, Some(own));
    if !first || crate::worldgen::top_up_club(pack, world, world.meta.seed, own, false) == 0 {
        return;
    }
    let joined: Vec<String> = world
        .club_staff(own)
        .filter(|s| s.id > before)
        .map(|s| {
            format!(
                "{} ({}, {} a week)",
                s.person.full_name(),
                role_title(s.role).to_lowercase(),
                super::market::money(s.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0))
            )
        })
        .collect();
    if !joined.is_empty() {
        career.message(
            "Club secretary",
            "New backroom staff",
            format!(
                "We have filled the empty jobs a club of our size should have: {}. You can see them, and hand them responsibilities, on the Staff screen.",
                joined.join(", ")
            ),
        );
    }
}

/// Warns about staff contracts that run out at the end of the season.
pub(crate) fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    if !career.seat.at_club() || career.sacked || career.staffing.auto_renew {
        return;
    }
    if !((today.month == 1 && today.day == 2) || (today.month == 4 && today.day == 1) || (today.month == 6 && today.day == 1)) {
        return;
    }
    let end = Date::new(if today.month >= 7 { today.year + 1 } else { today.year }, 6, 30);
    let names: Vec<String> = world
        .club_staff(career.club_id)
        .filter(|s| s.role != StaffRole::Manager && s.contract.as_ref().is_some_and(|c| c.expires <= end))
        .map(|s| format!("{} ({})", s.person.full_name(), role_title(s.role).to_lowercase()))
        .collect();
    if !names.is_empty() {
        career.message(
            "Club secretary",
            "Staff contracts ending",
            format!("These staff contracts end on 30 June and they will leave unless you offer new deals on the Staff screen: {}.", names.join(", ")),
        );
    }
}

/// At the rollover: the career's club keeps or loses staff whose contracts
/// ran out, by the auto-renew setting. Staff still at the club afterwards
/// are extended by the general rollover, as before.
pub(crate) fn rollover(world: &mut World, career: &mut Career) {
    let today = career.date;
    career.staffing.rounds.clear();
    if career.staffing.auto_renew || !career.seat.at_club() {
        return;
    }
    let club = career.club_id;
    let mut left = Vec::new();
    for s in world.staff.iter_mut() {
        if s.club_id == Some(club) && s.role.is_backroom() && s.role != StaffRole::Manager && s.contract.as_ref().is_some_and(|c| c.expires < today) {
            left.push((s.id, s.role, format!("{} ({})", s.person.full_name(), role_title(s.role).to_lowercase())));
            s.club_id = None;
            s.contract = None;
        }
    }
    if left.is_empty() {
        return;
    }
    for (id, _, _) in &left {
        on_staff_departed(world, career, *id);
    }
    let names: Vec<String> = left.into_iter().map(|l| l.2).collect();
    career.message(
        "Club secretary",
        "Staff left",
        format!("Their contracts ran out and they have left: {}. Hire replacements on the Staff screen.", names.join(", ")),
    );
}

// ------------------------------------------------------------------ views

#[derive(Debug, Clone, Serialize)]
pub struct StaffRow {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub nationality: String,
    pub role: StaffRole,
    pub role_title: String,
    pub department: Department,
    pub reputation: u8,
    /// How good they are at their job, 1 to 100.
    pub rating: u8,
    pub best_role: StaffRole,
    pub best_rating: u8,
    pub attributes: StaffAttributes,
    pub wage: Option<i64>,
    pub expires: Option<Date>,
    pub months_left: Option<i64>,
    /// Staff duties they hold.
    pub duties: Vec<String>,
    /// Training groups they coach.
    pub coaches: Vec<String>,
    /// Short warnings: "Contract ends soon", "Stretched", "Better as ...".
    pub flags: Vec<String>,
    pub is_me: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Slot {
    pub role: StaffRole,
    pub title: String,
    pub have: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DepartmentView {
    pub department: Department,
    pub title: String,
    pub staff: Vec<StaffRow>,
    /// Average rating of the department's best people, 0 when empty.
    pub strength: u8,
    /// Place among the clubs of the division, 1 is best.
    pub rank: usize,
    pub clubs: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct StaffView {
    pub departments: Vec<DepartmentView>,
    pub slots: Vec<Slot>,
    pub staff_wages: i64,
    pub player_wages: i64,
    pub wage_budget: i64,
    pub wage_room: i64,
    pub can_manage: bool,
    pub auto_renew: bool,
    pub expiring: usize,
}

fn my_staff_id(career: &Career) -> Option<Id> {
    match career.seat.person {
        Some(super::roles::PersonSeat::Staff { id, .. }) => Some(id),
        _ => None,
    }
}

fn row(world: &World, career: &Career, s: &Staff, held: &BTreeMap<Id, Vec<String>>) -> StaffRow {
    let today = career.date;
    let rating = role_rating(s.role, &s.attributes);
    let (best, best_rating) = best_role(&s.attributes);
    let months_left = s.contract.as_ref().map(|c| today.days_until(c.expires) / 30);
    let duties = held.get(&s.id).cloned().unwrap_or_default();
    let coaches: Vec<String> =
        Category::ALL.iter().filter(|c| career.training.coaches.get(c).is_some_and(|v| v.contains(&s.id))).map(|c| c.name().to_string()).collect();
    let mut flags = Vec::new();
    if months_left.is_some_and(|m| m < 6) && s.role != StaffRole::Manager {
        flags.push("Contract ends soon".to_string());
    }
    if duties.len() > duties::COMFORTABLE_LOAD() {
        flags.push("Stretched".to_string());
    }
    if best != s.role && best_rating >= rating + 10 && s.role != StaffRole::Manager {
        flags.push(format!("Better as {}", role_title(best).to_lowercase()));
    }
    StaffRow {
        id: s.id,
        name: s.person.full_name(),
        age: world.age(&s.person),
        nationality: s.person.nationality.clone(),
        role: s.role,
        role_title: role_title(s.role).into(),
        department: Department::of(s.role),
        reputation: s.reputation,
        rating,
        best_role: best,
        best_rating,
        attributes: s.attributes.clone(),
        wage: s.contract.as_ref().map(|c| c.wage_weekly),
        expires: s.contract.as_ref().map(|c| c.expires),
        months_left,
        duties,
        coaches,
        flags,
        is_me: my_staff_id(career) == Some(s.id),
    }
}

/// A department's strength at a club: the mean rating of its best people
/// (as many as a typical club employs), the manager aside.
fn strength(world: &World, club: Id, dept: Department) -> u8 {
    let take = match dept {
        Department::Management => 1,
        Department::Coaching => 4,
        Department::Medical => 2,
        Department::Recruitment => 3,
        Department::Youth => 1,
    };
    // The manager is left out: the player may be the manager, and the
    // manager is judged on results, not here.
    let mut v: Vec<u8> =
        world.club_staff(club).filter(|s| s.role != StaffRole::Manager && Department::of(s.role) == dept).map(|s| role_rating(s.role, &s.attributes)).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    // Empty places count as nothing, so a thin department ranks low.
    let sum: u32 = v.iter().take(take).map(|&x| u32::from(x)).sum();
    (sum / take as u32) as u8
}

pub fn view(world: &World, career: &Career) -> StaffView {
    let club = career.club_id;
    let mut held: BTreeMap<Id, Vec<String>> = BTreeMap::new();
    for d in Duty::ALL {
        if let Holder::Staff { id } = duties::holder(career, d) {
            held.entry(id).or_default().push(d.title().to_string());
        }
    }
    let rivals: Vec<Id> =
        world.club(club).map(|c| world.clubs.iter().filter(|x| x.competition_id == c.competition_id).map(|x| x.id).collect()).unwrap_or_default();
    let departments = Department::ALL
        .iter()
        .map(|&dept| {
            let mut staff: Vec<StaffRow> = world.club_staff(club).filter(|s| Department::of(s.role) == dept).map(|s| row(world, career, s, &held)).collect();
            staff.sort_by_key(|r| (r.role as u8, std::cmp::Reverse(r.rating), r.id));
            let mine = strength(world, club, dept);
            let rank = 1 + rivals.iter().filter(|&&c| c != club && strength(world, c, dept) > mine).count();
            DepartmentView { department: dept, title: dept.title().into(), staff, strength: mine, rank, clubs: rivals.len().max(1) }
        })
        .collect();
    let slots = ROLES
        .iter()
        .map(|&r| {
            let mine = r == StaffRole::Manager && career.seat.manager;
            Slot {
                role: r,
                title: if mine { "Manager (you)".into() } else { role_title(r).into() },
                have: world.club_staff(club).filter(|s| s.role == r).count() + usize::from(mine),
                limit: role_limit(r),
            }
        })
        .collect();
    let (player_wages, staff_wages) = market::weekly_wages(world, club);
    let today = career.date;
    let expiring =
        world.club_staff(club).filter(|s| s.role != StaffRole::Manager && s.contract.as_ref().is_some_and(|c| today.days_until(c.expires) < 183)).count();
    StaffView {
        departments,
        slots,
        staff_wages,
        player_wages,
        wage_budget: world.club(club).map(|c| c.finances.wage_budget_weekly).unwrap_or(0),
        wage_room: market::wage_room(world, club),
        can_manage: can_manage(career).is_ok(),
        auto_renew: career.staffing.auto_renew,
        expiring,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RoleFit {
    pub role: StaffRole,
    pub title: String,
    pub rating: u8,
    /// Room in the club for one more.
    pub open: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StaffProfile {
    pub row: StaffRow,
    pub fits: Vec<RoleFit>,
    pub ask: Option<Ask>,
    pub preferred_formation: String,
    pub preferred_style: crate::model::PlayingStyle,
    /// What releasing him would cost now.
    pub release_cost: i64,
    pub can_manage: bool,
    /// Every rating, preference and character trait, grouped for display.
    pub sheet: Vec<crate::attrs::SheetGroup>,
    /// What the job is for, in a sentence.
    pub job: String,
    /// Duties someone in this job can be handed on the Responsibilities tab.
    pub can_do: Vec<String>,
}

/// What each job is for.
pub fn job_text(role: StaffRole) -> &'static str {
    use StaffRole::*;
    match role {
        Manager => "Runs the first team: tactics, selection and the dressing room.",
        AssistantManager => "The manager's right hand: can pick the team, run training, brief on opponents and handle paperwork.",
        Coach => "Coaches the first team in training; good ones lift the attributes they teach.",
        GoalkeepingCoach => "Trains the goalkeepers.",
        FitnessCoach => "Keeps the squad fit and sharp; can watch players' workloads.",
        Physio => "Treats injuries and decides how they are handled.",
        Scout => "Watches players on assignments and reports back.",
        Analyst => "Studies matches: our performances and the next opponent.",
        YouthCoach => "Coaches the academy and spots who is ready to step up.",
        DirectorOfFootball => "Runs the football business: staff appointments, bids, renewals and recruitment strategy.",
        TechnicalDirector => "Sets the club's football direction and oversees coaching and recruitment staff.",
        HeadOfYouthDevelopment => "Leads the academy: its coaching, intakes and promotions to the senior squad.",
        LoanManager => "Places young players on loan where they will play, and keeps an eye on them there.",
        ChiefScout => "Leads the scouts: decides where they look and what they look for.",
        RecruitmentAnalyst => "Uses data to find players worth scouting.",
        HeadPerformanceAnalyst => "Leads match analysis and prepares opposition reports.",
        SetPieceCoach => "Designs set-piece routines and picks the takers.",
        SportsScientist => "Measures players' workloads and recovery to keep them fit and injury-free.",
        HeadOfSportsScience => "Leads sports science: workloads, recovery and injury prevention.",
        HeadPhysio => "Leads the medical team and decides how injuries are treated.",
        ViceChairman => "Deputises for the owner on the board and keeps the other directors in line.",
        ChiefExecutive => "Runs the club as a business day to day: staff outside football, contracts, the stadium and the books.",
        FinanceDirector => "Keeps the accounts, the budgets and the financial rules.",
        CommercialDirector => "Sponsors, kit deals, the club shop and match-day income.",
        NonExecutiveDirector => "Sits on the board and gives the owner an outside view.",
        NationalCoach => "Picks and coaches a national team in the international windows and at tournaments.",
    }
}

pub fn profile(world: &World, career: &Career, staff_id: Id) -> Result<StaffProfile, String> {
    let s = staff_of(world, staff_id).ok_or("unknown member of staff")?;
    if s.club_id != Some(career.club_id) || !s.role.is_backroom() {
        return Err("not one of your staff".into());
    }
    let mut held: BTreeMap<Id, Vec<String>> = BTreeMap::new();
    for d in Duty::ALL {
        if let Holder::Staff { id } = duties::holder(career, d) {
            held.entry(id).or_default().push(d.title().to_string());
        }
    }
    let club = career.club_id;
    let fits = ROLES
        .iter()
        .filter(|r| **r != StaffRole::Manager)
        .map(|&r| RoleFit {
            role: r,
            title: role_title(r).into(),
            rating: role_rating(r, &s.attributes),
            open: r != s.role && world.club_staff(club).filter(|x| x.role == r).count() < role_limit(r),
        })
        .collect();
    let manager = s.role == StaffRole::Manager;
    Ok(StaffProfile {
        sheet: crate::attrs::sheet(world, crate::talk::Who::Staff(s.id)),
        row: row(world, career, s, &held),
        fits,
        ask: (!manager).then(|| ask(world, career, s)),
        preferred_formation: s.preferred_formation.clone(),
        preferred_style: s.preferred_style,
        release_cost: if manager { 0 } else { recruit::compensation(career.date, s) },
        can_manage: can_manage(career).is_ok() && !manager && my_staff_id(career) != Some(s.id),
        job: job_text(s.role).into(),
        can_do: duties::duties_for(career, s.role).into_iter().map(|d| d.title().to_string()).collect(),
    })
}
