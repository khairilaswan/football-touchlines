//! The other continents' championships: Asia, Africa, the Americas, North
//! America and Oceania each have their crown, as Europe has the Euro
//! Crown. Real formats, dates and hosts where they have been named; what
//! has not been decided yet follows the same pattern.
//!
//! * Asia Crown: every four years, December and January, 24 nations.
//! * Africa Crown: 2027 and 2028, then every odd year from 2031, in June
//!   and July: 24 nations in 2027 and 28 after that, with qualifying.
//! * Americas Crown: every fourth June, the ten South American nations and
//!   six from the last North America Crown.
//! * North America Crown: every odd summer, 16 nations, the last places
//!   through ties two or three months before.
//! * Oceania Crown: every fourth June, its six nations.

use super::comps::{
    add_fixture, add_round, by_place, draw_finals, draw_uneven, group_table, home_venue, host_grounds, letter, mark, mark_out, of_confed, opening_day, days_of, rng_for,
    schedule_groups, seat_bracket, share_grounds, window_days,
};
use super::data::confed_of;
use super::{round_robin, window, Edition, Group, Intl, Row, Stage, Tie};
use crate::career::Career;
use crate::date::Date;
use crate::model::World;

/// The other continents' championships.
pub const CROWNS: [&str; 5] = ["asia_crown", "africa_crown", "americas_crown", "north_crown", "oceania_crown"];

pub fn is_crown(comp: &str) -> bool {
    CROWNS.contains(&comp)
}

/// Whether an edition is a finals tournament: a crown or the Globe Cup,
/// not its qualifying, its play-offs or the Euro Nations Series.
pub fn is_finals(edition: &str) -> bool {
    let comp = super::comps::comp_of(edition);
    comp == "euro_crown" || comp == "globe_cup" || is_crown(comp)
}

/// The confederation a national competition belongs to ("" for the world's).
pub fn region_of(comp: &str) -> &'static str {
    match comp.trim_end_matches("_q") {
        "euro_crown" | "ens" => "Europe",
        "asia_crown" => "Asia",
        "africa_crown" => "Africa",
        "americas_crown" => "South America",
        "north_crown" => "North America",
        "oceania_crown" => "Oceania",
        _ => "",
    }
}

/// Short code and name of where a national competition belongs, for lists.
pub fn region_label(comp: &str) -> (&'static str, &'static str) {
    match region_of(comp) {
        "Europe" => ("EUR", "Europe"),
        "" => ("INT", "World"),
        r => ("", r),
    }
}

/// Whether a crown is played in a year.
pub fn held(comp: &str, y: i32) -> bool {
    match comp {
        "asia_crown" => y.rem_euclid(4) == 3,
        // Every two years to 2028, then 2031 and every two years again.
        "africa_crown" => y == 2028 || (y % 2 != 0 && y != 2029),
        "americas_crown" | "oceania_crown" => y % 4 == 0,
        "north_crown" => y % 2 != 0,
        _ => false,
    }
}

/// Teams at the finals.
pub fn size(comp: &str, y: i32) -> usize {
    match comp {
        "africa_crown" if y >= 2028 => 28,
        "asia_crown" | "africa_crown" => 24,
        "oceania_crown" => 6,
        _ => 16,
    }
}

/// Places at the finals for a confederation's own nations, for judging
/// who should have been there. None where everybody plays, or where the
/// field was settled before the career began.
pub fn places(comp: &str, y: i32, confed: &str) -> usize {
    match (comp, confed) {
        ("asia_crown", "Asia") if y != 2027 => 24,
        ("africa_crown", "Africa") => size(comp, y),
        ("north_crown", "North America") => 14,
        _ => 0,
    }
}

/// The opening day. In a Club World Cup summer the June tournaments wait
/// until it is over.
pub fn opens(comp: &str, y: i32) -> Date {
    let late = y.rem_euclid(4) == 1;
    let june = window(y, 6)[1].add_days(4);
    let day = match comp {
        "asia_crown" => return Date::new(y, 12, 23),
        "africa_crown" if late => Date::new(y, 7, 3).next_weekday(5),
        "north_crown" if late => Date::new(y, 7, 1).next_weekday(3),
        "africa_crown" => Date::new(y, 6, 17).next_weekday(5),
        "north_crown" => Date::new(y, 6, 16).next_weekday(3),
        "americas_crown" => Date::new(y, 6, 8).next_weekday(4),
        _ => Date::new(y, 6, 14).next_weekday(5),
    };
    day.max(june)
}

/// Day offsets from the opening day for each knockout round.
pub fn days(comp: &str, stage: &str) -> Vec<i64> {
    match (comp, stage) {
        ("asia_crown" | "africa_crown", "r16") => vec![15, 15, 16, 16, 17, 17, 18, 18],
        ("asia_crown" | "africa_crown", "qf") => vec![21, 21, 22, 22],
        ("asia_crown", "sf") => vec![25, 26],
        ("asia_crown", "final") => vec![29],
        ("africa_crown", "sf") => vec![25, 25],
        ("africa_crown", "third") => vec![27],
        ("africa_crown", "final") => vec![28],
        ("americas_crown", "qf") => vec![20, 20, 21, 21],
        ("americas_crown", "sf") => vec![25, 26],
        ("americas_crown", "third") => vec![29],
        ("americas_crown", "final") => vec![30],
        ("north_crown", "qf") => vec![16, 16, 17, 17],
        ("north_crown", "sf") => vec![20, 21],
        ("north_crown", "final") => vec![24],
        ("oceania_crown", "sf") => vec![11, 11],
        ("oceania_crown", "final") => vec![14],
        _ => Vec::new(),
    }
}

pub fn has_third_place(comp: &str) -> bool {
    matches!(comp, "africa_crown" | "americas_crown")
}

/// A group match's day, counted from the opening day.
fn group_day(comp: &str, group: usize, round: usize) -> i64 {
    let (g, r) = (group as i64, round as i64);
    match comp {
        "asia_crown" | "africa_crown" => r * 5 + g / 2,
        "americas_crown" => r * 6 + g,
        "north_crown" => r * 4 + g,
        _ => r * 3 + g,
    }
}

/// The grounds named for the real 2027 Asian finals, the final's first.
pub const GROUNDS_ASIA_2027: [(&str, u32, &str); 8] = [
    ("King Fahd Sports City Stadium, Riyadh", 70_000, "KSA"),
    ("King Abdullah Sports City Stadium, Jeddah", 60_000, "KSA"),
    ("Aramco Stadium, Khobar", 45_000, "KSA"),
    ("Kingdom Arena, Riyadh", 30_000, "KSA"),
    ("Prince Abdullah Al-Faisal Stadium, Jeddah", 27_000, "KSA"),
    ("King Saud University Stadium, Riyadh", 25_000, "KSA"),
    ("Imam University Stadium, Riyadh", 21_000, "KSA"),
    ("Al-Shabab Club Stadium, Riyadh", 14_000, "KSA"),
];

/// The grounds the three hosts of the 2027 African finals have put up. The
/// final's has not been named: the biggest gets it.
pub const GROUNDS_AFRICA_2027: [(&str, u32, &str); 6] = [
    ("Mandela National Stadium, Kampala", 64_125, "UGA"),
    ("Talanta Stadium, Nairobi", 60_000, "KEN"),
    ("Benjamin Mkapa Stadium, Dar es Salaam", 60_000, "TAN"),
    ("Samia Suluhu Hassan Stadium, Arusha", 30_000, "TAN"),
    ("Hoima City Stadium, Hoima", 20_000, "UGA"),
    ("Amaan Stadium, Zanzibar", 15_000, "TAN"),
];

/// The real groups of the 2027 Asian finals.
const ASIA_2027: [[&str; 4]; 6] = [
    ["KSA", "KUW", "OMA", "PLE"],
    ["UZB", "BHR", "PRK", "JOR"],
    ["IRN", "SYR", "KGZ", "CHN"],
    ["AUS", "TJK", "IRQ", "SIN"],
    ["KOR", "UAE", "VIE", "YEM"],
    ["JPN", "QAT", "THA", "IDN"],
];

/// The real qualifying groups for the 2027 African finals.
const AFRICA_Q_2027: [[&str; 4]; 12] = [
    ["MAR", "GAB", "NIG", "LES"],
    ["EGY", "ANG", "MWI", "SSD"],
    ["CIV", "GHA", "GAM", "SOM"],
    ["RSA", "GUI", "KEN", "ERI"],
    ["COD", "EQG", "SLE", "ZIM"],
    ["BFA", "BEN", "MTN", "CTA"],
    ["CMR", "COM", "NAM", "CGO"],
    ["TUN", "UGA", "LBY", "BOT"],
    ["ALG", "ZAM", "TOG", "BDI"],
    ["SEN", "MOZ", "SDN", "ETH"],
    ["MLI", "CPV", "RWA", "LBR"],
    ["NGA", "MAD", "TAN", "GNB"],
];

/// The eight already through to the 2027 North American finals.
const NORTH_DIRECT_2027: [&str; 8] = ["MEX", "USA", "CAN", "PAN", "CUB", "GUY", "LCA", "VIN"];

/// Invited to the 2027 North American finals.
const NORTH_GUEST_2027: &str = "KSA";

fn named<const N: usize>(intl: &Intl, groups: &[[&str; 4]; N]) -> Option<Vec<Vec<String>>> {
    groups.iter().flatten().all(|c| intl.teams.contains_key(*c)).then(|| groups.iter().map(|g| g.iter().map(|c| c.to_string()).collect()).collect())
}

/// The hosts: the real ones where they have been named, else by bids (the
/// bigger football nations, taking turns).
fn choose_hosts(world: &World, career: &Career, comp: &str, y: i32) -> Vec<String> {
    let real: &[&str] = match (comp, y) {
        ("asia_crown", 2027) => &["KSA"],
        ("africa_crown", 2027) => &["KEN", "TAN", "UGA"],
        ("americas_crown", 2028) => &["USA"],
        ("north_crown", 2027) => &["USA", "CAN"],
        ("north_crown", _) => &["USA"],
        _ => &[],
    };
    if !real.is_empty() && real.iter().all(|c| career.intl.teams.contains_key(*c)) {
        return real.iter().map(|c| c.to_string()).collect();
    }
    let confed = region_of(comp);
    let recent: Vec<&String> = career.intl.editions.iter().filter(|e| e.comp == comp).flat_map(|e| &e.hosts).collect();
    let mut bids: Vec<(String, f64)> = world
        .nations
        .iter()
        .filter(|n| confed_of(&n.code) == confed && career.intl.teams.contains_key(&n.code) && !recent.contains(&&n.code))
        .map(|n| (n.code.clone(), f64::from(n.record.reputation) + f64::from(n.record.economy) * 0.5))
        .collect();
    bids.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    bids.truncate(6);
    if bids.is_empty() {
        return Vec::new();
    }
    let weights: Vec<f64> = bids.iter().map(|b| b.1.max(1.0)).collect();
    let i = rng_for(career, &format!("hosts-{comp}-{y}")).weighted_index(&weights);
    vec![bids.swap_remove(i).0]
}

/// Match days of the African qualifiers: September, November and March, or
/// the autumn alone when Globe Cup qualifying takes the March.
fn africa_dates(y: i32) -> Vec<Date> {
    let spring = if y.rem_euclid(4) == 1 { (y - 1, 10) } else { (y, 3) };
    let mut d = window_days(&[(y - 1, 9), (y - 1, 11), spring]);
    d.sort();
    d
}

/// The two legs of the North American ties: March, or the November before
/// when Globe Cup qualifying takes the March.
fn north_dates(y: i32) -> [Date; 2] {
    if y.rem_euclid(4) == 1 {
        window(y - 1, 11)
    } else {
        window(y, 3)
    }
}

/// Scheduled steps by date: hosts, qualifying and draws.
pub fn plan(world: &World, career: &mut Career) {
    let today = career.date;
    for y in today.year..=today.year + 1 {
        for comp in CROWNS {
            if !held(comp, y) || today >= opens(comp, y).add_days(-20) {
                continue;
            }
            let draw = match comp {
                // Its groups were drawn before the game begins.
                "asia_crown" if y == 2027 => Date::new(2026, 5, 9),
                "americas_crown" => Date::new(y - 1, 12, 1),
                _ => Date::new(y, 4, 1),
            };
            // On the calendar from the summer before: never two editions of
            // one championship under way at once.
            if today < draw && today < opens(comp, y).add_days(-330) {
                continue;
            }
            let key = format!("{comp}-{y}");
            if career.intl.edition(&key).is_none() {
                let hosts = choose_hosts(world, career, comp, y);
                let name = format!("{} {y}", super::comps::display_name(world, comp));
                career.intl.editions.push(Edition { key: key.clone(), comp: comp.into(), name, year: y, hosts, ..Default::default() });
            }
            match comp {
                "africa_crown" => {
                    let first = africa_dates(y)[0];
                    if today >= Date::new(y - 1, 6, 20) && today < first.add_days(-12) && mark(career, &format!("q-{key}")) {
                        create_africa_qualifying(world, career, y);
                    }
                }
                "north_crown" => {
                    let first = north_dates(y)[0];
                    if today >= first.add_days(-100) && today < first.add_days(-12) && mark(career, &format!("q-{key}")) {
                        create_north_ties(world, career, y);
                    }
                }
                _ => {}
            }
            let qualified = career.intl.edition(&format!("{comp}_q-{y}")).is_none_or(|e| e.done);
            if today >= draw && qualified && mark(career, &format!("t-{key}")) {
                create_finals(world, career, comp, y);
            }
        }
    }
}

// ------------------------------------------------------------ qualifying

fn create_africa_qualifying(world: &World, career: &mut Career, y: i32) {
    let hosts = career.intl.edition(&format!("africa_crown-{y}")).map(|e| e.hosts.clone()).unwrap_or_default();
    let teams = of_confed(&career.intl, "Africa");
    if teams.len() <= size("africa_crown", y) {
        return;
    }
    let key = format!("africa_crown_q-{y}");
    let real = if y == 2027 { named(&career.intl, &AFRICA_Q_2027) } else { None };
    let drawn = real.unwrap_or_else(|| {
        let n = teams.len().div_ceil(4);
        let base = teams.len() / n;
        let sizes: Vec<usize> = (0..n).map(|g| base + usize::from(g < teams.len() % n)).collect();
        // Hosts are kept apart: each takes one of its group's two places.
        let apart = |g: &[String], t: &str| !(hosts.iter().any(|h| h == t) && g.iter().any(|x| hosts.contains(x)));
        draw_uneven(&mut rng_for(career, &key), &teams, &sizes, &apart)
    });
    let groups: Vec<Group> = drawn.into_iter().enumerate().map(|(i, teams)| Group { name: format!("Group {}", letter(i)), teams }).collect();
    let name = format!("{} {y}", super::comps::display_name(world, "africa_crown_q"));
    let dates: Vec<Date> = africa_dates(y).into_iter().filter(|d| *d > career.date).collect();
    career.intl.editions.push(Edition { key: key.clone(), comp: "africa_crown_q".into(), name, year: y, ..Default::default() });
    schedule_groups(world, &mut career.intl, &key, "groups", "", &groups, 0, &dates, &|_| None, 25);
    let stage = Stage { key: "groups".into(), name: "Groups".into(), groups, ..Default::default() };
    career.intl.editions.iter_mut().find(|e| e.key == key).unwrap().stages.push(stage);
}

/// After the African groups: the hosts and the first two of every group (a
/// host counts as one of its group's two), then the best of the rest.
fn africa_qualified(career: &mut Career, key: &str) {
    let Some(ed) = career.intl.edition(key).cloned() else { return };
    let hosts = career.intl.edition(&format!("africa_crown-{}", ed.year)).map(|e| e.hosts.clone()).unwrap_or_default();
    let Some(st) = ed.stage("groups") else { return };
    let mut through = hosts.clone();
    for gi in 0..st.groups.len() {
        let table = group_table(&career.intl, &ed, "groups", gi);
        let held = table.iter().filter(|r| hosts.contains(&r.code)).count();
        through.extend(table.into_iter().map(|r| r.code).filter(|c| !hosts.contains(c)).take(2usize.saturating_sub(held)));
    }
    let size = size("africa_crown", ed.year);
    for (_, r) in by_place(&career.intl, &ed) {
        if through.len() < size && !through.contains(&r.code) {
            through.push(r.code);
        }
    }
    let e = career.intl.editions.iter_mut().find(|e| e.key == key).unwrap();
    e.qualified = through;
    e.done = true;
}

/// Nations through to the North American finals without a tie: the real
/// ones in 2027, then the hosts and the best by ranking.
fn north_direct(career: &Career, y: i32) -> Vec<String> {
    let teams = of_confed(&career.intl, "North America");
    if y == 2027 && NORTH_DIRECT_2027.iter().all(|c| teams.iter().any(|t| t == c)) {
        return NORTH_DIRECT_2027.iter().map(|c| c.to_string()).collect();
    }
    let mut out = career.intl.edition(&format!("north_crown-{y}")).map(|e| e.hosts.clone()).unwrap_or_default();
    for c in teams {
        if out.len() < 10 && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

fn north_guest(career: &Career, y: i32) -> Option<String> {
    (y == 2027 && career.intl.teams.contains_key(NORTH_GUEST_2027)).then(|| NORTH_GUEST_2027.to_string())
}

fn create_north_ties(world: &World, career: &mut Career, y: i32) {
    let direct = north_direct(career, y);
    let places = size("north_crown", y) - direct.len() - usize::from(north_guest(career, y).is_some());
    let pool: Vec<String> = of_confed(&career.intl, "North America").into_iter().filter(|c| !direct.contains(c)).take(places * 2).collect();
    if pool.len() < places * 2 {
        return;
    }
    let key = format!("north_crown_q-{y}");
    // The better half drawn against the rest, at home second.
    let (seeds, mut rest) = (pool[..places].to_vec(), pool[places..].to_vec());
    rng_for(career, &key).shuffle(&mut rest);
    let ties: Vec<Tie> = seeds.into_iter().zip(rest).enumerate().map(|(i, (a, b))| Tie { label: format!("Tie {}", i + 1), a, b, legs: 2, ..Default::default() }).collect();
    let name = format!("{} {y}", super::comps::display_name(world, "north_crown_q"));
    career.intl.editions.push(Edition { key: key.clone(), comp: "north_crown_q".into(), name, year: y, qualified: direct, ..Default::default() });
    two_legged(world, career, &key, "po-final", "Qualifying ties", ties, north_dates(y));
}

/// Adds a round of two-legged ties, `a` at home in the second leg.
pub fn two_legged(world: &World, career: &mut Career, key: &str, stage: &str, name: &str, ties: Vec<Tie>, dates: [Date; 2]) {
    for (ti, t) in ties.iter().enumerate() {
        let (first, second) = (home_venue(world, &t.b), home_venue(world, &t.a));
        let (intl, n) = (&mut career.intl, Some(ti as u16));
        add_fixture(intl, key, stage, format!("{}, 1st leg", t.label), None, n, dates[0], &t.b, &t.a, false, first, false, 1, 25);
        add_fixture(intl, key, stage, format!("{}, 2nd leg", t.label), None, n, dates[1], &t.a, &t.b, false, second, true, 2, 25);
    }
    let stage = Stage { key: stage.into(), name: name.into(), ties, ..Default::default() };
    career.intl.editions.iter_mut().find(|e| e.key == key).unwrap().stages.push(stage);
}

/// After a qualifying stage.
pub fn qualifying_done(career: &mut Career, key: &str, ties: &[Tie]) {
    if key.starts_with("africa_crown_q") {
        africa_qualified(career, key);
        return;
    }
    let e = career.intl.editions.iter_mut().find(|e| e.key == key).unwrap();
    e.qualified.extend(ties.iter().filter_map(|t| t.winner.clone()));
    e.done = true;
}

// ------------------------------------------------------------ the finals

/// A finished tournament's teams in order: winner, beaten finalist, then
/// by the round they went out in and their group record.
fn finish_order(intl: &Intl, ed: &Edition) -> Vec<String> {
    let mut out: Vec<String> = ed.winner.iter().chain(ed.runner_up.iter()).cloned().collect();
    let record: Vec<String> = by_place(intl, ed).into_iter().map(|x| x.1.code).collect();
    for stage in ed.stages.iter().rev().filter(|s| !s.ties.is_empty()) {
        for c in &record {
            if !out.contains(c) && stage.ties.iter().any(|t| &t.a == c || &t.b == c) {
                out.push(c.clone());
            }
        }
    }
    for c in record {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Everyone at a crown's finals, topped up by ranking where its qualifying
/// was not played in this career.
pub fn field(intl: &Intl, comp: &str, y: i32) -> Vec<String> {
    let hosts = intl.edition(&format!("{comp}-{y}")).map(|e| e.hosts.clone()).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    let mut add = |c: String| {
        if !out.contains(&c) {
            out.push(c);
        }
    };
    let qualified = || intl.edition(&format!("{comp}_q-{y}")).map(|e| e.qualified.clone()).unwrap_or_default();
    match comp {
        "asia_crown" => {
            hosts.into_iter().for_each(&mut add);
            // Globe Cup qualifying two years before decides the field: its
            // own hosts first, then the nations in the order they placed.
            super::comps::auto_hosts(intl, y - 1).into_iter().filter(|c| confed_of(c) == "Asia").for_each(&mut add);
            if let Some(q) = intl.edition(&format!("globe_q_asi-{}", y - 1)) {
                by_place(intl, q).into_iter().for_each(|x| add(x.1.code));
            }
            of_confed(intl, "Asia").into_iter().for_each(&mut add);
        }
        "africa_crown" => {
            hosts.into_iter().for_each(&mut add);
            qualified().into_iter().for_each(&mut add);
            of_confed(intl, "Africa").into_iter().for_each(&mut add);
        }
        "americas_crown" => {
            of_confed(intl, "South America").into_iter().for_each(&mut add);
            if let Some(n) = intl.edition(&format!("north_crown-{}", y - 1)).filter(|e| e.done) {
                finish_order(intl, n).into_iter().filter(|c| confed_of(c) == "North America").for_each(&mut add);
            }
            of_confed(intl, "North America").into_iter().for_each(&mut add);
        }
        "north_crown" => {
            hosts.into_iter().for_each(&mut add);
            qualified().into_iter().for_each(&mut add);
            if y == 2027 && intl.teams.contains_key(NORTH_GUEST_2027) {
                add(NORTH_GUEST_2027.to_string());
            }
            of_confed(intl, "North America").into_iter().for_each(&mut add);
        }
        _ => of_confed(intl, region_of(comp)).into_iter().for_each(&mut add),
    }
    out.truncate(size(comp, y));
    out
}

fn create_finals(world: &World, career: &mut Career, comp: &str, y: i32) {
    let key = format!("{comp}-{y}");
    let real = if key == "asia_crown-2027" { named(&career.intl, &ASIA_2027) } else { None };
    let teams = field(&career.intl, comp, y);
    if teams.len() < size(comp, y) {
        return;
    }
    let hosts = career.intl.edition(&key).map(|e| e.hosts.clone()).unwrap_or_default();
    let playing: Vec<String> = hosts.iter().filter(|h| teams.contains(h)).cloned().collect();
    let mut ranked: Vec<String> = teams.clone();
    ranked.sort_by(|a, b| career.intl.points(b).total_cmp(&career.intl.points(a)).then(a.cmp(b)));
    let mut rng = rng_for(career, &key);
    let drawn = real.unwrap_or_else(|| match comp {
        // Two groups of eight in four bands of two; the hosts apart.
        "north_crown" => {
            let pots: Vec<Vec<String>> = ranked.chunks(2).map(|c| c.to_vec()).collect();
            super::comps::draw_groups(&mut rng, &pots, 2, &|g, t| !(playing.iter().any(|h| h == t) && g.iter().any(|x| playing.contains(x))))
        }
        _ => {
            let groups = if comp == "oceania_crown" { 2 } else { teams.len() / 4 };
            let order: Vec<String> = playing.iter().cloned().chain(ranked.iter().filter(|c| !playing.contains(c)).cloned()).collect();
            draw_finals(&mut rng, &playing, &order, groups, &|g, t| {
                comp != "americas_crown" || confed_of(t) != "North America" || g.iter().filter(|x| confed_of(x) == "North America").count() < 2
            })
        }
    });
    let groups: Vec<Group> = drawn.into_iter().enumerate().map(|(i, teams)| Group { name: format!("Group {}", letter(i)), teams }).collect();
    let open = opening_day(y, comp);
    let mut matches: Vec<(usize, usize, Date, String, String)> = Vec::new();
    for (gi, g) in groups.iter().enumerate() {
        let rounds = if comp == "north_crown" { banded_rounds(&g.teams) } else { round_robin(&g.teams, false) };
        for (ri, round) in rounds.into_iter().enumerate() {
            let date = open.add_days(group_day(comp, gi, ri));
            matches.extend(round.into_iter().map(|(h, a)| (gi, ri, date, h, a)));
        }
    }
    let grounds = host_grounds(world, &key, &hosts);
    let share: Vec<(Date, String, String)> = matches.iter().map(|m| (m.2, m.3.clone(), m.4.clone())).collect();
    for ((gi, ri, date, h, a), venue) in matches.iter().zip(share_grounds(&grounds, &hosts, &share)) {
        let label = format!("{}, Matchday {}", groups[*gi].name, ri + 1);
        add_fixture(&mut career.intl, &key, "groups", label, Some(*gi as u8), None, *date, h, a, !hosts.contains(h), venue, false, 0, 35);
    }
    let stage = Stage { key: "groups".into(), name: "Group stage".into(), groups, ..Default::default() };
    career.intl.editions.iter_mut().find(|e| e.key == key).unwrap().stages.push(stage);
}

/// Four rounds for a group of eight listed in bands of two: everybody meets
/// one team from each band, his own included.
fn banded_rounds(teams: &[String]) -> Vec<Vec<(String, String)>> {
    let pair = |a: usize, b: usize| (teams[a].clone(), teams[b].clone());
    let cross = |x: usize, y: usize| [pair(2 * x, 2 * y), pair(2 * y + 1, 2 * x + 1)];
    let join = |a: [(String, String); 2], b: [(String, String); 2]| a.into_iter().chain(b).collect::<Vec<_>>();
    vec![join(cross(0, 3), cross(1, 2)), join(cross(2, 0), cross(3, 1)), (0..4).map(|b| pair(2 * b, 2 * b + 1)).collect(), join(cross(0, 1), cross(2, 3))]
}

/// After the groups: the first knockout round.
pub fn knockouts(world: &World, career: &mut Career, key: &str) {
    let Some(ed) = career.intl.edition(key).cloned() else { return };
    let Some(st) = ed.stage("groups") else { return };
    let tables: Vec<Vec<Row>> = (0..st.groups.len()).map(|gi| group_table(&career.intl, &ed, "groups", gi)).collect();
    let comp = ed.comp.as_str();
    let (stage, name) = match comp {
        "asia_crown" | "africa_crown" => ("r16", "Round of 16"),
        "oceania_crown" => ("sf", "Semi-final"),
        _ => ("qf", "Quarter-final"),
    };
    let ties = match comp {
        "asia_crown" | "africa_crown" if tables.len() == 6 => {
            let plan = [("1D", "3BEF"), ("2A", "2C"), ("1B", "3ACD"), ("1F", "2E"), ("1A", "3CDE"), ("2B", "2F"), ("1C", "3ABF"), ("1E", "2D")];
            seat_bracket(&tables, &plan, 4, name)
        }
        "africa_crown" | "asia_crown" => seeded_sixteen(&tables, name),
        "north_crown" => seat_bracket(&tables, &[("1A", "4B"), ("2B", "3A"), ("1B", "4A"), ("2A", "3B")], 0, name),
        "americas_crown" => seat_bracket(&tables, &[("1A", "2B"), ("1B", "2A"), ("1C", "2D"), ("1D", "2C")], 0, name),
        _ => seat_bracket(&tables, &[("1A", "2B"), ("1B", "2A")], 0, name),
    };
    let open = opening_day(ed.year, comp);
    let dates = days_of(comp, stage).into_iter().map(|d| open.add_days(d)).collect();
    mark_out(career, &ed, &ties);
    let title = if stage == "r16" { name.to_string() } else { format!("{name}s") };
    add_round(world, career, key, stage, &title, ties, dates, 40);
}

/// A round of 16 from seven groups: sixteen through on their records,
/// winners first, the best against the last, no two from one group.
fn seeded_sixteen(tables: &[Vec<Row>], name: &str) -> Vec<Tie> {
    let mut all: Vec<(usize, usize, &Row)> = tables.iter().enumerate().flat_map(|(g, t)| t.iter().enumerate().map(move |(p, r)| (p, g, r))).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.per_game().partial_cmp(&a.2.per_game()).unwrap_or(std::cmp::Ordering::Equal)));
    all.truncate(16);
    let (top, mut low) = (all[..8].to_vec(), all[8..].to_vec());
    low.reverse();
    for i in 0..low.len() {
        if low[i].1 == top[i].1 {
            // The nearest swap that leaves both ties between two groups.
            let free = |j: &usize| low[*j].1 != top[i].1 && low[i].1 != top[*j].1;
            if let Some(j) = (0..low.len()).filter(free).min_by_key(|j| j.abs_diff(i)) {
                low.swap(i, j);
            }
        }
    }
    [0, 7, 3, 4, 1, 6, 2, 5]
        .iter()
        .enumerate()
        .map(|(n, &i)| Tie { label: format!("{name}, match {}", n + 1), a: top[i].2.code.clone(), b: low[i].2.code.clone(), legs: 1, ..Default::default() })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::super::{comps, data, setup};
    use super::*;
    use crate::career::calendar::FixtureResult;
    use crate::career::{self, Seat};
    use crate::pack::Pack;
    use crate::rng::Rng;

    fn new_game() -> (Pack, World, Career) {
        let pack = Pack::standard();
        let mut world = crate::generate(&pack, 11);
        let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
        let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
        super::super::setup(&mut world, &mut c, &pack);
        (pack, world, c)
    }

    /// Plays the national teams' competitions on paper: no players, no
    /// matches, a score by the two teams' ranking.
    fn on_paper(world: &World, c: &mut Career, until: Date) {
        let mut rng = Rng::new(5);
        while c.date < until {
            comps::plan(world, c);
            let today = c.date;
            for i in 0..c.intl.fixtures.len() {
                let f = &c.intl.fixtures[i];
                if f.date != today || f.result.is_some() {
                    continue;
                }
                let edge = (c.intl.points(&f.home) - c.intl.points(&f.away)) / 400.0;
                let mut goals = |e: f32| (f64::from(1.3 + e) + rng.normal(0.0, 1.1)).round().clamp(0.0, 6.0) as u8;
                let (home_goals, away_goals) = (goals(edge), goals(-edge));
                let penalties = f.knockout.then(|| if rng.chance(0.5) { (5, 4) } else { (3, 4) });
                let result = serde_json::json!({ "home_goals": home_goals, "away_goals": away_goals, "penalties": penalties, "extra_time": false, "goals": [], "attendance": 0 });
                c.intl.fixtures[i].result = Some(serde_json::from_value::<FixtureResult>(result).expect("a result"));
            }
            comps::settle(world, c);
            c.date = c.date.add_days(1);
        }
    }

    #[test]
    fn every_crown_runs_to_a_winner() {
        let (_, world, mut c) = new_game();
        on_paper(&world, &mut c, Date::new(2036, 2, 1));
        let intl = &c.intl;
        // Nobody plays on two days running, whatever the competitions.
        let mut days: BTreeMap<&str, Vec<Date>> = BTreeMap::new();
        for f in &intl.fixtures {
            assert!(!f.home.is_empty() && !f.away.is_empty() && f.home != f.away, "{} {}: {} v {}", f.edition, f.label, f.home, f.away);
            days.entry(&f.home).or_default().push(f.date);
            days.entry(&f.away).or_default().push(f.date);
        }
        for (team, mut d) in days {
            d.sort_unstable();
            assert!(d.windows(2).all(|w| w[0].days_until(w[1]) >= 2), "{team}: {:?}", d.windows(2).find(|w| w[0].days_until(w[1]) < 2));
        }
        let mut played: Vec<(&str, i32)> = Vec::new();
        for e in intl.editions.iter().filter(|e| is_crown(&e.comp) && opens(&e.comp, e.year) < Date::new(2035, 12, 1)) {
            assert!(e.done && e.winner.is_some() && e.runner_up.is_some(), "{} is not over: {:?}", e.key, e.stages.iter().map(|s| (&s.key, s.done)).collect::<Vec<_>>());
            played.push((&e.comp, e.year));
            let teams: Vec<&String> = e.stage("groups").unwrap().groups.iter().flat_map(|g| &g.teams).collect();
            assert_eq!(teams.len(), size(&e.comp, e.year), "{}", e.key);
            assert_eq!(teams.iter().collect::<BTreeSet<_>>().len(), teams.len(), "{}", e.key);
            assert!(!e.hosts.is_empty() && e.hosts.iter().all(|h| teams.contains(&h)), "{} hosts {:?}", e.key, e.hosts);
            let matches = match (e.comp.as_str(), teams.len()) {
                ("asia_crown", _) => 51,
                ("africa_crown", 24) => 52,
                ("africa_crown", _) => 58,
                ("americas_crown", _) => 32,
                ("north_crown", _) => 39,
                _ => 9,
            };
            assert_eq!(intl.fixtures.iter().filter(|f| f.edition == e.key).count(), matches, "{}", e.key);
            // First knockout round: no two from one group.
            let first = &e.stages[1];
            let group = |c: &String| e.stages[0].groups.iter().position(|g| g.teams.contains(c));
            assert!(first.ties.iter().all(|t| group(&t.a) != group(&t.b)), "{}: {:?}", e.key, first.ties);
        }
        played.sort_unstable();
        let years = |comp: &str| played.iter().filter(|p| p.0 == comp).map(|p| p.1).collect::<Vec<_>>();
        assert_eq!(years("asia_crown"), [2027, 2031]);
        assert_eq!(years("africa_crown"), [2027, 2028, 2031, 2033, 2035]);
        assert_eq!(years("americas_crown"), [2028, 2032]);
        assert_eq!(years("north_crown"), [2027, 2029, 2031, 2033, 2035]);
        assert_eq!(years("oceania_crown"), [2028, 2032]);
        // The dates of the real ones that have been set.
        let dates = |key: &str| {
            let d: Vec<Date> = intl.fixtures.iter().filter(|f| f.edition == key).map(|f| f.date).collect();
            (*d.iter().min().unwrap(), *d.iter().max().unwrap())
        };
        assert_eq!(dates("asia_crown-2027"), (Date::new(2027, 12, 23), Date::new(2028, 1, 21)));
        assert_eq!(dates("africa_crown-2027"), (Date::new(2027, 6, 19), Date::new(2027, 7, 17)));
        assert_eq!(dates("americas_crown-2028"), (Date::new(2028, 6, 9), Date::new(2028, 7, 9)));
        assert_eq!(dates("north_crown-2027"), (Date::new(2027, 6, 17), Date::new(2027, 7, 11)));
        // Africa 2027: a host takes one of its group's two places.
        let q = intl.edition("africa_crown_q-2027").unwrap();
        assert_eq!(q.qualified.len(), 24);
        for g in &q.stages[0].groups {
            assert_eq!(g.teams.iter().filter(|t| q.qualified.contains(t)).count(), 2, "{}", g.name);
        }
        // Six from North America at the Americas Crown, the 2027 finalists among them.
        let (north, america) = (intl.edition("north_crown-2027").unwrap(), intl.edition("americas_crown-2028").unwrap());
        let there: Vec<&String> = america.stages[0].groups.iter().flat_map(|g| &g.teams).filter(|c| confed_of(c) == "North America").collect();
        assert_eq!(there.len(), 6);
        for c in [&north.winner, &north.runner_up].into_iter().flatten().filter(|c| confed_of(c) == "North America") {
            assert!(there.contains(&c), "{c}");
        }
        // Everybody meets one team from each band.
        for g in &north.stages[0].groups {
            for (i, t) in g.teams.iter().enumerate() {
                let mut bands: Vec<usize> = intl
                    .fixtures
                    .iter()
                    .filter(|f| f.edition == north.key && f.stage == "groups")
                    .filter_map(|f| if &f.home == t { Some(&f.away) } else if &f.away == t { Some(&f.home) } else { None })
                    .map(|o| g.teams.iter().position(|x| x == o).unwrap() / 2)
                    .collect();
                bands.sort_unstable();
                assert_eq!(bands, [0, 1, 2, 3], "{t}, {i}");
            }
        }
        // The Globe Cup's places still add up with the bigger fields.
        for (key, places) in [("globe_q_afr-2030", 8), ("globe_q_asi-2030", 8), ("globe_q_nam-2030", 6), ("globe_q_asi-2034", 7)] {
            let e = intl.edition(key).unwrap();
            assert!(e.done && e.qualified.len() == places, "{key}: {:?}", e.qualified);
            assert!(!e.playoff.is_empty(), "{key}");
        }
        assert!(intl.edition("globe_cup-2030").is_some_and(|e| e.done) && intl.edition("globe_cup-2034").is_some_and(|e| e.done));
    }

    /// A save from before the crowns gets the nations and competitions it
    /// lacks, once, and its clubs keep their players.
    #[test]
    fn an_older_save_is_brought_up_to_date() {
        let (pack, mut world, mut c) = new_game();
        let light: Vec<String> = data::data().nations.iter().filter(|n| n.light).map(|n| n.code.clone()).collect();
        assert!(light.len() > 40);
        c.intl.teams.retain(|k, _| !light.contains(k));
        c.intl.editions.retain(|e| matches!(region_of(&e.comp), "Europe" | ""));
        c.intl.fixtures.retain(|f| matches!(region_of(comps::comp_of(&f.edition)), "Europe" | ""));
        c.intl.done.retain(|d| !d.contains("_crown-"));
        world.nations.retain(|n| !light.contains(&n.code));
        world.staff.retain(|s| s.profile.national_team.as_ref().is_none_or(|n| !light.contains(n)));
        world.competitions.retain(|x| x.nation != setup::INTL || !is_crown(x.key.trim_end_matches("_q")));
        let players = world.players.len();
        c.date = Date::new(2027, 1, 10);
        super::super::setup(&mut world, &mut c, &pack);
        assert_eq!(world.players.len(), players);
        for code in &light {
            assert!(c.intl.teams.contains_key(code), "{code}");
            assert_eq!(world.staff.iter().filter(|s| s.profile.national_team.as_ref() == Some(code)).count(), 1, "{code}");
        }
        setup::yearly_supply(&mut world, &mut c, &pack);
        assert!(light.iter().all(|code| c.intl.stand_ins.get(code).is_some_and(|s| s.len() >= 20)));
        let (nations, staff) = (world.nations.len(), world.staff.len());
        super::super::setup(&mut world, &mut c, &pack);
        assert_eq!((world.nations.len(), world.staff.len()), (nations, staff));
        // Too late for African qualifying: the ranking fills the finals.
        on_paper(&world, &mut c, Date::new(2028, 2, 1));
        for key in ["africa_crown-2027", "north_crown-2027", "asia_crown-2027"] {
            assert!(c.intl.edition(key).is_some_and(|e| e.done && e.winner.is_some()), "{key}");
        }
    }
}
