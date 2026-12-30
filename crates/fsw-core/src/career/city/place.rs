//! Which city a club plays in, and what kind of place it is.
//!
//! A city belongs to a place, not to a club: all of London's clubs share one
//! London. Packs fill in people, money, weather and the cost of living.
//! Generated worlds leave those empty, so a town there is sized by its clubs.

use std::collections::HashMap;

use serde::Serialize;

use crate::date::Date;
use crate::model::{City, Climate, Club, Id, World};
use crate::rng::hash_str;

use super::Venue;

/// How a city is built and what its places are called.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    British,
    Nordic,
    Continental,
    Mediterranean,
    Latin,
    Desert,
    Tropical,
    Modern,
}

fn style(nation: &str, climate: Option<Climate>) -> Style {
    match nation {
        "ENG" | "SCO" | "WAL" | "NIR" | "IRL" => Style::British,
        "SWE" | "NOR" | "DEN" | "FIN" | "ISL" => Style::Nordic,
        "GER" | "AUT" | "SUI" | "NED" | "BEL" | "LUX" | "FRA" | "POL" | "CZE" | "SVK" | "HUN" | "UKR" | "ROU" | "SRB" | "UZB" => Style::Continental,
        "ESP" | "ITA" | "POR" | "GRE" | "CRO" | "TUR" | "CYP" | "TUN" | "ALG" | "MAR" => Style::Mediterranean,
        "MEX" | "CRC" | "COL" | "ECU" | "PER" | "PAR" | "URU" | "ARG" | "CHI" | "BRA" => Style::Latin,
        "KSA" | "QAT" | "UAE" | "IRN" | "EGY" => Style::Desert,
        "THA" | "VIE" | "IDN" | "MAS" | "IND" | "NGA" => Style::Tropical,
        "USA" | "CAN" | "AUS" | "NZL" | "JPN" | "KOR" | "CHN" | "RSA" | "SIN" => Style::Modern,
        _ => match climate {
            Some(Climate::Arid) => Style::Desert,
            Some(Climate::Tropical) => Style::Tropical,
            Some(Climate::Mediterranean) => Style::Mediterranean,
            _ => Style::Continental,
        },
    }
}

/// Where fans meet over coffee and tea instead of beer.
fn dry(nation: &str) -> bool {
    matches!(nation, "KSA" | "QAT" | "UAE" | "IRN" | "EGY" | "TUN" | "ALG" | "MAR" | "IDN" | "MAS")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Town {
    /// The same for every club of the city, and stable across saves.
    pub key: String,
    pub name: String,
    pub nation: String,
    pub region: String,
    pub style: Style,
    pub climate: Option<Climate>,
    /// Fans meet in a café instead of a pub.
    pub dry: bool,
    pub population_k: u32,
    /// 0 (a small town) to 100 (one of the largest cities).
    pub size: u8,
    /// 1 to 100; 50 or so when the pack does not say.
    pub economy: u8,
    pub cost: u8,
}

/// Cost of living in a middling city, where prices are as listed.
const USUAL_COST: f64 = 60.0;

impl Town {
    pub fn seed(&self) -> u32 {
        (hash_str(&format!("city-v1/{}", self.key)) >> 16) as u32
    }

    /// "small town", "city"...
    pub fn word(&self) -> &'static str {
        match self.population_k {
            0..=59 => "small town",
            60..=199 => "town",
            200..=1499 => "city",
            _ => "big city",
        }
    }

    /// The price of a meal, a room or a round here.
    pub fn price(&self, usual: i64) -> i64 {
        tidy(usual as f64 * f64::from(self.cost) / USUAL_COST)
    }

    /// The price of a home: dear cities are much dearer for homes than for meals.
    pub fn home_price(&self, usual: i64) -> i64 {
        tidy(usual as f64 * (f64::from(self.cost) / USUAL_COST).powf(2.2))
    }

    /// How many places of this kind football people go to. The map shows one sign for all of them.
    pub fn houses(&self, venue: Venue) -> u8 {
        match venue {
            Venue::Restaurant | Venue::Hotel | Venue::Pub => 1 + self.size / 25,
            Venue::GolfClub => 1 + self.size / 34,
            _ => 1,
        }
    }

    /// An invented name for one of the restaurants, hotels and so on. Another evening out is at another one.
    pub fn venue_name(&self, venue: Venue, date: Date, house: u8) -> &'static str {
        let south = matches!(self.style, Style::Mediterranean | Style::Latin);
        // The length of a list is never a multiple of three, so that no name comes back on the next day.
        let names: &[&'static str] = match venue {
            Venue::Restaurant if south => &[
                "La Mesa Larga",
                "Casa Ondina",
                "The Olive Yard",
                "Il Cortile Verde",
                "Bodega Nueve",
                "Taverna Lumera",
                "La Pergola Azul",
                "Casa Brisel",
                "El Horno Viejo",
                "Osteria Calvena",
            ],
            Venue::Restaurant => &[
                "The Copper Table",
                "Mallow & Thyme",
                "The Long Pantry",
                "Salt Lane Kitchen",
                "The Quiet Fork",
                "Ember & Oat",
                "The Blue Larder",
                "Fennel Row",
                "The Tin Lantern",
                "Harbour & Hearth",
            ],
            Venue::Hotel if south => &["Hotel Belsano", "Hotel Miradorra", "Palazzo Corvelle", "Hotel Las Almenas", "Hotel Rivamonte"],
            Venue::Hotel => &["Hotel Alderwick", "The Larkspur", "The Merivane", "Carrow House Hotel", "Hotel Osterlane", "The Fenwright", "Hotel Beaumere"],
            Venue::EstateAgent => &["Latch & Lane", "Doorstep Homes", "Chimney & Key", "Threshold Property", "Bay Window Homes"],
            Venue::CarDealer => &["Third Gear Motors", "Kerbside Cars", "Halfshaft Motor Co.", "Ringway Autos", "Long Bonnet Cars"],
            Venue::Pub if self.dry => &["The Touchline Café", "The Full-Time Café", "Café Corner Flag", "The Turnstile Café", "Café Extra Time"],
            Venue::Pub if self.style == Style::British => {
                &["The Offside Arms", "The Old Turnstile", "The Corner Flag", "The Crossbar Inn", "The Lucky Scarf", "The Late Winner", "The Twelfth Man"]
            }
            Venue::Pub => &["The Corner Flag Bar", "Bar Turnstile", "The Crossbar", "Bar Last Minute", "The Twelfth Seat", "Bar Golden Goal", "The Away End"],
            Venue::Hospital if south => &["Hospital Belsano", "Hospital Rio Alveda", "Hospital Vista Morena", "Hospital Monteluz"],
            Venue::Hospital => &["Larkmoor Hospital", "Wrenfield General", "The Hollin Hospital", "Amberlea Hospital", "Tarnbrook General"],
            Venue::GolfClub if south => &["Golf Las Almenas", "Golf Valdorena", "Club de Golf Miradorra", "Golf Pinar Alto"],
            Venue::GolfClub => &["Heathmoor Golf Club", "Larch Hollow Golf Club", "Fernbank Golf Club", "Old Quarry Golf Club", "Saltmere Links"],
        };
        let first = (hash_str(&format!("{}/{venue:?}", self.key)) >> 8) as usize % names.len();
        // People go back to the same hospital.
        let day = if venue == Venue::Hospital { 0 } else { date.to_days().rem_euclid(1_000_000) as usize };
        names[(first + day * 3 + usize::from(house)) % names.len()]
    }
}

/// Round to a price that somebody would write on a sign.
fn tidy(v: f64) -> i64 {
    let step = match v as i64 {
        0..=99 => 5.0,
        100..=999 => 10.0,
        1000..=9_999 => 100.0,
        10_000..=99_999 => 500.0,
        100_000..=999_999 => 5_000.0,
        _ => 50_000.0,
    };
    ((v / step).round() * step).max(step) as i64
}

/// Some packs give a nation code, a number or a leftover word as the town.
fn proper(name: &str, nation: &str) -> bool {
    name.chars().any(char::is_alphabetic) && !name.eq_ignore_ascii_case(nation) && !name.eq_ignore_ascii_case("details")
}

/// "Buriram United" plays in Buriram, as far as anyone can tell.
fn town_in(club: &str) -> String {
    const NOT_A_TOWN: [&str; 24] = [
        "fc",
        "afc",
        "sc",
        "cf",
        "ac",
        "fk",
        "sk",
        "cd",
        "ca",
        "cs",
        "csm",
        "as",
        "if",
        "bk",
        "sv",
        "club",
        "football",
        "united",
        "city",
        "town",
        "rovers",
        "wanderers",
        "athletic",
        "sporting",
    ];
    let words: Vec<&str> = club.split_whitespace().filter(|w| !NOT_A_TOWN.contains(&w.trim_matches('.').to_lowercase().as_str())).collect();
    if words.is_empty() {
        club.to_string()
    } else {
        words.join(" ")
    }
}

fn city_of<'a>(world: &'a World, club: &Club) -> Option<&'a City> {
    world.city(club.record.city_id?)
}

/// Nation and name of a club's city.
fn address(city: Option<&City>, club: &Club) -> (String, String) {
    let nation = city.map(|c| c.nation.as_str()).filter(|n| !n.is_empty()).unwrap_or(&club.nation);
    let nation = if nation.is_empty() { "ENG" } else { nation };
    let name =
        city.map(|c| c.name.trim()).into_iter().chain([club.town.trim()]).find(|n| proper(n, nation)).map_or_else(|| town_in(&club.name), str::to_string);
    (nation.to_string(), name)
}

fn key((nation, name): &(String, String)) -> String {
    format!("{nation}/{}", name.to_lowercase())
}

/// Every first team, with the key and the name of its city. One pass, so a page can ask for all of them.
pub(super) fn addresses(world: &World) -> impl Iterator<Item = (&Club, String, String)> {
    let cities: HashMap<Id, &City> = world.cities.iter().map(|c| (c.id, c)).collect();
    world.clubs.iter().filter(|c| !c.is_reserve_team()).map(move |c| {
        let at = address(c.record.city_id.and_then(|id| cities.get(&id).copied()), c);
        (c, key(&at), at.1)
    })
}

/// The first teams that play in the city with this key, best first.
pub(super) fn clubs_in<'a>(world: &'a World, town: &str) -> Vec<&'a Club> {
    let mut all: Vec<&Club> = addresses(world).filter(|(_, k, _)| k == town).map(|(c, _, _)| c).collect();
    all.sort_by_key(|c| (c.tier, std::cmp::Reverse(c.reputation), c.id));
    all
}

/// The city that a club calls home.
pub fn of_club(world: &World, club: Id) -> Option<Town> {
    let club = world.club(club)?;
    let city = city_of(world, club);
    let at = address(city, club);
    let key = key(&at);
    let (nation, name) = at;
    let detail = city.map(|c| &c.detail);
    let climate = detail.and_then(|d| d.climate);
    let known = |v: Option<u8>| v.filter(|v| *v > 0);
    let mut town = Town {
        key,
        style: style(&nation, climate),
        dry: dry(&nation),
        name,
        nation,
        region: club.region.clone(),
        climate,
        population_k: 0,
        size: 0,
        economy: known(detail.map(|d| d.economy)).unwrap_or(50),
        cost: known(detail.map(|d| d.cost_of_living)).unwrap_or(USUAL_COST as u8),
    };
    town.population_k = city.and_then(|c| c.population_k).filter(|p| *p > 0).unwrap_or_else(|| {
        let best = clubs_in(world, &town.key).first().map_or(club.tier, |c| c.tier);
        [450, 240, 140, 80, 45][usize::from(best.clamp(1, 5)) - 1]
    });
    let (small, large) = (15f64.ln(), 9_000f64.ln());
    town.size = (((f64::from(town.population_k.max(1)).ln() - small) / (large - small)) * 100.0).clamp(0.0, 100.0) as u8;
    Some(town)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junk_towns_fall_back_to_the_club() {
        assert!(!proper("THA", "THA"));
        assert!(!proper("details", "ROU"));
        assert!(!proper("4630", "NOR"));
        assert!(!proper("", "ENG"));
        for real in ["Pau", "Oss", "Van", "al-Ula", "6th of October City"] {
            assert!(proper(real, "FRA"), "{real}");
        }
        assert_eq!(town_in("Buriram United"), "Buriram");
        assert_eq!(town_in("FC United"), "FC United");
    }

    #[test]
    fn another_evening_is_at_another_place() {
        let world = crate::generate(&crate::Pack::england(), 7);
        let mut town = of_club(&world, world.clubs[0].id).unwrap();
        town.size = 100;
        let today = Date::new(2026, 9, 1);
        for style in [Style::British, Style::Nordic, Style::Latin] {
            town.style = style;
            for venue in [Venue::Restaurant, Venue::Hotel, Venue::Pub] {
                let names = |d: i64| (0..town.houses(venue)).map(|h| town.venue_name(venue, today.add_days(d), h)).collect::<Vec<_>>();
                for d in 0..30 {
                    let (one, next) = (names(d), names(d + 1));
                    assert!(one[0] != one[1] && one[1] != one[2] && one[0] != one[2], "{one:?}");
                    assert_ne!(one[0], next[0], "{venue:?}");
                }
            }
        }
        assert_eq!(town.venue_name(Venue::Hospital, today, 0), town.venue_name(Venue::Hospital, today.add_days(9), 0));
    }

    #[test]
    fn signs_carry_round_prices() {
        assert_eq!(tidy(32.4), 30);
        assert_eq!(tidy(1.0), 5);
        assert_eq!(tidy(1_234.0), 1_200);
        assert_eq!(tidy(424_600.0), 425_000);
    }
}
