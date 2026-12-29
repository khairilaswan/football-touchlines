//! The club cups of the other continents, in their own real formats, and
//! the Club World Cup.
//!
//! The European competitions run in [`super::euro`]. Every other cup a
//! world brings (real-data packs do) has a [`Format`] here, found by the
//! competition's key: how many clubs each country sends, how many clubs
//! play the group or league stage, and which knockout rounds follow. The
//! cups live in the season's `euro` list beside the European ones, with
//! `region` set, and use the same fixture rounds, so everything that asks
//! whether a club plays abroad this season sees them too.
//!
//! Every league in the game plays from August to May, so these cups do as
//! well, on the European midweeks: the senior cups on Tuesdays, the second
//! cups on Thursdays.
//!
//! Where the world has fewer countries than the real cup, the countries it
//! has send more clubs, and when more clubs enter than the group stage
//! holds, the lowest entrants play a two-legged preliminary round first.

use std::collections::{BTreeMap, BTreeSet};

use super::calendar::SeasonDates;
use super::euro::{self, CupEntry, EuroCup, Path, Prize, Round, Stage, LEAGUE_ROUND};
use super::{news, Career, TableRow};
use crate::date::Date;
use crate::model::{Competition, CompetitionKind, CupStyle, Id, World};
use crate::rng::Rng;

/// The stage before the knockouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Groups of four, everyone twice.
    Groups,
    /// Groups of four, everyone once, on neutral grounds.
    GroupsOnce,
    /// One table a zone, eight matches each: two opponents from each of
    /// four pots, one at home and one away.
    League,
    /// Two countries' clubs in a table each, three matches each against
    /// clubs of the other.
    Cross,
    /// Straight into the knockouts.
    Knockout,
}

/// How a knockout round is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Legs {
    Two,
    /// One match on a neutral ground.
    Neutral,
    /// One match at the club with the better record.
    Home,
}

pub struct Format {
    pub key: &'static str,
    pub region: &'static str,
    /// 1 for the senior cup of a region, 2 for the next, 3 for the third.
    pub level: u8,
    /// Which European calendar the cup follows (1 Tuesdays, 2 Thursdays,
    /// 3 Thursdays from October).
    pub calendar: u8,
    /// Clubs each country sends.
    pub places: &'static [(&'static str, u8)],
    /// Parts of the draw kept apart until late: name, countries, clubs in
    /// the group or league stage.
    pub zones: &'static [(&'static str, &'static [&'static str], usize)],
    pub shape: Shape,
    pub knockout: &'static [(Stage, Legs)],
    /// Where losers of the preliminary round go.
    pub drops_to: &'static str,
    /// Nations that take turns to stage a neutral final.
    pub hosts: &'static [&'static str],
    pub about: &'static str,
    pub prize: Prize,
}

const SOUTH_AMERICA: &[&str] = &["BRA", "ARG", "COL", "URU", "ECU", "PAR", "CHI", "PER"];
const WEST_ASIA: &[&str] = &["KSA", "UAE", "QAT", "IRN", "UZB", "IND"];
const EAST_ASIA: &[&str] = &["JPN", "KOR", "THA", "CHN", "AUS", "MAS", "VIE", "SIN", "IDN"];
const ASIA: &[&str] = &["KSA", "UAE", "QAT", "IRN", "UZB", "IND", "JPN", "KOR", "THA", "CHN", "AUS", "MAS", "VIE", "SIN", "IDN"];
const AFRICA: &[&str] = &["EGY", "MAR", "RSA", "ALG", "TUN", "NGA"];
const NORTH_AMERICA: &[&str] = &["MEX", "USA", "CAN", "CRC"];

/// Libertadores third-placed clubs go on in the Sudamericana.
const LIBERTADORES: &str = "conmebol_libertadores";
const SUDAMERICANA: &str = "conmebol_sudamericana";
const RECOPA: &str = "conmebol_recopa";
const ELITE: &str = "afc_acl_elite";
const ACL_TWO: &str = "afc_acl_two";
const CHAMPIONS_CUP: &str = "concacaf_champions_cup";
const LEAGUES_CUP: &str = "concacaf_leagues_cup";
const CAF_CHAMPIONS: &str = "caf_champions_league";
const CAF_CONFEDERATION: &str = "caf_confederation_cup";
const CAF_SUPER: &str = "caf_super_cup";
/// The Club World Cup, added to worlds with several continents' cups.
pub const WORLD: &str = "club_world_cup";

const NO_PRIZE: Prize =
    Prize { qualifying: 0, participation: 0, win: 0, draw: 0, position: 0, playoff: 0, last16: 0, quarter: 0, semi: 0, final_: 0, winner: 0 };

/// Every format, senior cups first within a region.
pub static FORMATS: &[Format] = &[
    Format {
        key: LIBERTADORES,
        region: "conmebol",
        level: 1,
        calendar: 1,
        places: &[("BRA", 8), ("ARG", 7), ("COL", 4), ("URU", 4), ("ECU", 4), ("PAR", 4), ("CHI", 4), ("PER", 4)],
        zones: &[("", SOUTH_AMERICA, 32)],
        shape: Shape::Groups,
        knockout: &[(Stage::Last16, Legs::Two), (Stage::Quarter, Legs::Two), (Stage::Semi, Legs::Two), (Stage::Final, Legs::Neutral)],
        drops_to: SUDAMERICANA,
        hosts: &["URU", "BRA", "PER", "ARG", "CHI", "PAR", "COL", "ECU"],
        about: "South America's senior club cup. Thirty-two clubs play in eight groups of four after a preliminary round. The top two go into the round of 16, third place goes into the Sudamericana. Knockout ties are over two legs, the final is one match on a neutral ground.",
        prize: Prize { qualifying: 400_000, participation: 2_300_000, win: 250_000, last16: 950_000, quarter: 1_300_000, semi: 1_750_000, final_: 5_300_000, winner: 13_000_000, ..NO_PRIZE },
    },
    Format {
        key: SUDAMERICANA,
        region: "conmebol",
        level: 2,
        calendar: 2,
        places: &[("BRA", 6), ("ARG", 6), ("COL", 4), ("URU", 4), ("ECU", 4), ("PAR", 4), ("CHI", 4), ("PER", 4)],
        zones: &[("", SOUTH_AMERICA, 32)],
        shape: Shape::Groups,
        knockout: &[
            (Stage::KnockoutPlayoff, Legs::Two),
            (Stage::Last16, Legs::Two),
            (Stage::Quarter, Legs::Two),
            (Stage::Semi, Legs::Two),
            (Stage::Final, Legs::Neutral),
        ],
        drops_to: "",
        hosts: &["COL", "PAR", "ARG", "ECU", "BRA", "CHI", "URU", "PER"],
        about: "South America's second club cup. Thirty-two clubs play in eight groups of four. Group winners go into the round of 16; runners-up first meet the third-placed clubs of the Libertadores groups. Knockout ties are over two legs, the final is one match on a neutral ground.",
        prize: Prize {
            qualifying: 180_000,
            participation: 700_000,
            win: 90_000,
            playoff: 380_000,
            last16: 450_000,
            quarter: 550_000,
            semi: 600_000,
            final_: 1_500_000,
            winner: 3_400_000,
            ..NO_PRIZE
        },
    },
    Format {
        key: RECOPA,
        region: "conmebol",
        level: 0,
        calendar: 2,
        places: &[],
        zones: &[("", SOUTH_AMERICA, 2)],
        shape: Shape::Knockout,
        knockout: &[(Stage::Final, Legs::Two)],
        drops_to: "",
        hosts: &[],
        about: "South America's super cup: the holders of the Libertadores against the holders of the Sudamericana, over two legs.",
        prize: Prize { final_: 675_000, winner: 675_000, ..NO_PRIZE },
    },
    Format {
        key: ELITE,
        region: "afc",
        level: 1,
        calendar: 1,
        places: &[
            ("KSA", 5),
            ("UAE", 4),
            ("QAT", 4),
            ("IRN", 3),
            ("UZB", 2),
            ("JPN", 5),
            ("KOR", 4),
            ("THA", 3),
            ("CHN", 2),
            ("AUS", 2),
            ("MAS", 1),
            ("VIE", 1),
        ],
        zones: &[("West", WEST_ASIA, 16), ("East", EAST_ASIA, 16)],
        shape: Shape::League,
        knockout: &[(Stage::Last16, Legs::Two), (Stage::Quarter, Legs::Neutral), (Stage::Semi, Legs::Neutral), (Stage::Final, Legs::Neutral)],
        drops_to: ACL_TWO,
        hosts: &["KSA"],
        about: "Asia's senior club cup. Sixteen clubs from the West and sixteen from the East play eight matches each in their own table. The top eight of each meet in the round of 16 over two legs; the quarter-finals, semi-finals and final are single matches in Saudi Arabia.",
        prize: Prize { qualifying: 60_000, participation: 600_000, win: 75_000, last16: 150_000, quarter: 300_000, semi: 450_000, final_: 3_000_000, winner: 6_000_000, ..NO_PRIZE },
    },
    Format {
        key: ACL_TWO,
        region: "afc",
        level: 2,
        calendar: 2,
        places: &[
            ("KSA", 1),
            ("UAE", 1),
            ("QAT", 1),
            ("IRN", 1),
            ("UZB", 1),
            ("IND", 1),
            ("JPN", 1),
            ("KOR", 1),
            ("THA", 1),
            ("CHN", 1),
            ("AUS", 1),
            ("MAS", 1),
            ("VIE", 1),
            ("SIN", 1),
            ("IDN", 1),
        ],
        zones: &[("West", WEST_ASIA, 8), ("East", EAST_ASIA, 8)],
        shape: Shape::Groups,
        knockout: &[(Stage::Quarter, Legs::Two), (Stage::Semi, Legs::Two), (Stage::Final, Legs::Home)],
        drops_to: "",
        hosts: &[],
        about: "Asia's second club cup. Two groups of four in the West and two in the East, with the top two of each going through. West and East stay apart until the final, one match at the finalist with the better record.",
        prize: Prize { qualifying: 40_000, participation: 220_000, win: 37_000, quarter: 120_000, semi: 180_000, final_: 750_000, winner: 1_100_000, ..NO_PRIZE },
    },
    Format {
        key: "afc_challenge_league",
        region: "afc",
        level: 3,
        calendar: 3,
        places: &[("IDN", 2), ("VIE", 2), ("MAS", 2), ("THA", 1), ("SIN", 1)],
        zones: &[("", ASIA, 8)],
        shape: Shape::Groups,
        knockout: &[(Stage::Semi, Legs::Two), (Stage::Final, Legs::Home)],
        drops_to: "",
        hosts: &[],
        about: "Asia's third club cup. Two groups of four, the top two of each into the semi-finals over two legs, and a final at the finalist with the better record.",
        prize: Prize { participation: 75_000, win: 15_000, semi: 90_000, final_: 350_000, winner: 350_000, ..NO_PRIZE },
    },
    Format {
        key: CAF_CHAMPIONS,
        region: "caf",
        level: 1,
        calendar: 1,
        places: &[("EGY", 3), ("MAR", 3), ("RSA", 3), ("ALG", 3), ("TUN", 2), ("NGA", 2)],
        zones: &[("", AFRICA, 16)],
        shape: Shape::Groups,
        knockout: &[(Stage::Quarter, Legs::Two), (Stage::Semi, Legs::Two), (Stage::Final, Legs::Two)],
        drops_to: CAF_CONFEDERATION,
        hosts: &[],
        about: "Africa's senior club cup. Sixteen clubs play in four groups of four, the top two of each go into the quarter-finals. Every knockout tie is over two legs, the final too.",
        prize: Prize { qualifying: 75_000, participation: 500_000, quarter: 150_000, semi: 225_000, final_: 600_000, winner: 3_000_000, ..NO_PRIZE },
    },
    Format {
        key: CAF_CONFEDERATION,
        region: "caf",
        level: 2,
        calendar: 2,
        places: &[("EGY", 3), ("MAR", 3), ("RSA", 3), ("ALG", 3), ("TUN", 2), ("NGA", 2)],
        zones: &[("", AFRICA, 16)],
        shape: Shape::Groups,
        knockout: &[(Stage::Quarter, Legs::Two), (Stage::Semi, Legs::Two), (Stage::Final, Legs::Two)],
        drops_to: "",
        hosts: &[],
        about: "Africa's second club cup, for national cup winners and the clubs behind the Champions League places. Sixteen clubs in four groups of four, then two-legged knockout ties, the final too.",
        prize: Prize { qualifying: 40_000, participation: 300_000, quarter: 110_000, semi: 150_000, final_: 190_000, winner: 750_000, ..NO_PRIZE },
    },
    Format {
        key: CAF_SUPER,
        region: "caf",
        level: 0,
        calendar: 1,
        places: &[],
        zones: &[("", AFRICA, 2)],
        shape: Shape::Knockout,
        knockout: &[(Stage::Final, Legs::Neutral)],
        drops_to: "",
        hosts: &["EGY", "MAR", "RSA", "ALG", "TUN", "NGA"],
        about: "Africa's super cup: the holders of the Champions League against the holders of the Confederation Cup, one match on a neutral ground.",
        prize: Prize { final_: 190_000, winner: 190_000, ..NO_PRIZE },
    },
    Format {
        key: CHAMPIONS_CUP,
        region: "concacaf",
        level: 1,
        calendar: 1,
        places: &[("USA", 9), ("MEX", 9), ("CAN", 4), ("CRC", 5)],
        zones: &[("", NORTH_AMERICA, 27)],
        shape: Shape::Knockout,
        knockout: &[
            (Stage::KnockoutPlayoff, Legs::Two),
            (Stage::Last16, Legs::Two),
            (Stage::Quarter, Legs::Two),
            (Stage::Semi, Legs::Two),
            (Stage::Final, Legs::Home),
        ],
        drops_to: "",
        hosts: &[],
        about: "North America's senior club cup, a knockout from February. The champions of each country and the Leagues Cup winners start in the round of 16, everyone else in round one. Ties are over two legs, the final is one match at the finalist with the better record.",
        prize: Prize { playoff: 75_000, last16: 150_000, quarter: 225_000, semi: 450_000, final_: 1_500_000, winner: 2_250_000, ..NO_PRIZE },
    },
    Format {
        key: LEAGUES_CUP,
        region: "leagues",
        level: 1,
        calendar: 2,
        places: &[("USA", 18), ("MEX", 18)],
        zones: &[("United States", &["USA"], 18), ("Mexico", &["MEX"], 18)],
        shape: Shape::Cross,
        knockout: &[(Stage::Quarter, Legs::Home), (Stage::Semi, Legs::Home), (Stage::Final, Legs::Home)],
        drops_to: "",
        hosts: &[],
        about: "Eighteen clubs from the United States against eighteen from Mexico in July and August. Each club plays three matches against clubs of the other country, with a table for each country. The top four of each go into the quarter-finals, single matches to the end.",
        prize: Prize { participation: 150_000, win: 40_000, quarter: 225_000, semi: 375_000, final_: 750_000, winner: 750_000, ..NO_PRIZE },
    },
    Format {
        key: WORLD,
        region: "world",
        level: 1,
        calendar: 1,
        places: &[],
        zones: &[("", &[], 32)],
        shape: Shape::GroupsOnce,
        knockout: &[(Stage::Last16, Legs::Neutral), (Stage::Quarter, Legs::Neutral), (Stage::Semi, Legs::Neutral), (Stage::Final, Legs::Neutral)],
        drops_to: "",
        hosts: &[],
        about: "Thirty-two clubs from every continent, every four years in June: the champions of the last four seasons and the best-ranked clubs behind them. Eight groups of four, then single knockout matches.",
        prize: Prize {
            participation: 9_000_000,
            win: 1_500_000,
            draw: 750_000,
            last16: 5_600_000,
            quarter: 9_800_000,
            semi: 15_700_000,
            final_: 22_500_000,
            winner: 7_500_000,
            ..NO_PRIZE
        },
    },
];

/// The format a competition is played in, when it is not a European one.
pub fn format_of(key: &str) -> Option<&'static Format> {
    FORMATS.iter().find(|f| f.key == key)
}

/// Whether a competition is played in the European format (see
/// [`super::euro`]) and not in one of the formats here.
pub fn european(c: &Competition) -> bool {
    c.is_continental() && format_of(&c.key).is_none()
}

/// Whether a country's clubs play in the cups of another continent here.
pub fn plays_elsewhere(world: &World, nation: &str) -> bool {
    FORMATS.iter().filter(|f| zone_of(f, nation).is_some()).any(|f| world.competitions.iter().any(|c| c.key == f.key && c.is_continental()))
}

fn format_at(world: &World, comp: Id) -> Option<&'static Format> {
    world.competition(comp).and_then(|c| format_of(&c.key))
}

/// The prize money of a cup under this module, by competition.
pub fn prize(world: &World, comp: Id) -> Option<Prize> {
    format_at(world, comp).map(|f| f.prize)
}

/// The continent a club cup belongs to, as an adjective ("African").
pub fn continent_word(key: &str) -> &'static str {
    match format_of(key).map(|f| f.region) {
        None => "European",
        Some("conmebol") => "South American",
        Some("afc") => "Asian",
        Some("caf") => "African",
        Some("world") => "World",
        Some(_) => "North American",
    }
}

/// How much a continental title counts beside a European one of the same
/// level in the world's awards: by the cup's standing.
pub fn weight(c: &Competition) -> f32 {
    if european(c) {
        1.0
    } else {
        (f32::from(c.record.reputation) / 98.0).clamp(0.3, 1.0).powi(3)
    }
}

/// How a cup is played, in words for its page.
pub fn rules(key: &str) -> Option<&'static str> {
    Some(match format_of(key)?.shape {
        Shape::Groups | Shape::GroupsOnce => "Groups of four, then knockouts",
        Shape::League => "Two league tables, then knockouts",
        Shape::Cross => "Three matches each, then knockouts",
        Shape::Knockout => "Knockout",
    })
}

// ------------------------------------------------------------ the world

/// Turns on the cups this module plays in a world that has their
/// countries, and adds the Club World Cup when several continents have a
/// senior cup. Returns how many were turned on. Safe to run again: worlds
/// in saves made before these cups pass through here as well.
pub fn activate(world: &mut World) -> usize {
    let leagues: BTreeSet<String> = world.competitions.iter().filter(|c| c.kind == CompetitionKind::League && c.tier == Some(1)).map(|c| c.nation.clone()).collect();
    let mut n = 0;
    for f in FORMATS.iter().filter(|f| f.key != WORLD) {
        // Two countries at least in every zone's name, or the cup is empty.
        let playable = f.zones.iter().all(|z| z.1.iter().any(|c| leagues.contains(*c))) && f.zones.iter().flat_map(|z| z.1).filter(|c| leagues.contains(**c)).count() >= 2;
        if !playable {
            continue;
        }
        let Some(c) = world.competitions.iter_mut().find(|c| c.key == f.key) else { continue };
        let style = if f.level == 0 { CupStyle::ContinentalSuper } else { CupStyle::Continental };
        if c.cup_style != Some(style) {
            c.cup_style = Some(style);
            n += 1;
        }
        c.level = f.level;
        let size = f.zones.iter().map(|z| z.2).sum::<usize>() as u8;
        if f.level > 0 && c.size != Some(size) {
            // The pack described a smaller cup: the real size and places.
            c.size = Some(size);
            c.format = f.about.to_string();
            c.places = f.places.iter().map(|(n, p)| (n.to_string(), *p)).collect();
        }
    }
    let seniors = |w: &World| {
        let abroad = FORMATS.iter().filter(|f| f.level == 1 && f.region != "world" && f.region != "leagues").filter(|f| w.competitions.iter().any(|c| c.key == f.key && c.is_continental())).count();
        abroad + usize::from(w.competitions.iter().any(european))
    };
    if seniors(world) >= 4 && !world.competitions.iter().any(|c| c.key == WORLD) {
        if let Some(template) = world.competitions.iter().find(|c| european(c) && c.level == 1).cloned() {
            let id = world.competitions.iter().map(|c| c.id).max().unwrap_or(0) + 1;
            let f = format_of(WORLD).expect("the Club World Cup has a format");
            let mut record = template.record.clone();
            record.reputation = record.reputation.max(95);
            world.competitions.push(Competition {
                id,
                key: WORLD.into(),
                name: "World Club Championship".into(),
                short_name: "World Clubs".into(),
                format: f.about.into(),
                places: BTreeMap::new(),
                cup_winner_enters: false,
                size: Some(32),
                record,
                ..template
            });
            n += 1;
        }
    }
    n
}

// ------------------------------------------------------------ who enters

fn top_division(world: &World, nation: &str) -> Option<Id> {
    world.competitions.iter().find(|c| c.kind == CompetitionKind::League && c.tier == Some(1) && c.nation == nation).map(|c| c.id)
}

fn zone_of(f: &Format, nation: &str) -> Option<usize> {
    f.zones.iter().position(|z| z.1.contains(&nation))
}

/// Last season's winner of a cup: this career's, else the pack's history.
fn holder(world: &World, career: Option<&Career>, key: &str) -> Option<Id> {
    let comp = world.competitions.iter().find(|c| c.key == key)?.id;
    if let Some(k) = career {
        if let Some(w) = k.season.euro.iter().find(|c| c.competition_id == comp).and_then(|c| c.winner) {
            return Some(w);
        }
        if let Some(&(_, w)) = k.history.last().and_then(|h| h.cup_winners.iter().find(|(c, _)| *c == comp)) {
            return Some(w).filter(|w| world.club(*w).is_some());
        }
    }
    let past = world.competition_history.get(&comp)?;
    past.iter().max_by_key(|y| y.year).and_then(|y| y.winner_id).filter(|w| world.club(*w).is_some())
}

/// Next season's entries for every cup of the other continents, from each
/// country's final order (best first) and cup winner.
pub(super) fn entries(world: &World, career: Option<&Career>, order: &dyn Fn(&str) -> Vec<Id>, cup_winner: &dyn Fn(&str) -> Option<Id>) -> Vec<CupEntry> {
    let mut out: Vec<CupEntry> = Vec::new();
    let mut taken: BTreeMap<&'static str, BTreeSet<Id>> = BTreeMap::new();
    let mut drops: BTreeMap<(&'static str, usize), usize> = BTreeMap::new();
    let mut orders: BTreeMap<String, Vec<Id>> = BTreeMap::new();
    let eligible = |c: Id| world.club(c).is_some() && !world.is_reserve_club(c) && euro::financially_licensed(career, c);
    let strength = |c: Id| career.map(|k| euro::club_coefficient(world, k, c)).unwrap_or_else(|| world.club(c).map(|x| f32::from(x.reputation)).unwrap_or(0.0));
    for f in FORMATS.iter().filter(|f| f.region != "world") {
        let Some(comp) = world.competitions.iter().find(|c| c.key == f.key && c.cup_style.is_some()) else { continue };
        let mut entry = CupEntry { competition_id: comp.id, level: f.level, size: 0, direct: Vec::new() };
        // A super cup: the two holders.
        if f.level == 0 {
            let of = |level: u8| FORMATS.iter().find(|x| x.region == f.region && x.level == level).and_then(|x| holder(world, career, x.key));
            if let (Some(a), Some(b)) = (of(1), of(2)) {
                if a != b {
                    entry.size = 2;
                    entry.direct = vec![(Stage::Final, Path::Main, a), (Stage::Final, Path::Main, b)];
                    out.push(entry);
                }
            }
            continue;
        }
        let taken = taken.entry(f.region).or_default();
        for z in f.zones.iter().flat_map(|z| z.1) {
            orders.entry(z.to_string()).or_insert_with(|| {
                if top_division(world, z).is_none() {
                    return Vec::new();
                }
                order(z).into_iter().filter(|&c| eligible(c)).collect()
            });
        }
        // The places: the pack's when they are for a cup of this size.
        let field: usize = f.zones.iter().map(|z| z.2).sum();
        let own = comp.size.map(usize::from) == Some(field) && !comp.places.is_empty();
        let places: Vec<(String, usize)> = if own {
            comp.places.iter().map(|(n, p)| (n.clone(), usize::from(*p))).collect()
        } else {
            f.places.iter().map(|(n, p)| (n.to_string(), usize::from(*p))).collect()
        };
        // (club, how far down its country's places it is, 0 for holders).
        let mut in_cup: Vec<(Id, f32)> = Vec::new();
        for (nation, n) in &places {
            let Some(order) = orders.get(nation) else { continue };
            let free = |taken: &BTreeSet<Id>, picks: &[Id]| order.iter().copied().find(|c| !taken.contains(c) && !picks.contains(c));
            let mut picks: Vec<Id> = Vec::new();
            let cup = cup_winner(nation).filter(|w| eligible(*w) && !taken.contains(w));
            if f.level >= 2 {
                picks.extend(cup.filter(|_| *n > 0));
            }
            while picks.len() < *n {
                // The cup winner has the last place of a big country.
                if f.level == 1 && f.shape != Shape::Cross && *n >= 3 && picks.len() + 1 == *n {
                    if let Some(w) = cup.filter(|w| !picks.contains(w)) {
                        picks.push(w);
                        break;
                    }
                }
                let Some(c) = free(taken, &picks) else { break };
                picks.push(c);
            }
            for (i, &c) in picks.iter().enumerate() {
                taken.insert(c);
                in_cup.push((c, (i + 1) as f32 / (*n).max(1) as f32));
            }
        }
        // The holders defend their cup; in South America the winners of the
        // second cup move up to the first.
        let mut holders: Vec<Id> = holder(world, career, f.key).into_iter().collect();
        if f.key == LIBERTADORES {
            holders.extend(holder(world, career, SUDAMERICANA));
        }
        for h in holders {
            if let Some(e) = in_cup.iter_mut().find(|e| e.0 == h) {
                e.1 = 0.0;
            } else if f.shape != Shape::Cross && eligible(h) && !taken.contains(&h) && zone_of(f, world.club_nation(h)).is_some() {
                taken.insert(h);
                in_cup.push((h, 0.0));
            }
        }
        if f.shape == Shape::Knockout {
            // Champions start a round later (the first place of a country).
            if in_cup.len() < 17 || in_cup.len() > 32 {
                continue;
            }
            entry.size = in_cup.len();
            let firsts: BTreeSet<Id> = places.iter().filter_map(|(n, _)| in_cup.iter().find(|e| world.club_nation(e.0) == n.as_str()).map(|e| e.0)).collect();
            entry.direct = in_cup.iter().map(|e| (if firsts.contains(&e.0) { Stage::Last16 } else { Stage::KnockoutPlayoff }, Path::Main, e.0)).collect();
            out.push(entry);
            continue;
        }
        let mut short = false;
        let mut direct: Vec<(Stage, Path, Id)> = Vec::new();
        for (zi, (_, nations, size)) in f.zones.iter().enumerate() {
            let arriving = drops.get(&(f.key, zi)).copied().unwrap_or(0);
            let mut here: Vec<(Id, f32)> = in_cup.iter().copied().filter(|e| zone_of(f, world.club_nation(e.0)) == Some(zi)).collect();
            // Too few: the next best-placed clubs of its countries.
            let depth = nations.iter().filter_map(|n| orders.get(*n)).map(Vec::len).max().unwrap_or(0);
            for d in 0..depth {
                for n in nations.iter() {
                    if here.len() + arriving >= *size {
                        break;
                    }
                    if let Some(&c) = orders.get(*n).and_then(|o| o.get(d)).filter(|c| !taken.contains(c)) {
                        taken.insert(c);
                        here.push((c, 1.0));
                    }
                }
            }
            let total = here.len() + arriving;
            if total < *size {
                short = true;
                break;
            }
            // Too many: the lowest entrants play a preliminary round.
            here.sort_by(|a, b| b.1.total_cmp(&a.1).then(strength(a.0).total_cmp(&strength(b.0))).then(a.0.cmp(&b.0)));
            let ties = (total - size).min(here.len() / 2);
            if !f.drops_to.is_empty() {
                drops.insert((f.drops_to, zi), ties);
            }
            direct.extend(here.iter().enumerate().map(|(i, e)| (if i < 2 * ties { Stage::Playoff } else { Stage::League }, Path::Main, e.0)));
        }
        if short {
            continue;
        }
        entry.size = field;
        entry.direct = direct;
        out.push(entry);
    }
    out
}

// ------------------------------------------------------------ the season

fn legs_dates(d: &super::calendar::EuroDates, f: &Format, stage: Stage, legs: Legs) -> Vec<Date> {
    // The Leagues Cup is over before September.
    if f.key == LEAGUES_CUP {
        return vec![match stage {
            Stage::Quarter => d.qualifying[2][1],
            Stage::Semi => d.qualifying[3][0],
            _ => d.qualifying[3][1],
        }];
    }
    let pair = match stage {
        Stage::KnockoutPlayoff => d.playoff,
        Stage::Last16 => d.last16,
        Stage::Quarter => d.quarter,
        Stage::Semi => d.semi,
        _ => {
            // The first leg of a two-legged final: a week before, or as
            // close to that as the semi-finals allow.
            let first = d.final_day.add_days(-7);
            [if d.semi[1].days_until(first) >= 3 { first } else { d.final_day.add_days(-3) }, d.final_day]
        }
    };
    match (legs, stage) {
        (Legs::Two, _) => pair.to_vec(),
        (_, Stage::Final) => vec![d.final_day],
        _ => vec![pair[0]],
    }
}

fn round_name(f: &Format, stage: Stage) -> String {
    match (f.key, stage) {
        (_, Stage::Playoff) => "Preliminary round".into(),
        (CHAMPIONS_CUP, Stage::KnockoutPlayoff) => "Round one".into(),
        (_, Stage::KnockoutPlayoff) => "Knockout play-offs".into(),
        _ => String::new(),
    }
}

/// Group letters.
fn letter(g: usize) -> char {
    (b'A' + (g % 26) as u8) as char
}

/// Sets up one cup of another continent for the season.
pub(super) fn start(world: &World, career: &mut Career, dates: &SeasonDates, e: &CupEntry, f: &'static Format) {
    let d = dates.euro(f.calendar);
    let mut qualifying = Vec::new();
    if e.direct.iter().any(|x| x.0 == Stage::Playoff) {
        let mut r = Round::new(Stage::Playoff, Path::Main, d.qualifying[3].to_vec());
        r.name = round_name(f, Stage::Playoff);
        qualifying.push(r);
    }
    let league_dates = match f.shape {
        Shape::Groups => d.league.iter().copied().take(6).collect(),
        Shape::League => d.league.clone(),
        Shape::Cross => vec![d.qualifying[1][0], d.qualifying[1][1], d.qualifying[2][0]],
        _ => Vec::new(),
    };
    let knockout: Vec<Round> = f
        .knockout
        .iter()
        .map(|&(stage, legs)| {
            let days = match f.key {
                CAF_SUPER => vec![dates.euro_super()],
                RECOPA => d.qualifying[2].to_vec(),
                _ => legs_dates(&d, f, stage, legs),
            };
            let mut r = Round::new(stage, Path::Main, days);
            r.name = round_name(f, stage);
            r.at_home = legs == Legs::Home;
            r
        })
        .collect();
    let host = pick_host(world, f, dates.year);
    let mut cup = EuroCup {
        competition_id: e.competition_id,
        level: f.level,
        size: e.size,
        qualifying,
        league_clubs: Vec::new(),
        pots: Vec::new(),
        league_dates,
        league_drawn: false,
        standings: Vec::new(),
        knockout,
        bracket: Vec::new(),
        host,
        entrants: Vec::new(),
        winner: None,
        runner_up: None,
        region: f.region.to_string(),
        groups: Vec::new(),
    };
    for &(stage, _, club) in &e.direct {
        if world.club(club).is_none() || cup.entrants.contains(&club) {
            continue;
        }
        cup.entrants.push(club);
        match stage {
            Stage::League => cup.league_clubs.push(club),
            Stage::Playoff => cup.qualifying[0].entrants.push(club),
            // Straight knockouts: byes wait in the first round.
            Stage::Last16 => cup.knockout[0].byes.push(club),
            _ => cup.knockout[0].entrants.push(club),
        }
    }
    let user = career.club_id;
    if let Some(&(stage, _, _)) = e.direct.iter().find(|x| x.2 == user) {
        let name = world.club(user).map(|c| c.name.clone()).unwrap_or_default();
        let comp = world.competition(e.competition_id).map(|c| c.name.clone()).unwrap_or_default();
        let from = match stage {
            Stage::Playoff => format!("start in the preliminary round on {}", cup.qualifying[0].dates[0]),
            Stage::League => {
                let what = if f.shape == Shape::Groups { "group stage" } else { "league stage" };
                format!("go straight into the {what}, {} matches from {}", cup.league_dates.len(), cup.league_dates[0])
            }
            Stage::Last16 => format!("start in the round of 16 on {}", cup.knockout[1].dates[0]),
            Stage::Final => format!("play for it on {}", cup.knockout[0].dates[0]),
            _ => format!("start in round one on {}", cup.knockout[0].dates[0]),
        };
        career.message("Competitions", &format!("{comp} place"), format!("{name} are in the {comp} this season and {from}. {}", f.about));
    }
    career.season.euro.push(cup);
}

fn pick_host(world: &World, f: &Format, year: i32) -> String {
    let known: Vec<&&str> = f.hosts.iter().filter(|h| world.nations.iter().any(|n| n.code == ***h)).collect();
    if known.is_empty() {
        return String::new();
    }
    known[year.rem_euclid(known.len() as i32) as usize].to_string()
}

/// One day's step for a cup of another continent; true when something
/// moved on.
pub(super) fn step(world: &World, career: &mut Career, ci: usize) -> bool {
    let Some(f) = format_at(world, career.season.euro[ci].competition_id) else { return false };
    if career.season.euro[ci].winner.is_some() {
        return false;
    }
    step_preliminary(world, career, ci, f) || step_groups(world, career, ci, f) || step_table(world, career, ci, f) || step_knockout(world, career, ci, f)
}

/// The rng of one draw.
fn draw_rng(career: &Career, comp: Id, what: &str) -> Rng {
    career.rng(&format!("continent-{comp}-{what}"))
}

fn step_preliminary(world: &World, career: &mut Career, ci: usize, f: &'static Format) -> bool {
    let comp = career.season.euro[ci].competition_id;
    let Some(round) = career.season.euro[ci].qualifying.first().cloned() else { return false };
    if round.done {
        return false;
    }
    if !round.drawn {
        let mut rng = draw_rng(career, comp, "preliminary");
        let mut ties = Vec::new();
        for zi in 0..f.zones.len() {
            let here: Vec<Id> = round.entrants.iter().copied().filter(|c| zone_of(f, world.club_nation(*c)) == Some(zi)).collect();
            ties.extend(euro::draw_ties(world, career, &here, &mut rng).0);
        }
        let r = &mut career.season.euro[ci].qualifying[0];
        r.ties = ties;
        r.drawn = true;
        let r = r.clone();
        euro::add_ties(career, comp, &r, "", world);
        euro::announce(world, career, comp, &r);
        for &c in &r.entrants {
            euro::pay(world, career, c, f.prize.qualifying, "preliminary round");
        }
        return true;
    }
    let results: Option<Vec<Id>> = round.ties.iter().map(|&t| euro::tie_winner(career, comp, &round, t)).collect();
    let Some(won) = results else { return false };
    let losers: Vec<Id> = round.ties.iter().zip(&won).map(|(&(a, b), &w)| if w == a { b } else { a }).collect();
    let cup = &mut career.season.euro[ci];
    cup.league_clubs.extend(&won);
    let r = &mut cup.qualifying[0];
    r.winners = won;
    r.losers = losers.clone();
    r.done = true;
    if let Some(lower) = below(world, career, f) {
        let cup = &mut career.season.euro[lower];
        for l in losers {
            if !cup.entrants.contains(&l) {
                cup.entrants.push(l);
                cup.league_clubs.push(l);
            }
        }
    }
    true
}

/// The cup that takes a cup's preliminary losers, while its group stage is
/// not drawn yet.
fn below(world: &World, career: &Career, f: &Format) -> Option<usize> {
    if f.drops_to.is_empty() {
        return None;
    }
    career.season.euro.iter().position(|c| !c.league_drawn && format_at(world, c.competition_id).is_some_and(|x| x.key == f.drops_to))
}

fn step_groups(world: &World, career: &mut Career, ci: usize, f: &'static Format) -> bool {
    let cup = career.season.euro[ci].clone();
    let comp = cup.competition_id;
    if cup.league_drawn || f.shape == Shape::Knockout || cup.qualifying.iter().any(|r| !r.done) {
        return false;
    }
    // Clubs still to come down from the cup above.
    let waiting = career
        .season
        .euro
        .iter()
        .any(|c| format_at(world, c.competition_id).is_some_and(|x| x.drops_to == f.key) && c.qualifying.iter().any(|r| !r.done));
    if waiting {
        return false;
    }
    if f.key == WORLD && career.date < Date::new(career.season.year, 12, 5) {
        return false;
    }
    let mut rng = draw_rng(career, comp, "groups");
    let last = holder(world, Some(career), f.key);
    let mut ranked = cup.league_clubs.clone();
    ranked.sort_by(|a, b| {
        let own = |c: &Id| Some(*c) == last;
        own(b).cmp(&own(a)).then(euro::club_coefficient(world, career, *b).total_cmp(&euro::club_coefficient(world, career, *a))).then(a.cmp(b))
    });
    let mut groups: Vec<super::euro::CupGroup> = Vec::new();
    let mut days: Vec<Vec<(Id, Id)>> = vec![Vec::new(); cup.league_dates.len()];
    let mut pots: Vec<Vec<Id>> = Vec::new();
    match f.shape {
        Shape::Groups | Shape::GroupsOnce => {
            for (zi, (zone, _, size)) in f.zones.iter().enumerate() {
                let clubs: Vec<Id> = ranked.iter().copied().filter(|c| f.key == WORLD || zone_of(f, world.club_nation(*c)) == Some(zi)).take(*size).collect();
                let n = clubs.len() / 4;
                if n == 0 {
                    continue;
                }
                let here: Vec<Vec<Id>> = clubs.chunks(n).take(4).map(|p| p.to_vec()).collect();
                for g in draw_groups(world, &here, f.key == WORLD, &mut rng) {
                    groups.push(super::euro::CupGroup { name: format!("Group {}", letter(groups.len())), zone: zone.to_string(), clubs: g });
                }
                if pots.is_empty() {
                    pots = here;
                } else {
                    for (p, h) in pots.iter_mut().zip(here) {
                        p.extend(h);
                    }
                }
            }
            for g in &groups {
                for (day, games) in days.iter_mut().zip(group_days(&g.clubs)) {
                    day.extend(games);
                }
            }
        }
        Shape::League => {
            for (zi, (zone, _, size)) in f.zones.iter().enumerate() {
                let clubs: Vec<Id> = ranked.iter().copied().filter(|c| zone_of(f, world.club_nation(*c)) == Some(zi)).take(*size).collect();
                if clubs.len() < 12 {
                    continue;
                }
                let here: Vec<Vec<Id>> = clubs.chunks(clubs.len() / 4).take(4).map(|p| p.to_vec()).collect();
                let Some(plan) = league_plan(world, &clubs, &here, days.len(), &mut rng) else { continue };
                for (day, games) in days.iter_mut().zip(plan) {
                    day.extend(games);
                }
                groups.push(super::euro::CupGroup { name: format!("{zone} table"), zone: zone.to_string(), clubs });
                if pots.is_empty() {
                    pots = here;
                } else {
                    for (p, h) in pots.iter_mut().zip(here) {
                        p.extend(h);
                    }
                }
            }
        }
        _ => {
            let side = |zi: usize| -> Vec<Id> { ranked.iter().copied().filter(|c| zone_of(f, world.club_nation(*c)) == Some(zi)).take(f.zones[zi].2).collect() };
            let (a, mut b) = (side(0), side(1));
            let n = a.len().min(b.len());
            rng.shuffle(&mut b);
            for (d, day) in days.iter_mut().enumerate() {
                for i in 0..n {
                    let (x, y) = (a[i], b[(i + d) % n]);
                    day.push(if (i + d) % 2 == 0 { (x, y) } else { (y, x) });
                }
            }
            for (zi, clubs) in [a, b].into_iter().enumerate() {
                groups.push(super::euro::CupGroup { name: format!("{} table", f.zones[zi].0), zone: f.zones[zi].0.to_string(), clubs });
            }
        }
    }
    let grounds = if f.key == WORLD { world_grounds(world, &cup.host) } else { Vec::new() };
    let what = if matches!(f.shape, Shape::Groups | Shape::GroupsOnce) { "Group stage" } else { "League stage" };
    for (d, games) in days.iter().enumerate() {
        for (i, &(h, a)) in games.iter().enumerate() {
            let venue = (!grounds.is_empty()).then(|| grounds[(i + d) % grounds.len()].clone());
            euro::add_fixture(career, comp, LEAGUE_ROUND + d as u16, format!("{what}, matchday {}", d + 1), cup.league_dates[d], h, a, 0, false, venue);
        }
    }
    let clubs: Vec<Id> = groups.iter().flat_map(|g| g.clubs.iter().copied()).collect();
    let st = &mut career.season.euro[ci];
    st.league_clubs = clubs.clone();
    st.size = clubs.len();
    st.pots = if f.shape == Shape::Cross { Vec::new() } else { pots };
    st.groups = groups.clone();
    st.league_drawn = true;
    for &c in &clubs {
        if !st.entrants.contains(&c) {
            st.entrants.push(c);
        }
    }
    for &c in &clubs {
        euro::pay(world, career, c, f.prize.participation, "group stage");
    }
    let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    let comp_name = world.competition(comp).map(|c| c.name.clone()).unwrap_or_default();
    let user = career.club_id;
    if clubs.contains(&user) {
        let lines: Vec<String> = days
            .iter()
            .enumerate()
            .filter_map(|(d, games)| {
                let &(h, a) = games.iter().find(|g| g.0 == user || g.1 == user)?;
                let (opp, side) = if h == user { (a, "home") } else { (h, "away") };
                let side = if f.key == WORLD { "neutral ground" } else { side };
                Some(format!("Matchday {} ({}): {} ({side})", d + 1, cup.league_dates[d], name(opp)))
            })
            .collect();
        let place = groups.iter().find(|g| g.clubs.contains(&user)).map(|g| g.name.clone()).unwrap_or_default();
        career.message("Competitions", &format!("{comp_name} draw"), format!("{} are in the {place}:\n{}", name(user), lines.join("\n")));
    }
    let heads: Vec<String> = groups
        .iter()
        .map(|g| match f.shape {
            Shape::Groups | Shape::GroupsOnce => format!("{}: {}", g.name, g.clubs.iter().map(|&c| name(c)).collect::<Vec<_>>().join(", ")),
            _ => format!("{}: {} clubs, led by {}", g.name, g.clubs.len(), g.clubs.first().map(|&c| name(c)).unwrap_or_default()),
        })
        .collect();
    news::draw(career, format!("{comp_name} draw made"), format!("{}.", heads.join("; ")), clubs);
    true
}

/// Six matchdays for a group of four (three when they meet once).
fn group_days(g: &[Id]) -> Vec<Vec<(Id, Id)>> {
    let [a, b, c, d] = g else { return Vec::new() };
    let (a, b, c, d) = (*a, *b, *c, *d);
    vec![vec![(a, b), (c, d)], vec![(b, c), (d, a)], vec![(a, c), (b, d)], vec![(c, a), (d, b)], vec![(b, a), (d, c)], vec![(c, b), (a, d)]]
}

/// Draws one club from every pot into each group, clubs of one country
/// apart. With `world`, clubs of one continent apart as well (two from
/// Europe at most).
fn draw_groups(world: &World, pots: &[Vec<Id>], whole_world: bool, rng: &mut Rng) -> Vec<Vec<Id>> {
    let n = pots.first().map(Vec::len).unwrap_or(0);
    let clash = |g: &[Id], c: Id| -> usize {
        let nation = world.club_nation(c);
        let same = g.iter().filter(|x| world.club_nation(**x) == nation).count();
        if !whole_world {
            return same;
        }
        let continent = continent_of(world, nation);
        let there = g.iter().filter(|x| continent_of(world, world.club_nation(**x)) == continent).count();
        let limit = if continent == Continent::Europe { 2 } else { 1 };
        10 * same + (there + 1).saturating_sub(limit)
    };
    let mut best: Option<(usize, Vec<Vec<Id>>)> = None;
    for _ in 0..2_000 {
        let mut groups: Vec<Vec<Id>> = vec![Vec::new(); n];
        let mut bad = 0;
        for (pi, pot) in pots.iter().enumerate() {
            let mut p = pot.clone();
            // The first club of pot 1 (the holders) heads group A.
            if pi == 0 {
                rng.shuffle(&mut p[1..]);
            } else {
                rng.shuffle(&mut p);
            }
            for (g, c) in groups.iter_mut().zip(p) {
                bad += clash(g, c);
                g.push(c);
            }
        }
        if best.as_ref().is_none_or(|(b, _)| bad < *b) {
            best = Some((bad, groups));
        }
        if bad == 0 {
            break;
        }
    }
    best.map(|b| b.1).unwrap_or_default()
}

/// Matchdays of a table where everyone meets two clubs from each of four
/// pots; when no such draw fits, plain rounds of a round robin.
fn league_plan(world: &World, clubs: &[Id], pots: &[Vec<Id>], days: usize, rng: &mut Rng) -> Option<Vec<Vec<(Id, Id)>>> {
    if days == euro::MATCHDAYS && pots.iter().all(|p| p.len() == pots[0].len() && p.len() >= 3) {
        for (strict, tries) in [(2u8, 60), (1, 60), (0, 30)] {
            for _ in 0..tries {
                if let Some(games) = euro::league_pairings(world, pots, rng, strict) {
                    if let Some(plan) = euro::matchdays(clubs, &games, days, rng) {
                        return Some(plan);
                    }
                }
            }
        }
    }
    let rounds = super::calendar::round_robin(clubs, rng);
    (rounds.len() >= days).then(|| rounds.into_iter().take(days).collect())
}

/// One group's table (or one zone's).
pub fn group_table(career: &Career, cup: &EuroCup, g: usize) -> Vec<TableRow> {
    let Some(group) = cup.groups.get(g) else { return Vec::new() };
    let played = career.season.fixtures.iter().filter(|f| {
        f.competition_id == cup.competition_id && Stage::of_round(f.round) == Stage::League && f.result.is_some() && (group.clubs.contains(&f.home) || group.clubs.contains(&f.away))
    });
    super::table_from(played, &group.clubs)
}

fn better(a: &TableRow, b: &TableRow) -> std::cmp::Ordering {
    let gd = |r: &TableRow| i32::from(r.goals_for) - i32::from(r.goals_against);
    b.points.cmp(&a.points).then(gd(b).cmp(&gd(a))).then(b.goals_for.cmp(&a.goals_for)).then(a.club_id.cmp(&b.club_id))
}

/// Settles the tables once the last group match is played: the final order
/// of every group, and one order of all clubs (winners first).
fn step_table(world: &World, career: &mut Career, ci: usize, f: &'static Format) -> bool {
    let cup = career.season.euro[ci].clone();
    if !cup.league_drawn || !cup.standings.is_empty() || cup.groups.is_empty() {
        return false;
    }
    let comp = cup.competition_id;
    if career.season.fixtures.iter().any(|x| x.competition_id == comp && Stage::of_round(x.round) == Stage::League && x.result.is_none()) {
        return false;
    }
    let tables: Vec<Vec<TableRow>> = (0..cup.groups.len()).map(|g| group_table(career, &cup, g)).collect();
    let depth = tables.iter().map(Vec::len).max().unwrap_or(0);
    let mut order: Vec<Id> = Vec::new();
    for place in 0..depth {
        let mut rows: Vec<&TableRow> = tables.iter().filter_map(|t| t.get(place)).collect();
        rows.sort_by(|a, b| better(a, b));
        order.extend(rows.iter().map(|r| r.club_id));
    }
    let through: usize = if matches!(f.shape, Shape::Groups | Shape::GroupsOnce) { 2 } else if f.shape == Shape::League { 8 } else { 4 };
    let st = &mut career.season.euro[ci];
    st.standings = order;
    for (g, t) in st.groups.iter_mut().zip(&tables) {
        g.clubs = t.iter().map(|r| r.club_id).collect();
    }
    let user = career.club_id;
    if let Some((g, pos)) = tables.iter().enumerate().find_map(|(g, t)| t.iter().position(|r| r.club_id == user).map(|p| (g, p))) {
        let what = if pos < through {
            "go through to the knockouts"
        } else if pos == 2 && f.key == LIBERTADORES {
            "go into the Sudamericana knockout play-offs"
        } else {
            "are out"
        };
        let name = world.club(user).map(|c| c.name.clone()).unwrap_or_default();
        let comp_name = world.competition(comp).map(|c| c.name.clone()).unwrap_or_default();
        career.message("Competitions", &format!("{comp_name}: tables final"), format!("{name} finished {} in {} and {what}.", super::ordinal(pos as u8 + 1), cup.groups[g].name));
    }
    true
}

/// Pairs winners with runners-up of other groups; clubs of one country are
/// kept apart when that leaves no group clash.
fn cross_draw(world: &World, tops: &[Id], others: &[Id], same_group: &dyn Fn(Id, Id) -> bool, rng: &mut Rng) -> Vec<Id> {
    let mut best: Option<(usize, Vec<Id>)> = None;
    for _ in 0..500 {
        let mut o = others.to_vec();
        rng.shuffle(&mut o);
        let bad: usize = tops
            .iter()
            .zip(&o)
            .map(|(&a, &b)| if same_group(a, b) { 100 } else { usize::from(world.club_nation(a) == world.club_nation(b)) })
            .sum();
        if best.as_ref().is_none_or(|(b, _)| bad < *b) {
            best = Some((bad, o));
        }
        if bad == 0 {
            break;
        }
    }
    best.map(|b| b.1).unwrap_or_default()
}

/// Seeds in bracket order, so that the best two can only meet at the end.
fn bracket_order(n: usize) -> &'static [usize] {
    match n {
        8 => &[0, 7, 3, 4, 1, 6, 2, 5],
        4 => &[0, 3, 1, 2],
        2 => &[0, 1],
        _ => &[0],
    }
}

/// The ties of the first knockout round, (first at home, second at home),
/// and the clubs that wait for its winners. None while something it needs
/// is still being played.
fn first_ties(world: &World, career: &Career, cup: &EuroCup, f: &Format, rng: &mut Rng) -> Option<(Vec<(Id, Id)>, Vec<Id>)> {
    if f.level == 0 {
        let e = &cup.knockout[0].entrants;
        // The holders of the senior cup are at home in the second leg.
        return (e.len() == 2).then(|| (vec![(e[1], e[0])], Vec::new()));
    }
    if f.shape == Shape::Knockout {
        return round_one(world, career, cup, rng);
    }
    if cup.standings.is_empty() {
        return None;
    }
    let group_of = |c: Id| cup.groups.iter().position(|g| g.clubs.contains(&c));
    let same_group = |a: Id, b: Id| group_of(a) == group_of(b);
    let at = |g: usize, place: usize| cup.groups[g].clubs[place];
    let n = cup.groups.len();
    Some(match f.key {
        WORLD => {
            let pairs = [(0, 1), (2, 3), (4, 5), (6, 7)];
            let mut ties: Vec<(Id, Id)> = pairs.iter().map(|&(x, y)| (at(x, 0), at(y, 1))).collect();
            ties.extend(pairs.iter().map(|&(x, y)| (at(y, 0), at(x, 1))));
            (ties, Vec::new())
        }
        ELITE => {
            // Within a zone: 1st v 8th, 4th v 5th, 2nd v 7th, 3rd v 6th.
            let ties = (0..n).flat_map(|g| [(0, 7), (3, 4), (1, 6), (2, 5)].map(|(a, b)| (at(g, b), at(g, a)))).collect();
            (ties, Vec::new())
        }
        LEAGUES_CUP => {
            let ties = vec![(at(0, 0), at(1, 3)), (at(1, 1), at(0, 2)), (at(1, 0), at(0, 3)), (at(0, 1), at(1, 2))];
            (ties, Vec::new())
        }
        SUDAMERICANA => {
            let winners: Vec<Id> = cup.standings[..n].to_vec();
            let second: Vec<Id> = cup.standings[n..2 * n].to_vec();
            let upper = career.season.euro.iter().find(|c| format_at(world, c.competition_id).is_some_and(|x| x.key == LIBERTADORES));
            let third: Vec<Id> = match upper {
                Some(u) if u.standings.is_empty() => return None,
                Some(u) => u.groups.iter().filter_map(|g| g.clubs.get(2).copied()).collect(),
                None => cup.standings[2 * n..3 * n].to_vec(),
            };
            let drawn = cross_draw(world, &second, &third, &same_group, rng);
            // The runners-up are at home in the second leg.
            let ties: Vec<(Id, Id)> = second.iter().zip(drawn).map(|(&s, t)| (t, s)).collect();
            (ties, bracket_order(n).iter().map(|&i| winners[i]).collect())
        }
        _ if f.zones.len() == 2 => {
            // Two groups a zone: winners of one against runners-up of the
            // other. The zones stay apart.
            let ties = (0..n / 2).flat_map(|z| [(at(2 * z + 1, 1), at(2 * z, 0)), (at(2 * z, 1), at(2 * z + 1, 0))]).collect();
            (ties, Vec::new())
        }
        _ => {
            let winners: Vec<Id> = cup.standings[..n].to_vec();
            let second: Vec<Id> = cup.standings[n..2 * n].to_vec();
            let drawn = cross_draw(world, &winners, &second, &same_group, rng);
            (bracket_order(n).iter().map(|&i| (drawn[i], winners[i])).collect(), Vec::new())
        }
    })
}

/// The Champions Cup's round one: every club but the country champions,
/// the Leagues Cup winners and, if a place is left, the best-ranked club.
fn round_one(world: &World, career: &Career, cup: &EuroCup, rng: &mut Rng) -> Option<(Vec<(Id, Id)>, Vec<Id>)> {
    // Drawn in December, after the Leagues Cup.
    if career.date < Date::new(career.season.year, 12, 10) {
        return None;
    }
    let mut byes = cup.knockout[0].byes.clone();
    let mut rest = cup.knockout[0].entrants.clone();
    let strength = |c: Id| euro::club_coefficient(world, career, c);
    rest.sort_by(|a, b| strength(*b).total_cmp(&strength(*a)).then(a.cmp(b)));
    let total = byes.len() + rest.len();
    let ties = total.saturating_sub(16);
    let free = total.saturating_sub(2 * ties);
    let leagues = career.season.euro.iter().find(|c| format_at(world, c.competition_id).is_some_and(|x| x.key == LEAGUES_CUP)).and_then(|c| c.winner);
    if let Some(w) = leagues.filter(|w| !byes.contains(w) && byes.len() < free) {
        match rest.iter().position(|&c| c == w) {
            Some(i) => {
                rest.remove(i);
                byes.push(w);
            }
            // Not entered by its league place: it takes the place of its
            // country's lowest club.
            None => {
                if let Some(i) = rest.iter().rposition(|&c| world.club_nation(c) == world.club_nation(w)) {
                    rest.remove(i);
                    byes.push(w);
                }
            }
        }
    }
    while byes.len() < free && !rest.is_empty() {
        byes.push(rest.remove(0));
    }
    let half = rest.len() / 2;
    let (top, low) = rest.split_at(half);
    let drawn = cross_draw(world, top, low, &|_, _| false, rng);
    Some((top.iter().zip(drawn).map(|(&a, b)| (b, a)).collect(), byes))
}

fn step_knockout(world: &World, career: &mut Career, ci: usize, f: &'static Format) -> bool {
    let cup = career.season.euro[ci].clone();
    let comp = cup.competition_id;
    let Some(ri) = cup.knockout.iter().position(|r| !r.done) else { return false };
    let round = &cup.knockout[ri];
    if round.drawn {
        let results: Option<Vec<Id>> = round.ties.iter().map(|&t| euro::tie_winner(career, comp, round, t)).collect();
        let Some(won) = results else { return false };
        let losers: Vec<Id> = round.ties.iter().zip(&won).map(|(&(a, b), &w)| if w == a { b } else { a }).collect();
        let st = &mut career.season.euro[ci];
        let r = &mut st.knockout[ri];
        r.winners = won.clone();
        r.losers = losers.clone();
        r.done = true;
        if round.stage == Stage::Final {
            st.winner = won.first().copied();
            st.runner_up = losers.first().copied();
            if let Some(&w) = won.first() {
                euro::pay(world, career, w, f.prize.winner, "winners");
            }
        }
        return true;
    }
    let mut rng = draw_rng(career, comp, &format!("{:?}", round.stage));
    // The better record: the final order of the tables, or the ranking.
    let rank = |c: Id| -> (usize, i64) {
        let place = cup.standings.iter().position(|&x| x == c).unwrap_or(usize::MAX);
        (place, -(f64::from(euro::club_coefficient(world, career, c)) * 1000.0) as i64)
    };
    let ordered = |a: Id, b: Id| if rank(a) <= rank(b) { (b, a) } else { (a, b) };
    let (mut ties, byes) = if ri == 0 {
        let Some(first) = first_ties(world, career, &cup, f, &mut rng) else { return false };
        first
    } else {
        let prev = &cup.knockout[ri - 1];
        let ties = if !prev.byes.is_empty() && f.shape == Shape::Knockout {
            // Eight seeds (the clubs that waited first) against the rest.
            let mut all: Vec<Id> = prev.winners.clone();
            all.sort_by_key(|&c| rank(c));
            let mut field = prev.byes.clone();
            field.sort_by_key(|&c| rank(c));
            field.extend(all);
            let (top, low) = field.split_at(field.len() / 2);
            let drawn = cross_draw(world, top, low, &|_, _| false, &mut rng);
            bracket_order(top.len()).iter().map(|&i| (drawn[i], top[i])).collect()
        } else if !prev.byes.is_empty() {
            // Group winners against the play-off winners.
            let drawn = cross_draw(world, &prev.byes, &prev.winners, &|_, _| false, &mut rng);
            prev.byes.iter().zip(drawn).map(|(&a, b)| (b, a)).collect()
        } else if f.key == ELITE && round.stage == Stage::Quarter {
            // West meets East from here on.
            let (west, east) = prev.winners.split_at(prev.winners.len() / 2);
            let mut e = east.to_vec();
            rng.shuffle(&mut e);
            west.iter().zip(e).map(|(&a, b)| (a, b)).collect()
        } else {
            prev.winners.chunks_exact(2).map(|c| ordered(c[0], c[1])).collect()
        };
        (ties, Vec::new())
    };
    // One match at the better club: that club is the home side.
    if round.at_home {
        for t in ties.iter_mut() {
            let (low, high) = ordered(t.0, t.1);
            *t = (high, low);
        }
    }
    let st = &mut career.season.euro[ci];
    let r = &mut st.knockout[ri];
    r.entrants = ties.iter().flat_map(|&(a, b)| [a, b]).collect();
    r.ties = ties;
    r.byes = byes;
    r.drawn = true;
    let r = r.clone();
    // Clubs that came in from another cup.
    for &c in &r.entrants {
        if !st.entrants.contains(&c) {
            st.entrants.push(c);
        }
    }
    for &c in &r.byes {
        if !st.entrants.contains(&c) {
            st.entrants.push(c);
        }
    }
    if f.key == WORLD {
        let grounds = world_grounds(world, &cup.host);
        for (i, &(a, b)) in r.ties.iter().enumerate() {
            euro::add_fixture(career, comp, r.stage.round(), r.title(), r.dates[0], a, b, 0, true, Some(grounds[i % grounds.len()].clone()));
        }
    } else {
        euro::add_ties(career, comp, &r, &cup.host, world);
    }
    euro::announce(world, career, comp, &r);
    let bonus = match r.stage {
        Stage::KnockoutPlayoff => f.prize.playoff,
        Stage::Last16 => f.prize.last16,
        Stage::Quarter => f.prize.quarter,
        Stage::Semi => f.prize.semi,
        _ => f.prize.final_,
    };
    for &c in &r.entrants {
        euro::pay(world, career, c, bonus, "knockouts");
    }
    true
}

/// Whether a club is still in one of these cups.
pub(super) fn still_in(career: &Career, cup: &EuroCup, club: Id) -> bool {
    if cup.winner.is_some() || !cup.entrants.contains(&club) {
        return false;
    }
    let comp = cup.competition_id;
    if career.season.fixtures.iter().any(|f| f.competition_id == comp && f.result.is_none() && (f.home == club || f.away == club)) {
        return true;
    }
    if cup.qualifying.iter().any(|r| !r.done && r.entrants.contains(&club)) {
        return true;
    }
    match cup.knockout.iter().rposition(|r| r.drawn) {
        Some(ri) => {
            let r = &cup.knockout[ri];
            r.winners.contains(&club) || r.byes.contains(&club) || (!r.done && r.entrants.contains(&club))
        }
        None if cup.groups.is_empty() => cup.league_clubs.contains(&club) || cup.knockout.first().is_some_and(|r| r.entrants.contains(&club) || r.byes.contains(&club)),
        None if cup.standings.is_empty() => cup.league_clubs.contains(&club),
        None => cup.groups.iter().any(|g| g.clubs.iter().take(2).any(|&c| c == club)),
    }
}

// ------------------------------------------------------------ the Club World Cup

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Continent {
    Europe,
    SouthAmerica,
    Asia,
    Africa,
    NorthAmerica,
    Oceania,
}

/// Clubs each continent sends; the host country has one more.
const WORLD_PLACES: [(Continent, usize); 6] = [
    (Continent::Europe, 12),
    (Continent::SouthAmerica, 6),
    (Continent::Asia, 4),
    (Continent::Africa, 4),
    (Continent::NorthAmerica, 4),
    (Continent::Oceania, 1),
];

/// Countries that may stage the Club World Cup.
const WORLD_HOSTS: [&str; 7] = ["BRA", "ESP", "USA", "MEX", "AUS", "GER", "ENG"];

/// The continent whose club cups a country's clubs play in.
fn continent_of(world: &World, nation: &str) -> Continent {
    if SOUTH_AMERICA.contains(&nation) {
        return Continent::SouthAmerica;
    }
    if ASIA.contains(&nation) {
        return Continent::Asia;
    }
    if AFRICA.contains(&nation) {
        return Continent::Africa;
    }
    if NORTH_AMERICA.contains(&nation) {
        return Continent::NorthAmerica;
    }
    let oceania = nation == "NZL" || world.nations.iter().find(|n| n.code == nation).is_some_and(|n| ["FIJ", "NCL", "PNG", "SOL", "TAH", "VAN"].contains(&n.code.as_str()));
    if oceania {
        Continent::Oceania
    } else {
        Continent::Europe
    }
}

/// Whether the season that starts in `year` ends with a Club World Cup.
pub fn world_cup_season(year: i32) -> bool {
    (year + 1).rem_euclid(4) == 1
}

fn world_grounds(world: &World, host: &str) -> Vec<String> {
    super::intl::comps::host_grounds(world, WORLD, &[host.to_string()]).into_iter().map(|g| g.name).collect()
}

/// The senior cup of a continent.
fn senior_cup(world: &World, c: Continent) -> Option<&Competition> {
    let key = match c {
        Continent::Europe => return world.competitions.iter().filter(|c| european(c)).min_by_key(|c| (c.level, c.id)),
        Continent::SouthAmerica => LIBERTADORES,
        Continent::Asia => ELITE,
        Continent::Africa => CAF_CHAMPIONS,
        Continent::NorthAmerica => CHAMPIONS_CUP,
        Continent::Oceania => "ofc_cl",
    };
    world.competitions.iter().find(|c| c.key == key)
}

/// Winners of a senior cup in the four years before the summer of `year`,
/// latest first: the career's own seasons, and the world's history before.
fn recent_champions(world: &World, career: &Career, c: Continent, year: i32) -> Vec<Id> {
    let Some(comp) = senior_cup(world, c).map(|c| c.id) else { return Vec::new() };
    let first = career.history.first().map(|h| h.year).unwrap_or(career.season.year);
    let mut won: Vec<(i32, Id)> = career.history.iter().filter_map(|h| h.cup_winners.iter().find(|(c, _)| *c == comp).map(|(_, w)| (h.year + 1, *w))).collect();
    // The world's history gives the year a season started in, or for the
    // American cups the year itself.
    let shift = if matches!(c, Continent::SouthAmerica | Continent::NorthAmerica | Continent::Oceania) { 0 } else { 1 };
    if let Some(past) = world.competition_history.get(&comp) {
        won.extend(past.iter().filter(|y| y.year + shift <= first).filter_map(|y| y.winner_id.map(|w| (y.year + shift, w))));
    }
    won.retain(|(y, w)| (year - 4..year).contains(y) && world.club(*w).is_some());
    won.sort_by_key(|(y, _)| -*y);
    let mut out: Vec<Id> = Vec::new();
    for (_, w) in won {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// The 32 clubs of the Club World Cup in the summer of `year`: champions of
/// the four seasons before, then the best-ranked clubs, two a country at
/// most (champions apart), and one club of the host country. Empty when the
/// world cannot fill it.
pub fn world_field(world: &World, career: &Career, year: i32, host: &str) -> Vec<Id> {
    let mut by: BTreeMap<Continent, Vec<(f32, Id)>> = BTreeMap::new();
    for c in world.clubs.iter().filter(|c| c.tier == 1 && !world.is_reserve_club(c.id) && top_division(world, &c.nation).is_some()) {
        by.entry(continent_of(world, &c.nation)).or_default().push((euro::club_coefficient(world, career, c.id), c.id));
    }
    let mut out: Vec<Id> = Vec::new();
    let mut spare = 0;
    for (continent, places) in WORLD_PLACES {
        let mut ranked = by.remove(&continent).unwrap_or_default();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut picks: Vec<Id> = recent_champions(world, career, continent, year);
        picks.truncate(places);
        for (_, c) in &ranked {
            if picks.len() >= places {
                break;
            }
            let same = picks.iter().filter(|p| world.club_nation(**p) == world.club_nation(*c)).count();
            if !picks.contains(c) && same < 2 {
                picks.push(*c);
            }
        }
        spare += places - picks.len();
        out.extend(picks);
    }
    // The host's place: its last champions, or the next of its league.
    let table: Vec<Id> = top_division(world, host)
        .map(|t| {
            let last = career.history.last();
            let mut v: Vec<(u8, Id)> = last.map(|h| h.positions.iter().filter(|(_, p)| p.0 == t).map(|(&c, p)| (p.1, c)).collect()).unwrap_or_default();
            v.sort_unstable();
            v.into_iter().map(|x| x.1).collect()
        })
        .unwrap_or_default();
    let best = |out: &[Id]| world.clubs.iter().filter(|c| c.tier == 1 && c.nation == host && !out.contains(&c.id)).max_by_key(|c| c.reputation).map(|c| c.id);
    if let Some(c) = table.into_iter().find(|c| !out.contains(c)).or_else(|| best(&out)) {
        out.push(c);
    }
    if spare > 0 || out.len() != 32 {
        return Vec::new();
    }
    out
}

/// Adds the Club World Cup to a season that ends with one.
pub(super) fn start_world(world: &World, career: &mut Career, dates: &SeasonDates) {
    if !world_cup_season(dates.year) {
        return;
    }
    let Some(comp) = world.competitions.iter().find(|c| c.key == WORLD && c.is_continental()) else { return };
    let year = dates.year + 1;
    let hosts: Vec<&str> = WORLD_HOSTS.iter().copied().filter(|h| top_division(world, h).is_some()).collect();
    if hosts.is_empty() {
        return;
    }
    let host = *career.rng(&format!("club-world-cup-host-{year}")).pick(&hosts);
    let field = world_field(world, career, year, host);
    if field.is_empty() {
        return;
    }
    // Clear of the national teams' June matches, over before 1 July.
    let intl = dates.windows.iter().map(|w| w[1]).filter(|d| d.year == year).max();
    let mut first = Date::new(year, 6, 12);
    if let Some(d) = intl {
        first = first.max(d.add_days(2));
    }
    let day = |n: i64| first.add_days(n);
    let f = format_of(WORLD).expect("the Club World Cup has a format");
    let knockout = f.knockout.iter().zip([9, 12, 15, 18]).map(|(&(s, _), n)| Round::new(s, Path::Main, vec![day(n)])).collect();
    let user = career.club_id;
    let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    let list: Vec<String> = field.iter().map(|&c| name(c)).collect();
    let (comp_id, comp_name) = (comp.id, comp.name.clone());
    if field.contains(&user) {
        career.message(
            "Competitions",
            &format!("{comp_name} {year}"),
            format!("{} are one of the 32 clubs at the {comp_name} in {} from {first}. The groups are drawn in December.", name(user), world.nation_name(host)),
        );
    }
    news::draw(career, format!("The 32 clubs for the {comp_name} {year}"), format!("The {comp_name} is in {} from {first}: {}.", world.nation_name(host), list.join(", ")), field.clone());
    career.season.euro.push(EuroCup {
        competition_id: comp_id,
        level: f.level,
        size: 32,
        qualifying: Vec::new(),
        league_clubs: field.clone(),
        pots: Vec::new(),
        league_dates: vec![day(0), day(3), day(6)],
        league_drawn: false,
        standings: Vec::new(),
        knockout,
        bracket: Vec::new(),
        host: host.to_string(),
        entrants: field,
        winner: None,
        runner_up: None,
        region: f.region.to_string(),
        groups: Vec::new(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::calendar::FixtureResult;
    use crate::career::Seat;
    use crate::{generate, Pack};

    /// A generated world with twenty clubs in every country the other
    /// continents' cups need, and the cups themselves.
    fn whole_world() -> World {
        let mut world = generate(&Pack::standard(), 11);
        let cup = world.competitions.iter().find(|c| c.is_continental()).unwrap().clone();
        let league = world.competitions.iter().find(|c| c.kind == CompetitionKind::League && c.tier == Some(1)).unwrap().clone();
        let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().clone();
        let mut next_comp = world.competitions.iter().map(|c| c.id).max().unwrap() + 1;
        let mut next_club = world.clubs.iter().map(|c| c.id).max().unwrap() + 1;
        let codes: Vec<&str> = [SOUTH_AMERICA, ASIA, AFRICA, NORTH_AMERICA, &["NZL"]].concat();
        for (n, code) in codes.iter().enumerate() {
            world.clubs.retain(|c| c.nation != *code);
            world.competitions.retain(|c| c.nation != *code);
            let ids: Vec<Id> = (next_club..next_club + 20).collect();
            next_club += 20;
            for (i, &id) in ids.iter().enumerate() {
                let mut c = club.clone();
                (c.id, c.name, c.nation) = (id, format!("{code} {}", i + 1), code.to_string());
                (c.owner_id, c.competition_id) = (0, next_comp);
                c.reputation = 80 - i as u8 - (n % 5) as u8;
                world.clubs.push(c);
            }
            let mut l = league.clone();
            (l.id, l.key, l.nation, l.club_ids) = (next_comp, format!("{}_1", code.to_lowercase()), code.to_string(), ids);
            next_comp += 1;
            world.competitions.push(l);
        }
        for f in FORMATS.iter().filter(|f| f.key != WORLD) {
            let mut c = cup.clone();
            (c.id, c.key, c.name, c.level) = (next_comp, f.key.into(), f.key.into(), f.level);
            c.cup_style = None;
            next_comp += 1;
            world.competitions.push(c);
        }
        world
    }

    fn result(home_goals: u8, away_goals: u8, penalties: Option<(u8, u8)>) -> FixtureResult {
        FixtureResult {
            home_goals,
            away_goals,
            extra_time: penalties.is_some(),
            penalties,
            goals: Vec::new(),
            attendance: 0,
            away_attendance: 0,
            stats: None,
            players: Vec::new(),
            events: Vec::new(),
            formations: None,
        }
    }

    /// Plays only the continental cups of a season, results drawn at random.
    fn paper_season(world: &World, career: &mut Career) {
        let mut rng = Rng::new(5);
        let end = Date::new(career.season.year + 1, 7, 1);
        while career.date < end {
            euro::run(world, career);
            let today = career.date;
            let cups: BTreeSet<Id> = career.season.euro.iter().map(|c| c.competition_id).collect();
            let due: Vec<usize> = (0..career.season.fixtures.len()).filter(|&i| cups.contains(&career.season.fixtures[i].competition_id) && career.season.fixtures[i].date == today).collect();
            for i in due {
                let (h, a) = (rng.range_u32(0, 3) as u8, rng.range_u32(0, 2) as u8);
                let f = &career.season.fixtures[i];
                let level = match f.leg {
                    2 => {
                        let first = f.first_leg(&career.season.fixtures).unwrap().result.clone().unwrap();
                        h + first.away_goals == a + first.home_goals
                    }
                    _ => h == a,
                };
                let penalties = (f.knockout && level).then(|| if rng.chance(0.5) { (4, 3) } else { (3, 4) });
                career.season.fixtures[i].result = Some(result(h, a, penalties));
            }
            euro::run(world, career);
            career.pending_prizes.clear();
            career.date = today.add_days(1);
        }
    }

    fn check_season(world: &World, career: &Career) {
        for cup in &career.season.euro {
            let name = &world.competition(cup.competition_id).unwrap().key;
            assert!(cup.winner.is_some(), "{name}: no winner");
            for r in cup.knockout.iter().filter(|r| r.drawn) {
                let clubs: BTreeSet<Id> = r.ties.iter().flat_map(|t| [t.0, t.1]).collect();
                assert_eq!(clubs.len(), 2 * r.ties.len(), "{name} {:?}: a club twice", r.stage);
            }
        }
        // Two clear days between any two continental matches of a club.
        let cups: BTreeSet<Id> = career.season.euro.iter().map(|c| c.competition_id).collect();
        let mut days: BTreeMap<Id, Vec<(Date, Id)>> = BTreeMap::new();
        for f in career.season.fixtures.iter().filter(|f| cups.contains(&f.competition_id)) {
            assert!(f.result.is_some(), "unplayed: {f:?}");
            days.entry(f.home).or_default().push((f.date, f.competition_id));
            days.entry(f.away).or_default().push((f.date, f.competition_id));
        }
        for (club, d) in days.iter_mut() {
            d.sort_unstable();
            for w in d.windows(2) {
                assert!(w[0].0.days_until(w[1].0) >= 2, "{club}: {w:?}");
            }
        }
    }

    #[test]
    fn every_cup_runs_to_a_winner() {
        let mut world = whole_world();
        // Eleven cups and the Club World Cup.
        assert_eq!(activate(&mut world), FORMATS.len());
        assert_eq!(activate(&mut world), 0, "a second pass changes nothing");
        let club = world.clubs[0].id;
        let mut career = crate::career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
        let find = |career: &Career, world: &World, key: &str| career.season.euro.iter().find(|c| world.competition(c.competition_id).unwrap().key == key).cloned();
        for f in FORMATS.iter().filter(|f| f.level > 0 && f.key != WORLD) {
            assert!(find(&career, &world, f.key).is_some(), "{} is not played", f.key);
        }
        assert!(find(&career, &world, WORLD).is_none(), "no Club World Cup in 2027");
        paper_season(&world, &mut career);
        check_season(&world, &career);
        for (key, clubs, groups) in [(LIBERTADORES, 32, 8), (SUDAMERICANA, 32, 8), (ELITE, 32, 2), (ACL_TWO, 16, 4), (CAF_CHAMPIONS, 16, 4), (LEAGUES_CUP, 36, 2)] {
            let c = find(&career, &world, key).unwrap();
            assert_eq!((c.league_clubs.len(), c.groups.len()), (clubs, groups), "{key}");
            for (g, group) in c.groups.iter().enumerate() {
                let t = group_table(&career, &c, g);
                let each = c.league_dates.len() as u16;
                assert!(t.iter().all(|r| r.played == each), "{key} {}", group.name);
                if group.clubs.len() == 4 {
                    let nations: BTreeSet<&str> = group.clubs.iter().map(|&x| world.club_nation(x)).collect();
                    assert!(nations.len() >= 3, "{key} {}: {nations:?}", group.name);
                }
            }
        }
        // The Libertadores third-placed clubs play on in the Sudamericana.
        let (l, s) = (find(&career, &world, LIBERTADORES).unwrap(), find(&career, &world, SUDAMERICANA).unwrap());
        assert!(l.groups.iter().all(|g| s.knockout[0].entrants.contains(&g.clubs[2])));
        // No club in two cups of one continent at the start.
        for region in ["conmebol", "afc", "caf"] {
            let mut seen = BTreeSet::new();
            for c in career.season.euro.iter().filter(|c| c.region == region && c.level > 0) {
                for club in c.qualifying.iter().flat_map(|r| &r.entrants) {
                    assert!(seen.insert(*club), "{region}: {club} twice");
                }
            }
        }
        // The Leagues Cup winners wait for the Champions Cup's round of 16.
        let (cc, lc) = (find(&career, &world, CHAMPIONS_CUP).unwrap(), find(&career, &world, LEAGUES_CUP).unwrap());
        assert_eq!((cc.knockout[0].byes.len(), cc.knockout[0].ties.len()), (5, 11));
        assert!(cc.knockout[0].byes.contains(&lc.winner.unwrap()));
        // The European cups are as they were.
        assert_eq!(career.season.euro.iter().filter(|c| c.european()).count(), 3);
    }

    #[test]
    fn club_world_cup_every_four_years() {
        assert_eq!((2026..2040).filter(|&y| world_cup_season(y)).collect::<Vec<_>>(), [2028, 2032, 2036]);
        let mut world = whole_world();
        activate(&mut world);
        world.meta.current_date = Some(Date::new(2028, 7, 1));
        let club = world.clubs[0].id;
        let mut career = crate::career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
        if career.season.year != 2028 {
            // The world starts in its own year: build the 2028 season's cups.
            career.season.euro.clear();
            career.season.fixtures.clear();
            career.season.year = 2028;
            career.date = Date::new(2028, 7, 1);
            euro::start(&world, &mut career, &SeasonDates::new(2028), euro::initial_entries(&world));
        }
        let cup = career.season.euro.iter().find(|c| c.region == "world").unwrap().clone();
        assert_eq!(cup.entrants.len(), 32);
        let mut n: BTreeMap<Continent, usize> = BTreeMap::new();
        for &c in &cup.entrants {
            *n.entry(continent_of(&world, world.club_nation(c))).or_default() += 1;
        }
        assert!(n[&Continent::Europe] >= 12 && n[&Continent::SouthAmerica] >= 6 && n[&Continent::Oceania] == 1, "{n:?}");
        paper_season(&world, &mut career);
        check_season(&world, &career);
        let cup = career.season.euro.iter().find(|c| c.region == "world").unwrap();
        assert_eq!(cup.groups.len(), 8);
        let played = career.season.fixtures.iter().filter(|f| f.competition_id == cup.competition_id).count();
        assert_eq!(played, 48 + 15);
        assert_eq!(cup.knockout.last().unwrap().dates[0].month, 6);
        let before = euro::season_points(&world, &career);
        assert!(!before.is_empty());
    }
}
