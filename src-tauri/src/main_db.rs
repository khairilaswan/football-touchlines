//! Loads the main game database from `main-database26-27.rar`.
//!
//! Updating that single archive in the repository updates the main database:
//! - During development (`pnpm tauri dev`), the local `main-database26-27.rar`
//!   at the repository root is read directly (falling back to GitHub if absent).
//! - In release builds, the app checks the GitHub repository raw URL with an
//!   `ETag` conditional request so updates are picked up automatically without
//!   re-downloading unchanged files, and falls back offline to the cached copy
//!   or the bundled resource.
//!
//! Because the unpacked JSON world pack is large (~193 MB), the imported world
//! is cached as a compressed `.fsw` file keyed by a fast fingerprint of the
//! `.rar` archive. Subsequent new games load from the cache immediately and
//! receive a fresh random seed.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fsw_core::summary::{self, WorldSummary};
use fsw_core::{db, editor};
use tauri::{Manager, State};

use crate::{data_dir, portraits, saves_dir, studio, AppState};

const MAIN_DB_FILENAME: &str = "main-database26-27.rar";
const MAIN_DB_URL: &str =
    "https://raw.githubusercontent.com/khairilaswan/football-touchlines/main/main-database26-27.rar";

const CACHE_FSW_NAME: &str = "main-database26-27.cache.fsw";
const CACHE_SIG_NAME: &str = "main-database26-27.cache.sig";
const ETAG_FILE_NAME: &str = "main-database26-27.etag";

/// Extracts the first `.json` file inside a RAR archive into a UTF-8 string.
pub(crate) fn extract_json_from_rar(rar_path: &Path) -> Result<String, String> {
    let label = rar_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| MAIN_DB_FILENAME.into());
    let owned = rar_path.to_path_buf();
    let mut archive = unrar::Archive::new(&owned)
        .open_for_processing()
        .map_err(|e| format!("Could not open {label}: {e}"))?;

    while let Some(header) = archive
        .read_header()
        .map_err(|e| format!("Could not read archive header in {label}: {e}"))?
    {
        let is_json = header.entry().is_file()
            && header
                .entry()
                .filename
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
        if is_json {
            let (bytes, _rest) = header
                .read()
                .map_err(|e| format!("Could not unpack the JSON world pack from {label}: {e}"))?;
            return String::from_utf8(bytes)
                .map_err(|e| format!("The unpacked database JSON in {label} is not valid UTF-8: {e}"));
        }
        archive = header
            .skip()
            .map_err(|e| format!("Could not skip entry in {label}: {e}"))?;
    }

    Err(format!("No .json world pack was found inside {label}."))
}

/// Candidate local paths where `main-database26-27.rar` may exist on disk.
fn local_candidates(app: &tauri::AppHandle, include_repo_root: bool) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if include_repo_root {
        if let Some(repo_root) = Path::new(env!("CARGO_MANIFEST_DIR")).parent() {
            paths.push(repo_root.join(MAIN_DB_FILENAME));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        paths.push(cwd.join(MAIN_DB_FILENAME));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join(MAIN_DB_FILENAME));
        }
    }
    if let Ok(res) = app.path().resource_dir() {
        paths.push(res.join(MAIN_DB_FILENAME));
        paths.push(res.join("_up_").join(MAIN_DB_FILENAME));
    }
    paths
}

fn find_existing(paths: &[PathBuf]) -> Option<PathBuf> {
    paths.iter().find(|p| p.is_file()).cloned()
}

/// Writes `bytes` to `dest` atomically (via a `.part` sibling) so a failed write
/// never leaves a half-written archive behind.
fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = dest.with_extension("part");
    std::fs::write(&part, bytes).map_err(|e| format!("Could not save database file: {e}"))?;
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&part, dest).map_err(|e| format!("Could not finalize database file: {e}"))
}

/// Checks GitHub for `main-database26-27.rar` using `ETag` caching so unchanged
/// files are not re-downloaded. Returns the cached archive path on success.
async fn sync_from_github(db_dir: &Path) -> Result<PathBuf, String> {
    let cached_rar = db_dir.join(MAIN_DB_FILENAME);
    let etag_path = db_dir.join(ETAG_FILE_NAME);
    let saved_etag = std::fs::read_to_string(&etag_path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| format!("Could not start HTTP client: {e}"))?;

    let mut req = client.get(MAIN_DB_URL).header("User-Agent", "football-simworld");
    if cached_rar.is_file() {
        if let Some(etag) = &saved_etag {
            req = req.header("If-None-Match", etag.as_str());
        }
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Could not reach the main database repository: {e}"))?;

    if resp.status().as_u16() == 304 && cached_rar.is_file() {
        return Ok(cached_rar);
    }

    if !resp.status().is_success() {
        return Err(format!(
            "Could not download {MAIN_DB_FILENAME} (HTTP {}).",
            resp.status()
        ));
    }

    let new_etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Download of {MAIN_DB_FILENAME} was interrupted: {e}"))?;

    write_atomic(&cached_rar, &bytes)?;
    if let Some(etag) = new_etag {
        let _ = std::fs::write(&etag_path, etag);
    }
    Ok(cached_rar)
}

/// Resolves the path to `main-database26-27.rar`.
async fn resolve_main_db_rar(app: &tauri::AppHandle, db_dir: &Path) -> Result<PathBuf, String> {
    // In development builds, prefer the local file in the repository root so
    // replacing `main-database26-27.rar` takes effect immediately.
    if cfg!(debug_assertions) {
        if let Some(local) = find_existing(&local_candidates(app, true)) {
            return Ok(local);
        }
    }

    // Check GitHub for the latest copy (fast 304 when unchanged).
    match sync_from_github(db_dir).await {
        Ok(path) => return Ok(path),
        Err(remote_err) => {
            // Offline or GitHub unreachable: fall back to previously downloaded cache,
            // then bundled resource or local file.
            let cached_rar = db_dir.join(MAIN_DB_FILENAME);
            if cached_rar.is_file() {
                return Ok(cached_rar);
            }
            if let Some(local) = find_existing(&local_candidates(app, false)) {
                return Ok(local);
            }
            return Err(format!(
                "Could not load {MAIN_DB_FILENAME}: {remote_err} No local or cached copy was found."
            ));
        }
    }
}

/// Fast content fingerprint (length + mtime + sampled FNV-1a over start, middle
/// and end) so replacing `main-database26-27.rar` always invalidates the cache.
fn file_fingerprint(path: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Could not read metadata for {MAIN_DB_FILENAME}: {e}"))?;
    let len = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| (d.as_secs(), d.subsec_nanos()))
        .unwrap_or((0, 0));

    let mut f = File::open(path).map_err(|e| format!("Could not open {MAIN_DB_FILENAME}: {e}"))?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut buf = vec![0u8; 64 * 1024];
    let offsets = [0u64, len / 2, len.saturating_sub(buf.len() as u64)];
    for offset in offsets {
        f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        for &b in &buf[..n] {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }

    // The import code's own fingerprint (see build.rs) and the save format:
    // after a game update that changes how the pack is read, the old parse
    // is not served again.
    Ok(format!(
        "v2:{len}:{}:{}:{hash:016x}:{}:{}:{}",
        mtime.0,
        mtime.1,
        env!("FSW_IMPORT_HASH"),
        fsw_core::db::SCHEMA_VERSION,
        fsw_core::database::DATABASE_VERSION
    ))
}

/// Loads the main 2026/27 game database from `main-database26-27.rar`, assigns
/// a fresh random seed, saves it as a world save, and makes it the active world.
#[tauri::command(async)]
pub(crate) async fn load_main_database(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    studio_state: State<'_, studio::StudioState>,
    portrait_state: State<'_, portraits::PortraitState>,
) -> Result<WorldSummary, String> {
    if state.career.read().map_err(|e| e.to_string())?.is_some() {
        return Err("Close the career before loading a new world".into());
    }
    studio_state.cancel_now();
    portrait_state.stop_now();

    let db_dir = data_dir(&app, "database")?;
    let rar_path = resolve_main_db_rar(&app, &db_dir).await?;
    let pack = state.pack.clone();
    let saves = saves_dir(&app)?;

    let (world, path, summary) = tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        let sig = file_fingerprint(&rar_path)?;
        let cache_fsw = db_dir.join(CACHE_FSW_NAME);
        let cache_sig = db_dir.join(CACHE_SIG_NAME);

        let cached_world = match std::fs::read_to_string(&cache_sig) {
            Ok(stored) if stored.trim() == sig && cache_fsw.is_file() => db::load_world(&cache_fsw).ok(),
            _ => None,
        };

        let mut world = match cached_world {
            Some(w) => w,
            None => {
                let text = extract_json_from_rar(&rar_path)?;
                let (w, _warnings) = editor::import_json(&text, &pack)?;
                // Cache the parsed world so subsequent new games start quickly.
                // The first game is read back from the cache too, so every
                // game from this pack starts from exactly the same world.
                if db::save_world(&cache_fsw, &w).is_ok() {
                    let _ = std::fs::write(&cache_sig, &sig);
                    db::load_world(&cache_fsw).unwrap_or(w)
                } else {
                    w
                }
            }
        };

        // Every new game from the main database gets a fresh random seed so
        // careers do not replay identical match RNG.
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        world.meta.seed = seed;

        let path = saves.join(format!("world-{seed}.fsw"));
        db::save_world(&path, &world).map_err(|e| e.to_string())?;
        let summary = summary::summarize(&world);
        Ok((world, path, summary))
    })
    .await
    .map_err(|e| e.to_string())??;

    *state.world.write().map_err(|e| e.to_string())? = Some(world);
    *state.world_path.lock().map_err(|e| e.to_string())? = Some(path);
    Ok(summary)
}
