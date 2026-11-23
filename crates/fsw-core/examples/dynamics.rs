//! Prints a club's dressing room after some weeks: hierarchy, cliques,
//! happiness and why. `cargo run -p fsw-core --example dynamics [weeks] [seed]`.
use fsw_core::career::{advance, dynamics, new_career, Seat, Stop};
use fsw_core::Pack;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let weeks: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(7);
    let pack = Pack::england();
    let mut world = fsw_core::generate(&pack, seed);
    let club = if std::env::var("BEST2").is_ok() {
        world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id
    } else {
        world.competitions.iter().find(|c| c.tier == Some(2)).unwrap().club_ids[0]
    };
    let mut career = new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let end = career.date.add_days(weeks as i64 * 7);
    while career.date < end {
        match advance(&mut world, &mut career, &pack) {
            Stop::MatchDay { .. } => {
                fsw_core::career::play_match(&mut world, &mut career, &pack, false).unwrap();
            }
            Stop::Sacked | Stop::SeasonEnd { .. } => break,
            _ => {}
        }
    }
    let v = dynamics::view(&world, &career);
    let mut moods: Vec<i8> = v.players.iter().map(|p| p.happiness).collect();
    moods.sort();
    println!("moods {:?}; requests so far {}", moods, career.talk.comms.requests.len());
    println!("{} | happiness {} ({}), cohesion {} ({})", career.date, v.happiness, v.mood_word, v.cohesion, v.cohesion_word);
    for p in &v.players {
        let f: Vec<String> = p.factors.iter().filter(|f| f.value != 0).map(|f| format!("{} {:+}", f.label, f.value)).collect();
        println!(
            "{:<22} {:<18} inf {:>3} {:>4.1}y mood {:>4} -> {:>4}  {}",
            p.name,
            p.tier.label(),
            p.influence,
            p.years_at_club,
            p.happiness,
            p.heading,
            f.join(", ")
        );
    }
    for c in &v.cliques {
        println!("{} ({} members, mood {}): {}", c.name, c.members.len(), c.mood, c.bond);
    }
    for l in v.log.iter().take(10) {
        println!("log {}: {}", l.date, l.text);
    }
}
