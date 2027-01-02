//! Commands for the club's office: sponsorship and the commercial
//! department, the news desk, and the calendar.

use fsw_core::career::commercial::{self, CommercialAction, CommercialView, Companies, CompanyAction};
use fsw_core::career::news::{self, NewsFeed};
use fsw_core::career::schedule::{self, CalendarView};
use fsw_core::date::Date;
use serde::Serialize;
use tauri::State;

use crate::{with_career_mut, with_career_read, AppState};

#[derive(Serialize)]
pub(crate) struct CommercialResult {
    message: String,
    view: CommercialView,
}

#[tauri::command(async)]
pub(crate) fn commercial_view(state: State<AppState>) -> Result<CommercialView, String> {
    with_career_mut(&state, "commercial_view", |w, c, pack| {
        if c.seat.at_club() {
            commercial::setup(w, c, pack);
        }
        Ok(commercial::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn commercial_action(state: State<AppState>, action: CommercialAction) -> Result<CommercialResult, String> {
    with_career_mut(&state, "commercial_action", |w, c, _| {
        let message = commercial::act(w, c, action)?;
        Ok(CommercialResult { message, view: commercial::view(w, c) })
    })
}

#[derive(Serialize)]
pub(crate) struct CompanyResult {
    message: String,
    view: Companies,
}

/// Every sponsor company in the game and the clubs each one sponsors.
#[tauri::command(async)]
pub(crate) fn companies_view(state: State<AppState>) -> Result<Companies, String> {
    with_career_mut(&state, "companies_view", |w, c, _| {
        commercial::ensure_companies(c);
        Ok(commercial::companies(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn company_action(state: State<AppState>, action: CompanyAction) -> Result<CompanyResult, String> {
    with_career_mut(&state, "company_action", |w, c, _| {
        let message = commercial::company_act(w, c, action)?;
        Ok(CompanyResult { message, view: commercial::companies(w, c) })
    })
}

/// The career club's four kits and who tries them on, for the kit editor.
#[tauri::command(async)]
pub(crate) fn kits_view(state: State<AppState>) -> Result<fsw_core::career::kit_design::KitRoom, String> {
    with_career_read(&state, "kits_view", |w, c, _| fsw_core::career::kit_design::room(w, Some(c), c.club_id).ok_or_else(|| "No club.".to_string()))
}

#[tauri::command(async)]
pub(crate) fn kits_save(app: tauri::AppHandle, state: State<AppState>, kits: fsw_core::career::kit_design::KitSet) -> Result<String, String> {
    let msg = with_career_mut(&state, "kits_save", |w, c, _| fsw_core::career::kit_design::save(w, c, kits))?;
    // Kit pictures and crests on screen redraw.
    use tauri::Emitter;
    let _ = app.emit("studio-changed", ());
    Ok(msg)
}

#[tauri::command(async)]
pub(crate) fn news_feed(state: State<AppState>) -> Result<NewsFeed, String> {
    with_career_read(&state, "news_feed", |w, c, _| Ok(news::feed(w, c)))
}

#[tauri::command(async)]
pub(crate) fn news_read(state: State<AppState>, id: Option<u32>) -> Result<(), String> {
    with_career_mut(&state, "news_read", |_, c, _| {
        news::mark_read(c, id);
        Ok(())
    })
}

#[tauri::command(async)]
pub(crate) fn calendar(state: State<AppState>, year: i32, month: u8) -> Result<CalendarView, String> {
    with_career_read(&state, "calendar", |w, c, _| Ok(schedule::month(w, c, year, month)))
}

#[tauri::command(async)]
pub(crate) fn add_reminder(state: State<AppState>, date: Date, text: String, stop: bool) -> Result<CalendarView, String> {
    with_career_mut(&state, "add_reminder", |w, c, _| {
        schedule::add_reminder(c, date, &text, stop)?;
        Ok(schedule::month(w, c, date.year, date.month))
    })
}

#[tauri::command(async)]
pub(crate) fn remove_reminder(state: State<AppState>, id: u32, year: i32, month: u8) -> Result<CalendarView, String> {
    with_career_mut(&state, "remove_reminder", |w, c, _| {
        schedule::remove_reminder(c, id);
        Ok(schedule::month(w, c, year, month))
    })
}
