//! The attribute expansion: older saves load, keep their ratings, and get
//! every new attribute filled the same way on each load.

use fsw_core::model::{Attributes, World};
use fsw_core::{generate, Pack};
use serde_json::Value;

/// Turns a world into what a save from before the expansion looked like.
fn as_old_save(world: &World) -> World {
    let mut v = serde_json::to_value(world).unwrap();
    let new_attrs = &Attributes::NAMES[Attributes::CORE..];
    for p in v["players"].as_array_mut().unwrap() {
        let o = p.as_object_mut().unwrap();
        for k in ["left_foot", "right_foot", "familiarity", "traits", "reputation", "caps", "languages"] {
            o.remove(k);
        }
        let a = o.get_mut("attributes").unwrap().as_object_mut().unwrap();
        for n in new_attrs {
            a.remove(*n);
        }
        let corners = a.remove("corners").unwrap();
        a.insert("set_pieces".into(), corners);
        let reach = a.remove("aerial_reach").unwrap();
        a.insert("aerial_command".into(), reach);
        let h = o.get_mut("hidden").unwrap().as_object_mut().unwrap();
        h.retain(|k, _| ["potential", "consistency", "injury_proneness", "professionalism", "ambition", "temperament", "loyalty"].contains(&k.as_str()));
    }
    for s in v["staff"].as_array_mut().unwrap() {
        let o = s.as_object_mut().unwrap();
        let adapt = o["adaptability"].clone();
        o.retain(|k, _| {
            ["id", "person", "club_id", "role", "reputation", "attributes", "preferred_formation", "preferred_style", "contract", "appearance"]
                .contains(&k.as_str())
        });
        let a = o.get_mut("attributes").unwrap().as_object_mut().unwrap();
        a.retain(|k, _| {
            [
                "coaching",
                "tactical",
                "man_management",
                "motivation",
                "judging_ability",
                "judging_potential",
                "medical",
                "fitness",
                "youth_development",
                "discipline",
            ]
            .contains(&k.as_str())
        });
        a.insert("adaptability".into(), adapt);
    }
    for o in v["owners"].as_array_mut().unwrap() {
        o.as_object_mut().unwrap().retain(|k, _| ["id", "person", "kind", "wealth", "ambition", "patience", "involvement", "appearance"].contains(&k.as_str()));
    }
    serde_json::from_value::<World>(v).unwrap()
}

#[test]
fn old_saves_load_keep_ratings_and_fill_the_rest() {
    let pack = Pack::standard();
    let world = generate(&pack, 11);
    let mut old = as_old_save(&world);
    // Loaded: core attributes and ability are untouched; new ones are empty.
    for (a, b) in world.players.iter().zip(&old.players) {
        assert_eq!(a.attributes.values()[..Attributes::CORE], b.attributes.values()[..Attributes::CORE]);
        assert_eq!(a.hidden.personality.professionalism, b.hidden.personality.professionalism);
        assert_eq!(b.attributes.technique, 0);
    }
    for (a, b) in world.staff.iter().zip(&old.staff) {
        assert_eq!(a.personality.adaptability, b.attributes.adaptability, "adaptability carried over");
    }
    for (a, b) in world.owners.iter().zip(&old.owners) {
        assert_eq!(a.personality.ambition, b.personality.ambition);
        assert_eq!(a.personality.patience, b.personality.patience);
    }
    fsw_core::attrs::fill_world(&mut old);
    let again = {
        let mut w = as_old_save(&world);
        fsw_core::attrs::fill_world(&mut w);
        w
    };
    assert_eq!(old, again, "filling is the same on every load");
    for (a, b) in world.players.iter().zip(&old.players) {
        assert_eq!(a.ability, fsw_core::worldgen::ability_for(b.position, &b.attributes), "ability unchanged");
        assert!(b.attributes.values().iter().all(|v| *v > 0), "every attribute filled");
        assert!(b.left_foot > 0 && b.right_foot > 0);
        assert!(b.hidden.personality.values().iter().all(|v| *v > 0));
        assert_eq!(b.attributes.free_kick_taking > 0, true);
    }
    for s in &old.staff {
        assert!(s.attributes.attacking > 0 && s.attributes.sports_science > 0 && s.profile.filled);
        assert_eq!(s.attributes.adaptability, 0, "moved into the personality");
        assert!(s.personality.adaptability > 0);
    }
    // A second fill changes nothing.
    let mut twice = old.clone();
    fsw_core::attrs::fill_world(&mut twice);
    assert_eq!(old, twice);
    // The world validates.
    assert!(fsw_core::validate::validate(&old).is_empty() || fsw_core::validate::validate(&old) == fsw_core::validate::validate(&world));
}

#[test]
fn new_worlds_have_every_attribute() {
    let world = generate(&Pack::standard(), 3);
    for p in &world.players {
        assert!(p.attributes.values().iter().all(|v| (1..=99).contains(v)), "{:?}", p.attributes);
        assert!(p.familiarity.values().all(|v| *v >= 1));
        for o in &p.other_positions {
            assert!(p.familiarity_in(*o) >= fsw_core::model::ACCOMPLISHED());
        }
        assert!(!p.languages.is_empty());
    }
    for r in &world.referees {
        assert!(r.var > 0 && r.personality.temperament > 0);
    }
    for j in &world.journalists {
        assert!(j.investigation > 0);
    }
    let _ = Value::Null;
}
