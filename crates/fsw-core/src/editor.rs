//! The database editor: spreadsheet grids over every table, single-record
//! edits with validation, generator buttons, and world pack import and export
//! as versioned JSON (the whole world) or CSV (one table).
//!
//! Records are edited through their JSON form, addressed by dotted paths
//! such as `person.first_name` or `finances.balance`, so the grid columns and
//! CSV headers are the same thing.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::date::Date;
use crate::model::*;
use crate::pack::Pack;
use crate::worldgen::{ability_for, PlayerFactory};

pub const PACK_FORMAT: &str = "fsw-world-pack";
pub const PACK_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Table {
    Clubs,
    Players,
    Staff,
    Stadiums,
    Competitions,
    Owners,
    Referees,
    Agents,
    Agencies,
    MediaOutlets,
    Journalists,
    Nations,
    Regions,
    Cities,
    Associations,
}

impl Table {
    pub const ALL: [Table; 15] = [
        Table::Clubs,
        Table::Players,
        Table::Staff,
        Table::Stadiums,
        Table::Competitions,
        Table::Owners,
        Table::Referees,
        Table::Agents,
        Table::Agencies,
        Table::MediaOutlets,
        Table::Journalists,
        Table::Nations,
        Table::Regions,
        Table::Cities,
        Table::Associations,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Table::Clubs => "clubs",
            Table::Players => "players",
            Table::Staff => "staff",
            Table::Stadiums => "stadiums",
            Table::Competitions => "competitions",
            Table::Owners => "owners",
            Table::Referees => "referees",
            Table::Agents => "agents",
            Table::Agencies => "agencies",
            Table::MediaOutlets => "media_outlets",
            Table::Journalists => "journalists",
            Table::Nations => "nations",
            Table::Regions => "regions",
            Table::Cities => "cities",
            Table::Associations => "associations",
        }
    }
}

fn records(world: &World, table: Table) -> Vec<Value> {
    fn all<T: Serialize>(v: &[T]) -> Vec<Value> {
        v.iter().map(|x| serde_json::to_value(x).expect("model serialises")).collect()
    }
    match table {
        Table::Clubs => all(&world.clubs),
        Table::Players => all(&world.players),
        Table::Staff => all(&world.staff),
        Table::Stadiums => all(&world.stadiums),
        Table::Competitions => all(&world.competitions),
        Table::Owners => all(&world.owners),
        Table::Referees => all(&world.referees),
        Table::Agents => all(&world.agents),
        Table::Agencies => all(&world.agencies),
        Table::MediaOutlets => all(&world.media_outlets),
        Table::Journalists => all(&world.journalists),
        Table::Nations => all(&world.nations),
        Table::Regions => all(&world.regions),
        Table::Cities => all(&world.cities),
        Table::Associations => all(&world.associations),
    }
}

fn pointer(path: &str) -> String {
    format!("/{}", path.replace('.', "/"))
}

/// "attributes.first_touch" -> "First touch".
pub fn flatten_label(path: &str) -> String {
    let last = path.rsplit('.').next().unwrap_or(path).replace('_', " ");
    let mut c = last.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Every scalar leaf of a record, as dotted path -> value.
pub fn flatten(v: &Value) -> Vec<(String, Value)> {
    fn walk(prefix: &str, v: &Value, out: &mut Vec<(String, Value)>) {
        match v {
            Value::Object(map) => {
                for (k, x) in map {
                    let p = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                    walk(&p, x, out);
                }
            }
            // Lists stay whole: they are edited as JSON text.
            other => out.push((prefix.to_string(), other.clone())),
        }
    }
    let mut out = Vec::new();
    walk("", v, &mut out);
    out
}

/// The columns a table offers: every scalar path in its first record.
pub fn columns(world: &World, table: Table) -> Vec<String> {
    let recs = records(world, table);
    let mut cols: Vec<String> = Vec::new();
    // Optional fields may be null in the first record; scan a few.
    for r in recs.iter().take(50) {
        for (p, _) in flatten(r) {
            if !cols.contains(&p) {
                cols.push(p);
            }
        }
    }
    cols
}

#[derive(Debug, Clone, Serialize)]
pub struct Grid {
    pub table: Table,
    pub columns: Vec<String>,
    pub total: usize,
    pub rows: Vec<Vec<Value>>,
}

/// A page of a table: `columns` picks the cells, `filter` matches any cell text.
pub fn grid(world: &World, table: Table, columns: &[String], filter: Option<&str>, offset: usize, limit: usize) -> Grid {
    grid_sorted(world, table, columns, filter, offset, limit, None, false)
}

fn cmp_cell(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Null, Value::Null) => std::cmp::Ordering::Equal,
        (Value::Null, _) => std::cmp::Ordering::Greater,
        (_, Value::Null) => std::cmp::Ordering::Less,
        (Value::Number(x), Value::Number(y)) => {
            let fx = x.as_f64().unwrap_or(0.0);
            let fy = y.as_f64().unwrap_or(0.0);
            fx.partial_cmp(&fy).unwrap_or(std::cmp::Ordering::Equal)
        }
        (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
        _ => {
            let sx = a.as_str().map(|s| s.to_lowercase()).unwrap_or_else(|| a.to_string().to_lowercase());
            let sy = b.as_str().map(|s| s.to_lowercase()).unwrap_or_else(|| b.to_string().to_lowercase());
            sx.cmp(&sy)
        }
    }
}

/// A sorted page of a table. `sort_by` is a column path (e.g. `"ability"` or `"person.last_name"`).
#[allow(clippy::too_many_arguments)]
pub fn grid_sorted(
    world: &World,
    table: Table,
    columns: &[String],
    filter: Option<&str>,
    offset: usize,
    limit: usize,
    sort_by: Option<&str>,
    sort_desc: bool,
) -> Grid {
    let needle = filter.map(|f| f.trim().to_lowercase()).filter(|f| !f.is_empty());
    let sort_ptr = sort_by.filter(|s| !s.is_empty()).map(pointer);
    let mut rows: Vec<(Value, Vec<Value>)> = Vec::new();
    for r in records(world, table) {
        let cells: Vec<Value> = columns.iter().map(|c| r.pointer(&pointer(c)).cloned().unwrap_or(Value::Null)).collect();
        if let Some(n) = &needle {
            let hit = cells.iter().any(|c| match c {
                Value::String(s) => s.to_lowercase().contains(n.as_str()),
                Value::Number(x) => x.to_string() == *n,
                _ => false,
            }) || alias_hit(&r, n);
            if !hit {
                continue;
            }
        }
        let key = sort_ptr.as_ref().and_then(|p| r.pointer(p).cloned()).unwrap_or(Value::Null);
        rows.push((key, cells));
    }
    if sort_ptr.is_some() {
        rows.sort_by(|(ka, _), (kb, _)| {
            let ord = cmp_cell(ka, kb);
            if sort_desc {
                ord.reverse()
            } else {
                ord
            }
        });
    }
    let total = rows.len();
    let rows = rows.into_iter().skip(offset).take(limit).map(|(_, c)| c).collect();
    Grid { table, columns: columns.to_vec(), total, rows }
}

/// Searches also find a record by any of its other names: aliases, former
/// names, nicknames and legal names.
fn alias_hit(r: &Value, needle: &str) -> bool {
    let text = |v: &Value| v.as_str().is_some_and(|s| s.to_lowercase().contains(needle));
    let list =
        |v: Option<&Value>| v.and_then(Value::as_array).is_some_and(|a| a.iter().any(|x| text(x) || x.as_array().and_then(|t| t.first()).is_some_and(text)));
    let one = |v: Option<&Value>| v.is_some_and(text);
    let person = r.get("person").unwrap_or(r);
    list(r.get("aliases"))
        || list(r.get("former_names"))
        || one(r.get("legal_name"))
        || one(r.get("nickname"))
        || one(person.get("known_as"))
        || one(person.get("nickname"))
        || one(person.get("legal_name"))
}

pub fn record(world: &World, table: Table, id: Id) -> Option<Value> {
    fn one<T: Serialize>(v: Option<&T>) -> Option<Value> {
        v.map(|x| serde_json::to_value(x).expect("model serialises"))
    }
    match table {
        Table::Clubs => one(world.clubs.iter().find(|x| x.id == id)),
        Table::Players => one(world.players.iter().find(|x| x.id == id)),
        Table::Staff => one(world.staff.iter().find(|x| x.id == id)),
        Table::Stadiums => one(world.stadiums.iter().find(|x| x.id == id)),
        Table::Competitions => one(world.competitions.iter().find(|x| x.id == id)),
        Table::Owners => one(world.owners.iter().find(|x| x.id == id)),
        Table::Referees => one(world.referees.iter().find(|x| x.id == id)),
        Table::Agents => one(world.agents.iter().find(|x| x.id == id)),
        Table::Agencies => one(world.agencies.iter().find(|x| x.id == id)),
        Table::MediaOutlets => one(world.media_outlets.iter().find(|x| x.id == id)),
        Table::Journalists => one(world.journalists.iter().find(|x| x.id == id)),
        Table::Nations => one(world.nations.iter().find(|x| x.id == id)),
        Table::Regions => one(world.regions.iter().find(|x| x.id == id)),
        Table::Cities => one(world.cities.iter().find(|x| x.id == id)),
        Table::Associations => one(world.associations.iter().find(|x| x.id == id)),
    }
}

/// The outcome of an edit: what was changed and anything worth a warning.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EditResult {
    pub record: Option<Value>,
    pub warnings: Vec<String>,
}

fn put<T: serde::de::DeserializeOwned>(v: Value, label: &str) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("{label}: {e}"))
}

/// Applies `changes` (dotted path -> new value) to one record.
pub fn update(world: &mut World, _pack: &Pack, table: Table, id: Id, changes: &[(String, Value)]) -> Result<EditResult, String> {
    let mut out = apply(world, table, id, changes)?;
    out.warnings.extend(league_warnings(world));
    out.record = record(world, table, id);
    Ok(out)
}

fn apply(world: &mut World, table: Table, id: Id, changes: &[(String, Value)]) -> Result<EditResult, String> {
    let mut rec = record(world, table, id).ok_or_else(|| format!("no {} record {id}", table.key()))?;
    let before = rec.clone();
    for (path, value) in changes {
        if path == "id" {
            if value.as_u64() != Some(u64::from(id)) {
                return Err("ids cannot be changed".into());
            }
            continue;
        }
        let slot = rec.pointer_mut(&pointer(path)).ok_or_else(|| format!("unknown field {path}"))?;
        // Accept text for numbers and lists, as grids and CSV send it.
        *slot = coerce(slot, value.clone()).map_err(|e| format!("{path}: {e}"))?;
    }
    let mut warnings = Vec::new();
    let label = format!("{} {id}", table.key());
    match table {
        Table::Clubs => {
            let mut club: Club = put(rec, &label)?;
            if world.clubs.iter().any(|c| c.id != id && c.name.eq_ignore_ascii_case(&club.name)) {
                return Err(format!("another club is already called {}", club.name));
            }
            if club.finances.wage_budget_weekly < 0 || club.finances.transfer_budget < 0 {
                return Err("budgets cannot be negative".into());
            }
            if club.finances.balance.abs() > 5_000_000_000 {
                return Err("balance must be within £5bn either way".into());
            }
            if world.stadium(club.stadium_id).is_none() {
                return Err(format!("there is no stadium {}", club.stadium_id));
            }
            if world.owner(club.owner_id).is_none() {
                return Err(format!("there is no owner {}", club.owner_id));
            }
            let old = world.club(id).unwrap().competition_id;
            if club.competition_id != old {
                let comp = world.competition(club.competition_id).ok_or("unknown competition")?;
                if comp.kind != CompetitionKind::League {
                    return Err("a club's competition must be a league".into());
                }
                club.tier = comp.tier.unwrap_or(club.tier);
                club.nation = comp.nation.clone();
                for c in world.competitions.iter_mut() {
                    c.club_ids.retain(|&x| x != id);
                    if c.id == club.competition_id {
                        c.club_ids.push(id);
                    }
                }
            }
            // A club belongs to its league's nation.
            if let Some(comp) = world.competition(club.competition_id) {
                club.nation = comp.nation.clone();
            }
            club.reputation = club.reputation.min(100);
            *world.clubs.iter_mut().find(|c| c.id == id).unwrap() = club;
        }
        Table::Players => {
            let mut p: Player = put(rec, &label)?;
            if let Some(c) = p.club_id {
                if world.club(c).is_none() {
                    return Err(format!("there is no club {c}"));
                }
                if p.contract.is_none() {
                    let tier = world.club(c).map(|x| x.tier).unwrap_or(4);
                    p.contract = Some(Contract {
                        wage_weekly: crate::career::economy::going_wage(world, c, tier, p.ability),
                        expires: Date::new(world.today().year + 2, 6, 30),
                        squad_number: None,
                        release_clause: None,
                        terms: Default::default(),
                    });
                    warnings.push("Gave the player a two-year contract at the usual wage.".into());
                }
            } else {
                p.contract = None;
                p.loan = None;
            }
            if let Some(problem) = crate::database::check_person(world, "the player", &p.person).into_iter().next() {
                return Err(problem);
            }
            let old: Player = put(before.clone(), &label)?;
            if p.attributes != old.attributes || p.position != old.position {
                p.ability = ability_for(p.position, &p.attributes);
            } else if p.ability != old.ability {
                p.attributes = scale_attributes(&p, p.ability);
                p.ability = ability_for(p.position, &p.attributes);
            }
            p.hidden.potential = p.hidden.potential.max(p.ability).min(100);
            let age = p.person.birth_date.age_on(world.today());
            if !(14..=45).contains(&age) {
                warnings.push(format!("{} is {age}: an unusual age for a player.", p.person.full_name()));
            }
            if changes.iter().all(|(k, _)| k != "value") {
                p.value = crate::worldgen::market_value_for(world, &p, age);
            }
            *world.players.iter_mut().find(|x| x.id == id).unwrap() = p;
        }
        Table::Staff => {
            let s: Staff = put(rec, &label)?;
            if let Some(problem) = crate::database::check_person(world, "the staff member", &s.person).into_iter().next() {
                return Err(problem);
            }
            if let Some(c) = s.club_id {
                world.club(c).ok_or_else(|| format!("there is no club {c}"))?;
            }
            *world.staff.iter_mut().find(|x| x.id == id).unwrap() = s;
        }
        Table::Stadiums => {
            let mut s: Stadium = put(rec, &label)?;
            let current = world.stadium(id).ok_or("Unknown stadium")?;
            if s.record.venue.stand_works != current.record.venue.stand_works
                || (current.record.venue.stand_works.is_some() && (current.capacity != s.capacity || current.record.venue.bowl != s.record.venue.bowl))
            {
                return Err("Finish the funded stadium works before changing this layout.".into());
            }
            if let Some(mut b) = s.record.venue.bowl.take() {
                if s.record.venue.ground_style != current.record.venue.ground_style {
                    b.style = s.record.venue.ground_style;
                    if b.style == GroundStyle::Automatic {
                        b.style = s.bowl().style;
                    }
                }
                b.validate(150_000)?;
                if b.total() != s.capacity {
                    return Err("The four stands must add up to stadium capacity.".into());
                }
                s.install(*b);
            }
            if !(500..=150_000).contains(&s.capacity) {
                return Err("capacity must be 500 to 150,000".into());
            }
            if !(90..=120).contains(&s.pitch_length_m) || !(45..=90).contains(&s.pitch_width_m) {
                return Err("pitch must be 90-120 m long and 45-90 m wide".into());
            }
            *world.stadiums.iter_mut().find(|x| x.id == id).unwrap() = s;
        }
        Table::Competitions => {
            let c: Competition = put(rec, &label)?;
            let old = world.competition(id).unwrap().clone();
            if c.kind != old.kind || c.club_ids != old.club_ids {
                return Err("change a league's clubs from the clubs table".into());
            }
            if c.tier != old.tier {
                return Err("tiers cannot be changed".into());
            }
            if c.nation != old.nation || c.cup_style != old.cup_style {
                return Err("a competition's nation and cup type cannot be changed".into());
            }
            *world.competitions.iter_mut().find(|x| x.id == id).unwrap() = c;
        }
        Table::Owners => {
            let o: Owner = put(rec, &label)?;
            if o.wealth < 0 {
                return Err("wealth cannot be negative".into());
            }
            *world.owners.iter_mut().find(|x| x.id == id).unwrap() = o;
        }
        Table::Referees => *world.referees.iter_mut().find(|x| x.id == id).unwrap() = put(rec, &label)?,
        Table::Agents => *world.agents.iter_mut().find(|x| x.id == id).unwrap() = put(rec, &label)?,
        Table::Agencies => *world.agencies.iter_mut().find(|x| x.id == id).unwrap() = put(rec, &label)?,
        Table::MediaOutlets => *world.media_outlets.iter_mut().find(|x| x.id == id).unwrap() = put(rec, &label)?,
        Table::Journalists => *world.journalists.iter_mut().find(|x| x.id == id).unwrap() = put(rec, &label)?,
        Table::Nations => {
            let n: Nation = put(rec, &label)?;
            let old = world.nations.iter().find(|x| x.id == id).unwrap();
            if n.code != old.code {
                return Err("a nation's code cannot be changed".into());
            }
            if n.record.reputation > 100 || n.record.youth_rating > 100 || n.record.development > 100 {
                return Err("ratings run from 1 to 100".into());
            }
            *world.nations.iter_mut().find(|x| x.id == id).unwrap() = n;
        }
        Table::Regions => {
            let r: Region = put(rec, &label)?;
            if !world.nations.iter().any(|n| n.code == r.nation) {
                return Err(format!("there is no nation {}", r.nation));
            }
            *world.regions.iter_mut().find(|x| x.id == id).unwrap() = r;
        }
        Table::Cities => {
            let c: City = put(rec, &label)?;
            if !world.nations.iter().any(|n| n.code == c.nation) {
                return Err(format!("there is no nation {}", c.nation));
            }
            if let Some(r) = c.region_id {
                if !world.regions.iter().any(|x| x.id == r && x.nation == c.nation) {
                    return Err(format!("there is no region {r} in {}", c.nation));
                }
            }
            *world.cities.iter_mut().find(|x| x.id == id).unwrap() = c;
        }
        Table::Associations => {
            let a: Association = put(rec, &label)?;
            if let Some(n) = &a.nation {
                if !world.nations.iter().any(|x| &x.code == n) {
                    return Err(format!("there is no nation {n}"));
                }
            }
            if a.reputation > 100 || a.resources > 100 {
                return Err("ratings run from 1 to 100".into());
            }
            *world.associations.iter_mut().find(|x| x.id == id).unwrap() = a;
        }
    }
    world.meta.edited = true;
    Ok(EditResult { record: None, warnings })
}

/// Turns grid or CSV text into the shape the field already has.
fn coerce(current: &Value, new: Value) -> Result<Value, String> {
    let Value::String(text) = &new else { return Ok(new) };
    let t = text.trim();
    Ok(match current {
        Value::Number(n) => {
            if t.is_empty() {
                return Err("a number is needed".into());
            }
            if n.is_f64() {
                Value::from(t.parse::<f64>().map_err(|_| format!("\"{t}\" is not a number"))?)
            } else {
                Value::from(t.replace([',', '£'], "").parse::<i64>().map_err(|_| format!("\"{t}\" is not a whole number"))?)
            }
        }
        Value::Bool(_) => Value::Bool(matches!(t.to_lowercase().as_str(), "true" | "yes" | "1")),
        Value::Array(_) | Value::Object(_) => serde_json::from_str(t).map_err(|e| e.to_string())?,
        Value::Null => {
            if t.is_empty() || t == "null" {
                Value::Null
            } else if let Ok(i) = t.parse::<i64>() {
                Value::from(i)
            } else if let Ok(v) = serde_json::from_str::<Value>(t) {
                v
            } else {
                Value::String(t.to_string())
            }
        }
        Value::String(_) => Value::String(text.clone()),
    })
}

/// Moves every outfield or goalkeeping attribute so the overall ability
/// lands on `target`.
fn scale_attributes(p: &Player, target: u8) -> Attributes {
    let mut values: Vec<f64> = p.attributes.values().into_iter().map(f64::from).collect();
    for _ in 0..40 {
        let attrs = Attributes::from_values(&values.iter().map(|v| v.round().clamp(1.0, 99.0) as u8).collect::<Vec<_>>());
        let now = ability_for(p.position, &attrs);
        if now == target {
            return attrs;
        }
        let step = (f64::from(target) - f64::from(now)) * 0.8;
        for v in values.iter_mut() {
            *v = (*v + step).clamp(1.0, 99.0);
        }
    }
    Attributes::from_values(&values.iter().map(|v| v.round().clamp(1.0, 99.0) as u8).collect::<Vec<_>>())
}

/// League sizes and squad sizes that would trouble the next season.
pub fn league_warnings(world: &World) -> Vec<String> {
    let mut out = Vec::new();
    for c in world.competitions.iter().filter(|c| c.kind == CompetitionKind::League) {
        if let Some(size) = c.size {
            if c.club_ids.len() != usize::from(size) {
                out.push(format!("{} has {} clubs; its format needs {size}.", c.name, c.club_ids.len()));
            }
        }
    }
    for club in &world.clubs {
        let seniors = world.squad(club.id).filter(|p| p.squad == SquadRole::Senior).count();
        let keepers = world.squad(club.id).filter(|p| p.squad == SquadRole::Senior && p.position == Position::GK).count();
        if seniors < 16 {
            out.push(format!("{} has only {seniors} senior players (16 is the minimum).", club.name));
        }
        if keepers == 0 {
            out.push(format!("{} has no senior goalkeeper.", club.name));
        }
    }
    out
}

/// Every problem the world has, for the editor's check button.
pub fn check(world: &World, _pack: &Pack) -> Vec<String> {
    let mut out = crate::validate::validate(world);
    for w in league_warnings(world) {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

// ------------------------------------------------------------- generators

/// Adds a new record to any table (players, staff, clubs, stadiums, cities,
/// regions, nations, owners, referees, agents, agencies, media outlets,
/// journalists, competitions, associations) and returns its new id.
pub fn add_record(world: &mut World, pack: &Pack, table: Table, seed: u64) -> Result<Id, String> {
    let mut rng = crate::rng::Rng::new(seed ^ 0x51a7_c0de);
    let new_id = match table {
        Table::Players => {
            let id = world.players.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            let today = world.today();
            let factory = PlayerFactory::new(pack, today);
            let nation = world.nations.first().map(|n| n.code.clone()).unwrap_or_else(|| "ENG".into());
            let mut p = factory.player_in(&nation, &mut rng, id, 2, Position::CM, 65.0, 21, None, false);
            p.person.first_name = "New".into();
            p.person.last_name = format!("Player {id}");
            world.players.push(p);
            id
        }
        Table::Clubs => {
            if let Some(comp_id) = world.competitions.iter().find(|c| c.kind == CompetitionKind::League).map(|c| c.id) {
                if let Some(id) = crate::worldgen::editing::add_club(pack, world, comp_id, seed) {
                    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == id) {
                        c.name = format!("New Club {id}");
                        c.short_name = format!("New {id}");
                    }
                    world.meta.edited = true;
                    return Ok(id);
                }
            }
            let mut base = world.clubs.first().ok_or("no template club")?.clone();
            let id = world.clubs.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.name = format!("New Club {id}");
            base.short_name = format!("New {id}");
            world.clubs.push(base);
            id
        }
        Table::Staff => {
            let mut base = world.staff.first().ok_or("no template staff")?.clone();
            let id = world.staff.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.club_id = None;
            base.person.first_name = "New".into();
            base.person.last_name = format!("Staff {id}");
            world.staff.push(base);
            id
        }
        Table::Stadiums => {
            let mut base = world.stadiums.first().ok_or("no template stadium")?.clone();
            let id = world.stadiums.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.name = format!("New Stadium {id}");
            world.stadiums.push(base);
            id
        }
        Table::Competitions => {
            let mut base = world.competitions.first().ok_or("no template competition")?.clone();
            let id = world.competitions.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.name = format!("New Competition {id}");
            base.short_name = format!("Comp {id}");
            base.club_ids.clear();
            world.competitions.push(base);
            id
        }
        Table::Owners => {
            let mut base = world.owners.first().ok_or("no template owner")?.clone();
            let id = world.owners.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.person.first_name = "New".into();
            base.person.last_name = format!("Owner {id}");
            world.owners.push(base);
            id
        }
        Table::Referees => {
            let mut base = world.referees.first().ok_or("no template referee")?.clone();
            let id = world.referees.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.person.first_name = "New".into();
            base.person.last_name = format!("Referee {id}");
            world.referees.push(base);
            id
        }
        Table::Agents => {
            let mut base = world.agents.first().ok_or("no template agent")?.clone();
            let id = world.agents.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.person.first_name = "New".into();
            base.person.last_name = format!("Agent {id}");
            world.agents.push(base);
            id
        }
        Table::Agencies => {
            let mut base = world.agencies.first().ok_or("no template agency")?.clone();
            let id = world.agencies.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.name = format!("New Agency {id}");
            world.agencies.push(base);
            id
        }
        Table::MediaOutlets => {
            let mut base = world.media_outlets.first().ok_or("no template media outlet")?.clone();
            let id = world.media_outlets.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.name = format!("New Outlet {id}");
            world.media_outlets.push(base);
            id
        }
        Table::Journalists => {
            let mut base = world.journalists.first().ok_or("no template journalist")?.clone();
            let id = world.journalists.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.person.first_name = "New".into();
            base.person.last_name = format!("Journalist {id}");
            world.journalists.push(base);
            id
        }
        Table::Nations => {
            let mut base = world.nations.first().ok_or("no template nation")?.clone();
            let id = world.nations.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.code = format!("N{:02}", id % 100);
            base.name = format!("New Nation {id}");
            world.nations.push(base);
            id
        }
        Table::Regions => {
            let mut base = world.regions.first().ok_or("no template region")?.clone();
            let id = world.regions.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.name = format!("New Region {id}");
            world.regions.push(base);
            id
        }
        Table::Cities => {
            let mut base = world.cities.first().ok_or("no template city")?.clone();
            let id = world.cities.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.name = format!("New City {id}");
            world.cities.push(base);
            id
        }
        Table::Associations => {
            let mut base = world.associations.first().ok_or("no template association")?.clone();
            let id = world.associations.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            base.id = id;
            base.name = format!("New Association {id}");
            base.short_name = format!("NA{id}");
            world.associations.push(base);
            id
        }
    };
    world.meta.edited = true;
    Ok(new_id)
}

/// Duplicates an existing record in any table with a new id.
pub fn duplicate_record(world: &mut World, table: Table, id: Id) -> Result<Id, String> {
    let new_id = match table {
        Table::Players => {
            let mut x = world.player(id).ok_or("unknown player")?.clone();
            x.id = world.players.iter().map(|r| r.id).max().unwrap_or(0) + 1;
            x.person.last_name = format!("{} (Copy)", x.person.last_name);
            let nid = x.id;
            world.players.push(x);
            nid
        }
        Table::Clubs => {
            let mut x = world.club(id).ok_or("unknown club")?.clone();
            x.id = world.clubs.iter().map(|r| r.id).max().unwrap_or(0) + 1;
            x.name = format!("{} (Copy)", x.name);
            let nid = x.id;
            world.clubs.push(x);
            nid
        }
        Table::Staff => {
            let mut x = world.staff.iter().find(|r| r.id == id).ok_or("unknown staff")?.clone();
            x.id = world.staff.iter().map(|r| r.id).max().unwrap_or(0) + 1;
            x.person.last_name = format!("{} (Copy)", x.person.last_name);
            let nid = x.id;
            world.staff.push(x);
            nid
        }
        Table::Stadiums => {
            let mut x = world.stadiums.iter().find(|r| r.id == id).ok_or("unknown stadium")?.clone();
            x.id = world.stadiums.iter().map(|r| r.id).max().unwrap_or(0) + 1;
            x.name = format!("{} (Copy)", x.name);
            let nid = x.id;
            world.stadiums.push(x);
            nid
        }
        Table::Cities => {
            let mut x = world.cities.iter().find(|r| r.id == id).ok_or("unknown city")?.clone();
            x.id = world.cities.iter().map(|r| r.id).max().unwrap_or(0) + 1;
            x.name = format!("{} (Copy)", x.name);
            let nid = x.id;
            world.cities.push(x);
            nid
        }
        _ => {
            let mut val = record(world, table, id).ok_or("unknown record")?;
            let max_id = records(world, table).iter().filter_map(|v| v.get("id").and_then(Value::as_u64)).max().unwrap_or(0) + 1;
            if let Some(m) = val.as_object_mut() {
                m.insert("id".into(), Value::from(max_id));
            }
            let nid = max_id as Id;
            match table {
                Table::Competitions => world.competitions.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                Table::Owners => world.owners.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                Table::Referees => world.referees.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                Table::Agents => world.agents.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                Table::Agencies => world.agencies.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                Table::MediaOutlets => world.media_outlets.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                Table::Journalists => world.journalists.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                Table::Nations => world.nations.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                Table::Regions => world.regions.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                Table::Associations => world.associations.push(serde_json::from_value(val).map_err(|e| e.to_string())?),
                _ => {}
            }
            nid
        }
    };
    world.meta.edited = true;
    Ok(new_id)
}

/// "New random player like this one": same position and club, similar age
/// and ability. Returns the new id.
pub fn player_like(world: &mut World, pack: &Pack, id: Id, seed: u64) -> Result<Id, String> {
    let src = world.player(id).ok_or("unknown player")?.clone();
    let today = world.today();
    let factory = PlayerFactory::new(pack, today);
    let mut rng = crate::rng::Rng::new(seed).fork(&format!("like-{id}"));
    let new_id = world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let tier = src.club_id.and_then(|c| world.club(c)).map(|c| c.tier).unwrap_or(4);
    let age = (world.age(&src.person) as f64 + rng.normal(0.0, 1.5)).round().clamp(15.0, 38.0) as u32;
    let target = f64::from(src.ability) + rng.normal(0.0, 2.0);
    let club = src.club_id.filter(|_| src.loan.is_none());
    let nation = src.club_id.map(|c| world.club_nation(c).to_string()).unwrap_or_default();
    let p = factory.player_in(&nation, &mut rng, new_id, tier, src.position, target, age, club, src.squad == SquadRole::Youth);
    world.players.push(p);
    world.meta.edited = true;
    Ok(new_id)
}

/// Saves the kits that the kit editor made for a club.
pub fn save_kits(world: &mut World, club_id: Id, kits: crate::career::kit_design::KitSet) -> Result<String, String> {
    let message = crate::career::kit_design::store(world, club_id, kits)?;
    world.meta.edited = true;
    Ok(message)
}

/// Somebody in the appearance editor: a player in the kit of the club, anybody else in clothes.
#[derive(Debug, Clone, Serialize)]
pub struct LookRoom {
    pub name: String,
    pub role: String,
    pub look: crate::model::Appearance,
    pub club: Option<crate::career::kit_design::KitRoom>,
    /// Only for a player.
    pub wearer: Option<crate::career::kit_design::Wearer>,
    pub keeper: bool,
}

fn look_of(world: &mut World, table: Table, id: Id) -> Option<&mut crate::model::Appearance> {
    match table {
        Table::Players => world.players.iter_mut().find(|p| p.id == id).map(|p| &mut p.appearance),
        Table::Staff => world.staff.iter_mut().find(|s| s.id == id).map(|s| &mut s.appearance),
        Table::Owners => world.owners.iter_mut().find(|o| o.id == id).map(|o| &mut o.appearance),
        _ => None,
    }
}

pub fn look_room(world: &World, career: Option<&crate::career::Career>, table: Table, id: Id) -> Option<LookRoom> {
    use crate::career::kit_design;
    let club = |id: Option<Id>| kit_design::room(world, career, id?);
    Some(match table {
        Table::Players => {
            let p = world.player(id)?;
            LookRoom {
                name: p.person.display_name(),
                role: format!("{:?}", p.position),
                look: p.appearance.clone(),
                club: club(p.club_id),
                wearer: Some(kit_design::wearer(career, p, p.contract.as_ref().and_then(|c| c.squad_number).unwrap_or(10))),
                keeper: p.position == crate::model::Position::GK,
            }
        }
        Table::Staff => {
            let s = world.staff.iter().find(|s| s.id == id)?;
            LookRoom { name: s.person.display_name(), role: s.role.title().into(), look: s.appearance.clone(), club: club(s.club_id), wearer: None, keeper: false }
        }
        Table::Owners => {
            let o = world.owner(id)?;
            let owns = world.clubs.iter().find(|c| c.owner_id == id).map(|c| c.id);
            LookRoom { name: o.person.display_name(), role: "Owner".into(), look: o.appearance.clone(), club: club(owns), wearer: None, keeper: false }
        }
        _ => return None,
    })
}

/// Saves the look that the appearance editor made for somebody.
pub fn save_look(world: &mut World, table: Table, id: Id, look: crate::model::Appearance) -> Result<String, String> {
    look.check()?;
    *look_of(world, table, id).ok_or("Record not found")? = look;
    world.meta.edited = true;
    Ok("The new look is saved.".into())
}

pub fn regenerate_squad(world: &mut World, pack: &Pack, club_id: Id, seed: u64) -> Result<Vec<Id>, String> {
    world.club(club_id).ok_or("unknown club")?;
    let removed = crate::worldgen::editing::regenerate_squad(pack, world, club_id, seed);
    world.meta.edited = true;
    Ok(removed)
}

/// One-click setup for a newly created club: ensures it has a stadium, a full
/// balanced squad (if it has fewer than 18 players), and a manager.
pub fn quick_setup_club(world: &mut World, pack: &Pack, club_id: Id, seed: u64) -> Result<String, String> {
    let club = world.club(club_id).ok_or("unknown club")?.clone();
    let mut notes: Vec<String> = Vec::new();
    let has_stadium = club.stadium_id > 0 && world.stadium(club.stadium_id).is_some();
    if !has_stadium {
        let sid = world.stadiums.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let cap = match club.tier {
            1 => 35_000,
            2 => 20_000,
            3 => 12_000,
            _ => 6_500,
        };
        let mut st = world.stadiums.first().cloned().ok_or("no template stadium")?;
        st.id = sid;
        st.name = format!("{} Stadium", club.name);
        st.town = club.town.clone();
        st.capacity = cap;
        st.opened = 2000;
        world.stadiums.push(st);
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club_id) {
            c.stadium_id = sid;
        }
        notes.push(format!("built {} ({} seats)", format!("{} Stadium", club.name), cap));
    }
    let squad_count = world.players.iter().filter(|p| p.club_id == Some(club_id)).count();
    if squad_count < 18 {
        crate::worldgen::editing::regenerate_squad(pack, world, club_id, seed ^ u64::from(club_id));
        let now = world.players.iter().filter(|p| p.club_id == Some(club_id)).count();
        notes.push(format!("generated {now}-player squad"));
    }
    let has_mgr = world.staff.iter().any(|s| s.club_id == Some(club_id) && s.role == crate::model::StaffRole::Manager);
    if !has_mgr {
        if let Some(mut tpl) = world.staff.iter().find(|s| s.role == crate::model::StaffRole::Manager).cloned() {
            let new_id = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
            tpl.id = new_id;
            tpl.club_id = Some(club_id);
            tpl.person.first_name = "Alex".into();
            tpl.person.last_name = format!("{} Boss", club.short_name);
            world.staff.push(tpl);
            notes.push("hired manager".into());
        }
    }
    world.meta.edited = true;
    if notes.is_empty() {
        Ok(format!("{} already has a stadium, full squad, and manager.", club.name))
    } else {
        Ok(format!("Quick setup for {}: {}.", club.name, notes.join(", ")))
    }
}

/// "Fill this league": adds generated clubs until the league has its size.
pub fn fill_league(world: &mut World, pack: &Pack, competition_id: Id, seed: u64) -> Result<Vec<Id>, String> {
    let comp = world.competition(competition_id).ok_or("unknown competition")?.clone();
    if comp.kind != CompetitionKind::League {
        return Err("only leagues can be filled".into());
    }
    let size = usize::from(comp.size.ok_or("this league has no fixed size")?);
    let mut added = Vec::new();
    while world.competition(competition_id).map(|c| c.club_ids.len()).unwrap_or(size) < size {
        let id = crate::worldgen::editing::add_club(pack, world, competition_id, seed ^ added.len() as u64).ok_or("could not make a club")?;
        added.push(id);
    }
    world.meta.edited = true;
    Ok(added)
}

/// Removes a player from the world.
pub fn delete_player(world: &mut World, id: Id) -> Result<(), String> {
    let before = world.players.len();
    world.players.retain(|p| p.id != id);
    if world.players.len() == before {
        return Err("unknown player".into());
    }
    crate::database::prune_links(world);
    world.meta.edited = true;
    Ok(())
}

/// Deletes a club: its players and staff become free agents.
pub fn delete_club(world: &mut World, club_id: Id) -> Result<(), String> {
    world.club(club_id).ok_or("unknown club")?;
    for c in world.competitions.iter_mut() {
        c.club_ids.retain(|&x| x != club_id);
    }
    world.clubs.retain(|c| c.id != club_id);
    for p in world.players.iter_mut().filter(|p| p.club_id == Some(club_id)) {
        p.club_id = None;
        p.contract = None;
        p.loan = None;
    }
    for p in world.players.iter_mut() {
        if p.loan.as_ref().map(|l| l.parent_id == club_id).unwrap_or(false) {
            p.loan = None;
        }
    }
    for s in world.staff.iter_mut().filter(|s| s.club_id == Some(club_id)) {
        s.club_id = None;
        s.contract = None;
    }
    for c in world.clubs.iter_mut() {
        c.rival_ids.retain(|&r| r != club_id);
        c.record.heritage.rivalries.retain(|r| r.club_id != club_id);
        c.record.heritage.affiliations.retain(|a| a.club_id != club_id);
    }
    for s in world.stadiums.iter_mut() {
        s.record.venue.shared_with.retain(|&c| c != club_id);
    }
    for p in world.players.iter_mut() {
        p.person.identity.life.favourite_clubs.retain(|&c| c != club_id);
        p.person.identity.life.disliked_clubs.retain(|&c| c != club_id);
    }
    world.meta.edited = true;
    Ok(())
}

// ------------------------------------------------------------ world packs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackFile {
    pub format: String,
    pub version: u32,
    pub generator_version: u32,
    pub name: String,
    pub exported: Date,
    pub world: World,
}

pub fn export_json(world: &World, name: &str) -> Result<String, String> {
    let file = PackFile {
        format: PACK_FORMAT.into(),
        version: PACK_VERSION,
        generator_version: world.meta.generator_version,
        name: name.into(),
        exported: world.today(),
        world: world.clone(),
    };
    serde_json::to_string_pretty(&file).map_err(|e| e.to_string())
}

/// Reads a world pack. Refuses unknown formats; consistency problems
/// come back as warnings. Real-world names are accepted.
pub fn import_json(text: &str, pack: &Pack) -> Result<(World, Vec<String>), String> {
    let head: Value = serde_json::from_str(text).map_err(|e| format!("not a JSON file: {e}"))?;
    if head.get("format").and_then(Value::as_str) != Some(PACK_FORMAT) {
        return Err("this is not a Football Simworld world pack".into());
    }
    let version = head.get("version").and_then(Value::as_u64).unwrap_or(0) as u32;
    if version == 0 || version > PACK_VERSION {
        return Err(format!("world pack version {version} is newer than this game supports ({PACK_VERSION})"));
    }
    let mut head = head;
    let mut tidied = crate::tidy::raw(&mut head);
    let file: PackFile = match PackFile::deserialize(&head) {
        Ok(f) => f,
        Err(e) => return Err(format!("the world pack is damaged: {}", locate_error(&head).unwrap_or_else(|| e.to_string()))),
    };
    drop(head);
    let mut world = file.world;
    world.meta.current_date = None;
    tidied.extend(crate::tidy::world(&mut world, pack));
    crate::attrs::fill_world(&mut world);
    crate::database::fill_world(&mut world);
    world.meta.edited = true;
    let mut problems = check(&world, pack);
    problems.extend(tidied.into_iter().map(|t| format!("Import: {t}.")));
    Ok((world, problems))
}

/// What a merge did, table by table.
#[derive(Debug, Clone, Default, Serialize)]
pub struct MergeReport {
    pub added: Vec<(Table, usize)>,
    pub updated: Vec<(Table, usize)>,
    pub skipped: Vec<(Table, usize)>,
    pub problems: Vec<String>,
}

/// Brings a world pack into the open world. `Replace` swaps the whole
/// world (as `import_json` does); `Merge` overwrites records with the same
/// id and adds the rest; `AddOnly` adds only records whose id is new and
/// leaves every existing record alone. Records are matched by id, so packs
/// exported from this world (or one built from it) line up.
pub fn merge_json(world: &mut World, text: &str, mode: MergeMode, pack: &Pack) -> Result<MergeReport, String> {
    let (incoming, problems) = import_json(text, pack)?;
    let name =
        serde_json::from_str::<Value>(text).ok().and_then(|v| v.get("name").and_then(Value::as_str).map(String::from)).unwrap_or_else(|| "world pack".into());
    if mode == MergeMode::Replace {
        let mut report = MergeReport { problems, ..Default::default() };
        for t in Table::ALL {
            report.added.push((t, records(&incoming, t).len()));
        }
        *world = incoming;
        world.meta.provenance.merged.push(format!("{name} (replaced)"));
        return Ok(report);
    }
    let mut ours = serde_json::to_value(&*world).map_err(|e| e.to_string())?;
    let theirs = serde_json::to_value(&incoming).map_err(|e| e.to_string())?;
    let mut report = MergeReport::default();
    for t in Table::ALL {
        let Some(new) = theirs.get(t.key()).and_then(Value::as_array) else { continue };
        let Some(old) = ours.get_mut(t.key()).and_then(Value::as_array_mut) else { continue };
        let (mut added, mut updated, mut skipped) = (0, 0, 0);
        for rec in new {
            let id = rec.get("id").cloned().unwrap_or(Value::Null);
            match old.iter_mut().find(|x| x.get("id") == Some(&id)) {
                Some(existing) if mode == MergeMode::Merge => {
                    if existing != rec {
                        *existing = rec.clone();
                        updated += 1;
                    }
                }
                Some(_) => skipped += 1,
                None => {
                    old.push(rec.clone());
                    added += 1;
                }
            }
        }
        report.added.push((t, added));
        report.updated.push((t, updated));
        report.skipped.push((t, skipped));
    }
    let mut merged: World = serde_json::from_value(ours).map_err(|e| format!("the merged world is damaged: {e}"))?;
    crate::database::fill_world(&mut merged);
    merged.meta.edited = true;
    merged.meta.provenance.merged.push(format!("{name} ({})", mode.label().to_lowercase()));
    report.problems = check(&merged, pack);
    *world = merged;
    Ok(report)
}

/// One problem found in the world, for the validation report.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Issue {
    /// "error" for things that break a season, "warning" for oddities.
    pub severity: String,
    pub table: Option<Table>,
    pub message: String,
}

/// The editor's validation report: every problem, sorted with errors first
/// and each placed in the table it concerns where that can be told.
pub fn validation_report(world: &World, pack: &Pack) -> Vec<Issue> {
    let league = league_warnings(world);
    let mut out: Vec<Issue> = check(world, pack)
        .into_iter()
        .map(|m| {
            let lower = m.to_lowercase();
            let table = if lower.starts_with("player") {
                Some(Table::Players)
            } else if lower.starts_with("staff") {
                Some(Table::Staff)
            } else if lower.starts_with("club") || lower.contains("senior players") || lower.contains("goalkeeper") {
                Some(Table::Clubs)
            } else if lower.starts_with("stadium") {
                Some(Table::Stadiums)
            } else if lower.starts_with("competition") || lower.contains("its format needs") {
                Some(Table::Competitions)
            } else if lower.starts_with("nation") {
                Some(Table::Nations)
            } else if lower.starts_with("city") {
                Some(Table::Cities)
            } else {
                None
            };
            let severity = if league.contains(&m) { "warning" } else { "error" };
            Issue { severity: severity.into(), table, message: m }
        })
        .collect();
    out.extend(crate::database::soft_checks(world).into_iter().map(|(t, m)| Issue { severity: "warning".into(), table: Some(t), message: m }));
    out.sort_by(|a, b| a.severity.cmp(&b.severity));
    out
}

fn csv_cell(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// One table as CSV: a header of dotted paths, then one row per record.
pub fn export_csv(world: &World, table: Table) -> String {
    let cols = columns(world, table);
    let g = grid(world, table, &cols, None, 0, usize::MAX);
    let mut out = cols.iter().map(|c| csv_cell(&Value::String(c.clone()))).collect::<Vec<_>>().join(",");
    out.push('\n');
    for row in g.rows {
        out.push_str(&row.iter().map(csv_cell).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

/// Splits CSV text into rows of cells (RFC 4180 quoting).
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            ',' => row.push(std::mem::take(&mut cell)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|r| !(r.len() == 1 && r[0].is_empty()));
    rows
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CsvImport {
    pub updated: usize,
    pub unchanged: usize,
    pub errors: Vec<String>,
}

/// Applies a CSV of a table to existing records, matched by `id`. Rows for
/// unknown ids are reported, not created. Changes to `frozen` columns are
/// refused.
pub fn import_csv(world: &mut World, _pack: &Pack, table: Table, text: &str, frozen: &[&str]) -> Result<CsvImport, String> {
    let rows = parse_csv(text);
    let header = rows.first().ok_or("the file is empty")?.clone();
    let id_col = header.iter().position(|h| h == "id").ok_or("the CSV needs an id column")?;
    let mut out = CsvImport::default();
    for (n, row) in rows.iter().enumerate().skip(1) {
        let Some(id) = row.get(id_col).and_then(|s| s.trim().parse::<Id>().ok()) else {
            out.errors.push(format!("row {}: no id", n + 1));
            continue;
        };
        let Some(current) = record(world, table, id) else {
            out.errors.push(format!("row {}: no record with id {id}", n + 1));
            continue;
        };
        let changes: Vec<(String, Value)> = header
            .iter()
            .zip(row.iter())
            .filter(|(h, _)| h.as_str() != "id")
            .filter(|(h, cell)| {
                let now = current.pointer(&pointer(h)).cloned().unwrap_or(Value::Null);
                let raw = serde_json::to_string(&now).unwrap_or_default();
                csv_cell(&now) != csv_cell(&Value::String((*cell).clone())) && raw != **cell
            })
            .map(|(h, cell)| (h.clone(), Value::String(cell.clone())))
            .collect();
        if changes.is_empty() {
            out.unchanged += 1;
            continue;
        }
        if let Some((k, _)) = changes.iter().find(|(k, _)| frozen.contains(&k.as_str())) {
            out.errors.push(format!("row {} (id {id}): {k} cannot change now", n + 1));
            continue;
        }
        match apply(world, table, id, &changes) {
            Ok(_) => out.updated += 1,
            Err(e) => out.errors.push(format!("row {} (id {id}): {e}", n + 1)),
        }
    }
    Ok(out)
}

/// Rough per-table counts for the editor's home view.
pub fn table_counts(world: &World) -> Vec<(Table, usize)> {
    Table::ALL.iter().map(|&t| (t, records(world, t).len())).collect()
}

/// A short readable label for a record, for pickers.
pub fn label(world: &World, table: Table, id: Id) -> String {
    let Some(r) = record(world, table, id) else { return String::new() };
    if let Some(n) = r.get("name").and_then(Value::as_str) {
        return n.to_string();
    }
    if let Some(p) = r.get("person") {
        let f = p.get("first_name").and_then(Value::as_str).unwrap_or("");
        let l = p.get("last_name").and_then(Value::as_str).unwrap_or("");
        return format!("{f} {l}");
    }
    format!("{} {id}", table.key())
}

/// The record a pack fails on, for the error message: "players[5123] (id
/// 18917, Jan Kowalski): unknown variant ...". None when every record reads
/// on its own (the problem is elsewhere).
fn locate_error(head: &serde_json::Value) -> Option<String> {
    use serde_json::Value;
    fn first_bad<T: serde::de::DeserializeOwned>(head: &Value, table: &str) -> Option<String> {
        let list = head.pointer(&format!("/world/{table}"))?.as_array()?;
        list.iter().enumerate().find_map(|(i, rec)| {
            let err = T::deserialize(rec).err()?;
            let id = rec.get("id").map(|v| v.to_string()).unwrap_or_else(|| "?".into());
            let name = rec
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    let p = rec.get("person")?;
                    Some(format!("{} {}", p.get("first_name")?.as_str()?, p.get("last_name")?.as_str()?).trim().to_string())
                })
                .unwrap_or_default();
            Some(format!("{table}[{i}] (id {id}{}): {err}", if name.is_empty() { String::new() } else { format!(", {name}") }))
        })
    }
    first_bad::<crate::model::Player>(head, "players")
        .or_else(|| first_bad::<crate::model::Staff>(head, "staff"))
        .or_else(|| first_bad::<crate::model::Club>(head, "clubs"))
        .or_else(|| first_bad::<crate::model::Competition>(head, "competitions"))
        .or_else(|| first_bad::<crate::model::Nation>(head, "nations"))
        .or_else(|| first_bad::<crate::model::Stadium>(head, "stadiums"))
        .or_else(|| first_bad::<crate::model::Owner>(head, "owners"))
        .or_else(|| first_bad::<crate::model::Referee>(head, "referees"))
        .or_else(|| first_bad::<crate::model::FutureTransfer>(head, "future_transfers"))
        .or_else(|| first_bad::<crate::model::StartingBan>(head, "starting_bans"))
        .or_else(|| first_bad::<crate::model::StartingInjury>(head, "starting_injuries"))
}
