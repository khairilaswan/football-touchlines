//! Phase 2: the database editor and world packs.

use fsw_core::editor::{self, Table};
use fsw_core::model::{CompetitionKind, SquadRole};
use fsw_core::{generate, Pack};
use serde_json::{json, Value};

fn s(path: &str, v: Value) -> (String, Value) {
    (path.to_string(), v)
}

#[test]
fn edits_are_validated_and_derived_fields_follow() {
    let pack = Pack::england();
    let mut world = generate(&pack, 3);
    let club = world.clubs[0].id;

    let r = editor::update(&mut world, &pack, Table::Clubs, club, &[s("name", json!("Harbour Wanderers")), s("finances.balance", json!("1,500,000"))]).unwrap();
    assert_eq!(world.club(club).unwrap().name, "Harbour Wanderers");
    assert_eq!(world.club(club).unwrap().finances.balance, 1_500_000);
    assert!(world.meta.edited);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);

    // Type errors come back as messages, not panics.
    assert!(editor::update(&mut world, &pack, Table::Clubs, club, &[s("reputation", json!("lots"))]).is_err());
    assert!(editor::update(&mut world, &pack, Table::Clubs, club, &[s("id", json!(9999))]).is_err());

    // Setting a player's ability moves the attributes with it.
    let p = world.players.iter().find(|p| p.squad == SquadRole::Senior && p.ability < 60).unwrap().clone();
    editor::update(&mut world, &pack, Table::Players, p.id, &[s("ability", json!(p.ability + 10))]).unwrap();
    let q = world.player(p.id).unwrap();
    assert!((i32::from(q.ability) - i32::from(p.ability + 10)).abs() <= 1, "{} -> {}", p.ability, q.ability);
    assert!(q.attributes.finishing > p.attributes.finishing || q.attributes.passing > p.attributes.passing);
    assert!(q.value > p.value);

    // Moving a club to another league updates both leagues, and the editor warns about sizes.
    let other = world.competitions.iter().find(|c| c.kind == CompetitionKind::League && c.id != world.club(club).unwrap().competition_id).unwrap().id;
    let r = editor::update(&mut world, &pack, Table::Clubs, club, &[s("competition_id", json!(other))]).unwrap();
    assert!(world.competition(other).unwrap().club_ids.contains(&club));
    assert_eq!(Some(world.club(club).unwrap().tier), world.competition(other).unwrap().tier);
    assert!(r.warnings.iter().any(|w| w.contains("format needs")), "{:?}", r.warnings);
}

#[test]
fn generators_fill_leagues_and_make_players() {
    let pack = Pack::england();
    let mut world = generate(&pack, 4);
    let comp = world.competitions.iter().find(|c| c.tier == Some(3)).unwrap().id;
    let gone = world.competition(comp).unwrap().club_ids[0];
    editor::delete_club(&mut world, gone).unwrap();
    assert_eq!(world.competition(comp).unwrap().club_ids.len(), 23);
    let added = editor::fill_league(&mut world, &pack, comp, 99).unwrap();
    assert_eq!(added.len(), 1);
    let new = world.club(added[0]).unwrap();
    assert_eq!(new.tier, 3);
    assert!(world.squad(new.id).filter(|p| p.squad == SquadRole::Senior).count() >= 20);
    let problems = editor::check(&world, &pack);
    assert!(problems.iter().all(|p| !p.contains("expected")), "{problems:?}");

    let club = world.clubs[5].id;
    let before: Vec<u32> = world.squad(club).map(|p| p.id).collect();
    editor::regenerate_squad(&mut world, &pack, club, 7).unwrap();
    let after: Vec<u32> = world.squad(club).map(|p| p.id).collect();
    assert!(after.iter().all(|id| !before.contains(id)));
    assert!(after.len() >= 20);

    let src = world.squad(club).next().unwrap().clone();
    let id = editor::player_like(&mut world, &pack, src.id, 1).unwrap();
    let p = world.player(id).unwrap();
    assert_eq!(p.position, src.position);
    assert_eq!(p.club_id, src.club_id);
    assert!((i32::from(p.ability) - i32::from(src.ability)).abs() < 12);
}

#[test]
fn world_packs_round_trip_as_json_and_csv() {
    let pack = Pack::england();
    let world = generate(&pack, 8);
    let text = editor::export_json(&world, "Test pack").unwrap();
    let (back, _warnings) = editor::import_json(&text, &pack).unwrap();
    assert_eq!(back.clubs, world.clubs);
    assert_eq!(back.players, world.players);
    assert!(back.meta.edited);
    assert!(editor::import_json("{\"format\":\"something-else\"}", &pack).is_err());
    assert!(editor::import_json("not json", &pack).is_err());

    // CSV: export, change two cells, import.
    let mut w = world.clone();
    let csv = editor::export_csv(&w, Table::Clubs);
    let mut rows = editor::parse_csv(&csv);
    let header = rows[0].clone();
    let name_col = header.iter().position(|h| h == "name").unwrap();
    let cap_col = header.iter().position(|h| h == "fan_base").unwrap();
    rows[1][name_col] = "Quay, \"The\" Rangers".into();
    rows[1][cap_col] = "12345".into();
    let edited: String = rows
        .iter()
        .map(|r| r.iter().map(|c| if c.contains([',', '"']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() }).collect::<Vec<_>>().join(","))
        .collect::<Vec<_>>()
        .join("\n");
    let res = editor::import_csv(&mut w, &pack, Table::Clubs, &edited, &[]).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    assert_eq!(res.updated, 1);
    assert_eq!(res.unchanged, w.clubs.len() - 1);
    assert_eq!(w.clubs[0].name, "Quay, \"The\" Rangers");
    assert_eq!(w.clubs[0].fan_base, 12345);

    // Players export too (nested paths and lists).
    let pcsv = editor::export_csv(&w, Table::Players);
    assert!(pcsv.lines().next().unwrap().contains("attributes.finishing"));
    let res = editor::import_csv(&mut w, &pack, Table::Players, &pcsv, &[]).unwrap();
    assert!(res.errors.is_empty(), "{:?}", &res.errors[..res.errors.len().min(3)]);
    assert_eq!(res.updated, 0, "an untouched export changes nothing");
}

#[test]
fn real_world_names_can_be_edited_imported_and_saved() {
    let pack = Pack::england();
    let mut world = generate(&pack, 3);
    let club = world.clubs[0].id;
    let stadium = world.clubs[0].stadium_id;
    let player = world.players[0].id;
    let competition = world.clubs[0].competition_id;
    for (table, id, changes) in [
        (Table::Clubs, club, vec![s("name", json!("AFC Bournemouth"))]),
        (Table::Stadiums, stadium, vec![s("name", json!("Emirates Stadium"))]),
        (Table::Players, player, vec![s("person.first_name", json!("Harry")), s("person.last_name", json!("Kane"))]),
        (Table::Competitions, competition, vec![s("name", json!("Premier League"))]),
    ] {
        editor::update(&mut world, &pack, table, id, &changes).unwrap();
    }
    assert!(editor::check(&world, &pack).is_empty());

    // CSV imports use the same editing path, including formerly reserved club words.
    for (table, csv) in [
        (Table::Clubs, format!("id,name\n{club},Tottenham Hotspur\n")),
        (Table::Stadiums, format!("id,name\n{stadium},St James' Park\n")),
        (Table::Players, format!("id,person.first_name,person.last_name\n{player},Lionel,Messi\n")),
    ] {
        let result = editor::import_csv(&mut world, &pack, table, &csv, &[]).unwrap();
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert_eq!(result.updated, 1);
    }
    let text = editor::export_json(&world, "Real football").unwrap();
    let (back, warnings) = editor::import_json(&text, &pack).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(back.clubs, world.clubs);
    assert_eq!(back.stadiums, world.stadiums);
    assert_eq!(back.players, world.players);
    assert_eq!(back.competitions, world.competitions);

    // Removing name restrictions must preserve ordinary integrity checks.
    let other = world.clubs[1].id;
    assert!(editor::update(&mut world, &pack, Table::Clubs, other, &[s("name", json!("Tottenham Hotspur"))]).is_err());
    world.clubs[1].name = "Tottenham Hotspur".into();
    assert!(editor::check(&world, &pack).iter().any(|p| p.contains("duplicate club name")));
}
