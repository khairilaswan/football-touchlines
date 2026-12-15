//! The new-game intro (league and club choices) and My Profile.

use fsw_core::career::profile::{self, ClubChoice, LeagueChoice, MyProfile};
use fsw_core::model::Id;
use tauri::State;

use super::{with_career_read, with_world_read, AppState};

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
