//! A career whose players have international yellow cards still saves.
//!
//! The cards are kept by (edition, player). JSON object keys must be text,
//! so that map is written as a list; before, writing it failed and the
//! career could not be saved.

use fsw_core::career::{self, Seat};
use fsw_core::{generate, Pack};

#[test]
fn a_career_with_international_yellows_saves_and_loads() {
    let pack = Pack::england();
    let mut world = generate(&pack, 11);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let player = world.players[0].id;
    c.intl.yellows.insert(("nations-cup-2027".to_string(), player), 2);
    c.intl.yellows.insert(("world-qualifiers-2026".to_string(), player + 1), 1);

    // As JSON on its own.
    let json = serde_json::to_string(&c).expect("career writes as JSON");
    let back: career::Career = serde_json::from_str(&json).unwrap();
    assert_eq!(back.intl.yellows, c.intl.yellows);

    // And through a save file.
    let dir = std::env::temp_dir().join(format!("fsw-intl-yellows-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("career.fsw");
    fsw_core::db::save_career(&path, &world, &c).unwrap();
    let (_, loaded) = fsw_core::db::load_career(&path).unwrap();
    assert_eq!(loaded.expect("career stored").intl.yellows, c.intl.yellows);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_career_saved_without_yellows_still_loads() {
    // Saves written before this fix never held the field (it was skipped
    // when empty, and writing failed when it was not).
    let pack = Pack::england();
    let mut world = generate(&pack, 12);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let json = serde_json::to_string(&c).unwrap();
    assert!(!json.contains("\"yellows\":["), "an empty map is not written");
    let back: career::Career = serde_json::from_str(&json).unwrap();
    assert!(back.intl.yellows.is_empty());
}
