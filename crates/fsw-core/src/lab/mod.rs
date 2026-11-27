//! The Developer Studio's Match lab: a test bench for the match engine.
//!
//! Pick any two sides (clubs, a custom XI or a synthetic side), edit both
//! tactics, line-ups and any player's attributes (1 to 200% of the original),
//! set the conditions and a lab-only set of engine numbers, then watch one
//! match at any speed or run long series, A/B tests, sweeps and attribute
//! impact reports, with live statistics, bookmarks of odd moments and a
//! detector for impossible ones.
//!
//! Nothing here touches the match engine's internals. The lab builds
//! [`TeamSheet`]s, plays them through the engine's public [`LiveMatch`] API
//! inside [`tuning::with_values`], and measures what comes out: the stats,
//! the events and notes, the analysis and the replay frames. A run never
//! writes to a save, the world or the game's own numbers; only the
//! "Use in main game" actions in [`apply`] do, each with a preview.
//!
//! [`LiveMatch`]: crate::matchsim::engine::LiveMatch
//! [`TeamSheet`]: crate::matchsim::TeamSheet

pub mod apply;
pub mod file;
pub mod live;
pub mod metrics;
pub mod probe;
pub mod report;
pub mod run;
pub mod side;
pub mod watch;

use serde::{Deserialize, Serialize};

use crate::matchsim::{MatchConditions, RefereeStyle, Weather, NEUTRAL_PITCH};
use crate::tuning::{TuningSet, Values};

pub use side::{AttrEdit, Pool, SideSetup, SideSource, Tweak};

use crate::career::Career;

/// Everything that decides how a lab match plays.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Setup {
    pub home: SideSetup,
    pub away: SideSetup,
    pub conditions: MatchConditions,
    /// The lab's own engine numbers (only those that differ from the
    /// defaults). The game's numbers are never touched by a run.
    #[serde(default)]
    pub knobs: TuningSet,
    /// Systems switched off for the run (ids from [`SWITCHES`]).
    #[serde(default)]
    pub switches: Vec<String>,
}

impl Setup {
    pub fn side(&self, t: usize) -> &SideSetup {
        if t == 0 {
            &self.home
        } else {
            &self.away
        }
    }

    pub fn side_mut(&mut self, t: usize) -> &mut SideSetup {
        if t == 0 {
            &mut self.home
        } else {
            &mut self.away
        }
    }

    /// The numbers a run plays with: the lab set with the switched-off
    /// systems on top.
    pub fn values(&self) -> Values {
        Values::of(&self.effective_knobs())
    }

    /// The lab set plus the switches, as one tuning set.
    pub fn effective_knobs(&self) -> TuningSet {
        let mut set = self.knobs.clone();
        for id in &self.switches {
            if let Some(sw) = switch(id) {
                for (key, v) in sw.knobs {
                    set.values.insert((*key).to_string(), *v);
                }
            }
        }
        set
    }
}

/// Builds both sides and the segment of settings a match or run plays.
pub fn segment(
    pool: &Pool,
    career: Option<&Career>,
    setup: &Setup,
    rules: &watch::Rules,
    id: u32,
    label: &str,
) -> Result<(live::Segment, [side::SideView; 2]), String> {
    let squads = [pool.squad(&setup.home), pool.squad(&setup.away)];
    let name = |t: usize| {
        let s = setup.side(t);
        if !s.name.is_empty() {
            s.name.clone()
        } else {
            s.club_id().and_then(|c| pool.world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| if t == 0 { "Home".into() } else { "Away".into() })
        }
    };
    let (hn, an) = (name(0), name(1));
    let home = side::build(pool, career, &setup.home, false, Some((an.as_str(), squads[1].as_slice()))).map_err(|e| format!("Home: {e}"))?;
    let away = side::build(pool, career, &setup.away, true, Some((hn.as_str(), squads[0].as_slice()))).map_err(|e| format!("Away: {e}"))?;
    let seg = live::Segment {
        id,
        label: label.to_string(),
        sheets: [home.sheet, away.sheet],
        cond: setup.conditions.clone(),
        values: setup.values(),
        manual: [!setup.home.ai, !setup.away.ai],
        mood: [setup.home.mood, setup.away.mood],
        rules: rules.clone(),
    };
    Ok((seg, [home.view, away.view]))
}

/// Neutral conditions: a standard pitch on a mild, clear day with an
/// average referee.
pub fn default_conditions(seed: u64) -> MatchConditions {
    MatchConditions {
        pitch_length: 105.0,
        pitch_width: 68.0,
        weather: Weather::Clear,
        home_advantage: true,
        referee_strictness: 50,
        referee: RefereeStyle::default(),
        pitch: NEUTRAL_PITCH,
        temperature: 14,
        knockout: false,
        seed,
        aggregate: [0, 0],
    }
}

/// A system the lab can switch off for a run, by setting engine numbers.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Switch {
    pub id: &'static str,
    pub label: &'static str,
    pub doc: &'static str,
    pub knobs: &'static [(&'static str, f64)],
}

/// Systems that can be switched off to take noise out of a test.
pub const SWITCHES: &[Switch] = &[
    Switch {
        id: "injuries",
        label: "Injuries",
        doc: "No injuries in matches, from running or from challenges.",
        knobs: &[("engine.injury_chance", 0.0), ("medical.match.prone_base", 0.0), ("medical.match.tired_base", 0.0), ("medical.match.tired_energy", 0.0)],
    },
    Switch {
        id: "fouls",
        label: "Fouls",
        doc: "Challenges are never fouls, so no free kicks, penalties or cards from them.",
        knobs: &[("engine.foul_rate", 0.0)],
    },
    Switch { id: "cards", label: "Cards", doc: "Fouls are still given but never booked.", knobs: &[("engine.card_rate", 0.0)] },
    Switch {
        id: "fatigue",
        label: "Tiredness",
        doc: "Match fitness does not drain and an empty tank costs nothing.",
        knobs: &[("engine.drain_base", 0.0), ("engine.drain_pressing", 0.0), ("engine.fatigue_loss", 0.0), ("engine.heat_drain", 1.0)],
    },
    Switch {
        id: "energy",
        label: "Short-burst energy",
        doc: "Sprints and explosive actions cost no energy.",
        knobs: &[("engine.energy.drain_sprint", 0.0), ("engine.energy.drain_action", 0.0)],
    },
    Switch {
        id: "weather",
        label: "Weather effects",
        doc: "Rain, wind, snow and heat change nothing (the sky is still drawn).",
        knobs: &[
            ("engine.rain_pass", 0.0),
            ("engine.wind_long_pass", 0.0),
            ("engine.wind_pass", 0.0),
            ("engine.snow_pass", 0.0),
            ("engine.snow_speed", 1.0),
            ("engine.heat_drain", 1.0),
        ],
    },
    Switch { id: "home", label: "Home advantage", doc: "The home side's attributes are not lifted.", knobs: &[("engine.home_advantage", 1.0)] },
    Switch { id: "mood", label: "Mood", doc: "Team and player mood do not change attributes.", knobs: &[("engine.mood_effect", 0.0)] },
];

pub fn switch(id: &str) -> Option<&'static Switch> {
    SWITCHES.iter().find(|s| s.id == id)
}

/// Lab file and command version, for files and the UI.
pub const FORMAT: u32 = 1;

#[cfg(test)]
mod tests;
