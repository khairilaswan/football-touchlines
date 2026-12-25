//! Tactics: shapes in and out of possession, team instructions, player roles
//! and instructions, set pieces, opposition instructions and line-up
//! selection.
//!
//! Everything here is read directly by the match engines, so each setting
//! changes behaviour on the pitch. Every new setting defaults to the old
//! behaviour, so older saves and AI clubs on their defaults play exactly as
//! before.

pub mod advanced;
pub mod chemistry;
pub mod custom;
pub mod orders;
pub mod phases;
pub mod roles;
pub mod setpieces;
pub mod share;
pub mod styles;
pub mod variants;
pub mod zones;

use serde::{Deserialize, Serialize};

pub use advanced::{
    ai_plan, Advanced, DefendZone, MarkingScheme, MatchPlan, MenState, Overload, OwnBox, PartnerKind, Partnership, PlanAction, PlanPreset, PlanRule, PlanWhen,
    PlannedSub, PostFocus, PressZone, ScoreState, TacticSwitch, Touchline,
};
pub use custom::{CustomRole, CustomRun, RoleTweaks, RunWhen};
pub use orders::PlayerOrder;
pub use phases::{AttackPhase, PhasePlans, PhaseSetup};
pub use roles::{
    AttackSpace, Behaviour, CrossFrom, CrossTarget, DefMovement, DribbleDirection, Duty, IpDuty, Lean, MoveZone, Movement, OopDuty, Phase, PlayerInstructions,
    Role, RoleInfo, SlotPlan,
};
pub use setpieces::{Delivery, FreeKickChoice, Job, MarkJob, Marking, Routine, RoutineKind, SetPieceTakers, SetPieces, Task, ThrowStyle};
pub use styles::{Preset, Style};

use crate::model::{Id, Player, Position};
use crate::worldgen::ability_for;
use Position::*;

/// A place in a formation. `x` runs from the team's own goal (0) to the
/// opponent's goal (1), `y` across the pitch (0 = left touchline when
/// attacking). This is where the player stands when the ball is central.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Slot {
    pub position: Position,
    pub x: f32,
    pub y: f32,
}

const fn s(position: Position, x: f32, y: f32) -> Slot {
    Slot { position, x, y }
}

const GK_SLOT: Slot = s(GK, 0.04, 0.5);
const BACK_FOUR: [Slot; 4] = [s(LB, 0.22, 0.12), s(CB, 0.2, 0.38), s(CB, 0.2, 0.62), s(RB, 0.22, 0.88)];

pub const FORMATIONS: [&str; 15] = [
    "4-4-2",
    "4-3-3",
    "4-2-3-1",
    "4-1-4-1",
    "3-5-2",
    "3-4-3",
    "5-3-2",
    "4-4-1-1",
    "4-3-1-2",
    "4-2-4",
    "3-4-2-1",
    "5-4-1",
    "4-5-1",
    "4-1-2-1-2",
    "3-4-1-2",
];

/// The eleven slots of a formation, goalkeeper first.
pub fn formation_slots(name: &str) -> Vec<Slot> {
    let rest: Vec<Slot> = match name {
        "4-3-3" => [&BACK_FOUR[..], &[s(DM, 0.33, 0.5), s(CM, 0.43, 0.32), s(CM, 0.43, 0.68), s(LW, 0.62, 0.15), s(ST, 0.68, 0.5), s(RW, 0.62, 0.85)]].concat(),
        "4-2-3-1" => {
            [&BACK_FOUR[..], &[s(DM, 0.34, 0.38), s(DM, 0.34, 0.62), s(LW, 0.56, 0.15), s(AM, 0.55, 0.5), s(RW, 0.56, 0.85), s(ST, 0.68, 0.5)]].concat()
        }
        "4-1-4-1" => {
            [&BACK_FOUR[..], &[s(DM, 0.33, 0.5), s(LW, 0.47, 0.12), s(CM, 0.45, 0.38), s(CM, 0.45, 0.62), s(RW, 0.47, 0.88), s(ST, 0.67, 0.5)]].concat()
        }
        "3-5-2" => vec![
            s(CB, 0.2, 0.28),
            s(CB, 0.19, 0.5),
            s(CB, 0.2, 0.72),
            s(LB, 0.4, 0.08),
            s(DM, 0.34, 0.5),
            s(CM, 0.43, 0.33),
            s(CM, 0.43, 0.67),
            s(RB, 0.4, 0.92),
            s(ST, 0.66, 0.4),
            s(ST, 0.66, 0.6),
        ],
        "3-4-3" => vec![
            s(CB, 0.2, 0.28),
            s(CB, 0.19, 0.5),
            s(CB, 0.2, 0.72),
            s(LB, 0.4, 0.1),
            s(CM, 0.4, 0.38),
            s(CM, 0.4, 0.62),
            s(RB, 0.4, 0.9),
            s(LW, 0.62, 0.18),
            s(ST, 0.68, 0.5),
            s(RW, 0.62, 0.82),
        ],
        "5-3-2" => vec![
            s(LB, 0.26, 0.08),
            s(CB, 0.19, 0.3),
            s(CB, 0.18, 0.5),
            s(CB, 0.19, 0.7),
            s(RB, 0.26, 0.92),
            s(CM, 0.4, 0.3),
            s(DM, 0.36, 0.5),
            s(CM, 0.4, 0.7),
            s(ST, 0.64, 0.4),
            s(ST, 0.64, 0.6),
        ],
        "4-4-1-1" => {
            [&BACK_FOUR[..], &[s(LW, 0.45, 0.12), s(CM, 0.42, 0.38), s(CM, 0.42, 0.62), s(RW, 0.45, 0.88), s(AM, 0.56, 0.5), s(ST, 0.68, 0.5)]].concat()
        }
        "4-3-1-2" => [&BACK_FOUR[..], &[s(DM, 0.33, 0.5), s(CM, 0.42, 0.3), s(CM, 0.42, 0.7), s(AM, 0.55, 0.5), s(ST, 0.67, 0.4), s(ST, 0.67, 0.6)]].concat(),
        "4-2-4" => [&BACK_FOUR[..], &[s(CM, 0.42, 0.35), s(CM, 0.42, 0.65), s(LW, 0.6, 0.12), s(ST, 0.69, 0.38), s(ST, 0.69, 0.62), s(RW, 0.6, 0.88)]].concat(),
        "3-4-2-1" => vec![
            s(CB, 0.2, 0.3),
            s(CB, 0.2, 0.5),
            s(CB, 0.2, 0.7),
            s(LB, 0.36, 0.1),
            s(CM, 0.42, 0.35),
            s(CM, 0.42, 0.65),
            s(RB, 0.36, 0.9),
            s(AM, 0.55, 0.32),
            s(AM, 0.55, 0.68),
            s(ST, 0.72, 0.5),
        ],
        "5-4-1" => vec![
            s(LB, 0.26, 0.1),
            s(CB, 0.2, 0.3),
            s(CB, 0.2, 0.5),
            s(CB, 0.2, 0.7),
            s(RB, 0.26, 0.9),
            s(LW, 0.46, 0.12),
            s(CM, 0.43, 0.35),
            s(CM, 0.43, 0.65),
            s(RW, 0.46, 0.88),
            s(ST, 0.7, 0.5),
        ],
        "4-5-1" => [&BACK_FOUR[..], &[s(LW, 0.45, 0.1), s(CM, 0.43, 0.3), s(CM, 0.43, 0.5), s(CM, 0.43, 0.7), s(RW, 0.45, 0.9), s(ST, 0.72, 0.5)]].concat(),
        "4-1-2-1-2" => [&BACK_FOUR[..], &[s(DM, 0.33, 0.5), s(CM, 0.43, 0.3), s(CM, 0.43, 0.7), s(AM, 0.54, 0.5), s(ST, 0.69, 0.38), s(ST, 0.69, 0.62)]].concat(),
        "3-4-1-2" => vec![
            s(CB, 0.2, 0.3),
            s(CB, 0.2, 0.5),
            s(CB, 0.2, 0.7),
            s(LB, 0.36, 0.1),
            s(CM, 0.43, 0.35),
            s(CM, 0.43, 0.65),
            s(RB, 0.36, 0.9),
            s(AM, 0.54, 0.5),
            s(ST, 0.69, 0.38),
            s(ST, 0.69, 0.62),
        ],
        _ => [&BACK_FOUR[..], &[s(LW, 0.45, 0.12), s(CM, 0.42, 0.38), s(CM, 0.42, 0.62), s(RW, 0.45, 0.88), s(ST, 0.66, 0.4), s(ST, 0.66, 0.6)]].concat(),
    };
    let mut slots = vec![GK_SLOT];
    slots.extend(rest);
    snap_to_spots(slots)
}

/// The named spots of the tactics board (`src/ui/pitchSpots.ts`, same
/// order and numbers): the built-in shapes start on them.
pub const PITCH_SPOTS: [(&str, Position, f32, f32); 25] = [
    ("GK", GK, 0.04, 0.5),
    ("LB", LB, 0.22, 0.1),
    ("LCB", CB, 0.2, 0.3),
    ("CB", CB, 0.2, 0.5),
    ("RCB", CB, 0.2, 0.7),
    ("RB", RB, 0.22, 0.9),
    ("LWB", LB, 0.35, 0.1),
    ("LDM", DM, 0.33, 0.3),
    ("CDM", DM, 0.33, 0.5),
    ("RDM", DM, 0.33, 0.7),
    ("RWB", RB, 0.35, 0.9),
    ("LM", LW, 0.45, 0.1),
    ("LCM", CM, 0.43, 0.3),
    ("CM", CM, 0.43, 0.5),
    ("RCM", CM, 0.43, 0.7),
    ("RM", RW, 0.45, 0.9),
    ("LW", LW, 0.58, 0.1),
    ("LAM", AM, 0.54, 0.3),
    ("CAM", AM, 0.54, 0.5),
    ("RAM", AM, 0.54, 0.7),
    ("RW", RW, 0.58, 0.9),
    ("SS", ST, 0.62, 0.5),
    ("LCF", ST, 0.69, 0.38),
    ("ST", ST, 0.73, 0.5),
    ("RCF", ST, 0.69, 0.62),
];

/// Moves each slot onto the nearest free named spot of its position (the
/// board's distance: lengthwise counts a little more). A slot with no free
/// spot of its position stays where it is.
fn snap_to_spots(slots: Vec<Slot>) -> Vec<Slot> {
    let dist = |sx: f32, sy: f32, x: f32, y: f32| ((sx - x) / 0.82).hypot(sy - y);
    let mut taken = [false; PITCH_SPOTS.len()];
    slots
        .into_iter()
        .map(|slot| {
            let best = PITCH_SPOTS
                .iter()
                .enumerate()
                .filter(|(i, (_, pos, _, _))| *pos == slot.position && !taken[*i])
                .min_by(|a, b| dist(a.1 .2, a.1 .3, slot.x, slot.y).total_cmp(&dist(b.1 .2, b.1 .3, slot.x, slot.y)));
            match best {
                Some((i, &(_, _, x, y))) => {
                    taken[i] = true;
                    Slot { x, y, ..slot }
                }
                None => slot,
            }
        })
        .collect()
}

// ---------------------------------------------------------------- shapes

/// The position a spot on the pitch plays, for custom shapes.
pub fn position_for(x: f32, y: f32) -> Position {
    let wide = (y - 0.5).abs() > 0.3;
    if x < 0.12 {
        return GK;
    }
    if x < 0.3 {
        return match () {
            _ if wide && y < 0.5 => LB,
            _ if wide => RB,
            _ => CB,
        };
    }
    if wide && x < 0.42 {
        return if y < 0.5 { LB } else { RB };
    }
    if wide {
        return if y < 0.5 { LW } else { RW };
    }
    match x {
        x if x < 0.37 => DM,
        x if x < 0.5 => CM,
        x if x < 0.6 => AM,
        _ => ST,
    }
}

/// Snaps a spot to the editor's grid and labels it with its position.
pub fn snap(x: f32, y: f32, keeper: bool) -> Slot {
    if keeper {
        return GK_SLOT;
    }
    let q = |v: f32| (v * 50.0).round() / 50.0;
    let (x, y) = (q(x).clamp(0.14, 0.78), q(y).clamp(0.04, 0.96));
    Slot { position: position_for(x, y), x, y }
}

/// Why a shape cannot be used; empty when it is fine.
pub fn shape_problems(slots: &[Slot]) -> Vec<String> {
    let mut out = Vec::new();
    if slots.len() != 11 {
        out.push(format!("A shape needs eleven players, this one has {}.", slots.len()));
        return out;
    }
    let keepers = slots.iter().filter(|s| s.position == GK).count();
    if keepers != 1 || slots[0].position != GK {
        out.push("The goalkeeper must be the first player and the only one in goal.".into());
    }
    for s in slots.iter().skip(1) {
        if !(0.12..=0.8).contains(&s.x) || !(0.02..=0.98).contains(&s.y) {
            out.push("An outfield player is placed outside the area players can start from.".into());
            break;
        }
    }
    'outer: for (i, a) in slots.iter().enumerate() {
        for b in &slots[i + 1..] {
            // About six metres apart on a normal pitch.
            let d = (((a.x - b.x) * 105.0).powi(2) + ((a.y - b.y) * 68.0).powi(2)).sqrt();
            if d < 6.0 {
                out.push("Two players stand on top of each other.".into());
                break 'outer;
            }
        }
    }
    let back = slots.iter().skip(1).filter(|s| s.x < 0.3).count();
    if back > 6 {
        out.push("No more than six players can start in the defensive third.".into());
    }
    out
}

/// The slots of `to` reordered so slot `k` goes to whoever stands at slot
/// `k` of `from`: each player moves to the nearest free spot of the other
/// shape, keepers to keepers.
pub fn map_shape(from: &[Slot], to: &[Slot]) -> Vec<Slot> {
    let mut out: Vec<Option<Slot>> = vec![None; from.len()];
    // Pair the closest player and spot first, so nobody crosses the pitch.
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for (i, a) in from.iter().enumerate() {
        for (j, b) in to.iter().enumerate() {
            let keeper = (a.position == GK) != (b.position == GK);
            let d = ((a.x - b.x) * 1.4).powi(2) + (a.y - b.y).powi(2) + if keeper { 100.0 } else { 0.0 };
            pairs.push((d, i, j));
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut used = vec![false; to.len()];
    for (_, i, j) in pairs {
        if out[i].is_none() && !used[j] {
            out[i] = Some(to[j]);
            used[j] = true;
        }
    }
    out.into_iter().enumerate().map(|(i, s)| s.unwrap_or(from[i])).collect()
}

/// The shape flipped left to right.
pub fn mirror(slots: &[Slot]) -> Vec<Slot> {
    slots
        .iter()
        .map(|s| {
            let position = match s.position {
                LB => RB,
                RB => LB,
                LW => RW,
                RW => LW,
                p => p,
            };
            Slot { position, x: s.x, y: 1.0 - s.y }
        })
        .collect()
}

// ---------------------------------------------------------------- instructions

macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $first:ident $(, $rest:ident)* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            #[default]
            $first,
            $($rest,)*
        }
    };
}
pub(crate) use choice;

choice!(
    /// Which part of the pitch to progress the ball through.
    Focus { Mixed, Left, Centre, Right, Flanks }
);
choice!(
    /// The kind of cross wide players deliver.
    CrossStyle { Mixed, Floated, Whipped, Low }
);
choice!(
    /// How long to wait before getting the ball into the box.
    Patience { Standard, EarlyCrosses, WorkIntoBox }
);
choice!(
    /// Less, standard or more of something.
    Amount { Standard, Less, More }
);
choice!(
    /// Whether passes go to feet or into space.
    Reception { Balanced, Feet, Space }
);
choice!(
    /// Overlapping and underlapping runs by the full-backs.
    SupportRuns { Balanced, OverlapLeft, OverlapRight, OverlapBoth, UnderlapLeft, UnderlapRight, UnderlapBoth }
);
choice!(
    /// How the team plays out from the back.
    BuildUp { Balanced, PlayThrough, Bypass }
);
choice!(
    /// What the team does the moment it loses the ball.
    OnLoss { Balanced, CounterPress, Regroup }
);
choice!(
    /// What the team does the moment it wins the ball.
    OnWin { Balanced, Counter, HoldShape }
);
choice!(
    /// Goal kicks and the keeper's distribution: short, mixed or long, quick
    /// throws to start a counter, or long to the target man.
    Distribution { Mixed, Short, Long, QuickThrow, TargetMan }
);
choice!(
    /// Who the keeper looks for first.
    GkTarget { Any, CentreBacks, FullBacks, Flanks, Playmaker, TargetForward, OverDefence }
);
choice!(
    /// How quickly the keeper restarts.
    GkSpeed { Balanced, SlowDown, Quickly }
);
choice!(
    /// Pressing trap: which way to show the ball carrier.
    Trap { None, Inside, Outside }
);
choice!(Tackling { Normal, StayOnFeet, GetStuckIn });
choice!(
    /// What the back line does when the ball is played forward.
    LineBehaviour { Balanced, StepUp, DropOff }
);
choice!(
    /// How hard to stop crosses.
    CrossEngagement { Balanced, Stop, Invite }
);

fn fifty() -> u8 {
    50
}

/// Team instructions. The six sliders run 0 to 100; 50 is neutral. Named
/// steps (mentality, line, pressing, line of engagement) map onto them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(from = "RawInstructions")]
pub struct Instructions {
    /// Defensive (0) to attacking (100): how far the shape pushes up and how
    /// much risk the ball carrier takes.
    pub mentality: u8,
    /// Deep (0) to high (100) defensive line.
    pub line_height: u8,
    /// Trigger press: sit off (0) to press everywhere (100).
    pub pressing: u8,
    /// Patient (0) to quick (100) decisions on the ball.
    pub tempo: u8,
    /// Narrow (0) to wide (100) shape in possession.
    pub width: u8,
    /// Short passing (0) to long balls forward (100).
    pub directness: u8,

    // ----- in possession -----
    /// Progress through: balanced, left, middle, right or both flanks.
    pub focus: Focus,
    pub reception: Reception,
    pub dribbling: Amount,
    pub support_runs: SupportRuns,
    pub patience: Patience,
    /// Shots from distance.
    pub shots: Amount,
    pub cross_style: CrossStyle,
    /// Disciplined (0) to expressive (100).
    pub creative_freedom: u8,
    /// Slow the game down when ahead.
    pub time_wasting: bool,

    // ----- build-up -----
    pub build_up: BuildUp,
    /// Goal kick length (and the keeper's distribution).
    pub distribution: Distribution,
    pub gk_target: GkTarget,
    pub gk_speed: GkSpeed,

    // ----- in transition -----
    pub on_loss: OnLoss,
    pub on_win: OnWin,

    // ----- out of possession -----
    /// Line of engagement: where the team starts to press, low (0) to high (100).
    pub engagement: u8,
    pub line_behaviour: LineBehaviour,
    pub trap: Trap,
    pub tackling: Tackling,
    pub cross_engagement: CrossEngagement,
    /// Press the keeper's short options.
    pub prevent_short_gk: bool,
    pub tight_marking: bool,

    /// The detailed instructions (half-spaces, compactness, press triggers...).
    pub advanced: Advanced,
    /// Changes for the build-up, the progression and the final third.
    #[serde(default, skip_serializing_if = "PhasePlans::is_empty")]
    pub phases: PhasePlans,
}

/// What older saves stored: every instruction that exists today, plus the
/// on/off switches that became multi-way choices.
#[derive(Deserialize)]
struct RawInstructions {
    mentality: u8,
    line_height: u8,
    pressing: u8,
    tempo: u8,
    width: u8,
    directness: u8,
    #[serde(default)]
    focus: Focus,
    #[serde(default)]
    reception: Reception,
    #[serde(default)]
    dribbling: Amount,
    #[serde(default)]
    support_runs: SupportRuns,
    #[serde(default)]
    patience: Patience,
    #[serde(default)]
    shots: Amount,
    #[serde(default)]
    cross_style: RawCrossStyle,
    #[serde(default = "fifty")]
    creative_freedom: u8,
    #[serde(default)]
    time_wasting: bool,
    #[serde(default)]
    build_up: BuildUp,
    #[serde(default)]
    distribution: Distribution,
    #[serde(default)]
    gk_target: GkTarget,
    #[serde(default)]
    gk_speed: GkSpeed,
    #[serde(default)]
    on_loss: OnLoss,
    #[serde(default)]
    on_win: OnWin,
    #[serde(default = "fifty")]
    engagement: u8,
    #[serde(default)]
    line_behaviour: LineBehaviour,
    #[serde(default)]
    trap: Trap,
    #[serde(default)]
    tackling: Tackling,
    #[serde(default)]
    cross_engagement: CrossEngagement,
    #[serde(default)]
    prevent_short_gk: bool,
    #[serde(default)]
    tight_marking: bool,
    #[serde(default)]
    advanced: Advanced,
    #[serde(default)]
    phases: PhasePlans,
    // Old switches.
    #[serde(default)]
    work_into_box: bool,
    #[serde(default)]
    shoot_on_sight: bool,
    #[serde(default)]
    dribble_more: bool,
    #[serde(default)]
    overlap_left: bool,
    #[serde(default)]
    overlap_right: bool,
    #[serde(default)]
    quick_restarts: bool,
    #[serde(default)]
    prevent_crosses: bool,
    #[serde(default)]
    offside_trap: bool,
}

#[derive(Deserialize, Default, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum RawCrossStyle {
    #[default]
    Mixed,
    Floated,
    Whipped,
    Low,
    Early,
    Byline,
}

impl From<RawInstructions> for Instructions {
    fn from(r: RawInstructions) -> Self {
        let cross_style = match r.cross_style {
            RawCrossStyle::Floated => CrossStyle::Floated,
            RawCrossStyle::Whipped => CrossStyle::Whipped,
            RawCrossStyle::Low => CrossStyle::Low,
            _ => CrossStyle::Mixed,
        };
        let mut patience = r.patience;
        if patience == Patience::Standard {
            if r.cross_style == RawCrossStyle::Early {
                patience = Patience::EarlyCrosses;
            } else if r.work_into_box || r.cross_style == RawCrossStyle::Byline {
                patience = Patience::WorkIntoBox;
            }
        }
        let support_runs = match (r.support_runs, r.overlap_left, r.overlap_right) {
            (SupportRuns::Balanced, true, true) => SupportRuns::OverlapBoth,
            (SupportRuns::Balanced, true, false) => SupportRuns::OverlapLeft,
            (SupportRuns::Balanced, false, true) => SupportRuns::OverlapRight,
            (s, _, _) => s,
        };
        let or = |a: Amount, flag: bool| if a == Amount::Standard && flag { Amount::More } else { a };
        Instructions {
            mentality: r.mentality,
            line_height: r.line_height,
            pressing: r.pressing,
            tempo: r.tempo,
            width: r.width,
            directness: r.directness,
            focus: r.focus,
            reception: r.reception,
            dribbling: or(r.dribbling, r.dribble_more),
            support_runs,
            patience,
            shots: or(r.shots, r.shoot_on_sight),
            cross_style,
            creative_freedom: r.creative_freedom,
            time_wasting: r.time_wasting,
            build_up: r.build_up,
            distribution: r.distribution,
            gk_target: r.gk_target,
            gk_speed: if r.gk_speed == GkSpeed::Balanced && r.quick_restarts { GkSpeed::Quickly } else { r.gk_speed },
            on_loss: r.on_loss,
            on_win: r.on_win,
            engagement: r.engagement,
            line_behaviour: if r.line_behaviour == LineBehaviour::Balanced && r.offside_trap { LineBehaviour::StepUp } else { r.line_behaviour },
            trap: r.trap,
            tackling: r.tackling,
            cross_engagement: if r.cross_engagement == CrossEngagement::Balanced && r.prevent_crosses { CrossEngagement::Stop } else { r.cross_engagement },
            prevent_short_gk: r.prevent_short_gk,
            tight_marking: r.tight_marking,
            advanced: r.advanced,
            phases: r.phases,
        }
    }
}

impl Default for Instructions {
    fn default() -> Self {
        Instructions::balanced()
    }
}

impl Instructions {
    pub fn balanced() -> Self {
        Instructions {
            mentality: 50,
            line_height: 50,
            pressing: 50,
            tempo: 50,
            width: 50,
            directness: 50,
            focus: Focus::Mixed,
            reception: Reception::Balanced,
            dribbling: Amount::Standard,
            support_runs: SupportRuns::Balanced,
            patience: Patience::Standard,
            shots: Amount::Standard,
            cross_style: CrossStyle::Mixed,
            creative_freedom: 50,
            time_wasting: false,
            build_up: BuildUp::Balanced,
            distribution: Distribution::Mixed,
            gk_target: GkTarget::Any,
            gk_speed: GkSpeed::Balanced,
            on_loss: OnLoss::Balanced,
            on_win: OnWin::Balanced,
            engagement: 50,
            line_behaviour: LineBehaviour::Balanced,
            trap: Trap::None,
            tackling: Tackling::Normal,
            cross_engagement: CrossEngagement::Balanced,
            prevent_short_gk: false,
            tight_marking: false,
            advanced: Advanced::default(),
            phases: PhasePlans::default(),
        }
    }

    pub(crate) fn sliders(mentality: u8, line_height: u8, pressing: u8, tempo: u8, width: u8, directness: u8) -> Self {
        Instructions { mentality, line_height, pressing, tempo, width, directness, ..Instructions::balanced() }
    }

    /// The old slider-only instructions for a manager's broad style.
    pub fn for_style(style: crate::model::PlayingStyle) -> Self {
        use crate::model::PlayingStyle;
        match style {
            PlayingStyle::Possession => Instructions::sliders(55, 60, 55, 35, 60, 20),
            PlayingStyle::Direct => Instructions::sliders(55, 45, 45, 70, 55, 85),
            PlayingStyle::Counter => Instructions::sliders(35, 30, 35, 75, 45, 65),
            PlayingStyle::Pressing => Instructions::sliders(65, 75, 85, 65, 55, 45),
            PlayingStyle::Balanced => Instructions::balanced(),
        }
    }

    /// Full-backs overlapping on a side (0 = left, 1 = right).
    pub fn overlaps(&self, right: bool) -> bool {
        use SupportRuns::*;
        matches!((self.support_runs, right), (OverlapBoth, _) | (OverlapLeft, false) | (OverlapRight, true))
    }

    /// Full-backs underlapping on a side.
    pub fn underlaps(&self, right: bool) -> bool {
        use SupportRuns::*;
        matches!((self.support_runs, right), (UnderlapBoth, _) | (UnderlapLeft, false) | (UnderlapRight, true))
    }

    /// The named mentality step for the slider value.
    pub fn mentality_name(&self) -> &'static str {
        mentality_name(self.mentality)
    }

    /// Resolves hard-conflicting team instructions so a validated tactic
    /// cannot persist mutually contradictory directives.
    pub fn sanitize_conflicts(&mut self) {
        if self.patience == Patience::WorkIntoBox && self.shots == Amount::More {
            self.shots = Amount::Standard;
        }
        if self.patience == Patience::EarlyCrosses && self.advanced.cutbacks {
            self.advanced.cutbacks = false;
        }
        if self.build_up == BuildUp::PlayThrough && self.advanced.own_box == OwnBox::Clear {
            self.advanced.own_box = OwnBox::Balanced;
        }
        if self.advanced.keeper_in_build_up && (self.advanced.own_box == OwnBox::Clear || self.distribution == Distribution::Long) {
            self.advanced.keeper_in_build_up = false;
        }
        if self.on_loss == OnLoss::Regroup && self.advanced.counter_press_secs > 0 {
            self.advanced.counter_press_secs = 0;
        }
        if self.time_wasting && self.gk_speed == GkSpeed::Quickly {
            self.gk_speed = GkSpeed::Balanced;
        }
        if self.engagement < 42 && self.prevent_short_gk {
            self.prevent_short_gk = false;
        }
        if self.line_height < 20 && self.line_behaviour == LineBehaviour::StepUp {
            self.line_behaviour = LineBehaviour::Balanced;
        }
    }
}

/// The seven named mentalities and the slider value each sets.
pub const MENTALITIES: [(&str, u8); 7] =
    [("Very defensive", 10), ("Defensive", 25), ("Cautious", 40), ("Balanced", 50), ("Positive", 60), ("Attacking", 75), ("Very attacking", 90)];

/// The nearest named mentality for a slider value.
pub fn mentality_name(v: u8) -> &'static str {
    MENTALITIES.iter().min_by_key(|(_, m)| (i16::from(*m) - i16::from(v)).abs()).map(|(n, _)| *n).unwrap_or("Balanced")
}

// ---------------------------------------------------------------- opposition

choice!(
    /// Which foot to force a player onto.
    ShowFoot { Default, Left, Right, Weaker }
);

/// An instruction about one opposition player, or whoever plays in one
/// position for them.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OppInstruction {
    pub player: Option<Id>,
    pub position: Option<Position>,
    pub tight: bool,
    /// Press less (-1) or more (1).
    pub press: Lean,
    /// Ease off (-1) or tackle harder (1).
    pub tackle: Lean,
    pub show: ShowFoot,
}

/// The instruction that applies to an opposition player: a named player
/// first, then their position.
pub fn opp_instruction(list: &[OppInstruction], id: Id, position: Position) -> Option<&OppInstruction> {
    list.iter().find(|o| o.player == Some(id)).or_else(|| list.iter().find(|o| o.player.is_none() && o.position == Some(position)))
}

// ---------------------------------------------------------------- tactic

/// FM-style personalized role and player instructions for a specific player
/// whenever they play a given position (across slots, formations and subs).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersonalizedPlan {
    pub player: Id,
    pub position: Position,
    pub plan: SlotPlan,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Tactic {
    /// The in-possession formation (and the base for familiarity).
    pub formation: String,
    pub instructions: Instructions,
    /// Player chosen for each formation slot; `None` means pick automatically.
    #[serde(default)]
    pub lineup: Vec<Option<Id>>,
    #[serde(default)]
    pub bench: Vec<Id>,
    /// When true the line-up is rebuilt before every match.
    pub auto_select: bool,
    /// Roles and instructions for each formation slot.
    #[serde(default)]
    pub plans: Vec<SlotPlan>,
    /// FM-style personalized overrides keyed by `(player, position)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub personalized: Vec<PersonalizedPlan>,
    #[serde(default)]
    pub takers: SetPieceTakers,
    /// A custom in-possession shape (eleven slots); empty uses `formation`.
    #[serde(default)]
    pub shape: Vec<Slot>,
    /// The out-of-possession formation; `None` keeps the same shape.
    #[serde(default)]
    pub oop_formation: Option<String>,
    /// The out-of-possession spot of each slot, in slot order; empty uses
    /// `oop_formation` mapped onto the shape.
    #[serde(default)]
    pub oop_shape: Vec<Slot>,
    #[serde(default)]
    pub set_pieces: SetPieces,
    #[serde(default)]
    pub opposition: Vec<OppInstruction>,
    /// The playing style this tactic started from, for display.
    #[serde(default)]
    pub style: Option<String>,
    /// In-match changes decided before kick-off.
    #[serde(default)]
    pub match_plan: MatchPlan,
}

impl Tactic {
    pub fn new(formation: &str, instructions: Instructions) -> Self {
        let formation = if FORMATIONS.contains(&formation) { formation } else { "4-4-2" };
        Tactic {
            formation: formation.to_string(),
            instructions,
            lineup: Vec::new(),
            bench: Vec::new(),
            auto_select: true,
            plans: Vec::new(),
            personalized: Vec::new(),
            takers: SetPieceTakers::default(),
            shape: Vec::new(),
            oop_formation: None,
            oop_shape: Vec::new(),
            set_pieces: SetPieces::default(),
            opposition: Vec::new(),
            style: None,
            match_plan: MatchPlan::default(),
        }
    }

    /// The in-possession slots: the custom shape when valid, else the
    /// formation's.
    pub fn slots(&self) -> Vec<Slot> {
        if self.shape.len() == 11 && shape_problems(&self.shape).is_empty() {
            return self.shape.clone();
        }
        let f = if FORMATIONS.contains(&self.formation.as_str()) { self.formation.as_str() } else { "4-4-2" };
        formation_slots(f)
    }

    /// The out-of-possession spot of each slot, in slot order.
    pub fn oop_slots(&self) -> Vec<Slot> {
        let ip = self.slots();
        if self.oop_shape.len() == ip.len() && shape_problems(&self.oop_shape).is_empty() && self.oop_shape[0].position == GK {
            return self.oop_shape.clone();
        }
        match &self.oop_formation {
            Some(f) if FORMATIONS.contains(&f.as_str()) => map_shape(&ip, &formation_slots(f)),
            _ => ip,
        }
    }

    /// One valid position-default plan per slot (defaults where unset or unsuitable).
    pub fn slot_plans(&self) -> Vec<SlotPlan> {
        plans_for_shape(&self.slots(), &self.oop_slots(), &self.plans)
    }

    /// Look up a personalized plan for `player` when playing `position`, validated for `(position, oop_position)`.
    pub fn personalized_for(&self, player: Id, position: Position, oop_position: Position) -> Option<SlotPlan> {
        self.personalized
            .iter()
            .rev()
            .find(|p| p.player == player && p.position == position)
            .map(|p| p.plan.valid_for_shape(position, oop_position))
    }

    /// Effective plans for a lineup: personalized `(player, position)` override where set, otherwise slot position default.
    pub fn effective_plans(&self, lineup: &[Option<Id>]) -> Vec<SlotPlan> {
        let ip = self.slots();
        let oop = self.oop_slots();
        let base = plans_for_shape(&ip, &oop, &self.plans);
        if self.personalized.is_empty() {
            return base;
        }
        base.into_iter()
            .enumerate()
            .map(|(k, slot_plan)| {
                let pos = ip[k].position;
                let oop_pos = oop.get(k).map(|o| o.position).unwrap_or(pos);
                lineup.get(k).and_then(|id| *id).and_then(|pid| self.personalized_for(pid, pos, oop_pos)).unwrap_or(slot_plan)
            })
            .collect()
    }

    /// Fixes everything that can be fixed and rejects what cannot.
    pub fn validated(mut self) -> Result<Self, String> {
        if !FORMATIONS.contains(&self.formation.as_str()) {
            return Err("unknown formation".into());
        }
        if let Some(f) = &self.oop_formation {
            if !FORMATIONS.contains(&f.as_str()) {
                return Err("unknown out-of-possession formation".into());
            }
        }
        // Positions follow the spots on a custom shape.
        for shape in [&mut self.shape, &mut self.oop_shape] {
            for (k, s) in shape.iter_mut().enumerate() {
                s.position = if k == 0 { GK } else { position_for(s.x, s.y) };
            }
        }
        for shape in [&self.shape, &self.oop_shape] {
            if !shape.is_empty() {
                if let Some(p) = shape_problems(shape).into_iter().next() {
                    return Err(p);
                }
            }
        }
        self.plans = self.slot_plans();
        // Clean and deduplicate personalized plans (keep latest per (player, position)).
        let mut dedup: Vec<PersonalizedPlan> = Vec::with_capacity(self.personalized.len());
        for entry in self.personalized.into_iter() {
            let cleaned = PersonalizedPlan {
                player: entry.player,
                position: entry.position,
                plan: entry.plan.valid_for(entry.position),
            };
            if let Some(existing) = dedup.iter_mut().find(|e| e.player == cleaned.player && e.position == cleaned.position) {
                *existing = cleaned;
            } else {
                dedup.push(cleaned);
            }
        }
        self.personalized = dedup;
        self.set_pieces.clean();
        self.takers.clean();
        self.opposition.retain(|o| o.player.is_some() || o.position.is_some());
        self.instructions.advanced.clean();
        self.instructions.phases.clean();
        self.instructions.sanitize_conflicts();
        self.match_plan.clean();
        Ok(self)
    }
}

/// Valid plans for a formation from a possibly stale list.
pub fn plans_for(formation: &str, plans: &[SlotPlan]) -> Vec<SlotPlan> {
    let slots = formation_slots(formation);
    plans_for_shape(&slots, &slots, plans)
}

/// Valid plans for a pair of shapes from a possibly stale list.
pub fn plans_for_shape(ip: &[Slot], oop: &[Slot], plans: &[SlotPlan]) -> Vec<SlotPlan> {
    ip.iter()
        .enumerate()
        .map(|(i, s)| {
            let op = oop.get(i).map(|o| o.position).unwrap_or(s.position);
            plans.get(i).map(|p| p.valid_for_shape(s.position, op)).unwrap_or_else(|| SlotPlan::default_for(s.position))
        })
        .collect()
}

/// A tactic kept for later, by name.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedTactic {
    pub name: String,
    pub tactic: Tactic,
}

crate::knobs! {
    KNOBS in "tactics", group "tactics", section "Squad and saved tactics";
    /// How many tactics a club can keep.
    pub MAX_SAVED: usize = 5;
    pub BENCH_SIZE: usize = 7;
}

/// How well a player suits a slot: ability recomputed for that position,
/// minus a sharp penalty when it is not one of the player's positions.
pub fn slot_rating(player: &Player, position: Position) -> f32 {
    let base = f32::from(ability_for(position, &player.attributes));
    let penalty = if player.position == position {
        0.0
    } else if player.other_positions.contains(&position) {
        4.0
    } else if position == GK || player.position == GK {
        65.0
    } else if let Some(&f) = player.familiarity.get(&position) {
        // Partly familiar: interpolate smoothly between secondary (4.0) and unfamiliar (18.0).
        let denom = f32::from(crate::model::ACCOMPLISHED().saturating_sub(1).max(1));
        18.0 - 14.0 * (f32::from(f.saturating_sub(1)) / denom).clamp(0.0, 1.0)
    } else {
        18.0
    };
    base - penalty
}

/// A chosen eleven (in slot order) and bench.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Selection {
    /// One entry per formation slot; `None` when the squad has nobody left.
    pub starters: Vec<Option<Id>>,
    pub bench: Vec<Id>,
}

/// Calibrated fitness factor: match-ready players (>= 72%) receive a gentle
/// curve so a 100%-fit out-of-position player never overrides an 86%-fit
/// natural starter, while heavily fatigued players drop off steeper.
fn fitness_factor(raw: f32) -> f32 {
    let f = raw.clamp(0.0, 1.0);
    if f >= 0.72 {
        0.92 + 0.08 * f
    } else {
        0.64 + 0.47 * f
    }
}

/// Exact rectangular Hungarian (Kuhn-Munkres) maximum-weight assignment.
/// Returns `assignment[row] = Some(col)` for each row in `0..weights.len()`.
fn hungarian_max_assign(weights: &[Vec<f32>]) -> Vec<Option<usize>> {
    let n = weights.len();
    if n == 0 {
        return Vec::new();
    }
    let m = weights[0].len();
    if m == 0 {
        return vec![None; n];
    }

    let transposed = n > m;
    let rows = if transposed { m } else { n };
    let cols = if transposed { n } else { m };

    let mut max_w = f32::NEG_INFINITY;
    for row in weights {
        for &w in row {
            if w > max_w {
                max_w = w;
            }
        }
    }
    if !max_w.is_finite() {
        max_w = 0.0;
    }

    let mut cost = vec![vec![0.0_f64; cols + 1]; rows + 1];
    for r in 1..=rows {
        for c in 1..=cols {
            let w = if transposed { weights[c - 1][r - 1] } else { weights[r - 1][c - 1] };
            cost[r][c] = f64::from(max_w - w);
        }
    }

    let mut u = vec![0.0_f64; rows + 1];
    let mut v = vec![0.0_f64; cols + 1];
    let mut p = vec![0_usize; cols + 1];
    let mut way = vec![0_usize; cols + 1];

    for i in 1..=rows {
        p[0] = i;
        let mut j0 = 0_usize;
        let mut minv = vec![f64::INFINITY; cols + 1];
        let mut used = vec![false; cols + 1];

        loop {
            used[j0] = true;
            let i0 = p[j0];
            let mut delta = f64::INFINITY;
            let mut j1 = 0_usize;

            for j in 1..=cols {
                if !used[j] {
                    let cur = cost[i0][j] - u[i0] - v[j];
                    if cur < minv[j] {
                        minv[j] = cur;
                        way[j] = j0;
                    }
                    if minv[j] < delta {
                        delta = minv[j];
                        j1 = j;
                    }
                }
            }

            for j in 0..=cols {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }

            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }

        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }

    let mut out = vec![None; n];
    for j in 1..=cols {
        if p[j] > 0 {
            if transposed {
                out[j - 1] = Some(p[j] - 1);
            } else {
                out[p[j] - 1] = Some(j - 1);
            }
        }
    }
    out
}

/// Picks the strongest available eleven for a formation, then a bench with a
/// spare goalkeeper. `fitness` scales each player's rating (0 to 1).
pub fn auto_select(formation: &str, squad: &[&Player], available: impl Fn(Id) -> bool, fitness: impl Fn(Id) -> f32) -> Selection {
    auto_select_slots(&formation_slots(formation), squad, available, fitness)
}

/// As [`auto_select`] for any shape, solved globally via Hungarian matching.
pub fn auto_select_slots(slots: &[Slot], squad: &[&Player], available: impl Fn(Id) -> bool, fitness: impl Fn(Id) -> f32) -> Selection {
    auto_select_slots_with_bench(slots, squad, available, fitness, BENCH_SIZE())
}

/// As [`auto_select_slots`], with an explicit bench size cap (for competitions
/// that specify `CompetitionRules::matchday_squad`).
pub fn auto_select_slots_with_bench(
    slots: &[Slot],
    squad: &[&Player],
    available: impl Fn(Id) -> bool,
    fitness: impl Fn(Id) -> f32,
    bench_size: usize,
) -> Selection {
    let pool: Vec<&Player> = squad.iter().copied().filter(|p| available(p.id)).collect();
    let mut starters: Vec<Option<Id>> = vec![None; slots.len()];
    if pool.is_empty() || slots.is_empty() {
        return Selection { starters, bench: Vec::new() };
    }

    let factors: Vec<f32> = pool.iter().map(|p| fitness_factor(fitness(p.id))).collect();
    let weights: Vec<Vec<f32>> = slots
        .iter()
        .map(|slot| {
            pool.iter()
                .zip(&factors)
                .map(|(player, &fac)| {
                    if (slot.position == GK) != (player.position == GK) {
                        -200.0
                    } else {
                        let natural_bonus = if player.position == slot.position { 3.5 } else { 0.0 };
                        (slot_rating(player, slot.position) + natural_bonus) * fac
                    }
                })
                .collect()
        })
        .collect();

    let assigned = hungarian_max_assign(&weights);
    let mut picked = vec![false; pool.len()];
    for (s_idx, maybe_p) in assigned.into_iter().enumerate() {
        if let Some(p_idx) = maybe_p {
            if weights[s_idx][p_idx] > -150.0 {
                starters[s_idx] = Some(pool[p_idx].id);
                picked[p_idx] = true;
            }
        }
    }

    let mut rem: Vec<&Player> = pool
        .into_iter()
        .enumerate()
        .filter(|(idx, _)| !picked[*idx])
        .map(|(_, p)| p)
        .collect();
    rem.sort_by_key(|p| std::cmp::Reverse(p.ability));
    let mut bench: Vec<Id> = Vec::new();
    if bench_size > 0 {
        if let Some(gk) = rem.iter().position(|p| p.position == GK) {
            bench.push(rem.remove(gk).id);
        }
        bench.extend(rem.iter().take(bench_size.saturating_sub(bench.len())).map(|p| p.id));
    }
    Selection { starters, bench }
}

/// A role as the tactics screen lists it.
#[derive(Debug, Clone, Serialize)]
pub struct RoleEntry {
    #[serde(flatten)]
    pub info: RoleInfo,
    pub positions: Vec<Position>,
}

/// Everything the tactics screen needs to describe the choices.
#[derive(Debug, Clone, Serialize)]
pub struct Catalogue {
    pub roles: Vec<RoleEntry>,
    /// The standard role of each position.
    pub defaults: Vec<(Position, Role)>,
    pub presets: Vec<Preset>,
    pub styles: Vec<Style>,
    pub mentalities: Vec<(String, u8)>,
    pub formations: Vec<String>,
    /// The slot positions of each formation, goalkeeper first.
    pub shapes: Vec<(String, Vec<Position>)>,
    /// The full slots (with pitch coordinates) of each formation, for drawing.
    pub layouts: Vec<(String, Vec<Slot>)>,
    pub max_saved: usize,
}

pub fn catalogue() -> Catalogue {
    let styles = styles::styles();
    Catalogue {
        roles: Role::ALL.iter().map(|&r| RoleEntry { info: r.info(), positions: Position::ALL.iter().copied().filter(|&p| r.fits(p)).collect() }).collect(),
        defaults: Position::ALL.iter().map(|&p| (p, roles::default_role(p))).collect(),
        presets: styles.iter().map(Style::preset).collect(),
        styles,
        mentalities: MENTALITIES.iter().map(|(n, v)| (n.to_string(), *v)).collect(),
        formations: FORMATIONS.iter().map(|s| s.to_string()).collect(),
        shapes: FORMATIONS.iter().map(|f| (f.to_string(), formation_slots(f).iter().map(|s| s.position).collect())).collect(),
        layouts: FORMATIONS.iter().map(|f| (f.to_string(), formation_slots(f))).collect(),
        max_saved: MAX_SAVED(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_formation_has_eleven_with_one_keeper() {
        for f in FORMATIONS {
            let slots = formation_slots(f);
            assert_eq!(slots.len(), 11, "{f}");
            assert_eq!(slots.iter().filter(|s| s.position == GK).count(), 1, "{f}");
            assert!(slots.iter().all(|s| (0.0..=1.0).contains(&s.x) && (0.0..=1.0).contains(&s.y)));
            assert!(shape_problems(&slots).is_empty(), "{f}: {:?}", shape_problems(&slots));
        }
    }

    #[test]
    fn old_switches_load_as_choices() {
        let json = r#"{"mentality":50,"line_height":50,"pressing":50,"tempo":50,"width":50,"directness":50,
            "shoot_on_sight":true,"overlap_left":true,"overlap_right":true,"offside_trap":true,"cross_style":"byline",
            "prevent_crosses":true,"quick_restarts":true,"dribble_more":true}"#;
        let i: Instructions = serde_json::from_str(json).unwrap();
        assert_eq!(i.shots, Amount::More);
        assert_eq!(i.dribbling, Amount::More);
        assert_eq!(i.support_runs, SupportRuns::OverlapBoth);
        assert_eq!(i.line_behaviour, LineBehaviour::StepUp);
        assert_eq!(i.patience, Patience::WorkIntoBox);
        assert_eq!(i.cross_engagement, CrossEngagement::Stop);
        assert_eq!(i.gk_speed, GkSpeed::Quickly);
        // Saving and loading again gives the same.
        let back: Instructions = serde_json::from_str(&serde_json::to_string(&i).unwrap()).unwrap();
        assert_eq!(back, i);
        // The six sliders alone still load as neutral everywhere else.
        let plain: Instructions = serde_json::from_str(r#"{"mentality":50,"line_height":50,"pressing":50,"tempo":50,"width":50,"directness":50}"#).unwrap();
        assert_eq!(plain, Instructions::balanced());
    }

    #[test]
    fn shapes_map_and_validate() {
        let ip = formation_slots("4-3-3");
        let oop = map_shape(&ip, &formation_slots("4-1-4-1"));
        assert_eq!(oop[0].position, GK);
        // The 4-3-3 wingers drop into the wide midfield spots.
        assert_eq!(oop[9].y < 0.3, ip[9].y < 0.3);
        let t = Tactic { oop_formation: Some("4-1-4-1".into()), ..Tactic::new("4-3-3", Instructions::balanced()) };
        assert_eq!(t.oop_slots(), oop);
        let mut bad = ip.clone();
        bad[5] = bad[6];
        assert!(!shape_problems(&bad).is_empty());
        let mut custom = ip.clone();
        custom[10] = snap(0.74, 0.3, false);
        assert!(shape_problems(&custom).is_empty());
        let t = Tactic { shape: custom.clone(), ..Tactic::new("4-3-3", Instructions::balanced()) }.validated().unwrap();
        assert_eq!(t.slots()[10].position, ST);
        for (a, b) in mirror(&mirror(&ip)).iter().zip(&ip) {
            assert_eq!(a.position, b.position);
            assert!((a.y - b.y).abs() < 1e-5);
        }
    }

    #[test]
    fn mentality_names() {
        assert_eq!(mentality_name(50), "Balanced");
        assert_eq!(mentality_name(88), "Very attacking");
        assert_eq!(mentality_name(0), "Very defensive");
    }

    #[test]
    fn sanitize_resolves_conflicting_instructions() {
        let mut ins = Instructions::balanced();
        ins.patience = Patience::WorkIntoBox;
        ins.shots = Amount::More;
        ins.time_wasting = true;
        ins.gk_speed = GkSpeed::Quickly;
        ins.engagement = 30;
        ins.prevent_short_gk = true;
        ins.line_height = 10;
        ins.line_behaviour = LineBehaviour::StepUp;
        ins.sanitize_conflicts();
        assert_eq!(ins.patience, Patience::WorkIntoBox);
        assert_eq!(ins.shots, Amount::Standard);
        assert_eq!(ins.gk_speed, GkSpeed::Balanced);
        assert!(!ins.prevent_short_gk);
        assert_eq!(ins.line_behaviour, LineBehaviour::Balanced);
        // Hit Early Crosses + Shoot on Sight is valid and preserved.
        let mut direct = Instructions::balanced();
        direct.patience = Patience::EarlyCrosses;
        direct.shots = Amount::More;
        direct.advanced.cutbacks = true;
        direct.sanitize_conflicts();
        assert_eq!(direct.patience, Patience::EarlyCrosses);
        assert_eq!(direct.shots, Amount::More);
        assert!(!direct.advanced.cutbacks);
    }

    #[test]
    fn personalized_plans_follow_player_and_position() {
        let mut t = Tactic::new("4-3-3", Instructions::balanced());
        let slots = t.slots();
        let st_idx = slots.iter().position(|s| s.position == ST).unwrap();
        let mut custom_st = SlotPlan::new(Role::TargetForward, None);
        custom_st.instructions.hold_up = true;
        t.personalized.push(PersonalizedPlan { player: 42, position: ST, plan: custom_st.clone() });
        let t = t.validated().unwrap();

        let mut lineup: Vec<Option<Id>> = vec![None; 11];
        lineup[st_idx] = Some(42);
        let eff = t.effective_plans(&lineup);
        assert_eq!(eff[st_idx].role, Role::TargetForward);
        assert!(eff[st_idx].instructions.hold_up);

        // Another player in the same ST slot gets the slot's default plan instead.
        lineup[st_idx] = Some(99);
        let eff2 = t.effective_plans(&lineup);
        assert_eq!(eff2[st_idx].role, Role::Striker);
        assert!(!eff2[st_idx].instructions.hold_up);
    }
}
