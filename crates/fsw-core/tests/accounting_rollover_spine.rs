//! Regression tests for Phase 1: Accounting & Rollover Spine.
//!
//! Covers:
//! 1. Season-end rollover order (TV merit, league prizes, and sponsor bonuses
//!    land before FFP/PSR, insolvency, and corporation tax; clubs are judged
//!    in their closing-season division before tier moves apply).
//! 2. Next-season stadium naming rights and affiliate renewals execute in
//!    `clubhouse::new_season` after the ledger reset, booking both sides.
//! 3. Loan principal repayments are tracked separately from interest/fees in
//!    `Ledger` so debt paydowns neither inflate FFP loss nor shelter tax.
//! 4. Day-1 monthly order runs `repay_loans -> owners_back_clubs -> finance::monthly`.
//! 5. Malformed database loans with `monthly_repayment <= interest` always
//!    amortize positively and terminate.

use serde_json::json;

use fsw_core::career::commercial::{self, Bonus, BonusKind, Slot, SponsorDeal};
use fsw_core::career::extra::{clubhouse, fairplay, finance};
use fsw_core::career::{self, pages, Career, Seat};
use fsw_core::date::Date;
use fsw_core::model::{BankLoan, World};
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
fn season_end_rollover_counts_prizes_and_sponsor_bonuses_for_ffp_and_tax() {
    let (pack, mut world, mut c) = setup(401, 2, Seat::club(true, false));
    let club = c.club_id;
    let year = c.season.year;
    commercial::daily(&world, &mut c, &pack);

    // Clear fixtures so we can advance straight across rollover deterministically,
    // and ensure a large Survival bonus is guaranteed to fire at season end.
    c.season.fixtures.clear();
    let comp = world.club(club).unwrap().competition_id;
    let bonus_amount = 6_000_000;
    let sponsor_id = c.commercial.sponsors.iter().find(|s| !s.deleted).unwrap().id;
    c.commercial.deals.push(SponsorDeal {
        id: 99_999,
        slot: Slot::OfficialPartner,
        sponsor_id,
        annual: 520_000,
        starts: Date::new(year, 7, 1),
        ends: Date::new(year + 1, 6, 30),
        bonuses: vec![Bonus { kind: BonusKind::Survival, amount: bonus_amount }],
        bonus_paid: 0,
    });

    // Give the club a clean operating ledger with revenue = £10m, wages = £12m.
    // Without league prize + £6m sponsor bonus, revenue would be £10m (wages 120% -> FFP breach,
    // profit = -£2m -> £0 tax). With prize + £6m bonus, revenue >= £16m (wages <= 75%),
    // and profit >= £4m so 25% corporation tax MUST be charged on the prize + bonus profit!
    {
        let cs = c.clubs.get_mut(&club).unwrap();
        cs.ledger = Default::default();
        cs.ledger.gate = 10_000_000;
        cs.ledger.player_wages = 12_000_000;
    }
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 5_000_000;

    // Position the date one day before rollover so a single day triggers the full rollover spine.
    c.date = c.season.rollover.add_days(-1);
    let league_size = c.season.leagues[&comp].len() as i64;
    let prize_pot = fsw_core::career::economy::prize_pot(&world, comp);
    assert!(prize_pot > 0 && league_size > 0);

    // Advance across rollover.
    let stop = career::advance(&mut world, &mut c, &pack);
    assert!(matches!(stop, career::Stop::SeasonEnd { year: y } if y == year), "expected SeasonEnd for {year}, got {stop:?}");

    let rec = c.history.last().expect("SeasonRecord recorded");
    assert!(rec.ledger.prize > 0, "league prize must be recorded on closed season ledger");
    assert!(rec.ledger.sponsorship >= bonus_amount, "sponsor bonus must be recorded on closed season ledger");

    // Verify FFP rolling history captured the full revenue INCLUDING prize and sponsor bonus.
    let rolling = c.extra.fairplay.rolling.get(&club).and_then(|v| v.last()).expect("rolling PSR entry recorded");
    let expected_rev = fairplay::revenue(&rec.ledger);
    assert_eq!(
        rolling.revenue, expected_rev,
        "FFP must evaluate closing-season revenue after league prizes and sponsor bonuses"
    );

    // Verify corporation tax was levied on the profit created by prize + sponsor bonus.
    let pre_tax_profit = rec.ledger.income() - rec.ledger.owner_funding - (rec.ledger.expenses() - rec.ledger.tax);
    assert!(pre_tax_profit > 0, "club should be profitable once prizes and bonuses are counted");
    let expected_tax = ((pre_tax_profit as f64 * finance::CORPORATION_TAX()) as i64) / 1000 * 1000;
    assert_eq!(
        rec.ledger.tax, expected_tax,
        "corporation tax must include league prizes and commercial season bonuses"
    );
}

#[test]
fn promoted_club_is_judged_by_closing_division_ffp_rules_not_new_division() {
    let (pack, mut world, mut c) = setup(402, 3, Seat::club(true, false));
    let club = c.club_id;
    let comp = world.club(club).unwrap().competition_id;
    let year = c.season.year;

    // Tier 3 default wage limit is 85%; tier 2 default wage limit is 70%.
    assert_eq!(fairplay::wage_limit(&world, club), 85);

    // Force `club` to finish 1st in tier 3 so it gets promoted to tier 2 at rollover.
    // Put a single played win for `club` so it tops the table.
    let opponent = c.season.leagues[&comp].iter().copied().find(|&id| id != club).unwrap();
    c.season.fixtures.clear();
    c.season.fixtures.push(fsw_core::career::Fixture {
        id: 1,
        competition_id: comp,
        kind: fsw_core::career::FixtureKind::League,
        round: 1,
        round_name: "Round 1".into(),
        date: Date::new(year, 8, 10),
        home: club,
        away: opponent,
        neutral: false,
        knockout: false,
        result: Some(fsw_core::career::FixtureResult {
            home_goals: 5,
            away_goals: 0,
            extra_time: false,
            penalties: None,
            goals: Vec::new(),
            attendance: 10_000,
            away_attendance: 0,
            stats: None,
            players: Vec::new(),
            events: Vec::new(),
            formations: None,
        }),
        leg: 0,
        venue: None,
        kickoff: 900,
        televised: false,
    });

    // Give the club wages at ~78% of revenue (passes tier 3's 85% limit, would fail tier 2's 70% limit).
    let expected_prize = {
        let n = c.season.leagues[&comp].len() as i64;
        let weights: i64 = (1..=n).sum();
        fsw_core::career::economy::prize_pot(&world, comp) * n / weights.max(1)
    };
    let target_rev = 10_000_000i64;
    let gate = (target_rev - expected_prize).max(1_000_000);
    let total_rev = gate + expected_prize;
    let wages = total_rev * 78 / 100; // 78%: <= 85% (tier 3) and > 70% (tier 2)
    {
        let cs = c.clubs.get_mut(&club).unwrap();
        cs.ledger = Default::default();
        cs.ledger.gate = gate;
        cs.ledger.player_wages = wages;
    }
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 1_000_000;
    c.commercial.deals.clear();

    c.date = c.season.rollover.add_days(-1);
    let stop = career::advance(&mut world, &mut c, &pack);
    assert!(matches!(stop, career::Stop::SeasonEnd { .. }));

    // Confirm the club actually got promoted to tier 2.
    assert_eq!(world.club(club).unwrap().tier, 2, "club should have been promoted to tier 2");

    // Confirm FFP judged the club under tier 3's 85% rule (no breach!).
    let verdict = c.extra.fairplay.history.last().expect("FFP verdict recorded");
    assert_eq!(verdict.club, club);
    assert!(verdict.wage_pct > 70 && verdict.wage_pct <= 85, "wage_pct was {}%", verdict.wage_pct);
    assert!(!verdict.breach, "promoted club at {}% wages must pass closing tier 3 (85% limit), not fail new tier 2 (70%)", verdict.wage_pct);
}

#[test]
fn naming_rights_and_affiliate_renewals_book_into_new_season_ledger_after_reset() {
    let (pack, mut world, mut c) = setup(403, 1, Seat::club(true, false));
    let club = c.club_id;
    let ai_club = world.clubs.iter().find(|x| x.id != club && x.tier == 1 && !world.is_reserve_club(x.id)).unwrap().id;
    let affiliate_club = world
        .clubs
        .iter()
        .find(|x| x.id != club && x.nation == world.club(club).unwrap().nation && x.tier == 2 && !world.is_reserve_club(x.id))
        .unwrap()
        .id;

    // Ensure enough balance for affiliate fees.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 20_000_000;

    // Sign 3-year user naming rights, 3-year AI naming rights, and a lower-league affiliate in season 1.
    clubhouse::sell_naming(&mut world, &mut c, 3).expect("user naming rights");
    let user_naming_yearly = c.extra.clubhouse.naming.as_ref().unwrap().yearly;
    let ai_naming = clubhouse::sell_ai_naming(&mut world, &mut c, ai_club, 3).expect("AI naming rights");

    let aff_commercial_before = c.clubs[&affiliate_club].ledger.commercial;
    clubhouse::link(&mut world, &mut c, affiliate_club).expect("link affiliate");
    let aff_yearly = c.extra.clubhouse.affiliates[0].yearly;
    assert_eq!(
        c.clubs[&affiliate_club].ledger.commercial - aff_commercial_before,
        aff_yearly,
        "year-1 affiliate fee must credit the receiving club's ledger"
    );

    // Clear fixtures and roll over into season 2.
    c.season.fixtures.clear();
    c.date = c.season.rollover.add_days(-1);
    let stop = career::advance(&mut world, &mut c, &pack);
    assert!(matches!(stop, career::Stop::SeasonEnd { .. }));

    // Season 1 closed ledger must have year-1 naming rights only (not double-counted with year-2).
    let rec = c.history.last().expect("SeasonRecord");
    assert!(
        rec.ledger.sponsorship < user_naming_yearly * 2,
        "year-2 naming installment must NOT be booked into closing season 1 ledger"
    );

    // Season 2 fresh ledger must contain year-2 naming installments and affiliate renewal on BOTH clubs!
    assert_eq!(
        c.clubs[&club].ledger.sponsorship, user_naming_yearly,
        "user year-2 naming installment must land in the NEW season's ledger"
    );
    assert_eq!(
        c.clubs[&ai_club].ledger.sponsorship, ai_naming.yearly,
        "AI year-2 naming installment must land in the NEW season's ledger"
    );
    assert_eq!(
        c.clubs[&club].ledger.fees_and_bonuses, aff_yearly,
        "affiliate renewal fee must be booked to user club's new-season ledger"
    );
    assert_eq!(
        c.clubs[&affiliate_club].ledger.commercial, aff_yearly,
        "affiliate renewal income must be booked to affiliate club's new-season ledger"
    );
}

#[test]
fn loan_principal_repayment_is_excluded_from_operating_expenses_ffp_and_tax() {
    let (pack, mut world, mut c) = setup(404, 1, Seat::club(true, false));
    let club = c.club_id;

    // Start with clean ledger and £30m operating profit + £20m cash + £5m other debt.
    {
        let cl = world.clubs.iter_mut().find(|x| x.id == club).unwrap();
        cl.finances.balance = 20_000_000;
        cl.finances.debt = 5_000_000;
        cl.finances.loans.clear();
    }
    {
        let cs = c.clubs.get_mut(&club).unwrap();
        cs.ledger = Default::default();
        cs.ledger.gate = 30_000_000;
    }

    // 1) Borrow £10m and immediately pay it off early (2% fee = £200k).
    let offers = finance::offers(&world, &c, club);
    assert!(!offers.is_empty(), "club should receive bank loan offers");
    let (lender, most, _) = offers[0];
    let borrow_amt = most.min(10_000_000);
    assert!(borrow_amt >= 1_000_000);
    pages::run(&mut world, &mut c, &pack, "finances", "borrow", &json!({"lender": lender, "amount": borrow_amt, "years": 5})).unwrap();
    let expected_fee = (borrow_amt as f64 * finance::EARLY_FEE() / 100.0).round() as i64;
    pages::run(&mut world, &mut c, &pack, "finances", "repay", &json!({"loan": 0})).unwrap();

    // 2) Pay down £5m of other debt.
    pages::run(&mut world, &mut c, &pack, "finances", "pay_debt", &json!({"amount": 5_000_000})).unwrap();

    let l = &c.clubs[&club].ledger;
    assert_eq!(l.loans, expected_fee, "only the early repayment fee is an operating finance cost");
    assert_eq!(l.loan_principal, borrow_amt + 5_000_000, "all principal repayments go to loan_principal");
    assert_eq!(l.expenses(), expected_fee, "Ledger::expenses must exclude principal repayments");
    assert_eq!(
        fairplay::net_loss(l),
        expected_fee - 30_000_000,
        "FFP net_loss must not penalize loan/debt principal repayments"
    );

    // 3) Run corporation tax: taxable profit must be £30m - fee (NOT reduced by £10m + £5m principal!).
    finance::corporation_tax(&mut world, &mut c);
    let expected_tax = (((30_000_000 - expected_fee) as f64 * finance::CORPORATION_TAX()) as i64) / 1000 * 1000;
    assert_eq!(
        c.clubs[&club].ledger.tax, expected_tax,
        "borrowing and paying off principal must not shelter profits from corporation tax"
    );
}

#[test]
fn day_one_monthly_runs_repay_loans_then_owners_back_clubs_then_overdraft_interest() {
    let (pack, mut world, mut c) = setup(405, 1, Seat::club(true, false));
    let user = c.club_id;
    let ai_club = world.clubs.iter().find(|x| x.id != user && !world.is_reserve_club(x.id)).unwrap().id;
    let owner_id = world.club(ai_club).unwrap().owner_id;

    // Make the AI club's owner wealthy and 100% willing to cover overdrafts.
    {
        let o = world.owners.iter_mut().find(|o| o.id == owner_id).unwrap();
        o.wealth = 500_000_000;
        o.willingness_to_invest = 100;
    }
    // Give the AI club £50k cash and a loan whose £200k repayment on day 1 pushes balance to -£150k.
    // With correct ordering (repay_loans -> owners_back_clubs -> finance::monthly):
    // - repay_loans drops balance to -£150k (interest -> ledger.loans, principal -> ledger.loan_principal),
    // - owners_back_clubs immediately injects £150k on the same day 1 -> balance = £0,
    // - finance::monthly sees balance == 0 -> charges £0 overdraft interest!
    {
        let cl = world.clubs.iter_mut().find(|x| x.id == ai_club).unwrap();
        cl.finances.balance = 50_000;
        cl.finances.loans = vec![BankLoan {
            lender: "Test Bank".into(),
            borrowed: 10_000_000,
            remaining: 10_000_000,
            interest_pct: 6.0, // £50,000/month interest
            monthly_repayment: 200_000,
            taken: c.date,
            ends: c.date.add_days(365 * 5),
        }];
    }
    c.clubs.get_mut(&ai_club).unwrap().ledger = Default::default();
    c.season.fixtures.clear();

    // Pick a 1st of the month that is NOT a Monday (avoid weekly_finances noise on that exact day).
    // 2026-10-01 is a Thursday (weekday 3).
    c.date = Date::new(2026, 10, 1);
    let _ = career::advance_day(&mut world, &mut c, &pack);

    let cl = world.club(ai_club).unwrap();
    let l = &c.clubs[&ai_club].ledger;
    assert_eq!(l.loans, 50_000, "loan interest should be £50k with £0 overdraft interest");
    assert_eq!(l.loan_principal, 150_000, "loan principal repayment should be £150k");
    assert!(
        l.owner_funding >= 150_000,
        "benefactor owner should cover the post-loan (and day-1 upkeep) overdraft on the same day 1 (got {})",
        l.owner_funding
    );
    assert!(cl.finances.balance >= -999 && cl.finances.balance <= 0, "overdraft cleared before overdraft interest ran (balance {})", cl.finances.balance);
    assert_eq!(cl.finances.loans[0].remaining, 9_850_000);
}

#[test]
fn malformed_database_loan_with_repayment_below_interest_still_amortizes_and_terminates() {
    let (pack, mut world, mut c) = setup(406, 1, Seat::club(true, false));
    let club = c.club_id;
    c.season.fixtures.clear();

    // Attach two malformed loans:
    // 1) monthly_repayment (20k) < monthly interest (50k)
    // 2) monthly_repayment == 0 on a zero-interest loan
    {
        let cl = world.clubs.iter_mut().find(|x| x.id == club).unwrap();
        cl.finances.balance = 50_000_000;
        cl.finances.loans = vec![
            BankLoan {
                lender: "Underpaying DB Loan".into(),
                borrowed: 10_000_000,
                remaining: 10_000_000,
                interest_pct: 6.0, // £50,000/month interest
                monthly_repayment: 20_000,
                taken: Date::new(2025, 1, 1),
                ends: Date::new(2030, 1, 1),
            },
            BankLoan {
                lender: "Zero-Payment DB Loan".into(),
                borrowed: 120_000,
                remaining: 120_000,
                interest_pct: 0.0,
                monthly_repayment: 0,
                taken: Date::new(2025, 1, 1),
                ends: Date::new(2027, 1, 1),
            },
        ];
    }
    c.clubs.get_mut(&club).unwrap().ledger = Default::default();

    // Step across exactly the 1st of the month (Thursday 2026-10-01).
    c.date = Date::new(2026, 10, 1);
    let _ = career::advance_day(&mut world, &mut c, &pack);

    let cl = world.club(club).unwrap();
    assert_eq!(cl.finances.loans.len(), 2);
    assert!(
        cl.finances.loans[0].remaining < 10_000_000,
        "underpaying DB loan must strictly decrease (was 10_000_000, now {})",
        cl.finances.loans[0].remaining
    );
    assert!(
        cl.finances.loans[1].remaining < 120_000,
        "zero-payment DB loan must strictly decrease (was 120_000, now {})",
        cl.finances.loans[1].remaining
    );
    let l = &c.clubs[&club].ledger;
    assert_eq!(l.loans, 50_000, "only interest goes to ledger.loans");
    assert_eq!(
        l.loan_principal,
        (10_000_000 - cl.finances.loans[0].remaining) + (120_000 - cl.finances.loans[1].remaining),
        "all retired principal goes to ledger.loan_principal"
    );

    // Repeated 1st-of-month ticks eventually retire the zero-payment loan completely.
    for m in 1..=24 {
        let year = 2026 + (9 + m) / 12;
        let month = ((9 + m) % 12) + 1;
        c.date = Date::new(year, month as u8, 1);
        let _ = career::advance_day(&mut world, &mut c, &pack);
    }
    let cl = world.club(club).unwrap();
    assert!(
        !cl.finances.loans.iter().any(|ln| ln.lender == "Zero-Payment DB Loan"),
        "zero-payment malformed loan must terminate and be removed"
    );
}
