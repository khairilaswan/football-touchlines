//! Proves the tuning defaults change nothing: plays a fixed world, a career
//! season and a batch of engine matches, and prints a fingerprint of the
//! results. Run it before and after moving numbers into the tuning registry;
//! the lines must match.
//!
//! cargo run --release -p fsw-core --example tuning_digest [seasons]
use std::hash::{Hash, Hasher};

use fsw_core::career::{self, sheets, Seat, Stop};
use fsw_core::matchsim::{engine, MatchConditions, Weather};
use fsw_core::{generate, Pack};

fn fp<T: serde::Serialize>(v: &T) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(v).unwrap().hash(&mut h);
    h.finish()
}

fn main() {
    let seasons: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    println!("world        {:016x}", fp(&world));
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    // A batch of engine matches between fixed sides.
    let mut goals = Vec::new();
    for i in 0..40u64 {
        let tier = 1 + (i % 4) as u8;
        let ids: Vec<u32> = world.clubs.iter().filter(|cl| cl.tier == tier).map(|cl| cl.id).collect();
        let (h, a) = (ids[i as usize % ids.len()], ids[(i as usize * 7 + 3) % ids.len()]);
        if h == a {
            continue;
        }
        let hs = sheets::build_sheet(&world, &c, h, false);
        let as_ = sheets::build_sheet(&world, &c, a, true);
        let cond = MatchConditions {
            pitch_length: 105.0,
            pitch_width: 68.0,
            weather: Weather::Clear,
            home_advantage: true,
            referee_strictness: 50,
            referee: Default::default(),
            pitch: fsw_core::matchsim::NEUTRAL_PITCH,
            temperature: 14,
            knockout: false,
            seed: i * 7919 + 1,
            aggregate: [0, 0],
        };
        let o = engine::simulate(&hs, &as_, &cond);
        goals.push((o.home_goals, o.away_goals, o.events.len()));
    }
    println!("engine       {:016x} ({} matches)", fp(&goals), goals.len());
    let mut done = 0;
    while done < seasons {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => done += 1,
            _ => {}
        }
    }
    println!("season world {:016x}", fp(&world));
    println!("season clubs {:016x}", fp(&c.clubs));
    println!("season inbox {:016x}", fp(&c.inbox));
    println!("season full  {:016x}", fp(&c));
}
