//! How much of the world is simulated in detail, and fast-forward.
//!
//! **Detail levels.** Your own match is always played on the full 2D engine.
//! Every other fixture uses the instant model; those in the leagues you chose
//! to follow get the full build-up first (opposition plans, preparation
//! days, Performance Dynamics states), while fixtures in leagues outside that
//! set skip it and go straight to the result ("light"). Choose "Full" in the
//! options to give every league the full build-up.
//!
//! **Fast-forward.** While a holiday (or another long skip) runs, the game
//! turns off what nobody is there to see: Kickfeed posts and reactions, the
//! pictures that go with them, and people asking you for a word (they wait
//! until you are back).
//!
//! **Only wake what changed.** Daily jobs skip players and clubs with nothing
//! going on (fully fit players with no injury, clubs with no deals).
use serde::{Deserialize, Serialize};

use super::{profile, Career, Fixture};
use crate::model::World;

/// How much build-up fixtures far from you get.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Detail {
    /// Leagues you do not follow get the light build-up (the default).
    #[default]
    Balanced,
    /// Every fixture in the world gets the full build-up.
    Full,
}

/// The speed options saved with a career.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Speed {
    #[serde(default)]
    pub detail: Detail,
    /// Turn off Kickfeed, pictures and requests for a word on holidays.
    #[serde(default = "yes")]
    pub fast_forward: bool,
    /// True while a holiday or long skip is running (never saved).
    #[serde(skip)]
    pub skipping: bool,
}

fn yes() -> bool {
    true
}

impl Default for Speed {
    fn default() -> Self {
        Speed { detail: Detail::Balanced, fast_forward: true, skipping: false }
    }
}

/// How a fixture is simulated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// The full 2D engine (your own match).
    Engine,
    /// The instant model after the full build-up.
    Standard,
    /// The instant model straight from the team sheets.
    Light,
}

pub fn level(world: &World, career: &Career, f: &Fixture) -> Level {
    if f.home == career.club_id || f.away == career.club_id {
        return Level::Engine;
    }
    if career.speed.detail == Detail::Full || profile::is_active(world, career, f.home) || profile::is_active(world, career, f.away) {
        Level::Standard
    } else {
        Level::Light
    }
}

/// True while fast-forward is on: Kickfeed, pictures and chatter rest.
pub fn quiet(career: &Career) -> bool {
    career.speed.skipping && career.speed.fast_forward
}

/// What the options screen shows and sets.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpeedView {
    pub detail: Detail,
    pub fast_forward: bool,
    /// Cores the simulation uses.
    pub threads: usize,
    /// Leagues followed in full (0 when every league is).
    pub followed: usize,
}

pub fn view(career: &Career) -> SpeedView {
    SpeedView { detail: career.speed.detail, fast_forward: career.speed.fast_forward, threads: crate::par::threads(), followed: career.active_leagues.len() }
}

pub fn set(career: &mut Career, detail: Detail, fast_forward: bool) -> SpeedView {
    career.speed.detail = detail;
    career.speed.fast_forward = fast_forward;
    view(career)
}
