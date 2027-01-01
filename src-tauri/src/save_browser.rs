//! Read-only title-screen previews and deletion of saves selected in the browser.
use std::path::{Path, PathBuf};

use fsw_core::{career::view, db, summary};
use serde::Serialize;
use tauri::{Manager, State};

use crate::{saves, AppState, Loaded};

fn listed_path(app: &tauri::AppHandle, requested: &str) -> Result<PathBuf, String> {
    let listed = crate::list_saves(app.clone())?.into_iter().any(|save| save.path == requested || save.slots.iter().any(|slot| slot.path == requested));
    if !listed {
        return Err("That saved game is no longer available. Refresh the list and try again.".into());
    }
    Ok(PathBuf::from(requested))
}

#[derive(Serialize)]
pub(crate) struct SavePreview {
    snapshot: Loaded,
    size_bytes: u64,
    saved_at: u64,
    world_seed: String,
}

#[derive(Serialize)]
pub(crate) struct CachedSavePreview {
    snapshot: serde_json::Value,
    size_bytes: u64,
    saved_at: u64,
    world_seed: String,
}

#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum PreviewOut {
    Live(SavePreview),
    Cached(CachedSavePreview),
}

fn read_preview(path: &Path) -> Result<SavePreview, String> {
    let metadata = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let (world, career) = db::load_career(path).map_err(|e| e.to_string())?;
    Ok(SavePreview {
        world_seed: world.meta.seed.to_string(),
        snapshot: Loaded { summary: summary::summarize(&world), career: career.as_ref().map(|c| view::header(&world, c)) },
        size_bytes: metadata.len(),
        saved_at: metadata.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0),
    })
}

fn read_preview_fast(path: &Path) -> Result<PreviewOut, String> {
    let metadata = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let mtime = metadata.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    let saved_at = mtime.map(|d| d.as_secs()).unwrap_or(0);
    if let Some(nanos) = mtime.map(|d| d.as_nanos()) {
        if let Some(cached) = saves::read_meta(path).and_then(|m| m.preview) {
            if cached.version == saves::PREVIEW_VERSION && cached.file_size == metadata.len() && cached.file_mtime_nanos == nanos {
                return Ok(PreviewOut::Cached(CachedSavePreview {
                    snapshot: cached.snapshot,
                    size_bytes: metadata.len(),
                    saved_at,
                    world_seed: cached.world_seed,
                }));
            }
        }
    }
    read_preview(path).map(PreviewOut::Live)
}

#[tauri::command(async)]
pub(crate) async fn preview_save(app: tauri::AppHandle, path: String) -> Result<PreviewOut, String> {
    // Database reads run off the UI thread and never replace the running world,
    // set the current slot, run career setup, or write to the file.
    tauri::async_runtime::spawn_blocking(move || {
        let path = listed_path(&app, &path)?;
        read_preview_fast(&path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(async)]
pub(crate) fn delete_save(
    app: tauri::AppHandle,
    state: State<AppState>,
    save_state: State<saves::SaveState>,
    path: String,
) -> Result<Vec<crate::SaveInfo>, String> {
    let path = listed_path(&app, &path)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let mut world = state.world.write().map_err(|e| e.to_string())?;
    let mut career = state.career.write().map_err(|e| e.to_string())?;
    let mut career_path = state.career_path.lock().map_err(|e| e.to_string())?;
    let mut world_path = state.world_path.lock().map_err(|e| e.to_string())?;
    let current = career_path.as_deref().or(world_path.as_deref());
    if crate::save_delete::delete(&root, &path, current)? {
        // Prevent exit autosave or the editor from recreating a deleted save.
        *career_path = None;
        *world_path = None;
        *world = None;
        *career = None;
        *state.live.lock().map_err(|e| e.to_string())? = None;
        *save_state.last_auto.lock().map_err(|e| e.to_string())? = None;
    }
    crate::list_saves(app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fsw_core::{career, generate, Pack};
    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_file(self.0.with_extension("json"));
        }
    }
    fn fixture() -> Fixture {
        Fixture(std::env::temp_dir().join(format!(
            "fsw-preview-{}-{}.fsw",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        )))
    }
    #[test]
    fn preview_reads_world_and_career_without_changing_files() {
        let f = fixture();
        let mut world = generate(&Pack::standard(), 1793894379609936600);
        db::save_world(&f.0, &world).unwrap();
        let before = std::fs::read(&f.0).unwrap();
        let preview = read_preview(&f.0).unwrap();
        assert!(preview.snapshot.career.is_none());
        assert_eq!(preview.world_seed, "1793894379609936600");
        assert_eq!(preview.size_bytes, before.len() as u64);
        assert_eq!(preview.snapshot.summary.clubs, world.clubs.len());
        assert_eq!(std::fs::read(&f.0).unwrap(), before);
        let club = world.clubs.iter().find(|c| world.competition(c.competition_id).is_some_and(|l| l.playable)).unwrap().id;
        let career = career::new_career(&mut world, club, career::Seat::club(true, true)).unwrap();
        db::save_career(&f.0, &world, &career).unwrap();
        let before = std::fs::read(&f.0).unwrap();
        let header = read_preview(&f.0).unwrap().snapshot.career.unwrap();
        assert_eq!(header.club_id, club);
        assert_eq!(header.date, career.date);
        assert_eq!(header.season, career.season.year);
        assert_eq!(std::fs::read(&f.0).unwrap(), before);
    }
    #[test]
    fn missing_and_damaged_previews_do_not_create_or_write_files() {
        let f = fixture();
        assert!(read_preview(&f.0).is_err());
        assert!(!f.0.exists());
        std::fs::write(&f.0, b"damaged save").unwrap();
        assert!(read_preview(&f.0).is_err());
        assert_eq!(std::fs::read(&f.0).unwrap(), b"damaged save");
    }
    #[test]
    fn cached_sidecar_preview_matches_live_and_invalidates_on_change() {
        let f = fixture();
        let mut world = generate(&Pack::england(), 4242);
        let club = world.clubs.iter().find(|c| world.competition(c.competition_id).is_some_and(|l| l.playable)).unwrap().id;
        let career = career::new_career(&mut world, club, career::Seat::club(false, true)).unwrap();
        saves::write(&f.0, &world, &career, "Sidecar test", false).unwrap();

        let before = std::fs::read(&f.0).unwrap();
        let fast = read_preview_fast(&f.0).unwrap();
        assert!(matches!(fast, PreviewOut::Cached(_)), "sidecar preview should hit cache");
        let live = read_preview(&f.0).unwrap();
        assert_eq!(
            serde_json::to_value(&fast).unwrap(),
            serde_json::to_value(&live).unwrap(),
            "cached preview JSON must match live preview"
        );
        assert_eq!(std::fs::read(&f.0).unwrap(), before, "preview must remain read-only");

        // Deleting the sidecar falls back cleanly to live SQLite read without recreating the sidecar.
        let sidecar = f.0.with_extension("json");
        std::fs::remove_file(&sidecar).unwrap();
        let fallback = read_preview_fast(&f.0).unwrap();
        assert!(matches!(fallback, PreviewOut::Live(_)), "missing sidecar should fall back to live");
        assert!(!sidecar.exists(), "read_preview_fast must not write sidecar files");
    }
}

