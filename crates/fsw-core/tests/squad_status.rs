//! The "Key player" squad status: between a star and a regular starter.

use fsw_core::career::{dynamics, market};
use fsw_core::editor;
use fsw_core::model::{SquadRole, SquadStatus};
use fsw_core::talk::negotiate;
use fsw_core::{generate, Pack};

#[test]
fn key_sits_between_star_and_regular() {
    assert!(SquadStatus::Star < SquadStatus::Key && SquadStatus::Key < SquadStatus::Regular);
    assert_eq!(serde_json::from_str::<SquadStatus>("\"key\"").unwrap(), SquadStatus::Key);
    assert_eq!(serde_json::to_string(&SquadStatus::Key).unwrap(), "\"key\"");
    assert_eq!(negotiate::role_label(SquadStatus::Key), "Key player");
    let share = dynamics::expected_share;
    assert!(share(SquadStatus::Star) > share(SquadStatus::Key) && share(SquadStatus::Key) > share(SquadStatus::Regular));
}

#[test]
fn the_best_players_are_stars_then_key_players() {
    let pack = Pack::england();
    let world = generate(&pack, 8);
    let club = world.clubs[0].id;
    let mut seniors: Vec<_> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    seniors.sort_by(|a, b| b.ability.cmp(&a.ability));
    // Distinct abilities at the top so ranks are clear.
    let roles: Vec<SquadStatus> = seniors.iter().map(|p| market::role_at(&world, club, p)).collect();
    let count = |r| roles.iter().filter(|x| **x == r).count();
    assert!(count(SquadStatus::Star) >= 1, "{roles:?}");
    assert!(count(SquadStatus::Key) >= 1, "{roles:?}");
    assert!(count(SquadStatus::Star) + count(SquadStatus::Key) <= 5 + 2, "{roles:?}");
    // Among the first eleven, a better player never has a lower status
    // (backup and prospect below that depend on age).
    for w in seniors.windows(2) {
        let (a, b) = (market::role_at(&world, club, w[0]), market::role_at(&world, club, w[1]));
        if w[0].ability > w[1].ability && b <= SquadStatus::Regular {
            assert!(a <= b, "{a:?} above {b:?}");
        }
    }
}

#[test]
fn a_pack_with_key_contracts_imports() {
    let pack = Pack::england();
    let world = generate(&pack, 9);
    let mut v: serde_json::Value = serde_json::from_str(&editor::export_json(&world, "t").unwrap()).unwrap();
    let i = v["world"]["players"].as_array().unwrap().iter().position(|p| p["contract"].is_object()).unwrap();
    v["world"]["players"][i]["contract"]["status"] = serde_json::json!("key");
    let (back, _) = editor::import_json(&v.to_string(), &pack).unwrap();
    assert_eq!(back.players[i].contract.as_ref().unwrap().terms.status, Some(SquadStatus::Key));
}
