//! Commands for the Scouting screen (the scouting network on top of
//! Recruitment): overview, scouts, reports, focuses, the meeting, intel,
//! deep reports and clips, and every action on them.

use fsw_core::career::recruit::{self, Brief, Focus, ReportRow};
use fsw_core::career::scouting::report::{self, CompareRow, DeepReport, SimilarMode};
use fsw_core::career::scouting::view::{self, FocusView, IntelView, MatchOption, MeetingView, Overview, Row, ScoutCard, Tournament};
use fsw_core::career::scouting::{clips, intel, network, opinion, work, Decision, Philosophy, Watcher};
use fsw_core::model::Id;
use tauri::State;

use super::{with_career, with_career_mut, with_career_read, AppState};

#[tauri::command(async)]
pub fn scouting_overview(state: State<AppState>) -> Result<Overview, String> {
    with_career_mut(&state, "scouting_overview", |w, c, _| {
        network::ensure(w, c);
        Ok(view::overview(w, c))
    })
}

#[tauri::command(async)]
pub fn scouting_scouts(state: State<AppState>) -> Result<Vec<ScoutCard>, String> {
    with_career_read(&state, "scouting_scouts", |w, c, _| Ok(view::scouts(w, c)))
}

#[tauri::command(async)]
pub fn scouting_reports(state: State<AppState>) -> Result<Vec<Row>, String> {
    with_career_read(&state, "scouting_reports", |w, c, _| Ok(view::reports(w, c)))
}

#[tauri::command(async)]
pub fn scouting_reports_seen(state: State<AppState>) -> Result<(), String> {
    with_career_mut(&state, "scouting_reports_seen", |_, c, _| {
        recruit::mark_seen(c, None);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn scouting_shortlist(state: State<AppState>) -> Result<Vec<Row>, String> {
    with_career_read(&state, "scouting_shortlist", |w, c, _| Ok(view::shortlist(w, c)))
}

#[tauri::command(async)]
pub fn scouting_report(state: State<AppState>, player_id: Id) -> Result<DeepReport, String> {
    with_career_mut(&state, "scouting_report", |w, c, _| {
        recruit::mark_seen(c, Some(player_id));
        report::deep(w, c, player_id)
    })
}

#[tauri::command(async)]
pub fn scouting_clips(state: State<AppState>, player_id: Id) -> Result<clips::Clips, String> {
    with_career_read(&state, "scouting_clips", |w, c, _| clips::clips(w, c, player_id))
}

#[tauri::command(async)]
pub fn scouting_focuses(state: State<AppState>) -> Result<Vec<FocusView>, String> {
    with_career_read(&state, "scouting_focuses", |w, c, _| Ok(view::focuses(w, c)))
}

#[tauri::command(async)]
pub fn scouting_focus_save(state: State<AppState>, focus: work::FocusInput) -> Result<Vec<FocusView>, String> {
    with_career_mut(&state, "scouting_focus_save", |w, c, _| {
        work::save_focus(w, c, focus)?;
        Ok(view::focuses(w, c))
    })
}

#[tauri::command(async)]
pub fn scouting_focus_toggle(state: State<AppState>, id: u32) -> Result<Vec<FocusView>, String> {
    with_career_mut(&state, "scouting_focus_toggle", |w, c, _| {
        work::toggle_focus(c, id)?;
        Ok(view::focuses(w, c))
    })
}

#[tauri::command(async)]
pub fn scouting_focus_delete(state: State<AppState>, id: u32) -> Result<Vec<FocusView>, String> {
    with_career_mut(&state, "scouting_focus_delete", |w, c, _| {
        work::delete_focus(c, id)?;
        Ok(view::focuses(w, c))
    })
}

#[tauri::command(async)]
pub fn scouting_focus_seen(state: State<AppState>, id: u32) -> Result<(), String> {
    with_career_mut(&state, "scouting_focus_seen", |_, c, _| {
        work::focus_seen(c, id);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn scouting_meeting(state: State<AppState>) -> Result<MeetingView, String> {
    with_career_read(&state, "scouting_meeting", |w, c, _| Ok(view::meeting(w, c)))
}

#[tauri::command(async)]
pub fn scouting_decide(state: State<AppState>, player_id: Id, decision: Decision) -> Result<String, String> {
    with_career_mut(&state, "scouting_decide", |w, c, _| work::decide(w, c, player_id, decision))
}

#[tauri::command(async)]
pub fn scouting_unignore(state: State<AppState>, player_id: Id) -> Result<(), String> {
    with_career_mut(&state, "scouting_unignore", |_, c, _| {
        work::unignore(c, player_id);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn scouting_intel(state: State<AppState>) -> Result<Vec<IntelView>, String> {
    with_career_mut(&state, "scouting_intel", |w, c, _| {
        let v = view::intel(w, c);
        intel::mark_seen(c);
        Ok(v)
    })
}

#[tauri::command(async)]
pub fn scouting_intel_answer(state: State<AppState>, id: u32, yes: bool) -> Result<String, String> {
    with_career_mut(&state, "scouting_intel_answer", |w, c, _| intel::answer(w, c, id, yes))
}

#[tauri::command(async)]
pub fn scouting_radar(state: State<AppState>) -> Result<Vec<ReportRow>, String> {
    with_career_read(&state, "scouting_radar", |w, c, _| Ok(report::radar(w, c)))
}

#[tauri::command(async)]
pub fn scouting_similar(state: State<AppState>, player_id: Id, mode: SimilarMode) -> Result<Vec<ReportRow>, String> {
    with_career_read(&state, "scouting_similar", |w, c, _| report::similar(w, c, player_id, mode))
}

#[tauri::command(async)]
pub fn scouting_compare(state: State<AppState>, ids: Vec<Id>) -> Result<Vec<CompareRow>, String> {
    with_career_read(&state, "scouting_compare", |w, c, _| report::compare(w, c, &ids))
}

#[tauri::command(async)]
pub fn scouting_assign(state: State<AppState>, scout_id: Id, focus: Focus, brief: Brief, days: Option<u16>) -> Result<(), String> {
    with_career_mut(&state, "scouting_assign", |w, c, _| recruit::assign_days(w, c, scout_id, focus, brief, days))
}

#[tauri::command(async)]
pub fn scouting_tournaments(state: State<AppState>) -> Result<Vec<Tournament>, String> {
    with_career_read(&state, "scouting_tournaments", |w, c, _| Ok(view::tournaments(w, c)))
}

#[tauri::command(async)]
pub fn scouting_matches(state: State<AppState>) -> Result<Vec<MatchOption>, String> {
    with_career_read(&state, "scouting_matches", |w, c, _| Ok(view::matches(w, c)))
}

#[tauri::command(async)]
pub fn scouting_set_philosophy(state: State<AppState>, philosophy: Philosophy) -> Result<(), String> {
    with_career(&state, |_, c, _| network::set_philosophy(c, philosophy))
}

#[tauri::command(async)]
pub fn scouting_set_delegate(state: State<AppState>, on: bool) -> Result<(), String> {
    with_career(&state, |w, c, _| network::set_delegate(w, c, on))
}

#[tauri::command(async)]
pub fn scouting_buy_pack(state: State<AppState>, competition_id: Id) -> Result<String, String> {
    with_career(&state, |w, c, _| network::buy_pack(w, c, competition_id))
}

#[tauri::command(async)]
pub fn scouting_partner_add(state: State<AppState>, club_id: Id) -> Result<String, String> {
    with_career(&state, |w, c, _| network::add_partner(w, c, club_id))
}

#[tauri::command(async)]
pub fn scouting_partner_drop(state: State<AppState>, club_id: Id) -> Result<(), String> {
    with_career(&state, |w, c, _| network::drop_partner_world(w, c, club_id))
}

#[tauri::command(async)]
pub fn scouting_schools(state: State<AppState>, level: u8) -> Result<(), String> {
    with_career(&state, |_, c, _| network::set_schools(c, level))
}

#[tauri::command(async)]
pub fn scouting_watch(state: State<AppState>, player_id: Id, watcher: Watcher) -> Result<String, String> {
    with_career(&state, |w, c, _| work::watch(w, c, player_id, watcher))
}

#[tauri::command(async)]
pub fn scouting_trial(state: State<AppState>, player_id: Id) -> Result<String, String> {
    with_career(&state, |w, c, _| work::start_trial(w, c, player_id))
}

#[tauri::command(async)]
pub fn scouting_medical(state: State<AppState>, player_id: Id) -> Result<String, String> {
    with_career(&state, |w, c, _| work::medical(w, c, player_id))
}

#[tauri::command(async)]
pub fn scouting_references(state: State<AppState>, player_id: Id) -> Result<String, String> {
    with_career(&state, |w, c, _| work::ask_references(w, c, player_id))
}

#[tauri::command(async)]
pub fn scouting_second_look(state: State<AppState>, player_id: Id) -> Result<String, String> {
    with_career(&state, |w, c, _| work::second_look(w, c, player_id))
}

#[tauri::command(async)]
pub fn scouting_trust(state: State<AppState>, player_id: Id, scout_id: Id) -> Result<(), String> {
    with_career(&state, |_, c, _| opinion::trust(c, player_id, scout_id))
}

#[tauri::command(async)]
pub fn scouting_decoy_candidates(state: State<AppState>, player_id: Id) -> Result<Vec<intel::DecoyCandidate>, String> {
    with_career_read(&state, "scouting_decoy_candidates", |w, c, _| Ok(intel::decoy_candidates(w, c, player_id)))
}

#[tauri::command(async)]
pub fn scouting_decoy(state: State<AppState>, player_id: Id, decoy_id: Option<Id>) -> Result<String, String> {
    with_career(&state, |w, c, _| intel::decoy(w, c, player_id, decoy_id))
}
