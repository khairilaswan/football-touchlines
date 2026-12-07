//! Regression tests for P0 transfer and contract system audit fixes.

use fsw_core::career::extra::{fairplay, registration};
use fsw_core::career::market::{self, Deal, DealKind, Offer, Stage};
use fsw_core::career::{self, Career, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Contract, ContractTerms, Id, Loan, LoanClauses, SquadRole, SquadStatus, World};
use fsw_core::talk::negotiate;
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (pack, world, career)
}

#[test]
fn loan_prospect_own_and_hardened_exercise_option() {
    let (_pack, mut world, mut c) = setup(101, 2);
    let me = c.club_id;
    let seller = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    let third = world.clubs.iter().find(|x| x.id != me && x.id != seller).unwrap().id;
    let pid = world.squad(seller).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;

    // Put the player on loan at our club with an option to buy, squad number, and a prior 20% sell-on owed to `third`.
    let fee = 1_000_000i64;
    {
        let p = world.players.iter_mut().find(|x| x.id == pid).unwrap();
        p.club_id = Some(me);
        if let Some(k) = p.contract.as_mut() {
            k.squad_number = Some(19);
        }
        p.loan = Some(Loan {
            parent_id: seller,
            until: Date::new(c.season.year + 1, 6, 30),
            wage_pct: 50,
            option_to_buy: Some(fee),
            clauses: LoanClauses::default(),
        });
    }
    c.market.sell_on.insert(pid, (third, 20));

    // Prospect view must treat loaned-in player as `own` (so UI shows Take up option) without renewal/enquiry.
    let pr = market::prospect(&world, &c, pid).unwrap();
    assert!(pr.own, "loaned-in player must have prospect.own == true");
    assert!(pr.enquiry.is_none() && pr.enquiry_error.is_none());
    assert!(!pr.can_renew);
    assert_eq!(pr.loan.as_ref().and_then(|l| l.option_to_buy), Some(fee));

    // Blocked under FFP transfer embargo.
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget = 50_000_000;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly += 500_000;
    c.extra.fairplay.embargo_until = Some(c.date.add_days(60));
    assert!(market::exercise_option(&mut world, &mut c, pid).is_err(), "embargo must block exercise_option");
    c.extra.fairplay.embargo_until = None;

    // Blocked when transfer budget covers only the fee and not signing bonus + agent fee.
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget = fee;
    assert!(market::exercise_option(&mut world, &mut c, pid).is_err(), "must check fee + signing bonus + agent fee");

    // Blocked when wage room cannot cover the new permanent wage.
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget = 10_000_000;
    let orig_wage_budget = world.club(me).unwrap().finances.wage_budget_weekly;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly = 0;
    assert!(market::exercise_option(&mut world, &mut c, pid).is_err(), "must check wage_room");
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly = orig_wage_budget;

    // Succeeds when affordable: check balances, sell-on, budgets, squad number, and contract terms.
    let bal_before: std::collections::BTreeMap<Id, i64> = world.clubs.iter().map(|x| (x.id, x.finances.balance)).collect();
    let seller_tb_before = world.club(seller).unwrap().finances.transfer_budget;
    let third_bal_before = world.club(third).unwrap().finances.balance;

    market::exercise_option(&mut world, &mut c, pid).unwrap();

    let p = world.player(pid).unwrap();
    assert_eq!(p.club_id, Some(me));
    assert!(p.loan.is_none());
    let contract = p.contract.as_ref().unwrap();
    assert_eq!(contract.squad_number, Some(19), "must preserve squad number");
    assert_eq!(contract.terms.started, Some(c.date));
    assert!(contract.terms.status.is_some());
    assert_eq!(world.club(third).unwrap().finances.balance - third_bal_before, 200_000, "20% sell-on must be paid");
    assert!(!c.market.sell_on.contains_key(&pid), "prior sell-on must be cleared");
    assert_eq!(world.club(seller).unwrap().finances.transfer_budget - seller_tb_before, (fee - 200_000) / 2);

    // Ledger accounting invariant holds for every club involved.
    for id in [me, seller, third] {
        let led = &c.clubs[&id].ledger;
        let delta = world.club(id).unwrap().finances.balance - bal_before[&id];
        assert_eq!(delta, led.income() - led.expenses(), "ledger mismatch for club {id}");
    }
}

#[test]
fn embargo_blocks_revise_accept_counter_and_u24_precontract() {
    let (_pack, mut world, mut c) = setup(103, 2);
    let me = c.club_id;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget = 50_000_000;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly += 500_000;

    // Pick a player at another tier-3 club who is interested and not expiring this summer.
    let target = world
        .players
        .iter()
        .find(|p| {
            p.club_id.is_some_and(|cid| cid != me && world.club(cid).is_some_and(|cl| cl.tier == 3))
                && p.squad == SquadRole::Senior
                && p.loan.is_none()
                && market::enquire(&world, &c, p.id).is_ok_and(|e| e.available && e.interested && e.kind == DealKind::Permanent && e.asking_price > 10_000)
        })
        .unwrap()
        .id;

    let asking = market::enquire(&world, &c, target).unwrap().asking_price;

    // A £0 bid is an insult: turned down flat, no counter to accept.
    let insult = market::make_offer(&mut world, &mut c, target, false, Offer::fee(0)).unwrap();
    let d = c.market.deals.iter().find(|x| x.id == insult).unwrap();
    assert_eq!(d.stage, Stage::Collapsed, "an insulting bid gets no counter");
    assert!(market::make_offer(&mut world, &mut c, target, false, Offer::fee(asking)).is_err(), "they won't talk for a month");
    c.market.bid_cooldown.clear();

    // A serious bid below the price gets countered with a fee.
    let deal_id = market::make_offer(&mut world, &mut c, target, false, Offer::fee(asking / 2)).unwrap();
    let d = c.market.deals.iter().find(|x| x.id == deal_id).unwrap();
    assert_eq!(d.stage, Stage::ClubTalks);
    assert!(d.counter.as_ref().is_some_and(|cnt| cnt.fee > 0));

    // Then an embargo lands mid-talks.
    c.extra.fairplay.embargo_until = Some(c.date.add_days(90));
    assert!(fairplay::embargo(&c).is_some());

    // Trying to bypass the embargo via revise_offer or accept_counter must fail!
    assert!(market::revise_offer(&mut world, &mut c, deal_id, Offer::fee(100_000)).is_err(), "revise_offer must respect embargo");
    assert!(market::accept_counter(&mut world, &mut c, deal_id).is_err(), "accept_counter must respect embargo");

    // Pre-contract U24 training compensation: set date to 1 June so domestic ENG pre-contract is open.
    c.date = Date::new(c.season.year + 1, 6, 2);
    c.extra.fairplay.embargo_until = Some(c.date.add_days(30));
    let u24_target = world
        .players
        .iter_mut()
        .find(|p| p.club_id.is_some_and(|cid| cid != me) && p.squad == SquadRole::Senior && p.loan.is_none() && p.person.birth_date.age_on(c.date) < 23)
        .unwrap();
    let u24_id = u24_target.id;
    u24_target.contract.as_mut().unwrap().expires = Date::new(c.date.year, 6, 30);
    // Ensure he is interested (match club rep below ours).
    let seller_id = u24_target.club_id.unwrap();
    world.clubs.iter_mut().find(|x| x.id == seller_id).unwrap().reputation = 10;

    // Under embargo, paid U24 training compensation must be blocked.
    assert!(market::make_offer(&mut world, &mut c, u24_id, false, Offer::fee(0)).is_err(), "embargo must block paid U24 pre-contract");

    // Without embargo, if transfer_budget == 0, U24 training compensation must fail affordability.
    c.extra.fairplay.embargo_until = None;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget = 0;
    assert!(market::make_offer(&mut world, &mut c, u24_id, false, Offer::fee(0)).is_err(), "can_afford must include U24 training compensation");
}

#[test]
fn installments_cannot_overdraft_transfer_budget() {
    let (_pack, mut world, mut c) = setup(105, 2);
    let me = c.club_id;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget = 500_000;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly += 500_000;

    let target = world
        .players
        .iter()
        .find(|p| {
            p.club_id.is_some_and(|cid| cid != me && world.club(cid).is_some_and(|cl| cl.tier == 3))
                && p.squad == SquadRole::Senior
                && p.loan.is_none()
                && market::enquire(&world, &c, p.id).is_ok_and(|e| e.available && e.interested && e.kind == DealKind::Permanent)
        })
        .unwrap()
        .id;

    // £1.2m over 3 installments (£400k first installment < £500k budget, but total £1.2m > £500k budget).
    let offer = Offer { fee: 1_200_000, installments: 3, ..Offer::fee(1_200_000) };
    assert!(market::make_offer(&mut world, &mut c, target, false, offer).is_err(), "installments must not overdraft transfer budget");
}

#[test]
fn pre_contract_blocks_all_renewal_paths_and_safe_rollover() {
    let (_pack, mut world, mut c) = setup(107, 2);
    let me = c.club_id;
    let other = world.clubs.iter().find(|x| x.id != me).unwrap().id;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly += 500_000;

    let pid = world.squad(me).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    let pname = world.player(pid).unwrap().person.full_name();
    let ask = market::renewal_demand(&world, &c, pid).unwrap();

    // Open a full negotiation BEFORE the pre-contract exists.
    let neg_id = negotiate::open(&world, &mut c, pid, None).unwrap();

    // Now record an agreed PreContract for `pid` to `other`.
    c.market.deals.push(Deal {
        id: 9999,
        player_id: pid,
        player_name: pname.clone(),
        from: Some(me),
        to: other,
        kind: DealKind::PreContract,
        offer: Offer::fee(0),
        counter: None,
        demand: Some(ask.clone()),
        terms: Some(ask.clone()),
        agent_fee: 0,
        stage: Stage::Agreed,
        rounds: 0,
        terms_rounds: 0,
        created: c.date,
        updated: c.date,
        completes: Some(Date::new(c.season.year + 1, 7, 1)),
        note: String::new(),
        ai_next: None,
        bonuses: None,
        stalls: 0,
        preagreed: false,
    });

    assert!(market::renewal_blocker(&world, &c, pid).is_some());
    assert!(market::sign_renewal(&mut world, &mut c, pid, &ask, ContractTerms::default(), 0).is_err());
    let draft = c.talk.negotiations.iter().find(|n| n.id == neg_id).unwrap().draft.clone();
    assert!(negotiate::send(&world, &mut c, neg_id, draft).is_err());

    // Fill `other` to MAX_SENIORS so complete() collapses during rollover_start; player's old club/contract must NOT be wiped early.
    let extra_needed = market::MAX_SENIORS().saturating_sub(world.squad(other).filter(|p| p.squad == SquadRole::Senior).count());
    let mut moved = 0;
    for p in world.players.iter_mut() {
        if moved >= extra_needed {
            break;
        }
        if p.club_id.is_none() && p.squad == SquadRole::Senior {
            p.club_id = Some(other);
            p.contract = Some(Contract { wage_weekly: 1_000, expires: Date::new(c.season.year + 2, 6, 30), squad_number: None, release_clause: None, terms: ContractTerms::default() });
            moved += 1;
        }
    }
    market::rollover_start(&mut world, &mut c);
    let deal = c.market.deals.iter().find(|d| d.id == 9999).unwrap();
    assert_eq!(deal.stage, Stage::Collapsed);
    let p = world.player(pid).unwrap();
    assert_eq!(p.club_id, Some(me), "collapsed pre-contract must not wipe club_id before season_end expiry");
    assert!(p.contract.is_some());
}

#[test]
fn emergency_injury_registration_replacement_works_outside_window() {
    let (_pack, mut world, mut c) = setup(109, 1);
    let me = c.club_id;

    // Close registration: move date to October and mark a league fixture played.
    c.date = Date::new(c.season.year, 10, 10);
    if let Some(f) = c.season.fixtures.iter_mut().find(|f| f.home == me || f.away == me) {
        f.result = Some(fsw_core::career::FixtureResult {
            home_goals: 1,
            away_goals: 0,
            extra_time: false,
            penalties: None,
            goals: vec![],
            attendance: 10_000,
            away_attendance: 500,
            stats: None,
            players: vec![],
            events: vec![],
            formations: None,
        });
    }
    assert!(!registration::open(&c), "registration should be closed outside window after first match");

    // Ensure at least 26 over-21 senior players at the club so daily() leaves 1 out and 25 are registered.
    let mut senior_over21: Vec<Id> = world
        .squad(me)
        .filter(|p| registration::needs_place(&world, p))
        .map(|p| p.id)
        .collect();
    if senior_over21.len() < 26 {
        let need = 26 - senior_over21.len();
        for p in world.players.iter_mut().filter(|p| p.club_id.is_none() && p.squad == SquadRole::Senior && p.person.birth_date.age_on(c.date) > 21).take(need) {
            p.club_id = Some(me);
            p.contract = Some(Contract { wage_weekly: 1_000, expires: Date::new(c.season.year + 2, 6, 30), squad_number: None, release_clause: None, terms: ContractTerms::default() });
            senior_over21.push(p.id);
        }
    }
    registration::daily(&world, &mut c);
    let left_out_id = *c.extra.registration.left_out.iter().next().expect("at least one player should be left out at the limit");
    let registered_ids: Vec<Id> = world
        .squad(me)
        .filter(|p| registration::needs_place(&world, p) && registration::eligible(&c, p.id))
        .map(|p| p.id)
        .collect();
    let healthy_id = registered_ids[0];
    let injured_id = registered_ids[1];

    // Healthy player cannot be removed while registration is closed.
    assert!(registration::set(&world, &mut c, healthy_id, false).is_err());

    // Mark `injured_id` out for 75 days -> can now be removed AND replaced by `left_out_id`.
    c.players.entry(injured_id).or_default().injury_days = 75;
    registration::set(&world, &mut c, injured_id, false).expect("long-term injured player must be removable outside window");
    registration::set(&world, &mut c, left_out_id, true).expect("replacement must be registerable into freed slot");
    assert!(!registration::eligible(&c, injured_id));
    assert!(registration::eligible(&c, left_out_id));
}

#[test]
fn deadline_day_guard_and_clock_persistence() {
    let (_pack, mut world, mut c) = setup(111, 2);

    // Non-deadline day (July 15): view is closed and step does not mutate deals/clock.
    c.date = Date::new(c.season.year, 7, 15);
    let deals_before = c.market.deals.len();
    let v = market::deadline_day_view(&world, &c, 9, vec![]);
    assert!(!v.is_deadline && v.closed);
    let v2 = market::deadline_day_step(&mut world, &mut c, 9);
    assert!(v2.closed);
    assert_eq!(c.market.deals.len(), deals_before);
    assert!(c.market.deadline_clock.is_none());

    // Actual deadline day (August 31): advances hour-by-hour and persists across dialog re-opens.
    c.date = Date::new(c.season.year, 8, 31);
    let v0 = market::deadline_day_view(&world, &c, 9, vec![]);
    assert!(v0.is_deadline && !v0.closed && v0.hour == 9);

    let v1 = market::deadline_day_step(&mut world, &mut c, 9);
    assert_eq!(v1.hour, 10);
    let v2 = market::deadline_day_step(&mut world, &mut c, 9); // stale client hour ignored
    assert_eq!(v2.hour, 11);

    // Reopening view at 9 must still report persisted hour 11.
    let reopened = market::deadline_day_view(&world, &c, 9, vec![]);
    assert_eq!(reopened.hour, 11);

    // Fast-forward to 23:00; further steps are no-ops.
    for _ in 0..15 {
        market::deadline_day_step(&mut world, &mut c, 9);
    }
    let final_v = market::deadline_day_view(&world, &c, 9, vec![]);
    assert_eq!(final_v.hour, 23);
    assert!(final_v.closed);
    let news_at_close = c.market.news.len();
    let after_close = market::deadline_day_step(&mut world, &mut c, 9);
    assert_eq!(after_close.hour, 23);
    assert_eq!(c.market.news.len(), news_at_close);
}

#[test]
fn market_loan_gets_recall_clause_and_legacy_renewal_preserves_terms() {
    let (_pack, mut world, mut c) = setup(113, 2);
    let me = c.club_id;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget = 20_000_000;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly += 500_000;

    // 1. A renewal keeps appearance_bonus, goal_bonus, relegation_release, and role.
    let own_pid = world.squad(me).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    let mut terms = market::renewal_demand(&world, &c, own_pid).unwrap();
    terms.appearance_bonus = 750;
    terms.goal_bonus = 1_500;
    terms.relegation_release = Some(2_500_000);
    terms.role = SquadStatus::Star;
    market::sign_renewal(&mut world, &mut c, own_pid, &terms, ContractTerms::default(), 0).unwrap();
    let k = world.player(own_pid).unwrap().contract.as_ref().unwrap();
    assert_eq!(k.terms.appearance_bonus, 750);
    assert_eq!(k.terms.goal_bonus, 1_500);
    assert_eq!(k.terms.clauses.release_on_relegation, Some(2_500_000));
    assert_eq!(k.terms.status, Some(SquadStatus::Star));

    // 2. Market loan sets recall_from date.
    let loan_target = world
        .players
        .iter()
        .find(|p| {
            p.club_id.is_some_and(|cid| cid != me)
                && p.squad == SquadRole::Senior
                && p.loan.is_none()
                && market::enquire(&world, &c, p.id).is_ok_and(|e| e.loan_available)
        })
        .unwrap()
        .id;
    let loan_offer = Offer {
        fee: 0,
        installments: 1,
        sell_on_pct: 0,
        buy_back_fee: None,
        loan_until: Some(Date::new(c.season.year + 1, 6, 30)),
        loan_wage_pct: 100,
        option_to_buy: None,
        mandatory_buy: None,
        vs_parent: None,
        vs_parent_fee: None,
    };
    let did = market::make_offer(&mut world, &mut c, loan_target, true, loan_offer).unwrap();
    let d = c.market.deals.iter().find(|x| x.id == did).unwrap().clone();
    assert_eq!(d.stage, Stage::PersonalTerms);
    market::confirm_loan(&mut world, &mut c, did).unwrap();
    let loaned = world.player(loan_target).unwrap();
    assert!(loaned.loan.as_ref().unwrap().clauses.recall_from.is_some(), "market loan must set recall_from date");
}
