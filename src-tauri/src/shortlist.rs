//! Tauri commands for structured recruitment shortlists.

use fsw_core::career::shortlist::{self, BulkScoutResult, EntryPatch, Priority, ShortlistDef, ShortlistView};
use fsw_core::model::Id;
use tauri::State;

use crate::{with_career, with_career_read, AppState};

#[tauri::command(async)]
pub fn shortlist_view(state: State<AppState>) -> Result<ShortlistView, String> {
    with_career_read(&state, "shortlist_view", |w, c, _| Ok(shortlist::view(w, c)))
}

#[tauri::command(async)]
pub fn shortlist_create_list(state: State<AppState>, name: String) -> Result<ShortlistDef, String> {
    with_career(&state, |w, c, _| shortlist::create_list(w, c, &name))
}

#[tauri::command(async)]
pub fn shortlist_rename_list(state: State<AppState>, list_id: u32, name: String) -> Result<(), String> {
    with_career(&state, |w, c, _| shortlist::rename_list(w, c, list_id, &name))
}

#[tauri::command(async)]
pub fn shortlist_delete_list(state: State<AppState>, list_id: u32) -> Result<(), String> {
    with_career(&state, |w, c, _| shortlist::delete_list(w, c, list_id))
}

#[tauri::command(async)]
pub fn shortlist_update_entry(state: State<AppState>, player_id: Id, patch: EntryPatch) -> Result<(), String> {
    with_career(&state, |w, c, _| shortlist::update_entry(w, c, player_id, patch))
}

#[tauri::command(async)]
pub fn shortlist_bulk_remove(state: State<AppState>, ids: Vec<Id>) -> Result<usize, String> {
    with_career(&state, |w, c, _| shortlist::bulk_remove(w, c, &ids))
}

#[tauri::command(async)]
pub fn shortlist_bulk_list(state: State<AppState>, ids: Vec<Id>, list_id: u32, add: bool) -> Result<usize, String> {
    with_career(&state, |w, c, _| shortlist::bulk_set_list(w, c, &ids, list_id, add))
}

#[tauri::command(async)]
pub fn shortlist_bulk_priority(state: State<AppState>, ids: Vec<Id>, priority: Priority) -> Result<usize, String> {
    with_career(&state, |w, c, _| shortlist::bulk_set_priority(w, c, &ids, priority))
}

#[tauri::command(async)]
pub fn shortlist_bulk_scout(state: State<AppState>, ids: Vec<Id>) -> Result<BulkScoutResult, String> {
    with_career(&state, |w, c, _| shortlist::bulk_scout(w, c, &ids))
}
