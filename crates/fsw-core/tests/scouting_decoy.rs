//! Regression tests for the reworked decoy system: target/decoy separation,
//! active cap, cooldown, backfire roll, target-scoped rival logic, and legacy save compat.

use fsw_core::career::scouting::{intel, network, Decoy, Rival};
use fsw_core::career::{self, Career, Seat};
use fsw_core::model::{Id, World};
use fsw_core::{generate, Pack};

fn setup() -> (World, Career, Id) {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    network::ensure(&world, &mut career);
    (world, career, club)
}

#[test]
fn decoy_candidates_excludes_self_own_squad_and_shortlist() {
    let (world, mut c, club) = setup();
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club)).unwrap().id;
    let first_pass = intel::decoy_candidates(&world, &c, target);
    assert!(!first_pass.is_empty(), "should find plausible decoys");
    assert!(first_pass.len() <= 5);
    for cand in &first_pass {
        assert_ne!(cand.id, target);
        let p = world.player(cand.id).unwrap();
        assert!(p.club_id.is_some() && p.club_id != Some(club));
    }
    // Shortlisting the top candidate excludes him from future decoy suggestions.
    let top_id = first_pass[0].id;
    c.market.shortlist.push(top_id);
    let second_pass = intel::decoy_candidates(&world, &c, target);
    assert!(!second_pass.iter().any(|x| x.id == top_id), "shortlisted players should not be suggested as decoys");
}

#[test]
fn decoy_heats_decoy_not_target_and_enforces_cap_cooldown_and_backfire() {
    let (world, base_c, club) = setup();
    let targets: Vec<Id> = world.players.iter().filter(|p| p.club_id.is_some_and(|x| x != club)).take(5).map(|p| p.id).collect();
    let target = targets[0];
    let other_target = targets[1];
    let cands = intel::decoy_candidates(&world, &base_c, target);
    let decoy_id = cands[0].id;

    // Rejects using the target himself as the decoy.
    {
        let mut c = base_c.clone();
        assert!(intel::decoy(&world, &mut c, target, Some(target)).is_err());
    }

    // Find a seed where decoy succeeds and a seed where it backfires (verifying both paths deterministically).
    let mut saw_success = false;
    let mut saw_backfire = false;
    for seed in 1u64..80 {
        let mut c = base_c.clone();
        c.seed = seed;
        let rival_club = world.clubs.iter().find(|x| x.id != club && Some(x.id) != world.player(target).unwrap().club_id).unwrap().id;
        c.scouting.heat.insert(target, (1, c.date.add_days(30)));
        c.scouting.rivals.insert(target, vec![Rival { club: rival_club, since: c.date, weeks: 3, bid: false }]);
        c.scouting.rivals.insert(other_target, vec![Rival { club: rival_club, since: c.date, weeks: 3, bid: false }]);

        let msg = intel::decoy(&world, &mut c, target, Some(decoy_id)).unwrap();
        if msg.starts_with("It backfired!") {
            saw_backfire = true;
            assert!(c.scouting.decoys.is_empty(), "backfire must not add an active decoy");
            assert!(c.scouting.heat.get(&target).map(|h| h.0).unwrap_or(0) >= 3, "backfire raises target heat by +2 (capped at HEAT_MAX)");
            assert_eq!(c.scouting.rivals[&target][0].weeks, 4, "backfire advances rivals on target");
            assert_eq!(c.scouting.rivals[&other_target][0].weeks, 3, "backfire leaves unrelated rivals untouched");
            // Cooldown still blocks immediate retry after backfire.
            assert!(intel::decoy(&world, &mut c, other_target, None).is_err(), "cooldown enforced even after backfire");
        } else {
            saw_success = true;
            assert_eq!(c.scouting.decoys.len(), 1);
            assert_eq!(c.scouting.decoys[0].target, target);
            assert_eq!(c.scouting.decoys[0].decoy, decoy_id);
            assert_eq!(c.scouting.heat.get(&decoy_id).map(|h| h.0).unwrap_or(0), 1, "heat lands on decoy player");
            assert_eq!(c.scouting.heat.get(&target).map(|h| h.0).unwrap_or(0), 0, "target heat cools by 1");
            assert_eq!(c.scouting.rivals[&target][0].weeks, 1, "rivals on target set back by 2 weeks");
            assert_eq!(c.scouting.rivals[&other_target][0].weeks, 3, "rivals on unrelated target are NOT wiped");
            // Active cap blocks planting a second decoy while one is running.
            assert!(intel::decoy(&world, &mut c, other_target, None).is_err(), "active decoy cap enforced");
        }
        if saw_success && saw_backfire {
            break;
        }
    }
    assert!(saw_success, "decoy should succeed on some rolls");
    assert!(saw_backfire, "decoy should backfire on some rolls");
}

#[test]
fn decoy_does_not_freeze_unrelated_shortlisted_rival_bids() {
    let (mut world, mut c, club) = setup();
    // Move to a Wednesday inside the summer transfer window (July).
    c.date = fsw_core::date::Date::new(2026, 7, 15);
    assert_eq!(c.date.weekday(), 2);
    assert!(fsw_core::career::market::window_closes(c.date).is_some());

    let targets: Vec<Id> = world
        .players
        .iter()
        .filter(|p| p.club_id.is_some_and(|x| x != club) && p.value > 0 && p.value < 5_000_000)
        .take(2)
        .map(|p| p.id)
        .collect();
    let protected = targets[0];
    let unprotected = targets[1];
    let decoy_id = intel::decoy_candidates(&world, &c, protected)[0].id;

    // Pick a wealthy rival club that can afford `unprotected`.
    let rival_club = world
        .clubs
        .iter()
        .find(|x| x.id != club && Some(x.id) != world.player(unprotected).unwrap().club_id && x.finances.transfer_budget > 5_000_000)
        .unwrap()
        .id;

    c.market.shortlist.push(unprotected);
    c.scouting.decoys.push(Decoy {
        target: protected,
        decoy: decoy_id,
        until: c.date.add_days(30),
    });
    c.scouting.rivals.insert(
        unprotected,
        vec![Rival {
            club: rival_club,
            since: c.date.add_days(-28),
            weeks: 4,
            bid: false,
        }],
    );

    intel::daily(&mut world, &mut c);
    assert!(
        c.scouting.rivals[&unprotected][0].bid,
        "an active decoy for another player must NOT freeze rival bids on unrelated targets"
    );
}

#[test]
fn legacy_tuple_decoys_deserialize_cleanly() {
    let (_, c, _) = setup();
    let mut v = serde_json::to_value(&c).unwrap();
    v["scouting"]["decoys"] = serde_json::json!([[42, "2026-08-15"]]);
    let back: Career = serde_json::from_value(v).unwrap();
    assert_eq!(back.scouting.decoys.len(), 1);
    assert_eq!(back.scouting.decoys[0].decoy, 42);
    assert_eq!(back.scouting.decoys[0].target, 0);
}
