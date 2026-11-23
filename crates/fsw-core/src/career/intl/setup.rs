//! Brings the world up to international football: the shadow nations (a
//! national team and a player pool, no league), the international
//! competitions, a head coach for every national team, and enough players
//! for every nation to pick a squad. Runs once per world, when a career
//! starts or an older save is loaded; a second run changes nothing.

use std::collections::BTreeMap;

use super::data::{self, NationDef};
use crate::date::Date;
use crate::model::{Competition, CompetitionKind, Id, Language, Nation, Player, Position, StaffRole, World};
use crate::pack::{CultureDef, Pack};
use crate::rng::{hash_str, Rng};

/// Nation code of the international competitions.
pub const INTL: &str = "INT";

/// Every international competition: key, name, short name, format.
pub const COMPETITIONS: [(&str, &str, &str, &str); 11] = [
    ("intl_friendly", "International friendly", "Friendly", "Friendlies arranged in the international windows."),
    (
        "ens",
        "Euro Nations Series",
        "ENS",
        "The European nations in four leagues by strength (A to D), with promotion and relegation. Group matches in September, October and November of even years; League A quarter-finals and promotion/relegation play-offs in March; the Finals Four in June. It also opens a route into the qualifying play-offs.",
    ),
    (
        "euro_crown_q",
        "Euro Crown qualifying",
        "ECQ",
        "Twelve groups of four or five, March to November. Group winners and the eight best runners-up qualify; the last places go through play-offs in March fed by the Euro Nations Series.",
    ),
    (
        "euro_crown",
        "Euro Crown",
        "EC",
        "The European championship every four years: 24 teams, six groups of four, the top two and the four best third-placed teams into the round of 16, then knockouts to the final.",
    ),
    (
        "globe_q_eur",
        "Globe Cup qualifying: Europe",
        "GCQ Europe",
        "Twelve groups of four or five. Group winners qualify; the runners-up and four Euro Nations Series group winners play four play-off paths in March for the last places.",
    ),
    ("globe_q_sam", "Globe Cup qualifying: South America", "GCQ South America", "All ten nations in one league, home and away. The top six qualify; seventh goes to the play-off tournament."),
    (
        "globe_q_nam",
        "Globe Cup qualifying: North and Central America",
        "GCQ North America",
        "Three groups of four, home and away. The best placed teams qualify (hosts take places first); the next two go to the play-off tournament.",
    ),
    ("globe_q_afr", "Globe Cup qualifying: Africa", "GCQ Africa", "Four groups of five, home and away. Winners, runners-up and the best third qualify; the next best third goes to the play-off tournament."),
    ("globe_q_asi", "Globe Cup qualifying: Asia", "GCQ Asia", "Three groups, home and away. The top two and the two best thirds qualify; the next third goes to the play-off tournament."),
    ("globe_q_oce", "Globe Cup qualifying: Oceania", "GCQ Oceania", "One group, home and away. The winner qualifies; the runner-up goes to the play-off tournament."),
    (
        "globe_cup",
        "Globe Cup",
        "GC",
        "The world championship every four years: 48 teams, twelve groups of four, the top two and the eight best third-placed teams into the round of 32, then knockouts to the final. The six-team play-off tournament in March decides the last two places.",
    ),
];

/// The world competition id for a key, if the world has it.
pub fn competition_id(world: &World, key: &str) -> Id {
    world.competitions.iter().find(|c| c.key == key && c.nation == INTL).map(|c| c.id).unwrap_or(0)
}

/// A culture's names: the international data's own, else a pack's.
pub fn culture<'a>(pack: &'a Pack, key: &str) -> Option<&'a CultureDef> {
    if let Some(c) = data::data().cultures.get(key) {
        return Some(c);
    }
    pack.nations().find_map(|p| p.names.cultures.get(key))
}

fn draw_name(pack: &Pack, def: &NationDef, rng: &mut Rng) -> Option<(String, String, String, usize)> {
    if def.cultures.is_empty() {
        return None;
    }
    let keys: Vec<&String> = def.cultures.keys().collect();
    let w: Vec<f64> = def.cultures.values().copied().collect();
    let key = keys[rng.weighted_index(&w)].clone();
    let c = culture(pack, &key)?;
    let first_pool = if c.first.is_empty() { c.first_from.as_deref().and_then(|f| culture(pack, f)).map(|f| &f.first) } else { Some(&c.first) }?;
    let first = rng.pick(first_pool).clone();
    let last = rng.pick(&c.last).clone();
    let skin = rng.weighted_index(&c.skin);
    Some((first, last, key, skin))
}

/// Gives a generated person a nation's name and look.
fn naturalise(pack: &Pack, def: &NationDef, rng: &mut Rng, person: &mut crate::model::Person, look: &mut crate::model::Appearance) {
    let Some((first, last, key, skin)) = draw_name(pack, def, rng) else {
        person.nationality = def.code.clone();
        return;
    };
    person.first_name = first;
    person.last_name = last;
    person.nationality = def.code.clone();
    person.identity.other_nationalities.clear();
    person.identity.international_nation = None;
    person.identity.heritage = vec![key.clone()];
    look.skin_tone = skin as u8 + 1;
    if let Some(c) = culture(pack, &key) {
        let names: Vec<&String> = c.hair.keys().collect();
        let w: Vec<f64> = c.hair.values().copied().collect();
        if !names.is_empty() {
            look.hair_colour = names[rng.weighted_index(&w)].clone();
        }
    }
}

/// Whether the world has been set up for international football.
pub fn is_set_up(world: &World) -> bool {
    world.competitions.iter().any(|c| c.key == "globe_cup" && c.nation == INTL)
}

/// Adds what international football needs to the world. Returns whether
/// anything was added.
pub fn setup_world(world: &mut World, pack: &Pack, seed: u64, today: Date, keep: Id) -> bool {
    if is_set_up(world) {
        return false;
    }
    add_nations(world);
    add_competitions(world);
    add_coaches(world, pack, seed, today);
    add_pools(world, pack, seed, today, keep);
    crate::database::fill_world(world);
    crate::attrs::fill_world(world);
    true
}

fn add_nations(world: &mut World) {
    let mut next = world.nations.iter().map(|n| n.id).max().unwrap_or(0);
    for def in &data::data().nations {
        if !world.nations.iter().any(|n| n.code == def.code) {
            next += 1;
            let mut n = Nation { id: next, code: def.code.clone(), name: def.name.clone(), record: Default::default() };
            let r = &mut n.record;
            r.continent = def.confed.clone();
            r.reputation = def.reputation;
            r.development = def.development;
            r.economy = def.economy;
            r.game_importance = def.game_importance;
            r.youth_rating = def.development.saturating_sub(4);
            r.association = format!("{} Football Association", def.name);
            if !def.language.is_empty() {
                r.languages = vec![def.language.clone()];
            }
            r.profile.capital = def.capital.clone();
            r.profile.national_stadium = def.stadium.clone();
            r.profile.national_stadium_city = def.capital.clone();
            r.profile.national_stadium_capacity = def.capacity;
            world.nations.push(n);
        }
        let n = world.nations.iter_mut().find(|n| n.code == def.code).unwrap();
        if n.record.profile.nickname.is_empty() {
            n.record.profile.nickname = def.nickname.clone();
        }
        if n.record.continent.is_empty() {
            n.record.continent = def.confed.clone();
        }
        if !def.stadium.is_empty() {
            world.meta.national_stadiums.entry(def.code.clone()).or_insert_with(|| def.stadium.clone());
        }
    }
}

fn add_competitions(world: &mut World) {
    let mut next = world.competitions.iter().map(|c| c.id).max().unwrap_or(0);
    for (key, name, short, format) in COMPETITIONS {
        if world.competitions.iter().any(|c| c.key == key && c.nation == INTL) {
            continue;
        }
        next += 1;
        world.competitions.push(Competition {
            id: next,
            key: key.to_string(),
            nation: INTL.to_string(),
            name: name.to_string(),
            short_name: short.to_string(),
            kind: CompetitionKind::International,
            tier: None,
            size: None,
            auto_promotion: 0,
            playoff_places: None,
            relegation: 0,
            playable: false,
            eligible_tiers: Vec::new(),
            format: format.to_string(),
            cup_style: None,
            club_ids: Vec::new(),
            places: Default::default(),
            level: 0,
            cup_winner_enters: false,
            round_robins: 0,
            strength: 0,
            record: Default::default(),
        });
    }
}

/// A nation's strength: its own figure, else the ability of its 11th best
/// player in the world.
pub fn strength(world: &World, code: &str) -> u8 {
    if let Some(d) = data::nation(code).filter(|d| d.strength > 0) {
        return d.strength;
    }
    let mut v: Vec<u8> = world.players.iter().filter(|p| p.person.nationality == code).map(|p| p.ability).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.get(4).copied().unwrap_or(50)
}

fn add_coaches(world: &mut World, pack: &Pack, seed: u64, today: Date) {
    let mut next = world.staff.iter().map(|s| s.id).max().unwrap_or(0);
    let league_nations: Vec<String> = pack.nations().map(|p| p.info.nation_code.clone()).collect();
    for def in &data::data().nations {
        if world.staff.iter().any(|s| s.profile.national_team.as_deref() == Some(def.code.as_str())) {
            continue;
        }
        let mut rng = Rng::new(seed ^ hash_str(&format!("intl-coach-{}", def.code)));
        let s = strength(world, &def.code);
        let tier = match s {
            78.. => 1,
            70..=77 => 2,
            62..=69 => 3,
            _ => 4,
        };
        let compatriot = league_nations.contains(&def.code) || rng.chance(0.8);
        let name_from = if league_nations.contains(&def.code) {
            def.code.clone()
        } else if compatriot {
            String::new()
        } else {
            rng.pick(&league_nations).clone()
        };
        next += 1;
        let mut coach = crate::worldgen::free_staff(pack, today, &mut rng, next, StaffRole::NationalCoach, tier, &name_from);
        if compatriot && !league_nations.contains(&def.code) {
            naturalise(pack, def, &mut rng, &mut coach.person, &mut coach.appearance);
        } else if compatriot {
            coach.person.nationality = def.code.clone();
        }
        coach.profile.national_team = Some(def.code.clone());
        coach.reputation = (f64::from(s) + rng.normal(0.0, 4.0)).clamp(20.0, 95.0) as u8;
        coach.contract = Some(crate::model::Contract {
            wage_weekly: 0,
            expires: Date::new(today.year + 2 + rng.range_i64(0, 2) as i32, 7, 31),
            squad_number: None,
            release_clause: None,
            terms: Default::default(),
        });
        world.staff.push(coach);
    }
}

/// Players who can play for a nation: born to it or holding its passport,
/// and not committed to another nation.
pub fn eligible(p: &Player, code: &str) -> bool {
    match &p.person.identity.international_nation {
        Some(n) => n == code,
        None => p.person.nationality == code || p.person.identity.other_nationalities.iter().any(|n| n == code),
    }
}

const POOL: usize = 30;
const POOL_POSITIONS: [Position; 30] = [
    Position::GK,
    Position::CB,
    Position::CM,
    Position::ST,
    Position::RB,
    Position::LB,
    Position::CB,
    Position::DM,
    Position::GK,
    Position::AM,
    Position::LW,
    Position::RW,
    Position::CB,
    Position::CM,
    Position::ST,
    Position::DM,
    Position::RB,
    Position::LB,
    Position::GK,
    Position::CB,
    Position::CM,
    Position::LW,
    Position::RW,
    Position::ST,
    Position::AM,
    Position::CB,
    Position::DM,
    Position::CM,
    Position::GK,
    Position::CB,
];

fn add_pools(world: &mut World, pack: &Pack, seed: u64, today: Date, keep: Id) {
    // Each club's level: the average of its sixteen best players.
    let mut by_club: BTreeMap<Id, Vec<u8>> = BTreeMap::new();
    for p in &world.players {
        if let Some(c) = p.club_id {
            by_club.entry(c).or_default().push(p.ability);
        }
    }
    let mut clubs: Vec<(Id, f64, String, u8)> = Vec::new();
    for c in &world.clubs {
        let Some(v) = by_club.get_mut(&c.id) else { continue };
        v.sort_unstable_by(|a, b| b.cmp(a));
        let top: Vec<f64> = v.iter().take(16).map(|&a| f64::from(a)).collect();
        if top.len() < 11 {
            continue;
        }
        clubs.push((c.id, top.iter().sum::<f64>() / top.len() as f64, c.nation.clone(), c.tier));
    }
    // Each club's fringe seniors, weakest first: a pool player takes the
    // place of one of them, so squads keep their size and the market its
    // pace. Never at the career's own club, never a capped player.
    let mut per_nation: BTreeMap<&str, usize> = BTreeMap::new();
    for p in &world.players {
        *per_nation.entry(p.person.nationality.as_str()).or_default() += 1;
    }
    // Players of small nations stay: their own national team needs them.
    let small: Vec<String> = per_nation.iter().filter(|(_, n)| **n < 200).map(|(c, _)| c.to_string()).collect();
    let mut fringe: BTreeMap<Id, Vec<usize>> = BTreeMap::new();
    for (i, p) in world.players.iter().enumerate() {
        if small.contains(&p.person.nationality) {
            continue;
        }
        let Some(c) = p.club_id else { continue };
        if c == keep || p.squad != crate::model::SquadRole::Senior || p.caps > 0 || p.loan.is_some() || p.person.identity.international_nation.is_some() {
            continue;
        }
        fringe.entry(c).or_default().push(i);
    }
    for v in fringe.values_mut() {
        v.sort_by(|a, b| world.players[*a].ability.cmp(&world.players[*b].ability).then(world.players[*a].id.cmp(&world.players[*b].id)));
        v.truncate(4);
    }
    clubs.retain(|c| fringe.get(&c.0).is_some_and(|v| !v.is_empty()));
    let mut added: BTreeMap<Id, u8> = BTreeMap::new();
    let factory = crate::worldgen::PlayerFactory::new(pack, today);
    let mut next = world.players.iter().map(|p| p.id).max().unwrap_or(0);
    let mut new_players: Vec<Player> = Vec::new();
    let mut replaced: Vec<usize> = Vec::new();
    for def in &data::data().nations {
        if def.strength == 0 {
            continue;
        }
        let s = f64::from(def.strength);
        let good = world.players.iter().filter(|p| eligible(p, &def.code) && f64::from(p.ability) >= s - 18.0).count();
        if good >= POOL {
            continue;
        }
        let mut rng = Rng::new(seed ^ hash_str(&format!("intl-pool-{}", def.code)));
        let start = good;
        for k in start..POOL {
            let pos = POOL_POSITIONS[k];
            let target = (s - 1.5 - (k as f64) * 0.55 + rng.normal(0.0, 1.5)).max(25.0);
            let age = rng.normal(26.5, 3.5).round().clamp(19.0, 34.0) as u32;
            // A club at his level, in a league his countrymen go to when one fits.
            let fits: Vec<&(Id, f64, String, u8)> =
                clubs.iter().filter(|c| c.1 >= target - 7.0 && c.1 <= target + 2.0 && added.get(&c.0).copied().unwrap_or(0) < 2 && fringe.get(&c.0).is_some_and(|v| !v.is_empty())).collect();
            let pick = if fits.is_empty() {
                clubs.iter().filter(|c| fringe.get(&c.0).is_some_and(|v| !v.is_empty())).min_by(|a, b| (a.1 - target).abs().total_cmp(&(b.1 - target).abs()))
            } else {
                let w: Vec<f64> = fits.iter().map(|c| if def.leagues.contains(&c.2) { 4.0 } else { 1.0 }).collect();
                Some(fits[rng.weighted_index(&w)])
            };
            let Some(&(club, _, ref nation, tier)) = pick else { continue };
            let Some(slot) = fringe.get_mut(&club).and_then(|v| (!v.is_empty()).then(|| v.remove(0))) else { continue };
            *added.entry(club).or_default() += 1;
            next += 1;
            let mut p = factory.player_in(nation, &mut rng, next, tier, pos, target, age, Some(club), false);
            replaced.push(slot);
            naturalise(pack, def, &mut rng, &mut p.person, &mut p.appearance);
            if !def.language.is_empty() {
                p.languages = vec![Language { name: def.language.clone(), level: 100 }];
            }
            new_players.push(p);
        }
    }
    // The newcomer takes the fringe player's place: his id, contract and
    // squad role; the fringe player's story ends here (he was never shown).
    for (p, slot) in new_players.iter_mut().zip(&replaced) {
        let old = &world.players[*slot];
        p.id = old.id;
        p.contract = old.contract.clone();
        p.agent_id = old.agent_id;
        p.squad = old.squad;
    }
    for (p, slot) in new_players.into_iter().zip(replaced) {
        world.players[slot] = p;
    }
}
