//! Tidying a world pack on import. Real-data packs built from scraped
//! sources come with markup left in names, one-name players typed twice,
//! personalities in an older nested shape and no U21 squads; nations with
//! no nation pack need name pools of their own. Every fix here is safe on
//! any pack: a clean pack, or a world exported from this game, comes
//! through unchanged.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::model::{Id, NamePool, Person, SquadRole, World};
use crate::pack::Pack;
use crate::rng::Rng;

/// Tables whose people carry a personality.
const PEOPLE: [&str; 5] = ["staff", "owners", "referees", "agents", "journalists"];

/// Fixes on the raw JSON, before it is read into a world: personalities
/// written as a nested `personality` object (older packs) are lifted to the
/// record itself, where the model keeps them, so they are not lost and
/// rolled again. A trait the record already has keeps its value.
pub fn raw(head: &mut Value) -> Vec<String> {
    let mut notes = Vec::new();
    for table in PEOPLE {
        let Some(records) = head.pointer_mut(&format!("/world/{table}")).and_then(Value::as_array_mut) else { continue };
        let mut lifted = 0;
        for rec in records.iter_mut() {
            let Some(obj) = rec.as_object_mut() else { continue };
            let Some(Value::Object(traits)) = obj.remove("personality") else { continue };
            for (k, v) in traits {
                obj.entry(k).or_insert(v);
            }
            lifted += 1;
        }
        if lifted > 0 {
            notes.push(format!("Kept the personalities of {lifted} {}", table.replace('_', " ")));
        }
    }
    notes
}

/// Fixes on the world once read. Returns a note for each kind of fix made.
pub fn world(world: &mut World, pack: &Pack) -> Vec<String> {
    let mut notes = Vec::new();
    let names = clean_people(world);
    if names > 0 {
        notes.push(format!("Tidied {names} names (markup, one-name players)"));
    }
    let grounds = clean_stadiums(world);
    if grounds > 0 {
        notes.push(format!("Renamed {grounds} stadiums whose names were not names"));
    }
    let u21 = u21_from_youth(world);
    if u21 > 0 {
        notes.push(format!("Moved {u21} youth players aged 18 or over to the U21 squads"));
    }
    let pools = build_name_pools(world, pack);
    if pools > 0 {
        notes.push(format!("Made name pools for {pools} nations without a nation pack"));
    }
    let parked = park_other_confederations(world);
    if parked > 0 {
        notes.push(format!("Set aside {parked} continental cups outside the home confederation"));
    }
    notes
}

// ------------------------------------------------------------------ names

/// A name part without wiki markup ("[[Ousmane") or a disambiguation
/// ("Camara (footballer, born 2006)").
pub fn clean_part(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0u32;
    for ch in s.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '[' | ']' | '{' | '}' | '|' => {}
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cleans one person's names. One-name players keep the name as their last
/// name and as the name they are known by; in a real-data world a name
/// typed twice ("Robinho Robinho") is one too (generated worlds can make a
/// "Morgan Morgan" on purpose). True when anything changed.
fn clean_person(p: &mut Person, doubled_is_one_name: bool) -> bool {
    let (mut first, mut last) = (clean_part(&p.first_name), clean_part(&p.last_name));
    if first.is_empty() && last.is_empty() {
        return false;
    }
    if last.is_empty() {
        last = std::mem::take(&mut first);
    }
    if doubled_is_one_name && first == last {
        first.clear();
    }
    let one_name = first.is_empty() && p.identity.known_as.as_deref().is_none_or(|k| k.trim().is_empty());
    if first == p.first_name && last == p.last_name && !one_name {
        return false;
    }
    if one_name {
        p.identity.known_as = Some(last.clone());
    }
    p.first_name = first;
    p.last_name = last;
    true
}

fn clean_people(world: &mut World) -> usize {
    let doubled = !world.meta.provenance.fictional;
    let mut n = 0;
    let people = world
        .players
        .iter_mut()
        .map(|x| &mut x.person)
        .chain(world.staff.iter_mut().map(|x| &mut x.person))
        .chain(world.owners.iter_mut().map(|x| &mut x.person))
        .chain(world.referees.iter_mut().map(|x| &mut x.person))
        .chain(world.agents.iter_mut().map(|x| &mut x.person))
        .chain(world.journalists.iter_mut().map(|x| &mut x.person));
    for p in people {
        if clean_person(p, doubled) {
            n += 1;
        }
    }
    n
}

/// Stadium names that are markup or a number ("| capacity =", "5,000")
/// become the club's name plus "Stadium" (or the town's).
fn clean_stadiums(world: &mut World) -> usize {
    let owners: BTreeMap<Id, String> = world.clubs.iter().map(|c| (c.stadium_id, c.name.clone())).collect();
    let mut n = 0;
    for s in world.stadiums.iter_mut() {
        let junk = s.name.contains(['|', '=', '[', ']', '{', '}']) || !s.name.chars().any(char::is_alphabetic);
        if !junk {
            continue;
        }
        let base = owners.get(&s.id).cloned().unwrap_or_else(|| s.town.clone());
        s.name = format!("{base} Stadium");
        n += 1;
    }
    n
}

// ------------------------------------------------------------------ squads

/// A world with no U21 squads (packs keep only senior and youth): youth
/// players aged 18 or over move up to the U21s. Nobody is invented, and the
/// load step that would otherwise make U21 squads up finds them in place.
fn u21_from_youth(world: &mut World) -> usize {
    if world.players.iter().any(|p| p.squad == SquadRole::Reserve) {
        return 0;
    }
    let today = world.today();
    let mut n = 0;
    for p in world.players.iter_mut() {
        if p.squad == SquadRole::Youth && p.club_id.is_some() && p.person.birth_date.age_on(today) >= 18 {
            p.squad = SquadRole::Reserve;
            if let Some(c) = p.contract.as_mut() {
                c.squad_number = None;
            }
            n += 1;
        }
    }
    n
}

// ------------------------------------------------------------- name pools

/// The fewest different surnames a nation needs for a pool of its own.
const MIN_SURNAMES: usize = 20;

/// For each nation with clubs but no nation pack, the first and last names
/// of its own players, so youngsters and staff made there later are named
/// like the nation instead of like the home pack.
fn build_name_pools(world: &mut World, pack: &Pack) -> usize {
    let nations: BTreeSet<String> = world.clubs.iter().map(|c| c.nation.clone()).filter(|n| !n.is_empty()).collect();
    let mut pools = BTreeMap::new();
    for code in nations {
        if pack.for_nation(&code).info.nation_code == code {
            continue;
        }
        let mut first = BTreeSet::new();
        let mut last = BTreeSet::new();
        for p in world.players.iter().filter(|p| p.person.nationality == code) {
            if !p.person.first_name.trim().is_empty() {
                first.insert(p.person.first_name.clone());
            }
            if !p.person.last_name.trim().is_empty() {
                last.insert(p.person.last_name.clone());
            }
        }
        if last.len() >= MIN_SURNAMES {
            pools.insert(code, NamePool { first: first.into_iter().collect(), last: last.into_iter().collect() });
        }
    }
    let n = pools.len();
    world.meta.name_pools = pools;
    n
}

/// Gives people the generator has just made (ids from `players_from` and
/// `staff_from` on) at clubs of a nation with a name pool a name from that
/// pool and the nation's nationality. Worlds without pools are untouched.
pub fn localise_new_people(world: &mut World, players_from: Id, staff_from: Id) {
    if world.meta.name_pools.is_empty() {
        return;
    }
    let nation_of: BTreeMap<Id, String> = world.clubs.iter().map(|c| (c.id, c.nation.clone())).collect();
    let seed = world.meta.seed;
    let pools = &world.meta.name_pools;
    let rename = |p: &mut Person, club: Option<Id>, label: String| {
        let Some(nation) = club.and_then(|c| nation_of.get(&c)) else { return };
        let Some(pool) = pools.get(nation) else { return };
        let mut rng = Rng::new(seed).fork(&label);
        p.first_name = if pool.first.is_empty() { String::new() } else { rng.pick(&pool.first).clone() };
        p.last_name = rng.pick(&pool.last).clone();
        p.nationality = nation.clone();
        p.identity.known_as = p.first_name.is_empty().then(|| p.last_name.clone());
        p.identity.other_nationalities.clear();
    };
    for pl in world.players.iter_mut().filter(|p| p.id >= players_from) {
        rename(&mut pl.person, pl.club_id, format!("pool-player-{}", pl.id));
    }
    for s in world.staff.iter_mut().filter(|s| s.id >= staff_from) {
        rename(&mut s.person, s.club_id, format!("pool-staff-{}", s.id));
    }
}

/// The next player and staff ids, to hand to [`localise_new_people`] once
/// the generator has run.
pub fn next_ids(world: &World) -> (Id, Id) {
    (world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1, world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1)
}

// ------------------------------------------------------------ continental

/// Continental cups whose places all belong to nations outside the home
/// nation's confederation (the Libertadores in a world played from
/// England) are set aside: they lose their continental style, so the club
/// season leaves them out, until cups per confederation are built. Cups
/// without places (generated worlds) are never touched. The pack keeps
/// them, so a later import with that work done brings them back.
fn park_other_confederations(world: &mut World) -> usize {
    let conf: BTreeMap<String, Option<Id>> = world.nations.iter().map(|n| (n.code.clone(), n.record.profile.confederation)).collect();
    let home = world.nations.iter().find(|n| n.name == world.meta.country).and_then(|n| n.record.profile.confederation);
    let Some(home) = home else { return 0 };
    let outside = |code: &str| conf.get(code).copied().flatten().is_some_and(|c| c != home);
    let mut n = 0;
    for c in world.competitions.iter_mut().filter(|c| c.is_continental() && !c.places.is_empty()) {
        if c.places.keys().all(|code| outside(code)) {
            c.cup_style = None;
            n += 1;
        }
    }
    // The season plays the first super cup only (the home confederation's
    // in a pack listing it first); in a world with cups set aside, the
    // other confederations' super cups go too.
    if n > 0 {
        let mut supers = world.competitions.iter_mut().filter(|c| c.is_continental_super());
        supers.next();
        for c in supers {
            c.cup_style = None;
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_and_disambiguations_go() {
        assert_eq!(clean_part("[[Ousmane"), "Ousmane");
        assert_eq!(clean_part("Camara (footballer, born 2006)"), "Camara");
        assert_eq!(clean_part("(footballer, born 1995)"), "");
        assert_eq!(clean_part("Šarić (footballer)"), "Šarić");
        assert_eq!(clean_part("Jefferson Júnior"), "Jefferson Júnior");
    }
}
