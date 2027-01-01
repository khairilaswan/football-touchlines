//! What the club puts up in its press room: the board behind the manager
//! with the crest and the sponsors of the day. For the 3D view only, nothing
//! in the game depends on it.

use serde::Serialize;

use super::{Career, MatchBrand};
use crate::matchsim::SheetKit;
use crate::model::{Id, World};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PressBoard {
    pub club_id: Id,
    pub name: String,
    /// 1 to 100. A bigger club has a better room, and more people in it.
    pub reputation: u8,
    pub kit_primary: String,
    pub kit_secondary: String,
    pub kit: SheetKit,
    pub brand: Option<MatchBrand>,
}

/// `None` for a career without a club.
pub fn view(world: &World, career: &Career) -> Option<PressBoard> {
    let club = world.club(career.club_id)?;
    Some(PressBoard {
        club_id: club.id,
        name: club.name.clone(),
        reputation: club.reputation,
        kit_primary: club.home_kit.primary.clone(),
        kit_secondary: club.home_kit.secondary.clone(),
        kit: SheetKit::of(&club.home_kit, &super::kit_design::keeper(club), crate::model::crest_seed32(club.crest_seed)),
        brand: MatchBrand::of(world, career, club.id, career.date),
    })
}
