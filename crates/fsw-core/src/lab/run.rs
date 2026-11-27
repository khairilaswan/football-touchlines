//! Running many lab matches: series (100 or more, or until stopped, with
//! changes picked up mid-series), and grids of variants on the same seeds
//! (A/B tests, sweeps, attribute impact reports).
//!
//! A run needs no world: only [`Segment`]s (two team sheets, conditions,
//! numbers). Results stream into a [`Control`] the UI polls, one row per
//! match, and every row carries its seed so any match can be replayed.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::live::{self, Segment};
use super::metrics;
use super::report;
use super::watch::Mark;
use crate::matchsim::{quick, MatchConditions};
use crate::model::Id;
use crate::tuning::with_values;

/// Which simulation plays the matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Sim {
    /// The full 2D engine (every metric, bookmarks and the detector).
    #[default]
    Engine,
    /// The instant result used for matches nobody watches (match stats only).
    Quick,
}

/// Which seed each match plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Seeds {
    /// `base + i` for match i (the default).
    Each { base: u64 },
    /// One seed every time: every match should come out the same.
    Same { seed: u64 },
}

impl Seeds {
    pub fn seed(&self, i: u32) -> u64 {
        match *self {
            Seeds::Each { base } => base.wrapping_add(u64::from(i)),
            Seeds::Same { seed } => seed,
        }
    }
}

/// Stop a series when its average settles.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settle {
    pub metric: String,
    #[serde(default = "match_scope")]
    pub scope: String,
    /// Stop once the standard error is at most this.
    pub error: f64,
    #[serde(default = "thirty")]
    pub min_matches: u32,
}

fn match_scope() -> String {
    "match".into()
}

fn thirty() -> u32 {
    30
}

/// When a run stops before its count.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Stop {
    pub max_seconds: Option<f64>,
    pub settle: Option<Settle>,
    /// Rule ids: stop when one of them marks a moment.
    pub on_marks: Vec<String>,
}

/// Carry fitness from each match into the next (a run of fixtures).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Carry {
    /// Fitness regained between matches (0.15 is about three days).
    pub recovery: f32,
}

/// One variant in a run: a segment of settings.
#[derive(Clone)]
pub struct Group {
    pub id: u32,
    pub label: String,
    /// The sweep value or similar, for charts.
    pub x: Option<f64>,
    pub segment: Arc<Segment>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupInfo {
    pub id: u32,
    pub label: String,
    pub x: Option<f64>,
    /// The first match index that used it (a series records mid-run changes).
    pub from: u32,
}

/// How the work is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// One setting at a time; a change applies from the next match.
    Series,
    /// Every group on every seed (A/B, sweeps, impact reports).
    Grid,
}

pub struct Job {
    pub layout: Layout,
    pub groups: Vec<Group>,
    /// Matches per group; `None` runs until stopped (at most [`MAX_MATCHES`]).
    pub per_group: Option<u32>,
    pub seeds: Seeds,
    pub stop: Stop,
    pub sim: Sim,
    pub threads: usize,
    pub carry: Option<Carry>,
}

/// The most matches one run plays.
pub const MAX_MATCHES: u32 = 50_000;

/// One finished match of a run.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    /// Order of finishing.
    pub n: u32,
    /// Match index within its group (the seed index).
    pub index: u32,
    pub group: u32,
    pub seed: u64,
    pub score: [u8; 2],
    pub penalties: Option<(u8, u8)>,
    pub metrics: metrics::Values,
    pub marks: u32,
    /// Real milliseconds it took.
    pub ms: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunMark {
    pub group: u32,
    pub index: u32,
    pub seed: u64,
    #[serde(flatten)]
    pub mark: Mark,
}

#[derive(Default)]
struct State {
    rows: Vec<Row>,
    marks: Vec<RunMark>,
    finished: bool,
    reason: Option<String>,
    match_seconds: f64,
    groups: Vec<GroupInfo>,
}

/// A run in progress: results stream in here, and `stop` ends it between matches.
pub struct Control {
    pub stop: AtomicBool,
    started: Instant,
    total: Option<u32>,
    state: Mutex<State>,
    groups: RwLock<Vec<Group>>,
    layout: Layout,
    next_group: AtomicU32,
}

/// What the UI gets on each poll.
#[derive(Debug, Clone, Serialize)]
pub struct Poll {
    pub rows: Vec<Row>,
    pub marks: Vec<RunMark>,
    pub done: u32,
    pub total: Option<u32>,
    pub elapsed: f64,
    pub finished: bool,
    pub reason: Option<String>,
    /// Match minutes played per real second, over the run.
    pub minutes_per_second: f64,
    pub eta: Option<f64>,
    pub groups: Vec<GroupInfo>,
    pub layout: Layout,
}

impl Control {
    pub fn new(job: &Job) -> Arc<Control> {
        let total = job.per_group.map(|n| n.min(MAX_MATCHES) * if job.layout == Layout::Grid { job.groups.len() as u32 } else { 1 });
        let infos = job.groups.iter().map(|g| GroupInfo { id: g.id, label: g.label.clone(), x: g.x, from: 0 }).collect();
        let next = job.groups.iter().map(|g| g.id + 1).max().unwrap_or(0);
        Arc::new(Control {
            stop: AtomicBool::new(false),
            started: Instant::now(),
            total,
            state: Mutex::new(State { groups: infos, ..Default::default() }),
            groups: RwLock::new(job.groups.clone()),
            layout: job.layout,
            next_group: AtomicU32::new(next),
        })
    }

    /// Asks the run to stop after the matches being played.
    pub fn halt(&self, reason: &str) {
        if !self.stop.swap(true, Ordering::Relaxed) {
            if let Ok(mut s) = self.state.lock() {
                s.reason.get_or_insert_with(|| reason.to_string());
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.state.lock().map(|s| s.finished).unwrap_or(true)
    }

    /// A series picks up new settings from its next match. Returns the new group id.
    pub fn change(&self, label: &str, segment: Segment) -> Result<u32, String> {
        if self.layout != Layout::Series {
            return Err("Only a series takes changes while it runs.".into());
        }
        let id = self.next_group.fetch_add(1, Ordering::Relaxed);
        let from = self.state.lock().map(|s| s.rows.len() as u32).unwrap_or(0);
        let mut g = self.groups.write().map_err(|e| e.to_string())?;
        g.push(Group { id, label: label.to_string(), x: None, segment: Arc::new(Segment { id, ..segment }) });
        if let Ok(mut s) = self.state.lock() {
            s.groups.push(GroupInfo { id, label: label.to_string(), x: None, from });
        }
        Ok(id)
    }

    /// Everything since `rows` rows and `marks` marks.
    pub fn poll(&self, rows: usize, marks: usize) -> Poll {
        let s = self.state.lock().expect("run state");
        let elapsed = self.started.elapsed().as_secs_f64();
        let done = s.rows.len() as u32;
        let rate = if elapsed > 0.0 { f64::from(done) / elapsed } else { 0.0 };
        Poll {
            rows: s.rows.get(rows..).map(|r| r.to_vec()).unwrap_or_default(),
            marks: s.marks.get(marks..).map(|r| r.to_vec()).unwrap_or_default(),
            done,
            total: self.total,
            elapsed,
            finished: s.finished,
            reason: s.reason.clone(),
            minutes_per_second: if elapsed > 0.0 { s.match_seconds / 60.0 / elapsed } else { 0.0 },
            eta: self.total.filter(|_| rate > 0.0 && !s.finished).map(|t| f64::from(t.saturating_sub(done)) / rate),
            groups: s.groups.clone(),
            layout: self.layout,
        }
    }

    /// Every row so far (for reports and exports).
    pub fn rows(&self) -> Vec<Row> {
        self.state.lock().map(|s| s.rows.clone()).unwrap_or_default()
    }

    pub fn marks(&self) -> Vec<RunMark> {
        self.state.lock().map(|s| s.marks.clone()).unwrap_or_default()
    }

    /// The settings a group played with (for replays).
    pub fn segment(&self, group: u32) -> Option<Arc<Segment>> {
        self.groups.read().ok()?.iter().find(|g| g.id == group).map(|g| g.segment.clone())
    }

    fn latest(&self) -> Option<Group> {
        self.groups.read().ok()?.last().cloned()
    }

    fn replace_latest(&self, segment: Segment) {
        if let Ok(mut g) = self.groups.write() {
            if let Some(last) = g.last_mut() {
                last.segment = Arc::new(segment);
            }
        }
    }
}

/// Plays one match and measures it.
pub fn play_match(seg: &Segment, sim: Sim, seed: u64, keep_replay: bool) -> live::Finished {
    match sim {
        Sim::Engine => live::play(seg, seed, keep_replay),
        Sim::Quick => {
            let cond = MatchConditions { seed, ..seg.cond.clone() };
            let o = with_values(&seg.values, || quick::simulate(&seg.sheets[0], &seg.sheets[1], &cond));
            let team: Vec<(Id, usize)> = seg.sheets.iter().enumerate().flat_map(|(t, s)| s.starters.iter().chain(&s.bench).map(move |p| (p.id, t))).collect();
            let team_of = |id: Id| team.iter().find(|(p, _)| *p == id).map(|(_, t)| *t);
            let metrics = metrics::measure(&metrics::Inputs {
                score: [o.home_goals, o.away_goals],
                penalties: o.penalties,
                finished: true,
                stats: &o.stats,
                analysis: None,
                probe: None,
                events: &o.events,
                notes: &o.notes,
                players: &[],
                pitch: (cond.pitch_length, cond.pitch_width),
                team_of: &team_of,
            });
            live::Finished { outcome: o, metrics, players: Vec::new(), marks: Vec::new() }
        }
    }
}

fn carry_over(seg: &Segment, f: &live::Finished, carry: Carry) -> Segment {
    let mut next = seg.clone();
    for s in &mut next.sheets {
        for p in s.starters.iter_mut().chain(s.bench.iter_mut()) {
            let after = f.outcome.players.iter().find(|x| x.id == p.id && x.minutes > 0).map(|x| x.condition_after).unwrap_or(p.condition);
            p.condition = (after + carry.recovery).clamp(0.05, 1.0);
        }
    }
    next
}

/// Plays a run to the end (or until stopped). Blocks; call it on its own thread.
pub fn run(ctrl: Arc<Control>, job: Job) {
    let limit = job.per_group.unwrap_or(MAX_MATCHES).min(MAX_MATCHES);
    let groups = job.groups.len().max(1) as u32;
    let items = match job.layout {
        Layout::Series => limit,
        Layout::Grid => limit.saturating_mul(groups),
    };
    let threads = if job.carry.is_some() { 1 } else { job.threads.clamp(1, 64) };
    let next = AtomicU32::new(0);
    let fixed: Vec<Group> = job.groups.clone();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                if ctrl.stop.load(Ordering::Relaxed) {
                    break;
                }
                if let Some(max) = job.stop.max_seconds {
                    if ctrl.started.elapsed().as_secs_f64() >= max {
                        ctrl.halt("The time limit was reached.");
                        break;
                    }
                }
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= items {
                    break;
                }
                let (index, group) = match job.layout {
                    Layout::Series => match ctrl.latest() {
                        Some(g) => (k, g),
                        None => break,
                    },
                    Layout::Grid => (k / groups, fixed[(k % groups) as usize].clone()),
                };
                let seed = job.seeds.seed(index);
                let t0 = Instant::now();
                let f = play_match(&group.segment, job.sim, seed, false);
                let ms = t0.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
                if let Some(c) = job.carry {
                    ctrl.replace_latest(carry_over(&group.segment, &f, c));
                }
                let stop_mark = f.marks.iter().find(|m| job.stop.on_marks.contains(&m.rule)).cloned();
                let match_seconds = f.outcome.events.last().map(|e| f64::from(e.minute) * 60.0).unwrap_or(5400.0).max(5400.0);
                let settled = {
                    let mut st = ctrl.state.lock().expect("run state");
                    let n = st.rows.len() as u32;
                    st.match_seconds += match_seconds;
                    st.rows.push(Row {
                        n,
                        index,
                        group: group.id,
                        seed,
                        score: [f.outcome.home_goals, f.outcome.away_goals],
                        penalties: f.outcome.penalties,
                        metrics: f.metrics,
                        marks: f.marks.len() as u32,
                        ms,
                    });
                    for m in f.marks {
                        st.marks.push(RunMark { group: group.id, index, seed, mark: m });
                    }
                    job.stop.settle.as_ref().and_then(|rule| {
                        let i = metrics::index(&rule.metric)?;
                        let xs: Vec<f64> = st.rows.iter().filter(|r| r.group == group.id).map(|r| metrics::scoped_value(&r.metrics, i, &rule.scope)).collect();
                        let stat = report::stat(&xs);
                        (stat.n >= rule.min_matches && stat.se <= rule.error)
                            .then(|| format!("{} settled at {:.3} ± {:.3} after {} matches.", rule.metric, stat.mean, stat.se, stat.n))
                    })
                };
                if let Some(m) = stop_mark {
                    ctrl.halt(&format!("Stopped at \"{}\" in match {} ({}').", m.label, index + 1, m.minute));
                }
                if let Some(reason) = settled {
                    ctrl.halt(&reason);
                }
            });
        }
    });
    if let Ok(mut s) = ctrl.state.lock() {
        s.finished = true;
        if s.reason.is_none() {
            s.reason = Some(if ctrl.stop.load(Ordering::Relaxed) { "Stopped.".into() } else { format!("Done: {} matches.", s.rows.len()) });
        }
    }
}
