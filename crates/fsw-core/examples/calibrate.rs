//! Prints match engine statistics: `cargo run --release --example calibrate -- [engine|quick] [n]`.
//!
//! Matches run on every core; each has its own seed, so the totals do not
//! depend on how many cores there are. Set SWAP, MIRROR or NEUTRAL to swap
//! the sides, play a side against itself, or play without home advantage.
use fsw_core::career::{self, sheets, Seat};
use fsw_core::matchsim::{engine, quick, EventKind, MatchConditions, MatchOutcome, TeamSheet, Weather};
use fsw_core::{generate, Pack};

struct Played {
    i: usize,
    sheets: [TeamSheet; 2],
    o: MatchOutcome,
    /// A tier 1 side at home to a tier 4 side, played on the side.
    cup: Option<bool>,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let which = args.get(1).map(|s| s.as_str()).unwrap_or("engine").to_string();
    let n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(200);
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    let start = std::time::Instant::now();
    let cores = std::thread::available_parallelism().map(|c| c.get()).unwrap_or(1);
    let (world, career, which_ref) = (&world, &career, &which);
    let play = move |i: usize| -> Option<Played> {
        let tier = 1 + (i % 4) as u8;
        let clubs: Vec<u32> = world.clubs.iter().filter(|c| c.tier == tier).map(|c| c.id).collect();
        let (mut h, mut a) = (clubs[i % clubs.len()], clubs[(i * 7 + 3) % clubs.len()]);
        if std::env::var("SWAP").is_ok() {
            std::mem::swap(&mut h, &mut a);
        }
        if std::env::var("MIRROR").is_ok() {
            a = h;
        } else if h == a {
            return None;
        }
        let hs = sheets::build_sheet(world, career, h, false);
        let as_ = sheets::build_sheet(world, career, a, true);
        let cond = MatchConditions {
            pitch_length: 105.0,
            pitch_width: 68.0,
            weather: Weather::Clear,
            home_advantage: std::env::var("NEUTRAL").is_err(),
            referee_strictness: 50,
            referee: Default::default(),
            pitch: fsw_core::matchsim::NEUTRAL_PITCH,
            temperature: 14,
            knockout: false,
            seed: i as u64 * 7919 + 1,
            aggregate: [0, 0],
        };
        let sim = |h: &TeamSheet, a: &TeamSheet| if which_ref == "quick" { quick::simulate(h, a, &cond) } else { engine::simulate_with(h, a, &cond, false) };
        let o = sim(&hs, &as_);
        // Cross-tier strength check: tier 1 club at home to a tier 4 club.
        let cup = if i % 10 == 0 {
            let t4: Vec<u32> = world.clubs.iter().filter(|c| c.tier == 4).map(|c| c.id).collect();
            let weak = sheets::build_sheet(world, career, t4[i % t4.len()], true);
            let t1: Vec<u32> = world.clubs.iter().filter(|c| c.tier == 1).map(|c| c.id).collect();
            let strong = sheets::build_sheet(world, career, t1[i % t1.len()], false);
            let o = sim(&strong, &weak);
            Some(o.home_goals > o.away_goals)
        } else {
            None
        };
        Some(Played { i, sheets: [hs, as_], o, cup })
    };
    let mut played: Vec<Played> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..cores).map(|c| s.spawn(move || (c..n).step_by(cores).filter_map(play).collect::<Vec<_>>())).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    played.sort_by_key(|p| p.i);

    let mut tot = [0u32; 2];
    let mut res = [0u32; 3];
    let mut shots = [0u32; 2];
    let mut on_t = [0u32; 2];
    let mut xg = [0f32; 2];
    let mut poss = 0f32;
    let mut passes = [0u32; 2];
    let mut comp = [0u32; 2];
    let (mut cards, mut reds, mut injuries, mut corners, mut fouls, mut tackles) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    let (mut strong_wins, mut strong_games) = (0u32, 0u32);
    let mut ratings: Vec<f32> = Vec::new();
    let mut energy: Vec<f32> = Vec::new();
    let mut scores: std::collections::BTreeMap<u32, u32> = std::collections::BTreeMap::new();
    let mut form: std::collections::BTreeMap<String, [u32; 4]> = std::collections::BTreeMap::new();
    let (mut pens, mut own_goals, mut subs) = (0u32, 0u32, 0u32);
    let mut by_pos: std::collections::BTreeMap<(String, String), [u32; 2]> = std::collections::BTreeMap::new();
    let mut by_range = [[0u32; 3]; 6];
    let mut xg_range = [0f32; 6];
    // Does the better side win? Results by the gap in the elevens' mean rating.
    let mut by_gap: std::collections::BTreeMap<i32, [u32; 4]> = std::collections::BTreeMap::new();
    let strength = |s: &TeamSheet| {
        let v: f32 = s.starters.iter().map(|p| f32::from(fsw_core::worldgen::ability_for(p.natural_position, &p.attributes))).sum();
        v / s.starters.len().max(1) as f32
    };
    for p in &played {
        let (o, i) = (&p.o, p.i);
        tot[0] += u32::from(o.home_goals);
        tot[1] += u32::from(o.away_goals);
        let r = match o.home_goals.cmp(&o.away_goals) {
            std::cmp::Ordering::Greater => 0,
            std::cmp::Ordering::Equal => 1,
            _ => 2,
        };
        res[r] += 1;
        *scores.entry(u32::from(o.home_goals) + u32::from(o.away_goals)).or_default() += 1;
        let gap = ((strength(&p.sheets[0]) - strength(&p.sheets[1])) / 3.0).round() as i32;
        let e = by_gap.entry(gap.clamp(-3, 3)).or_insert([0; 4]);
        e[r] += 1;
        e[3] += 1;
        for t in 0..2 {
            shots[t] += u32::from(o.stats[t].shots);
            on_t[t] += u32::from(o.stats[t].on_target);
            xg[t] += o.stats[t].xg;
            passes[t] += u32::from(o.stats[t].passes);
            comp[t] += u32::from(o.stats[t].passes_completed);
            cards += u32::from(o.stats[t].yellow);
            reds += u32::from(o.stats[t].red);
            corners += u32::from(o.stats[t].corners);
            fouls += u32::from(o.stats[t].fouls);
            tackles += u32::from(o.stats[t].tackles);
        }
        if let Some(an) = &o.analysis {
            for sh in &an.shots {
                let sheet = &p.sheets[usize::from(sh.team)];
                if let Some(k) = sheet.starters.iter().position(|pl| pl.id == sh.player) {
                    let e = by_pos.entry((sheet.formation.clone(), format!("{:?}", sheet.slots[k].position))).or_insert([0u32; 2]);
                    e[0] += 1;
                    e[1] += u32::from(sh.goal);
                }
                let d = (((1.0 - sh.x) * 105.0).powi(2) + ((sh.y - 0.5) * 68.0).powi(2)).sqrt();
                let band = if sh.header {
                    5
                } else if d < 8.0 {
                    0
                } else if d < 13.0 {
                    1
                } else if d < 18.0 {
                    2
                } else if d < 25.0 {
                    3
                } else {
                    4
                };
                by_range[band][0] += 1;
                by_range[band][1] += u32::from(sh.on_target);
                by_range[band][2] += u32::from(sh.goal);
                xg_range[band] += sh.xg;
            }
        }
        for ev in &o.events {
            match ev.kind {
                EventKind::Goal { penalty: true, .. } => pens += 1,
                EventKind::Goal { own_goal: true, .. } => own_goals += 1,
                EventKind::Substitution { .. } => subs += 1,
                _ => {}
            }
        }
        poss += o.stats[0].possession;
        ratings.extend(o.players.iter().filter(|p| p.minutes > 60).map(|p| p.rating));
        energy.extend(o.players.iter().filter(|p| p.minutes > 85).map(|p| p.condition_after));
        for (t, sh) in p.sheets.iter().enumerate() {
            let e = form.entry(sh.formation.clone()).or_insert([0u32; 4]);
            e[0] += 1;
            e[1] += u32::from(o.stats[t].shots);
            e[2] += u32::from(o.stats[1 - t].shots);
            e[3] += u32::from(if t == 0 { o.home_goals } else { o.away_goals });
        }
        for t in 0..2 {
            if o.stats[t].shots >= 30 {
                let sh = &p.sheets;
                eprintln!(
                    "outlier: match {i} team {t} shots {} corners {} score {}-{} | {} {} press {} vs {} {} press {}",
                    o.stats[t].shots,
                    o.stats[t].corners,
                    o.home_goals,
                    o.away_goals,
                    sh[0].short_name,
                    sh[0].formation,
                    sh[0].instructions.pressing,
                    sh[1].short_name,
                    sh[1].formation,
                    sh[1].instructions.pressing,
                );
            }
        }
        injuries += o.players.iter().filter(|p| p.injury_days.is_some()).count() as u32;
        if let Some(won) = p.cup {
            strong_games += 1;
            strong_wins += u32::from(won);
        }
    }
    let g = played.len().max(1) as f32;
    {
        let m = ratings.iter().sum::<f32>() / ratings.len().max(1) as f32;
        let sd = (ratings.iter().map(|r| (r - m).powi(2)).sum::<f32>() / ratings.len().max(1) as f32).sqrt();
        let max = ratings.iter().filter(|r| **r >= 9.0).count() as f32 / ratings.len().max(1) as f32;
        let low = ratings.iter().filter(|r| **r < 6.0).count() as f32 / ratings.len().max(1) as f32;
        println!("ratings mean {m:.2} sd {sd:.2}, share at 9+ {:.1}%, below 6 {:.1}%", max * 100.0, low * 100.0);
        println!("energy left after 90 minutes: {:.2}", energy.iter().sum::<f32>() / energy.len().max(1) as f32);
    }
    for (f, e) in &form {
        let k = e[0].max(1) as f32;
        println!("{f}: {} games, shots for {:.1} against {:.1}, goals for {:.2}", e[0], e[1] as f32 / k, e[2] as f32 / k, e[3] as f32 / k);
    }
    println!("{which}: {} matches in {:.1}s on {cores} cores", played.len(), start.elapsed().as_secs_f32());
    println!("goals/game {:.2} (home {:.2}, away {:.2})", (tot[0] + tot[1]) as f32 / g, tot[0] as f32 / g, tot[1] as f32 / g);
    println!("home/draw/away {:.0}% / {:.0}% / {:.0}%", res[0] as f32 / g * 100.0, res[1] as f32 / g * 100.0, res[2] as f32 / g * 100.0);
    let dist: Vec<String> = scores.iter().map(|(k, v)| format!("{k}:{:.0}%", *v as f32 / g * 100.0)).collect();
    println!("total goals in a match: {}", dist.join(" "));
    println!("home side's results by how much better its eleven is (steps of 3 rating points):");
    for (gap, e) in &by_gap {
        let k = e[3].max(1) as f32;
        println!("  {gap:+}: {} games, win {:.0}% draw {:.0}% lose {:.0}%", e[3], e[0] as f32 / k * 100.0, e[1] as f32 / k * 100.0, e[2] as f32 / k * 100.0);
    }
    println!(
        "shots {:.1} / {:.1}, on target {:.1} / {:.1}, xg {:.2} / {:.2}",
        shots[0] as f32 / g,
        shots[1] as f32 / g,
        on_t[0] as f32 / g,
        on_t[1] as f32 / g,
        xg[0] / g,
        xg[1] / g
    );
    if std::env::var("FSW_BY_POS").is_ok() {
        for ((f, pos), v) in &by_pos {
            let games = form.get(f).map(|e| e[0]).unwrap_or(1).max(1) as f32;
            println!("  {f} {pos}: {:.2} shots, {:.2} goals a game", v[0] as f32 / games, v[1] as f32 / games);
        }
    }
    for (k, name) in ["under 8 m", "8-13 m", "13-18 m", "18-25 m", "over 25 m", "headers"].iter().enumerate() {
        let r = by_range[k];
        if r[0] > 0 {
            println!(
                "  shots {name}: {:.1}/game, {:.0}% on target, {:.0}% scored, xg {:.2} each",
                r[0] as f32 / g,
                r[1] as f32 / r[0] as f32 * 100.0,
                r[2] as f32 / r[0] as f32 * 100.0,
                xg_range[k] / r[0] as f32
            );
        }
    }
    println!(
        "home possession {:.0}%, passes {:.0} / {:.0}, completion {:.0}% / {:.0}%",
        poss / g,
        passes[0] as f32 / g,
        passes[1] as f32 / g,
        comp[0] as f32 / passes[0].max(1) as f32 * 100.0,
        comp[1] as f32 / passes[1].max(1) as f32 * 100.0
    );
    println!(
        "yellows {:.2}, reds {:.3}, fouls {:.1}, tackles {:.1}, corners {:.1}, injuries {:.2}, substitutions {:.1} per game",
        cards as f32 / g,
        reds as f32 / g,
        fouls as f32 / g,
        tackles as f32 / g,
        corners as f32 / g,
        injuries as f32 / g,
        subs as f32 / g
    );
    println!("penalties scored {:.2}, own goals {:.2} per game", pens as f32 / g, own_goals as f32 / g);
    // The engine's own counters cover the side matches too.
    let all = g + strong_games as f32;
    let c = |i: usize| engine::COUNTS[i].load(std::sync::atomic::Ordering::Relaxed) as f32 / all;
    if which == "engine" {
        let ticks = (c(10) + c(11) + c(12)).max(1.0);
        println!(
            "ball in play {:.0} minutes of {:.0} (at feet {:.0}%, moving free {:.0}%, dead {:.0}%)",
            (c(11) + c(12)) / 600.0,
            ticks / 600.0,
            c(12) / ticks * 100.0,
            c(11) / ticks * 100.0,
            c(10) / ticks * 100.0
        );
        let names = [
            "open-play shots",
            "headers at goal",
            "direct free kicks",
            "penalties",
            "tackles and challenges",
            "corners",
            "crosses",
            "shots blocked",
            "offsides",
            "changes of possession",
            "",
            "",
            "",
            "saves",
            "goals from shots",
            "throw-ins",
            "goal kicks",
            "first-time shots",
            "heavy touches",
            "deflections",
            "headers won",
            "heavy touches kept",
            "own goals",
            "",
            "short passes to a teammate",
            "short passes to an opponent",
            "short passes out of play",
            "medium passes to a teammate",
            "medium passes to an opponent",
            "medium passes out of play",
            "long passes to a teammate",
            "long passes to an opponent",
            "long passes out of play",
            "sum of expected pass success (x100)",
            "chosen passes",
            "headers from passes",
            "headers from crosses",
            "headers from clearances",
            "headers from loose balls",
            "headers from shots",
        ];
        for (i, name) in names.iter().enumerate() {
            if !name.is_empty() {
                println!("{name}: {:.2}/game", c(i));
            }
        }
    }
    println!("tier 1 at home v tier 4: {}/{} wins", strong_wins, strong_games);
}
