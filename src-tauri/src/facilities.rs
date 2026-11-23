//! Commands for the club info and facilities screens.

use fsw_core::career::facilities::{self, Change, ClubInfo, FacilitiesView};
use serde::Serialize;
use tauri::State;

use crate::{with_career, AppState};

#[derive(Serialize)]
pub(crate) struct FacilitiesResult {
    message: String,
    view: FacilitiesView,
}

#[tauri::command(async)]
pub(crate) fn facilities_view(state: State<AppState>) -> Result<FacilitiesView, String> {
    with_career(&state, |w, c, _| {
        facilities::ensure(w, c);
        Ok(facilities::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn facilities_change(state: State<AppState>, change: Change) -> Result<FacilitiesResult, String> {
    with_career(&state, |w, c, _| {
        let message = facilities::apply(w, c, change)?;
        Ok(FacilitiesResult { message, view: facilities::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn club_info(state: State<AppState>) -> Result<ClubInfo, String> {
    with_career(&state, |w, c, p| {
        facilities::ensure(w, c);
        facilities::club_info(w, c, p).ok_or_else(|| "No club.".to_string())
    })
}

#[tauri::command(async)]
pub(crate) fn facilities_request_statue(state: State<AppState>, honouree: String, role: String) -> Result<FacilitiesResult, String> {
    with_career(&state, |w, c, _| {
        facilities::ensure(w, c);
        let message = facilities::request_statue(w, c, &honouree, &role)?;
        Ok(FacilitiesResult { message, view: facilities::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn facilities_request_satellite(state: State<AppState>, nation: String, city: String) -> Result<FacilitiesResult, String> {
    with_career(&state, |w, c, _| {
        facilities::ensure(w, c);
        let message = facilities::request_satellite_academy(w, c, &nation, &city)?;
        Ok(FacilitiesResult { message, view: facilities::view(w, c) })
    })
}
