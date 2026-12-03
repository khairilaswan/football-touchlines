//! The studio's browser: find players, staff and clubs by name, club,
//! league and nationality, and draw pictures for many of them in one go.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

use fsw_ai::images::{Phase, Quality};
use fsw_core::model::{CompetitionKind, Id};
use fsw_core::studio::{self, Target};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager, State};

use super::{brand_for, context, dir_for, dir_lock, face_ref, keep_drawn, load, make_picture, make_picture_with, now, thumb_url, Brand, One, StudioJob, StudioState, CANCELLED, MAX_UPLOAD};
use crate::portraits::PortraitState;
use crate::AppState;

/// Most rows one search returns.
const MAX_ROWS: usize = 200;
/// Most pictures one bulk run draws.
const MAX_BULK: usize = 400;

#[derive(Serialize)]
pub struct Named {
    id: Id,
    name: String,
    /// Clubs: their league. Leagues: their nation's name.
    parent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    league: Option<Id>,
}

#[derive(Serialize)]
pub struct NationOpt {
    code: String,
    name: String,
}

#[derive(Serialize)]
pub struct Filters {
    leagues: Vec<Named>,
    clubs: Vec<Named>,
    nations: Vec<NationOpt>,
}

/// The lists the browser's filters pick from.
#[tauri::command(async)]
pub fn studio_filters(app: State<AppState>) -> Result<Filters, String> {
    let w = app.world.lock().map_err(|e| e.to_string())?;
    let world = w.as_ref().ok_or("No world is loaded")?;
    let mut leagues: Vec<_> = world.competitions.iter().filter(|c| c.kind == CompetitionKind::League).collect();
    leagues.sort_by_key(|c| (c.nation.clone(), c.tier.unwrap_or(9), c.name.clone()));
    let league_name = |id: Id| world.competition(id).map(|c| c.name.clone()).unwrap_or_default();
    let mut clubs: Vec<Named> =
        world.clubs.iter().map(|c| Named { id: c.id, name: c.name.clone(), parent: league_name(c.competition_id), league: Some(c.competition_id) }).collect();
    clubs.sort_by(|a, b| a.name.cmp(&b.name));
    let codes: BTreeSet<&str> =
        world.players.iter().map(|p| p.person.nationality.as_str()).chain(world.staff.iter().map(|s| s.person.nationality.as_str())).collect();
    let mut nations: Vec<NationOpt> =
        codes.into_iter().filter(|c| !c.is_empty()).map(|c| NationOpt { code: c.to_string(), name: world.nation_name(c) }).collect();
    nations.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Filters {
        leagues: leagues.iter().map(|c| Named { id: c.id, name: c.name.clone(), parent: world.nation_name(&c.nation), league: None }).collect(),
        clubs,
        nations,
    })
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    Players,
    Staff,
    Clubs,
}

#[derive(Deserialize)]
pub struct Search {
    who: Who,
    #[serde(default)]
    text: String,
    club: Option<Id>,
    league: Option<Id>,
    nation: Option<String>,
    /// Optional art coverage filter: None = all, Some(true) = has art, Some(false) = missing art.
    #[serde(default)]
    has_art: Option<bool>,
}

#[derive(Serialize)]
pub struct Row {
    target: Target,
    name: String,
    /// "Camden United · ST", or a club's league.
    detail: String,
    nation: String,
    /// The chosen profile picture or crest, as a `studio://` URL.
    thumb: Option<String>,
    /// How many pictures they already have.
    pictures: usize,
}

#[derive(Serialize)]
pub struct Found {
    rows: Vec<Row>,
    /// Matches after the `has_art` filter, even past the rows shown.
    total: usize,
    /// Total matches before the `has_art` filter, for coverage display.
    total_all: usize,
    /// How many of `total_all` already have at least one picture.
    with_art: usize,
}

fn folded(s: &str) -> String {
    s.to_lowercase()
}

/// Finds players, staff or clubs. Every word typed must appear in the name.
#[tauri::command(async)]
pub fn studio_search(p: State<PortraitState>, app: State<AppState>, search: Search) -> Result<Found, String> {
    let w = app.world.lock().map_err(|e| e.to_string())?;
    let world = w.as_ref().ok_or("No world is loaded")?;
    let words: Vec<String> = folded(&search.text).split_whitespace().map(str::to_string).collect();
    let named = |name: &str| {
        let n = folded(name);
        words.iter().all(|w| n.contains(w.as_str()))
    };
    let league_of = |club: Option<Id>| club.and_then(|c| world.club(c)).map(|c| c.competition_id);
    let club_ok = |club: Option<Id>| search.club.is_none_or(|want| club == Some(want)) && search.league.is_none_or(|want| league_of(club) == Some(want));
    let nation_ok = |code: &str| search.nation.as_deref().is_none_or(|n| n.is_empty() || n == code);
    let club_name = |club: Option<Id>| club.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "No club".into());
    let mut found: Vec<(Target, String, String, String)> = match search.who {
        Who::Players => world
            .players
            .iter()
            .filter(|x| named(&x.person.full_name()) && club_ok(x.club_id) && nation_ok(&x.person.nationality))
            .map(|x| {
                (Target::Player(x.id), x.person.full_name(), format!("{} · {:?}", club_name(x.club_id), x.position), world.nation_name(&x.person.nationality))
            })
            .collect(),
        Who::Staff => world
            .staff
            .iter()
            .filter(|x| named(&x.person.full_name()) && club_ok(x.club_id) && nation_ok(&x.person.nationality))
            .map(|x| {
                (Target::Staff(x.id), x.person.full_name(), format!("{} · {}", club_name(x.club_id), x.role.title()), world.nation_name(&x.person.nationality))
            })
            .collect(),
        Who::Clubs => world
            .clubs
            .iter()
            .filter(|c| {
                named(&c.name) && search.club.is_none_or(|id| id == c.id) && search.league.is_none_or(|l| l == c.competition_id) && nation_ok(&c.nation)
            })
            .map(|c| {
                (
                    Target::Club(c.id),
                    c.name.clone(),
                    world.competition(c.competition_id).map(|x| x.name.clone()).unwrap_or_default(),
                    world.nation_name(&c.nation),
                )
            })
            .collect(),
    };
    found.sort_by(|a, b| a.1.cmp(&b.1));
    let total_all = found.len();
    let seed = world.meta.seed;
    drop(w);

    let studio_root = p.cache_dir(seed).join("studio");
    let mut existing_dirs: std::collections::HashSet<String> = std::collections::HashSet::new();
    if let Ok(entries) = std::fs::read_dir(&studio_root) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                existing_dirs.insert(name.to_string());
            }
        }
    }

    let mut with_art = 0usize;
    let mut total = 0usize;
    let mut rows = Vec::with_capacity(MAX_ROWS.min(total_all));
    for (target, name, detail, nation) in found {
        let tkey = target.key();
        let has_dir = existing_dirs.contains(&tkey);
        let (pictures, thumb) = if has_dir {
            let dir = studio_root.join(&tkey);
            let lib = load(&dir);
            let slot = if target.is_club() { "crest" } else { "face" };
            let thumb = lib.chosen(slot).and_then(|pic| thumb_url(&dir, seed, target, &pic.id));
            (lib.pictures.len(), thumb)
        } else {
            (0, None)
        };
        let covered = pictures > 0;
        if covered {
            with_art += 1;
        }
        if let Some(want) = search.has_art {
            if covered != want {
                continue;
            }
        }
        total += 1;
        if rows.len() < MAX_ROWS {
            rows.push(Row { target, name, detail, nation, thumb, pictures });
        }
    }
    Ok(Found { rows, total, total_all, with_art })
}

#[derive(Serialize)]
pub struct KindOpt {
    key: String,
    label: String,
}

/// The kinds of picture the browser can draw for players, staff or clubs.
#[tauri::command(async)]
pub fn studio_kinds(app: State<AppState>, who: Who) -> Result<Vec<KindOpt>, String> {
    let w = app.world.lock().map_err(|e| e.to_string())?;
    let world = w.as_ref().ok_or("No world is loaded")?;
    let sample = match who {
        Who::Players => Target::Player(world.players.first().map(|x| x.id).unwrap_or_default()),
        Who::Staff => Target::Staff(world.staff.first().map(|x| x.id).unwrap_or_default()),
        Who::Clubs => {
            // Facilities differ a little between clubs: offer every kind any club has.
            let mut seen = BTreeMap::new();
            for c in &world.clubs {
                for pr in studio::presets(Target::Club(c.id)) {
                    seen.entry(pr.key.clone()).or_insert(pr.label);
                }
            }
            let order: Vec<String> = studio::presets(Target::Club(world.clubs.first().map(|c| c.id).unwrap_or_default())).into_iter().map(|p| p.key).collect();
            let mut out: Vec<KindOpt> = order.iter().filter_map(|k| seen.remove(k).map(|label| KindOpt { key: k.clone(), label })).collect();
            out.extend(seen.into_iter().map(|(key, label)| KindOpt { key, label }));
            return Ok(out);
        }
    };
    Ok(studio::presets(sample).into_iter().map(|p| KindOpt { key: p.key, label: p.label }).collect())
}

#[derive(Deserialize)]
pub struct Bulk {
    targets: Vec<Target>,
    kinds: Vec<String>,
    quality: Option<Quality>,
    style: Option<String>,
    /// Leave out pictures they already have one of.
    #[serde(default = "yes")]
    skip_done: bool,
}

fn yes() -> bool {
    true
}

#[derive(Serialize)]
pub struct BulkPlan {
    /// Pictures that will be drawn.
    count: usize,
    /// Left out because they already have one.
    skipped: usize,
    /// More than one run draws; the rest were left out.
    capped: usize,
}

/// What a bulk run would draw, without drawing it.
fn plan(p: &PortraitState, app: &AppState, b: &Bulk) -> Result<(Vec<(Target, String)>, BulkPlan), String> {
    let seed = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        w.as_ref().ok_or("No world is loaded")?.meta.seed
    };
    let mut todo = Vec::new();
    let mut skipped = 0;
    for &t in &b.targets {
        let presets = studio::presets(t);
        let lib = if b.skip_done { Some(load(&dir_for(p, seed, t))) } else { None };
        for k in &b.kinds {
            if !presets.iter().any(|x| &x.key == k) {
                continue;
            }
            if lib.as_ref().is_some_and(|l| l.pictures.iter().any(|x| &x.kind == k)) {
                skipped += 1;
                continue;
            }
            todo.push((t, k.clone()));
        }
    }
    let capped = todo.len().saturating_sub(MAX_BULK);
    todo.truncate(MAX_BULK);
    let count = todo.len();
    Ok((todo, BulkPlan { count, skipped, capped }))
}

/// Counts what a bulk run would draw, for the confirm button.
#[tauri::command(async)]
pub fn studio_bulk_plan(p: State<PortraitState>, app: State<AppState>, bulk: Bulk) -> Result<BulkPlan, String> {
    plan(&p, &app, &bulk).map(|x| x.1)
}

/// Draws many pictures, one after another, in the background. The corner
/// card shows each one; Cancel stops the run. Each person's profile
/// picture is used as their reference when the engine takes one.
#[tauri::command(async)]
pub fn studio_bulk(handle: tauri::AppHandle, p: State<PortraitState>, app: State<AppState>, s: State<StudioState>, bulk: Bulk) -> Result<BulkPlan, String> {
    // Acquire the render permit synchronously BEFORE spawning to eliminate the TOCTOU race.
    let busy = s.claim_owned().map_err(|_| "The studio is already drawing a picture. Start the run when it is done.".to_string())?;
    let orig_seed = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        w.as_ref().ok_or("No world is loaded")?.meta.seed
    };
    let (todo, summary) = plan(&p, &app, &bulk)?;
    if todo.is_empty() {
        return Ok(summary);
    }
    let config = p.config();
    let quality = bulk.quality.unwrap_or(config.quality);
    let style = bulk.style.unwrap_or_else(|| config.style.clone());
    let style_obj = studio::style(&style);
    tauri::async_runtime::spawn(async move {
        let _busy = busy;
        let p = handle.state::<PortraitState>();
        let app = handle.state::<AppState>();
        let s = handle.state::<StudioState>();
        let total = todo.len() as u32;
        let (mut made, mut failed, mut in_a_row) = (0u32, 0u32, 0u32);
        let mut last_err: Option<String> = None;
        for (i, (target, kind)) in todo.into_iter().enumerate() {
            if s.cancel.load(Ordering::SeqCst) {
                break;
            }
            let Ok(ctx) = context(&app, target) else { continue };
            // Stop cleanly if the player switched to a different world mid-batch.
            if ctx.seed != orig_seed {
                break;
            }
            let pr = {
                let (Ok(w), Ok(c)) = (app.world.lock(), app.career.lock()) else { break };
                let Some(world) = w.as_ref() else { break };
                let have = load(&dir_for(&p, ctx.seed, target)).pictures.iter().filter(|x| x.kind == kind).count() as u32;
                studio::prompt(world, c.as_ref(), target, &kind, &style, "", have)
            };
            let Some(pr) = pr else { continue };
            let what = studio::presets(target).into_iter().find(|x| x.key == kind).map(|x| x.label).unwrap_or_else(|| "Picture".into());
            let one = One { target, name: &ctx.name, what: &what, kind: &kind, picture: i as u32 + 1, pictures: total };
            let brand = match brand_for(&p, &app, &config, ctx.seed, target, &kind) {
                Ok(b) => b,
                Err(e) => {
                    failed += 1;
                    in_a_row += 1;
                    last_err = Some(e);
                    if in_a_row >= 3 {
                        break;
                    }
                    continue;
                }
            };
            let res = match &brand {
                Some(Brand::Kit { png, refs: false, .. }) => keep_drawn(&p, ctx.seed, &one, png, &pr),
                Some(Brand::Kit { png, prompt, refs: true }) => {
                    let mut full_prompt = prompt.clone();
                    if style_obj.key != "photo" {
                        full_prompt.push_str(&format!(" {}.", style_obj.words));
                    }
                    make_picture_with(&handle, &p, &s, &config, ctx.seed, quality, &one, pr.clone(), full_prompt, vec![png.clone()], i as u32).await
                }
                Some(Brand::Scene { logos, words }) => {
                    let prompt = format!("{}{words}", pr.prompt);
                    make_picture_with(&handle, &p, &s, &config, ctx.seed, quality, &one, pr.clone(), prompt, logos.clone(), i as u32).await
                }
                None => {
                    let face = face_ref(&p, &config, ctx.seed, target);
                    make_picture(&handle, &p, &s, &config, ctx.seed, quality, &one, pr, face.as_deref(), i as u32).await
                }
            };
            match res {
                Ok(_) => {
                    made += 1;
                    in_a_row = 0;
                    let _ = handle.emit("studio-changed", target);
                }
                Err(e) if e == CANCELLED => break,
                Err(e) => {
                    failed += 1;
                    in_a_row += 1;
                    last_err = Some(e);
                    // The engine is broken, not one picture: stop rather than fail them all.
                    if in_a_row >= 3 {
                        break;
                    }
                }
            }
        }
        let cancelled = s.cancel.load(Ordering::SeqCst);
        // Set summary directly without emitting a spurious `studio-progress` event right before `studio-done`.
        if let Ok(mut g) = s.job.lock() {
            *g = Some(StudioJob {
                target: Target::User,
                name: if failed > 0 { format!("{made} of {total} drawn, {failed} failed") } else { format!("{made} of {total} drawn") },
                what: "Bulk drawing".into(),
                picture: total,
                pictures: total,
                phase: Phase::Finishing,
                done: 0,
                total: 0,
                eta_secs: None,
                started: now().0,
            });
        }
        let result = if cancelled && made == 0 {
            Err(CANCELLED.to_string())
        } else if made == 0 {
            Err(last_err.unwrap_or_else(|| "Nothing could be drawn.".into()))
        } else {
            Ok(None)
        };
        s.finish(&handle, &result);
    });
    Ok(summary)
}

/// One-click career batch generation presets: Starting XI, Full Squad,
/// Coaching Staff, or All Crests in your league.
#[tauri::command(async)]
pub fn studio_quick_batch(
    handle: tauri::AppHandle,
    p: State<PortraitState>,
    app: State<AppState>,
    s: State<StudioState>,
    preset: String,
    skip_done: Option<bool>,
    quality: Option<Quality>,
    style: Option<String>,
) -> Result<BulkPlan, String> {
    let (targets, kinds) = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        let c = app.career.lock().map_err(|e| e.to_string())?;
        let world = w.as_ref().ok_or("No world is loaded")?;
        let career = c.as_ref().ok_or("No career is active")?;
        let club_id = career.club_id;
        match preset.as_str() {
            "starting_xi" => {
                let ids: Vec<Id> = career
                    .clubs
                    .get(&club_id)
                    .map(|st| st.tactic.lineup.iter().flatten().copied().collect())
                    .unwrap_or_default();
                let list: Vec<Target> = if ids.is_empty() {
                    world.squad(club_id).take(11).map(|pl| Target::Player(pl.id)).collect()
                } else {
                    ids.into_iter().map(Target::Player).collect()
                };
                (list, vec!["portrait".to_string()])
            }
            "full_squad" => (
                world.squad(club_id).map(|pl| Target::Player(pl.id)).collect(),
                vec!["portrait".to_string()],
            ),
            "staff" => (
                world.club_staff(club_id).map(|st| Target::Staff(st.id)).collect(),
                vec!["portrait".to_string()],
            ),
            "league_crests" => {
                let league_id = world.club(club_id).ok_or("No club is active for this career.")?.competition_id;
                let clubs: Vec<Target> = world
                    .clubs
                    .iter()
                    .filter(|cl| cl.competition_id == league_id)
                    .map(|cl| Target::Club(cl.id))
                    .collect();
                (clubs, vec!["crest".to_string()])
            }
            "club_kits" => (
                vec![Target::Club(club_id)],
                vec![
                    "kit_home".to_string(),
                    "kit_away".to_string(),
                    "kit_third".to_string(),
                    "kit_keeper".to_string(),
                    "training_top".to_string(),
                ],
            ),
            "club_brand" => (
                vec![Target::Club(club_id)],
                vec!["crest".to_string(), "stadium".to_string(), "stadium_inside".to_string(), "matchday_poster".to_string()],
            ),
            _ => return Err("Unknown batch preset.".into()),
        }
    };
    let bulk = Bulk {
        targets,
        kinds,
        skip_done: skip_done.unwrap_or(true),
        quality,
        style,
    };
    studio_bulk(handle, p, app, s, bulk)
}

#[derive(Serialize)]
pub struct StorageInfo {
    pub total_bytes: u64,
    pub total_pictures: usize,
    pub starred_pictures: usize,
    pub prunable_drafts: usize,
    pub prunable_bytes: u64,
    pub targets_count: usize,
}

#[derive(Serialize)]
pub struct PruneResult {
    pub removed_pictures: usize,
    pub freed_bytes: u64,
}

fn file_len(path: &std::path::Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// Scans `studio/<world_seed>/` and reports total storage & prunable drafts.
#[tauri::command(async)]
pub fn studio_storage_info(p: State<PortraitState>, app: State<AppState>) -> Result<StorageInfo, String> {
    let seed = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        w.as_ref().ok_or("No world is loaded")?.meta.seed
    };
    let root = p.dir.join("studio").join(seed.to_string());
    let mut info = StorageInfo {
        total_bytes: 0,
        total_pictures: 0,
        starred_pictures: 0,
        prunable_drafts: 0,
        prunable_bytes: 0,
        targets_count: 0,
    };
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Ok(info);
    };
    for ent in entries.flatten() {
        let dir = ent.path();
        if !dir.is_dir() {
            continue;
        }
        let lib = load(&dir);
        if lib.pictures.is_empty() {
            continue;
        }
        info.targets_count += 1;
        let chosen_ids: BTreeSet<&str> = lib.chosen.values().map(|s| s.as_str()).collect();
        for pic in &lib.pictures {
            let sz = file_len(&dir.join(format!("{}.png", pic.id))) + file_len(&dir.join(format!("{}.thumb.png", pic.id)));
            info.total_bytes += sz;
            info.total_pictures += 1;
            if pic.favourite {
                info.starred_pictures += 1;
            }
            if !pic.favourite && !chosen_ids.contains(pic.id.as_str()) {
                info.prunable_drafts += 1;
                info.prunable_bytes += sz;
            }
        }
    }
    Ok(info)
}

/// Deletes all unstarred, non-chosen draft pictures for the current world.
#[tauri::command(async)]
pub fn studio_prune_drafts(handle: tauri::AppHandle, p: State<PortraitState>, app: State<AppState>) -> Result<PruneResult, String> {
    let seed = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        w.as_ref().ok_or("No world is loaded")?.meta.seed
    };
    let root = p.dir.join("studio").join(seed.to_string());
    let mut removed_pictures = 0usize;
    let mut freed_bytes = 0u64;
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Ok(PruneResult { removed_pictures, freed_bytes });
    };
    for ent in entries.flatten() {
        let dir = ent.path();
        if !dir.is_dir() {
            continue;
        }
        let lock = dir_lock(&dir);
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut lib = load(&dir);
        if lib.pictures.is_empty() {
            continue;
        }
        let chosen_ids: BTreeSet<String> = lib.chosen.values().cloned().collect();
        let mut keep_pics = Vec::with_capacity(lib.pictures.len());
        let mut to_remove: Vec<String> = Vec::new();
        for pic in lib.pictures.drain(..) {
            if !pic.favourite && !chosen_ids.contains(&pic.id) {
                to_remove.push(pic.id);
            } else {
                keep_pics.push(pic);
            }
        }
        if to_remove.is_empty() {
            lib.pictures = keep_pics;
            continue;
        }
        lib.pictures = keep_pics;
        // Persist updated library.json BEFORE unlinking files so a write error never leaves dangling refs.
        if super::store(&dir, &lib).is_ok() {
            for id in to_remove {
                let p1 = dir.join(format!("{id}.png"));
                let p2 = dir.join(format!("{id}.thumb.png"));
                freed_bytes += file_len(&p1) + file_len(&p2);
                let _ = std::fs::remove_file(&p1);
                let _ = std::fs::remove_file(&p2);
                removed_pictures += 1;
            }
        }
    }
    if removed_pictures > 0 {
        let _ = handle.emit("studio-changed", ());
    }
    Ok(PruneResult { removed_pictures, freed_bytes })
}

#[derive(Deserialize)]
pub struct BulkImportItem {
    pub filename: String,
    pub data_url: String,
}

#[derive(Serialize)]
pub struct BulkImportResult {
    pub imported: usize,
    pub skipped: usize,
    pub details: Vec<String>,
}

fn norm_key(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Bulk Facepack / Logopack importer: matches uploaded filenames against
/// player names/IDs, staff names/IDs, and club names/codes in the world.
#[tauri::command(async)]
pub fn studio_bulk_import(
    handle: tauri::AppHandle,
    p: State<PortraitState>,
    app: State<AppState>,
    items: Vec<BulkImportItem>,
    mode: String,
) -> Result<BulkImportResult, String> {
    let (seed, lookup) = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        let world = w.as_ref().ok_or("No world is loaded")?;
        let mut map: BTreeMap<String, (Target, &'static str, String)> = BTreeMap::new();
        if mode == "crests" || mode == "auto" {
            for c in &world.clubs {
                map.entry(norm_key(&c.name)).or_insert((Target::Club(c.id), "crest", c.name.clone()));
                map.entry(format!("club{}", c.id)).or_insert((Target::Club(c.id), "crest", c.name.clone()));
                if !c.code.is_empty() {
                    map.entry(norm_key(&c.code)).or_insert((Target::Club(c.id), "crest", c.name.clone()));
                }
                if !c.short_name.is_empty() {
                    map.entry(norm_key(&c.short_name)).or_insert((Target::Club(c.id), "crest", c.name.clone()));
                }
                if mode == "crests" {
                    map.entry(c.id.to_string()).or_insert((Target::Club(c.id), "crest", c.name.clone()));
                }
            }
        }
        if mode == "faces" || mode == "auto" {
            for pl in &world.players {
                let full = pl.person.full_name();
                map.entry(norm_key(&full)).or_insert((Target::Player(pl.id), "portrait", full.clone()));
                map.entry(format!("player{}", pl.id)).or_insert((Target::Player(pl.id), "portrait", full.clone()));
                // Support bare numeric IDs (e.g. `42.png`) in both `faces` and `auto` mode.
                map.entry(pl.id.to_string()).or_insert((Target::Player(pl.id), "portrait", full.clone()));
            }
            for st in &world.staff {
                let full = st.person.full_name();
                map.entry(norm_key(&full)).or_insert((Target::Staff(st.id), "portrait", full.clone()));
                map.entry(format!("staff{}", st.id)).or_insert((Target::Staff(st.id), "portrait", full.clone()));
            }
        }
        (world.meta.seed, map)
    };
    let mut imported = 0usize;
    let mut skipped = 0usize;
    let mut details = Vec::new();
    for (idx, item) in items.into_iter().enumerate() {
        let stem = std::path::Path::new(&item.filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&item.filename);
        let key = norm_key(stem);
        let Some(&(target, kind, ref matched_name)) = lookup.get(&key) else {
            skipped += 1;
            if details.len() < 30 {
                details.push(format!("Skipped '{}' (no matching name/ID)", item.filename));
            }
            continue;
        };
        let Ok(bytes) = super::decode_data_url(&item.data_url) else {
            skipped += 1;
            if details.len() < 30 {
                details.push(format!("Skipped '{}' (unreadable file)", item.filename));
            }
            continue;
        };
        if bytes.len() > MAX_UPLOAD {
            skipped += 1;
            if details.len() < 30 {
                details.push(format!("Skipped '{}' (over 25 MB)", item.filename));
            }
            continue;
        }
        let (secs, ms) = now();
        let pic = fsw_core::studio::Picture {
            id: studio::new_id(ms.wrapping_add(idx as u128), &format!("pack{idx}")),
            kind: kind.to_string(),
            source: fsw_core::studio::Source::Uploaded,
            prompt: String::new(),
            model: "pack_import".into(),
            seed: 0,
            width: 0,
            height: 0,
            created: secs,
            parent: None,
            focus: if target.is_club() { (50, 50) } else { (50, 35) },
            favourite: true,
        };
        let dir = dir_for(&p, seed, target);
        if let Ok(saved) = super::keep(&dir, target, &bytes, pic) {
            let slot = if kind == "crest" { "crest" } else { "face" };
            let lock = dir_lock(&dir);
            let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut lib = load(&dir);
            lib.chosen.insert(slot.to_string(), saved.id);
            let _ = super::store(&dir, &lib);
            imported += 1;
            if details.len() < 30 {
                details.push(format!("Imported '{}' → {} ({slot})", item.filename, matched_name));
            }
        } else {
            skipped += 1;
            if details.len() < 30 {
                details.push(format!("Skipped '{}' (invalid image)", item.filename));
            }
        }
    }
    if imported > 0 {
        let _ = handle.emit("studio-changed", ());
    }
    Ok(BulkImportResult { imported, skipped, details })
}

