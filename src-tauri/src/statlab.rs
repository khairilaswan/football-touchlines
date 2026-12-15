//! Commands for the Stat Finder screen.

use fsw_core::career::statlab::{self, query, Query, QueryResult, SavedView, StatLabView};
use tauri::State;

use crate::{with_career_mut, with_career_read, AppState};

#[tauri::command(async)]
pub(crate) fn statlab_view(state: State<AppState>) -> Result<StatLabView, String> {
    with_career_mut(&state, "statlab_view", |w, c, _| {
        statlab::ensure(w, c);
        Ok(statlab::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn statlab_query(state: State<AppState>, query: Query) -> Result<QueryResult, String> {
    with_career_read(&state, "statlab_query", |w, c, _| Ok(query::run(w, c, &query)))
}

/// Each player's record with and without him.
#[tauri::command(async)]
pub(crate) fn statlab_impact(state: State<AppState>, query: Query) -> Result<query::ImpactView, String> {
    with_career_read(&state, "statlab_impact", |w, c, _| Ok(query::impact(w, c, &query)))
}

#[tauri::command(async)]
pub(crate) fn statlab_save(state: State<AppState>, name: String, query: Query) -> Result<Vec<SavedView>, String> {
    with_career_mut(&state, "statlab_save", |w, c, _| statlab::save(w, c, &name, query))
}

#[tauri::command(async)]
pub(crate) fn statlab_unsave(state: State<AppState>, id: u32) -> Result<Vec<SavedView>, String> {
    with_career_mut(&state, "statlab_unsave", |w, c, _| Ok(statlab::unsave(w, c, id)))
}

// ------------------------------------------------------------ Analytics hub

use fsw_core::career::statlab::hub::{self, ask::Answer, Dashboard, SectionView};
use serde_json::Value;

/// One Analytics screen and tab, built with the picked match, player or opponent.
#[tauri::command(async)]
pub(crate) fn analytics_section(state: State<AppState>, section: String, tab: String, args: Value) -> Result<SectionView, String> {
    with_career_read(&state, "analytics_section", |w, c, _| hub::section(w, c, &section, &tab, &args))
}

/// Charts for an ordinary screen (player profile, match details, squad,
/// finances, league tables).
#[tauri::command(async)]
pub(crate) fn page_visuals(state: State<AppState>, page: String, args: Value) -> Result<Vec<hub::Panel>, String> {
    with_career_read(&state, "page_visuals", |w, c, _| hub::visuals::page(w, c, &page, &args))
}

/// Opta-style player analysis: pitch maps, 6-page percentile radars and match log.
#[tauri::command(async)]
pub(crate) fn player_analysis(state: State<AppState>, player_id: fsw_core::model::Id) -> Result<hub::player_analysis::PlayerAnalysisView, String> {
    with_career_read(&state, "player_analysis", |w, c, _| hub::player_analysis::build(w, c, player_id))
}

/// Computes a second player's radars on the same peer scale as `player_id` for head-to-head Compare mode.
#[tauri::command(async)]
pub(crate) fn player_radar_compare(
    state: State<AppState>,
    player_id: fsw_core::model::Id,
    other_id: fsw_core::model::Id,
) -> Result<hub::player_analysis::CompareRadarView, String> {
    with_career_read(&state, "player_radar_compare", |w, c, _| hub::player_analysis::radar_compare(w, c, player_id, other_id))
}

/// Opta-style Competition Analysis ("STATS") across Players, Clubs and Nations for any league/cup/tournament.
#[tauri::command(async)]
pub(crate) fn competition_analysis(
    state: State<AppState>,
    comp_key: Option<String>,
    entity: Option<String>,
) -> Result<hub::competition_analysis::CompetitionAnalysisView, String> {
    with_career_read(&state, "competition_analysis", |w, c, _| {
        hub::competition_analysis::build(w, c, comp_key.as_deref(), entity.as_deref())
    })
}

#[tauri::command(async)]
pub(crate) fn analytics_ask(state: State<AppState>, question: String) -> Result<Answer, String> {
    with_career_read(&state, "analytics_ask", |w, c, _| Ok(hub::ask::ask(w, c, &question)))
}

#[tauri::command(async)]
pub(crate) fn analytics_dashboard(state: State<AppState>) -> Result<Dashboard, String> {
    with_career_read(&state, "analytics_dashboard", |w, c, _| Ok(hub::dashboard(w, c)))
}

#[tauri::command(async)]
pub(crate) fn analytics_pin(state: State<AppState>, section: String, tab: String, panel: String, args: Value, title: String) -> Result<(), String> {
    with_career_mut(&state, "analytics_pin", |_, c, _| hub::pin(c, &section, &tab, &panel, args, &title))
}

#[tauri::command(async)]
pub(crate) fn analytics_unpin(state: State<AppState>, id: u32) -> Result<(), String> {
    with_career_mut(&state, "analytics_unpin", |_, c, _| {
        hub::unpin(c, id);
        Ok(())
    })
}

#[tauri::command(async)]
pub(crate) fn analytics_move_pin(state: State<AppState>, id: u32, up: bool) -> Result<(), String> {
    with_career_mut(&state, "analytics_move_pin", |_, c, _| {
        hub::move_pin(c, id, up);
        Ok(())
    })
}

#[tauri::command(async)]
pub(crate) fn analytics_add_alert(state: State<AppState>, kind: String, player: Option<u32>, n: f32) -> Result<(), String> {
    with_career_mut(&state, "analytics_add_alert", |_, c, _| hub::add_alert(c, &kind, player.map(|p| p as fsw_core::model::Id), n))
}

#[tauri::command(async)]
pub(crate) fn analytics_remove_alert(state: State<AppState>, id: u32) -> Result<(), String> {
    with_career_mut(&state, "analytics_remove_alert", |_, c, _| {
        hub::remove_alert(c, id);
        Ok(())
    })
}

/// Post-match Film Room bundle: auto-flagged Coach's Tape moments, 22-slot player lookup,
/// manager tape credibility, and active coaching imprints.
#[tauri::command(async)]
pub(crate) fn match_film_view(state: State<AppState>, fixture_id: Option<u32>) -> Result<fsw_core::talk::film::MatchFilmView, String> {
    with_career_read(&state, "match_film_view", |w, c, _| Ok(fsw_core::talk::film::match_film_view(w, c, fixture_id)))
}
