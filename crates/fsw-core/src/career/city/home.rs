//! The inside of the player's own home. The page draws the floor plans, the
//! colours and the furniture (`src/home`), and the save only keeps what the
//! player picked. It costs nothing and changes nothing in the career.

use serde::{Deserialize, Serialize};

use super::{day, of_club, HomeKind, Style};
use crate::career::{agenda, Career};
use crate::model::{Id, Kit, World};

/// More than fits into the largest home.
const MOST_PIECES: usize = 80;
const MOST_ROOMS: usize = 12;
/// No plan reaches further from its middle, in metres.
const REACH: f32 = 20.0;

/// What the player picked. Numbers are places in the lists of the page.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HomeLook {
    pub rooms: Vec<RoomLook>,
    /// Colour of the cupboards, and of the worktop.
    pub kitchen: [u8; 2],
    pub pieces: Vec<Piece>,
}

impl HomeLook {
    /// Whether the save can keep this. What the names and numbers mean is up to the page.
    pub(super) fn sound(&self) -> Result<(), String> {
        let name = |s: &str| !s.is_empty() && s.len() <= 24 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
        let place = |v: f32| v.is_finite() && v.abs() <= REACH;
        if self.pieces.len() > MOST_PIECES || self.rooms.len() > MOST_ROOMS {
            return Err("There is no room for that much.".into());
        }
        if !self.rooms.iter().all(|r| name(&r.room)) || !self.pieces.iter().all(|p| name(&p.kind) && place(p.x) && place(p.z) && p.turn < 8) {
            return Err("That does not fit in here.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RoomLook {
    pub room: String,
    pub paint: u8,
    pub floor: u8,
    /// The finish of its main wall.
    pub feature: u8,
    pub curtain: u8,
}

/// A piece of furniture. `x` and `z` are metres from the middle of the home, and `turn` counts eighths of a turn.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Piece {
    pub id: u16,
    pub kind: String,
    pub x: f32,
    pub z: f32,
    pub turn: u8,
    /// Colour of the cloth or paint, and of the wood or metal.
    pub tint: u8,
    pub tone: u8,
}

/// The flat that the club arranged in one city, once the player has changed something in it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Flat {
    pub city: String,
    pub look: HomeLook,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Cup {
    pub year: i32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HomeView {
    /// `None` is the flat that the club arranged.
    pub kind: Option<HomeKind>,
    pub title: &'static str,
    pub city: String,
    /// How the player holds it, "Rented until 3 May 2027.", or how they can get it.
    pub held: String,
    pub seed: u32,
    pub size: u8,
    pub economy: u8,
    pub style: Style,
    pub minute: u16,
    pub club: String,
    pub kit: Kit,
    /// Everything that the player's clubs won with the player there, oldest first.
    pub cups: Vec<Cup>,
    /// `None` until the player changes something.
    pub look: Option<HomeLook>,
}

/// Everything that the player's clubs won with the player there, oldest first, and which club it was.
pub(super) fn cups<'a>(world: &'a World, career: &'a Career) -> impl Iterator<Item = (Id, Cup)> + 'a {
    career.history.iter().flat_map(move |r| {
        // Older saves do not say whose season it was.
        let mine = if r.user_club == 0 { career.club_id } else { r.user_club };
        r.champions
            .iter()
            .chain(&r.cup_winners)
            .filter(move |(_, winner)| *winner == mine)
            .map(move |(comp, _)| (mine, Cup { year: r.year, name: world.competition(*comp).map(|c| c.name.clone()).unwrap_or_default() }))
    })
}

/// The home that the player lives in now. With `listed`, one of that kind that the agent has, as it is on
/// the day the player moves in. To look at one is free, and no time passes.
pub fn view(world: &World, career: &Career, listed: Option<HomeKind>) -> Result<HomeView, String> {
    let (Some(town), Some(club)) = (of_club(world, career.club_id), world.club(career.club_id)) else {
        return Err("You need a club to have a home in its city.".into());
    };
    let own = super::home(world, career);
    let kind = listed.or(own.map(|h| h.kind));
    let (held, look) = match (own, kind) {
        // The next contract for the same home moves no furniture.
        (Some(h), Some(k)) if h.kind == k => {
            (h.lease_ends.map_or_else(|| format!("Yours since {}.", day(h.since)), |d| format!("Rented until {}.", day(d))), h.look.clone())
        }
        (_, Some(k)) => (if k.rented_out() { "To rent or to buy." } else { "For sale." }.into(), None),
        (_, None) => ("Arranged by the club.".into(), career.city.flat.as_ref().filter(|f| f.city == town.key).map(|f| f.look.clone())),
    };
    Ok(HomeView {
        kind,
        title: kind.map_or("Club flat", HomeKind::title),
        held,
        seed: town.seed(),
        size: town.size,
        economy: town.economy,
        style: town.style,
        minute: agenda::minute(career),
        club: club.name.clone(),
        kit: club.home_kit.clone(),
        cups: cups(world, career).map(|(_, cup)| cup).collect(),
        look,
        city: town.name,
    })
}

/// Keeps the look of the home that the player lives in now. `None` puts it back as it was on the first day.
pub fn decorate(world: &World, career: &mut Career, look: Option<HomeLook>) -> Result<HomeView, String> {
    look.as_ref().map_or(Ok(()), HomeLook::sound)?;
    let town = of_club(world, career.club_id).ok_or("You need a club to have a home in its city.")?;
    match career.city.homes.iter_mut().find(|h| h.city == town.key) {
        Some(h) => h.look = look,
        None => career.city.flat = look.map(|look| Flat { city: town.key, look }),
    }
    view(world, career, None)
}
