//! Commands for the staff responsibilities screen.

use fsw_core::career::duties::{self, Change, DutiesView};
use serde::Serialize;
use tauri::State;

use crate::{with_career, AppState};

#[derive(Serialize)]
pub(crate) struct DutiesResult {
    message: String,
    view: DutiesView,
}

#[tauri::command(async)]
pub(crate) fn duties_view(state: State<AppState>) -> Result<DutiesView, String> {
    with_career(&state, |w, c, _| {
        duties::ensure(w, c);
        Ok(duties::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn duties_change(state: State<AppState>, change: Change) -> Result<DutiesResult, String> {
    with_career(&state, |w, c, _| {
        let message = duties::apply(w, c, change)?;
        Ok(DutiesResult { message, view: duties::view(w, c) })
    })
}

/// The director's three-season squad plan.
#[tauri::command(async)]
pub(crate) fn duties_plan(state: State<AppState>) -> Result<duties::squad::PlanView, String> {
    with_career(&state, |w, c, _| Ok(duties::squad::plan(w, c)))
}

/// Every promise made and how each is going.
#[tauri::command(async)]
pub(crate) fn duties_promises(state: State<AppState>) -> Result<duties::promises::PromisesView, String> {
    with_career(&state, |w, c, _| Ok(duties::promises::view(w, c)))
}
