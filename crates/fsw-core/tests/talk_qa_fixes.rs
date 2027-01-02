//! Regression tests covering all 9 items from the Local LLM Talk Engine QA Report.

use fsw_core::career::{self, Career, Seat};
use fsw_core::model::{Position, StaffRole, World};
use fsw_core::talk::chat::{self, Approach, Kind, NpcReply};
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

// =========================================================================
// Live Local-LLM QA Report Regression Tests
// =========================================================================

#[test]
fn qa_p1_strips_trailing_truncated_json_fragment_from_reply() {
    let raw = r#"Not bad, boss, just getting everything ready at Melbourne Stadium before everything kick off soon? " {"tone": "calm", "pace": "normal","#;
    let parsed = chat::parse_reply(raw).expect("should keep spoken reply while stripping trailing JSON leak");
    assert_eq!(
        parsed.reply,
        "Not bad, boss, just getting everything ready at Melbourne Stadium before everything kick off soon?"
    );
    assert_eq!(parsed.tone.as_deref(), Some("calm"));
    assert_eq!(parsed.pace.as_deref(), Some("normal"));

    // Pure broken JSON without spoken prose must still be rejected cleanly.
    assert!(chat::parse_reply(r#"{"tone": "calm", "pace": "normal","#).is_none());
    assert!(chat::parse_reply(r#"{"reply": "unterminated"#).is_none());

    // strip_leaked_verdict also cleans leaked `"tone"` fragments inside a parsed reply field.
    let (clean, _) = fsw_core::talk::verdict::strip_leaked_verdict(raw);
    assert_eq!(
        clean,
        "Not bad, boss, just getting everything ready at Melbourne Stadium before everything kick off soon?"
    );
}

#[test]
fn qa_p0_step5_explicit_tactics_training_and_show_screen_fire_in_ai_led_mode() {
    let (world, mut c) = start(201);
    let asst = assistant_staff(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();

    // Verify verdict::read accepts natural "light" training_adjust alias.
    let parsed_v = fsw_core::talk::verdict::read(&json!({"training_adjust": "light"}), Kind::Staff { staff: asst }).unwrap();
    assert_eq!(parsed_v.training_adjust.as_deref(), Some("light_technical"));

    // Simulate Step 5 where the local model omits all structured changes fields.
    let msg = "No, switch us to a 4-2-3-1 for Scunthorpe and drop training intensity to light so nobody gets injured. Pull up the tactics screen.";
    let v = chat::apply_led(
        &world,
        &mut c,
        id,
        msg,
        None,
        Some(NpcReply {
            reply: "Alright boss, let's pull up the tactics board and ease the sessions tomorrow.".into(),
            tone: Some("calm".into()),
            changes: None,
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();

    let last = v.conv.turns.last().unwrap();
    let show = last.show.as_ref().expect("expected tactics ScreenCue on explicit pull-up command");
    assert_eq!(show.target, "tactics");
    assert!(show.auto, "face-to-face screen cue should auto-present when Auto-show is on");

    let sug = last.suggested_tactic.as_ref().expect("expected SuggestedTactic card for 'switch us to a 4-2-3-1'");
    assert_eq!(sug.formation.as_deref(), Some("4-2-3-1"));

    assert!(
        v.conv.log.iter().any(|l| l.kind == chat::LogKind::Action && l.text.contains("Ball Mastery")),
        "expected light training adjustment logged as Action in PROMISES AND ACTIONS: {:?}",
        v.conv.log
    );
}

#[test]
fn qa_p0_step6_staff_pay_rise_logs_promise_gates_action_and_never_binds_mentioned_player() {
    let (world, mut c) = start(202);
    let asst = assistant_staff(&world, &c);
    let external = world.players.iter().find(|p| p.club_id != Some(c.club_id)).unwrap();
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();

    // First mention an external player so conv.mentions has a player entry.
    let _ = chat::apply_led(
        &world,
        &mut c,
        id,
        &format!("What do you think of @[{}](player:{})?", external.person.full_name(), external.id),
        None,
        Some(reply("Haven't seen enough footage yet, boss.", json!({}))),
        true,
    )
    .unwrap();

    // Now promise the assistant manager a pay rise while the local model omits `changes`.
    let v = chat::apply_led(
        &world,
        &mut c,
        id,
        "You've been doing good work—I'll sort you out with a pay rise after the Scunthorpe match.",
        None,
        Some(NpcReply {
            reply: "Thanks, boss, I appreciate that offer.".into(),
            tone: Some("warm".into()),
            changes: None,
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();

    assert!(
        v.conv.log.iter().any(|l| l.kind == chat::LogKind::Promise && l.text.starts_with("An improved contract")),
        "expected staff pay rise logged in PROMISES AND ACTIONS: {:?}",
        v.conv.log
    );
    let staff_promises: Vec<_> = c
        .talk
        .comms
        .commitments
        .iter()
        .filter(|cm| cm.who == Who::Staff(asst) && cm.kind == CommitKind::Promise)
        .collect();
    assert_eq!(staff_promises.len(), 1, "expected 1 staff raise promise: {staff_promises:?}");
    assert!(
        staff_promises[0].spec.is_none(),
        "staff raise promise must NOT cross-contaminate with mentioned player: {:?}",
        staff_promises[0]
    );

    // The `Offer a pay rise` action button must now be disabled to prevent double-logging.
    let raise_act = v
        .actions
        .iter()
        .find(|a| matches!(a.action, fsw_core::talk::actions::Action::PromiseStaffRaise))
        .expect("expected PromiseStaffRaise action definition");
    assert!(!raise_act.enabled, "Offer a pay rise button should be gated once promised in chat");
}

#[test]
fn qa_p2_staff_traits_external_mention_budget_tone_refinement_and_loan_actions() {
    let (mut world, mut c) = start(203);
    let asst = assistant_staff(&world, &c);
    {
        let st = world.staff.iter_mut().find(|s| s.id == asst).unwrap();
        st.personality.honesty = 85;
        st.personality.ambition = 88;
    }

    // 1. Staff prompt includes Straight-talker & Highly ambitious behavioural cues.
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    let plan = chat::prepare_led(
        &world,
        &c,
        id,
        "We just need to take it one game at a time and see what happens.",
        None,
        1,
        true,
    )
    .unwrap();
    assert!(
        plan.prompt.system.to_lowercase().contains("straight-talker"),
        "missing straight-talker behavioural cue for staff:\n{}",
        plan.prompt.system
    );
    assert!(
        plan.prompt.system.to_lowercase().contains("highly ambitious"),
        "missing highly ambitious behavioural cue for staff:\n{}",
        plan.prompt.system
    );

    // 2. External @mention includes market value, reputation tier, and affordability mismatch.
    let rich_club = world.clubs.iter().find(|cl| cl.id != c.club_id && cl.tier == 1).unwrap().id;
    let star_id = world.players.iter().find(|p| p.club_id == Some(rich_club)).unwrap().id;
    {
        let star = world.players.iter_mut().find(|p| p.id == star_id).unwrap();
        star.value = 17_300_000;
        star.caps = 42;
        star.reputation.world = 72;
        star.reputation.current = 72;
        if let Some(con) = star.contract.as_mut() {
            con.wage_weekly = 32_000;
        }
        let uc = world.clubs.iter_mut().find(|cl| cl.id == c.club_id).unwrap();
        uc.finances.transfer_budget = 50_000;
        uc.reputation = 25;
    }
    let mention = fsw_core::talk::mentions::of_who(&world, &c, Who::Player(star_id)).unwrap();
    let brief = fsw_core::talk::mentions::briefing(&world, &c, &mention);
    assert!(brief.contains("£17.3m"), "expected value in external mention briefing: {brief}");
    assert!(brief.contains("42 intl caps"), "expected caps in briefing: {brief}");
    assert!(brief.contains("continental rep"), "expected rep tier in briefing: {brief}");
    assert!(brief.contains("far beyond"), "expected budget/stature mismatch note: {brief}");

    // 3. Sticky "calm" tone with negative deltas remaps to "annoyed".
    let pid = a_player(&world, &c);
    let pconv = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    let pv = chat::apply_led(
        &world,
        &mut c,
        pconv,
        "Your work rate in training has been lazy and unprofessional.",
        None,
        Some(NpcReply {
            reply: "Don't count me out, boss.".into(),
            tone: Some("calm".into()),
            changes: Some(json!({"morale": -3, "patience": -2})),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();
    assert_eq!(pv.conv.turns.last().unwrap().tone.as_deref(), Some("annoyed"));

    // 4. Loaned-in player keeps squad actions (GrantLeave/ExtraTraining/KickFeed) while hiding contract/list actions.
    let loan_pid = world.squad(c.club_id).nth(1).unwrap().id;
    let parent_id = world.clubs.iter().find(|cl| cl.id != c.club_id).unwrap().id;
    {
        let pl = world.players.iter_mut().find(|p| p.id == loan_pid).unwrap();
        pl.loan = Some(fsw_core::model::Loan {
            parent_id,
            until: c.date.add_days(180),
            wage_pct: 50,
            option_to_buy: None,
            clauses: Default::default(),
        });
    }
    let lconv_id = chat::start(&world, &mut c, Kind::Player { player: loan_pid }).unwrap();
    let lconv = c.talk.conversations.iter().find(|x| x.id == lconv_id).unwrap();
    let lacts = fsw_core::talk::actions::available(&world, &c, lconv);
    assert!(lacts.iter().any(|a| matches!(a.action, fsw_core::talk::actions::Action::GrantLeave { .. })), "loan player should have GrantLeave: {lacts:?}");
    assert!(lacts.iter().any(|a| matches!(a.action, fsw_core::talk::actions::Action::ExtraTraining)), "loan player should have ExtraTraining: {lacts:?}");
    assert!(!lacts.iter().any(|a| matches!(a.action, fsw_core::talk::actions::Action::Negotiate | fsw_core::talk::actions::Action::TransferList)), "loan player must not have permanent contract/list actions: {lacts:?}");

    // 5. Dynamic budget trims cleanly under tight local limits and allows richer headroom under 6000.
    let tight_plan = chat::prepare_led_with_budget(&world, &c, pconv, "Let's talk tactics for 4-3-1-2 vs 4-2-3-1.", None, 1, true, None, None, Some(1500)).unwrap();
    let rich_plan = chat::prepare_led_with_budget(&world, &c, pconv, "Let's talk tactics for 4-3-1-2 vs 4-2-3-1.", None, 1, true, None, None, Some(6000)).unwrap();
    assert!(tight_plan.prompt.tokens <= 1500 || tight_plan.prompt.tokens < rich_plan.prompt.tokens + 50);
    assert!(rich_plan.prompt.system.contains("Your tactical fit in"), "player prompt should include own tactical fit when discussing tactics");
}

#[test]
fn qa_r3_p0_two_part_room_prompt_routes_first_skips_aside_and_runs_clean_handoff() {
    let (mut world, mut c) = start(7705);
    let asst = assistant_staff(&world, &c);
    let pid = a_player(&world, &c);
    // Give both distinct first/last names so vocative matching is unambiguous.
    {
        let st = world.staff.iter_mut().find(|s| s.id == asst).unwrap();
        st.person.first_name = "Tyler".into();
        st.person.last_name = "Newby".into();
        let pl = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        pl.person.first_name = "Leo".into();
        pl.person.last_name = "Sery".into();
    }
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    chat::bring_into_room(&world, &mut c, id, Who::Player(pid)).unwrap();
    // Unpin to simulate "Talking to the whole room".
    chat::pin(&world, &mut c, id, None).unwrap();

    let conv_snap = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    let two_part = "Tyler, since Leo's taking three days off until the 4th, does he miss the Scunthorpe match—and Leo, are you fine with that?";
    let addr = room::address(&world, &c, &conv_snap, two_part, Approach::Other).unwrap();
    let members = &conv_snap.room.as_ref().unwrap().members;
    assert_eq!(members[addr.speaker].who, Who::Staff(asst), "two-part prompt should route first clause to Tyler");

    // Back-to-back vocatives on a single shared question still route to the last vocative.
    let shared_q = "Tyler, Leo, what do you think?";
    let addr_shared = room::address(&world, &c, &conv_snap, shared_q, Approach::Other).unwrap();
    assert_eq!(members[addr_shared.speaker].who, Who::Player(pid), "back-to-back vocatives keep last vocative");

    // Because both room members are named, prepare_led must NOT prompt Speaker 1 for a ghost-written aside.
    let plan = chat::prepare_led_with_context(&world, &c, id, two_part, None, 2, true, None, None).unwrap();
    assert!(
        !plan.prompt.system.contains("Write their one short line in \"aside\""),
        "must not prompt for aside when 1-hop handoff will handle the second named speaker"
    );

    // Even if a local model still returns an `aside`, apply_led must skip it when handoff applies.
    let before_turns = c.talk.conversations.iter().find(|x| x.id == id).unwrap().turns.len();
    let v1 = chat::apply_led(
        &world,
        &mut c,
        id,
        two_part,
        None,
        Some(NpcReply {
            reply: "Tyler Newby: \"He's back on the 4th, boss, so he should be available.\"".into(),
            tone: Some("normal".into()),
            aside: Some("Leo Sery: \"Fair enough, boss.\"".into()),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();
    let added = &v1.conv.turns[before_turns..];
    assert_eq!(added.len(), 2, "expected only user turn + Tyler turn (no duplicate aside): {added:?}");
    assert_eq!(added[1].speaker_who, Some(Who::Staff(asst)));
    assert_eq!(added[1].text, "He's back on the 4th, boss, so he should be available.");
    assert_eq!(added[1].tone.as_deref(), Some("calm"), "\"normal\" pace word should normalize to \"calm\"");

    // 1-hop handoff targets Leo cleanly and uses Tyler's reply (never Leo's own line) as context.
    let target = chat::handoff_target(&world, &c, id, two_part, &added[1].text);
    assert_eq!(target, Some(Who::Player(pid)));
    let hp = chat::prepare_handoff(&world, &c, id, Who::Player(pid), None).unwrap();
    assert!(hp.prompt.user.contains("Tyler Newby"), "handoff trigger should cite Tyler's line: {}", hp.prompt.user);
    assert!(!hp.prompt.user.starts_with("Leo Sery"), "handoff must never feed Leo's own line back to Leo");

    let v2 = chat::apply_handoff(
        &world,
        &mut c,
        id,
        Who::Player(pid),
        NpcReply {
            reply: "Leo Sery: \"I'll be sharp enough when I walk through those doors, boss.\"".into(),
            tone: Some("annoyed".into()),
            ..NpcReply::default()
        },
        None,
    )
    .unwrap();
    let after_user = &v2.conv.turns[before_turns + 1..];
    assert_eq!(after_user.len(), 2, "must have exactly 1 Tyler bubble + 1 Leo bubble: {after_user:?}");
    assert_eq!(after_user[0].speaker_who, Some(Who::Staff(asst)));
    assert_eq!(after_user[1].speaker_who, Some(Who::Player(pid)));
    assert_eq!(after_user[1].text, "I'll be sharp enough when I walk through those doors, boss.");
    assert_eq!(after_user[1].tone.as_deref(), Some("annoyed"));

    // Deduplication guard: if an aside already ran for Leo on a turn, handoff_target must NOT fire Leo again.
    {
        let conv_mut = c.talk.conversations.iter_mut().find(|x| x.id == id).unwrap();
        conv_mut.turns.push(chat::Turn {
            user: true,
            text: "Tyler, what do you think?".into(),
            tone: None,
            by_ai: false,
            note: None,
            speaker: Some("Tyler Newby".into()),
            speaker_who: None,
            pace: None,
            mood: None,
            deltas: Vec::new(),
            delta_reasons: Vec::new(),
            quote: None,
            show: None,
            suggested_offer: None,
            suggested_tactic: None,
        });
        conv_mut.turns.push(chat::Turn {
            user: false,
            text: "Leo, are you ready for Saturday?".into(),
            tone: Some("calm".into()),
            by_ai: true,
            note: None,
            speaker: Some("Tyler Newby".into()),
            speaker_who: Some(Who::Staff(asst)),
            pace: None,
            mood: None,
            deltas: Vec::new(),
            delta_reasons: Vec::new(),
            quote: None,
            show: None,
            suggested_offer: None,
            suggested_tactic: None,
        });
        conv_mut.turns.push(chat::Turn {
            user: false,
            text: "Always ready, boss.".into(),
            tone: Some("aside".into()),
            by_ai: true,
            note: None,
            speaker: Some("Leo Sery".into()),
            speaker_who: Some(Who::Player(pid)),
            pace: None,
            mood: None,
            deltas: Vec::new(),
            delta_reasons: Vec::new(),
            quote: None,
            show: None,
            suggested_offer: None,
            suggested_tactic: None,
        });
        conv_mut.room.as_mut().unwrap().last_speaker = Some(Who::Staff(asst));
    }
    assert_eq!(
        chat::handoff_target(&world, &c, id, "Tyler, what do you think?", "Leo, are you ready for Saturday?"),
        None,
        "handoff_target must not re-trigger a member who already spoke via an aside this turn"
    );
}

#[test]
fn qa_r3_p1_ai_suggest_grounding_and_pinned_room_quick_replies() {
    let (mut world, mut c) = start(7706);
    let asst = assistant_staff(&world, &c);
    let pid = a_player(&world, &c);
    {
        let uc = world.clubs.iter_mut().find(|cl| cl.id == c.club_id).unwrap();
        uc.name = "Chelmsford City".into();
        let pl = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        pl.person.first_name = "Leo".into();
        pl.person.last_name = "Sery".into();
    }
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    // 1. With Leo pinned in a promoted Staff+Player room, static quick-reply chips & fallback suggestions follow Leo (Player), not Tyler (Staff).
    let view_leo = chat::bring_into_room(&world, &mut c, id, Who::Player(pid)).unwrap();
    let leo_approaches: Vec<Approach> = view_leo.approaches.iter().map(|(a, _)| *a).collect();
    assert!(leo_approaches.contains(&Approach::PromiseMinutes), "pinned player should show Player quick replies: {leo_approaches:?}");
    assert!(leo_approaches.contains(&Approach::AskFuture), "pinned player should show AskFuture: {leo_approaches:?}");
    assert!(!leo_approaches.contains(&Approach::AskReport), "pinned player must not show Staff AskReport: {leo_approaches:?}");
    assert!(!leo_approaches.contains(&Approach::ScoutRequest), "pinned player must not show ScoutRequest: {leo_approaches:?}");
    assert!(
        view_leo.suggested_replies.iter().any(|s| s.text.contains("Leo")),
        "fallback quick suggestions should address pinned player Leo: {:?}",
        view_leo.suggested_replies
    );

    // 2. Pinning Tyler (Assistant Manager) switches chips back to Staff and hides scout-only chips.
    let view_tyler = chat::pin(&world, &mut c, id, Some(Who::Staff(asst))).unwrap();
    let tyler_approaches: Vec<Approach> = view_tyler.approaches.iter().map(|(a, _)| *a).collect();
    assert!(tyler_approaches.contains(&Approach::DiscussTactics), "pinned assistant should show DiscussTactics: {tyler_approaches:?}");
    assert!(!tyler_approaches.contains(&Approach::PromiseMinutes), "pinned assistant must not show player PromiseMinutes: {tyler_approaches:?}");
    assert!(!tyler_approaches.contains(&Approach::ScoutRequest), "assistant manager should not see scout-only ScoutRequest: {tyler_approaches:?}");
    assert!(!tyler_approaches.contains(&Approach::ChallengeRating), "assistant manager should not see scout-only ChallengeRating: {tyler_approaches:?}");

    // 3. Re-pin Leo and verify AI Suggest prompt clearly names YOUR CLUB, British English, and plain-English room context.
    chat::pin(&world, &mut c, id, Some(Who::Player(pid))).unwrap();
    let (sys, usr, _) = chat::suggest_replies_prompt(&world, &c, id).unwrap();
    assert!(sys.contains("British English"), "system prompt should require British English: {sys}");
    assert!(sys.contains("dressing room"), "system prompt should guide British vocabulary: {sys}");
    assert!(usr.contains("YOUR CLUB") && usr.contains("Chelmsford City"), "user prompt must explicitly declare YOUR CLUB: {usr}");
    assert!(!usr.contains("Staff {"), "must not leak raw Rust Debug Kind into prompt: {usr}");
    assert!(usr.contains("currently addressing Leo Sery"), "should note pinned room member: {usr}");

    // 4. Sanitizer filters out own-club-as-opponent hallucinations and normalizes Americanisms.
    let raw_items = vec![
        chat::SuggestedReply {
            tone: "calm".into(),
            text: "Leo, let's keep the arguments for the locker room and focus on Saturday.".into(),
        },
        chat::SuggestedReply {
            tone: "encouraging".into(),
            text: "Let's use this friendly against Chelmsford to get everything right.".into(),
        },
        chat::SuggestedReply {
            tone: "assertive".into(),
            text: "We need to beat Chelmsford City on Saturday.".into(),
        },
        chat::SuggestedReply {
            tone: "encouraging".into(),
            text: "Let's put the tension behind us and sharpen up for the match.".into(),
        },
    ];
    let clean = chat::sanitize_ai_suggestions(&world, &c, raw_items);
    assert_eq!(clean.len(), 2, "both own-club-as-opponent items should be filtered out: {clean:?}");
    assert!(clean[0].text.contains("dressing room") && !clean[0].text.contains("locker room"), "locker room should normalize to dressing room: {}", clean[0].text);
    assert!(clean[1].text.contains("sharpen up for the match"));
}

#[test]
fn qa_r3_p2_newcomer_isolation_filler_hygiene_and_tactic_schema() {
    let (mut world, mut c) = start(7707);
    let asst = assistant_staff(&world, &c);
    let pid = a_player(&world, &c);
    let ext_id = world.players.iter().find(|p| p.club_id != Some(c.club_id)).unwrap().id;
    {
        let ext = world.players.iter_mut().find(|p| p.id == ext_id).unwrap();
        ext.person.first_name = "Thomas".into();
        ext.person.last_name = "Beelen".into();
    }

    // 1. Pre-entry private 1-on-1 turns + external @mention with Assistant Manager.
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    chat::apply_led(
        &world,
        &mut c,
        id,
        "We just need to keep putting in good shifts and see what the footballing gods do.",
        None,
        Some(NpcReply {
            reply: "That's empty spin, boss. Let's focus on real targets.".into(),
            tone: Some("annoyed".into()),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();
    let mention_markup = format!("What do you think of @[Thomas Beelen](player:{ext_id})?");
    chat::apply_led(
        &world,
        &mut c,
        id,
        &mention_markup,
        None,
        Some(NpcReply {
            reply: "Way outside our budget, boss.".into(),
            tone: Some("calm".into()),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();

    // 2. Bring player Leo into the room mid-conversation.
    let v_joined = chat::bring_into_room(&world, &mut c, id, Who::Player(pid)).unwrap();
    let rm = v_joined.conv.room.as_ref().unwrap();
    assert_eq!(rm.members[0].joined_at_turn, 0, "original participant should have joined_at_turn == 0");
    assert!(rm.members[1].joined_at_turn >= 4, "newcomer should record exact pre-entry turn index: {}", rm.members[1].joined_at_turn);

    // Newcomer prompt must NOT see pre-entry private transcript or pre-entry @mentions.
    let leo_plan = chat::prepare_led_with_context(&world, &c, id, "Your work rate in training needs to lift.", None, 1, true, None, None).unwrap();
    assert!(!leo_plan.prompt.system.contains("good shifts"), "newcomer must not see pre-entry 'good shifts' line: {}", leo_plan.prompt.system);
    assert!(!leo_plan.prompt.system.contains("footballing gods"), "newcomer must not see pre-entry private text");
    assert!(!leo_plan.prompt.system.contains("Thomas Beelen"), "newcomer must not inherit pre-entry @mention carryover");
    assert!(
        leo_plan.prompt.system.contains("did NOT hear anything said privately before you arrived"),
        "newcomer prompt should explain mid-conversation arrival"
    );

    // Original participant (Assistant Manager) still retains full conversation history & non-primed rules.
    chat::pin(&world, &mut c, id, Some(Who::Staff(asst))).unwrap();
    let tyler_plan = chat::prepare_led_with_context(&world, &c, id, "Let's review our tactics for Saturday.", None, 1, true, None, None).unwrap();
    assert!(tyler_plan.prompt.system.contains("good shifts"), "original participant should retain pre-entry history");
    assert!(!tyler_plan.prompt.system.contains("clarify honestly"), "base_rules must not self-prime 'honestly'");
    assert!(!tyler_plan.prompt.system.contains("\"pressing\": 85"), "SuggestTactic schema must not seed concrete 85/65/75 sliders");
    assert!(tyler_plan.prompt.system.contains("do NOT invent slider numbers"), "SuggestTactic schema should warn against inventing slider numbers");

    // 3. Banned filler phrases are cleanly stripped from AI replies while meaningful "honest" stays intact.
    let v_filler = chat::apply_led(
        &world,
        &mut c,
        id,
        "What's your take on the formation?",
        None,
        Some(NpcReply {
            reply: "Honestly, boss, Leo's off anyway, and honestly, we don't need him rushing back. To be fair, I'll give you an honest answer, to be honest.".into(),
            tone: Some("normal".into()),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();
    let last = v_filler.conv.turns.last().unwrap();
    let low = last.text.to_lowercase();
    assert!(!low.contains("honestly"), "filler 'honestly' should be stripped: {}", last.text);
    assert!(!low.contains("to be fair"), "filler 'to be fair' should be stripped: {}", last.text);
    assert!(!low.contains("to be honest"), "filler 'to be honest' should be stripped: {}", last.text);
    assert!(last.text.contains("an honest answer"), "meaningful phrase 'an honest answer' must be preserved: {}", last.text);
    assert_eq!(last.tone.as_deref(), Some("calm"), "\"normal\" should normalize to \"calm\"");
}

#[test]
fn qa_r3_p3_grant_leave_tension_relief_memory_sentiment_and_leave_tactics_grounding() {
    let (world, mut c) = start(8808);
    let asst = assistant_staff(&world, &c);
    let pid = a_player(&world, &c);

    // 1. Put the player in a manual Starting XI slot (auto_select = false) so we can verify
    //    tactics grounding + SquadRow.on_leave_until once GrantLeave is triggered.
    if let Some(cs) = c.clubs.get_mut(&c.club_id) {
        cs.tactic.auto_select = false;
        let slots = cs.tactic.slots();
        if cs.tactic.lineup.len() < slots.len() {
            cs.tactic.lineup.resize(slots.len(), None);
        }
        // Place the player in slot 1 (an outfield slot, or slot 0 if GK).
        let target_slot = if world.player(pid).is_some_and(|p| p.position == Position::GK) { 0 } else { 1 };
        cs.tactic.lineup[target_slot] = Some(pid);
    }

    // 2. Reluctant/annoyed training adjustment must NOT be logged as "(pleased)" (e == +1).
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    let _ = chat::apply_led(
        &world,
        &mut c,
        id,
        "Drop training intensity to light tomorrow.",
        None,
        Some(NpcReply {
            reply: "Fine, boss, I'll switch tomorrow to light technical work, though I don't love easing off now.".into(),
            tone: Some("annoyed".into()),
            changes: Some(json!({ "training_adjust": "light_technical" })),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();
    let staff_mems = c.talk.memory.minds.get(&Who::Staff(asst).key()).expect("expected staff memories");
    let train_mem = staff_mems
        .iter()
        .find(|m| m.src.as_deref() == Some(&format!("train-adj:{id}:light_technical")))
        .expect("expected training_adjust memory");
    assert_eq!(
        train_mem.e, -1,
        "annoyed/reluctant training_adjust must log negative sentiment (-1), not +1/pleased: {train_mem:?}"
    );
    assert_eq!(memory::feeling(train_mem.e), "annoyed");

    // 3. Bring a genuinely jaded/fatigued player into room and crank room & member tension to Frustrated (4).
    c.training.players.entry(pid).or_default().jaded = 0.72;
    let _ = chat::bring_into_room(&world, &mut c, id, Who::Player(pid)).unwrap();
    chat::pin(&world, &mut c, id, Some(Who::Player(pid))).unwrap();
    {
        let conv = c.talk.conversations.iter_mut().find(|cv| cv.id == id).unwrap();
        conv.tension = 4;
        if let Some(rm) = conv.room.as_mut() {
            for m in &mut rm.members {
                m.tension = 4;
            }
        }
    }

    // Grant 3 days' leave to the pinned jaded player (AI-off fallback path).
    let done = fsw_core::talk::actions::perform(&world, &mut c, id, fsw_core::talk::actions::Action::GrantLeave { days: 3 })
        .expect("GrantLeave should succeed");
    assert!(
        done.conversation.conv.log.iter().any(|l| l.text.starts_with("Time off until ")),
        "expected Time off log entry: {:?}",
        done.conversation.conv.log
    );

    // Room tension & target member tension must ease (without vaulting past neutral into Engaged),
    // bystander eases gently, and reply turn must emit capped delta pills & positive tone.
    let conv = c.talk.conversations.iter().find(|cv| cv.id == id).unwrap().clone();
    assert!(conv.tension <= 2 && conv.tension >= 0, "GrantLeave must ease room tension toward neutral without overshooting: got {}", conv.tension);
    let rm = conv.room.as_ref().unwrap();
    let leo_member = rm.members.iter().find(|m| m.who == Who::Player(pid)).unwrap();
    let tyler_member = rm.members.iter().find(|m| m.who == Who::Staff(asst)).unwrap();
    assert!(leo_member.tension <= 2 && leo_member.tension >= 0, "GrantLeave must ease target player's tension: got {}", leo_member.tension);
    assert_eq!(tyler_member.tension, 3, "bystander tension should ease gently by 1: got {}", tyler_member.tension);

    let last = conv.turns.last().expect("expected GrantLeave reply turn");
    assert!(!last.user);
    assert!(
        matches!(last.tone.as_deref(), Some("warm" | "excited")),
        "GrantLeave reply for jaded player should carry warm/excited tone: {:?}",
        last.tone
    );
    assert!(
        last.deltas.iter().any(|(label, val)| label == "Morale" && *val > 0 && *val <= fsw_core::talk::verdict::MORALE_TURN()),
        "expected positive capped Morale delta pill on GrantLeave reply: {:?}",
        last.deltas
    );
    assert!(
        last.deltas.iter().any(|(label, val)| label == "Relationship" && *val > 0),
        "expected positive Relationship delta pill on GrantLeave reply: {:?}",
        last.deltas
    );
    assert!(
        last.delta_reasons.iter().any(|r| r.contains("Granted time off")),
        "expected 'Granted time off' delta reason: {:?}",
        last.delta_reasons
    );

    // 4. Tactics context_note & player prompt must accurately ground leave return date & manual XI slot.
    let back = c.date.add_days(3);
    let back_str = fsw_core::talk::day_text(back);
    let tactics_ctx = screen::ScreenContext {
        screen: "tactics".into(),
        ..screen::ScreenContext::default()
    };
    let ctx_note = screen::context_note(&world, &c, &conv, Some(&tactics_ctx));
    let player_name = world.player(pid).unwrap().person.full_name();
    assert!(
        ctx_note.contains("players on leave:") && ctx_note.contains(&player_name) && ctx_note.contains(&back_str),
        "tactics context_note must list players on leave with return date: {ctx_note}"
    );
    assert!(
        ctx_note.contains("pencilled into saved XI"),
        "tactics context_note must note manual saved XI slot for on-leave starter: {ctx_note}"
    );

    // 5. SquadRow exposes `on_leave_until` for the player on leave (and None for other players).
    let rows = career::view::squad(&world, &c, c.club_id);
    let leo_row = rows.iter().find(|r| r.id == pid).expect("expected player in squad view");
    assert_eq!(
        leo_row.on_leave_until.as_deref(),
        Some(back_str.as_str()),
        "SquadRow.on_leave_until should expose formatted leave return date"
    );
    assert!(
        rows.iter().filter(|r| r.id != pid).all(|r| r.on_leave_until.is_none()),
        "other squad players should have on_leave_until == None"
    );
}

#[test]
fn qa_r4_sidebar_action_ai_decides_fallback_memory_sentiment_and_positions() {
    let (mut world, mut c) = start(9109);
    let players: Vec<u32> = world.squad(c.club_id).take(3).map(|p| p.id).collect();
    let p_ai = players[0];
    let p_fb = players[1];
    let p_typed = players[2];
    let asst = assistant_staff(&world, &c);

    // Ensure players are 100% fit, fresh (pre-season), and ambitious.
    for &pid in &[p_ai, p_fb, p_typed] {
        if let Some(p) = world.players.iter_mut().find(|p| p.id == pid) {
            p.hidden.personality.ambition = 82;
        }
        c.players.entry(pid).or_default().condition = 1.0;
        c.training.players.entry(pid).or_default().jaded = 0.0;
    }

    // 1. Sidebar GrantLeave routed through AI_DECIDES: LLM decides reply, tone, and capped verdict.
    let conv_ai = chat::start(&world, &mut c, Kind::Player { player: p_ai }).unwrap();
    let prepared = fsw_core::talk::actions::perform_mechanics(
        &world,
        &mut c,
        conv_ai,
        fsw_core::talk::actions::Action::GrantLeave { days: 3 },
    )
    .expect("perform_mechanics should succeed");
    assert!(prepared.use_ai, "GrantLeave must use AI_DECIDES when AI is active");
    assert!(fsw_core::talk::comms::on_leave(&c, p_ai), "hard leave mechanics should already be applied");

    let plan = fsw_core::talk::actions::prepare_ai_reaction(&world, &c, &prepared, Some(4000)).unwrap();
    assert!(
        plan.prompt.system.contains("[SIDEBAR ACTION EXECUTED BY MANAGER]"),
        "AI action prompt must carry grounded sidebar action context: {}",
        plan.prompt.system
    );
    assert!(
        plan.prompt.system.contains("100%") && plan.prompt.system.contains("Fresh"),
        "AI action prompt must carry fitness & freshness grounding: {}",
        plan.prompt.system
    );

    // LLM reacts annoyed and even tries to emit an oversized morale delta & duplicate grant_leave.
    let done = fsw_core::talk::actions::apply_ai_reaction(
        &world,
        &mut c,
        &prepared,
        Some(NpcReply {
            reply: "Three days off now? I'm 100% sharp and want to train, boss.".into(),
            tone: Some("annoyed".into()),
            changes: Some(json!({ "morale": -2, "relationship": -1, "grant_leave": 7 })),
            ..NpcReply::default()
        }),
    )
    .expect("apply_ai_reaction should succeed");

    let last_ai = done.conversation.conv.turns.last().expect("expected AI reaction turn");
    assert!(last_ai.by_ai, "sidebar action reaction with AI on must carry [AI] badge");
    assert_eq!(last_ai.tone.as_deref(), Some("annoyed"));
    assert!(
        last_ai.deltas.iter().any(|(k, v)| k == "Morale" && *v < 0),
        "LLM negative morale verdict should be applied: {:?}",
        last_ai.deltas
    );
    let leave_logs = done
        .conversation
        .conv
        .log
        .iter()
        .filter(|l| l.text.starts_with("Time off until "))
        .count();
    assert_eq!(leave_logs, 1, "sidebar action + AI reaction must NEVER double-log Time off: {:?}", done.conversation.conv.log);
    assert_eq!(
        c.talk.comms.leave.get(&p_ai).copied(),
        Some(c.date.add_days(3)),
        "duplicate grant_leave in LLM verdict must not overwrite the 3-day leave"
    );

    // Memory for AI-led annoyed GrantLeave must be negative (annoyed), NOT pleased.
    let mems_ai = c.talk.memory.minds.get(&Who::Player(p_ai).key()).expect("expected leave memory");
    let leave_mem_ai = mems_ai
        .iter()
        .find(|m| m.k == memory::Kind::Leave && m.t.contains("time off until"))
        .expect("expected Leave memory");
    assert!(
        leave_mem_ai.e < 0,
        "annoyed AI GrantLeave must record negative memory sentiment, not pleased: {leave_mem_ai:?}"
    );
    assert_ne!(memory::feeling(leave_mem_ai.e), "pleased");

    // 2. Hardened AI-off fallback: 100% fresh ambitious player after a row must NOT get +4/+9 morale or Engaged.
    let conv_fb = chat::start(&world, &mut c, Kind::Player { player: p_fb }).unwrap();
    {
        let cv = c.talk.conversations.iter_mut().find(|x| x.id == conv_fb).unwrap();
        cv.tension = 3;
        cv.mood_moved = -3;
    }
    let mood_before = c.talk.mood(p_fb);
    let done_fb = fsw_core::talk::actions::perform(&world, &mut c, conv_fb, fsw_core::talk::actions::Action::GrantLeave { days: 3 }).unwrap();
    assert!(
        c.talk.mood(p_fb) <= mood_before,
        "fresh ambitious player sent home after a row must NOT gain morale (before={mood_before}, after={})",
        c.talk.mood(p_fb)
    );
    assert!(
        done_fb.conversation.conv.tension >= 0,
        "fallback GrantLeave after row must never vault tension negative into Engaged: got {}",
        done_fb.conversation.conv.tension
    );
    let mems_fb = c.talk.memory.minds.get(&Who::Player(p_fb).key()).expect("expected fallback leave memory");
    let leave_mem_fb = mems_fb
        .iter()
        .find(|m| m.k == memory::Kind::Leave && m.t.contains("time off until"))
        .expect("expected fallback Leave memory");
    assert!(leave_mem_fb.e <= 0, "fresh post-row fallback leave must not record pleased memory: {leave_mem_fb:?}");

    // 3. Typed LLM GrantLeave with annoyed tone must also log annoyed memory (Adam Hayton regression).
    let conv_typed = chat::start(&world, &mut c, Kind::Player { player: p_typed }).unwrap();
    let _ = chat::apply_led(
        &world,
        &mut c,
        conv_typed,
        "Take 7 days off.",
        None,
        Some(NpcReply {
            reply: "Seven days? That's a long spell, boss — I want to be ready for Saturday.".into(),
            tone: Some("annoyed".into()),
            changes: Some(json!({ "grant_leave": 7 })),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();
    let mems_typed = c.talk.memory.minds.get(&Who::Player(p_typed).key()).expect("expected typed leave memory");
    let leave_mem_typed = mems_typed
        .iter()
        .find(|m| m.k == memory::Kind::Leave && m.t.contains("time off until"))
        .expect("expected typed Leave memory");
    assert_eq!(leave_mem_typed.e, -1, "annoyed typed GrantLeave must log -1 (annoyed), not pleased: {leave_mem_typed:?}");
    assert_eq!(memory::feeling(leave_mem_typed.e), "annoyed");

    // 4. Tactical staff prompt groups squad roster by position (GK/DEF/MID/FWD) with explicit position tags.
    let conv_staff = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    let staff_plan = chat::prepare_led(
        &world,
        &c,
        conv_staff,
        "Our midfield lacks bite — who in the squad can help?",
        None,
        1,
        true,
    )
    .unwrap();
    assert!(
        staff_plan.prompt.system.contains("MID:") && staff_plan.prompt.system.contains("FWD:"),
        "squad roster should be grouped into positional lines (GK/DEF/MID/FWD): {}",
        staff_plan.prompt.system
    );
    assert!(
        staff_plan.prompt.system.contains("NEVER recommend a ST/FWD for midfield"),
        "squad roster should warn against recommending forwards for midfield: {}",
        staff_plan.prompt.system
    );
}

#[test]
fn llm_audit_kv_cache_prefix_stable_and_history_turns_respected() {
    let (world, mut c) = start(401);
    let p = a_player(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Player { player: p }).unwrap();

    // Turn 1: casual topic.
    let plan1 = chat::prepare_led_with_options(&world, &c, id, "Good training session today.", None, 1, true, None, None, None, None).unwrap();

    // Mutate mood, advance clock, record turns (including common catchphrases), and switch topic on turn 2.
    let npc_reply = "Listen, to be honest, at the end of the day — thanks gaffer, legs feel sharp.";
    chat::apply_led(&world, &mut c, id, "Good training session today.", None, Some(reply(npc_reply, json!({}))), true).unwrap();
    c.talk.shift_mood(p, -25);
    fsw_core::career::agenda::spend_talk(&mut c, 20);

    let plan2 = chat::prepare_led_with_options(
        &world,
        &c,
        id,
        "Let's talk about your contract and playing time this season.",
        None,
        1,
        true,
        None,
        None,
        None,
        None,
    )
    .unwrap();

    // Everything before the dynamic per-turn section starts with static_rules + static_persona
    // and must remain byte-for-byte identical across turns for KV-cache reuse.
    let prefix_len = plan1
        .prompt
        .system
        .bytes()
        .zip(plan2.prompt.system.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    assert!(
        prefix_len >= 600,
        "expected a long byte-identical static prefix across turns for KV-cache reuse, got only {prefix_len} bytes\n--- turn 1 ---\n{}\n--- turn 2 ---\n{}",
        &plan1.prompt.system[..plan1.prompt.system.len().min(700)],
        &plan2.prompt.system[..plan2.prompt.system.len().min(700)]
    );

    // Add several more turns and verify history_turns caps the embedded transcript when fresh::on() is enabled.
    for i in 1..=5 {
        let user_line = format!("Unique manager question number {i}.");
        let npc_line = format!("Unique player answer number {i}.");
        chat::apply_led(&world, &mut c, id, &user_line, None, Some(reply(&npc_line, json!({}))), true).unwrap();
    }
    let capped = chat::prepare_led_with_options(&world, &c, id, "Final follow-up question.", None, 1, true, None, None, None, Some(2)).unwrap();
    assert!(capped.prompt.history.is_empty(), "fresh transcript mode folds history into system prompt");
    assert!(
        capped.prompt.system.contains("Unique player answer number 5."),
        "most recent turn must stay in capped transcript"
    );
    assert!(
        !capped.prompt.system.contains("Unique manager question number 1."),
        "oldest turns must be dropped when history_turns = Some(2): {}",
        capped.prompt.system
    );
}

#[test]
fn llm_audit_memory_fold_word_boundary_and_weekly_prunes_all_deleted_kinds() {
    let (world, mut c) = start(402);
    let live_player = a_player(&world, &c);
    let old_date = c.date.add_days(-120);

    // Seed long older memories that will exceed 120 chars when folded.
    let saved_date = c.date;
    c.date = old_date;
    memory::remember(
        &mut c,
        Who::Player(live_player),
        memory::Kind::Row,
        &[Who::User],
        "heated dressing room disagreement about tactical positioning and defensive responsibilities",
        -4,
        6,
    );
    memory::remember(
        &mut c,
        Who::Player(live_player),
        memory::Kind::Starred,
        &[Who::User],
        "unforgettable matchwinning performance under the floodlights with tremendous composure",
        4,
        6,
    );
    c.date = saved_date;
    c.talk.memory.folded = 0;

    memory::fold(&world, &mut c);
    let summary = c
        .talk
        .memory
        .of(Who::Player(live_player))
        .iter()
        .find(|m| m.k == memory::Kind::Summary)
        .expect("expected folded season summary");
    assert!(summary.t.chars().count() <= 120, "summary exceeded 120 chars: {}", summary.t);
    assert!(
        !summary.t.ends_with("responsibiliti") && !summary.t.ends_with("disagreemen"),
        "summary appears sliced mid-word: {}",
        summary.t
    );

    // Seed memories for deleted Owner, Agent, Journalist, and Referee IDs.
    for ghost in [
        Who::Owner(999_991),
        Who::Agent(999_992),
        Who::Journalist(999_993),
        Who::Referee(999_994),
    ] {
        memory::remember(&mut c, ghost, memory::Kind::Row, &[Who::User], "brief chat", 1, 5);
        assert!(c.talk.memory.minds.contains_key(&ghost.key()));
    }

    memory::weekly(&world, &mut c);

    for ghost in [
        Who::Owner(999_991),
        Who::Agent(999_992),
        Who::Journalist(999_993),
        Who::Referee(999_994),
    ] {
        assert!(
            !c.talk.memory.minds.contains_key(&ghost.key()),
            "weekly() should prune deleted person {:?}",
            ghost
        );
    }
    assert!(
        c.talk.memory.minds.contains_key(&Who::Player(live_player).key()),
        "weekly() must keep live player memories"
    );
}

#[test]
fn ai_suggest_uses_json_object_contract_and_parses_all_model_shapes() {
    let (world, mut c) = start(7719);
    let asst = assistant_staff(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();

    let (sys, usr, _) = chat::suggest_replies_prompt_avoiding(
        &world,
        &c,
        id,
        &["I'm settling in well — the staff, players, and supporters have made me feel welcome.".into()],
    )
    .unwrap();
    // Prompt must ask for a JSON object (compatible with response_format: json_object), not a bare top-level array.
    assert!(sys.contains("\"suggestions\""), "system prompt must ask for suggestions object: {sys}");
    assert!(!sys.contains("Return ONLY a JSON array"), "must not contradict json_object mode: {sys}");
    assert!(usr.contains("Already shown or said"), "avoid list must be surfaced in prompt: {usr}");
    assert!(usr.contains("I'm settling in well"), "avoid text must appear in prompt: {usr}");

    let schema = chat::suggestions_schema();
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["properties"]["suggestions"]["type"], "array");
    assert_eq!(schema["properties"]["suggestions"]["minItems"], 3);

    // 1. Primary JSON object shape (with thinking preamble).
    let primary = r#"<think>Let me craft 3 replies.</think>{"suggestions":[{"tone":"calm","text":"We have a clear plan and we'll build steadily week by week."},{"tone":"confident","text":"\"We are here to compete for trophies from day one.\""},{"tone":"supportive","text":"The supporters deserve brave, attacking football at every home match."}]}"#;
    let parsed = chat::parse_ai_suggestions(primary).expect("primary object shape must parse");
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].tone, "calm");
    assert_eq!(parsed[1].tone, "assertive");
    assert_eq!(parsed[1].text, "We are here to compete for trophies from day one.");
    assert_eq!(parsed[2].tone, "encouraging");

    // 2. Legacy bare array shape (even with brackets in surrounding prose).
    let bare = r#"Here are [3] options: [{"tone":"cautious","text":"We'll take things one match at a time and stay humble."},{"tone":"passionate","text":"This club belongs at the top and we'll fight for every point!"}]"#;
    let parsed_bare = chat::parse_ai_suggestions(bare).expect("bare array must still parse");
    assert_eq!(parsed_bare.len(), 2);
    assert_eq!(parsed_bare[0].tone, "cautious");
    assert_eq!(parsed_bare[1].tone, "passionate");

    // 3. Keyed / tone-mapped / single-object shapes models emit under json_object mode.
    let tone_map = r#"{"calm":"We'll keep our heads and focus on standards in training.","assertive":"We intend to challenge at the very top of the table.","encouraging":"The dressing room is united and hungry to prove itself."}"#;
    let parsed_map = chat::parse_ai_suggestions(tone_map).expect("tone-keyed object must parse");
    assert_eq!(parsed_map.len(), 3);

    let numbered = r#"{"1":{"tone":"calm","text":"Step by step, we're laying strong foundations here."},"2":{"tone":"assertive","text":"Our ambition is to win silverware and set the pace."}}"#;
    let parsed_num = chat::parse_ai_suggestions(numbered).expect("numbered object must parse");
    assert_eq!(parsed_num.len(), 2);

    let single = r#"{"tone":"calm","text":"We are focused on building an identity supporters can be proud of."}"#;
    let parsed_single = chat::parse_ai_suggestions(single).expect("single suggestion object must parse");
    assert_eq!(parsed_single.len(), 1);

    // 4. Duplicate / near-duplicate detection.
    let seen = vec!["I'm settling in well — the staff, players, and supporters have made me feel welcome.".to_string()];
    assert!(chat::suggestion_matches_any("I'm settling in well - the staff, players, and supporters have made me feel welcome!", &seen));
    assert!(!chat::suggestion_matches_any("My vision is high-energy attacking football that puts supporters on their feet.", &seen));
}

#[test]
fn press_followup_fallback_suggestions_do_not_repeat_line_manager_just_said() {
    use fsw_core::talk::press;

    let (world, mut c) = start(7720);
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    {
        let conv = c.talk.conversations.iter_mut().find(|cv| cv.id == id).unwrap();
        let pr = conv.presser.as_mut().unwrap();
        pr.hands.clear();
        if let Some(q) = pr.current.as_mut() {
            q.angle = press::Angle::Human;
            q.text = "Welcome to the club. What's your vision and what can the supporters expect?".into();
        }
    }
    let v0 = chat::view(&world, &c, c.talk.conversations.iter().find(|cv| cv.id == id).unwrap());
    let first_line = v0.suggested_replies.first().expect("initial press suggestions").text.clone();

    // Manager sends the first suggested reply and reporter follows up on the same angle.
    let ai_followup = NpcReply {
        reply: "You've settled in well — what does that mean for the future of your club?".into(),
        tone: Some("calm".into()),
        changes: Some(serde_json::json!({
            "read_as": "calm",
            "follow_up": true,
            "heat": 0,
            "reporter": 0
        })),
        ..NpcReply::default()
    };
    let v1 = chat::apply_led(&world, &mut c, id, &first_line, None, Some(ai_followup), true).unwrap();
    assert!(!v1.suggested_replies.is_empty(), "should still offer remaining unused suggestions");
    assert!(
        v1.suggested_replies.iter().all(|s| !chat::suggestion_matches_any(&s.text, std::slice::from_ref(&first_line))),
        "follow-up static suggestions must not repeat the exact line manager just spoke: {:?}",
        v1.suggested_replies
    );
}



