//! Commands for the unified inbox: messages, decisions and deadlines.

use fsw_core::career::inbox::{self, Change, InboxView};
use tauri::State;

use crate::{with_career, AppState};

#[tauri::command(async)]
pub(crate) fn inbox_view(state: State<AppState>) -> Result<InboxView, String> {
    with_career(&state, |w, c, _| Ok(inbox::view(w, c)))
}

#[tauri::command(async)]
pub(crate) fn inbox_change(state: State<AppState>, change: Change) -> Result<InboxView, String> {
    with_career(&state, |w, c, _| {
        inbox::apply(c, change)?;
        Ok(inbox::view(w, c))
    })
}
