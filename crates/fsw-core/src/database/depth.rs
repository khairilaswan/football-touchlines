//! Fills the world database depth (P2 and P3 items): nation profiles and
//! markets, associations, club heritage and operations, fan culture, venue
//! detail, competition detail, city detail, media and agencies, personal
//! life, look detail and style, and career plans.
//!
//! Each record has its own random stream and a marker field that is 0 or
//! empty until it is filled, so filling is deterministic, runs once per
//! record and never overwrites an edit. Facts that cannot be worked out,
//! such as real coordinates, stay unset.

use std::collections::{BTreeMap, HashMap};

use crate::date::Date;
use crate::model::*;
use crate::rng::Rng;

fn r(rng: &mut Rng, mean: f64, sd: f64) -> u8 {
    rng.normal(mean, sd).round().clamp(1.0, 99.0) as u8
}

/// Real facts about the pack nations: region, capital, population
/// (millions), currency and units per pound.
const NATION_FACTS: &[(&str, &str, &str, f32, &str, f32)] = &[
    ("ENG", "Western Europe", "London", 57.0, "GBP", 1.0),
    ("SCO", "Western Europe", "Edinburgh", 5.5, "GBP", 1.0),
    ("WAL", "Western Europe", "Cardiff", 3.1, "GBP", 1.0),
    ("NIR", "Western Europe", "Belfast", 1.9, "GBP", 1.0),
    ("IRL", "Western Europe", "Dublin", 5.3, "EUR", 1.17),
    ("FRA", "Western Europe", "Paris", 68.0, "EUR", 1.17),
    ("ESP", "Southern Europe", "Madrid", 48.0, "EUR", 1.17),
    ("GER", "Central Europe", "Berlin", 84.0, "EUR", 1.17),
    ("ITA", "Southern Europe", "Rome", 59.0, "EUR", 1.17),
    ("NED", "Western Europe", "Amsterdam", 17.9, "EUR", 1.17),
    ("POR", "Southern Europe", "Lisbon", 10.4, "EUR", 1.17),
    ("BEL", "Western Europe", "Brussels", 11.8, "EUR", 1.17),
    ("SUI", "Central Europe", "Bern", 8.9, "CHF", 1.12),
    ("AUT", "Central Europe", "Vienna", 9.1, "EUR", 1.17),
    ("POL", "Central Europe", "Warsaw", 37.0, "PLN", 5.0),
    ("DEN", "Northern Europe", "Copenhagen", 5.9, "DKK", 8.7),
    ("NOR", "Northern Europe", "Oslo", 5.5, "NOK", 13.5),
    ("SWE", "Northern Europe", "Stockholm", 10.5, "SEK", 13.6),
    ("CRO", "Southern Europe", "Zagreb", 3.9, "EUR", 1.17),
    ("SRB", "Southern Europe", "Belgrade", 6.6, "RSD", 137.0),
    ("BIH", "Southern Europe", "Sarajevo", 3.2, "BAM", 2.29),
    ("TUR", "Southern Europe", "Ankara", 85.0, "TRY", 44.0),
    ("BRA", "South America", "Brasília", 216.0, "BRL", 7.0),
    ("ARG", "South America", "Buenos Aires", 46.0, "ARS", 1300.0),
    ("URU", "South America", "Montevideo", 3.4, "UYU", 52.0),
    ("COL", "South America", "Bogotá", 52.0, "COP", 5200.0),
    ("MEX", "Central America", "Mexico City", 129.0, "MXN", 24.0),
    ("JAM", "Caribbean", "Kingston", 2.8, "JMD", 200.0),
    ("NGA", "West Africa", "Abuja", 224.0, "NGN", 1900.0),
    ("GHA", "West Africa", "Accra", 34.0, "GHS", 16.0),
    ("SEN", "West Africa", "Dakar", 18.0, "XOF", 765.0),
    ("MLI", "West Africa", "Bamako", 23.0, "XOF", 765.0),
    ("CIV", "West Africa", "Yamoussoukro", 29.0, "XOF", 765.0),
    ("CMR", "Central Africa", "Yaoundé", 29.0, "XAF", 765.0),
    ("MAR", "North Africa", "Rabat", 37.0, "MAD", 12.5),
    ("ALG", "North Africa", "Algiers", 46.0, "DZD", 170.0),
    ("TUN", "North Africa", "Tunis", 12.4, "TND", 3.9),
];

/// The European Union's 27 members: their players move freely between them.
const EU: &[&str] = &[
    "AUT", "BEL", "BUL", "CRO", "CYP", "CZE", "DEN", "EST", "FIN", "FRA", "GER", "GRE", "HUN", "IRL", "ITA", "LVA", "LTU", "LUX", "MLT", "NED", "POL", "POR", "ROU",
    "SVK", "SVN", "ESP", "SWE",
];

/// Nations filled before the EU list was complete kept the work-permit
/// rules of a non-member. Gives them a member's rules, unless they were
/// changed since.
fn backfill_eu(world: &mut World) {
    for n in world.nations.iter_mut() {
        let r = &mut n.record.profile.rules;
        let stale = n.record.profile.team_style.is_some() && r.work_permit && r.permit_threshold == 60 && r.bloc.is_none() && r.treated_as_domestic.is_empty();
        if stale && EU.contains(&n.code.as_str()) {
            r.work_permit = false;
            r.permit_threshold = 0;
            r.bloc = Some("European Union".into());
        }
    }
}

/// Traditional national-team rivalries between pack nations.
const RIVALS: &[(&str, &str)] = &[
    ("ENG", "SCO"),
    ("ENG", "GER"),
    ("ENG", "ARG"),
    ("ENG", "FRA"),
    ("ESP", "POR"),
    ("FRA", "ITA"),
    ("GER", "NED"),
    ("GER", "AUT"),
    ("NED", "BEL"),
    ("BRA", "ARG"),
    ("ARG", "URU"),
    ("DEN", "SWE"),
    ("NOR", "SWE"),
    ("CRO", "SRB"),
    ("SRB", "BIH"),
    ("MAR", "ALG"),
    ("ALG", "TUN"),
    ("NGA", "GHA"),
    ("CIV", "SEN"),
    ("SCO", "WAL"),
    ("IRL", "NIR"),
];

fn climate_of(nation: &str) -> Climate {
    match nation {
        "ENG" | "SCO" | "WAL" | "NIR" | "IRL" | "FRA" | "NED" | "BEL" | "DEN" => Climate::Oceanic,
        "GER" | "POL" | "AUT" | "SRB" | "BIH" | "CRO" | "SWE" | "NOR" => Climate::Continental,
        "SUI" => Climate::Alpine,
        "ESP" | "ITA" | "POR" | "TUR" | "TUN" => Climate::Mediterranean,
        "MAR" | "ALG" | "MLI" => Climate::Arid,
        "URU" | "ARG" => Climate::Subtropical,
        _ => Climate::Tropical,
    }
}

fn continent_body(continent: &str) -> (&'static str, &'static str) {
    match continent {
        "Europe" => ("European Football Union", "EFU"),
        "Africa" => ("Pan-African Football Union", "PAFU"),
        "South America" => ("South American Football Union", "SAFU"),
        "North America" => ("North and Central American Football Union", "NCAFU"),
        _ => ("Continental Football Union", "CFU"),
    }
}

/// A plausible fictional name from people of a nation already in the world.
fn borrowed_name(names: &HashMap<String, (Vec<String>, Vec<String>)>, nation: &str, rng: &mut Rng) -> Option<String> {
    let (first, last) = names.get(nation)?;
    if first.is_empty() || last.is_empty() {
        return None;
    }
    Some(format!("{} {}", rng.pick(first), rng.pick(last)))
}

fn names_by_nation(world: &World) -> HashMap<String, (Vec<String>, Vec<String>)> {
    let mut out: HashMap<String, (Vec<String>, Vec<String>)> = HashMap::new();
    for p in world.players.iter().step_by(7) {
        let e = out.entry(p.person.nationality.clone()).or_default();
        if e.0.len() < 60 {
            e.0.push(p.person.first_name.clone());
            e.1.push(p.person.last_name.clone());
        }
    }
    out
}

pub fn fill(world: &mut World) {
    backfill_eu(world);
    fill_nations(world);
    let need_names = world.clubs.iter().any(|c| c.record.heritage.local_reputation == 0)
        || world.nations.iter().any(|n| !world.associations.iter().any(|a| a.nation.as_deref() == Some(n.code.as_str())));
    let names = if need_names { names_by_nation(world) } else { HashMap::new() };
    fill_associations(world, &names);
    fill_cities(world);
    fill_clubs(world, &names);
    fill_stadiums(world);
    fill_competitions(world);
    fill_media(world);
    fill_people(world);
}

// ---------------------------------------------------------------- nations

fn fill_nations(world: &mut World) {
    let seed = world.meta.seed;
    let league_nations = world.league_nations();
    for n in world.nations.iter_mut() {
        // Done once (a style is always set). A pack's own nation facts
        // (short name, capital, coefficient...) are kept.
        if n.record.profile.team_style.is_some() {
            continue;
        }
        let mut rng = Rng::new(seed).fork(&format!("depth-nation-{}", n.code));
        let rec = &mut n.record;
        let fact = NATION_FACTS.iter().find(|f| f.0 == n.code);
        let p = &mut rec.profile;
        if p.short_name.is_empty() {
            p.short_name = if n.name.chars().count() <= 12 { n.name.clone() } else { n.code.clone() };
        }
        if let Some(&(_, region, capital, pop, cur, rate)) = fact.filter(|_| p.capital.is_empty()) {
            p.region = region.into();
            p.capital = capital.into();
            p.population_m = pop;
            p.currency = cur.into();
            p.exchange_rate = rate;
        }
        p.rivals = RIVALS
            .iter()
            .filter_map(|&(a, b)| {
                if a == n.code {
                    Some(b)
                } else if b == n.code {
                    Some(a)
                } else {
                    None
                }
            })
            .map(String::from)
            .collect();
        p.regional_strength = r(&mut rng, f64::from(rec.reputation) - 5.0, 6.0);
        p.team_formation = rng.pick(&["4-3-3", "4-2-3-1", "4-4-2", "3-5-2", "3-4-3", "4-1-4-1"]).to_string();
        p.team_style = Some(*rng.pick(Style::ALL));
        p.abroad_tolerance = rng.range_u32(30, 90) as u8;
        p.coefficient = if p.coefficient > 0.0 {
            p.coefficient
        } else if league_nations.contains(&n.code) { (f32::from(rec.reputation) - 50.0).max(5.0) * 0.6 } else { 0.0 };
        p.womens_reputation = r(&mut rng, f64::from(rec.reputation) - 8.0, 10.0);
        p.youth_policy = Some(*rng.pick(YouthPolicy::ALL));
        p.popularity_trend = rng.range_i64(-2, 4) as i8;
        let eu = EU.contains(&n.code.as_str());
        p.rules = NationRules {
            work_permit: !eu,
            permit_threshold: if eu { 0 } else { 60 },
            treated_as_domestic: match n.code.as_str() {
                "ENG" | "SCO" | "WAL" | "NIR" => ["ENG", "SCO", "WAL", "NIR", "IRL"].iter().filter(|c| **c != n.code).map(|c| c.to_string()).collect(),
                _ => Vec::new(),
            },
            bloc: eu.then(|| "European Union".to_string()),
            eligibility_years: 5,
        };
        let eco = f64::from(rec.economy);
        let dev = f64::from(rec.development);
        p.market = NationMarket {
            wage_level: r(&mut rng, eco * 0.7 + dev * 0.3, 5.0),
            transfer_strength: r(&mut rng, eco * 0.5 + f64::from(rec.reputation) * 0.5, 5.0),
            club_finances: r(&mut rng, eco * 0.8, 6.0),
            domestic_demand: r(&mut rng, f64::from(rec.game_importance) * 0.7, 8.0),
            foreign_demand: r(&mut rng, eco * 0.6, 10.0),
            youth_production: rec.youth_rating,
            emigration: r(&mut rng, 100.0 - eco * 0.7, 8.0),
            inflation_pct: (rng.uniform(1.0, 6.0) * 10.0).round() as f32 / 10.0,
        };
    }
}

fn fill_associations(world: &mut World, names: &HashMap<String, (Vec<String>, Vec<String>)>) {
    let seed = world.meta.seed;
    let biggest_city: BTreeMap<String, Id> = {
        let mut best: BTreeMap<String, (u32, Id)> = BTreeMap::new();
        for c in &world.cities {
            let pop = c.population_k.unwrap_or(0);
            let e = best.entry(c.nation.clone()).or_insert((pop, c.id));
            if pop > e.0 {
                *e = (pop, c.id);
            }
        }
        best.into_iter().map(|(k, v)| (k, v.1)).collect()
    };
    let mut next = world.associations.iter().map(|a| a.id).max().unwrap_or(0);
    // Continental bodies and a world body first, so nations can point at them.
    let mut continents: Vec<String> = world.nations.iter().map(|n| n.record.continent.clone()).filter(|c| !c.is_empty()).collect();
    continents.sort();
    continents.dedup();
    for continent in &continents {
        let (name, short) = continent_body(continent);
        if world.associations.iter().any(|a| a.name == name) {
            continue;
        }
        next += 1;
        let members: Vec<String> = world.nations.iter().filter(|n| &n.record.continent == continent).map(|n| n.code.clone()).collect();
        let comps = if continent == "Europe" { world.competitions.iter().filter(|c| c.nation == CONTINENTAL).map(|c| c.id).collect() } else { Vec::new() };
        world.associations.push(Association {
            id: next,
            name: name.into(),
            short_name: short.into(),
            kind: AssociationKind::Continental,
            nation: None,
            members,
            headquarters: None,
            president: String::new(),
            reputation: 85,
            resources: 85,
            development_funding: 50_000_000,
            competitions: comps,
            discipline: Discipline { violent_conduct_ban: 1, red_card_fine: 10_000, ineligible_penalty: 3 },
        });
    }
    if !world.associations.iter().any(|a| a.kind == AssociationKind::World) {
        next += 1;
        world.associations.push(Association {
            id: next,
            name: "World Football Federation".into(),
            short_name: "WFF".into(),
            kind: AssociationKind::World,
            nation: None,
            members: world.nations.iter().map(|n| n.code.clone()).collect(),
            headquarters: None,
            president: String::new(),
            reputation: 95,
            resources: 99,
            development_funding: 200_000_000,
            competitions: Vec::new(),
            discipline: Discipline::default(),
        });
    }
    let nations: Vec<(String, String, u8, u8, String)> = world
        .nations
        .iter()
        .map(|n| (n.code.clone(), n.record.association.clone(), n.record.reputation, n.record.economy, n.record.continent.clone()))
        .collect();
    for (code, name, rep, eco, continent) in nations {
        let conf = world.associations.iter().find(|a| a.name == continent_body(&continent).0).map(|a| a.id);
        if let Some(n) = world.nations.iter_mut().find(|n| n.code == code) {
            if n.record.profile.confederation.is_none() {
                n.record.profile.confederation = conf;
            }
        }
        if world.associations.iter().any(|a| a.nation.as_deref() == Some(code.as_str())) {
            continue;
        }
        let mut rng = Rng::new(seed).fork(&format!("depth-fa-{code}"));
        next += 1;
        let comps = world.competitions.iter().filter(|c| c.nation == code).map(|c| c.id).collect();
        world.associations.push(Association {
            id: next,
            name: if name.is_empty() { format!("{code} Football Association") } else { name },
            short_name: format!("{code}FA"),
            kind: AssociationKind::National,
            nation: Some(code.clone()),
            members: Vec::new(),
            headquarters: biggest_city.get(&code).copied(),
            president: borrowed_name(names, &code, &mut rng).unwrap_or_default(),
            reputation: rep,
            resources: r(&mut rng, f64::from(eco) * 0.6 + f64::from(rep) * 0.4, 5.0),
            development_funding: (f64::from(eco) * f64::from(rep) * 2_000.0) as i64 / 10_000 * 10_000,
            competitions: comps,
            discipline: Discipline { violent_conduct_ban: 1, red_card_fine: 2_000 + i64::from(eco) * 50, ineligible_penalty: 3 },
        });
    }
}

// ---------------------------------------------------------------- cities

fn fill_cities(world: &mut World) {
    if world.cities.iter().all(|c| c.detail.attraction != 0) {
        return;
    }
    let seed = world.meta.seed;
    let nation_eco: BTreeMap<String, (u8, Vec<String>)> =
        world.nations.iter().map(|n| (n.code.clone(), (n.record.economy, n.record.languages.clone()))).collect();
    // Rival cities: cities whose clubs are rivals.
    let mut rival_cities: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for c in &world.clubs {
        let Some(a) = c.record.city_id else { continue };
        for rid in &c.rival_ids {
            if let Some(b) = world.club(*rid).and_then(|x| x.record.city_id) {
                if a != b {
                    let e = rival_cities.entry(a).or_default();
                    if !e.contains(&b) {
                        e.push(b);
                    }
                }
            }
        }
    }
    for city in world.cities.iter_mut() {
        if city.detail.attraction != 0 {
            continue;
        }
        let mut rng = Rng::new(seed).fork(&format!("depth-city-{}", city.id));
        let pop = f64::from(city.population_k.unwrap_or(80).max(5));
        let size = (pop.ln() - 3.0) * 12.0; // ~30 for a town of 100k, ~60 for a city of 1m
        let (eco, langs) = nation_eco.get(&city.nation).cloned().unwrap_or((50, Vec::new()));
        let climate = climate_of(&city.nation);
        let d = &mut city.detail;
        d.attraction = r(&mut rng, 25.0 + size * 0.8, 10.0);
        d.climate = Some(climate);
        let (summer, winter, rain): (i8, i8, u16) = match climate {
            Climate::Oceanic => (20, 5, 150),
            Climate::Continental => (24, -1, 110),
            Climate::Alpine => (21, -3, 130),
            Climate::Mediterranean => (30, 10, 60),
            Climate::Arid => (35, 14, 30),
            Climate::Subtropical => (28, 11, 90),
            Climate::Tropical => (32, 25, 120),
        };
        d.summer_c = Some(summer + rng.range_i64(-2, 2) as i8);
        d.winter_c = Some(winter + rng.range_i64(-2, 2) as i8);
        d.rain_days = Some((i64::from(rain) + rng.range_i64(-15, 15)).max(5) as u16);
        d.languages = langs;
        d.economy = r(&mut rng, f64::from(eco) * 0.7 + size * 0.4, 6.0);
        d.football_popularity = r(&mut rng, 70.0, 12.0);
        d.youth_talent = r(&mut rng, 30.0 + size * 0.7, 10.0);
        d.rival_cities = rival_cities.get(&city.id).cloned().unwrap_or_default();
        d.cost_of_living = r(&mut rng, f64::from(eco) * 0.5 + size * 0.6, 6.0);
        d.relocation_appeal = r(&mut rng, f64::from(d.attraction) * 0.7 + f64::from(d.economy) * 0.3, 6.0);
    }
}

// ---------------------------------------------------------------- clubs

const MOTTOS: &[&str] = &[
    "Arte et labore",
    "Nil satis nisi optimum",
    "Victoria concordia crescit",
    "Superbia in proelio",
    "Audere est facere",
    "Consilio et animis",
    "Ever onward",
    "Together we rise",
    "By effort, by pride",
    "Faith and fight",
    "Forward as one",
    "Labor omnia vincit",
];

fn fill_clubs(world: &mut World, names: &HashMap<String, (Vec<String>, Vec<String>)>) {
    let seed = world.meta.seed;
    if world.clubs.iter().any(|c| c.record.heritage.local_reputation == 0) {
        let snapshot: Vec<(Id, String, String, String, u8, Vec<Id>, bool)> = world
            .clubs
            .iter()
            .map(|c| (c.id, c.town.clone(), c.region.clone(), c.nation.clone(), c.tier, c.rival_ids.clone(), world.is_reserve_club(c.id)))
            .collect();
        let mut claimed_feeders: std::collections::HashSet<Id> = world
            .clubs
            .iter()
            .flat_map(|c| c.record.heritage.affiliations.iter().filter(|a| a.kind == AffiliationKind::Feeder).map(|a| a.club_id))
            .collect();
        let region_of_city: BTreeMap<Id, Option<Id>> = world.cities.iter().map(|c| (c.id, c.region_id)).collect();
        let owner_kind: BTreeMap<Id, (OwnerKind, Option<String>)> = world.owners.iter().map(|o| (o.id, (o.kind, Some(o.person.full_name())))).collect();
        let year = world.meta.start_date.year;
        for i in 0..world.clubs.len() {
            if world.clubs[i].record.heritage.local_reputation != 0 {
                continue;
            }
            let club = world.clubs[i].clone();
            let mut rng = Rng::new(seed).fork(&format!("depth-club-{}", club.id));
            let rep = f64::from(club.reputation);
            let tier = club.tier;
            let mut h = ClubHeritage {
                local_reputation: r(&mut rng, rep + 15.0, 5.0),
                world_reputation: r(&mut rng, (rep - 30.0) * 1.2, 6.0),
                continental_reputation: r(&mut rng, (rep - 20.0) * 1.1, 6.0),
                ..Default::default()
            };
            if rng.chance(0.3) {
                h.motto = Some(rng.pick(MOTTOS).to_string());
            }
            h.culture = match tier {
                1 => "A big club that expects to compete for honours every season.",
                2 => "An ambitious club with a big-club past and a loyal following.",
                3 => "A proud community club that has known better days.",
                4 => "A hard-working club built on its local roots.",
                _ => "A small club run on goodwill and volunteers.",
            }
            .to_string();
            let pool: &[Philosophy] = match tier {
                1 => &[Philosophy::Attacking, Philosophy::Possession, Philosophy::BigSpender, Philosophy::Youth, Philosophy::Stability],
                2 | 3 => &[Philosophy::Youth, Philosophy::BuyToSell, Philosophy::Attacking, Philosophy::Counter, Philosophy::Thrifty, Philosophy::Local],
                _ => &[Philosophy::Local, Philosophy::Thrifty, Philosophy::Physical, Philosophy::Youth, Philosophy::Counter],
            };
            h.philosophies.push(*rng.pick(pool));
            if rng.chance(0.5) {
                let second = *rng.pick(pool);
                if !h.philosophies.contains(&second) {
                    h.philosophies.push(second);
                }
            }
            h.vision = match tier {
                1 => "Win the league and become a force in continental football.",
                2 => "Win promotion and establish the club in the top flight.",
                3 => "Build a squad and finances fit for the second tier.",
                4 => "Grow steadily and keep the club on a sound footing.",
                _ => "Survive, grow the community and aim for league football.",
            }
            .to_string();
            h.board_expectation = Some(match (tier, club.reputation) {
                (1, r) if r >= 80 => BoardExpectation::Title,
                (1, r) if r >= 70 => BoardExpectation::Europe,
                (1, _) => BoardExpectation::Survive,
                (_, r) if r >= 60 => BoardExpectation::Promotion,
                (_, r) if r >= 45 => BoardExpectation::TopHalf,
                _ => BoardExpectation::MidTable,
            });
            h.tactical_identity = Some(*rng.pick(TacticalIdentity::ALL));
            for _ in 0..rng.range_u32(0, 3) {
                if let Some(n) = borrowed_name(names, &club.nation, &mut rng) {
                    h.legends.push(n);
                }
            }
            for rid in &club.rival_ids {
                let (same_town, same_region) = snapshot.iter().find(|x| x.0 == *rid).map(|x| (x.1 == club.town, x.2 == club.region)).unwrap_or((false, false));
                let base = if same_town {
                    90.0
                } else if same_region {
                    72.0
                } else {
                    52.0
                };
                h.rivalries.push(Rivalry { club_id: *rid, intensity: r(&mut rng, base, 6.0), derby: same_town.then(|| format!("The {} derby", club.town)) });
            }
            h.followers_k = (f64::from(club.fan_base) / 1000.0 * (rep / 40.0).powf(2.0) * rng.uniform(0.6, 1.4)) as u32;
            h.brand = r(&mut rng, (rep - 25.0) * 1.2, 6.0);
            if rng.chance(0.15) {
                let suffix = rng.pick(&["Athletic", "Association", "Rovers", "Wanderers", "Swifts", "Albion"]);
                let until = (club.founded + rng.range_i64(5, 60) as i32).min(year - 1);
                h.former_names.push((format!("{} {suffix}", club.town), until));
            }
            // A big club takes a smaller club in its region as a feeder.
            let club_is_reserve = snapshot.get(i).is_some_and(|x| x.6);
            if tier <= 2 && !club_is_reserve && !club.region.is_empty() && rng.chance(0.25) {
                let candidates: Vec<Id> = snapshot
                    .iter()
                    .filter(|x| {
                        x.0 != club.id
                            && x.3 == club.nation
                            && x.2 == club.region
                            && x.4 >= tier + 2
                            && !x.6
                            && !claimed_feeders.contains(&x.0)
                            && !club.rival_ids.contains(&x.0)
                            && !x.5.contains(&club.id)
                    })
                    .map(|x| x.0)
                    .collect();
                if !candidates.is_empty() {
                    let f = *rng.pick(&candidates);
                    claimed_feeders.insert(f);
                    h.affiliations.push(Affiliation {
                        club_id: f,
                        kind: AffiliationKind::Feeder,
                        since: Some(year - rng.range_i64(1, 10) as i32),
                        terms: "Loans and first option on young players".into(),
                    });
                }
            }
            let city = club.record.city_id;
            let owner = owner_kind.get(&club.owner_id).cloned();
            let ops = ClubOperations {
                scouting_range: Some(match tier {
                    1 => *rng.pick(&[ScoutingRange::Worldwide, ScoutingRange::Continental]),
                    2 => *rng.pick(&[ScoutingRange::Continental, ScoutingRange::National]),
                    3 => ScoutingRange::National,
                    4 => ScoutingRange::Regional,
                    _ => ScoutingRange::Local,
                }),
                recruitment_network: r(&mut rng, 85.0 - f64::from(tier) * 12.0, 6.0),
                training_ground_city: city,
                training_ground_owned: tier <= 3 || rng.chance(0.4),
                academy_city: city,
                other_sites: Vec::new(),
                youth_region: city.and_then(|c| region_of_city.get(&c).copied().flatten()),
                youth_intake_day: None,
                academy_philosophy: Some(*rng.pick(AcademyPhilosophy::ALL)),
                scouting_budget: [2_000_000, 400_000, 120_000, 40_000, 8_000][usize::from(tier.clamp(1, 5) - 1)],
                recruitment_budget: [1_500_000, 300_000, 80_000, 25_000, 5_000][usize::from(tier.clamp(1, 5) - 1)],
                medical_budget: [3_000_000, 600_000, 150_000, 50_000, 10_000][usize::from(tier.clamp(1, 5) - 1)],
                academy_budget: [5_000_000, 1_000_000, 300_000, 80_000, 15_000][usize::from(tier.clamp(1, 5) - 1)],
                shareholders: match owner {
                    Some((OwnerKind::FanTrust, _)) => vec![
                        Shareholding { holder: "Supporters' trust".into(), owner_id: Some(club.owner_id), pct: 60 },
                        Shareholding { holder: "Local investors".into(), owner_id: None, pct: 40 },
                    ],
                    Some((OwnerKind::Consortium, Some(name))) => vec![
                        Shareholding { holder: name, owner_id: Some(club.owner_id), pct: 55 },
                        Shareholding { holder: "Consortium partners".into(), owner_id: None, pct: 45 },
                    ],
                    Some((_, Some(name))) => vec![Shareholding { holder: name, owner_id: Some(club.owner_id), pct: rng.range_u32(80, 100) as u8 }],
                    _ => Vec::new(),
                },
            };
            let c = &mut world.clubs[i];
            c.record.heritage = ClubHeritage { aliases: c.record.heritage.aliases.clone(), ..h };
            c.record.operations = ops;
        }
        // The other side of each feeder tie.
        let ties: Vec<(Id, Id, Option<i32>, String)> = world
            .clubs
            .iter()
            .flat_map(|c| {
                c.record.heritage.affiliations.iter().filter(|a| a.kind == AffiliationKind::Feeder).map(move |a| (c.id, a.club_id, a.since, a.terms.clone()))
            })
            .collect();
        for (parent, feeder, since, terms) in ties {
            let target = match world.clubs.binary_search_by_key(&feeder, |c| c.id) {
                Ok(idx) => Some(&mut world.clubs[idx]),
                Err(_) => world.clubs.iter_mut().find(|c| c.id == feeder),
            };
            if let Some(f) = target {
                if !f.record.heritage.affiliations.iter().any(|a| a.club_id == parent) {
                    f.record.heritage.affiliations.push(Affiliation { club_id: parent, kind: AffiliationKind::Parent, since, terms });
                }
            }
        }
    }
    // Fan culture.
    if world.clubs.iter().any(|c| c.record.supporters.culture.affluence == 0) {
        let nation_of: BTreeMap<Id, String> = world.clubs.iter().map(|c| (c.id, c.nation.clone())).collect();
        let all_nations: Vec<String> = world.nations.iter().map(|n| n.code.clone()).collect();
        for c in world.clubs.iter_mut() {
            if c.record.supporters.culture.affluence != 0 {
                continue;
            }
            let mut rng = Rng::new(seed).fork(&format!("depth-fans-{}", c.id));
            let s = &mut c.record.supporters;
            let rep = f64::from(c.reputation);
            let mut seg: Vec<f64> = vec![
                rng.uniform(4.0, 12.0),
                rng.uniform(25.0, 40.0),
                rng.uniform(10.0, 22.0),
                rng.uniform(8.0, 20.0),
                rng.uniform(1.0, 4.0) + rep / 25.0,
                rng.uniform(8.0, 18.0),
            ];
            let total: f64 = seg.iter().sum();
            for x in seg.iter_mut() {
                *x = *x * 100.0 / total;
            }
            let mut pct: Vec<u8> = seg.iter().map(|x| x.round() as u8).collect();
            let diff = 100i32 - pct.iter().map(|&x| i32::from(x)).sum::<i32>();
            pct[1] = (i32::from(pct[1]) + diff) as u8;
            let home = nation_of.get(&c.id).cloned().unwrap_or_default();
            let home_share = (100.0 - (rep - 50.0).max(0.0) * 0.6 - rng.uniform(0.0, 4.0)).round() as u8;
            let mut distribution = vec![(home.clone(), home_share)];
            let rest = 100 - home_share;
            if rest > 0 {
                let others: Vec<&String> = all_nations.iter().filter(|n| **n != home).collect();
                if !others.is_empty() {
                    let a = rng.pick(&others).to_string();
                    distribution.push((a, rest));
                }
            }
            let tier_share = [0.75, 0.55, 0.4, 0.25, 0.1][usize::from(c.tier.clamp(1, 5) - 1)];
            let short = c.short_name.clone();
            s.culture = FanCulture {
                expectation: Some(match c.record.heritage.board_expectation {
                    Some(BoardExpectation::Title) => FanExpectation::Title,
                    Some(BoardExpectation::Europe) => FanExpectation::Challenge,
                    Some(BoardExpectation::Promotion) => FanExpectation::Promotion,
                    Some(BoardExpectation::TopHalf) => FanExpectation::Challenge,
                    Some(BoardExpectation::Survive) => FanExpectation::Survive,
                    _ => FanExpectation::MidTable,
                }),
                affluence: r(&mut rng, 45.0 + rep * 0.15, 12.0),
                temperament: r(&mut rng, f64::from(s.passion) * 0.6 + (100.0 - f64::from(s.patience)) * 0.4, 8.0),
                hardcore_pct: pct[0],
                core_pct: pct[1],
                family_pct: pct[2],
                fair_weather_pct: pct[3],
                corporate_pct: pct[4],
                casual_pct: pct[5],
                confidence: r(&mut rng, 55.0, 8.0),
                sentiment: 0,
                growth_pct: 0,
                distribution,
                groups: {
                    let mut g = vec![format!("{short} Supporters' Trust")];
                    if rng.chance(0.5) {
                        g.push(format!("{} Independent Supporters", c.town));
                    }
                    g
                },
                season_ticket_holders: (f64::from(s.average_attendance) * tier_share * rng.uniform(0.8, 1.1)) as u32,
            };
        }
    }
}

fn fill_stadiums(world: &mut World) {
    if world.stadiums.iter().all(|st| st.record.venue.environment != 0) {
        return;
    }
    let seed = world.meta.seed;
    let users: BTreeMap<Id, Vec<(Id, u8, Vec<String>, String, u8)>> = {
        let mut m: BTreeMap<Id, Vec<(Id, u8, Vec<String>, String, u8)>> = BTreeMap::new();
        for c in &world.clubs {
            m.entry(c.stadium_id).or_default().push((c.id, c.tier, c.colours.clone(), c.town.clone(), c.record.supporters.passion));
        }
        m
    };
    for st in world.stadiums.iter_mut() {
        if st.record.venue.environment != 0 {
            continue;
        }
        let mut rng = Rng::new(seed).fork(&format!("depth-stadium-{}", st.id));
        let clubs = users.get(&st.id).cloned().unwrap_or_default();
        let tier = clubs.iter().map(|c| c.1).min().unwrap_or(5);
        let passion = clubs.first().map(|c| c.4).unwrap_or(50);
        let cap = st.capacity;
        let seats = st.record.seats;
        let v = &mut st.record.venue;
        v.environment = r(&mut rng, 80.0 - f64::from(tier) * 8.0, 8.0);
        v.undersoil_heating = tier <= 2 || (tier == 3 && rng.chance(0.4));
        v.roof = Some(match st.covered_pct {
            0 => Roof::None,
            100 => Roof::Full,
            _ => Roof::Partial,
        });
        v.floodlights = r(&mut rng, 95.0 - f64::from(tier) * 10.0, 5.0);
        v.digital_boards = tier <= 2;
        v.seat_colours = clubs.first().map(|c| c.2.iter().take(2).cloned().collect()).unwrap_or_default();
        // The main stand with the dugouts is the largest side and the first one
        // with a roof. The ends are the smallest.
        let names = ["North Stand", "South Stand", "East Stand", "West Stand"];
        let shares = [0.25, 0.35, 0.20, 0.20];
        let roofed_from = [50, 25, 75, 100];
        let mut left_cap = cap;
        let mut left_seats = seats;
        for (k, (n, sh)) in names.iter().zip(shares).enumerate() {
            let (c, s) = if k == 3 { (left_cap, left_seats) } else { ((f64::from(cap) * sh) as u32, (f64::from(seats) * sh) as u32) };
            left_cap -= c.min(left_cap);
            left_seats -= s.min(left_seats);
            v.stands.push(Stand { name: n.to_string(), capacity: c, seats: s.min(c), roofed: st.covered_pct >= roofed_from[k] });
        }
        v.pitch_recovery = r(&mut rng, 75.0 - f64::from(tier) * 6.0, 8.0);
        v.pitch_wear = r(&mut rng, 30.0 + f64::from(tier) * 6.0, 8.0);
        v.pitch_care = Some(match tier {
            1 => PitchCare::Elite,
            2 => PitchCare::Daily,
            3 | 4 => PitchCare::Weekly,
            _ => PitchCare::Basic,
        });
        v.maintenance_weekly = i64::from(cap) * [8, 5, 3, 2, 1][usize::from(tier.clamp(1, 5) - 1)] / 10 * 10;
        if st.record.owner == Some(StadiumOwnerKind::Council) {
            v.rental = Some(Rental {
                landlord: format!("{} council", st.town),
                yearly: i64::from(cap) * 15 / 1000 * 1000,
                until: Date::new(world.meta.start_date.year + rng.range_i64(3, 20) as i32, 6, 30),
            });
        }
        if clubs.len() > 1 {
            v.shared_with = clubs.iter().map(|c| c.0).collect();
        }
        v.neutral_venue = cap >= 30_000;
        v.international_venue = cap >= 20_000;
        v.look_seed = Rng::new(seed).fork(&format!("depth-look-{}", st.id)).next_u64();
        v.atmosphere = r(&mut rng, f64::from(passion) * 0.6 + (f64::from(cap).ln() - 7.0) * 6.0, 8.0);
    }
}

// ---------------------------------------------------------------- competitions

const COMP_COLOURS: &[&str] = &["#1f3a93", "#b8860b", "#8b0000", "#006400", "#4b0082", "#2f4f4f", "#c0c0c0", "#0b6e4f"];

fn fill_competitions(world: &mut World) {
    let seed = world.meta.seed;
    for c in world.competitions.iter_mut() {
        if !c.record.detail.scope.is_empty() {
            continue;
        }
        let mut rng = Rng::new(seed).fork(&format!("depth-comp-{}", c.id));
        let d = &mut c.record.detail;
        d.colours = vec![rng.pick(COMP_COLOURS).to_string(), rng.pick(COMP_COLOURS).to_string()];
        d.founded = Some(match (c.kind, c.tier) {
            _ if c.nation == CONTINENTAL => 1955 + rng.range_i64(0, 20) as i32,
            (CompetitionKind::League, Some(t)) => 1888 + i32::from(t) * 10 + rng.range_i64(0, 30) as i32,
            _ => 1871 + rng.range_i64(0, 90) as i32,
        });
        d.scope = if c.nation == CONTINENTAL { "Continental".into() } else { "National".into() };
        d.gender = Some(Gender::Men);
        d.age_group = Some(AgeGroup::Senior);
        d.seeding = Some(match c.kind {
            CompetitionKind::League => Seeding::None,
            _ if c.nation == CONTINENTAL => Seeding::Coefficient,
            _ => Seeding::None,
        });
        if c.kind != CompetitionKind::League {
            d.draw_rules = if c.nation == CONTINENTAL { vec![DrawRule::SameNationApart] } else { vec![DrawRule::RegionalEarlyRounds] };
            d.neutral_final = true;
        }
        d.postponement = Some(Postponement::Weather);
        d.historical_reputation = c.record.reputation;
        if c.kind == CompetitionKind::League {
            d.awards = AwardKind::ALL.to_vec();
        }
        c.record.rules.registration.var = c.tier == Some(1);
        c.record.rules.registration.work_permits = c.tier.is_some_and(|t| t <= 2);
    }
}

// ---------------------------------------------------------------- media and agencies

fn fill_media(world: &mut World) {
    let seed = world.meta.seed;
    if world.media_outlets.iter().any(|m| m.record.market_size == 0) {
        let clubs_by_region: BTreeMap<String, Vec<Id>> = {
            let mut m: BTreeMap<String, Vec<Id>> = BTreeMap::new();
            for c in &world.clubs {
                m.entry(c.region.clone()).or_default().push(c.id);
            }
            m
        };
        let outlets: Vec<(Id, MediaReach, String)> = world.media_outlets.iter().map(|m| (m.id, m.reach, m.medium.clone())).collect();
        for m in world.media_outlets.iter_mut() {
            if m.record.market_size != 0 {
                continue;
            }
            let mut rng = Rng::new(seed).fork(&format!("depth-media-{}", m.id));
            let base = match m.reach {
                MediaReach::National => 80.0,
                MediaReach::Regional => 50.0,
                MediaReach::Fan => 25.0,
            };
            let rec = &mut m.record;
            rec.market_size = r(&mut rng, base, 8.0);
            rec.influence = r(&mut rng, base - 5.0, 10.0);
            rec.finances = r(&mut rng, base - 10.0, 12.0);
            rec.audience_k = (base * base * rng.uniform(0.5, 2.0) * if m.reach == MediaReach::National { 10.0 } else { 1.0 }) as u32;
            let medium = m.medium.to_lowercase();
            rec.channels = [
                (Channel::Print, medium.contains("paper") || medium.contains("print") || medium.contains("magazine")),
                (Channel::Television, medium.contains("tv") || medium.contains("television")),
                (Channel::Radio, medium.contains("radio")),
                (Channel::Podcast, medium.contains("podcast")),
            ]
            .into_iter()
            .filter(|x| x.1)
            .map(|x| x.0)
            .chain([Channel::Online, Channel::Social])
            .collect();
            if m.reach == MediaReach::Fan {
                if let Some(list) = m.region.as_ref().and_then(|r| clubs_by_region.get(r)) {
                    rec.favoured_club = Some(*rng.pick(list));
                }
            }
            rec.leaning = rng.range_i64(-40, 40) as i8;
            rec.rivals = outlets.iter().filter(|o| o.0 != m.id && o.1 == m.reach && o.2 == m.medium).map(|o| o.0).take(2).collect();
        }
    }
    if world.agencies.iter().any(|a| a.record.size.is_none()) {
        let agent_nations: BTreeMap<Id, Vec<String>> = {
            let mut agency_of: BTreeMap<Id, Id> = BTreeMap::new();
            for a in &world.agents {
                agency_of.insert(a.id, a.agency_id);
            }
            let mut m: BTreeMap<Id, Vec<String>> = BTreeMap::new();
            for p in &world.players {
                if let Some(ag) = p.agent_id.and_then(|a| agency_of.get(&a)) {
                    let e = m.entry(*ag).or_default();
                    if !e.contains(&p.person.nationality) && e.len() < 6 {
                        e.push(p.person.nationality.clone());
                    }
                }
            }
            m
        };
        let ids: Vec<(Id, u8)> = world.agencies.iter().map(|a| (a.id, a.reputation)).collect();
        for a in world.agencies.iter_mut() {
            if a.record.size.is_some() {
                continue;
            }
            let mut rng = Rng::new(seed).fork(&format!("depth-agency-{}", a.id));
            let rep = f64::from(a.reputation);
            a.record.size = Some(match a.reputation {
                85.. => AgencySize::Global,
                70..=84 => AgencySize::Large,
                50..=69 => AgencySize::Medium,
                30..=49 => AgencySize::Small,
                _ => AgencySize::Boutique,
            });
            a.record.influence = r(&mut rng, rep, 6.0);
            a.record.specialism = Some(*rng.pick(Specialism::ALL));
            a.record.regions = agent_nations.get(&a.id).cloned().unwrap_or_default();
            a.record.finances = r(&mut rng, rep - 5.0, 8.0);
            a.record.rivals = ids.iter().filter(|x| x.0 != a.id && x.1.abs_diff(a.reputation) <= 5).map(|x| x.0).take(2).collect();
        }
    }
}

// ---------------------------------------------------------------- people

const STYLE_HAIR_COLOURS: &[&str] = &["Blonde", "Platinum", "Red", "Blue", "Silver"];
const COLOURS: &[&str] = &["Black", "Navy", "White", "Grey", "Red", "Green", "Burgundy", "Blue", "Beige", "Olive"];

/// Fills the detail and style of a look from its face seed. Leaves a filled
/// or edited look alone.
pub fn fill_look(a: &mut Appearance, age: u32, athlete: bool) {
    if !a.dna.detail.natural_hair_colour.is_empty() {
        return;
    }
    let mut rng = Rng::new(a.face_seed).fork("dna-detail");
    let tone = a.skin_tone.clamp(1, 6);
    let style = a.hair_style.to_lowercase();
    let grey = a.hair_colour == "Grey";
    let d = &mut a.dna.detail;
    d.undertone = Some(*rng.pick(Undertone::ALL));
    d.complexion = Some(if age > 45 && rng.chance(0.3) { Complexion::Weathered } else { *rng.pick(&Complexion::ALL[..4]) });
    d.skin_texture = Some(*rng.pick(&[SkinTexture::Smooth, SkinTexture::Normal, SkinTexture::Normal, SkinTexture::Rough]));
    let red = a.hair_colour == "Red" || a.hair_colour == "Ginger";
    d.freckles = if tone <= 2 { rng.range_u32(if red { 40 } else { 0 }, if red { 95 } else { 45 }) as u8 } else { rng.range_u32(0, 10) as u8 };
    d.moles = rng.range_u32(0, 4) as u8;
    d.blemishes = if age < 24 { rng.range_u32(0, 40) as u8 } else { rng.range_u32(0, 12) as u8 };
    if rng.chance(if athlete { 0.12 } else { 0.06 }) {
        d.scars.push(Mark { place: *rng.pick(&[BodyPlace::Face, BodyPlace::Leg, BodyPlace::Hand]), size: 1 });
    }
    d.wrinkles = (f64::from(age.saturating_sub(25)) * 2.2 + rng.uniform(-5.0, 5.0)).clamp(0.0, 100.0) as u8;
    d.age_spots = if age >= 50 { rng.range_u32(5, 40) as u8 } else { 0 };
    let receding = style.contains("receding");
    d.hairline = Some(if receding { Hairline::Receding } else { *rng.pick(&Hairline::ALL[..4]) });
    d.baldness = if style.contains("bald") {
        95
    } else if receding {
        rng.range_u32(30, 60) as u8
    } else {
        (f64::from(age.saturating_sub(30)) * 0.8 * rng.uniform(0.0, 1.0)) as u8
    };
    d.natural_hair_colour = if grey { rng.pick(&["Dark brown", "Black", "Light brown"]).to_string() } else { a.hair_colour.clone() };
    if !athlete || rng.chance(0.97) {
        d.dyed_hair_colour = None;
    } else {
        d.dyed_hair_colour = Some(rng.pick(STYLE_HAIR_COLOURS).to_string());
    }
    d.highlights = rng.chance(0.03);
    d.parting = Some(if style.contains("parting") { *rng.pick(&[Parting::Left, Parting::Right]) } else { Parting::None });
    let long = matches!(a.dna.hair_length, Some(HairLength::Long | HairLength::VeryLong));
    if long && athlete && rng.chance(0.35) {
        d.hair_accessory = Some(*rng.pick(HairAccessory::ALL));
    }
    d.greying = if grey { 100 } else { (f64::from(age.saturating_sub(32)) * 2.5 * rng.uniform(0.3, 1.2)).clamp(0.0, 90.0) as u8 };
    d.beard_density = rng.range_u32(20, 95) as u8;
    d.beard_colour = Some(d.natural_hair_colour.clone());
    d.moustache = Some(match a.dna.facial_hair {
        Some(FacialHair::Moustache) => *rng.pick(&Moustache::ALL[1..]),
        _ => Moustache::None,
    });
    d.sideburns = Some(*rng.pick(&[Sideburns::None, Sideburns::Short, Sideburns::Short, Sideburns::Medium, Sideburns::Long]));
    d.beard_greying = d.greying.saturating_sub(10);
    d.brow_shape = Some(*rng.pick(BrowShape::ALL));
    d.brow_thickness = rng.range_u32(25, 90) as u8;
    d.brow_colour = d.natural_hair_colour.clone();
    d.forehead = Some(*rng.pick(Forehead::ALL));
    d.cheekbones = rng.range_u32(20, 90) as u8;
    d.cheek_fullness = rng.range_u32(15, 85) as u8;
    d.lip_shape = Some(*rng.pick(LipShape::ALL));
    d.lip_fullness = rng.range_u32(15, 90) as u8;
    d.ear_shape = Some(*rng.pick(EarShape::ALL));
    d.ear_size = rng.range_u32(25, 80) as u8;
    d.symmetry = rng.range_u32(70, 98) as u8;
    d.shoulder_width = r(&mut rng, f64::from(a.dna.muscularity) * 0.5 + 25.0, 8.0);
    d.torso_length = r(&mut rng, 50.0, 10.0);
    d.arm_length = r(&mut rng, 50.0 + (f64::from(a.height_cm) - 180.0) * 0.8, 8.0);
    d.leg_length = r(&mut rng, 50.0 + (f64::from(a.height_cm) - 180.0) * 0.8, 8.0);
    d.posture = Some(*rng.pick(Posture::ALL));
    d.gait = Some(*rng.pick(Gait::ALL));
    d.run_style = Some(*rng.pick(RunStyle::ALL));
    if rng.chance(if athlete { 0.35 } else { 0.15 }) {
        for _ in 0..rng.range_u32(1, 3) {
            d.tattoos.push(Mark { place: *rng.pick(&BodyPlace::ALL[..7]), size: rng.range_u32(1, 3) as u8 });
        }
    }
    if rng.chance(0.1) {
        d.piercings.push(rng.pick(&["Left ear", "Right ear", "Both ears", "Eyebrow"]).to_string());
    }
    let s = &mut a.dna.style;
    s.clothing = Some(if athlete {
        *rng.pick(&[ClothingStyle::Casual, ClothingStyle::Sporty, ClothingStyle::Streetwear, ClothingStyle::Designer, ClothingStyle::Smart])
    } else {
        *rng.pick(&[ClothingStyle::Smart, ClothingStyle::Classic, ClothingStyle::Casual, ClothingStyle::Understated])
    });
    s.preferred_hair_style = Some(a.hair_style.clone());
    s.preferred_facial_hair = a.dna.facial_hair;
    s.eyewear = Some(if age > 40 && rng.chance(0.35) {
        Eyewear::Glasses
    } else if rng.chance(0.05) {
        Eyewear::Contacts
    } else {
        Eyewear::None
    });
    s.watch = rng.chance(0.5);
    s.jewellery = Some(*rng.pick(&[Jewellery::None, Jewellery::None, Jewellery::Minimal, Jewellery::Chain, Jewellery::Rings, Jewellery::Earrings]));
    s.favourite_colours = vec![rng.pick(COLOURS).to_string()];
}

fn fill_people(world: &mut World) {
    let seed = world.meta.seed;
    let today = world.today();
    let year = today.year;

    if world.players.iter().any(|p| p.appearance.dna.detail.natural_hair_colour.is_empty()) {
        crate::par::each_mut(&mut world.players, 256, |p| {
            let age = p.person.birth_date.age_on(today);
            fill_look(&mut p.appearance, age, true);
        });
    }
    if world.staff.iter().any(|s| s.appearance.dna.detail.natural_hair_colour.is_empty()) {
        crate::par::each_mut(&mut world.staff, 256, |s| {
            let age = s.person.birth_date.age_on(today);
            fill_look(&mut s.appearance, age, false);
        });
    }

    let need_players = world.players.iter().any(|p| p.person.identity.life.personal_reputation == 0);
    let need_staff = world.staff.iter().any(|s| s.person.identity.life.personal_reputation == 0);

    if need_players || need_staff {
        let club_info: BTreeMap<Id, (String, Vec<Id>, Option<Id>)> =
            world.clubs.iter().map(|c| (c.id, (c.nation.clone(), c.rival_ids.clone(), c.record.city_id))).collect();
        let club_in_city: BTreeMap<Id, Id> = {
            let mut m = BTreeMap::new();
            for c in &world.clubs {
                if let Some(city) = c.record.city_id {
                    m.entry(city).or_insert(c.id);
                }
            }
            m
        };
        // Family: players with the same surname and nationality at the same club
        // are brothers; a staff member there of the right age is their father.
        let mut by_family: HashMap<(String, String, Id), Vec<(Id, u32)>> = HashMap::new();
        for p in &world.players {
            if let Some(c) = p.club_id {
                by_family
                    .entry((p.person.last_name.clone(), p.person.nationality.clone(), c))
                    .or_default()
                    .push((p.id, p.person.birth_date.age_on(today)));
            }
        }
        let mut staff_by_family: HashMap<(&str, &str, Id), Vec<(Id, u32)>> = HashMap::new();
        for s in &world.staff {
            if let Some(c) = s.club_id {
                staff_by_family
                    .entry((s.person.last_name.as_str(), s.person.nationality.as_str(), c))
                    .or_default()
                    .push((s.id, s.person.birth_date.age_on(today)));
            }
        }
        let mut family: BTreeMap<Id, Vec<Tie>> = BTreeMap::new();
        let mut staff_family: BTreeMap<Id, Vec<Tie>> = BTreeMap::new();
        for ((last, nat, club), members) in &by_family {
            if members.len() >= 2 {
                for a in members {
                    for b in members.iter().filter(|b| b.0 != a.0 && b.1.abs_diff(a.1) <= 10) {
                        family.entry(a.0).or_default().push(Tie { relation: Relation::Sibling, person: PersonRef { kind: PersonKind::Player, id: b.0 } });
                    }
                }
            }
            if let Some(staff_matches) = staff_by_family.get(&(last.as_str(), nat.as_str(), *club)) {
                for &(sid, sa) in staff_matches {
                    for m in members.iter().filter(|m| (20..=40).contains(&sa.saturating_sub(m.1))) {
                        family.entry(m.0).or_default().push(Tie { relation: Relation::Parent, person: PersonRef { kind: PersonKind::Staff, id: sid } });
                        staff_family.entry(sid).or_default().push(Tie { relation: Relation::Child, person: PersonRef { kind: PersonKind::Player, id: m.0 } });
                    }
                }
            }
        }
        // Friends: two players from the same nation abroad at the same club.
        let mut friends: BTreeMap<Id, Vec<Tie>> = BTreeMap::new();
        if need_players {
            let mut abroad: HashMap<(Id, String), Vec<Id>> = HashMap::new();
            for p in &world.players {
                if let Some(c) = p.club_id {
                    let home = club_info.get(&c).map(|x| x.0.as_str()).unwrap_or("");
                    if !home.is_empty() && p.person.nationality != home {
                        abroad.entry((c, p.person.nationality.clone())).or_default().push(p.id);
                    }
                }
            }
            for ids in abroad.values().filter(|v| v.len() >= 2 && v.len() <= 4) {
                for a in ids {
                    for b in ids.iter().filter(|b| *b != a) {
                        friends.entry(*a).or_default().push(Tie { relation: Relation::Friend, person: PersonRef { kind: PersonKind::Player, id: *b } });
                    }
                }
            }
        }
        let club_tier: BTreeMap<Id, u8> = if need_players { world.clubs.iter().map(|c| (c.id, c.tier)).collect() } else { BTreeMap::new() };
        let city_club = |birthplace: Option<Id>, youth: Option<Id>| -> Option<Id> { birthplace.and_then(|c| club_in_city.get(&c).copied()).or(youth) };

        if need_players {
            for p in world.players.iter_mut() {
                let life = &mut p.person.identity.life;
                if life.personal_reputation != 0 {
                    continue;
                }
                let age = p.person.birth_date.age_on(today);
                let mut rng = Rng::new(seed).fork(&format!("depth-player-{}", p.id));
                let club_nation = p.club_id.and_then(|c| club_info.get(&c)).map(|x| x.0.clone()).unwrap_or_default();
                if !club_nation.is_empty() && club_nation != p.person.nationality {
                    life.residence = Some(club_nation);
                    life.resident_since = Some(year - rng.range_i64(0, 4) as i32);
                }
                life.family = family.remove(&p.id).unwrap_or_default();
                life.relationships = friends.remove(&p.id).unwrap_or_default();
                if let Some(fav) = city_club(p.person.identity.birthplace, p.record.youth_club) {
                    life.favourite_clubs.push(fav);
                    life.disliked_clubs = club_info.get(&fav).map(|x| x.1.clone()).unwrap_or_default();
                }
                let rep = f64::from(p.reputation.current.max(p.ability));
                life.personal_reputation = r(&mut rng, rep * 0.9, 8.0);
                let controversy = f64::from(p.hidden.personality.controversy);
                life.public_image = Some(match (rep, controversy) {
                    (_, c) if c >= 80.0 => PublicImage::Controversial,
                    (r, _) if r >= 85.0 => PublicImage::Celebrity,
                    (r, _) if r >= 70.0 => PublicImage::Popular,
                    (r, _) if r >= 50.0 => PublicImage::Respected,
                    _ => PublicImage::LowProfile,
                });
                life.followers_k = (((f64::from(p.reputation.world) - 20.0).max(0.0) / 10.0).exp() * rng.uniform(0.5, 2.0)) as u32;
                // Plans.
                let plans = &mut p.record.plans;
                plans.preferred_number = p.contract.as_ref().and_then(|c| c.squad_number).or(Some(match p.position {
                    Position::GK => 1,
                    Position::RB => 2,
                    Position::LB => 3,
                    Position::CB => *rng.pick(&[4, 5, 6]),
                    Position::DM => 6,
                    Position::CM => *rng.pick(&[8, 14, 16]),
                    Position::RW => 7,
                    Position::LW => 11,
                    Position::AM => 10,
                    Position::ST => 9,
                }));
                let fit = f64::from(p.attributes.natural_fitness);
                plans.retire_at = Some((33.0 + fit / 25.0 + rng.uniform(-1.5, 1.5)).round().clamp(31.0, 40.0) as u8);
                let pers = &p.hidden.personality;
                plans.after_career = Some(if p.attributes.leadership >= 70 && pers.professionalism >= 60 {
                    *rng.pick(&[AfterCareer::Coach, AfterCareer::Manager])
                } else if pers.extroversion >= 70 {
                    AfterCareer::Pundit
                } else if p.attributes.decisions >= 70 {
                    *rng.pick(&[AfterCareer::Scout, AfterCareer::Director])
                } else {
                    *rng.pick(&[AfterCareer::Business, AfterCareer::Undecided, AfterCareer::Coach])
                });
                let mut obj = Vec::new();
                if pers.ambition >= 70 {
                    obj.push(*rng.pick(&[Objective::WinLeague, Objective::BigMove, Objective::PlayInternational]));
                }
                if pers.loyalty >= 75 {
                    obj.push(Objective::StayLoyal);
                }
                if obj.is_empty() {
                    obj.push(*rng.pick(Objective::ALL));
                }
                plans.objectives = obj;
                // Contract clauses, for some contracts only.
                let tier = p.club_id.and_then(|c| club_tier.get(&c).copied()).unwrap_or(5);
                let value = p.value.max(10_000);
                if let Some(c) = p.contract.as_mut() {
                    let cl = &mut c.terms.clauses;
                    if tier >= 2 && rng.chance(0.3) {
                        cl.promotion_rise_pct = (rng.range_u32(2, 10) * 5) as u8;
                    }
                    if tier <= 3 && rng.chance(0.3) {
                        cl.relegation_cut_pct = (rng.range_u32(2, 8) * 5) as u8;
                    }
                    if tier <= 3 && rng.chance(0.15) {
                        cl.release_on_relegation = Some(round_fee(value as f64 * rng.uniform(0.5, 0.9)));
                    }
                    if tier >= 2 && p.ability >= 60 && rng.chance(0.12) {
                        cl.release_non_promotion = Some(round_fee(value as f64 * rng.uniform(0.7, 1.1)));
                    }
                    if rng.chance(0.05) {
                        cl.release_foreign = Some(round_fee(value as f64 * rng.uniform(1.2, 2.0)));
                    }
                    if p.reputation.world >= 70 && rng.chance(0.4) {
                        cl.image_rights_pct = (rng.range_u32(2, 10) * 5) as u8;
                    }
                    if age <= 23 && rng.chance(0.2) {
                        cl.club_option_years = 1;
                    }
                }
            }
        }
        if need_staff {
            for s in world.staff.iter_mut() {
                let life = &mut s.person.identity.life;
                if life.personal_reputation != 0 {
                    continue;
                }
                let mut rng = Rng::new(seed).fork(&format!("depth-staff-{}", s.id));
                life.family = staff_family.remove(&s.id).unwrap_or_default();
                life.personal_reputation = r(&mut rng, f64::from(s.reputation), 8.0);
                life.public_image = Some(if s.reputation >= 80 {
                    PublicImage::Popular
                } else if s.reputation >= 55 {
                    PublicImage::Respected
                } else {
                    PublicImage::LowProfile
                });
                life.followers_k = (((f64::from(s.reputation) - 30.0).max(0.0) / 12.0).exp() * rng.uniform(0.3, 1.5)) as u32;
                if let Some(fav) = city_club(s.person.identity.birthplace, None) {
                    life.favourite_clubs.push(fav);
                }
            }
        }
    }
    for o in world.owners.iter_mut() {
        let age = o.person.birth_date.age_on(today);
        fill_look(&mut o.appearance, age, false);
        if o.person.identity.life.personal_reputation == 0 {
            let mut rng = Rng::new(seed).fork(&format!("depth-owner-{}", o.id));
            o.person.identity.life.personal_reputation = r(&mut rng, f64::from(o.reputation.max(30)), 8.0);
        }
    }
    let quick = |p: &mut Person, kind: &str, id: Id, base: u8| {
        if p.identity.life.personal_reputation == 0 {
            let mut rng = Rng::new(seed).fork(&format!("depth-{kind}-{id}"));
            p.identity.life.personal_reputation = r(&mut rng, f64::from(base.max(25)), 8.0);
        }
    };
    for x in world.referees.iter_mut() {
        quick(&mut x.person, "referee", x.id, x.accuracy);
    }
    for x in world.agents.iter_mut() {
        quick(&mut x.person, "agent", x.id, x.reputation);
    }
    for x in world.journalists.iter_mut() {
        quick(&mut x.person, "journalist", x.id, x.credibility);
    }
    sanitize_journalist_names(world);
}

/// True when a journalist name token looks like an auto-generated placeholder or
/// internal pack ID (e.g. `"CRCPress1"`, `"ENGPress2"`, `"Journalist 4"`).
pub fn is_placeholder_journalist_name(name: &str) -> bool {
    let s = name.trim();
    if s.is_empty() {
        return true;
    }
    let low = s.to_lowercase();
    let has_digit = low.chars().any(|c| c.is_ascii_digit());
    if has_digit
        && ["press", "journalist", "reporter", "media", "writer", "staff", "placeholder", "unknown"]
            .iter()
            .any(|kw| low.contains(kw))
    {
        return true;
    }
    matches!(low.as_str(), "press" | "journalist" | "reporter" | "unknown" | "tbd" | "n/a")
}

/// Replaces any placeholder journalist names (such as `CRCPress1` from real-data
/// packs) deterministically with real same-nationality names from the world.
pub fn sanitize_journalist_names(world: &mut World) {
    let needs_fix = world.journalists.iter().any(|j| {
        is_placeholder_journalist_name(&j.person.last_name)
            || is_placeholder_journalist_name(&j.person.first_name)
            || j.person.aliases.iter().any(|a| is_placeholder_journalist_name(a))
    });
    if !needs_fix {
        return;
    }
    let mut surnames_by_nat: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut firsts_by_nat: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add_person = |p: &Person| {
        let nat = p.nationality.to_uppercase();
        if !is_placeholder_journalist_name(&p.last_name) && p.last_name.chars().count() >= 3 {
            surnames_by_nat.entry(nat.clone()).or_default().push(p.last_name.clone());
        }
        if !is_placeholder_journalist_name(&p.first_name) && p.first_name.chars().count() >= 2 {
            firsts_by_nat.entry(nat).or_default().push(p.first_name.clone());
        }
    };
    for p in &world.players {
        add_person(&p.person);
    }
    for s in &world.staff {
        add_person(&s.person);
    }
    for v in surnames_by_nat.values_mut() {
        v.sort();
        v.dedup();
    }
    for v in firsts_by_nat.values_mut() {
        v.sort();
        v.dedup();
    }
    const FALLBACK_SURNAMES: &[&str] = &[
        "Bennett", "Clarke", "Collins", "Davies", "Edwards", "Fletcher", "Graham", "Harrison",
        "Hughes", "Mendoza", "Morales", "Parker", "Ramirez", "Reed", "Shaw", "Turner", "Vargas", "Walker",
    ];
    const FALLBACK_FIRSTS: &[&str] = &[
        "Alex", "Carlos", "Daniel", "David", "James", "Liam", "Lucas", "Mark", "Nathan", "Oliver", "Sam", "Tom",
    ];
    let seed = world.meta.seed;
    for j in world.journalists.iter_mut() {
        let nat = j.person.nationality.to_uppercase();
        let mut rng = Rng::new(seed).fork(&format!("sanitize-journalist-{}", j.id));
        if is_placeholder_journalist_name(&j.person.first_name) {
            let pick_first = firsts_by_nat
                .get(&nat)
                .filter(|v| !v.is_empty())
                .map(|v| rng.pick(v).clone())
                .unwrap_or_else(|| (*rng.pick(FALLBACK_FIRSTS)).to_string());
            j.person.first_name = pick_first;
        }
        if is_placeholder_journalist_name(&j.person.last_name) {
            let pick_last = surnames_by_nat
                .get(&nat)
                .filter(|v| !v.is_empty())
                .and_then(|v| {
                    let chosen = rng.pick(v);
                    if !chosen.eq_ignore_ascii_case(&j.person.first_name) {
                        Some(chosen.clone())
                    } else {
                        v.iter().find(|x| !x.eq_ignore_ascii_case(&j.person.first_name)).cloned()
                    }
                })
                .unwrap_or_else(|| (*rng.pick(FALLBACK_SURNAMES)).to_string());
            j.person.last_name = pick_last;
        }
        j.person.aliases.retain(|a| !is_placeholder_journalist_name(a));
    }
}

fn round_fee(v: f64) -> i64 {
    let step = if v >= 1_000_000.0 { 100_000.0 } else { 10_000.0 };
    ((v / step).round() * step).max(step) as i64
}

// ---------------------------------------------------------------- ageing

/// Once a season: hair greys and thins, faces line, and some people change
/// their hairstyle or facial hair. Each change is logged in the look
/// history, so portraits can be redrawn and compared.
pub fn age_looks(world: &mut World, year: i32) {
    let seed = world.meta.seed;
    let today = world.today();
    let styles: Vec<String> = {
        let mut v: Vec<String> = world.players.iter().map(|p| p.appearance.hair_style.clone()).collect();
        v.sort();
        v.dedup();
        v.retain(|s| s != "Receding" && s != "Bald");
        v
    };
    let step = |a: &mut Appearance, age: u32, key: String, restyle: f64| {
        if a.dna.detail.natural_hair_colour.is_empty() {
            return;
        }
        let mut rng = Rng::new(seed).fork(&format!("age-{key}-{year}"));
        let d = &mut a.dna.detail;
        let mut log = |field: &str, from: &str, to: &str| {
            d.look_history.push(LookChange { year, field: field.into(), from: from.into(), to: to.into() });
        };
        if age >= 33 {
            let before = d.greying;
            d.greying = (u32::from(d.greying) + rng.range_u32(1, 5)).min(100) as u8;
            d.beard_greying = (u32::from(d.beard_greying) + rng.range_u32(1, 5)).min(100) as u8;
            if before < 70 && d.greying >= 70 && a.hair_colour != "Grey" && d.dyed_hair_colour.is_none() {
                log("hair_colour", &a.hair_colour, "Grey");
                a.hair_colour = "Grey".into();
            }
        }
        if age >= 26 {
            d.wrinkles = (u32::from(d.wrinkles) + rng.range_u32(1, 3)).min(100) as u8;
        }
        if age >= 50 {
            d.age_spots = (u32::from(d.age_spots) + rng.range_u32(0, 2)).min(100) as u8;
        }
        if d.hairline == Some(Hairline::Receding) || age >= 35 {
            let before = d.baldness;
            d.baldness = (u32::from(d.baldness) + rng.range_u32(0, 4)).min(100) as u8;
            if before < 60 && d.baldness >= 60 && a.hair_style != "Shaved" && !a.hair_style.contains("Bald") {
                log("hair_style", &a.hair_style, "Shaved");
                a.hair_style = "Shaved".into();
                a.dna.hair_length = Some(HairLength::Shaved);
                return;
            }
        }
        if d.baldness < 50 && !styles.is_empty() && rng.chance(restyle) {
            let to = rng.pick(&styles).clone();
            if to != a.hair_style {
                log("hair_style", &a.hair_style, &to);
                a.hair_style = to;
            }
        }
        if rng.chance(restyle) {
            let to = *rng.pick(&[FacialHair::CleanShaven, FacialHair::Stubble, FacialHair::Beard, FacialHair::Goatee]);
            if Some(to) != a.dna.facial_hair {
                let from = a.dna.facial_hair.map(|f| f.label()).unwrap_or("None");
                log("facial_hair", from, to.label());
                a.dna.facial_hair = Some(to);
                a.dna.beard_length = matches!(to, FacialHair::Beard | FacialHair::Goatee).then_some(BeardLength::Short);
            }
        }
    };
    for p in world.players.iter_mut() {
        let age = p.person.birth_date.age_on(today);
        step(&mut p.appearance, age, format!("p{}", p.id), 0.08);
    }
    for s in world.staff.iter_mut() {
        let age = s.person.birth_date.age_on(today);
        step(&mut s.appearance, age, format!("s{}", s.id), 0.03);
    }
    for o in world.owners.iter_mut() {
        let age = o.person.birth_date.age_on(today);
        step(&mut o.appearance, age, format!("o{}", o.id), 0.02);
    }
}

/// Drops ties to people who have left the world (retired staff and
/// players), so links never dangle. Run at the start of each season.
pub fn prune_links(world: &mut World) {
    use std::collections::HashSet;
    let players: HashSet<Id> = world.players.iter().map(|p| p.id).collect();
    let staff: HashSet<Id> = world.staff.iter().map(|s| s.id).collect();
    let owners: HashSet<Id> = world.owners.iter().map(|s| s.id).collect();
    let referees: HashSet<Id> = world.referees.iter().map(|s| s.id).collect();
    let agents: HashSet<Id> = world.agents.iter().map(|s| s.id).collect();
    let journalists: HashSet<Id> = world.journalists.iter().map(|s| s.id).collect();
    let alive = |r: &PersonRef| match r.kind {
        PersonKind::Player => players.contains(&r.id),
        PersonKind::Staff => staff.contains(&r.id),
        PersonKind::Owner => owners.contains(&r.id),
        PersonKind::Referee => referees.contains(&r.id),
        PersonKind::Agent => agents.contains(&r.id),
        PersonKind::Journalist => journalists.contains(&r.id),
    };
    let tidy = |l: &mut PersonLife| {
        l.family.retain(|t| alive(&t.person));
        l.relationships.retain(|t| alive(&t.person));
        l.favourite_people.retain(|p| alive(p));
        l.disliked_people.retain(|p| alive(p));
    };
    for p in world.players.iter_mut() {
        tidy(&mut p.person.identity.life);
    }
    for s in world.staff.iter_mut() {
        tidy(&mut s.person.identity.life);
    }
    for c in world.clubs.iter_mut() {
        c.record.heritage.favoured_people.retain(|p| alive(p));
        c.record.heritage.disliked_people.retain(|p| alive(p));
    }
}

/// Changes a person's hairstyle or facial hair by hand (the player's own
/// decision, or an edit), logging it in the look history.
pub fn restyle(a: &mut Appearance, year: i32, hair_style: Option<String>, facial_hair: Option<FacialHair>) {
    if let Some(h) = hair_style.filter(|h| *h != a.hair_style) {
        a.dna.detail.look_history.push(LookChange { year, field: "hair_style".into(), from: a.hair_style.clone(), to: h.clone() });
        a.hair_style = h;
    }
    if let Some(f) = facial_hair.filter(|f| Some(*f) != a.dna.facial_hair) {
        let from = a.dna.facial_hair.map(|x| x.label()).unwrap_or("None");
        a.dna.detail.look_history.push(LookChange { year, field: "facial_hair".into(), from: from.into(), to: f.label().into() });
        a.dna.facial_hair = Some(f);
        a.dna.beard_length = matches!(f, FacialHair::Beard | FacialHair::Goatee).then_some(BeardLength::Short);
    }
}

/// Distance in kilometres between two cities, when both have coordinates.
pub fn distance_km(world: &World, a: Id, b: Id) -> Option<f64> {
    let ca = world.cities.iter().find(|c| c.id == a)?;
    let cb = world.cities.iter().find(|c| c.id == b)?;
    let (lat1, lon1, lat2, lon2) = (ca.detail.latitude?, ca.detail.longitude?, cb.detail.latitude?, cb.detail.longitude?);
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    Some(6371.0 * 2.0 * h.sqrt().asin())
}

// ---------------------------------------------------------------- checks

fn person_exists(world: &World, r: &PersonRef) -> bool {
    match r.kind {
        PersonKind::Player => world.player(r.id).is_some(),
        PersonKind::Staff => world.staff.iter().any(|s| s.id == r.id),
        PersonKind::Owner => world.owners.iter().any(|s| s.id == r.id),
        PersonKind::Referee => world.referees.iter().any(|s| s.id == r.id),
        PersonKind::Agent => world.agents.iter().any(|s| s.id == r.id),
        PersonKind::Journalist => world.journalists.iter().any(|s| s.id == r.id),
    }
}

/// Broken links in the depth data: people, clubs, cities and associations
/// that a record points at but that do not exist.
pub fn check(world: &World, problems: &mut Vec<String>) {
    let club_ok = |id: Id| world.club(id).is_some();
    let city_ok = |id: Id| world.cities.iter().any(|c| c.id == id);
    let mut ids = std::collections::HashSet::new();
    for a in &world.associations {
        if !ids.insert(a.id) {
            problems.push(format!("duplicate association id {}", a.id));
        }
        if let Some(h) = a.headquarters {
            if !city_ok(h) {
                problems.push(format!("association {} is based in a missing city", a.name));
            }
        }
    }
    for n in &world.nations {
        if let Some(c) = n.record.profile.confederation {
            if !world.associations.iter().any(|a| a.id == c) {
                problems.push(format!("nation {} belongs to a missing confederation", n.code));
            }
        }
    }
    for c in &world.clubs {
        let h = &c.record.heritage;
        for r in &h.rivalries {
            if !club_ok(r.club_id) {
                problems.push(format!("club {} has a rivalry with a missing club", c.name));
            }
        }
        for a in &h.affiliations {
            if !club_ok(a.club_id) {
                problems.push(format!("club {} is affiliated to a missing club", c.name));
            }
        }
        let o = &c.record.operations;
        for city in [o.training_ground_city, o.academy_city].into_iter().flatten() {
            if !city_ok(city) {
                problems.push(format!("club {} has a site in a missing city", c.name));
            }
        }
    }
    for s in &world.stadiums {
        for id in &s.record.venue.shared_with {
            if !club_ok(*id) {
                problems.push(format!("stadium {} is shared with a missing club", s.name));
            }
        }
    }
    for p in &world.players {
        for t in p.person.identity.life.family.iter().chain(&p.person.identity.life.relationships) {
            if !person_exists(world, &t.person) {
                problems.push(format!("player {} is related to a missing person", p.id));
            }
        }
        for id in p.person.identity.life.favourite_clubs.iter().chain(&p.person.identity.life.disliked_clubs) {
            if !club_ok(*id) {
                problems.push(format!("player {} likes or dislikes a missing club", p.id));
            }
        }
    }
}

/// Things that look wrong but do not break anything.
pub fn soft_checks(world: &World) -> Vec<(crate::editor::Table, String)> {
    use crate::editor::Table;
    let mut out = Vec::new();
    for c in &world.clubs {
        let f = &c.record.supporters.culture;
        let sum = u32::from(f.hardcore_pct)
            + u32::from(f.core_pct)
            + u32::from(f.family_pct)
            + u32::from(f.fair_weather_pct)
            + u32::from(f.corporate_pct)
            + u32::from(f.casual_pct);
        if sum != 0 && sum != 100 {
            out.push((Table::Clubs, format!("{}: supporter groups add up to {sum}%, not 100%", c.name)));
        }
        let shares: u32 = c.record.operations.shareholders.iter().map(|s| u32::from(s.pct)).sum();
        if shares > 100 {
            out.push((Table::Clubs, format!("{}: shareholders hold {shares}% between them", c.name)));
        }
    }
    for s in &world.stadiums {
        let stands: u32 = s.record.venue.stands.iter().map(|x| x.capacity).sum();
        if stands != 0 && stands != s.capacity {
            out.push((Table::Stadiums, format!("{}: stands hold {stands}, but capacity is {}", s.name, s.capacity)));
        }
        if s.record.venue.used_capacity > s.capacity {
            out.push((Table::Stadiums, format!("{}: usable capacity is above capacity", s.name)));
        }
    }
    for c in &world.cities {
        if c.detail.latitude.is_some() != c.detail.longitude.is_some() {
            out.push((Table::Cities, format!("{}: has only one of latitude and longitude", c.name)));
        }
    }
    for p in &world.players {
        if let Some(r) = p.record.plans.retire_at {
            if r < 16 {
                out.push((Table::Players, format!("player {}: plans to retire at {r}", p.id)));
            }
        }
    }
    out
}

// ---------------------------------------------------------------- display

use super::{fact, Fact};

fn pct_list(parts: &[(&str, u8)]) -> String {
    parts.iter().filter(|p| p.1 > 0).map(|(l, v)| format!("{l} {v}%")).collect::<Vec<_>>().join(", ")
}

fn person_name(world: &World, r: &PersonRef) -> String {
    match r.kind {
        PersonKind::Player => world.player(r.id).map(|p| p.person.display_name()),
        PersonKind::Staff => world.staff.iter().find(|x| x.id == r.id).map(|x| x.person.display_name()),
        PersonKind::Owner => world.owners.iter().find(|x| x.id == r.id).map(|x| x.person.display_name()),
        PersonKind::Referee => world.referees.iter().find(|x| x.id == r.id).map(|x| x.person.display_name()),
        PersonKind::Agent => world.agents.iter().find(|x| x.id == r.id).map(|x| x.person.display_name()),
        PersonKind::Journalist => world.journalists.iter().find(|x| x.id == r.id).map(|x| x.person.display_name()),
    }
    .unwrap_or_default()
}

fn club_names(world: &World, ids: &[Id]) -> String {
    ids.iter().filter_map(|id| world.club(*id)).map(|c| c.name.clone()).collect::<Vec<_>>().join(", ")
}

/// Life, finer looks and style, for anyone with a face.
pub fn person_facts(world: &World, out: &mut Vec<Fact>, person: &Person, a: &Appearance) {
    let l = &person.identity.life;
    if let Some(r) = &l.residence {
        let since = l.resident_since.map(|y| format!(" since {y}")).unwrap_or_default();
        fact(out, "Life", "Lives in", format!("{}{since}", world.nation_name(r)));
    }
    if let Some(lang) = &l.native_language {
        fact(out, "Life", "First language", lang.clone());
    }
    for t in &l.family {
        fact(out, "Life", t.relation.label(), person_name(world, &t.person));
    }
    let friends: Vec<String> = l.relationships.iter().map(|t| person_name(world, &t.person)).filter(|n| !n.is_empty()).collect();
    fact(out, "Life", "Close to", friends.join(", "));
    fact(out, "Life", "Supports", club_names(world, &l.favourite_clubs));
    fact(out, "Life", "Dislikes", club_names(world, &l.disliked_clubs));
    if l.personal_reputation > 0 {
        fact(out, "Life", "Public profile", format!("{} ({} / 100)", l.public_image.map(|x| x.label()).unwrap_or("Unknown"), l.personal_reputation));
    }
    if l.followers_k > 0 {
        let f = if l.followers_k >= 1000 { format!("{:.1}m", f64::from(l.followers_k) / 1000.0) } else { format!("{}k", l.followers_k) };
        fact(out, "Life", "Social media followers", f);
    }
    let d = &a.dna.detail;
    if !d.natural_hair_colour.is_empty() {
        let skin = [d.complexion.map(|x| x.label()), d.undertone.map(|x| x.label()), d.skin_texture.map(|x| x.label())]
            .iter()
            .flatten()
            .map(|s| s.to_lowercase())
            .collect::<Vec<_>>()
            .join(", ");
        fact(out, "Looks", "Complexion", skin);
        let mut marks = Vec::new();
        if d.freckles >= 30 {
            marks.push("freckles".to_string());
        }
        if d.moles >= 2 {
            marks.push("moles".into());
        }
        for s in &d.scars {
            marks.push(format!("scar ({})", s.place.label().to_lowercase()));
        }
        if d.wrinkles >= 40 {
            marks.push("lined face".into());
        }
        fact(out, "Looks", "Marks", marks.join(", "));
        let mut hair = vec![d.hairline.map(|x| x.label().to_lowercase()).unwrap_or_default() + " hairline"];
        if d.greying >= 15 && a.hair_colour != "Grey" {
            hair.push(format!("{}% grey", d.greying));
        }
        if d.baldness >= 30 {
            hair.push("thinning".into());
        }
        if let Some(dye) = &d.dyed_hair_colour {
            hair.push(format!("dyed {} (naturally {})", dye.to_lowercase(), d.natural_hair_colour.to_lowercase()));
        }
        if let Some(acc) = d.hair_accessory {
            hair.push(acc.label().to_lowercase());
        }
        fact(out, "Looks", "Hair detail", hair.join(", "));
        fact(
            out,
            "Looks",
            "Build",
            format!(
                "{} posture, {} gait, {} running style",
                d.posture.map(|x| x.label()).unwrap_or(""),
                d.gait.map(|x| x.label()).unwrap_or(""),
                d.run_style.map(|x| x.label()).unwrap_or("")
            )
            .to_lowercase(),
        );
        let tats: Vec<String> = d.tattoos.iter().map(|t| t.place.label().to_lowercase()).collect();
        fact(out, "Looks", "Tattoos", tats.join(", "));
        fact(out, "Looks", "Piercings", d.piercings.join(", "));
        let changes: Vec<String> = d
            .look_history
            .iter()
            .rev()
            .take(4)
            .map(|c| format!("{}: {} from {} to {}", c.year, c.field.replace('_', " "), c.from.to_lowercase(), c.to.to_lowercase()))
            .collect();
        fact(out, "Looks", "Changes", changes.join("; "));
    }
    let st = &a.dna.style;
    if let Some(c) = st.clothing {
        fact(out, "Style", "Clothes", c.label());
        fact(out, "Style", "Eyewear", st.eyewear.filter(|e| *e != Eyewear::None).map(|e| e.label()).unwrap_or(""));
        fact(out, "Style", "Jewellery", st.jewellery.filter(|e| *e != Jewellery::None).map(|e| e.label()).unwrap_or(""));
        fact(out, "Style", "Favourite colours", st.favourite_colours.join(", "));
    }
}

/// Plans and contract clauses for a player.
pub fn player_facts(_world: &World, out: &mut Vec<Fact>, p: &Player) {
    let pl = &p.record.plans;
    if let Some(n) = pl.preferred_number {
        fact(out, "Plans", "Favourite number", n.to_string());
    }
    if let Some(r) = pl.retire_at {
        fact(out, "Plans", "Expects to retire at", r.to_string());
    }
    fact(out, "Plans", "After playing", pl.after_career.map(|x| x.label()).unwrap_or(""));
    fact(out, "Plans", "Ambitions", pl.objectives.iter().map(|o| o.label()).collect::<Vec<_>>().join(", "));
    if let Some(c) = &p.contract {
        let cl = &c.terms.clauses;
        let money = crate::career::market::money;
        if cl.promotion_rise_pct > 0 {
            fact(out, "Contract", "Promotion rise", format!("{}%", cl.promotion_rise_pct));
        }
        if cl.relegation_cut_pct > 0 {
            fact(out, "Contract", "Relegation cut", format!("{}%", cl.relegation_cut_pct));
        }
        for (label, v) in [
            ("Release fee on relegation", cl.release_on_relegation),
            ("Release fee if not promoted", cl.release_non_promotion),
            ("Release fee for foreign clubs", cl.release_foreign),
            ("Release fee for higher divisions", cl.release_higher_division),
            ("Release fee for international clubs", cl.release_international),
        ] {
            if let Some(v) = v {
                fact(out, "Contract", label, money(v));
            }
        }
        if cl.club_option_years > 0 {
            fact(out, "Contract", "Club option", format!("{} more year(s)", cl.club_option_years));
        }
        if cl.player_option_years > 0 {
            fact(out, "Contract", "Player option", format!("{} more year(s)", cl.player_option_years));
        }
        if cl.image_rights_pct > 0 {
            fact(out, "Contract", "Image rights", format!("{}% to the player", cl.image_rights_pct));
        }
    }
}

/// Heritage, rivalries, operations, fan culture and ground details.
pub fn club_facts(world: &World, out: &mut Vec<Fact>, c: &Club) {
    let h = &c.record.heritage;
    let money = crate::career::market::money;
    fact(out, "Heritage", "Motto", h.motto.clone().unwrap_or_default());
    fact(out, "Heritage", "Character", h.culture.clone());
    fact(out, "Heritage", "Vision", h.vision.clone());
    fact(out, "Heritage", "Philosophy", h.philosophies.iter().map(|p| p.label()).collect::<Vec<_>>().join(", "));
    fact(out, "Heritage", "Playing identity", h.tactical_identity.map(|x| x.label()).unwrap_or(""));
    fact(out, "Heritage", "Board expects", h.board_expectation.map(|x| x.label()).unwrap_or(""));
    if h.world_reputation > 0 {
        fact(out, "Heritage", "Reputation", format!("Local {}, continental {}, world {}", h.local_reputation, h.continental_reputation, h.world_reputation));
    }
    let former: Vec<String> = h.former_names.iter().map(|(n, y)| format!("{n} (until {y})")).collect();
    fact(out, "Heritage", "Former names", former.join(", "));
    fact(out, "Heritage", "Also known as", h.aliases.join(", "));
    fact(out, "Heritage", "Legends", h.legends.join(", "));
    for a in &h.affiliations {
        if let Some(other) = world.club(a.club_id) {
            fact(out, "Heritage", a.kind.label(), other.name.clone());
        }
    }
    for r in &h.rivalries {
        if let Some(other) = world.club(r.club_id) {
            let derby = r.derby.as_ref().map(|d| format!(", {d}")).unwrap_or_default();
            fact(out, "Rivalries", &other.name, format!("Intensity {} / 100{derby}", r.intensity));
        }
    }
    let o = &c.record.operations;
    fact(out, "Operations", "Scouting reach", o.scouting_range.map(|x| x.label()).unwrap_or(""));
    if o.recruitment_network > 0 {
        fact(out, "Operations", "Recruitment network", format!("{} / 100", o.recruitment_network));
    }
    fact(out, "Operations", "Academy approach", o.academy_philosophy.map(|x| x.label()).unwrap_or(""));
    if let Some(city) = o.training_ground_city.and_then(|id| world.cities.iter().find(|x| x.id == id)) {
        fact(out, "Operations", "Training ground", format!("{}{}", city.name, if o.training_ground_owned { " (owned)" } else { " (rented)" }));
    }
    for (label, v) in [
        ("Scouting budget", o.scouting_budget),
        ("Recruitment budget", o.recruitment_budget),
        ("Medical budget", o.medical_budget),
        ("Academy budget", o.academy_budget),
    ] {
        if v > 0 {
            fact(out, "Operations", label, format!("{} a year", money(v)));
        }
    }
    let shares: Vec<String> = o.shareholders.iter().map(|s| format!("{} {}%", s.holder, s.pct)).collect();
    fact(out, "Operations", "Shareholders", shares.join(", "));
    let f = &c.record.supporters.culture;
    if f.affluence > 0 {
        fact(out, "Supporters", "Expect", f.expectation.map(|x| x.label()).unwrap_or(""));
        fact(out, "Supporters", "Confidence", format!("{} / 100", f.confidence));
        fact(
            out,
            "Supporters",
            "Mood",
            match f.sentiment {
                40.. => "Delighted",
                10..=39 => "Happy",
                -9..=9 => "Settled",
                -39..=-10 => "Restless",
                _ => "Angry",
            },
        );
        fact(
            out,
            "Supporters",
            "Make-up",
            pct_list(&[
                ("hardcore", f.hardcore_pct),
                ("core", f.core_pct),
                ("family", f.family_pct),
                ("fair-weather", f.fair_weather_pct),
                ("corporate", f.corporate_pct),
                ("casual", f.casual_pct),
            ]),
        );
        if f.season_ticket_holders > 0 {
            fact(out, "Supporters", "Season ticket holders", f.season_ticket_holders.to_string());
        }
        fact(out, "Supporters", "Groups", f.groups.join(", "));
        if h.followers_k > 0 {
            fact(out, "Supporters", "Social media followers", format!("{}k", h.followers_k));
        }
    }
    if let Some(st) = world.stadium(c.stadium_id) {
        let v = &st.record.venue;
        if v.environment > 0 {
            fact(out, "Stadium", "Roof", v.roof.map(|x| x.label()).unwrap_or(""));
            let stands: Vec<String> = v.stands.iter().map(|s| format!("{} {}", s.name, s.capacity)).collect();
            fact(out, "Stadium", "Stands", stands.join(", "));
            fact(out, "Stadium", "Pitch care", v.pitch_care.map(|x| x.label()).unwrap_or(""));
            fact(out, "Stadium", "Undersoil heating", if v.undersoil_heating { "Yes" } else { "No" });
            fact(out, "Stadium", "Atmosphere", format!("{} / 100", v.atmosphere));
            if let Some(r) = &v.rental {
                fact(out, "Stadium", "Rented from", format!("{}, {} a year until {}", r.landlord, money(r.yearly), r.until));
            }
            if v.shared_with.len() > 1 {
                fact(out, "Stadium", "Shared with", club_names(world, &v.shared_with.iter().copied().filter(|id| *id != c.id).collect::<Vec<_>>()));
            }
            if let Some(n) = &v.naming_rights {
                fact(out, "Stadium", "Naming rights", format!("{} ({} a year)", n.sponsor, money(n.yearly)));
            }
        }
    }
}
