//! AI-led chats: the model's verdict decides what changes, inside the caps;
//! a broken verdict changes nothing; typed words are not matched to
//! keywords first; prompts stay inside the context budget.

use fsw_core::career::{self, Career, Seat};
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Kind, NpcReply};
use fsw_core::talk::prompt::MAX_TOKENS;
use fsw_core::talk::{grounding, relations, verdict, Who};
use fsw_core::{generate, Pack};
use serde_json::json;

fn start(seed: u64) -> (World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (world, c)
}

fn a_player(world: &World, c: &Career) -> u32 {
    world.squad(c.club_id).next().unwrap().id
}

fn reply(text: &str, changes: serde_json::Value) -> NpcReply {
    NpcReply { reply: text.into(), changes: Some(changes), ..NpcReply::default() }
}

#[test]
fn the_verdict_decides_inside_the_caps() {
    let (world, mut c) = start(41);
    let p = a_player(&world, &c);
    let kind = Kind::Player { player: p };
    let id = chat::start(&world, &mut c, kind).unwrap();
    // A line the keyword rules would have read as praise ("great"): the model judges it as sarcasm.
    let plan = chat::prepare_led(&world, &c, id, "Great, another sloppy week from you.", None, 1, true).unwrap();
    assert!(plan.led);
    assert!(plan.prompt.tokens <= MAX_TOKENS(), "{} tokens:\n{}", plan.prompt.tokens, plan.prompt.system);
    assert!(plan.prompt.system.contains("Allowed changes"), "{}", plan.prompt.system);
    assert!(!plan.prompt.system.contains("The outcome is decided"));
    let mood0 = c.talk.mood(p);
    let v = chat::apply_led(
        &world,
        &mut c,
        id,
        "Great, another sloppy week from you.",
        None,
        Some(reply("Sarcasm, boss? I've been grafting.", json!({"morale": -40, "relationship": -2, "view_of_you": "disliked", "happiness": -1}))),
        true,
    )
    .unwrap();
    // Morale capped per reply.
    assert_eq!(i32::from(c.talk.mood(p)) - i32::from(mood0), -verdict::MORALE_TURN());
    // The stored change (the baseline also follows his mood).
    let key = format!("{}>{}", Who::Player(p).key(), Who::User.key());
    assert_eq!(c.talk.rels.get(&key).unwrap().trust, -2);
    assert_eq!(c.talk.regard_of(Who::Player(p)), -1);
    assert_eq!(c.talk.glow.get(&p).copied(), Some(-1));
    assert_eq!(v.conv.turns.last().unwrap().text, "Sarcasm, boss? I've been grafting.");
    assert!(v.conv.turns.last().unwrap().by_ai);

    // Relationship is capped per chat.
    for _ in 0..10 {
        if !c.talk.conversations.iter().find(|x| x.id == id).unwrap().open {
            break;
        }
        chat::apply_led(&world, &mut c, id, "Sorry.", None, Some(reply("Fine.", json!({"relationship": 25, "patience": 2}))), true).unwrap();
    }
    let moved = i32::from(c.talk.rels.get(&key).unwrap().trust) + 2;
    assert!(moved <= verdict::RELATIONSHIP_CHAT() + 2, "moved {moved}");
    assert!(moved > 0);
}

#[test]
fn a_broken_verdict_changes_nothing() {
    let (world, mut c) = start(42);
    let p = a_player(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Player { player: p }).unwrap();
    let mood0 = c.talk.mood(p);
    let rel0 = relations::get(&world, &c, Who::Player(p), Who::User);
    // Promising minutes in words, but the verdict is garbage: no promise, no change.
    let v = chat::apply_led(&world, &mut c, id, "You'll get more minutes, I promise.", None, Some(reply("Right.", json!({"morale": "loads"}))), true).unwrap();
    assert_eq!(c.talk.mood(p), mood0);
    assert_eq!(relations::get(&world, &c, Who::Player(p), Who::User), rel0);
    assert!(!v.conv.promised);
    assert_eq!(v.conv.turns.last().unwrap().text, "Right.");
}

#[test]
fn promises_and_goodbyes_come_from_the_verdict() {
    let (world, mut c) = start(43);
    let p = a_player(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Player { player: p }).unwrap();
    let v = chat::apply_led(
        &world,
        &mut c,
        id,
        "Stick with it, you'll be starting soon.",
        None,
        Some(reply("I'll hold you to that.", json!({"promise": "playing_time", "morale": 3}))),
        true,
    )
    .unwrap();
    assert!(v.conv.promised);
    assert!(c.talk.promises.contains_key(&p));
    let v = chat::apply_led(&world, &mut c, id, "Right, crack on.", None, Some(reply("Cheers, boss.", json!({"close": "goodbye"}))), true).unwrap();
    assert!(!v.conv.open);
    assert!(!v.conv.ended_by_them);
}

#[test]
fn an_agent_can_soften_or_harden() {
    let (world, mut c) = start(44);
    let p = world.players.iter().find(|p| p.club_id == Some(c.club_id) && p.agent_id.is_some()).unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Agent { player: p }).unwrap();
    let v =
        chat::apply_led(&world, &mut c, id, "He'd be our main man.", None, Some(reply("Now we're talking.", json!({"wage_demand": -9, "morale": 5}))), true)
            .unwrap();
    // Per reply cap, and morale is not something an agent chat can change.
    assert_eq!(i32::from(v.conv.concession), verdict::WAGE_TURN());
}

#[test]
fn grounding_rule_is_in_prompts_and_can_be_switched_off() {
    let (world, mut c) = start(45);
    let p = a_player(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Player { player: p }).unwrap();
    let plan = chat::prepare_led(&world, &c, id, "How are you?", None, 1, true).unwrap();
    assert!(plan.prompt.system.contains("self-contained football world"));
    let known_name = world.players[0].person.last_name.clone();
    assert!(grounding::verify(&world, &c, &plan.prompt.system, &format!("Did you see {known_name} yesterday?")).is_ok());
    let bad = grounding::verify(&world, &c, &plan.prompt.system, "Honestly I watched Drogba clips all night.").unwrap_err();
    assert!(bad.iter().any(|b| b == "Drogba"), "{bad:?}");
}

#[test]
fn matchday_assistant_prompt_grounds_time_venue_and_today_not_tomorrow() {
    let (world, mut c) = start(46);
    // Find the first unplayed home fixture and set career date to that matchday.
    let fx = c
        .season
        .fixtures
        .iter()
        .find(|f| f.home == c.club_id && !f.neutral && f.result.is_none())
        .expect("home fixture")
        .clone();
    let opp_name = world.club(fx.away).unwrap().name.clone();
    let stadium_name = world.club(c.club_id).and_then(|cl| world.stadium(cl.stadium_id)).unwrap().name.clone();
    c.date = fx.date;
    c.agenda.now = Some(fsw_core::career::agenda::Now {
        date: fx.date,
        slot: fsw_core::career::agenda::Slot::Morning,
        place: fsw_core::career::agenda::Place::Stadium,
        day_over: false,
        minute: 10 * 60 + 30,
        away: None,
    });

    let staff = world
        .club_staff(c.club_id)
        .find(|s| s.role == fsw_core::model::StaffRole::AssistantManager)
        .or_else(|| world.club_staff(c.club_id).next())
        .expect("club staff")
        .id;

    // 1. Whereabouts grounding must NOT vanish on matchday.
    let now_note = fsw_core::talk::whereabouts::describe_now(&world, &c, Who::Staff(staff)).expect("matchday whereabouts note");
    assert!(now_note.contains("10:30"), "should contain exact clock: {now_note}");
    assert!(now_note.contains(&stadium_name), "should contain stadium name: {now_note}");
    assert!(now_note.contains("HOME"), "should specify HOME on home matchday: {now_note}");

    // 2. Prompt must clearly state MATCHDAY TODAY, HOME stadium, and omit Tomorrow's training & unprompted training_adjust.
    let conv_id = chat::start(&world, &mut c, Kind::Staff { staff }).unwrap();
    let plan = chat::prepare_led(&world, &c, conv_id, "hows everything?", None, 1, true).unwrap();
    let sys = &plan.prompt.system;
    assert!(plan.prompt.tokens <= MAX_TOKENS(), "prompt exceeded budget: {}", plan.prompt.tokens);
    assert!(sys.contains("MATCHDAY TODAY"), "missing MATCHDAY TODAY:\n{sys}");
    assert!(sys.contains("Today's match is TODAY, NOT tomorrow"), "missing anti-tomorrow guard:\n{sys}");
    assert!(sys.contains("NOT an away trip"), "missing home-venue guard:\n{sys}");
    assert!(sys.contains(&opp_name), "missing opponent name:\n{sys}");
    assert!(sys.contains("Today's schedule: MATCHDAY"), "missing matchday schedule note:\n{sys}");
    assert!(!sys.contains("Tomorrow's scheduled training"), "should not prime tomorrow training on matchday:\n{sys}");
    assert!(!sys.contains("\"training_adjust\""), "should omit training_adjust schema on casual matchday check-in:\n{sys}");

    // 3. Matchday grounding check catches both 'tomorrow' and 'trip to <opp>' hallucinations on a home matchday.
    let err1 = grounding::matchday_issue(&world, &c, sys, "We need to tighten up aerial marking for tomorrow.");
    assert!(err1.is_some(), "should catch 'for tomorrow' on matchday");
    let err2 = grounding::matchday_issue(&world, &c, sys, &format!("We'll get fresh for tomorrow's trip to {opp_name}."));
    let err2_msg = err2.expect("should catch tomorrow + away trip on home matchday");
    assert!(err2_msg.contains("TODAY"), "{err2_msg}");
    assert!(err2_msg.contains("HOME"), "{err2_msg}");
    let clean = grounding::matchday_issue(
        &world,
        &c,
        sys,
        &format!("The lads are sharp for today's home game at {stadium_name} against {opp_name}, and we'll do recovery tomorrow."),
    );
    assert!(clean.is_none(), "valid matchday reply should pass cleanly: {clean:?}");
}

#[test]
fn training_adjust_requires_manager_request_or_approval() {
    let (world, mut c) = start(47);
    let staff = world
        .club_staff(c.club_id)
        .find(|s| s.role == fsw_core::model::StaffRole::AssistantManager)
        .or_else(|| world.club_staff(c.club_id).next())
        .expect("club staff")
        .id;
    let conv_id = chat::start(&world, &mut c, Kind::Staff { staff }).unwrap();
    let tom_idx = usize::from(c.date.add_days(1).weekday());
    let before_sched = c.training.schedule[tom_idx];

    // Hallucinated training_adjust when user is merely correcting a date mistake must be ignored.
    let v = chat::apply_led(
        &world,
        &mut c,
        conv_id,
        "tomorrow? the match is today",
        None,
        Some(reply("My bad, boss.", json!({"training_adjust": "recovery"}))),
        true,
    )
    .unwrap();
    assert_eq!(c.training.schedule[tom_idx], before_sched, "unprompted training_adjust must not mutate schedule");
    assert!(
        !v.conv.log.iter().any(|l| l.text.contains("Training updated")),
        "unprompted training_adjust must not log an action"
    );

    // Explicit manager request to switch training to recovery IS honoured.
    let v2 = chat::apply_led(
        &world,
        &mut c,
        conv_id,
        "Switch tomorrow's training to recovery please",
        None,
        Some(reply("Sorted, boss — recovery and rest tomorrow.", json!({"training_adjust": "recovery"}))),
        true,
    )
    .unwrap();
    assert_eq!(c.training.schedule[tom_idx][0], fsw_core::career::training::Session::Recovery);
    assert_eq!(c.training.schedule[tom_idx][1], fsw_core::career::training::Session::Rest);
    assert!(
        v2.conv.log.iter().any(|l| l.text.contains("Training updated")),
        "explicit request should log training update"
    );
}

#[test]
fn memory_truncation_strips_dangling_connectors() {
    let (_world, mut c) = start(48);
    let who = Who::Staff(1);
    fsw_core::talk::memory::remember(
        &mut c,
        who,
        fsw_core::talk::memory::Kind::Talk,
        &[Who::User],
        "The group discussed focusing on the Liverpool home game and also reviewing the defensive shape with Cole Palmer, Jordan Henderson, and several senior players",
        1,
        5,
    );
    let mem = c.talk.memory.of(who).last().expect("saved memory");
    let rendered = mem.line();
    assert!(!rendered.ends_with(" and"), "should not end with dangling 'and': {rendered}");
    assert!(!rendered.ends_with(','), "should not end with dangling comma: {rendered}");

    // Legacy saved memory already ending in a dangling connector also renders cleanly.
    let legacy = fsw_core::talk::memory::Mem {
        d: c.date,
        k: fsw_core::talk::memory::Kind::Talk,
        w: vec![Who::User],
        t: "The manager was accused by Cole Palmer, Jordan Henderson, and".into(),
        e: 0,
        i: 5,
        n: 0,
        src: None,
    };
    let legacy_line = legacy.line();
    assert!(legacy_line.ends_with("Jordan Henderson"), "legacy dangling tail should be cleaned: {legacy_line}");
}

#[test]
fn non_matchday_hourly_training_and_face_to_face_location_grounding() {
    let (world, mut c) = start(49);
    // Pick a weekday at least 3 days before the next fixture so it's a normal training day.
    let fx = c
        .season
        .fixtures
        .iter()
        .find(|f| f.home == c.club_id && !f.neutral && f.result.is_none())
        .expect("home fixture")
        .clone();
    let training_day = fx.date.add_days(-4);
    c.date = training_day;
    let wd = usize::from(training_day.weekday()) % 7;
    // Schedule 10:00 (slot index 1) to SetPieces explicitly.
    c.training.hourly[wd][1] = fsw_core::career::training::Session::SetPieces;
    c.agenda.now = Some(fsw_core::career::agenda::Now {
        date: training_day,
        slot: fsw_core::career::agenda::Slot::Morning,
        place: fsw_core::career::agenda::Place::Office,
        day_over: false,
        minute: 10 * 60 + 15,
        away: None,
    });

    let coach = world
        .club_staff(c.club_id)
        .find(|s| matches!(s.role, fsw_core::model::StaffRole::AssistantManager | fsw_core::model::StaffRole::Coach))
        .expect("coach")
        .id;

    // 1. Remote whereabouts reflects the ACTUAL hourly session (Set pieces), not generic pitch text.
    let remote_note = fsw_core::talk::whereabouts::describe_now(&world, &c, Who::Staff(coach)).expect("coach whereabouts");
    assert!(remote_note.contains("10:15"), "should include exact clock: {remote_note}");
    assert!(remote_note.to_lowercase().contains("set pieces"), "should reflect hourly SetPieces session: {remote_note}");
    assert!(remote_note.contains("at the Training Ground"), "remote coach should be at Training Ground: {remote_note}");
    assert!(remote_note.contains("at the Office"), "manager should be at Office: {remote_note}");

    // 2. Today's schedule summary lists the active hourly session.
    let sched = fsw_core::talk::whereabouts::today_schedule_summary(&world, &c).expect("today schedule");
    assert!(sched.contains("10:00 Set pieces (now)"), "should show live hourly slot: {sched}");

    // 3. Face-to-face in the Office must NOT contradict conv.place with routine Training Ground whereabouts!
    let f2f = fsw_core::talk::whereabouts::describe_for_conv(&world, &c, Who::Staff(coach), fsw_core::talk::comms::Place::Office, true);
    assert!(f2f.contains("face to face with the manager at the Club Office"), "face-to-face should use conv.place: {f2f}");
    assert!(!f2f.contains("at the Training Ground"), "face-to-face in office must not say at Training Ground: {f2f}");

    // 4. Quick Word and Assistant club_knowledge both include exact clock, location, and relative match line.
    let qw = fsw_core::talk::quick::quick_word_prompt(&world, &c, Who::Staff(coach), "How did the session go?");
    assert!(qw.system.contains("10:15"), "Quick Word missing clock:\n{}", qw.system);
    assert!(qw.system.contains("NEXT MATCH (in 4 days"), "Quick Word missing relative match:\n{}", qw.system);

    let kb = fsw_core::career::assistant::club_knowledge(&world, &c, "when is our next match?").join("\n");
    assert!(kb.contains("10:15"), "Assistant club_knowledge missing clock:\n{kb}");
    assert!(kb.contains("at the Office"), "Assistant club_knowledge missing manager location:\n{kb}");
    assert!(kb.contains("NEXT MATCH (in 4 days"), "Assistant club_knowledge missing relative match:\n{kb}");
    assert!(kb.contains("10:00 Set pieces (now)"), "Assistant club_knowledge missing today's schedule:\n{kb}");

    // 5. Generalised temporal grounding catches 'today' and 'tomorrow' when next match is 4 days away.
    let opp_name = world.club(fx.away).unwrap().name.clone();
    assert!(
        grounding::temporal_match_issue(&world, &c, &qw.system, &format!("We're ready for tomorrow's match against {opp_name}.")).is_some(),
        "should catch 'tomorrow's match' when match is 4 days away"
    );
    assert!(
        grounding::temporal_match_issue(&world, &c, &qw.system, &format!("Big game today against {opp_name}.")).is_some(),
        "should catch 'game today' when match is 4 days away"
    );
    assert!(
        grounding::temporal_match_issue(&world, &c, &qw.system, &format!("Looking forward to the home match against {opp_name} this weekend.")).is_none(),
        "accurate multi-day build-up reply should pass cleanly"
    );
}

#[test]
fn all_npc_roles_stay_under_token_budget_with_facts_and_now_context() {
    let pack = Pack::england();
    let mut world = generate(&pack, 50);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let fx = c
        .season
        .fixtures
        .iter()
        .find(|f| (f.home == c.club_id || f.away == c.club_id) && f.result.is_none())
        .expect("club fixture")
        .clone();

    // Test both a normal weekday at the Training Ground and Matchday at the Stadium.
    for (day, place, minute) in [
        (fx.date.add_days(-3), fsw_core::career::agenda::Place::TrainingGround, 11 * 60 + 15),
        (fx.date, fsw_core::career::agenda::Place::Stadium, 11 * 60 + 15),
    ] {
        c.date = day;
        c.agenda.now = Some(fsw_core::career::agenda::Now {
            date: day,
            slot: fsw_core::career::agenda::Slot::Morning,
            place,
            day_over: false,
            minute,
            away: None,
        });

        let mut kinds: Vec<Kind> = Vec::new();
        // Every club staff member (Assistant, Coach, Scout, Physio, Analyst, etc.).
        for s in world.club_staff(c.club_id).take(8) {
            kinds.push(Kind::Staff { staff: s.id });
        }
        kinds.push(Kind::Player { player: a_player(&world, &c) });
        if let Some(cl) = world.club(c.club_id) {
            kinds.push(Kind::Owner { owner: cl.owner_id });
        }
        kinds.push(Kind::Team);

        for kind in kinds {
            let conv_id = chat::start(&world, &mut c, kind).unwrap();
            let plan = chat::prepare_led(&world, &c, conv_id, "How are things looking right now?", None, 1, true).unwrap();
            assert!(
                plan.prompt.tokens <= MAX_TOKENS(),
                "Role {kind:?} on {day} exceeded MAX_TOKENS ({} > {})",
                plan.prompt.tokens,
                MAX_TOKENS()
            );
            assert!(
                plan.prompt.system.contains("11:15"),
                "Role {kind:?} on {day} missing clock time:\n{}",
                plan.prompt.system
            );
            assert!(
                plan.prompt.system.contains("What you know:"),
                "Role {kind:?} on {day} had all facts trimmed out (token bloat regression!)"
            );
            assert!(
                plan.prompt.system.contains("MATCHDAY TODAY") || plan.prompt.system.contains("NEXT MATCH ("),
                "Role {kind:?} on {day} missing relative match status:\n{}",
                plan.prompt.system
            );
        }
    }
}

#[test]
fn dof_casual_vs_loan_prompt_friendly_framing_and_owner_training_ground_scene() {
    let pack = Pack::england();
    let mut world = generate(&pack, 51);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let other_club = world.clubs.iter().find(|c| c.id != club).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();

    // Put one player out on loan from the user's club.
    let loanee_name = {
        let p = world.players.iter_mut().find(|p| p.club_id == Some(club) && p.loan.is_none()).unwrap();
        p.club_id = Some(other_club);
        p.loan = Some(fsw_core::model::Loan {
            parent_id: club,
            until: c.date.add_days(220),
            wage_pct: 50,
            option_to_buy: None,
            clauses: fsw_core::model::LoanClauses::default(),
        });
        p.person.display_name()
    };

    // Ensure next fixture is a Friendly so friendly framing is verified end-to-end.
    if let Some(fx) = c.season.fixtures.iter_mut().find(|f| f.result.is_none() && (f.home == club || f.away == club)) {
        fx.kind = fsw_core::career::FixtureKind::Friendly;
        c.date = fx.date.add_days(-3);
    }

    // Ensure a Director of Football exists at the club.
    let dof_id = world.club_staff(club).next().unwrap().id;
    if let Some(s) = world.staff.iter_mut().find(|s| s.id == dof_id) {
        s.role = fsw_core::model::StaffRole::DirectorOfFootball;
    }

    let dof_conv = chat::start(&world, &mut c, Kind::Staff { staff: dof_id }).unwrap();
    let casual = chat::prepare_led(&world, &c, dof_conv, "how are you", None, 1, true).unwrap();
    assert!(
        !casual.prompt.system.contains("Players currently out on loan"),
        "Casual DoF greeting must not dump loan roster:\n{}",
        casual.prompt.system
    );
    assert!(
        casual.prompt.system.contains("NON-COMPETITIVE FRIENDLY"),
        "Friendly next fixture should carry explicit NON-COMPETITIVE FRIENDLY framing:\n{}",
        casual.prompt.system
    );

    let loan_q = chat::prepare_led(&world, &c, dof_conv, "how are our players on loan getting on?", None, 1, true).unwrap();
    assert!(
        loan_q.prompt.system.contains(&loanee_name),
        "Loan query should include grounded loanee name:\n{}",
        loan_q.prompt.system
    );
    assert!(
        loan_q.prompt.system.contains("NOT scheduled for recall"),
        "Loan query should explicitly state loanees are not scheduled for recall:\n{}",
        loan_q.prompt.system
    );

    // Owner chat at the Training Ground must NOT say "in the owner's office at the training ground".
    if let Some(cl) = world.club(club) {
        let owner_conv = chat::start(&world, &mut c, Kind::Owner { owner: cl.owner_id }).unwrap();
        if let Some(conv) = c.talk.conversations.iter_mut().find(|cv| cv.id == owner_conv) {
            conv.place = fsw_core::talk::comms::Place::TrainingGround;
        }
        let owner_plan = chat::prepare_led(&world, &c, owner_conv, "hi sir", None, 1, true).unwrap();
        assert!(
            !owner_plan.prompt.system.contains("in the owner's office at the training ground"),
            "Owner training ground scene must not say 'in the owner's office at the training ground':\n{}",
            owner_plan.prompt.system
        );
        assert!(
            owner_plan.prompt.system.contains("a face-to-face chat at the training ground with the club owner"),
            "Owner training ground scene should read naturally:\n{}",
            owner_plan.prompt.system
        );
    }
}

#[test]
fn grounding_catches_friendly_rest_day_and_bogus_recall_hallucinations() {
    let pack = Pack::england();
    let mut world = generate(&pack, 52);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let other_club = world.clubs.iter().find(|c| c.id != club).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();

    // Set up a loanee with no recall clause.
    if let Some(p) = world.players.iter_mut().find(|p| p.club_id == Some(club) && p.loan.is_none()) {
        p.club_id = Some(other_club);
        p.loan = Some(fsw_core::model::Loan {
            parent_id: club,
            until: c.date.add_days(220),
            wage_pct: 50,
            option_to_buy: None,
            clauses: fsw_core::model::LoanClauses::default(),
        });
    }

    // Set next fixture as a Friendly 3 days from now, and make today a squad rest day.
    let opp_name = {
        let fx = c
            .season
            .fixtures
            .iter_mut()
            .find(|f| f.result.is_none() && (f.home == club || f.away == club))
            .expect("fixture");
        fx.kind = fsw_core::career::FixtureKind::Friendly;
        c.date = fx.date.add_days(-3);
        let oid = if fx.home == club { fx.away } else { fx.home };
        world.club(oid).unwrap().name.clone()
    };
    let wd = usize::from(c.date.weekday()) % 7;
    c.training.hourly[wd].fill(fsw_core::career::training::Session::Rest);
    c.training.schedule[wd].fill(fsw_core::career::training::Session::Rest);

    // Add a transfer rumour fact and verify it does NOT leak into a casual DoF greeting.
    c.talk.add(
        c.date,
        fsw_core::talk::facts::Draft::new(
            fsw_core::talk::facts::Topic::Transfer,
            fsw_core::talk::facts::Scope::Public,
            4,
            "Rumour: big-money striker link circulating around the club.",
        )
        .club(club),
    );
    let dof_id = world.club_staff(club).next().unwrap().id;
    if let Some(s) = world.staff.iter_mut().find(|s| s.id == dof_id) {
        s.role = fsw_core::model::StaffRole::DirectorOfFootball;
    }
    let dof_conv = chat::start(&world, &mut c, Kind::Staff { staff: dof_id }).unwrap();
    let casual = chat::prepare_led(&world, &c, dof_conv, "how are you", None, 1, true).unwrap();
    assert!(
        !casual.prompt.system.contains("big-money striker link"),
        "Casual greeting must not inject unsolicited ranked_facts:\n{}",
        casual.prompt.system
    );

    // 1. Friendly mislabelled as an away leg / cup tie is caught.
    let friendly_err = grounding::temporal_match_issue(
        &world,
        &c,
        &casual.prompt.system,
        &format!("We can't afford to be short for the {opp_name} away leg."),
    );
    assert!(friendly_err.is_some(), "should catch calling a friendly an away leg");
    assert!(
        grounding::temporal_match_issue(
            &world,
            &c,
            &casual.prompt.system,
            &format!("Good fitness run-out ahead of the {opp_name} friendly."),
        )
        .is_none(),
        "accurate friendly framing should pass cleanly"
    );

    // 2. Claiming squad is back at training on a rest day is caught.
    let rest_err = grounding::temporal_match_issue(
        &world,
        &c,
        &casual.prompt.system,
        "Good morning. Glad to see the squad is back at training.",
    );
    assert!(rest_err.is_some(), "should catch claiming squad is back at training on a rest day");
    assert!(
        grounding::temporal_match_issue(
            &world,
            &c,
            &casual.prompt.system,
            "Good morning, quiet around the place on a rest day.",
        )
        .is_none(),
        "acknowledging a rest day should pass cleanly"
    );

    // 3. Bogus loan recall claim is caught, and plain-text retry never asks for JSON.
    let plain_err = grounding::temporal_match_issue_plain(
        &world,
        &c,
        &casual.prompt.system,
        "Just ensuring their recall dates align with Saturday.",
    );
    let plain_msg = plain_err.expect("should catch bogus recall date claim");
    assert!(plain_msg.contains("no JSON"), "plain-text retry must not demand JSON: {plain_msg}");
    assert!(
        grounding::temporal_match_issue_plain(
            &world,
            &c,
            &casual.prompt.system,
            "They are staying on loan and we have no plans to recall them.",
        )
        .is_none(),
        "stating no recall should pass cleanly"
    );
}


