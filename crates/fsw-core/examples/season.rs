//! Plays one season headless and prints a summary.
use fsw_core::career::{self, Seat, Stop};
use fsw_core::{generate, Pack};

fn main() {
    // WORLD=england plays the English pyramid on its own.
    let pack = if std::env::var("WORLD").as_deref() == Ok("england") { Pack::england() } else { Pack::standard() };
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 3 && c.nation == "ENG").max_by_key(|c| c.reputation).unwrap().id;
    let start_balances: Vec<(u32, i64)> = world.clubs.iter().map(|c| (c.id, c.finances.balance)).collect();
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    let t = std::time::Instant::now();
    while let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
        let m = career::play_match(&mut world, &mut c, &pack, false).unwrap();
        let side = if m.fixture.home == club { &m.home } else { &m.away };
        let cond: f32 = side.starters.iter().map(|p| p.condition).sum::<f32>() / side.starters.len() as f32;
        let r = m.fixture.result.as_ref().unwrap();
        eprintln!(
            "{} {:?} {} {}-{} ({} starters, avg condition {:.2}, bench {})",
            m.fixture.date,
            m.fixture.kind,
            if m.fixture.home == club { "H" } else { "A" },
            r.home_goals,
            r.away_goals,
            side.starters.len(),
            cond,
            side.bench.len()
        );
    }
    println!("season in {:.1}s", t.elapsed().as_secs_f32());
    let rec = c.history.last().unwrap();
    for (comp, champ) in &rec.champions {
        println!("{} champions: {}", world.competition(*comp).unwrap().name, world.club(*champ).unwrap().name);
    }
    for (comp, w) in &rec.cup_winners {
        println!("{} winners: {}", world.competition(*comp).unwrap().name, world.club(*w).unwrap().name);
    }
    println!("user finished {} in comp {}", rec.user_position, rec.user_competition);
    // Finances by tier (start tier unknown after moves; use current).
    for tier in 1..=5u8 {
        let mut deltas: Vec<i64> = world
            .clubs
            .iter()
            .filter(|cl| cl.tier == tier)
            .map(|cl| cl.finances.balance - start_balances.iter().find(|(id, _)| *id == cl.id).unwrap().1)
            .collect();
        deltas.sort();
        println!("tier {tier}: balance change median {} min {} max {}", deltas[deltas.len() / 2], deltas[0], deltas[deltas.len() - 1]);
    }
    let cs = &c.clubs[&club];
    println!("user ledger: {:?}", cs.ledger);
    for m in c.inbox.iter().take(40) {
        println!("[{}] {}: {} — {}", m.date, m.from, m.subject, m.body);
    }
}
