//! Commands for the Performance Dynamics System: player states, the club's
//! states page and post-match peak lines.

use fsw_core::career::pds::{
    self as pds,
    view::{Overview, PlayerPds},
    MatchReport,
};
use fsw_core::model::Id;
use tauri::State;

use crate::{with_career, AppState};

/// The club's states page.
#[tauri::command(async)]
pub(crate) fn pds_overview(state: State<AppState>) -> Result<Overview, String> {
    with_career(&state, |w, c, _| {
        pds::settle(w, c);
        Ok(pds::view::overview(w, c))
    })
}

/// One player's known states, boosted values and log.
#[tauri::command(async)]
pub(crate) fn pds_player(state: State<AppState>, id: Id) -> Result<Option<PlayerPds>, String> {
    with_career(&state, |w, c, _| {
        pds::settle(w, c);
        Ok(pds::view::player(w, c, id))
    })
}

/// Known states for every player of a club (squad list icons); the human
/// player's club when none is named.
#[tauri::command(async)]
pub(crate) fn pds_club_states(state: State<AppState>, club: Option<Id>) -> Result<std::collections::BTreeMap<Id, Vec<pds::view::StateView>>, String> {
    with_career(&state, |w, c, _| {
        let club = club.unwrap_or(c.club_id);
        Ok(pds::view::club_states(w, c, club))
    })
}

/// The peak-performance lines of one match.
#[tauri::command(async)]
pub(crate) fn pds_report(state: State<AppState>, fixture_id: u32) -> Result<Option<MatchReport>, String> {
    with_career(&state, |_, c, _| Ok(pds::view::report(c, fixture_id)))
}

/// Switches the whole system off (or back on) for this save.
#[tauri::command(async)]
pub(crate) fn pds_set_off(state: State<AppState>, off: bool) -> Result<(), String> {
    with_career(&state, |_, c, _| {
        c.pds.off = off;
        Ok(())
    })
}

/// Every state the system knows about (names, icons, effects).
#[tauri::command(async)]
pub(crate) fn pds_catalogue() -> Vec<pds::view::CatalogueEntry> {
    pds::view::catalogue()
}
