//! Contract clauses do what they promise, and the negotiation exploits
//! around them are closed: loyalty bonuses and yearly rises are paid,
//! options extend contracts, release clauses bind both ways, loan
//! obligations turn into transfers, and market values do not give away
//! what scouts have not seen.

use fsw_core::career::extra::contracts;
use fsw_core::career::market::{self, DealKind, Offer, Stage};
use fsw_core::career::{self, Career, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Id, Loan, LoanClauses, SquadRole, SquadStatus, World};
use fsw_core::talk::negotiate::{self, Ctx, Package};
use fsw_core::{generate, Pack};

fn start(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (pack, world, c)
}

fn balance(world: &World, club: Id) -> i64 {
    world.club(club).unwrap().finances.balance
}

/// A senior player at the career club.
fn one_of_mine(world: &World, c: &Career) -> Id {
    world.squad(c.club_id).filter(|p| p.squad == SquadRole::Senior && p.contract.is_some()).map(|p| p.id).max().unwrap()
}

/// A senior player at another club in the same division, with a contract.
fn one_of_theirs(world: &World, c: &Career) -> (Id, Id) {
    let tier = world.club(c.club_id).unwrap().tier;
    let p = world
        .players
        .iter()
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.contract.is_some())
        .filter(|p| p.club_id.is_some_and(|club| club != c.club_id && world.club(club).is_some_and(|k| k.tier == tier)))
        .max_by_key(|p| (p.ability, p.id))
        .unwrap();
    (p.id, p.club_id.unwrap())
}

fn package(wage: i64, years: u8) -> Package {
    Package::from_terms(&market::Terms {
        wage_weekly: wage,
        years,
        signing_bonus: 0,
        release_clause: None,
        relegation_release: None,
        appearance_bonus: 0,
        goal_bonus: 0,
        role: SquadStatus::Rotation,
    })
}

#[test]
fn rises_and_loyalty_are_valued_at_what_they_pay() {
    // Compounding rises: 25% over five years averages well over 1.5x.
    assert!((negotiate::rise_factor(0, 5) - 1.0).abs() < 1e-9);
    let r = negotiate::rise_factor(25, 5);
    assert!(r > 1.6 && r < 1.7, "{r}");
    assert!((negotiate::rise_factor(25, 1) - 1.0).abs() < 1e-9, "a one-year deal has no rise");

    let ctx = Ctx { pos: fsw_core::model::Position::CM, image_weekly: 0.0, promotion: 1.0, relegation: 1.0 };
    // The free-contract trick: no wage and a huge loyalty bonus is refused outright.
    let mut free = package(0, 5);
    free.loyalty_bonus = 50_000_000;
    let (pack, mut world, mut c) = start(7, 2);
    let _ = &pack;
    let pid = one_of_mine(&world, &c);
    let nid = negotiate::open(&world, &mut c, pid, None).unwrap();
    assert!(negotiate::send(&world, &mut c, nid, free).is_err(), "a loyalty bonus over a year's wage must be refused");
    // A promotion rise is worth nothing at a club that cannot go up.
    let mut rise = package(10_000, 3);
    rise.promotion_rise_pct = 100;
    let top = Ctx { promotion: 0.0, ..ctx };
    assert!((negotiate::value(&rise, &top) - negotiate::value(&package(10_000, 3), &top)).abs() < 1e-6);
    assert!(negotiate::value(&rise, &ctx) > negotiate::value(&package(10_000, 3), &ctx));
    let _ = &mut world;
}

#[test]
fn yearly_rises_fall_due_on_the_anniversary() {
    let (_pack, mut world, mut c) = start(8, 3);
    let pid = one_of_mine(&world, &c);
    let today = c.date;
    let before;
    {
        let p = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        let k = p.contract.as_mut().unwrap();
        k.terms.started = Some(Date::new(today.year - 1, today.month, today.day.min(28)));
        k.expires = Date::new(today.year + 2, 6, 30);
        k.terms.yearly_rise_pct = 10;
        k.wage_weekly = 10_000;
        before = k.wage_weekly;
    }
    if today.day <= 28 {
        contracts::daily(&mut world, &mut c);
        let after = world.player(pid).unwrap().contract.as_ref().unwrap().wage_weekly;
        assert_eq!(after, before + 1_000);
        // Not twice on the same day's re-run of another day.
        c.date = today.add_days(1);
        contracts::daily(&mut world, &mut c);
        assert_eq!(world.player(pid).unwrap().contract.as_ref().unwrap().wage_weekly, after);
    }
}

#[test]
fn loyalty_is_paid_pro_rata_when_the_club_ends_the_deal() {
    let (_pack, mut world, mut c) = start(9, 3);
    let pid = one_of_mine(&world, &c);
    let me = c.club_id;
    let today = c.date;
    {
        let p = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        let k = p.contract.as_mut().unwrap();
        k.terms.started = Some(today.add_days(-365));
        k.expires = today.add_days(365);
        k.terms.loyalty_bonus = 200_000;
    }
    let before = balance(&world, me);
    let payoff = market::release(&mut world, &mut c, pid).unwrap();
    let paid = before - balance(&world, me) - payoff;
    assert!((90_000..=110_000).contains(&paid), "half the loyalty bonus should be paid, got {paid}");
}

#[test]
fn options_extend_contracts() {
    let (_pack, mut world, mut c) = start(10, 3);
    let me = c.club_id;
    // The manager takes up the club's option in the last season of a deal.
    let pid = one_of_mine(&world, &c);
    let last = c.season.rollover.add_days(-1);
    {
        let k = world.players.iter_mut().find(|p| p.id == pid).unwrap().contract.as_mut().unwrap();
        k.expires = Date::new(last.year, 6, 30);
        k.terms.clauses.club_option_years = 1;
    }
    contracts::use_option(&mut world, &mut c, pid).unwrap();
    let k = world.player(pid).unwrap().contract.as_ref().unwrap();
    assert_eq!(k.expires, Date::new(last.year + 1, 6, 30));
    assert_eq!(k.terms.clauses.club_option_years, 0);
    assert!(contracts::use_option(&mut world, &mut c, pid).is_err());

    // At expiry, a veteran takes up his own option at an AI club.
    let (theirs, club) = one_of_theirs(&world, &c);
    let idx = world.players.iter().position(|p| p.id == theirs).unwrap();
    {
        let p = &mut world.players[idx];
        p.person.birth_date = Date::new(c.date.year - 32, 1, 1);
        let k = p.contract.as_mut().unwrap();
        k.expires = c.date.add_days(-1);
        k.terms.clauses.player_option_years = 2;
    }
    let note = contracts::options_at_expiry(&mut world, &c, idx, club, me, 0);
    assert!(note.is_some());
    assert!(world.players[idx].contract.as_ref().unwrap().expires > c.date);
}

/// Senior players at other clubs in the same division, best first.
fn theirs(world: &World, c: &Career) -> Vec<Id> {
    let tier = world.club(c.club_id).unwrap().tier;
    let mut v: Vec<&fsw_core::model::Player> = world
        .players
        .iter()
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.contract.is_some())
        .filter(|p| p.club_id.is_some_and(|club| club != c.club_id && world.club(club).is_some_and(|k| k.tier == tier)))
        .collect();
    v.sort_by_key(|p| (std::cmp::Reverse(p.ability), p.id));
    v.into_iter().map(|p| p.id).collect()
}

#[test]
fn a_release_clause_binds_the_selling_club() {
    let (_pack, mut world, mut c) = start(11, 2);
    let me = c.club_id;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget += 50_000_000;
    // Into the summer window.
    c.date = Date::new(c.season.year, 7, 15);
    let mut tested = 0;
    for pid in theirs(&world, &c).into_iter().take(40) {
        let asking = market::asking_price(&world, &c, world.player(pid).unwrap());
        let clause = (asking / 2).max(100_000);
        world.players.iter_mut().find(|p| p.id == pid).unwrap().contract.as_mut().unwrap().release_clause = Some(clause);
        // Some will not talk to us at all.
        let Ok(id) = market::make_offer(&mut world, &mut c, pid, false, Offer::fee(clause)) else { continue };
        let d = c.market.deals.iter().find(|d| d.id == id).unwrap();
        assert_eq!(d.stage, Stage::PersonalTerms, "{}", d.note);
        assert_eq!(d.kind, DealKind::Permanent);
        tested += 1;
        if tested >= 3 {
            break;
        }
    }
    assert!(tested > 0, "no player would talk");
}

#[test]
fn the_seller_only_comes_down_when_the_buyer_comes_up() {
    let (_pack, mut world, mut c) = start(12, 2);
    let me = c.club_id;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget += 50_000_000;
    c.date = Date::new(c.season.year, 7, 15);
    let mut tested = 0;
    for pid in theirs(&world, &c).into_iter().take(40) {
        let asking = market::asking_price(&world, &c, world.player(pid).unwrap());
        let low = (asking * 6 / 10 / 50_000).max(1) * 50_000;
        let Ok(id) = market::make_offer(&mut world, &mut c, pid, false, Offer::fee(low)) else { continue };
        let first = c.market.deals.iter().find(|d| d.id == id).unwrap().counter.clone().map(|o| o.fee);
        if first.is_none() {
            continue;
        }
        // The same low bid again: the price does not move.
        market::revise_offer(&mut world, &mut c, id, Offer::fee(low)).unwrap();
        let d = c.market.deals.iter().find(|d| d.id == id).unwrap();
        if d.stage != Stage::ClubTalks {
            continue;
        }
        assert_eq!(d.counter.clone().map(|o| o.fee), first, "the asking price fell without a better bid");
        // A real step up wins a little ground.
        let up = first.unwrap() * 9 / 10;
        market::revise_offer(&mut world, &mut c, id, Offer::fee(up)).unwrap();
        let d = c.market.deals.iter().find(|d| d.id == id).unwrap();
        if d.stage == Stage::ClubTalks {
            assert!(d.counter.clone().map(|o| o.fee).unwrap() < first.unwrap(), "a better bid should win a concession");
        }
        tested += 1;
        break;
    }
    assert!(tested > 0, "no player to haggle over");
}

#[test]
fn a_loan_obligation_becomes_a_transfer() {
    let (_pack, mut world, mut c) = start(13, 2);
    let me = c.club_id;
    let (pid, parent) = one_of_theirs(&world, &c);
    let fee = 1_500_000;
    {
        let p = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        p.club_id = Some(me);
        p.loan = Some(Loan {
            parent_id: parent,
            until: c.date.add_days(-1),
            wage_pct: 100,
            option_to_buy: None,
            clauses: LoanClauses { mandatory_buy: Some(fee), ..Default::default() },
        });
    }
    let (mine, theirs) = (balance(&world, me), balance(&world, parent));
    market::daily(&mut world, &mut c);
    let p = world.player(pid).unwrap();
    assert_eq!(p.club_id, Some(me));
    assert!(p.loan.is_none());
    assert!(mine - balance(&world, me) >= fee, "the borrower pays the fee");
    assert!(balance(&world, parent) - theirs > 0, "the parent is paid");
}

#[test]
fn market_values_do_not_give_away_unscouted_potential() {
    let (_pack, world, c) = start(14, 2);
    // A young player with a lot of headroom, at another club, never scouted.
    let kid = world
        .players
        .iter()
        .filter(|p| p.club_id.is_some_and(|k| k != c.club_id) && p.loan.is_none() && world.age(&p.person) <= 19)
        .max_by_key(|p| (p.hidden.potential.saturating_sub(p.ability), p.id))
        .unwrap();
    assert!(kid.hidden.potential >= kid.ability + 10, "need a youngster with headroom");
    let shown = market::market_player(&world, &c, kid).value;
    let real = (kid.value as f64 * c.market.inflation) as i64;
    assert!(shown < real, "shown {shown} should be below the real {real}");
}
