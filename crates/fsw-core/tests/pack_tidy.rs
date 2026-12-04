//! Importing real-data world packs: the tidy pass (names, stadiums,
//! personalities, U21 squads, name pools) and what it leaves alone.

use fsw_core::editor::{self, Table};
use fsw_core::model::{CupStyle, Id, SquadRole};
use fsw_core::{generate, tidy, Pack};
use serde_json::{json, Value};

fn pack_json(world: &fsw_core::model::World) -> Value {
    serde_json::from_str(&editor::export_json(world, "test").unwrap()).unwrap()
}

#[test]
fn a_clean_world_comes_back_unchanged() {
    let pack = Pack::standard();
    let world = generate(&pack, 11);
    let (back, warnings) = editor::import_json(&editor::export_json(&world, "test").unwrap(), &pack).unwrap();
    assert!(!warnings.iter().any(|w| w.starts_with("Import:")), "{warnings:?}");
    assert!(back.meta.name_pools.is_empty());
    let continental = |w: &fsw_core::model::World| w.competitions.iter().filter(|c| c.cup_style == Some(CupStyle::Continental)).count();
    assert_eq!(continental(&back), continental(&world));
    for (a, b) in world.players.iter().zip(&back.players) {
        assert_eq!((&a.person.first_name, &a.person.last_name, a.squad), (&b.person.first_name, &b.person.last_name, b.squad));
    }
}

#[test]
fn scraped_pack_is_tidied() {
    let pack = Pack::england();
    let world = generate(&pack, 5);
    let mut v = pack_json(&world);
    let w = &mut v["world"];
    w["meta"]["provenance"]["fictional"] = json!(false);

    // Markup and a disambiguation, a doubled one-name player, a name that
    // is only a disambiguation after the first name.
    w["players"][0]["person"]["first_name"] = json!("[[Ousmane");
    w["players"][0]["person"]["last_name"] = json!("Camara (footballer, born 2006)");
    w["players"][1]["person"]["first_name"] = json!("Robinho");
    w["players"][1]["person"]["last_name"] = json!("Robinho");
    w["players"][2]["person"]["first_name"] = json!("[[Wellington");
    w["players"][2]["person"]["last_name"] = json!("(footballer, born 1995)");
    let ids: Vec<Id> = (0..3).map(|i| w["players"][i]["id"].as_u64().unwrap() as Id).collect();

    // A stadium named with leftover markup.
    w["stadiums"][0]["name"] = json!("| capacity =");
    let stadium = w["stadiums"][0]["id"].as_u64().unwrap() as Id;

    // A manager whose personality sits in a nested object (older packs).
    let staff = w["staff"][0]["id"].as_u64().unwrap() as Id;
    let s = w["staff"][0].as_object_mut().unwrap();
    s.remove("ambition");
    s.insert("personality".into(), json!({ "ambition": 77 }));

    // No U21 squads: everyone in them goes back to the youth squad.
    for p in w["players"].as_array_mut().unwrap() {
        if p["squad"] == json!("reserve") {
            p["squad"] = json!("youth");
        }
    }

    let (back, warnings) = editor::import_json(&v.to_string(), &pack).unwrap();
    assert!(warnings.iter().any(|w| w.starts_with("Import: Tidied")), "{warnings:?}");

    let p = back.player(ids[0]).unwrap();
    assert_eq!((p.person.first_name.as_str(), p.person.last_name.as_str()), ("Ousmane", "Camara"));
    let p = back.player(ids[1]).unwrap();
    assert_eq!((p.person.first_name.as_str(), p.person.last_name.as_str()), ("", "Robinho"));
    assert_eq!(p.person.display_name(), "Robinho");
    assert_eq!(p.person.full_name(), "Robinho");
    let p = back.player(ids[2]).unwrap();
    assert_eq!(p.person.full_name(), "Wellington");

    let ground = back.stadium(stadium).unwrap();
    assert!(ground.name.ends_with(" Stadium") && !ground.name.contains('|'), "{}", ground.name);

    let rec = editor::record(&back, Table::Staff, staff).unwrap();
    assert_eq!(rec["ambition"], json!(77), "the nested personality is kept");

    // U21s rebuilt from the youth squads, nobody invented.
    assert_eq!(back.players.len(), world.players.len());
    let today = back.today();
    assert!(back.players.iter().any(|p| p.squad == SquadRole::Reserve));
    for p in back.players.iter().filter(|p| p.squad == SquadRole::Reserve) {
        assert!(p.person.birth_date.age_on(today) >= 18);
    }
    assert!(!back.players.iter().any(|p| p.squad == SquadRole::Youth && p.club_id.is_some() && p.person.birth_date.age_on(today) >= 18));
    // The U21 backfill for old saves now finds squads in place.
    let mut again = back.clone();
    assert_eq!(fsw_core::worldgen::backfill_reserves(&mut again, &pack), 0);
}

#[test]
fn nations_without_a_pack_get_name_pools() {
    let pack = Pack::england();
    let world = generate(&pack, 8);
    let mut v = pack_json(&world);
    let w = &mut v["world"];
    // One club becomes Brazilian, with Brazilian players.
    let club = w["clubs"][0]["id"].as_u64().unwrap() as Id;
    w["clubs"][0]["nation"] = json!("BRA");
    let surnames = [
        "Silva",
        "Santos",
        "Oliveira",
        "Souza",
        "Lima",
        "Pereira",
        "Costa",
        "Rodrigues",
        "Almeida",
        "Nascimento",
        "Araújo",
        "Ribeiro",
        "Carvalho",
        "Gomes",
        "Martins",
        "Rocha",
        "Barbosa",
        "Melo",
        "Cardoso",
        "Teixeira",
        "Moraes",
        "Freitas",
    ];
    for (i, last) in surnames.iter().enumerate() {
        w["players"][i]["person"]["nationality"] = json!("BRA");
        w["players"][i]["person"]["first_name"] = json!(format!("João{i}"));
        w["players"][i]["person"]["last_name"] = json!(last);
    }
    let (mut back, _) = editor::import_json(&v.to_string(), &pack).unwrap();
    let pool = back.meta.name_pools.get("BRA").expect("a Brazilian pool");
    assert_eq!(pool.last.len(), surnames.len());
    assert!(!back.meta.name_pools.contains_key("ENG"), "nations with a pack keep it");

    // A youngster the generator makes at the Brazilian club is renamed.
    let (from_p, from_s) = tidy::next_ids(&back);
    let mut kid = back.players.iter().find(|p| p.club_id != Some(club)).unwrap().clone();
    kid.id = from_p;
    kid.club_id = Some(club);
    kid.person.nationality = "ENG".into();
    back.players.push(kid);
    tidy::localise_new_people(&mut back, from_p, from_s);
    let kid = back.player(from_p).unwrap();
    assert_eq!(kid.person.nationality, "BRA");
    assert!(surnames.contains(&kid.person.last_name.as_str()), "{}", kid.person.last_name);
}
