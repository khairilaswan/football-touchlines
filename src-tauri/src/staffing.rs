//! Commands for the Staff screen: overview, profiles, renewals and job changes.

use fsw_core::career::staffing::{self, StaffProfile, StaffView};
use fsw_core::model::{Id, StaffRole};
use serde::Serialize;
use tauri::State;

use crate::{with_career_mut, with_career_read, AppState};

#[derive(Serialize)]
pub(crate) struct StaffResult {
    message: String,
    view: StaffView,
}

#[tauri::command(async)]
pub(crate) fn staff_view(state: State<AppState>) -> Result<StaffView, String> {
    with_career_read(&state, "staff_view", |w, c, _| Ok(staffing::view(w, c)))
}

#[tauri::command(async)]
pub(crate) fn staff_profile(state: State<AppState>, staff_id: Id) -> Result<StaffProfile, String> {
    with_career_read(&state, "staff_profile", |w, c, _| staffing::profile(w, c, staff_id))
}

#[tauri::command(async)]
pub(crate) fn staff_renew(state: State<AppState>, staff_id: Id, wage: i64, years: u8) -> Result<StaffResult, String> {
    with_career_mut(&state, "staff_renew", |w, c, _| {
        let message = staffing::renew(w, c, staff_id, wage, years)?;
        Ok(StaffResult { message, view: staffing::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn staff_change_role(state: State<AppState>, staff_id: Id, role: StaffRole) -> Result<StaffResult, String> {
    with_career_mut(&state, "staff_change_role", |w, c, _| {
        let message = staffing::change_role(w, c, staff_id, role)?;
        Ok(StaffResult { message, view: staffing::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn staff_auto_renew(state: State<AppState>, on: bool) -> Result<StaffView, String> {
    with_career_mut(&state, "staff_auto_renew", |w, c, _| {
        staffing::set_auto_renew(c, on)?;
        Ok(staffing::view(w, c))
    })
}
