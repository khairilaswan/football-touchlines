//! One lab match, step by step: the engine's [`LiveMatch`] played with the
//! lab's numbers, measured as it goes (metrics, probe, bookmarks and the
//! detector). Watching, watched series, background series and replays all
//! play through this, so a match plays the same however it is run.

use serde::Serialize;

use super::metrics::{self, PlayerRow};
use super::probe::Probe;
use super::side::Mood;
use super::watch::{Mark, Rules, Tracker};
use crate::matchsim::engine::{LiveChunk, LiveMatch, LiveSnapshot, MatchCommand, Note, SlotPositions};
use crate::matchsim::presentation::Move;
use crate::matchsim::{MatchAnalysis, MatchConditions, MatchEvent, MatchOutcome, PeriodMark, Replay, TeamSheet};
use crate::model::{Id, Position};
use crate::tuning::{with_values, Values};

/// What a run needs to play matches: the two team sheets, the conditions,
/// the numbers and who runs each touchline. No world is needed.
#[derive(Clone)]
pub struct Segment {
    pub id: u32,
    pub label: String,
    pub sheets: [TeamSheet; 2],
    pub cond: MatchConditions,
    pub values: Values,
    /// Sides run by the lab rather than the AI manager.
    pub manual: [bool; 2],
    pub mood: [Mood; 2],
    pub rules: Rules,
}

impl Segment {
    /// The conditions for a seed.
    pub fn with_seed(&self, seed: u64) -> MatchConditions {
        MatchConditions { seed, ..self.cond.clone() }
    }
}

/// How many frames a step sends back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frames {
    /// Every frame (up to 32x).
    All,
    /// Every n-th frame and the last one (super fast speeds).
    Thin(u32),
    /// None (Fastest: only the numbers move).
    None,
}

/// What one step of a lab match produced.
#[derive(Debug, Clone, Serialize)]
pub struct Step {
    /// Frames in the replay layout (thinned or empty at high speeds).
    pub frames: Vec<i16>,
    /// The replay frame number of each sent frame.
    pub frame_numbers: Vec<u32>,
    /// Three centimetre sub-samples per frame when `Frames::All` is active.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fine: Vec<i16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ball_state: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motion: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<Move>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scans: Vec<[u32; 3]>,
    pub first_frame: u32,
    pub frame_count: u32,
    pub events: Vec<MatchEvent>,
    pub notes: Vec<Note>,
    pub periods: Vec<PeriodMark>,
    pub snapshot: LiveSnapshot,
    pub at_break: bool,
    pub finished: bool,
    /// Every metric now, [home, away], in catalogue order.
    pub metrics: metrics::Values,
    pub players: Vec<PlayerRow>,
    pub marks: Vec<Mark>,
    /// A rule asked to pause here.
    pub paused: Option<Mark>,
    /// Match seconds played so far.
    pub clock: f32,
}

/// A finished lab match.
#[derive(Debug, Clone)]
pub struct Finished {
    pub outcome: MatchOutcome,
    pub metrics: metrics::Values,
    pub players: Vec<PlayerRow>,
    pub marks: Vec<Mark>,
}

/// The probe's slot positions: a keeper in each side's first slot, and an
/// empty slot read as a midfielder.
fn probe_positions(slots: &SlotPositions) -> [[Position; 11]; 2] {
    let mut out = [[Position::CM; 11]; 2];
    for (row, side) in out.iter_mut().zip(slots) {
        if side.iter().all(Option::is_none) {
            continue;
        }
        for (o, s) in row.iter_mut().zip(side) {
            if let Some(p) = s {
                *o = *p;
            }
        }
        row[0] = Position::GK;
    }
    out
}

/// One lab match being played.
pub struct LabMatch {
    m: LiveMatch,
    values: Values,
    probe: Probe,
    tracker: Tracker,
    frames: u32,
    clock: f32,
    events: Vec<MatchEvent>,
    notes: Vec<Note>,
    team: Vec<(Id, usize)>,
    pitch: (f32, f32),
    periods: Vec<PeriodMark>,
    last: Option<LiveSnapshot>,
    /// Every mark so far (steps hand theirs out; the finished match has them all).
    marks: Vec<Mark>,
}

impl LabMatch {
    pub fn new(seg: &Segment, seed: u64) -> Self {
        let cond = seg.with_seed(seed);
        let values = seg.values.clone();
        let pitch = (cond.pitch_length, cond.pitch_width);
        let mut m = with_values(&values, || LiveMatch::new(seg.sheets[0].clone(), seg.sheets[1].clone(), cond, seg.manual));
        // The side's mood at kick-off.
        for t in 0..2 {
            let md = seg.mood[t];
            if md.mood != 0.0 || md.fire != 0.0 || md.focus != 0.0 {
                let _ = with_values(&values, || {
                    m.command(t, MatchCommand::Nudge { mood: md.mood.clamp(-1.0, 1.0), fire: md.fire.clamp(-1.0, 1.0), focus: md.focus.clamp(-1.0, 1.0) })
                });
            }
        }
        let (fps, fl) = (m.fps(), m.frame_len());
        let team = seg.sheets.iter().enumerate().flat_map(|(t, s)| s.starters.iter().chain(&s.bench).map(move |p| (p.id, t))).collect();
        LabMatch {
            probe: Probe::new(pitch.0, pitch.1, fps, fl, probe_positions(&m.slot_positions())),
            tracker: Tracker::new(&seg.rules, &seg.sheets, pitch, fps, fl),
            m,
            values,
            frames: 0,
            clock: 0.0,
            events: Vec::new(),
            notes: Vec::new(),
            team,
            pitch,
            periods: Vec::new(),
            last: None,
            marks: Vec::new(),
        }
    }

    pub fn fps(&self) -> f32 {
        self.m.fps()
    }

    pub fn frame_len(&self) -> usize {
        self.m.frame_len()
    }

    pub fn finished(&self) -> bool {
        self.m.finished()
    }

    pub fn sheets(&self) -> &[TeamSheet; 2] {
        self.m.sheets()
    }

    /// New numbers from the next step on.
    pub fn set_values(&mut self, values: Values) {
        self.values = values;
    }

    pub fn set_rules(&mut self, rules: &Rules) {
        let sheets = self.m.sheets().clone();
        let mut t = Tracker::new(rules, &sheets, self.pitch, self.fps(), self.frame_len());
        if let Some(s) = &self.last {
            t.set_players(&s.players);
        }
        t.add_periods(&self.periods);
        self.tracker = t;
    }

    /// A change from the lab's touchline (substitution, tactic, order...).
    pub fn command(&mut self, team: usize, cmd: MatchCommand) -> Result<String, String> {
        let values = self.values.clone();
        let out = with_values(&values, || self.m.command(team, cmd));
        if out.is_ok() {
            let snap = self.m.snapshot();
            self.refresh(&snap);
            self.last = Some(snap);
        }
        out
    }

    pub fn snapshot(&self) -> LiveSnapshot {
        self.m.snapshot()
    }

    fn refresh(&mut self, snap: &LiveSnapshot) {
        let mut slots: SlotPositions = [[None; 11]; 2];
        for p in snap.players.iter() {
            if let Some(s) = p.slot {
                let s = usize::from(s);
                if s < 22 {
                    slots[s / 11][s % 11] = Some(p.position);
                }
            }
        }
        self.probe.set_positions(probe_positions(&slots));
        self.tracker.set_players(&snap.players);
    }

    /// Feeds a step's frames to the probe, with each change of positions
    /// from the frame it shows in, so the numbers do not depend on how long
    /// the steps are.
    fn feed_probe(&mut self, chunk: &LiveChunk) {
        let fl = self.frame_len();
        let mut from = 0;
        for (frame, slots) in &chunk.shapes {
            let to = (frame.saturating_sub(chunk.first_frame) as usize * fl).clamp(from, chunk.frames.len());
            self.probe.feed(&chunk.frames[from..to]);
            self.probe.set_positions(probe_positions(slots));
            from = to;
        }
        self.probe.feed(&chunk.frames[from..]);
    }

    /// The numbers so far.
    pub fn measure(&self, snap: &LiveSnapshot, finished: bool, penalties: Option<(u8, u8)>, analysis: Option<&MatchAnalysis>) -> metrics::Values {
        measure(&self.probe, &self.events, &self.notes, &self.team, self.pitch, snap, finished, penalties, analysis)
    }

    /// Plays up to `seconds` of match time (stopping at a break or when a
    /// pausing rule fires), measuring as it goes.
    pub fn step(&mut self, seconds: f32, frames: Frames, measure: bool) -> Step {
        let values = self.values.clone();
        let pause_rules = !self.tracker.rules().pause_on.is_empty();
        // With pausing rules on, play in short steps so a pause lands near its moment.
        let slice = if pause_rules { seconds.min(2.0) } else { seconds };
        let mut left = seconds.max(0.0);
        let mut out_frames = Vec::new();
        let mut numbers = Vec::new();
        let mut out_fine = Vec::new();
        let mut out_ball_state = Vec::new();
        let mut out_motion = Vec::new();
        let mut out_condition = Vec::new();
        let mut out_moves = Vec::new();
        let mut out_scans = Vec::new();
        let mut events = Vec::new();
        let mut notes = Vec::new();
        let mut periods = Vec::new();
        let mut marks = Vec::new();
        let mut at_break = false;
        let mut paused = None;
        let first_frame = self.frames;
        let snapshot = loop {
            let s = slice.min(left).max(0.0);
            let chunk: LiveChunk = with_values(&values, || self.m.advance(s));
            left -= s;
            self.clock += s;
            let fl = self.frame_len();
            let n = (chunk.frames.len() / fl) as u32;
            self.feed_probe(&chunk);
            self.tracker.add_periods(&chunk.periods);
            self.tracker.feed(&chunk.frames, &chunk.events, &chunk.notes);
            self.refresh(&chunk.snapshot);
            self.tracker.check_players(&chunk.snapshot.players);
            match frames {
                Frames::All => {
                    out_frames.extend_from_slice(&chunk.frames);
                    numbers.extend((0..n).map(|k| chunk.first_frame + k));
                    out_fine.extend_from_slice(&chunk.fine);
                    out_ball_state.extend_from_slice(&chunk.ball_state);
                    out_motion.extend_from_slice(&chunk.motion);
                    out_condition.extend_from_slice(&chunk.condition);
                    out_moves.extend(chunk.moves);
                    out_scans.extend(chunk.scans);
                }
                Frames::Thin(every) => {
                    let every = every.max(1);
                    for k in 0..n {
                        let f = chunk.first_frame + k;
                        if f % every == 0 || (k + 1 == n && left <= 0.0) {
                            out_frames.extend_from_slice(&chunk.frames[k as usize * fl..(k as usize + 1) * fl]);
                            numbers.push(f);
                        }
                    }
                }
                Frames::None => {}
            }
            self.frames += n;
            self.events.extend(chunk.events.iter().cloned());
            self.notes.extend(chunk.notes.iter().cloned());
            self.periods.extend(chunk.periods.iter().cloned());
            events.extend(chunk.events);
            notes.extend(chunk.notes);
            periods.extend(chunk.periods);
            let new = self.tracker.take();
            if paused.is_none() {
                paused = self.tracker.pauses(&new);
            }
            marks.extend(new);
            at_break |= chunk.at_break;
            let done = chunk.finished || chunk.at_break || chunk.incident.is_some();
            if done || left <= 0.0 || paused.is_some() {
                break chunk.snapshot;
            }
        };
        let finished = self.m.finished();
        let (metrics, players) = if measure || finished {
            let an = self.m.analysis();
            let v = self.measure(&snapshot, finished, None, Some(&an));
            self.tracker.check_metrics(&v, snapshot.minute);
            let more = self.tracker.take();
            if paused.is_none() {
                paused = self.tracker.pauses(&more);
            }
            marks.extend(more);
            (v, metrics::player_rows(&snapshot.players, Some(&an)))
        } else {
            (Vec::new(), Vec::new())
        };
        self.last = Some(snapshot.clone());
        self.marks.extend(marks.iter().cloned());
        Step {
            frames: out_frames,
            frame_numbers: numbers,
            fine: out_fine,
            ball_state: out_ball_state,
            motion: out_motion,
            condition: out_condition,
            moves: out_moves,
            scans: out_scans,
            first_frame,
            frame_count: self.frames,
            events,
            notes,
            periods,
            snapshot,
            at_break,
            finished,
            metrics,
            players,
            marks,
            paused,
            clock: self.clock,
        }
    }

    /// Plays to the end without measuring on the way (the background runner).
    pub fn play_out(&mut self) {
        while !self.m.finished() {
            let s = self.step(900.0, Frames::None, false);
            if s.finished {
                break;
            }
        }
    }

    /// Finishes the match (penalties if a knockout tie is level) and takes
    /// the last measurements. The replay is kept only when asked for.
    pub fn finish(mut self, keep_replay: bool) -> Finished {
        if !self.m.finished() {
            self.play_out();
        }
        let snap = self.m.snapshot();
        let an = self.m.analysis();
        let LabMatch { m, values, probe, mut tracker, events, notes, team, pitch, marks: mut all, .. } = self;
        let mut outcome = with_values(&values, || m.finish());
        let metrics = measure(&probe, &events, &notes, &team, pitch, &snap, true, outcome.penalties, Some(&an));
        let mut players = metrics::player_rows(&snap.players, Some(&an));
        for r in &mut players {
            if let Some(p) = outcome.players.iter().find(|p| p.id == r.id) {
                r.minutes = p.minutes;
                r.rating = p.rating;
            }
        }
        tracker.finish(&outcome);
        all.extend(tracker.take());
        let mut marks = all;
        marks.sort_by_key(|m| m.frame);
        if !keep_replay {
            outcome.replay = None;
        }
        Finished { outcome, metrics, players, marks }
    }
}

#[allow(clippy::too_many_arguments)]
fn measure(
    probe: &Probe,
    events: &[MatchEvent],
    notes: &[Note],
    team: &[(Id, usize)],
    pitch: (f32, f32),
    snap: &LiveSnapshot,
    finished: bool,
    penalties: Option<(u8, u8)>,
    analysis: Option<&MatchAnalysis>,
) -> metrics::Values {
    let team_of = |id: Id| team.iter().find(|(p, _)| *p == id).map(|(_, t)| *t);
    metrics::measure(&metrics::Inputs {
        score: snap.score,
        penalties,
        finished,
        stats: &snap.stats,
        analysis,
        probe: Some(probe),
        events,
        notes,
        players: &snap.players,
        pitch,
        team_of: &team_of,
    })
}

/// Plays one whole match of a segment and measures it.
pub fn play(seg: &Segment, seed: u64, keep_replay: bool) -> Finished {
    let mut m = LabMatch::new(seg, seed);
    m.play_out();
    m.finish(keep_replay)
}

/// Re-plays a match of a segment with its replay, for the viewer.
pub fn replay(seg: &Segment, seed: u64) -> (Finished, Option<Replay>) {
    let mut f = play(seg, seed, true);
    let r = f.outcome.replay.take();
    (f, r)
}
