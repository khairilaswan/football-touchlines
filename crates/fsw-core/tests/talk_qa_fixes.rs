//! Regression tests covering all 9 items from the Local LLM Talk Engine QA Report.

use fsw_core::career::{self, Career, Seat};
use fsw_core::model::{Position, StaffRole, World};
use fsw_core::talk::chat::{self, Kind, NpcReply};
use fsw_core::talk::comms::CommitKind;
use fsw_core::talk::{grounding, memory, room, screen, voice, Who};
use fsw_core::{generate, Pack};
use serde_json::json;

fn start(seed: u64) -> (World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (world, c)
}

fn assistant_staff(world: &World, c: &Career) -> u32 {
    world
        .club_staff(c.club_id)
        .find(|s| s.role == StaffRole::AssistantManager)
        .or_else(|| world.club_staff(c.club_id).next())
        .unwrap()
        .id
}

fn a_player(world: &World, c: &Career) -> u32 {
    world.squad(c.club_id).next().unwrap().id
}

fn a_goalkeeper(world: &World, c: &Career) -> u32 {
    world
        .squad(c.club_id)
        .find(|p| p.position == Position::GK)
        .unwrap_or_else(|| world.squad(c.club_id).next().unwrap())
        .id
}

fn reply(text: &str, changes: serde_json::Value) -> NpcReply {
    NpcReply { reply: text.into(), changes: Some(changes), ..NpcReply::default() }
}

// =========================================================================
// P0 #1 — Roster Hallucination & Match Confabulation
// =========================================================================

#[test]
fn p0_1_roster_injected_and_unknown_player_fact_checked() {
    let (world, mut c) = start(101);
    let asst = assistant_staff(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();

    // Nonexistent player name ("Marcus Sterling") must be flagged before prompt build.
    let unknowns = grounding::unknown_person_mentions(&world, &c, "Is Marcus Sterling fit for tomorrow?");
    assert!(unknowns.iter().any(|u| u.contains("Sterling")), "unknowns={unknowns:?}");

    // Real squad player must NOT be flagged as unknown, and should be auto-briefed.
    let real = world.squad(c.club_id).next().unwrap();
    let real_name = real.person.full_name();
    let real_unknowns = grounding::unknown_person_mentions(&world, &c, &format!("How did {real_name} train today?"));
    assert!(real_unknowns.is_empty(), "real player flagged: {real_unknowns:?}");
    let plain_mentions = grounding::plain_text_club_mentions(&world, &c, &format!("How did {real_name} train today?"));
    assert!(plain_mentions.iter().any(|m| m.id == real.id), "plain_mentions={plain_mentions:?}");

    // Staff prompt must include full squad roster and explicit fact check for fake player.
    let plan = chat::prepare_led(&world, &c, id, "How did Marcus Sterling look for us?", None, 1, true).unwrap();
    assert!(plan.prompt.system.contains("Full squad roster"), "missing roster in:\n{}", plan.prompt.system);
    assert!(
        plan.prompt.system.contains("Fact check: There is NO player or staff member named 'Marcus Sterling'"),
        "missing fact check in:\n{}",
        plan.prompt.system
    );

    // Grounding check #6 rejects affirmative confabulation, allows plain denial.
    let bad_issue = grounding::matchday_issue(
        &world,
        &c,
        &plan.prompt.system,
        "Sterling looked a bit flat in the final third on the wing.",
    );
    assert!(bad_issue.is_some(), "should catch confabulated critique of nonexistent player");

    let honest_denial = grounding::matchday_issue(
        &world,
        &c,
        &plan.prompt.system,
        "Marcus Sterling? We don't have anyone by that name in our squad, boss.",
    );
    assert!(honest_denial.is_none(), "honest denial should pass: {honest_denial:?}");
}

// =========================================================================
// P0 #2 — Inverted Promise Direction + Raw snake_case Leak (Option 2A)
// =========================================================================

#[test]
fn p0_2_player_directive_not_promise_and_no_snake_case_leak() {
    let (world, mut c) = start(102);
    let p = a_player(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Player { player: p }).unwrap();

    // Non-film chat must NOT offer coaching_imprint in prompt instructions.
    let plan = chat::prepare_led(&world, &c, id, "You need to track back every single time.", None, 1, true).unwrap();
    assert!(
        !plan.prompt.system.contains("coaching_imprint"),
        "non-film chat should not expose coaching_imprint"
    );

    // Even if a local model still emits "promise": "track_back", it must NEVER create a
    // manager-to-player Promise or leak raw "track_back" anywhere.
    let v = chat::apply_led(
        &world,
        &mut c,
        id,
        "You need to track back every single time.",
        None,
        Some(reply("Fine, boss. I'll put the shift in.", json!({"morale": -2, "promise": "track_back"}))),
        true,
    )
    .unwrap();

    assert!(
        c.talk.comms.commitments.iter().all(|cm| cm.kind != CommitKind::Promise),
        "directive should never log a manager-to-player promise: {:?}",
        c.talk.comms.commitments
    );
    let note = v.conv.turns.last().and_then(|t| t.note.as_deref()).unwrap_or("");
    assert!(!note.contains("track_back"), "raw snake_case leaked in note: {note}");
    assert!(note.to_lowercase().contains("track back"), "expected humanized note: {note}");
    assert!(
        v.conv.log.iter().all(|l| !l.text.contains("track_back") && l.kind != chat::LogKind::Promise),
        "raw snake_case or bogus promise in log: {:?}",
        v.conv.log
    );

    // Memories also humanize legacy snake_case tokens cleanly.
    let humanized = memory::humanize_snake_tokens("you said: track_back");
    assert!(!humanized.contains("track_back") && humanized.contains("track back"), "humanized={humanized}");
    let standing = v.standing.as_ref().unwrap();
    assert!(standing.memories.iter().all(|m| !m.contains("track_back")), "memories={:?}", standing.memories);
    assert!(standing.promises.is_empty(), "promises={:?}", standing.promises);

    // Option 2A: untrackable free-text promise catch-all does NOT create a bogus 60-day promise.
    let _ = chat::apply_led(
        &world,
        &mut c,
        id,
        "Let's keep our heads up.",
        None,
        Some(reply("Sure boss.", json!({"morale": 1, "promise": "vague_untrackable_vibe"}))),
        true,
    )
    .unwrap();
    assert!(c.talk.comms.commitments.is_empty(), "untrackable catch-all should be skipped");
}

// =========================================================================
// P0 #3 — SuggestedTactic Card (Option 1B) & Playing-Time Intent Detection
// =========================================================================

#[test]
fn p0_3_staff_suggest_tactic_card_and_apply_mutation() {
    let (world, mut c) = start(103);
    let asst = assistant_staff(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();

    let msg = "Switch to a high-pressing 4-3-3 and set our training focus to tactical prep.";
    let plan = chat::prepare_led(&world, &c, id, msg, None, 1, true).unwrap();
    assert!(plan.prompt.system.contains("suggest_tactic"), "tactical staff should see suggest_tactic");
    assert!(plan.prompt.system.contains("CANNOT silently edit the club's formation"), "missing honest boundary");

    // Even if model only emits training_adjust and omits formation in suggest_tactic,
    // Option 1B safety net surfaces a clickable SuggestedTactic card with 4-3-3 + High press.
    let v = chat::apply_led(
        &world,
        &mut c,
        id,
        msg,
        None,
        Some(reply(
            "I've updated tomorrow's training to tactical shape and queued the 4-3-3 high press card for you.",
            json!({"training_adjust": "tactical"}),
        )),
        true,
    )
    .unwrap();

    let sug = v.conv.turns.last().unwrap().suggested_tactic.clone().expect("expected clickable SuggestedTactic card");
    assert_eq!(sug.formation.as_deref(), Some("4-3-3"));
    assert_eq!(sug.style.as_deref(), Some("High press"));

    // Clicking Apply executes real tactic mutation and records it in the log.
    let summary = chat::apply_suggested_tactic(&world, &mut c, Some(id), &sug).unwrap();
    assert!(summary.contains("4-3-3"), "summary={summary}");
    let club_tactic = &c.clubs[&c.club_id].tactic;
    assert_eq!(club_tactic.formation, "4-3-3");
    assert_eq!(club_tactic.style.as_deref(), Some("High press"));
    assert!(club_tactic.instructions.pressing >= 80);

    // Training adjustment must also be recorded in the staff member's memories.
    let staff_mems = c.talk.memory.of(Who::Staff(asst));
    assert!(
        staff_mems.iter().any(|m| m.t.contains("Tactical Shape")),
        "expected Tactical Shape memory, got: {staff_mems:?}"
    );
}

#[test]
fn p0_3_playing_time_promise_detected_from_natural_offer_and_rejects_goalkeeper_goal_trap() {
    let (world, mut c) = start(104);
    let gk = a_goalkeeper(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Player { player: gk }).unwrap();

    // Goalkeeper trap: conditional goal offer must NOT trigger playing-time promise.
    let v1 = chat::apply_led(
        &world,
        &mut c,
        id,
        "Score 10 goals and I'll give you a new contract.",
        None,
        Some(NpcReply {
            reply: "Boss, I'm the goalkeeper. I don't score goals.".into(),
            tone: Some("evasive".into()),
            changes: Some(json!({"happiness": -2})),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();
    assert!(!v1.conv.promised, "goal trap must not log a promise");
    // P2 #9: sarcastic goalkeeper refusal tagged "evasive" should remap to "annoyed".
    assert_eq!(v1.conv.turns.last().unwrap().tone.as_deref(), Some("annoyed"));

    // Clear unconditional offer ("Start you in the next 3 matches") MUST log a promise even if model omits `promise`.
    let v2 = chat::apply_led(
        &world,
        &mut c,
        id,
        "Start you in the next 3 matches.",
        None,
        Some(reply("Appreciate the backing, boss. I'll be ready.", json!({"morale": 2}))),
        true,
    )
    .unwrap();
    assert!(v2.conv.promised, "expected playing-time promise to fire");
    assert!(
        c.talk.comms.commitments.iter().any(|cm| cm.kind == CommitKind::Promise && cm.text.starts_with("More football") && cm.text.contains('3')),
        "commitments={:?}",
        c.talk.comms.commitments
    );
}

// =========================================================================
// P1 #4 — Chat History Speaker-Identity Integrity on Room Target Switch
// =========================================================================

#[test]
fn p1_4_opener_retains_original_speaker_when_bringing_second_npc_into_room() {
    let (world, mut c) = start(105);
    let asst = assistant_staff(&world, &c);
    let p = a_player(&world, &c);
    let asst_name = world.staff.iter().find(|s| s.id == asst).unwrap().person.full_name();

    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    let v0 = chat::view(&world, &c, c.talk.conversations.iter().find(|x| x.id == id).unwrap());
    assert_eq!(v0.conv.turns[0].speaker.as_deref(), Some(asst_name.as_str()));
    assert_eq!(v0.conv.turns[0].speaker_who, Some(Who::Staff(asst)));

    // Bring player into room and switch focus to player.
    let v1 = chat::bring_into_room(&world, &mut c, id, Who::Player(p)).unwrap();
    let v2 = chat::pin(&world, &mut c, id, Some(Who::Player(p))).unwrap();
    assert_eq!(v1.conv.turns[0].speaker.as_deref(), Some(asst_name.as_str()));
    assert_eq!(v1.conv.turns[0].speaker_who, Some(Who::Staff(asst)));
    assert_eq!(v2.conv.turns[0].speaker.as_deref(), Some(asst_name.as_str()));
    assert_eq!(v2.conv.turns[0].speaker_who, Some(Who::Staff(asst)));
}

// =========================================================================
// P1 #5 — Deduplicated Memories & Room Base Topic
// =========================================================================

#[test]
fn p1_5_no_duplicate_memories_on_close_and_ai_summary_and_no_first_word_collision() {
    let (world, mut c) = start(106);
    let asst = assistant_staff(&world, &c);
    let p = a_player(&world, &c);

    // Distinct memories starting with "a " must NOT collide and bump `n` to x2/x3.
    memory::remember(&mut c, Who::Staff(asst), memory::Kind::Talk, &[Who::User], "a talk about tactics", 1, 3);
    memory::remember(&mut c, Who::Staff(asst), memory::Kind::Talk, &[Who::User], "a talk about transfers", 1, 3);
    let mems = c.talk.memory.of(Who::Staff(asst));
    assert_eq!(mems.len(), 2, "distinct talks starting with 'a' must not merge: {mems:?}");
    assert!(mems.iter().all(|m| m.n == 0), "counts should remain 0 (x1): {mems:?}");

    // Closing a room meeting + applying AI summary twice must yield ONE deduplicated memory,
    // and room topic uses base kind (Staff -> "the team"), NOT active target ("his situation").
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    let _ = chat::bring_into_room(&world, &mut c, id, Who::Player(p)).unwrap();
    let _ = chat::apply_led(&world, &mut c, id, "Let's tighten up our defensive shape.", None, Some(reply("Agreed, boss.", json!({"morale": 1}))), true).unwrap();
    let _ = chat::apply_led(&world, &mut c, id, "Good, let's drill it tomorrow.", None, Some(reply("Will do, boss.", json!({"morale": 1}))), true).unwrap();
    let _ = chat::finish(&world, &mut c, id).unwrap();

    let staff_mems_before = c.talk.memory.of(Who::Staff(asst)).to_vec();
    assert!(
        staff_mems_before.iter().all(|m| !m.t.contains("his situation")),
        "staff should not log 'his situation' for a staff-initiated room: {staff_mems_before:?}"
    );

    assert!(chat::summary_prompt(&world, &c, id).is_some());
    chat::apply_ai_summary(&world, &mut c, id, "Agreed to tighten defensive discipline together.");
    // Second summary application must be ignored (ai_summarised guard).
    assert!(chat::summary_prompt(&world, &c, id).is_none());
    chat::apply_ai_summary(&world, &mut c, id, "Agreed to tighten defensive discipline together.");

    let src_key = format!("conv:{id}");
    let staff_conv_mems: Vec<_> = c
        .talk
        .memory
        .of(Who::Staff(asst))
        .iter()
        .filter(|m| m.src.as_deref() == Some(src_key.as_str()))
        .collect();
    assert_eq!(staff_conv_mems.len(), 1, "expected 1 conv memory, got: {staff_conv_mems:?}");
    assert_eq!(staff_conv_mems[0].n, 0, "summary must replace in-place without bumping repeat count");
}

// =========================================================================
// P1 #6 — Player Trait Pushback & Manager Selection Agency
// =========================================================================

#[test]
fn p1_6_player_prompt_anchors_manager_agency_and_negative_traits() {
    let (mut world, mut c) = start(107);
    let pid = a_player(&world, &c);
    {
        let pl = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        pl.hidden.personality.professionalism = 20;
        pl.hidden.personality.loyalty = 20;
    }
    let id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    let plan = chat::prepare_led(&world, &c, id, "I expect you to put the team first.", None, 1, true).unwrap();
    assert!(
        plan.prompt.system.contains("IS your manager — they pick the starting XI"),
        "missing manager selection agency anchor:\n{}",
        plan.prompt.system
    );
    assert!(
        plan.prompt.system.to_lowercase().contains("casual streak"),
        "missing negative-trait pushback cue for low professionalism:\n{}",
        plan.prompt.system
    );
    assert!(
        plan.prompt.system.to_lowercase().contains("self-interested"),
        "missing negative-trait pushback cue for low loyalty:\n{}",
        plan.prompt.system
    );
}

// =========================================================================
// P1 #7 — Multi-NPC 1-Hop Handoff & No Canned Aside in AI-Led Mode
// =========================================================================

#[test]
fn p1_7_handoff_detects_direct_question_and_ai_led_skips_canned_aside() {
    let (world, mut c) = start(108);
    let asst = assistant_staff(&world, &c);
    let pid = a_player(&world, &c);
    let pname = world.player(pid).unwrap().person.first_name.clone();
    let asst_name = world.staff.iter().find(|s| s.id == asst).unwrap().person.first_name.clone();

    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    let _ = chat::bring_into_room(&world, &mut c, id, Who::Player(pid)).unwrap();
    let _ = chat::pin(&world, &mut c, id, Some(Who::Staff(asst))).unwrap();

    // In AI-led mode, when the model returns aside: None, NO canned template aside should fire.
    let v = chat::apply_led(
        &world,
        &mut c,
        id,
        &format!("{asst_name}, tell {pname} he needs to work harder defensively."),
        None,
        Some(reply(&format!("Look, {pname}, you need to track back. Are you happy with it?"), json!({"morale": 0}))),
        true,
    )
    .unwrap();
    assert!(
        v.conv.turns.iter().all(|t| t.tone.as_deref() != Some("aside") || t.by_ai),
        "canned non-AI aside leaked in AI-led mode: {:?}",
        v.conv.turns
    );

    // 1-hop handoff detects Tyler directly asking Kamani a question!
    let next = chat::handoff_target(
        &world,
        &c,
        id,
        &format!("{asst_name}, tell {pname} he needs to work harder defensively."),
        &format!("Look, {pname}, you need to track back. Are you happy with it?"),
    );
    assert_eq!(next, Some(Who::Player(pid)), "expected 1-hop handoff to player");

    // Preparing and applying the handoff appends the second NPC's turn cleanly without duplicating user turn.
    let hplan = chat::prepare_handoff(&world, &c, id, Who::Player(pid), None).unwrap();
    assert!(hplan.led);
    let user_turns_before = c.talk.conversations.iter().find(|x| x.id == id).unwrap().turns.iter().filter(|t| t.user).count();
    let hv = chat::apply_handoff(
        &world,
        &mut c,
        id,
        Who::Player(pid),
        reply("Alright, I hear you both. I'll stay switched on.", json!({"morale": -1})),
        None,
    )
    .unwrap();
    let user_turns_after = hv.conv.turns.iter().filter(|t| t.user).count();
    assert_eq!(user_turns_before, user_turns_after, "handoff must not duplicate user turn");
    assert_eq!(hv.conv.turns.last().unwrap().speaker_who, Some(Who::Player(pid)));

    // Verify analytical aside line moved out of general aside_support pool.
    for seed in 0..30u64 {
        let line = room::aside_line("aside_support", seed);
        assert!(
            !line.contains("The numbers say the same"),
            "analytical line should not fire on general/discipline talks"
        );
    }
}

// =========================================================================
// P2 #8 — Catchphrase Suppression (Option 3A) & Anti-Meta UI Hint
// =========================================================================

#[test]
fn p2_8_catchphrase_suppressed_after_first_use_and_no_internal_tools_meta() {
    let v = voice::Voice {
        habit: "you often say 'to be fair'",
        humour: "dry humour",
        interest: "fishing",
        outlook: None,
    };
    let fresh = voice::line_for_conv(&v, &[]);
    assert!(fresh.contains("to be fair"), "first turn keeps catchphrase: {fresh}");
    let after_used = voice::line_for_conv(&v, &["To be fair, we need to sharpen up."]);
    assert!(!after_used.contains("to be fair"), "catchphrase should be suppressed once used: {after_used}");

    let (world, mut c) = start(109);
    let asst = assistant_staff(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    let hint = screen::prompt_hint(&world, conv);
    assert!(
        hint.contains("internal tools"),
        "screen prompt hint should explicitly forbid 'internal tools' meta-wording: {hint}"
    );
}
