//! Saved matches: the whole of a match the manager wants to keep, with its
//! 2D recording, commentary notes, statistics and line-ups, written next to
//! the career's save files so it can be watched again at any time.
//!
//! The recording of a match is too big to live in the career save (several
//! megabytes), so each saved match is its own compressed file, with a small
//! info file beside it for the list.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Career, PlayedMatch};
use crate::date::Date;
use crate::model::{Id, World};

/// What the list shows about a saved match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedInfo {
    pub id: String,
    pub title: String,
    pub date: Date,
    pub fixture_id: u32,
    pub competition: String,
    pub round: String,
    pub home: String,
    pub away: String,
    pub home_id: Id,
    pub away_id: Id,
    pub home_goals: u8,
    pub away_goals: u8,
    /// The full 2D recording is in the file (always, for matches saved
    /// from this version on).
    pub has_replay: bool,
    /// Size of the file on disk.
    pub bytes: u64,
}

/// One saved match, as it is read back.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedMatch {
    pub info: SavedInfo,
    pub played: PlayedMatch,
}

const EXT: &str = "fswm";

fn info_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

fn data_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.{EXT}"))
}

/// Only letters, digits and dashes, so an id can never leave the folder.
fn clean(id: &str) -> Result<&str, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("not a saved match".into());
    }
    Ok(id)
}

/// Saves the match just played (still in memory) into `dir`.
pub fn save_last(dir: &Path, world: &World, career: &Career, title: Option<String>) -> Result<SavedInfo, String> {
    let played = career.last_match.as_ref().ok_or("There is no match to save yet: play one first.")?;
    save(dir, world, played, title)
}

/// Saves a played match into `dir`. Saving the same match again replaces it.
pub fn save(dir: &Path, world: &World, played: &PlayedMatch, title: Option<String>) -> Result<SavedInfo, String> {
    let f = &played.fixture;
    let o = &played.outcome;
    let competition = world.competition(f.competition_id).map(|c| c.name.clone()).unwrap_or_else(|| "Friendly".into());
    let id = format!("{}-{}", f.date, f.id);
    let default_title = format!("{} {}-{} {}", played.home.name, o.home_goals, o.away_goals, played.away.name);
    let title = title.map(|t| t.trim().chars().take(80).collect::<String>()).filter(|t| !t.is_empty()).unwrap_or(default_title);
    let mut info = SavedInfo {
        id: id.clone(),
        title,
        date: f.date,
        fixture_id: f.id,
        competition,
        round: f.round_name.clone(),
        home: played.home.name.clone(),
        away: played.away.name.clone(),
        home_id: f.home,
        away_id: f.away,
        home_goals: o.home_goals,
        away_goals: o.away_goals,
        has_replay: o.replay.is_some(),
        bytes: 0,
    };
    std::fs::create_dir_all(dir).map_err(|e| format!("could not make the saved matches folder: {e}"))?;
    // Stream borrowed data directly into zstd instead of cloning a whole replay.
    #[derive(Serialize)]
    struct SaveRef<'a> {
        info: &'a SavedInfo,
        played: &'a PlayedMatch,
    }
    let mut encoder = zstd::Encoder::new(Vec::new(), 6).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut encoder, &SaveRef { info: &info, played }).map_err(|e| e.to_string())?;
    let z = encoder.finish().map_err(|e| e.to_string())?;
    info.bytes = z.len() as u64;
    std::fs::write(data_path(dir, &id), &z).map_err(|e| format!("could not save the match: {e}"))?;
    std::fs::write(info_path(dir, &id), serde_json::to_vec(&info).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(info)
}

/// Every saved match in `dir`, newest first.
pub fn list(dir: &Path) -> Vec<SavedInfo> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<SavedInfo> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice::<SavedInfo>(&std::fs::read(e.path()).ok()?).ok())
        .filter(|i| data_path(dir, &i.id).exists())
        .collect();
    out.sort_by(|a, b| b.date.cmp(&a.date).then(b.fixture_id.cmp(&a.fixture_id)));
    out
}

/// Reads one saved match back.
pub fn load(dir: &Path, id: &str) -> Result<SavedMatch, String> {
    let id = clean(id)?;
    let file = std::fs::File::open(data_path(dir, id)).map_err(|_| "That saved match is no longer there.".to_string())?;
    let stream = zstd::Decoder::new(file).map_err(|e| e.to_string())?;
    serde_json::from_reader(std::io::BufReader::new(stream)).map_err(|e| format!("could not read the saved match: {e}"))
}

/// Renames a saved match.
pub fn rename(dir: &Path, id: &str, title: &str) -> Result<SavedInfo, String> {
    let id = clean(id)?;
    let path = info_path(dir, id);
    let mut info: SavedInfo = serde_json::from_slice(&std::fs::read(&path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let t: String = title.trim().chars().take(80).collect();
    if !t.is_empty() {
        info.title = t;
    }
    std::fs::write(&path, serde_json::to_vec(&info).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(info)
}

/// Deletes a saved match.
pub fn delete(dir: &Path, id: &str) -> Result<(), String> {
    let id = clean(id)?;
    let _ = std::fs::remove_file(info_path(dir, id));
    std::fs::remove_file(data_path(dir, id)).map_err(|e| e.to_string())
}

/// The match just played: whether it can be saved (it was recorded), its
/// fixture, and its saved id when it is already saved.
pub fn last_state(dir: &Path, career: &Career) -> (bool, Option<u32>, Option<String>) {
    let Some(p) = career.last_match.as_ref() else { return (false, None, None) };
    let id = format!("{}-{}", p.fixture.date, p.fixture.id);
    let saved = data_path(dir, &id).exists().then_some(id);
    (p.outcome.replay.is_some(), Some(p.fixture.id), saved)
}
