//! File deletion for the title screen. Only files inside the app's save folders
//! are accepted; a career's main file owns its named slots and autosaves.
use std::path::Path;

pub(crate) fn delete(root: &Path, requested: &Path, current: Option<&Path>) -> Result<bool, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let path = requested.canonicalize().map_err(|e| e.to_string())?;
    let careers = root.join("careers");
    let worlds = root.join("worlds");
    let parent = path.parent().ok_or("Invalid save path.")?;
    if path.extension().is_none_or(|ext| ext != "fsw") || !path.is_file() {
        return Err("Choose a saved game file.".into());
    }
    let whole_career = parent == careers;
    let slot = parent.parent() == Some(careers.as_path()) && parent.file_name().is_some_and(|name| careers.join(name).with_extension("fsw").is_file());
    if !whole_career && parent != worlds && !slot {
        return Err("That file is outside the saved games folders.".into());
    }

    let mut files = Vec::new();
    let mut slot_dir = None;
    if whole_career {
        let dir = path.with_extension("");
        if dir.exists() {
            // Do not follow a linked folder or recursively remove arbitrary data.
            if std::fs::symlink_metadata(&dir).map_err(|e| e.to_string())?.file_type().is_symlink()
                || dir.canonicalize().map_err(|e| e.to_string())?.parent() != Some(careers.as_path())
            {
                return Err("The career's save folder is outside the saved games folder.".into());
            }
            for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                let file = entry.path();
                // Saves, their labels, and what a crash can leave behind
                // (a half-written temp file or a SQLite journal).
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let leftover = [".fsw.tmp", ".fsw.tmp-journal", ".json.tmp", ".fsw-journal", ".fsw-wal", ".fsw-shm"].iter().any(|s| name.ends_with(s));
                if !entry.file_type().map_err(|e| e.to_string())?.is_file()
                    || !(file.extension().is_some_and(|ext| ext == "fsw" || ext == "json") || leftover)
                {
                    return Err("The career folder contains an unexpected file; no saves were deleted.".into());
                }
                files.push(file);
            }
            slot_dir = Some(dir);
        }
    }
    let meta = path.with_extension("json");
    if meta.exists() {
        if !std::fs::symlink_metadata(&meta).map_err(|e| e.to_string())?.is_file() {
            return Err("Invalid save metadata file.".into());
        }
        files.push(meta);
    }
    files.push(path);
    let current = current.and_then(|p| p.canonicalize().ok());
    let deleted_current = current.is_some_and(|p| files.contains(&p));
    for file in files {
        std::fs::remove_file(file).map_err(|e| format!("Could not delete saved game: {e}"))?;
    }
    if let Some(dir) = slot_dir {
        std::fs::remove_dir(dir).map_err(|e| e.to_string())?;
    }
    Ok(deleted_current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!(
                "fsw-delete-{}-{}",
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
            ));
            std::fs::create_dir_all(dir.join("careers/test")).unwrap();
            std::fs::create_dir_all(dir.join("worlds")).unwrap();
            Self(dir)
        }
        fn file(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, "test").unwrap();
            path
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            // This fixture owns this unique temporary directory only.
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }
    #[test]
    fn career_removes_all_slots_and_metadata_but_keeps_other_games() {
        let f = Fixture::new();
        let main = f.file("careers/test.fsw");
        f.file("careers/test.json");
        let current = f.file("careers/test/slot-one.fsw");
        f.file("careers/test/slot-one.json");
        f.file("careers/test/auto-1.fsw");
        let other = f.file("careers/other.fsw");
        let world = f.file("worlds/world.fsw");
        assert!(delete(&f.0, &main, Some(&current)).unwrap());
        assert!(!main.exists());
        assert!(!f.0.join("careers/test").exists());
        assert!(!f.0.join("careers/test.json").exists());
        assert!(other.exists() && world.exists());
    }
    #[test]
    fn individual_slot_keeps_main_and_autosaves() {
        let f = Fixture::new();
        let main = f.file("careers/test.fsw");
        let slot = f.file("careers/test/slot-one.fsw");
        let meta = f.file("careers/test/slot-one.json");
        let auto = f.file("careers/test/auto-1.fsw");
        assert!(!delete(&f.0, &slot, Some(&main)).unwrap());
        assert!(!slot.exists() && !meta.exists());
        assert!(main.exists() && auto.exists());
    }
    #[test]
    fn world_and_legacy_save_without_metadata_can_be_deleted() {
        let f = Fixture::new();
        let world = f.file("worlds/world.fsw");
        assert!(delete(&f.0, &world, Some(&world)).unwrap());
        let main = f.file("careers/test.fsw");
        assert!(!delete(&f.0, &main, None).unwrap());
        assert!(!world.exists() && !main.exists());
    }
    #[test]
    fn invalid_paths_and_unexpected_folder_contents_are_preserved() {
        let f = Fixture::new();
        let outside = f.file("outside.fsw");
        assert!(delete(&f.0, &outside, None).is_err());
        let main = f.file("careers/test.fsw");
        let unknown = f.file("careers/test/notes.txt");
        assert!(delete(&f.0, &main, None).is_err());
        assert!(outside.exists() && main.exists() && unknown.exists());
    }
}
