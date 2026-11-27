//! Quick orders to one player during a match: the shouts a manager gives a
//! single player from the touchline ("man-mark their 10", "shoot on
//! sight"). Each order is a change to the player's instructions, so it
//! lasts until the manager changes it again, and the match engines read it
//! like any other instruction.

use serde::{Deserialize, Serialize};

use super::PlayerInstructions;
use crate::model::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayerOrder {
    /// Follow one opponent everywhere.
    ManMark {
        target: Id,
    },
    /// Close one opponent down whenever he has the ball.
    CloseDown {
        target: Id,
    },
    ShootOnSight,
    HoldPosition,
    GetForward,
    StayBack,
    PressMore,
    TackleHarder,
    EaseOff,
    KeepItSimple,
    TakeThemOn,
    /// Wind up a booked or hot-headed opponent in 1v1 duels to draw fouls / a 2nd yellow.
    Provoke {
        target: Id,
    },
    /// Leave a foot in and give heavy physical treatment to rattle a key opponent.
    RoughUp {
        target: Id,
    },
    /// Extreme reckless directive to take out an opponent (personality-gated; high red-card & FA scandal risk).
    Reckless {
        target: Id,
    },
    /// Target a weak, tired, or booked opponent relentlessly in possession.
    Isolate {
        target: Id,
    },
    /// Seek contact / go down easily in dangerous areas to win free kicks or penalties.
    DrawFouls,
    /// Hold the ball near the corner flag and run down the clock late on.
    TimeWaste,
    /// Swap flanks with the opposite wide player.
    SwitchWings,
    /// Spend burst energy aggressively and push through fatigue (will overdraft if enabled).
    PushHard,
    /// Pace himself and avoid burning burst energy or overdrafting.
    ConserveEnergy,
    /// Back to the instructions he had before any orders.
    Clear,
}

impl PlayerOrder {
    /// The orders without a target, in the order the screen offers them.
    pub const SIMPLE: [PlayerOrder; 15] = [
        PlayerOrder::ShootOnSight,
        PlayerOrder::TakeThemOn,
        PlayerOrder::KeepItSimple,
        PlayerOrder::GetForward,
        PlayerOrder::HoldPosition,
        PlayerOrder::StayBack,
        PlayerOrder::PressMore,
        PlayerOrder::TackleHarder,
        PlayerOrder::EaseOff,
        PlayerOrder::PushHard,
        PlayerOrder::ConserveEnergy,
        PlayerOrder::DrawFouls,
        PlayerOrder::TimeWaste,
        PlayerOrder::SwitchWings,
        PlayerOrder::Clear,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PlayerOrder::ManMark { .. } => "Man-mark",
            PlayerOrder::CloseDown { .. } => "Close down",
            PlayerOrder::Provoke { .. } => "Provoke",
            PlayerOrder::RoughUp { .. } => "Rough up",
            PlayerOrder::Reckless { .. } => "Reckless hunt",
            PlayerOrder::Isolate { .. } => "Target weak link",
            PlayerOrder::ShootOnSight => "Shoot on sight",
            PlayerOrder::HoldPosition => "Hold your position",
            PlayerOrder::GetForward => "Get forward",
            PlayerOrder::StayBack => "Stay back",
            PlayerOrder::PressMore => "Press more",
            PlayerOrder::TackleHarder => "Get stuck in",
            PlayerOrder::EaseOff => "Ease off the tackles",
            PlayerOrder::PushHard => "Push hard (burst)",
            PlayerOrder::ConserveEnergy => "Conserve energy",
            PlayerOrder::KeepItSimple => "Keep it simple",
            PlayerOrder::TakeThemOn => "Take them on",
            PlayerOrder::DrawFouls => "Look for fouls",
            PlayerOrder::TimeWaste => "Waste time",
            PlayerOrder::SwitchWings => "Switch wings",
            PlayerOrder::Clear => "Back to his instructions",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            PlayerOrder::ManMark { .. } => "Follows the chosen opponent all over the pitch when we do not have the ball.",
            PlayerOrder::CloseDown { .. } => "Closes the chosen opponent down whenever he gets the ball.",
            PlayerOrder::Provoke { .. } => "Winds up this opponent in 1v1 duels to rattle him and draw a foul or second yellow.",
            PlayerOrder::RoughUp { .. } => "Gives heavy physical treatment to rattle this opponent (high foul and yellow-card risk).",
            PlayerOrder::Reckless { .. } => "Extreme dark-arts order: professional players may refuse and leak it; obeys carry severe red-card & FA ban risk.",
            PlayerOrder::Isolate { .. } => "Attacks and isolates this opponent directly whenever possible.",
            PlayerOrder::ShootOnSight => "Shoots whenever he sees the goal.",
            PlayerOrder::HoldPosition => "Stays in his spot in the shape: no roaming, fewer runs.",
            PlayerOrder::GetForward => "Makes more runs forward and joins the attack.",
            PlayerOrder::StayBack => "Never leaves his defensive post to join attacks.",
            PlayerOrder::PressMore => "Closes the ball down harder and sooner.",
            PlayerOrder::TackleHarder => "Goes into tackles harder (more fouls and cards too).",
            PlayerOrder::EaseOff => "Stays on his feet: fewer fouls, a useful order for a player on a booking.",
            PlayerOrder::PushHard => "Pushes at full burst intensity and will overdraft on empty energy (heavy fitness drain and injury risk).",
            PlayerOrder::ConserveEnergy => "Paces his sprints, avoids overdrafting, and refills energy faster between phases.",
            PlayerOrder::KeepItSimple => "Plays the safe pass and does not dribble.",
            PlayerOrder::TakeThemOn => "Runs at defenders whenever he can.",
            PlayerOrder::DrawFouls => "Seeks contact and goes down easily near the box (risks a booking for diving).",
            PlayerOrder::TimeWaste => "Shields the ball by the corner flag and runs down the clock (risks a time-wasting yellow).",
            PlayerOrder::SwitchWings => "Swaps flanks with the wide player on the opposite wing.",
            PlayerOrder::Clear => "Forgets the orders given in this match and plays to his instructions again.",
        }
    }

    /// The order applied on top of a player's instructions. `Clear` and `SwitchWings`
    /// are handled by the caller.
    pub fn apply(self, pi: &mut PlayerInstructions) {
        match self {
            PlayerOrder::ManMark { target } => {
                pi.mark_player = Some(target);
                pi.mark_tightly = true;
            }
            PlayerOrder::CloseDown { target } => pi.press_player = Some(target),
            PlayerOrder::Provoke { target } => {
                pi.provoke_player = Some(target);
                pi.dribbling = 1;
            }
            PlayerOrder::RoughUp { target } => {
                pi.rough_up_player = Some(target);
                pi.press_player = Some(target);
                pi.tackling = 1;
            }
            PlayerOrder::Reckless { target } => {
                pi.reckless_player = Some(target);
                pi.rough_up_player = Some(target);
                pi.press_player = Some(target);
                pi.tackling = 1;
            }
            PlayerOrder::Isolate { target } => {
                pi.isolate_player = Some(target);
                pi.dribbling = 1;
            }
            PlayerOrder::ShootOnSight => pi.shooting = 1,
            PlayerOrder::HoldPosition => {
                pi.hold_position = true;
                pi.roam = false;
                pi.forward_runs = pi.forward_runs.min(0);
            }
            PlayerOrder::GetForward => {
                pi.forward_runs = 1;
                pi.stay_back = false;
                pi.hold_position = false;
            }
            PlayerOrder::StayBack => {
                pi.stay_back = true;
                pi.forward_runs = -1;
            }
            PlayerOrder::PressMore => pi.pressing = 1,
            PlayerOrder::TackleHarder => pi.tackling = 1,
            PlayerOrder::EaseOff => pi.tackling = -1,
            PlayerOrder::PushHard => pi.effort = 1,
            PlayerOrder::ConserveEnergy => pi.effort = -1,
            PlayerOrder::KeepItSimple => {
                pi.passing = -1;
                pi.dribbling = -1;
            }
            PlayerOrder::TakeThemOn => pi.dribbling = 1,
            PlayerOrder::DrawFouls => {
                pi.draw_fouls = true;
                pi.dribbling = 1;
            }
            PlayerOrder::TimeWaste => {
                pi.time_waste = true;
                pi.hold_up = true;
            }
            PlayerOrder::SwitchWings | PlayerOrder::Clear => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_change_instructions() {
        let mut pi = PlayerInstructions::default();
        PlayerOrder::ManMark { target: 7 }.apply(&mut pi);
        assert_eq!(pi.mark_player, Some(7));
        PlayerOrder::ShootOnSight.apply(&mut pi);
        assert_eq!(pi.shooting, 1);
        let json = serde_json::to_string(&PlayerOrder::CloseDown { target: 3 }).unwrap();
        assert_eq!(json, r#"{"kind":"close_down","target":3}"#);
    }
}
