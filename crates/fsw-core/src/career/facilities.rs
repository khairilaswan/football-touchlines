//! Club facilities: the stadium, pitch, training ground and everything else
//! the club runs, each with a level (how good it is) and a condition (how
//! well it has been kept). Condition wears down every week; repairs bring it
//! back.
//!
//! Who can change what depends on the seat:
//! - Small jobs (repairs, new equipment, a minibus) are done on the spot. The
//!   owner and the director can do any small job; the manager only the
//!   football side (pitch, equipment, gym, medical, dressing room, canteen,
//!   bus) and only up to a smaller limit.
//! - Big works (anything to the stadium or a building, or a bill over the
//!   small-job limit) go to the board: they wait for the next board meeting,
//!   which is booked if there is none, and the board decides there.
//!
//! On a visit, the people who run a facility sometimes report a problem (a
//! "situation"): fix it properly, patch it up, or leave it.
//!
//! Costs and effects are placeholders (no balancing yet). Levels start at
//! the tier's usual level, and the live effects on training are measured from
//! that level, so a fresh career trains exactly as before.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Id, StaffRole, Surface, World};
use crate::pack::Pack;
use crate::rng::{hash_str, Rng};
use crate::talk::{self, relations, Who};
use crate::worldgen::tier_index;

use super::agenda::{self, Kind as DiaryKind, Place};
use super::market::money;
use super::{news, Career};

pub mod estate;
pub mod stands;

const LOG_KEPT: usize = 60;
crate::knobs! {
    KNOBS in "facilities", group "club", section "Facility problems";
    SITUATIONS_OPEN: usize = 3;
    /// Days a situation waits before it is left as it is.
    SITUATION_DAYS: i64 = 7;
    /// Cost of one level of a facility with weight 1.0, by tier.
    UNIT_COST: [i64; 5] = [400_000, 140_000, 60_000, 25_000, 10_000];
    /// Weekly running cost of each level above the tier's usual one (weight 1.0).
    UNIT_UPKEEP: [i64; 5] = [2_000, 700, 300, 120, 50];
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Stadium,
    Pitch,
    TrainingGround,
    TrainingEquipment,
    Gym,
    MedicalCentre,
    LockerRoom,
    Office,
    Canteen,
    GuestHouse,
    TeamBus,
    ClubShop,
}

impl Kind {
    pub const ALL: [Kind; 12] = [
        Kind::Stadium,
        Kind::Pitch,
        Kind::TrainingGround,
        Kind::TrainingEquipment,
        Kind::Gym,
        Kind::MedicalCentre,
        Kind::LockerRoom,
        Kind::Office,
        Kind::Canteen,
        Kind::GuestHouse,
        Kind::TeamBus,
        Kind::ClubShop,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Stadium => "Stadium",
            Kind::Pitch => "Pitch",
            Kind::TrainingGround => "Training ground",
            Kind::TrainingEquipment => "Training equipment",
            Kind::Gym => "Gym",
            Kind::MedicalCentre => "Medical centre",
            Kind::LockerRoom => "Dressing rooms",
            Kind::Office => "Club offices",
            Kind::Canteen => "Canteen",
            Kind::GuestHouse => "Guest house",
            Kind::TeamBus => "Team bus",
            Kind::ClubShop => "Club shop",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Kind::Stadium => "Stands, roof, seats, turnstiles and hospitality. Expanding adds seats; closing a stand takes them away.",
            Kind::Pitch => "The match pitch at the stadium: drainage, grass and markings. A top pitch is a hybrid surface.",
            Kind::TrainingGround => "Training pitches and the buildings at the training complex.",
            Kind::TrainingEquipment => "Balls, goals, mannequins, GPS vests, video and the rest of the coaches' kit.",
            Kind::Gym => "Weights, machines and the recovery pool.",
            Kind::MedicalCentre => "Treatment rooms, scanners and rehab space for the physios.",
            Kind::LockerRoom => "The dressing rooms at the ground and the training complex.",
            Kind::Office => "Where the club is run from: desks, meeting rooms, computers and phones.",
            Kind::Canteen => "Meals for players and staff. Good food helps recovery and keeps people happy.",
            Kind::GuestHouse => "Rooms for young players away from home, trialists and visitors.",
            Kind::TeamBus => "The coach that takes the squad to away games.",
            Kind::ClubShop => "Shirts, scarves and souvenirs, at the ground and online.",
        }
    }

    /// What the facility affects, and whether that is wired in yet.
    pub fn affects(self) -> &'static str {
        match self {
            Kind::Stadium => "Capacity (live) and match-day atmosphere (planned).",
            Kind::Pitch => {
                "The home pitch on match days (live): a worn pitch slows passing, spoils first touches and causes more injuries; rain and frost make it worse."
            }
            Kind::TrainingGround => "How fast first-team players improve (live).",
            Kind::TrainingEquipment => "How fast first-team players improve (live).",
            Kind::Gym => {
                "How fast players get their energy back overnight, and how fast strength, jumping and balance improve (live): 3% for each level above or below the usual one."
            }
            Kind::MedicalCentre => "Injury recovery times (planned).",
            Kind::LockerRoom => "Dressing-room mood (planned).",
            Kind::Office => "Staff efficiency (planned).",
            Kind::Canteen => "How well players recover overnight, and a little of their mood (live).",
            Kind::GuestHouse => "Settling in young and new players (planned).",
            Kind::TeamBus => "Tiredness after away trips (planned).",
            Kind::ClubShop => "Shop income (planned).",
        }
    }

    /// The club can do without it.
    pub fn optional(self) -> bool {
        matches!(self, Kind::Gym | Kind::MedicalCentre | Kind::Canteen | Kind::GuestHouse | Kind::TeamBus | Kind::ClubShop)
    }

    /// A building: every change to it is big works for the board.
    pub fn building(self) -> bool {
        matches!(self, Kind::Stadium | Kind::TrainingGround | Kind::MedicalCentre | Kind::Office | Kind::GuestHouse)
    }

    /// The football side, which the manager looks after.
    pub fn football(self) -> bool {
        matches!(self, Kind::Pitch | Kind::TrainingEquipment | Kind::Gym | Kind::MedicalCentre | Kind::LockerRoom | Kind::Canteen | Kind::TeamBus)
    }

    /// Cost weight of one level.
    fn weight(self) -> f64 {
        match self {
            Kind::Stadium => 10.0,
            Kind::Pitch => 1.5,
            Kind::TrainingGround => 5.0,
            Kind::TrainingEquipment => 0.4,
            Kind::Gym => 1.0,
            Kind::MedicalCentre => 2.0,
            Kind::LockerRoom => 0.8,
            Kind::Office => 1.2,
            Kind::Canteen => 0.4,
            Kind::GuestHouse => 2.5,
            Kind::TeamBus => 0.8,
            Kind::ClubShop => 0.8,
        }
    }

    /// Condition lost each week.
    fn wear(self) -> f32 {
        match self {
            Kind::Pitch => 1.2,
            Kind::TrainingEquipment => 0.9,
            Kind::TeamBus => 0.7,
            Kind::Gym | Kind::LockerRoom | Kind::Canteen => 0.5,
            Kind::Stadium | Kind::TrainingGround => 0.25,
            _ => 0.35,
        }
    }

    /// Days of work for a new level.
    fn build_days(self, to_level: u8) -> i64 {
        let base = match self {
            Kind::Stadium => 150,
            Kind::TrainingGround => 90,
            Kind::GuestHouse | Kind::MedicalCentre | Kind::Office => 60,
            Kind::Pitch => 21,
            Kind::Gym | Kind::LockerRoom | Kind::Canteen | Kind::ClubShop => 14,
            Kind::TeamBus | Kind::TrainingEquipment => 7,
        };
        base + base * i64::from(to_level) / 5
    }

    /// Where the player finds it.
    pub fn places(self) -> &'static [Place] {
        match self {
            Kind::Stadium | Kind::Pitch | Kind::ClubShop => &[Place::Stadium],
            Kind::TrainingGround | Kind::TrainingEquipment | Kind::Gym | Kind::MedicalCentre | Kind::TeamBus => &[Place::TrainingGround],
            Kind::LockerRoom => &[Place::TrainingGround, Place::Stadium],
            Kind::Canteen => &[Place::TrainingGround, Place::Academy],
            Kind::GuestHouse => &[Place::Academy],
            Kind::Office => &[Place::Office, Place::Boardroom, Place::PressRoom],
        }
    }
}

pub const LEVEL_NAMES: [&str; 6] = ["None", "Basic", "Adequate", "Good", "Excellent", "Elite"];

pub fn level_name(level: u8) -> &'static str {
    LEVEL_NAMES[usize::from(level.min(5))]
}

pub fn condition_word(c: f32) -> &'static str {
    match c {
        x if x >= 85.0 => "Excellent",
        x if x >= 65.0 => "Good",
        x if x >= 45.0 => "Worn",
        x if x >= 25.0 => "Poor",
        _ => "Falling apart",
    }
}

/// The level a club of this tier usually has.
pub fn tier_level(kind: Kind, tier: u8) -> u8 {
    let base: u8 = match tier {
        1 => 4,
        2 => 3,
        3 => 3,
        4 => 2,
        _ => 1,
    };
    match kind {
        Kind::GuestHouse if tier >= 3 => 0,
        Kind::MedicalCentre | Kind::Gym if tier >= 5 => 0,
        Kind::TeamBus if tier >= 4 => 1,
        _ => base,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Facility {
    pub kind: Kind,
    /// 0 = the club does not have one.
    pub level: u8,
    /// 0 to 100.
    pub condition: f32,
    /// Year built or last rebuilt.
    pub built: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Put it back in full working order.
    Repair,
    /// Up one level (or buy/build one when the club has none).
    Upgrade,
    /// Down one level.
    Downgrade,
    /// Get rid of it (optional facilities only).
    Remove,
}

impl Action {
    pub fn verb(self, kind: Kind, level: u8) -> String {
        let n = kind.name().to_lowercase();
        match self {
            Action::Repair => format!("Repair the {n}"),
            Action::Upgrade if level == 0 => format!("Get a {n}"),
            Action::Upgrade if kind == Kind::Stadium => "Expand the stadium".into(),
            Action::Upgrade => format!("Upgrade the {n}"),
            Action::Downgrade if kind == Kind::Stadium => "Close part of a stand".into(),
            Action::Downgrade => format!("Downgrade the {n}"),
            Action::Remove => format!("Get rid of the {n}"),
        }
    }
}

/// Big works waiting for the board.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Proposal {
    pub id: u32,
    pub kind: Kind,
    pub action: Action,
    pub cost: i64,
    pub proposed: Date,
    /// The board meeting it goes to, if one is booked.
    #[serde(default)]
    pub meeting: Option<u32>,
}

/// Work going on.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub kind: Kind,
    pub action: Action,
    pub to_level: u8,
    pub cost: i64,
    pub started: Date,
    pub done: Date,
}

/// A problem someone reports on a visit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Situation {
    pub id: u32,
    pub kind: Kind,
    pub date: Date,
    pub place: Place,
    /// Who reported it ("Head groundsman", or a staff member's name).
    pub from: String,
    #[serde(default)]
    pub staff_id: Option<Id>,
    pub title: String,
    pub text: String,
    pub fix_cost: i64,
    pub patch_cost: i64,
    pub expires: Date,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Fix,
    Patch,
    Leave,
}

/// Saved with the career.
/// A statue erected outside the stadium honouring a club legend.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Statue {
    pub id: u32,
    pub honouree: String,
    pub role: String,
    pub built_date: Date,
    pub cost: i64,
}

/// An overseas / out-of-city satellite youth academy producing local prospects.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SatelliteAcademy {
    pub id: u32,
    pub nation: String,
    pub nation_name: String,
    pub city: String,
    pub built_date: Date,
    pub cost: i64,
    pub upkeep_weekly: i64,
}

/// Persisted facility state for an AI-controlled club.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AiClubFacilities {
    #[serde(default)]
    pub items: BTreeMap<Kind, Facility>,
    #[serde(default)]
    pub projects: Vec<Project>,
    #[serde(default)]
    pub training_ground: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Facilities {
    /// The club these facilities belong to (0 until set up).
    #[serde(default)]
    pub club_id: Id,
    #[serde(default)]
    pub items: BTreeMap<Kind, Facility>,
    #[serde(default)]
    pub training_ground: String,
    #[serde(default)]
    pub projects: Vec<Project>,
    #[serde(default)]
    pub proposals: Vec<Proposal>,
    #[serde(default)]
    pub situations: Vec<Situation>,
    #[serde(default)]
    pub statues: Vec<Statue>,
    #[serde(default)]
    pub satellites: Vec<SatelliteAcademy>,
    #[serde(default)]
    pub next_id: u32,
    /// Last day a visit could bring a situation.
    #[serde(default)]
    pub last_roll: Option<Date>,
    #[serde(default)]
    pub log: Vec<(Date, String)>,
    /// Completed and funded works stay with the estate even after a job change.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub estates: BTreeMap<Id, estate::Estate>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub estate_history: BTreeMap<Id, Vec<estate::Snapshot>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estate_request: Option<estate::Request>,
    /// Facility state tracked for AI-controlled clubs across the world.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_clubs: BTreeMap<Id, AiClubFacilities>,
}

// ---------------------------------------------------------------- setup

fn tier(world: &World, club: Id) -> u8 {
    world.club(club).map(|c| c.tier).unwrap_or(4)
}

const GROUND_WORDS: [&str; 10] = ["Lane", "Park", "Fields", "Meadows", "Grange", "Farm", "Heath", "Common", "Green", "Vale"];

fn active_user_club(career: &Career) -> Option<Id> {
    if career.seat.at_club() && career.seat.person.is_none() && !career.sacked {
        Some(career.club_id)
    } else {
        None
    }
}

fn seed_items(world: &World, career: &Career, club: Id) -> (BTreeMap<Kind, Facility>, String) {
    let t = tier(world, club);
    let mut rng = Rng::new(career.seed).fork(&format!("facilities-{club}"));
    let opened = world.club(club).and_then(|c| world.stadium(c.stadium_id)).map(|s| s.opened).unwrap_or(career.season.year - 30);
    let mut items = BTreeMap::new();
    for kind in Kind::ALL {
        let level = tier_level(kind, t);
        let condition = rng.uniform(55.0, 92.0) as f32;
        let built = match kind {
            Kind::Stadium | Kind::Pitch => opened,
            _ => career.season.year - rng.range_i64(1, 25) as i32,
        };
        items.insert(kind, Facility { kind, level, condition: condition.round(), built });
    }
    let town = world.club(club).map(|c| c.town.clone()).unwrap_or_default();
    let word = *rng.pick(&GROUND_WORDS);
    (items, format!("{town} {word}"))
}

/// Archives the current user-club facility state into `ai_clubs` so its
/// upgrades, decay, and running projects continue under AI management.
fn archive_current_to_ai(career: &mut Career) {
    let old = career.facilities.club_id;
    if old == 0 || career.facilities.items.is_empty() {
        return;
    }
    let entry = AiClubFacilities {
        items: std::mem::take(&mut career.facilities.items),
        projects: std::mem::take(&mut career.facilities.projects),
        training_ground: std::mem::take(&mut career.facilities.training_ground),
    };
    career.facilities.ai_clubs.insert(old, entry);
    career.facilities.club_id = 0;
}

/// Ensures an AI club has persisted facility state (seeded deterministically at
/// its tier's usual levels the first time).
pub fn ensure_ai_club(world: &World, career: &mut Career, club: Id) {
    if active_user_club(career) == Some(club) {
        return;
    }
    if career.facilities.ai_clubs.contains_key(&club) {
        return;
    }
    let (items, training_ground) = seed_items(world, career, club);
    career.facilities.ai_clubs.insert(club, AiClubFacilities { items, projects: Vec::new(), training_ground });
}

/// Sets up the career club's facilities the first time (and again after a
/// move to another club), preserving AI facility history across the world.
pub fn ensure(world: &World, career: &mut Career) {
    let club = career.club_id;
    if career.facilities.club_id == club && !career.facilities.items.is_empty() {
        estate::snapshot(world, career);
        return;
    }
    if career.facilities.club_id != 0 && career.facilities.club_id != club && !career.facilities.items.is_empty() {
        archive_current_to_ai(career);
    }
    let mut ai_clubs = std::mem::take(&mut career.facilities.ai_clubs);
    let (items, projects, training_ground) = match ai_clubs.remove(&club) {
        Some(ai) if !ai.items.is_empty() => (ai.items, ai.projects, ai.training_ground),
        _ => {
            let (items, tg) = seed_items(world, career, club);
            (items, Vec::new(), tg)
        }
    };
    let estates = std::mem::take(&mut career.facilities.estates);
    let estate_history = std::mem::take(&mut career.facilities.estate_history);
    career.facilities = Facilities { estate_history, estates, club_id: club, items, projects, training_ground, ai_clubs, ..Facilities::default() };
    estate::snapshot(world, career);
}

/// True once the career club's facilities and current-season estate snapshot are ready,
/// allowing `facilities_view` to run under a shared read lock.
pub fn is_ready(career: &Career) -> bool {
    let club = career.club_id;
    if career.facilities.club_id != club || career.facilities.items.is_empty() {
        return false;
    }
    if active_user_club(career) == Some(club)
        && !career.facilities.estate_history.get(&club).and_then(|v| v.last()).is_some_and(|s| s.year >= career.season.year)
    {
        return false;
    }
    true
}

/// Switches the career's facility workspace to the newly joined club,
/// archiving the previous club back into AI tracking and promoting the new
/// club's existing AI facility state (upgrades, wear, and active projects).
pub fn switch_club(world: &World, career: &mut Career) {
    if career.facilities.club_id != 0 && !career.facilities.items.is_empty() {
        archive_current_to_ai(career);
    }
    let ai_clubs = std::mem::take(&mut career.facilities.ai_clubs);
    let estates = std::mem::take(&mut career.facilities.estates);
    let estate_history = std::mem::take(&mut career.facilities.estate_history);
    career.facilities = Facilities { estate_history, estates, ai_clubs, ..Facilities::default() };
    ensure(world, career);
}

fn items_of(career: &Career, club: Id) -> Option<&BTreeMap<Kind, Facility>> {
    if career.facilities.club_id == club && !career.facilities.items.is_empty() {
        Some(&career.facilities.items)
    } else {
        career.facilities.ai_clubs.get(&club).filter(|a| !a.items.is_empty()).map(|a| &a.items)
    }
}

fn projects_of(career: &Career, club: Id) -> &[Project] {
    if career.facilities.club_id == club && !career.facilities.items.is_empty() {
        &career.facilities.projects
    } else {
        career.facilities.ai_clubs.get(&club).map(|a| a.projects.as_slice()).unwrap_or(&[])
    }
}

fn training_ground_of(career: &Career, club: Id) -> &str {
    if career.facilities.club_id == club && !career.facilities.training_ground.is_empty() {
        &career.facilities.training_ground
    } else {
        career.facilities.ai_clubs.get(&club).map(|a| a.training_ground.as_str()).unwrap_or("")
    }
}

/// Looks up a facility for any club (user or AI).
pub fn facility_of(career: &Career, club: Id, kind: Kind) -> Option<&Facility> {
    items_of(career, club).and_then(|m| m.get(&kind))
}

/// Current pitch level and condition for any club with tracked facilities.
pub fn pitch_state(career: &Career, club: Id) -> Option<(u8, f32)> {
    facility_of(career, club, Kind::Pitch).map(|f| (f.level, f.condition))
}

pub fn level(career: &Career, kind: Kind) -> u8 {
    facility_of(career, career.club_id, kind).map(|f| f.level).unwrap_or(0)
}

fn condition(career: &Career, kind: Kind) -> f32 {
    facility_of(career, career.club_id, kind).map(|f| f.condition).unwrap_or(0.0)
}

// ---------------------------------------------------------------- money

fn unit(world: &World, club: Id) -> i64 {
    UNIT_COST()[tier_index(tier(world, club))]
}

pub fn build_cost(world: &World, club: Id, kind: Kind, to_level: u8) -> i64 {
    round_money((unit(world, club) as f64 * kind.weight() * f64::from(to_level.max(1))) as i64)
}

/// Whether the club's facilities have been set up ([`ensure`] or AI tracking).
fn set_up(career: &Career) -> bool {
    items_of(career, career.club_id).is_some()
}

/// The level used for prices: the club's own, or before [`ensure`] has
/// run, the level a club of its tier has (what `ensure` will give it), so a
/// price never differs from what [`apply`] charges.
fn priced_level(world: &World, career: &Career, kind: Kind) -> u8 {
    if set_up(career) {
        level(career, kind)
    } else {
        tier_level(kind, tier(world, career.club_id))
    }
}

/// Putting a specific facility back to full condition.
fn repair_cost_for(world: &World, club: Id, kind: Kind, lvl: u8, cond: f32) -> i64 {
    let lost = (100.0 - cond).max(0.0) as f64 / 100.0;
    let lvl = f64::from(lvl.max(1));
    round_money((unit(world, club) as f64 * kind.weight() * lvl * 0.35 * lost) as i64).max(500)
}

/// Putting it back to full condition.
pub fn repair_cost(world: &World, career: &Career, kind: Kind) -> i64 {
    let cond = if set_up(career) { condition(career, kind) } else { 75.0 };
    repair_cost_for(world, career.club_id, kind, priced_level(world, career, kind), cond)
}

fn round_money(v: i64) -> i64 {
    if v >= 100_000 {
        v / 10_000 * 10_000
    } else {
        v / 500 * 500
    }
}

pub fn cost(world: &World, career: &Career, kind: Kind, action: Action) -> i64 {
    let now = priced_level(world, career, kind);
    match action {
        Action::Repair => repair_cost(world, career, kind),
        Action::Upgrade => build_cost(world, career.club_id, kind, now + 1),
        // Downgrading costs a little work; removing sells what is left.
        Action::Downgrade => build_cost(world, career.club_id, kind, 1) / 10,
        Action::Remove => -(build_cost(world, career.club_id, kind, now) / 5),
    }
}

/// The largest bill this seat can sign off on the spot.
pub fn spot_limit(world: &World, career: &Career) -> i64 {
    let u = unit(world, career.club_id);
    if career.seat.owner {
        u * 3
    } else if career.seat.director {
        u * 2
    } else {
        u
    }
}

/// Big works: they go to the board.
pub fn major(world: &World, career: &Career, kind: Kind, action: Action) -> bool {
    if action != Action::Repair && kind.building() {
        return true;
    }
    cost(world, career, kind, action) > spot_limit(world, career)
}

fn upkeep_for_items(t: u8, items: &BTreeMap<Kind, Facility>) -> i64 {
    let u = UNIT_UPKEEP()[tier_index(t)] as f64;
    items.values().map(|f| (i64::from(f.level) - i64::from(tier_level(f.kind, t))).max(0) as f64 * f.kind.weight() * u).sum::<f64>() as i64
}

/// Weekly running cost above the tier's usual levels.
pub fn upkeep(world: &World, career: &Career) -> i64 {
    items_of(career, career.club_id).map(|m| upkeep_for_items(tier(world, career.club_id), m)).unwrap_or(0)
}

fn pay_club(world: &mut World, career: &mut Career, club: Id, amount: i64) {
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= amount;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.facilities += amount;
    }
}

fn pay(world: &mut World, career: &mut Career, amount: i64) {
    pay_club(world, career, career.club_id, amount);
}

/// The owner covers what the club cannot. Returns false if neither can.
fn owner_covers_club(world: &mut World, career: &mut Career, club: Id, amount: i64) -> bool {
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    if balance >= amount {
        return true;
    }
    let need = amount - balance.max(0);
    let owner_id = world.club(club).map(|c| c.owner_id);
    let Some(o) = world.owners.iter_mut().find(|o| Some(o.id) == owner_id) else { return false };
    if o.wealth < need {
        return false;
    }
    o.wealth -= need;
    super::credit(world, career, club, need, |l, v| l.owner_funding += v);
    true
}

fn owner_covers(world: &mut World, career: &mut Career, amount: i64) -> bool {
    owner_covers_club(world, career, career.club_id, amount)
}

fn note(career: &mut Career, text: String) {
    let date = career.date;
    career.facilities.log.push((date, text));
    while career.facilities.log.len() > LOG_KEPT {
        career.facilities.log.remove(0);
    }
}

// ---------------------------------------------------------------- live effects

/// Growth factor for first-team training: 1.0 at the tier's usual level and
/// in fair condition; 3% a level above or below for the training ground and
/// the equipment, and up to 5% off when they are falling apart.
pub fn training_factor(world: &World, career: &Career, club: Id) -> f64 {
    let tg = facility_of(career, club, Kind::TrainingGround);
    let te = facility_of(career, club, Kind::TrainingEquipment);
    if tg.is_none() && te.is_none() {
        return 1.0;
    }
    let t = tier(world, club);
    let mut f = 1.0;
    for (kind, fac) in [(Kind::TrainingGround, tg), (Kind::TrainingEquipment, te)] {
        let usual = tier_level(kind, t);
        let lvl = fac.map(|x| x.level).unwrap_or(usual);
        let cond = fac.map(|x| x.condition).unwrap_or(75.0);
        let delta = f64::from(lvl) - f64::from(usual);
        f += 0.03 * delta;
        if cond < 40.0 {
            f -= 0.025 * f64::from((40.0 - cond) / 40.0);
        }
    }
    f.clamp(0.8, 1.2)
}

/// Factor for the energy that players get back overnight, and for how fast
/// they get stronger: 1.0 at the tier's usual level and in fair condition, 3%
/// a level above or below for the gym, and up to 5% off when it falls apart.
pub fn gym_factor(world: &World, career: &Career, club: Id) -> f64 {
    let Some(gym) = facility_of(career, club, Kind::Gym) else { return 1.0 };
    let usual = tier_level(Kind::Gym, tier(world, club));
    let worn = if gym.level > 0 { f64::from((40.0 - gym.condition) / 40.0).max(0.0) } else { 0.0 };
    1.0 + 0.03 * (f64::from(gym.level) - f64::from(usual)) - 0.05 * worn
}

// ---------------------------------------------------------------- days

/// The day: finished works, board answers for missed meetings, weekly wear
/// and running costs, situations nobody answered, and AI club facilities.
pub fn daily(world: &mut World, career: &mut Career) {
    estate::snapshot(world, career);
    stands::daily(world, career);
    estate::daily(career);
    let today = career.date;
    if active_user_club(career).is_some() {
        ensure(world, career);
        let done: Vec<Project> = career.facilities.projects.iter().filter(|p| p.done <= today).cloned().collect();
        career.facilities.projects.retain(|p| p.done > today);
        for p in done {
            finish_project(world, career, &p);
        }
        // A meeting that was cancelled or missed takes the proposal off its agenda.
        let planned: Vec<u32> =
            career.agenda.entries.iter().filter(|e| e.kind == DiaryKind::BoardMeeting && e.status == agenda::Status::Planned).map(|e| e.id).collect();
        for p in career.facilities.proposals.iter_mut() {
            if p.meeting.is_some_and(|m| !planned.contains(&m)) {
                p.meeting = None;
            }
        }
        if let Some(p) = &mut career.facilities.estate_request {
            if p.meeting.is_some_and(|m| !planned.contains(&m)) {
                p.meeting = None;
            }
        }
        let expired: Vec<Situation> = career.facilities.situations.iter().filter(|s| s.expires < today).cloned().collect();
        for s in expired {
            let _ = answer(world, career, s.id, Answer::Leave);
        }
        if today.weekday() == 6 {
            let busy: Vec<Kind> = career.facilities.projects.iter().map(|p| p.kind).collect();
            let home_games = career.season.fixtures.iter().filter(|f| f.home == career.club_id && f.date <= today && f.date > today.add_days(-7)).count();
            for f in career.facilities.items.values_mut() {
                if f.level == 0 || busy.contains(&f.kind) {
                    continue;
                }
                let extra = if matches!(f.kind, Kind::Pitch | Kind::Stadium | Kind::LockerRoom) { home_games as f32 * 0.4 } else { 0.0 };
                f.condition = (f.condition - f.kind.wear() - extra).max(0.0);
            }
            let cost = upkeep(world, career);
            if cost > 0 {
                pay(world, career, cost);
            }
        }
    }
    daily_ai(world, career);
}

/// Runs AI facility project completions, weekly wear/upkeep/repairs, and
/// monthly autonomous upgrades across every AI-controlled club.
fn daily_ai(world: &mut World, career: &mut Career) {
    let today = career.date;
    let user = active_user_club(career);
    // If the player was sacked or left a club, archive that club back into AI
    // tracking so its facilities continue evolving instead of freezing.
    if user.is_none() && career.facilities.club_id != 0 && !career.facilities.items.is_empty() {
        archive_current_to_ai(career);
    }

    // 1. Complete any finished AI projects every day.
    let mut completed: Vec<(Id, Project)> = Vec::new();
    for (&club, ai) in career.facilities.ai_clubs.iter_mut() {
        if Some(club) == user || ai.projects.is_empty() {
            continue;
        }
        let mut keep = Vec::with_capacity(ai.projects.len());
        for p in std::mem::take(&mut ai.projects) {
            if p.done <= today {
                completed.push((club, p));
            } else {
                keep.push(p);
            }
        }
        ai.projects = keep;
    }
    for (club, p) in completed {
        finish_ai_project(world, career, club, &p);
    }

    // 2. Sunday: weekly wear, upkeep above tier baseline, and repairs.
    if today.weekday() == 6 {
        weekly_ai(world, career, user);
    }

    // 3. Monthly (1st): autonomous board upgrade approvals.
    if today.day == 1 {
        if today.month == 7 {
            estate::ai_development(world, career, user);
        }
        monthly_ai_upgrades(world, career, user);
    }
}

fn finish_ai_project(world: &mut World, career: &mut Career, club: Id, p: &Project) {
    let year = career.date.year;
    let mut new_capacity: Option<u32> = None;
    let Some(ai) = career.facilities.ai_clubs.get_mut(&club) else { return };
    if let Some(f) = ai.items.get_mut(&p.kind) {
        let before = f.level;
        f.level = p.to_level;
        f.condition = 100.0;
        if p.action != Action::Repair {
            f.built = year;
        }
        if p.kind == Kind::Stadium && before != p.to_level {
            let stadium_id = world.club(club).map(|c| c.stadium_id);
            if let Some(s) = world.stadiums.iter_mut().find(|s| Some(s.id) == stadium_id) {
                let change = (f64::from(s.capacity) * 0.15).round() as u32 / 10 * 10;
                s.resize_bowl(if p.to_level > before { s.capacity + change } else { s.capacity.saturating_sub(change).max(1_000) });
                new_capacity = Some(s.capacity);
            }
        }
        if p.kind == Kind::Pitch && p.to_level >= 4 {
            let stadium_id = world.club(club).map(|c| c.stadium_id);
            if let Some(s) = world.stadiums.iter_mut().find(|s| Some(s.id) == stadium_id) {
                if s.surface == Surface::Grass {
                    s.surface = Surface::Hybrid;
                }
            }
        }
    }
    if p.kind == Kind::Stadium && p.action == Action::Upgrade {
        if let Some(cap) = new_capacity {
            let user_comp = world.club(career.club_id).map(|c| c.competition_id);
            if let Some((cname, t, same_league)) = world.club(club).map(|c| (c.name.clone(), c.tier, Some(c.competition_id) == user_comp)) {
                if same_league || t <= 2 {
                    news::statement(
                        career,
                        news::Category::Club,
                        club,
                        format!("{cname} complete stadium expansion"),
                        format!("{cname} have opened their expanded stadium, taking capacity to {cap}."),
                        if same_league { 3 } else { 2 },
                    );
                }
            }
        }
    }
}

fn weekly_ai(world: &mut World, career: &mut Career, user: Option<Id>) {
    let today = career.date;
    let week_ago = today.add_days(-7);
    let mut home_games: BTreeMap<Id, usize> = BTreeMap::new();
    for f in &career.season.fixtures {
        if f.date <= today && f.date > week_ago {
            *home_games.entry(f.home).or_default() += 1;
        }
    }

    let club_ids: Vec<Id> = world.clubs.iter().map(|c| c.id).filter(|&id| Some(id) != user).collect();
    const REPAIR_ORDER: [Kind; 12] = [
        Kind::Pitch,
        Kind::TrainingGround,
        Kind::TrainingEquipment,
        Kind::MedicalCentre,
        Kind::Stadium,
        Kind::Gym,
        Kind::LockerRoom,
        Kind::Canteen,
        Kind::Office,
        Kind::ClubShop,
        Kind::TeamBus,
        Kind::GuestHouse,
    ];

    for club in club_ids {
        ensure_ai_club(world, career, club);
        let games = home_games.get(&club).copied().unwrap_or(0);
        let t = tier(world, club);
        let upkeep_cost = {
            let Some(ai) = career.facilities.ai_clubs.get_mut(&club) else { continue };
            let busy: Vec<Kind> = ai.projects.iter().map(|p| p.kind).collect();
            for f in ai.items.values_mut() {
                if f.level == 0 || busy.contains(&f.kind) {
                    continue;
                }
                let extra = if matches!(f.kind, Kind::Pitch | Kind::Stadium | Kind::LockerRoom) { games as f32 * 0.4 } else { 0.0 };
                f.condition = (f.condition - f.kind.wear() - extra).max(0.0);
            }
            upkeep_for_items(t, &ai.items)
        };
        if upkeep_cost > 0 {
            pay_club(world, career, club, upkeep_cost);
        }

        // Autonomous repairs: healthy clubs maintain facilities proactively;
        // cash-strapped or embargoed clubs defer maintenance and suffer decay.
        let project_count = career.facilities.ai_clubs.get(&club).map(|a| a.projects.len()).unwrap_or(0);
        if project_count >= 2 {
            continue;
        }
        let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
        let embargoed = super::extra::fairplay::club_embargo(career, club).is_some();
        let mut chosen: Option<(Kind, u8, i64)> = None;
        if let Some(ai) = career.facilities.ai_clubs.get(&club) {
            for &kind in &REPAIR_ORDER {
                if (kind == Kind::Stadium && stands::busy(world, club)) || estate::moving_for(career, club, kind) || ai.projects.iter().any(|p| p.kind == kind)
                {
                    continue;
                }
                let Some(f) = ai.items.get(&kind) else { continue };
                if f.level == 0 {
                    continue;
                }
                let core = matches!(kind, Kind::Pitch | Kind::TrainingGround | Kind::TrainingEquipment | Kind::MedicalCentre | Kind::Stadium);
                let cost = repair_cost_for(world, club, kind, f.level, f.condition);
                let threshold = if !embargoed && balance >= cost * 3 {
                    if core {
                        58.0
                    } else {
                        45.0
                    }
                } else if !embargoed && core && balance >= cost * 2 {
                    42.0
                } else if embargoed && core && balance >= cost * 4 {
                    38.0
                } else {
                    // Cash-strapped club defers repair and lets condition wear down.
                    continue;
                };
                if f.condition < threshold {
                    chosen = Some((kind, f.level, cost));
                    break;
                }
            }
        }
        if let Some((kind, lvl, cost)) = chosen {
            pay_club(world, career, club, cost);
            let days = (kind.build_days(1) / 4).max(1);
            if let Some(ai) = career.facilities.ai_clubs.get_mut(&club) {
                ai.projects.push(Project { kind, action: Action::Repair, to_level: lvl, cost, started: today, done: today.add_days(days) });
            }
        }
    }
}

fn monthly_ai_upgrades(world: &mut World, career: &mut Career, user: Option<Id>) {
    let today = career.date;
    let user_comp = world.club(career.club_id).map(|c| c.competition_id);
    let club_ids: Vec<Id> = world.clubs.iter().map(|c| c.id).filter(|&id| Some(id) != user).collect();
    const UPGRADE_ORDER: [Kind; 10] = [
        Kind::TrainingGround,
        Kind::TrainingEquipment,
        Kind::Pitch,
        Kind::MedicalCentre,
        Kind::Stadium,
        Kind::Gym,
        Kind::LockerRoom,
        Kind::ClubShop,
        Kind::Office,
        Kind::Canteen,
    ];
    let mut news_posted = 0usize;

    for club in club_ids {
        ensure_ai_club(world, career, club);
        if super::extra::clubhouse::club_takeover_freeze(career, club).is_some() {
            continue;
        }
        if super::extra::fairplay::club_embargo(career, club).is_some() {
            continue;
        }
        if career.facilities.ai_clubs.get(&club).is_some_and(|a| a.projects.iter().any(|p| p.action == Action::Upgrade)) {
            continue;
        }
        let Some((cname, t, rep, balance, comp, owner_id)) =
            world.club(club).map(|c| (c.name.clone(), c.tier, c.reputation, c.finances.balance, c.competition_id, c.owner_id))
        else {
            continue;
        };
        let (owner_wealth, ambition) = world.owner(owner_id).map(|o| (o.wealth, o.personality.ambition)).unwrap_or((0, 45));

        let mut picked: Option<(Kind, u8, i64, bool)> = None;
        if let Some(ai) = career.facilities.ai_clubs.get(&club) {
            for &kind in &UPGRADE_ORDER {
                if (kind == Kind::Stadium && stands::busy(world, club)) || estate::moving_for(career, club, kind) || ai.projects.iter().any(|p| p.kind == kind)
                {
                    continue;
                }
                let now = ai.items.get(&kind).map(|f| f.level).unwrap_or(0);
                if now >= 5 {
                    continue;
                }
                let usual = tier_level(kind, t);
                let is_catchup = now < usual;
                let next_level = now + 1;
                let cost = build_cost(world, club, kind, next_level);
                let max_target = if is_catchup {
                    usual
                } else if (t == 1 && (rep >= 78 || ambition >= 72)) || ambition >= 60 || balance >= cost * 4 || owner_wealth >= cost * 12 {
                    (usual + 1).min(5)
                } else {
                    usual
                };
                if now >= max_target {
                    continue;
                }
                let balance_ok = if is_catchup { balance >= cost * 2 } else { balance >= cost * 3 };
                let owner_backs = owner_wealth >= cost * 10 && ambition >= 55 && balance + owner_wealth >= cost * 2;
                if !balance_ok && !owner_backs {
                    continue;
                }
                let chance = if is_catchup {
                    0.22
                } else if owner_backs && ambition >= 75 {
                    0.16
                } else {
                    0.09
                };
                let mut rng = Rng::new(career.seed ^ hash_str(&format!("ai-fac-up-{club}-{kind:?}-{today}")));
                if rng.chance(chance) {
                    picked = Some((kind, next_level, cost, owner_backs));
                    break;
                }
            }
        }

        if let Some((kind, next_level, cost, owner_backs)) = picked {
            if balance < cost {
                if !owner_backs || !owner_covers_club(world, career, club, cost) {
                    continue;
                }
            }
            pay_club(world, career, club, cost);
            let done = today.add_days(kind.build_days(next_level));
            if let Some(ai) = career.facilities.ai_clubs.get_mut(&club) {
                ai.projects.push(Project { kind, action: Action::Upgrade, to_level: next_level, cost, started: today, done });
            }
            let same_league = Some(comp) == user_comp;
            if news_posted < 3
                && matches!(kind, Kind::Stadium | Kind::TrainingGround | Kind::MedicalCentre)
                && (same_league || t == 1 || (t == 2 && kind == Kind::Stadium))
            {
                let (headline, body) = if kind == Kind::Stadium {
                    (
                        format!("{cname} approve stadium expansion"),
                        format!("{cname} have green-lit a {} stadium expansion, scheduled for completion on {done}.", money(cost)),
                    )
                } else {
                    (
                        format!("{cname} invest in {}", kind.name().to_lowercase()),
                        format!(
                            "{cname} have approved a {} upgrade to their {} (level {} — {}).",
                            money(cost),
                            kind.name().to_lowercase(),
                            next_level,
                            level_name(next_level).to_lowercase()
                        ),
                    )
                };
                news::statement(career, news::Category::Club, club, headline, body, if same_league { 3 } else { 2 });
                news_posted += 1;
            }
        }
    }
}

fn finish_project(world: &mut World, career: &mut Career, p: &Project) {
    let year = career.date.year;
    let club = career.club_id;
    let mut capacity_note = String::new();
    if let Some(f) = career.facilities.items.get_mut(&p.kind) {
        let before = f.level;
        f.level = p.to_level;
        f.condition = 100.0;
        if p.action != Action::Repair {
            f.built = year;
        }
        if p.kind == Kind::Stadium && before != p.to_level {
            let stadium_id = world.club(club).map(|c| c.stadium_id);
            if let Some(s) = world.stadiums.iter_mut().find(|s| Some(s.id) == stadium_id) {
                let change = (f64::from(s.capacity) * 0.15).round() as u32 / 10 * 10;
                s.resize_bowl(if p.to_level > before { s.capacity + change } else { s.capacity.saturating_sub(change).max(1_000) });
                capacity_note = format!(" The ground now holds {} people.", s.capacity);
            }
        }
        if p.kind == Kind::Pitch {
            let stadium_id = world.club(club).map(|c| c.stadium_id);
            if let Some(s) = world.stadiums.iter_mut().find(|s| Some(s.id) == stadium_id) {
                if p.to_level >= 4 && s.surface == Surface::Grass {
                    s.surface = Surface::Hybrid;
                    capacity_note = " The new pitch is a hybrid surface.".into();
                }
            }
        }
    }
    let text = match p.action {
        Action::Repair => format!("The {} is repaired and back in full working order.", p.kind.name().to_lowercase()),
        Action::Remove => format!("The club no longer has a {}.", p.kind.name().to_lowercase()),
        _ if p.to_level == 0 => format!("The club no longer has a {}.", p.kind.name().to_lowercase()),
        _ => format!("The {} is now {} (level {}).{capacity_note}", p.kind.name().to_lowercase(), level_name(p.to_level).to_lowercase(), p.to_level),
    };
    note(career, text.clone());
    career.message("Facilities manager", &format!("Work finished: {}", p.kind.name().to_lowercase()), text);
}

fn start_project(world: &mut World, career: &mut Career, kind: Kind, action: Action, cost: i64) -> Project {
    let now = level(career, kind);
    let to_level = match action {
        Action::Repair => now,
        Action::Upgrade => (now + 1).min(5),
        Action::Downgrade => now.saturating_sub(1),
        Action::Remove => 0,
    };
    let days = match action {
        Action::Repair => (kind.build_days(1) / 4).max(1),
        Action::Upgrade => kind.build_days(to_level),
        Action::Downgrade | Action::Remove => (kind.build_days(1) / 3).max(1),
    };
    if cost > 0 {
        pay(world, career, cost);
    } else if cost < 0 {
        let club = career.club_id;
        super::credit(world, career, club, -cost, |l, v| l.facilities -= v);
    }
    let today = career.date;
    let p = Project { kind, action, to_level, cost, started: today, done: today.add_days(days) };
    career.facilities.projects.push(p.clone());
    note(career, format!("{} started: ready {}.", action.verb(kind, now), talk::day_text(p.done)));
    p
}

// ---------------------------------------------------------------- changes

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    StadiumDesign {
        club: Id,
        plan: stands::ChangeSet,
        expected: i64,
    },
    Masterplan {
        club: Id,
        revision: u32,
        layout: estate::Layout,
        expected: i64,
    },
    /// Do it now, or send it to the board when it is big works.
    Act {
        facility: Kind,
        action: Action,
    },
    /// Take a proposal back before the board sees it.
    Withdraw {
        id: u32,
    },
    /// Book a board meeting for the waiting proposals.
    BookMeeting,
    /// Answer a situation.
    Answer {
        id: u32,
        answer: Answer,
    },
}

fn allowed(career: &Career, kind: Kind, action: Action) -> Result<(), String> {
    if career.sacked {
        return Err("The career is over.".into());
    }
    if !career.seat.at_club() || career.seat.person.is_some() {
        return Err("Only the owner, director or manager deals with the club's facilities.".into());
    }
    if estate::moving(career, kind) {
        return Err("This facility is being relocated.".into());
    }
    let now = level(career, kind);
    if career.facilities.projects.iter().any(|p| p.kind == kind) {
        return Err(format!("Work is already going on at the {}.", kind.name().to_lowercase()));
    }
    if career.facilities.proposals.iter().any(|p| p.kind == kind) {
        return Err(format!("The {} is already waiting for the board.", kind.name().to_lowercase()));
    }
    match action {
        Action::Repair if now == 0 => Err(format!("The club has no {}.", kind.name().to_lowercase())),
        Action::Repair if condition(career, kind) >= 95.0 => Err("It is in full working order already.".into()),
        Action::Upgrade if now >= 5 => Err("That is already as good as it gets.".into()),
        Action::Downgrade if now == 0 => Err(format!("The club has no {}.", kind.name().to_lowercase())),
        Action::Downgrade if now == 1 && !kind.optional() => Err("The club cannot go lower than basic.".into()),
        Action::Downgrade if now == 1 => Err("To go below basic, get rid of it.".into()),
        Action::Remove if !kind.optional() => Err("The club cannot do without that.".into()),
        Action::Remove if now == 0 => Err(format!("The club has no {}.", kind.name().to_lowercase())),
        _ => Ok(()),
    }
}

/// Whether this seat can do it on the spot (otherwise it goes to the board).
pub fn on_the_spot(world: &World, career: &Career, kind: Kind, action: Action) -> bool {
    if major(world, career, kind, action) {
        return false;
    }
    career.seat.owner || career.seat.director || kind.football()
}

pub fn apply(world: &mut World, career: &mut Career, change: Change) -> Result<String, String> {
    ensure(world, career);
    match change {
        Change::StadiumDesign { club, plan, expected } => stands::submit(world, career, club, plan, expected),
        Change::Masterplan { club, revision, layout, expected } => estate::submit(world, career, club, revision, layout, expected),
        Change::Act { facility, action } => {
            if facility == Kind::Stadium
                && (stands::busy(world, career.club_id) || career.facilities.estate_request.as_ref().is_some_and(|p| p.stadium.is_some()))
            {
                return Err("Stadium design work is already pending.".into());
            }
            allowed(career, facility, action)?;
            let cost = cost(world, career, facility, action);
            let verb = action.verb(facility, level(career, facility));
            if on_the_spot(world, career, facility, action) {
                if cost > 0 {
                    let balance = world.club(career.club_id).map(|c| c.finances.balance).unwrap_or(0);
                    if career.seat.owner {
                        if !owner_covers(world, career, cost) {
                            return Err(format!("Neither the club nor you have {} to spare.", money(cost)));
                        }
                    } else if balance < cost {
                        return Err(format!("The club has {} and this costs {}. Put it to the board instead.", money(balance), money(cost)));
                    }
                }
                let p = start_project(world, career, facility, action, cost);
                let price = if cost > 0 {
                    format!(" It costs {}.", money(cost))
                } else if cost < 0 {
                    format!(" The club gets {} back.", money(-cost))
                } else {
                    String::new()
                };
                Ok(format!("Done: {}.{price} Ready {}.", verb.to_lowercase(), talk::day_text(p.done)))
            } else {
                if let Some(b) = super::extra::clubhouse::takeover_freeze(career) {
                    return Err(format!(
                        "The board has paused major facility approvals while takeover talks with {} are under way (decision expected by {}).",
                        b.name, b.completes
                    ));
                }
                career.facilities.next_id += 1;
                let id = career.facilities.next_id;
                let today = career.date;
                career.facilities.proposals.push(Proposal { id, kind: facility, action, cost, proposed: today, meeting: None });
                note(career, format!("Put to the board: {} ({}).", verb.to_lowercase(), money(cost.abs())));
                let meeting = attach_meeting(world, career);
                Ok(match meeting {
                    Some(d) => format!("This is big works ({}), so it goes to the board. It is on the agenda for the board meeting {}.", money(cost.abs()), d),
                    None => format!(
                        "This is big works ({}), so it goes to the board. No board meeting could be booked yet; book one from Schedule.",
                        money(cost.abs())
                    ),
                })
            }
        }
        Change::Withdraw { id } => {
            if career.facilities.estate_request.as_ref().is_some_and(|p| p.id == id) {
                career.facilities.estate_request = None;
                return Ok("Masterplan withdrawn.".into());
            }
            let before = career.facilities.proposals.len();
            career.facilities.proposals.retain(|p| p.id != id);
            if career.facilities.proposals.len() == before {
                return Err("No such proposal.".into());
            }
            Ok("Taken off the board's agenda.".into())
        }
        Change::BookMeeting => {
            if !has_proposals(career) {
                return Err("Nothing is waiting for the board.".into());
            }
            match attach_meeting(world, career) {
                Some(d) => Ok(format!("The proposals will go to the board meeting {d}.")),
                None => Err("No board meeting could be booked. Try Schedule.".into()),
            }
        }
        Change::Answer { id, answer: a } => answer(world, career, id, a),
    }
}

/// Puts waiting proposals on the next board meeting, booking one if there
/// is none. Returns when it is.
fn attach_meeting(world: &World, career: &mut Career) -> Option<String> {
    let today = career.date;
    let next = career
        .agenda
        .entries
        .iter()
        .filter(|e| e.kind == DiaryKind::BoardMeeting && e.status == agenda::Status::Planned && e.date >= today)
        .min_by_key(|e| (e.date, e.slot))
        .map(|e| (e.id, e.date, e.slot));
    let (id, date, slot) = match next {
        Some(n) => n,
        None => {
            let (date, slot) = *agenda::suggest(career, DiaryKind::BoardMeeting, false, 1).first()?;
            let id = agenda::book(
                world,
                career,
                agenda::Booking { kind: DiaryKind::BoardMeeting, date, slot, invitees: None, urgent: false, auto: false, club: None, minute: None, now: false },
            )
            .ok()?;
            (id, date, slot)
        }
    };
    for p in career.facilities.proposals.iter_mut() {
        if p.meeting.is_none() {
            p.meeting = Some(id);
        }
    }
    if let Some(p) = &mut career.facilities.estate_request {
        p.meeting.get_or_insert(id);
    }
    Some(format!("{} ({})", talk::day_text(date), slot.title().to_lowercase()))
}

/// The board meeting goes through the facility proposals. `weight` is below
/// 1 when a delegate presents them.
pub fn board_decides(world: &mut World, career: &mut Career, weight: f32) -> String {
    ensure(world, career);
    let proposals = std::mem::take(&mut career.facilities.proposals);
    if proposals.is_empty() && career.facilities.estate_request.is_none() {
        return "There were no facility plans to put to the board.".into();
    }
    let club = career.club_id;
    let confidence = career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(50.0);
    let mut lines = Vec::new();
    for p in proposals {
        let verb = p.action.verb(p.kind, level(career, p.kind));
        if career.facilities.projects.iter().any(|w| w.kind == p.kind) {
            lines.push(format!("{verb}: put off, work is already going on there."));
            continue;
        }
        let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
        let owner = world.club(club).and_then(|c| world.owner(c.owner_id));
        let reason = if p.kind == Kind::Stadium && stands::busy(world, club) {
            Some("there is work at the stadium")
        } else if career.seat.owner {
            // The owner chairs the board; it signs off if the money is there.
            let wealth = owner.map(|o| o.wealth).unwrap_or(0);
            (p.cost > 0 && balance + wealth < p.cost).then_some("neither the club nor you have the money")
        } else if super::extra::clubhouse::takeover_freeze(career).is_some() {
            Some("major facility decisions are paused while takeover talks are under way")
        } else {
            let backs = owner.is_some_and(|o| o.wealth >= p.cost * 10 && o.personality.ambition >= 50);
            let needed = if weight < 1.0 { 50.0 } else { 40.0 };
            if p.cost > 0 && balance < p.cost * 2 && !backs {
                Some("the club cannot afford it right now")
            } else if confidence < needed && p.action == Action::Upgrade {
                Some("the board wants results before it spends on buildings")
            } else {
                None
            }
        };
        match reason {
            Some(why) => {
                note(career, format!("The board said no to: {}. Reason: {why}.", verb.to_lowercase()));
                lines.push(format!("{verb}: turned down, {why}."));
            }
            None => {
                if p.cost > 0 && !owner_covers(world, career, p.cost) {
                    lines.push(format!("{verb}: turned down, the money is not there."));
                    continue;
                }
                let w = start_project(world, career, p.kind, p.action, p.cost);
                lines.push(format!("{verb}: approved ({}), ready {}.", money(p.cost.abs()), talk::day_text(w.done)));
            }
        }
    }
    if let Some(result) = estate::decide(world, career, weight) {
        lines.push(result);
    }
    let text = format!("Facility plans. {}", lines.join(" "));
    career.message("Board", "Board decisions on facilities", lines.join("\n"));
    text
}

pub fn has_proposals(career: &Career) -> bool {
    !career.facilities.proposals.is_empty() || career.facilities.estate_request.is_some()
}

// ---------------------------------------------------------------- situations

struct Template {
    kind: Kind,
    title: &'static str,
    text: &'static str,
    /// Share of the facility's full repair-cost scale.
    scale: f64,
}

const TEMPLATES: [Template; 16] = [
    Template {
        kind: Kind::Pitch,
        title: "Waterlogged goalmouth",
        text: "The drainage at one end has failed. After the rain the goalmouth is a bog, and the referee may not pass it for the next home game.",
        scale: 0.5,
    },
    Template {
        kind: Kind::Pitch,
        title: "Bare patches on the pitch",
        text: "The middle of the pitch is bare and bumpy. It needs reseeding and more lights, or it will only get worse.",
        scale: 0.35,
    },
    Template {
        kind: Kind::Stadium,
        title: "Broken seats in the stand",
        text: "A row of seats in the family stand has cracked. Safety officers want them replaced before they sell those tickets again.",
        scale: 0.08,
    },
    Template {
        kind: Kind::Stadium,
        title: "Leak in the roof",
        text: "Water is coming through the roof over the main stand and dripping onto the hospitality boxes.",
        scale: 0.12,
    },
    Template {
        kind: Kind::TrainingGround,
        title: "Training pitch flooded",
        text: "Pitch two at the training ground is under water. The coaches are squeezing two groups onto one pitch.",
        scale: 0.15,
    },
    Template {
        kind: Kind::TrainingEquipment,
        title: "GPS vests stopped working",
        text: "Half the GPS vests will not charge. The fitness staff are guessing the players' workload.",
        scale: 0.8,
    },
    Template {
        kind: Kind::TrainingEquipment,
        title: "Goals falling apart",
        text: "Two of the training goals have rusted through and one net is in shreds. The players have started to complain.",
        scale: 0.6,
    },
    Template {
        kind: Kind::Gym,
        title: "Treadmill broken",
        text: "The main treadmill and one of the bikes are broken. Players waiting for machines are cutting their sessions short.",
        scale: 0.6,
    },
    Template {
        kind: Kind::MedicalCentre,
        title: "Ice bath leaking",
        text: "The ice bath is leaking and the physios are using bins of ice instead. Recovery sessions are taking twice as long.",
        scale: 0.5,
    },
    Template {
        kind: Kind::LockerRoom,
        title: "No hot water",
        text: "The boiler in the dressing rooms has packed in. The players showered cold after training and are not happy.",
        scale: 0.7,
    },
    Template {
        kind: Kind::Office,
        title: "Computers keep crashing",
        text: "The office computers are old and crash every day. The analysts lost a morning's work on the next opponent.",
        scale: 0.6,
    },
    Template {
        kind: Kind::Canteen,
        title: "Kitchen fridge failed",
        text: "The big fridge in the kitchen has failed. The chef has had to throw food away and is cooking from the freezer.",
        scale: 0.7,
    },
    Template {
        kind: Kind::GuestHouse,
        title: "Damp in the guest house",
        text: "Two rooms in the guest house have damp and mould. The young players staying there have told their parents.",
        scale: 0.4,
    },
    Template {
        kind: Kind::TeamBus,
        title: "Team bus failed its check",
        text: "The team bus failed its safety check. Until it is fixed the club is hiring coaches for away trips.",
        scale: 0.5,
    },
    Template {
        kind: Kind::ClubShop,
        title: "Shop till system down",
        text: "The tills in the club shop are down and only take cash. Sales have dropped this week.",
        scale: 0.8,
    },
    Template {
        kind: Kind::LockerRoom,
        title: "Lockers broken into",
        text: "Someone forced three lockers at the training ground. The players want proper locks and a camera.",
        scale: 0.5,
    },
];

/// Who tells the player about a problem with this facility.
fn reporter(world: &World, career: &Career, kind: Kind) -> (String, Option<Id>) {
    let role = match kind {
        Kind::MedicalCentre => Some(StaffRole::Physio),
        Kind::Gym => Some(StaffRole::FitnessCoach),
        Kind::TrainingEquipment | Kind::TrainingGround => Some(StaffRole::Coach),
        Kind::LockerRoom => Some(StaffRole::AssistantManager),
        Kind::Office => Some(StaffRole::Analyst),
        _ => None,
    };
    if let Some(s) = role.and_then(|r| world.club_staff(career.club_id).find(|s| s.role == r)) {
        return (s.person.full_name(), Some(s.id));
    }
    let title = match kind {
        Kind::Pitch | Kind::TrainingGround => "Head groundsman",
        Kind::Stadium => "Stadium manager",
        Kind::Canteen => "Head chef",
        Kind::GuestHouse => "Guest house warden",
        Kind::TeamBus => "Team bus driver",
        Kind::ClubShop => "Shop manager",
        _ => "Facilities manager",
    };
    (title.into(), None)
}

/// The player has just arrived somewhere: sometimes a problem is waiting.
/// Returns what the player is told, if anything.
pub fn on_arrival(world: &World, career: &mut Career, place: Place) -> Option<String> {
    if !career.seat.at_club() || career.seat.person.is_some() || career.sacked {
        return None;
    }
    ensure(world, career);
    let today = career.date;
    if career.facilities.last_roll == Some(today) || career.facilities.situations.len() >= SITUATIONS_OPEN() {
        return None;
    }
    if agenda::place(career) != place || career.agenda.now.as_ref().is_some_and(|n| n.away.is_some()) {
        return None;
    }
    let busy: Vec<Kind> = career.facilities.projects.iter().map(|p| p.kind).collect();
    let open: Vec<Kind> = career.facilities.situations.iter().map(|s| s.kind).collect();
    let options: Vec<&Template> = TEMPLATES
        .iter()
        .filter(|t| t.kind.places().contains(&place) && level(career, t.kind) > 0 && !busy.contains(&t.kind) && !open.contains(&t.kind))
        .collect();
    if options.is_empty() {
        return None;
    }
    career.facilities.last_roll = Some(today);
    let mut rng = Rng::new(career.seed).fork(&format!("facility-situation-{today}-{place:?}"));
    // Worn facilities break more often.
    let weights: Vec<f64> = options.iter().map(|t| 0.3 + f64::from((100.0 - condition(career, t.kind)) / 100.0).powi(2) * 3.0).collect();
    let worst = options.iter().map(|t| condition(career, t.kind)).fold(100.0f32, f32::min);
    let chance = 0.08 + f64::from((70.0 - worst).max(0.0) / 100.0);
    if !rng.chance(chance.min(0.45)) {
        return None;
    }
    let t = options[rng.weighted_index(&weights)];
    let (from, staff_id) = reporter(world, career, t.kind);
    let full = round_money((unit(world, career.club_id) as f64 * t.kind.weight() * f64::from(level(career, t.kind)) * t.scale * 0.15) as i64).max(1_000);
    career.facilities.next_id += 1;
    let s = Situation {
        id: career.facilities.next_id,
        kind: t.kind,
        date: today,
        place,
        from: from.clone(),
        staff_id,
        title: t.title.into(),
        text: t.text.into(),
        fix_cost: full,
        patch_cost: round_money(full / 4).max(500),
        expires: today.add_days(SITUATION_DAYS()),
    };
    let says = format!("{from} finds you: {} {}", s.title.to_lowercase(), s.text);
    note(career, format!("{}: {} ({from}).", place.title(), s.title));
    career.facilities.situations.push(s);
    Some(format!("{says} Deal with it on the Facilities screen."))
}

fn answer(world: &mut World, career: &mut Career, id: u32, a: Answer) -> Result<String, String> {
    let s = career.facilities.situations.iter().find(|s| s.id == id).cloned().ok_or("That has already been dealt with.")?;
    let fix_here = on_the_spot_cost(world, career, s.kind, s.fix_cost);
    let (cost, gain, line) = match a {
        Answer::Fix if !fix_here => {
            // Beyond this seat's say: it goes to the board as a repair.
            career.facilities.situations.retain(|x| x.id != id);
            if !career.facilities.proposals.iter().any(|p| p.kind == s.kind) && !career.facilities.projects.iter().any(|p| p.kind == s.kind) {
                career.facilities.next_id += 1;
                let pid = career.facilities.next_id;
                let today = career.date;
                career.facilities.proposals.push(Proposal { id: pid, kind: s.kind, action: Action::Repair, cost: s.fix_cost, proposed: today, meeting: None });
            }
            let when = attach_meeting(world, career).map(|d| format!(" It is on the agenda for {d}.")).unwrap_or_default();
            note(career, format!("{}: passed to the board.", s.title));
            if let Some(sid) = s.staff_id {
                relations::adjust(career, Who::Staff(sid), Who::User, 1, 0, 0);
            }
            return Ok(format!("That is beyond what you can sign off, so you have put the repair to the board.{when}"));
        }
        Answer::Fix => (s.fix_cost, 45.0, "fixed properly"),
        Answer::Patch => (s.patch_cost, 12.0, "patched up for now"),
        Answer::Leave => (0, -8.0, "left as it is"),
    };
    if cost > 0 {
        let balance = world.club(career.club_id).map(|c| c.finances.balance).unwrap_or(0);
        let ok = if career.seat.owner { owner_covers(world, career, cost) } else { balance >= cost };
        if !ok {
            return Err(format!("The club cannot find {} right now.", money(cost)));
        }
        pay(world, career, cost);
    }
    career.facilities.situations.retain(|x| x.id != id);
    if let Some(f) = career.facilities.items.get_mut(&s.kind) {
        f.condition = (f.condition + gain).clamp(0.0, 100.0);
    }
    // The person who raised it notices what you did.
    if let Some(sid) = s.staff_id {
        let trust = match a {
            Answer::Fix => 2,
            Answer::Patch => 0,
            Answer::Leave => -2,
        };
        relations::adjust(career, Who::Staff(sid), Who::User, trust, 0, 0);
    }
    if a == Answer::Leave && s.kind.football() {
        for p in world.squad(career.club_id).map(|p| p.id).collect::<Vec<_>>() {
            career.talk.shift_mood(p, -1);
        }
    }
    let price = if cost > 0 { format!(" ({})", money(cost)) } else { String::new() };
    note(career, format!("{}: {line}{price}.", s.title));
    Ok(format!("{}: {line}{price}.", s.title))
}

fn on_the_spot_cost(world: &World, career: &Career, kind: Kind, cost: i64) -> bool {
    if cost > spot_limit(world, career) {
        return false;
    }
    career.seat.owner || career.seat.director || kind.football()
}

// ---------------------------------------------------------------- view

#[derive(Debug, Clone, Serialize)]
pub struct ActionOption {
    pub action: Action,
    pub label: String,
    pub cost: i64,
    /// Done on the spot (else it goes to the board).
    pub on_the_spot: bool,
    /// Why it cannot be done, if it cannot.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FacilityRow {
    pub kind: Kind,
    pub name: &'static str,
    pub description: &'static str,
    pub affects: &'static str,
    pub level: u8,
    pub level_name: &'static str,
    pub usual: u8,
    pub condition: u8,
    pub condition_word: &'static str,
    pub built: i32,
    pub optional: bool,
    pub building: bool,
    pub places: Vec<&'static str>,
    pub work: Option<Project>,
    pub waiting: Option<u32>,
    pub actions: Vec<ActionOption>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProposalRow {
    pub id: u32,
    pub kind: Option<Kind>,
    pub label: String,
    pub cost: i64,
    pub proposed: Date,
    pub meeting: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SituationRow {
    #[serde(flatten)]
    pub situation: Situation,
    pub place_title: &'static str,
    /// Fixing it is beyond this seat: it would go to the board.
    pub fix_to_board: bool,
    pub days_left: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SatelliteOption {
    pub nation: String,
    pub nation_name: String,
    pub city: String,
    pub youth_rating: u8,
    pub build_cost: i64,
    pub upkeep_weekly: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FacilitiesView {
    pub estate: estate::View,
    pub club: String,
    pub seat: &'static str,
    pub can_act: bool,
    pub spot_limit: i64,
    pub balance: i64,
    pub upkeep_weekly: i64,
    pub training_ground: String,
    pub stadium: Option<crate::model::Stadium>,
    pub facilities: Vec<FacilityRow>,
    pub proposals: Vec<ProposalRow>,
    pub situations: Vec<SituationRow>,
    pub projects: Vec<Project>,
    pub statues: Vec<Statue>,
    pub satellites: Vec<SatelliteAcademy>,
    pub statue_cost: i64,
    pub statue_candidates: Vec<(String, String)>,
    pub satellite_options: Vec<SatelliteOption>,
    pub log: Vec<(Date, String)>,
    pub training_factor: f64,
    pub rules: Vec<String>,
}

pub fn statue_cost(world: &World, club: Id) -> i64 {
    let t = tier_index(tier(world, club));
    UNIT_COST()[t] * 2
}

pub fn satellite_cost(world: &World, club: Id, youth_rating: u8) -> (i64, i64) {
    let t = tier_index(tier(world, club));
    let mult = 0.7 + f64::from(youth_rating) / 100.0;
    let build = ((UNIT_COST()[t] as f64 * 6.0 * mult) / 10_000.0).round() as i64 * 10_000;
    let wk = ((UNIT_UPKEEP()[t] as f64 * 3.5 * mult) / 500.0).round() as i64 * 500;
    (build.max(150_000), wk.max(1_500))
}

/// Request the board to build a statue outside the stadium honouring a club legend.
pub fn request_statue(world: &mut World, career: &mut Career, honouree: &str, role: &str) -> Result<String, String> {
    if !career.seat.at_club() || career.sacked {
        return Err("You must be at a club to request a statue.".into());
    }
    let name = honouree.trim();
    if name.is_empty() {
        return Err("Enter who the statue should honour.".into());
    }
    let role = if role.trim().is_empty() { "Club Legend" } else { role.trim() };
    if career.facilities.statues.iter().any(|s| s.honouree.eq_ignore_ascii_case(name)) {
        return Err(format!("There is already a statue of {name} outside the stadium."));
    }
    if career.facilities.statues.len() >= 6 {
        return Err("The stadium plaza already holds six statues.".into());
    }
    let club = career.club_id;
    let cost = statue_cost(world, club);
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    if balance < cost {
        return Err(format!("The club needs {} in the bank to commission the statue.", money(cost)));
    }
    // Board approval check (owners approve directly; managers/directors need solid board confidence).
    let board_conf = career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(60.0);
    if !career.seat.owner && board_conf < 45.0 {
        return Err("The board declined the statue request — improve board confidence first.".into());
    }
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= cost;
        c.fan_base = (f64::from(c.fan_base) * 1.02).round() as u32;
        c.reputation = c.reputation.saturating_add(1).min(99);
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += cost;
    }
    career.facilities.next_id += 1;
    let id = career.facilities.next_id;
    let today = career.date;
    career.facilities.statues.push(Statue { id, honouree: name.to_string(), role: role.to_string(), built_date: today, cost });
    let msg = format!("Unveiled a bronze statue of {name} ({role}) outside the stadium ({}).", money(cost));
    career.facilities.log.push((today, msg.clone()));
    if career.facilities.log.len() > LOG_KEPT {
        career.facilities.log.remove(0);
    }
    let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
    crate::career::news::press(
        world,
        career,
        "Statue unveiled",
        &format!("{cname} have unveiled a permanent statue honouring {name} ({role}) outside the stadium to cheers from supporters."),
        vec![club],
        vec![],
    );
    Ok(msg)
}

/// Request the board to build a satellite youth academy in another country or city.
pub fn request_satellite_academy(world: &mut World, career: &mut Career, nation: &str, city: &str) -> Result<String, String> {
    if !career.seat.at_club() || career.sacked {
        return Err("You must be at a club to request a satellite youth academy.".into());
    }
    let nation = nation.trim().to_uppercase();
    let city = city.trim();
    if nation.is_empty() || city.is_empty() {
        return Err("Choose a country and city for the satellite youth academy.".into());
    }
    if career.facilities.satellites.len() >= 3 {
        return Err("The club can operate at most three satellite youth academies.".into());
    }
    if career.facilities.satellites.iter().any(|s| s.nation == nation && s.city.eq_ignore_ascii_case(city)) {
        return Err(format!("The club already runs a satellite academy in {city}."));
    }
    let club = career.club_id;
    let yr = world.nations.iter().find(|n| n.code == nation).map(|n| n.record.youth_rating).unwrap_or(55);
    let (cost, wk) = satellite_cost(world, club, yr);
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    if balance < cost {
        return Err(format!("The club needs {} to open a satellite academy in {city}.", money(cost)));
    }
    let board_conf = career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(60.0);
    if !career.seat.owner && board_conf < 50.0 {
        return Err("The board turned down the satellite academy proposal — earn stronger backing first.".into());
    }
    let nation_name = world.nation_name(&nation);
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= cost;
        c.fan_base = (f64::from(c.fan_base) * 1.03).round() as u32;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += cost;
    }
    career.facilities.next_id += 1;
    let id = career.facilities.next_id;
    let today = career.date;
    career.facilities.satellites.push(SatelliteAcademy {
        id,
        nation: nation.clone(),
        nation_name: nation_name.clone(),
        city: city.to_string(),
        built_date: today,
        cost,
        upkeep_weekly: wk,
    });
    let msg = format!("Opened satellite youth academy in {city}, {nation_name} ({} build, {}/wk upkeep).", money(cost), money(wk));
    career.facilities.log.push((today, msg.clone()));
    if career.facilities.log.len() > LOG_KEPT {
        career.facilities.log.remove(0);
    }
    let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
    crate::career::news::press(
        world,
        career,
        "Overseas academy launched",
        &format!("{cname} have opened a new satellite youth academy in {city}, {nation_name}, widening their talent pipeline."),
        vec![club],
        vec![],
    );
    Ok(msg)
}

fn meeting_text(career: &Career, id: Option<u32>) -> Option<String> {
    let e = career.agenda.entries.iter().find(|e| Some(e.id) == id)?;
    Some(format!("{} ({})", talk::day_text(e.date), e.slot.title().to_lowercase()))
}

pub fn view(world: &World, career: &Career) -> FacilitiesView {
    let club = career.club_id;
    let t = tier(world, club);
    let can_act = career.seat.at_club() && career.seat.person.is_none() && !career.sacked;
    let active_projects = projects_of(career, club);
    let facilities = Kind::ALL
        .iter()
        .map(|&kind| {
            let f = facility_of(career, club, kind).cloned().unwrap_or(Facility { kind, level: 0, condition: 0.0, built: 0 });
            let actions = [Action::Repair, Action::Upgrade, Action::Downgrade, Action::Remove]
                .iter()
                .filter(|&&a| match a {
                    Action::Repair | Action::Downgrade => f.level > 0,
                    Action::Remove => kind.optional() && f.level > 0,
                    Action::Upgrade => true,
                })
                .map(|&a| ActionOption {
                    action: a,
                    label: a.verb(kind, f.level),
                    cost: cost(world, career, kind, a),
                    on_the_spot: on_the_spot(world, career, kind, a),
                    blocked: if can_act { allowed(career, kind, a).err() } else { Some("Not your call in this seat.".into()) },
                })
                .collect();
            FacilityRow {
                kind,
                name: kind.name(),
                description: kind.description(),
                affects: kind.affects(),
                level: f.level,
                level_name: level_name(f.level),
                usual: tier_level(kind, t),
                condition: f.condition.round() as u8,
                condition_word: if f.level == 0 { "None" } else { condition_word(f.condition) },
                built: f.built,
                optional: kind.optional(),
                building: kind.building(),
                places: kind.places().iter().map(|p| p.title()).collect(),
                work: active_projects.iter().find(|p| p.kind == kind).cloned(),
                waiting: career.facilities.proposals.iter().find(|p| p.kind == kind).map(|p| p.id),
                actions,
            }
        })
        .collect();
    let proposals = career
        .facilities
        .proposals
        .iter()
        .map(|p| ProposalRow {
            id: p.id,
            kind: Some(p.kind),
            label: p.action.verb(p.kind, level(career, p.kind)),
            cost: p.cost,
            proposed: p.proposed,
            meeting: meeting_text(career, p.meeting),
        })
        .chain(career.facilities.estate_request.iter().map(|p| ProposalRow {
            id: p.id,
            kind: None,
            label: if p.stadium.is_some() { "Stadium design" } else { "Club Estate Masterplan" }.into(),
            cost: p.cost,
            proposed: p.proposed,
            meeting: meeting_text(career, p.meeting),
        }))
        .collect();
    let situations = career
        .facilities
        .situations
        .iter()
        .map(|s| SituationRow {
            situation: s.clone(),
            place_title: s.place.title(),
            fix_to_board: !on_the_spot_cost(world, career, s.kind, s.fix_cost),
            days_left: career.date.days_until(s.expires),
        })
        .collect();
    let seat = if career.seat.owner {
        "owner"
    } else if career.seat.director {
        "director"
    } else {
        "manager"
    };
    let limit = spot_limit(world, career);
    let mut rules = vec![
        format!("Small jobs up to {} you can sign off on the spot.", money(limit)),
        "Anything to the stadium or a building, or a bigger bill, goes to the next board meeting.".into(),
        "Condition wears down every week, faster for the pitch on home match weeks.".into(),
    ];
    if seat == "manager" {
        rules.insert(1, "As manager you look after the football side: pitch, equipment, gym, medical, dressing rooms, canteen and bus.".into());
    }
    if seat == "owner" {
        rules.push("You chair the board: it signs off big works when the club or you can pay.".into());
    }
    let mut log = career.facilities.log.clone();
    log.reverse();
    let mut statue_candidates: Vec<(String, String)> = Vec::new();
    let mut seen_names: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    // All-time career record holders at this club (including retired icons).
    let mut club_goals: BTreeMap<Id, u16> = BTreeMap::new();
    let mut club_apps: BTreeMap<Id, u16> = BTreeMap::new();
    for (&pid, lines) in &career.player_history {
        for l in lines {
            if l.club_id == club {
                *club_goals.entry(pid).or_default() += l.goals;
                *club_apps.entry(pid).or_default() += l.apps;
            }
        }
    }
    for p in world.squad(club) {
        if let Some(st) = career.players.get(&p.id) {
            *club_goals.entry(p.id).or_default() += st.goals;
            *club_apps.entry(p.id).or_default() += st.apps;
        }
    }
    if let Some((pid, g)) = club_goals.into_iter().filter(|(_, g)| *g >= 10).max_by_key(|&(_, g)| g) {
        let n = career.player_name(world, pid);
        if !n.starts_with("Player #") && seen_names.insert(n.clone()) {
            statue_candidates.push((n, format!("Club Top Scorer ({g} goals)")));
        }
    }
    if let Some((pid, a)) = club_apps.into_iter().filter(|(_, a)| *a >= 30).max_by_key(|&(_, a)| a) {
        let n = career.player_name(world, pid);
        if !n.starts_with("Player #") && seen_names.insert(n.clone()) {
            statue_candidates.push((n, format!("Club Icon ({a} apps)")));
        }
    }
    // Current top senior players & manager.
    let mut stars: Vec<&crate::model::Player> = world.squad(club).collect();
    stars.sort_by(|a, b| b.ability.cmp(&a.ability));
    for p in stars.into_iter().take(6) {
        let n = p.person.full_name();
        if seen_names.insert(n.clone()) {
            statue_candidates.push((n, format!("Club Star ({:?})", p.position)));
        }
    }
    if let Some(mgr_name) = career.profile.name() {
        if !mgr_name.is_empty() && seen_names.insert(mgr_name.clone()) {
            statue_candidates.push((mgr_name, "Manager".into()));
        }
    }
    let mut satellite_options: Vec<SatelliteOption> = Vec::new();
    for n in &world.nations {
        let city = world.cities.iter().filter(|c| c.nation == n.code).max_by_key(|c| c.population_k).map(|c| c.name.clone()).unwrap_or_else(|| n.name.clone());
        let yr = n.record.youth_rating.max(40);
        let (build_cost, upkeep_weekly) = satellite_cost(world, club, yr);
        satellite_options.push(SatelliteOption { nation: n.code.clone(), nation_name: n.name.clone(), city, youth_rating: yr, build_cost, upkeep_weekly });
    }
    satellite_options.sort_by(|a, b| b.youth_rating.cmp(&a.youth_rating).then(a.nation_name.cmp(&b.nation_name)));
    let sat_upkeep: i64 = career.facilities.satellites.iter().map(|s| s.upkeep_weekly).sum();
    FacilitiesView {
        estate: estate::view(world, career),
        club: world.club(club).map(|c| c.name.clone()).unwrap_or_default(),
        seat,
        can_act,
        spot_limit: limit,
        balance: world.club(club).map(|c| c.finances.balance).unwrap_or(0),
        upkeep_weekly: upkeep(world, career) + sat_upkeep,
        training_ground: training_ground_of(career, club).to_string(),
        stadium: world.club(club).and_then(|c| world.stadium(c.stadium_id)).cloned(),
        facilities,
        proposals,
        situations,
        projects: active_projects.to_vec(),
        statues: career.facilities.statues.clone(),
        satellites: career.facilities.satellites.clone(),
        statue_cost: statue_cost(world, club),
        statue_candidates,
        satellite_options,
        log,
        training_factor: (training_factor(world, career, club) * 1000.0).round() / 1000.0,
        rules,
    }
}

// ---------------------------------------------------------------- club info

#[derive(Debug, Clone, Serialize)]
pub struct Person {
    pub role: String,
    pub name: String,
    /// For links: "staff", "player", "owner" or "you".
    pub link: &'static str,
    pub id: Id,
}

#[derive(Debug, Clone, Serialize)]
pub struct Attendance {
    pub home_games: u16,
    pub average: u32,
    pub best: u32,
    pub fill_pct: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClubInfo {
    pub id: Id,
    pub name: String,
    pub short_name: String,
    pub nickname: String,
    pub code: String,
    pub founded: i32,
    pub age_years: i32,
    pub town: String,
    pub region: String,
    pub country: String,
    pub population_k: Option<u32>,
    pub competition: String,
    pub tier: u8,
    pub reputation: u8,
    pub fan_base: u32,
    pub colours: Vec<String>,
    pub stadium: Option<crate::model::Stadium>,
    pub training_ground: String,
    pub people: Vec<Person>,
    pub rivals: Vec<(Id, String)>,
    pub attendance: Attendance,
    /// Name, level name and condition word, for the facilities summary.
    pub facilities: Vec<(String, String, String)>,
    pub seasons_in_career: usize,
    pub trophies: usize,
    pub kit: super::view::KitView,
    pub away_kit: super::view::KitView,
    /// Registered name, status, supporters, money owed and stadium details.
    pub details: Vec<crate::database::Fact>,
}

pub fn club_info(world: &World, career: &Career, pack: &Pack) -> Option<ClubInfo> {
    let c = world.club(career.club_id)?;
    let mut people = Vec::new();
    if let Some(o) = world.owner(c.owner_id) {
        let you = if career.seat.owner { " (you)" } else { "" };
        people.push(Person { role: "Owner and chairman".into(), name: format!("{}{you}", o.person.full_name()), link: "owner", id: o.id });
    }
    let mut board: Vec<&crate::model::Staff> = world.club_board(c.id).collect();
    board.sort_by_key(|s| (StaffRole::BOARD.iter().position(|r| *r == s.role), s.id));
    for s in board {
        people.push(Person { role: s.role.title().into(), name: s.person.full_name(), link: "staff", id: s.id });
    }
    let order = [
        (StaffRole::Manager, "Manager"),
        (StaffRole::AssistantManager, "Assistant manager"),
        (StaffRole::Coach, "First-team coach"),
        (StaffRole::GoalkeepingCoach, "Goalkeeping coach"),
        (StaffRole::FitnessCoach, "Fitness coach"),
        (StaffRole::Physio, "Head physio"),
        (StaffRole::Scout, "Chief scout"),
        (StaffRole::Analyst, "Analyst"),
    ];
    let you = |seat: bool| seat.then(|| Person { role: String::new(), name: "You".into(), link: "you", id: 0 });
    if let Some(mut p) = you(career.seat.director) {
        p.role = "Director of football".into();
        people.push(p);
    }
    for (role, title) in order {
        if role == StaffRole::Manager {
            if let Some(mut p) = you(career.seat.manager) {
                p.role = title.into();
                people.push(p);
                continue;
            }
        }
        if let Some(s) = world.club_staff(c.id).filter(|s| s.role == role).max_by_key(|s| (s.reputation, std::cmp::Reverse(s.id))) {
            people.push(Person { role: title.into(), name: s.person.full_name(), link: "staff", id: s.id });
        }
    }
    if let Some(h) = super::academy::head(world, career, c.id) {
        people.push(Person { role: "Head of youth development".into(), name: h.person.full_name(), link: "staff", id: h.id });
    }
    if let Some(p) = super::dynamics::captain(world, career).and_then(|id| world.player(id)) {
        people.push(Person { role: "Captain".into(), name: p.person.full_name(), link: "player", id: p.id });
    }
    let (_, vice, third) = super::extra::captaincy::leaders(world, career);
    for (role, id) in [("Vice-captain", vice), ("Third captain", third)] {
        if let Some(p) = id.and_then(|id| world.player(id)) {
            people.push(Person { role: role.into(), name: p.person.full_name(), link: "player", id: p.id });
        }
    }
    let stadium = world.stadium(c.stadium_id).cloned();
    let crowds: Vec<u32> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.home == c.id && !f.neutral)
        .filter_map(|f| f.result.as_ref().map(|r| r.attendance))
        .filter(|a| *a > 0)
        .collect();
    let average = if crowds.is_empty() { 0 } else { (crowds.iter().map(|a| u64::from(*a)).sum::<u64>() / crowds.len() as u64) as u32 };
    let capacity = stadium.as_ref().map(|s| s.capacity).unwrap_or(0);
    let trophies = career.history.iter().map(|r| r.champions.iter().chain(r.cup_winners.iter()).filter(|(_, w)| *w == c.id).count()).sum();
    let facilities = items_of(career, c.id)
        .into_iter()
        .flat_map(|m| m.values())
        .filter(|f| f.level > 0)
        .map(|f| (f.kind.name().to_string(), level_name(f.level).to_string(), condition_word(f.condition).to_string()))
        .collect();
    let tg = training_ground_of(career, c.id);
    Some(ClubInfo {
        details: {
            let mut d = crate::database::club_background(world, c);
            d.extend(super::chronicle::club_facts(world, career, c.id));
            d
        },
        id: c.id,
        name: c.name.clone(),
        short_name: c.short_name.clone(),
        nickname: c.nickname.clone(),
        code: c.code.clone(),
        founded: c.founded,
        age_years: career.date.year - c.founded,
        town: c.town.clone(),
        region: c.region.clone(),
        country: world.meta.country.clone(),
        population_k: pack.towns.iter().find(|t| t.name == c.town).map(|t| t.population_k),
        competition: world.competition(c.competition_id).map(|x| x.name.clone()).unwrap_or_default(),
        tier: c.tier,
        reputation: c.reputation,
        fan_base: c.fan_base,
        colours: c.colours.clone(),
        stadium,
        training_ground: if tg.is_empty() { format!("{} training ground", c.town) } else { tg.to_string() },
        people,
        rivals: c.rival_ids.iter().filter_map(|id| world.club(*id).map(|r| (r.id, r.name.clone()))).collect(),
        attendance: Attendance {
            home_games: crowds.len() as u16,
            average,
            best: crowds.iter().copied().max().unwrap_or(0),
            fill_pct: if capacity > 0 { ((u64::from(average) * 100 / u64::from(capacity)).min(100)) as u8 } else { 0 },
        },
        facilities,
        seasons_in_career: career.history.len(),
        trophies,
        kit: super::view::kit(world, c.id, false),
        away_kit: super::view::kit(world, c.id, true),
    })
}
