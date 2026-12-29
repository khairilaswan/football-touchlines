//! The job market: vacancies at other clubs, applications, interviews and
//! offers, resigning, and carrying on after a sacking.
//!
//! A manager who is dismissed is out of work, not out of the game: the
//! world keeps turning (`pass_days`) while he applies for jobs, and
//! `take_job` seats the career at a new club.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, ccell, cell, fact, facts, note, row, tab, table, toned, Block, Page};
use crate::career::{market, news, Career};
use crate::date::Date;
use crate::model::{Id, StaffRole, World};
use crate::pack::Pack;
use crate::rng::{hash_str, Rng};

crate::knobs! {
    KNOBS in "jobs", group "board", section "Job market";
    /// Days a club takes to fill the manager's job.
    OPEN_DAYS: i64 = 14;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Applied,
    Interview,
    Offered,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Opening {
    pub club: Id,
    pub since: Date,
    pub closes: Date,
    /// The club asked for the player by name.
    #[serde(default)]
    pub approach: bool,
    #[serde(default)]
    pub stage: Option<Stage>,
    /// Interview answers so far (0 to 2 each).
    #[serde(default)]
    pub answers: Vec<u8>,
    #[serde(default)]
    pub wage: i64,
    #[serde(default)]
    pub years: u8,
    /// The day the club replies to an application.
    #[serde(default)]
    pub reply_on: Option<Date>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Spell {
    pub club: Id,
    pub from: Date,
    pub to: Option<Date>,
    /// "Sacked", "Resigned", "Left for another club".
    #[serde(default)]
    pub ended: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Jobs {
    #[serde(default)]
    pub openings: Vec<Opening>,
    #[serde(default)]
    pub spells: Vec<Spell>,
    /// The player's standing as a manager, 0 to 100 (unset until first needed).
    #[serde(default)]
    pub standing: Option<f32>,
    #[serde(default)]
    pub out_of_work_since: Option<Date>,
    /// The last day a club approached an out-of-work manager.
    #[serde(default)]
    pub last_approach: Option<Date>,
}

/// Careers that use the job market: a manager who does not own the club.
pub fn applies(career: &Career) -> bool {
    career.seat.person.is_none() && !career.seat.owner && (career.seat.manager || career.extra.jobs.out_of_work_since.is_some())
}

pub fn out_of_work(career: &Career) -> bool {
    career.extra.jobs.out_of_work_since.is_some()
}

pub fn standing(career: &Career) -> f32 {
    career.extra.jobs.standing.unwrap_or_else(|| f32::from(career.profile.background.reputation()))
}

fn shift_standing(career: &mut Career, by: f32) {
    let v = (standing(career) + by).clamp(1.0, 100.0);
    career.extra.jobs.standing = Some(v);
}

fn ensure_spell(career: &mut Career) {
    if career.extra.jobs.spells.is_empty() && !out_of_work(career) {
        let from = career.profile.started.unwrap_or(career.date);
        career.extra.jobs.spells.push(Spell { club: career.club_id, from, to: None, ended: String::new() });
    }
}

/// Archives the outgoing club's active FFP strikes and embargo into the
/// per-club maps so leaving, resigning or being sacked never drops sanctions
/// on the departed club or leaks them onto an unemployed manager.
fn archive_outgoing_fairplay(career: &mut Career, old_club: Id) {
    if old_club == 0 {
        return;
    }
    if let Some(until) = career.extra.fairplay.embargo_until.take().filter(|d| *d >= career.date) {
        let entry = career.extra.fairplay.embargoes.entry(old_club).or_insert(until);
        *entry = (*entry).max(until);
    }
    let strikes = std::mem::take(&mut career.extra.fairplay.strikes);
    if strikes > 0 {
        let entry = career.extra.fairplay.ai_strikes.entry(old_club).or_insert(0);
        *entry = (*entry).max(strikes);
    }
    career.extra.fairplay.warned = 0;
}

/// Called by the board in place of ending the career: the manager is out
/// of work and the old club appoints someone else.
pub fn dismissed(world: &mut World, career: &mut Career) {
    if !applies(career) || out_of_work(career) {
        return;
    }
    ensure_spell(career);
    super::super::wallet::settle_pay(career);
    let today = career.date;
    if let Some(s) = career.extra.jobs.spells.last_mut() {
        s.to = Some(today);
        s.ended = "Sacked".into();
    }
    career.extra.jobs.out_of_work_since = Some(today);
    career.talk.summons.clear();
    career.talk.language_courses.clear();
    shift_standing(career, -6.0);
    let old = career.club_id;
    archive_outgoing_fairplay(career, old);
    // The seat is empty from now on, so the old club hires as any other.
    career.seat.manager = false;
    super::super::replace_manager(world, career, old, None);
    career.seat.manager = true;
    career.message(
        "Agent",
        "What happens next",
        "You are out of work, but not out of the game. Open the job centre to see which clubs are looking for a manager, apply, and let the days pass while they decide.".into(),
    );
}

pub fn resign(world: &mut World, career: &mut Career) -> Result<String, String> {
    if !applies(career) || out_of_work(career) || career.sacked {
        return Err("You have no manager's job to resign from.".into());
    }
    ensure_spell(career);
    super::super::wallet::settle_pay(career);
    let today = career.date;
    if let Some(s) = career.extra.jobs.spells.last_mut() {
        s.to = Some(today);
        s.ended = "Resigned".into();
    }
    let name = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();
    career.extra.jobs.out_of_work_since = Some(today);
    career.sacked = true;
    career.retired_spectator = false;
    career.board.ultimatum = None;
    career.talk.summons.clear();
    career.talk.language_courses.clear();
    shift_standing(career, -2.0);
    let old = career.club_id;
    archive_outgoing_fairplay(career, old);
    career.seat.manager = false;
    super::super::replace_manager(world, career, old, None);
    career.seat.manager = true;
    career.message("Board", "Resignation accepted", format!("The board of {name} has accepted your resignation and wishes you well."));
    Ok(format!("You have resigned as manager of {name}."))
}

/// Career legacy snapshot returned when a manager formally retires.
#[derive(Debug, Clone, Serialize)]
pub struct RetirementSummary {
    pub name: String,
    pub role: String,
    pub club: String,
    pub days_in_job: i64,
    pub clubs_managed: usize,
    pub seasons_managed: usize,
    pub trophies: Vec<crate::career::profile::Trophy>,
    pub reputation: u8,
    pub reputation_word: String,
    pub date: Date,
}

/// Formally retires the current manager and enters Spectator Mode in the same living world.
/// From Spectator Mode, the player can keep simulating/watching the world or start a new manager
/// in the same world while preserving all history, trophies, records, and current date.
pub fn retire(world: &mut World, career: &mut Career) -> Result<RetirementSummary, String> {
    let prof = crate::career::profile::my_profile(world, career);
    let today = career.date;
    let club_name = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();

    if !out_of_work(career) && !career.sacked {
        ensure_spell(career);
        super::super::wallet::settle_pay(career);
        if let Some(s) = career.extra.jobs.spells.last_mut() {
            s.to = Some(today);
            s.ended = "Retired".into();
        }
        career.board.ultimatum = None;
        let old = career.club_id;
        archive_outgoing_fairplay(career, old);
        let was_manager = career.seat.manager;
        if was_manager {
            career.seat.manager = false;
            super::super::replace_manager(world, career, old, None);
            career.seat.manager = true;
        }
    }

    career.extra.jobs.out_of_work_since = Some(today);
    career.sacked = true;
    career.retired_spectator = true;

    let clubs_managed = career.extra.jobs.spells.len().max(1);
    let seasons_managed = career.history.len();

    career.message(
        "Football World",
        "Retirement announced",
        format!(
            "{} has officially retired from management{}. You are now in Spectator Mode — you can continue watching this football world unfold or start a new manager in the same world at any time.",
            prof.name,
            if club_name.is_empty() { String::new() } else { format!(" after leaving {club_name}") }
        ),
    );

    Ok(RetirementSummary {
        name: prof.name,
        role: prof.role,
        club: prof.club,
        days_in_job: prof.days_in_job,
        clubs_managed,
        seasons_managed,
        trophies: prof.trophies,
        reputation: prof.reputation,
        reputation_word: prof.reputation_word.to_string(),
        date: today,
    })
}

/// Starts a fresh manager career inside the same living world (preserving date, history, Elo,
/// competitions, and player/staff records) at `club`.
pub fn start_new_manager_in_world(
    world: &mut World,
    career: &mut Career,
    pack: &Pack,
    club: Id,
    first_name: Option<String>,
    last_name: Option<String>,
) -> Result<String, String> {
    let club_name = world.club(club).map(|c| c.name.clone()).ok_or("No such club.")?;
    let today = career.date;

    // If still actively employed at another club, vacate it cleanly first.
    if !out_of_work(career) && !career.sacked && career.club_id != club {
        let old = career.club_id;
        career.seat.manager = false;
        super::super::replace_manager(world, career, old, None);
    }

    if let Some(f) = first_name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        career.profile.first_name = f;
    }
    if let Some(l) = last_name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        career.profile.last_name = l;
    }
    career.seat = crate::career::Seat::club(false, true);
    career.retired_spectator = false;
    career.extra.jobs.spells = vec![Spell { club, from: today, to: None, ended: String::new() }];
    career.extra.jobs.standing = None;
    career.extra.jobs.openings.retain(|x| x.club != club);

    move_to(world, career, pack, club);
    crate::career::profile::start(world, career);

    let comp = world
        .club(club)
        .and_then(|c| world.competition(c.competition_id))
        .map(|c| c.name.clone())
        .unwrap_or_default();
    news::manager_change(world, career, club, None, career.profile.name());
    career.message(
        "Board",
        "Welcome",
        format!(
            "Welcome to {club_name}. You begin a new chapter in {comp} today. The board has set out its expectations on the Board screen."
        ),
    );
    super::super::agenda::schedule_milestone_press(career, format!("New appointment press conference — {club_name}"), 1);
    Ok(format!("You are now the manager of {club_name}."))
}

/// A club the game runs is about to sack its manager. Returns true when
/// the job is held open for applications instead of being filled today.
pub fn hold_vacancy(world: &mut World, career: &mut Career, club: Id) -> bool {
    if !applies(career) || club == career.club_id {
        return false;
    }
    if !world.club(club).and_then(|c| world.competition(c.competition_id)).is_some_and(|c| c.playable) {
        return false;
    }
    if career.extra.jobs.openings.iter().any(|o| o.club == club) {
        return true;
    }
    open(world, career, club, false);
    true
}

fn open(world: &mut World, career: &mut Career, club: Id, approach: bool) {
    let old: Vec<Id> = world.club_staff(club).filter(|s| s.role == StaffRole::Manager).map(|s| s.id).collect();
    let old_name = world.staff.iter().find(|s| old.contains(&s.id)).map(|s| s.person.full_name());
    for s in world.staff.iter_mut().filter(|s| old.contains(&s.id)) {
        s.club_id = None;
        s.contract = None;
    }
    if old_name.is_some() {
        news::manager_change(world, career, club, old_name, None);
    }
    let today = career.date;
    career.extra.jobs.openings.push(Opening {
        club,
        since: today,
        closes: today.add_days(OPEN_DAYS()),
        approach,
        stage: None,
        answers: vec![],
        wage: 0,
        years: 0,
        reply_on: None,
    });
}

/// Opens the summer's vacancies when a new manager career starts so the Job
/// Centre is active from day one. Clubs that start without a manager (a real
/// database's own vacancies) are open first. Only a made-up world tops this up
/// by having a few clubs part company with their manager, and each of those
/// makes the news; a real database's opening day stays as it was.
pub fn seed_initial_vacancies(world: &mut World, career: &mut Career) {
    if !applies(career) || !career.extra.jobs.openings.is_empty() {
        return;
    }
    let mut rng = Rng::new(career.seed).fork("initial-vacancies");
    let has_manager = |world: &World, id: Id| world.club_staff(id).any(|s| s.role == StaffRole::Manager);
    let mut candidates: Vec<(Id, Id, u8, u8)> = world
        .clubs
        .iter()
        .filter(|c| c.id != career.club_id && !world.is_reserve_club(c.id))
        .filter_map(|c| {
            let comp = world.competition(c.competition_id)?;
            if !comp.playable {
                return None;
            }
            Some((c.id, c.competition_id, c.tier, c.reputation))
        })
        .collect();
    if candidates.is_empty() {
        return;
    }
    let vacant: Vec<Id> = candidates.iter().map(|c| c.0).filter(|&id| !has_manager(world, id)).collect();
    let fictional = world.meta.provenance.fictional;
    // Deterministically shuffle candidates so every career gets varied summer openings.
    for i in (1..candidates.len()).rev() {
        let j = (rng.next_u64() as usize) % (i + 1);
        candidates.swap(i, j);
    }
    let target = if fictional { candidates.len().min(5).max(vacant.len()) } else { vacant.len() };
    let mut picked: Vec<Id> = vacant.clone();
    let mut used_comps: Vec<Id> =
        picked.iter().filter_map(|id| world.club(*id).map(|c| c.competition_id)).collect();

    // First pass: spread across distinct competitions for realistic global breadth.
    for &(club_id, comp_id, _tier, _rep) in &candidates {
        if picked.len() >= target {
            break;
        }
        if !used_comps.contains(&comp_id) && !picked.contains(&club_id) {
            picked.push(club_id);
            used_comps.push(comp_id);
        }
    }
    // Second pass: top up if fewer than `target` competitions are playable.
    for &(club_id, _comp_id, _tier, _rep) in &candidates {
        if picked.len() >= target {
            break;
        }
        if !picked.contains(&club_id) {
            picked.push(club_id);
        }
    }
    // The clubs that had a manager tell the papers they have parted company.
    for &club in picked.iter().filter(|c| !vacant.contains(c)) {
        let manager = world.club_staff(club).find(|s| s.role == StaffRole::Manager).map(|s| s.person.full_name()).unwrap_or_default();
        let name = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
        if manager.is_empty() || name.is_empty() {
            continue;
        }
        news::statement(
            career,
            news::Category::Manager,
            club,
            format!("{name} part company with {manager}"),
            format!("{name} and {manager} have agreed to go their separate ways before the new season. The club has begun the search for a new manager."),
            3,
        );
    }

    let today = career.date;
    for club in picked {
        let old: Vec<Id> = world.club_staff(club).filter(|s| s.role == StaffRole::Manager).map(|s| s.id).collect();
        for s in world.staff.iter_mut().filter(|s| old.contains(&s.id)) {
            s.club_id = None;
            s.contract = None;
        }
        let close_offset = OPEN_DAYS() + ((rng.next_u64() % 7) as i64);
        career.extra.jobs.openings.push(Opening {
            club,
            since: today,
            closes: today.add_days(close_offset),
            approach: false,
            stage: None,
            answers: vec![],
            wage: 0,
            years: 0,
            reply_on: None,
        });
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct JobSecurityRow {
    pub club_id: Id,
    pub club: String,
    pub kit: crate::career::view::KitView,
    pub manager_id: Option<Id>,
    pub manager_name: String,
    pub reputation: u8,
    pub nation: String,
    pub nation_name: String,
    pub competition_id: Id,
    pub division: String,
    pub tier: u8,
    pub position: u8,
    pub played: u16,
    pub points: u16,
    pub form: Vec<char>,
    pub confidence: f32,
    pub status: String,
    pub finances: String,
    pub is_mine: bool,
    pub open_vacancy: bool,
    pub applied: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobSecurityView {
    pub rows: Vec<JobSecurityRow>,
    pub open_vacancies: usize,
    pub under_pressure: usize,
    pub my_status: String,
    pub my_confidence: f32,
}

fn security_label(conf: f32, vacant: bool) -> &'static str {
    if vacant {
        "Vacant"
    } else if conf >= 86.0 {
        "Untouchable"
    } else if conf >= 72.0 {
        "Very Secure"
    } else if conf >= 58.0 {
        "Secure"
    } else if conf >= 42.0 {
        "Stable"
    } else if conf >= 28.0 {
        "Insecure"
    } else if conf >= 16.0 {
        "Very Insecure"
    } else {
        "Precarious"
    }
}

fn finances_label(balance: i64, debt: i64, tier: u8) -> &'static str {
    let rich_bar = match tier {
        1 => 45_000_000,
        2 => 15_000_000,
        3 => 4_000_000,
        _ => 1_500_000,
    };
    let secure_bar = rich_bar / 4;
    if balance < 0 || debt > balance.max(0) * 3 + rich_bar {
        "In Debt"
    } else if balance < secure_bar / 4 {
        "Insecure"
    } else if balance >= rich_bar && debt < balance / 2 {
        "Rich"
    } else if balance >= secure_bar {
        "Secure"
    } else {
        "Okay"
    }
}

/// Worldwide FM-style job security directory across all playable clubs.
pub fn job_security_view(world: &World, career: &Career) -> JobSecurityView {
    use std::collections::HashMap;

    // Cache league tables per playable competition to avoid recomputing per club.
    let mut table_map: HashMap<Id, HashMap<Id, (u8, u16, u16, Vec<char>)>> = HashMap::new();
    for comp in world.competitions.iter().filter(|k| k.playable) {
        let rows = career.table(comp.id);
        let mut by_club = HashMap::with_capacity(rows.len());
        for (idx, r) in rows.into_iter().enumerate() {
            by_club.insert(r.club_id, (idx as u8 + 1, r.played, r.points, r.form));
        }
        table_map.insert(comp.id, by_club);
    }

    let mut out = Vec::new();
    let mut open_vacancies = 0usize;
    let mut under_pressure = 0usize;

    for c in &world.clubs {
        if world.is_reserve_club(c.id) {
            continue;
        }
        let Some(comp) = world.competition(c.competition_id).filter(|k| k.playable) else {
            continue;
        };
        let is_mine = c.id == career.club_id && career.seat.manager && !career.sacked && !out_of_work(career);
        let opening = career.extra.jobs.openings.iter().find(|o| o.club == c.id);
        let mgr = world.club_staff(c.id).find(|s| s.role == StaffRole::Manager);
        let vacant = !is_mine && (opening.is_some() || mgr.is_none());
        let (manager_id, manager_name) = if is_mine {
            (None, career.profile.name().unwrap_or_else(|| "You".into()))
        } else if vacant {
            (None, "Vacant".into())
        } else {
            let s = mgr.unwrap();
            (Some(s.id), s.person.full_name())
        };

        let conf = career.clubs.get(&c.id).map(|cs| cs.board_confidence).unwrap_or(60.0);
        let status = security_label(conf, vacant).to_string();
        if vacant {
            open_vacancies += 1;
        } else if conf < 36.0 {
            under_pressure += 1;
        }

        let (position, played, points, form) = table_map
            .get(&c.competition_id)
            .and_then(|m| m.get(&c.id))
            .cloned()
            .unwrap_or((0, 0, 0, Vec::new()));

        let nation_code = if !c.nation.is_empty() {
            c.nation.clone()
        } else {
            comp.nation.clone()
        };
        let nation_name = world.nation_name(&nation_code);
        let finances = finances_label(c.finances.balance, c.finances.total_debt(), c.tier).to_string();

        out.push(JobSecurityRow {
            club_id: c.id,
            club: c.name.clone(),
            kit: crate::career::view::kit(world, c.id, false),
            manager_id,
            manager_name,
            reputation: c.reputation,
            nation: nation_code,
            nation_name,
            competition_id: comp.id,
            division: comp.name.clone(),
            tier: c.tier,
            position,
            played,
            points,
            form,
            confidence: conf,
            status,
            finances,
            is_mine,
            open_vacancy: opening.is_some(),
            applied: opening.is_some_and(|o| o.stage.is_some()),
        });
    }

    // Default FM-like order: Vacant first, then most insecure / highest reputation.
    out.sort_by(|a, b| {
        b.open_vacancy
            .cmp(&a.open_vacancy)
            .then_with(|| a.confidence.total_cmp(&b.confidence))
            .then_with(|| b.reputation.cmp(&a.reputation))
            .then_with(|| a.club.cmp(&b.club))
    });

    let my_conf = career.clubs.get(&career.club_id).map(|cs| cs.board_confidence).unwrap_or(60.0);
    let my_status = if out_of_work(career) || career.sacked {
        "Unemployed".to_string()
    } else {
        security_label(my_conf, false).to_string()
    };

    JobSecurityView {
        rows: out,
        open_vacancies,
        under_pressure,
        my_status,
        my_confidence: my_conf,
    }
}

fn offer_terms(world: &World, career: &Career, club: Id) -> (i64, u8) {
    let tier = world.club(club).map(|c| crate::worldgen::tier_index(c.tier)).unwrap_or(4);
    let base = [45_000f64, 9_000.0, 4_000.0, 2_000.0, 800.0][tier];
    let wage = ((base * (0.8 + f64::from(standing(career)) / 100.0)) / 100.0).round() as i64 * 100;
    (wage, 2)
}

/// How a club sees the player: standing against the club's reputation.
fn chance(world: &World, career: &Career, club: Id) -> f32 {
    let rep = f32::from(world.club(club).map(|c| c.reputation).unwrap_or(50));
    (0.55 + (standing(career) - rep) / 40.0 + super::staffroom::own_edge(career)).clamp(0.02, 0.97)
}

fn chance_word(c: f32) -> (&'static str, &'static str) {
    if c >= 0.7 {
        ("Very likely", "good")
    } else if c >= 0.45 {
        ("Possible", "ok")
    } else if c >= 0.2 {
        ("A long shot", "ok")
    } else {
        ("Out of reach", "bad")
    }
}

pub fn apply(world: &World, career: &mut Career, club: Id) -> Result<String, String> {
    if !applies(career) {
        return Err("Only a manager can apply for a manager's job.".into());
    }
    let today = career.date;
    let name = world.club(club).map(|c| c.name.clone()).ok_or("No such club.")?;
    let o = career.extra.jobs.openings.iter_mut().find(|o| o.club == club).ok_or("That job is not open.")?;
    if o.stage.is_some() {
        return Err("You have already applied.".into());
    }
    o.stage = Some(Stage::Applied);
    o.reply_on = Some(today.add_days(2));
    Ok(format!("Your application has gone to {name}. They will reply in a couple of days."))
}

const QUESTIONS: [(&str, [&str; 3]); 3] = [
    (
        "What can this club expect from you in your first season?",
        ["Stability first: no promises I cannot keep.", "A clear step forward in the table.", "We go for everything, straight away."],
    ),
    (
        "How will you treat the budget?",
        ["Every pound will be accounted for.", "I will spend what I am given, sensibly.", "To compete we must spend more than we do now."],
    ),
    (
        "What about the young players here?",
        ["The best of them will get their chance.", "They play if they are good enough, like anyone.", "Results come first; I will buy experience."],
    ),
];

/// Scores an answer 0 to 2 against what the owner wants.
fn answer_score(world: &World, club: Id, question: usize, answer: u8) -> u8 {
    let owner = world.club(club).and_then(|c| world.owner(c.owner_id));
    let (ambition, prudence, vision) = owner.map(|o| (o.personality.ambition, o.financial_prudence, o.long_term_vision)).unwrap_or((50, 50, 50));
    let want = match question {
        0 => {
            if ambition >= 65 {
                2
            } else if ambition >= 40 {
                1
            } else {
                0
            }
        }
        1 => {
            if prudence >= 60 {
                0
            } else if prudence >= 35 {
                1
            } else {
                2
            }
        }
        _ => {
            if vision >= 60 {
                0
            } else if vision >= 35 {
                1
            } else {
                2
            }
        }
    };
    let want: u8 = want;
    2 - want.abs_diff(answer).min(2)
}

pub fn answer(world: &World, career: &mut Career, club: Id, pick: u8) -> Result<String, String> {
    let name = world.club(club).map(|c| c.name.clone()).ok_or("No such club.")?;
    let c = chance(world, career, club);
    let (wage, years) = offer_terms(world, career, club);
    let seed = career.seed;
    let o =
        career.extra.jobs.openings.iter_mut().find(|o| o.club == club && o.stage == Some(Stage::Interview)).ok_or("There is no interview with that club.")?;
    if pick > 2 || o.answers.len() >= QUESTIONS.len() {
        return Err("That is not one of the answers.".into());
    }
    let q = o.answers.len();
    o.answers.push(answer_score(world, club, q, pick));
    if o.answers.len() < QUESTIONS.len() {
        return Ok("They note your answer and move on.".into());
    }
    let total: u8 = o.answers.iter().sum();
    // Six points is a perfect interview: worth up to a quarter either way.
    let odds = (c + (f32::from(total) - 3.0) * 0.08).clamp(0.02, 0.98);
    let mut rng = Rng::new(seed ^ hash_str(&format!("interview-{club}-{}", o.since)));
    if rng.chance(f64::from(odds)) || o.approach {
        o.stage = Some(Stage::Offered);
        o.wage = wage;
        o.years = years;
        Ok(format!("{name} were impressed. They offer you the job: {} a week for {years} years.", market::money(wage)))
    } else {
        o.stage = Some(Stage::Rejected);
        Ok(format!("{name} thank you for your time, but they have decided to look elsewhere."))
    }
}

/// Seats the career at `club` as its manager.
pub fn take_job(world: &mut World, career: &mut Career, pack: &Pack, club: Id) -> Result<String, String> {
    let o = career
        .extra
        .jobs
        .openings
        .iter()
        .find(|o| o.club == club && o.stage == Some(Stage::Offered))
        .cloned()
        .ok_or("That club has not offered you the job.")?;
    let name = world.club(club).map(|c| c.name.clone()).ok_or("No such club.")?;
    ensure_spell(career);
    super::super::wallet::settle_pay(career);
    let today = career.date;
    let old = career.club_id;
    if !out_of_work(career) {
        if let Some(s) = career.extra.jobs.spells.last_mut() {
            s.to = Some(today);
            s.ended = "Left for another club".into();
        }
        career.seat.manager = false;
        super::super::replace_manager(world, career, old, None);
    }
    move_to(world, career, pack, club);
    career.profile.wage_weekly = o.wage;
    career.profile.contract_until = Some(super::super::recruit::staff_contract_end(today, o.years.max(1)));
    career.extra.jobs.spells.push(Spell { club, from: today, to: None, ended: String::new() });
    career.extra.jobs.openings.retain(|x| x.club != club);
    // Applications elsewhere are withdrawn.
    for x in career.extra.jobs.openings.iter_mut() {
        x.stage = None;
        x.answers.clear();
        x.reply_on = None;
    }
    let comp = world.club(club).and_then(|c| world.competition(c.competition_id)).map(|c| c.name.clone()).unwrap_or_default();
    news::manager_change(world, career, club, None, career.profile.name());
    career.message(
        "Board",
        "Welcome",
        format!("Welcome to {name}. You take charge today, in {comp}. The board will set out what it expects on the Board screen."),
    );
    super::super::agenda::schedule_milestone_press(career, format!("New appointment press conference — {name}"), 1);
    Ok(format!("You are the new manager of {name}."))
}

/// Points every club-bound part of the career at a new club.
pub(crate) fn move_to(world: &mut World, career: &mut Career, pack: &Pack, club: Id) {
    // The new club's own manager makes way.
    let ids: Vec<Id> = world.club_staff(club).filter(|s| s.role == StaffRole::Manager).map(|s| s.id).collect();
    for s in world.staff.iter_mut().filter(|s| ids.contains(&s.id)) {
        s.club_id = None;
        s.contract = None;
    }
    if career.extra.clubhouse.naming.is_some() && career.extra.clubhouse.naming_club == 0 {
        career.extra.clubhouse.naming_club = career.club_id;
    }
    if career.commercial.ready && career.commercial.club_id == 0 {
        career.commercial.club_id = career.club_id;
    }
    if !career.dynamics.joined.is_empty() && career.dynamics.club_id == 0 && !career.dynamics.ai_clubs.contains_key(&career.club_id) {
        career.dynamics.club_id = career.club_id;
    }
    if career.extra.captaincy.club_id == 0
        && !career.extra.captaincy.ai_clubs.contains_key(&career.club_id)
        && (career.clubs.get(&career.club_id).and_then(|c| c.tactic.takers.captain).is_some()
            || career.extra.captaincy.vice.is_some()
            || career.extra.captaincy.third.is_some())
    {
        career.extra.captaincy.club_id = career.club_id;
    }
    if career.extra.discipline.club_id == 0
        && !career.extra.discipline.ai_clubs.contains_key(&career.club_id)
        && (!career.extra.discipline.incidents.is_empty()
            || career.extra.discipline.fines != 0
            || (career.extra.discipline.standard - 60.0).abs() > f32::EPSILON)
    {
        career.extra.discipline.club_id = career.club_id;
    }
    // Preserve the old club's active FFP embargo, strikes, affiliates and scouting partners before switching clubs.
    let old_club = career.club_id;
    if career.extra.clubhouse.affiliates_club == 0
        && (!career.extra.clubhouse.affiliates.is_empty() || career.extra.clubhouse.affiliate_asked.is_some())
    {
        career.extra.clubhouse.affiliates_club = old_club;
    }
    let old_partners = std::mem::take(&mut career.scouting.partners);
    if old_club != 0 {
        if old_partners.is_empty() {
            career.extra.clubhouse.ai_partners.remove(&old_club);
        } else {
            career.extra.clubhouse.ai_partners.insert(old_club, old_partners);
        }
    }
    archive_outgoing_fairplay(career, old_club);
    crate::career::scouting::network::flush_spend(world, career);
    career.club_id = club;
    career.seat.manager = true;
    career.sacked = false;
    career.retired_spectator = false;
    career.extra.jobs.out_of_work_since = None;
    // Everything that belonged to the old job starts again.
    career.training = Default::default();
    career.duties = Default::default();
    career.academy = Default::default();
    career.board = Default::default();
    career.recruit = Default::default();
    career.scouting = Default::default();
    // Keep `populated` and `auto_renew` across club switches; only clear failed renewal rounds.
    career.staffing.rounds.clear();
    career.agenda = Default::default();
    career.tactics_lab = Default::default();
    career.diary = Default::default();
    career.last_match = None;
    career.market.shortlist.clear();
    career.market.shortlists.clear();
    career.market.scouting.clear();
    career.market.listed.clear();
    career.talk.promises.clear();
    career.talk.press_due = None;
    career.talk.negotiations.clear();
    career.talk.comms = Default::default();
    career.talk.summons.clear();
    career.talk.language_courses.clear();
    for c in career.talk.conversations.iter_mut() {
        c.open = false;
    }
    super::reset_club(career);
    crate::career::statlab::reset_club(career, old_club);
    crate::career::news::reset_club(career);
    super::clubhouse::seed_affiliates_from_heritage(world, career);
    if let Some(partners) = career.extra.clubhouse.ai_partners.remove(&club) {
        career.scouting.partners = partners;
    }
    if let Some(until) = career.extra.fairplay.embargoes.get(&club).copied().filter(|d| *d >= career.date) {
        career.extra.fairplay.embargo_until = Some(until);
    }
    if let Some(st) = career.extra.fairplay.ai_strikes.remove(&club) {
        career.extra.fairplay.strikes = st;
    }
    super::registration::take_over_club(world, career);
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.board_confidence = 60.0;
        cs.saved_tactics.clear();
    }
    crate::career::training::ensure(world, career);
    crate::career::duties::ensure(world, career);
    crate::career::dynamics::ensure(world, career);
    crate::career::academy::ensure(world, career);
    crate::career::scouting::network::ensure(world, career);
    crate::career::facilities::switch_club(world, career);
    crate::career::commercial::switch_club(world, career, pack);
    crate::career::board::new_season(world, career);
    crate::career::board::ensure(world, career);
}

/// Lets `days` pass while the manager is out of work.
pub fn pass_days(world: &mut World, career: &mut Career, pack: &Pack, days: u32) -> Result<String, String> {
    if !out_of_work(career) {
        return Err("You have a job to do.".into());
    }
    for _ in 0..days.clamp(1, 31) {
        super::super::end_day(world, career, pack);
        if career.extra.jobs.openings.iter().any(|o| matches!(o.stage, Some(Stage::Interview | Stage::Offered))) {
            break;
        }
    }
    Ok(format!("It is {}.", career.date))
}

pub fn daily(world: &mut World, career: &mut Career) {
    if !applies(career) {
        return;
    }
    let today = career.date;
    // Replies to applications.
    let due: Vec<Id> =
        career.extra.jobs.openings.iter().filter(|o| o.stage == Some(Stage::Applied) && o.reply_on.is_some_and(|d| d <= today)).map(|o| o.club).collect();
    for club in due {
        let c = chance(world, career, club);
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("apply-{club}-{today}")));
        let name = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
        // An interview is easier to get than the job.
        let invited = rng.chance(f64::from((c + 0.25).min(0.98)));
        if let Some(o) = career.extra.jobs.openings.iter_mut().find(|o| o.club == club) {
            o.stage = Some(if invited { Stage::Interview } else { Stage::Rejected });
            if invited {
                o.closes = o.closes.max(today.add_days(5));
            }
        }
        if invited {
            career.message(&name, "Interview", format!("{name} would like to interview you for the manager's job. Open the job centre when you are ready."));
        } else {
            career.message(&name, "Your application", format!("Thank you for applying to {name}. On this occasion the board has chosen other candidates."));
        }
    }
    // Jobs that close go to someone else.
    let closing: Vec<Id> = career.extra.jobs.openings.iter().filter(|o| o.closes <= today).map(|o| o.club).collect();
    for club in closing {
        career.extra.jobs.openings.retain(|o| o.club != club);
        if club != career.club_id || out_of_work(career) {
            let was = career.seat.manager;
            if club == career.club_id {
                career.seat.manager = false;
            }
            super::super::replace_manager(world, career, club, None);
            career.seat.manager = was;
        }
    }
    // Out of work with nothing open: sooner or later a club calls.
    if let Some(since) = career.extra.jobs.out_of_work_since {
        let quiet = career.extra.jobs.last_approach.unwrap_or(since);
        let live = career.extra.jobs.openings.iter().any(|o| o.stage != Some(Stage::Rejected));
        if quiet.days_until(today) >= 10 && !live {
            career.extra.jobs.last_approach = Some(today);
            let s = standing(career);
            let mut clubs: Vec<(f32, Id)> = world
                .clubs
                .iter()
                .filter(|c| c.id != career.club_id && world.competition(c.competition_id).is_some_and(|k| k.playable))
                .filter(|c| f32::from(c.reputation) <= s + 4.0 && !career.extra.jobs.openings.iter().any(|o| o.club == c.id))
                .map(|c| (career.clubs.get(&c.id).map(|cs| cs.board_confidence).unwrap_or(50.0) - f32::from(c.reputation) * 0.2, c.id))
                .collect();
            clubs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            // Nobody at his level: the smallest club in the game will still call.
            let fallback = world
                .clubs
                .iter()
                .filter(|c| {
                    c.id != career.club_id
                        && world.competition(c.competition_id).is_some_and(|k| k.playable)
                        && !career.extra.jobs.openings.iter().any(|o| o.club == c.id)
                })
                .min_by_key(|c| (c.reputation, c.id))
                .map(|c| c.id);
            if let Some(club) = clubs.first().map(|x| x.1).or(fallback) {
                open(world, career, club, true);
                let (wage, years) = offer_terms(world, career, club);
                let name = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
                if let Some(o) = career.extra.jobs.openings.iter_mut().find(|o| o.club == club) {
                    o.stage = Some(Stage::Offered);
                    o.wage = wage;
                    o.years = years;
                }
                career.message(
                    &name,
                    "Job offer",
                    format!(
                        "{name} have parted with their manager and want you to take over: {} a week for {years} years. The offer stands for two weeks.",
                        market::money(wage)
                    ),
                );
            }
        }
    }
}

/// Standing follows the season: the finish against what was expected.
pub fn season_end(world: &World, career: &mut Career) {
    if !applies(career) || out_of_work(career) {
        return;
    }
    let Some(rec) = career.history.last() else { return };
    let expected = career.clubs.get(&career.club_id).map(|c| c.expected_position).unwrap_or(rec.user_position);
    let mut by = (f32::from(expected) - f32::from(rec.user_position)).clamp(-6.0, 6.0);
    if rec.champions.iter().any(|(_, c)| *c == career.club_id) {
        by += 5.0;
    }
    if rec.promoted.contains(&career.club_id) {
        by += 4.0;
    }
    if rec.cup_winners.iter().any(|(_, c)| *c == career.club_id) {
        by += 3.0;
    }
    if rec.relegated.contains(&career.club_id) {
        by -= 4.0;
    }
    let _ = world;
    shift_standing(career, by);
}

pub fn badge(career: &Career) -> usize {
    if !applies(career) {
        return 0;
    }
    career.extra.jobs.openings.iter().filter(|o| matches!(o.stage, Some(Stage::Interview | Stage::Offered))).count()
}

fn standing_word(v: f32) -> &'static str {
    match v as u32 {
        0..=19 => "Unknown",
        20..=34 => "Local",
        35..=49 => "Regional",
        50..=64 => "National",
        65..=79 => "Continental",
        _ => "World class",
    }
}

pub fn page(world: &World, career: &Career) -> Page {
    let mut blocks: Vec<Block> = Vec::new();
    let s = standing(career);
    if !applies(career) {
        return Page {
            title: "Job centre".into(),
            intro: "Manager's jobs at other clubs.".into(),
            tabs: vec![tab(
                "jobs",
                "Jobs",
                vec![toned(if career.seat.owner { "You own the club: there is no job to leave." } else { "Only a manager uses the job centre." }, "ok")],
            )],
            ..Default::default()
        };
    }
    if let Some(since) = career.extra.jobs.out_of_work_since {
        blocks.push(toned(format!("You have been out of work since {since}. Apply below, then let the days pass while clubs decide."), "ok"));
        blocks.push(pages::actions("Wait", vec![act("Let a day pass", "wait").arg("days", 1), act("Let a week pass", "wait").arg("days", 7).primary()]));
    }
    // Interviews in progress come first.
    for o in career.extra.jobs.openings.iter().filter(|o| o.stage == Some(Stage::Interview)) {
        let q = o.answers.len().min(QUESTIONS.len() - 1);
        let name = world.club(o.club).map(|c| c.name.clone()).unwrap_or_default();
        blocks.push(Block::Question {
            title: format!("Interview at {name} (question {} of {})", q + 1, QUESTIONS.len()),
            text: QUESTIONS[q].0.to_string(),
            options: QUESTIONS[q].1.iter().enumerate().map(|(k, text)| act(text, "answer").arg("club", o.club).arg("pick", k as i64)).collect(),
        });
    }
    let mut rows = Vec::new();
    for o in &career.extra.jobs.openings {
        let Some(c) = world.club(o.club) else { continue };
        let comp = world.competition(c.competition_id).map(|k| k.name.clone()).unwrap_or_default();
        let pos = career.table(c.competition_id).iter().position(|r| r.club_id == c.id).map(|i| super::super::ordinal(i as u8 + 1)).unwrap_or_default();
        let (word, tone) = chance_word(chance(world, career, o.club));
        let status = match o.stage {
            None if o.approach => "They want you",
            None => "Open",
            Some(Stage::Applied) => "Applied",
            Some(Stage::Interview) => "Interview",
            Some(Stage::Offered) => "Job offered",
            Some(Stage::Rejected) => "Turned down",
        };
        let mut r = row(vec![
            ccell(world, o.club),
            cell(comp),
            cell(pos),
            cell(c.reputation.to_string()),
            cell(word).tone(tone),
            cell(status),
            cell(o.closes.to_string()),
        ]);
        match o.stage {
            None => r = r.act(act("Apply", "apply").arg("club", o.club).primary()),
            Some(Stage::Offered) => {
                r = r.act(act("Accept", "accept").arg("club", o.club).primary().confirm(format!(
                    "Take the job at {} for {} a week?{}",
                    c.name,
                    market::money(o.wage),
                    if out_of_work(career) { "" } else { " You will leave your current club today." }
                )));
                r = r.act(act("Decline", "decline").arg("club", o.club));
            }
            _ => {}
        }
        rows.push(r);
    }
    blocks.push(table(
        "Manager's jobs",
        &["Club", "Division", "Position", "Reputation", "Your chances", "Status", "Closes"],
        rows,
        "No club is looking for a manager right now. Jobs open when a club sacks its manager.",
    ));
    // Managers under pressure: where the next jobs may come up.
    let mut shaky: Vec<(f32, Id)> = world
        .clubs
        .iter()
        .filter(|c| c.id != career.club_id && world.competition(c.competition_id).is_some_and(|k| k.playable))
        .filter_map(|c| career.clubs.get(&c.id).map(|cs| (cs.board_confidence, c.id)))
        .filter(|(conf, _)| *conf < 30.0)
        .collect();
    shaky.sort_by(|a, b| a.0.total_cmp(&b.0));
    let shaky_rows = shaky
        .into_iter()
        .take(12)
        .map(|(conf, id)| {
            let m = world.club_staff(id).find(|s| s.role == StaffRole::Manager).map(|s| s.person.full_name()).unwrap_or_else(|| "Vacant".into());
            row(vec![ccell(world, id), cell(m), cell(if conf < 18.0 { "On the brink" } else { "Under pressure" }).tone(if conf < 18.0 { "bad" } else { "ok" })])
        })
        .collect();
    let mut tabs = vec![
        tab("jobs", "Jobs", blocks).badge(badge(career)),
        tab(
            "watch",
            "Job security",
            vec![
                note("Managers whose boards are losing patience. A sacking opens the job for two weeks."),
                table("Under pressure", &["Club", "Manager", "Position"], shaky_rows, "Every manager looks safe for now."),
            ],
        ),
    ];
    let spells: Vec<_> = career
        .extra
        .jobs
        .spells
        .iter()
        .rev()
        .map(|sp| {
            row(vec![
                ccell(world, sp.club),
                cell(sp.from.to_string()),
                cell(sp.to.map(|d| d.to_string()).unwrap_or_else(|| "Now".into())),
                cell(sp.ended.clone()),
            ])
        })
        .collect();
    let mut me = vec![
        facts(
            "Your standing",
            vec![
                fact("Reputation as a manager", format!("{} ({})", standing_word(s), s.round()))
                    .tip("Rises when you beat expectations or win things, falls when you are sacked or relegated."),
                fact("Weekly pay", market::money(career.profile.wage_weekly)),
                fact("Contract until", career.profile.contract_until.map(|d| d.to_string()).unwrap_or_else(|| "None".into())),
            ],
        ),
        table("Career so far", &["Club", "From", "To", "How it ended"], spells, "Your first job."),
    ];
    if !out_of_work(career) && !career.sacked {
        me.push(pages::actions(
            "Leave",
            vec![act("Resign", "resign").danger().confirm("Resign as manager? You will be out of work until another club takes you on.")],
        ));
    }
    tabs.push(tab("me", "My career", me));

    // Backroom staff loyalty: former colleagues or trusted coaches willing to follow you.
    if career.seat.at_club() && !career.sacked {
        let prev_clubs: Vec<Id> = career.extra.jobs.spells.iter().map(|s| s.club).filter(|&c| c != career.club_id).collect();
        let mut loyal_rows = Vec::new();
        let mut loyal_staff: Vec<(&crate::model::Staff, i8, bool)> = world
            .staff
            .iter()
            .filter(|s| s.club_id != Some(career.club_id) && s.role.is_backroom() && s.role != crate::model::StaffRole::Manager)
            .filter_map(|s| {
                let rel = crate::talk::relations::get(world, career, crate::talk::Who::Staff(s.id), crate::talk::Who::User);
                let former = s.club_id.is_some_and(|c| prev_clubs.contains(&c));
                if former || rel.trust >= 25 {
                    Some((s, rel.trust, former))
                } else {
                    None
                }
            })
            .collect();
        loyal_staff.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)).then(b.0.reputation.cmp(&a.0.reputation)));
        for (s, trust, former) in loyal_staff.into_iter().take(16) {
            let where_now = s.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "Free agent".into());
            let link_note = if former {
                format!("Former colleague (trust {trust:+})")
            } else {
                format!("Loyal contact (trust {trust:+})")
            };
            let demand = super::super::recruit::staff_demand(world, career.club_id, s);
            let wage = (((demand as f64 * 0.90) / 50.0).round() as i64 * 50).max(100);
            let comp = super::super::recruit::compensation(career.date, s);
            let terms = if comp > 0 {
                format!("{}/wk ({} comp)", market::money(wage), market::money(comp))
            } else {
                format!("{}/wk", market::money(wage))
            };
            loyal_rows.push(
                row(vec![
                    cell(s.person.full_name()),
                    cell(s.role.title()),
                    cell(where_now),
                    cell(format!("{link_note} — {terms}")),
                ])
                .act(act("Invite to join", "invite_staff").arg("staff", s.id)),
            );
        }
        tabs.push(tab(
            "loyalty",
            "Backroom loyalty",
            vec![
                note("Trusted assistants and coaches from previous clubs (or high-trust contacts) who may follow you at a 10% loyalty discount, subject to your wage budget and staff limits."),
                table("Loyal backroom candidates", &["Name", "Role", "Current club", "Connection"], loyal_rows, "Build trust with your staff or move clubs to see loyal former colleagues here."),
            ],
        ));
    }

    Page { title: "Job centre".into(), intro: "Vacancies, applications and your career as a manager.".into(), tabs, ..Default::default() }
}

pub fn run(world: &mut World, career: &mut Career, pack: &Pack, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "apply" => apply(world, career, pages::arg_id(args, "club")?),
        "answer" => answer(world, career, pages::arg_id(args, "club")?, pages::arg_i64(args, "pick")? as u8),
        "accept" => take_job(world, career, pack, pages::arg_id(args, "club")?),
        "decline" => {
            let club = pages::arg_id(args, "club")?;
            let o = career.extra.jobs.openings.iter_mut().find(|o| o.club == club).ok_or("No such offer.")?;
            o.stage = Some(Stage::Rejected);
            Ok("You have turned the job down.".into())
        }
        "resign" => resign(world, career),
        "wait" => pass_days(world, career, pack, pages::arg_i64(args, "days")?.clamp(1, 31) as u32),
        "invite_staff" => {
            if !career.seat.at_club() || career.sacked {
                return Err("You must be at a club to invite backroom staff.".into());
            }
            let sid = pages::arg_id(args, "staff")?;
            let s = world.staff.iter().find(|s| s.id == sid).ok_or("Staff member not found.")?;
            let prev_clubs: Vec<Id> = career.extra.jobs.spells.iter().map(|sp| sp.club).filter(|&c| c != career.club_id).collect();
            let former = s.club_id.is_some_and(|c| prev_clubs.contains(&c));
            let rel = crate::talk::relations::get(world, career, crate::talk::Who::Staff(sid), crate::talk::Who::User);
            super::super::recruit::hire_loyal_staff(world, career, sid, former, rel.trust)
        }
        _ => Err("Unknown job centre command.".into()),
    }
}
