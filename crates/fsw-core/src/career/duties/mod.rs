//! Staff responsibilities: who at the club does which job, and how much they
//! tell the player before they act.
//!
//! Every duty belongs to one seat (owner, director of football or manager).
//! The player sets the duties of the seats they hold; the rest are run by
//! whoever holds that seat in the world and shown read-only. A duty handed
//! to staff runs in one of three modes: ask first (the staff member makes a
//! proposal the player approves or declines), act and report, or act
//! quietly. Guardrails limit what staff may agree on the player's behalf,
//! and every delegated action goes in the activity log.
//!
//! Better staff do a duty better (a sharper negotiator agrees cheaper
//! contracts), and someone who holds too many duties at once does each of
//! them worse.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Id, Player, SquadRole, Staff, StaffRole, World};

use super::commercial::{self, CommercialAction, CommercialRole};
use super::market::{self, Answer, Role, Stage};
use super::recruit::{self, Brief, Focus, Target};
use super::Career;

pub mod care;
pub mod club;
pub mod matchday;
pub mod profile;
pub mod promises;
pub mod squad;

pub use profile::{Limits, Mistake, Opt, Risk, Trust};

crate::knobs! {
    KNOBS in "duties", group "club", section "Staff duties";
    /// Duties a member of staff can hold before each one suffers.
    pub COMFORTABLE_LOAD: usize = 3;
    /// Competence lost for each duty past the comfortable load.
    OVERLOAD_PENALTY: u8 = 8;
    /// Days a proposal waits before it lapses.
    PROPOSAL_DAYS: i64 = 7;
    /// Days a suggestion stays on the list.
    SUGGESTION_DAYS: i64 = 4;
}
const LOG_KEPT: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Duty {
    TeamSelection,
    Training,
    Scouting,
    IncomingBids,
    Renewals,
    Sponsorship,
    TicketPrices,
    SetPieces,
    OppositionReports,
    Workload,
    InjuryTreatment,
    YouthPromotion,
    LoanListing,
    StaffHiring,
    Rotation,
    Goalkeeper,
    MatchSubs,
    Shouts,
    TeamTalks,
    PressConferences,
    MatchReview,
    IndividualTraining,
    Mentoring,
    ReturnFromInjury,
    Welfare,
    Discipline,
    Captain,
    TeamBonding,
    Promises,
    TransferBids,
    SquadPlan,
    SellSurplus,
    Registration,
    Friendlies,
    FacilityUpkeep,
    Community,
    Media,
    BoardReports,
}

impl Duty {
    pub const ALL: [Duty; 38] = [
        Duty::TeamSelection,
        Duty::Rotation,
        Duty::Goalkeeper,
        Duty::SetPieces,
        Duty::OppositionReports,
        Duty::MatchSubs,
        Duty::Shouts,
        Duty::TeamTalks,
        Duty::PressConferences,
        Duty::MatchReview,
        Duty::Training,
        Duty::IndividualTraining,
        Duty::Mentoring,
        Duty::Workload,
        Duty::InjuryTreatment,
        Duty::ReturnFromInjury,
        Duty::Welfare,
        Duty::Discipline,
        Duty::Captain,
        Duty::TeamBonding,
        Duty::Promises,
        Duty::YouthPromotion,
        Duty::LoanListing,
        Duty::Scouting,
        Duty::TransferBids,
        Duty::SquadPlan,
        Duty::StaffHiring,
        Duty::IncomingBids,
        Duty::Renewals,
        Duty::SellSurplus,
        Duty::Registration,
        Duty::Sponsorship,
        Duty::TicketPrices,
        Duty::Friendlies,
        Duty::FacilityUpkeep,
        Duty::Community,
        Duty::Media,
        Duty::BoardReports,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Duty::TeamSelection => "Pick the matchday squad",
            Duty::Training => "Plan first-team training and schedule",
            Duty::Scouting => "Set scouting assignments",
            Duty::IncomingBids => "Answer bids for our players",
            Duty::Renewals => "Renew players' contracts",
            Duty::Sponsorship => "Sign sponsors and commercial staff",
            Duty::TicketPrices => "Set ticket prices",
            Duty::SetPieces => "Pick the set-piece takers",
            Duty::OppositionReports => "Brief you on the next opponent",
            Duty::Workload => "Rest players who are overloaded",
            Duty::InjuryTreatment => "Decide how injuries are treated",
            Duty::YouthPromotion => "Promote academy players",
            Duty::LoanListing => "Find loans for young players",
            Duty::StaffHiring => "Fill empty backroom jobs",
            Duty::Rotation => "Rotate tired players out of the side",
            Duty::Goalkeeper => "Pick the goalkeeper",
            Duty::MatchSubs => "Make substitutions during matches",
            Duty::Shouts => "Shout from the touchline",
            Duty::TeamTalks => "Give the team talks",
            Duty::PressConferences => "Face the press after matches",
            Duty::MatchReview => "Review each match and suggest a change",
            Duty::IndividualTraining => "Set individual training",
            Duty::Mentoring => "Pair young players with mentors",
            Duty::ReturnFromInjury => "Manage returns from injury",
            Duty::Welfare => "Look after players' welfare",
            Duty::Discipline => "Deal with discipline",
            Duty::Captain => "Work with the captain",
            Duty::TeamBonding => "Organise team bonding",
            Duty::Promises => "Keep track of promises",
            Duty::TransferBids => "Bid for players on the shortlist",
            Duty::SquadPlan => "Keep a three-year squad plan",
            Duty::SellSurplus => "Sell players we do not need",
            Duty::Registration => "Handle registration and work permits",
            Duty::Friendlies => "Arrange friendlies and pre-season",
            Duty::FacilityUpkeep => "Keep the facilities in repair",
            Duty::Community => "Run community and charity work",
            Duty::Media => "Run the club's media",
            Duty::BoardReports => "Monthly board report",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Duty::TeamSelection => "Chooses the starting eleven and bench for each match from fitness and form, using your formation and roles.",
            Duty::Training => "Plans the weekly first-team training schedule, session intensity, and matchday microcycle and recovery rules around fixtures: fitness in preseason, recovery in busy weeks, shape work after a change of formation.",
            Duty::Scouting => "Gives every idle scout an assignment aimed at the squad's weakest position (within the transfer budget and scouting philosophy) and shortlists top finds at the weekly meeting.",
            Duty::IncomingBids => {
                "Accepts, rejects or counters bids from other clubs by your guardrails. Key players can be kept off the table."
            }
            Duty::Renewals => {
                "Offers new contracts to first-team players in their last six months, within your wage and length limits. A better negotiator agrees cheaper deals."
            }
            Duty::Sponsorship => "Signs the best sponsorship offer once it has been on the table a few days, and fills empty commercial jobs.",
            Duty::TicketPrices => "Moves ticket prices each month by how full the ground was: up when it sells out, down when it is half empty.",
            Duty::SetPieces => {
                "Names the corner, free-kick and penalty takers from the regulars each week, by their set-piece ratings. A set-piece coach does it best."
            }
            Duty::OppositionReports => {
                "Two days before each match, sends a report on the opponent: their form, their shape and the player to stop. A better analyst sees more."
            }
            Duty::Workload => {
                "Puts players whose workload has spiked or who are worn out on light or rest training, and back to normal once they recover."
            }
            Duty::InjuryTreatment => {
                "Sends players with longer injuries (two weeks or more for a good physio) to an outside specialist when the club can afford it, so they are back sooner."
            }
            Duty::YouthPromotion => {
                "Each month, picks out academy players aged 17 or more who are ready for senior football and moves them up to the senior squad."
            }
            Duty::LoanListing => {
                "Each month, makes young players (21 and under) who are not getting games available for loan, so they play somewhere."
            }
            Duty::StaffHiring => {
                "Fills backroom jobs the club should have but has left empty, from the staff who are free and willing, within the wage budget."
            }
            Duty::Rotation => {
                "The day before each match, rests starters who are worn out, burnt out or carrying a knock, and rotates regulars for early cup rounds and games with nothing riding on them."
            }
            Duty::Goalkeeper => "The day before each match, picks the goalkeeper in the best form and condition. A goalkeeping coach does it best.",
            Duty::MatchSubs => {
                "During your matches the bench makes the substitutions within your limits: tired players off, injured players replaced at once. You can still make changes yourself."
            }
            Duty::Shouts => "During your matches the bench shouts from the touchline by the score and the run of play: demand more when behind, focus when protecting a lead.",
            Duty::TeamTalks => "Gives the team talks you do not give yourself: before the match, at half time and after the final whistle.",
            Duty::PressConferences => "Takes the press conference after each match in your place, and keeps it calm.",
            Duty::MatchReview => {
                "The day after each match, sends a short review of what went right and wrong, with one change to the tactics. On \"Do it\" the change is made."
            }
            Duty::IndividualTraining => "Each month, gives every first-team player without one an individual focus on the weakest part of his game for his position.",
            Duty::Mentoring => "Pairs young players with experienced, professional team-mates whose personality rubs off on them.",
            Duty::ReturnFromInjury => {
                "Decides how players come back from injury by your risk level: eased back with light training, back as normal, or rushed back for big games."
            }
            Duty::Welfare => {
                "Looks after homesick players, family worries and the morning after nights out, so those weigh less on them, and helps new signings and their families settle."
            }
            Duty::Discipline => "Deals with discipline cases (late for training, a bust-up, a red card, speaking out) by your code: warnings, fines or more.",
            Duty::Captain => {
                "Meets the captain each week to hear how the dressing room feels, and has him calm small grievances before they grow. A good captain makes it work."
            }
            Duty::TeamBonding => "Organises team bonding (a meal, a day out, a trip) when the dressing room starts to split, within the spending limit.",
            Duty::Promises => {
                "Keeps a list of every promise you have made, reminds you a week before each falls due, and can pick promised players so playing-time promises are kept."
            }
            Duty::TransferBids => "In the transfer windows, bids for players on your shortlist who have a place in the squad, up to the spending limit. Haggles with their clubs, agrees their contracts, and walks away when the price is too high.",
            Duty::SquadPlan => {
                "Keeps a depth chart for this season and the next two: who is ageing, whose contract ends, and where the squad will be short. Warns you of gaps each month."
            }
            Duty::SellSurplus => "In the transfer windows, lists players who are not needed for sale. Bids still come to whoever answers them.",
            Duty::Registration => "Keeps the squad registered within the limits (squad size, homegrown and foreign places) and warns you about work permits.",
            Duty::Friendlies => "Arranges friendlies each summer and a pre-season training camp within the spending limit.",
            Duty::FacilityUpkeep => "Each week, repairs the facility in the worst condition when the cost is within the limit.",
            Duty::Community => "Runs community and charity events each month: the fans warm to the club, and the players get some good press.",
            Duty::Media => "Runs the club's Kickfeed account and warns you when rumours about our players are going round.",
            Duty::BoardReports => "On the first of each month, sends you a report: money, results against the targets, and what the board is thinking.",
        }
    }

    pub fn area(self) -> Area {
        match self {
            Duty::TeamSelection | Duty::SetPieces | Duty::OppositionReports => Area::Matches,
            Duty::Training => Area::Training,
            Duty::Workload | Duty::InjuryTreatment => Area::Medical,
            Duty::YouthPromotion | Duty::LoanListing => Area::Development,
            Duty::Scouting | Duty::StaffHiring => Area::Recruitment,
            Duty::IncomingBids | Duty::Renewals => Area::Contracts,
            Duty::Sponsorship | Duty::TicketPrices => Area::Business,
            Duty::Rotation | Duty::Goalkeeper | Duty::MatchSubs | Duty::Shouts | Duty::TeamTalks | Duty::PressConferences | Duty::MatchReview => Area::Matches,
            Duty::IndividualTraining | Duty::Mentoring => Area::Training,
            Duty::ReturnFromInjury => Area::Medical,
            Duty::Welfare | Duty::Discipline | Duty::Captain | Duty::TeamBonding | Duty::Promises => Area::Care,
            Duty::TransferBids | Duty::SquadPlan => Area::Recruitment,
            Duty::SellSurplus | Duty::Registration => Area::Contracts,
            Duty::Friendlies | Duty::FacilityUpkeep | Duty::Community | Duty::Media | Duty::BoardReports => Area::Business,
        }
    }

    /// The seat that decides who does this duty.
    pub fn seat(self) -> SeatKind {
        match self {
            Duty::LoanListing => SeatKind::Director,
            Duty::Friendlies | Duty::Media => SeatKind::Manager,
            _ => match self.area() {
                Area::Matches | Area::Training | Area::Medical | Area::Development | Area::Care => SeatKind::Manager,
                Area::Recruitment | Area::Contracts => SeatKind::Director,
                Area::Business => SeatKind::Owner,
            },
        }
    }

    /// Whether the duty has actions that can wait for the player's approval
    /// and be reported. The rest only change a setting or send a report.
    pub fn modes(self) -> bool {
        !matches!(
            self,
            Duty::TeamSelection
                | Duty::Training
                | Duty::OppositionReports
                | Duty::Workload
                | Duty::MatchSubs
                | Duty::Shouts
                | Duty::TeamTalks
                | Duty::BoardReports
                | Duty::Friendlies
                | Duty::Promises
        )
    }

    /// What kind of job it is, for the screen: "decide" (actions that can
    /// wait for approval), "setting" (they keep something up to date),
    /// "live" (during matches) or "report".
    pub fn kind(self) -> &'static str {
        match self {
            Duty::MatchSubs | Duty::Shouts | Duty::TeamTalks => "live",
            Duty::OppositionReports | Duty::BoardReports => "report",
            d if d.modes() => "decide",
            _ => "setting",
        }
    }

    /// The specialist job made for this duty, who does it best.
    pub fn specialist(self) -> Option<StaffRole> {
        Some(match self {
            Duty::SetPieces => StaffRole::SetPieceCoach,
            Duty::OppositionReports => StaffRole::HeadPerformanceAnalyst,
            Duty::Workload => StaffRole::HeadOfSportsScience,
            Duty::InjuryTreatment => StaffRole::HeadPhysio,
            Duty::YouthPromotion => StaffRole::HeadOfYouthDevelopment,
            Duty::LoanListing => StaffRole::LoanManager,
            Duty::StaffHiring | Duty::IncomingBids | Duty::Renewals => StaffRole::DirectorOfFootball,
            Duty::Scouting => StaffRole::ChiefScout,
            Duty::Goalkeeper => StaffRole::GoalkeepingCoach,
            Duty::Rotation | Duty::ReturnFromInjury => StaffRole::HeadOfSportsScience,
            Duty::MatchSubs | Duty::Shouts | Duty::TeamTalks | Duty::PressConferences | Duty::Captain | Duty::Welfare | Duty::Discipline => {
                StaffRole::AssistantManager
            }
            Duty::MatchReview => StaffRole::HeadPerformanceAnalyst,
            Duty::IndividualTraining | Duty::Mentoring => StaffRole::Coach,
            Duty::TransferBids | Duty::SquadPlan | Duty::SellSurplus => StaffRole::DirectorOfFootball,
            Duty::Registration => StaffRole::LoanManager,
            Duty::BoardReports | Duty::FacilityUpkeep => StaffRole::ChiefExecutive,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    Matches,
    Training,
    Medical,
    Development,
    Recruitment,
    Contracts,
    Business,
    Care,
}

impl Area {
    pub const ALL: [Area; 8] =
        [Area::Matches, Area::Training, Area::Medical, Area::Care, Area::Development, Area::Recruitment, Area::Contracts, Area::Business];

    pub fn title(self) -> &'static str {
        match self {
            Area::Matches => "Matches",
            Area::Training => "Training",
            Area::Medical => "Fitness and medical",
            Area::Development => "Youth and loans",
            Area::Recruitment => "Recruitment",
            Area::Contracts => "Contracts and sales",
            Area::Business => "Club and business",
            Area::Care => "Players and dressing room",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatKind {
    Owner,
    Director,
    Manager,
}

/// Who does a duty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Holder {
    Me,
    Staff {
        id: Id,
    },
    /// The commercial department, led by the commercial director.
    Commercial,
    /// The board, for business duties when the player is not the owner.
    Board,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Make a proposal and wait for the player's answer.
    #[default]
    Ask,
    /// Act, then send a message.
    Tell,
    /// Act and only write it in the log.
    Quiet,
    /// Only advise: the player decides and does it (one click from the
    /// suggestion).
    Suggest,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assignment {
    pub holder: Holder,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub limits: Limits,
}

/// Limits on what staff may agree on the player's behalf.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guardrails {
    /// Largest wage rise in a renewal, in percent of the current wage.
    pub renew_max_rise: u8,
    /// Longest renewal, in years.
    pub renew_max_years: u8,
    /// Players this age or older are left for the player to decide.
    pub renew_age_limit: u8,
    /// Accept a bid at or above this share of the asking price, in percent.
    pub bid_accept: u8,
    /// Reject a bid below this share of the asking price, in percent.
    pub bid_reject: u8,
    /// Never sell one of the best eleven players without asking.
    pub protect_key_players: bool,
    /// How good a player must look for the scouts to report him.
    pub scout_target: Target,
    /// Sell-on share asked for when staff sell a player, in percent.
    pub sell_on_pct: u8,
    /// A buy-back clause on sales of players this age or under (0 for none).
    pub buy_back_age: u8,
    /// The buy-back price, in percent of the fee.
    pub buy_back_pct: u16,
    /// Least share of the wage a club borrowing one of our players pays.
    /// `None` lets staff choose automatically by player profile and club finances.
    #[serde(default)]
    pub loan_wage_pct: Option<u8>,
    /// Let clubs borrowing our players have an option to buy.
    pub loan_option: bool,
}

impl Default for Guardrails {
    fn default() -> Self {
        Guardrails {
            renew_max_rise: 25,
            renew_max_years: 3,
            renew_age_limit: 34,
            bid_accept: 120,
            bid_reject: 80,
            protect_key_players: true,
            scout_target: Target::Squad,
            sell_on_pct: 15,
            buy_back_age: 21,
            buy_back_pct: 175,
            loan_wage_pct: None,
            loan_option: false,
        }
    }
}

/// Something staff want to do and are waiting on the player for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub id: u32,
    pub duty: Duty,
    pub date: Date,
    pub from: String,
    pub title: String,
    pub detail: String,
    pub action: Action,
    /// Only advice ("just suggest"): it lapses sooner and quietly.
    #[serde(default)]
    pub advice: bool,
    /// Over the spending or risk limit, so it came to the player.
    #[serde(default)]
    pub over_limit: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Renew {
        player_id: Id,
        terms: market::Terms,
        /// The whole opening offer for the talks (older saves have only `terms`).
        #[serde(default)]
        package: Option<crate::talk::negotiate::Package>,
    },
    AnswerBid {
        deal_id: u32,
        answer: Answer,
        fee: Option<i64>,
    },
    SignSponsor {
        offer_id: u32,
    },
    HireCommercial {
        candidate_id: u32,
    },
    Treat {
        player_id: Id,
    },
    Promote {
        player_id: Id,
    },
    LoanList {
        player_id: Id,
    },
    HireStaff {
        staff_id: Id,
        wage: i64,
        years: u8,
    },
    /// Who sits out, who starts and who keeps goal in one match.
    Lineup {
        fixture: u32,
        rest: Vec<Id>,
        start: Vec<Id>,
        keeper: Option<Id>,
    },
    /// Corner, free-kick and penalty takers (and routines for the opponent).
    Takers {
        takers: crate::tactics::SetPieceTakers,
        routines: Option<crate::tactics::SetPieces>,
    },
    /// One change to the team instructions.
    Tweak {
        tweak: matchday::Tweak,
    },
    Focus {
        player_id: Id,
        attribute: String,
    },
    Mentor {
        player_id: Id,
        mentor_id: Id,
    },
    /// Rushed back from injury, or eased back with light training.
    Return {
        player_id: Id,
        rush: bool,
    },
    Settle {
        player_id: Id,
        state: crate::pds::Kind,
    },
    Discipline {
        incident: u32,
        step: u8,
    },
    Grievance {
        player_id: Id,
    },
    Bonding {
        cost: i64,
        idea: String,
    },
    Bid {
        player_id: Id,
        fee: i64,
    },
    /// The next step in talks staff opened with a bid.
    Talks {
        deal_id: u32,
        step: squad::Step,
    },
    List {
        player_id: Id,
    },
    Recall {
        player_id: Id,
    },
    Need {
        position: crate::model::Position,
        max_age: u8,
        max_fee: i64,
    },
    Register {
        player_id: Id,
        on: bool,
    },
    SwapRegistration {
        register: Id,
        drop: Option<Id>,
    },
    Camp {
        option: usize,
    },
    Repair {
        facility: super::facilities::Kind,
        cost: i64,
    },
    Community {
        cost: i64,
        idea: String,
    },
    Post {
        text: String,
    },
    TicketPrice {
        price: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub date: Date,
    pub duty: Duty,
    pub who: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Duties {
    pub assigned: BTreeMap<Duty, Assignment>,
    #[serde(default)]
    pub rules: Guardrails,
    #[serde(default)]
    pub proposals: Vec<Proposal>,
    #[serde(default)]
    pub log: Vec<LogEntry>,
    #[serde(default)]
    pub next_id: u32,
    /// Players the workload duty put on light or rest training.
    #[serde(default)]
    pub rested: Vec<Id>,
    /// Fixtures already briefed on.
    #[serde(default)]
    pub briefed: Vec<u32>,
    /// What the player has seen of each person's work, by staff id.
    #[serde(default)]
    pub trust: BTreeMap<Id, Trust>,
    #[serde(default)]
    pub mistakes: Vec<Mistake>,
    /// Match-day changes staff made for coming fixtures.
    #[serde(default)]
    pub lineups: Vec<matchday::Lineup>,
    /// Things already done or said once, so they are not repeated (keyed
    /// by duty and subject).
    #[serde(default)]
    pub done: std::collections::BTreeSet<String>,
    /// Deals staff opened and see through, with the point in the talks they
    /// last answered at.
    #[serde(default)]
    pub talks: BTreeMap<u32, String>,
    /// Buy-back clauses on players the club sold.
    #[serde(default)]
    pub buy_backs: Vec<squad::BuyBack>,
    /// Players eased back from injury, until this date.
    #[serde(default)]
    pub easing: BTreeMap<Id, Date>,
    /// How far the analyst has moved each team instruction since the
    /// review was handed over, so the changes stay within reach of your plan.
    #[serde(default)]
    pub drift: BTreeMap<String, i16>,
}

// ------------------------------------------------------------ who governs

/// Whether the player decides who does a duty.
pub fn sets(career: &Career, duty: Duty) -> bool {
    if career.sacked {
        return false;
    }
    match duty.seat() {
        SeatKind::Owner => career.seat.owner,
        SeatKind::Director => career.seat.trades(),
        SeatKind::Manager => career.seat.manager,
    }
}

fn seat_title(world: &World, career: &Career, seat: SeatKind) -> String {
    match seat {
        SeatKind::Owner => world
            .club(career.club_id)
            .and_then(|c| world.owner(c.owner_id))
            .map(|o| format!("the owner, {}", o.person.full_name()))
            .unwrap_or_else(|| "the owner".into()),
        SeatKind::Director => {
            director(world, career).map(|s| format!("the director of football, {}", s.person.full_name())).unwrap_or_else(|| "the manager".into())
        }
        SeatKind::Manager => manager(world, career).map(|s| format!("the manager, {}", s.person.full_name())).unwrap_or_else(|| "the manager".into()),
    }
}

fn manager<'a>(world: &'a World, career: &Career) -> Option<&'a Staff> {
    world.club_staff(career.club_id).find(|s| s.role == StaffRole::Manager)
}

/// A director of football on the staff (not the player).
fn director<'a>(world: &'a World, career: &Career) -> Option<&'a Staff> {
    world.club_staff(career.club_id).find(|s| s.role == StaffRole::DirectorOfFootball)
}

fn best(world: &World, career: &Career, role: StaffRole, duty: Duty) -> Option<Id> {
    world.club_staff(career.club_id).filter(|s| s.role == role).max_by_key(|s| (skill(s, duty), s.id)).map(|s| s.id)
}

/// The staff roles that can take a duty on.
fn roles_for(career: &Career, duty: Duty) -> Vec<StaffRole> {
    use StaffRole::*;
    let mut v = match duty {
        Duty::TeamSelection => vec![AssistantManager],
        Duty::Training => vec![AssistantManager, TechnicalDirector],
        Duty::SetPieces => vec![SetPieceCoach, AssistantManager, Coach],
        Duty::OppositionReports => vec![HeadPerformanceAnalyst, Analyst, AssistantManager],
        Duty::Workload => vec![HeadOfSportsScience, SportsScientist, FitnessCoach, HeadPhysio],
        Duty::InjuryTreatment => vec![HeadPhysio, Physio, HeadOfSportsScience],
        Duty::YouthPromotion => vec![HeadOfYouthDevelopment, YouthCoach, AssistantManager],
        Duty::LoanListing => vec![LoanManager, DirectorOfFootball, AssistantManager],
        Duty::Scouting => vec![ChiefScout, RecruitmentAnalyst, Scout, DirectorOfFootball, AssistantManager],
        Duty::StaffHiring => vec![DirectorOfFootball, TechnicalDirector, AssistantManager],
        Duty::IncomingBids => vec![DirectorOfFootball, TechnicalDirector, AssistantManager, ChiefScout, Scout],
        Duty::Renewals => vec![DirectorOfFootball, TechnicalDirector, AssistantManager],
        Duty::Sponsorship | Duty::TicketPrices | Duty::Community => vec![],
        Duty::Rotation => vec![HeadOfSportsScience, SportsScientist, FitnessCoach, AssistantManager],
        Duty::Goalkeeper => vec![GoalkeepingCoach, AssistantManager],
        Duty::MatchSubs | Duty::Shouts | Duty::TeamTalks => vec![AssistantManager, Coach],
        Duty::PressConferences => vec![AssistantManager, Coach],
        Duty::MatchReview => vec![HeadPerformanceAnalyst, Analyst, AssistantManager],
        Duty::IndividualTraining => vec![Coach, AssistantManager, FitnessCoach],
        Duty::Mentoring => vec![Coach, AssistantManager, YouthCoach, HeadOfYouthDevelopment],
        Duty::ReturnFromInjury => vec![HeadOfSportsScience, HeadPhysio, Physio, SportsScientist],
        Duty::Welfare => vec![AssistantManager, HeadOfYouthDevelopment, Coach, HeadPhysio],
        Duty::Discipline => vec![AssistantManager, Coach],
        Duty::Captain => vec![AssistantManager, Coach],
        Duty::TeamBonding => vec![AssistantManager, Coach, FitnessCoach],
        Duty::Promises => vec![AssistantManager, DirectorOfFootball],
        Duty::TransferBids => vec![DirectorOfFootball, TechnicalDirector, ChiefScout],
        Duty::SquadPlan => vec![DirectorOfFootball, TechnicalDirector, ChiefScout, RecruitmentAnalyst, AssistantManager],
        Duty::SellSurplus => vec![DirectorOfFootball, TechnicalDirector, LoanManager],
        Duty::Registration => vec![LoanManager, DirectorOfFootball, TechnicalDirector, AssistantManager],
        Duty::Friendlies => vec![AssistantManager, FitnessCoach, HeadOfSportsScience],
        Duty::FacilityUpkeep => vec![ChiefExecutive, FinanceDirector, ViceChairman],
        Duty::Media => vec![AssistantManager],
        Duty::BoardReports => vec![ChiefExecutive, FinanceDirector, DirectorOfFootball],
    };
    // A director who is not the manager can hand contract work to him.
    if duty.seat() == SeatKind::Director && !career.seat.manager {
        v.insert(0, StaffRole::Manager);
    }
    v
}

/// The duties someone in this job can take on, with the ones the job was
/// made for first.
pub fn duties_for(career: &Career, role: StaffRole) -> Vec<Duty> {
    let mut v: Vec<Duty> = Duty::ALL.iter().copied().filter(|d| roles_for(career, *d).contains(&role)).collect();
    v.sort_by_key(|d| d.specialist() != Some(role));
    v
}

/// Everyone who could hold a duty, best first within each role.
pub fn candidates(world: &World, career: &Career, duty: Duty) -> Vec<Holder> {
    let mut out = vec![Holder::Me];
    match duty {
        Duty::Sponsorship | Duty::TicketPrices | Duty::Community => out.push(Holder::Commercial),
        _ => {
            if duty == Duty::Media {
                out.push(Holder::Commercial);
            }
            for role in roles_for(career, duty) {
                let mut staff: Vec<&Staff> = world.club_staff(career.club_id).filter(|s| s.role == role).collect();
                staff.sort_by_key(|s| (std::cmp::Reverse(skill(s, duty)), s.id));
                out.extend(staff.into_iter().map(|s| Holder::Staff { id: s.id }));
            }
        }
    }
    out
}

/// Who does the duty when nobody chose: the player for the seats they hold
/// (so a new career plays exactly as before), otherwise whoever holds the
/// seat in the world.
fn default_holder(world: &World, career: &Career, duty: Duty) -> Holder {
    if sets(career, duty) {
        return match duty {
            Duty::Training if career.training.delegate => staff_or(world, career, StaffRole::AssistantManager, duty, Holder::Me),
            Duty::TeamSelection if auto_select(career) => staff_or(world, career, StaffRole::AssistantManager, duty, Holder::Me),
            // Only a report: an analyst on the staff sends it from the start.
            Duty::OppositionReports => staff_or(world, career, StaffRole::HeadPerformanceAnalyst, duty, Holder::Me),
            // The assistant has always arranged the summer friendlies.
            Duty::Friendlies if career.extra.preseason.auto => staff_or(world, career, StaffRole::AssistantManager, duty, Holder::Me),
            _ => Holder::Me,
        };
    }
    match duty.seat() {
        SeatKind::Owner => Holder::Board,
        SeatKind::Director => director(world, career).or_else(|| manager(world, career)).map(|s| Holder::Staff { id: s.id }).unwrap_or(Holder::Board),
        SeatKind::Manager => manager(world, career).map(|s| Holder::Staff { id: s.id }).unwrap_or(Holder::Board),
    }
}

fn staff_or(world: &World, career: &Career, role: StaffRole, duty: Duty, or: Holder) -> Holder {
    let analyst = (role == StaffRole::HeadPerformanceAnalyst).then(|| best(world, career, StaffRole::Analyst, duty)).flatten();
    best(world, career, role, duty).or(analyst).map(|id| Holder::Staff { id }).unwrap_or(or)
}

fn auto_select(career: &Career) -> bool {
    career.clubs.get(&career.club_id).map(|c| c.tactic.auto_select).unwrap_or(false)
}

/// Fills gaps, puts back duties whose holder left, and keeps the training
/// and team selection settings in step with their own screens.
pub fn ensure(world: &World, career: &mut Career) {
    for duty in Duty::ALL {
        let current = career.duties.assigned.get(&duty).cloned();
        let fixed = !sets(career, duty);
        let valid = match current.as_ref().map(|a| a.holder) {
            None => false,
            Some(_) if fixed => false,
            Some(Holder::Me) => true,
            // Still at the club, and still in a job that can do this duty.
            Some(Holder::Staff { id }) => candidates(world, career, duty).contains(&Holder::Staff { id }),
            Some(Holder::Commercial) => matches!(duty, Duty::Sponsorship | Duty::TicketPrices | Duty::Community | Duty::Media),
            Some(Holder::Board) => false,
        };
        if !valid {
            let left = current.is_some() && !fixed && !matches!(current.as_ref().map(|a| a.holder), Some(Holder::Board)) && duty.modes();
            let holder = if left { Holder::Me } else { default_holder(world, career, duty) };
            let mode = current.as_ref().map(|a| a.mode).unwrap_or_default();
            let limits = current.map(|a| a.limits).unwrap_or_default();
            career.duties.assigned.insert(duty, Assignment { holder, mode, limits });
            if left {
                career.message(
                    "Club secretary",
                    "A duty came back to you",
                    format!("The member of staff who handled \"{}\" has left the club or moved to a job that does not cover it, so it is yours again until you hand it on.", duty.title()),
                );
            }
        }
    }
    // The training and tactics screens can change these too.
    if sets(career, Duty::Training) {
        let mine = career.duties.assigned[&Duty::Training].holder == Holder::Me;
        if mine == career.training.delegate {
            let holder = if career.training.delegate { staff_or(world, career, StaffRole::AssistantManager, Duty::Training, Holder::Me) } else { Holder::Me };
            career.duties.assigned.get_mut(&Duty::Training).unwrap().holder = holder;
        }
    }
    if sets(career, Duty::Friendlies) {
        let mine = career.duties.assigned[&Duty::Friendlies].holder == Holder::Me;
        if mine == career.extra.preseason.auto {
            let holder =
                if career.extra.preseason.auto { staff_or(world, career, StaffRole::AssistantManager, Duty::Friendlies, Holder::Me) } else { Holder::Me };
            career.duties.assigned.get_mut(&Duty::Friendlies).unwrap().holder = holder;
        }
    }
    if sets(career, Duty::TeamSelection) {
        let mine = career.duties.assigned[&Duty::TeamSelection].holder == Holder::Me;
        if mine == auto_select(career) {
            let holder = if auto_select(career) { staff_or(world, career, StaffRole::AssistantManager, Duty::TeamSelection, Holder::Me) } else { Holder::Me };
            career.duties.assigned.get_mut(&Duty::TeamSelection).unwrap().holder = holder;
        }
    }
    // Legacy save migration: fold the old `scouting.delegate` flag into
    // `Duty::Scouting` as the single source of truth, then clear the old flag.
    if career.scouting.delegate {
        if sets(career, Duty::Scouting) && !delegated(career, Duty::Scouting) {
            if let Some(picked) = best_scouting_holder(world, career) {
                let entry = career.duties.assigned.entry(Duty::Scouting).or_insert(Assignment {
                    holder: picked,
                    mode: Mode::Tell,
                    limits: Default::default(),
                });
                entry.holder = picked;
            }
        }
        career.scouting.delegate = false;
    }
}

pub fn holder(career: &Career, duty: Duty) -> Holder {
    career.duties.assigned.get(&duty).map(|a| a.holder).unwrap_or(Holder::Me)
}

/// The duty is run by someone else on the player's behalf (not by the
/// player, and not by another seat).
pub fn delegated(career: &Career, duty: Duty) -> bool {
    sets(career, duty) && holder(career, duty) != Holder::Me
}

fn best_scouting_holder(world: &World, career: &Career) -> Option<Holder> {
    let eligible = candidates(world, career, Duty::Scouting);
    if let Some((id, _)) = super::scouting::head(world, career) {
        let preferred = Holder::Staff { id };
        if eligible.contains(&preferred) {
            return Some(preferred);
        }
    }
    let mut best_staff: Option<(u8, Holder)> = None;
    for h in eligible {
        if let Holder::Staff { .. } = h {
            let score = competence(world, career, Duty::Scouting, h).unwrap_or(1);
            if best_staff.map(|(s, _)| score > s).unwrap_or(true) {
                best_staff = Some((score, h));
            }
        }
    }
    best_staff.map(|(_, h)| h)
}

/// Toggles delegation of `Duty::Scouting` between the user and the head of
/// recruitment (or best eligible staff member).
pub fn set_scouting_delegate(world: &World, career: &mut Career, on: bool) -> Result<(), String> {
    ensure(world, career);
    if !sets(career, Duty::Scouting) {
        return Err("Your role does not control scouting responsibilities.".into());
    }
    career.scouting.delegate = false;
    if on {
        let Some(picked) = best_scouting_holder(world, career) else {
            return Err("No eligible scouting staff available to take over scouting.".into());
        };
        let entry = career.duties.assigned.entry(Duty::Scouting).or_insert(Assignment {
            holder: picked,
            mode: Mode::Tell,
            limits: Default::default(),
        });
        entry.holder = picked;
        entry.mode = Mode::Tell;
    } else {
        let entry = career.duties.assigned.entry(Duty::Scouting).or_insert(Assignment {
            holder: Holder::Me,
            mode: Mode::default(),
            limits: Default::default(),
        });
        entry.holder = Holder::Me;
    }
    Ok(())
}

/// Returns whether mentoring is currently delegated to staff and the assigned staff label.
pub fn mentoring_delegate_info(world: &World, career: &Career) -> (bool, Option<String>) {
    if !delegated(career, Duty::Mentoring) {
        return (false, None);
    }
    let h = holder(career, Duty::Mentoring);
    let name = holder_name(world, career, h);
    let role = holder_role(world, h);
    let label = if role.is_empty() { name } else { format!("{name} ({role})") };
    (true, Some(label))
}

/// Toggles delegation of `Duty::Mentoring` between the user and the best eligible staff member.
pub fn set_mentoring_delegate(world: &World, career: &mut Career, on: bool) -> Result<String, String> {
    ensure(world, career);
    if !sets(career, Duty::Mentoring) {
        return Err("Your role does not control mentoring responsibilities.".into());
    }
    if on {
        let mut best_staff: Option<(u8, Holder)> = None;
        for h in candidates(world, career, Duty::Mentoring) {
            if let Holder::Staff { .. } = h {
                let score = competence(world, career, Duty::Mentoring, h).unwrap_or(1);
                if best_staff.map(|(s, _)| score > s).unwrap_or(true) {
                    best_staff = Some((score, h));
                }
            }
        }
        let Some((_, picked)) = best_staff else {
            return Err("No eligible coaching staff available to take over mentoring.".into());
        };
        let entry = career.duties.assigned.entry(Duty::Mentoring).or_insert(Assignment {
            holder: picked,
            mode: Mode::Tell,
            limits: Default::default(),
        });
        entry.holder = picked;
        entry.mode = Mode::Tell;
        let who = holder_name(world, career, picked);
        Ok(format!("Mentoring delegated to {who}."))
    } else {
        let entry = career.duties.assigned.entry(Duty::Mentoring).or_insert(Assignment {
            holder: Holder::Me,
            mode: Mode::default(),
            limits: Default::default(),
        });
        entry.holder = Holder::Me;
        Ok("You are now managing mentoring groups directly.".into())
    }
}

pub fn mode(career: &Career, duty: Duty) -> Mode {
    career.duties.assigned.get(&duty).map(|a| a.mode).unwrap_or_default()
}

// ------------------------------------------------------------- competence

/// How well a set of staff attributes suits a duty, 1 to 100.
fn skill(s: &Staff, duty: Duty) -> u8 {
    let a = &s.attributes;
    let or = |v: u8, fallback: u8| if v == 0 { fallback } else { v };
    let neg = or(a.negotiating, a.man_management);
    let avg = |v: &[u8]| (v.iter().map(|&x| u32::from(x)).sum::<u32>() / v.len() as u32) as u8;
    let base = match duty {
        Duty::TeamSelection => avg(&[a.tactical, a.judging_ability, a.man_management]),
        Duty::Training => avg(&[a.coaching, a.fitness, a.tactical]),
        Duty::Scouting => avg(&[a.judging_ability, a.judging_potential, s.personality.adaptability]),
        Duty::IncomingBids => avg(&[a.judging_ability, a.judging_potential, neg]),
        Duty::Renewals => avg(&[a.man_management, a.judging_ability, neg]),
        Duty::SetPieces => avg(&[or(a.set_pieces, a.coaching), or(a.set_pieces, a.coaching), a.tactical]),
        Duty::OppositionReports => avg(&[or(a.analysing_data, a.tactical), or(a.judging_team_data, a.tactical), a.tactical]),
        Duty::Workload => avg(&[or(a.sports_science, a.fitness), a.fitness, a.medical]),
        Duty::InjuryTreatment => avg(&[a.medical, a.medical, or(a.sports_science, a.fitness)]),
        Duty::YouthPromotion => avg(&[a.youth_development, a.judging_potential, a.judging_ability]),
        Duty::LoanListing => avg(&[neg, a.judging_potential, a.man_management]),
        Duty::StaffHiring => avg(&[or(a.judging_staff, a.judging_ability), neg, a.man_management]),
        Duty::Sponsorship | Duty::TicketPrices | Duty::Community => 50,
        Duty::Rotation => avg(&[or(a.sports_science, a.fitness), a.fitness, a.judging_ability]),
        Duty::Goalkeeper => avg(&[or(a.gk_shot_stopping, a.coaching), or(a.gk_handling, a.coaching), a.judging_ability]),
        Duty::MatchSubs => avg(&[a.tactical, a.judging_ability, or(a.fitness, a.tactical)]),
        Duty::Shouts | Duty::TeamTalks => avg(&[a.man_management, a.motivation, or(a.authority, a.man_management), s.personality.temperament]),
        Duty::PressConferences => avg(&[a.man_management, s.personality.temperament, s.personality.professionalism]),
        Duty::MatchReview => avg(&[or(a.analysing_data, a.tactical), a.tactical, a.judging_ability]),
        Duty::IndividualTraining => avg(&[a.coaching, a.judging_ability, a.tactical]),
        Duty::Mentoring => avg(&[a.man_management, a.youth_development, a.judging_potential]),
        Duty::ReturnFromInjury => avg(&[a.medical, or(a.sports_science, a.fitness), a.fitness]),
        Duty::Welfare => avg(&[a.man_management, a.man_management, s.personality.adaptability]),
        Duty::Discipline => avg(&[a.discipline, or(a.authority, a.discipline), a.man_management, s.personality.temperament]),
        Duty::Captain | Duty::TeamBonding => avg(&[a.man_management, or(a.authority, a.man_management), a.motivation, s.personality.adaptability]),
        Duty::Promises => avg(&[a.man_management, s.personality.professionalism, a.judging_ability]),
        Duty::TransferBids => avg(&[a.judging_ability, a.judging_potential, neg]),
        Duty::SquadPlan => avg(&[a.judging_ability, a.judging_potential, a.tactical]),
        Duty::SellSurplus => avg(&[a.judging_ability, neg, a.judging_potential]),
        Duty::Registration => avg(&[neg, s.personality.professionalism, a.judging_ability]),
        Duty::Friendlies => avg(&[a.fitness, a.man_management, a.coaching]),
        Duty::FacilityUpkeep | Duty::BoardReports => avg(&[neg, s.personality.professionalism, a.man_management]),
        Duty::Media => avg(&[a.man_management, s.personality.temperament, s.personality.professionalism]),
    };
    // The person hired for exactly this job knows it best.
    let bonus = if duty.specialist() == Some(s.role) { 6 } else { 0 };
    base.saturating_add(bonus).min(99).max(1)
}

/// Duties each person holds.
fn loads(career: &Career) -> BTreeMap<Id, usize> {
    let mut out = BTreeMap::new();
    for a in career.duties.assigned.values() {
        if let Holder::Staff { id } = a.holder {
            *out.entry(id).or_insert(0) += 1;
        }
    }
    out
}

/// How well a holder does a duty, 1 to 100, after the workload penalty.
pub fn competence(world: &World, career: &Career, duty: Duty, h: Holder) -> Option<u8> {
    match h {
        Holder::Me | Holder::Board => None,
        Holder::Commercial => {
            let role = if duty == Duty::TicketPrices { CommercialRole::MarketingManager } else { CommercialRole::CommercialDirector };
            Some(career.commercial.skill(role))
        }
        Holder::Staff { id } => {
            let s = world.staff.iter().find(|s| s.id == id)?;
            let load = loads(career).get(&id).copied().unwrap_or(0);
            let already = holder(career, duty) == h;
            let after = if already { load } else { load + 1 };
            let extra = after.saturating_sub(COMFORTABLE_LOAD()) as u8;
            Some(skill(s, duty).saturating_sub(extra.saturating_mul(OVERLOAD_PENALTY())).max(1))
        }
    }
}

fn holder_name(world: &World, career: &Career, h: Holder) -> String {
    match h {
        Holder::Me => "You".into(),
        Holder::Board => "The board".into(),
        Holder::Commercial => career
            .commercial
            .staff
            .iter()
            .find(|s| s.role == CommercialRole::CommercialDirector)
            .map(|s| s.person.full_name())
            .unwrap_or_else(|| "Commercial department".into()),
        Holder::Staff { id } => world.staff.iter().find(|s| s.id == id).map(|s| s.person.full_name()).unwrap_or_else(|| "Former staff".into()),
    }
}

fn holder_role(world: &World, h: Holder) -> String {
    match h {
        Holder::Me => "Yourself".into(),
        Holder::Board => "Board".into(),
        Holder::Commercial => "Commercial department".into(),
        Holder::Staff { id } => world.staff.iter().find(|s| s.id == id).map(|s| role_name(s.role).to_string()).unwrap_or_default(),
    }
}

pub fn role_name(role: StaffRole) -> &'static str {
    role.title()
}

// ---------------------------------------------------------------- changes

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    Assign {
        duty: Duty,
        holder: Holder,
    },
    Mode {
        duty: Duty,
        mode: Mode,
    },
    Rules {
        rules: Guardrails,
    },
    /// "hands_on", "balanced" or "hands_off".
    Preset {
        name: String,
    },
    Approve {
        id: u32,
    },
    Decline {
        id: u32,
    },
    /// Spending and risk limits and the duty's own settings.
    Limits {
        duty: Duty,
        limits: Limits,
    },
    /// Use a buy-back clause the staff wrote into a sale.
    BuyBack {
        player_id: Id,
    },
}

/// Applies a change and returns a line for the screen.
pub fn apply(world: &mut World, career: &mut Career, change: Change) -> Result<String, String> {
    if career.sacked {
        return Err("the career is over".into());
    }
    ensure(world, career);
    match change {
        Change::Assign { duty, holder } => {
            assign(world, career, duty, holder)?;
            Ok(format!("{} now: {}.", duty.title(), holder_name(world, career, holder)))
        }
        Change::Mode { duty, mode } => {
            if !sets(career, duty) {
                return Err(locked_reason(world, career, duty));
            }
            if !duty.modes() {
                return Err("this duty has nothing to approve".into());
            }
            career.duties.assigned.get_mut(&duty).unwrap().mode = mode;
            Ok("Saved.".into())
        }
        Change::BuyBack { player_id } => squad::buy_back(world, career, player_id),
        Change::Limits { duty, mut limits } => {
            if !sets(career, duty) {
                return Err(locked_reason(world, career, duty));
            }
            if let Some(v) = limits.spend {
                if v < 0 {
                    return Err("a spending limit cannot be negative".into());
                }
            }
            if !profile::spends(duty) {
                limits.spend = None;
            }
            let specs = profile::options(duty);
            limits.opts.retain(|k, _| specs.iter().any(|o| o.key == k));
            for o in &specs {
                if let Some(v) = limits.opts.get_mut(o.key) {
                    if o.supports_auto && *v < 0 {
                        *v = profile::AUTO;
                    } else {
                        *v = (*v).clamp(o.min, o.max);
                    }
                }
            }
            career.duties.assigned.get_mut(&duty).unwrap().limits = limits;
            matchday::sync_settings(world, career);
            Ok("Limits saved.".into())
        }
        Change::Rules { mut rules } => {
            if !(career.seat.trades()) {
                return Err("the guardrails cover contracts, bids and scouting, which the manager or director runs".into());
            }
            if rules.bid_reject > rules.bid_accept {
                return Err("the reject line must be below the accept line".into());
            }
            if !(1..=5).contains(&rules.renew_max_years) {
                return Err("a contract runs 1 to 5 years".into());
            }
            if rules.renew_max_rise > 200 || rules.bid_accept < 50 {
                return Err("those limits are out of range".into());
            }
            rules.loan_wage_pct = rules.loan_wage_pct.map(|p| p.min(100));
            career.duties.rules = rules;
            Ok("Guardrails saved.".into())
        }
        Change::Preset { name } => preset(world, career, &name),
        Change::Approve { id } => approve(world, career, id),
        Change::Decline { id } => {
            let p = take_proposal(career, id)?;
            resolve_proposal_inbox_message(career, &p, "Declined");
            log(career, p.duty, "You", format!("Declined: {}", p.title));
            Ok("Declined.".into())
        }
    }
}

fn assign(world: &mut World, career: &mut Career, duty: Duty, h: Holder) -> Result<(), String> {
    if !sets(career, duty) {
        return Err(locked_reason(world, career, duty));
    }
    if !candidates(world, career, duty).contains(&h) {
        return Err("that person cannot take this duty on".into());
    }
    career.duties.assigned.entry(duty).or_insert(Assignment { holder: h, mode: Mode::Ask, limits: Limits::default() }).holder = h;
    match duty {
        // A fresh start from the plan as it stands now.
        Duty::MatchReview => career.duties.drift.clear(),
        Duty::Friendlies => career.extra.preseason.auto = h != Holder::Me,
        Duty::Training => {
            super::training::apply(world, career, super::training::Change::Delegate { on: h != Holder::Me })?;
        }
        Duty::TeamSelection => {
            if let Some(cs) = career.clubs.get_mut(&career.club_id) {
                cs.tactic.auto_select = h != Holder::Me;
            }
        }
        _ => {}
    }
    // Proposals from someone who no longer has the job are withdrawn.
    let withdrawn: Vec<Proposal> = career.duties.proposals.iter().filter(|p| p.duty == duty && h == Holder::Me).cloned().collect();
    career.duties.proposals.retain(|p| p.duty != duty || h != Holder::Me);
    for p in &withdrawn {
        resolve_proposal_inbox_message(career, p, "Withdrawn");
    }
    matchday::sync_settings(world, career);
    Ok(())
}

fn locked_reason(world: &World, career: &Career, duty: Duty) -> String {
    format!("This is decided by {}.", seat_title(world, career, duty.seat()))
}

fn preset(world: &mut World, career: &mut Career, name: &str) -> Result<String, String> {
    let mut changed = 0;
    for duty in Duty::ALL {
        if !sets(career, duty) {
            continue;
        }
        // The best person for it, counting the duties already handed out, so
        // one assistant is not loaded with everything.
        let staff = candidates(world, career, duty).into_iter().filter(|h| *h != Holder::Me).max_by_key(|h| competence(world, career, duty, *h).unwrap_or(0));
        let (h, m) = match name {
            "hands_on" => (Holder::Me, Mode::Ask),
            "hands_off" => (staff.unwrap_or(Holder::Me), Mode::Tell),
            "balanced" => match duty {
                // Keep the football; hand over the paperwork with approval.
                Duty::TeamSelection
                | Duty::Training
                | Duty::IncomingBids
                | Duty::MatchSubs
                | Duty::Shouts
                | Duty::TeamTalks
                | Duty::Rotation
                | Duty::TransferBids
                | Duty::SellSurplus
                | Duty::ReturnFromInjury => (Holder::Me, Mode::Ask),
                Duty::Scouting
                | Duty::TicketPrices
                | Duty::SetPieces
                | Duty::OppositionReports
                | Duty::Workload
                | Duty::Goalkeeper
                | Duty::IndividualTraining
                | Duty::Welfare
                | Duty::Captain
                | Duty::Promises
                | Duty::SquadPlan
                | Duty::Registration
                | Duty::Friendlies
                | Duty::FacilityUpkeep
                | Duty::Media
                | Duty::BoardReports
                | Duty::PressConferences => (staff.unwrap_or(Holder::Me), Mode::Tell),
                Duty::MatchReview | Duty::Mentoring => (staff.unwrap_or(Holder::Me), Mode::Suggest),
                Duty::Renewals
                | Duty::Sponsorship
                | Duty::InjuryTreatment
                | Duty::YouthPromotion
                | Duty::LoanListing
                | Duty::StaffHiring
                | Duty::Discipline
                | Duty::TeamBonding
                | Duty::Community => (staff.unwrap_or(Holder::Me), Mode::Ask),
            },
            _ => return Err("unknown preset".into()),
        };
        assign(world, career, duty, h)?;
        career.duties.assigned.get_mut(&duty).unwrap().mode = m;
        changed += 1;
    }
    if changed == 0 {
        return Err("you do not set any of these duties".into());
    }
    Ok(format!("{changed} duties updated."))
}

fn take_proposal(career: &mut Career, id: u32) -> Result<Proposal, String> {
    let pos = career.duties.proposals.iter().position(|p| p.id == id).ok_or("that proposal is no longer open")?;
    Ok(career.duties.proposals.remove(pos))
}

fn resolve_proposal_inbox_message(career: &mut Career, p: &Proposal, status: &str) {
    let subjects = [
        format!("For your approval: {}", p.title),
        format!("Suggestion: {}", p.title),
        format!("Over your limit: {}", p.title),
    ];
    let today = career.date;
    for m in career.inbox.iter_mut() {
        if m.from == p.from && subjects.iter().any(|s| s == &m.subject) {
            m.read = true;
            if let Some(pos) = m.body.find("Approve or decline it on the Responsibilities screen.") {
                m.body.replace_range(pos.., &format!("Resolved: {status} ({today})."));
            } else if let Some(pos) = m.body.find("If you agree, use it from the Responsibilities screen with one click; otherwise ignore it.") {
                m.body.replace_range(pos.., &format!("Resolved: {status} ({today})."));
            }
        }
    }
}

fn approve(world: &mut World, career: &mut Career, id: u32) -> Result<String, String> {
    let p = take_proposal(career, id)?;
    resolve_proposal_inbox_message(career, &p, if p.advice { "Used" } else { "Approved" });
    let result = run(world, career, &p.action);
    let verb = if p.advice { "Used the suggestion" } else { "Approved" };
    let text = match &result {
        Ok(t) => format!("{verb}: {}. {t}", p.title),
        Err(e) => format!("{verb}: {}, but it fell through: {e}", p.title),
    };
    log(career, p.duty, "You", text);
    if result.is_ok() {
        profile::earned(world, career, holder(career, p.duty));
    }
    result
}

/// Carries out an action. Returns what happened.
fn run(world: &mut World, career: &mut Career, action: &Action) -> Result<String, String> {
    match action {
        Action::Renew { player_id, terms, package } => {
            let pkg = match package {
                Some(p) => p.clone(),
                None => {
                    let mut p = crate::talk::negotiate::renewal_ask(world, career, *player_id, 1.0)?;
                    p.wage_weekly = terms.wage_weekly;
                    p.years = terms.years;
                    p.signing_bonus = terms.signing_bonus;
                    p
                }
            };
            let r = career.duties.rules;
            crate::talk::negotiate::assistant_renew(world, career, *player_id, pkg, r.renew_max_rise, r.renew_max_years)
        }
        Action::AnswerBid { deal_id, answer, fee } => {
            let d = career.market.deals.iter().find(|d| d.id == *deal_id).cloned().ok_or("that bid is gone")?;
            // Staff selling a player write in the club's standard clauses.
            let terms = if *answer == Answer::Accept { squad::clauses(world, career, *deal_id) } else { None };
            market::answer_bid(world, career, *deal_id, *answer, *fee)?;
            let after = career.market.deals.iter().find(|x| x.id == *deal_id);
            Ok(match after.map(|x| x.stage) {
                Some(Stage::Collapsed) => format!("The bid for {} is off.", d.player_name),
                Some(Stage::AwaitingUser) => after.map(|x| x.note.clone()).unwrap_or_default(),
                _ => format!("{} is on his way out.{}", d.player_name, terms.map(|t| format!(" {t}")).unwrap_or_default()),
            })
        }
        Action::SignSponsor { offer_id } => {
            if career.seat.owner {
                commercial::act(world, career, CommercialAction::Accept { offer_id: *offer_id })
            } else {
                Err("only the owner signs sponsors".into())
            }
        }
        Action::HireCommercial { candidate_id } => {
            if career.seat.owner {
                commercial::act(world, career, CommercialAction::Hire { candidate_id: *candidate_id })
            } else {
                Err("only the owner hires commercial staff".into())
            }
        }
        Action::Treat { player_id } => super::extra::medical::treat(world, career, *player_id, super::extra::medical::Treatment::Specialist),
        Action::Promote { player_id } => super::academy::apply(world, career, super::academy::Change::Promote { player_id: *player_id }),
        Action::LoanList { player_id } => {
            market::set_listing(world, career, *player_id, career.market.listed.contains(player_id), true)?;
            let name = world.player(*player_id).map(|p| p.person.full_name()).unwrap_or_default();
            Ok(format!("{name} is available for loan; clubs that want him will bid."))
        }
        Action::HireStaff { staff_id, wage, years } => recruit::hire_staff(world, career, *staff_id, *wage, *years),
        Action::Lineup { fixture, rest, start, keeper } => matchday::set_lineup(world, career, *fixture, rest, start, *keeper),
        Action::Takers { takers, routines } => matchday::set_takers(world, career, takers, routines.as_ref()),
        Action::Tweak { tweak } => matchday::apply_tweak(career, tweak),
        Action::Focus { player_id, attribute } => care::set_focus(world, career, *player_id, attribute),
        Action::Mentor { player_id, mentor_id } => care::set_mentor(world, career, *player_id, *mentor_id),
        Action::Return { player_id, rush } => care::bring_back(world, career, *player_id, *rush),
        Action::Settle { player_id, state } => care::settle(world, career, *player_id, *state),
        Action::Discipline { incident, step } => super::extra::discipline::handle(world, career, *incident, *step),
        Action::Grievance { player_id } => care::grievance(world, career, *player_id),
        Action::Bonding { cost, idea } => care::bonding(world, career, *cost, idea),
        Action::Bid { player_id, fee } => squad::bid(world, career, *player_id, *fee),
        Action::Talks { deal_id, step } => squad::answer(world, career, *deal_id, step),
        Action::List { player_id } => squad::list(world, career, *player_id),
        Action::Recall { player_id } => super::extra::loans::recall(world, career, *player_id),
        Action::Need { position, max_age, max_fee } => super::extra::deals::add_need(career, *position, *max_age, *max_fee),
        Action::Register { player_id, on } => super::extra::registration::set(world, career, *player_id, *on),
        Action::SwapRegistration { register, drop } => super::extra::registration::swap(world, career, *register, *drop),
        Action::Camp { option } => super::extra::preseason::book_camp(world, career, *option),
        Action::Repair { facility, .. } => {
            super::facilities::apply(world, career, super::facilities::Change::Act { facility: *facility, action: super::facilities::Action::Repair })
        }
        Action::Community { cost, idea } => club::community_event(world, career, *cost, idea),
        Action::Post { text } => club::post(world, career, text),
        Action::TicketPrice { price } => {
            let before = career.clubs.get(&career.club_id).map(|c| c.ticket_price).unwrap_or(0);
            super::set_ticket_price(career, *price)?;
            Ok(format!("The normal ticket is now £{price} (was £{before})."))
        }
    }
}

pub(crate) fn log(career: &mut Career, duty: Duty, who: &str, text: String) {
    career.duties.log.push(LogEntry { date: career.date, duty, who: who.into(), text });
    if career.duties.log.len() > LOG_KEPT {
        // The busiest duty gives up its oldest line, so a weekly job is not
        // pushed out by a daily one.
        let mut count: BTreeMap<Duty, usize> = BTreeMap::new();
        for l in &career.duties.log {
            *count.entry(l.duty).or_default() += 1;
        }
        let busiest = count.into_iter().max_by_key(|(_, n)| *n).map(|(d, _)| d);
        if let Some(k) = busiest.and_then(|d| career.duties.log.iter().position(|l| l.duty == d)) {
            career.duties.log.remove(k);
        }
    }
}

/// A decision staff make on the player's behalf.
pub(crate) struct Job {
    pub duty: Duty,
    pub title: String,
    pub detail: String,
    pub action: Action,
    /// Money it costs or commits (0 when none), checked against the
    /// spending limit.
    pub cost: i64,
    /// What a mistake would look like: the action they take instead and a
    /// line saying what went wrong. Only rolled when staff act alone.
    pub slip: Option<(Action, String, i64)>,
}

impl Job {
    pub fn new(duty: Duty, title: impl Into<String>, detail: impl Into<String>, action: Action) -> Job {
        Job { duty, title: title.into(), detail: detail.into(), action, cost: 0, slip: None }
    }

    pub fn cost(mut self, cost: i64) -> Job {
        self.cost = cost;
        self
    }

    pub fn slip(mut self, action: Action, what: impl Into<String>, cost: i64) -> Job {
        self.slip = Some((action, what.into(), cost));
        self
    }
}

/// Acts, proposes or reports, by the duty's mode.
fn act(world: &mut World, career: &mut Career, duty: Duty, title: String, detail: String, action: Action) {
    act_job(world, career, Job::new(duty, title, detail, action));
}

fn propose(career: &mut Career, who: &str, job: &Job, advice: bool, over_limit: bool) {
    career.duties.next_id += 1;
    let id = career.duties.next_id;
    career.duties.proposals.push(Proposal {
        id,
        duty: job.duty,
        date: career.date,
        from: who.to_string(),
        title: job.title.clone(),
        detail: job.detail.clone(),
        action: job.action.clone(),
        advice,
        over_limit,
    });
    let (subject, tail) = if advice {
        (format!("Suggestion: {}", job.title), "If you agree, use it from the Responsibilities screen with one click; otherwise ignore it.")
    } else if over_limit {
        (
            format!("Over your limit: {}", job.title),
            "It is over the limit you set, so I have not done it. Approve or decline it on the Responsibilities screen.",
        )
    } else {
        (format!("For your approval: {}", job.title), "Approve or decline it on the Responsibilities screen.")
    };
    career.message(who, &subject, format!("{}\n\n{tail}", job.detail));
}

/// Runs a job by the duty's delegation profile: a suggestion, a proposal,
/// or the action itself (with the chance of a mistake when they act alone).
pub(crate) fn act_job(world: &mut World, career: &mut Career, job: Job) {
    let duty = job.duty;
    let h = holder(career, duty);
    let who = holder_name(world, career, h);
    if career.duties.proposals.iter().any(|p| p.action == job.action || (p.title == job.title && p.duty == duty)) {
        return;
    }
    let m = mode(career, duty);
    let limit = profile::spend(world, career, duty).filter(|_| profile::spends(duty));
    let over = limit.is_some_and(|l| job.cost > l);
    match m {
        Mode::Suggest => propose(career, &who, &job, true, false),
        Mode::Ask => propose(career, &who, &job, false, false),
        _ if over => propose(career, &who, &job, false, true),
        _ => {
            let skill = competence(world, career, duty, h).unwrap_or(50);
            let subject = format!("{}-{}", job.title, career.duties.log.len());
            let slipped = job.slip.is_some() && profile::slips(career, duty, skill, h, &subject);
            let (action, cost, what) = match (&job.slip, slipped) {
                (Some((a, w, c)), true) => (a.clone(), *c, Some(w.clone())),
                _ => (job.action.clone(), job.cost, None),
            };
            let done = run(world, career, &action);
            // A mistake that never happened (the bid was refused outright) is none.
            let what = what.filter(|_| done.is_ok());
            let text = match done {
                Ok(t) => format!("{}. {t}", job.title),
                Err(e) => format!("Tried to {}: {e}", lower_first(&job.title)),
            };
            if m == Mode::Tell {
                career.message(&who, duty.title(), format!("{}\n\n{text}", job.detail));
            }
            log(career, duty, &who, text);
            match what {
                Some(w) => profile::record(world, career, duty, h, &who, w, cost.max(0)),
                None => profile::earned(world, career, h),
            }
        }
    }
}

/// Whether staff acting alone on a setting get it wrong today (for duties
/// that change a setting directly rather than through [`act_job`]).
pub(crate) fn slipped(world: &World, career: &Career, duty: Duty, subject: &str) -> bool {
    if !matches!(mode(career, duty), Mode::Tell | Mode::Quiet) && duty.modes() {
        return false;
    }
    let h = holder(career, duty);
    let skill = competence(world, career, duty, h).unwrap_or(50);
    profile::slips(career, duty, skill, h, subject)
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ------------------------------------------------------------- daily work

/// Runs the delegated duties. Called once a day after the market.
pub(crate) fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    ensure(world, career);
    let today = career.date;
    // Proposals lapse after a week, or as soon as what they were about is gone.
    let lapsed: Vec<u32> = career
        .duties
        .proposals
        .iter()
        .filter(|p| {
            p.date.days_until(today) >= if p.advice { SUGGESTION_DAYS() } else { PROPOSAL_DAYS() }
                || match &p.action {
                    Action::AnswerBid { deal_id, .. } => !career.market.deals.iter().any(|d| d.id == *deal_id && d.stage == Stage::AwaitingUser),
                    Action::SignSponsor { offer_id } => !career.commercial.offers.iter().any(|o| o.id == *offer_id),
                    Action::HireCommercial { candidate_id } => !career.commercial.candidates.iter().any(|c| c.id == *candidate_id),
                    Action::Renew { player_id, .. } | Action::LoanList { player_id } | Action::Promote { player_id } => {
                        !world.player(*player_id).is_some_and(|p| p.club_id == Some(career.club_id))
                    }
                    Action::Treat { player_id } => !career.extra.medical.open.contains_key(player_id),
                    Action::HireStaff { staff_id, .. } => !world.staff.iter().any(|s| s.id == *staff_id && s.club_id.is_none()),
                    Action::Lineup { fixture, .. } => !career.season.fixtures.iter().any(|f| f.id == *fixture && f.result.is_none()),
                    Action::Discipline { incident, .. } => !career.extra.discipline.incidents.iter().any(|i| i.id == *incident && i.step.is_none()),
                    Action::Focus { player_id, .. }
                    | Action::Mentor { player_id, .. }
                    | Action::Return { player_id, .. }
                    | Action::Settle { player_id, .. }
                    | Action::Grievance { player_id }
                    | Action::List { player_id }
                    | Action::Register { player_id, .. } => !world.player(*player_id).is_some_and(|p| p.club_id == Some(career.club_id)),
                    Action::SwapRegistration { register, drop } => {
                        !world.player(*register).is_some_and(|p| p.club_id == Some(career.club_id))
                            || drop.is_some_and(|d| !world.player(d).is_some_and(|p| p.club_id == Some(career.club_id)))
                            || super::extra::registration::eligible(career, *register)
                    }
                    Action::Talks { deal_id, step } => !career.market.deals.iter().any(|d| d.id == *deal_id && step.fits(d)),
                    Action::Bid { player_id, .. } => world.player(*player_id).is_some_and(|p| p.club_id == Some(career.club_id)),
                    _ => false,
                }
        })
        .map(|p| p.id)
        .collect();
    for id in lapsed {
        if let Ok(p) = take_proposal(career, id) {
            resolve_proposal_inbox_message(career, &p, "Expired");
            let text = if p.advice { format!("Suggestion not taken up: {}", p.title) } else { format!("Lapsed without an answer: {}", p.title) };
            log(career, p.duty, &p.from, text);
        }
    }
    if today.day == 1 {
        profile::monthly(world, career);
    }
    career.duties.easing.retain(|_, d| *d >= today);
    career.duties.lineups.retain(|l| l.date >= today);

    if delegated(career, Duty::IncomingBids) {
        bids(world, career);
    }
    if delegated(career, Duty::Renewals) && today.weekday() == 0 {
        renewals(world, career);
    } else if career.seat.trades() && !delegated(career, Duty::Renewals) {
        expiry_warnings(world, career);
    }
    if delegated(career, Duty::Scouting) && today.weekday() == 0 {
        scouting(world, career);
    }
    if delegated(career, Duty::Sponsorship) && today.weekday() == 0 {
        sponsorship(world, career);
    }
    if delegated(career, Duty::TicketPrices) && today.day == 1 {
        tickets(world, career);
    }
    if delegated(career, Duty::SetPieces) && today.weekday() == 0 {
        set_pieces(world, career);
    }
    if delegated(career, Duty::OppositionReports) {
        opposition(world, career);
    }
    if delegated(career, Duty::Workload) {
        workload(world, career);
    } else if !career.duties.rested.is_empty() {
        // Handed back: whoever rested them is no longer watching.
        career.duties.rested.clear();
    }
    if delegated(career, Duty::InjuryTreatment) {
        injuries(world, career);
    }
    if delegated(career, Duty::YouthPromotion) && today.day == 1 {
        promotions(world, career);
    }
    if delegated(career, Duty::LoanListing) && today.day == 1 {
        loans(world, career);
    }
    if delegated(career, Duty::StaffHiring) && today.weekday() == 0 {
        hiring(world, career);
    }
    matchday::daily(world, career);
    care::daily(world, career);
    squad::daily(world, career);
    club::daily(world, career);
    promises::daily(world, career);
}

fn bids(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let r = career.duties.rules;
    let waiting: Vec<market::Deal> =
        career.market.deals.iter().filter(|d| d.stage == Stage::AwaitingUser && d.from == Some(club) && d.rounds == 0).cloned().collect();
    for d in waiting {
        let Some(p) = world.player(d.player_id).cloned() else { continue };
        let key = matches!(market::role_at(world, club, &p), Role::Star | Role::Key | Role::Regular);
        let buyer = world.club(d.to).map(|c| c.name.clone()).unwrap_or_default();
        if d.kind == market::DealKind::Loan {
            let pct = d.offer.loan_wage_pct;
            let opt = d.offer.option_to_buy.map(|v| format!(", {} option to buy", market::money(v))).unwrap_or_default();
            let offer_desc = format!("loan ({pct}% wages{opt})");
            if key && r.protect_key_players {
                let who = holder_name(world, career, holder(career, Duty::IncomingBids));
                let title = format!("Loan offer for {}: {offer_desc} from {buyer}", d.player_name);
                if !career.duties.proposals.iter().any(|x| x.title == title) {
                    career.duties.next_id += 1;
                    let id = career.duties.next_id;
                    let detail = format!(
                        "{buyer} proposed a {offer_desc} for {}, one of our best eleven. I would turn it down, but it is your call.",
                        d.player_name
                    );
                    career.duties.proposals.push(Proposal {
                        id,
                        duty: Duty::IncomingBids,
                        date: career.date,
                        from: who,
                        title,
                        detail,
                        action: Action::AnswerBid { deal_id: d.id, answer: Answer::Reject, fee: None },
                        advice: false,
                        over_limit: false,
                    });
                }
                continue;
            }
            let loan_listed = career.market.loan_listed.contains(&p.id);
            let min_pct = squad::effective_loan_wage_pct(world, career, Some(&p), loan_listed, true);
            let mode_note = if r.loan_wage_pct.is_none() { " auto" } else { "" };
            let (answer, why) = if pct >= min_pct {
                (Answer::Accept, format!("they cover {pct}% of his wages (meeting our {min_pct}%{mode_note} threshold)"))
            } else {
                (Answer::Reject, format!("they only cover {pct}% of his wages (below our {min_pct}%{mode_note} threshold)"))
            };
            let verb = if answer == Answer::Accept { "Accept" } else { "Reject" };
            let title = format!("{verb} {buyer}'s {offer_desc} for {}", d.player_name);
            let detail = format!("{buyer} proposed a {offer_desc} for {}: {why}.", d.player_name);
            act(world, career, Duty::IncomingBids, title, detail, Action::AnswerBid { deal_id: d.id, answer, fee: None });
            continue;
        }
        let asking = market::asking_price(world, career, &p).max(1);
        let share = d.offer.fee * 100 / asking;
        let fee = market::money(d.offer.fee);
        let binding = d.kind == market::DealKind::Permanent
            && d.offer.installments <= 1
            && market::binding_fee(world, career, &p, d.to).is_some_and(|b| d.offer.fee >= b);
        let (answer, counter, why) = if binding {
            (Answer::Accept, None, "they have met his binding release/buy-back clause, so the club cannot refuse or counter".into())
        } else if key && r.protect_key_players {
            // A key player always comes to the player, whatever the mode.
            let who = holder_name(world, career, holder(career, Duty::IncomingBids));
            let title = format!("Bid for {}: {fee} from {buyer}", d.player_name);
            if !career.duties.proposals.iter().any(|x| x.title == title) {
                career.duties.next_id += 1;
                let id = career.duties.next_id;
                let detail = format!(
                    "{buyer} bid {fee} ({share}% of our {} valuation) for {}, one of our best eleven. I would turn it down, but it is your call.",
                    market::money(asking),
                    d.player_name
                );
                career.duties.proposals.push(Proposal {
                    id,
                    duty: Duty::IncomingBids,
                    date: career.date,
                    from: who,
                    title,
                    detail,
                    action: Action::AnswerBid { deal_id: d.id, answer: Answer::Reject, fee: None },
                    advice: false,
                    over_limit: false,
                });
            }
            continue;
        } else if share >= i64::from(r.bid_accept) {
            (Answer::Accept, None, format!("that is {share}% of our valuation, above your {}% line", r.bid_accept))
        } else if share < i64::from(r.bid_reject) {
            (Answer::Reject, None, format!("that is only {share}% of our valuation, below your {}% line", r.bid_reject))
        } else {
            let ask = asking * i64::from(r.bid_accept) / 100;
            (Answer::Counter, Some(ask), format!("that is {share}% of our valuation, so I would ask for {}", market::money(ask)))
        };
        let verb = match answer {
            Answer::Accept => "Accept",
            Answer::Reject => "Reject",
            Answer::Counter => "Counter",
        };
        let title = format!("{verb} {buyer}'s {fee} bid for {}", d.player_name);
        let detail = format!("{buyer} bid {fee} for {}: {why}.", d.player_name);
        act(world, career, Duty::IncomingBids, title, detail, Action::AnswerBid { deal_id: d.id, answer, fee: counter });
    }
}

/// Sends escalating contract-expiry alerts when `Duty::Renewals` is handled
/// directly by the user (1 Jan, 1 Apr, 15 May, 15 Jun), and schedules a
/// stopping reminder before 30 June if key/regular senior starters are still
/// unrenewed with no open talks.
fn expiry_warnings(world: &World, career: &mut Career) {
    let today = career.date;
    let checkpoint = matches!((today.month, today.day), (1, 1) | (4, 1) | (5, 15) | (6, 15));
    if !checkpoint {
        return;
    }
    let club = career.club_id;
    let cutoff = career.season.rollover;
    let mut starters: Vec<(u8, String)> = Vec::new();
    let mut backups: Vec<(u8, String)> = Vec::new();
    for p in world.squad(club) {
        if p.squad != SquadRole::Senior || p.loan.is_some() {
            continue;
        }
        let Some(c) = &p.contract else { continue };
        if c.expires > cutoff || c.expires < today {
            continue;
        }
        if market::has_pre_contract(career, p.id) {
            continue;
        }
        if career.talk.negotiations.iter().any(|n| n.player == p.id && n.live()) {
            continue;
        }
        let entry = (p.ability, format!("{} ({:?}, {} OVR)", p.person.full_name(), p.position, p.ability));
        if matches!(market::role_at(world, club, p), Role::Backup) {
            backups.push(entry);
        } else {
            starters.push(entry);
        }
    }
    if starters.is_empty() && backups.is_empty() {
        return;
    }
    starters.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    backups.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let urgent = matches!(today.month, 5 | 6);
    let subject = if urgent && !starters.is_empty() {
        format!("Urgent: {} first-team contract(s) expire on 30 June", starters.len())
    } else {
        format!("{} senior contract(s) expiring on 30 June", starters.len() + backups.len())
    };
    let mut parts = Vec::new();
    if !starters.is_empty() {
        let names: Vec<&str> = starters.iter().take(8).map(|x| x.1.as_str()).collect();
        let tail = if starters.len() > 8 { format!(" and {} more", starters.len() - 8) } else { String::new() };
        parts.push(format!("First-team regulars without renewal talks: {}{}.", names.join(", "), tail));
    }
    if !backups.is_empty() {
        let names: Vec<&str> = backups.iter().take(6).map(|x| x.1.as_str()).collect();
        let tail = if backups.len() > 6 { format!(" and {} more", backups.len() - 6) } else { String::new() };
        parts.push(format!("Squad/backup players expiring: {}{}.", names.join(", "), tail));
    }
    parts.push("Open contract talks on the Contracts screen, or delegate Renewals to your staff, before they leave on free transfers on 30 June.".into());
    career.message("Club secretary", &subject, parts.join("\n"));

    // Add a stopping reminder in May/June if key/regular starters are still at risk.
    if urgent && !starters.is_empty() {
        let stop_date = today.add_days(1);
        let reminder = format!(
            "Contract expiry check: {} first-team starter(s) ({}) expire on 30 June",
            starters.len(),
            starters.iter().take(3).map(|x| x.1.as_str()).collect::<Vec<_>>().join(", ")
        );
        let already = career.diary.reminders.iter().any(|r| r.date == stop_date && r.text.starts_with("Contract expiry check:"));
        if !already {
            let _ = super::schedule::add_reminder(career, stop_date, &reminder, true);
        }
    }
}

fn renewals(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let r = career.duties.rules;
    let today = career.date;
    let h = holder(career, Duty::Renewals);
    let skill = competence(world, career, Duty::Renewals, h).unwrap_or(50);
    let due: Vec<Id> = world
        .squad(club)
        .filter(|p| {
            p.squad == SquadRole::Senior
                && p.loan.is_none()
                && p.contract.as_ref().is_some_and(|c| today.days_until(c.expires) <= 183)
                && world.age(&p.person) < u32::from(r.renew_age_limit) + if p.position == crate::model::Position::GK { 3 } else { 0 }
                && !matches!(market::role_at(world, club, p), Role::Backup)
                && career.market.renewal_rounds.get(&p.id).copied().unwrap_or(0) == 0
                && !market::has_pre_contract(career, p.id)
        })
        .map(|p| p.id)
        .collect();
    for id in due {
        if career.duties.proposals.iter().any(|x| matches!(x.action, Action::Renew { player_id, .. } if player_id == id)) {
            continue;
        }
        let Some(p) = world.player(id).cloned() else { continue };
        if career.talk.negotiations.iter().any(|n| n.player == id && n.live()) {
            continue;
        }
        // A good negotiator talks the wage down a little; a poor one gives some away.
        let factor = 1.0 - (f64::from(skill) - 50.0) / 500.0;
        let Ok(mut pkg) = crate::talk::negotiate::renewal_ask(world, career, id, factor) else { continue };
        pkg.years = pkg.years.clamp(1, r.renew_max_years);
        let terms = pkg.terms();
        let current = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0).max(1);
        let rise = (terms.wage_weekly - current) * 100 / current;
        let name = p.person.full_name();
        let who = holder_name(world, career, h);
        if rise > i64::from(r.renew_max_rise) {
            let text = format!(
                "{name} wants {}/wk, a {rise}% rise, above your {}% limit. Left for you on the Squad screen.",
                market::money(terms.wage_weekly),
                r.renew_max_rise
            );
            if !career.duties.log.iter().any(|l| l.duty == Duty::Renewals && l.text == text) {
                if mode(career, Duty::Renewals) != Mode::Quiet {
                    career.message(&who, &format!("{name}'s contract"), text.clone());
                }
                log(career, Duty::Renewals, &who, text);
            }
            continue;
        }
        let cost = crate::talk::negotiate::package_cost(world, career, id, &pkg);
        let title = format!("Renew {name}: {} years at {}/wk", terms.years, market::money(terms.wage_weekly));
        let detail = format!(
            "{name}'s contract ends on {}. The offer: {} (now {}/wk). All in, about {} over the contract.",
            p.contract.as_ref().map(|c| c.expires.to_string()).unwrap_or_default(),
            pkg.summary(),
            market::money(current),
            market::money(cost)
        );
        let wage_weekly = terms.wage_weekly;
        let job = Job::new(Duty::Renewals, title, detail, Action::Renew { player_id: id, terms, package: Some(pkg) }).cost(wage_weekly);
        act_job(world, career, job);
    }
}

fn scouting(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let busy: Vec<Id> = career.recruit.assignments.iter().map(|a| a.scout_id).collect();
    let idle: Vec<(Id, String)> =
        world.club_staff(club).filter(|s| super::scouting::people::is_scout(s) && !busy.contains(&s.id)).map(|s| (s.id, s.person.full_name())).collect();
    if idle.is_empty() {
        return;
    }
    let position = market::squad_need(world, club);
    let budget = market::available_transfer_budget(world, career, club);
    let comp = world.club(club).map(|c| c.competition_id);
    let youth = career.scouting.philosophy == super::scouting::Philosophy::Youth;
    let target = if youth { super::recruit::Target::Prospect } else { career.duties.rules.scout_target };
    let who = holder_name(world, career, holder(career, Duty::Scouting));
    for (i, (scout, name)) in idle.into_iter().enumerate() {
        let focus = match (i, comp) {
            (0, Some(id)) if !youth => Focus::Competition { id },
            (0, _) | (2, _) => Focus::Youth,
            (1, _) => Focus::FreeAgents,
            _ => Focus::Everywhere,
        };
        let brief = Brief { position, min_age: None, max_age: youth.then_some(21), max_value: (budget > 0).then_some(budget), max_wage: None, target };
        let pos = position.map(|p| format!("someone to play {}", super::training::pos_name(p))).unwrap_or_else(|| "players in any position".into());
        let where_ = match &focus {
            Focus::Competition { id } => world.competition(*id).map(|c| c.name.clone()).unwrap_or_default(),
            Focus::FreeAgents => "free agents".into(),
            Focus::Youth => "young players".into(),
            _ => "everywhere".into(),
        };
        let text = match recruit::assign(world, career, scout, focus, brief, Some(3)) {
            Ok(()) => format!("Sent {name} to watch {where_} for three months, looking for {pos}."),
            Err(e) => format!("Could not give {name} an assignment: {e}"),
        };
        if mode(career, Duty::Scouting) == Mode::Tell {
            career.message(&who, "Scouting assignment", text.clone());
        }
        log(career, Duty::Scouting, &who, text);
    }
}

fn sponsorship(world: &mut World, career: &mut Career) {
    let (offers, hires) = commercial::picks(career);
    for id in offers {
        let Some(o) = career.commercial.offers.iter().find(|o| o.id == id).cloned() else { continue };
        let name = career.commercial.sponsor_name(o.sponsor_id);
        let title = format!("Sign {name} as {}", o.slot.title().to_lowercase());
        let detail = format!("{name} offer {} a year for {} seasons. It is the best offer we have for the slot.", market::money(o.annual), o.years);
        act(world, career, Duty::Sponsorship, title, detail, Action::SignSponsor { offer_id: id });
    }
    for id in hires {
        let Some(c) = career.commercial.candidates.iter().find(|c| c.id == id).cloned() else { continue };
        let title = format!("Hire {} as {}", c.person.full_name(), c.role.title().to_lowercase());
        let detail = format!("The job is empty. {} is the strongest candidate (skill {}).", c.person.full_name(), c.skill());
        act(world, career, Duty::Sponsorship, title, detail, Action::HireCommercial { candidate_id: id });
    }
}

fn tickets(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let Some(c) = world.club(club) else { return };
    let capacity = world.stadium(c.stadium_id).map(|s| s.capacity).unwrap_or(0).max(1);
    let base = super::economy::normal_ticket(world, club);
    let today = career.date;
    let fills: Vec<f64> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.home == club && !f.neutral && f.date < today && f.date.days_until(today) <= 35)
        .filter_map(|f| f.result.as_ref().map(|r| f64::from(r.attendance) / f64::from(capacity)))
        .collect();
    if fills.is_empty() {
        return;
    }
    let fill = fills.iter().sum::<f64>() / fills.len() as f64;
    let Some(cs) = career.clubs.get(&club) else { return };
    let price = cs.ticket_price;
    let skill = f64::from(career.commercial.skill(CommercialRole::MarketingManager));
    let target = profile::opt(career, Duty::TicketPrices, "target_fill") as f64 / 100.0;
    // A better marketing manager reads the crowd better and moves further.
    let step = 0.05 + skill / 1000.0;
    let (lo, hi) = ((base * 6 / 10).max(5), (base * 2).min(200));
    let up = ((price as f64 * (1.0 + step)).round() as i64).clamp(lo, hi);
    let down = ((price as f64 * (1.0 - step)).round() as i64).clamp(lo, hi);
    let new = if fill >= (target + 0.05).min(0.99) {
        up
    } else if fill < target - 0.3 {
        down
    } else {
        price
    };
    if new == price {
        return;
    }
    let wrong = if new > price { down } else { up };
    let title = format!("Move the normal ticket from £{price} to £{new}");
    let detail = format!("The ground was {:.0}% full over the last month, against your target of {:.0}%.", fill * 100.0, target * 100.0);
    let job = Job::new(Duty::TicketPrices, title, detail, Action::TicketPrice { price: new }).slip(
        Action::TicketPrice { price: wrong },
        format!("misread the crowds and moved the ticket price the wrong way, to £{wrong}."),
        0,
    );
    act_job(world, career, job);
}

/// Who does a delegated duty, and how well, for the routines below.
fn doer(world: &World, career: &Career, duty: Duty) -> (String, u8) {
    let h = holder(career, duty);
    (holder_name(world, career, h), competence(world, career, duty, h).unwrap_or(50))
}

fn attr(p: &Player, name: &str) -> u32 {
    u32::from(p.attributes.get(name).unwrap_or(0))
}

fn set_pieces(world: &World, career: &mut Career) {
    let club = career.club_id;
    let (who, skill) = doer(world, career, Duty::SetPieces);
    let skill = u32::from(skill);
    let fit = |id: Id| career.players.get(&id).is_none_or(|s| s.injury_days == 0);
    let regulars: Vec<&Player> = world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Senior && fit(p.id) && matches!(market::role_at(world, club, p), Role::Star | Role::Key | Role::Regular))
        .collect();
    if regulars.len() < 3 {
        return;
    }
    // A sharp set-piece coach goes by the set-piece ratings; a weaker one
    // leans on who is the better player overall.
    let score = |p: &Player, own: u32| (own * skill + u32::from(p.ability) * (100 - skill.min(100))) / 100;
    let best = |f: &dyn Fn(&Player) -> u32| regulars.iter().max_by_key(|p| (score(p, f(p)), p.id)).map(|p| p.id);
    let corners = best(&|p| attr(p, "corners").max(attr(p, "crossing").saturating_sub(5)));
    let free_kicks = best(&|p| attr(p, "free_kick_taking"));
    let crosses = best(&|p| (attr(p, "crossing") + attr(p, "corners")) / 2);
    let mut pens: Vec<&&Player> = regulars.iter().filter(|p| p.position != crate::model::Position::GK).collect();
    pens.sort_by_key(|p| (std::cmp::Reverse(score(p, (attr(p, "penalty_taking") * 2 + attr(p, "composure")) / 3)), p.id));
    let order: Vec<Id> = pens.iter().take(3).map(|p| p.id).collect();
    let Some(cs) = career.clubs.get_mut(&club) else { return };
    let t = &mut cs.tactic.takers;
    let before = t.clone();
    t.corners = corners;
    t.corners_left = None;
    t.corners_right = None;
    t.free_kicks = free_kicks;
    t.free_kicks_left = None;
    t.free_kicks_right = None;
    t.free_kicks_indirect = crosses;
    t.penalties = None;
    t.penalty_order = order.clone();
    if *t == before {
        return;
    }
    let name = |id: Option<Id>| id.and_then(|i| world.player(i)).map(|p| p.person.full_name()).unwrap_or_else(|| "-".into());
    let pens = order.iter().map(|i| name(Some(*i))).collect::<Vec<_>>().join(", ");
    let text =
        format!("Set-piece takers: corners {}, direct free kicks {}, crossed free kicks {}, penalties {pens}.", name(corners), name(free_kicks), name(crosses));
    career.message(&who, "Set-piece takers", format!("{text}\n\nYou can change them on the Tactics screen; I will look again next week."));
    log(career, Duty::SetPieces, &who, text);
}

fn opposition(world: &World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let Some(f) = career
        .season
        .fixtures
        .iter()
        .find(|f| f.result.is_none() && (f.home == club || f.away == club) && today.days_until(f.date) == 2 && !career.duties.briefed.contains(&f.id))
        .cloned()
    else {
        return;
    };
    career.duties.briefed.push(f.id);
    if career.duties.briefed.len() > 60 {
        career.duties.briefed.remove(0);
    }
    let opp = if f.home == club { f.away } else { f.home };
    let Some(them) = world.club(opp) else { return };
    let (who, skill) = doer(world, career, Duty::OppositionReports);
    let mut played: Vec<_> = career.season.fixtures.iter().filter(|x| x.result.is_some() && (x.home == opp || x.away == opp)).collect();
    played.sort_by_key(|x| x.date);
    let last: Vec<_> = played.iter().rev().take(5).rev().collect();
    let (mut form, mut scored, mut conceded) = (String::new(), 0u32, 0u32);
    for x in &last {
        let r = x.result.as_ref().unwrap();
        let (gf, ga) = if x.home == opp { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
        scored += u32::from(gf);
        conceded += u32::from(ga);
        form.push(match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => 'W',
            std::cmp::Ordering::Less => 'L',
            std::cmp::Ordering::Equal => 'D',
        });
    }
    let venue = if f.neutral {
        "on neutral ground"
    } else if f.home == club {
        "at home"
    } else {
        "away"
    };
    let mut lines = vec![format!("We play {} {venue} on {} ({}).", them.name, f.date, f.round_name)];
    if last.is_empty() {
        lines.push("They have not played yet this season, so there is little to go on.".into());
    } else {
        lines.push(format!("Their last {} games: {form}, {scored} scored and {conceded} conceded.", last.len()));
    }
    if skill >= 45 {
        if let Some(shape) = career.clubs.get(&opp).map(|c| c.tactic.formation.clone()) {
            lines.push(format!("They usually line up {shape}."));
        }
    }
    if skill >= 55 {
        // The danger man: their top scorer this season, else their best player.
        let mut goals: BTreeMap<Id, u32> = BTreeMap::new();
        for x in &played {
            let r = x.result.as_ref().unwrap();
            let side = u8::from(x.away == opp);
            for g in r.goals.iter().filter(|g| g.team == side) {
                *goals.entry(g.player).or_insert(0) += 1;
            }
        }
        let top =
            goals.iter().filter(|(id, _)| world.player(**id).is_some_and(|p| p.club_id == Some(opp))).max_by_key(|(id, n)| (**n, std::cmp::Reverse(**id)));
        match top {
            Some((id, n)) if *n >= 2 => {
                let p = world.player(*id).unwrap();
                lines.push(format!("The one to stop is {}: {n} goals this season.", p.person.full_name()));
            }
            _ => {
                if let Some(p) = world.squad(opp).filter(|p| p.squad == SquadRole::Senior).max_by_key(|p| (p.ability, p.id)) {
                    lines.push(format!("Their best player is {} ({}).", p.person.full_name(), super::training::pos_name(p.position)));
                }
            }
        }
    }
    if skill >= 65 {
        let ours = market::first_eleven_level(world, club);
        let theirs = market::first_eleven_level(world, opp);
        let gap = theirs - ours;
        lines.push(
            if gap > 4.0 {
                "On paper they are stronger than us, so stay compact and pick our moments."
            } else if gap < -4.0 {
                "On paper we are the stronger side; they will likely sit deep and wait for mistakes."
            } else {
                "On paper it is an even game."
            }
            .into(),
        );
    }
    let text = lines.join(" ");
    career.message(&who, &format!("Opposition report: {}", them.name), text.clone());
    log(career, Duty::OppositionReports, &who, format!("Briefed you on {}.", them.name));
}

fn workload(world: &World, career: &mut Career) {
    use super::training::PlayerLoad;
    let club = career.club_id;
    let (who, skill) = doer(world, career, Duty::Workload);
    // A good sports scientist steps in earlier: players who finished a match
    // or came back from injury short of full condition, and anyone whose
    // workload has jumped.
    let shift = (f32::from(skill) - 50.0) / 1000.0;
    let (tired, spike) = (0.86 + shift, 1.5 - shift * 2.5);
    let ids: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    let mut eased = Vec::new();
    let mut back = Vec::new();
    for id in ids {
        let Some(state) = career.players.get(&id) else { continue };
        let (cond, injured) = (state.condition, state.injury_days > 0);
        let Some(t) = career.training.players.get_mut(&id) else { continue };
        let ratio = if t.chronic > 0.05 { t.acute / t.chronic } else { 1.0 };
        let mine = career.duties.rested.contains(&id);
        if !injured && (cond < tired || ratio > spike) && matches!(t.load, PlayerLoad::Normal | PlayerLoad::Extra) {
            t.load = if cond < 0.72 { PlayerLoad::Rest } else { PlayerLoad::Light };
            career.duties.rested.push(id);
            eased.push(id);
        } else if mine && cond >= 0.95 && ratio < 1.25 {
            if matches!(t.load, PlayerLoad::Rest | PlayerLoad::Light) {
                t.load = PlayerLoad::Normal;
            }
            career.duties.rested.retain(|x| *x != id);
            back.push(id);
        }
    }
    let names = |v: &[Id]| v.iter().filter_map(|i| world.player(*i)).map(|p| p.person.full_name()).collect::<Vec<_>>().join(", ");
    if !eased.is_empty() {
        log(career, Duty::Workload, &who, format!("Eased the training of {}: tired or their workload jumped.", names(&eased)));
    }
    if !back.is_empty() {
        log(career, Duty::Workload, &who, format!("Back to normal training: {}.", names(&back)));
    }
}

fn injuries(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let (_, skill) = doer(world, career, Duty::InjuryTreatment);
    // A sharp physio sends players on earlier; a weaker one waits for the long ones.
    let threshold: u16 = if skill >= 60 {
        14
    } else if skill >= 45 {
        21
    } else {
        35
    };
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    if balance <= 0 {
        return;
    }
    let cases: Vec<(Id, u16)> = career
        .extra
        .medical
        .open
        .iter()
        .filter(|(_, i)| i.treatment == super::extra::medical::Treatment::Physio)
        .filter_map(|(id, _)| career.players.get(id).map(|s| (*id, s.injury_days)))
        .filter(|(id, days)| *days >= threshold && world.player(*id).is_some_and(|p| p.club_id == Some(club)))
        .collect();
    for (id, days) in cases {
        let Some(p) = world.player(id) else { continue };
        let name = p.person.full_name();
        let title = format!("Send {name} to a specialist");
        let detail = format!("{name} is out for another {days} days. An outside specialist costs money but gets him back about a fifth sooner.");
        act(world, career, Duty::InjuryTreatment, title, detail, Action::Treat { player_id: id });
    }
}

fn promotions(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let (_, skill) = doer(world, career, Duty::YouthPromotion);
    let level = market::first_eleven_level(world, club);
    // A good head of youth spots who is ready; a weak one waits for the obvious.
    let margin = 14.0 - (f64::from(skill) - 50.0) / 8.0;
    let today = career.date;
    let mut ready: Vec<&Player> = world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Youth && p.person.birth_date.age_on(today) >= 17 && f64::from(p.ability) >= level - margin)
        .collect();
    ready.sort_by_key(|p| (std::cmp::Reverse(p.ability), p.id));
    let picks: Vec<(Id, String, u8, u32)> =
        ready.into_iter().take(2).map(|p| (p.id, p.person.full_name(), p.ability, p.person.birth_date.age_on(today))).collect();
    for (id, name, ability, age) in picks {
        let title = format!("Promote {name} to the senior squad");
        let detail = format!("{name} ({age}) is ready for senior football: ability {ability} against {level:.0} for our first eleven. He would sign a first professional contract.");
        act(world, career, Duty::YouthPromotion, title, detail, Action::Promote { player_id: id });
    }
}

fn loans(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let picks: Vec<(Id, String, u32)> = world
        .squad(club)
        .filter(|p| {
            p.squad == SquadRole::Senior
                && p.loan.is_none()
                && p.person.birth_date.age_on(today) <= 21
                && matches!(market::role_at(world, club, p), Role::Backup | Role::Prospect)
                && !career.market.loan_listed.contains(&p.id)
        })
        .map(|p| (p.id, p.person.full_name(), p.person.birth_date.age_on(today)))
        .take(3)
        .collect();
    for (id, name, age) in picks {
        let title = format!("Make {name} available for loan");
        let detail = format!("{name} ({age}) is not getting games here. A season on loan would do him more good than the bench.");
        act(world, career, Duty::LoanListing, title, detail, Action::LoanList { player_id: id });
    }
}

fn hiring(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let Some(rep) = world.club(club).map(|c| c.reputation) else { return };
    let room = market::wage_room(world, club);
    let cap = profile::spend(world, career, Duty::StaffHiring);
    let me = match career.seat.person {
        Some(super::roles::PersonSeat::Staff { id, .. }) => Some(id),
        _ => None,
    };
    let mut over_limit_fallback: Option<(StaffRole, usize, usize, Id, String, u8, i64)> = None;
    for (role, want) in crate::worldgen::staff_plan(world, club) {
        if role == StaffRole::Manager || !role.is_backroom() || want == 0 {
            continue;
        }
        let have = world.club_staff(club).filter(|s| s.role == role).count();
        if have >= want
            || career
                .duties
                .proposals
                .iter()
                .any(|p| matches!(&p.action, Action::HireStaff { staff_id, .. } if world.staff.iter().any(|s| s.id == *staff_id && s.role == role)))
        {
            continue;
        }
        let badge_counts = super::extra::staffroom::is_coaching_role(role);
        let score = |s: &Staff| {
            let rating = u16::from(recruit::role_rating(role, &s.attributes));
            let badge_edge = if badge_counts { u16::from(s.profile.badge.level()) * 2 } else { 0 };
            (rating + badge_edge, std::cmp::Reverse(s.id))
        };
        let eligible: Vec<(&Staff, i64)> = world
            .staff
            .iter()
            .filter(|s| s.club_id.is_none() && s.role == role && Some(s.id) != me && i32::from(s.reputation) <= i32::from(rep) + 25)
            .map(|s| (s, recruit::staff_demand(world, club, s)))
            .filter(|(_, wage)| *wage <= room)
            .collect();
        // Prefer the best candidate within the user's weekly wage cap before escalating an over-limit proposal.
        let within_cap = eligible
            .iter()
            .copied()
            .filter(|(_, wage)| cap.is_none_or(|limit| *wage <= limit))
            .max_by_key(|(s, _)| score(s))
            .map(|(s, wage)| (s.id, s.person.full_name(), recruit::role_rating(role, &s.attributes), wage));
        if let Some((id, name, rating, wage)) = within_cap {
            let job_name = role.title().to_lowercase();
            let title = format!("Hire {name} as {job_name}");
            let detail = format!(
                "We have {have} {job_name} where a club like ours keeps {want}. {name} is the best one free (rating {rating}) and would join for {} a week on a two-year deal.",
                market::money(wage)
            );
            let job = Job::new(Duty::StaffHiring, title, detail, Action::HireStaff { staff_id: id, wage, years: 2 }).cost(wage);
            act_job(world, career, job);
            // One appointment a week is plenty.
            return;
        }
        if over_limit_fallback.is_none() {
            if let Some((s, wage)) = eligible.into_iter().max_by_key(|(s, _)| score(s)) {
                over_limit_fallback = Some((role, have, want, s.id, s.person.full_name(), recruit::role_rating(role, &s.attributes), wage));
            }
        }
    }
    if let Some((role, have, want, id, name, rating, wage)) = over_limit_fallback {
        let job_name = role.title().to_lowercase();
        let title = format!("Hire {name} as {job_name}");
        let detail = format!(
            "We have {have} {job_name} where a club like ours keeps {want}. {name} is the best one free (rating {rating}) and would join for {} a week on a two-year deal.",
            market::money(wage)
        );
        let job = Job::new(Duty::StaffHiring, title, detail, Action::HireStaff { staff_id: id, wage, years: 2 }).cost(wage);
        act_job(world, career, job);
    }
}

// ------------------------------------------------------------------ views

#[derive(Debug, Clone, Serialize)]
pub struct CandidateView {
    pub holder: Holder,
    pub name: String,
    pub role: String,
    /// None for the player or the board.
    pub competence: Option<u8>,
    /// Duties this person holds now.
    pub load: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DutyView {
    pub duty: Duty,
    pub title: String,
    pub detail: String,
    pub seat: SeatKind,
    pub editable: bool,
    /// Why it cannot be changed, when it cannot.
    pub locked: Option<String>,
    pub holder: Holder,
    pub holder_name: String,
    pub holder_role: String,
    pub competence: Option<u8>,
    pub mode: Mode,
    pub has_modes: bool,
    pub candidates: Vec<CandidateView>,
    pub pending: usize,
    /// The specialist job made for this duty, if there is one.
    pub specialist: Option<String>,
    /// Whether the club employs that specialist.
    pub has_specialist: bool,
    /// "decide", "setting", "live" or "report".
    pub kind: String,
    pub limits: Limits,
    pub options: Vec<Opt>,
    pub spends: bool,
    pub spend_label: String,
    /// The limit used when none is set.
    pub spend_default: Option<i64>,
    pub risky: bool,
    pub risk_help: String,
    /// Chance of a mistake when the holder acts alone, in percent.
    pub mistake_chance: Option<f32>,
    /// The holder's trust, when a member of staff holds it.
    pub trust: Option<i32>,
    /// What happened lately on this duty, newest first.
    pub recent: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AreaView {
    pub area: Area,
    pub title: String,
    pub duties: Vec<DutyView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PersonLoad {
    pub holder: Holder,
    pub name: String,
    pub role: String,
    pub duties: Vec<String>,
    /// Holds more than is comfortable.
    pub stretched: bool,
    pub trust: Option<i32>,
    pub trust_word: Option<String>,
    pub good: u32,
    pub mistakes: u32,
    /// Average competence over the duties they hold.
    pub competence: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProposalView {
    pub id: u32,
    pub duty: Duty,
    pub duty_title: String,
    pub date: Date,
    pub from: String,
    pub title: String,
    pub detail: String,
    /// Days until it lapses.
    pub days_left: i64,
    pub advice: bool,
    pub over_limit: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DutiesView {
    pub areas: Vec<AreaView>,
    pub people: Vec<PersonLoad>,
    pub proposals: Vec<ProposalView>,
    pub log: Vec<LogEntryView>,
    pub rules: Guardrails,
    pub rules_editable: bool,
    /// Duties the player can set at all.
    pub settable: usize,
    pub comfortable_load: usize,
    /// Duties handed to someone else (of those the player sets).
    pub delegated: usize,
    pub mistakes: Vec<MistakeView>,
    /// Mistakes in the last 30 days.
    pub recent_mistakes: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct MistakeView {
    pub date: Date,
    pub duty: Duty,
    pub duty_title: String,
    pub who: String,
    pub text: String,
    pub cost: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogEntryView {
    pub date: Date,
    pub duty: Duty,
    pub duty_title: String,
    pub who: String,
    pub text: String,
}

pub fn view(world: &World, career: &Career) -> DutiesView {
    let loads = loads(career);
    let candidate = |duty: Duty, h: Holder| CandidateView {
        holder: h,
        name: holder_name(world, career, h),
        role: holder_role(world, h),
        competence: competence(world, career, duty, h),
        load: match h {
            Holder::Staff { id } => loads.get(&id).copied().unwrap_or(0),
            _ => career.duties.assigned.values().filter(|a| a.holder == h).count(),
        },
    };
    let areas = Area::ALL
        .iter()
        .map(|&area| AreaView {
            area,
            title: area.title().into(),
            duties: Duty::ALL
                .iter()
                .filter(|d| d.area() == area)
                .map(|&duty| {
                    let h = holder(career, duty);
                    let editable = sets(career, duty);
                    DutyView {
                        duty,
                        title: duty.title().into(),
                        detail: duty.detail().into(),
                        seat: duty.seat(),
                        editable,
                        locked: (!editable).then(|| locked_reason(world, career, duty)),
                        holder: h,
                        holder_name: holder_name(world, career, h),
                        holder_role: holder_role(world, h),
                        competence: competence(world, career, duty, h),
                        mode: mode(career, duty),
                        has_modes: duty.modes(),
                        candidates: if editable { candidates(world, career, duty).into_iter().map(|c| candidate(duty, c)).collect() } else { vec![] },
                        pending: career.duties.proposals.iter().filter(|p| p.duty == duty).count(),
                        specialist: duty.specialist().map(|r| r.title().to_string()),
                        has_specialist: duty.specialist().is_some_and(|r| world.club_staff(career.club_id).any(|s| s.role == r)),
                        kind: duty.kind().into(),
                        limits: career.duties.assigned.get(&duty).map(|a| a.limits.clone()).unwrap_or_default(),
                        options: profile::options(duty),
                        spends: profile::spends(duty),
                        spend_label: profile::spend_label(duty).into(),
                        spend_default: profile::default_spend(world, career, duty).filter(|_| profile::spends(duty)),
                        risky: profile::risky(duty),
                        risk_help: profile::risk_help(duty).into(),
                        mistake_chance: competence(world, career, duty, h)
                            .filter(|_| matches!(h, Holder::Staff { .. } | Holder::Commercial))
                            .map(|c| (profile::mistake_chance(career, duty, c, h) * 1000.0).round() as f32 / 10.0),
                        trust: match h {
                            Holder::Staff { id } => Some(profile::trust(career, id).score),
                            _ => None,
                        },
                        recent: career.duties.log.iter().rev().filter(|l| l.duty == duty).take(4).map(|l| format!("{}: {}", l.date, l.text)).collect(),
                    }
                })
                .collect(),
        })
        .collect();
    let mut people: Vec<PersonLoad> = Vec::new();
    for duty in Duty::ALL {
        let h = holder(career, duty);
        if h == Holder::Board {
            continue;
        }
        match people.iter_mut().find(|p| p.holder == h) {
            Some(p) => p.duties.push(duty.title().into()),
            None => {
                let t = match h {
                    Holder::Staff { id } => Some(profile::trust(career, id)),
                    _ => None,
                };
                people.push(PersonLoad {
                    holder: h,
                    name: holder_name(world, career, h),
                    role: holder_role(world, h),
                    duties: vec![duty.title().into()],
                    stretched: false,
                    trust: t.as_ref().map(|t| t.score),
                    trust_word: t.as_ref().map(|t| profile::trust_word(t.score).to_string()),
                    good: t.as_ref().map(|t| t.good).unwrap_or(0),
                    mistakes: t.as_ref().map(|t| t.mistakes).unwrap_or(0),
                    competence: None,
                })
            }
        }
    }
    for p in &mut people {
        p.stretched = matches!(p.holder, Holder::Staff { .. }) && p.duties.len() > COMFORTABLE_LOAD();
        let held: Vec<u8> = Duty::ALL.iter().filter(|d| holder(career, **d) == p.holder).filter_map(|d| competence(world, career, *d, p.holder)).collect();
        p.competence = (!held.is_empty()).then(|| (held.iter().map(|&x| u32::from(x)).sum::<u32>() / held.len() as u32) as u8);
    }
    // Staff first, then the player, the commercial department and the board.
    people.sort_by_key(|p| (!matches!(p.holder, Holder::Staff { .. }), std::cmp::Reverse(p.duties.len())));
    let today = career.date;
    DutiesView {
        areas,
        people,
        proposals: career
            .duties
            .proposals
            .iter()
            .map(|p| ProposalView {
                id: p.id,
                duty: p.duty,
                duty_title: p.duty.title().into(),
                date: p.date,
                from: p.from.clone(),
                title: p.title.clone(),
                detail: p.detail.clone(),
                days_left: ((if p.advice { SUGGESTION_DAYS() } else { PROPOSAL_DAYS() }) - p.date.days_until(today)).max(0),
                advice: p.advice,
                over_limit: p.over_limit,
            })
            .collect(),
        log: career
            .duties
            .log
            .iter()
            .rev()
            .take(60)
            .map(|l| LogEntryView { date: l.date, duty: l.duty, duty_title: l.duty.title().into(), who: l.who.clone(), text: l.text.clone() })
            .collect(),
        rules: career.duties.rules,
        rules_editable: career.seat.trades() && !career.sacked,
        settable: Duty::ALL.iter().filter(|d| sets(career, **d)).count(),
        comfortable_load: COMFORTABLE_LOAD(),
        delegated: Duty::ALL.iter().filter(|d| delegated(career, **d)).count(),
        mistakes: career
            .duties
            .mistakes
            .iter()
            .rev()
            .take(30)
            .map(|m| MistakeView { date: m.date, duty: m.duty, duty_title: m.duty.title().into(), who: m.who.clone(), text: m.text.clone(), cost: m.cost })
            .collect(),
        recent_mistakes: career.duties.mistakes.iter().filter(|m| m.date.days_until(today) <= 30).count(),
    }
}

/// Proposals waiting for the player, for the menu badge (suggestions
/// do not count: they need nothing).
pub fn waiting(career: &Career) -> usize {
    career.duties.proposals.iter().filter(|p| !p.advice).count()
}
