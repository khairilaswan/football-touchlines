//! Playing styles: ready-made tactics that combine a shape, team
//! instructions and roles. A style is only a starting point; every part of
//! it can be changed afterwards. AI managers pick from the same list.

use serde::Serialize;

use super::*;
use crate::model::PlayingStyle;
use Role::*;

/// A ready-made set of team instructions (instructions only).
#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub instructions: Instructions,
}

/// A complete tactic to start from.
#[derive(Debug, Clone, Serialize)]
pub struct Style {
    pub name: &'static str,
    pub description: &'static str,
    /// The style as a tactic on its own formation (no line-up).
    pub tactic: Tactic,
    #[serde(skip)]
    rules: Vec<(Position, Role, Option<Role>)>,
}

impl Style {
    pub fn preset(&self) -> Preset {
        Preset { name: self.name, description: self.description, instructions: self.tactic.instructions.clone() }
    }

    /// The style's roles on any shape: each rule goes to the next slot of
    /// its position that has none yet; other slots keep their defaults.
    pub fn plans_for(&self, ip: &[Slot], oop: &[Slot]) -> Vec<SlotPlan> {
        let mut plans: Vec<Option<SlotPlan>> = vec![None; ip.len()];
        for &(pos, role, oop_role) in &self.rules {
            if let Some(k) = (0..ip.len()).find(|&k| plans[k].is_none() && ip[k].position == pos) {
                plans[k] = Some(SlotPlan::new(role, oop_role));
            }
        }
        let plans: Vec<SlotPlan> = plans.into_iter().enumerate().map(|(k, p)| p.unwrap_or_else(|| SlotPlan::default_for(ip[k].position))).collect();
        plans_for_shape(ip, oop, &plans)
    }
}

fn style(
    name: &'static str,
    description: &'static str,
    formation: &str,
    oop: Option<&str>,
    instructions: Instructions,
    rules: Vec<(Position, Role, Option<Role>)>,
) -> Style {
    let mut tactic = Tactic::new(formation, instructions);
    tactic.oop_formation = oop.map(str::to_string);
    tactic.style = Some(name.to_string());
    let mut s = Style { name, description, tactic, rules };
    s.tactic.plans = s.plans_for(&s.tactic.slots(), &s.tactic.oop_slots());
    s
}

/// Every playing style, balanced first.
pub fn styles() -> Vec<Style> {
    let i = Instructions::sliders;
    vec![
        style("Balanced", "No strong leaning either way: the standard roles in a 4-4-2.", "4-4-2", None, Instructions::balanced(), vec![]),
        style(
            "Gegenpress",
            "Win the ball back within seconds of losing it, high up the pitch, then attack at once.",
            "4-3-3",
            None,
            Instructions {
                engagement: 85,
                on_loss: OnLoss::CounterPress,
                on_win: OnWin::Counter,
                tackling: Tackling::GetStuckIn,
                line_behaviour: LineBehaviour::StepUp,
                prevent_short_gk: true,
                reception: Reception::Space,
                ..i(65, 80, 90, 75, 55, 55)
            },
            vec![
                (DM, BallWinner, None),
                (CM, BoxToBox, Some(PressingMidfielder)),
                (CM, BoxToBox, Some(PressingMidfielder)),
                (LW, InsideForward, None),
                (RW, InsideForward, None),
                (ST, PressingForward, None),
                (LB, WingBack, Some(PressingFullBack)),
                (RB, WingBack, Some(PressingFullBack)),
            ],
        ),
        style(
            "Tiki-taka",
            "Short passes to feet, patient build-up through the press and the ball worked into the box.",
            "4-3-3",
            None,
            Instructions {
                reception: Reception::Feet,
                build_up: BuildUp::PlayThrough,
                distribution: Distribution::Short,
                gk_target: GkTarget::CentreBacks,
                patience: Patience::WorkIntoBox,
                shots: Amount::Less,
                on_loss: OnLoss::CounterPress,
                creative_freedom: 60,
                engagement: 70,
                ..i(60, 65, 70, 40, 45, 10)
            },
            vec![
                (GK, PlaymakingKeeper, None),
                (CB, BallPlayingDefender, None),
                (CB, BallPlayingDefender, None),
                (LB, InvertedFullBack, None),
                (RB, InvertedFullBack, None),
                (DM, DroppingPivot, None),
                (CM, MidfieldPlaymaker, None),
                (CM, Playmaker, None),
                (LW, InvertedWinger, None),
                (RW, InvertedWinger, None),
                (ST, FalseNine, None),
            ],
        ),
        style(
            "Vertical tiki-taka",
            "Short passing, but always looking forward: quick combinations through the middle.",
            "4-2-3-1",
            None,
            Instructions {
                build_up: BuildUp::PlayThrough,
                focus: Focus::Centre,
                on_loss: OnLoss::CounterPress,
                patience: Patience::WorkIntoBox,
                reception: Reception::Space,
                engagement: 65,
                ..i(60, 60, 65, 65, 40, 35)
            },
            vec![
                (DM, DeepPlaymaker, None),
                (DM, BoxToBox, None),
                (AM, Playmaker, None),
                (LW, InsideForward, None),
                (RW, InsideForward, None),
                (ST, AdvancedForward, None),
                (CB, BallPlayingDefender, None),
            ],
        ),
        style(
            "Control possession",
            "Keep the ball, slow the game down and give the opponent nothing.",
            "4-2-3-1",
            Some("4-4-1-1"),
            Instructions {
                reception: Reception::Feet,
                build_up: BuildUp::PlayThrough,
                distribution: Distribution::Short,
                on_win: OnWin::HoldShape,
                patience: Patience::WorkIntoBox,
                creative_freedom: 40,
                ..i(50, 50, 50, 30, 55, 20)
            },
            vec![
                (GK, PlaymakingKeeper, None),
                (DM, DeepPlaymaker, None),
                (DM, DefensiveMidfielder, Some(Anchor)),
                (LW, WidePlaymaker, None),
                (ST, DeepLyingForward, None),
            ],
        ),
        style(
            "Direct counter",
            "Defend deep and compact, then hit the space behind with long, early balls.",
            "4-4-2",
            None,
            Instructions {
                engagement: 30,
                on_win: OnWin::Counter,
                on_loss: OnLoss::Regroup,
                reception: Reception::Space,
                build_up: BuildUp::Bypass,
                distribution: Distribution::Long,
                gk_speed: GkSpeed::Quickly,
                gk_target: GkTarget::TargetForward,
                ..i(35, 30, 40, 80, 50, 80)
            },
            vec![
                (ST, AdvancedForward, None),
                (ST, TargetForward, None),
                (LW, WideForward, Some(WideWorker)),
                (RW, Winger, Some(WideWorker)),
                (CM, BallWinner, None),
                (CM, BoxToBox, None),
            ],
        ),
        style(
            "Fluid counter",
            "Sit in a mid block, then break with quick, expressive runners and carries.",
            "4-2-3-1",
            Some("4-4-1-1"),
            Instructions {
                engagement: 40,
                on_win: OnWin::Counter,
                reception: Reception::Space,
                creative_freedom: 70,
                dribbling: Amount::More,
                ..i(40, 40, 45, 70, 55, 60)
            },
            vec![
                (DM, BallWinner, None),
                (DM, DeepPlaymaker, None),
                (AM, SecondStriker, Some(CentralOutlet)),
                (LW, InsideForward, None),
                (RW, InsideForward, None),
                (ST, AdvancedForward, None),
            ],
        ),
        style(
            "Wing play",
            "Wide shape, overlapping full-backs and plenty of crosses for two forwards.",
            "4-4-2",
            None,
            Instructions {
                focus: Focus::Flanks,
                support_runs: SupportRuns::OverlapBoth,
                cross_style: CrossStyle::Whipped,
                dribbling: Amount::More,
                ..i(55, 50, 50, 60, 85, 50)
            },
            vec![
                (LB, WingBack, None),
                (RB, WingBack, None),
                (LW, Winger, None),
                (RW, Winger, None),
                (ST, TargetForward, None),
                (ST, Poacher, None),
                (CM, BoxToBox, None),
            ],
        ),
        style(
            "Route one",
            "Get it forward early to a big target man and fight for the second ball.",
            "4-4-2",
            None,
            Instructions {
                distribution: Distribution::Long,
                gk_target: GkTarget::TargetForward,
                build_up: BuildUp::Bypass,
                reception: Reception::Space,
                tackling: Tackling::GetStuckIn,
                shots: Amount::More,
                patience: Patience::EarlyCrosses,
                ..i(50, 40, 45, 75, 55, 95)
            },
            vec![
                (GK, NoNonsenseKeeper, None),
                (CB, NoNonsenseDefender, None),
                (CB, NoNonsenseDefender, None),
                (ST, TargetForward, None),
                (ST, AdvancedForward, None),
                (CM, BallWinner, None),
                (CM, BoxToBox, None),
            ],
        ),
        style(
            "Park the bus",
            "Everyone behind the ball, deep and narrow, and the clock run down when ahead.",
            "5-3-2",
            None,
            Instructions {
                engagement: 10,
                on_loss: OnLoss::Regroup,
                on_win: OnWin::HoldShape,
                time_wasting: true,
                tight_marking: true,
                cross_engagement: CrossEngagement::Stop,
                line_behaviour: LineBehaviour::DropOff,
                distribution: Distribution::Long,
                creative_freedom: 20,
                ..i(10, 15, 20, 30, 30, 60)
            },
            vec![
                (CB, NoNonsenseDefender, None),
                (CB, NoNonsenseDefender, Some(CoveringDefender)),
                (CB, NoNonsenseDefender, None),
                (LB, FullBack, Some(HoldingFullBack)),
                (RB, FullBack, Some(HoldingFullBack)),
                (DM, DefensiveMidfielder, Some(Anchor)),
                (CM, CentralMidfielder, Some(HoldingMidfielder)),
                (CM, CentralMidfielder, Some(HoldingMidfielder)),
                (ST, TargetForward, Some(TrackingForward)),
            ],
        ),
        style(
            "Catenaccio",
            "A sweeper behind man-markers, a solid block and quick breaks forward.",
            "5-3-2",
            None,
            Instructions { engagement: 25, on_win: OnWin::Counter, tight_marking: true, line_behaviour: LineBehaviour::DropOff, ..i(30, 25, 35, 55, 40, 60) },
            vec![
                (CB, CentreBack, Some(Stopper)),
                (CB, BallPlayingDefender, Some(CoveringDefender)),
                (CB, CentreBack, Some(Stopper)),
                (LB, WingBack, None),
                (RB, WingBack, None),
                (DM, DeepPlaymaker, None),
                (ST, AdvancedForward, None),
                (ST, TargetForward, None),
            ],
        ),
        style(
            "Low block",
            "Protect the box: deep, narrow and disciplined, and waste time when ahead.",
            "4-1-4-1",
            None,
            Instructions {
                engagement: 15,
                on_loss: OnLoss::Regroup,
                on_win: OnWin::HoldShape,
                cross_engagement: CrossEngagement::Stop,
                tight_marking: true,
                time_wasting: true,
                creative_freedom: 30,
                ..i(25, 25, 30, 40, 40, 55)
            },
            vec![(DM, DefensiveMidfielder, Some(Anchor)), (LW, Winger, Some(WideWorker)), (RW, Winger, Some(WideWorker))],
        ),
        style(
            "High press",
            "Engage high, press relentlessly and keep the opponent penned in.",
            "4-3-3",
            None,
            Instructions {
                engagement: 80,
                on_loss: OnLoss::CounterPress,
                prevent_short_gk: true,
                trap: Trap::Outside,
                line_behaviour: LineBehaviour::StepUp,
                ..i(65, 75, 85, 65, 55, 50)
            },
            vec![
                (GK, Goalkeeper, Some(SweeperKeeper)),
                (ST, PressingForward, None),
                (CM, CentralMidfielder, Some(PressingMidfielder)),
                (CM, BoxToBox, Some(PressingMidfielder)),
            ],
        ),
    ]
}

/// The styles an AI manager chooses from for their broad preference.
pub fn styles_for(pref: PlayingStyle) -> &'static [&'static str] {
    match pref {
        PlayingStyle::Possession => &["Tiki-taka", "Control possession", "Vertical tiki-taka"],
        PlayingStyle::Direct => &["Route one", "Wing play"],
        PlayingStyle::Counter => &["Direct counter", "Fluid counter", "Low block"],
        PlayingStyle::Pressing => &["Gegenpress", "High press"],
        PlayingStyle::Balanced => &["Balanced"],
    }
}

/// A style by name.
pub fn by_name(name: &str) -> Option<Style> {
    styles().into_iter().find(|s| s.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_are_valid_tactics() {
        let all = styles();
        assert!(all.len() >= 13);
        for s in &all {
            let t = s.tactic.clone().validated().unwrap_or_else(|e| panic!("{}: {e}", s.name));
            assert_eq!(t.plans, s.tactic.plans, "{} roles all fit", s.name);
            assert!(s.rules.iter().all(|(p, r, o)| r.fits(*p) && r.in_possession() && o.is_none_or(|o| o.out_of_possession())), "{}", s.name);
        }
        for pref in [PlayingStyle::Possession, PlayingStyle::Direct, PlayingStyle::Counter, PlayingStyle::Pressing, PlayingStyle::Balanced] {
            for n in styles_for(pref) {
                assert!(by_name(n).is_some(), "{n}");
            }
        }
        // Balanced is exactly the neutral tactic.
        assert_eq!(all[0].tactic.instructions, Instructions::balanced());
        assert!(all[0].tactic.plans.iter().zip(formation_slots("4-4-2")).all(|(p, s)| *p == SlotPlan::default_for(s.position)));
    }
}
