//! Contract audit P2: one negotiation path, renewals that settle what the
//! old deal owes, AI clubs that renew and pay like the career club, loan
//! limits and clauses, January fees and work permits.

use fsw_core::career::extra::registration;
use fsw_core::career::market::{self, DealKind, Offer, Stage};
use fsw_core::career::{self, sheets, Career, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Homegrown, Id, Loan, LoanClauses, ParentClause, SquadRole, World};
use fsw_core::talk::negotiate::{self, Status};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (pack, world, career)
}

fn money(world: &mut World, club: Id) {
    let c = world.clubs.iter_mut().find(|x| x.id == club).unwrap();
    c.finances.transfer_budget = 50_000_000;
    c.finances.wage_budget_weekly += 1_000_000;
}

fn balance(world: &World, club: Id) -> i64 {
    world.club(club).unwrap().finances.balance
}

/// Puts `pid` on loan at `to` from his own club.
fn lend(world: &mut World, pid: Id, to: Id, year: i32, clauses: LoanClauses) {
    let p = world.players.iter_mut().find(|x| x.id == pid).unwrap();
    let parent = p.club_id.unwrap();
    p.club_id = Some(to);
    p.loan = Some(Loan { parent_id: parent, until: Date::new(year + 1, 6, 30), wage_pct: 50, option_to_buy: None, clauses });
}

#[test]
fn renewal_talks_pay_the_agent_settle_loyalty_and_keep_conditional_releases() {
    let (_pack, mut world, mut c) = setup(201, 2);
    let me = c.club_id;
    money(&mut world, me);
    let pid = world
        .squad(me)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.agent_id.is_some())
        .map(|p| p.id)
        .find(|&id| market::renewal_blocker(&world, &c, id).is_none())
        .expect("a player who will talk");
    // Halfway through a deal with a loyalty bonus and a release fee on missing promotion.
    let today = c.date;
    {
        let k = world.players.iter_mut().find(|x| x.id == pid).unwrap().contract.as_mut().unwrap();
        k.terms.started = Some(Date::new(today.year - 1, today.month, today.day));
        k.expires = Date::new(today.year + 1, today.month, today.day);
        k.terms.loyalty_bonus = 100_000;
        k.terms.clauses.release_non_promotion = Some(3_000_000);
    }
    let before = balance(&world, me);
    let id = negotiate::open(&world, &mut c, pid, None).unwrap();
    let mut ask = c.talk.negotiations.iter().find(|n| n.id == id).unwrap().ask.clone();
    assert!(ask.agent_fee > 0, "the agent asks for a fee on a renewal");
    let rel = ask.relegation_release.unwrap_or(4_000_000);
    ask.relegation_release = Some(rel);
    let out = negotiate::send(&world, &mut c, id, ask.clone()).unwrap();
    assert_eq!(out.status, Status::Agreed, "{}", out.message);
    negotiate::sign(&mut world, &mut c, id).unwrap();
    let paid = before - balance(&world, me);
    // Signing-on, the agent and about half the loyalty bonus.
    assert!(paid >= ask.signing_bonus + ask.agent_fee + 45_000, "paid {paid}");
    assert!(paid <= ask.signing_bonus + ask.agent_fee + 55_000, "paid {paid}");
    assert!(c.extra.contracts.agent_fees.iter().any(|f| f.player == pid && f.amount == ask.agent_fee));
    let k = world.player(pid).unwrap().contract.clone().unwrap();
    assert_eq!(k.terms.clauses.release_non_promotion, Some(3_000_000), "the old conditional release carries over");
    assert_eq!(k.terms.clauses.release_on_relegation, Some(rel), "the relegation release agreed in talks");
    assert_eq!(k.terms.loyalty_bonus, ask.loyalty_bonus);
}

/// A one-year renewal used to end on the same 30 June as the deal it replaced,
/// so the club paid for nothing and hands-off staff signed the player again
/// every week.
#[test]
fn a_one_year_renewal_adds_a_season_whenever_it_is_signed() {
    let (_pack, mut world, mut c) = setup(204, 2);
    let me = c.club_id;
    money(&mut world, me);
    let year = c.season.year;
    let pid = world
        .squad(me)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none())
        .map(|p| p.id)
        .find(|&id| market::renewal_blocker(&world, &c, id).is_none())
        .expect("a player who will talk");
    // (signed on, years, runs until) — each renewal length adds full seasons
    // beyond the season under way, so 1y/2y/3y all produce distinct end dates.
    for (today, years, until) in [
        (Date::new(year, 11, 1), 1, year + 2),
        (Date::new(year + 1, 1, 3), 1, year + 2),
        (Date::new(year + 1, 6, 26), 1, year + 2),
        (Date::new(year + 1, 1, 3), 2, year + 3),
        (Date::new(year + 1, 1, 3), 3, year + 4),
    ] {
        c.date = today;
        world.players.iter_mut().find(|x| x.id == pid).unwrap().contract.as_mut().unwrap().expires = Date::new(year + 1, 6, 30);
        let mut terms = market::renewal_demand(&world, &c, pid).unwrap();
        terms.years = years;
        market::sign_renewal(&mut world, &mut c, pid, &terms, Default::default(), 0).unwrap();
        let ends = world.player(pid).unwrap().contract.as_ref().unwrap().expires;
        assert_eq!(ends, Date::new(until, 6, 30), "{years} years signed on {today}");
    }
    // Renewing a player who already has a longer contract never shortens it.
    c.date = Date::new(year + 1, 1, 3);
    world.players.iter_mut().find(|x| x.id == pid).unwrap().contract.as_mut().unwrap().expires = Date::new(year + 5, 6, 30);
    let mut short_terms = market::renewal_demand(&world, &c, pid).unwrap();
    short_terms.years = 1;
    market::sign_renewal(&mut world, &mut c, pid, &short_terms, Default::default(), 0).unwrap();
    assert_eq!(world.player(pid).unwrap().contract.as_ref().unwrap().expires, Date::new(year + 5, 6, 30));
}

#[test]
fn a_walk_out_in_personal_terms_ends_the_move_and_loans_are_confirmed() {
    let (_pack, mut world, mut c) = setup(202, 2);
    let me = c.club_id;
    money(&mut world, me);
    let free = world.players.iter().filter(|p| p.club_id.is_none() && world.age(&p.person) < 30).map(|p| p.id).collect::<Vec<_>>();
    let mut done = false;
    for target in free {
        let Ok(deal) = market::make_offer(&mut world, &mut c, target, false, Offer::fee(0)) else { continue };
        assert!(market::confirm_loan(&mut world, &mut c, deal).is_err(), "a free transfer is not a loan");
        let id = negotiate::open(&world, &mut c, target, None).unwrap();
        let mut low = c.talk.negotiations.iter().find(|n| n.id == id).unwrap().ask.clone();
        low.wage_weekly /= 4;
        low.signing_bonus = 0;
        let out = negotiate::send(&world, &mut c, id, low).unwrap();
        if out.status != Status::Collapsed {
            continue;
        }
        let d = c.market.deals.iter().find(|d| d.id == deal).unwrap();
        assert_eq!(d.stage, Stage::Collapsed, "the move ends with the talks");
        done = true;
        break;
    }
    assert!(done, "no agent walked out of an insulting offer");
}

#[test]
fn taking_up_a_loan_option_settles_the_parent_clubs_loyalty_bonus() {
    let (_pack, mut world, mut c) = setup(203, 2);
    let me = c.club_id;
    money(&mut world, me);
    let parent = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    let pid = world.squad(parent).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    let today = c.date;
    {
        let k = world.players.iter_mut().find(|x| x.id == pid).unwrap().contract.as_mut().unwrap();
        k.terms.started = Some(Date::new(today.year - 1, today.month, today.day));
        k.expires = Date::new(today.year + 1, today.month, today.day);
        k.terms.loyalty_bonus = 200_000;
    }
    lend(&mut world, pid, me, today.year, LoanClauses::default());
    world.players.iter_mut().find(|x| x.id == pid).unwrap().loan.as_mut().unwrap().option_to_buy = Some(500_000);
    let before = balance(&world, parent);
    market::exercise_option(&mut world, &mut c, pid).unwrap();
    let got = balance(&world, parent) - before;
    // The fee in, about half the loyalty bonus out.
    assert!((380_000..=420_000).contains(&got), "parent's net {got}");
    assert_eq!(world.player(pid).unwrap().contract.as_ref().unwrap().terms.loyalty_bonus, 0);
}

#[test]
fn ai_clubs_renew_key_players_early_and_refusers_are_remembered() {
    let (_pack, mut world, mut c) = setup(204, 2);
    let me = c.club_id;
    let club = world.clubs.iter().find(|x| x.id != me && x.tier == 1).unwrap().id;
    money(&mut world, club);
    let mut best: Vec<(u8, Id)> = world.squad(club).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).map(|p| (p.ability, p.id)).collect();
    best.sort_by(|a, b| b.cmp(a));
    let young: Vec<Id> = best.iter().take(14).map(|x| x.1).filter(|&id| world.player(id).is_some_and(|p| world.age(&p.person) < 30)).collect();
    assert!(young.len() >= 2);
    let (keep, sulk) = (young[0], young[1]);
    let ends = Date::new(c.date.year + 1, 6, 30);
    for id in [keep, sulk] {
        let p = world.players.iter_mut().find(|x| x.id == id).unwrap();
        p.hidden.personality.ambition = 10;
        p.contract.as_mut().unwrap().expires = ends;
    }
    c.talk.moods.insert(sulk, -80);
    let start = c.date;
    for k in 0..40 {
        c.date = start.add_days(k);
        market::ai_renewals(&mut world, &mut c);
    }
    assert!(world.player(keep).unwrap().contract.as_ref().unwrap().expires > ends, "a key player gets a new deal");
    assert_eq!(world.player(sulk).unwrap().contract.as_ref().unwrap().expires, ends);
    assert!(c.market.ai_refused.contains(&sulk), "the refusal is kept until the contract ends");
}

#[test]
fn loan_limits_count_seniors_in_and_out() {
    let (_pack, mut world, mut c) = setup(205, 1);
    let me = c.club_id;
    let year = c.date.year;
    let older = |world: &World, club: Id| -> Vec<Id> {
        let c = world.club(club).unwrap().clone();
        world
            .squad(club)
            .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && world.age(&p.person) > 21 && p.homegrown_at(&c) != Homegrown::ClubTrained)
            .map(|p| p.id)
            .collect()
    };
    // Six seniors in from abroad-free clubs at home: the domestic limit (2) bites first.
    let others: Vec<Id> = world.clubs.iter().filter(|x| x.id != me && x.tier == 2).map(|x| x.id).take(4).collect();
    for (k, &from) in others.iter().take(2).enumerate() {
        let pid = older(&world, from)[k];
        lend(&mut world, pid, me, year, LoanClauses::default());
    }
    let next = older(&world, others[2])[0];
    let err = registration::loan_check(&world, world.player(next).unwrap(), others[2], me).unwrap_err();
    assert!(err.contains("from clubs at home"), "{err}");
    // A youngster does not count.
    let kid = world.squad(others[3]).find(|p| world.age(&p.person) <= 21).map(|p| p.id);
    if let Some(kid) = kid {
        assert!(registration::loan_check(&world, world.player(kid).unwrap(), others[3], me).is_ok());
    }
    // Six out is the most a club may send.
    let mine = older(&world, me);
    for (k, &pid) in mine.iter().take(6).enumerate() {
        lend(&mut world, pid, others[k % 4], year, LoanClauses::default());
    }
    let (_, out, _) = registration::loans_counted(&world, me);
    assert_eq!(out, 6);
    let err = registration::loan_check(&world, world.player(mine[6]).unwrap(), me, others[0]).unwrap_err();
    assert!(err.contains("out on loan"), "{err}");
    let _ = &mut c;
}

#[test]
fn squad_numbers_need_a_contract() {
    let (_pack, mut world, mut c) = setup(206, 2);
    let me = c.club_id;
    let pid = world.squad(me).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    world.players.iter_mut().find(|x| x.id == pid).unwrap().contract = None;
    let args = serde_json::json!({ "player": pid, "number": 44 });
    assert!(registration::run(&mut world, &mut c, "set_number", &args).is_err());
    assert!(world.player(pid).unwrap().contract.is_none(), "no contract is made up for a number");
    registration::run(&mut world, &mut c, "auto_numbers", &serde_json::json!({})).unwrap();
    assert!(world.player(pid).unwrap().contract.is_none());
}

#[test]
fn a_loanee_sits_out_against_his_parent_club_unless_a_fee_lifts_the_ban() {
    let (_pack, mut world, c) = setup(207, 2);
    let me = c.club_id;
    let year = c.date.year;
    let borrower = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    // Our best player, lent to them and barred from facing us.
    let pid = world.squad(me).filter(|p| p.squad == SquadRole::Senior).max_by_key(|p| p.ability).unwrap().id;
    lend(&mut world, pid, borrower, year, LoanClauses::default());
    let picked = |world: &World, vs: Option<(Id, bool)>| {
        let s = sheets::build_sheet_vs(world, &c, borrower, true, vs.map(|(o, l)| (o, l, 0)));
        s.starters.iter().chain(s.bench.iter()).any(|p| p.id == pid)
    };
    assert!(picked(&world, None), "he plays for them against anyone else");
    assert!(!picked(&world, Some((me, true))), "barred against his parent club");
    // Barred in cups only: the league match is fine.
    world.players.iter_mut().find(|x| x.id == pid).unwrap().loan.as_mut().unwrap().clauses.vs_parent = ParentClause::BarredCups;
    assert!(picked(&world, Some((me, true))));
    assert!(!picked(&world, Some((me, false))));
    // A fee lifts the ban for a player in their best eleven they can pay for.
    world.players.iter_mut().find(|x| x.id == pid).unwrap().loan.as_mut().unwrap().clauses.vs_parent_fee = Some(50_000);
    world.clubs.iter_mut().find(|x| x.id == borrower).unwrap().finances.balance = 10_000_000;
    assert!(picked(&world, Some((me, false))));
}

#[test]
fn a_sell_on_share_is_paid_as_each_instalment_is() {
    let (_pack, mut world, mut c) = setup(208, 2);
    let me = c.club_id;
    money(&mut world, me);
    let third = world.clubs.iter().find(|x| x.id != me && x.tier == 3).unwrap().id;
    for cand in world.players.iter().filter(|p| p.club_id.is_some_and(|x| x != me) && p.squad == SquadRole::Senior).map(|p| p.id).collect::<Vec<_>>() {
        let Ok(e) = market::enquire(&world, &c, cand) else { continue };
        if !e.available || !e.interested || e.kind != DealKind::Permanent || e.asking_price < 300_000 {
            continue;
        }
        let seller = world.player(cand).unwrap().club_id.unwrap();
        if seller == third {
            continue;
        }
        c.market.sell_on.insert(cand, (third, 20));
        let fee = e.asking_price * 2;
        let Ok(deal) = market::make_offer(&mut world, &mut c, cand, false, Offer { installments: 3, ..Offer::fee(fee) }) else { continue };
        if c.market.deals.iter().find(|d| d.id == deal).unwrap().stage != Stage::PersonalTerms {
            continue;
        }
        let before = balance(&world, third);
        let id = negotiate::open(&world, &mut c, cand, None).unwrap();
        let ask = c.talk.negotiations.iter().find(|n| n.id == id).unwrap().ask.clone();
        if negotiate::send(&world, &mut c, id, ask).unwrap().status != Status::Agreed {
            continue;
        }
        negotiate::sign(&mut world, &mut c, id).unwrap();
        if c.market.deals.iter().find(|d| d.id == deal).unwrap().stage != Stage::Done {
            continue;
        }
        let first = fee - fee / 3 * 2;
        assert_eq!(balance(&world, third) - before, first * 20 / 100, "only the first part's share now");
        let later: Vec<_> = c.market.installments.iter().filter(|i| i.to == seller && i.from == me).collect();
        assert_eq!(later.len(), 2);
        assert!(later.iter().all(|i| i.sell_on == Some((third, 20))));
        return;
    }
    panic!("no instalment sale went through");
}

#[test]
fn permit_appeals_belong_to_the_career_club_and_the_eu_list_is_whole() {
    let (_pack, mut world, mut c) = setup(209, 1);
    let me = c.club_id;
    let rival = world.clubs.iter().find(|x| x.id != me && x.tier == 1).unwrap().id;
    // A young free agent from abroad, unknown and not good enough for the division.
    let refused = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != me && x != rival) && world.age(&p.person) > 23).unwrap().id;
    {
        let p = world.players.iter_mut().find(|x| x.id == refused).unwrap();
        p.club_id = None;
        p.contract = None;
        p.person.nationality = "BRA".into();
        p.person.identity.other_nationalities.clear();
        p.caps = 0;
        p.ability = 40;
        p.reputation.world = 0;
    }
    assert!(matches!(registration::permit(&world, &c, me, world.player(refused).unwrap()), registration::Permit::Refused(_)));
    c.extra.registration.appeals.insert(refused, true);
    let p = world.player(refused).unwrap();
    assert!(matches!(registration::permit(&world, &c, me, p), registration::Permit::Granted(_)));
    assert!(matches!(registration::permit(&world, &c, rival, p), registration::Permit::Refused(_)), "our appeal is not theirs");

    for code in ["GRE", "CZE", "HUN", "ROU", "SVK", "CYP"] {
        if let Some(n) = world.nations.iter().find(|n| n.code == code) {
            assert!(!n.record.profile.rules.work_permit, "{code} is in the EU");
            assert_eq!(n.record.profile.rules.bloc.as_deref(), Some("European Union"));
        }
    }
    // A save filled with the old list catches up on load.
    if let Some(n) = world.nations.iter_mut().find(|n| n.code == "GRE") {
        let r = &mut n.record.profile.rules;
        r.work_permit = true;
        r.permit_threshold = 60;
        r.bloc = None;
        fsw_core::database::fill_world(&mut world);
        let n = world.nations.iter().find(|n| n.code == "GRE").unwrap();
        assert!(!n.record.profile.rules.work_permit);
    }
}

#[test]
fn in_january_an_expiring_player_can_be_bought_now_or_signed_for_the_summer() {
    let (_pack, mut world, mut c) = setup(210, 1);
    let me = c.club_id;
    money(&mut world, me);
    c.date = Date::new(c.date.year + 1, 1, 10);
    let ends = Date::new(c.date.year, 6, 30);
    // A player at a club abroad (England's pack has none, so one moves), in his last six months.
    let abroad = world.clubs.iter().find(|x| x.tier == 3).unwrap().id;
    world.clubs.iter_mut().find(|x| x.id == abroad).unwrap().nation = "FRA".into();
    let pid = world.squad(abroad).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).map(|p| p.id).unwrap();
    {
        let p = world.players.iter_mut().find(|x| x.id == pid).unwrap();
        p.contract.as_mut().unwrap().expires = ends;
        p.caps = 20;
    }
    let e = market::enquire(&world, &c, pid).unwrap();
    assert_eq!(e.kind, DealKind::PreContract);
    let fee = e.fee_now.expect("a fee now is on offer in the window");
    assert!(fee > 0);
    if e.interested {
        let deal = market::make_offer(&mut world, &mut c, pid, false, Offer::fee(fee)).unwrap();
        assert_eq!(c.market.deals.iter().find(|d| d.id == deal).unwrap().kind, DealKind::Permanent);
    }
}
