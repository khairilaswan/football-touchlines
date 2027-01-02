//! A career: the player's seat at one club, the running season, and the
//! state the world needs from day to day (fitness, injuries, suspensions,
//! board confidence, finances and the inbox).

pub mod academy;
pub mod agenda;
pub mod analyst;
pub mod economy;
pub mod archive;
pub mod assistant;
pub mod bench;
pub mod sideline;
pub mod board;
pub mod bteams;
pub mod brands;
pub mod calendar;
pub mod canteen;
pub mod chronicle;
pub mod city;
pub mod club_page;
pub mod colour;
pub mod commercial;
pub mod confront;
pub mod continental;
pub mod continents;
pub mod duties;
pub mod dynamics;
pub mod elo;
pub mod euro;
pub mod extra;
pub mod hydrate;
pub mod facilities;
pub mod familiarity;
pub mod inbox;
pub mod intl;
pub mod kickfeed;
pub mod kickoff;
pub mod kit_design;
pub mod live;
pub mod market;
pub mod match_ai;
pub mod matchday;
pub mod matchinfo;
pub mod news;
pub mod pages;
pub mod pds;
pub mod press_board;
pub mod profile;
pub mod recruit;
pub mod roles;
pub mod saved_matches;
pub mod shortlist;
pub mod schedule;
pub mod scouting;
pub(crate) mod season_end;
pub mod sheets;
pub mod speed;
pub mod staffing;
pub mod statlab;
pub mod supporters;
pub mod tactics_lab;
pub mod teamtalk;
pub mod training;
pub mod training_ground;
pub mod travel;
pub mod tv;
pub mod view;
pub mod wallet;
pub mod whistle;
pub mod will;
pub mod youth;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::par::profile::span;

use crate::date::Date;
use crate::matchsim::{self, EventKind, MatchConditions, MatchOutcome, SheetKit, TeamSheet, Weather};
use crate::model::{CompetitionKind, Id, StaffRole, World};
use crate::pack::Pack;
use crate::rng::{hash_str, Rng};
use crate::tactics::Tactic;

use calendar::{CupRound, SeasonDates};
pub use calendar::{CupState, Fixture, FixtureKind, FixtureResult, GoalNote, PlayoffState};

pub const CAREER_VERSION: u32 = 4;
const NEUTRAL_PITCH: (f32, f32) = (105.0, 68.0);
crate::knobs! {
    KNOBS in "budget", group "finance", section "Match day and league money";
    /// Normal ticket price by tier, in pounds.
    pub BASE_TICKET: [i64; 5] = [40, 26, 21, 14, 8] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
    /// Weekly central (TV) payment by tier.
    pub(crate) TV_WEEKLY: [i64; 5] = [380_000, 40_000, 8_000, 4_000, 0] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
    /// Weekly commercial income per supporter, by tier.
    pub(crate) COMMERCIAL_PER_FAN: [f64; 5] = [1.0, 0.25, 0.1, 0.05, 0.02] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
    /// League prize pot by tier, shared on a sliding scale.
    pub(crate) PRIZE_POT: [i64; 5] = [110_000_000, 12_000_000, 3_000_000, 1_100_000, 120_000] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
    /// Attendance: ticket demand x (normal price / price) ^ PRICE_ELASTICITY, kept between these limits.
    PRICE_ELASTICITY: f64 = 0.7;
    /// The elasticity grows by this much for each step of the price above
    /// normal (a ticket at twice the price: 0.7 + 1.0), so fans react to dear tickets.
    PRICE_ELASTICITY_RISE: f64 = 1.0;
    PRICE_EFFECT: (f64, f64) = (0.3, 1.6);
    /// Share of the home fan base that comes to a league, cup, play-off and friendly match.
    INTEREST_LEAGUE: f64 = 0.45;
    INTEREST_CUP: f64 = 0.38;
    INTEREST_PLAYOFF: f64 = 0.7;
    INTEREST_FRIENDLY: f64 = 0.2;
    /// Share of the away fan base that travels; share of both at a neutral final.
    AWAY_FANS: f64 = 0.05;
    NEUTRAL_FANS: f64 = 0.35;
    /// Smallest crowd at any match.
    MIN_CROWD: u32 = 300;
    /// Percent of the gate each club takes at a neutral venue.
    NEUTRAL_GATE_PERCENT: i64 = 45;
}
crate::knobs! {
    AI_BUDGET in "budget.ai", group "finance", section "AI budgets";
    /// Share of the income it expects next season an AI board lets the
    /// running cost of its players and staff take up (wages, match bonuses,
    /// image rights and overdraft interest): normal, in debt, and with
    /// healthy reserves.
    WAGE_SHARE: f64 = 0.95;
    WAGE_SHARE_DEBT: f64 = 0.85;
    WAGE_SHARE_RICH: f64 = 1.05;
    /// The wage budget also stays this far (as a share of revenue) inside
    /// the league's wage-to-revenue rule, so renewals and bonuses do not tip
    /// the club over it.
    WAGE_RULE_MARGIN: f64 = 0.03;
    /// Money in the bank, as a share of a season's income, below which a
    /// board budgets as if in debt (to build a cushion), and above which
    /// it counts as healthy reserves.
    THIN_RESERVES: f64 = 0.25;
    RICH_RESERVES: f64 = 0.5;
    /// Share of a player's appearances a board expects to end in a clean sheet, for clean-sheet bonuses.
    CLEAN_SHEET_RATE: f64 = 0.3;
    /// An AI board's transfer budget: this share of the money in the bank
    /// plus a slice of a season's income (a thinner slice in debt or with
    /// thin reserves), so a market still moves when cash is thin.
    TRANSFER_FROM_BANK: f64 = 0.5;
    TRANSFER_SLICE: f64 = 0.1;
    TRANSFER_SLICE_DEBT: f64 = 0.03;
}
crate::knobs! {
    BOARD_RESULTS in "board.results", group "board", section "Confidence after results";
    /// Expected league points: EXPECTED_BASE + EXPECTED_PER_REP x reputation gap + venue, then (points - expected) x CONFIDENCE_PER_POINT.
    EXPECTED_BASE: f32 = 1.37;
    EXPECTED_PER_REP: f32 = 0.04;
    /// Venue adjustment at home / away.
    VENUE_HOME: f32 = 0.25;
    VENUE_AWAY: f32 = -0.25;
    CONFIDENCE_PER_POINT: f32 = 2.2;
    /// Knockout ties: going through is worth KNOCKOUT_SWING (+ reputation gap / KNOCKOUT_REP_GAP for an upset).
    KNOCKOUT_SWING: f32 = 1.0;
    KNOCKOUT_REP_GAP: f32 = 10.0;
}

/// Who the player is in the world. Club seats (owner, director, manager)
/// can be combined; a person seat (staff, footballer, agent, journalist)
/// stands alone.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Seat {
    pub owner: bool,
    pub manager: bool,
    /// Director of football: transfers, contracts and the manager's job.
    #[serde(default)]
    pub director: bool,
    #[serde(default)]
    pub person: Option<roles::PersonSeat>,
}

impl Seat {
    pub const fn club(owner: bool, manager: bool) -> Seat {
        Seat { owner, manager, director: false, person: None }
    }

    pub const fn person(p: roles::PersonSeat) -> Seat {
        Seat { owner: false, manager: false, director: false, person: Some(p) }
    }

    /// Runs the club's transfers and contracts.
    pub fn trades(&self) -> bool {
        self.manager || self.director
    }

    /// One of the club seats: owner, director or manager.
    pub fn at_club(&self) -> bool {
        self.owner || self.manager || self.director
    }

    pub fn title(&self) -> &'static str {
        match self.person {
            Some(p) => p.title(),
            None => match (self.owner, self.director, self.manager) {
                (true, _, true) => "Owner-manager",
                (true, true, false) => "Owner and director",
                (true, false, false) => "Owner",
                (false, true, true) => "Director and manager",
                (false, true, false) => "Director of football",
                _ => "Manager",
            },
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Ledger {
    pub gate: i64,
    pub tv: i64,
    pub commercial: i64,
    pub prize: i64,
    pub owner_funding: i64,
    pub player_wages: i64,
    pub staff_wages: i64,
    /// Fees received for players sold or loaned out.
    #[serde(default)]
    pub transfers_in: i64,
    /// Fees paid for players bought or borrowed.
    #[serde(default)]
    pub transfers_out: i64,
    /// Signing bonuses, agent fees and contract settlements.
    #[serde(default)]
    pub fees_and_bonuses: i64,
    /// Sponsorship deals and their bonuses (the career's club only; other
    /// clubs' sponsors are inside `commercial`).
    #[serde(default)]
    pub sponsorship: i64,
    /// Youth academy building work and running costs.
    #[serde(default)]
    pub academy: i64,
    /// Club facilities: building work, repairs and running costs.
    #[serde(default)]
    pub facilities: i64,
    /// Loan interest, early-repayment fees and overdraft interest (operating finance costs).
    #[serde(default)]
    pub loans: i64,
    /// Bank loan and debt principal repayments (cash flow only; excluded from operating loss and tax).
    #[serde(default)]
    pub loan_principal: i64,
    /// Scouts' travel, data packs, trials, partner clubs and the schools network.
    #[serde(default)]
    pub scouting: i64,
    /// Fines the club took from its own players.
    #[serde(default)]
    pub fines: i64,
    /// Financial rules (FFP/PSR) fines imposed by the league (non-tax-deductible).
    #[serde(default)]
    pub ffp_fines: i64,
    /// Corporation tax paid on the season's profit.
    #[serde(default)]
    pub tax: i64,
}

impl Ledger {
    pub fn income(&self) -> i64 {
        self.gate + self.tv + self.commercial + self.sponsorship + self.prize + self.owner_funding + self.transfers_in + self.fines
    }
    pub fn expenses(&self) -> i64 {
        self.player_wages
            + self.staff_wages
            + self.transfers_out
            + self.fees_and_bonuses
            + self.academy
            + self.facilities
            + self.loans
            + self.scouting
            + self.ffp_fines
            + self.tax
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClubState {
    pub tactic: Tactic,
    /// Tactics kept for later (the player's club only).
    #[serde(default)]
    pub saved_tactics: Vec<crate::tactics::SavedTactic>,
    /// 0 to 100.
    pub board_confidence: f32,
    pub ticket_price: i64,
    /// League position the board expects.
    pub expected_position: u8,
    pub ledger: Ledger,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerState {
    pub condition: f32,
    pub injury_days: u16,
    /// Matches still to sit out in domestic competitions (league and domestic
    /// cups) from domestic red cards; continental competitions ignore this and
    /// use `competition_bans` instead.
    pub suspended: u8,
    /// Matches still to sit out in one competition, by competition id
    /// (continental red cards, yellow-card accumulation bans, or bans carried
    /// in from a pack).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub competition_bans: BTreeMap<Id, u8>,
    /// Competitive matches still to sit out in every competition (a FIFA
    /// ban), apart from `suspended`, which the season start trims.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub global_ban: u8,
    /// Total yellow cards across club competitions this season.
    pub yellows: u8,
    /// Yellow cards accumulated per competition this season, tested against
    /// each competition's own yellow-card threshold.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub comp_yellows: BTreeMap<Id, u8>,
    pub apps: u16,
    pub goals: u16,
    pub assists: u16,
    pub rating_sum: f32,
    pub minutes: u32,
    /// Jadedness, 0 (fresh) to 1, tracked across all clubs (mirrored with training for the user's club).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub jaded: f32,
    /// Match sharpness, 0 to 1, tracked across all clubs (mirrored with training for the user's club).
    #[serde(default = "default_sharpness")]
    pub sharpness: f32,
    /// Last date the player appeared in a match (for fixture congestion).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_match: Option<Date>,
}

impl Default for PlayerState {
    fn default() -> Self {
        PlayerState {
            condition: 1.0,
            injury_days: 0,
            suspended: 0,
            competition_bans: BTreeMap::new(),
            global_ban: 0,
            yellows: 0,
            comp_yellows: BTreeMap::new(),
            apps: 0,
            goals: 0,
            assists: 0,
            rating_sum: 0.0,
            minutes: 0,
            jaded: 0.0,
            sharpness: 0.85,
            last_match: None,
        }
    }
}

/// Whether `competition_id` is a continental club competition (UEFA / Euro
/// competitions and continental super cup), whose discipline is separate from
/// domestic league/cup bans.
pub fn is_continental_comp(world: &World, competition_id: Id) -> bool {
    world.competition(competition_id).is_some_and(|c| c.is_continental() || c.is_continental_super() || c.nation == crate::model::CONTINENTAL)
}

/// Ticks down bans served by squad players sitting out a competitive club
/// fixture in `competition_id`. Domestic `suspended` only ticks down on
/// domestic fixtures; `global_ban` ticks down on every competitive fixture;
/// `competition_bans[competition_id]` ticks down only in that competition.
pub fn serve_club_bans(world: &World, career: &mut Career, competition_id: Id, squads: &[Vec<Id>; 2]) {
    let continental = is_continental_comp(world, competition_id);
    for id in squads.iter().flatten() {
        if let Some(s) = career.players.get_mut(id) {
            if !continental && s.suspended > 0 {
                s.suspended -= 1;
            }
            if s.global_ban > 0 {
                s.global_ban -= 1;
            }
            if let Some(n) = s.competition_bans.get_mut(&competition_id) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    s.competition_bans.remove(&competition_id);
                }
            }
        }
    }
}

/// Applies yellow/red card discipline for one player in a competitive club
/// fixture, returning the number of ban matches issued.
pub fn record_club_card(world: &World, career: &mut Career, competition_id: Id, player_id: Id, yellow: u8, red: bool) -> u8 {
    let continental = is_continental_comp(world, competition_id);
    let rules = world.competition(competition_id).map(|c| c.record.rules.clone()).unwrap_or_default();
    let (yellow_limit, red_ban) = (rules.yellow_limit(), rules.red_ban());
    let s = career.players.entry(player_id).or_default();
    if red {
        let ban = if yellow >= 2 { 1 } else { red_ban };
        if continental {
            let n = s.competition_bans.entry(competition_id).or_default();
            *n = n.saturating_add(ban);
        } else {
            s.suspended = s.suspended.saturating_add(ban);
        }
        ban
    } else if yellow > 0 {
        s.yellows = s.yellows.saturating_add(1);
        let cy = s.comp_yellows.entry(competition_id).or_default();
        *cy = cy.saturating_add(1);
        if (*cy).is_multiple_of(yellow_limit.max(1)) {
            let n = s.competition_bans.entry(competition_id).or_default();
            *n = n.saturating_add(1);
            1
        } else {
            0
        }
    } else {
        0
    }
}

impl PlayerState {
    /// Banned from a match in this competition (`None`: a friendly). Assumes
    /// domestic scope; use [`banned_in_scope`] when a competition may be
    /// continental.
    pub fn banned_in(&self, competition: Option<Id>) -> bool {
        self.banned_in_scope(competition, false)
    }

    /// Banned from a match in `competition`, respecting continental vs.
    /// domestic discipline separation (`None`: a friendly).
    pub fn banned_in_scope(&self, competition: Option<Id>, continental: bool) -> bool {
        competition.is_some_and(|c| self.bans_left_in_scope(Some(c), continental) > 0)
    }

    /// Matches still to sit out in domestic/global scope, or in `competition`
    /// if given.
    pub fn bans_left(&self, competition: Option<Id>) -> u8 {
        self.bans_left_in_scope(competition, false)
    }

    /// Matches still to sit out in `competition`, where continental fixtures
    /// ignore domestic `suspended` bans and check only `global_ban` and
    /// `competition_bans[competition]`.
    pub fn bans_left_in_scope(&self, competition: Option<Id>, continental: bool) -> u8 {
        let base = if continental { self.global_ban } else { self.suspended.max(self.global_ban) };
        let here = competition.and_then(|c| self.competition_bans.get(&c).copied()).unwrap_or(0);
        base.max(here)
    }

    /// Maximum matches left on any active suspension (domestic, global, or
    /// competition-specific), for squad/profile UI summaries.
    pub fn any_bans_left(&self) -> u8 {
        let comp_max = self.competition_bans.values().copied().max().unwrap_or(0);
        self.suspended.max(self.global_ban).max(comp_max)
    }
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

fn is_zero_f32(n: &f32) -> bool {
    *n == 0.0
}

fn default_sharpness() -> f32 {
    0.85
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub id: u32,
    pub date: Date,
    pub from: String,
    pub subject: String,
    pub body: String,
    pub read: bool,
    /// Kept at the top of the inbox until unflagged.
    #[serde(default)]
    pub flagged: bool,
    /// Filed away: hidden unless the inbox shows the archive.
    #[serde(default)]
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Season {
    pub year: i32,
    pub fixtures: Vec<Fixture>,
    pub cups: Vec<CupState>,
    pub playoffs: Vec<PlayoffState>,
    pub league_end: Date,
    pub rollover: Date,
    /// League clubs at the start of the season, by competition.
    pub leagues: BTreeMap<Id, Vec<Id>>,
    /// Player statistics by competition, then player.
    #[serde(default)]
    pub stats: BTreeMap<Id, BTreeMap<Id, StatLine>>,
    /// The continental competitions this season.
    #[serde(default)]
    pub continental: Vec<continental::ContinentalState>,
    /// The three European competitions this season.
    #[serde(default)]
    pub euro: Vec<euro::EuroCup>,
    /// Compact per-player full-engine telemetry for AI fixtures this season,
    /// keyed by `Fixture::id` (automatically cleared on season rollover).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tracked: BTreeMap<u32, calendar::TrackedMatch>,
}

/// A player's numbers in one competition this season.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct StatLine {
    pub club_id: Id,
    pub apps: u16,
    pub starts: u16,
    pub minutes: u32,
    pub goals: u16,
    pub assists: u16,
    pub rating_sum: f32,
    pub yellow: u16,
    pub red: u16,
    pub clean_sheets: u16,
    /// Player of the match awards.
    pub best: u16,
}

/// A finished season in a player's career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PastSeason {
    pub year: i32,
    /// 0 for a club outside the world (pre-start seasons from a pack; see
    /// `club_name`).
    pub club_id: Id,
    /// A club outside the world, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club_name: Option<String>,
    /// Spent on loan.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loan: bool,
    pub apps: u16,
    pub goals: u16,
    pub assists: u16,
    pub average_rating: Option<f32>,
    /// Ability and potential at the end of the season (career development).
    #[serde(default)]
    pub ability: Option<u8>,
    #[serde(default)]
    pub potential: Option<u8>,
    #[serde(default)]
    pub reputation: Option<u8>,
    /// The same season split by competition.
    #[serde(default)]
    pub by_competition: Vec<CompetitionSeason>,
}

/// A player's numbers in one competition of a finished season.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CompetitionSeason {
    pub competition_id: Id,
    pub apps: u16,
    pub starts: u16,
    pub minutes: u32,
    pub goals: u16,
    pub assists: u16,
    pub yellow: u16,
    pub red: u16,
    pub clean_sheets: u16,
    pub average_rating: Option<f32>,
}

/// A finished season in a staff member's career.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StaffSeason {
    pub year: i32,
    pub club_id: Id,
    pub role: StaffRole,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SeasonRecord {
    pub year: i32,
    pub champions: Vec<(Id, Id)>,
    pub cup_winners: Vec<(Id, Id)>,
    pub promoted: Vec<Id>,
    pub relegated: Vec<Id>,
    /// The club the player was managing/owning when this season closed (0 on legacy saves or when out of work).
    #[serde(default)]
    pub user_club: Id,
    pub user_competition: Id,
    pub user_position: u8,
    /// The player's club accounts for the season.
    #[serde(default)]
    pub ledger: Ledger,
    /// Final league place of every club: club -> (competition, position).
    #[serde(default)]
    pub positions: BTreeMap<Id, (Id, u8)>,
}

/// One real backroom staff member seated or stationed in the 3D dugout.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DugoutStaff {
    pub id: Id,
    pub name: String,
    pub role: String,
    /// Placement hint: "assistant", "physio", "analyst", or "coach".
    pub station: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<crate::model::Appearance>,
}

/// A company on a shirt or a board: whose logo it is, and the name and
/// colours to draw when the image studio has no picture of it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchLogo {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub colours: Vec<String>,
}

/// What a club wears and shows on the day of a match. Kept with the match,
/// so a replay keeps the sponsors of its day.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchBrand {
    /// The club's own code and colours, which its drawn crest keeps in any kit.
    pub code: String,
    pub primary: String,
    pub secondary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maker: Option<MatchLogo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shirt: Option<MatchLogo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleeve: Option<MatchLogo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub training: Option<MatchLogo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub naming: Option<MatchLogo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner: Option<MatchLogo>,
}

impl MatchBrand {
    fn of(world: &World, career: &Career, club: Id, day: Date) -> Option<MatchBrand> {
        use commercial::Slot;
        let c = world.club(club)?;
        let logo = |slot| {
            let s = career.commercial.sponsor(commercial::sponsor_of(world, career, club, slot, day)?)?;
            Some(MatchLogo { id: s.id, name: s.name.clone(), colours: s.colours.clone() })
        };
        Some(MatchBrand {
            maker: logo(Slot::KitSupplier),
            shirt: logo(Slot::ShirtFront),
            sleeve: logo(Slot::ShirtSleeve),
            training: logo(Slot::TrainingWear),
            naming: logo(Slot::StadiumNaming),
            partner: logo(Slot::OfficialPartner),
            ..MatchBrand::bare(c)
        })
    }

    /// A club without sponsors.
    fn bare(c: &crate::model::Club) -> MatchBrand {
        MatchBrand {
            code: c.code.clone(),
            primary: c.home_kit.primary.clone(),
            secondary: c.home_kit.secondary.clone(),
            maker: None,
            shirt: None,
            sleeve: None,
            training: None,
            naming: None,
            partner: None,
        }
    }
}

/// Presentation data captured only for viewable matches. Keep it out of
/// the simulation and the frame stream, including for older recordings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchVisuals {
    /// Pre-kickoff facts for the atmosphere in live play and recordings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matchday: Option<matchday::Occasion>,
    /// Home and away league nations, even at neutral or continental fixtures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supporter_nations: Option<[String; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bowl: Option<crate::model::BowlView>,
    pub capacity: u32,
    pub covered_pct: u8,
    pub surface: crate::model::Surface,
    pub kickoff: u16,
    pub looks: BTreeMap<Id, crate::model::Appearance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stadium_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stadium_asset: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stadium_source_ids: BTreeMap<String, String>,
    /// Tells grounds with the same name apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stadium_town: Option<String>,
    /// Matchday dugout staff for `[home, away]` (absent in older recordings).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bench_staff: Option<[Vec<DugoutStaff>; 2]>,
    /// Kit makers and sponsors of `[home, away]` (absent in older recordings).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brands: Option<[MatchBrand; 2]>,
    /// The clubs are rivals.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub derby: bool,
    /// Players who used to play for the club they face today. They keep a
    /// goal against it quiet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub returning: Vec<Id>,
    /// The day and the place of the match, which give it its daylight
    /// (absent in older recordings).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<MatchPlace>,
}

/// Roughly where a ground stands.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchPlace {
    /// Nation code, for the clock on the wall there.
    pub nation: String,
    pub latitude: f64,
    pub longitude: f64,
}

impl MatchPlace {
    /// `None` where the game knows no coordinates.
    fn of(world: &World, career: &Career, fixture: &Fixture) -> Option<Self> {
        let spot = agenda::venue(world, career, fixture);
        let ground = spot.club.and_then(|id| world.club(id)).and_then(|c| world.stadium(c.stadium_id)).map(|s| &s.record.venue);
        let (latitude, longitude) = ground.and_then(|v| v.latitude.zip(v.longitude)).or_else(|| travel::known(&spot))?;
        Some(Self { nation: spot.nation, latitude, longitude })
    }
}

impl Prepared {
    fn visuals(&self, world: &World, career: &Career, fixture: &Fixture) -> MatchVisuals {
        let venue = world.club(fixture.home).and_then(|c| world.stadium(c.stadium_id)).filter(|_| !fixture.neutral);
        let looks = [&self.home, &self.away]
            .into_iter()
            .flat_map(|s| s.starters.iter().chain(&s.bench))
            .filter_map(|p| world.player(p.id).map(|player| (p.id, player.appearance.clone())))
            .collect();
        let collect_staff = |club_id: Id| -> Vec<DugoutStaff> {
            bench::staff_on_bench_for_club(world, club_id)
                .into_iter()
                .filter_map(|(id, role)| {
                    let s = world.staff.iter().find(|st| st.id == id)?;
                    Some(DugoutStaff {
                        id,
                        name: s.person.full_name(),
                        role: role.title().to_string(),
                        station: bench::staff_station(role).to_string(),
                        look: Some(s.appearance.clone()),
                    })
                })
                .collect()
        };
        MatchVisuals {
            matchday: Some(matchday::Occasion::at_kickoff(world, career, fixture)),
            supporter_nations: Some([fixture.home, fixture.away].map(|id| {
                let nation = world.club_nation(id);
                if nation.is_empty() {
                    world.club(id).and_then(|c| world.competition(c.competition_id)).map(|l| l.nation.clone()).unwrap_or_default()
                } else {
                    nation.to_owned()
                }
            })),
            bowl: venue.map(crate::model::Stadium::bowl_view),
            capacity: venue.map_or(90_000, |v| v.available()),
            covered_pct: venue.map_or(100, |v| v.covered_pct),
            surface: venue.map_or(crate::model::Surface::Grass, |v| v.surface),
            kickoff: fixture.ko(),
            looks,
            stadium_id: venue.map(|v| v.id),
            stadium_asset: venue.and_then(|v| v.record.asset.clone()),
            stadium_source_ids: venue.map(|v| v.record.source_ids.clone()).unwrap_or_default(),
            stadium_town: venue.map(|v| v.town.clone()),
            bench_staff: Some([collect_staff(fixture.home), collect_staff(fixture.away)]),
            brands: MatchBrand::of(world, career, fixture.home, fixture.date).zip(MatchBrand::of(world, career, fixture.away, fixture.date)).map(|(home, away)| [home, away]),
            derby: pds::context::derby(world, fixture),
            returning: [(&self.home, fixture.away), (&self.away, fixture.home)]
                .into_iter()
                .flat_map(|(sheet, facing)| sheet.starters.iter().chain(&sheet.bench).map(move |p| (p.id, facing)))
                .filter(|(id, facing)| career.player_history.get(id).is_some_and(|seasons| seasons.iter().any(|s| s.club_id == *facing && s.apps > 0)))
                .map(|(id, _)| id)
                .collect(),
            date: Some(fixture.date),
            place: MatchPlace::of(world, career, fixture),
        }
    }
}

/// Visual presentation metadata for Match Lab matches using the loaded world/career:
/// home club stadium (bowl, 3D asset, coordinates), player appearances, dugout staff, and club brands.
pub fn lab_visuals(
    world: &World,
    career: Option<&Career>,
    home_club: Option<Id>,
    away_club: Option<Id>,
    player_ids: &[Id],
) -> (Option<String>, MatchVisuals) {
    let venue = home_club.and_then(|id| world.club(id)).and_then(|c| world.stadium(c.stadium_id));
    let looks = player_ids
        .iter()
        .filter_map(|id| world.player(*id).map(|player| (*id, player.appearance.clone())))
        .collect();
    let nation_of = |club_id: Option<Id>| -> String {
        let Some(id) = club_id else {
            return world.meta.country.clone();
        };
        let nation = world.club_nation(id);
        if nation.is_empty() {
            world.club(id).and_then(|c| world.competition(c.competition_id)).map(|l| l.nation.clone()).unwrap_or_else(|| world.meta.country.clone())
        } else {
            nation.to_owned()
        }
    };
    let collect_staff = |club_id: Id| -> Vec<DugoutStaff> {
        bench::staff_on_bench_for_club(world, club_id)
            .into_iter()
            .filter_map(|(id, role)| {
                let s = world.staff.iter().find(|st| st.id == id)?;
                Some(DugoutStaff {
                    id,
                    name: s.person.full_name(),
                    role: role.title().to_string(),
                    station: bench::staff_station(role).to_string(),
                    look: Some(s.appearance.clone()),
                })
            })
            .collect()
    };
    let brand_of = |club_id: Id| -> Option<MatchBrand> {
        if let Some(c) = career {
            if let Some(b) = MatchBrand::of(world, c, club_id, c.date) {
                return Some(b);
            }
        }
        let cl = world.club(club_id)?;
        Some(MatchBrand {
            code: cl.code.clone(),
            primary: cl.home_kit.primary.clone(),
            secondary: cl.home_kit.secondary.clone(),
            maker: None,
            shirt: None,
            sleeve: None,
            training: None,
            naming: None,
            partner: None,
        })
    };
    let brands = home_club.and_then(brand_of).zip(away_club.and_then(brand_of)).map(|(h, a)| [h, a]);
    let bench_staff = home_club.zip(away_club).map(|(h, a)| [collect_staff(h), collect_staff(a)]);
    let derby = home_club
        .zip(away_club)
        .is_some_and(|(h, a)| world.club(h).is_some_and(|c| c.rival_ids.contains(&a)) || world.club(a).is_some_and(|c| c.rival_ids.contains(&h)));
    let place = venue.and_then(|v| {
        let (latitude, longitude) = v.record.venue.latitude.zip(v.record.venue.longitude)?;
        Some(MatchPlace { nation: nation_of(home_club), latitude, longitude })
    });
    let visuals = MatchVisuals {
        matchday: None,
        supporter_nations: Some([nation_of(home_club), nation_of(away_club)]),
        bowl: venue.map(crate::model::Stadium::bowl_view),
        capacity: venue.map_or(34_000, |v| v.available()),
        covered_pct: venue.map_or(92, |v| v.covered_pct),
        surface: venue.map_or(crate::model::Surface::Hybrid, |v| v.surface),
        kickoff: 900,
        looks,
        stadium_id: venue.map(|v| v.id),
        stadium_asset: venue.and_then(|v| v.record.asset.clone()),
        stadium_source_ids: venue.map(|v| v.record.source_ids.clone()).unwrap_or_default(),
        stadium_town: venue.map(|v| v.town.clone()),
        bench_staff,
        brands,
        derby,
        returning: Vec::new(),
        date: career.map(|c| c.date),
        place,
    };
    (venue.map(|v| v.name.clone()), visuals)
}

/// A match the player just played, kept in memory for the viewer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayedMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visuals: Option<MatchVisuals>,
    pub fixture: Fixture,
    pub home: TeamSheet,
    pub away: TeamSheet,
    pub outcome: MatchOutcome,
    pub stadium: String,
    pub weather: Weather,
    /// Weather, pitch, temperature and referee (older saves have none).
    #[serde(default)]
    pub conditions: Option<extra::conditions::Conditions>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Career {
    pub version: u32,
    pub club_id: Id,
    pub seat: Seat,
    pub date: Date,
    pub seed: u64,
    /// Unique identifier for this career save so UI caches (like assistant chat) never bleed across saves.
    #[serde(default)]
    pub career_uid: u64,
    pub season: Season,
    pub clubs: BTreeMap<Id, ClubState>,
    pub players: BTreeMap<Id, PlayerState>,
    pub inbox: Vec<Message>,
    pub history: Vec<SeasonRecord>,
    pub next_fixture_id: u32,
    pub next_message_id: u32,
    /// Set when the board sacks the player; the career is over.
    pub sacked: bool,
    /// True when the user formally retired and is watching the living world in spectator mode.
    #[serde(default)]
    pub retired_spectator: bool,
    /// Club coefficient points from European seasons.
    #[serde(default)]
    pub euro_record: euro::EuroRecord,
    /// Global match-by-match Club Elo ratings.
    #[serde(default)]
    pub club_elo: elo::ClubEloBook,
    /// National teams: fixtures, competitions, squads and rankings.
    #[serde(default)]
    pub intl: intl::Intl,
    /// Youth and reserve competitions for every club, and national youth
    /// teams.
    #[serde(default)]
    pub youth: youth::Youth,
    /// European prize money due from today's draws, paid at the end of the day.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_prizes: Vec<(Id, i64)>,
    #[serde(default)]
    pub market: market::Market,
    /// Set once the database editor changes the world mid-career.
    #[serde(default)]
    pub editor_used: bool,
    /// Facts, relationships, moods and conversations (phase 3).
    #[serde(default)]
    pub talk: crate::talk::Talk,
    /// The director, staff, footballer, agent and journalist seats (phase 4).
    #[serde(default)]
    pub role: roles::RoleState,
    /// Past seasons of every player, from the season stats.
    #[serde(default)]
    pub player_history: BTreeMap<Id, Vec<PastSeason>>,
    /// Past seasons of every member of staff: club and job.
    #[serde(default)]
    pub staff_history: BTreeMap<Id, Vec<StaffSeason>>,
    /// Sponsorship and the commercial department.
    #[serde(default)]
    pub commercial: commercial::Commercial,
    /// News stories and rumours.
    #[serde(default)]
    pub news: news::NewsDesk,
    /// The player's reminders.
    #[serde(default)]
    pub diary: schedule::Diary,
    /// Scouting assignments, reports and what the club knows of players.
    #[serde(default)]
    pub recruit: recruit::Recruitment,
    /// The scouting network: areas, opinions, focuses, meetings, intel.
    #[serde(default)]
    pub scouting: scouting::Scouting,
    /// The club's training plan, programmes and workload.
    #[serde(default)]
    pub training: training::Training,
    /// Who does which job at the club, and what they did.
    #[serde(default)]
    pub duties: duties::Duties,
    /// Staff contract settings and renewal talks.
    #[serde(default)]
    pub staffing: staffing::Staffing,
    /// Where the player is, the day planner and meetings.
    #[serde(default)]
    pub agenda: agenda::Agenda,
    /// Squad hierarchy, cliques and the dressing-room log.
    #[serde(default)]
    pub dynamics: dynamics::Dynamics,
    /// The youth academy: facilities, intake and academy training.
    #[serde(default)]
    pub academy: academy::Academy,
    /// Season objectives, budget requests and job security.
    #[serde(default)]
    pub board: board::Board,
    /// Stadium, pitch, training ground and the club's other facilities.
    #[serde(default)]
    pub facilities: facilities::Facilities,
    /// The player as a person, from the new-game intro.
    #[serde(default)]
    pub profile: profile::Profile,
    /// The player's own money. Empty until first needed in saves from before it.
    #[serde(default)]
    pub wallet: Option<wallet::Wallet>,
    /// The player's home, car and visits in the city.
    #[serde(default)]
    pub city: city::CityLife,
    /// Leagues simulated in full detail; empty means all of them.
    #[serde(default)]
    pub active_leagues: Vec<Id>,
    /// Injuries, cards, awards, records, legends, milestones and yearly
    /// accounts kept across seasons.
    #[serde(default)]
    pub chronicle: chronicle::Chronicle,
    /// Match log, set-piece records and the tactical tools' settings.
    #[serde(default)]
    pub tactics_lab: tactics_lab::TacticsLab,
    /// Medical centre, pre-season, the job market and the other newer
    /// sections (see `extra`).
    #[serde(default)]
    pub extra: extra::Extra,
    /// Detail levels and fast-forward (see `speed`).
    #[serde(default)]
    pub speed: speed::Speed,
    /// Old posts, messages and chats packed away by season (see `archive`).
    #[serde(default)]
    pub archive: archive::Archive,
    /// Performance Dynamics: temporary states that lift or drop players,
    /// teams and the manager.
    #[serde(default)]
    pub pds: pds::Pds,
    /// Kickfeed, the social network: posts, likes, comments, fans.
    #[serde(default)]
    pub kickfeed: kickfeed::Kickfeed,
    /// Persistent supporter memory ("Terrace Chronicle"): iconic matches,
    /// trophies, pledges, cult heroes, and villains.
    #[serde(default)]
    pub supporters: supporters::SupporterMemory,
    /// Stat Finder: every match of the club in detail, and saved questions.
    #[serde(default)]
    pub statlab: statlab::StatLab,
    /// The assistant's personality, language, remembered preferences and
    /// light mode.
    #[serde(default)]
    pub assistant: assistant::doing::Prefs,
    /// Names of players who have left the game (retired, or dropped from
    /// the free-agent pool), so records and past seasons still name them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub departed: BTreeMap<Id, String>,
    #[serde(skip)]
    pub last_match: Option<PlayedMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Stop {
    /// The player's club plays today; call [`play_match`].
    MatchDay {
        fixture_id: u32,
    },
    /// The national team the player coaches plays today; call
    /// [`intl::job::play_match`].
    IntlMatchDay {
        fixture_id: u32,
    },
    /// A season finished and the next one is set up.
    SeasonEnd {
        year: i32,
    },
    Sacked,
    /// Something needs the player's decision, or (for seats without match
    /// days) a new week has started.
    Week {
        date: Date,
    },
}

/// Table row for a league.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TableRow {
    pub club_id: Id,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub points: u16,
    /// Last five results, most recent last: "W", "D" or "L".
    pub form: Vec<char>,
}

impl Career {
    /// A player's name, also for one who has since left the game.
    pub fn player_name(&self, world: &World, id: Id) -> String {
        world
            .player(id)
            .map(|p| p.person.full_name())
            .or_else(|| self.departed.get(&id).cloned())
            .or_else(|| self.statlab.names.get(&id).cloned())
            .or_else(|| self.chronicle.hall_of_fame.iter().find(|l| l.player_id == id && !l.name.is_empty()).map(|l| l.name.clone()))
            .or_else(|| self.market.deals.iter().rev().find(|d| d.player_id == id && !d.player_name.is_empty()).map(|d| d.player_name.clone()))
            .unwrap_or_else(|| format!("Player #{id}"))
    }

    /// Notes the names of players about to leave the game in a single O(P) pass.
    pub(crate) fn note_departed(&mut self, world: &World, ids: impl IntoIterator<Item = Id>) {
        let want: std::collections::HashSet<Id> = ids.into_iter().collect();
        if want.is_empty() {
            return;
        }
        for p in &world.players {
            if want.contains(&p.id) {
                self.departed.insert(p.id, p.person.full_name());
            }
        }
    }

    pub fn manages(&self, club_id: Id) -> bool {
        self.seat.manager && club_id == self.club_id
    }

    fn rng(&self, label: &str) -> Rng {
        Rng::new(self.seed).fork(&format!("{}-{label}", self.date))
    }

    pub fn message(&mut self, from: &str, subject: &str, body: String) {
        self.inbox.push(Message {
            id: self.next_message_id,
            date: self.date,
            from: from.into(),
            subject: subject.into(),
            body,
            read: false,
            flagged: false,
            archived: false,
        });
        self.next_message_id += 1;
    }

    /// A routine message that replaces the previous one of its kind (same
    /// sender, subject starting with `kind`) while that one is still unread,
    /// so a player who has not opened yesterday's does not get a pile.
    pub fn message_replacing(&mut self, from: &str, kind: &str, subject: &str, body: String) {
        let date = self.date;
        if let Some(m) = self.inbox.iter_mut().rev().take(200).find(|m| !m.read && !m.archived && m.from == from && m.subject.starts_with(kind)) {
            m.date = date;
            m.subject = subject.into();
            m.body = body;
            return;
        }
        self.message(from, subject, body);
    }

    pub fn fixture(&self, id: u32) -> Option<&Fixture> {
        self.season.fixtures.iter().find(|f| f.id == id)
    }

    /// The player's next unplayed fixture.
    pub fn next_fixture(&self) -> Option<&Fixture> {
        self.season.fixtures.iter().filter(|f| f.result.is_none() && (f.home == self.club_id || f.away == self.club_id)).min_by_key(|f| (f.date, f.id))
    }

    pub fn table(&self, competition_id: Id) -> Vec<TableRow> {
        let clubs = self.season.leagues.get(&competition_id).cloned().unwrap_or_default();
        let mut rows = league_table(&self.season.fixtures, competition_id, &clubs);
        // Points taken off under the financial rules.
        if rows.iter().any(|r| extra::fairplay::deduction(self, r.club_id) > 0) {
            for r in &mut rows {
                r.points = r.points.saturating_sub(extra::fairplay::deduction(self, r.club_id));
            }
            rows.sort_by(|a, b| {
                let gd = |r: &TableRow| i32::from(r.goals_for) - i32::from(r.goals_against);
                b.points.cmp(&a.points).then(gd(b).cmp(&gd(a))).then(b.goals_for.cmp(&a.goals_for)).then(a.club_id.cmp(&b.club_id))
            });
        }
        rows
    }
}

/// Sorted league table: points, goal difference, goals scored, then name order of ids.
pub fn league_table(fixtures: &[Fixture], competition_id: Id, clubs: &[Id]) -> Vec<TableRow> {
    table_from(fixtures.iter().filter(|f| f.competition_id == competition_id && f.kind == FixtureKind::League), clubs)
}

/// A table of the given clubs from some fixtures (unplayed ones are skipped).
pub fn table_from<'a>(fixtures: impl Iterator<Item = &'a Fixture>, clubs: &[Id]) -> Vec<TableRow> {
    let mut rows: BTreeMap<Id, TableRow> = clubs.iter().map(|&c| (c, TableRow { club_id: c, ..TableRow::default() })).collect();
    let mut played: Vec<&Fixture> = fixtures.filter(|f| f.result.is_some()).collect();
    played.sort_by_key(|f| (f.date, f.id));
    for f in played {
        let r = f.result.as_ref().unwrap();
        for (club, gf, ga) in [(f.home, r.home_goals, r.away_goals), (f.away, r.away_goals, r.home_goals)] {
            let Some(row) = rows.get_mut(&club) else { continue };
            row.played += 1;
            row.goals_for += u16::from(gf);
            row.goals_against += u16::from(ga);
            let c = match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => {
                    row.won += 1;
                    row.points += 3;
                    'W'
                }
                std::cmp::Ordering::Equal => {
                    row.drawn += 1;
                    row.points += 1;
                    'D'
                }
                std::cmp::Ordering::Less => {
                    row.lost += 1;
                    'L'
                }
            };
            row.form.push(c);
            if row.form.len() > 5 {
                row.form.remove(0);
            }
        }
    }
    let mut out: Vec<TableRow> = rows.into_values().collect();
    out.sort_by(|a, b| {
        let gd = |r: &TableRow| i32::from(r.goals_for) - i32::from(r.goals_against);
        b.points.cmp(&a.points).then(gd(b).cmp(&gd(a))).then(b.goals_for.cmp(&a.goals_for)).then(a.club_id.cmp(&b.club_id))
    });
    out
}

/// Starts a career at a club. The world's date moves to the career date.
pub fn new_career(world: &mut World, club_id: Id, seat: Seat) -> Result<Career, String> {
    let club = world.club(club_id).ok_or("unknown club")?;
    let playable = world.competition(club.competition_id).map(|c| c.playable).unwrap_or(false);
    if !playable {
        return Err("pick a club from a playable league (background leagues cannot be managed)".into());
    }
    roles::validate(world, club_id, &seat)?;
    let date = world.meta.current_date.unwrap_or(world.meta.start_date);
    let seed = world.meta.seed ^ hash_str(&format!("career-{club_id}"));
    let now_nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let career_uid = seed ^ now_nanos.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut career = Career {
        version: CAREER_VERSION,
        club_id,
        seat,
        date,
        seed,
        career_uid,
        season: Season {
            year: date.year,
            fixtures: Vec::new(),
            cups: Vec::new(),
            playoffs: Vec::new(),
            league_end: date,
            rollover: date,
            leagues: BTreeMap::new(),
            stats: BTreeMap::new(),
            continental: Vec::new(),
            euro: Vec::new(),
            tracked: BTreeMap::new(),
        },
        clubs: BTreeMap::new(),
        players: BTreeMap::new(),
        inbox: Vec::new(),
        history: Vec::new(),
        next_fixture_id: 1,
        next_message_id: 1,
        sacked: false,
        retired_spectator: false,
        euro_record: Default::default(),
        club_elo: Default::default(),
        intl: Default::default(),
        youth: Default::default(),
        pending_prizes: Vec::new(),
        market: market::Market::default(),
        recruit: recruit::Recruitment::default(),
        scouting: scouting::Scouting::default(),
        editor_used: false,
        talk: crate::talk::Talk::default(),
        role: roles::RoleState::default(),
        player_history: BTreeMap::new(),
        staff_history: BTreeMap::new(),
        commercial: commercial::Commercial::default(),
        news: news::NewsDesk::default(),
        diary: schedule::Diary::default(),
        training: training::Training::default(),
        duties: duties::Duties::default(),
        staffing: staffing::Staffing::default(),
        academy: academy::Academy::default(),
        agenda: agenda::Agenda::default(),
        dynamics: dynamics::Dynamics::default(),
        board: board::Board::default(),
        facilities: facilities::Facilities::default(),
        profile: profile::Profile::default(),
        wallet: None,
        city: city::CityLife::default(),
        active_leagues: Vec::new(),
        last_match: None,
        chronicle: Default::default(),
        tactics_lab: Default::default(),
        extra: Default::default(),
        speed: Default::default(),
        archive: Default::default(),
        pds: Default::default(),
        kickfeed: Default::default(),
        supporters: Default::default(),
        assistant: Default::default(),
        statlab: Default::default(),
        departed: Default::default(),
    };
    let scales = economy::Scales::new(world);
    for c in &world.clubs {
        let tactic = sheets::ai_tactic(world, c.id);
        career.clubs.insert(
            c.id,
            ClubState {
                tactic,
                saved_tactics: Vec::new(),
                board_confidence: 60.0,
                ticket_price: economy::board_ticket_price(world, &scales, c.id),
                expected_position: 0,
                ledger: Ledger::default(),
            },
        );
    }
    if seat.manager {
        // The player's own manager role: release the AI manager's job.
        let manager_ids: Vec<Id> = world.club_staff(club_id).filter(|s| s.role == StaffRole::Manager).map(|s| s.id).collect();
        for s in world.staff.iter_mut().filter(|s| manager_ids.contains(&s.id)) {
            s.club_id = None;
            s.contract = None;
        }
    }
    for p in &world.players {
        career.players.insert(p.id, PlayerState::default());
    }
    // Clean any scraped placeholder youth-team names (e.g. "AHLU19-1") in
    // pre-built databases before starting the career.
    crate::tidy::sanitize_placeholder_names(world, None);
    // Injuries, bans, agreed moves and history a real-data pack carries.
    hydrate::hydrate_from_world(world, &mut career);
    let shields = initial_shields(world);
    let entries = euro::initial_entries(world);
    start_season(world, &mut career, date.year, shields, entries);
    elo::ensure(world, &mut career);
    world.meta.current_date = Some(career.date);
    training::ensure(world, &mut career);
    duties::ensure(world, &mut career);
    dynamics::ensure(world, &mut career);
    extra::clubhouse::seed_affiliates_from_heritage(world, &mut career);

    let club = world.club(club_id).unwrap();
    let club_name = club.name.clone();
    let comp = world.competition(club.competition_id).map(|c| c.name.clone()).unwrap_or_default();
    let expected = career.clubs[&club_id].expected_position;
    let role = match (seat.owner, seat.manager) {
        (true, true) => "owner and manager",
        (true, false) => "owner",
        _ => "manager",
    };
    let body = if seat.manager && !seat.owner {
        format!(
            "Welcome to {}. The board expects a finish around {} in {}. Keep their confidence up: results below expectations for long enough will cost you the job.",
            club_name,
            ordinal(expected),
            comp
        )
    } else {
        format!(
            "You are now the {role} of {}. The club plays in {comp} and supporters hope for a finish around {}. Set ticket prices and budgets from the Club screen.",
            club_name,
            ordinal(expected)
        )
    };
    if seat.owner || seat.manager {
        career.message("Board", "Welcome", body);
    }
    roles::on_start(world, &mut career);
    extra::jobs::seed_initial_vacancies(world, &mut career);
    if seat.manager {
        agenda::schedule_milestone_press(&mut career, format!("New appointment press conference — {club_name}"), 1);
    }
    Ok(career)
}

pub fn ordinal(n: u8) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// A super cup match: competition, then the two clubs.
pub(crate) type SuperCup = (Id, Id, Id);

/// First season super cups: each nation's two best-known top-flight clubs.
fn initial_shields(world: &World) -> Vec<SuperCup> {
    let mut out = Vec::new();
    for comp in world.competitions.iter().filter(|c| c.is_super_cup()) {
        let mut top: Vec<&crate::model::Club> = world.clubs.iter().filter(|c| c.tier == 1 && c.nation == comp.nation).collect();
        top.sort_by(|a, b| b.reputation.cmp(&a.reputation).then(a.id.cmp(&b.id)));
        if let (Some(a), Some(b)) = (top.first(), top.get(1)) {
            out.push((comp.id, a.id, b.id));
        }
    }
    out
}

/// Builds the fixtures, cups and expectations for a season.
pub(crate) fn start_season(world: &mut World, career: &mut Career, year: i32, shields: Vec<SuperCup>, entries: euro::Entries) {
    let dates = SeasonDates::new(year);
    let mut rng = Rng::new(career.seed).fork(&format!("season-{year}"));
    let mut next_id = career.next_fixture_id;
    let mut fixtures = calendar::league_fixtures(world, &dates, &mut rng, &mut next_id);
    for (comp, a, b) in shields {
        fixtures.push(Fixture {
            id: next_id,
            competition_id: comp,
            kind: FixtureKind::Cup,
            round: 1,
            round_name: "Final".into(),
            date: dates.shield,
            home: a,
            away: b,
            neutral: true,
            knockout: true,
            result: None,
            leg: 0,
            venue: None,
            kickoff: 0,
            televised: false,
        });
        next_id += 1;
    }
    career.next_fixture_id = next_id;
    let leagues = world.competitions.iter().filter(|c| c.kind == CompetitionKind::League).map(|c| (c.id, c.club_ids.clone())).collect::<BTreeMap<_, _>>();
    // Last season's regular income, read before the ledgers are wiped: it
    // sets the career club's transfer budget. (AI boards set theirs at the
    // rollover, in `ai_budgets`.)
    let revenue: BTreeMap<Id, i64> = career.clubs.iter().map(|(id, cs)| (*id, regular_income(&cs.ledger))).collect();
    // Board expectations: rank by squad strength (best fourteen players),
    // with reputation breaking ties.
    crate::model::squad_index::with(world, || {
        for clubs in leagues.values() {
            let strength = |id: Id| -> u32 {
                let mut a: Vec<u32> = world.squad(id).filter(|p| p.squad == crate::model::SquadRole::Senior).map(|p| u32::from(p.ability)).collect();
                a.sort_unstable_by(|x, y| y.cmp(x));
                a.iter().take(14).sum::<u32>() * 10 + world.club(id).map(|c| u32::from(c.reputation)).unwrap_or(0) / 10
            };
            let mut ranked: Vec<(Id, u32)> = clubs.iter().map(|&id| (id, strength(id))).collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            for (i, (id, _)) in ranked.iter().enumerate() {
                if let Some(cs) = career.clubs.get_mut(id) {
                    cs.expected_position = i as u8 + 1;
                    cs.board_confidence = cs.board_confidence.max(50.0);
                    cs.ledger = Ledger::default();
                }
            }
        }
    });
    // Season budgets. Even an Owner-Manager cannot hold a phantom positive
    // transfer budget while overdrawn or under a transfer fee embargo, but once
    // solvent and clear of embargo an Owner-Manager recovers sensible budgets
    // instead of remaining trapped at £0 TB / negative wage room.
    if career.history.is_empty() {
        // First season keeps valid generated/database budgets, but lifts any
        // solvent, non-embargoed club whose DB wage budget starts below its
        // actual payroll or whose transfer budget is £0 despite healthy cash.
        let all_w = market::all_weekly_wages(world);
        for c in &mut world.clubs {
            let embargoed = extra::fairplay::club_embargo(career, c.id).is_some();
            let current_w = all_w.get(&c.id).map(|(p, s)| p + s).unwrap_or(0);
            if embargoed || c.finances.balance < 0 {
                c.finances.transfer_budget = 0;
            } else {
                if c.finances.transfer_budget <= 0 && c.finances.balance >= 2_000_000 {
                    c.finances.transfer_budget = transfer_budget(c.finances.balance, 0, 0.35, 0.0);
                }
                let min_wage = (current_w * 108 / 100 / 50 * 50).max(1_000);
                if c.finances.wage_budget_weekly < current_w {
                    c.finances.wage_budget_weekly = min_wage;
                }
            }
        }
    } else if career.seat.at_club() {
        let embargoed = extra::fairplay::club_embargo(career, career.club_id).is_some();
        let (pw, sw) = market::weekly_wages(world, career.club_id);
        let current_w = pw + sw;
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == career.club_id) {
            let income = revenue.get(&c.id).copied().unwrap_or(0);
            if embargoed || c.finances.balance < 0 {
                c.finances.transfer_budget = 0;
            } else {
                let default_tb = transfer_budget(c.finances.balance, income, 0.35, 0.12);
                if !career.seat.owner {
                    c.finances.transfer_budget = default_tb;
                } else {
                    // Keep any higher manual Owner-Manager allocation (capped
                    // safely to available cash), while lifting small leftover
                    // budgets back to the club's seasonal default each summer.
                    let cap = (c.finances.balance.saturating_mul(80) / 100).max(default_tb);
                    c.finances.transfer_budget = c.finances.transfer_budget.min(cap).max(default_tb);
                }
            }
            let min_wage = (current_w * 110 / 100 / 50 * 50).max(1_000);
            let reserve_weekly = if c.finances.balance > 0 {
                (((c.finances.balance as f64 * 0.12) / 52.0) as i64 / 50 * 50).max(0)
            } else {
                0
            };
            let target_wage = if c.finances.balance >= 0 {
                min_wage.max(c.finances.wage_budget_weekly).max((((income as f64 * 0.72) / 52.0) as i64 / 50 * 50 + reserve_weekly).min(current_w * 135 / 100 / 50 * 50))
            } else {
                c.finances.wage_budget_weekly
            };
            if !career.seat.owner {
                c.finances.wage_budget_weekly = target_wage.max(min_wage);
            } else if c.finances.balance >= 0 && c.finances.wage_budget_weekly < min_wage {
                c.finances.wage_budget_weekly = target_wage.max(min_wage);
            }
        }
    }
    let finished = career.season.year;
    archive_stats(career);
    chronicle::after_archive(world, career, finished);
    record_development(world, career);
    record_staff_seasons(world, career);
    record_attendance(world, career);
    crate::attrs::season_update(world);
    crate::database::age_looks(world, year);
    crate::database::prune_links(world);
    career.season = Season {
        year,
        fixtures,
        cups: calendar::cup_plans(world, &dates),
        playoffs: Vec::new(),
        league_end: dates.league_end,
        rollover: dates.rollover(),
        leagues,
        stats: BTreeMap::new(),
        continental: Vec::new(),
        euro: Vec::new(),
        tracked: BTreeMap::new(),
    };
    euro::start(world, career, &dates, entries);
    // The broadcasters' first picks for the opening weeks.
    tv::pick(world, career);
    for p in career.players.values_mut() {
        p.yellows = 0;
        p.comp_yellows.clear();
        p.suspended = p.suspended.min(1);
        p.apps = 0;
        p.goals = 0;
        p.assists = 0;
        p.rating_sum = 0.0;
        p.minutes = 0;
    }
    board::new_season(world, career);
    extra::new_season(world, career);
    extra::registration::sync_ai_registrations(world, career);
}

/// Gate, TV, commercial, sponsorship and prize money: what a club earns
/// from football in a season, before transfers and owners' money.
fn regular_income(l: &Ledger) -> i64 {
    l.gate + l.tv + l.commercial + l.sponsorship + l.prize
}

/// A board's transfer budget: a share of the money in the bank plus a
/// slice of what the club earns in a season, so a market still moves when
/// cash is thin.
fn transfer_budget(balance: i64, income: i64, from_bank: f64, slice: f64) -> i64 {
    ((balance.max(0) as f64 * from_bank + income.max(0) as f64 * slice) / 1000.0).round() as i64 * 1000
}

/// The rollover, once promotion and relegation are settled and before
/// contracts that ran out are renewed: every AI board sets its budgets for
/// the season ahead, so renewals, squad top-ups and the summer market all
/// work to them.
///
/// The wage budget is what the club can afford to pay its players and
/// staff week by week: the income it expects in the division it will play
/// in, times a share that depends on its cash, less what its contracts will
/// cost on top of wages (match bonuses and image rights, from last season's
/// appearances) and any overdraft interest. Signing-on and agents' fees are
/// one-off costs: they come out of the transfer budget, as fees do.
pub(crate) fn ai_budgets(world: &mut World, career: &Career) {
    let old_comp: BTreeMap<Id, Id> = career.season.leagues.iter().flat_map(|(comp, clubs)| clubs.iter().map(move |c| (*c, *comp))).collect();
    // What a division pays a club in a season: central TV money, commercial
    // income scaled to club reputation/tier, and an average share of the prize.
    let division = |comp: Id, club: &crate::model::Club| -> i64 {
        let Some(k) = world.competition(comp) else { return 0 };
        let tier = k.tier.unwrap_or(5);
        let tv = economy::tv_weekly(world, comp);
        let commercial = commercial::weekly_for_tier(world, club, tier);
        let prize = economy::prize_pot(world, comp) / k.club_ids.len().max(1) as i64;
        52 * (tv + commercial) + prize
    };
    // Bonuses and image rights the clubs' contracts will cost next season.
    let mut extras: BTreeMap<Id, f64> = BTreeMap::new();
    for p in &world.players {
        let (Some(club), Some(c)) = (p.club_id, &p.contract) else { continue };
        let t = &c.terms;
        let mut cost = 0.0;
        if let Some(s) = career.players.get(&p.id) {
            cost += f64::from(s.apps) * (t.appearance_bonus as f64 + t.clean_sheet_bonus as f64 * CLEAN_SHEET_RATE())
                + f64::from(s.goals) * t.goal_bonus as f64
                + f64::from(s.assists) * t.assist_bonus as f64;
        }
        let pct = t.clauses.image_rights_pct;
        if pct > 0 {
            cost += extra::contracts::image_weekly(world, p) * 52.0 * f64::from(pct) / 100.0;
        }
        *extras.entry(club).or_insert(0.0) += cost;
    }
    let all = market::all_weekly_wages(world);
    let interest_rate = extra::finance::OVERDRAFT_MONTHLY() / 100.0 * 12.0;
    let plans: Vec<(Id, i64, i64)> = world
        .clubs
        .iter()
        .filter(|c| c.id != career.club_id)
        .map(|c| {
            let last = career.clubs.get(&c.id).map(|cs| regular_income(&cs.ledger)).unwrap_or(0);
            // A club that has gone up or down expects its new division's money.
            let moved = old_comp.get(&c.id).filter(|&&old| old != c.competition_id);
            let income = match moved {
                Some(&old) => last + division(c.competition_id, c) - division(old, c),
                None => last,
            };
            let current_w = all.get(&c.id).map(|(p, s)| p + s).unwrap_or(0);
            let balance = c.finances.balance;
            // In debt, or with too little in the bank, the board plans a
            // surplus: a smaller share for wages and a thinner slice for fees.
            let thin = balance < 0 || (balance as f64) < income as f64 * THIN_RESERVES();
            let wage_budget = if income <= 0 {
                c.finances.wage_budget_weekly.max(current_w * 108 / 100 / 50 * 50)
            } else {
                let share = if thin {
                    WAGE_SHARE_DEBT()
                } else if balance as f64 > income as f64 * RICH_RESERVES() {
                    WAGE_SHARE_RICH()
                } else {
                    WAGE_SHARE()
                };
                let interest = ((-balance).max(0) as f64 * interest_rate).min(income as f64 * 0.12);
                let extra = extras.get(&c.id).copied().unwrap_or(0.0);
                // Cash-rich clubs can sustainably deploy a slice of surplus
                // bank reserves into wages instead of starving their squad
                // while hoarding hundreds of millions.
                let reserve_cushion = if balance > 0 {
                    (balance as f64 - income as f64 * RICH_RESERVES()).max(0.0) * 0.22
                } else {
                    0.0
                };
                let base_weekly = (((income as f64 * share + reserve_cushion - extra - interest) / 52.0) as i64 / 50 * 50).max(1_000);
                if !thin && balance > 0 {
                    let ceiling = (((income as f64 * 1.15 + reserve_cushion) / 52.0) as i64 / 50 * 50).max(base_weekly);
                    let pct = if balance >= 100_000_000 { 116 } else { 108 };
                    let floor = (current_w * pct / 100 / 50 * 50).min(ceiling);
                    base_weekly.max(floor)
                } else {
                    base_weekly
                }
            };
            // The board plans within the league's wage rule it is judged by
            // (wages as a share of revenue), not past it: a club already
            // over it gets no room for new wages until it is back inside.
            let wage_budget = if income > 0 {
                let limit = extra::fairplay::wage_limit(world, c.id) as f64 / 100.0;
                let rule_weekly = ((income as f64 * (limit - WAGE_RULE_MARGIN()).max(0.1) / 52.0) as i64 / 50 * 50).max(1_000);
                wage_budget.min(rule_weekly)
            } else {
                wage_budget
            };
            let embargoed = extra::fairplay::club_embargo(career, c.id).is_some();
            let tb = if embargoed || balance < -(income / 2).max(5_000_000) {
                0
            } else {
                let slice = if thin { TRANSFER_SLICE_DEBT() } else { TRANSFER_SLICE() };
                transfer_budget(balance, income, TRANSFER_FROM_BANK(), slice)
            };
            (c.id, tb, wage_budget)
        })
        .collect();
    let club_idx: std::collections::HashMap<Id, usize> = world.clubs.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    for (id, transfer, wage) in plans {
        if let Some(&i) = club_idx.get(&id) {
            world.clubs[i].finances.transfer_budget = transfer;
            world.clubs[i].finances.wage_budget_weekly = wage;
        }
    }
}

/// The rollover, once promotion and relegation are settled: every board
/// prices its tickets for the season ahead from its new division, its
/// nation's money and how full its ground gets. An owner in the player's
/// seat keeps the price they set.
pub(crate) fn set_ticket_prices(world: &World, career: &mut Career) {
    let scales = economy::Scales::new(world);
    let owner_club = (career.seat.owner && career.seat.at_club()).then_some(career.club_id);
    for c in &world.clubs {
        if Some(c.id) == owner_club {
            continue;
        }
        let price = economy::board_ticket_price(world, &scales, c.id);
        if let Some(cs) = career.clubs.get_mut(&c.id) {
            cs.ticket_price = price;
        }
    }
}

/// Notes each archived player's ability, potential and reputation on the
/// season just finished, so profiles can show how the career developed.
fn record_development(world: &World, career: &mut Career) {
    let year = career.season.year;
    for (id, seasons) in career.player_history.iter_mut() {
        let Some(p) = world.player(*id) else { continue };
        for s in seasons.iter_mut().filter(|s| s.year == year) {
            s.ability = Some(p.ability);
            s.potential = Some(p.hidden.potential);
            s.reputation = Some(p.reputation.current);
        }
    }
}

/// Notes where each member of staff worked in the season just finished.
fn record_staff_seasons(world: &World, career: &mut Career) {
    let year = career.season.year;
    for s in &world.staff {
        if let Some(club_id) = s.club_id {
            career.staff_history.entry(s.id).or_default().push(StaffSeason { year, club_id, role: s.role });
        }
    }
}

/// Keeps each club's league attendance from the season just finished.
fn record_attendance(world: &mut World, career: &Career) {
    let mut gates: BTreeMap<Id, Vec<u32>> = BTreeMap::new();
    for f in career.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && !f.neutral) {
        if let Some(r) = &f.result {
            if r.attendance > 0 {
                gates.entry(f.home).or_default().push(r.attendance);
            }
        }
    }
    for club in world.clubs.iter_mut() {
        let Some(g) = gates.get(&club.id) else { continue };
        let s = &mut club.record.supporters;
        s.average_attendance = (g.iter().map(|&x| u64::from(x)).sum::<u64>() / g.len() as u64) as u32;
        s.min_attendance = g.iter().copied().min().unwrap_or(0);
        s.max_attendance = g.iter().copied().max().unwrap_or(0);
    }
}

/// Bank loan repayments on the first of the month.
/// Splits interest (operating finance cost, counted in FFP and tax) from
/// principal repayment (cash flow only), and enforces positive amortization so
/// malformed database loans with `monthly_repayment <= interest` always pay down.
pub(crate) fn repay_loans(world: &mut World, career: &mut Career) {
    let today = career.date;
    for club in world.clubs.iter_mut().filter(|c| !c.finances.loans.is_empty()) {
        let mut paid_interest = 0;
        let mut paid_principal = 0;
        for loan in club.finances.loans.iter_mut().filter(|l| l.remaining > 0) {
            let interest = (loan.remaining as f64 * f64::from(loan.interest_pct.max(0.0)) / 1200.0).round() as i64;
            let scheduled = if loan.monthly_repayment <= interest {
                // Guard against negative or zero amortization on imported loans:
                // retire principal linearly by `loan.ends` (or over 12 months if past due).
                let days_left = today.days_until(loan.ends);
                let min_principal = if days_left > 0 {
                    let months = (days_left / 30).clamp(1, 360);
                    (loan.remaining / months).max(1)
                } else {
                    (loan.borrowed.max(loan.remaining) / 12).max(1)
                };
                interest + min_principal
            } else {
                loan.monthly_repayment
            };
            let pay = scheduled.max(0).min(loan.remaining + interest);
            let interest_part = interest.min(pay);
            let principal_part = (pay - interest_part).min(loan.remaining);
            loan.remaining = (loan.remaining - principal_part).max(0);
            paid_interest += interest_part;
            paid_principal += principal_part;
        }
        club.finances.loans.retain(|l| l.remaining > 0);
        club.finances.balance -= paid_interest + paid_principal;
        if let Some(cs) = career.clubs.get_mut(&club.id) {
            cs.ledger.loans += paid_interest;
            cs.ledger.loan_principal += paid_principal;
        }
    }
}

/// Adds the finished season's numbers to each player's career record.
fn archive_stats(career: &mut Career) {
    let year = career.season.year;
    let mut totals: BTreeMap<(Id, Id), PastSeason> = BTreeMap::new();
    for (&comp_id, comp) in &career.season.stats {
        for (&player, line) in comp {
            let t = totals.entry((player, line.club_id)).or_insert_with(|| PastSeason { year, club_id: line.club_id, ..PastSeason::default() });
            t.by_competition.push(CompetitionSeason {
                competition_id: comp_id,
                apps: line.apps,
                starts: line.starts,
                minutes: line.minutes,
                goals: line.goals,
                assists: line.assists,
                yellow: line.yellow,
                red: line.red,
                clean_sheets: line.clean_sheets,
                average_rating: (line.apps > 0).then(|| (line.rating_sum / f32::from(line.apps) * 100.0).round() / 100.0),
            });
            t.apps += line.apps;
            t.goals += line.goals;
            t.assists += line.assists;
            let sum = t.average_rating.unwrap_or(0.0) + line.rating_sum;
            t.average_rating = Some(sum);
        }
    }
    for ((player, _), mut t) in totals {
        t.average_rating = t.average_rating.filter(|_| t.apps > 0).map(|sum| (sum / f32::from(t.apps) * 100.0).round() / 100.0);
        career.player_history.entry(player).or_default().push(t);
    }
}

/// Moves the calendar forward to the player's next match day, the end of a
/// season, or a sacking.
pub fn advance(world: &mut World, career: &mut Career, pack: &Pack) -> Stop {
    if career.sacked {
        if career.retired_spectator || extra::jobs::out_of_work(career) {
            let rolled = end_day(world, career, pack);
            if let Some(year) = rolled {
                career.role.wake = false;
                return Stop::SeasonEnd { year };
            }
            return Stop::Week { date: career.date };
        }
        return Stop::Sacked;
    }
    for _ in 0..400 {
        if let Some(f) =
            career.season.fixtures.iter().find(|f| f.date == career.date && f.result.is_none() && (f.home == career.club_id || f.away == career.club_id))
        {
            if roles::follows_matches(career) {
                return Stop::MatchDay { fixture_id: f.id };
            }
        }
        if let Some(id) = intl::job::match_today(career) {
            return Stop::IntlMatchDay { fixture_id: id };
        }
        if schedule::stop_today(career) {
            return Stop::Week { date: career.date };
        }
        if agenda::stop_today(world, career) {
            return Stop::Week { date: career.date };
        }
        let rolled = end_day(world, career, pack);
        if career.sacked {
            return Stop::Sacked;
        }
        if let Some(year) = rolled {
            career.role.wake = false;
            return Stop::SeasonEnd { year };
        }
        if roles::stop_today(world, career) {
            return Stop::Week { date: career.date };
        }
        // Stop on the day of a new draw or other news only via the inbox.
    }
    Stop::SeasonEnd { year: career.season.year }
}

/// Moves on one day (the Continue button once the day's diary is done):
/// finishes today, then stops on the new morning. Stops at once if the
/// player's match is today and still to be played.
pub fn advance_day(world: &mut World, career: &mut Career, pack: &Pack) -> Stop {
    if career.sacked {
        if career.retired_spectator || extra::jobs::out_of_work(career) {
            let rolled = end_day(world, career, pack);
            if let Some(year) = rolled {
                career.role.wake = false;
                return Stop::SeasonEnd { year };
            }
            return Stop::Week { date: career.date };
        }
        return Stop::Sacked;
    }
    if let Some(f) =
        career.season.fixtures.iter().find(|f| f.date == career.date && f.result.is_none() && (f.home == career.club_id || f.away == career.club_id))
    {
        if roles::follows_matches(career) {
            return Stop::MatchDay { fixture_id: f.id };
        }
    }
    if let Some(id) = intl::job::match_today(career) {
        return Stop::IntlMatchDay { fixture_id: id };
    }
    let rolled = end_day(world, career, pack);
    if career.sacked {
        return Stop::Sacked;
    }
    if let Some(year) = rolled {
        career.role.wake = false;
        return Stop::SeasonEnd { year };
    }
    // The new day's reminders and meetings land in the inbox now.
    schedule::stop_today(career);
    agenda::stop_today(world, career);
    roles::stop_today(world, career);
    Stop::Week { date: career.date }
}

/// Plays the player's fixture today. `watch` runs the full engine with a
/// replay; otherwise the full engine runs without recording.
pub fn play_match(world: &mut World, career: &mut Career, pack: &Pack, watch: bool) -> Result<PlayedMatch, String> {
    let idx = career
        .season
        .fixtures
        .iter()
        .position(|f| f.date == career.date && f.result.is_none() && (f.home == career.club_id || f.away == career.club_id))
        .ok_or("no match today")?;
    pds::settle(world, career);
    duties::matchday::before_kickoff(world, career);
    let fixture = career.season.fixtures[idx].clone();
    let presence = agenda::matchday_presence(world, career, &fixture);
    // `play_match` always simulates the full match synchronously without live
    // human touchline input (even when `watch = true` saves a replay), so let
    // the assistant manage substitutions, shouts and half-time talks while
    // still honouring any configured MatchPlan rules.
    let force_assistant = true;
    // Always recorded, so the analysts can cut clips of the key moments;
    // the frames go to the screen only when the match is watched.
    let mut played = play_fixture(world, career, idx, true, true, force_assistant);
    // Instant results only return the report. Move the large tracks into
    // the retained match so an unwatched match never duplicates them.
    if watch {
        career.last_match = Some(played.clone());
    } else {
        let replay = played.outcome.replay.take();
        let notes = std::mem::take(&mut played.outcome.notes);
        let mut retained = played.clone();
        retained.outcome.replay = replay;
        retained.outcome.notes = notes;
        career.last_match = Some(retained);
    }
    agenda::settle_matchday_presence(world, career, &played.fixture, &presence);
    end_day(world, career, pack);
    Ok(played)
}

/// Plays one fixture by index and applies the result.
fn play_fixture(world: &mut World, career: &mut Career, idx: usize, full_engine: bool, record: bool, force_assistant: bool) -> PlayedMatch {
    let mut prep = span("match prepare", || prepare_fixture(world, career, idx));
    if force_assistant {
        prep.manual = [false, false];
    }
    let outcome = span("match simulate", || {
        if full_engine {
            matchsim::engine::simulate_managed(&prep.home, &prep.away, &prep.cond, record, prep.manual)
        } else {
            matchsim::quick::simulate(&prep.home, &prep.away, &prep.cond)
        }
    });
    span("match conclude", || conclude_fixture(world, career, prep, outcome))
}

/// Plays every fixture of the day at once, each on its own core.
///
/// The player's own match is readied first (the staff's matchday jobs).
/// Then every fixture is prepared and simulated in parallel: preparing only
/// reads the world, and each match draws from its own seed (its fixture's
/// stream), never from a shared one. Last, the results are applied one by
/// one in fixture order, so the save is identical whatever the number of
/// cores. Which fixtures run on the full 2D engine versus the instant model
/// is controlled by `speed::level`.
fn play_day(world: &mut World, career: &mut Career, todays: &[usize]) {
    let user_of = |career: &Career, idx: usize| {
        let f = &career.season.fixtures[idx];
        f.home == career.club_id || f.away == career.club_id
    };
    if todays.iter().any(|&i| user_of(career, i)) {
        duties::matchday::before_kickoff(world, career);
    }
    let (w, c) = (&*world, &*career);
    let played: Vec<(Prepared, MatchOutcome)> = crate::model::squad_index::with(w, || {
        crate::par::map(todays, 2, |&idx| {
            let user = user_of(c, idx);
            let lvl = speed::level(w, c, &c.season.fixtures[idx]);
            let light = lvl == speed::Level::Light;
            let prep = prepare_fixture_at(w, c, idx, light);
            let can_engine = prep.home.starters.len() >= 11 && prep.away.starters.len() >= 11;
            let outcome = if user && can_engine {
                // Unwatched / holiday-simmed user matches hand touchline
                // management to the assistant rather than freezing subs.
                matchsim::engine::simulate_managed(&prep.home, &prep.away, &prep.cond, true, [false, false])
            } else if lvl == speed::Level::Engine && can_engine {
                span("ai full sim", || matchsim::engine::simulate_managed(&prep.home, &prep.away, &prep.cond, false, [false, false]))
            } else {
                span("quick sim", || matchsim::quick::simulate(&prep.home, &prep.away, &prep.cond))
            };
            (prep, outcome)
        })
    });
    for (prep, outcome) in played {
        span("match conclude", || conclude_fixture(world, career, prep, outcome));
    }
}

/// Everything about a fixture that is settled before kick-off.
pub(crate) struct Prepared {
    pub idx: usize,
    pub home: TeamSheet,
    pub away: TeamSheet,
    pub cond: MatchConditions,
    pub stadium: String,
    pub attendance: u32,
    pub away_attendance: u32,
    pub weather: Weather,
    /// Weather, pitch, temperature and the referee, as the screens show them.
    pub conditions: extra::conditions::Conditions,
    /// Sides a human manages (decides on injuries, no fatigue substitutions).
    pub manual: [bool; 2],
    /// Both clubs' players at kick-off (read while the squad index is up, so
    /// the result needs no scan of every player in the world).
    squads: [Vec<Id>; 2],
}

/// Match stakes for an AI manager: +1 must-win (late title/relegation push),
/// -1 happy to take a draw (away underdog at a stronger side), 0 normal.
fn match_stakes(world: &World, career: &Career, f: &Fixture, club_id: Id, opp_id: Id, away: bool) -> i8 {
    if f.kind == FixtureKind::Friendly {
        return 0;
    }
    if f.kind == FixtureKind::League {
        let rows = career.table(f.competition_id);
        let n = rows.len();
        if n >= 6 {
            if let Some(pos) = rows.iter().position(|r| r.club_id == club_id) {
                let played = rows[pos].played;
                let total_games = (n.saturating_sub(1) * 2) as u16;
                if played * 4 >= total_games * 3 {
                    let pts = rows[pos].points;
                    let leader_pts = rows[0].points;
                    if pos > 0 && pos <= 3 && leader_pts.saturating_sub(pts) <= 5 {
                        return 1;
                    }
                    let drop_zone = n.saturating_sub(3);
                    if pos >= drop_zone.saturating_sub(1) {
                        let safe_pts = rows[drop_zone.saturating_sub(1)].points;
                        if safe_pts.saturating_sub(pts) <= 5 {
                            return 1;
                        }
                    }
                }
            }
        }
    }
    if away && !f.knockout {
        let ours = world.club(club_id).map(|c| c.reputation).unwrap_or(50);
        let theirs = world.club(opp_id).map(|c| c.reputation).unwrap_or(50);
        if theirs >= ours.saturating_add(10) {
            return -1;
        }
    }
    0
}

pub(crate) fn prepare_fixture(world: &World, career: &Career, idx: usize) -> Prepared {
    prepare_fixture_at(world, career, idx, false)
}

/// As [`prepare_fixture`]; `light` skips the build-up that only matters
/// where someone is watching (opposition plans, preparation days and
/// Performance Dynamics), for fixtures far from the player (`speed`).
pub(crate) fn prepare_fixture_at(world: &World, career: &Career, idx: usize, light: bool) -> Prepared {
    let fixture = career.season.fixtures[idx].clone();
    // The referee and the weather come first from the fixture's own stream,
    // so the forecast and the appointment seen beforehand are the day's.
    let (referee, weather, mut rng) = span("prep draw", || extra::conditions::draw(world, career, &fixture));
    // Loanees barred from facing their parent club sit competitive matches out.
    let league = fixture.kind == FixtureKind::League;
    let vs = |opp: Id| (fixture.kind != FixtureKind::Friendly).then_some((opp, league, fixture.competition_id));
    let mut home = span("prep sheet", || sheets::build_sheet_vs(world, career, fixture.home, false, vs(fixture.away)));
    let mut away = span("prep sheet", || sheets::build_sheet_vs(world, career, fixture.away, true, vs(fixture.home)));
    // Prevent kit clashes (e.g. red home vs red away) by switching the away
    // side to their home kit, third kit, or a high-contrast fallback.
    if let Some(away_club) = world.club(fixture.away) {
        let worn = kit_design::resolve_away(&home.kit_primary, away_club);
        away.kit = SheetKit::of(&worn, &kit_design::keeper(away_club), away.kit.crest);
        away.kit_primary = worn.primary;
        away.kit_secondary = worn.secondary;
    }
    for (sheet, opp) in [(&mut home, fixture.away), (&mut away, fixture.home)] {
        // The analyst's report and the physio's fragile returns.
        span("prep staff", || roles::staff::adjust(career, sheet.club_id, fixture.id, opp, &mut sheet.instructions));
        for p in sheet.starters.iter_mut().chain(sheet.bench.iter_mut()) {
            p.injury_proneness =
                p.injury_proneness.saturating_add(roles::staff::injury_risk(career, p.id)).saturating_add(extra::medical::fragile_risk(career, p.id)).min(100);
        }
        // Sharpness, familiarity and the week's preparation.
        span("prep training", || training::match_effects(world, career, sheet));
        // The days of preparation before this match.
        if light {
            continue;
        }
        span("prep prep", || extra::prep::apply(world, career, &fixture, sheet));
        // Performance Dynamics: every state the players carry into the match.
        span("prep pds", || pds::apply_to_sheet(world, career, &fixture, sheet));
    }
    // AI managers adjust to the opponent symmetrically from pre-adaptation
    // kick-off sheets; a manager who hands opposition instructions to the
    // assistant gets the staff report's picks.
    let human = career.manages(career.club_id);
    let base_home = home.clone();
    let base_away = away.clone();
    for (k, opp) in [(0, fixture.away), (1, fixture.home)] {
        let (sheet, other) = if k == 0 { (&mut home, &base_away) } else { (&mut away, &base_home) };
        if human && sheet.club_id == career.club_id {
            if career.tactics_lab.delegate_opposition && career.tactics_lab.club_id == Some(career.club_id) {
                sheet.opposition.retain(|o| o.player.is_none());
                sheet.opposition.extend(tactics_lab::delegated_opposition(world, career, opp));
            }
        } else if !light {
            span("prep adapt", || sheets::adapt_to_opponent(world, sheet, other));
            span("prep tactics_plus", || extra::tactics_plus::before_match(world, career, sheet, other));
            // Match stakes: must-win in late title/relegation push, or happy
            // with a draw away against a much stronger rival.
            sheet.ai.stakes = match_stakes(world, career, &fixture, sheet.club_id, opp, k == 1);
        }
    }
    let home_club = world.club(fixture.home).unwrap();
    let stadium = world.stadium(home_club.stadium_id);
    let (length, width, stadium_name, capacity) = if fixture.neutral {
        (NEUTRAL_PITCH.0, NEUTRAL_PITCH.1, neutral_venue(world, &fixture), 90_000)
    } else {
        let s = stadium.unwrap();
        (f32::from(s.pitch_length_m), f32::from(s.pitch_width_m), s.name.clone(), s.available())
    };
    let official = referee.and_then(|id| world.referees.iter().find(|r| r.id == id));
    let strictness = official.map(|r| r.strictness).unwrap_or(50);
    let conditions = span("prep conditions", || extra::conditions::of(world, career, &fixture));
    let cond = MatchConditions {
        pitch_length: length,
        pitch_width: width,
        weather,
        home_advantage: !fixture.neutral,
        referee_strictness: strictness,
        referee: {
            let mut style = official.map(extra::conditions::style).unwrap_or_default();
            // VAR where the competition has it, or a cup tie at a ground that does.
            let var = |c: Id| world.competition(c).is_some_and(|k| k.record.rules.registration.var);
            if var(fixture.competition_id) || var(home_club.competition_id) {
                style.var = extra::conditions::var_quality(official);
            }
            style
        },
        pitch: conditions.pitch,
        temperature: conditions.temperature,
        knockout: fixture.knockout,
        seed: rng.next_u64(),
        aggregate: fixture.carried(&career.season.fixtures),
    };
    let manual = [human && fixture.home == career.club_id, human && fixture.away == career.club_id];
    let squads = [fixture.home, fixture.away].map(|c| world.squad(c).map(|p| p.id).collect());
    let (attendance, away_attendance) = attendance(world, career, &fixture, capacity, &mut rng);
    Prepared { idx, home, away, cond, stadium: stadium_name, attendance, away_attendance, weather, conditions, manual, squads }
}

pub(crate) fn conclude_fixture(world: &mut World, career: &mut Career, prep: Prepared, outcome: MatchOutcome) -> PlayedMatch {
    let visuals = outcome.replay.as_ref().map(|_| prep.visuals(world, career, &career.season.fixtures[prep.idx]));
    let Prepared { idx, home, away, stadium, attendance, away_attendance, weather, conditions, squads, .. } = prep;
    let fixture = career.season.fixtures[idx].clone();
    apply_result(world, career, idx, &home, &away, &outcome, attendance, away_attendance, &squads);
    extra::referees::record(world, career, &fixture, &conditions, &outcome);
    span("finance after match", || extra::finance::after_fixture(world, career, &fixture, &outcome));
    confront::serve(career, &fixture);
    PlayedMatch { fixture: career.season.fixtures[idx].clone(), home, away, outcome, stadium, weather, conditions: Some(conditions), visuals }
}

/// Where a neutral fixture is played: its own venue, else the home club's
/// national stadium.
pub fn neutral_venue(world: &World, f: &Fixture) -> String {
    f.venue.clone().unwrap_or_else(|| world.national_stadium(world.club_nation(f.home)))
}

/// Today's fixtures other than the player's, by index.
pub(crate) fn other_fixtures_today(career: &Career) -> Vec<usize> {
    (0..career.season.fixtures.len())
        .filter(|&i| {
            let f = &career.season.fixtures[i];
            f.date == career.date && f.result.is_none() && f.home != career.club_id && f.away != career.club_id
        })
        .collect()
}

/// Finishes the day after a live match: the other fixtures were simulated at
/// kick-off and are applied now, in fixture order, as `end_day` would.
pub(crate) fn finish_matchday(world: &mut World, career: &mut Career, pack: &Pack, others: Vec<(Prepared, MatchOutcome)>) {
    for (prep, outcome) in others {
        conclude_fixture(world, career, prep, outcome);
    }
    end_day(world, career, pack);
}

fn attendance(world: &World, career: &Career, f: &Fixture, capacity: u32, rng: &mut Rng) -> (u32, u32) {
    let home = world.club(f.home).unwrap();
    let away = world.club(f.away).unwrap();
    let normal = economy::normal_ticket(world, f.home);
    let price = career.clubs.get(&f.home).map(|c| c.ticket_price).unwrap_or(normal).max(1);
    let price_factor = economy::crowd_factor(price as f64 / normal as f64);
    let interest = match f.kind {
        FixtureKind::League => INTEREST_LEAGUE(),
        FixtureKind::Cup => INTEREST_CUP(),
        FixtureKind::Playoff => INTEREST_PLAYOFF(),
        FixtureKind::Friendly => INTEREST_FRIENDLY(),
    };
    let derby = home.rival_ids.contains(&away.id) || away.rival_ids.contains(&home.id);
    let derby_boost = if derby { 1.2 } else { 1.0 };
    let away_interest = match f.kind {
        FixtureKind::Cup | FixtureKind::Playoff => AWAY_FANS() * 1.6,
        FixtureKind::Friendly => AWAY_FANS() * 0.45,
        FixtureKind::League => AWAY_FANS(),
    } * derby_boost;
    let base = if f.neutral {
        f64::from(home.fan_base + away.fan_base) * NEUTRAL_FANS()
    } else {
        f64::from(home.fan_base) * interest * derby_boost + f64::from(away.fan_base) * away_interest
    };
    let fan_factor = if f.neutral { 1.0 } else { supporters::attendance_factor(world, career, f.home) };
    let factor = price_factor * fan_factor * rng.uniform(0.85, 1.1);
    let total = ((base * factor) as u32).min(capacity).max(MIN_CROWD());
    let away_att = if f.neutral {
        let share = f64::from(away.fan_base) / f64::from((home.fan_base + away.fan_base).max(1));
        ((f64::from(total) * share.clamp(0.32, 0.68)) as u32).min(total)
    } else {
        let alloc_cap = match f.kind {
            FixtureKind::Cup | FixtureKind::Playoff => (f64::from(capacity) * 0.15) as u32,
            FixtureKind::Friendly => (f64::from(capacity) * 0.08) as u32,
            FixtureKind::League => (f64::from(capacity) * 0.10).min(3_200.0) as u32,
        }
        .max(150);
        let away_demand = (f64::from(away.fan_base) * away_interest * factor) as u32;
        away_demand.min(alloc_cap).min(total / 2).max(20.min(total / 4))
    };
    (total, away_att)
}

/// Who played and what happened to them, kept with every result for the
/// match details screen.
pub(crate) fn result_lines(home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome) -> (Vec<calendar::ResultPlayer>, Vec<calendar::ResultEvent>) {
    use calendar::{ResultEvent, ResultPlayer};
    let pos_index = |p: crate::model::Position| crate::model::Position::ALL.iter().position(|x| *x == p).unwrap_or(0) as u8;
    let mut players = Vec::new();
    for (t, sheet) in [home, away].into_iter().enumerate() {
        let line = |id: Id| outcome.players.iter().find(|l| l.id == id);
        for (i, p) in sheet.starters.iter().enumerate() {
            let pos = sheet.slots.get(i).map(|s| s.position).unwrap_or(p.natural_position);
            let (min, rating) = line(p.id).map(|l| (l.minutes, l.rating)).unwrap_or((0, 0.0));
            players.push(ResultPlayer(p.id, t as u8, 1, pos_index(pos), p.number, min.min(255) as u8, (rating * 10.0).round().clamp(0.0, 100.0) as u8));
        }
        let came_on = |id: Id| outcome.events.iter().any(|e| matches!(e.kind, EventKind::Substitution { on, .. } if on == id));
        for p in &sheet.bench {
            let l = line(p.id);
            if came_on(p.id) || l.is_some_and(|l| l.minutes > 0) {
                let (min, rating) = l.map(|l| (l.minutes, l.rating)).unwrap_or((0, 0.0));
                players.push(ResultPlayer(
                    p.id,
                    t as u8,
                    0,
                    pos_index(p.natural_position),
                    p.number,
                    min.min(255) as u8,
                    (rating * 10.0).round().clamp(0.0, 100.0) as u8,
                ));
            }
        }
    }
    let events = outcome
        .events
        .iter()
        .filter_map(|e| {
            let (kind, a, b) = match e.kind {
                EventKind::Yellow { player } => (ResultEvent::YELLOW, player, 0),
                EventKind::Red { player } => (ResultEvent::RED, player, 0),
                EventKind::Substitution { off, on } => (ResultEvent::SUB, off, on),
                EventKind::Injury { player } => (ResultEvent::INJURY, player, 0),
                _ => return None,
            };
            Some(ResultEvent(e.minute, e.team, kind, a, b))
        })
        .collect();
    (players, events)
}

#[allow(clippy::too_many_arguments)]
fn apply_result(
    world: &mut World,
    career: &mut Career,
    idx: usize,
    home: &TeamSheet,
    away: &TeamSheet,
    outcome: &MatchOutcome,
    attendance: u32,
    away_attendance: u32,
    squads: &[Vec<Id>; 2],
) {
    let fixture = career.season.fixtures[idx].clone();
    let goals: Vec<GoalNote> = outcome
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Goal { scorer, penalty, assist, own_goal } => {
                Some(GoalNote { minute: e.minute, stoppage: e.stoppage, team: e.team, player: *scorer, penalty: *penalty, assist: *assist, own_goal: *own_goal })
            }
            _ => None,
        })
        .collect();
    let (players, events) = result_lines(home, away, outcome);
    career.season.fixtures[idx].result = Some(FixtureResult {
        home_goals: outcome.home_goals,
        away_goals: outcome.away_goals,
        extra_time: outcome.extra_time,
        penalties: outcome.penalties,
        goals,
        attendance,
        away_attendance,
        stats: Some([0, 1].map(|t| calendar::ResultStats::of(&outcome.stats[t]))),
        players,
        events,
        formations: Some([home.formation.clone(), away.formation.clone()]),
    });
    // Scouts (or the player) at the ground file their reports.
    scouting::after_fixture(world, career, &fixture, outcome);

    if fixture.kind == FixtureKind::Friendly {
        friendly_result(world, career, &fixture, home, away, outcome, attendance);
        return;
    }

    let continental = is_continental_comp(world, fixture.competition_id);
    serve_club_bans(world, career, fixture.competition_id, squads);
    let competitive = true;
    let rules = world.competition(fixture.competition_id).map(|c| c.record.rules.clone()).unwrap_or_default();
    let red_ban = rules.red_ban();
    let mut injured = Vec::new();
    // Match bonuses in the players' contracts, paid by the club each plays for.
    let mut bonuses: [i64; 2] = [0, 0];
    let mut ai_reds: Vec<(Id, Id)> = Vec::new();
    let user_active_club = if career.seat.at_club() && !career.sacked { Some(career.club_id) } else { None };
    for line in &outcome.players {
        if line.minutes > 0 {
            let side = usize::from(line.team != 0);
            let club = if side == 0 { fixture.home } else { fixture.away };
            if let Some(p) = world.player(line.id).filter(|p| p.club_id == Some(club)) {
                if let Some(c) = &p.contract {
                    let conceded = if line.team == 0 { outcome.away_goals } else { outcome.home_goals };
                    bonuses[side] += c.terms.match_bonus(true, line.goals, line.assists, conceded == 0 && line.minutes >= 60);
                }
            }
        }
        {
            let s = career.players.entry(line.id).or_default();
            if line.minutes > 0 {
                s.apps += 1;
                s.minutes += u32::from(line.minutes);
                s.rating_sum += line.rating;
            }
            s.goals += u16::from(line.goals);
            s.assists += u16::from(line.assists);
            s.condition = line.condition_after.clamp(0.2, 1.0);
            if let Some(days) = line.injury_days {
                s.injury_days = s.injury_days.max(days);
                injured.push(line.id);
            }
        }
        let mut ban = 0;
        let club = if line.team == 0 { fixture.home } else { fixture.away };
        if competitive && (line.red || line.yellow > 0) {
            ban = record_club_card(world, career, fixture.competition_id, line.id, line.yellow, line.red);
            if line.red && line.yellow < 2 && user_active_club != Some(club) {
                ai_reds.push((club, line.id));
            }
        }
        if line.injury_days.is_some() || line.red || line.yellow > 0 {
            chronicle::after_match(career, &fixture, line, club, ban);
        }
    }
    for (club, player) in ai_reds {
        extra::discipline::ai_sent_off(world, career, club, player);
    }
    chronicle::record_book(career, &fixture, outcome.home_goals, outcome.away_goals, attendance);
    elo::on_result(world, career, &fixture, outcome.home_goals, outcome.away_goals, outcome.penalties);

    // A loanee who faced his parent club under a ban lifted for a fee: the
    // borrower pays it to the parent.
    let league = fixture.kind == FixtureKind::League;
    let mut waivers: Vec<(Id, Id, i64, String)> = Vec::new();
    for line in outcome.players.iter().filter(|l| l.minutes > 0) {
        let (club, opp) = if line.team == 0 { (fixture.home, fixture.away) } else { (fixture.away, fixture.home) };
        let Some(p) = world.player(line.id).filter(|p| p.club_id == Some(club)) else { continue };
        let Some(l) = &p.loan else { continue };
        if l.parent_id == opp && l.clauses.vs_parent.bars(league) {
            if let Some(fee) = l.clauses.vs_parent_fee.filter(|&f| f > 0) {
                waivers.push((club, opp, fee, p.person.full_name()));
            }
        }
    }
    for (club, parent, fee, name) in waivers {
        credit(world, career, club, -fee, |l, v| l.transfers_out -= v);
        credit(world, career, parent, fee, |l, v| l.transfers_in += v);
        if career.seat.at_club() && (club == career.club_id || parent == career.club_id) {
            let other = world.club(if club == career.club_id { parent } else { club }).map(|c| c.name.clone()).unwrap_or_default();
            let body = if club == career.club_id {
                format!("{name} played against his parent club {other}: the club paid them the {} fee in his loan to lift the ban.", market::money(fee))
            } else {
                format!("{other} played {name} against us: they paid the {} fee in his loan to lift the ban.", market::money(fee))
            };
            career.message("Club secretary", "Loan clause fee", body);
        }
    }
    for (club, amount) in [(fixture.home, bonuses[0]), (fixture.away, bonuses[1])] {
        if amount > 0 {
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                c.finances.balance -= amount;
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.fees_and_bonuses += amount;
            }
        }
    }
    for id in injured {
        roles::staff::note_injury(career, id);
    }
    for (sheet, gf, ga) in [(home, outcome.home_goals, outcome.away_goals), (away, outcome.away_goals, outcome.home_goals)] {
        if career.seat.at_club() && !career.sacked && career.training.club_id == Some(sheet.club_id) {
            training::after_match(career, sheet, gf > ga, outcome);
        } else {
            training::ai_after_match(career, sheet, outcome);
        }
        if sheet.club_id == career.club_id && career.seat.manager && !career.sacked {
            tactics_lab::record_match(world, career, &fixture, sheet, outcome, usize::from(sheet.club_id != fixture.home));
        }
    }
    record_stats(career, &fixture, home, away, outcome);
    extra::tactics_plus::record(world, career, &fixture, home, away, outcome);
    statlab::record(world, career, &fixture, home, away, outcome);
    if fixture.home != career.club_id && fixture.away != career.club_id {
        if let Some(tm) = calendar::TrackedMatch::from_outcome(home, away, outcome) {
            career.season.tracked.insert(fixture.id, tm);
        }
    }

    // The analyst's call, judged on the result.
    for (club, opp, gf, ga, at_home) in [
        (fixture.home, fixture.away, outcome.home_goals, outcome.away_goals, true),
        (fixture.away, fixture.home, outcome.away_goals, outcome.home_goals, false),
    ] {
        if club == career.club_id {
            let rep = |id: Id| f32::from(world.club(id).map(|c| c.reputation).unwrap_or(40));
            let expected = (1.3 + (rep(club) - rep(opp)) / 40.0 + if at_home && !fixture.neutral { 0.2 } else { -0.1 }).clamp(0.3, 2.6);
            let pts = match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => 3.0,
                std::cmp::Ordering::Equal => 1.0,
                std::cmp::Ordering::Less => 0.0,
            };
            roles::staff::after_match(world, career, fixture.id, pts, expected);
        }
    }

    // Money from the gate.
    let price = career.clubs.get(&fixture.home).map(|c| c.ticket_price).unwrap_or_else(|| economy::normal_ticket(world, fixture.home));
    let gate = i64::from(attendance) * price;
    if fixture.neutral {
        for club in [fixture.home, fixture.away] {
            credit(world, career, club, gate * NEUTRAL_GATE_PERCENT() / 100, |l, v| l.gate += v);
        }
    } else {
        credit(world, career, fixture.home, gate, |l, v| l.gate += v);
    }

    // Board confidence.
    let rep = |id: Id| f32::from(world.club(id).map(|c| c.reputation).unwrap_or(40));
    // Who went through: the aggregate decides a second leg.
    let carried = fixture.carried(&career.season.fixtures);
    let tie_winner = {
        let (h, a) = (u16::from(outcome.home_goals) + u16::from(carried[0]), u16::from(outcome.away_goals) + u16::from(carried[1]));
        if h != a {
            Some(usize::from(a > h))
        } else {
            outcome.penalties.map(|(ph, pa)| usize::from(pa > ph))
        }
    };
    let league_size = career.season.leagues.get(&fixture.competition_id).map(|v| v.len() as f32).unwrap_or(20.0).max(10.0);
    for (side, club, opp) in [(0usize, fixture.home, fixture.away), (1, fixture.away, fixture.home)] {
        let (gf, ga) = if side == 0 { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
        let pts = match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => 3.0,
            std::cmp::Ordering::Equal => 1.0,
            std::cmp::Ordering::Less => 0.0,
        };
        let venue = if fixture.neutral {
            0.0
        } else if side == 0 {
            VENUE_HOME()
        } else {
            VENUE_AWAY()
        };
        // Use the board's expected_position gap for league matches so match-by-match
        // expectation and monthly table checks pull in the same direction.
        let strength_gap = if fixture.kind == FixtureKind::League {
            match (career.clubs.get(&club).map(|c| c.expected_position), career.clubs.get(&opp).map(|c| c.expected_position)) {
                (Some(me), Some(them)) if me > 0 && them > 0 => (f32::from(them) - f32::from(me)) * (25.0 / league_size),
                _ => rep(club) - rep(opp),
            }
        } else {
            rep(club) - rep(opp)
        };
        // League games, continental group games and first legs are judged on
        // points; knockout ties on who goes through.
        let delta = if fixture.kind == FixtureKind::League || !fixture.knockout {
            let expected = (EXPECTED_BASE() + EXPECTED_PER_REP() * strength_gap + venue).clamp(0.3, 2.6);
            (pts - expected) * CONFIDENCE_PER_POINT()
        } else {
            let won = tie_winner == Some(side);
            let gap = strength_gap / KNOCKOUT_REP_GAP();
            if won {
                KNOCKOUT_SWING() + (-gap).max(0.0)
            } else {
                -(KNOCKOUT_SWING() + gap.max(0.0))
            }
        };
        if let Some(cs) = career.clubs.get_mut(&club) {
            cs.board_confidence = (cs.board_confidence + delta).clamp(0.0, 100.0);
        }
        if club == career.club_id && career.seat.at_club() {
            let opp_name = world.club(opp).map(|c| c.short_name.as_str()).unwrap_or("opponent");
            board::log_confidence(career, delta, format!("Match vs {opp_name} ({gf}–{ga})"));
        }
    }

    // News for the player's club.
    let user_side = if fixture.home == career.club_id {
        Some(0)
    } else if fixture.away == career.club_id {
        Some(1)
    } else {
        None
    };
    if let Some(side) = user_side {
        let sheet = if side == 0 { home } else { away };
        for line in outcome.players.iter().filter(|l| usize::from(l.team) == side) {
            if let Some(days) = line.injury_days {
                let name = sheet.starters.iter().chain(&sheet.bench).find(|p| p.id == line.id).map(|p| p.name.clone()).unwrap_or_default();
                extra::medical::sync(world, career);
                let what = extra::medical::describe(career, line.id).unwrap_or_else(|| "an injury".into());
                career.message("Medical team", &format!("{name} injured"), format!("{name} picked up {what} and will be out for about {} days.", days));
            }
            if line.red {
                let name = sheet.starters.iter().chain(&sheet.bench).find(|p| p.id == line.id).map(|p| p.name.clone()).unwrap_or_default();
                let ban = if line.yellow >= 2 { 1 } else { red_ban };
                let where_note = if continental {
                    world.competition(fixture.competition_id).map(|c| format!(" in the {}", c.name)).unwrap_or_else(|| " in European competition".into())
                } else {
                    String::new()
                };
                let span = if ban == 1 { "the next match".to_string() } else { format!("the next {ban} matches") };
                career.message("Assistant manager", &format!("{name} suspended"), format!("{name} was sent off and is suspended for {span}{where_note}."));
            }
        }
    }
    crate::talk::events::on_result(world, career, idx, outcome);
    news::on_result(world, career, idx, outcome);
    if let Some(side) = user_side {
        let our_sheet = if side == 0 { home } else { away };
        // SubReluctance touchline clash fallout: mood, trust, memory, and knock on door.
        for &pid in &outcome.sub_clashes {
            if our_sheet.starters.iter().any(|p| p.id == pid) {
                let pname = world.player(pid).map(|p| p.person.full_name()).unwrap_or_default();
                let who = crate::talk::Who::Player(pid);
                career.talk.shift_mood(pid, -4);
                crate::talk::relations::adjust(career, who, crate::talk::Who::User, -3, -2, 0);
                crate::talk::memory::remember(
                    career,
                    who,
                    crate::talk::memory::Kind::Row,
                    &[crate::talk::Who::User],
                    "hauled off early and clashed on the touchline",
                    -4,
                    7,
                );
                let reason = format!("{pname} is fuming about being substituted early and wants a word.");
                crate::talk::initiative::ask(
                    world,
                    career,
                    crate::talk::initiative::Ask::new(who, crate::talk::comms::Subject::Performance, &reason, format!("sub-clash-{pid}-{}", fixture.id)),
                );
            }
        }
        // Tactical refusals (from will.rs): log player memory and let the
        // assistant manager flag blatant low-trust defiance after full time.
        let mut noted_refusals = 0usize;
        for (pid, label) in &our_sheet.refused_orders {
            if noted_refusals >= 2 {
                break;
            }
            let Some(p) = world.player(*pid) else { continue };
            let who = crate::talk::Who::Player(*pid);
            crate::talk::memory::remember(
                career,
                who,
                crate::talk::memory::Kind::Row,
                &[crate::talk::Who::User],
                &format!("ignored the tactical instruction ({label})"),
                -2,
                5,
            );
            let trust = crate::talk::relations::get(world, career, who, crate::talk::Who::User).trust;
            if trust < 25 {
                let pname = p.person.full_name();
                career.message(
                    "Assistant manager",
                    &format!("{pname} ignored tactical orders"),
                    format!("{pname} brushed off your instruction ({label}) out there today — he clearly does not buy into it right now."),
                );
            }
            noted_refusals += 1;
        }
        // Repeated out-of-position play: remember the frustration if clearly unfamiliar.
        for (slot, mp) in our_sheet.slots.iter().zip(&our_sheet.starters) {
            if let Some(p) = world.player(mp.id) {
                if slot.position != p.position && p.familiarity_in(slot.position) < 50 {
                    let who = crate::talk::Who::Player(p.id);
                    career.talk.shift_mood(p.id, -2);
                    crate::talk::memory::remember(
                        career,
                        who,
                        crate::talk::memory::Kind::Criticism,
                        &[crate::talk::Who::User],
                        &format!("played out of position at {:?}", slot.position),
                        -2,
                        5,
                    );
                }
            }
        }
        extra::after_match(world, career, &fixture, outcome);
        extra::tactics_plus::after_match(world, career, &fixture, home, away, outcome);
        duties::matchday::after_match(world, career, &fixture, outcome);
    }
    pds::after_match(world, career, &fixture, home, away, outcome);
    supporters::after_match(world, career, &fixture, outcome);
    kickfeed::after_match(world, career, &fixture, outcome);
    kickfeed::settle_match_pledges(world, career, &fixture, outcome);
    news::viral_match_highlights(world, career, &fixture, outcome);
}

fn friendly_result(world: &mut World, career: &mut Career, fixture: &Fixture, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome, attendance: u32) {
    let mut hurt = Vec::new();
    for line in &outcome.players {
        let s = career.players.entry(line.id).or_default();
        s.condition = line.condition_after.clamp(0.2, 1.0);
        if let Some(days) = line.injury_days {
            // Friendlies are played at a lower tempo: knocks, not lay-offs.
            let days = (days / 2).max(1);
            s.injury_days = s.injury_days.max(days);
            hurt.push((line.id, days, line.team));
        }
    }
    for (sheet, gf, ga) in [(home, outcome.home_goals, outcome.away_goals), (away, outcome.away_goals, outcome.home_goals)] {
        if career.seat.at_club() && !career.sacked && career.training.club_id == Some(sheet.club_id) {
            training::after_match(career, sheet, gf > ga, outcome);
        } else {
            training::ai_after_match(career, sheet, outcome);
        }
        if sheet.club_id == career.club_id && career.seat.manager && !career.sacked {
            tactics_lab::record_match(world, career, fixture, sheet, outcome, usize::from(sheet.club_id != fixture.home));
        }
    }
    statlab::record(world, career, fixture, home, away, outcome);
    let price = career.clubs.get(&fixture.home).map(|c| c.ticket_price).unwrap_or_else(|| economy::normal_ticket(world, fixture.home)) / 2;
    credit(world, career, fixture.home, i64::from(attendance) * price, |l, v| l.gate += v);
    extra::medical::sync(world, career);
    for (id, days, team) in hurt {
        let club = if team == 0 { fixture.home } else { fixture.away };
        if club == career.club_id {
            let name = world.player(id).map(|p| p.person.full_name()).unwrap_or_default();
            let what = extra::medical::describe(career, id).unwrap_or_else(|| "an injury".into());
            career.message(
                "Medical team",
                &format!("{name} injured"),
                format!("{name} picked up {what} in the friendly and will be out for about {days} days."),
            );
        }
    }
    kickfeed::after_match(world, career, fixture, outcome);
    kickfeed::settle_match_pledges(world, career, fixture, outcome);
}

/// Adds one match to the competition's player statistics.
fn record_stats(career: &mut Career, fixture: &Fixture, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome) {
    let best = outcome.players.iter().filter(|l| l.minutes > 0).max_by(|a, b| a.rating.total_cmp(&b.rating)).map(|l| l.id);
    let conceded = [outcome.away_goals, outcome.home_goals];
    let table = career.season.stats.entry(fixture.competition_id).or_default();
    for line in &outcome.players {
        if line.minutes == 0 {
            continue;
        }
        let side = usize::from(line.team).min(1);
        let sheet = if side == 0 { home } else { away };
        let s = table.entry(line.id).or_default();
        s.club_id = sheet.club_id;
        s.apps += 1;
        s.starts += u16::from(sheet.starters.iter().any(|p| p.id == line.id));
        s.minutes += u32::from(line.minutes);
        s.goals += u16::from(line.goals);
        s.assists += u16::from(line.assists);
        s.rating_sum += line.rating;
        s.yellow += u16::from(line.yellow.min(1));
        s.red += u16::from(line.red);
        if conceded[side] == 0 && line.minutes >= 60 {
            s.clean_sheets += 1;
        }
        if Some(line.id) == best {
            s.best += 1;
        }
    }
}

pub(crate) fn credit(world: &mut World, career: &mut Career, club: Id, amount: i64, field: impl Fn(&mut Ledger, i64)) {
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance += amount;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        field(&mut cs.ledger, amount);
    }
}

/// Finishes the current day: plays the remaining fixtures, runs draws and
/// daily upkeep, and moves to tomorrow. Returns the year when a season ends.
fn end_day(world: &mut World, career: &mut Career, pack: &Pack) -> Option<i32> {
    let today = career.date;
    span("draws", || run_draws(world, career, pack));
    let todays: Vec<usize> =
        (0..career.season.fixtures.len()).filter(|&i| career.season.fixtures[i].date == today && career.season.fixtures[i].result.is_none()).collect();
    span("matches", || play_day(world, career, &todays));
    run_draws(world, career, pack);
    euro::settle(world, career);
    span("intl::daily", || intl::daily(world, career, pack));
    span("youth::daily", || youth::daily(world, career, pack));

    // Daily recovery. Only players with something to recover from wake up.
    let trained_club = (career.seat.at_club() && !career.sacked).then_some(career.training.club_id).flatten();
    let gyms: BTreeMap<Id, f32> = world.clubs.iter().map(|c| (c.id, facilities::gym_factor(world, career, c.id) as f32)).collect();
    let food = canteen::recovery_factors(world, career);
    for p in &world.players {
        if let Some(s) = career.players.get_mut(&p.id).filter(|s| s.condition < 1.0 || s.injury_days > 0) {
            let nf_raw = if p.attributes.natural_fitness > 0 { p.attributes.natural_fitness } else { p.attributes.stamina };
            let nf = f32::from(nf_raw) / 100.0;
            let mut rec = training::day::DAILY_RECOVERY_BASE() + training::day::DAILY_RECOVERY_NF() * nf;
            // Jaded players at AI clubs bounce back slower overnight, matching
            // the recovery cut applied during daily training at the user's club.
            if p.club_id != trained_club && s.jaded > 0.0 {
                let excess = training::jaded_excess_of(s.jaded);
                if excess > 0.0 {
                    rec *= 1.0 - excess * training::jaded::RECOVERY_CUT();
                }
            }
            rec *= p.club_id.and_then(|club| gyms.get(&club)).copied().unwrap_or(1.0);
            rec *= p.club_id.and_then(|club| food.get(&club)).copied().unwrap_or(1.0);
            s.condition = (s.condition + rec).min(1.0);
            if s.injury_days > 0 {
                s.injury_days -= 1;
                if s.injury_days == 0 {
                    s.condition = s.condition.min(0.85);
                }
            }
        }
    }
    span("market::daily", || market::daily(world, career));
    span("recruit::daily", || recruit::daily(world, career));
    span("scouting::daily", || scouting::daily(world, career));
    span("shortlist::daily", || shortlist::daily(world, career));
    span("training::daily", || training::daily(world, career));
    span("crate::talk::events::daily", || crate::talk::events::daily(world, career));
    span("commercial::daily", || commercial::daily(world, career, pack));
    span("news::daily", || news::daily(world, career));
    span("roles::daily", || roles::daily(world, career));
    span("duties::daily", || duties::daily(world, career));
    span("staffing::daily", || staffing::daily(world, career));
    span("academy::daily", || academy::daily(world, career, pack));
    span("facilities::daily", || facilities::daily(world, career));
    span("tv::daily", || tv::daily(world, career));
    span("agenda::end_of_day", || agenda::end_of_day(world, career));
    confront::settle_charges(world, career);
    span("board::daily", || board::daily(world, career));
    city::daily(world, career);
    span("phone::daily", || crate::talk::phone::daily(world, career));
    span("extra::daily", || extra::daily(world, career, pack));
    // These only read the world: one squad index for both (a squad
    // otherwise scans every player in the world).
    let w = &*world;
    crate::model::squad_index::with(w, || {
        span("pds::daily", || pds::daily(w, career));
        // The terraces' mood and public promises count whatever the
        // Kickfeed settings and the game speed.
        supporters::daily_fan_mood(w, career);
        kickfeed::daily_always(w, career);
        if !speed::quiet(career) {
            span("kickfeed::daily", || kickfeed::daily(w, career));
        }
    });
    if today.weekday() == 6 {
        wallet::settle_pay(career);
        span("training::weekly", || training::weekly(world, career));
        archive::weekly(career);
        span("tactics_lab::weekly", || tactics_lab::weekly(world, career));
        span("statlab::detail::weekly", || statlab::detail::weekly(world, career));
        span("talk::language_courses", || crate::talk::language_courses_weekly(world, career));
    }
    if today.weekday() == 0 {
        span("weekly_finances", || weekly_finances(world, career));
    }
    if today.day == 1 {
        span("monthly", || {
            // Other clubs fill staff jobs left empty (staff poached, retired
            // or moved on) during the season, not only when a game is loaded.
            let vacant_managers: Vec<Id> = career.extra.jobs.openings.iter().map(|o| o.club).collect();
            crate::worldgen::top_up_staff_with_vacancies(pack, world, world.meta.seed, Some(career.club_id), &vacant_managers);
            season_end::monthly_free_agents(world, career);
            repay_loans(world, career);
            extra::finance::owners_back_clubs(world, career);
            extra::finance::monthly(world, career);
            monthly_board(world, career);
            chronicle::fan_mood(world, career);
            chronicle::track_attributes(world, career);
            elo::monthly_snapshot(world, career);
        });
    }
    if career.season.league_end == today {
        season_review_message(world, career);
    }
    career.date = today.add_days(1);
    world.meta.current_date = Some(career.date);
    if career.date == career.season.rollover {
        let year = career.season.year;
        span("season_end", || {
            let settled = season_end::settle_prizes_and_bonuses(world, career);
            extra::season_end(world, career);
            archive::season_end(career);
            board::grade_season(world, career);
            season_end::rollover(world, career, pack, settled);
            // Next season's points deductions start to count only now that
            // this season's final tables are settled.
            extra::fairplay::start_new_season(career);
        });
        return Some(year);
    }
    None
}

fn weekly_finances(world: &mut World, career: &mut Career) {
    // Each club's wage bill on its own core (sums, so the order is no matter).
    let wages = market::all_weekly_wages(world);
    let user_club = (career.seat.at_club() && !career.sacked && career.commercial.ready).then_some(career.club_id);
    let user_week = user_club.map(|_| commercial::week(world, career));
    let world_tv: BTreeMap<Id, i64> = world.competitions.iter().map(|c| (c.id, economy::tv_weekly(world, c.id))).collect();
    let scales = economy::Scales::new(world);
    for club in &mut world.clubs {
        let (pw, sw) = wages.get(&club.id).copied().unwrap_or_default();
        let full_tv = world_tv.get(&club.competition_id).copied().unwrap_or(0);
        // Part of the central money is held back and paid as facility fees
        // for televised matches and merit payments at the season's end.
        let tv = extra::finance::weekly_tv(career, club.id, full_tv);
        if let (Some(u), Some(w)) = (user_club, &user_week) {
            if club.id == u {
                // The career's club: sponsors are paid deal by deal.
                club.finances.balance += tv + w.shop + w.sponsorship - pw - sw - w.wages;
                if let Some(cs) = career.clubs.get_mut(&club.id) {
                    cs.ledger.tv += tv;
                    cs.ledger.commercial += w.shop;
                    cs.ledger.sponsorship += w.sponsorship;
                    cs.ledger.player_wages += pw;
                    cs.ledger.staff_wages += sw + w.wages;
                }
                continue;
            }
        }
        if let Some((shop, sponsorship)) = commercial::ai_week(&scales, career, club) {
            club.finances.balance += tv + shop + sponsorship - pw - sw;
            if let Some(cs) = career.clubs.get_mut(&club.id) {
                cs.ledger.tv += tv;
                cs.ledger.commercial += shop;
                cs.ledger.sponsorship += sponsorship;
                cs.ledger.player_wages += pw;
                cs.ledger.staff_wages += sw;
            }
        } else {
            let commercial = commercial::weekly_with(&scales, club, club.tier);
            club.finances.balance += tv + commercial - pw - sw;
            if let Some(cs) = career.clubs.get_mut(&club.id) {
                cs.ledger.tv += tv;
                cs.ledger.commercial += commercial;
                cs.ledger.player_wages += pw;
                cs.ledger.staff_wages += sw;
            }
        }
    }
}

fn monthly_board(world: &mut World, career: &mut Career) {
    let month = career.date.month;
    // Judge league position against expectations from October to April.
    if !(10..=12).contains(&month) && !(1..=4).contains(&month) {
        return;
    }
    let mut positions: BTreeMap<Id, (u8, u16)> = BTreeMap::new();
    for comp in career.season.leagues.keys() {
        for (i, row) in career.table(*comp).iter().enumerate() {
            positions.insert(row.club_id, (i as u8 + 1, row.played));
        }
    }
    let mut sackings: Vec<Id> = Vec::new();
    let mut user_league_delta: Option<(f32, u8, u8)> = None;
    for (club, cs) in career.clubs.iter_mut() {
        let Some(&(pos, played)) = positions.get(club) else { continue };
        if played < 6 {
            continue;
        }
        // Within three places of the target counts as on course.
        let gap = f32::from(cs.expected_position) - f32::from(pos);
        let judged = if gap.abs() <= 3.0 { 1.0 } else { (gap - 3.0 * gap.signum()).clamp(-8.0, 8.0) };
        cs.board_confidence = (cs.board_confidence + judged).clamp(0.0, 100.0);
        if *club == career.club_id {
            user_league_delta = Some((judged, pos, cs.expected_position));
        }
        if cs.board_confidence < 12.0 {
            sackings.push(*club);
        }
    }
    if let Some((judged, pos, exp)) = user_league_delta {
        if career.seat.at_club() {
            board::log_confidence(career, judged, format!("Monthly table check ({} vs expected {})", ordinal(pos), ordinal(exp)));
        }
    }
    for club in sackings {
        if club == career.club_id && career.seat.at_club() {
            // The career's club: warnings, ultimatums and dismissal are the
            // board module's (see board::daily); owners decide themselves.
            continue;
        }
        // The job stays open for a fortnight when the player could apply.
        if extra::jobs::hold_vacancy(world, career, club) {
            continue;
        }
        replace_manager(world, career, club, None);
    }
    board::monthly(world, career);
    if career.seat.manager || career.seat.director {
        let c = career.clubs[&career.club_id].board_confidence;
        let mood = match c as u32 {
            0..=24 => "The board is very unhappy with results. Things must improve quickly.",
            25..=44 => "The board is concerned about recent results.",
            45..=69 => "The board is satisfied with progress.",
            _ => "The board is delighted with how the season is going.",
        };
        if month == 10 || month == 1 || month == 4 {
            career.message("Board", "Board confidence", format!("{mood} (confidence {}%)", c.round()));
        }
    }
}

/// Swaps a club's manager for an unattached one (`pick`) or the best available.
pub fn replace_manager(world: &mut World, career: &mut Career, club: Id, pick: Option<Id>) -> Option<Id> {
    let tier = world.club(club)?.tier;
    let old: Vec<Id> = world.club_staff(club).filter(|s| s.role == StaffRole::Manager).map(|s| s.id).collect();
    let candidate = match pick {
        Some(id) => world.staff.iter().find(|s| s.id == id && s.club_id.is_none() && s.role == StaffRole::Manager).map(|s| s.id),
        None => {
            let mut free: Vec<&crate::model::Staff> = world.staff.iter().filter(|s| s.club_id.is_none() && s.role == StaffRole::Manager).collect();
            let standing = |s: &&crate::model::Staff| u16::from(s.reputation) + u16::from(s.profile.badge.level()) * 2;
            free.sort_by(|a, b| standing(b).cmp(&standing(a)).then(a.id.cmp(&b.id)));
            let target = u16::from([80u8, 65, 55, 45, 35][crate::worldgen::tier_index(tier)]);
            free.iter().find(|s| standing(s) <= target + 10).or(free.first()).map(|s| s.id)
        }
    }?;
    let wage = world.staff.iter().filter(|s| old.contains(&s.id)).filter_map(|s| s.contract.as_ref().map(|c| c.wage_weekly)).next().unwrap_or(1_000);
    let old_name = world.staff.iter().find(|s| old.contains(&s.id)).map(|s| s.person.full_name());
    let new_name = world.staff.iter().find(|s| s.id == candidate).map(|s| s.person.full_name());
    let expires = recruit::staff_contract_end(career.date, 2);
    for s in world.staff.iter_mut() {
        if old.contains(&s.id) {
            s.club_id = None;
            s.contract = None;
        } else if s.id == candidate {
            s.club_id = Some(club);
            s.contract = Some(crate::model::Contract {
                wage_weekly: wage,
                expires,
                squad_number: None,
                release_clause: None,
                terms: Default::default(),
            });
        }
    }
    let tactic = sheets::ai_tactic(world, club);
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.board_confidence = 55.0;
        if !career.seat.manager || club != career.club_id {
            cs.tactic = tactic;
        }
    }
    news::manager_change(world, career, club, old_name, new_name);
    Some(candidate)
}

fn season_review_message(world: &World, career: &mut Career) {
    let Some(club) = world.club(career.club_id) else { return };
    let table = career.table(club.competition_id);
    let Some(pos) = table.iter().position(|r| r.club_id == club.id) else { return };
    let expected = career.clubs[&club.id].expected_position;
    let comp = world.competition(club.competition_id).map(|c| c.short_name.clone()).unwrap_or_default();
    let verdict = if (pos as u8 + 1) < expected {
        "above what the board expected"
    } else if (pos as u8 + 1) == expected {
        "exactly what the board expected"
    } else {
        "below what the board expected"
    };
    career.message("Board", "League season over", format!("{} finished {} in {comp}, {verdict} ({}).", club.name, ordinal(pos as u8 + 1), ordinal(expected)));
}

/// Makes cup draws and play-off fixtures that are due.
fn run_draws(world: &World, career: &mut Career, pack: &Pack) {
    let today = career.date;
    // Cups.
    for ci in 0..career.season.cups.len() {
        loop {
            let cup = &career.season.cups[ci];
            if cup.winner.is_some() {
                break;
            }
            let Some(ri) = cup.rounds.iter().position(|r| !r.drawn) else {
                // Every round drawn: settle the last one when it is complete.
                settle_cup_round(career, ci);
                break;
            };
            if ri > 0 && !settle_cup_round(career, ci) {
                break;
            }
            let cup = &career.season.cups[ci];
            if cup.winner.is_some() || today.days_until(cup.rounds[ri].date) > 35 {
                break;
            }
            draw_cup_round(world, career, ci, ri, pack);
        }
    }
    // Play-offs.
    if today >= career.season.league_end {
        for comp in world.competitions.iter().filter(|c| c.kind == CompetitionKind::League) {
            let Some((lo, hi)) = comp.playoff_places else { continue };
            let league_done =
                career.season.fixtures.iter().filter(|f| f.competition_id == comp.id && f.kind == FixtureKind::League).all(|f| f.result.is_some());
            if !league_done {
                continue;
            }
            if !career.season.playoffs.iter().any(|p| p.competition_id == comp.id) {
                let table = career.table(comp.id);
                let target_tier = comp.tier.unwrap_or(5).saturating_sub(1);
                let eligible = |club_id: Id| -> bool {
                    if !world.is_reserve_club(club_id) {
                        return true;
                    }
                    if target_tier <= 1 {
                        return false;
                    }
                    world.parent_club(club_id).and_then(|pid| world.club(pid)).is_none_or(|p| p.tier < target_tier)
                };
                let skip = usize::from(lo).saturating_sub(1);
                let need = usize::from(hi - lo + 1);
                let clubs: Vec<Id> = table.iter().map(|r| r.club_id).filter(|&id| eligible(id)).skip(skip).take(need).collect();
                if clubs.len() < 4 {
                    continue;
                }
                let dates = SeasonDates::new(career.season.year);
                let state = PlayoffState {
                    competition_id: comp.id,
                    clubs: clubs.clone(),
                    semi_date: dates.playoff_semi(),
                    final_date: dates.playoff_final(),
                    winner: None,
                };
                for (h, a) in [(clubs[0], clubs[3]), (clubs[1], clubs[2])] {
                    push_fixture(career, comp.id, FixtureKind::Playoff, 1, "Play-off semi-final", state.semi_date, h, a, false);
                }
                career.season.playoffs.push(state);
                notify_draw(world, career, comp.id, "Play-off semi-final");
            }
            let pi = career.season.playoffs.iter().position(|p| p.competition_id == comp.id).unwrap();
            let semis: Vec<&Fixture> =
                career.season.fixtures.iter().filter(|f| f.competition_id == comp.id && f.kind == FixtureKind::Playoff && f.round == 1).collect();
            let has_final = career.season.fixtures.iter().any(|f| f.competition_id == comp.id && f.kind == FixtureKind::Playoff && f.round == 2);
            if !has_final && semis.len() == 2 && semis.iter().all(|f| f.result.is_some()) {
                let winners: Vec<Id> = semis.iter().map(|f| if f.result.as_ref().unwrap().winner() == Some(1) { f.away } else { f.home }).collect();
                let date = career.season.playoffs[pi].final_date;
                push_fixture(career, comp.id, FixtureKind::Playoff, 2, "Play-off final", date, winners[0], winners[1], true);
                notify_draw(world, career, comp.id, "Play-off final");
            }
            if let Some(f) = career.season.fixtures.iter().find(|f| f.competition_id == comp.id && f.kind == FixtureKind::Playoff && f.round == 2) {
                if let Some(r) = &f.result {
                    let w = if r.winner() == Some(1) { f.away } else { f.home };
                    career.season.playoffs[pi].winner = Some(w);
                }
            }
        }
    }
    // The Season Shield winner is read from its single fixture when needed.
    continental::run(world, career);
    euro::run(world, career);
}

#[allow(clippy::too_many_arguments)]
fn push_fixture(career: &mut Career, comp: Id, kind: FixtureKind, round: u16, name: &str, date: Date, home: Id, away: Id, neutral: bool) {
    career.season.fixtures.push(Fixture {
        id: career.next_fixture_id,
        competition_id: comp,
        kind,
        round,
        round_name: name.into(),
        date,
        home,
        away,
        neutral,
        knockout: true,
        result: None,
        leg: 0,
        venue: None,
        kickoff: 0,
        televised: false,
    });
    career.next_fixture_id += 1;
}

fn notify_draw(world: &World, career: &mut Career, comp: Id, round_name: &str) {
    let user = career.club_id;
    let Some(f) = career
        .season
        .fixtures
        .iter()
        .rev()
        .find(|f| f.competition_id == comp && f.round_name == round_name && f.result.is_none() && (f.home == user || f.away == user))
    else {
        return;
    };
    let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    let comp_name = world.competition(comp).map(|c| c.name.clone()).unwrap_or_default();
    let venue = if f.neutral { format!("at the {}", neutral_venue(world, f)) } else { format!("at {}", name(f.home)) };
    let body = format!("{comp_name} {}: {} v {}, {venue} on {}.", f.round_name.to_lowercase(), name(f.home), name(f.away), f.date);
    let clubs = vec![f.home, f.away];
    let headline = format!("{comp_name} draw: {} v {}", name(f.home), name(f.away));
    career.message("Competitions", &format!("{comp_name} draw"), body.clone());
    news::draw(career, headline, body, clubs);
}

/// Adds winners of a finished round to the cup; true when the latest drawn
/// round is complete (or nothing has been drawn).
fn settle_cup_round(career: &mut Career, ci: usize) -> bool {
    let cup = &career.season.cups[ci];
    let Some(last) = cup.rounds.iter().rposition(|r| r.drawn) else { return true };
    let round_no = last as u16 + 1;
    let comp = cup.competition_id;
    let fixtures: Vec<&Fixture> = career.season.fixtures.iter().filter(|f| f.competition_id == comp && f.round == round_no).collect();
    if fixtures.iter().any(|f| f.result.is_none()) {
        return false;
    }
    // A completed round's winners are folded into `alive` once: mark by
    // storing them only when they are not there yet.
    let winners: Vec<Id> = fixtures.iter().map(|f| if f.result.as_ref().unwrap().winner() == Some(1) { f.away } else { f.home }).collect();
    let losers: Vec<Id> = fixtures.iter().map(|f| if f.result.as_ref().unwrap().winner() == Some(1) { f.home } else { f.away }).collect();
    let cup = &mut career.season.cups[ci];
    cup.alive.retain(|c| !losers.contains(c));
    for w in winners {
        if !cup.alive.contains(&w) {
            cup.alive.push(w);
        }
    }
    // One club left with nobody still to come in: that tie was the final,
    // also when the cup had more rounds pencilled in than it needed.
    let over = last + 1 == cup.rounds.len() || (cup.alive.len() == 1 && cup.rounds[last + 1..].iter().all(|r| r.entrants.is_empty()));
    if over && cup.winner.is_none() {
        if let Some(f) = fixtures.first() {
            let w = if f.result.as_ref().unwrap().winner() == Some(1) { f.away } else { f.home };
            cup.winner = Some(w);
            cup.runner_up = Some(if w == f.home { f.away } else { f.home });
        }
    }
    true
}

fn draw_cup_round(world: &World, career: &mut Career, ci: usize, ri: usize, pack: &Pack) {
    let mut rng = career.rng(&format!("draw-{ci}-{ri}"));
    let comp = career.season.cups[ci].competition_id;
    let round: CupRound = career.season.cups[ci].rounds[ri].clone();
    let mut field: Vec<Id> = career.season.cups[ci].alive.clone();
    for e in &round.entrants {
        if !field.contains(e) && world.club(*e).is_some() {
            field.push(*e);
        }
    }
    // B teams do not play in their nation's cup (as in Spain, Germany,
    // Portugal and the Netherlands).
    let second_team = |id: Id| world.is_reserve_club(id);
    if field.iter().filter(|c| !second_team(**c)).count() >= 2 {
        field.retain(|c| !second_team(*c));
    }
    // The final pairing for a cup that ran out of rounds with more clubs left
    // still plays one round; any extra clubs get byes.
    let is_last = ri + 1 == career.season.cups[ci].rounds.len();
    let mut byes: Vec<Id> = Vec::new();
    let mut playing: Vec<Id> = field.clone();
    if round.trim && field.len() > 2 {
        let p = 1usize << (usize::BITS - 1 - field.len().leading_zeros());
        if p < field.len() {
            let ties = field.len() - p;
            // Weakest clubs (lowest tier, lowest reputation) play; others wait.
            let mut sorted = field.clone();
            // Clubs in Europe wait before anyone else.
            let abroad: std::collections::BTreeSet<Id> = career.season.euro.iter().flat_map(|e| e.entrants.iter().copied()).collect();
            sorted.sort_by_key(|&id| world.club(id).map(|c| (!abroad.contains(&id), c.tier, 100 - c.reputation)).unwrap_or((true, 9, 0)));
            byes = sorted[..field.len() - 2 * ties].to_vec();
            playing = sorted[field.len() - 2 * ties..].to_vec();
        }
    } else if is_last && field.len() > 2 {
        playing = field.clone();
    }
    rng.shuffle(&mut playing);
    if playing.len() % 2 == 1 {
        byes.push(playing.pop().unwrap());
    }
    let pairs: Vec<(Id, Id)> = if round.regional {
        let mut north: Vec<Id> = Vec::new();
        let mut south: Vec<Id> = Vec::new();
        let pack_half = |id: Id| world.club(id).map(|c| pack.region_half(&c.region).to_string()).unwrap_or_default();
        for id in &playing {
            if pack_half(*id) == "north" {
                north.push(*id);
            } else {
                south.push(*id);
            }
        }
        // Balance odd sections by moving one club across.
        if north.len() % 2 == 1 {
            south.push(north.pop().unwrap());
        }
        north.chunks(2).chain(south.chunks(2)).filter(|c| c.len() == 2).map(|c| (c[0], c[1])).collect()
    } else {
        playing.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0], c[1])).collect()
    };
    let name = calendar::round_name(pairs.len() * 2 + byes.len(), ri);
    let neutral = is_last;
    for (h, a) in pairs {
        push_fixture(career, comp, FixtureKind::Cup, ri as u16 + 1, &name, round.date, h, a, neutral);
    }
    let cup = &mut career.season.cups[ci];
    cup.rounds[ri].drawn = true;
    cup.alive = byes;
    notify_draw(world, career, comp, &name);
}

/// Sets a club's ticket price (owner action).
pub fn set_ticket_price(career: &mut Career, price: i64) -> Result<(), String> {
    if !career.seat.owner {
        return Err("only the owner sets ticket prices".into());
    }
    if !(1..=200).contains(&price) {
        return Err("ticket price must be between £1 and £200".into());
    }
    if let Some(cs) = career.clubs.get_mut(&career.club_id) {
        cs.ticket_price = price;
    }
    Ok(())
}

/// Moves money from the owner's own wealth into the club (owner action).
pub fn invest(world: &mut World, career: &mut Career, amount: i64) -> Result<(), String> {
    if !career.seat.owner {
        return Err("only the owner can invest".into());
    }
    if amount <= 0 {
        return Err("amount must be positive".into());
    }
    let owner_id = world.club(career.club_id).ok_or("no club")?.owner_id;
    let owner = world.owners.iter_mut().find(|o| o.id == owner_id).ok_or("no owner")?;
    if owner.wealth < amount {
        return Err("not enough personal wealth".into());
    }
    owner.wealth -= amount;
    let club = career.club_id;
    credit(world, career, club, amount, |l, v| l.owner_funding += v);
    Ok(())
}

/// Sets the weekly wage budget (owner action).
pub fn set_wage_budget(world: &mut World, career: &Career, weekly: i64) -> Result<(), String> {
    if !career.seat.owner || career.sacked {
        return Err("only the owner sets budgets".into());
    }
    if weekly < 0 {
        return Err("budget cannot be negative".into());
    }
    let club_id = career.club_id;
    let (current_budget, balance, est_weekly) = world
        .club(club_id)
        .map(|c| {
            let est = economy::tv_weekly(world, c.competition_id) + commercial::weekly_for_club(world, c);
            (c.finances.wage_budget_weekly, c.finances.balance, est)
        })
        .ok_or("no club")?;
    let (pw, sw) = market::weekly_wages(world, club_id);
    let current_wages = pw + sw;
    let reserved = market::reserved_wages(career, club_id);
    if reserved > 0 && weekly < current_wages + reserved {
        return Err(format!(
            "Wage budget cannot drop below {} a week while agreed signings are pending.",
            market::money(current_wages + reserved)
        ));
    }
    if weekly > current_budget {
        if let Some(b) = career.extra.clubhouse.takeover.as_ref() {
            return Err(format!(
                "Wage budget is frozen while takeover talks with {} continue (expected by {}).",
                b.name, b.completes
            ));
        }
        if balance < 0 {
            return Err("The club is overdrawn. Clear the overdraft or invest personal wealth before raising the wage budget.".into());
        }
        let ceiling = (balance / 26).max(est_weekly).max(current_wages * 2).max(current_budget);
        if weekly > ceiling {
            return Err(format!(
                "Wage budget cannot exceed {} a week on current club finances. Invest from personal wealth to raise it further.",
                market::money(ceiling)
            ));
        }
    }
    let club = world.clubs.iter_mut().find(|c| c.id == club_id).ok_or("no club")?;
    club.finances.wage_budget_weekly = weekly;
    Ok(())
}

/// Replaces the AI manager (owner-only seat).
pub fn hire_manager(world: &mut World, career: &mut Career, staff_id: Id) -> Result<(), String> {
    if !(career.seat.owner || career.seat.director) || career.seat.manager {
        return Err("only an owner or director without the manager's job hires managers".into());
    }
    let club = career.club_id;
    let name = world.staff.iter().find(|s| s.id == staff_id).map(|s| s.person.full_name()).ok_or("unknown manager")?;
    replace_manager(world, career, club, Some(staff_id)).ok_or("that manager is not available")?;
    career.message("Club secretary", "New manager", format!("{name} has been appointed manager."));
    board::on_manager_appointed(career);
    Ok(())
}

/// Keeps the current tactic under a name, replacing one of the same name.
pub fn save_tactic(career: &mut Career, name: &str) -> Result<(), String> {
    if !career.seat.manager {
        return Err("only the manager sets tactics".into());
    }
    let name = name.trim();
    if name.is_empty() || name.len() > 40 {
        return Err("give the tactic a name of up to 40 characters".into());
    }
    let cs = career.clubs.get_mut(&career.club_id).ok_or("no club")?;
    let mut tactic = cs.tactic.clone();
    // A saved tactic is a plan, not a team: the line-up stays with the club.
    tactic.lineup.clear();
    tactic.bench.clear();
    tactic.auto_select = true;
    let full = cs.saved_tactics.len() >= crate::tactics::MAX_SAVED();
    match cs.saved_tactics.iter_mut().find(|t| t.name == name) {
        Some(t) => t.tactic = tactic,
        None if full => {
            return Err(format!("only {} tactics can be kept; delete one first", crate::tactics::MAX_SAVED()));
        }
        None => cs.saved_tactics.push(crate::tactics::SavedTactic { name: name.to_string(), tactic }),
    }
    Ok(())
}

/// Switches to a saved tactic, keeping the chosen line-up where the shape
/// has not changed.
pub fn load_tactic(career: &mut Career, name: &str) -> Result<(), String> {
    if !career.seat.manager {
        return Err("only the manager sets tactics".into());
    }
    let cs = career.clubs.get_mut(&career.club_id).ok_or("no club")?;
    let saved = cs.saved_tactics.iter().find(|t| t.name == name).ok_or("no tactic of that name")?.tactic.clone();
    let mut next = saved;
    if next.slots() == cs.tactic.slots() {
        next.lineup = cs.tactic.lineup.clone();
        next.bench = cs.tactic.bench.clone();
        next.auto_select = cs.tactic.auto_select;
    } else {
        next.bench = cs.tactic.bench.clone();
    }
    cs.tactic = next.validated()?;
    Ok(())
}

pub fn delete_tactic(career: &mut Career, name: &str) -> Result<(), String> {
    if !career.seat.manager {
        return Err("only the manager sets tactics".into());
    }
    let cs = career.clubs.get_mut(&career.club_id).ok_or("no club")?;
    cs.saved_tactics.retain(|t| t.name != name);
    Ok(())
}

/// Sets the player's tactic (manager seat).
pub fn set_tactic(career: &mut Career, tactic: Tactic) -> Result<(), String> {
    set_tactic_for(career, None, tactic)
}

/// Sets the tactic for First Team (`None` / `"senior"`), U21 / Reserves (`"reserve"`), or U18 Squad (`"youth"`).
pub fn set_tactic_for(career: &mut Career, team: Option<&str>, tactic: Tactic) -> Result<(), String> {
    if !career.seat.manager {
        return Err("only the manager sets tactics".into());
    }
    let tactic = tactic.validated()?;
    match team {
        Some("reserve") => {
            career.extra.develop.u21_config.formation = tactic.formation.clone();
            career.extra.develop.u21_config.mirror_tactic = false;
            career.extra.develop.u21_config.delegated = false;
            career.extra.develop.u21_tactic = Some(tactic);
        }
        Some("youth") => {
            career.extra.develop.u18_config.formation = tactic.formation.clone();
            career.extra.develop.u18_config.mirror_tactic = false;
            career.extra.develop.u18_config.delegated = false;
            career.extra.develop.mirror_tactic = false;
            career.extra.develop.u18_tactic = Some(tactic);
        }
        _ => {
            let club = career.club_id;
            career.clubs.get_mut(&club).ok_or("no club")?.tactic = tactic;
        }
    }
    Ok(())
}

/// Loads a saved tactic into the specified team (`None` / `"senior"`, `"reserve"`, or `"youth"`).
pub fn load_tactic_for(career: &mut Career, team: Option<&str>, name: &str) -> Result<(), String> {
    if !career.seat.manager {
        return Err("only the manager sets tactics".into());
    }
    let cs = career.clubs.get(&career.club_id).ok_or("no club")?;
    let saved = cs.saved_tactics.iter().find(|t| t.name == name).ok_or("no tactic of that name")?.tactic.clone();
    match team {
        Some("reserve") | Some("youth") => set_tactic_for(career, team, saved),
        _ => load_tactic(career, name),
    }
}

/// Saves the specified team's active tactic under `name` in the club's saved tactics list.
pub fn save_tactic_for(career: &mut Career, team: Option<&str>, name: &str) -> Result<(), String> {
    if !career.seat.manager {
        return Err("only the manager sets tactics".into());
    }
    let name = name.trim();
    if name.is_empty() || name.len() > 24 {
        return Err("give the tactic a short name".into());
    }
    let mut tactic = match team {
        Some("reserve") => career
            .extra
            .develop
            .u21_tactic
            .clone()
            .unwrap_or_else(|| career.clubs[&career.club_id].tactic.clone()),
        Some("youth") => career
            .extra
            .develop
            .u18_tactic
            .clone()
            .unwrap_or_else(|| career.clubs[&career.club_id].tactic.clone()),
        _ => return save_tactic(career, name),
    };
    tactic.lineup.clear();
    tactic.bench.clear();
    tactic.auto_select = true;
    let cs = career.clubs.get_mut(&career.club_id).ok_or("no club")?;
    let full = cs.saved_tactics.len() >= crate::tactics::MAX_SAVED();
    match cs.saved_tactics.iter_mut().find(|t| t.name == name) {
        Some(t) => t.tactic = tactic,
        None if full => {
            return Err(format!("only {} tactics can be kept; delete one first", crate::tactics::MAX_SAVED()));
        }
        None => cs.saved_tactics.push(crate::tactics::SavedTactic { name: name.to_string(), tactic }),
    }
    Ok(())
}

impl Default for TeamSheet {
    fn default() -> Self {
        TeamSheet {
            club_id: 0,
            name: String::new(),
            short_name: String::new(),
            kit_primary: String::new(),
            kit_secondary: String::new(),
            kit: Default::default(),
            formation: "4-4-2".into(),
            instructions: crate::tactics::Instructions::balanced(),
            slots: Vec::new(),
            starters: Vec::new(),
            bench: Vec::new(),
            plans: Vec::new(),
            position_plans: Vec::new(),
            personalized: Vec::new(),
            takers: Default::default(),
            oop_slots: Vec::new(),
            set_pieces: Default::default(),
            opposition: Vec::new(),
            match_plan: Default::default(),
            drill: Default::default(),
            pds: Default::default(),
            ai: Default::default(),
            refused_orders: Vec::new(),
            manager_name: None,
            captain_id: None,
            changes_in: Vec::new(),
            changes_out: Vec::new(),
        }
    }
}

/// Marks inbox messages read (all of them when `id` is None).
pub fn mark_read(career: &mut Career, id: Option<u32>) {
    for m in career.inbox.iter_mut() {
        if id.is_none() || Some(m.id) == id {
            m.read = true;
        }
    }
}
