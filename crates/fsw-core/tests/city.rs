//! The city: one per place, errands that cost time and money, and what they change.

use std::collections::{BTreeMap, BTreeSet};

use fsw_core::career::agenda::{self, Place};
use fsw_core::career::city::home::{self, HomeLook, Piece, RoomLook};
use fsw_core::career::city::{self, around, Errand, HomeKind, Model, Table, Venue};
use fsw_core::career::news::{Category, NewsItem, Rumour, RumourStatus};
use fsw_core::career::{self, wallet, Career, Seat, SeasonRecord};
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::talk::chat::{self, Kind, Opening};
use fsw_core::talk::comms::{Method, Subject};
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
    let v = city::view(&world, &c, None).unwrap();
    assert_eq!(v.venues.len(), Venue::ALL.len());
    assert_eq!(v.seed, city::view(&world, &c, None).unwrap().seed);
    let names: BTreeSet<_> = v.venues.iter().map(|x| x.name).collect();
    assert_eq!(names.len(), Venue::ALL.len());
}

#[test]
fn every_offer_that_is_not_blocked_works() {
    let (world, c) = start();
    let v = city::view(&world, &c, None).unwrap();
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
    assert!(!city::view(&world, &c, None).unwrap().here);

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
        let v = city::view(w, c, None).unwrap();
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
    assert_eq!(city::view(&world, &old, None).unwrap().venues.iter().filter(|v| v.venue == Venue::Pub).count(), 1);
}

// ------------------------------------------------------------ people from other clubs

/// A manager in the town with the most clubs, or in one that has a single club.
fn start_in(crowded: bool) -> (World, Career) {
    let mut world = generate(&Pack::england(), 7);
    let mut towns: BTreeMap<String, Vec<Id>> = BTreeMap::new();
    for c in world.clubs.iter().filter(|c| !c.is_reserve_team()) {
        towns.entry(city::of_club(&world, c.id).unwrap().key).or_default().push(c.id);
    }
    let club = if crowded { towns.values().max_by_key(|c| c.len()) } else { towns.values().find(|c| c.len() == 1) }.unwrap()[0];
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.wallet = Some(wallet::Wallet::open(5_000_000, c.date, c.date));
    lunch(&world, &mut c);
    (world, c)
}

fn club_of(world: &World, c: &Career, who: Who) -> Id {
    fsw_core::talk::club_of(world, c, who).unwrap()
}

/// Moves to the next day and hour at which `wanted` is out in town.
fn wait_for(world: &World, c: &mut Career, wanted: impl Fn(&around::Out) -> bool) -> around::Out {
    let town = city::town_now(world, c).unwrap();
    for _ in 0..200 {
        tomorrow(world, c, 1);
        if let Some(o) = around::on(world, c, &town, c.date).into_iter().find(&wanted) {
            c.agenda.now.as_mut().unwrap().minute = o.from + 5;
            return o;
        }
    }
    panic!("nobody like that came in 200 days");
}

#[test]
fn people_of_the_other_clubs_go_out_but_not_before_a_match() {
    let (world, mut c) = start_in(true);
    let town = city::town_now(&world, &c).unwrap();
    let (mut evenings, mut quiet) = (0, 0);
    for _ in 0..56 {
        tomorrow(&world, &mut c, 1);
        let today = around::on(&world, &c, &town, c.date);
        assert_eq!(today, around::on(&world, &c, &town, c.date), "the same all day");
        for o in &today {
            let (opens, closes) = o.venue.hours();
            assert!(o.from >= opens && o.until <= closes, "{o:?} is there after hours");
            assert_ne!(o.club, c.club_id);
            assert!(!around::playing(&c, c.date, c.date).contains(&o.club), "{o:?} has a match");
            let early_night = around::playing(&c, c.date.add_days(1), c.date.add_days(1)).contains(&o.club);
            assert!(o.from < 18 * 60 || !early_night || matches!(o.who, Who::Owner(_)), "{o:?} plays tomorrow");
        }
        let night = around::at(&world, &c, &town, 20 * 60).len();
        evenings += night;
        quiet += usize::from(night == 0);
    }
    assert!((56 * 2..56 * 9).contains(&evenings), "{evenings} people in 56 evenings");
    assert!(quiet < 12, "{quiet} empty evenings");
}

#[test]
fn a_habit_that_somebody_tells_is_true() {
    let (mut world, mut c) = start_in(true);
    let out = wait_for(&world, &mut c, |o| o.habit.is_some());
    let (day, venue) = out.habit.unwrap();
    relations::adjust(&mut c, out.who, Who::User, 12, 0, 0);
    let hello = Errand::Hello { venue: out.venue, who: out.who };
    let before = relations::get(&world, &c, out.who, Who::User).trust;
    let said = city::run(&mut world, &mut c, hello).unwrap();
    assert!(said.contains("You will find me at"), "{said}");
    assert!(relations::get(&world, &c, out.who, Who::User).trust > before);
    assert!(city::run(&mut world, &mut c, hello).is_err(), "once a day");

    let town = city::town_now(&world, &c).unwrap();
    let seen = (0..8 * 7)
        .filter(|d| {
            let date = c.date.add_days(*d);
            date.weekday() == day && around::on(&world, &c, &town, date).iter().any(|o| o.who == out.who && o.venue == venue && o.from >= 18 * 60)
        })
        .count();
    assert!(seen >= 3, "seen {seen} times in eight weeks");
}

#[test]
fn a_town_with_one_club_has_guests_when_their_clubs_do_not_play() {
    let (world, mut c) = start_in(false);
    let town = city::town_now(&world, &c).unwrap();
    let mut days = 0;
    for _ in 0..120 {
        tomorrow(&world, &mut c, 1);
        let today = around::on(&world, &c, &town, c.date);
        for o in &today {
            assert_ne!(city::of_club(&world, o.club).unwrap().key, town.key);
            assert!(!around::playing(&c, c.date.add_days(-2), c.date.add_days(2)).contains(&o.club), "{o:?} should be at work");
        }
        days += usize::from(!today.is_empty());
    }
    assert!(days >= 5, "guests on {days} of 120 days");
}

#[test]
fn a_stranger_keeps_quiet_and_a_friend_comes_when_asked() {
    let (mut world, mut c) = start_in(true);
    let out = wait_for(&world, &mut c, |o| matches!(o.who, Who::Staff(_)) && o.habit.is_some());
    let (who, club) = (out.who, out.club);
    c.agenda.now.as_mut().unwrap().minute = 12 * 60;
    let name = fsw_core::talk::name(&world, &c, who);
    let coffee = Errand::Meal { table: Table::Coffee, who };
    if around::at(&world, &c, &city::town_now(&world, &c).unwrap(), 12 * 60).iter().all(|o| o.who != who) {
        assert!(city::run(&mut world, &mut c, coffee).unwrap_err().contains("not in town"));
    }
    relations::adjust(&mut c, who, Who::User, 25, 0, 0);
    relations::adjust(&mut c, who, Who::User, 15, 0, 0);
    assert_eq!(city::friends(&world, &c), vec![(who, club)]);
    let v = city::view(&world, &c, None).unwrap();
    assert_eq!(v.friends, vec![name.clone()]);
    let day = (0..10).find(|_| {
        tomorrow(&world, &mut c, 1);
        !around::playing(&c, c.date, c.date).contains(&club) && !agenda::people_at(&world, &c, Place::Town).contains(&who)
    });
    assert!(day.is_some());
    let said = city::run(&mut world, &mut c, coffee).unwrap();
    assert!(said.starts_with(&format!("{name} comes into town")) && said.contains("This stays between us"), "{said}");
    assert!(agenda::people_at(&world, &c, Place::Town).contains(&who), "still there");
    assert!(agenda::face_to_face(&world, &c, who));
}

#[test]
fn a_trip_opens_another_town() {
    let (mut world, mut c) = start_in(false);
    let mine = city::town_now(&world, &c).unwrap();
    let rows = city::towns(&world, &c).unwrap();
    assert!(rows[0].home && rows[0].here && rows[0].club == c.club_id);
    assert!(rows.windows(2).skip(1).all(|r| r[0].minutes <= r[1].minutes));
    let clubs: usize = rows.iter().map(|r| r.clubs.len()).sum();
    assert_eq!(clubs, world.clubs.iter().filter(|x| !x.is_reserve_team()).count(), "every club is in one town");

    let there = rows.iter().find(|r| r.minutes > 60 && r.clubs.len() > 1).unwrap();
    let seen = city::view(&world, &c, Some(there.club)).unwrap();
    assert!(!seen.here && !seen.home && seen.away.is_some() && seen.minutes == there.minutes);
    assert!(seen.venues.iter().all(|v| v.people.is_empty()), "nobody can see that far");

    c.agenda.now.as_mut().unwrap().minute = 9 * 60;
    agenda::visit_town(&world, &mut c, there.club).unwrap();
    assert_eq!((agenda::place(&c), agenda::minute(&c)), (Place::Town, 9 * 60 + there.minutes));
    c.agenda.now.as_mut().unwrap().minute = 13 * 60;
    let v = city::view(&world, &c, None).unwrap();
    assert!(v.here && !v.home && v.away.is_none() && v.name == there.name);
    let place = agenda::view(&world, &mut c);
    assert!(place.places.iter().any(|p| p.place == Place::Town && p.here_town));
    let player = a_player(&world, &c);
    assert!(!agenda::people_at(&world, &c, Place::Town).contains(&Who::Player(player)));
    assert!(fsw_core::talk::whereabouts::summon(&world, &mut c, Who::Player(player), Place::Town).is_err());
    assert!(agenda::summon_candidates(&world, &c).is_empty());

    // What only makes sense at home is not on offer, and what is on offer works.
    for errand in [Errand::Round, Errand::ChildrensWard, Errand::Buy { home: HomeKind::Villa }] {
        assert!(city::run(&mut world, &mut c, errand).unwrap_err().contains("do not live in"));
    }
    for offer in v.venues.iter().flat_map(|v| &v.offers).filter(|o| o.blocked.is_none()) {
        city::run(&mut world.clone(), &mut c.clone(), offer.choices[0].errand).unwrap_or_else(|e| panic!("{}: {e}", offer.title));
    }
    let said = city::run(&mut world, &mut c, Errand::Listen).unwrap();
    assert!(said.contains(&there.clubs[0]), "{said}");

    c.agenda.now.as_mut().unwrap().minute = 13 * 60;
    let club = c.club_id;
    agenda::visit_town(&world, &mut c, club).unwrap();
    assert!(agenda::away(&c).is_none() && agenda::place(&c) == Place::Town);
    assert_eq!(city::town_now(&world, &c).unwrap(), mine);
    c.agenda.now.as_mut().unwrap().minute = 22 * 60;
    assert!(agenda::visit_town(&world, &mut c, there.club).is_err(), "too late to set off");
}

#[test]
fn small_talk_is_safe_and_a_hint_is_a_gamble() {
    let (mut world, mut c) = start_in(true);
    let (mut leaks, mut quiet) = (0, 0);
    for _ in 0..25 {
        let out = wait_for(&world, &mut c, |o| matches!(o.who, Who::Player(_)));
        let Who::Player(player) = out.who else { unreachable!() };
        let bound = c.date.add_days(700);
        world.players.iter_mut().find(|p| p.id == player).unwrap().contract.as_mut().unwrap().expires = bound;
        relations::adjust(&mut c, out.who, Who::User, 15, 0, 0); // a rival might not sit down with you
        c.talk.club_fee_adj.clear();
        c.inbox.clear();
        let warned = |c: &Career| c.inbox.iter().any(|m| m.subject == "Tapping-up warning");

        // A chat about nothing never gets anybody into trouble.
        let mut k = c.clone();
        let opening = Opening { method: Method::FaceToFace, subject: Subject::General, urgent: true, ..Opening::default() };
        let id = chat::start_with(&world, &mut k, Kind::Player { player }, opening).unwrap();
        chat::apply(&world, &mut k, id, "How do you like the city?", None, None).unwrap();
        assert!(!warned(&k) && k.talk.fee_adj(player) == 0);
        chat::apply(&world, &mut k, id, "Would you ever join us?", None, None).unwrap();
        let by_talk = warned(&k);

        // The errand follows the same rule on the same day.
        let mut k = c.clone();
        k.agenda.now.as_mut().unwrap().minute = out.from + 5;
        let said = city::run(&mut world, &mut k, Errand::Hint { player }).unwrap();
        assert_eq!(warned(&k), by_talk, "{said}");
        assert_eq!(k.talk.fee_adj(player) > 0, by_talk);
        assert!(k.talk.interest_boost(player) > 0);
        assert!(city::run(&mut world, &mut k, Errand::Hint { player }).unwrap_err().contains("two weeks"));
        if by_talk {
            leaks += 1;
        } else {
            quiet += 1;
        }

        // Nobody can complain when the contract is about to end.
        let soon = c.date.add_days(100);
        world.players.iter_mut().find(|p| p.id == player).unwrap().contract.as_mut().unwrap().expires = soon;
        city::run(&mut world, &mut c, Errand::Hint { player }).unwrap();
        assert!(!warned(&c));
        c.city.visits.clear();
    }
    assert!(leaks > 0 && quiet > leaks, "{leaks} leaks, {quiet} without");
}

#[test]
fn a_friend_says_when_they_are_in_town() {
    let (world, mut c) = start_in(false);
    let own = c.club_id;
    let town = city::town_now(&world, &c).unwrap();
    let friends: Vec<Who> = world
        .staff
        .iter()
        .filter(|s| s.role == fsw_core::model::StaffRole::Manager && s.club_id.is_some_and(|x| x != own))
        .take(40)
        .map(|s| Who::Staff(s.id))
        .collect();
    for who in &friends {
        relations::adjust(&mut c, *who, Who::User, 25, 0, 0);
        relations::adjust(&mut c, *who, Who::User, 25, 0, 0);
    }
    let told = (0..120).any(|_| {
        tomorrow(&world, &mut c, 1);
        city::daily(&world, &mut c);
        c.inbox.iter().any(|m| m.subject == "In town for a few days")
    });
    assert!(told);
    let guest = around::arriving(&world, &c, &town).into_iter().find(|w| friends.contains(w)).unwrap();
    assert!(around::on(&world, &c, &town, c.date).iter().all(|o| o.who != guest || club_of(&world, &c, o.who) != own));
}

fn a_look(kind: &str) -> HomeLook {
    HomeLook {
        rooms: vec![RoomLook { room: "living".into(), paint: 3, floor: 1, feature: 2, curtain: 4 }],
        kitchen: [2, 1],
        pieces: vec![Piece { id: 1, kind: kind.into(), x: -1.25, z: 2.5, turn: 3, tint: 5, tone: 2 }],
    }
}

#[test]
fn a_home_keeps_its_look_until_the_player_moves_out() {
    let (mut world, mut c) = start();
    let first = home::view(&world, &c).unwrap();
    assert_eq!((first.kind, first.look), (None, None), "the club's flat, as it was on the first day");

    let untouched = (c.wallet.clone(), c.kickfeed.fan_mood, agenda::minute(&c));
    assert_eq!(home::decorate(&world, &mut c, Some(a_look("sofa"))).unwrap().look, Some(a_look("sofa")));
    assert_eq!((c.wallet.clone(), c.kickfeed.fan_mood, agenda::minute(&c)), untouched, "free, and without an effect");

    // A home of their own has another look. The flat is as they left it when they come back.
    city::run(&mut world, &mut c, Errand::Rent { home: HomeKind::Terrace }).unwrap();
    let rented = home::view(&world, &c).unwrap();
    assert_eq!((rented.kind, rented.look), (Some(HomeKind::Terrace), None));
    assert!(rented.held.starts_with("Rented until"), "{}", rented.held);
    home::decorate(&world, &mut c, Some(a_look("bed"))).unwrap();
    tomorrow(&world, &mut c, 1);
    c.city.homes[0].lease_ends = Some(c.date.add_days(10));
    city::run(&mut world, &mut c, Errand::Rent { home: HomeKind::Terrace }).unwrap();
    assert_eq!(home::view(&world, &c).unwrap().look, Some(a_look("bed")), "a renewal moves no furniture");

    let saved: Career = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(saved.city, c.city);
    c.city.homes.clear();
    assert_eq!(home::view(&world, &c).unwrap().look, Some(a_look("sofa")));
    assert_eq!(home::decorate(&world, &mut c, None).unwrap().look, None);
}

#[test]
fn a_home_takes_only_what_fits() {
    let (world, mut c) = start();
    let mut far = a_look("sofa");
    far.pieces[0].x = 300.0;
    let mut lost = a_look("sofa");
    lost.pieces[0].z = f32::NAN;
    let mut full = a_look("sofa");
    full.pieces = vec![full.pieces[0].clone(); 500];
    for look in [far, lost, full, a_look("<b>"), a_look("")] {
        assert!(home::decorate(&world, &mut c, Some(look)).is_err());
    }
    assert_eq!(c.city.flat, None);
}

#[test]
fn a_home_shows_what_the_player_has_won() {
    let (world, mut c) = start();
    assert!(home::view(&world, &c).unwrap().cups.is_empty());
    let (comp, rival) = (world.competitions[0].id, world.clubs[1].id);
    let season = |year, user_club, winner| SeasonRecord { user_club, champions: vec![(comp, winner)], ..a_season(year) };
    // At another club, when somebody else won, and in a save that does not say which club it was.
    c.history = vec![season(2026, rival, rival), season(2027, c.club_id, rival), season(2028, 0, c.club_id)];
    let cups = home::view(&world, &c).unwrap().cups;
    assert_eq!(cups.iter().map(|x| x.year).collect::<Vec<_>>(), [2026, 2028]);
    assert_eq!(cups[0].name, world.competition(comp).unwrap().name);
}

fn a_season(year: i32) -> SeasonRecord {
    let record = serde_json::json!({
        "year": year, "champions": [], "cup_winners": [], "promoted": [], "relegated": [], "user_competition": 0, "user_position": 1
    });
    serde_json::from_value(record).unwrap()
}
