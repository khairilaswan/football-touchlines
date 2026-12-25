//! Club staff seats: coach (training), scout (finding players), physio
//! (injury plans) and analyst (opposition reports). The AI manager still
//! picks the team; each job's work changes the club in a measurable way and
//! builds the person's reputation, which brings offers from bigger clubs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Id, Position, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};
use crate::tactics::Instructions;

use super::super::{market, Career, SeasonRecord};
use super::{train, Line, StaffJob, TrainingFocus};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryPlan {
    /// Longer out, back at full strength.
    Cautious,
    #[default]
    Standard,
    /// Back sooner, but fragile for a month.
    Aggressive,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisFocus {
    /// Sit deeper against a dangerous attack.
    TheirAttack,
    /// Go at a weak or high back line.
    TheirDefence,
    /// Play around a high press.
    TheirPress,
}

impl AnalysisFocus {
    pub const ALL: [AnalysisFocus; 3] = [AnalysisFocus::TheirAttack, AnalysisFocus::TheirDefence, AnalysisFocus::TheirPress];
}

/// The scout's brief: what the club wants found.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScoutBrief {
    pub position: Option<Position>,
    pub max_age: u8,
    /// Most the club would pay, in pounds.
    pub max_value: i64,
}

impl Default for ScoutBrief {
    fn default() -> Self {
        ScoutBrief { position: None, max_age: 27, max_value: 2_000_000 }
    }
}

/// A player the scout found, with the scout's estimates.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScoutFind {
    pub player_id: Id,
    pub date: Date,
    pub ability: u8,
    pub potential: u8,
    pub recommended: bool,
    /// Set when the club signs him.
    #[serde(default)]
    pub signed: bool,
}

/// An offer of the same job at a bigger club.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JobOffer {
    pub club_id: Id,
    pub wage_weekly: i64,
    pub expires: Date,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct StaffState {
    /// 0 to 100: how the game sees the person's work.
    pub reputation: f32,
    pub training: TrainingFocus,
    pub gains: u32,
    pub brief: ScoutBrief,
    pub finds: Vec<ScoutFind>,
    pub plans: BTreeMap<Id, RecoveryPlan>,
    /// Players back early: fragile until this date.
    pub fragile: BTreeMap<Id, Date>,
    pub days_saved: i32,
    pub setbacks: u32,
    /// Fixture id -> focus for the next match.
    pub analysis: Option<(u32, AnalysisFocus)>,
    pub analysed: u32,
    /// Points won in analysed matches against what was expected.
    pub analysed_points: f32,
    pub offer: Option<JobOffer>,
}

fn staff_of(world: &World, id: Id) -> Option<&crate::model::Staff> {
    world.staff.iter().find(|s| s.id == id)
}

pub(crate) fn start(world: &World, career: &mut Career, id: Id, job: StaffJob) {
    let s = staff_of(world, id);
    career.role.staff.reputation = s.map(|s| f32::from(s.reputation)).unwrap_or(40.0);
    let club = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();
    let what = match job {
        StaffJob::Coach => "Set the training focus each week from your Job screen. Good sessions make players better, and the board notices.",
        StaffJob::Scout => {
            "Set a brief and the scouting network sends you players every week. Recommend the best to the director: if the club signs one and he plays, your name rises."
        }
        StaffJob::Physio => "Every injured player needs a recovery plan. Bring them back too early and they break down again.",
        StaffJob::Analyst => "Before each match, tell the manager where to attack the opponent. Get it right and the team wins more.",
    };
    career.message("Manager", &format!("Welcome, {}", job.title().to_lowercase()), format!("Welcome to {club}. {what}"));
}

pub(crate) fn daily(world: &mut World, career: &mut Career, id: Id, job: StaffJob, weekly: bool) {
    // A move to a bigger club changes the career's club.
    if let Some(c) = staff_of(world, id).and_then(|s| s.club_id) {
        career.club_id = c;
    }
    let today = career.date;
    if let Some(o) = &career.role.staff.offer {
        if o.expires < today {
            career.role.staff.offer = None;
        }
    }
    match job {
        StaffJob::Coach => {
            if career.role.staff.training == TrainingFocus::Fitness {
                // Lighter sessions: a little more recovery each day.
                let club = career.club_id;
                let ids: Vec<Id> = world.squad(club).map(|p| p.id).collect();
                for pid in ids {
                    if let Some(s) = career.players.get_mut(&pid) {
                        s.condition = (s.condition + 0.02).min(1.0);
                    }
                }
            }
            if weekly {
                coach_week(world, career, id);
            }
        }
        StaffJob::Scout => {
            if weekly {
                scout_week(world, career, id);
            }
            mark_signings(world, career);
        }
        StaffJob::Physio => physio_day(world, career, id),
        StaffJob::Analyst => {}
    }
}

// ------------------------------------------------------------------ coach

fn coach_week(world: &mut World, career: &mut Career, id: Id) {
    let focus = career.role.staff.training;
    let coaching = staff_of(world, id).map(|s| f64::from(s.attributes.coaching)).unwrap_or(50.0);
    let youth = staff_of(world, id).map(|s| f64::from(s.attributes.youth_development)).unwrap_or(50.0);
    let badge_bonus = staff_of(world, id).map(|s| f64::from(s.profile.badge.level()) * 0.006).unwrap_or(0.0);
    let club = career.club_id;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("coach-{}", career.date)));
    let mut gains = 0;
    for p in world.players.iter_mut().filter(|p| p.club_id == Some(club)) {
        let age = p.person.birth_date.age_on(career.date);
        let young = if age <= 21 { 0.06 * youth / 50.0 } else { 0.0 };
        let p_gain = (0.05 + coaching / 900.0 + badge_bonus + young) * if age >= 30 { 0.4 } else { 1.0 };
        if rng.chance(p_gain) && train(p, focus, &mut rng).is_some() {
            gains += 1;
        }
    }
    career.role.staff.gains += gains;
    career.role.staff.reputation = (career.role.staff.reputation + gains as f32 * 0.08).min(100.0);
}

// ------------------------------------------------------------------ scout

fn scout_week(world: &World, career: &mut Career, id: Id) {
    let Some(s) = staff_of(world, id) else { return };
    let (judge_a, judge_p) = (s.attributes.judging_ability, s.attributes.judging_potential);
    let brief = career.role.staff.brief.clone();
    let club = career.club_id;
    let today = career.date;
    let level = {
        let mut a: Vec<u8> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.ability).collect();
        a.sort_unstable_by(|x, y| y.cmp(x));
        a.iter().take(11).map(|&x| f64::from(x)).sum::<f64>() / a.len().clamp(1, 11) as f64
    };
    let seen: Vec<Id> = career.role.staff.finds.iter().map(|f| f.player_id).collect();
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("scout-{today}")));
    let mut pool: Vec<&crate::model::Player> = world
        .players
        .iter()
        .filter(|p| p.club_id != Some(club) && p.squad == SquadRole::Senior && p.loan.is_none())
        .filter(|p| brief.position.is_none_or(|pos| p.position == pos || p.other_positions.contains(&pos)))
        .filter(|p| p.person.birth_date.age_on(today) <= u32::from(brief.max_age))
        .filter(|p| p.value <= brief.max_value)
        .filter(|p| !seen.contains(&p.id))
        .filter(|p| f64::from(p.ability) >= level - 12.0)
        .collect();
    rng.shuffle(&mut pool);
    let count = 1 + usize::from(s.attributes.judging_ability >= 60) + usize::from(rng.chance(0.4));
    let mut names = Vec::new();
    for p in pool.into_iter().take(count) {
        let err = |judge: u8, rng: &mut Rng| rng.normal(0.0, (100.0 - f64::from(judge)) / 12.0);
        let ability = (f64::from(p.ability) + err(judge_a, &mut rng)).clamp(1.0, 99.0) as u8;
        let potential = (f64::from(p.hidden.potential) + err(judge_p, &mut rng)).clamp(f64::from(ability), 99.0) as u8;
        names.push(format!(
            "{} ({}, {}, about {ability} now, {potential} at best)",
            p.person.full_name(),
            pos_text(p.position),
            p.person.birth_date.age_on(today)
        ));
        career.role.staff.finds.push(ScoutFind { player_id: p.id, date: today, ability, potential, recommended: false, signed: false });
    }
    if career.role.staff.finds.len() > 60 {
        let n = career.role.staff.finds.len() - 60;
        career.role.staff.finds.drain(0..n);
    }
    if !names.is_empty() {
        career.message("Scouting network", "This week's reports", format!("New players found: {}.", names.join("; ")));
    }
}

fn pos_text(p: Position) -> &'static str {
    crate::talk::position_word(p)
}

/// Asks the club to sign a player from the scout's reports.
pub fn recommend(world: &mut World, career: &mut Career, player_id: Id) -> Result<String, String> {
    let i = career.role.staff.finds.iter().position(|f| f.player_id == player_id).ok_or("He is not in your reports.")?;
    if career.role.staff.finds[i].recommended {
        return Err("You have already recommended him.".into());
    }
    if career.role.staff.finds.iter().filter(|f| f.recommended && f.date.days_until(career.date) <= 30).count() >= 3 {
        return Err("The director has three of your recommendations to look at already this month.".into());
    }
    career.role.staff.finds[i].recommended = true;
    let name = world.player(player_id).map(|p| p.person.full_name()).unwrap_or_default();
    let club = career.club_id;
    match market::ai_bid(world, career, club, player_id) {
        Ok(()) => Ok(format!("The director liked your report on {name} and has made a move.")),
        Err(why) => Ok(format!("The director read your report on {name} but will not move now: {why}")),
    }
}

fn mark_signings(world: &World, career: &mut Career) {
    let club = career.club_id;
    let mut bonus = 0.0;
    for f in career.role.staff.finds.iter_mut().filter(|f| f.recommended && !f.signed) {
        if world.player(f.player_id).is_some_and(|p| p.club_id == Some(club)) {
            f.signed = true;
            bonus += 4.0;
        }
    }
    if bonus > 0.0 {
        career.role.staff.reputation = (career.role.staff.reputation + bonus).min(100.0);
        career.message("Director of football", "Your recommendation signed", "A player you recommended has joined the club. Well found.".into());
    }
}

// ----------------------------------------------------------------- physio

fn physio_day(world: &World, career: &mut Career, id: Id) {
    let medical = staff_of(world, id).map(|s| f64::from(s.attributes.medical)).unwrap_or(50.0);
    let club = career.club_id;
    let today = career.date;
    let injured: Vec<(Id, u16)> = world.squad(club).filter_map(|p| career.players.get(&p.id).map(|s| (p.id, s.injury_days))).filter(|(_, d)| *d > 0).collect();
    let mut asked = Vec::new();
    for (pid, days) in &injured {
        let Some(plan) = career.role.staff.plans.get(pid).copied() else {
            // A new injury: ask for a plan.
            if !career.role.staff.plans.contains_key(pid) && *days > 3 {
                career.role.staff.plans.insert(*pid, RecoveryPlan::Standard);
                if let Some(p) = world.player(*pid) {
                    asked.push(format!("{} ({} days)", p.person.full_name(), days));
                }
            }
            continue;
        };
        // Plans act on the injury once, the day after they are set.
        let _ = plan;
    }
    for pid in career.role.staff.plans.keys().copied().collect::<Vec<_>>() {
        if !injured.iter().any(|(p, _)| *p == pid) {
            career.role.staff.plans.remove(&pid);
        }
    }
    career.role.staff.fragile.retain(|_, until| *until >= today);
    if !asked.is_empty() {
        career.role.wake = true;
        career.message("Medical room", "New injuries", format!("Choose a recovery plan for: {}. Standard is set until you decide.", asked.join(", ")));
    }
    // Good physios shave the odd day off long injuries.
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("physio-{today}")));
    for (pid, days) in injured {
        if days > 7 && rng.chance((medical - 40.0).max(0.0) / 600.0) {
            if let Some(s) = career.players.get_mut(&pid) {
                s.injury_days -= 1;
                career.role.staff.days_saved += 1;
            }
        }
    }
}

/// Sets a recovery plan for an injured player, changing the time out.
pub fn set_plan(world: &World, career: &mut Career, player_id: Id, plan: RecoveryPlan) -> Result<String, String> {
    let p = world.player(player_id).ok_or("unknown player")?;
    if p.club_id != Some(career.club_id) {
        return Err("He is not at the club.".into());
    }
    let days = career.players.get(&player_id).map(|s| s.injury_days).unwrap_or(0);
    if days == 0 {
        return Err("He is not injured.".into());
    }
    let old = career.role.staff.plans.get(&player_id).copied().unwrap_or_default();
    if old == plan {
        return Ok("No change.".into());
    }
    let factor = |p: RecoveryPlan| match p {
        RecoveryPlan::Cautious => 1.25,
        RecoveryPlan::Standard => 1.0,
        RecoveryPlan::Aggressive => 0.7,
    };
    let base = f64::from(days) / factor(old);
    let new_days = (base * factor(plan)).round().max(1.0) as u16;
    career.role.staff.days_saved += i32::from(days) - i32::from(new_days);
    if let Some(s) = career.players.get_mut(&player_id) {
        s.injury_days = new_days;
    }
    career.role.staff.plans.insert(player_id, plan);
    let today = career.date;
    if plan == RecoveryPlan::Aggressive {
        career.role.staff.fragile.insert(player_id, today.add_days(i64::from(new_days) + 30));
    } else {
        career.role.staff.fragile.remove(&player_id);
    }
    Ok(format!("{} is now due back in {new_days} days.", p.person.full_name()))
}

/// A player back early runs a higher risk of a new injury.
pub(crate) fn injury_risk(career: &Career, player_id: Id) -> u8 {
    if matches!(career.seat.person, Some(super::PersonSeat::Staff { job: StaffJob::Physio, .. })) && career.role.staff.fragile.contains_key(&player_id) {
        30
    } else {
        0
    }
}

/// Counts a new injury to a fragile player against the physio.
pub(crate) fn note_injury(career: &mut Career, player_id: Id) {
    if career.role.staff.fragile.remove(&player_id).is_some() {
        career.role.staff.setbacks += 1;
        career.role.staff.reputation = (career.role.staff.reputation - 3.0).max(0.0);
    }
}

// ---------------------------------------------------------------- analyst

/// The analyst's report on the next opponent, and the focus to send.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub fixture_id: u32,
    pub opponent: String,
    pub formation: String,
    pub style: Vec<String>,
    pub danger: Option<String>,
    pub chosen: Option<AnalysisFocus>,
}

pub fn report(world: &World, career: &Career) -> Option<Report> {
    let f = career.next_fixture()?;
    let opp = if f.home == career.club_id { f.away } else { f.home };
    let t = crate::career::sheets::club_tactic(world, career, opp);
    let i = &t.instructions;
    let mut style = Vec::new();
    if i.pressing >= 60 {
        style.push("They press high and hard.".to_string());
    }
    if i.line_height >= 60 {
        style.push("Their back line sits high.".into());
    } else if i.line_height <= 40 {
        style.push("They defend deep.".into());
    }
    if i.mentality >= 60 {
        style.push("They commit players forward.".into());
    }
    if i.directness >= 65 {
        style.push("They go long early.".into());
    }
    if style.is_empty() {
        style.push("A balanced side with no obvious habit.".into());
    }
    let danger = world
        .squad(opp)
        .filter(|p| matches!(p.position, Position::ST | Position::AM | Position::LW | Position::RW))
        .max_by_key(|p| (p.ability, p.id))
        .map(|p| format!("{} ({})", p.person.full_name(), pos_text(p.position)));
    let chosen = career.role.staff.analysis.filter(|(fid, _)| *fid == f.id).map(|(_, a)| a);
    Some(Report { fixture_id: f.id, opponent: world.club(opp).map(|c| c.name.clone()).unwrap_or_default(), formation: t.formation, style, danger, chosen })
}

pub fn set_focus(career: &mut Career, focus: AnalysisFocus) -> Result<(), String> {
    let f = career.next_fixture().ok_or("No match coming up.")?.id;
    career.role.staff.analysis = Some((f, focus));
    Ok(())
}

/// How well a focus fits the opponent, -1 to 1.
fn fit(focus: AnalysisFocus, theirs: &Instructions) -> f32 {
    let n = |v: u8| (f32::from(v) - 50.0) / 50.0;
    match focus {
        AnalysisFocus::TheirAttack => n(theirs.mentality).max(n(theirs.directness)),
        AnalysisFocus::TheirDefence => n(theirs.line_height),
        AnalysisFocus::TheirPress => n(theirs.pressing),
    }
}

/// Adjusts the team's instructions for an analysed match.
pub(crate) fn adjust(career: &Career, club: Id, fixture_id: u32, opponent: Id, ins: &mut Instructions) {
    if club != career.club_id || !matches!(career.seat.person, Some(super::PersonSeat::Staff { job: StaffJob::Analyst, .. })) {
        return;
    }
    let Some((fid, focus)) = career.role.staff.analysis else { return };
    if fid != fixture_id {
        return;
    }
    let Some(theirs) = career.clubs.get(&opponent).map(|c| c.tactic.instructions.clone()) else { return };
    // A focus that fits the opponent helps; one that does not costs a little.
    let k = fit(focus, &theirs);
    let step = |v: u8, d: f32| (f32::from(v) + d).clamp(0.0, 100.0) as u8;
    match focus {
        AnalysisFocus::TheirAttack => {
            ins.line_height = step(ins.line_height, -12.0 * k.signum().max(0.3));
            ins.mentality = step(ins.mentality, -6.0);
        }
        AnalysisFocus::TheirDefence => {
            ins.directness = step(ins.directness, 15.0 * k);
            ins.tempo = step(ins.tempo, 8.0);
        }
        AnalysisFocus::TheirPress => {
            ins.directness = step(ins.directness, 18.0 * k);
            ins.width = step(ins.width, 8.0);
        }
    }
}

/// After an analysed match: credit or blame for the focus.
pub(crate) fn after_match(world: &World, career: &mut Career, fixture_id: u32, points: f32, expected: f32) {
    if !matches!(career.seat.person, Some(super::PersonSeat::Staff { job: StaffJob::Analyst, .. })) {
        return;
    }
    if career.role.staff.analysis.map(|(f, _)| f) != Some(fixture_id) {
        return;
    }
    career.role.staff.analysis = None;
    career.role.staff.analysed += 1;
    career.role.staff.analysed_points += points - expected;
    career.role.staff.reputation = (career.role.staff.reputation + (points - expected) * 0.8).clamp(0.0, 100.0);
    let _ = world;
}

// ------------------------------------------------------------ the season

pub(crate) fn lines(world: &World, career: &Career, _id: Id, job: StaffJob) -> Vec<Line> {
    let st = &career.role.staff;
    let mut out = vec![("Reputation".to_string(), format!("{:.0}", st.reputation))];
    match job {
        StaffJob::Coach => out.push(("Training gains".into(), st.gains.to_string())),
        StaffJob::Scout => {
            out.push(("Players found".into(), st.finds.len().to_string()));
            out.push(("Recommendations signed".into(), st.finds.iter().filter(|f| f.signed).count().to_string()));
        }
        StaffJob::Physio => {
            out.push(("Days saved".into(), st.days_saved.to_string()));
            out.push(("Setbacks".into(), st.setbacks.to_string()));
        }
        StaffJob::Analyst => {
            out.push(("Matches analysed".into(), st.analysed.to_string()));
            out.push(("Points above expected".into(), format!("{:+.1}", st.analysed_points)));
        }
    }
    let _ = world;
    out
}

pub fn season_closed(world: &mut World, career: &mut Career, id: Id, job: StaffJob, record: &SeasonRecord) -> Vec<Line> {
    let out = lines(world, career, id, job);
    // Reputation shows in the person's record, which other clubs read.
    let rep = career.role.staff.reputation.round().clamp(1.0, 99.0) as u8;
    if let Some(s) = world.staff.iter_mut().find(|s| s.id == id) {
        s.reputation = rep;
    }
    // A bigger club may want the person (including a bigger Tier 1 club).
    let tier = world.club(career.club_id).map(|c| c.tier).unwrap_or(4);
    let club_rep = world.club(career.club_id).map(|c| c.reputation).unwrap_or(40);
    if rep > club_rep.saturating_add(5) {
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("offer-{}", record.year)));
        let bigger: Vec<Id> = world
            .clubs
            .iter()
            .filter(|c| c.id != career.club_id && (c.tier + 1 == tier || (c.tier == tier && c.reputation > club_rep + 8)))
            .map(|c| c.id)
            .collect();
        if !bigger.is_empty() {
            let to = *rng.pick(&bigger);
            let wage = staff_of(world, id).and_then(|s| s.contract.as_ref()).map(|c| c.wage_weekly).unwrap_or(800) * 13 / 10;
            career.role.staff.offer = Some(JobOffer { club_id: to, wage_weekly: wage, expires: career.date.add_days(21) });
            let name = world.club(to).map(|c| c.name.clone()).unwrap_or_default();
            career.message(
                "Agent",
                "A job offer",
                format!(
                    "{name} want you as their {}, on {} a week. Answer from the Job screen within three weeks.",
                    job.title().to_lowercase(),
                    market::money(wage)
                ),
            );
            career.role.wake = true;
        }
    }
    let _ = record;
    out
}

/// Takes the offered job: the person moves clubs and the career follows.
pub fn accept_offer(world: &mut World, career: &mut Career, id: Id, job: StaffJob) -> Result<String, String> {
    let o = career.role.staff.offer.take().ok_or("There is no offer to accept.")?;
    let role: StaffRole = job.staff_role();
    // The new club's current holder of the job leaves.
    if let Some(s) = world.staff.iter_mut().find(|s| s.club_id == Some(o.club_id) && s.role == role && s.id != id) {
        s.club_id = None;
        s.contract = None;
    }
    let expires = super::super::recruit::staff_contract_end(career.date, 2);
    let s = world.staff.iter_mut().find(|s| s.id == id).ok_or("unknown staff")?;
    s.club_id = Some(o.club_id);
    s.contract = Some(crate::model::Contract {
        wage_weekly: o.wage_weekly,
        expires,
        squad_number: None,
        release_clause: None,
        terms: Default::default(),
    });
    super::super::scouting::network::flush_spend(world, career);
    career.club_id = o.club_id;
    career.recruit = Default::default();
    career.scouting = Default::default();
    career.market.shortlist.clear();
    career.market.shortlists.clear();
    career.market.scouting.clear();
    super::super::scouting::network::ensure(world, career);
    career.role.staff.plans.clear();
    career.role.staff.fragile.clear();
    career.role.staff.analysis = None;
    let name = world.club(o.club_id).map(|c| c.name.clone()).unwrap_or_default();
    Ok(format!("You have joined {name}."))
}
