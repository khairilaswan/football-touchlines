//! Commands for the Performance Dynamics System: player states, the club's
//! states page, matchday readiness, active counterplay actions, and post-match peak/flop lines.

use fsw_core::career::pds::{
    self as pds,
    view::{MatchdayOverview, Overview, PlayerPds},
    ActionOutcome, CounterplayAction, MatchReport,
};
use fsw_core::model::Id;
use tauri::State;

use crate::{with_career_mut, with_career_read, AppState};

/// The club's states page.
#[tauri::command(async)]
pub(crate) fn pds_overview(state: State<AppState>) -> Result<Overview, String> {
    with_career_mut(&state, "pds_overview", |w, c, _| {
        pds::settle(w, c);
        Ok(pds::view::overview(w, c))
    })
}

/// One player's known states, clues, counterplay actions, boosted values and log.
#[tauri::command(async)]
pub(crate) fn pds_player(state: State<AppState>, id: Id) -> Result<Option<PlayerPds>, String> {
    with_career_mut(&state, "pds_player", |w, c, _| {
        pds::settle(w, c);
        Ok(pds::view::player(w, c, id))
    })
}

/// Fixture-aware Matchday PDS readiness and scout-uncovered opponent intel.
#[tauri::command(async)]
pub(crate) fn pds_matchday(state: State<AppState>, fixture: Option<u32>) -> Result<Option<MatchdayOverview>, String> {
    with_career_mut(&state, "pds_matchday", |w, c, _| {
        pds::settle(w, c);
        Ok(pds::view::matchday(w, c, fixture))
    })
}

/// Performs an active counterplay action for one of the manager's players.
#[tauri::command(async)]
pub(crate) fn pds_action(state: State<AppState>, player: Id, action: CounterplayAction) -> Result<ActionOutcome, String> {
    with_career_mut(&state, "pds_action", |w, c, _| {
        pds::settle(w, c);
        Ok(pds::perform_action(w, c, player, action))
    })
}

/// Known active states for every player of a club (squad list icons); the human
/// player's club when none is named.
#[tauri::command(async)]
pub(crate) fn pds_club_states(state: State<AppState>, club: Option<Id>) -> Result<std::collections::BTreeMap<Id, Vec<pds::view::StateView>>, String> {
    with_career_read(&state, "pds_club_states", |w, c, _| {
        let club = club.unwrap_or(c.club_id);
        Ok(pds::view::club_states(w, c, club))
    })
}

/// The peak- and flop-performance lines of one match.
#[tauri::command(async)]
pub(crate) fn pds_report(state: State<AppState>, fixture_id: u32) -> Result<Option<MatchReport>, String> {
    with_career_read(&state, "pds_report", |_, c, _| Ok(pds::view::report(c, fixture_id)))
}

/// Switches the whole system off (or back on) for this save.
#[tauri::command(async)]
pub(crate) fn pds_set_off(state: State<AppState>, off: bool) -> Result<(), String> {
    with_career_mut(&state, "pds_set_off", |_, c, _| {
        c.pds.off = off;
        Ok(())
    })
}

/// Every state the system knows about (names, icons, effects).
#[tauri::command(async)]
pub(crate) fn pds_catalogue() -> Vec<pds::view::CatalogueEntry> {
    pds::view::catalogue()
}
