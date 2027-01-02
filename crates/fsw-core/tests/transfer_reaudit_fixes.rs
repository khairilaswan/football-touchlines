//! Regression tests for the transfer & contract re-audit fixes.

use fsw_core::career::duties::squad::BuyBack;
use fsw_core::career::duties::{self, Change, Duty, Holder, Mode};
use fsw_core::career::extra::{clubhouse, deals, loans, registration};
use fsw_core::career::market::{self, Deal, DealKind, Offer, Stage};
use fsw_core::career::roles::footballer::{self, BossAsk};
use fsw_core::career::roles::PersonSeat;
use fsw_core::career::{self, bteams, Career, Fixture, FixtureKind, FixtureResult, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Affiliation, AffiliationKind, Id, Loan, LoanClauses, SquadRole, World};
use fsw_core::talk::negotiate;
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world
        .clubs
        .iter()
        .filter(|c| c.tier == tier && !world.is_reserve_club(c.id))
        .max_by_key(|c| c.reputation)
        .unwrap()
        .id;
    let career = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (pack, world, career)
}

fn make_deal(
    id: u32,
    player_id: Id,
    player_name: String,
    from: Option<Id>,
    to: Id,
    kind: DealKind,
    stage: Stage,
    offer: Offer,
    date: Date,
) -> Deal {
    Deal {
        id,
        player_id,
        player_name,
        from,
        to,
        kind,
        offer,
        counter: None,
        demand: None,
        terms: None,
        agent_fee: 0,
        stage,
        rounds: 0,
        terms_rounds: 0,
        created: date,
        updated: date,
        completes: None,
        note: String::new(),
        ai_next: None,
        bonuses: None,
        stalls: 0,
        preagreed: false,
    }
}

fn make_played_fixture(id: u32, competition_id: Id, date: Date, home: Id, away: Id) -> Fixture {
    Fixture {
        id,
        competition_id,
        kind: FixtureKind::League,
        round: 1,
        round_name: "Matchday".into(),
        date,
        home,
        away,
        neutral: false,
        knockout: false,
        result: Some(FixtureResult {
            home_goals: 1,
            away_goals: 0,
            extra_time: false,
            penalties: None,
            goals: vec![],
            attendance: 15_000,
            away_attendance: 1_500,
            stats: None,
            players: vec![],
            events: vec![],
            formations: None,
        }),
        leg: 0,
        venue: None,
        kickoff: 900,
        televised: false,
    }
}

#[test]
fn delegated_buy_back_survives_completion_and_binding_bid_is_never_rejected_by_staff() {
    let (pack, mut world, mut c) = setup(801, 1);
    let me = c.club_id;
    let buyer = world
        .clubs
        .iter()
        .find(|x| x.id != me && x.tier == 1 && !world.is_reserve_club(x.id))
        .unwrap()
        .id;

    // Open summer window.
    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);

    // Give buyer generous funds & wage room.
    if let Some(bc) = world.clubs.iter_mut().find(|x| x.id == buyer) {
        bc.finances.balance = 500_000_000;
        bc.finances.transfer_budget = 250_000_000;
        bc.finances.wage_budget_weekly += 2_000_000;
    }

    // Delegate IncomingBids in Quiet (autonomous) mode with buy-back clause rules active.
    let staff = duties::candidates(&world, &c, Duty::IncomingBids)
        .into_iter()
        .find(|h| *h != Holder::Me)
        .expect("a staff holder for IncomingBids");
    duties::apply(&mut world, &mut c, Change::Assign { duty: Duty::IncomingBids, holder: staff }).unwrap();
    duties::apply(&mut world, &mut c, Change::Mode { duty: Duty::IncomingBids, mode: Mode::Quiet }).unwrap();
    c.duties.rules.protect_key_players = false;
    c.duties.rules.bid_accept = 80;
    c.duties.rules.bid_reject = 50;
    c.duties.rules.buy_back_age = 30;
    c.duties.rules.buy_back_pct = 150;

    // Pick a young senior player at `me` (non-binding bid above asking).
    let pid = world
        .squad(me)
        .find(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.contract.is_some())
        .unwrap()
        .id;
    {
        let p = world.players.iter_mut().find(|x| x.id == pid).unwrap();
        p.person.birth_date = Date::new(c.season.year - 20, 4, 1);
        p.person.nationality = "ENG".into();
        p.record.trained_in = Some("ENG".into());
        if let Some(k) = p.contract.as_mut() {
            k.release_clause = None;
            k.terms.clauses.live_release = None;
        }
    }
    let asking = market::asking_price(&world, &c, world.player(pid).unwrap()).max(1_000_000);
    let fee = asking * 120 / 100;
    let deal_id = 90_001;
    c.market.deals.push(make_deal(
        deal_id,
        pid,
        world.player(pid).unwrap().person.full_name(),
        Some(me),
        buyer,
        DealKind::Permanent,
        Stage::AwaitingUser,
        Offer::fee(fee),
        c.date,
    ));

    // Advance days so staff accepts the bid (setting d.offer.buy_back_fee) and buyer completes the move.
    for _ in 0..8 {
        career::advance_day(&mut world, &mut c, &pack);
        if world.player(pid).is_some_and(|p| p.club_id == Some(buyer)) {
            break;
        }
    }

    assert_eq!(world.player(pid).unwrap().club_id, Some(buyer), "delegated incoming sale should complete");
    let bb = c
        .duties
        .buy_backs
        .iter()
        .find(|b| b.player_id == pid && b.club_id == buyer)
        .expect("career.duties.buy_backs must retain the delegated buy-back after completion");
    assert!(bb.price > fee, "150% buy-back price ({}) should exceed sale fee ({fee})", bb.price);
    assert_eq!(
        market::binding_fee(&world, &c, world.player(pid).unwrap(), me),
        Some(bb.price),
        "binding_fee must expose the user club's retained buy-back clause"
    );

    // Part 2: Binding release-clause bid must expose DealView.binding == true and be accepted even
    // when protect_key_players = true and bid_reject is huge, with NO extra sell-on/buy-back clauses tacked on.
    c.duties.rules.protect_key_players = true;
    c.duties.rules.bid_reject = 250;
    c.duties.rules.sell_on_pct = 25;
    let star = world
        .squad(me)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.contract.is_some())
        .max_by_key(|p| p.ability)
        .unwrap()
        .id;
    let clause_fee = 5_000_000i64;
    if let Some(k) = world.players.iter_mut().find(|x| x.id == star).and_then(|p| p.contract.as_mut()) {
        k.release_clause = Some(clause_fee);
    }
    let bind_deal_id = 90_002;
    c.market.deals.push(make_deal(
        bind_deal_id,
        star,
        world.player(star).unwrap().person.full_name(),
        Some(me),
        buyer,
        DealKind::Permanent,
        Stage::AwaitingUser,
        Offer::fee(clause_fee),
        c.date,
    ));

    let mv = market::view(&world, &c);
    let dv = mv.deals.iter().find(|d| d.deal.id == bind_deal_id).expect("binding deal in MarketView");
    assert!(dv.binding, "MarketView must mark release-clause-meeting AwaitingUser bid as binding");

    // Advance one day: staff must accept the binding bid instead of proposing Reject or adding clauses.
    career::advance_day(&mut world, &mut c, &pack);
    let bd = c.market.deals.iter().find(|d| d.id == bind_deal_id).unwrap();
    assert_ne!(bd.stage, Stage::AwaitingUser, "binding bid should be answered immediately");
    assert_ne!(bd.stage, Stage::Collapsed, "staff must not reject a binding bid");
    assert_eq!(bd.offer.sell_on_pct, 0, "staff must not tack sell-on onto a binding release-clause bid");
    assert_eq!(bd.offer.buy_back_fee, None, "staff must not tack buy-back onto a binding release-clause bid");
    assert!(
        !c.duties.proposals.iter().any(|p| matches!(p.action, duties::Action::AnswerBid { deal_id, .. } if deal_id == bind_deal_id)),
        "binding bid must not create a Reject proposal under protect_key_players"
    );
}

#[test]
fn resale_clauses_cleared_on_release_and_free_transfer() {
    let (_pack, mut world, mut c) = setup(802, 2);
    let me = c.club_id;
    let other = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);

    if let Some(mc) = world.clubs.iter_mut().find(|x| x.id == me) {
        mc.finances.balance = 50_000_000;
        mc.finances.transfer_budget = 20_000_000;
        mc.finances.wage_budget_weekly += 500_000;
    }

    // Player A: released by mutual consent -> sell_on, buy_back, buy_back_until, duties.buy_backs cleared.
    let pid_a = world.squad(me).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    c.market.sell_on.insert(pid_a, (other, 20));
    c.market.buy_back.insert(pid_a, (other, 2_000_000));
    c.market.buy_back_until.insert(pid_a, c.date.add_days(365));
    c.duties.buy_backs.push(BuyBack {
        player_id: pid_a,
        name: "A".into(),
        club_id: me,
        price: 2_000_000,
        until: c.date.add_days(365),
    });

    market::release(&mut world, &mut c, pid_a).unwrap();
    assert!(!c.market.sell_on.contains_key(&pid_a));
    assert!(!c.market.buy_back.contains_key(&pid_a));
    assert!(!c.market.buy_back_until.contains_key(&pid_a));
    assert!(!c.duties.buy_backs.iter().any(|b| b.player_id == pid_a));

    // Player B: free agent signed via DealKind::Free -> stale resale clauses cleared on completion.
    let pid_b = world.squad(other).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    {
        let p = world.players.iter_mut().find(|x| x.id == pid_b).unwrap();
        p.club_id = None;
        p.contract = None;
        p.person.nationality = "ENG".into();
        p.record.trained_in = Some("ENG".into());
    }
    c.market.sell_on.insert(pid_b, (other, 15));
    c.market.buy_back.insert(pid_b, (other, 1_500_000));
    c.market.buy_back_until.insert(pid_b, c.date.add_days(365));
    c.duties.buy_backs.push(BuyBack {
        player_id: pid_b,
        name: "B".into(),
        club_id: other,
        price: 1_500_000,
        until: c.date.add_days(365),
    });

    let deal_id = market::make_offer(&mut world, &mut c, pid_b, false, Offer::fee(0)).unwrap();
    let d = c.market.deals.iter().find(|x| x.id == deal_id).unwrap().clone();
    assert_eq!(d.kind, DealKind::Free);
    let terms = market::demand(&world, &c, me, world.player(pid_b).unwrap(), DealKind::Free);
    market::sign_personal_terms(&mut world, &mut c, deal_id, terms).unwrap();
    assert_eq!(world.player(pid_b).unwrap().club_id, Some(me));
    assert!(!c.market.sell_on.contains_key(&pid_b), "Free signing must clear stale sell_on");
    assert!(!c.market.buy_back.contains_key(&pid_b), "Free signing must clear stale buy_back");
    assert!(!c.market.buy_back_until.contains_key(&pid_b), "Free signing must clear stale buy_back_until");
    assert!(!c.duties.buy_backs.iter().any(|b| b.player_id == pid_b), "Free signing must clear stale duties.buy_backs");
}

#[test]
fn first_option_prevents_premature_rival_closure_and_blocks_loaned_player() {
    let (_pack, mut world, mut c) = setup(803, 1);
    let me = c.club_id;
    let feeder = world
        .clubs
        .iter()
        .find(|x| x.id != me && x.tier == 3 && !world.is_reserve_club(x.id))
        .unwrap()
        .id;
    let rival = world
        .clubs
        .iter()
        .find(|x| x.id != me && x.id != feeder && x.tier == 1 && !world.is_reserve_club(x.id))
        .unwrap()
        .id;

    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);

    for cid in [me, rival] {
        if let Some(cl) = world.clubs.iter_mut().find(|x| x.id == cid) {
            cl.finances.balance = 200_000_000;
            cl.finances.transfer_budget = 100_000_000;
            cl.finances.wage_budget_weekly += 1_000_000;
        }
    }

    // Wire `feeder` as user's domestic feeder with first option.
    c.extra.clubhouse.affiliates.push(clubhouse::Affiliate {
        club: feeder,
        since: c.date,
        yearly: 50_000,
        clauses: clubhouse::AffiliateClauses::default(),
        friendly_year: 0,
    });
    assert!(clubhouse::has_first_option_on(&c, me, feeder));

    let pid = world
        .squad(feeder)
        .find(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.contract.is_some())
        .unwrap()
        .id;
    {
        let p = world.players.iter_mut().find(|x| x.id == pid).unwrap();
        p.person.nationality = "ENG".into();
        p.record.trained_in = Some("ENG".into());
    }
    let asking = market::asking_price_for(&world, &c, world.player(pid).unwrap(), rival).max(500_000);
    let rival_deal_id = 91_001;
    let mut rd_in = make_deal(
        rival_deal_id,
        pid,
        world.player(pid).unwrap().person.full_name(),
        Some(feeder),
        rival,
        DealKind::Permanent,
        Stage::ClubTalks,
        Offer::fee(asking * 2),
        c.date,
    );
    rd_in.ai_next = Some(c.date);
    c.market.deals.push(rd_in);

    // Run market::daily so rival's bid is accepted by feeder and triggers first option.
    market::daily(&mut world, &mut c);
    let fo = c
        .extra
        .clubhouse
        .first_options
        .iter()
        .find(|f| f.player_id == pid && f.seller == feeder)
        .expect("first option notice must trigger on feeder acceptance")
        .clone();
    let rd = c.market.deals.iter().find(|d| d.id == rival_deal_id).unwrap();
    assert!(
        rd.ai_next.is_some_and(|next| next > fo.expires),
        "rival deal ai_next ({:?}) must be strictly after first-option expires ({})",
        rd.ai_next,
        fo.expires
    );

    // Loaned-out player cannot have first option exercised.
    if let Some(p) = world.players.iter_mut().find(|x| x.id == pid) {
        p.loan = Some(Loan {
            parent_id: feeder,
            until: Date::new(c.season.year + 1, 6, 30),
            wage_pct: 50,
            option_to_buy: None,
            clauses: LoanClauses::default(),
        });
    }
    assert!(
        market::exercise_first_option(&mut world, &mut c, pid).is_err(),
        "exercise_first_option must reject a player currently on loan"
    );
    assert!(
        !c.extra.clubhouse.first_options.iter().any(|f| f.player_id == pid),
        "stale first-option notice should be cleaned up when player is on loan"
    );
    world.players.iter_mut().find(|x| x.id == pid).unwrap().loan = None;
    c.extra.clubhouse.first_options.push(fo.clone());

    // Advance to expiry and exercise first option: rival ai_next must be delayed so user can negotiate.
    c.date = fo.expires;
    world.meta.current_date = Some(c.date);
    market::exercise_first_option(&mut world, &mut c, pid).unwrap();
    let rd_after = c.market.deals.iter().find(|d| d.id == rival_deal_id).unwrap();
    assert!(
        rd_after.ai_next.is_some_and(|next| next >= c.date.add_days(5)),
        "exercising first option must delay rival deal ai_next ({:?}) by at least 5 days",
        rd_after.ai_next
    );
}

#[test]
fn mandatory_buy_blocks_recall_and_january_loan_uses_spell_stats() {
    let (_pack, mut world, mut c) = setup(804, 1);
    let me = c.club_id;
    let borrower = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    c.date = Date::new(c.season.year + 1, 1, 15);
    world.meta.current_date = Some(c.date);

    let pids: Vec<Id> = world
        .squad(me)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none())
        .take(2)
        .map(|p| p.id)
        .collect();
    let p_oblig = pids[0];
    let p_jan = pids[1];

    // 1) Mandatory-buy loan: started_in must leave recall_from = None, recall() fails, page shows Obligation.
    {
        let p = world.players.iter_mut().find(|x| x.id == p_oblig).unwrap();
        p.club_id = Some(borrower);
        p.loan = Some(Loan {
            parent_id: me,
            until: Date::new(c.season.year + 1, 6, 30),
            wage_pct: 50,
            option_to_buy: None,
            clauses: LoanClauses { mandatory_buy: Some(1_000_000), ..Default::default() },
        });
    }
    loans::started_in(&mut world, &c, p_oblig, c.date);
    let oblig_clauses = &world.player(p_oblig).unwrap().loan.as_ref().unwrap().clauses;
    assert!(oblig_clauses.recall_from.is_none(), "mandatory-buy loan must not set recall_from");
    assert!(loans::recall(&mut world, &mut c, p_oblig).is_err(), "cannot recall a loan with obligation to buy");
    let pg = loans::page(&world, &c);
    let page_json = serde_json::to_string(&pg).unwrap();
    assert!(page_json.contains("Obligation"), "loans page must label mandatory-buy loan as Obligation");

    // 2) January loan spell_stats: player already played 12 games for parent before Jan 15,
    // borrower already played 22 league fixtures before Jan 15.
    let comp = world.competitions.iter().find(|k| k.club_ids.contains(&borrower)).unwrap().id;
    let opp = world.clubs.iter().find(|x| x.id != borrower && x.id != me && x.tier == 2).unwrap().id;
    c.season.fixtures.clear();
    for i in 0..22u32 {
        c.season.fixtures.push(make_played_fixture(
            50_000 + i,
            comp,
            Date::new(c.season.year, 8, 10).add_days(i64::from(i) * 5),
            borrower,
            opp,
        ));
    }
    c.players.entry(p_jan).or_default().apps = 12;
    {
        let p = world.players.iter_mut().find(|x| x.id == p_jan).unwrap();
        p.club_id = Some(borrower);
        p.loan = Some(Loan {
            parent_id: me,
            until: Date::new(c.season.year + 1, 6, 30),
            wage_pct: 50,
            option_to_buy: None,
            clauses: LoanClauses::default(),
        });
    }
    loans::started_in(&mut world, &c, p_jan, c.date);
    {
        let cl = &world.player(p_jan).unwrap().loan.as_ref().unwrap().clauses;
        assert_eq!(cl.start_apps, Some(12));
        assert_eq!(cl.start_club_games, Some(22));
    }

    // Borrower plays 10 more league games while p_jan stays at 12 total apps (0/10 on loan, though 12/32 = 37.5% season-wide).
    for i in 0..10u32 {
        c.season.fixtures.push(make_played_fixture(
            60_000 + i,
            comp,
            c.date.add_days(1 + i64::from(i)),
            borrower,
            opp,
        ));
    }
    // Recall is allowed immediately in January because the playing-time promise (30%) is broken (0/10 = 0%).
    let msg = loans::recall(&mut world, &mut c, p_jan).expect("spell_stats 0/10 must allow early recall for broken playing-time promise");
    assert!(msg.contains("back") || msg.contains("recalled"), "unexpected recall message: {msg}");
    assert_eq!(world.player(p_jan).unwrap().club_id, Some(me));
}

#[test]
fn footballer_new_contract_enforces_guards_and_debits_finances() {
    let pack = Pack::england();
    let mut world = generate(&pack, 805);
    let club = world
        .clubs
        .iter()
        .filter(|c| c.tier == 1 && !world.is_reserve_club(c.id))
        .max_by_key(|c| c.reputation)
        .unwrap()
        .id;
    let other = world.clubs.iter().find(|x| x.id != club && x.tier == 1).unwrap().id;
    let pid = world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.contract.is_some())
        .max_by_key(|p| p.ability)
        .unwrap()
        .id;

    let mut c = career::new_career(&mut world, club, Seat::person(PersonSeat::Footballer { id: pid })).unwrap();
    c.date = Date::new(c.season.year, 8, 1);
    world.meta.current_date = Some(c.date);
    c.role.footballer.standing = 85.0;

    // Make sure contract expires next summer (years_left == 1) and no recent start date.
    if let Some(k) = world.players.iter_mut().find(|x| x.id == pid).and_then(|p| p.contract.as_mut()) {
        k.expires = Date::new(c.season.year + 1, 6, 30);
        k.terms.started = None;
        k.terms.loyalty_bonus = 200_000;
        k.terms.clauses.live_release = Some(10_000_000);
        k.terms.clauses.live_release_until = Some(c.date.add_days(30));
    }

    // 1) Refused while on loan.
    world.players.iter_mut().find(|x| x.id == pid).unwrap().loan = Some(Loan {
        parent_id: other,
        until: Date::new(c.season.year + 1, 6, 30),
        wage_pct: 50,
        option_to_buy: None,
        clauses: LoanClauses::default(),
    });
    let r_loan = footballer::ask_boss(&mut world, &mut c, pid, BossAsk::NewContract).unwrap();
    assert!(r_loan.contains("on loan"), "loaned footballer must be refused: {r_loan}");
    world.players.iter_mut().find(|x| x.id == pid).unwrap().loan = None;
    c.role.footballer.last_ask = None;

    // 2) Refused when a Bosman pre-contract is already agreed.
    let mut pre = make_deal(
        92_001,
        pid,
        "Star".into(),
        Some(club),
        other,
        DealKind::PreContract,
        Stage::Agreed,
        Offer::fee(0),
        c.date,
    );
    pre.completes = Some(Date::new(c.season.year + 1, 7, 1));
    c.market.deals.push(pre);
    let r_pre = footballer::ask_boss(&mut world, &mut c, pid, BossAsk::NewContract).unwrap();
    assert!(r_pre.contains("pre-contract"), "pre-contract footballer must be refused: {r_pre}");
    c.market.deals.clear();
    c.role.footballer.last_ask = None;

    // 3) Refused when club finances are too tight.
    if let Some(cl) = world.clubs.iter_mut().find(|x| x.id == club) {
        cl.finances.balance = 0;
        cl.finances.transfer_budget = 0;
        cl.finances.wage_budget_weekly = 0;
    }
    let r_tight = footballer::ask_boss(&mut world, &mut c, pid, BossAsk::NewContract).unwrap();
    assert!(r_tight.contains("finances are too tight"), "tight club finances must block NewContract: {r_tight}");
    c.role.footballer.last_ask = None;

    // 4) Succeeds when club can afford it -> debits club balance/ledger/transfer_budget, clears live_release, sets started, blocks 180-day repeat.
    if let Some(cl) = world.clubs.iter_mut().find(|x| x.id == club) {
        cl.finances.balance = 100_000_000;
        cl.finances.transfer_budget = 50_000_000;
        cl.finances.wage_budget_weekly = 5_000_000;
    }
    let bal_before = world.club(club).unwrap().finances.balance;
    let tb_before = world.club(club).unwrap().finances.transfer_budget;
    let bonuses_before = c.clubs[&club].ledger.fees_and_bonuses;

    let r_ok = footballer::ask_boss(&mut world, &mut c, pid, BossAsk::NewContract).unwrap();
    assert!(r_ok.contains("New deal"), "expected renewal approval: {r_ok}");

    let bal_after = world.club(club).unwrap().finances.balance;
    let tb_after = world.club(club).unwrap().finances.transfer_budget;
    let bonuses_after = c.clubs[&club].ledger.fees_and_bonuses;
    assert!(bal_after < bal_before, "renewal must debit club balance");
    assert!(tb_after < tb_before, "renewal must debit club transfer_budget for signing bonus");
    assert!(bonuses_after > bonuses_before, "renewal must record signing bonus / loyalty in ledger.fees_and_bonuses");
    let k = world.player(pid).unwrap().contract.as_ref().unwrap();
    assert_eq!(k.terms.started, Some(c.date), "renewal must stamp terms.started");
    assert!(k.terms.clauses.live_release.is_none(), "renewal must clear stale live_release");

    // 5) Asking again 30 days later (after 14-day boss ask cooldown, within 180-day renewal cooldown) is refused.
    c.date = c.date.add_days(30);
    world.meta.current_date = Some(c.date);
    let r_soon = footballer::ask_boss(&mut world, &mut c, pid, BossAsk::NewContract).unwrap();
    assert!(r_soon.contains("just signed"), "180-day renewal cooldown must block repeat asks: {r_soon}");
}

#[test]
fn affiliate_loan_restores_youth_squad_and_enforces_cross_border_sister_permit() {
    let (_pack, mut world, mut c) = setup(806, 1);
    let me = c.club_id;
    let feeder = world
        .clubs
        .iter()
        .find(|x| x.id != me && x.tier == 3 && !world.is_reserve_club(x.id))
        .unwrap()
        .id;
    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);

    // Wire domestic feeder.
    c.extra.clubhouse.affiliates.push(clubhouse::Affiliate {
        club: feeder,
        since: c.date,
        yearly: 50_000,
        clauses: clubhouse::AffiliateClauses::default(),
        friendly_year: 0,
    });

    // Pick a youth player at `me`.
    let yid = world
        .squad(me)
        .find(|p| p.squad == SquadRole::Youth && p.loan.is_none() && p.contract.is_some())
        .or_else(|| world.squad(me).find(|p| p.loan.is_none() && p.contract.is_some()))
        .unwrap()
        .id;
    {
        let p = world.players.iter_mut().find(|x| x.id == yid).unwrap();
        p.squad = SquadRole::Youth;
        p.person.birth_date = Date::new(c.season.year - 19, 3, 1);
        p.person.nationality = "ENG".into();
        p.record.trained_in = Some("ENG".into());
    }

    // Send to feeder -> promoted to Senior at feeder, original_squad stored as Youth.
    clubhouse::send(&mut world, &mut c, yid, feeder).unwrap();
    let p_sent = world.player(yid).unwrap();
    assert_eq!(p_sent.club_id, Some(feeder));
    assert_eq!(p_sent.squad, SquadRole::Senior);
    assert_eq!(p_sent.loan.as_ref().unwrap().clauses.original_squad, Some(SquadRole::Youth));

    // Recall -> Youth role restored!
    if let Some(l) = world.players.iter_mut().find(|x| x.id == yid).and_then(|p| p.loan.as_mut()) {
        l.clauses.recall_from = Some(c.date);
    }
    loans::recall(&mut world, &mut c, yid).unwrap();
    assert_eq!(world.player(yid).unwrap().club_id, Some(me));
    assert_eq!(world.player(yid).unwrap().squad, SquadRole::Youth, "loans::recall must restore Youth squad role");

    // Send again and let loan expire via market::daily -> Youth role also restored by end_loans!
    clubhouse::send(&mut world, &mut c, yid, feeder).unwrap();
    let end = world.player(yid).unwrap().loan.as_ref().unwrap().until;
    c.date = end.add_days(1);
    world.meta.current_date = Some(c.date);
    market::daily(&mut world, &mut c);
    assert_eq!(world.player(yid).unwrap().club_id, Some(me));
    assert_eq!(world.player(yid).unwrap().squad, SquadRole::Youth, "end_loans must restore Youth squad role");

    // Cross-border sister club must enforce permit_check when sending into a strict nation.
    c.date = Date::new(c.season.year + 1, 7, 15);
    world.meta.current_date = Some(c.date);
    let sister = world
        .clubs
        .iter()
        .find(|x| x.id != me && x.id != feeder && x.tier == 1 && !world.is_reserve_club(x.id))
        .unwrap()
        .id;
    // Make user club a Spanish club and sister an English (strict work-permit) club linked as sisters.
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().nation = "ESP".into();
    world.clubs.iter_mut().find(|x| x.id == sister).unwrap().nation = "ENG".into();
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().record.heritage.affiliations.push(Affiliation {
        club_id: sister,
        kind: AffiliationKind::Sister,
        since: Some(c.season.year),
        terms: "Multi-club sister".into(),
    });

    // Low-ability non-ENG player fails England GBE work permit.
    let foreign = world.squad(me).find(|p| p.loan.is_none() && p.contract.is_some()).unwrap().id;
    {
        let p = world.players.iter_mut().find(|x| x.id == foreign).unwrap();
        p.person.nationality = "JPN".into();
        p.record.trained_in = Some("JPN".into());
        p.ability = 50;
        p.hidden.potential = 55;
        p.reputation.world = 20;
        p.caps = 0;
        p.person.birth_date = Date::new(c.season.year - 20, 5, 1);
    }
    let err = clubhouse::send(&mut world, &mut c, foreign, sister).unwrap_err();
    assert!(
        err.to_lowercase().contains("permit") || err.to_lowercase().contains("points"),
        "cross-border sister-club loan to ENG must enforce work permit check, got: {err}"
    );
}

#[test]
fn bteams_blocks_uncontracted_active_deal_and_recall_at_max_seniors() {
    let (_pack, mut world, mut c) = setup(807, 1);
    let parent = c.club_id;
    let b_team = world.clubs.iter().find(|k| k.tier == 2 && !world.is_reserve_club(k.id)).unwrap().id;
    let other = world.clubs.iter().find(|k| k.id != parent && k.id != b_team && k.tier == 1).unwrap().id;
    let pname = world.club(parent).unwrap().short_name.clone();
    if let Some(bc) = world.clubs.iter_mut().find(|k| k.id == b_team) {
        bc.name = format!("{pname} B");
        bc.short_name = format!("{pname} B");
        bc.record.heritage.affiliations.push(Affiliation {
            club_id: parent,
            kind: AffiliationKind::Parent,
            terms: "Reserve / B-team".into(),
            since: None,
        });
    }
    c.youth.b_teams = bteams::pairs(&world);

    let pids: Vec<Id> = world.squad(parent).filter(|p| p.loan.is_none() && p.contract.is_some()).take(3).map(|p| p.id).collect();
    let p_nocontract = pids[0];
    let p_busy = pids[1];
    let p_ok = pids[2];
    for &pid in &pids {
        let p = world.players.iter_mut().find(|x| x.id == pid).unwrap();
        p.person.birth_date = Date::new(c.season.year - 20, 2, 1);
    }

    // 1) Uncontracted player rejected by bteams::send.
    world.players.iter_mut().find(|x| x.id == p_nocontract).unwrap().contract = None;
    assert!(bteams::send(&mut world, &c, p_nocontract).is_err(), "bteams::send must reject uncontracted player");

    // 2) Player with open transfer deal excluded from candidates and rejected by send.
    c.market.deals.push(make_deal(
        93_001,
        p_busy,
        "Busy".into(),
        Some(parent),
        other,
        DealKind::Permanent,
        Stage::AwaitingUser,
        Offer::fee(1_000_000),
        c.date,
    ));
    assert!(!bteams::candidates(&world, &c, parent).iter().any(|p| p.id == p_busy));
    assert!(bteams::send(&mut world, &c, p_busy).is_err(), "bteams::send must reject player in active transfer talks");

    // 3) Send p_ok down, fill parent to MAX_SENIORS, then verify bteams::recall enforces MAX_SENIORS.
    bteams::send(&mut world, &c, p_ok).unwrap();
    let template = world.squad(parent).next().unwrap().clone();
    let mut next_id = world.players.iter().map(|p| p.id).max().unwrap() + 100;
    while world.squad(parent).filter(|p| p.squad == SquadRole::Senior).count() < market::MAX_SENIORS() {
        let mut q = template.clone();
        q.id = next_id;
        next_id += 1;
        q.club_id = Some(parent);
        q.loan = None;
        q.squad = SquadRole::Senior;
        world.players.push(q);
    }
    let err = bteams::recall(&mut world, &c, p_ok).unwrap_err();
    assert!(err.contains("senior squad is full"), "bteams::recall must enforce MAX_SENIORS, got: {err}");
}

#[test]
fn deadline_day_23h_closes_window_across_all_paths() {
    let (_pack, mut world, mut c) = setup(808, 1);
    let me = c.club_id;
    let seller = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    let feeder = world
        .clubs
        .iter()
        .find(|x| x.id != me && x.id != seller && x.tier == 3 && !world.is_reserve_club(x.id))
        .unwrap()
        .id;

    // 31 August at 23:00 (window shut).
    c.date = Date::new(c.season.year, 8, 31);
    world.meta.current_date = Some(c.date);
    c.market.deadline_clock = Some((c.date, 23));

    assert!(market::deadline_shut(&c));
    assert!(market::window_closes_now(&c).is_none());
    assert_eq!(market::next_window_opens_now(&c), Date::new(c.season.year + 1, 1, 1));
    let mv = market::view(&world, &c);
    assert!(!mv.window_open);
    assert_eq!(mv.window_opens, Date::new(c.season.year + 1, 1, 1));

    // Registration window closed (once season has started).
    let comp = world.competitions.iter().find(|k| k.club_ids.contains(&me)).unwrap().id;
    c.season.fixtures.push(make_played_fixture(77_001, comp, Date::new(c.season.year, 8, 15), me, seller));
    assert!(!registration::open(&c), "registration::open must respect 23:00 deadline close");

    // Deals offer_round blocked.
    let own_pid = world.squad(me).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    assert!(deals::offer_round(&mut world, &mut c, own_pid).is_err(), "offer_round must respect 23:00 deadline close");

    // Affiliate send blocked.
    c.extra.clubhouse.affiliates.push(clubhouse::Affiliate {
        club: feeder,
        since: c.date,
        yearly: 50_000,
        clauses: clubhouse::AffiliateClauses::default(),
        friendly_year: 0,
    });
    assert!(clubhouse::send(&mut world, &mut c, own_pid, feeder).is_err(), "clubhouse::send must respect 23:00 deadline close");

    // Loans recall blocked.
    let loaned_out = world.squad(me).find(|p| p.id != own_pid && p.loan.is_none()).unwrap().id;
    if let Some(p) = world.players.iter_mut().find(|x| x.id == loaned_out) {
        p.club_id = Some(feeder);
        p.loan = Some(Loan {
            parent_id: me,
            until: Date::new(c.season.year + 1, 6, 30),
            wage_pct: 50,
            option_to_buy: None,
            clauses: LoanClauses { recall_from: Some(Date::new(c.season.year, 8, 1)), ..Default::default() },
        });
    }
    assert!(loans::recall(&mut world, &mut c, loaned_out).is_err(), "loans::recall must respect 23:00 deadline close");

    // exercise_option blocked at 23:00.
    let loaned_in = world.squad(seller).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    if let Some(p) = world.players.iter_mut().find(|x| x.id == loaned_in) {
        p.club_id = Some(me);
        p.loan = Some(Loan {
            parent_id: seller,
            until: Date::new(c.season.year + 1, 6, 30),
            wage_pct: 50,
            option_to_buy: Some(500_000),
            clauses: LoanClauses::default(),
        });
    }
    if let Some(mc) = world.clubs.iter_mut().find(|x| x.id == me) {
        mc.finances.balance = 50_000_000;
        mc.finances.transfer_budget = 20_000_000;
        mc.finances.wage_budget_weekly += 500_000;
    }
    assert!(market::exercise_option(&mut world, &mut c, loaned_in).is_err(), "exercise_option must respect 23:00 deadline close");

    // Agreeing a permanent transfer at 23:00 must defer completion to Jan 1 instead of completing today!
    let target = world.squad(seller).find(|p| p.id != loaned_in && p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    {
        let p = world.players.iter_mut().find(|x| x.id == target).unwrap();
        p.person.nationality = "ENG".into();
        p.record.trained_in = Some("ENG".into());
    }
    let deal_id = 94_001;
    c.market.deals.push(make_deal(
        deal_id,
        target,
        world.player(target).unwrap().person.full_name(),
        Some(seller),
        me,
        DealKind::Permanent,
        Stage::PersonalTerms,
        Offer::fee(1_000_000),
        c.date,
    ));
    let terms = market::demand(&world, &c, me, world.player(target).unwrap(), DealKind::Permanent);
    market::sign_personal_terms(&mut world, &mut c, deal_id, terms).unwrap();
    let d_after = c.market.deals.iter().find(|x| x.id == deal_id).unwrap();
    assert_eq!(d_after.stage, Stage::Agreed);
    assert_eq!(
        d_after.completes,
        Some(Date::new(c.season.year + 1, 1, 1)),
        "permanent deal agreed at 23:00 on deadline day must defer to Jan 1"
    );
    assert_eq!(world.player(target).unwrap().club_id, Some(seller), "must not transfer immediately after 23:00 close");
}

#[test]
fn exercise_option_and_release_guard_busy_players_and_record_agent_fee() {
    let (_pack, mut world, mut c) = setup(809, 1);
    let me = c.club_id;
    let seller = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    let third = world.clubs.iter().find(|x| x.id != me && x.id != seller && x.tier == 1).unwrap().id;
    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);

    if let Some(mc) = world.clubs.iter_mut().find(|x| x.id == me) {
        mc.finances.balance = 50_000_000;
        mc.finances.transfer_budget = 20_000_000;
        mc.finances.wage_budget_weekly += 500_000;
    }

    // 1) market::release must reject a player with an agreed deal.
    let own_pid = world.squad(me).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    let mut agreed_out = make_deal(
        95_001,
        own_pid,
        "Own".into(),
        Some(me),
        third,
        DealKind::Permanent,
        Stage::Agreed,
        Offer::fee(1_000_000),
        c.date,
    );
    agreed_out.completes = Some(Date::new(c.season.year + 1, 1, 1));
    c.market.deals.push(agreed_out);
    assert!(market::release(&mut world, &mut c, own_pid).is_err(), "release must reject player with an agreed deal");

    // 2) market::exercise_option must reject a player with an agreed pre-contract, then succeed and record agent_fees.
    let loaned = world.squad(seller).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    if let Some(p) = world.players.iter_mut().find(|x| x.id == loaned) {
        p.club_id = Some(me);
        p.person.nationality = "ENG".into();
        p.record.trained_in = Some("ENG".into());
        p.loan = Some(Loan {
            parent_id: seller,
            until: Date::new(c.season.year + 1, 6, 30),
            wage_pct: 50,
            option_to_buy: Some(1_000_000),
            clauses: LoanClauses::default(),
        });
    }
    let mut pre = make_deal(
        95_002,
        loaned,
        "Loaned".into(),
        Some(seller),
        third,
        DealKind::PreContract,
        Stage::Agreed,
        Offer::fee(0),
        c.date,
    );
    pre.completes = Some(Date::new(c.season.year + 1, 7, 1));
    c.market.deals.push(pre);
    assert!(market::exercise_option(&mut world, &mut c, loaned).is_err(), "exercise_option must reject busy/pre-contract player");

    c.market.deals.retain(|d| d.id != 95_002);
    let agent_before = c.extra.contracts.agent_fees.len();
    market::exercise_option(&mut world, &mut c, loaned).unwrap();
    assert!(
        c.extra.contracts.agent_fees.len() > agent_before,
        "exercise_option must record paid agent fee via contracts::note_agent_fee"
    );
}

#[test]
fn seller_reply_caps_buy_back_discount_and_negotiate_view_exposes_transfer_limits() {
    let (_pack, mut world, mut c) = setup(810, 1);
    let me = c.club_id;
    let seller = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);

    // Balance below £50m so big-cash wage stretch == 0 for crisp assertions.
    if let Some(mc) = world.clubs.iter_mut().find(|x| x.id == me) {
        mc.finances.balance = 30_000_000;
        mc.finances.transfer_budget = 25_000_000;
        mc.finances.wage_budget_weekly += 500_000;
    }

    let target = world
        .players
        .iter()
        .find(|p| {
            p.club_id == Some(seller)
                && p.squad == SquadRole::Senior
                && p.loan.is_none()
                && market::enquire(&world, &c, p.id).is_ok_and(|e| e.available && e.interested && e.kind == DealKind::Permanent && e.asking_price >= 200_000)
        })
        .unwrap()
        .id;
    let asking = market::enquire(&world, &c, target).unwrap().asking_price;

    // 1) Offering a huge buy-back (100x asking) with 55% fee must NOT be accepted as a discount.
    let mut exploit_offer = Offer::fee(asking * 55 / 100);
    exploit_offer.buy_back_fee = Some(asking * 100);
    let id_exploit = market::make_offer(&mut world, &mut c, target, false, exploit_offer).unwrap();
    let d_exploit = c.market.deals.iter().find(|d| d.id == id_exploit).unwrap();
    assert_ne!(
        d_exploit.stage,
        Stage::PersonalTerms,
        "absurdly high buy_back_fee must not earn a seller discount in seller_reply"
    );
    market::withdraw(&mut c, id_exploit).ok();
    c.market.bid_cooldown.remove(&target);

    // 2) Open a normal transfer deal to PersonalTerms and check negotiate::View transfer budget limits.
    let fee = asking * 130 / 100;
    let id_ok = market::make_offer(&mut world, &mut c, target, false, Offer::fee(fee)).unwrap();
    let d_ok = c.market.deals.iter().find(|d| d.id == id_ok).unwrap().clone();
    assert_eq!(d_ok.stage, Stage::PersonalTerms);
    let neg_id = negotiate::open(&world, &mut c, target, None).expect("open transfer contract negotiation");
    let neg = c.talk.negotiations.iter().find(|n| n.id == neg_id).unwrap();
    let nv = negotiate::view(&world, &c, neg);
    let mv = market::view(&world, &c);
    assert_eq!(nv.transfer_wage_limit, mv.wage_room.max(0));
    assert_eq!(nv.transfer_upfront_limit, (mv.transfer_budget - fee).max(0));
}

#[test]
fn delegated_transfer_bids_can_approach_shortlisted_free_agent() {
    let (pack, mut world, mut c) = setup(811, 1);
    let me = c.club_id;
    let other = world.clubs.iter().find(|x| x.id != me && x.tier == 1).unwrap().id;
    // Pick a Tuesday in July: advance_day runs duties::daily on career.date before stepping to tomorrow.
    let mut day = Date::new(c.season.year, 7, 10);
    while day.weekday() != 1 {
        day = day.add_days(1);
    }
    c.date = day;
    world.meta.current_date = Some(c.date);

    if let Some(mc) = world.clubs.iter_mut().find(|x| x.id == me) {
        mc.finances.balance = 100_000_000;
        mc.finances.transfer_budget = 20_000_000;
        mc.finances.wage_budget_weekly += 1_000_000;
    }

    let free_id = world.squad(other).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    {
        let p = world.players.iter_mut().find(|x| x.id == free_id).unwrap();
        p.club_id = None;
        p.contract = None;
        p.person.nationality = "ENG".into();
        p.record.trained_in = Some("ENG".into());
        p.ability = 92;
        p.reputation.world = 85;
    }
    c.market.shortlist.clear();
    c.market.shortlist.push(free_id);

    let staff = duties::candidates(&world, &c, Duty::TransferBids)
        .into_iter()
        .find(|h| *h != Holder::Me)
        .expect("staff holder for TransferBids");
    duties::apply(&mut world, &mut c, Change::Assign { duty: Duty::TransferBids, holder: staff }).unwrap();
    duties::apply(&mut world, &mut c, Change::Mode { duty: Duty::TransferBids, mode: Mode::Quiet }).unwrap();

    career::advance_day(&mut world, &mut c, &pack);
    let last_name = world.player(free_id).unwrap().person.last_name.clone();
    let opened = c.market.deals.iter().any(|d| d.player_id == free_id && d.to == me && d.kind == DealKind::Free);
    let proposed = c.duties.proposals.iter().any(|p| p.title.contains(&last_name));
    assert!(
        opened || proposed,
        "delegated TransferBids must approach shortlisted free agents instead of skipping club_id.is_none()"
    );
}
