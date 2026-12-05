//! Packs written with a source database's names for squad statuses and
//! expectations (FM's "squad player", "top half" ...) import under the
//! game's names, and anything unknown no longer fails the whole pack.

use fsw_core::model::{BoardExpectation, FanExpectation, SquadStatus};
use fsw_core::{editor, generate, Pack};
use serde_json::{json, Value};

fn pack() -> (Pack, Value) {
    let pack = Pack::england();
    let world = generate(&pack, 5);
    let v = serde_json::from_str(&editor::export_json(&world, "test").unwrap()).unwrap();
    (pack, v)
}

#[test]
fn source_names_are_read_as_the_games() {
    let (pack, mut v) = pack();
    let w = &mut v["world"];
    let statuses = ["squad", "Key Player", "fringe", "hot-prospect", "first_team", "made_up_status"];
    let mut ids = Vec::new();
    for (i, s) in statuses.iter().enumerate() {
        w["players"][i]["contract"]["status"] = json!(s);
        ids.push(w["players"][i]["id"].as_u64().unwrap() as u32);
    }
    w["clubs"][0]["supporters"]["expectation"] = json!("top_half");
    w["clubs"][0]["board_expectation"] = json!("avoid_relegation");
    w["clubs"][1]["supporters"]["expectation"] = json!("nonsense");
    let clubs = [0, 1].map(|i| w["clubs"][i]["id"].as_u64().unwrap() as u32);

    let (back, warnings) = editor::import_json(&v.to_string(), &pack).unwrap();
    let status = |i: usize| back.player(ids[i]).unwrap().contract.as_ref().and_then(|c| c.terms.status);
    assert_eq!(status(0), Some(SquadStatus::Rotation));
    assert_eq!(status(1), Some(SquadStatus::Key));
    assert_eq!(status(2), Some(SquadStatus::Backup));
    assert_eq!(status(3), Some(SquadStatus::Prospect));
    assert_eq!(status(4), Some(SquadStatus::Regular));
    assert_eq!(status(5), None, "unknown status is left unset");

    let c0 = back.club(clubs[0]).unwrap();
    assert_eq!(c0.record.supporters.culture.expectation, Some(FanExpectation::Challenge));
    assert_eq!(c0.record.heritage.board_expectation, Some(BoardExpectation::Survive));
    assert_eq!(back.club(clubs[1]).unwrap().record.supporters.culture.expectation, None);

    assert!(warnings.iter().any(|n| n.contains("squad as rotation (1)")), "{warnings:?}");
    assert!(warnings.iter().any(|n| n.contains("made_up_status (1)")), "{warnings:?}");
}

#[test]
fn a_bad_record_is_named_in_the_error() {
    let (pack, mut v) = pack();
    let w = &mut v["world"];
    w["players"][3]["position"] = json!("goalie_keeper_thing");
    let id = w["players"][3]["id"].clone();
    let err = editor::import_json(&v.to_string(), &pack).unwrap_err();
    assert!(err.contains(&format!("players[3] (id {id}")), "{err}");
}
