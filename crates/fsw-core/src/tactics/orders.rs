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
    /// Back to the instructions he had before any orders.
    Clear,
}

impl PlayerOrder {
    /// The orders without a target, in the order the screen offers them.
    pub const SIMPLE: [PlayerOrder; 10] = [
        PlayerOrder::ShootOnSight,
        PlayerOrder::TakeThemOn,
        PlayerOrder::KeepItSimple,
        PlayerOrder::GetForward,
        PlayerOrder::HoldPosition,
        PlayerOrder::StayBack,
        PlayerOrder::PressMore,
        PlayerOrder::TackleHarder,
        PlayerOrder::EaseOff,
        PlayerOrder::Clear,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PlayerOrder::ManMark { .. } => "Man-mark",
            PlayerOrder::CloseDown { .. } => "Close down",
            PlayerOrder::ShootOnSight => "Shoot on sight",
            PlayerOrder::HoldPosition => "Hold your position",
            PlayerOrder::GetForward => "Get forward",
            PlayerOrder::StayBack => "Stay back",
            PlayerOrder::PressMore => "Press more",
            PlayerOrder::TackleHarder => "Get stuck in",
            PlayerOrder::EaseOff => "Ease off the tackles",
            PlayerOrder::KeepItSimple => "Keep it simple",
            PlayerOrder::TakeThemOn => "Take them on",
            PlayerOrder::Clear => "Back to his instructions",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            PlayerOrder::ManMark { .. } => "Follows the chosen opponent wherever he goes when we do not have the ball.",
            PlayerOrder::CloseDown { .. } => "Closes the chosen opponent down whenever he gets the ball.",
            PlayerOrder::ShootOnSight => "Shoots whenever he sees the goal.",
            PlayerOrder::HoldPosition => "Stays in his spot in the shape: no roaming, fewer runs.",
            PlayerOrder::GetForward => "Makes more runs forward and joins the attack.",
            PlayerOrder::StayBack => "Never leaves his defensive post to join attacks.",
            PlayerOrder::PressMore => "Closes the ball down harder and sooner.",
            PlayerOrder::TackleHarder => "Goes into tackles harder (more fouls and cards too).",
            PlayerOrder::EaseOff => "Stays on his feet: fewer fouls, a useful order for a player on a booking.",
            PlayerOrder::KeepItSimple => "Plays the safe pass and does not dribble.",
            PlayerOrder::TakeThemOn => "Runs at defenders whenever he can.",
            PlayerOrder::Clear => "Forgets the orders given in this match and plays to his instructions again.",
        }
    }

    /// The order applied on top of a player's instructions. `Clear` is
    /// handled by the caller, who keeps the instructions from before.
    pub fn apply(self, pi: &mut PlayerInstructions) {
        match self {
            PlayerOrder::ManMark { target } => {
                pi.mark_player = Some(target);
                pi.mark_tightly = true;
            }
            PlayerOrder::CloseDown { target } => pi.press_player = Some(target),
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
            PlayerOrder::KeepItSimple => {
                pi.passing = -1;
                pi.dribbling = -1;
            }
            PlayerOrder::TakeThemOn => pi.dribbling = 1,
            PlayerOrder::Clear => {}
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
