//! Speed and determinism report.
//!
//! cargo run --release -p fsw-core --example perf [days] [seasons]
//!
//! 1. Continue: a manager career pressing Continue one day at a time for
//!    `days` days (default 60), playing their own matches unwatched.
//! 2. Season: a full season with every club run by the AI (default 1).
//!
//! Each part prints its time and a digest of the whole saved world and
//! career, so two runs (or a run with `FSW_THREADS=1`) can be compared:
//! the digests must match exactly.
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use fsw_core::career::{self, Seat, Stop};
use fsw_core::{generate, Pack};

fn digest(world: &fsw_core::World, c: &career::Career) -> String {
    let mut h = DefaultHasher::new();
    serde_json::to_string(world).unwrap().hash(&mut h);
    serde_json::to_string(c).unwrap().hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Follows the home nation's leagues in full, as a new game does by default
/// (`FOLLOW=all` follows every league).
fn follow_home(world: &fsw_core::World, c: &mut career::Career) {
    if std::env::var("FOLLOW").as_deref() != Ok("all") {
        c.active_leagues = career::profile::league_choices(world).into_iter().filter(|l| l.default_on).map(|l| l.id).collect();
    }
}

/// Times a full save, a second save over it, and loading it back.
fn saves(world: &fsw_core::World, c: &career::Career) {
    let dir = std::env::temp_dir().join("fsw-perf");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("perf.fsw");
    let _ = std::fs::remove_file(&path);
    let cj = serde_json::to_string(c).unwrap();
    let wj = serde_json::to_string(world).unwrap();
    let z = |s: &str| zstd::bulk::compress(s.as_bytes(), 3).unwrap().len() as f64 / 1e6;
    println!("sizes: career {:.1} MB (zstd {:.1}), world {:.1} MB (zstd {:.1})", cj.len() as f64 / 1e6, z(&cj), wj.len() as f64 / 1e6, z(&wj));
    if std::env::var("FSW_SIZES").is_ok() {
        let v = serde_json::to_value(c).unwrap();
        let mut f: Vec<(String, usize)> = v.as_object().unwrap().iter().map(|(k, x)| (k.clone(), serde_json::to_string(x).unwrap().len())).collect();
        f.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (k, n) in f.iter().take(15) {
            println!("    career.{k}: {:.2} MB", *n as f64 / 1e6);
        }
    }
    let t = Instant::now();
    fsw_core::db::save_career(&path, world, c).unwrap();
    let first = t.elapsed().as_secs_f32();
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let t = Instant::now();
    fsw_core::db::save_career(&path, world, c).unwrap();
    let again = t.elapsed().as_secs_f32();
    let t = Instant::now();
    let (w2, c2) = fsw_core::db::load_career(&path).unwrap();
    let load = t.elapsed().as_secs_f32();
    // Compared as JSON values: maps compare by content, not by the order a
    // hash map happens to list them in.
    let (a, b) = (serde_json::to_value(c).unwrap(), serde_json::to_value(c2.as_ref().unwrap()).unwrap());
    // Loading fills in values older worlds lack; do the same here first.
    let mut filled = world.clone();
    fsw_core::attrs::fill_world(&mut filled);
    fsw_core::database::fill_world(&mut filled);
    let (wa, wb) = (serde_json::to_value(&filled).unwrap(), serde_json::to_value(&w2).unwrap());
    let same = a == b && wa == wb;
    if !same {
        for (k, x) in a.as_object().unwrap() {
            if b.get(k) != Some(x) {
                println!("    differs after loading: career.{k}");
            }
        }
        for (k, x) in wa.as_object().unwrap() {
            if wb.get(k) != Some(x) {
                println!("    differs after loading: world.{k}");
                if let (Some(xa), Some(xb)) = (x.as_array(), wb.get(k).and_then(|v| v.as_array())) {
                    println!("      {} v {} records", xa.len(), xb.len());
                    if let Some((i, (ra, rb))) = xa.iter().zip(xb).enumerate().find(|(_, (ra, rb))| ra != rb) {
                        for (f, va) in ra.as_object().unwrap() {
                            if rb.get(f) != Some(va) {
                                match (va.as_object(), rb.get(f).and_then(|v| v.as_object())) {
                                    (Some(oa), Some(ob)) => {
                                        for (g, ga) in oa {
                                            if ob.get(g) != Some(ga) {
                                                println!("      record {i} field {f}.{g}: {} v {}", ga, ob.get(g).map(|v| v.to_string()).unwrap_or_default());
                                            }
                                        }
                                    }
                                    _ => println!("      record {i} field {f}: {} v {}", va, rb.get(f).map(|v| v.to_string()).unwrap_or_default()),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "save: first {:.0} ms, again {:.0} ms, load {:.0} ms, file {:.1} MB, loads back the same: {same}",
        first * 1000.0,
        again * 1000.0,
        load * 1000.0,
        size as f64 / 1e6
    );
}

fn report() {
    for (name, d, n) in fsw_core::par::profile::take().into_iter().take(25) {
        println!("    {name:<32} {:>8.0} ms  ({n} calls)", d.as_secs_f64() * 1000.0);
    }
}

fn main() {
    fsw_core::par::profile::enable();
    let args: Vec<String> = std::env::args().collect();
    let days: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seasons: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let pack = if std::env::var("WORLD").as_deref() == Ok("england") { Pack::england() } else { Pack::standard() };
    println!("threads: {}", fsw_core::par::threads());

    // An older save (OLD_SAVE=path, written by an earlier build) loads and plays on.
    if let Ok(p) = std::env::var("OLD_SAVE") {
        let t = Instant::now();
        let (mut world, c) = fsw_core::db::load_career(std::path::Path::new(&p)).unwrap();
        let mut c = c.expect("a career in the old save");
        println!("old save: loaded in {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
        for _ in 0..14 {
            if let Stop::MatchDay { .. } = career::advance_day(&mut world, &mut c, &pack) {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
        }
        let out = std::env::temp_dir().join("fsw-perf-old.fsw");
        fsw_core::db::save_career(&out, &world, &c).unwrap();
        let (_, c2) = fsw_core::db::load_career(&out).unwrap();
        println!("old save: played two weeks to {}, saved in the new format and loaded again: {}", c.date, c2.is_some());
        return;
    }

    // 1. Continue, one day at a time, as a manager.
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    follow_home(&world, &mut c);
    let t = Instant::now();
    let mut matches = 0;
    let mut slowest = 0f32;
    for _ in 0..days {
        let d = Instant::now();
        match career::advance_day(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
                matches += 1;
            }
            Stop::Sacked => break,
            _ => {}
        }
        slowest = slowest.max(d.elapsed().as_secs_f32());
    }
    let total = t.elapsed().as_secs_f32();
    println!(
        "continue: {days} days ({matches} own matches) in {total:.2}s, {:.0} ms a day, slowest day {:.0} ms, digest {}",
        total * 1000.0 / days as f32,
        slowest * 1000.0,
        digest(&world, &c)
    );
    report();
    saves(&world, &c);

    // 2. Whole seasons, every club run by the AI.
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 3).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    follow_home(&world, &mut c);
    let t = Instant::now();
    let mut done = 0;
    while done < seasons {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => done += 1,
            _ => {}
        }
    }
    println!("season: {seasons} season(s) in {:.2}s, digest {}", t.elapsed().as_secs_f32(), digest(&world, &c));
    report();
}
