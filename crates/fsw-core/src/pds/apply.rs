//! Turns a player's states into the attributes he plays with.

use super::tuning::{self as t};
use super::{def, family, Family, Kind, When};
use crate::model::Attributes;

/// One state on one player, as the maths needs it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Active {
    pub kind: Kind,
    /// Strength, 0.5 to 1.6 (1 = as in the catalogue).
    pub power: f32,
    pub stacks: u8,
}

/// Where the match is, for states that count only at home, away or in cups.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ctx {
    pub home: bool,
    pub away: bool,
    pub cup: bool,
}

/// The highest value an attribute can reach with states on top.
pub fn cap_of(name: &str) -> f32 {
    match family(name) {
        Family::Physical => t::CAP_PHYSICAL(),
        Family::Mental => t::CAP_MENTAL(),
        Family::Technical => t::CAP_TECHNICAL(),
        Family::Keeping => t::CAP_KEEPING(),
    }
}

fn stack_factor(stacks: u8) -> f32 {
    let n = i32::from(stacks.max(1));
    (1.0 - t::STACK_DECAY().powi(n)) / (1.0 - t::STACK_DECAY())
}

fn counts(when: When, ctx: Ctx) -> bool {
    match when {
        When::Always => true,
        When::Home => ctx.home,
        When::Away => ctx.away,
        When::Cup => ctx.cup,
    }
}

/// The states that count once stacking rules are applied: in each group
/// only the strongest lift and the strongest drop.
pub fn counted(states: &[Active], ctx: Ctx) -> Vec<Active> {
    let mut best: Vec<(&'static str, bool, f32, Active)> = Vec::new();
    for s in states {
        let d = def(s.kind);
        if !counts(d.when, ctx) {
            continue;
        }
        let size = (d.effects.iter().map(|(_, v)| v.abs()).sum::<f32>() + d.flat / 100.0) * s.power * stack_factor(s.stacks);
        match best.iter_mut().find(|(g, good, _, _)| *g == d.group && *good == d.good) {
            Some(b) if b.2 >= size => {}
            Some(b) => *b = (d.group, d.good, size, *s),
            None => best.push((d.group, d.good, size, *s)),
        }
    }
    best.into_iter().map(|b| b.3).collect()
}

/// Percent and flat change to one attribute from the counted states.
pub fn change_for(name: &str, counted: &[Active]) -> (f32, f32) {
    let mut pct = 0.0;
    let mut flat = 0.0;
    for s in counted {
        let d = def(s.kind);
        let k = s.power * stack_factor(s.stacks);
        let mut hit = false;
        for (area, v) in d.effects {
            if area.covers(name) {
                pct += v * k;
                hit = true;
            }
        }
        if hit && d.flat > 0.0 {
            flat += d.flat * s.power;
        }
    }
    (pct, flat)
}

/// One attribute with its change applied: caps, diminishing returns near the
/// cap, and the floor.
pub fn adjust(name: &str, base: u8, pct: f32, flat: f32) -> u8 {
    if base == 0 || (pct == 0.0 && flat == 0.0) {
        return base;
    }
    let b = f32::from(base);
    let cap = cap_of(name).max(b);
    let mut v = b * (1.0 + pct) + flat;
    let soft = cap - t::SOFT_ZONE();
    if v > soft {
        v = soft + (v - soft) * 0.5;
    }
    v = v.min(cap).max(b * t::FLOOR()).max(1.0);
    v.round().clamp(1.0, 255.0) as u8
}

/// The attributes a player plays with, given his states.
pub fn effective(base: &Attributes, states: &[Active], ctx: Ctx) -> Attributes {
    if states.is_empty() {
        return base.clone();
    }
    let c = counted(states, ctx);
    if c.is_empty() {
        return base.clone();
    }
    let values: Vec<u8> = Attributes::NAMES
        .iter()
        .zip(base.values())
        .map(|(n, v)| {
            let (pct, flat) = change_for(n, &c);
            adjust(n, v, pct, flat)
        })
        .collect();
    Attributes::from_values(&values)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(kind: Kind) -> Active {
        Active { kind, power: 1.0, stacks: 1 }
    }

    #[test]
    fn khais_pace_example() {
        // Pace 100, +5% then a stackable +10% on top: 105 then 115.
        assert_eq!(adjust("pace", 100, 0.05, 0.0), 105);
        assert_eq!(adjust("pace", 100, 0.15, 0.0), 115);
        // Physical caps at 120, with the last five points counting half.
        assert_eq!(adjust("pace", 100, 0.5, 0.0), 120);
        assert!(adjust("pace", 100, 0.18, 0.0) < 118);
        // Mental caps at 130.
        assert_eq!(adjust("composure", 100, 0.9, 0.0), 130);
        // Never below 40% of base.
        assert_eq!(adjust("composure", 80, -0.9, 0.0), 32);
    }

    #[test]
    fn same_group_keeps_the_strongest_lift_and_drop() {
        let s = [a(Kind::ConfidenceBoost), a(Kind::HatTrickHero), a(Kind::Scapegoat)];
        let c = counted(&s, Ctx::default());
        assert_eq!(c.len(), 2);
        assert!(c.iter().any(|x| x.kind == Kind::Scapegoat));
    }

    #[test]
    fn different_groups_stack_and_self_stacks_diminish() {
        let s = [a(Kind::Inspired), a(Kind::PointToProve)];
        let (pct, _) = change_for("determination", &counted(&s, Ctx::default()));
        assert!((pct - 0.16).abs() < 1e-4, "{pct}");
        let m = [Active { kind: Kind::Momentum, power: 1.0, stacks: 3 }];
        let (pct, _) = change_for("composure", &counted(&m, Ctx::default()));
        assert!(pct > 0.03 && pct < 0.06, "{pct}");
    }

    #[test]
    fn a_legend_night_lifts_an_average_player_a_long_way() {
        let mut base = Attributes::from_values(&vec![65; Attributes::NAMES.len()]);
        base.pace = 65;
        let e = effective(&base, &[a(Kind::LegendNight), a(Kind::ConfidenceBoost), a(Kind::BigGameBuzz)], Ctx::default());
        assert!(e.composure >= 90, "{}", e.composure);
        assert!(e.finishing >= 85, "{}", e.finishing);
    }

    #[test]
    fn home_states_do_not_count_away() {
        let s = [a(Kind::FortressHome)];
        assert!(counted(&s, Ctx { away: true, ..Ctx::default() }).is_empty());
        assert_eq!(counted(&s, Ctx { home: true, ..Ctx::default() }).len(), 1);
    }

    #[test]
    fn every_state_has_an_entry() {
        for d in super::super::DEFS {
            assert_eq!(def(d.kind).name, d.name);
        }
    }
}
