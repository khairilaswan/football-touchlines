//! The Kickfeed audit fixes (Dec 2026): no crash on accented names, no
//! farming trust or fan mood with clicks, the same rules for every way of
//! writing, promises read properly, fan mood living with the supporters, and
//! discipline that costs what it says.

use fsw_core::career::kickfeed::react::{self, OwnKind, Say};
use fsw_core::career::kickfeed::{self as kf, Author, PostKind};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::World;
use fsw_core::talk::{relations, Who};
use fsw_core::{generate, Pack};

fn start(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn play_until(world: &mut World, c: &mut Career, pack: &Pack, until: Date) {
    while c.date < until {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
}

/// Posts by our own players, newest first.
fn own_posts(world: &World, c: &Career) -> Vec<(u32, Author)> {
    let club = c.club_id;
    let mut v: Vec<_> = c
        .kickfeed
        .posts
        .iter()
        .filter(|p| matches!(p.by, Author::Player(id) if world.player(id).is_some_and(|x| x.club_id == Some(club))))
        .filter(|p| p.deleted.is_none() && !p.draft)
        .map(|p| (p.id, p.by))
        .collect();
    v.reverse();
    v
}

#[test]
fn accented_first_names_make_plain_handles() {
    let (_pack, mut world, c) = start(5);
    let names = ["Álvaro", "Éder", "Øyvind", "Łukasz", "Ñito", "Ülker", "Şükrü", "Ζήσης"];
    let ids: Vec<_> = world.players.iter().take(64).map(|p| p.id).collect();
    for (i, id) in ids.iter().enumerate() {
        let p = world.players.iter_mut().find(|p| p.id == *id).unwrap();
        p.person.first_name = names[i % names.len()].into();
        p.person.last_name = "Ødegård".into();
    }
    for id in ids {
        let h = kf::handle(&world, &c, Author::Player(id));
        assert!(h.starts_with('@') && h.len() > 2, "bad handle {h}");
        assert!(h.is_ascii(), "accents left in {h}");
    }
}

#[test]
fn likes_cannot_be_farmed() {
    let (pack, mut world, mut c) = start(22);
    let until = c.date.add_days(30);
    play_until(&mut world, &mut c, &pack, until);
    let (a, by) = *own_posts(&world, &c).iter().find(|(id, _)| !c.kickfeed.post(*id).unwrap().liked_by_user()).expect("a post by one of our players");
    let who = by.who().unwrap();
    let trust = |c: &Career| relations::get(&world, c, who, Who::User).trust;
    let mood = c.kickfeed.fan_mood;
    react::like(&world, &mut c, a).unwrap();
    let once = trust(&c);
    for _ in 0..10 {
        react::like(&world, &mut c, a).unwrap(); // unlike
        react::like(&world, &mut c, a).unwrap(); // like again
    }
    assert_eq!(trust(&c), once, "liking the same post again moved trust again");
    assert!((i32::from(c.kickfeed.fan_mood) - i32::from(mood)).abs() <= 2, "likes moved fan mood");
}

#[test]
fn praise_comments_have_a_daily_cap() {
    let (pack, mut world, mut c) = start(22);
    let until = c.date.add_days(45);
    play_until(&mut world, &mut c, &pack, until);
    let posts = own_posts(&world, &c);
    // The player with the most posts.
    let mut count = std::collections::BTreeMap::<String, (Author, Vec<u32>)>::new();
    for (id, by) in &posts {
        count.entry(by.key()).or_insert((*by, vec![])).1.push(*id);
    }
    let (by, ids) = count.into_values().max_by_key(|x| x.1.len()).unwrap();
    let who = by.who().unwrap();
    let trust = |c: &Career| relations::get(&world, c, who, Who::User).trust;
    let before = trust(&c);
    for id in ids.iter().take(6) {
        for _ in 0..4 {
            react::comment_on(&world, &mut c, *id, "Brilliant, proud of you", Say::Praise).unwrap();
        }
    }
    let gain = trust(&c) - before;
    assert!(gain <= 12, "praise comments raised trust by {gain} in a day");
}

#[test]
fn promises_are_read_properly() {
    let (pack, mut world, mut c) = start(23);
    let until = c.date.add_days(10);
    play_until(&mut world, &mut c, &pack, until);
    let open = |c: &Career| c.kickfeed.pledges.iter().filter(|p| p.kind == "win").count();
    let before = open(&c);
    react::post(&world, &mut c, OwnKind::Status, "I can't promise anything, we take it game by game.", vec![], false).unwrap();
    assert_eq!(open(&c), before, "'can't promise' made a promise");
    react::post(&world, &mut c, OwnKind::Status, "No guarantees in football. Big game on Saturday.", vec![], false).unwrap();
    assert_eq!(open(&c), before, "'no guarantees' made a promise");
    react::post(&world, &mut c, OwnKind::Status, "We will win on Saturday. Mark my words.", vec![], false).unwrap();
    assert_eq!(open(&c), before + 1, "a real promise was not recorded");
}

#[test]
fn your_own_rant_is_not_deleted_and_costs_what_it_says() {
    let (pack, mut world, mut c) = start(24);
    let until = c.date.add_days(10);
    play_until(&mut world, &mut c, &pack, until);
    let board = |c: &Career| c.clubs[&c.club_id].board_confidence;
    let b = board(&c);
    let (id, _) = react::post(&world, &mut c, OwnKind::Status, "That referee was a disgrace. Biased all afternoon.", vec![], false).unwrap();
    assert_eq!(c.kickfeed.post(id).unwrap().kind, PostKind::Rant, "an attack on the officials is a rant");
    assert!(board(&c) <= b, "a rant raised board confidence");
    let until = c.date.add_days(5);
    play_until(&mut world, &mut c, &pack, until);
    assert!(c.kickfeed.post(id).unwrap().deleted.is_none(), "your own rant was deleted as if a player's");
}

#[test]
fn quote_posts_follow_the_same_rules() {
    let (pack, mut world, mut c) = start(25);
    let until = c.date.add_days(20);
    play_until(&mut world, &mut c, &pack, until);
    let (target, _) = own_posts(&world, &c)[0];
    assert!(react::quote_post(&world, &mut c, target, "   ", Say::Neutral).is_err(), "an empty quote post went out");
    let long = "x".repeat(400);
    assert!(react::quote_post(&world, &mut c, target, &long, Say::Neutral).is_err(), "a 400-letter quote post went out");
    let (q, _) = react::quote_post(&world, &mut c, target, "The ref was a cheat today, a disgrace", Say::Neutral).unwrap();
    assert_eq!(c.kickfeed.post(q).unwrap().kind, PostKind::Rant, "a quote post attacking the officials is a rant");
    // The burst limit stops a stream of quote posts.
    let mut refused = false;
    for i in 0..6 {
        if react::quote_post(&world, &mut c, target, &format!("Great stuff {i}"), Say::Praise).is_err() {
            refused = true;
            break;
        }
    }
    assert!(refused, "no limit on quote posts in an hour");
}

#[test]
fn poll_votes_do_not_move_fan_mood() {
    let (pack, mut world, mut c) = start(21);
    let until = c.date.add_days(60);
    play_until(&mut world, &mut c, &pack, until);
    let Some(id) = c.kickfeed.posts.iter().find(|p| p.poll.as_ref().is_some_and(|x| x.user_vote.is_none())).map(|p| p.id) else {
        return; // no poll in this run
    };
    let mood = c.kickfeed.fan_mood;
    react::vote_poll(&mut c, id, 0).unwrap();
    assert_eq!(c.kickfeed.fan_mood, mood);
    assert!(react::vote_poll(&mut c, id, 1).is_err(), "voted twice");
}

#[test]
fn fan_mood_moves_with_kickfeed_off() {
    let (pack, mut world, mut c) = start(21);
    c.kickfeed.settings.off = true;
    let start_mood = c.kickfeed.fan_mood;
    let mut seen = std::collections::BTreeSet::new();
    let until = c.date.add_days(60);
    while c.date < until {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
                seen.insert(c.kickfeed.fan_mood);
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    assert!(c.kickfeed.posts.is_empty() || c.kickfeed.posts.len() < 3, "posts with Kickfeed off");
    assert!(seen.len() > 1 || c.kickfeed.fan_mood != start_mood, "fan mood frozen with Kickfeed off");
}

#[test]
fn fines_pay_a_weeks_wages_to_the_club() {
    let (pack, mut world, mut c) = start(26);
    let until = c.date.add_days(10);
    play_until(&mut world, &mut c, &pack, until);
    let (src, by) = own_posts(&world, &c)[0];
    let Author::Player(pid) = by else { unreachable!() };
    // A rant from one of our players.
    let mut p = c.kickfeed.post(src).unwrap().clone();
    p.id = c.kickfeed.posts.iter().map(|x| x.id).max().unwrap() + 1000;
    p.kind = PostKind::Rant;
    p.managed_action = None;
    let id = p.id;
    c.kickfeed.posts.push(p);
    let wage = world.player(pid).and_then(|x| x.contract.as_ref()).map(|x| x.wage_weekly).unwrap_or(0);
    let club = c.club_id;
    let balance = |w: &World| w.clubs.iter().find(|x| x.id == club).unwrap().finances.balance;
    let before = balance(&world);
    let said = react::manage_player_post(&mut world, &mut c, id, "fine").unwrap();
    assert!(said.contains("fair"), "{said}");
    assert_eq!(balance(&world), before + wage, "the fine did not reach the club");
    assert!(react::manage_player_post(&mut world, &mut c, id, "fine").is_err(), "fined twice for one post");
}
