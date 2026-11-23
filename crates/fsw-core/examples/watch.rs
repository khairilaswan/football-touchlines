//! Plays a career's first few matches with and without recording, to check that
//! recording a replay does not change how the engine plays.
use fsw_core::career::{self, Seat, Stop};
use fsw_core::{generate, Pack};

fn main() {
    let pack = Pack::england();
    let watch = std::env::args().nth(1).as_deref() == Some("watch");
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    for _ in 0..8 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                let m = career::play_match(&mut world, &mut c, &pack, watch).unwrap();
                let o = &m.outcome;
                println!(
                    "{} v {}: {}-{} shots {}-{} tackles {}-{} poss {:.0}",
                    m.home.short_name,
                    m.away.short_name,
                    o.home_goals,
                    o.away_goals,
                    o.stats[0].shots,
                    o.stats[1].shots,
                    o.stats[0].tackles,
                    o.stats[1].tackles,
                    o.stats[0].possession
                );
            }
            _ => break,
        }
    }
}
