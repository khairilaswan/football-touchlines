//! Commands for the pages the core describes (medical centre, pre-season,
//! job centre and the other sections in `career::extra`).

use fsw_core::career::pages::{self, Page, PageInfo};
use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::{with_career_mut, with_career_read, AppState};

#[derive(Serialize)]
pub(crate) struct PageResult {
    message: String,
    page: Page,
}

#[tauri::command(async)]
pub(crate) fn page_list(state: State<AppState>) -> Result<Vec<PageInfo>, String> {
    with_career_read(&state, "page_list", |w, c, _| Ok(pages::list(w, c)))
}

#[tauri::command(async)]
pub(crate) fn page_view(state: State<AppState>, key: String, args: Option<Value>) -> Result<Page, String> {
    with_career_read(&state, "page_view", |w, c, _| pages::view(w, c, &key, &args.unwrap_or(Value::Null)))
}

#[tauri::command(async)]
pub(crate) fn page_act(state: State<AppState>, key: String, command: String, args: Option<Value>, view: Option<Value>) -> Result<PageResult, String> {
    with_career_mut(&state, "page_act", |w, c, p| {
        let message = pages::run(w, c, p, &key, &command, &args.unwrap_or(Value::Null))?;
        // The command may have closed the page (a new job, a resignation).
        let page = pages::view(w, c, &key, &view.clone().unwrap_or(Value::Null)).or_else(|_| pages::view(w, c, "jobs", &Value::Null))?;
        Ok(PageResult { message, page })
    })
}

/// Everything known about a fixture, played or still to come.
#[tauri::command(async)]
pub(crate) fn match_details(state: State<AppState>, fixture: u32) -> Result<fsw_core::career::matchinfo::MatchDetails, String> {
    with_career_read(&state, "match_details", |w, c, _| fsw_core::career::matchinfo::details(w, c, fixture).ok_or_else(|| "There is no such match.".to_string()))
}

/// Everything known about an international match, played or still to come.
#[tauri::command(async)]
pub(crate) fn intl_match_details(state: State<AppState>, fixture: u32) -> Result<fsw_core::career::matchinfo::MatchDetails, String> {
    with_career_read(&state, "intl_match_details", |w, c, _| fsw_core::career::matchinfo::intl_details(w, c, fixture).ok_or_else(|| "There is no such match.".to_string()))
}

/// The weather, pitch and referee expected for a fixture (shown before kick-off).
#[tauri::command(async)]
pub(crate) fn match_forecast(state: State<AppState>, fixture: u32) -> Result<fsw_core::career::extra::conditions::Forecast, String> {
    with_career_read(&state, "match_forecast", |w, c, _| {
        let f = c.fixture(fixture).cloned().ok_or("There is no such match.")?;
        Ok(fsw_core::career::extra::conditions::forecast(w, c, &f))
    })
}

/// Rule #14: full details (tables, groups, fixtures, stats, rules and past
/// winners) for any club competition or international competition edition.
#[tauri::command(async)]
pub(crate) fn competition_detail(
    state: State<AppState>,
    competition_id: Option<fsw_core::model::Id>,
    intl_key: Option<String>,
) -> Result<fsw_core::career::view::CompetitionDetail, String> {
    with_career_read(&state, "competition_detail", |w, c, _| {
        fsw_core::career::view::competition_detail(w, c, competition_id, intl_key.as_deref())
            .ok_or_else(|| "Competition details not found.".to_string())
    })
}

/// Advances a single day of an interruptible holiday so the player can return immediately at any time.
#[tauri::command(async)]
pub(crate) fn holiday_step(
    state: State<AppState>,
    until: String,
    options: Option<fsw_core::career::extra::worldhub::HolidayOptions>,
) -> Result<fsw_core::career::extra::worldhub::HolidayStep, String> {
    let target = fsw_core::date::Date::parse(&until).ok_or("Invalid return date (YYYY-MM-DD).")?;
    with_career_mut(&state, "holiday_step", |w, c, p| fsw_core::career::extra::worldhub::holiday_step(w, c, p, target, options))
}

/// Categorized Competitions Hub: Club (Domestic/Continental/Global/Other) and Nation competitions.
#[tauri::command(async)]
pub(crate) fn competitions_hub(state: State<AppState>) -> Result<fsw_core::career::view::CompetitionsHubView, String> {
    with_career_read(&state, "competitions_hub", |w, c, _| Ok(fsw_core::career::view::competitions_hub(w, c)))
}

/// Fog-of-war Club Pulse: observed Free Will arcs, heard activities, and active tactical objections.
#[tauri::command(async)]
pub(crate) fn free_will_pulse(state: State<AppState>) -> Result<fsw_core::talk::life::FreeWillPulseView, String> {
    with_career_read(&state, "free_will_pulse", |w, c, _| Ok(fsw_core::talk::life::free_will_pulse(w, c)))
}

/// Worldwide FM-style job security directory across all playable clubs.
#[tauri::command(async)]
pub(crate) fn job_security_view(state: State<AppState>) -> Result<fsw_core::career::extra::jobs::JobSecurityView, String> {
    with_career_read(&state, "job_security_view", |w, c, _| Ok(fsw_core::career::extra::jobs::job_security_view(w, c)))
}

/// Broadcast V4 Youth Competitions Hub view (standings, fixtures, leaders, internationals & honours).
#[tauri::command(async)]
pub(crate) fn youth_comps_hub(state: State<AppState>) -> Result<fsw_core::career::youth::page::YouthCompsHubView, String> {
    with_career_read(&state, "youth_comps_hub", |w, c, _| Ok(fsw_core::career::youth::page::hub_view(w, c)))
}
