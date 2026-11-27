//! Developer Studio UI Layout persistence: global active layout, optional
//! per-career overrides, and shareable named layout presets (save, load,
//! import, export).
//!
//! Files, under the app data folder:
//! - `layouts/global.json`: active global layout (default across all careers).
//! - `layouts/careers/<career-slug>.json`: optional per-career layout override.
//! - `layouts/presets/<slug>.json`: saved named layout presets.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use super::AppState;

#[derive(Default)]
pub struct LayoutState {
    dir: Mutex<Option<PathBuf>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveLayoutFile {
    #[serde(default)]
    pub preset: Option<String>,
    pub layout: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutPresetFile {
    #[serde(default = "default_format")]
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub saved: String,
    pub layout: Value,
}

fn default_format() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize)]
pub struct LayoutPresetSummary {
    pub name: String,
    pub description: String,
    pub author: String,
    pub tags: Vec<String>,
    pub saved: String,
    pub menu_count: usize,
    pub page_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct LayoutBootstrap {
    pub global: Option<Value>,
    pub global_preset: Option<String>,
    pub career_id: Option<String>,
    pub career_override: Option<Value>,
    pub career_preset: Option<String>,
    pub folder: String,
}

impl LayoutState {
    fn dir(&self) -> Result<PathBuf, String> {
        self.dir
            .lock()
            .map_err(|e| e.to_string())?
            .clone()
            .ok_or_else(|| "The layouts folder is not ready".to_string())
    }

    fn presets_dir(&self) -> Result<PathBuf, String> {
        let d = self.dir()?.join("presets");
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        Ok(d)
    }

    fn careers_dir(&self) -> Result<PathBuf, String> {
        let d = self.dir()?.join("careers");
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        Ok(d)
    }

    fn global_path(&self) -> Result<PathBuf, String> {
        Ok(self.dir()?.join("global.json"))
    }

    fn career_path_for(&self, career_id: &str) -> Result<PathBuf, String> {
        Ok(self.careers_dir()?.join(format!("{}.json", slug(career_id))))
    }
}

/// Called once at start-up: prepares the `layouts/` directory tree.
pub fn init(app: &AppHandle) {
    let state = app.state::<LayoutState>();
    let Ok(base) = app.path().app_data_dir() else { return };
    let dir = base.join("layouts");
    if std::fs::create_dir_all(dir.join("presets")).is_err() {
        return;
    }
    let _ = std::fs::create_dir_all(dir.join("careers"));
    if let Ok(mut d) = state.dir.lock() {
        *d = Some(dir);
    };
}

fn slug(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() {
        "layout".into()
    } else {
        s
    }
}

fn validate_layout(v: &Value) -> Result<(), String> {
    let obj = v.as_object().ok_or_else(|| "Layout must be a JSON object.".to_string())?;
    if !obj.contains_key("menus") {
        return Err("Layout JSON is missing the 'menus' array.".into());
    }
    if !obj["menus"].is_array() {
        return Err("Layout 'menus' must be an array.".into());
    }
    Ok(())
}

fn current_career_id(app_state: &State<AppState>) -> Result<Option<String>, String> {
    let path_guard = app_state.career_path.lock().map_err(|e| e.to_string())?;
    Ok(path_guard
        .as_ref()
        .and_then(|p| p.file_stem())
        .map(|s| slug(&s.to_string_lossy())))
}

fn read_active(path: &Path) -> Option<ActiveLayoutFile> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<ActiveLayoutFile>(&text).ok()
}

fn summarize_preset(p: &LayoutPresetFile) -> LayoutPresetSummary {
    let menu_count = p
        .layout
        .get("menus")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let page_count = p
        .layout
        .get("pages")
        .and_then(|v| v.as_object())
        .map(|o| o.len())
        .unwrap_or(0);
    LayoutPresetSummary {
        name: p.name.clone(),
        description: p.description.clone(),
        author: p.author.clone(),
        tags: p.tags.clone(),
        saved: p.saved.clone(),
        menu_count,
        page_count,
    }
}

fn read_all_presets(state: &LayoutState) -> Result<Vec<(PathBuf, LayoutPresetFile)>, String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(state.presets_dir()?).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|x| x == "json") {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(preset) = serde_json::from_str::<LayoutPresetFile>(&text) {
                    out.push((path, preset));
                }
            }
        }
    }
    out.sort_by(|a, b| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()));
    Ok(out)
}

fn parse_import_text(text: &str) -> Result<LayoutPresetFile, String> {
    let raw: Value = serde_json::from_str(text).map_err(|e| format!("Invalid JSON: {e}"))?;
    if let Ok(mut preset) = serde_json::from_value::<LayoutPresetFile>(raw.clone()) {
        validate_layout(&preset.layout)?;
        if preset.name.trim().is_empty() {
            preset.name = "Imported layout".into();
        }
        return Ok(preset);
    }
    // Also allow importing a bare LayoutConfig object directly.
    validate_layout(&raw)?;
    let name = raw
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Imported layout".into());
    Ok(LayoutPresetFile {
        format: 1,
        name,
        description: "Imported layout blueprint.".into(),
        author: String::new(),
        tags: vec!["imported".into()],
        saved: String::new(),
        layout: raw,
    })
}

fn write_preset(state: &LayoutState, preset: &LayoutPresetFile) -> Result<(), String> {
    let text = serde_json::to_string_pretty(preset).map_err(|e| e.to_string())?;
    let path = state.presets_dir()?.join(format!("{}.json", slug(&preset.name)));
    std::fs::write(path, text).map_err(|e| e.to_string())
}

/// Loads the active global layout and (when in a career) any per-career override.
#[tauri::command(async)]
pub fn layout_load_state(
    state: State<LayoutState>,
    app_state: State<AppState>,
) -> Result<LayoutBootstrap, String> {
    let folder = state.dir().map(|d| d.display().to_string()).unwrap_or_default();
    let global_file = state.global_path().ok().and_then(|p| read_active(&p));
    let career_id = current_career_id(&app_state)?;
    let career_file = match &career_id {
        Some(id) => state.career_path_for(id).ok().and_then(|p| read_active(&p)),
        None => None,
    };
    Ok(LayoutBootstrap {
        global: global_file.as_ref().map(|f| f.layout.clone()),
        global_preset: global_file.and_then(|f| f.preset),
        career_id,
        career_override: career_file.as_ref().map(|f| f.layout.clone()),
        career_preset: career_file.and_then(|f| f.preset),
        folder,
    })
}

/// Persists the active layout for either `"global"` (default) or `"career"` scope.
#[tauri::command(async)]
pub fn layout_save_active(
    state: State<LayoutState>,
    app_state: State<AppState>,
    scope: String,
    layout: Value,
    preset: Option<String>,
) -> Result<(), String> {
    validate_layout(&layout)?;
    let file = ActiveLayoutFile { preset, layout };
    let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    let target = match scope.as_str() {
        "global" => state.global_path()?,
        "career" => {
            let id = current_career_id(&app_state)?
                .ok_or_else(|| "No career is loaded for a per-career layout override.".to_string())?;
            state.career_path_for(&id)?
        }
        other => return Err(format!("Unknown layout scope: {other}")),
    };
    std::fs::write(target, text).map_err(|e| e.to_string())
}

/// Removes the current career's custom layout override so it inherits the global layout.
#[tauri::command(async)]
pub fn layout_clear_career_override(
    state: State<LayoutState>,
    app_state: State<AppState>,
) -> Result<(), String> {
    let Some(id) = current_career_id(&app_state)? else {
        return Ok(());
    };
    let path = state.career_path_for(&id)?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Resets the active global layout file back to the game's built-in default.
#[tauri::command(async)]
pub fn layout_reset_global(state: State<LayoutState>) -> Result<(), String> {
    let path = state.global_path()?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Lists all developer-saved layout presets on disk.
#[tauri::command(async)]
pub fn layout_presets_list(state: State<LayoutState>) -> Result<Vec<LayoutPresetSummary>, String> {
    Ok(read_all_presets(&state)?.iter().map(|(_, p)| summarize_preset(p)).collect())
}

/// Saves a named layout preset to disk.
#[tauri::command(async)]
pub fn layout_preset_save(
    state: State<LayoutState>,
    mut preset: LayoutPresetFile,
) -> Result<LayoutPresetSummary, String> {
    preset.name = preset.name.trim().to_string();
    if preset.name.is_empty() {
        return Err("Give the layout preset a name.".into());
    }
    validate_layout(&preset.layout)?;
    preset.format = 1;
    write_preset(&state, &preset)?;
    Ok(summarize_preset(&preset))
}

/// Reads the full JSON payload of a saved layout preset by name.
#[tauri::command(async)]
pub fn layout_preset_get(state: State<LayoutState>, name: String) -> Result<LayoutPresetFile, String> {
    read_all_presets(&state)?
        .into_iter()
        .find(|(_, p)| p.name == name)
        .map(|(_, p)| p)
        .ok_or_else(|| format!("No layout preset called {name}"))
}

/// Deletes a saved layout preset by name.
#[tauri::command(async)]
pub fn layout_preset_delete(state: State<LayoutState>, name: String) -> Result<(), String> {
    for (path, p) in read_all_presets(&state)? {
        if p.name == name {
            std::fs::remove_file(path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Exports a preset (or arbitrary JSON string) via the native Save File dialog.
#[tauri::command(async)]
pub fn layout_preset_export(
    app: AppHandle,
    state: State<LayoutState>,
    name: Option<String>,
    raw_json: Option<String>,
) -> Result<Option<String>, String> {
    let text = match raw_json {
        Some(json) => json,
        None => {
            let Some(n) = name.clone() else {
                return Err("Provide a preset name or layout JSON to export.".into());
            };
            let p = layout_preset_get(state, n)?;
            serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?
        }
    };
    let file = format!("{}.fsw-layout.json", slug(name.as_deref().unwrap_or("custom-layout")));
    let Some(path) = app
        .dialog()
        .file()
        .set_file_name(&file)
        .add_filter("Layout preset", &["json"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

/// Opens a native file picker and imports a `.json` layout preset into `layouts/presets/`.
#[tauri::command(async)]
pub fn layout_preset_import(
    app: AppHandle,
    state: State<LayoutState>,
) -> Result<Option<LayoutPresetSummary>, String> {
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("Layout preset", &["json"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let file = file.into_path().map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let preset = parse_import_text(&text)?;
    write_preset(&state, &preset)?;
    Ok(Some(summarize_preset(&preset)))
}

/// Imports a layout preset or bare layout JSON pasted as text.
#[tauri::command(async)]
pub fn layout_preset_import_json(
    state: State<LayoutState>,
    json: String,
) -> Result<LayoutPresetSummary, String> {
    let preset = parse_import_text(&json)?;
    write_preset(&state, &preset)?;
    Ok(summarize_preset(&preset))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn slug_sanitizes_names() {
        assert_eq!(slug("Matchday Command!"), "matchday-command");
        assert_eq!(slug("   "), "layout");
        assert_eq!(slug("My_UI / v2"), "my-ui-v2");
    }

    #[test]
    fn validate_layout_requires_menus_array() {
        assert!(validate_layout(&json!({ "version": 1, "menus": [] })).is_ok());
        assert!(validate_layout(&json!({ "version": 1 })).is_err());
        assert!(validate_layout(&json!({ "menus": "nope" })).is_err());
        assert!(validate_layout(&json!(42)).is_err());
    }

    #[test]
    fn parse_import_accepts_preset_and_bare_layout() {
        let preset_json = serde_json::to_string(&json!({
            "format": 1,
            "name": "Dev Skin",
            "description": "Custom",
            "author": "Dev",
            "tags": ["custom"],
            "saved": "2026-11-27",
            "layout": { "version": 1, "menus": [{ "id": "m1", "label": "Office", "items": [] }], "pages": {} }
        }))
        .unwrap();
        let parsed = parse_import_text(&preset_json).unwrap();
        assert_eq!(parsed.name, "Dev Skin");
        assert_eq!(summarize_preset(&parsed).menu_count, 1);

        let bare_json = serde_json::to_string(&json!({
            "version": 1,
            "name": "Bare Blueprint",
            "menus": [],
            "pages": { "p1": { "id": "p1" } }
        }))
        .unwrap();
        let parsed_bare = parse_import_text(&bare_json).unwrap();
        assert_eq!(parsed_bare.name, "Bare Blueprint");
        assert_eq!(summarize_preset(&parsed_bare).page_count, 1);
    }
}
