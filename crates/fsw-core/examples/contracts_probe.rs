//! Contract audit P2 parity probe: plays silent seasons with every club run
//! by the AI and prints, each season, what the contract work touches: club
//! balances and debt, fees, pre-contract moves, key players who reach
//! January in the last six months of their deals, and loans per club. It
//! uses only long-standing fields, so the same probe runs before and after
//! a change. It reports; it does not tune.
//!
//! cargo run --release -p fsw-core --example contracts_probe [seasons] [seed]
use std::collections::BTreeMap;

use fsw_core::career::market::DealKind;
use fsw_core::career::{self, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::{generate, Pack};

fn m(v: i64) -> String {
    format!("{:.1}m", v as f64 / 1e6)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seasons: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 3).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    let t = std::time::Instant::now();
    let mut done = 0;
    let mut january: Option<i32> = None;
    let mut loans_peak: (usize, usize) = (0, 0);
    let mut snap: BTreeMap<Id, career::Ledger> = BTreeMap::new();
    while done < seasons {
        let stop = career::advance(&mut world, &mut c, &pack);
        if !matches!(stop, Stop::SeasonEnd { .. }) {
            snap = c.clubs.iter().map(|(id, cs)| (*id, cs.ledger.clone())).collect();
            let (i, o) = loan_peaks(&world);
            loans_peak = (loans_peak.0.max(i), loans_peak.1.max(o));
        }
        if c.date.month == 1 && january != Some(c.date.year) {
            january = Some(c.date.year);
            print!("Jan {}: {:.1}% of AI key players in their last 6 months   ", c.date.year, unrenewed(&world, c.date.year) * 100.0);
        }
        match stop {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { year } => {
                done += 1;
                let pre = c.market.history.iter().filter(|n| n.kind == DealKind::PreContract && n.date >= Date::new(year, 7, 1)).count();
                let fees: i64 = c.market.history.iter().filter(|n| n.kind == DealKind::Permanent && n.date >= Date::new(year, 7, 1)).map(|n| n.fee).sum();
                let debt = world.clubs.iter().filter(|x| x.finances.balance < 0).count();
                let bal = |t: u8| {
                    let v: Vec<i64> = world.clubs.iter().filter(|x| x.tier == t).map(|x| x.finances.balance).collect();
                    v.iter().sum::<i64>() / v.len().max(1) as i64
                };
                let fb = |t: u8| {
                    let v: Vec<i64> = world.clubs.iter().filter(|x| x.tier == t).filter_map(|x| snap.get(&x.id)).map(|l| l.fees_and_bonuses).collect();
                    v.iter().sum::<i64>() / v.len().max(1) as i64
                };
                println!(
                    "\n{year}/{:02}  pre-contracts {pre}  fees {}  in debt {debt}/{}  balance {}/{}/{}/{}  fees+bonuses {}/{}  loans {}/{}",
                    (year + 1) % 100,
                    m(fees),
                    world.clubs.len(),
                    m(bal(1)),
                    m(bal(2)),
                    m(bal(3)),
                    m(bal(4)),
                    m(fb(1)),
                    m(fb(2)),
                    loans_peak.0,
                    loans_peak.1
                );
                loans_peak = (0, 0);
            }
            Stop::Sacked => unreachable!(),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    eprintln!("{seasons} seasons in {:.1}s", t.elapsed().as_secs_f32());
}

/// Share of AI clubs' key players (best 14 seniors, under 30, or under 33
/// for the best three) whose contracts end this coming 30 June.
fn unrenewed(world: &World, year: i32) -> f64 {
    let end = Date::new(year, 6, 30);
    let mut by: BTreeMap<Id, Vec<(u8, Id)>> = BTreeMap::new();
    for p in &world.players {
        if let (Some(c), SquadRole::Senior, None) = (p.club_id, p.squad, &p.loan) {
            by.entry(c).or_default().push((p.ability, p.id));
        }
    }
    let (mut key, mut last) = (0usize, 0usize);
    for (_, mut v) in by {
        v.sort_by(|a, b| b.cmp(a));
        for (rank, (_, id)) in v.iter().take(14).enumerate() {
            let p = world.player(*id).unwrap();
            if world.age(&p.person) >= if rank < 3 { 33 } else { 30 } {
                continue;
            }
            key += 1;
            if p.contract.as_ref().is_some_and(|c| c.expires <= end) {
                last += 1;
            }
        }
    }
    last as f64 / key.max(1) as f64
}

/// The most players any one club has on loan in, and out.
fn loan_peaks(world: &World) -> (usize, usize) {
    let mut inn: BTreeMap<Id, usize> = BTreeMap::new();
    let mut out: BTreeMap<Id, usize> = BTreeMap::new();
    for p in world.players.iter().filter(|p| world.age(&p.person) > 21) {
        if let (Some(l), Some(c)) = (&p.loan, p.club_id) {
            *inn.entry(c).or_insert(0) += 1;
            *out.entry(l.parent_id).or_insert(0) += 1;
        }
    }
    (inn.values().copied().max().unwrap_or(0), out.values().copied().max().unwrap_or(0))
}
