//! Saved matches (see `fsw_core::career::saved_matches`): kept in a
//! "matches" folder beside the career's save slots.

use std::path::PathBuf;

use fsw_core::career::saved_matches::{self, SavedInfo, SavedMatch};
use serde::Serialize;
use tauri::State;

use super::{saves, with_career, AppState};

fn dir(state: &State<AppState>) -> Result<PathBuf, String> {
    let path = state.career_path.lock().map_err(|e| e.to_string())?.clone().ok_or("Save the career once first, then the match can be kept.")?;
    Ok(saves::slots_dir(&path).join("matches"))
}

#[derive(Serialize)]
pub struct LastMatchState {
    /// A recorded match is in memory and can be saved.
    can_save: bool,
    fixture_id: Option<u32>,
    /// Its id, when it is already saved.
    saved: Option<String>,
}

#[tauri::command]
pub fn saved_match_state(state: State<AppState>) -> Result<LastMatchState, String> {
    let dir = dir(&state).unwrap_or_default();
    with_career(&state, |_, c, _| {
        let (can_save, fixture_id, saved) = saved_matches::last_state(&dir, c);
        Ok(LastMatchState { can_save, fixture_id, saved })
    })
}

/// Saves the match just played, with its full recording.
#[tauri::command(async)]
pub fn saved_match_save(state: State<AppState>, title: Option<String>) -> Result<SavedInfo, String> {
    let dir = dir(&state)?;
    with_career(&state, |w, c, _| saved_matches::save_last(&dir, w, c, title))
}

#[tauri::command]
pub fn saved_matches(state: State<AppState>) -> Result<Vec<SavedInfo>, String> {
    Ok(dir(&state).map(|d| saved_matches::list(&d)).unwrap_or_default())
}

#[tauri::command(async)]
pub fn saved_match_open(state: State<AppState>, id: String) -> Result<SavedMatch, String> {
    saved_matches::load(&dir(&state)?, &id)
}

#[tauri::command]
pub fn saved_match_rename(state: State<AppState>, id: String, title: String) -> Result<SavedInfo, String> {
    saved_matches::rename(&dir(&state)?, &id, &title)
}

#[tauri::command]
pub fn saved_match_delete(state: State<AppState>, id: String) -> Result<(), String> {
    saved_matches::delete(&dir(&state)?, &id)
}
