//! One season of development: mean ability change by age band across the
//! world, for the user's club and for everyone else.
//! Run: cargo run --release --example development [seed]

use std::collections::BTreeMap;

use fsw_core::career::{self, Seat, Stop};
use fsw_core::{generate, Pack};

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let before: BTreeMap<u32, (u32, u8)> = world.players.iter().map(|p| (p.id, (world.age(&p.person), p.ability))).collect();
    loop {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    let band = |a: u32| match a {
        0..=18 => "<=18",
        19..=21 => "19-21",
        22..=24 => "22-24",
        25..=29 => "25-29",
        30..=31 => "30-31",
        32..=33 => "32-33",
        _ => "34+",
    };
    let mut sums: BTreeMap<&str, (f64, u32)> = BTreeMap::new();
    for p in &world.players {
        let Some(&(age, ab)) = before.get(&p.id) else { continue };
        let e = sums.entry(band(age)).or_default();
        e.0 += f64::from(p.ability) - f64::from(ab);
        e.1 += 1;
    }
    println!("band   players  mean ability change");
    for (b, (s, n)) in sums {
        println!("{b:6} {n:7}  {:+.2}", s / f64::from(n));
    }
}
