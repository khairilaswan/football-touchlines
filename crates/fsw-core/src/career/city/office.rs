//! The player's own office at the club. As with the home, the page draws the
//! room and its furniture (`src/home`), and the save keeps what the player
//! picked. How large the room is follows the level of the club's office.

use serde::{Deserialize, Serialize};

use super::home::{self, Cup, HomeLook};
use super::{of_club, Style};
use crate::career::{agenda, facilities, Career};
use crate::model::{Id, Kit, World};

/// The office at one club, once the player has changed something in it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Office {
    pub club: Id,
    /// Of the room that the furniture was put into.
    pub level: u8,
    pub look: HomeLook,
}

#[derive(Debug, Clone, Serialize)]
pub struct OfficeView {
    pub club_id: Id,
    pub club: String,
    pub kit: Kit,
    /// 1 to 5.
    pub level: u8,
    /// The level when the player last changed something. A bigger room takes the furniture along.
    pub made_for: u8,
    pub city: String,
    pub seed: u32,
    pub style: Style,
    pub minute: u16,
    /// What this club won with the player there, oldest first.
    pub cups: Vec<Cup>,
    /// `None` until the player changes something.
    pub look: Option<HomeLook>,
}

pub fn view(world: &World, career: &Career) -> Result<OfficeView, String> {
    let club = world.club(career.club_id).ok_or("You need a club to have an office.")?;
    let town = of_club(world, club.id);
    let level = facilities::level(career, facilities::Kind::Office).clamp(1, 5);
    let own = career.city.office.as_ref().filter(|o| o.club == club.id);
    Ok(OfficeView {
        club_id: club.id,
        club: club.name.clone(),
        kit: club.home_kit.clone(),
        level,
        made_for: own.map_or(level, |o| o.level),
        seed: town.as_ref().map_or(club.id, |t| t.seed()),
        style: town.as_ref().map_or(Style::British, |t| t.style),
        city: town.map_or_else(String::new, |t| t.name),
        minute: agenda::minute(career),
        cups: home::cups(world, career).filter(|(winner, _)| *winner == club.id).map(|(_, cup)| cup).collect(),
        look: own.map(|o| o.look.clone()),
    })
}

/// Keeps the look of the office. `None` puts it back as it was on the first day.
pub fn decorate(world: &World, career: &mut Career, look: Option<HomeLook>) -> Result<OfficeView, String> {
    look.as_ref().map_or(Ok(()), HomeLook::sound)?;
    let OfficeView { club_id, level, .. } = view(world, career)?;
    career.city.office = look.map(|look| Office { club: club_id, level, look });
    view(world, career)
}
