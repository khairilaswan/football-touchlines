//! Training: the weekly plan, the three units, individual programmes,
//! workload and the weekly growth of every player in the world.
//!
//! Every club's players grow (or decline) a little each week instead of in
//! one jump at the end of the season. AI clubs train on the standard plan,
//! which is the neutral reference: it gives the same expected growth as the
//! old yearly step. The player's own club trains on the plan they set, and
//! everything it does is visible: the load of each session, each player's
//! workload and injury risk, the progress towards the next attribute point,
//! and a weekly report of what changed.
//!
//! Design notes (what managers like and dislike about training in other
//! management games, and what FSW does instead):
//! - Injuries that seem random and come in clusters: here a training injury
//!   only happens when a player is overloaded (a workload spike, a tired
//!   body, or extra or hard training), and the risk is shown before it bites.
//! - Staff who quietly change the schedule: the assistant only runs training
//!   when the manager hands it over, and every change it makes is reported.
//! - No idea if training works: each player shows progress bars to the next
//!   point and a weekly list of gains and losses.
//! - Fiddly week-by-week calendars: one weekly plan, with plain rules for
//!   match days (ease off the day before, recover the day after) that the
//!   manager can switch off.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::matchsim::{Drill, MatchOutcome, TeamSheet};
use crate::model::{Attributes, DevelopmentCurve, Id, Player, Position, SquadRole, StaffRole, World};
use crate::rng::Rng;
use crate::tactics::roles::default_role;
use crate::tactics::Role;
use crate::worldgen::{ability_for, market_value_with_rep};

use super::Career;

pub const DAYS: usize = 7;
pub const SLOTS: usize = 3;
/// Thirteen 1-hour stackable modules per day: 09:00–11:00 (Morning), 12:00–13:00 (Midday Free & Easy),
/// 14:00–17:00 (Afternoon), and 18:00–21:00 (Extra hours).
pub const HOURLY_SLOTS: usize = 13;
pub const HOUR_STARTS: [u16; HOURLY_SLOTS] = [
    9 * 60,
    10 * 60,
    11 * 60,
    12 * 60,
    13 * 60,
    14 * 60,
    15 * 60,
    16 * 60,
    17 * 60,
    18 * 60,
    19 * 60,
    20 * 60,
    21 * 60,
];
/// Weekly reports kept for the report tab.
const REPORTS_KEPT: usize = 12;
const PHYSICAL: [&str; 7] = ["pace", "acceleration", "stamina", "strength", "agility", "jumping", "balance"];
const MENTAL: [&str; 12] = [
    "vision",
    "decisions",
    "composure",
    "positioning",
    "off_ball",
    "work_rate",
    "aggression",
    "bravery",
    "leadership",
    "concentration",
    "anticipation",
    "flair",
];
crate::knobs! {
    KNOBS in "training", group "training", section "Load and drills";
    /// Load of a full match, per 90 minutes.
    MATCH_LOAD: f32 = 4.0;
    /// Condition lost per point of load above the standard plan's daily load.
    FATIGUE_PER_LOAD: f32 = 0.035;
    /// Extra daily condition cost from a Hard intensity session or Extra individual load.
    HARD_CONDITION_COST: f32 = 0.035;
    EXTRA_CONDITION_COST: f32 = 0.015;
}

/// Daily training: sharpness, condition and what matches teach.
pub mod day {
    crate::knobs! {
        KNOBS in "training.day", group "training", section "Sharpness and condition";
        /// Match sharpness lost every day, and gained from a Match practice session.
        pub SHARPNESS_LOSS: f32 = 0.012;
        pub SHARPNESS_PRACTICE: f32 = 0.03;
        /// Sharpness gained from a full 90 minutes (less for fewer minutes).
        pub SHARPNESS_MATCH: f32 = 0.25;
        /// Condition a Recovery session gives back.
        pub RECOVERY_BONUS: f32 = 0.03;
        /// Daily fitness recovered overnight before natural fitness adds to it.
        pub DAILY_RECOVERY_BASE: f32 = 0.06 => [0.0, 0.3];
        /// Extra daily fitness recovered overnight per point of natural fitness (0 to 1).
        pub DAILY_RECOVERY_NF: f32 = 0.07 => [0.0, 0.3];
        /// Training never takes condition below this.
        pub MIN_CONDITION: f32 = 0.2;
        /// Days out for an overload injury in training (from, to).
        pub INJURY_DAYS: (u32, u32) = (3, 21);
        /// Learning a full match gives decisions, composure, teamwork and concentration.
        pub MATCH_LEARNING: f32 = 0.5;
        /// Each match adds this formation familiarity and drill level; a win adds cohesion.
        pub MATCH_FAMILIARITY: f32 = 0.03;
        pub MATCH_DRILL: f32 = 0.01;
        pub WIN_COHESION: f32 = 0.01;
    }
}

/// Jadedness: tiredness that builds over months of matches and heavy
/// training, and clears faster on light or rest days. Hidden: the squad
/// sees it as a Tiring or Jaded tag, the fitness staff's warnings and what
/// the player says.
pub mod jaded {
    crate::knobs! {
        KNOBS in "training.jaded", group "training", section "Jadedness";
        /// Jadedness added by a full 90 minutes (less for fewer minutes).
        pub PER_MATCH: f32 = 0.05;
        /// Matches this many days or fewer after his last one count extra.
        pub CONGESTED_DAYS: i64 = 3;
        pub CONGESTED_EXTRA: f32 = 0.5;
        /// Jadedness added by a Hard training day and by Extra individual work.
        pub HARD_DAY: f32 = 0.014;
        pub EXTRA_LOAD_DAY: f32 = 0.007;
        /// Jadedness lost each day, and multipliers on Light days and Rest/Recovery days.
        pub DAILY_LOSS: f32 = 0.006;
        pub LIGHT_FACTOR: f32 = 1.6;
        pub REST_FACTOR: f32 = 3.0;
        /// From these levels a player is tiring, then jaded.
        pub TIRING_FROM: f32 = 0.45;
        pub JADED_FROM: f32 = 0.65;
        /// Above TIRING_FROM: match attributes (stamina, work rate, acceleration, decisions) drop up to this share at full jadedness.
        pub MATCH_PENALTY: f32 = 0.07;
        /// Above TIRING_FROM: daily condition recovery is cut by up to this share.
        pub RECOVERY_CUT: f32 = 0.4;
        /// Extra training injury risk at full jadedness.
        pub INJURY_WEIGHT: f32 = 1.5;
        /// Jadedness kept over the summer break.
        pub SUMMER_KEEP: f32 = 0.1;
    }
}

/// A player's jadedness in words, for the squad screens.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Freshness {
    Fresh,
    Tiring,
    Jaded,
}

impl Freshness {
    pub fn of(level: f32) -> Freshness {
        if level >= jaded::JADED_FROM() {
            Freshness::Jaded
        } else if level >= jaded::TIRING_FROM() {
            Freshness::Tiring
        } else {
            Freshness::Fresh
        }
    }
}

/// How much of the way from tiring to fully jaded a player is (0 to 1).
fn jaded_excess(level: f32) -> f32 {
    let from = jaded::TIRING_FROM();
    ((level - from) / (1.0 - from).max(0.01)).clamp(0.0, 1.0)
}

/// Public helper for how far from tiring to fully jaded a player is (0 to 1).
pub fn jaded_excess_of(level: f32) -> f32 {
    jaded_excess(level)
}

/// A player's current jadedness (0 fresh to 1 jaded), whether at the user's
/// club or an AI club.
pub fn player_jaded(career: &Career, id: Id) -> f32 {
    if career.seat.at_club() && !career.sacked {
        if let Some(pt) = career.training.players.get(&id) {
            return pt.jaded;
        }
    }
    career.players.get(&id).map(|s| s.jaded).unwrap_or(0.0)
}

/// A player's current match sharpness (0 to 1), whether at the user's club or
/// an AI club.
pub fn player_sharpness(career: &Career, id: Id) -> f32 {
    if career.seat.at_club() && !career.sacked {
        if let Some(pt) = career.training.players.get(&id) {
            return pt.sharpness;
        }
    }
    career.players.get(&id).map(|s| s.sharpness).unwrap_or(0.85)
}

/// How training shows on match day (your club; AI clubs work it out from
/// their coaching).
pub mod matchday {
    crate::knobs! {
        KNOBS in "training.matchday", group "training", section "Match-day effects";
        /// Formation familiarity below FAMILIAR_FROM costs positioning, teamwork, off the ball and decisions, up to FAMILIAR_PENALTY.
        pub FAMILIAR_FROM: f32 = 0.85;
        pub FAMILIAR_PENALTY: f32 = 0.08;
        /// Role familiarity below ROLE_FROM costs positioning, decisions and off the ball, up to ROLE_PENALTY.
        pub ROLE_FROM: f32 = 0.8;
        pub ROLE_PENALTY: f32 = 0.06;
        /// Sharpness below SHARP_FROM costs composure, decisions, first touch, finishing and passing, up to SHARP_PENALTY.
        pub SHARP_FROM: f32 = 0.75;
        pub SHARP_PENALTY: f32 = 0.08;
        /// Cohesion below COHESION_FROM costs teamwork, up to COHESION_PENALTY.
        pub COHESION_FROM: f32 = 0.5;
        pub COHESION_PENALTY: f32 = 0.05;
        /// Set-piece attributes gained from two, or three or more, recent set-piece sessions.
        pub SET_PIECE_TWO: u8 = 3;
        pub SET_PIECE_MORE: u8 = 4;
        /// Concentration from an opponent review yesterday or today.
        pub REVIEW_CONCENTRATION: u8 = 3;
        /// Kick-off condition and sharpness lost for each Hard training day in the two days before a match.
        pub HARD_PRE_MATCH_COND: f32 = 0.035;
        pub HARD_PRE_MATCH_SHARP: f32 = 0.04;
    }
}

// ---------------------------------------------------------------- sessions

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Session {
    Rest,
    Recovery,
    Endurance,
    Power,
    Speed,
    BallMastery,
    Finishing,
    Defending,
    AttackingPlay,
    Shape,
    GameReading,
    SetPieces,
    MatchPractice,
    OpponentReview,
    TeamBonding,
    /// Movement and patterns with the ball.
    AttackingShape,
    /// Holding the shape without the ball.
    DefensiveShape,
    /// When and how to press, together.
    PressingDrills,
    /// Playing out from the back.
    BuildUpPlay,
    /// The seconds after winning or losing the ball.
    Transitions,
    /// Midday free & easy block (lunch, recovery, physio checks & 1-on-1 talks).
    FreeEasy,
    /// Post-match video debrief meeting (+1MD).
    PostMatchReview,
    /// Opponent scouting & tactical game-plan meeting (-2/-1MD).
    GamePlanMeeting,
    /// Squad dressing-room check-in meeting.
    SquadMeeting,
    /// Coaching, medical & analyst staff briefing.
    StaffBriefing,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Fitness,
    Technical,
    Tactical,
    Goalkeeping,
}

impl Category {
    pub const ALL: [Category; 4] = [Category::Fitness, Category::Technical, Category::Tactical, Category::Goalkeeping];

    pub fn name(self) -> &'static str {
        match self {
            Category::Fitness => "Fitness",
            Category::Technical => "Ball work",
            Category::Tactical => "Tactical",
            Category::Goalkeeping => "Goalkeeping",
        }
    }
}

/// The three training groups.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Keepers,
    BackLine,
    FrontLine,
}

impl Unit {
    pub const ALL: [Unit; 3] = [Unit::Keepers, Unit::BackLine, Unit::FrontLine];

    pub fn for_position(p: Position) -> Unit {
        match p {
            Position::GK => Unit::Keepers,
            Position::LB | Position::CB | Position::RB | Position::DM => Unit::BackLine,
            _ => Unit::FrontLine,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Unit::Keepers => "Keepers",
            Unit::BackLine => "Back line",
            Unit::FrontLine => "Front line",
        }
    }
}

impl Session {
    pub const ALL: [Session; 25] = [
        Session::Rest,
        Session::FreeEasy,
        Session::Recovery,
        Session::Endurance,
        Session::Power,
        Session::Speed,
        Session::BallMastery,
        Session::Finishing,
        Session::Defending,
        Session::AttackingPlay,
        Session::Shape,
        Session::GameReading,
        Session::SetPieces,
        Session::MatchPractice,
        Session::OpponentReview,
        Session::TeamBonding,
        Session::AttackingShape,
        Session::DefensiveShape,
        Session::PressingDrills,
        Session::BuildUpPlay,
        Session::Transitions,
        Session::PostMatchReview,
        Session::GamePlanMeeting,
        Session::SquadMeeting,
        Session::StaffBriefing,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Session::Rest => "Rest",
            Session::FreeEasy => "Free & easy",
            Session::Recovery => "Recovery",
            Session::Endurance => "Endurance",
            Session::Power => "Power",
            Session::Speed => "Speed",
            Session::BallMastery => "Ball mastery",
            Session::Finishing => "Finishing",
            Session::Defending => "Defending",
            Session::AttackingPlay => "Attacking play",
            Session::Shape => "Team shape",
            Session::GameReading => "Game reading",
            Session::SetPieces => "Set pieces",
            Session::MatchPractice => "Practice match",
            Session::OpponentReview => "Opponent review",
            Session::TeamBonding => "Team bonding",
            Session::AttackingShape => "Attacking movement",
            Session::DefensiveShape => "Defensive shape",
            Session::PressingDrills => "Pressing drills",
            Session::BuildUpPlay => "Build-up play",
            Session::Transitions => "Transitions",
            Session::PostMatchReview => "Post-match review",
            Session::GamePlanMeeting => "Opponent & game plan",
            Session::SquadMeeting => "Squad meeting",
            Session::StaffBriefing => "Staff briefing",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Session::Rest => "No training. Players recover at the normal rate.",
            Session::FreeEasy => "Lunch, rest, physio checks and 1-on-1 conversations at the training ground.",
            Session::Recovery => "Pool, stretching and massage. Restores condition faster than rest.",
            Session::Endurance => "Long runs and intervals. Builds stamina and work rate, and tires players.",
            Session::Power => "Gym and contact work. Builds strength, jumping and balance.",
            Session::Speed => "Sprints and agility ladders. Builds pace, acceleration and agility. Hard on the legs.",
            Session::BallMastery => "Touch, passing and close control, drilled by unit.",
            Session::Finishing => "Shooting for the front line, heading for the back line, shot-stopping for keepers.",
            Session::Defending => "Tackling, marking and positioning; keepers work on positioning and crosses.",
            Session::AttackingPlay => "Movement, crossing and final passes; keepers work on distribution.",
            Session::Shape => "Walk-throughs of the team's formation. Raises tactical familiarity.",
            Session::GameReading => "Video and scenario work. Builds decisions, composure and concentration.",
            Session::SetPieces => "Corners and free kicks. Two or more in a week drill the team for the next match.",
            Session::MatchPractice => "Eleven against eleven. Keeps match sharpness and familiarity up. The heaviest session.",
            Session::OpponentReview => "Study of the next opponent. On the day before or of a match, the team is better prepared.",
            Session::TeamBonding => "A light social session. Lifts squad cohesion.",
            Session::AttackingShape => "Runs, rotations and patterns with the ball. Drills the team's play in possession.",
            Session::DefensiveShape => "Holding the lines and the distances between them. Drills the team's shape without the ball.",
            Session::PressingDrills => "Who presses when, and who covers. Drills the press and its triggers. Demanding.",
            Session::BuildUpPlay => "Playing out from the keeper under pressure. Drills the build-up.",
            Session::Transitions => "Reacting the moment the ball changes hands: counter-press or counter. Demanding.",
            Session::PostMatchReview => "Squad video debrief after a match. Reinforces tactical lessons, concentration and cohesion.",
            Session::GamePlanMeeting => "Opponent scouting walkthrough and tactical game plan before matchday. Sharpens concentration and familiarity.",
            Session::SquadMeeting => "Dressing-room squad meeting to rally focus, standards and team spirit.",
            Session::StaffBriefing => "Coaches, analysts and medical briefing on selection, workload and red-zone flags. No player fatigue.",
        }
    }

    /// Physical load of the session on the legacy 3-slot scale, 0 to 3.
    pub fn load(self) -> f32 {
        match self {
            Session::Rest | Session::FreeEasy | Session::StaffBriefing => 0.0,
            Session::Recovery => 0.2,
            Session::Endurance => 3.0,
            Session::Power => 2.5,
            Session::Speed => 2.8,
            Session::BallMastery => 2.0,
            Session::Finishing => 2.0,
            Session::Defending => 2.0,
            Session::AttackingPlay => 2.0,
            Session::Shape => 1.4,
            Session::GameReading => 0.6,
            Session::SetPieces => 1.0,
            Session::MatchPractice => 3.0,
            Session::OpponentReview => 0.4,
            Session::TeamBonding => 0.5,
            Session::AttackingShape => 1.6,
            Session::DefensiveShape => 1.4,
            Session::PressingDrills => 2.4,
            Session::BuildUpPlay => 1.5,
            Session::Transitions => 2.2,
            Session::PostMatchReview | Session::GamePlanMeeting => 0.4,
            Session::SquadMeeting => 0.2,
        }
    }

    /// Physical load of one 1-hour stacked module.
    pub fn hourly_load(self) -> f32 {
        match self {
            Session::Rest | Session::FreeEasy | Session::StaffBriefing => 0.0,
            Session::Recovery => 0.1,
            Session::PostMatchReview | Session::GamePlanMeeting => 0.18,
            Session::SquadMeeting => 0.09,
            other => other.load() * 0.45,
        }
    }

    /// True when the 1-hour slot is a meeting module.
    pub fn is_meeting(self) -> bool {
        matches!(self, Session::PostMatchReview | Session::GamePlanMeeting | Session::SquadMeeting | Session::StaffBriefing)
    }

    /// True when the 1-hour slot is an active player session (pitch or squad meeting).
    pub fn is_active_player(self) -> bool {
        !matches!(self, Session::Rest | Session::FreeEasy | Session::StaffBriefing)
    }

    /// True when the 1-hour slot is a heavy physical/high-strain module.
    pub fn is_heavy_hourly(self) -> bool {
        self.hourly_load() >= 1.0
    }

    pub fn category(self, unit: Unit) -> Option<Category> {
        let c = match self {
            Session::Rest | Session::FreeEasy | Session::TeamBonding | Session::SquadMeeting | Session::StaffBriefing => return None,
            Session::Recovery | Session::Endurance | Session::Power | Session::Speed => Category::Fitness,
            Session::BallMastery | Session::Finishing | Session::AttackingPlay | Session::SetPieces => Category::Technical,
            Session::Defending
            | Session::Shape
            | Session::GameReading
            | Session::MatchPractice
            | Session::OpponentReview
            | Session::AttackingShape
            | Session::DefensiveShape
            | Session::PressingDrills
            | Session::BuildUpPlay
            | Session::Transitions
            | Session::PostMatchReview
            | Session::GamePlanMeeting => Category::Tactical,
        };
        if unit == Unit::Keepers
            && matches!(c, Category::Technical | Category::Tactical)
            && !matches!(self, Session::OpponentReview | Session::PostMatchReview | Session::GamePlanMeeting)
        {
            return Some(Category::Goalkeeping);
        }
        Some(c)
    }

    /// The attributes the session works for a unit.
    pub fn attributes(self, unit: Unit) -> &'static [&'static str] {
        use Unit::*;
        match (self, unit) {
            (Session::Rest | Session::FreeEasy | Session::Recovery | Session::TeamBonding | Session::SquadMeeting | Session::StaffBriefing, _) => &[],
            (Session::Endurance, _) => &["stamina", "work_rate", "balance"],
            (Session::Power, _) => &["strength", "jumping", "balance"],
            (Session::Speed, Keepers) => &["agility", "acceleration", "reflexes"],
            (Session::Speed, _) => &["pace", "acceleration", "agility"],
            (Session::BallMastery, Keepers) => &["handling", "kicking", "first_touch"],
            (Session::BallMastery, BackLine) => &["passing", "first_touch", "composure"],
            (Session::BallMastery, FrontLine) => &["first_touch", "dribbling", "passing"],
            (Session::Finishing, Keepers) => &["reflexes", "one_on_ones", "handling"],
            (Session::Finishing, BackLine) => &["heading", "jumping", "long_shots"],
            (Session::Finishing, FrontLine) => &["finishing", "long_shots", "composure", "heading"],
            (Session::Defending, Keepers) => &["gk_positioning", "command_of_area", "communication", "concentration"],
            (Session::Defending, BackLine) => &["tackling", "marking", "positioning", "bravery"],
            (Session::Defending, FrontLine) => &["tackling", "work_rate", "positioning"],
            (Session::AttackingPlay, Keepers) => &["kicking", "passing", "vision"],
            (Session::AttackingPlay, BackLine) => &["crossing", "passing", "off_ball"],
            (Session::AttackingPlay, FrontLine) => &["off_ball", "crossing", "dribbling", "vision"],
            (Session::Shape, Keepers) => &["gk_positioning", "concentration", "teamwork"],
            (Session::Shape, _) => &["positioning", "teamwork", "concentration", "off_ball"],
            (Session::GameReading, _) => &["decisions", "composure", "concentration", "vision"],
            (Session::SetPieces, Keepers) => &["aerial_reach", "command_of_area", "jumping"],
            (Session::SetPieces, _) => &["corners", "free_kick_taking", "penalty_taking", "long_throws", "heading", "jumping"],
            (Session::MatchPractice, Keepers) => &["reflexes", "one_on_ones", "decisions", "teamwork"],
            (Session::MatchPractice, _) => &["decisions", "teamwork", "composure", "first_touch"],
            (Session::OpponentReview | Session::GamePlanMeeting, _) => &["concentration", "decisions"],
            (Session::PostMatchReview, _) => &["decisions", "concentration", "teamwork"],
            (Session::AttackingShape, Keepers) => &["kicking", "vision"],
            (Session::AttackingShape, _) => &["off_ball", "teamwork", "vision", "first_touch"],
            (Session::DefensiveShape, Keepers) => &["gk_positioning", "communication"],
            (Session::DefensiveShape, _) => &["positioning", "concentration", "teamwork", "marking"],
            (Session::PressingDrills, Keepers) => &["rushing_out", "concentration"],
            (Session::PressingDrills, _) => &["work_rate", "stamina", "anticipation", "teamwork"],
            (Session::BuildUpPlay, Keepers) => &["kicking", "passing", "composure"],
            (Session::BuildUpPlay, _) => &["passing", "composure", "first_touch"],
            (Session::Transitions, Keepers) => &["kicking", "decisions"],
            (Session::Transitions, _) => &["anticipation", "decisions", "acceleration", "work_rate"],
        }
    }
}

// ---------------------------------------------------------------- the plan

pub type Schedule = [[Session; SLOTS]; DAYS];
pub type HourlySchedule = [[Session; HOURLY_SLOTS]; DAYS];

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Intensity {
    Light,
    #[default]
    Normal,
    Hard,
}

impl Intensity {
    fn load(self) -> f32 {
        match self {
            Intensity::Light => 0.75,
            Intensity::Normal => 1.0,
            Intensity::Hard => 1.2,
        }
    }
    fn growth(self) -> f64 {
        match self {
            Intensity::Light => 0.85,
            Intensity::Normal => 1.0,
            Intensity::Hard => 1.12,
        }
    }
}

/// How much one player trains.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlayerLoad {
    /// Recovery only: no growth, fastest recovery.
    Rest,
    Light,
    #[default]
    Normal,
    Extra,
}

impl PlayerLoad {
    fn load(self) -> f32 {
        match self {
            PlayerLoad::Rest => 0.0,
            PlayerLoad::Light => 0.6,
            PlayerLoad::Normal => 1.0,
            PlayerLoad::Extra => 1.25,
        }
    }
    fn growth(self) -> f64 {
        match self {
            PlayerLoad::Rest => 0.0,
            PlayerLoad::Light => 0.75,
            PlayerLoad::Normal => 1.0,
            PlayerLoad::Extra => 1.12,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_morning_start() -> u16 {
    9 * 60
}
fn default_morning_end() -> u16 {
    12 * 60
}
fn default_break_start() -> u16 {
    12 * 60
}
fn default_break_end() -> u16 {
    14 * 60
}
fn default_afternoon_start() -> u16 {
    14 * 60
}
fn default_afternoon_end() -> u16 {
    18 * 60
}
fn default_extra_start() -> u16 {
    18 * 60
}
fn default_extra_end() -> u16 {
    22 * 60
}

/// Daily training-ground time blocks for a professional club (minutes from midnight).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyBlocks {
    #[serde(default = "default_morning_start")]
    pub morning_start: u16,
    #[serde(default = "default_morning_end")]
    pub morning_end: u16,
    #[serde(default = "default_break_start")]
    pub break_start: u16,
    #[serde(default = "default_break_end")]
    pub break_end: u16,
    #[serde(default = "default_afternoon_start")]
    pub afternoon_start: u16,
    #[serde(default = "default_afternoon_end")]
    pub afternoon_end: u16,
    #[serde(default = "default_extra_start")]
    pub extra_start: u16,
    #[serde(default = "default_extra_end")]
    pub extra_end: u16,
    /// Legacy toggle kept for save compatibility; extra hours (18:00–22:00) are always available and default to Rest.
    #[serde(default = "default_true")]
    pub extra_enabled: bool,
}

impl Default for DailyBlocks {
    fn default() -> Self {
        DailyBlocks {
            morning_start: default_morning_start(),
            morning_end: default_morning_end(),
            break_start: default_break_start(),
            break_end: default_break_end(),
            afternoon_start: default_afternoon_start(),
            afternoon_end: default_afternoon_end(),
            extra_start: default_extra_start(),
            extra_end: default_extra_end(),
            extra_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rules {
    /// Players who played 45 minutes or more do recovery the day after (+1MD).
    pub recover_after_match: bool,
    /// Sessions heavier than 2.0 become team shape the day before a match (-1MD).
    pub ease_before_match: bool,
    /// Players below this condition (percent) only do recovery. 0 is off.
    pub rest_below: u8,
    /// Auto-adapt the weekly schedule around matchdays (MD, +1MD, +2MD, -2MD, -1MD).
    #[serde(default = "default_true")]
    pub microcycle_auto: bool,
    /// On +1MD, non-starters (<45 min) get a sharpness top-up while starters recover.
    #[serde(default = "default_true")]
    pub non_starter_topup: bool,
    /// On +2MD (when next match is 4+ days away), give the squad a full rest day.
    #[serde(default = "default_true")]
    pub auto_rest_day: bool,
    /// In congested weeks (2+ matches within 7 days), trim heavy afternoon fitness sessions.
    #[serde(default = "default_true")]
    pub auto_trim_congested: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            recover_after_match: true,
            ease_before_match: true,
            rest_below: 70,
            microcycle_auto: true,
            non_starter_topup: true,
            auto_rest_day: true,
            auto_trim_congested: true,
        }
    }
}

/// One player's programme and training state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerTraining {
    #[serde(default)]
    pub unit: Option<Unit>,
    #[serde(default)]
    pub load: PlayerLoad,
    /// An attribute name from [`Attributes::NAMES`] given extra work.
    #[serde(default)]
    pub focus: Option<String>,
    /// Role trained for; `None` follows the role played in the tactic.
    #[serde(default)]
    pub role: Option<Role>,
    /// A new position being learned, and progress 0 to 1.
    #[serde(default)]
    pub learn: Option<(Position, f32)>,
    #[serde(default)]
    pub mentor: Option<Id>,
    /// Progress towards the next point (or the next lost point) of each
    /// attribute, in the order of [`Attributes::NAMES`].
    pub progress: Vec<f32>,
    /// Workload: 7-day and 28-day averages of daily load.
    pub acute: f32,
    pub chronic: f32,
    /// Match sharpness, 0 to 1.
    pub sharpness: f32,
    /// Work given to each attribute this week (cleared every week).
    #[serde(default)]
    pub work: Vec<f32>,
    /// Days this week the player trained (not rested or injured).
    #[serde(default)]
    pub days_trained: u8,
    /// Load of the player's last day.
    #[serde(default)]
    pub last_load: f32,
    /// Attribute points gained minus lost this season.
    #[serde(default)]
    pub season_change: i16,
    /// The last day he played 45 minutes or more.
    #[serde(default)]
    pub played_on: Option<Date>,
    /// Jadedness, 0 (fresh) to 1, hidden (see [`jaded`]).
    #[serde(default)]
    pub jaded: f32,
    /// The last day he played any minutes (for fixture congestion).
    #[serde(default)]
    pub last_match: Option<Date>,
    /// The freshness the staff last warned about, so each warning comes once.
    #[serde(default = "fresh")]
    pub warned: Freshness,
    /// Two-bit mask of the last two days spent on Hard intensity (bit 0 = yesterday).
    #[serde(default)]
    pub hard_days: u8,
}

fn fresh() -> Freshness {
    Freshness::Fresh
}

impl PlayerTraining {
    fn new(baseline: f32) -> Self {
        let n = Attributes::NAMES.len();
        PlayerTraining {
            unit: None,
            load: PlayerLoad::Normal,
            focus: None,
            role: None,
            learn: None,
            mentor: None,
            progress: vec![0.0; n],
            acute: baseline,
            chronic: baseline,
            sharpness: 0.85,
            work: vec![0.0; n],
            days_trained: 0,
            last_load: 0.0,
            season_change: 0,
            played_on: None,
            jaded: 0.0,
            last_match: None,
            warned: Freshness::Fresh,
            hard_days: 0,
        }
    }
}

impl Default for PlayerTraining {
    fn default() -> Self {
        PlayerTraining::new(0.5)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct WeekReport {
    pub week_ending: Option<Date>,
    pub plan: String,
    /// Player, attribute, change.
    pub changes: Vec<(Id, String, i8)>,
    /// Player and days out.
    pub injuries: Vec<(Id, u16)>,
    pub learned: Vec<(Id, Position)>,
    pub notes: Vec<String>,
    pub average_load: f32,
    /// Names of the players mentioned, in case they leave.
    #[serde(default)]
    pub names: BTreeMap<Id, String>,
}

/// Tracks the manager's physical presence at scheduled first-team sessions this week.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PresenceTracker {
    pub week_scheduled: u16,
    pub week_present: u16,
    pub week_excused: u16,
    pub week_unexcused: u16,
    pub last_efficiency: f32,
    #[serde(default)]
    pub last_unexcused_note: Option<String>,
}

/// An agenda commitment overlapping a specific 1-hour slot in the squad schedule.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HourConflict {
    pub hour_idx: u8,
    pub reason: String,
    /// True for club duties (press conference, board/staff meeting, travel); false for personal absence / day off / trip.
    pub excused: bool,
}

/// Manager presence summary exposed to the Squad Schedule screen.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PresenceSummary {
    pub scheduled_hours: u16,
    pub present_hours: u16,
    pub excused_hours: u16,
    pub unexcused_hours: u16,
    pub efficiency: f32,
    pub assistant_name: String,
    pub assistant_rating: u8,
    pub delegate_schedule: bool,
    pub trust_risk: bool,
    pub note: String,
}

pub fn default_hourly_schedule() -> HourlySchedule {
    hourly_preset("standard").unwrap()
}

/// Deserializes `HourlySchedule` from either the current 13-slot layout or older 10-slot saves.
fn deserialize_hourly_schedule<'de, D>(deserializer: D) -> Result<HourlySchedule, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: Vec<Vec<Session>> = Vec::deserialize(deserializer)?;
    let mut out = default_hourly_schedule();
    for (d, row) in raw.into_iter().take(DAYS).enumerate() {
        let mut day = [Session::Rest; HOURLY_SLOTS];
        if row.len() == HOURLY_SLOTS {
            day.copy_from_slice(&row);
        } else if row.len() == 10 {
            // Migrate legacy 10-slot layout (09..16, 18..19) -> 13-slot layout (09..17, 18..21).
            day[0..8].copy_from_slice(&row[0..8]);
            day[8] = Session::Rest; // 17:00
            day[9] = row[8]; // 18:00
            day[10] = row[9]; // 19:00
        } else {
            for (i, s) in row.into_iter().take(HOURLY_SLOTS).enumerate() {
                day[i] = s;
            }
        }
        out[d] = day;
    }
    Ok(out)
}


/// Which squads deliver a weekly "Training Week In Review" email to the Inbox.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrainingEmailPrefs {
    #[serde(default = "default_true")]
    pub first_team: bool,
    #[serde(default = "default_true")]
    pub u21: bool,
    #[serde(default = "default_true")]
    pub u18: bool,
}

impl Default for TrainingEmailPrefs {
    fn default() -> Self {
        Self { first_team: true, u21: true, u18: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Training {
    /// The club this training belongs to; reset when the career's club changes.
    pub club_id: Option<Id>,
    pub schedule: Schedule,
    /// Thirteen 1-hour stackable modules per day (09:00–17:00 plus Extra hours 18:00–21:00).
    #[serde(default = "default_hourly_schedule", deserialize_with = "deserialize_hourly_schedule")]
    pub hourly: HourlySchedule,
    /// Tracks manager pitch attendance vs assistant coverage for the current week.
    #[serde(default)]
    pub presence: PresenceTracker,
    /// Name of the plan last loaded, `None` once edited.
    pub plan: Option<String>,
    pub intensity: Intensity,
    pub rules: Rules,
    /// Daily training-ground time blocks (morning, midday free & easy, afternoon, optional extra).
    #[serde(default)]
    pub daily_blocks: DailyBlocks,
    /// The assistant picks the weekly plan to suit the fixtures (manager presence still governs full pitch effect).
    pub delegate: bool,
    /// Short summary of what the assistant planned for this week and why.
    #[serde(default)]
    pub assistant_note: Option<String>,
    /// Specific `(day, hour_idx)` slots tailored by the assistant this week.
    #[serde(default)]
    pub assistant_tweaks: Vec<(u8, u8)>,
    /// Specific `(day, hour_idx)` slots manually overridden by the manager while delegated.
    #[serde(default)]
    pub manager_overrides: Vec<(u8, u8)>,
    /// Per-date 1-hour schedule overrides when editing a specific calendar date.
    #[serde(default)]
    pub date_overrides: BTreeMap<Date, Vec<Session>>,
    /// Week start dates (Mondays) beyond the 2-week rolling horizon explicitly planned early.
    #[serde(default)]
    pub early_planned_weeks: Vec<Date>,
    /// Coaches named for each category; a category missing here is filled
    /// automatically.
    #[serde(default)]
    pub coaches: BTreeMap<Category, Vec<Id>>,
    pub players: BTreeMap<Id, PlayerTraining>,
    /// Tactical familiarity by formation, 0 to 1.
    pub familiarity: BTreeMap<String, f32>,
    /// How familiar each player is with the roles he has played, 0 to 1. A
    /// position's standard role is always familiar.
    #[serde(default)]
    pub roles: BTreeMap<Id, Vec<(Role, f32)>>,
    /// Squad cohesion, 0 to 1.
    pub cohesion: f32,
    /// Sessions of each kind in the last seven days, newest last.
    #[serde(default)]
    pub recent: Vec<Vec<Session>>,
    pub reports: Vec<WeekReport>,
    /// The report being built for the current week.
    #[serde(default)]
    pub current: WeekReport,
    /// How well drilled the team is in each part of its tactic, 0 to 1.
    #[serde(default = "drill_start")]
    pub drilled: Drill,
    /// Familiarity with the pressing, passing and set-piece parts of the
    /// tactic (the shape is `familiarity`).
    #[serde(default)]
    pub areas: super::familiarity::Areas,
    /// Per-squad preferences for weekly Training Week In Review inbox emails.
    #[serde(default)]
    pub email_prefs: TrainingEmailPrefs,
    /// Previous week's training rating (1.0–10.0) per player, used for trend arrows.
    #[serde(default)]
    pub last_ratings: BTreeMap<Id, f32>,
}

/// Where a club's tactical drilling starts (and where older saves start).
fn drill_start() -> Drill {
    Drill { in_possession: 0.8, out_of_possession: 0.8, pressing: 0.8, build_up: 0.8, transition: 0.8, set_pieces: 0.8 }
}

crate::knobs! {
    KNOBS_2 in "training", group "training", section "Load and drills";
    /// The lowest tactical drilling falls to without work.
    DRILL_FLOOR: f32 = 0.5;
}

impl Default for Training {
    fn default() -> Self {
        Training {
            club_id: None,
            schedule: preset("standard").unwrap(),
            hourly: default_hourly_schedule(),
            presence: PresenceTracker::default(),
            plan: Some("standard".into()),
            intensity: Intensity::Normal,
            rules: Rules::default(),
            daily_blocks: DailyBlocks::default(),
            delegate: false,
            assistant_note: None,
            assistant_tweaks: Vec::new(),
            manager_overrides: Vec::new(),
            date_overrides: BTreeMap::new(),
            early_planned_weeks: Vec::new(),
            coaches: BTreeMap::new(),
            players: BTreeMap::new(),
            familiarity: BTreeMap::new(),
            roles: BTreeMap::new(),
            cohesion: 0.6,
            recent: Vec::new(),
            reports: Vec::new(),
            current: WeekReport::default(),
            drilled: drill_start(),
            areas: Default::default(),
            email_prefs: TrainingEmailPrefs::default(),
            last_ratings: BTreeMap::new(),
        }
    }
}

// ---------------------------------------------------------------- presets

pub const PRESETS: [(&str, &str, &str); 6] = [
    ("standard", "Standard week", "A balanced week of fitness, ball work and tactics. What most clubs do."),
    ("preseason", "Pre-season block", "Heavy fitness and practice matches to build stamina before the season."),
    ("congested", "Busy fixture list", "Light sessions for weeks with two or more matches."),
    ("technical", "Technical focus", "Mostly ball work, with enough fitness to stay sharp."),
    ("tactical", "Tactical focus", "Shape, game reading and set pieces; good after changing formation."),
    ("youth", "Development", "Plenty of ball work and game reading for a young squad."),
];

pub fn preset(key: &str) -> Option<Schedule> {
    use Session::*;
    // Monday to Sunday; morning, afternoon, extra.
    let s: Schedule = match key {
        "standard" => [
            [Endurance, BallMastery, Rest],
            [Shape, Finishing, Rest],
            [Speed, Defending, TeamBonding],
            [AttackingPlay, MatchPractice, Rest],
            [GameReading, SetPieces, Rest],
            [OpponentReview, Shape, Rest],
            [Recovery, Rest, Rest],
        ],
        "preseason" => [
            [Endurance, Power, Rest],
            [Speed, BallMastery, Recovery],
            [Endurance, MatchPractice, Rest],
            [Power, Shape, TeamBonding],
            [Speed, MatchPractice, Rest],
            [Endurance, AttackingPlay, Rest],
            [Recovery, Rest, Rest],
        ],
        "congested" => [
            [Recovery, GameReading, Rest],
            [Shape, SetPieces, Rest],
            [OpponentReview, Recovery, Rest],
            [Recovery, BallMastery, Rest],
            [Shape, GameReading, Rest],
            [OpponentReview, SetPieces, Rest],
            [Recovery, Rest, Rest],
        ],
        "technical" => [
            [BallMastery, Finishing, Rest],
            [AttackingPlay, Endurance, Rest],
            [BallMastery, Defending, Rest],
            [Finishing, MatchPractice, Rest],
            [AttackingPlay, SetPieces, Rest],
            [OpponentReview, BallMastery, Rest],
            [Recovery, Rest, Rest],
        ],
        "tactical" => [
            [Shape, GameReading, Rest],
            [Defending, Shape, Rest],
            [Endurance, MatchPractice, Rest],
            [AttackingPlay, SetPieces, Rest],
            [Shape, GameReading, TeamBonding],
            [OpponentReview, SetPieces, Rest],
            [Recovery, Rest, Rest],
        ],
        "youth" => [
            [BallMastery, GameReading, Rest],
            [Finishing, Speed, Rest],
            [BallMastery, Defending, TeamBonding],
            [AttackingPlay, MatchPractice, Rest],
            [GameReading, SetPieces, Rest],
            [OpponentReview, BallMastery, Rest],
            [Recovery, Rest, Rest],
        ],
        _ => return None,
    };
    Some(s)
}

/// 13-hour stackable weekly presets (09:00..17:00 plus Extra hours 18:00..21:00).
pub fn hourly_preset(key: &str) -> Option<HourlySchedule> {
    use Session::*;
    let h: HourlySchedule = match key {
        "standard" => [
            // Mon (+1MD style recovery & review)
            [Recovery, Recovery, PostMatchReview, FreeEasy, FreeEasy, BallMastery, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            // Tue (shape + finishing)
            [StaffBriefing, Shape, AttackingShape, FreeEasy, FreeEasy, Finishing, BallMastery, Rest, Rest, Rest, Rest, Rest, Rest],
            // Wed (main load: endurance + defensive shape + speed)
            [Endurance, DefensiveShape, Speed, FreeEasy, FreeEasy, Defending, Transitions, Rest, Rest, TeamBonding, Rest, Rest, Rest],
            // Thu (tactical + practice + game plan)
            [AttackingPlay, MatchPractice, MatchPractice, FreeEasy, FreeEasy, GamePlanMeeting, SetPieces, Rest, Rest, Rest, Rest, Rest, Rest],
            // Fri (-1MD sharpness + set pieces)
            [Shape, SetPieces, SquadMeeting, FreeEasy, FreeEasy, OpponentReview, Recovery, Rest, Rest, Rest, Rest, Rest, Rest],
            // Sat (matchday light morning)
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            // Sun (recovery / rest)
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
        ],
        "preseason" => [
            [Endurance, Endurance, Recovery, FreeEasy, FreeEasy, Power, BallMastery, Rest, Rest, Rest, Rest, Rest, Rest],
            [Speed, BallMastery, PressingDrills, FreeEasy, FreeEasy, Shape, Recovery, Rest, Rest, Recovery, Rest, Rest, Rest],
            [Endurance, DefensiveShape, Speed, FreeEasy, FreeEasy, MatchPractice, MatchPractice, Rest, Rest, Rest, Rest, Rest, Rest],
            [Power, Shape, SquadMeeting, FreeEasy, FreeEasy, AttackingPlay, BuildUpPlay, Rest, Rest, TeamBonding, Rest, Rest, Rest],
            [Speed, Transitions, SetPieces, FreeEasy, FreeEasy, MatchPractice, Recovery, Rest, Rest, Rest, Rest, Rest, Rest],
            [Endurance, AttackingPlay, GamePlanMeeting, FreeEasy, FreeEasy, Recovery, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
        ],
        "congested" => [
            [Recovery, Recovery, PostMatchReview, FreeEasy, FreeEasy, GameReading, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [StaffBriefing, Shape, SetPieces, FreeEasy, FreeEasy, GamePlanMeeting, Recovery, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Recovery, PostMatchReview, FreeEasy, FreeEasy, BallMastery, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [Shape, SetPieces, GamePlanMeeting, FreeEasy, FreeEasy, Recovery, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
        ],
        "technical" => [
            [Recovery, BallMastery, PostMatchReview, FreeEasy, FreeEasy, BallMastery, Finishing, Rest, Rest, Rest, Rest, Rest, Rest],
            [StaffBriefing, AttackingPlay, BuildUpPlay, FreeEasy, FreeEasy, Endurance, BallMastery, Rest, Rest, Rest, Rest, Rest, Rest],
            [BallMastery, Defending, Transitions, FreeEasy, FreeEasy, Finishing, BallMastery, Rest, Rest, Rest, Rest, Rest, Rest],
            [Finishing, MatchPractice, MatchPractice, FreeEasy, FreeEasy, GamePlanMeeting, SetPieces, Rest, Rest, Rest, Rest, Rest, Rest],
            [AttackingPlay, SetPieces, SquadMeeting, FreeEasy, FreeEasy, OpponentReview, Recovery, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
        ],
        "tactical" => [
            [Recovery, GameReading, PostMatchReview, FreeEasy, FreeEasy, Shape, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [StaffBriefing, DefensiveShape, PressingDrills, FreeEasy, FreeEasy, BuildUpPlay, Shape, Rest, Rest, Rest, Rest, Rest, Rest],
            [Endurance, DefensiveShape, Transitions, FreeEasy, FreeEasy, MatchPractice, MatchPractice, Rest, Rest, Rest, Rest, Rest, Rest],
            [AttackingShape, SetPieces, GamePlanMeeting, FreeEasy, FreeEasy, GameReading, Shape, Rest, Rest, TeamBonding, Rest, Rest, Rest],
            [Shape, SetPieces, SquadMeeting, FreeEasy, FreeEasy, OpponentReview, Recovery, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
        ],
        "youth" => [
            [Recovery, BallMastery, PostMatchReview, FreeEasy, FreeEasy, GameReading, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [StaffBriefing, Finishing, Speed, FreeEasy, FreeEasy, BallMastery, BuildUpPlay, Rest, Rest, Rest, Rest, Rest, Rest],
            [BallMastery, Defending, Transitions, FreeEasy, FreeEasy, MatchPractice, BallMastery, Rest, Rest, TeamBonding, Rest, Rest, Rest],
            [AttackingPlay, MatchPractice, SquadMeeting, FreeEasy, FreeEasy, GamePlanMeeting, SetPieces, Rest, Rest, Rest, Rest, Rest, Rest],
            [GameReading, SetPieces, Shape, FreeEasy, FreeEasy, OpponentReview, Recovery, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
            [Recovery, Rest, Rest, FreeEasy, FreeEasy, Rest, Rest, Rest, Rest, Rest, Rest, Rest, Rest],
        ],
        _ => return None,
    };
    Some(h)
}

/// True when a heavy physical pitch drill is booked in late-night extra hours (20:00 or 21:00).
pub fn is_late_night_heavy(hour_idx: usize, s: Session) -> bool {
    hour_idx >= 11 && s.is_heavy_hourly()
}

/// Diminishing return factor for stacking the same 1-hour module multiple times in one day.
pub fn repeat_weight(occurrence_zero_based: usize) -> f32 {
    match occurrence_zero_based {
        0 => 1.0,
        1 => 0.75,
        _ => 0.55,
    }
}

/// Daily load for a 13-hour schedule row, applying repeat diminishing returns, a
/// back-to-back heavy physical surcharge, and a late-night (20:00–21:00) heavy-drill penalty.
pub fn hourly_day_load(hours: &[Session]) -> f32 {
    let mut seen: BTreeMap<Session, usize> = BTreeMap::new();
    let mut total = 0.0f32;
    let mut prev_heavy = false;
    for (idx, &s) in hours.iter().enumerate() {
        let base = s.hourly_load();
        if base > 0.0 {
            let occ = seen.entry(s).or_insert(0);
            let w = repeat_weight(*occ);
            *occ += 1;
            total += base * w;
            let heavy = s.is_heavy_hourly();
            if heavy && prev_heavy {
                total += 0.25;
            }
            if is_late_night_heavy(idx, s) {
                total += 0.25;
            }
            prev_heavy = heavy;
        } else {
            prev_heavy = false;
        }
    }
    total
}

/// Keep the legacy 3-slot summary (`Training::schedule`) in sync with a 13-hour row.
pub fn sync_summary_day(hours: &[Session; HOURLY_SLOTS]) -> [Session; SLOTS] {
    let pick = |slice: &[Session]| -> Session {
        slice
            .iter()
            .copied()
            .filter(|s| !matches!(s, Session::Rest | Session::FreeEasy))
            .max_by(|a, b| a.hourly_load().total_cmp(&b.hourly_load()))
            .unwrap_or(Session::Rest)
    };
    [pick(&hours[0..3]), pick(&hours[5..9]), pick(&hours[9..13])]
}

/// Mean daily load of the standard week: the neutral reference that AI
/// clubs train at and that costs no extra condition.
pub fn baseline() -> f32 {
    let s = preset("standard").unwrap();
    s.iter().flatten().map(|x| x.load()).sum::<f32>() / DAYS as f32
}

// ---------------------------------------------------------------- coaches

/// A coach's rating for a category, 1 to 100.
pub fn coach_rating(world: &World, staff_id: Id, category: Category) -> f32 {
    let Some(s) = world.staff.iter().find(|s| s.id == staff_id) else { return 0.0 };
    let a = &s.attributes;
    // General coaching plus the specialism that fits the category.
    let f = |v: u8| f32::from(v);
    let r = match category {
        Category::Fitness => {
            0.6 * f(a.fitness) + 0.2 * f(a.sports_science) + 0.2 * f(a.coaching) + if s.role.base() == StaffRole::FitnessCoach { 5.0 } else { 0.0 }
        }
        Category::Technical => 0.4 * f(a.coaching) + 0.35 * f(a.technical) + 0.25 * f(s.personality.adaptability),
        Category::Tactical => 0.5 * f(a.tactical) + 0.2 * f(a.coaching) + 0.1 * (f(a.attacking) + f(a.defending) + f(a.possession)),
        Category::Goalkeeping => {
            let g = 0.5 * f(a.coaching) + 0.5 * f(a.goalkeeping());
            if s.role.base() == StaffRole::GoalkeepingCoach {
                g + 5.0
            } else {
                0.6 * g
            }
        }
    };
    let badge_bonus = f32::from(s.profile.badge.level()) * 1.5;
    (r + badge_bonus).clamp(1.0, 100.0)
}

/// Staff who can take training sessions.
pub fn coaches(world: &World, club_id: Id) -> Vec<Id> {
    world
        .club_staff(club_id)
        .filter(|s| {
            matches!(s.role.base(), StaffRole::Manager | StaffRole::AssistantManager | StaffRole::Coach | StaffRole::FitnessCoach | StaffRole::GoalkeepingCoach)
        })
        .map(|s| s.id)
        .collect()
}

/// Each category's coaches: the manager's picks, with the rest filled by
/// the best coach not yet spread too thin.
pub fn assignments(world: &World, t: &Training, club_id: Id) -> BTreeMap<Category, Vec<Id>> {
    let pool = coaches(world, club_id);
    let mut out: BTreeMap<Category, Vec<Id>> = BTreeMap::new();
    let mut count: BTreeMap<Id, usize> = BTreeMap::new();
    for (&cat, ids) in &t.coaches {
        let ids: Vec<Id> = ids.iter().copied().filter(|id| pool.contains(id)).collect();
        for id in &ids {
            *count.entry(*id).or_default() += 1;
        }
        out.insert(cat, ids);
    }
    for cat in Category::ALL {
        if out.contains_key(&cat) {
            continue;
        }
        let best = pool
            .iter()
            .copied()
            .max_by(|&a, &b| {
                let score = |id: Id| coach_rating(world, id, cat) * load_factor(count.get(&id).copied().unwrap_or(0) + 1);
                score(a).total_cmp(&score(b)).then(b.cmp(&a))
            })
            .into_iter()
            .collect::<Vec<_>>();
        for id in &best {
            *count.entry(*id).or_default() += 1;
        }
        out.insert(cat, best);
    }
    out
}

/// A coach covering more categories gives each one less.
fn load_factor(categories: usize) -> f32 {
    match categories {
        0 | 1 => 1.0,
        2 => 0.92,
        3 => 0.84,
        _ => 0.76,
    }
}

/// The quality of each category's coaching, 1 to 100.
pub fn quality(world: &World, t: &Training, club_id: Id) -> BTreeMap<Category, f32> {
    let a = assignments(world, t, club_id);
    let mut count: BTreeMap<Id, usize> = BTreeMap::new();
    for ids in a.values() {
        for id in ids {
            *count.entry(*id).or_default() += 1;
        }
    }
    Category::ALL
        .iter()
        .map(|&cat| {
            let ids = a.get(&cat).cloned().unwrap_or_default();
            let q = if ids.is_empty() {
                25.0
            } else {
                // The best coach leads; others add a little.
                let mut r: Vec<f32> = ids.iter().map(|&id| coach_rating(world, id, cat) * load_factor(count[&id])).collect();
                r.sort_by(|x, y| y.total_cmp(x));
                (r[0] + r[1..].iter().map(|v| v * 0.15).sum::<f32>()).min(100.0)
            };
            (cat, q)
        })
        .collect()
}

fn coach_factor(q: f32) -> f64 {
    0.75 + 0.5 * f64::from(q) / 100.0
}

fn physio_factor(world: &World, club_id: Id) -> f32 {
    let best = world.club_staff(club_id).filter(|s| s.role.base() == StaffRole::Physio).map(|s| s.attributes.medical).max().unwrap_or(30);
    1.2 - 0.4 * f32::from(best) / 100.0
}

// ---------------------------------------------------------------- set up

/// Makes sure the training state belongs to the career's club and every
/// player there has an entry; drops players who left.
pub fn ensure(world: &World, career: &mut Career) {
    let club = career.club_id;
    let base = baseline();
    let fresh = career.training.club_id != Some(club);
    if fresh {
        let delegate = !career.seat.manager;
        career.training = Training { club_id: Some(club), delegate, ..Training::default() };
        if let Some(cs) = career.clubs.get(&club) {
            career.training.familiarity.insert(cs.tactic.formation.clone(), 1.0);
        }
    }
    if !career.seat.manager {
        career.training.delegate = true;
    }
    let squad: Vec<Id> = world.squad(club).map(|p| p.id).collect();
    let t = &mut career.training;
    t.players.retain(|id, _| squad.contains(id));
    for id in &squad {
        if !t.players.contains_key(id) {
            let mut pt = PlayerTraining::new(base);
            if let Some(s) = career.players.get(id) {
                pt.jaded = s.jaded.clamp(0.0, 1.0);
                pt.sharpness = s.sharpness.clamp(0.0, 1.0);
                pt.last_match = s.last_match;
            }
            t.players.insert(*id, pt);
            // A new face costs a little cohesion.
            if !fresh {
                t.cohesion = (t.cohesion - 0.03).max(0.3);
            }
        }
    }
    // A mentor who left, or a mentee no longer young, ends the pairing.
    let ids: Vec<Id> = t.players.keys().copied().collect();
    for id in ids {
        let m = t.players[&id].mentor;
        if let Some(m) = m {
            if !squad.contains(&m) || m == id {
                t.players.get_mut(&id).unwrap().mentor = None;
            }
        }
    }
}

/// Whether the manager can change training.
pub fn editable(career: &Career) -> bool {
    career.seat.manager && !career.sacked
}

pub fn unit_of(t: &Training, p: &Player) -> Unit {
    t.players.get(&p.id).and_then(|x| x.unit).unwrap_or_else(|| Unit::for_position(p.position))
}

/// The role a player trains for: the one chosen, else the one he plays.
pub fn role_of(career: &Career, p: &Player) -> Role {
    if let Some(r) = career.training.players.get(&p.id).and_then(|x| x.role) {
        return r;
    }
    if let Some(cs) = career.clubs.get(&career.club_id) {
        let plans = cs.tactic.slot_plans();
        if let Some(i) = cs.tactic.lineup.iter().position(|s| *s == Some(p.id)) {
            if let Some(plan) = plans.get(i) {
                return plan.role;
            }
        }
    }
    default_role(p.position)
}

// ---------------------------------------------------------------- days

/// A day's sessions for the club after the match-day rules, and why each
/// was changed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DayPlan {
    pub date: Date,
    pub sessions: [Session; SLOTS],
    /// The sessions changed by a rule, with the reason.
    pub changed: Vec<(usize, String)>,
    pub match_today: Option<String>,
    pub after_match: bool,
    pub load: f32,
    /// Matchday-relative label ("MD", "+1MD", "+2MD", "-2MD", "-1MD").
    #[serde(default)]
    pub md_tag: Option<String>,
    /// True on +1MD when non-starters run a sharpness top-up while starters recover.
    #[serde(default)]
    pub non_starter_topup: bool,
    /// True on an auto +2MD squad rest day.
    #[serde(default)]
    pub rest_day: bool,
    /// True when this week has 2+ fixtures within 7 days.
    #[serde(default)]
    pub congested: bool,
    /// Adapted 1-hour modules for this date (09:00–16:00 plus optional 18:00–19:00).
    #[serde(default)]
    pub hourly: Vec<Session>,
    /// Hourly slots altered by microcycle / matchday rules.
    #[serde(default)]
    pub hourly_changed: Vec<(usize, String)>,
    /// Manager diary conflicts overlapping active first-team training hours.
    #[serde(default)]
    pub conflicts: Vec<HourConflict>,
    /// True if training is planned for this date (rolling 2-week horizon or explicitly planned early).
    #[serde(default = "default_true")]
    pub planned: bool,
    /// Primary venue label for the day header (Idea 1).
    #[serde(default)]
    pub venue: String,
    /// Canonical primary venue key ("training_ground", "stadium", "away_stadium", "home", "hotel").
    #[serde(default)]
    pub venue_key: String,
    /// True when `match_today` is an away fixture.
    #[serde(default)]
    pub match_away: bool,
    /// Kick-off minute after midnight when `match_today` is Some.
    #[serde(default)]
    pub match_kickoff: Option<u16>,
    /// Confirmed non-training meetings, travel, and club events scheduled on this date.
    #[serde(default)]
    pub events: Vec<DayEvent>,
    /// When the first team eats together in the canteen, in minutes after midnight.
    #[serde(default)]
    pub lunch: Option<u16>,
}

/// The first free hour at midday. Nobody eats at the club on match day, on a
/// rest day, or the day after a match, when the players go home at noon.
fn lunch_hour(hourly: &[Session], rest_day: bool, match_near: bool) -> Option<u16> {
    if rest_day || match_near {
        return None;
    }
    let mut midday = HOUR_STARTS.into_iter().zip(hourly).filter(|(start, _)| (12 * 60..14 * 60).contains(start));
    midday.find(|(_, s)| !s.is_active_player()).map(|(start, _)| start)
}

/// Confirmed non-training club event/meeting/travel shown on a Squad Schedule date column.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DayEvent {
    pub minute: u16,
    pub title: String,
    pub kind: String,
    pub place_key: String,
    pub place_label: String,
}

/// Monday of the ISO week containing `date`.
pub fn monday_of(date: Date) -> Date {
    date.add_days(-i64::from(date.weekday()))
}

/// Final date of the current season exposed in the Squad Schedule & Personal Diary calendars.
pub fn season_end_date(career: &Career) -> Date {
    let mut end = career.season.rollover.add_days(-1);
    let league_pad = career.season.league_end.add_days(14);
    if league_pad > end {
        end = league_pad;
    }
    if let Some(last_fx) = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.home == career.club_id || f.away == career.club_id)
        .map(|f| f.date)
        .max()
    {
        let fx_pad = last_fx.add_days(7);
        if fx_pad > end {
            end = fx_pad;
        }
    }
    let min_end = career.date.add_days(27);
    let max_end = career.date.add_days(370);
    if end < min_end {
        min_end
    } else if end > max_end {
        max_end
    } else {
        end
    }
}

/// Rolling 2-week training horizon: Weeks 1–2 (`0..14` days ahead) are planned automatically;
/// Week 3+ stays unplanned until the manager explicitly clicks "Plan week early" or edits a date.
pub fn is_training_planned(career: &Career, date: Date) -> bool {
    planned_by(&career.training, career.date, date)
}

fn planned_by(t: &Training, today: Date, date: Date) -> bool {
    today.days_until(date) < 14 || t.early_planned_weeks.contains(&monday_of(date)) || t.date_overrides.contains_key(&date)
}

fn place_key_of(p: super::agenda::Place) -> &'static str {
    use super::agenda::Place;
    match p {
        Place::Office => "office",
        Place::TrainingGround => "training_ground",
        Place::Academy => "academy",
        Place::Boardroom => "boardroom",
        Place::PressRoom => "press_room",
        Place::Stadium => "stadium",
        Place::Town => "town",
        Place::Home => "home",
        Place::Hotel => "hotel",
    }
}

fn agenda_kind_key(k: super::agenda::Kind) -> &'static str {
    use super::agenda::Kind;
    match k {
        Kind::Training => "training",
        Kind::Academy => "academy",
        Kind::Office => "office",
        Kind::DayOff => "day_off",
        Kind::ClubMeeting => "club_meeting",
        Kind::BoardMeeting => "board_meeting",
        Kind::TeamMeeting => "team_meeting",
        Kind::PressConference => "press_conference",
        Kind::Trip => "trip",
        Kind::Travel => "travel",
        Kind::ClubEvent => "club_event",
        Kind::MediaSpot => "media_spot",
        Kind::Appointment => "appointment",
    }
}

/// Pre-indexed lookup of the career club's fixtures and non-cancelled agenda entries by date.
/// Avoids O(days * fixtures) linear scans when building full-season training or diary views.
pub(crate) struct DayPlanIndex<'a> {
    fixtures_by_date: HashMap<Date, &'a super::Fixture>,
    entries_by_date: HashMap<Date, Vec<&'a super::agenda::Entry>>,
}

impl<'a> DayPlanIndex<'a> {
    pub(crate) fn new(career: &'a Career) -> Self {
        let mut fixtures_by_date: HashMap<Date, &'a super::Fixture> = HashMap::new();
        for f in &career.season.fixtures {
            if f.home == career.club_id || f.away == career.club_id {
                fixtures_by_date.entry(f.date).or_insert(f);
            }
        }
        let mut entries_by_date: HashMap<Date, Vec<&'a super::agenda::Entry>> = HashMap::new();
        for e in &career.agenda.entries {
            if e.status != super::agenda::Status::Cancelled {
                entries_by_date.entry(e.date).or_default().push(e);
            }
        }
        Self { fixtures_by_date, entries_by_date }
    }

    #[inline]
    pub(crate) fn match_on(&self, date: Date) -> Option<&'a super::Fixture> {
        self.fixtures_by_date.get(&date).copied()
    }

    #[inline]
    pub(crate) fn has_match_on(&self, date: Date) -> bool {
        self.fixtures_by_date.contains_key(&date)
    }

    #[inline]
    fn entries_on(&self, date: Date) -> &[&'a super::agenda::Entry] {
        self.entries_by_date.get(&date).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

fn confirmed_day_events_inner(career: &Career, date: Date, index: Option<&DayPlanIndex<'_>>) -> Vec<DayEvent> {
    use super::agenda::{Kind, Status};
    if !career.seat.manager {
        return Vec::new();
    }
    let to_event = |e: &super::agenda::Entry| -> DayEvent {
        let p = e.kind.place();
        DayEvent {
            minute: e.start(),
            title: e.title(),
            kind: agenda_kind_key(e.kind).into(),
            place_key: place_key_of(p).into(),
            place_label: p.title().into(),
        }
    };
    let mut out: Vec<DayEvent> = match index {
        Some(idx) => idx
            .entries_on(date)
            .iter()
            .copied()
            .filter(|e| e.kind != Kind::Training)
            .map(to_event)
            .collect(),
        None => career
            .agenda
            .entries
            .iter()
            .filter(|e| e.date == date && e.status != Status::Cancelled && e.kind != Kind::Training)
            .map(to_event)
            .collect(),
    };
    out.sort_by_key(|e| e.minute);
    out
}

fn club_match_on(career: &Career, date: Date) -> Option<&super::Fixture> {
    career.season.fixtures.iter().find(|f| f.date == date && (f.home == career.club_id || f.away == career.club_id))
}

/// Finds agenda commitments overlapping active first-team training hours on `date`.
pub fn day_conflicts(career: &Career, date: Date, hours: &[Session]) -> Vec<HourConflict> {
    day_conflicts_inner(career, date, hours, None)
}

fn day_conflicts_inner(career: &Career, date: Date, hours: &[Session], index: Option<&DayPlanIndex<'_>>) -> Vec<HourConflict> {
    use super::agenda::{Kind, Status, DAY_END};
    if !career.seat.manager {
        return Vec::new();
    }
    let mut out = Vec::new();
    let has_match = index.map_or_else(|| club_match_on(career, date).is_some(), |idx| idx.has_match_on(date));
    let away_today = date == career.date
        && career.agenda.now.as_ref().and_then(|n| n.away.as_ref()).is_some()
        && !has_match;
    let day_entries: Option<&[&super::agenda::Entry]> = index.map(|idx| idx.entries_on(date));
    for (idx, &session) in hours.iter().enumerate() {
        if idx >= HOURLY_SLOTS || !session.is_active_player() {
            continue;
        }
        let start = HOUR_STARTS[idx];
        let end = start + 60;
        let mut hit: Option<HourConflict> = None;
        let mut check_entry = |e: &super::agenda::Entry| {
            if matches!(e.kind, Kind::Training | Kind::TeamMeeting) {
                return;
            }
            let e_start = e.start();
            let e_end = if e.kind == Kind::DayOff { DAY_END } else { e_start + e.kind.minutes().max(30) };
            if e_start < end && e_end > start {
                let excused = matches!(
                    e.kind,
                    Kind::PressConference | Kind::MediaSpot | Kind::BoardMeeting | Kind::ClubMeeting | Kind::Travel | Kind::Office | Kind::Academy
                );
                // Prefer flagging an unexcused conflict if multiple overlap.
                if hit.as_ref().map(|h| h.excused && !excused).unwrap_or(true) {
                    hit = Some(HourConflict { hour_idx: idx as u8, reason: e.title(), excused });
                }
            }
        };
        if let Some(entries) = day_entries {
            for e in entries {
                check_entry(e);
            }
        } else {
            for e in &career.agenda.entries {
                if e.date != date || e.status == Status::Cancelled {
                    continue;
                }
                check_entry(e);
            }
        }
        if hit.is_none() && away_today {
            hit = Some(HourConflict { hour_idx: idx as u8, reason: "Away from training ground".into(), excused: false });
        }
        if let Some(c) = hit {
            out.push(c);
        }
    }
    out
}

/// Assistant manager coverage name, composite rating (1–100), excused efficiency (0.78–0.90), and unexcused efficiency (0.55–0.78).
pub fn assistant_coverage(world: &World, club_id: Id) -> (String, u8, f32, f32) {
    let staff = world
        .club_staff(club_id)
        .find(|s| s.role.base() == StaffRole::AssistantManager)
        .or_else(|| {
            world
                .club_staff(club_id)
                .filter(|s| matches!(s.role.base(), StaffRole::Coach | StaffRole::FitnessCoach))
                .max_by_key(|s| s.attributes.coaching)
        });
    let (name, rating) = match staff {
        Some(s) => {
            let r = ((u16::from(s.attributes.coaching) + u16::from(s.attributes.tactical) + u16::from(s.attributes.man_management)) / 3) as u8;
            (s.person.full_name(), r.clamp(20, 99))
        }
        None => ("First-team staff".into(), 45),
    };
    let excused_eff = (0.78 + 0.12 * f32::from(rating) / 100.0).clamp(0.76, 0.90);
    let unexcused_eff = (0.55 + 0.23 * f32::from(rating) / 100.0).clamp(0.55, 0.78);
    (name, rating, excused_eff, unexcused_eff)
}

/// Evaluates manager pitch presence for `plan`: returns (efficiency, scheduled, present, excused, unexcused, unexcused_reason).
fn evaluate_today_presence(world: &World, career: &Career, plan: &DayPlan) -> (f32, u16, u16, u16, u16, Option<String>) {
    if !career.seat.manager {
        return (1.0, 0, 0, 0, 0, None);
    }
    let (_, _, excused_eff, unexcused_eff) = assistant_coverage(world, career.club_id);
    let mut scheduled = 0u16;
    let mut present = 0u16;
    let mut excused = 0u16;
    let mut unexcused = 0u16;
    let mut total_eff = 0.0f32;
    let mut unexcused_reason: Option<String> = None;
    for (idx, &s) in plan.hourly.iter().enumerate() {
        if !s.is_active_player() {
            continue;
        }
        scheduled += 1;
        if let Some(c) = plan.conflicts.iter().find(|c| usize::from(c.hour_idx) == idx) {
            if c.excused {
                excused += 1;
                total_eff += excused_eff;
            } else {
                unexcused += 1;
                total_eff += unexcused_eff;
                if unexcused_reason.is_none() {
                    unexcused_reason = Some(c.reason.clone());
                }
            }
        } else {
            present += 1;
            total_eff += 1.0;
        }
    }
    if scheduled == 0 {
        return (1.0, 0, 0, 0, 0, None);
    }
    (total_eff / f32::from(scheduled), scheduled, present, excused, unexcused, unexcused_reason)
}

pub fn presence_summary(world: &World, career: &Career, t: &Training) -> PresenceSummary {
    let (assistant_name, assistant_rating, excused_eff, _) = assistant_coverage(world, career.club_id);
    let p = &t.presence;
    let eff = if p.week_scheduled > 0 {
        let (_, _, exc_e, unexc_e) = assistant_coverage(world, career.club_id);
        let sum = f32::from(p.week_present) + f32::from(p.week_excused) * exc_e + f32::from(p.week_unexcused) * unexc_e;
        (sum / f32::from(p.week_scheduled)).clamp(0.55, 1.0)
    } else if p.last_efficiency > 0.0 {
        p.last_efficiency
    } else {
        1.0
    };
    let unexcused_share = if p.week_scheduled > 0 {
        f32::from(p.week_unexcused) / f32::from(p.week_scheduled)
    } else {
        0.0
    };
    let trust_risk = p.week_unexcused >= 4 && unexcused_share >= 0.25;
    let note = if trust_risk {
        format!(
            "Missed {}h unexcused this week — players expect you on the pitch (risk of trust dip).",
            p.week_unexcused
        )
    } else if p.week_unexcused > 0 {
        format!(
            "{} covered {}h while you were away ({}% efficiency).",
            assistant_name,
            p.week_unexcused,
            (eff * 100.0).round() as u32
        )
    } else if p.week_excused > 0 {
        format!(
            "{} covered {}h during club/media duties (~{}% efficiency, no trust penalty).",
            assistant_name,
            p.week_excused,
            (excused_eff * 100.0).round() as u32
        )
    } else if t.delegate {
        format!(
            "{} plans the weekly schedule — your pitch attendance still unlocks full 100% session effect.",
            assistant_name
        )
    } else {
        "Your daily routine follows the First Team squad schedule at 100% pitch presence.".into()
    };
    PresenceSummary {
        scheduled_hours: p.week_scheduled,
        present_hours: p.week_present,
        excused_hours: p.week_excused,
        unexcused_hours: p.week_unexcused,
        efficiency: eff,
        assistant_name,
        assistant_rating,
        delegate_schedule: t.delegate,
        trust_risk,
        note,
    }
}

pub fn day_plan(world: &World, career: &Career, date: Date) -> DayPlan {
    day_plan_inner(world, career, date, None)
}

pub(crate) fn day_plan_indexed(world: &World, career: &Career, date: Date, index: &DayPlanIndex<'_>) -> DayPlan {
    day_plan_inner(world, career, date, Some(index))
}

fn day_plan_inner(world: &World, career: &Career, date: Date, index: Option<&DayPlanIndex<'_>>) -> DayPlan {
    let t = &career.training;
    let wd = usize::from(date.weekday());
    let planned = is_training_planned(career, date);
    let mut sessions = if planned { t.schedule[wd] } else { [Session::Rest; SLOTS] };
    let mut hourly = if planned {
        if let Some(custom) = t.date_overrides.get(&date) {
            if custom.len() == HOURLY_SLOTS {
                custom.clone()
            } else {
                t.hourly[wd].to_vec()
            }
        } else {
            t.hourly[wd].to_vec()
        }
    } else {
        vec![Session::Rest; HOURLY_SLOTS]
    };
    let has_date_override = planned && t.date_overrides.get(&date).is_some_and(|v| v.len() == HOURLY_SLOTS);
    let mut changed = Vec::new();
    let mut hourly_changed = Vec::new();
    let match_on = |d: Date| -> Option<&super::Fixture> {
        match index {
            Some(idx) => idx.match_on(d),
            None => club_match_on(career, d),
        }
    };
    let today = match_on(date);
    let tomorrow = match_on(date.add_days(1)).is_some();
    let in_two = match_on(date.add_days(2)).is_some();
    let after = match_on(date.add_days(-1)).is_some();
    let two_after = match_on(date.add_days(-2)).is_some();
    let next_within_3 = (1..=3).any(|d| match_on(date.add_days(d)).is_some());
    let matches_7d = (-3..=3).filter(|d| match_on(date.add_days(*d)).is_some()).count();
    let congested = matches_7d >= 2;
    let md_tag = if today.is_some() {
        Some("MD".into())
    } else if tomorrow {
        Some("-1MD".into())
    } else if after {
        Some("+1MD".into())
    } else if in_two {
        Some("-2MD".into())
    } else if two_after && !next_within_3 {
        Some("+2MD".into())
    } else {
        None
    };

    let mut rest_day = false;
    let mut non_starter_topup = false;

    if planned && has_date_override {
        let mut arr = [Session::Rest; HOURLY_SLOTS];
        for (i, s) in hourly.iter().copied().enumerate().take(HOURLY_SLOTS) {
            arr[i] = s;
        }
        sessions = sync_summary_day(&arr);
        if hourly.iter().all(|s| !s.is_active_player()) && today.is_none() {
            rest_day = true;
        }
    } else if planned {
        if today.is_some() {
            for (i, s) in sessions.iter_mut().enumerate() {
                if s.load() > 1.0 {
                    *s = Session::Rest;
                    changed.push((i, "Match day".into()));
                }
            }
            for (i, s) in hourly.iter_mut().enumerate() {
                if s.hourly_load() > 0.35 || (i >= 5 && !matches!(*s, Session::Rest | Session::FreeEasy)) {
                    *s = Session::Rest;
                    hourly_changed.push((i, "Match day".into()));
                }
            }
        } else if t.rules.microcycle_auto && two_after && !next_within_3 && !after && t.rules.auto_rest_day {
            rest_day = true;
            for (i, s) in sessions.iter_mut().enumerate() {
                if *s != Session::Rest {
                    *s = Session::Rest;
                    changed.push((i, "Squad rest day (+2MD)".into()));
                }
            }
            for (i, s) in hourly.iter_mut().enumerate() {
                if !matches!(*s, Session::Rest | Session::FreeEasy) {
                    *s = Session::Rest;
                    hourly_changed.push((i, "Squad rest day (+2MD)".into()));
                }
            }
        } else {
            if after {
                non_starter_topup = t.rules.microcycle_auto && t.rules.non_starter_topup;
                if t.rules.microcycle_auto && t.rules.recover_after_match {
                    if !matches!(sessions[0], Session::Recovery | Session::Rest) {
                        sessions[0] = Session::Recovery;
                        changed.push((0, "Starters recover (+1MD)".into()));
                    }
                    if sessions[1].load() > 1.6 {
                        sessions[1] = Session::GameReading;
                        changed.push((1, "Post-match video & light work (+1MD)".into()));
                    }
                    for idx in 0..2 {
                        if !matches!(hourly[idx], Session::Recovery | Session::Rest | Session::FreeEasy) {
                            hourly[idx] = Session::Recovery;
                            hourly_changed.push((idx, "Starters recover (+1MD)".into()));
                        }
                    }
                    if hourly[2] != Session::PostMatchReview {
                        hourly[2] = Session::PostMatchReview;
                        hourly_changed.push((2, "Post-match review (+1MD)".into()));
                    }
                    for idx in 5..9 {
                        if hourly[idx].hourly_load() > 0.65 {
                            hourly[idx] = Session::GameReading;
                            hourly_changed.push((idx, "Light afternoon (+1MD)".into()));
                        }
                    }
                }
            }
            if tomorrow && t.rules.ease_before_match {
                for (i, s) in sessions.iter_mut().enumerate() {
                    if s.load() > 2.0 {
                        *s = Session::Shape;
                        changed.push((i, "Matchday -1 sharpness".into()));
                    }
                }
                if t.rules.microcycle_auto && sessions[1].load() > 1.5 {
                    sessions[1] = Session::SetPieces;
                    changed.push((1, "Pre-match set pieces (-1MD)".into()));
                }
                for (idx, s) in hourly.iter_mut().enumerate() {
                    if s.hourly_load() > 0.85 {
                        *s = Session::Shape;
                        hourly_changed.push((idx, "Matchday -1 sharpness".into()));
                    }
                }
                if t.rules.microcycle_auto && !hourly.contains(&Session::SetPieces) && hourly[1] != Session::Rest {
                    hourly[1] = Session::SetPieces;
                    hourly_changed.push((1, "Pre-match set pieces (-1MD)".into()));
                }
            } else if t.rules.microcycle_auto && in_two && !after {
                if !sessions.contains(&Session::OpponentReview) && sessions[1] != Session::Rest {
                    sessions[1] = Session::OpponentReview;
                    changed.push((1, "Opponent scouting & prep (-2MD)".into()));
                }
                if !hourly.contains(&Session::GamePlanMeeting) && !hourly.contains(&Session::OpponentReview) {
                    hourly[5] = Session::GamePlanMeeting;
                    hourly_changed.push((5, "Opponent scouting & game plan (-2MD)".into()));
                }
            }
            if t.rules.microcycle_auto && congested && t.rules.auto_trim_congested && !tomorrow && !after {
                if sessions[1].load() >= 2.2 {
                    sessions[1] = Session::Recovery;
                    changed.push((1, "Auto-trimmed (congested week)".into()));
                }
                for (idx, s) in hourly.iter_mut().enumerate() {
                    if idx >= 5 && s.is_heavy_hourly() {
                        *s = Session::Recovery;
                        hourly_changed.push((idx, "Auto-trimmed (congested week)".into()));
                    }
                }
            }
        }
    }

    let match_away = today.is_some_and(|f| f.away == career.club_id && !f.neutral);
    let match_kickoff = today.map(|f| if f.kickoff > 0 { f.kickoff } else { 15 * 60 });
    let match_today = today.map(|f| {
        let opp = if f.home == career.club_id { f.away } else { f.home };
        world.club(opp).map(|c| c.short_name.clone()).unwrap_or_default()
    });
    let events = confirmed_day_events_inner(career, date, index);
    let has_travel = events.iter().any(|e| e.kind == "travel");
    let has_training = planned && hourly.iter().any(|s| s.is_active_player());
    if planned && today.is_none() && !has_training {
        rest_day = true;
    }
    let (venue, venue_key) = if let Some(f) = today {
        if f.neutral {
            (f.venue.clone().unwrap_or_else(|| "Neutral Stadium".into()), "stadium".into())
        } else if f.home == career.club_id {
            ("Home Stadium".into(), "stadium".into())
        } else {
            let opp = match_today.as_deref().filter(|s| !s.is_empty()).unwrap_or("Away");
            (format!("Away · {opp}"), "away_stadium".into())
        }
    } else if rest_day {
        ("Rest Day".into(), "home".into())
    } else if has_travel && has_training {
        ("Training Ground → Away".into(), "training_ground".into())
    } else if has_travel {
        ("Away Travel".into(), "hotel".into())
    } else if has_training {
        ("Training Ground".into(), "training_ground".into())
    } else if !planned {
        if let Some(first_ev) = events.first() {
            (first_ev.place_label.clone(), first_ev.place_key.clone())
        } else {
            ("Training Ground".into(), "training_ground".into())
        }
    } else {
        ("Rest Day".into(), "home".into())
    };
    let conflicts = if planned { day_conflicts_inner(career, date, &hourly, index) } else { Vec::new() };
    let load = if planned { hourly_day_load(&hourly) * t.intensity.load() } else { 0.0 };
    let lunch = lunch_hour(&hourly, rest_day || !planned, today.is_some() || after);
    DayPlan {
        date,
        sessions,
        changed,
        match_today,
        after_match: after && t.rules.recover_after_match,
        load,
        md_tag,
        non_starter_topup,
        rest_day,
        congested,
        hourly,
        hourly_changed,
        conflicts,
        planned,
        venue,
        venue_key,
        match_away,
        match_kickoff,
        events,
        lunch,
    }
}

/// The training of one of the academy teams: its own, or the academy's week for the U18s.
/// None: the U21s follow the first team's plan.
fn team_training(career: &Career, team: SquadRole) -> Option<Cow<'_, Training>> {
    let own = match team {
        SquadRole::Senior => return None,
        SquadRole::Reserve => &career.extra.develop.u21_training,
        SquadRole::Youth => &career.extra.develop.u18_training,
    };
    match own {
        Some(t) => Some(Cow::Borrowed(t)),
        None => (team == SquadRole::Youth).then(|| Cow::Owned(default_team_training(career, team))),
    }
}

/// A day of an academy team by its own week. The rules around the first team's matches do not count for it.
fn team_day(t: &Training, today: Date, date: Date) -> DayPlan {
    let planned = planned_by(t, today, date);
    let wd = usize::from(date.weekday());
    let changed = t.date_overrides.get(&date).and_then(|v| <[Session; HOURLY_SLOTS]>::try_from(v.as_slice()).ok());
    let (sessions, hourly) = match changed {
        _ if !planned => ([Session::Rest; SLOTS], [Session::Rest; HOURLY_SLOTS]),
        Some(hours) => (sync_summary_day(&hours), hours),
        None => (t.schedule[wd], t.hourly[wd]),
    };
    DayPlan {
        date,
        sessions,
        changed: Vec::new(),
        match_today: None,
        after_match: false,
        load: sessions.iter().map(|s| s.load()).sum(),
        md_tag: None,
        non_starter_topup: false,
        rest_day: false,
        congested: false,
        hourly: hourly.to_vec(),
        hourly_changed: Vec::new(),
        conflicts: Vec::new(),
        planned,
        venue: String::new(),
        venue_key: String::new(),
        match_away: false,
        match_kickoff: None,
        events: Vec::new(),
        lunch: None,
    }
}

/// The day of the first team, or of an academy team with the matches of that team.
pub fn team_day_plan(world: &World, career: &Career, team: SquadRole, date: Date) -> DayPlan {
    team_days(world, career, team, date..=date).remove(0)
}

pub(crate) fn team_days(world: &World, career: &Career, team: SquadRole, dates: std::ops::RangeInclusive<Date>) -> Vec<DayPlan> {
    let index = DayPlanIndex::new(career);
    let own = team_training(career, team);
    let matches = if team == SquadRole::Senior { BTreeMap::new() } else { super::extra::develop::match_days(world, career, team == SquadRole::Reserve) };
    (0..=dates.start().days_until(*dates.end()))
        .map(|d| {
            let date = dates.start().add_days(d);
            let mut plan = match &own {
                Some(t) => team_day(t, career.date, date),
                None => day_plan_indexed(world, career, date, &index),
            };
            if team == SquadRole::Senior {
                return plan;
            }
            // The first team's match, and the manager's diary, are not theirs.
            let game = matches.get(&date);
            plan.match_today = game.map(|(name, _)| name.clone());
            plan.match_away = game.is_some_and(|(_, away)| *away);
            plan.match_kickoff = None;
            plan.md_tag = game.map(|_| "MD".to_string());
            plan.conflicts.clear();
            plan.events.clear();
            plan.rest_day = plan.planned && game.is_none() && !plan.hourly.iter().any(|s| s.is_active_player());
            let (venue, key) = match game {
                Some((_, true)) => ("Away match", "away_stadium"),
                Some(_) => ("Home match", "stadium"),
                None if plan.rest_day => ("Rest Day", "home"),
                None if team == SquadRole::Youth => ("Youth Academy", "academy"),
                None => ("Training Ground", "training_ground"),
            };
            (plan.venue, plan.venue_key) = (venue.to_string(), key.to_string());
            plan
        })
        .collect()
}

/// Whether a player does recovery work alone today: on a rest load, too tired, or after yesterday's match.
pub(crate) fn only_recovers(career: &Career, id: Id, plan: &DayPlan, played_yesterday: bool) -> bool {
    let t = &career.training;
    let condition = career.players.get(&id).map_or(1.0, |s| s.condition);
    t.players.get(&id).is_some_and(|pt| pt.load == PlayerLoad::Rest)
        || (t.rules.rest_below > 0 && condition * 100.0 < f32::from(t.rules.rest_below))
        || (plan.after_match && played_yesterday)
}

/// What one player does today: his sessions and load.
fn player_day(career: &Career, p: &Player, plan: &DayPlan, played_yesterday: bool) -> (Vec<Session>, f32, bool) {
    let t = &career.training;
    let pt = &t.players[&p.id];
    let state = career.players.get(&p.id);
    let injured = state.map(|s| s.injury_days > 0).unwrap_or(false);
    if injured || crate::talk::comms::on_leave(career, p.id) {
        return (Vec::new(), 0.0, false);
    }
    if only_recovers(career, p.id, plan, played_yesterday) {
        return (vec![Session::Recovery], Session::Recovery.load(), false);
    }
    let use_hourly = !plan.hourly.is_empty();
    let life_plan = crate::talk::life::plan_for_on(career, crate::talk::Who::Player(p.id), plan.date);
    let mut sessions: Vec<Session> = if use_hourly {
        plan.hourly
            .iter()
            .enumerate()
            .filter_map(|(idx, &s)| {
                if !s.is_active_player() {
                    return None;
                }
                if let Some(lp) = life_plan {
                    if lp.clash_status == crate::talk::life::ClashStatus::Excused {
                        let st = HOUR_STARTS[idx];
                        if st < lp.end_min() && lp.start_min < st + 60 {
                            return None;
                        }
                    }
                }
                Some(s)
            })
            .collect()
    } else {
        plan.sessions.iter().copied().filter(|s| s.is_active_player()).collect()
    };
    // On +1MD, fit non-starters (<45 mins) run a sharpness top-up while starters recover.
    if plan.after_match && !played_yesterday && plan.non_starter_topup && !sessions.contains(&Session::MatchPractice) {
        sessions.retain(|s| *s != Session::Recovery);
        sessions.push(Session::BallMastery);
        sessions.push(Session::MatchPractice);
    }
    let late_surcharge = if use_hourly {
        plan.hourly
            .iter()
            .enumerate()
            .filter(|(idx, s)| is_late_night_heavy(*idx, **s))
            .count() as f32
            * 0.25
    } else {
        0.0
    };
    let base_load = if use_hourly {
        hourly_day_load(&sessions) + late_surcharge
    } else {
        sessions.iter().map(|s| s.load()).sum::<f32>()
    };
    let late_club_factor = if life_plan.is_some_and(|lp| lp.club_late_minutes > 0 && lp.clash_status != crate::talk::life::ClashStatus::Cancelled) {
        0.92
    } else {
        1.0
    };
    let mut load = base_load * t.intensity.load() * pt.load.load() * late_club_factor;
    if pt.focus.is_some() && !sessions.is_empty() {
        load += 0.3;
    }
    (sessions, load, true)
}

/// Runs today's training at the career's club and across AI clubs. Called at the end of each day.
pub fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        ai_daily(world, career);
        return;
    }
    ensure(world, career);
    crate::talk::life::ensure_plans(world, career);
    let today = career.date;
    let plan = day_plan(world, career, today);
    let club = career.club_id;
    let base = baseline();
    let medical = physio_factor(world, club);
    let yesterday = today.add_days(-1);
    let (presence_eff, sched_h, pres_h, exc_h, unexc_h, unexc_reason) = evaluate_today_presence(world, career, &plan);
    {
        let p = &mut career.training.presence;
        p.week_scheduled = p.week_scheduled.saturating_add(sched_h);
        p.week_present = p.week_present.saturating_add(pres_h);
        p.week_excused = p.week_excused.saturating_add(exc_h);
        p.week_unexcused = p.week_unexcused.saturating_add(unexc_h);
        p.last_efficiency = presence_eff;
        if let Some(reason) = unexc_reason {
            p.last_unexcused_note = Some(reason);
        }
    }
    let formation = career.clubs.get(&club).map(|c| c.tactic.formation.clone()).unwrap_or_default();
    let oop_formation = career.clubs.get(&club).and_then(|c| c.tactic.oop_formation.clone()).filter(|o| *o != formation);
    let roles_now = current_roles(career);
    let tactic_now = career.clubs.get(&club).map(|c| c.tactic.clone());
    let learn_rate = tactical_learning(world, career).2 * presence_eff;
    let mut rng = career.rng("training");
    let ids: Vec<Id> = world.squad(club).map(|p| p.id).collect();
    let mut sessions_today: Vec<Session> = if !plan.hourly.is_empty() {
        plan.hourly.iter().copied().filter(|s| !matches!(s, Session::Rest | Session::FreeEasy)).collect()
    } else {
        plan.sessions.iter().copied().filter(|s| !matches!(s, Session::Rest | Session::FreeEasy)).collect()
    };
    let mut injuries = Vec::new();
    // The academy teams train by the three sessions of their day, not by the hour.
    let by_sessions = |team| team_training(career, team).map(|t| DayPlan { hourly: Vec::new(), ..team_day(&t, today, today) });
    let (u21_plan, u18_plan) = (by_sessions(SquadRole::Reserve), by_sessions(SquadRole::Youth));
    let u21_intensity = career.extra.develop.u21_training.as_ref().map(|tr| tr.intensity);
    let u18_intensity = career.extra.develop.u18_training.as_ref().map(|tr| tr.intensity);
    let late_heavy_hours = plan
        .hourly
        .iter()
        .enumerate()
        .filter(|(idx, s)| is_late_night_heavy(*idx, **s))
        .count();
    let mut late_night_grumble: Vec<Id> = Vec::new();
    for id in ids {
        let p = world.player(id).unwrap();
        let unit = unit_of(&career.training, p);
        let played = career.training.players[&id].played_on == Some(yesterday);
        let is_senior = p.squad == crate::model::SquadRole::Senior;
        let day = match p.squad {
            crate::model::SquadRole::Reserve => u21_plan.as_ref().unwrap_or(&plan),
            crate::model::SquadRole::Youth if super::academy::trains_in_academy(career, p) => u18_plan.as_ref().unwrap_or(&plan),
            _ => &plan,
        };
        let (sessions, load, trained) = player_day(career, p, day, played);
        let eff_scale = if is_senior { presence_eff } else { 1.0 };
        let use_hourly_scale = !day.hourly.is_empty();
        let proneness = f32::from(p.hidden.injury_proneness);
        let team_focus = match p.squad {
            crate::model::SquadRole::Reserve => career.extra.develop.u21_training.as_ref().and_then(|tr| tr.players.get(&id)).and_then(|pt| pt.focus.as_ref()),
            crate::model::SquadRole::Youth => career.extra.develop.u18_training.as_ref().and_then(|tr| tr.players.get(&id)).and_then(|pt| pt.focus.as_ref()),
            crate::model::SquadRole::Senior => None,
        };
        let focus_idx = team_focus
            .or(career.training.players[&id].focus.as_ref())
            .and_then(|f| Attributes::NAMES.iter().position(|n| n == f));
        let role_key = role_of(career, p).info().key;
        let condition = career.players.get(&id).map(|s| s.condition).unwrap_or(1.0);
        let intensity = match p.squad {
            crate::model::SquadRole::Reserve => u21_intensity.unwrap_or(career.training.intensity),
            crate::model::SquadRole::Youth => u18_intensity.unwrap_or(career.training.intensity),
            crate::model::SquadRole::Senior => career.training.intensity,
        };
        let pt = career.training.players.get_mut(&id).unwrap();
        pt.work.resize(Attributes::NAMES.len(), 0.0);
        // Work for this week's growth (hourly modules apply diminishing returns on repeats and manager presence efficiency).
        let mut seen: BTreeMap<Session, usize> = BTreeMap::new();
        for s in &sessions {
            let attrs = s.attributes(unit);
            if attrs.is_empty() {
                continue;
            }
            let occ = seen.entry(*s).or_insert(0);
            let mult = if use_hourly_scale { repeat_weight(*occ) * 0.45 * eff_scale } else { eff_scale };
            *occ += 1;
            for a in attrs {
                if let Some(i) = Attributes::NAMES.iter().position(|n| n == a) {
                    pt.work[i] += mult / attrs.len() as f32;
                }
            }
        }
        if trained && !sessions.is_empty() {
            pt.days_trained += 1;
            if let Some(i) = focus_idx {
                pt.work[i] += 0.5 * eff_scale;
            }
            for a in role_key.iter() {
                if let Some(i) = Attributes::NAMES.iter().position(|n| n == a) {
                    pt.work[i] += 0.25 * eff_scale / role_key.len() as f32;
                }
            }
        }
        // Workload.
        let nf = f32::from(p.attributes.natural_fitness.max(1)) / 100.0;
        let nf_mult = (1.25 - 0.50 * nf).clamp(0.75, 1.25);
        pt.acute = pt.acute * 6.0 / 7.0 + load / 7.0;
        pt.chronic = pt.chronic * 27.0 / 28.0 + load / 28.0;
        pt.last_load = load;
        pt.sharpness =
            (pt.sharpness - day::SHARPNESS_LOSS() + if sessions.contains(&Session::MatchPractice) { day::SHARPNESS_PRACTICE() } else { 0.0 }).clamp(0.0, 1.0);
        // Jadedness clears faster on rest, recovery and light days, and builds on Hard/Extra/late-night heavy sessions.
        let rested = !trained || sessions.iter().all(|s| matches!(s, Session::Recovery | Session::Rest | Session::FreeEasy));
        let light = !rested && (intensity == Intensity::Light || pt.load == PlayerLoad::Light);
        let loss_mult = if rested {
            jaded::REST_FACTOR()
        } else if light {
            jaded::LIGHT_FACTOR()
        } else {
            1.0
        };
        let hard_session = trained && load > 0.5 && intensity == Intensity::Hard;
        let extra_work = trained && load > 0.5 && pt.load == PlayerLoad::Extra;
        let late_heavy = is_senior && trained && late_heavy_hours > 0;
        let late_jaded = if late_heavy { 0.014 * late_heavy_hours as f32 } else { 0.0 };
        let jaded_add = (if hard_session { jaded::HARD_DAY() } else { 0.0 } + if extra_work { jaded::EXTRA_LOAD_DAY() } else { 0.0 } + late_jaded) * nf_mult;
        pt.jaded = (pt.jaded - jaded::DAILY_LOSS() * loss_mult + jaded_add).clamp(0.0, 1.0);
        pt.hard_days = ((pt.hard_days << 1) & 0b11) | u8::from(hard_session);
        let excess = jaded_excess(pt.jaded);
        let ratio = if pt.chronic > 0.05 { pt.acute / pt.chronic } else { 1.0 };
        // Training injuries: baseline chance on every active plan, multiplied by intensity and overload.
        if trained && load > 0.5 {
            let p_inj = injury_chance(ratio, condition, intensity, pt.load, proneness, medical) * (1.0 + excess * jaded::INJURY_WEIGHT());
            if rng.chance(f64::from(p_inj)) {
                let overloaded = ratio > injury::SPIKE_FROM() || condition < injury::TIRED_BELOW() || hard_session || extra_work || late_heavy || excess > 0.0;
                // Most training injuries are short knocks (days); overload and Hard sessions can run longer.
                let days = if overloaded {
                    let (lo, hi) = day::INJURY_DAYS();
                    rng.range_u32(lo, hi).min(rng.range_u32(lo, hi)) as u16
                } else {
                    rng.range_u32(2, 6) as u16
                };
                injuries.push((id, days, overloaded));
            }
        }
        // Condition: the standard plan is free; more costs, less saves; Hard, Extra, and late-night heavy drills take an extra toll.
        let recovery_bonus = if sessions.contains(&Session::Recovery) { day::RECOVERY_BONUS() } else { 0.0 };
        let hard_cost = if hard_session { HARD_CONDITION_COST() } else { 0.0 }
            + if extra_work { EXTRA_CONDITION_COST() } else { 0.0 }
            + if late_heavy { 0.012 * late_heavy_hours as f32 } else { 0.0 };
        let mut delta = -(load - base).max(-base) * FATIGUE_PER_LOAD() + recovery_bonus - hard_cost;
        // A jaded body bounces back slower.
        if delta > 0.0 {
            delta *= 1.0 - excess * jaded::RECOVERY_CUT();
        }
        let (pt_jaded, pt_sharpness, pt_last_match) = (pt.jaded, pt.sharpness, pt.last_match);
        if let Some(s) = career.players.get_mut(&id) {
            if s.injury_days == 0 {
                s.condition = (s.condition + delta).clamp(day::MIN_CONDITION(), 1.0);
            }
            s.jaded = pt_jaded;
            s.sharpness = pt_sharpness;
            s.last_match = pt_last_match;
        }
        if late_heavy {
            late_night_grumble.push(id);
        }
    }
    if late_heavy_hours > 0 && !late_night_grumble.is_empty() {
        for id in late_night_grumble {
            crate::talk::relations::adjust(career, crate::talk::Who::Player(id), crate::talk::Who::User, -1, 0, 0);
        }
        career.training.cohesion = (career.training.cohesion - 0.004 * late_heavy_hours as f32).max(0.3);
    }
    for (id, days, overloaded) in &injuries {
        if let Some(s) = career.players.get_mut(id) {
            s.injury_days = s.injury_days.max(*days);
        }
        let name = world.player(*id).map(|p| p.person.full_name()).unwrap_or_default();
        career.training.current.injuries.push((*id, *days));
        let body = if *overloaded {
            format!("{name} picked up a knock in training and will miss about {days} days. Heavy sessions or a quick jump in workload raised the risk; easing his training would have lowered it.")
        } else {
            format!("{name} picked up a minor knock in training and will miss about {days} days.")
        };
        career.message("Medical team", &format!("{name} hurt in training"), body);
        super::roles::staff::note_injury(career, *id);
    }
    jaded_warnings(world, career);
    // Team-wide effects (scaled by hourly module count & manager presence).
    let t = &mut career.training;
    let hourly_norm = if !plan.hourly.is_empty() { 0.55 * presence_eff } else { presence_eff };
    let shape = sessions_today.iter().filter(|s| matches!(**s, Session::Shape | Session::AttackingShape | Session::DefensiveShape)).count() as f32 * hourly_norm;
    let practice = sessions_today.iter().filter(|s| **s == Session::MatchPractice).count() as f32 * hourly_norm;
    let reading = sessions_today
        .iter()
        .filter(|s| matches!(**s, Session::GameReading | Session::GamePlanMeeting | Session::PostMatchReview))
        .count() as f32
        * hourly_norm;
    for (f, v) in t.familiarity.iter_mut() {
        if *f != formation && Some(f) != oop_formation.as_ref() {
            *v = (*v - 0.002).max(0.3);
        }
    }
    let fam = t.familiarity.entry(formation).or_insert(0.4);
    *fam = (*fam + 0.012 * shape + 0.008 * practice + 0.004 * reading).min(1.0);
    if let Some(o) = oop_formation {
        let fam = t.familiarity.entry(o).or_insert(0.4);
        *fam = (*fam + 0.012 * shape + 0.008 * practice + 0.004 * reading).min(1.0);
    }
    // Shape work and practice matches teach the players their roles.
    let learn = 0.015 * shape + 0.01 * practice;
    if learn > 0.0 {
        for (id, natural, ip, oop) in roles_now {
            learn_role(t, id, natural, ip, learn);
            learn_role(t, id, natural, oop, learn);
        }
    }
    if sessions_today.contains(&Session::TeamBonding) {
        t.cohesion = (t.cohesion + 0.015 * presence_eff).min(1.0);
    }
    if sessions_today.contains(&Session::SquadMeeting) {
        t.cohesion = (t.cohesion + 0.012 * presence_eff).min(1.0);
    }
    if sessions_today.contains(&Session::PostMatchReview) {
        t.cohesion = (t.cohesion + 0.005 * presence_eff).min(1.0);
    }
    drill_day(t, &sessions_today, learn_rate);
    super::familiarity::daily(t, tactic_now.as_ref(), &sessions_today, learn_rate);
    t.cohesion = (t.cohesion - 0.001).max(0.3);
    t.recent.push(std::mem::take(&mut sessions_today));
    while t.recent.len() > DAYS {
        t.recent.remove(0);
    }
    ai_daily(world, career);
}

/// Daily jadedness decay, sharpness drift and training-ground knocks for
/// players at AI-run clubs.
pub fn ai_daily(world: &World, career: &mut Career) {
    let today = career.date;
    let yesterday = today.add_days(-1);
    let wd = today.weekday();
    let active_day = wd < 5 && today.month != 6;
    let skip_club = (career.seat.at_club() && !career.sacked).then_some(career.training.club_id).flatten();

    let mut best_physio: BTreeMap<Id, u8> = BTreeMap::new();
    for st in &world.staff {
        if let Some(cid) = st.club_id {
            if !st.role.is_board() && st.role.base() == StaffRole::Physio {
                let entry = best_physio.entry(cid).or_insert(0);
                if st.attributes.medical > *entry {
                    *entry = st.attributes.medical;
                }
            }
        }
    }
    let match_clubs: BTreeSet<Id> = career.season.fixtures.iter().filter(|f| f.date == today).flat_map(|f| [f.home, f.away]).collect();
    let user_comp = world.club(career.club_id).map(|c| c.competition_id);
    let mut rng = career.rng("ai-training");
    let mut news_hits: Vec<(Id, String, u16)> = Vec::new();

    for p in &world.players {
        if p.club_id == skip_club && skip_club.is_some() {
            continue;
        }
        let Some(cid) = p.club_id else {
            if let Some(s) = career.players.get_mut(&p.id) {
                if s.jaded > 0.0 {
                    s.jaded = (s.jaded - jaded::DAILY_LOSS() * jaded::REST_FACTOR()).clamp(0.0, 1.0);
                }
                if s.sharpness > 0.35 {
                    s.sharpness = (s.sharpness - day::SHARPNESS_LOSS()).max(0.35);
                }
            }
            continue;
        };
        let is_senior = p.squad == SquadRole::Senior;
        let has_entry = career.players.contains_key(&p.id);
        if !is_senior && !has_entry {
            continue;
        }
        let fragile = super::extra::medical::fragile_risk(career, p.id);
        let intl_away = career.intl.is_away(p.id, today);
        let s = career.players.entry(p.id).or_default();
        let injured = s.injury_days > 0;
        let played_yesterday = s.last_match == Some(yesterday);
        let club_match_today = match_clubs.contains(&cid);

        // Sharpness: injured players lose full sharpness; fit seniors in weekday
        // training drift down slowly above 0.50 and rebuild back toward 0.50 when
        // returning from a lay-off.
        if injured {
            s.sharpness = (s.sharpness - day::SHARPNESS_LOSS()).max(0.2);
        } else if !club_match_today && !intl_away {
            let loss = if active_day { day::SHARPNESS_LOSS() * 0.5 } else { day::SHARPNESS_LOSS() };
            if s.sharpness > 0.5 {
                s.sharpness = (s.sharpness - loss).max(0.5);
            } else if active_day && s.sharpness < 0.5 {
                s.sharpness = (s.sharpness + day::SHARPNESS_PRACTICE() * 0.5).min(0.5);
            }
        }

        // Jadedness decays every day, faster on recovery/weekend/off-season/injury days.
        if s.jaded > 0.0 {
            let loss_mult = if injured || today.month == 6 {
                jaded::REST_FACTOR()
            } else if !active_day || played_yesterday {
                jaded::LIGHT_FACTOR()
            } else {
                1.0
            };
            s.jaded = (s.jaded - jaded::DAILY_LOSS() * loss_mult).clamp(0.0, 1.0);
        }

        // Weekday senior training-ground knocks using the same injury_chance model.
        if is_senior && active_day && !injured && !club_match_today && !played_yesterday && !intl_away {
            let excess = jaded_excess(s.jaded);
            let proneness = f32::from(p.hidden.injury_proneness.saturating_add(fragile).min(100));
            let physio = best_physio.get(&cid).copied().unwrap_or(30);
            let medical = 1.2 - 0.4 * f32::from(physio) / 100.0;
            let p_inj = injury_chance(1.0, s.condition, Intensity::Normal, PlayerLoad::Normal, proneness, medical) * (1.0 + excess * jaded::INJURY_WEIGHT());
            if rng.chance(f64::from(p_inj)) {
                let overloaded = s.condition < injury::TIRED_BELOW() || excess > 0.0;
                let days = if overloaded {
                    let (lo, hi) = day::INJURY_DAYS();
                    rng.range_u32(lo, hi).min(rng.range_u32(lo, hi)) as u16
                } else {
                    rng.range_u32(2, 6) as u16
                };
                s.injury_days = s.injury_days.max(days);
                if days >= 14 && p.ability >= 74 {
                    if let Some(c) = world.club(cid) {
                        if c.tier <= 1 || Some(c.competition_id) == user_comp {
                            news_hits.push((cid, p.person.full_name(), days));
                        }
                    }
                }
            }
        }
    }

    for (cid, pname, days) in news_hits {
        let cname = world.club(cid).map(|c| c.name.as_str()).unwrap_or("the club");
        let weeks = ((days + 3) / 7).max(2);
        super::news::statement(
            career,
            super::news::Category::Injury,
            cid,
            format!("{pname} picks up training injury"),
            format!("{cname} have confirmed that {pname} suffered an injury on the training ground and is expected to be sidelined for around {weeks} weeks."),
            2,
        );
    }
}

/// One day of tactical drilling: each session works its part of the
/// tactic; everything not worked slowly fades.
fn drill_day(t: &mut Training, sessions: &[Session], rate: f32) {
    let mut gain = [0.0f32; 6];
    for s in sessions {
        // in possession, out of possession, pressing, build-up, transition, set pieces
        let g: [f32; 6] = match s {
            Session::Shape => [0.006, 0.006, 0.0, 0.0, 0.0, 0.0],
            Session::AttackingShape => [0.015, 0.0, 0.0, 0.005, 0.0, 0.0],
            Session::DefensiveShape => [0.0, 0.015, 0.003, 0.0, 0.0, 0.0],
            Session::PressingDrills => [0.0, 0.003, 0.015, 0.0, 0.005, 0.0],
            Session::BuildUpPlay => [0.005, 0.0, 0.0, 0.015, 0.0, 0.0],
            Session::Transitions => [0.0, 0.0, 0.005, 0.0, 0.015, 0.0],
            Session::SetPieces => [0.0, 0.0, 0.0, 0.0, 0.0, 0.012],
            Session::MatchPractice => [0.005, 0.005, 0.005, 0.005, 0.005, 0.0],
            Session::GameReading => [0.0, 0.003, 0.0, 0.0, 0.004, 0.0],
            _ => [0.0; 6],
        };
        for k in 0..6 {
            gain[k] += g[k];
        }
    }
    let d = &mut t.drilled;
    for (k, v) in
        [&mut d.in_possession, &mut d.out_of_possession, &mut d.pressing, &mut d.build_up, &mut d.transition, &mut d.set_pieces].into_iter().enumerate()
    {
        *v = (*v + gain[k] * rate - 0.003).clamp(DRILL_FLOOR(), 1.0);
    }
}

/// How complicated the club's tactic is, how much the squad and coaches
/// can take in, and the resulting speed of tactical learning (1 is normal).
/// A tactic beyond the squad learns slowly; a clever squad with a strong
/// manager and assistant learns faster.
pub fn tactical_learning(world: &World, career: &Career) -> (f32, f32, f32) {
    let club = career.club_id;
    let complexity = career.clubs.get(&club).map(|c| tactic_complexity(&c.tactic)).unwrap_or(0.0);
    let squad: Vec<&Player> = world.squad(club).collect();
    let smart = if squad.is_empty() {
        0.6
    } else {
        squad.iter().map(|p| f32::from(p.attributes.decisions) + f32::from(p.attributes.teamwork) + f32::from(p.attributes.anticipation)).sum::<f32>()
            / (3.0 * 100.0 * squad.len() as f32)
    };
    let coaches: Vec<f32> = world
        .club_staff(club)
        .filter(|s| matches!(s.role, StaffRole::Manager | StaffRole::AssistantManager))
        .map(|s| f32::from(s.attributes.tactical) / 100.0)
        .collect();
    let knowledge = if coaches.is_empty() { 0.5 } else { coaches.iter().sum::<f32>() / coaches.len() as f32 };
    let capacity = 6.0 + 14.0 * smart + 6.0 * knowledge;
    let over = (complexity - capacity).max(0.0) / capacity.max(1.0);
    let rate = ((0.7 + 0.6 * knowledge) * (1.0 - 0.6 * over.min(1.0))).clamp(0.3, 1.4);
    (complexity, capacity, rate)
}

/// A rough count of what the players have to remember: detailed team
/// instructions, roles away from the standard, individual instructions,
/// match-plan rules, routines and opposition instructions.
pub fn tactic_complexity(t: &crate::tactics::Tactic) -> f32 {
    let i = &t.instructions;
    let base = crate::tactics::Instructions::balanced();
    let mut n = i.advanced.changed() as f32;
    let simple = [
        i.focus != base.focus,
        i.reception != base.reception,
        i.dribbling != base.dribbling,
        i.support_runs != base.support_runs,
        i.patience != base.patience,
        i.shots != base.shots,
        i.cross_style != base.cross_style,
        i.build_up != base.build_up,
        i.distribution != base.distribution,
        i.gk_target != base.gk_target,
        i.on_loss != base.on_loss,
        i.on_win != base.on_win,
        i.line_behaviour != base.line_behaviour,
        i.trap != base.trap,
        i.cross_engagement != base.cross_engagement,
        i.prevent_short_gk,
        i.tight_marking,
    ];
    n += simple.iter().filter(|&&b| b).count() as f32 * 0.7;
    let slots = t.slots();
    let oop = t.oop_slots();
    for (k, plan) in t.slot_plans().iter().enumerate() {
        if plan.role != default_role(slots[k].position) {
            n += 0.5;
        }
        if plan.oop(oop[k].position) != default_role(oop[k].position) {
            n += 0.4;
        }
        if plan.instructions != crate::tactics::PlayerInstructions::default() {
            n += 0.4;
        }
    }
    if t.oop_formation.as_ref().is_some_and(|o| *o != t.formation) || !t.oop_shape.is_empty() {
        n += 2.0;
    }
    n += 0.5 * t.match_plan.rules.len() as f32;
    n += 0.5 * t.set_pieces.routines.len() as f32;
    n += 0.2 * t.opposition.len() as f32;
    n
}

/// How familiar a player is with a role, 0 to 1.
pub fn role_familiarity(t: &Training, id: Id, natural: Position, role: Role) -> f32 {
    if role == default_role(natural) {
        return 1.0;
    }
    t.roles.get(&id).and_then(|v| v.iter().find(|(r, _)| *r == role)).map(|x| x.1).unwrap_or(0.5)
}

pub(crate) fn learn_role(t: &mut Training, id: Id, natural: Position, role: Role, amount: f32) {
    if role == default_role(natural) {
        return;
    }
    let v = t.roles.entry(id).or_default();
    match v.iter_mut().find(|(r, _)| *r == role) {
        Some(x) => x.1 = (x.1 + amount).min(1.0),
        None => v.push((role, (0.5 + amount).min(1.0))),
    }
}

/// Team familiarity with a tactic: the in-possession formation and, when it
/// differs, the out-of-possession one.
pub fn team_familiarity(t: &Training, formation: &str, oop: Option<&str>) -> f32 {
    let f = |name: &str| t.familiarity.get(name).copied().unwrap_or(0.4);
    match oop {
        Some(o) if o != formation => (f(formation) + f(o)) / 2.0,
        _ => f(formation),
    }
}

/// Each player's roles in the club's current plan: the chosen line-up, else
/// the last match's starters.
pub(crate) fn current_roles(career: &Career) -> Vec<(Id, Position, Role, Role)> {
    let club = career.club_id;
    let mut out = Vec::new();
    if let Some(cs) = career.clubs.get(&club) {
        let (ip, oop, plans) = (cs.tactic.slots(), cs.tactic.oop_slots(), cs.tactic.slot_plans());
        if cs.tactic.lineup.len() == ip.len() && !cs.tactic.auto_select {
            for (k, id) in cs.tactic.lineup.iter().enumerate() {
                if let Some(id) = id {
                    out.push((*id, ip[k].position, plans[k].role, plans[k].oop(oop[k].position)));
                }
            }
            return out;
        }
    }
    if let Some(m) = &career.last_match {
        for sheet in [&m.home, &m.away].into_iter().filter(|s| s.club_id == club) {
            for (k, p) in sheet.starters.iter().enumerate() {
                if let Some(plan) = sheet.plans.get(k) {
                    out.push((p.id, p.natural_position, plan.role, plan.oop(sheet.oop_slot(k).position)));
                }
            }
        }
    }
    out
}

/// Daily chance of a training injury.
pub(crate) mod injury {
    crate::knobs! {
        KNOBS in "medical.training", group "medical", section "Injuries in training";
        /// Daily training injury chance per unit of risk.
        pub BASE: f32 = 0.004;
        /// Routine training baseline risk on an active day (before overload and intensity multipliers).
        pub BASELINE: f32 = 0.35;
        /// Workload spike: risk starts when this week's load is this many times the usual (the ratio counts up to 2).
        pub SPIKE_FROM: f32 = 1.3;
        pub SPIKE_WEIGHT: f32 = 3.0;
        /// Tiredness: risk starts below this condition.
        pub TIRED_BELOW: f32 = 0.7;
        pub TIRED_WEIGHT: f32 = 4.0;
        /// Risk multipliers for Light and Hard team intensity, and Extra individual work.
        pub LIGHT_MULT: f32 = 0.65;
        pub HARD_MULT: f32 = 1.75;
        pub EXTRA_MULT: f32 = 1.4;
        /// Proneness scales risk as proneness / this, never below FLOOR.
        pub PRONENESS_NORMAL: f32 = 50.0;
        pub PRONENESS_FLOOR: f32 = 0.2;
    }
}

pub fn injury_chance(ratio: f32, condition: f32, intensity: Intensity, load: PlayerLoad, proneness: f32, medical: f32) -> f32 {
    use injury as K;
    let load_mult = match load {
        PlayerLoad::Rest => 0.0,
        PlayerLoad::Light => 0.75,
        PlayerLoad::Normal => 1.0,
        PlayerLoad::Extra => K::EXTRA_MULT(),
    };
    if load_mult == 0.0 {
        return 0.0;
    }
    let intensity_mult = match intensity {
        Intensity::Light => K::LIGHT_MULT(),
        Intensity::Normal => 1.0,
        Intensity::Hard => K::HARD_MULT(),
    };
    let spike = (ratio.min(2.0) - K::SPIKE_FROM()).max(0.0) * K::SPIKE_WEIGHT();
    let tired = (K::TIRED_BELOW() - condition).max(0.0) * K::TIRED_WEIGHT();
    K::BASE() * (K::BASELINE() + spike + tired) * intensity_mult * load_mult * (proneness / K::PRONENESS_NORMAL()).max(K::PRONENESS_FLOOR()) * medical
}

/// The fitness staff speak up once when a player becomes tiring or jaded.
fn jaded_warnings(world: &World, career: &mut Career) {
    let mut notes = Vec::new();
    for (id, pt) in career.training.players.iter_mut() {
        let now = Freshness::of(pt.jaded);
        if now == Freshness::Fresh {
            pt.warned = Freshness::Fresh;
            continue;
        }
        let worse = matches!((pt.warned, now), (Freshness::Fresh, _) | (Freshness::Tiring, Freshness::Jaded));
        if worse {
            pt.warned = now;
            if let Some(p) = world.player(*id) {
                notes.push((p.person.full_name(), now));
            }
        }
    }
    for (name, now) in notes {
        let (subject, body) = match now {
            Freshness::Jaded => (
                format!("{name} is jaded"),
                format!(
                    "{name} has played a lot of football and is jaded: he is slower to recover, flags late in matches and is more likely to pick up a knock. \
                     A week on Rest (Training > Players, Load) or a few games out of the side would freshen him up."
                ),
            ),
            _ => (
                format!("{name} is tiring"),
                format!("{name} is starting to feel the matches in his legs. Nothing serious yet, but a lighter week or a game on the bench soon would keep him fresh."),
            ),
        };
        career.message("Fitness team", &subject, body);
    }
}

/// Workload, sharpness and familiarity after a match the club played.
pub fn after_match(career: &mut Career, sheet: &TeamSheet, won: bool, outcome: &MatchOutcome) {
    let (club_id, formation) = (sheet.club_id, sheet.formation.as_str());
    if career.training.club_id != Some(club_id) {
        return;
    }
    // Playing a role teaches it.
    for (k, p) in sheet.starters.iter().enumerate() {
        let Some(plan) = sheet.plans.get(k) else { continue };
        let share = outcome.players.iter().find(|l| l.id == p.id).map(|l| f32::from(l.minutes.min(90)) / 90.0).unwrap_or(0.0);
        let oop = plan.oop(sheet.oop_slot(k).position);
        // Bright players pick a new role up faster.
        let a = &p.attributes;
        let smart = (f32::from(a.decisions) + f32::from(a.anticipation) + f32::from(a.teamwork)) / 300.0;
        let rate = 0.06 * share * (0.6 + 0.8 * smart.clamp(0.0, 1.0));
        learn_role(&mut career.training, p.id, p.natural_position, plan.role, rate);
        learn_role(&mut career.training, p.id, p.natural_position, oop, rate);
    }
    let oop_formation = career.clubs.get(&club_id).and_then(|c| c.tactic.oop_formation.clone()).filter(|o| o != formation);
    if let Some(o) = oop_formation {
        let fam = career.training.familiarity.entry(o).or_insert(0.4);
        *fam = (*fam + 0.03).min(1.0);
    }
    let date = career.date;
    let nf_of = |id: Id| -> f32 {
        sheet
            .starters
            .iter()
            .chain(sheet.bench.iter())
            .find(|p| p.id == id)
            .map(|p| f32::from(p.attributes.natural_fitness.max(1)) / 100.0)
            .unwrap_or(0.5)
    };
    let t = &mut career.training;
    let players = &mut career.players;
    for line in &outcome.players {
        if let Some(pt) = t.players.get_mut(&line.id) {
            let share = f32::from(line.minutes) / 90.0;
            let load = MATCH_LOAD() * share;
            pt.acute = pt.acute * 6.0 / 7.0 + load / 7.0;
            pt.chronic = pt.chronic * 27.0 / 28.0 + load / 28.0;
            pt.sharpness = (pt.sharpness + day::SHARPNESS_MATCH() * share).min(1.0);
            if line.minutes >= 45 {
                pt.played_on = Some(date);
            }
            if line.minutes > 0 {
                let congested = pt.last_match.is_some_and(|d| d.days_until(date) <= jaded::CONGESTED_DAYS());
                let nf_mult = (1.25 - 0.50 * nf_of(line.id)).clamp(0.75, 1.25);
                let add = jaded::PER_MATCH() * share.min(1.3) * nf_mult * if congested { 1.0 + jaded::CONGESTED_EXTRA() } else { 1.0 };
                pt.jaded = (pt.jaded + add).min(1.0);
                pt.last_match = Some(date);
            }
            let s = players.entry(line.id).or_default();
            s.jaded = pt.jaded;
            s.sharpness = pt.sharpness;
            s.last_match = pt.last_match;
            // Matches teach the game too.
            for a in ["decisions", "composure", "teamwork", "concentration"] {
                if let Some(i) = Attributes::NAMES.iter().position(|n| *n == a) {
                    if pt.work.len() > i {
                        pt.work[i] += day::MATCH_LEARNING() * share;
                    }
                }
            }
        }
    }
    let fam = t.familiarity.entry(formation.to_string()).or_insert(0.4);
    *fam = (*fam + day::MATCH_FAMILIARITY()).min(1.0);
    super::familiarity::after_match(t);
    let d = &mut t.drilled;
    for v in [&mut d.in_possession, &mut d.out_of_possession, &mut d.pressing, &mut d.build_up, &mut d.transition, &mut d.set_pieces] {
        *v = (*v + day::MATCH_DRILL()).min(1.0);
    }
    if won {
        t.cohesion = (t.cohesion + day::WIN_COHESION()).min(1.0);
    }
}

/// Jadedness and match sharpness after a match for an AI-run club.
pub fn ai_after_match(career: &mut Career, sheet: &TeamSheet, outcome: &MatchOutcome) {
    let date = career.date;
    for line in &outcome.players {
        let Some(p) = sheet.starters.iter().chain(sheet.bench.iter()).find(|p| p.id == line.id) else {
            continue;
        };
        let share = f32::from(line.minutes) / 90.0;
        let s = career.players.entry(line.id).or_default();
        s.sharpness = (s.sharpness + day::SHARPNESS_MATCH() * share).min(1.0);
        if line.minutes > 0 {
            let congested = s.last_match.is_some_and(|d| d.days_until(date) <= jaded::CONGESTED_DAYS());
            let nf = f32::from(p.attributes.natural_fitness.max(1)) / 100.0;
            let nf_mult = (1.25 - 0.50 * nf).clamp(0.75, 1.25);
            let add = jaded::PER_MATCH() * share.min(1.3) * nf_mult * if congested { 1.0 + jaded::CONGESTED_EXTRA() } else { 1.0 };
            s.jaded = (s.jaded + add).min(1.0);
            s.last_match = Some(date);
        }
    }
}

/// Tweaks the club's team sheet for the match: sharpness, familiarity,
/// drilled set pieces and opponent preparation. A neutral state changes
/// nothing.
pub fn match_effects(world: &World, career: &Career, sheet: &mut TeamSheet) {
    let t = &career.training;
    if !career.seat.at_club() || career.sacked || t.club_id != Some(sheet.club_id) {
        ai_match_effects(world, career, sheet);
        return;
    }
    let oop = career.clubs.get(&sheet.club_id).and_then(|c| c.tactic.oop_formation.clone());
    sheet.drill = t.drilled;
    super::familiarity::effects(t, sheet);
    let fam = team_familiarity(t, &sheet.formation, oop.as_deref());
    let fam_pen = ((matchday::FAMILIAR_FROM() - fam).max(0.0) / matchday::FAMILIAR_FROM()) * matchday::FAMILIAR_PENALTY();
    // Players new to their roles read the game a little slower.
    let role_pen: Vec<f32> = sheet
        .starters
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let Some(plan) = sheet.plans.get(k) else { return 0.0 };
            let oop = plan.oop(sheet.oop_slot(k).position);
            let f = role_familiarity(t, p.id, p.natural_position, plan.role).min(role_familiarity(t, p.id, p.natural_position, oop));
            ((matchday::ROLE_FROM() - f).max(0.0) / matchday::ROLE_FROM()) * matchday::ROLE_PENALTY()
        })
        .collect();
    // Today's light sessions happen before kick-off.
    let today: Vec<Session> = t.schedule[usize::from(career.date.weekday())].iter().copied().filter(|s| s.load() <= 1.0).collect();
    let drilled = t.recent.iter().flatten().chain(today.iter()).filter(|s| **s == Session::SetPieces).count();
    let set_bonus: u8 = match drilled {
        0 | 1 => 0,
        2 => matchday::SET_PIECE_TWO(),
        _ => matchday::SET_PIECE_MORE(),
    };
    let prepared = t.recent.iter().rev().take(1).flatten().chain(today.iter()).any(|s| *s == Session::OpponentReview);
    let cohesion_pen = ((matchday::COHESION_FROM() - t.cohesion).max(0.0) / matchday::COHESION_FROM()) * matchday::COHESION_PENALTY();
    let scale = |v: u8, f: f32| -> u8 { ((f32::from(v) * (1.0 - f)).round() as i32).clamp(1, 99) as u8 };
    for (k, p) in sheet.starters.iter_mut().chain(sheet.bench.iter_mut()).enumerate() {
        let rp = role_pen.get(k).copied().unwrap_or(0.0);
        if rp > 0.0 {
            let a = &mut p.attributes;
            a.positioning = scale(a.positioning, rp);
            a.decisions = scale(a.decisions, rp);
            a.off_ball = scale(a.off_ball, rp);
        }
        let excess = t.players.get(&p.id).map(|x| jaded_excess(x.jaded)).unwrap_or(0.0);
        if excess > 0.0 {
            let pen = excess * jaded::MATCH_PENALTY();
            let a = &mut p.attributes;
            a.stamina = scale(a.stamina, pen);
            a.work_rate = scale(a.work_rate, pen);
            a.acceleration = scale(a.acceleration, pen);
            a.decisions = scale(a.decisions, pen);
        }
        let hard_recent = t.players.get(&p.id).map(|x| x.hard_days.count_ones() as f32).unwrap_or(0.0);
        if hard_recent > 0.0 {
            p.condition = (p.condition - hard_recent * matchday::HARD_PRE_MATCH_COND()).max(day::MIN_CONDITION());
        }
        let raw_sharp = t.players.get(&p.id).map(|x| x.sharpness).unwrap_or(1.0);
        let sharp = (raw_sharp - hard_recent * matchday::HARD_PRE_MATCH_SHARP()).max(0.0);
        let sharp_pen = ((matchday::SHARP_FROM() - sharp).max(0.0) / matchday::SHARP_FROM()) * matchday::SHARP_PENALTY();
        let a = &mut p.attributes;
        if sharp_pen > 0.0 {
            a.composure = scale(a.composure, sharp_pen);
            a.decisions = scale(a.decisions, sharp_pen);
            a.first_touch = scale(a.first_touch, sharp_pen);
            a.finishing = scale(a.finishing, sharp_pen);
            a.passing = scale(a.passing, sharp_pen);
        }
        if fam_pen > 0.0 {
            a.positioning = scale(a.positioning, fam_pen);
            a.teamwork = scale(a.teamwork, fam_pen);
            a.off_ball = scale(a.off_ball, fam_pen);
            a.decisions = scale(a.decisions, fam_pen);
        }
        if cohesion_pen > 0.0 {
            a.teamwork = scale(a.teamwork, cohesion_pen);
        }
        a.corners = a.corners.saturating_add(set_bonus).min(99);
        a.free_kick_taking = a.free_kick_taking.saturating_add(set_bonus).min(99);
        a.penalty_taking = a.penalty_taking.saturating_add(set_bonus).min(99);
        if prepared {
            a.concentration = a.concentration.saturating_add(matchday::REVIEW_CONCENTRATION()).min(99);
        }
    }
}

/// AI clubs are not fully drilled either: how well a side knows its tactic
/// comes from its manager's coaching (and drops under a new one), players
/// who rarely play are short of sharpness, and a summer of new signings
/// costs cohesion. Before, only the human club ever paid these penalties.
fn ai_match_effects(world: &World, career: &Career, sheet: &mut TeamSheet) {
    let club = sheet.club_id;
    let manager = world.club_staff(club).find(|s| s.role == StaffRole::Manager);
    let q = manager.map(|m| (f32::from(m.attributes.tactical) + f32::from(m.attributes.coaching)) / 200.0).unwrap_or(0.55);
    let new_boss = career.pds.teams.get(&club).is_some_and(|v| v.iter().any(|s| s.kind == crate::pds::Kind::NewManagerBounce));
    let base = (0.74 + 0.26 * q - if new_boss { 0.12 } else { 0.0 }).clamp(0.6, 1.0);
    let set = (0.7 + 0.3 * manager.map(|m| f32::from(m.attributes.set_pieces) / 100.0).unwrap_or(0.5)).min(1.0);
    let d = &mut sheet.drill;
    d.in_possession = d.in_possession.min(base);
    d.out_of_possession = d.out_of_possession.min(base);
    d.pressing = d.pressing.min((base + 0.04).min(1.0));
    d.build_up = d.build_up.min(base);
    d.transition = d.transition.min((base + 0.04).min(1.0));
    d.set_pieces = d.set_pieces.min(set);
    let fam = if new_boss { 0.7 } else { (0.82 + 0.2 * q).min(1.0) };
    let fam_pen = ((matchday::FAMILIAR_FROM() - fam).max(0.0) / matchday::FAMILIAR_FROM()) * matchday::FAMILIAR_PENALTY();
    let games = crate::career::pds::context::results(career, club).len() as f32;
    let since = career.date.add_days(-180);
    let signings = career.market.history.iter().filter(|n| n.to == Some(club) && n.date >= since).count() as f32;
    let cohesion = super::dynamics::club_cohesion(career, club).map(|c| f32::from(c) / 100.0).unwrap_or_else(|| (0.85 - 0.03 * signings).max(0.2));
    let cohesion_pen = ((0.5 - cohesion).max(0.0) / 0.5) * 0.05;
    let scale = |v: u8, f: f32| -> u8 { ((f32::from(v) * (1.0 - f)).round() as i32).clamp(1, 99) as u8 };
    for p in sheet.starters.iter_mut().chain(sheet.bench.iter_mut()) {
        let state = career.players.get(&p.id);
        let excess = state.map(|s| jaded_excess(s.jaded)).unwrap_or(0.0);
        if excess > 0.0 {
            let pen = excess * jaded::MATCH_PENALTY();
            let a = &mut p.attributes;
            a.stamina = scale(a.stamina, pen);
            a.work_rate = scale(a.work_rate, pen);
            a.acceleration = scale(a.acceleration, pen);
            a.decisions = scale(a.decisions, pen);
        }
        let sharp = state.map(|s| s.sharpness).unwrap_or_else(|| if games < 3.0 { 0.9 } else { 0.55 });
        let sharp_pen = ((matchday::SHARP_FROM() - sharp).max(0.0) / matchday::SHARP_FROM()) * matchday::SHARP_PENALTY();
        let a = &mut p.attributes;
        if sharp_pen > 0.0 {
            a.composure = scale(a.composure, sharp_pen);
            a.decisions = scale(a.decisions, sharp_pen);
            a.first_touch = scale(a.first_touch, sharp_pen);
            a.finishing = scale(a.finishing, sharp_pen);
            a.passing = scale(a.passing, sharp_pen);
        }
        if fam_pen > 0.0 {
            a.positioning = scale(a.positioning, fam_pen);
            a.teamwork = scale(a.teamwork, fam_pen);
            a.off_ball = scale(a.off_ball, fam_pen);
            a.decisions = scale(a.decisions, fam_pen);
        }
        if cohesion_pen > 0.0 {
            a.teamwork = scale(a.teamwork, cohesion_pen);
        }
    }
}

// ---------------------------------------------------------------- weeks

/// Position-specific peak/decline age offset relative to standard strikers/attacking mids.
pub(crate) fn position_peak_offset(pos: Position) -> i32 {
    match pos {
        Position::GK => 4,
        Position::CB | Position::DM | Position::CM => 2,
        Position::ST | Position::AM => 0,
        Position::LW | Position::RW | Position::LB | Position::RB => -1,
    }
}

/// (early_growth_mult, growth_end_shift, decline_start_shift) for a development archetype.
pub(crate) fn curve_offsets(curve: DevelopmentCurve) -> (f64, i32, i32) {
    match curve {
        DevelopmentCurve::EarlyBloomer => (1.25, -2, -2),
        DevelopmentCurve::Standard => (1.00, 0, 0),
        DevelopmentCurve::LateBloomer => (0.85, 3, 1),
        DevelopmentCurve::Longevity => (0.95, 1, 3),
    }
}

fn trait_norm(v: u8) -> f64 {
    if v == 0 {
        0.5
    } else {
        f64::from(v) / 100.0
    }
}

/// PDS growth multiplier from active player and team mental/emotional states.
fn pds_growth_factor(career: &Career, player_id: Id, club_id: Option<Id>, declining: bool) -> f64 {
    if career.pds.off {
        return 1.0;
    }
    use crate::pds::Kind;
    let mut delta = 0.0f64;
    if let Some(states) = career.pds.players.get(&player_id) {
        for s in states {
            if declining {
                match s.kind {
                    Kind::Burnout | Kind::FearOfInjury | Kind::Exiled | Kind::Hungover => delta += 0.14,
                    Kind::LastDance | Kind::Inspired | Kind::PointToProve | Kind::Motivated => delta -= 0.14,
                    _ => {}
                }
            } else {
                match s.kind {
                    Kind::MentorsWord | Kind::Inspired | Kind::PointToProve => delta += 0.16,
                    Kind::Motivated | Kind::SettledIn | Kind::FaithRestored | Kind::ConfidenceBoost | Kind::Buzzing => delta += 0.10,
                    Kind::Burnout | Kind::Exiled | Kind::Homesick | Kind::WantsOut => delta -= 0.24,
                    Kind::Distracted | Kind::Complacent | Kind::Hungover | Kind::FearOfInjury | Kind::Frustrated | Kind::Unsettled => delta -= 0.14,
                    _ => {}
                }
            }
        }
    }
    if let Some(states) = club_id.and_then(|c| career.pds.teams.get(&c)) {
        for s in states {
            if !declining {
                match s.kind {
                    Kind::GoldenGeneration => delta += 0.18,
                    Kind::UnitedDressingRoom | Kind::Momentum => delta += 0.08,
                    Kind::DividedDressingRoom | Kind::HolidayMode => delta -= 0.12,
                    _ => {}
                }
            }
        }
    }
    if declining {
        (1.0 + delta).clamp(0.75, 1.30)
    } else {
        (1.0 + delta).clamp(0.50, 1.35)
    }
}

/// Expected yearly change of a player's attributes, before weekly training
/// modifiers: varies by position peak window, individual development archetype,
/// personality/mental attributes, playing time, and a modest season luck roll.
fn yearly_change(p: &Player, age: u32, play: f64, luck: f64) -> f64 {
    let headroom = f64::from(p.hidden.potential.saturating_sub(p.ability));
    let prof = trait_norm(p.hidden.personality.professionalism);
    let amb = trait_norm(p.hidden.personality.ambition);
    let det = f64::from(p.attributes.determination.max(1)) / 100.0;
    let wr = f64::from(p.attributes.work_rate.max(1)) / 100.0;
    let res = trait_norm(p.hidden.personality.resilience);

    let curve = p.hidden.development_curve.effective(p.id);
    let pos_shift = position_peak_offset(p.position);
    let (early_mult, grow_shift, decl_shift) = curve_offsets(curve);

    let fast_end = (21 + grow_shift + (pos_shift / 2)).clamp(19, 25);
    let slow_end = (24 + grow_shift + (pos_shift / 2)).clamp(22, 28);
    let decline_start = (30 + pos_shift + decl_shift).clamp(27, 37);

    // Personality & mental attributes dominate growth rate (0.55x..1.50x);
    // luck provides modest seasonal variance (0.85x..1.15x) instead of overshadowing traits.
    let drive = 0.55 + 0.35 * prof + 0.25 * amb + 0.20 * det + 0.15 * wr;
    let luck_mult = 0.85 + 0.30 * luck;
    let age_i = age as i32;

    if age_i <= fast_end {
        let rate = if age_i <= 18 { 0.16 } else { 0.20 };
        let raw = headroom * rate * early_mult * luck_mult * drive * (0.40 + 0.60 * play);
        if age_i <= 18 { raw.min(5.5) } else { raw.min(7.0) }
    } else if age_i <= slow_end {
        (headroom * 0.14 * luck_mult * drive * (0.40 + 0.60 * play)).min(5.0)
    } else if age_i < decline_start {
        // Peak plateau: players with remaining headroom can still squeeze out
        // modest late gains; players already at potential stay stable.
        if headroom > 0.0 {
            (headroom * 0.05 * drive * play).min(2.5)
        } else {
            0.0
        }
    } else {
        // Decline: professionalism and resilience help hold off the drop.
        let resist = (1.20 - 0.30 * prof - 0.15 * res).clamp(0.65, 1.25);
        let years_past = age_i - decline_start;
        let base_drop = match years_past {
            0..=1 => 0.7 + 1.1 * luck,
            2..=3 => 1.3 + 1.8 * luck,
            _ => 2.1 + 2.4 * luck,
        };
        -(base_drop * resist)
    }
}

/// How the change spreads over attributes (the old yearly weights).
fn base_weight(name: &str, age: u32, declining: bool) -> f64 {
    if declining {
        if PHYSICAL.contains(&name) {
            1.6
        } else if MENTAL.contains(&name) {
            -0.3
        } else {
            0.7
        }
    } else if PHYSICAL.contains(&name) && age >= 24 {
        0.4
    } else {
        1.0
    }
}

fn season_start(career: &Career) -> Option<Date> {
    career.season.fixtures.iter().map(|f| f.date).min()
}

/// Share of a full season's minutes played so far, 0 to 1.
/// Includes partial match-experience credit from U18 and U21/Reserves fixtures (U3.1, U3.2)
/// and from the real youth competitions (`youth::Youth::credit_minutes`).
fn play_share(career: &Career, id: Id, today: Date, start: Option<Date>) -> f64 {
    let senior_mins = career.players.get(&id).map(|s| s.minutes).unwrap_or(0);
    let u18_mins = u32::from(career.extra.develop.youth_lines.get(&id).map(|l| l.apps).unwrap_or(0)) * 50;
    let u21_mins = u32::from(career.extra.develop.u21_lines.get(&id).map(|l| l.apps).unwrap_or(0)) * 65;
    // Real youth league minutes count for every club's players; for the
    // career club they are also in the academy lines, so take the larger.
    let minutes = senior_mins + (u18_mins + u21_mins).max(career.youth.credit_minutes(id));
    let Some(start) = start else { return 0.5 };
    let weeks = (start.days_until(today) as f64 / 7.0).max(0.0);
    if weeks < 3.0 {
        return 0.5;
    }
    let expected = 2200.0 * (weeks / 40.0).min(1.0);
    (f64::from(minutes) / expected).min(1.0)
}

/// One week of growth and decline for every player in the world. Called at
/// the end of each Sunday.
pub fn weekly(world: &mut World, career: &mut Career) {
    ensure(world, career);
    let today = career.date;
    let year = career.season.year;
    let club = career.club_id;
    let start = season_start(career);
    let q = quality(world, &career.training, club);
    // Academy players are coached by the youth staff instead.
    let academy_factor = super::academy::growth_factor(world, career, club);
    // The training ground and equipment (1.0 at the tier's usual level).
    let facility_factor = super::facilities::training_factor(world, career, club);
    // Everybody at the club gets strong in the same gym.
    let gym_factor = super::facilities::gym_factor(world, career, club);
    let academy: std::collections::BTreeSet<Id> = world.squad(club).filter(|p| super::academy::trains_in_academy(career, p)).map(|p| p.id).collect();
    let club_reps: BTreeMap<Id, u8> = world.clubs.iter().map(|c| (c.id, c.reputation)).collect();
    // Moved players' values still carry their old club's standing for a while.
    let value_rep = career.market.value_rep.clone();
    let value_rep_ref = &value_rep;
    let seed = career.seed;
    let mut report = std::mem::take(&mut career.training.current);
    report.week_ending = Some(today);
    report.plan = plan_name(&career.training);
    let names = Attributes::NAMES;
    // Roles and units for the user's players, worked out before borrowing.
    let units: BTreeMap<Id, Unit> = world.squad(club).map(|p| (p.id, unit_of(&career.training, p))).collect();
    let mentors: BTreeMap<Id, (u8, u8)> = world.squad(club).map(|p| (p.id, (p.hidden.personality.professionalism, p.hidden.personality.ambition))).collect();
    let prev_ratings: BTreeMap<Id, f32> = career.training.last_ratings.clone();
    let mut week_ratings: BTreeMap<Id, (f32, f32)> = BTreeMap::new();
    let mut loads = Vec::new();
    // The career club's players first, one by one (their training report
    // and plans change as they go)...
    for p in world.players.iter_mut().filter(|p| p.club_id == Some(club)) {
        let age = p.person.birth_date.age_on(today);
        let luck = Rng::new(seed).fork(&format!("dev-{year}-{}", p.id)).f64();
        let play = play_share(career, p.id, today, start);
        let base_weekly = yearly_change(p, age, play, luck) / 52.0;
        let declining = base_weekly < 0.0;
        let pds_mult = pds_growth_factor(career, p.id, p.club_id, declining);
        let weekly = base_weekly * pds_mult;
        // Determination & curiosity boost growth; natural fitness slows physical decline.
        let det = f64::from(p.attributes.determination.max(1));
        let cur = trait_norm(p.hidden.personality.curiosity);
        let nf = f64::from(p.attributes.natural_fitness.max(1));
        let personal = |name: &str| -> f64 {
            if !declining {
                let base = 0.85 + 0.30 * det / 100.0;
                if MENTAL.contains(&name) {
                    base * (0.90 + 0.25 * cur)
                } else {
                    base
                }
            } else if PHYSICAL.contains(&name) {
                1.25 - 0.50 * nf / 100.0
            } else {
                1.0
            }
        };
        let mut rng = Rng::new(seed).fork(&format!("week-{today}-{}", p.id));
        let mut values: Vec<i32> = p.attributes.values().into_iter().map(i32::from).collect();
        let mut changed = false;
        {
            let Some(pt) = career.training.players.get_mut(&p.id) else { continue };
            // Saves from before the attribute expansion have shorter lists.
            pt.progress.resize(names.len(), 0.0);
            pt.work.resize(names.len(), 0.0);
            let unit = units.get(&p.id).copied().unwrap_or(Unit::FrontLine);
            let days = f64::from(pt.days_trained.min(6)) / 5.0;
            let volume = days.clamp(0.0, 1.2);
            let intensity = career.training.intensity.growth() * pt.load.growth();
            let mentor = pt.mentor.and_then(|m| mentors.get(&m)).copied();
            let mentor_boost = if mentor.is_some() { 1.05 } else { 1.0 };
            // Total weight across attributes stays the old one; the week's
            // work decides where it goes.
            let mean_work = (pt.work.iter().sum::<f32>() / names.len() as f32).max(0.001);
            let mut weights: Vec<f64> = Vec::with_capacity(names.len());
            for (i, name) in names.iter().enumerate() {
                let w = base_weight(name, age, declining);
                let e = 0.4 + 0.6 * f64::from(pt.work.get(i).copied().unwrap_or(0.0) / mean_work);
                weights.push(w * if pt.work.iter().all(|x| *x == 0.0) { 1.0 } else { e });
            }
            let base_total: f64 = names.iter().map(|n| base_weight(n, age, declining)).sum();
            let new_total: f64 = weights.iter().sum();
            let norm = if new_total.abs() > 1e-9 { base_total / new_total } else { 1.0 };
            let growth_mult = volume * intensity * mentor_boost;
            let mut week_delta_sum: f32 = 0.0;
            for (i, name) in names.iter().enumerate() {
                let cat = category_of(name, unit);
                let coach = if academy.contains(&p.id) { academy_factor } else { coach_factor(q.get(&cat).copied().unwrap_or(50.0)) * facility_factor };
                let coach = if Session::Power.attributes(unit).contains(name) { coach * gym_factor } else { coach };
                let w = weights[i] * norm;
                let mut d = weekly * w * personal(name);
                if declining {
                    d *= (1.6 - 0.6 * growth_mult * coach).clamp(0.6, 1.3);
                } else {
                    d *= growth_mult * coach;
                }
                let at_cap = !declining && p.ability >= p.hidden.potential;
                let noise = rng.normal(0.0, if at_cap { 0.03 } else { 0.06 });
                d += if at_cap { noise.min(0.0) } else { noise };
                week_delta_sum += d as f32;
                let acc = &mut pt.progress[i];
                *acc += d as f32;
                while *acc >= 1.0 {
                    *acc -= 1.0;
                    if !at_cap && values[i] < 99 {
                        values[i] += 1;
                        pt.season_change += 1;
                        report.changes.push((p.id, name.to_string(), 1));
                        changed = true;
                    }
                }
                while *acc <= -1.0 {
                    *acc += 1.0;
                    if values[i] > 1 {
                        values[i] -= 1;
                        pt.season_change -= 1;
                        report.changes.push((p.id, name.to_string(), -1));
                        changed = true;
                    }
                }
            }
            // A new position.
            if let Some((pos, prog)) = pt.learn {
                let versatility = f64::from(p.hidden.versatility.max(1));
                let coop = trait_norm(p.hidden.personality.cooperativeness);
                let speed = 0.035
                    * (0.6 + 0.4 * f64::from(p.attributes.decisions) / 100.0)
                    * volume.max(0.3)
                    * (0.75 + 0.5 * versatility / 100.0)
                    * (0.85 + 0.30 * coop);
                let near = Unit::for_position(pos) == Unit::for_position(p.position);
                let next = prog + (speed * if near { 1.4 } else { 1.0 }) as f32;
                if next >= 1.0 {
                    pt.learn = None;
                    let now = p.familiarity_in(pos).max(crate::model::ACCOMPLISHED() + 5);
                    crate::attrs::set_familiarity(p, pos, now);
                    report.learned.push((p.id, pos));
                } else {
                    pt.learn = Some((pos, next));
                    // Familiarity climbs with the lessons.
                    let partial = (f64::from(next) * f64::from(crate::model::ACCOMPLISHED() - 1)) as u8;
                    if p.position != pos && partial > p.familiarity_in(pos) {
                        crate::attrs::set_familiarity(p, pos, partial);
                    }
                }
            }
            // Mentoring rubs off (cooperative youngsters absorb more from mentors).
            if let Some((prof, _)) = mentor {
                let coop = trait_norm(p.hidden.personality.cooperativeness);
                let rub_chance = (0.15 + 0.25 * coop).clamp(0.15, 0.40);
                if prof > p.hidden.personality.professionalism && rng.chance(rub_chance) {
                    p.hidden.personality.professionalism += 1;
                }
            }
            if pt.days_trained > 0 {
                let prof_n = (f32::from(p.hidden.personality.professionalism) - 50.0) / 50.0;
                let det_n = (f32::from(p.attributes.determination) - 50.0) / 50.0;
                let att_score = (f32::from(pt.days_trained.min(6)) / 5.0 - 0.8) * 1.1;
                let prog_score = (week_delta_sum * 1.6).clamp(-0.85, 1.35);
                let fresh_score = (pt.sharpness - 0.72) * 0.55 - jaded_excess(pt.jaded) * 0.95;
                let jitter = (rng.normal(0.0, 0.32) as f32).clamp(-0.65, 0.65);
                let raw = (6.85 + att_score + prof_n * 0.65 + det_n * 0.35 + prog_score + fresh_score + jitter).clamp(4.4, 9.75);
                let rating = (raw * 20.0).round() / 20.0;
                let delta = prev_ratings.get(&p.id).map(|prev| rating - *prev).unwrap_or(0.0);
                week_ratings.insert(p.id, (rating, delta));
            }
            loads.push(pt.acute);
            pt.work.iter_mut().for_each(|w| *w = 0.0);
            pt.days_trained = 0;
        }
        if changed {
            // Apply ability delta from attribute changes so imported real-world
            // specialists keep their authentic Year-1 OVR without ratcheting
            // potential upward via weekly noise.
            let before_calc = ability_for(p.position, &p.attributes);
            p.attributes = Attributes::from_values(&values.iter().map(|v| *v as u8).collect::<Vec<_>>());
            let after_calc = ability_for(p.position, &p.attributes);
            let diff = i32::from(after_calc) - i32::from(before_calc);
            let ceiling = p.ability.max(p.hidden.potential);
            let next_ability = (i32::from(p.ability) + diff).clamp(1, i32::from(ceiling)) as u8;
            p.ability = next_ability;
            let club_rep = value_rep_ref.get(&p.id).copied().or_else(|| p.club_id.and_then(|cid| club_reps.get(&cid).copied()));
            p.value = market_value_with_rep(p, age, club_rep);
        }
    }
    // ...then every other player in the world, each on his own with his own
    // dice, on all cores.
    let career_ref = &*career;
    let club_reps_ref = &club_reps;
    crate::par::each_mut(&mut world.players, 256, |p| {
        if p.club_id == Some(club) {
            return;
        }
        let career = career_ref;
        let age = p.person.birth_date.age_on(today);
        let luck = Rng::new(seed).fork(&format!("dev-{year}-{}", p.id)).f64();
        let play = play_share(career, p.id, today, start);
        // Unattached free agents have no club training or competitive match
        // rhythm: they stagnate or gently lose sharpness instead of growing.
        let base_weekly = if p.club_id.is_none() {
            yearly_change(p, age, 0.0, luck).min(-0.6) / 52.0
        } else {
            yearly_change(p, age, play, luck) / 52.0
        };
        let declining = base_weekly < 0.0;
        let pds_mult = pds_growth_factor(career, p.id, p.club_id, declining);
        let weekly = base_weekly * pds_mult;
        // Determination & curiosity boost growth; natural fitness slows physical decline.
        let det = f64::from(p.attributes.determination.max(1));
        let cur = trait_norm(p.hidden.personality.curiosity);
        let nf = f64::from(p.attributes.natural_fitness.max(1));
        let personal = |name: &str| -> f64 {
            if !declining {
                let base = 0.85 + 0.30 * det / 100.0;
                if MENTAL.contains(&name) {
                    base * (0.90 + 0.25 * cur)
                } else {
                    base
                }
            } else if PHYSICAL.contains(&name) {
                1.25 - 0.50 * nf / 100.0
            } else {
                1.0
            }
        };
        let injured = career.players.get(&p.id).map(|s| s.injury_days > 0).unwrap_or(false);
        let mut rng = Rng::new(seed).fork(&format!("week-{today}-{}", p.id));
        let mut values: Vec<i32> = p.attributes.values().into_iter().map(i32::from).collect();
        let mut changed = false;
        // Other clubs: the standard week, with whole points by chance.
        let factor = if injured { 0.5 } else { 1.0 };
        let at_cap = !declining && p.ability >= p.hidden.potential;
        for (i, name) in names.iter().enumerate() {
            let noise = rng.normal(0.0, if at_cap { 0.02 } else { 0.04 });
            let d = weekly * base_weight(name, age, declining) * factor * personal(name) + if at_cap { noise.min(0.0) } else { noise };
            let whole = d.trunc();
            let frac = d - whole;
            let mut step = whole as i32;
            if !at_cap && frac > 0.0 && rng.chance(frac) {
                step += 1;
            } else if frac < 0.0 && rng.chance(-frac) {
                step -= 1;
            }
            if at_cap && step > 0 {
                step = 0;
            }
            if step != 0 {
                values[i] = (values[i] + step).clamp(1, 99);
                changed = true;
            }
        }
        if changed {
            let before_calc = ability_for(p.position, &p.attributes);
            p.attributes = Attributes::from_values(&values.iter().map(|v| *v as u8).collect::<Vec<_>>());
            let after_calc = ability_for(p.position, &p.attributes);
            let diff = i32::from(after_calc) - i32::from(before_calc);
            let ceiling = p.ability.max(p.hidden.potential);
            let next_ability = (i32::from(p.ability) + diff).clamp(1, i32::from(ceiling)) as u8;
            p.ability = next_ability;
            let club_rep = value_rep_ref.get(&p.id).copied().or_else(|| p.club_id.and_then(|cid| club_reps_ref.get(&cid).copied()));
            p.value = market_value_with_rep(p, age, club_rep);
        }
    });
    let ids: Vec<Id> = report.changes.iter().map(|c| c.0).chain(report.injuries.iter().map(|c| c.0)).chain(report.learned.iter().map(|c| c.0)).collect();
    for id in ids {
        if let Some(p) = world.player(id) {
            report.names.insert(id, p.person.full_name());
        }
    }
    report.average_load = if loads.is_empty() { 0.0 } else { loads.iter().sum::<f32>() / loads.len() as f32 };
    for (id, pos) in report.learned.clone() {
        let name = world.player(id).map(|p| p.person.full_name()).unwrap_or_default();
        career.message(
            "Coaching staff",
            &format!("{name} can now play {}", pos_name(pos)),
            format!("{name} has finished learning to play {}. He can now be picked there without looking out of place.", pos_name(pos)),
        );
    }
    settle_weekly_presence(world, career, &mut report);
    let gained_ids: Vec<Id> = report.changes.iter().filter(|c| c.2 > 0).map(|c| c.0).collect();
    let report_changes = report.changes.clone();
    let report_injuries = report.injuries.clone();
    let report_avg_load = report.average_load;
    let t = &mut career.training;
    for (&pid, &(rating, _)) in &week_ratings {
        t.last_ratings.insert(pid, rating);
    }
    t.reports.push(report);
    while t.reports.len() > REPORTS_KEPT {
        t.reports.remove(0);
    }
    emit_weekly_review_emails(world, career, &week_ratings, &report_changes, &report_injuries, report_avg_load);
    weekly_player_reactions(world, career, &gained_ids);
    delegate_week(world, career);
}

fn review_session_bucket(s: Session) -> Option<&'static str> {
    match s {
        Session::Rest | Session::FreeEasy => None,
        Session::BallMastery | Session::TeamBonding | Session::SquadMeeting | Session::StaffBriefing => Some("General"),
        Session::OpponentReview | Session::GamePlanMeeting | Session::PostMatchReview => Some("Match Preparation"),
        Session::SetPieces => Some("Set Pieces"),
        Session::Endurance | Session::Power | Session::Speed | Session::Recovery => Some("Physical"),
        Session::MatchPractice => Some("Match Focus"),
        Session::Shape | Session::GameReading | Session::PressingDrills | Session::BuildUpPlay | Session::Transitions => Some("Tactical"),
        Session::Defending | Session::DefensiveShape => Some("Defending"),
        Session::Finishing | Session::AttackingPlay | Session::AttackingShape => Some("Attacking"),
    }
}

fn is_familiarity_session(s: Session) -> bool {
    matches!(
        s,
        Session::Shape
            | Session::MatchPractice
            | Session::GamePlanMeeting
            | Session::AttackingShape
            | Session::DefensiveShape
            | Session::PressingDrills
            | Session::BuildUpPlay
            | Session::Transitions
    )
}

fn emit_weekly_review_emails(
    world: &World,
    career: &mut Career,
    week_ratings: &BTreeMap<Id, (f32, f32)>,
    changes: &[(Id, String, i8)],
    injuries: &[(Id, u16)],
    avg_load: f32,
) {
    if !career.seat.manager || career.sacked {
        return;
    }
    let club = career.club_id;
    let club_name = world.club(club).map(|c| c.name.clone()).unwrap_or_else(|| "First Team".into());
    let prefs = career.training.email_prefs.clone();
    let (asst_name, _, _, _) = assistant_coverage(world, club);
    let youth_head = world
        .club_staff(club)
        .find(|s| s.role == StaffRole::HeadOfYouthDevelopment)
        .or_else(|| world.club_staff(club).find(|s| s.role == StaffRole::YouthCoach))
        .map(|s| s.person.full_name())
        .unwrap_or_else(|| asst_name.clone());
    let u18_coach = world
        .club_staff(club)
        .find(|s| s.role == StaffRole::YouthCoach)
        .map(|s| s.person.full_name())
        .unwrap_or_else(|| youth_head.clone());

    let formation = career
        .clubs
        .get(&club)
        .map(|c| c.tactic.formation.clone())
        .unwrap_or_else(|| "4-3-3".into());
    let oop_formation = career
        .clubs
        .get(&club)
        .and_then(|c| c.tactic.oop_formation.clone())
        .filter(|o| *o != formation);
    let fam_pct = (team_familiarity(&career.training, &formation, oop_formation.as_deref()) * 100.0).round() as u32;
    let base = baseline().max(0.5);

    struct SquadSpec {
        key: &'static str,
        role: SquadRole,
        title: String,
        sender: String,
        enabled: bool,
        sessions: Vec<Session>,
        intensity: Intensity,
    }

    let collect_sessions = |tr: &Training| -> Vec<Session> {
        if !tr.recent.is_empty() {
            tr.recent.iter().flatten().copied().collect()
        } else {
            tr.schedule.iter().flatten().copied().collect()
        }
    };

    let first_sessions = collect_sessions(&career.training);
    let u21_sessions = career
        .extra
        .develop
        .u21_training
        .as_ref()
        .map(&collect_sessions)
        .unwrap_or_else(|| first_sessions.clone());
    let u18_sessions = career
        .extra
        .develop
        .u18_training
        .as_ref()
        .map(&collect_sessions)
        .unwrap_or_else(|| first_sessions.clone());

    let u21_intensity = career.extra.develop.u21_training.as_ref().map(|t| t.intensity).unwrap_or(career.training.intensity);
    let u18_intensity = career.extra.develop.u18_training.as_ref().map(|t| t.intensity).unwrap_or(career.training.intensity);

    let specs = [
        SquadSpec {
            key: "first_team",
            role: SquadRole::Senior,
            title: club_name.clone(),
            sender: format!("{asst_name} (Assistant Manager)"),
            enabled: prefs.first_team,
            sessions: first_sessions,
            intensity: career.training.intensity,
        },
        SquadSpec {
            key: "u21",
            role: SquadRole::Reserve,
            title: format!("{club_name} U21s"),
            sender: format!("{youth_head} (U21 Coach)"),
            enabled: prefs.u21,
            sessions: u21_sessions,
            intensity: u21_intensity,
        },
        SquadSpec {
            key: "u18",
            role: SquadRole::Youth,
            title: format!("{club_name} U18s"),
            sender: format!("{u18_coach} (U18 Coach)"),
            enabled: prefs.u18,
            sessions: u18_sessions,
            intensity: u18_intensity,
        },
    ];

    let mut outgoing: Vec<(String, String, String)> = Vec::new();

    for spec in specs {
        if !spec.enabled {
            continue;
        }
        let mut rated: Vec<(Id, String, f32, f32)> = world
            .squad(club)
            .filter(|p| p.squad == spec.role)
            .filter_map(|p| week_ratings.get(&p.id).map(|&(r, d)| (p.id, p.person.full_name(), r, d)))
            .collect();
        if rated.is_empty() {
            continue;
        }
        rated.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
        let avg_rating = rated.iter().map(|x| x.2).sum::<f32>() / rated.len() as f32;

        let mut buckets: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut fam_sessions = 0usize;
        for &s in &spec.sessions {
            if let Some(b) = review_session_bucket(s) {
                *buckets.entry(b).or_insert(0) += 1;
            }
            if is_familiarity_session(s) {
                fam_sessions += 1;
            }
        }
        let mut bucket_vec: Vec<(&'static str, usize)> = buckets.into_iter().collect();
        bucket_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let sessions_line = if bucket_vec.is_empty() {
            "General=2, Tactical=2, Physical=1".to_string()
        } else {
            bucket_vec.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", ")
        };

        let load_ratio = (avg_load / base).clamp(0.3, 1.8);
        let (intensity_level, intensity_score, intensity_note) = match (spec.intensity, load_ratio) {
            (Intensity::Light, _) => (
                "Low",
                32u32,
                "This is a light level of training that keeps the players fresh and helps prevent fatigue between fixtures.",
            ),
            (Intensity::Hard, _) => (
                "High",
                84u32,
                "Training workload has been demanding this week. Keep an eye on heavy legs and jadedness before matchday.",
            ),
            (_, r) if r < 0.85 => (
                "Low",
                38u32,
                "This is a good level of training for managing freshness while maintaining sharpness for upcoming fixtures.",
            ),
            (_, r) if r > 1.2 => (
                "High",
                78u32,
                "Workload ran high across the week. Consider easing intensity ahead of congested fixtures.",
            ),
            _ => (
                "Medium",
                58u32,
                "A well-balanced workload across the week, giving steady development without overstretching the squad.",
            ),
        };

        let best: Vec<&(Id, String, f32, f32)> = rated.iter().take(3).collect();
        let mut worst: Vec<&(Id, String, f32, f32)> = rated.iter().rev().take(3).filter(|x| x.2 < 7.25).collect();
        if worst.is_empty() && rated.len() > 3 {
            if let Some(last) = rated.last() {
                worst.push(last);
            }
        }

        let perf_note = if avg_rating >= 8.0 {
            "It has been a very good week overall in training. Most players have responded well to the sessions and are applying themselves on the training ground.".to_string()
        } else if avg_rating >= 7.2 {
            if let Some(w) = worst.first() {
                format!("It has been a good week overall in training. Most players have responded well to the sessions. {} was the quietest performer of the week, and you may wish to have a word or adjust his focus to help him improve.", w.1)
            } else {
                "It has been a solid week overall in training, with steady application across the squad.".to_string()
            }
        } else {
            "Training standards dipped slightly this week. Reviewing individual workloads or speaking to underperforming players could sharpen focus.".to_string()
        };

        let fam_note = if fam_sessions >= 5 {
            "There have been plenty of sessions this week that proved beneficial to tactical familiarity."
        } else if fam_sessions >= 2 {
            "There have been an average number of sessions that proved beneficial to tactical familiarity."
        } else {
            "Few sessions focused directly on tactical shape this week; familiarity stayed mostly steady."
        };

        let squad_ids: BTreeSet<Id> = rated.iter().map(|x| x.0).collect();
        let gains_list: Vec<String> = changes
            .iter()
            .filter(|(pid, _, d)| *d > 0 && squad_ids.contains(pid))
            .take(5)
            .filter_map(|(pid, attr, d)| world.player(*pid).map(|p| format!("{} (+{} {})", p.person.full_name(), d, attr.replace('_', " "))))
            .collect();
        let inj_list: Vec<String> = injuries
            .iter()
            .filter(|(pid, _)| squad_ids.contains(pid))
            .filter_map(|(pid, days)| world.player(*pid).map(|p| format!("{} ({}d)", p.person.full_name(), days)))
            .collect();

        let fmt_players = |slice: &[&(Id, String, f32, f32)]| -> String {
            slice
                .iter()
                .map(|(id, name, r, d)| format!("{id}|{name}|{r:.2}|{d:+.2}"))
                .collect::<Vec<_>>()
                .join("; ")
        };

        let body = format!(
            "I have compiled a report on this week's training.\n\n[TRAINING_REVIEW]\nsquad_key: {}\nsquad_title: {}\nsessions: {}\nintensity_level: {}\nintensity_score: {}\nintensity_note: {}\navg_rating: {:.2}\nperformance_note: {}\nbest: {}\nworst: {}\nfamiliarity_pct: {}\nfamiliarity_sessions: {}\nfamiliarity_note: {}\ngains: {}\ninjuries: {}\n[/TRAINING_REVIEW]",
            spec.key,
            spec.title,
            sessions_line,
            intensity_level,
            intensity_score,
            intensity_note,
            avg_rating,
            perf_note,
            fmt_players(&best),
            fmt_players(&worst),
            fam_pct,
            fam_sessions,
            fam_note,
            if gains_list.is_empty() { "None".into() } else { gains_list.join(", ") },
            if inj_list.is_empty() { "None".into() } else { inj_list.join(", ") },
        );

        outgoing.push((spec.sender, format!("Training Week In Review - {}", spec.title), body));
    }

    for (sender, subject, body) in outgoing {
        career.message(&sender, &subject, body);
    }
}

/// Settles the manager's weekly training-pitch presence: excused club duties incur no trust penalty,
/// while chronic unexcused absences nudge squad trust & cohesion down and trigger an assistant note.
fn settle_weekly_presence(world: &World, career: &mut Career, report: &mut WeekReport) {
    let p = career.training.presence.clone();
    if career.seat.manager && !career.sacked && p.week_scheduled > 0 {
        let unexcused_share = f32::from(p.week_unexcused) / f32::from(p.week_scheduled);
        let (asst_name, _, _, _) = assistant_coverage(world, career.club_id);
        if p.week_unexcused >= 4 && unexcused_share >= 0.25 {
            let senior_ids: Vec<Id> = world
                .squad(career.club_id)
                .filter(|pl| pl.squad == crate::model::SquadRole::Senior)
                .map(|pl| pl.id)
                .collect();
            for id in senior_ids {
                crate::talk::relations::adjust(career, crate::talk::Who::Player(id), crate::talk::Who::User, -2, -2, 0);
            }
            career.training.cohesion = (career.training.cohesion - 0.015).max(0.3);
            report.notes.push(format!(
                "You missed {} of {} scheduled training hours without club duties; {} stepped in, but a few senior players questioned your absence on the grass.",
                p.week_unexcused, p.week_scheduled, asst_name
            ));
            career.message(
                &asst_name,
                "Players noticed your absence at training",
                format!(
                    "I covered {} hours of first-team training this week while you were away from the complex. Delegating the weekly plan is fine, boss, but the lads respond best when they see you leading sessions on the grass.",
                    p.week_unexcused
                ),
            );
        } else if p.week_excused > 0 && p.week_unexcused == 0 {
            report.notes.push(format!(
                "{} covered {} training hour(s) smoothly while you handled club and media duties.",
                asst_name, p.week_excused
            ));
        }
    }
    career.training.presence.week_scheduled = 0;
    career.training.presence.week_present = 0;
    career.training.presence.week_excused = 0;
    career.training.presence.week_unexcused = 0;
    career.training.presence.last_unexcused_note = None;
}

/// Players react emotionally to training workload, jadedness, rest weeks,
/// and personal development on the training ground.
fn weekly_player_reactions(world: &World, career: &mut Career, gained_ids: &[Id]) {
    if !career.seat.manager || career.sacked {
        return;
    }
    let today = career.date;
    let club = career.club_id;
    let intensity = career.training.intensity;
    let rest_days = career.training.schedule.iter().filter(|d| d.is_empty()).count();
    let squad: Vec<(Id, String, u32, u8)> = world
        .squad(club)
        .filter(|p| p.squad == crate::model::SquadRole::Senior)
        .map(|p| (p.id, p.person.full_name(), world.age(&p.person), p.hidden.personality.professionalism))
        .collect();
    for (id, name, age, prof) in squad {
        let Some(pt) = career.training.players.get(&id).cloned() else { continue };
        let cond = career.players.get(&id).map(|s| s.condition).unwrap_or(1.0);
        let heavy = intensity == Intensity::Hard || pt.load == PlayerLoad::Extra;
        // Overworked & jaded: mood drop, memory, and knock on door asking for a breather.
        if heavy && (pt.jaded >= 0.55 || cond < 0.72) {
            let harsh_on_body = age >= 30 || prof < 45;
            let drop = if pt.jaded >= 0.68 { -3 } else if harsh_on_body { -2 } else { -1 };
            career.talk.shift_mood(id, drop);
            crate::talk::memory::remember(
                career,
                crate::talk::Who::Player(id),
                crate::talk::memory::Kind::Personal,
                &[crate::talk::Who::User],
                "pushed hard on the training ground while carrying heavy legs",
                drop.clamp(-5, -1) as i8,
                5,
            );
            if pt.jaded >= 0.65 && (prof < 65 || age >= 28) {
                let reason = format!("{name} feels overworked on the training ground and wants a lighter week or a rest day.");
                crate::talk::initiative::ask(
                    world,
                    career,
                    crate::talk::initiative::Ask::new(
                        crate::talk::Who::Player(id),
                        crate::talk::comms::Subject::Training,
                        &reason,
                        format!("training-overload-{id}-{}", today.to_days() / 28),
                    ),
                );
            }
        } else if (intensity == Intensity::Light || rest_days >= 2) && pt.jaded >= 0.35 && pt.load != PlayerLoad::Extra {
            // Appreciating a well-timed breather.
            career.talk.shift_mood(id, if pt.jaded >= 0.55 { 2 } else { 1 });
        } else if age <= 24 && prof >= 60 && gained_ids.contains(&id) {
            // Young professionals enjoy seeing tangible improvement.
            career.talk.shift_mood(id, 1);
        }
    }
}

fn category_of(name: &str, unit: Unit) -> Category {
    if unit == Unit::Keepers && Attributes::is_goalkeeping(name) {
        Category::Goalkeeping
    } else if PHYSICAL.contains(&name) {
        Category::Fitness
    } else if MENTAL.contains(&name) || name == "teamwork" {
        Category::Tactical
    } else {
        Category::Technical
    }
}

pub fn pos_name(p: Position) -> &'static str {
    match p {
        Position::GK => "in goal",
        Position::LB => "at left-back",
        Position::CB => "at centre-back",
        Position::RB => "at right-back",
        Position::DM => "as a defensive midfielder",
        Position::CM => "in central midfield",
        Position::LW => "on the left wing",
        Position::AM => "as an attacking midfielder",
        Position::RW => "on the right wing",
        Position::ST => "up front",
    }
}

fn plan_name(t: &Training) -> String {
    t.plan.as_ref().and_then(|k| PRESETS.iter().find(|p| p.0 == k)).map(|p| p.1.to_string()).unwrap_or_else(|| "Custom plan".into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssistantBias {
    Tactical,
    Fitness,
    Attacking,
    Defending,
    Technical,
}

fn assistant_bias_and_name(world: &World, club_id: Id) -> (String, AssistantBias) {
    let staff = world
        .club_staff(club_id)
        .find(|s| s.role.base() == StaffRole::AssistantManager)
        .or_else(|| {
            world
                .club_staff(club_id)
                .filter(|s| matches!(s.role.base(), StaffRole::Coach | StaffRole::FitnessCoach))
                .max_by_key(|s| s.attributes.coaching)
        });
    let Some(s) = staff else {
        return ("Your assistant".into(), AssistantBias::Tactical);
    };
    let a = &s.attributes;
    let scores = [
        (AssistantBias::Tactical, a.tactical.max(a.coaching / 2)),
        (AssistantBias::Fitness, a.fitness),
        (AssistantBias::Attacking, a.attacking),
        (AssistantBias::Defending, a.defending),
        (AssistantBias::Technical, a.technical.max(a.possession)),
    ];
    let bias = scores.into_iter().max_by_key(|(_, v)| *v).map(|(b, _)| b).unwrap_or(AssistantBias::Tactical);
    (s.person.full_name(), bias)
}

/// With training handed over, the delegated coach picks next week's base plan
/// and dynamically customises 2–4 specific 1-hour slots based on fixtures,
/// squad sharpness/cohesion/jadedness, tactical weaknesses, next opponent,
/// and their own coaching bias — scaled by competence.
fn delegate_week(world: &World, career: &mut Career) {
    delegate_week_inner(world, career, true);
}

fn delegate_week_inner(world: &World, career: &mut Career, send_inbox: bool) {
    if !career.training.delegate {
        return;
    }
    let today = career.date;
    let matches = (0..7).filter(|d| club_match_on(career, today.add_days(*d)).is_some()).count();
    let started = season_start(career).map(|s| s <= today.add_days(6)).unwrap_or(false);
    let duty = super::duties::Duty::Training;
    let comp = super::duties::competence(world, career, duty, super::duties::holder(career, duty)).unwrap_or(50);

    let (who, bias) = assistant_bias_and_name(world, career.club_id);

    let mut jaded_sum = 0.0f32;
    let mut sharp_sum = 0.0f32;
    let mut senior_count = 0usize;
    for p in world.squad(career.club_id).filter(|p| p.squad == crate::model::SquadRole::Senior) {
        if let Some(pt) = career.training.players.get(&p.id) {
            jaded_sum += pt.jaded;
            sharp_sum += pt.sharpness;
            senior_count += 1;
        }
    }
    let avg_jaded = if senior_count == 0 { 0.0 } else { jaded_sum / senior_count as f32 };
    let avg_sharpness = if senior_count == 0 { 0.85 } else { sharp_sum / senior_count as f32 };

    let fam = career
        .clubs
        .get(&career.club_id)
        .and_then(|c| career.training.familiarity.get(&c.tactic.formation))
        .copied()
        .unwrap_or(1.0);
    let cohesion = career.training.cohesion;
    let drilled = career.training.drilled;
    let set_pieces_drilled = career.training.recent.iter().flatten().filter(|s| **s == Session::SetPieces).count();

    let our_rep = world.club(career.club_id).map(|c| c.reputation).unwrap_or(60);
    let next_opp: Option<(String, u8)> = (0..7)
        .find_map(|d| club_match_on(career, today.add_days(d)))
        .and_then(|f| {
            let opp_id = if f.home == career.club_id { f.away } else { f.home };
            world.club(opp_id).map(|c| (c.short_name.clone(), c.reputation))
        });
    let match_weekdays: [bool; DAYS] = std::array::from_fn(|wd| {
        (0..7).any(|d| {
            let dt = today.add_days(d);
            usize::from(dt.weekday()) == wd && club_match_on(career, dt).is_some()
        })
    });

    let (key, intensity, base_why) = if !started {
        ("preseason", if comp >= 60 { Intensity::Normal } else { Intensity::Hard }, "pre-season fitness build-up")
    } else if comp >= 60 && avg_jaded >= 0.48 {
        ("congested", Intensity::Light, "heavy squad legs needing a lighter load")
    } else if matches >= 2 {
        let slip = comp < 45 && (crate::rng::hash_str(&format!("{}-trn-{}", career.seed, today.to_days())) % 100) < (45 - comp) as u64;
        if slip {
            ("standard", Intensity::Hard, "pushing hard through a busy fixture spell")
        } else {
            ("congested", Intensity::Normal, "two or more matches this week")
        }
    } else if fam < 0.72 && comp >= 40 {
        ("tactical", Intensity::Normal, "building familiarity with the formation")
    } else if bias == AssistantBias::Technical && comp >= 55 && avg_sharpness < 0.85 {
        ("technical", Intensity::Normal, "sharpening ball work and touch")
    } else {
        ("standard", Intensity::Normal, "a balanced league week")
    };

    let mut hourly = hourly_preset(key).unwrap();
    let current_sp: usize = hourly.iter().flatten().filter(|s| **s == Session::SetPieces).count();
    let mut tweaks: Vec<(u8, u8)> = Vec::new();
    let mut reasons: Vec<String> = Vec::new();

    let mut apply_swap = |day: usize, hour: usize, next: Session| -> bool {
        if day >= DAYS || hour >= 9 || hour == 3 || hour == 4 || match_weekdays[day] {
            return false;
        }
        let coord = (day as u8, hour as u8);
        if tweaks.contains(&coord) || hourly[day][hour] == next {
            return false;
        }
        hourly[day][hour] = next;
        tweaks.push(coord);
        true
    };

    // 1. Set-piece protection: ensure at least 2 set-piece hours if under-drilled.
    if (set_pieces_drilled < 2 || drilled.set_pieces < 0.78) && current_sp < 2 {
        if apply_swap(3, 6, Session::SetPieces) || apply_swap(1, 6, Session::SetPieces) || apply_swap(3, 7, Session::SetPieces) {
            reasons.push("boosted Set pieces".into());
        }
    }

    // 2. Squad cohesion / dressing-room morale boost.
    if cohesion < 0.65 && (apply_swap(3, 7, Session::TeamBonding) || apply_swap(4, 7, Session::TeamBonding)) {
        reasons.push("added Team bonding for cohesion".into());
    }

    // 3. Sharpness top-up if squad is rusty and fresh enough.
    if avg_sharpness < 0.78 && avg_jaded < 0.42 && matches <= 1 {
        if apply_swap(1, 5, Session::BallMastery) || apply_swap(2, 7, Session::MatchPractice) {
            reasons.push("added sharpness top-up".into());
        }
    }

    // 4. Next opponent scouting & weakest tactical area.
    if let Some((ref opp_name, opp_rep)) = next_opp {
        if opp_rep > our_rep.saturating_add(4) {
            let mut changed = apply_swap(2, 5, Session::DefensiveShape);
            changed |= apply_swap(2, 6, Session::Transitions);
            if changed {
                reasons.push(format!("defensive & transition prep for {opp_name}"));
            }
        } else if our_rep > opp_rep.saturating_add(4) {
            let mut changed = apply_swap(1, 5, Session::AttackingPlay);
            changed |= apply_swap(2, 5, Session::Finishing);
            if changed {
                reasons.push(format!("attacking prep for {opp_name}"));
            }
        } else {
            let areas = [
                ("pressing", drilled.pressing, Session::PressingDrills),
                ("build-up", drilled.build_up, Session::BuildUpPlay),
                ("transitions", drilled.transition, Session::Transitions),
                ("defensive shape", drilled.out_of_possession, Session::DefensiveShape),
                ("attacking shape", drilled.in_possession, Session::AttackingShape),
                ("set pieces", drilled.set_pieces, Session::SetPieces),
            ];
            if let Some((area_name, _, sess)) = areas.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)) {
                if apply_swap(1, 6, sess) || apply_swap(2, 5, sess) || apply_swap(2, 7, sess) {
                    reasons.push(format!("drilled {area_name} ahead of {opp_name}"));
                }
            }
        }
    }

    // 5. Assistant personality fingerprint (always picks an unclaimed slot so earlier tweaks stay intact).
    match bias {
        AssistantBias::Tactical => {
            if apply_swap(1, 6, Session::GameReading) || apply_swap(1, 7, Session::GameReading) || apply_swap(3, 7, Session::GameReading) {
                reasons.push("tactical game-reading focus".into());
            }
        }
        AssistantBias::Fitness => {
            if avg_jaded < 0.45 && matches <= 1 {
                if apply_swap(1, 5, Session::Power) || apply_swap(2, 0, Session::Speed) || apply_swap(1, 7, Session::Power) {
                    reasons.push("physical conditioning focus".into());
                }
            } else if apply_swap(4, 6, Session::Recovery) || apply_swap(4, 7, Session::Recovery) {
                reasons.push("extra recovery management".into());
            }
        }
        AssistantBias::Attacking => {
            if apply_swap(1, 6, Session::AttackingPlay) || apply_swap(3, 0, Session::Finishing) || apply_swap(1, 7, Session::Finishing) {
                reasons.push("attacking drills focus".into());
            }
        }
        AssistantBias::Defending => {
            if apply_swap(2, 5, Session::DefensiveShape) || apply_swap(1, 2, Session::Defending) || apply_swap(2, 7, Session::Defending) {
                reasons.push("defensive organisation focus".into());
            }
        }
        AssistantBias::Technical => {
            if apply_swap(3, 0, Session::BallMastery) || apply_swap(1, 2, Session::BuildUpPlay) || apply_swap(1, 7, Session::BallMastery) {
                reasons.push("technical ball-work focus".into());
            }
        }
    }

    // 6. Competence guardrail: a capable assistant breaks up accidental back-to-back heavy physical stacks.
    if comp >= 55 {
        let mut smoothed = false;
        for d in 0..DAYS {
            if match_weekdays[d] {
                continue;
            }
            for h in 1..9 {
                if hourly[d][h - 1].is_heavy_hourly() && hourly[d][h].is_heavy_hourly() {
                    let replacement = if avg_jaded >= 0.35 {
                        Session::Recovery
                    } else if matches!(bias, AssistantBias::Technical | AssistantBias::Attacking) {
                        Session::BallMastery
                    } else {
                        Session::Shape
                    };
                    hourly[d][h] = replacement;
                    let coord = (d as u8, h as u8);
                    if !tweaks.contains(&coord) {
                        tweaks.push(coord);
                    }
                    smoothed = true;
                }
            }
        }
        if smoothed {
            reasons.push("smoothed heavy back-to-back load".into());
        }
    }

    let mut summary_sched = preset(key).unwrap();
    for d in 0..DAYS {
        summary_sched[d] = sync_summary_day(&hourly[d]);
    }

    let prev_hourly = career.training.hourly;
    let prev_plan = career.training.plan.clone();
    let today_date = career.date;
    let t = &mut career.training;
    t.rules = Rules::default();
    t.intensity = intensity;
    t.schedule = summary_sched;
    t.hourly = hourly;
    t.plan = Some(key.into());
    t.assistant_tweaks = tweaks;
    t.manager_overrides.clear();
    // Assistant plans the rolling 2-week horizon by default (clears future overrides within the active window).
    t.date_overrides.retain(|d, _| *d < today_date || today_date.days_until(*d) >= 14);

    let name = plan_name(t);
    let reason_text = if reasons.is_empty() {
        base_why.to_string()
    } else {
        reasons.join(", ")
    };
    let headline = match &next_opp {
        Some((opp, _)) => format!("Planned by {who} ({name} · vs {opp}): {reason_text}."),
        None => format!("Planned by {who} ({name}): {reason_text}."),
    };
    t.assistant_note = Some(headline.clone());

    let changed = prev_plan.as_deref() != Some(key) || prev_hourly != t.hourly;
    if send_inbox && changed && career.seat.manager {
        career.message(
            &who,
            "Squad schedule updated",
            format!("{headline} You can override any individual hour without turning delegation off, or click Re-plan week anytime."),
        );
    }
}

/// Clears the season's counters at the rollover.
pub fn new_season(career: &mut Career) {
    career.training.date_overrides.clear();
    career.training.early_planned_weeks.clear();
    for pt in career.training.players.values_mut() {
        pt.season_change = 0;
        pt.sharpness = pt.sharpness.min(0.7);
        // The summer break freshens everyone up.
        pt.jaded = (pt.jaded * jaded::SUMMER_KEEP()).min(jaded::TIRING_FROM() * 0.5);
        pt.warned = Freshness::Fresh;
    }
    for s in career.players.values_mut() {
        s.sharpness = s.sharpness.min(0.75);
        s.jaded = (s.jaded * jaded::SUMMER_KEEP()).min(jaded::TIRING_FROM() * 0.5);
    }
}

// ---------------------------------------------------------------- changes

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    Session { day: u8, slot: u8, session: Session },
    HourlySession { day: u8, hour_idx: u8, session: Session },
    HourlyDateSession { date: Date, hour_idx: u8, session: Session },
    PlanWeekEarly { week_start: Date },
    Preset { key: String },
    Intensity { intensity: Intensity },
    Rules { rules: Rules },
    DailyBlocks { blocks: DailyBlocks },
    Delegate { on: bool },
    ReplanWeek,
    Coaches { category: Category, staff: Option<Vec<Id>> },
    PlayerLoad { player: Id, load: PlayerLoad },
    Focus { player: Id, attribute: Option<String> },
    Role { player: Id, role: Option<Role> },
    Unit { player: Id, unit: Option<Unit> },
    Learn { player: Id, position: Option<Position> },
    Mentor { player: Id, mentor: Option<Id> },
    /// Manager decision on a player's training-vs-personal-event clash request.
    ResolveClash { player: Id, date: Date, excuse: bool },
    /// Toggle which squads send weekly Training Week In Review emails to Inbox.
    EmailPrefs { prefs: TrainingEmailPrefs },
}

/// What an academy team trains until the manager changes something: the U21s the first team's week, the U18s the academy's.
fn default_team_training(career: &Career, team: SquadRole) -> Training {
    let mut t = Training { club_id: Some(career.club_id), delegate: true, ..Training::default() };
    if team == SquadRole::Youth {
        let key = super::academy::plan_key(career);
        if let (Some(schedule), Some(hourly)) = (preset(key), hourly_preset(key)) {
            (t.schedule, t.hourly, t.plan) = (schedule, hourly, Some(key.to_string()));
        }
    } else {
        (t.schedule, t.hourly, t.plan) = (career.training.schedule, career.training.hourly, career.training.plan.clone());
    }
    t
}

/// The team that a page of the game names: "reserve", "youth", or else the first team.
fn role_of_team(team: Option<&str>) -> SquadRole {
    match team {
        Some("reserve") => SquadRole::Reserve,
        Some("youth") => SquadRole::Youth,
        _ => SquadRole::Senior,
    }
}

pub fn apply(world: &World, career: &mut Career, change: Change) -> Result<(), String> {
    apply_for(world, career, None, change)
}

pub fn apply_for(world: &World, career: &mut Career, team: Option<&str>, change: Change) -> Result<(), String> {
    if !editable(career) {
        return Err("only the manager runs training".into());
    }
    ensure(world, career);
    let club = career.club_id;
    let career_date = career.date;
    let precomputed_date_hourly = match (&team, &change) {
        (None, Change::HourlyDateSession { date, .. }) => {
            if is_training_planned(career, *date) {
                Some(day_plan(world, career, *date).hourly)
            } else {
                None
            }
        }
        _ => None,
    };
    let player =
        |id: Id| -> Result<&Player, String> { world.player(id).filter(|p| p.club_id == Some(club)).ok_or_else(|| "not one of your players".to_string()) };
    let mut trigger_delegate = false;
    let mut realign_meetings = false;
    let mut clash_dates: Vec<Date> = Vec::new();
    let mut clash_resolution: Option<(Id, Date, bool)> = None;
    let mut mentored_player: Option<Id> = None;
    let mut email_prefs_update: Option<TrainingEmailPrefs> = None;
    let role = role_of_team(team);
    let fresh = (role != SquadRole::Senior).then(|| default_team_training(career, role));
    {
        let t = match role {
            SquadRole::Reserve => career.extra.develop.u21_training.get_or_insert_with(|| fresh.unwrap_or_default()),
            SquadRole::Youth => career.extra.develop.u18_training.get_or_insert_with(|| fresh.unwrap_or_default()),
            SquadRole::Senior => &mut career.training,
        };
        match change {
            Change::Session { day, slot, session } => {
                let (d, s) = (usize::from(day), usize::from(slot));
                if d >= DAYS || s >= SLOTS {
                    return Err("no such session".into());
                }
                t.schedule[d][s] = session;
                if !t.delegate {
                    t.plan = None;
                }
                realign_meetings = true;
            }
            Change::HourlySession { day, hour_idx, session } => {
                let (d, h) = (usize::from(day), usize::from(hour_idx));
                if d >= DAYS || h >= HOURLY_SLOTS {
                    return Err("no such hour slot".into());
                }
                t.hourly[d][h] = session;
                t.schedule[d] = sync_summary_day(&t.hourly[d]);
                if t.delegate {
                    let coord = (day, hour_idx);
                    if !t.manager_overrides.contains(&coord) {
                        t.manager_overrides.push(coord);
                    }
                    t.assistant_tweaks.retain(|c| *c != coord);
                } else {
                    t.plan = None;
                }
                realign_meetings = true;
                let tomorrow = career_date.add_days(1);
                if career_date.weekday() == day {
                    clash_dates.push(career_date);
                }
                if tomorrow.weekday() == day {
                    clash_dates.push(tomorrow);
                }
            }
            Change::HourlyDateSession { date, hour_idx, session } => {
                let h = usize::from(hour_idx);
                if h >= HOURLY_SLOTS {
                    return Err("no such hour slot".into());
                }
                let wd = usize::from(date.weekday());
                let mut row = if let Some(existing) = t.date_overrides.get(&date) {
                    if existing.len() == HOURLY_SLOTS {
                        existing.clone()
                    } else {
                        t.hourly[wd].to_vec()
                    }
                } else if let Some(base) = precomputed_date_hourly {
                    if base.len() == HOURLY_SLOTS {
                        base
                    } else {
                        t.hourly[wd].to_vec()
                    }
                } else {
                    t.hourly[wd].to_vec()
                };
                row[h] = session;
                t.date_overrides.insert(date, row);
                if career_date.days_until(date) >= 14 {
                    let mon = monday_of(date);
                    if !t.early_planned_weeks.contains(&mon) {
                        t.early_planned_weeks.push(mon);
                    }
                }
                if t.delegate {
                    let coord = (date.weekday(), hour_idx);
                    if !t.manager_overrides.contains(&coord) {
                        t.manager_overrides.push(coord);
                    }
                    t.assistant_tweaks.retain(|c| *c != coord);
                } else {
                    t.plan = None;
                }
                realign_meetings = true;
                clash_dates.push(date);
            }
            Change::PlanWeekEarly { week_start } => {
                let mon = monday_of(week_start);
                if !t.early_planned_weeks.contains(&mon) {
                    t.early_planned_weeks.push(mon);
                }
                realign_meetings = true;
            }
            Change::Preset { key } => {
                t.schedule = preset(&key).ok_or("unknown plan")?;
                t.hourly = hourly_preset(&key).ok_or("unknown plan")?;
                t.plan = Some(key);
                t.delegate = false;
                t.assistant_note = None;
                t.assistant_tweaks.clear();
                t.manager_overrides.clear();
                t.date_overrides.retain(|d, _| *d < career_date);
                realign_meetings = true;
            }
            Change::Intensity { intensity } => t.intensity = intensity,
            Change::Rules { rules } => {
                if rules.rest_below > 95 {
                    return Err("rest threshold must be 95% or lower".into());
                }
                t.rules = rules;
                realign_meetings = true;
            }
            Change::DailyBlocks { blocks } => {
                let valid = blocks.morning_start >= 6 * 60
                    && blocks.morning_start < blocks.morning_end
                    && blocks.morning_end <= blocks.break_start
                    && blocks.break_start < blocks.break_end
                    && blocks.break_end <= blocks.afternoon_start
                    && blocks.afternoon_start < blocks.afternoon_end
                    && blocks.afternoon_end <= blocks.extra_start
                    && blocks.extra_start < blocks.extra_end
                    && blocks.extra_end <= 22 * 60;
                if !valid {
                    return Err("training blocks must run in order between 06:00 and 22:00".into());
                }
                t.daily_blocks = blocks;
                realign_meetings = true;
            }
            Change::Delegate { on } => {
                t.delegate = on;
                if on {
                    trigger_delegate = true;
                    realign_meetings = true;
                } else {
                    t.assistant_note = None;
                    t.assistant_tweaks.clear();
                    t.manager_overrides.clear();
                }
            }
            Change::ReplanWeek => {
                t.delegate = true;
                if role != SquadRole::Senior {
                    t.date_overrides.retain(|d, _| *d < career_date);
                    t.manager_overrides.clear();
                }
                trigger_delegate = true;
                realign_meetings = true;
            }
        Change::Coaches { category, staff } => match staff {
            None => {
                t.coaches.remove(&category);
            }
            Some(ids) => {
                let pool = coaches(world, club);
                if ids.iter().any(|id| !pool.contains(id)) {
                    return Err("pick coaches from your own staff".into());
                }
                t.coaches.insert(category, ids);
            }
        },
        Change::PlayerLoad { player: id, load } => {
            player(id)?;
            t.players.get_mut(&id).ok_or("unknown player")?.load = load;
        }
        Change::Focus { player: id, attribute } => {
            let p = player(id)?;
            if let Some(a) = &attribute {
                if !Attributes::NAMES.contains(&a.as_str()) {
                    return Err("unknown attribute".into());
                }
                let gk_only = Attributes::is_goalkeeping(a.as_str());
                if gk_only && p.position != Position::GK {
                    return Err("that is a goalkeeping attribute".into());
                }
            }
            t.players.get_mut(&id).ok_or("unknown player")?.focus = attribute;
        }
        Change::Role { player: id, role } => {
            let p = player(id)?;
            if let Some(r) = role {
                if !r.fits(p.position) && !p.other_positions.iter().any(|&o| r.fits(o)) {
                    return Err("that role does not suit his positions".into());
                }
            }
            t.players.get_mut(&id).ok_or("unknown player")?.role = role;
        }
        Change::Unit { player: id, unit } => {
            let p = player(id)?;
            if let Some(u) = unit {
                if (u == Unit::Keepers) != (p.position == Position::GK) {
                    return Err("keepers train with the keepers".into());
                }
            }
            t.players.get_mut(&id).ok_or("unknown player")?.unit = unit;
        }
        Change::Learn { player: id, position } => {
            let p = player(id)?;
            if let Some(pos) = position {
                if pos == p.position || p.other_positions.contains(&pos) {
                    return Err("he can already play there".into());
                }
                if (pos == Position::GK) != (p.position == Position::GK) {
                    return Err("keepers and outfielders cannot swap".into());
                }
            }
            let pt = t.players.get_mut(&id).ok_or("unknown player")?;
            pt.learn = position.map(|pos| (pos, 0.0));
        }
        Change::Mentor { player: id, mentor } => {
            let p = player(id)?;
            if let Some(m) = mentor {
                let mp = player(m)?;
                if m == id {
                    return Err("a player cannot mentor himself".into());
                }
                if world.age(&p.person) > 23 {
                    return Err("only players aged 23 or under take a mentor".into());
                }
                if world.age(&mp.person) < 26 {
                    return Err("mentors must be 26 or older".into());
                }
                let taken = t.players.values().filter(|x| x.mentor == Some(m)).count();
                if taken >= 3 && t.players.get(&id).and_then(|x| x.mentor) != Some(m) {
                    return Err("he already mentors three players".into());
                }
            }
                t.players.get_mut(&id).ok_or("unknown player")?.mentor = mentor;
                if mentor.is_some() {
                    mentored_player = Some(id);
                }
            }
            Change::ResolveClash { player: id, date, excuse } => {
                player(id)?;
                clash_resolution = Some((id, date, excuse));
            }
            Change::EmailPrefs { prefs } => {
                email_prefs_update = Some(prefs);
            }
        }
    }
    if let Some(prefs) = email_prefs_update {
        career.training.email_prefs = prefs;
    }
    if let Some((pid, date, excuse)) = clash_resolution {
        crate::talk::life::resolve_training_clash(world, career, pid, date, excuse);
    }
    if let Some(pid) = mentored_player {
        crate::talk::life::resolve_arc(world, career, pid, crate::talk::life::ArcIntervention::Mentor);
    }
    if team.is_none() {
        if trigger_delegate {
            delegate_week_inner(world, career, false);
        }
        if realign_meetings {
            super::agenda::realign_routine_meetings(world, career);
        }
        for d in clash_dates {
            crate::talk::life::detect_training_clashes(world, career, d);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- view

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SessionInfo {
    pub session: Session,
    pub name: String,
    pub description: String,
    pub load: f32,
    /// Category and attributes, by unit.
    pub units: Vec<(Unit, Option<Category>, Vec<String>)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoachRow {
    pub id: Id,
    pub name: String,
    pub role: StaffRole,
    pub ratings: Vec<(Category, f32)>,
    /// Categories the coach is covering.
    pub covering: Vec<Category>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrainingPlayer {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub position: Position,
    pub other_positions: Vec<Position>,
    pub ability: u8,
    pub unit: Unit,
    pub unit_set: bool,
    pub load: PlayerLoad,
    pub focus: Option<String>,
    pub role: Role,
    pub role_set: bool,
    pub learn: Option<(Position, f32)>,
    pub mentor: Option<Id>,
    pub condition: f32,
    pub sharpness: f32,
    /// Fresh, tiring or jaded (the number stays hidden).
    pub freshness: Freshness,
    pub injury_days: u16,
    pub acute: f32,
    pub chronic: f32,
    /// Acute over chronic workload.
    pub ratio: f32,
    /// Chance of a training injury over the next week, 0 to 1.
    pub risk_week: f32,
    pub risk: String,
    pub last_load: f32,
    pub season_change: i16,
    pub attributes: Vec<(String, u8, f32)>,
    /// Coach's word on the player's progress this season.
    pub verdict: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrainingView {
    pub editable: bool,
    pub delegate: bool,
    pub assistant_note: Option<String>,
    pub assistant_tweaks: Vec<(u8, u8)>,
    pub manager_overrides: Vec<(u8, u8)>,
    pub plan: Option<String>,
    pub plan_name: String,
    pub presets: Vec<(String, String, String)>,
    pub schedule: Schedule,
    /// Ten 1-hour stackable modules per day (Mon–Sun).
    pub hourly: HourlySchedule,
    /// Start minute after midnight for each of the 10 hourly slots.
    pub hour_starts: [u16; HOURLY_SLOTS],
    /// Manager presence vs assistant coverage summary for this week.
    pub presence: PresenceSummary,
    pub intensity: Intensity,
    pub rules: Rules,
    pub daily_blocks: DailyBlocks,
    pub baseline: f32,
    pub sessions: Vec<SessionInfo>,
    pub days: Vec<DayPlan>,
    pub quality: Vec<(Category, f32)>,
    pub assignments: Vec<(Category, Vec<Id>, bool)>,
    pub coaches: Vec<CoachRow>,
    pub players: Vec<TrainingPlayer>,
    pub familiarity: Vec<(String, f32)>,
    pub formation: String,
    pub cohesion: f32,
    pub set_pieces_drilled: usize,
    pub prepared: bool,
    pub reports: Vec<WeekReport>,
    /// How well drilled the team is in each part of the tactic.
    pub drilled: Drill,
    /// How complicated the tactic is and how much the squad can take in.
    pub complexity: f32,
    pub capacity: f32,
    /// Speed of tactical learning (1 is normal).
    pub learning: f32,
    /// Current career date (start of the season calendar).
    pub today: Date,
    /// End of the current season calendar.
    pub season_end: Date,
    /// Week start dates (Mondays) beyond 2 weeks explicitly planned early.
    pub early_planned_weeks: Vec<Date>,
    /// Per-squad preferences for weekly Training Week In Review emails.
    pub email_prefs: TrainingEmailPrefs,
}

pub fn view(world: &World, career: &Career) -> TrainingView {
    view_for(world, career, None)
}

pub fn view_for(world: &World, career: &Career, team: Option<&str>) -> TrainingView {
    view_for_window(world, career, team, None)
}

pub fn view_for_window(world: &World, career: &Career, team: Option<&str>, max_days: Option<i64>) -> TrainingView {
    let club = career.club_id;
    let base = baseline();
    let fallback;
    let role = role_of_team(team);
    let t = match role {
        SquadRole::Reserve | SquadRole::Youth => {
            fallback = team_training(career, role).unwrap_or_else(|| Cow::Owned(default_team_training(career, role)));
            &*fallback
        }
        SquadRole::Senior => {
            if career.training.club_id == Some(club) {
                &career.training
            } else {
                fallback = Cow::Owned(Training::default());
                &*fallback
            }
        }
    };
    let fresh = PlayerTraining::new(base);
    let medical = physio_factor(world, club);
    let assigned = assignments(world, t, club);
    let mut covering: BTreeMap<Id, Vec<Category>> = BTreeMap::new();
    for (cat, ids) in &assigned {
        for id in ids {
            covering.entry(*id).or_default().push(*cat);
        }
    }
    let coach_rows = coaches(world, club)
        .into_iter()
        .filter_map(|id| world.staff_member(id))
        .map(|s| CoachRow {
            id: s.id,
            name: s.person.full_name(),
            role: s.role,
            ratings: Category::ALL.iter().map(|&c| (c, coach_rating(world, s.id, c))).collect(),
            covering: covering.get(&s.id).cloned().unwrap_or_default(),
        })
        .collect();
    let mut players: Vec<TrainingPlayer> = world
        .squad(club)
        .filter(|p| p.squad == role || (role == SquadRole::Senior && p.squad == SquadRole::Youth))
        .map(|p| {
            let live_pt = career.training.players.get(&p.id).unwrap_or(&fresh);
            let team_pt = t.players.get(&p.id);
            let pt = team_pt.unwrap_or(live_pt);
            let state = career.players.get(&p.id).cloned().unwrap_or_default();
            let ratio = if live_pt.chronic > 0.05 { live_pt.acute / live_pt.chronic } else { 1.0 };
            let day = injury_chance(ratio, state.condition, t.intensity, pt.load, f32::from(p.hidden.injury_proneness), medical);
            let risk_week = 1.0 - (1.0 - day).powi(6);
            let risk = if state.injury_days > 0 {
                "Injured"
            } else if risk_week < 0.010 {
                "Low"
            } else if risk_week < 0.03 {
                "Raised"
            } else {
                "High"
            };
            let role = pt.role.unwrap_or_else(|| role_of(career, p));
            let age = world.age(&p.person);
            let verdict = verdict(live_pt.season_change, age, p);
            TrainingPlayer {
                id: p.id,
                name: p.person.full_name(),
                age,
                position: p.position,
                other_positions: p.other_positions.clone(),
                ability: p.ability,
                unit: unit_of(t, p),
                unit_set: pt.unit.is_some(),
                load: pt.load,
                focus: pt.focus.clone().or_else(|| live_pt.focus.clone()),
                role,
                role_set: pt.role.is_some(),
                learn: pt.learn,
                mentor: pt.mentor,
                condition: state.condition,
                sharpness: live_pt.sharpness,
                freshness: Freshness::of(live_pt.jaded),
                injury_days: state.injury_days,
                acute: live_pt.acute,
                chronic: live_pt.chronic,
                ratio,
                risk_week,
                risk: risk.into(),
                last_load: live_pt.last_load,
                season_change: live_pt.season_change,
                attributes: Attributes::NAMES.iter().zip(p.attributes.values()).zip(live_pt.progress.iter()).map(|((n, v), pr)| (n.to_string(), v, *pr)).collect(),
                verdict,
            }
        })
        .collect();
    players.sort_by_key(|p| (unit_rank(p.unit), position_rank(p.position), std::cmp::Reverse(p.ability)));
    let formation = career.clubs.get(&club).map(|c| c.tactic.formation.clone()).unwrap_or_default();
    let (complexity, capacity, learning) = tactical_learning(world, career);
    let mut familiarity: Vec<(String, f32)> = t.familiarity.iter().map(|(k, v)| (k.clone(), *v)).collect();
    familiarity.sort_by(|a, b| b.1.total_cmp(&a.1));
    let presence = presence_summary(world, career, t);
    TrainingView {
        editable: editable(career),
        delegate: t.delegate,
        assistant_note: t.assistant_note.clone(),
        assistant_tweaks: t.assistant_tweaks.clone(),
        manager_overrides: t.manager_overrides.clone(),
        plan: t.plan.clone(),
        plan_name: plan_name(t),
        presets: PRESETS.iter().map(|(k, n, d)| (k.to_string(), n.to_string(), d.to_string())).collect(),
        schedule: t.schedule,
        hourly: t.hourly,
        hour_starts: HOUR_STARTS,
        presence,
        intensity: t.intensity,
        rules: t.rules.clone(),
        daily_blocks: t.daily_blocks,
        baseline: base,
        sessions: Session::ALL
            .iter()
            .map(|&s| SessionInfo {
                session: s,
                name: s.name().into(),
                description: s.description().into(),
                load: s.hourly_load(),
                units: Unit::ALL.iter().map(|&u| (u, s.category(u), s.attributes(u).iter().map(|a| a.to_string()).collect())).collect(),
            })
            .collect(),
        days: {
            let end = season_end_date(career);
            let full_span = career.date.days_until(end).clamp(13, 370);
            let span = max_days.map(|m| m.clamp(0, full_span)).unwrap_or(full_span);
            team_days(world, career, role, career.date..=career.date.add_days(span))
        },
        quality: quality(world, t, club).into_iter().collect(),
        assignments: Category::ALL.iter().map(|c| (*c, assigned.get(c).cloned().unwrap_or_default(), t.coaches.contains_key(c))).collect(),
        coaches: coach_rows,
        players,
        familiarity,
        formation,
        cohesion: t.cohesion,
        set_pieces_drilled: t.recent.iter().flatten().filter(|s| **s == Session::SetPieces).count(),
        prepared: next_match_prepared(world, career),
        reports: t.reports.iter().rev().cloned().collect(),
        drilled: t.drilled,
        complexity,
        capacity,
        learning,
        today: career.date,
        season_end: season_end_date(career),
        early_planned_weeks: t.early_planned_weeks.clone(),
        email_prefs: career.training.email_prefs.clone(),
    }
}

/// Whether an opponent review or game-plan meeting is planned the day before or the morning of
/// the next match.
fn next_match_prepared(world: &World, career: &Career) -> bool {
    let Some(f) = career.next_fixture() else { return false };
    let before = f.date.add_days(-1);
    let two_before = f.date.add_days(-2);
    let idx = DayPlanIndex::new(career);
    let has_prep = |slice: &[Session]| slice.iter().any(|s| matches!(*s, Session::OpponentReview | Session::GamePlanMeeting));
    let planned = |d: Date| {
        if d < career.date {
            career.training.recent.last().map(|r| has_prep(r)).unwrap_or(false)
        } else {
            let p = day_plan_indexed(world, career, d, &idx);
            has_prep(&p.hourly) || has_prep(&p.sessions)
        }
    };
    planned(two_before) || planned(before) || planned(f.date)
}

fn verdict(change: i16, age: u32, p: &Player) -> String {
    let room = p.hidden.potential.saturating_sub(p.ability);
    match (change, age) {
        (c, _) if c >= 8 => "Coming on very well".into(),
        (c, _) if c >= 3 => "Improving".into(),
        (c, a) if c <= -4 && a >= 30 => "Starting to slow down".into(),
        (c, _) if c <= -3 => "Going backwards".into(),
        (_, a) if a <= 21 && room > 10 => "Plenty still to learn".into(),
        (_, a) if a >= 30 => "Holding his level".into(),
        _ => "Steady".into(),
    }
}

fn unit_rank(u: Unit) -> u8 {
    match u {
        Unit::Keepers => 0,
        Unit::BackLine => 1,
        Unit::FrontLine => 2,
    }
}

fn position_rank(p: Position) -> usize {
    Position::ALL.iter().position(|&x| x == p).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_exist_and_standard_is_moderate() {
        for (k, _, _) in PRESETS {
            assert!(preset(k).is_some(), "{k}");
        }
        let b = baseline();
        assert!(b > 2.0 && b < 5.0, "baseline {b}");
        let light: f32 = preset("congested").unwrap().iter().flatten().map(|s| s.load()).sum::<f32>() / 7.0;
        assert!(light < b);
    }

    #[test]
    fn every_session_attribute_is_real() {
        for s in Session::ALL {
            for u in Unit::ALL {
                for a in s.attributes(u) {
                    assert!(Attributes::NAMES.contains(a), "{a}");
                }
            }
        }
    }

    #[test]
    fn injury_risk_scales_with_intensity_and_overload() {
        assert_eq!(injury_chance(1.0, 0.95, Intensity::Normal, PlayerLoad::Rest, 50.0, 1.0), 0.0);
        let light = injury_chance(1.0, 0.95, Intensity::Light, PlayerLoad::Normal, 50.0, 1.0);
        let normal = injury_chance(1.0, 0.95, Intensity::Normal, PlayerLoad::Normal, 50.0, 1.0);
        let hard = injury_chance(1.0, 0.95, Intensity::Hard, PlayerLoad::Normal, 50.0, 1.0);
        let spike = injury_chance(1.7, 0.95, Intensity::Normal, PlayerLoad::Normal, 50.0, 1.0);
        let tired = injury_chance(1.0, 0.5, Intensity::Normal, PlayerLoad::Normal, 50.0, 1.0);
        assert!(light > 0.0 && light < normal && normal < hard);
        assert!(hard > normal * 1.5);
        assert!(spike > normal * 3.0);
        assert!(tired > normal * 3.0);
    }

    #[test]
    fn view_for_window_caps_days_and_matches_full_prefix() {
        let mut world = crate::generate(&crate::Pack::england(), 77);
        let club = world.clubs[0].id;
        let career = crate::career::new_career(&mut world, club, crate::career::Seat::club(false, true)).unwrap();
        let full = view(&world, &career);
        let windowed = view_for_window(&world, &career, None, Some(14));
        assert!(full.days.len() > 15, "full view should span more than 15 days");
        assert_eq!(windowed.days.len(), 15, "max_days=14 covers today..=today+14 (15 days)");
        assert_eq!(
            serde_json::to_value(&windowed.days).unwrap(),
            serde_json::to_value(&full.days[..15]).unwrap(),
            "windowed days must match prefix of full training view"
        );
    }
}
