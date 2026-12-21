//! Integration tests for the patience bar hybrid revision and conversation revamp features.

use fsw_core::career::agenda::{self, Place};
use fsw_core::career::{self, Career, Seat};
use fsw_core::model::{SquadRole, World};
use fsw_core::talk::chat::{self, Kind, NpcReply, Opening};
use fsw_core::talk::comms::{Method, Subject};
use fsw_core::talk::quick::{self, Resolution};
use fsw_core::talk::room;
use fsw_core::talk::{relations, Who};
use fsw_core::{generate, Pack};
use serde_json::json;

fn setup(seed: u64) -> (World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.competitions.iter().find(|c| c.tier == Some(2)).unwrap().club_ids[0];
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    agenda::go(&mut world, &mut c, Place::TrainingGround).unwrap();
    (world, c)
}

#[test]
fn working_session_staff_has_no_patience_countdown() {
    let (world, mut c) = setup(101);
    let staff_id = world.staff.iter().find(|s| s.club_id == Some(c.club_id)).unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Staff { staff: staff_id }).unwrap();
    let start_patience = c.talk.conversations.iter().find(|x| x.id == id).unwrap().patience;
    let v0 = chat::view(&world, &c, c.talk.conversations.iter().find(|x| x.id == id).unwrap());
    assert_eq!(v0.meter.as_ref().unwrap().mode, "working");
    assert_eq!(v0.meter.as_ref().unwrap().fill_pct, None);

    // 5 distinct collaborative free-text turns should not drain patience in a working session.
    let prompts = [
        "How is our midfield shape looking?",
        "Should we press higher on Saturday?",
        "What do you think of our right-back cover?",
        "How are the forwards looking in drills?",
        "Anything else we should tweak for the weekend?",
    ];
    for q in prompts {
        let v = chat::apply_led_with_tone(&world, &mut c, id, q, None, None, false, Some("auto")).unwrap();
        assert_eq!(v.conv.patience, start_patience, "working session should not drain patience on normal turns");
        assert_eq!(v.conv.strain, 0);
    }
}

#[test]
fn warm_wrap_up_costs_no_goodwill_and_avoids_short_talk_cliff() {
    assert!(!room::is_running_low(2, 4, 1, 0), "turn 1 of a short phone call must not warn running low");
    assert!(room::is_running_low(1, 4, 2, 0), "turn 2 at <= 25% should warn running low");
    assert!(room::is_running_low(4, 6, 1, 3), "high tension should warn even on turn 1");

    let (world, mut c) = setup(102);
    let pid = world.squad(c.club_id).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    // Simulate a friendly talk reaching the end of its natural time window.
    {
        let conv = c.talk.conversations.iter_mut().find(|x| x.id == id).unwrap();
        conv.patience = 1;
        conv.tension = -1;
    }
    let trust_before = relations::get(&world, &c, Who::Player(pid), Who::User).trust;
    let mood_before = c.talk.mood(pid);
    let ai = NpcReply {
        reply: "Yeah, makes sense boss.".into(),
        changes: Some(json!({ "patience": 0 })),
        ..Default::default()
    };
    let v = chat::apply_led_with_tone(&world, &mut c, id, "Sounds good, let's keep building on that.", None, Some(ai), true, Some("auto")).unwrap();
    assert_eq!(v.conv.state.as_deref(), Some("ready to wrap up"));
    assert_eq!(relations::get(&world, &c, Who::Player(pid), Who::User).trust, trust_before, "warm wrap-up must not dock trust");
    assert!(c.talk.mood(pid) >= mood_before, "warm wrap-up must not dock mood");
}

#[test]
fn auto_tone_resolution_and_delta_micro_reasons() {
    let (world, mut c) = setup(103);
    let pid = world.squad(c.club_id).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    c.talk.shift_mood(pid, -35);
    let id = chat::start_with(&world, &mut c, Kind::Player { player: pid }, Opening { method: Method::FaceToFace, subject: Subject::Performance, urgent: false, ..Default::default() }).unwrap();
    let v0 = chat::view(&world, &c, c.talk.conversations.iter().find(|x| x.id == id).unwrap());
    assert_eq!(v0.conv.resolution, Resolution::Open);

    let ai = NpcReply {
        reply: "Fair enough, gaffer — I'll prove myself on Saturday.".into(),
        changes: Some(json!({ "morale": 3, "relationship": 2, "resolved": "settled" })),
        ..Default::default()
    };
    let v1 = chat::apply_led_with_tone(&world, &mut c, id, "You're starting Saturday, show me what you've got.", None, Some(ai), true, Some("auto")).unwrap();
    let user_turn = v1.conv.turns.iter().rev().find(|t| t.user).unwrap();
    assert_eq!(user_turn.tone, None, "auto tone should not stamp a manual tone pill");
    let npc_turn = v1.conv.turns.iter().rev().find(|t| !t.user).unwrap();
    assert!(!npc_turn.deltas.is_empty());
    assert_eq!(npc_turn.deltas.len(), npc_turn.delta_reasons.len(), "every delta pill should have a micro-reason");
    assert_eq!(v1.conv.resolution, Resolution::Settled);
    assert!(v1.unheard.is_empty(), "settled 1-on-1 should clear unheard warning");
}

#[test]
fn standing_card_priorities_and_bring_into_room() {
    let (world, mut c) = setup(104);
    let pid = world.squad(c.club_id).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    let staff_id = world.staff.iter().find(|s| s.club_id == Some(c.club_id)).unwrap().id;
    relations::adjust(&mut c, Who::Player(pid), Who::User, 25, 20, 0);

    let id = chat::start_with(&world, &mut c, Kind::Player { player: pid }, Opening { method: Method::FaceToFace, subject: Subject::Contract, urgent: false, ..Default::default() }).unwrap();
    let v0 = chat::view(&world, &c, c.talk.conversations.iter().find(|x| x.id == id).unwrap());
    assert!(v0.standing.is_some());
    assert!(!v0.priorities.is_empty(), "contract player talk should expose priorities");
    assert!(!v0.bring_in.is_empty(), "open chat should expose bring-in candidates");

    // Seamless "+ Bring into room" promotes 1-on-1 into a live Room.
    let v1 = chat::bring_into_room(&world, &mut c, id, Who::Staff(staff_id)).unwrap();
    let room = v1.conv.room.as_ref().expect("1-on-1 should promote to a room");
    assert_eq!(room.members.len(), 2);
    assert!(room.members.iter().any(|m| m.who == Who::Player(pid)));
    assert!(room.members.iter().any(|m| m.who == Who::Staff(staff_id)));
}

#[test]
fn confidentiality_quick_word_and_micro_encounters() {
    let (world, mut c) = setup(105);
    let pid = world.squad(c.club_id).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    let v = chat::set_confidential(&world, &mut c, id, true).unwrap();
    assert!(v.conv.confidential);

    // Async Quick Word: instant reply, zero diary time, daily diminishing returns.
    let presets = quick::quick_word_presets(&world, &c, Who::Player(pid));
    assert!(!presets.is_empty());
    let q1 = quick::apply_quick_word(&world, &mut c, Who::Player(pid), "Great shift out there!", None).unwrap();
    assert!(!q1.reply.is_empty());
    assert!(!q1.deltas.is_empty());
    let q2 = quick::apply_quick_word(&world, &mut c, Who::Player(pid), "Great shift again!", None).unwrap();
    assert!(q2.note.is_some(), "second quick word same day should note diminishing returns");

    // Tunnel micro-encounter: brief 2-exchange chat with micro mode and no countdown bar.
    let encs = quick::tunnel_encounters(&world, &c, Some(pid), None, None, true, false);
    assert_eq!(encs.len(), 1);
    let mid = chat::start_micro_encounter(&world, &mut c, &encs[0]).unwrap();
    let mv0 = chat::view(&world, &c, c.talk.conversations.iter().find(|x| x.id == mid).unwrap());
    assert!(mv0.conv.micro);
    assert_eq!(mv0.meter.as_ref().unwrap().mode, "micro");
    let mv1 = chat::apply_led_with_tone(&world, &mut c, mid, "Top shift today, proud of you.", None, None, false, Some("auto")).unwrap();
    assert!(mv1.conv.open, "still open after 1st turn");
    let mv2 = chat::apply_led_with_tone(&world, &mut c, mid, "Enjoy your evening.", None, None, false, Some("auto")).unwrap();
    assert!(!mv2.conv.open, "micro-encounter wraps up cleanly on 2nd turn");
}

#[test]
fn explicit_walk_out_and_bring_in_preserves_caps() {
    let (world, mut c) = setup(106);
    let pid = world.squad(c.club_id).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    let staff_id = world.staff.iter().find(|s| s.club_id == Some(c.club_id)).unwrap().id;

    // 1. Explicit AI walk_out must NOT be downgraded into WarmWrap.
    let id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    let ai_walk = NpcReply {
        reply: "I'm done talking about this.".into(),
        changes: Some(json!({ "close": "walk_out" })),
        ..Default::default()
    };
    let v = chat::apply_led_with_tone(&world, &mut c, id, "Then find another club.", None, Some(ai_walk), true, Some("auto")).unwrap();
    assert!(!v.conv.open);
    assert!(v.conv.ended_by_them);
    assert_ne!(v.conv.state.as_deref(), Some("ready to wrap up"), "explicit walk_out must not become WarmWrap");

    // 2. Bringing a player into a staff working session flips working_session off and preserves original caps.
    let sid = chat::start(&world, &mut c, Kind::Staff { staff: staff_id }).unwrap();
    let ai_rel = NpcReply {
        reply: "Agreed, boss — I like that setup.".into(),
        changes: Some(json!({ "relationship": 2 })),
        ..Default::default()
    };
    let _ = chat::apply_led_with_tone(&world, &mut c, sid, "Great work on the set-piece prep.", None, Some(ai_rel), true, Some("auto")).unwrap();
    let v_room = chat::bring_into_room(&world, &mut c, sid, Who::Player(pid)).unwrap();
    assert!(!v_room.conv.working_session, "staff + player room is no longer a staff-only working session");
    let orig = v_room.conv.room.as_ref().unwrap().members.iter().find(|m| m.who == Who::Staff(staff_id)).unwrap();
    assert!(!orig.ai_moved.is_empty(), "original participant's per-chat verdict totals must carry over");
}

