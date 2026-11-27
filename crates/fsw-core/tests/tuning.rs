//! The tuning registry: keys are unique, defaults are what the code used,
//! sets apply and reset cleanly.
use std::sync::Mutex;

use fsw_core::tuning::{self, view, Preset, TuningSet};

/// Tests here change global values; run them one at a time.
static LOCK: Mutex<()> = Mutex::new(());

#[test]
fn registry_is_sane() {
    let _g = LOCK.lock().unwrap();
    let all = tuning::all();
    assert!(all.len() > 300, "only {} knobs", all.len());
    let mut keys = std::collections::HashSet::new();
    for k in all {
        assert!(keys.insert(k.key()), "duplicate key {}", k.key());
        assert!(tuning::group_info(k.group).is_some(), "{} has unknown group {}", k.key(), k.group);
        let (lo, hi) = k.bounds();
        assert!(lo <= k.default && k.default <= hi, "{} default {} outside {lo}..{hi}", k.key(), k.default);
        assert!(!k.changed(), "{} starts changed", k.key());
    }
    println!("{} knobs", all.len());
}

#[test]
fn set_apply_reset() {
    let _g = LOCK.lock().unwrap();
    let k = tuning::knob("engine.save_base").expect("save base knob");
    let before = fsw_core::tuning::knob("engine.save_base").unwrap().get();
    assert_eq!(tuning::set("engine.save_base", 2.0), Some(2.0));
    assert!(k.changed());
    let cur = tuning::current();
    assert_eq!(cur.values.get("engine.save_base"), Some(&2.0));
    // Clamped to the range, and whole numbers round.
    let (_, hi) = k.bounds();
    assert_eq!(tuning::set("engine.save_base", 1e9), Some(hi));
    tuning::reset_all();
    assert_eq!(k.get(), before);
    // Apply a set with an unknown key.
    let mut set = TuningSet::default();
    set.values.insert("engine.save_base".into(), 1.5);
    set.values.insert("no.such.knob".into(), 1.0);
    let unknown = tuning::apply(&set);
    assert_eq!(unknown, vec!["no.such.knob".to_string()]);
    assert!((k.get() - 1.5).abs() < 1e-9);
    tuning::reset_all();
    assert_eq!(tuning::current(), TuningSet::default());
}

#[test]
fn presets_round_trip_and_compare() {
    let _g = LOCK.lock().unwrap();
    let mut p = Preset { name: "Test".into(), ..Default::default() };
    p.set.values.insert("engine.save_base".into(), 1.5);
    let json = serde_json::to_string(&p).unwrap();
    let back: Preset = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p);
    let diffs = tuning::compare(&TuningSet::default(), &p.set);
    assert_eq!(diffs.len(), 1);
    let (clean, unknown) = p.set.cleaned();
    assert!(unknown.is_empty());
    assert_eq!(clean.values.len(), 1);
}

#[test]
fn catalogue_view() {
    let _g = LOCK.lock().unwrap();
    let c = view::catalogue();
    assert_eq!(c.total, tuning::all().len());
    assert!(c.groups.iter().all(|g| g.count > 0), "empty group: {:?}", c.groups.iter().filter(|g| g.count == 0).map(|g| g.id).collect::<Vec<_>>());
    let k = c.knobs.iter().find(|k| k.key == "pds.floor").unwrap();
    assert_eq!(k.default, 0.4);
    assert_eq!(k.label, "Floor");
}

/// Every `knobs!` block in the source is listed in the catalogue.
#[test]
fn every_block_listed() {
    fn walk(dir: &std::path::Path, n: &mut usize) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, n);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("tuning/mod.rs") {
                *n += std::fs::read_to_string(&p).unwrap().matches("crate::knobs! {").count();
            }
        }
    }
    let mut n = 0;
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut n);
    assert_eq!(n, tuning::block_count(), "a knobs! block is missing from tuning/catalogue.rs");
}

/// The bench plays with scoped values and never touches the live numbers.
#[test]
fn bench_scopes_values() {
    use fsw_core::career::{self, Seat};
    use fsw_core::tuning::bench::{self, Sim};
    use fsw_core::tuning::Values;
    let _g = LOCK.lock().unwrap();
    let pack = fsw_core::Pack::england();
    let mut world = fsw_core::generate(&pack, 7);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    let same = bench::compare(&world, &c, Sim::Quick, 40, &Values::defaults(), &Values::live());
    assert!(same.rows.iter().all(|r| r.a == r.b), "defaults and untouched live numbers differ");
    let mut set = TuningSet::default();
    set.values.insert("quick.base_xg".into(), 2.6);
    let diff = bench::compare(&world, &c, Sim::Quick, 40, &Values::defaults(), &Values::of(&set));
    let goals = diff.rows.iter().find(|r| r.key == "goals").unwrap();
    assert!(goals.b > goals.a, "doubling base xG should add goals: {} vs {}", goals.a, goals.b);
    assert!(!tuning::knob("quick.base_xg").unwrap().changed(), "the bench changed a live value");
}

/// Keys the studio's Explain tab and the built-in example presets use.
#[test]
fn keys_used_by_the_studio_exist() {
    let _g = LOCK.lock().unwrap();
    for key in [
        "pds.live.determination_soften",
        "engine.fatigue_loss",
        "engine.home_advantage",
        "engine.mood_effect",
        "engine.speed_base",
        "engine.speed_pace",
        "engine.speed_tired",
        "engine.speed_energy",
        "engine.energy.cap_headroom",
        "engine.energy.drain_sprint",
        "engine.energy.drain_action",
        "engine.energy.stamina_drain_base",
        "engine.energy.stamina_drain_cut",
        "engine.energy.refill_rate",
        "engine.energy.nf_refill_base",
        "engine.energy.nf_refill_gain",
        "engine.energy.movement_impact",
        "engine.energy.physical_impact",
        "engine.energy.burst_boost",
        "engine.energy.overdraft",
        "engine.energy.overdraft_power_keep",
        "engine.energy.overdraft_fitness_mult",
        "engine.energy.overdraft_injury_mult",
        "training.day.daily_recovery_base",
        "training.day.daily_recovery_nf",
        "engine.shouts.team_talk_weight",
        "engine.fire_tackles",
        "engine.fire_fouls",
        "engine.focus_noise_cut",
        "engine.shout_fade",
        "engine.shouts.encourage_not_ahead",
        "engine.shouts.encourage_ahead",
        "engine.shouts.praise_not_behind",
        "engine.shouts.praise_behind",
        "engine.shouts.demand_behind.1",
        "engine.shouts.demand_behind.2",
        "engine.shouts.demand_level.1",
        "engine.shouts.demand_ahead",
        "engine.shouts.fire_up.2",
        "engine.shouts.calm",
        "engine.shouts.calm_fire",
        "engine.shouts.calm_focus",
        "engine.shouts.focus_late_lead.2",
        "engine.shouts.focus.1",
        "budget.base_ticket.1",
        "budget.base_ticket.5",
        "budget.price_effect.1",
        "budget.price_effect.2",
        "budget.price_elasticity",
        "budget.interest_league",
        "budget.min_crowd",
        // Example presets (src-tauri/src/devstudio.rs).
        "engine.shot_willingness",
        "engine.save_base",
        "quick.base_xg",
        "engine.foul_rate",
        "engine.card_rate",
        "discipline.standard_yellow_limit",
        "happiness.weekly_drift",
        "happiness.minutes_base",
        "happiness.promise_broken",
    ] {
        assert!(tuning::knob(key).is_some(), "missing knob {key}");
    }
}
