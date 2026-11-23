//! One-click versions of a tactic that attack down one side: the shape
//! leans over, the attack is focused and overloaded there, the full-back on
//! that side overlaps while the other one holds, and the far winger tucks in
//! for the switch.

use serde::{Deserialize, Serialize};

use super::{Focus, Overload, Slot, SupportRuns, Tactic};
use crate::model::Position::*;

crate::knobs! {
    KNOBS in "tactics.variants", group "tactics", section "Left- and right-heavy versions";
    /// How far midfielders and forwards move across towards the strong side (share of the width).
    pub SHIFT: f32 = 0.06 => [0.0, 0.15];
    /// How far up the pitch the strong side's full-back and winger move.
    pub PUSH: f32 = 0.04 => [0.0, 0.12];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn label(self) -> &'static str {
        match self {
            Side::Left => "left-heavy",
            Side::Right => "right-heavy",
        }
    }
}

/// The tactic leaning to one side.
pub fn lean(t: &Tactic, side: Side) -> Tactic {
    let mut out = t.clone();
    let toward: f32 = if side == Side::Left { -1.0 } else { 1.0 };
    let strong = |s: &Slot| (s.y - 0.5) * toward > 0.1;
    let weak = |s: &Slot| (s.y - 0.5) * toward < -0.1;
    let shape: Vec<Slot> = t
        .slots()
        .iter()
        .map(|s| {
            let mut s = *s;
            match s.position {
                GK => {}
                CB => s.y = (s.y + 0.02 * toward).clamp(0.04, 0.96),
                LB | RB if strong(&s) => s.x = (s.x + PUSH()).min(0.5),
                LB | RB => {}
                LW | RW if weak(&s) => {
                    // The far winger comes inside, ready for the switch.
                    s.y = 0.5 + (s.y - 0.5) * 0.7;
                }
                LW | RW => s.x = (s.x + PUSH()).min(0.74),
                _ => s.y = (s.y + SHIFT() * toward).clamp(0.08, 0.92),
            }
            s
        })
        .collect();
    out.shape = if super::shape_problems(&shape).is_empty() { shape } else { t.slots() };
    let ins = &mut out.instructions;
    ins.focus = if side == Side::Left { Focus::Left } else { Focus::Right };
    ins.advanced.overload = if side == Side::Left { Overload::Left } else { Overload::Right };
    ins.support_runs = if side == Side::Left { SupportRuns::OverlapLeft } else { SupportRuns::OverlapRight };
    if ins.advanced.switch_play == super::Amount::Less {
        ins.advanced.switch_play = super::Amount::Standard;
    }
    // The weak side's full-back holds the line.
    let slots = out.slots();
    let mut plans = out.slot_plans();
    for (k, s) in slots.iter().enumerate() {
        if matches!(s.position, LB | RB) {
            if weak(s) {
                plans[k].instructions.stay_back = true;
                plans[k].instructions.forward_runs = 0;
            } else {
                plans[k].instructions.stay_back = false;
                plans[k].instructions.forward_runs = 1;
            }
        }
    }
    out.plans = plans;
    out.style = None;
    out
}

/// The name of a version of a tactic.
pub fn name(base: &str, side: Side) -> String {
    let base = base.trim_end_matches(" (left-heavy)").trim_end_matches(" (right-heavy)");
    format!("{base} ({})", side.label())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tactics::Instructions;

    #[test]
    fn versions_lean_the_right_way() {
        let t = Tactic::new("4-3-3", Instructions::balanced());
        let l = lean(&t, Side::Left).validated().unwrap();
        let r = lean(&t, Side::Right).validated().unwrap();
        assert_eq!(l.instructions.focus, Focus::Left);
        assert_eq!(r.instructions.advanced.overload, Overload::Right);
        let mid = |t: &Tactic| t.slots().iter().filter(|s| matches!(s.position, CM | DM)).map(|s| s.y).sum::<f32>();
        assert!(mid(&l) < mid(&t) && mid(&r) > mid(&t));
        // The right back holds in the left-heavy version.
        let k = l.slots().iter().position(|s| s.position == RB).unwrap();
        assert!(l.plans[k].instructions.stay_back);
        assert_eq!(name("Main (left-heavy)", Side::Right), "Main (right-heavy)");
    }
}
