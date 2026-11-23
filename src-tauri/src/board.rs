//! Commands for the Board screen: objectives, budget requests and job
//! security.

use fsw_core::career::board::{self, BoardAction, BoardView};
use serde::Serialize;
use tauri::State;

use crate::{with_career, AppState};

#[derive(Serialize)]
pub(crate) struct BoardResult {
    message: String,
    view: BoardView,
}

#[tauri::command(async)]
pub(crate) fn board_view(state: State<AppState>) -> Result<BoardView, String> {
    with_career(&state, |w, c, _| {
        board::ensure(w, c);
        Ok(board::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn board_action(state: State<AppState>, action: BoardAction) -> Result<BoardResult, String> {
    with_career(&state, |w, c, _| {
        let message = board::act(w, c, action)?;
        Ok(BoardResult { message, view: board::view(w, c) })
    })
}
