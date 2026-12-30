use fsw_core::career::MatchVisuals;
use fsw_core::model::{StadiumRecord, Surface};

#[test]
fn match_visuals_deserializes_legacy_payload_without_stadium_keys() {
    let legacy = r#"{
        "capacity": 42000,
        "covered_pct": 100,
        "surface": "grass",
        "kickoff": 900,
        "looks": {}
    }"#;
    let parsed: MatchVisuals = serde_json::from_str(legacy).expect("legacy MatchVisuals should parse");
    assert_eq!(parsed.capacity, 42000);
    assert_eq!(parsed.surface, Surface::Grass);
    assert_eq!(parsed.stadium_id, None);
    assert_eq!(parsed.stadium_asset, None);
    assert!(parsed.stadium_source_ids.is_empty());
    assert_eq!(parsed.stadium_town, None);
    assert_eq!(parsed.brands, None);
    assert!(!parsed.derby && parsed.returning.is_empty());
    assert!(parsed.date.is_none() && parsed.place.is_none());

    // Optional fields stay omitted when unset so older consumers stay clean
    let encoded = serde_json::to_string(&parsed).unwrap();
    assert!(!encoded.contains("stadium_id"));
    assert!(!encoded.contains("stadium_asset"));
    assert!(!encoded.contains("stadium_source_ids"));
    assert!(!encoded.contains("stadium_town"));
    assert!(!encoded.contains("brands"));
    assert!(!encoded.contains("derby") && !encoded.contains("returning"));
    assert!(!encoded.contains("date") && !encoded.contains("place"));
}

#[test]
fn stadium_record_asset_is_optional_and_roundtrips() {
    let legacy: StadiumRecord = serde_json::from_str("{}").expect("legacy StadiumRecord");
    assert_eq!(legacy.asset, None);
    let with_asset: StadiumRecord = serde_json::from_str(r#"{"asset":"old-trafford"}"#).expect("with asset");
    assert_eq!(with_asset.asset.as_deref(), Some("old-trafford"));
}
