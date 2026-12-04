//! Training: a season on the plan grows young players, ages old ones, fills
//! the weekly reports, and only overloaded players get hurt in training.

use std::collections::BTreeMap;

use fsw_core::career::training::{self, Change, Intensity, PlayerLoad, Rules};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, World};
use fsw_core::{generate, Pack};

fn start(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

/// Plays until `days` days have passed or the season ends.
fn run(pack: &Pack, world: &mut World, c: &mut Career, days: i64) {
    let end = c.date.add_days(days);
    while c.date < end {
        // These tests are about training, not the board: an overloaded
        // squad loses enough to get the manager sacked otherwise.
        let club = c.club_id;
        let cs = c.clubs.get_mut(&club).unwrap();
        cs.board_confidence = cs.board_confidence.max(40.0);
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
        }
    }
}

fn training_injuries(c: &Career) -> usize {
    c.training.reports.iter().map(|r| r.injuries.len()).sum::<usize>() + c.training.current.injuries.len()
}

#[test]
fn a_standard_half_season_develops_players_without_training_injuries() {
    let (pack, mut world, mut c) = start(2026);
    let club = c.club_id;
    let before: BTreeMap<Id, (u32, Vec<u8>)> = world.squad(club).map(|p| (p.id, (world.age(&p.person), p.attributes.values()))).collect();
    let others_before: u64 =
        world.players.iter().filter(|p| p.club_id != Some(club)).map(|p| p.attributes.values().iter().map(|&v| u64::from(v)).sum::<u64>()).sum();
    run(&pack, &mut world, &mut c, 140);

    // Twelve weeks of reports are kept.
    assert_eq!(c.training.reports.len(), 12);
    assert!(c.training.reports.iter().any(|r| !r.changes.is_empty()), "nobody changed");
    // The standard plan with the default rules keeps workloads steady.
    assert_eq!(training_injuries(&c), 0, "training injuries on the standard plan");

    let mut young = (0i64, 0);
    let mut old = (0i64, 0);
    for p in world.squad(club) {
        let Some((age, values)) = before.get(&p.id) else { continue };
        let d: i64 = p.attributes.values().iter().zip(values).map(|(a, b)| i64::from(*a) - i64::from(*b)).sum();
        if *age <= 21 {
            young = (young.0 + d, young.1 + 1);
        } else if *age >= 32 {
            old = (old.0 + d, old.1 + 1);
        }
    }
    eprintln!("young {young:?} old {old:?} injuries {}", training_injuries(&c));
    if young.1 > 0 {
        assert!(young.0 > 0, "young players did not grow: {young:?}");
    }
    if old.1 > 0 {
        assert!(old.0 < 0, "old players did not decline: {old:?}");
    }
    // Every other club developed too.
    let others_after: u64 =
        world.players.iter().filter(|p| p.club_id != Some(club)).map(|p| p.attributes.values().iter().map(|&v| u64::from(v)).sum::<u64>()).sum();
    assert_ne!(others_before, others_after);

    // Familiarity of the starting formation is full, and the view builds.
    let v = training::view(&world, &c);
    assert!(v.editable);
    assert_eq!(v.players.len(), world.squad(club).count());
    assert_eq!(v.days.len(), 14);

    // The career round-trips through JSON with its training.
    let json = serde_json::to_string(&c).unwrap();
    let back: Career = serde_json::from_str(&json).unwrap();
    assert_eq!(back.training, c.training);
}

#[test]
fn overloading_the_squad_raises_risk_and_injures_players() {
    let (pack, mut world, mut c) = start(2027);
    let ids: Vec<Id> = world.squad(c.club_id).map(|p| p.id).collect();
    training::apply(&world, &mut c, Change::Preset { key: "preseason".into() }).unwrap();
    training::apply(&world, &mut c, Change::Intensity { intensity: Intensity::Hard }).unwrap();
    training::apply(&world, &mut c, Change::Rules { rules: Rules { recover_after_match: false, ease_before_match: false, rest_below: 0 } }).unwrap();
    for id in &ids {
        training::apply(&world, &mut c, Change::PlayerLoad { player: *id, load: PlayerLoad::Extra }).unwrap();
    }
    // Training injuries are rare even under overload (about one in four
    // months for the whole squad), so give it most of a half season.
    run(&pack, &mut world, &mut c, 150);
    let v = training::view(&world, &c);
    assert!(v.players.iter().any(|p| p.risk != "Low"), "nobody at risk");
    assert!(training_injuries(&c) > 0, "no training injuries under overload");
}

#[test]
fn programmes_validate_and_teach_positions() {
    let (pack, mut world, mut c) = start(2028);
    let club = c.club_id;
    let keeper = world.squad(club).find(|p| p.position == fsw_core::model::Position::GK).unwrap().id;
    let outfield = world.squad(club).find(|p| p.position == fsw_core::model::Position::CB && p.other_positions.is_empty()).map(|p| p.id);
    assert!(training::apply(&world, &mut c, Change::Learn { player: keeper, position: Some(fsw_core::model::Position::ST) }).is_err());
    assert!(training::apply(&world, &mut c, Change::Focus { player: keeper, attribute: Some("nonsense".into()) }).is_err());
    assert!(training::apply(&world, &mut c, Change::Focus { player: keeper, attribute: Some("reflexes".into()) }).is_ok());
    assert!(training::apply(&world, &mut c, Change::Session { day: 9, slot: 0, session: training::Session::Rest }).is_err());
    let Some(cb) = outfield else { return };
    assert!(training::apply(&world, &mut c, Change::Focus { player: cb, attribute: Some("reflexes".into()) }).is_err());
    training::apply(&world, &mut c, Change::Learn { player: cb, position: Some(fsw_core::model::Position::DM) }).unwrap();
    run(&pack, &mut world, &mut c, 300);
    let p = world.player(cb).unwrap();
    if p.club_id == Some(club) {
        assert!(p.other_positions.contains(&fsw_core::model::Position::DM), "did not learn DM: {:?}", c.training.players.get(&cb).map(|x| x.learn));
    }
}

#[test]
fn only_the_manager_changes_training() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2029);
    let club = world.clubs.iter().filter(|c| c.tier == 3).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    assert!(training::apply(&world, &mut c, Change::Intensity { intensity: Intensity::Hard }).is_err());
    let v = training::view(&world, &c);
    assert!(!v.editable && v.delegate);
}

#[test]
fn daily_recovery_scales_with_natural_fitness() {
    let (pack, mut world, mut c) = start(2030);
    // Pick two free agents so neither plays a match or club training session,
    // and give them identical stamina/fitness but contrasting natural_fitness.
    let pair: Vec<Id> = world.players.iter().filter(|p| p.club_id.is_none()).take(2).map(|p| p.id).collect();
    assert_eq!(pair.len(), 2, "expected free agents in generated world");
    let (high_nf, low_nf) = (pair[0], pair[1]);
    for (id, nf) in [(high_nf, 95u8), (low_nf, 20u8)] {
        let p = world.players.iter_mut().find(|p| p.id == id).unwrap();
        p.attributes.stamina = 60;
        p.attributes.natural_fitness = nf;
        c.players.entry(id).or_default().condition = 0.20;
        c.players.entry(id).or_default().injury_days = 0;
    }
    let start_date = c.date;
    let mut guard = 0;
    while c.date <= start_date && guard < 10 {
        guard += 1;
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::Week { .. } => {}
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
        }
    }
    assert!(c.date > start_date);
    let c_high = c.players[&high_nf].condition;
    let c_low = c.players[&low_nf].condition;
    assert!(c_high > c_low + 0.05, "higher natural_fitness should recover faster overnight: high={c_high:.3}, low={c_low:.3}");
}

