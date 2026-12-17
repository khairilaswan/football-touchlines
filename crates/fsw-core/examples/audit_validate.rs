use fsw_core::career::{self, Seat};
use fsw_core::{generate, Pack};
fn main() {
    let pack = Pack::standard();
    let mut world = generate(&pack, 2026);
    println!("fresh world problems: {:?}", fsw_core::validate::validate(&world));
    let club = world.clubs.iter().filter(|c| c.tier == 3 && c.nation == "ENG").max_by_key(|c| c.reputation).unwrap().id;
    let _c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    for p in fsw_core::validate::validate(&world) { println!("after manager career: {p}"); }
    let mut world2 = generate(&pack, 2026);
    let _c2 = career::new_career(&mut world2, club, Seat::club(true, true)).unwrap();
    for p in fsw_core::validate::validate(&world2) { println!("after owner career: {p}"); }
    for tier in 1..=5u8 {
        let n = world.clubs.iter().filter(|c| c.tier == tier).count();
        let debt = world.clubs.iter().filter(|c| c.tier == tier && c.finances.balance < 0).count();
        let mut bal: Vec<i64> = world.clubs.iter().filter(|c| c.tier == tier).map(|c| c.finances.balance).collect(); bal.sort();
        if n > 0 { println!("start tier {tier}: {n} clubs, in debt {debt}, balance med {:.1}m", bal[n/2] as f64/1e6); }
    }
    let mut by_nat: std::collections::BTreeMap<String,(usize,usize)> = Default::default();
    for c in world.clubs.iter().filter(|c| c.tier == 1) { let e = by_nat.entry(c.nation.clone()).or_default(); e.0 += 1; if c.finances.balance < 0 { e.1 += 1; } }
    println!("tier-1 clubs by nation (clubs, in debt): {:?}", by_nat);
    println!("players at start: {} (after career start)", world.players.len());
    println!("free agents at start: {}", world.players.iter().filter(|p| p.club_id.is_none()).count());
    println!("editor check: {:?}", fsw_core::editor::check(&world, &pack).iter().take(10).collect::<Vec<_>>());
}
#[allow(dead_code)]
fn _x() {}
