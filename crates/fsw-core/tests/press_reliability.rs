//! Regression tests for press conference reliability:
//! - Charity/positive media stories stay warm (never Angle::Discipline / "Will there be consequences?")
//! - Player morale sign & memory guards prevent backing a player from upsetting him
//! - Explicit milestone occasions & friendly fixtures never hijack "Pre-match"
//! - Follow-ups require an actual '?' question and do not consume planned main question slots
//! - Resilient partial press::read_verdict, verdict_readable wiring, empty-reply follow-up parsing,
//!   quick-approach button expansion, and Call-on follow-up cleanup
//! - Structured Q&A headline pairing, fabricated-quote rejection, news.body sync, press closing summary,
//!   and AI Suggest press room context.

use fsw_core::career::agenda::{self, Kind as AgendaKind, Slot};
use fsw_core::career::{self, Career, Fixture, FixtureKind, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::talk::chat::{self, Approach, Kind, NpcReply, Opening};
use fsw_core::talk::facts::{Draft, Scope, Topic};
use fsw_core::talk::{memory, press, Who};
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.preseason.auto = false;
    (world, c)
}

fn first_senior_player(world: &World, club: Id) -> (Id, String, String) {
    let p = world.squad(club).find(|p| p.squad == SquadRole::Senior).unwrap();
    (p.id, p.person.full_name(), p.person.last_name.clone())
}

#[test]
fn charity_media_fact_is_not_discipline_and_real_discipline_is() {
    let (world, mut c) = setup(7001);
    let (pid, full, _) = first_senior_player(&world, c.club_id);
    let second_pid = world
        .squad(c.club_id)
        .find(|p| p.squad == SquadRole::Senior && p.id != pid)
        .unwrap()
        .id;
    let second_full = world.player(second_pid).unwrap().person.full_name();

    // Positive charity story (Topic::Media).
    c.talk.add(
        c.date,
        Draft::new(Topic::Media, Scope::Public, 3, format!("{full} helped at a food bank."))
            .about(Who::Player(pid))
            .club(c.club_id),
    );
    // Genuine disciplinary incident (Topic::Discipline).
    c.talk.add(
        c.date,
        Draft::new(Topic::Discipline, Scope::Public, 3, format!("{second_full} pictured leaving a nightclub in the early hours."))
            .about(Who::Player(second_pid))
            .club(c.club_id),
    );

    // Sample several pressers to inspect generated questions.
    let mut saw_charity = false;
    let mut saw_discipline = false;
    for conv_id in 1..=12 {
        let p = press::open_with_occasion(&world, &c, None, conv_id, Some("Press conference")).unwrap();
        let all_qs: Vec<_> = p.current.iter().chain(p.queue.iter()).collect();
        for q in all_qs {
            if q.text.contains("food bank") {
                saw_charity = true;
                assert_ne!(q.angle, press::Angle::Discipline, "charity work must not be Angle::Discipline: {}", q.text);
                assert!(!q.text.contains("Will there be consequences"), "charity work must not ask about consequences: {}", q.text);
                assert!(!q.text.contains("Let me ask you directly"), "warm charity question must not use probing lead: {}", q.text);
            }
            if q.text.contains("nightclub") {
                saw_discipline = true;
                assert_eq!(q.angle, press::Angle::Discipline);
                assert!(q.text.contains("Will there be consequences"));
            }
        }
    }
    assert!(saw_charity, "expected food bank question to appear in sampled pressers");
    assert!(saw_discipline, "expected nightclub discipline question to appear in sampled pressers");
}

#[test]
fn backing_player_guards_against_negative_llm_morale_and_double_memory() {
    let (world, mut c) = setup(7002);
    let (pid, full, last) = first_senior_player(&world, c.club_id);
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();

    // Force current question to be about `pid`.
    {
        let conv = c.talk.conversations.iter_mut().find(|x| x.id == id).unwrap();
        let pr = conv.presser.as_mut().unwrap();
        let q = pr.current.as_mut().unwrap();
        q.angle = press::Angle::Player;
        q.about = Some(Who::Player(pid));
        q.text = format!("{full} helped at a food bank. Nice to see that off the pitch — how pleased are you with him?");
        q.follow_up = false;
    }

    // Check led_plan clarifies player_morale is about the manager's words only.
    let plan = chat::prepare_led(
        &world,
        &c,
        id,
        &format!("We are incredibly proud of {full} and his commitment to the community."),
        None,
        1,
        true,
    )
    .unwrap();
    assert!(plan.prompt.system.contains("MANAGER'S words only"), "prompt must clarify manager's words only:\n{}", plan.prompt.system);

    let mood_before = c.talk.mood(pid);
    // Simulate local LLM mistakenly returning negative player_morale because the reporter is sceptical.
    let ai_turn1 = NpcReply {
        reply: "".into(),
        question: Some("So it's just a PR stunt? No consequences?".into()),
        tone: Some("sceptical".into()),
        changes: Some(serde_json::json!({
            "read_as": "back_players",
            "follow_up": true,
            "squad_morale": 0,
            "board_confidence": 0.0,
            "reporter": 0,
            "heat": 1,
            "player_morale": -4,
            "headline": "Boss backs player"
        })),
        ..NpcReply::default()
    };
    let v1 = chat::apply_led(
        &world,
        &mut c,
        id,
        &format!("We are incredibly proud of {full} and his commitment to the community."),
        None,
        Some(ai_turn1),
        true,
    )
    .unwrap();

    let mood_after1 = c.talk.mood(pid);
    assert!(mood_after1 > mood_before, "backing a player must increase mood, not drop it: {mood_before} -> {mood_after1}");
    let user_turn = v1.conv.turns.iter().rev().find(|t| t.user).unwrap();
    assert!(
        user_turn.note.as_deref().is_some_and(|n| n.contains(&format!("{last} will enjoy reading that."))),
        "positive reaction note should sit on the manager's turn: {:?}",
        user_turn.note
    );
    let follow_turn = v1.conv.turns.last().unwrap();
    assert!(!follow_turn.user && follow_turn.note.is_none(), "reporter follow-up turn must not carry player reaction note");
    let crits = c.talk.memory.of(Who::Player(pid)).iter().filter(|m| m.k == memory::Kind::Criticism).count();
    let praises = c.talk.memory.of(Who::Player(pid)).iter().filter(|m| m.k == memory::Kind::Praise).count();
    assert_eq!(crits, 0, "must not record criticism memory when backing a player");
    assert_eq!(praises, 1, "should record one praise memory");

    // Turn 2 (follow-up): manager defends the player neutrally/calmly, LLM again mistakenly outputs negative player_morale.
    let ai_turn2 = NpcReply {
        reply: "Fair enough, moving on.".into(),
        question: Some("What about the next match?".into()),
        tone: Some("sceptical".into()),
        changes: Some(serde_json::json!({
            "read_as": "calm",
            "follow_up": false,
            "squad_morale": 0,
            "board_confidence": 0.0,
            "reporter": 0,
            "heat": 0,
            "player_morale": -3
        })),
        ..NpcReply::default()
    };
    let v2 = chat::apply_led(
        &world,
        &mut c,
        id,
        "I would never allow community service to be dismissed as a mere stunt.",
        None,
        Some(ai_turn2),
        true,
    )
    .unwrap();
    assert_eq!(c.talk.mood(pid), mood_after1, "calm follow-up after backing player must not upset him");
    assert!(
        !v2.conv.turns.iter().any(|t| t.note.as_deref().is_some_and(|n| n.contains("won't be happy"))),
        "must never print 'won't be happy' after backing player"
    );
    assert_eq!(c.talk.memory.of(Who::Player(pid)).iter().filter(|m| m.k == memory::Kind::Criticism).count(), 0);
    assert_eq!(c.talk.memory.of(Who::Player(pid)).iter().filter(|m| m.k == memory::Kind::Praise).count(), 1, "no duplicate memory on follow-up");
}

#[test]
fn milestone_occasion_and_friendly_fixture_do_not_hijack_pre_match() {
    let (mut world, mut c) = setup(7003);
    let opp = world.clubs.iter().find(|cl| cl.id != c.club_id).unwrap().id;
    let comp = world.club(c.club_id).unwrap().competition_id;
    c.date = Date::new(2026, 7, 2);
    c.season.fixtures.clear();
    c.season.fixtures.push(Fixture {
        id: 9101,
        competition_id: comp,
        kind: FixtureKind::Friendly,
        round: 1,
        round_name: "Pre-season friendly".into(),
        date: c.date.add_days(2),
        home: c.club_id,
        away: opp,
        neutral: false,
        knockout: false,
        result: None,
        leg: 0,
        venue: None,
        kickoff: 15 * 60,
        televised: false,
    });

    // Opening without explicit occasion must NOT label a friendly 2 days away as "Pre-match".
    let p_general = press::open(&world, &c, None, 10).unwrap();
    assert_ne!(p_general.occasion, "Pre-match", "friendly fixture must not hijack occasion to Pre-match");

    // Opening a New Appointment milestone presser via diary preserves "New appointment".
    c.agenda.entries.clear();
    agenda::go(&world, &mut c, agenda::Place::PressRoom).unwrap();
    let today = c.date;
    let entry_id = agenda::book(
        &world,
        &mut c,
        agenda::Booking {
            kind: AgendaKind::PressConference,
            date: today,
            slot: Slot::Morning,
            invitees: None,
            urgent: true,
            auto: false,
            club: None,
            minute: None,
            now: false,
        },
    )
    .unwrap();
    if let Some(e) = c.agenda.entries.iter_mut().find(|e| e.id == entry_id) {
        e.label = Some("New appointment press conference — Chelmsford City".into());
        e.routine_key = Some("press_milestones".into());
    }
    let conv_id = agenda::open_meeting(&mut world, &mut c, entry_id).unwrap();
    let conv = c.talk.conversations.iter_mut().find(|x| x.id == conv_id).unwrap();
    let pr = conv.presser.as_mut().unwrap();
    assert_eq!(pr.occasion, "New appointment");

    // On a Transfers question on 2 July, led_plan omits friendly Fixture context and adds window-just-opened guidance.
    let q = pr.current.as_mut().unwrap();
    q.angle = press::Angle::Transfers;
    q.about = None;
    q.text = "The window's open. Are you in the market, and who are you looking at?".into();
    let conv_ro = c.talk.conversations.iter().find(|x| x.id == conv_id).unwrap();
    let plan = press::led_plan(&world, &c, conv_ro, "We only comment once a signing is official.", 1).unwrap();
    assert!(!plan.prompt.system.contains("Fixture context:"), "non-fixture question in appointment presser should omit friendly Fixture context");
    assert!(plan.prompt.system.contains("transfer window has only just opened"));
    assert!(plan.prompt.system.contains("standard measured (\"calm\")"));

    // AI Suggest prompt also carries press occasion & topic without friendly fixture noise.
    let (_, suggest_user, _) = chat::suggest_replies_prompt(&world, &c, conv_id).unwrap();
    assert!(suggest_user.contains("Press conference (New appointment)"));
    assert!(suggest_user.contains("topic: Transfers"));
    assert!(!suggest_user.contains("NEXT MATCH ("), "AI Suggest on transfer question should omit friendly NEXT MATCH");
}

#[test]
fn follow_ups_require_question_do_not_consume_planned_and_transfer_boundary_stays_calm() {
    let (world, mut c) = setup(7004);
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let (planned, asked_start) = {
        let conv = c.talk.conversations.iter_mut().find(|x| x.id == id).unwrap();
        let pr = conv.presser.as_mut().unwrap();
        pr.current.as_mut().unwrap().angle = press::Angle::Transfers;
        (pr.planned, pr.asked)
    };
    assert_eq!(asked_start, 1);

    // 1) Genuine follow-up ending in '?' does NOT consume a planned main question slot.
    let ai_real_follow = NpcReply {
        reply: "".into(),
        question: Some("So you're not signing anyone at all?".into()),
        tone: Some("sceptical".into()),
        changes: Some(serde_json::json!({
            "read_as": "deflect",
            "follow_up": true,
            "heat": 1,
            "reporter": -1
        })),
        ..NpcReply::default()
    };
    let v1 = chat::apply_led(&world, &mut c, id, "Our priority is building team culture.", None, Some(ai_real_follow), true).unwrap();
    let pr1 = v1.conv.presser.as_ref().unwrap();
    assert_eq!(pr1.follow_ups, 1);
    assert_eq!(pr1.asked, 1, "follow-up must NOT increment asked (main questions)");
    assert_eq!(pr1.planned, planned);
    assert!(pr1.current.as_ref().is_some_and(|q| q.follow_up));

    // 2) Professional "once official" boundary softens harsh deflect penalty into Calm.
    let heat_before = pr1.heat;
    let ai_harsh = NpcReply {
        reply: "Fair enough.".into(),
        question: Some("How are training levels?".into()),
        tone: Some("sceptical".into()),
        changes: Some(serde_json::json!({
            "read_as": "deflect",
            "follow_up": false,
            "heat": 2,
            "reporter": -2
        })),
        ..NpcReply::default()
    };
    let v2 = chat::apply_led(
        &world,
        &mut c,
        id,
        "I will address transfer rumors only once a player is officially in our shirt.",
        None,
        Some(ai_harsh),
        true,
    )
    .unwrap();
    assert!(v2.conv.presser.as_ref().is_some_and(|p| p.current.is_none() && p.asked == 1), "nobody has the floor yet");
    let v2 = press::call_on(&world, &mut c, id, None).unwrap();
    assert_eq!(v2.conv.turns.last().unwrap().text, "How are training levels?", "the press officer takes the one whose question the model has worded");
    let pr2 = v2.conv.presser.as_ref().unwrap();
    assert!(pr2.heat <= heat_before, "professional 'once official' transfer boundary should not spike room heat");
    assert_eq!(pr2.asked, 2, "moving to next main question increments asked to 2");

    // 3) Statement-only `follow_up: true` (no '?') is demoted to a normal reaction and advances to next reporter.
    let ai_statement_follow = NpcReply {
        reply: "".into(),
        question: Some("Strong words for a pre-friendlies presser, but fans want signings.".into()),
        tone: Some("sceptical".into()),
        changes: Some(serde_json::json!({
            "read_as": "calm",
            "follow_up": true,
            "heat": 0,
            "reporter": 0
        })),
        ..NpcReply::default()
    };
    let v3 = chat::apply_led(&world, &mut c, id, "We are focused on the squad.", None, Some(ai_statement_follow), true).unwrap();
    let v3 = press::call_on(&world, &mut c, id, None).unwrap();
    let pr3 = v3.conv.presser.as_ref().unwrap();
    assert_eq!(pr3.follow_ups, 1, "non-question follow_up must be demoted");
    assert_eq!(pr3.asked, 3, "demoted statement follow-up must advance to the next main question");
    assert!(
        v3.conv.turns.iter().any(|t| !t.user && t.text.contains("fans want signings")),
        "demoted statement text should still appear as the reporter's reaction"
    );
}

#[test]
fn partial_verdict_empty_reply_parse_approach_button_and_pick_reporter() {
    let (world, mut c) = setup(7005);
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();

    // Partial verdict keeps valid fields and maps synonyms, while all-bad returns None.
    let partial = serde_json::json!({
        "read_as": "cautious",
        "squad_morale": 2,
        "board_confidence": "loads",
        "heat": -1
    });
    let pv = press::read_verdict(&partial).expect("partial verdict should still parse valid keys");
    assert_eq!(pv.read_as, Some(Approach::Calm));
    assert_eq!(pv.squad, 2.0);
    assert_eq!(pv.board, 0.0);
    assert_eq!(pv.heat, -1.0);
    assert!(chat::verdict_readable(&world, &c, id, &partial));

    let broken = serde_json::json!({"board_confidence": "loads"});
    assert!(press::read_verdict(&broken).is_none());
    assert!(!chat::verdict_readable(&world, &c, id, &broken), "verdict_readable must use press::read_verdict for pressers");

    // parse_reply accepts intentionally empty reply when question carries a follow-up.
    let parsed = chat::parse_reply(r#"{"reply": "", "question": "Are you sure about that?", "tone": "sceptical", "changes": {"follow_up": true}}"#)
        .expect("empty reply with non-empty question must parse");
    assert_eq!(parsed.reply, "");
    assert_eq!(parsed.question.as_deref(), Some("Are you sure about that?"));

    // Quick-approach button click expands to a real line in prepare_led (never "") and fallback has no " | ".
    let btn_plan = chat::prepare_led(&world, &c, id, "", Some(Approach::Humour), 1, true).unwrap();
    assert!(!btn_plan.prompt.user.contains("\"\""), "approach button must not send empty string to LLM: {}", btn_plan.prompt.user);
    assert!(!btn_plan.fallback.contains(" | "), "press fallback must not contain raw ' | ' pipe: {}", btn_plan.fallback);

    // A follow-up of the model has to be answered: calling on somebody else does not make it go away.
    let ai_f = NpcReply {
        reply: "".into(),
        question: Some("Really? Are you joking?".into()),
        tone: Some("sceptical".into()),
        changes: Some(serde_json::json!({"read_as": "humour", "follow_up": true})),
        ..NpcReply::default()
    };
    let v_follow = chat::apply_led(&world, &mut c, id, "", Some(Approach::Humour), Some(ai_f), true).unwrap();
    let pr = v_follow.conv.presser.as_ref().unwrap();
    assert!(pr.current.as_ref().is_some_and(|q| q.follow_up) && pr.hands.is_empty());
    for by in 0..pr.reporters.len() {
        assert!(press::call_on(&world, &mut c, id, Some(by)).is_err());
    }
    let after = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    assert!(after.turns.last().unwrap().text == "Really? Are you joking?", "the follow-up still waits for an answer");
}

#[test]
fn structured_headlines_ground_quotes_sync_news_body_and_write_press_summary() {
    let (world, mut c) = setup(7006);
    let (pid, full, last) = first_senior_player(&world, c.club_id);
    let mut opening = Opening::default_for(Kind::Press { fixture: None });
    opening.occasion = Some("New appointment".into());
    let id = chat::start_with(&world, &mut c, Kind::Press { fixture: None }, opening).unwrap();

    // Answer every planned question so the conference finishes cleanly.
    let mut step = 0usize;
    while c.talk.conversations.iter().find(|x| x.id == id).unwrap().open && step < 12 {
        // Hands up: the press officer picks.
        let _ = press::call_on(&world, &mut c, id, None);
        let (text, ans_approach) = if step == 0 {
            {
                let conv = c.talk.conversations.iter_mut().find(|x| x.id == id).unwrap();
                let pr = conv.presser.as_mut().unwrap();
                let q = pr.current.as_mut().unwrap();
                q.angle = press::Angle::Player;
                q.about = Some(Who::Player(pid));
            }
            (format!("We are proud of {full} and his community work."), Approach::BackPlayers)
        } else if step == 1 {
            {
                let conv = c.talk.conversations.iter_mut().find(|x| x.id == id).unwrap();
                let pr = conv.presser.as_mut().unwrap();
                pr.current.as_mut().unwrap().angle = press::Angle::Transfers;
            }
            ("I will address transfer rumors only once a player is officially in our shirt.".into(), Approach::Calm)
        } else {
            ("Our priority is building a strong team culture for the whole season.".into(), Approach::Calm)
        };
        chat::apply(&world, &mut c, id, &text, Some(ans_approach), None).unwrap();
        step += 1;
    }

    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    assert!(!conv.open, "conference should finish");

    // Closing summary is press-specific, never "talked about the press conference; nothing changed".
    let summary = conv.summary.as_deref().unwrap_or("");
    assert!(summary.contains("new appointment press conference"), "expected press-specific summary, got: {summary}");
    assert!(summary.contains("reporters;"), "expected reporter count in summary, got: {summary}");
    assert!(!summary.contains("nothing changed"), "summary should not say 'nothing changed': {summary}");
    assert!(summary.contains(&last), "summary should reflect player morale boost for {last}: {summary}");

    // Headline prompt uses numbered Q&A topics.
    let hp = press::headline_prompt(&world, &c, &conv).unwrap();
    assert!(hp.system.contains("[0] ("), "headline_prompt should include numbered topic pairs:\n{}", hp.system);
    assert!(hp.system.contains("Never invent facts or fabricate words inside quotes"));

    // Quote-fidelity check catches fabricated "'ADD HIM WHEN OFFICIAL!'" and allows grounded quotes.
    let quotes: Vec<String> = conv.quotes.iter().map(|(_, q)| q.clone()).collect();
    assert!(
        !press::headline_quotes_grounded("BOSS DODGES TRANSFERS: 'ADD HIM WHEN OFFICIAL!' SHOUTS MANAGER", &quotes),
        "fabricated quoted speech must fail grounding"
    );
    assert!(
        press::headline_quotes_grounded(&format!("BOSS PROUD OF {last} COMMUNITY WORK"), &quotes),
        "unquoted accurate headline must pass"
    );
    assert!(
        press::headline_quotes_grounded("BOSS: 'BUILDING A STRONG TEAM CULTURE'", &quotes),
        "exact quoted phrase from manager must pass"
    );

    // Structured rewrite rejects fabricated headline #0 (keeping template), applies grounded #1/#2 with exact quote_idx, and syncs news.body.
    let raw = format!(
        r#"<think>drafting</think>{{"headlines": [
            {{"text": "BOSS DODGES: 'ADD HIM WHEN OFFICIAL!' SHOUTS MANAGER", "quote_idx": 1}},
            {{"text": "BOSS PRAISES {last} FOR COMMUNITY WORK", "quote_idx": 0}},
            {{"text": "CLUB FOCUSED ON STRONG TEAM CULTURE", "quote_idx": 2}}
        ]}}"#
    );
    let parsed = press::parse_headlines_structured(&raw);
    assert_eq!(parsed.len(), 3);
    let template_h0 = conv.presser.as_ref().unwrap().headlines[0].text.clone();
    press::reword_headlines_structured(&world, &mut c, id, parsed);

    let after = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    let hs = &after.presser.as_ref().unwrap().headlines;
    assert_eq!(hs[0].text, template_h0, "fabricated quote headline must be rejected in favor of safe template");
    assert!(!hs[0].by_ai);
    if hs.len() >= 2 {
        assert_eq!(hs[1].text, format!("BOSS PRAISES {last} FOR COMMUNITY WORK"));
        assert!(hs[1].quote.contains("community work"), "quote_idx 0 must pair community quote: {}", hs[1].quote);
        assert!(hs[1].by_ai);
        // News item headline AND body should both be updated.
        let news_item = c.news.items.iter().rev().find(|n| n.source == hs[1].outlet).unwrap();
        assert!(news_item.headline.contains("COMMUNITY WORK"), "news headline should update: {}", news_item.headline);
        assert_eq!(news_item.body, hs[1].text, "news body must stay synced with rewritten headline");
    }
}

#[test]
fn qa_press_nation_pool_name_sanitizer_pov_addressee_negative_stance_and_community_presets() {
    let (mut world, mut c) = setup(7007);

    // 1. Placeholder journalist name sanitization ("CRCPress1" -> real surname).
    assert!(fsw_core::database::depth::is_placeholder_journalist_name("CRCPress1"));
    assert!(fsw_core::database::depth::is_placeholder_journalist_name("ENGPress2"));
    assert!(fsw_core::database::depth::is_placeholder_journalist_name("Journalist 4"));
    assert!(!fsw_core::database::depth::is_placeholder_journalist_name("Pressman"));
    assert!(!fsw_core::database::depth::is_placeholder_journalist_name("Koutroumbis"));

    // Inject foreign outlets & journalists plus a CRCPress1 placeholder into the world.
    let foreign_nations = [
        ("AUS", "Australia", "FTBL Australia"),
        ("CRC", "Costa Rica", "La Nación Deportes"),
        ("GER", "Germany", "Sport Bild"),
        ("UKR", "Ukraine", "Football.ua"),
    ];
    let mut next_nation_id = world.nations.iter().map(|n| n.id).max().unwrap_or(0) + 1;
    let mut next_outlet_id = world.media_outlets.iter().map(|o| o.id).max().unwrap_or(0) + 1;
    let mut next_j_id = world.journalists.iter().map(|j| j.id).max().unwrap_or(0) + 1;
    let template_j = world.journalists[0].clone();
    let template_o = world.media_outlets[0].clone();
    for (code, name, outlet_name) in foreign_nations {
        if !world.nations.iter().any(|n| n.code == code) {
            world.nations.push(fsw_core::model::Nation {
                id: next_nation_id,
                code: code.into(),
                name: name.into(),
                record: Default::default(),
            });
            next_nation_id += 1;
        }
        let mut o = template_o.clone();
        o.id = next_outlet_id;
        o.name = outlet_name.into();
        o.region = Some(name.into());
        o.reach = fsw_core::model::MediaReach::National;
        world.media_outlets.push(o);
        for k in 0..3 {
            let mut j = template_j.clone();
            j.id = next_j_id;
            j.outlet_id = next_outlet_id;
            j.person.nationality = code.into();
            j.person.first_name = if code == "CRC" { "Omar".into() } else { format!("Foreign{k}") };
            j.person.last_name = if code == "CRC" { format!("CRCPress{}", k + 1) } else { format!("Writer{k}") };
            j.influence = 95; // even with very high influence, foreign press must NOT crowd out domestic reporters
            world.journalists.push(j);
            next_j_id += 1;
        }
        next_outlet_id += 1;
    }

    // Running sanitize_journalist_names must clean every CRCPress* surname.
    fsw_core::database::depth::sanitize_journalist_names(&mut world);
    assert!(
        world
            .journalists
            .iter()
            .all(|j| !fsw_core::database::depth::is_placeholder_journalist_name(&j.person.last_name)),
        "no journalist may retain a placeholder surname after sanitize_journalist_names"
    );

    // 2. Press conference for an English club draws domestic English reporters, not foreign outlets.
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    let pr = conv.presser.as_ref().unwrap();
    for rep in &pr.reporters {
        assert!(
            !matches!(
                rep.outlet.as_str(),
                "FTBL Australia" | "La Nación Deportes" | "Sport Bild" | "Football.ua"
            ),
            "English club presser must not draw foreign outlet: {:?}",
            rep
        );
        assert!(
            !rep.name.contains("Press1"),
            "reporter name must never contain placeholder ID: {}",
            rep.name
        );
    }

    // Q2+ queued questions must never carry a repeated "Morning. " greeting.
    assert!(
        pr.queue.iter().all(|q| !q.text.starts_with("Morning. ")),
        "queued questions after Q1 must not repeat 'Morning. ': {:?}",
        pr.queue
    );

    // 3. Journalist POV & wrong-addressee guards + prompt structure.
    assert!(
        press::speaks_for_club("Is that a joke? Thomas Beelen is at Feyenoord. We don't have that kind of budget for a summer friendly."),
        "must catch club-POV 'We don't have that kind of budget' even when a '?' is present"
    );
    assert!(
        !press::speaks_for_club("Do you think your club has the budget to sign him?"),
        "normal reporter question addressing manager as 'you' must pass"
    );
    let active_by = pr.current.as_ref().unwrap().by;
    let other_rep = pr.reporters.iter().enumerate().find(|(i, _)| *i != active_by).unwrap().1;
    let other_first = other_rep.name.split_whitespace().next().unwrap();
    assert!(
        press::addresses_other_reporter(
            &format!("{other_first}, do you believe the manager is backing his players?"),
            &pr.reporters,
            active_by
        ),
        "must catch journalist addressing another journalist instead of the manager"
    );
    let led_plan = press::led_plan(&world, &c, &conv, "We are focused on the match.", 1).unwrap();
    assert!(
        led_plan.prompt.system.contains("STRICT POV & ADDRESSEE RULES"),
        "press prompt must prominently anchor journalist POV and direct-to-manager rules"
    );

    // 4. Off-topic unrealistic transfer reply on a Player question must NOT trigger "The players will like reading that."
    let (pid, full, _) = first_senior_player(&world, c.club_id);
    if let Some(cv) = c.talk.conversations.iter_mut().find(|x| x.id == id) {
        if let Some(p) = cv.presser.as_mut() {
            if let Some(q) = p.current.as_mut() {
                q.angle = press::Angle::Player;
                q.about = Some(Who::Player(pid));
                q.text = format!("What do you need from {full} this season?");
            }
        }
    }
    let v_offtopic = chat::apply_led(
        &world,
        &mut c,
        id,
        "We're going all-in to sign Thomas Beelen from Feyenoord this week, whatever it costs.",
        None,
        Some(NpcReply {
            reply: "Is that a joke? Thomas Beelen is at Feyenoord. We don't have that kind of budget.".into(),
            question: Some("Morning. Moving on, what is your target for the league?".into()),
            tone: Some("sceptical".into()),
            changes: Some(serde_json::json!({
                "read_as": "confident",
                "follow_up": false,
                "squad_morale": 2,
                "heat": 1
            })),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();
    assert!(
        !v_offtopic.conv.turns.iter().any(|t| t.note.as_deref().is_some_and(|n| n.contains("The players will like reading that."))),
        "off-topic unrealistic transfer claim on a player question must not emit 'The players will like reading that.'"
    );
    assert!(
        !v_offtopic.conv.turns.iter().any(|t| !t.user && t.text.starts_with("Morning. ")),
        "mid-conference AI question must strip repeated 'Morning. ' prefix"
    );

    // 5. Harsh public player/squad criticism logs symmetrically to ON THE RECORD TODAY.
    let v_crit = chat::apply_led(
        &world,
        &mut c,
        id,
        &format!("Half this squad isn't good enough for this level — especially {full}, he's been lazy in training and we need to replace him."),
        None,
        Some(NpcReply {
            reply: "Strong words to aim at your own dressing room.".into(),
            question: Some("Are you planning to drop him for the next match?".into()),
            tone: Some("sceptical".into()),
            changes: Some(serde_json::json!({
                "read_as": "blame_players",
                "follow_up": true,
                "squad_morale": -3,
                "heat": 2
            })),
            ..NpcReply::default()
        }),
        true,
    )
    .unwrap();
    let stances = &v_crit.conv.presser.as_ref().unwrap().stances;
    assert!(
        stances.iter().any(|(k, s, _)| (k == &format!("player:{pid}") || k == "squad") && *s < 0),
        "harsh public player/squad criticism must log a negative stance under ON THE RECORD TODAY: {stances:?}"
    );

    // 6. Community/charity press question produces off-pitch quick-reply presets (not training-pitch ones).
    if let Some(cv) = c.talk.conversations.iter_mut().find(|x| x.id == id) {
        if let Some(p) = cv.presser.as_mut() {
            if let Some(q) = p.current.as_mut() {
                q.angle = press::Angle::Player;
                q.about = Some(Who::Player(pid));
                q.text = format!("{full} helped at a local food bank this week — how pleased are you with him?");
            }
        }
    }
    let view_comm = chat::view(&world, &c, c.talk.conversations.iter().find(|x| x.id == id).unwrap());
    assert!(
        view_comm.suggested_replies.iter().any(|s| s.text.to_lowercase().contains("community")),
        "food bank / charity question should offer community quick-reply presets: {:?}",
        view_comm.suggested_replies
    );
    assert!(
        view_comm.suggested_replies.iter().all(|s| !s.text.to_lowercase().contains("earn and keep their shirt")),
        "food bank / charity question must not show generic training/shirt presets: {:?}",
        view_comm.suggested_replies
    );
}

#[test]
fn press_led_prompt_avoids_bold_words_anchor_and_enforces_fresh_rule() {
    let (world, mut c) = setup(7011);
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let plan = chat::prepare_led(
        &world,
        &c,
        id,
        "We respect the opposition, but our focus is on executing our own game plan.",
        None,
        1,
        true,
    )
    .unwrap();
    assert!(
        !plan.prompt.system.contains("\"Bold words.\"") && !plan.prompt.system.contains("\"Fair enough.\""),
        "press led_prompt must not embed literal stock phrases that local models anchor on:\n{}",
        plan.prompt.system
    );
    assert!(
        plan.prompt.system.contains(fsw_core::talk::fresh::RULE),
        "press led_prompt must carry fresh::RULE alongside the conference transcript:\n{}",
        plan.prompt.system
    );
}
