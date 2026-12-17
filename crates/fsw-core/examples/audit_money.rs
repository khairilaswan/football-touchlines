use fsw_core::Pack;
fn main() {
    let pack = Pack::standard();
    let path = std::env::args().nth(1).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let (world, _) = fsw_core::editor::import_json(&text, &pack).unwrap();
    for nat in ["NGA", "IND", "BRA", "ENG", "CYP", "SWE"] {
        let comp = world.competitions.iter().find(|c| c.nation == nat && c.tier == Some(1) && c.kind == fsw_core::model::CompetitionKind::League).unwrap();
        let clubs: Vec<_> = world.clubs.iter().filter(|c| c.competition_id == comp.id).collect();
        let n = clubs.len() as f64;
        let fans: f64 = clubs.iter().map(|c| c.fan_base as f64).sum::<f64>() / n;
        let cap: f64 = clubs.iter().map(|c| world.stadiums.iter().find(|s| s.id == c.stadium_id).map(|s| s.capacity as f64).unwrap_or(0.0)).sum::<f64>() / n;
        let comm: f64 = clubs.iter().map(|c| fsw_core::career::commercial::weekly_for_club(&world, c) as f64 * 52.0).sum::<f64>() / n;
        let wages: f64 = world.players.iter().filter(|p| clubs.iter().any(|c| Some(c.id) == p.club_id)).filter_map(|p| p.contract.as_ref()).map(|k| k.wage_weekly as f64 * 52.0).sum::<f64>() / n;
        println!("{nat} T1 {}: tv_weekly {:?} prize {:?} | avg fan_base {:.0} capacity {:.0} commercial/yr {:.1}m player wages/yr {:.1}m | gate at 40/ticket for 19 home games at min(fans*0.?, cap) ~ {:.1}m (capacity-full)",
            comp.name, comp.record.money.tv_weekly, comp.record.money.prize_pot, fans, cap, comm / 1e6, wages / 1e6, cap * 40.0 * 19.0 / 1e6);
    }
}
