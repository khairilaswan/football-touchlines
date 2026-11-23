//! The studio's browser: find players, staff and clubs by name, club,
//! league and nationality, and draw pictures for many of them in one go.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

use fsw_ai::images::{Phase, Quality};
use fsw_core::model::{CompetitionKind, Id};
use fsw_core::studio::{self, Target};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager, State};

use super::{claim, context, dir_for, face_ref, load, make_picture, now, thumb, One, StudioJob, StudioState, CANCELLED};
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
}

#[derive(Serialize)]
pub struct Row {
    target: Target,
    name: String,
    /// "Camden United · ST", or a club's league.
    detail: String,
    nation: String,
    /// The chosen profile picture or crest, small.
    thumb: Option<String>,
    /// How many pictures they already have.
    pictures: usize,
}

#[derive(Serialize)]
pub struct Found {
    rows: Vec<Row>,
    /// Matches in all, even past the rows shown.
    total: usize,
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
    let total = found.len();
    let seed = world.meta.seed;
    drop(w);
    let rows = found
        .into_iter()
        .take(MAX_ROWS)
        .map(|(target, name, detail, nation)| {
            let dir = dir_for(&p, seed, target);
            let lib = load(&dir);
            let slot = if target.is_club() { "crest" } else { "face" };
            let thumb = lib.chosen(slot).and_then(|pic| thumb(&dir, &pic.id));
            Row { target, name, detail, nation, thumb, pictures: lib.pictures.len() }
        })
        .collect();
    Ok(Found { rows, total })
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
    if s.drawing() {
        return Err("The studio is already drawing a picture. Start the run when it is done.".into());
    }
    let (todo, summary) = plan(&p, &app, &bulk)?;
    if todo.is_empty() {
        return Ok(summary);
    }
    let config = p.config();
    let quality = bulk.quality.unwrap_or(config.quality);
    let style = bulk.style.unwrap_or_else(|| config.style.clone());
    tauri::async_runtime::spawn(async move {
        let p = handle.state::<PortraitState>();
        let app = handle.state::<AppState>();
        let s = handle.state::<StudioState>();
        let Ok(_busy) = claim(&s) else { return };
        let total = todo.len() as u32;
        let (mut made, mut failed, mut in_a_row) = (0u32, 0u32, 0u32);
        let mut last_err: Option<String> = None;
        for (i, (target, kind)) in todo.into_iter().enumerate() {
            if s.cancel.load(Ordering::SeqCst) {
                break;
            }
            let Ok(ctx) = context(&app, target) else { continue };
            let pr = {
                let (Ok(w), Ok(c)) = (app.world.lock(), app.career.lock()) else { break };
                let Some(world) = w.as_ref() else { break };
                let have = load(&dir_for(&p, ctx.seed, target)).pictures.iter().filter(|x| x.kind == kind).count() as u32;
                studio::prompt(world, c.as_ref(), target, &kind, &style, "", have)
            };
            let Some(pr) = pr else { continue };
            let what = studio::presets(target).into_iter().find(|x| x.key == kind).map(|x| x.label).unwrap_or_else(|| "Picture".into());
            let face = face_ref(&p, &config, ctx.seed, target);
            let one = One { target, name: &ctx.name, what: &what, kind: &kind, picture: i as u32 + 1, pictures: total };
            match make_picture(&handle, &p, &s, &config, quality, &one, pr, face.as_deref()).await {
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
        // One notice for the whole run.
        s.set(
            &handle,
            Some(StudioJob {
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
            }),
        );
        let result = if made == 0 && cancelled {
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
