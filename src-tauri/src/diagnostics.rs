//! Local log and crash records, for bug reports.
//!
//! Everything stays on the player's computer. The game writes a short log to
//! `logs/football-universe.log` in its data folder, and every Rust panic also
//! goes to its own `logs/crash-<time>.txt`. The Options dialog can copy a
//! report (version, system and the end of the log) or open the folder, so a
//! player chooses what to send and where. Nothing here uses the network.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The log is moved to `.old` when it passes this size at start-up.
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
/// Crash files kept; the oldest go first.
const KEEP_CRASHES: usize = 10;
/// Log lines included in a copied report.
const REPORT_LINES: usize = 200;
const LOG_NAME: &str = "football-universe.log";

struct Diag {
    dir: PathBuf,
    version: String,
    file: Mutex<Option<File>>,
}

static DIAG: OnceLock<Diag> = OnceLock::new();

/// Starts the log in `<data>/logs` and records every panic from now on.
/// Safe to call once; later calls do nothing.
pub(crate) fn init(data_dir: &Path, version: &str) {
    let dir = data_dir.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(LOG_NAME);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG_BYTES) {
        let _ = std::fs::rename(&path, dir.join(format!("{LOG_NAME}.old")));
    }
    let file = OpenOptions::new().create(true).append(true).open(&path).ok();
    if DIAG.set(Diag { dir, version: version.to_string(), file: Mutex::new(file) }).is_err() {
        return;
    }
    log("info", &format!("Football Universe {version} started on {} {}", std::env::consts::OS, std::env::consts::ARCH));
    install_panic_hook();
}

/// Adds one line to the log. Does nothing before `init`.
pub(crate) fn log(level: &str, message: &str) {
    write_line(level, message, true);
}

/// The panic hook must not wait on the log: the panic may have happened
/// while this thread was writing it.
fn write_line(level: &str, message: &str, wait: bool) {
    let Some(d) = DIAG.get() else { return };
    // A panic elsewhere while writing poisons the lock; the file is still fine.
    let guard = if wait {
        Some(d.file.lock().unwrap_or_else(|e| e.into_inner()))
    } else {
        match d.file.try_lock() {
            Ok(g) => Some(g),
            Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    };
    let Some(mut guard) = guard else { return };
    if let Some(f) = guard.as_mut() {
        // One line per entry, so a report can take the last N lines.
        let text = message.replace(['\r', '\n'], " ⏎ ");
        let _ = writeln!(f, "{} [{level}] {text}", utc_stamp(now_secs()));
        let _ = f.flush();
    }
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".into());
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        write_line("panic", &format!("{what} at {at} (thread {thread})"), false);
        if let Some(d) = DIAG.get() {
            let trace = std::backtrace::Backtrace::force_capture();
            let secs = now_secs();
            let body = format!(
                "Football Universe {}\nTime (UTC): {}\nSystem: {} {}\nThread: {thread}\nWhere: {at}\nWhat: {what}\n\nMost panics inside a game command are caught, and the game carries on.\n\nBacktrace:\n{trace}\n",
                d.version,
                utc_stamp(secs),
                std::env::consts::OS,
                std::env::consts::ARCH,
            );
            let name = format!("crash-{}.txt", utc_stamp(secs).replace([':', ' '], "-"));
            let _ = std::fs::write(d.dir.join(name), body);
            prune_crashes(&d.dir);
        }
        previous(info);
    }));
}

/// Crash files, newest first.
fn crash_files(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("crash-") && n.ends_with(".txt")))
        .collect();
    // The names hold the time, so name order is time order.
    out.sort();
    out.reverse();
    out
}

fn prune_crashes(dir: &Path) {
    for old in crash_files(dir).into_iter().skip(KEEP_CRASHES) {
        let _ = std::fs::remove_file(old);
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// `YYYY-MM-DD HH:MM:SS` in UTC.
fn utc_stamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3_600, rem % 3_600 / 60, rem % 60)
}

/// The last `n` lines of a text file.
fn tail(path: &Path, n: usize) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Text a player can paste into a bug report: version, system, the end of
/// the log and the newest crash, if any.
#[tauri::command]
pub(crate) fn diagnostics_report() -> Result<String, String> {
    let d = DIAG.get().ok_or("The log has not started.")?;
    let mut out = format!(
        "Football Universe {}\nSystem: {} {}\nReport made (UTC): {}\n",
        d.version,
        std::env::consts::OS,
        std::env::consts::ARCH,
        utc_stamp(now_secs())
    );
    let crashes = crash_files(&d.dir);
    out.push_str(&format!("Crash records: {}\n", crashes.len()));
    if let Some(newest) = crashes.first() {
        let text = std::fs::read_to_string(newest).unwrap_or_default();
        let short: String = text.lines().take(40).collect::<Vec<_>>().join("\n");
        out.push_str(&format!("\n--- Newest crash ({}) ---\n{short}\n", newest.file_name().and_then(|n| n.to_str()).unwrap_or("")));
    }
    out.push_str(&format!("\n--- Last {REPORT_LINES} log lines ---\n{}\n", tail(&d.dir.join(LOG_NAME), REPORT_LINES)));
    Ok(out)
}

/// The folder that holds the log and crash records.
#[tauri::command]
pub(crate) fn diagnostics_folder() -> Result<String, String> {
    let d = DIAG.get().ok_or("The log has not started.")?;
    Ok(d.dir.to_string_lossy().into_owned())
}

/// Opens a folder of the game's own data in the system file browser:
/// `logs` or `careers` (the saves).
#[tauri::command]
pub(crate) fn diagnostics_open_folder(which: String) -> Result<(), String> {
    let d = DIAG.get().ok_or("The log has not started.")?;
    let data = d.dir.parent().ok_or("No data folder.")?;
    let dir = match which.as_str() {
        "logs" => d.dir.clone(),
        "careers" => data.join("careers"),
        _ => return Err("Unknown folder.".into()),
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program).arg(&dir).spawn().map(|_| ()).map_err(|e| format!("Could not open {}: {e}", dir.display()))
}

/// A problem the interface caught (a render error or an unhandled promise).
#[tauri::command]
pub(crate) fn diagnostics_log(level: String, message: String) {
    let level = if matches!(level.as_str(), "error" | "warn" | "info") { level } else { "info".into() };
    // Keep one entry from flooding the log.
    let message: String = message.chars().take(4_000).collect();
    log(&level, &format!("ui: {message}"));
}

/// Moves the data folder from the game's old app id to the new one, once,
/// so saves, settings and downloaded models carry over after the rename.
/// Only moves when the new folder is missing or empty; otherwise both stay.
pub(crate) fn adopt_old_data_dir(new_dir: &Path, old_id: &str) -> Option<String> {
    let old_dir = new_dir.parent()?.join(old_id);
    if old_dir == new_dir || !old_dir.is_dir() {
        return None;
    }
    let new_empty = std::fs::read_dir(new_dir).map(|mut r| r.next().is_none()).unwrap_or(true);
    if !new_empty {
        return Some(format!("Kept the old data folder {} because {} already has files.", old_dir.display(), new_dir.display()));
    }
    if new_dir.exists() {
        let _ = std::fs::remove_dir(new_dir);
    }
    Some(match std::fs::rename(&old_dir, new_dir) {
        Ok(()) => format!("Moved the data folder from {} to {}.", old_dir.display(), new_dir.display()),
        Err(e) => format!("Could not move the data folder from {} to {}: {e}", old_dir.display(), new_dir.display()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_read_as_utc_dates() {
        assert_eq!(utc_stamp(0), "1970-01-01 00:00:00");
        assert_eq!(utc_stamp(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(utc_stamp(1_798_000_000), "2026-12-23 04:26:40");
    }

    #[test]
    fn tail_keeps_the_last_lines() {
        let dir = std::env::temp_dir().join(format!("fu-diag-tail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.log");
        std::fs::write(&p, "a\nb\nc\nd\n").unwrap();
        assert_eq!(tail(&p, 2), "c\nd");
        assert_eq!(tail(&p, 10), "a\nb\nc\nd");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_data_folder_moves_only_into_an_empty_new_one() {
        let root = std::env::temp_dir().join(format!("fu-diag-adopt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let old = root.join("com.old.app");
        let new = root.join("com.new.app");
        std::fs::create_dir_all(old.join("careers")).unwrap();
        std::fs::write(old.join("careers/a.fsw"), "x").unwrap();
        std::fs::create_dir_all(&new).unwrap();
        assert!(adopt_old_data_dir(&new, "com.old.app").unwrap().starts_with("Moved"));
        assert!(new.join("careers/a.fsw").exists());
        assert!(!old.exists());

        // A second old folder next to a new one that has files stays put.
        std::fs::create_dir_all(&old).unwrap();
        assert!(adopt_old_data_dir(&new, "com.old.app").unwrap().starts_with("Kept"));
        assert!(old.exists());
        assert_eq!(adopt_old_data_dir(&new, "com.missing.app"), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
