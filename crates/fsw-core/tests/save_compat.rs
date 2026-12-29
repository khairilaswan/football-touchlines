//! Saves keep working across game updates.
//!
//! `tests/fixtures/saves/` holds saves made by earlier builds. Every one must
//! still load. Before each public release, freeze one save from that build:
//!
//! ```sh
//! FSW_FREEZE_SAVE=1 cargo test -p fsw-core --test save_compat -- --ignored freeze_a_save_from_this_build
//! ```

use std::path::PathBuf;

use fsw_core::career::{self, Seat, Stop};
use fsw_core::db::{self, DbError, SCHEMA_VERSION, UPGRADES};
use fsw_core::{generate, Pack};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/saves")
}

#[test]
fn every_format_version_has_an_upgrade_step() {
    let tos: Vec<u32> = UPGRADES.iter().map(|u| u.to).collect();
    let want: Vec<u32> = (2..=SCHEMA_VERSION).collect();
    assert_eq!(tos, want, "each SCHEMA_VERSION above 1 needs exactly one Upgrade, oldest first");
}

#[test]
fn a_save_from_a_newer_build_is_refused_with_a_clear_message() {
    let dir = std::env::temp_dir().join(format!("fsw-compat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("newer.fsw");
    let _ = std::fs::remove_file(&path);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);").unwrap();
        conn.execute("INSERT INTO meta (key, value) VALUES ('schema_version', ?1), ('world', '{}')", [(SCHEMA_VERSION + 1).to_string()]).unwrap();
    }
    let err = db::load_world(&path).unwrap_err();
    assert!(matches!(err, DbError::TooNew { .. }), "{err}");
    assert!(err.to_string().contains("newer version"), "{err}");
    let err = db::load_career(&path).unwrap_err();
    assert!(matches!(err, DbError::TooNew { .. }), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}

/// The training seasons every rollover writes are keyed by club id inside a
/// flattened record, which serde cannot read back without help: every save made
/// after the first season end refused to load.
#[test]
fn a_save_with_homegrown_training_seasons_loads_again() {
    let dir = std::env::temp_dir().join(format!("fsw-homegrown-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rolled.fsw");
    let mut world = generate(&Pack::england(), 7);
    let club = world.clubs[0].id;
    let career = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    for p in world.players.iter_mut().filter(|p| p.club_id.is_some()) {
        p.record.club_training_seasons.insert(p.club_id.unwrap(), 2);
        p.record.nation_training_seasons.insert("ENG".into(), 2);
    }
    let trained = |w: &fsw_core::model::World| -> Vec<_> {
        w.players.iter().map(|p| (p.id, p.record.club_training_seasons.clone(), p.record.nation_training_seasons.clone())).collect()
    };
    let before = trained(&world);
    db::save_career(&path, &world, &career).unwrap();
    db::forget(&path);
    let (loaded, back) = db::load_career(&path).expect("the save loads");
    assert!(back.is_some());
    assert_eq!(trained(&loaded), before);
    db::load_world(&path).expect("the world loads on its own");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn saves_from_earlier_builds_still_load() {
    let Ok(entries) = std::fs::read_dir(fixtures()) else { return };
    let mut n = 0;
    for e in entries.flatten() {
        let path = e.path();
        if path.extension().is_some_and(|x| x == "fsw") {
            let (world, career) = db::load_career(&path).unwrap_or_else(|err| panic!("{} no longer loads: {err}", path.display()));
            assert!(!world.clubs.is_empty(), "{} lost its clubs", path.display());
            assert!(career.is_some(), "{} lost its career", path.display());
            n += 1;
        }
    }
    eprintln!("{n} frozen saves load");
}

/// Writes a small career save from this build into the fixtures. Run by hand
/// before a release (see the top of this file); it does nothing otherwise.
#[test]
#[ignore]
fn freeze_a_save_from_this_build() {
    if std::env::var("FSW_FREEZE_SAVE").is_err() {
        return;
    }
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    for _ in 0..3 {
        if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
        }
    }
    std::fs::create_dir_all(fixtures()).unwrap();
    let path = fixtures().join(format!("format-{SCHEMA_VERSION}-{}.fsw", env!("CARGO_PKG_VERSION")));
    db::save_career(&path, &world, &c).unwrap();
    eprintln!("froze {}", path.display());
}
