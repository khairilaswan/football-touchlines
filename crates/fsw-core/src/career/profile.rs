//! The player's own person, chosen in the new-game intro (name, birthday,
//! birthplace, look and background), the leagues simulated in full detail,
//! and the My Profile screen.
//!
//! The background sets a starting reputation and the savings the player's
//! wallet opens with (see `wallet`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{roles, wallet, Career};
use crate::date::Date;
use crate::model::{CompetitionKind, Id, SquadRole, StaffRole, World};
use crate::talk::{relations, Who};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    Male,
    Female,
    NonBinary,
    #[default]
    Unsaid,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    /// Played the game professionally.
    ExPro,
    /// Worked up through coaching badges.
    Coach,
    /// Made money outside football.
    Business,
    /// New to the professional game.
    #[default]
    Newcomer,
}

impl Background {
    pub fn title(self) -> &'static str {
        match self {
            Background::ExPro => "Former professional",
            Background::Coach => "Career coach",
            Background::Business => "Businessperson",
            Background::Newcomer => "Newcomer",
        }
    }

    /// Starting reputation, 0 to 100.
    pub fn reputation(self) -> u8 {
        match self {
            Background::ExPro => 55,
            Background::Coach => 45,
            Background::Business => 35,
            Background::Newcomer => 20,
        }
    }

    /// Personal savings at the start, in pounds.
    pub fn savings(self) -> i64 {
        match self {
            Background::ExPro => 1_500_000,
            Background::Coach => 150_000,
            Background::Business => 4_000_000,
            Background::Newcomer => 25_000,
        }
    }

    fn before(self) -> &'static str {
        match self {
            Background::ExPro => "Played professionally before moving into the dugout.",
            Background::Coach => "Earned every coaching badge and worked through the youth and reserve ranks.",
            Background::Business => "Built a business outside football before buying into the game.",
            Background::Newcomer => "Arrived from outside the professional game with everything to prove.",
        }
    }
}

/// How the player looks, in 3D and on the drawn face. Careers from before the
/// appearance editor only have the first four fields.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Look {
    /// 1 (lightest) to 6 (darkest).
    pub skin_tone: u8,
    pub hair_style: String,
    pub hair_colour: String,
    pub face_seed: u64,
    pub height_cm: u8,
    pub weight_kg: u8,
    pub build: Option<crate::model::Build>,
    #[serde(flatten)]
    pub dna: crate::model::VisualDna,
}

impl Look {
    /// The same look as everybody else in the world has one, or none before the intro asked for it.
    pub fn appearance(&self) -> Option<crate::model::Appearance> {
        let or = |v: u8, usual: u8| if v == 0 { usual } else { v };
        (!self.hair_style.is_empty()).then(|| crate::model::Appearance {
            height_cm: or(self.height_cm, 180),
            weight_kg: or(self.weight_kg, 78),
            build: self.build.unwrap_or(crate::model::Build::Athletic),
            skin_tone: self.skin_tone.clamp(1, 6),
            hair_style: self.hair_style.clone(),
            hair_colour: self.hair_colour.clone(),
            face_seed: self.face_seed,
            dna: self.dna.clone(),
        })
    }
}

/// The player changes how he or she looks, at any time in the career.
pub fn restyle(career: &mut Career, look: Look) -> Result<(), String> {
    look.appearance().ok_or("Pick a hair style.")?.check()?;
    career.profile.look = look;
    Ok(())
}

/// The player as a person. Empty in careers started before the intro.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Profile {
    pub first_name: String,
    pub last_name: String,
    pub birth_date: Option<Date>,
    pub gender: Gender,
    pub birth_city: String,
    pub birth_country: String,
    pub nationality: String,
    pub background: Background,
    pub look: Look,
    /// Set when the career starts.
    pub started: Option<Date>,
    /// The player's own pay as manager (none for owners).
    pub wage_weekly: i64,
    pub contract_until: Option<Date>,
}

impl Profile {
    pub fn name(&self) -> Option<String> {
        let n = format!("{} {}", self.first_name.trim(), self.last_name.trim()).trim().to_string();
        (!n.is_empty()).then_some(n)
    }

    /// Checks what the intro sends.
    pub fn validate(&self, today: Date) -> Result<(), String> {
        if self.first_name.trim().is_empty() || self.last_name.trim().is_empty() {
            return Err("Give your first and last name.".into());
        }
        if self.first_name.len() > 40 || self.last_name.len() > 40 {
            return Err("Names can be at most 40 letters.".into());
        }
        if let Some(b) = self.birth_date {
            let age = age_on(b, today);
            if !(18..=90).contains(&age) {
                return Err("You must be between 18 and 90 when the game starts.".into());
            }
        }
        if let Some(a) = self.look.appearance() {
            a.check()?;
        }
        Ok(())
    }
}

pub fn age_on(birth: Date, today: Date) -> i32 {
    let mut a = today.year - birth.year;
    if (today.month, today.day) < (birth.month, birth.day) {
        a -= 1;
    }
    a
}

/// Fills in what the career start decides: start date and, for managers, a contract.
pub fn start(world: &World, career: &mut Career) {
    let today = career.date;
    let p = &mut career.profile;
    p.started = Some(today);
    if career.seat.manager && !career.seat.owner {
        let tier = world.club(career.club_id).map(|c| crate::worldgen::tier_index(c.tier)).unwrap_or(4);
        let base = [45_000, 9_000, 4_000, 2_000, 800][tier];
        let rep = 0.8 + f64::from(p.background.reputation()) / 100.0;
        p.wage_weekly = ((base as f64 * rep) / 100.0).round() as i64 * 100;
        p.contract_until = Some(Date { year: today.year + 2, month: 6, day: 30 });
    } else {
        p.wage_weekly = 0;
        p.contract_until = None;
    }
    career.wallet = Some(wallet::Wallet::open(career.profile.background.savings(), today, today));
}

// ------------------------------------------------------------ active leagues

/// True when the club plays in a league the player chose to simulate in full.
/// With no choice made (older careers) every league is active.
pub fn is_active(world: &World, career: &Career, club_id: Id) -> bool {
    if career.active_leagues.is_empty() || club_id == career.club_id {
        return true;
    }
    world.club(club_id).is_some_and(|c| career.active_leagues.contains(&c.competition_id))
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LeagueChoice {
    pub id: Id,
    pub name: String,
    pub nation: String,
    pub nation_name: String,
    pub tier: Option<u8>,
    pub clubs: usize,
    pub players: usize,
    /// Its clubs can be managed.
    pub playable: bool,
    /// On by default (the home nation).
    pub default_on: bool,
}

pub fn league_choices(world: &World) -> Vec<LeagueChoice> {
    let home = world.league_nations().into_iter().next().unwrap_or_default();
    crate::model::squad_index::with(world, || {
        world
            .competitions
            .iter()
            .filter(|c| c.kind == CompetitionKind::League)
            .map(|c| LeagueChoice {
                id: c.id,
                name: c.name.clone(),
                nation: c.nation.clone(),
                nation_name: world.nation_name(&c.nation),
                tier: c.tier,
                clubs: c.club_ids.len(),
                players: c.club_ids.iter().map(|&id| world.squad(id).count()).sum(),
                playable: c.playable,
                default_on: c.nation == home,
            })
            .collect()
    })
}

// ------------------------------------------------------------ club select

#[derive(Debug, Clone, Serialize)]
pub struct ClubChoice {
    pub id: Id,
    pub name: String,
    pub town: String,
    pub kit: super::view::KitView,
    pub competition_id: Id,
    pub competition: String,
    pub nation_name: String,
    pub tier: u8,
    pub reputation: u8,
    pub stadium: String,
    pub capacity: u32,
    /// Average ability of the best sixteen seniors.
    pub squad_strength: u8,
    pub squad_value: i64,
    pub balance: i64,
    pub transfer_budget: i64,
    pub wage_budget: i64,
    /// Where the board will expect to finish, by squad strength.
    pub expected_position: u8,
    pub league_size: usize,
    pub expectation: String,
    /// The owner's money available to the club.
    pub owner_wealth: i64,
    /// What buying the club would cost, roughly.
    pub price: i64,
}

fn club_senior_stats(world: &World, id: Id) -> (u32, u8, i64) {
    let mut abilities: Vec<u32> = Vec::with_capacity(32);
    let mut squad_value: i64 = 0;
    for p in world.squad(id) {
        if p.squad == SquadRole::Senior {
            abilities.push(u32::from(p.ability));
            squad_value += p.value;
        }
    }
    abilities.sort_unstable_by(|x, y| y.cmp(x));
    let rank_strength = abilities.iter().take(14).sum::<u32>() * 10 + world.club(id).map(|c| u32::from(c.reputation)).unwrap_or(0) / 10;
    let top_n = abilities.len().min(16);
    let squad_strength = if top_n == 0 { 0 } else { (abilities.iter().take(top_n).sum::<u32>() / top_n as u32) as u8 };
    (rank_strength, squad_strength, squad_value)
}

fn expectation(pos: u8, size: usize) -> String {
    let size = size.max(1) as u8;
    if pos <= 2 {
        "Win the league".into()
    } else if pos <= size / 4 {
        "Challenge for promotion or the top places".into()
    } else if pos <= size / 2 {
        "A top-half finish".into()
    } else if pos + 4 < size {
        "Mid-table safety".into()
    } else {
        "Avoid relegation".into()
    }
}

/// Clubs that can be taken over, in the given (playable) leagues.
pub fn club_choices(world: &World, leagues: &[Id]) -> Vec<ClubChoice> {
    use std::collections::HashMap;
    crate::model::squad_index::with(world, || {
        let stadiums: HashMap<Id, (&str, u32)> = world.stadiums.iter().map(|s| (s.id, (s.name.as_str(), s.capacity))).collect();
        let owners: HashMap<Id, i64> = world.owners.iter().map(|o| (o.id, o.wealth)).collect();
        let mut out = Vec::new();
        for comp in world.competitions.iter().filter(|c| c.kind == CompetitionKind::League && c.playable && leagues.contains(&c.id)) {
            let nation_name = world.nation_name(&comp.nation);
            let mut ranked: Vec<(Id, u32, u8, i64)> = comp
                .club_ids
                .iter()
                .map(|&id| {
                    let (rank_strength, squad_strength, squad_value) = club_senior_stats(world, id);
                    (id, rank_strength, squad_strength, squad_value)
                })
                .collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            for (i, (id, _, squad_strength, squad_value)) in ranked.iter().enumerate() {
                let Some(c) = world.club(*id) else { continue };
                let (stadium, capacity) = stadiums.get(&c.stadium_id).copied().unwrap_or(("", 0));
                let pos = i as u8 + 1;
                out.push(ClubChoice {
                    id: c.id,
                    name: c.name.clone(),
                    town: c.town.clone(),
                    kit: super::view::kit(world, c.id, false),
                    competition_id: comp.id,
                    competition: comp.name.clone(),
                    nation_name: nation_name.clone(),
                    tier: c.tier,
                    reputation: c.reputation,
                    stadium: stadium.to_string(),
                    capacity,
                    squad_strength: *squad_strength,
                    squad_value: *squad_value,
                    balance: c.finances.balance,
                    transfer_budget: c.finances.transfer_budget,
                    wage_budget: c.finances.wage_budget_weekly,
                    expected_position: pos,
                    league_size: comp.club_ids.len(),
                    expectation: expectation(pos, comp.club_ids.len()),
                    owner_wealth: owners.get(&c.owner_id).copied().unwrap_or(0),
                    price: (*squad_value + i64::from(c.fan_base) * 400 + c.finances.balance.max(0)) / 100_000 * 100_000,
                });
            }
        }
        out
    })
}

// ------------------------------------------------------------ My Profile

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Stint {
    pub club: String,
    pub role: String,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub seasons: Vec<StintSeason>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StintSeason {
    pub year: i32,
    pub competition: String,
    pub position: u8,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Trophy {
    pub year: i32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Bond {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub trust: i8,
    pub respect: i8,
    pub word: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MyProfile {
    pub profile: Profile,
    pub name: String,
    pub age: Option<i32>,
    pub role: String,
    pub club: String,
    pub background: &'static str,
    pub before: &'static str,
    /// 0 to 100; starts from the background and grows with success.
    pub reputation: u8,
    pub reputation_word: &'static str,
    pub days_in_job: i64,
    pub stints: Vec<Stint>,
    pub trophies: Vec<Trophy>,
    pub bonds: Vec<Bond>,
    pub board_confidence: f32,
    pub job_security: String,
    pub wage_weekly: i64,
    pub contract_until: Option<Date>,
    /// The player's own money: savings, or an owner's private wealth.
    pub savings: i64,
    /// Money in and out lately, newest first.
    pub money_log: Vec<wallet::Line>,
    /// For owners: private wealth available to the club.
    pub owner_wealth: Option<i64>,
}

fn rep_word(r: u8) -> &'static str {
    match r {
        80.. => "World famous",
        60..=79 => "A national name",
        40..=59 => "Respected in the game",
        20..=39 => "Known locally",
        _ => "Unknown",
    }
}

fn bond_word(trust: i8, respect: i8) -> &'static str {
    match i32::from(trust) + i32::from(respect) {
        60.. => "Close ally",
        25..=59 => "Gets on well",
        -10..=24 => "Professional",
        -40..=-11 => "Wary",
        _ => "At odds",
    }
}

fn parse_who(key: &str) -> Option<Who> {
    let (kind, id) = key.split_once(':')?;
    let id: Id = id.parse().ok()?;
    Some(match kind {
        "player" => Who::Player(id),
        "staff" => Who::Staff(id),
        "owner" => Who::Owner(id),
        "agent" => Who::Agent(id),
        "journalist" => Who::Journalist(id),
        "referee" => Who::Referee(id),
        _ => return None,
    })
}

fn staff_title(r: StaffRole) -> &'static str {
    r.title()
}

fn role_of(world: &World, career: &Career, who: Who) -> String {
    let club = |id: Option<Id>| id.and_then(|i| world.club(i)).map(|c| c.short_name.clone()).unwrap_or_default();
    match who {
        Who::Player(i) => world.player(i).map(|p| format!("Player, {}", club(p.club_id))).unwrap_or_default(),
        Who::Staff(i) => world.staff.iter().find(|s| s.id == i).map(|s| format!("{}, {}", staff_title(s.role), club(s.club_id))).unwrap_or_default(),
        Who::Owner(i) => world.clubs.iter().find(|c| c.owner_id == i).map(|c| format!("Owner, {}", c.short_name)).unwrap_or_else(|| "Owner".into()),
        Who::Agent(_) => "Agent".into(),
        Who::Journalist(_) => "Journalist".into(),
        Who::Referee(_) => "Referee".into(),
        Who::Guardian(_) => "Parent / Guardian".into(),
        Who::User => {
            let _ = career;
            String::new()
        }
    }
}

pub fn my_profile(world: &World, career: &Career) -> MyProfile {
    let p = career.profile.clone();
    let club = world.club(career.club_id);
    let club_name = club.map(|c| c.name.clone()).unwrap_or_default();
    let name = p.name().or_else(|| roles::me(career).map(|w| crate::talk::name(world, career, w))).unwrap_or_else(|| "You".into());
    let started = p.started.or(career.board.appointed);
    let days_in_job = started.map(|s| s.days_until(career.date).max(0)).unwrap_or(0);

    // Seasons and trophies at this club.
    let mut seasons = Vec::new();
    let mut trophies = Vec::new();
    for r in &career.history {
        seasons.push(StintSeason {
            year: r.year,
            competition: world.competition(r.user_competition).map(|c| c.name.clone()).unwrap_or_default(),
            position: r.user_position,
        });
        for (comp, winner) in r.champions.iter().chain(r.cup_winners.iter()) {
            if *winner == career.club_id {
                trophies.push(Trophy { year: r.year, name: world.competition(*comp).map(|c| c.name.clone()).unwrap_or_default() });
            }
        }
    }
    let promoted = career.history.iter().filter(|r| r.promoted.contains(&career.club_id)).count() as i32;
    let relegated = career.history.iter().filter(|r| r.relegated.contains(&career.club_id)).count() as i32;
    let rep =
        (i32::from(p.background.reputation()) + 6 * trophies.len() as i32 + 4 * promoted - 4 * relegated + career.history.len() as i32).clamp(0, 100) as u8;

    // Key people: the owner or manager, the assistant, the senior players,
    // and anyone the player has dealt with.
    let mut people: Vec<Who> = Vec::new();
    if let Some(c) = club {
        if !career.seat.owner {
            people.push(Who::Owner(c.owner_id));
        }
        let mut staff: Vec<_> =
            world.club_staff(c.id).filter(|s| matches!(s.role.base(), StaffRole::Manager | StaffRole::AssistantManager | StaffRole::Coach)).collect();
        staff.sort_by_key(|s| (s.role as u8, std::cmp::Reverse(s.reputation)));
        for s in staff.into_iter().take(3) {
            people.push(Who::Staff(s.id));
        }
        let mut players: Vec<_> = world.squad(c.id).filter(|x| x.squad == SquadRole::Senior).collect();
        players.sort_by_key(|x| std::cmp::Reverse(x.ability));
        for x in players.into_iter().take(4) {
            people.push(Who::Player(x.id));
        }
    }
    for key in career.talk.rels.keys() {
        if let Some(a) = key.strip_suffix(">user").and_then(parse_who) {
            people.push(a);
        }
    }
    let mut seen = BTreeSet::new();
    let mut bonds: Vec<Bond> = people
        .into_iter()
        .filter(|w| seen.insert(w.key()))
        .map(|w| {
            let r = relations::get(world, career, w, Who::User);
            Bond {
                who: w,
                name: crate::talk::name(world, career, w),
                role: role_of(world, career, w),
                trust: r.trust,
                respect: r.respect,
                word: bond_word(r.trust, r.respect),
            }
        })
        .filter(|b| b.name != "someone")
        .collect();
    bonds.truncate(12);

    let conf = career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0);
    let job_security = if career.seat.owner {
        "You own the club: nobody can sack you.".to_string()
    } else {
        match career.board.stage {
            super::board::Stage::Normal if conf >= 60.0 => "Secure".into(),
            super::board::Stage::Normal if conf >= 35.0 => "Stable, but results matter".into(),
            super::board::Stage::Normal => "Under pressure".into(),
            super::board::Stage::Warned => "You have had a formal warning".into(),
            _ => "The next results decide your job".into(),
        }
    };
    MyProfile {
        age: p.birth_date.map(|b| age_on(b, career.date)),
        role: career.seat.title().to_string(),
        club: club_name,
        background: p.background.title(),
        before: p.background.before(),
        reputation: rep,
        reputation_word: rep_word(rep),
        days_in_job,
        stints: vec![Stint { club: club.map(|c| c.name.clone()).unwrap_or_default(), role: career.seat.title().into(), from: started, to: None, seasons }],
        trophies,
        bonds,
        board_confidence: conf,
        job_security,
        wage_weekly: p.wage_weekly,
        contract_until: p.contract_until,
        savings: wallet::purse(world, career),
        money_log: wallet::lines(world, career, 6),
        owner_wealth: if career.seat.owner { club.and_then(|c| world.owner(c.owner_id)).map(|o| o.wealth) } else { None },
        name,
        profile: p,
    }
}
