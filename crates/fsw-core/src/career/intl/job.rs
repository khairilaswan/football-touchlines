//! The player's national team job, alongside the club: the appointment,
//! the squads he picks, the tactic, the matches he plays himself, and the
//! FA that judges him. Also the other national posts: head coaches who
//! leave after tournaments, the vacancies they leave and who fills them.

use serde::{Deserialize, Serialize};

use super::play::{self, group_of, nation_name, pick_squad, primary_cutoffs};
use super::{data, setup, Intl};
use crate::career::calendar::{Fixture, FixtureKind};
use crate::career::news::Category;
use crate::career::{Career, PlayedMatch};
use crate::date::Date;
use crate::matchsim;
use crate::model::{Id, World};
use crate::pack::Pack;
use crate::rng::{hash_str, Rng};
use crate::tactics::{styles, Tactic, FORMATIONS};

/// The FA's confidence a new head coach starts with (0 to 100).
const START_CONFIDENCE: f32 = 60.0;
/// Below this after any match the FA sacks him.
const SACK_BELOW: f32 = 15.0;
/// Below this when a tournament has been judged the FA makes a change.
const SACK_AFTER_TOURNAMENT: f32 = 30.0;
/// At least this when the contract runs out and it is renewed.
const RENEW_FROM: f32 = 45.0;
/// The fewest players a squad can be cut to.
const MIN_SQUAD: usize = 18;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Job {
    pub nation: String,
    pub since: Date,
    /// The contract runs to this day: the end of July after a tournament.
    pub until: Date,
    /// The FA's confidence, 0 to 100.
    pub confidence: f32,
    /// The assistant plays the matches (they do not stop the calendar).
    #[serde(default)]
    pub delegate: bool,
    /// The national team's tactic; None plays the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tactic: Option<Tactic>,
    /// What the FA expects at each tournament, and whether it was judged.
    #[serde(default)]
    pub targets: Vec<Target>,
    /// The FA's verdicts, newest last.
    #[serde(default)]
    pub verdicts: Vec<(Date, String)>,
    #[serde(default)]
    pub played: u16,
    #[serde(default)]
    pub won: u16,
    #[serde(default)]
    pub drawn: u16,
    #[serde(default)]
    pub lost: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Target {
    pub edition: String,
    /// The round the FA expects (see [`LEVELS`]).
    pub aim: u8,
    #[serde(default)]
    pub reached: Option<u8>,
}

/// A national job the player has had.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PastJob {
    pub nation: String,
    pub from: Date,
    pub to: Date,
    /// "Resigned", "Sacked", "Contract not renewed".
    pub ended: String,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
}

/// How far a nation went at a finals tournament, by level.
pub const LEVELS: [&str; 7] = ["group stage", "round of 32", "round of 16", "quarter-finals", "semi-finals", "final", "winners"];

impl Job {
    pub fn tactic_or_default(&self) -> Tactic {
        let mut t = self.tactic.clone().unwrap_or_else(|| {
            let s = styles::styles().into_iter().next();
            match s {
                Some(s) => {
                    let mut t = Tactic::new("4-2-3-1", s.tactic.instructions.clone());
                    t.plans = s.plans_for(&t.slots(), &t.oop_slots());
                    t.style = Some(s.name.to_string());
                    t
                }
                None => Tactic::new("4-2-3-1", crate::tactics::Instructions::balanced()),
            }
        });
        // The best eleven of the squad on the day.
        t.lineup.clear();
        t.bench.clear();
        t.auto_select = true;
        t
    }

    fn result(&mut self, w: f32, we: f32, weight: u8, gf: u8, ga: u8) {
        self.played += 1;
        match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => self.won += 1,
            std::cmp::Ordering::Equal => self.drawn += 1,
            std::cmp::Ordering::Less => self.lost += 1,
        }
        // A result against the odds moves the FA, more in the matches that
        // count: a friendly a fifth as much as a match at the finals.
        let imp = (f32::from(weight) / 60.0).clamp(0.2, 1.0);
        self.confidence = (self.confidence + (w - we) * 18.0 * imp).clamp(0.0, 100.0);
    }

    fn verdict(&mut self, date: Date, text: String) {
        self.verdicts.push((date, text));
        if self.verdicts.len() > 20 {
            self.verdicts.remove(0);
        }
    }
}

/// The FA's view of its confidence, in words.
pub fn confidence_word(c: f32) -> &'static str {
    match c {
        c if c >= 80.0 => "Delighted",
        c if c >= 60.0 => "Pleased",
        c if c >= 45.0 => "Satisfied",
        c if c >= 30.0 => "Concerned",
        _ => "Your job is at risk",
    }
}

/// Called from the ranking update after every international.
pub(crate) fn on_result(intl: &mut Intl, home: &str, away: &str, w: (f32, f32), we_home: f32, weight: u8, goals: (u8, u8)) {
    let Some(j) = intl.job.as_mut() else { return };
    if j.nation == home {
        j.result(w.0, we_home, weight, goals.0, goals.1);
    } else if j.nation == away {
        j.result(w.1, 1.0 - we_home, weight, goals.1, goals.0);
    }
}

// ------------------------------------------------------------ appointment

/// The contract's last day: the end of July after the nation's next
/// finals tournament at least a year away (the Euro Crown for European
/// nations, else the Globe Cup).
fn contract_end(code: &str, today: Date) -> Date {
    let europe = data::confed_of(code) == "Europe";
    let mut y = today.year;
    loop {
        let fits = y % 2 == 0 && (europe || y % 4 == 2);
        let end = Date::new(y, 7, 31);
        if fits && today.days_until(end) >= 365 {
            return end;
        }
        y += 1;
    }
}

/// The standing an FA wants, by the nation's ranking points.
fn wanted(points: f32) -> u8 {
    if points >= 1850.0 {
        72
    } else if points >= 1650.0 {
        55
    } else {
        35
    }
}

/// The player's standing for a national job: the better of his club's
/// reputation and his own as a manager.
fn standing(world: &World, career: &Career) -> u8 {
    let club = world.club(career.club_id).map(|c| c.reputation).unwrap_or(30);
    let own = crate::career::extra::jobs::standing(career).round().clamp(1.0, 100.0) as u8;
    club.max(own)
}

/// What applying for a nation's post needs, and whether the player has it.
pub fn application(world: &World, career: &Career, code: &str) -> Result<u8, String> {
    if career.intl.job.is_some() {
        return Err("You already manage a national team: step down first.".into());
    }
    if !career.seat.at_club() || career.sacked {
        return Err("Only a club's manager can take a national job alongside it.".into());
    }
    if data::nation(code).is_none() {
        return Err("Unknown national team.".into());
    }
    let name = nation_name(world, code);
    if let Some(p) = career.intl.past.iter().rev().find(|p| p.nation == code && p.ended == "Sacked") {
        if p.to.days_until(career.date) < 730 {
            return Err(format!("The {name} FA sacked you less than two years ago and will not have you back yet."));
        }
    }
    let pts = career.intl.points(code);
    let vacant = career.intl.vacant.contains_key(code) || play::coach(world, code).is_none();
    // A post with a head coach in it: the FA would have to let him go.
    let need = wanted(pts) + if vacant { 0 } else { 10 };
    let have = standing(world, career);
    if have < need {
        let why = if vacant {
            format!("The {name} FA thanked you for your interest, but wants a manager with higher standing (reputation {need}+; yours counts as {have}).")
        } else {
            format!("{name} have a head coach. The FA would only let him go for a manager of real standing (reputation {need}+; yours counts as {have}). Posts open up after tournaments.")
        };
        return Err(why);
    }
    Ok(need)
}

/// The FA appoints the player. The head coach in post, if any, leaves.
pub fn appoint(world: &mut World, career: &mut Career, code: &str) -> Result<String, String> {
    application(world, career, code)?;
    let today = career.date;
    let name = nation_name(world, code);
    let mut tactic = None;
    let mut gone = String::new();
    if let Some(c) = world.staff.iter_mut().find(|s| s.role == crate::model::StaffRole::NationalCoach && s.profile.national_team.as_deref() == Some(code)) {
        tactic = Some(crate::career::sheets::ai_tactic_for(c, career.season.year));
        c.profile.national_team = None;
        c.contract = None;
        gone = c.person.full_name();
    }
    if !gone.is_empty() {
        career.intl.coach_news.push((today, format!("{name}: {gone} makes way for you.")));
    }
    career.intl.vacant.remove(code);
    let until = contract_end(code, today);
    career.intl.user_nation = Some(code.to_string());
    career.intl.job = Some(Job {
        nation: code.to_string(),
        since: today,
        until,
        confidence: START_CONFIDENCE,
        delegate: false,
        tactic,
        targets: Vec::new(),
        verdicts: vec![(today, format!("Appointed head coach of {name} until {}.", until))],
        played: 0,
        won: 0,
        drawn: 0,
        lost: 0,
    });
    let headline = format!("Dual role: {name} appoint new national team boss");
    let body = if gone.is_empty() {
        format!("The {name} FA have appointed you to manage the national side alongside your club duties, on a contract until {until}.")
    } else {
        format!("The {name} FA have appointed you to manage the national side alongside your club duties, on a contract until {until}. {gone} leaves the post.")
    };
    crate::career::news::club_story(world, career, Category::Manager, &headline, &body, 4);
    career.message(
        &format!("{name} FA"),
        "Welcome aboard",
        format!(
            "You are head coach of {name} until {until}. Your assistant names a squad ten days before each window (sixteen before a tournament) and you can change it on the International page, under My national team, until the players meet up. Set the national team's tactic there too. Your matches stop the calendar like your club's, unless you let the assistant take them. The FA will judge you on results and on how far you go at tournaments."
        ),
    );
    Ok(format!("Appointed head coach of {name} until {until}, alongside your club."))
}

/// The player leaves the national job: "Resigned", "Sacked" or "Contract
/// not renewed". The post falls vacant.
pub fn leave(world: &World, career: &mut Career, ended: &str, why: &str) {
    let Some(j) = career.intl.job.take() else {
        career.intl.user_nation = None;
        return;
    };
    let today = career.date;
    career.intl.user_nation = None;
    let name = nation_name(world, &j.nation);
    career.intl.past.push(PastJob {
        nation: j.nation.clone(),
        from: j.since,
        to: today,
        ended: ended.to_string(),
        played: j.played,
        won: j.won,
        drawn: j.drawn,
        lost: j.lost,
    });
    career.intl.vacant.insert(j.nation.clone(), today);
    let record = format!("played {}, won {}, drawn {}, lost {}", j.played, j.won, j.drawn, j.lost);
    let (headline, line) = match ended {
        "Sacked" => (format!("{name} sack their head coach"), format!("The {name} FA have dismissed you as head coach. {why} Your record: {record}.")),
        "Resigned" => (format!("{name} head coach steps down"), format!("You have stepped down as head coach of {name}. Your record: {record}.")),
        _ => (format!("{name} part company with their head coach"), format!("Your contract as head coach of {name} has run out and the FA have not renewed it. {why} Your record: {record}.")),
    };
    career.intl.coach_news.push((today, format!("{name}: you leave the post ({}).", ended.to_lowercase())));
    crate::career::news::club_story(world, career, Category::Manager, &headline, &line, 4);
    if ended != "Resigned" {
        career.message(&format!("{name} FA"), &headline, line);
    }
}

// ------------------------------------------------------------ the squad

/// The squad the player can still change: the days the players are away
/// and the squad's largest size. None once they have met up, or before a
/// squad is named.
pub fn squad_open(career: &Career) -> Option<(Date, Date, usize)> {
    let j = career.intl.job.as_ref()?;
    let team = career.intl.teams.get(&j.nation)?;
    let today = career.date;
    if team.squad_for.is_none_or(|u| u < today) || team.squad.is_empty() {
        return None;
    }
    let (from, until) = career.intl.away.iter().filter(|(_, a)| a.2 == j.nation && a.1 >= today).map(|(_, a)| (a.0, a.1)).min()?;
    if today >= from {
        return None;
    }
    let size = if team.squad.len() > 23 || until.days_until(from).abs() > 20 { 26 } else { 23 };
    Some((from, until, size))
}

/// Takes a player out of the player's national squad; with `replace`, the
/// assistant calls up the next man in the same part of the team.
pub fn drop_player(world: &World, career: &mut Career, id: Id, replace: bool) -> Result<Option<Id>, String> {
    let code = career.intl.user_nation.clone().ok_or("You do not manage a national team.")?;
    let squad = career.intl.teams.get(&code).map(|t| t.squad.clone()).unwrap_or_default();
    if !squad.contains(&id) {
        return Err("He is not in your squad.".into());
    }
    let (from, until) = career.intl.away.get(&id).map(|a| (a.0, a.1)).ok_or("He is not called up at the moment.")?;
    if career.date >= from {
        return Err("The squad has met up: only an injury changes it now.".into());
    }
    if !replace && squad.len() <= MIN_SQUAD {
        return Err(format!("A squad needs at least {MIN_SQUAD} players: call someone else up first."));
    }
    let gk = world.player(id).is_some_and(|p| p.position == crate::model::Position::GK);
    if !replace && gk && squad.iter().filter(|x| world.player(**x).is_some_and(|p| p.position == crate::model::Position::GK)).count() <= 2 {
        return Err("Keep at least two goalkeepers: call another up first.".into());
    }
    career.intl.away.remove(&id);
    let mut replacement = None;
    if replace {
        let group = world.player(id).map(|p| group_of(p.position)).unwrap_or(3);
        let cands = pick_squad(world, career, &code, (squad.len() + 12).min(60), from.add_days(3), &primary_cutoffs(world));
        let fresh: Vec<Id> = cands.into_iter().filter(|x| !squad.contains(x) && *x != id && !career.intl.away.contains_key(x)).collect();
        replacement = fresh.iter().copied().find(|x| world.player(*x).is_some_and(|p| group_of(p.position) == group)).or_else(|| fresh.first().copied());
    }
    if let Some(t) = career.intl.teams.get_mut(&code) {
        t.squad.retain(|x| *x != id);
        if let Some(r) = replacement {
            t.squad.push(r);
        }
    }
    if let Some(r) = replacement {
        career.intl.away.insert(r, (from, until, code.clone()));
    }
    Ok(replacement)
}

/// Players the player could add to his squad, best first.
pub fn candidates(world: &World, career: &Career) -> Vec<Id> {
    let Some(code) = career.intl.user_nation.as_deref() else { return Vec::new() };
    let Some((from, _, _)) = squad_open(career) else { return Vec::new() };
    let squad = career.intl.teams.get(code).map(|t| t.squad.clone()).unwrap_or_default();
    pick_squad(world, career, code, 70, from.add_days(3), &primary_cutoffs(world)).into_iter().filter(|x| !squad.contains(x) && !career.intl.away.contains_key(x)).take(40).collect()
}

/// Adds a player to the player's national squad.
pub fn call_up(world: &World, career: &mut Career, id: Id) -> Result<String, String> {
    let code = career.intl.user_nation.clone().ok_or("You do not manage a national team.")?;
    let (from, until, size) = squad_open(career).ok_or("There is no squad to change at the moment: the assistant names one ten days before each window.")?;
    let p = world.player(id).ok_or("Unknown player.")?;
    if !setup::eligible(p, &code) {
        return Err(format!("{} cannot play for {}.", p.person.full_name(), nation_name(world, &code)));
    }
    if career.players.get(&id).is_some_and(|s| s.global_ban > 0) {
        return Err(format!("{} is serving a global FIFA ban and cannot be called up.", p.person.full_name()));
    }
    if career.intl.away.contains_key(&id) {
        return Err("He is already called up.".into());
    }
    let squad = career.intl.teams.get(&code).map(|t| t.squad.clone()).unwrap_or_default();
    if squad.len() >= size {
        return Err(format!("The squad is full ({size}): leave someone out first."));
    }
    let name = p.person.full_name();
    career.intl.away.insert(id, (from, until, code.clone()));
    if let Some(t) = career.intl.teams.get_mut(&code) {
        t.squad.push(id);
        t.squad.sort_by_key(|x| world.player(*x).map(|p| (crate::model::Position::ALL.iter().position(|q| *q == p.position).unwrap_or(9), p.id)).unwrap_or((9, *x)));
    }
    Ok(format!("{name} is called up."))
}

// ------------------------------------------------------------ the tactic

/// The national team plays a formation and a playing style.
pub fn set_tactic(career: &mut Career, formation: &str, style: &str) -> Result<String, String> {
    let j = career.intl.job.as_mut().ok_or("You do not manage a national team.")?;
    if !FORMATIONS.contains(&formation) {
        return Err("Unknown formation.".into());
    }
    let s = styles::by_name(style).ok_or("Unknown playing style.")?;
    let mut t = Tactic::new(formation, s.tactic.instructions.clone());
    if s.tactic.formation == t.formation {
        t.oop_formation = s.tactic.oop_formation.clone();
    }
    t.plans = s.plans_for(&t.slots(), &t.oop_slots());
    t.style = Some(s.name.to_string());
    j.tactic = Some(t);
    Ok(format!("The national team will play {formation}, {}.", s.name))
}

/// The national team plays the club's tactic.
pub fn copy_club_tactic(career: &mut Career) -> Result<String, String> {
    let club = career.club_id;
    let t = career.clubs.get(&club).map(|c| c.tactic.clone()).ok_or("No club tactic.")?;
    let j = career.intl.job.as_mut().ok_or("You do not manage a national team.")?;
    j.tactic = Some(t.clone());
    Ok(format!("The national team will play your club's tactic ({}).", t.formation))
}

pub fn set_delegate(career: &mut Career, on: bool) -> Result<String, String> {
    let j = career.intl.job.as_mut().ok_or("You do not manage a national team.")?;
    j.delegate = on;
    Ok(if on { "Your assistant will take the national team's matches." } else { "You will take the national team's matches yourself." }.into())
}

// ------------------------------------------------------------ match days

/// The player's national team plays today and he takes the match.
pub fn match_today(career: &Career) -> Option<u32> {
    let j = career.intl.job.as_ref().filter(|j| !j.delegate)?;
    career.intl.fixtures.iter().find(|f| f.date == career.date && f.result.is_none() && (f.home == j.nation || f.away == j.nation)).map(|f| f.id)
}

/// Plays the player's national team match today with the full match
/// engine (`watch` keeps a replay for the viewer).
pub fn play_match(world: &mut World, career: &mut Career, watch: bool) -> Result<PlayedMatch, String> {
    let code = career.intl.user_nation.clone().ok_or("You do not manage a national team.")?;
    let today = career.date;
    let i = career
        .intl
        .fixtures
        .iter()
        .position(|f| f.date == today && f.result.is_none() && (f.home == code || f.away == code))
        .ok_or("Your national team does not play today.")?;
    let f = career.intl.fixtures[i].clone();
    let competitive = f.weight >= 15;
    let home = play::sheet_for(world, career, &f.home, f.date, competitive);
    let away = play::sheet_for(world, career, &f.away, f.date, competitive);
    let cond = play::conditions(&f, &career.intl);
    // A side that cannot field a team (a nation with too few players) is
    // beyond the full engine: the quick model settles it.
    let outcome = if home.starters.len() < 11 || away.starters.len() < 11 {
        matchsim::quick::simulate(&home, &away, &cond)
    } else {
        matchsim::engine::simulate_managed(&home, &away, &cond, watch, [false, false])
    };
    let mut hurt = Vec::new();
    play::apply(world, career, i, &home, &away, &outcome, &mut hurt);
    play::rank_nations(world, &career.intl);
    let ours: Vec<String> = hurt
        .iter()
        .filter(|(_, c, _)| *c == code)
        .map(|(id, _, days)| format!("{} (about {days} days)", world.player(*id).map(|p| p.person.full_name()).unwrap_or_default()))
        .collect();
    if !ours.is_empty() {
        career.message("National team doctor", "Injuries", format!("Injured in the match: {}.", ours.join("; ")));
    }
    let edition = career.intl.edition(&f.edition).map(|e| e.name.clone()).unwrap_or_else(|| "Friendly".into());
    let result = career.intl.fixtures[i].result.clone();
    let fixture = Fixture {
        id: f.id,
        competition_id: 0,
        kind: if f.edition == "friendly" { FixtureKind::Friendly } else if f.knockout { FixtureKind::Cup } else { FixtureKind::League },
        round: 0,
        round_name: if f.edition == "friendly" { "International friendly".into() } else { format!("{edition}, {}", f.label) },
        date: f.date,
        home: 0,
        away: 0,
        neutral: f.neutral,
        knockout: f.knockout,
        result,
        leg: f.leg,
        venue: Some(f.venue.clone()),
        kickoff: 0,
        televised: false,
    };
    Ok(PlayedMatch { visuals: None, fixture, stadium: f.venue.clone(), weather: cond.weather, home, away, outcome, conditions: None })
}

// ------------------------------------------------------------ the days

/// Before the day's matches: an older save's job, the contract, targets
/// for tournaments just drawn, and coaches for vacant posts.
pub fn daily_before(world: &mut World, career: &mut Career, pack: &Pack) {
    let today = career.date;
    // A job taken before national jobs had contracts.
    if let (Some(code), None) = (career.intl.user_nation.clone(), career.intl.job.as_ref()) {
        career.intl.job = Some(Job {
            nation: code.clone(),
            since: today,
            until: contract_end(&code, today),
            confidence: START_CONFIDENCE,
            delegate: false,
            tactic: None,
            targets: Vec::new(),
            verdicts: Vec::new(),
            played: 0,
            won: 0,
            drawn: 0,
            lost: 0,
        });
        if let Some(c) = world.staff.iter_mut().find(|s| s.role == crate::model::StaffRole::NationalCoach && s.profile.national_team.as_deref() == Some(code.as_str())) {
            c.profile.national_team = None;
            c.contract = None;
        }
    }
    seed_tournaments(world, career);
    // The contract runs out.
    if let Some(j) = career.intl.job.clone() {
        if today > j.until {
            if j.confidence >= RENEW_FROM {
                let until = contract_end(&j.nation, today);
                let name = nation_name(world, &j.nation);
                if let Some(job) = career.intl.job.as_mut() {
                    job.until = until;
                    job.verdict(today, format!("Contract renewed until {until}."));
                }
                career.message(&format!("{name} FA"), "A new contract", format!("The FA are happy with your work and have extended your contract as head coach of {name} until {until}."));
            } else {
                leave(world, career, "Contract not renewed", "The FA want a new direction.");
            }
        }
    }
    fill_vacancies(world, career, pack);
}

/// After the day's matches: the FA's patience, tournaments judged, and
/// head coaches who leave after them.
pub fn daily_after(world: &mut World, career: &mut Career, _pack: &Pack) {
    let today = career.date;
    judge_tournaments(world, career);
    if let Some(j) = career.intl.job.as_ref() {
        let played_today = career.intl.fixtures.iter().any(|f| f.date == today && f.result.is_some() && (f.home == j.nation || f.away == j.nation));
        if played_today && j.confidence < SACK_BELOW {
            leave(world, career, "Sacked", "Results have fallen well short of what the FA expect.");
        }
    }
}

/// Finals tournaments are seeded when their groups are drawn: the FA's
/// targets come from the seeding, and nations that were expected there but
/// did not qualify are judged now.
fn seed_tournaments(world: &mut World, career: &mut Career) {
    let finals: Vec<(String, String, i32, Vec<String>)> = career
        .intl
        .editions
        .iter()
        .filter(|e| super::crowns::is_finals(&e.key) && !e.done && !career.intl.seeding.contains_key(&e.key))
        .filter_map(|e| e.stage("groups").map(|s| (e.key.clone(), e.comp.clone(), e.year, s.groups.iter().flat_map(|g| g.teams.clone()).collect())))
        .collect();
    for (key, comp, year, teams) in finals {
        let mut seeded = teams.clone();
        seeded.sort_by(|a, b| career.intl.points(b).total_cmp(&career.intl.points(a)).then(a.cmp(b)));
        career.intl.seeding.insert(key.clone(), seeded.clone());
        let name = career.intl.edition(&key).map(|e| e.name.clone()).unwrap_or_default();
        // Nations expected to qualify that did not.
        let ranked = career.intl.ranked();
        let mut missed: Vec<String> = Vec::new();
        for confed in data::CONFEDS {
            let slots = qualifying_slots(confed, &comp, year);
            if slots == 0 {
                continue;
            }
            let expected: Vec<&String> = ranked.iter().filter(|c| data::confed_of(c) == confed).take(slots).collect();
            missed.extend(expected.into_iter().filter(|c| !teams.contains(c)).cloned());
        }
        for code in &missed {
            if career.intl.job.as_ref().is_some_and(|j| &j.nation == code) {
                let nation = nation_name(world, code);
                if let Some(j) = career.intl.job.as_mut() {
                    j.confidence = (j.confidence - 40.0).max(0.0);
                    j.verdict(career.date, format!("Failed to qualify for {name}."));
                }
                career.message(&format!("{nation} FA"), "Failing to qualify", format!("{nation} were expected at {name} and will not be there. The FA are deeply disappointed."));
                if career.intl.job.as_ref().is_some_and(|j| j.confidence < SACK_AFTER_TOURNAMENT) {
                    leave(world, career, "Sacked", &format!("Missing {name} was not acceptable."));
                }
            } else {
                coach_may_leave(world, career, code, 0.6, &format!("after failing to qualify for {name}"));
            }
        }
        // The player's target.
        if let Some(code) = career.intl.job.as_ref().map(|j| j.nation.clone()) {
            if let Some(pos) = seeded.iter().position(|c| *c == code) {
                let aim = aim_for(pos + 1, seeded.len());
                let nation = nation_name(world, &code);
                if let Some(j) = career.intl.job.as_mut() {
                    j.targets.push(Target { edition: key.clone(), aim, reached: None });
                }
                career.message(
                    &format!("{nation} FA"),
                    &format!("Our target at {name}"),
                    format!("{nation} go to {name} seeded {} of {}. The FA expect you to reach the {}.", pos + 1, seeded.len(), LEVELS[usize::from(aim)]),
                );
            }
        }
    }
}

/// Places a confederation can expect at a finals tournament.
fn qualifying_slots(confed: &str, comp: &str, year: i32) -> usize {
    if super::crowns::is_crown(comp) {
        return super::crowns::places(comp, year, confed);
    }
    if comp == "euro_crown" {
        return if confed == "Europe" { 24 } else { 0 };
    }
    match confed {
        "Europe" => 16,
        "South America" => 6,
        "Africa" => 9,
        "Asia" => 8,
        "North America" => 6,
        "Oceania" => 1,
        _ => 0,
    }
}

/// The round a nation seeded `seed` of `teams` is expected to reach.
fn aim_for(seed: usize, teams: usize) -> u8 {
    match seed {
        1..=4 => 4,
        5..=8 if teams > 8 => 3,
        9..=16 if teams > 16 => 2,
        17..=32 if teams > 32 => 1,
        _ => 0,
    }
}

/// How far a nation went at a finals tournament (see [`LEVELS`]).
fn reached(intl: &Intl, key: &str, code: &str) -> u8 {
    let Some(e) = intl.edition(key) else { return 0 };
    if e.winner.as_deref() == Some(code) && e.done {
        return 6;
    }
    let mut level = 0;
    for (stage, l) in [("r32", 1), ("r16", 2), ("qf", 3), ("sf", 4), ("final", 5)] {
        if e.stage(stage).is_some_and(|s| s.ties.iter().any(|t| t.a == code || t.b == code)) {
            level = l;
        }
    }
    level
}

/// Nations out of a finals tournament are judged: the player by his FA,
/// other head coaches by whether they stay.
fn judge_tournaments(world: &mut World, career: &mut Career) {
    let today = career.date;
    let seeded: Vec<(String, Vec<String>)> = career.intl.seeding.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    for (key, teams) in seeded {
        let Some(e) = career.intl.edition(&key).cloned() else { continue };
        let first = career.intl.fixtures.iter().filter(|f| f.edition == key).map(|f| f.date).min();
        let Some(first) = first else { continue };
        for (i, code) in teams.iter().enumerate() {
            let done_key = format!("judged:{key}:{code}");
            if career.intl.done.contains(&done_key) {
                continue;
            }
            let out = career.intl.teams.get(code).and_then(|t| t.out_on).is_some_and(|d| d >= first && d <= today);
            if !out && !e.done {
                continue;
            }
            // The final and the third-place match: judged once the edition is over.
            let level = reached(&career.intl, &key, code);
            if level >= 4 && !e.done {
                continue;
            }
            career.intl.done.push(done_key);
            let aim = aim_for(i + 1, teams.len());
            let diff = i32::from(level) - i32::from(aim);
            if career.intl.job.as_ref().is_some_and(|j| &j.nation == code) {
                judge_player(world, career, &key, &e.name, aim, level);
            } else {
                let p = match diff {
                    d if d >= 1 => 0.05,
                    0 => 0.15,
                    -1 => 0.4,
                    _ => 0.7,
                };
                let how = if diff >= 0 { format!("after {}", e.name) } else { format!("after a disappointing {}", e.name) };
                coach_may_leave(world, career, code, p, &how);
            }
        }
    }
}

fn judge_player(world: &World, career: &mut Career, key: &str, name: &str, aim: u8, level: u8) {
    let today = career.date;
    let diff = i32::from(level) - i32::from(aim);
    let (change, word) = match diff {
        d if d >= 2 => (25.0, "a triumph"),
        1 => (12.0, "better than expected"),
        0 => (5.0, "what was expected"),
        -1 => (-15.0, "short of expectations"),
        -2 => (-30.0, "a failure"),
        _ => (-45.0, "a disaster"),
    };
    let Some(code) = career.intl.job.as_ref().map(|j| j.nation.clone()) else { return };
    let nation = nation_name(world, &code);
    let did = if usize::from(level) + 1 >= LEVELS.len() {
        "won it".to_string()
    } else if level == 0 {
        "out in the group stage".to_string()
    } else {
        format!("reached the {}", LEVELS[usize::from(level)])
    };
    let line = format!("{name}: {did} (target: the {}), {word}.", LEVELS[usize::from(aim)]);
    if let Some(j) = career.intl.job.as_mut() {
        j.confidence = (j.confidence + change).clamp(0.0, 100.0);
        if let Some(t) = j.targets.iter_mut().find(|t| t.edition == key) {
            t.reached = Some(level);
        }
        j.verdict(today, line.clone());
    }
    career.message(&format!("{nation} FA"), &format!("{name}: the FA's verdict"), format!("{line} The FA's view of your work: {}.", confidence_word(career.intl.job.as_ref().map(|j| j.confidence).unwrap_or(0.0)).to_lowercase()));
    if career.intl.job.as_ref().is_some_and(|j| j.confidence < SACK_AFTER_TOURNAMENT) {
        leave(world, career, "Sacked", &format!("{name} was not good enough."));
    }
}

/// A head coach leaves his national team with chance `p` (more likely when
/// he is old); the post falls vacant.
fn coach_may_leave(world: &mut World, career: &mut Career, code: &str, p: f64, how: &str) {
    let today = career.date;
    let Some(c) = world.staff.iter_mut().find(|s| s.role == crate::model::StaffRole::NationalCoach && s.profile.national_team.as_deref() == Some(code)) else { return };
    let age = c.person.birth_date.age_on(today);
    let p = if age >= 66 { (p + 0.4).min(0.95) } else { p };
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("intl-coach-leaves-{code}-{today}")));
    if !rng.chance(p) {
        return;
    }
    let name = c.person.full_name();
    c.profile.national_team = None;
    c.contract = None;
    let nation = nation_name(world, code);
    let line = if age >= 66 { format!("{nation}: {name} retires {how}.") } else { format!("{nation}: {name} leaves {how}.") };
    career.intl.vacant.insert(code.to_string(), today);
    career.intl.coach_news.push((today, line.clone()));
    if career.intl.rank_of(code) <= 30 || world.club(career.club_id).is_some_and(|c| c.nation == code) {
        career.news.push(today, Category::Manager, format!("{nation} need a new head coach"), line, "FA statement".into(), vec![], vec![], 2);
    }
}

/// Vacant posts are filled after three to eight weeks, or at once when the
/// nation plays within a fortnight. The player's own post is never filled
/// while he holds it.
fn fill_vacancies(world: &mut World, career: &mut Career, pack: &Pack) {
    let today = career.date;
    let due: Vec<String> = career
        .intl
        .vacant
        .iter()
        .filter(|(code, since)| {
            if career.intl.job.as_ref().is_some_and(|j| &&j.nation == code) {
                return false;
            }
            let wait = 21 + (hash_str(&format!("intl-vacant-{code}-{since}")) % 36) as i64;
            let soon = career.intl.fixtures.iter().any(|f| f.result.is_none() && (&&f.home == code || &&f.away == code) && f.date >= today && today.days_until(f.date) <= 14);
            since.days_until(today) >= wait || soon
        })
        .map(|(c, _)| c.clone())
        .collect();
    if due.is_empty() {
        return;
    }
    let mut appointed = false;
    for code in due {
        career.intl.vacant.remove(&code);
        if play::coach(world, &code).is_some() {
            continue;
        }
        let Some(def) = data::nation(&code) else { continue };
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("intl-new-coach-{code}-{today}")));
        let id = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let coach = setup::new_coach(world, pack, &mut rng, id, today, def);
        let nation = nation_name(world, &code);
        let line = format!("{nation}: {} appointed head coach.", coach.person.full_name());
        career.intl.coach_news.push((today, line.clone()));
        if career.intl.rank_of(&code) <= 30 {
            career.news.push(today, Category::Manager, format!("{nation} appoint a new head coach"), line, "FA statement".into(), vec![], vec![], 2);
        }
        world.staff.push(coach);
        appointed = true;
    }
    if appointed {
        crate::attrs::fill_world(world);
        crate::database::fill_world(world);
    }
    if career.intl.coach_news.len() > 60 {
        let cut = career.intl.coach_news.len() - 60;
        career.intl.coach_news.drain(..cut);
    }
}

/// Open national posts, longest vacant first.
pub fn vacancies(career: &Career) -> Vec<(String, Date)> {
    let mut v: Vec<(String, Date)> = career.intl.vacant.iter().map(|(c, d)| (c.clone(), *d)).collect();
    v.sort_by_key(|x| x.1);
    v
}

/// Ranking for the page: each nation's FA standing wanted.
pub fn wanted_for(intl: &Intl, code: &str) -> u8 {
    wanted(intl.points(code))
}
