//! Regression tests for Phase 2: Single Sources of Truth & State Isolation.
//!
//! Covers:
//! 1. Stadium naming rights single source of truth: `clubhouse::sell_naming()`
//!    removes overlapping `Slot::StadiumNaming` deals/offers, uses brands from
//!    `career.commercial.sponsors`, surfaces in `sponsor_of`, `companies()`,
//!    and `commercial::view()`, and `commercial::setup()` seeds starting bonuses.
//! 2. National economy scaling (`economy::Scales`) for commercial staff wages,
//!    stadium naming fees, and affiliate fees.
//! 3. `Fixture.televised` set by `tv::pick()` (capped to `TV_PICKS` per round
//!    even in staggered leagues like Spain) and read by `finance::televised()`
//!    and `finance::page()` (showing TBC before TV picks run).
//! 4. Club-switch isolation: resets `finance.mine`/`finance.past`, scopes
//!    `FinanceView.last_season` via `SeasonRecord.user_club`, and scopes
//!    `finance::season_revenue` / loan offers per club.
//! 5. Out-of-work (sacked/resigned) managers archive outgoing FFP strikes and
//!    embargoes and are not judged or emailed for their former club.

use std::collections::BTreeMap;

use fsw_core::career::commercial::{self, Slot};
use fsw_core::career::extra::jobs::{Opening, Stage};
use fsw_core::career::extra::{clubhouse, fairplay, finance, jobs};
use fsw_core::career::{self, tv, view, Career, FixtureKind, Seat};
use fsw_core::date::Date;
use fsw_core::matchsim::MatchOutcome;
use fsw_core::model::{CompetitionKind, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8, seat: Seat) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world
        .clubs
        .iter()
        .find(|c| c.tier == tier && !world.is_reserve_club(c.id))
        .map(|c| c.id)
        .expect("club in requested tier");
    let career = career::new_career(&mut world, club, seat).expect("new career");
    (pack, world, career)
}

#[test]
fn sell_naming_removes_commercial_slot_uses_brand_catalogue_and_surfaces_in_views() {
    let (pack, mut world, mut c) = setup(501, 1, Seat::club(true, false));
    let club = c.club_id;
    commercial::daily(&world, &mut c, &pack);

    // Season-1 starting deals should now include performance bonuses (parity with AI clubs).
    assert!(
        c.commercial.deals.iter().any(|d| !d.bonuses.is_empty()),
        "user club starting deals must attach performance bonuses like AI clubs"
    );
    assert!(
        c.commercial.deals.iter().any(|d| d.slot == Slot::StadiumNaming),
        "initial commercial setup seeds StadiumNaming before explicit clubhouse sale"
    );

    // Sell stadium naming rights via clubhouse.
    clubhouse::sell_naming(&mut world, &mut c, 5).expect("sell_naming succeeds");
    let naming = c.extra.clubhouse.naming.clone().expect("clubhouse naming active");

    // 1) No double-collection: active deal and open offers for Slot::StadiumNaming are removed.
    assert!(
        !c.commercial.deals.iter().any(|d| d.slot == Slot::StadiumNaming),
        "sell_naming must remove any overlapping Slot::StadiumNaming deal from commercial.deals"
    );
    assert!(
        !c.commercial.offers.iter().any(|o| o.slot == Slot::StadiumNaming),
        "sell_naming must clear pending Slot::StadiumNaming offers"
    );

    // 2) Sponsor comes from career.commercial.sponsors so sponsor_of finds it.
    let expected_id = c
        .commercial
        .sponsors
        .iter()
        .find(|s| !s.deleted && s.name == naming.sponsor)
        .map(|s| s.id)
        .expect("naming_offer sponsor must exist in career.commercial.sponsors");
    assert_eq!(
        commercial::sponsor_of(&world, &c, club, Slot::StadiumNaming, c.date),
        Some(expected_id),
        "sponsor_of must resolve user clubhouse naming sponsor"
    );

    // 3) Companies page lists the club under `clubs` AND `yours`.
    let companies = commercial::companies(&world, &c);
    let comp_row = companies.companies.iter().find(|cv| cv.sponsor.id == expected_id).expect("company present");
    assert!(
        comp_row.clubs.iter().any(|cc| cc.club_id == club && cc.slot == Slot::StadiumNaming),
        "Companies view must include user club in clubs list for naming sponsor"
    );
    assert!(
        comp_row.yours.iter().any(|line| line.contains("Stadium naming rights")),
        "Companies view must show active clubhouse naming rights in `yours` column"
    );

    // 4) CommercialView surfaces the active naming deal as `current` (no false 'No sponsor' UI).
    let cv = commercial::view(&world, &c);
    let slot_view = cv.slots.iter().find(|s| s.slot == Slot::StadiumNaming).expect("StadiumNaming slot");
    assert!(!slot_view.needs_sponsor, "StadiumNaming must not show as needing a sponsor");
    let current = slot_view.current.as_ref().expect("StadiumNaming current deal should reflect clubhouse.naming");
    assert_eq!(current.sponsor, naming.sponsor);
    assert_eq!(current.deal.annual, naming.yearly);
}

#[test]
fn commercial_wages_naming_and_affiliates_scale_with_national_economy() {
    let pack = Pack::england();
    let mut world = generate(&pack, 502);

    // Create a second smaller football economy by cloning a tier-1 and tier-2 competition/club
    // or mutating a second nation's top-flight TV money to 2% of England's.
    let eng_comp = world
        .competitions
        .iter()
        .find(|k| k.kind == CompetitionKind::League && k.tier == Some(1))
        .unwrap()
        .clone();
    let rich_club = world.clubs.iter().find(|c| c.tier == 1 && !world.is_reserve_club(c.id)).unwrap().id;
    let rich_aff = world
        .clubs
        .iter()
        .find(|c| c.tier == 2 && c.nation == world.club(rich_club).unwrap().nation && !world.is_reserve_club(c.id))
        .unwrap()
        .id;

    // Make a small-economy nation "SML" with 1/50th of top-flight TV money.
    let rich_tv = eng_comp.record.money.tv_weekly.unwrap_or(1_200_000).max(1_000_000);
    let mut small_comp = eng_comp.clone();
    small_comp.id = 90_001;
    small_comp.key = "sml-1".into();
    small_comp.nation = "SML".into();
    small_comp.record.money.tv_weekly = Some(rich_tv / 50);
    small_comp.club_ids.clear();
    world.competitions.push(small_comp);

    let mut small_club = world.club(rich_club).unwrap().clone();
    small_club.id = 90_101;
    small_club.nation = "SML".into();
    small_club.competition_id = 90_001;
    small_club.finances.balance = 50_000_000;
    let small_club_id = small_club.id;

    let mut small_aff = world.club(rich_aff).unwrap().clone();
    small_aff.id = 90_102;
    small_aff.nation = "SML".into();
    small_aff.finances.balance = 10_000_000;
    let small_aff_id = small_aff.id;

    world.clubs.push(small_club);
    world.clubs.push(small_aff);
    world.competitions.iter_mut().find(|k| k.id == 90_001).unwrap().club_ids.push(small_club_id);

    // Rich club measurements.
    let mut c_rich = career::new_career(&mut world, rich_club, Seat::club(true, false)).unwrap();
    world.clubs.iter_mut().find(|c| c.id == rich_club).unwrap().finances.balance = 50_000_000;
    commercial::setup(&world, &mut c_rich, &pack);
    let rich_staff_wages: i64 = c_rich.commercial.staff.iter().map(|s| s.wage_weekly).sum();
    let rich_cand_wages: i64 = c_rich.commercial.candidates.iter().map(|s| s.wage_weekly).sum();
    clubhouse::sell_naming(&mut world, &mut c_rich, 5).unwrap();
    let rich_naming = c_rich.extra.clubhouse.naming.as_ref().unwrap().yearly;
    clubhouse::link(&mut world, &mut c_rich, rich_aff).unwrap();
    let rich_aff_fee = c_rich.extra.clubhouse.affiliates[0].yearly;

    // Small-economy club with identical tier, stadium capacity, and reputation.
    let mut c_small = career::new_career(&mut world, small_club_id, Seat::club(true, false)).unwrap();
    commercial::setup(&world, &mut c_small, &pack);
    let small_staff_wages: i64 = c_small.commercial.staff.iter().map(|s| s.wage_weekly).sum();
    let small_cand_wages: i64 = c_small.commercial.candidates.iter().map(|s| s.wage_weekly).sum();
    clubhouse::sell_naming(&mut world, &mut c_small, 5).unwrap();
    let small_naming = c_small.extra.clubhouse.naming.as_ref().unwrap().yearly;
    clubhouse::link(&mut world, &mut c_small, small_aff_id).unwrap();
    let small_aff_fee = c_small.extra.clubhouse.affiliates[0].yearly;

    // (1/50)^0.57 ≈ 0.107 -> small-economy values must be well under a third of rich-economy values.
    assert!(
        small_staff_wages < rich_staff_wages / 3,
        "commercial staff wages must scale with economy (rich {rich_staff_wages}, small {small_staff_wages})"
    );
    assert!(
        small_cand_wages < rich_cand_wages / 3,
        "commercial candidate wages must scale with economy (rich {rich_cand_wages}, small {small_cand_wages})"
    );
    assert!(
        small_naming < rich_naming / 3,
        "stadium naming fee must scale with economy (rich {rich_naming}, small {small_naming})"
    );
    assert!(
        small_aff_fee < rich_aff_fee / 3,
        "affiliate fee must scale with economy (rich {rich_aff_fee}, small {small_aff_fee})"
    );
}

#[test]
fn tv_pick_caps_televised_matches_per_round_even_in_staggered_leagues_and_finance_matches_it() {
    let (_pack, mut world, mut c) = setup(503, 1, Seat::club(true, false));
    let comp = world.club(c.club_id).unwrap().competition_id;

    // Switch the league to ESP so tv::pick() uses ESP1's 10-slot staggered weekend profile
    // (spreading one round across Friday, Saturday, Sunday, and Monday).
    world.competitions.iter_mut().find(|k| k.id == comp).unwrap().nation = "ESP".into();
    for f in &mut c.season.fixtures {
        if f.competition_id == comp && f.kind == FixtureKind::League {
            f.kickoff = 0;
            f.televised = false;
        }
    }

    // Run tv::pick() for the opening 5 weeks.
    tv::pick(&world, &mut c);

    // Group picked league rounds and verify each round has <= TV_PICKS televised fixtures
    // even when matches are spread across 3-4 separate calendar days!
    let mut by_round: BTreeMap<u16, Vec<_>> = BTreeMap::new();
    for f in &c.season.fixtures {
        if f.competition_id == comp && f.kind == FixtureKind::League && f.kickoff > 0 {
            by_round.entry(f.round).or_default().push(f.clone());
        }
    }
    assert!(!by_round.is_empty(), "tv::pick should have confirmed opening rounds");

    let mut saw_multi_day_round = false;
    for (round, fixtures) in &by_round {
        let unique_days: std::collections::BTreeSet<Date> = fixtures.iter().map(|f| f.date).collect();
        if unique_days.len() >= 3 {
            saw_multi_day_round = true;
        }
        let tv_count = fixtures.iter().filter(|f| f.televised).count();
        assert!(
            tv_count <= finance::TV_PICKS(),
            "round {round} spread across {} days must have at most {} televised matches, got {tv_count}",
            unique_days.len(),
            finance::TV_PICKS()
        );
        assert!(tv_count >= 1, "top-flight round {round} should have at least 1 televised match");
        for f in fixtures {
            assert_eq!(
                finance::televised(&world, &c, f),
                f.televised,
                "finance::televised must match Fixture.televised 1-for-1"
            );
        }
    }
    assert!(saw_multi_day_round, "ESP1 profile should spread a round across 3+ calendar days");

    // Verify facility fees are paid ONLY for televised fixtures in a round (not every standalone day).
    let round1 = by_round.values().next().unwrap().clone();
    let expected_tv_fixtures = round1.iter().filter(|f| f.televised).count();
    let dummy_outcome = MatchOutcome {
        home_goals: 1,
        away_goals: 1,
        extra_time: false,
        penalties: None,
        events: Vec::new(),
        stats: Default::default(),
        players: Vec::new(),
        replay: None,
        analysis: None,
        pds: Vec::new(),
        notes: Vec::new(),
        sub_clashes: Vec::new(),
    };
    let mut clubs_paid = 0usize;
    for f in &round1 {
        let h_before = c.clubs[&f.home].ledger.tv;
        let a_before = c.clubs[&f.away].ledger.tv;
        finance::after_fixture(&mut world, &mut c, f, &dummy_outcome);
        let h_paid = c.clubs[&f.home].ledger.tv > h_before;
        let a_paid = c.clubs[&f.away].ledger.tv > a_before;
        assert_eq!(h_paid, f.televised);
        assert_eq!(a_paid, f.televised);
        if h_paid {
            clubs_paid += 1;
        }
        if a_paid {
            clubs_paid += 1;
        }
    }
    assert_eq!(clubs_paid, expected_tv_fixtures * 2);

    // Verify unpicked future matches (kickoff == 0) render "TBC" on the Finances page.
    let has_unpicked = c
        .season
        .fixtures
        .iter()
        .any(|f| f.kind == FixtureKind::League && (f.home == c.club_id || f.away == c.club_id) && f.kickoff == 0);
    if has_unpicked {
        let page = finance::page(&world, &c);
        let json = serde_json::to_string(&page).unwrap();
        assert!(json.contains("TBC"), "unpicked future matches should show TBC in finances page");
    }
}

#[test]
fn club_switch_resets_finance_state_and_scopes_last_season_and_loan_offers() {
    let (pack, mut world, mut c) = setup(504, 1, Seat::club(false, true));
    let rich_club = c.club_id;
    let small_club = world
        .clubs
        .iter()
        .find(|x| x.tier == 4 && x.id != rich_club && !world.is_reserve_club(x.id))
        .map(|x| x.id)
        .expect("tier 4 club");

    // Simulate a rich Tier-1 season with £300m revenue and populated TV/prize counters.
    {
        let cs = c.clubs.get_mut(&rich_club).unwrap();
        cs.ledger = Default::default();
        cs.ledger.gate = 300_000_000;
        cs.ledger.player_wages = 80_000_000;
    }
    c.extra.finance.mine.year = c.season.year;
    c.extra.finance.mine.tv_equal = 50_000_000;
    c.extra.finance.mine.televised = 14;
    c.extra.finance.past.push(c.extra.finance.mine.clone());

    // Roll over season 1 so SeasonRecord + fairplay.rolling are populated for rich_club.
    c.season.fixtures.clear();
    c.date = c.season.rollover.add_days(-1);
    let stop = career::advance(&mut world, &mut c, &pack);
    assert!(matches!(stop, career::Stop::SeasonEnd { .. }));
    assert_eq!(c.history.last().unwrap().user_club, rich_club);

    // At rich_club, FinanceView.last_season is present.
    assert!(view::finances(&world, &c).last_season.is_some());

    // Switch to the small Tier-4 club.
    c.extra.jobs.openings.push(Opening {
        club: small_club,
        since: c.date,
        closes: c.date.add_days(14),
        approach: true,
        stage: Some(Stage::Offered),
        answers: Vec::new(),
        wage: 2_000,
        years: 2,
        reply_on: None,
    });
    jobs::take_job(&mut world, &mut c, &pack, small_club).expect("take_job succeeds");

    // 1) finance.mine and finance.past are reset for the new club.
    assert_eq!(c.extra.finance.mine.tv_equal, 0, "finance.mine must reset on club switch");
    assert_eq!(c.extra.finance.mine.televised, 0, "finance.mine.televised must reset on club switch");
    assert!(c.extra.finance.past.is_empty(), "finance.past must clear on club switch");

    // 2) FinanceView.last_season must NOT leak the old Tier-1 club's £300m ledger.
    assert!(
        view::finances(&world, &c).last_season.is_none(),
        "FinanceView.last_season must be None after switching to a different club"
    );

    // 3) Bank loan offers for the Tier-4 club must NOT be inflated by the old Tier-1 club's £300m revenue!
    world.clubs.iter_mut().find(|x| x.id == small_club).unwrap().finances.balance = 500_000;
    world.clubs.iter_mut().find(|x| x.id == small_club).unwrap().finances.loans.clear();
    world.clubs.iter_mut().find(|x| x.id == small_club).unwrap().finances.debt = 0;
    let small_offers = finance::offers(&world, &c, small_club);
    let max_offer = small_offers.iter().map(|o| o.1).max().unwrap_or(0);
    assert!(
        max_offer < 50_000_000,
        "Tier-4 club loan offer ({max_offer}) must not inherit old Tier-1 club's £300m revenue"
    );
}

#[test]
fn resigned_manager_archives_ffp_and_is_not_judged_for_former_club() {
    let (_pack, mut world, mut c) = setup(505, 1, Seat::club(false, true));
    let old_club = c.club_id;
    let embargo_end = c.date.add_days(180);

    // Give the user club 1 strike, an active embargo, and a breaching season ledger.
    c.extra.fairplay.strikes = 1;
    c.extra.fairplay.embargo_until = Some(embargo_end);
    {
        let cs = c.clubs.get_mut(&old_club).unwrap();
        cs.ledger = Default::default();
        cs.ledger.gate = 10_000_000;
        cs.ledger.player_wages = 20_000_000; // 200% wages -> extreme breach
    }
    world.clubs.iter_mut().find(|x| x.id == old_club).unwrap().finances.balance = -5_000_000;

    // Manager resigns -> out of work.
    jobs::resign(&mut world, &mut c).expect("resign succeeds");
    assert!(c.sacked);
    assert_eq!(c.extra.fairplay.strikes, 0, "user strikes cleared on resignation");
    assert_eq!(c.extra.fairplay.embargo_until, None, "user embargo_until cleared on resignation");
    assert_eq!(c.extra.fairplay.ai_strikes.get(&old_club).copied(), Some(1), "former club strikes archived");
    assert_eq!(c.extra.fairplay.embargoes.get(&old_club).copied(), Some(embargo_end), "former club embargo archived");

    // Run FFP season_end while manager is out of work.
    let inbox_before = c.inbox.len();
    let user_hist_before = c.extra.fairplay.history.len();
    fairplay::season_end(&mut world, &mut c);

    // Out-of-work manager must NOT get judged or emailed for the former club.
    assert_eq!(c.extra.fairplay.history.len(), user_hist_before, "unemployed manager must not get a user FFP verdict");
    assert_eq!(
        c.inbox[inbox_before..].iter().filter(|m| m.subject.contains("Financial rules")).count(),
        0,
        "unemployed manager must not receive League Office FFP sanction emails for former club"
    );
    // Former club IS judged in the AI loop and escalates from 1 strike to 2.
    assert_eq!(
        c.extra.fairplay.ai_strikes.get(&old_club).copied(),
        Some(2),
        "former club must still be judged in the AI FFP loop"
    );
}
