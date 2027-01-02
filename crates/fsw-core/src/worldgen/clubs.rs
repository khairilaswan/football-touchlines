//! Clubs, stadiums, owners, finances and rivalries.

use super::people::PersonSpec;
use super::{clamp_u8, round_money, tier_index, Gen};
use crate::model::*;
use crate::pack::{ColourDef, TownDef};
use crate::rng::Rng;

crate::knobs! {
    KNOBS in "worldgen.clubs", group "world", section "Clubs";
    REPUTATION_BASE: [f64; 5] = [78.0, 62.0, 50.0, 40.0, 28.0];
}
const CAPACITY: [(f64, f64, f64, f64); 5] = [
    // mean, sd, min, max
    (38_000.0, 11_000.0, 20_000.0, 75_000.0),
    (21_000.0, 6_000.0, 10_000.0, 40_000.0),
    (11_000.0, 3_500.0, 5_000.0, 25_000.0),
    (7_000.0, 2_000.0, 3_500.0, 15_000.0),
    (3_500.0, 1_200.0, 1_500.0, 7_000.0),
];

/// One club place: the town and which of the town's clubs this is.
struct Slot<'p> {
    town: &'p TownDef,
    second: bool,
}

/// Clubs for the leagues of the nation `g` is drawing from.
pub(super) fn generate_clubs(g: &mut Gen, world: &mut World, competitions: &mut [Competition]) {
    let mut rng = g.nation_rng("clubs");
    let nation = g.pack.info.nation_code.clone();
    let mut leagues: Vec<usize> =
        competitions.iter().enumerate().filter(|(_, c)| c.kind == CompetitionKind::League && c.nation == nation).map(|(i, _)| i).collect();
    leagues.sort_by_key(|&i| competitions[i].tier);
    let total: usize = leagues.iter().map(|&i| usize::from(competitions[i].size.unwrap_or(0))).sum();

    // Score towns by size with plenty of noise, so small towns can rise.
    // Big cities may host a second club, which creates derbies.
    let mut scored: Vec<(f64, Slot)> = Vec::new();
    for town in &g.pack.towns {
        let base = f64::from(town.population_k).ln();
        scored.push((base + rng.normal(0.0, 0.9), Slot { town, second: false }));
        if town.population_k >= 300 {
            scored.push((base - 1.3 + rng.normal(0.0, 0.9), Slot { town, second: true }));
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    // A second club only counts if its town's first club also made the cut.
    let mut chosen: Vec<Slot> = Vec::new();
    for (_, slot) in scored {
        if chosen.len() == total {
            break;
        }
        if slot.second && !chosen.iter().any(|c| c.town.name == slot.town.name) {
            continue;
        }
        chosen.push(slot);
    }
    assert_eq!(chosen.len(), total, "not enough towns for {total} clubs");

    let mut next = 0;
    for &ci in &leagues {
        let comp_id = competitions[ci].id;
        let tier = competitions[ci].tier.unwrap_or(5);
        let strength = competitions[ci].strength;
        let size = usize::from(competitions[ci].size.unwrap_or(0));
        for slot in &chosen[next..next + size] {
            let id = world.clubs.len() as Id + 1;
            let mut crng = rng.fork(&format!("club-{id}"));
            let club = make_club(g, world, &mut crng, id, slot, tier, comp_id, strength);
            competitions[ci].club_ids.push(club.id);
            world.clubs.push(club);
        }
        next += size;
    }

    // Clubs sharing a town use their full name as the short name.
    let shared: Vec<String> = world.clubs.iter().filter(|c| world.clubs.iter().filter(|o| o.town == c.town).count() > 1).map(|c| c.town.clone()).collect();
    for club in &mut world.clubs {
        if shared.contains(&club.town) {
            club.short_name = club.name.clone();
        }
    }
}

/// A new club in a town that has none yet (the editor's "fill this league").
pub(super) fn new_club(g: &mut Gen, world: &mut World, rng: &mut Rng, tier: u8, competition_id: Id) -> Option<Id> {
    for c in &world.clubs {
        g.used_club_names.insert(c.name.clone());
        g.used_codes.insert(c.code.clone());
    }
    for s in &world.stadiums {
        g.used_stadium_names.insert(s.name.clone());
    }
    let nation = &g.pack.info.nation_code;
    let taken: Vec<&str> = world.clubs.iter().filter(|c| &c.nation == nation).map(|c| c.town.as_str()).collect();
    let free: Vec<&TownDef> = g.pack.towns.iter().filter(|t| !taken.contains(&t.name.as_str())).collect();
    let town = if free.is_empty() { rng.pick(&g.pack.towns) } else { *rng.pick(&free) };
    let slot = Slot { town, second: false };
    let id = world.clubs.iter().map(|c| c.id).max().unwrap_or(0) + 1;
    let strength = world.competition(competition_id).map(|c| c.strength).unwrap_or(0);
    let club = make_club(g, world, rng, id, &slot, tier, competition_id, strength);
    world.clubs.push(club);
    Some(id)
}

/// How a league's `strength` (ability points against England's division of
/// the same tier) scales club reputation, ground size and money.
pub(crate) fn strength_reputation(strength: i8) -> f64 {
    f64::from(strength) * 1.5
}

pub(crate) fn strength_scale(strength: i8, per_point: f64) -> f64 {
    per_point.powf(f64::from(strength))
}

#[allow(clippy::too_many_arguments)]
fn make_club(g: &mut Gen, world: &mut World, rng: &mut Rng, id: Id, slot: &Slot, tier: u8, competition_id: Id, strength: i8) -> Club {
    let t = tier_index(tier);
    let town = slot.town;
    let name = club_name(g, rng, &town.name);
    let code = club_code(g, &town.name, &name);

    let colours = &g.pack.naming.colours;
    let primary = rng.pick(colours).clone();
    let secondary = contrasting(rng, colours, &primary);
    let patterns = &WORLD_PATTERNS;
    let pattern = patterns[rng.weighted_index(&[30.0, 15.0, 10.0, 6.0, 4.0, 4.0, 4.0, 12.0])];
    let home_kit = Kit::new(primary.hex.clone(), secondary.hex.clone(), pattern);
    let away_primary = if rng.chance(0.5) { secondary.clone() } else { contrasting(rng, colours, &primary) };
    let away_secondary = contrasting(rng, colours, &away_primary);
    let away_kit = Kit::new(away_primary.hex.clone(), away_secondary.hex.clone(), if rng.chance(0.7) { KitPattern::Plain } else { pattern });
    let nickname = match &primary.nickname {
        Some(n) if rng.chance(0.55) => n.clone(),
        _ => rng.pick(&g.pack.naming.nickname_fallbacks).clone(),
    };

    let pop_bonus = (f64::from(town.population_k).ln() - 100f64.ln()) * 2.0;
    let reputation = clamp_u8(REPUTATION_BASE()[t] + strength_reputation(strength) + pop_bonus + rng.normal(0.0, 5.0), 5, 99);
    let founded = if tier <= 4 { rng.range_i64(1867, 1965) as i32 } else { rng.range_i64(1880, 2005) as i32 };

    let stadium = make_stadium(g, rng, world.stadiums.len() as Id + 1, &town.name, t, founded, strength);
    let fan_base = (f64::from(stadium.capacity) * rng.uniform(1.2, 2.8)) as u32;
    let stadium_id = stadium.id;
    world.stadiums.push(stadium);

    let owner = make_owner(g, rng, world.owners.len() as Id + 1, t);
    let owner_id = owner.id;
    world.owners.push(owner);

    Club {
        id,
        name: name.clone(),
        short_name: town.name.clone(),
        code,
        nickname,
        town: town.name.clone(),
        region: town.region.clone(),
        nation: g.pack.info.nation_code.clone(),
        founded,
        tier,
        competition_id,
        stadium_id,
        owner_id,
        reputation,
        fan_base,
        colours: vec![primary.name.clone(), secondary.name.clone()],
        home_kit,
        away_kit,
        third_kit: None,
        keeper_kit: None,
        crest_seed: rng.next_u64(),
        finances: Finances { balance: 0, wage_budget_weekly: 0, transfer_budget: 0, debt: 0, loans: Vec::new() },
        rival_ids: Vec::new(),
        record: Default::default(),
    }
}

fn club_name(g: &mut Gen, rng: &mut Rng, town: &str) -> String {
    let suffixes: Vec<(&String, &f64)> = g.pack.naming.club_suffixes.iter().collect();
    let weights: Vec<f64> = suffixes.iter().map(|(_, w)| **w).collect();
    let compose = |suffix: &str| {
        if g.pack.naming.prefix_suffixes.iter().any(|p| p == suffix) {
            format!("{suffix} {town}")
        } else {
            format!("{town} {suffix}")
        }
    };
    let ok = |g: &Gen, name: &str| g.filter.club_allowed(name) && !g.used_club_names.contains(name);
    for _ in 0..40 {
        let name = compose(suffixes[rng.weighted_index(&weights)].0);
        if ok(g, &name) {
            g.used_club_names.insert(name.clone());
            return name;
        }
    }
    // Every weighted draw was taken or blocked: walk the list in order.
    for (suffix, _) in &suffixes {
        let name = compose(suffix);
        if ok(g, &name) {
            g.used_club_names.insert(name.clone());
            return name;
        }
    }
    panic!("no fictional club name available for {town}");
}

fn club_code(g: &mut Gen, town: &str, name: &str) -> String {
    let letters: Vec<char> = town.chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase()).collect();
    let extra: Vec<char> = name.chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase()).collect();
    let first = letters[0];
    let mut candidates = vec![letters.iter().take(3).collect::<String>()];
    for i in 1..letters.len() {
        for j in i + 1..letters.len() {
            candidates.push([first, letters[i], letters[j]].iter().collect());
        }
    }
    for c in &extra {
        candidates.push([first, letters.get(1).copied().unwrap_or('X'), *c].iter().collect());
    }
    for c in candidates {
        if c.len() == 3 && !g.used_codes.contains(&c) {
            g.used_codes.insert(c.clone());
            return c;
        }
    }
    for n in 0..100 {
        let c = format!("{first}{n:02}");
        if !g.used_codes.contains(&c) {
            g.used_codes.insert(c.clone());
            return c;
        }
    }
    panic!("no club code left for {town}");
}

fn luminance(hex: &str) -> f64 {
    let v = |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0)) / 255.0;
    0.2126 * v(1) + 0.7152 * v(3) + 0.0722 * v(5)
}

fn contrasting(rng: &mut Rng, colours: &[ColourDef], against: &ColourDef) -> ColourDef {
    let options: Vec<&ColourDef> = colours.iter().filter(|c| c.name != against.name && (luminance(&c.hex) - luminance(&against.hex)).abs() > 0.25).collect();
    if options.is_empty() {
        return colours.iter().find(|c| c.name != against.name).cloned().expect("at least two colours");
    }
    (*rng.pick(&options)).clone()
}

fn make_stadium(g: &mut Gen, rng: &mut Rng, id: Id, town: &str, t: usize, founded: i32, strength: i8) -> Stadium {
    let naming = &g.pack.naming.stadium_names;
    let types: Vec<(&String, &f64)> = naming.types.iter().collect();
    let weights: Vec<f64> = types.iter().map(|(_, w)| **w).collect();
    let locals = &g.pack.names.cultures[g.pack.home_culture()];
    let mut name = String::new();
    for attempt in 0..60 {
        let kind = types[rng.weighted_index(&weights)].0;
        let first = if rng.chance(naming.surname_share) { rng.pick(&locals.last).clone() } else { rng.pick(&naming.first_words).clone() };
        if &first == kind {
            continue;
        }
        // A type may place the word itself ("Stadio {first}"); otherwise
        // the word comes first ("Mill Lane").
        let base = if kind.contains("{first}") { kind.replace("{first}", &first) } else { format!("{first} {kind}") };
        let candidate = if attempt > 40 { format!("{base}, {town}") } else { base };
        if g.filter.stadium_allowed(&candidate) && !g.used_stadium_names.contains(&candidate) {
            name = candidate;
            break;
        }
    }
    assert!(!name.is_empty(), "no stadium name available for {town}");
    g.used_stadium_names.insert(name.clone());

    let (mean, sd, lo, hi) = CAPACITY[t];
    // Weaker football nations have smaller grounds (an English-sized league
    // has strength 0 and keeps the table as it is).
    let k = strength_scale(strength, 1.08);
    let capacity = (rng.normal(mean * k, sd * k).clamp(lo * k, hi * k) / 10.0).round() as u32 * 10;
    let (pitch_length_m, pitch_width_m) = if t == 0 && rng.chance(0.6) { (105, 68) } else { (rng.range_u32(100, 110) as u8, rng.range_u32(64, 75) as u8) };
    let surface = match t {
        0 if rng.chance(0.6) => Surface::Hybrid,
        1 if rng.chance(0.3) => Surface::Hybrid,
        3 | 4 if rng.chance(0.1) => Surface::Artificial,
        _ => Surface::Grass,
    };
    let covered = [(90, 100), (70, 100), (40, 90), (20, 70), (5, 40)][t];
    Stadium {
        id,
        name,
        town: town.to_string(),
        capacity,
        pitch_length_m,
        pitch_width_m,
        surface,
        covered_pct: rng.range_u32(covered.0, covered.1) as u8,
        opened: (founded + rng.range_i64(0, 60) as i32).min(g.start.year - 1),
        record: Default::default(),
    }
}

fn log_uniform(rng: &mut Rng, lo: f64, hi: f64) -> f64 {
    (lo.ln() + rng.f64() * (hi.ln() - lo.ln())).exp()
}

fn make_owner(g: &Gen, rng: &mut Rng, id: Id, t: usize) -> Owner {
    let kinds = [OwnerKind::LocalBusiness, OwnerKind::Consortium, OwnerKind::Investor, OwnerKind::FanTrust];
    let kind_weights = [[1.0, 3.0, 6.0, 0.2], [3.0, 3.0, 3.0, 0.5], [5.0, 2.0, 1.5, 1.0], [6.0, 1.5, 0.5, 1.5], [6.0, 0.5, 0.2, 2.5]][t];
    let kind = kinds[rng.weighted_index(&kind_weights)];
    let (lo, hi) = [(50e6, 2e9), (10e6, 200e6), (2e6, 40e6), (5e5, 10e6), (5e4, 2e6)][t];
    let mut wealth = log_uniform(rng, lo, hi);
    if kind == OwnerKind::FanTrust {
        wealth *= 0.05;
    }
    let age = rng.normal(57.0, 9.0).clamp(30.0, 85.0) as u32;
    let drawn = g.draw_person(rng, &PersonSpec { foreign_mult: if kind == OwnerKind::Investor { 4.0 } else { 0.5 }, age });
    let appearance = g.appearance(rng, &drawn.culture, age, 177.0);
    let personality =
        Personality { ambition: clamp_u8(rng.normal(60.0, 18.0), 1, 100), patience: clamp_u8(rng.normal(50.0, 20.0), 1, 100), ..Personality::default() };
    let involvement = clamp_u8(rng.normal(50.0, 22.0), 1, 100);
    Owner {
        id,
        person: drawn.person,
        kind,
        wealth: round_money(wealth),
        involvement,
        appearance,
        business_acumen: 0,
        willingness_to_invest: 0,
        interference: 0,
        risk_tolerance: 0,
        financial_prudence: 0,
        decision_making: 0,
        trust_in_management: 0,
        long_term_vision: 0,
        fan_relations: 0,
        negotiating: 0,
        reputation: 0,
        personality,
    }
}

pub(super) fn set_finances(g: &mut Gen, world: &mut World) {
    let mut rng = g.root.fork("finances");
    let ids: Vec<Id> = world.clubs.iter().map(|c| c.id).collect();
    for id in ids {
        set_club_finances(world, id, &mut rng);
    }
}

pub(super) fn set_club_finances(world: &mut World, id: Id, rng: &mut Rng) {
    let wages: i64 = world.players.iter().filter(|p| p.club_id == Some(id)).filter_map(|p| p.contract.as_ref().map(|c| c.wage_weekly)).sum::<i64>()
        + world.staff.iter().filter(|s| s.club_id == Some(id)).filter_map(|s| s.contract.as_ref().map(|c| c.wage_weekly)).sum::<i64>();
    let strength = world.league_strength(id);
    {
        let Some(club) = world.clubs.iter_mut().find(|c| c.id == id) else { return };
        let t = tier_index(club.tier);
        let rep = f64::from(club.reputation) / 60.0;
        let money = strength_scale(strength, 1.12);
        let (tlo, thi) = [(15e6, 110e6), (1.5e6, 15e6), (2e5, 2.2e6), (0.0, 4.5e5), (0.0, 8e4)][t];
        let (blo, bhi) = [(-20e6, 80e6), (-8e6, 15e6), (-1.5e6, 3e6), (-5e5, 1e6), (-5e4, 2e5)][t];
        club.finances = Finances {
            balance: round_money(rng.uniform(blo, bhi).abs() * money) * if rng.chance(0.25) { -1 } else { 1 },
            wage_budget_weekly: round_money(wages as f64 * rng.uniform(1.02, 1.15)),
            transfer_budget: round_money(rng.uniform(tlo, thi) * rep * money),
            debt: 0,
            loans: Vec::new(),
        };
    }
}

pub(super) fn assign_rivals(g: &mut Gen, world: &mut World) {
    let mut rng = g.root.fork("rivals");
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for i in 0..world.clubs.len() {
        for j in i + 1..world.clubs.len() {
            let (a, b) = (&world.clubs[i], &world.clubs[j]);
            if a.region != b.region || a.nation != b.nation {
                continue;
            }
            let same_town = if a.town == b.town { 100.0 } else { 0.0 };
            let tier_gap = f64::from(a.tier.abs_diff(b.tier)) * 12.0;
            pairs.push((same_town + 40.0 - tier_gap + rng.uniform(0.0, 15.0), i, j));
        }
    }
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0));
    for (score, i, j) in pairs {
        if score < 20.0 {
            break;
        }
        if world.clubs[i].rival_ids.len() < 2 && world.clubs[j].rival_ids.len() < 2 {
            let (ci, cj) = (world.clubs[i].id, world.clubs[j].id);
            world.clubs[i].rival_ids.push(cj);
            world.clubs[j].rival_ids.push(ci);
        }
    }
}
