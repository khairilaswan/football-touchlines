//! Developer Studio commands: every gameplay number, live editing, presets
//! (save, load, import, export, compare) and the test bench. The numbers
//! live in `fsw_core::tuning`; this keeps them on disk.
//!
//! Files, under the app data folder:
//! - `tuning/active.json`: the numbers in use (only those changed) and the
//!   preset they came from. Applied when the app starts.
//! - `tuning/presets/<name>.json`: saved presets. A preset file is also the
//!   mod format: anyone can share one and import it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use fsw_core::tuning::{self, bench, view, Preset, TuningSet, Values};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use super::{with_career, AppState};

#[derive(Default)]
pub struct TuningState {
    dir: Mutex<Option<PathBuf>>,
    /// The preset the live numbers came from, until something is changed.
    preset: Mutex<Option<String>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Active {
    #[serde(default)]
    preset: Option<String>,
    #[serde(flatten)]
    set: TuningSet,
}

impl TuningState {
    fn dir(&self) -> Result<PathBuf, String> {
        self.dir.lock().map_err(|e| e.to_string())?.clone().ok_or_else(|| "The tuning folder is not ready".to_string())
    }

    fn presets_dir(&self) -> Result<PathBuf, String> {
        let d = self.dir()?.join("presets");
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        Ok(d)
    }

    pub(crate) fn save(&self) -> Result<(), String> {
        let active = Active { preset: self.preset.lock().map_err(|e| e.to_string())?.clone(), set: tuning::current() };
        let text = serde_json::to_string_pretty(&active).map_err(|e| e.to_string())?;
        std::fs::write(self.dir()?.join("active.json"), text).map_err(|e| e.to_string())
    }

    pub(crate) fn set_preset(&self, name: Option<String>) {
        if let Ok(mut p) = self.preset.lock() {
            *p = name;
        }
    }
}

/// Called once at start-up: finds the folder and applies the saved numbers.
pub fn init(app: &AppHandle) {
    let state = app.state::<TuningState>();
    let Ok(base) = app.path().app_data_dir() else { return };
    let dir = base.join("tuning");
    if std::fs::create_dir_all(dir.join("presets")).is_err() {
        return;
    }
    if let Ok(mut d) = state.dir.lock() {
        *d = Some(dir.clone());
    }
    if let Ok(text) = std::fs::read_to_string(dir.join("active.json")) {
        if let Ok(active) = serde_json::from_str::<Active>(&text) {
            tuning::apply(&active.set);
            state.set_preset(active.preset);
        }
    }
}

#[derive(Serialize)]
pub struct StudioView {
    #[serde(flatten)]
    catalogue: view::Catalogue,
    /// The preset in use, when nothing was changed since loading it.
    preset: Option<String>,
    folder: String,
}

#[tauri::command(async)]
pub fn tuning_catalogue(state: State<TuningState>) -> Result<StudioView, String> {
    Ok(StudioView {
        catalogue: view::catalogue(),
        preset: state.preset.lock().map_err(|e| e.to_string())?.clone(),
        folder: state.dir().map(|d| d.display().to_string()).unwrap_or_default(),
    })
}

/// Changes one number. Returns the knob as it is now (clamped to its range).
#[tauri::command(async)]
pub fn tuning_set(state: State<TuningState>, key: String, value: f64) -> Result<view::KnobView, String> {
    tuning::set(&key, value).ok_or_else(|| format!("No such number: {key}"))?;
    state.set_preset(None);
    state.save()?;
    Ok(view::knob_view(tuning::knob(&key).expect("just set")))
}

/// Puts numbers back to the game's defaults: the keys given, or all of them.
#[tauri::command(async)]
pub fn tuning_reset(state: State<TuningState>, keys: Option<Vec<String>>) -> Result<(), String> {
    match keys {
        Some(keys) => {
            for k in keys {
                if let Some(knob) = tuning::knob(&k) {
                    knob.reset();
                }
            }
            state.set_preset(None);
        }
        None => {
            tuning::reset_all();
            state.set_preset(None);
        }
    }
    state.save()
}

#[derive(Serialize)]
pub struct PresetInfo {
    name: String,
    description: String,
    author: String,
    tags: Vec<String>,
    saved: String,
    changes: usize,
    /// Ships with the game (cannot be deleted).
    builtin: bool,
    /// Keys this game does not know (from another version or a typo).
    unknown: usize,
    /// Changes that reach the match engine.
    match_changes: usize,
}

/// Example presets that ship with the game. They show what a mod looks
/// like; none is applied unless the player loads it.
fn builtins() -> Vec<Preset> {
    let p = |name: &str, description: &str, tags: &[&str], values: &[(&str, f64)]| Preset {
        format: 1,
        name: name.into(),
        description: description.into(),
        author: "Football Simworld".into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        saved: String::new(),
        set: TuningSet { values: values.iter().map(|(k, v)| (k.to_string(), *v)).collect::<BTreeMap<_, _>>() },
    };
    vec![
        p("Game defaults", "Every number as the game ships it.", &["default"], &[]),
        p(
            "Example: Goal fest",
            "An example mod: keener shooters, weaker keepers and more goals in instant results.",
            &["example", "match"],
            &[("engine.shot_willingness", 0.42), ("engine.save_base", 1.15), ("quick.base_xg", 1.6)],
        ),
        p(
            "Example: Strict referees",
            "An example mod: more fouls given and cards shown, longer bans.",
            &["example", "match", "rules"],
            &[("engine.foul_rate", 5.5), ("engine.card_rate", 1.4), ("discipline.standard_yellow_limit", 4.0)],
        ),
        p(
            "Example: Moody dressing room",
            "An example mod: happiness swings faster and players care more about playing time.",
            &["example", "people"],
            &[("happiness.weekly_drift", 0.4), ("happiness.minutes_base", 0.9), ("happiness.promise_broken", 18.0)],
        ),
    ]
}

fn slug(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() {
        "preset".into()
    } else {
        s
    }
}

fn info(p: &Preset, builtin: bool) -> PresetInfo {
    let (clean, unknown) = p.set.cleaned();
    let match_changes = clean.values.keys().filter(|k| tuning::knob(k).and_then(|kn| tuning::group_info(kn.group)).is_some_and(|g| g.affects_match)).count();
    PresetInfo {
        name: p.name.clone(),
        description: p.description.clone(),
        author: p.author.clone(),
        tags: p.tags.clone(),
        saved: p.saved.clone(),
        changes: clean.values.len(),
        builtin,
        unknown: unknown.len(),
        match_changes,
    }
}

fn read_presets(state: &TuningState) -> Result<Vec<Preset>, String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(state.presets_dir()?).map_err(|e| e.to_string())?.flatten() {
        let path = e.path();
        if path.extension().is_some_and(|x| x == "json") {
            if let Ok(p) = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Preset>(&t).map_err(|e| e.to_string()))
            {
                out.push(p);
            }
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    Ok(out)
}

fn find(state: &TuningState, name: &str) -> Result<(Preset, bool), String> {
    if let Some(p) = builtins().into_iter().find(|p| p.name == name) {
        return Ok((p, true));
    }
    read_presets(state)?.into_iter().find(|p| p.name == name).map(|p| (p, false)).ok_or_else(|| format!("No preset called {name}"))
}

#[tauri::command(async)]
pub fn tuning_presets(state: State<TuningState>) -> Result<Vec<PresetInfo>, String> {
    let mut out: Vec<PresetInfo> = builtins().iter().map(|p| info(p, true)).collect();
    out.extend(read_presets(&state)?.iter().map(|p| info(p, false)));
    Ok(out)
}

#[derive(Deserialize)]
pub struct NewPreset {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    tags: Vec<String>,
    /// Today's game date or the real date, as text.
    #[serde(default)]
    saved: String,
}

/// Saves the numbers in use as a preset (replacing one with the same name).
#[tauri::command(async)]
pub fn tuning_preset_save(state: State<TuningState>, preset: NewPreset) -> Result<PresetInfo, String> {
    let name = preset.name.trim().to_string();
    if name.is_empty() {
        return Err("Give the preset a name.".into());
    }
    if builtins().iter().any(|b| b.name.eq_ignore_ascii_case(&name)) {
        return Err("That name belongs to a preset that ships with the game.".into());
    }
    let p = Preset {
        format: 1,
        name: name.clone(),
        description: preset.description,
        author: preset.author,
        tags: preset.tags,
        saved: preset.saved,
        set: tuning::current(),
    };
    let text = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
    std::fs::write(state.presets_dir()?.join(format!("{}.json", slug(&name))), text).map_err(|e| e.to_string())?;
    state.set_preset(Some(name));
    state.save()?;
    Ok(info(&p, false))
}

/// Loads a preset: every number goes back to its default, then the preset's
/// numbers are applied. Returns keys this version does not know.
#[tauri::command(async)]
pub fn tuning_preset_load(state: State<TuningState>, name: String) -> Result<Vec<String>, String> {
    let (p, _) = find(&state, &name)?;
    let unknown = tuning::apply(&p.set);
    state.set_preset(Some(p.name));
    state.save()?;
    Ok(unknown)
}

#[tauri::command(async)]
pub fn tuning_preset_delete(state: State<TuningState>, name: String) -> Result<(), String> {
    if builtins().iter().any(|b| b.name == name) {
        return Err("Presets that ship with the game cannot be deleted.".into());
    }
    let dir = state.presets_dir()?;
    for e in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
        let path = e.path();
        if let Ok(p) = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Preset>(&t).map_err(|e| e.to_string())) {
            if p.name == name {
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
        }
    }
    let mut cur = state.preset.lock().map_err(|e| e.to_string())?;
    if cur.as_deref() == Some(name.as_str()) {
        *cur = None;
    }
    drop(cur);
    state.save()
}

/// A preset (or the numbers in use, when no name is given) as shareable JSON.
#[tauri::command(async)]
pub fn tuning_preset_json(state: State<TuningState>, name: Option<String>) -> Result<String, String> {
    let p = match name {
        Some(n) => find(&state, &n)?.0,
        None => Preset { format: 1, name: "My tuning".into(), set: tuning::current(), ..Default::default() },
    };
    serde_json::to_string_pretty(&p).map_err(|e| e.to_string())
}

/// Saves a preset to a file the player picks. Returns the path, or None
/// when the dialog was cancelled.
#[tauri::command(async)]
pub fn tuning_preset_export(app: AppHandle, state: State<TuningState>, name: Option<String>) -> Result<Option<String>, String> {
    let text = tuning_preset_json(state, name.clone())?;
    let file = format!("{}.fsw-tuning.json", slug(name.as_deref().unwrap_or("my-tuning")));
    let Some(path) = app.dialog().file().set_file_name(&file).add_filter("Tuning preset", &["json"]).blocking_save_file() else { return Ok(None) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

fn import_text(state: &TuningState, text: &str) -> Result<PresetInfo, String> {
    let mut p: Preset = serde_json::from_str(text).map_err(|e| format!("That is not a tuning preset: {e}"))?;
    if p.name.trim().is_empty() {
        p.name = "Imported preset".into();
    }
    if builtins().iter().any(|b| b.name.eq_ignore_ascii_case(&p.name)) {
        p.name = format!("{} (imported)", p.name);
    }
    let text = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
    std::fs::write(state.presets_dir()?.join(format!("{}.json", slug(&p.name))), text).map_err(|e| e.to_string())?;
    Ok(info(&p, false))
}

/// Imports a preset file the player picks into the preset list (it is not
/// applied until loaded).
#[tauri::command(async)]
pub fn tuning_preset_import(app: AppHandle, state: State<TuningState>) -> Result<Option<PresetInfo>, String> {
    let Some(file) = app.dialog().file().add_filter("Tuning preset", &["json"]).blocking_pick_file() else { return Ok(None) };
    let file = file.into_path().map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    import_text(&state, &text).map(Some)
}

/// Imports a preset pasted as text.
#[tauri::command(async)]
pub fn tuning_preset_import_json(state: State<TuningState>, json: String) -> Result<PresetInfo, String> {
    import_text(&state, &json)
}

#[derive(Serialize)]
pub struct DiffView {
    key: String,
    label: String,
    group: &'static str,
    section: &'static str,
    a: f64,
    b: f64,
    default: f64,
}

fn set_of(state: &TuningState, name: &Option<String>) -> Result<TuningSet, String> {
    match name {
        None => Ok(tuning::current()),
        Some(n) => Ok(find(state, n)?.0.set),
    }
}

/// Every number where two presets differ (no name = the numbers in use).
#[tauri::command(async)]
pub fn tuning_compare(state: State<TuningState>, a: Option<String>, b: Option<String>) -> Result<Vec<DiffView>, String> {
    let (sa, sb) = (set_of(&state, &a)?, set_of(&state, &b)?);
    Ok(tuning::compare(&sa.cleaned().0, &sb.cleaned().0)
        .into_iter()
        .filter_map(|d| {
            let k = tuning::knob(&d.key)?;
            let v = view::knob_view(k);
            Some(DiffView { key: d.key, label: v.label, group: k.group, section: k.section, a: d.a, b: d.b, default: v.default })
        })
        .collect())
}

/// Plays your club (its tactic, or a saved one) against any club you pick,
/// many times, with the numbers in use.
#[tauri::command(async)]
pub async fn tuning_bench_vs(
    app: AppHandle,
    sim: bench::Sim,
    matches: usize,
    opponent: u32,
    home: bool,
    tactic: Option<String>,
) -> Result<bench::VsReport, String> {
    let n = matches.clamp(10, 1000);
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        with_career(&state, |w, c, _| bench::tactic_vs(w, c, opponent, home, tactic.as_deref(), sim, n))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Plays the same matches from the loaded world with two sets of numbers:
/// the game defaults against the numbers in use (or a preset).
#[tauri::command(async)]
pub async fn tuning_bench(app: AppHandle, sim: bench::Sim, matches: usize, against: Option<String>) -> Result<bench::Report, String> {
    let n = matches.clamp(10, 2000);
    tauri::async_runtime::spawn_blocking(move || {
        let tstate = app.state::<TuningState>();
        let b = match &against {
            None => Values::live(),
            Some(name) => Values::of(&find(&tstate, name)?.0.set),
        };
        let state = app.state::<AppState>();
        with_career(&state, |w, c, _| Ok(bench::compare(w, c, sim, n, &Values::defaults(), &b)))
    })
    .await
    .map_err(|e| e.to_string())?
}
