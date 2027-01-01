//! Commands for the club info and facilities screens.

use fsw_core::career::canteen::{self, Canteen};
use fsw_core::career::facilities::{self, Change, ClubInfo, FacilitiesView};
use fsw_core::career::press_board::{self, PressBoard};
use fsw_core::career::training_ground::{self, Practice, TrainingGround, VisitHour};
use fsw_core::model::SquadRole;
use serde::Serialize;
use tauri::State;

use crate::{with_career, with_career_mut, with_career_read, AppState};

#[derive(Serialize)]
pub(crate) struct FacilitiesResult {
    message: String,
    view: FacilitiesView,
}

#[tauri::command(async)]
pub(crate) fn facilities_view(state: State<AppState>) -> Result<FacilitiesView, String> {
    if let Some(view) = with_career_read(&state, "facilities_view", |w, c, _| {
        Ok(facilities::is_ready(c).then(|| facilities::view(w, c)))
    })? {
        return Ok(view);
    }
    with_career_mut(&state, "facilities_view", |w, c, _| {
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
pub(crate) fn training_ground(state: State<AppState>, team: SquadRole) -> Result<TrainingGround, String> {
    with_career_read(&state, "training_ground", |w, c, _| training_ground::view(w, c, team))
}

/// Lunch in the canteen today, for the 3D view and its list.
#[tauri::command(async)]
pub(crate) fn canteen_view(state: State<AppState>) -> Result<Canteen, String> {
    with_career_read(&state, "canteen_view", |w, c, _| canteen::view(w, c))
}

/// What hangs behind the manager in the press room, for the 3D view.
#[tauri::command(async)]
pub(crate) fn press_board(state: State<AppState>) -> Result<Option<PressBoard>, String> {
    with_career_read(&state, "press_board", |w, c, _| Ok(press_board::view(w, c)))
}

/// When the user can watch an academy team in the next two weeks.
#[tauri::command(async)]
pub(crate) fn training_visit_hours(state: State<AppState>, team: SquadRole) -> Result<Vec<VisitHour>, String> {
    with_career_read(&state, "training_visit_hours", |w, c, _| Ok(training_ground::visit_hours(w, c, team)))
}

/// The practice match of the session that begins at `start`. The career is free again while it is played.
#[tauri::command(async)]
pub(crate) fn training_practice(state: State<AppState>, team: SquadRole, start: u16) -> Result<Practice, String> {
    with_career_read(&state, "training_practice", |w, c, _| training_ground::sides(w, c, team, start))?.play()
}
