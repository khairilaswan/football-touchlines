//! Realism gates: plays full-engine matches and compares them with real
//! football. `cargo run --release -p fsw-core --example realism -- [matches] [tier]`
//!
//! Every match has its own seed, so the totals do not depend on the number
//! of cores. Set EFFORT=1 to play every fixture three times, with the home
//! side on Standard, Push hard and Conserve, and see what each lever is
//! worth. The quick sim's condition loss is shown next to the engine's.
//! Top-flight matches have VAR, as the career gives them.
//! Set FSW_REPLAY_DIR to a fresh directory to audit the same matches
//! with tools/match-audit.ts. Export does not alter any gate.
use fsw_core::career::{self, sheets, Seat};
use fsw_core::matchsim::realism::{self, RealismReport};
use fsw_core::matchsim::{engine, quick, MatchConditions, RefereeStyle, TeamSheet, Weather};
use fsw_core::model::Position;
use fsw_core::tactics::Amount;
use fsw_core::{generate, Pack};

fn conditions(seed: u64, var: bool) -> MatchConditions {
    MatchConditions {
        pitch_length: 105.0,
        pitch_width: 68.0,
        weather: Weather::Clear,
        home_advantage: true,
        referee_strictness: 50,
        referee: RefereeStyle { var: if var { 60 } else { 0 }, ..Default::default() },
        pitch: fsw_core::matchsim::NEUTRAL_PITCH,
        temperature: 14,
        knockout: false,
        seed,
        aggregate: [0, 0],
    }
}

#[derive(Default, Clone)]
struct Side {
    report: RealismReport,
    goals_for: f64,
    goals_against: f64,
    fitness_end: f64,
    fitness_n: f64,
    quick_lost: f64,
    quick_n: f64,
}

fn add(t: &mut Side, s: &Side) {
    t.report.add(&s.report);
    t.goals_for += s.goals_for;
    t.goals_against += s.goals_against;
    t.fitness_end += s.fitness_end;
    t.fitness_n += s.fitness_n;
    t.quick_lost += s.quick_lost;
    t.quick_n += s.quick_n;
}

fn play(hs: &TeamSheet, as_: &TeamSheet, seed: u64, var: bool) -> Side {
    let cond = conditions(seed, var);
    let o = engine::simulate_with(hs, as_, &cond, true);
    if let Some(dir) = std::env::var_os("FSW_REPLAY_DIR") {
        use std::io::{BufWriter, Write};
        let path = std::path::Path::new(&dir).join(format!("{seed}.json"));
        let file = std::fs::File::create_new(path).expect("use a fresh FSW_REPLAY_DIR for each run");
        let mut out = BufWriter::new(file);
        serde_json::to_writer(&mut out, o.replay.as_ref().expect("missing replay")).expect("write replay");
        out.flush().expect("flush replay");
    }
    let report = realism::measure(&o, hs, as_);
    let mut s = Side { report, goals_for: f64::from(o.home_goals), goals_against: f64::from(o.away_goals), ..Default::default() };
    for p in o.players.iter().filter(|p| p.team == 0 && p.minutes >= 90) {
        if hs.starters.iter().any(|m| m.id == p.id && m.natural_position != Position::GK) {
            s.fitness_end += f64::from(p.condition_after);
            s.fitness_n += 1.0;
        }
    }
    let q = quick::simulate(hs, as_, &cond);
    for p in q.players.iter().filter(|p| p.minutes >= 90) {
        let sheet = if p.team == 0 { hs } else { as_ };
        if let Some(m) = sheet.starters.iter().find(|m| m.id == p.id && m.natural_position != Position::GK) {
            s.quick_lost += f64::from((m.condition - p.condition_after).max(0.0));
            s.quick_n += 1.0;
        }
    }
    s
}

fn main() {
    if let Ok(k) = std::env::var("KNOBS") {
        for kv in k.split(',').filter(|s| !s.is_empty()) {
            let (key, v) = kv.split_once('=').unwrap();
            let r = fsw_core::tuning::set(key, v.parse().unwrap());
            eprintln!("knob {key} -> {r:?}");
        }
    }
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(48);
    let tier: u8 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let effort = std::env::var("EFFORT").is_ok();
    if let Some(dir) = std::env::var_os("FSW_REPLAY_DIR") {
        assert!(!effort, "replay export requires one effort mode per seed");
        std::fs::create_dir_all(&dir).expect("create replay directory");
        assert!(std::fs::read_dir(dir).expect("read replay directory").next().is_none(), "use an empty FSW_REPLAY_DIR");
    }
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    let clubs: Vec<u32> = world.clubs.iter().filter(|c| c.tier == tier).map(|c| c.id).collect();
    let cores = std::thread::available_parallelism().map(|c| c.get()).unwrap_or(1).min(16);
    let modes: Vec<(&str, Amount)> =
        if effort { vec![("Standard", Amount::Standard), ("Push hard", Amount::More), ("Conserve", Amount::Less)] } else { vec![("Standard", Amount::Standard)] };
    let (world, career, clubs) = (&world, &career, &clubs);
    let mut base: Option<Side> = None;
    for (label, mode) in modes {
        let t0 = std::time::Instant::now();
        let parts: Vec<Side> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..cores)
                .map(|c| {
                    s.spawn(move || {
                        let mut tot = Side::default();
                        for i in (c..n).step_by(cores) {
                            let (h, a) = (clubs[i % clubs.len()], clubs[(i * 7 + 3) % clubs.len()]);
                            if h == a {
                                continue;
                            }
                            let mut hs = sheets::build_sheet(world, career, h, false);
                            let as_ = sheets::build_sheet(world, career, a, true);
                            hs.instructions.advanced.energy_effort = mode;
                            add(&mut tot, &play(&hs, &as_, i as u64 * 7919 + 1, tier == 1 && std::env::var("NOVAR").is_err()));
                        }
                        tot
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mut t = Side::default();
        for p in &parts {
            add(&mut t, p);
        }
        let m = t.report.matches;
        println!("\n=== {label}: tier {tier}, {m} matches ({:.1}s) ===", t0.elapsed().as_secs_f64());
        let gates = t.report.gates();
        print!("{}", realism::table(&gates));
        let missed = gates.iter().filter(|g| !g.pass()).count();
        println!("{} of {} gates met", gates.len() - missed, gates.len());
        println!(
            "home goals for/against {:.2} / {:.2}; home full-90 outfield fitness at the end {:.3}",
            t.goals_for / m,
            t.goals_against / m,
            t.fitness_end / t.fitness_n.max(1.0)
        );
        println!(
            "condition lost by full-90 outfielders: engine {:.3}, quick sim {:.3}",
            t.report.condition_lost / t.report.full90_outfielders.max(1.0),
            t.quick_lost / t.quick_n.max(1.0)
        );
        println!(
            "per match: possessions {:.0}, replay turnovers {:.0}, interceptions {:.1}, clearances {:.1}, long-ball completion {:.0}%",
            t.report.per_match(t.report.possessions),
            t.report.per_match(t.report.replay_turnovers),
            t.report.per_match(t.report.interceptions),
            t.report.per_match(t.report.clearances),
            100.0 * t.report.long_balls_completed / t.report.long_balls.max(1.0)
        );
        println!(
            "per match: lost passes won by recoveries {:.1} (headed, loose or blocked), throw-ins {:.1}, goal kicks {:.1}, ball in play {:.1} min",
            t.report.per_match(t.report.recoveries),
            t.report.per_match(t.report.throw_ins),
            t.report.per_match(t.report.goal_kicks),
            t.report.per_match(t.report.live_minutes)
        );
        match &base {
            None => base = Some(t),
            Some(b) => {
                let gd = (t.goals_for - t.goals_against) / m - (b.goals_for - b.goals_against) / b.report.matches;
                let fit = t.fitness_end / t.fitness_n.max(1.0) - b.fitness_end / b.fitness_n.max(1.0);
                println!("against Standard: goal difference {gd:+.2} a match, full-time fitness {fit:+.3}");
            }
        }
    }
}
