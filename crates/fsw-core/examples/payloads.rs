//! How big the main screens' answers are (JSON sent to the screen) and how
//! long they take, after a few weeks of a manager career.
//!
//! cargo run --release -p fsw-core --example payloads [days]
use std::time::Instant;

use fsw_core::career::{self, Seat, Stop};
use fsw_core::{generate, Pack};

fn main() {
    let days: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let pack = Pack::standard();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    for _ in 0..days {
        if let Stop::MatchDay { .. } = career::advance_day(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
        }
    }
    let (w, c) = (&world, &c);
    let mut rows: Vec<(&str, usize, f64)> = Vec::new();
    macro_rules! m {
        ($name:expr, $e:expr) => {{
            let t = Instant::now();
            let v = $e;
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            rows.push(($name, serde_json::to_string(&v).unwrap().len(), ms));
        }};
    }
    m!("header", career::view::header(w, c));
    m!("cups", career::view::cups(w, c));
    m!("tactic", career::view::tactic(w, c));
    m!("finances", career::view::finances(w, c));
    m!("history", career::view::history(w, c));
    m!("academy", career::academy::view(w, c));
    m!("board", career::board::view(w, c));
    m!("commercial", career::commercial::view(w, c));
    m!("dynamics", career::dynamics::view(w, c));
    m!("facilities", career::facilities::view(w, c));
    m!("inbox", career::inbox::view(w, c));
    m!("market", career::market::view(w, c));
    m!("news", career::news::feed(w, c));
    m!("pages list", career::pages::list(w, c));
    m!("recruit", career::recruit::view(w, c));
    m!("staffing", career::staffing::view(w, c));
    m!("tactics lab", career::tactics_lab::view(w, c));
    m!("training", career::training::view(w, c));
    m!("pds overview", career::pds::view::overview(w, c));
    m!("scouting overview", career::scouting::view::overview(w, c));
    m!("my profile", career::profile::my_profile(w, c));
    rows.sort_by_key(|r| std::cmp::Reverse(r.1));
    for (n, b, ms) in rows {
        println!("{n:<20} {:>9.1} KB {:>8.1} ms", b as f64 / 1024.0, ms);
    }
}
