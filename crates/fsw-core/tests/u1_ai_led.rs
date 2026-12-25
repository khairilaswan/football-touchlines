//! U1: AI-led match day, press conferences and assistant jobs. The model's
//! verdicts are faked here; the tests check that the game applies them
//! inside the caps, that a broken verdict changes nothing, and that the
//! assistant only acts after a yes.

use fsw_core::career::assistant::{self, doing, Action, Intent};
use fsw_core::career::match_ai::{self, TalkVerdict};
use fsw_core::career::teamtalk::Phase;
use fsw_core::career::{self, live, Career, Seat, Stop};
use fsw_core::matchsim::engine::Shout;
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Kind, NpcReply};
use fsw_core::talk::press;
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (World, Career, Pack) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.preseason.auto = false;
    (world, c, pack)
}

fn to_match_day(world: &mut World, c: &mut Career, pack: &Pack) {
    for _ in 0..50 {
        if let Stop::MatchDay { .. } = career::advance(world, c, pack) {
            return;
        }
    }
    panic!("no match day");
}

#[test]
fn team_talk_verdicts_are_capped_per_break() {
    let (mut world, mut c, pack) = setup(5101);
    to_match_day(&mut world, &mut c, &pack);
    let (mut session, _) = live::start(&world, &c).unwrap();
    let side = session.side();
    let before = session.snapshot().mood[side];
    // A wildly generous verdict: the line cap and the break cap hold.
    let v = TalkVerdict { tone: Some(Shout::FireUp), team_mood: 50.0, fire: 3.0, focus: -2.0, players: vec![], ..Default::default() };
    let l = match_ai::apply_talk(&world, &c, &mut session, Phase::PreMatch, None, &v).unwrap();
    assert!(!l.line.is_empty());
    let after = session.snapshot().mood[side];
    let line_cap = match_ai::TALK_TEAM_LINE() as f32 / 10.0 * 1.5; // talk power is at most 1.5
    assert!(after - before <= line_cap + 1e-4, "one line moves mood by at most the line cap: {before} -> {after}");
    for _ in 0..5 {
        match_ai::apply_talk(&world, &c, &mut session, Phase::PreMatch, None, &v).unwrap();
    }
    let total = session.snapshot().mood[side] - before;
    let break_cap = match_ai::TALK_TEAM_BREAK() as f32 / 10.0 * 1.5;
    assert!(total <= break_cap + 1e-4, "the whole break is capped: {total}");

    // Players by name: only those in the squad, capped each.
    let roster = match_ai::roster(&world, &c, &session, Phase::PreMatch, None);
    let (id, name) = roster[0].clone();
    let raw =
        format!(r#"{{"lines":[{{"speaker":"{name}","text":"Let's go!"}}],"tone":"encourage","changes":{{"players":{{"{name}":99,"Somebody Else":5}}}}}}"#);
    let names: Vec<String> = roster.iter().map(|r| r.1.clone()).collect();
    let (said, v) = match_ai::parse_talk(&raw, &names, &roster, None).unwrap();
    assert_eq!(said[0].speaker.as_deref(), Some(name.as_str()));
    let v = v.unwrap();
    assert_eq!(v.players.len(), 1);
    assert_eq!(v.players[0].0, id);
}

#[test]
fn full_time_verdict_moves_moods_after_the_match() {
    let (mut world, mut c, pack) = setup(5102);
    to_match_day(&mut world, &mut c, &pack);
    let (mut session, _) = live::start(&world, &c).unwrap();
    while !session.finished() {
        session.advance(600.0);
    }
    let roster = match_ai::roster(&world, &c, &session, Phase::FullTime, None);
    let pid = roster[0].0;
    let before = c.talk.mood(pid);
    let v = TalkVerdict { tone: Some(Shout::Praise), team_mood: 3.0, players: vec![(pid, 40.0)], ..Default::default() };
    match_ai::apply_talk(&world, &c, &mut session, Phase::FullTime, None, &v).unwrap();
    live::finish(&mut world, &mut c, &pack, session);
    let moved = i32::from(c.talk.mood(pid)) - i32::from(before);
    let most = 3 + match_ai::FULL_TIME_PLAYER();
    assert!(moved > 0 && moved <= most + 6, "praise lands, capped: {moved}");
}

#[test]
fn ai_led_press_answers_follow_the_verdict() {
    let (world, mut c, _) = setup(5103);
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let conf_before = c.clubs[&c.club_id].board_confidence;
    let plan = chat::prepare_led(&world, &c, id, "We are going up this year, mark my words.", None, 1, true).unwrap();
    assert!(plan.led, "AI-led press plan");
    assert!(plan.prompt.system.contains("read_as"));
    let ai = NpcReply {
        reply: "Big words.".into(),
        question: Some("So you'll stake your job on promotion?".into()),
        changes: Some(
            serde_json::json!({"read_as": "confident", "follow_up": true, "board_confidence": 9, "squad_morale": 2, "heat": 1, "reporter": 1, "headline": "Boss vows promotion"}),
        ),
        ..NpcReply::default()
    };
    let v = chat::apply_led(&world, &mut c, id, "We are going up this year, mark my words.", None, Some(ai), true).unwrap();
    let conf_after = c.clubs[&c.club_id].board_confidence;
    assert!((conf_after - conf_before) <= press::BOARD_ANSWER() + 1e-3, "board move capped: {conf_before} -> {conf_after}");
    assert!(conf_after > conf_before);
    let p = v.conv.presser.clone().unwrap();
    assert_eq!(p.angles.last().map(|s| s.as_str()), Some("Boss vows promotion"));
    assert!(v.conv.turns.iter().any(|t| t.text.contains("stake your job")), "the model's follow-up is asked");

    // A broken verdict changes nothing.
    let conf = c.clubs[&c.club_id].board_confidence;
    let ai = NpcReply { reply: "Right.".into(), changes: Some(serde_json::json!({"board_confidence": "loads"})), ..NpcReply::default() };
    if v.conv.open {
        chat::apply_led(&world, &mut c, id, "No comment.", None, Some(ai), true).unwrap();
        assert_eq!(c.clubs[&c.club_id].board_confidence, conf);
    }
}

#[test]
fn assistant_asks_before_it_acts() {
    let (world, mut c, _) = setup(5104);
    let screens = vec![];
    // A friendly: a question first, nothing booked.
    let opp = world.clubs.iter().find(|x| x.id != c.club_id).unwrap();
    let fixtures = c.season.fixtures.len();
    let r = assistant::handle(&world, &mut c, &format!("arrange a friendly against {} away", opp.name), &screens);
    assert_eq!(r.intent, Intent::Confirm, "{}", r.text);
    assert_eq!(c.season.fixtures.len(), fixtures, "nothing happens before the yes");
    let job = r.buttons.iter().find_map(|b| if let Action::Do { job } = &b.action { Some(job.clone()) } else { None }).expect("a yes button");
    let done = doing::perform(&world, &mut c, job, &screens);
    assert!(done.changed || done.text.contains("couldn't"), "{}", done.text);

    // The shortlist.
    let p = world.players.iter().find(|p| p.club_id.is_some() && p.club_id != Some(c.club_id)).unwrap();
    let r = assistant::handle(&world, &mut c, &format!("add {} to the shortlist", p.person.full_name()), &screens);
    assert_eq!(r.intent, Intent::Confirm);
    assert!(!c.market.shortlist.contains(&p.id));
    let job = r.buttons.iter().find_map(|b| if let Action::Do { job } = &b.action { Some(job.clone()) } else { None }).unwrap();
    doing::perform(&world, &mut c, job, &screens);
    assert!(c.market.shortlist.contains(&p.id));

    // A booking the model asks for waits for a yes too.
    let a = assistant::ChatAnswer {
        reply: "I'll set that up.".into(),
        command: Some("arrange a team meeting tomorrow".into()),
        remember: Some("Keep my mornings free".into()),
        forget: None,
    };
    let before = c.agenda.entries.len();
    let r = assistant::apply_chat(&world, &mut c, "set up a team meeting tomorrow", &screens, a);
    assert_eq!(r.intent, Intent::Confirm);
    assert_eq!(c.agenda.entries.len(), before);
    assert!(c.assistant.notes.iter().any(|n| n.contains("mornings")), "the preference is kept");

    // Settings change the briefing's voice.
    let mut prefs = c.assistant.clone();
    prefs.persona = doing::Persona::Analyst;
    prefs.language = "Bahasa Melayu".into();
    doing::set_prefs(&mut c, prefs);
    assert!(assistant::briefing(&world, &c).text.starts_with("Morning. The numbers:"));
    assert!(doing::prompt_part(&c).contains("Bahasa Melayu"));
}

#[test]
fn staff_numbers_must_come_from_the_game() {
    let facts = "we've had 6 shots to their 2; their left back is on a yellow";
    assert_eq!(match_ai::only_real_numbers("We've had 6 shots. We've covered 4 km more than them.", facts), "We've had 6 shots.");
}

#[test]
fn team_talk_replies_never_repeat_earlier_ones() {
    use fsw_core::career::teamtalk as tt;
    let history = vec![
        (false, "Stay calm, no silly fouls.".to_string()),
        (true, "Emiliano Martínez: *nods firmly* He's right, we've got to stay focused. Let's not give them any chances.".to_string()),
        (true, "Reece James: To be fair, I'm ready.".to_string()),
    ];
    let earlier = tt::earlier_lines(&history);
    assert_eq!(earlier.len(), 2);
    assert!(tt::is_repeat("*nods firmly* He's right, we've got to stay focused. Let's not give them any chances.", &earlier));
    assert!(tt::is_repeat("He's right, we've got to stay focused, let's not give them chances.", &earlier));
    assert!(!tt::is_repeat("Enjoy it? Too right, boss. Let's put on a show for this crowd.", &earlier));
}

#[test]
fn team_talk_prompt_keeps_earlier_lines_out_of_the_chat_turns() {
    let (mut world, mut c, pack) = setup(5105);
    to_match_day(&mut world, &mut c, &pack);
    let (session, _) = live::start(&world, &c).unwrap();
    let history = vec![(false, "Stay calm.".to_string()), (true, "Reece James: To be fair, I'm ready.".to_string())];
    let extra = fsw_core::career::teamtalk::Extra::default();
    let (p, _) = match_ai::talk_prompt(&world, &c, &session, Phase::PreMatch, None, None, "Go out and enjoy it.", &history, &extra);
    assert!(p.history.is_empty(), "earlier lines go in as a transcript, not as the model's own turns");
    assert!(p.system.contains("Earlier in this talk") && p.system.contains("To be fair, I'm ready."));
    assert!(p.user.contains("Go out and enjoy it."));
}

#[test]
fn reporters_do_not_answer_for_the_manager() {
    assert!(press::speaks_for_club("Middlesbrough are a solid side. We respect them, and we're ready for that."));
    assert!(press::speaks_for_club("That's a measured answer. I trust the squad we've got."));
    assert!(!press::speaks_for_club("Bold words. The fans will hold you to that."));
    assert!(!press::speaks_for_club("Are we going to see changes on Saturday?"));

    let (world, mut c, _) = setup(5106);
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let plan = chat::prepare_led(&world, &c, id, "We take each game as it comes.", None, 1, true).unwrap();
    assert!(plan.prompt.history.is_empty());
    assert!(plan.prompt.user.contains("The manager answers"));
    let ai = NpcReply {
        reply: "Middlesbrough are a solid side and we respect them, we're ready for that.".into(),
        changes: Some(serde_json::json!({"read_as": "calm"})),
        ..NpcReply::default()
    };
    let v = chat::apply_led(&world, &mut c, id, "We take each game as it comes.", None, Some(ai), true).unwrap();
    assert!(!v.conv.turns.iter().any(|t| !t.user && t.text.contains("we respect them")), "the manager-voiced line is replaced");
}

#[test]
fn an_old_press_conference_does_not_carry_into_the_next() {
    let (mut world, mut c, pack) = setup(5107);
    let first = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    chat::apply_led(&world, &mut c, first, "No comment.", None, None, false).unwrap();
    // Walked out without ending it; days pass.
    for _ in 0..2 {
        career::advance(&mut world, &mut c, &pack);
    }
    let second = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    assert_ne!(first, second, "a new conference starts");
    assert!(!c.talk.conversations.iter().find(|x| x.id == first).unwrap().open);
    let conv = c.talk.conversations.iter().find(|x| x.id == second).unwrap();
    assert!(!conv.turns.iter().any(|t| t.user), "nothing from the old one");
}

#[test]
fn npc_can_open_screens_and_react_to_live_board_edits() {
    use fsw_core::model::StaffRole;
    use fsw_core::talk::screen::ScreenContext;

    let (world, mut c, _) = setup(5108);
    let assman = world
        .staff
        .iter()
        .find(|s| s.club_id == Some(c.club_id) && matches!(s.role, StaffRole::AssistantManager | StaffRole::Coach))
        .expect("assistant manager or coach")
        .id;
    let conv_id = chat::start(&world, &mut c, Kind::Staff { staff: assman }).unwrap();

    // 1. Prompt includes role-scoped show_screen guidance.
    let plan = chat::prepare_led_with_context(&world, &c, conv_id, "How are we looking tactically?", None, 1, true, None, None).unwrap();
    assert!(plan.prompt.system.contains("show_screen"), "prompt instructs show_screen");
    assert!(plan.prompt.system.contains("tactics"), "assistant manager is allowed tactics");

    // 2. NPC pulls up the tactics board via verdict.
    let ai = NpcReply {
        reply: "Let's pull up the tactics board — our pressing line is too low.".into(),
        changes: Some(serde_json::json!({
            "show_screen": { "target": "tactics", "reason": "Reviewing pressing line" }
        })),
        ..NpcReply::default()
    };
    let v1 = chat::apply_led_with_context(&world, &mut c, conv_id, "How are we looking tactically?", None, Some(ai), true, None, None).unwrap();
    let last_npc = v1.conv.turns.last().unwrap();
    let cue = last_npc.show.as_ref().expect("NPC turn carries tactics screen cue");
    assert_eq!(cue.target, "tactics");
    assert!(cue.auto, "face-to-face staff talk auto-presents");

    // 3. Manager edits tactics live while docked and explicitly shows the screen.
    if let Some(cs) = c.clubs.get_mut(&c.club_id) {
        cs.tactic.formation = if cs.tactic.formation == "4-2-3-1" { "4-3-3".into() } else { "4-2-3-1".into() };
        cs.tactic.instructions.pressing = if cs.tactic.instructions.pressing >= 4 { 2 } else { 5 };
    }
    let ctx = ScreenContext {
        screen: "tactics".into(),
        user_showing: true,
        ..ScreenContext::default()
    };
    let plan2 = chat::prepare_led_with_context(&world, &c, conv_id, "Better like this?", None, 1, true, None, Some(&ctx)).unwrap();
    assert!(plan2.prompt.system.contains("Live change the manager just made on the board"), "live board diff included in prompt");
    assert!(plan2.prompt.system.contains("explicitly points to what is on screen"), "user_showing context included");

    let ai2 = NpcReply {
        reply: "Much sharper — that shape plugs the gap nicely.".into(),
        changes: Some(serde_json::json!({ "respect": 1 })),
        ..NpcReply::default()
    };
    let v2 = chat::apply_led_with_context(&world, &mut c, conv_id, "Better like this?", None, Some(ai2), true, None, Some(&ctx)).unwrap();
    let mgr_turn = v2.conv.turns.iter().rev().find(|t| t.user).expect("manager turn");
    assert_eq!(mgr_turn.show.as_ref().map(|s| s.target.as_str()), Some("tactics"), "manager turn records shown screen badge");
}

#[test]
fn club_rep_transfer_talks_soften_asking_price_and_suggest_loadable_offers() {
    use fsw_core::career::market;
    use fsw_core::talk::actions::{self, Action};
    use fsw_core::talk::screen::{OfferDraft, ScreenContext};

    let (world, mut c, _) = setup(5109);
    let target = world
        .players
        .iter()
        .find(|p| p.club_id.is_some_and(|cid| cid != c.club_id) && p.loan.is_none() && p.value > 500_000)
        .expect("external player with club");
    let target_id = target.id;
    let selling_club = target.club_id.unwrap();
    let asking_before = market::asking_price(&world, &c, target);
    assert!(asking_before > 0);

    // 1. Enriched Prospect view exposes budget, wage room, club rep, TAC1 fit, squad fit, and permission status.
    let pr = market::prospect(&world, &c, target_id).unwrap();
    assert!(pr.club_rep.as_ref().is_some_and(|r| r.club_id == selling_club));
    assert!(pr.tactical_fit.is_some(), "prospect includes TAC1 role fit");

    // 2. Start a ClubRep transfer call and verify prompt & AI-led AskingPrice + SuggestOffer verdict.
    let conv_id = chat::start(&world, &mut c, Kind::ClubRep { player: target_id, club: selling_club }).unwrap();
    let draft1 = OfferDraft {
        loan: false,
        fee: (asking_before as f64 * 0.85).round() as i64,
        installments: 1,
        sell_on_pct: 0,
        ..OfferDraft::default()
    };
    let ctx1 = ScreenContext {
        screen: "transfers".into(),
        prospect_id: Some(target_id),
        offer_draft: Some(draft1.clone()),
        user_showing: true,
        ..ScreenContext::default()
    };
    let plan = chat::prepare_led_with_context(&world, &c, conv_id, "Can we structure this?", None, 1, true, None, Some(&ctx1)).unwrap();
    assert!(plan.prompt.system.contains("suggest_offer"), "ClubRep prompt includes suggest_offer");
    assert!(plan.prompt.system.contains("Transfer Room"), "open Transfer Room context narrated");

    let ai = NpcReply {
        reply: "Include a 15% sell-on and we can come down a touch.".into(),
        changes: Some(serde_json::json!({
            "asking_price": -4,
            "suggest_offer": { "fee": "12m", "installments": 2, "sell_on_pct": 15, "label": "Compromise terms" },
            "show_screen": { "target": format!("prospect:{}", target.person.full_name()), "reason": "Reviewing bid" }
        })),
        ..NpcReply::default()
    };
    let v1 = chat::apply_led_with_context(&world, &mut c, conv_id, "Can we structure this?", None, Some(ai), true, None, Some(&ctx1)).unwrap();
    assert_eq!(c.talk.fee_adj(target_id), -4, "club_fee_adj updated within turn cap");
    assert!(market::asking_price(&world, &c, target) < asking_before, "asking price actually softened");
    let npc_turn = v1.conv.turns.last().unwrap();
    let sug = npc_turn.suggested_offer.as_ref().expect("NPC turn attaches clickable SuggestedOffer");
    assert_eq!(sug.player_id, target_id);
    assert_eq!(sug.fee, 12_000_000);
    assert_eq!(sug.installments, 2);
    assert_eq!(sug.sell_on_pct, 15);
    assert_eq!(npc_turn.show.as_ref().map(|s| s.target.as_str()), Some(format!("prospect:{target_id}").as_str()));

    // 3. Edit the live OfferDraft beside the docked chat -> DealSnapshot diff appears in next prompt!
    let draft2 = OfferDraft {
        fee: draft1.fee + 2_000_000,
        installments: 2,
        sell_on_pct: 15,
        ..draft1
    };
    let ctx2 = ScreenContext {
        screen: "transfers".into(),
        prospect_id: Some(target_id),
        offer_draft: Some(draft2),
        ..ScreenContext::default()
    };
    let plan2 = chat::prepare_led_with_context(&world, &c, conv_id, "How about these updated numbers?", None, 1, true, None, Some(&ctx2)).unwrap();
    assert!(plan2.prompt.system.contains("Live change the manager just made in the Transfer Room"), "DealSnapshot diff narrated live");
    assert!(plan2.prompt.system.contains("sell-on 0% -> 15%"), "sell-on diff captured");

    // 4. PromiseHoldOffer action logs a tracked MakeBid promise and further softens stance.
    let done = actions::perform(&world, &mut c, conv_id, Action::PromiseHoldOffer).unwrap();
    assert!(done.conversation.conv.log.iter().any(|l| l.text.contains("within 3 days")));
    assert!(c.talk.fee_adj(target_id) <= -4);
}

#[test]
fn tactical_role_pitch_in_external_player_chat_boosts_transfer_interest() {
    use fsw_core::talk::screen::ScreenContext;

    let (world, mut c, _) = setup(5110);
    let target = world
        .players
        .iter()
        .find(|p| p.club_id.is_some_and(|cid| cid != c.club_id) && p.loan.is_none())
        .expect("external player");
    let target_id = target.id;

    let conv_id = chat::start(&world, &mut c, Kind::Player { player: target_id }).unwrap();
    let ctx = ScreenContext {
        screen: "tactics".into(),
        user_showing: true,
        ..ScreenContext::default()
    };
    let plan = chat::prepare_led_with_context(&world, &c, conv_id, "Here is the exact tactical role we're signing you for.", None, 1, true, None, Some(&ctx)).unwrap();
    assert!(plan.prompt.system.contains("transfer_interest"), "prompt allows transfer_interest verdict");
    assert!(plan.prompt.system.contains("fits"), "TAC1 role fit injected when showing tactics to external target");

    let ai = NpcReply {
        reply: "That role suits my game down to the ground — I'd love to play there.".into(),
        changes: Some(serde_json::json!({ "transfer_interest": 5, "relationship": 2 })),
        ..NpcReply::default()
    };
    let v = chat::apply_led_with_context(&world, &mut c, conv_id, "Here is the exact tactical role we're signing you for.", None, Some(ai), true, None, Some(&ctx)).unwrap();
    assert_eq!(c.talk.interest_boost(target_id), 5);
    assert!(v.conv.turns.last().unwrap().deltas.iter().any(|(k, val)| k == "Interest" && *val == 5));
}

#[test]
fn assistant_manager_sees_xi_and_carries_player_focus_on_pronoun_followup() {
    use fsw_core::model::StaffRole;
    use fsw_core::talk::screen::ScreenContext;

    let (world, mut c, _) = setup(5111);
    let staff = world
        .staff
        .iter()
        .find(|s| s.club_id == Some(c.club_id) && s.role == StaffRole::AssistantManager)
        .or_else(|| world.staff.iter().find(|s| s.club_id == Some(c.club_id)))
        .expect("club staff")
        .id;
    let starter = world.squad(c.club_id).next().expect("own player");
    let pname = starter.person.full_name();
    let pid = starter.id;

    let conv_id = chat::start(&world, &mut c, Kind::Staff { staff }).unwrap();
    let ctx = ScreenContext {
        screen: "tactics".into(),
        focused_slot: Some(5),
        ..ScreenContext::default()
    };

    // Turn 1: explicit @mention while docked on Tactics.
    let msg1 = format!("can @[{pname}](player:{pid}) play there?");
    let plan1 = chat::prepare_led_with_context(&world, &c, conv_id, &msg1, None, 1, true, None, Some(&ctx)).unwrap();
    assert!(plan1.prompt.system.contains("current XI:"), "tactics prompt includes resolved XI");
    assert!(plan1.prompt.system.contains("Manager currently has pitch slot selected:"), "tactics prompt includes focused slot");
    assert!(plan1.prompt.system.contains(&pname), "Turn 1 prompt includes mentioned player");
    assert!(plan1.prompt.system.contains("natural "), "Turn 1 prompt includes positional info");

    let ai1 = NpcReply {
        reply: "He's sharp and can cover that spot if needed.".into(),
        ..NpcReply::default()
    };
    chat::apply_led_with_context(&world, &mut c, conv_id, &msg1, None, Some(ai1), true, None, Some(&ctx)).unwrap();

    // Turn 2: pronoun-only follow-up ("he", "that position") with no @mention.
    let plan2 = chat::prepare_led_with_context(
        &world,
        &c,
        conv_id,
        "i mean, at that position. can he play there?",
        None,
        1,
        true,
        None,
        Some(&ctx),
    )
    .unwrap();
    assert!(
        plan2.prompt.system.contains("Still in focus from earlier in this chat"),
        "Turn 2 carries over previously mentioned player for pronouns"
    );
    assert!(plan2.prompt.system.contains(&pname), "Turn 2 keeps the player's name in focus");
    assert!(plan2.prompt.system.contains("current XI:"), "Turn 2 still sees the resolved XI");
}



