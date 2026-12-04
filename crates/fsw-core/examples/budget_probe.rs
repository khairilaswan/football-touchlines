//! AI budgeting diagnostic: plays silent all-AI seasons and prints, for each
//! finished season and division, where the money went (average per club):
//! regular income, wages, bonuses and fees, transfers, other running costs,
//! and the budgets the boards then set for the new season; then one SUMMARY
//! line (clubs in debt, permanent fees, pre-contracts, key players in their
//! last six months in January, as `contracts_probe` counts them).
//!
//! The ledger columns come from the last stop before the rollover, so they
//! miss the close season's last weeks; `d.bal` (the change in the bank over
//! the season) is exact.
//!
//! cargo run --release -p fsw-core --example budget_probe [seasons] [seed]
//!
//! KNOBS="budget.ai.thin_reserves=0.3,..." plays with other settings;
//! BUDGET_CSV=path appends one row per club and season; DEALS=1 prints how
//! the season's AI deals ended.
use std::collections::BTreeMap;

use fsw_core::career::market::DealKind;
use fsw_core::career::{self, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::{generate, Pack};

fn k(v: f64) -> String {
    if v.abs() >= 1e6 {
        format!("{:.1}m", v / 1e6)
    } else {
        format!("{:.0}k", v / 1e3)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seasons: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2026);
    for kv in std::env::var("KNOBS").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').expect("key=value");
        let got = fsw_core::tuning::set(k, v.parse().expect("number"));
        println!("knob {k} = {got:?}");
        assert!(got.is_some(), "unknown knob {k}");
    }
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 3).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    let mut done = 0;
    let mut year = c.season.year;
    let mut snap: BTreeMap<Id, career::Ledger> = BTreeMap::new();
    // Each club's division while the season was played (promotion and
    // relegation have moved them by the time the ledgers are read).
    let mut tiers: BTreeMap<Id, u8> = BTreeMap::new();
    // ...and the season before, to see who went down or up last summer.
    let mut prev_tiers: BTreeMap<Id, u8> = world.clubs.iter().map(|x| (x.id, x.tier)).collect();
    let mut start_bal: BTreeMap<Id, i64> = world.clubs.iter().map(|x| (x.id, x.finances.balance)).collect();
    print_budgets(&world, "start");
    let mut january: Option<i32> = None;
    // Every AI deal seen: created, buyer, kind, last stage, note, fee.
    let mut deals: BTreeMap<u32, (Date, Id, String, String, String, i64)> = BTreeMap::new();
    let mut unren = 0.0;
    while done < seasons {
        let stop = career::advance(&mut world, &mut c, &pack);
        if c.date.month == 1 && january != Some(c.date.year) {
            january = Some(c.date.year);
            unren = unrenewed(&world, c.date.year) * 100.0;
        }
        if c.season.year != year {
            // start_season has wiped the ledgers: `snap` holds last season's.
            println!("== season {year}/{:02}", (year + 1) % 100);
            println!(
                "{:>4} {:>3} {:>4} {:>8} {:>8} {:>5} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8}",
                "tier", "n", "debt", "revenue", "wages", "w/rev", "bon+fee", "t.out", "t.in", "academy", "facil", "scout", "loans", "owner", "net", "d.bal"
            );
            for t in 1..=5u8 {
                let ids: Vec<Id> = tiers.iter().filter(|(_, &x)| x == t).map(|(id, _)| *id).collect();
                let n = ids.len().max(1) as f64;
                let debt = ids.iter().filter(|id| world.club(**id).unwrap().finances.balance < 0).count();
                // The league prize is paid at the rollover, after the last
                // snapshot: on average a division's pot over its clubs.
                let prize = [110e6, 12e6, 3e6, 1.1e6, 120e3][usize::from(t - 1)] / n;
                let sum = |f: &dyn Fn(&career::Ledger) -> i64| ids.iter().filter_map(|id| snap.get(id)).map(|l| f(l) as f64).sum::<f64>() / n;
                let rev = sum(&|l| l.gate + l.tv + l.commercial + l.sponsorship + l.prize) + prize;
                let wages = sum(&|l| l.player_wages + l.staff_wages);
                let dbal = ids.iter().map(|id| (world.club(*id).unwrap().finances.balance - start_bal.get(id).copied().unwrap_or(0)) as f64).sum::<f64>() / n;
                println!(
                    "{:>4} {:>3} {:>4} {:>8} {:>8} {:>4.0}% {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8}",
                    t,
                    ids.len(),
                    debt,
                    k(rev),
                    k(wages),
                    wages / rev.max(1.0) * 100.0,
                    k(sum(&|l| l.fees_and_bonuses)),
                    k(sum(&|l| l.transfers_out)),
                    k(sum(&|l| l.transfers_in)),
                    k(sum(&|l| l.academy)),
                    k(sum(&|l| l.facilities)),
                    k(sum(&|l| l.scouting)),
                    k(sum(&|l| l.loans)),
                    k(sum(&|l| l.owner_funding)),
                    k(sum(&|l| l.income() - l.expenses()) + prize),
                    k(dbal),
                );
            }
            let fees: i64 = c.market.history.iter().filter(|n| n.kind == DealKind::Permanent && n.date >= Date::new(year, 7, 1)).map(|n| n.fee).sum();
            let pre = c.market.history.iter().filter(|n| n.kind == DealKind::PreContract && n.date >= Date::new(year, 7, 1)).count();
            let debt = world.clubs.iter().filter(|x| x.finances.balance < 0).count();
            let (mut down, mut up) = (0, 0);
            for x in world.clubs.iter().filter(|x| x.finances.balance < 0) {
                match (prev_tiers.get(&x.id), tiers.get(&x.id)) {
                    (Some(a), Some(b)) if b > a => down += 1,
                    (Some(a), Some(b)) if b < a => up += 1,
                    _ => {}
                }
            }
            println!("in debt after being relegated {down}, promoted {up} at the start of the season");
            if let Ok(path) = std::env::var("BUDGET_CSV") {
                // One row per club: the season played, then the new budgets.
                use std::io::Write;
                let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
                let wages_now = fsw_core::career::market::all_weekly_wages(&world);
                for x in &world.clubs {
                    let Some(l) = snap.get(&x.id) else { continue };
                    let old = tiers.get(&x.id).copied().unwrap_or(x.tier);
                    let prize = [110e6, 12e6, 3e6, 1.1e6, 120e3][usize::from(old - 1)] / if old == 1 { 20.0 } else { 24.0 };
                    writeln!(
                        f,
                        "{year},{},{old},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                        x.id,
                        x.tier,
                        start_bal.get(&x.id).copied().unwrap_or(0),
                        x.finances.balance,
                        l.gate + l.tv + l.commercial + l.sponsorship + l.prize + prize as i64,
                        l.player_wages + l.staff_wages,
                        l.fees_and_bonuses,
                        l.transfers_out,
                        l.transfers_in,
                        l.loans,
                        x.finances.wage_budget_weekly * 52,
                        wages_now.get(&x.id).map(|(p, s)| p + s).unwrap_or(0) * 52,
                        x.finances.transfer_budget,
                        key_bill(&world, x.id) * 52,
                        world.players.iter().filter(|p| p.club_id == Some(x.id) && p.squad == SquadRole::Senior).count(),
                    )
                    .unwrap();
                }
            }
            if std::env::var("DEALS").is_ok() {
                let mut why: BTreeMap<String, (usize, i64)> = BTreeMap::new();
                for (created, to, kind, stage, note, fee) in deals.values() {
                    if *created < Date::new(year, 7, 1) || *created >= Date::new(year + 1, 7, 1) {
                        continue;
                    }
                    let t = tiers.get(to).copied().unwrap_or(0);
                    let note = if stage == "Collapsed" { note.clone() } else { String::new() };
                    let e = why.entry(format!("t{t} {kind} {stage} {note}")).or_insert((0, 0));
                    e.0 += 1;
                    e.1 += fee;
                }
                let mut v: Vec<_> = why.into_iter().collect();
                v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
                for (k, (n, fee)) in v.iter().take(40) {
                    println!("  deals {n:>4} {:>8}  {k}", self::k(*fee as f64));
                }
            }
            prev_tiers = tiers.clone();
            println!(
                "SUMMARY {year}: in debt {debt}/{}  fees {}  pre-contracts {pre}  key players unrenewed in Jan {unren:.0}%",
                world.clubs.len(),
                k(fees as f64)
            );
            print_budgets(&world, "new");
            start_bal = world.clubs.iter().map(|x| (x.id, x.finances.balance)).collect();
            year = c.season.year;
            done += 1;
        }
        if std::env::var("DEALS").is_ok() {
            for d in &c.market.deals {
                let why: String = d.note.chars().take(48).collect();
                deals.insert(d.id, (d.created, d.to, format!("{:?}", d.kind), format!("{:?}", d.stage), why, d.offer.fee));
            }
        }
        snap = c.clubs.iter().map(|(id, cs)| (*id, cs.ledger.clone())).collect();
        tiers = world.clubs.iter().map(|x| (x.id, x.tier)).collect();
        match stop {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::Sacked => unreachable!(),
            _ => {}
        }
    }
}

/// Budgets the boards have set, against the wage bill now.
fn print_budgets(world: &fsw_core::model::World, label: &str) {
    let wages = fsw_core::career::market::all_weekly_wages(world);
    println!("{:>4} {:>8} {:>8} {:>8} {:>8}   ({label} budgets)", "tier", "balance", "t.budget", "w.budget", "w.bill");
    for t in 1..=5u8 {
        let cl: Vec<_> = world.clubs.iter().filter(|x| x.tier == t).collect();
        let n = cl.len().max(1) as f64;
        let avg = |f: &dyn Fn(&fsw_core::model::Club) -> i64| cl.iter().map(|x| f(x) as f64).sum::<f64>() / n;
        println!(
            "{:>4} {:>8} {:>8} {:>8} {:>8}",
            t,
            k(avg(&|x| x.finances.balance)),
            k(avg(&|x| x.finances.transfer_budget)),
            k(avg(&|x| x.finances.wage_budget_weekly * 52)),
            k(avg(&|x| wages.get(&x.id).map(|(p, s)| p + s).unwrap_or(0) * 52)),
        );
    }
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

/// Weekly wages of a club's best fourteen seniors.
fn key_bill(world: &World, club: Id) -> i64 {
    let mut v: Vec<(u8, i64)> = world
        .players
        .iter()
        .filter(|p| p.club_id == Some(club) && p.squad == SquadRole::Senior && p.loan.is_none())
        .map(|p| (p.ability, p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0)))
        .collect();
    v.sort_by(|a, b| b.cmp(a));
    v.iter().take(14).map(|x| x.1).sum()
}
