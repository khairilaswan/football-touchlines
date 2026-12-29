//! The club's city as somewhere to go: a restaurant, a hotel, an estate
//! agent, a car dealer, the fans' pub, a hospital and a golf club. Grounds
//! and homes are not part of it: they have pages of their own (see `home`).
//!
//! What every place keeps to:
//! - It changes a person, a decision or a story. Nothing here makes a team
//!   play better.
//! - Time is the main price. The money is the player's own (see `wallet`).
//! - The same treat wears off when it is repeated.
//! - None of it is ever needed: a career runs the same without a visit.
//!
//! People from other clubs go out as well (see `around`), and other towns are
//! open to a visitor. A city can be looked at from anywhere, but errands need
//! the player in town. Only seats with a day clock have one.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::agenda::{self, Place};
use super::extra::medical;
use super::travel::{self, Mode, Spot};
use super::{kickfeed, market, news, supporters, wallet, Career};
use crate::date::Date;
use crate::model::{Climate, Club, Id, SquadRole, StaffRole, World};
use crate::rng::hash_str;
use crate::talk::{self, chat, relations, whereabouts, Who};

pub mod around;
pub mod home;
mod place;
pub use place::{of_club, Style, Town};

crate::knobs! {
    KNOBS in "city", group "life", section "The city";
    /// Days over which a meal, a drink or a round stops counting as a recent one.
    pub TREAT_MEMORY: f32 = 28.0 => [1, 120];
    /// Minutes the player's own car saves on a trip across town.
    pub CAR_SAVES: u16 = 5 => [0, 15];
    /// Fan mood from a round of drinks, before it wears off.
    pub ROUND_FANS: f32 = 3.0 => [0, 12];
    /// Fan mood when the player buys a first home in the club's city, and the drop when it is sold.
    pub ROOTS_FANS: i32 = 4 => [0, 15];
    /// Fan mood lost when a showy car appears in bad times.
    pub SHOWY_FANS: i32 = 4 => [0, 15];
    /// Days after joining in which a player can still be helped to settle.
    pub SETTLING_DAYS: i64 = 90 => [14, 365];
    /// Fan mood from a visit to the children's ward, before it wears off.
    pub WARD_FANS: f32 = 2.0 => [0, 12];
    /// Trust from nine holes together, before it wears off.
    pub GOLF_TRUST: f32 = 6.0 => [0, 20];
    /// People from other clubs who go out in a town every week, at most.
    pub REGULARS: f32 = 40.0 => [0, 120];
    /// Trust from which somebody at another club is a friend.
    pub FRIEND: i8 = 25 => [5, 80];
}

/// Days a visit is remembered.
const KEEP_DAYS: i64 = 120;
/// One lease.
const LEASE_DAYS: i64 = 182;
/// Fans at or below this mood want results, not drinks.
const FANS_ANGRY: i8 = -40;
/// An injury of at least so many days is a matter for the hospital.
const BAD_INJURY: u16 = 21;
/// Days between two rounds of golf with the owner.
const OWNER_GOLF: i64 = 14;
/// Days in which a player thinks about a hint before you can give another.
const HINT_AGAIN: i64 = 14;
/// People from other clubs who trust the player less than this will not sit down with them.
const COLD: i8 = -15;
/// A board with less confidence than this may soon look for a new manager.
const BOARD_DOUBTS: f32 = 30.0;

// ------------------------------------------------------------ places

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Venue {
    Restaurant,
    Hotel,
    EstateAgent,
    CarDealer,
    Pub,
    Hospital,
    GolfClub,
}

impl Venue {
    pub const ALL: [Venue; 7] = [Venue::Restaurant, Venue::Hotel, Venue::EstateAgent, Venue::CarDealer, Venue::Pub, Venue::Hospital, Venue::GolfClub];

    /// Opening and closing time, in minutes after midnight.
    pub fn hours(self) -> (u16, u16) {
        match self {
            Venue::Restaurant => (8 * 60, 22 * 60 + 30),
            Venue::Hotel => (0, 24 * 60),
            Venue::EstateAgent | Venue::CarDealer => (9 * 60, 18 * 60),
            Venue::Pub => (12 * 60, 23 * 60),
            Venue::Hospital => (10 * 60, 20 * 60),
            Venue::GolfClub => (8 * 60, 18 * 60),
        }
    }

    fn title(self, dry: bool) -> &'static str {
        match self {
            Venue::Restaurant => "Restaurant",
            Venue::Hotel => "Hotel",
            Venue::EstateAgent => "Estate agent",
            Venue::CarDealer => "Car dealer",
            Venue::Pub if dry => "Fans' café",
            Venue::Pub => "Fans' pub",
            Venue::Hospital => "Hospital",
            Venue::GolfClub => "Golf club",
        }
    }

    fn blurb(self) -> &'static str {
        match self {
            Venue::Restaurant => "Sit down with someone away from the club. People talk more easily over a meal.",
            Venue::Hotel => "Look after a new signing's family, or talk to an agent where nobody is watching.",
            Venue::EstateAgent => "Find a home for yourself, or help a new signing find one.",
            Venue::CarDealer => "Your own car makes every trip across town quicker. People notice what you drive.",
            Venue::Pub => "Hear what the fans really think, without anyone from the club tidying it up.",
            Venue::Hospital => "Players with a bad injury come here for scans. The children's ward likes visitors from the club.",
            Venue::GolfClub => "Two hours with nobody else around. Managers and directors of other clubs talk in the clubhouse.",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Table {
    Coffee,
    Dinner,
    FineDining,
}

impl Table {
    const ALL: [Table; 3] = [Table::Coffee, Table::Dinner, Table::FineDining];

    fn title(self) -> &'static str {
        match self {
            Table::Coffee => "Coffee",
            Table::Dinner => "A proper meal",
            Table::FineDining => "The chef's table",
        }
    }

    /// Price for two, minutes, trust and mood.
    fn terms(self) -> (i64, u16, f32, f32) {
        match self {
            Table::Coffee => (20, 45, 2.0, 2.0),
            Table::Dinner => (90, 75, 3.0, 3.0),
            Table::FineDining => (340, 120, 5.0, 4.0),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HomeKind {
    CityFlat,
    Terrace,
    Detached,
    Villa,
}

impl HomeKind {
    pub const ALL: [HomeKind; 4] = [HomeKind::CityFlat, HomeKind::Terrace, HomeKind::Detached, HomeKind::Villa];

    pub fn title(self) -> &'static str {
        match self {
            HomeKind::CityFlat => "City flat",
            HomeKind::Terrace => "House near the ground",
            HomeKind::Detached => "Detached house",
            HomeKind::Villa => "Villa with a garden",
        }
    }

    fn price(self) -> i64 {
        match self {
            HomeKind::CityFlat => 220_000,
            HomeKind::Terrace => 180_000,
            HomeKind::Detached => 520_000,
            HomeKind::Villa => 1_600_000,
        }
    }

    /// Minutes to town, to the ground and to the training ground. The flat
    /// the club arranges is 20, 30 and 30 away.
    fn commute(self) -> [u16; 3] {
        match self {
            HomeKind::CityFlat => [5, 20, 25],
            HomeKind::Terrace => [15, 10, 25],
            HomeKind::Detached => [25, 25, 10],
            HomeKind::Villa => [15, 20, 15],
        }
    }

    fn rented_out(self) -> bool {
        matches!(self, HomeKind::CityFlat | HomeKind::Terrace)
    }
}

/// Cars of makers that do not exist.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    Dart,
    Tourer,
    Regent,
    Gt,
}

impl Model {
    pub const ALL: [Model; 4] = [Model::Dart, Model::Tourer, Model::Regent, Model::Gt];

    pub fn title(self) -> &'static str {
        match self {
            Model::Dart => "Merrow Dart",
            Model::Tourer => "Calder Tourer",
            Model::Regent => "Halden Regent",
            Model::Gt => "Vantello GT",
        }
    }

    fn blurb(self) -> &'static str {
        match self {
            Model::Dart => "A small hatchback, second hand.",
            Model::Tourer => "A roomy estate car.",
            Model::Regent => "A quiet saloon with a big back seat.",
            Model::Gt => "Low, loud and impossible to miss.",
        }
    }

    fn price(self) -> i64 {
        match self {
            Model::Dart => 9_500,
            Model::Tourer => 38_000,
            Model::Regent => 86_000,
            Model::Gt => 245_000,
        }
    }
}

// ------------------------------------------------------------ saved

/// Saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CityLife {
    /// At most one in each city.
    pub homes: Vec<Home>,
    pub flat: Option<home::Flat>,
    pub car: Option<Car>,
    pub visits: Vec<Visit>,
    /// Signings the player has helped to find a house.
    pub housed: Vec<Id>,
    /// Signings whose family was put up at the hotel.
    pub hosted: Vec<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Home {
    /// The city's key and name.
    pub city: String,
    pub town: String,
    pub kind: HomeKind,
    pub paid: i64,
    pub since: Date,
    /// The last day of a lease. `None` for a home that was bought.
    #[serde(default)]
    pub lease_ends: Option<Date>,
    /// `None` until the player changes something in it.
    #[serde(default)]
    pub look: Option<home::HomeLook>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Car {
    pub model: Model,
    pub paid: i64,
    pub since: Date,
}

impl Car {
    /// A fifth is gone on the first day, then an eighth of the price a year.
    fn worth(&self, today: Date) -> i64 {
        let years = self.since.days_until(today).max(0) as f64 / 365.0;
        ((self.paid as f64 * (0.8 - years / 8.0).max(0.1)) / 100.0).round() as i64 * 100
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Visit {
    pub date: Date,
    pub venue: Venue,
    #[serde(default)]
    pub who: Option<Who>,
}

/// Something to do in the city. The page sends back one that the view gave it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Errand {
    Meal {
        table: Table,
        who: Who,
    },
    Lounge {
        who: Who,
    },
    HostFamily {
        player: Id,
    },
    FindHouse {
        player: Id,
    },
    Rent {
        home: HomeKind,
    },
    Buy {
        home: HomeKind,
    },
    /// Sell the home at this place in `CityLife::homes`, or end its lease.
    Leave {
        home: usize,
    },
    BuyCar {
        model: Model,
    },
    SellCar,
    Listen,
    Round,
    /// Sit with an injured player.
    Bedside {
        player: Id,
    },
    ChildrensWard,
    Golf {
        who: Who,
    },
    Clubhouse,
    /// A few words with somebody from another club.
    Hello {
        venue: Venue,
        who: Who,
    },
    /// Ask a player of another club, as if by accident, about a move.
    Hint {
        player: Id,
    },
}

impl Errand {
    fn venue(self) -> Venue {
        match self {
            Errand::Meal { .. } => Venue::Restaurant,
            Errand::Lounge { .. } | Errand::HostFamily { .. } => Venue::Hotel,
            Errand::FindHouse { .. } | Errand::Rent { .. } | Errand::Buy { .. } | Errand::Leave { .. } => Venue::EstateAgent,
            Errand::BuyCar { .. } | Errand::SellCar => Venue::CarDealer,
            Errand::Listen | Errand::Round => Venue::Pub,
            Errand::Bedside { .. } | Errand::ChildrensWard => Venue::Hospital,
            Errand::Golf { .. } | Errand::Clubhouse => Venue::GolfClub,
            Errand::Hello { venue, .. } => venue,
            Errand::Hint { .. } => Venue::Hotel,
        }
    }

    /// Who it is done with.
    fn with(self) -> Option<Who> {
        match self {
            Errand::Meal { who, .. } | Errand::Lounge { who } | Errand::Golf { who } | Errand::Hello { who, .. } => Some(who),
            Errand::Hint { player } => Some(Who::Player(player)),
            _ => None,
        }
    }

    /// Of no use to a visitor in another town.
    fn only_at_home(self) -> bool {
        use Errand::*;
        matches!(self, Lounge { .. } | HostFamily { .. } | FindHouse { .. } | Rent { .. } | Buy { .. } | Round | Bedside { .. } | ChildrensWard)
    }

    /// What it costs (below zero when the player gets money) and how long it takes.
    fn terms(self, career: &Career, town: &Town) -> (i64, u16) {
        match self {
            Errand::Meal { table, .. } => (town.price(table.terms().0), table.terms().1),
            Errand::Lounge { .. } => (town.price(120), 60),
            Errand::HostFamily { .. } => (town.price(1_600), 20),
            Errand::FindHouse { .. } => (0, 90),
            Errand::Rent { home } => (town.home_price(home.price()) * 3 / 100, 45),
            Errand::Buy { home } => (town.home_price(home.price()), 60),
            // The agent keeps three per cent.
            Errand::Leave { home } => match career.city.homes.get(home) {
                Some(h) if h.lease_ends.is_none() => (-h.paid * 97 / 100, 30),
                _ => (0, 15),
            },
            Errand::BuyCar { model } => (model.price(), 45),
            Errand::SellCar => (-career.city.car.as_ref().map_or(0, |c| c.worth(career.date)), 30),
            Errand::Listen => (town.price(10), 45),
            Errand::Round => (town.price(260), 30),
            Errand::Bedside { .. } => (0, 45),
            Errand::ChildrensWard => (town.price(180), 60),
            Errand::Golf { .. } => (town.price(140), 150),
            Errand::Clubhouse => (town.price(20), 45),
            Errand::Hello { .. } => (0, 20),
            Errand::Hint { .. } => (town.price(120), 60),
        }
    }
}

// ------------------------------------------------------------ getting about

/// The home the player lives in now, when it is not the club's flat.
pub fn home<'a>(world: &World, career: &'a Career) -> Option<&'a Home> {
    if career.city.homes.is_empty() {
        return None;
    }
    let here = of_club(world, career.club_id)?;
    career.city.homes.iter().find(|h| h.city == here.key)
}

/// Minutes the player needs from one place to another in the home town, with
/// their own home and car.
pub fn trip(world: &World, career: &Career, from: Place, to: Place) -> u16 {
    let usual = agenda::local_minutes(from, to);
    let other = if from == Place::Home { to } else { from };
    let minutes = match home(world, career).filter(|_| from != to && (from == Place::Home || to == Place::Home)) {
        Some(h) => {
            let [town, ground, training] = h.kind.commute();
            match other {
                Place::Town => town,
                Place::TrainingGround | Place::Academy => training,
                _ => ground,
            }
        }
        None => usual,
    };
    // Rooms of one building are a walk apart.
    if career.city.car.is_some() && minutes > 5 {
        minutes.saturating_sub(CAR_SAVES()).max(5)
    } else {
        minutes
    }
}

/// Leases that end and friends who arrive. Called once a day.
pub fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    friends_arrive(world, career);
    career.city.visits.retain(|v| v.date.days_until(today) < KEEP_DAYS);
    let ends = |h: &Home, days| h.lease_ends.is_some_and(|d| today.days_until(d) == days);
    if let Some(h) = career.city.homes.iter().find(|h| ends(h, 14)).cloned() {
        let body =
            format!("The lease on your {} in {} ends in two weeks. You can renew it at the estate agent in town.", h.kind.title().to_lowercase(), h.town);
        career.message("Letting agent", "Your lease ends soon", body);
    }
    if let Some(h) = career.city.homes.iter().find(|h| h.lease_ends.is_some_and(|d| d < today)).cloned() {
        career.city.homes.retain(|o| o != &h);
        let next = if of_club(world, career.club_id).is_some_and(|t| t.key == h.city) { " You are back in the flat the club arranged." } else { "" };
        let body = format!("The lease on your {} in {} has ended and the keys are back with the agent.{next}", h.kind.title().to_lowercase(), h.town);
        career.message("Letting agent", "Your lease has ended", body);
    }
}

/// A friend from another town who has a few days off here says so.
fn friends_arrive(world: &World, career: &mut Career) {
    let friends = friends(world, career);
    if friends.is_empty() || !agenda::active(career) {
        return;
    }
    let Some(town) = of_club(world, career.club_id) else { return };
    for who in around::arriving(world, career, &town).into_iter().filter(|w| friends.iter().any(|(f, _)| f == w)) {
        let name = talk::name(world, career, who);
        let body = format!(
            "I have a few days off and I am in {} until {}. If you have an evening free, come into town.",
            town.name,
            day(around::leaving(&town, career.date))
        );
        career.message(&name, "In town for a few days", body);
    }
}

// ------------------------------------------------------------ the page

#[derive(Debug, Clone, Serialize)]
pub struct CityView {
    pub key: String,
    pub seed: u32,
    pub name: String,
    pub nation: String,
    pub region: String,
    /// "small town", "big city"...
    pub word: &'static str,
    pub population_k: u32,
    pub size: u8,
    pub economy: u8,
    pub cost: u8,
    pub style: Style,
    pub climate: Option<Climate>,
    pub venues: Vec<VenueView>,
    pub money: i64,
    pub clock: String,
    pub minute: u16,
    /// The player is in town and can walk into these places.
    pub here: bool,
    /// The club's own city.
    pub home: bool,
    /// The other town the player is in, if any.
    pub away: Option<String>,
    /// Minutes to get into town, and how when it is a journey.
    pub minutes: u16,
    pub mode: Option<Mode>,
    /// The best club here, which stands for the town when travelling.
    pub club: Id,
    /// The names of the clubs that play here, best first.
    pub clubs: Vec<String>,
    /// Friends from other clubs who work here.
    pub friends: Vec<String>,
}

/// A town to visit.
#[derive(Debug, Clone, Serialize)]
pub struct TownRow {
    /// The best club there, which stands for the town.
    pub club: Id,
    pub name: String,
    pub nation: String,
    pub clubs: Vec<String>,
    pub friends: Vec<String>,
    pub km: u32,
    pub minutes: u16,
    pub mode: Mode,
    /// The club's own city.
    pub home: bool,
    /// The player is in it now.
    pub here: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct VenueView {
    pub venue: Venue,
    pub title: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// "09:00 to 18:00".
    pub hours: String,
    pub open: bool,
    /// What the player already has from here: the home they live in, the car they drive.
    pub yours: Option<String>,
    /// People the player knows who are there now.
    pub people: Vec<Face>,
    pub offers: Vec<Offer>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Face {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub doing: String,
    /// They work for another club.
    pub other: bool,
    /// Somebody from another club who trusts the player.
    pub friend: bool,
}

/// One thing on offer. It is ready to do, or it needs a pick from `choices`.
#[derive(Debug, Clone, Serialize)]
pub struct Offer {
    pub title: String,
    pub note: String,
    /// Below zero when the player gets money.
    pub price: i64,
    pub minutes: u16,
    /// Why it cannot be done, apart from the time and where the player is.
    pub blocked: Option<String>,
    /// What to pick, "Who with?". Empty when `choices` has one entry to do at once.
    pub ask: &'static str,
    pub choices: Vec<Choice>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    pub label: String,
    pub note: String,
    /// Already in town.
    pub here: bool,
    pub errand: Errand,
}

/// A town as the player finds it.
struct Here {
    town: Town,
    /// The club's own city.
    home: bool,
    clubs: Vec<Id>,
    /// Everyone from football who is in town now. Empty when the player is in another town.
    people: Vec<Who>,
    /// Those of them from other clubs, and what they are doing.
    others: Vec<around::Out>,
    /// Friends who work for a club here.
    friends: Vec<Who>,
}

impl Here {
    fn new(world: &World, career: &Career, town: Town) -> Here {
        let own = of_club(world, career.club_id).is_some_and(|t| t.key == town.key);
        let near = town_now(world, career).is_some_and(|t| t.key == town.key);
        let (people, others) =
            if near { (agenda::people_at(world, career, Place::Town), around::at(world, career, &town, agenda::minute(career))) } else { Default::default() };
        let clubs: Vec<Id> = place::clubs_in(world, &town.key).iter().map(|c| c.id).collect();
        let friends = friends(world, career).into_iter().filter(|(_, c)| clubs.contains(c)).map(|(w, _)| w).collect();
        Here { town, home: own, clubs, people, others, friends }
    }

    fn out(&self, who: Who) -> Option<&around::Out> {
        self.others.iter().find(|o| o.who == who)
    }
}

/// The page of the town where `club` plays, or of the town the player is in.
pub fn view(world: &World, career: &Career, club: Option<Id>) -> Result<CityView, String> {
    let own = home_town(world, career)?;
    let now = town_now(world, career);
    let town = match club {
        Some(id) => of_club(world, id).ok_or("No such club.")?,
        None => now.clone().unwrap_or(own),
    };
    let near = now.is_some_and(|t| t.key == town.key);
    let here = Here::new(world, career, town);
    let (town, home) = (&here.town, here.home);
    let minute = agenda::minute(career);
    let (faces, guests) = (spotted(world, career, &here), guests(world, career, &here));
    let venues = Venue::ALL
        .into_iter()
        .map(|venue| {
            let (opens, closes) = venue.hours();
            VenueView {
                venue,
                title: venue.title(town.dry),
                name: town.venue_name(venue),
                blurb: venue.blurb(),
                hours: if closes - opens == 24 * 60 { "Open all day".into() } else { format!("{} to {}", agenda::clock(opens), agenda::clock(closes)) },
                open: (opens..closes).contains(&minute),
                yours: match venue {
                    Venue::EstateAgent if home => Some(lives_in(world, career)),
                    Venue::CarDealer => career.city.car.as_ref().map(|c| format!("You drive a {}.", c.model.title())),
                    _ => None,
                },
                people: faces.iter().filter(|(v, _)| *v == venue).map(|(_, f)| f.clone()).collect(),
                offers: offers(world, career, &here, &guests, venue),
            }
        })
        .collect();
    let club = if home { career.club_id } else { here.clubs.first().copied().unwrap_or(career.club_id) };
    let spot = (!home).then(|| travel::club_spot(world, club));
    let (minutes, journey) = agenda::route(world, career, spot.as_ref(), Place::Town);
    Ok(CityView {
        seed: town.seed(),
        word: town.word(),
        venues,
        money: wallet::purse(world, career),
        clock: agenda::clock(minute),
        minute,
        here: near && agenda::place(career) == Place::Town,
        home,
        minutes,
        mode: journey.map(|j| j.mode),
        away: (!near).then(|| agenda::town(world, career).town),
        club,
        friends: here.friends.iter().map(|w| talk::name(world, career, *w)).collect(),
        clubs: here.clubs.iter().filter_map(|c| world.club(*c)).map(|c| c.name.clone()).collect(),
        key: town.key.clone(),
        name: town.name.clone(),
        nation: world.nation_name(&town.nation),
        region: town.region.clone(),
        population_k: town.population_k,
        size: town.size,
        economy: town.economy,
        cost: town.cost,
        style: town.style,
        climate: town.climate,
    })
}

/// Every town with a club, the player's own first and then the nearest.
pub fn towns(world: &World, career: &Career) -> Result<Vec<TownRow>, String> {
    let own = home_town(world, career)?;
    let now = town_now(world, career).map(|t| t.key);
    let from = agenda::town(world, career);
    let friends = friends(world, career);
    let mut all: BTreeMap<String, (String, Vec<&Club>)> = BTreeMap::new();
    for (club, key, name) in place::addresses(world) {
        all.entry(key).or_insert_with(|| (name, Vec::new())).1.push(club);
    }
    let mut rows: Vec<TownRow> = all
        .into_iter()
        .filter_map(|(key, (name, mut clubs))| {
            clubs.sort_by_key(|c| (c.tier, std::cmp::Reverse(c.reputation), c.id));
            let home = key == own.key;
            let club = if home { career.club_id } else { clubs.first()?.id };
            let j = travel::journey(&from, &travel::club_spot(world, club));
            let known = friends.iter().filter(|(_, c)| clubs.iter().any(|x| x.id == *c)).map(|(w, _)| talk::name(world, career, *w)).collect();
            Some(TownRow {
                club,
                name,
                nation: world.nation_name(&clubs.first()?.nation),
                clubs: clubs.iter().map(|c| c.name.clone()).collect(),
                friends: known,
                km: j.km,
                minutes: j.minutes,
                mode: j.mode,
                home,
                here: now.as_ref() == Some(&key),
            })
        })
        .collect();
    rows.sort_by(|a, b| (!a.home, a.minutes, &a.name).cmp(&(!b.home, b.minutes, &b.name)));
    Ok(rows)
}

fn home_town(world: &World, career: &Career) -> Result<Town, String> {
    if !agenda::active(career) {
        return Err("Only the owner, director and manager can go out in the city for now.".into());
    }
    of_club(world, career.club_id).ok_or_else(|| "You need a club to live in its city.".into())
}

/// Whether `spot` is in the club's own city: another club's ground there is not a trip.
pub fn at_home(world: &World, career: &Career, spot: &Spot) -> bool {
    let key = |club| of_club(world, club).map(|t| t.key);
    spot.town == agenda::home(world, career).town || spot.club.is_some_and(|c| key(c) == key(career.club_id))
}

/// The city the player is in. `None` at a neutral ground, which has no map.
pub fn town_now(world: &World, career: &Career) -> Option<Town> {
    match agenda::away(career) {
        Some(spot) if !at_home(world, career, &spot) => of_club(world, spot.club?),
        _ => of_club(world, career.club_id),
    }
}

/// People from other clubs who are out in the town the player is in now.
pub fn others_out(world: &World, career: &Career) -> Vec<around::Out> {
    town_now(world, career).map_or_else(Vec::new, |t| around::at(world, career, &t, agenda::minute(career)))
}

/// The other club somebody works for.
fn elsewhere(world: &World, career: &Career, who: Who) -> Option<Id> {
    matches!(who, Who::Player(_) | Who::Staff(_) | Who::Owner(_)).then(|| talk::club_of(world, career, who))?.filter(|c| *c != career.club_id)
}

/// People at other clubs who have come to trust the player, and their clubs.
pub fn friends(world: &World, career: &Career) -> Vec<(Who, Id)> {
    relations::warmed_to_user(career, FRIEND())
        .into_iter()
        .filter_map(|w| Some((w, elsewhere(world, career, w)?)))
        .filter(|(w, _)| trust(world, career, *w) >= FRIEND())
        .collect()
}

fn trust(world: &World, career: &Career, who: Who) -> i8 {
    relations::get(world, career, who, Who::User).trust
}

fn lives_in(world: &World, career: &Career) -> String {
    let word = |[town, ground, training]: [u16; 3]| format!("{town} min to town, {ground} to the ground, {training} to training.");
    match home(world, career) {
        None => format!("You live in a flat that the club arranged. {}", word([20, 30, 30])),
        Some(h) => {
            let held = match h.lease_ends {
                Some(d) => format!("rented until {}", day(d)),
                None => format!("bought for {}", market::money(h.paid)),
            };
            format!("Your home: {}, {held}. {}", h.kind.title().to_lowercase(), word(h.kind.commute()))
        }
    }
}

fn day(d: Date) -> String {
    super::intl::page::day(d)
}

/// Everyone from football who is in town now, and the place they are in.
fn spotted(world: &World, career: &Career, here: &Here) -> Vec<(Venue, Face)> {
    let (town, minute) = (&here.town, agenda::minute(career));
    let rows = here.people.iter().map(|&who| {
        let other = elsewhere(world, career, who).is_some();
        let face = |doing: String| Face {
            who,
            name: talk::name(world, career, who),
            role: agenda::short_role_of(world, career, who),
            doing,
            other,
            friend: other && trust(world, career, who) >= FRIEND(),
        };
        if let Some(o) = here.out(who) {
            return (o.venue, face(o.doing.to_string()));
        }
        let doing = whereabouts::whereabouts(world, career, who, minute).map_or_else(|| "In town".to_string(), |w| w.doing);
        let low = doing.to_lowercase();
        let says = |words: &[&str]| words.iter().any(|w| low.contains(w));
        let coin = hash_str(&format!("{}/{}/{}", town.key, who.key(), career.date));
        let open = |v: &Venue| (v.hours().0..v.hours().1).contains(&minute);
        let venue = if says(&["pub", "drink"]) {
            Venue::Pub
        } else if says(&["charity", "hospital"]) {
            Venue::Hospital
        } else if says(&["interview", "his agent"]) {
            Venue::Hotel
        } else if says(&["golf"]) || (says(&["out and about"]) && coin % 4 == 0 && open(&Venue::GolfClub)) {
            Venue::GolfClub
        } else if says(&["café", "lunch", "dining", "dinner", "meeting you", "teammates"]) || coin % 3 > 0 {
            Venue::Restaurant
        } else {
            Venue::Pub
        };
        let venue = Some(venue).filter(open).unwrap_or(Venue::Hotel);
        (venue, face(doing))
    });
    rows.collect()
}

// ------------------------------------------------------------ offers

/// Things to do at a place. A visitor finds fewer than somebody who lives here.
fn offers(world: &World, career: &Career, here: &Here, guests: &[(Who, bool)], venue: Venue) -> Vec<Offer> {
    let mut all = usual_offers(world, career, here, guests, venue);
    let around: Vec<Choice> =
        here.others.iter().filter(|o| o.venue == venue).map(|o| person(world, career, o.who, true, Errand::Hello { venue, who: o.who })).collect();
    if !around.is_empty() {
        all.insert(
            0,
            pick(
                world,
                career,
                here,
                "To whom?",
                "Say hello",
                "A few words with somebody from another club. It costs nothing, and next time they know you.",
                "",
                around,
            ),
        );
    }
    all
}

/// An offer with something to pick. The terms are the same for every pick, and a pick that cannot be made is left out.
#[allow(clippy::too_many_arguments)]
fn pick(world: &World, career: &Career, here: &Here, ask: &'static str, title: &str, note: &str, none: &str, choices: Vec<Choice>) -> Offer {
    let (price, minutes) = choices.first().map_or((0, 0), |c| c.errand.terms(career, &here.town));
    let mut why = choices.is_empty().then(|| none.to_string());
    let able: Vec<Choice> = choices
        .into_iter()
        .filter(|c| match blocked(world, career, here, c.errand) {
            Ok(()) => true,
            Err(e) => {
                why.get_or_insert(e);
                false
            }
        })
        .collect();
    let blocked = why.filter(|_| able.is_empty());
    Offer { title: title.into(), note: note.into(), price, minutes, blocked, ask, choices: able }
}

fn person(world: &World, career: &Career, who: Who, here: bool, errand: Errand) -> Choice {
    Choice { label: talk::name(world, career, who), note: agenda::short_role_of(world, career, who), here, errand }
}

fn usual_offers(world: &World, career: &Career, here: &Here, guests: &[(Who, bool)], venue: Venue) -> Vec<Offer> {
    let town = &here.town;
    let offer = |errand: Errand, title: String, note: String| {
        let (price, minutes) = errand.terms(career, town);
        let blocked = blocked(world, career, here, errand).err();
        Offer { title, note, price, minutes, blocked, ask: "", choices: vec![Choice { label: String::new(), note: String::new(), here: true, errand }] }
    };
    let pick = |ask, title: &str, note: &str, none: &str, choices| pick(world, career, here, ask, title, note, none, choices);
    match venue {
        Venue::Restaurant => Table::ALL
            .into_iter()
            .map(|table| {
                let note = match table {
                    Table::Coffee => "A quick word away from the club.",
                    Table::Dinner => "Time to talk about more than football.",
                    Table::FineDining => "The best table in the city. They will remember it.",
                };
                let choices = guests.iter().map(|(who, near)| person(world, career, *who, *near, Errand::Meal { table, who: *who })).collect();
                pick("Who with?", table.title(), note, "Nobody you know can come out right now.", choices)
            })
            .collect(),
        Venue::Hotel => {
            let players = company(here).into_iter().filter_map(|(who, near)| match who {
                Who::Player(id) => {
                    let mut c = person(world, career, who, near, Errand::Hint { player: id });
                    if chat::external_approach_legal(world, career, id) {
                        c.note.push_str(" · free to talk to you");
                    }
                    Some(c)
                }
                _ => None,
            });
            let hint = pick(
                "Which player?",
                "Hint at a move",
                "Ask a player of another club, as if by accident, whether they would join you. While their contract runs their club may hear of it. Then they complain, and the price goes up.",
                "No player from another club is in town.",
                players.collect(),
            );
            if !here.home {
                return vec![hint];
            }
            let agents = whereabouts::relevant_agents(world, career)
                .into_iter()
                .take(20)
                .map(|id| Choice {
                    label: talk::name(world, career, Who::Agent(id)),
                    note: clients(world, career, id).iter().take(2).map(|p| player_name(world, *p)).collect::<Vec<_>>().join(", "),
                    here: false,
                    errand: Errand::Lounge { who: Who::Agent(id) },
                })
                .collect();
            let families = settling(world, career).into_iter().map(|id| player_choice(world, career, id, Errand::HostFamily { player: id })).collect();
            vec![
                pick(
                    "Which agent?",
                    "A quiet talk with an agent",
                    "No reporters in here. An agent who trusts you may say what is behind the rumours.",
                    "You have no agent to talk to: none of your players or targets has one.",
                    agents,
                ),
                pick(
                    "Whose family?",
                    "Put up a new signing's family",
                    "A week in a suite while they get to know the city. Once for each signing.",
                    "Nobody has joined lately, or they have already been looked after.",
                    families,
                ),
                hint,
            ]
        }
        Venue::EstateAgent => {
            let mine = home(world, career);
            let commute = |k: HomeKind| {
                let [t, g, r] = k.commute();
                format!("{t} min to town, {g} to the ground, {r} to training.")
            };
            let mut out = Vec::new();
            if here.home {
                let players = settling(world, career).into_iter().map(|id| player_choice(world, career, id, Errand::FindHouse { player: id })).collect();
                out.push(pick(
                    "Which player?",
                    "Help a new signing find a house",
                    "An afternoon of viewings with them. Once for each signing.",
                    "Nobody has joined lately, or they have already found a place.",
                    players,
                ));
            }
            // In another town, only what the player still has there.
            for (i, h) in career.city.homes.iter().enumerate().filter(|(_, h)| here.home || h.city == town.key) {
                let what = h.kind.title().to_lowercase();
                let (title, note) = match h.lease_ends {
                    Some(d) => (format!("Give up the {what} in {}", h.town), format!("The rent is paid until {}. Nothing comes back.", day(d))),
                    None => (format!("Sell your {what} in {}", h.town), "The agent keeps three per cent. People will ask if you are leaving.".to_string()),
                };
                out.push(offer(Errand::Leave { home: i }, title, note));
            }
            if !here.home {
                return out;
            }
            for home in HomeKind::ALL.into_iter().filter(|k| k.rented_out()) {
                let again = mine.is_some_and(|h| h.kind == home && h.lease_ends.is_some());
                let title = format!("{}: {}", if again { "Renew the lease" } else { "Rent" }, home.title().to_lowercase());
                out.push(offer(Errand::Rent { home }, title, format!("Six months, paid now. {}", commute(home))));
            }
            for home in HomeKind::ALL {
                out.push(offer(Errand::Buy { home }, format!("Buy: {}", home.title().to_lowercase()), commute(home)));
            }
            out
        }
        Venue::CarDealer => {
            let mut out = Vec::new();
            if let Some(c) = &career.city.car {
                out.push(offer(Errand::SellCar, format!("Sell your {}", c.model.title()), "Cars lose value every year.".into()));
            }
            for model in Model::ALL {
                let mut note = format!("{} Trips across town take {} minutes less.", model.blurb(), CAR_SAVES());
                if model == Model::Gt {
                    note.push_str(" It will be in the papers.");
                }
                out.push(offer(Errand::BuyCar { model }, model.title().into(), note));
            }
            out
        }
        Venue::Pub => {
            let round = if town.dry { "Coffee and cake for the whole room" } else { "A round for the whole room" };
            if !here.home {
                return vec![offer(Errand::Listen, "Sit down and listen".into(), "What do they say about their team? Nobody here knows who you are.".into())];
            }
            vec![
                offer(Errand::Listen, "Sit down and listen".into(), "What do they say about you, and about the season?".into()),
                offer(Errand::Round, round.into(), "Good for the mood once in a while. It does not replace results.".into()),
            ]
        }
        Venue::Hospital if !here.home => vec![],
        Venue::Hospital => {
            let hurt = badly_hurt(world, career)
                .into_iter()
                .map(|(id, days)| {
                    let what = career.extra.medical.open.get(&id).map_or("Injured", |i| i.name.as_str());
                    Choice {
                        label: player_name(world, id),
                        note: format!("{what}, about {days} days to go"),
                        here: false,
                        errand: Errand::Bedside { player: id },
                    }
                })
                .collect();
            vec![
                pick(
                    "Which player?",
                    "Sit with an injured player",
                    "A long injury is lonely. They notice who comes.",
                    "None of your players is hurt that badly. Good.",
                    hurt,
                ),
                offer(Errand::ChildrensWard, "Visit the children's ward".into(), "Shirts and toys for everyone, and an hour of questions.".into()),
            ]
        }
        Venue::GolfClub => {
            let partners = golfers(world, career, here, guests).into_iter().map(|(who, near)| person(world, career, who, near, Errand::Golf { who })).collect();
            vec![
                pick(
                    "Who with?",
                    "Play nine holes",
                    "Two and a half hours to talk. People say more out here than in an office.",
                    "Nobody you know can play right now.",
                    partners,
                ),
                offer(Errand::Clubhouse, "Sit down in the clubhouse".into(), "Which boards are losing patience, and which jobs are open.".into()),
            ]
        }
    }
}

fn player_choice(world: &World, career: &Career, id: Id, errand: Errand) -> Choice {
    let note = agenda::short_role_of(world, career, Who::Player(id));
    Choice { label: player_name(world, id), note, here: false, errand }
}

fn player_name(world: &World, id: Id) -> String {
    world.player(id).map_or_else(|| "The player".into(), |p| p.person.full_name())
}

/// People from other clubs to spend time with: those who are out, then friends who live here.
fn company(here: &Here) -> Vec<(Who, bool)> {
    let friends = here.friends.iter().filter(|w| here.out(**w).is_none());
    here.others.iter().map(|o| (o.who, true)).chain(friends.map(|w| (*w, false))).collect()
}

/// Who can sit down for a meal: people in town first, then those who would come.
fn guests(world: &World, career: &Career, here: &Here) -> Vec<(Who, bool)> {
    let mut all = company(here);
    if here.home {
        all.extend(here.people.iter().map(|w| (*w, true)));
        all.extend(agenda::summon_candidates(world, career).into_iter().map(|c| (c.who, false)));
    }
    all.sort_by_key(|(_, near)| !near);
    let mut seen = std::collections::BTreeSet::new();
    all.retain(|(w, _)| seen.insert(w.key()));
    all
}

/// Who can play golf: the owner, the club's staff and directors, and anybody from another club.
/// The club's own players are for the restaurant.
fn golfers(world: &World, career: &Career, here: &Here, guests: &[(Who, bool)]) -> Vec<(Who, bool)> {
    let owner = world.club(career.club_id).filter(|_| here.home && !career.seat.owner).map(|c| (Who::Owner(c.owner_id), false));
    let plays = |w: Who| matches!(w, Who::Staff(_)) || elsewhere(world, career, w).is_some();
    owner.into_iter().chain(guests.iter().copied().filter(|(w, _)| plays(*w))).collect()
}

/// First-team players with a bad injury, and the days until they are fit.
fn badly_hurt(world: &World, career: &Career) -> Vec<(Id, u16)> {
    world
        .squad(career.club_id)
        .filter(|p| p.squad == SquadRole::Senior)
        .filter_map(|p| {
            let left = career.players.get(&p.id).map_or(0, |s| s.injury_days);
            let whole = career.extra.medical.open.get(&p.id).map_or(0, |i| i.total_days);
            (left > 0 && left.max(whole) >= BAD_INJURY).then_some((p.id, left))
        })
        .collect()
}

/// First-team players who joined in the last weeks.
fn settling(world: &World, career: &Career) -> Vec<Id> {
    world
        .squad(career.club_id)
        .filter(|p| p.squad == SquadRole::Senior)
        .filter(|p| career.dynamics.joined.get(&p.id).is_none_or(|d| (0..=SETTLING_DAYS()).contains(&d.days_until(career.date))))
        .map(|p| p.id)
        .collect()
}

/// An agent's players at the club or on the shortlist.
fn clients(world: &World, career: &Career, agent: Id) -> Vec<Id> {
    let mine = world.squad(career.club_id).filter(|p| p.agent_id == Some(agent)).map(|p| p.id);
    let wanted =
        career.market.shortlist.iter().copied().filter(|id| world.player(*id).is_some_and(|p| p.agent_id == Some(agent) && p.club_id != Some(career.club_id)));
    mine.chain(wanted).collect()
}

/// Whether the errand can be done, wherever the player is and whatever the time.
fn blocked(world: &World, career: &Career, here: &Here, errand: Errand) -> Result<(), String> {
    let today = career.date;
    if !here.home && errand.only_at_home() {
        return Err(format!("You do not live in {}.", here.town.name));
    }
    if let Some((who, club)) = errand.with().and_then(|w| Some((w, elsewhere(world, career, w)?))) {
        would_join(world, career, here, who, club)?;
    }
    let been_today = |venue: Venue, who: Option<Who>| career.city.visits.iter().any(|v| v.date == today && v.venue == venue && v.who == who);
    match errand {
        Errand::Meal { who, .. } if been_today(Venue::Restaurant, Some(who)) => return Err("You have already sat down with them today.".into()),
        Errand::Lounge { who } => {
            if !matches!(who, Who::Agent(id) if world.agents.iter().any(|a| a.id == id)) {
                return Err("The lounge is for a talk with an agent.".into());
            }
            if been_today(Venue::Hotel, Some(who)) {
                return Err("You have already talked in the lounge today.".into());
            }
        }
        Errand::HostFamily { player } | Errand::FindHouse { player } => {
            if !settling(world, career).contains(&player) {
                return Err("They have been here long enough to know their way around.".into());
            }
            let done = if matches!(errand, Errand::FindHouse { .. }) { &career.city.housed } else { &career.city.hosted };
            if done.contains(&player) {
                return Err("You have already done that for them.".into());
            }
        }
        Errand::Rent { home: kind } => {
            if !kind.rented_out() {
                return Err("That one is only for sale.".into());
            }
            match home(world, career) {
                Some(h) if h.lease_ends.is_none() => return Err("You own a home here.".into()),
                Some(h) if h.kind == kind && h.lease_ends.is_some_and(|d| today.days_until(d) > 30) => {
                    return Err("You live there already. You can renew in the last month.".into());
                }
                _ => {}
            }
        }
        Errand::Buy { .. } if home(world, career).is_some_and(|h| h.lease_ends.is_none()) => {
            return Err("Sell the home you own here first.".into());
        }
        Errand::Leave { home } if home >= career.city.homes.len() => return Err("That home is not yours.".into()),
        Errand::BuyCar { .. } if career.city.car.is_some() => return Err("Sell the car you have first.".into()),
        Errand::SellCar if career.city.car.is_none() => return Err("You have no car to sell.".into()),
        Errand::Listen if been_today(Venue::Pub, None) => return Err("You have been in today. Give them something new to talk about.".into()),
        Errand::Round if been_today(Venue::Pub, Some(Who::User)) => return Err("One round a day is plenty.".into()),
        Errand::Bedside { player } => {
            if !badly_hurt(world, career).iter().any(|(id, _)| *id == player) {
                return Err("They are not in hospital.".into());
            }
            if been_today(Venue::Hospital, Some(Who::Player(player))) {
                return Err("You have already been to see them today.".into());
            }
            whereabouts::can_summon(world, career, Who::Player(player))?;
        }
        Errand::ChildrensWard if been_today(Venue::Hospital, Some(Who::User)) => {
            return Err("You have been on the ward today. The children need their rest.".into());
        }
        Errand::Golf { who } => {
            if !matches!(who, Who::Staff(_)) && who != owner_of(world, career) && elsewhere(world, career, who).is_none() {
                return Err("They do not play golf with you.".into());
            }
            if been_today(Venue::GolfClub, Some(who)) {
                return Err("You have already played together today.".into());
            }
            if who == owner_of(world, career) {
                owner_is_free(world, career, who)?;
            }
        }
        Errand::Clubhouse if been_today(Venue::GolfClub, None) => return Err("You have heard today's gossip.".into()),
        Errand::Hello { venue, who } => {
            if here.out(who).is_none_or(|o| o.venue != venue) {
                return Err("They have left.".into());
            }
            if career.agenda.met_today.contains(&who.key()) {
                return Err("You have already spoken today.".into());
            }
        }
        Errand::Hint { player } => {
            let who = Some(Who::Player(player));
            if elsewhere(world, career, Who::Player(player)).is_none() {
                return Err("That is for a player of another club.".into());
            }
            if career.city.visits.iter().any(|v| v.venue == Venue::Hotel && v.who == who && v.date.days_until(today) < HINT_AGAIN) {
                return Err("You have asked in the last two weeks. Give them time to think.".into());
            }
        }
        _ => {}
    }
    let (price, _) = errand.terms(career, &here.town);
    let have = wallet::purse(world, career);
    if price > have {
        return Err(format!("You have {}.", market::money(have)));
    }
    Ok(())
}

/// Whether somebody from another club spends time with the player now. Friends come when they are asked.
fn would_join(world: &World, career: &Career, here: &Here, who: Who, club: Id) -> Result<(), String> {
    let name = talk::name(world, career, who);
    let trust = trust(world, career, who);
    if here.out(who).is_none() && !agenda::came_to_town(world, career, who) {
        if trust < FRIEND() || !here.clubs.contains(&club) {
            return Err(format!("{name} is not in town."));
        }
        if around::on_duty(career, who) {
            return Err(format!("{name} is away with the national team."));
        }
        if around::playing(career, career.date, career.date).contains(&club) {
            return Err(format!("{name} has a match today."));
        }
        return Ok(());
    }
    // With a rival it depends on the day.
    let shy = trust < 0 && hash_str(&format!("{}/{}/{}", career.seed, career.date, who.key())) >> 16 & 1 == 0;
    if trust < COLD || shy {
        return Err(format!("{name} would rather not be seen with you today."));
    }
    Ok(())
}

fn owner_of(world: &World, career: &Career) -> Who {
    world.club(career.club_id).map_or(Who::User, |c| Who::Owner(c.owner_id))
}

/// The owner has other things to do as well.
fn owner_is_free(world: &World, career: &Career, owner: Who) -> Result<(), String> {
    if career.seat.owner {
        return Err("You own the club.".into());
    }
    let recent = |v: &Visit| v.venue == Venue::GolfClub && v.who == Some(owner) && v.date.days_until(career.date) < OWNER_GOLF;
    if career.city.visits.iter().any(recent) {
        return Err("The owner has played with you in the last two weeks.".into());
    }
    match whereabouts::whereabouts(world, career, owner, agenda::minute(career)) {
        Some(w) if w.at.is_some() => Err("The owner is busy at the club.".into()),
        Some(w) if w.doing.contains("match") => Err("The owner is with the team today.".into()),
        Some(w) if w.doing.contains("business") => Err("The owner is away on business. Try a day at the weekend without a match.".into()),
        _ => Ok(()),
    }
}

// ------------------------------------------------------------ doing it

/// Runs an errand: checks it, takes the money and the time, and says what came of it.
pub fn run(world: &mut World, career: &mut Career, errand: Errand) -> Result<String, String> {
    home_town(world, career)?;
    if agenda::place(career) != Place::Town {
        return Err("Go into town first.".into());
    }
    let here = Here::new(world, career, town_now(world, career).ok_or("There is nothing to do here.")?);
    let town = &here.town;
    let venue = errand.venue();
    let name = town.venue_name(venue);
    let (opens, closes) = venue.hours();
    let now = agenda::minute(career);
    if !(opens..closes).contains(&now) {
        return Err(format!("{name} is closed. It is open from {} to {}.", agenda::clock(opens), agenda::clock(closes)));
    }
    let (price, minutes) = errand.terms(career, town);
    if now + minutes > agenda::DAY_END {
        return Err("It is too late for that today.".into());
    }
    blocked(world, career, &here, errand)?;

    let mut came = String::new();
    if let Some(who) = errand.with().filter(|w| *w != owner_of(world, career) && !here.people.contains(w)) {
        if elsewhere(world, career, who).is_some() {
            join(career, town, who);
        } else {
            whereabouts::summon(world, career, who, Place::Town)?;
        }
        came = format!("{} comes into town to join you. ", talk::name(world, career, who));
    }
    if price > 0 {
        wallet::spend(world, career, price, &paid_for(world, career, town, errand))?;
    } else if price < 0 {
        wallet::receive(world, career, -price, &paid_for(world, career, town, errand));
    }
    agenda::spend_talk(career, minutes);
    let text = match errand {
        Errand::Meal { table, who } => meal(world, career, town, table, who),
        Errand::Lounge { who } => lounge(world, career, who),
        Errand::HostFamily { player } => {
            career.city.hosted.push(player);
            settled(world, career, player, 8, 5, "sends a photo of the family on the hotel balcony. They already like it here.")
        }
        Errand::FindHouse { player } => {
            career.city.housed.push(player);
            settled(world, career, player, 6, 6, "picks the third house you see together and thanks you for the afternoon.")
        }
        Errand::Rent { home } => rent(world, career, town, home, price),
        Errand::Buy { home } => buy(world, career, town, home, price),
        Errand::Leave { home } => leave(world, career, home, -price),
        Errand::BuyCar { model } => drive_off(world, career, model, price),
        Errand::SellCar => {
            career.city.car = None;
            format!("The dealer counts out {} and takes the keys.", market::money(-price))
        }
        Errand::Listen if !here.home => their_pub(world, career, &here),
        Errand::Listen => listen(world, career, town),
        Errand::Round => round(career, town),
        Errand::Bedside { player } => bedside(world, career, player),
        Errand::ChildrensWard => childrens_ward(world, career, town),
        Errand::Golf { who } => nine_holes(world, career, who),
        Errand::Clubhouse => clubhouse(world, career, &town.nation),
        Errand::Hello { who, .. } => hello(world, career, &here, who),
        Errand::Hint { player } => hint(world, career, player),
    };
    let who = match errand {
        Errand::Bedside { player } => Some(Who::Player(player)),
        Errand::Round | Errand::ChildrensWard => Some(Who::User),
        _ => errand.with(),
    };
    // A few words are not a visit to the place.
    if !matches!(errand, Errand::Hello { .. }) {
        career.city.visits.push(Visit { date: career.date, venue, who });
    }
    let warning = agenda::schedule_warning(world, career);
    Ok(format!("{came}{text}{warning}"))
}

/// A friend from another club comes into town and stays for a while.
fn join(career: &mut Career, town: &Town, who: Who) {
    let until = (agenda::minute(career) + 150).min(agenda::DAY_END);
    let meet = talk::SummonOverride { date: career.date, place: Place::Town, until, doing: "Meeting you in town".into(), town: Some(town.key.clone()) };
    career.talk.summons.insert(who.key(), meet);
    agenda::spend_talk(career, 10);
}

/// The line in the wallet.
fn paid_for(world: &World, career: &Career, town: &Town, errand: Errand) -> String {
    let at = town.venue_name(errand.venue());
    match errand {
        Errand::Meal { table, who } => {
            let with = talk::name(world, career, who);
            format!("{} with {with}, {at}", if table == Table::Coffee { "Coffee" } else { "Dinner" })
        }
        Errand::Lounge { who } => format!("Drinks with {}, {at}", talk::name(world, career, who)),
        Errand::HostFamily { player } => format!("A week at {at} for {}'s family", player_name(world, player)),
        Errand::FindHouse { .. } => at.to_string(),
        Errand::Rent { home } => format!("Six months' rent, {} in {}", home.title().to_lowercase(), town.name),
        Errand::Buy { home } => format!("{} in {}", home.title(), town.name),
        Errand::Leave { home } => career.city.homes.get(home).map_or_else(String::new, |h| format!("Sold: {} in {}", h.kind.title().to_lowercase(), h.town)),
        Errand::BuyCar { model } => model.title().to_string(),
        Errand::SellCar => career.city.car.as_ref().map_or_else(String::new, |c| format!("Sold: {}", c.model.title())),
        Errand::Listen => format!("An evening at {at}"),
        Errand::Round => format!("A round at {at}"),
        Errand::Bedside { .. } => at.to_string(),
        Errand::ChildrensWard => format!("Shirts and toys for the children's ward, {at}"),
        Errand::Golf { who } => format!("Golf with {}, {at}", talk::name(world, career, who)),
        Errand::Clubhouse => format!("Drinks in the clubhouse, {at}"),
        Errand::Hello { .. } => at.to_string(),
        Errand::Hint { player } => format!("Drinks with {}, {at}", player_name(world, player)),
    }
}

/// How much a treat counts after the recent ones like it (1 = full).
fn fresh(career: &Career, venue: Venue, who: Option<Who>) -> f32 {
    let recent: f32 = career
        .city
        .visits
        .iter()
        .filter(|v| v.venue == venue && v.who == who)
        .map(|v| (1.0 - v.date.days_until(career.date).max(0) as f32 / TREAT_MEMORY()).max(0.0))
        .sum();
    1.0 / (1.0 + recent)
}

fn meal(world: &World, career: &mut Career, town: &Town, table: Table, who: Who) -> String {
    let (_, _, trust, mood) = table.terms();
    let fresh = fresh(career, Venue::Restaurant, Some(who));
    let points = |v: f32| (v * fresh).round() as i32;
    let name = talk::name(world, career, who);
    relations::adjust(career, who, Who::User, points(trust), 0, 0);
    let mut text = match who {
        _ if elsewhere(world, career, who).is_some() => {
            format!("You and {name} stay until the plates are cleared. {}", confide(world, career, who))
        }
        Who::Player(id) => {
            career.talk.shift_mood(id, points(mood));
            format!("{name} talks about home, and a little about football. They seem {}.", talk::events::mood_word(career.talk.mood(id)))
        }
        Who::Journalist(_) => {
            let about_us = |r: &news::Rumour| r.to == career.club_id || r.from == Some(career.club_id);
            let truth = rumour_truth(world, career, about_us).unwrap_or_else(|| "There is no talk about your club worth repeating.".into());
            format!("{name} puts the notebook away. {truth}")
        }
        _ => format!("You and {name} stay until the plates are cleared. It was good to talk away from the club."),
    };
    if fresh < 0.4 {
        text.push_str(" You have done this a lot lately, and it is starting to feel like a habit.");
    }
    // A public table with an agent, and a reporter somewhere in town.
    if let Who::Agent(agent) = who {
        let seen = agenda::people_at(world, career, Place::Town).into_iter().find_map(|w| if let Who::Journalist(j) = w { Some(j) } else { None });
        if let Some(j) = seen {
            let players: Vec<Id> = clients(world, career, agent).into_iter().take(1).collect();
            let client = players.first().map_or_else(String::new, |p| format!(", who looks after {}", player_name(world, *p)));
            let story = format!("{} was seen at {} with the agent {name}{client}.", talk::name(world, career, Who::User), town.venue_name(Venue::Restaurant));
            papers(world, career, Some(j), &story, players);
            text.push_str(&format!(" On the way out you pass {}, who smiles and writes something down.", talk::name(world, career, Who::Journalist(j))));
        }
    }
    text
}

fn lounge(world: &World, career: &mut Career, who: Who) -> String {
    let gain = (3.0 * fresh(career, Venue::Hotel, Some(who))).round() as i32;
    relations::adjust(career, who, Who::User, gain, 0, 0);
    let name = talk::name(world, career, who);
    let Who::Agent(id) = who else { return format!("{name} thanks you for the drink.") };
    let honest = world.agents.iter().find(|a| a.id == id).is_some_and(|a| a.personality.honesty >= 60);
    if !honest && relations::get(world, career, who, Who::User).trust < 10 {
        return format!("{name} enjoys the drink and gives nothing away. They do not trust you enough yet.");
    }
    let of_theirs = |r: &news::Rumour| world.player(r.player_id).is_some_and(|p| p.agent_id == Some(id));
    if let Some(truth) = rumour_truth(world, career, of_theirs) {
        return format!("{name} leans in. {truth}");
    }
    let client = clients(world, career, id).into_iter().filter_map(|p| world.player(p)).min_by_key(|p| p.contract.as_ref().map(|c| c.expires.to_days()));
    match client.and_then(|p| p.contract.as_ref().map(|c| (p, c.expires))) {
        Some((p, ends)) if p.club_id == Some(career.club_id) => format!(
            "{name} has heard of nothing for {} at the moment. \"The deal runs to {}. They are {} here.\"",
            p.person.full_name(),
            day(ends),
            talk::events::mood_word(career.talk.mood(p.id))
        ),
        Some((p, ends)) => {
            format!("{name} says nobody has called about {} lately. \"The deal runs to {}. Call me before then.\"", p.person.full_name(), day(ends))
        }
        None => format!("{name} has nothing new for you, but the evening was not wasted."),
    }
}

/// What somebody in the know says about the newest open rumour that `about` picks.
fn rumour_truth(world: &World, career: &Career, about: impl Fn(&news::Rumour) -> bool) -> Option<String> {
    let r = career.news.items.iter().rev().filter_map(|i| i.rumour.as_ref()).find(|r| r.status == news::RumourStatus::Open && about(r))?;
    let club = world.club(r.to).map_or("another club", |c| c.name.as_str());
    let player = player_name(world, r.player_id);
    Some(if r.true_story {
        format!("\"{club} and {player}? That one is real. They have asked.\"")
    } else {
        format!("\"{club} and {player}? Somebody made that up.\"")
    })
}

fn settled(world: &World, career: &mut Career, player: Id, mood: i32, trust: i32, ending: &str) -> String {
    career.talk.shift_mood(player, mood);
    relations::adjust(career, Who::Player(player), Who::User, trust, 0, 0);
    format!("{} {ending}", player_name(world, player))
}

fn rent(world: &World, career: &mut Career, town: &Town, kind: HomeKind, paid: i64) -> String {
    let today = career.date;
    // A renewal follows the lease it renews.
    let from = home(world, career).filter(|h| h.kind == kind).and_then(|h| h.lease_ends).unwrap_or(today);
    let ends = from.add_days(LEASE_DAYS);
    let look = furnished(world, career, kind);
    career.city.homes.retain(|h| h.city != town.key);
    career.city.homes.push(Home { city: town.key.clone(), town: town.name.clone(), kind, paid, since: today, lease_ends: Some(ends), look });
    format!("You sign for the {} and get the keys. The rent is paid until {}.", kind.title().to_lowercase(), day(ends))
}

/// What the player has done to the home they live in, when the next contract is for the same one.
fn furnished(world: &World, career: &Career, kind: HomeKind) -> Option<home::HomeLook> {
    home(world, career).filter(|h| h.kind == kind)?.look.clone()
}

fn buy(world: &World, career: &mut Career, town: &Town, kind: HomeKind, paid: i64) -> String {
    // Coming back to buy again does not win anybody over twice.
    let first = !career.city.visits.iter().any(|v| v.venue == Venue::EstateAgent && v.who == Some(Who::User));
    let look = furnished(world, career, kind);
    career.city.homes.retain(|h| h.city != town.key);
    career.city.homes.push(Home { city: town.key.clone(), town: town.name.clone(), kind, paid, since: career.date, lease_ends: None, look });
    let what = kind.title().to_lowercase();
    if first {
        supporters::nudge_fan_mood(career, ROOTS_FANS());
        career.city.visits.push(Visit { date: career.date, venue: Venue::EstateAgent, who: Some(Who::User) });
        let me = talk::name(world, career, Who::User);
        papers(world, career, None, &format!("{me} has bought a home in {}. People close to the deal say the plan is to stay.", town.name), vec![]);
        return format!("The {what} is yours. Word gets out, and the fans like that you are putting down roots.");
    }
    format!("The {what} is yours.")
}

fn leave(world: &World, career: &mut Career, index: usize, got: i64) -> String {
    let h = career.city.homes.remove(index);
    let what = h.kind.title().to_lowercase();
    if h.lease_ends.is_some() {
        return format!("You hand back the keys to the {what} in {}.", h.town);
    }
    let sold = format!("The {what} in {} is sold and you get {}.", h.town, market::money(got));
    let Some(town) = of_club(world, career.club_id).filter(|t| t.key == h.city) else { return sold };
    let me = talk::name(world, career, Who::User);
    papers(world, career, None, &format!("{me} has sold a home in {}. Is a move away from the club next?", town.name), vec![]);
    if career.kickfeed.fan_mood <= FANS_ANGRY {
        return format!("{sold} The papers ask if you are leaving. Some fans hope so.");
    }
    supporters::nudge_fan_mood(career, -ROOTS_FANS());
    format!("{sold} The papers ask if you are leaving, and the fans do not like the sound of it.")
}

fn drive_off(world: &World, career: &mut Career, model: Model, paid: i64) -> String {
    career.city.car = Some(Car { model, paid, since: career.date });
    let sold = format!("You drive off in your {}.", model.title());
    if model != Model::Gt {
        return sold;
    }
    let me = talk::name(world, career, Who::User);
    let (story, end) = if career.kickfeed.fan_mood < 0 {
        supporters::nudge_fan_mood(career, -SHOWY_FANS());
        ("The fans are waiting for results, and now they are looking at a new sports car.", "By the evening there are photos, and the fans are not amused.")
    } else {
        ("With results like these, nobody minds.", "By the evening there are photos. With the team doing well, people laugh about it.")
    };
    papers(world, career, None, &format!("{me} has a new {}. {story}", model.title()), vec![]);
    format!("{sold} {end}")
}

fn listen(world: &World, career: &Career, town: &Town) -> String {
    let club = career.club_id;
    let mood = career.kickfeed.fan_mood;
    let mut parts = vec![format!("The mood at {} is {}.", town.venue_name(Venue::Pub), kickfeed::view::fan_word(mood).to_lowercase())];
    parts.push(
        match supporters::credit_in_the_bank(career, club) {
            15.. => "Whatever happens next, they have not forgotten what you have done here.",
            1..=14 => "They think you deserve some time.",
            -14..=0 => "They are still making up their minds about you.",
            _ => "They have a long memory, and most of it is held against you.",
        }
        .into(),
    );
    if let Some(m) = supporters::recall(career, club, 1).first() {
        parts.push(format!("One story keeps coming up: \"{}\".", m.headline.trim_end_matches('.')));
    }
    parts.extend(opinions(world, career, club));
    parts.join(" ")
}

fn round(career: &mut Career, town: &Town) -> String {
    let what = if town.dry { "coffee" } else { "drinks" };
    if career.kickfeed.fan_mood <= FANS_ANGRY {
        return format!("They take the {what} and turn back to their tables. Nobody here wants a treat. They want a win.");
    }
    let lift = (ROUND_FANS() * fresh(career, Venue::Pub, Some(Who::User))).round() as i32;
    supporters::nudge_fan_mood(career, lift);
    match lift {
        2.. => format!("The whole room raises a glass, and somebody starts your song. The {what} will be talked about at the next match."),
        _ => format!("They thank you for the {what}. It was a bigger surprise the first time."),
    }
}

fn bedside(world: &World, career: &mut Career, player: Id) -> String {
    let who = Who::Player(player);
    let fresh = fresh(career, Venue::Hospital, Some(who));
    career.talk.shift_mood(player, (6.0 * fresh).round() as i32);
    relations::adjust(career, who, Who::User, (5.0 * fresh).round() as i32, 0, 0);
    let name = player_name(world, player);
    let what = medical::describe(career, player).map_or_else(String::new, |i| format!(" ({i})"));
    if fresh < 0.4 {
        return format!("{name} is glad of the company, but the two of you have run out of news.");
    }
    let days = career.players.get(&player).map_or(0, |s| s.injury_days);
    format!("{name} has come in for a scan{what}. You wait with them until the doctor is back. It will be about {days} more days, and it helped not to hear that alone.")
}

fn childrens_ward(world: &World, career: &mut Career, town: &Town) -> String {
    let fresh = fresh(career, Venue::Hospital, Some(Who::User));
    // People who are angry about the football would call it a show.
    if career.kickfeed.fan_mood > FANS_ANGRY {
        supporters::nudge_fan_mood(career, (WARD_FANS() * fresh).round() as i32);
    }
    let said = "They ask harder questions than any reporter, and everyone gets a shirt.";
    if fresh < 0.9 {
        return format!("The nurses know you by now. {said}");
    }
    let me = talk::name(world, career, Who::User);
    papers(
        world,
        career,
        None,
        &format!("{me} spent time with the children at {}, without telling the press first.", town.venue_name(Venue::Hospital)),
        vec![],
    );
    format!("{said} A nurse posts a photo, and it reaches the papers by the evening.")
}

fn nine_holes(world: &World, career: &mut Career, who: Who) -> String {
    let gain = (GOLF_TRUST() * fresh(career, Venue::GolfClub, Some(who))).round() as i32;
    relations::adjust(career, who, Who::User, gain, 0, 0);
    let name = talk::name(world, career, who);
    let truth = if elsewhere(world, career, who).is_some() {
        confide(world, career, who)
    } else if matches!(who, Who::Owner(_)) {
        match career.clubs.get(&career.club_id).map_or(50.0, |c| c.board_confidence) {
            65.0.. => "\"I sleep well at the moment. Carry on.\"",
            45.0.. => "\"I have no complaints. I would like a few more wins.\"",
            BOARD_DOUBTS.. => "\"Some of the board ask me about you. I would like to have better answers.\"",
            _ => "\"I will be honest with you, because we are out here. I cannot hold the board back much longer.\"",
        }
        .to_string()
    } else {
        let low = world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior).map(|p| (career.talk.mood(p.id), p.id)).min();
        match low {
            Some((mood, id)) if mood <= -20 => format!("\"Talk to {}. It is not going well there, and nobody has told you.\"", player_name(world, id)),
            _ => "\"The dressing room is fine. I would tell you if it was not.\"".to_string(),
        }
    };
    if elsewhere(world, career, who).is_some() {
        return format!("You lose two balls and {name} loses three. {truth}");
    }
    format!("You lose two balls and {name} loses three. On the last green they say what they came to say. {truth}")
}

/// A few words with somebody from another club. Who comes often learns where they spend their evenings.
fn hello(world: &World, career: &mut Career, here: &Here, who: Who) -> String {
    career.agenda.met_today.push(who.key());
    let before = trust(world, career, who);
    relations::adjust(career, who, Who::User, if before < 15 { 3 } else { 1 }, 0, 0);
    let name = talk::name(world, career, who);
    let Some(out) = here.out(who) else { return format!("{name} waves on the way out.") };
    let start = match before {
        ..=-1 => format!("{name} looks round to see who is watching, but shakes your hand."),
        0 => format!("{name} knows your face. You talk about the weather, the traffic and a little football."),
        _ => format!("{name} is glad to see you again."),
    };
    let more = match (out.venue, out.habit) {
        (Venue::Hospital, _) => {
            let days = if let Who::Player(id) = who { career.players.get(&id).map_or(0, |s| s.injury_days) } else { 0 };
            format!("The doctors say about {days} more days.")
        }
        (Venue::EstateAgent, _) => "They have just moved here and have seen four houses today. None of them has a garden.".into(),
        (_, Some((day, venue))) if before >= 0 => {
            const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
            format!("\"You will find me at {} most {} evenings.\"", here.town.venue_name(venue), DAYS[usize::from(day) % 7])
        }
        (_, Some(_)) => "They do not say much.".into(),
        (_, None) if here.clubs.contains(&out.club) => String::new(),
        (_, None) => format!("They are in town until {}.", day(around::leaving(&here.town, career.date))),
    };
    format!("{start} {more}").trim_end().to_string()
}

/// What somebody from another club says over a meal or on the golf course. Friends say more, and it is true.
fn confide(world: &World, career: &Career, who: Who) -> String {
    let trust = trust(world, career, who);
    if trust < FRIEND() {
        return match trust {
            ..=9 => "They are good company, but say nothing about their club.".into(),
            _ => "They are starting to trust you. For now they keep the club's business to themselves.".into(),
        };
    }
    let Some(club) = elsewhere(world, career, who).and_then(|c| world.club(c)) else { return String::new() };
    let state = |s: &str| format!("\"This stays between us,\" they say. {s}");
    let board = career.clubs.get(&club.id).map_or(50.0, |c| c.board_confidence);
    let for_sale = || world.squad(club.id).filter(|p| career.market.listed.contains(&p.id)).max_by_key(|p| (p.ability, p.id)).map(|p| p.person.full_name());
    state(&match who {
        Who::Player(id) => {
            let listed = if career.market.listed.contains(&id) { "The club has told them that they can go. " } else { "" };
            let ends = world.player(id).and_then(|p| p.contract.as_ref()).map_or_else(String::new, |c| format!("Their contract ends on {}. ", day(c.expires)));
            let answer =
                if market::would_talk(world, career, id) { "If your club called, they would listen." } else { "They do not see themselves at your club." };
            format!("{listed}{ends}{answer}")
        }
        Who::Staff(id) if world.staff.iter().any(|s| s.id == id && s.role == StaffRole::Manager) => {
            let job = match board {
                65.0.. => "The board is happy with them.",
                BOARD_DOUBTS.. => "The job is safe for now.",
                _ => "The board is losing patience, and they know it.",
            };
            let days = |id: Id| career.players.get(&id).map_or(0, |s| s.injury_days);
            let worst = world.squad(club.id).filter(|p| p.squad == SquadRole::Senior && days(p.id) >= 7).max_by_key(|p| (p.ability, p.id));
            let missing = worst.map_or_else(
                || "Nobody important is injured.".to_string(),
                |p| format!("They miss {}, who is out for about {} more days.", p.person.full_name(), days(p.id)),
            );
            format!("{job} {missing}")
        }
        Who::Owner(_) => match board {
            65.0.. => format!("They would not change their manager for anyone. {}", sale(for_sale())),
            BOARD_DOUBTS.. => format!("They are waiting to see what the manager does with the team. {}", sale(for_sale())),
            _ => "They are losing patience with their manager.".to_string(),
        },
        _ => sale(for_sale()),
    })
}

fn sale(listed: Option<String>) -> String {
    listed.map_or_else(|| "Nobody at the club is on the transfer list.".into(), |p| format!("{p} is for sale, if the price is right."))
}

/// A gamble: the player may like the idea, and their club may hear of it.
fn hint(world: &World, career: &mut Career, player: Id) -> String {
    let who = Who::Player(player);
    let name = player_name(world, player);
    let gain = 4 + i32::from(trust(world, career, who).max(0)) / 10;
    career.talk.shift_interest_boost(player, gain);
    let answer = if market::would_talk(world, career, player) {
        "They look at the door, and then ask what the training ground is like. They would listen."
    } else {
        "They laugh and change the subject. This is not the move they are waiting for."
    };
    let legal = chat::external_approach_legal(world, career, player);
    let heard = if legal { None } else { chat::tapping_up(world, career, player) };
    let end = match heard {
        Some(note) => note,
        None if legal => "Their contract is running out, so nobody can complain.".into(),
        None => "Nobody seems to have noticed.".into(),
    };
    format!("You say, as if by accident, that there may be a place for {name}. {answer} {end}")
}

/// What the fans of another town say about their own team. All of it is true.
fn their_pub(world: &World, career: &Career, here: &Here) -> String {
    let Some(club) = here.clubs.first().and_then(|c| world.club(*c)) else { return "It is a quiet evening.".into() };
    let mut parts = vec![format!("At {} they talk about {}.", here.town.venue_name(Venue::Pub), club.name)];
    let mut played: Vec<_> =
        career.season.fixtures.iter().filter(|f| f.home == club.id || f.away == club.id).filter_map(|f| Some((f, f.result.as_ref()?))).collect();
    played.sort_by_key(|(f, _)| (f.date, f.id));
    let last: Vec<_> = played.iter().rev().take(5).collect();
    let won = last.iter().filter(|(f, r)| if f.home == club.id { r.home_goals > r.away_goals } else { r.away_goals > r.home_goals }).count();
    if last.len() >= 3 {
        parts.push(format!("They have won {won} of the last {}.", last.len()));
    }
    parts.extend(opinions(world, career, club.id));
    let days = |id: Id| career.players.get(&id).map_or(0, |s| s.injury_days);
    if let Some(p) = world.squad(club.id).filter(|p| p.squad == SquadRole::Senior && days(p.id) >= 7).max_by_key(|p| (p.ability, p.id)) {
        parts.push(format!("They count the days until {} is fit again: about {}.", p.person.full_name(), days(p.id)));
    }
    parts.join(" ")
}

/// Whom the fans of a club like best and least.
fn opinions(world: &World, career: &Career, club: Id) -> Option<String> {
    let form = |p: &Id| career.players.get(p).filter(|s| s.apps >= 3).map(|s| s.rating_sum / f32::from(s.apps));
    let mut rated: Vec<(f32, Id)> = world.squad(club).filter_map(|p| Some((form(&p.id)?, p.id))).collect();
    rated.sort_by(|a, b| b.0.total_cmp(&a.0));
    let [best, .., worst] = rated.as_slice() else { return None };
    Some(format!("They would build the team around {}. They have had enough of {}.", player_name(world, best.1), player_name(world, worst.1)))
}

/// What managers and directors know about each other's jobs. All of it is true.
fn clubhouse(world: &World, career: &Career, nation: &str) -> String {
    let Some(mine) = world.club(career.club_id) else { return "The clubhouse is empty.".into() };
    let near = |id: Id| world.club(id).filter(|c| c.id != mine.id && c.nation == nation && world.competition(c.competition_id).is_some_and(|x| x.playable));
    let mut parts = Vec::new();
    let doubted = career
        .clubs
        .iter()
        .filter(|(_, s)| s.board_confidence < BOARD_DOUBTS)
        .filter_map(|(id, s)| {
            let club = near(*id)?;
            let manager = world.club_staff(*id).find(|m| m.role == StaffRole::Manager)?;
            Some((club.competition_id != mine.competition_id, s.board_confidence, club, manager))
        })
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.id.cmp(&b.2.id)));
    if let Some((_, _, club, manager)) = doubted {
        parts.push(format!("The board of {} is losing patience with {}.", club.name, manager.person.full_name()));
    }
    let opening =
        career.extra.jobs.openings.iter().filter(|o| o.closes >= career.date).filter_map(|o| Some((o.closes, near(o.club)?))).min_by_key(|(d, c)| (*d, c.id));
    if let Some((closes, club)) = opening {
        parts.push(format!("{} still have no manager and want one by {}.", club.name, day(closes)));
    }
    if parts.is_empty() {
        parts.push("The talk is about putting and the weather. No manager around here is in trouble.".into());
    }
    let doubts = career.clubs.get(&career.club_id).is_some_and(|c| c.board_confidence < BOARD_DOUBTS);
    if doubts && !career.seat.owner && nation == mine.nation {
        parts.push("Two of them stopped talking when you sat down.".into());
    }
    parts.join(" ")
}

/// A story in the local papers, from `reporter` or from whoever covers the club.
fn papers(world: &World, career: &mut Career, reporter: Option<Id>, text: &str, players: Vec<Id>) {
    let writer = reporter.or_else(|| whereabouts::club_press_pack(world, career).first().copied());
    let outlet = writer
        .and_then(|id| world.journalists.iter().find(|j| j.id == id))
        .and_then(|j| world.media_outlets.iter().find(|o| o.id == j.outlet_id))
        .map_or("The local paper", |o| o.name.as_str());
    let mut text = text.to_string();
    if let Some(first) = text.get(..1).map(str::to_uppercase) {
        text.replace_range(..1, &first);
    }
    news::press(world, career, outlet, &text, vec![career.club_id], players);
}
