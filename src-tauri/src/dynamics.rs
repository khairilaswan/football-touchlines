//! Commands for the squad dynamics screen.

use fsw_core::career::dynamics::{self, DynamicsView};
use tauri::State;

use crate::{with_career, AppState};

#[tauri::command(async)]
pub(crate) fn dynamics_view(state: State<AppState>) -> Result<DynamicsView, String> {
    with_career(&state, |w, c, _| {
        dynamics::ensure(w, c);
        Ok(dynamics::view(w, c))
    })
}
