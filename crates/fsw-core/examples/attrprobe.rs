//! Which attributes move results? For each attribute, the home side's whole
//! squad gets HI vs LO on the same seed and opponent (paired), everything
//! else untouched. Prints the paired difference in goal difference, xG
//! difference, shots, possession and pass completion.
//! Usage: attrprobe <pairs> [hi] [lo] [filter]
use fsw_core::career::{self, sheets, Seat};
use fsw_core::matchsim::{engine, MatchConditions, RefereeStyle, TeamSheet, Weather};
use fsw_core::model::{Attributes, Position::*};
use fsw_core::tactics::{OppInstruction, ShowFoot};
use fsw_core::{generate, Pack};

fn cond(seed: u64) -> MatchConditions {
    MatchConditions { pitch_length: 105.0, pitch_width: 68.0, weather: Weather::Clear, home_advantage: false, referee_strictness: 50,
        referee: RefereeStyle::default(), pitch: fsw_core::matchsim::NEUTRAL_PITCH, temperature: 14, knockout: false, seed, aggregate: [0, 0] }
}

fn set_attr(s: &mut TeamSheet, name: &str, v: u8) {
    let idx = Attributes::NAMES.iter().position(|n| *n == name).unwrap();
    for p in s.starters.iter_mut().chain(s.bench.iter_mut()) {
        let mut vals = p.attributes.values();
        vals[idx] = v;
        p.attributes = Attributes::from_values(&vals);
        if let Some(b) = p.pds.base.as_mut() {
            let mut vals = b.values();
            vals[idx] = v;
            *b = Attributes::from_values(&vals);
        }
    }
}

fn set_feet(s: &mut TeamSheet, l: u8, r: u8) {
    for p in s.starters.iter_mut().chain(s.bench.iter_mut()) {
        p.left_foot = l;
        p.right_foot = r;
    }
}

fn show_all_weaker(s: &mut TeamSheet) {
    s.opposition = [GK, LB, CB, RB, DM, CM, AM, LW, RW, ST]
        .iter()
        .map(|&p| OppInstruction { position: Some(p), show: ShowFoot::Weaker, ..Default::default() })
        .collect();
}

#[derive(Clone)]
enum Case {
    Attr(&'static str),
    Feet { show: bool },
}

impl Case {
    fn label(&self) -> String {
        match self {
            Case::Attr(n) => n.to_string(),
            Case::Feet { show: false } => "FEET two-footed vs one-footed (no show)".into(),
            Case::Feet { show: true } => "FEET two-footed vs one-footed (all shown weaker)".into(),
        }
    }
    fn apply(&self, home: &mut TeamSheet, away: &mut TeamSheet, hi: bool, hv: u8, lv: u8) {
        match self {
            Case::Attr(n) => set_attr(home, n, if hi { hv } else { lv }),
            Case::Feet { show } => {
                if hi { set_feet(home, 95, 95) } else { set_feet(home, 38, 88) }
                if *show { show_all_weaker(away) } else { away.opposition.clear() }
            }
        }
    }
}

// per pair: [gd_hi, gd_lo, xgd_hi, xgd_lo, shots_hi, shots_lo, poss_hi, poss_lo, comp_hi, comp_lo, goals_for_hi, goals_for_lo]
const K: usize = 14;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(16);
    let hv: u8 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(85);
    let lv: u8 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(30);
    let filter = args.get(4).cloned();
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
    let cores = std::thread::available_parallelism().map(|c| c.get()).unwrap_or(1);
    let mut cases: Vec<Case> = vec![Case::Feet { show: false }, Case::Feet { show: true }];
    cases.extend(Attributes::NAMES.iter().map(|n| Case::Attr(n)));
    if let Some(f) = &filter {
        cases.retain(|c| f.split(',').any(|x| c.label().contains(x)));
    }
    println!("pairs={n} hi={hv} lo={lv}");
    if filter.as_deref() == Some("MEANS") {
        // Typical attribute values of top-flight match-day squads, by role.
        for (label, gk) in [("outfield", false), ("keepers", true)] {
            let mut sum = vec![0.0f64; Attributes::NAMES.len()];
            let mut cnt = 0.0;
            let mut feet = [0.0f64; 2];
            for &c in clubs.iter() {
                let s = sheets::build_sheet(&world, &career, c, false);
                for p in s.starters.iter() {
                    if (p.natural_position == GK) != gk {
                        continue;
                    }
                    for (k, v) in p.attributes.values().iter().enumerate() {
                        sum[k] += f64::from(*v);
                    }
                    feet[0] += f64::from(p.left_foot.max(p.right_foot));
                    feet[1] += f64::from(p.left_foot.min(p.right_foot));
                    cnt += 1.0;
                }
            }
            println!("{label}: strong foot {:.0}, weak {:.0}", feet[0] / cnt, feet[1] / cnt);
            for (k, n) in Attributes::NAMES.iter().enumerate() {
                print!("{n} {:.0}  ", sum[k] / cnt);
            }
            println!();
        }
        return;
    }
    let (world, career, clubs) = (&world, &career, &clubs);
    for case in cases {
        let t0 = std::time::Instant::now();
        let rows: Vec<[f64; K]> = std::thread::scope(|s| {
            let case = &case;
            (0..cores)
                .map(|c| {
                    s.spawn(move || {
                        let mut out = Vec::new();
                        for i in (c..n).step_by(cores) {
                            let (h, a) = (clubs[i % clubs.len()], clubs[(i * 7 + 3) % clubs.len()]);
                            let a = if h == a { clubs[(i * 7 + 4) % clubs.len()] } else { a };
                            let mut row = [0.0; K];
                            for (k, hi) in [(0usize, true), (1usize, false)] {
                                let mut hs = sheets::build_sheet(world, career, h, false);
                                let mut as_ = sheets::build_sheet(world, career, a, true);
                                case.apply(&mut hs, &mut as_, hi, hv, lv);
                                let o = engine::simulate_with(&hs, &as_, &cond(i as u64 * 7919 + 1), false);
                                row[k] = f64::from(o.home_goals) - f64::from(o.away_goals);
                                row[2 + k] = f64::from(o.stats[0].xg - o.stats[1].xg);
                                row[4 + k] = f64::from(o.stats[0].shots);
                                row[6 + k] = f64::from(o.stats[0].possession);
                                row[8 + k] = 100.0 * f64::from(o.stats[0].passes_completed) / f64::from(o.stats[0].passes.max(1));
                                row[10 + k] = f64::from(o.home_goals);
                                row[12 + k] = f64::from(o.home_goals + o.away_goals);
                            }
                            out.push(row);
                        }
                        out
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect()
        });
        let m = rows.len() as f64;
        let diff = |k: usize| {
            let d: Vec<f64> = rows.iter().map(|r| r[k] - r[k + 1]).collect();
            let mean = d.iter().sum::<f64>() / m;
            let var = d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (m - 1.0).max(1.0);
            (mean, (var / m).sqrt())
        };
        let (gd, gse) = diff(0);
        let (xgd, xse) = diff(2);
        let (sh, _) = diff(4);
        let (po, _) = diff(6);
        let (cp, _) = diff(8);
        let (gf, _) = diff(10);
        let (tg, _) = diff(12);
        println!(
            "{:<48} dGD {:+.2} ±{:.2} | dxGD {:+.2} ±{:.2} | dGoalsFor {:+.2} | dGoalsAll {:+.2} | dShots {:+.1} | dPoss {:+.1} | dComp {:+.1} ({:.0}s)",
            case.label(), gd, gse, xgd, xse, gf, tg, sh, po, cp, t0.elapsed().as_secs_f64()
        );
    }
}
