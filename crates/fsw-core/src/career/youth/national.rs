//! National youth teams: the U21 Euro (every two years, qualifying in the
//! international windows), the U19 and U17 Euros (every year: a qualifying
//! round, an elite round and eight-team finals), the U20 World Cup (every
//! two years) and the U17 World Cup (every year, 48 teams).
//!
//! Squads are each nation's best eligible players, picked for every match;
//! matches use the instant model. Players earn youth caps and goals.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::schedule::bracket;
use super::YResult;
use crate::career::intl::{data, play::nation_name, round_robin, setup::eligible, window};
use crate::career::Career;
use crate::date::Date;
use crate::matchsim::{self, EventKind, MatchConditions, MatchOutcome, TeamSheet, Weather};
use crate::model::{Id, Player, World};
use crate::rng::{hash_str, Rng};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct National {
    #[serde(default)]
    pub editions: Vec<Edition>,
    #[serde(default)]
    pub fixtures: Vec<NFixture>,
    #[serde(default)]
    pub next_id: u32,
    #[serde(default)]
    pub honours: Vec<NHonour>,
}

/// One edition of a youth tournament.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Edition {
    /// "u21euro-2027".
    pub key: String,
    /// "u21euro", "u19euro", "u17euro", "u20wc", "u17wc".
    pub comp: String,
    pub name: String,
    pub year: i32,
    /// Players born in this year or later may play.
    pub born_from: i32,
    /// "qual", "q1", "elite", "finals", "ko", "done".
    pub stage: String,
    #[serde(default)]
    pub groups: Vec<NGroup>,
    #[serde(default)]
    pub rounds: Vec<NRound>,
    #[serde(default)]
    pub hosts: Vec<String>,
    /// Teams in the finals.
    #[serde(default)]
    pub qualified: Vec<String>,
    /// How each finalist got there ("Group 3 winners", "host").
    #[serde(default)]
    pub routes: BTreeMap<String, String>,
    pub size: usize,
    #[serde(default)]
    pub finals_start: Option<Date>,
    #[serde(default)]
    pub winner: Option<String>,
    #[serde(default)]
    pub runner_up: Option<String>,
    /// Semi-finalists and the rest, in final order (for World Cup places).
    #[serde(default)]
    pub placing: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct NGroup {
    /// "qual", "q1", "elite" or "finals".
    pub stage: String,
    pub name: String,
    pub teams: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NRound {
    pub key: String,
    pub name: String,
    pub ties: Vec<(String, String)>,
    pub date: Date,
    #[serde(default)]
    pub winners: Vec<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NFixture {
    pub id: u32,
    pub edition: String,
    pub stage: String,
    #[serde(default)]
    pub group: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie: Option<u16>,
    pub date: Date,
    pub home: String,
    pub away: String,
    #[serde(default)]
    pub neutral: bool,
    #[serde(default)]
    pub knockout: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<YResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NHonour {
    pub year: i32,
    pub comp: String,
    pub name: String,
    pub winner: String,
    #[serde(default)]
    pub runner_up: Option<String>,
}

/// A group table row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NRow {
    pub code: String,
    pub played: u16,
    pub points: u16,
    pub gf: u16,
    pub ga: u16,
}

impl NRow {
    pub fn gd(&self) -> i32 {
        i32::from(self.gf) - i32::from(self.ga)
    }
}

/// Squad size taken to a match.
const SQUAD: usize = 23;
/// Eligible players a nation needs to enter.
const MIN_POOL: usize = 16;

/// Whether national youth teams play real tournaments in this career (the
/// academy's own youth international rolls then stop).
pub fn running(career: &Career) -> bool {
    !career.youth.national.editions.is_empty()
}

fn def(comp: &str) -> (&'static str, u8, i32, usize, bool) {
    // name, age, born-from offset, finals size, world tournament
    match comp {
        "u21euro" => ("U21 Euro", 21, 23, 16, false),
        "u19euro" => ("U19 Euro", 19, 19, 8, false),
        "u17euro" => ("U17 Euro", 17, 17, 8, false),
        "u20wc" => ("U20 World Cup", 20, 20, 24, true),
        _ => ("U17 World Cup", 17, 17, 48, true),
    }
}

pub fn daily(world: &mut World, career: &mut Career) {
    plan(world, career);
    play_today(world, career);
    for i in 0..career.youth.national.editions.len() {
        advance(world, career, i);
    }
}

fn exists(career: &Career, key: &str) -> bool {
    career.youth.national.editions.iter().any(|e| e.key == key)
}

/// Creates each tournament's next edition when its qualifying is due.
fn plan(world: &World, career: &mut Career) {
    let today = career.date;
    let y = today.year;
    for t in [y, y + 1, y + 2] {
        // U21 Euro: odd years; qualifying from the September two years
        // before, finals in June.
        if t % 2 == 1 && !exists(career, &format!("u21euro-{t}")) && today >= Date::new(t - 2, 8, 1) && today < Date::new(t, 6, 1) {
            create(world, career, "u21euro", t);
        }
        // U19 and U17 Euros: every year; qualifying round in the autumn.
        for comp in ["u19euro", "u17euro"] {
            let finals = if comp == "u19euro" { Date::new(t, 7, 1) } else { Date::new(t, 5, 15) };
            if !exists(career, &format!("{comp}-{t}")) && today >= Date::new(t - 1, 8, 1) && today < finals.add_days(-30) {
                create(world, career, comp, t);
            }
        }
        // U20 World Cup: odd years, September; U17 World Cup: every
        // November. Places are settled in the summer.
        if t % 2 == 1 && !exists(career, &format!("u20wc-{t}")) && today >= Date::new(t, 7, 25) && today < Date::new(t, 9, 1) {
            create(world, career, "u20wc", t);
        }
        if !exists(career, &format!("u17wc-{t}")) && today >= Date::new(t, 8, 1) && today < Date::new(t, 10, 15) {
            create(world, career, "u17wc", t);
        }
    }
}

/// Every nation's strength for an age group: the average of its best 14
/// eligible players, for nations with enough players.
fn strengths(world: &World, born_from: i32) -> BTreeMap<String, f32> {
    let mut by: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for p in world.players.iter().filter(|p| p.person.birth_date.year >= born_from) {
        let code = p.person.identity.international_nation.clone().unwrap_or_else(|| p.person.nationality.clone());
        if data::nation(&code).is_some() {
            by.entry(code).or_default().push(p.ability);
        }
    }
    by.into_iter()
        .filter(|(_, v)| v.len() >= MIN_POOL)
        .map(|(c, mut v)| {
            v.sort_unstable_by(|a, b| b.cmp(a));
            let top: Vec<u8> = v.into_iter().take(14).collect();
            (c, top.iter().map(|&a| f32::from(a)).sum::<f32>() / top.len() as f32)
        })
        .collect()
}

fn rng_for(career: &Career, label: &str) -> Rng {
    Rng::new(career.seed).fork(&format!("youth-intl-{label}"))
}

/// Teams in strength order, best first.
fn ranked(st: &BTreeMap<String, f32>, teams: &[String]) -> Vec<String> {
    let mut v: Vec<String> = teams.to_vec();
    v.sort_by(|a, b| st.get(b).unwrap_or(&0.0).total_cmp(st.get(a).unwrap_or(&0.0)).then(a.cmp(b)));
    v
}

/// Draws groups from pots: the strongest spread one per group.
fn draw(rng: &mut Rng, teams: &[String], st: &BTreeMap<String, f32>, groups: usize) -> Vec<Vec<String>> {
    let order = ranked(st, teams);
    let mut out: Vec<Vec<String>> = vec![Vec::new(); groups.max(1)];
    for pot in order.chunks(groups.max(1)) {
        let mut pot = pot.to_vec();
        rng.shuffle(&mut pot);
        // Fill the groups with fewest teams first.
        let mut idx: Vec<usize> = (0..out.len()).collect();
        idx.sort_by_key(|&g| out[g].len());
        for (t, g) in pot.into_iter().zip(idx) {
            out[g].push(t);
        }
    }
    out.retain(|g| g.len() >= 2);
    out
}

fn match_days(from: Date, until: Date) -> Vec<Date> {
    let mut days = Vec::new();
    for year in [from.year, from.year + 1, from.year + 2] {
        for m in [3u8, 6, 9, 10, 11] {
            for d in window(year, m) {
                if d >= from && d <= until && !days.contains(&d) {
                    days.push(d);
                }
            }
        }
    }
    days.sort();
    days
}

fn letter(i: usize) -> String {
    ((b'A' + (i % 26) as u8) as char).to_string()
}

/// Hosts announced for coming editions (UEFA and FIFA), best first.
fn known_host(comp: &str, year: i32) -> &'static [&'static str] {
    match (comp, year) {
        ("u21euro", 2027) => &["SRB", "ALB"],
        ("u20wc", 2027) => &["UZB", "AZE"],
        ("u17wc", 2025..=2029) => &["QAT"],
        _ => &[],
    }
}

/// Sets up a tournament edition: its hosts, and qualifying or the finals.
fn create(world: &World, career: &mut Career, comp: &str, t: i32) {
    let (name, _age, offset, size, world_cup) = def(comp);
    let born_from = t - offset;
    let key = format!("{comp}-{t}");
    let st = strengths(world, born_from);
    let mut rng = rng_for(career, &key);
    let europe: Vec<String> = st.keys().filter(|c| data::confed_of(c) == "Europe").cloned().collect();
    let pool: Vec<String> = if world_cup { st.keys().cloned().collect() } else { europe.clone() };
    if pool.len() < 4 {
        return;
    }
    let size = size.min(largest_fit(pool.len()));
    // Hosts already chosen in real life, when that nation is in the world;
    // otherwise one of the stronger football nations.
    let host = match known_host(comp, t).iter().find(|c| pool.iter().any(|p| p == *c)) {
        Some(c) => (*c).to_string(),
        None => {
            let strong: Vec<String> = ranked(&st, &pool).into_iter().take(pool.len().min(24)).collect();
            rng.pick(&strong).clone()
        }
    };
    let mut ed = Edition { key: key.clone(), comp: comp.into(), name: format!("{name} {t}"), year: t, born_from, stage: String::new(), size, hosts: vec![host.clone()], ..Default::default() };
    ed.routes.insert(host.clone(), "Hosts".into());
    let today = career.date;
    match comp {
        "u21euro" => {
            let days = match_days(today.add_days(1), Date::new(t - 1, 11, 30));
            let others: Vec<String> = europe.iter().filter(|c| **c != host).cloned().collect();
            let (gsize, double) = match days.len() {
                n if n >= 10 => (6, true),
                n if n >= 6 => (4, true),
                n if n >= 3 => (4, false),
                _ => (0, false),
            };
            if gsize == 0 {
                qualify_by_strength(&mut ed, &st, &others, size - 1);
                career.youth.national.editions.push(ed);
                let i = career.youth.national.editions.len() - 1;
                start_finals(career, i, &st);
                return;
            }
            let groups = draw(&mut rng, &others, &st, others.len().div_ceil(gsize));
            ed.stage = "qual".into();
            career.youth.national.editions.push(ed);
            let i = career.youth.national.editions.len() - 1;
            add_groups(career, i, "qual", "Group", groups, &days, double, false);
        }
        "u19euro" | "u17euro" => {
            let month = if comp == "u19euro" { 11 } else { 10 };
            let w = window(t - 1, month)[0];
            let others: Vec<String> = europe.iter().filter(|c| **c != host).cloned().collect();
            if today >= w || others.len() < 8 {
                qualify_by_strength(&mut ed, &st, &others, size - 1);
                career.youth.national.editions.push(ed);
                let i = career.youth.national.editions.len() - 1;
                start_finals(career, i, &st);
                return;
            }
            let groups = draw(&mut rng, &others, &st, others.len().div_ceil(4));
            ed.stage = "q1".into();
            career.youth.national.editions.push(ed);
            let i = career.youth.national.editions.len() - 1;
            add_groups(career, i, "q1", "Qualifying group", groups, &[w, w.add_days(3), w.add_days(6)], false, false);
        }
        _ => {
            // World Cups: places by confederation, from the continental
            // tournaments the game plays (the U19 and U17 Euros) and, for
            // the rest, the strongest youth sides of each region.
            let slots: &[(&str, usize)] = if comp == "u20wc" {
                &[("Europe", 5), ("South America", 4), ("North America", 4), ("Africa", 4), ("Asia", 4), ("Oceania", 2)]
            } else {
                &[("Europe", 11), ("South America", 7), ("North America", 8), ("Africa", 10), ("Asia", 8), ("Oceania", 3)]
            };
            let feeder = if comp == "u20wc" { format!("u19euro-{}", t - 1) } else { format!("u17euro-{t}") };
            let placed: Vec<String> = career.youth.national.editions.iter().find(|e| e.key == feeder && e.stage == "done").map(|e| e.placing.clone()).unwrap_or_default();
            let scale = size as f32 / if comp == "u20wc" { 24.0 } else { 48.0 };
            for &(confed, n) in slots {
                let n = ((n as f32 * scale).round() as usize).max(1);
                let mut from: Vec<String> = Vec::new();
                if confed == "Europe" {
                    from.extend(placed.iter().filter(|c| **c != host && st.contains_key(*c)).cloned());
                }
                let rest: Vec<String> = ranked(&st, &st.keys().filter(|c| data::confed_of(c) == confed && **c != host).cloned().collect::<Vec<_>>());
                // A little luck in who wins the continental championships.
                let mut rest: Vec<(f32, String)> = rest.into_iter().map(|c| (st[&c] + rng.normal(0.0, 2.5) as f32, c)).collect();
                rest.sort_by(|a, b| b.0.total_cmp(&a.0));
                for (_, c) in rest {
                    if !from.contains(&c) {
                        from.push(c);
                    }
                }
                let body = data::confed_body(confed);
                for c in from.into_iter().take(n) {
                    if !ed.qualified.contains(&c) && ed.qualified.len() + 1 < size {
                        ed.routes.insert(c.clone(), format!("{body} place"));
                        ed.qualified.push(c);
                    }
                }
            }
            // Short of a full field: the strongest of the rest.
            for c in ranked(&st, &st.keys().cloned().collect::<Vec<_>>()) {
                if ed.qualified.len() + 1 >= size {
                    break;
                }
                if c != host && !ed.qualified.contains(&c) {
                    ed.routes.insert(c.clone(), "Invited".into());
                    ed.qualified.push(c);
                }
            }
            ed.qualified.push(host);
            career.youth.national.editions.push(ed);
            let i = career.youth.national.editions.len() - 1;
            start_finals(career, i, &st);
        }
    }
}

/// The largest finals field the nations can fill (8, 16, 24 or 48).
fn largest_fit(n: usize) -> usize {
    [48usize, 24, 16, 8, 4].into_iter().find(|&s| s <= n).unwrap_or(4)
}

fn qualify_by_strength(ed: &mut Edition, st: &BTreeMap<String, f32>, teams: &[String], slots: usize) {
    for c in ranked(st, teams).into_iter().take(slots) {
        ed.routes.insert(c.clone(), "Qualified (ranking)".into());
        ed.qualified.push(c);
    }
    for h in ed.hosts.clone() {
        if !ed.qualified.contains(&h) {
            ed.qualified.push(h);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn add_groups(career: &mut Career, i: usize, stage: &str, label: &str, groups: Vec<Vec<String>>, days: &[Date], double: bool, finals: bool) {
    let key = career.youth.national.editions[i].key.clone();
    let hosts = career.youth.national.editions[i].hosts.clone();
    for (g, teams) in groups.iter().enumerate() {
        let gi = career.youth.national.editions[i].groups.len() as u8;
        let rounds = round_robin(teams, double);
        for (r, pairs) in rounds.iter().enumerate() {
            let Some(&date) = days.get(r.min(days.len().saturating_sub(1))) else { continue };
            for (h, a) in pairs {
                // At finals the hosts play at home; everyone else on neutral grounds.
                let (h, a) = if finals && hosts.contains(a) { (a.clone(), h.clone()) } else { (h.clone(), a.clone()) };
                let neutral = finals && !hosts.contains(&h);
                push_fixture(career, &key, stage, gi, None, date, h, a, neutral, false);
            }
        }
        let name = if finals || stage == "qual" { format!("{label} {}", letter(g)) } else { format!("{label} {}", g + 1) };
        career.youth.national.editions[i].groups.push(NGroup { stage: stage.into(), name, teams: teams.clone() });
    }
    career.youth.national.editions[i].stage = stage.into();
}

#[allow(clippy::too_many_arguments)]
fn push_fixture(career: &mut Career, edition: &str, stage: &str, group: u8, tie: Option<u16>, date: Date, home: String, away: String, neutral: bool, knockout: bool) {
    career.youth.national.next_id += 1;
    let id = career.youth.national.next_id;
    career.youth.national.fixtures.push(NFixture { id, edition: edition.into(), stage: stage.into(), group, tie, date, home, away, neutral, knockout, result: None });
}

/// A group's table.
pub fn table(career: &Career, edition: &str, gi: usize) -> Vec<NRow> {
    let Some(ed) = career.youth.national.editions.iter().find(|e| e.key == edition) else { return Vec::new() };
    let Some(g) = ed.groups.get(gi) else { return Vec::new() };
    let mut rows: BTreeMap<String, NRow> = g.teams.iter().map(|c| (c.clone(), NRow { code: c.clone(), ..Default::default() })).collect();
    for f in career.youth.national.fixtures.iter().filter(|f| f.edition == edition && f.tie.is_none() && usize::from(f.group) == gi) {
        let Some(r) = &f.result else { continue };
        for (c, gf, ga) in [(&f.home, r.home, r.away), (&f.away, r.away, r.home)] {
            let row = rows.entry(c.clone()).or_default();
            row.code = c.clone();
            row.played += 1;
            row.gf += u16::from(gf);
            row.ga += u16::from(ga);
            row.points += match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => 3,
                std::cmp::Ordering::Equal => 1,
                std::cmp::Ordering::Less => 0,
            };
        }
    }
    let mut out: Vec<NRow> = rows.into_values().collect();
    out.sort_by(|a, b| b.points.cmp(&a.points).then(b.gd().cmp(&a.gd())).then(b.gf.cmp(&a.gf)).then(a.code.cmp(&b.code)));
    out
}

/// The groups of the current stage, with their indexes.
fn stage_groups(ed: &Edition, stage: &str) -> Vec<usize> {
    (0..ed.groups.len()).filter(|&g| ed.groups[g].stage == stage).collect()
}

/// Teams in a stage's groups by place: all winners best first, then all
/// runners-up, and so on (points per game, goal difference, goals).
fn by_place(career: &Career, ed: &Edition, stage: &str) -> Vec<Vec<NRow>> {
    let groups = stage_groups(ed, stage);
    let tables: Vec<Vec<NRow>> = groups.iter().map(|&g| table(career, &ed.key, g)).collect();
    let most = tables.iter().map(|t| t.len()).max().unwrap_or(0);
    (0..most)
        .map(|place| {
            let mut v: Vec<NRow> = tables.iter().filter_map(|t| t.get(place).cloned()).collect();
            v.sort_by(|a, b| {
                let ppg = |r: &NRow| f32::from(r.points) / f32::from(r.played.max(1));
                ppg(b).total_cmp(&ppg(a)).then(b.gd().cmp(&a.gd())).then(b.gf.cmp(&a.gf))
            });
            v
        })
        .collect()
}

/// The finals: groups of four, then knockouts.
fn start_finals(career: &mut Career, i: usize, st: &BTreeMap<String, f32>) {
    let (key, comp, year) = {
        let e = &career.youth.national.editions[i];
        (e.key.clone(), e.comp.clone(), e.year)
    };
    let start = match comp.as_str() {
        "u21euro" => Date::new(year, 6, 11),
        "u19euro" => Date::new(year, 7, 1),
        "u17euro" => Date::new(year, 5, 19),
        "u20wc" => Date::new(year, 9, 20),
        _ => Date::new(year, 11, 5),
    };
    let teams = career.youth.national.editions[i].qualified.clone();
    let groups_n = (teams.len() / 4).max(1);
    let mut rng = rng_for(career, &format!("{key}-finals"));
    let groups = draw(&mut rng, &teams, st, groups_n);
    career.youth.national.editions[i].finals_start = Some(start);
    add_groups(career, i, "finals", "Group", groups, &[start, start.add_days(4), start.add_days(8)], false, true);
}

/// Moves an edition on once its stage is over.
fn advance(world: &World, career: &mut Career, i: usize) {
    let ed = career.youth.national.editions[i].clone();
    if ed.stage == "done" || ed.stage.is_empty() {
        return;
    }
    let pending = career.youth.national.fixtures.iter().any(|f| f.edition == ed.key && f.result.is_none());
    let any = career.youth.national.fixtures.iter().any(|f| f.edition == ed.key);
    if pending || !any {
        return;
    }
    let st = strengths(world, ed.born_from);
    match ed.stage.as_str() {
        "qual" => {
            // Group winners, then the best runners-up, fill the finals.
            let places = by_place(career, &ed, "qual");
            let slots = ed.size.saturating_sub(ed.hosts.len());
            let e = &mut career.youth.national.editions[i];
            for (p, rows) in places.iter().enumerate() {
                for r in rows {
                    if e.qualified.len() < slots && !e.qualified.contains(&r.code) {
                        e.routes.insert(r.code.clone(), if p == 0 { "Group winners".into() } else { "Best runners-up".into() });
                        e.qualified.push(r.code.clone());
                    }
                }
            }
            for h in e.hosts.clone() {
                e.qualified.push(h);
            }
            start_finals(career, i, &st);
        }
        "q1" => {
            // The top two of each group and the best thirds go through to
            // the elite round, in groups of four.
            let places = by_place(career, &ed, "q1");
            let mut through: Vec<String> = places.iter().take(2).flatten().map(|r| r.code.clone()).collect();
            let thirds: Vec<String> = places.get(2).map(|v| v.iter().map(|r| r.code.clone()).collect()).unwrap_or_default();
            for c in thirds {
                if through.len() % 4 == 0 && through.len() >= 28 {
                    break;
                }
                through.push(c);
            }
            let groups_n = (through.len() / 4).max(1);
            through.truncate(groups_n * 4);
            let mut rng = rng_for(career, &format!("{}-elite", ed.key));
            let groups = draw(&mut rng, &through, &st, groups_n);
            let w = window(ed.year, 3)[0];
            add_groups(career, i, "elite", "Elite round group", groups, &[w, w.add_days(3), w.add_days(6)], false, false);
        }
        "elite" => {
            let places = by_place(career, &ed, "elite");
            let slots = ed.size.saturating_sub(ed.hosts.len());
            let e = &mut career.youth.national.editions[i];
            for (p, rows) in places.iter().enumerate() {
                for r in rows {
                    if e.qualified.len() < slots && !e.qualified.contains(&r.code) {
                        e.routes.insert(r.code.clone(), if p == 0 { "Elite round winners".into() } else { "Best elite round runners-up".into() });
                        e.qualified.push(r.code.clone());
                    }
                }
            }
            for h in e.hosts.clone() {
                e.qualified.push(h);
            }
            start_finals(career, i, &st);
        }
        "finals" => {
            // The top two of each group, then the best thirds, fill a
            // bracket (R32 at 48, R16 at 24, QF at 16, SF at 8).
            let places = by_place(career, &ed, "finals");
            let groups_n = stage_groups(&ed, "finals").len();
            let target = match groups_n {
                12 => 32,
                6 => 16,
                4 => 8,
                2 => 4,
                1 => 2,
                n => (n * 2).next_power_of_two().min(32),
            };
            let mut seeds: Vec<String> = Vec::new();
            for rows in &places {
                for r in rows {
                    if seeds.len() < target {
                        seeds.push(r.code.clone());
                    }
                }
            }
            let mut size = 1;
            while size * 2 <= seeds.len() {
                size *= 2;
            }
            if size < 2 {
                return;
            }
            let order = bracket(size);
            let ties: Vec<(String, String)> = order.chunks(2).map(|p| (seeds[p[0] - 1].clone(), seeds[p[1] - 1].clone())).collect();
            let last = career.youth.national.fixtures.iter().filter(|f| f.edition == ed.key).map(|f| f.date).max().unwrap_or(career.date);
            ko_round(career, i, ties, last.add_days(4));
        }
        "ko" => {
            let Some(r) = ed.rounds.last() else { return };
            let winners: Vec<Option<String>> = (0..r.ties.len()).map(|k| ko_winner(career, &ed.key, &r.key, k as u16)).collect();
            career.youth.national.editions[i].rounds.last_mut().unwrap().winners = winners.clone();
            let through: Vec<String> = winners.into_iter().flatten().collect();
            if r.ties.len() == 1 {
                let w = through.first().cloned();
                let ru = w.as_ref().map(|w| if *w == r.ties[0].0 { r.ties[0].1.clone() } else { r.ties[0].0.clone() });
                finish(world, career, i, w, ru);
                return;
            }
            let ties: Vec<(String, String)> = through.chunks(2).filter(|p| p.len() == 2).map(|p| (p[0].clone(), p[1].clone())).collect();
            ko_round(career, i, ties, r.date.add_days(4));
        }
        _ => {}
    }
}

fn ko_round(career: &mut Career, i: usize, ties: Vec<(String, String)>, date: Date) {
    let key = career.youth.national.editions[i].key.clone();
    let hosts = career.youth.national.editions[i].hosts.clone();
    let (rkey, name) = super::schedule::round_key(ties.len() * 2);
    for (k, (h, a)) in ties.iter().enumerate() {
        let (h, a) = if hosts.contains(a) { (a.clone(), h.clone()) } else { (h.clone(), a.clone()) };
        let neutral = !hosts.contains(&h);
        push_fixture(career, &key, rkey, 0, Some(k as u16), date, h, a, neutral, true);
    }
    let e = &mut career.youth.national.editions[i];
    e.stage = "ko".into();
    e.rounds.push(NRound { key: rkey.into(), name: name.into(), winners: vec![None; ties.len()], ties, date });
}

fn ko_winner(career: &Career, edition: &str, stage: &str, tie: u16) -> Option<String> {
    let f = career.youth.national.fixtures.iter().find(|f| f.edition == edition && f.stage == stage && f.tie == Some(tie))?;
    let r = f.result.as_ref()?;
    Some(if r.home > r.away || (r.home == r.away && r.penalties.is_some_and(|(h, a)| h > a)) { f.home.clone() } else { f.away.clone() })
}

/// The final whistle of an edition: champions, placings and the news.
fn finish(world: &World, career: &mut Career, i: usize, winner: Option<String>, runner_up: Option<String>) {
    let ed = career.youth.national.editions[i].clone();
    // Final order: champions, runners-up, then by the round each went out.
    let mut placing: Vec<String> = Vec::new();
    placing.extend(winner.iter().cloned());
    placing.extend(runner_up.iter().cloned());
    for r in ed.rounds.iter().rev() {
        for (k, (h, a)) in r.ties.iter().enumerate() {
            let w = r.winners.get(k).cloned().flatten();
            for c in [h, a] {
                if Some(c) != w.as_ref() && !placing.contains(c) {
                    placing.push(c.clone());
                }
            }
        }
    }
    let e = &mut career.youth.national.editions[i];
    e.stage = "done".into();
    e.winner = winner.clone();
    e.runner_up = runner_up.clone();
    e.placing = placing;
    let Some(w) = winner else { return };
    career.youth.national.honours.push(NHonour { year: ed.year, comp: ed.comp.clone(), name: ed.name.clone(), winner: w.clone(), runner_up: runner_up.clone() });
    if !career.seat.at_club() {
        return;
    }
    // Our players who played in the final.
    let club = career.club_id;
    let ours: Vec<String> = career
        .youth
        .national
        .fixtures
        .iter()
        .filter(|f| f.edition == ed.key && f.stage == "final")
        .flat_map(|f| f.result.iter().flat_map(|r| r.goals.iter().map(|g| g.1)))
        .filter(|id| world.player(*id).is_some_and(|p| p.club_id == Some(club)))
        .filter_map(|id| world.player(id).map(|p| p.person.full_name()))
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect();
    let wname = nation_name(world, &w);
    let mut body = format!("{wname} won the {}", ed.name);
    if let Some(ru) = &runner_up {
        body.push_str(&format!(", beating {} in the final", nation_name(world, ru)));
    }
    body.push('.');
    if !ours.is_empty() {
        body.push_str(&format!(" Our scorers in the final: {}.", ours.join(", ")));
    }
    career.message("Head of youth", &format!("{} champions: {wname}", ed.name), body);
}

/// The players a nation picks today: its best eligible players who are
/// fit and not away with the senior side.
fn pick(world: &World, career: &Career, code: &str, born_from: i32, date: Date) -> Vec<Id> {
    let mut v: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| p.person.birth_date.year >= born_from && eligible(p, code))
        .filter(|p| career.players.get(&p.id).is_none_or(|s| s.injury_days == 0))
        .filter(|p| career.intl.away.get(&p.id).is_none_or(|(from, until, n)| n.contains(' ') || !(*from <= date && date <= *until)))
        .collect();
    v.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    v.into_iter().take(SQUAD).map(|p| p.id).collect()
}

fn age_label(comp: &str) -> &'static str {
    match comp {
        "u21euro" => "U21",
        "u19euro" => "U19",
        "u20wc" => "U20",
        _ => "U17",
    }
}

fn play_today(world: &mut World, career: &mut Career) {
    let today = career.date;
    let todays: Vec<usize> = (0..career.youth.national.fixtures.len()).filter(|&i| career.youth.national.fixtures[i].date == today && career.youth.national.fixtures[i].result.is_none()).collect();
    if todays.is_empty() {
        return;
    }
    let (w, c) = (&*world, &*career);
    let played: Vec<(usize, TeamSheet, TeamSheet, MatchOutcome)> = crate::par::map(&todays, 2, |&i| {
        let f = &c.youth.national.fixtures[i];
        let ed = c.youth.national.editions.iter().find(|e| e.key == f.edition);
        let (born_from, comp) = ed.map(|e| (e.born_from, e.comp.clone())).unwrap_or((today.year - 21, String::new()));
        let label = age_label(&comp);
        let side = |code: &str| {
            let squad = pick(w, c, code, born_from, today);
            let (p, s) = data::colours(code);
            let name = format!("{} {label}", nation_name(w, code));
            crate::career::sheets::national_sheet(w, c, &name, code, &squad, None, (&p, &s), &[])
        };
        let home = side(&f.home);
        let away = side(&f.away);
        let cond = MatchConditions {
            pitch_length: 105.0,
            pitch_width: 68.0,
            weather: if (6..=9).contains(&f.date.month) { Weather::Clear } else { Weather::Overcast },
            home_advantage: !f.neutral,
            referee_strictness: 50,
            referee: Default::default(),
            pitch: 80,
            temperature: if (6..=9).contains(&f.date.month) { 24 } else { 10 },
            knockout: f.knockout,
            seed: hash_str(&format!("youth-intl-{}-{}", f.id, f.edition)),
            aggregate: [0, 0],
        };
        let outcome = matchsim::quick::simulate(&home, &away, &cond);
        (i, home, away, outcome)
    });
    for (i, home, away, outcome) in played {
        apply(world, career, i, &home, &away, &outcome);
    }
}

fn apply(world: &mut World, career: &mut Career, i: usize, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome) {
    let f = career.youth.national.fixtures[i].clone();
    let goals: Vec<(u8, Id, u16)> = outcome
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Goal { scorer, .. } => Some((e.team.min(1), *scorer, e.minute)),
            _ => None,
        })
        .collect();
    career.youth.national.fixtures[i].result =
        Some(YResult { home: outcome.home_goals, away: outcome.away_goals, penalties: outcome.penalties, extra_time: outcome.extra_time, goals });
    let label = career.youth.national.editions.iter().find(|e| e.key == f.edition).map(|e| age_label(&e.comp)).unwrap_or("U21");
    let today = career.date;
    for line in &outcome.players {
        let code = if line.team == 0 { &f.home } else { &f.away };
        if line.minutes > 0 {
            if let Some(p) = world.players.iter_mut().find(|p| p.id == line.id) {
                p.record.youth_caps = p.record.youth_caps.saturating_add(1);
                p.record.youth_goals = p.record.youth_goals.saturating_add(u16::from(line.goals));
            }
            *career.extra.develop.youth_caps.entry(line.id).or_default() += 1;
        }
        let s = career.players.entry(line.id).or_default();
        if line.minutes > 0 {
            s.condition = s.condition.min(line.condition_after.clamp(0.45, 1.0));
        }
        if let Some(days) = line.injury_days {
            s.injury_days = s.injury_days.max(days);
        }
        // Away with the youth side around the match.
        let entry = career.intl.away.entry(line.id).or_insert((today, today, format!("{code} {label}")));
        if entry.2.contains(' ') {
            *entry = (entry.0.min(today.add_days(-1)).max(today.add_days(-3)), today.add_days(2), format!("{code} {label}"));
        }
    }
    let _ = (home, away);
}
