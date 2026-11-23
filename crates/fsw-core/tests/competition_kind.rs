//! Worlds and saves with national-team competitions ("international") or a
//! competition kind this build does not know still load, and the club
//! season ignores them.

use fsw_core::career::{self, Seat};
use fsw_core::model::{CompetitionKind, World};
use fsw_core::{generate, Pack};

#[test]
fn international_and_unknown_kinds_load() {
    let k: CompetitionKind = serde_json::from_str("\"international\"").unwrap();
    assert_eq!(k, CompetitionKind::International);
    let k: CompetitionKind = serde_json::from_str("\"something_new\"").unwrap();
    assert_eq!(k, CompetitionKind::International);
    for (k, s) in [(CompetitionKind::League, "\"league\""), (CompetitionKind::Cup, "\"cup\"")] {
        assert_eq!(serde_json::to_string(&k).unwrap(), s);
        assert_eq!(serde_json::from_str::<CompetitionKind>(s).unwrap(), k);
    }
}

#[test]
fn world_with_an_international_competition_round_trips_and_plays() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let mut intl = world.competitions.iter().find(|c| c.kind == CompetitionKind::Cup).unwrap().clone();
    intl.id = world.competitions.iter().map(|c| c.id).max().unwrap() + 1;
    intl.key = "world-cup".into();
    intl.name = "World Cup".into();
    intl.kind = CompetitionKind::International;
    intl.club_ids.clear();
    world.competitions.push(intl);

    let text = serde_json::to_string(&world).unwrap();
    assert!(text.contains("\"kind\":\"international\""));
    let mut world: World = serde_json::from_str(&text).unwrap();

    let club = world.competitions.iter().find(|c| c.kind == CompetitionKind::League && c.tier == Some(1)).unwrap().club_ids[0];
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    for _ in 0..30 {
        career::advance_day(&mut world, &mut c, &pack);
    }
    let save = serde_json::to_string(&c).unwrap();
    let _: career::Career = serde_json::from_str(&save).unwrap();
}
