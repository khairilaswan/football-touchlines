//! Match lab commands (Developer Studio): set up two sides, watch a match
//! at any speed, run series, A/B tests, sweeps and impact reports, replay
//! any match by its seed, keep settings files and take results into the
//! main game.
//!
//! The lab works on its own copy of the world (the open game's, a save's
//! or a newly generated one), so nothing it does reaches the game until a
//! "Use in main game" action, each previewed and undoable.
//!
//! Files, under the app data folder:
//! - `lab/settings/<name>.fswlab`: saved lab settings.
//! - `lab/undo.json`: what each "Use in main game" changed, for undo.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use fsw_core::career::Career;
use fsw_core::db;
use fsw_core::lab::live::{Frames, LabMatch, Segment, Step};
use fsw_core::lab::run::{self, Carry, Control, Group, Job, Layout, Poll, Seeds, Sim, Stop};
use fsw_core::lab::side::{self, AttrScope, Change, Extras, PlayerScope, SideView, Tweak};
use fsw_core::lab::watch::{Mark, Rules};
use fsw_core::lab::{self, apply, file, metrics, report, Pool, Setup, SideSetup};
use fsw_core::matchsim::engine::MatchCommand;
use fsw_core::matchsim::{MatchEvent, Replay};
use fsw_core::model::{Attributes, Id, Position, World};
use fsw_core::tuning::{self, Preset, TuningSet};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use super::devstudio::TuningState;
use super::AppState;

#[derive(Default)]
pub struct LabState {
    lab: Mutex<Option<Lab>>,
    live: Mutex<Option<Watch>>,
    run: Mutex<Option<RunHandle>>,
    dir: Mutex<Option<PathBuf>>,
}

struct Lab {
    world: Arc<World>,
    career: Option<Arc<Career>>,
    source: SourceInfo,
    extras: Extras,
    setup: Setup,
    rules: Rules,
}

#[derive(Debug, Clone, Serialize)]
struct SourceInfo {
    /// "career", "world" or "generated".
    kind: String,
    label: String,
    /// The save the game is playing from (players and tactics apply there).
    target: Option<String>,
}

struct Watch {
    m: LabMatch,
    seed: u64,
}

struct RunHandle {
    ctrl: Arc<Control>,
    spec: RunSpec,
}

impl LabState {
    fn dir(&self, app: &AppHandle) -> Result<PathBuf, String> {
        let mut d = self.dir.lock().map_err(|e| e.to_string())?;
        if d.is_none() {
            let base = app.path().app_data_dir().map_err(|e| e.to_string())?.join("lab");
            std::fs::create_dir_all(base.join("settings")).map_err(|e| e.to_string())?;
            *d = Some(base);
        }
        Ok(d.clone().expect("set above"))
    }

    fn settings_dir(&self, app: &AppHandle) -> Result<PathBuf, String> {
        let d = self.dir(app)?.join("settings");
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        Ok(d)
    }

    fn with<T>(&self, f: impl FnOnce(&mut Lab) -> Result<T, String>) -> Result<T, String> {
        let mut g = self.lab.lock().map_err(|e| e.to_string())?;
        let lab = g.as_mut().ok_or("Open the Match lab first.")?;
        f(lab)
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn today() -> String {
    // Days since 1970 to a calendar date (UTC), without a date crate.
    let days = (now() / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).saturating_sub(1).max(1)
}

// ------------------------------------------------------------ views

#[derive(Serialize)]
pub struct LabView {
    source: SourceInfo,
    setup: Setup,
    rules: Rules,
    /// Home and away as built (None when a side cannot be built).
    sides: Vec<Option<SideView>>,
    problems: Vec<String>,
    /// Numbers where the lab differs from the game.
    differs_from_game: usize,
    watching: bool,
    running: bool,
    /// Home club's real ground name and presentation metadata (looks, bowl, 3D pack, brands).
    #[serde(skip_serializing_if = "Option::is_none")]
    stadium: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    visuals: Option<fsw_core::career::MatchVisuals>,
}

fn lab_match_visuals(lab: &Lab, extra_ids: &[Id]) -> (Option<String>, Option<fsw_core::career::MatchVisuals>) {
    let mut ids: Vec<Id> = extra_ids.to_vec();
    for s in [&lab.setup.home, &lab.setup.away] {
        ids.extend(s.lineup.iter().flatten().copied());
        ids.extend(s.bench.iter().copied());
        if let Some(c) = s.club_id() {
            ids.extend(lab.world.squad(c).map(|p| p.id));
        }
    }
    ids.sort_unstable();
    ids.dedup();
    let (stadium, visuals) = fsw_core::career::lab_visuals(
        &lab.world,
        lab.career.as_deref(),
        lab.setup.home.club_id(),
        lab.setup.away.club_id(),
        &ids,
    );
    (stadium, Some(visuals))
}

fn opponent_name(lab: &Lab, t: usize) -> String {
    let s = lab.setup.side(t);
    if !s.name.is_empty() {
        return s.name.clone();
    }
    s.club_id().and_then(|c| lab.world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| if t == 0 { "Home".into() } else { "Away".into() })
}

fn view(lab: &Lab, state: &LabState) -> LabView {
    let pool = Pool { world: &lab.world, extras: &lab.extras.players };
    let squads = [pool.squad(&lab.setup.home), pool.squad(&lab.setup.away)];
    let mut problems = Vec::new();
    let mut sides = Vec::new();
    for t in 0..2 {
        let name = opponent_name(lab, 1 - t);
        match side::build(&pool, lab.career.as_deref(), lab.setup.side(t), t == 1, Some((name.as_str(), squads[1 - t].as_slice()))) {
            Ok(b) => sides.push(Some(b.view)),
            Err(e) => {
                problems.push(format!("{}: {e}", if t == 0 { "Home" } else { "Away" }));
                sides.push(None);
            }
        }
    }
    let (stadium, visuals) = lab_match_visuals(lab, &[]);
    LabView {
        source: lab.source.clone(),
        setup: lab.setup.clone(),
        rules: lab.rules.clone(),
        sides,
        problems,
        differs_from_game: apply::preview_numbers(&lab.setup.knobs).len(),
        watching: state.live.lock().map(|l| l.is_some()).unwrap_or(false),
        running: state.run.lock().map(|r| r.as_ref().is_some_and(|h| !h.ctrl.finished())).unwrap_or(false),
        stadium,
        visuals,
    }
}

fn segment_of(lab: &Lab, setup: &Setup, id: u32, label: &str) -> Result<Segment, String> {
    let pool = Pool { world: &lab.world, extras: &lab.extras.players };
    lab::segment(&pool, lab.career.as_deref(), setup, &lab.rules, id, label).map(|(s, _)| s)
}

/// The metric, rule, switch and attribute catalogues for the UI.
#[derive(Serialize)]
pub struct Catalogue {
    metrics: &'static [metrics::MetricDef],
    rules: &'static [lab::watch::RuleDef],
    switches: &'static [lab::Switch],
    ceilings: Vec<side::Ceiling>,
    attributes: Vec<(&'static str, &'static str)>,
    formations: Vec<&'static str>,
    format: u32,
    max_matches: u32,
    threads: usize,
}

#[tauri::command]
pub fn lab_catalogue() -> Catalogue {
    Catalogue {
        metrics: metrics::CATALOGUE,
        rules: lab::watch::RULES,
        switches: lab::SWITCHES,
        ceilings: side::ceilings(),
        attributes: Attributes::NAMES.iter().map(|n| (*n, side::group_of(n))).collect(),
        formations: fsw_core::tactics::FORMATIONS.to_vec(),
        format: lab::FORMAT,
        max_matches: run::MAX_MATCHES,
        threads: threads(),
    }
}

// ------------------------------------------------------------ opening

fn default_sides(world: &World, career: Option<&Career>) -> Result<(SideSetup, SideSetup), String> {
    let strength = |c: Id| -> u32 {
        let mut a: Vec<u8> = world.squad(c).map(|p| p.ability).collect();
        a.sort_unstable_by(|x, y| y.cmp(x));
        a.iter().take(11).map(|v| u32::from(*v)).sum()
    };
    let home = match career {
        Some(c) if world.club(c.club_id).is_some() => c.club_id,
        _ => world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| strength(c.id)).or(world.clubs.first()).ok_or("The world has no clubs.")?.id,
    };
    let league = world.club(home).map(|c| c.competition_id);
    let away = world
        .clubs
        .iter()
        .filter(|c| c.id != home && Some(c.competition_id) == league)
        .max_by_key(|c| strength(c.id))
        .or_else(|| world.clubs.iter().find(|c| c.id != home))
        .ok_or("The world needs two clubs.")?
        .id;
    Ok((side::club_side(world, career, home)?, side::club_side(world, career, away)?))
}

/// Opens the lab on a copy of the open game ("game"), a newly generated
/// world ("new", with a seed) or a save file ("file", read only).
#[tauri::command(async)]
pub fn lab_open(
    app: AppHandle,
    state: State<LabState>,
    game: State<AppState>,
    source: String,
    seed: Option<u64>,
    path: Option<String>,
) -> Result<LabView, String> {
    stop_everything(&state);
    let (world, career, info) = match source.as_str() {
        "game" => {
            let w = game.world.read().map_err(|e| e.to_string())?;
            let c = game.career.read().map_err(|e| e.to_string())?;
            let world = w.as_ref().ok_or("No game is open. Open a save or start a lab world instead.")?.clone();
            match c.as_ref() {
                Some(career) => {
                    let club = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();
                    let target = game.career_path.lock().map_err(|e| e.to_string())?.as_ref().map(|p| p.display().to_string());
                    (world, Some(career.clone()), SourceInfo { kind: "career".into(), label: format!("Your career: {club}, {}", career.date), target })
                }
                None => {
                    let target = game.world_path.lock().map_err(|e| e.to_string())?.as_ref().map(|p| p.display().to_string());
                    let label = format!("Open database: {} ({})", world.meta.country, world.meta.seed);
                    (world, None, SourceInfo { kind: "world".into(), label, target })
                }
            }
        }
        "file" => {
            let p = PathBuf::from(path.ok_or("Choose a save file.")?);
            let (world, career) = match db::load_career(&p) {
                Ok((w, c)) => (w, c),
                Err(_) => (db::load_world(&p).map_err(|e| format!("That save could not be read: {e}"))?, None),
            };
            let label = format!("Save file (read only): {}", p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
            (world, career, SourceInfo { kind: "generated".into(), label, target: None })
        }
        _ => {
            let seed = seed.unwrap_or(7);
            let world = fsw_core::generate(&game.pack, seed);
            (world, None, SourceInfo { kind: "generated".into(), label: format!("Lab world {seed}"), target: None })
        }
    };
    let (home, away) = default_sides(&world, career.as_ref())?;
    let setup = Setup { home, away, conditions: lab::default_conditions(1), knobs: tuning::current(), switches: Vec::new() };
    let lab = Lab { world: Arc::new(world), career: career.map(Arc::new), source: info, extras: Extras::default(), setup, rules: Rules::default() };
    let v = view(&lab, &state);
    *state.lab.lock().map_err(|e| e.to_string())? = Some(lab);
    let _ = state.dir(&app);
    Ok(v)
}

fn stop_everything(state: &LabState) {
    if let Ok(mut r) = state.run.lock() {
        if let Some(h) = r.as_ref() {
            h.ctrl.halt("Stopped.");
        }
        *r = None;
    }
    if let Ok(mut l) = state.live.lock() {
        *l = None;
    }
}

#[tauri::command(async)]
pub fn lab_view(state: State<LabState>) -> Result<LabView, String> {
    let g = state.lab.lock().map_err(|e| e.to_string())?;
    let lab = g.as_ref().ok_or("Open the Match lab first.")?;
    Ok(view(lab, &state))
}

#[tauri::command(async)]
pub fn lab_close(state: State<LabState>) -> Result<(), String> {
    stop_everything(&state);
    *state.lab.lock().map_err(|e| e.to_string())? = None;
    Ok(())
}

// ------------------------------------------------------------ finding clubs and players

#[derive(Serialize)]
pub struct ClubRow {
    id: Id,
    name: String,
    league: String,
    nation: String,
    tier: u8,
    reputation: u8,
    /// Average ability of the best eleven.
    xi: f32,
    kit: (String, String),
}

#[tauri::command(async)]
pub fn lab_clubs(state: State<LabState>, filter: Option<String>) -> Result<Vec<ClubRow>, String> {
    state.with(|lab| {
        let f = filter.unwrap_or_default().to_lowercase();
        let w = &lab.world;
        let mut out: Vec<ClubRow> = w
            .clubs
            .iter()
            .filter(|c| f.is_empty() || c.name.to_lowercase().contains(&f) || c.short_name.to_lowercase().contains(&f))
            .map(|c| {
                let mut a: Vec<u8> = w.squad(c.id).map(|p| p.ability).collect();
                a.sort_unstable_by(|x, y| y.cmp(x));
                let top: Vec<u8> = a.into_iter().take(11).collect();
                let xi = if top.is_empty() { 0.0 } else { top.iter().map(|v| f32::from(*v)).sum::<f32>() / top.len() as f32 };
                ClubRow {
                    id: c.id,
                    name: c.name.clone(),
                    league: w.competition(c.competition_id).map(|x| x.name.clone()).unwrap_or_default(),
                    nation: c.nation.clone(),
                    tier: c.tier,
                    reputation: c.reputation,
                    xi,
                    kit: (c.home_kit.primary.clone(), c.home_kit.secondary.clone()),
                }
            })
            .collect();
        out.sort_by(|a, b| a.tier.cmp(&b.tier).then(b.xi.partial_cmp(&a.xi).unwrap_or(std::cmp::Ordering::Equal)));
        out.truncate(400);
        Ok(out)
    })
}

#[derive(Serialize)]
pub struct PlayerRow {
    id: Id,
    name: String,
    club: String,
    position: Position,
    age: u32,
    ability: u8,
    #[serde(rename = "virtual")]
    is_virtual: bool,
}

#[tauri::command(async)]
pub fn lab_players(state: State<LabState>, filter: Option<String>, position: Option<Position>, limit: Option<usize>) -> Result<Vec<PlayerRow>, String> {
    state.with(|lab| {
        let f = filter.unwrap_or_default().to_lowercase();
        let w = &lab.world;
        let today = w.today();
        let row = |p: &fsw_core::model::Player, v: bool| PlayerRow {
            id: p.id,
            name: p.person.full_name(),
            club: p.club_id.and_then(|c| w.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| if v { "Lab".into() } else { "No club".into() }),
            position: p.position,
            age: p.person.birth_date.age_on(today),
            ability: p.ability,
            is_virtual: v,
        };
        let keep =
            |p: &&fsw_core::model::Player| (f.is_empty() || p.person.full_name().to_lowercase().contains(&f)) && position.map_or(true, |x| p.position == x);
        let mut out: Vec<PlayerRow> = lab.extras.players.iter().filter(keep).map(|p| row(p, true)).collect();
        let mut real: Vec<&fsw_core::model::Player> = w.players.iter().filter(keep).collect();
        real.sort_by(|a, b| b.ability.cmp(&a.ability));
        out.extend(real.into_iter().take(limit.unwrap_or(200).min(1000)).map(|p| row(p, false)));
        Ok(out)
    })
}

// ------------------------------------------------------------ editing the sides

fn team(t: usize) -> Result<usize, String> {
    if t < 2 {
        Ok(t)
    } else {
        Err("A side is 0 (home) or 1 (away).".into())
    }
}

fn used_ids(setup: &Setup) -> Vec<Id> {
    let mut ids = file::side_ids(&setup.home);
    ids.extend(file::side_ids(&setup.away));
    ids
}

/// Puts a club's squad on one side, as the game would field it.
#[tauri::command(async)]
pub fn lab_pick_club(state: State<LabState>, team_index: usize, club: Id) -> Result<LabView, String> {
    let t = team(team_index)?;
    state.with(|lab| {
        let s = side::club_side(&lab.world, lab.career.as_deref(), club)?;
        *lab.setup.side_mut(t) = s;
        lab.extras.retain_used(&used_ids(&lab.setup));
        Ok(())
    })?;
    lab_view(state)
}

/// A side of hand-picked players (world players and lab copies).
#[tauri::command(async)]
pub fn lab_custom(state: State<LabState>, team_index: usize, name: String, players: Vec<Id>, formation: Option<String>) -> Result<LabView, String> {
    let t = team(team_index)?;
    state.with(|lab| {
        if players.len() < 11 {
            return Err("Pick at least 11 players.".into());
        }
        let s = side::custom_side(if name.trim().is_empty() { "Custom XI" } else { name.trim() }, players, formation.as_deref().unwrap_or("4-4-2"), None);
        *lab.setup.side_mut(t) = s;
        Ok(())
    })?;
    lab_view(state)
}

/// A synthetic side with every attribute at one level (1 to 200).
#[tauri::command(async)]
pub fn lab_synthetic(state: State<LabState>, team_index: usize, level: u8, name: Option<String>, formation: Option<String>) -> Result<LabView, String> {
    let t = team(team_index)?;
    state.with(|lab| {
        let label = name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("Level {level}"));
        let ids = lab.extras.synthetic(&lab.world, level, &label)?;
        *lab.setup.side_mut(t) = side::custom_side(&label, ids, formation.as_deref().unwrap_or("4-4-2"), Some(level));
        lab.extras.retain_used(&used_ids(&lab.setup));
        Ok(())
    })?;
    lab_view(state)
}

/// Adds copies of a player to a custom or synthetic side.
#[tauri::command(async)]
pub fn lab_copy_player(state: State<LabState>, team_index: usize, player: Id, copies: usize) -> Result<LabView, String> {
    let t = team(team_index)?;
    state.with(|lab| {
        let ids = lab.extras.copy_player(&lab.world, player, copies.clamp(1, 11))?;
        let s = lab.setup.side_mut(t);
        match &mut s.source {
            lab::SideSource::Club { .. } => return Err("Copies go into a custom side: make this side custom first.".into()),
            lab::SideSource::Custom { players } | lab::SideSource::Synthetic { players, .. } => players.extend(ids),
        }
        Ok(())
    })?;
    lab_view(state)
}

/// Replaces a side's set-up (tactic, line-up, bench, drill, mood, AI...).
#[tauri::command(async)]
pub fn lab_set_side(state: State<LabState>, team_index: usize, side: SideSetup) -> Result<LabView, String> {
    let t = team(team_index)?;
    state.with(|lab| {
        let mut s = side;
        s.condition = s.condition.clamp(0.3, 1.0);
        s.lineup.truncate(11);
        s.bench.truncate(fsw_core::tactics::BENCH_SIZE().max(1) * 2);
        *lab.setup.side_mut(t) = s;
        Ok(())
    })?;
    lab_view(state)
}

/// Sets one attribute of one player (up to 200% of the original).
#[tauri::command(async)]
pub fn lab_edit(state: State<LabState>, team_index: usize, player: Id, attr: String, value: u8) -> Result<LabView, String> {
    let t = team(team_index)?;
    state.with(|lab| {
        let i = side::attr_index(&attr).ok_or("No such attribute.")?;
        let original = {
            let pool = Pool { world: &lab.world, extras: &lab.extras.players };
            pool.get(player).ok_or("No such player.")?.attributes.values()[i]
        };
        lab.setup.side_mut(t).set_edit(player, &attr, value, original);
        Ok(())
    })?;
    lab_view(state)
}

/// Raises, lowers, sets or resets many attributes of many players at once.
#[tauri::command(async)]
pub fn lab_bulk(state: State<LabState>, team_index: usize, players: PlayerScope, attrs: AttrScope, change: Change) -> Result<LabView, String> {
    let t = team(team_index)?;
    state.with(|lab| {
        let pool = Pool { world: &lab.world, extras: &lab.extras.players };
        let squad = [pool.squad(&lab.setup.home), pool.squad(&lab.setup.away)];
        let name = opponent_name(lab, 1 - t);
        let built = side::build(&pool, lab.career.as_deref(), lab.setup.side(t), t == 1, Some((name.as_str(), squad[1 - t].as_slice())))?;
        let lineup = built.view.lineup.clone();
        let world = lab.world.clone();
        let extras = lab.extras.players.clone();
        let pool = Pool { world: &world, extras: &extras };
        side::bulk_edit(&pool, lab.setup.side_mut(t), &lineup, &players, &attrs, change);
        Ok(())
    })?;
    lab_view(state)
}

/// Sets a player's other lab tweaks (fitness, height, feet, traits, states...).
#[tauri::command(async)]
pub fn lab_tweak(state: State<LabState>, team_index: usize, tweak: Tweak) -> Result<LabView, String> {
    let t = team(team_index)?;
    state.with(|lab| {
        lab.setup.side_mut(t).set_tweak(tweak);
        Ok(())
    })?;
    lab_view(state)
}

/// Swaps home and away.
#[tauri::command(async)]
pub fn lab_swap(state: State<LabState>) -> Result<LabView, String> {
    state.with(|lab| {
        std::mem::swap(&mut lab.setup.home, &mut lab.setup.away);
        Ok(())
    })?;
    lab_view(state)
}

/// Changes the conditions, the lab's numbers, the switched-off systems or
/// the bookmark rules (whatever is given).
#[derive(Deserialize)]
pub struct Update {
    #[serde(default)]
    conditions: Option<fsw_core::matchsim::MatchConditions>,
    #[serde(default)]
    knobs: Option<TuningSet>,
    /// Set or clear single numbers on top of the lab set (None clears one).
    #[serde(default)]
    knob: Option<BTreeMap<String, Option<f64>>>,
    /// "game" copies the game's numbers, "defaults" the shipped ones.
    #[serde(default)]
    knobs_from: Option<String>,
    #[serde(default)]
    switches: Option<Vec<String>>,
    #[serde(default)]
    rules: Option<Rules>,
}

#[tauri::command(async)]
pub fn lab_update(state: State<LabState>, update: Update) -> Result<LabView, String> {
    state.with(|lab| {
        if let Some(c) = update.conditions {
            let mut c = c;
            c.pitch_length = c.pitch_length.clamp(90.0, 120.0);
            c.pitch_width = c.pitch_width.clamp(45.0, 90.0);
            c.referee_strictness = c.referee_strictness.min(100);
            c.pitch = c.pitch.min(100);
            c.temperature = c.temperature.clamp(-20, 45);
            lab.setup.conditions = c;
        }
        match update.knobs_from.as_deref() {
            Some("game") => lab.setup.knobs = tuning::current(),
            Some("defaults") => lab.setup.knobs = TuningSet::default(),
            _ => {}
        }
        if let Some(k) = update.knobs {
            lab.setup.knobs = k.cleaned().0;
        }
        if let Some(map) = update.knob {
            for (key, v) in map {
                if tuning::knob(&key).is_none() {
                    return Err(format!("No such number: {key}"));
                }
                match v {
                    Some(v) => {
                        lab.setup.knobs.values.insert(key, v);
                    }
                    None => {
                        lab.setup.knobs.values.remove(&key);
                    }
                }
            }
            lab.setup.knobs = lab.setup.knobs.cleaned().0;
        }
        if let Some(s) = update.switches {
            lab.setup.switches = s.into_iter().filter(|id| lab::switch(id).is_some()).collect();
        }
        if let Some(r) = update.rules {
            lab.rules = r;
        }
        Ok(())
    })?;
    // A watched match picks up new numbers and rules straight away.
    if let (Ok(g), Ok(mut live)) = (state.lab.lock(), state.live.lock()) {
        if let (Some(lab), Some(w)) = (g.as_ref(), live.as_mut()) {
            w.m.set_values(lab.setup.values());
            w.m.set_rules(&lab.rules);
        }
    }
    lab_view(state)
}

// ------------------------------------------------------------ watching one match

#[derive(Serialize)]
pub struct SlotPlayer {
    id: Id,
    team: u8,
    number: u8,
    name: String,
    short: String,
    position: Position,
}

#[derive(Serialize)]
pub struct WatchStart {
    seed: u64,
    fps: f32,
    frame_len: usize,
    pitch: (f32, f32),
    names: [String; 2],
    kits: [(String, String); 2],
    /// Player in each replay slot at kick-off, then the benches.
    slots: Vec<Id>,
    players: Vec<SlotPlayer>,
    first: Step,
    #[serde(skip_serializing_if = "Option::is_none")]
    stadium: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    visuals: Option<fsw_core::career::MatchVisuals>,
}

fn slot_players(seg: &Segment) -> (Vec<Id>, Vec<SlotPlayer>) {
    let mut slots = Vec::new();
    let mut players = Vec::new();
    for (t, s) in seg.sheets.iter().enumerate() {
        for p in &s.starters {
            slots.push(p.id);
        }
        for p in s.starters.iter().chain(&s.bench) {
            let short = p.name.split_whitespace().last().unwrap_or(&p.name).to_string();
            players.push(SlotPlayer { id: p.id, team: t as u8, number: p.number, name: p.name.clone(), short, position: p.natural_position });
        }
    }
    (slots, players)
}

/// Kicks off a match to watch, on a seed (a new one when none is given).
#[tauri::command(async)]
pub fn lab_live_start(state: State<LabState>, seed: Option<u64>) -> Result<WatchStart, String> {
    let seed = seed.unwrap_or_else(|| now().wrapping_mul(2_654_435_761) % 1_000_000_000);
    let (seg, stadium, visuals) = state.with(|lab| {
        let seg = segment_of(lab, &lab.setup.clone(), 0, "Watched")?;
        let extra: Vec<Id> = seg.sheets.iter().flat_map(|s| s.starters.iter().chain(&s.bench).map(|p| p.id)).collect();
        let (stadium, visuals) = lab_match_visuals(lab, &extra);
        Ok((seg, stadium, visuals))
    })?;
    let mut m = LabMatch::new(&seg, seed);
    let first = m.step(0.0, Frames::All, true);
    let (slots, players) = slot_players(&seg);
    let out = WatchStart {
        seed,
        fps: m.fps(),
        frame_len: m.frame_len(),
        pitch: (seg.cond.pitch_length, seg.cond.pitch_width),
        names: [seg.sheets[0].name.clone(), seg.sheets[1].name.clone()],
        kits: [
            (seg.sheets[0].kit_primary.clone(), seg.sheets[0].kit_secondary.clone()),
            (seg.sheets[1].kit_primary.clone(), seg.sheets[1].kit_secondary.clone()),
        ],
        slots,
        players,
        first,
        stadium,
        visuals,
    };
    *state.live.lock().map_err(|e| e.to_string())? = Some(Watch { m, seed });
    Ok(out)
}

/// Plays on: `seconds` of match time. `frames` is "all", "none" or "thin:N"
/// (every N-th frame); `measure` refreshes the metrics and player rows.
#[tauri::command(async)]
pub fn lab_live_step(state: State<LabState>, seconds: f32, frames: Option<String>, measure: Option<bool>) -> Result<Step, String> {
    let mut g = state.live.lock().map_err(|e| e.to_string())?;
    let w = g.as_mut().ok_or("No match is being watched.")?;
    let frames = match frames.as_deref() {
        Some("none") => Frames::None,
        Some(s) if s.starts_with("thin:") => Frames::Thin(s[5..].parse().unwrap_or(4)),
        _ => Frames::All,
    };
    Ok(w.m.step(seconds.clamp(0.0, 5400.0), frames, measure.unwrap_or(true)))
}

/// A touchline change for one side (substitution, shout, tactic...).
#[tauri::command(async)]
pub fn lab_live_command(state: State<LabState>, team_index: usize, command: MatchCommand) -> Result<fsw_core::matchsim::engine::LiveSnapshot, String> {
    let t = team(team_index)?;
    let mut g = state.live.lock().map_err(|e| e.to_string())?;
    let w = g.as_mut().ok_or("No match is being watched.")?;
    w.m.command(t, command)?;
    Ok(w.m.snapshot())
}

#[derive(Serialize)]
pub struct Final {
    seed: u64,
    score: [u8; 2],
    penalties: Option<(u8, u8)>,
    metrics: metrics::Values,
    players: Vec<metrics::PlayerRow>,
    marks: Vec<Mark>,
    events: Vec<MatchEvent>,
}

/// Ends the watched match (playing out what is left) and returns its result.
#[tauri::command(async)]
pub fn lab_live_finish(state: State<LabState>, play_out: Option<bool>) -> Result<Option<Final>, String> {
    let w = state.live.lock().map_err(|e| e.to_string())?.take();
    let Some(mut w) = w else { return Ok(None) };
    if !play_out.unwrap_or(true) && !w.m.finished() {
        return Ok(None);
    }
    w.m.play_out();
    let f = w.m.finish(false);
    Ok(Some(Final {
        seed: w.seed,
        score: [f.outcome.home_goals, f.outcome.away_goals],
        penalties: f.outcome.penalties,
        metrics: f.metrics,
        players: f.players,
        marks: f.marks,
        events: f.outcome.events,
    }))
}

// ------------------------------------------------------------ runs

/// A variant of the current set-up for an A/B test.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variant {
    #[serde(default)]
    label: String,
    /// A whole set-up (otherwise the current one with the changes below).
    #[serde(default)]
    setup: Option<Setup>,
    /// Numbers set on top.
    #[serde(default)]
    knobs: BTreeMap<String, f64>,
    #[serde(default)]
    switches: Option<Vec<String>>,
    #[serde(default)]
    conditions: Option<fsw_core::matchsim::MatchConditions>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SweepOf {
    /// One engine number.
    Knob {
        key: String,
    },
    /// One attribute (or group) for some players of one side, set to each value.
    Attribute {
        team: usize,
        attr: AttrScope,
        players: PlayerScope,
    },
    Temperature,
    Strictness,
    Pitch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum RunMode {
    /// The current set-up, again and again (changes apply from the next match).
    Series,
    /// The current set-up (A) against a variant (B) on the same seeds.
    Ab {
        b: Variant,
    },
    Sweep {
        of: SweepOf,
        values: Vec<f64>,
    },
    /// Each attribute (or group) raised by `pct` for one side's players, one
    /// at a time, against the unchanged set-up on the same seeds.
    Impact {
        team: usize,
        attrs: Vec<String>,
        pct: f64,
        players: PlayerScope,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunSpec {
    #[serde(flatten)]
    mode: RunMode,
    /// Matches (per variant); None runs until stopped.
    #[serde(default)]
    matches: Option<u32>,
    #[serde(default = "default_seeds")]
    seeds: Seeds,
    #[serde(default)]
    sim: Sim,
    #[serde(default)]
    threads: Option<usize>,
    #[serde(default)]
    stop: Stop,
    #[serde(default)]
    carry: Option<Carry>,
}

fn default_seeds() -> Seeds {
    Seeds::Each { base: 1 }
}

fn apply_variant(base: &Setup, v: &Variant) -> Setup {
    let mut s = v.setup.clone().unwrap_or_else(|| base.clone());
    for (k, x) in &v.knobs {
        s.knobs.values.insert(k.clone(), *x);
    }
    if let Some(sw) = &v.switches {
        s.switches = sw.clone();
    }
    if let Some(c) = &v.conditions {
        s.conditions = c.clone();
    }
    s
}

fn groups_for(lab: &Lab, mode: &RunMode) -> Result<(Layout, Vec<Group>), String> {
    let base = lab.setup.clone();
    let group = |id: u32, label: String, x: Option<f64>, setup: &Setup| -> Result<Group, String> {
        Ok(Group { id, label: label.clone(), x, segment: Arc::new(segment_of(lab, setup, id, &label)?) })
    };
    Ok(match mode {
        RunMode::Series => (Layout::Series, vec![group(0, "Set-up".into(), None, &base)?]),
        RunMode::Ab { b } => {
            let sb = apply_variant(&base, b);
            let label = if b.label.trim().is_empty() { "B".to_string() } else { b.label.clone() };
            (Layout::Grid, vec![group(0, "A".into(), None, &base)?, group(1, label, None, &sb)?])
        }
        RunMode::Sweep { of, values } => {
            if values.is_empty() || values.len() > 40 {
                return Err("A sweep needs 1 to 40 values.".into());
            }
            let mut gs = Vec::new();
            for (k, &x) in values.iter().enumerate() {
                let mut s = base.clone();
                let label = match of {
                    SweepOf::Knob { key } => {
                        tuning::knob(key).ok_or_else(|| format!("No such number: {key}"))?;
                        s.knobs.values.insert(key.clone(), x);
                        format!("{key} = {x}")
                    }
                    SweepOf::Attribute { team: t, attr, players } => {
                        let t = team(*t)?;
                        let pool = Pool { world: &lab.world, extras: &lab.extras.players };
                        let lineup = s.side(t).lineup.clone();
                        side::bulk_edit(&pool, s.side_mut(t), &lineup, players, attr, Change::Value { value: x.round().clamp(1.0, 200.0) as u8 });
                        format!("{} = {x}", attr_label(attr))
                    }
                    SweepOf::Temperature => {
                        s.conditions.temperature = x.round().clamp(-20.0, 45.0) as i8;
                        format!("{x} °C")
                    }
                    SweepOf::Strictness => {
                        s.conditions.referee_strictness = x.round().clamp(0.0, 100.0) as u8;
                        format!("Strictness {x}")
                    }
                    SweepOf::Pitch => {
                        s.conditions.pitch = x.round().clamp(0.0, 100.0) as u8;
                        format!("Pitch {x}")
                    }
                };
                gs.push(group(k as u32, label, Some(x), &s)?);
            }
            (Layout::Grid, gs)
        }
        RunMode::Impact { team: t, attrs, pct, players } => {
            let t = team(*t)?;
            if attrs.is_empty() || attrs.len() > 60 {
                return Err("An impact report needs 1 to 60 attributes.".into());
            }
            let mut gs = vec![group(0, "Unchanged".into(), None, &base)?];
            for (k, a) in attrs.iter().enumerate() {
                let scope = if side::GROUPS.contains(&a.as_str()) { AttrScope::Group { group: a.clone() } } else { AttrScope::One { name: a.clone() } };
                let mut s = base.clone();
                let pool = Pool { world: &lab.world, extras: &lab.extras.players };
                let lineup = s.side(t).lineup.clone();
                side::bulk_edit(&pool, s.side_mut(t), &lineup, players, &scope, Change::Percent { pct: (100.0 + pct) as f32 });
                gs.push(group(k as u32 + 1, format!("{} +{pct}%", attr_label(&scope)), None, &s)?);
            }
            (Layout::Grid, gs)
        }
    })
}

fn attr_label(a: &AttrScope) -> String {
    match a {
        AttrScope::One { name } => fsw_core::editor::flatten_label(name),
        AttrScope::Group { group } => fsw_core::editor::flatten_label(group),
        AttrScope::All => "Every attribute".into(),
    }
}

#[derive(Serialize)]
pub struct RunStarted {
    groups: Vec<run::GroupInfo>,
    total: Option<u32>,
    threads: usize,
}

/// Starts a run in the background. Poll it with `lab_run_poll`.
#[tauri::command(async)]
pub fn lab_run_start(state: State<LabState>, spec: RunSpec) -> Result<RunStarted, String> {
    if let Some(h) = state.run.lock().map_err(|e| e.to_string())?.as_ref() {
        if !h.ctrl.finished() {
            return Err("A run is going: stop it first.".into());
        }
    }
    let (layout, groups) = state.with(|lab| groups_for(lab, &spec.mode))?;
    let threads = spec.threads.unwrap_or_else(threads).clamp(1, 64);
    let job = Job { layout, groups, per_group: spec.matches, seeds: spec.seeds, stop: spec.stop.clone(), sim: spec.sim, threads, carry: spec.carry };
    let ctrl = Control::new(&job);
    let p = ctrl.poll(0, 0);
    let c = ctrl.clone();
    std::thread::Builder::new().name("lab-run".into()).spawn(move || run::run(c, job)).map_err(|e| e.to_string())?;
    *state.run.lock().map_err(|e| e.to_string())? = Some(RunHandle { ctrl, spec });
    Ok(RunStarted { groups: p.groups, total: p.total, threads })
}

/// New rows and marks since `rows` and `marks`.
#[tauri::command(async)]
pub fn lab_run_poll(state: State<LabState>, rows: usize, marks: usize) -> Result<Option<Poll>, String> {
    let g = state.run.lock().map_err(|e| e.to_string())?;
    Ok(g.as_ref().map(|h| h.ctrl.poll(rows, marks)))
}

#[tauri::command(async)]
pub fn lab_run_stop(state: State<LabState>) -> Result<(), String> {
    if let Some(h) = state.run.lock().map_err(|e| e.to_string())?.as_ref() {
        h.ctrl.halt("Stopped.");
    }
    Ok(())
}

/// A running series picks up the current set-up from its next match.
#[tauri::command(async)]
pub fn lab_run_change(state: State<LabState>, label: Option<String>) -> Result<u32, String> {
    let ctrl = state.run.lock().map_err(|e| e.to_string())?.as_ref().map(|h| h.ctrl.clone()).ok_or("No run is going.")?;
    let label = label.unwrap_or_else(|| "Changed".into());
    let seg = state.with(|lab| segment_of(lab, &lab.setup.clone(), 0, &label))?;
    ctrl.change(&label, seg)
}

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    /// "summary", "gates", "compare", "curve", "impact" or "histogram".
    kind: String,
    #[serde(default)]
    a: Option<u32>,
    #[serde(default)]
    b: Option<u32>,
    #[serde(default)]
    metric: Option<String>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    group: Option<u32>,
    #[serde(default)]
    bins: Option<usize>,
}

#[tauri::command(async)]
pub fn lab_run_report(state: State<LabState>, query: ReportQuery) -> Result<serde_json::Value, String> {
    let ctrl = state.run.lock().map_err(|e| e.to_string())?.as_ref().map(|h| h.ctrl.clone()).ok_or("There is no run to report on.")?;
    let rows = ctrl.rows();
    let groups = ctrl.poll(usize::MAX, usize::MAX).groups;
    let scope = query.scope.as_deref().unwrap_or("match");
    let metric = || -> Result<usize, String> { query.metric.as_deref().and_then(metrics::index).ok_or_else(|| "Choose a metric.".to_string()) };
    let v = match query.kind.as_str() {
        "summary" => serde_json::to_value(report::summarize(&rows, &groups)),
        "gates" => {
            let all: Vec<(u32, Vec<report::Gate>)> = groups.iter().map(|g| (g.id, report::gates(&rows, g.id))).collect();
            serde_json::to_value(all)
        }
        "compare" => serde_json::to_value(report::compare_all(&rows, query.a.unwrap_or(0), query.b.unwrap_or(1), scope)),
        "curve" => serde_json::to_value(report::curve(&rows, &groups, metric()?, scope)),
        "impact" => serde_json::to_value(report::impact(&rows, query.a.unwrap_or(0), &groups, metric()?, scope)),
        "histogram" => {
            let xs = report::sample(&rows, query.group.unwrap_or(0), metric()?, scope);
            serde_json::to_value(report::histogram(&xs, query.bins.unwrap_or(20)))
        }
        other => return Err(format!("Unknown report: {other}")),
    };
    v.map_err(|e| e.to_string())
}

/// Saves the run's rows (or its summary) as CSV. Returns the path, or None when cancelled.
#[tauri::command(async)]
pub fn lab_run_export(app: AppHandle, state: State<LabState>, summary: Option<bool>, sides: Option<bool>) -> Result<Option<String>, String> {
    let ctrl = state.run.lock().map_err(|e| e.to_string())?.as_ref().map(|h| h.ctrl.clone()).ok_or("There is no run to export.")?;
    let rows = ctrl.rows();
    let groups = ctrl.poll(usize::MAX, usize::MAX).groups;
    let (text, name) = if summary.unwrap_or(false) {
        (report::summary_csv(&report::summarize(&rows, &groups)), format!("lab-summary-{}.csv", today()))
    } else {
        (report::csv(&rows, &groups, None, sides.unwrap_or(false)), format!("lab-matches-{}.csv", today()))
    };
    let Some(path) = app.dialog().file().set_file_name(&name).add_filter("CSV", &["csv"]).blocking_save_file() else { return Ok(None) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

/// The run's settings (for saving with the lab settings).
#[tauri::command(async)]
pub fn lab_run_spec(state: State<LabState>) -> Result<Option<RunSpec>, String> {
    Ok(state.run.lock().map_err(|e| e.to_string())?.as_ref().map(|h| h.spec.clone()))
}

// ------------------------------------------------------------ replays

#[derive(Serialize)]
pub struct ReplayView {
    seed: u64,
    replay: Option<Replay>,
    score: [u8; 2],
    penalties: Option<(u8, u8)>,
    events: Vec<MatchEvent>,
    marks: Vec<Mark>,
    metrics: metrics::Values,
    players: Vec<metrics::PlayerRow>,
    names: [String; 2],
    kits: [(String, String); 2],
    slots: Vec<Id>,
    roster: Vec<SlotPlayer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stadium: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    visuals: Option<fsw_core::career::MatchVisuals>,
}

/// Plays a match again from its seed, with its replay: one from the current
/// run (by group) or the current set-up.
#[tauri::command(async)]
pub fn lab_replay(state: State<LabState>, seed: u64, group: Option<u32>) -> Result<ReplayView, String> {
    let from_run = group.and_then(|g| state.run.lock().ok()?.as_ref()?.ctrl.segment(g));
    let seg = match from_run {
        Some(s) => s,
        None => Arc::new(state.with(|lab| segment_of(lab, &lab.setup.clone(), 0, "Replay"))?),
    };
    let extra: Vec<Id> = seg.sheets.iter().flat_map(|s| s.starters.iter().chain(&s.bench).map(|p| p.id)).collect();
    let (stadium, visuals) = state.with(|lab| Ok(lab_match_visuals(lab, &extra))).unwrap_or((None, None));
    let (f, replay) = fsw_core::lab::live::replay(&seg, seed);
    let (slots, roster) = slot_players(&seg);
    Ok(ReplayView {
        seed,
        replay,
        score: [f.outcome.home_goals, f.outcome.away_goals],
        penalties: f.outcome.penalties,
        events: f.outcome.events,
        marks: f.marks,
        metrics: f.metrics,
        players: f.players,
        names: [seg.sheets[0].name.clone(), seg.sheets[1].name.clone()],
        kits: [
            (seg.sheets[0].kit_primary.clone(), seg.sheets[0].kit_secondary.clone()),
            (seg.sheets[1].kit_primary.clone(), seg.sheets[1].kit_secondary.clone()),
        ],
        slots,
        roster,
        stadium,
        visuals,
    })
}

// ------------------------------------------------------------ settings files

#[derive(Serialize)]
pub struct SettingsInfo {
    name: String,
    file: String,
    description: String,
    saved: String,
    tags: Vec<String>,
    parts: Vec<&'static str>,
}

fn parts_of(f: &file::LabFile) -> Vec<&'static str> {
    let mut p = Vec::new();
    if f.numbers.is_some() {
        p.push("numbers");
    }
    if f.home.is_some() {
        p.push("home");
    }
    if f.away.is_some() {
        p.push("away");
    }
    if f.conditions.is_some() {
        p.push("conditions");
    }
    if f.run.is_some() {
        p.push("run");
    }
    if f.dashboard.is_some() {
        p.push("dashboard");
    }
    if f.rules.is_some() {
        p.push("rules");
    }
    p
}

#[tauri::command(async)]
pub fn lab_settings_list(app: AppHandle, state: State<LabState>) -> Result<Vec<SettingsInfo>, String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(state.settings_dir(&app)?).map_err(|e| e.to_string())?.flatten() {
        let path = e.path();
        if path.extension().and_then(|x| x.to_str()) != Some("fswlab") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(f) = file::parse(&text) else { continue };
        out.push(SettingsInfo {
            name: if f.about.name.is_empty() { path.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { f.about.name.clone() },
            file: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            description: f.about.description.clone(),
            saved: f.about.saved.clone(),
            tags: f.about.tags.clone(),
            parts: parts_of(&f),
        });
    }
    out.sort_by(|a, b| b.saved.cmp(&a.saved).then(a.name.cmp(&b.name)));
    Ok(out)
}

#[derive(Deserialize)]
pub struct SaveRequest {
    about: file::About,
    #[serde(default)]
    parts: file::Parts,
    #[serde(default)]
    run: Option<serde_json::Value>,
    #[serde(default)]
    dashboard: Option<serde_json::Value>,
    #[serde(default)]
    bands: Option<BTreeMap<String, (f64, f64)>>,
}

fn build_file(lab: &Lab, req: SaveRequest) -> file::LabFile {
    let mut about = req.about;
    if about.saved.is_empty() {
        about.saved = today();
    }
    let input = file::SaveInput {
        about,
        setup: &lab.setup,
        world: &lab.world,
        extras: &lab.extras,
        rules: Some(&lab.rules),
        run: req.run,
        dashboard: req.dashboard,
        bands: req.bands,
    };
    file::build(input, req.parts)
}

#[tauri::command(async)]
pub fn lab_settings_save(app: AppHandle, state: State<LabState>, request: SaveRequest) -> Result<SettingsInfo, String> {
    let name = request.about.name.trim().to_string();
    if name.is_empty() {
        return Err("Give the settings a name.".into());
    }
    let f = state.with(|lab| Ok(build_file(lab, request)))?;
    let file_name = file::file_name(&name);
    std::fs::write(state.settings_dir(&app)?.join(&file_name), file::to_text(&f)?).map_err(|e| e.to_string())?;
    Ok(SettingsInfo {
        name,
        file: file_name,
        description: f.about.description.clone(),
        saved: f.about.saved.clone(),
        tags: f.about.tags.clone(),
        parts: parts_of(&f),
    })
}

#[derive(Serialize)]
pub struct LoadResult {
    view: LabView,
    warnings: Vec<String>,
    unknown_numbers: Vec<String>,
    rematched: u32,
    missing: Vec<String>,
    run: Option<serde_json::Value>,
    dashboard: Option<serde_json::Value>,
    bands: Option<BTreeMap<String, (f64, f64)>>,
}

fn load_into(state: &State<LabState>, f: file::LabFile, parts: Option<file::Parts>) -> Result<LoadResult, String> {
    let parts = parts.unwrap_or_default();
    let r = state.with(|lab| {
        let world = lab.world.clone();
        let r = file::resolve(f, &world, &mut lab.extras);
        if parts.numbers {
            if let Some(k) = &r.knobs {
                lab.setup.knobs = k.clone();
            }
            if let Some(s) = &r.switches {
                lab.setup.switches = s.clone();
            }
        }
        if parts.home {
            if let Some(s) = &r.home {
                lab.setup.home = s.clone();
            }
        }
        if parts.away {
            if let Some(s) = &r.away {
                lab.setup.away = s.clone();
            }
        }
        if parts.conditions {
            if let Some(c) = &r.conditions {
                lab.setup.conditions = c.clone();
            }
        }
        if parts.rules {
            if let Some(x) = &r.rules {
                lab.rules = x.clone();
            }
        }
        lab.extras.retain_used(&used_ids(&lab.setup));
        Ok(r)
    })?;
    let view = {
        let g = state.lab.lock().map_err(|e| e.to_string())?;
        view(g.as_ref().ok_or("Open the Match lab first.")?, state)
    };
    Ok(LoadResult {
        view,
        warnings: r.warnings,
        unknown_numbers: r.unknown_numbers,
        rematched: r.rematched,
        missing: r.missing,
        run: if parts.run { r.run } else { None },
        dashboard: if parts.dashboard { r.dashboard } else { None },
        bands: r.bands,
    })
}

fn settings_path(app: &AppHandle, state: &LabState, file_name: &str) -> Result<PathBuf, String> {
    if file_name.contains(['/', '\\']) || file_name.contains("..") || !file_name.ends_with(".fswlab") {
        return Err("That is not a lab settings file name.".into());
    }
    Ok(state.settings_dir(app)?.join(file_name))
}

#[tauri::command(async)]
pub fn lab_settings_load(app: AppHandle, state: State<LabState>, file_name: String, parts: Option<file::Parts>) -> Result<LoadResult, String> {
    let text = std::fs::read_to_string(settings_path(&app, &state, &file_name)?).map_err(|e| e.to_string())?;
    let f = file::parse(&text)?;
    load_into(&state, f, parts)
}

#[tauri::command(async)]
pub fn lab_settings_delete(app: AppHandle, state: State<LabState>, file_name: String) -> Result<(), String> {
    std::fs::remove_file(settings_path(&app, &state, &file_name)?).map_err(|e| e.to_string())
}

/// Saves settings to a file the person picks (to share). The current set-up
/// when `file_name` is None.
#[tauri::command(async)]
pub fn lab_settings_export(app: AppHandle, state: State<LabState>, file_name: Option<String>, request: Option<SaveRequest>) -> Result<Option<String>, String> {
    let (text, name) = match file_name {
        Some(n) => (std::fs::read_to_string(settings_path(&app, &state, &n)?).map_err(|e| e.to_string())?, n),
        None => {
            let req = request.unwrap_or(SaveRequest {
                about: file::About { name: "Lab settings".into(), ..Default::default() },
                parts: Default::default(),
                run: None,
                dashboard: None,
                bands: None,
            });
            let name = file::file_name(&req.about.name);
            let f = state.with(|lab| Ok(build_file(lab, req)))?;
            (file::to_text(&f)?, name)
        }
    };
    let Some(path) = app.dialog().file().set_file_name(&name).add_filter("Lab settings", &["fswlab"]).blocking_save_file() else { return Ok(None) };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

/// Reads a settings file the person picks (or pasted text) and loads it.
#[tauri::command(async)]
pub fn lab_settings_import(
    app: AppHandle,
    state: State<LabState>,
    text: Option<String>,
    keep: Option<bool>,
    parts: Option<file::Parts>,
) -> Result<Option<LoadResult>, String> {
    let text = match text {
        Some(t) => t,
        None => {
            let Some(p) = app.dialog().file().add_filter("Lab settings", &["fswlab", "json"]).blocking_pick_file() else { return Ok(None) };
            let p = p.into_path().map_err(|e| e.to_string())?;
            std::fs::read_to_string(&p).map_err(|e| e.to_string())?
        }
    };
    let f = file::parse(&text)?;
    if keep.unwrap_or(true) {
        let name = if f.about.name.is_empty() { "Imported lab settings".to_string() } else { f.about.name.clone() };
        std::fs::write(state.settings_dir(&app)?.join(file::file_name(&name)), file::to_text(&f)?).map_err(|e| e.to_string())?;
    }
    load_into(&state, f, parts).map(Some)
}

// ------------------------------------------------------------ use in main game

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum UndoData {
    Players { undo: apply::PlayerUndo, target: String },
    Tactic { undo: apply::TacticUndo, target: String },
    Numbers { before: TuningSet, backup: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoRecord {
    id: u64,
    at: u64,
    label: String,
    #[serde(flatten)]
    data: UndoData,
    undone: bool,
}

fn undo_path(app: &AppHandle, state: &LabState) -> Result<PathBuf, String> {
    Ok(state.dir(app)?.join("undo.json"))
}

fn read_undo(app: &AppHandle, state: &LabState) -> Vec<UndoRecord> {
    undo_path(app, state).ok().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_undo(app: &AppHandle, state: &LabState, list: &[UndoRecord]) -> Result<(), String> {
    let keep: Vec<&UndoRecord> = list.iter().rev().take(30).rev().collect();
    std::fs::write(undo_path(app, state)?, serde_json::to_string_pretty(&keep).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn push_undo(app: &AppHandle, state: &LabState, label: String, data: UndoData) -> Result<UndoRecord, String> {
    let mut list = read_undo(app, state);
    let id = list.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    let rec = UndoRecord { id, at: now(), label, data, undone: false };
    list.push(rec.clone());
    write_undo(app, state, &list)?;
    Ok(rec)
}

/// What to take into the game: "tactic" (a side's tactic into the saved
/// tactics), "numbers" (the lab's numbers) or "players" (attribute edits).
#[derive(Debug, Deserialize)]
pub struct ApplyRequest {
    kind: String,
    #[serde(default)]
    team: usize,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Serialize)]
pub struct ApplyPreview {
    kind: String,
    allowed: bool,
    problem: Option<String>,
    tactic: Option<apply::TacticPreview>,
    numbers: Vec<tuning::Diff>,
    players: Option<apply::PlayerPreview>,
    /// What will be kept to undo it.
    backup: String,
}

fn game_target(game: &State<AppState>) -> Result<(Option<String>, bool), String> {
    let career = game.career.read().map_err(|e| e.to_string())?.is_some();
    let p = if career { game.career_path.lock().map_err(|e| e.to_string())?.clone() } else { game.world_path.lock().map_err(|e| e.to_string())?.clone() };
    Ok((p.map(|p| p.display().to_string()), career))
}

fn preview_for(state: &State<LabState>, game: &State<AppState>, req: &ApplyRequest) -> Result<ApplyPreview, String> {
    let t = team(req.team)?;
    let (target, in_career) = game_target(game)?;
    state.with(|lab| {
        let same_game = lab.source.target.is_some() && lab.source.target == target;
        let mut p =
            ApplyPreview { kind: req.kind.clone(), allowed: true, problem: None, tactic: None, numbers: Vec::new(), players: None, backup: String::new() };
        match req.kind.as_str() {
            "numbers" => {
                p.numbers = apply::preview_numbers(&lab.setup.knobs);
                p.backup = "The game's numbers now are kept as a preset you can load again, and Undo puts them back.".into();
                if p.numbers.is_empty() {
                    p.allowed = false;
                    p.problem = Some("The lab's numbers are the same as the game's.".into());
                }
                if !lab.setup.switches.is_empty() {
                    p.backup.push_str(" Switched-off systems stay in the lab.");
                }
            }
            "tactic" => {
                if !same_game || !in_career {
                    p.allowed = false;
                    p.problem = Some("Open the lab on your running career to add tactics to it.".into());
                } else {
                    let w = game.world.read().map_err(|e| e.to_string())?;
                    let c = game.career.read().map_err(|e| e.to_string())?;
                    let (Some(world), Some(career)) = (w.as_ref(), c.as_ref()) else { return Err("No career is running.".into()) };
                    let tp = apply::preview_tactic(world, career, lab.setup.side(t), req.name.as_deref().unwrap_or("Lab tactic"));
                    p.allowed = tp.allowed;
                    p.problem = tp.problem.clone();
                    p.tactic = Some(tp);
                    p.backup = "The tactic in use is not changed. Undo removes the saved tactic (or puts back the one it replaced).".into();
                }
            }
            "players" => {
                if !same_game {
                    p.allowed = false;
                    p.problem = Some("Open the lab on the game's own world to change its players.".into());
                } else {
                    let w = game.world.read().map_err(|e| e.to_string())?;
                    let world = w.as_ref().ok_or("No world is open.")?;
                    let pool = Pool { world, extras: &lab.extras.players };
                    let pp = apply::preview_players(pool, &[&lab.setup.home, &lab.setup.away]);
                    if pp.changes.is_empty() {
                        p.allowed = false;
                        p.problem = Some("No real player has an attribute edit to take across.".into());
                    }
                    if pp.changes.len() > 500 {
                        p.allowed = false;
                        p.problem = Some("That is more than 500 changes at once: take them across a side at a time.".into());
                    }
                    p.players = Some(pp);
                    p.backup = if in_career {
                        "A backup save slot is written first, and Undo puts the players back.".into()
                    } else {
                        "A copy of the database file is kept first, and Undo puts the players back.".into()
                    };
                }
            }
            other => return Err(format!("Unknown change: {other}")),
        }
        Ok(p)
    })
}

#[tauri::command(async)]
pub fn lab_apply_preview(state: State<LabState>, game: State<AppState>, request: ApplyRequest) -> Result<ApplyPreview, String> {
    preview_for(&state, &game, &request)
}

#[derive(Serialize)]
pub struct Applied {
    record: UndoRecord,
    message: String,
    warnings: Vec<String>,
    view: Option<LabView>,
}

fn backup_preset(app: &AppHandle, before: &TuningSet, label: &str) -> Result<String, String> {
    let name = format!("Before {label}, {}", today());
    let preset = Preset {
        format: 1,
        name: name.clone(),
        description: "Kept by the Match lab before it changed the game's numbers.".into(),
        author: String::new(),
        tags: vec!["backup".into(), "match-lab".into()],
        saved: today(),
        set: before.clone(),
    };
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("tuning").join("presets");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    std::fs::write(dir.join(format!("{}.json", slug.trim_matches('-'))), serde_json::to_string_pretty(&preset).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(name)
}

/// Takes the change into the game, after the same checks as the preview.
#[tauri::command(async)]
pub fn lab_apply(
    app: AppHandle,
    state: State<LabState>,
    game: State<AppState>,
    tuning_state: State<TuningState>,
    request: ApplyRequest,
) -> Result<Applied, String> {
    let p = preview_for(&state, &game, &request)?;
    if !p.allowed {
        return Err(p.problem.unwrap_or_else(|| "That cannot be taken into the game.".into()));
    }
    let t = team(request.team)?;
    let (target, in_career) = game_target(&game)?;
    match request.kind.as_str() {
        "numbers" => {
            let knobs = state.with(|lab| Ok(lab.setup.knobs.clone()))?;
            let (before, unknown) = apply::apply_numbers(&knobs);
            tuning_state.set_preset(None);
            tuning_state.save()?;
            let backup = backup_preset(&app, &before, "Match lab numbers")?;
            let rec = push_undo(
                &app,
                &state,
                format!("Game numbers from the lab ({} changed)", p.numbers.len()),
                UndoData::Numbers { before, backup: backup.clone() },
            )?;
            let mut warnings = Vec::new();
            if !unknown.is_empty() {
                warnings.push(format!("{} number(s) were not known and were left out.", unknown.len()));
            }
            Ok(Applied {
                record: rec,
                message: format!("The game now plays with the lab's numbers. The old ones are kept as the preset \"{backup}\"."),
                warnings,
                view: None,
            })
        }
        "tactic" => {
            let side = state.with(|lab| Ok(lab.setup.side(t).clone()))?;
            let name = request.name.clone().unwrap_or_else(|| "Lab tactic".into());
            let undo = super::with_career(&game, |world, career, _| apply::apply_tactic(world, career, &side, &name))?;
            super::saves::save_current(&game)?;
            let label = format!("Saved tactic \"{}\"", undo.name);
            let message = format!("\"{}\" is now one of your saved tactics: load it in Tactics.", undo.name);
            let rec = push_undo(&app, &state, label, UndoData::Tactic { undo, target: target.unwrap_or_default() })?;
            Ok(Applied { record: rec, message, warnings: Vec::new(), view: None })
        }
        "players" => {
            let changes = p.players.map(|x| x.changes).unwrap_or_default();
            let backup = if in_career {
                super::saves::backup_slot(&game, "Before Match lab player changes")?
            } else {
                let path = game.world_path.lock().map_err(|e| e.to_string())?.clone().ok_or("This database has no save file.")?;
                let copy = path.with_file_name(format!("{}-before-lab-{}.fsw", path.file_stem().unwrap_or_default().to_string_lossy(), now()));
                std::fs::copy(&path, &copy).map_err(|e| format!("The backup copy could not be written: {e}"))?;
                copy.display().to_string()
            };
            let (undo, warnings) = {
                let mut w = game.world.write().map_err(|e| e.to_string())?;
                let world = w.as_mut().ok_or("No world is open.")?;
                let out = apply::apply_players(world, &game.pack, &changes)?;
                if let Some(c) = game.career.write().map_err(|e| e.to_string())?.as_mut() {
                    c.editor_used = true;
                }
                out
            };
            save_game(&game, in_career)?;
            let n = undo.players.len();
            let rec = push_undo(&app, &state, format!("Attributes of {n} player(s)"), UndoData::Players { undo, target: target.unwrap_or_default() })?;
            let view = refresh_world(&state, &game).ok();
            Ok(Applied {
                record: rec,
                message: format!("{} attribute change(s) on {n} player(s) are in the game. Backup: {backup}", changes.len()),
                warnings,
                view,
            })
        }
        other => Err(format!("Unknown change: {other}")),
    }
}

fn save_game(game: &State<AppState>, in_career: bool) -> Result<(), String> {
    if in_career {
        super::saves::save_current(game)
    } else {
        let path = game.world_path.lock().map_err(|e| e.to_string())?.clone().ok_or("This database has no save file.")?;
        super::with_world(game, |w| db::save_world(&path, w).map_err(|e| e.to_string()))?
    }
}

/// After the game's players change, the lab takes a fresh copy and drops
/// edits that are now the players' own values.
fn refresh_world(state: &State<LabState>, game: &State<AppState>) -> Result<LabView, String> {
    let world = game.world.read().map_err(|e| e.to_string())?.clone().ok_or("No world is open.")?;
    let career = game.career.read().map_err(|e| e.to_string())?.clone();
    state.with(|lab| {
        for t in 0..2 {
            let s = lab.setup.side_mut(t);
            s.edits.retain(|e| {
                let orig = world.player(e.player).and_then(|p| side::attr_index(&e.attr).map(|i| p.attributes.values()[i]));
                orig.map_or(true, |o| o != e.value)
            });
        }
        lab.world = Arc::new(world);
        lab.career = career.map(Arc::new);
        Ok(())
    })?;
    lab_view(state.clone())
}

#[tauri::command(async)]
pub fn lab_undo_list(app: AppHandle, state: State<LabState>) -> Result<Vec<UndoRecord>, String> {
    let mut l = read_undo(&app, &state);
    l.reverse();
    Ok(l)
}

#[derive(Serialize)]
pub struct Undone {
    message: String,
    warnings: Vec<String>,
}

#[tauri::command(async)]
pub fn lab_undo(app: AppHandle, state: State<LabState>, game: State<AppState>, tuning_state: State<TuningState>, id: u64) -> Result<Undone, String> {
    let mut list = read_undo(&app, &state);
    let rec = list.iter().find(|r| r.id == id).cloned().ok_or("Nothing to undo with that number.")?;
    if rec.undone {
        return Err("That was already undone.".into());
    }
    let (target, in_career) = game_target(&game)?;
    let out = match &rec.data {
        UndoData::Numbers { before, backup } => {
            let unknown = apply::undo_numbers(before);
            tuning_state.set_preset(None);
            tuning_state.save()?;
            let warnings = if unknown.is_empty() { Vec::new() } else { vec![format!("{} old number(s) are no longer known.", unknown.len())] };
            Undone { message: format!("The game's numbers are back as they were (also kept as \"{backup}\")."), warnings }
        }
        UndoData::Tactic { undo, target: t } => {
            if target.as_deref() != Some(t.as_str()) || !in_career {
                return Err("Open the career this was done in to undo it.".into());
            }
            super::with_career(&game, |_, career, _| apply::undo_tactic(career, undo))?;
            super::saves::save_current(&game)?;
            Undone { message: format!("\"{}\" is undone.", undo.name), warnings: Vec::new() }
        }
        UndoData::Players { undo, target: t } => {
            if target.as_deref() != Some(t.as_str()) {
                return Err("Open the career or database this was done in to undo it.".into());
            }
            let (done, skipped) = {
                let mut w = game.world.write().map_err(|e| e.to_string())?;
                let world = w.as_mut().ok_or("No world is open.")?;
                apply::undo_players(world, undo)
            };
            save_game(&game, in_career)?;
            let _ = refresh_world(&state, &game);
            Undone { message: format!("{done} player(s) are back as they were."), warnings: skipped }
        }
    };
    if let Some(r) = list.iter_mut().find(|r| r.id == id) {
        r.undone = true;
    }
    write_undo(&app, &state, &list)?;
    Ok(out)
}
