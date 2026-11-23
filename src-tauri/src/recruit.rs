//! Commands for the club page and the Recruitment screen.

use fsw_core::career::club_page::{self, ClubPage};
use fsw_core::career::recruit::{self, Brief, Focus, FullReport, PlayerSearch, RecruitView, SearchRow, StaffCandidate, StaffSearch};
use fsw_core::model::Id;
use tauri::State;

use super::{with_career, AppState};

#[tauri::command(async)]
pub fn club_page(state: State<AppState>, club_id: Id) -> Result<ClubPage, String> {
    with_career(&state, |w, c, pack| club_page::club_page(w, c, pack, club_id).ok_or_else(|| "unknown club".into()))
}

#[tauri::command(async)]
pub fn recruit_view(state: State<AppState>) -> Result<RecruitView, String> {
    with_career(&state, |w, c, _| Ok(recruit::view(w, c)))
}

#[tauri::command(async)]
pub fn recruit_search(state: State<AppState>, search: PlayerSearch) -> Result<Vec<SearchRow>, String> {
    with_career(&state, |w, c, _| Ok(recruit::player_search(w, c, &search)))
}

#[tauri::command(async)]
pub fn recruit_search_page(state: State<AppState>, search: recruit::PagedSearch) -> Result<recruit::Page<SearchRow>, String> {
    with_career(&state, |w, c, _| Ok(recruit::player_search_page(w, c, &search)))
}

#[tauri::command(async)]
pub fn recruit_nationalities(state: State<AppState>) -> Result<Vec<String>, String> {
    with_career(&state, |w, _, _| Ok(recruit::nationalities(w)))
}

#[tauri::command(async)]
pub fn scout_report(state: State<AppState>, player_id: Id) -> Result<FullReport, String> {
    with_career(&state, |w, c, _| {
        recruit::mark_seen(c, Some(player_id));
        recruit::full_report(w, c, player_id)
    })
}

#[tauri::command(async)]
pub fn reports_seen(state: State<AppState>) -> Result<RecruitView, String> {
    with_career(&state, |w, c, _| {
        recruit::mark_seen(c, None);
        Ok(recruit::view(w, c))
    })
}

#[tauri::command(async)]
pub fn scout_assign(state: State<AppState>, scout_id: Id, focus: Focus, brief: Brief, months: Option<u8>) -> Result<RecruitView, String> {
    with_career(&state, |w, c, _| {
        recruit::assign(w, c, scout_id, focus, brief, months)?;
        Ok(recruit::view(w, c))
    })
}

#[tauri::command(async)]
pub fn scout_cancel(state: State<AppState>, assignment: u32) -> Result<RecruitView, String> {
    with_career(&state, |w, c, _| {
        recruit::cancel(c, assignment)?;
        Ok(recruit::view(w, c))
    })
}

#[tauri::command(async)]
pub fn staff_search(state: State<AppState>, search: StaffSearch) -> Result<Vec<StaffCandidate>, String> {
    with_career(&state, |w, c, _| Ok(recruit::staff_search(w, c, &search)))
}

#[tauri::command(async)]
pub fn my_staff(state: State<AppState>) -> Result<Vec<StaffCandidate>, String> {
    with_career(&state, |w, c, _| Ok(recruit::my_staff(w, c)))
}

#[tauri::command(async)]
pub fn hire_staff(state: State<AppState>, staff_id: Id, wage: i64, years: u8) -> Result<String, String> {
    with_career(&state, |w, c, _| recruit::hire_staff(w, c, staff_id, wage, years))
}

#[tauri::command(async)]
pub fn release_staff(state: State<AppState>, staff_id: Id) -> Result<String, String> {
    with_career(&state, |w, c, _| recruit::release_staff(w, c, staff_id))
}

#[tauri::command(async)]
pub fn toggle_staff_shortlist(state: State<AppState>, staff_id: Id) -> Result<(), String> {
    with_career(&state, |_, c, _| {
        recruit::toggle_staff_shortlist(c, staff_id);
        Ok(())
    })
}
