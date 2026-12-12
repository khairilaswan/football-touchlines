//! Presentation telemetry only. Recording never draws randomness or changes a decision.
use serde::{Deserialize, Serialize};

pub const MOTION_STRIDE: usize = 22 * 3;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum MoveKind {
    Control,
    Touch,
    Pass,
    Cross,
    Shot,
    Clear,
    Throw,
    Header,
    Jump,
    Dive,
    KeeperTouch,
    Tackle,
    Contact,
}

/// Absolute frame numbers even within live chunks. Extra fields only occur
/// for the actions that use them. Heights are in cm, directions in 1/256 turns.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Move {
    pub frame: u32,
    pub slot: u8,
    pub kind: MoveKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jump: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent: Option<u8>,
}

impl Move {
    pub fn new(frame: u32, slot: usize, kind: MoveKind) -> Self {
        Self { frame, slot: slot as u8, kind, left: None, direction: None, speed: None, jump: None, opponent: None }
    }
}

pub fn bearing(x: f32, y: f32) -> u8 {
    (y.atan2(x) * (256.0 / std::f32::consts::TAU)).round() as i16 as u8
}
