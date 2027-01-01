//! Save slots and autosave.
//!
//! A career's first file lives in `careers/<name>.fsw` (the main save). Its
//! other slots and autosaves sit in a folder beside it, `careers/<name>/`:
//! named slots are `slot-<label>-<stamp>.fsw` and autosaves `auto-1.fsw` to
//! `auto-N.fsw`, the oldest written over first. Every save file has a small
//! `.json` sidecar with the label, club and game date, so slots can be listed
//! without opening the database.
//!
//! The slot being played is only written when the player saves (or exits).
//! Autosave writes to the autosave files on the interval in the options.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use fsw_core::career::{view, Career};
use fsw_core::date::Date;
use fsw_core::db;
use fsw_core::model::World;
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

use crate::AppState;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub(crate) struct SaveSettings {
    pub enabled: bool,
    /// Game days between autosaves; 0 saves after every Continue and match.
    pub every_days: u32,
    /// How many autosave files to keep.
    pub keep: u8,
}

impl Default for SaveSettings {
    fn default() -> Self {
        SaveSettings { enabled: true, every_days: 1, keep: 3 }
    }
}

#[derive(Default)]
pub(crate) struct SaveState {
    pub settings: Mutex<SaveSettings>,
    /// The game date of the last autosave in this session.
    pub last_auto: Mutex<Option<Date>>,
}

const OPTIONS_FILE: &str = "save-options.json";

pub(crate) fn load_settings(app: &tauri::AppHandle) -> SaveSettings {
    let Ok(dir) = app.path().app_data_dir() else { return SaveSettings::default() };
    std::fs::read_to_string(dir.join(OPTIONS_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub(crate) const PREVIEW_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CachedPreview {
    pub version: u32,
    pub file_size: u64,
    pub file_mtime_nanos: u128,
    pub world_seed: String,
    pub snapshot: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SlotMeta {
    pub label: String,
    pub club: String,
    pub seat: String,
    pub date: Date,
    pub season: i32,
    /// Seconds since 1970.
    pub saved_at: u64,
    pub auto: bool,
    /// Cached title-screen preview matching the `.fsw` file's size and mtime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<CachedPreview>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SlotInfo {
    pub path: String,
    pub label: String,
    pub club: String,
    pub seat: String,
    pub date: Option<Date>,
    pub saved_at: u64,
    pub auto: bool,
    /// The career's first file.
    pub main: bool,
    /// The slot being played now.
    pub current: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SlotsView {
    pub slots: Vec<SlotInfo>,
    pub settings: SaveSettings,
    /// The slot being played.
    pub current_path: Option<String>,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub(crate) fn file_stamp(path: &Path) -> Option<(u64, u128)> {
    let m = std::fs::metadata(path).ok()?;
    let nanos = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((m.len(), nanos))
}

fn meta_path(save: &Path) -> PathBuf {
    save.with_extension("json")
}

pub(crate) fn read_meta(save: &Path) -> Option<SlotMeta> {
    serde_json::from_str(&std::fs::read_to_string(meta_path(save)).ok()?).ok()
}

/// The folder that holds a career's slots, from any of its save files.
pub(crate) fn slots_dir(save: &Path) -> PathBuf {
    let parent = save.parent().map(Path::to_path_buf).unwrap_or_default();
    if parent.file_name().is_some_and(|n| n == "careers") {
        parent.join(save.file_stem().unwrap_or_default())
    } else {
        parent
    }
}

/// The career's main save, from any of its save files.
fn main_file(save: &Path) -> PathBuf {
    let dir = slots_dir(save);
    let parent = dir.parent().map(Path::to_path_buf).unwrap_or_default();
    parent.join(format!("{}.fsw", dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()))
}

/// Writes a career to `path` with its sidecar.
pub(crate) fn write(path: &Path, world: &World, career: &Career, label: &str, auto: bool) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    db::save_career(path, world, career).map_err(|e| e.to_string())?;
    let h = view::header(world, career);
    let club = h.club.clone();
    let seat = h.seat_title.clone();
    let preview = file_stamp(path).and_then(|(file_size, file_mtime_nanos)| {
        let snapshot = serde_json::to_value(crate::Loaded { summary: fsw_core::summary::summarize(world), career: Some(h) }).ok()?;
        Some(CachedPreview { version: PREVIEW_VERSION, file_size, file_mtime_nanos, world_seed: world.meta.seed.to_string(), snapshot })
    });
    let meta = SlotMeta { label: label.into(), club, seat, date: career.date, season: career.season.year, saved_at: now(), auto, preview };
    // The sidecar is swapped in whole. If it cannot be written, the old one
    // goes, so the slot list never shows the previous save's date and label
    // for the new game (it falls back to the file itself).
    let side = meta_path(path);
    let tmp = side.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    let out = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &side));
    if let Err(e) = out {
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(&side);
        return Err(format!("The game was saved, but its label could not be written: {e}"));
    }
    Ok(())
}

fn info(path: &Path, current: Option<&Path>, main: &Path) -> SlotInfo {
    let meta = read_meta(path);
    let modified =
        std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let is_main = path == main;
    SlotInfo {
        path: path.display().to_string(),
        label: meta.as_ref().map(|m| m.label.clone()).unwrap_or_else(|| {
            if is_main {
                "Main save".into()
            } else {
                path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
            }
        }),
        club: meta.as_ref().map(|m| m.club.clone()).unwrap_or_default(),
        seat: meta.as_ref().map(|m| m.seat.clone()).unwrap_or_default(),
        date: meta.as_ref().map(|m| m.date),
        saved_at: meta.as_ref().map(|m| m.saved_at).unwrap_or(modified),
        auto: meta.as_ref().is_some_and(|m| m.auto),
        main: is_main,
        current: current == Some(path),
    }
}

/// Every save of the career that `any` belongs to: main first, then named
/// slots and autosaves, newest first.
pub(crate) fn list(any: &Path, current: Option<&Path>) -> Vec<SlotInfo> {
    let main = main_file(any);
    let mut out = Vec::new();
    if main.exists() {
        out.push(info(&main, current, &main));
    }
    let mut rest: Vec<SlotInfo> = std::fs::read_dir(slots_dir(any))
        .map(|rd| rd.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "fsw")).map(|p| info(&p, current, &main)).collect())
        .unwrap_or_default();
    rest.sort_by_key(|s| std::cmp::Reverse(s.saved_at));
    out.extend(rest);
    out
}

fn slug(label: &str) -> String {
    let s: String = label.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "slot".into()
    } else {
        s.chars().take(32).collect()
    }
}

fn current_path(state: &State<AppState>) -> Result<PathBuf, String> {
    state.career_path.lock().map_err(|e| e.to_string())?.clone().ok_or_else(|| "This career has no save file.".to_string())
}

/// Writes a named backup slot of the running career without switching to
/// it (the game carries on from the slot it was playing). Returns its path.
pub(crate) fn backup_slot(state: &State<AppState>, label: &str) -> Result<String, String> {
    let current = current_path(state)?;
    let target = slots_dir(&current).join(format!("slot-{}-{}.fsw", slug(label), now()));
    let w = state.world.read().map_err(|e| e.to_string())?;
    let c = state.career.read().map_err(|e| e.to_string())?;
    let (Some(world), Some(career)) = (w.as_ref(), c.as_ref()) else { return Err("No career is running".into()) };
    write(&target, world, career, label, false)?;
    Ok(target.display().to_string())
}

/// Writes the slot being played.
pub(crate) fn save_current(state: &State<AppState>) -> Result<(), String> {
    let Ok(path) = current_path(state) else { return Ok(()) };
    let meta = read_meta(&path);
    let w = state.world.read().map_err(|e| e.to_string())?;
    let c = state.career.read().map_err(|e| e.to_string())?;
    let (Some(world), Some(career)) = (w.as_ref(), c.as_ref()) else { return Ok(()) };
    if meta.as_ref().is_some_and(|m| m.auto) {
        // Carrying on from an autosave: a save by hand goes into a new named
        // slot, so the autosave rotation never writes over it.
        let label = format!("Saved {}", career.date);
        let target = slots_dir(&path).join(format!("slot-{}-{}.fsw", slug(&label), now()));
        write(&target, world, career, &label, false)?;
        drop((w, c));
        *state.career_path.lock().map_err(|e| e.to_string())? = Some(target);
        return Ok(());
    }
    let label = meta.map(|m| m.label).unwrap_or_else(|| if path == main_file(&path) { "Main save".into() } else { "Saved game".into() });
    write(&path, world, career, &label, false)
}

/// Writes the next autosave file if autosave is on and enough game days have
/// passed. `force` saves regardless of the interval (when the window closes).
pub(crate) fn tick(app: &tauri::AppHandle, force: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let saves = app.state::<SaveState>();
    let settings = *saves.settings.lock().map_err(|e| e.to_string())?;
    if !settings.enabled && !force {
        return Ok(());
    }
    let Ok(path) = current_path(&state) else { return Ok(()) };
    let w = state.world.read().map_err(|e| e.to_string())?;
    let c = state.career.read().map_err(|e| e.to_string())?;
    let (Some(world), Some(career)) = (w.as_ref(), c.as_ref()) else { return Ok(()) };
    if career.sacked && !fsw_core::career::extra::jobs::out_of_work(career) && !force {
        return Ok(());
    }
    let mut last = saves.last_auto.lock().map_err(|e| e.to_string())?;
    // The first Continue after loading always saves, so a crash never loses
    // more than the interval.
    let due = last.is_none_or(|d| d.days_until(career.date) >= settings.every_days as i64);
    if !due && !force {
        return Ok(());
    }
    let dir = slots_dir(&path);
    let keep = settings.keep.clamp(1, 10);
    let target = {
        let mut pending = PENDING.lock().map_err(|e| e.to_string())?;
        let t = (1..=keep)
            .map(|n| dir.join(format!("auto-{n}.fsw")))
            .min_by_key(|p| {
                // A file still waiting to be written counts as the newest.
                if pending.contains(p) {
                    u64::MAX
                } else if p.exists() {
                    read_meta(p).map(|m| m.saved_at).unwrap_or(0)
                } else {
                    0
                }
            })
            .expect("at least one autosave file");
        pending.push(t.clone());
        t
    };
    let label = if force { "Autosave on exit" } else { "Autosave" };
    *last = Some(career.date);
    // A copy of the game as it is now is written on the background worker,
    // so the next screen does not wait for the disk.
    let t_clone = std::time::Instant::now();
    let (world, career) = (world.clone(), career.clone());
    let clone_dur = t_clone.elapsed();
    drop((w, c));
    crate::perf::record("autosave.clone", clone_dur, None, Some(label.to_string()));
    let job = move || {
        let t_write = std::time::Instant::now();
        let out = write(&target, &world, &career, label, true);
        crate::perf::record("autosave.write", t_write.elapsed(), None, Some(label.to_string()));
        if let Ok(mut p) = PENDING.lock() {
            p.retain(|x| x != &target);
        }
        if let Err(e) = &out {
            eprintln!("autosave failed: {e}");
            crate::diagnostics::log("error", &format!("autosave failed: {e}"));
        }
        out
    };
    if force {
        crate::jobs::submit_wait(crate::jobs::Priority::Now, "Autosave on exit", job).unwrap_or(Ok(()))
    } else {
        crate::jobs::submit(crate::jobs::Priority::Soon, "Autosave", move || {
            let _ = job();
        });
        Ok(())
    }
}

/// Autosave files queued on the background worker and not written yet.
static PENDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn view_for(state: &State<AppState>, saves: &State<SaveState>) -> Result<SlotsView, String> {
    let path = current_path(state)?;
    Ok(SlotsView {
        slots: list(&path, Some(&path)),
        settings: *saves.settings.lock().map_err(|e| e.to_string())?,
        current_path: Some(path.display().to_string()),
    })
}

#[tauri::command(async)]
pub(crate) fn save_slots(state: State<AppState>, saves: State<SaveState>) -> Result<SlotsView, String> {
    view_for(&state, &saves)
}

/// Saves into a slot and carries on playing from it: a new named slot when
/// `path` is None, otherwise over the slot at `path`.
#[tauri::command(async)]
pub(crate) fn save_to_slot(state: State<AppState>, saves: State<SaveState>, label: String, path: Option<String>) -> Result<SlotsView, String> {
    let current = current_path(&state)?;
    let label = label.trim();
    let label = if label.is_empty() { "Saved game" } else { label };
    let target = match path {
        Some(p) => {
            let p = PathBuf::from(p);
            if !list(&current, None).iter().any(|s| Path::new(&s.path) == p) {
                return Err("That slot belongs to another career.".into());
            }
            if read_meta(&p).is_some_and(|m| m.auto) {
                // Writing over an autosave makes it a named slot with a new file.
                slots_dir(&current).join(format!("slot-{}-{}.fsw", slug(label), now()))
            } else {
                p
            }
        }
        None => slots_dir(&current).join(format!("slot-{}-{}.fsw", slug(label), now())),
    };
    {
        let w = state.world.read().map_err(|e| e.to_string())?;
        let c = state.career.read().map_err(|e| e.to_string())?;
        let (Some(world), Some(career)) = (w.as_ref(), c.as_ref()) else { return Err("No career is running".into()) };
        write(&target, world, career, label, false)?;
    }
    *state.career_path.lock().map_err(|e| e.to_string())? = Some(target);
    view_for(&state, &saves)
}

#[tauri::command(async)]
pub(crate) fn delete_slot(state: State<AppState>, saves: State<SaveState>, path: String) -> Result<SlotsView, String> {
    let current = current_path(&state)?;
    let p = PathBuf::from(&path);
    if p == current {
        return Err("You are playing from this slot, so it cannot be deleted.".into());
    }
    if p == main_file(&current) {
        return Err("The main save cannot be deleted from here.".into());
    }
    if !list(&current, None).iter().any(|s| Path::new(&s.path) == p) {
        return Err("That slot belongs to another career.".into());
    }
    std::fs::remove_file(&p).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(meta_path(&p));
    view_for(&state, &saves)
}

#[tauri::command(async)]
pub(crate) fn set_save_settings(app: tauri::AppHandle, state: State<AppState>, saves: State<SaveState>, settings: SaveSettings) -> Result<SlotsView, String> {
    let settings = SaveSettings { keep: settings.keep.clamp(1, 10), every_days: settings.every_days.min(90), ..settings };
    *saves.settings.lock().map_err(|e| e.to_string())? = settings;
    *saves.last_auto.lock().map_err(|e| e.to_string())? = None;
    if let Ok(dir) = app.path().app_data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join(OPTIONS_FILE), serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    view_for(&state, &saves)
}
