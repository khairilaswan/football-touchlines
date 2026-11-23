//! Commands for the youth academy screen.

use fsw_core::career::academy::{self, AcademyView, Change};
use serde::Serialize;
use tauri::State;

use crate::{with_career, AppState};

#[derive(Serialize)]
pub(crate) struct AcademyResult {
    message: String,
    view: AcademyView,
}

#[tauri::command(async)]
pub(crate) fn academy_view(state: State<AppState>) -> Result<AcademyView, String> {
    with_career(&state, |w, c, _| {
        academy::ensure(w, c);
        Ok(academy::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn academy_change(state: State<AppState>, change: Change) -> Result<AcademyResult, String> {
    with_career(&state, |w, c, _| {
        let message = academy::apply(w, c, change)?;
        Ok(AcademyResult { message, view: academy::view(w, c) })
    })
}
