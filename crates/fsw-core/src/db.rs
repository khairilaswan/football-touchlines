//! SQLite save files.
//!
//! Each entity table keeps a few indexed columns for queries plus the full
//! entity as JSON in `data`, so the schema stays small while the model grows.

use std::path::Path;

use rusqlite::{params, Connection};
use serde::{de::DeserializeOwned, Serialize};

use crate::model::*;

/// The save format this build writes. Raise it only together with an
/// [`Upgrade`] that brings every older save up to it.
pub const SCHEMA_VERSION: u32 = 1;

/// One step that brings saves up by one format version while they load.
///
/// Loading never writes to the file: each stored record is read as JSON,
/// passed through every step newer than the save, and only then parsed, so
/// a save of the current version pays nothing. The next save is written in
/// the current format.
pub struct Upgrade {
    /// The version a save has after this step.
    pub to: u32,
    /// Changes one stored record in place. `kind` is where it was stored:
    /// a table such as "players" or "clubs", "career", "history" or "meta".
    pub record: fn(kind: &str, record: &mut serde_json::Value),
}

/// Every upgrade step, oldest first. When the format changes: raise
/// [`SCHEMA_VERSION`], add a step with `to` set to it, and add a save made by
/// the old build to `tests/fixtures/saves/` so the step is tested for good.
pub const UPGRADES: &[Upgrade] = &[];

/// The steps a save of `version` needs, oldest first.
fn steps_for(version: u32) -> Result<Vec<&'static Upgrade>, DbError> {
    if version > SCHEMA_VERSION {
        return Err(DbError::TooNew { found: version, reads: SCHEMA_VERSION });
    }
    let steps: Vec<&'static Upgrade> = UPGRADES.iter().filter(|u| u.to > version && u.to <= SCHEMA_VERSION).collect();
    // Every version between the save and this build needs its own step.
    let covered = steps.iter().map(|u| u.to).eq(version + 1..=SCHEMA_VERSION);
    if !covered {
        return Err(DbError::Schema { found: version, expected: SCHEMA_VERSION });
    }
    Ok(steps)
}

/// Parses one stored record, upgrading it first when the save is older.
fn parse<T: DeserializeOwned>(text: &str, kind: &str, steps: &[&Upgrade]) -> Result<T, DbError> {
    if steps.is_empty() {
        return Ok(serde_json::from_str(text)?);
    }
    let mut v: serde_json::Value = serde_json::from_str(text)?;
    for s in steps {
        (s.record)(kind, &mut v);
    }
    Ok(serde_json::from_value(v)?)
}

/// Parses a stored pack (a JSON list of records), upgrading each record.
fn parse_many<T: DeserializeOwned>(text: &str, kind: &str, steps: &[&Upgrade]) -> Result<Vec<T>, DbError> {
    if steps.is_empty() {
        return Ok(serde_json::from_str(text)?);
    }
    let list: Vec<serde_json::Value> = serde_json::from_str(text)?;
    list.into_iter()
        .map(|mut v| {
            for s in steps {
                (s.record)(kind, &mut v);
            }
            Ok(serde_json::from_value(v)?)
        })
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("data error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("this save uses format {found} and this version of the game has no way to bring it up to format {expected}")]
    Schema { found: u32, expected: u32 },
    #[error("this save was made by a newer version of the game (save format {found}, this version reads up to {reads}). Update the game to load it")]
    TooNew { found: u32, reads: u32 },
    #[error("save file is missing its world metadata")]
    MissingMeta,
}

const SCHEMA: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE nations (code TEXT PRIMARY KEY, name TEXT NOT NULL, data TEXT);
CREATE TABLE regions (id INTEGER PRIMARY KEY, name TEXT NOT NULL, data TEXT NOT NULL);
CREATE TABLE cities (id INTEGER PRIMARY KEY, name TEXT NOT NULL, nation TEXT NOT NULL, data TEXT NOT NULL);
CREATE TABLE associations (id INTEGER PRIMARY KEY, name TEXT NOT NULL, data TEXT NOT NULL);
CREATE TABLE competitions (id INTEGER PRIMARY KEY, key TEXT NOT NULL, name TEXT NOT NULL, kind TEXT NOT NULL, tier INTEGER, data TEXT NOT NULL);
CREATE TABLE clubs (id INTEGER PRIMARY KEY, name TEXT NOT NULL, town TEXT NOT NULL, region TEXT NOT NULL, tier INTEGER NOT NULL, competition_id INTEGER NOT NULL, reputation INTEGER NOT NULL, data TEXT NOT NULL);
CREATE TABLE stadiums (id INTEGER PRIMARY KEY, name TEXT NOT NULL, capacity INTEGER NOT NULL, data TEXT NOT NULL);
CREATE TABLE players (id INTEGER PRIMARY KEY, first_name TEXT NOT NULL, last_name TEXT NOT NULL, nationality TEXT NOT NULL, club_id INTEGER, position TEXT NOT NULL, ability INTEGER NOT NULL, value INTEGER NOT NULL, data TEXT NOT NULL);
CREATE INDEX players_club ON players(club_id);
CREATE TABLE staff (id INTEGER PRIMARY KEY, first_name TEXT NOT NULL, last_name TEXT NOT NULL, club_id INTEGER, role TEXT NOT NULL, data TEXT NOT NULL);
CREATE INDEX staff_club ON staff(club_id);
CREATE TABLE owners (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE referees (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE agencies (id INTEGER PRIMARY KEY, name TEXT NOT NULL, data TEXT NOT NULL);
CREATE TABLE agents (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE media_outlets (id INTEGER PRIMARY KEY, name TEXT NOT NULL, data TEXT NOT NULL);
CREATE TABLE journalists (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE career (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
";

// ------------------------------------------------------------ writing
//
// Saves keep each kind of record in compressed packs of `PACK` records
// (`packs` table: kind, number, zstd-compressed JSON array). Old saves keep
// one JSON row per record in the kind's own table; they still load (see
// `load_table`), and the tables are still created so old readers find them.
//
// Writing over a file this session wrote before only rewrites the packs
// that changed since (see `Written`): a day's autosave rewrites a few packs,
// not the whole world. Records are turned into JSON and compressed on all
// cores.

/// Records per pack: big enough to compress well, small enough that a
/// changed record rewrites little.
const PACK: usize = 256;

/// How hard to squeeze: fast, about a tenth of the size.
const LEVEL: i32 = 3;

const PACKS_TABLE: &str = "CREATE TABLE IF NOT EXISTS packs (kind TEXT NOT NULL, n INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY (kind, n));";

fn pack(json: &str) -> Vec<u8> {
    zstd::bulk::compress(json.as_bytes(), LEVEL).unwrap_or_else(|_| json.as_bytes().to_vec())
}

/// Stored text: compressed JSON or plain JSON text (older saves).
fn unpack(v: rusqlite::types::ValueRef<'_>) -> Result<String, DbError> {
    use rusqlite::types::ValueRef;
    match v {
        ValueRef::Text(t) => Ok(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => {
            let raw = zstd::stream::decode_all(b).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
            Ok(String::from_utf8(raw).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?)
        }
        _ => Ok(String::new()),
    }
}

/// One pack of records as JSON.
struct Pack {
    kind: &'static str,
    n: usize,
    json: String,
}

fn packs_of<T: Serialize + Sync>(kind: &'static str, items: &[T]) -> Result<Vec<Pack>, DbError> {
    let chunks: Vec<&[T]> = items.chunks(PACK).collect();
    crate::par::map(&chunks, 2, |c| serde_json::to_string(c)).into_iter().enumerate().map(|(n, j)| Ok(Pack { kind, n, json: j? })).collect()
}

/// Every record of a world, in packs.
fn world_packs(world: &World) -> Result<Vec<Pack>, DbError> {
    let mut out = Vec::new();
    out.extend(packs_of("nations", &world.nations)?);
    out.extend(packs_of("regions", &world.regions)?);
    out.extend(packs_of("associations", &world.associations)?);
    out.extend(packs_of("cities", &world.cities)?);
    out.extend(packs_of("competitions", &world.competitions)?);
    out.extend(packs_of("clubs", &world.clubs)?);
    out.extend(packs_of("stadiums", &world.stadiums)?);
    out.extend(packs_of("players", &world.players)?);
    out.extend(packs_of("staff", &world.staff)?);
    out.extend(packs_of("owners", &world.owners)?);
    out.extend(packs_of("referees", &world.referees)?);
    out.extend(packs_of("agencies", &world.agencies)?);
    out.extend(packs_of("agents", &world.agents)?);
    out.extend(packs_of("media_outlets", &world.media_outlets)?);
    out.extend(packs_of("journalists", &world.journalists)?);
    // A real-data world's history: one record, unchanged after the start,
    // so later saves keep its pack as written.
    if world.has_history() {
        out.extend(packs_of("history", std::slice::from_ref(&world.history_ref()))?);
    }
    Ok(out)
}

fn hash_of(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// What this session last wrote to a file: a hash of every pack, and the
/// file's size and time afterwards (any other change to the file and the
/// next save writes it whole again).
#[derive(Default, Clone)]
struct Written {
    stamp: (u64, u128),
    packs: std::collections::HashMap<(&'static str, usize), u64>,
    meta: u64,
    career: u64,
}

static WRITTEN: std::sync::Mutex<Option<std::collections::HashMap<std::path::PathBuf, Written>>> = std::sync::Mutex::new(None);

fn stamp(path: &Path) -> Option<(u64, u128)> {
    let m = std::fs::metadata(path).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((m.len(), t))
}

/// How the last save went (for the speed report).
#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct SaveReport {
    /// Packs written (all of them on a full write).
    pub written: usize,
    /// Packs left as they were.
    pub kept: usize,
    pub full: bool,
}

static LAST: std::sync::Mutex<SaveReport> = std::sync::Mutex::new(SaveReport { written: 0, kept: 0, full: true });

pub fn last_report() -> SaveReport {
    LAST.lock().map(|r| *r).unwrap_or_default()
}

/// Writes a world (and a career) to `path`: whole, or only what changed
/// when this session wrote the file before.
fn write(path: &Path, world: &World, career: Option<&crate::career::Career>) -> Result<(), DbError> {
    let (packs, meta) = crate::par::join(
        || world_packs(world),
        || -> Result<(String, Option<String>), DbError> { Ok((serde_json::to_string(&world.meta)?, career.map(serde_json::to_string).transpose()?)) },
    );
    let (packs, (meta, career_json)) = (packs?, meta?);
    let hashes: Vec<u64> = crate::par::map(&packs, 2, |p| hash_of(&p.json));
    let key = path.to_path_buf();
    let before: Option<Written> = {
        let guard = WRITTEN.lock().map_err(|_| DbError::MissingMeta)?;
        guard.as_ref().and_then(|m| m.get(&key).cloned()).filter(|w| stamp(path) == Some(w.stamp))
    };
    let mut now = Written { meta: hash_of(&meta), career: career_json.as_deref().map(hash_of).unwrap_or(0), ..Default::default() };
    for (p, h) in packs.iter().zip(&hashes) {
        now.packs.insert((p.kind, p.n), *h);
    }
    let changed: Vec<usize> = match &before {
        Some(b) => (0..packs.len()).filter(|&i| b.packs.get(&(packs[i].kind, packs[i].n)) != Some(&hashes[i])).collect(),
        None => (0..packs.len()).collect(),
    };
    let career_changed = before.as_ref().is_none_or(|b| b.career != now.career);
    let (blobs, career_blob) =
        crate::par::join(|| crate::par::map(&changed, 2, |&i| pack(&packs[i].json)), || career_json.as_deref().filter(|_| career_changed).map(pack));
    let put = |tx: &rusqlite::Transaction<'_>| -> Result<(), DbError> {
        let mut stmt = tx.prepare("INSERT OR REPLACE INTO packs (kind, n, data) VALUES (?1, ?2, ?3)")?;
        for (i, blob) in changed.iter().zip(&blobs) {
            stmt.execute(params![packs[*i].kind, packs[*i].n as i64, blob])?;
        }
        Ok(())
    };
    if let Some(b) = &before {
        // Over our own last save: a transaction in place (SQLite keeps the
        // file whole if anything fails part-way).
        let mut conn = Connection::open(path)?;
        let tx = conn.transaction()?;
        if b.meta != now.meta {
            tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES ('world', ?1)", params![meta])?;
        }
        put(&tx)?;
        // Packs past the end of a kind that shrank.
        for (kind, n) in b.packs.keys().filter(|k| !now.packs.contains_key(*k)) {
            tx.execute("DELETE FROM packs WHERE kind = ?1 AND n = ?2", params![kind, *n as i64])?;
        }
        if let Some(blob) = &career_blob {
            tx.execute("INSERT OR REPLACE INTO career (id, data) VALUES (1, ?1)", params![blob])?;
        }
        tx.commit()?;
    } else {
        // A new file: written whole beside the old one, then swapped in, so a
        // failed save never destroys the last good one.
        let tmp = path.with_extension("fsw.tmp");
        if tmp.exists() {
            std::fs::remove_file(&tmp).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        }
        {
            let mut conn = Connection::open(&tmp)?;
            let tx = conn.transaction()?;
            tx.execute_batch(SCHEMA)?;
            tx.execute_batch(PACKS_TABLE)?;
            tx.execute("INSERT INTO meta (key, value) VALUES ('schema_version', ?1), ('world', ?2)", params![SCHEMA_VERSION.to_string(), meta])?;
            put(&tx)?;
            if let Some(blob) = &career_blob {
                tx.execute("INSERT INTO career (id, data) VALUES (1, ?1)", params![blob])?;
            }
            tx.commit()?;
        }
        std::fs::rename(&tmp, path).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    }
    if let Ok(mut r) = LAST.lock() {
        *r = SaveReport { written: changed.len(), kept: packs.len() - changed.len(), full: before.is_none() };
    }
    now.stamp = stamp(path).unwrap_or_default();
    if let Ok(mut guard) = WRITTEN.lock() {
        let map = guard.get_or_insert_with(Default::default);
        // A handful of files at most (main save, slots, autosaves).
        if map.len() > 12 && !map.contains_key(&key) {
            map.clear();
        }
        map.insert(key, now);
    }
    Ok(())
}

/// Write a world to a new save file, replacing any file at `path`.
pub fn save_world(path: &Path, world: &World) -> Result<(), DbError> {
    forget(path);
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    }
    write(path, world, None)?;
    forget(path);
    Ok(())
}

/// Drops what this session knows of a file (the next save writes it whole).
pub fn forget(path: &Path) {
    if let Ok(mut guard) = WRITTEN.lock() {
        if let Some(m) = guard.as_mut() {
            m.remove(path);
        }
    }
}

fn parse_packs<T: DeserializeOwned + Send>(raw: &[Vec<u8>], table: &str, steps: &[&Upgrade]) -> Result<Vec<T>, DbError> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let parts: Vec<Result<Vec<T>, DbError>> = crate::par::map(raw, 2, |b| {
        let text = unpack(rusqlite::types::ValueRef::Blob(b))?;
        parse_many::<T>(&text, table, steps)
    });
    let mut out = Vec::with_capacity(raw.len() * PACK);
    for p in parts {
        out.extend(p?);
    }
    Ok(out)
}

/// One kind of record from an older unpacked save (one row per record in its own table).
fn load_table_unpacked<T: DeserializeOwned + Send>(conn: &Connection, table: &str, steps: &[&Upgrade]) -> Result<Vec<T>, DbError> {
    let mut stmt = conn.prepare(&format!("SELECT data FROM {table} ORDER BY id"))?;
    let mut rows = stmt.query([])?;
    let mut raw: Vec<String> = Vec::new();
    while let Some(row) = rows.next()? {
        raw.push(unpack(row.get_ref(0)?)?);
    }
    crate::par::map(&raw, 64, |j| parse::<T>(j, table, steps)).into_iter().collect()
}

/// Raw stored value from a single-row column (compressed blob or legacy JSON text).
enum RawCell {
    Text(String),
    Blob(Vec<u8>),
    Empty,
}

impl RawCell {
    fn from_value_ref(v: rusqlite::types::ValueRef<'_>) -> Self {
        use rusqlite::types::ValueRef;
        match v {
            ValueRef::Text(t) => RawCell::Text(String::from_utf8_lossy(t).into_owned()),
            ValueRef::Blob(b) => RawCell::Blob(b.to_vec()),
            _ => RawCell::Empty,
        }
    }

    fn unpack(self) -> Result<String, DbError> {
        match self {
            RawCell::Text(s) => Ok(s),
            RawCell::Blob(b) => unpack(rusqlite::types::ValueRef::Blob(&b)),
            RawCell::Empty => Ok(String::new()),
        }
    }
}

fn read_all_packs(conn: &Connection) -> Result<std::collections::HashMap<String, Vec<Vec<u8>>>, DbError> {
    let mut stmt = conn.prepare("SELECT kind, data FROM packs ORDER BY kind, n")?;
    let mut rows = stmt.query([])?;
    let mut by_kind: std::collections::HashMap<String, Vec<Vec<u8>>> = std::collections::HashMap::new();
    while let Some(row) = rows.next()? {
        let kind: String = row.get(0)?;
        let data: Vec<u8> = row.get(1)?;
        by_kind.entry(kind).or_default().push(data);
    }
    Ok(by_kind)
}

fn decode_packed_world(
    meta: WorldMeta,
    mut packs: std::collections::HashMap<String, Vec<Vec<u8>>>,
    steps: &[&Upgrade],
) -> Result<World, DbError> {
    let mut take = |kind: &str| packs.remove(kind).unwrap_or_default();
    let nations_raw = take("nations");
    let regions_raw = take("regions");
    let cities_raw = take("cities");
    let associations_raw = take("associations");
    let competitions_raw = take("competitions");
    let clubs_raw = take("clubs");
    let stadiums_raw = take("stadiums");
    let players_raw = take("players");
    let staff_raw = take("staff");
    let owners_raw = take("owners");
    let referees_raw = take("referees");
    let agencies_raw = take("agencies");
    let agents_raw = take("agents");
    let media_outlets_raw = take("media_outlets");
    let journalists_raw = take("journalists");
    let history_raw = take("history");

    let (players_and_staff, rest) = crate::par::join(
        || -> Result<(Vec<Player>, Vec<Staff>), DbError> {
            let (players, staff) = crate::par::join(
                || parse_packs::<Player>(&players_raw, "players", steps),
                || parse_packs::<Staff>(&staff_raw, "staff", steps),
            );
            Ok((players?, staff?))
        },
        || -> Result<_, DbError> {
            let nations = parse_packs::<Nation>(&nations_raw, "nations", steps)?;
            let regions = parse_packs::<Region>(&regions_raw, "regions", steps)?;
            let cities = parse_packs::<City>(&cities_raw, "cities", steps)?;
            let associations = parse_packs::<Association>(&associations_raw, "associations", steps)?;
            let competitions = parse_packs::<Competition>(&competitions_raw, "competitions", steps)?;
            let clubs = parse_packs::<Club>(&clubs_raw, "clubs", steps)?;
            let stadiums = parse_packs::<Stadium>(&stadiums_raw, "stadiums", steps)?;
            let owners = parse_packs::<Owner>(&owners_raw, "owners", steps)?;
            let referees = parse_packs::<Referee>(&referees_raw, "referees", steps)?;
            let agencies = parse_packs::<Agency>(&agencies_raw, "agencies", steps)?;
            let agents = parse_packs::<Agent>(&agents_raw, "agents", steps)?;
            let media_outlets = parse_packs::<MediaOutlet>(&media_outlets_raw, "media_outlets", steps)?;
            let journalists = parse_packs::<Journalist>(&journalists_raw, "journalists", steps)?;
            let history = parse_packs::<HistoryOwned>(&history_raw, "history", steps)?.pop();
            Ok((nations, regions, cities, associations, competitions, clubs, stadiums, owners, referees, agencies, agents, media_outlets, journalists, history))
        },
    );
    let (players, staff) = players_and_staff?;
    let (nations, regions, cities, associations, competitions, clubs, stadiums, owners, referees, agencies, agents, media_outlets, journalists, history) = rest?;
    let mut world = World {
        meta,
        nations,
        competitions,
        clubs,
        stadiums,
        players,
        staff,
        owners,
        referees,
        agencies,
        agents,
        media_outlets,
        journalists,
        regions,
        cities,
        associations,
        player_history: Default::default(),
        staff_history: Default::default(),
        transfer_history: Vec::new(),
        competition_history: Default::default(),
        club_records: Default::default(),
        past_awards: Vec::new(),
        future_transfers: Vec::new(),
        active_clauses: Default::default(),
        starting_injuries: Vec::new(),
        starting_bans: Vec::new(),
        starting_sanctions: Vec::new(),
        youth_competitions: Vec::new(),
    };
    if let Some(h) = history {
        world.set_history(h);
    }
    crate::attrs::fill_world(&mut world);
    crate::database::fill_world(&mut world);
    Ok(world)
}

fn load_unpacked_world(conn: &Connection, meta: WorldMeta, steps: &[&Upgrade]) -> Result<World, DbError> {
    let has_table = |name: &str| -> Result<bool, DbError> {
        Ok(conn.query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", params![name], |r| r.get::<_, i64>(0))? > 0)
    };
    // Saves from before the expanded database keep only code and name.
    let nations = match conn.prepare("SELECT code, name, data FROM nations ORDER BY rowid") {
        Ok(mut stmt) => {
            let rows = stmt.query_map([], |r| {
                let data = match r.get_ref(2)? {
                    rusqlite::types::ValueRef::Null => None,
                    v => Some(unpack(v).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?),
                };
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, data))
            })?;
            let mut out = Vec::new();
            for row in rows {
                let (code, name, data) = row?;
                out.push(match data {
                    Some(d) => serde_json::from_str(&d)?,
                    None => Nation { code, name, id: 0, record: Default::default() },
                });
            }
            out
        }
        Err(_) => {
            let mut stmt = conn.prepare("SELECT code, name FROM nations ORDER BY rowid")?;
            let rows = stmt.query_map([], |r| Ok(Nation { code: r.get(0)?, name: r.get(1)?, id: 0, record: Default::default() }))?;
            rows.collect::<Result<Vec<_>, _>>()?
        }
    };
    let regions = if has_table("regions")? { load_table_unpacked(conn, "regions", steps)? } else { Vec::new() };
    let cities = if has_table("cities")? { load_table_unpacked(conn, "cities", steps)? } else { Vec::new() };
    let associations = if has_table("associations")? { load_table_unpacked(conn, "associations", steps)? } else { Vec::new() };
    let mut world = World {
        meta,
        nations,
        competitions: load_table_unpacked(conn, "competitions", steps)?,
        clubs: load_table_unpacked(conn, "clubs", steps)?,
        stadiums: load_table_unpacked(conn, "stadiums", steps)?,
        players: load_table_unpacked(conn, "players", steps)?,
        staff: load_table_unpacked(conn, "staff", steps)?,
        owners: load_table_unpacked(conn, "owners", steps)?,
        referees: load_table_unpacked(conn, "referees", steps)?,
        agencies: load_table_unpacked(conn, "agencies", steps)?,
        agents: load_table_unpacked(conn, "agents", steps)?,
        media_outlets: load_table_unpacked(conn, "media_outlets", steps)?,
        journalists: load_table_unpacked(conn, "journalists", steps)?,
        regions,
        cities,
        associations,
        player_history: Default::default(),
        staff_history: Default::default(),
        transfer_history: Vec::new(),
        competition_history: Default::default(),
        club_records: Default::default(),
        past_awards: Vec::new(),
        future_transfers: Vec::new(),
        active_clauses: Default::default(),
        starting_injuries: Vec::new(),
        starting_bans: Vec::new(),
        starting_sanctions: Vec::new(),
        youth_competitions: Vec::new(),
    };
    crate::attrs::fill_world(&mut world);
    crate::database::fill_world(&mut world);
    Ok(world)
}

fn read_header(conn: &Connection) -> Result<(Vec<&'static Upgrade>, WorldMeta, bool, bool), DbError> {
    let mut version_raw: Option<String> = None;
    let mut world_raw: Option<String> = None;
    {
        let mut stmt = conn.prepare("SELECT key, value FROM meta WHERE key IN ('schema_version', 'world')")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let val: String = row.get(1)?;
            if key == "schema_version" {
                version_raw = Some(val);
            } else if key == "world" {
                world_raw = Some(val);
            }
        }
    }
    let version: u32 = version_raw.and_then(|v| v.parse().ok()).ok_or(DbError::MissingMeta)?;
    let steps = steps_for(version)?;
    let meta: WorldMeta = parse(&world_raw.ok_or(DbError::MissingMeta)?, "meta", &steps)?;
    let mut packed = false;
    let mut has_career = false;
    {
        let mut stmt = conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ('packs', 'career')")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            if name == "packs" {
                packed = true;
            } else if name == "career" {
                has_career = true;
            }
        }
    }
    Ok((steps, meta, packed, has_career))
}

fn read_career_raw(conn: &Connection) -> Result<Option<RawCell>, DbError> {
    let mut stmt = conn.prepare("SELECT data FROM career WHERE id = 1")?;
    let mut rows = stmt.query([])?;
    Ok(match rows.next()? {
        Some(row) => Some(RawCell::from_value_ref(row.get_ref(0)?)),
        None => None,
    })
}

/// Write a world with a running career. The career is one JSON document.
/// Writing over a file this session saved before only writes what changed.
pub fn save_career(path: &Path, world: &World, career: &crate::career::Career) -> Result<(), DbError> {
    write(path, world, Some(career))
}

/// Read a save file and its career, if it has one.
pub fn load_career(path: &Path) -> Result<(World, Option<crate::career::Career>), DbError> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let (steps, meta, packed, has_career) = read_header(&conn)?;
    let career_raw = if has_career { read_career_raw(&conn)? } else { None };
    if packed {
        let packs = read_all_packs(&conn)?;
        drop(conn);
        let (world, career) = crate::par::join(
            || decode_packed_world(meta, packs, &steps),
            || -> Result<Option<crate::career::Career>, DbError> {
                match career_raw {
                    Some(raw) => Ok(Some(parse(&raw.unpack()?, "career", &steps)?)),
                    None => Ok(None),
                }
            },
        );
        return Ok((world?, career?));
    }
    let world = load_unpacked_world(&conn, meta, &steps)?;
    drop(conn);
    let career = match career_raw {
        Some(raw) => Some(parse(&raw.unpack()?, "career", &steps)?),
        None => None,
    };
    Ok((world, career))
}

/// Read a whole world back from a save file.
pub fn load_world(path: &Path) -> Result<World, DbError> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let (steps, meta, packed, _) = read_header(&conn)?;
    if packed {
        let packs = read_all_packs(&conn)?;
        drop(conn);
        return decode_packed_world(meta, packs, &steps);
    }
    load_unpacked_world(&conn, meta, &steps)
}
