//! Tauri shell: holds the loaded world and career and exposes commands to the
//! React UI. All game logic lives in `fsw-core`.

mod academy;
mod agenda;
mod ai;
mod assistant;
mod board;
mod city;
mod comms;
mod confront;
mod devstudio;
mod diagnostics;
mod duties;
mod dynamics;
mod facilities;
mod inbox;
mod intro;
mod jobs;
mod kickfeed;
mod lab;
mod layout;
mod main_db;
mod office;
mod pages;
mod pds;
mod perf;
mod phone;
mod portraits;
mod recruit;
mod save_browser;
mod save_delete;
mod saved_matches;
mod saves;
mod scouting;
mod shortlist;
mod stadiums;
mod staffing;
mod statlab;
mod studio;
mod voice;
mod whistle;
mod workshop;

use std::path::PathBuf;
use std::sync::{Mutex, RwLock};

use fsw_core::career::market::{self, Answer, Offer, Search};
use fsw_core::career::{self, tactics_lab, view, Career, PlayedMatch, Seat, Stop};
use fsw_core::editor::{self, Table};
use fsw_core::model::{Id, World};
use fsw_core::summary::{self, ClubDetail, ClubRow, CompetitionRow, PlayerDetail, WorldSummary};
use fsw_core::tactics::Tactic;
use fsw_core::{db, Pack};
use serde::Serialize;
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

pub(crate) struct AppState {
    world: RwLock<Option<World>>,
    career: RwLock<Option<Career>>,
    /// Where the running career is saved.
    career_path: Mutex<Option<PathBuf>>,
    /// Where a world without a career is saved (the editor writes back here).
    world_path: Mutex<Option<PathBuf>>,
    /// Today's match while it is being played live.
    live: Mutex<Option<career::live::LiveSession>>,
    pack: Pack,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            world: RwLock::new(None),
            career: RwLock::new(None),
            career_path: Mutex::new(None),
            world_path: Mutex::new(None),
            live: Mutex::new(None),
            pack: Pack::standard(),
        }
    }
}

#[derive(Serialize)]
struct SaveInfo {
    name: String,
    path: String,
    saved_at: u64,
    /// "world" or "career".
    kind: String,
    /// For a career: its main save, named slots and autosaves.
    slots: Vec<saves::SlotInfo>,
}

#[derive(Serialize)]
struct Loaded {
    summary: WorldSummary,
    career: Option<view::CareerHeader>,
}

#[derive(Serialize)]
struct Advanced {
    stop: Stop,
    header: view::CareerHeader,
}

/// The app id of the build that used the Football Universe name (Dec 23).
/// Its data folder is brought across when this build's folder is empty.
const OLD_APP_ID: &str = "com.kamifc.footballuniverse";

fn data_dir(app: &tauri::AppHandle, sub: &str) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join(sub);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn saves_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    data_dir(app, "worlds")
}

fn caller_tag(loc: &std::panic::Location<'_>) -> String {
    let file = loc.file().rsplit(['/', '\\']).next().unwrap_or(loc.file());
    format!("{file}:{}", loc.line())
}

/// The text of a caught panic.
fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown error".into())
}

/// Opens a save and brings an older one up to date. Loading must not change
/// the game, so every pass here only fills what an older save lacks.
pub(crate) fn open_save(path: &std::path::Path, pack: &Pack) -> Result<(World, Option<Career>), String> {
    let (mut world, mut career) = db::load_career(path).map_err(|e| {
        diagnostics::log("error", &format!("could not load {}: {e}", path.display()));
        e.to_string()
    })?;
    // Older worlds: the two continental cups become the three European ones.
    career::euro::upgrade(&mut world);
    // Saves from before the other continents' club cups: played from the
    // next season on.
    career::continents::activate(&mut world);
    // Older worlds: populate U21 / Reserve squads for playable clubs if none exist yet.
    fsw_core::worldgen::backfill_reserves(&mut world, pack);
    // Careers saved before the commercial department existed get one now.
    if let Some(c) = career.as_mut().filter(|c| c.seat.at_club()) {
        career::commercial::setup(&world, c, pack);
    }
    // Older worlds: clubs fill specialist staff jobs by their stature.
    if let Some(c) = career.as_mut() {
        career::staffing::catch_up(&mut world, c, pack);
        // A full board and the owner's own name for older saves (the academy
        // is filled only when a career starts, never on load).
        career::kickoff::prepare_loaded(&mut world, c, pack);
        // Careers from before national teams played get them now.
        career::intl::setup(&mut world, c, pack);
        // One-time load warmers so the opening screen's queries can all run
        // concurrently under shared read locks without taking exclusive writes.
        career::agenda::ensure_today(&world, c);
        fsw_core::talk::phone::ensure_initialized(&world, c);
        if c.seat.at_club() && !c.sacked {
            career::facilities::ensure(&world, c);
        }
    }
    Ok((world, career))
}

/// A command panicked while holding the game: the world and career may be
/// half changed, so they are dropped and the save being played is opened
/// again. Returns the error shown to the player.
fn recover_after_panic(state: &State<AppState>, w: &mut Option<World>, c: &mut Option<Career>, cmd: &str, payload: Box<dyn std::any::Any + Send>) -> String {
    let what = panic_text(payload.as_ref());
    eprintln!("command {cmd} panicked: {what}");
    *w = None;
    *c = None;
    if let Ok(mut live) = state.live.lock() {
        *live = None;
    }
    let path = state.career_path.lock().ok().and_then(|p| p.clone());
    let reopened = path.as_deref().map(|p| open_save(p, &state.pack));
    match reopened {
        Some(Ok((world, career))) if career.is_some() => {
            *w = Some(world);
            *c = career;
            format!("Something went wrong ({cmd}: {what}). The game went back to your last save.")
        }
        Some(Err(e)) => format!("Something went wrong ({cmd}: {what}), and the last save could not be opened again ({e}). Load a save from the main menu."),
        _ => format!("Something went wrong ({cmd}: {what}). Load a save from the main menu."),
    }
}

/// Runs a read-only command with shared `RwLock` read locks on world and career,
/// allowing concurrent UI queries without blocking each other.
pub(crate) fn with_career_read<T>(
    state: &State<AppState>,
    cmd: &'static str,
    f: impl FnOnce(&World, &Career, &Pack) -> Result<T, String>,
) -> Result<T, String> {
    let t_lock = std::time::Instant::now();
    let w = state.world.read().map_err(|e| e.to_string())?;
    let c = state.career.read().map_err(|e| e.to_string())?;
    let wait = t_lock.elapsed();
    let t_exec = std::time::Instant::now();
    let res = match (w.as_ref(), c.as_ref()) {
        (Some(world), Some(career)) => match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(world, career, &state.pack))) {
            Ok(r) => r,
            Err(p) => Err(format!("Something went wrong ({cmd}: {}).", panic_text(p.as_ref()))),
        },
        _ => Err("No career is running".into()),
    };
    let hold = t_exec.elapsed();
    drop((w, c));
    perf::record("lock.career_read.wait", wait, None, Some(cmd.to_string()));
    perf::record("lock.career_read.hold", hold, Some(wait), Some(cmd.to_string()));
    perf::record_named(format!("cmd.{cmd}"), hold, Some(wait), None);
    res
}

/// Runs a mutating command with exclusive `RwLock` write locks on world and career.
pub(crate) fn with_career_mut<T>(
    state: &State<AppState>,
    cmd: &'static str,
    f: impl FnOnce(&mut World, &mut Career, &Pack) -> Result<T, String>,
) -> Result<T, String> {
    let _fg = jobs::foreground();
    let t_lock = std::time::Instant::now();
    let mut w = state.world.write().map_err(|e| e.to_string())?;
    let mut c = state.career.write().map_err(|e| e.to_string())?;
    let wait = t_lock.elapsed();
    let t_exec = std::time::Instant::now();
    let res = match (w.as_mut(), c.as_mut()) {
        (Some(world), Some(career)) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(world, career, &state.pack))),
        _ => Ok(Err("No career is running".into())),
    };
    let res = match res {
        Ok(r) => r,
        Err(p) => Err(recover_after_panic(state, &mut w, &mut c, cmd, p)),
    };
    let hold = t_exec.elapsed();
    drop((w, c));
    perf::record("lock.career_write.wait", wait, None, Some(cmd.to_string()));
    perf::record("lock.career_write.hold", hold, Some(wait), Some(cmd.to_string()));
    perf::record_named(format!("cmd.{cmd}"), hold, Some(wait), None);
    res
}

/// Runs `f` with the world and career locked together (exclusive write lock).
/// Automatically tags timings with caller `file:line` when a named helper is not used.
#[track_caller]
pub(crate) fn with_career<T>(state: &State<AppState>, f: impl FnOnce(&mut World, &mut Career, &Pack) -> Result<T, String>) -> Result<T, String> {
    let tag = caller_tag(std::panic::Location::caller());
    // The player is waiting on this: background idle work holds back.
    let _fg = jobs::foreground();
    let t_lock = std::time::Instant::now();
    let mut w = state.world.write().map_err(|e| e.to_string())?;
    let mut c = state.career.write().map_err(|e| e.to_string())?;
    let wait = t_lock.elapsed();
    let t_exec = std::time::Instant::now();
    let res = match (w.as_mut(), c.as_mut()) {
        (Some(world), Some(career)) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(world, career, &state.pack))),
        _ => Ok(Err("No career is running".into())),
    };
    let res = match res {
        Ok(r) => r,
        Err(p) => Err(recover_after_panic(state, &mut w, &mut c, &tag, p)),
    };
    let hold = t_exec.elapsed();
    drop((w, c));
    perf::record("lock.career_write.wait", wait, None, Some(tag.clone()));
    perf::record("lock.career_write.hold", hold, Some(wait), Some(tag.clone()));
    perf::record_named(format!("cmd.{tag}"), hold, Some(wait), None);
    res
}

/// Writes the slot being played (the Save button and Save and exit).
fn autosave(state: &State<AppState>) -> Result<(), String> {
    saves::save_current(state)
}

/// Runs a read-only world query with a shared `RwLock` read lock and explicit command name.
pub(crate) fn with_world_read<T>(state: &State<AppState>, cmd: &'static str, f: impl FnOnce(&World) -> T) -> Result<T, String> {
    let t_lock = std::time::Instant::now();
    let guard = state.world.read().map_err(|e| e.to_string())?;
    let wait = t_lock.elapsed();
    let t_exec = std::time::Instant::now();
    let res = match guard.as_ref() {
        Some(world) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(world))).map_err(|p| format!("Something went wrong: {}.", panic_text(p.as_ref()))),
        None => Err("No world is loaded".to_string()),
    };
    let hold = t_exec.elapsed();
    drop(guard);
    perf::record("lock.world_read.wait", wait, None, Some(cmd.to_string()));
    perf::record("lock.world_read.hold", hold, Some(wait), Some(cmd.to_string()));
    perf::record_named(format!("cmd.{cmd}"), hold, Some(wait), None);
    res
}

#[track_caller]
pub(crate) fn with_world<T>(state: &State<AppState>, f: impl FnOnce(&World) -> T) -> Result<T, String> {
    let tag = caller_tag(std::panic::Location::caller());
    let t_lock = std::time::Instant::now();
    let guard = state.world.read().map_err(|e| e.to_string())?;
    let wait = t_lock.elapsed();
    let t_exec = std::time::Instant::now();
    let res = match guard.as_ref() {
        Some(world) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(world))).map_err(|p| format!("Something went wrong: {}.", panic_text(p.as_ref()))),
        None => Err("No world is loaded".to_string()),
    };
    let hold = t_exec.elapsed();
    drop(guard);
    perf::record("lock.world_read.wait", wait, None, Some(tag.clone()));
    perf::record("lock.world_read.hold", hold, Some(wait), Some(tag.clone()));
    perf::record_named(format!("cmd.{tag}"), hold, Some(wait), None);
    res
}

/// Generate a new world from a seed (random when none is given) and save it.
#[tauri::command(async)]
fn generate_world(
    app: tauri::AppHandle,
    state: State<AppState>,
    studio_state: State<studio::StudioState>,
    portrait_state: State<portraits::PortraitState>,
    seed: Option<u64>,
) -> Result<WorldSummary, String> {
    studio_state.cancel_now();
    portrait_state.stop_now();
    let seed = seed.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1));
    let world = fsw_core::generate(&state.pack, seed);
    let path = saves_dir(&app)?.join(format!("world-{seed}.fsw"));
    db::save_world(&path, &world).map_err(|e| e.to_string())?;
    let out = summary::summarize(&world);
    *state.world.write().map_err(|e| e.to_string())? = Some(world);
    *state.world_path.lock().map_err(|e| e.to_string())? = Some(path);
    Ok(out)
}

#[tauri::command(async)]
fn list_saves(app: tauri::AppHandle) -> Result<Vec<SaveInfo>, String> {
    let mut saves = Vec::new();
    for kind in ["career", "world"] {
        let dir = data_dir(&app, if kind == "career" { "careers" } else { "worlds" })?;
        let mut found: Vec<SaveInfo> = std::fs::read_dir(dir)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "fsw"))
            .map(|p| SaveInfo {
                name: p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                path: p.display().to_string(),
                saved_at: std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
                kind: kind.into(),
                slots: if kind == "career" { saves::list(&p, None) } else { Vec::new() },
            })
            .collect();
        found.sort_by(|a, b| a.name.cmp(&b.name));
        saves.extend(found);
    }
    Ok(saves)
}

#[tauri::command(async)]
fn load_save(
    state: State<AppState>,
    save_state: State<saves::SaveState>,
    studio_state: State<studio::StudioState>,
    portrait_state: State<portraits::PortraitState>,
    path: String,
) -> Result<Loaded, String> {
    studio_state.cancel_now();
    portrait_state.stop_now();
    *save_state.last_auto.lock().map_err(|e| e.to_string())? = None;
    let path = PathBuf::from(path);
    let (world, career) = open_save(&path, &state.pack)?;
    let summary = summary::summarize(&world);
    let header = career.as_ref().map(|c| view::header(&world, c));
    *state.career_path.lock().map_err(|e| e.to_string())? = career.as_ref().map(|_| path.clone());
    *state.world_path.lock().map_err(|e| e.to_string())? = if career.is_none() { Some(path.clone()) } else { None };
    *state.live.lock().map_err(|e| e.to_string())? = None;
    *state.world.write().map_err(|e| e.to_string())? = Some(world);
    *state.career.write().map_err(|e| e.to_string())? = career;
    Ok(Loaded { summary, career: header })
}

/// Starts a career at a club in the loaded world and saves it.
#[tauri::command(async)]
fn new_career(
    app: tauri::AppHandle,
    state: State<AppState>,
    save_state: State<saves::SaveState>,
    club_id: Id,
    seat: Seat,
    profile: Option<career::profile::Profile>,
    active: Option<Vec<Id>>,
    match_detail: Option<career::speed::MatchDetailPreset>,
) -> Result<view::CareerHeader, String> {
    *save_state.last_auto.lock().map_err(|e| e.to_string())? = None;
    let mut w = state.world.write().map_err(|e| e.to_string())?;
    let world = w.as_mut().ok_or("No world is loaded")?;
    let mut fresh = world.clone();
    let mut career = career::new_career(&mut fresh, club_id, seat)?;
    // National teams, their coaches and player pools, from the first day.
    career::intl::setup(&mut fresh, &mut career, &state.pack);
    if let Some(p) = profile {
        p.validate(career.date)?;
        career.profile = p;
        career::profile::start(&fresh, &mut career);
    }
    if let Some(mut leagues) = active.filter(|l| !l.is_empty()) {
        // The player's own league is always simulated in full.
        if let Some(c) = fresh.club(club_id) {
            if !leagues.contains(&c.competition_id) {
                leagues.push(c.competition_id);
            }
        }
        leagues.sort_unstable();
        leagues.dedup();
        career.active_leagues = leagues;
    }
    if let Some(preset) = match_detail {
        career::speed::set_preset(&mut career, preset);
    }
    if career.seat.at_club() {
        career::commercial::setup(&fresh, &mut career, &state.pack);
    }
    career::staffing::catch_up(&mut fresh, &mut career, &state.pack);
    // The board, the academy, pre-season friendlies and (for owners) the player as owner.
    career::kickoff::prepare(&mut fresh, &mut career, &state.pack);
    career::agenda::ensure_today(&fresh, &mut career);
    fsw_core::talk::phone::ensure_initialized(&fresh, &mut career);
    if career.seat.at_club() && !career.sacked {
        career::facilities::ensure(&fresh, &mut career);
    }
    let club = fresh.club(club_id).map(|c| c.short_name.clone()).unwrap_or_default();
    let slug: String = club.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let path = data_dir(&app, "careers")?.join(format!("{slug}-{}-{stamp}.fsw", fresh.meta.seed));
    saves::write(&path, &fresh, &career, "Main save", false)?;
    let header = view::header(&fresh, &career);
    *world = fresh;
    *state.career.write().map_err(|e| e.to_string())? = Some(career);
    *state.career_path.lock().map_err(|e| e.to_string())? = Some(path);
    Ok(header)
}

/// Who can be played at a club (staff, players, agents, reporters).
#[tauri::command(async)]
fn seat_options(state: State<AppState>, club_id: Id) -> Result<career::roles::view::SeatOptions, String> {
    with_world_read(&state, "seat_options", |world| career::roles::view::seat_options(world, club_id))
}

#[tauri::command(async)]
fn role_view(state: State<AppState>) -> Result<career::roles::view::RoleView, String> {
    with_career_read(&state, "role_view", |w, c, _| Ok(career::roles::view::role_view(w, c)))
}

#[derive(serde::Serialize)]
struct RoleResult {
    message: String,
    view: career::roles::view::RoleView,
}

#[tauri::command(async)]
fn role_action(state: State<AppState>, action: career::roles::view::RoleAction) -> Result<RoleResult, String> {
    with_career_mut(&state, "role_action", |w, c, _| {
        let message = career::roles::view::act(w, c, action)?;
        Ok(RoleResult { message, view: career::roles::view::role_view(w, c) })
    })
}

#[tauri::command(async)]
fn career_header(state: State<AppState>) -> Result<view::CareerHeader, String> {
    with_career_read(&state, "career_header", |w, c, _| Ok(view::header(w, c)))
}

/// Moves on to the next match day (or the end of the season).
#[tauri::command(async)]
fn advance(app: tauri::AppHandle, state: State<AppState>) -> Result<Advanced, String> {
    let out = with_career_mut(&state, "advance", |w, c, pack| {
        let stop = career::advance(w, c, pack);
        Ok(Advanced { stop, header: view::header(w, c) })
    })?;
    if !matches!(out.stop, Stop::MatchDay { .. } | Stop::IntlMatchDay { .. }) {
        saves::tick(&app, false)?;
    }
    Ok(out)
}

/// Plays today's match: `watch` keeps a replay for the 2D viewer.
#[tauri::command(async)]
fn play_match(app: tauri::AppHandle, state: State<AppState>, watch: bool) -> Result<PlayedMatch, String> {
    let played = with_career_mut(&state, "play_match", |w, c, pack| career::play_match(w, c, pack, watch))?;
    saves::tick(&app, false)?;
    Ok(played)
}

/// Plays today's match of the national team the player coaches: `watch`
/// keeps a replay for the 2D viewer.
#[tauri::command(async)]
fn play_intl_match(app: tauri::AppHandle, state: State<AppState>, watch: bool) -> Result<PlayedMatch, String> {
    let played = with_career_mut(&state, "play_intl_match", |w, c, _| career::intl::job::play_match(w, c, watch))?;
    saves::tick(&app, false)?;
    Ok(played)
}

/// Kicks off today's match live; the UI then steps it with `match_step`.
#[tauri::command(async)]
fn match_start(state: State<AppState>) -> Result<career::live::LiveStart, String> {
    let (session, start) = with_career_mut(&state, "match_start", |w, c, _| {
        career::pds::settle(w, c);
        career::duties::matchday::before_kickoff(w, c);
        career::live::start(w, c)
    })?;
    *state.live.lock().map_err(|e| e.to_string())? = Some(session);
    Ok(start)
}

#[tauri::command(async)]
fn match_step(state: State<AppState>, seconds: f32) -> Result<fsw_core::matchsim::engine::LiveChunk, String> {
    let mut live = state.live.lock().map_err(|e| e.to_string())?;
    let session = live.as_mut().ok_or("no match is being played")?;
    Ok(session.advance(seconds.clamp(0.0, 3600.0)))
}

#[derive(Serialize)]
struct CommandReply {
    line: String,
    snapshot: fsw_core::matchsim::engine::LiveSnapshot,
}

#[tauri::command(async)]
fn match_command(state: State<AppState>, command: fsw_core::matchsim::engine::MatchCommand) -> Result<CommandReply, String> {
    let mut live = state.live.lock().map_err(|e| e.to_string())?;
    let session = live.as_mut().ok_or("no match is being played")?;
    let (line, snapshot) = session.command(command)?;
    Ok(CommandReply { line, snapshot })
}

/// Plays out the rest of the live match, applies all of today's results and
/// moves to tomorrow.
#[tauri::command(async)]
fn match_finish(app: tauri::AppHandle, state: State<AppState>) -> Result<PlayedMatch, String> {
    let session = state.live.lock().map_err(|e| e.to_string())?.take().ok_or("no match is being played")?;
    let played = with_career(&state, |w, c, pack| {
        if session.fixture_id(c)
            != c.season
                .fixtures
                .iter()
                .find(|f| f.date == c.date && f.result.is_none() && (f.home == c.club_id || f.away == c.club_id))
                .map(|f| f.id)
                .unwrap_or(0)
        {
            return Err("the match no longer matches today's fixture".into());
        }
        Ok(career::live::finish(w, c, pack, session))
    })?;
    saves::tick(&app, false)?;
    Ok(played)
}

#[tauri::command(async)]
fn tactics_catalogue() -> fsw_core::tactics::Catalogue {
    fsw_core::tactics::catalogue()
}

#[tauri::command(async)]
fn league_stats(state: State<AppState>, competition_id: Id) -> Result<Option<view::LeagueStats>, String> {
    with_career_read(&state, "league_stats", |w, c, _| Ok(view::league_stats(w, c, competition_id)))
}

#[tauri::command(async)]
fn player_profile(state: State<AppState>, player_id: Id) -> Result<Option<view::PlayerProfile>, String> {
    with_career_read(&state, "player_profile", |w, c, _| Ok(view::player_profile(w, c, player_id)))
}

#[tauri::command(async)]
fn last_match(state: State<AppState>) -> Result<Option<PlayedMatch>, String> {
    with_career_read(&state, "last_match", |_, c, _| Ok(view::last_match(c).cloned()))
}

#[tauri::command(async)]
fn squad(state: State<AppState>, club_id: Option<Id>, team: Option<String>) -> Result<Vec<view::SquadRow>, String> {
    with_career_read(&state, "squad", |w, c, _| Ok(view::squad_for(w, c, club_id.unwrap_or(c.club_id), team.as_deref())))
}

#[tauri::command(async)]
fn tactic_view(state: State<AppState>, team: Option<String>) -> Result<view::TacticView, String> {
    with_career_read(&state, "tactic_view", |w, c, _| Ok(view::tactic_for(w, c, team.as_deref())))
}

#[tauri::command(async)]
fn set_tactic(state: State<AppState>, tactic: Tactic, team: Option<String>) -> Result<view::TacticView, String> {
    with_career(&state, |w, c, _| {
        career::set_tactic_for(c, team.as_deref(), tactic)?;
        Ok(view::tactic_for(w, c, team.as_deref()))
    })
}

/// Saves, loads or deletes a named tactic (`action` is save, load or delete).
#[tauri::command(async)]
fn saved_tactic(state: State<AppState>, action: String, name: String, team: Option<String>) -> Result<view::TacticView, String> {
    with_career(&state, |w, c, _| {
        match action.as_str() {
            "save" => career::save_tactic_for(c, team.as_deref(), &name)?,
            "load" => career::load_tactic_for(c, team.as_deref(), &name)?,
            "delete" => career::delete_tactic(c, &name)?,
            _ => return Err("unknown action".into()),
        }
        Ok(view::tactic_for(w, c, team.as_deref()))
    })
}

/// A saved tactic, for switching to it during a match.
#[tauri::command(async)]
fn saved_tactic_get(state: State<AppState>, name: String) -> Result<Tactic, String> {
    with_career(&state, |_, c, _| {
        c.clubs
            .get(&c.club_id)
            .and_then(|cs| cs.saved_tactics.iter().find(|t| t.name == name))
            .map(|t| t.tactic.clone())
            .ok_or_else(|| "no tactic of that name".to_string())
    })
}

#[tauri::command(async)]
fn tactics_lab_view(state: State<AppState>) -> Result<tactics_lab::LabView, String> {
    with_career_read(&state, "tactics_lab_view", |w, c, _| Ok(tactics_lab::view(w, c)))
}

#[tauri::command(async)]
fn opposition_report(state: State<AppState>, club_id: Id) -> Result<Option<tactics_lab::OppositionReport>, String> {
    with_career_read(&state, "opposition_report", |w, c, _| Ok(tactics_lab::opposition_report(w, c, club_id)))
}

/// The assistant sets the opposition instructions before each match.
#[tauri::command(async)]
fn delegate_opposition(state: State<AppState>, on: bool) -> Result<tactics_lab::LabView, String> {
    with_career(&state, |w, c, _| {
        if c.tactics_lab.club_id != Some(c.club_id) {
            c.tactics_lab = tactics_lab::TacticsLab { club_id: Some(c.club_id), ..Default::default() };
        }
        c.tactics_lab.delegate_opposition = on;
        Ok(tactics_lab::view(w, c))
    })
}

#[tauri::command(async)]
fn tactic_test(state: State<AppState>, runs: u32) -> Result<tactics_lab::TestReport, String> {
    with_career(&state, |w, c, _| tactics_lab::test_tactic(w, c, runs))
}

#[derive(Serialize)]
struct SetPieceAdvice {
    set_pieces: fsw_core::tactics::SetPieces,
    takers: fsw_core::tactics::SetPieceTakers,
    notes: Vec<String>,
}

#[tauri::command(async)]
fn set_piece_advice(state: State<AppState>) -> Result<SetPieceAdvice, String> {
    with_career(&state, |w, c, _| {
        let (set_pieces, takers, notes) = tactics_lab::set_piece_advice(w, c);
        Ok(SetPieceAdvice { set_pieces, takers, notes })
    })
}

#[tauri::command(async)]
fn tactic_export(state: State<AppState>, name: String, team: Option<String>) -> Result<String, String> {
    with_career(&state, |_, c, _| tactics_lab::export_tactic_for(c, team.as_deref(), &name))
}

#[tauri::command(async)]
fn tactic_import(state: State<AppState>, text: String, team: Option<String>) -> Result<view::TacticView, String> {
    with_career(&state, |w, c, _| {
        tactics_lab::import_tactic_for(c, team.as_deref(), &text)?;
        Ok(view::tactic_for(w, c, team.as_deref()))
    })
}

#[tauri::command(async)]
fn youth_team_config(state: State<AppState>, team: String) -> Result<fsw_core::career::extra::develop::YouthTeamConfig, String> {
    with_career(&state, |_, c, _| Ok(fsw_core::career::extra::develop::team_config(c, &team)))
}

#[tauri::command(async)]
fn promise_role(state: State<AppState>, player_id: Id, role: fsw_core::tactics::Role) -> Result<String, String> {
    with_career(&state, |w, c, _| tactics_lab::promise_role(w, c, player_id, role))
}

#[tauri::command(async)]
fn match_analysis(state: State<AppState>) -> Result<tactics_lab::AnalysisView, String> {
    let live = state.live.lock().map_err(|e| e.to_string())?;
    Ok(live.as_ref().ok_or("no match is being played")?.analysis())
}

#[tauri::command(async)]
fn training_view(state: State<AppState>, team: Option<String>, max_days: Option<i64>) -> Result<fsw_core::career::training::TrainingView, String> {
    with_career_read(&state, "training_view", |w, c, _| Ok(fsw_core::career::training::view_for_window(w, c, team.as_deref(), max_days)))
}

#[derive(Serialize)]
struct PortalBootstrap {
    inbox_view: fsw_core::career::inbox::InboxView,
    news_feed: fsw_core::career::news::NewsFeed,
    fixtures: Vec<view::FixtureRow>,
    table: Option<view::TableView>,
    finances: view::FinanceView,
    training: fsw_core::career::training::TrainingView,
    opp_report: Option<tactics_lab::OppositionReport>,
}

#[derive(Serialize)]
struct CareerBootstrap {
    header: view::CareerHeader,
    agenda: Option<career::agenda::AgendaView>,
    phone_badge: fsw_core::talk::phone::PhoneBadge,
    own_player_ids: Vec<Id>,
    talks: Vec<ai::TalkSummary>,
    portal: Option<PortalBootstrap>,
}

/// One-shot read-only snapshot for the opening career screen so frame 1 renders
/// fully populated under a single shared read lock and squad index pass.
#[tauri::command(async)]
fn career_bootstrap(state: State<AppState>) -> Result<CareerBootstrap, String> {
    with_career_read(&state, "career_bootstrap", |w, c, _| {
        Ok(fsw_core::model::squad_index::with(w, || {
            let header = view::header(w, c);
            let agenda = (!header.out_of_work
                && !header.retired_spectator
                && header.seat.person.is_none()
                && career::agenda::hud_ready(c))
            .then(|| career::agenda::view_hud_read(w, c));
            let phone_badge = fsw_core::talk::phone::badge(c);
            let own_player_ids = if c.seat.at_club() { w.squad(c.club_id).map(|p| p.id).collect() } else { Vec::new() };
            let talks = ai::talk_summaries(c);
            let portal = (c.seat.at_club() && !header.out_of_work && !header.retired_spectator).then(|| {
                let opp_id = header.next_fixture.as_ref().map(|f| if f.home_id == header.club_id { f.away_id } else { f.home_id });
                PortalBootstrap {
                    inbox_view: career::inbox::view(w, c),
                    news_feed: career::news::feed(w, c),
                    fixtures: view::club_fixtures(w, c, c.club_id),
                    table: view::table(w, c, header.competition_id),
                    finances: view::finances(w, c),
                    training: career::training::view_for_window(w, c, None, Some(14)),
                    opp_report: opp_id.and_then(|id| tactics_lab::opposition_report(w, c, id)),
                }
            });
            CareerBootstrap { header, agenda, phone_badge, own_player_ids, talks, portal }
        }))
    })
}

#[tauri::command(async)]
fn training_change(state: State<AppState>, change: fsw_core::career::training::Change, team: Option<String>) -> Result<fsw_core::career::training::TrainingView, String> {
    with_career_mut(&state, "training_change", |w, c, _| {
        fsw_core::career::training::apply_for(w, c, team.as_deref(), change)?;
        Ok(fsw_core::career::training::view_for(w, c, team.as_deref()))
    })
}

#[tauri::command(async)]
fn league_table(state: State<AppState>, competition_id: Id) -> Result<Option<view::TableView>, String> {
    with_career_read(&state, "league_table", |w, c, _| Ok(view::table(w, c, competition_id)))
}

#[tauri::command(async)]
fn competition_fixtures(state: State<AppState>, competition_id: Id) -> Result<Vec<view::FixtureRow>, String> {
    with_career_read(&state, "competition_fixtures", |w, c, _| Ok(view::competition_fixtures(w, c, competition_id)))
}

#[tauri::command(async)]
fn club_fixtures(state: State<AppState>, club_id: Option<Id>) -> Result<Vec<view::FixtureRow>, String> {
    with_career_read(&state, "club_fixtures", |w, c, _| Ok(view::club_fixtures(w, c, club_id.unwrap_or(c.club_id))))
}

#[tauri::command(async)]
fn cups(state: State<AppState>, nation: Option<String>) -> Result<Vec<view::CupView>, String> {
    // Only the nation on screen gets its rounds and fixtures.
    with_career_read(&state, "cups", |w, c, _| Ok(view::cups_for(w, c, nation.as_deref())))
}

#[tauri::command(async)]
fn finances(state: State<AppState>) -> Result<view::FinanceView, String> {
    with_career_read(&state, "finances", |w, c, _| Ok(view::finances(w, c)))
}

#[tauri::command(async)]
fn set_ticket_price(state: State<AppState>, price: i64) -> Result<view::FinanceView, String> {
    with_career(&state, |w, c, _| {
        career::set_ticket_price(c, price)?;
        Ok(view::finances(w, c))
    })
}

#[tauri::command(async)]
fn set_wage_budget(state: State<AppState>, weekly: i64) -> Result<view::FinanceView, String> {
    with_career(&state, |w, c, _| {
        career::set_wage_budget(w, c, weekly)?;
        Ok(view::finances(w, c))
    })
}

#[tauri::command(async)]
fn invest(state: State<AppState>, amount: i64) -> Result<view::FinanceView, String> {
    with_career(&state, |w, c, _| {
        career::invest(w, c, amount)?;
        Ok(view::finances(w, c))
    })
}

#[tauri::command(async)]
fn hire_manager(state: State<AppState>, staff_id: Id) -> Result<view::FinanceView, String> {
    with_career(&state, |w, c, _| {
        career::hire_manager(w, c, staff_id)?;
        Ok(view::finances(w, c))
    })
}

#[tauri::command(async)]
fn inbox(state: State<AppState>) -> Result<Vec<career::Message>, String> {
    with_career_read(&state, "inbox", |_, c, _| Ok(view::inbox(c)))
}

#[tauri::command(async)]
fn mark_read(state: State<AppState>, id: Option<u32>) -> Result<(), String> {
    with_career_mut(&state, "mark_read", |_, c, _| {
        career::mark_read(c, id);
        Ok(())
    })
}

#[tauri::command(async)]
fn history(state: State<AppState>) -> Result<Vec<view::HistoryView>, String> {
    with_career_read(&state, "history", |w, c, _| Ok(view::history(w, c)))
}

#[tauri::command(async)]
fn save_career(state: State<AppState>) -> Result<(), String> {
    autosave(&state)
}

#[tauri::command(async)]
fn close_career(
    state: State<AppState>,
    studio_state: State<studio::StudioState>,
    portrait_state: State<portraits::PortraitState>,
    save: Option<bool>,
) -> Result<(), String> {
    studio_state.cancel_now();
    portrait_state.stop_now();
    // The frontend asks not to save a finished career (its last save stays).
    if save.unwrap_or(true) {
        autosave(&state)?;
    }
    *state.live.lock().map_err(|e| e.to_string())? = None;
    *state.world.write().map_err(|e| e.to_string())? = None;
    *state.career.write().map_err(|e| e.to_string())? = None;
    *state.career_path.lock().map_err(|e| e.to_string())? = None;
    Ok(())
}

#[tauri::command(async)]
fn world_summary(state: State<AppState>) -> Result<WorldSummary, String> {
    with_world_read(&state, "world_summary", summary::summarize)
}

#[tauri::command(async)]
fn competitions(state: State<AppState>) -> Result<Vec<CompetitionRow>, String> {
    with_world_read(&state, "competitions", summary::competition_rows)
}

#[tauri::command(async)]
fn league_clubs(state: State<AppState>, competition_id: Id) -> Result<Vec<ClubRow>, String> {
    with_world_read(&state, "league_clubs", |w| summary::club_rows(w, competition_id))
}

#[tauri::command(async)]
fn club_detail(state: State<AppState>, club_id: Id) -> Result<ClubDetail, String> {
    with_world_read(&state, "club_detail", |w| summary::club_detail(w, club_id))?.ok_or_else(|| "Club not found".into())
}

#[tauri::command(async)]
fn player_detail(state: State<AppState>, player_id: Id) -> Result<PlayerDetail, String> {
    with_world_read(&state, "player_detail", |w| summary::player_detail(w, player_id))?.ok_or_else(|| "Player not found".into())
}

// ------------------------------------------------------------ transfers

#[tauri::command(async)]
fn market_view(state: State<AppState>) -> Result<market::MarketView, String> {
    with_career_read(&state, "market_view", |w, c, _| Ok(market::view(w, c)))
}

#[tauri::command(async)]
fn market_search(state: State<AppState>, search: Search) -> Result<Vec<market::MarketPlayer>, String> {
    with_career_read(&state, "market_search", |w, c, _| Ok(market::search(w, c, &search)))
}

#[tauri::command(async)]
fn prospect(state: State<AppState>, player_id: Id) -> Result<market::Prospect, String> {
    with_career_read(&state, "prospect", |w, c, _| market::prospect(w, c, player_id))
}

#[tauri::command(async)]
fn make_offer(state: State<AppState>, player_id: Id, loan: bool, offer: Offer) -> Result<market::MarketView, String> {
    with_career(&state, |w, c, _| {
        market::make_offer(w, c, player_id, loan, offer)?;
        Ok(market::view(w, c))
    })
}

#[tauri::command(async)]
fn revise_offer(state: State<AppState>, deal_id: u32, offer: Offer) -> Result<market::MarketView, String> {
    with_career(&state, |w, c, _| {
        market::revise_offer(w, c, deal_id, offer)?;
        Ok(market::view(w, c))
    })
}

#[tauri::command(async)]
fn accept_counter(state: State<AppState>, deal_id: u32) -> Result<market::MarketView, String> {
    with_career(&state, |w, c, _| {
        market::accept_counter(w, c, deal_id)?;
        Ok(market::view(w, c))
    })
}

#[tauri::command(async)]
fn confirm_loan(state: State<AppState>, deal_id: u32) -> Result<market::MarketView, String> {
    with_career(&state, |w, c, _| {
        market::confirm_loan(w, c, deal_id)?;
        Ok(market::view(w, c))
    })
}

#[tauri::command(async)]
fn withdraw_deal(state: State<AppState>, deal_id: u32) -> Result<market::MarketView, String> {
    with_career(&state, |w, c, _| {
        market::withdraw(c, deal_id)?;
        Ok(market::view(w, c))
    })
}

#[tauri::command(async)]
fn answer_bid(state: State<AppState>, deal_id: u32, answer: Answer, fee: Option<i64>) -> Result<market::MarketView, String> {
    with_career(&state, |w, c, _| {
        market::answer_bid(w, c, deal_id, answer, fee)?;
        Ok(market::view(w, c))
    })
}

#[tauri::command(async)]
fn set_listing(state: State<AppState>, player_id: Id, transfer: bool, loan: bool) -> Result<(), String> {
    with_career(&state, |w, c, _| market::set_listing(w, c, player_id, transfer, loan))
}

#[tauri::command(async)]
fn release_player(state: State<AppState>, player_id: Id) -> Result<i64, String> {
    with_career(&state, |w, c, _| market::release(w, c, player_id))
}

#[tauri::command(async)]
fn exercise_option(state: State<AppState>, player_id: Id) -> Result<(), String> {
    with_career(&state, |w, c, _| market::exercise_option(w, c, player_id))
}

#[tauri::command(async)]
fn scout_player(state: State<AppState>, player_id: Id) -> Result<String, String> {
    with_career(&state, |w, c, _| market::scout(w, c, player_id).map(|d| d.to_string()))
}

#[tauri::command(async)]
fn toggle_shortlist(state: State<AppState>, player_id: Id) -> Result<(), String> {
    with_career(&state, |w, c, _| market::toggle_shortlist(w, c, player_id).map(|_| ()))
}

#[tauri::command(async)]
fn set_player_squad(state: State<AppState>, player_id: Id, team: String) -> Result<String, String> {
    let target = match team.as_str() {
        "senior" => fsw_core::model::SquadRole::Senior,
        "reserve" => fsw_core::model::SquadRole::Reserve,
        "youth" => fsw_core::model::SquadRole::Youth,
        _ => return Err(format!("unknown squad team: {team}")),
    };
    with_career(&state, |w, c, _| fsw_core::career::academy::move_player_squad(w, c, player_id, target))
}

#[tauri::command(async)]
fn player_interest_markers(state: State<AppState>) -> Result<view::PlayerInterestMarkers, String> {
    with_career_read(&state, "player_interest_markers", |w, c, _| Ok(view::player_interest_markers(w, c)))
}

#[tauri::command(async)]
fn processing_calendar_view(state: State<AppState>) -> Result<view::ProcessingCalendarView, String> {
    with_career_read(&state, "processing_calendar_view", |w, c, _| Ok(view::processing_calendar(w, c)))
}

#[tauri::command(async)]
fn set_transfer_budget(state: State<AppState>, amount: i64) -> Result<view::FinanceView, String> {
    with_career_mut(&state, "set_transfer_budget", |w, c, _| {
        market::set_transfer_budget(w, c, amount)?;
        Ok(view::finances(w, c))
    })
}

// --------------------------------------------------------------- editor

/// Runs an editor change on the loaded world; in a career it marks the save.
fn edit<T>(state: &State<AppState>, f: impl FnOnce(&mut World, &Pack, bool) -> Result<T, String>) -> Result<T, String> {
    let mut w = state.world.write().map_err(|e| e.to_string())?;
    let mut c = state.career.write().map_err(|e| e.to_string())?;
    let world = w.as_mut().ok_or("No world is loaded")?;
    let in_career = c.is_some();
    let out = f(world, &state.pack, in_career)?;
    if let Some(career) = c.as_mut() {
        career.editor_used = true;
        for p in &world.players {
            career.players.entry(p.id).or_default();
        }
    }
    Ok(out)
}

#[derive(Serialize)]
struct EditorInfo {
    tables: Vec<(Table, usize)>,
    edited: bool,
    in_career: bool,
    problems: Vec<String>,
}

#[tauri::command(async)]
fn editor_info(state: State<AppState>) -> Result<EditorInfo, String> {
    // In a manager seat the player is the club's manager, so that club has no staff manager on purpose.
    let (in_career, managed) = {
        let career = state.career.read().map_err(|e| e.to_string())?;
        (career.is_some(), career.as_ref().filter(|c| c.seat.manager).map(|c| c.club_id))
    };
    with_world_read(&state, "editor_info", |w| {
        let skip = managed.and_then(|id| w.club(id)).map(|c| format!("{} has no manager", c.name));
        let problems = editor::check(w, &state.pack).into_iter().filter(|p| Some(p) != skip.as_ref()).collect();
        EditorInfo { tables: editor::table_counts(w), edited: w.meta.edited, in_career, problems }
    })
}

#[tauri::command(async)]
fn editor_columns(state: State<AppState>, table: Table) -> Result<Vec<String>, String> {
    with_world(&state, |w| editor::columns(w, table))
}

#[tauri::command(async)]
fn editor_grid(
    state: State<AppState>,
    table: Table,
    columns: Vec<String>,
    filter: Option<String>,
    offset: usize,
    limit: usize,
    sort_by: Option<String>,
    sort_desc: Option<bool>,
) -> Result<editor::Grid, String> {
    with_world(&state, |w| editor::grid_sorted(w, table, &columns, filter.as_deref(), offset, limit, sort_by.as_deref(), sort_desc.unwrap_or(false)))
}

#[tauri::command(async)]
fn editor_add(state: State<AppState>, table: Table) -> Result<Id, String> {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    edit(&state, |w, pack, in_career| {
        if in_career && matches!(table, Table::Clubs | Table::Competitions) {
            return Err("Clubs and competitions cannot be added during a career; edit the world before starting one.".into());
        }
        editor::add_record(w, pack, table, seed)
    })
}

#[tauri::command(async)]
fn editor_duplicate(state: State<AppState>, table: Table, id: Id) -> Result<Id, String> {
    edit(&state, |w, _, in_career| {
        if in_career && matches!(table, Table::Clubs | Table::Competitions) {
            return Err("Clubs and competitions cannot be duplicated during a career; edit the world before starting one.".into());
        }
        editor::duplicate_record(w, table, id)
    })
}

#[tauri::command(async)]
fn editor_record(state: State<AppState>, table: Table, id: Id) -> Result<serde_json::Value, String> {
    with_world(&state, |w| editor::record(w, table, id))?.ok_or_else(|| "Record not found".into())
}

#[tauri::command(async)]
fn editor_update(state: State<AppState>, table: Table, id: Id, changes: Vec<(String, serde_json::Value)>) -> Result<editor::EditResult, String> {
    edit(&state, |w, pack, in_career| {
        if in_career && table == Table::Clubs && changes.iter().any(|(k, _)| k == "competition_id" || k == "tier") {
            return Err("Clubs cannot change league during a career; edit the world before starting one.".into());
        }
        editor::update(w, pack, table, id, &changes)
    })
}

/// The kits of any club and who tries them on, for the kit editor.
#[tauri::command(async)]
fn editor_kits(state: State<AppState>, club: Id) -> Result<fsw_core::career::kit_design::KitRoom, String> {
    let world = state.world.read().map_err(|e| e.to_string())?;
    let career = state.career.read().map_err(|e| e.to_string())?;
    let world = world.as_ref().ok_or("No world is loaded")?;
    fsw_core::career::kit_design::room(world, career.as_ref(), club).ok_or_else(|| "Record not found".into())
}

#[tauri::command(async)]
fn editor_kits_save(app: tauri::AppHandle, state: State<AppState>, club: Id, kits: fsw_core::career::kit_design::KitSet) -> Result<String, String> {
    use tauri::Emitter;
    let message = edit(&state, |w, _, _| editor::save_kits(w, club, kits))?;
    let _ = app.emit("studio-changed", ());
    Ok(message)
}

/// Somebody of the world, for the appearance editor.
#[tauri::command(async)]
fn editor_look(state: State<AppState>, table: Table, id: Id) -> Result<editor::LookRoom, String> {
    let world = state.world.read().map_err(|e| e.to_string())?;
    let career = state.career.read().map_err(|e| e.to_string())?;
    let world = world.as_ref().ok_or("No world is loaded")?;
    editor::look_room(world, career.as_ref(), table, id).ok_or_else(|| "Record not found".into())
}

#[tauri::command(async)]
fn editor_look_save(state: State<AppState>, table: Table, id: Id, look: fsw_core::model::Appearance) -> Result<String, String> {
    edit(&state, |w, _, _| editor::save_look(w, table, id, look))
}

#[tauri::command(async)]
fn editor_generate(state: State<AppState>, action: String, id: Id) -> Result<String, String> {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    edit(&state, |w, pack, in_career| match action.as_str() {
        "player_like" => editor::player_like(w, pack, id, seed).map(|n| format!("Added player {n}.")),
        "regenerate_squad" => editor::regenerate_squad(w, pack, id, seed).map(|r| format!("Replaced {} players with a new squad.", r.len())),
        "quick_setup_club" => editor::quick_setup_club(w, pack, id, seed),
        "delete_player" => editor::delete_player(w, id).map(|_| "Player deleted.".into()),
        "fill_league" | "delete_club" if in_career => Err("Leagues cannot change during a career; edit the world before starting one.".into()),
        "fill_league" => editor::fill_league(w, pack, id, seed).map(|a| format!("Added {} clubs.", a.len())),
        "delete_club" => editor::delete_club(w, id).map(|_| "Club deleted; its players are free agents.".into()),
        other => Err(format!("unknown action {other}")),
    })
}

/// Writes the edited world (and career) back to its save file.
#[tauri::command(async)]
fn editor_save(state: State<AppState>) -> Result<(), String> {
    if state.career.read().map_err(|e| e.to_string())?.is_some() {
        return autosave(&state);
    }
    let path = state.world_path.lock().map_err(|e| e.to_string())?.clone().ok_or("This world has no save file")?;
    with_world_read(&state, "editor_save", |w| db::save_world(&path, w).map_err(|e| e.to_string()))?
}

/// Exports the world as a JSON pack, or one table as CSV. Returns the path,
/// or None when the person cancels the dialog.
#[tauri::command(async)]
fn export_pack(app: tauri::AppHandle, state: State<AppState>, table: Option<Table>) -> Result<Option<String>, String> {
    let (text, name) = with_world_read(&state, "export_pack", |w| match table {
        None => editor::export_json(w, &format!("{} world {}", w.meta.country, w.meta.seed)).map(|t| (t, format!("fsw-world-{}.json", w.meta.seed))),
        Some(t) => Ok((editor::export_csv(w, t), format!("fsw-{}-{}.csv", t.key(), w.meta.seed))),
    })??;
    let ext = if table.is_none() { "json" } else { "csv" };
    let Some(path) = app.dialog().file().set_file_name(&name).add_filter(ext.to_uppercase(), &[ext]).blocking_save_file() else { return Ok(None) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

#[derive(Serialize)]
struct PackImport {
    summary: WorldSummary,
    warnings: Vec<String>,
}

/// Imports a JSON world pack as a new world save and loads it.
#[tauri::command(async)]
fn import_pack(app: tauri::AppHandle, state: State<AppState>) -> Result<Option<PackImport>, String> {
    if state.career.read().map_err(|e| e.to_string())?.is_some() {
        return Err("Close the career before importing a world".into());
    }
    let Some(file) = app.dialog().file().add_filter("World pack", &["json", "rar"]).blocking_pick_file() else { return Ok(None) };
    let file = file.into_path().map_err(|e| e.to_string())?;
    let text = if file.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("rar")) {
        main_db::extract_json_from_rar(&file)?
    } else {
        std::fs::read_to_string(&file).map_err(|e| e.to_string())?
    };
    let (mut world, warnings) = editor::import_json(&text, &state.pack)?;
    // A pack always carries the same seed: every new game from it gets a
    // fresh one, so careers do not replay the same luck.
    world.meta.seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "imported".into());
    let slug: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let path = saves_dir(&app)?.join(format!("pack-{slug}.fsw"));
    db::save_world(&path, &world).map_err(|e| e.to_string())?;
    let summary = summary::summarize(&world);
    *state.world.write().map_err(|e| e.to_string())? = Some(world);
    *state.world_path.lock().map_err(|e| e.to_string())? = Some(path);
    Ok(Some(PackImport { summary, warnings }))
}

/// Merges a JSON world pack into the loaded world (outside a career).
#[tauri::command(async)]
fn merge_pack(app: tauri::AppHandle, state: State<AppState>, mode: fsw_core::model::MergeMode) -> Result<Option<editor::MergeReport>, String> {
    if state.career.read().map_err(|e| e.to_string())?.is_some() {
        return Err("Close the career before merging a world pack".into());
    }
    let Some(file) = app.dialog().file().add_filter("World pack", &["json"]).blocking_pick_file() else { return Ok(None) };
    let file = file.into_path().map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    edit(&state, |w, pack, _| editor::merge_json(w, &text, mode, pack)).map(Some)
}

/// Every problem in the loaded world, errors first.
#[tauri::command(async)]
fn editor_report(state: State<AppState>) -> Result<Vec<editor::Issue>, String> {
    with_world(&state, |w| editor::validation_report(w, &state.pack))
}

/// Applies a CSV of one table to the loaded world.
#[tauri::command(async)]
fn import_csv(app: tauri::AppHandle, state: State<AppState>, table: Table) -> Result<Option<editor::CsvImport>, String> {
    let Some(file) = app.dialog().file().add_filter("CSV", &["csv"]).blocking_pick_file() else { return Ok(None) };
    let file = file.into_path().map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    edit(&state, |w, pack, in_career| {
        // League moves would break a running season's fixtures.
        let frozen: &[&str] = if in_career && table == Table::Clubs { &["competition_id", "tier"] } else { &[] };
        editor::import_csv(w, pack, table, &text, frozen)
    })
    .map(Some)
}

#[tauri::command(async)]
fn deadline_day_view(state: State<AppState>, hour: u8) -> Result<fsw_core::career::market::DeadlineDayView, String> {
    with_career(&state, |w, c, _| Ok(fsw_core::career::market::deadline_day_view(w, c, hour, vec![])))
}

#[tauri::command(async)]
fn deadline_day_step(state: State<AppState>, hour: u8) -> Result<fsw_core::career::market::DeadlineDayView, String> {
    with_career(&state, |w, c, _| Ok(fsw_core::career::market::deadline_day_step(w, c, hour)))
}

#[tauri::command(async)]
fn dynamics_add_mentoring(state: State<AppState>, mentor_id: Id, mentee_ids: Vec<Id>) -> Result<String, String> {
    with_career(&state, |w, c, _| fsw_core::career::dynamics::add_mentoring(w, c, mentor_id, mentee_ids))
}

#[tauri::command(async)]
fn dynamics_remove_mentoring(state: State<AppState>, group_id: u32) -> Result<String, String> {
    with_career(&state, |_, c, _| fsw_core::career::dynamics::remove_mentoring(c, group_id))
}

#[tauri::command(async)]
fn dynamics_set_mentoring_delegate(state: State<AppState>, delegate: bool) -> Result<String, String> {
    with_career(&state, |w, c, _| fsw_core::career::duties::set_mentoring_delegate(w, c, delegate))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .manage(studio::StudioState::default())
        .invoke_handler(tauri::generate_handler![
            kickfeed::ai_prewrite,
            voice::voice_settings,
            voice::voice_config,
            voice::voice_save,
            voice::voice_install,
            voice::voice_remove,
            voice::voice_restart,
            voice::voice_clear_cache,
            voice::voice_turn,
            voice::voice_line,
            voice::voice_say,
            voice::voice_clip,
            voice::voice_listen,
            voice::voice_people,
            jobs::jobs_status,
            generate_world,
            main_db::load_main_database,
            seat_options,
            role_view,
            role_action,
            list_saves,
            load_save,
            save_browser::preview_save,
            save_browser::delete_save,
            world_summary,
            competitions,
            league_clubs,
            club_detail,
            player_detail,
            new_career,
            intro::intro_leagues,
            intro::intro_clubs,
            intro::my_profile,
            intro::my_look_save,
            intro::career_resign,
            intro::career_retire,
            intro::career_start_new_manager,
            career_header,
            advance,
            play_match,
            play_intl_match,
            match_start,
            match_step,
            match_command,
            match_finish,
            tactics_catalogue,
            league_stats,
            player_profile,
            last_match,
            squad,
            tactic_view,
            set_tactic,
            tactics_lab_view,
            opposition_report,
            delegate_opposition,
            tactic_test,
            set_piece_advice,
            tactic_export,
            tactic_import,
            youth_team_config,
            promise_role,
            match_analysis,
            saved_tactic,
            saved_tactic_get,
            training_view,
            training_change,
            league_table,
            competition_fixtures,
            club_fixtures,
            cups,
            finances,
            set_ticket_price,
            set_wage_budget,
            invest,
            hire_manager,
            inbox,
            mark_read,
            inbox::inbox_view,
            inbox::inbox_change,
            saves::save_slots,
            saves::save_to_slot,
            saves::delete_slot,
            saves::set_save_settings,
            history,
            save_career,
            close_career,
            market_view,
            market_search,
            prospect,
            make_offer,
            revise_offer,
            accept_counter,
            confirm_loan,
            withdraw_deal,
            answer_bid,
            set_listing,
            release_player,
            exercise_option,
            scout_player,
            toggle_shortlist,
            set_transfer_budget,
            editor_info,
            editor_columns,
            editor_grid,
            editor_add,
            editor_duplicate,
            editor_record,
            editor_update,
            editor_kits,
            editor_kits_save,
            editor_look,
            editor_look_save,
            editor_generate,
            editor_save,
            editor_report,
            merge_pack,
            export_pack,
            import_pack,
            import_csv,
            assistant::assistant_say,
            assistant::assistant_briefing,
            assistant::assistant_do,
            assistant::assistant_prefs,
            assistant::assistant_set_prefs,
            assistant::assistant_log,
            assistant::assistant_set_log,
            office::commercial_view,
            office::commercial_action,
            office::companies_view,
            office::company_action,
            office::kits_view,
            office::kits_save,
            office::news_feed,
            office::news_read,
            office::calendar,
            office::add_reminder,
            office::remove_reminder,
            board::board_view,
            board::board_action,
            duties::duties_view,
            duties::duties_change,
            duties::duties_plan,
            duties::duties_promises,
            statlab::statlab_view,
            statlab::statlab_query,
            statlab::statlab_impact,
            statlab::statlab_save,
            statlab::statlab_unsave,
            statlab::analytics_section,
            statlab::page_visuals,
            statlab::player_analysis,
            statlab::player_radar_compare,
            statlab::competition_analysis,
            statlab::analytics_ask,
            statlab::analytics_dashboard,
            statlab::analytics_pin,
            statlab::analytics_unpin,
            statlab::analytics_move_pin,
            statlab::analytics_add_alert,
            statlab::analytics_remove_alert,
            statlab::match_film_view,
            staffing::staff_view,
            staffing::staff_profile,
            staffing::staff_renew,
            staffing::staff_change_role,
            staffing::staff_auto_renew,
            dynamics::dynamics_view,
            pds::pds_overview,
            pds::pds_player,
            pds::pds_matchday,
            pds::pds_action,
            pds::pds_club_states,
            pds::pds_report,
            pds::pds_set_off,
            pds::pds_catalogue,
            academy::academy_view,
            academy::academy_change,
            facilities::facilities_view,
            facilities::facilities_change,
            facilities::club_info,
            facilities::facilities_request_statue,
            facilities::facilities_request_satellite,
            facilities::training_ground,
            facilities::canteen_view,
            facilities::press_board,
            facilities::training_practice,
            facilities::training_visit_hours,
            pages::page_list,
            pages::page_view,
            pages::match_forecast,
            pages::match_details,
            pages::intl_match_details,
            pages::page_act,
            pages::competition_detail,
            pages::holiday_step,
            agenda::agenda_view,
            agenda::agenda_hud,
            agenda::agenda_go,
            agenda::agenda_wait,
            agenda::agenda_attend,
            set_player_squad,
            player_interest_markers,
            processing_calendar_view,
            agenda::agenda_word,
            agenda::agenda_candidates,
            agenda::agenda_suggest,
            agenda::agenda_check,
            agenda::agenda_book,
            agenda::agenda_times,
            agenda::agenda_candidates_here,
            agenda::agenda_open_meeting,
            agenda::agenda_trip_home,
            agenda::agenda_cancel,
            agenda::agenda_set_auto,
            agenda::agenda_start_place,
            agenda::agenda_set_day_start,
            agenda::agenda_set_inbox_reminders,
            agenda::agenda_hold,
            agenda::agenda_routine,
            agenda::agenda_routine_set,
            agenda::agenda_preset,
            agenda::agenda_hand_over,
            agenda::agenda_skip,
            agenda::agenda_visit,
            agenda::agenda_destinations,
            agenda::agenda_scout_matches,
            agenda::agenda_summon_candidates,
            agenda::agenda_summon,
            agenda::agenda_next,
            agenda::agenda_fast_forward_to,
            city::city_view,
            city::city_dining,
            city::city_towns,
            city::city_travel,
            city::city_run,
            city::city_contacts,
            city::city_form,
            city::city_ask,
            city::city_answer,
            city::home_view,
            city::home_decorate,
            city::office_view,
            city::office_decorate,
            ai::ai_settings,
            ai::ai_match_stage,
            ai::ai_resources,
            ai::ai_save,
            ai::ai_set_key,
            ai::ai_clear_key,
            ai::ai_install,
            ai::ai_start,
            ai::ai_stop,
            ai::ai_test,
            ai::ai_detect,
            ai::talk_start,
            ai::talk_say,
            ai::language_course_start,
            ai::match_people,
            ai::match_word,
            ai::match_talk,
            ai::match_talk_guest,
            whistle::match_whistle,
            whistle::match_whistle_offers,
            confront::match_confront_view,
            confront::match_confront,
            ai::talk_guests,
            ai::talk_feelings,
            ai::talk_tone,
            ai::bench_view,
            ai::bench_talk,
            ai::match_colour,
            ai::talk_action,
            ai::talk_apply_tactic,
            comms::comms_view,
            comms::comms_preview,
            comms::comms_send,
            comms::request_decline,
            comms::mention_search,
            comms::talk_names,
            comms::entity_card,
            comms::person_card,
            comms::negotiation_open,
            comms::negotiation_get,
            comms::negotiation_draft,
            comms::negotiation_send,
            comms::negotiation_sign,
            comms::negotiation_withdraw,
            ai::talk_finish,
            ai::talk_walk_out,
            ai::meeting_raise,
            ai::meeting_focus,
            ai::press_call_on,
            ai::press_guests,
            ai::press_sit,
            ai::press_guest_speak,
            ai::talk_start_mediation,
            ai::talk_set_confidential,
            ai::talk_bring_in,
            ai::talk_quick_word_presets,
            ai::talk_quick_word,
            ai::talk_micro_encounters,
            ai::talk_start_micro,
            ai::canteen_join,
            ai::talk_list,
            ai::talk_get,
            ai::knowledge_people,
            ai::knowledge,
            ai::squad_moods,
            studio::studio_open,
            studio::studio_job,
            devstudio::tuning_catalogue,
            devstudio::tuning_set,
            devstudio::tuning_reset,
            devstudio::tuning_presets,
            devstudio::tuning_preset_save,
            devstudio::tuning_preset_load,
            devstudio::tuning_preset_delete,
            devstudio::tuning_preset_json,
            devstudio::tuning_preset_export,
            devstudio::tuning_preset_import,
            devstudio::tuning_preset_import_json,
            devstudio::tuning_compare,
            devstudio::tuning_bench,
            devstudio::tuning_bench_vs,
            lab::lab_catalogue,
            lab::lab_open,
            lab::lab_view,
            lab::lab_close,
            lab::lab_clubs,
            lab::lab_players,
            lab::lab_pick_club,
            lab::lab_custom,
            lab::lab_synthetic,
            lab::lab_copy_player,
            lab::lab_set_side,
            lab::lab_edit,
            lab::lab_bulk,
            lab::lab_tweak,
            lab::lab_swap,
            lab::lab_update,
            lab::lab_live_start,
            lab::lab_live_step,
            lab::lab_live_command,
            lab::lab_live_finish,
            lab::lab_run_start,
            lab::lab_run_poll,
            lab::lab_run_stop,
            lab::lab_run_change,
            lab::lab_run_report,
            lab::lab_run_export,
            lab::lab_run_spec,
            lab::lab_replay,
            lab::lab_settings_list,
            lab::lab_settings_save,
            lab::lab_settings_load,
            lab::lab_settings_delete,
            lab::lab_settings_export,
            lab::lab_settings_import,
            lab::lab_apply_preview,
            lab::lab_apply,
            lab::lab_undo_list,
            lab::lab_undo,
            layout::layout_load_state,
            layout::layout_save_active,
            layout::layout_clear_career_override,
            layout::layout_reset_global,
            layout::layout_presets_list,
            layout::layout_preset_save,
            layout::layout_preset_get,
            layout::layout_preset_delete,
            layout::layout_preset_export,
            layout::layout_preset_import,
            layout::layout_preset_import_json,
            workshop::tactics_plus,
            workshop::workshop_list,
            workshop::workshop_save,
            workshop::workshop_delete,
            kickfeed::kickfeed_feed,
            kickfeed::kickfeed_post,
            kickfeed::kickfeed_profile,
            kickfeed::kickfeed_like,
            kickfeed::kickfeed_like_comment,
            kickfeed::kickfeed_comment,
            kickfeed::kickfeed_publish,
            kickfeed::kickfeed_quote,
            kickfeed::kickfeed_vote,
            kickfeed::kickfeed_manage_post,
            kickfeed::kickfeed_approve,
            kickfeed::kickfeed_delete,
            kickfeed::kickfeed_ask,
            kickfeed::kickfeed_settings,
            kickfeed::kickfeed_read_notes,
            kickfeed::kickfeed_words,
            kickfeed::kickfeed_queue,
            kickfeed::kickfeed_photo,
            kickfeed::kickfeed_upload,
            kickfeed::kickfeed_draw,
            kickfeed::kickfeed_likeness,
            kickfeed::kickfeed_follow,
            kickfeed::kickfeed_suggestions,
            studio::studio_cancel,
            studio::studio_prefs,
            studio::studio_improve,
            studio::studio_image,
            studio::studio_art,
            studio::studio_logo,
            studio::studio_generate,
            studio::studio_edit,
            studio::studio_upload,
            studio::studio_choose,
            studio::studio_delete,
            studio::studio_delete_many,
            studio::studio_update,
            studio::studio_export,
            portraits::image_settings,
            portraits::image_save,
            portraits::image_unload,
            portraits::image_test,
            portraits::image_set_key,
            portraits::image_clear_key,
            portraits::image_install,
            portraits::image_fast_install,
            portraits::image_delete,
            studio::browse::studio_search,
            studio::browse::studio_filters,
            studio::browse::studio_kinds,
            studio::browse::studio_bulk_plan,
            studio::browse::studio_bulk,
            studio::browse::studio_quick_batch,
            studio::browse::studio_storage_info,
            studio::browse::studio_prune_drafts,
            studio::browse::studio_bulk_import,
            pages::competitions_hub,
            pages::free_will_pulse,
            pages::job_security_view,
            pages::youth_comps_hub,
            portraits::portrait_get,
            portraits::portraits_status,
            portraits::portraits_stop,
            portraits::portraits_start,
            recruit::club_page,
            recruit::recruit_view,
            recruit::recruit_search,
            recruit::recruit_search_page,
            saved_matches::saved_match_state,
            saved_matches::saved_match_save,
            saved_matches::saved_matches,
            saved_matches::saved_match_open,
            saved_matches::saved_match_rename,
            saved_matches::saved_match_delete,
            recruit::recruit_nationalities,
            recruit::scout_report,
            recruit::reports_seen,
            recruit::scout_assign,
            recruit::scout_cancel,
            recruit::staff_search,
            recruit::my_staff,
            recruit::hire_staff,
            recruit::release_staff,
            recruit::toggle_staff_shortlist,
            scouting::scouting_overview,
            scouting::scouting_scouts,
            scouting::scouting_reports,
            scouting::scouting_reports_seen,
            scouting::scouting_shortlist,
            scouting::scouting_report,
            scouting::scouting_clips,
            scouting::scouting_focuses,
            scouting::scouting_focus_save,
            scouting::scouting_focus_toggle,
            scouting::scouting_focus_delete,
            scouting::scouting_focus_seen,
            scouting::scouting_meeting,
            scouting::scouting_decide,
            scouting::scouting_unignore,
            scouting::scouting_intel,
            scouting::scouting_intel_answer,
            scouting::scouting_radar,
            scouting::scouting_similar,
            scouting::scouting_compare,
            scouting::scouting_assign,
            scouting::scouting_tournaments,
            scouting::scouting_matches,
            scouting::scouting_set_philosophy,
            scouting::scouting_set_delegate,
            scouting::scouting_buy_pack,
            scouting::scouting_partner_add,
            scouting::scouting_partner_drop,
            scouting::scouting_schools,
            scouting::scouting_watch,
            scouting::scouting_trial,
            scouting::scouting_medical,
            scouting::scouting_references,
            scouting::scouting_second_look,
            scouting::scouting_trust,
            scouting::scouting_decoy_candidates,
            scouting::scouting_decoy,
            ai::talk_suggest_replies,
            deadline_day_view,
            deadline_day_step,
            dynamics_add_mentoring,
            dynamics_remove_mentoring,
            dynamics_set_mentoring_delegate,
            career_bootstrap,
            phone::phone_badge,
            phone::phone_view,
            phone::phone_open_dm,
            phone::phone_send_kickchat,
            phone::phone_mark_read,
            phone::phone_mark_calls_read,
            phone::phone_set_silent,
            phone::phone_place_call,
            phone::phone_answer_incoming,
            phone::phone_decline_incoming,
            phone::phone_create_group,
            phone::phone_respond_group_invite,
            phone::phone_search_targets,
            phone::phone_ask_contact,
            phone::phone_save_contact_card,
            phone::phone_book_meeting,
            phone::phone_check_contact,
            perf::perf_snapshot,
            perf::perf_reset,
            diagnostics::diagnostics_report,
            diagnostics::diagnostics_folder,
            diagnostics::diagnostics_open_folder,
            diagnostics::diagnostics_log,
            stadiums::resolve_stadium_asset,
            stadiums::list_stadium_packs,
            shortlist::shortlist_view,
            shortlist::shortlist_create_list,
            shortlist::shortlist_rename_list,
            shortlist::shortlist_delete_list,
            shortlist::shortlist_update_entry,
            shortlist::shortlist_bulk_remove,
            shortlist::shortlist_bulk_list,
            shortlist::shortlist_bulk_priority,
            shortlist::shortlist_bulk_scout
        ])
        .register_uri_scheme_protocol("studio", |ctx, req| studio::handle_protocol(ctx.app_handle(), req.uri().path()))
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            // Bring the data folder (saves, settings, models) of the other app id
            // across when this one is empty, so a change of id loses nothing.
            let moved = diagnostics::adopt_old_data_dir(&dir, OLD_APP_ID);
            std::fs::create_dir_all(&dir)?;
            diagnostics::init(&dir, &app.package_info().version.to_string());
            if let Some(note) = moved {
                diagnostics::log("info", &note);
            }
            app.manage(ai::AiState::new(dir.clone()));
            let bg_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                bg_handle.state::<ai::AiState>().background_init().await;
            });
            app.manage(voice::VoiceState::new(dir.clone()));
            app.manage(portraits::PortraitState::new(dir));
            let save_state = saves::SaveState::default();
            *save_state.settings.lock().expect("fresh lock") = saves::load_settings(app.handle());
            app.manage(save_state);
            app.manage(devstudio::TuningState::default());
            app.manage(lab::LabState::default());
            devstudio::init(app.handle());
            app.manage(layout::LayoutState::default());
            layout::init(app.handle());
            voice::init(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Football Simworld")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // Stop any active image studio or portrait queue runs immediately.
                app.state::<studio::StudioState>().cancel_now();
                let portraits = app.state::<portraits::PortraitState>();
                tauri::async_runtime::block_on(portraits.shutdown());
                // Autosaves still on the background worker finish first;
                // then closing the window keeps the progress in an autosave.
                jobs::flush();
                let _ = saves::tick(app, true);
                // Stop the local AI engine with the app.
                let ai = app.state::<ai::AiState>();
                tauri::async_runtime::block_on(ai.shutdown());
                let voices = app.state::<voice::VoiceState>();
                tauri::async_runtime::block_on(voices.shutdown());
            }
        });
}
