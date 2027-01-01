//! Who asks next at a press conference: one choice between two questions.

use fsw_core::career::{self, Career, Seat};
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Kind, NpcReply};
use fsw_core::talk::press::{self, Presser, Style};
use fsw_core::talk::{relations, Who};
use fsw_core::{generate, Pack};

fn conference(seed: u64) -> (World, Career, u32) {
    let mut world = generate(&Pack::england(), seed);
    let club = world.competitions.iter().find(|c| c.tier == Some(2)).unwrap().club_ids[0];
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    (world, c, id)
}
fn presser(c: &Career, id: u32) -> Presser {
    c.talk.conversations.iter().find(|x| x.id == id).unwrap().presser.clone().unwrap()
}
/// An answer that draws no follow-up.
fn answer(world: &World, c: &mut Career, id: u32) {
    let ai = NpcReply {
        reply: "Right.".into(),
        question: Some("And how is the squad looking?".into()),
        changes: Some(serde_json::json!({"read_as": "calm", "follow_up": false})),
        ..NpcReply::default()
    };
    chat::apply_led(world, c, id, "We keep working.", None, Some(ai), true).unwrap();
}
const NOTICED: &str = "the room notices";
fn noticed(c: &Career, id: u32) -> usize {
    c.talk.conversations.iter().find(|x| x.id == id).unwrap().turns.iter().filter(|t| t.text.contains(NOTICED)).count()
}

#[test]
fn there_are_more_questions_than_time() {
    for seed in 60..66 {
        let (_, c, id) = conference(seed);
        let p = presser(&c, id);
        assert!(p.queue.len() + 1 > usize::from(p.planned), "{} questions for {} places", p.queue.len() + 1, p.planned);
        let tv = p.reporters.iter().position(|r| r.medium.eq_ignore_ascii_case("television"));
        if let Some(tv) = tv {
            assert_eq!(p.current.as_ref().unwrap().by, tv, "the cameras go first");
        }
    }
}

#[test]
fn the_press_officer_gives_everybody_a_turn() {
    let (world, mut c, id) = conference(61);
    while presser(&c, id).asked < presser(&c, id).planned {
        answer(&world, &mut c, id);
        let p = presser(&c, id);
        if p.hands.is_empty() {
            continue;
        }
        assert!(p.current.is_none());
        let least = p.hands.iter().map(|&i| p.reporters[i].asked).min().unwrap();
        let v = press::call_on(&world, &mut c, id, None).unwrap();
        let p = v.conv.presser.unwrap();
        assert_eq!(p.asker().unwrap().asked, least + 1, "whoever has asked least is next");
    }
    let p = presser(&c, id);
    assert!(p.reporters.iter().all(|r| r.asked > 0 || p.reporters.len() > usize::from(p.planned)));
    assert_eq!(noticed(&c, id), 0);
    answer(&world, &mut c, id);
    let over = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    assert!(!over.open && !over.walked_out, "a conference that runs to its end is no walkout");
}

#[test]
fn a_fair_round_is_never_held_against_the_manager() {
    let (world, mut c, id) = conference(62);
    loop {
        answer(&world, &mut c, id);
        let p = presser(&c, id);
        // The last in line every time, but always somebody new.
        let Some(&by) = p.hands.iter().filter(|&&i| p.reporters[i].asked == 0).last() else { break };
        press::call_on(&world, &mut c, id, Some(by)).unwrap();
    }
    assert_eq!(noticed(&c, id), 0);
}

#[test]
fn passing_over_the_same_people_is_noticed_once() {
    let (world, mut c, id) = conference(63);
    // One friend with all the questions, and the others wait.
    let conv = c.talk.conversations.iter_mut().find(|x| x.id == id).unwrap();
    let p = conv.presser.as_mut().unwrap();
    p.planned = 8;
    let friend = p.current.as_ref().unwrap().by;
    let spare = p.queue[0].clone();
    p.queue.retain(|q| q.by != friend);
    let others: Vec<usize> = (0..p.reporters.len()).filter(|&i| i != friend && p.queue.iter().any(|q| q.by == i)).collect();
    assert!(!others.is_empty());
    for _ in 0..6 {
        p.queue.push(press::Question { by: friend, ..spare.clone() });
    }
    for r in &mut p.reporters {
        r.style = Style::Hostile;
    }
    let trust = |c: &Career, w: &World, p: &Presser, i: usize| relations::get(w, c, Who::Journalist(p.reporters[i].id), Who::User).trust;
    let p = presser(&c, id);
    let (heat, before): (i32, Vec<i8>) = (p.heat, others.iter().map(|&i| trust(&c, &world, &p, i)).collect());
    let mut heats = vec![];
    for _ in 0..5 {
        answer(&world, &mut c, id);
        press::call_on(&world, &mut c, id, Some(friend)).unwrap();
        heats.push(presser(&c, id).heat);
    }
    assert_eq!(noticed(&c, id), 1, "one line for all of them, and only once");
    assert_eq!(heats[0], heat, "the first time nobody minds");
    assert!(heats[1] <= (heat + 1).min(10) && heats[4] == heats[1], "the room heats up once: {heat} {heats:?}");
    let p = presser(&c, id);
    for (k, &i) in others.iter().enumerate() {
        assert!(p.reporters[i].snubbed);
        assert_eq!(trust(&c, &world, &p, i), before[k] - press::SNUB_TRUST() as i8);
    }
}
