//! The tactics pack's commands: one door into the career side
//! (`tactics_plus`), and the Workshop, a local library of tactics and
//! roles kept as files in the app's data folder. Nothing goes online:
//! entries are shared by copying their share code.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use fsw_core::career::extra::tactics_plus;
use fsw_core::tactics::share::{self, Kind};
use fsw_core::tactics::styles;

use crate::{data_dir, with_career, AppState};

#[tauri::command(async)]
pub fn tactics_plus(state: State<AppState>, action: String, args: Option<Value>) -> Result<Value, String> {
    let args = args.unwrap_or(Value::Null);
    with_career(&state, |w, c, _| tactics_plus::call(w, c, &action, &args))
}

/// One Workshop entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub id: String,
    /// "tactic" or "role".
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub code: String,
    #[serde(default)]
    pub saved: String,
    /// Comes with the game (cannot be deleted).
    #[serde(default)]
    pub builtin: bool,
}

fn dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    data_dir(app, "workshop")
}

fn builtins() -> Vec<Entry> {
    styles::styles()
        .into_iter()
        .filter_map(|s| {
            let shared = tactics_plus::library::Shared { name: s.name.to_string(), tactic: s.tactic.clone() };
            let code = share::encode(Kind::Tactic, &shared).ok()?;
            Some(Entry {
                id: format!("builtin-{}", s.name.to_lowercase().replace(' ', "-")),
                kind: "tactic".into(),
                name: s.name.to_string(),
                description: s.description.to_string(),
                tags: vec!["Classic".into(), s.tactic.formation.clone()],
                code,
                saved: String::new(),
                builtin: true,
            })
        })
        .collect()
}

#[tauri::command(async)]
pub fn workshop_list(app: tauri::AppHandle) -> Result<Vec<Entry>, String> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir(&app)?) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            let Ok(mut entry) = serde_json::from_str::<Entry>(&text) else { continue };
            entry.id = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
            entry.builtin = false;
            out.push(entry);
        }
    }
    out.sort_by(|a, b| b.saved.cmp(&a.saved));
    out.extend(builtins());
    Ok(out)
}

fn slug(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() {
        "entry".into()
    } else {
        s.chars().take(40).collect()
    }
}

/// Adds a tactic or role to the Workshop from its share code.
#[tauri::command(async)]
pub fn workshop_save(app: tauri::AppHandle, name: String, description: String, tags: Vec<String>, code: String) -> Result<Vec<Entry>, String> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let peek = tactics_plus::library::peek_code(&code)?;
    let name = if name.trim().is_empty() { peek.name.clone() } else { name.trim().chars().take(60).collect() };
    let entry = Entry {
        id: String::new(),
        kind: peek.kind,
        name: name.clone(),
        description: if description.trim().is_empty() { peek.summary } else { description.trim().chars().take(400).collect() },
        tags: tags.into_iter().map(|t| t.trim().chars().take(24).collect::<String>()).filter(|t| !t.is_empty()).take(8).collect(),
        code,
        saved: chrono_now(),
        builtin: false,
    };
    let d = dir(&app)?;
    let base = slug(&name);
    let mut path = d.join(format!("{base}.json"));
    let mut i = 2;
    while path.exists() {
        path = d.join(format!("{base}-{i}.json"));
        i += 1;
    }
    std::fs::write(&path, serde_json::to_string_pretty(&entry).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    workshop_list(app)
}

#[tauri::command(async)]
pub fn workshop_delete(app: tauri::AppHandle, id: String) -> Result<Vec<Entry>, String> {
    if id.starts_with("builtin-") || id.contains(['/', '\\', '.']) {
        return Err("That entry comes with the game.".into());
    }
    let p = dir(&app)?.join(format!("{id}.json"));
    if p.exists() {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    workshop_list(app)
}

fn chrono_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // Days since 1970 to a calendar date (UTC), enough for sorting and showing.
    let days = (secs / 86_400) as i64;
    let d = fsw_core::date::Date::from_days(days);
    let rem = secs % 86_400;
    format!("{} {:02}:{:02}", d, rem / 3600, (rem % 3600) / 60)
}
