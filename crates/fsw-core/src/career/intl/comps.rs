//! The international competitions: when each edition is drawn, its groups
//! and fixtures, and what follows each stage (knockouts, qualifiers,
//! promotion and relegation).
//!
//! The cycle, as the real one: in an even year E the Euro Nations Series
//! plays its groups in September to November; in March of E+1 come its
//! quarter-finals and promotion/relegation play-offs, and in June its
//! Finals Four. Qualifying for the tournament of year E+2 runs from March
//! to November of E+1, its play-offs in March of E+2, and the finals in
//! June and July. The Euro Crown falls in years divisible by four, the
//! Globe Cup two years later.

use std::collections::BTreeMap;

use super::crowns;
use super::data::{self, confed_of};
use super::setup::{competition_id, INTL};
use super::{round_robin, table, window, Edition, Group, Intl, IntlFixture, Row, Stage, Tie};
use crate::career::Career;
use crate::date::Date;
use crate::model::World;
use crate::rng::{hash_str, Rng};

const GROUP_LETTERS: &str = "ABCDEFGHIJKL";

pub(super) fn letter(i: usize) -> char {
    GROUP_LETTERS.chars().nth(i).unwrap_or('?')
}

pub(super) fn rng_for(career: &Career, label: &str) -> Rng {
    Rng::new(career.seed ^ hash_str(&format!("intl-{label}")))
}

/// Comp key of an edition key ("ens-2026" -> "ens").
pub fn comp_of(key: &str) -> &str {
    key.rsplit_once('-').map(|(c, _)| c).unwrap_or(key)
}

/// The world competition behind an edition.
pub fn competition(world: &World, edition: &str) -> u32 {
    let c = comp_of(edition);
    let c = if c == "globe_po" { "globe_cup" } else { c };
    competition_id(world, c)
}

pub fn display_name(world: &World, comp: &str) -> String {
    world
        .competitions
        .iter()
        .find(|c| c.key == comp && c.nation == INTL)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| super::setup::COMPETITIONS.iter().find(|c| c.0 == comp).map(|c| c.1.to_string()).unwrap_or_default())
}

pub fn european(intl: &Intl) -> Vec<String> {
    intl.ranked().into_iter().filter(|c| confed_of(c) == "Europe").collect()
}

pub fn of_confed(intl: &Intl, confed: &str) -> Vec<String> {
    intl.ranked().into_iter().filter(|c| confed_of(c) == confed).collect()
}

/// The venue of a home match: the nation's national stadium.
pub fn home_venue(world: &World, code: &str) -> String {
    let n = world.nations.iter().find(|n| n.code == code);
    let name = match n.map(|n| &n.record.profile).filter(|p| !p.national_stadium.is_empty()) {
        Some(p) if !p.national_stadium_city.is_empty() && !p.national_stadium.contains(&p.national_stadium_city) => {
            format!("{}, {}", p.national_stadium, p.national_stadium_city)
        }
        Some(p) => p.national_stadium.clone(),
        None => world.national_stadium(code),
    };
    // A ground without a name of its own takes the nation's.
    match n {
        Some(n) if name == "National Stadium" => format!("{} {name}", n.name),
        _ => name,
    }
}

/// A ground a tournament is played at.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    pub name: String,
    pub capacity: u32,
    pub nation: String,
}

/// The grounds named for the real 2028 finals: the final's first, then the
/// other hosts' national stadiums, then the rest by size.
const GROUNDS_2028: [(&str, u32, &str); 9] = [
    ("Wembley Stadium, London", 86_000, "ENG"),
    ("Principality Stadium, Cardiff", 73_931, "WAL"),
    ("Hampden Park, Glasgow", 51_866, "SCO"),
    ("Aviva Stadium, Dublin", 51_711, "IRL"),
    ("Tottenham Hotspur Stadium, London", 62_850, "ENG"),
    ("Etihad Stadium, Manchester", 61_038, "ENG"),
    ("Hill Dickinson Stadium, Liverpool", 52_769, "ENG"),
    ("St James' Park, Newcastle", 52_719, "ENG"),
    ("Villa Park, Birmingham", 50_000, "ENG"),
];

/// The grounds named for a real tournament, the final's first.
fn named_grounds(edition: &str) -> &'static [(&'static str, u32, &'static str)] {
    match edition {
        "euro_crown-2028" => &GROUNDS_2028,
        "asia_crown-2027" => &crowns::GROUNDS_ASIA_2027,
        "africa_crown-2027" => &crowns::GROUNDS_AFRICA_2027,
        _ => &[],
    }
}

/// The smallest ground a tournament goes to while there are others.
const TOURNAMENT_CAPACITY: u32 = 30_000;

/// Grounds a tournament is played at, the final's first: the real ones
/// where they have been named (in a real-data world), else the host
/// nations' national stadiums and largest club grounds by size.
pub fn host_grounds(world: &World, edition: &str, hosts: &[String]) -> Vec<Ground> {
    let named = named_grounds(edition);
    if !named.is_empty() && !world.meta.provenance.fictional && named.iter().all(|g| hosts.iter().any(|h| h == g.2)) {
        return named.iter().map(|&(name, capacity, nation)| Ground { name: name.into(), capacity, nation: nation.into() }).collect();
    }
    let per = match hosts.len() {
        0..=1 => 9,
        2 => 5,
        _ => 3,
    };
    let mut out: Vec<Ground> = Vec::new();
    for h in hosts {
        let name = home_venue(world, h);
        let capacity = national_capacity(world, h);
        let mut clubs: Vec<Ground> = world
            .clubs
            .iter()
            .filter(|c| &c.nation == h && c.tier == 1)
            .filter_map(|c| world.stadium(c.stadium_id))
            .map(|s| Ground { name: format!("{}, {}", s.name, s.town), capacity: s.capacity, nation: h.clone() })
            .filter(|g| g.name != name)
            .collect();
        clubs.sort_by(|a, b| b.capacity.cmp(&a.capacity).then(a.name.cmp(&b.name)));
        clubs.dedup_by(|a, b| a.name == b.name);
        out.push(Ground { name, capacity, nation: h.clone() });
        out.extend(clubs.into_iter().take(per));
    }
    out.sort_by(|a, b| b.capacity.cmp(&a.capacity).then(a.name.cmp(&b.name)));
    // Small grounds only make up the numbers.
    let large = out.iter().filter(|g| g.capacity >= TOURNAMENT_CAPACITY).count();
    out.truncate(large.max(6));
    if out.is_empty() {
        out.push(Ground { name: "National Stadium".into(), capacity: 30_000, nation: String::new() });
    }
    out
}

/// Seats at a nation's national stadium.
fn national_capacity(world: &World, code: &str) -> u32 {
    world.nations.iter().find(|n| n.code == code).map(|n| n.record.profile.national_stadium_capacity).filter(|c| *c > 0).unwrap_or(30_000)
}

/// Seats at a venue as the fixtures name it, when it is a known ground.
pub fn venue_capacity(world: &World, venue: &str) -> Option<u32> {
    if venue.is_empty() {
        return None;
    }
    let club = || world.stadiums.iter().find(|s| venue.strip_prefix(s.name.as_str()).and_then(|r| r.strip_prefix(", ")) == Some(s.town.as_str())).map(|s| s.capacity);
    let national = || world.nations.iter().find(|n| home_venue(world, &n.code) == venue).map(|n| national_capacity(world, &n.code));
    let named = || ["euro_crown-2028", "asia_crown-2027", "africa_crown-2027"].iter().flat_map(|e| named_grounds(e)).find(|g| g.0 == venue).map(|g| g.1);
    national().or_else(club).or_else(named)
}

/// Grounds for a list of matches in date order: a host plays in its own
/// country, no ground is used two days running while another is free, and
/// the least used go first.
pub(super) fn share_grounds(grounds: &[Ground], hosts: &[String], matches: &[(Date, String, String)]) -> Vec<String> {
    let mut used: Vec<Vec<Date>> = vec![Vec::new(); grounds.len()];
    let mut order: Vec<usize> = (0..matches.len()).collect();
    // Hosts choose first on each day.
    let host = |m: &(Date, String, String)| hosts.iter().find(|h| **h == m.1 || **h == m.2);
    order.sort_by_key(|&i| (matches[i].0, host(&matches[i]).is_none(), i));
    let mut out = vec![String::new(); matches.len()];
    for i in order {
        let m = &matches[i];
        let home = host(m).filter(|h| grounds.iter().any(|g| &g.nation == *h));
        let pick = (0..grounds.len())
            .filter(|&g| home.is_none_or(|h| &grounds[g].nation == h))
            .min_by_key(|&g| (used[g].iter().any(|d| d.days_until(m.0).abs() < 2), used[g].len(), g))
            .unwrap_or(0);
        used[pick].push(m.0);
        out[i] = grounds[pick].name.clone();
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn add_fixture(
    intl: &mut Intl,
    edition: &str,
    stage: &str,
    label: String,
    group: Option<u8>,
    tie: Option<u16>,
    date: Date,
    home: &str,
    away: &str,
    neutral: bool,
    venue: String,
    knockout: bool,
    leg: u8,
    weight: u8,
) -> u32 {
    intl.next_id += 1;
    let id = intl.next_id;
    intl.fixtures.push(IntlFixture {
        id,
        edition: edition.to_string(),
        stage: stage.to_string(),
        label,
        group,
        tie,
        date,
        home: home.to_string(),
        away: away.to_string(),
        neutral,
        venue,
        knockout,
        leg,
        weight,
        result: None,
    });
    id
}

/// Draws teams from pots into groups: one team from each pot per group,
/// keeping `ok(group so far, team)` where it can.
pub fn draw_groups(rng: &mut Rng, pots: &[Vec<String>], groups: usize, ok: &dyn Fn(&[String], &str) -> bool) -> Vec<Vec<String>> {
    for attempt in 0..300 {
        let mut out: Vec<Vec<String>> = vec![Vec::new(); groups];
        let mut failed = false;
        for (pi, pot) in pots.iter().enumerate() {
            let mut pot = pot.clone();
            rng.shuffle(&mut pot);
            for team in pot {
                // The emptiest group still missing a team from this pot.
                let mut order: Vec<usize> = (0..groups).filter(|&g| out[g].len() <= pi).collect();
                order.sort_by_key(|&g| out[g].len());
                let pick = order.iter().copied().find(|&g| attempt >= 299 || ok(&out[g], &team));
                match pick.or_else(|| (0..groups).min_by_key(|&g| out[g].len())) {
                    Some(g) if attempt >= 299 || ok(&out[g], &team) => out[g].push(team),
                    Some(g) if failed => out[g].push(team),
                    _ => {
                        failed = true;
                        break;
                    }
                }
            }
            if failed {
                break;
            }
        }
        if !failed {
            return out;
        }
    }
    // Unreachable in practice: the last attempt ignores the constraint.
    let mut out: Vec<Vec<String>> = vec![Vec::new(); groups];
    for (i, t) in pots.iter().flatten().enumerate() {
        out[i % groups].push(t.clone());
    }
    out
}

/// Pots of `size` from a ranked list.
fn pots_of(ranked: &[String], size: usize) -> Vec<Vec<String>> {
    ranked.chunks(size.max(1)).map(|c| c.to_vec()).collect()
}

/// Splits n teams into `groups` groups as evenly as possible (larger first).
fn sizes(n: usize, groups: usize) -> Vec<usize> {
    let base = n / groups.max(1);
    let extra = n % groups.max(1);
    (0..groups).map(|g| base + usize::from(g < extra)).collect()
}

/// Pots for groups of uneven sizes: as many pots as the largest group.
pub(super) fn draw_uneven(rng: &mut Rng, ranked: &[String], group_sizes: &[usize], ok: &dyn Fn(&[String], &str) -> bool) -> Vec<Vec<String>> {
    let groups = group_sizes.len();
    let mut pots = pots_of(ranked, groups);
    let mut out = draw_groups(rng, &pots, groups, ok);
    // The last pot may be short: the groups that should be smaller lose theirs.
    let want: usize = group_sizes.iter().sum();
    let have: usize = out.iter().map(|g| g.len()).sum();
    if have != want {
        pots.clear();
        out = vec![Vec::new(); groups];
        for (i, t) in ranked.iter().enumerate() {
            let g = (0..groups).filter(|&g| out[g].len() < group_sizes[g]).min_by_key(|&g| (out[g].len(), (g + i) % groups)).unwrap_or(0);
            out[g].push(t.clone());
        }
    }
    out
}

/// The dates still to come from a list.
fn ahead(dates: &[Date], today: Date) -> Vec<Date> {
    dates.iter().copied().filter(|d| *d > today).collect()
}

/// Window dates for a list of (year, month).
pub(super) fn window_days(list: &[(i32, u8)]) -> Vec<Date> {
    list.iter().flat_map(|&(y, m)| window(y, m)).collect()
}

/// Group stage fixtures: a double round robin per group on `dates`
/// (single when the dates are short). `rest` lets a group put a team's
/// rest rounds first (on the earliest dates).
#[allow(clippy::too_many_arguments)]
pub(super) fn schedule_groups(
    world: &World,
    intl: &mut Intl,
    edition: &str,
    stage: &str,
    prefix: &str,
    groups: &[Group],
    first_group: u8,
    dates: &[Date],
    rest: &dyn Fn(&[String]) -> Option<String>,
    weight: u8,
) {
    for (gi, g) in groups.iter().enumerate() {
        let mut rounds = round_robin(&g.teams, true);
        if rounds.len() > dates.len() {
            rounds = round_robin(&g.teams, false);
        }
        let mut order: Vec<usize> = (0..rounds.len()).collect();
        if let Some(team) = rest(&g.teams) {
            if let Some(r) = super::rest_round(&rounds, &team) {
                let half = rounds.len() / 2;
                let mut front = vec![r];
                if rounds.len() > half && half > 0 && r + half < rounds.len() {
                    front.push(r + half);
                }
                order.retain(|k| !front.contains(k));
                front.extend(order);
                order = front;
            }
        }
        for (slot, &ri) in order.iter().enumerate() {
            let Some(&date) = dates.get(slot) else { break };
            for (h, a) in &rounds[ri] {
                let label = format!("{prefix}{}, Matchday {}", g.name, slot + 1);
                let venue = home_venue(world, h);
                add_fixture(intl, edition, stage, label, Some(first_group + gi as u8), None, date, h, a, false, venue, false, 0, weight);
            }
        }
    }
}

pub(super) fn mark(career: &mut Career, key: &str) -> bool {
    if career.intl.done.iter().any(|k| k == key) {
        return false;
    }
    career.intl.done.push(key.to_string());
    true
}

/// Scheduled steps by date: new editions and draws.
pub fn plan(world: &World, career: &mut Career) {
    crowns::plan(world, career);
    let today = career.date;
    let y = today.year;
    for e in [y - 1, y] {
        if e % 2 != 0 {
            continue;
        }
        // The Euro Nations Series starts each even year's autumn.
        let sep = window(e, 9)[0];
        if today >= Date::new(e, 6, 20) && today < sep.add_days(-12) && !career.intl.done.iter().any(|k| k == &format!("ens-{e}")) {
            mark(career, &format!("ens-{e}"));
            create_ens(world, career, e);
        }
        let t = e + 2;
        // South American qualifying for a Globe Cup starts in June of E.
        if super::tournament_of(t) == Some("globe_cup") {
            let june = window(e, 6)[0];
            if today >= Date::new(e, 5, 1) && today < june.add_days(-12) && mark(career, &format!("q-sam-{t}")) {
                hosts_for(world, career, t);
                create_confed_qualifying(world, career, t, "South America");
            }
        }
        // Qualifying draws once the autumn groups are over.
        let march = window(e + 1, 3)[0];
        if today >= Date::new(e, 12, 1) && today < march.add_days(-12) && mark(career, &format!("q-{t}")) {
            hosts_for(world, career, t);
            create_qualifying(world, career, t);
            if super::tournament_of(t) == Some("globe_cup") {
                for confed in ["North America", "Africa", "Asia", "Oceania"] {
                    create_confed_qualifying(world, career, t, confed);
                }
            }
        }
    }
    // Play-offs in March of the tournament year, drawn in December.
    let t = if y % 2 == 0 { y } else { y + 1 };
    for t in [t, t + 2] {
        let march = window(t, 3)[0];
        if today >= Date::new(t - 1, 11, 25) && today < march.add_days(-10) && qualifying_over(&career.intl, t) && mark(career, &format!("po-{t}")) {
            create_playoffs(world, career, t);
        }
        // The finals draw after the play-offs.
        let start = Date::new(t, 6, 1);
        if today >= Date::new(t, 4, 1) && today < start && mark(career, &format!("t-{t}")) {
            create_tournament(world, career, t);
        }
    }
}

/// Every qualifying edition for a tournament has played its groups.
fn qualifying_over(intl: &Intl, t: i32) -> bool {
    let keys: Vec<String> = match super::tournament_of(t) {
        Some("euro_crown") => vec![format!("euro_crown_q-{t}")],
        Some(_) => ["eur", "sam", "nam", "afr", "asi", "oce"].iter().map(|c| format!("globe_q_{c}-{t}")).collect(),
        None => return false,
    };
    let any = keys.iter().any(|k| intl.edition(k).is_some());
    any && keys.iter().all(|k| intl.edition(k).is_none_or(|e| e.stages.iter().all(|s| s.done)))
}

// ------------------------------------------------------------ hosts

/// The hosts of a tournament, chosen when qualifying is drawn: the real
/// ones where they have been named, else by bids (the biggest football
/// nations with a large national stadium, taking turns by confederation).
pub fn hosts_for(world: &World, career: &mut Career, t: i32) -> Vec<String> {
    let comp = super::tournament_of(t).unwrap_or("globe_cup");
    let key = format!("{comp}-{t}");
    if let Some(e) = career.intl.edition(&key) {
        return e.hosts.clone();
    }
    let real: &[&str] = match t {
        2028 => &["ENG", "SCO", "WAL", "IRL"],
        2030 => &["ESP", "POR", "MAR"],
        2032 => &["ITA", "TUR"],
        2034 => &["KSA"],
        _ => &[],
    };
    let mut hosts: Vec<String> = real.iter().map(|s| s.to_string()).filter(|c| career.intl.teams.contains_key(c)).collect();
    if hosts.is_empty() {
        let mut rng = rng_for(career, &format!("hosts-{t}"));
        let recent: Vec<String> = career.intl.editions.iter().filter(|e| e.comp == comp).flat_map(|e| e.hosts.clone()).collect();
        let confed = if comp == "euro_crown" {
            "Europe"
        } else {
            ["North America", "Europe", "Asia", "South America", "Europe", "Africa"][((t - 2026) / 4).rem_euclid(6) as usize]
        };
        let mut cands: Vec<(String, f64)> = world
            .nations
            .iter()
            .filter(|n| confed_of(&n.code) == confed && career.intl.teams.contains_key(&n.code) && !recent.contains(&n.code))
            .map(|n| (n.code.clone(), f64::from(n.record.reputation) + f64::from(n.record.economy) * 0.5))
            .filter(|c| c.1 >= 90.0)
            .collect();
        cands.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        cands.truncate(8);
        if !cands.is_empty() {
            let w: Vec<f64> = cands.iter().map(|c| c.1).collect();
            let i = rng.weighted_index(&w);
            hosts.push(cands[i].0.clone());
        }
    }
    let name = format!("{} {t}", display_name(world, comp));
    career.intl.editions.push(Edition { key, comp: comp.into(), name, year: t, hosts: hosts.clone(), ..Default::default() });
    hosts
}

/// Places held back for hosts who fail to qualify, when more than two
/// nations share the Euro Crown.
const HELD_PLACES: usize = 2;

/// Whether the hosts of a tournament all play in its qualifying: when more
/// than two nations share the Euro Crown.
fn hosts_qualify(comp: &str, hosts: usize) -> bool {
    comp == "euro_crown" && hosts > 2
}

/// Hosts who skip qualifying. When more than two nations share the Euro
/// Crown they all play in it, with two places held back for the best that
/// fail; only a career whose groups were drawn without some of them (an
/// older save) still sends those straight in.
pub fn auto_hosts(intl: &Intl, t: i32) -> Vec<String> {
    let comp = super::tournament_of(t).unwrap_or("globe_cup");
    let Some(e) = intl.edition(&format!("{comp}-{t}")) else { return Vec::new() };
    if hosts_qualify(comp, e.hosts.len()) {
        let Some(groups) = intl.edition(&format!("euro_crown_q-{t}")).and_then(|q| q.stage("groups")) else { return Vec::new() };
        return e.hosts.iter().filter(|h| !groups.groups.iter().any(|g| g.teams.contains(h))).cloned().collect();
    }
    e.hosts.clone()
}

// ------------------------------------------------------------ Euro Nations Series

const LEAGUE_NAMES: [&str; 4] = ["League A", "League B", "League C", "League D"];

fn create_ens(world: &World, career: &mut Career, e: i32) {
    let key = format!("ens-{e}");
    let europe = european(&career.intl);
    // Leagues: last edition's promotions and relegations, else the ranking.
    let prev = career.intl.edition(&format!("ens-{}", e - 2)).map(|p| p.next_league.clone()).unwrap_or_default();
    let mut leagues: Vec<Vec<String>> = vec![Vec::new(); 4];
    let mut placed: Vec<String> = Vec::new();
    for c in &europe {
        if let Some(&l) = prev.get(c) {
            leagues[usize::from(l.clamp(1, 4)) - 1].push(c.clone());
            placed.push(c.clone());
        }
    }
    let caps = [16usize, 16, 16, usize::MAX];
    for c in europe.iter().filter(|c| !placed.contains(c)) {
        let l = (0..4).find(|&l| leagues[l].len() < caps[l]).unwrap_or(3);
        leagues[l].push(c.clone());
    }
    // Keep A to C at sixteen: overflow drops a league, shortfall takes the best below.
    for l in 0..3 {
        leagues[l].sort_by(|a, b| career.intl.points(b).total_cmp(&career.intl.points(a)));
        while leagues[l].len() > 16 {
            let x = leagues[l].pop().unwrap();
            leagues[l + 1].insert(0, x);
        }
        while leagues[l].len() < 16 && !leagues[l + 1].is_empty() {
            leagues[l + 1].sort_by(|a, b| career.intl.points(b).total_cmp(&career.intl.points(a)));
            let x = leagues[l + 1].remove(0);
            leagues[l].push(x);
        }
    }
    let mut rng = rng_for(career, &key);
    let mut groups: Vec<Group> = Vec::new();
    for (l, teams) in leagues.iter().enumerate() {
        if teams.is_empty() {
            continue;
        }
        for c in teams {
            if let Some(t) = career.intl.teams.get_mut(c) {
                t.league = l as u8 + 1;
            }
        }
        let n_groups = if teams.len() >= 16 { 4 } else { teams.len().div_ceil(4).max(1) };
        let mut ranked = teams.clone();
        ranked.sort_by(|a, b| career.intl.points(b).total_cmp(&career.intl.points(a)));
        let drawn = draw_uneven(&mut rng, &ranked, &sizes(ranked.len(), n_groups), &|_, _| true);
        for (gi, g) in drawn.into_iter().enumerate() {
            groups.push(Group { name: format!("{}{}", LEAGUE_NAMES[l].trim_start_matches("League "), gi + 1), teams: g });
        }
    }
    let dates = ahead(&window_days(&[(e, 9), (e, 10), (e, 11)]), career.date);
    let name = format!("{} {}-{:02}", display_name(world, "ens"), e, (e + 1) % 100);
    career.intl.editions.push(Edition { key: key.clone(), comp: "ens".into(), name, year: e, ..Default::default() });
    let groups_named: Vec<Group> = groups.iter().map(|g| Group { name: format!("Group {}", g.name), teams: g.teams.clone() }).collect();
    schedule_groups(
        world,
        &mut career.intl,
        &key,
        "groups",
        "League ",
        &groups.iter().map(|g| Group { name: format!("{}, Group {}", &g.name[..1], &g.name[1..]), teams: g.teams.clone() }).collect::<Vec<_>>(),
        0,
        &dates,
        &|_| None,
        15,
    );
    let ed = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
    ed.stages.push(Stage { key: "groups".into(), name: "League phase".into(), groups: groups_named, ..Default::default() });
}

/// A group's table by index in its stage.
pub(super) fn group_table(intl: &Intl, ed: &Edition, stage: &str, gi: usize) -> Vec<Row> {
    let s = ed.stage(stage).unwrap();
    table(intl, &ed.key, stage, gi as u8, &s.groups[gi].teams)
}

/// Euro Nations Series: after the groups, the League A quarter-finals and
/// the promotion/relegation play-offs (March), and the league each nation
/// plays in next time where it is already settled.
fn ens_knockouts(career: &mut Career, key: &str) {
    let Some(ed) = career.intl.edition(key).cloned() else { return };
    let Some(st) = ed.stage("groups") else { return };
    let tables: Vec<(String, Vec<Row>)> = (0..st.groups.len()).map(|gi| (st.groups[gi].name.clone(), group_table(&career.intl, &ed, "groups", gi))).collect();
    let league_of = |name: &str| -> u8 {
        match name.trim_start_matches("Group ").chars().next() {
            Some('A') => 1,
            Some('B') => 2,
            Some('C') => 3,
            _ => 4,
        }
    };
    let pos = |l: u8, p: usize| -> Vec<(String, Row)> {
        tables.iter().filter(|(n, _)| league_of(n) == l).filter_map(|(_, t)| t.get(p).map(|r| (r.code.clone(), r.clone()))).collect()
    };
    let mut next: BTreeMap<String, u8> = BTreeMap::new();
    for (n, t) in &tables {
        for r in t {
            next.insert(r.code.clone(), league_of(n));
        }
    }
    for (c, _) in pos(1, 3) {
        next.insert(c, 2);
    }
    for (c, _) in pos(2, 0) {
        next.insert(c, 1);
    }
    for (c, _) in pos(2, 3) {
        next.insert(c, 3);
    }
    for (c, _) in pos(3, 0) {
        next.insert(c, 2);
    }
    for (c, _) in pos(4, 0) {
        next.insert(c, 3);
    }
    let mut c4 = pos(3, 3);
    c4.sort_by(|a, b| b.1.per_game().partial_cmp(&a.1.per_game()).unwrap_or(std::cmp::Ordering::Equal));
    for (c, _) in c4.iter().skip(2) {
        next.insert(c.clone(), 4);
    }
    let year = ed.year;
    let mar = window(year + 1, 3);
    // Quarter-finals: group winners against runners-up of another group.
    let w = pos(1, 0);
    let r = pos(1, 1);
    let mut qf = Vec::new();
    if w.len() == 4 && r.len() == 4 {
        for (i, j) in [(0usize, 1usize), (1, 0), (2, 3), (3, 2)] {
            qf.push(Tie { label: format!("Quarter-final {}", qf.len() + 1), a: w[i].0.clone(), b: r[j].0.clone(), legs: 2, winner: None, stakes: None });
        }
    }
    let mut po = Vec::new();
    let mut pair = |hi: Vec<(String, Row)>, lo: Vec<(String, Row)>, stakes: (u8, u8), name: &str| {
        let n = hi.len().min(lo.len());
        for i in 0..n {
            po.push(Tie {
                label: format!("{name} play-off {}", i + 1),
                a: hi[i].0.clone(),
                b: lo[(i + 1) % n].0.clone(),
                legs: 2,
                winner: None,
                stakes: Some(stakes),
            });
        }
    };
    pair(pos(1, 2), pos(2, 1), (1, 2), "A/B");
    pair(pos(2, 2), pos(3, 1), (2, 3), "B/C");
    pair(c4.iter().take(2).cloned().collect(), pos(4, 1), (3, 4), "C/D");
    let intl = &mut career.intl;
    for (stage, ties, weight) in [("qf", &qf, 20u8), ("po", &po, 15u8)] {
        for (ti, t) in ties.iter().enumerate() {
            // The higher seed (a) is at home in the second leg.
            add_fixture(intl, key, stage, format!("{}, 1st leg", t.label), None, Some(ti as u16), mar[0], &t.b, &t.a, false, String::new(), false, 1, weight);
            add_fixture(intl, key, stage, format!("{}, 2nd leg", t.label), None, Some(ti as u16), mar[1], &t.a, &t.b, false, String::new(), true, 2, weight);
        }
    }
    let ed = intl.editions.iter_mut().find(|x| x.key == key).unwrap();
    ed.next_league = next;
    if !qf.is_empty() {
        ed.stages.push(Stage { key: "qf".into(), name: "Quarter-finals".into(), ties: qf, ..Default::default() });
    }
    if !po.is_empty() {
        ed.stages.push(Stage { key: "po".into(), name: "Promotion and relegation play-offs".into(), ties: po, ..Default::default() });
    }
}

fn ens_finals(world: &World, career: &mut Career, key: &str) {
    let Some(ed) = career.intl.edition(key).cloned() else { return };
    let Some(qf) = ed.stage("qf") else { return };
    let w: Vec<String> = qf.ties.iter().filter_map(|t| t.winner.clone()).collect();
    if w.len() != 4 {
        return;
    }
    let mut host = w.clone();
    host.sort_by(|a, b| career.intl.points(b).total_cmp(&career.intl.points(a)));
    let host = host[0].clone();
    let grounds = host_grounds(world, key, std::slice::from_ref(&host));
    let jun = window(ed.year + 1, 6);
    let ties = vec![
        Tie { label: "Semi-final 1".into(), a: w[0].clone(), b: w[2].clone(), legs: 1, winner: None, stakes: None },
        Tie { label: "Semi-final 2".into(), a: w[1].clone(), b: w[3].clone(), legs: 1, winner: None, stakes: None },
    ];
    for (ti, t) in ties.iter().enumerate() {
        let v = grounds[ti % grounds.len()].name.clone();
        add_fixture(&mut career.intl, key, "sf", t.label.clone(), None, Some(ti as u16), jun[0].add_days(ti as i64 - 1), &t.a, &t.b, true, v, true, 0, 25);
    }
    let ed = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
    ed.hosts = vec![host];
    ed.stages.push(Stage { key: "sf".into(), name: "Finals Four: semi-finals".into(), ties, ..Default::default() });
}

// ------------------------------------------------------------ qualifying

fn create_qualifying(world: &World, career: &mut Career, t: i32) {
    let Some(kind) = super::tournament_of(t) else { return };
    let key = if kind == "euro_crown" { format!("euro_crown_q-{t}") } else { format!("globe_q_eur-{t}") };
    let comp = comp_of(&key).to_string();
    let auto = auto_hosts(&career.intl, t);
    let teams: Vec<String> = european(&career.intl).into_iter().filter(|c| !auto.contains(c)).collect();
    // Hosts who play in qualifying are kept in different groups.
    let hosts = career.intl.edition(&format!("{kind}-{t}")).map(|e| e.hosts.clone()).unwrap_or_default();
    let apart = |g: &[String], team: &str| !(hosts.iter().any(|h| h == team) && g.iter().any(|x| hosts.contains(x)));
    let n = teams.len();
    let fives = n.saturating_sub(48).min(12);
    let fours = 12 - fives;
    // Nations busy in March with the Euro Nations Series: quarter-finalists
    // only in groups of four; play-off sides at most one per group of five.
    let ens = career.intl.edition(&format!("ens-{}", t - 2)).cloned();
    let qf: Vec<String> =
        ens.as_ref().and_then(|e| e.stage("qf")).map(|s| s.ties.iter().flat_map(|x| [x.a.clone(), x.b.clone()]).collect()).unwrap_or_default();
    let po: Vec<String> =
        ens.as_ref().and_then(|e| e.stage("po")).map(|s| s.ties.iter().flat_map(|x| [x.a.clone(), x.b.clone()]).collect()).unwrap_or_default();
    let mut rng = rng_for(career, &key);
    let mut in4: Vec<String> = teams.iter().filter(|c| qf.contains(c)).cloned().collect();
    let po_in: Vec<String> = teams.iter().filter(|c| po.contains(c)).cloned().collect();
    let mut in5: Vec<String> = Vec::new();
    for (i, c) in po_in.iter().enumerate() {
        if i < fives {
            in5.push(c.clone());
        } else {
            in4.push(c.clone());
        }
    }
    let mut rest: Vec<String> = teams.iter().filter(|c| !in4.contains(c) && !in5.contains(c)).cloned().collect();
    rng.shuffle(&mut rest);
    while in4.len() < fours * 4 && !rest.is_empty() {
        in4.push(rest.remove(0));
    }
    in5.extend(rest);
    let rank = |v: &mut Vec<String>, intl: &Intl| v.sort_by(|a, b| intl.points(b).total_cmp(&intl.points(a)));
    rank(&mut in4, &career.intl);
    rank(&mut in5, &career.intl);
    let busy5 = in5.iter().filter(|c| po.contains(c)).cloned().collect::<Vec<_>>();
    let g5 = if fives > 0 {
        draw_uneven(&mut rng, &in5, &sizes(in5.len(), fives), &|g, t| {
            apart(g, t) && !(busy5.iter().any(|b| b == t) && g.iter().any(|x| busy5.contains(x)))
        })
    } else {
        Vec::new()
    };
    let g4 = if fours > 0 { draw_uneven(&mut rng, &in4, &sizes(in4.len(), fours), &apart) } else { Vec::new() };
    let mut groups: Vec<Group> = Vec::new();
    for g in g5.into_iter().chain(g4) {
        groups.push(Group { name: format!("Group {}", letter(groups.len())), teams: g });
    }
    let name = format!("{} {t}", display_name(world, &comp));
    career.intl.editions.push(Edition { key: key.clone(), comp: comp.clone(), name, year: t, ..Default::default() });
    let long = ahead(&window_days(&[(t - 1, 3), (t - 1, 6), (t - 1, 9), (t - 1, 10), (t - 1, 11)]), career.date);
    let short = ahead(&window_days(&[(t - 1, 9), (t - 1, 10), (t - 1, 11)]), career.date);
    for (gi, g) in groups.iter().enumerate() {
        let dates = if g.teams.len() >= 5 { &long } else { &short };
        let busy = po.clone();
        schedule_groups(
            world,
            &mut career.intl,
            &key,
            "groups",
            "",
            std::slice::from_ref(g),
            gi as u8,
            dates,
            &|teams| teams.iter().find(|c| busy.contains(c)).cloned(),
            25,
        );
    }
    let ed = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
    ed.stages.push(Stage { key: "groups".into(), name: "Groups".into(), groups, ..Default::default() });
}

/// Places in qualifying outside Europe: (direct, inter-confederation play-off).
fn confed_slots(confed: &str) -> (usize, usize) {
    match confed {
        "South America" => (6, 1),
        "North America" => (6, 2),
        "Africa" => (9, 1),
        "Asia" => (8, 1),
        "Oceania" => (1, 1),
        _ => (16, 0),
    }
}

fn confed_key(confed: &str) -> &'static str {
    match confed {
        "South America" => "sam",
        "North America" => "nam",
        "Africa" => "afr",
        "Asia" => "asi",
        "Oceania" => "oce",
        _ => "eur",
    }
}

fn create_confed_qualifying(world: &World, career: &mut Career, t: i32, confed: &str) {
    let key = format!("globe_q_{}-{t}", confed_key(confed));
    if career.intl.edition(&key).is_some() {
        return;
    }
    let comp = comp_of(&key).to_string();
    let auto = auto_hosts(&career.intl, t);
    let teams: Vec<String> = of_confed(&career.intl, confed).into_iter().filter(|c| !auto.contains(c)).collect();
    // With more than twelve nations North America starts with ties in March:
    // the best go straight to the three groups of four in the autumn.
    let march = window(t - 1, 3);
    if confed == "North America" && teams.len() > NORTH_GROUPS && career.date < march[0] {
        let ties = teams.len().min(2 * NORTH_GROUPS) - NORTH_GROUPS;
        let pool = &teams[NORTH_GROUPS - ties..(NORTH_GROUPS + ties)];
        let ties: Vec<Tie> = (0..ties)
            .map(|i| Tie { label: format!("First round, tie {}", i + 1), a: pool[i].clone(), b: pool[2 * ties - 1 - i].clone(), legs: 2, ..Default::default() })
            .collect();
        let name = format!("{} {t}", display_name(world, &comp));
        career.intl.editions.push(Edition { key: key.clone(), comp, name, year: t, ..Default::default() });
        crowns::two_legged(world, career, &key, "r1", "First round", ties, march);
        return;
    }
    let name = format!("{} {t}", display_name(world, &comp));
    career.intl.editions.push(Edition { key, comp, name, year: t, ..Default::default() });
    confed_groups(world, career, t, confed, teams);
}

/// Teams in North America's autumn groups.
const NORTH_GROUPS: usize = 12;

/// Draws a confederation's Globe Cup qualifying groups.
fn confed_groups(world: &World, career: &mut Career, t: i32, confed: &str, mut teams: Vec<String>) {
    let key = format!("globe_q_{}-{t}", confed_key(confed));
    if confed == "North America" {
        teams.truncate(NORTH_GROUPS);
    }
    // Every direct place in Africa goes to a group winner; Asia plays in
    // groups of six at most. Two match days a window allow ten rounds.
    let hosts = auto_hosts(&career.intl, t).iter().filter(|h| confed_of(h) == confed).count();
    let africa = confed_slots(confed).0.saturating_sub(hosts).max(teams.len().div_ceil(6));
    let (n_groups, dates) = match confed {
        "South America" => (1, window_days(&[(t - 2, 6), (t - 2, 9), (t - 2, 10), (t - 2, 11), (t - 1, 3), (t - 1, 6), (t - 1, 9), (t - 1, 10), (t - 1, 11)])),
        "North America" => (3, window_days(&[(t - 1, 9), (t - 1, 10), (t - 1, 11)])),
        "Africa" => (if teams.len() < 30 { 4 } else { africa }, window_days(&[(t - 1, 3), (t - 1, 6), (t - 1, 9), (t - 1, 10), (t - 1, 11)])),
        "Asia" => (teams.len().div_ceil(6).max(3), window_days(&[(t - 1, 3), (t - 1, 6), (t - 1, 9), (t - 1, 10), (t - 1, 11)])),
        _ => (1, window_days(&[(t - 1, 3), (t - 1, 6), (t - 1, 9), (t - 1, 10), (t - 1, 11)])),
    };
    let dates = ahead(&dates, career.date);
    let mut rng = rng_for(career, &key);
    let drawn = if n_groups == 1 { vec![teams.clone()] } else { draw_uneven(&mut rng, &teams, &sizes(teams.len(), n_groups), &|_, _| true) };
    let groups: Vec<Group> = drawn
        .into_iter()
        .enumerate()
        .map(|(i, g)| Group { name: if n_groups == 1 { "Table".to_string() } else { format!("Group {}", letter(i)) }, teams: g })
        .collect();
    schedule_groups(world, &mut career.intl, &key, "groups", "", &groups, 0, &dates, &|_| None, 25);
    let ed = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
    ed.stages.push(Stage { key: "groups".into(), name: "Groups".into(), groups, ..Default::default() });
}

/// Every team of a group stage in place order: all group winners first
/// (best record first), then all runners-up, and so on.
pub(super) fn by_place(intl: &Intl, ed: &Edition) -> Vec<(usize, Row)> {
    let Some(st) = ed.stage("groups") else { return Vec::new() };
    let mut all: Vec<(usize, Row)> = Vec::new();
    for gi in 0..st.groups.len() {
        for (p, r) in group_table(intl, ed, "groups", gi).into_iter().enumerate() {
            all.push((p, r));
        }
    }
    all.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.per_game().partial_cmp(&a.1.per_game()).unwrap_or(std::cmp::Ordering::Equal)));
    all
}

/// The Euro Nations Series ranking: league, then place and record.
fn ens_ranking(intl: &Intl, t: i32) -> Vec<String> {
    let Some(ed) = intl.edition(&format!("ens-{}", t - 2)) else { return intl.ranked() };
    let Some(st) = ed.stage("groups") else { return intl.ranked() };
    let mut v: Vec<(u8, usize, Row)> = Vec::new();
    for gi in 0..st.groups.len() {
        let l = st.groups[gi].name.trim_start_matches("Group ").chars().next().map(|c| c as u8).unwrap_or(b'Z');
        for (p, r) in group_table(intl, ed, "groups", gi).into_iter().enumerate() {
            v.push((l, p, r));
        }
    }
    v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(b.2.per_game().partial_cmp(&a.2.per_game()).unwrap_or(std::cmp::Ordering::Equal)));
    // Group winners first, by league, then everyone else.
    let mut out: Vec<String> = v.iter().filter(|x| x.1 == 0).map(|x| x.2.code.clone()).collect();
    out.extend(v.iter().filter(|x| x.1 != 0).map(|x| x.2.code.clone()));
    out
}

fn create_playoffs(world: &World, career: &mut Career, t: i32) {
    let Some(kind) = super::tournament_of(t) else { return };
    let auto = auto_hosts(&career.intl, t);
    let euro = kind == "euro_crown";
    let qkey = if euro { format!("euro_crown_q-{t}") } else { format!("globe_q_eur-{t}") };
    let hosts = career.intl.edition(&format!("{kind}-{t}")).map(|e| e.hosts.clone()).unwrap_or_default();
    // Europe.
    if let Some(ed) = career.intl.edition(&qkey).cloned() {
        let places = by_place(&career.intl, &ed);
        let groups = ed.stage("groups").map(|s| s.groups.len()).unwrap_or(12);
        let winners: Vec<String> = places.iter().filter(|x| x.0 == 0).map(|x| x.1.code.clone()).collect();
        let runners: Vec<String> = places.iter().filter(|x| x.0 == 1).map(|x| x.1.code.clone()).collect();
        let eu_hosts = auto.iter().filter(|h| confed_of(h) == "Europe").count();
        let mut two_legs = false;
        let (qualified, pool): (Vec<String>, Vec<String>) = if euro {
            let slots = 24usize.saturating_sub(auto.len());
            let direct_ru = slots.saturating_sub(groups).min(8);
            let mut q = winners.clone();
            q.extend(runners.iter().take(direct_ru).cloned());
            // The places held back go to the best hosts that failed.
            if hosts_qualify(kind, hosts.len()) {
                let failed: Vec<String> = places.iter().map(|x| &x.1.code).filter(|c| hosts.contains(c) && !q.contains(c)).cloned().collect();
                q.extend(failed.into_iter().take(HELD_PLACES.saturating_sub(auto.len())));
            }
            // The places left: one per path of four teams, or, when there
            // are too many for that, one per tie between two teams.
            let paths = slots.saturating_sub(q.len());
            two_legs = paths > 3;
            let size = if two_legs { paths * 2 } else { paths * 4 };
            let mut pool: Vec<String> = runners.iter().skip(direct_ru).filter(|c| !q.contains(c)).take(size).cloned().collect();
            for c in ens_ranking(&career.intl, t) {
                if pool.len() >= size {
                    break;
                }
                if !q.contains(&c) && !pool.contains(&c) && !auto.contains(&c) {
                    pool.push(c);
                }
            }
            (q, pool)
        } else {
            let slots = 16usize.saturating_sub(eu_hosts);
            let paths = slots.saturating_sub(winners.len()).min(4);
            let mut pool: Vec<String> = runners.iter().take(paths * 3).cloned().collect();
            let mut nl = 0;
            for c in ens_ranking(&career.intl, t) {
                if nl >= paths {
                    break;
                }
                if !winners.contains(&c) && !runners.contains(&c) && !auto.contains(&c) {
                    pool.push(c);
                    nl += 1;
                }
            }
            for c in runners.iter().skip(paths * 3) {
                if pool.len() >= paths * 4 {
                    break;
                }
                pool.push(c.clone());
            }
            (winners.clone(), pool)
        };
        let paths = if two_legs { 0 } else { pool.len() / 4 };
        let ed = career.intl.editions.iter_mut().find(|x| x.key == qkey).unwrap();
        ed.qualified = qualified;
        ed.playoff = pool.clone();
        let mar = window(t, 3);
        if two_legs {
            // Home and away, best against worst, the better team at home
            // second; the winners are through.
            let mut ties = Vec::new();
            for i in 0..pool.len() / 2 {
                let (a, b) = (pool[i].clone(), pool[pool.len() - 1 - i].clone());
                ties.push(Tie { label: format!("Play-off {}", i + 1), a, b, legs: 2, winner: None, stakes: None });
            }
            for (ti, tie) in ties.iter().enumerate() {
                let tie_no = Some(ti as u16);
                let (first, second) = (home_venue(world, &tie.b), home_venue(world, &tie.a));
                let intl = &mut career.intl;
                add_fixture(intl, &qkey, "po-final", format!("{}, 1st leg", tie.label), None, tie_no, mar[0], &tie.b, &tie.a, false, first, false, 1, 30);
                add_fixture(intl, &qkey, "po-final", format!("{}, 2nd leg", tie.label), None, tie_no, mar[1], &tie.a, &tie.b, false, second, true, 2, 30);
            }
            let ed = career.intl.editions.iter_mut().find(|x| x.key == qkey).unwrap();
            ed.stages.push(Stage { key: "po-final".into(), name: "Play-off ties".into(), ties, ..Default::default() });
        }
        let mut ties = Vec::new();
        for p in 0..paths {
            let s = [&pool[p], &pool[2 * paths - 1 - p], &pool[2 * paths + p], &pool[4 * paths - 1 - p]];
            let path = letter(p);
            ties.push(Tie { label: format!("Path {path}, semi-final 1"), a: s[0].clone(), b: s[3].clone(), legs: 1, winner: None, stakes: None });
            ties.push(Tie { label: format!("Path {path}, semi-final 2"), a: s[1].clone(), b: s[2].clone(), legs: 1, winner: None, stakes: None });
        }
        for (ti, tie) in ties.iter().enumerate() {
            let v = home_venue(world, &tie.a);
            add_fixture(&mut career.intl, &qkey, "po-sf", tie.label.clone(), None, Some(ti as u16), mar[0], &tie.a, &tie.b, false, v, true, 0, 30);
        }
        if !ties.is_empty() {
            let ed = career.intl.editions.iter_mut().find(|x| x.key == qkey).unwrap();
            ed.stages.push(Stage { key: "po-sf".into(), name: "Play-off semi-finals".into(), ties, ..Default::default() });
        }
    }
    if euro {
        return;
    }
    // The other confederations, then the play-off tournament.
    let mut ic: Vec<String> = Vec::new();
    for confed in ["South America", "North America", "Africa", "Asia", "Oceania"] {
        let key = format!("globe_q_{}-{t}", confed_key(confed));
        let (direct, po) = confed_slots(confed);
        let direct = direct.saturating_sub(auto.iter().filter(|h| confed_of(h) == confed).count());
        let Some(ed) = career.intl.edition(&key).cloned() else { continue };
        let order: Vec<String> = by_place(&career.intl, &ed).into_iter().map(|x| x.1.code).collect();
        let q: Vec<String> = order.iter().take(direct).cloned().collect();
        let p: Vec<String> = order.iter().skip(direct).take(po).cloned().collect();
        ic.extend(p.iter().cloned());
        let ed = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
        ed.qualified = q;
        ed.playoff = p;
        ed.done = true;
        for s in ed.stages.iter_mut() {
            s.done = true;
        }
    }
    if ic.len() >= 6 {
        ic.sort_by(|a, b| career.intl.points(b).total_cmp(&career.intl.points(a)));
        let key = format!("globe_po-{t}");
        let name = format!("{} play-off tournament {t}", display_name(world, "globe_cup"));
        let grounds = host_grounds(world, &key, &hosts);
        let mar = window(t, 3);
        let ties = vec![
            Tie { label: "Semi-final 1".into(), a: ic[3].clone(), b: ic[4].clone(), legs: 1, winner: None, stakes: None },
            Tie { label: "Semi-final 2".into(), a: ic[2].clone(), b: ic[5].clone(), legs: 1, winner: None, stakes: None },
        ];
        career.intl.editions.push(Edition {
            key: key.clone(),
            comp: "globe_cup".into(),
            name,
            year: t,
            hosts: hosts.clone(),
            playoff: ic.clone(),
            ..Default::default()
        });
        for (ti, tie) in ties.iter().enumerate() {
            add_fixture(
                &mut career.intl,
                &key,
                "sf",
                tie.label.clone(),
                None,
                Some(ti as u16),
                mar[0],
                &tie.a,
                &tie.b,
                true,
                grounds[ti % grounds.len()].name.clone(),
                true,
                0,
                30,
            );
        }
        let ed = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
        ed.stages.push(Stage { key: "sf".into(), name: "Semi-finals".into(), ties, ..Default::default() });
    }
}

// ------------------------------------------------------------ the finals

/// Everyone through to a tournament: hosts, qualifiers, play-off winners;
/// topped up by ranking where qualifying never happened in this career.
pub fn finalists(intl: &Intl, t: i32) -> Vec<String> {
    let Some(kind) = super::tournament_of(t) else { return Vec::new() };
    let euro = kind == "euro_crown";
    let mut out: Vec<String> = auto_hosts(intl, t);
    if euro && intl.edition(&format!("euro_crown_q-{t}")).is_none() {
        out = intl.edition(&format!("{kind}-{t}")).map(|e| e.hosts.clone()).unwrap_or_default();
    }
    let keys: Vec<String> = if euro {
        vec![format!("euro_crown_q-{t}")]
    } else {
        ["eur", "sam", "nam", "afr", "asi", "oce"].iter().map(|c| format!("globe_q_{c}-{t}")).chain([format!("globe_po-{t}")]).collect()
    };
    for k in &keys {
        if let Some(e) = intl.edition(k) {
            for c in &e.qualified {
                if !out.contains(c) {
                    out.push(c.clone());
                }
            }
        }
    }
    let size = if euro { 24 } else { 48 };
    if out.len() < size {
        // Fill by ranking, keeping each confederation's share.
        let ranked = intl.ranked();
        let quota = |confed: &str| -> usize {
            if euro {
                return if confed == "Europe" { 24 } else { 0 };
            }
            match confed {
                "Europe" => 16,
                "South America" => 6,
                "North America" => 6,
                "Africa" => 9,
                "Asia" => 8,
                "Oceania" => 1,
                _ => 0,
            }
        };
        for confed in data::CONFEDS {
            let have = out.iter().filter(|c| confed_of(c) == confed).count();
            let add: Vec<String> =
                ranked.iter().filter(|c| confed_of(c) == confed && !out.contains(c)).take(quota(confed).saturating_sub(have)).cloned().collect();
            out.extend(add);
        }
        for c in &ranked {
            if out.len() >= size {
                break;
            }
            if !out.contains(c) && (!euro || confed_of(c) == "Europe") {
                out.push(c.clone());
            }
        }
    }
    out.truncate(size);
    out
}

/// Day offsets from a tournament's opening day for each stage.
pub(super) fn days_of(comp: &str, stage: &str) -> Vec<i64> {
    match (comp, stage) {
        ("euro_crown", "r16") => vec![15, 15, 16, 16, 17, 17, 18, 18],
        ("euro_crown", "qf") => vec![21, 21, 22, 22],
        ("euro_crown", "sf") => vec![25, 26],
        ("euro_crown", "final") => vec![30],
        ("globe_cup", "r32") => (0..16).map(|i| 16 + i / 4).collect(),
        ("globe_cup", "r16") => (0..8).map(|i| 22 + i / 2).collect(),
        ("globe_cup", "qf") => vec![28, 28, 29, 29],
        ("globe_cup", "sf") => vec![32, 33],
        ("globe_cup", "third") => vec![36],
        ("globe_cup", "final") => vec![37],
        _ => crowns::days(comp, stage),
    }
}

pub(super) fn opening_day(t: i32, comp: &str) -> Date {
    match comp {
        "euro_crown" => Date::new(t, 6, 8).next_weekday(4),
        "globe_cup" => Date::new(t, 6, 10).next_weekday(3),
        _ => crowns::opens(comp, t),
    }
}

/// Draws a finals tournament's groups from pots of ranked teams (`order`:
/// the hosts, then the rest by ranking). Hosts open groups A, B, C...
pub(super) fn draw_finals(rng: &mut Rng, hosts: &[String], order: &[String], n_groups: usize, ok: &dyn Fn(&[String], &str) -> bool) -> Vec<Vec<String>> {
    let mut pots = pots_of(order, n_groups);
    // Hosts open groups A, B, C...: take them out of pot 1 and seat them first.
    let host_n = hosts.len().min(n_groups);
    let pot1_rest: Vec<String> = pots[0].iter().skip(host_n).cloned().collect();
    pots[0] = pot1_rest;
    // Draw pots 1 to 4 into the groups the hosts do not already lead.
    let mut groups: Vec<Vec<String>> = vec![Vec::new(); n_groups];
    for (i, h) in hosts.iter().take(n_groups).enumerate() {
        groups[i].push(h.clone());
    }
    let open: Vec<usize> = (host_n..n_groups).collect();
    let drawn_first = draw_groups(rng, &[pots[0].clone()], open.len(), &|_, _| true);
    for (k, g) in open.iter().enumerate() {
        groups[*g].extend(drawn_first.get(k).cloned().unwrap_or_default());
    }
    for pot in pots.iter().skip(1) {
        let mut pot = pot.clone();
        let mut done = false;
        for _ in 0..300 {
            rng.shuffle(&mut pot);
            let mut trial = groups.clone();
            let mut good = true;
            for team in &pot {
                let level = trial.iter().map(|g| g.len()).min().unwrap_or(0);
                match (0..n_groups).find(|&g| trial[g].len() == level && ok(&trial[g], team)) {
                    Some(g) => trial[g].push(team.clone()),
                    None => {
                        good = false;
                        break;
                    }
                }
            }
            if good {
                groups = trial;
                done = true;
                break;
            }
        }
        if !done {
            // The rules cannot all be kept: fill the groups in order.
            for team in &pot {
                let level = groups.iter().map(|g| g.len()).min().unwrap_or(0);
                let g = (0..n_groups).find(|&g| groups[g].len() == level).unwrap_or(0);
                groups[g].push(team.clone());
            }
        }
    }
    groups
}

fn create_tournament(world: &World, career: &mut Career, t: i32) {
    let Some(kind) = super::tournament_of(t) else { return };
    let euro = kind == "euro_crown";
    let key = format!("{kind}-{t}");
    if career.intl.edition(&key).is_none() {
        hosts_for(world, career, t);
    }
    let teams = finalists(&career.intl, t);
    let hosts: Vec<String> = career.intl.edition(&key).map(|e| e.hosts.clone()).unwrap_or_default().into_iter().filter(|h| teams.contains(h)).collect();
    let n_groups = if euro { 6 } else { 12 };
    let mut ranked: Vec<String> = teams.iter().filter(|c| !hosts.contains(c)).cloned().collect();
    ranked.sort_by(|a, b| career.intl.points(b).total_cmp(&career.intl.points(a)));
    let mut order = hosts.clone();
    order.extend(ranked);
    let mut rng = rng_for(career, &key);
    let ok = |g: &[String], team: &str| -> bool {
        if euro {
            return true;
        }
        let c = confed_of(team);
        let same = g.iter().filter(|x| confed_of(x) == c).count();
        same < if c == "Europe" { 2 } else { 1 }
    };
    let groups = draw_finals(&mut rng, &hosts, &order, n_groups, &ok);
    let groups: Vec<Group> = groups.into_iter().enumerate().map(|(i, g)| Group { name: format!("Group {}", letter(i)), teams: g }).collect();
    let open_day = opening_day(t, kind);
    let all_hosts = career.intl.edition(&key).map(|e| e.hosts.clone()).unwrap_or_default();
    let grounds = host_grounds(world, &key, &all_hosts);
    let per_day = if euro { 2 } else { 3 };
    let mut matches: Vec<(usize, usize, Date, String, String)> = Vec::new();
    for (gi, g) in groups.iter().enumerate() {
        let rounds = round_robin(&g.teams, false);
        for (ri, round) in rounds.iter().enumerate() {
            let day = (gi / per_day) as i64 + ri as i64 * if euro { 4 } else { 5 };
            for (h, a) in round {
                matches.push((gi, ri, open_day.add_days(day), h.clone(), a.clone()));
            }
        }
    }
    let share: Vec<(Date, String, String)> = matches.iter().map(|m| (m.2, m.3.clone(), m.4.clone())).collect();
    for ((gi, ri, date, h, a), v) in matches.iter().zip(share_grounds(&grounds, &all_hosts, &share)) {
        let label = format!("{}, Matchday {}", groups[*gi].name, ri + 1);
        add_fixture(&mut career.intl, &key, "groups", label, Some(*gi as u8), None, *date, h, a, !hosts.contains(h), v, false, 0, 50);
    }
    let ed = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
    ed.stages.push(Stage { key: "groups".into(), name: "Group stage".into(), groups, ..Default::default() });
    ed.name = format!("{} {t}", display_name(world, kind));
}

/// Round of 16 at the Euro Crown and round of 32 at the Globe Cup: group
/// winners, runners-up and the best third-placed teams, on the real
/// brackets (which third-placed team meets which winner depends on the
/// groups they come from).
fn first_knockout(intl: &Intl, ed: &Edition, euro: bool) -> Vec<Tie> {
    let st = ed.stage("groups").unwrap();
    let tables: Vec<Vec<Row>> = (0..st.groups.len()).map(|gi| group_table(intl, ed, "groups", gi)).collect();
    // (side a, side b): "1A" winner, "2C" runner-up, "3ADEF" best third from those groups.
    let plan: Vec<(&str, &str)> = if euro {
        vec![("1B", "3ADEF"), ("1A", "2C"), ("1F", "3ABC"), ("2D", "2E"), ("1E", "3ABCD"), ("1D", "2F"), ("1C", "3DEF"), ("2A", "2B")]
    } else {
        vec![
            ("1E", "3ABCDF"),
            ("1I", "3CDFGH"),
            ("2A", "2B"),
            ("1F", "2C"),
            ("2K", "2L"),
            ("1H", "2J"),
            ("1D", "3BEFIJ"),
            ("1G", "3AEHIJ"),
            ("1C", "2F"),
            ("2E", "2I"),
            ("1A", "3CEFHI"),
            ("1L", "3EHIJK"),
            ("1J", "2H"),
            ("2D", "2G"),
            ("1B", "3EFGIJ"),
            ("1K", "3DEIJL"),
        ]
    };
    seat_bracket(&tables, &plan, if euro { 4 } else { 8 }, if euro { "Round of 16" } else { "Round of 32" })
}

/// The first knockout round from a plan of sides: "1A" is group A's winner
/// ("2A" its second, and so on), "3ADEF" one of the `take` best third-placed
/// teams, from one of those groups.
pub(super) fn seat_bracket(tables: &[Vec<Row>], plan: &[(&str, &str)], take: usize, name: &str) -> Vec<Tie> {
    let pos = |g: char, p: usize| -> String {
        let gi = GROUP_LETTERS.find(g).unwrap_or(0);
        tables.get(gi).and_then(|t| t.get(p)).map(|r| r.code.clone()).unwrap_or_default()
    };
    let mut thirds: Vec<(char, Row)> = tables.iter().enumerate().filter_map(|(gi, t)| t.get(2).map(|r| (letter(gi), r.clone()))).collect();
    thirds.sort_by(|a, b| b.1.per_game().partial_cmp(&a.1.per_game()).unwrap_or(std::cmp::Ordering::Equal));
    let best: Vec<char> = thirds.iter().take(take).map(|t| t.0).collect();
    // Seat the best thirds into their slots (backtracking).
    let slots: Vec<(usize, Vec<char>)> = plan.iter().enumerate().filter(|(_, p)| p.1.starts_with('3') && take > 0).map(|(i, p)| (i, p.1[1..].chars().collect())).collect();
    fn seat(slots: &[(usize, Vec<char>)], k: usize, left: &mut Vec<char>, out: &mut Vec<char>) -> bool {
        if k == slots.len() {
            return true;
        }
        for i in 0..left.len() {
            let g = left[i];
            if slots[k].1.contains(&g) {
                left.remove(i);
                out.push(g);
                if seat(slots, k + 1, left, out) {
                    return true;
                }
                out.pop();
                left.insert(i, g);
            }
        }
        false
    }
    let mut left = best.clone();
    let mut seated = Vec::new();
    if !seat(&slots, 0, &mut left, &mut seated) {
        seated = best.clone();
    }
    let side = |s: &str, i: usize| -> String {
        let mut c = s.chars();
        match c.next().and_then(|d| d.to_digit(10)) {
            Some(p) if p != 3 || take == 0 => pos(c.next().unwrap_or('A'), p as usize - 1),
            _ => {
                let k = slots.iter().position(|x| x.0 == i).unwrap_or(0);
                seated.get(k).map(|g| pos(*g, 2)).unwrap_or_default()
            }
        }
    };
    plan.iter()
        .enumerate()
        .map(|(i, p)| Tie { label: format!("{name}, match {}", i + 1), a: side(p.0, i), b: side(p.1, i), legs: 1, winner: None, stakes: None })
        .collect()
}

/// Winners of a round, paired in bracket order.
fn next_round(prev: &Stage, label: &str) -> Vec<Tie> {
    let w: Vec<String> = prev.ties.iter().filter_map(|t| t.winner.clone()).collect();
    w.chunks(2)
        .enumerate()
        .filter(|(_, p)| p.len() == 2)
        .map(|(i, p)| Tie {
            label: if w.len() == 2 { label.to_string() } else { format!("{label} {}", i + 1) },
            a: p[0].clone(),
            b: p[1].clone(),
            legs: 1,
            winner: None,
            stakes: None,
        })
        .collect()
}

pub(super) fn add_round(world: &World, career: &mut Career, key: &str, stage: &str, name: &str, ties: Vec<Tie>, days: Vec<Date>, weight: u8) {
    let hosts = career.intl.edition(key).map(|e| e.hosts.clone()).unwrap_or_default();
    let grounds = host_grounds(world, key, &hosts);
    let day = |ti: usize| days.get(ti).or(days.last()).copied().unwrap_or(career.date.add_days(1));
    // The final is at the biggest ground, or the one named for it; so are
    // the semi-finals of a tournament whose real grounds are named. Other
    // late rounds take the next grounds in order, early ones share them all.
    let named = key == "euro_crown-2028" && grounds.len() == GROUNDS_2028.len() && grounds[0].name == GROUNDS_2028[0].0;
    let venues: Vec<String> = match stage {
        "final" if ties.len() == 1 => vec![grounds[0].name.clone()],
        "sf" if named => vec![grounds[0].name.clone(); ties.len()],
        "qf" if named => (0..ties.len()).map(|i| grounds[i % grounds.len()].name.clone()).collect(),
        "sf" | "qf" | "third" => (0..ties.len()).map(|i| grounds[(i + 1) % grounds.len()].name.clone()).collect(),
        _ => share_grounds(&grounds, &hosts, &ties.iter().enumerate().map(|(i, t)| (day(i), t.a.clone(), t.b.clone())).collect::<Vec<_>>()),
    };
    for (ti, t) in ties.iter().enumerate() {
        let date = days.get(ti).or(days.last()).copied().unwrap_or(career.date.add_days(1));
        let venue = venues[ti].clone();
        let neutral = !hosts.contains(&t.a);
        add_fixture(
            &mut career.intl,
            key,
            stage,
            t.label.clone(),
            None,
            Some(ti as u16),
            date,
            &t.a,
            &t.b,
            neutral,
            venue,
            true,
            0,
            weight,
        );
    }
    let ed = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
    ed.stages.push(Stage { key: stage.into(), name: name.into(), ties, ..Default::default() });
}

// ------------------------------------------------------------ settling

/// The winner of a tie once its matches are played.
fn tie_winner(intl: &Intl, key: &str, stage: &str, ti: usize, tie: &Tie) -> Option<String> {
    let fx: Vec<&IntlFixture> = intl.fixtures.iter().filter(|f| f.edition == key && f.stage == stage && f.tie == Some(ti as u16)).collect();
    if fx.is_empty() || fx.iter().any(|f| f.result.is_none()) {
        return None;
    }
    let last = fx.iter().max_by_key(|f| f.leg).unwrap();
    let r = last.result.as_ref().unwrap();
    let mut goals: BTreeMap<&str, u16> = BTreeMap::new();
    for f in &fx {
        let r = f.result.as_ref().unwrap();
        *goals.entry(f.home.as_str()).or_default() += u16::from(r.home_goals);
        *goals.entry(f.away.as_str()).or_default() += u16::from(r.away_goals);
    }
    let (a, b) = (goals.get(tie.a.as_str()).copied().unwrap_or(0), goals.get(tie.b.as_str()).copied().unwrap_or(0));
    if a != b {
        return Some(if a > b { tie.a.clone() } else { tie.b.clone() });
    }
    match r.penalties {
        Some((h, aw)) => Some(if h > aw { last.home.clone() } else { last.away.clone() }),
        None => Some(if intl.points(&tie.a) >= intl.points(&tie.b) { tie.a.clone() } else { tie.b.clone() }),
    }
}

/// After the day's matches: settle finished stages and draw what follows.
pub fn settle(world: &World, career: &mut Career) {
    let keys: Vec<String> = career.intl.editions.iter().filter(|e| !e.done).map(|e| e.key.clone()).collect();
    for key in keys {
        loop {
            let Some(ed) = career.intl.edition(&key).cloned() else { break };
            let Some((si, st)) = ed.stages.iter().enumerate().find(|(_, s)| !s.done).map(|(i, s)| (i, s.clone())) else { break };
            let fx: Vec<&IntlFixture> = career.intl.fixtures.iter().filter(|f| f.edition == key && f.stage == st.key).collect();
            if fx.is_empty() || fx.iter().any(|f| f.result.is_none()) {
                break;
            }
            // Tie winners.
            let winners: Vec<Option<String>> = st.ties.iter().enumerate().map(|(ti, t)| tie_winner(&career.intl, &key, &st.key, ti, t)).collect();
            {
                let e = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
                for (ti, w) in winners.iter().enumerate() {
                    e.stages[si].ties[ti].winner = w.clone();
                }
                e.stages[si].done = true;
            }
            after_stage(world, career, &key, &st.key);
        }
    }
}

fn finish(world: &World, career: &mut Career, key: &str, winner: Option<String>, runner_up: Option<String>) {
    let e = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
    e.winner = winner.clone();
    e.runner_up = runner_up;
    e.done = true;
    if let Some(w) = winner {
        let name = e.name.clone();
        career.intl.done.push(format!("won:{key}:{w}"));
        let _ = name;
    }
    crate::career::extra::gala::on_intl_tournament_finished(world, career, key);
}

fn after_stage(world: &World, career: &mut Career, key: &str, stage: &str) {
    let ed = career.intl.edition(key).cloned().unwrap();
    let comp = ed.comp.as_str();
    let st = ed.stage(stage).cloned().unwrap();
    let t = ed.year;
    match (comp, stage) {
        ("ens", "groups") => ens_knockouts(career, key),
        ("ens", "qf") => ens_finals(world, career, key),
        ("ens", "po") => {
            let e = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
            for tie in &st.ties {
                if let (Some(w), Some((hi, lo))) = (&tie.winner, tie.stakes) {
                    let l = if w == &tie.a { &tie.b } else { &tie.a };
                    e.next_league.insert(w.clone(), hi);
                    e.next_league.insert(l.clone(), lo);
                }
            }
        }
        ("ens", "sf") => {
            let jun = window(t + 1, 6);
            let w: Vec<String> = st.ties.iter().filter_map(|x| x.winner.clone()).collect();
            let l: Vec<String> = st.ties.iter().filter_map(|x| x.winner.as_ref().map(|w| if w == &x.a { x.b.clone() } else { x.a.clone() })).collect();
            if w.len() == 2 {
                add_round(
                    world,
                    career,
                    key,
                    "third",
                    "Third-place match",
                    vec![Tie { label: "Third-place match".into(), a: l[0].clone(), b: l[1].clone(), legs: 1, winner: None, stakes: None }],
                    vec![jun[1].add_days(-1)],
                    15,
                );
                add_round(
                    world,
                    career,
                    key,
                    "final",
                    "Final",
                    vec![Tie { label: "Final".into(), a: w[0].clone(), b: w[1].clone(), legs: 1, winner: None, stakes: None }],
                    vec![jun[1]],
                    25,
                );
            }
        }
        ("ens", "final") => {
            let tie = &st.ties[0];
            let ru = tie.winner.as_ref().map(|w| if w == &tie.a { tie.b.clone() } else { tie.a.clone() });
            finish(world, career, key, tie.winner.clone(), ru);
        }
        ("ens", _) => {}
        ("euro_crown_q" | "globe_q_eur", "groups") => {}
        ("euro_crown_q" | "globe_q_eur", "po-sf") => {
            let mar = window(t, 3);
            let w: Vec<String> = st.ties.iter().filter_map(|x| x.winner.clone()).collect();
            let mut rng = rng_for(career, &format!("{key}-final"));
            let ties: Vec<Tie> = w
                .chunks(2)
                .enumerate()
                .filter(|(_, p)| p.len() == 2)
                .map(|(i, p)| {
                    let (a, b) = if rng.chance(0.5) { (p[0].clone(), p[1].clone()) } else { (p[1].clone(), p[0].clone()) };
                    Tie { label: format!("Path {}, final", letter(i)), a, b, legs: 1, winner: None, stakes: None }
                })
                .collect();
            for (ti, tie) in ties.iter().enumerate() {
                let v = home_venue(world, &tie.a);
                add_fixture(&mut career.intl, key, "po-final", tie.label.clone(), None, Some(ti as u16), mar[1], &tie.a, &tie.b, false, v, true, 0, 30);
            }
            let e = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
            e.stages.push(Stage { key: "po-final".into(), name: "Play-off finals".into(), ties, ..Default::default() });
        }
        ("euro_crown_q" | "globe_q_eur", "po-final") => {
            let e = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
            for tie in &st.ties {
                if let Some(w) = &tie.winner {
                    e.qualified.push(w.clone());
                }
            }
            e.done = true;
        }
        ("globe_cup", "sf") if key.starts_with("globe_po") => {
            let mar = window(t, 3);
            let seeds = ed.playoff.clone();
            let w: Vec<String> = st.ties.iter().filter_map(|x| x.winner.clone()).collect();
            if w.len() == 2 && seeds.len() >= 2 {
                let ties = vec![
                    Tie { label: "Final 1".into(), a: seeds[0].clone(), b: w[0].clone(), legs: 1, winner: None, stakes: None },
                    Tie { label: "Final 2".into(), a: seeds[1].clone(), b: w[1].clone(), legs: 1, winner: None, stakes: None },
                ];
                add_round(world, career, key, "final", "Finals", ties, vec![mar[1], mar[1]], 30);
            }
        }
        ("globe_cup", "final") if key.starts_with("globe_po") => {
            let e = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
            e.qualified = st.ties.iter().filter_map(|x| x.winner.clone()).collect();
            e.done = true;
        }
        ("globe_q_nam", "r1") => {
            // The winners join the nations that had no tie to play.
            let auto = auto_hosts(&career.intl, t);
            let lost = |c: &String| st.ties.iter().any(|x| (&x.a == c || &x.b == c) && x.winner.as_ref() != Some(c));
            let teams = of_confed(&career.intl, "North America").into_iter().filter(|c| !auto.contains(c) && !lost(c)).collect();
            confed_groups(world, career, t, "North America", teams);
        }
        ("africa_crown_q" | "north_crown_q", _) => crowns::qualifying_done(career, key, &st.ties),
        (c, "groups") if crowns::is_crown(c) => crowns::knockouts(world, career, key),
        ("euro_crown" | "globe_cup", "groups") => {
            let euro = comp == "euro_crown";
            let ties = first_knockout(&career.intl, &ed, euro);
            let open = opening_day(t, comp);
            let first = if euro { "r16" } else { "r32" };
            let days = days_of(comp, first).into_iter().map(|d| open.add_days(d)).collect();
            mark_out(career, &ed, &ties);
            add_round(world, career, key, first, if euro { "Round of 16" } else { "Round of 32" }, ties, days, 60);
        }
        (_, s) if crowns::is_finals(key) => {
            let open = opening_day(t, comp);
            let weight = if crowns::is_crown(comp) { 40 } else { 60 };
            for tie in &st.ties {
                if let Some(w) = &tie.winner {
                    let l = if w == &tie.a { &tie.b } else { &tie.a };
                    if s != "third" && s != "final" {
                        if let Some(team) = career.intl.teams.get_mut(l) {
                            team.out_on = Some(career.date);
                        }
                    }
                }
            }
            let next: Option<(&str, &str)> = match s {
                "r32" => Some(("r16", "Round of 16")),
                "r16" => Some(("qf", "Quarter-final")),
                "qf" => Some(("sf", "Semi-final")),
                "sf" => Some(("final", "Final")),
                _ => None,
            };
            if let Some((nk, nn)) = next {
                let ties = next_round(&st, nn);
                let days = days_of(comp, nk).into_iter().map(|d| open.add_days(d)).collect();
                if (comp == "globe_cup" || crowns::has_third_place(comp)) && nk == "final" {
                    let losers: Vec<String> =
                        st.ties.iter().filter_map(|x| x.winner.as_ref().map(|w| if w == &x.a { x.b.clone() } else { x.a.clone() })).collect();
                    if losers.len() == 2 {
                        let third =
                            vec![Tie { label: "Third-place match".into(), a: losers[0].clone(), b: losers[1].clone(), legs: 1, winner: None, stakes: None }];
                        let d = days_of(comp, "third").into_iter().map(|d| open.add_days(d)).collect();
                        add_round(world, career, key, "third", "Third-place match", third, d, weight);
                    }
                }
                let stage_name = match nk {
                    "qf" => "Quarter-finals",
                    "sf" => "Semi-finals",
                    "r16" => "Round of 16",
                    _ => "Final",
                };
                add_round(world, career, key, nk, stage_name, ties, days, weight);
            } else if s == "final" {
                let tie = &st.ties[0];
                let ru = tie.winner.as_ref().map(|w| if w == &tie.a { tie.b.clone() } else { tie.a.clone() });
                for c in [tie.winner.clone(), ru.clone()].into_iter().flatten() {
                    if let Some(team) = career.intl.teams.get_mut(&c) {
                        team.out_on = Some(career.date);
                    }
                }
                // The third-place match may still be to play.
                let third_left = career.intl.fixtures.iter().any(|f| f.edition == key && f.stage == "third" && f.result.is_none());
                if !third_left {
                    finish(world, career, key, tie.winner.clone(), ru);
                } else {
                    let e = career.intl.editions.iter_mut().find(|x| x.key == key).unwrap();
                    e.winner = tie.winner.clone();
                    e.runner_up = ru;
                }
            } else if s == "third" {
                for tie in &st.ties {
                    for c in [&tie.a, &tie.b] {
                        if let Some(team) = career.intl.teams.get_mut(c) {
                            team.out_on = Some(career.date);
                        }
                    }
                }
                let e = career.intl.edition(key).cloned().unwrap();
                if e.stage("final").is_some_and(|s| s.done) {
                    finish(world, career, key, e.winner.clone(), e.runner_up.clone());
                }
            }
        }
        _ => {}
    }
}

/// Teams knocked out in a group stage.
pub(super) fn mark_out(career: &mut Career, ed: &Edition, ties: &[Tie]) {
    let through: Vec<&String> = ties.iter().flat_map(|t| [&t.a, &t.b]).collect();
    let today = career.date;
    if let Some(st) = ed.stage("groups") {
        for g in &st.groups {
            for c in &g.teams {
                if !through.contains(&c) {
                    if let Some(t) = career.intl.teams.get_mut(c) {
                        t.out_on = Some(today);
                    }
                }
            }
        }
    }
}
