//! Commands for the club info and facilities screens.

use fsw_core::career::facilities::{self, Change, ClubInfo, FacilitiesView};
use fsw_core::career::training_ground::{self, Practice, TrainingGround};
use serde::Serialize;
use tauri::State;

use crate::{with_career, with_career_read, AppState};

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

/// The training ground today, for the 3D view.
#[tauri::command(async)]
pub(crate) fn training_ground(state: State<AppState>) -> Result<TrainingGround, String> {
    with_career_read(&state, "training_ground", |w, c, _| training_ground::view(w, c))
}

/// The practice match of the session that begins at `start`. The career is free again while it is played.
#[tauri::command(async)]
pub(crate) fn training_practice(state: State<AppState>, start: u16) -> Result<Practice, String> {
    with_career_read(&state, "training_practice", |w, c, _| training_ground::sides(w, c, start))?.play()
}
