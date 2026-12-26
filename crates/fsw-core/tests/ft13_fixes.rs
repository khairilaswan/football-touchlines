use fsw_core::career::agenda::{self, Kind as AgendaKind, Preset};
use fsw_core::career::{self, Fixture, FixtureKind, Seat};
use fsw_core::gen::generate;
use fsw_core::model::{Id, Language, StaffRole, World};
use fsw_core::pack::Pack;
use fsw_core::talk::actions;
use fsw_core::talk::chat::{self, Kind, Opening};
use fsw_core::talk::comms::{Method, Subject};
use fsw_core::talk::prompt;
use fsw_core::talk::{self, LanguageCourse, Who};

fn setup(seed: u64) -> (World, career::Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs[0].id;
    let career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (world, career)
}

fn make_fixture(id: u32, comp: Id, kind: FixtureKind, date: fsw_core::model::Date, home: Id, away: Id) -> Fixture {
    Fixture {
        id,
        competition_id: comp,
        kind,
        round: 1,
        round_name: if kind == FixtureKind::Friendly { "Pre-season friendly".into() } else { "Matchday 1".into() },
        date,
        home,
        away,
        neutral: false,
        knockout: false,
        result: None,
        leg: 0,
        venue: None,
        kickoff: 15 * 60,
        televised: false,
    }
}

#[test]
fn ft13_1_incoming_call_uses_caller_opener_and_never_judges_manager_urgency() {
    let (world, mut c) = setup(1301);
    let pid = world.squad(c.club_id).next().unwrap().id;

    // Simulate answering an incoming urgent phone call whose original request already expired.
    let id = chat::start_with(
        &world,
        &mut c,
        Kind::Player { player: pid },
        Opening {
            method: Method::Phone,
            subject: Subject::Leave,
            urgent: true,
            initiated_by_them: true,
            incoming_reason: Some("Big news, boss: I'm a dad! I wanted you to hear it from me.".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    assert!(conv.open);
    let opener = &conv.turns[0].text;
    assert!(!opener.starts_with("Hello?"), "incoming call should not start with Hello?: {opener}");
    assert!(!opener.contains("You wanted to see me"), "caller should not ask why we summoned them: {opener}");
    assert!(!opener.contains("Thanks for seeing me"), "phone call should not say seeing me: {opener}");
    assert!(opener.contains("picking up"), "expected phone pick-up opener: {opener}");
    assert!(opener.contains("Big news, boss"), "expected incoming call reason in opener: {opener}");
    assert!(
        !conv.log.iter().any(|l| l.text.contains("agreed it was urgent") || l.text.contains("did not think that was urgent")),
        "incoming call must not run judge_urgency against manager: {:?}",
        conv.log
    );
}

#[test]
fn ft13_2_staff_prompt_includes_club_owner_and_parse_reply_strips_format_leak() {
    let (world, mut c) = setup(1302);
    agenda::go(&world, &mut c, agenda::Place::TrainingGround).unwrap();
    let asst = world
        .club_staff(c.club_id)
        .find(|s| s.role == StaffRole::AssistantManager)
        .or_else(|| world.club_staff(c.club_id).next())
        .unwrap()
        .id;
    let owner_name = world
        .club(c.club_id)
        .and_then(|cl| world.owner(cl.owner_id))
        .unwrap()
        .person
        .full_name();
    let id = chat::start(&world, &mut c, Kind::Staff { staff: asst }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    let (p, _) = prompt::build_with(&world, &c, conv, "who is our owner?", "", true);
    assert!(
        p.system.contains(&owner_name),
        "staff system prompt must include club owner name ({owner_name}):\n{}",
        p.system
    );
    assert!(
        p.system.contains("basic factual club questions"),
        "boundary text should allow answering basic club facts"
    );

    // Bonus leak from screenshot 2: non-JSON speaker prefix + trailing tone/pace/changes metadata.
    let raw = r#"Sebastián: "I'm your right-hand man, gaffer; just making sure the lads are sharp before kick-off." tone: warm pace: slow changes:"#;
    let parsed = chat::parse_reply(raw).expect("should parse loose leaked reply");
    assert_eq!(parsed.reply, "I'm your right-hand man, gaffer; just making sure the lads are sharp before kick-off.");
    assert_eq!(parsed.tone.as_deref(), Some("warm"));
    assert_eq!(parsed.pace.as_deref(), Some("slow"));
}

#[test]
fn ft13_4_can_talk_to_rival_staff_and_owner_without_leaking_own_tactics() {
    let (world, mut c) = setup(1304);
    let rival_club = world.clubs.iter().find(|cl| cl.id != c.club_id).unwrap();
    let rival_owner = rival_club.owner_id;
    let rival_staff = world.club_staff(rival_club.id).next().unwrap().id;

    // Rival owner phone talk succeeds (no longer "That is not your club's owner.").
    let owner_conv_id = chat::start_with(
        &world,
        &mut c,
        Kind::Owner { owner: rival_owner },
        Opening { method: Method::Phone, subject: Subject::General, urgent: true, ..Default::default() },
    )
    .expect("should allow talking to rival club owner");
    let owner_conv = c.talk.conversations.iter().find(|x| x.id == owner_conv_id).unwrap();
    assert!(owner_conv.open);
    let (owner_prompt, _) = prompt::build_with(&world, &c, owner_conv, "Nice to meet you", "", true);
    assert!(owner_prompt.system.contains(&rival_club.name), "rival owner prompt should mention their club");

    // Rival staff phone talk succeeds (no longer "You can only call in your own staff.").
    let staff_conv_id = chat::start_with(
        &world,
        &mut c,
        Kind::Staff { staff: rival_staff },
        Opening { method: Method::Phone, subject: Subject::General, urgent: true, ..Default::default() },
    )
    .expect("should allow talking to rival club staff");
    let staff_conv = c.talk.conversations.iter().find(|x| x.id == staff_conv_id).unwrap();
    assert!(staff_conv.open);
    assert!(!staff_conv.working_session, "external staff must not open an own-club working session");
    let acts = actions::available(&world, &c, staff_conv);
    assert!(
        !acts.iter().any(|a| matches!(a.action, actions::Action::PromiseStaffRaise | actions::Action::ScoutPlayer { .. } | actions::Action::ScoutClub { .. })),
        "external staff must not expose own-staff actions: {:?}",
        acts
    );
    let (staff_prompt, _) = prompt::build_with(&world, &c, staff_conv, "How are tactics looking?", "", true);
    assert!(
        !staff_prompt.system.contains("Current tactic:") && !staff_prompt.system.contains("Squad fitness:"),
        "external staff prompt must never leak user club private tactics/fitness:\n{}",
        staff_prompt.system
    );
}

#[test]
fn ft13_5_dof_recruitment_prompt_does_not_anchor_on_friendly_next_match() {
    let (world, mut c) = setup(1305);
    agenda::go(&world, &mut c, agenda::Place::TrainingGround).unwrap();
    let dof = world
        .club_staff(c.club_id)
        .find(|s| matches!(s.role, StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector | StaffRole::Scout))
        .unwrap()
        .id;
    let opp = world.clubs.iter().find(|cl| cl.id != c.club_id).unwrap().id;
    c.season.fixtures.clear();
    c.season.fixtures.push(make_fixture(9901, c.competition_id, FixtureKind::Friendly, c.date.add_days(5), c.club_id, opp));

    let id = chat::start(&world, &mut c, Kind::Staff { staff: dof }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    let (p, _) = prompt::build_with(&world, &c, conv, "any target for this transfer window?", "", true);
    assert!(
        !p.system.contains("NEXT MATCH ("),
        "DoF recruitment prompt should not inject NEXT MATCH friendly when user asks about transfer targets:\n{}",
        p.system
    );
    assert!(
        p.system.contains("NEVER frame signings around a single pre-season friendly")
            || p.system.contains("NEVER around a single pre-season friendly"),
        "DoF/Scout recruitment prompt should anchor on full-season horizon:\n{}",
        p.system
    );
}

#[test]
fn ft13_7_native_english_player_never_has_language_barrier_and_heals_bogus_course() {
    let (mut world, mut c) = setup(1307);
    let pid = world
        .squad(c.club_id)
        .find(|p| p.person.nationality == "ENG")
        .or_else(|| world.squad(c.club_id).next())
        .unwrap()
        .id;
    if let Some(p) = world.players.iter_mut().find(|p| p.id == pid) {
        p.person.nationality = "ENG".into();
        p.languages = vec![Language { name: "English".into(), level: 10 }];
    }
    c.talk.language_courses.push(LanguageCourse {
        who: Who::Player(pid),
        language: "English".into(),
        club_paid: false,
        started: c.date.add_days(-7),
        weekly_cost: 0,
    });

    let clarity = talk::shared_language_clarity(&world, &c, Who::Player(pid));
    assert_eq!(clarity.status, "clear");
    assert_eq!(clarity.fluency, 100);

    let conv_id = chat::start_with(
        &world,
        &mut c,
        Kind::Player { player: pid },
        Opening { method: Method::Phone, subject: Subject::Celebration, urgent: true, ..Default::default() },
    )
    .unwrap();
    let cv = chat::view(&world, &c, c.talk.conversations.iter().find(|x| x.id == conv_id).unwrap());
    assert!(cv.language_note.is_none(), "native English player must have no language_note: {:?}", cv.language_note);
    assert!(cv.language_course.is_none(), "native English player must hide bogus course badge: {:?}", cv.language_course);

    assert!(talk::start_language_course(&mut world, &mut c, Who::Player(pid), Some("English"), false).is_err());
    talk::language_courses_weekly(&mut world, &mut c);
    assert!(
        !c.talk.language_courses.iter().any(|lc| lc.who == Who::Player(pid) && lc.language.eq_ignore_ascii_case("English")),
        "weekly tick must clean up bogus English course for native English player"
    );
    let stored = world.player(pid).unwrap().languages.iter().find(|l| l.name == "English").unwrap().level;
    assert_eq!(stored, 100);
}

#[test]
fn ft13_8_pre_match_press_skips_friendlies_and_attends_competitive_games() {
    let (world, mut c) = setup(1308);
    let opp = world.clubs.iter().find(|cl| cl.id != c.club_id).unwrap().id;
    c.season.fixtures.clear();
    c.season.fixtures.push(make_fixture(8801, c.competition_id, FixtureKind::Friendly, c.date.add_days(3), c.club_id, opp));
    c.season.fixtures.push(make_fixture(8802, c.competition_id, FixtureKind::League, c.date.add_days(8), c.club_id, opp));

    c.agenda.entries.clear();
    agenda::apply_preset(&world, &mut c, Preset::Recommended).unwrap();

    assert!(
        !c.agenda.entries.iter().any(|e| e.kind == AgendaKind::PressConference && e.fixture == Some(8801)),
        "pre-season friendly must NOT have a pre-match press conference"
    );

    let league_pre = c
        .agenda
        .entries
        .iter()
        .find(|e| e.kind == AgendaKind::PressConference && e.fixture == Some(8802))
        .expect("competitive league match must have a pre-match press conference");
    assert!(!league_pre.auto, "Attendance::Always pre-match press conference must NOT be auto-delegated");

    let press_id = chat::start(&world, &mut c, Kind::Press { fixture: Some(8802) }).unwrap();
    let press_conv = c.talk.conversations.iter().find(|x| x.id == press_id).unwrap();
    let (press_prompt, _) = prompt::build_with(&world, &c, press_conv, "We are ready.", "", true);
    assert!(
        press_prompt.system.contains("ahead of the game"),
        "pre-match press prompt should say 'ahead of the game':\n{}",
        press_prompt.system
    );
}
