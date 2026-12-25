//! Regression tests for PR 8 structured shortlists: legacy hydration, named
//! lists CRUD, priority/notes/expiry, bulk actions, proactive alerts, and
//! keep-scouted upkeep.

use fsw_core::career::market::{Deal, DealKind, Offer, Stage};
use fsw_core::career::shortlist::{self, EntryPatch, Priority, DEFAULT_LIST_ID};
use fsw_core::career::{self, Career, Seat};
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

fn external_players(world: &World, club: Id, count: usize) -> Vec<Id> {
    world
        .players
        .iter()
        .filter(|p| p.club_id.is_some_and(|cid| cid != club) && p.loan.is_none())
        .take(count)
        .map(|p| p.id)
        .collect()
}

#[test]
fn legacy_flat_shortlist_hydrates_and_named_lists_crud_works() {
    let (_pack, world, mut career, club) = setup();
    let targets = external_players(&world, club, 2);
    // Simulate a legacy save with only career.market.shortlist populated.
    career.market.shortlist = targets.clone();
    assert!(career.market.shortlists.lists.is_empty());

    let v0 = shortlist::view(&world, &career);
    assert_eq!(v0.lists.len(), 1);
    assert_eq!(v0.lists[0].id, DEFAULT_LIST_ID);
    assert_eq!(v0.items.len(), 2);
    assert!(v0.items.iter().all(|i| i.lists == vec![DEFAULT_LIST_ID] && i.priority == Priority::Medium));

    // Create, validate duplicates/empty, rename, assign, and delete custom list.
    assert!(shortlist::create_list(&world, &mut career, "   ").is_err());
    let custom = shortlist::create_list(&world, &mut career, "Summer CBs").unwrap();
    assert!(shortlist::create_list(&world, &mut career, "summer cbs").is_err(), "duplicate case-insensitive name rejected");
    shortlist::rename_list(&world, &mut career, custom.id, "Left-Footed CBs").unwrap();
    assert_eq!(career.market.shortlists.lists.iter().find(|l| l.id == custom.id).unwrap().name, "Left-Footed CBs");

    // Move first player exclusively to custom list, then delete custom list -> falls back to Main.
    shortlist::update_entry(
        &world,
        &mut career,
        targets[0],
        EntryPatch { lists: Some(vec![custom.id]), ..Default::default() },
    )
    .unwrap();
    assert_eq!(career.market.shortlists.entries[&targets[0]].lists, vec![custom.id]);

    assert!(shortlist::delete_list(&world, &mut career, DEFAULT_LIST_ID).is_err(), "Main list cannot be deleted");
    shortlist::delete_list(&world, &mut career, custom.id).unwrap();
    assert_eq!(
        career.market.shortlists.entries[&targets[0]].lists,
        vec![DEFAULT_LIST_ID],
        "deleting a custom list must preserve players by falling back to Main"
    );
    assert!(career.market.shortlist.contains(&targets[0]));
}

#[test]
fn entry_updates_priority_sorting_and_bulk_actions_stay_synced() {
    let (_pack, world, mut career, club) = setup();
    let targets = external_players(&world, club, 3);
    let list2 = shortlist::create_list(&world, &mut career, "Winter Targets").unwrap();

    shortlist::update_entry(
        &world,
        &mut career,
        targets[0],
        EntryPatch {
            priority: Some(Priority::Watch),
            note: Some("  Monitor form  ".into()),
            expiry_days: Some(30),
            keep_scouted: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    shortlist::update_entry(
        &world,
        &mut career,
        targets[1],
        EntryPatch { priority: Some(Priority::High), note: Some("Priority #1".into()), ..Default::default() },
    )
    .unwrap();
    shortlist::update_entry(&world, &mut career, targets[2], EntryPatch::default()).unwrap();

    let v = shortlist::view(&world, &career);
    assert_eq!(v.items.len(), 3);
    assert_eq!(v.items[0].row.row.player.id, targets[1], "High priority sorts first");
    assert_eq!(v.items[0].priority, Priority::High);
    assert_eq!(v.items[0].note, "Priority #1");
    let watch_item = v.items.iter().find(|i| i.row.row.player.id == targets[0]).unwrap();
    assert_eq!(watch_item.note, "Monitor form");
    assert_eq!(watch_item.until, Some(career.date.add_days(30)));
    assert!(watch_item.keep_scouted);

    // Bulk assign list, priority, scout, and remove.
    assert_eq!(shortlist::bulk_set_list(&world, &mut career, &targets, list2.id, true).unwrap(), 3);
    assert!(targets.iter().all(|id| career.market.shortlists.entries[id].lists.contains(&list2.id)));

    assert_eq!(shortlist::bulk_set_priority(&world, &mut career, &[targets[0], targets[2]], Priority::High).unwrap(), 2);
    assert!(targets.iter().all(|id| career.market.shortlists.entries[id].priority == Priority::High));

    let scout_res = shortlist::bulk_scout(&world, &mut career, &[targets[0], targets[1]]).unwrap();
    assert_eq!(scout_res.started, 2);

    assert_eq!(shortlist::bulk_remove(&world, &mut career, &[targets[0], targets[2]]).unwrap(), 2);
    assert_eq!(career.market.shortlist, vec![targets[1]]);
    assert_eq!(career.market.shortlists.entries.len(), 1);
    assert!(career.market.shortlists.entries.contains_key(&targets[1]));
}

#[test]
fn daily_expiry_and_proactive_alerts_dedupe_cleanly() {
    let (_pack, mut world, mut career, club) = setup();
    let targets = external_players(&world, club, 2);
    let expiring_target = targets[0];
    let alert_target = targets[1];

    shortlist::update_entry(&world, &mut career, expiring_target, EntryPatch::default()).unwrap();
    career.market.shortlists.entries.get_mut(&expiring_target).unwrap().until = Some(career.date.add_days(-1));

    shortlist::update_entry(&world, &mut career, alert_target, EntryPatch::default()).unwrap();

    // Trigger external bid, expiring contract (120 days), transfer list, and long injury.
    let ai_buyer = world.clubs.iter().find(|c| c.id != club && c.id != world.player(alert_target).unwrap().club_id.unwrap()).unwrap().id;
    let p_name = world.player(alert_target).unwrap().person.full_name();
    let seller = world.player(alert_target).unwrap().club_id;
    let deal_id = career.market.next_deal_id.max(1);
    career.market.next_deal_id = deal_id + 1;
    career.market.deals.push(Deal {
        id: deal_id,
        player_id: alert_target,
        player_name: p_name,
        from: seller,
        to: ai_buyer,
        kind: DealKind::Permanent,
        offer: Offer::fee(1_000_000),
        counter: None,
        demand: None,
        terms: None,
        agent_fee: 0,
        stage: Stage::ClubTalks,
        rounds: 1,
        terms_rounds: 0,
        created: career.date,
        updated: career.date,
        completes: None,
        note: String::new(),
        ai_next: None,
        bonuses: None,
        preagreed: false,
        stalls: 0,
    });
    if let Some(c) = world.players.iter_mut().find(|p| p.id == alert_target).unwrap().contract.as_mut() {
        c.expires = career.date.add_days(120);
    }
    career.market.listed.insert(alert_target);
    career.players.entry(alert_target).or_default().injury_days = 35;

    let inbox_start = career.inbox.len();
    shortlist::daily(&world, &mut career);

    // Expired player removed & notified.
    assert!(!career.market.shortlist.contains(&expiring_target));
    assert!(!career.market.shortlists.entries.contains_key(&expiring_target));
    let subjects: Vec<String> = career.inbox.iter().skip(inbox_start).map(|m| m.subject.clone()).collect();
    assert!(subjects.iter().any(|s| s == "Shortlist entries expired"), "got {subjects:?}");
    assert!(subjects.iter().any(|s| s == "Bid made for shortlisted player"), "got {subjects:?}");
    assert!(subjects.iter().any(|s| s == "Shortlisted player's contract expiring"), "got {subjects:?}");
    assert!(subjects.iter().any(|s| s == "Shortlisted player transfer-listed"), "got {subjects:?}");
    assert!(!subjects.iter().any(|s| s == "Shortlisted player back from injury"), "still injured");

    // Running daily() again on the same state must NOT duplicate any alerts.
    let inbox_after_first = career.inbox.len();
    shortlist::daily(&world, &mut career);
    assert_eq!(career.inbox.len(), inbox_after_first, "alerts must not spam on subsequent days");

    // Now player recovers from the long injury -> fires recovery alert once.
    career.players.entry(alert_target).or_default().injury_days = 0;
    shortlist::daily(&world, &mut career);
    assert!(
        career.inbox.iter().skip(inbox_after_first).any(|m| m.subject == "Shortlisted player back from injury"),
        "recovery from >=28d injury should alert once"
    );
    let inbox_after_recovery = career.inbox.len();
    shortlist::daily(&world, &mut career);
    assert_eq!(career.inbox.len(), inbox_after_recovery, "recovery alert must not repeat");
}

#[test]
fn keep_scouted_auto_refreshes_on_monday() {
    let (_pack, world, mut career, club) = setup();
    let home = world.club(club).unwrap().nation.clone();
    let target = world
        .players
        .iter()
        .find(|p| {
            p.club_id.is_some_and(|cid| cid != club && world.club(cid).is_some_and(|c| c.nation == home))
                && p.loan.is_none()
        })
        .unwrap()
        .id;

    // Move date to the next Monday.
    while career.date.weekday() != 0 {
        career.date = career.date.add_days(1);
    }
    career.recruit.knowledge.insert(target, 20);
    career.market.scouting.retain(|r| r.player_id != target);

    shortlist::update_entry(
        &world,
        &mut career,
        target,
        EntryPatch { keep_scouted: Some(true), ..Default::default() },
    )
    .unwrap();

    shortlist::daily(&world, &mut career);
    assert!(
        career.market.scouting.iter().any(|r| r.player_id == target && r.ready > career.date),
        "keep_scouted should start a scout refresh on Monday when knowledge < 85"
    );
}
