//! Free will, memory and initiative: NPCs live in their own time, remember
//! what matters, and come to the player.

use fsw_core::career::{self, agenda, pages, Career, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Kind};
use fsw_core::talk::comms::Subject;
use fsw_core::talk::initiative::{self, Ask};
use fsw_core::talk::memory::{self, Kind as M, MAX_PER_PERSON};
use fsw_core::talk::prompt::{self, MAX_TOKENS};
use fsw_core::talk::Who;
use fsw_core::{generate, Pack};

fn start(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (pack, world, c)
}

fn play_until(world: &mut World, c: &mut Career, pack: &Pack, until: Date) {
    while c.date < until {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                if c.date >= until {
                    break;
                }
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
}

fn a_player(world: &World, c: &Career) -> u32 {
    world.squad(c.club_id).filter(|p| p.loan.is_none()).max_by_key(|p| p.ability).unwrap().id
}

#[test]
fn people_live_their_own_lives_and_remember() {
    let (pack, mut world, mut c) = start(11);
    let until = c.date.add_days(70);
    play_until(&mut world, &mut c, &pack, until);
    let log = &c.talk.life.log;
    assert!(log.len() >= 20, "only {} things done in 70 days", log.len());
    let kinds: std::collections::BTreeSet<_> = log.iter().map(|a| a.a).collect();
    assert!(kinds.len() >= 4, "too little variety: {kinds:?}");
    assert!(log.iter().any(|a| a.heard.is_some()), "nothing ever reaches the player");
    assert!(log.iter().any(|a| a.heard.is_none()), "everything reaches the player");
    assert!(c.inbox.iter().any(|m| m.subject == "Around the club this week"), "no staff report");
    // Memories: plenty of people, none over the cap, lines short.
    assert!(c.talk.memory.minds.len() >= 10, "{} people remember anything", c.talk.memory.minds.len());
    for (k, list) in &c.talk.memory.minds {
        assert!(list.len() <= MAX_PER_PERSON(), "{k} keeps {} memories", list.len());
        for m in list {
            assert!(m.t.chars().count() <= 64 || m.k == M::Summary, "long memory: {}", m.t);
        }
    }
    // Matches leave memories about the player's choices.
    assert!(c.talk.memory.minds.values().flatten().any(|m| matches!(m.k, M::Dropped | M::Picked | M::Starred | M::Injury)), "matches left no memories");
}

#[test]
fn memory_merges_fades_and_folds() {
    let (_, world, mut c) = start(3);
    let p = Who::Player(a_player(&world, &c));
    memory::remember(&mut c, p, M::Praise, &[Who::User], "praised after the derby", 3, 5);
    memory::remember(&mut c, p, M::Praise, &[Who::User], "praised again", 3, 5);
    assert_eq!(c.talk.memory.of(p).len(), 1, "same thing in a week strengthens one line");
    assert_eq!(c.talk.memory.of(p)[0].n, 1);
    for i in 0..30 {
        memory::remember(&mut c, p, M::Activity, &[], &format!("thing {i}"), 0, 1 + (i % 3) as u8);
    }
    memory::remember(&mut c, p, M::PromiseBroken, &[Who::User], "promise broken: more football", -5, 10);
    assert!(c.talk.memory.of(p).len() <= MAX_PER_PERSON());
    assert!(c.talk.memory.of(p).iter().any(|m| m.k == M::PromiseBroken), "the big one stays");
    // Small things fade; big ones stay.
    c.date = c.date.add_days(200);
    memory::weekly(&world, &mut c);
    let left = c.talk.memory.of(p);
    assert!(left.iter().all(|m| m.i >= 5 || m.k == M::Summary), "small memories outlived 200 days: {left:?}");
    assert!(left.iter().any(|m| m.k == M::PromiseBroken));
    assert!(memory::feeling_toward(&c, p, Who::User) < 0);
    let line = memory::recall(&c, p, &[Who::User]);
    assert!(line.starts_with("You remember:") && line.contains("promise broken"), "{line}");
    assert!(prompt::estimate(&line) < 60, "recall too long: {line}");
    // Season end folds older lines into one summary.
    memory::remember(&mut c, p, M::Dropped, &[Who::User], "dropped v Leeds", -3, 6);
    c.date = c.date.add_days(120);
    memory::remember(&mut c, p, M::Praise, &[Who::User], "praised in training", 2, 5);
    c.season.year += 1;
    memory::fold(&world, &mut c);
    let list = c.talk.memory.of(p);
    assert_eq!(list.iter().filter(|m| m.k == M::Summary).count(), 1, "{list:?}");
    assert!(list[0].t.contains("still sore"), "{}", list[0].t);
}

#[test]
fn memories_reach_the_prompt_within_budget() {
    let (_, world, mut c) = start(4);
    let id = a_player(&world, &c);
    let p = Who::Player(id);
    memory::remember(&mut c, p, M::Dropped, &[Who::User], "dropped v Leeds", -4, 6);
    let conv = chat::start(&world, &mut c, Kind::Player { player: id }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == conv).unwrap().clone();
    let (pr, _) = prompt::build(&world, &c, &conv, "How are you feeling?", "");
    assert!(pr.system.contains("You remember:") && pr.system.contains("dropped v Leeds"), "{}", pr.system);
    assert!(pr.tokens <= MAX_TOKENS());
}

#[test]
fn a_daily_cap_holds_requests_back() {
    let (_, world, mut c) = start(5);
    let squad: Vec<u32> = world.squad(c.club_id).map(|p| p.id).take(8).collect();
    for (i, id) in squad.iter().enumerate() {
        initiative::ask(&world, &mut c, Ask::new(Who::Player(*id), Subject::General, "A word?", format!("t-{i}")));
    }
    let cap = initiative::cap(&c);
    assert_eq!(initiative::asked_today(&c), cap);
    assert_eq!(c.talk.life.queue.len(), squad.len() - cap);
    // Urgent ones come through anyway.
    initiative::ask(&world, &mut c, Ask::new(Who::Player(squad[0]), Subject::Welfare, "Now, please.", "urgent".into()).urgent());
    assert_eq!(initiative::asked_today(&c), cap + 1);
    // Tomorrow the queue moves.
    c.date = c.date.add_days(1);
    initiative::daily(&world, &mut c);
    assert_eq!(initiative::asked_today(&c), cap);
}

#[test]
fn ignored_requests_come_back_then_knock_on_the_door() {
    let (_, world, mut c) = start(6);
    let id = a_player(&world, &c);
    let who = Who::Player(id);
    initiative::ask(&world, &mut c, Ask::new(who, Subject::Performance, "Why am I not playing?", "why".into()).days(1));
    for _ in 0..3 {
        c.date = c.date.add_days(5);
        fsw_core::talk::comms::daily(&world, &mut c);
    }
    let reqs: Vec<_> = c.talk.comms.requests.iter().filter(|r| r.from == who).collect();
    assert!(reqs.iter().any(|r| r.pressed == 1 && r.urgent), "{reqs:?}");
    assert!(reqs.iter().any(|r| r.pressed == 2 && r.walk_in), "{reqs:?}");
    assert!(c.talk.memory.of(who).iter().any(|m| m.k == M::Ignored));
    assert!(memory::feeling_toward(&c, who, Who::User) < 0);
    // On the day they come to the door, they are in the office.
    let mut c2 = c.clone();
    let walk = c2.talk.comms.requests.iter().position(|r| r.walk_in).unwrap();
    c2.talk.comms.requests[walk].answered = None;
    c2.talk.comms.requests[walk].expires = c2.date.add_days(1);
    assert!(initiative::walk_ins(&c2).contains(&who));
    assert!(agenda::people_at(&world, &c2, agenda::Place::Office).contains(&who));
    if agenda::active(&c2) && agenda::place(&c2) == agenda::Place::Office {
        let text = initiative::knock(&world, &mut c2).expect("a knock");
        assert!(text.contains("knocks on your office door"));
        assert!(initiative::knock(&world, &mut c2).is_none(), "knocks once");
    }
}

#[test]
fn the_page_and_saves() {
    let (pack, mut world, mut c) = start(7);
    let until = c.date.add_days(30);
    play_until(&mut world, &mut c, &pack, until);
    assert!(pages::list(&world, &c).iter().any(|p| p.key == "grapevine"));
    let page = pages::view(&world, &c, "grapevine", &serde_json::json!({})).unwrap();
    assert_eq!(page.tabs.len(), 5);
    pages::run(&mut world, &mut c, &pack, "grapevine", "cap", &serde_json::json!({"cap": 1})).unwrap();
    assert_eq!(initiative::cap(&c), 1);
    let json = serde_json::to_string(&c.talk).unwrap();
    let back: fsw_core::talk::Talk = serde_json::from_str(&json).unwrap();
    assert_eq!(back, c.talk);
    // Older saves without the new fields still load.
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v.as_object_mut().unwrap().remove("memory");
    v.as_object_mut().unwrap().remove("life");
    let _: fsw_core::talk::Talk = serde_json::from_value(v).unwrap();
}
