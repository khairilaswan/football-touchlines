//! Plays part of a season as a manager and prints what the Performance
//! Dynamics System did: how often each state started (whole world and the
//! human club), the human club's log and match reports.
//!
//! cargo run --release -p fsw-core --example pds [matches] [seed]

use std::collections::BTreeMap;

use fsw_core::career::{self, Seat, Stop};
use fsw_core::{generate, Pack};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let want: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(77);
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.preseason.auto = false;
    let mut played = 0;
    let mut started: BTreeMap<String, usize> = BTreeMap::new();
    let mut seen = 0;
    let mut carried: BTreeMap<String, usize> = BTreeMap::new();
    let mut live: BTreeMap<String, usize> = BTreeMap::new();
    let (mut changed, mut starters) = (0usize, 0usize);
    let t0 = std::time::Instant::now();
    while played < want {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                let m = career::play_match(&mut world, &mut c, &pack, false).unwrap();
                for sh in [&m.home, &m.away] {
                    for mp in sh.starters.iter() {
                        for s in &mp.pds.states {
                            *carried.entry(format!("{:?}", s.kind)).or_default() += 1;
                        }
                        if mp.pds.base.is_some() {
                            changed += 1;
                        }
                        starters += 1;
                    }
                }
                for mk in m.outcome.pds.iter().filter(|x| x.on) {
                    *live.entry(format!("{:?}", mk.kind)).or_default() += 1;
                }
                played += 1;
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            _ => {}
        }
        for e in c.pds.log.iter().skip(seen) {
            if e.on {
                *started.entry(format!("{:?}", e.kind)).or_default() += 1;
            }
        }
        seen = c.pds.log.len();
    }
    println!("{played} matches in {:.1}s", t0.elapsed().as_secs_f32());
    let mut v: Vec<_> = started.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    println!("States started (log):");
    for (k, n) in v {
        println!("  {k:24} {n}");
    }
    for (title, m) in [("Carried into the human club's matches (both sides' starters)", &carried), ("Started during those matches", &live)] {
        let mut v: Vec<_> = m.iter().collect();
        v.sort_by(|a, b| b.1.cmp(a.1));
        println!("{title}:");
        for (k, n) in v {
            println!("  {k:24} {n}");
        }
    }
    println!("Starters whose attributes changed: {changed} of {starters}");
    let holders = c.pds.players.len();
    let total: usize = c.pds.players.values().map(|l| l.len()).sum();
    println!("Players holding event states now: {holders} ({total} states)");
    println!("Team states now: {:?}", c.pds.teams.get(&club));
    println!("Manager: {:?}", c.pds.manager.iter().map(|s| s.kind).collect::<Vec<_>>());
    for r in c.pds.reports.iter().rev().take(4) {
        println!("\n{} ({})", r.title, r.date);
        for l in &r.lines {
            println!("  {:.1} {} - {}: {}", l.rating, l.name, l.headline, l.causes.join(", "));
        }
        for s in &r.swings {
            println!("  · {s}");
        }
    }
}
