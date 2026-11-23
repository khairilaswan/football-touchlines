//! The second batch of club sections: match centre, development,
//! discipline, staff development, deal room, club business, analytics and
//! the world hub.

use fsw_core::career::extra::{clubhouse, deals, develop, discipline, matchday, staffroom, worldhub};
use fsw_core::career::{self, pages, Career, FixtureKind, Seat, Stop};
use fsw_core::model::{Id, Position, SquadRole, StaffRole, World};
use fsw_core::{generate, Pack};
use serde_json::json;

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn run_until(world: &mut World, c: &mut Career, pack: &Pack, stop: impl Fn(&Career) -> bool) {
    for _ in 0..600 {
        if stop(c) {
            return;
        }
        match career::advance_day(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Sacked | Stop::SeasonEnd { .. } => return,
            _ => {}
        }
    }
}

#[test]
fn all_sixteen_pages_open_for_every_club_seat() {
    for seat in [Seat::club(false, true), Seat::club(true, false), Seat::club(true, true), Seat { owner: false, manager: false, director: true, person: None }]
    {
        let pack = Pack::england();
        let mut world = generate(&pack, 21);
        let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
        let mut c = career::new_career(&mut world, club, seat).unwrap();
        run_until(&mut world, &mut c, &pack, |c| c.date.month == 9);
        let list = pages::list(&world, &c);
        assert!(list.len() >= 14, "{seat:?}: {}", list.len());
        for p in &list {
            let page = pages::view(&world, &c, p.key, &json!({})).unwrap_or_else(|e| panic!("{}: {e}", p.key));
            assert!(!page.tabs.is_empty());
            serde_json::to_string(&page).unwrap();
        }
    }
}

#[test]
fn team_talks_move_morale_once_per_match() {
    let (pack, mut world, mut c) = setup(22, 2);
    // To the first competitive match day.
    for _ in 0..200 {
        match career::advance_day(&mut world, &mut c, &pack) {
            Stop::MatchDay { fixture_id } if c.fixture(fixture_id).unwrap().kind != FixtureKind::Friendly => break,
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            _ => {}
        }
    }
    let before: i32 = world.squad(c.club_id).map(|p| i32::from(c.talk.mood(p.id))).sum();
    let text = matchday::talk(&world, &mut c, true, matchday::Tone::Encourage).unwrap();
    assert!(!text.is_empty());
    let after: i32 = world.squad(c.club_id).map(|p| i32::from(c.talk.mood(p.id))).sum();
    assert!(after > before, "encouragement lifts the squad");
    assert!(matchday::talk(&world, &mut c, true, matchday::Tone::Demand).is_err(), "one talk before a match");
    assert!(matchday::talk(&world, &mut c, false, matchday::Tone::Praise).is_err(), "nothing to talk about yet");
    matchday::speak(&world, &mut c, 2).unwrap();
    assert!(matchday::speak(&world, &mut c, 1).is_err());
    career::play_match(&mut world, &mut c, &pack, false).unwrap();
    assert!(c.extra.matchday.awaiting.is_some());
    matchday::talk(&world, &mut c, false, matchday::Tone::Calm).unwrap();
    assert!(c.extra.matchday.awaiting.is_none());
    assert_eq!(c.extra.matchday.log.len(), 2);
}

#[test]
fn a_player_learns_a_move() {
    let (pack, mut world, mut c) = setup(23, 1);
    let club = c.club_id;
    let p = world.squad(club).find(|p| p.position == Position::ST && p.traits.len() < 4).unwrap().clone();
    let mv = develop::TRAITS
        .into_iter()
        .find(|t| {
            !p.traits.contains(t)
                && matches!(
                    t,
                    fsw_core::model::PlayerTrait::PlacesShots | fsw_core::model::PlayerTrait::PowersShots | fsw_core::model::PlayerTrait::BeatsOffsideTrap
                )
        })
        .unwrap();
    let msg = develop::start(&world, &mut c, p.id, mv, false);
    if let Err(e) = &msg {
        assert!(e.contains("clashes"), "{e}");
        return;
    }
    assert!(develop::start(&world, &mut c, p.id, mv, false).is_err(), "one lesson at a time");
    // Make sure it sticks, then let the weeks pass.
    world.players.iter_mut().find(|x| x.id == p.id).unwrap().hidden.personality.professionalism = 100;
    let ends = c.extra.develop.lessons[0].ends;
    run_until(&mut world, &mut c, &pack, |c| c.date > ends);
    assert!(c.extra.develop.lessons.is_empty());
    assert_eq!(c.extra.develop.log.len(), 1);
    let learned = world.player(p.id).is_some_and(|x| x.traits.contains(&mv));
    assert_eq!(learned, c.extra.develop.log[0].1.contains("has learned"));
    // The youth team has been playing since September.
    if c.date.month >= 10 && world.squad(club).filter(|p| p.squad == SquadRole::Youth).count() >= 7 {
        assert!(!c.extra.develop.youth_matches.is_empty());
    }
}

#[test]
fn discipline_is_fair_or_it_costs_morale() {
    let (_pack, mut world, mut c) = setup(24, 1);
    let ids: Vec<Id> = world.squad(c.club_id).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).take(2).collect();
    discipline::sent_off(&mut world, &mut c, ids[0]);
    discipline::sent_off(&mut world, &mut c, ids[1]);
    assert_eq!(discipline::badge(&c), 2);
    let (a, b) = (c.extra.discipline.incidents[0].id, c.extra.discipline.incidents[1].id);
    let mood = c.talk.mood(ids[0]);
    let standard = c.extra.discipline.standard;
    let bal = world.club(c.club_id).unwrap().finances.balance;
    let wage = world.player(ids[0]).unwrap().contract.as_ref().unwrap().wage_weekly;
    // A week's wages is the fair fine for a red card.
    discipline::handle(&mut world, &mut c, a, 2).unwrap();
    assert!(c.talk.mood(ids[0]) >= mood - 1);
    assert!(c.extra.discipline.standard > standard);
    assert_eq!(world.club(c.club_id).unwrap().finances.balance, bal + wage);
    assert!(discipline::handle(&mut world, &mut c, a, 0).is_err());
    // Letting it go lowers standards.
    let standard = c.extra.discipline.standard;
    discipline::handle(&mut world, &mut c, b, 0).unwrap();
    assert!(c.extra.discipline.standard < standard);
    // With a code of conduct the next one is dealt with at once.
    discipline::set_code(&mut c, 0, Some(2)).unwrap();
    discipline::sent_off(&mut world, &mut c, ids[1]);
    assert_eq!(discipline::badge(&c), 0);
}

#[test]
fn coaches_take_badges_and_old_staff_retire() {
    let (pack, mut world, mut c) = setup(25, 1);
    let coach = world.club_staff(c.club_id).find(|s| matches!(s.role, StaffRole::Coach | StaffRole::AssistantManager)).unwrap().clone();
    world.staff.iter_mut().find(|s| s.id == coach.id).unwrap().profile.badge = fsw_core::model::Badge::None;
    world.staff.iter_mut().find(|s| s.id == coach.id).unwrap().attributes.determination = 100;
    staffroom::enrol(&mut world, &mut c, Some(coach.id)).unwrap();
    staffroom::enrol(&mut world, &mut c, None).unwrap();
    assert!(staffroom::enrol(&mut world, &mut c, None).is_err());
    let ends = c.extra.staffroom.courses.iter().map(|x| x.ends).max().unwrap();
    run_until(&mut world, &mut c, &pack, |c| c.date > ends);
    assert_eq!(c.extra.staffroom.own, fsw_core::model::Badge::National);
    assert!(c.extra.staffroom.courses.is_empty());
    assert_eq!(c.extra.staffroom.log.len(), 2);
    // Retired players can stay in the game.
    let before = world.staff.len();
    let old: Vec<Id> = world.players.iter().filter(|p| p.ability >= 55).map(|p| p.id).take(60).collect();
    for p in world.players.iter_mut().filter(|p| old.contains(&p.id)) {
        p.hidden.personality.professionalism = 90;
    }
    staffroom::players_retiring(&mut world, &mut c, &old);
    assert!(world.staff.len() > before);
    let ids: std::collections::BTreeSet<Id> = world.staff.iter().map(|s| s.id).collect();
    assert_eq!(ids.len(), world.staff.len(), "staff ids stay unique");
}

#[test]
fn the_deal_room_works() {
    let (pack, mut world, mut c) = setup(26, 2);
    let club = c.club_id;
    // A wanted list gets names on Monday.
    deals::add_need(&mut c, Position::ST, 30, 50_000_000).unwrap();
    run_until(&mut world, &mut c, &pack, |c| !c.extra.deals.needs[0].suggested.is_empty() || c.date.month >= 9);
    assert!(!c.extra.deals.needs[0].suggested.is_empty());
    // A trial ends with a report.
    let free = world.players.iter().find(|p| p.club_id.is_none()).map(|p| p.id);
    if let Some(id) = free {
        deals::trial(&world, &mut c, id).unwrap();
        assert!(deals::trial(&world, &mut c, id).is_err());
        let until = c.extra.deals.trials[0].until;
        run_until(&mut world, &mut c, &pack, |c| c.date > until);
        assert!(!c.extra.deals.trials[0].report.is_empty());
    }
    // A transfer request, accepted, lists the player.
    let p = world.squad(club).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    c.extra.deals.requests.push(deals::Request { player: p, date: c.date, reason: "Test".into(), answer: String::new(), answered: None });
    assert_eq!(deals::badge(&c), 1);
    deals::answer(&mut world, &mut c, p, "accept").unwrap();
    assert!(c.market.listed.contains(&p));
    assert_eq!(deals::badge(&c), 0);
    // A club option costs a rise.
    let q = world
        .squad(club)
        .find(|x| x.squad == SquadRole::Senior && x.contract.as_ref().is_some_and(|k| k.terms.clauses.club_option_years == 0) && c.talk.mood(x.id) >= -10)
        .unwrap()
        .clone();
    let wage = q.contract.as_ref().unwrap().wage_weekly;
    match deals::add_option(&mut world, &mut c, q.id) {
        Ok(_) => {
            let k = world.player(q.id).unwrap().contract.clone().unwrap();
            assert!(k.wage_weekly > wage && k.terms.clauses.club_option_years == 1);
        }
        Err(e) => assert!(e.contains("wage budget"), "{e}"),
    }
    // Offering round needs an open window; in one, it never errors for a fit player.
    if fsw_core::career::market::window_closes(c.date).is_some() {
        deals::offer_round(&mut world, &mut c, p).unwrap();
        assert!(deals::offer_round(&mut world, &mut c, p).is_err(), "not twice in a week");
    }
}

#[test]
fn club_business_budgets_naming_and_affiliates() {
    let pack = Pack::england();
    let mut world = generate(&pack, 27);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    career::advance_day(&mut world, &mut c, &pack);
    assert_eq!(c.extra.clubhouse.vision.len(), 3);
    // Budgets move both ways at the fixed rate.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.transfer_budget = 1_000_000;
    let f = world.club(club).unwrap().finances.clone();
    clubhouse::shift_budget(&mut world, &mut c, true, 500_000).unwrap();
    let g = world.club(club).unwrap().finances.clone();
    assert_eq!(g.transfer_budget, f.transfer_budget - 500_000);
    assert_eq!(g.wage_budget_weekly, f.wage_budget_weekly + 10_000);
    clubhouse::shift_budget(&mut world, &mut c, false, 10_000).unwrap();
    assert_eq!(world.club(club).unwrap().finances.transfer_budget, f.transfer_budget);
    assert!(clubhouse::shift_budget(&mut world, &mut c, true, 999_999_999_999).is_err());
    // Naming rights rename the ground and pay.
    let sid = world.club(club).unwrap().stadium_id;
    let old = world.stadium(sid).unwrap().name.clone();
    let bal = world.club(club).unwrap().finances.balance;
    clubhouse::sell_naming(&mut world, &mut c, 3).unwrap();
    assert_ne!(world.stadium(sid).unwrap().name, old);
    assert!(world.club(club).unwrap().finances.balance > bal);
    assert!(clubhouse::sell_naming(&mut world, &mut c, 3).is_err());
    // An affiliate takes a youngster on loan at once.
    let page = pages::view(&world, &c, "clubhouse", &json!({})).unwrap();
    assert_eq!(page.tabs.len(), 6, "the vision tab moved to the Club vision page");
    let other = world.clubs.iter().find(|x| x.nation == world.club(club).unwrap().nation && x.tier == 3).unwrap().id;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 5_000_000;
    clubhouse::link(&mut world, &mut c, other).unwrap();
    let kid = world.squad(club).find(|p| world.age(&p.person) <= 21 && p.loan.is_none()).unwrap().id;
    clubhouse::send(&mut world, &mut c, kid, other).unwrap();
    let k = world.player(kid).unwrap();
    assert_eq!(k.club_id, Some(other));
    assert_eq!(k.loan.as_ref().unwrap().parent_id, club);
    assert!(k.loan.as_ref().unwrap().clauses.recall_from.is_some());
    // The owner's own club is never bought from under him.
    assert!(c.extra.clubhouse.takeover.is_none());
}

#[test]
fn internationals_award_caps_and_holidays_pass_the_days() {
    let (pack, mut world, mut c) = setup(28, 1);
    let caps: u32 = world.players.iter().map(|p| u32::from(p.caps)).sum();
    let first = worldhub::next_break(&c).unwrap();
    let msg = worldhub::holiday(&mut world, &mut c, &pack, 90).unwrap();
    assert!(msg.contains("It is"));
    assert!(c.date > first, "{} {}", c.date, first);
    // National teams play real matches now; the old one-day weeks stop.
    assert!(c.intl.ready);
    assert!(c.extra.worldhub.breaks.is_empty());
    assert!(c.intl.fixtures.iter().any(|f| f.result.is_some()));
    assert!(world.players.iter().map(|p| u32::from(p.caps)).sum::<u32>() > caps);
    // The team played while the manager was away.
    assert!(c.season.fixtures.iter().any(|f| f.kind == FixtureKind::League && f.result.is_some() && (f.home == c.club_id || f.away == c.club_id)));
    // Search finds a player by part of his name.
    let name = world.squad(c.club_id).next().unwrap().person.last_name.clone();
    let page = pages::view(&world, &c, "world", &json!({ "q": name })).unwrap();
    let text = serde_json::to_string(&page).unwrap();
    assert!(text.contains(&name));
    // Monthly awards have been made.
    assert!(!c.extra.analytics.awards.is_empty());
    let cmp = pages::view(&world, &c, "analytics", &json!({ "a": world.squad(c.club_id).next().unwrap().id, "b": world.squad(c.club_id).nth(1).unwrap().id }))
        .unwrap();
    assert!(serde_json::to_string(&cmp).unwrap().contains("\"kind\":\"compare\""));
}
