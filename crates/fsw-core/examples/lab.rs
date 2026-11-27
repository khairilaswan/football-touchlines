//! The Match lab from the command line: plays a series between two top
//! clubs and prints the realism gates and how often each bookmark and
//! detector rule fired.
//!
//! cargo run --release -p fsw-core --example lab -- [matches] [threads] [seed]

use std::collections::BTreeMap;
use std::sync::Arc;

use fsw_core::lab::run::{self, Control, Group, Job, Layout, Seeds, Sim, Stop};
use fsw_core::lab::watch::Rules;
use fsw_core::lab::{default_conditions, report, segment, side, Pool, Setup};
use fsw_core::{generate, Pack};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let matches: u32 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(40);
    let threads: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(4);
    let seed: u64 = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(1);
    let world = generate(&Pack::standard(), 7);
    let mut top: Vec<_> = world.clubs.iter().filter(|c| c.tier == 1).collect();
    top.sort_by_key(|c| c.id);
    let setup = Setup {
        home: side::club_side(&world, None, top[0].id).unwrap(),
        away: side::club_side(&world, None, top[1].id).unwrap(),
        conditions: default_conditions(seed),
        knobs: Default::default(),
        switches: Vec::new(),
    };
    let pool = Pool { world: &world, extras: &[] };
    let rules = Rules { on: fsw_core::lab::watch::RULES.iter().map(|r| r.id.to_string()).collect(), ..Default::default() };
    let (seg, views) = segment(&pool, None, &setup, &rules, 0, "Default").unwrap();
    println!("{} v {} ({} v {} XI ability), {matches} matches on {threads} threads", views[0].name, views[1].name, views[0].xi_ability, views[1].xi_ability);
    let job = Job {
        layout: Layout::Series,
        groups: vec![Group { id: 0, label: "Default".into(), x: None, segment: Arc::new(seg) }],
        per_group: Some(matches),
        seeds: Seeds::Each { base: seed * 1000 },
        stop: Stop::default(),
        sim: Sim::Engine,
        threads,
        carry: None,
    };
    let ctrl = Control::new(&job);
    let t0 = std::time::Instant::now();
    run::run(ctrl.clone(), job);
    let p = ctrl.poll(0, 0);
    println!("{} in {:.1}s ({:.0} match minutes per second)\n", p.reason.unwrap_or_default(), t0.elapsed().as_secs_f64(), p.minutes_per_second);
    let gates = report::gates(&p.rows, 0);
    let (pass, all) = report::gate_score(&gates);
    println!("Realism gates: {pass} of {all} in band");
    for g in &gates {
        let mark = match g.verdict {
            report::Verdict::In => "  ok ",
            report::Verdict::Low => " LOW ",
            report::Verdict::High => "HIGH ",
        };
        println!(
            "{mark} {:<28} {:>9.2} ± {:<6.2} band {:.1} to {:.1}{}",
            g.label,
            g.stat.mean,
            g.stat.se,
            g.band.0,
            g.band.1,
            if g.clear_miss { "  (clear miss)" } else { "" }
        );
    }
    let mut counts: BTreeMap<String, (u32, String)> = BTreeMap::new();
    for m in &p.marks {
        let e = counts.entry(m.mark.rule.clone()).or_insert((0, format!("{:?}", m.mark.severity)));
        e.0 += 1;
    }
    println!("\nMarks per match:");
    for (rule, (n, sev)) in counts {
        println!("  {rule:<20} {sev:<10} {:.2}", f64::from(n) / f64::from(matches.max(1)));
    }
}
