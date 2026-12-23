//! `fsw`: generate and inspect Football Simworld worlds from the terminal.
//!
//! Usage:
//!   fsw generate [--seed N] [--out world.fsw] [--json world.json] [--pack DIR]
//!   fsw inspect <world.fsw>

use std::path::PathBuf;
use std::process::ExitCode;

use fsw_core::model::CompetitionKind;
use fsw_core::summary::{club_rows, summarize};
use fsw_core::{db, validate, Pack, World};

fn usage() -> ExitCode {
    eprintln!("usage:\n  fsw generate [--seed N] [--out FILE.fsw] [--json FILE.json] [--pack DIR]\n  fsw inspect FILE.fsw");
    ExitCode::from(2)
}

fn report(world: &World) -> bool {
    let s = summarize(world);
    println!("Seed {} (generator v{}), {} starting {}", s.seed, s.generator_version, s.country, s.start_date);
    println!(
        "{} clubs ({} in playable leagues), {} players ({} senior, {} youth, {} free agents)",
        s.clubs, s.league_clubs, s.players, s.senior_players, s.youth_players, s.free_agents
    );
    println!("{} staff, {} owners, {} referees, {} agents, {} journalists", s.staff, s.owners, s.referees, s.agents, s.journalists);
    for comp in world.competitions.iter().filter(|c| c.kind == CompetitionKind::League) {
        let rows = club_rows(world, comp.id);
        let top: Vec<String> = rows.iter().take(3).map(|r| format!("{} ({})", r.name, r.average_ability)).collect();
        println!("  {:<34} {:>2} clubs, strongest: {}", comp.name, rows.len(), top.join(", "));
    }
    let problems = validate::validate(world);
    if problems.is_empty() {
        println!("Validation: OK");
        true
    } else {
        println!("Validation: {} problem(s)", problems.len());
        for p in problems.iter().take(20) {
            println!("  - {p}");
        }
        false
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        return usage();
    };
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    match cmd.as_str() {
        "generate" => {
            let seed = match flag("--seed").map(|s| s.parse::<u64>()) {
                Some(Ok(s)) => s,
                Some(Err(_)) => return usage(),
                None => 1,
            };
            let pack = match flag("--pack") {
                Some(dir) => match Pack::load(&PathBuf::from(dir)) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                },
                None => Pack::standard(),
            };
            let world = fsw_core::generate(&pack, seed);
            if let Some(out) = flag("--out") {
                if let Err(e) = db::save_world(&PathBuf::from(&out), &world) {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
                println!("Saved {out}");
            }
            if let Some(out) = flag("--json") {
                let text = serde_json::to_string_pretty(&world).expect("world serializes");
                if let Err(e) = std::fs::write(&out, text) {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
                println!("Wrote {out}");
            }
            if report(&world) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "inspect" => {
            let Some(path) = args.get(1) else {
                return usage();
            };
            match db::load_world(&PathBuf::from(path)) {
                Ok(world) => {
                    if report(&world) {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::FAILURE
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => usage(),
    }
}
