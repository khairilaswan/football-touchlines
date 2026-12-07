//! Integration tests for realistic AI transfer targeting, structured bidding,
//! rivalry/FFP/deadline pricing, bidding wars, and NPC transfer reactions.

use fsw_core::career::market::{self, Answer, ClubIdentity, Deal, DealKind, Offer, Stage};
use fsw_core::career::scouting;
use fsw_core::career::{self, dynamics, Career, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Id, Position, SquadRole, World};
use fsw_core::talk::{initiative, Who};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (pack, world, career)
}

#[test]
fn rivalry_markup_ffp_firesale_and_deadline_pricing() {
    let (_pack, mut world, mut c) = setup(201, 2);
    let me = c.club_id;
    let seller = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    let pid = world.squad(seller).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    let p = world.player(pid).unwrap().clone();

    // Baseline asking price vs rivalry markup (+30%).
    let base_for = market::asking_price_for(&world, &c, &p, me);
    world.clubs.iter_mut().find(|x| x.id == seller).unwrap().rival_ids.push(me);
    let rival_for = market::asking_price_for(&world, &c, &p, me);
    assert!(rival_for > base_for * 115 / 100, "rival markup should significantly lift asking price ({base_for} -> {rival_for})");
    world.clubs.iter_mut().find(|x| x.id == seller).unwrap().rival_ids.retain(|&id| id != me);

    // FFP-stressed AI seller discounts asking price.
    let pre_ffp = market::asking_price(&world, &c, &p);
    c.extra.fairplay.embargoes.insert(seller, c.date.add_days(90));
    let ffp_price = market::asking_price(&world, &c, &p);
    assert!(ffp_price < pre_ffp, "FFP-stressed club should sell at a fire-sale discount ({pre_ffp} -> {ffp_price})");
    c.extra.fairplay.embargoes.remove(&seller);

    // Deadline Day: listed player discounted, unlisted starter carries panic premium.
    c.date = Date::new(c.season.year, 8, 10);
    let mid_window_price = market::asking_price(&world, &c, &p);
    c.date = Date::new(c.season.year, 8, 31);
    let deadline_unlisted = market::asking_price(&world, &c, &p);
    c.market.listed.insert(pid);
    let deadline_listed = market::asking_price(&world, &c, &p);
    assert!(deadline_listed < deadline_unlisted, "listed player should be cheaper than unlisted on deadline day");
    // Unlisted top-11 starter gets a panic bump compared to mid-window.
    c.market.listed.remove(&pid);
    let best_id = world
        .squad(seller)
        .filter(|q| q.squad == SquadRole::Senior)
        .max_by_key(|q| q.ability)
        .unwrap()
        .id;
    let best = world.player(best_id).unwrap().clone();
    c.date = Date::new(c.season.year, 8, 10);
    let star_mid = market::asking_price(&world, &c, &best);
    c.date = Date::new(c.season.year, 8, 31);
    let star_dl = market::asking_price(&world, &c, &best);
    assert!(star_dl > star_mid, "unlisted starter should carry a deadline-day panic premium ({star_mid} -> {star_dl})");
    let _ = mid_window_price;
}

#[test]
fn rejected_bid_turns_head_triggers_walkin_and_queues_escalation() {
    let (_pack, mut world, mut c) = setup(202, 2);
    let me = c.club_id;
    let big_buyer = world.clubs.iter().filter(|x| x.id != me && x.tier == 1).max_by_key(|x| x.reputation).unwrap().id;
    world.clubs.iter_mut().find(|x| x.id == big_buyer).unwrap().finances.transfer_budget = 80_000_000;
    world.clubs.iter_mut().find(|x| x.id == big_buyer).unwrap().finances.wage_budget_weekly += 500_000;

    // Pick our best senior player and make him ambitious.
    let pid = world.squad(me).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).max_by_key(|p| p.ability).unwrap().id;
    {
        let p = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        p.hidden.personality.ambition = 85;
        p.hidden.personality.controversy = 70;
    }
    let pname = world.player(pid).unwrap().person.full_name();
    let asking = market::asking_price(&world, &c, world.player(pid).unwrap());
    let opening = (asking * 75 / 100).max(100_000);
    c.date = Date::new(c.season.year, 8, 5);

    // Inject an incoming AwaitingUser bid from the big club.
    let deal_id = c.market.next_deal_id;
    c.market.next_deal_id += 1;
    c.market.deals.push(Deal {
        id: deal_id,
        player_id: pid,
        player_name: pname.clone(),
        from: Some(me),
        to: big_buyer,
        kind: DealKind::Permanent,
        offer: Offer::fee(opening),
        counter: None,
        demand: None,
        terms: None,
        agent_fee: 0,
        stage: Stage::AwaitingUser,
        rounds: 0,
        terms_rounds: 0,
        created: c.date,
        updated: c.date,
        completes: None,
        note: String::new(),
        ai_next: None,
        bonuses: None,
        stalls: 0,
        preagreed: false,
    });

    let mood_before = c.talk.mood(pid);
    market::answer_bid(&mut world, &mut c, deal_id, Answer::Reject, None).unwrap();

    // 1. Mood dropped & head_turned recorded.
    assert!(c.talk.mood(pid) < mood_before, "rejecting a bigger club's bid should hurt mood");
    assert!(c.market.head_turned.contains_key(&pid), "head_turned state should be set");

    // 2. Dynamics happiness factors surface the rejected bid.
    let dv = dynamics::view(&world, &c);
    let pf = dv.players.iter().find(|x| x.id == pid).unwrap();
    assert!(pf.factors.iter().any(|f| f.key == "head_turned"), "dynamics should show Transfer interest factor");

    // 3. Player walked to the manager's office door.
    assert!(initiative::walk_ins(&c).contains(&Who::Player(pid)), "unsettled player should walk in to talk");

    // 4. Follow-up escalated bid queued and arrives when due.
    assert!(!c.market.follow_ups.is_empty(), "buyer with headroom should queue a follow-up bid");
    let due = c.market.follow_ups[0].due;
    c.date = due;
    market::daily(&mut world, &mut c);
    let escalated = c.market.deals.iter().find(|d| d.id != deal_id && d.player_id == pid && d.to == big_buyer && d.stage == Stage::AwaitingUser);
    assert!(escalated.is_some(), "buyer should return with an improved offer on due date");
    assert!(escalated.unwrap().offer.fee > opening, "escalated bid should exceed rejected opening bid");
}

#[test]
fn loyal_happy_player_pushes_back_on_accepted_bid() {
    let (_pack, mut world, mut c) = setup(203, 1);
    let me = c.club_id;
    let smaller = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    let pid = world.squad(me).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;
    {
        let p = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        p.hidden.personality.loyalty = 85;
    }
    c.talk.moods.insert(pid, 30);
    let pname = world.player(pid).unwrap().person.full_name();
    let deal_id = c.market.next_deal_id;
    c.market.next_deal_id += 1;
    c.market.deals.push(Deal {
        id: deal_id,
        player_id: pid,
        player_name: pname,
        from: Some(me),
        to: smaller,
        kind: DealKind::Permanent,
        offer: Offer::fee(2_000_000),
        counter: None,
        demand: None,
        terms: None,
        agent_fee: 0,
        stage: Stage::AwaitingUser,
        rounds: 0,
        terms_rounds: 0,
        created: c.date,
        updated: c.date,
        completes: None,
        note: String::new(),
        ai_next: None,
        bonuses: None,
        stalls: 0,
        preagreed: false,
    });

    market::answer_bid(&mut world, &mut c, deal_id, Answer::Accept, None).unwrap();
    let d = c.market.deals.iter().find(|x| x.id == deal_id).unwrap();
    assert_eq!(d.stage, Stage::Collapsed, "happy loyal player should refuse to be pushed out to a smaller club");
    assert_eq!(world.player(pid).unwrap().club_id, Some(me), "player remains at club");
    assert!(initiative::walk_ins(&c).contains(&Who::Player(pid)), "player confronts manager at the office door");
}

#[test]
fn club_identities_and_two_way_scouting_intel() {
    let (_pack, mut world, mut c) = setup(204, 2);
    let me = c.club_id;

    // Verify club_identity spans multiple distinct archetypes across the world.
    let ids: std::collections::HashSet<String> = world.clubs.iter().map(|cl| format!("{:?}", market::club_identity(&world, cl.id))).collect();
    assert!(ids.len() >= 2, "world should contain diverse club recruitment identities: {ids:?}");

    // Reverse scouting: an AI club puts our best player on its shortlist.
    let star_id = world.squad(me).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).max_by_key(|p| p.ability).unwrap().id;
    let giant = world.clubs.iter().filter(|x| x.id != me && x.tier == 1).max_by_key(|x| x.reputation).unwrap().id;
    c.market.ai_shortlists.insert(giant, (c.date, vec![star_id]));

    // Undervalued release clause on our star.
    if let Some(p) = world.players.iter_mut().find(|p| p.id == star_id) {
        if let Some(con) = p.contract.as_mut() {
            con.release_clause = Some((p.value / 2).max(50_000));
        }
    }

    // Move to a Tuesday (weekday == 2) when scouting intel runs.
    while c.date.weekday() != 2 {
        c.date = c.date.add_days(1);
    }
    scouting::daily(&mut world, &mut c);

    assert!(
        c.scouting.intel.iter().any(|i| i.player == Some(star_id) && i.title.contains("scouts spotted watching")),
        "reverse scouting alert should warn when a rival shortlists our player"
    );
    assert!(
        c.scouting.intel.iter().any(|i| i.player == Some(star_id) && i.title.contains("Release clause warning")),
        "chief scout should warn about an undervalued release clause on our key player"
    );
    let _ = (ClubIdentity::Developer, Position::ST, Id::default());
}

#[test]
fn positional_competitor_signing_unsettles_incumbent_and_domino_need_fires() {
    let (_pack, mut world, mut c) = setup(205, 2);
    let me = c.club_id;
    c.date = Date::new(c.season.year, 8, 5);
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.transfer_budget = 60_000_000;
    world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances.wage_budget_weekly += 500_000;

    // Pick our starting striker and ensure he is ambitious and healthy.
    let incumbent_id = world
        .squad(me)
        .filter(|p| p.squad == SquadRole::Senior && p.position == Position::ST && p.loan.is_none())
        .max_by_key(|p| p.ability)
        .unwrap()
        .id;
    let inc_ability = world.player(incumbent_id).unwrap().ability;
    {
        let p = world.players.iter_mut().find(|p| p.id == incumbent_id).unwrap();
        p.hidden.personality.ambition = 80;
    }

    // Find an external striker at another club who is stronger than our incumbent.
    let seller = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    let target_id = world
        .squad(seller)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none())
        .max_by_key(|p| p.ability)
        .unwrap()
        .id;
    {
        let p = world.players.iter_mut().find(|p| p.id == target_id).unwrap();
        p.position = Position::ST;
        p.ability = inc_ability.saturating_add(6).min(95);
        p.hidden.injury_proneness = 0; // avoid random medical fail
    }
    world.clubs.iter_mut().find(|x| x.id == seller).unwrap().reputation = 30;
    let ask = market::enquire(&world, &c, target_id).unwrap().asking_price;
    let deal_id = market::make_offer(&mut world, &mut c, target_id, false, Offer::fee(ask)).unwrap();
    let dem = c.market.deals.iter().find(|d| d.id == deal_id).unwrap().demand.clone().unwrap();
    let inc_mood_before = c.talk.mood(incumbent_id);

    market::sign_personal_terms(&mut world, &mut c, deal_id, dem).unwrap();
    assert_eq!(world.player(target_id).unwrap().club_id, Some(me), "target should join our club");

    // 1. Displaced incumbent loses mood and gets rival_signed factor in dynamics.
    assert!(c.talk.mood(incumbent_id) < inc_mood_before, "incumbent starter should lose mood when stronger rival arrives");
    assert!(c.market.rival_signed.contains_key(&incumbent_id), "rival_signed state should be recorded");
    let dv = dynamics::view(&world, &c);
    let pf = dv.players.iter().find(|x| x.id == incumbent_id).unwrap();
    assert!(pf.factors.iter().any(|f| f.key == "rival_signed"), "dynamics should show New competition factor");

    // 2. Selling AI club gets a domino replacement need for ST.
    assert!(
        c.market.pending_needs.get(&seller).is_some_and(|v| v.iter().any(|(pos, _)| *pos == Position::ST)),
        "selling AI club should queue an immediate domino replacement need at ST"
    );
}

#[test]
fn recent_arrival_reluctance_and_unhappy_step_down_in_player_interest() {
    let (_pack, mut world, mut c) = setup(206, 2);
    let me = c.club_id;
    let other = world.clubs.iter().find(|x| x.id != me && x.tier == 2).unwrap().id;
    let pid = world.squad(other).find(|p| p.squad == SquadRole::Senior && p.loan.is_none()).unwrap().id;

    // Player who signed 10 days ago at a similar-reputation club wants to settle in.
    let my_rep = world.club(me).unwrap().reputation;
    world.clubs.iter_mut().find(|x| x.id == other).unwrap().reputation = my_rep;
    if let Some(p) = world.players.iter_mut().find(|p| p.id == pid) {
        if let Some(con) = p.contract.as_mut() {
            con.terms.started = Some(c.date.add_days(-10));
        }
    }
    let e_recent = market::enquire(&world, &c, pid).unwrap();
    assert!(!e_recent.interested, "recently joined happy player should refuse an immediate sideways move");
    assert!(e_recent.interest_note.contains("recently joined"), "reason should mention recent arrival");

    // If transfer-listed or deeply unhappy, he becomes open to moving!
    c.market.listed.insert(pid);
    let e_listed = market::enquire(&world, &c, pid).unwrap();
    assert!(e_listed.interested, "transfer-listed player should be open to talking even if recently arrived");
}

#[test]
fn ai_window_trades_structured_deals_and_books_balance() {
    let (_pack, mut world, mut c) = setup(207, 3);
    let start_bal: std::collections::BTreeMap<Id, i64> = world.clubs.iter().map(|cl| (cl.id, cl.finances.balance)).collect();
    c.date = Date::new(c.season.year, 7, 1);

    // Simulate all 62 days of the summer window through market::daily.
    for _ in 0..62 {
        market::daily(&mut world, &mut c);
        c.date = c.date.add_days(1);
    }

    // 1. Every pound moved matches every club's ledger.
    for club in &world.clubs {
        let led = &c.clubs[&club.id].ledger;
        let delta = club.finances.balance - start_bal[&club.id];
        assert_eq!(delta, led.income() - led.expenses(), "{} books do not balance", club.name);
        let seniors = world.squad(club.id).filter(|p| p.squad == SquadRole::Senior).count();
        assert!(club.id == c.club_id || seniors <= market::MAX_SENIORS(), "{} exceeded MAX_SENIORS ({seniors})", club.name);
    }

    // 2. Healthy AI transfer activity across permanent, free, and loan deals.
    let permanent = c.market.history.iter().filter(|n| n.kind == DealKind::Permanent).count();
    let free = c.market.history.iter().filter(|n| n.kind == DealKind::Free).count();
    let loans = c.market.history.iter().filter(|n| n.kind == DealKind::Loan).count();
    assert!(permanent >= 10, "expected >=10 AI permanent moves, got {permanent}");
    assert!(free >= 5, "expected >=5 AI free signings, got {free}");
    assert!(loans >= 1, "expected >=1 AI loans, got {loans}");

    // 3. AI clubs maintain persistent shortlists and use structured offers (instalments / sell-on / loan options).
    assert!(!c.market.ai_shortlists.is_empty(), "AI clubs should populate persistent shortlists");
    let structured = c
        .market
        .deals
        .iter()
        .any(|d| d.offer.installments > 1 || d.offer.sell_on_pct > 0 || d.offer.option_to_buy.is_some());
    assert!(structured, "AI clubs should generate structured deals (instalments, sell-on, or loan buy options)");
}


