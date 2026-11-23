//! Plays one squad against a copy of itself with different formations, to spot
//! a shape that is much stronger or weaker than the rest.
//! `cargo run --release --example formations -- [games per pairing]`
use fsw_core::career::{self, sheets, Seat};
use fsw_core::matchsim::{engine, MatchConditions, TeamSheet, Weather};
use fsw_core::tactics::{auto_select, formation_slots, FORMATIONS};
use fsw_core::{generate, Pack};

fn with_formation(world: &fsw_core::model::World, base: &TeamSheet, f: &str) -> TeamSheet {
    let squad: Vec<&fsw_core::model::Player> = world.players.iter().filter(|p| p.club_id == Some(base.club_id)).collect();
    let pick = auto_select(f, &squad, |_| true, |_| 1.0);
    let mut s = base.clone();
    s.formation = f.to_string();
    s.slots = formation_slots(f);
    let all: Vec<_> = base.starters.iter().chain(base.bench.iter()).cloned().collect();
    let find = |id| {
        all.iter().find(|&p| p.id == id).cloned().or_else(|| {
            let p = world.players.iter().find(|p| p.id == id).unwrap();
            let mut m = base.starters[0].clone();
            m.id = p.id;
            m.attributes = p.attributes.clone();
            m.natural_position = p.position;
            Some(m)
        })
    };
    s.starters = pick.starters.iter().map(|id| find(id.unwrap()).unwrap()).collect();
    s
}

fn main() {
    if std::env::var("TRACE").is_ok() {
        engine::TRACE.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(30);
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    let base = sheets::build_sheet(&world, &career, club, false);
    let reference = with_formation(&world, &base, "4-4-2");
    for f in FORMATIONS {
        if std::env::var("TRACE").is_ok() && std::env::var("DETAIL").map(|d| d != f).unwrap_or(false) {
            continue;
        }
        let me = with_formation(&world, &base, f);
        let (mut sf, mut sa, mut gf, mut ga) = (0u32, 0u32, 0u32, 0u32);
        for k in 0..n {
            let home = k % 2 == 0;
            let cond = MatchConditions {
                pitch_length: 105.0,
                pitch_width: 68.0,
                weather: Weather::Clear,
                home_advantage: false,
                referee_strictness: 50,
                referee: Default::default(),
                pitch: fsw_core::matchsim::NEUTRAL_PITCH,
                temperature: 14,
                knockout: false,
                seed: k as u64 * 31 + 7,
                aggregate: [0, 0],
            };
            let o = if home { engine::simulate_with(&me, &reference, &cond, false) } else { engine::simulate_with(&reference, &me, &cond, false) };
            let (us, them) = if home { (0, 1) } else { (1, 0) };
            if std::env::var("DETAIL").map(|d| d == f).unwrap_or(false) {
                let sheet = &me;
                let mut by: std::collections::BTreeMap<String, (u32, f32)> = Default::default();
                for e in &o.events {
                    if let fsw_core::matchsim::EventKind::Shot { player, xg, .. } = e.kind {
                        if e.team as usize == us {
                            let pos = sheet
                                .starters
                                .iter()
                                .position(|p| p.id == player)
                                .map(|i| format!("{:?}{}", sheet.slots[i].position, i))
                                .unwrap_or("sub".into());
                            let en = by.entry(pos).or_default();
                            en.0 += 1;
                            en.1 += xg;
                        }
                    }
                }
                eprintln!(
                    "{:?} poss {:.0} passes {}/{} v {}/{} tackles {} v {}",
                    by,
                    o.stats[us].possession,
                    o.stats[us].passes_completed,
                    o.stats[us].passes,
                    o.stats[them].passes_completed,
                    o.stats[them].passes,
                    o.stats[us].tackles,
                    o.stats[them].tackles
                );
            }
            sf += u32::from(o.stats[us].shots);
            sa += u32::from(o.stats[them].shots);
            gf += u32::from(if home { o.home_goals } else { o.away_goals });
            ga += u32::from(if home { o.away_goals } else { o.home_goals });
        }
        let k = n as f32;
        println!("{f:8} v 4-4-2: shots {:.1}-{:.1}, goals {:.2}-{:.2}", sf as f32 / k, sa as f32 / k, gf as f32 / k, ga as f32 / k);
    }
}
