//! Opt-in movement integrator experiment. This module is absent from game builds.
use super::tests::{conditions, with_bench};
use super::*;
use std::time::Instant;

fn setup(seed: u64, steps: u32) -> Engine {
    let mut engine = Engine::new(with_bench(1), with_bench(2), conditions(seed), true);
    engine.movement_steps = steps;
    engine.keep_notes = true;
    engine
}

// A repeatable sprint, cut, reversal and stop. Sample the same instants for
// all contenders. Compare with a finer numerical solution, not real tracking data.
fn drill(steps: u32) -> Vec<(f32, f32)> {
    let mut engine = setup(3, steps);
    for (i, a) in engine.agents.iter_mut().enumerate() {
        a.on_pitch = i == 9;
    }
    let a = &mut engine.agents[9];
    a.x = 35.0;
    a.y = 35.0;
    a.vx = 0.0;
    a.vy = 0.0;
    a.busy = 0.0;
    let mut path = Vec::new();
    for tick in 0..120 {
        let a = &mut engine.agents[9];
        (a.tx, a.ty, a.tspeed) = match tick {
            0..30 => (70.0, 35.0, 8.0),
            30..60 => (50.0, 55.0, 7.0),
            60..95 => (35.0, 24.0, 8.0),
            _ => (40.0, 35.0, 0.0),
        };
        engine.integrate();
        engine.clock += DT;
        path.push(engine.pos(9));
    }
    path
}

#[test]
fn movement_drill_is_repeatable_and_converges() {
    let base = drill(1);
    assert_eq!(base, drill(1));
    let fine = drill(12);
    let error = |path: &[(f32, f32)]| path.iter().zip(&fine).map(|(&a, &b)| dist(a, b)).sum::<f32>();
    assert!(error(&base) > 0.0 && error(&drill(6)) < error(&base));
}

#[test]
#[ignore = "paired full-match CPU and gameplay benchmark"]
fn benchmark_movement_frequency() {
    const RATES: [u32; 4] = [1, 2, 3, 6];
    let reference = drill(12);
    // Same four seeds, rotating execution order to distribute warm-cache effects.
    let mut times = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut scores = [[(0, 0); 4]; 4];
    let mut totals = [(0_u32, 0_u32, 0.0_f32, 0_u32); 4];
    let mut warm = setup(1, 1);
    warm.run();
    for (trial, seed) in [3, 11, 19, 37].into_iter().enumerate() {
        for offset in 0..4 {
            let i = (trial + offset) % 4;
            let mut engine = setup(seed, RATES[i]);
            let start = Instant::now();
            engine.run();
            let out = engine.finish();
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            times[i].push(elapsed);
            let replay = out.replay.as_ref().unwrap();
            assert_eq!(replay.fps, 10.0);
            assert_eq!(replay.frames.len(), 47 * replay.ball_state.len());
            assert_eq!(replay.motion.len(), 66 * replay.ball_state.len());
            assert_eq!(replay.condition.len(), presentation::condition_bytes(replay.ball_state.len()));
            scores[i][trial] = (out.home_goals, out.away_goals);
            for team in &out.stats {
                totals[i].0 += team.shots as u32;
                totals[i].1 += team.passes as u32;
                totals[i].2 += team.xg;
                totals[i].3 += team.fouls as u32;
            }
            println!("seed={seed} movement_hz={} cpu_ms={elapsed:.1} score={}-{}", RATES[i] * HZ, out.home_goals, out.away_goals);
        }
    }
    for (i, steps) in RATES.into_iter().enumerate() {
        let path = drill(steps);
        let mean_cm = path.iter().zip(&reference).map(|(&a, &b)| dist(a, b)).sum::<f32>() * 100.0 / path.len() as f32;
        let changed = scores[i].iter().zip(&scores[0]).filter(|(a, b)| a != b).count();
        times[i].sort_by(f64::total_cmp);
        let median = (times[i][1] + times[i][2]) / 2.0;
        let (shots, passes, xg, fouls) = totals[i];
        println!(
            "{}Hz median_ms={median:.1} drill_cm={mean_cm:.2} changed={changed}/4 shots={shots} passes={passes} xg={xg:.2} fouls={fouls}",
            steps * HZ
        );
    }
}

/// Same test teams and weather, one pair per seed. Alternate which solver
/// runs first and leave replay capture off for both.
#[test]
#[ignore = "full gameplay distribution benchmark"]
fn paired_match_rates() {
    use rayon::prelude::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let count = std::env::var("FSW_PAIRS").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(1000);
    assert!(count > 0);
    let done = AtomicUsize::new(0);
    let pairs: Vec<_> = (1..=count)
        .into_par_iter()
        .map(|seed| {
            let mut results = [[0.0; 7]; 2];
            for i in [seed % 2, 1 - seed % 2] {
                let mut e = setup(seed as u64, [1, MOVEMENT_STEPS][i]);
                e.legacy_flight = i == 0;
                e.record = false;
                let now = Instant::now();
                e.run();
                let o = e.finish();
                let [a, b] = &o.stats;
                results[i] = [
                    o.home_goals as f64,
                    o.away_goals as f64,
                    (a.shots + b.shots) as f64,
                    (a.passes + b.passes) as f64,
                    (a.xg + b.xg) as f64,
                    (a.fouls + b.fouls) as f64,
                    now.elapsed().as_secs_f64(),
                ];
                assert!(results[i].iter().all(|v| v.is_finite()));
            }
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            if n % 25 == 0 {
                println!("Completed {n}/{count} pairs");
            }
            results
        })
        .collect();
    for i in 0..2 {
        let means = std::array::from_fn::<_, 7, _>(|k| pairs.iter().map(|p| p[i][k]).sum::<f64>() / count as f64);
        println!("{}Hz means [home, away, shots, passes, xg, fouls, elapsed_s] {means:.3?}", [10, 30][i]);
    }
    println!("Changed scores {}/{}", pairs.iter().filter(|p| p[0][..2] != p[1][..2]).count(), count);
}

#[test]
#[ignore = "write match viewer fixture"]
fn export_contact_replay() {
    let mut file = std::fs::File::create_new(std::env::var_os("FSW_REPLAY_OUT").unwrap()).unwrap();
    let mut e = setup(11, MOVEMENT_STEPS);
    e.run();
    serde_json::to_writer(&mut file, &e.finish()).unwrap();
}
