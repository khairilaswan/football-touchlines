//! The talking world (phase 3): who knows what (facts and the Johari rules),
//! how people feel about each other (the relationship graph), and
//! conversations with NPCs.
//!
//! Everything here is deterministic and works with AI switched off. A
//! language model, when one is configured, only words the replies: the
//! numbers and what a conversation is allowed to change are decided here.

pub mod actions;
pub mod cards;
pub mod chat;
pub mod comms;
pub mod early;
pub mod events;
pub mod facts;
pub mod fresh;
pub mod grounding;
pub mod initiative;
pub mod life;
pub mod life_tune;
pub mod memory;
pub mod mentions;
pub mod negotiate;
pub mod press;
pub mod prompt;
pub mod relations;
pub mod room;
pub mod speech;
pub mod verdict;
pub mod voice;
pub mod whereabouts;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::career::Career;
use crate::model::{Id, StaffRole, World};

pub use facts::{Fact, Group, Knows, Scope, Topic, Truth};
pub use relations::Rel;

/// A person in the world. The career's own seat is [`Who::User`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Who {
    User,
    Player(Id),
    Staff(Id),
    Owner(Id),
    Agent(Id),
    Journalist(Id),
    Referee(Id),
}

impl Who {
    pub fn key(&self) -> String {
        match self {
            Who::User => "user".into(),
            Who::Player(i) => format!("player:{i}"),
            Who::Staff(i) => format!("staff:{i}"),
            Who::Owner(i) => format!("owner:{i}"),
            Who::Agent(i) => format!("agent:{i}"),
            Who::Journalist(i) => format!("journalist:{i}"),
            Who::Referee(i) => format!("referee:{i}"),
        }
    }
}

/// Talking-world state saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Talk {
    #[serde(default)]
    pub facts: Vec<Fact>,
    #[serde(default)]
    pub next_fact: u32,
    /// Changes to how one person feels about another, keyed "a>b". The
    /// starting point comes from the world (see [`relations::get`]).
    #[serde(default)]
    pub rels: BTreeMap<String, Rel>,
    /// Happiness of the players at the career's club, -100 to 100.
    #[serde(default)]
    pub moods: BTreeMap<Id, i8>,
    #[serde(default)]
    pub conversations: Vec<chat::Conversation>,
    #[serde(default)]
    pub next_conv: u32,
    /// Wage concession (percent) an agent agreed to in talks this season.
    #[serde(default)]
    pub softening: BTreeMap<Id, u8>,
    /// Promises of playing time: player id to (his apps, the club's games) when promised.
    #[serde(default)]
    pub promises: BTreeMap<Id, (u16, u16)>,
    /// The fixture whose press conference is on offer.
    #[serde(default)]
    pub press_due: Option<u32>,
    /// Where the player is, who asked for a word, promises made, public posts.
    #[serde(default)]
    pub comms: comms::Comms,
    /// Contract talks.
    #[serde(default)]
    pub negotiations: Vec<negotiate::Negotiation>,
    #[serde(default)]
    pub next_neg: u32,
    /// Bonuses agreed in contract talks by older saves. New contracts keep
    /// their bonuses in `Contract::terms`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contract_extras: BTreeMap<Id, negotiate::Package>,
    /// What people remember (see [`memory`]).
    #[serde(default)]
    pub memory: memory::Memories,
    /// What people do in their own time, and requests held back (see [`life`]).
    #[serde(default)]
    pub life: life::Life,
    /// What the manager has told the press (see [`press`]).
    #[serde(default)]
    pub press: press::Book,
    /// Lasting happiness from talks with the manager, per player (the AI
    /// verdict's "happiness"; fades weekly, see [`verdict`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub glow: BTreeMap<Id, i8>,
    /// Whether someone counts the manager among their favoured (1) or
    /// disliked (-1) personnel, keyed by [`Who::key`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub regard: BTreeMap<String, i8>,
}

impl Talk {
    /// 1 when `who` counts the manager among their favoured personnel, -1
    /// when among the disliked, 0 otherwise.
    pub fn regard_of(&self, who: Who) -> i8 {
        self.regard.get(&who.key()).copied().unwrap_or(0)
    }

    pub fn mood(&self, player: Id) -> i8 {
        self.moods.get(&player).copied().unwrap_or(0)
    }

    pub fn shift_mood(&mut self, player: Id, delta: i32) {
        let m = (i32::from(self.mood(player)) + delta).clamp(-100, 100) as i8;
        self.moods.insert(player, m);
    }
}

/// "20 Nov" for player-facing text.
pub fn day_text(d: crate::date::Date) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {}", d.day, MONTHS[usize::from(d.month.clamp(1, 12)) - 1])
}

/// A person's display name.
pub fn name(world: &World, career: &Career, who: Who) -> String {
    match who {
        Who::User => Some(user_title(world, career)),
        Who::Player(i) => world.player(i).map(|p| p.person.full_name()),
        Who::Staff(i) => world.staff.iter().find(|s| s.id == i).map(|s| s.person.full_name()),
        Who::Owner(i) => world.owner(i).map(|o| o.person.full_name()),
        Who::Agent(i) => world.agents.iter().find(|a| a.id == i).map(|a| a.person.full_name()),
        Who::Journalist(i) => world.journalists.iter().find(|j| j.id == i).map(|j| j.person.full_name()),
        Who::Referee(i) => world.referees.iter().find(|r| r.id == i).map(|r| r.person.full_name()),
    }
    .unwrap_or_else(|| "someone".into())
}

/// "the Swindon FC manager", "the Swindon FC owner and manager".
pub fn user_title(world: &World, career: &Career) -> String {
    let club = world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("club");
    if let Some(person) = career.seat.person {
        let me = name(world, career, person.who());
        return match person {
            crate::career::roles::PersonSeat::Staff { job, .. } => format!("{me}, {club} {}", job.title().to_lowercase()),
            crate::career::roles::PersonSeat::Footballer { .. } => format!("{me} of {club}"),
            crate::career::roles::PersonSeat::Agent { .. } => format!("{me}, the agent"),
            crate::career::roles::PersonSeat::Journalist { .. } => format!("{me}, the reporter"),
        };
    }
    let role = match (career.seat.owner, career.seat.director, career.seat.manager) {
        (true, _, true) => "owner and manager",
        (true, true, false) => "owner and director of football",
        (true, false, false) => "owner",
        (false, true, false) => "director of football",
        _ => "manager",
    };
    match career.profile.name() {
        Some(me) => format!("{me}, the {club} {role}"),
        None => format!("the {club} {role}"),
    }
}

/// The club a person belongs to, if any.
pub fn club_of(world: &World, career: &Career, who: Who) -> Option<Id> {
    match who {
        Who::User => Some(career.club_id),
        Who::Player(i) => world.player(i).and_then(|p| p.club_id),
        Who::Staff(i) => world.staff.iter().find(|s| s.id == i).and_then(|s| s.club_id),
        Who::Owner(i) => world.clubs.iter().find(|c| c.owner_id == i).map(|c| c.id),
        _ => None,
    }
}

/// A short job description: "striker at Swindon FC", "agent at Northgate Sports".
pub fn role_text(world: &World, career: &Career, who: Who) -> String {
    let club_name = |c: Option<Id>| c.and_then(|c| world.club(c)).map(|c| c.name.clone());
    match who {
        Who::User => user_title(world, career),
        Who::Player(i) => match world.player(i) {
            Some(p) => {
                let pos = position_word(p.position);
                match club_name(p.club_id) {
                    Some(c) => format!("{pos} at {c}"),
                    None => format!("{pos} without a club"),
                }
            }
            None => "player".into(),
        },
        Who::Staff(i) => match world.staff.iter().find(|s| s.id == i) {
            Some(s) => format!("{} at {}", staff_word(s.role), club_name(s.club_id).unwrap_or_else(|| "no club".into())),
            None => "coach".into(),
        },
        Who::Owner(i) => format!("owner of {}", club_name(club_of(world, career, Who::Owner(i))).unwrap_or_else(|| "a club".into())),
        Who::Agent(i) => {
            let agency = world.agents.iter().find(|a| a.id == i).and_then(|a| world.agencies.iter().find(|g| g.id == a.agency_id)).map(|g| g.name.clone());
            format!("players' agent at {}", agency.unwrap_or_else(|| "a small agency".into()))
        }
        Who::Journalist(i) => {
            let outlet =
                world.journalists.iter().find(|j| j.id == i).and_then(|j| world.media_outlets.iter().find(|o| o.id == j.outlet_id)).map(|o| o.name.clone());
            format!("football reporter for {}", outlet.unwrap_or_else(|| "a local paper".into()))
        }
        Who::Referee(_) => "referee".into(),
    }
}

pub fn position_word(p: crate::model::Position) -> &'static str {
    use crate::model::Position::*;
    match p {
        GK => "goalkeeper",
        RB | LB => "full-back",
        CB => "centre-back",
        DM => "defensive midfielder",
        CM => "midfielder",
        AM => "attacking midfielder",
        RW | LW => "winger",
        ST => "striker",
    }
}

pub fn staff_word(r: StaffRole) -> String {
    r.title().to_lowercase()
}
