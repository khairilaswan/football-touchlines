//! Rough geography for getting about: where a town is, how far apart two
//! towns are, and how long the journey takes by car, train or plane.
//!
//! Towns in the packs carry a region but no coordinates, so a town sits near
//! its region's centre, nudged by a fixed hash of its name. That is close
//! enough for journey times: a derby is minutes away, the other end of the
//! country is hours, and a trip abroad means a flight.

use serde::{Deserialize, Serialize};

use crate::model::{Id, World};
use crate::rng::hash_str;

/// Somewhere in the world, by town.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Spot {
    pub town: String,
    pub region: String,
    /// Nation code ("ENG", "ITA"...).
    pub nation: String,
    /// The club whose ground this is, if any.
    #[serde(default)]
    pub club: Option<Id>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Across town.
    Local,
    Car,
    Train,
    Plane,
}

impl Mode {
    pub fn word(self) -> &'static str {
        match self {
            Mode::Local => "across town",
            Mode::Car => "by car",
            Mode::Train => "by train",
            Mode::Plane => "by plane",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Journey {
    pub km: u32,
    /// Door to door, in minutes.
    pub minutes: u16,
    pub mode: Mode,
}

/// Region centres (latitude, longitude).
const REGIONS: &[(&str, f64, f64)] = &[
    // England
    ("East Midlands", 52.95, -1.0),
    ("East of England", 52.2, 0.6),
    ("London", 51.51, -0.12),
    ("North East", 54.9, -1.6),
    ("North West", 53.6, -2.6),
    ("South East", 51.3, -0.6),
    ("South West", 50.9, -3.3),
    ("West Midlands", 52.5, -2.1),
    ("Yorkshire and the Humber", 53.8, -1.3),
    // Italy
    ("Abruzzo", 42.3, 13.9),
    ("Basilicata", 40.6, 16.0),
    ("Calabria", 38.9, 16.4),
    ("Campania", 40.9, 14.6),
    ("Emilia-Romagna", 44.5, 11.2),
    ("Friuli-Venezia Giulia", 46.0, 13.2),
    ("Lazio", 41.9, 12.7),
    ("Liguria", 44.3, 8.8),
    ("Lombardia", 45.6, 9.6),
    ("Marche", 43.4, 13.2),
    ("Molise", 41.6, 14.5),
    ("Piemonte", 45.1, 7.8),
    ("Puglia", 41.0, 16.7),
    ("Sardegna", 40.0, 9.0),
    ("Sicilia", 37.6, 14.1),
    ("Toscana", 43.5, 11.1),
    ("Trentino-Alto Adige", 46.4, 11.3),
    ("Umbria", 42.9, 12.5),
    ("Valle d'Aosta", 45.7, 7.3),
    ("Veneto", 45.5, 12.0),
    // Spain
    ("Andalucía", 37.4, -4.6),
    ("Aragón", 41.5, -0.9),
    ("Asturias", 43.3, -5.9),
    ("Cantabria", 43.3, -4.0),
    ("Castilla y León", 41.7, -4.7),
    ("Castilla-La Mancha", 39.5, -3.0),
    ("Cataluña", 41.6, 2.0),
    ("Comunidad Valenciana", 39.4, -0.5),
    ("Comunidad de Madrid", 40.4, -3.7),
    ("Extremadura", 39.2, -6.2),
    ("Galicia", 42.7, -8.2),
    ("Islas Baleares", 39.6, 2.9),
    ("Islas Canarias", 28.3, -15.6),
    ("La Rioja", 42.3, -2.5),
    ("Navarra", 42.7, -1.6),
    ("País Vasco", 43.1, -2.6),
    ("Región de Murcia", 38.0, -1.4),
    // Germany
    ("Baden-Württemberg", 48.6, 9.0),
    ("Bayern", 48.9, 11.5),
    ("Berlin", 52.52, 13.4),
    ("Brandenburg", 52.4, 13.0),
    ("Bremen", 53.08, 8.8),
    ("Hamburg", 53.55, 10.0),
    ("Hessen", 50.6, 8.9),
    ("Mecklenburg-Vorpommern", 53.8, 12.4),
    ("Niedersachsen", 52.6, 9.5),
    ("Nordrhein-Westfalen", 51.4, 7.3),
    ("Rheinland-Pfalz", 49.9, 7.4),
    ("Saarland", 49.4, 6.9),
    ("Sachsen", 51.0, 13.3),
    ("Sachsen-Anhalt", 51.9, 11.7),
    ("Schleswig-Holstein", 54.2, 9.8),
    ("Thüringen", 50.9, 11.0),
    // France
    ("Auvergne-Rhône-Alpes", 45.6, 4.6),
    ("Bourgogne-Franche-Comté", 47.2, 5.0),
    ("Bretagne", 48.1, -2.8),
    ("Centre-Val de Loire", 47.5, 1.7),
    ("Corse", 42.1, 9.1),
    ("Grand Est", 48.7, 5.9),
    ("Hauts-de-France", 50.3, 2.8),
    ("Normandie", 49.1, 0.1),
    ("Nouvelle-Aquitaine", 45.2, 0.2),
    ("Occitanie", 43.7, 2.1),
    ("Pays de la Loire", 47.4, -0.8),
    ("Provence-Alpes-Côte d'Azur", 43.9, 6.1),
    ("Île-de-France", 48.85, 2.35),
];

/// Regions reached only by sea or air.
const ISLANDS: &[&str] = &["Sardegna", "Sicilia", "Islas Baleares", "Islas Canarias", "Corse"];
/// Small city-regions, where towns sit close to the centre.
const CITY_REGIONS: &[&str] = &["London", "Berlin", "Hamburg", "Bremen"];

/// The region of each nation's national stadium (cup finals).
fn capital_region(nation: &str) -> &'static str {
    match nation {
        "ITA" => "Lazio",
        "ESP" => "Comunidad de Madrid",
        "GER" => "Berlin",
        "FRA" => "Île-de-France",
        _ => "London",
    }
}

fn region_centre(region: &str) -> Option<(f64, f64)> {
    REGIONS.iter().find(|(r, _, _)| *r == region).map(|(_, a, b)| (*a, *b))
}

/// Where a town is, if the game has its region or the capital of its nation.
pub fn known(spot: &Spot) -> Option<(f64, f64)> {
    let mapped = region_centre(&spot.region).is_some() || matches!(spot.nation.as_str(), "ENG" | "ITA" | "ESP" | "GER" | "FRA");
    mapped.then(|| point(spot))
}

/// Where a town is: its region's centre plus a fixed nudge from its name.
pub fn point(spot: &Spot) -> (f64, f64) {
    let (lat, lon) = region_centre(&spot.region).or_else(|| region_centre(capital_region(&spot.nation))).unwrap_or((52.0, -1.0));
    let h = hash_str(&spot.town);
    let radius = if CITY_REGIONS.contains(&spot.region.as_str()) { 10.0 } else { 45.0 };
    let angle = (h % 3600) as f64 / 3600.0 * std::f64::consts::TAU;
    let dist = ((h >> 16) % 1000) as f64 / 1000.0 * radius;
    let dlat = dist * angle.sin() / 111.0;
    let dlon = dist * angle.cos() / (111.0 * lat.to_radians().cos().max(0.2));
    (lat + dlat, lon + dlon)
}

fn haversine(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la1, lo1, la2, lo2) = (a.0.to_radians(), a.1.to_radians(), b.0.to_radians(), b.1.to_radians());
    let h = ((la2 - la1) / 2.0).sin().powi(2) + la1.cos() * la2.cos() * ((lo2 - lo1) / 2.0).sin().powi(2);
    6371.0 * 2.0 * h.sqrt().asin()
}

/// How far apart two places are, in km.
pub fn km(a: &Spot, b: &Spot) -> f64 {
    if a.town == b.town && a.nation == b.nation {
        return 0.0;
    }
    haversine(point(a), point(b))
}

/// How long it takes to get from `a` to `b`, door to door. Roads wind, so
/// road and rail distances are a third longer than the straight line.
pub fn journey(a: &Spot, b: &Spot) -> Journey {
    let d = km(a, b);
    if d < 1.0 {
        return Journey { km: 0, minutes: 20, mode: Mode::Local };
    }
    let island = (ISLANDS.contains(&a.region.as_str()) || ISLANDS.contains(&b.region.as_str())) && a.region != b.region;
    let (mode, minutes) = if a.nation != b.nation || island || d > 650.0 {
        // To the airport, check in, fly, and on to the town.
        (Mode::Plane, 170.0 + d / 750.0 * 60.0)
    } else if d > 220.0 {
        (Mode::Train, 40.0 + d * 1.3 / 140.0 * 60.0)
    } else {
        (Mode::Car, 15.0 + d * 1.3 / 70.0 * 60.0)
    };
    let minutes = (minutes / 5.0).round() * 5.0;
    Journey { km: d.round() as u32, minutes: minutes.clamp(10.0, 1200.0) as u16, mode }
}

/// A club's home town.
pub fn club_spot(world: &World, club: Id) -> Spot {
    match world.club(club) {
        Some(c) => {
            let nation = if c.nation.is_empty() { "ENG".to_string() } else { c.nation.clone() };
            Spot { town: c.town.clone(), region: c.region.clone(), nation, club: Some(club) }
        }
        None => Spot { town: String::new(), region: "London".into(), nation: "ENG".into(), club: None },
    }
}

/// The national stadium of a nation (cup finals and other neutral games).
pub fn national_spot(world: &World, nation: &str) -> Spot {
    let region = capital_region(nation);
    let town = world.national_stadium(nation);
    Spot { town, region: region.to_string(), nation: nation.to_string(), club: None }
}

/// "2h 05m", "40 min".
pub fn duration(minutes: u16) -> String {
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{}h {:02}m", minutes / 60, minutes % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(town: &str, region: &str, nation: &str) -> Spot {
        Spot { town: town.into(), region: region.into(), nation: nation.into(), club: None }
    }

    #[test]
    fn journeys_grow_with_distance() {
        let london = spot("Bromley", "London", "ENG");
        let same = journey(&london, &spot("Bromley", "London", "ENG"));
        assert_eq!(same.mode, Mode::Local);
        let near = journey(&london, &spot("Croydon", "London", "ENG"));
        let mid = journey(&london, &spot("Coventry", "West Midlands", "ENG"));
        let far = journey(&london, &spot("Sunderland", "North East", "ENG"));
        let abroad = journey(&london, &spot("Milano", "Lombardia", "ITA"));
        assert!(near.minutes < mid.minutes && mid.minutes < far.minutes, "{near:?} {mid:?} {far:?}");
        assert_eq!(near.mode, Mode::Car);
        assert_eq!(far.mode, Mode::Train);
        assert_eq!(abroad.mode, Mode::Plane);
        assert!(abroad.minutes > mid.minutes, "{abroad:?}");
        // A rough sanity check: London to the North East is a few hours.
        assert!((180..=330).contains(&far.minutes), "{far:?}");
    }
}
