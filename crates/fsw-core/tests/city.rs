//! The city: one per place, errands that cost time and money, and what they change.

use std::collections::{BTreeMap, BTreeSet};

use fsw_core::career::agenda::{self, Place, Status, Step};
use fsw_core::career::city::home::{self, HomeLook, Piece, RoomLook};
use fsw_core::career::city::office;
use fsw_core::career::city::plans::{self, Ask, Reply};
use fsw_core::career::city::{self, around, dining, Errand, HomeKind, Model, Table, Venue};
use fsw_core::career::news::{Category, NewsItem, Rumour, RumourStatus};
use fsw_core::career::{self, wallet, Career, SeasonRecord, Seat};
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::talk::chat::{self, Kind, Opening};
use fsw_core::talk::comms::{Method, Subject};
use fsw_core::talk::{relations, SummonOverride, Who};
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

fn trust(world: &World, c: &Career, who: Who) -> i8 {
    relations::get(world, c, who, Who::User).trust
}

/// Somebody has come into town to spend time with the player.
fn with_me(world: &World, c: &mut Career, who: Who) {
    let town = Some(city::town_now(world, c).unwrap().key);
    c.talk.summons.insert(who.key(), SummonOverride { date: c.date, place: Place::Town, until: agenda::DAY_END, doing: "Here".into(), town });
}

fn a_coach(world: &World, c: &Career) -> Who {
    Who::Staff(world.club_staff(c.club_id).find(|s| s.role == fsw_core::model::StaffRole::Coach).unwrap().id)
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
    let town = city::town_now(&world, &c).unwrap();
    let names: BTreeSet<_> = Venue::ALL.iter().map(|x| town.venue_name(*x, c.date, 0)).collect();
    assert_eq!(names.len(), Venue::ALL.len());
}

#[test]
fn every_offer_that_is_not_blocked_works() {
    let (world, mut c) = start();
    let friend = Who::Player(a_player(&world, &c));
    with_me(&world, &mut c, friend);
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
    assert!(done >= 20, "only {done} offers were open");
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
        with_me(&world, &mut c, who);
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
    let golf = |w: &World, c: &Career| plans::form(w, c, owner, Some(Venue::GolfClub), None, false).unwrap();
    assert!((0..5).any(|_| {
        tomorrow(&world, &mut c, 7);
        golf(&world, &c).days.iter().any(|d| d.why.is_none())
    }));
    with_me(&world, &mut c, owner);
    let before = trust(&world, &c, owner);
    city::run(&mut world, &mut c, Errand::Golf { who: owner }).unwrap();
    assert!(trust(&world, &c, owner) > before);
    assert!(golf(&world, &c).days.iter().all(|d| d.why.is_some()), "not again within two weeks");
    let player = Who::Player(a_player(&world, &c));
    with_me(&world, &mut c, player);
    assert!(city::run(&mut world, &mut c, Errand::Golf { who: player }).is_err());
    let places = plans::form(&world, &c, player, Some(Venue::GolfClub), None, false).unwrap();
    assert!(places.venue == Venue::Restaurant && places.venues.iter().all(|v| v.venue != Venue::GolfClub));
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
    with_me(&world, &mut c, who);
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
    let life = save["city"].as_object_mut().unwrap();
    life.remove("plans");
    life.remove("inside");
    save["agenda"]["entries"].as_array_mut().unwrap().iter_mut().for_each(|e| {
        e.as_object_mut().unwrap().remove("meet");
    });
    let before_plans: Career = serde_json::from_value(save.clone()).unwrap();
    assert!(before_plans.city.car.is_some() && before_plans.city.plans == plans::Plans::default());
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

/// Walks into the place where somebody is.
fn go_to(world: &mut World, c: &mut Career, out: &around::Out) -> String {
    city::run(world, c, Errand::GoIn { venue: out.venue, house: Some(out.house) }).unwrap()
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
    go_to(&mut world, &mut c, &out);
    relations::adjust(&mut c, out.who, Who::User, 12, 0, 0);
    let hello = Errand::Hello { venue: out.venue, who: out.who };
    let before = relations::get(&world, &c, out.who, Who::User).trust;
    let said = city::run(&mut world, &mut c, hello).unwrap();
    assert!(said.contains("when I get out at all"), "{said}");
    assert!(relations::get(&world, &c, out.who, Who::User).trust > before);
    assert!(city::run(&mut world, &mut c, hello).is_err(), "once a day");

    let town = city::town_now(&world, &c).unwrap();
    let seen = (0..20 * 7)
        .filter(|d| {
            let date = c.date.add_days(*d);
            date.weekday() == day && around::on(&world, &c, &town, date).iter().any(|o| o.who == out.who && o.venue == venue && o.from >= 18 * 60)
        })
        .count();
    assert!((3..16).contains(&seen), "seen {seen} times in twenty weeks: a habit, not a timetable");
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
fn nobody_sees_from_outside_who_is_in() {
    let (mut world, mut c) = start_in(true);
    let out = wait_for(&world, &mut c, |o| matches!(o.who, Who::Staff(_)) && o.venue == Venue::Restaurant && o.from >= 18 * 60);
    let name = fsw_core::talk::name(&world, &c, out.who);
    let v = city::view(&world, &c, None).unwrap();
    assert!(v.venues.iter().all(|v| v.people.is_empty() && v.name.is_none()));
    assert!(!serde_json::to_string(&v).unwrap().contains(&name), "the page gives nobody away");
    assert!(agenda::people_at(&world, &c, Place::Town).is_empty());
    assert!(!agenda::face_to_face(&world, &c, out.who));

    let hello = Errand::Hello { venue: out.venue, who: out.who };
    assert!(city::run(&mut world, &mut c, hello).unwrap_err().contains("not here"));
    let said = go_to(&mut world, &mut c, &out);
    assert!(said.contains(&name), "{said}");
    let v = city::view(&world, &c, None).unwrap();
    let place = v.venues.iter().find(|v| v.venue == Venue::Restaurant).unwrap();
    assert!(place.name.is_some_and(|n| said.contains(n)) && place.people.iter().any(|p| p.who == out.who));
    assert_eq!(place.people.iter().find(|p| p.who == out.who).unwrap().hello, Some(hello));
    let dinner = Errand::Meal { table: Table::Dinner, who: out.who };
    assert!(place.offers.iter().all(|o| o.choices.iter().all(|c| c.errand != dinner)));
    assert!(city::run(&mut world, &mut c, dinner).unwrap_err().contains("invite them for another day"), "a chance meeting is short");
    city::run(&mut world, &mut c, hello).unwrap();
    assert!(plans::contacts(&world, &c, "").iter().any(|x| x.who == out.who && x.group == "People you have met"));

    // The next restaurant is another one.
    if let Some(next) = place.enter {
        let said = city::run(&mut world, &mut c, next).unwrap();
        assert!(!said.contains(&name), "{said}");
        assert!(!agenda::people_at(&world, &c, Place::Town).contains(&out.who));
    }
}

#[test]
fn a_quiet_evening_is_normal_and_still_an_evening() {
    let (mut world, mut c) = start_in(true);
    let (mut quiet, mut full) = (0, 0);
    for _ in 0..40 {
        tomorrow(&world, &mut c, 1);
        c.agenda.now.as_mut().unwrap().minute = 19 * 60 + 30;
        let said = city::run(&mut world, &mut c, Errand::GoIn { venue: Venue::Restaurant, house: None }).unwrap();
        let empty = agenda::people_at(&world, &c, Place::Town).is_empty();
        assert_eq!(empty, said.contains("Nobody you know is in tonight."), "{said}");
        if empty {
            quiet += 1;
        } else {
            full += 1;
        }
    }
    assert!(quiet >= 16 && full >= 5, "{quiet} quiet evenings, {full} with somebody");
    let (before, minute) = (money(&c), agenda::minute(&c));
    let said = city::run(&mut world, &mut c, Errand::Alone { venue: Venue::Restaurant }).unwrap();
    assert!(said.contains("table for one") && money(&c) < before && agenda::minute(&c) == minute + 60, "{said}");
    assert!(city::run(&mut world, &mut c, Errand::Alone { venue: Venue::Restaurant }).is_err(), "one dinner a day");
}

// ------------------------------------------------------------ appointments

/// Asks on one day after another until there is a yes for a time from tomorrow on.
fn arrange(world: &World, c: &mut Career, who: Who, venue: Venue) -> agenda::Entry {
    for _ in 0..60 {
        tomorrow(world, c, 1);
        let Ok(form) = plans::form(world, c, who, Some(venue), None, true) else { continue };
        let free = form.days.iter().skip(1).find_map(|d| Some((d.date, d.times.iter().rfind(|t| t.why.is_none())?.minute)));
        let Some((date, minute)) = free else { continue };
        if plans::ask(world, c, Ask { who, venue, club: None, date, minute }).is_ok_and(|a| a.reply == Reply::Yes) {
            return c.agenda.entries.iter().rfind(|e| e.kind == agenda::Kind::Appointment).unwrap().clone();
        }
        c.city.plans.invitations.clear();
    }
    panic!("no yes in 60 days");
}

fn entry(c: &Career, id: u32) -> &agenda::Entry {
    c.agenda.entries.iter().find(|e| e.id == id).unwrap()
}

/// The morning of an appointment, at home.
fn morning_of(world: &World, c: &mut Career, e: &agenda::Entry) {
    agenda::go(world, c, Place::Home).unwrap();
    c.date = e.date;
    c.agenda.now = None;
}

#[test]
fn an_appointment_goes_in_the_diary_and_continue_leads_to_it() {
    let (mut world, mut c) = start();
    let who = a_coach(&world, &c);
    let e = arrange(&world, &mut c, who, Venue::Hotel);
    assert_eq!((e.status, e.invitees.as_slice(), e.meet.unwrap().venue), (Status::Planned, &[who][..], Venue::Hotel));
    let page = city::view(&world, &c, None).unwrap();
    assert!(page.plans.len() == 1 && page.plans[0].entry == e.id && !page.plans[0].today, "{:?}", page.plans);
    let again = Ask { who, venue: Venue::Hotel, club: None, date: e.date, minute: Some(12 * 60) };
    assert!(plans::ask(&world, &mut c, again).is_err(), "once a day is enough");

    morning_of(&world, &mut c, &e);
    let pack = Pack::england();
    for _ in 0..40 {
        if entry(&c, e.id).reached {
            break;
        }
        agenda::next(&mut world, &mut c, &pack);
    }
    assert!(entry(&c, e.id).reached && c.date == e.date, "Continue went past it: {:?}", entry(&c, e.id));
    assert!(agenda::minute(&c) >= e.start() && agenda::face_to_face(&world, &c, who));
    let page = city::view(&world, &c, None).unwrap();
    assert!(page.plans[0].together && page.venues.iter().any(|v| v.venue == Venue::Hotel && v.name.is_some() && v.people.iter().any(|p| p.who == who)));

    let (before, step) = (trust(&world, &c, who), agenda::next(&mut world, &mut c, &pack));
    assert!(matches!(&step, Step::Event { entry: Some(id), .. } if *id == e.id), "{step:?}");
    assert_eq!(entry(&c, e.id).status, Status::Done);
    assert!(trust(&world, &c, who) > before);
}

#[test]
fn the_player_can_go_early_and_choose_what_to_do() {
    let (mut world, mut c) = start();
    let who = a_coach(&world, &c);
    let e = arrange(&world, &mut c, who, Venue::Restaurant);
    morning_of(&world, &mut c, &e);
    agenda::go(&world, &mut c, Place::Town).unwrap();
    c.agenda.now.as_mut().unwrap().minute = e.start() - 60;
    c.agenda.entries.retain(|o| o.id == e.id || o.date != e.date);
    let go = city::view(&world, &c, None).unwrap().plans[0].go.expect("they can go now");
    let said = city::run(&mut world, &mut c, go).unwrap();
    assert!(said.contains("is waiting for you at") && agenda::minute(&c) >= e.start(), "{said}");
    let v = city::view(&world, &c, None).unwrap();
    let place = v.venues.iter().find(|v| v.venue == Venue::Restaurant).unwrap();
    let meal = place.offers.iter().find(|o| o.title.starts_with("Coffee with")).unwrap();
    assert_eq!(meal.choices.len(), 1, "the guest and nobody else");
    city::run(&mut world, &mut c, meal.choices[0].errand).unwrap();
    assert_eq!(entry(&c, e.id).status, Status::Done);
}

#[test]
fn who_waits_in_vain_remembers_it_and_a_call_in_time_is_free() {
    let (mut world, mut c) = start();
    let who = a_coach(&world, &c);
    let e = arrange(&world, &mut c, who, Venue::Hotel);

    let mut k = c.clone();
    let before = trust(&world, &k, who);
    agenda::cancel(&world, &mut k, e.id).unwrap();
    assert_eq!((trust(&world, &k, who), entry(&k, e.id).status), (before, Status::Cancelled));
    let mut k = c.clone();
    morning_of(&world, &mut k, &e);
    agenda::cancel(&world, &mut k, e.id).unwrap();
    assert_eq!(trust(&world, &k, who), before - 2, "on the day itself it costs a little");

    morning_of(&world, &mut c, &e);
    agenda::go(&world, &mut c, Place::Office).unwrap();
    c.agenda.now.as_mut().unwrap().minute = agenda::DAY_END - 5;
    let pack = Pack::england();
    for _ in 0..20 {
        if entry(&c, e.id).status != Status::Planned {
            break;
        }
        agenda::next(&mut world, &mut c, &pack);
    }
    assert_eq!(entry(&c, e.id).status, Status::Missed);
    assert_eq!(trust(&world, &c, who), before - 6);
    assert!(c.inbox.iter().any(|m| m.subject == "Where were you?"));
}

#[test]
fn a_match_comes_before_a_dinner() {
    let (world, mut c) = start();
    let who = Who::Player(a_player(&world, &c));
    let e = arrange(&world, &mut c, who, Venue::Restaurant);
    let club = c.club_id;
    city::daily(&world, &mut c);
    assert_eq!(entry(&c, e.id).status, Status::Planned);
    let f = c.season.fixtures.iter_mut().find(|f| f.date > e.date && (f.home == club || f.away == club)).unwrap();
    f.date = e.date;
    let before = trust(&world, &c, who);
    city::daily(&world, &mut c);
    assert_eq!((entry(&c, e.id).status, trust(&world, &c, who)), (Status::Cancelled, before));
    assert!(c.inbox.iter().any(|m| m.subject == "I have to call it off"));
    let form = plans::form(&world, &c, who, Some(Venue::Restaurant), None, true).unwrap();
    assert!(form.days.iter().find(|d| d.date == e.date).unwrap().times.iter().all(|t| t.why.is_some()));
}

#[test]
fn a_stranger_needs_a_reason_to_come() {
    let (world, mut c) = start_in(true);
    let manager = |x: Id| world.club_staff(x).find(|s| s.role == fsw_core::model::StaffRole::Manager).map(|s| Who::Staff(s.id));
    let others: Vec<(Id, Who)> =
        world.clubs.iter().filter(|x| x.id != c.club_id && !x.is_reserve_team()).filter_map(|x| Some((x.id, manager(x.id)?))).collect();
    let yes = |c: &Career, introduced: bool| {
        others
            .iter()
            .take(60)
            .filter(|(club, who)| {
                let mut k = c.clone();
                if introduced {
                    let friend = Who::Owner(world.club(*club).unwrap().owner_id);
                    relations::adjust(&mut k, friend, Who::User, 25, 0, 0);
                    relations::adjust(&mut k, friend, Who::User, 25, 0, 0);
                }
                let form = plans::form(&world, &k, *who, None, None, false).unwrap();
                let Some((d, t)) = form.days.iter().find_map(|d| Some((d, d.times.iter().find(|t| t.why.is_none())?))) else { return false };
                let ask = Ask { who: *who, venue: form.venue, club: form.club, date: d.date, minute: t.minute };
                let said = plans::ask(&world, &mut k, ask).unwrap();
                if said.reply == Reply::No {
                    assert!(plans::ask(&world, &mut k, ask).is_err(), "no means no for a while");
                }
                said.reply != Reply::No
            })
            .count()
    };
    let (alone, introduced) = (yes(&c, false), yes(&c, true));
    assert!(alone <= 12 && introduced >= alone + 10, "{alone} of 60 come for a stranger, {introduced} after an introduction");

    // A friend nearly always comes.
    let (_, friend) = others[0];
    relations::adjust(&mut c, friend, Who::User, 25, 0, 0);
    relations::adjust(&mut c, friend, Who::User, 25, 0, 0);
    let form = plans::form(&world, &c, friend, None, None, false).unwrap();
    assert!(form.chance >= 2 && form.reasons.iter().any(|r| r == "You are friends."), "{form:?}");
    let found = plans::contacts(&world, &c, &world.club(others[1].0).unwrap().name);
    assert!(found.iter().any(|x| x.who == others[1].1), "anybody in football can be found by their club");
}

#[test]
fn people_ask_the_player_out_now_and_then() {
    let (world, mut c) = start();
    let (mut asked, mut held) = (0, 0);
    for _ in 0..140 {
        tomorrow(&world, &mut c, 1);
        let before = c.city.plans.next_id;
        city::daily(&world, &mut c);
        if c.city.plans.next_id == before {
            continue;
        }
        asked += 1;
        let page = city::view(&world, &c, None).unwrap();
        let i = &page.invitations[0];
        assert!(c.inbox.iter().any(|m| m.subject == "Shall we meet?" && m.from == i.name));
        let yes = asked % 2 == 0;
        plans::answer(&world, &mut c, i.id, yes).unwrap();
        held += usize::from(yes);
        assert!(plans::answer(&world, &mut c, i.id, yes).is_err(), "answered");
    }
    assert!((6..=24).contains(&asked), "{asked} invitations in 20 weeks");
    assert_eq!(c.agenda.entries.iter().filter(|e| e.kind == agenda::Kind::Appointment).count(), held);
}

// ------------------------------------------------------------ tips and the press

#[test]
fn a_tip_is_about_a_real_evening_and_ends_with_the_day() {
    let (world, mut c) = start_in(true);
    let town = city::town_now(&world, &c).unwrap();
    let (mut days, mut old) = (vec![], 0);
    for day in 0..140 {
        tomorrow(&world, &mut c, 1);
        c.agenda.now.as_mut().unwrap().minute = 8 * 60;
        city::daily(&world, &mut c);
        let today: Vec<_> = c.city.plans.tips.iter().filter(|t| t.date == c.date).cloned().collect();
        assert_eq!(city::view(&world, &c, None).unwrap().tips.len(), today.len(), "yesterday's news is gone");
        for t in today {
            let out = around::on(&world, &c, &town, c.date).into_iter().find(|o| o.who == t.who && o.venue == t.venue && o.from == t.from).unwrap();
            assert_eq!(out.house, t.house);
            assert_eq!(out.until < t.until, t.stale, "old news: they leave early");
            old += usize::from(t.stale);
            days.push(day);
        }
    }
    let most = days.iter().map(|d| days.iter().filter(|x| (*d..*d + 7).contains(*x)).count()).max().unwrap();
    assert!(most <= 2 && (15..=40).contains(&days.len()), "{} tips in 20 weeks, {most} in one", days.len());
    assert!(old > 0 && old * 2 < days.len(), "{old} of {} were old news", days.len());
}

#[test]
fn a_tip_leads_to_the_right_door() {
    let (mut world, mut c) = start_in(true);
    let evening = (0..200).find_map(|_| {
        tomorrow(&world, &mut c, 1);
        c.agenda.now.as_mut().unwrap().minute = 8 * 60;
        city::daily(&world, &mut c);
        c.city.plans.tips.iter().find(|t| t.date == c.date && !t.stale).cloned()
    });
    let tip = evening.unwrap();
    let name = fsw_core::talk::name(&world, &c, tip.who);
    assert!(c.inbox.iter().any(|m| m.subject == "Somebody is in town" && m.body.contains(&name)));
    let go = Errand::GoIn { venue: tip.venue, house: None };
    c.agenda.now.as_mut().unwrap().minute = tip.from + 5;
    let mut k = c.clone();
    let said = city::run(&mut world, &mut k, go).unwrap();
    assert!(said.contains(&format!("You see {name}")) || said.contains(&name), "{said}");
    assert!(agenda::people_at(&world, &k, Place::Town).contains(&tip.who));

    // The same tip as old news.
    c.city.plans.tips.iter_mut().filter(|t| t.date == tip.date).for_each(|t| t.stale = true);
    c.agenda.now.as_mut().unwrap().minute = tip.from + 40;
    let said = city::run(&mut world, &mut c, go).unwrap();
    assert!(said.contains(&format!("{name} left a little while ago")), "{said}");
    assert!(city::view(&world, &c, None).unwrap().tips.is_empty(), "looked into");
}

#[test]
fn a_story_depends_on_the_reporter_and_never_comes_from_a_hotel() {
    let (mut world, mut c) = start();
    let guest = Who::Player(world.players.iter().find(|p| p.squad == SquadRole::Senior && p.club_id.is_some_and(|x| x != c.club_id)).unwrap().id);
    let name = fsw_core::talk::name(&world, &c, guest);
    let mut stories = |loud: u8, quiet: u8, errand: Errand| {
        world.journalists.iter_mut().for_each(|j| (j.sensationalism, j.discretion) = (loud, quiet));
        let mut n = 0;
        for _ in 0..40 {
            tomorrow(&world, &mut c, 1);
            with_me(&world, &mut c, guest);
            c.city.visits.clear();
            c.news.items.clear();
            city::run(&mut world, &mut c, errand).unwrap();
            n += c.news.items.iter().filter(|i| i.category == Category::Press && i.body.contains("was seen at") && i.body.contains(&name)).count();
        }
        n
    };
    let coffee = Errand::Meal { table: Table::Coffee, who: guest };
    let (loud, quiet) = (stories(100, 1, coffee), stories(1, 100, coffee));
    assert!((4..=24).contains(&loud) && quiet == 0, "{loud} stories from a loud pack, {quiet} from a discreet one");
    assert!(stories(100, 1, Errand::Drink { who: guest }) > 0);
    assert_eq!(stories(100, 1, Errand::Lounge { who: guest }), 0);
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
    let guest = Who::Staff(world.staff.iter().find(|s| s.club_id == Some(there.club)).unwrap().id);
    assert_eq!(plans::form(&world, &c, guest, None, None, false).unwrap().club, Some(there.club), "easier in their own town");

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
        with_me(&world, &mut c, out.who);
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
    let first = home::view(&world, &c, None).unwrap();
    assert_eq!((first.kind, first.look), (None, None), "the club's flat, as it was on the first day");

    let untouched = (c.wallet.clone(), c.kickfeed.fan_mood, agenda::minute(&c));
    assert_eq!(home::decorate(&world, &mut c, Some(a_look("sofa"))).unwrap().look, Some(a_look("sofa")));
    assert_eq!((c.wallet.clone(), c.kickfeed.fan_mood, agenda::minute(&c)), untouched, "free, and without an effect");

    // A home of their own has another look. The flat is as they left it when they come back.
    city::run(&mut world, &mut c, Errand::Rent { home: HomeKind::Terrace }).unwrap();
    let rented = home::view(&world, &c, None).unwrap();
    assert_eq!((rented.kind, rented.look), (Some(HomeKind::Terrace), None));
    assert!(rented.held.starts_with("Rented until"), "{}", rented.held);
    home::decorate(&world, &mut c, Some(a_look("bed"))).unwrap();
    tomorrow(&world, &mut c, 1);
    c.city.homes[0].lease_ends = Some(c.date.add_days(10));
    city::run(&mut world, &mut c, Errand::Rent { home: HomeKind::Terrace }).unwrap();
    assert_eq!(home::view(&world, &c, None).unwrap().look, Some(a_look("bed")), "a renewal moves no furniture");

    let saved: Career = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(saved.city, c.city);
    c.city.homes.clear();
    assert_eq!(home::view(&world, &c, None).unwrap().look, Some(a_look("sofa")));
    assert_eq!(home::decorate(&world, &mut c, None).unwrap().look, None);
}

#[test]
fn a_home_on_offer_is_the_one_that_the_player_gets() {
    let (mut world, mut c) = start();
    c.wallet = Some(wallet::Wallet::open(50_000_000, c.date, c.date));
    let way = |w: &World, c: &Career| [Place::Town, Place::Stadium, Place::TrainingGround].map(|to| city::trip(w, c, Place::Home, to));
    assert_eq!(city::view(&world, &c, None).unwrap().commute, way(&world, &c), "the club's flat");

    // What they have done to a house that they rent is still there when they buy it.
    city::run(&mut world, &mut c, Errand::Rent { home: HomeKind::Terrace }).unwrap();
    home::decorate(&world, &mut c, Some(a_look("bed"))).unwrap();
    let agent = city::view(&world, &c, None).unwrap().venues.into_iter().find(|v| v.venue == Venue::EstateAgent).unwrap();
    for kind in HomeKind::ALL {
        let listed = agent.offers.iter().filter_map(|o| o.home).find(|h| h.kind == kind).unwrap();
        let seen = home::view(&world, &c, Some(kind)).unwrap();
        assert_eq!(seen.held.starts_with("Rented until"), kind == HomeKind::Terrace, "{}", seen.held);

        let mut k = c.clone();
        city::run(&mut world, &mut k, Errand::Buy { home: kind }).unwrap();
        let got = home::view(&world, &k, None).unwrap();
        assert_eq!((seen.kind, seen.title, seen.look), (got.kind, got.title, got.look));
        assert_eq!((listed.commute, listed.commute), (way(&world, &k), city::view(&world, &k, None).unwrap().commute));
    }
}

#[test]
fn the_dealer_says_which_car_an_offer_is_about() {
    let (mut world, mut c) = start();
    c.wallet = Some(wallet::Wallet::open(1_000_000, c.date, c.date));
    let cars = |w: &World, c: &Career| -> Vec<(String, Option<Model>)> {
        let dealer = city::view(w, c, None).unwrap().venues.into_iter().find(|v| v.venue == Venue::CarDealer).unwrap();
        dealer.offers.into_iter().map(|o| (o.title, o.car)).collect()
    };
    let listed: Vec<_> = Model::ALL.map(|m| (m.title().to_string(), Some(m))).into();
    assert_eq!(cars(&world, &c), listed);

    city::run(&mut world, &mut c, Errand::BuyCar { model: Model::Dart }).unwrap();
    let sell = ("Sell your Merrow Dart".to_string(), Some(Model::Dart));
    assert_eq!(cars(&world, &c), [vec![sell], listed].concat());
    // The page finds the model of a car by this name.
    assert_eq!(serde_json::to_value(Model::ALL).unwrap(), serde_json::json!(["dart", "tourer", "regent", "gt"]));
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
    assert!(home::view(&world, &c, None).unwrap().cups.is_empty());
    let (comp, rival) = (world.competitions[0].id, world.clubs[1].id);
    let season = |year, user_club, winner| SeasonRecord { user_club, champions: vec![(comp, winner)], ..a_season(year) };
    // At another club, when somebody else won, and in a save that does not say which club it was.
    c.history = vec![season(2026, rival, rival), season(2027, c.club_id, rival), season(2028, 0, c.club_id)];
    let cups = home::view(&world, &c, None).unwrap().cups;
    assert_eq!(cups.iter().map(|x| x.year).collect::<Vec<_>>(), [2026, 2028]);
    assert_eq!(cups[0].name, world.competition(comp).unwrap().name);
}

#[test]
fn an_office_grows_with_the_club_and_keeps_its_look() {
    let (world, mut c) = start();
    fsw_core::career::facilities::ensure(&world, &mut c);
    let first = office::view(&world, &c).unwrap();
    assert!((1..=5).contains(&first.level) && first.made_for == first.level && first.look.is_none());

    let (money, minute) = (c.wallet.clone(), agenda::minute(&c));
    let kept = office::decorate(&world, &mut c, Some(a_look("sofa"))).unwrap();
    assert_eq!((kept.look, kept.made_for), (Some(a_look("sofa")), first.level));
    assert_eq!((&c.wallet, agenda::minute(&c)), (&money, minute), "free, and no time");
    assert_eq!(home::view(&world, &c, None).unwrap().look, None, "the home is another place");

    // The page has to know which room the furniture comes from.
    let bigger = if first.level == 5 { 4 } else { first.level + 1 };
    c.facilities.items.get_mut(&fsw_core::career::facilities::Kind::Office).unwrap().level = bigger;
    let moved = office::view(&world, &c).unwrap();
    assert_eq!((moved.level, moved.made_for), (bigger, first.level));
    let saved: Career = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(saved.city, c.city);

    assert!(office::decorate(&world, &mut c, Some(a_look("<b>"))).is_err());
    let own = c.club_id;
    c.club_id = world.clubs[1].id;
    assert_eq!(office::view(&world, &c).unwrap().look, None, "another club, another office");
    c.club_id = own;
    assert_eq!(office::decorate(&world, &mut c, None).unwrap().look, None);
    c.club_id = Id::MAX;
    assert!(office::view(&world, &c).is_err() && office::decorate(&world, &mut c, None).is_err());
}

#[test]
fn an_office_shows_only_what_this_club_won() {
    let (world, mut c) = start();
    let (comp, rival) = (world.competitions[0].id, world.clubs[1].id);
    let season = |year, club| SeasonRecord { user_club: club, champions: vec![(comp, club)], ..a_season(year) };
    c.history = vec![season(2026, rival), season(2027, c.club_id)];
    assert_eq!(office::view(&world, &c).unwrap().cups.iter().map(|x| x.year).collect::<Vec<_>>(), [2027]);
}

fn a_season(year: i32) -> SeasonRecord {
    let record = serde_json::json!({
        "year": year, "champions": [], "cup_winners": [], "promoted": [], "relegated": [], "user_competition": 0, "user_position": 1
    });
    serde_json::from_value(record).unwrap()
}

/// A player of another club with whom a reporter would see the player today.
fn a_watched_guest(world: &World, c: &mut Career) -> Who {
    let all: Vec<Who> = world.players.iter().filter(|p| p.squad == SquadRole::Senior && p.club_id.is_some_and(|x| x != c.club_id)).take(60).map(|p| Who::Player(p.id)).collect();
    for who in all {
        let mut k = c.clone();
        with_me(world, &mut k, who);
        let mut w = world.clone();
        city::run(&mut w, &mut k, Errand::GoIn { venue: Venue::Restaurant, house: Some(0) }).unwrap();
        if dining::view(&w, &k).unwrap().people.iter().any(|p| p.press) {
            *c = k;
            return who;
        }
    }
    panic!("no reporter goes out to eat");
}

#[test]
fn a_restaurant_shows_who_is_in_it_and_stays_the_same_place() {
    let (mut world, mut c) = start();
    assert!(dining::view(&world, &c).is_none(), "the player is in the street");
    let guest = Who::Player(a_player(&world, &c));
    with_me(&world, &mut c, guest);
    city::run(&mut world, &mut c, Errand::GoIn { venue: Venue::Restaurant, house: Some(0) }).unwrap();
    let first = dining::view(&world, &c).unwrap();
    let mine: Vec<Who> = first.people.iter().filter(|p| p.mine).map(|p| p.who).collect();
    assert_eq!(mine, [guest]);
    let seen = agenda::people_at(&world, &c, Place::Town);
    assert!(seen.iter().all(|w| first.people.iter().any(|p| p.who == *w)), "everybody the text names is in the room");
    assert!(first.people.iter().filter(|p| !p.press).all(|p| seen.contains(&p.who)), "and nobody else, except the press");
    assert!(first.people.iter().all(|p| p.party < first.people.len()));

    // Another evening is at another restaurant, until the player comes back to one they know.
    let mut rooms = BTreeMap::from([(first.name, first.seed)]);
    let mut back = 0;
    for _ in 0..24 {
        tomorrow(&world, &mut c, 1);
        city::run(&mut world, &mut c, Errand::GoIn { venue: Venue::Restaurant, house: Some(0) }).unwrap();
        let d = dining::view(&world, &c).unwrap();
        back += usize::from(rooms.insert(d.name, d.seed).is_some_and(|seed| seed == d.seed));
    }
    assert_eq!(back + rooms.len(), 25, "a restaurant never changes");
    assert_eq!(rooms.values().collect::<BTreeSet<_>>().len(), rooms.len());
    assert!(back > 0 && rooms.len() > 3);
    city::run(&mut world, &mut c, Errand::GoIn { venue: Venue::Pub, house: None }).unwrap();
    assert!(dining::view(&world, &c).is_none());
}

#[test]
fn in_the_corner_no_reporter_sees_the_guest() {
    let (mut world, mut c) = start();
    world.journalists.iter_mut().for_each(|j| (j.sensationalism, j.discretion) = (100, 1));
    let guest = a_watched_guest(&world, &mut c);
    let coffee = Errand::Meal { table: Table::Coffee, who: guest };
    let offered = |w: &World, c: &Career| {
        let v = city::view(w, c, None).unwrap();
        v.venues.into_iter().flat_map(|v| v.offers).any(|o| o.blocked.is_none() && o.choices.iter().any(|x| x.errand == Errand::QuietTable))
    };
    assert!(offered(&world, &c));
    let (mut w, mut k) = (world.clone(), c.clone());
    let open = city::run(&mut w, &mut k, coffee).unwrap();
    assert!(open.contains("papers") || open.contains("two tables away"), "{open}");
    assert!(!offered(&w, &k), "it is too late now");

    let (before, minute) = (money(&c), agenda::minute(&c));
    let moved = city::run(&mut world, &mut c, Errand::QuietTable).unwrap();
    assert!(moved.contains("corner") && money(&c) < before && agenda::minute(&c) == minute + 10, "{moved}");
    assert!(dining::view(&world, &c).unwrap().quiet);
    assert!(!offered(&world, &c));
    assert!(city::run(&mut world, &mut c, Errand::QuietTable).is_err());
    let hidden = city::run(&mut world, &mut c, coffee).unwrap();
    assert!(!hidden.contains("papers") && !hidden.contains("two tables away"), "{hidden}");
    assert!(dining::view(&world, &c).unwrap().quiet, "the meal is at the same table");
    // The next place is a new room.
    city::run(&mut world, &mut c, Errand::GoIn { venue: Venue::Pub, house: None }).unwrap();
    assert!(!c.city.inside.as_ref().unwrap().quiet);
}
