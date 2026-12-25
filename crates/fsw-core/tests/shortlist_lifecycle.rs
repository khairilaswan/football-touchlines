//! Regression tests for shortlist validation, AI-vs-user transfer lifecycle,
//! stale-ID count alignment, and PlayerProfile shortlisted state.

use fsw_core::career::market::{self, Deal, DealKind, Offer, Role, Stage, Terms};
use fsw_core::career::scouting::view as scout_view;
use fsw_core::career::{self, view, Career, Seat};
use fsw_core::model::{Id, World};
use fsw_core::{generate, Pack};

fn setup() -> (Pack, World, Career, Id) {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    career::intl::setup(&mut world, &mut career, &pack);
    (pack, world, career, club)
}

#[test]
fn toggle_shortlist_validates_sacked_seat_existence_and_own_players() {
    let (_pack, world, mut career, club) = setup();
    let own_pid = world.players.iter().find(|p| p.club_id == Some(club)).unwrap().id;
    let ext_pid = world.players.iter().find(|p| p.club_id != Some(club) && p.club_id.is_some()).unwrap().id;

    // Own player rejected.
    assert!(market::toggle_shortlist(&world, &mut career, own_pid).is_err());
    assert!(!career.market.shortlist.contains(&own_pid));

    // Unknown player rejected.
    assert!(market::toggle_shortlist(&world, &mut career, u32::MAX - 7).is_err());

    // Valid external player adds then removes cleanly.
    assert_eq!(market::toggle_shortlist(&world, &mut career, ext_pid), Ok(true));
    assert!(career.market.shortlist.contains(&ext_pid));
    assert!(view::player_profile(&world, &career, ext_pid).unwrap().shortlisted);
    assert!(!view::player_profile(&world, &career, own_pid).unwrap().shortlisted);

    assert_eq!(market::toggle_shortlist(&world, &mut career, ext_pid), Ok(false));
    assert!(!career.market.shortlist.contains(&ext_pid));
    assert!(!view::player_profile(&world, &career, ext_pid).unwrap().shortlisted);

    // Owner-only seat (no trades permission) rejected.
    career.seat = Seat::club(true, false);
    assert!(market::toggle_shortlist(&world, &mut career, ext_pid).is_err());

    // Sacked manager rejected.
    career.seat = Seat::club(false, true);
    career.sacked = true;
    assert!(market::toggle_shortlist(&world, &mut career, ext_pid).is_err());
}

#[test]
fn shortlist_counts_ignore_stale_retired_and_own_player_ids() {
    let (_pack, world, mut career, club) = setup();
    let own_pid = world.players.iter().find(|p| p.club_id == Some(club)).unwrap().id;
    let ext_pid = world.players.iter().find(|p| p.club_id != Some(club) && p.club_id.is_some()).unwrap().id;

    // Inject valid target + stale retired ID + own player ID (simulating legacy save drift).
    career.market.shortlist = vec![ext_pid, u32::MAX - 42, own_pid];

    let rows = scout_view::shortlist(&world, &career);
    let counts = scout_view::counts(&world, &career);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].row.player.id, ext_pid);
    assert_eq!(counts.shortlist, rows.len(), "counts.shortlist must match rendered shortlist rows");
}

fn agreed_deal(id: u32, player_id: Id, player_name: String, from: Option<Id>, to: Id, fee: i64, wage: i64, today: fsw_core::date::Date) -> Deal {
    Deal {
        id,
        player_id,
        player_name,
        from,
        to,
        kind: DealKind::Permanent,
        offer: Offer::fee(fee),
        counter: None,
        demand: None,
        terms: Some(Terms {
            wage_weekly: wage,
            years: 3,
            signing_bonus: 0,
            release_clause: None,
            relegation_release: None,
            appearance_bonus: 0,
            goal_bonus: 0,
            role: Role::Regular,
        }),
        agent_fee: 0,
        stage: Stage::Agreed,
        rounds: 1,
        terms_rounds: 1,
        created: today,
        updated: today,
        completes: Some(today),
        note: String::new(),
        ai_next: None,
        bonuses: None,
        preagreed: false,
        stalls: 0,
    }
}

#[test]
fn ai_transfer_keeps_player_on_shortlist_and_notifies_while_user_signing_evicts() {
    let (_pack, mut world, mut career, club) = setup();
    let ai_buyer = world.clubs.iter().find(|c| c.id != club && c.tier == 1).unwrap().id;
    let target = world
        .players
        .iter()
        .find(|p| p.club_id.is_some_and(|cid| cid != club && cid != ai_buyer) && p.loan.is_none())
        .unwrap()
        .id;
    let target_name = world.player(target).unwrap().person.full_name();
    let seller = world.player(target).unwrap().club_id;

    market::toggle_shortlist(&world, &mut career, target).unwrap();
    let inbox_before = career.inbox.len();

    // Ensure AI buyer can pay and complete the deal on today's tick.
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == ai_buyer) {
        c.finances.balance = c.finances.balance.max(20_000_000);
        c.finances.transfer_budget = c.finances.transfer_budget.max(20_000_000);
    }
    let deal_id = career.market.next_deal_id.max(1);
    career.market.next_deal_id = deal_id + 1;
    career.market.deals.push(agreed_deal(deal_id, target, target_name.clone(), seller, ai_buyer, 1_500_000, 15_000, career.date));
    market::daily(&mut world, &mut career);

    assert_eq!(world.player(target).unwrap().club_id, Some(ai_buyer), "AI deal should have completed");
    assert!(
        career.market.shortlist.contains(&target),
        "AI-to-AI transfer must NOT silently evict target from user shortlist"
    );
    assert!(
        career.inbox.iter().skip(inbox_before).any(|m| m.subject == "Shortlisted player moved"),
        "user should receive inbox notification when shortlisted player moves to an AI club"
    );

    // Now simulate the USER'S club signing the same shortlisted player -> should evict!
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance = c.finances.balance.max(20_000_000);
        c.finances.transfer_budget = c.finances.transfer_budget.max(20_000_000);
    }
    let deal_id2 = career.market.next_deal_id;
    career.market.next_deal_id = deal_id2 + 1;
    career.market.deals.push(agreed_deal(deal_id2, target, target_name, Some(ai_buyer), club, 2_000_000, 20_000, career.date));
    market::daily(&mut world, &mut career);

    assert_eq!(world.player(target).unwrap().club_id, Some(club), "user deal should have completed");
    assert!(
        !career.market.shortlist.contains(&target),
        "signing the player to our own club must remove him from the shortlist"
    );
}
