//! The relationship graph: how one person feels about another.
//!
//! Each direction (a about b) has trust, respect and rivalry from -100 to
//! 100. The starting point is worked out from the world (same club, rivals,
//! a player's mood, the board's confidence, an agent's honesty) and only the
//! changes since are stored, so the graph costs nothing until people meet.

use serde::{Deserialize, Serialize};

use super::{club_of, Who};
use crate::career::Career;
use crate::model::World;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rel {
    pub trust: i8,
    pub respect: i8,
    pub rivalry: i8,
}

impl Rel {
    fn plus(self, o: Rel) -> Rel {
        let c = |a: i8, b: i8| (i32::from(a) + i32::from(b)).clamp(-100, 100) as i8;
        Rel { trust: c(self.trust, o.trust), respect: c(self.respect, o.respect), rivalry: c(self.rivalry, o.rivalry) }
    }
}

fn key(a: Who, b: Who) -> String {
    format!("{}>{}", a.key(), b.key())
}

/// How `a` feels about `b` now.
pub fn get(world: &World, career: &Career, a: Who, b: Who) -> Rel {
    let base = baseline(world, career, a, b);
    match career.talk.rels.get(&key(a, b)) {
        Some(d) => base.plus(*d),
        None => base,
    }
}

/// Changes how `a` feels about `b`; each change is capped at 25 points.
pub fn adjust(career: &mut Career, a: Who, b: Who, trust: i32, respect: i32, rivalry: i32) {
    let c = |v: i32| v.clamp(-25, 25) as i8;
    let e = career.talk.rels.entry(key(a, b)).or_default();
    *e = e.plus(Rel { trust: c(trust), respect: c(respect), rivalry: c(rivalry) });
}

/// Everyone who has gained at least so much trust in the player.
pub fn warmed_to_user(career: &Career, trust: i8) -> Vec<Who> {
    let end = format!(">{}", Who::User.key());
    career.talk.rels.iter().filter(|(_, r)| r.trust >= trust).filter_map(|(k, _)| super::memory::parse_key(k.strip_suffix(&end)?)).collect()
}

fn baseline(world: &World, career: &Career, a: Who, b: Who) -> Rel {
    let (ca, cb) = (club_of(world, career, a), club_of(world, career, b));
    let mut r = Rel::default();
    if ca.is_some() && ca == cb {
        r.trust = 15;
        r.respect = 15;
    } else if let (Some(x), Some(y)) = (ca, cb) {
        if world.club(x).is_some_and(|c| c.rival_ids.contains(&y)) {
            r.rivalry = 40;
            r.trust = -10;
        }
    }
    if b == Who::User {
        let conf = career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0);
        match a {
            Who::Player(i) if ca == Some(career.club_id) => {
                r.trust = (10 + i32::from(career.talk.mood(i)) / 3) as i8;
            }
            Who::Owner(_) if ca == Some(career.club_id) => {
                r.trust = (conf - 50.0).round() as i8;
                r.respect = ((conf - 40.0) / 2.0).round() as i8;
            }
            Who::Agent(i) => {
                let honesty = world.agents.iter().find(|x| x.id == i).map(|x| i32::from(x.personality.honesty)).unwrap_or(50);
                r.trust = ((honesty - 50) / 3) as i8;
            }
            Who::Journalist(_) => {
                let rep = world.club(career.club_id).map(|c| i32::from(c.reputation)).unwrap_or(50);
                r.respect = ((rep - 50) / 2) as i8;
            }
            _ => {}
        }
    }
    r
}
