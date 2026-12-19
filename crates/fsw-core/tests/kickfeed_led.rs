//! AI-led Kickfeed (U2): the model reads what the player writes and decides
//! how people react, inside the caps (per comment and per day); a broken
//! verdict changes nothing; NPC posts are written from the facts with a
//! photo description and the people in it; people answer each other under
//! big posts; group photos name each person by reference number.

use fsw_core::career::kickfeed::led::{self, Answer};
use fsw_core::career::kickfeed::react::{OwnKind, Say};
use fsw_core::career::kickfeed::{handle, words, Author, Words};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::World;
use fsw_core::talk::Who;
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

fn answer(v: serde_json::Value) -> Answer {
    led::parse(&v.to_string()).expect("readable")
}

/// A live post by one of the career club's players.
fn our_post(world: &World, c: &Career) -> (u32, Author) {
    let club = c.club_id;
    c.kickfeed
        .posts
        .iter()
        .rev()
        .find(|p| matches!(p.by, Author::Player(id) if world.player(id).is_some_and(|x| x.club_id == Some(club))) && p.deleted.is_none() && !p.draft)
        .map(|p| (p.id, p.by))
        .expect("a post by one of our players")
}

#[test]
fn the_model_reads_your_comment_inside_the_caps() {
    let (pack, mut world, mut c) = start(31);
    let until = c.date.add_days(25);
    play_until(&mut world, &mut c, &pack, until);
    let (post, by) = our_post(&world, &c);
    let Author::Player(pid) = by else { unreachable!() };
    // A line keyword rules would read as praise; the model reads sarcasm.
    let text = "Great, another quiet game from you.";
    let plan = led::comment_plan(&world, &c, post, text, None, None).unwrap().expect("the author answers");
    assert_eq!(plan.speaker, by);
    assert!(plan.user.contains("Allowed changes") && plan.user.contains("\"morale\""), "{}", plan.user);
    assert!(plan.user.contains(text));
    assert!(plan.system.contains("self-contained football world"), "the real-name rule is missing");
    let mood0 = c.talk.mood(pid);
    // The stored change (the baseline also follows his mood, so read the delta).
    let key = format!("{}>{}", Who::Player(pid).key(), Who::User.key());
    let stored = |c: &Career| c.talk.rels.get(&key).map(|r| i32::from(r.trust)).unwrap_or(0);
    let trust0 = stored(&c);
    let mate = plan.cast.iter().find(|m| matches!(m.who, Author::Player(_))).map(|m| m.handle.clone());
    let others = match &mate {
        Some(h) => serde_json::json!([{"who": h, "text": "Leave him alone boss 😂"}, {"who": "@NobodyHere", "text": "made up"}]),
        None => serde_json::json!([]),
    };
    let ans = answer(serde_json::json!({
        "reply": "Quiet? I ran 12k, gaffer.",
        // "mixed": no public-criticism fact, whose own knock on mood would blur the cap check.
        "read_as": "mixed",
        "tone": "angry",
        "changes": {"morale": -99, "relationship": -50, "respect": "-1"},
        "others": others,
    }));
    let done = led::apply_comment(&world, &mut c, &plan, text, None, &ans).unwrap();
    assert!(!done.broken);
    assert!(!done.said.is_empty());
    assert_eq!(i32::from(c.talk.mood(pid)) - i32::from(mood0), -led::MORALE(), "morale is capped per comment");
    assert_eq!(stored(&c) - trust0, -led::RELATIONSHIP());
    let p = c.kickfeed.post(post).unwrap();
    let mine = p.comments.iter().find(|x| x.by == Author::User).unwrap();
    let reply = p.comments.iter().find(|x| x.by == by && x.reply_to == Some(mine.id)).expect("he answers your comment");
    assert_eq!(reply.text, "Quiet? I ran 12k, gaffer.");
    assert_eq!(reply.words, Words::Ai);
    assert!(p.comments.iter().all(|x| x.text != "made up"), "someone outside the cast got a comment");
    if mate.is_some() {
        assert!(p.comments.iter().any(|x| x.text.starts_with("Leave him alone")), "a teammate's reply is missing");
    }
    // The daily cap: more of the same stops moving him today.
    for _ in 0..5 {
        let plan = led::comment_plan(&world, &c, post, "Again: not good enough.", None, None).unwrap().unwrap();
        let ans = answer(serde_json::json!({"reply": "Heard.", "changes": {"relationship": -4}}));
        led::apply_comment(&world, &mut c, &plan, "Again: not good enough.", None, &ans).unwrap();
    }
    assert_eq!(stored(&c) - trust0, -led::DAY_RELATIONSHIP(), "the day cap stops Kickfeed farming");
}

#[test]
fn a_broken_verdict_changes_nothing() {
    let (pack, mut world, mut c) = start(32);
    let until = c.date.add_days(25);
    play_until(&mut world, &mut c, &pack, until);
    let (post, by) = our_post(&world, &c);
    let Author::Player(pid) = by else { unreachable!() };
    let plan = led::comment_plan(&world, &c, post, "Proud of you", None, Some(Say::Praise)).unwrap().unwrap();
    assert!(plan.user.contains("marked it as praise"));
    let mood0 = c.talk.mood(pid);
    let fans0 = c.kickfeed.fan_mood;
    let ans = answer(serde_json::json!({"reply": "Thanks boss", "changes": "very happy"}));
    let done = led::apply_comment(&world, &mut c, &plan, "Proud of you", Some(Say::Praise), &ans).unwrap();
    assert!(done.broken && done.said.contains("could not be read"));
    assert_eq!(c.talk.mood(pid), mood0);
    assert_eq!(c.kickfeed.fan_mood, fans0);
    assert!(c.kickfeed.post(post).unwrap().comments.iter().any(|x| x.by == by && x.text == "Thanks boss"));
    // Answering someone's comment: that person replies, not the author.
    let p = c.kickfeed.post(post).unwrap();
    if let Some(other) = p.comments.iter().find(|x| x.by != by && x.by != Author::User) {
        let h = handle(&world, &c, other.by);
        let plan = led::comment_plan(&world, &c, post, &format!("{h} calm down"), Some(other.id), None).unwrap().unwrap();
        assert_eq!(plan.speaker, other.by);
    }
}

#[test]
fn your_own_post_is_read_by_the_public() {
    let (pack, mut world, mut c) = start(33);
    let until = c.date.add_days(5);
    play_until(&mut world, &mut c, &pack, until);
    let club = c.club_id;
    let player = world.squad(club).next().unwrap().id;
    let text = "What a week of training from this lad, the future is bright";
    let tags = vec![Author::Player(player)];
    let plan = led::post_plan(&world, &c, None, text, &tags, true).unwrap();
    assert!(plan.people.contains(&Author::Player(player)));
    assert!(plan.user.contains("\"pledge\"") && plan.user.contains("\"photo\""), "{}", plan.user);
    let h = handle(&world, &c, Author::Player(player));
    let fan = plan.cast.iter().find(|m| matches!(m.who, Author::Fan(_))).map(|m| m.handle.clone()).expect("fans in the cast");
    let fans0 = c.kickfeed.fan_mood;
    let mood0 = c.talk.mood(player);
    let ans = answer(serde_json::json!({
        "read_as": "praise",
        "changes": {"fan_mood": 40, "pledge": null, "people": [{"who": h, "morale": 3, "relationship": 2, "state": "confidence_boost"}]},
        "reactions": [{"who": h, "text": "Thanks gaffer 🙏", "tone": "happy"}, {"who": fan, "text": "Love this", "tone": "happy"}],
        "photo": {"scene": "on the training pitch at dusk, arm round his shoulder", "with": [h]}
    }));
    let (id, done) = led::apply_post(&world, &mut c, &plan, None, text, tags, true, &ans).unwrap();
    assert!(!done.broken, "{}", done.said);
    assert_eq!(i32::from(c.kickfeed.fan_mood) - i32::from(fans0), led::FAN_MOOD().min(100 - i32::from(fans0)), "fan mood capped");
    assert_eq!(i32::from(c.talk.mood(player)) - i32::from(mood0), 3);
    let p = c.kickfeed.post(id).unwrap();
    assert!(p.comments.iter().any(|x| x.text == "Thanks gaffer 🙏" && x.words == Words::Ai));
    assert!(p.comments.iter().any(|x| x.text == "Love this"));
    let ph = p.photo.as_ref().unwrap();
    assert!(ph.ai_scene && ph.scene.contains("training pitch"));
    assert_eq!(ph.with, vec![Author::Player(player)]);
    let (_, _, scene, with) = words::picture(&c, id).unwrap();
    assert!(scene.contains("training pitch"));
    assert_eq!(with.len(), 1);
    // A clear promise to win becomes a pledge the fans hold you to.
    let plan = led::post_plan(&world, &c, Some(OwnKind::Status), "We WILL beat them on Saturday", &[], false).unwrap();
    let ans = answer(serde_json::json!({"read_as": "promise", "changes": {"pledge": "win", "fan_mood": 2}}));
    let (id, _) = led::apply_post(&world, &mut c, &plan, Some(OwnKind::Status), "We WILL beat them on Saturday", vec![], false, &ans).unwrap();
    assert!(c.kickfeed.pledges.iter().any(|p| p.post == id && p.kind == "win"));
}

#[test]
fn npc_posts_are_written_from_the_facts_and_people_answer_each_other() {
    let (pack, mut world, mut c) = start(34);
    let until = c.date.add_days(30);
    play_until(&mut world, &mut c, &pack, until);
    // Written posts: JSON from the facts, with the real-name rule.
    let jobs = words::jobs(&world, &c, 2, 20);
    let job = jobs.iter().find(|j| j.led && j.comment.is_none());
    if let Some(j) = job {
        assert!(j.user.contains("what_happened") && j.user.contains("Answer with JSON only"), "{}", j.user);
        assert!(j.system.contains("self-contained football world"));
        let had_photo = c.kickfeed.post(j.post).unwrap().photo.is_some();
        let cast = led::photo_cast(&world, &c, c.kickfeed.post(j.post).unwrap());
        let with: Vec<String> = cast.iter().take(1).map(|m| m.handle.clone()).collect();
        let ans = answer(
            serde_json::json!({"text": "Big night. Proud of these lads.", "tone": "proud", "photo": {"scene": "dressing room after the match, shirts off, grinning", "with": with}}),
        );
        led::apply_written(&world, &mut c, j.post, Some(&ans));
        let p = c.kickfeed.post(j.post).unwrap();
        assert_eq!(p.words, Words::Ai);
        assert!(p.text.starts_with("Big night."));
        if had_photo {
            assert!(p.photo.as_ref().unwrap().ai_scene);
            assert!(p.photo.as_ref().unwrap().with.len() <= usize::from(led::PHOTO_PEOPLE()) - 1);
        }
    }
    // Threads under the day's big posts, within the day's cap.
    let threads = led::thread_jobs(&world, &c, 1, 10);
    assert!(threads.len() <= usize::from(led::THREADS_A_DAY()[1]));
    // A thread with people in it (a club post may draw only fans).
    let found = threads.iter().find_map(|t| {
        let p = c.kickfeed.post(t.post).unwrap().clone();
        let cast = led::thread_cast(&world, &c, &p);
        cast.iter().any(|m| m.who.who().is_some()).then_some((t, p, cast))
    });
    let Some((t, p, cast)) = found else {
        // No big post with people under it today: nothing more to check.
        return;
    };
    assert!(t.user.contains("\"between\""));
    let people: Vec<&led::Member> = cast.iter().filter(|m| m.who.who().is_some()).collect();
    let a = &people[0];
    let b = people.get(1).copied().unwrap_or(a);
    let before = c.kickfeed.post(t.post).unwrap().comments.len();
    let ans = answer(serde_json::json!({
        "replies": [
            {"who": a.handle, "to": null, "text": "Unreal scenes 🔥", "tone": "happy"},
            {"who": b.handle, "to": a.handle, "text": "Calm down, it was one game", "tone": "neutral"},
            {"who": "@Invented", "text": "who am I"}
        ],
        "changes": {"between": [{"a": b.handle, "b": a.handle, "relationship": -40}], "fan_mood": 1}
    }));
    let left = led::threads_left(&c, 1);
    let added = led::apply_thread(&world, &mut c, t.post, Some(&ans));
    assert!(added >= 1 && added <= 2, "{added} replies added");
    assert_eq!(c.kickfeed.post(t.post).unwrap().comments.len(), before + added);
    assert!(c.kickfeed.post(t.post).unwrap().threaded);
    assert_eq!(led::threads_left(&c, 1), left - 1);
    assert!(led::thread_jobs(&world, &c, 1, 10).iter().all(|x| x.post != t.post), "a thread is written once");
    // Saves.
    let json = serde_json::to_string(&c).unwrap();
    let back: Career = serde_json::from_str(&json).unwrap();
    assert_eq!(back.kickfeed, c.kickfeed);
}

#[test]
fn group_photos_name_each_person_by_reference() {
    let (_pack, world, c) = start(35);
    let mut squad = world.squad(c.club_id);
    let (a, b) = (squad.next().unwrap().id, squad.next().unwrap().id);
    use fsw_core::studio::{companions, Target};
    let s = companions(&world, Some(&c), &[Target::Player(a), Target::Player(b)], Some(2));
    assert!(s.contains("reference photo 2") && s.contains("reference photo 3"), "{s}");
    let plain = companions(&world, Some(&c), &[Target::Player(a)], None);
    assert!(!plain.contains("reference") && plain.contains("footballer"), "{plain}");
    assert!(companions(&world, Some(&c), &[], None).is_empty());
}
