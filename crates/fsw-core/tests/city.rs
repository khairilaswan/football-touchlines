//! The city: one per place, errands that cost time and money, and what they change.

use std::collections::BTreeSet;

use fsw_core::career::agenda::{self, Place};
use fsw_core::career::city::{self, Errand, HomeKind, Model, Table, Venue};
use fsw_core::career::news::{Category, NewsItem, Rumour, RumourStatus};
use fsw_core::career::{self, wallet, Career, Seat};
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::talk::{relations, Who};
use fsw_core::{generate, Pack};

/// A manager in town at lunchtime with half a million to spend.
fn start() -> (World, Career) {
    let mut world = generate(&Pack::england(), 7);
    let club = world.clubs[0].id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.wallet = Some(wallet::Wallet::open(5_000_000, c.date, c.date));
    lunch(&world, &mut c);
    (world, c)
}

fn lunch(world: &World, c: &mut Career) {
    if agenda::place(c) != Place::Town {
        agenda::go(world, c, Place::Town).unwrap();
    }
    c.agenda.now.as_mut().unwrap().minute = 12 * 60;
}

fn tomorrow(world: &World, c: &mut Career, days: i64) {
    c.date = c.date.add_days(days);
    lunch(world, c);
}

fn money(c: &Career) -> i64 {
    wallet::current(c).savings
}

fn a_player(world: &World, c: &Career) -> Id {
    world.squad(c.club_id).find(|p| p.squad == SquadRole::Senior && fsw_core::talk::whereabouts::can_summon(world, c, Who::Player(p.id)).is_ok()).unwrap().id
}

#[test]
fn clubs_of_one_place_share_one_city() {
    let (world, c) = start();
    let towns: Vec<_> = world.clubs.iter().map(|x| city::of_club(&world, x.id).unwrap()).collect();
    for (club, town) in world.clubs.iter().zip(&towns) {
        assert!(town.name.chars().any(char::is_alphabetic), "{} has no town", club.name);
        assert!(town.population_k > 0 && town.size <= 100);
        for other in world.clubs.iter().filter(|o| o.town == club.town && o.nation == club.nation) {
            assert_eq!(city::of_club(&world, other.id).unwrap(), city::Town { region: other.region.clone(), ..town.clone() });
        }
    }
    let v = city::view(&world, &c).unwrap();
    assert_eq!(v.venues.len(), Venue::ALL.len());
    assert_eq!(v.seed, city::view(&world, &c).unwrap().seed);
    let names: BTreeSet<_> = v.venues.iter().map(|x| x.name).collect();
    assert_eq!(names.len(), Venue::ALL.len());
}

#[test]
fn every_offer_that_is_not_blocked_works() {
    let (world, c) = start();
    let v = city::view(&world, &c).unwrap();
    let mut done = 0;
    for venue in &v.venues {
        assert!(venue.open, "{} is open at noon", venue.title);
        for offer in venue.offers.iter().filter(|o| o.blocked.is_none()) {
            let pick = offer.choices.first().unwrap_or_else(|| panic!("{} has nothing to pick", offer.title));
            let (mut w, mut k) = (world.clone(), c.clone());
            let (before, minute) = (money(&k), agenda::minute(&k));
            let said = city::run(&mut w, &mut k, pick.errand).unwrap_or_else(|e| panic!("{}: {e}", offer.title));
            assert!(!said.is_empty() && !said.contains("  "), "{said}");
            assert_eq!(money(&k), before - offer.price, "{} costs what it says", offer.title);
            assert!(agenda::minute(&k) >= minute + offer.minutes, "{} takes its time", offer.title);
            done += 1;
        }
    }
    assert!(done >= 17, "only {done} offers were open");
}

#[test]
fn an_errand_needs_the_place_the_hour_and_the_money() {
    let (mut world, mut c) = start();
    let buy = Errand::BuyCar { model: Model::Dart };

    c.agenda.now.as_mut().unwrap().minute = 20 * 60;
    assert!(city::run(&mut world, &mut c, buy).unwrap_err().contains("closed"));

    tomorrow(&world, &mut c, 1);
    agenda::go(&world, &mut c, Place::Home).unwrap();
    assert!(city::run(&mut world, &mut c, buy).unwrap_err().contains("into town"));
    assert!(!city::view(&world, &c).unwrap().here);

    lunch(&world, &mut c);
    c.wallet = Some(wallet::Wallet::open(100, c.date, c.date));
    assert!(city::run(&mut world, &mut c, buy).is_err());
    assert_eq!((money(&c), agenda::minute(&c), c.city.car.clone()), (100, 12 * 60, None), "nothing happened");
}

#[test]
fn a_meal_helps_less_each_time() {
    let (mut world, mut c) = start();
    let player = a_player(&world, &c);
    let who = Who::Player(player);
    let dinner = Errand::Meal { table: Table::FineDining, who };
    let mut gain = Vec::new();
    for _ in 0..4 {
        let (mood, trust) = (c.talk.mood(player), relations::get(&world, &c, who, Who::User).trust);
        city::run(&mut world, &mut c, dinner).unwrap();
        gain.push((c.talk.mood(player) - mood, relations::get(&world, &c, who, Who::User).trust - trust));
        lunch(&world, &mut c);
        assert!(city::run(&mut world, &mut c, dinner).is_err(), "once a day");
        tomorrow(&world, &mut c, 1);
    }
    assert!(gain[0].0 > 0 && gain[0].1 > 0, "{gain:?}");
    assert!(gain.windows(2).all(|g| g[1].0 <= g[0].0 && g[1].1 <= g[0].1), "{gain:?}");
    assert!(gain[3].0 * 2 <= gain[0].0, "{gain:?}");
}

#[test]
fn an_own_home_and_car_change_the_way_to_work() {
    let (mut world, mut c) = start();
    let way = |w: &World, c: &Career, from, to| city::trip(w, c, from, to);
    assert_eq!(way(&world, &c, Place::Home, Place::Stadium), agenda::local_minutes(Place::Home, Place::Stadium));

    city::run(&mut world, &mut c, Errand::Rent { home: HomeKind::Terrace }).unwrap();
    assert_eq!(way(&world, &c, Place::Home, Place::Stadium), 10);
    assert_eq!(way(&world, &c, Place::Stadium, Place::Home), 10);
    assert_eq!(agenda::route(&world, &c, None, Place::Home).0, 15);
    city::run(&mut world, &mut c, Errand::BuyCar { model: Model::Tourer }).unwrap();
    assert_eq!(agenda::route(&world, &c, None, Place::Home).0, 10);
    assert_eq!(way(&world, &c, Place::Office, Place::Stadium), 5, "a walk stays a walk");
    assert!(city::run(&mut world, &mut c, Errand::BuyCar { model: Model::Gt }).is_err(), "one car");

    // The lease ends on its own.
    let ends = c.city.homes[0].lease_ends.unwrap();
    c.date = ends.add_days(-14);
    city::daily(&world, &mut c);
    assert!(c.inbox.iter().any(|m| m.subject == "Your lease ends soon"));
    c.date = ends;
    city::daily(&world, &mut c);
    assert_eq!(c.city.homes.len(), 1, "the last day still counts");
    c.date = ends.add_days(1);
    city::daily(&world, &mut c);
    assert!(c.city.homes.is_empty());
    assert_eq!(way(&world, &c, Place::Home, Place::Stadium), agenda::local_minutes(Place::Home, Place::Stadium) - 5);
}

#[test]
fn a_bought_home_makes_news_and_so_does_the_sale() {
    let (mut world, mut c) = start();
    let mood = c.kickfeed.fan_mood;
    let before = money(&c);
    city::run(&mut world, &mut c, Errand::Buy { home: HomeKind::Detached }).unwrap();
    let paid = before - money(&c);
    assert!(paid > 0 && c.kickfeed.fan_mood > mood);
    assert!(city::run(&mut world, &mut c, Errand::Buy { home: HomeKind::Villa }).is_err(), "one home here");

    tomorrow(&world, &mut c, 1);
    city::run(&mut world, &mut c, Errand::Leave { home: 0 }).unwrap();
    assert_eq!(money(&c), before - paid + paid * 97 / 100);
    assert_eq!(c.kickfeed.fan_mood, mood);
    let stories = |word: &str| c.news.items.iter().filter(|i| i.category == Category::Press && i.body.contains(word)).count();
    assert_eq!((stories("has bought a home"), stories("has sold a home")), (1, 1));
}

#[test]
fn a_new_signing_is_helped_once() {
    let (mut world, mut c) = start();
    let player = a_player(&world, &c);
    c.dynamics.joined.insert(player, c.date.add_days(-400));
    assert!(city::run(&mut world, &mut c, Errand::HostFamily { player }).is_err(), "not new any more");
    c.dynamics.joined.insert(player, c.date.add_days(-10));
    for errand in [Errand::HostFamily { player }, Errand::FindHouse { player }] {
        let mood = c.talk.mood(player);
        city::run(&mut world, &mut c, errand).unwrap();
        assert!(c.talk.mood(player) > mood);
        assert!(city::run(&mut world, &mut c, errand).is_err(), "only once");
    }
}

#[test]
fn a_round_does_not_win_over_angry_fans() {
    let (mut world, mut c) = start();
    c.kickfeed.fan_mood = 0;
    city::run(&mut world, &mut c, Errand::Listen).unwrap();
    assert_eq!(c.kickfeed.fan_mood, 0, "listening changes nothing");
    city::run(&mut world, &mut c, Errand::Round).unwrap();
    assert!((1..12).contains(&c.kickfeed.fan_mood), "less than a win");

    c.date = c.date.add_days(200);
    lunch(&world, &mut c);
    c.kickfeed.fan_mood = -60;
    city::run(&mut world, &mut c, Errand::Round).unwrap();
    assert_eq!(c.kickfeed.fan_mood, -60);
}

#[test]
fn only_a_bad_injury_is_visited_in_hospital() {
    let (mut world, mut c) = start();
    let player = a_player(&world, &c);
    let visit = Errand::Bedside { player };
    let on_offer = |w: &World, c: &Career| {
        let v = city::view(w, c).unwrap();
        v.venues.iter().find(|v| v.venue == Venue::Hospital).unwrap().offers.iter().any(|o| o.choices.iter().any(|x| x.errand == visit))
    };
    for (days, bad) in [(0, false), (6, false), (60, true)] {
        c.players.entry(player).or_default().injury_days = days;
        assert_eq!(on_offer(&world, &c), bad, "{days} days");
    }
    let (mood, trust) = (c.talk.mood(player), relations::get(&world, &c, Who::Player(player), Who::User).trust);
    let said = city::run(&mut world, &mut c, visit).unwrap();
    assert!(said.contains("60 more days"), "{said}");
    assert!(c.talk.mood(player) > mood && relations::get(&world, &c, Who::Player(player), Who::User).trust > trust);
    assert_eq!(c.players[&player].injury_days, 60, "company heals nothing");
    assert!(city::run(&mut world, &mut c, visit).is_err(), "once a day");
}

#[test]
fn the_childrens_ward_pleases_the_fans_less_each_time() {
    let (mut world, mut c) = start();
    c.kickfeed.fan_mood = 0;
    let mut gain = Vec::new();
    for _ in 0..3 {
        let mood = c.kickfeed.fan_mood;
        city::run(&mut world, &mut c, Errand::ChildrensWard).unwrap();
        gain.push(c.kickfeed.fan_mood - mood);
        tomorrow(&world, &mut c, 1);
    }
    assert!(gain[0] > 0 && gain[2] < gain[0], "{gain:?}");
    let stories = c.news.items.iter().filter(|i| i.category == Category::Press && i.body.contains("children")).count();
    assert_eq!(stories, 1, "only the first visit is news");
}

#[test]
fn golf_is_for_the_owner_and_the_staff() {
    let (mut world, mut c) = start();
    let owner = Who::Owner(world.club(c.club_id).unwrap().owner_id);
    let trust = |w: &World, c: &Career| relations::get(w, c, owner, Who::User).trust;
    // A day at the weekend without a match.
    let free = (0..60).find(|_| {
        tomorrow(&world, &mut c, 1);
        c.date.weekday() >= 5 && city::run(&mut world.clone(), &mut c.clone(), Errand::Golf { who: owner }).is_ok()
    });
    assert!(free.is_some(), "the owner never plays");
    let before = trust(&world, &c);
    city::run(&mut world, &mut c, Errand::Golf { who: owner }).unwrap();
    assert!(trust(&world, &c) > before);
    c.date = c.date.add_days(7);
    lunch(&world, &mut c);
    assert!(city::run(&mut world, &mut c, Errand::Golf { who: owner }).unwrap_err().contains("two weeks"));
    let player = a_player(&world, &c);
    assert!(city::run(&mut world, &mut c, Errand::Golf { who: Who::Player(player) }).is_err());
}

#[test]
fn the_clubhouse_knows_who_is_in_trouble() {
    let (mut world, mut c) = start();
    c.extra.jobs.openings.clear();
    for s in c.clubs.values_mut() {
        s.board_confidence = 60.0;
    }
    assert!(city::run(&mut world.clone(), &mut c.clone(), Errand::Clubhouse).unwrap().contains("No manager around here"));
    let mine = world.club(c.club_id).unwrap().competition_id;
    let shaky = world.clubs.iter().find(|x| x.competition_id == mine && x.id != c.club_id).unwrap();
    let name = shaky.name.clone();
    c.clubs.get_mut(&shaky.id).unwrap().board_confidence = 15.0;
    let said = city::run(&mut world, &mut c, Errand::Clubhouse).unwrap();
    assert!(said.contains(&format!("The board of {name} is losing patience")), "{said}");
}

#[test]
fn an_agent_who_trusts_you_tells_the_truth_about_a_rumour() {
    let (mut world, mut c) = start();
    let (player, agent) = world.squad(c.club_id).find_map(|p| Some((p.id, p.agent_id?))).unwrap();
    let who = Who::Agent(agent);
    let to = world.clubs[1].id;
    let rumour = Rumour {
        player_id: player,
        from: Some(c.club_id),
        to,
        status: RumourStatus::Open,
        true_story: false,
        reliability: 50,
        settled: None,
        outcome: String::new(),
    };
    let date = c.date;
    c.news.items.push(NewsItem {
        id: 9_999,
        date,
        category: Category::Rumour,
        headline: "Talk".into(),
        body: String::new(),
        source: "The paper".into(),
        clubs: vec![c.club_id],
        players: vec![player],
        importance: 1,
        rumour: Some(rumour),
        read: false,
    });
    world.agents.iter_mut().find(|a| a.id == agent).unwrap().personality.honesty = 10;
    let mut cold = c.clone();
    relations::adjust(&mut cold, who, Who::User, -25, 0, 0);
    assert!(city::run(&mut world, &mut cold, Errand::Lounge { who }).unwrap().contains("gives nothing away"));
    for _ in 0..3 {
        relations::adjust(&mut c, who, Who::User, 25, 0, 0);
    }
    assert!(city::run(&mut world, &mut c, Errand::Lounge { who }).unwrap().contains("Somebody made that up"));
}

#[test]
fn saves_from_before_the_city_still_open() {
    let (mut world, mut c) = start();
    city::run(&mut world, &mut c, Errand::BuyCar { model: Model::Dart }).unwrap();
    let mut save = serde_json::to_value(&c).unwrap();
    let back: Career = serde_json::from_value(save.clone()).unwrap();
    assert_eq!(back.city, c.city);
    save.as_object_mut().unwrap().remove("city");
    let old: Career = serde_json::from_value(save).unwrap();
    assert_eq!(old.city, city::CityLife::default());
    assert_eq!(city::view(&world, &old).unwrap().venues.iter().filter(|v| v.venue == Venue::Pub).count(), 1);
}
