//! Set pieces: takers, routines for corners, free kicks and throw-ins, and
//! how the team defends them.
//!
//! A routine places players on the pitch and gives each a task; the match
//! engine moves them there before the ball is delivered. With no routine
//! chosen, set pieces play exactly as they always did.

use serde::{Deserialize, Serialize};

use super::choice;
use crate::model::Id;

choice!(
    /// Where the ball is delivered.
    Delivery { Mixed, NearPost, Centre, FarPost, Short }
);
choice!(
    /// How the team defends a set piece.
    Marking { Mixed, Zonal, Man }
);
choice!(
    /// Shoot or cross from a free kick in range.
    FreeKickChoice { Auto, Shoot, Cross, Short }
);
choice!(
    /// Throw-ins: keep it short or launch it.
    ThrowStyle { Auto, Short, Long }
);
choice!(
    /// A player's job in a routine.
    Task { Auto, Target, NearPost, FarPost, Blocker, EdgeOfBox, StayBack, ShortOption, Decoy }
);
choice!(RoutineKind { Corner, FreeKick, ThrowIn });

/// One player's place and job in a routine. `slot` is the formation slot;
/// `x` and `y` are in the team's frame (x from own goal 0 to the opponent's
/// goal 1, y from the left touchline 0 to the right 1), as for the right
/// side of the pitch; the engine mirrors them for the left.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Job {
    pub slot: u8,
    pub task: Task,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Routine {
    pub name: String,
    pub kind: RoutineKind,
    #[serde(default)]
    pub delivery: Delivery,
    /// Free kicks only.
    #[serde(default)]
    pub choice: FreeKickChoice,
    /// Throw-ins only.
    #[serde(default)]
    pub throw: ThrowStyle,
    #[serde(default)]
    pub jobs: Vec<Job>,
}

impl Routine {
    /// The job of a slot, if it has one.
    pub fn job(&self, slot: usize) -> Option<&Job> {
        self.jobs.iter().find(|j| usize::from(j.slot) == slot && j.task != Task::Auto)
    }
}

/// Every set-piece setting of a tactic.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SetPieces {
    /// Saved routines; the fields below point into this list.
    pub routines: Vec<Routine>,
    pub corner_left: Option<u8>,
    pub corner_right: Option<u8>,
    pub free_kick_left: Option<u8>,
    pub free_kick_right: Option<u8>,
    pub throw_left: Option<u8>,
    pub throw_right: Option<u8>,
    /// Defending corners.
    pub corner_marking: Marking,
    /// Players left up the pitch when defending a corner (0 to 2).
    pub corner_forwards: u8,
    /// Defending free kicks into the box.
    pub free_kick_marking: Marking,
    /// Throw-ins in the team's own third: keep it or clear it.
    pub defensive_throws: ThrowStyle,
    /// Players in the wall against direct free kicks; 0 lets the keeper decide.
    pub wall: u8,
    /// Who picks up whom when defending set pieces into the box.
    pub assignments: Vec<MarkJob>,
}

/// A defending set-piece job: the player in our formation slot `slot`
/// marks the opposition player `player`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct MarkJob {
    pub slot: u8,
    pub player: Id,
}

impl SetPieces {
    pub(crate) fn clean(&mut self) {
        let n = self.routines.len();
        for r in
            [&mut self.corner_left, &mut self.corner_right, &mut self.free_kick_left, &mut self.free_kick_right, &mut self.throw_left, &mut self.throw_right]
        {
            if r.is_some_and(|i| usize::from(i) >= n) {
                *r = None;
            }
        }
        self.corner_forwards = self.corner_forwards.min(2);
        if self.wall != 0 {
            self.wall = self.wall.clamp(2, 6);
        }
        self.assignments.retain(|a| a.slot < 11);
        let mut seen = Vec::new();
        self.assignments.retain(|a| {
            let fresh = !seen.contains(&a.player);
            seen.push(a.player);
            fresh
        });
        for r in &mut self.routines {
            r.jobs.retain(|j| j.slot < 11);
            r.jobs.dedup_by_key(|j| j.slot);
            for j in &mut r.jobs {
                j.x = j.x.clamp(0.3, 0.99);
                j.y = j.y.clamp(0.01, 0.99);
            }
        }
    }

    /// The routine for a set piece on one side (`right` from the attacking
    /// team's view), if one is chosen and it is the right kind.
    pub fn routine(&self, kind: RoutineKind, right: bool) -> Option<&Routine> {
        let pick = match (kind, right) {
            (RoutineKind::Corner, false) => self.corner_left,
            (RoutineKind::Corner, true) => self.corner_right,
            (RoutineKind::FreeKick, false) => self.free_kick_left,
            (RoutineKind::FreeKick, true) => self.free_kick_right,
            (RoutineKind::ThrowIn, false) => self.throw_left,
            (RoutineKind::ThrowIn, true) => self.throw_right,
        }?;
        self.routines.get(usize::from(pick)).filter(|r| r.kind == kind)
    }
}

/// Who takes the set pieces; `None` means the best on the pitch.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SetPieceTakers {
    pub captain: Option<Id>,
    /// First choice for penalties (older saves); see `penalty_order`.
    pub penalties: Option<Id>,
    /// Direct free kicks from either side.
    pub free_kicks: Option<Id>,
    /// Corners from either side.
    pub corners: Option<Id>,
    pub corners_left: Option<Id>,
    pub corners_right: Option<Id>,
    pub free_kicks_left: Option<Id>,
    pub free_kicks_right: Option<Id>,
    /// Crosses from free kicks.
    pub free_kicks_indirect: Option<Id>,
    pub throws_left: Option<Id>,
    pub throws_right: Option<Id>,
    /// Takes long throws into the box.
    pub long_throws: Option<Id>,
    /// Penalty takers, first choice first (also the shoot-out order).
    pub penalty_order: Vec<Id>,
}

impl SetPieceTakers {
    pub(crate) fn clean(&mut self) {
        let mut seen = Vec::new();
        self.penalty_order.retain(|id| {
            let fresh = !seen.contains(id);
            seen.push(*id);
            fresh
        });
        self.penalty_order.truncate(11);
    }

    /// Penalty takers in order of preference.
    pub fn penalty_list(&self) -> Vec<Id> {
        let mut v = self.penalty_order.clone();
        if let Some(p) = self.penalties {
            if !v.contains(&p) {
                v.insert(0, p);
            }
        }
        v
    }

    pub fn corner_taker(&self, right: bool) -> Option<Id> {
        if right { self.corners_right } else { self.corners_left }.or(self.corners)
    }

    pub fn free_kick_taker(&self, right: bool) -> Option<Id> {
        if right { self.free_kicks_right } else { self.free_kicks_left }.or(self.free_kicks)
    }

    pub fn throw_taker(&self, right: bool) -> Option<Id> {
        if right {
            self.throws_right
        } else {
            self.throws_left
        }
    }
}

/// A starting routine for a kind of set piece: a target at the far post, a
/// near-post runner, a blocker, two on the edge of the box and two back.
/// Slots are the 4-4-2 slots; the editor reassigns them.
pub fn template(kind: RoutineKind, delivery: Delivery) -> Routine {
    let j = |slot: u8, task: Task, x: f32, y: f32| Job { slot, task, x, y };
    let jobs = match kind {
        RoutineKind::Corner | RoutineKind::FreeKick => vec![
            j(2, Task::Target, 0.93, 0.58),
            j(3, Task::FarPost, 0.92, 0.66),
            j(10, Task::NearPost, 0.94, 0.44),
            j(9, Task::Blocker, 0.95, 0.52),
            j(6, Task::EdgeOfBox, 0.82, 0.5),
            j(7, Task::EdgeOfBox, 0.83, 0.62),
            j(1, Task::StayBack, 0.5, 0.35),
            j(4, Task::StayBack, 0.5, 0.65),
        ],
        RoutineKind::ThrowIn => vec![j(10, Task::Target, 0.94, 0.5), j(2, Task::NearPost, 0.93, 0.6), j(9, Task::ShortOption, 0.85, 0.85)],
    };
    let name = match kind {
        RoutineKind::Corner => "Corner",
        RoutineKind::FreeKick => "Free kick",
        RoutineKind::ThrowIn => "Long throw",
    };
    Routine {
        name: name.into(),
        kind,
        delivery,
        choice: if kind == RoutineKind::FreeKick { FreeKickChoice::Cross } else { FreeKickChoice::Auto },
        throw: if kind == RoutineKind::ThrowIn { ThrowStyle::Long } else { ThrowStyle::Auto },
        jobs,
    }
}
