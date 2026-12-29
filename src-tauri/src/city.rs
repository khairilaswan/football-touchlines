//! Commands for the city around the club and what the player does there.

use fsw_core::career::agenda;
use fsw_core::career::city::{self, CityView, Errand, TownRow};
use fsw_core::model::Id;
use tauri::State;

use crate::agenda::AgendaResult;
use crate::{with_career, with_career_read, AppState};

#[tauri::command(async)]
pub(crate) fn city_view(state: State<AppState>, club: Option<Id>) -> Result<CityView, String> {
    with_career_read(&state, "city_view", |w, c, _| city::view(w, c, club))
}

#[tauri::command(async)]
pub(crate) fn city_towns(state: State<AppState>) -> Result<Vec<TownRow>, String> {
    with_career_read(&state, "city_towns", |w, c, _| city::towns(w, c))
}

/// Travels to the town where `club` plays.
#[tauri::command(async)]
pub(crate) fn city_travel(state: State<AppState>, club: Id) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let message = agenda::visit_town(w, c, club)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn city_run(state: State<AppState>, errand: Errand) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let message = city::run(w, c, errand)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}
