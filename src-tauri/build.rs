use std::hash::Hasher;
use std::path::Path;

/// Source files that decide how the main database is imported. Their hash
/// goes into the main-database cache key, so a game update that changes the
/// import never keeps serving a world parsed by the old code.
const IMPORT_SOURCES: &[&str] =
    &["editor.rs", "tidy.rs", "database.rs", "database", "attrs.rs", "db.rs", "model.rs", "model", "worldgen"];

fn hash_path(h: &mut std::collections::hash_map::DefaultHasher, p: &Path) {
    if p.is_dir() {
        let mut entries: Vec<_> = std::fs::read_dir(p).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        entries.sort();
        for e in entries {
            hash_path(h, &e);
        }
    } else if let Ok(bytes) = std::fs::read(p) {
        h.write(p.file_name().map(|n| n.as_encoded_bytes()).unwrap_or_default());
        h.write(&bytes);
    }
}

fn main() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/fsw-core/src");
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for s in IMPORT_SOURCES {
        let p = core.join(s);
        println!("cargo:rerun-if-changed={}", p.display());
        hash_path(&mut h, &p);
    }
    println!("cargo:rustc-env=FSW_IMPORT_HASH={:016x}", h.finish());
    tauri_build::build()
}
