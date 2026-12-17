//! Club money follows each nation's football economy.
//!
//! A nation's money scale is its top division's television money against
//! the richest top division in the world (1.0). Wages, ticket prices and
//! commercial income are all multiplied by the scale raised to a power, so
//! a Nigerian club neither pays English wages nor earns English gate and
//! shirt money. The default power, 0.57, is what the real-world database's
//! own wages show: across its 62 top divisions, the average senior wage
//! against the game's ability-based going rate follows the scale to the
//! power 0.57 (with a factor of 1.0 at the top).
//!
//! The same rule works for a generated world (whose leagues' television
//! money is set from their strength) and for a real database (whose
//! leagues carry their own figures).


use std::collections::HashMap;

use crate::model::{CompetitionKind, Id, World};

crate::knobs! {
    KNOBS in "economy", group "finance", section "National money scale";
    /// Wages follow the nation's money scale to this power.
    pub WAGE_EXP: f64 = 0.57;
    /// Normal ticket prices follow the nation's money scale to this power.
    pub TICKET_EXP: f64 = 0.57;
    /// Commercial income follows the nation's money scale to this power.
    pub COMMERCIAL_EXP: f64 = 0.57;
    /// The smallest scale any nation is given.
    pub FLOOR: f64 = 0.002;
}

/// Every nation's money scale, worked out once for a pass over many clubs.
pub struct Scales {
    by_nation: HashMap<String, f64>,
}

impl Scales {
    pub fn new(world: &World) -> Self {
        // Each nation's top division's TV money per club per week.
        let mut top: HashMap<&str, i64> = HashMap::new();
        for c in world.competitions.iter().filter(|c| c.kind == CompetitionKind::League && c.tier == Some(1)) {
            let tv = c.record.money.tv_weekly.unwrap_or(super::TV_WEEKLY()[0]).max(0);
            let e = top.entry(c.nation.as_str()).or_insert(0);
            *e = (*e).max(tv);
        }
        let richest = top.values().copied().max().unwrap_or(0).max(1) as f64;
        let by_nation = top.into_iter().map(|(n, tv)| (n.to_string(), (tv as f64 / richest).clamp(FLOOR(), 1.0))).collect();
        Scales { by_nation }
    }

    /// A nation's money scale (1.0 for the richest; 1.0 when unknown).
    pub fn nation(&self, code: &str) -> f64 {
        self.by_nation.get(code).copied().unwrap_or(1.0)
    }

    pub fn club(&self, world: &World, club: Id) -> f64 {
        world.club(club).map(|c| self.nation(&c.nation)).unwrap_or(1.0)
    }

    pub fn wage_factor(&self, nation: &str) -> f64 {
        self.nation(nation).powf(WAGE_EXP())
    }

    pub fn ticket_factor(&self, nation: &str) -> f64 {
        self.nation(nation).powf(TICKET_EXP())
    }

    pub fn commercial_factor(&self, nation: &str) -> f64 {
        self.nation(nation).powf(COMMERCIAL_EXP())
    }
}

fn round50(w: f64) -> i64 {
    ((w / 50.0).round() as i64 * 50).max(50)
}

fn club_nation(world: &World, club: Id) -> &str {
    world.club(club).map(|c| c.nation.as_str()).unwrap_or("")
}

/// The going weekly wage for a player of this ability at a club of this
/// tier in this club's nation.
pub fn going_wage(world: &World, club: Id, tier: u8, ability: u8) -> i64 {
    going_wage_with(&Scales::new(world), club_nation(world, club), tier, ability)
}

/// As [`going_wage`], with the scales already worked out.
pub fn going_wage_with(scales: &Scales, nation: &str, tier: u8, ability: u8) -> i64 {
    round50(crate::worldgen::wage_for(tier, ability) as f64 * scales.wage_factor(nation))
}

/// A wage worked out on the game's base scale, moved to this club's nation.
pub fn local_wage(world: &World, club: Id, base_weekly: i64) -> i64 {
    round50(base_weekly as f64 * Scales::new(world).wage_factor(club_nation(world, club)))
}

/// The normal ticket price at a club: its division's base price in its
/// nation's money.
pub fn normal_ticket(world: &World, club: Id) -> i64 {
    let Some(c) = world.club(club) else { return super::BASE_TICKET()[2] };
    normal_ticket_with(&Scales::new(world), &c.nation, c.tier)
}

pub fn normal_ticket_with(scales: &Scales, nation: &str, tier: u8) -> i64 {
    let base = super::BASE_TICKET()[crate::worldgen::tier_index(tier)] as f64;
    ((base * scales.ticket_factor(nation)).round() as i64).max(1)
}

/// The commercial income multiplier for a club's nation.
pub fn commercial_factor(world: &World, club: &crate::model::Club) -> f64 {
    Scales::new(world).commercial_factor(&club.nation)
}

/// A league's TV money per club per week: its own figure, or the tier's
/// default in its nation's money.
pub fn tv_weekly(world: &World, competition: Id) -> i64 {
    let Some(k) = world.competition(competition) else { return 0 };
    let t = crate::worldgen::tier_index(k.tier.unwrap_or(5));
    k.record.money.tv_weekly.unwrap_or_else(|| (super::TV_WEEKLY()[t] as f64 * Scales::new(world).nation(&k.nation)).round() as i64)
}

/// A league's prize pot: its own figure, or the tier's default in its
/// nation's money.
pub fn prize_pot(world: &World, competition: Id) -> i64 {
    let Some(k) = world.competition(competition) else { return 0 };
    let t = crate::worldgen::tier_index(k.tier.unwrap_or(5));
    k.record.money.prize_pot.unwrap_or_else(|| (super::PRIZE_POT()[t] as f64 * Scales::new(world).nation(&k.nation)).round() as i64)
}

/// Contracts of people the generators have just made (players from id
/// `players_from`, staff from `staff_from`) are written in the base scale's
/// money; this moves them into their club's nation's money.
pub fn localise_new_contracts(world: &mut World, players_from: Id, staff_from: Id) {
    let scales = Scales::new(world);
    let nation_of: HashMap<Id, String> = world.clubs.iter().map(|c| (c.id, c.nation.clone())).collect();
    let factor = |club: Option<Id>| club.and_then(|c| nation_of.get(&c)).map(|n| scales.wage_factor(n)).unwrap_or(1.0);
    for p in world.players.iter_mut().filter(|p| p.id >= players_from) {
        let f = factor(p.club_id);
        if let Some(c) = p.contract.as_mut() {
            c.wage_weekly = round50(c.wage_weekly as f64 * f);
        }
    }
    for s in world.staff.iter_mut().filter(|s| s.id >= staff_from) {
        let f = factor(s.club_id);
        if let Some(c) = s.contract.as_mut() {
            c.wage_weekly = round50(c.wage_weekly as f64 * f);
        }
    }
}

/// The ticket price a board sets for the season: the normal price for the
/// division, raised where the club sells out its ground, to the price at
/// which the crowd it expects just fills it (never more than 60% above).
pub fn board_ticket_price(world: &World, scales: &Scales, club: Id) -> i64 {
    let Some(c) = world.club(club) else { return 1 };
    let normal = normal_ticket_with(scales, &c.nation, c.tier);
    let capacity = world.stadium(c.stadium_id).map(|s| s.capacity).unwrap_or(0);
    if capacity == 0 {
        return normal;
    }
    let demand = f64::from(c.fan_base) * super::INTEREST_LEAGUE() / f64::from(capacity);
    if demand <= 1.0 {
        return normal;
    }
    // The highest price (up to 1.6 times normal) at which the crowd still fills the ground.
    let (mut lo, mut hi) = (1.0f64, 1.6f64);
    if demand * crowd_factor(hi) >= 1.0 {
        lo = hi;
    } else {
        for _ in 0..30 {
            let mid = (lo + hi) / 2.0;
            if demand * crowd_factor(mid) >= 1.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    }
    ((normal as f64 * lo).round() as i64).max(1)
}

/// How the crowd answers a ticket price `ratio` times the normal one. Fans
/// shrug at small changes, but the dearer it gets the more of them stay
/// away: the price elasticity grows with every step above normal, so there
/// is a best price a little above normal and the most expensive ticket is
/// never the best one.
pub fn crowd_factor(ratio: f64) -> f64 {
    let r = ratio.max(0.01);
    let e = super::PRICE_ELASTICITY() + super::PRICE_ELASTICITY_RISE() * (r - 1.0).max(0.0);
    r.powf(-e).clamp(super::PRICE_EFFECT().0, super::PRICE_EFFECT().1)
}
