//! Role chemistry: pairs of roles that work well, or badly, next to each
//! other. A regista behind two mezzalas, a false nine with inside forwards
//! running past them, a wing-back overlapping an inside forward are good;
//! two playmakers in the same space, or a winger and a wing-back both
//! hugging one touchline, are not.
//!
//! The tactics screen draws each link on the board, and on match day a
//! good link lifts both players' teamwork and movement a little (a bad one
//! lowers them), by the amounts in [`KNOBS`].

use serde::Serialize;

use super::roles::{Role, SlotPlan};
use super::Slot;
use Role::*;

crate::knobs! {
    KNOBS in "tactics.chemistry", group "tactics", section "Role chemistry";
    /// Points of teamwork and off-the-ball movement each player in a good pair gains on match day.
    pub GOOD: u8 = 3 => [0, 10];
    /// Points of teamwork and off-the-ball movement each player in a clashing pair loses on match day.
    pub BAD: u8 = 3 => [0, 10];
}

/// A good or bad pairing between two slots.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Link {
    /// Formation slots, in the tactic's order.
    pub a: u8,
    pub b: u8,
    pub good: bool,
    /// One sentence on why.
    pub text: String,
}

/// Where a rule applies.
#[derive(Clone, Copy, PartialEq)]
enum Reach {
    /// Players near each other on the pitch.
    Near,
    /// Players on the same flank.
    SameSide,
    /// Anywhere in the team.
    Team,
}

struct Rule {
    first: &'static [Role],
    second: &'static [Role],
    reach: Reach,
    good: bool,
    /// `{a}` and `{b}` are the role names.
    text: &'static str,
}

const PLAYMAKERS: &[Role] = &[Regista, DeepPlaymaker, Playmaker, MidfieldPlaymaker, Enganche, Creator, Trequartista];
const RUNNERS: &[Role] = &[Mezzala, BoxToBox, SegundoVolante, Carrilero, BoxMidfielder, ChannelRunner];
const DROPPING_FORWARDS: &[Role] = &[FalseNine, Trequartista, DeepLyingForward];
const INSIDE_WIDE: &[Role] = &[InsideForward, Raumdeuter, WideForward, InvertedWinger, DriftingWinger, WidePlaymaker];
const AERIAL: &[Role] = &[TargetForward, WideTargetForward];
const FINISHERS: &[Role] = &[Poacher, AdvancedForward, SecondStriker, PontaDeLanca, Striker];
const OVERLAPPERS: &[Role] = &[WingBack, AdvancedWingBack, Fluidificante, OverlappingCentreBack];
const INVERTED_BACKS: &[Role] = &[InvertedFullBack, InsideFullBack, PlaymakingWingBack];
const TOUCHLINE: &[Role] = &[Winger, WideForward, WideTargetForward, WideOutlet];
const WORKERS: &[Role] = &[Anchor, DefensiveMidfielder, HoldingMidfielder, Carrilero, BallWinner, PressingMidfielder];
const FREE: &[Role] = &[Trequartista, Enganche, Playmaker, Creator, Roamer];

const RULES: &[Rule] = &[
    Rule { first: &[Regista, DeepPlaymaker], second: RUNNERS, reach: Reach::Near, good: true, text: "The {a} feeds the runs of the {b}." },
    Rule { first: DROPPING_FORWARDS, second: INSIDE_WIDE, reach: Reach::Near, good: true, text: "The {a} drops deep and leaves room for the {b} to run into." },
    Rule { first: AERIAL, second: FINISHERS, reach: Reach::Near, good: true, text: "The {a} wins the ball in the air for the {b}." },
    Rule { first: OVERLAPPERS, second: INSIDE_WIDE, reach: Reach::SameSide, good: true, text: "The {a} overlaps on the outside while the {b} comes inside." },
    Rule { first: INVERTED_BACKS, second: TOUCHLINE, reach: Reach::SameSide, good: true, text: "The {b} holds the width while the {a} tucks inside." },
    Rule { first: &[Libero, CoveringDefender], second: &[Stopper], reach: Reach::Near, good: true, text: "The {a} covers behind the {b} when they step out." },
    Rule { first: WORKERS, second: FREE, reach: Reach::Near, good: true, text: "The {a} does the running so the {b} can stay free." },
    Rule {
        first: &[Enganche, Creator],
        second: &[AdvancedForward, Poacher, PontaDeLanca],
        reach: Reach::Near,
        good: true,
        text: "The {a} threads passes for the runs of the {b}.",
    },
    Rule {
        first: &[BallWinner],
        second: &[Regista, DeepPlaymaker],
        reach: Reach::Near,
        good: true,
        text: "The {a} wins it back and gives it straight to the {b}.",
    },
    Rule {
        first: &[DroppingPivot, Regista],
        second: &[WingBack, AdvancedWingBack, Fluidificante],
        reach: Reach::Team,
        good: true,
        text: "With the {a} dropping in, the {b} can push right up.",
    },
    // ----- clashes
    Rule { first: PLAYMAKERS, second: PLAYMAKERS, reach: Reach::Near, good: false, text: "The {a} and the {b} both want the ball in the same space." },
    Rule {
        first: &[Winger, WideTargetForward],
        second: &[WingBack, AdvancedWingBack, Fluidificante],
        reach: Reach::SameSide,
        good: false,
        text: "The {a} and the {b} both want the same touchline.",
    },
    Rule {
        first: &[InsideForward, InvertedWinger, DriftingWinger, Raumdeuter],
        second: INVERTED_BACKS,
        reach: Reach::SameSide,
        good: false,
        text: "The {a} and the {b} both come inside, so nobody keeps that flank wide.",
    },
    Rule {
        first: &[FalseNine, DeepLyingForward],
        second: &[Enganche, Trequartista, Creator],
        reach: Reach::Near,
        good: false,
        text: "The {a} drops into the space the {b} needs.",
    },
    Rule { first: &[Stopper], second: &[Stopper], reach: Reach::Near, good: false, text: "Both step out to the ball and leave nobody behind them." },
    Rule {
        first: &[Trequartista, Roamer],
        second: &[Trequartista, Roamer],
        reach: Reach::Team,
        good: false,
        text: "Two free roles leave the shape full of holes.",
    },
];

fn near(a: &Slot, b: &Slot) -> bool {
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    (dx * dx + dy * dy).sqrt() < 0.42
}

fn same_side(a: &Slot, b: &Slot) -> bool {
    (a.y < 0.45 && b.y < 0.45) || (a.y > 0.55 && b.y > 0.55)
}

/// Every good and bad pairing in a tactic. `slots` and `oop` are the
/// tactic's two shapes; `plans` its roles, in the same slot order.
pub fn links(slots: &[Slot], oop: &[Slot], plans: &[SlotPlan]) -> Vec<Link> {
    let n = slots.len().min(plans.len());
    let roles: Vec<[Role; 2]> = (0..n).map(|k| [plans[k].role, plans[k].oop(oop.get(k).unwrap_or(&slots[k]).position)]).collect();
    let mut out: Vec<Link> = Vec::new();
    for i in 0..n {
        for j in 0..n {
            if i == j {
                continue;
            }
            for rule in RULES {
                // Symmetric rules (the same list on both sides) only once per pair.
                if std::ptr::eq(rule.first, rule.second) && j < i {
                    continue;
                }
                let Some(&ra) = roles[i].iter().find(|r| rule.first.contains(r)) else { continue };
                let Some(&rb) = roles[j].iter().find(|r| rule.second.contains(r)) else { continue };
                let reach = match rule.reach {
                    Reach::Near => near(&slots[i], &slots[j]),
                    Reach::SameSide => same_side(&slots[i], &slots[j]),
                    Reach::Team => true,
                };
                if !reach {
                    continue;
                }
                let (a, b) = (i.min(j) as u8, i.max(j) as u8);
                if out.iter().any(|l| l.a == a && l.b == b && l.good == rule.good) {
                    continue;
                }
                let text = rule.text.replace("{a}", &ra.info().name.to_lowercase()).replace("{b}", &rb.info().name.to_lowercase());
                out.push(Link { a, b, good: rule.good, text: capital(&text) });
            }
        }
    }
    out
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The change to each slot's teamwork and movement from its links:
/// positive for good pairs, negative for clashes.
pub fn effects(links: &[Link], n: usize) -> Vec<i16> {
    let mut v = vec![0i16; n];
    for l in links {
        let d = if l.good { i16::from(GOOD()) } else { -i16::from(BAD()) };
        for k in [l.a, l.b] {
            if let Some(x) = v.get_mut(usize::from(k)) {
                *x += d;
            }
        }
    }
    // One player gains or loses at most two links' worth.
    let cap = 2 * i16::from(GOOD().max(BAD()));
    v.iter_mut().for_each(|x| *x = (*x).clamp(-cap, cap));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tactics::formation_slots;

    fn plans_with(formation: &str, set: &[(usize, Role)]) -> (Vec<Slot>, Vec<SlotPlan>) {
        let slots = formation_slots(formation);
        let mut plans: Vec<SlotPlan> = slots.iter().map(|s| SlotPlan::default_for(s.position)).collect();
        for &(k, r) in set {
            plans[k] = SlotPlan::new(r, None);
        }
        (slots, plans)
    }

    #[test]
    fn a_regista_with_mezzalas_clicks_and_two_playmakers_clash() {
        let slots = formation_slots("4-3-3");
        let mids: Vec<usize> =
            slots.iter().enumerate().filter(|(_, s)| matches!(s.position, crate::model::Position::CM | crate::model::Position::DM)).map(|(k, _)| k).collect();
        assert_eq!(mids.len(), 3, "{slots:?}");
        let deepest = *mids.iter().min_by(|&&a, &&b| slots[a].x.total_cmp(&slots[b].x)).unwrap();
        let others: Vec<usize> = mids.iter().copied().filter(|&k| k != deepest).collect();
        let (s, p) = plans_with("4-3-3", &[(deepest, Regista), (others[0], Mezzala), (others[1], Mezzala)]);
        let l = links(&s, &s, &p);
        assert!(l.iter().filter(|l| l.good && l.text.contains("regista")).count() >= 2, "{l:?}");
        assert!(l.iter().all(|l| l.good), "{l:?}");
        let (s, p) = plans_with("4-3-3", &[(deepest, Regista), (others[0], DeepPlaymaker), (others[1], Playmaker)]);
        assert!(links(&s, &s, &p).iter().any(|l| !l.good), "playmakers clash");
        // Defaults have no chemistry at all.
        let (s, p) = plans_with("4-4-2", &[]);
        assert!(links(&s, &s, &p).is_empty());
    }

    #[test]
    fn effects_are_capped() {
        let l: Vec<Link> = (1..6).map(|b| Link { a: 0, b, good: true, text: String::new() }).collect();
        let e = effects(&l, 11);
        assert_eq!(e[0], 2 * i16::from(GOOD()));
        assert_eq!(e[1], i16::from(GOOD()));
    }
}
