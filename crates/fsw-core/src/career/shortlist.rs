//! Structured recruitment shortlists: named lists, priority tiers, user notes,
//! optional expiry, keep-scouted upkeep, bulk actions, and proactive alerts.
//!
//! Keeps `career.market.shortlist: Vec<Id>` synchronized as the canonical flat
//! membership list so all existing consumers (agenda, talk, deals, registration,
//! duties, search badges) continue working seamlessly and legacy saves hydrate
//! automatically without migration scripts.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Id, Player, World};

use super::{market, recruit, scouting, Career};

pub const DEFAULT_LIST_ID: u32 = 1;
const MAX_LISTS: usize = 12;
const MAX_NOTE_LEN: usize = 240;
const MAX_LIST_NAME_LEN: usize = 40;
const LONG_INJURY_DAYS: u16 = 28;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    High,
    #[default]
    Medium,
    Watch,
}

impl Priority {
    pub fn label(self) -> &'static str {
        match self {
            Priority::High => "High",
            Priority::Medium => "Medium",
            Priority::Watch => "Watch",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortlistDef {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertState {
    #[serde(default)]
    pub external_bid_deal: Option<u32>,
    #[serde(default)]
    pub expiring_notified: bool,
    #[serde(default)]
    pub listed_notified: bool,
    #[serde(default)]
    pub was_long_injured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortlistEntry {
    pub lists: Vec<u32>,
    #[serde(default)]
    pub priority: Priority,
    #[serde(default)]
    pub note: String,
    pub added: Date,
    #[serde(default)]
    pub until: Option<Date>,
    #[serde(default)]
    pub keep_scouted: bool,
    #[serde(default)]
    pub alerts: AlertState,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Shortlists {
    #[serde(default)]
    pub lists: Vec<ShortlistDef>,
    #[serde(default)]
    pub entries: BTreeMap<Id, ShortlistEntry>,
    #[serde(default)]
    pub next_list_id: u32,
}

impl Shortlists {
    pub fn clear(&mut self) {
        self.lists.clear();
        self.entries.clear();
        self.next_list_id = 0;
    }

    pub fn prune(&mut self, live: &BTreeSet<Id>) {
        self.entries.retain(|id, _| live.contains(id));
    }

    fn ensure_lists(&mut self) {
        if !self.lists.iter().any(|l| l.id == DEFAULT_LIST_ID) {
            self.lists.insert(0, ShortlistDef { id: DEFAULT_LIST_ID, name: "Main".into() });
        }
        let max_id = self.lists.iter().map(|l| l.id).max().unwrap_or(DEFAULT_LIST_ID);
        if self.next_list_id <= max_id {
            self.next_list_id = max_id + 1;
        }
    }
}

fn can_edit(career: &Career) -> Result<(), String> {
    if career.sacked {
        return Err("the career is over".into());
    }
    if !career.seat.trades() {
        return Err("only the manager or director of football can edit shortlists".into());
    }
    Ok(())
}

fn is_own(career: &Career, p: &Player) -> bool {
    p.club_id == Some(career.club_id) || p.loan.as_ref().is_some_and(|l| l.parent_id == career.club_id)
}

fn season_end_date(today: Date) -> Date {
    let year = if today.month >= 7 { today.year + 1 } else { today.year };
    Date::new(year, 6, 30)
}

fn default_entry(today: Date) -> ShortlistEntry {
    ShortlistEntry {
        lists: vec![DEFAULT_LIST_ID],
        priority: Priority::Medium,
        note: String::new(),
        added: today,
        until: None,
        keep_scouted: false,
        alerts: AlertState::default(),
    }
}

/// Ensures the default list exists and keeps `career.market.shortlists` in sync
/// with `career.market.shortlist` (hydrating legacy saves and pruning stale IDs).
pub fn ensure(world: &World, career: &mut Career) {
    let today = career.date;
    career.market.shortlists.ensure_lists();
    let valid_lists: BTreeSet<u32> = career.market.shortlists.lists.iter().map(|l| l.id).collect();
    let mut seen: BTreeSet<Id> = BTreeSet::new();
    let mut keep_ids: Vec<Id> = Vec::with_capacity(career.market.shortlist.len());
    for &id in &career.market.shortlist {
        if !seen.insert(id) {
            continue;
        }
        let Some(p) = world.player(id) else { continue };
        if is_own(career, p) {
            continue;
        }
        keep_ids.push(id);
        let entry = career.market.shortlists.entries.entry(id).or_insert_with(|| default_entry(today));
        entry.lists.retain(|lid| valid_lists.contains(lid));
        entry.lists.sort_unstable();
        entry.lists.dedup();
        if entry.lists.is_empty() {
            entry.lists.push(DEFAULT_LIST_ID);
        }
    }
    career.market.shortlist = keep_ids;
    let active: BTreeSet<Id> = career.market.shortlist.iter().copied().collect();
    career.market.shortlists.entries.retain(|id, _| active.contains(id));
}

// ------------------------------------------------------------------- lists

pub fn create_list(world: &World, career: &mut Career, name: &str) -> Result<ShortlistDef, String> {
    can_edit(career)?;
    ensure(world, career);
    let clean = name.trim();
    if clean.is_empty() {
        return Err("Enter a name for the shortlist.".into());
    }
    if clean.chars().count() > MAX_LIST_NAME_LEN {
        return Err(format!("Shortlist name must be at most {MAX_LIST_NAME_LEN} characters."));
    }
    if career.market.shortlists.lists.len() >= MAX_LISTS {
        return Err(format!("You can have at most {MAX_LISTS} shortlists."));
    }
    let lower = clean.to_lowercase();
    if career.market.shortlists.lists.iter().any(|l| l.name.to_lowercase() == lower) {
        return Err("A shortlist with that name already exists.".into());
    }
    let id = career.market.shortlists.next_list_id;
    career.market.shortlists.next_list_id = id + 1;
    let def = ShortlistDef { id, name: clean.to_string() };
    career.market.shortlists.lists.push(def.clone());
    Ok(def)
}

pub fn rename_list(world: &World, career: &mut Career, list_id: u32, name: &str) -> Result<(), String> {
    can_edit(career)?;
    ensure(world, career);
    let clean = name.trim();
    if clean.is_empty() {
        return Err("Enter a name for the shortlist.".into());
    }
    if clean.chars().count() > MAX_LIST_NAME_LEN {
        return Err(format!("Shortlist name must be at most {MAX_LIST_NAME_LEN} characters."));
    }
    let lower = clean.to_lowercase();
    if career.market.shortlists.lists.iter().any(|l| l.id != list_id && l.name.to_lowercase() == lower) {
        return Err("A shortlist with that name already exists.".into());
    }
    let Some(list) = career.market.shortlists.lists.iter_mut().find(|l| l.id == list_id) else {
        return Err("Shortlist not found.".into());
    };
    list.name = clean.to_string();
    Ok(())
}

pub fn delete_list(world: &World, career: &mut Career, list_id: u32) -> Result<(), String> {
    can_edit(career)?;
    ensure(world, career);
    if list_id == DEFAULT_LIST_ID {
        return Err("The main shortlist cannot be deleted.".into());
    }
    let before = career.market.shortlists.lists.len();
    career.market.shortlists.lists.retain(|l| l.id != list_id);
    if career.market.shortlists.lists.len() == before {
        return Err("Shortlist not found.".into());
    }
    for entry in career.market.shortlists.entries.values_mut() {
        entry.lists.retain(|&id| id != list_id);
        if entry.lists.is_empty() {
            entry.lists.push(DEFAULT_LIST_ID);
        }
    }
    Ok(())
}

// ----------------------------------------------------------------- entries

/// Patch applied to a single shortlist entry.
/// `expiry_days`: `None` leaves expiry unchanged, `Some(0)` clears expiry
/// (indefinite), `Some(-1)` sets expiry to end of season (June 30), and
/// `Some(n > 0)` sets expiry to `today + n` days.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct EntryPatch {
    pub priority: Option<Priority>,
    pub note: Option<String>,
    pub lists: Option<Vec<u32>>,
    pub keep_scouted: Option<bool>,
    pub expiry_days: Option<i64>,
}

pub fn update_entry(world: &World, career: &mut Career, player_id: Id, patch: EntryPatch) -> Result<(), String> {
    can_edit(career)?;
    ensure(world, career);
    let p = world.player(player_id).ok_or("unknown player")?;
    if is_own(career, p) {
        return Err("You cannot shortlist a player at your own club.".into());
    }
    if !career.market.shortlist.contains(&player_id) {
        career.market.shortlist.push(player_id);
    }
    let today = career.date;
    let valid_lists: BTreeSet<u32> = career.market.shortlists.lists.iter().map(|l| l.id).collect();
    let entry = career.market.shortlists.entries.entry(player_id).or_insert_with(|| default_entry(today));
    if let Some(pri) = patch.priority {
        entry.priority = pri;
    }
    if let Some(note) = patch.note {
        let trimmed: String = note.trim().chars().take(MAX_NOTE_LEN).collect();
        entry.note = trimmed;
    }
    if let Some(mut lists) = patch.lists {
        lists.retain(|id| valid_lists.contains(id));
        lists.sort_unstable();
        lists.dedup();
        if lists.is_empty() {
            lists.push(DEFAULT_LIST_ID);
        }
        entry.lists = lists;
    }
    if let Some(ks) = patch.keep_scouted {
        entry.keep_scouted = ks;
    }
    if let Some(days) = patch.expiry_days {
        entry.until = if days == 0 {
            None
        } else if days < 0 {
            Some(season_end_date(today))
        } else {
            Some(today.add_days(days.min(3650)))
        };
    }
    Ok(())
}

// ------------------------------------------------------------ bulk actions

pub fn bulk_remove(world: &World, career: &mut Career, ids: &[Id]) -> Result<usize, String> {
    can_edit(career)?;
    ensure(world, career);
    let remove_set: BTreeSet<Id> = ids.iter().copied().collect();
    let before = career.market.shortlist.len();
    career.market.shortlist.retain(|id| !remove_set.contains(id));
    for id in &remove_set {
        career.market.shortlists.entries.remove(id);
    }
    Ok(before.saturating_sub(career.market.shortlist.len()))
}

pub fn bulk_set_list(world: &World, career: &mut Career, ids: &[Id], list_id: u32, add: bool) -> Result<usize, String> {
    can_edit(career)?;
    ensure(world, career);
    if !career.market.shortlists.lists.iter().any(|l| l.id == list_id) {
        return Err("Shortlist not found.".into());
    }
    let mut changed = 0usize;
    for &id in ids {
        let Some(entry) = career.market.shortlists.entries.get_mut(&id) else { continue };
        if add {
            if !entry.lists.contains(&list_id) {
                entry.lists.push(list_id);
                entry.lists.sort_unstable();
                changed += 1;
            }
        } else if entry.lists.contains(&list_id) {
            entry.lists.retain(|&x| x != list_id);
            if entry.lists.is_empty() {
                entry.lists.push(DEFAULT_LIST_ID);
            }
            changed += 1;
        }
    }
    Ok(changed)
}

pub fn bulk_set_priority(world: &World, career: &mut Career, ids: &[Id], priority: Priority) -> Result<usize, String> {
    can_edit(career)?;
    ensure(world, career);
    let mut changed = 0usize;
    for &id in ids {
        if let Some(entry) = career.market.shortlists.entries.get_mut(&id) {
            if entry.priority != priority {
                entry.priority = priority;
                changed += 1;
            }
        }
    }
    Ok(changed)
}

#[derive(Debug, Clone, Serialize)]
pub struct BulkScoutResult {
    pub started: usize,
    pub skipped: usize,
    pub failed: usize,
    pub message: String,
}

pub fn bulk_scout(world: &World, career: &mut Career, ids: &[Id]) -> Result<BulkScoutResult, String> {
    can_edit(career)?;
    ensure(world, career);
    let mut started = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut first_err: Option<String> = None;
    for &id in ids {
        let Some(p) = world.player(id) else {
            skipped += 1;
            continue;
        };
        if is_own(career, p) {
            skipped += 1;
            continue;
        }
        let pending = career.market.scouting.iter().any(|r| r.player_id == id && r.ready > career.date);
        if pending || recruit::knowledge(world, career, p) >= 100 {
            skipped += 1;
            continue;
        }
        match market::scout(world, career, id) {
            Ok(_) => started += 1,
            Err(e) => {
                failed += 1;
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }
    let message = if started > 0 && failed == 0 {
        format!("Scouting started on {started} player{}.", if started == 1 { "" } else { "s" })
    } else if started > 0 {
        format!(
            "Scouting started on {started} player{}; {failed} could not be started ({}).",
            if started == 1 { "" } else { "s" },
            first_err.unwrap_or_default()
        )
    } else if let Some(err) = first_err {
        err
    } else {
        "All selected players are already scouted or being watched.".into()
    };
    Ok(BulkScoutResult { started, skipped, failed, message })
}

// ------------------------------------------------------------- daily upkeep

/// Daily shortlist upkeep: expires timed entries, sends deduplicated proactive
/// alerts (external bid, final 6 months of contract, transfer-listed, recovery
/// from a long injury), and refreshes `keep_scouted` entries on Mondays.
pub fn daily(world: &World, career: &mut Career) {
    if career.market.shortlist.is_empty() {
        return;
    }
    ensure(world, career);
    let today = career.date;

    // 1. Expire timed entries.
    let expired: Vec<Id> = career
        .market
        .shortlists
        .entries
        .iter()
        .filter_map(|(&id, e)| e.until.is_some_and(|d| d < today).then_some(id))
        .collect();
    if !expired.is_empty() {
        let mut names: Vec<String> = Vec::new();
        for id in &expired {
            if let Some(p) = world.player(*id) {
                names.push(p.person.full_name());
            }
            career.market.shortlists.entries.remove(id);
        }
        let exp_set: BTreeSet<Id> = expired.into_iter().collect();
        career.market.shortlist.retain(|id| !exp_set.contains(id));
        if !names.is_empty() {
            career.message(
                "Scouting",
                "Shortlist entries expired",
                format!("Removed from your shortlist after reaching their expiry date: {}.", names.join(", ")),
            );
        }
    }

    // 2. Proactive alerts.
    let ids: Vec<Id> = career.market.shortlist.clone();
    let club = career.club_id;
    let mut alerts: Vec<(&'static str, String)> = Vec::new();
    for pid in &ids {
        let Some(p) = world.player(*pid) else { continue };
        let name = p.person.full_name();
        let club_name = p
            .club_id
            .and_then(|cid| world.club(cid))
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "his club".into());

        // External open bid from another club.
        let ext_bid = career
            .market
            .deals
            .iter()
            .find(|d| d.player_id == *pid && d.open() && d.to != club)
            .map(|d| (d.id, d.to));

        // Final 6 months of contract.
        let expiring = p.contract.as_ref().is_some_and(|c| {
            let left = today.days_until(c.expires);
            left > 0 && left <= 183
        });

        // Transfer-listed.
        let listed = career.market.listed.contains(pid);

        // Injury tracking.
        let inj_days = career.players.get(pid).map(|s| s.injury_days).unwrap_or(0);

        let Some(entry) = career.market.shortlists.entries.get_mut(pid) else { continue };

        if let Some((deal_id, buyer_id)) = ext_bid {
            if entry.alerts.external_bid_deal != Some(deal_id) {
                entry.alerts.external_bid_deal = Some(deal_id);
                let buyer = world.club(buyer_id).map(|c| c.name.as_str()).unwrap_or("Another club");
                alerts.push((
                    "Bid made for shortlisted player",
                    format!("{buyer} have tabled a bid for {name}, who is on your shortlist."),
                ));
            }
        }

        if expiring {
            if !entry.alerts.expiring_notified {
                entry.alerts.expiring_notified = true;
                alerts.push((
                    "Shortlisted player's contract expiring",
                    format!("{name} has entered the final six months of his contract at {club_name}."),
                ));
            }
        } else {
            entry.alerts.expiring_notified = false;
        }

        if listed {
            if !entry.alerts.listed_notified {
                entry.alerts.listed_notified = true;
                alerts.push((
                    "Shortlisted player transfer-listed",
                    format!("{name} has been placed on the transfer list by {club_name}."),
                ));
            }
        } else {
            entry.alerts.listed_notified = false;
        }

        if inj_days >= LONG_INJURY_DAYS {
            entry.alerts.was_long_injured = true;
        } else if inj_days == 0 && entry.alerts.was_long_injured {
            entry.alerts.was_long_injured = false;
            alerts.push((
                "Shortlisted player back from injury",
                format!("{name} has returned to full fitness after a long injury lay-off."),
            ));
        }
    }
    for (subject, body) in alerts {
        career.message("Scouting", subject, body);
    }

    // 3. Weekly `keep_scouted` refresh on Mondays (bounded, respects scout pool & abroad rules).
    if today.weekday() == 0 && !career.sacked && career.seat.trades() {
        let has_scouts = world.club_staff(club).any(scouting::people::is_scout);
        if has_scouts {
            let home = scouting::home_nation(world, career);
            let abroad_ok = scouting::network::abroad_allowed(career);
            let mut started = 0usize;
            for pid in ids {
                if started >= 2 {
                    break;
                }
                let keep = career.market.shortlists.entries.get(&pid).is_some_and(|e| e.keep_scouted);
                if !keep {
                    continue;
                }
                let Some(p) = world.player(pid) else { continue };
                if recruit::knowledge(world, career, p) >= 85 {
                    continue;
                }
                if career.market.scouting.iter().any(|r| r.player_id == pid && r.ready > today) {
                    continue;
                }
                let p_nation = p
                    .club_id
                    .and_then(|cid| world.club(cid))
                    .map(|c| c.nation.as_str())
                    .unwrap_or(p.person.nationality.as_str());
                if p_nation != home && !abroad_ok {
                    continue;
                }
                if market::scout(world, career, pid).is_ok() {
                    started += 1;
                }
            }
        }
    }
}

// -------------------------------------------------------------------- view

#[derive(Debug, Clone, Serialize)]
pub struct ShortlistItemView {
    #[serde(flatten)]
    pub row: scouting::view::Row,
    pub lists: Vec<u32>,
    pub priority: Priority,
    pub note: String,
    pub added: Date,
    pub until: Option<Date>,
    pub keep_scouted: bool,
    pub transfer_listed: bool,
    pub loan_listed: bool,
    pub injured_days: u16,
    pub has_external_bid: bool,
    pub contract_days_left: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShortlistView {
    pub lists: Vec<ShortlistDef>,
    pub items: Vec<ShortlistItemView>,
    pub default_list_id: u32,
}

pub fn view(world: &World, career: &Career) -> ShortlistView {
    let mut lists = career.market.shortlists.lists.clone();
    if !lists.iter().any(|l| l.id == DEFAULT_LIST_ID) {
        lists.insert(0, ShortlistDef { id: DEFAULT_LIST_ID, name: "Main".into() });
    }
    let valid_lists: BTreeSet<u32> = lists.iter().map(|l| l.id).collect();
    let club = career.club_id;
    let today = career.date;
    let items: Vec<ShortlistItemView> = crate::model::squad_index::with(world, || {
        let mut seen: BTreeSet<Id> = BTreeSet::new();
        let mut out: Vec<ShortlistItemView> = career
            .market
            .shortlist
            .iter()
            .filter(|&&id| seen.insert(id))
            .filter_map(|&id| world.player(id))
            .filter(|p| !is_own(career, p))
            .map(|p| {
                let row = scouting::view::row(world, career, p);
                let entry = career.market.shortlists.entries.get(&p.id);
                let mut item_lists = entry.map(|e| e.lists.clone()).unwrap_or_else(|| vec![DEFAULT_LIST_ID]);
                item_lists.retain(|lid| valid_lists.contains(lid));
                if item_lists.is_empty() {
                    item_lists.push(DEFAULT_LIST_ID);
                }
                let has_external_bid = career
                    .market
                    .deals
                    .iter()
                    .any(|d| d.player_id == p.id && d.open() && d.to != club);
                let contract_days_left = p.contract.as_ref().map(|c| today.days_until(c.expires));
                ShortlistItemView {
                    row,
                    lists: item_lists,
                    priority: entry.map(|e| e.priority).unwrap_or_default(),
                    note: entry.map(|e| e.note.clone()).unwrap_or_default(),
                    added: entry.map(|e| e.added).unwrap_or(today),
                    until: entry.and_then(|e| e.until),
                    keep_scouted: entry.is_some_and(|e| e.keep_scouted),
                    transfer_listed: career.market.listed.contains(&p.id),
                    loan_listed: career.market.loan_listed.contains(&p.id),
                    injured_days: career.players.get(&p.id).map(|s| s.injury_days).unwrap_or(0),
                    has_external_bid,
                    contract_days_left,
                }
            })
            .collect();
        out.sort_by(|a, b| {
            a.priority
                .cmp(&b.priority)
                .then((b.row.row.current_stars + b.row.row.potential_stars).cmp(&(a.row.row.current_stars + a.row.row.potential_stars)))
                .then(a.row.row.player.id.cmp(&b.row.row.player.id))
        });
        out
    });
    ShortlistView { lists, items, default_list_id: DEFAULT_LIST_ID }
}
