//! Regression tests for Phase 3: Guardrails & UI Sync.
//!
//! Covers:
//! 1. `fairplay::status()` and `fairplay::monthly()` honor `is_cash_safe()` so
//!    cash-rich clubs are not shown contradictory Extreme breach / points-deduction
//!    alarms all season before being downgraded to Minor at season end.
//! 2. `fairplay::season_end()` books FFP fines into `Ledger.ffp_fines` (counted
//!    in `Ledger::expenses()`) and `finance::corporation_tax()` excludes FFP fines
//!    from deductible expenses so breaching clubs do not receive a tax rebate.
//! 3. `fairplay::page()` sorts the Past Seasons table chronologically descending
//!    across user-club and AI-club verdicts.
//! 4. Owner budget setters (`set_transfer_budget`, `set_wage_budget`) enforce
//!    sacked, embargo, takeover-freeze, overdraft, solvency ceiling, and
//!    pending-signing reservation guardrails.
//! 5. `board::act` blocks `BudgetKind::Transfer` requests (and approvals of AI
//!    manager requests) while under FFP embargo or takeover freeze.
//! 6. `CompanyAction::Delete` rejects deleting active user-club sponsors (both
//!    `commercial.deals` and `clubhouse.naming`), and `commercial::season_bonuses`
//!    skips deleted-sponsor deals.
//! 7. `CommercialAction::Extend` caps stacking past 4 seasons and gives a real
//!    >=10% (min +£10) raise for wages under £100/wk; `commercial::setup()`
//!    attaches season-1 bonuses and scales staff wages by national economy.
//! 8. `view::finances()` separates `staff_wages_weekly` (football staff only,
//!    matching `market::weekly_wages`) from `commercial_wages_weekly`, and
//!    `commercial::view()` exposes active `clubhouse.naming` on `Slot::StadiumNaming`.

use fsw_core::career::board::{self, Answer, BoardAction, BudgetKind, BudgetRequest, RequestOutcome};
use fsw_core::career::commercial::{
    self, Achieved, Bonus, BonusKind, CommercialAction, CompanyAction, Slot, SponsorDeal,
};
use fsw_core::career::extra::{clubhouse, fairplay, finance};
use fsw_core::career::market::{self, Deal, DealKind, Offer, Stage as DealStage, Terms};
use fsw_core::career::{self, pages, view, Career, Seat};
use fsw_core::date::Date;
use fsw_core::model::{OwnerKind, World};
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
fn ffp_status_and_monthly_honor_cash_reserve_shield() {
    let (_pack, mut world, mut c) = setup(701, 1, Seat::club(true, true));
    let club = c.club_id;

    // Engineer a large operating loss (>£200m loss) that would normally be an Extreme breach,
    // while giving the club massive bank reserves (£400m) that trigger `is_cash_safe()`.
    {
        let cs = c.clubs.get_mut(&club).unwrap();
        cs.ledger = Default::default();
        cs.ledger.gate = 20_000_000;
        cs.ledger.tv = 80_000_000;
        cs.ledger.player_wages = 155_000_000;
        cs.ledger.transfers_out = 0;
    }
    // Mark 4 home fixtures played so `status()` moves past the early-season grace window.
    for f in c
        .season
        .fixtures
        .iter_mut()
        .filter(|f| f.home == club && f.competition_id != 0)
        .take(4)
    {
        f.result = Some(fsw_core::career::calendar::FixtureResult {
            home_goals: 1,
            away_goals: 0,
            extra_time: false,
            penalties: None,
            goals: Vec::new(),
            attendance: 20_000,
            away_attendance: 1_000,
            stats: None,
            players: Vec::new(),
            events: Vec::new(),
            formations: None,
        });
    }
    c.date = Date::new(c.season.year, 11, 1);

    // Without strong cash reserves, the exact same ledger is an Extreme breach.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 0;
    let unshielded = fairplay::status(&world, &c, club);
    assert!(unshielded.breach && !unshielded.cash_safe);
    assert_eq!(unshielded.severity, fairplay::Severity::Extreme);

    // With £400m liquid reserves, `is_cash_safe()` shields the club to Minor.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 400_000_000;
    let s = fairplay::status(&world, &c, club);
    assert!(s.breach, "club is breaching operating loss / wage rules");
    assert!(s.cash_safe, "cash-rich club must report cash_safe == true");
    assert_eq!(
        s.severity,
        fairplay::Severity::Minor,
        "cash-safe club must be downgraded to Minor in live status, matching season_end()"
    );

    // Monthly Finance Director warning must reflect the reserve shield rather than
    // screaming about embargoes or points deductions.
    let inbox_before = c.inbox.len();
    fairplay::monthly(&world, &mut c);
    assert_eq!(c.inbox.len(), inbox_before + 1, "monthly should still notify the user");
    let msg = c.inbox.last().unwrap();
    assert!(
        msg.body.to_ascii_lowercase().contains("cash reserves shield")
            && msg.body.to_ascii_lowercase().contains("minor fine")
            && !msg.body.to_ascii_lowercase().contains("extreme breach"),
        "cash-safe monthly alert must explain reserve shield, not threaten an extreme breach; got: {}",
        msg.body
    );

    // Page must also explain the cash-reserve shield.
    let page = fairplay::page(&world, &c);
    let summary_text: String = page
        .tabs
        .iter()
        .flat_map(|t| t.blocks.iter())
        .map(|b| format!("{b:?}"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        summary_text.contains("Cash-reserve shield active"),
        "FFP page should surface the cash-reserve shield note"
    );
}

#[test]
fn ffp_fines_book_to_ledger_and_are_non_deductible_for_corporation_tax() {
    let (_pack, mut world, mut c) = setup(702, 1, Seat::club(true, true));
    let club = c.club_id;

    // Set up a profitable club on paper whose wage ratio breaches the league limit
    // (or a Minor breach with a cash fine) so season_end levies an FFP fine,
    // while keeping pre-tax operating profit positive so corporation_tax runs.
    // Specifically: revenue = £100m, player_wages = £95m (95% > wage limit -> breach),
    // balance = £400m (cash_safe -> Minor fine, no embargo/points deduction).
    // Operating profit before FFP fine = £100m - £95m = £5m.
    {
        let cs = c.clubs.get_mut(&club).unwrap();
        cs.ledger = Default::default();
        cs.ledger.gate = 100_000_000;
        cs.ledger.player_wages = 95_000_000;
    }
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 400_000_000;

    let bal_before_ffp = world.club(club).unwrap().finances.balance;
    fairplay::season_end(&mut world, &mut c);

    let fine = c.clubs[&club].ledger.ffp_fines;
    assert!(fine > 0, "FFP season_end must book fines into Ledger.ffp_fines");
    assert_eq!(
        bal_before_ffp - world.club(club).unwrap().finances.balance,
        fine,
        "club cash deduction must equal Ledger.ffp_fines"
    );
    assert!(
        c.clubs[&club].ledger.expenses() >= 95_000_000 + fine,
        "Ledger::expenses() must include ffp_fines"
    );

    // Corporation tax must ignore ffp_fines as a deductible expense:
    // taxable profit is £100m - £95m = £5m, NOT £5m - fine!
    finance::corporation_tax(&mut world, &mut c);
    let expected_tax = ((5_000_000.0 * finance::CORPORATION_TAX()) as i64) / 1000 * 1000;
    assert_eq!(
        c.clubs[&club].ledger.tax, expected_tax,
        "FFP fines must NOT reduce taxable profit for corporation tax"
    );
}

#[test]
fn ffp_past_seasons_table_sorted_chronologically_across_user_and_ai() {
    let (_pack, world, mut c) = setup(703, 1, Seat::club(true, true));
    let club = c.club_id;
    let ai_club = world
        .clubs
        .iter()
        .find(|x| x.id != club && !world.is_reserve_club(x.id))
        .unwrap()
        .id;

    c.extra.fairplay.history = vec![
        fairplay::Verdict { year: 2024, club, wage_pct: 60, loss: 0, allowed_loss: 10_000_000, breach: false, severity: fairplay::Severity::None, sanction: "Passed".into() },
        fairplay::Verdict { year: 2026, club, wage_pct: 62, loss: 0, allowed_loss: 10_000_000, breach: false, severity: fairplay::Severity::None, sanction: "Passed".into() },
    ];
    c.extra.fairplay.ai_history = vec![
        fairplay::Verdict { year: 2025, club: ai_club, wage_pct: 95, loss: 50_000_000, allowed_loss: 10_000_000, breach: true, severity: fairplay::Severity::Serious, sanction: "Fine".into() },
        fairplay::Verdict { year: 2027, club: ai_club, wage_pct: 99, loss: 60_000_000, allowed_loss: 10_000_000, breach: true, severity: fairplay::Severity::Extreme, sanction: "Points".into() },
    ];

    let page = fairplay::page(&world, &c);
    let past_tab = page
        .tabs
        .iter()
        .find(|t| t.key == "history")
        .expect("past seasons tab");
    let years: Vec<String> = past_tab
        .blocks
        .iter()
        .find_map(|b| match b {
            pages::Block::Table { rows, .. } => Some(rows.iter().map(|r| r.cells[0].text.clone()).collect()),
            _ => None,
        })
        .expect("past seasons table");

    assert_eq!(
        years,
        vec!["2027/28", "2026/27", "2025/26", "2024/25"],
        "Past Seasons table must be sorted chronologically descending across user and AI verdicts"
    );
}

#[test]
fn owner_budget_setters_enforce_solvency_embargo_takeover_and_reservations() {
    let (_pack, mut world, mut c) = setup(704, 1, Seat::club(true, true));
    let club = c.club_id;

    // 1. Transfer budget capped to cash balance and rejected when overdrawn.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 10_000_000;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.transfer_budget = 2_000_000;
    assert!(market::set_transfer_budget(&mut world, &c, 8_000_000).is_ok());
    assert!(
        market::set_transfer_budget(&mut world, &c, 15_000_000).is_err(),
        "transfer budget must not exceed club cash balance"
    );

    // Overdrawn club: cannot set >0, can cut to 0.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = -1_000_000;
    assert!(market::set_transfer_budget(&mut world, &c, 500_000).is_err());
    assert!(market::set_transfer_budget(&mut world, &c, 0).is_ok());

    // FFP embargo: cannot allocate >0 even with plenty of cash.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 50_000_000;
    c.extra.fairplay.embargo_until = Some(c.date.add_days(90));
    assert!(
        market::set_transfer_budget(&mut world, &c, 1_000_000).is_err(),
        "embargoed club cannot set positive transfer budget"
    );
    assert!(market::set_transfer_budget(&mut world, &c, 0).is_ok());
    c.extra.fairplay.embargo_until = None;

    // Takeover freeze: cannot raise transfer or wage budget.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.transfer_budget = 5_000_000;
    let orig_wage_budget = world.club(club).unwrap().finances.wage_budget_weekly;
    c.extra.clubhouse.takeover = Some(clubhouse::Bid {
        name: "Apex Consortium".into(),
        kind: OwnerKind::Consortium,
        style: Default::default(),
        announced: c.date,
        completes: c.date.add_days(30),
        wants_own_manager: false,
    });
    assert!(market::set_transfer_budget(&mut world, &c, 6_000_000).is_err());
    assert!(career::set_wage_budget(&mut world, &c, orig_wage_budget + 50_000).is_err());
    c.extra.clubhouse.takeover = None;

    // Committed pending signing reservation protects transfer and wage budgets from being dropped below committed spend.
    let target_player = world
        .players
        .iter()
        .find(|p| p.club_id != Some(club))
        .unwrap()
        .id;
    let (pw, sw) = market::weekly_wages(&world, club);
    c.market.deals.push(Deal {
        id: 777,
        player_id: target_player,
        player_name: "Pending Signing".into(),
        from: None,
        to: club,
        kind: DealKind::Permanent,
        offer: Offer::fee(3_000_000),
        counter: None,
        demand: None,
        terms: Some(Terms {
            wage_weekly: 20_000,
            years: 3,
            signing_bonus: 500_000,
            release_clause: None,
            relegation_release: None,
            appearance_bonus: 0,
            goal_bonus: 0,
            role: market::Role::Regular,
        }),
        agent_fee: 100_000,
        stage: DealStage::Agreed,
        rounds: 1,
        terms_rounds: 1,
        created: c.date,
        updated: c.date,
        completes: Some(c.date.add_days(7)),
        note: String::new(),
        ai_next: None,
        bonuses: None,
        stalls: 0,
        preagreed: false,
    });
    assert!(
        market::set_transfer_budget(&mut world, &c, 2_000_000).is_err(),
        "cannot drop transfer budget below reserved signing spend (£3.6m)"
    );
    assert!(market::set_transfer_budget(&mut world, &c, 4_000_000).is_ok());
    assert!(
        career::set_wage_budget(&mut world, &c, pw + sw).is_err(),
        "cannot drop wage budget below current wages + reserved pending wages"
    );
    c.market.deals.clear();

    // Wage budget: blocked from raising while overdrawn or past solvency ceiling.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = -500_000;
    assert!(career::set_wage_budget(&mut world, &c, orig_wage_budget + 10_000).is_err());
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 5_000_000;
    assert!(
        career::set_wage_budget(&mut world, &c, 500_000_000).is_err(),
        "cannot set an absurd weekly wage budget beyond club solvency ceiling"
    );

    // Sacked owner cannot set budgets.
    c.sacked = true;
    assert!(market::set_transfer_budget(&mut world, &c, 0).is_err());
    assert!(career::set_wage_budget(&mut world, &c, orig_wage_budget).is_err());
}

#[test]
fn board_transfer_budget_requests_blocked_during_embargo_and_takeover_freeze() {
    let (_pack, mut world, mut c) = setup(705, 1, Seat::club(false, true));
    let club = c.club_id;
    let owner_id = world.club(club).unwrap().owner_id;
    world.owners.iter_mut().find(|o| o.id == owner_id).unwrap().wealth = 200_000_000;
    let wealth_before = world.owner(owner_id).unwrap().wealth;
    let tb_before = world.club(club).unwrap().finances.transfer_budget;

    // Under FFP embargo: request is rejected without burning cooldown or extracting owner wealth.
    c.extra.fairplay.embargo_until = Some(c.date.add_days(60));
    let res = board::act(
        &mut world,
        &mut c,
        BoardAction::Request { kind: BudgetKind::Transfer, amount: 1_000_000, reason: "Need a striker".into() },
    );
    assert!(res.is_err(), "transfer budget request must be rejected during FFP embargo");
    assert!(c.board.requests.is_empty(), "rejected embargo request must not record a cooldown entry");
    assert_eq!(world.owner(owner_id).unwrap().wealth, wealth_before);
    assert_eq!(world.club(club).unwrap().finances.transfer_budget, tb_before);
    c.extra.fairplay.embargo_until = None;

    // Under takeover freeze: request is also rejected.
    c.extra.clubhouse.takeover = Some(clubhouse::Bid {
        name: "Northstar Capital".into(),
        kind: OwnerKind::Consortium,
        style: Default::default(),
        announced: c.date,
        completes: c.date.add_days(21),
        wants_own_manager: false,
    });
    let res = board::act(
        &mut world,
        &mut c,
        BoardAction::Request { kind: BudgetKind::Transfer, amount: 1_000_000, reason: "Need a winger".into() },
    );
    assert!(res.is_err(), "transfer budget request must be rejected during takeover freeze");
    assert!(c.board.requests.is_empty());
    c.extra.clubhouse.takeover = None;

    // Owner answering a pending AI manager transfer request: Approve blocked during embargo, Decline still works.
    c.seat = Seat::club(true, false);
    c.board.requests.push(BudgetRequest {
        id: 42,
        date: c.date,
        from: None,
        kind: BudgetKind::Transfer,
        amount: 2_000_000,
        granted: 0,
        outcome: RequestOutcome::Pending,
        reason: "Cover at CB".into(),
        reply: String::new(),
    });
    c.extra.fairplay.embargo_until = Some(c.date.add_days(60));
    assert!(
        board::act(&mut world, &mut c, BoardAction::Answer { id: 42, answer: Answer::Approve }).is_err(),
        "owner cannot approve transfer budget increase during embargo"
    );
    assert!(
        board::act(&mut world, &mut c, BoardAction::Answer { id: 42, answer: Answer::Decline }).is_ok(),
        "owner can still decline transfer budget request during embargo"
    );
}

#[test]
fn company_delete_blocked_for_active_sponsors_and_bonuses_skip_deleted() {
    let (pack, mut world, mut c) = setup(706, 1, Seat::club(true, true));
    commercial::setup(&world, &mut c, &pack);

    // Deleting a company currently sponsoring the user club via commercial.deals must be rejected.
    let active_sponsor_id = c.commercial.deals[0].sponsor_id;
    assert!(
        commercial::company_act(&world, &mut c, CompanyAction::Delete { id: active_sponsor_id }).is_err(),
        "must not delete a company with an active user-club sponsorship deal"
    );

    // Deleting a company sponsoring stadium naming rights via clubhouse.naming must also be rejected.
    let unused_for_naming = c
        .commercial
        .sponsors
        .iter()
        .find(|s| !s.deleted && !c.commercial.deals.iter().any(|d| d.sponsor_id == s.id))
        .unwrap()
        .clone();
    c.extra.clubhouse.naming = Some(clubhouse::Naming {
        sponsor: unused_for_naming.name.clone(),
        old_name: "Old Park".into(),
        yearly: 1_500_000,
        until: c.season.year + 3,
    });
    assert!(
        commercial::company_act(&world, &mut c, CompanyAction::Delete { id: unused_for_naming.id }).is_err(),
        "must not delete a company with an active clubhouse stadium naming deal"
    );

    // Deleting an unrelated company is still allowed.
    let unrelated_id = c
        .commercial
        .sponsors
        .iter()
        .find(|s| {
            !s.deleted
                && s.id != unused_for_naming.id
                && !c.commercial.deals.iter().any(|d| d.sponsor_id == s.id)
        })
        .unwrap()
        .id;
    assert!(commercial::company_act(&world, &mut c, CompanyAction::Delete { id: unrelated_id }).is_ok());

    // Defense in depth: season_bonuses must skip any past/active deal whose sponsor is marked deleted.
    let year = c.season.year;
    c.commercial.deals.clear();
    c.commercial.past.clear();
    c.commercial.past.push(SponsorDeal {
        id: 88_888,
        slot: Slot::ShirtFront,
        sponsor_id: unrelated_id,
        annual: 1_000_000,
        starts: Date::new(year, 7, 1),
        ends: Date::new(year, 12, 1),
        bonuses: vec![Bonus { kind: BonusKind::Survival, amount: 500_000 }],
        bonus_paid: 0,
    });
    c.date = Date::new(year + 1, 5, 20);
    let sponsorship_before = c.clubs[&c.club_id].ledger.sponsorship;
    commercial::season_bonuses(
        &mut world,
        &mut c,
        &Achieved { champion: false, promoted: false, relegated: false, top_half: true, cups_won: 0 },
    );
    assert_eq!(
        c.clubs[&c.club_id].ledger.sponsorship, sponsorship_before,
        "deleted sponsor must not pay season-end bonuses"
    );
}

#[test]
fn commercial_extend_caps_stacking_and_raises_small_wages_and_setup_scales_economy() {
    let (pack, mut world, mut c) = setup(707, 1, Seat::club(true, true));
    commercial::setup(&world, &mut c, &pack);

    // Setup must attach season-1 performance bonuses to initial deals (matching ensure_ai_club).
    assert!(
        c.commercial.deals.iter().any(|d| !d.bonuses.is_empty()),
        "initial user-club deals in commercial::setup must include performance bonuses"
    );
    let eng_wages: i64 = c.commercial.staff.iter().map(|s| s.wage_weekly).sum();

    // CommercialAction::Extend must give a real raise on wages < £100/wk (no £0 truncation bug)
    // and refuse to stack extensions beyond 4 seasons.
    let staff_id = c.commercial.staff[0].id;
    c.commercial.staff[0].wage_weekly = 40;
    c.commercial.staff[0].contract_until = Some(Date::new(c.season.year + 1, 6, 30));

    commercial::act(&mut world, &mut c, CommercialAction::Extend { staff_id }).expect("first extend");
    assert_eq!(
        c.commercial.staff[0].wage_weekly, 50,
        "£40/wk commercial staff must receive a real raise to £50/wk, not truncate back to £40"
    );

    // Keep extending until the 4-season cap is reached; further extensions must fail.
    let mut attempts = 0;
    loop {
        match commercial::act(&mut world, &mut c, CommercialAction::Extend { staff_id }) {
            Ok(_) => {
                attempts += 1;
                assert!(attempts < 6, "Extend must cap contract length rather than stacking indefinitely");
            }
            Err(_) => break,
        }
    }
    let capped_end = c.commercial.staff[0].contract_until.unwrap();
    assert!(
        capped_end <= Date::new(c.season.year + 4, 6, 30),
        "capped contract end {capped_end} must not exceed 4 seasons from today"
    );

    // National economy scaling: a smaller football economy (with lower top-division TV money)
    // must pay lower commercial staff wages than England at the same tier.
    let mut small_world = generate(&Pack::england(), 707);
    let club = c.club_id;
    let mut small_comp = small_world
        .competitions
        .iter()
        .find(|comp| comp.kind == fsw_core::model::CompetitionKind::League && comp.tier == Some(1))
        .unwrap()
        .clone();
    small_comp.id = 999_001;
    small_comp.nation = "Smallia".into();
    small_comp.record.money.tv_weekly = Some(20_000);
    small_world.competitions.push(small_comp);
    small_world.clubs.iter_mut().find(|x| x.id == club).unwrap().nation = "Smallia".into();
    let mut small_career = career::new_career(&mut small_world, club, Seat::club(true, true)).unwrap();
    commercial::setup(&small_world, &mut small_career, &pack);
    let small_wages: i64 = small_career.commercial.staff.iter().map(|s| s.wage_weekly).sum();
    assert!(
        small_wages < eng_wages,
        "commercial staff wages in a smaller economy ({small_wages}) must scale below England ({eng_wages})"
    );
}

#[test]
fn finance_view_separates_commercial_wages_and_slot_view_shows_clubhouse_naming() {
    let (pack, world, mut c) = setup(708, 1, Seat::club(true, true));
    commercial::setup(&world, &mut c, &pack);
    let club = c.club_id;

    let (pw, sw) = market::weekly_wages(&world, club);
    let comm_wages = commercial::wages(&c);
    assert!(comm_wages > 0, "club should have commercial staff wages");

    let fv = view::finances(&world, &c);
    assert_eq!(fv.player_wages_weekly, pw);
    assert_eq!(
        fv.staff_wages_weekly, sw,
        "FinanceView.staff_wages_weekly must match football staff wages used by wage-budget checks"
    );
    assert_eq!(
        fv.commercial_wages_weekly, comm_wages,
        "FinanceView.commercial_wages_weekly must report commercial department wages separately"
    );

    // When Slot::StadiumNaming is filled by clubhouse.naming (and absent from commercial.deals),
    // commercial::view() must still surface the active sponsor and annual figure rather than None.
    c.commercial.deals.retain(|d| d.slot != Slot::StadiumNaming);
    let sponsor = c.commercial.sponsors.iter().find(|s| !s.deleted).unwrap().clone();
    c.extra.clubhouse.naming = Some(clubhouse::Naming {
        sponsor: sponsor.name.clone(),
        old_name: "City Ground".into(),
        yearly: 2_500_000,
        until: c.season.year + 4,
    });

    let cv = commercial::view(&world, &c);
    let naming_slot = cv.slots.iter().find(|s| s.slot == Slot::StadiumNaming).unwrap();
    let cur = naming_slot
        .current
        .as_ref()
        .expect("Slot::StadiumNaming must display active clubhouse naming deal");
    assert_eq!(cur.sponsor, sponsor.name);
    assert_eq!(cur.deal.annual, 2_500_000);
    assert!(!naming_slot.needs_sponsor);
    assert!(naming_slot.note.is_some(), "clubhouse naming slot should include explanatory note");
}
