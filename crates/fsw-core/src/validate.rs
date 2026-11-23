//! Consistency checks for a world, used by tests, the CLI and the editor.

use std::collections::{HashMap, HashSet};

use crate::model::*;

/// Returns a list of problems; an empty list means the world is consistent.
pub fn validate(world: &World) -> Vec<String> {
    let mut problems = Vec::new();
    let mut fail = |msg: String| problems.push(msg);

    let ids_unique = |name: &str, ids: Vec<Id>, fail: &mut dyn FnMut(String)| {
        let set: HashSet<Id> = ids.iter().copied().collect();
        if set.len() != ids.len() {
            fail(format!("duplicate {name} ids"));
        }
    };
    ids_unique("club", world.clubs.iter().map(|c| c.id).collect(), &mut fail);
    ids_unique("player", world.players.iter().map(|p| p.id).collect(), &mut fail);
    ids_unique("staff", world.staff.iter().map(|s| s.id).collect(), &mut fail);
    ids_unique("stadium", world.stadiums.iter().map(|s| s.id).collect(), &mut fail);

    let club_ids: HashSet<Id> = world.clubs.iter().map(|c| c.id).collect();
    let mut league_of: HashMap<Id, Id> = HashMap::new();
    for comp in world.competitions.iter().filter(|c| c.kind == CompetitionKind::League) {
        if let Some(size) = comp.size {
            if comp.club_ids.len() != usize::from(size) {
                fail(format!("{} has {} clubs, expected {size}", comp.name, comp.club_ids.len()));
            }
        }
        for id in &comp.club_ids {
            if league_of.insert(*id, comp.id).is_some() {
                fail(format!("club {id} is in more than one league"));
            }
        }
    }

    let mut names = HashSet::new();
    for club in &world.clubs {
        if !names.insert(club.name.as_str()) {
            fail(format!("duplicate club name {}", club.name));
        }

        if league_of.get(&club.id) != Some(&club.competition_id) {
            fail(format!("{} is not listed in its league", club.name));
        }
        if let Some(comp) = world.competition(club.competition_id) {
            if comp.tier != Some(club.tier) {
                fail(format!("{} tier does not match its league", club.name));
            }
        }
        match world.stadium(club.stadium_id) {
            None => fail(format!("{} has no stadium", club.name)),
            _ => {}
        }
        if world.owner(club.owner_id).is_none() {
            fail(format!("{} has no owner", club.name));
        }
        for r in &club.rival_ids {
            if !club_ids.contains(r) || *r == club.id {
                fail(format!("{} has an invalid rival", club.name));
            }
        }
        let squad: Vec<&Player> = world.squad(club.id).filter(|p| p.squad == SquadRole::Senior).collect();
        if squad.iter().filter(|p| p.position == Position::GK).count() < 2 {
            fail(format!("{} has fewer than two senior goalkeepers", club.name));
        }
        if squad.len() < 18 {
            fail(format!("{} has only {} senior players", club.name, squad.len()));
        }
        if !world.club_staff(club.id).any(|s| s.role == StaffRole::Manager) {
            fail(format!("{} has no manager", club.name));
        }
    }

    for p in &world.players {
        if let Some(c) = p.club_id {
            if !club_ids.contains(&c) {
                fail(format!("player {} belongs to a missing club", p.id));
            }
        }
        if p.hidden.potential < p.ability {
            fail(format!("player {} has potential below ability", p.id));
        }
    }
    crate::database::check(world, &mut problems);
    problems
}
