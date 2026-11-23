//! Running work on every CPU core without changing a single result.
//!
//! Every helper here returns results in the same order as its input, and
//! the callers settle anything that touches shared state afterwards in a
//! fixed order. Randomness never comes from the thread: each job carries its
//! own seed (a match's seed comes from its fixture), so a run on one core
//! and a run on sixteen give identical saves. `FSW_THREADS=1` forces one
//! core, which is how the tests prove it.
//!
//! The Developer Studio test bench plays with its own numbers on one thread
//! (`tuning::with_values`); the helpers carry those numbers to the workers.
use std::sync::OnceLock;

use rayon::prelude::*;

use crate::tuning;

static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();

/// How many cores the simulation may use (`FSW_THREADS`, else all of them,
/// keeping one free for the screen when there are four or more).
pub fn threads() -> usize {
    if let Some(n) = std::env::var("FSW_THREADS").ok().and_then(|v| v.parse::<usize>().ok()) {
        return n.max(1);
    }
    let all = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    if all >= 4 {
        all - 1
    } else {
        all
    }
}

fn pool() -> Option<&'static rayon::ThreadPool> {
    POOL.get_or_init(|| {
        let n = threads();
        (n > 1).then(|| rayon::ThreadPoolBuilder::new().num_threads(n).thread_name(|i| format!("fsw-sim-{i}")).build().ok()).flatten()
    })
    .as_ref()
}

/// `f` over every item, on all cores, results in input order. Small inputs
/// (fewer than `min` items) stay on this thread: spreading them costs more
/// than it saves.
pub fn map<T: Sync, R: Send>(items: &[T], min: usize, f: impl Fn(&T) -> R + Sync + Send) -> Vec<R> {
    let Some(pool) = pool().filter(|_| items.len() >= min.max(2)) else {
        return items.iter().map(f).collect();
    };
    let scope = tuning::scoped();
    pool.install(|| {
        items
            .par_iter()
            .map(|t| match &scope {
                Some(v) => tuning::with_values(v, || f(t)),
                None => f(t),
            })
            .collect()
    })
}

/// `f` on every item in place, on all cores.
pub fn each_mut<T: Send>(items: &mut [T], min: usize, f: impl Fn(&mut T) + Sync + Send) {
    let Some(pool) = pool().filter(|_| items.len() >= min.max(2)) else {
        items.iter_mut().for_each(f);
        return;
    };
    let scope = tuning::scoped();
    pool.install(|| {
        items.par_iter_mut().for_each(|t| match &scope {
            Some(v) => tuning::with_values(v, || f(t)),
            None => f(t),
        })
    })
}

/// Runs two jobs at once and returns both results.
pub fn join<A: Send, B: Send>(a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B + Send) -> (A, B) {
    let Some(pool) = pool() else {
        return (a(), b());
    };
    let scope = tuning::scoped();
    pool.install(|| {
        rayon::join(
            || match &scope {
                Some(v) => tuning::with_values(v, a),
                None => a(),
            },
            || match &scope {
                Some(v) => tuning::with_values(v, b),
                None => b(),
            },
        )
    })
}

/// Where a day's time goes, for the speed report (`FSW_PROFILE=1`). Costs
/// nothing when off.
pub mod profile {
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    static ON: OnceLock<bool> = OnceLock::new();
    static FORCED: AtomicBool = AtomicBool::new(false);
    static TOTALS: Mutex<BTreeMap<&'static str, (Duration, u32)>> = Mutex::new(BTreeMap::new());

    /// Turns the report on from code (the speed example does).
    pub fn enable() {
        FORCED.store(true, Ordering::Relaxed);
    }

    fn on() -> bool {
        FORCED.load(Ordering::Relaxed) || *ON.get_or_init(|| std::env::var("FSW_PROFILE").is_ok())
    }

    /// Runs `f`, adding its time to `name` when profiling.
    pub fn span<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
        if !on() {
            return f();
        }
        let t = Instant::now();
        let out = f();
        let mut m = TOTALS.lock().unwrap();
        let e = m.entry(name).or_default();
        e.0 += t.elapsed();
        e.1 += 1;
        out
    }

    /// Every span so far, slowest first, and clears them.
    pub fn take() -> Vec<(&'static str, Duration, u32)> {
        let mut m = TOTALS.lock().unwrap();
        let mut v: Vec<_> = m.iter().map(|(k, (d, n))| (*k, *d, *n)).collect();
        m.clear();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_order() {
        let v: Vec<u32> = (0..1000).collect();
        assert_eq!(map(&v, 1, |x| x * 2), v.iter().map(|x| x * 2).collect::<Vec<_>>());
    }
}
