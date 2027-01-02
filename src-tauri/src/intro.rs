//! The new-game intro (league and club choices) and My Profile.

use fsw_core::career::extra::jobs::{self, RetirementSummary};
use fsw_core::career::profile::{self, ClubChoice, LeagueChoice, MyProfile};
use fsw_core::career::view::{self, CareerHeader};
use fsw_core::model::Id;
use serde::Serialize;
use tauri::State;

use super::{with_career_mut, with_career_read, with_world_read, AppState};

#[derive(Serialize)]
pub struct ResignResult {
    pub message: String,
    pub header: CareerHeader,
}

#[derive(Serialize)]
pub struct RetireResult {
    pub summary: RetirementSummary,
    pub header: CareerHeader,
}

/// Every league in the loaded world, for the active-leagues step.
#[tauri::command(async)]
pub fn intro_leagues(state: State<AppState>) -> Result<Vec<LeagueChoice>, String> {
    with_world_read(&state, "intro_leagues", profile::league_choices)
}

/// Clubs that can be taken over in the chosen leagues.
#[tauri::command(async)]
pub fn intro_clubs(state: State<AppState>, leagues: Vec<Id>) -> Result<Vec<ClubChoice>, String> {
    with_world_read(&state, "intro_clubs", |w| profile::club_choices(w, &leagues))
}

#[tauri::command(async)]
pub fn my_profile(state: State<AppState>) -> Result<MyProfile, String> {
    with_career_read(&state, "my_profile", |w, c, _| Ok(profile::my_profile(w, c)))
}

/// Saves what the player made in the appearance editor.
#[tauri::command(async)]
pub fn my_look_save(state: State<AppState>, look: profile::Look) -> Result<MyProfile, String> {
    with_career_mut(&state, "my_look_save", |w, c, _| {
        profile::restyle(c, look)?;
        Ok(profile::my_profile(w, c))
    })
}

#[tauri::command(async)]
pub fn career_resign(state: State<AppState>) -> Result<ResignResult, String> {
    with_career_mut(&state, "career_resign", |w, c, _| {
        let message = jobs::resign(w, c)?;
        Ok(ResignResult { message, header: view::header(w, c) })
    })
}

#[tauri::command(async)]
pub fn career_retire(state: State<AppState>) -> Result<RetireResult, String> {
    with_career_mut(&state, "career_retire", |w, c, _| {
        let summary = jobs::retire(w, c)?;
        Ok(RetireResult { summary, header: view::header(w, c) })
    })
}

#[tauri::command(async)]
pub fn career_start_new_manager(
    state: State<AppState>,
    club_id: Id,
    first_name: Option<String>,
    last_name: Option<String>,
) -> Result<CareerHeader, String> {
    with_career_mut(&state, "career_start_new_manager", |w, c, p| {
        jobs::start_new_manager_in_world(w, c, p, club_id, first_name, last_name)?;
        Ok(view::header(w, c))
    })
}
