//! Presentation telemetry only. Recording never draws randomness or changes a decision.
use serde::{Deserialize, Serialize};

/// Fixed R1 sampling cadence in recorded frames, including across live chunks.
pub const CONDITION_INTERVAL: usize = 10;
pub const CONDITION_STRIDE: usize = 22 * 2;
pub fn condition_bytes(frames: usize) -> usize {
    frames.div_ceil(CONDITION_INTERVAL) * CONDITION_STRIDE
}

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
    KeeperSet,
    Carry,
    Woodwork,
    Net,
    Bounce,
    Tackle,
    Contact,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Save {
    Set,
    Step,
    Collapse,
    Extension,
    High,
    Spread,
    Smother,
    Catch,
    Tip,
    Parry,
    Punch,
    Claim,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    Cushion,
    Across,
    Heavy,
    Close,
    Sprint,
    Roll,
    Drag,
    Feint,
    Shield,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Inside,
    Outside,
    Instep,
    Sole,
    Toe,
    Heel,
    Shin,
    Thigh,
    Chest,
    Head,
    Glove,
    Post,
    Bar,
    Grass,
    Net,
}

/// Absolute frame numbers even within live chunks. Extra fields only occur
/// for the actions that use them. Heights are in cm, directions in 1/256 turns.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Move {
    pub frame: u32,
    /// Milliseconds before the end of the frame, for contacts during flight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub early_ms: Option<u8>,
    pub slot: u8,
    pub kind: MoveKind,
    /// Position in centimetres before the engine transfers possession or
    /// resets the ball height. This belongs to the touch, not the next tick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<[i16; 3]>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spin: Option<[i8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save: Option<Save>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control: Option<Control>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<Surface>,
}

impl Move {
    pub fn new(frame: u32, slot: usize, kind: MoveKind) -> Self {
        Self {
            frame,
            early_ms: None,
            slot: slot as u8,
            kind,
            contact: None,
            left: None,
            direction: None,
            speed: None,
            jump: None,
            opponent: None,
            spin: None,
            save: None,
            control: None,
            surface: None,
        }
    }
}

pub fn bearing(x: f32, y: f32) -> u8 {
    (y.atan2(x) * (256.0 / std::f32::consts::TAU)).round() as i16 as u8
}
