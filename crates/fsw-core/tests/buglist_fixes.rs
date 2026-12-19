//! Regression tests for the remaining playthrough buglist items:
//! - Item 6: Player valuations scaled to world money, smooth 32+ age cliff, capped headroom, contract length.
//! - Item 7: Matchday manager presence, assistant takeover, late arrival handover, diary warnings, fallout & press question.
//! - Item 10: Board confidence ledger, ultimatum early-clear & cup/Euro credit, scaled overachievement bonus, 70/30 rollover.
//! - Item 15: FFP severity scaling (minor / serious / extreme) and AI club sanctions.
//! - Item 19d: Per-nation release clause habits in pack data, worldgen, and contract demands.

use std::path::Path;

use fsw_core::career::agenda::{self, Booking, Kind, MatchdayPresence, Slot};
use fsw_core::career::board::{self, Importance, LeagueAim, Objective, ObjectiveKind, Stage, Ultimatum};
use fsw_core::career::extra::fairplay::{self, Severity};
use fsw_core::career::live;
use fsw_core::career::market::{self, DealKind};
use fsw_core::career::{self, FixtureKind, FixtureResult, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::matchsim::engine::{MatchCommand, Shout};
use fsw_core::model::{Position, SquadRole};
use fsw_core::talk::press;
use fsw_core::worldgen::{market_value, market_value_on};
use fsw_core::{generate, Pack};

#[test]
fn item6_valuations_match_world_money_age_and_contract() {
    let pack = Pack::england();
    let world = generate(&pack, 601);
    let today = Date::new(2026, 7, 1);

    // Check the three concrete playthrough examples against ~£55M Tier 1 revenue.
    let mut cb34 = world.players.iter().find(|p| p.position == Position::CB && p.contract.is_some()).unwrap().clone();
    cb34.ability = 79;
    cb34.hidden.potential = 79;
    cb34.person.birth_date = Date::new(1992, 1, 15); // age 34
    cb34.reputation.current = 90;
    cb34.reputation.world = 90;
    cb34.contract.as_mut().unwrap().expires = Date::new(2028, 6, 30);
    let v_cb34 = market_value_on(&cb34, today, Some(90));
    assert!(v_cb34 < 15_000_000, "34yo CB 79 should not be £70M; got £{v_cb34}");

    let mut st28 = cb34.clone();
    st28.position = Position::ST;
    st28.ability = 76;
    st28.hidden.potential = 82; // +6 headroom
    st28.person.birth_date = Date::new(1998, 1, 15); // age 28
    st28.reputation.current = 75;
    st28.reputation.world = 75;
    st28.contract.as_mut().unwrap().expires = Date::new(2029, 6, 30);
    let v_st28 = market_value_on(&st28, today, Some(80));
    assert!(v_st28 > 10_000_000 && v_st28 < 45_000_000, "28yo ST 76 should fit £55M club revenue; got £{v_st28}");

    let mut gk18 = st28.clone();
    gk18.position = Position::GK;
    gk18.ability = 77;
    gk18.hidden.potential = 90; // +13 headroom
    gk18.person.birth_date = Date::new(2008, 1, 15); // age 18
    gk18.reputation.current = 75;
    gk18.reputation.world = 75;
    let v_gk18 = market_value_on(&gk18, today, Some(80));
    assert!(v_gk18 < 40_000_000, "18yo GK 77 should not be £130M; got £{v_gk18}");
    assert!(v_gk18 < v_st28 * 3 / 2, "18yo GK (£{v_gk18}) should not dwarf prime striker (£{v_st28})");

    // Contract length affects displayed market value cleanly.
    let mut short_deal = st28.clone();
    short_deal.contract.as_mut().unwrap().expires = Date::new(2026, 11, 1); // ~4 months left
    let v_short = market_value_on(&short_deal, today, Some(80));
    assert!(v_short < v_st28 * 7 / 10, "expiring contract should cut value: short={v_short} long={v_st28}");

    // Smooth age decay after 30.
    assert!(market_value(75, 75, 30) > market_value(75, 75, 32));
    assert!(market_value(75, 75, 32) > market_value(75, 75, 34));
    assert!(market_value(75, 75, 34) > market_value(75, 75, 36));
}

#[test]
fn item7_absent_manager_hands_over_to_assistant_with_fallout_and_press() {
    let pack = Pack::england();
    let mut world = generate(&pack, 701);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();

    // Advance to the first matchday.
    loop {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
            other => panic!("unexpected stop {other:?}"),
        }
    }
    let fixture = c
        .season
        .fixtures
        .iter()
        .find(|f| f.date == c.date && f.result.is_none() && (f.home == club || f.away == club))
        .unwrap()
        .clone();

    // Booking a non-urgent trip to a far-away club on matchday is blocked if return clashes with kick-off.
    let far_club = world
        .clubs
        .iter()
        .filter(|cl| cl.id != club && cl.nation == "ENG" && cl.town != world.club(club).unwrap().town)
        .max_by_key(|cl| {
            let a = fsw_core::career::travel::club_spot(&world, club);
            let b = fsw_core::career::travel::club_spot(&world, cl.id);
            fsw_core::career::travel::journey(&a, &b).minutes
        })
        .unwrap()
        .id;
    let match_date = c.date;
    let trip_res = agenda::book(
        &world,
        &mut c,
        Booking {
            kind: Kind::Trip,
            date: match_date,
            slot: Slot::Morning,
            invitees: None,
            urgent: false,
            auto: false,
            club: Some(far_club),
            minute: Some(fixture.ko().saturating_sub(150)),
            now: false,
        },
    );
    assert!(trip_res.is_err(), "non-urgent matchday trip clashing with kick-off should be rejected");

    // Travel to a distant city right before kick-off so the manager cannot get back in time.
    let _ = agenda::go(&world, &mut c, agenda::Place::Home);
    c.agenda.now.as_mut().unwrap().minute = fixture.ko().saturating_sub(10);
    let msg = agenda::visit_club(&world, &mut c, far_club).unwrap();
    assert!(msg.contains("Warning:"), "matchday travel should warn about missing kick-off: {msg}");

    let presence = agenda::matchday_presence(&world, &c, &fixture);
    assert!(matches!(presence, MatchdayPresence::Absent { .. }), "expected Absent, got {presence:?}");

    // Diary Continue must NOT teleport the absent manager back to the stadium.
    let before_away = c.agenda.now.as_ref().unwrap().away.clone();
    let _ = agenda::next(&mut world, &mut c, &pack);
    assert_eq!(c.agenda.now.as_ref().unwrap().away, before_away, "absent manager must not be teleported to stadium");

    // Live match starts with controls disabled and assistant in charge.
    let conf_before = c.clubs[&club].board_confidence;
    let (mut session, start) = live::start(&world, &c).unwrap();
    assert!(!start.controls, "absent manager cannot control live match");
    assert!(matches!(start.presence, MatchdayPresence::Absent { .. }));
    assert!(session.command(MatchCommand::Shout { shout: Shout::Encourage, team_talk: false }).is_err());

    let _played = live::finish(&mut world, &mut c, &pack, session);
    assert!(c.clubs[&club].board_confidence < conf_before + 10.0);
    assert!(c.agenda.absences.iter().any(|a| a.fixture_id == fixture.id && a.late_minutes.is_none()));
    assert!(c.inbox.iter().any(|m| m.subject == "Unexplained matchday absence"));
    assert!(c.board.ledger.iter().any(|e| e.source.contains("Missed matchday")));

    // Post-match press asks where the manager was.
    let q = agenda::absence_press_question(&c, fixture.id, "Rivals");
    assert!(q.is_some() && q.unwrap().0.contains("Where were you?"));
    let presser = press::open(&world, &c, Some(fixture.id), 1).expect("post-match presser");
    assert!(presser.current.iter().chain(&presser.queue).any(|q| q.text.contains("Where were you?")));
}

#[test]
fn item7_late_manager_hands_control_back_on_arrival() {
    let pack = Pack::england();
    let mut world = generate(&pack, 702);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();

    loop {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
            other => panic!("unexpected stop {other:?}"),
        }
    }
    let fixture = c
        .season
        .fixtures
        .iter()
        .find(|f| f.date == c.date && f.result.is_none() && (f.home == club || f.away == club))
        .unwrap()
        .clone();

    // Put the manager at the stadium 20 minutes after kick-off.
    let _ = agenda::go(&world, &mut c, agenda::Place::Home);
    let v = agenda::venue(&world, &c, &fixture);
    let home_town = world.club(club).unwrap().town.clone();
    let n = c.agenda.now.as_mut().unwrap();
    n.place = agenda::Place::Stadium;
    n.away = (v.town != home_town).then_some(v);
    n.minute = fixture.ko() + 20;

    let presence = agenda::matchday_presence(&world, &c, &fixture);
    assert!(matches!(presence, MatchdayPresence::Late { minutes: 20, .. }), "expected Late(20), got {presence:?}");

    let (mut session, start) = live::start(&world, &c).unwrap();
    assert!(start.controls, "late manager regains controls once arrived");
    // Before minute 20, assistant is in charge and commands are blocked.
    assert!(session.command(MatchCommand::Shout { shout: Shout::Encourage, team_talk: false }).is_err());

    // Advance past minute 20: manager arrives and takes over.
    for _ in 0..30 {
        session.advance(60.0);
        if session.snapshot().minute >= 22 {
            break;
        }
    }
    assert!(
        session.command(MatchCommand::Shout { shout: Shout::Encourage, team_talk: false }).is_ok(),
        "manager should be able to issue commands after arriving at minute 20"
    );
}

#[test]
fn item10_board_ledger_ultimatum_early_clear_and_overachievement() {
    let pack = Pack::england();
    let mut world = generate(&pack, 1001);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();

    // 1. Confidence ledger records entries and surfaces on BoardView.
    board::record_confidence(&mut c, 4.5, "Test cup upset");
    let v = board::view(&world, &c);
    assert!(v.ledger.iter().any(|e| e.source == "Test cup upset" && (e.delta - 4.5).abs() < 1e-4));

    // 2. Ultimatum lifts early when confidence recovers above `clear`.
    c.board.stage = Stage::Ultimatum;
    c.board.ultimatum = Some(Ultimatum { from: c.date, matches: 3, points_needed: 4 });
    c.clubs.get_mut(&club).unwrap().board_confidence = 75.0;
    board::daily(&mut world, &mut c);
    assert!(c.board.ultimatum.is_none(), "ultimatum must lift early when confidence recovers above clear");
    assert_eq!(c.board.stage, Stage::Normal);
    assert!(c.inbox.iter().any(|m| m.subject == "Ultimatum lifted"));

    // 3. Overachievement bonus in grade_season: finishing 1st on an 8th target beats finishing 8th.
    let comp = world.club(club).unwrap().competition_id;
    let mut sample = c
        .season
        .fixtures
        .iter()
        .find(|f| f.competition_id == comp && f.kind == FixtureKind::League && f.home == club)
        .unwrap()
        .clone();
    sample.result = Some(FixtureResult {
        home_goals: 3,
        away_goals: 0,
        extra_time: false,
        penalties: None,
        goals: vec![],
        attendance: 30_000,
        away_attendance: 2_000,
        stats: None,
        players: vec![],
        events: vec![],
        formations: None,
    });
    c.season.fixtures = vec![sample];
    c.board.objectives = vec![Objective {
        id: 1,
        kind: ObjectiveKind::League { aim: LeagueAim::Finish, target: 8 },
        importance: Importance::Critical,
        graded: None,
    }];
    c.clubs.get_mut(&club).unwrap().board_confidence = 50.0;
    board::grade_season(&mut world, &mut c);
    let conf_after_title = c.clubs[&club].board_confidence;
    // Base Critical met = 3 * 4 = 12, plus 7 places ahead * 1.5 (10.5) + unexpected title (+6) = +28.5 -> 78.5.
    assert!(conf_after_title >= 75.0, "winning title on 8th target should give big overachievement boost; got {conf_after_title}");
}

#[test]
fn item15_ffp_severity_scaling_and_ai_sanctions() {
    let pack = Pack::england();
    let mut world = generate(&pack, 1501);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let ai_club = world.clubs.iter().find(|c| c.tier == 1 && c.id != club).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();

    // Pure classification checks.
    assert_eq!(fairplay::classify_breach(50_000_000, 65, 70, 5_000_000, 7_500_000), Severity::None);
    assert_eq!(fairplay::classify_breach(50_000_000, 75, 70, 10_000_000, 7_500_000), Severity::Minor);
    assert_eq!(fairplay::classify_breach(50_000_000, 100, 70, 20_000_000, 7_500_000), Severity::Serious);
    assert_eq!(fairplay::classify_breach(57_000_000, 90, 70, 83_300_000, 6_000_000), Severity::Extreme);

    // Extreme first-strike breach on user club AND on an AI club.
    {
        let l = &mut c.clubs.get_mut(&club).unwrap().ledger;
        l.tv = 20_000_000;
        l.gate = 20_000_000;
        l.commercial = 17_000_000; // 57M revenue
        l.player_wages = 55_000_000;
        l.fees_and_bonuses = 85_000_000; // huge loss (~83M)
    }
    {
        let l = &mut c.clubs.get_mut(&ai_club).unwrap().ledger;
        l.tv = 20_000_000;
        l.gate = 20_000_000;
        l.player_wages = 65_000_000; // >160% wage ratio & extreme loss
        l.fees_and_bonuses = 15_000_000;
    }

    fairplay::season_end(&mut world, &mut c);

    // First strike extreme breach must still bring embargo AND a scaled points deduction (>3 pts)!
    assert_eq!(c.extra.fairplay.strikes, 1);
    assert!(fairplay::embargo(&c).is_some(), "extreme 1st breach must impose transfer embargo");
    let user_pts = fairplay::next_deduction(&c, club);
    assert!(user_pts >= 5, "extreme 14x loss breach should deduct >3 points on first strike; got {user_pts}");

    // AI club is also policed with an embargo and points deduction.
    assert!(fairplay::club_embargo(&c, ai_club).is_some(), "extreme AI breach must impose embargo");
    assert!(fairplay::next_deduction(&c, ai_club) >= 3, "extreme AI breach must deduct points");
    // They count from next season, not in this season's final table.
    assert_eq!(fairplay::deduction(&c, ai_club), 0);
}

#[test]
fn item19d_per_nation_release_clauses_in_worldgen_and_demands() {
    // England has rare flat release clauses (not zero, not everywhere).
    let eng_pack = Pack::england();
    let eng_world = generate(&eng_pack, 1901);
    let eng_seniors: Vec<_> = eng_world.players.iter().filter(|p| p.squad == SquadRole::Senior && p.contract.is_some()).collect();
    let eng_with_clause = eng_seniors.iter().filter(|p| p.contract.as_ref().unwrap().release_clause.is_some()).count();
    let eng_share = eng_with_clause as f64 / eng_seniors.len().max(1) as f64;
    assert!(eng_with_clause > 0, "Pack::england() should seed some flat release clauses");
    assert!(eng_share < 0.35, "England flat release clauses should stay uncommon; got {:.1}%", eng_share * 100.0);

    // Spain has mandatory release clauses on 100% of senior contracts and new contract demands.
    let spain_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/packs/spain");
    let spain_pack = Pack::load(&spain_dir).expect("load spain pack");
    let mut spain_world = generate(&spain_pack, 1902);
    let esp_seniors: Vec<_> = spain_world
        .players
        .iter()
        .filter(|p| p.squad == SquadRole::Senior && p.contract.is_some() && p.club_id.and_then(|id| spain_world.club(id)).is_some_and(|cl| cl.nation == "ESP"))
        .collect();
    assert!(!esp_seniors.is_empty());
    let esp_with_clause = esp_seniors.iter().filter(|p| p.contract.as_ref().unwrap().release_clause.is_some()).count();
    assert_eq!(esp_with_clause, esp_seniors.len(), "Spain must put release clauses in every senior contract");

    let esp_club = spain_world.clubs.iter().find(|cl| cl.nation == "ESP" && cl.tier == 1).unwrap().id;
    let esp_career = career::new_career(&mut spain_world, esp_club, Seat::club(true, true)).unwrap();
    let mut low_ambition_player = spain_world.squad(esp_club).find(|p| p.squad == SquadRole::Senior).unwrap().clone();
    low_ambition_player.hidden.personality.ambition = 20;
    let terms = market::demand(&spain_world, &esp_career, esp_club, &low_ambition_player, DealKind::Permanent);
    assert!(terms.release_clause.is_some(), "Spanish contracts must always demand a release clause");

    // Portugal has common release clauses (> 40% of senior players).
    let por_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/packs/portugal");
    let por_pack = Pack::load(&por_dir).expect("load portugal pack");
    let por_world = generate(&por_pack, 1903);
    let por_seniors: Vec<_> = por_world
        .players
        .iter()
        .filter(|p| p.squad == SquadRole::Senior && p.contract.is_some() && p.club_id.and_then(|id| por_world.club(id)).is_some_and(|cl| cl.nation == "POR"))
        .collect();
    let por_with_clause = por_seniors.iter().filter(|p| p.contract.as_ref().unwrap().release_clause.is_some()).count();
    let por_share = por_with_clause as f64 / por_seniors.len().max(1) as f64;
    assert!(por_share > 0.40, "Portugal should have common flat release clauses; got {:.1}%", por_share * 100.0);
}
