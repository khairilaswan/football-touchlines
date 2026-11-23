//! Phase setups: separate settings for the three stages of an attack.
//!
//! The team instructions describe how the side plays with the ball as a
//! whole. A phase setup changes some of them while the ball is in one part
//! of the pitch: the build-up (the team's own third), the progression (the
//! middle third) and the final third. Any setting left empty keeps the
//! team instruction, so a tactic without phase setups plays exactly as
//! before.

use serde::{Deserialize, Serialize};

use super::{Amount, Instructions, Reception};

/// The three stages of an attack, by where the ball is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AttackPhase {
    BuildUp,
    Progression,
    FinalThird,
}

impl AttackPhase {
    pub const ALL: [AttackPhase; 3] = [AttackPhase::BuildUp, AttackPhase::Progression, AttackPhase::FinalThird];

    /// The phase for the ball's position along the pitch (0 = own goal, 1 =
    /// the opponent's), in the attacking team's frame.
    pub fn at(x: f32) -> AttackPhase {
        if x < BUILD_UP_TO() {
            AttackPhase::BuildUp
        } else if x < FINAL_THIRD_FROM() {
            AttackPhase::Progression
        } else {
            AttackPhase::FinalThird
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AttackPhase::BuildUp => "Build-up",
            AttackPhase::Progression => "Progression",
            AttackPhase::FinalThird => "Final third",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            AttackPhase::BuildUp => "The ball is in your own third: playing out from the back.",
            AttackPhase::Progression => "The ball is in the middle third: moving it towards the opponent's box.",
            AttackPhase::FinalThird => "The ball is in the opponent's third: creating and finishing chances.",
        }
    }

    pub fn index(self) -> usize {
        match self {
            AttackPhase::BuildUp => 0,
            AttackPhase::Progression => 1,
            AttackPhase::FinalThird => 2,
        }
    }
}

crate::knobs! {
    KNOBS in "tactics.phases", group "tactics", section "Phase setups";
    /// Where the build-up ends, as a share of the pitch from the team's own goal.
    pub BUILD_UP_TO: f32 = 0.34 => [0.2, 0.45];
    /// Where the final third starts, as a share of the pitch from the team's own goal.
    pub FINAL_THIRD_FROM: f32 = 0.66 => [0.55, 0.8];
    /// How much of a match the quick model counts in each phase (build-up, progression, final third), for blending the setups.
    pub QUICK_WEIGHTS: [f32; 3] = [0.3, 0.45, 0.25] => labels ["Build-up", "Progression", "Final third"];
}

/// Changes to the team instructions for one phase; `None` keeps the team
/// instruction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PhaseSetup {
    pub mentality: Option<u8>,
    pub tempo: Option<u8>,
    pub width: Option<u8>,
    pub directness: Option<u8>,
    pub creative_freedom: Option<u8>,
    pub dribbling: Option<Amount>,
    pub reception: Option<Reception>,
    pub shots: Option<Amount>,
}

impl PhaseSetup {
    pub fn is_empty(&self) -> bool {
        *self == PhaseSetup::default()
    }

    /// How many settings it changes.
    pub fn changed(&self) -> usize {
        [
            self.mentality.is_some(),
            self.tempo.is_some(),
            self.width.is_some(),
            self.directness.is_some(),
            self.creative_freedom.is_some(),
            self.dribbling.is_some(),
            self.reception.is_some(),
            self.shots.is_some(),
        ]
        .iter()
        .filter(|b| **b)
        .count()
    }

    fn apply(&self, i: &mut Instructions) {
        let s = |v: &mut u8, o: Option<u8>| {
            if let Some(x) = o {
                *v = x.min(100);
            }
        };
        s(&mut i.mentality, self.mentality);
        s(&mut i.tempo, self.tempo);
        s(&mut i.width, self.width);
        s(&mut i.directness, self.directness);
        s(&mut i.creative_freedom, self.creative_freedom);
        if let Some(d) = self.dribbling {
            i.dribbling = d;
        }
        if let Some(r) = self.reception {
            i.reception = r;
        }
        if let Some(sh) = self.shots {
            i.shots = sh;
        }
    }

    fn clean(&mut self) {
        for v in [&mut self.mentality, &mut self.tempo, &mut self.width, &mut self.directness, &mut self.creative_freedom].into_iter().flatten() {
            *v = (*v).min(100);
        }
    }
}

/// The setups for the three phases of an attack.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PhasePlans {
    pub build_up: PhaseSetup,
    pub progression: PhaseSetup,
    pub final_third: PhaseSetup,
}

impl PhasePlans {
    pub fn is_empty(&self) -> bool {
        self.build_up.is_empty() && self.progression.is_empty() && self.final_third.is_empty()
    }

    pub fn get(&self, p: AttackPhase) -> &PhaseSetup {
        match p {
            AttackPhase::BuildUp => &self.build_up,
            AttackPhase::Progression => &self.progression,
            AttackPhase::FinalThird => &self.final_third,
        }
    }

    pub fn get_mut(&mut self, p: AttackPhase) -> &mut PhaseSetup {
        match p {
            AttackPhase::BuildUp => &mut self.build_up,
            AttackPhase::Progression => &mut self.progression,
            AttackPhase::FinalThird => &mut self.final_third,
        }
    }

    pub fn changed(&self) -> usize {
        self.build_up.changed() + self.progression.changed() + self.final_third.changed()
    }

    pub(crate) fn clean(&mut self) {
        self.build_up.clean();
        self.progression.clean();
        self.final_third.clean();
    }
}

impl Instructions {
    /// The instructions the team follows in one phase of an attack.
    pub fn in_phase(&self, p: AttackPhase) -> Instructions {
        let mut i = self.clone();
        self.phases.get(p).apply(&mut i);
        i
    }

    /// The three phases blended into one set of instructions, weighted by how
    /// long a match spends in each: what the quick model plays.
    pub fn blended(&self) -> Instructions {
        if self.phases.is_empty() {
            return self.clone();
        }
        let w = QUICK_WEIGHTS();
        let all: Vec<Instructions> = AttackPhase::ALL.iter().map(|&p| self.in_phase(p)).collect();
        let mix = |f: &dyn Fn(&Instructions) -> u8| -> u8 {
            let v: f32 = all.iter().zip(w.iter()).map(|(i, w)| f32::from(f(i)) * w).sum::<f32>() / w.iter().sum::<f32>().max(0.01);
            v.round().clamp(0.0, 100.0) as u8
        };
        let mut out = self.clone();
        out.mentality = mix(&|i| i.mentality);
        out.tempo = mix(&|i| i.tempo);
        out.width = mix(&|i| i.width);
        out.directness = mix(&|i| i.directness);
        out.creative_freedom = mix(&|i| i.creative_freedom);
        // Choices: the one used for most of the match.
        let main = w.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(k, _)| k).unwrap_or(1);
        out.dribbling = all[main].dribbling;
        out.reception = all[main].reception;
        // Shooting is decided in the final third.
        out.shots = all[2].shots;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_apply_where_the_ball_is() {
        let mut i = Instructions::balanced();
        assert_eq!(i.blended(), i);
        i.phases.build_up.tempo = Some(10);
        i.phases.final_third.shots = Some(Amount::More);
        assert_eq!(i.in_phase(AttackPhase::BuildUp).tempo, 10);
        assert_eq!(i.in_phase(AttackPhase::Progression).tempo, 50);
        assert_eq!(i.in_phase(AttackPhase::FinalThird).shots, Amount::More);
        let b = i.blended();
        assert!(b.tempo < 50);
        assert_eq!(b.shots, Amount::More);
        assert_eq!(AttackPhase::at(0.1), AttackPhase::BuildUp);
        assert_eq!(AttackPhase::at(0.5), AttackPhase::Progression);
        assert_eq!(AttackPhase::at(0.9), AttackPhase::FinalThird);
        // Old saves load without phases.
        let plain: Instructions = serde_json::from_str(r#"{"mentality":50,"line_height":50,"pressing":50,"tempo":50,"width":50,"directness":50}"#).unwrap();
        assert!(plain.phases.is_empty());
    }
}
