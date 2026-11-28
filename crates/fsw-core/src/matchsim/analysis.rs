//! What the match engine records for tactical analysis: where players
//! stood, who passed to whom, shots, defensive actions, possession by zone
//! and how set pieces went.
//!
//! Positions are in each team's own frame: x runs from its own goal (0) to
//! the opponent's (1) and y from the left touchline (0) to the right (1)
//! when attacking, so every map is drawn attacking left to right.

use serde::{Deserialize, Serialize};

use crate::model::Id;
use crate::tactics::RoutineKind;

/// Heatmap cells along the pitch.
pub const GRID_X: usize = 12;
/// Heatmap cells across the pitch.
pub const GRID_Y: usize = 8;

/// The cell of a point in the team's frame.
pub fn cell(x: f32, y: f32) -> usize {
    let cx = ((x.clamp(0.0, 0.9999)) * GRID_X as f32) as usize;
    let cy = ((y.clamp(0.0, 0.9999)) * GRID_Y as f32) as usize;
    cy * GRID_X + cx
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TeamAnalysis {
    /// Seconds with the ball in the own, middle and final third.
    pub zones: [f32; 3],
    /// Passes forward, sideways and backward.
    pub directions: [u16; 3],
    /// Completed passes between players: (passer, receiver, count).
    pub network: Vec<(Id, Id, u16)>,
    /// Where the team's players stood, sampled every two seconds.
    pub heat: Vec<u16>,
    pub crosses: u16,
    pub cutbacks: u16,
    pub switches: u16,
    pub through_balls: u16,
    pub offsides: u16,
    /// Balls won back within five seconds of losing a settled spell on the ball.
    pub counter_press_wins: u16,
    /// Balls taken off a settled opponent within 40 m of their goal.
    pub high_turnovers: u16,
    /// Team heatmap split by who had the ball (keeper left out).
    pub heat_in: Vec<u16>,
    pub heat_out: Vec<u16>,
    /// Open-play passes played from the team's own 60% of the pitch (for
    /// the opponent's PPDA).
    pub build_passes: u16,
    /// Spells on the ball the team started: balls won in open play and
    /// restarts awarded after the other side had it.
    pub possessions: u16,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlayerAnalysis {
    pub id: Id,
    pub team: u8,
    /// Average position with the ball and without it.
    pub avg_in: (f32, f32),
    pub avg_out: (f32, f32),
    pub heat: Vec<u16>,
    pub touches: u16,
    pub passes: u16,
    pub passes_completed: u16,
    pub tackles: u16,
    pub interceptions: u16,
    pub shots: u16,
    pub xg: f32,
    /// Heatmap split by who had the ball.
    pub heat_in: Vec<u16>,
    pub heat_out: Vec<u16>,
    /// Metres covered (sampled every two seconds).
    pub distance: f32,
    /// Bursts above sprinting speed.
    pub sprints: u16,
    /// Completed passes that moved the ball at least a tenth of the pitch
    /// towards goal and ended in the opponent's 60%.
    pub progressive: u16,
    /// Passes after which the receiver shot.
    pub key_passes: u16,
    /// Defenders beaten with the ball.
    pub dribbles: u16,
    #[serde(default)]
    pub shots_on_target: u16,
    /// Expected assists: xG of shots created by this player's key pass.
    #[serde(default)]
    pub xa: f32,
    #[serde(default)]
    pub dribbles_attempted: u16,
    #[serde(default)]
    pub touches_in_box: u16,
    #[serde(default)]
    pub aerials_won: u16,
    #[serde(default)]
    pub aerials_lost: u16,
    #[serde(default)]
    pub tackles_attempted: u16,
    #[serde(default)]
    pub poss_won: u16,
    #[serde(default)]
    pub fouls: u16,
    #[serde(default)]
    pub clearances: u16,
    #[serde(skip)]
    pub(crate) sums: [f32; 6],
    /// Last sampled position in metres and whether he was sprinting.
    #[serde(skip)]
    pub(crate) last: Option<(f32, f32, bool)>,
}

/// How a shot came about.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    OpenPlay,
    Counter,
    Pressing,
    Cross,
    SetPiece,
    Penalty,
}

/// One minute of the match: seconds on the ball and seconds with the ball
/// in the final third, for each team (home first).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct MinuteMark {
    pub ball: [f32; 2],
    pub final_third: [f32; 2],
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    Tackle,
    Interception,
    Foul,
    Clearance,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShotRecord {
    pub team: u8,
    pub player: Id,
    pub minute: u16,
    pub x: f32,
    pub y: f32,
    pub xg: f32,
    pub on_target: bool,
    pub goal: bool,
    pub header: bool,
    pub set_piece: bool,
    #[serde(default)]
    pub phase: Phase,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActionRecord {
    pub team: u8,
    pub player: Id,
    pub minute: u16,
    pub x: f32,
    pub y: f32,
    pub kind: ActionKind,
}

/// One pass recorded for pass maps and chances-created maps (in the team's frame).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PassRecord {
    pub team: u8,
    pub player: Id,
    #[serde(default)]
    pub receiver: Option<Id>,
    pub minute: u16,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub completed: bool,
    #[serde(default)]
    pub progressive: bool,
    #[serde(default)]
    pub key_pass: bool,
    #[serde(default)]
    pub assist: bool,
    #[serde(default)]
    pub shot_xg: f32,
}

/// One touch on the ball recorded for touch maps (in the team's frame).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TouchRecord {
    pub team: u8,
    pub player: Id,
    pub minute: u16,
    pub x: f32,
    pub y: f32,
    pub in_box: bool,
}

/// One set piece and what came of it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SetPieceRecord {
    pub team: u8,
    pub kind: RoutineKind,
    /// The routine's name, when one was used.
    pub routine: Option<String>,
    pub shot: bool,
    pub goal: bool,
    #[serde(default)]
    pub xg: f32,
}

/// Everything recorded for analysis in one match.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MatchAnalysis {
    pub teams: [TeamAnalysis; 2],
    pub players: Vec<PlayerAnalysis>,
    pub shots: Vec<ShotRecord>,
    pub actions: Vec<ActionRecord>,
    pub set_pieces: Vec<SetPieceRecord>,
    #[serde(default)]
    pub passes: Vec<PassRecord>,
    #[serde(default)]
    pub touches: Vec<TouchRecord>,
    /// Possession share in each third of the pitch, from the home side's
    /// view (own third first), as a percentage for the home side.
    pub field_tilt: f32,
    /// Minute by minute, for the momentum graph.
    pub minutes: Vec<MinuteMark>,
}

impl MatchAnalysis {
    pub(crate) fn new() -> Self {
        let mut a = MatchAnalysis::default();
        for t in &mut a.teams {
            t.heat = vec![0; GRID_X * GRID_Y];
            t.heat_in = vec![0; GRID_X * GRID_Y];
            t.heat_out = vec![0; GRID_X * GRID_Y];
        }
        a
    }

    pub(crate) fn player(&mut self, id: Id, team: u8) -> &mut PlayerAnalysis {
        if let Some(k) = self.players.iter().position(|p| p.id == id) {
            return &mut self.players[k];
        }
        let grid = || vec![0; GRID_X * GRID_Y];
        self.players.push(PlayerAnalysis { id, team, heat: grid(), heat_in: grid(), heat_out: grid(), ..PlayerAnalysis::default() });
        self.players.last_mut().unwrap()
    }

    pub(crate) fn pass(&mut self, team: usize, from: Id, to: Id) {
        let net = &mut self.teams[team].network;
        match net.iter_mut().find(|(a, b, _)| *a == from && *b == to) {
            Some(e) => e.2 += 1,
            None => net.push((from, to, 1)),
        }
    }

    /// Averages and percentages once the match is over.
    pub(crate) fn finish(&mut self) {
        for p in &mut self.players {
            let [xi, yi, ni, xo, yo, no] = p.sums;
            if ni > 0.0 {
                p.avg_in = (xi / ni, yi / ni);
            }
            if no > 0.0 {
                p.avg_out = (xo / no, yo / no);
            }
            p.xg = (p.xg * 100.0).round() / 100.0;
            p.xa = (p.xa * 100.0).round() / 100.0;
            p.distance = p.distance.round();
        }
        let final_third = [self.teams[0].zones[2], self.teams[1].zones[2]];
        let total = final_third[0] + final_third[1];
        self.field_tilt = if total > 0.0 { (final_third[0] / total * 100.0).round() } else { 50.0 };
        for t in &mut self.teams {
            for z in &mut t.zones {
                *z = z.round();
            }
        }
    }

    /// Notes a tick with the ball: `minute` is the clock minute.
    pub(crate) fn tick(&mut self, minute: usize, team: usize, final_third: bool, dt: f32) {
        if self.minutes.len() <= minute {
            self.minutes.resize(minute + 1, MinuteMark::default());
        }
        let m = &mut self.minutes[minute];
        m.ball[team] += dt;
        if final_third {
            m.final_third[team] += dt;
        }
    }

    /// How each routine did: (routine name or kind, uses, shots, goals) for a team.
    pub fn routine_summary(&self, team: u8) -> Vec<(String, u16, u16, u16)> {
        let mut out: Vec<(String, u16, u16, u16)> = Vec::new();
        for r in self.set_pieces.iter().filter(|r| r.team == team) {
            let name = r.routine.clone().unwrap_or_else(|| {
                match r.kind {
                    RoutineKind::Corner => "Corners (no routine)",
                    RoutineKind::FreeKick => "Free kicks (no routine)",
                    RoutineKind::ThrowIn => "Throw-ins (no routine)",
                }
                .to_string()
            });
            match out.iter_mut().find(|e| e.0 == name) {
                Some(e) => {
                    e.1 += 1;
                    e.2 += u16::from(r.shot);
                    e.3 += u16::from(r.goal);
                }
                None => out.push((name, 1, u16::from(r.shot), u16::from(r.goal))),
            }
        }
        out
    }
}
