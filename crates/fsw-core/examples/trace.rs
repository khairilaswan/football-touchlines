//! Prints the first minutes of one match step by step, for debugging the
//! engine: `cargo run --release --example trace -- [seed]`.
use fsw_core::career::{self, sheets, Seat};
use fsw_core::matchsim::{engine, MatchConditions, Weather};
use fsw_core::{generate, Pack};

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let clubs: Vec<u32> = world.clubs.iter().filter(|c| c.tier == 1).map(|c| c.id).collect();
    let career = career::new_career(&mut world, clubs[0], Seat::club(true, false)).unwrap();
    let hs = sheets::build_sheet(&world, &career, clubs[1], false);
    let as_ = sheets::build_sheet(&world, &career, clubs[2], true);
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
        seed,
        aggregate: [0, 0],
    };
    engine::TRACE.store(true, std::sync::atomic::Ordering::Relaxed);
    let o = engine::simulate_with(&hs, &as_, &cond, false);
    for e in &o.events {
        println!("{:>3}' team {} {:?}", e.minute, e.team, e.kind);
    }
    println!("{} {}-{} {}", hs.name, o.home_goals, o.away_goals, as_.name);
}
