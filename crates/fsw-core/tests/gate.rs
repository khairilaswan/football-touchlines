//! Phase 0 gate: a 92-club fictional world builds from a single seed,
//! identically every time, and survives a save and load.

use fsw_core::model::{CompetitionKind, SquadRole};
use fsw_core::{db, generate, validate, Pack};

#[test]
fn world_builds_from_one_seed() {
    let pack = Pack::england();
    let world = generate(&pack, 2026);

    let leagues: Vec<_> = world.competitions.iter().filter(|c| c.kind == CompetitionKind::League && c.playable).collect();
    assert_eq!(leagues.len(), 4);
    let sizes: Vec<usize> = leagues.iter().map(|c| c.club_ids.len()).collect();
    assert_eq!(sizes, vec![20, 24, 24, 24]);
    assert_eq!(sizes.iter().sum::<usize>(), 92);
    assert_eq!(world.clubs.len(), 92 + 24, "four divisions plus the feeder league");
    assert_eq!(world.competitions.iter().filter(|c| c.kind == CompetitionKind::Cup).count(), 4);
    let problems = validate::validate(&world);
    assert!(problems.is_empty(), "validation problems: {problems:#?}");

    let seniors = world.players.iter().filter(|p| p.club_id.is_some() && p.squad == SquadRole::Senior).count();
    assert!(seniors > 2_500, "only {seniors} senior players");
}

#[test]
fn same_seed_same_world_different_seed_different_world() {
    let pack = Pack::england();
    let a = generate(&pack, 77);
    let b = generate(&pack, 77);
    assert_eq!(a, b);
    let c = generate(&pack, 78);
    assert_ne!(a.clubs[0].name, c.clubs[0].name);
}

#[test]
fn tiers_get_weaker_down_the_pyramid() {
    let world = generate(&Pack::england(), 5);
    let mean = |tier: u8| {
        let v: Vec<f64> = world
            .players
            .iter()
            .filter(|p| p.squad == SquadRole::Senior)
            .filter(|p| p.club_id.and_then(|id| world.club(id)).is_some_and(|c| c.tier == tier))
            .map(|p| f64::from(p.ability))
            .collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    let means: Vec<f64> = (1..=5).map(mean).collect();
    for pair in means.windows(2) {
        assert!(pair[0] > pair[1], "tier means not decreasing: {means:?}");
    }
}

#[test]
fn many_seeds_validate() {
    let pack = Pack::england();
    for seed in 0..20 {
        let problems = validate::validate(&generate(&pack, seed));
        assert!(problems.is_empty(), "seed {seed}: {problems:#?}");
    }
}

#[test]
fn save_and_load_round_trip() {
    let world = generate(&Pack::england(), 99);
    let dir = std::env::temp_dir().join(format!("fsw-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("world.fsw");
    db::save_world(&path, &world).unwrap();
    let loaded = db::load_world(&path).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(world, loaded);
}

#[test]
fn generation_accepts_real_names_in_custom_pools() {
    // A custom pack without a blocklist (a real-data pack) generates the
    // names its pools hold; the bundled packs ship blocklists.
    let mut pack = Pack::england();
    pack.blocklist = Default::default();
    for culture in pack.names.cultures.values_mut() {
        culture.first = vec!["Harry".into()];
        culture.last = vec!["Kane".into()];
        culture.first_from = None;
    }
    let world = generate(&pack, 3);
    assert!(world.players.iter().all(|p| p.person.full_name() == "Harry Kane"));
    assert!(validate::validate(&world).is_empty());
}
