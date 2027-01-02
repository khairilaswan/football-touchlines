//! Commands for the city around the club and what the player does there.

use fsw_core::career::agenda;
use fsw_core::career::city::dining::{self, Dining};
use fsw_core::career::city::home::{self, HomeLook, HomeView};
use fsw_core::career::city::office::{self, OfficeView};
use fsw_core::career::city::plans::{self, Answer, Ask, Contact, Form};
use fsw_core::career::city::{self, CityView, Errand, HomeKind, TownRow, Venue};
use fsw_core::model::Id;
use fsw_core::talk::Who;
use serde::Serialize;
use tauri::State;

use crate::agenda::AgendaResult;
use crate::{with_career, with_career_read, AppState};

#[tauri::command(async)]
pub(crate) fn city_view(state: State<AppState>, club: Option<Id>) -> Result<CityView, String> {
    with_career_read(&state, "city_view", |w, c, _| city::view(w, c, club))
}

/// The restaurant around the player, when they are in one.
#[tauri::command(async)]
pub(crate) fn city_dining(state: State<AppState>) -> Result<Option<Dining>, String> {
    with_career_read(&state, "city_dining", |w, c, _| Ok(dining::view(w, c)))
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

/// People to invite: those the player knows, and anybody in football whose name or club has `text` in it.
#[tauri::command(async)]
pub(crate) fn city_contacts(state: State<AppState>, text: String) -> Result<Vec<Contact>, String> {
    with_career_read(&state, "city_contacts", |w, c, _| Ok(plans::contacts(w, c, &text)))
}

/// Where and when one person can be invited, and how likely they are to come.
#[tauri::command(async)]
pub(crate) fn city_form(state: State<AppState>, who: Who, venue: Option<Venue>, club: Option<Id>, own_town: bool) -> Result<Form, String> {
    with_career_read(&state, "city_form", |w, c, _| plans::form(w, c, who, venue, club, own_town))
}

#[derive(Serialize)]
pub(crate) struct AskResult {
    answer: Answer,
    view: agenda::AgendaView,
}

/// Invites somebody and brings back their answer.
#[tauri::command(async)]
pub(crate) fn city_ask(state: State<AppState>, ask: Ask) -> Result<AskResult, String> {
    with_career(&state, |w, c, _| {
        let answer = plans::ask(w, c, ask)?;
        Ok(AskResult { answer, view: agenda::view(w, c) })
    })
}

/// Says yes or no to somebody who has invited the player, or who named another evening.
#[tauri::command(async)]
pub(crate) fn city_answer(state: State<AppState>, id: u32, yes: bool) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let message = plans::answer(w, c, id, yes)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

/// The inside of the home that the player lives in, or of one of this kind that the agent has.
#[tauri::command(async)]
pub(crate) fn home_view(state: State<AppState>, listed: Option<HomeKind>) -> Result<HomeView, String> {
    with_career_read(&state, "home_view", |w, c, _| home::view(w, c, listed))
}

/// Keeps a new look, or the first one again with `None`.
#[tauri::command(async)]
pub(crate) fn home_decorate(state: State<AppState>, look: Option<HomeLook>) -> Result<HomeView, String> {
    with_career(&state, |w, c, _| home::decorate(w, c, look))
}

/// The player's office at the club.
#[tauri::command(async)]
pub(crate) fn office_view(state: State<AppState>) -> Result<OfficeView, String> {
    with_career_read(&state, "office_view", |w, c, _| office::view(w, c))
}

/// Keeps a new look of the office, or the first one again with `None`.
#[tauri::command(async)]
pub(crate) fn office_decorate(state: State<AppState>, look: Option<HomeLook>) -> Result<OfficeView, String> {
    with_career(&state, |w, c, _| office::decorate(w, c, look))
}
