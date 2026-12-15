//! What happened before the game starts, as a real-data world pack records
//! it: past seasons, honours, club records and awards (read-only history),
//! and the opening-day state a new career takes over (moves already agreed,
//! clauses still running, injuries and bans carried into the season).
//!
//! The sections sit at the top level of a pack's `world`, next to `players`
//! and `clubs`. Every one is optional: a generated world has none. Records
//! name clubs and players by id; a club or player outside the world is
//! named by text instead (`club_name`, `player_name` and so on).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Id, SquadStatus, StaffRole};
use crate::date::Date;

/// One season of a player's career before the start.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackSeason {
    pub year: i32,
    /// None for a club outside the world (see `club_name`).
    #[serde(default)]
    pub club_id: Option<Id>,
    #[serde(default)]
    pub club_name: Option<String>,
    #[serde(default)]
    pub competition_id: Option<Id>,
    #[serde(default)]
    pub loan: bool,
    #[serde(default)]
    pub apps: u16,
    #[serde(default)]
    pub goals: u16,
    #[serde(default)]
    pub assists: u16,
    #[serde(default)]
    pub average_rating: Option<f32>,
}

/// One season of a staff member's career before the start.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackStaffSeason {
    pub year: i32,
    #[serde(default)]
    pub club_id: Option<Id>,
    #[serde(default)]
    pub club_name: Option<String>,
    pub role: StaffRole,
}

/// How a player moved.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MoveKind {
    Permanent,
    Loan,
    Free,
}

/// A completed move before the start.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PastTransfer {
    pub date: Date,
    pub player_id: Id,
    #[serde(default)]
    pub from_club_id: Option<Id>,
    #[serde(default)]
    pub from_club_name: Option<String>,
    #[serde(default)]
    pub to_club_id: Option<Id>,
    #[serde(default)]
    pub to_club_name: Option<String>,
    pub kind: MoveKind,
    #[serde(default)]
    pub fee: i64,
}

/// A competition's final outcome in one past season.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompetitionYear {
    pub year: i32,
    #[serde(default)]
    pub winner_id: Option<Id>,
    #[serde(default)]
    pub winner_name: Option<String>,
    #[serde(default)]
    pub runner_up_id: Option<Id>,
    #[serde(default)]
    pub runner_up_name: Option<String>,
    #[serde(default)]
    pub top_scorer_name: Option<String>,
    #[serde(default)]
    pub top_scorer_player_id: Option<Id>,
    #[serde(default)]
    pub top_scorer_goals: Option<u16>,
}

/// A record held by one person ("most goals: 228").
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersonRecord {
    pub name: String,
    #[serde(default)]
    pub player_id: Option<Id>,
    pub value: u32,
}

/// A record transfer fee.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FeeRecord {
    pub player_name: String,
    #[serde(default)]
    pub player_id: Option<Id>,
    pub fee: i64,
    #[serde(default)]
    pub year: Option<i32>,
}

/// A club's record win.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WinRecord {
    #[serde(default)]
    pub date: Option<Date>,
    pub opponent_name: String,
    pub goals_for: u8,
    pub goals_against: u8,
    #[serde(default)]
    pub competition_name: Option<String>,
}

/// A club's record crowd.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AttendanceRecord {
    #[serde(default)]
    pub date: Option<Date>,
    #[serde(default)]
    pub opponent_name: Option<String>,
    pub attendance: u32,
}

/// A club's all-time records.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubRecords {
    #[serde(default)]
    pub record_scorer: Option<PersonRecord>,
    #[serde(default)]
    pub record_appearances: Option<PersonRecord>,
    #[serde(default)]
    pub record_fee_paid: Option<FeeRecord>,
    #[serde(default)]
    pub record_fee_received: Option<FeeRecord>,
    #[serde(default)]
    pub biggest_win: Option<WinRecord>,
    #[serde(default)]
    pub record_attendance: Option<AttendanceRecord>,
}

/// Who an award went to.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AwardWinner {
    /// "player" or "staff".
    pub kind: String,
    pub id: Id,
}

/// A season award before the start ("player_of_season", "golden_boot" and
/// so on: the kind is free text, shown as written).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PastAward {
    pub year: i32,
    #[serde(default)]
    pub competition_id: Option<Id>,
    pub kind: String,
    pub person: AwardWinner,
    #[serde(default)]
    pub club_id: Option<Id>,
    #[serde(default)]
    pub detail: Option<String>,
}

/// A move agreed before the start that completes during the career.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FutureTransfer {
    pub player_id: Id,
    pub from_club_id: Id,
    pub to_club_id: Id,
    pub kind: MoveKind,
    pub agreed: Date,
    pub completes: Date,
    #[serde(default)]
    pub fee: i64,
    /// Parts the fee is paid in, one a season (1 to 3).
    #[serde(default = "one")]
    pub installments: u8,
    #[serde(default)]
    pub sell_on_pct: u8,
    #[serde(default)]
    pub buy_back_fee: Option<i64>,
    pub wage_weekly: i64,
    pub contract_years: u8,
    pub role: SquadStatus,
}

fn one() -> u8 {
    1
}

/// A sell-on share a club still holds in a player.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SellOnClause {
    pub player_id: Id,
    pub beneficiary_club_id: Id,
    pub pct: u8,
}

/// A buy-back clause a former club still holds.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BuyBackClause {
    pub player_id: Id,
    pub club_id: Id,
    pub fee: i64,
    pub until: Date,
}

/// A part of an earlier fee still to be paid.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OwedInstallment {
    pub from_club_id: Id,
    pub to_club_id: Id,
    pub amount: i64,
    pub due: Date,
    #[serde(default)]
    pub player_name: String,
}

/// Clauses and payments running at the start.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ActiveClauses {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sell_on: Vec<SellOnClause>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buy_back: Vec<BuyBackClause>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub installments: Vec<OwedInstallment>,
}

impl ActiveClauses {
    pub fn is_empty(&self) -> bool {
        self.sell_on.is_empty() && self.buy_back.is_empty() && self.installments.is_empty()
    }
}

/// An injury a player carries into the start.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StartingInjury {
    pub player_id: Id,
    pub name: String,
    /// Body part ("knee", "hamstring" and so on).
    pub part: String,
    pub days_remaining: u16,
    pub total_days: u16,
    #[serde(default)]
    pub since: Option<Date>,
    #[serde(default)]
    pub recurrence: bool,
}

/// Where a ban applies.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BanScope {
    /// One competition (`competition_id`).
    Competition,
    /// The league of the player's club (the national association's ban).
    Domestic,
    /// Every competitive match (a FIFA ban).
    All,
}

/// A suspension a player carries into the start.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StartingBan {
    pub player_id: Id,
    pub matches: u8,
    pub scope: BanScope,
    #[serde(default)]
    pub competition_id: Option<Id>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub since: Option<Date>,
}

/// Who may play in a youth or reserve competition.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct YouthEligibility {
    pub max_age: u8,
    #[serde(default)]
    pub overage_outfield: u8,
    #[serde(default)]
    pub overage_gk: u8,
}

/// A club side in a youth competition.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct YouthEntrant {
    pub club_id: Id,
    /// "reserve" or "youth".
    pub squad_tier: String,
}

/// A youth or reserve league or cup (Premier League 2 and so on). Kept with
/// the world for the U21 leagues to come; the career does not play them yet.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct YouthCompetition {
    pub id: Id,
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub short_name: String,
    /// "league" or "cup".
    pub kind: String,
    pub nation: String,
    #[serde(default)]
    pub parent_competition_id: Option<Id>,
    /// "u18" to "u23".
    pub age_group: String,
    /// "reserve" or "youth".
    pub squad_tier: String,
    #[serde(default)]
    pub round_robins: u8,
    #[serde(default)]
    pub fixture_day_offset: i32,
    #[serde(default)]
    pub eligibility: YouthEligibility,
    #[serde(default)]
    pub entrants: Vec<YouthEntrant>,
    /// The entrants are the parent league's clubs each season (a reserve
    /// league that follows promotion and relegation), not a fixed list.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows_parent: bool,
    /// How the season is played; the default is `round_robins` round robins
    /// in one table.
    #[serde(default, skip_serializing_if = "YouthFormat::is_plain")]
    pub format: YouthFormat,
}

/// A youth competition's format beyond plain round robins.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct YouthFormat {
    /// Matches each club plays in the league phase, against opponents drawn
    /// from pots (Premier League 2: 20). 0 plays full round robins.
    #[serde(default)]
    pub games: u16,
    /// Regional groups, each its own table (U18 Premier League North and
    /// South). Empty plays one table.
    #[serde(default)]
    pub groups: Vec<YouthGroup>,
    /// Clubs that go on to single-match knockouts: the top N of the table,
    /// or of each group (1 per group: the group winners meet in a final).
    #[serde(default)]
    pub playoff: u8,
    /// A named special format ("uefa_youth_league"), or empty.
    #[serde(default)]
    pub style: String,
    /// The last four play at one venue.
    #[serde(default)]
    pub final_four: bool,
    /// Set once the real format has been written by the game (so a later
    /// tidy pass leaves a hand-edited format alone).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub upgraded: bool,
}

impl YouthFormat {
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// A regional group of a youth league.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct YouthGroup {
    pub name: String,
    pub clubs: Vec<Id>,
}

/// Every history and opening-day section of a world, borrowed (for saving
/// them as one record; see `db`).
#[derive(Serialize)]
pub struct HistoryRef<'a> {
    pub player_history: &'a BTreeMap<Id, Vec<PackSeason>>,
    pub staff_history: &'a BTreeMap<Id, Vec<PackStaffSeason>>,
    pub transfer_history: &'a Vec<PastTransfer>,
    pub competition_history: &'a BTreeMap<Id, Vec<CompetitionYear>>,
    pub club_records: &'a BTreeMap<Id, ClubRecords>,
    pub past_awards: &'a Vec<PastAward>,
    pub future_transfers: &'a Vec<FutureTransfer>,
    pub active_clauses: &'a ActiveClauses,
    pub starting_injuries: &'a Vec<StartingInjury>,
    pub starting_bans: &'a Vec<StartingBan>,
    pub starting_sanctions: &'a Vec<StartingSanction>,
    pub youth_competitions: &'a Vec<YouthCompetition>,
}

/// As [`HistoryRef`], owned (reading a save back).
#[derive(Debug, Default, Deserialize)]
pub struct HistoryOwned {
    #[serde(default)]
    pub player_history: BTreeMap<Id, Vec<PackSeason>>,
    #[serde(default)]
    pub staff_history: BTreeMap<Id, Vec<PackStaffSeason>>,
    #[serde(default)]
    pub transfer_history: Vec<PastTransfer>,
    #[serde(default)]
    pub competition_history: BTreeMap<Id, Vec<CompetitionYear>>,
    #[serde(default)]
    pub club_records: BTreeMap<Id, ClubRecords>,
    #[serde(default)]
    pub past_awards: Vec<PastAward>,
    #[serde(default)]
    pub future_transfers: Vec<FutureTransfer>,
    #[serde(default)]
    pub active_clauses: ActiveClauses,
    #[serde(default)]
    pub starting_injuries: Vec<StartingInjury>,
    #[serde(default)]
    pub starting_bans: Vec<StartingBan>,
    #[serde(default)]
    pub starting_sanctions: Vec<StartingSanction>,
    #[serde(default)]
    pub youth_competitions: Vec<YouthCompetition>,
}

/// A penalty a club starts the season under.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StartingSanction {
    pub club_id: Id,
    /// The league the deduction applies in.
    pub competition_id: Id,
    /// Points taken off (zero or negative, as the pack writes it).
    #[serde(default)]
    pub points_deduction: i16,
    /// No new registrations before this date.
    #[serde(default)]
    pub transfer_embargo_until: Option<Date>,
    #[serde(default)]
    pub reason: String,
}
