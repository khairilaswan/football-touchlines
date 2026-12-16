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
    /// Lost passes won without cutting them out (see `ActionKind::Recovery`).
    #[serde(default)]
    pub recoveries: u16,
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
    /// A pass cut out on its way to its man, below head height.
    Interception,
    Foul,
    Clearance,
    /// A lost pass won some other way: headed away, picked up after it had
    /// run past its man or died, or blocked as it left the boot.
    Recovery,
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

/// Action chosen by the ball carrier at a logged decision moment.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DecisionAction {
    Shot,
    #[default]
    Pass,
    Cross,
    Dribble,
    Hold,
    Clear,
}

/// A teammate who was a viable passing option at a logged decision moment.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OpenOption {
    pub id: Id,
    /// Distance from carrier to teammate in metres.
    pub dist: f32,
    /// Distance from teammate to their nearest opponent in metres.
    pub nearest_opp_dist: f32,
    /// Whether the straight passing corridor had no defender within ~2.2m.
    pub lane_clear: bool,
    /// Estimated pass completion probability (0.0..=1.0).
    pub pass_prob: f32,
    /// Estimated shot xG the receiver would have immediately on receiving.
    pub receiver_xg: f32,
    /// Rough open window in milliseconds before a defender closes the lane/receiver.
    pub window_ms: u16,
    /// Cosine similarity between carrier's facing vector and direction to teammate (-1..=1).
    pub facing_dot: f32,
    /// Teammate position in team frame (0..=1, 0..=1).
    pub pos: (f32, f32),
}

/// One high-leverage on-ball decision recorded for post-match film-room grounding.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DecisionMoment {
    pub team: u8,
    pub minute: u16,
    pub second: u8,
    /// Exact replay frame index when `record` is enabled (0 if unrecorded).
    #[serde(default)]
    pub frame: u32,
    pub actor_id: Id,
    pub action: DecisionAction,
    /// Carrier position in team frame (0..=1, 0..=1).
    pub actor_pos: (f32, f32),
    /// Immediate pressure on carrier (0.0..=1.0).
    pub pressure: f32,
    /// Carrier fitness/stamina at the moment (0.0..=1.0).
    pub stamina: f32,
    /// Score difference from actor's team perspective at that moment (goals_for - goals_against).
    pub score_diff: i8,
    /// True if the actor was forced onto their weaker foot (`foot_factor < 0.82`).
    pub weak_foot: bool,
    /// Shot xG if `action == Shot`, else 0.0.
    pub xg: f32,
    /// Target teammate ID if `action == Pass`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<Id>,
    /// Whether the chosen action succeeded (pass completed / shot on target or goal).
    pub succeeded: bool,
    /// Whether a shot resulted in a goal (guards against manager outcome bias).
    pub outcome_goal: bool,
    /// Top open teammate alternatives ranked by threat & openness.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open_teammates: Vec<OpenOption>,
}

/// One 0.5 Hz quantized pitch snapshot for arbitrary-minute lookups and off-the-ball checks.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RingSample {
    pub minute: u16,
    pub second: u8,
    /// Ball quantized `(x, y)` in 0..=200 (home attacks 0 -> 200).
    pub ball: [u8; 2],
    /// Index `0..22` of the ball holder, or `255` when free/dead.
    pub holder: u8,
    /// 22 slots * 2 bytes `(x, y)` quantized 0..=200 (0..11 home, 11..22 away; 255 = off pitch).
    pub pos: Vec<u8>,
}

/// Ultra-compact 0.5 Hz position ring kept for the most recent matches.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FrameRing {
    pub pitch_length: f32,
    pub pitch_width: f32,
    /// Starting player IDs for each of the 22 on-pitch slots (0..11 home, 11..22 away).
    pub slot_ids: Vec<Id>,
    /// Substitutions recorded as `(minute, slot_index, new_player_id)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subs: Vec<(u16, u8, Id)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<RingSample>,
}

impl FrameRing {
    /// Resolves which player occupied `slot` (0..22) at `minute`.
    pub fn player_at(&self, slot: usize, minute: u16) -> Option<Id> {
        let mut id = *self.slot_ids.get(slot)?;
        for &(m, s, new_id) in &self.subs {
            if usize::from(s) == slot && m <= minute {
                id = new_id;
            }
        }
        Some(id)
    }

    /// Finds the on-pitch slot index (0..22) of `player_id` at `minute`, if on pitch.
    pub fn slot_of(&self, player_id: Id, minute: u16) -> Option<usize> {
        (0..self.slot_ids.len()).find(|&slot| self.player_at(slot, minute) == Some(player_id))
    }

    /// Decodes a quantized coordinate byte (0..=200) into metres along `extent`.
    pub fn decode(v: u8, extent: f32) -> Option<f32> {
        if v == 255 {
            None
        } else {
            Some((f32::from(v) / 200.0) * extent)
        }
    }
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
    /// High-leverage on-ball decision logs for post-match film-room grounding.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decisions: Vec<DecisionMoment>,
    /// 0.5 Hz quantized pitch position ring for arbitrary-minute and off-the-ball queries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring: Option<FrameRing>,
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
