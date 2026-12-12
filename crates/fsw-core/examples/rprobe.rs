//! Temporary probe for the 11 Dec external test report. Copy into
//! crates/fsw-core/examples, run `cargo run --release -p fsw-core --example rprobe -- [matches]`,
//! delete after. Pair with diag-foul.patch for the DIAG FOUL lines (stderr).
use fsw_core::career::{self, sheets, Seat};
use fsw_core::matchsim::analysis::Phase;
use fsw_core::matchsim::engine::NoteKind;
use fsw_core::matchsim::{engine, EventKind, MatchConditions, RefereeStyle, Weather};
use fsw_core::model::Position;
use fsw_core::{generate, Pack};
use std::collections::HashMap;

fn conditions(seed: u64) -> MatchConditions {
    MatchConditions {
        pitch_length: 105.0,
        pitch_width: 68.0,
        weather: Weather::Clear,
        home_advantage: true,
        referee_strictness: 50,
        referee: RefereeStyle { var: 60, ..Default::default() },
        pitch: fsw_core::matchsim::NEUTRAL_PITCH,
        temperature: 14,
        knockout: false,
        seed,
        aggregate: [0, 0],
    }
}

#[derive(Default, Clone)]
struct T {
    m: f64,
    reds: f64,
    red_dogso_out: f64,
    red_dogso_box: f64,
    red_horror: f64,
    red_second_yellow: f64,
    red_other: f64,
    dive_yellows: f64,
    pens: f64,
    shots: f64,
    shots_out_box: f64,
    shot_dist: [f64; 5], // <11, 11-16.5, 16.5-20, 20-25, 25+
    goals_dist: [f64; 5],
    passes: f64,
    aba: f64,
    gk_live_frames: f64,
    gk_behind_frames: f64,
    gk_behind_max: f64,
    peak_speed: f64,
    peak_speed_1s: f64,
    players_over_10: f64,
    offsides: f64,
    live_frames: f64,
    frames: f64,
    dead_m: f64,
    dead_fast_m: f64,
    hir_poss: f64,
    hir_def: f64,
    hir_after_turn: f64,
    out_min: f64,
    miss_shots: f64,
    miss_kept: f64,
    bin_xg: [f64; 4],
    bin_g: [f64; 4],
    bin_n: [f64; 4],
}

fn add(a: &mut T, b: &T) {
    macro_rules! s { ($($f:ident),*) => { $(a.$f += b.$f;)* } }
    s!(m, reds, red_dogso_out, red_dogso_box, red_horror, red_second_yellow, red_other, dive_yellows, pens, shots, shots_out_box, passes, aba, gk_live_frames, gk_behind_frames, players_over_10, offsides, live_frames, frames, dead_m, dead_fast_m, hir_poss, hir_def, hir_after_turn, out_min, miss_shots, miss_kept);
    for k in 0..4 {
        a.bin_xg[k] += b.bin_xg[k];
        a.bin_g[k] += b.bin_g[k];
        a.bin_n[k] += b.bin_n[k];
    }
    for k in 0..5 {
        a.shot_dist[k] += b.shot_dist[k];
        a.goals_dist[k] += b.goals_dist[k];
    }
    a.gk_behind_max = a.gk_behind_max.max(b.gk_behind_max);
    a.peak_speed = a.peak_speed.max(b.peak_speed);
    a.peak_speed_1s = a.peak_speed_1s.max(b.peak_speed_1s);
}

fn measure(o: &fsw_core::matchsim::MatchOutcome, gk_slots: &[usize], skill: &HashMap<u32, (u8, u8)>) -> T {
    let mut t = T { m: 1.0, ..Default::default() };
    // Cards.
    let mut yellows: HashMap<u32, u32> = HashMap::new();
    for e in &o.events {
        match &e.kind {
            EventKind::Yellow { player } => *yellows.entry(*player).or_default() += 1,
            EventKind::Red { player } => {
                t.reds += 1.0;
                if yellows.get(player).copied().unwrap_or(0) >= 2 {
                    t.red_second_yellow += 1.0;
                }
            }
            _ => {}
        }
    }
    let mut straight = 0.0;
    for n in &o.notes {
        match &n.kind {
            NoteKind::Tactical { text } if text.contains("LAST MAN") || text.contains("VAR UPGRADES TO RED") => {
                t.red_dogso_out += 1.0;
                straight += 1.0;
            }
            NoteKind::Tactical { text } if text.contains("PENALTY & RED") => {
                t.red_dogso_box += 1.0;
                straight += 1.0;
            }
            NoteKind::Tactical { text } if text.contains("HORROR") => {
                t.red_horror += 1.0;
                straight += 1.0;
            }
            NoteKind::Simulation { booked: true, .. } => t.dive_yellows += 1.0,
            _ => {}
        }
    }
    t.red_other = (t.reds - t.red_second_yellow - straight).max(0.0);
    let (l, w) = o.replay.as_ref().map(|x| (x.pitch_length, x.pitch_width)).unwrap_or((105.0, 68.0));
    if let Some(an) = &o.analysis {
        for s in &an.shots {
            if s.phase == Phase::Penalty {
                t.pens += 1.0;
                continue;
            }
            t.shots += 1.0;
            let d = (((1.0 - s.x) * l).powi(2) + ((s.y - 0.5) * w).powi(2)).sqrt();
            let in_box = (1.0 - s.x) * l <= 16.5 && ((s.y - 0.5) * w).abs() <= 20.16;
            if !in_box {
                t.shots_out_box += 1.0;
            }
            if !s.header {
                if let Some(&(fin, ls)) = skill.get(&s.player) {
                    let sk = if d > 18.0 { ls } else { fin };
                    let b = if sk < 60 { 0 } else if sk < 70 { 1 } else if sk < 80 { 2 } else { 3 };
                    t.bin_xg[b] += f64::from(s.xg);
                    t.bin_n[b] += 1.0;
                    if s.goal {
                        t.bin_g[b] += 1.0;
                    }
                }
            }
            let k = if d < 11.0 { 0 } else if d < 16.5 { 1 } else if d < 20.0 { 2 } else if d < 25.0 { 3 } else { 4 };
            t.shot_dist[k] += 1.0;
            if s.goal {
                t.goals_dist[k] += 1.0;
            }
        }
        for tm in &an.teams {
            t.offsides += f64::from(tm.offsides);
        }
        t.passes = an.passes.len() as f64;
        for win in an.passes.windows(2) {
            let (a, b) = (&win[0], &win[1]);
            if a.completed && a.team == b.team && a.receiver == Some(b.player) && b.receiver == Some(a.player) {
                t.aba += 1.0;
            }
        }
    }
    if let Some(rep) = &o.replay {
        for e in &o.events {
            if let EventKind::Shot { .. } = e.kind {
                let goal = o.events.iter().any(|g| matches!(g.kind, EventKind::Goal { .. }) && g.frame >= e.frame && g.frame <= e.frame + 40);
                if goal {
                    continue;
                }
                let start = e.frame as usize + 3;
                if let Some(st) = (start..rep.ball_state.len().min(start + 600)).map(|j| rep.ball_state[j]).find(|s| s & 3 == 0) {
                    t.miss_shots += 1.0;
                    if ((st >> 2) & 1) == e.team {
                        t.miss_kept += 1.0;
                    }
                }
            }
        }
        let fl = rep.frame_len.max(47);
        let fps = f64::from(rep.fps.max(1.0));
        let n = rep.frames.len() / fl;
        let at = |fi: usize, k: usize| -> Option<(f64, f64)> {
            let f = &rep.frames[fi * fl..(fi + 1) * fl];
            let (x, y) = (f[3 + 2 * k], f[4 + 2 * k]);
            if x == -1 && y == -1 {
                None
            } else {
                Some((f64::from(x) / 10.0, f64::from(y) / 10.0))
            }
        };
        let win = fps.round() as usize;
        let mut last_turn = -1000i64;
        let mut prev_side: Option<u8> = None;
        for fi in 0..n {
            let st = rep.ball_state.get(fi).copied().unwrap_or(0);
            let side = if st & 3 != 2 { Some((st >> 2) & 1) } else { prev_side };
            if let (Some(a), Some(b)) = (prev_side, side) {
                if a != b {
                    last_turn = fi as i64;
                }
            }
            prev_side = side;
            if fi > 0 {
                for k in 0..22 {
                    if gk_slots.contains(&k) {
                        continue;
                    }
                    if let (Some(a), Some(b)) = (at(fi - 1, k), at(fi, k)) {
                        let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                        if d > 1.3 {
                            continue;
                        }
                        t.out_min += 1.0 / fps / 60.0;
                        let v = d * fps;
                        if st & 3 == 2 {
                            t.dead_m += d;
                            if v > 4.0 {
                                t.dead_fast_m += d;
                            }
                        } else if v > 4.0 {
                            if side == Some((k / 11) as u8) {
                                t.hir_poss += d;
                            } else {
                                t.hir_def += d;
                            }
                            if (fi as i64 - last_turn) as f64 <= 5.0 * fps {
                                t.hir_after_turn += d;
                            }
                        }
                    }
                }
            }
            t.frames += 1.0;
            let live = rep.ball_state.get(fi).map(|s| s & 3 != 2).unwrap_or(true);
            if !live {
                continue;
            }
            t.live_frames += 1.0;
            for &k in gk_slots {
                if let Some((x, _)) = at(fi, k) {
                    t.gk_live_frames += 1.0;
                    let behind = if x < 0.0 { -x } else if x > f64::from(l) { x - f64::from(l) } else { 0.0 };
                    if behind > 0.3 {
                        t.gk_behind_frames += 1.0;
                        t.gk_behind_max = t.gk_behind_max.max(behind);
                    }
                }
            }
            if fi > 0 && rep.ball_state.get(fi - 1).map(|s| s & 3 != 2).unwrap_or(true) {
                for k in 0..22 {
                    if let (Some(a), Some(b)) = (at(fi - 1, k), at(fi, k)) {
                        let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                        if d < 1.3 {
                            t.peak_speed = t.peak_speed.max(d * fps);
                        }
                    }
                }
            }
            if fi >= win {
                let all_live = (fi - win..=fi).all(|j| rep.ball_state.get(j).map(|s| s & 3 != 2).unwrap_or(true));
                if all_live {
                    for k in 0..22 {
                        if let (Some(a), Some(b)) = (at(fi - win, k), at(fi, k)) {
                            let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                            let v = d * fps / win as f64;
                            if v < 13.0 {
                                if v > 10.0 {
                                    t.players_over_10 += 1.0;
                                }
                                t.peak_speed_1s = t.peak_speed_1s.max(v);
                            }
                        }
                    }
                }
            }
        }
    }
    t
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(48);
    if let Ok(k) = std::env::var("KNOBS") {
        for kv in k.split(',').filter(|s| !s.is_empty()) {
            let (key, v) = kv.split_once('=').unwrap();
            let r = fsw_core::tuning::set(key, v.parse().unwrap());
            eprintln!("knob {key} -> {r:?}");
        }
    }
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    let clubs: Vec<u32> = world.clubs.iter().filter(|c| c.tier == 1).map(|c| c.id).collect();
    let cores = std::thread::available_parallelism().map(|c| c.get()).unwrap_or(1).min(16);
    let (world, career, clubs) = (&world, &career, &clubs);
    let parts: Vec<T> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..cores)
            .map(|c| {
                s.spawn(move || {
                    let mut tot = T::default();
                    for i in (c..n).step_by(cores) {
                        let (h, a) = (clubs[i % clubs.len()], clubs[(i * 7 + 3) % clubs.len()]);
                        if h == a {
                            continue;
                        }
                        let hs = sheets::build_sheet(world, career, h, false);
                        let as_ = sheets::build_sheet(world, career, a, true);
                        let mut gk = vec![];
                        for (k, sl) in hs.slots.iter().enumerate() {
                            if sl.position == Position::GK {
                                gk.push(k);
                            }
                        }
                        for (k, sl) in as_.slots.iter().enumerate() {
                            if sl.position == Position::GK {
                                gk.push(11 + k);
                            }
                        }
                        let mut skill = HashMap::new();
                        for p in hs.starters.iter().chain(hs.bench.iter()).chain(as_.starters.iter()).chain(as_.bench.iter()) {
                            skill.insert(p.id, (p.attributes.finishing, p.attributes.long_shots));
                        }
                        let o = engine::simulate_with(&hs, &as_, &conditions(i as u64 * 7919 + 1), true);
                        add(&mut tot, &measure(&o, &gk, &skill));
                    }
                    tot
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut t = T::default();
    for p in &parts {
        add(&mut t, p);
    }
    let m = t.m;
    println!("matches {m}");
    println!(
        "reds/match {:.3}: dogso outside box {:.3}, dogso in box {:.3}, horror {:.3}, second yellow {:.3}, other {:.3}; dive yellows {:.3}",
        t.reds / m,
        t.red_dogso_out / m,
        t.red_dogso_box / m,
        t.red_horror / m,
        t.red_second_yellow / m,
        t.red_other / m,
        t.dive_yellows / m
    );
    println!("penalties/match {:.3}; offsides/match {:.2}", t.pens / m, t.offsides / m);
    println!(
        "open-play shots/match {:.1}, outside box {:.1}%; by distance <11/11-16.5/16.5-20/20-25/25+: {}",
        t.shots / m,
        100.0 * t.shots_out_box / t.shots.max(1.0),
        (0..5).map(|k| format!("{:.1} ({:.1}% conv)", t.shot_dist[k] / m, 100.0 * t.goals_dist[k] / t.shot_dist[k].max(1.0))).collect::<Vec<_>>().join(", ")
    );
    println!("open-play goals/match {:.2}", t.goals_dist.iter().sum::<f64>() / m);
    println!("passes/match {:.0}; A->B->A {:.1}% of passes ({:.0}/match)", t.passes / m, 100.0 * t.aba / t.passes.max(1.0), t.aba / m);
    println!(
        "GK behind own goal line (>0.3 m) in live frames: {:.0} per match ({:.4}% of GK live frames), max {:.2} m",
        t.gk_behind_frames / m,
        100.0 * t.gk_behind_frames / t.gk_live_frames.max(1.0),
        t.gk_behind_max
    );
    println!(
        "peak speed frame-to-frame {:.2} m/s; peak over 1 s {:.2} m/s; player-seconds >10 m/s (1 s avg) {:.2}/match; live {:.1}%",
        t.peak_speed,
        t.peak_speed_1s,
        t.players_over_10 / m,
        100.0 * t.live_frames / t.frames.max(1.0)
    );
    println!("non-scoring shots after which the shooting side has the ball next: {:.1}%", 100.0 * t.miss_kept / t.miss_shots.max(1.0));
    println!(
        "foot shots goals/xG by shooter skill (finishing in 18 m, long shots beyond) <60/60-70/70-80/80+: {}",
        (0..4).map(|k| format!("{:.2} (n {:.0})", t.bin_g[k] / t.bin_xg[k].max(1e-9), t.bin_n[k])).collect::<Vec<_>>().join(", ")
    );
    println!("blocked shots/match {:.1}", f64::from(engine::COUNTS[7].load(std::sync::atomic::Ordering::Relaxed)) / m);
    let po = t.out_min / 90.0;
    println!(
        "per outfielder-90: dead-ball distance {:.2} km (of which >4 m/s {:.0} m); live >4 m/s: own side has ball {:.2} km, other side {:.2} km, within 5 s of a turnover {:.2} km",
        t.dead_m / po / 1000.0,
        t.dead_fast_m / po,
        t.hir_poss / po / 1000.0,
        t.hir_def / po / 1000.0,
        t.hir_after_turn / po / 1000.0
    );
}
