//! Deep club takeovers (bidder archetypes, day-one finances, transfer/facility
//! freeze, managerial jeopardy/probation, state-driven odds) and living-world
//! AI club takeovers.

use fsw_core::career::extra::clubhouse::{self, AiBid, Bid, BidStyle, ClubHouse};
use fsw_core::career::facilities;
use fsw_core::career::supporters::TerraceKind;
use fsw_core::career::{self, pages, Career, Fixture, FixtureKind, Seat};
use fsw_core::date::Date;
use fsw_core::matchsim::{MatchOutcome, TeamStats};
use fsw_core::model::{Id, OwnerKind, World};
use fsw_core::{generate, Pack};
use serde_json::json;

fn setup(seed: u64, tier: u8, seat: Seat) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, seat).unwrap();
    (pack, world, c)
}

fn dummy_outcome(home_goals: u8, away_goals: u8) -> MatchOutcome {
    MatchOutcome {
        home_goals,
        away_goals,
        extra_time: false,
        penalties: None,
        events: vec![],
        stats: [TeamStats::default(), TeamStats::default()],
        players: vec![],
        replay: None,
        analysis: None,
        pds: vec![],
        notes: vec![],
        sub_clashes: vec![],
    }
}

fn dummy_fixture(club: Id, opp: Id, date: Date) -> Fixture {
    Fixture {
        id: 9999,
        competition_id: 1,
        kind: FixtureKind::League,
        round: 1,
        round_name: "Matchday 1".into(),
        date,
        home: club,
        away: opp,
        neutral: false,
        knockout: false,
        result: None,
        leg: 0,
        venue: None,
        kickoff: 900,
        televised: false,
    }
}

#[test]
fn bidder_archetypes_produce_distinct_owners_finances_and_shareholders() {
    // 1) Tycoon clears overdraft, injects fresh cash & budgets, rolls fresh personality, syncs shareholders.
    {
        let (_pack, mut world, mut c) = setup(101, 1, Seat::club(false, true));
        let club = c.club_id;
        let old_owner_id = world.club(club).unwrap().owner_id;
        if let Some(o) = world.owners.iter_mut().find(|o| o.id == old_owner_id) {
            o.personality.sportsmanship = 1; // sentinel to confirm personality is freshly rolled
        }
        if let Some(cl) = world.clubs.iter_mut().find(|cl| cl.id == club) {
            cl.finances.balance = -8_000_000;
        }
        let tb_before = world.club(club).unwrap().finances.transfer_budget;
        let wb_before = world.club(club).unwrap().finances.wage_budget_weekly;
        let decision_date = c.date;
        let out = clubhouse::complete_takeover_for_club(
            &mut world,
            &mut c,
            club,
            "an overseas investment fund",
            OwnerKind::Investor,
            BidStyle::Tycoon,
            decision_date,
            false,
        )
        .expect("takeover completes");

        assert_eq!(out.style, BidStyle::Tycoon);
        assert!(out.overdraft_cleared > 0, "tycoon clears overdraft");
        assert!(out.cash_injected > 0, "tycoon injects fresh cash");
        assert!(out.transfer_budget_added > 0, "tycoon boosts transfer budget");
        assert!(out.wage_budget_added > 0, "tycoon boosts wage budget");
        assert_eq!(out.buyout_loan_added, 0);

        let cl = world.club(club).unwrap();
        assert_eq!(cl.owner_id, out.owner_id);
        assert_ne!(cl.owner_id, old_owner_id);
        assert!(cl.finances.balance > 0);
        assert_eq!(cl.finances.transfer_budget, tb_before + out.transfer_budget_added);
        assert_eq!(cl.finances.wage_budget_weekly, wb_before + out.wage_budget_added);
        assert!(c.clubs.get(&club).unwrap().ledger.owner_funding >= out.overdraft_cleared + out.cash_injected);
        assert!(cl.record.operations.shareholders.iter().any(|s| s.owner_id == Some(out.owner_id)));

        let new_owner = world.owner(out.owner_id).unwrap();
        assert!(new_owner.personality.ambition >= 74);
        assert!(new_owner.willingness_to_invest >= 68);
        assert!(new_owner.personality.sportsmanship >= 35, "personality traits should be freshly rolled");
        assert!(c.supporters.club(club).unwrap().memories.iter().any(|m| m.kind == TerraceKind::Takeover));
    }

    // 2) Leveraged buyout attaches a BankLoan and hurts supporter sentiment.
    {
        let (_pack, mut world, mut c) = setup(102, 1, Seat::club(false, true));
        let club = c.club_id;
        let loans_before = world.club(club).unwrap().finances.loans.len();
        let sent_before = world.club(club).unwrap().record.supporters.culture.sentiment;
        let decision_date = c.date;
        let out = clubhouse::complete_takeover_for_club(
            &mut world,
            &mut c,
            club,
            "a private equity group",
            OwnerKind::Investor,
            BidStyle::Leveraged,
            decision_date,
            false,
        )
        .expect("leveraged takeover completes");

        assert!(out.buyout_loan_added > 0);
        assert_eq!(out.cash_injected, 0);
        assert_eq!(out.transfer_budget_added, 0);
        let cl = world.club(club).unwrap();
        assert_eq!(cl.finances.loans.len(), loans_before + 1);
        assert!(cl.finances.loans.last().unwrap().monthly_repayment > 0);
        assert!(cl.record.supporters.culture.sentiment < sent_before);
    }

    // 3) FanTrust keeps realistic low personal wealth (not billionaire scale), high patience & fan boost.
    {
        let (_pack, mut world, mut c) = setup(103, 1, Seat::club(false, true));
        let club = c.club_id;
        let old_id = world.club(club).unwrap().owner_id;
        world.owners.iter_mut().find(|o| o.id == old_id).unwrap().wealth = 1_500_000_000;
        let sent_before = world.club(club).unwrap().record.supporters.culture.sentiment;
        let decision_date = c.date;
        let out = clubhouse::complete_takeover_for_club(
            &mut world,
            &mut c,
            club,
            "a supporters' trust",
            OwnerKind::FanTrust,
            BidStyle::FanTrust,
            decision_date,
            false,
        )
        .expect("fan trust takeover completes");

        let new_owner = world.owner(out.owner_id).unwrap();
        assert!(new_owner.wealth < 20_000_000, "fan trust should not multiply a billionaire's wealth: {}", new_owner.wealth);
        assert!(new_owner.personality.patience >= 68);
        assert!(new_owner.fan_relations >= 78);
        let cl = world.club(club).unwrap();
        assert!(cl.record.supporters.culture.sentiment >= sent_before);
        assert_eq!(cl.record.operations.shareholders.len(), 2);
        assert_eq!(cl.record.operations.shareholders[0].pct, 60);
    }
}

#[test]
fn takeover_talks_freeze_paid_transfers_and_major_facilities_but_allow_free_deals() {
    let (_pack, mut world, mut c) = setup(104, 3, Seat::club(false, true));
    let today = c.date;
    c.extra.clubhouse.takeover = Some(Bid {
        name: "an overseas investment fund".into(),
        kind: OwnerKind::Investor,
        style: BidStyle::Tycoon,
        announced: today,
        completes: today.add_days(30),
        wants_own_manager: true,
    });

    // Paid signings blocked; free agents / zero-fee loans allowed.
    let err = clubhouse::signing_check(&c, 500_000).unwrap_err();
    assert!(err.contains("frozen"), "{err}");
    assert!(clubhouse::signing_check(&c, 0).is_ok());
    assert_eq!(clubhouse::club_takeover_freeze(&c, c.club_id), Some(today.add_days(30)));

    // Major building facility proposal paused by the board while talks run.
    let fac_err = facilities::apply(
        &mut world,
        &mut c,
        facilities::Change::Act {
            facility: facilities::Kind::TrainingGround,
            action: facilities::Action::Upgrade,
        },
    )
    .unwrap_err();
    assert!(fac_err.contains("takeover talks"), "{fac_err}");

    // Ownership & Supporters tabs render the freeze and rumour cleanly.
    let page = pages::view(&world, &c, "clubhouse", &json!({})).unwrap();
    let txt = serde_json::to_string(&page).unwrap();
    assert!(txt.contains("Paid transfer signings and major facility approvals are frozen"));
    assert!(txt.contains("own manager"));

    // An already-queued proposal is also paused when the board meets during takeover talks.
    c.extra.clubhouse.takeover = None;
    facilities::apply(
        &mut world,
        &mut c,
        facilities::Change::Act {
            facility: facilities::Kind::TrainingGround,
            action: facilities::Action::Upgrade,
        },
    )
    .expect("proposal queues normally when no talks are active");
    c.extra.clubhouse.takeover = Some(Bid {
        name: "an overseas investment fund".into(),
        kind: OwnerKind::Investor,
        style: BidStyle::Tycoon,
        announced: today,
        completes: today.add_days(30),
        wants_own_manager: false,
    });
    let summary = facilities::board_decides(&mut world, &mut c, 1.0);
    assert!(summary.contains("takeover talks"), "{summary}");

    // Clearing the bid lifts the freeze immediately.
    c.extra.clubhouse.takeover = None;
    assert!(clubhouse::signing_check(&c, 500_000).is_ok());
}

#[test]
fn demanding_takeover_triggers_probation_pass_and_fail_flows() {
    // Pass probation by winning 6 matches.
    {
        let (_pack, mut world, mut c) = setup(105, 2, Seat::club(false, true));
        let club = c.club_id;
        let opp = world.clubs.iter().find(|x| x.id != club).unwrap().id;
        c.clubs.get_mut(&club).unwrap().board_confidence = 78.0;

        let decision_date = c.date;
        let out = clubhouse::complete_takeover_for_club(
            &mut world,
            &mut c,
            club,
            "an overseas investment fund",
            OwnerKind::Investor,
            BidStyle::Tycoon,
            decision_date,
            true,
        )
        .unwrap();
        assert!(out.probation_started);
        assert!(c.extra.clubhouse.probation.is_some());
        assert_eq!(clubhouse::badge(&c), 1);

        let conf_after_takeover = c.clubs.get(&club).unwrap().board_confidence;
        assert!(conf_after_takeover < 78.0, "demanding owner should trim confidence");

        let req = c.extra.clubhouse.probation.as_ref().unwrap().matches_required;
        for i in 0..req {
            let f = dummy_fixture(club, opp, c.date.add_days(i64::from(i) * 7));
            clubhouse::after_match(&mut world, &mut c, &f, &dummy_outcome(2, 0));
        }
        assert!(c.extra.clubhouse.probation.is_none());
        assert!(c.clubs.get(&club).unwrap().board_confidence > conf_after_takeover);
        assert!(c.inbox.iter().any(|m| m.subject == "New owner backs you"));
    }

    // Fail probation by losing 6 matches.
    {
        let (_pack, mut world, mut c) = setup(106, 2, Seat::club(false, true));
        let club = c.club_id;
        let opp = world.clubs.iter().find(|x| x.id != club).unwrap().id;
        c.clubs.get_mut(&club).unwrap().board_confidence = 50.0;

        let decision_date = c.date;
        clubhouse::complete_takeover_for_club(
            &mut world,
            &mut c,
            club,
            "a private equity group",
            OwnerKind::Investor,
            BidStyle::Leveraged,
            decision_date,
            true,
        )
        .unwrap();
        let conf_before = c.clubs.get(&club).unwrap().board_confidence;
        let req = c.extra.clubhouse.probation.as_ref().unwrap().matches_required;
        for i in 0..req {
            let f = dummy_fixture(club, opp, c.date.add_days(i64::from(i) * 7));
            clubhouse::after_match(&mut world, &mut c, &f, &dummy_outcome(0, 2));
        }
        assert!(c.extra.clubhouse.probation.is_none());
        assert!(c.clubs.get(&club).unwrap().board_confidence <= conf_before - 11.0);
        assert!(c.inbox.iter().any(|m| m.subject == "New owner unconvinced"));
    }
}

#[test]
fn state_driven_odds_and_cooldowns_behave_sensibly() {
    let (_pack, mut world, mut c) = setup(107, 2, Seat::club(false, true));
    let club = c.club_id;

    // Healthy club with young owner.
    if let Some(cl) = world.clubs.iter_mut().find(|x| x.id == club) {
        cl.finances.balance = 5_000_000;
        cl.record.supporters.culture.sentiment = 20;
    }
    let owner_id = world.club(club).unwrap().owner_id;
    if let Some(o) = world.owners.iter_mut().find(|o| o.id == owner_id) {
        o.person.birth_date = Date::new(c.date.year - 45, 1, 1);
        o.willingness_to_invest = 70;
    }
    let healthy = clubhouse::monthly_takeover_chance(&world, &c, club);

    // Distressed club with angry fans and tired owner.
    if let Some(cl) = world.clubs.iter_mut().find(|x| x.id == club) {
        cl.finances.balance = -10_000_000;
        cl.record.supporters.culture.sentiment = -50;
    }
    if let Some(o) = world.owners.iter_mut().find(|o| o.id == owner_id) {
        o.person.birth_date = Date::new(c.date.year - 72, 1, 1);
        o.willingness_to_invest = 25;
    }
    let distressed = clubhouse::monthly_takeover_chance(&world, &c, club);
    assert!(distressed > healthy * 4.0, "distressed ({distressed}) should far exceed healthy ({healthy})");

    // Cooldown suppresses odds to zero.
    c.extra.clubhouse.cooldown_until = Some(c.date.add_days(365));
    assert_eq!(clubhouse::monthly_takeover_chance(&world, &c, club), 0.0);
}

#[test]
fn ai_clubs_complete_takeovers_in_a_living_world_even_in_owner_mode() {
    let (_pack, mut world, mut c) = setup(108, 1, Seat::club(true, true));
    let user_club = c.club_id;
    let user_owner_before = world.club(user_club).unwrap().owner_id;
    let initial_owners: Vec<(Id, Id)> = world.clubs.iter().map(|cl| (cl.id, cl.owner_id)).collect();

    // Simulate 2 years of daily clubhouse ticks.
    for _ in 0..(365 * 2) {
        c.date = c.date.add_days(1);
        clubhouse::daily(&mut world, &mut c);
    }

    // User's club in Owner mode is never bought from under them.
    assert_eq!(world.club(user_club).unwrap().owner_id, user_owner_before);
    assert!(c.extra.clubhouse.takeover.is_none());

    // At least one AI club changed owners and was logged in world_takeovers and news.
    let changed_ai_clubs = initial_owners
        .iter()
        .filter(|&&(cid, old_oid)| cid != user_club && world.club(cid).is_some_and(|cl| cl.owner_id != old_oid))
        .count();
    assert!(changed_ai_clubs >= 1, "expected AI clubs to complete takeovers over 2 years");
    assert!(!c.extra.clubhouse.world_takeovers.is_empty());
    assert!(c.news.items.iter().any(|n| n.headline.contains("takeover complete")));

    // Ownership tab renders world takeovers without error.
    let page = pages::view(&world, &c, "clubhouse", &json!({})).unwrap();
    let txt = serde_json::to_string(&page).unwrap();
    assert!(txt.contains("Around the football world"));

    // Joining a club mid-takeover promotes its active AI bid and preserves its cooldown.
    let target = world.clubs.iter().find(|cl| cl.id != user_club && !cl.is_reserve_team()).unwrap().id;
    let due = c.date.add_days(25);
    c.seat.owner = false;
    c.club_id = target;
    c.extra.clubhouse.ai_bids.retain(|b| b.club != target);
    c.extra.clubhouse.ai_bids.push(AiBid {
        club: target,
        name: "a local business group".into(),
        kind: OwnerKind::LocalBusiness,
        style: BidStyle::Local,
        announced: c.date,
        completes: due,
    });
    c.extra.clubhouse.ai_cooldowns.insert(target, c.date.add_days(500));
    clubhouse::reset(&mut c);
    assert!(!c.extra.clubhouse.ai_bids.iter().any(|b| b.club == target));
    assert_eq!(c.extra.clubhouse.takeover.as_ref().map(|b| b.completes), Some(due));
    assert_eq!(c.extra.clubhouse.cooldown_until, Some(c.date.add_days(500)));
}

#[test]
fn legacy_clubhouse_json_deserializes_with_defaults() {
    let legacy = json!({
        "naming": null,
        "affiliates": [],
        "affiliate_asked": null,
        "vision": [],
        "vision_club": 1,
        "vision_past": [],
        "takeover": {
            "name": "a local business group",
            "kind": "local_business",
            "announced": "2026-08-01",
            "completes": "2026-09-01"
        },
        "takeovers": []
    });
    let ch: ClubHouse = serde_json::from_value(legacy).expect("legacy save deserializes cleanly");
    let b = ch.takeover.unwrap();
    assert_eq!(b.style, BidStyle::Consortium);
    assert!(!b.wants_own_manager);
    assert!(ch.probation.is_none());
    assert!(ch.ai_bids.is_empty());
    assert!(ch.world_takeovers.is_empty());
}
