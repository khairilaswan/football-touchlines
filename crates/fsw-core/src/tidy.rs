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
    notes.extend(choices(head));
    let dates = birth_dates(head);
    if dates > 0 {
        notes.push(format!("Set {dates} birth dates with no month or day to 1 July of the year"));
    }
    let (mapped, kept) = player_traits(head);
    if mapped > 0 {
        notes.push(format!("Read {mapped} player traits under the game's own trait names"));
    }
    if kept > 0 {
        notes.push(format!("Kept {kept} player traits the game has no match for yet (in source_traits)"));
    }
    notes
}

// --------------------------------------------------------------- choices

/// "Squad Player", "squad-player" and "squad_player" alike.
fn plain(s: &str) -> String {
    s.trim().to_ascii_lowercase().replace([' ', '-'], "_")
}

/// A squad status as the game names it, from the game's own name or a
/// source database's (FM: "key player", "squad player", "fringe" ...).
pub fn squad_status(s: &str) -> Option<&'static str> {
    Some(match plain(s).as_str() {
        "star" | "star_player" => "star",
        "key" | "key_player" | "important" | "important_player" => "key",
        "regular" | "regular_starter" | "first_team" | "first_team_regular" | "starter" => "regular",
        "rotation" | "squad" | "squad_player" | "squad_rotation" | "rotation_player" => "rotation",
        "backup" | "fringe" | "fringe_player" | "emergency" | "emergency_backup" | "not_needed" => "backup",
        "prospect" | "youngster" | "hot_prospect" | "decent_young_player" | "young_player" | "youth" => "prospect",
        _ => return None,
    })
}

/// What fans expect, from the game's names or a board-style one.
pub fn fan_expectation(s: &str) -> Option<&'static str> {
    Some(match plain(s).as_str() {
        "survive" | "stay_up" | "avoid_relegation" | "survival" => "survive",
        "mid_table" | "midtable" | "mid_table_finish" => "mid_table",
        "challenge" | "top_half" | "europe" | "continental" | "qualify_for_europe" | "challenge_for_europe" | "top_four" | "top_six" => "challenge",
        "promotion" | "push_for_promotion" | "win_promotion" => "promotion",
        "title" | "win_title" | "win_the_league" | "win_league" | "champions" | "challenge_for_title" => "title",
        "dominate" | "win_everything" | "domination" => "dominate",
        _ => return None,
    })
}

/// What the board expects, from the game's names or a fan-style one.
pub fn board_expectation(s: &str) -> Option<&'static str> {
    Some(match plain(s).as_str() {
        "survive" | "stay_up" | "avoid_relegation" | "survival" => "survive",
        "mid_table" | "midtable" | "mid_table_finish" => "mid_table",
        "promotion" | "push_for_promotion" | "win_promotion" => "promotion",
        "top_half" | "challenge" | "top_four" | "top_six" => "top_half",
        "title" | "win_title" | "win_the_league" | "win_league" | "champions" | "challenge_for_title" | "dominate" | "win_everything" => "title",
        "europe" | "continental" | "qualify_for_europe" | "challenge_for_europe" => "europe",
        _ => return None,
    })
}

/// Choice fields under the game's own names: a source's names mapped
/// over, anything with no match cleared (or, where a value is required,
/// set to a neutral one) instead of failing the whole import. Returns one
/// note per field that changed.
fn choices(head: &mut Value) -> Vec<String> {
    type Map = fn(&str) -> Option<&'static str>;
    // (table, path inside each record, mapping, value when unknown: None clears it)
    let fields: [(&str, &str, Map, Option<&str>); 6] = [
        ("players", "/contract/status", squad_status, None),
        ("staff", "/contract/status", squad_status, None),
        ("players", "/loan/playing_time", squad_status, None),
        ("future_transfers", "/role", squad_status, Some("rotation")),
        ("clubs", "/supporters/expectation", fan_expectation, None),
        ("clubs", "/board_expectation", board_expectation, None),
    ];
    let mut notes = Vec::new();
    for (table, path, map, fallback) in fields {
        let Some(records) = head.pointer_mut(&format!("/world/{table}")).and_then(Value::as_array_mut) else { continue };
        let mut mapped: BTreeMap<String, (String, usize)> = BTreeMap::new();
        let mut unknown: BTreeMap<String, usize> = BTreeMap::new();
        for rec in records.iter_mut() {
            let (parent, key) = path.rsplit_once('/').unwrap_or(("", path));
            let Some(obj) = (if parent.is_empty() { Some(&mut *rec) } else { rec.pointer_mut(parent) }).and_then(Value::as_object_mut) else { continue };
            let Some(Value::String(v)) = obj.get(key) else { continue };
            let v = v.clone();
            match map(&v) {
                Some(game) if game == v => {}
                Some(game) => {
                    obj.insert(key.into(), Value::String(game.into()));
                    mapped.entry(v).or_insert((game.to_string(), 0)).1 += 1;
                }
                None => {
                    match fallback {
                        Some(f) => obj.insert(key.into(), Value::String(f.into())),
                        None => obj.remove(key),
                    };
                    *unknown.entry(v).or_default() += 1;
                }
            }
        }
        let field = format!("{table}{}", path.replace('/', "."));
        if !mapped.is_empty() {
            let list: Vec<String> = mapped.iter().map(|(from, (to, n))| format!("{from} as {to} ({n})")).collect();
            notes.push(format!("Read {field} {}", list.join(", ")));
        }
        if !unknown.is_empty() {
            let list: Vec<String> = unknown.iter().map(|(v, n)| format!("{v} ({n})")).collect();
            let what = fallback.map(|f| format!("set to {f}")).unwrap_or_else(|| "left unset".into());
            notes.push(format!("Unknown {field} values {what}: {}", list.join(", ")));
        }
    }
    notes
}

/// Birth dates written with no month or day ("2006-00-00"): the middle of
/// the year, so the age is right within six months.
fn birth_dates(head: &mut Value) -> usize {
    let mut fixed = 0;
    for table in std::iter::once("players").chain(PEOPLE.iter().copied()) {
        let Some(records) = head.pointer_mut(&format!("/world/{table}")).and_then(Value::as_array_mut) else { continue };
        for rec in records.iter_mut() {
            let Some(Value::String(d)) = rec.pointer_mut("/person/birth_date") else { continue };
            if crate::date::Date::parse(d).is_some() {
                continue;
            }
            let year: Option<i32> = d.get(..4).and_then(|y| y.parse().ok());
            if let Some(y) = year {
                *d = format!("{y:04}-07-01");
                fixed += 1;
            }
        }
    }
    fixed
}

/// Trait names a source database uses for one the game knows.
const TRAIT_SYNONYMS: &[(&str, &str)] = &[
    ("tries_killer_balls_often", "tries_killer_balls"),
    ("marks_opponent_tightly", "marks_tightly"),
    ("cuts_inside_from_left_wing", "cuts_inside"),
    ("cuts_inside_from_right_wing", "cuts_inside"),
    ("runs_with_ball_often", "runs_with_ball"),
    ("runs_with_ball_down_flank", "runs_with_ball"),
    ("runs_with_ball_down_left", "runs_with_ball"),
    ("runs_with_ball_down_right", "runs_with_ball"),
    ("runs_with_ball_through_centre", "runs_with_ball"),
    ("gets_forward_whenever_possible", "gets_forward"),
    ("likes_to_try_to_beat_offside_trap", "beats_offside_trap"),
    ("shoots_with_power", "powers_shots"),
    ("rushes_out_of_goal", "comes_off_line"),
    ("plays_short_passes_from_back", "plays_short_passes"),
    ("plays_short_simple_passes", "plays_short_passes"),
    ("likes_to_switch_ball_to_other_flank", "likes_to_switch_play"),
    ("tries_long_range_passes", "tries_killer_balls"),
];

/// A pack's player traits under the game's names: known ones as they are,
/// synonyms renamed, and the full original list kept in `source_traits`
/// when any had no match (so a later version can use them). Returns
/// (traits renamed, players with traits the game has no match for).
fn player_traits(head: &mut Value) -> (usize, usize) {
    let known = |t: &str| serde_json::from_value::<crate::model::PlayerTrait>(Value::String(t.to_string())).is_ok();
    let Some(players) = head.pointer_mut("/world/players").and_then(Value::as_array_mut) else { return (0, 0) };
    let (mut mapped, mut kept) = (0, 0);
    for p in players.iter_mut() {
        let Some(obj) = p.as_object_mut() else { continue };
        let Some(Value::Array(list)) = obj.get("traits") else { continue };
        let names: Vec<String> = list.iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
        if names.iter().all(|t| known(t)) {
            continue;
        }
        let mut out: Vec<String> = Vec::new();
        let mut unmatched = false;
        for t in &names {
            let game = if known(t) {
                Some(t.as_str())
            } else {
                let syn = TRAIT_SYNONYMS.iter().find(|(from, _)| from == t).map(|(_, to)| *to);
                mapped += usize::from(syn.is_some());
                syn
            };
            match game {
                Some(g) if !out.iter().any(|o| o == g) => out.push(g.to_string()),
                Some(_) => {}
                None => unmatched = true,
            }
        }
        if unmatched {
            kept += 1;
            obj.entry("source_traits").or_insert(Value::Array(names.into_iter().map(Value::String).collect()));
        }
        obj.insert("traits".into(), Value::Array(out.into_iter().map(Value::String).collect()));
    }
    (mapped, kept)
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
    let placeholders = sanitize_placeholder_names(world, Some(pack));
    if placeholders > 0 {
        notes.push(format!("Replaced {placeholders} scraped placeholder names (e.g. U19 codes)"));
    }
    let prizes = drop_token_prize_pots(world);
    if prizes > 0 {
        notes.push(format!("Dropped {prizes} league prize pots too small to be money (the league's default, in its nation's money, is used)"));
    }
    let parked = park_other_confederations(world);
    if parked > 0 {
        notes.push(format!("Set aside {parked} continental cups outside the home confederation"));
    }
    let (trained, nationalities, comp_rules) = copy_pack_fields(world);
    if trained > 0 {
        notes.push(format!("Took where {trained} players were trained from the pack's homegrown records"));
    }
    if nationalities > 0 {
        notes.push(format!("Added second nationalities for {nationalities} players"));
    }
    if comp_rules > 0 {
        notes.push(format!("Applied pack registration/financial rules to {comp_rules} competitions"));
    }
    notes
}

/// Some packs write a league prize pot like 46 or 61 (pounds): a number in
/// the wrong unit, not a prize. Anything under £10,000 for a whole league
/// is dropped, so the game's default for the division (in its nation's
/// money) is used instead.
fn drop_token_prize_pots(world: &mut World) -> usize {
    let mut n = 0;
    for c in world.competitions.iter_mut().filter(|c| c.kind == crate::model::CompetitionKind::League) {
        if c.record.money.prize_pot.is_some_and(|p| p < 10_000) {
            c.record.money.prize_pot = None;
            n += 1;
        }
    }
    n
}

/// Copies pack fields the game already has a place for: the homegrown
/// record into `youth_club` and `trained_in`, second nationalities into
/// `other_nationalities`, and competition registration/financial rules into
/// `CompetitionRules`. Fields already set are kept. Returns (players given a
/// training record, players given a nationality, competitions updated).
fn copy_pack_fields(world: &mut World) -> (usize, usize, usize) {
    let clubs: std::collections::HashSet<Id> = world.clubs.iter().map(|c| c.id).collect();
    let (mut trained, mut nationalities, mut comp_rules) = (0, 0, 0);
    for p in &mut world.players {
        let r = &mut p.record;
        if let Some(h) = &r.homegrown {
            let mut changed = false;
            if r.youth_club.is_none() {
                if let Some(c) = h.trained_at_club_id.filter(|c| clubs.contains(c)) {
                    r.youth_club = Some(c);
                    changed = true;
                }
            }
            if r.trained_in.is_none() {
                if let Some(n) = h.trained_in_nation.clone().filter(|n| !n.is_empty()) {
                    r.trained_in = Some(n);
                    changed = true;
                }
            }
            trained += usize::from(changed);
        }
        if let Some(more) = &r.second_nationalities {
            let id = &mut p.person.identity;
            let before = id.other_nationalities.len();
            for n in more {
                if *n != p.person.nationality && !id.other_nationalities.contains(n) {
                    id.other_nationalities.push(n.clone());
                }
            }
            nationalities += usize::from(id.other_nationalities.len() > before);
        }
    }
    for comp in &mut world.competitions {
        let mut changed = false;
        if let Some(reg) = comp.record.registration_rules.clone() {
            let rules = &mut comp.record.rules;
            if rules.squad_limit.is_none() && reg.max_squad_size.is_some() {
                rules.squad_limit = reg.max_squad_size;
                changed = true;
            }
            if rules.homegrown_min.is_none() && reg.min_homegrown_nation.is_some() {
                rules.homegrown_min = reg.min_homegrown_nation;
                changed = true;
            }
            if rules.foreign_limit.is_none() && reg.max_foreign_players.is_some() {
                rules.foreign_limit = reg.max_foreign_players;
                changed = true;
            }
            if reg.work_permit_required && !rules.registration.work_permits {
                rules.registration.work_permits = true;
                changed = true;
            }
        }
        if let Some(fin) = comp.record.financial_rules.clone() {
            let rules = &mut comp.record.rules;
            if rules.registration.wage_ratio_pct.is_none() && fin.squad_cost_ratio_pct.is_some() {
                rules.registration.wage_ratio_pct = fin.squad_cost_ratio_pct;
                changed = true;
            }
        }
        comp_rules += usize::from(changed);
    }
    (trained, nationalities, comp_rules)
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

/// True when `s` is a clean human first or last name (no digits, youth-team
/// suffixes like `CityU1` / `SaprissaU19-6`, club abbreviations, or code junk).
pub fn valid_person_name_part(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 28 {
        return false;
    }
    if trimmed.chars().any(|c| c.is_ascii_digit() || matches!(c, '_' | '/' | '#' | '[' | ']' | '(' | ')' | '@' | '*')) {
        return false;
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.is_empty() || words.len() > 3 {
        return false;
    }
    const BANNED_TOKENS: &[&str] = &[
        "fc",
        "cf",
        "sc",
        "cd",
        "ca",
        "ac",
        "afc",
        "bfc",
        "fk",
        "sk",
        "bk",
        "nk",
        "sd",
        "ud",
        "rc",
        "rcd",
        "club",
        "city",
        "united",
        "rovers",
        "wanderers",
        "reserves",
        "reserve",
        "academy",
        "youth",
        "juvenil",
        "cantera",
        "team",
        "ii",
        "iii",
        "b-team",
        "u18",
        "u19",
        "u20",
        "u21",
        "u23",
    ];
    for w in &words {
        let lower = w.trim_matches(|c: char| !c.is_alphabetic() && c != '-').to_ascii_lowercase();
        if lower.is_empty() {
            return false;
        }
        if BANNED_TOKENS.contains(&lower.as_str()) {
            return false;
        }
        // Catch embedded youth/club tags like "CityU" or "SaprissaU" even without digits.
        if lower.ends_with("cityu") || lower.ends_with("clubu") || lower.ends_with("fcu") {
            return false;
        }
    }
    // Reject strings with an uppercase 'U' jammed onto the end of a lowercase word (e.g. "CityU").
    let chars: Vec<char> = trimmed.chars().collect();
    for pair in chars.windows(2) {
        if pair[0].is_ascii_lowercase() && pair[1] == 'U' && trimmed.ends_with('U') {
            return false;
        }
    }
    true
}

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
            let f = p.person.first_name.trim();
            if valid_person_name_part(f) {
                first.insert(f.to_string());
            }
            let l = p.person.last_name.trim();
            if valid_person_name_part(l) {
                last.insert(l.to_string());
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
    // Filter pools on the fly as well so saves imported before this fix stop
    // drawing polluted club/youth-suffix surnames.
    let clean_pools: BTreeMap<String, (Vec<String>, Vec<String>)> = world
        .meta
        .name_pools
        .iter()
        .filter_map(|(nation, pool)| {
            let first: Vec<String> = pool.first.iter().filter(|s| valid_person_name_part(s)).cloned().collect();
            let last: Vec<String> = pool.last.iter().filter(|s| valid_person_name_part(s)).cloned().collect();
            (!last.is_empty()).then(|| (nation.clone(), (first, last)))
        })
        .collect();
    if clean_pools.is_empty() {
        return;
    }
    let rename = |p: &mut Person, club: Option<Id>, label: String| {
        let Some(nation) = club.and_then(|c| nation_of.get(&c)) else { return };
        let Some((first, last)) = clean_pools.get(nation) else { return };
        let mut rng = Rng::new(seed).fork(&label);
        p.first_name = if first.is_empty() { String::new() } else { rng.pick(first).clone() };
        p.last_name = rng.pick(last).clone();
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

/// Replaces scraped placeholder names (e.g. `"AHLU19-1"`, `"ARAU19-2"`,
/// `"CityU1"`) already present on players or staff in an imported or pre-built
/// database. Only invalid name parts are replaced, deterministically from each
/// person's nationality pool (falling back to their club's nation, the world's
/// clean pool, or a built-in international list). Safe and idempotent to call
/// on both pack import and career start.
pub fn sanitize_placeholder_names(world: &mut World, _pack: Option<&Pack>) -> usize {
    const FALLBACK_FIRST: &[&str] = &[
        "Alex", "Daniel", "David", "Gabriel", "Hugo", "Ivan", "Lucas", "Marco", "Mateo", "Miguel", "Nico", "Oliver", "Pedro", "Rafael", "Samuel", "Tomas",
    ];
    const FALLBACK_LAST: &[&str] = &[
        "Alvarez", "Costa", "Fernandez", "Garcia", "Gomez", "Lopez", "Martinez", "Mendez", "Morales", "Navarro", "Pereira", "Reyes", "Romero", "Santos", "Silva", "Torres",
    ];

    let has_bad = |p: &Person| -> bool {
        (!p.first_name.trim().is_empty() && !valid_person_name_part(&p.first_name))
            || !valid_person_name_part(&p.last_name)
            || p.identity.known_as.as_deref().is_some_and(|k| !k.trim().is_empty() && !valid_person_name_part(k))
    };

    if !world.players.iter().any(|p| has_bad(&p.person)) && !world.staff.iter().any(|s| has_bad(&s.person)) {
        return 0;
    }

    let club_nation: BTreeMap<Id, String> = world.clubs.iter().map(|c| (c.id, c.nation.clone())).collect();
    let mut by_nation: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
    for (code, pool) in &world.meta.name_pools {
        let entry = by_nation.entry(code.clone()).or_default();
        for f in &pool.first {
            let t = f.trim();
            if valid_person_name_part(t) {
                entry.0.insert(t.to_string());
            }
        }
        for l in &pool.last {
            let t = l.trim();
            if valid_person_name_part(t) {
                entry.1.insert(t.to_string());
            }
        }
    }
    for p in &world.players {
        let code = p.person.nationality.trim();
        if code.is_empty() {
            continue;
        }
        let f = p.person.first_name.trim();
        let l = p.person.last_name.trim();
        let f_ok = valid_person_name_part(f);
        let l_ok = valid_person_name_part(l);
        if f_ok || l_ok {
            let entry = by_nation.entry(code.to_string()).or_default();
            if f_ok {
                entry.0.insert(f.to_string());
            }
            if l_ok {
                entry.1.insert(l.to_string());
            }
        }
    }
    let pools: BTreeMap<String, (Vec<String>, Vec<String>)> = by_nation
        .into_iter()
        .map(|(k, (f, l))| (k, (f.into_iter().collect(), l.into_iter().collect())))
        .collect();
    let global_first: Vec<String> = pools.values().flat_map(|(f, _)| f.iter().take(8).cloned()).collect();
    let global_last: Vec<String> = pools.values().flat_map(|(_, l)| l.iter().take(12).cloned()).collect();

    let seed = world.meta.seed;
    let fix_one = |p: &mut Person, club: Option<Id>, label: String| -> bool {
        let first_bad = !p.first_name.trim().is_empty() && !valid_person_name_part(&p.first_name);
        let last_bad = !valid_person_name_part(&p.last_name);
        let known_bad = p.identity.known_as.as_deref().is_some_and(|k| !k.trim().is_empty() && !valid_person_name_part(k));
        if !first_bad && !last_bad && !known_bad {
            return false;
        }
        let nat = p.nationality.trim();
        let cnat = club.and_then(|cid| club_nation.get(&cid).map(String::as_str)).unwrap_or("");
        let mut rng = Rng::new(seed).fork(&label);
        if first_bad {
            let list = pools
                .get(nat)
                .map(|(f, _)| f.as_slice())
                .filter(|f| !f.is_empty())
                .or_else(|| pools.get(cnat).map(|(f, _)| f.as_slice()).filter(|f| !f.is_empty()))
                .or_else(|| (!global_first.is_empty()).then_some(global_first.as_slice()));
            p.first_name = match list {
                Some(items) => rng.pick(items).clone(),
                None => (*rng.pick(FALLBACK_FIRST)).to_string(),
            };
        }
        if last_bad {
            let list = pools
                .get(nat)
                .map(|(_, l)| l.as_slice())
                .filter(|l| !l.is_empty())
                .or_else(|| pools.get(cnat).map(|(_, l)| l.as_slice()).filter(|l| !l.is_empty()))
                .or_else(|| (!global_last.is_empty()).then_some(global_last.as_slice()));
            p.last_name = match list {
                Some(items) => rng.pick(items).clone(),
                None => (*rng.pick(FALLBACK_LAST)).to_string(),
            };
        }
        if known_bad {
            p.identity.known_as = None;
        }
        true
    };

    let mut fixed = 0usize;
    for pl in &mut world.players {
        if fix_one(&mut pl.person, pl.club_id, format!("clean-placeholder-player-{}", pl.id)) {
            fixed += 1;
        }
    }
    for s in &mut world.staff {
        if fix_one(&mut s.person, s.club_id, format!("clean-placeholder-staff-{}", s.id)) {
            fixed += 1;
        }
    }
    fixed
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

    #[test]
    fn person_name_part_filters_club_suffixes() {
        assert!(valid_person_name_part("Wilman"));
        assert!(valid_person_name_part("O'Connor"));
        assert!(valid_person_name_part("De Bruyne"));
        assert!(valid_person_name_part("Estêvão"));
        assert!(!valid_person_name_part("Guayaquil CityU1"));
        assert!(!valid_person_name_part("SaprissaU19-6"));
        assert!(!valid_person_name_part("AHLU19-1"));
        assert!(!valid_person_name_part("ARAU19-2"));
        assert!(!valid_person_name_part("Chelsea U21"));
        assert!(!valid_person_name_part("Arsenal FC"));
        assert!(!valid_person_name_part(""));
    }
}
