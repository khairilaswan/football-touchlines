//! Custom roles and runs a manager draws.
//!
//! A custom role is one of the game's roles with the manager's own changes
//! on top (stand higher, stay wider, make more runs, roam, take more risks,
//! press harder, shoot more, dribble more) and a name. It is kept in the
//! club's role library, can be shared with a code, and is copied into the
//! slot plan that uses it, so the match engines never look anything up.
//! Retired legends become named custom roles too (see
//! `career::tactics_plus::legends`).
//!
//! A run is a spot the manager draws on the board for one player: when the
//! moment comes (always, when the ball is on his side, in the final third
//! or on the counter) he heads for it.

use serde::{Deserialize, Serialize};

use super::roles::{Behaviour, Role};
use super::Lean;

crate::knobs! {
    KNOBS in "tactics.custom", group "tactics", section "Custom roles and drawn runs";
    /// How far up the pitch each step of "stand higher" moves a player (share of the pitch).
    pub ADVANCE_STEP: f32 = 0.03 => [0.0, 0.1];
    /// How far towards the touchline each step of "stay wider" moves a player (share of the width).
    pub WIDTH_STEP: f32 = 0.06 => [0.0, 0.2];
    /// Forward runs added by each step of "more runs".
    pub RUNS_STEP: f32 = 0.35 => [0.0, 1.0];
    /// Roaming added by each step of "roam more".
    pub ROAM_STEP: f32 = 0.04 => [0.0, 0.15];
    /// Change to risky passing, shooting and dribbling for each step (as a share).
    pub HABIT_STEP: f32 = 0.15 => [0.0, 0.5];
    /// Pressing added by each step of "press harder".
    pub PRESS_STEP: f32 = 0.25 => [0.0, 1.0];
    /// Most custom roles a club keeps in its library.
    pub MAX_LIBRARY: usize = 24 => [1, 60];
    /// How strongly a player is pulled to the spot of his drawn run (0 = not at all, 1 = straight there).
    pub RUN_PULL: f32 = 0.7 => [0.0, 1.0];
}

/// The manager's changes to a role, each from -2 to 2.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(default)]
pub struct RoleTweaks {
    /// Deeper (-) or higher (+) with the ball.
    pub advance: i8,
    /// Narrower (-) or wider (+) with the ball.
    pub width: i8,
    /// Fewer (-) or more (+) runs beyond.
    pub runs: i8,
    /// Hold the spot (-) or roam (+).
    pub roam: i8,
    /// Safer (-) or riskier (+) passes.
    pub risk: i8,
    /// Press less (-) or more (+).
    pub press: i8,
    /// Shoot less (-) or more (+).
    pub shoot: i8,
    /// Dribble less (-) or more (+).
    pub dribble: i8,
}

impl RoleTweaks {
    pub const KEYS: [(&'static str, &'static str, &'static str); 8] = [
        ("advance", "Height", "Deeper or higher with the ball"),
        ("width", "Width", "Narrower or wider with the ball"),
        ("runs", "Runs", "Fewer or more runs beyond the defence"),
        ("roam", "Freedom", "Holds his spot or roams"),
        ("risk", "Passing", "Safer or riskier passes"),
        ("press", "Pressing", "Presses less or more"),
        ("shoot", "Shooting", "Shoots less or more"),
        ("dribble", "Dribbling", "Dribbles less or more"),
    ];

    pub fn get(&self, key: &str) -> i8 {
        match key {
            "advance" => self.advance,
            "width" => self.width,
            "runs" => self.runs,
            "roam" => self.roam,
            "risk" => self.risk,
            "press" => self.press,
            "shoot" => self.shoot,
            "dribble" => self.dribble,
            _ => 0,
        }
    }

    pub fn set(&mut self, key: &str, v: i8) {
        let v = v.clamp(-2, 2);
        match key {
            "advance" => self.advance = v,
            "width" => self.width = v,
            "runs" => self.runs = v,
            "roam" => self.roam = v,
            "risk" => self.risk = v,
            "press" => self.press = v,
            "shoot" => self.shoot = v,
            "dribble" => self.dribble = v,
            _ => {}
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == RoleTweaks::default()
    }

    pub fn cleaned(mut self) -> Self {
        for (k, _, _) in Self::KEYS {
            let v = self.get(k);
            self.set(k, v);
        }
        self
    }

    /// The changes in words, for tooltips and the role list.
    pub fn describe(&self) -> Vec<String> {
        let words = |v: i8, less: &str, more: &str| -> Option<String> {
            match v {
                0 => None,
                v if v < 0 => Some(format!("{}{less}", if v <= -2 { "much " } else { "" })),
                v => Some(format!("{}{more}", if v >= 2 { "much " } else { "" })),
            }
        };
        [
            words(self.advance, "deeper", "higher"),
            words(self.width, "narrower", "wider"),
            words(self.runs, "fewer runs", "more runs"),
            words(self.roam, "holds his spot", "roams"),
            words(self.risk, "safer passes", "riskier passes"),
            words(self.press, "presses less", "presses more"),
            words(self.shoot, "shoots less", "shoots more"),
            words(self.dribble, "dribbles less", "dribbles more"),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The changes on top of a role's behaviour.
    pub fn apply(&self, b: &mut Behaviour) {
        let f = |v: i8| f32::from(v);
        b.advance += ADVANCE_STEP() * f(self.advance);
        b.width += WIDTH_STEP() * f(self.width);
        b.runs = (b.runs + RUNS_STEP() * f(self.runs)).max(0.0);
        if self.roam > 0 {
            b.roam += ROAM_STEP() * f(self.roam);
        } else if self.roam < 0 {
            b.roam = (b.roam + ROAM_STEP() * f(self.roam)).max(0.0);
            b.runs *= 1.0 + 0.2 * f(self.roam).max(-2.0);
        }
        let habit = |v: i8| (1.0 + HABIT_STEP() * f(v)).max(0.2);
        b.risk *= habit(self.risk);
        b.short *= (1.0 - 0.5 * HABIT_STEP() * f(self.risk)).max(0.2);
        b.shoot *= habit(self.shoot);
        b.dribble *= habit(self.dribble);
        b.press += PRESS_STEP() * f(self.press);
    }
}

/// A role of the manager's own: a base role, changes and a name.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CustomRole {
    /// Unique within the club's library (and the legends).
    pub id: String,
    pub name: String,
    pub base: Role,
    #[serde(default)]
    pub tweaks: RoleTweaks,
    /// What it is for, in the manager's words.
    #[serde(default)]
    pub note: String,
    /// The retired player this role is named after, for legend roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend: Option<String>,
}

impl CustomRole {
    pub fn cleaned(mut self) -> Result<Self, String> {
        self.name = self.name.trim().chars().take(40).collect();
        if self.name.is_empty() {
            return Err("A custom role needs a name.".into());
        }
        self.note = self.note.trim().chars().take(200).collect();
        self.tweaks = self.tweaks.cleaned();
        if !self.base.in_possession() {
            return Err("A custom role starts from a role that plays with the ball.".into());
        }
        Ok(self)
    }

    /// One line about what it does.
    pub fn summary(&self) -> String {
        let d = self.tweaks.describe();
        let base = self.base.info().name;
        if d.is_empty() {
            format!("A {base} as the game plays it.")
        } else {
            format!("A {base} who {}.", join(&d))
        }
    }
}

fn join(v: &[String]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        n => format!("{} and {}", v[..n - 1].join(", "), v[n - 1]),
    }
}

/// When a drawn run is made.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RunWhen {
    /// Whenever the team has the ball.
    #[default]
    Always,
    /// When the ball is on his side of the pitch.
    BallOnSide,
    /// When the ball reaches the final third.
    FinalThird,
    /// In the first seconds after winning the ball.
    Counter,
}

impl RunWhen {
    pub const ALL: [RunWhen; 4] = [RunWhen::Always, RunWhen::BallOnSide, RunWhen::FinalThird, RunWhen::Counter];

    pub fn label(self) -> &'static str {
        match self {
            RunWhen::Always => "Whenever we have the ball",
            RunWhen::BallOnSide => "When the ball is on his side",
            RunWhen::FinalThird => "When we reach the final third",
            RunWhen::Counter => "On the counter",
        }
    }
}

/// A run drawn on the board: where to go (in the team's frame, x towards the
/// opponent's goal, y from the left touchline) and when.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct CustomRun {
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub when: RunWhen,
}

impl CustomRun {
    pub fn cleaned(self) -> Self {
        CustomRun { x: self.x.clamp(0.1, 0.97), y: self.y.clamp(0.02, 0.98), when: self.when }
    }

    /// Whether the run is on: `ball` and `ball_y` are the ball's position in
    /// the team's frame, `slot_y` where the player's slot stands across the
    /// pitch, `since_won` seconds since the team won the ball.
    pub fn on(&self, ball: f32, ball_y: f32, slot_y: f32, since_won: f32) -> bool {
        match self.when {
            RunWhen::Always => true,
            RunWhen::BallOnSide => (ball_y - 0.5) * (slot_y - 0.5) > 0.0 || (slot_y - 0.5).abs() < 0.1 && (ball_y - 0.5).abs() < 0.15,
            RunWhen::FinalThird => ball > 0.62,
            RunWhen::Counter => since_won < 7.0,
        }
    }
}

/// Keeps a lean in range, for instructions set from custom roles.
pub fn lean(v: i8) -> Lean {
    v.clamp(-1, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Position;

    #[test]
    fn tweaks_change_behaviour_and_describe_themselves() {
        let base = Behaviour::neutral(Position::CM);
        let mut b = base;
        let t = RoleTweaks { advance: 2, runs: 1, shoot: -1, ..Default::default() };
        t.apply(&mut b);
        assert!(b.advance > base.advance && b.runs > base.runs && b.shoot < base.shoot);
        let r =
            CustomRole { id: "x".into(), name: " My mezzala ".into(), base: Role::Mezzala, tweaks: t, note: String::new(), legend: None }.cleaned().unwrap();
        assert_eq!(r.name, "My mezzala");
        assert!(r.summary().contains("much higher"));
        assert!(CustomRole { name: "".into(), ..r.clone() }.cleaned().is_err());
        let run = CustomRun { x: 0.8, y: 0.2, when: RunWhen::BallOnSide };
        assert!(run.on(0.5, 0.2, 0.2, 99.0));
        assert!(!run.on(0.5, 0.8, 0.2, 99.0));
    }
}
