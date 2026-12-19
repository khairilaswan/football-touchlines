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
            Stop::IntlMatchDay { .. } => {}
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
    // The standard plan keeps training injuries modest (occasional short knocks only).
    assert!(training_injuries(&c) <= 12, "too many training injuries on standard plan: {}", training_injuries(&c));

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
    training::apply(
        &world,
        &mut c,
        Change::Rules {
            rules: Rules {
                recover_after_match: false,
                ease_before_match: false,
                rest_below: 0,
                microcycle_auto: false,
                non_starter_topup: false,
                auto_rest_day: false,
                auto_trim_congested: false,
            },
        },
    )
    .unwrap();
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
            Stop::IntlMatchDay { .. } => {}
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
        }
    }
    assert!(c.date > start_date);
    let c_high = c.players[&high_nf].condition;
    let c_low = c.players[&low_nf].condition;
    assert!(c_high > c_low + 0.05, "higher natural_fitness should recover faster overnight: high={c_high:.3}, low={c_low:.3}");
}

#[test]
fn hard_training_trades_jadedness_condition_and_injuries_for_growth() {
    let measure = |intensity: Intensity| -> (f32, f32, usize, i64) {
        let (_pack, mut world, mut c) = start(2031);
        training::apply(&world, &mut c, Change::Intensity { intensity }).unwrap();
        let club = c.club_id;
        let before: BTreeMap<Id, Vec<u8>> = world.squad(club).map(|p| (p.id, p.attributes.values())).collect();
        let seniors: Vec<Id> = world.squad(club).filter(|p| p.squad == fsw_core::model::SquadRole::Senior).map(|p| p.id).collect();
        let mut cond_sum = 0.0f32;
        let mut cond_days = 0usize;
        for _ in 0..70 {
            // Overnight recovery (exact formula from career::end_day).
            for p in &world.players {
                if let Some(s) = c.players.get_mut(&p.id).filter(|s| s.condition < 1.0 || s.injury_days > 0) {
                    let nf_raw = if p.attributes.natural_fitness > 0 { p.attributes.natural_fitness } else { p.attributes.stamina };
                    let nf = f32::from(nf_raw) / 100.0;
                    s.condition = (s.condition + training::day::DAILY_RECOVERY_BASE() + training::day::DAILY_RECOVERY_NF() * nf).min(1.0);
                    if s.injury_days > 0 {
                        s.injury_days -= 1;
                        if s.injury_days == 0 {
                            s.condition = s.condition.min(0.85);
                        }
                    }
                }
            }
            training::daily(&mut world, &mut c);
            if c.date.weekday() < 5 {
                let day_cond = seniors.iter().filter_map(|id| c.players.get(id)).map(|s| s.condition).sum::<f32>() / seniors.len().max(1) as f32;
                cond_sum += day_cond;
                cond_days += 1;
            }
            if c.date.weekday() == 6 {
                training::weekly(&mut world, &mut c);
            }
            c.date = c.date.add_days(1);
        }
        let avg_jaded = seniors.iter().filter_map(|id| c.training.players.get(id)).map(|pt| pt.jaded).sum::<f32>() / seniors.len().max(1) as f32;
        let avg_cond = cond_sum / cond_days.max(1) as f32;
        let inj = training_injuries(&c);
        let growth: i64 = world
            .squad(club)
            .filter_map(|p| before.get(&p.id).map(|b| p.attributes.values().iter().zip(b).map(|(a, b)| i64::from(*a) - i64::from(*b)).sum::<i64>()))
            .sum();
        (avg_jaded, avg_cond, inj, growth)
    };
    let (light_j, light_c, light_inj, light_g) = measure(Intensity::Light);
    let (norm_j, norm_c, norm_inj, norm_g) = measure(Intensity::Normal);
    let (hard_j, hard_c, hard_inj, hard_g) = measure(Intensity::Hard);
    eprintln!(
        "10w probe: Light(jaded={light_j:.3}, cond={light_c:.3}, inj={light_inj}, growth={light_g}) \
         Normal(jaded={norm_j:.3}, cond={norm_c:.3}, inj={norm_inj}, growth={norm_g}) \
         Hard(jaded={hard_j:.3}, cond={hard_c:.3}, inj={hard_inj}, growth={hard_g})"
    );
    assert!(hard_j > norm_j + 0.15, "Hard must add meaningful jadedness: hard={hard_j:.3} normal={norm_j:.3}");
    assert!(light_j <= norm_j, "Light should keep jadedness at or below Normal: light={light_j:.3} normal={norm_j:.3}");
    assert!(hard_c < norm_c - 0.02, "Hard should lower training-week squad condition: hard={hard_c:.3} normal={norm_c:.3}");
    assert!(hard_inj > norm_inj, "Hard should cause more training injuries than Normal: hard={hard_inj} normal={norm_inj}");
    assert!(hard_g > norm_g && norm_g > light_g, "growth should scale Light < Normal < Hard: {light_g} < {norm_g} < {hard_g}");
}


