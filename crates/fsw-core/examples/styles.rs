//! Plays one squad with each playing style against a copy of itself in a
//! balanced 4-4-2, to spot a style that breaks the match.
//! `cargo run --release --example styles -- [games per style]`
use fsw_core::career::{self, sheets, Seat};
use fsw_core::matchsim::{engine, MatchConditions, Weather};
use fsw_core::tactics::{styles, Instructions, Tactic};
use fsw_core::{generate, Pack};

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(30);
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    career::set_tactic(&mut career, Tactic::new("4-4-2", Instructions::balanced())).unwrap();
    let reference = sheets::build_sheet(&world, &career, club, false);
    println!("{:<20} {:>6} {:>6} {:>6} {:>6} {:>6}", "style", "shots", "agnst", "goals", "agnst", "poss");
    let mut runs: Vec<(String, Tactic)> = styles::styles().into_iter().map(|s| (s.name.to_string(), s.tactic)).collect();
    if let Ok(name) = std::env::var("BISECT") {
        // One style with each of its settings put back to the balanced default.
        let base = styles::by_name(&name).expect("style").tactic;
        let plain = Instructions::balanced();
        let a = serde_json::to_value(&base.instructions).unwrap();
        let b = serde_json::to_value(&plain).unwrap();
        runs = vec![(name.clone(), base.clone())];
        for (k, v) in a.as_object().unwrap() {
            if b[k] != *v {
                let mut j = a.clone();
                j[k] = b[k].clone();
                let mut t = base.clone();
                t.instructions = serde_json::from_value(j).unwrap();
                runs.push((format!("-{k}"), t));
            }
        }
        let mut t = base.clone();
        t.plans = vec![];
        runs.push(("-roles".into(), t));
    }
    for (name, tactic) in runs {
        let mut t = tactic;
        t.auto_select = true;
        career::set_tactic(&mut career, t).unwrap();
        let me = sheets::build_sheet(&world, &career, club, false);
        let (mut sf, mut sa, mut gf, mut ga, mut poss) = (0u32, 0u32, 0u32, 0u32, 0f32);
        for k in 0..n {
            let home = k % 2 == 0;
            let cond = MatchConditions {
                pitch_length: 105.0,
                pitch_width: 68.0,
                weather: Weather::Clear,
                home_advantage: false,
                referee_strictness: 50,
                referee: Default::default(),
                pitch: fsw_core::matchsim::NEUTRAL_PITCH,
                temperature: 14,
                knockout: false,
                seed: k as u64 * 31 + 7,
                aggregate: [0, 0],
            };
            let o = if home { engine::simulate_with(&me, &reference, &cond, false) } else { engine::simulate_with(&reference, &me, &cond, false) };
            let (us, them) = if home { (0, 1) } else { (1, 0) };
            sf += u32::from(o.stats[us].shots);
            sa += u32::from(o.stats[them].shots);
            let g = [o.home_goals, o.away_goals];
            gf += u32::from(g[us]);
            ga += u32::from(g[them]);
            poss += o.stats[us].possession;
        }
        let m = n as f32;
        println!("{:<20} {:>6.1} {:>6.1} {:>6.2} {:>6.2} {:>6.0}", name, sf as f32 / m, sa as f32 / m, gf as f32 / m, ga as f32 / m, poss / m);
    }
}
