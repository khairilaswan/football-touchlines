//! Lab settings files (`.fswlab`): a saved set-up to load again, share or
//! keep as a test case.
//!
//! Every part is optional, so a file can hold only the numbers, only one
//! side or everything. Players are saved with their name and birth date
//! next to the id: in the same world the id finds them, in another world
//! (a new career, a different database) the name and birth date do. Lab-made
//! players travel inside the file. Loading never trusts a file: the version
//! is checked, unknown numbers are listed and the rest clamped, tactics are
//! validated, and anything that cannot be matched is dropped with a warning.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::side::{self, Extras, SideSetup, SideSource, VIRTUAL_BASE};
use super::watch::Rules;
use super::{Setup, FORMAT};
use crate::career::tactics_lab::shareable;
use crate::date::Date;
use crate::matchsim::MatchConditions;
use crate::model::{Id, Player, World};
use crate::tuning::TuningSet;

/// What the file is about.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct About {
    pub name: String,
    pub description: String,
    pub author: String,
    pub tags: Vec<String>,
    /// Date saved (text, e.g. 2026-11-27).
    pub saved: String,
}

/// The world a file was saved in, to tell whether ids still mean the same players.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WorldRef {
    pub pack: String,
    pub country: String,
    pub seed: u64,
    pub start_date: Option<Date>,
}

impl WorldRef {
    pub fn of(world: &World) -> WorldRef {
        WorldRef { pack: world.meta.pack.clone(), country: world.meta.country.clone(), seed: world.meta.seed, start_date: Some(world.meta.start_date) }
    }

    fn same(&self, world: &World) -> bool {
        *self == WorldRef::of(world)
    }
}

/// A player as a file names him.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerRef {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub born: Option<Date>,
}

/// A club as a file names it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClubRef {
    pub id: Id,
    pub name: String,
}

/// One side in a file: the set-up plus who its ids mean.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SideFile {
    pub setup: SideSetup,
    #[serde(default)]
    pub club: Option<ClubRef>,
    /// Every world player the set-up names.
    #[serde(default)]
    pub players: Vec<PlayerRef>,
}

/// A lab settings file.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LabFile {
    /// File format; also marks the file as a lab file.
    pub fsw_lab: u32,
    #[serde(default)]
    pub about: About,
    #[serde(default)]
    pub world: Option<WorldRef>,
    /// The lab's engine numbers (differences from the defaults).
    #[serde(default)]
    pub numbers: Option<TuningSet>,
    #[serde(default)]
    pub switches: Option<Vec<String>>,
    #[serde(default)]
    pub home: Option<SideFile>,
    #[serde(default)]
    pub away: Option<SideFile>,
    #[serde(default)]
    pub conditions: Option<MatchConditions>,
    /// Run settings as the UI keeps them (count, speed, A/B, sweep...).
    #[serde(default)]
    pub run: Option<serde_json::Value>,
    /// Dashboard layout and widgets as the UI keeps them.
    #[serde(default)]
    pub dashboard: Option<serde_json::Value>,
    /// Bookmark and detector rules.
    #[serde(default)]
    pub rules: Option<Rules>,
    /// Real-football bands that differ from the catalogue's, by metric id.
    #[serde(default)]
    pub bands: Option<BTreeMap<String, (f64, f64)>>,
    /// Lab-made players the sides use (synthetic sides and copies).
    #[serde(default)]
    pub extras: Vec<Player>,
}

/// Which parts to save.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Parts {
    pub numbers: bool,
    pub home: bool,
    pub away: bool,
    pub conditions: bool,
    pub run: bool,
    pub dashboard: bool,
    pub rules: bool,
}

impl Default for Parts {
    fn default() -> Self {
        Parts { numbers: true, home: true, away: true, conditions: true, run: true, dashboard: true, rules: true }
    }
}

/// What a save needs besides the set-up.
pub struct SaveInput<'a> {
    pub about: About,
    pub setup: &'a Setup,
    pub world: &'a World,
    pub extras: &'a Extras,
    pub rules: Option<&'a Rules>,
    pub run: Option<serde_json::Value>,
    pub dashboard: Option<serde_json::Value>,
    pub bands: Option<BTreeMap<String, (f64, f64)>>,
}

/// Every id a side set-up names.
pub fn side_ids(s: &SideSetup) -> Vec<Id> {
    let mut ids: Vec<Id> = Vec::new();
    let mut add = |id: Id| {
        if !ids.contains(&id) {
            ids.push(id);
        }
    };
    if let Some(ps) = s.players() {
        ps.iter().copied().for_each(&mut add);
    }
    s.lineup.iter().flatten().copied().for_each(&mut add);
    s.bench.iter().copied().for_each(&mut add);
    s.edits.iter().map(|e| e.player).for_each(&mut add);
    s.tweaks.iter().map(|t| t.player).for_each(&mut add);
    ids
}

fn player_ref(p: &Player) -> PlayerRef {
    PlayerRef { id: p.id, name: p.person.full_name(), born: Some(p.person.birth_date) }
}

fn side_file(world: &World, s: &SideSetup) -> SideFile {
    let players = side_ids(s).into_iter().filter(|id| *id < VIRTUAL_BASE).filter_map(|id| world.player(id)).map(player_ref).collect();
    let club = s.club_id().and_then(|c| world.club(c)).map(|c| ClubRef { id: c.id, name: c.name.clone() });
    SideFile { setup: s.clone(), club, players }
}

/// Builds a file from the parts asked for.
pub fn build(input: SaveInput, parts: Parts) -> LabFile {
    let s = input.setup;
    let home = parts.home.then(|| side_file(input.world, &s.home));
    let away = parts.away.then(|| side_file(input.world, &s.away));
    let used: Vec<Id> = home.iter().chain(away.iter()).flat_map(|f| side_ids(&f.setup)).filter(|id| *id >= VIRTUAL_BASE).collect();
    let extras = input.extras.players.iter().filter(|p| used.contains(&p.id)).cloned().collect();
    LabFile {
        fsw_lab: FORMAT,
        about: input.about,
        world: Some(WorldRef::of(input.world)),
        numbers: parts.numbers.then(|| s.knobs.clone()),
        switches: parts.numbers.then(|| s.switches.clone()),
        home,
        away,
        conditions: parts.conditions.then(|| s.conditions.clone()),
        run: if parts.run { input.run } else { None },
        dashboard: if parts.dashboard { input.dashboard } else { None },
        rules: if parts.rules { input.rules.cloned() } else { None },
        bands: input.bands,
        extras,
    }
}

pub fn to_text(file: &LabFile) -> Result<String, String> {
    serde_json::to_string_pretty(file).map_err(|e| e.to_string())
}

/// Reads a file's text, checking it is a lab file this version understands.
pub fn parse(text: &str) -> Result<LabFile, String> {
    let v: serde_json::Value = serde_json::from_str(text.trim()).map_err(|_| "That is not a lab settings file.".to_string())?;
    let format = v.get("fsw_lab").and_then(|x| x.as_u64()).ok_or("That is not a lab settings file.")?;
    if format > u64::from(FORMAT) {
        return Err(format!("This file was saved by a newer version of the game (lab format {format}). Update the game to load it."));
    }
    serde_json::from_value(v).map_err(|e| format!("The file could not be read: {e}"))
}

/// A file made ready for this world: ids matched, numbers cleaned, tactics checked.
#[derive(Debug, Clone, Default)]
pub struct Resolved {
    pub about: About,
    pub knobs: Option<TuningSet>,
    pub switches: Option<Vec<String>>,
    pub home: Option<SideSetup>,
    pub away: Option<SideSetup>,
    pub conditions: Option<MatchConditions>,
    pub run: Option<serde_json::Value>,
    pub dashboard: Option<serde_json::Value>,
    pub rules: Option<Rules>,
    pub bands: Option<BTreeMap<String, (f64, f64)>>,
    pub warnings: Vec<String>,
    /// Number keys this version does not know.
    pub unknown_numbers: Vec<String>,
    /// Players matched by name and birth date because the ids differ.
    pub rematched: u32,
    /// Players who could not be found and were dropped.
    pub missing: Vec<String>,
}

fn find_player(world: &World, r: &PlayerRef, same_world: bool) -> Option<Id> {
    if let Some(p) = world.player(r.id) {
        let same_person = p.person.full_name() == r.name && r.born.map_or(true, |b| b == p.person.birth_date);
        if same_world || same_person {
            return Some(p.id);
        }
    }
    world.players.iter().find(|p| p.person.full_name() == r.name && r.born.map_or(true, |b| b == p.person.birth_date)).map(|p| p.id)
}

fn find_club(world: &World, r: &ClubRef, same_world: bool) -> Option<Id> {
    if let Some(c) = world.club(r.id) {
        if same_world || c.name == r.name {
            return Some(c.id);
        }
    }
    world.clubs.iter().find(|c| c.name == r.name).map(|c| c.id)
}

/// Rewrites every id a side names; ids with no match are dropped.
fn remap(s: &mut SideSetup, map: &BTreeMap<Id, Option<Id>>) {
    let get = |id: Id| map.get(&id).copied().unwrap_or(Some(id));
    match &mut s.source {
        SideSource::Club { .. } => {}
        SideSource::Custom { players } | SideSource::Synthetic { players, .. } => {
            *players = players.iter().filter_map(|id| get(*id)).collect();
        }
    }
    for slot in &mut s.lineup {
        *slot = slot.and_then(get);
    }
    s.bench = s.bench.iter().filter_map(|id| get(*id)).collect();
    s.edits.retain_mut(|e| match get(e.player) {
        Some(id) => {
            e.player = id;
            true
        }
        None => false,
    });
    s.tweaks.retain_mut(|t| match get(t.player) {
        Some(id) => {
            t.player = id;
            true
        }
        None => false,
    });
}

/// Matches a file to this world. Lab-made players from the file are added to
/// `extras` under new ids.
pub fn resolve(file: LabFile, world: &World, extras: &mut Extras) -> Resolved {
    let mut out =
        Resolved { about: file.about.clone(), run: file.run.clone(), dashboard: file.dashboard.clone(), bands: file.bands.clone(), ..Default::default() };
    let same_world = file.world.as_ref().is_some_and(|w| w.same(world));
    if file.world.is_some() && !same_world {
        out.warnings.push("The file was saved in another world: players and clubs were matched by name.".into());
    }
    // Numbers.
    if let Some(set) = &file.numbers {
        let (clean, unknown) = set.cleaned();
        if !unknown.is_empty() {
            out.warnings.push(format!("{} number(s) this version does not know were left out.", unknown.len()));
        }
        if clean.values.len() + unknown.len() < set.values.len() {
            out.warnings.push("Some numbers were out of range and were clamped or matched the default.".into());
        }
        out.unknown_numbers = unknown;
        out.knobs = Some(clean);
    }
    if let Some(sw) = &file.switches {
        let (known, unknown): (Vec<String>, Vec<String>) = sw.iter().cloned().partition(|id| super::switch(id).is_some());
        if !unknown.is_empty() {
            out.warnings.push(format!("Unknown switches left out: {}.", unknown.join(", ")));
        }
        out.switches = Some(known);
    }
    // Lab-made players: new ids so they never clash with ones already open.
    let mut map: BTreeMap<Id, Option<Id>> = BTreeMap::new();
    for p in &file.extras {
        if p.id < VIRTUAL_BASE {
            continue;
        }
        let mut q = p.clone();
        let id = extras.players.iter().map(|x| x.id + 1).max().unwrap_or(VIRTUAL_BASE).max(extras.next).max(VIRTUAL_BASE);
        extras.next = id + 1;
        q.id = id;
        q.club_id = None;
        map.insert(p.id, Some(id));
        extras.players.push(q);
    }
    let mut rematched_tactic = [false; 2];
    for (t, sf) in [&file.home, &file.away].into_iter().enumerate() {
        let Some(sf) = sf else { continue };
        let mut s = sf.setup.clone();
        let mut side_map = map.clone();
        for r in &sf.players {
            match find_player(world, r, same_world) {
                Some(id) => {
                    if id != r.id {
                        out.rematched += 1;
                        rematched_tactic[t] = true;
                    }
                    side_map.insert(r.id, Some(id));
                }
                None => {
                    out.missing.push(r.name.clone());
                    side_map.insert(r.id, None);
                }
            }
        }
        // Virtual ids the file did not carry players for.
        for id in side_ids(&s) {
            if id >= VIRTUAL_BASE && !side_map.contains_key(&id) {
                side_map.insert(id, None);
            }
        }
        remap(&mut s, &side_map);
        if let SideSource::Club { club_id } = &mut s.source {
            let found = match &sf.club {
                Some(r) => find_club(world, r, same_world),
                None => world.club(*club_id).map(|c| c.id),
            };
            match found {
                Some(c) => {
                    if c != *club_id {
                        rematched_tactic[t] = true;
                    }
                    *club_id = c;
                }
                None => {
                    let name = sf.club.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| format!("club {club_id}"));
                    out.warnings.push(format!("{name} is not in this world; that side was left out."));
                    continue;
                }
            }
        }
        // Tactic: player-specific parts only survive when every id kept its meaning.
        let tactic = if rematched_tactic[t] || !same_world { shareable(&s.tactic) } else { s.tactic.clone() };
        match tactic.validated() {
            Ok(v) => s.tactic = v,
            Err(e) => {
                out.warnings.push(format!("The {} tactic was not valid ({e}); a balanced 4-4-2 was used.", if t == 0 { "home" } else { "away" }));
                s.tactic = crate::tactics::Tactic::new("4-4-2", crate::tactics::Instructions::balanced());
            }
        }
        if rematched_tactic[t] || !same_world {
            s.tactic.lineup.clear();
            s.tactic.bench.clear();
        }
        // Edits within the 200% limit of this world's originals.
        let pool_extras = extras.players.clone();
        let pool = side::Pool { world, extras: &pool_extras };
        let synthetic = s.synthetic();
        let mut clipped = 0;
        for e in &mut s.edits {
            let Some(p) = pool.get(e.player) else { continue };
            let Some(i) = side::attr_index(&e.attr) else { continue };
            let original = p.attributes.values()[i];
            let cap = side::cap(original, synthetic);
            if e.value > cap || e.value == 0 {
                e.value = e.value.clamp(1, cap);
                clipped += 1;
            }
        }
        s.edits.retain(|e| side::attr_index(&e.attr).is_some());
        if clipped > 0 {
            out.warnings.push(format!("{clipped} attribute edit(s) were above 200% of this world's value and were lowered."));
        }
        s.condition = s.condition.clamp(0.3, 1.0);
        if t == 0 {
            out.home = Some(s);
        } else {
            out.away = Some(s);
        }
    }
    if !out.missing.is_empty() {
        out.warnings.push(format!("{} player(s) could not be found and were left out: {}.", out.missing.len(), out.missing.join(", ")));
    }
    if let Some(c) = &file.conditions {
        let mut c = c.clone();
        c.pitch_length = c.pitch_length.clamp(90.0, 120.0);
        c.pitch_width = c.pitch_width.clamp(45.0, 90.0);
        c.referee_strictness = c.referee_strictness.min(100);
        c.temperature = c.temperature.clamp(-20, 45);
        out.conditions = Some(c);
    }
    if let Some(r) = &file.rules {
        let mut r = r.clone();
        let before = r.metric_rules.len();
        r.metric_rules.retain(|m| super::metrics::index(&m.metric).is_some());
        if r.metric_rules.len() < before {
            out.warnings.push("Alerts on metrics this version does not know were left out.".into());
        }
        out.rules = Some(r);
    }
    out
}

/// A safe file name from a settings name.
pub fn file_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else if c == ' ' {
                '-'
            } else {
                '_'
            }
        })
        .collect();
    s.truncate(60);
    if s.trim_matches(['-', '_']).is_empty() {
        s = "lab-settings".into();
    }
    format!("{s}.fswlab")
}
