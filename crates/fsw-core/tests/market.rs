//! Phase 2: the transfer market. The player's own deals go through every
//! stage, AI clubs trade with each other, and the money adds up.

use std::collections::BTreeMap;

use fsw_core::career::market::{self, Answer, DealKind, Offer, Search, Stage};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::talk::negotiate::{self, Status};
use fsw_core::{generate, Pack};

/// Opens contract talks with a player, offers what his side asks and signs:
/// true when the contract is signed.
fn agree_terms(world: &mut World, c: &mut Career, player: Id) -> bool {
    let Ok(id) = negotiate::open(world, c, player, None) else { return false };
    let ask = c.talk.negotiations.iter().find(|n| n.id == id).unwrap().ask.clone();
    let out = negotiate::send(world, c, id, ask).unwrap();
    out.status == Status::Agreed && negotiate::sign(world, c, id).is_ok()
}

fn start(seed: u64, tier: u8, seat: Seat) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, seat).unwrap();
    (pack, world, c)
}

fn play_until(world: &mut World, c: &mut Career, pack: &Pack, until: fsw_core::date::Date) {
    while c.date < until {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                if c.date >= until {
                    break;
                }
                career::play_match(world, c, pack, false).unwrap();
            }
            _ => break,
        }
    }
}

fn balances(world: &World) -> BTreeMap<Id, i64> {
    world.clubs.iter().map(|c| (c.id, c.finances.balance)).collect()
}

fn assert_consistent(world: &World, c: &Career) {
    for p in &world.players {
        if let Some(l) = &p.loan {
            assert!(p.club_id.is_some() && p.club_id != Some(l.parent_id), "loan of {} is broken", p.id);
            assert!(world.club(l.parent_id).is_some());
        }
        if p.club_id.is_some() {
            assert!(p.contract.is_some(), "{} has a club but no contract", p.person.full_name());
        }
    }
    for club in &world.clubs {
        let seniors = world.squad(club.id).filter(|p| p.squad == SquadRole::Senior).count();
        // The player's own club is warned instead of trimmed.
        assert!(club.id == c.club_id || seniors <= market::MAX_SENIORS(), "{} has {seniors} seniors", club.name);
    }
    for d in c.market.deals.iter().filter(|d| d.stage == Stage::Done && d.kind != DealKind::Loan) {
        // The latest completed move for a player is where he is (unless he moved on since).
        let later = c.market.news.iter().rfind(|n| n.player_id == d.player_id);
        if let (Some(n), Some(p)) = (later, world.player(d.player_id)) {
            if n.kind != DealKind::Loan && p.loan.is_none() && p.contract.is_some() {
                assert_eq!(p.club_id, n.to, "{}", n.text);
            }
        }
    }
}

#[test]
fn the_player_signs_a_free_agent_and_buys_a_player() {
    let (pack, mut world, mut c) = start(11, 2, Seat::club(true, true));
    let me = c.club_id;
    // Make room in the budget for the test.
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget = 50_000_000;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly += 200_000;

    // A free agent: no club talks, straight to terms.
    let free = market::search(&world, &c, &Search { free_agents: true, ..Search::default() });
    let target = free.iter().find(|p| p.age < 30).expect("free agents exist").id;
    let deal = market::make_offer(&mut world, &mut c, target, false, Offer::fee(0)).unwrap();
    let d = c.market.deals.iter().find(|d| d.id == deal).unwrap().clone();
    assert_eq!(d.kind, DealKind::Free);
    assert_eq!(d.stage, Stage::PersonalTerms);
    agree_terms(&mut world, &mut c, target);
    let d = c.market.deals.iter().find(|d| d.id == deal).unwrap().clone();
    if d.stage == Stage::Done {
        assert_eq!(world.player(target).unwrap().club_id, Some(me));
    } else {
        assert_eq!(d.stage, Stage::Collapsed, "{}", d.note);
    }

    // A player at another club, in the summer window: pay the asking price.
    let others = market::search(&world, &c, &Search { tier: Some(3), ..Search::default() });
    let mut signed = false;
    for cand in others.iter().take(25) {
        let Ok(e) = market::enquire(&world, &c, cand.id) else { continue };
        if !e.available || !e.interested || e.kind != DealKind::Permanent {
            continue;
        }
        let deal = market::make_offer(&mut world, &mut c, cand.id, false, Offer::fee(e.asking_price)).unwrap();
        let d = c.market.deals.iter().find(|d| d.id == deal).unwrap().clone();
        assert_eq!(d.stage, Stage::PersonalTerms, "asking price accepted: {}", d.note);
        let before = world.club(me).unwrap().finances.balance;
        let dem = d.demand.clone().unwrap();
        agree_terms(&mut world, &mut c, cand.id);
        let d = c.market.deals.iter().find(|d| d.id == deal).unwrap().clone();
        if d.stage != Stage::Done {
            continue; // failed medical
        }
        let p = world.player(cand.id).unwrap();
        assert_eq!(p.club_id, Some(me));
        assert_eq!(p.contract.as_ref().unwrap().wage_weekly, dem.wage_weekly);
        let after = world.club(me).unwrap().finances.balance;
        assert_eq!(before - after, e.asking_price + dem.signing_bonus + d.agent_fee);
        let led = &c.clubs[&me].ledger;
        assert!(led.transfers_out >= e.asking_price);
        signed = true;
        break;
    }
    assert!(signed, "no permanent signing went through");
    assert_consistent(&world, &c);

    // Out of the window a fee deal waits for January.
    let oct = fsw_core::date::Date::new(c.season.year, 10, 1);
    play_until(&mut world, &mut c, &pack, oct);
    assert!(market::window_closes(c.date).is_none());
    let mv = market::view(&world, &c);
    assert_eq!(mv.window_opens, fsw_core::date::Date::new(c.season.year + 1, 1, 1));
}

#[test]
fn ai_clubs_trade_and_the_money_adds_up() {
    let (pack, mut world, mut c) = start(23, 3, Seat::club(true, false));
    let start_bal = balances(&world);
    let end = fsw_core::date::Date::new(c.season.year + 1, 2, 1);
    play_until(&mut world, &mut c, &pack, end);
    // Every pound that moved is in some club's ledger.
    for club in &world.clubs {
        let led = &c.clubs[&club.id].ledger;
        let delta = club.finances.balance - start_bal[&club.id];
        assert_eq!(delta, led.income() - led.expenses(), "{} books do not balance", club.name);
    }
    let summer: Vec<_> = c.market.news.iter().collect();
    let permanent = summer.iter().filter(|n| n.kind == DealKind::Permanent).count();
    let free = summer.iter().filter(|n| n.kind == DealKind::Free).count();
    let loans = summer.iter().filter(|n| n.kind == DealKind::Loan).count();
    assert!(permanent >= 10, "{permanent} permanent moves");
    assert!(free >= 5, "{free} free signings");
    assert!(loans >= 1, "{loans} loans");
    assert_consistent(&world, &c);
}

#[test]
fn bids_for_the_players_own_squad_wait_for_an_answer() {
    let (pack, mut world, mut c) = start(31, 2, Seat::club(false, true));
    let me = c.club_id;
    // List the whole squad so AI directors come knocking.
    let ids: Vec<Id> = world.squad(me).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    for id in &ids {
        market::set_listing(&world, &mut c, *id, true, false).unwrap();
    }
    let mut answered = 0;
    let end = fsw_core::date::Date::new(c.season.year, 8, 31);
    while c.date < end && answered < 2 {
        if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
        }
        let waiting: Vec<u32> = c.market.deals.iter().filter(|d| d.stage == Stage::AwaitingUser && d.from == Some(me)).map(|d| d.id).collect();
        for id in waiting {
            let d = c.market.deals.iter().find(|d| d.id == id).unwrap().clone();
            if answered == 0 {
                market::answer_bid(&mut world, &mut c, id, Answer::Reject, None).unwrap();
                assert_eq!(c.market.deals.iter().find(|d| d.id == id).unwrap().stage, Stage::Collapsed);
            } else {
                let before = world.club(me).unwrap().finances.balance;
                market::answer_bid(&mut world, &mut c, id, Answer::Accept, None).unwrap();
                let d2 = c.market.deals.iter().find(|x| x.id == id).unwrap().clone();
                if d2.stage == Stage::Done && d.kind == DealKind::Permanent {
                    assert_ne!(world.player(d.player_id).unwrap().club_id, Some(me));
                    // The first part now when the fee comes in instalments.
                    let parts = i64::from(d2.offer.installments.clamp(1, 3));
                    let first = d2.offer.fee - d2.offer.fee / parts * (parts - 1);
                    assert_eq!(world.club(me).unwrap().finances.balance - before, first);
                }
            }
            answered += 1;
        }
    }
    assert!(answered >= 2, "AI clubs never bid for listed players");
    assert_consistent(&world, &c);
}

#[test]
fn contracts_renew_or_run_out() {
    let (pack, mut world, mut c) = start(41, 4, Seat::club(true, true));
    let me = c.club_id;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly += 50_000;
    let year = c.season.year;
    let end = fsw_core::date::Date::new(year + 1, 6, 30);
    let expiring: Vec<Id> = world.squad(me).filter(|p| p.squad == SquadRole::Senior && p.contract.as_ref().unwrap().expires == end).map(|p| p.id).collect();
    assert!(expiring.len() >= 2, "need expiring contracts to test");
    play_until(&mut world, &mut c, &pack, fsw_core::date::Date::new(year, 9, 1));
    // Renew the first at the asked terms; leave the rest.
    let keep = expiring[0];
    let renewed = agree_terms(&mut world, &mut c, keep);
    loop {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => break,
            Stop::Sacked => panic!(),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    if renewed {
        assert!(world.player(keep).map(|p| p.club_id == Some(me) || p.club_id.is_some()).unwrap_or(true));
        if let Some(p) = world.player(keep) {
            if p.club_id == Some(me) {
                assert!(p.contract.as_ref().unwrap().expires > end);
            }
        }
    }
    for id in &expiring[1..] {
        if let Some(p) = world.player(*id) {
            assert_ne!(p.club_id, Some(me), "{} stayed without a new contract", p.person.full_name());
        }
    }
    assert_consistent(&world, &c);
}
