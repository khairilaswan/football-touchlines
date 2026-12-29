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
pub const COMPETITIONS: [(&str, &str, &str, &str); 18] = [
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
        "Twelve groups of four or five, March to November. Group winners and the eight best runners-up qualify; the last places go through play-offs in March fed by the Euro Nations Series. When more than two nations share the finals they all play in qualifying, and two places are held back for the best of them that fail.",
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
        "Two-legged ties in March for all but the best nations, then three groups of four in the autumn, home and away. The best placed teams qualify (hosts take places first); the next two go to the play-off tournament.",
    ),
    ("globe_q_afr", "Globe Cup qualifying: Africa", "GCQ Africa", "Nine groups of five or six, home and away (one fewer for each African host). Group winners qualify; the best runner-up goes to the play-off tournament."),
    ("globe_q_asi", "Globe Cup qualifying: Asia", "GCQ Asia", "Groups of six, home and away. Group winners and the best runners-up take the eight places; the next runner-up goes to the play-off tournament."),
    ("globe_q_oce", "Globe Cup qualifying: Oceania", "GCQ Oceania", "One group, home and away. The winner qualifies; the runner-up goes to the play-off tournament."),
    (
        "globe_cup",
        "Globe Cup",
        "GC",
        "The world championship every four years: 48 teams, twelve groups of four, the top two and the eight best third-placed teams into the round of 32, then knockouts to the final. The six-team play-off tournament in March decides the last two places.",
    ),
    (
        "asia_crown",
        "Asia Crown",
        "ASC",
        "The Asian championship every four years, in December and January: 24 teams, six groups of four, the top two and the four best third-placed teams into the round of 16, then knockouts to the final. After 2027 the last Globe Cup qualifying decides who plays.",
    ),
    (
        "africa_crown_q",
        "Africa Crown qualifying",
        "AFQ",
        "Twelve groups of four, home and away, in September, November and March. The first two of every group qualify (a host counts as one of its group's two), and the four best third-placed teams when the finals have 28 places.",
    ),
    (
        "africa_crown",
        "Africa Crown",
        "AFC",
        "The African championship in June and July of 2027 and 2028, then every two years from 2031. In 2027, 24 teams in six groups of four; after that 28 in seven. Sixteen go on to the knockouts: the top two of each group and the best third-placed teams.",
    ),
    (
        "americas_crown",
        "Americas Crown",
        "AMC",
        "The South American championship every four years: the ten South American nations and six from the last North America Crown, in four groups of four. The top two reach the quarter-finals.",
    ),
    (
        "north_crown_q",
        "North America Crown qualifying",
        "NCQ",
        "Two-legged ties for the last places at the finals, in March, or in the November before when Globe Cup qualifying takes the March.",
    ),
    (
        "north_crown",
        "North America Crown",
        "NAC",
        "The North and Central American championship every odd year: 16 teams in two groups of eight. Everybody plays four matches, one against a team from each of the four ranking bands; the top four of each group reach the quarter-finals.",
    ),
    ("oceania_crown", "Oceania Crown", "OCC", "The Oceanian championship every four years: six teams in two groups of three, then semi-finals and a final."),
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
    pack.nations().find_map(|p| p.names.cultures.get(key)).or_else(|| crate::pack::embedded_names().values().find_map(|n| n.cultures.get(key)))
}

/// A nation's heritage mix (culture and weight) when the international data
/// gives it none: its own pack's domestic mix, from this world or the packs
/// built into the game, else the mix any pack gives its players.
fn home_mix(pack: &Pack, code: &str) -> Vec<(String, f64)> {
    let embedded = crate::pack::embedded_names();
    let all = || pack.nations().map(|p| &p.names).chain(embedded.values());
    let found = all().find_map(|n| n.nations.iter().find(|x| x.code == code && x.domestic)).or_else(|| all().find_map(|n| n.nations.iter().find(|x| x.code == code)));
    found.map(|n| n.heritage.iter().map(|(k, w)| (k.clone(), *w)).collect()).unwrap_or_default()
}

fn draw_name(pack: &Pack, def: &NationDef, rng: &mut Rng) -> Option<(String, String, String, usize)> {
    let mix: Vec<(String, f64)> = if def.cultures.is_empty() { home_mix(pack, &def.code) } else { def.cultures.iter().map(|(k, w)| (k.clone(), *w)).collect() };
    if mix.is_empty() {
        return None;
    }
    let w: Vec<f64> = mix.iter().map(|m| m.1).collect();
    let key = mix[rng.weighted_index(&w)].0.clone();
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
    let all: Vec<String> = data::data().nations.iter().map(|n| n.code.clone()).collect();
    add_coaches(world, pack, seed, today, &all);
    add_pools(world, pack, seed, today, keep);
    crate::database::fill_world(world);
    crate::attrs::fill_world(world);
    true
}

/// Brings a world from before the other continents' championships up to
/// date: the nations and competitions it lacks, and head coaches for the
/// nations `new` to it.
pub fn top_up(world: &mut World, pack: &Pack, seed: u64, today: Date, new: &[String]) {
    add_nations(world);
    add_competitions(world);
    add_coaches(world, pack, seed, today, new);
    crate::database::fill_world(world);
    crate::attrs::fill_world(world);
}

/// Whether the world has every international competition.
pub fn is_complete(world: &World) -> bool {
    COMPETITIONS.iter().all(|c| competition_id(world, c.0) > 0)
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
    // A league nation whose league is not in this world: its few players
    // here say nothing about how good its national team is.
    if world.clubs.iter().filter(|c| c.nation == code).count() < 10 {
        if let Some(&(_, s)) = LEAGUE_NATION_STRENGTH.iter().find(|(c, _)| *c == code) {
            return s;
        }
    }
    let mut v: Vec<u8> = world.players.iter().filter(|p| p.person.nationality == code).map(|p| p.ability).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.get(4).copied().unwrap_or(50)
}

/// How good the league nations' national teams are, on the same scale as
/// `strength` in nations.json, for worlds without that nation's league.
const LEAGUE_NATION_STRENGTH: [(&str, u8); 28] = [
    ("FRA", 85),
    ("ESP", 85),
    ("ENG", 84),
    ("POR", 82),
    ("GER", 82),
    ("NED", 80),
    ("ITA", 80),
    ("BEL", 79),
    ("CRO", 77),
    ("SUI", 75),
    ("DEN", 75),
    ("TUR", 75),
    ("AUT", 74),
    ("NOR", 74),
    ("SRB", 73),
    ("POL", 73),
    ("UKR", 73),
    ("SWE", 72),
    ("CZE", 71),
    ("SCO", 70),
    ("HUN", 70),
    ("GRE", 70),
    ("SVK", 69),
    ("ROU", 69),
    ("WAL", 69),
    ("IRL", 68),
    ("NIR", 63),
    ("CYP", 58),
];

fn add_coaches(world: &mut World, pack: &Pack, seed: u64, today: Date, codes: &[String]) {
    for def in data::data().nations.iter().filter(|d| codes.contains(&d.code)) {
        if world.staff.iter().any(|s| s.profile.national_team.as_deref() == Some(def.code.as_str())) {
            continue;
        }
        let mut rng = Rng::new(seed ^ hash_str(&format!("intl-coach-{}", def.code)));
        let id = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let coach = new_coach(world, pack, &mut rng, id, today, def);
        world.staff.push(coach);
    }
}

/// A new head coach for a national team (not yet in the world): mostly a
/// compatriot, at a level that fits the nation.
pub fn new_coach(world: &World, pack: &Pack, rng: &mut Rng, id: Id, today: Date, def: &NationDef) -> crate::model::Staff {
    let league_nations: Vec<String> = pack.nations().map(|p| p.info.nation_code.clone()).collect();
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
    let mut coach = crate::worldgen::free_staff(pack, today, rng, id, StaffRole::NationalCoach, tier, &name_from);
    if compatriot && !league_nations.contains(&def.code) {
        naturalise(pack, def, rng, &mut coach.person, &mut coach.appearance);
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
    coach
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
        if def.strength == 0 || def.light {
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

// ------------------------------------------------------------ yearly supply

/// The most young players a nation gets in one year.
const SUPPLY_PER_YEAR: usize = 4;
/// The most young players one club takes in one year.
const YOUNG_PER_CLUB: usize = 2;
/// A nation's stand-ins fill its squad up to this many good players.
const STAND_IN_SQUAD: usize = 23;
/// Stand-ins' ids: far above any real player's.
pub const STAND_IN_BASE: Id = 3_000_000_000;

/// Once a year, on 1 July: young players coming through for every nation
/// whose own league is not in this world. Without them a nation lives only
/// on the pool it got when international football began, which ages and
/// retires, while nations that academies here draw from keep growing. A
/// nation is topped up only when it is short of players at its level, so
/// one that is producing enough gets nothing.
pub fn yearly_supply(world: &mut World, career: &mut crate::career::Career, pack: &Pack) {
    let today = career.date;
    // Once at the start (and on an older save): nations the first pools
    // could not fill.
    if !career.intl.done.iter().any(|d| d == "supply-start") {
        career.intl.done.push("supply-start".into());
        career.intl.done.push("supply-light".into());
        supply(world, career, pack);
    }
    // The small nations a save from before them has just been given.
    if !career.intl.done.iter().any(|d| d == "supply-light") {
        career.intl.done.push("supply-light".into());
        supply_to(world, career, pack, &|def| def.light);
    }
    if today.month != 7 || today.day != 1 {
        return;
    }
    let key = format!("supply-{}", today.year);
    if career.intl.done.contains(&key) {
        return;
    }
    career.intl.done.push(key);
    supply(world, career, pack);
}

/// Tops up every nation whose league is not in this world: young players
/// for clubs here (up to SUPPLY_PER_YEAR a year), and stand-ins for the
/// grown players it is short of at its level, kept out of the world.
/// Returns how many young players each nation got.
pub fn supply(world: &mut World, career: &mut crate::career::Career, pack: &Pack) -> BTreeMap<String, usize> {
    supply_to(world, career, pack, &|_| true)
}

fn supply_to(world: &mut World, career: &mut crate::career::Career, pack: &Pack, who: &dyn Fn(&NationDef) -> bool) -> BTreeMap<String, usize> {
    let today = career.date;
    let mut out = BTreeMap::new();
    // Each club's level (the average of its sixteen best) and nation.
    let mut by_club: BTreeMap<Id, Vec<u8>> = BTreeMap::new();
    for p in &world.players {
        if let Some(c) = p.club_id {
            by_club.entry(c).or_default().push(p.ability);
        }
    }
    let mut clubs: Vec<(Id, f64, String, u8)> = Vec::new();
    let mut clubs_of: BTreeMap<String, usize> = BTreeMap::new();
    for c in &world.clubs {
        *clubs_of.entry(c.nation.clone()).or_default() += 1;
        if c.id == career.club_id {
            continue;
        }
        let Some(v) = by_club.get_mut(&c.id) else { continue };
        v.sort_unstable_by(|a, b| b.cmp(a));
        let top: Vec<f64> = v.iter().take(16).map(|&a| f64::from(a)).collect();
        if top.len() < 11 {
            continue;
        }
        clubs.push((c.id, top.iter().sum::<f64>() / top.len() as f64, c.nation.clone(), c.tier));
    }
    if clubs.is_empty() {
        return out;
    }
    let factory = crate::worldgen::PlayerFactory::new(pack, today);
    let mut next = crate::tidy::next_ids(world).0;
    // Young players join academies, a couple a club a year. Grown ones
    // would have to take places at clubs here: a world with one league
    // cannot hold every nation's pool without the market going quiet, so
    // they stay outside as stand-ins.
    let mut young_room: BTreeMap<Id, usize> = clubs.iter().map(|c| (c.0, YOUNG_PER_CLUB)).collect();
    let mut order: Vec<(&NationDef, u8)> = data::data()
        .nations
        .iter()
        // A nation with its own league here gets players from its academies.
        .filter(|def| who(def) && clubs_of.get(&def.code).copied().unwrap_or(0) < 10)
        .map(|def| {
            let base = career.intl.teams.get(&def.code).map(|t| t.base).unwrap_or(0);
            (def, if base > 0 { base } else { strength(world, &def.code) })
        })
        .collect();
    order.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.code.cmp(&b.0.code)));
    for (def, s) in order {
        if let Some(t) = career.intl.teams.get_mut(&def.code) {
            t.base = s;
        }
        let sf = f64::from(s);
        let (mut good, mut coming) = (0usize, 0usize);
        for p in world.players.iter().filter(|p| p.club_id.is_some() && eligible(p, &def.code)) {
            let age = world.age(&p.person);
            let a = f64::from(p.ability);
            if age <= 31 && a >= sf - 18.0 {
                good += 1;
            } else if age <= 21 && f64::from(p.hidden.potential) >= sf - 12.0 {
                coming += 1;
            }
        }
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("intl-supply-{}-{}", def.code, today)));
        stand_ins(&factory, pack, def, sf, good, &mut rng, career);
        let have = good + coming / 2;
        if have >= POOL || def.light {
            continue;
        }
        let n = (POOL - have).min(SUPPLY_PER_YEAR);
        let mut added = 0;
        for _ in 0..n {
            let pos = *rng.pick(&POOL_POSITIONS);
            let age = rng.range_u32(17, 18);
            let ability = (sf - 24.0 + f64::from(age - 17) * 3.0 + rng.normal(0.0, 2.0)).clamp(30.0, (sf - 8.0).max(30.0));
            let raw_potential = sf + rng.normal(0.0, 4.0);
            // A club a little below the nation's best players' level, in a
            // league its countrymen go to when one fits.
            let free = |c: &(Id, f64, String, u8)| young_room.get(&c.0).copied().unwrap_or(0) > 0;
            let fits: Vec<&(Id, f64, String, u8)> = clubs.iter().filter(|c| c.1 >= sf - 16.0 && c.1 <= sf && free(c)).collect();
            let pick = if fits.is_empty() {
                clubs.iter().filter(|c| free(c)).min_by(|a, b| (a.1 - (sf - 8.0)).abs().total_cmp(&(b.1 - (sf - 8.0)).abs()).then(a.0.cmp(&b.0)))
            } else {
                let w: Vec<f64> = fits.iter().map(|c| if def.leagues.contains(&c.2) { 4.0 } else { 1.0 }).collect();
                Some(fits[rng.weighted_index(&w)])
            };
            let Some(&(club, _, ref nation, tier)) = pick else { continue };
            if let Some(r) = young_room.get_mut(&club) {
                *r -= 1;
            }
            let mut p = factory.player_in(nation, &mut rng, next, tier, pos, ability, age, Some(club), true);
            naturalise(pack, def, &mut rng, &mut p.person, &mut p.appearance);
            if !def.language.is_empty() {
                p.languages = vec![Language { name: def.language.clone(), level: 100 }];
            }
            p.hidden.potential = crate::worldgen::players::compress_potential(p.ability, raw_potential);
            let club_rep = world.club(club).map(|c| c.reputation);
            p.value = crate::worldgen::market_value_with_rep(&p, age, club_rep);
            career.players.insert(p.id, crate::career::PlayerState::default());
            world.players.push(p);
            next += 1;
            added += 1;
        }
        if added > 0 {
            out.insert(def.code.clone(), added);
        }
    }
    out
}

/// Keeps a nation's stand-ins at the number of good players it is short
/// of: the same people from year to year, the weakest dropped when real
/// players come through, new ones added when they are needed.
fn stand_ins(factory: &crate::worldgen::PlayerFactory, pack: &Pack, def: &NationDef, sf: f64, good: usize, rng: &mut Rng, career: &mut crate::career::Career) {
    let need = STAND_IN_SQUAD.saturating_sub(good);
    let idx = data::data().nations.iter().position(|n| n.code == def.code).unwrap_or(0) as Id;
    let list = career.intl.stand_ins.entry(def.code.clone()).or_default();
    list.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    list.truncate(need);
    let today = career.date;
    let mut k = 0;
    while list.len() < need {
        let rank = good + list.len();
        let id = STAND_IN_BASE + idx * 1000 + (today.year as Id % 10) * 100 + k;
        k += 1;
        if list.iter().any(|p| p.id == id) {
            continue;
        }
        let pos = POOL_POSITIONS[rank % POOL];
        let age = rng.normal(26.0, 3.0).round().clamp(21.0, 32.0) as u32;
        let ability = (sf - 1.5 - (rank as f64) * 0.55 + rng.normal(0.0, 1.5)).max(25.0);
        let tier = 1;
        let nation = pack.info.nation_code.clone();
        let mut p = factory.player_in(&nation, rng, id, tier, pos, ability, age, None, false);
        naturalise(pack, def, rng, &mut p.person, &mut p.appearance);
        if !def.language.is_empty() {
            p.languages = vec![Language { name: def.language.clone(), level: 100 }];
        }
        p.contract = None;
        list.push(p);
    }
    if list.is_empty() {
        career.intl.stand_ins.remove(&def.code);
    }
}

/// A nation's stand-in, by id.
pub fn stand_in<'a>(career: &'a crate::career::Career, id: Id) -> Option<&'a Player> {
    if id < STAND_IN_BASE {
        return None;
    }
    career.intl.stand_ins.values().flatten().find(|p| p.id == id)
}
