//! Phase 4 gate: every role plays a full season, with scripted decisions,
//! and ends it with a season review of its win conditions.

use fsw_core::career::market::{self, Stage};
use fsw_core::career::roles::{agent, footballer, journalist, staff, PersonSeat, StaffJob, TrainingFocus};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, World};
use fsw_core::{generate, Pack};

fn setup() -> (Pack, World, Id) {
    let pack = Pack::england();
    let world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    (pack, world, club)
}

/// Plays one season, calling `act` at every stop. Returns the number of stops.
fn season(world: &mut World, c: &mut Career, pack: &Pack, mut act: impl FnMut(&mut World, &mut Career)) -> usize {
    let year = c.season.year;
    let mut stops = 0;
    act(world, c);
    loop {
        stops += 1;
        assert!(stops < 800, "season never ended");
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                act(world, c);
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Week { .. } => act(world, c),
            Stop::IntlMatchDay { .. } => {}
            Stop::SeasonEnd { year: y } => {
                assert_eq!(y, year);
                break;
            }
            Stop::Sacked => panic!("sacked in the {:?} seat", c.seat.title()),
        }
    }
    let review = c.role.seasons.last().expect("a season review for the seat");
    assert_eq!(review.year, year);
    assert!(!review.lines.is_empty());
    assert!(c.inbox.iter().any(|m| m.from == "Season review"));
    stops
}

fn line(c: &Career, key: &str) -> String {
    c.role.seasons.last().unwrap().lines.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("no line {key}"))
}

/// Deals waiting for the user's answer on personal terms (the buying club
/// has made its offer; talks still going on are not counted).
fn waiting(c: &Career) -> Vec<u32> {
    c.market.deals.iter().filter(|d| d.stage == Stage::PersonalTerms && d.terms.is_none() && d.ai_next.is_none() && d.open()).map(|d| d.id).collect()
}

#[test]
fn director_of_football_plays_a_season() {
    let (pack, mut world, club) = setup();
    let seat = Seat { owner: false, manager: false, director: true, person: None };
    let mut c = career::new_career(&mut world, club, seat).unwrap();
    assert!(world.club_staff(club).any(|s| s.role == fsw_core::model::StaffRole::Manager), "the AI manager stays");
    season(&mut world, &mut c, &pack, |_, _| {});
    assert!(line(&c, "Squad value").starts_with('£'));
    assert!(line(&c, "Wages to revenue").ends_with('%'));
}

fn staff_career(job: StaffJob) -> (Pack, World, Career) {
    let (pack, mut world, club) = setup();
    let id = fsw_core::career::roles::staff_for(&world, club, job).expect("club has the job");
    let c = career::new_career(&mut world, club, Seat::person(PersonSeat::Staff { id, job })).unwrap();
    (pack, world, c)
}

#[test]
fn coach_plays_a_season() {
    let (pack, mut world, mut c) = staff_career(StaffJob::Coach);
    c.role.staff.training = TrainingFocus::Attacking;
    season(&mut world, &mut c, &pack, |_, c| {
        // Lighter weeks around the busy winter.
        c.role.staff.training = if c.date.month == 12 { TrainingFocus::Fitness } else { TrainingFocus::Attacking };
    });
    assert!(line(&c, "Training gains").parse::<u32>().unwrap() > 20);
}

#[test]
fn scout_plays_a_season() {
    let (pack, mut world, mut c) = staff_career(StaffJob::Scout);
    let mut recommended = 0;
    season(&mut world, &mut c, &pack, |w, c| {
        let next = c.role.staff.finds.iter().filter(|f| !f.recommended).max_by_key(|f| f.potential).map(|f| f.player_id);
        if let Some(p) = next {
            if staff::recommend(w, c, p).is_ok() {
                recommended += 1;
            }
        }
    });
    assert!(line(&c, "Players found").parse::<u32>().unwrap() > 20);
    assert!(recommended > 3);
}

#[test]
fn physio_plays_a_season() {
    let (pack, mut world, mut c) = staff_career(StaffJob::Physio);
    let mut plans = 0;
    season(&mut world, &mut c, &pack, |w, c| {
        let new: Vec<Id> = c.role.staff.plans.keys().copied().collect();
        for (i, p) in new.into_iter().enumerate() {
            let plan = if i % 2 == 0 { staff::RecoveryPlan::Aggressive } else { staff::RecoveryPlan::Cautious };
            if let Ok(msg) = staff::set_plan(w, c, p, plan) {
                if msg != "No change." {
                    plans += 1;
                }
            }
        }
    });
    assert!(plans > 0, "some injuries got a plan");
    line(&c, "Days saved");
}

#[test]
fn analyst_plays_a_season() {
    let (pack, mut world, mut c) = staff_career(StaffJob::Analyst);
    season(&mut world, &mut c, &pack, |w, c| {
        if let Some(r) = staff::report(w, c) {
            let focus = if r.style.iter().any(|s| s.contains("press")) {
                staff::AnalysisFocus::TheirPress
            } else if r.style.iter().any(|s| s.contains("high")) {
                staff::AnalysisFocus::TheirDefence
            } else {
                staff::AnalysisFocus::TheirAttack
            };
            staff::set_focus(c, focus).unwrap();
        }
    });
    assert!(line(&c, "Matches analysed").parse::<u32>().unwrap() >= 40);
}

#[test]
fn footballer_plays_a_season() {
    let (pack, mut world, club) = setup();
    let today = world.meta.current_date.unwrap_or(world.meta.start_date);
    let me = world.squad(club).filter(|p| p.person.birth_date.age_on(today) <= 25).max_by_key(|p| (p.ability, p.id)).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::person(PersonSeat::Footballer { id: me })).unwrap();
    c.role.footballer.training = TrainingFocus::Physical;
    c.role.footballer.lifestyle = footballer::Lifestyle::Professional;
    let mut asked = 0;
    season(&mut world, &mut c, &pack, |w, c| {
        if footballer::ask_boss(w, c, me, if asked % 2 == 0 { footballer::BossAsk::Minutes } else { footballer::BossAsk::Commit }).is_ok() {
            asked += 1;
        }
        for d in waiting(c) {
            market::answer_terms(w, c, d, false, None).unwrap();
        }
    });
    assert!(asked > 5);
    assert!(line(&c, "Appearances").parse::<u32>().unwrap() > 10, "a first-choice player plays");
    assert!(c.role.footballer.earnings > 0);
    assert!(world.player(me).is_some(), "the user's footballer is never retired by the game");
}

#[test]
fn agent_plays_a_season() {
    let (pack, mut world, club) = setup();
    let me = world.agents.iter().max_by_key(|a| (world.players.iter().filter(|p| p.agent_id == Some(a.id)).count(), a.id)).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::person(PersonSeat::Agent { id: me })).unwrap();
    let start = agent::clients(&world, me).len();
    assert!(start > 0);
    let mut weeks = 0;
    let mut pitched = 0;
    season(&mut world, &mut c, &pack, |w, c| {
        weeks += 1;
        if let Some(p) = agent::prospects(w, c, me).first().copied() {
            let _ = agent::approach(w, c, me, p);
        }
        // Pitch a client without a club, or a weaker one, to a club a tier up.
        let clients = agent::clients(w, me);
        if let Some(&p) = clients.get(weeks % clients.len().max(1)) {
            let tier = w.player(p).and_then(|p| p.club_id).and_then(|c| w.club(c)).map(|c| c.tier).unwrap_or(4);
            let to = w.clubs.iter().filter(|x| x.tier + 1 == tier || (tier == 1 && x.tier == 1)).map(|x| x.id).nth(weeks % 7);
            if let Some(to) = to {
                if agent::pitch(w, c, me, p, to).is_ok() {
                    pitched += 1;
                }
            }
        }
        for d in waiting(c) {
            let ask = c.market.deals.iter().find(|x| x.id == d).and_then(|x| x.demand.as_ref()).map(|t| t.wage_weekly * 11 / 10);
            market::answer_terms(w, c, d, true, ask).unwrap();
        }
    });
    assert!(weeks >= 45, "the agent stops every week ({weeks})");
    assert!(c.role.agent.commission > 0);
    assert!(c.role.agent.signed > 0, "signed new clients");
    let _ = pitched;
    line(&c, "Client satisfaction");
}

#[test]
fn journalist_plays_a_season() {
    let (pack, mut world, club) = setup();
    let me = world.journalists.iter().max_by_key(|j| (j.contacts, j.id)).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::person(PersonSeat::Journalist { id: me })).unwrap();
    let mut n = 0;
    season(&mut world, &mut c, &pack, |w, c| {
        n += 1;
        let squad: Vec<Id> = w.squad(c.club_id).map(|p| p.id).collect();
        if let Some(&p) = squad.get(n % squad.len()) {
            let _ = journalist::interview(w, c, me, p);
        }
        // Publish only what two sources (or the subject himself) told us.
        let tip = c.role.journalist.notebook.iter().find(|t| !t.used && t.sources >= 2).map(|t| t.id);
        if let Some(t) = tip {
            let _ = journalist::publish(w, c, me, Some(t), None);
        }
    });
    assert!(c.role.journalist.readership > 0);
    // Stories depend on which transfer talks and listings the season
    // throws up; with national teams in the world this seed gives four.
    assert!(c.role.journalist.stories.len() >= 4, "{} stories", c.role.journalist.stories.len());
    line(&c, "Credibility");
}
