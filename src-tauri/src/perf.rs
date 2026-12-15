//! Lightweight in-memory timing metrics for the Tauri backend.
//!
//! Tracks lock contention (`with_career`, `with_world`), autosave clone/write
//! overhead, and hot commands without touching disk or slowing down normal play.

use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;

const WINDOW_CAP: usize = 120;
const SLOW_CAP: usize = 120;
const SLOW_DUR_US: u64 = 20_000; // 20ms
const SLOW_WAIT_US: u64 = 10_000; // 10ms

struct StatBucket {
    count: u64,
    total_us: u64,
    max_us: u64,
    last_us: u64,
    window: VecDeque<u64>,
}

impl StatBucket {
    fn new() -> Self {
        Self { count: 0, total_us: 0, max_us: 0, last_us: 0, window: VecDeque::with_capacity(WINDOW_CAP) }
    }

    fn push(&mut self, us: u64) {
        self.count += 1;
        self.total_us = self.total_us.saturating_add(us);
        if us > self.max_us {
            self.max_us = us;
        }
        self.last_us = us;
        if self.window.len() >= WINDOW_CAP {
            self.window.pop_front();
        }
        self.window.push_back(us);
    }

    fn p95_us(&self) -> u64 {
        if self.window.is_empty() {
            return 0;
        }
        let mut sorted: Vec<u64> = self.window.iter().copied().collect();
        sorted.sort_unstable();
        let idx = ((sorted.len() * 95 + 99) / 100).saturating_sub(1).min(sorted.len() - 1);
        sorted[idx]
    }
}

struct SlowEntry {
    name: Cow<'static, str>,
    duration_us: u64,
    wait_us: Option<u64>,
    detail: Option<String>,
    at: Instant,
}

struct PerfStore {
    started: Instant,
    stats: HashMap<Cow<'static, str>, StatBucket>,
    recent_slow: VecDeque<SlowEntry>,
}

impl PerfStore {
    fn new() -> Self {
        Self { started: Instant::now(), stats: HashMap::new(), recent_slow: VecDeque::with_capacity(SLOW_CAP) }
    }
}

fn store() -> &'static Mutex<PerfStore> {
    static STORE: OnceLock<Mutex<PerfStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(PerfStore::new()))
}

/// Records a completed backend span with a static name.
pub(crate) fn record(name: &'static str, dur: Duration, wait: Option<Duration>, detail: Option<String>) {
    record_named(Cow::Borrowed(name), dur, wait, detail);
}

/// Records a completed backend span with a static or owned label (e.g. `cmd.<name>`).
pub(crate) fn record_named(name: impl Into<Cow<'static, str>>, dur: Duration, wait: Option<Duration>, detail: Option<String>) {
    let key: Cow<'static, str> = name.into();
    let us = dur.as_micros().min(u64::MAX as u128) as u64;
    let wait_us = wait.map(|w| w.as_micros().min(u64::MAX as u128) as u64);
    if let Ok(mut s) = store().lock() {
        let is_slow = us >= SLOW_DUR_US || wait_us.is_some_and(|w| w >= SLOW_WAIT_US);
        if let Some(bucket) = s.stats.get_mut(key.as_ref()) {
            bucket.push(us);
        } else {
            let mut bucket = StatBucket::new();
            bucket.push(us);
            s.stats.insert(key.clone(), bucket);
        }
        if is_slow {
            if s.recent_slow.len() >= SLOW_CAP {
                s.recent_slow.pop_front();
            }
            s.recent_slow.push_back(SlowEntry { name: key, duration_us: us, wait_us, detail, at: Instant::now() });
        }
    }
}

#[derive(Serialize)]
pub struct RustStat {
    name: String,
    count: u64,
    total_ms: f64,
    avg_ms: f64,
    p95_ms: f64,
    max_ms: f64,
    last_ms: f64,
}

#[derive(Serialize)]
pub struct RustSlowEvent {
    name: String,
    duration_ms: f64,
    wait_ms: Option<f64>,
    detail: Option<String>,
    age_ms: f64,
}

#[derive(Serialize)]
pub struct PerfSnapshot {
    uptime_ms: f64,
    stats: Vec<RustStat>,
    recent_slow: Vec<RustSlowEvent>,
}

fn us_to_ms(us: u64) -> f64 {
    (us as f64) / 1000.0
}

#[tauri::command(async)]
pub fn perf_snapshot() -> Result<PerfSnapshot, String> {
    let now = Instant::now();
    let s = store().lock().map_err(|e| e.to_string())?;
    let mut stats: Vec<RustStat> = s
        .stats
        .iter()
        .map(|(name, b)| RustStat {
            name: name.as_ref().to_string(),
            count: b.count,
            total_ms: us_to_ms(b.total_us),
            avg_ms: if b.count > 0 { us_to_ms(b.total_us) / (b.count as f64) } else { 0.0 },
            p95_ms: us_to_ms(b.p95_us()),
            max_ms: us_to_ms(b.max_us),
            last_ms: us_to_ms(b.last_us),
        })
        .collect();
    stats.sort_by(|a, b| b.total_ms.total_cmp(&a.total_ms));

    let recent_slow: Vec<RustSlowEvent> = s
        .recent_slow
        .iter()
        .rev()
        .map(|e| RustSlowEvent {
            name: e.name.as_ref().to_string(),
            duration_ms: us_to_ms(e.duration_us),
            wait_ms: e.wait_us.map(us_to_ms),
            detail: e.detail.clone(),
            age_ms: now.saturating_duration_since(e.at).as_secs_f64() * 1000.0,
        })
        .collect();

    Ok(PerfSnapshot { uptime_ms: now.saturating_duration_since(s.started).as_secs_f64() * 1000.0, stats, recent_slow })
}

#[tauri::command(async)]
pub fn perf_reset() -> Result<(), String> {
    let mut s = store().lock().map_err(|e| e.to_string())?;
    *s = PerfStore::new();
    Ok(())
}
