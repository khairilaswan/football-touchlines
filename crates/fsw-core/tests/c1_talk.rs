//! Integration tests covering C1 conversation, meeting, and press fixes.

use fsw_core::career::agenda::{self, Booking, Kind as Meet, Place, Slot};
use fsw_core::career::{self, Career, Seat};
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Approach, Kind, NpcReply, Opening};
use fsw_core::talk::{comms, press, relations, Who};
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.competitions.iter().find(|c| c.tier == Some(2)).unwrap().club_ids[0];
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (world, c)
}

fn scheduled_team_meeting(world: &mut World, c: &mut Career) -> u32 {
    agenda::go(world, c, Place::TrainingGround).unwrap();
    let today = c.date;
    let b = Booking {
        kind: Meet::TeamMeeting,
        date: today,
        slot: Slot::Morning,
        invitees: None,
        urgent: true,
        auto: false,
        club: None,
        minute: None,
        now: true,
    };
    let id = agenda::book(world, c, b).unwrap();
    agenda::open_meeting(world, c, id).unwrap()
}

#[test]
fn c1_1_tone_prefix_stripped_in_meetings_and_press() {
    let (mut world, mut c) = setup(41);
    let id = scheduled_team_meeting(&mut world, &mut c);
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    let room = conv.room.clone().unwrap();
    let other = room.members.iter().find(|m| m.who != room.lead).unwrap().clone();
    let markup = format!(
        "[Tone: calm] @[{}]({}) how are the legs?",
        other.name,
        match other.who {
            Who::Player(p) => format!("player:{p}"),
            _ => unreachable!(),
        }
    );
    let v = chat::apply_led_with_tone(&world, &mut c, id, &markup, None, None, false, Some("calm")).unwrap();
    assert_eq!(v.conv.room.as_ref().unwrap().addressed, Some(other.who), "tone prefix must not break @mention routing");
    let user_turn = v.conv.turns.iter().rev().find(|t| t.user).unwrap();
    assert!(!user_turn.text.contains("[Tone:"), "user bubble text must not retain raw [Tone:] prefix");

    // Follow-up with legacy [Tone:] prefix still preserves flow to the same speaker.
    let v2 = chat::apply_led_with_tone(&world, &mut c, id, "[Tone: calm] why?", None, None, false, None).unwrap();
    assert_eq!(v2.conv.room.as_ref().unwrap().addressed, Some(other.who), "short follow-up stays with the same speaker");

    // Press conference also strips [Tone:] prefix cleanly.
    let pid = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let pv = chat::apply_led_with_tone(&world, &mut c, pid, "[Tone: assertive] We played well today.", None, None, false, None).unwrap();
    let p_user = pv.conv.turns.iter().rev().find(|t| t.user).unwrap();
    assert!(!p_user.text.contains("[Tone:"), "press turn must not retain [Tone:] prefix");
}

#[test]
fn c1_4_vacation_registers_real_leave_and_jaded_stays_normalized() {
    let (world, mut c) = setup(42);
    let pid = world.squad(c.club_id).next().unwrap().id;
    c.players.entry(pid).or_default().condition = 0.70;
    c.training.players.entry(pid).or_default().jaded = 0.50;

    let id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();

    // Extra training nudges jaded by +0.04 on the 0.0..=1.0 scale (not +4.0).
    chat::apply_led_with_tone(&world, &mut c, id, "Stay late for extra training on finishing.", None, None, false, Some("assertive")).unwrap();
    let jaded_after_train = c.training.players.get(&pid).unwrap().jaded;
    assert!(jaded_after_train > 0.50 && jaded_after_train <= 0.60, "jaded should rise slightly on 0..1 scale, got {jaded_after_train}");

    // Granting vacation via chat directive must register real leave and block repeat spam.
    chat::apply_led_with_tone(&world, &mut c, id, "Take a vacation for a few days to rest.", None, None, false, Some("encouraging")).unwrap();
    assert!(comms::on_leave(&c, pid), "vacation directive must register actual leave");
    let cond_after_first = c.players.get(&pid).unwrap().condition;
    let jaded_after_first = c.training.players.get(&pid).unwrap().jaded;
    assert!(jaded_after_first >= 0.0 && jaded_after_first < jaded_after_train);

    // Repeating vacation directive while already on leave must NOT double-heal.
    chat::apply_led_with_tone(&world, &mut c, id, "Go take another vacation right now.", None, None, false, Some("encouraging")).unwrap();
    let cond_after_second = c.players.get(&pid).unwrap().condition;
    assert!((cond_after_second - cond_after_first).abs() < 0.001, "already on leave: cannot spam vacation heal");
}

#[test]
fn c1_5_adhoc_team_chat_opens_as_room_with_briefing() {
    let (world, mut c) = setup(43);
    let id = chat::start_with(&world, &mut c, Kind::Team, Opening::default_for(Kind::Team)).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    let view = chat::view(&world, &c, &conv);
    let room = view.conv.room.as_ref().expect("ad-hoc Kind::Team should open as a multi-person Room");
    assert!(room.members.len() >= 2, "ad-hoc team meeting should include multiple participants");
    assert!(!view.briefing.is_empty(), "team meeting should include assistant briefing lines");
}

#[test]
fn c1_6_per_member_caps_allow_moving_second_member_in_room() {
    let (mut world, mut c) = setup(44);
    let id = scheduled_team_meeting(&mut world, &mut c);
    let room = c.talk.conversations.iter().find(|x| x.id == id).unwrap().room.clone().unwrap();
    let m1 = room.members[0].who;
    let m2 = room.members[1].who;

    // Max out m1's per-member trust cap via AI-led verdicts.
    chat::pin(&world, &mut c, id, Some(m1)).unwrap();
    for _ in 0..4 {
        let reply = NpcReply {
            reply: "Appreciate that, boss.".into(),
            tone: Some("pleased".into()),
            aside: None,
            question: None,
            intent: None,
            pace: None,
            changes: Some(serde_json::json!({ "trust": 3, "respect": 2, "morale": 4 })),
        };
        chat::apply_led_with_tone(&world, &mut c, id, "Great work lately.", Some(Approach::Praise), Some(reply), true, Some("encouraging")).unwrap();
    }

    // Switch to m2: m2 must still be able to gain trust despite m1 hitting their cap.
    let before_m2 = relations::get(&world, &c, m2, Who::User).trust;
    chat::pin(&world, &mut c, id, Some(m2)).unwrap();
    let reply_m2 = NpcReply {
        reply: "Thanks gaffer, means a lot.".into(),
        tone: Some("pleased".into()),
        aside: None,
        question: None,
        intent: None,
        pace: None,
        changes: Some(serde_json::json!({ "trust": 3, "respect": 2, "morale": 4 })),
    };
    chat::apply_led_with_tone(&world, &mut c, id, "You have been brilliant too.", Some(Approach::Praise), Some(reply_m2), true, Some("encouraging")).unwrap();
    let after_m2 = relations::get(&world, &c, m2, Who::User).trust;
    assert!(after_m2 > before_m2, "second room member should not be blocked by first member's cap (before={before_m2}, after={after_m2})");
}

#[test]
fn c1_7_meeting_allows_multiple_agenda_items() {
    let (mut world, mut c) = setup(45);
    let id = scheduled_team_meeting(&mut world, &mut c);
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    let view = chat::view(&world, &c, &conv);
    assert!(view.agenda_items.len() >= 2, "expected multiple available agenda items");
    let t1 = view.agenda_items[0].0;
    let t2 = view.agenda_items[1].0;

    agenda::raise(&mut world, &mut c, id, t1).unwrap();
    let conv_after_1 = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    let view_after_1 = chat::view(&world, &c, &conv_after_1);
    assert_eq!(conv_after_1.room.as_ref().unwrap().raised_topics.len(), 1);
    assert!(view_after_1.agenda_items.iter().any(|(t, _, _)| *t == t2), "second topic should still be raisable");

    agenda::raise(&mut world, &mut c, id, t2).unwrap();
    let conv_after_2 = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    assert_eq!(conv_after_2.room.as_ref().unwrap().raised_topics.len(), 2);
}

#[test]
fn c1_21_the_manager_calls_on_a_reporter_between_two_questions() {
    let (world, mut c) = setup(46);
    let pid = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let first = c.talk.conversations.iter().find(|x| x.id == pid).unwrap().presser.clone().unwrap();
    assert!(first.reporters.len() >= 2);
    let asker = first.current.as_ref().unwrap().by;
    let other = first.queue.iter().map(|q| q.by).find(|&by| by != asker).unwrap();

    // Somebody has the floor: the question stands.
    assert!(press::call_on(&world, &mut c, pid, Some(other)).is_err());

    chat::apply(&world, &mut c, pid, "We keep working.", None, None).unwrap();
    let hands = c.talk.conversations.iter().find(|x| x.id == pid).unwrap().presser.clone().unwrap();
    assert!(hands.current.is_none() && hands.hands.contains(&other), "the hands go up after the answer");
    let updated = press::call_on(&world, &mut c, pid, Some(other)).unwrap();
    let pr = updated.conv.presser.as_ref().unwrap();
    assert_eq!(pr.current.as_ref().unwrap().by, other);
    assert!(pr.hands.is_empty() && pr.asked == 2);
    assert!(press::call_on(&world, &mut c, pid, Some(asker)).is_err(), "one choice for each question");
}

#[test]
fn c1_23_two_player_mediation_opens_two_member_room() {
    let (world, mut c) = setup(47);
    let squad: Vec<_> = world.squad(c.club_id).take(2).map(|p| p.id).collect();
    assert_eq!(squad.len(), 2);

    let id = chat::start_mediation(&world, &mut c, squad[0], squad[1], Some("Clear the air")).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    let view = chat::view(&world, &c, &conv);
    let room = view.conv.room.as_ref().expect("mediation should create a Room");
    assert_eq!(room.members.len(), 2);
    assert_eq!(room.members[0].who, Who::Player(squad[0]));
    assert_eq!(room.members[1].who, Who::Player(squad[1]));
    assert!(!view.briefing.is_empty(), "mediation should include assistant briefing");
}

#[test]
fn audit_adhoc_team_meeting_has_and_raises_agenda() {
    let (mut world, mut c) = setup(49);
    let id = chat::start_with(&world, &mut c, Kind::Team, Opening::default_for(Kind::Team)).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    let view = chat::view(&world, &c, &conv);
    assert!(!view.agenda_items.is_empty(), "ad-hoc team meeting should offer agenda items");
    let topic = view.agenda_items[0].0;
    agenda::raise(&mut world, &mut c, id, topic).unwrap();
    let after = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    assert_eq!(after.room.as_ref().unwrap().raised_topics, vec![topic]);
}

#[test]
fn audit_meeting_action_attributes_focused_speaker() {
    let (mut world, mut c) = setup(50);
    let id = scheduled_team_meeting(&mut world, &mut c);
    let room = c.talk.conversations.iter().find(|x| x.id == id).unwrap().room.clone().unwrap();
    let target = room.members.iter().find(|m| m.who != room.lead && matches!(m.who, Who::Player(_))).unwrap().clone();

    chat::pin(&world, &mut c, id, Some(target.who)).unwrap();
    let done = fsw_core::talk::actions::perform(&world, &mut c, id, fsw_core::talk::actions::Action::GrantLeave { days: 3 }).unwrap();
    let last_npc = done.conversation.conv.turns.iter().rev().find(|t| !t.user).unwrap();
    assert_eq!(last_npc.speaker.as_deref(), Some(target.name.as_str()), "meeting action reply should be attributed to pinned speaker");
}

#[test]
fn audit_playing_time_promise_softens_live_negotiation() {
    let (world, mut c) = setup(51);
    let pid = world.squad(c.club_id).next().unwrap().id;
    let conv_id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    let neg_id = fsw_core::talk::negotiate::open(&world, &mut c, pid, Some(conv_id)).unwrap();
    let before_wage = c.talk.negotiations.iter().find(|n| n.id == neg_id).unwrap().ask.wage_weekly;

    chat::apply_led_with_tone(&world, &mut c, conv_id, "", Some(Approach::PromiseMinutes), None, false, Some("encouraging")).unwrap();
    let after_wage = c.talk.negotiations.iter().find(|n| n.id == neg_id).unwrap().ask.wage_weekly;
    assert!(after_wage < before_wage, "playing-time promise should soften active negotiation wage ask (before={before_wage}, after={after_wage})");
}

#[test]
fn audit_ai_led_language_directive_still_works() {
    let (world, mut c) = setup(52);
    let pid = world.squad(c.club_id).next().unwrap().id;
    let conv_id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    let reply = NpcReply {
        reply: "Sure boss, I will sign up for the language lessons.".into(),
        tone: Some("pleased".into()),
        aside: None,
        question: None,
        intent: None,
        pace: None,
        changes: Some(serde_json::json!({ "morale": 1 })),
    };
    chat::apply_led_with_tone(&world, &mut c, conv_id, "I want you to take a language class.", None, Some(reply), true, Some("encouraging")).unwrap();
    assert!(
        c.talk.language_courses.iter().any(|lc| lc.who == Who::Player(pid)),
        "language course natural directive must still work in AI-led mode"
    );
}
