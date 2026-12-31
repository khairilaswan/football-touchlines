//! Commands for where the player is, the day planner and meetings.

use fsw_core::career::agenda::{
    self, AgendaView, Booking, Candidate, DayStart, Destination, Held, Kind, Place, Preset, Report, Routine, Slot, Step, TimeOption, Topic, Word,
};
use fsw_core::career::view::{self, CareerHeader};
use fsw_core::career::Stop;
use fsw_core::date::Date;
use fsw_core::model::{Id, SquadRole};
use fsw_core::talk::Who;
use serde::Serialize;
use tauri::State;

use crate::{with_career, with_career_mut, with_career_read, AppState};

#[derive(Serialize)]
pub(crate) struct AgendaResult {
    pub(crate) message: String,
    pub(crate) view: AgendaView,
}

#[derive(Serialize)]
pub(crate) struct HeldResult {
    #[serde(flatten)]
    held: Held,
    view: AgendaView,
}

#[tauri::command(async)]
pub(crate) fn agenda_view(state: State<AppState>) -> Result<AgendaView, String> {
    with_career_mut(&state, "agenda_view", |w, c, _| Ok(agenda::view(w, c)))
}

/// Lightweight HUD agenda view (top bar, location pill, Continue split button).
/// Uses a shared read lock whenever the day's agenda is already initialized.
#[tauri::command(async)]
pub(crate) fn agenda_hud(state: State<AppState>) -> Result<AgendaView, String> {
    if let Some(view) = with_career_read(&state, "agenda_hud", |w, c, _| {
        Ok(agenda::hud_ready(c).then(|| agenda::view_hud_read(w, c)))
    })? {
        return Ok(view);
    }
    with_career_mut(&state, "agenda_hud", |w, c, _| Ok(agenda::view_hud(w, c)))
}

#[tauri::command(async)]
pub(crate) fn agenda_go(state: State<AppState>, place: Place) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let mut message = agenda::go(w, c, place)?;
        // Someone may be waiting with a problem about the place's facilities.
        if let Some(extra) = fsw_core::career::facilities::on_arrival(w, c, place) {
            message.push(' ');
            message.push_str(&extra);
        }
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_wait(state: State<AppState>, minutes: Option<u16>) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let message = agenda::wait(w, c, minutes)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_attend(state: State<AppState>) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let message = agenda::attend(w, c)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_word(state: State<AppState>, who: Who, word: Word) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let message = agenda::have_a_word(w, c, who, word)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_candidates(state: State<AppState>, kind: Kind) -> Result<Vec<Candidate>, String> {
    with_career(&state, |w, c, _| Ok(agenda::candidates(w, c, kind)))
}

#[tauri::command(async)]
pub(crate) fn agenda_suggest(state: State<AppState>, kind: Kind, urgent: bool) -> Result<Vec<(Date, Slot)>, String> {
    with_career(&state, |_, c, _| Ok(agenda::suggest(c, kind, urgent, 6)))
}

#[tauri::command(async)]
pub(crate) fn agenda_check(state: State<AppState>, kind: Kind, date: Date, slot: Slot, urgent: bool) -> Result<Option<String>, String> {
    with_career(&state, |_, c, _| Ok(agenda::check(c, date, slot, kind, urgent).err()))
}

#[derive(Serialize)]
pub(crate) struct Booked {
    message: String,
    view: AgendaView,
    id: u32,
}

#[tauri::command(async)]
pub(crate) fn agenda_book(state: State<AppState>, booking: Booking, team: Option<SquadRole>) -> Result<Booked, String> {
    with_career(&state, |w, c, _| {
        let id = match team {
            Some(team) => agenda::book_team_visit(w, c, booking, team)?,
            None => agenda::book(w, c, booking)?,
        };
        let e = c.agenda.entries.iter().find(|e| e.id == id).cloned().ok_or("not booked")?;
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let date = e.date;
        let day = format!("{} {} {}", DAYS[usize::from(date.weekday())], date.day, MONTHS[usize::from(date.month - 1)]);
        let time = if e.minute.is_some() { agenda::clock(e.start()) } else { e.slot.title().to_lowercase() };
        let message = format!("{} booked: {day}, {time}.", e.title());
        Ok(Booked { message, view: agenda::view(w, c), id })
    })
}

/// The start times for a booking on a day, each with why it is not free.
#[tauri::command(async)]
pub(crate) fn agenda_times(state: State<AppState>, kind: Kind, date: Date, urgent: bool) -> Result<Vec<TimeOption>, String> {
    with_career(&state, |_, c, _| Ok(agenda::times(c, date, kind, urgent)))
}

/// Who could join a meeting called now, where the player is.
#[tauri::command(async)]
pub(crate) fn agenda_candidates_here(state: State<AppState>, kind: Kind) -> Result<Vec<Candidate>, String> {
    with_career(&state, |w, c, _| Ok(agenda::candidates_here(w, c, kind)))
}

#[derive(Serialize)]
pub(crate) struct Opened {
    conv: u32,
    /// The conversation is a press conference, not a meeting.
    press: bool,
    view: AgendaView,
}

/// Opens a meeting as a conversation (it takes an hour).
#[tauri::command(async)]
pub(crate) fn agenda_open_meeting(state: State<AppState>, id: u32) -> Result<Opened, String> {
    with_career(&state, |w, c, _| {
        let conv = agenda::open_meeting(w, c, id)?;
        let press = c.talk.conversations.iter().any(|x| x.id == conv && matches!(x.kind, fsw_core::talk::chat::Kind::Press { .. }));
        Ok(Opened { conv, press, view: agenda::view(w, c) })
    })
}

/// The trip home from another town: "now", "later" or "stay".
#[tauri::command(async)]
pub(crate) fn agenda_trip_home(state: State<AppState>, choice: String) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let message = agenda::trip_home_choice(w, c, &choice)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_cancel(state: State<AppState>, id: u32) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let message = agenda::cancel(w, c, id)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_set_auto(state: State<AppState>, id: u32, auto: bool) -> Result<AgendaView, String> {
    with_career(&state, |w, c, _| {
        agenda::set_auto(c, id, auto)?;
        Ok(agenda::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_start_place(state: State<AppState>, place: Option<Place>) -> Result<AgendaView, String> {
    with_career(&state, |w, c, _| {
        agenda::set_start_place(c, place)?;
        Ok(agenda::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_set_day_start(state: State<AppState>, day_start: DayStart) -> Result<AgendaView, String> {
    with_career(&state, |w, c, _| {
        agenda::set_day_start(c, day_start)?;
        Ok(agenda::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_set_inbox_reminders(state: State<AppState>, on: bool) -> Result<AgendaView, String> {
    with_career(&state, |w, c, _| {
        agenda::set_inbox_reminders(c, on);
        Ok(agenda::view(w, c))
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_hold(state: State<AppState>, id: u32, topic: Topic) -> Result<HeldResult, String> {
    with_career(&state, |w, c, _| {
        let held = agenda::hold(w, c, id, topic)?;
        Ok(HeldResult { held, view: agenda::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_routine(state: State<AppState>, index: usize, routine: Routine) -> Result<AgendaView, String> {
    with_career(&state, |w, c, _| {
        agenda::set_routine(w, c, index, routine)?;
        Ok(agenda::view(w, c))
    })
}

/// Changes the routine of one kind (the routine screen).
#[tauri::command(async)]
pub(crate) fn agenda_routine_set(state: State<AppState>, routine: Routine) -> Result<AgendaView, String> {
    with_career(&state, |w, c, _| {
        agenda::set_routine_kind(w, c, routine)?;
        Ok(agenda::view(w, c))
    })
}

/// Sets every routine from a ready-made set.
#[tauri::command(async)]
pub(crate) fn agenda_preset(state: State<AppState>, preset: Preset) -> Result<AgendaView, String> {
    with_career(&state, |w, c, _| {
        agenda::apply_preset(w, c, preset)?;
        Ok(agenda::view(w, c))
    })
}

#[derive(Serialize)]
pub(crate) struct Reported {
    report: Report,
    view: AgendaView,
    header: CareerHeader,
}

/// Lets someone else hold a meeting today; returns their report.
#[tauri::command(async)]
pub(crate) fn agenda_hand_over(state: State<AppState>, id: u32) -> Result<Reported, String> {
    with_career(&state, |w, c, _| {
        let report = agenda::hand_over(w, c, id)?;
        Ok(Reported { report, view: agenda::view(w, c), header: view::header(w, c) })
    })
}

/// Skips a meeting (or walks out of one under way).
#[tauri::command(async)]
pub(crate) fn agenda_skip(state: State<AppState>, id: u32) -> Result<Reported, String> {
    with_career(&state, |w, c, _| {
        let report = agenda::skip(w, c, id)?;
        Ok(Reported { report, view: agenda::view(w, c), header: view::header(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_visit(state: State<AppState>, club: Id) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let message = agenda::visit_club(w, c, club)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

#[tauri::command(async)]
pub(crate) fn agenda_destinations(state: State<AppState>) -> Result<Vec<Destination>, String> {
    with_career(&state, |w, c, _| Ok(agenda::destinations(w, c)))
}

#[tauri::command(async)]
pub(crate) fn agenda_scout_matches(state: State<AppState>) -> Result<Vec<agenda::ScoutMatch>, String> {
    with_career(&state, |w, c, _| Ok(agenda::scout_matches(w, c)))
}

#[tauri::command(async)]
pub(crate) fn agenda_summon_candidates(state: State<AppState>) -> Result<Vec<Candidate>, String> {
    with_career(&state, |w, c, _| Ok(agenda::summon_candidates(w, c)))
}

#[tauri::command(async)]
pub(crate) fn agenda_summon(state: State<AppState>, who: Who, place: Option<Place>) -> Result<AgendaResult, String> {
    with_career(&state, |w, c, _| {
        let dest = place.unwrap_or_else(|| agenda::place(c));
        let message = fsw_core::talk::whereabouts::summon(w, c, who, dest)?;
        Ok(AgendaResult { message, view: agenda::view(w, c) })
    })
}

#[derive(Serialize)]
pub(crate) struct Stepped {
    step: Step,
    header: CareerHeader,
    agenda: AgendaView,
}

/// The Continue button: smart auto-flow (Option A) with explicit target modes (Option B).
#[tauri::command(async)]
pub(crate) fn agenda_next(
    app: tauri::AppHandle,
    state: State<AppState>,
    mode: Option<String>,
    pause_evening: Option<bool>,
    auto_flow: Option<bool>,
) -> Result<Stepped, String> {
    let target_mode = mode.unwrap_or_else(|| "smart".to_string());
    let pause_ev = pause_evening.unwrap_or(true);
    let auto_fl = auto_flow.unwrap_or(true);
    let out = with_career_mut(&state, "agenda_next", |w, c, pack| {
        let step = agenda::next_with_mode(w, c, pack, &target_mode, pause_ev, auto_fl);
        let header = view::header(w, c);
        let agenda = agenda::view_hud(w, c);
        Ok(Stepped { step, header, agenda })
    })?;
    if matches!(out.step, Step::Day { ref stop } if !matches!(stop, Stop::MatchDay { .. } | Stop::IntlMatchDay { .. })) {
        crate::saves::tick(&app, false)?;
    }
    Ok(out)
}

/// Fast-forwards directly to a selected diary date & minute, optionally letting staff cover intervening meetings.
#[tauri::command(async)]
pub(crate) fn agenda_fast_forward_to(
    app: tauri::AppHandle,
    state: State<AppState>,
    target_date: Date,
    target_minute: u16,
    delegate_intervening: bool,
) -> Result<Stepped, String> {
    let out = with_career_mut(&state, "agenda_fast_forward_to", |w, c, pack| {
        let step = agenda::fast_forward_to(w, c, pack, target_date, target_minute, delegate_intervening);
        let header = view::header(w, c);
        let agenda = agenda::view_hud(w, c);
        Ok(Stepped { step, header, agenda })
    })?;
    if matches!(out.step, Step::Day { ref stop } if !matches!(stop, Stop::MatchDay { .. } | Stop::IntlMatchDay { .. })) {
        crate::saves::tick(&app, false)?;
    }
    Ok(out)
}
