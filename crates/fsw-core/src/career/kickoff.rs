//! What a club should have when a career starts or a game is loaded: the
//! player standing as the owner when they own the club, a full board, an
//! academy with youngsters in it and a summer of friendlies. Every step does
//! nothing when the club already has what it needs, so it is safe to run on
//! every load.

use crate::model::{Id, World};
use crate::pack::Pack;

use super::Career;

/// What `prepare` added, for messages and tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prepared {
    pub owner_renamed: bool,
    pub board: Vec<Id>,
    pub academy: Vec<Id>,
    pub friendlies: usize,
}

/// Runs every start-of-game step for the player's club.
pub fn prepare(world: &mut World, career: &mut Career, pack: &Pack) -> Prepared {
    let mut out = Prepared::default();
    if !career.seat.at_club() || career.seat.person.is_some() || career.sacked {
        return out;
    }
    out.owner_renamed = sync_owner(world, career);
    out.board = fill_board(world, career, pack);
    out.academy = super::academy::top_up(world, career, pack);
    out.friendlies = super::extra::preseason::at_start(world, career);
    out
}

/// What a loaded save still needs: the owner record named after the player
/// and, for saves from before clubs had boards, a board. Nothing else: the
/// academy is filled when a career starts, so reloading never brings in new
/// youngsters, and a board that has lost members is not refilled by a load.
pub fn prepare_loaded(world: &mut World, career: &mut Career, pack: &Pack) -> Prepared {
    let mut out = Prepared::default();
    if !career.seat.at_club() || career.seat.person.is_some() || career.sacked {
        return out;
    }
    out.owner_renamed = sync_owner(world, career);
    if world.club_board(career.club_id).next().is_none() {
        out.board = fill_board(world, career, pack);
    }
    out
}

/// When the player owns the club, the club's owner record is the player:
/// it takes the player's name, birthday and nationality, so Club Info, Club
/// business and everyone in the game name the player as the owner. Returns
/// true if anything changed.
pub fn sync_owner(world: &mut World, career: &Career) -> bool {
    if !career.seat.owner {
        return false;
    }
    let p = &career.profile;
    if p.first_name.trim().is_empty() || p.last_name.trim().is_empty() {
        return false;
    }
    let Some(owner_id) = world.club(career.club_id).map(|c| c.owner_id) else { return false };
    let Some(o) = world.owners.iter_mut().find(|o| o.id == owner_id) else { return false };
    let person = &mut o.person;
    let (first, last) = (p.first_name.trim().to_string(), p.last_name.trim().to_string());
    let mut changed = false;
    if person.first_name != first || person.last_name != last {
        person.first_name = first;
        person.last_name = last;
        person.aliases.clear();
        person.identity.known_as = None;
        person.identity.nickname = None;
        person.identity.legal_name = None;
        person.identity.middle_name = None;
        person.identity.preferred_name = None;
        changed = true;
    }
    if let Some(b) = p.birth_date.filter(|b| *b != person.birth_date) {
        person.birth_date = b;
        changed = true;
    }
    if !p.nationality.is_empty() && p.nationality != person.nationality {
        person.nationality = p.nationality.clone();
        changed = true;
    }
    changed
}

/// Fills empty seats on the club's board and tells the player who joined.
fn fill_board(world: &mut World, career: &mut Career, pack: &Pack) -> Vec<Id> {
    let club = career.club_id;
    let joined = crate::worldgen::top_up_board(pack, world, world.meta.seed ^ u64::from(career.date.year as u32), club);
    if joined.is_empty() {
        return joined;
    }
    let names: Vec<String> = joined
        .iter()
        .filter_map(|id| world.staff.iter().find(|s| s.id == *id))
        .map(|s| format!("{} ({})", s.person.full_name(), s.role.title().to_lowercase()))
        .collect();
    let chair = if career.seat.owner { "you chair it as the owner" } else { "the owner chairs it" };
    career.message(
        "Club secretary",
        "The board",
        format!(
            "The club's board now has every seat filled: {}. {chair}. They sit in on board meetings, you can talk to any of them, and you will find them under Club info.",
            names.join(", ")
        ),
    );
    joined
}
