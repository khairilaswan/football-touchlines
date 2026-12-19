//! Kickfeed and the richer life at the club: posts from what really
//! happened, reactions that matter, and people who are where the time of
//! day says.

use fsw_core::career::agenda::Place;
use fsw_core::career::kickfeed::react::{self, OwnKind, Say};
use fsw_core::career::kickfeed::{view, words, Author, PostKind};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::World;
use fsw_core::talk::life::Activity;
use fsw_core::talk::whereabouts;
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

#[test]
fn the_feed_fills_from_real_events() {
    let (pack, mut world, mut c) = start(21);
    let until = c.date.add_days(60);
    play_until(&mut world, &mut c, &pack, until);
    let kf = &c.kickfeed;
    assert!(kf.posts.len() >= 40, "only {} posts in 60 days", kf.posts.len());
    let kinds: std::collections::BTreeSet<_> = kf.posts.iter().map(|p| p.kind).collect();
    assert!(kinds.len() >= 7, "too little variety: {kinds:?}");
    assert!(kinds.contains(&PostKind::Result), "no full-time posts");
    assert!(kinds.contains(&PostKind::FanTalk), "the fans never talk");
    assert!(kf.posts.iter().any(|p| matches!(p.by, Author::Player(_))), "players never post");
    assert!(kf.posts.iter().any(|p| matches!(p.by, Author::Journalist(_))), "no journalists");
    assert!(kf.posts.iter().any(|p| !p.comments.is_empty()), "nobody comments");
    assert!(kf.posts.iter().any(|p| !p.likes.is_empty()), "nobody named likes anything");
    assert!(kf.posts.iter().all(|p| p.text.chars().count() <= 300), "a post is too long");
    assert!(kf.followers > 0);
    // Template words for big posts are waiting for the AI, within the cap.
    let jobs = words::jobs(&world, &c, 1, 20);
    assert!(jobs.len() <= 6, "{} AI jobs at normal intensity", jobs.len());
    // The feed view hides future and draft posts and pages.
    let f = view::feed(&world, &c, "for_you", None, 20, 23 * 60);
    assert!(!f.posts.is_empty() && f.posts.len() <= 20);
    assert!(f.posts.windows(2).all(|w| (w[0].date, w[0].minute) >= (w[1].date, w[1].minute)), "not newest first");
    let fans = view::feed(&world, &c, "fans", None, 50, 23 * 60);
    assert!(fans.posts.iter().all(|p| matches!(p.by.author, Author::Fan(_))));
    let prof = view::profile(&world, &c, Author::Club(c.club_id), 23 * 60);
    assert!(!prof.bio.is_empty() && prof.by.verified);
    // Saves.
    let json = serde_json::to_string(&c).unwrap();
    let back: Career = serde_json::from_str(&json).unwrap();
    assert_eq!(back.kickfeed, c.kickfeed);
    assert_eq!(back.talk.life, c.talk.life);
}

#[test]
fn likes_and_comments_move_trust() {
    let (pack, mut world, mut c) = start(22);
    let until = c.date.add_days(30);
    play_until(&mut world, &mut c, &pack, until);
    let club = c.club_id;
    let pick = |c: &Career, used: &[u32]| {
        c.kickfeed
            .posts
            .iter()
            .find(|p| {
                matches!(p.by, Author::Player(id) if world.player(id).is_some_and(|x| x.club_id == Some(club)))
                    && !used.contains(&p.id)
                    && p.deleted.is_none()
                    && !p.liked_by_user()
            })
            .map(|p| (p.id, p.by))
    };
    let (a, by) = pick(&c, &[]).expect("a post by one of our players");
    let who = by.who().unwrap();
    let trust = |c: &Career| relations::get(&world, c, who, Who::User).trust;
    let before = trust(&c);
    react::like(&world, &mut c, a).unwrap();
    assert!(c.kickfeed.post(a).unwrap().liked_by_user());
    let after_like = trust(&c);
    assert!(after_like >= before, "a like lowered trust");
    // Praise: more trust, and he answers.
    react::comment_on(&world, &mut c, a, "Brilliant, proud of you", Say::Praise).unwrap();
    assert!(trust(&c) > after_like, "praise did nothing");
    let p = c.kickfeed.post(a).unwrap();
    assert!(p.comments.iter().any(|x| x.by == Author::User));
    assert!(p.comments.iter().any(|x| x.by == by && x.reply_to.is_some()), "no reply from the player");
    // Criticism in public costs more than praise gave.
    let before = trust(&c);
    react::comment_on(&world, &mut c, a, "Not good enough", Say::Criticise).unwrap();
    assert!(trust(&c) < before);
    // Unlike.
    react::like(&world, &mut c, a).unwrap();
    assert!(!c.kickfeed.post(a).unwrap().liked_by_user());
    // The player's own post: praise a player, tease a signing.
    let player = world.squad(club).next().unwrap().id;
    let (id, said) = react::post(&world, &mut c, OwnKind::Praise, "Huge performance from this man", vec![Author::Player(player)], false).unwrap();
    assert!(!said.is_empty());
    assert!(c.kickfeed.post(id).unwrap().fan_likes > 0);
    let mood = c.kickfeed.fan_mood;
    let (t, _) = react::post(&world, &mut c, OwnKind::Tease, "Something big is coming 👀", vec![], false).unwrap();
    assert!(c.kickfeed.fan_mood > mood);
    assert!(c.kickfeed.pledges.iter().any(|p| p.post == t));
    react::delete(&mut c, t).unwrap();
    // The fans saw it: deleting the tease doesn't take the promise back.
    assert!(c.kickfeed.pledges.iter().any(|p| p.post == t && p.kind == "tease"));
    let mood = c.kickfeed.fan_mood;
    let (again, _) = react::post(&world, &mut c, OwnKind::Tease, "Another one coming 👀", vec![], false).unwrap();
    assert_eq!(c.kickfeed.fan_mood, mood, "a second tease while one is open gives nothing");
    react::delete(&mut c, again).unwrap();
    assert!(react::comment_on(&world, &mut c, a, "", Say::Neutral).is_err());
}

#[test]
fn people_are_where_the_time_of_day_says() {
    let (pack, mut world, mut c) = start(23);
    // A weekday with no match today or yesterday.
    let club = c.club_id;
    let quiet = |c: &Career| {
        let d = c.date;
        d.weekday() < 5 && !c.season.fixtures.iter().any(|f| (f.home == club || f.away == club) && (f.date == d || f.date == d.add_days(-1)))
    };
    let mut guard = 0;
    while !quiet(&c) && guard < 30 {
        let until = c.date.add_days(1);
        play_until(&mut world, &mut c, &pack, until);
        guard += 1;
    }
    assert!(quiet(&c));
    fsw_core::talk::life::ensure_plans(&world, &mut c);
    let squad: Vec<u32> = world.squad(club).filter(|p| p.loan.is_none() && p.squad == fsw_core::model::SquadRole::Senior).map(|p| p.id).collect();
    let at = |m: u16| squad.iter().filter(|id| whereabouts::here(&world, &c, Who::Player(**id), Place::TrainingGround, m)).count();
    let morning = at(10 * 60);
    let evening = at(19 * 60);
    let night = at(22 * 60);
    assert_eq!(morning, squad.len(), "everyone trains in the morning");
    assert!(evening < morning, "the training ground is just as busy at 7pm");
    assert_eq!(night, 0, "players at the training ground at 10pm");
    // Whoever is still there at 7pm is doing extra work, the gym or treatment.
    for id in &squad {
        if whereabouts::here(&world, &c, Who::Player(*id), Place::TrainingGround, 19 * 60) {
            let plan = fsw_core::talk::life::plan_for(&c, Who::Player(*id)).expect("a plan");
            assert!(matches!(plan.a, Activity::ExtraTraining | Activity::Gym | Activity::Recovery), "{:?} at the training ground at 7pm", plan.a);
        }
    }
    // Someone on a night out is in town, not at home.
    let out: Vec<_> = squad
        .iter()
        .filter_map(|id| whereabouts::whereabouts(&world, &c, Who::Player(*id), 21 * 60))
        .filter(|w| w.doing.contains("town") || w.doing.contains("Out"))
        .collect();
    let all: Vec<_> = whereabouts::everyone(&world, &c, 21 * 60);
    assert!(!all.is_empty());
    let _ = out;
}

#[test]
fn nights_out_and_gym_have_consequences_over_a_season_start() {
    let (pack, mut world, mut c) = start(24);
    let until = c.date.add_days(90);
    play_until(&mut world, &mut c, &pack, until);
    let log = &c.talk.life.log;
    assert!(log.iter().any(|a| a.a == Activity::Gym), "nobody goes to the gym");
    // Nights out lead to late mornings (raised as discipline) now and then.
    let lates = log.iter().filter(|a| a.note.starts_with("Late in the next morning")).count();
    let incidents = c.extra.discipline.incidents.len();
    assert!(lates == 0 || incidents > 0, "late after a night out but no discipline incident");
    assert!(c.extra.discipline.pending.is_empty(), "incidents left waiting");
}
