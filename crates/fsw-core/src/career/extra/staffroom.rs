//! Staff development: coaching courses and badges (the manager's own too),
//! reports from the specialists, retirements, and former players moving
//! into coaching.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, cell, fact, facts, note, pcell, row, tab, table, toned, Block, Page};
use crate::career::{market, news, Career};
use crate::date::Date;
use crate::model::{Badge, Id, Player, PlayingStyle, Staff, StaffAttributes, StaffProfile, StaffRole, World};
use crate::rng::{hash_str, Rng};

const ORDER: [Badge; 6] = [Badge::None, Badge::National, Badge::C, Badge::B, Badge::A, Badge::Pro];

fn level(b: Badge) -> usize {
    usize::from(b.level())
}

pub fn badge_name(b: Badge) -> &'static str {
    match b {
        Badge::None => "No badge",
        Badge::National => "National badge",
        Badge::C => "Continental C licence",
        Badge::B => "Continental B licence",
        Badge::A => "Continental A licence",
        Badge::Pro => "Pro licence",
    }
}

/// Cost and months of the course that leads to badge level `to` (1 to 5).
fn course(to: usize) -> (i64, i64) {
    [(0, 0), (1_500, 2), (4_000, 3), (9_000, 4), (18_000, 6), (35_000, 9)][to.min(5)]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Course {
    /// None is the manager himself.
    pub staff: Option<Id>,
    pub to: Badge,
    pub since: Date,
    pub ends: Date,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct StaffRoom {
    #[serde(default)]
    pub courses: Vec<Course>,
    /// The manager's own badge.
    #[serde(default)]
    pub own: Badge,
    #[serde(default)]
    pub log: Vec<(Date, String)>,
    /// Staff who have said they retire when the season ends.
    #[serde(default)]
    pub retiring: Vec<Id>,
    #[serde(default)]
    pub noticed: i32,
}

fn my_staff_id(career: &Career) -> Option<Id> {
    match career.seat.person {
        Some(super::super::roles::PersonSeat::Staff { id, .. }) => Some(id),
        _ => None,
    }
}

fn my_coach_seat_id(career: &Career) -> Option<Id> {
    match career.seat.person {
        Some(super::super::roles::PersonSeat::Staff { id, job: super::super::roles::StaffJob::Coach }) => Some(id),
        _ => None,
    }
}

fn can(career: &Career) -> bool {
    !career.sacked && (career.seat.at_club() || my_coach_seat_id(career).is_some())
}

/// The manager's badge as a small edge in job interviews (0 to 0.1).
pub fn own_edge(career: &Career) -> f32 {
    level(career.extra.staffroom.own) as f32 * 0.02
}

pub(crate) fn is_coaching_role(role: StaffRole) -> bool {
    matches!(
        role,
        StaffRole::AssistantManager
            | StaffRole::Coach
            | StaffRole::GoalkeepingCoach
            | StaffRole::FitnessCoach
            | StaffRole::YouthCoach
            | StaffRole::HeadOfYouthDevelopment
            | StaffRole::SetPieceCoach
    )
}

fn coaching(role: StaffRole) -> bool {
    is_coaching_role(role)
}

/// Passing a coaching course sharpens the coach's attributes and lifts their standing.
fn apply_badge_gains(s: &mut Staff, to: Badge) {
    let lvl = to.level();
    let bump = |slot: &mut u8, by: u8| {
        if *slot > 0 {
            *slot = slot.saturating_add(by).min(99);
        }
    };
    s.reputation = s.reputation.saturating_add(2 + lvl / 2).min(99);
    let a = &mut s.attributes;
    a.coaching = a.coaching.saturating_add(3).min(99);
    a.tactical = a.tactical.saturating_add(2).min(99);
    match s.role {
        StaffRole::GoalkeepingCoach => {
            bump(&mut a.gk_distribution, 2);
            bump(&mut a.gk_handling, 2);
            bump(&mut a.gk_shot_stopping, 2);
        }
        StaffRole::FitnessCoach => {
            a.fitness = a.fitness.saturating_add(3).min(99);
        }
        StaffRole::YouthCoach | StaffRole::HeadOfYouthDevelopment => {
            a.youth_development = a.youth_development.saturating_add(3).min(99);
        }
        StaffRole::SetPieceCoach => {
            bump(&mut a.set_pieces, 3);
        }
        StaffRole::AssistantManager => {
            a.man_management = a.man_management.saturating_add(2).min(99);
            a.tactical = a.tactical.saturating_add(1).min(99);
        }
        StaffRole::Coach => {
            bump(&mut a.attacking, 1);
            bump(&mut a.defending, 1);
            bump(&mut a.possession, 1);
            bump(&mut a.technical, 1);
        }
        _ => {}
    }
}

pub fn enrol(world: &mut World, career: &mut Career, staff: Option<Id>) -> Result<String, String> {
    if !can(career) {
        return Err("Only someone at the club can book a course.".into());
    }
    let coach_seat = my_coach_seat_id(career);
    let target = match staff {
        Some(id) => {
            if !career.seat.at_club() && Some(id) != coach_seat {
                return Err("Only a club manager, director or owner can enrol other staff.".into());
            }
            Some(id)
        }
        None => {
            if career.seat.manager {
                None
            } else if let Some(id) = coach_seat {
                Some(id)
            } else {
                return Err("The course is for a manager or coach.".into());
            }
        }
    };
    if career.extra.staffroom.courses.iter().any(|c| c.staff == target) {
        return Err("That course is already under way.".into());
    }
    let is_self = target.is_none() || (target.is_some() && target == coach_seat && staff.is_none());
    let (name, now) = match target {
        Some(id) => {
            let s = world.staff.iter().find(|s| s.id == id && s.club_id == Some(career.club_id)).ok_or("They do not work for the club.")?;
            if !coaching(s.role) {
                return Err("Coaching courses are for the coaching staff.".into());
            }
            (if is_self { "You".to_string() } else { s.person.full_name() }, s.profile.badge)
        }
        None => ("You".to_string(), career.extra.staffroom.own),
    };
    let to = level(now) + 1;
    if to >= ORDER.len() {
        return Err(format!("{name} already hold{} the highest licence.", if is_self { "" } else { "s" }));
    }
    let (cost, months) = course(to);
    let club = world.clubs.iter_mut().find(|c| c.id == career.club_id).ok_or("No club.")?;
    if club.finances.balance < cost {
        return Err(format!("The club cannot afford the {} course fee.", market::money(cost)));
    }
    club.finances.balance -= cost;
    if let Some(cs) = career.clubs.get_mut(&career.club_id) {
        cs.ledger.staff_wages += cost;
    }
    let today = career.date;
    career.extra.staffroom.courses.push(Course { staff: target, to: ORDER[to], since: today, ends: today.add_days(months * 30) });
    Ok(format!(
        "{name} start{} the {} course. It takes about {months} months and costs {}.",
        if is_self { "" } else { "s" },
        badge_name(ORDER[to]),
        market::money(cost)
    ))
}

pub fn daily(world: &mut World, career: &mut Career) {
    let today = career.date;
    let done: Vec<Course> = career.extra.staffroom.courses.iter().filter(|c| c.ends <= today).cloned().collect();
    career.extra.staffroom.courses.retain(|c| c.ends > today);
    let coach_seat = my_coach_seat_id(career);
    for c in done {
        match c.staff {
            None => {
                career.extra.staffroom.own = c.to;
                let t = format!("You have passed the course and now hold the {}.", badge_name(c.to));
                career.message("Coaching association", "Course passed", t.clone());
                career.extra.staffroom.log.push((today, t));
            }
            Some(id) => {
                let Some(s) = world.staff.iter_mut().find(|s| s.id == id) else { continue };
                // The course is passed on determination and what he already knows.
                let mut rng = Rng::new(career.seed ^ hash_str(&format!("course-{id}-{}", c.since)));
                let odds = (0.6 + f64::from(s.attributes.determination.max(s.attributes.coaching)) / 250.0).clamp(0.4, 0.95);
                let name = s.person.full_name();
                let passed = Some(id) == coach_seat || rng.chance(odds);
                let t = if passed {
                    s.profile.badge = c.to;
                    apply_badge_gains(s, c.to);
                    if Some(id) == coach_seat {
                        career.extra.staffroom.own = c.to;
                        career.role.staff.reputation = (career.role.staff.reputation + 2.0).min(100.0);
                    }
                    format!("{name} has passed and now holds the {} — their coaching and standing have improved.", badge_name(c.to))
                } else {
                    format!("{name} did not pass the {} course this time. He can take it again.", badge_name(c.to))
                };
                if s.club_id == Some(career.club_id) {
                    career.message("Coaching association", "Course result", t.clone());
                    career.extra.staffroom.log.push((today, t));
                }
            }
        }
    }
    if career.extra.staffroom.log.len() > 30 {
        career.extra.staffroom.log.remove(0);
    }
    // In March, staff at retirement age say they will stop in the summer.
    if today.month == 3 && today.day == 1 && career.seat.at_club() && career.extra.staffroom.noticed != today.year {
        career.extra.staffroom.noticed = today.year;
        let me = my_staff_id(career);
        let leaving: Vec<(Id, String)> = world
            .club_staff(career.club_id)
            .filter(|s| s.role.is_backroom() && Some(s.id) != me && (s.role != StaffRole::Manager || !career.seat.manager))
            .filter(|s| world.age(&s.person) >= u32::from(retire_age(s)))
            .map(|s| (s.id, format!("{} ({})", s.person.full_name(), s.role.title())))
            .collect();
        career.extra.staffroom.retiring = leaving.iter().map(|x| x.0).collect();
        if !leaving.is_empty() {
            career.message(
                "Club secretary",
                "Retirements this summer",
                format!(
                    "These members of staff have told the club they will retire at the end of the season: {}. You will need replacements.",
                    leaving.iter().map(|x| x.1.clone()).collect::<Vec<_>>().join(", ")
                ),
            );
        }
    }
}

fn retire_age(s: &Staff) -> u8 {
    if s.profile.retire_at >= 55 {
        s.profile.retire_at
    } else {
        68
    }
}

/// The season is over: those who gave notice stop, and so do employed AI
/// backroom staff and unattached staff past retirement age.
pub fn season_end(world: &mut World, career: &mut Career) {
    let going: Vec<Id> = std::mem::take(&mut career.extra.staffroom.retiring);
    let me = my_staff_id(career);
    let user_club = career.club_id;
    let today = career.date;

    let user_retiring: Vec<(Id, String)> = world
        .staff
        .iter()
        .filter(|s| going.contains(&s.id) && s.club_id == Some(user_club) && s.role.is_backroom() && Some(s.id) != me)
        .map(|s| (s.id, s.person.full_name()))
        .collect();
    let user_retiring_ids: Vec<Id> = user_retiring.iter().map(|x| x.0).collect();

    let mut ai_retiring_ids: Vec<Id> = Vec::new();
    let mut retired_ai_managers: Vec<(Id, String)> = Vec::new();
    for s in &world.staff {
        if !s.role.is_backroom() || Some(s.id) == me {
            continue;
        }
        let age = s.person.birth_date.age_on(today);
        let limit = u32::from(retire_age(s));
        match s.club_id {
            None if age >= limit + 2 => ai_retiring_ids.push(s.id),
            Some(c) if c != user_club && age >= limit => {
                ai_retiring_ids.push(s.id);
                if s.role == StaffRole::Manager {
                    retired_ai_managers.push((c, s.person.full_name()));
                }
            }
            _ => {}
        }
    }

    world.staff.retain(|s| !(ai_retiring_ids.contains(&s.id) || user_retiring_ids.contains(&s.id)));

    for &id in &user_retiring_ids {
        super::super::staffing::on_staff_departed(world, career, id);
    }
    career.extra.staffroom.courses.retain(|c| c.staff.is_none_or(|id| world.staff.iter().any(|s| s.id == id)));

    // Replace retired AI managers through the Job Centre / unattached manager pool.
    for (club, mgr_name) in retired_ai_managers {
        if let Some(cname) = world.club(club).map(|c| c.name.clone()) {
            news::statement(
                career,
                news::Category::Manager,
                club,
                format!("{mgr_name} retires as {cname} manager"),
                format!("{mgr_name} has stepped down and retired from management at the end of the season. {cname} are searching for a successor."),
                3,
            );
        }
        if !super::jobs::hold_vacancy(world, career, club) {
            super::super::replace_manager(world, career, club, None);
        }
    }

    if !user_retiring.is_empty() {
        let names: Vec<String> = user_retiring.into_iter().map(|x| x.1).collect();
        career.message("Club secretary", "Staff retired", format!("Retired from the game: {}. Thank them when you see them.", names.join(", ")));
    }
}

/// Derives rookie backroom staff attributes from a retiring player's playing profile.
fn rookie_staff_attributes(p: &Player, role: StaffRole, rng: &mut Rng) -> StaffAttributes {
    let a = &p.attributes;
    let h = &p.hidden.personality;
    let scale = |v: f64, bias: f64, rng: &mut Rng| -> u8 { (v * 0.65 + bias + rng.normal(0.0, 5.0)).round().clamp(15.0, 75.0) as u8 };
    let mean = |xs: &[u8]| xs.iter().map(|&x| f64::from(x)).sum::<f64>() / xs.len().max(1) as f64;
    let coach_boost = if matches!(role, StaffRole::Coach | StaffRole::GoalkeepingCoach) { 8.0 } else { 0.0 };
    let scout_boost = if role == StaffRole::Scout { 10.0 } else { 0.0 };
    let gk_boost = if role == StaffRole::GoalkeepingCoach { 12.0 } else { -12.0 };
    StaffAttributes {
        coaching: scale(mean(&[a.decisions, a.teamwork, a.work_rate, h.professionalism]), 4.0 + coach_boost, rng),
        tactical: scale(mean(&[a.vision, a.positioning, a.decisions, a.anticipation]), 4.0, rng),
        man_management: scale(mean(&[a.leadership, a.composure, h.professionalism]), 2.0, rng),
        motivation: scale(mean(&[a.leadership, a.determination, a.work_rate]), 2.0, rng),
        judging_ability: scale(mean(&[a.vision, a.decisions, a.anticipation]), 4.0 + scout_boost, rng),
        judging_potential: scale(mean(&[a.vision, a.anticipation, h.curiosity]), 4.0 + scout_boost, rng),
        medical: scale(f64::from(a.natural_fitness), -8.0, rng),
        fitness: scale(mean(&[a.stamina, a.natural_fitness, a.work_rate]), 0.0, rng),
        youth_development: scale(mean(&[h.patience, h.empathy, a.teamwork]), 2.0, rng),
        discipline: scale(mean(&[h.professionalism, a.composure, a.concentration]), 2.0, rng),
        gk_distribution: if role == StaffRole::GoalkeepingCoach { scale(mean(&[a.kicking, a.passing]), gk_boost, rng) } else { 0 },
        gk_handling: if role == StaffRole::GoalkeepingCoach { scale(mean(&[a.handling, a.command_of_area]), gk_boost, rng) } else { 0 },
        gk_shot_stopping: if role == StaffRole::GoalkeepingCoach { scale(mean(&[a.reflexes, a.one_on_ones]), gk_boost, rng) } else { 0 },
        ..StaffAttributes::default()
    }
}

/// Players who retire this summer: the most professional stay in the game
/// as coaches or scouts looking for a club.
pub fn players_retiring(world: &mut World, career: &mut Career, retired: &[Id]) {
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("ex-players-{}", career.season.year)));
    let mut next = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let mut made: Vec<String> = Vec::new();
    let home = world.nations.iter().find(|n| n.name == world.meta.country).map(|n| n.code.clone()).unwrap_or_default();
    let formations = ["4-4-2", "4-3-3", "4-2-3-1", "4-1-4-1", "3-5-2", "3-4-3"];
    let styles = [PlayingStyle::Possession, PlayingStyle::Direct, PlayingStyle::Counter, PlayingStyle::Pressing, PlayingStyle::Balanced];
    let candidates: Vec<Player> = world
        .players
        .iter()
        .filter(|p| retired.contains(&p.id))
        .filter(|p| p.hidden.personality.professionalism >= 60 && (p.reputation.current >= 35 || p.ability >= 55))
        .cloned()
        .collect();
    for p in candidates.into_iter().take(40) {
        if !rng.chance(0.45) {
            continue;
        }
        let role = if p.attributes_hint_scout() {
            StaffRole::Scout
        } else if p.position == crate::model::Position::GK {
            StaffRole::GoalkeepingCoach
        } else {
            StaffRole::Coach
        };
        let club_info = p.club_id.and_then(|c| world.club(c)).map(|c| {
            let n = if c.nation.is_empty() { home.clone() } else { c.nation.clone() };
            (n, c.region.clone())
        });
        let age = p.person.birth_date.age_on(career.date);
        let mut s = Staff {
            id: next,
            person: p.person.clone(),
            club_id: None,
            role,
            reputation: (p.reputation.current / 2).max(15),
            attributes: rookie_staff_attributes(&p, role, &mut rng),
            preferred_formation: (*rng.pick(&formations)).to_string(),
            preferred_style: *rng.pick(&styles),
            contract: None,
            appearance: p.appearance.clone(),
            profile: StaffProfile::default(),
            fm_role: None,
            personality: p.hidden.personality.clone(),
        };
        next += 1;
        let staff_rng = rng.fork(&format!("ex-player-staff-{}", s.id));
        crate::attrs::fill_new_staff(
            &mut s,
            &staff_rng,
            club_info.as_ref().map(|x| x.0.as_str()),
            club_info.as_ref().map(|x| x.1.as_str()),
            &home,
            age,
        );
        // Retired players start as newly qualified rookies who retain their own languages and club ties.
        s.profile.badge = Badge::None;
        s.profile.retire_at = 65;
        s.profile.preferred_clubs = p.club_id.into_iter().collect();
        if !p.languages.is_empty() {
            s.profile.languages = p.languages.clone();
        }
        if p.club_id == Some(career.club_id) {
            made.push(format!("{} ({})", s.person.full_name(), role.title().to_lowercase()));
        }
        world.staff.push(s);
    }
    if !made.is_empty() {
        career.message(
            "Club secretary",
            "Former players",
            format!("Staying in the game after retiring, and looking for a first job: {}. You can find them in the staff search.", made.join(", ")),
        );
    }
}

trait ScoutHint {
    fn attributes_hint_scout(&self) -> bool;
}

impl ScoutHint for Player {
    /// The curious and the well-travelled make scouts.
    fn attributes_hint_scout(&self) -> bool {
        self.hidden.personality.curiosity >= 70 && self.languages.len() >= 2
    }
}

fn reports(world: &World, career: &Career) -> Vec<Block> {
    let club = career.club_id;
    let has = |r: &[StaffRole]| world.club_staff(club).find(|s| r.contains(&s.role)).map(|s| s.person.full_name());
    let mut out = Vec::new();
    // Performance analyst.
    match has(&[StaffRole::HeadPerformanceAnalyst, StaffRole::Analyst]) {
        Some(name) => {
            let m = &career.tactics_lab.matches;
            if m.len() < 3 {
                out.push(note(format!("{name} (analyst) needs three matches before the first report.")));
            } else {
                let avg = |v: &[&crate::career::tactics_lab::MatchSummary], f: &dyn Fn(&crate::career::tactics_lab::MatchSummary) -> f32| {
                    v.iter().map(|x| f(x)).sum::<f32>() / v.len().max(1) as f32
                };
                let all: Vec<_> = m.iter().collect();
                let last: Vec<_> = m.iter().rev().take(5).collect();
                let line = |label: &str, f: &dyn Fn(&crate::career::tactics_lab::MatchSummary) -> f32, pct: bool, more_is_good: bool| {
                    let (a, l) = (avg(&all, f), avg(&last, f));
                    let fmt = |v: f32| if pct { format!("{:.0}%", v) } else { format!("{v:.2}") };
                    let better = if (l - a).abs() < 0.03 * a.abs().max(1.0) {
                        ""
                    } else if (l > a) == more_is_good {
                        "good"
                    } else {
                        "bad"
                    };
                    row(vec![cell(label), cell(fmt(a)), cell(fmt(l)).tone(better)])
                };
                out.push(table(
                    &format!("Performance report from {name}"),
                    &["Per match", "Season", "Last five"],
                    vec![
                        line("Expected goals for", &|x| x.xg_for, false, true),
                        line("Expected goals against", &|x| x.xg_against, false, false),
                        line("Goals for", &|x| f32::from(x.goals_for), false, true),
                        line("Goals against", &|x| f32::from(x.goals_against), false, false),
                        line("Shots for", &|x| f32::from(x.shots_for), false, true),
                        line("Shots against", &|x| f32::from(x.shots_against), false, false),
                        line("Possession", &|x| x.possession * if x.possession <= 1.0 { 100.0 } else { 1.0 }, true, true),
                        line("Passes completed", &|x| x.pass_pct * if x.pass_pct <= 1.0 { 100.0 } else { 1.0 }, true, true),
                    ],
                    "",
                ));
                let (xf, gf) = (avg(&all, &|x| x.xg_for), avg(&all, &|x| f32::from(x.goals_for)));
                let (xa, ga) = (avg(&all, &|x| x.xg_against), avg(&all, &|x| f32::from(x.goals_against)));
                let mut words = Vec::new();
                if gf > xf + 0.25 {
                    words.push("We are scoring more than our chances are worth; that rarely lasts.");
                } else if gf < xf - 0.25 {
                    words.push("We are making the chances and not taking them; the goals should come.");
                }
                if ga > xa + 0.25 {
                    words.push("We concede from chances we should be saving.");
                } else if ga < xa - 0.25 {
                    words.push("The goalkeeper is keeping the goals against down.");
                }
                if words.is_empty() {
                    words.push("Results are in line with the chances at both ends.");
                }
                out.push(note(words.join(" ")));
            }
        }
        None => out.push(toned("The club has no analyst, so there is no performance report.", "ok")),
    }
    // Set-piece coach.
    match has(&[StaffRole::SetPieceCoach]) {
        Some(name) => {
            let rows = career
                .tactics_lab
                .routines
                .iter()
                .filter(|r| r.used > 0)
                .map(|r| {
                    row(vec![
                        cell(r.name.clone()),
                        cell(r.used.to_string()),
                        cell(r.shots.to_string()),
                        cell(r.goals.to_string()),
                        cell(format!("{:.0}%", r.shots as f32 * 100.0 / r.used.max(1) as f32)),
                    ])
                })
                .collect();
            out.push(table(
                &format!("Set pieces, from {name}"),
                &["Routine", "Used", "Shots", "Goals", "Ends in a shot"],
                rows,
                "No routine has been used yet.",
            ));
        }
        None => out.push(toned("The club has no set-piece coach, so routines are not being reviewed.", "ok")),
    }
    // Sports science.
    match has(&[StaffRole::HeadOfSportsScience, StaffRole::SportsScientist]) {
        Some(name) => {
            let mut risks: Vec<(f32, Id)> = world.squad(club).filter_map(|p| super::medical::risk(world, career, p.id, true).map(|r| (r, p.id))).collect();
            risks.sort_by(|a, b| b.0.total_cmp(&a.0));
            let rows = risks
                .into_iter()
                .take(6)
                .map(|(r, id)| {
                    row(vec![
                        pcell(world, id),
                        cell(format!("{r:.0}")).tone(if r >= 60.0 {
                            "bad"
                        } else if r >= 35.0 {
                            "ok"
                        } else {
                            ""
                        }),
                        cell(format!("{:.0}%", career.players.get(&id).map(|s| s.condition * 100.0).unwrap_or(100.0))),
                    ])
                })
                .collect();
            out.push(table(&format!("Workload, from {name}"), &["Player", "Injury risk", "Condition"], rows, "Nobody to report on."));
        }
        None => out.push(toned("The club has no sports scientist. The medical centre shows a simpler risk estimate.", "ok")),
    }
    out
}

fn style(career: &Career) -> Option<String> {
    let m = &career.tactics_lab.matches;
    if m.len() < 8 {
        return None;
    }
    let n = m.len() as f32;
    let poss = m.iter().map(|x| if x.possession <= 1.0 { x.possession * 100.0 } else { x.possession }).sum::<f32>() / n;
    let shots = m.iter().map(|x| f32::from(x.shots_for)).sum::<f32>() / n;
    let against = m.iter().map(|x| f32::from(x.goals_against)).sum::<f32>() / n;
    let mut v = Vec::new();
    if poss >= 55.0 {
        v.push("keeps the ball");
    } else if poss <= 45.0 {
        v.push("plays on the break");
    }
    if shots >= 14.0 {
        v.push("attacks in numbers");
    }
    if against <= 0.9 {
        v.push("hard to score against");
    }
    Some(if v.is_empty() { "No strong leaning yet".into() } else { v.join(", ") })
}

pub fn page(world: &World, career: &Career) -> Page {
    let st = &career.extra.staffroom;
    let ok = can(career);
    let club = career.club_id;
    let mut rows = Vec::new();
    let coach_seat = my_coach_seat_id(career);
    for s in world.club_staff(club).filter(|s| coaching(s.role)) {
        let on = st.courses.iter().find(|c| c.staff == Some(s.id));
        let to = level(s.profile.badge) + 1;
        let mut r = row(vec![
            cell(s.person.full_name()),
            cell(s.role.title()),
            cell(world.age(&s.person).to_string()),
            cell(badge_name(s.profile.badge)),
            cell(match on {
                Some(c) => format!("On the {} course until {}", badge_name(c.to), c.ends),
                None if to >= ORDER.len() => "Fully qualified".into(),
                None => format!("Next: {} ({}, {} months)", badge_name(ORDER[to]), market::money(course(to).0), course(to).1),
            }),
        ]);
        let can_enrol_row = ok && (career.seat.at_club() || Some(s.id) == coach_seat);
        if can_enrol_row && on.is_none() && to < ORDER.len() {
            r = r.act(act("Send on course", "enrol").arg("staff", s.id).confirm(format!(
                "Pay {} for the {} course?",
                market::money(course(to).0),
                badge_name(ORDER[to])
            )));
        }
        rows.push(r);
    }
    let log = st.log.iter().rev().map(|(d, t)| row(vec![cell(d.to_string()), cell(t.clone())])).collect();
    let courses = vec![
        note("A badge is a coach's qualification. Courses cost the club a fee and take months; most are passed, and a failed course can be taken again. Badges sharpen coaching, lift standing, and count when clubs judge a coach."),
        table("Coaching staff", &["Name", "Job", "Age", "Badge", "Course"], rows, "The club has no coaching staff."),
        table("Results", &["Date", "What happened"], log, "No course has finished yet."),
    ];
    let mut you = Vec::new();
    if career.seat.manager || coach_seat.is_some() {
        let my_course = if career.seat.manager {
            st.courses.iter().find(|c| c.staff.is_none())
        } else {
            st.courses.iter().find(|c| c.staff == coach_seat)
        };
        let my_badge = if career.seat.manager {
            st.own
        } else {
            coach_seat
                .and_then(|id| world.staff.iter().find(|s| s.id == id))
                .map(|s| s.profile.badge)
                .unwrap_or(st.own)
        };
        let to = level(my_badge) + 1;
        let mut qfacts = vec![
            fact("Badge", badge_name(my_badge)).tip("Higher licences improve coaching and add to your standing when clubs judge you."),
            fact(
                "Course",
                match my_course {
                    Some(c) => format!("{} until {}", badge_name(c.to), c.ends),
                    None if to >= ORDER.len() => "You hold the highest licence".into(),
                    None => format!("Next: {} ({}, {} months)", badge_name(ORDER[to]), market::money(course(to).0), course(to).1),
                },
            ),
        ];
        if career.seat.manager {
            qfacts.push(fact("How your teams play", style(career).unwrap_or_else(|| "Too few matches to say".into())).tip("Worked out from your matches this season."));
        }
        you.push(facts("Your qualifications", qfacts));
        if my_course.is_none() && to < ORDER.len() {
            you.push(crate::career::pages::actions(
                "",
                vec![act("Start the course", "enrol_me")
                    .confirm(format!("The club pays {} for your {} course. Start it?", market::money(course(to).0), badge_name(ORDER[to])))
                    .off((!ok).then(|| "Not available.".to_string()))],
            ));
        }
    } else {
        you.push(note("Coaching badges are for managers and coaches."));
    }
    let retiring: Vec<_> = world
        .club_staff(club)
        .filter(|s| st.retiring.contains(&s.id) || world.age(&s.person) + 2 >= u32::from(retire_age(s)))
        .map(|s| {
            row(vec![
                cell(s.person.full_name()),
                cell(s.role.title()),
                cell(world.age(&s.person).to_string()),
                cell(if st.retiring.contains(&s.id) { "Retires this summer".to_string() } else { format!("Plans to retire at {}", retire_age(s)) })
                    .tone(if st.retiring.contains(&s.id) { "bad" } else { "ok" }),
            ])
        })
        .collect();
    Page {
        title: "Staff development".into(),
        intro: "Coaching courses, the specialists' reports, your own badges and who is close to retiring.".into(),
        tabs: vec![
            tab("courses", "Courses", courses),
            tab("reports", "Specialist reports", reports(world, career)),
            tab("you", "Your badges", you),
            tab("retire", "Retirements", vec![note("Staff say in March if they will retire in the summer. Players who retire sometimes stay in the game as coaches or scouts; they appear in the staff search without a club."), table("Close to retiring", &["Name", "Job", "Age", "Plan"], retiring, "Nobody is close to retiring.")]).badge(st.retiring.len()),
        ],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "enrol" => enrol(world, career, Some(pages::arg_id(args, "staff")?)),
        "enrol_me" => enrol(world, career, None),
        _ => Err("Unknown staff command.".into()),
    }
}
