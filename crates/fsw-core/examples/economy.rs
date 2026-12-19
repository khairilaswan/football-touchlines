//! Phase 2 gate report: plays silent seasons with every club run by the AI
//! (the career seat is owner only, so even that club's director is the AI)
//! and prints the economy each summer. It reports; it does not tune.
//!
//! cargo run --release -p fsw-core --example economy [seasons] [seed]
use std::collections::BTreeMap;

use fsw_core::career::market::{DealKind, Stage};
use fsw_core::career::{self, Seat, Stop};
use fsw_core::model::SquadRole;
use fsw_core::{generate, Pack};

fn m(v: i64) -> String {
    format!("{:.1}m", v as f64 / 1e6)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seasons: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(5);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 3).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    report(&world, &c, "start");
    let t = std::time::Instant::now();
    let mut done = 0;
    let mut snap: BTreeMap<u32, career::Ledger> = BTreeMap::new();
    while done < seasons {
        let stop = career::advance(&mut world, &mut c, &pack);
        if !matches!(stop, Stop::SeasonEnd { .. }) {
            snap = c.clubs.iter().map(|(id, cs)| (*id as u32, cs.ledger.clone())).collect();
        }
        match stop {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { year } => {
                done += 1;
                ledgers(&world, &snap);
                report(&world, &c, &format!("after {year}/{}", (year + 1) % 100));
            }
            Stop::Sacked => unreachable!(),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    eprintln!("{seasons} seasons in {:.1}s", t.elapsed().as_secs_f32());
}

/// Mean season ledger per tier (taken at the last stop before the rollover).
fn ledgers(world: &fsw_core::World, snap: &BTreeMap<u32, career::Ledger>) {
    println!("season ledger, mean per club:");
    println!("tier        tv  commercial     gate    prize    owner   player wages  staff wages  fees in  fees out  bonuses  other     net");
    for tier in 1..=5u8 {
        let ls: Vec<&career::Ledger> = world.clubs.iter().filter(|cl| cl.tier == tier).filter_map(|cl| snap.get(&(cl.id as u32))).collect();
        let n = ls.len().max(1) as i64;
        let s = |f: &dyn Fn(&career::Ledger) -> i64| ls.iter().map(|l| f(l)).sum::<i64>() / n;
        let inc = s(&|l| l.tv + l.commercial + l.sponsorship + l.gate + l.prize + l.owner_funding + l.transfers_in);
        let out = s(&|l| l.player_wages + l.staff_wages + l.transfers_out + l.fees_and_bonuses + l.academy + l.facilities + l.loans);
        println!(
            "{tier:>4} {:>9} {:>11} {:>8} {:>8} {:>8} {:>14} {:>12} {:>8} {:>9} {:>8} {:>6} {:>7}",
            m(s(&|l| l.tv)),
            m(s(&|l| l.commercial + l.sponsorship)),
            m(s(&|l| l.gate)),
            m(s(&|l| l.prize)),
            m(s(&|l| l.owner_funding)),
            m(s(&|l| l.player_wages)),
            m(s(&|l| l.staff_wages)),
            m(s(&|l| l.transfers_in)),
            m(s(&|l| l.transfers_out)),
            m(s(&|l| l.fees_and_bonuses)),
            m(s(&|l| l.academy + l.facilities + l.loans)),
            m(inc - out)
        );
    }
}

fn report(world: &fsw_core::World, c: &career::Career, label: &str) {
    println!("== {label} ({}), fee level x{:.2}", c.date, c.market.inflation);
    println!("tier  clubs  median bal   min bal   max bal  in debt  wage/wk med  squad med  avg XI ability");
    for tier in 1..=5u8 {
        let clubs: Vec<_> = world.clubs.iter().filter(|cl| cl.tier == tier).collect();
        let mut bal: Vec<i64> = clubs.iter().map(|cl| cl.finances.balance).collect();
        bal.sort();
        let mut wages: Vec<i64> = clubs.iter().map(|cl| fsw_core::career::market::weekly_wages(world, cl.id)).map(|(p, s)| p + s).collect();
        wages.sort();
        let mut squads: Vec<usize> = clubs.iter().map(|cl| world.squad(cl.id).filter(|p| p.squad == SquadRole::Senior).count()).collect();
        squads.sort();
        let xi: f64 = clubs
            .iter()
            .map(|cl| {
                let mut a: Vec<u8> = world.squad(cl.id).filter(|p| p.squad == SquadRole::Senior).map(|p| p.ability).collect();
                a.sort_unstable_by(|x, y| y.cmp(x));
                a.iter().take(11).map(|&x| f64::from(x)).sum::<f64>() / 11.0
            })
            .sum::<f64>()
            / clubs.len() as f64;
        let debt = bal.iter().filter(|&&b| b < 0).count();
        println!(
            "{tier:>4} {:>6} {:>12} {:>9} {:>9} {:>8} {:>12} {:>10} {:>15.1}",
            clubs.len(),
            m(bal[bal.len() / 2]),
            m(bal[0]),
            m(bal[bal.len() - 1]),
            debt,
            wages[wages.len() / 2],
            squads[squads.len() / 2],
            xi
        );
    }
    let room = world.clubs.iter().filter(|cl| fsw_core::career::market::wage_room(world, cl.id) > 0).count();
    let mut tb: Vec<i64> = world.clubs.iter().filter(|cl| cl.tier == 1).map(|cl| cl.finances.transfer_budget).collect();
    tb.sort();
    println!("clubs with wage room {room} of {}  tier 1 median transfer budget {}", world.clubs.len(), m(tb[tb.len() / 2]));
    let today = c.date;
    print!("seniors by age (count, mean ability):");
    for (lo, hi) in [(0u32, 20u32), (21, 23), (24, 26), (27, 29), (30, 32), (33, 99)] {
        let v: Vec<f64> = world
            .players
            .iter()
            .filter(|p| p.club_id.is_some() && p.squad == SquadRole::Senior)
            .filter(|p| (lo..=hi).contains(&p.person.birth_date.age_on(today)))
            .map(|p| f64::from(p.ability))
            .collect();
        print!("  {lo}-{hi}: {} {:.1}", v.len(), v.iter().sum::<f64>() / v.len().max(1) as f64);
    }
    println!();
    let total: i64 = world.clubs.iter().map(|cl| cl.finances.balance).sum();
    let free = world.players.iter().filter(|p| p.club_id.is_none()).count();
    let on_loan = world.players.iter().filter(|p| p.loan.is_some()).count();
    println!("money in clubs {}  players {}  free agents {free}  on loan {on_loan}", m(total), world.players.len());
    if !c.history.is_empty() {
        let mut kinds: BTreeMap<String, (usize, i64)> = BTreeMap::new();
        let year = c.history.last().unwrap().year;
        for n in c.market.news.iter().filter(|n| n.date >= fsw_core::date::Date::new(year, 7, 1)) {
            let e = kinds.entry(format!("{:?}", n.kind)).or_default();
            e.0 += 1;
            e.1 += n.fee;
        }
        let collapsed = c.market.deals.iter().filter(|d| d.stage == Stage::Collapsed).count();
        print!("moves last season:");
        for (k, (n, fee)) in &kinds {
            print!(" {k} {n} ({})", m(*fee));
        }
        println!("  | failed talks kept: {collapsed}");
        let big = c.market.news.iter().filter(|n| n.kind == DealKind::Permanent).max_by_key(|n| n.fee);
        if let Some(b) = big {
            println!("record fee: {}", b.text);
        }
    }
    println!();
}
