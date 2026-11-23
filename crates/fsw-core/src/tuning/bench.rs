//! The studio's test bench: plays the same matches twice, once with one set
//! of numbers and once with another, and shows the averages side by side.
//! The same seeds are used for both, so every difference comes from the
//! numbers.

use serde::Serialize;

use super::{with_values, Values};
use crate::career::{sheets, Career};
use crate::matchsim::{engine, quick, EventKind, MatchConditions, MatchOutcome, Weather};
use crate::model::World;

/// Which simulation the bench runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sim {
    /// The full 2D engine (the matches you watch).
    Engine,
    /// The instant result used for matches nobody watches.
    Quick,
}

/// Averages over a batch of matches.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Totals {
    pub matches: u32,
    pub goals: f64,
    pub home_win: f64,
    pub draw: f64,
    pub away_win: f64,
    pub shots: f64,
    pub on_target: f64,
    pub xg: f64,
    pub pass_completion: f64,
    pub tackles: f64,
    pub fouls: f64,
    pub yellows: f64,
    pub reds: f64,
    pub corners: f64,
    pub penalties: f64,
    pub injuries: f64,
    pub rating: f64,
    pub energy_left: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub key: &'static str,
    pub label: &'static str,
    /// How to show the number: "n2" (2 decimals), "pct" (0-100 %), "n1".
    pub format: &'static str,
    pub a: f64,
    pub b: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub sim: Sim,
    pub matches: u32,
    pub rows: Vec<Row>,
    pub seconds: f64,
}

fn play(world: &World, career: &Career, sim: Sim, i: usize) -> Option<MatchOutcome> {
    let tiers: Vec<u8> = {
        let mut t: Vec<u8> = world.clubs.iter().filter(|c| c.tier >= 1 && c.tier <= 4).map(|c| c.tier).collect();
        t.sort_unstable();
        t.dedup();
        t
    };
    if tiers.is_empty() {
        return None;
    }
    let tier = tiers[i % tiers.len()];
    let clubs: Vec<u32> = world.clubs.iter().filter(|c| c.tier == tier).map(|c| c.id).collect();
    if clubs.len() < 2 {
        return None;
    }
    let (h, a) = (clubs[i % clubs.len()], clubs[(i * 7 + 3) % clubs.len()]);
    if h == a {
        return None;
    }
    let hs = sheets::build_sheet(world, career, h, false);
    let as_ = sheets::build_sheet(world, career, a, true);
    let cond = MatchConditions {
        pitch_length: 105.0,
        pitch_width: 68.0,
        weather: Weather::Clear,
        home_advantage: true,
        referee_strictness: 50,
        referee: Default::default(),
        pitch: crate::matchsim::NEUTRAL_PITCH,
        temperature: 14,
        knockout: false,
        seed: i as u64 * 7919 + 1,
        aggregate: [0, 0],
    };
    Some(match sim {
        Sim::Engine => engine::simulate_with(&hs, &as_, &cond, false),
        Sim::Quick => quick::simulate(&hs, &as_, &cond),
    })
}

/// Plays `n` matches with `values` (on every core) and averages them.
pub fn run(world: &World, career: &Career, sim: Sim, n: usize, values: &Values) -> Totals {
    let cores = std::thread::available_parallelism().map(|c| c.get()).unwrap_or(1).min(16);
    let outcomes: Vec<MatchOutcome> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..cores)
            .map(|c| {
                let v = values.clone();
                s.spawn(move || with_values(&v, || (c..n).step_by(cores).filter_map(|i| play(world, career, sim, i)).collect::<Vec<_>>()))
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    totals(&outcomes)
}

fn totals(os: &[MatchOutcome]) -> Totals {
    let g = os.len().max(1) as f64;
    let mut t = Totals { matches: os.len() as u32, ..Default::default() };
    let (mut passes, mut done) = (0f64, 0f64);
    let (mut ratings, mut rated, mut energy, mut ran) = (0f64, 0f64, 0f64, 0f64);
    for o in os {
        t.goals += f64::from(o.home_goals) + f64::from(o.away_goals);
        match o.home_goals.cmp(&o.away_goals) {
            std::cmp::Ordering::Greater => t.home_win += 1.0,
            std::cmp::Ordering::Equal => t.draw += 1.0,
            std::cmp::Ordering::Less => t.away_win += 1.0,
        }
        for s in &o.stats {
            t.shots += f64::from(s.shots);
            t.on_target += f64::from(s.on_target);
            t.xg += f64::from(s.xg);
            passes += f64::from(s.passes);
            done += f64::from(s.passes_completed);
            t.tackles += f64::from(s.tackles);
            t.fouls += f64::from(s.fouls);
            t.yellows += f64::from(s.yellow);
            t.reds += f64::from(s.red);
            t.corners += f64::from(s.corners);
        }
        t.penalties += o.events.iter().filter(|e| matches!(e.kind, EventKind::Goal { penalty: true, .. })).count() as f64;
        t.injuries += o.players.iter().filter(|p| p.injury_days.is_some()).count() as f64;
        for p in o.players.iter().filter(|p| p.minutes > 60) {
            ratings += f64::from(p.rating);
            rated += 1.0;
        }
        for p in o.players.iter().filter(|p| p.minutes > 85) {
            energy += f64::from(p.condition_after);
            ran += 1.0;
        }
    }
    for v in [
        &mut t.goals,
        &mut t.shots,
        &mut t.on_target,
        &mut t.xg,
        &mut t.tackles,
        &mut t.fouls,
        &mut t.yellows,
        &mut t.reds,
        &mut t.corners,
        &mut t.penalties,
        &mut t.injuries,
    ] {
        *v /= g;
    }
    for v in [&mut t.home_win, &mut t.draw, &mut t.away_win] {
        *v = *v / g * 100.0;
    }
    t.pass_completion = if passes > 0.0 { done / passes * 100.0 } else { 0.0 };
    t.rating = if rated > 0.0 { ratings / rated } else { 0.0 };
    t.energy_left = if ran > 0.0 { energy / ran * 100.0 } else { 0.0 };
    t
}

/// Plays the same matches with two sets of numbers and lines them up.
pub fn compare(world: &World, career: &Career, sim: Sim, n: usize, a: &Values, b: &Values) -> Report {
    let start = std::time::Instant::now();
    let ta = run(world, career, sim, n, a);
    let tb = run(world, career, sim, n, b);
    let r = |key, label, format, f: fn(&Totals) -> f64| Row { key, label, format, a: f(&ta), b: f(&tb) };
    let rows = vec![
        r("goals", "Goals a match", "n2", |t| t.goals),
        r("home_win", "Home wins", "pct", |t| t.home_win),
        r("draw", "Draws", "pct", |t| t.draw),
        r("away_win", "Away wins", "pct", |t| t.away_win),
        r("shots", "Shots a match", "n1", |t| t.shots),
        r("on_target", "On target a match", "n1", |t| t.on_target),
        r("xg", "Expected goals a match", "n2", |t| t.xg),
        r("pass_completion", "Pass completion", "pct", |t| t.pass_completion),
        r("tackles", "Tackles a match", "n1", |t| t.tackles),
        r("fouls", "Fouls a match", "n1", |t| t.fouls),
        r("yellows", "Yellow cards a match", "n2", |t| t.yellows),
        r("reds", "Red cards a match", "n2", |t| t.reds),
        r("corners", "Corners a match", "n1", |t| t.corners),
        r("penalties", "Penalty goals a match", "n2", |t| t.penalties),
        r("injuries", "Injuries a match", "n2", |t| t.injuries),
        r("rating", "Average player rating", "n2", |t| t.rating),
        r("energy_left", "Energy left at the end", "pct", |t| t.energy_left),
    ];
    Report { sim, matches: ta.matches.min(tb.matches), rows, seconds: start.elapsed().as_secs_f64() }
}

/// One side's averages in a head-to-head bench run.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Side {
    pub goals: f64,
    pub xg: f64,
    pub shots: f64,
    pub possession: f64,
    pub pass_completion: f64,
}

/// The career club's tactic against one club, many times.
#[derive(Debug, Clone, Serialize)]
pub struct VsReport {
    pub sim: Sim,
    pub matches: u32,
    pub opponent: String,
    pub tactic: String,
    pub home: bool,
    pub win: f64,
    pub draw: f64,
    pub loss: f64,
    pub us: Side,
    pub them: Side,
    pub seconds: f64,
}

/// Plays the career club (with its tactic, or a saved one by name)
/// against any club `n` times, with different seeds, and averages it.
/// Nothing in the save changes.
pub fn tactic_vs(world: &World, career: &Career, opponent: u32, home: bool, saved: Option<&str>, sim: Sim, n: usize) -> Result<VsReport, String> {
    let start = std::time::Instant::now();
    let me = career.club_id;
    if opponent == me {
        return Err("Pick another club.".into());
    }
    let opp_name = world.club(opponent).map(|c| c.name.clone()).ok_or("There is no such club.")?;
    let mut c2 = career.clone();
    let tactic_name = match saved {
        Some(name) if !name.is_empty() => {
            let cs = c2.clubs.get_mut(&me).ok_or("no club")?;
            let t = cs.saved_tactics.iter().find(|t| t.name == name).ok_or("There is no saved tactic of that name.")?.tactic.clone();
            let keep = cs.tactic.clone();
            cs.tactic = crate::tactics::Tactic { lineup: if t.slots() == keep.slots() { keep.lineup } else { vec![] }, bench: keep.bench, ..t };
            name.to_string()
        }
        _ => "Your current tactic".to_string(),
    };
    let ours = sheets::build_sheet(world, &c2, me, !home);
    let theirs = sheets::build_sheet(world, &c2, opponent, home);
    let (hs, as_) = if home { (&ours, &theirs) } else { (&theirs, &ours) };
    let cores = std::thread::available_parallelism().map(|c| c.get()).unwrap_or(1).min(16);
    let n = n.clamp(1, 1000);
    let outcomes: Vec<MatchOutcome> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..cores)
            .map(|c| {
                s.spawn(move || {
                    (c..n)
                        .step_by(cores)
                        .map(|i| {
                            let cond = MatchConditions {
                                pitch_length: 105.0,
                                pitch_width: 68.0,
                                weather: Weather::Clear,
                                home_advantage: true,
                                referee_strictness: 50,
                                referee: Default::default(),
                                pitch: crate::matchsim::NEUTRAL_PITCH,
                                temperature: 14,
                                knockout: false,
                                seed: i as u64 * 104_729 + 17,
                                aggregate: [0, 0],
                            };
                            match sim {
                                Sim::Engine => engine::simulate_with(hs, as_, &cond, false),
                                Sim::Quick => quick::simulate(hs, as_, &cond),
                            }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let (u, t) = if home { (0usize, 1usize) } else { (1, 0) };
    let g = outcomes.len().max(1) as f64;
    let mut r = VsReport {
        sim,
        matches: outcomes.len() as u32,
        opponent: opp_name,
        tactic: tactic_name,
        home,
        win: 0.0,
        draw: 0.0,
        loss: 0.0,
        us: Side::default(),
        them: Side::default(),
        seconds: 0.0,
    };
    for o in &outcomes {
        let goals = [f64::from(o.home_goals), f64::from(o.away_goals)];
        match goals[u].total_cmp(&goals[t]) {
            std::cmp::Ordering::Greater => r.win += 1.0,
            std::cmp::Ordering::Equal => r.draw += 1.0,
            std::cmp::Ordering::Less => r.loss += 1.0,
        }
        for (side, k) in [(&mut r.us, u), (&mut r.them, t)] {
            let st = &o.stats[k];
            side.goals += goals[k];
            side.xg += f64::from(st.xg);
            side.shots += f64::from(st.shots);
            side.possession += f64::from(st.possession);
            side.pass_completion += if st.passes > 0 { f64::from(st.passes_completed) / f64::from(st.passes) * 100.0 } else { 0.0 };
        }
    }
    for v in [&mut r.win, &mut r.draw, &mut r.loss] {
        *v = *v / g * 100.0;
    }
    for side in [&mut r.us, &mut r.them] {
        for v in [&mut side.goals, &mut side.xg, &mut side.shots, &mut side.possession, &mut side.pass_completion] {
            *v /= g;
        }
    }
    r.seconds = start.elapsed().as_secs_f64();
    Ok(r)
}
