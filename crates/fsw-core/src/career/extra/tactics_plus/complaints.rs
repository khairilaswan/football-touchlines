//! Players who are unhappy with their role. A player kept in a role he
//! dislikes, or one that wastes what he is good at, asks to talk about
//! his role; if nothing changes he says so in a cryptic Kickfeed post, and
//! he brings it up when the manager chats with him.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
use crate::career::Career;
use crate::model::{Id, World};
use crate::tactics::roles::{dislikes, role_rating, roles_for};
use crate::tactics::Role;
use crate::talk::comms::Subject;
use crate::talk::initiative::{ask, Ask};
use crate::talk::Who;

crate::knobs! {
    KNOBS in "roles.complaints", group "people", section "Players unhappy with their role";
    /// League matches in the role before a player complains.
    pub AFTER_APPS: u16 = 3 => [1, 15];
    /// How much better (1 to 100) another role must suit him for him to feel wasted.
    pub WASTED_GAP: u8 = 12 => [1, 40];
    /// Days between one player's complaints.
    pub GAP_DAYS: i64 = 28 => [7, 180];
    /// Days after asking to talk before he goes public on Kickfeed.
    pub PUBLIC_AFTER: i64 = 14 => [1, 60];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Complaint {
    pub role: Role,
    pub wants: Role,
    pub since: crate::date::Date,
    /// He has said it on Kickfeed.
    pub public: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Complaints {
    pub players: BTreeMap<Id, Complaint>,
}

/// The role a player is unhappy in, and the one he wants, if any.
pub fn unhappy(world: &World, career: &Career, id: Id, role: Role) -> Option<Role> {
    let p = world.player(id)?;
    let apps = career.extra.tactics_plus.stats.players.get(&id).and_then(|pr| pr.roles.iter().find(|(r, _)| *r == role)).map(|(_, l)| l.apps).unwrap_or(0);
    if apps < AFTER_APPS() {
        return None;
    }
    let best = roles_for(p.position).into_iter().filter(|r| *r != role).max_by_key(|r| role_rating(p, *r))?;
    let wasted = role_rating(p, best) >= role_rating(p, role).saturating_add(WASTED_GAP());
    let liked = p.record.preferred_roles.first().copied();
    if dislikes(p).contains(&role) {
        return Some(liked.unwrap_or(best));
    }
    if wasted {
        return Some(liked.filter(|l| *l != role).unwrap_or(best));
    }
    None
}

/// On Mondays.
pub fn weekly(world: &World, career: &mut Career) {
    let today = career.date;
    let now: Vec<(Id, Role)> = crate::career::training::current_roles(career).into_iter().map(|(id, _, ip, _)| (id, ip)).collect();
    // Moved to a role he likes: the complaint is over.
    career.extra.tactics_plus.complaints.players.retain(|id, c| now.iter().any(|(i, r)| i == id && *r == c.role) || c.since.days_until(today) < 60);
    for (id, role) in now {
        let Some(wants) = unhappy(world, career, id, role) else { continue };
        let name = world.player(id).map(|p| p.person.first_name.clone()).unwrap_or_default();
        let existing = career.extra.tactics_plus.complaints.players.get(&id).cloned();
        match existing {
            Some(c) if c.role == role && !c.public && c.since.days_until(today) >= PUBLIC_AFTER() => {
                let lines = [
                    "Football is simple when you play where you're best. Just saying. 🤔",
                    "Some days you just want to play your game. 🤷",
                    "Know your strengths. Not everyone does. 🤐",
                ];
                let text = lines[(id as usize + today.day as usize) % lines.len()];
                let d = Draft::new(Author::Player(id), PostKind::Cryptic, Tone::Cryptic, text, 3).topic("role-complaint");
                kickfeed::publish(world, career, d);
                if let Some(c) = career.extra.tactics_plus.complaints.players.get_mut(&id) {
                    c.public = true;
                }
            }
            Some(c) if c.role == role || c.since.days_until(today) < GAP_DAYS() => {}
            _ => {
                let reason = format!(
                    "{name} wants a word about his role: he does not feel he is a {} and would rather play as a {}.",
                    role.info().name.to_lowercase(),
                    wants.info().name.to_lowercase()
                );
                ask(world, career, Ask::new(Who::Player(id), Subject::Tactics, &reason, format!("role-complaint-{id}-{}", today.to_days())));
                career.extra.tactics_plus.complaints.players.insert(id, Complaint { role, wants, since: today, public: false });
            }
        }
    }
}

/// A line for the player's chat persona, when he is unhappy with his role.
pub fn persona_line(world: &World, career: &Career, id: Id) -> Option<String> {
    let c = career.extra.tactics_plus.complaints.players.get(&id)?;
    let _ = world;
    Some(format!(
        "You are unhappy playing as a {}: you think you are wasted there and want to play as a {}. Bring it up if the talk turns to football.",
        c.role.info().name.to_lowercase(),
        c.wants.info().name.to_lowercase()
    ))
}
