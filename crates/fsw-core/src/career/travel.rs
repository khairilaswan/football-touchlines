//! Rough geography for getting about: where a town is, how far apart two
//! towns are, and how long the journey takes by car, train or plane.
//!
//! The main database gives every city its real coordinates. Towns in the packs
//! carry a region but no coordinates, so such a town sits near its region's
//! centre (or its nation's capital), nudged by a fixed hash of its name. That
//! is close enough for journey times: a derby is minutes away, the other end
//! of the country is hours, and a trip abroad means a flight.

use serde::{Deserialize, Serialize};

use crate::model::{City, Id, World};
use crate::rng::hash_str;

/// Somewhere in the world, by town.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Spot {
    pub town: String,
    pub region: String,
    /// Nation code ("ENG", "ITA"...).
    pub nation: String,
    /// The club whose ground this is, if any.
    #[serde(default)]
    pub club: Option<Id>,
    /// Latitude and longitude of the town, where the world knows them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coords: Option<(f64, f64)>,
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

/// Each nation's capital (latitude, longitude), for towns whose region is not in `REGIONS`.
#[rustfmt::skip]
const CAPITALS: &[(&str, f64, f64)] = &[
    ("ALG", 36.73, 3.09), // Algiers
    ("ARG", -34.6, -58.38), // Buenos Aires
    ("AUS", -35.28, 149.13), // Canberra
    ("AUT", 48.21, 16.37), // Vienna
    ("BEL", 50.85, 4.35), // Brussels
    ("BRA", -15.79, -47.88), // Brasília
    ("CAN", 45.42, -75.69), // Ottawa
    ("CHI", -33.44, -70.65), // Santiago
    ("CHN", 39.91, 116.4), // Beijing
    ("COL", 4.71, -74.07), // Bogotá
    ("CRC", 9.93, -84.08), // San José
    ("CRO", 45.81, 15.98), // Zagreb
    ("CYP", 35.17, 33.37), // Nicosia
    ("CZE", 50.09, 14.42), // Prague
    ("DEN", 55.68, 12.57), // Copenhagen
    ("ECU", -0.22, -78.51), // Quito
    ("EGY", 30.04, 31.24), // Cairo
    ("ENG", 51.51, -0.13), // London
    ("ESP", 40.42, -3.7), // Madrid
    ("FIN", 60.17, 24.94), // Helsinki
    ("FRA", 48.86, 2.35), // Paris
    ("GER", 52.52, 13.4), // Berlin
    ("GRE", 37.98, 23.73), // Athens
    ("HUN", 47.49, 19.05), // Budapest
    ("IDN", -6.18, 106.83), // Jakarta
    ("IND", 28.61, 77.21), // New Delhi
    ("IRL", 53.35, -6.26), // Dublin
    ("IRN", 35.69, 51.39), // Tehran
    ("ISL", 64.15, -21.94), // Reykjavik
    ("ITA", 41.89, 12.48), // Rome
    ("JPN", 35.68, 139.69), // Tokyo
    ("KOR", 37.56, 126.99), // Seoul
    ("KSA", 24.64, 46.72), // Riyadh
    ("MAR", 34.02, -6.84), // Rabat
    ("MAS", 3.15, 101.7), // Kuala Lumpur
    ("MEX", 19.43, -99.13), // Mexico City
    ("NED", 52.37, 4.89), // Amsterdam
    ("NGA", 9.06, 7.49), // Abuja
    ("NOR", 59.91, 10.74), // Oslo
    ("NZL", -41.29, 174.78), // Wellington
    ("PAR", -25.28, -57.63), // Asunción
    ("PER", -12.06, -77.04), // Lima
    ("POL", 52.23, 21.01), // Warsaw
    ("POR", 38.73, -9.15), // Lisbon
    ("QAT", 25.29, 51.53), // Doha
    ("ROU", 44.43, 26.1), // Bucharest
    ("RSA", -25.75, 28.19), // Pretoria
    ("SCO", 55.95, -3.19), // Edinburgh
    ("SIN", 1.29, 103.85), // Singapore
    ("SRB", 44.82, 20.46), // Belgrade
    ("SUI", 46.95, 7.45), // Bern
    ("SVK", 48.14, 17.11), // Bratislava
    ("SWE", 59.33, 18.07), // Stockholm
    ("THA", 13.75, 100.49), // Bangkok
    ("TUN", 36.81, 10.18), // Tunis
    ("TUR", 39.93, 32.85), // Ankara
    ("UAE", 24.47, 54.37), // Abu Dhabi
    ("UKR", 50.45, 30.52), // Kyiv
    ("URU", -34.91, -56.18), // Montevideo
    ("USA", 38.9, -77.02), // Washington, D.C.
    ("UZB", 41.31, 69.28), // Tashkent
    ("VIE", 21.0, 105.85), // Hanoi
];

/// No town is further than this from its region's centre (Pau, the furthest, is at 217 km).
const REGION_KM: f64 = 250.0;

/// Regions reached only by sea or air, as the packs and the main database name them.
const ISLANDS: &[&str] = &[
    "Sardegna",
    "Sicilia",
    "Sicily",
    "Islas Baleares",
    "Balearic Islands",
    "Islas Canarias",
    "Canary Islands",
    "Corse",
    "Azores",
    "Madeira",
    "Heraklion",
    "Jeju",
];
/// Small city-regions, where towns sit close to the centre.
const CITY_REGIONS: &[&str] = &["London", "Berlin", "Hamburg", "Bremen"];

/// The region of the capital, for the nations whose regions are in `REGIONS`.
fn capital_region(nation: &str) -> &'static str {
    match nation {
        "ENG" => "London",
        "ITA" => "Lazio",
        "ESP" => "Comunidad de Madrid",
        "GER" => "Berlin",
        "FRA" => "Île-de-France",
        _ => "",
    }
}

fn find(table: &[(&str, f64, f64)], name: &str) -> Option<(f64, f64)> {
    table.iter().find(|(n, _, _)| *n == name).map(|(_, a, b)| (*a, *b))
}

/// The centre of a region of England, Italy, Spain, Germany or France. South
/// Africa has a "North West" too.
fn region_centre(nation: &str, region: &str) -> Option<(f64, f64)> {
    find(REGIONS, region).filter(|_| !capital_region(nation).is_empty())
}

/// The centre of the town's region, or the capital of its nation.
fn centre(spot: &Spot) -> Option<(f64, f64)> {
    region_centre(&spot.nation, &spot.region).or_else(|| find(CAPITALS, &spot.nation))
}

/// Where a town is, if the game has the town, its region or the capital of its nation.
pub fn known(spot: &Spot) -> Option<(f64, f64)> {
    (spot.coords.is_some() || centre(spot).is_some()).then(|| point(spot))
}

/// Where a town is: its own coordinates, or its region's centre plus a fixed
/// nudge from its name.
pub fn point(spot: &Spot) -> (f64, f64) {
    if let Some(at) = spot.coords {
        return at;
    }
    let (lat, lon) = centre(spot).unwrap_or((52.0, -1.0));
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
    if d < 1.0 && a.nation == b.nation {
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

/// The coordinates of a city, unless they are missing or left at zero.
fn coords(city: &City) -> Option<(f64, f64)> {
    city.detail.latitude.zip(city.detail.longitude).filter(|at| *at != (0.0, 0.0))
}

/// A club's home town.
pub fn club_spot(world: &World, club: Id) -> Spot {
    match world.club(club) {
        Some(c) => {
            let nation = if c.nation.is_empty() { "ENG".to_string() } else { c.nation.clone() };
            // The main database puts a few cities beside the wrong town: Verona next to Rome, Birkenhead in London.
            let fits = |at: &(f64, f64)| region_centre(&nation, &c.region).is_none_or(|centre| haversine(centre, *at) < REGION_KM);
            let coords = c.record.city_id.and_then(|id| world.city(id)).and_then(coords).filter(fits);
            Spot { town: c.town.clone(), region: c.region.clone(), nation, club: Some(club), coords }
        }
        None => Spot { town: String::new(), region: "London".into(), nation: "ENG".into(), club: None, coords: None },
    }
}

/// The national stadium of a nation (cup finals and other neutral games).
pub fn national_spot(world: &World, nation: &str) -> Spot {
    let region = capital_region(nation);
    let town = world.national_stadium(nation);
    let host = world.nations.iter().find(|n| n.code == nation).map_or("", |n| n.record.profile.national_stadium_city.as_str());
    let coords = world.cities.iter().find(|c| c.nation == nation && c.name == host).and_then(coords);
    Spot { town, region: region.to_string(), nation: nation.to_string(), club: None, coords }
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
        Spot { town: town.into(), region: region.into(), nation: nation.into(), club: None, coords: None }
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

    #[test]
    fn real_coordinates_decide_the_distance() {
        let at = |town: &str, region: &str, lat, lon| Spot { coords: Some((lat, lon)), ..spot(town, region, "ENG") };
        let london = at("London", "London", 51.50722, -0.1275);
        let walton = journey(&london, &at("Walton-on-Thames", "South East", 51.3868, -0.4133));
        let southampton = journey(&london, &at("Southampton", "South East", 50.9025, -1.40417));
        let merthyr = journey(&london, &at("Merthyr Tydfil", "Wales", 51.743, -3.378));
        assert_eq!([walton.km, southampton.km, merthyr.km], [24, 111, 226]);
        assert_eq!([walton.mode, southampton.mode, merthyr.mode], [Mode::Car, Mode::Car, Mode::Train]);
        assert!(walton.minutes < southampton.minutes && southampton.minutes < merthyr.minutes, "{walton:?} {southampton:?} {merthyr:?}");
    }

    #[test]
    fn a_trip_abroad_is_never_across_town() {
        let london = spot("London", "London", "ENG");
        for (nation, ..) in CAPITALS.iter().filter(|(n, ..)| *n != "ENG") {
            // Some of these names land within a kilometre of each other.
            for n in 0..200 {
                let j = journey(&london, &spot(&format!("Town {n}"), "", nation));
                assert!(j.mode == Mode::Plane && j.minutes >= 170, "{nation}: {j:?}");
            }
        }
        let (cairo, amsterdam) = (journey(&london, &spot("Cairo", "", "EGY")), journey(&london, &spot("Amsterdam", "", "NED")));
        assert!((3400..3600).contains(&cairo.km) && (300..420).contains(&amsterdam.km), "{cairo:?} {amsterdam:?}");
        // Two towns at one point, on each side of a border.
        let here = Spot { coords: Some((43.65, -79.38)), ..spot("Toronto", "", "CAN") };
        assert_eq!(journey(&here, &Spot { nation: "USA".into(), ..here.clone() }).mode, Mode::Plane);
    }

    #[test]
    fn a_club_takes_the_coordinates_of_its_city() {
        let mut world = crate::worldgen::generate(&crate::Pack::standard(), 3);
        let club = world.clubs[0].id;
        assert_eq!(club_spot(&world, club).coords, None, "the packs have no coordinates");
        let city = world.clubs[0].record.city_id.unwrap();
        let place = |world: &mut World, lat, lon| {
            let detail = &mut world.cities.iter_mut().find(|c| c.id == city).unwrap().detail;
            (detail.latitude, detail.longitude) = (Some(lat), Some(lon));
        };
        (world.clubs[0].region, world.clubs[0].nation) = ("South East".into(), "ENG".into());
        place(&mut world, 50.9025, -1.40417);
        let spot = club_spot(&world, club);
        assert_eq!((point(&spot), known(&spot)), ((50.9025, -1.40417), Some((50.9025, -1.40417))));
        place(&mut world, 0.0, 0.0);
        assert_eq!(club_spot(&world, club).coords, None);
        // Coordinates far outside the club's region are a mistake in the database, not its town.
        world.clubs[0].region = "North West".into();
        place(&mut world, 51.47773, -0.11997);
        assert_eq!(club_spot(&world, club).coords, None);
        // South Africa has a region of the same name.
        world.clubs[0].nation = "RSA".into();
        place(&mut world, -25.58, 27.14);
        assert_eq!(club_spot(&world, club).coords, Some((-25.58, 27.14)));
        // A place saved before towns had coordinates still loads.
        let old: Spot = serde_json::from_str(r#"{"town":"Leeds","region":"Yorkshire and the Humber","nation":"ENG"}"#).unwrap();
        assert_eq!(old.coords, None);
    }
}
