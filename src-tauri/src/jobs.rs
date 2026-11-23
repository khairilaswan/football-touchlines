//! Background jobs with priorities.
//!
//! Work the player is not waiting for (autosaves, pre-writing words in idle
//! time, refreshing analytics) goes on one background worker instead of the
//! command that asked for it, so the screen never waits on it. The queue is
//! ordered by priority, then by arrival:
//!
//! - `Now`: the player is waiting (a save on exit).
//! - `Soon`: should happen promptly (an autosave).
//! - `Idle`: only when nothing the player asked for is running (pre-writing
//!   press questions, Kickfeed words and messages while a screen is read).
//!
//! What the player is looking at always goes first: every command that
//! touches the career marks itself as foreground (`foreground()`), and idle
//! jobs wait until no foreground command is running.
use std::cmp::Ordering as CmpOrdering;
use std::collections::BinaryHeap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Idle = 0,
    Soon = 1,
    Now = 2,
}

struct Job {
    priority: Priority,
    seq: u64,
    name: String,
    run: Box<dyn FnOnce() + Send>,
}

impl PartialEq for Job {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority && self.seq == other.seq
    }
}
impl Eq for Job {}
impl PartialOrd for Job {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}
impl Ord for Job {
    // Highest priority first, then first come first served.
    fn cmp(&self, other: &Self) -> CmpOrdering {
        self.priority.cmp(&other.priority).then(other.seq.cmp(&self.seq))
    }
}

struct Queue {
    heap: Mutex<BinaryHeap<Job>>,
    ready: Condvar,
    running: Mutex<Option<String>>,
    done: AtomicU64,
}

static QUEUE: OnceLock<Queue> = OnceLock::new();
static SEQ: AtomicU64 = AtomicU64::new(0);
static FOREGROUND: AtomicUsize = AtomicUsize::new(0);

fn queue() -> &'static Queue {
    QUEUE.get_or_init(|| {
        std::thread::Builder::new().name("fsw-jobs".into()).spawn(worker).expect("job worker starts");
        Queue { heap: Mutex::new(BinaryHeap::new()), ready: Condvar::new(), running: Mutex::new(None), done: AtomicU64::new(0) }
    })
}

fn worker() {
    let q = queue();
    loop {
        let job = {
            let mut heap = q.heap.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                match heap.peek() {
                    // Idle work waits while the player is waiting on something.
                    Some(j) if j.priority == Priority::Idle && FOREGROUND.load(Ordering::Relaxed) > 0 => {
                        heap = q.ready.wait_timeout(heap, Duration::from_millis(40)).map(|r| r.0).unwrap_or_else(|e| e.into_inner().0);
                    }
                    Some(_) => break heap.pop().expect("peeked"),
                    None => heap = q.ready.wait(heap).unwrap_or_else(|e| e.into_inner()),
                }
            }
        };
        *q.running.lock().unwrap_or_else(|e| e.into_inner()) = Some(job.name.clone());
        // A failing job must not take the worker down with it.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job.run));
        *q.running.lock().unwrap_or_else(|e| e.into_inner()) = None;
        q.done.fetch_add(1, Ordering::Relaxed);
    }
}

/// Queues `f` to run on the background worker.
pub fn submit(priority: Priority, name: &str, f: impl FnOnce() + Send + 'static) {
    let q = queue();
    let job = Job { priority, seq: SEQ.fetch_add(1, Ordering::Relaxed), name: name.to_string(), run: Box::new(f) };
    q.heap.lock().unwrap_or_else(|e| e.into_inner()).push(job);
    q.ready.notify_all();
}

/// Queues `f` and waits for its answer (behind more urgent jobs, ahead of
/// later ones of the same priority).
pub fn submit_wait<T: Send + 'static>(priority: Priority, name: &str, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    submit(priority, name, move || {
        let _ = tx.send(f());
    });
    rx.recv().ok()
}

/// Waits until every job queued so far at `Soon` or above has run (before
/// the window closes, so no autosave is cut off).
pub fn flush() {
    let _ = submit_wait(Priority::Soon, "flush", || ());
}

/// Marks a command the player is waiting on; idle jobs hold back meanwhile.
pub struct Foreground;

pub fn foreground() -> Foreground {
    FOREGROUND.fetch_add(1, Ordering::Relaxed);
    Foreground
}

impl Drop for Foreground {
    fn drop(&mut self) {
        FOREGROUND.fetch_sub(1, Ordering::Relaxed);
        if let Some(q) = QUEUE.get() {
            q.ready.notify_all();
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct JobsStatus {
    pub queued: usize,
    pub running: Option<String>,
    pub done: u64,
    /// Cores the simulation uses.
    pub threads: usize,
}

pub fn status() -> JobsStatus {
    let q = queue();
    JobsStatus {
        queued: q.heap.lock().map(|h| h.len()).unwrap_or(0),
        running: q.running.lock().ok().and_then(|r| r.clone()),
        done: q.done.load(Ordering::Relaxed),
        threads: fsw_core::par::threads(),
    }
}

#[tauri::command(async)]
pub(crate) fn jobs_status() -> JobsStatus {
    status()
}
