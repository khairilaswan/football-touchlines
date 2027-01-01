//! Where the player is and what the player does with the day: the current
//! location, a day planner in three slots (morning, afternoon, evening),
//! visits to the training ground and the academy, face-to-face words with
//! the people there, and meetings (club, board, team, press conferences)
//! booked ahead, called urgently, or run as routine.
//!
//! For conversations (the NPC chat), the useful entry points are
//! [`place`], [`present`] and [`face_to_face`]: where the player is now, who
//! is there, and whether a person can be spoken to in person. [`setting`]
//! wraps all three for one person, and [`crisis`] says whether something is
//! genuinely urgent.
//!
//! Only the club seats (owner, director, manager) keep an agenda; the
//! person seats are left alone.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::travel::{self, Journey, Mode, Spot};
use super::{Career, FixtureKind};
use crate::date::Date;
use crate::model::{Id, SquadRole, StaffRole, World};
use crate::talk::{self, relations, Who};

crate::knobs! {
    KNOBS in "agenda", group "life", section "Diary and visits";
    /// How far ahead routine meetings are booked.
    ROUTINE_DAYS: i64 = 28;
}
/// Most entries kept (old ones are dropped).
const KEEP_ENTRIES: usize = 400;
crate::knobs! {
    KNOBS_2 in "agenda", group "life", section "Diary and visits";
    /// A word in person carries more weight than the same word by phone.
    pub IN_PERSON: f32 = 1.5;
    /// A meeting someone else runs for the player is weaker.
    DELEGATED: f32 = 0.6;
    /// Owner or director visits to training in this many days count against the next.
    VISIT_MEMORY: i64 = 28;
    /// This many visits in two weeks and the manager feels watched.
    TOO_OFTEN: usize = 3;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Office,
    TrainingGround,
    Academy,
    Boardroom,
    PressRoom,
    Stadium,
    /// Cafés, restaurants and pubs in town: informal talks, discreet meetings, evening run-ins.
    Town,
    Home,
    /// A hotel in another town (away trips).
    Hotel,
}

impl Place {
    pub const ALL: [Place; 8] = [
        Place::TrainingGround,
        Place::Academy,
        Place::Office,
        Place::Town,
        Place::Boardroom,
        Place::PressRoom,
        Place::Stadium,
        Place::Home,
    ];
    /// The places in a town that is not home.
    pub const AWAY: [Place; 3] = [Place::Stadium, Place::Town, Place::Hotel];

    /// Places close together share a site: the ground (office, boardroom,
    /// press room, stadium), the training complex (with the academy), home,
    /// hotel, and town centre.
    fn site(self) -> u8 {
        match self {
            Place::Office | Place::Boardroom | Place::PressRoom | Place::Stadium => 0,
            Place::TrainingGround | Place::Academy => 1,
            Place::Home => 2,
            Place::Hotel => 3,
            Place::Town => 4,
        }
    }

    /// True for event-driven rooms that are normally empty unless a meeting,
    /// press conference, or match is taking place.
    pub fn situational(self) -> bool {
        matches!(self, Place::Boardroom | Place::PressRoom | Place::Stadium)
    }

    pub fn title(self) -> &'static str {
        match self {
            Place::Office => "Club office",
            Place::TrainingGround => "Training ground",
            Place::Academy => "Youth academy",
            Place::Boardroom => "Boardroom",
            Place::PressRoom => "Press room",
            Place::Stadium => "Stadium",
            Place::Town => "In town",
            Place::Home => "Home",
            Place::Hotel => "Hotel",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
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

    pub fn blurb(self) -> &'static str {
        match self {
            Place::Office => "Front office: executives, scouts, analysts, and recruitment.",
            Place::TrainingGround => "Pitches, medical room, gym, and the manager's office.",
            Place::Academy => "The youth players and academy coaches.",
            Place::Boardroom => "Board meetings and matchday hospitality. Empty otherwise.",
            Place::PressRoom => "Press conferences, media interviews and matchday press. Empty otherwise.",
            Place::Stadium => "Match days and scouting visits to other grounds.",
            Place::Town => "Cafés, restaurants and pubs. Informal chats, discreet talks and evening run-ins.",
            Place::Home => "Away from the club. Rest, unwind or make private phone calls.",
            Place::Hotel => "Where you stay on a trip. On away trips the squad stays here too.",
        }
    }

    /// Natural prepositional phrase for being at this place: "in town", "at home", "at the training ground".
    pub fn at_phrase(self) -> &'static str {
        match self {
            Place::Office => "at the club office",
            Place::TrainingGround => "at the training ground",
            Place::Academy => "at the youth academy",
            Place::Boardroom => "in the boardroom",
            Place::PressRoom => "in the press room",
            Place::Stadium => "at the stadium",
            Place::Town => "in town",
            Place::Home => "at home",
            Place::Hotel => "at the hotel",
        }
    }

    /// Natural phrase for heading to this place: "into town", "home", "to the training ground".
    pub fn to_phrase(self) -> &'static str {
        match self {
            Place::Office => "to the club office",
            Place::TrainingGround => "to the training ground",
            Place::Academy => "to the youth academy",
            Place::Boardroom => "to the boardroom",
            Place::PressRoom => "to the press room",
            Place::Stadium => "to the stadium",
            Place::Town => "into town",
            Place::Home => "home",
            Place::Hotel => "to the hotel",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    Morning,
    Afternoon,
    Evening,
}

impl Slot {
    pub const ALL: [Slot; 3] = [Slot::Morning, Slot::Afternoon, Slot::Evening];

    pub fn title(self) -> &'static str {
        match self {
            Slot::Morning => "Morning",
            Slot::Afternoon => "Afternoon",
            Slot::Evening => "Evening",
        }
    }

    /// When things in this slot start, in minutes after midnight.
    pub fn start(self) -> u16 {
        match self {
            Slot::Morning => 10 * 60,
            Slot::Afternoon => 14 * 60,
            Slot::Evening => 19 * 60,
        }
    }

    /// The slot a time of day falls in.
    pub fn at(minute: u16) -> Slot {
        if minute < 12 * 60 + 30 {
            Slot::Morning
        } else if minute < 17 * 60 + 30 {
            Slot::Afternoon
        } else {
            Slot::Evening
        }
    }
}

/// Something in the planner: an activity or a meeting.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Watch (or, for the manager, take) a training session.
    Training,
    /// Watch the youth teams.
    Academy,
    /// A day at the desk.
    Office,
    /// Time off at home.
    DayOff,
    /// Staff meeting: coaches, medical, scouts.
    ClubMeeting,
    BoardMeeting,
    /// The squad and coaches.
    TeamMeeting,
    PressConference,
    /// A visit to another club's ground (to meet people there or scout a live match).
    Trip,
    /// A journey the diary arranged: to an away game or a trip the day
    /// before, when it is too far to go on the day.
    Travel,
    /// Sponsor dinner or charity evening in town.
    ClubEvent,
    /// Optional TV, radio or podcast interview.
    MediaSpot,
    /// Meeting one person in town (see `city::plans`). Booked by an invitation.
    Appointment,
}

impl Kind {
    /// What the player can book (travel is arranged, not booked).
    pub const ALL: [Kind; 11] = [
        Kind::Training,
        Kind::Academy,
        Kind::Office,
        Kind::DayOff,
        Kind::Trip,
        Kind::ClubEvent,
        Kind::MediaSpot,
        Kind::ClubMeeting,
        Kind::BoardMeeting,
        Kind::TeamMeeting,
        Kind::PressConference,
    ];

    /// How long it takes, in minutes.
    pub fn minutes(self) -> u16 {
        match self {
            Kind::Training => 60,
            Kind::Academy => 90,
            Kind::Office => 180,
            Kind::DayOff => 0,
            Kind::Trip => 120,
            Kind::Travel => 0,
            Kind::ClubEvent => 90,
            Kind::MediaSpot => 60,
            Kind::Appointment => 90,
            Kind::PressConference => 45,
            _ => 60,
        }
    }

    pub fn meeting(self) -> bool {
        matches!(self, Kind::ClubMeeting | Kind::BoardMeeting | Kind::TeamMeeting | Kind::PressConference)
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Training => "Attend training",
            Kind::Academy => "Visit the academy",
            Kind::Office => "Office work",
            Kind::DayOff => "Day off",
            Kind::ClubMeeting => "Club meeting",
            Kind::BoardMeeting => "Board meeting",
            Kind::TeamMeeting => "Team meeting",
            Kind::PressConference => "Press conference",
            Kind::Trip => "Visit / scout another club",
            Kind::Travel => "Travel",
            Kind::ClubEvent => "Sponsor / charity event",
            Kind::MediaSpot => "TV / radio interview",
            Kind::Appointment => "Appointment in town",
        }
    }

    pub fn place(self) -> Place {
        match self {
            Kind::Training | Kind::TeamMeeting => Place::TrainingGround,
            Kind::Academy => Place::Academy,
            Kind::Office | Kind::ClubMeeting => Place::Office,
            Kind::DayOff => Place::Home,
            Kind::BoardMeeting => Place::Boardroom,
            Kind::PressConference | Kind::MediaSpot => Place::PressRoom,
            Kind::Trip => Place::Stadium,
            Kind::Travel => Place::Hotel,
            Kind::ClubEvent | Kind::Appointment => Place::Town,
        }
    }

    /// Days of notice a normal booking needs.
    pub fn notice(self) -> i64 {
        match self {
            Kind::BoardMeeting => 7,
            Kind::ClubMeeting => 2,
            Kind::TeamMeeting | Kind::PressConference => 1,
            _ => 0,
        }
    }

    pub fn topics(self, seat: super::Seat) -> Vec<Topic> {
        use Topic::*;
        match self {
            Kind::TeamMeeting => vec![Rally, GamePlan, MatchReview, LeadershipCheck, PraiseEffort, DemandMore, ClearTheAir, SetTargets],
            Kind::ClubMeeting => vec![TrainingReview, MatchPrepBrief, MatchDebrief, Recruitment, Medical, YouthPathway, WindowStrategy],
            Kind::BoardMeeting if seat.owner => vec![Progress, Ambitions, Facilities],
            Kind::BoardMeeting => vec![Progress, WindowStrategy, AskFunds, Ambitions, Facilities],
            Kind::PressConference if seat.manager => vec![FacePress],
            Kind::PressConference => vec![BackTheManager, Announce, CalmThings],
            _ => vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Rally,
    GamePlan,
    MatchReview,
    LeadershipCheck,
    PraiseEffort,
    DemandMore,
    ClearTheAir,
    SetTargets,
    Progress,
    WindowStrategy,
    AskFunds,
    Ambitions,
    TrainingReview,
    MatchPrepBrief,
    MatchDebrief,
    Recruitment,
    Medical,
    YouthPathway,
    /// The manager takes questions (opens the press conference).
    FacePress,
    TunnelWord,
    BackTheManager,
    Announce,
    CalmThings,
    /// Put the waiting facility plans to the board.
    Facilities,
}

impl Topic {
    pub fn label(self) -> &'static str {
        match self {
            Topic::Rally => "Rally them for the next game",
            Topic::GamePlan => "Opponent scouting & game plan",
            Topic::MatchReview => "Post-match video review",
            Topic::LeadershipCheck => "Leadership group check-in",
            Topic::PraiseEffort => "Praise their efforts",
            Topic::DemandMore => "Demand more",
            Topic::ClearTheAir => "Clear the air",
            Topic::SetTargets => "Set targets",
            Topic::Progress => "Report on progress",
            Topic::WindowStrategy => "Transfer window strategy",
            Topic::AskFunds => "Ask for more money",
            Topic::Ambitions => "Talk about ambitions",
            Topic::TrainingReview => "Review training and fitness",
            Topic::MatchPrepBrief => "Pre-match selection & fitness",
            Topic::MatchDebrief => "Post-match staff debrief",
            Topic::Recruitment => "Recruitment update",
            Topic::Medical => "Medical update",
            Topic::YouthPathway => "Academy & youth pathway",
            Topic::FacePress => "Take questions",
            Topic::TunnelWord => "Tunnel interview",
            Topic::BackTheManager => "Back the manager",
            Topic::Announce => "Announce your plans",
            Topic::CalmThings => "Calm things down",
            Topic::Facilities => "Present facility plans",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Topic::Rally => "Works best a few days before a match, and more before a big one.",
            Topic::GamePlan => "Walks the squad through the next opponent's threats, set pieces and tactical plan (-1/-2MD).",
            Topic::MatchReview => "Reviews clips from the last game to build cohesion and lock in lessons (+1MD).",
            Topic::LeadershipCheck => "A quick pulse check with the captain and senior leaders without risking a whole-squad reaction.",
            Topic::PraiseEffort => "Lifts a winning team. After a bad run they know it is not earned.",
            Topic::DemandMore => "Wakes up a losing team. A winning team finds it unfair.",
            Topic::ClearTheAir => "Lets an unhappy squad get things off its chest.",
            Topic::SetTargets => "Small, steady lift and a little respect.",
            Topic::Progress => "The board compares the league position with its target.",
            Topic::WindowStrategy => "Aligns transfer priorities, sellable players and budget ahead of window activity.",
            Topic::AskFunds => "The owner may put money in if confidence is high. Ask too often and it grates.",
            Topic::Ambitions => "Shares your plans. Builds respect unless confidence is very low.",
            Topic::TrainingReview => "The coaches report on fitness and workload.",
            Topic::MatchPrepBrief => "Coaches and physios sign off on match fitness, jadedness and set-piece prep.",
            Topic::MatchDebrief => "Coaches, analysts and medical staff review post-match knocks and data.",
            Topic::Recruitment => "The scouts report on their assignments.",
            Topic::Medical => "The physios report on injuries.",
            Topic::YouthPathway => "Academy coaches highlight youth standouts ready for first-team training or loans.",
            Topic::FacePress => "Opens the press conference.",
            Topic::TunnelWord => "A quick 1-2 question broadcast hit in the match tunnel.",
            Topic::BackTheManager => "Public support. The manager trusts you more.",
            Topic::Announce => "Public statement of ambition. Fans and squad notice.",
            Topic::CalmThings => "Takes the heat out of a bad spell. Little effect when things are fine.",
            Topic::Facilities => "The board decides on the big works waiting for it (Club > Facilities).",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Planned,
    Done,
    Missed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub id: u32,
    pub date: Date,
    pub slot: Slot,
    pub kind: Kind,
    #[serde(default)]
    pub invitees: Vec<Who>,
    /// Booked outside the normal rules.
    #[serde(default)]
    pub urgent: bool,
    /// Booked by a routine.
    #[serde(default)]
    pub routine: bool,
    /// Held for the player (by the assistant or a delegate) if the player does not.
    #[serde(default)]
    pub auto: bool,
    pub status: Status,
    #[serde(default)]
    pub outcome: Option<String>,
    /// The game already stopped for it.
    #[serde(default)]
    pub alerted: bool,
    /// The club visited (a trip), or whose ground a journey goes to.
    #[serde(default)]
    pub club: Option<Id>,
    /// The fixture a journey is for.
    #[serde(default)]
    pub fixture: Option<u32>,
    /// Continue already brought the player here once.
    #[serde(default)]
    pub reached: bool,
    /// The exact start time (minutes after midnight), when booked for one.
    /// Without it the entry starts with its slot.
    #[serde(default)]
    pub minute: Option<u16>,
    /// Where it happens, when not the usual place for its kind (a meeting
    /// called now, where the player is).
    #[serde(default)]
    pub at: Option<Place>,
    /// Continue already stopped to remind the player of it.
    #[serde(default)]
    pub announced: bool,
    /// The meeting's conversation, once the player has opened it.
    #[serde(default)]
    pub conv: Option<u32>,
    /// The player was told the day before.
    #[serde(default)]
    pub warned: bool,
    /// What happened, when someone else held it (or nobody did).
    #[serde(default)]
    pub report: Option<Report>,
    /// Which routine booked this entry (allows multiple routines of the same kind).
    #[serde(default)]
    pub routine_key: Option<String>,
    /// Optional custom label shown in the diary and reminders.
    #[serde(default)]
    pub label: Option<String>,
    /// Which place in town, for an appointment.
    #[serde(default)]
    pub meet: Option<super::city::plans::Meet>,
    /// The academy team to watch, for a visit to the academy.
    #[serde(default)]
    pub team: Option<SquadRole>,
}

impl Entry {
    /// When it starts, in minutes after midnight.
    pub fn start(&self) -> u16 {
        self.minute.unwrap_or_else(|| self.slot.start())
    }

    /// Where it happens.
    pub fn place(&self) -> Place {
        self.at.unwrap_or_else(|| self.kind.place())
    }

    /// Display title for this entry.
    pub fn title(&self) -> String {
        self.label.clone().unwrap_or_else(|| self.kind.title().to_string())
    }

    /// When it ends (a day off takes the whole day).
    fn end(&self) -> u16 {
        if self.kind == Kind::DayOff {
            DAY_END
        } else {
            self.start() + self.kind.minutes().max(30)
        }
    }
}

/// How the manager wants to handle attending a recurring press or media duty.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Attendance {
    /// Stop and attend every scheduled occurrence.
    #[default]
    Always,
    /// Stop only for big matches (derbies, cups, televised, top-flight) or crises; delegate routine ones.
    BigGames,
    /// Delegate automatically to the assistant / chair and receive a report.
    Delegate,
}

/// Visual section grouping on the manager's Routine Schedules screen.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RoutineCategory {
    Press,
    Staff,
    Squad,
    Board,
    Training,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "every", rename_all = "snake_case")]
pub enum Cadence {
    /// Every week on this day (0 = Monday).
    Weekly { weekday: u8 },
    /// Weekly fallback: only booked if no meeting of this kind occurred in the prior 7 days.
    WeeklyIfQuiet { weekday: u8 },
    /// Every other week on this day (0 = Monday).
    Fortnightly { weekday: u8 },
    /// The first free weekday of each month.
    Monthly,
    /// Twice a month (1st and 3rd free weekday).
    TwiceMonthly,
    /// The day before each match (-1MD).
    PreMatch,
    /// Opponent scouting & game plan: -2MD (falls back to -1MD in congested weeks).
    MatchPrep,
    /// The day after each match (+1MD).
    PostMatch,
    /// Post-match video review (+1MD afternoon; merged into prep when another match is within 2 days).
    PostMatchReview,
    /// On matchdays (e.g. quick tunnel interview).
    MatchDay,
    /// Event-triggered milestones: appointment/season start, season end, deadline day, marquee signings, cup finals.
    Milestones,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Routine {
    #[serde(default)]
    pub key: String,
    pub kind: Kind,
    pub cadence: Cadence,
    pub slot: Slot,
    pub on: bool,
    /// Someone runs it for the player unless the player takes it.
    pub auto: bool,
    /// What a delegate raises when holding it for the player (None: what
    /// fits the moment).
    #[serde(default)]
    pub topic: Option<Topic>,
    /// Attendance tier (Always / Big games & crises / Delegate).
    #[serde(default)]
    pub attendance: Attendance,
    /// Automatically skip this routine during congested 2+ match weeks.
    #[serde(default)]
    pub auto_trim: bool,
    /// Automatically upgrade cadence to weekly while a transfer window is open.
    #[serde(default)]
    pub window_boost: bool,
}

/// Earliest valid diary clock (08:00) and diary close (23:00).
pub const DAY_START: u16 = 8 * 60;
/// Default morning start time (09:00, aligned with training arrival and open club offices).
pub const DEFAULT_START_MINUTE: u16 = 9 * 60;
/// Valid half-hour bounds for custom day-start times (08:00–12:00).
pub const CUSTOM_START_MIN: u16 = DAY_START;
pub const CUSTOM_START_MAX: u16 = 12 * 60;
pub const DAY_END: u16 = 23 * 60;
/// Journeys longer than this go the day before (or come back the day after).
const OVERNIGHT: u16 = 3 * 60 + 30;
crate::knobs! {
    KNOBS_3 in "agenda", group "life", section "Diary and visits";
    /// A talk face to face takes half an hour: this much when it starts, the
    /// rest when the player ends it.
    pub CHAT_HALF: u16 = 15;
    /// A meeting takes an hour: half when it opens, half when it ends.
    pub MEETING_HALF: u16 = 30;
    /// The trip home from another town leaves this long after the last event.
    HOME_AFTER: u16 = 60;
}
crate::knobs! {
    KNOBS_4 in "agenda", group "life", section "Missed meetings";
    /// Meetings of one kind in a row without you (held for you or missed) before it starts to cost you.
    pub STREAK_FROM: usize = 3 => [2, 10];
    /// Trust each person there loses in you, per meeting from that point on (capped by "AI-led chats > relationship per reply").
    pub STREAK_TRUST: i32 = 1 => [0, 10];
    /// Respect each person there loses for you, per meeting from that point on (capped by "AI-led chats > respect per reply").
    pub STREAK_RESPECT: i32 = 2 => [0, 10];
    /// Respect the people there gain for whoever keeps holding the meeting for you.
    pub CHAIR_STANDING: i32 = 2 => [0, 10];
    /// Meetings in a row without you before the papers (and Kickfeed) hear of it.
    pub PRESS_FROM: usize = 4 => [2, 12];
}

/// Where the player is right now.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Now {
    pub date: Date,
    pub slot: Slot,
    pub place: Place,
    /// Nothing more can be done today.
    #[serde(default)]
    pub day_over: bool,
    /// Minutes after midnight.
    #[serde(default = "day_start")]
    pub minute: u16,
    /// The town the player is in, when it is not home.
    #[serde(default)]
    pub away: Option<Spot>,
}

fn day_start() -> u16 {
    DEFAULT_START_MINUTE
}

/// How each morning's starting time and location are chosen.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum DayStart {
    /// Start at the first meaningful event of the day (default: 09:00 at the
    /// training ground, 09:00 at the stadium on home matchdays, or an earlier
    /// non-delegated morning booking). Stays in the morning on rest days.
    #[default]
    FirstEvent,
    /// Always start at a fixed time and location chosen in Diary & Schedule.
    Custom { minute: u16, place: Place },
}

/// Resolved starting point for a given date (also surfaced as tomorrow's preview in Diary & Schedule).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DayStartPreview {
    pub minute: u16,
    pub clock: String,
    pub place: Place,
    pub reason: String,
}

/// "08:00".
pub fn clock(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// Saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Agenda {
    #[serde(default)]
    pub now: Option<Now>,
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub routines: Vec<Routine>,
    #[serde(default)]
    pub next_id: u32,
    /// Owner or director visits to training.
    #[serde(default)]
    pub visits: Vec<Date>,
    /// People spoken to face to face today (by key).
    #[serde(default)]
    pub met_today: Vec<String>,
    /// Last time the board was asked for money.
    #[serde(default)]
    pub funds_asked: Option<Date>,
    #[serde(default)]
    pub ready: bool,
    /// Where the player wakes up tomorrow, when not at home.
    #[serde(default)]
    pub overnight: Option<Spot>,
    /// The fixture the player has already gone to today (non-managers watch).
    #[serde(default)]
    pub at_match: Option<u32>,
    /// When the player's last event today ended (a match, a meeting, a
    /// conversation, a visit). The trip home from another town leaves an
    /// hour after it.
    #[serde(default)]
    pub last_busy: Option<u16>,
    /// Today's trip home from another town.
    #[serde(default)]
    pub trip_home: TripHome,
    /// Legacy start-of-day location (synced with `day_start` for save compatibility).
    #[serde(default)]
    pub start_place: Option<Place>,
    /// How the player starts each morning (`FirstEvent` by default, or `Custom { minute, place }`).
    #[serde(default)]
    pub day_start: Option<DayStart>,
    /// Matchdays the manager arrived late to or missed altogether.
    #[serde(default)]
    pub absences: Vec<AbsenceRecord>,
    /// VIP arrivals already notified today (`"who_key@place_key"`), cleared each morning.
    #[serde(default)]
    pub vip_notified: Vec<String>,
    /// Active VIP arrival alerts recorded today, cleared each morning.
    #[serde(default)]
    pub vip_alerts: Vec<VipArrival>,
    /// When true, routine diary/meeting/match/scouting schedule reminders are mirrored into the Inbox Deadlines list.
    /// Off by default so the inbox stays focused on real decisions and transfer/contract/board deadlines.
    #[serde(default)]
    pub inbox_reminders: bool,
}

/// A notable on-site arrival (club owner, visiting director, or agent) surfaced as both
/// an assistant toast/banner and a KickChat phone heads-up.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VipArrival {
    pub id: String,
    pub who: Who,
    pub name: String,
    pub role: String,
    pub place: Place,
    pub place_title: String,
    pub doing: String,
    pub minute: u16,
    pub clock: String,
    pub same_place: bool,
    pub headline: String,
    pub phone_sender: String,
    #[serde(default)]
    pub phone_sender_who: Option<Who>,
}

/// Whether the manager can make today's match from his current diary location.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MatchdayPresence {
    /// At the ground (or able to reach it by kick-off).
    #[default]
    AtGround,
    /// Arriving after kick-off; the assistant runs the touchline until then.
    Late { minutes: u16, from: String },
    /// Unable to reach the ground in time; the assistant takes charge for the full match.
    Absent { location: String },
}

/// A recorded matchday late arrival or absence for press questions and history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AbsenceRecord {
    pub fixture_id: u32,
    pub date: Date,
    pub opponent: Id,
    pub location: String,
    /// `None` for a full absence; `Some(min)` for a late arrival.
    pub late_minutes: Option<u16>,
    pub is_home: bool,
    pub big_game: bool,
}

/// The automatic trip home from another town, for today.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TripHome {
    /// Continue already showed the reminder.
    #[serde(default)]
    pub announced: bool,
    /// Minutes added by "later".
    #[serde(default)]
    pub delay: u16,
    /// The player chose to stay the night.
    #[serde(default)]
    pub stay: bool,
}

/// Whether the career keeps a diary (club seats only).
pub fn active(career: &Career) -> bool {
    career.seat.at_club() && career.seat.person.is_none()
}

// ------------------------------------------------------------ location

/// The places a custom day start can choose.
pub const START_PLACES: [Place; 4] = [Place::Office, Place::TrainingGround, Place::Academy, Place::Home];

/// Where a job starts the day when no specific event directs it elsewhere:
/// a manager at the training ground, an owner or director at the office.
pub fn start_default(career: &Career) -> Place {
    if career.seat.manager {
        Place::TrainingGround
    } else {
        Place::Office
    }
}

/// Active day-start preference, honouring legacy `start_place` overrides from older saves.
pub fn day_start_setting(career: &Career) -> DayStart {
    if let Some(ds) = career.agenda.day_start {
        return ds;
    }
    if let Some(place) = career.agenda.start_place {
        return DayStart::Custom { minute: DEFAULT_START_MINUTE, place };
    }
    DayStart::FirstEvent
}

/// Sets how each morning starts from tomorrow (`FirstEvent` or `Custom { minute, place }`).
pub fn set_day_start(career: &mut Career, setting: DayStart) -> Result<(), String> {
    if let DayStart::Custom { minute, place } = setting {
        if !START_PLACES.contains(&place) {
            return Err("The day can start at the office, the training ground, the academy or at home.".into());
        }
        if !(CUSTOM_START_MIN..=CUSTOM_START_MAX).contains(&minute) || !minute.is_multiple_of(30) {
            return Err("Day start time must be on the hour or half hour between 08:00 and 12:00.".into());
        }
    }
    career.agenda.day_start = Some(setting);
    career.agenda.start_place = match setting {
        DayStart::FirstEvent => None,
        DayStart::Custom { place, .. } => Some(place),
    };
    Ok(())
}

/// Legacy helper setting only the start-of-day location (`None` restores `FirstEvent`).
pub fn set_start_place(career: &mut Career, place: Option<Place>) -> Result<(), String> {
    match place {
        None => set_day_start(career, DayStart::FirstEvent),
        Some(p) => {
            let minute = match day_start_setting(career) {
                DayStart::Custom { minute, .. } => minute,
                DayStart::FirstEvent => DEFAULT_START_MINUTE,
            };
            set_day_start(career, DayStart::Custom { minute, place: p })
        }
    }
}

/// True when `date` has an active first-team training session scheduled in the morning window.
fn has_active_morning_training(career: &Career, date: Date) -> bool {
    let t = &career.training;
    let wd = usize::from(date.weekday());
    let hourly: &[super::training::Session] = match t.date_overrides.get(&date) {
        Some(custom) if custom.len() == super::training::HOURLY_SLOTS => custom.as_slice(),
        _ => &t.hourly[wd],
    };
    hourly.iter().enumerate().any(|(idx, s)| {
        super::training::HOUR_STARTS
            .get(idx)
            .is_some_and(|&st| st < 12 * 60 && s.is_active_player())
    })
}

/// Resolves the starting time and location for `date`, given whether the player woke up away.
pub fn resolve_day_start(career: &Career, date: Date, away: bool) -> DayStartPreview {
    let morning_base = if career.seat.manager {
        career.training.daily_blocks.morning_start.clamp(DAY_START, 11 * 60)
    } else {
        DEFAULT_START_MINUTE
    };

    let make = |minute: u16, place: Place, reason: String| DayStartPreview {
        minute,
        clock: clock(minute),
        place,
        reason,
    };

    match day_start_setting(career) {
        DayStart::Custom { minute, place } => {
            let m = minute.clamp(CUSTOM_START_MIN, CUSTOM_START_MAX);
            if away {
                make(m, Place::Hotel, "Overnight stay".into())
            } else {
                make(m, place, "Custom day start".into())
            }
        }
        DayStart::FirstEvent => {
            // Find the earliest planned, non-delegated diary entry in the morning up to `morning_base`.
            let earliest_morning_entry = career
                .agenda
                .entries
                .iter()
                .filter(|e| {
                    e.date == date
                        && e.status == Status::Planned
                        && e.kind != Kind::DayOff
                        && !is_auto_flow_entry(e)
                        && !(e.kind.meeting() && e.auto)
                })
                .min_by_key(|e| e.start());

            if away {
                if let Some(e) = earliest_morning_entry.filter(|e| e.start() < morning_base) {
                    let m = e.start().clamp(DAY_START, morning_base);
                    return make(m, Place::Hotel, format!("Before {}", e.title().to_lowercase()));
                }
                return make(morning_base, Place::Hotel, "Overnight stay".into());
            }

            // 1) A non-delegated booking strictly earlier than the normal morning start (e.g. 08:00/08:30).
            if let Some(e) = earliest_morning_entry.filter(|e| e.start() < morning_base) {
                let m = e.start().clamp(DAY_START, morning_base);
                let place = if e.kind == Kind::Travel { start_default(career) } else { e.place() };
                return make(m, place, e.title());
            }

            // 2) Home matchday: start at 09:00 at the stadium so the squad & staff are right there.
            if let Some(f) = match_today(career, date) {
                if f.home == career.club_id && !f.neutral {
                    let m = DEFAULT_START_MINUTE.min(f.ko().saturating_sub(90).max(DAY_START));
                    return make(m, Place::Stadium, "Matchday at the stadium".into());
                }
            }

            // 3) Explicit personal day off.
            if career
                .agenda
                .entries
                .iter()
                .any(|e| e.date == date && e.status == Status::Planned && e.kind == Kind::DayOff)
            {
                return make(morning_base, Place::Home, "Day off".into());
            }

            // 4) Non-delegated booking right at `morning_base` (e.g. 09:00 presser or board meeting).
            if let Some(e) = earliest_morning_entry.filter(|e| e.start() == morning_base) {
                let place = if e.kind == Kind::Travel { start_default(career) } else { e.place() };
                return make(morning_base, place, e.title());
            }

            // 5) Default morning arrival: stay in the morning even on rest days or afternoon-only days.
            let base_place = start_default(career);
            let reason = if career.seat.manager {
                if match_today(career, date).is_some() {
                    "Matchday morning".into()
                } else if has_active_morning_training(career, date) {
                    "First training session".into()
                } else {
                    "Morning at the training ground".into()
                }
            } else {
                "Morning at the club office".into()
            };
            make(morning_base, base_place, reason)
        }
    }
}

/// Toggles whether routine diary/meeting reminders appear as Deadline items in the Inbox.
pub fn set_inbox_reminders(career: &mut Career, on: bool) {
    career.agenda.inbox_reminders = on;
}

fn match_today(career: &Career, date: Date) -> Option<&super::Fixture> {
    career.season.fixtures.iter().find(|f| f.date == date && (f.home == career.club_id || f.away == career.club_id))
}

/// Brings `now` up to today: starts at the first meaningful morning event by default
/// (or the player's custom time and place), unless staying overnight in another town.
fn refresh(career: &mut Career) {
    let today = career.date;
    if career.agenda.now.as_ref().is_some_and(|n| n.date == today) {
        return;
    }
    career.agenda.met_today.clear();
    career.agenda.vip_notified.clear();
    career.agenda.vip_alerts.clear();
    career.agenda.at_match = None;
    career.agenda.last_busy = None;
    career.agenda.trip_home = TripHome::default();
    let away = career.agenda.overnight.take();
    let start = resolve_day_start(career, today, away.is_some());
    career.agenda.now = Some(Now {
        date: today,
        slot: Slot::at(start.minute),
        place: start.place,
        day_over: false,
        minute: start.minute,
        away,
    });
}

fn now(career: &Career) -> Now {
    match &career.agenda.now {
        Some(n) if n.date == career.date => n.clone(),
        _ => {
            let away = career.agenda.overnight.clone();
            let start = resolve_day_start(career, career.date, away.is_some());
            Now {
                date: career.date,
                slot: Slot::at(start.minute),
                place: start.place,
                day_over: false,
                minute: start.minute,
                away,
            }
        }
    }
}

/// The time now, in minutes after midnight.
pub fn minute(career: &Career) -> u16 {
    now(career).minute
}

/// Where the player is now.
pub fn place(career: &Career) -> Place {
    now(career).place
}

/// The club's home town.
pub fn home(world: &World, career: &Career) -> Spot {
    travel::club_spot(world, career.club_id)
}

/// The other town the player is in, or another club's ground in the home town.
pub fn away(career: &Career) -> Option<Spot> {
    now(career).away
}

/// The town the player is in now.
pub fn town(world: &World, career: &Career) -> Spot {
    now(career).away.unwrap_or_else(|| home(world, career))
}

/// Minutes between two places in the same town.
pub fn local_minutes(from: Place, to: Place) -> u16 {
    if from == to {
        0
    } else if from.site() == to.site() {
        5
    } else if from == Place::Town || to == Place::Town {
        if from == Place::Home || to == Place::Home { 20 } else { 15 }
    } else if from == Place::Home || to == Place::Home {
        30
    } else {
        20
    }
}

/// Sets the clock (and the slot that goes with it).
fn set_minute(career: &mut Career, minute: u16) {
    refresh(career);
    let n = career.agenda.now.as_mut().expect("refreshed");
    n.minute = minute.min(24 * 60 - 1);
    n.slot = Slot::at(n.minute);
    n.day_over = n.minute >= DAY_END;
}

/// Uses up time on something (a visit, a meeting, a talk).
fn spend(career: &mut Career, minutes: u16) {
    let m = now(career).minute;
    set_minute(career, m.saturating_add(minutes));
    career.agenda.last_busy = Some(now(career).minute);
}

/// Time taken by a conversation face to face or a meeting.
pub fn spend_talk(career: &mut Career, minutes: u16) {
    if active(career) {
        spend(career, minutes);
    }
}

/// A meeting's conversation ended: the diary entry is done.
pub fn meeting_over(career: &mut Career, id: u32, text: String) {
    if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id && e.status == Status::Planned) {
        e.status = Status::Done;
        e.outcome = Some(text);
    }
}

/// How the player gets from here to `place` in the town `to` (None: home).
/// Returns the minutes and, for a journey between towns, the journey.
pub fn route(world: &World, career: &Career, to_town: Option<&Spot>, to: Place) -> (u16, Option<Journey>) {
    let n = now(career);
    let here = n.away.clone().unwrap_or_else(|| home(world, career));
    let there = to_town.cloned().unwrap_or_else(|| home(world, career));
    let j = travel::journey(&here, &there);
    if j.mode == Mode::Local && here.town == there.town {
        // The player's own home and car are in the home town.
        let minutes = if n.away.is_none() { super::city::trip(world, career, n.place, to) } else { local_minutes(n.place, to) };
        return (minutes, None);
    }
    (j.minutes, Some(j))
}

/// Moves the player within the town, or back home from another town. The
/// clock moves on by the journey.
pub fn go(world: &World, career: &mut Career, to: Place) -> Result<String, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    refresh(career);
    let n = now(career);
    if n.place == to {
        return Ok(format!("You are already {}.", to.at_phrase()));
    }
    // From another club's ground in the home town, the way into town leads home.
    let staying_away =
        n.away.as_ref().is_some_and(|a| Place::AWAY.contains(&to) && (to != Place::Town || (a.club.is_some() && !super::city::at_home(world, career, a))));
    if n.away.is_none() && to == Place::Hotel {
        return Err("You only stay in a hotel away from home.".into());
    }
    let target = if staying_away { n.away.clone() } else { None };
    let (minutes, journey) = route(world, career, target.as_ref(), to);
    let arrive = n.minute + minutes;
    if arrive > DAY_END && to != Place::Home && to != Place::Hotel {
        return Err(format!("It would be {} before you got there. Try tomorrow.", clock(arrive.min(24 * 60 - 1))));
    }
    let left = move_to(world, career, target, to, arrive);
    check_vip_arrivals(world, career);
    let text = match journey {
        Some(j) => {
            format!("You travel home {} ({}). You arrive {} at {}.", j.mode.word(), travel::duration(j.minutes), to.at_phrase(), clock(arrive))
        }
        None => format!("You head {} ({}). It is {}.", to.to_phrase(), travel::duration(minutes), clock(arrive.min(24 * 60 - 1))),
    };
    let warn = schedule_warning(world, career);
    Ok(format!("{}{text}{warn}", left_behind(&left)))
}

/// Passes time at the player's current location without travelling.
/// `minutes = Some(m)` waits `m` minutes (stopping early if a scheduled event
/// or today's match arrival/kick-off starts sooner, and never passing end-of-day);
/// `minutes = None` waits right up to the next scheduled event or kick-off today.
pub fn wait(world: &World, career: &mut Career, minutes: Option<u16>) -> Result<String, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    refresh(career);
    let n = now(career);
    if n.day_over || n.minute >= DAY_END {
        return Err("The day is already over. Click Continue to move to tomorrow.".into());
    }
    let upcoming = next_today(world, career);
    let match_ko = match_today(career, career.date)
        .filter(|f| f.result.is_none() && career.agenda.at_match != Some(f.id))
        .map(|f| f.ko());
    let target = match minutes {
        Some(m) => {
            let m = m.clamp(5, 240);
            let mut dst = (n.minute + m).min(DAY_END);
            if let Some((ev_t, _)) = &upcoming {
                if *ev_t > n.minute && *ev_t < dst {
                    dst = *ev_t;
                }
            }
            if let Some(ko) = match_ko {
                if ko > n.minute && ko < dst {
                    dst = ko;
                }
            }
            dst
        }
        None => match &upcoming {
            Some((ev_t, _)) if *ev_t > n.minute => (*ev_t).min(DAY_END),
            Some((_, Next::Match(_))) => {
                if let Some(ko) = match_ko.filter(|&ko| ko > n.minute) {
                    ko.min(DAY_END)
                } else if let Some(ko) = match_ko {
                    return Ok(format!("Kick-off was at {}. Click Continue to go to the match.", clock(ko)));
                } else {
                    return Ok(format!("It is already {}.", clock(n.minute)));
                }
            }
            Some((ev_t, _)) => return Ok(format!("Your next event is already at {}.", clock(*ev_t))),
            None => return Err("Nothing else is scheduled today.".into()),
        },
    };
    if target <= n.minute {
        return Ok(format!("It is already {}.", clock(n.minute)));
    }
    let waited = target - n.minute;
    set_minute(career, target);
    check_vip_arrivals(world, career);
    let warn = schedule_warning(world, career);
    let arrived_at_ko = match_ko.is_some_and(|ko| ko == target);
    let arrived_at_event = upcoming.as_ref().is_some_and(|(ev_t, _)| *ev_t == target);
    if arrived_at_ko {
        Ok(format!("You wait {} until kick-off at {}.{warn}", travel::duration(waited), clock(target)))
    } else if arrived_at_event {
        let ev_title = match &upcoming.unwrap().1 {
            Next::Entry(e) => e.title().to_lowercase(),
            Next::Match(_) => "matchday arrival".to_string(),
        };
        Ok(format!("You wait {} until your {ev_title} at {}.{warn}", travel::duration(waited), clock(target)))
    } else {
        Ok(format!("You wait {} {}. It is {}.{warn}", travel::duration(waited), n.place.at_phrase(), clock(target)))
    }
}

/// "You walked out on Ann Lee. " when leaving people mid-conversation.
fn left_behind(names: &[String]) -> String {
    if names.is_empty() {
        String::new()
    } else {
        format!("You walked out on your talk with {}; they were not pleased. ", names.join(" and "))
    }
}

/// Moves the player. Leaving the place (or the town) ends any talk face to
/// face or meeting there; returns who was left behind.
fn move_to(world: &World, career: &mut Career, away: Option<Spot>, place: Place, minute: u16) -> Vec<String> {
    let n = now(career);
    let moving = n.place != place || n.away.as_ref().map(|a| &a.town) != away.as_ref().map(|a| &a.town);
    let left = if moving { talk::chat::leave_in_person(world, career) } else { vec![] };
    if moving {
        career.city.inside = None;
    }
    set_minute(career, minute);
    let n = career.agenda.now.as_mut().expect("refreshed");
    n.place = place;
    n.away = away;
    left
}

/// Travels to another club's ground now.
pub fn visit_club(world: &World, career: &mut Career, club: Id) -> Result<String, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    if club == career.club_id {
        return go(world, career, Place::Stadium);
    }
    let name = world.club(club).map(|c| c.name.clone()).ok_or("No such club.")?;
    refresh(career);
    let dest = travel::club_spot(world, club);
    let n = now(career);
    let (minutes, journey) = route(world, career, Some(&dest), Place::Stadium);
    let arrive = n.minute + minutes;
    if arrive > DAY_END - 60 {
        return Err(format!(
            "{name} is {} away; you would not get there until {}. Book a visit instead.",
            travel::duration(minutes),
            clock(arrive.min(24 * 60 - 1))
        ));
    }
    let left = move_to(world, career, Some(dest.clone()), Place::Stadium, arrive);
    let how = journey.map(|j| format!(" {} ({})", j.mode.word(), travel::duration(j.minutes))).unwrap_or_default();
    let warn = schedule_warning(world, career);
    Ok(format!("{}You travel to {name}'s ground in {}{how}. It is {}.{warn}", left_behind(&left), dest.town, clock(arrive)))
}

/// Travels to the centre of the town where a club plays, or back into the home town.
pub fn visit_town(world: &World, career: &mut Career, club: Id) -> Result<String, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    refresh(career);
    let n = now(career);
    let dest = travel::club_spot(world, club);
    let dest = (!super::city::at_home(world, career, &dest)).then_some(dest);
    let there = match (&n.away, &dest) {
        (Some(a), Some(d)) => a.town == d.town,
        (Some(a), None) => super::city::at_home(world, career, a),
        (None, d) => d.is_none(),
    };
    if there {
        return go(world, career, Place::Town);
    }
    let name = dest.as_ref().map_or_else(|| home(world, career).town, |d| d.town.clone());
    let (minutes, journey) = route(world, career, dest.as_ref(), Place::Town);
    let arrive = n.minute + minutes;
    if arrive > DAY_END - 60 {
        return Err(format!("{name} is {} away. Set off earlier in the day.", travel::duration(minutes)));
    }
    let left = move_to(world, career, dest, Place::Town, arrive);
    check_vip_arrivals(world, career);
    let how = journey.map_or("", |j| j.mode.word());
    let warn = schedule_warning(world, career);
    Ok(format!("{}You travel to {name} {how} ({}). It is {}.{warn}", left_behind(&left), travel::duration(minutes), clock(arrive)))
}

/// Human-readable description of where the manager currently is in the diary.
fn current_whereabouts(world: &World, career: &Career) -> String {
    let n = now(career);
    match &n.away {
        Some(spot) => spot.town.clone(),
        None => format!("{} ({})", n.place.at_phrase(), home(world, career).town),
    }
}

/// Checks whether the manager can reach today's fixture from his current diary
/// position and time. Returns [`MatchdayPresence::AtGround`] for non-managers
/// or careers without an active diary.
pub fn matchday_presence(world: &World, career: &Career, fixture: &super::Fixture) -> MatchdayPresence {
    if !active(career) || !career.manages(career.club_id) {
        return MatchdayPresence::AtGround;
    }
    let n = now(career);
    let v = venue(world, career, fixture);
    let home_spot = home(world, career);
    let away = (v.town != home_spot.town).then(|| v.clone());
    let ko = fixture.ko();
    let here_town = n.away.as_ref().map(|a| a.town.as_str()).unwrap_or(home_spot.town.as_str());
    if n.place == Place::Stadium && here_town == v.town {
        if n.minute <= ko + 5 {
            return MatchdayPresence::AtGround;
        }
        let late = n.minute.saturating_sub(ko);
        if late < 85 {
            return MatchdayPresence::Late { minutes: late.max(1), from: v.town };
        }
        return MatchdayPresence::Absent { location: current_whereabouts(world, career) };
    }
    let (travel_mins, _) = route(world, career, away.as_ref(), Place::Stadium);
    let arrive = n.minute + travel_mins;
    if arrive <= ko + 5 {
        MatchdayPresence::AtGround
    } else if arrive < ko + 85 {
        MatchdayPresence::Late { minutes: (arrive - ko).max(1), from: current_whereabouts(world, career) }
    } else {
        MatchdayPresence::Absent { location: current_whereabouts(world, career) }
    }
}

/// Warning appended after a matchday move if the manager will now be late or
/// miss kick-off altogether.
fn matchday_travel_warning(world: &World, career: &Career) -> String {
    let Some(f) = match_today(career, career.date).filter(|f| f.result.is_none()).cloned() else {
        return String::new();
    };
    let opp_id = if f.home == career.club_id { f.away } else { f.home };
    let opp = world.club(opp_id).map(|c| c.name.clone()).unwrap_or_else(|| "today's opponents".into());
    match matchday_presence(world, career, &f) {
        MatchdayPresence::AtGround => String::new(),
        MatchdayPresence::Late { minutes, .. } => format!(
            " Warning: kick-off against {opp} is at {} — you will arrive about {minutes} minutes late and your assistant will start the match.",
            clock(f.ko())
        ),
        MatchdayPresence::Absent { .. } => format!(
            " Warning: kick-off against {opp} is at {} — you will not make it back in time and your assistant will have to take charge.",
            clock(f.ko())
        ),
    }
}

/// Warning appended after any time-spending or travel action if today's match
/// or any planned diary commitment today is now late, overdue, or missed.
pub(crate) fn schedule_warning(world: &World, career: &Career) -> String {
    if !active(career) {
        return String::new();
    }
    let mut parts: Vec<String> = Vec::new();
    let match_w = matchday_travel_warning(world, career);
    if !match_w.is_empty() {
        parts.push(match_w.trim_start().to_string());
    }
    let n = now(career);
    let mut due_today: Vec<&Entry> = career
        .agenda
        .entries
        .iter()
        .filter(|e| e.date == career.date && e.status == Status::Planned && !e.reached && e.kind != Kind::DayOff)
        .collect();
    due_today.sort_by_key(|e| e.start());
    for e in due_today {
        if parts.len() >= 2 {
            break;
        }
        let dest = entry_town(world, career, e);
        let (mins, _) = route(world, career, dest.as_ref(), e.place());
        let arrive = n.minute.saturating_add(mins);
        let title = e.title();
        if n.day_over || arrive >= DAY_END || arrive > e.end() {
            if e.auto {
                parts.push(format!("Warning: {title} ({}) has passed — it will be handled without you.", clock(e.start())));
            } else {
                parts.push(format!("Warning: you are overdue for {title} ({}).", clock(e.start())));
            }
        } else if arrive > e.start().saturating_add(5) {
            let late = arrive.saturating_sub(e.start()).max(1);
            parts.push(format!("Warning: {title} starts at {} — from here you will arrive about {late} minutes late.", clock(e.start())));
        }
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" {}", parts.join(" "))
    }
}

/// Applies board, owner, dressing-room, media and KickFeed fallout when the
/// manager arrives late or misses a matchday altogether.
pub fn settle_matchday_presence(world: &mut World, career: &mut Career, fixture: &super::Fixture, presence: &MatchdayPresence) {
    if !career.manages(career.club_id) || matches!(presence, MatchdayPresence::AtGround) {
        return;
    }
    // Avoid double-recording if already settled for this fixture.
    if career.agenda.absences.iter().any(|a| a.fixture_id == fixture.id) {
        return;
    }
    let club = career.club_id;
    let opp_id = if fixture.home == club { fixture.away } else { fixture.home };
    let opp_name = world.club(opp_id).map(|c| c.name.clone()).unwrap_or_else(|| "the opposition".into());
    let club_name = world.club(club).map(|c| c.name.clone()).unwrap_or_else(|| "the club".into());
    let is_home = fixture.home == club;
    let is_derby = world.club(fixture.home).is_some_and(|c| c.rival_ids.contains(&fixture.away))
        || world.club(fixture.away).is_some_and(|c| c.rival_ids.contains(&fixture.home));
    let round_lc = fixture.round_name.to_ascii_lowercase();
    let is_final = round_lc.contains("final") && !round_lc.contains("quarter") && !round_lc.contains("semi");
    let is_semi = round_lc.contains("semi");
    let is_euro_ko = fixture.knockout && career.season.euro.iter().any(|e| e.competition_id == fixture.competition_id);
    let big_game = is_final || is_semi || is_derby || is_euro_ko;
    let owner_id = world.club(club).map(|c| c.owner_id);
    let chair = owner_id.and_then(|id| world.owner(id)).map(|o| o.person.full_name()).unwrap_or_else(|| "The chairman".into());

    match presence {
        MatchdayPresence::AtGround => {}
        MatchdayPresence::Absent { location } => {
            career.agenda.absences.push(AbsenceRecord {
                fixture_id: fixture.id,
                date: fixture.date,
                opponent: opp_id,
                location: location.clone(),
                late_minutes: None,
                is_home,
                big_game,
            });
            let conf_hit = if is_final {
                -12.0
            } else if big_game || is_home {
                -8.0
            } else {
                -5.0
            };
            let trust_hit = if is_final {
                -16
            } else if big_game || is_home {
                -12
            } else {
                -8
            };
            super::board::record_confidence(career, conf_hit, format!("Missed matchday vs {opp_name} ({location})"));
            if let Some(oid) = owner_id {
                relations::adjust(career, Who::Owner(oid), Who::User, trust_hit, -6, 0);
            }
            // Team leaders and senior starters resent a no-show.
            let leader_hit = if big_game { -6 } else { -4 };
            let captain = career.clubs.get(&club).and_then(|c| c.tactic.takers.captain);
            let vice = career.extra.captaincy.vice;
            let leaders: Vec<Id> = world
                .squad(club)
                .filter(|p| {
                    p.squad == SquadRole::Senior
                        && (Some(p.id) == captain || Some(p.id) == vice || p.attributes.leadership >= 70)
                })
                .map(|p| p.id)
                .collect();
            for pid in leaders {
                career.talk.shift_mood(pid, leader_hit);
                relations::adjust(career, Who::Player(pid), Who::User, leader_hit, -2, 0);
            }
            let venue_word = if is_home { "at home " } else { "" };
            let body = format!(
                "{chair}: you were in {location} and missed today's match {venue_word}against {opp_name}, leaving your assistant to run the touchline alone. The board expects an explanation."
            );
            career.message("Board", "Unexplained matchday absence", body.clone());
            let headline = if is_final {
                format!("No-show at the final: {club_name} boss misses {opp_name} clash")
            } else {
                format!("Where was the boss? {club_name} manager misses {opp_name} match")
            };
            super::news::club_story(
                world,
                career,
                super::news::Category::Club,
                &headline,
                &format!("{club_name}'s manager was absent for the game against {opp_name} (reportedly in {location}), leaving the assistant manager in sole charge."),
                if big_game || is_home { 88 } else { 75 },
            );
            let fans = super::kickfeed::fans_of(world, career, club);
            if let Some(&fan) = fans.first() {
                super::kickfeed::publish(
                    world,
                    career,
                    super::kickfeed::Draft::new(
                        super::kickfeed::Author::Fan(fan),
                        super::kickfeed::PostKind::FanTalk,
                        super::kickfeed::Tone::Angry,
                        format!("Our manager didn't even turn up for {opp_name}?! Left the assistant on the touchline while he was off in {location}. Unbelievable."),
                        if big_game { 4 } else { 3 },
                    )
                    .topic("club")
                    .fixture(fixture.id),
                );
            }
        }
        MatchdayPresence::Late { minutes, from } => {
            career.agenda.absences.push(AbsenceRecord {
                fixture_id: fixture.id,
                date: fixture.date,
                opponent: opp_id,
                location: from.clone(),
                late_minutes: Some(*minutes),
                is_home,
                big_game,
            });
            let conf_hit = if *minutes >= 20 || big_game { -4.0 } else { -2.0 };
            let trust_hit = if *minutes >= 20 || big_game { -6 } else { -3 };
            super::board::record_confidence(career, conf_hit, format!("Arrived {minutes}m late vs {opp_name}"));
            if let Some(oid) = owner_id {
                relations::adjust(career, Who::Owner(oid), Who::User, trust_hit, -2, 0);
            }
            career.message(
                "Board",
                "Late arrival on matchday",
                format!("{chair}: arriving {minutes} minutes after kick-off against {opp_name} and leaving your assistant to start the game is not acceptable."),
            );
            if *minutes >= 15 || big_game {
                super::news::club_story(
                    world,
                    career,
                    super::news::Category::Club,
                    &format!("{club_name} boss arrives late for {opp_name} clash"),
                    &format!("The {club_name} manager only reached the dugout {minutes} minutes into the game against {opp_name}, with the assistant taking charge from kick-off."),
                    65,
                );
            }
        }
    }
    if career.agenda.absences.len() > 20 {
        let extra = career.agenda.absences.len() - 20;
        career.agenda.absences.drain(..extra);
    }
}

/// Press question when the manager missed or arrived late for a fixture.
pub fn absence_press_question(career: &Career, fixture_id: u32, opp: &str) -> Option<(String, i32)> {
    let rec = career.agenda.absences.iter().rev().find(|a| a.fixture_id == fixture_id)?;
    match rec.late_minutes {
        None => Some((
            format!("You weren't even at the ground for the match against {opp} — your assistant had to run the touchline alone. Where were you?"),
            if rec.big_game || rec.is_home { 5 } else { 4 },
        )),
        Some(m) => Some((
            format!("You arrived {m} minutes after kick-off against {opp}, leaving your assistant to start the match. What happened?"),
            2,
        )),
    }
}

/// Where a fixture is played.
pub fn venue(world: &World, career: &Career, f: &super::Fixture) -> Spot {
    if f.neutral {
        let nation = world.club(career.club_id).map(|c| c.nation.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "ENG".into());
        return travel::national_spot(world, &nation);
    }
    travel::club_spot(world, f.home)
}

/// The usual kick-off for a day (three o'clock at weekends, a quarter to
/// eight in the week). A fixture's own time is `Fixture::ko()`.
pub fn kickoff(date: Date) -> u16 {
    super::tv::default_kickoff(date)
}

/// Kick-off of the club's match on a day, or the usual time for the day.
fn ko_on(career: &Career, date: Date) -> u16 {
    match_today(career, date).map(|f| f.ko()).unwrap_or_else(|| kickoff(date))
}

/// A non-club fixture being played at `host_club`'s stadium today (for live scouting).
fn other_club_match_today(career: &Career, host_club: Id) -> Option<&super::Fixture> {
    career
        .season
        .fixtures
        .iter()
        .find(|f| f.date == career.date && f.result.is_none() && f.home == host_club && f.home != career.club_id && f.away != career.club_id)
}

/// Parses a `Who::key()` string back to `Who`.
fn who_from_key(key: &str) -> Option<Who> {
    let (kind, rest) = key.split_once(':')?;
    let id: Id = rest.parse().ok()?;
    match kind {
        "player" => Some(Who::Player(id)),
        "staff" => Some(Who::Staff(id)),
        "owner" => Some(Who::Owner(id)),
        "agent" => Some(Who::Agent(id)),
        "journalist" => Some(Who::Journalist(id)),
        "referee" => Some(Who::Referee(id)),
        "guardian" => Some(Who::Guardian(id)),
        _ => None,
    }
}

/// Where the travelling squad & coaches are right now on an away trip.
/// Keeps the squad in exactly one venue at a time: at the team hotel before
/// pre-match arrival (KO - 2h) and after returning post-match (KO + 2h30), and
/// at the stadium during the match window.
fn away_squad_place(world: &World, career: &Career, away: &Spot, minute: u16) -> Option<Place> {
    if let Some(f) = match_today(career, career.date).filter(|f| venue(world, career, f).town == away.town) {
        let ko = f.ko();
        let arrive_stadium = ko.saturating_sub(120);
        let leave_stadium = ko.saturating_add(150);
        if career.agenda.at_match == Some(f.id) {
            return Some(Place::Stadium);
        }
        if f.result.is_some() && minute >= leave_stadium {
            return Some(Place::Hotel);
        }
        return if minute >= arrive_stadium {
            Some(Place::Stadium)
        } else {
            Some(Place::Hotel)
        };
    }
    if away_match_tomorrow(world, career, away) {
        return Some(Place::Hotel);
    }
    None
}

/// Whether somebody who was asked to come to a town came to the one the player is in.
fn came_here(world: &World, career: &Career, s: &talk::SummonOverride) -> bool {
    let here = || super::city::town_now(world, career).map(|t| t.key);
    match &s.town {
        Some(key) => here().as_ref() == Some(key),
        None => away(career).is_none_or(|a| super::city::at_home(world, career, &a)),
    }
}

/// Whether `who` was asked to come into this town and is still here.
pub(crate) fn came_to_town(world: &World, career: &Career, who: Who) -> bool {
    let s = career.talk.summons.get(&who.key());
    s.is_some_and(|s| s.date == career.date && s.place == Place::Town && minute(career) < s.until && came_here(world, career, s))
}

/// The people at a place, for the career's club. In town, only those in the same restaurant,
/// pub and so on as the player: who else is out is not known until the player walks in.
pub fn people_at(world: &World, career: &Career, at: Place) -> Vec<Who> {
    let n = now(career);
    let cache = crate::talk::whereabouts::WhereaboutsCache::new(world, career, n.minute);
    people_at_cached(world, career, at, &cache)
}

pub(crate) fn people_at_cached(
    world: &World,
    career: &Career,
    at: Place,
    cache: &crate::talk::whereabouts::WhereaboutsCache<'_>,
) -> Vec<Who> {
    let all = everyone_at_cached(world, career, at, cache);
    if at == Place::Town {
        super::city::in_company(world, career, all)
    } else {
        all
    }
}

pub(crate) fn everyone_at_cached(
    world: &World,
    career: &Career,
    at: Place,
    cache: &crate::talk::whereabouts::WhereaboutsCache<'_>,
) -> Vec<Who> {
    let club = career.club_id;
    let n = now(career);
    let minute = n.minute;
    if let Some(away) = n.away.as_ref().filter(|a| at != Place::Town || !super::city::at_home(world, career, a)) {
        let squad_place = away_squad_place(world, career, away, minute);
        let match_in_away_town = match_today(career, career.date).is_some_and(|f| venue(world, career, f).town == away.town);
        return match at {
            Place::Stadium if squad_place == Some(Place::Stadium) => people_at_home_ground_cached(career, cache),
            Place::Stadium if match_in_away_town => vec![],
            Place::Stadium => match away.club {
                Some(c) if c != club => {
                    let mut v = Vec::new();
                    if let Some(o) = world.club(c) {
                        v.push(Who::Owner(o.owner_id));
                    }
                    v.extend(world.club_staff(c).filter(|s| s.role == StaffRole::Manager).map(|s| Who::Staff(s.id)));
                    if let Some(fx) = other_club_match_today(career, c) {
                        if let Some(ao) = world.club(fx.away) {
                            let w = Who::Owner(ao.owner_id);
                            if !v.contains(&w) {
                                v.push(w);
                            }
                        }
                        for s in world.club_staff(fx.away).filter(|s| s.role == StaffRole::Manager) {
                            let w = Who::Staff(s.id);
                            if !v.contains(&w) {
                                v.push(w);
                            }
                        }
                        if let Some(&jid) = cache.press_pack.first() {
                            v.push(Who::Journalist(jid));
                        }
                    }
                    v
                }
                _ => vec![],
            },
            Place::Hotel if squad_place == Some(Place::Hotel) => people_at_home_ground_cached(career, cache),
            Place::Town => {
                let mut v: Vec<Who> =
                    career.talk.summons.keys().filter_map(|k| who_from_key(k)).filter(|w| came_to_town(world, career, *w)).collect();
                let others = super::city::others_out(world, career);
                others.iter().for_each(|o| if !v.contains(&o.who) { v.push(o.who) });
                v
            }
            _ => vec![],
        };
    }
    if at == Place::Hotel || at == Place::Home {
        return vec![];
    }

    let mut out = Vec::new();
    let mut push_unique = |w: Who| {
        if !out.contains(&w) {
            out.push(w);
        }
    };

    // Home matchday: squad and coaches gather at the stadium.
    if at == Place::Stadium && match_today(career, career.date).is_some() {
        for w in people_at_home_ground_cached(career, cache) {
            push_unique(w);
        }
    }

    // Walk-ins wait at the club office door regardless of time.
    if at == Place::Office {
        for w in crate::talk::initiative::walk_ins(career) {
            push_unique(w);
        }
    }

    // Anyone explicitly summoned to this location today.
    for (k, s) in &career.talk.summons {
        if s.date == career.date && s.place == at && minute < s.until && (at != Place::Town || came_here(world, career, s)) {
            if let Some(w) = who_from_key(k) {
                push_unique(w);
            }
        }
    }

    // Single source of truth: ask whereabouts where every club-linked person is right now.
    let at_here = |w: Who| {
        crate::talk::whereabouts::whereabouts_cached(world, career, w, minute, cache).is_some_and(|wb| wb.at == Some(at))
    };

    if !career.seat.owner {
        if let Some(c) = world.club(club) {
            let w = Who::Owner(c.owner_id);
            if at_here(w) {
                push_unique(w);
            }
        }
    }

    // All club staff (coaching, medical, recruitment, analysis, DoF/TD, youth, and board).
    for s in &cache.club_staff_list {
        if career.seat.manager && s.role == StaffRole::Manager {
            continue;
        }
        if s.role == StaffRole::NationalCoach {
            continue;
        }
        let w = Who::Staff(s.id);
        if at_here(w) {
            push_unique(w);
        }
    }
    for s in &cache.club_board_list {
        let w = Who::Staff(s.id);
        if at_here(w) {
            push_unique(w);
        }
    }

    // Club players (senior, reserve, youth, and loaned-in; loaned-out players belong to the borrowing club_id).
    for p in &cache.club_players {
        let w = Who::Player(p.id);
        if at_here(w) {
            push_unique(w);
        }
    }

    // Club press pack (event-driven press room, occasional beat visits, evening pubs).
    for &jid in &cache.press_pack {
        let w = Who::Journalist(jid);
        if at_here(w) {
            push_unique(w);
        }
    }

    // Relevant agents spotted in town (capped to 2 so town stays believable).
    if at == Place::Town {
        let mut agent_count = 0usize;
        for &aid in &cache.relevant_agents {
            let w = Who::Agent(aid);
            if at_here(w) {
                push_unique(w);
                agent_count += 1;
                if agent_count >= 2 {
                    break;
                }
            }
        }
        for o in super::city::others_out(world, career) {
            push_unique(o.who);
        }
    }

    out
}

/// The squad and the coaches, wherever they are together.
fn people_at_home_ground_cached(career: &Career, cache: &crate::talk::whereabouts::WhereaboutsCache<'_>) -> Vec<Who> {
    let mut roles = vec![StaffRole::AssistantManager, StaffRole::Coach, StaffRole::GoalkeepingCoach, StaffRole::FitnessCoach, StaffRole::Physio];
    if !career.seat.manager {
        roles.push(StaffRole::Manager);
    }
    let mut out: Vec<Who> = cache.club_staff_list.iter().filter(|s| roles.contains(&s.role.base())).map(|s| Who::Staff(s.id)).collect();
    out.extend(
        cache
            .club_players
            .iter()
            .filter(|p| {
                (p.squad == SquadRole::Senior || career.academy.with_first_team.contains(&p.id))
                    && !crate::talk::comms::on_leave(career, p.id)
                    && !career.intl.away.get(&p.id).is_some_and(|(from, until, _)| career.date >= *from && career.date <= *until)
            })
            .map(|p| Who::Player(p.id)),
    );
    out
}

/// True if the club plays tomorrow in the town the player is in.
fn away_match_tomorrow(world: &World, career: &Career, at: &Spot) -> bool {
    match_today(career, career.date.add_days(1)).is_some_and(|f| venue(world, career, f).town == at.town)
}

/// Who is where the player is now.
pub fn present(world: &World, career: &Career) -> Vec<Who> {
    people_at(world, career, place(career))
}

/// Cached variant of [`present`] when caller already built a `WhereaboutsCache`.
pub(crate) fn present_cached(
    world: &World,
    career: &Career,
    cache: &crate::talk::whereabouts::WhereaboutsCache<'_>,
) -> Vec<Who> {
    people_at_cached(world, career, place(career), cache)
}

/// True if `who` is where the player is, so a word can be face to face.
pub fn face_to_face(world: &World, career: &Career, who: Who) -> bool {
    active(career) && people_at(world, career, place(career)).contains(&who)
}

/// How a conversation with `who` would happen now.
#[derive(Debug, Clone, Serialize)]
pub struct Setting {
    pub place: Place,
    pub slot: Slot,
    pub face_to_face: bool,
    /// A meeting the player is in right now, if any.
    pub meeting: Option<Kind>,
    /// What makes the moment urgent, if anything.
    pub crisis: Option<String>,
}

pub fn setting(world: &World, career: &Career, who: Who) -> Setting {
    let n = now(career);
    let meeting = career
        .agenda
        .entries
        .iter()
        .find(|e| {
            e.date == n.date && e.kind.meeting() && e.place() == n.place && e.start() <= n.minute + 30 && n.minute < e.end() + 30 && e.invitees.contains(&who)
        })
        .map(|e| e.kind);
    Setting { place: n.place, slot: n.slot, face_to_face: face_to_face(world, career, who), meeting, crisis: crisis(world, career) }
}

// ------------------------------------------------------------ context

/// Wins, draws and losses in the club's last five matches.
fn form(career: &Career) -> (u8, u8, u8) {
    let club = career.club_id;
    let mut played: Vec<&super::Fixture> = career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club || f.away == club)).collect();
    played.sort_by_key(|f| f.date);
    let (mut w, mut d, mut l) = (0, 0, 0);
    for f in played.iter().rev().take(5) {
        let r = f.result.as_ref().expect("played");
        let (gf, ga) = if f.home == club { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
        match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => w += 1,
            std::cmp::Ordering::Equal => d += 1,
            std::cmp::Ordering::Less => l += 1,
        }
    }
    (w, d, l)
}

fn squad_ids(world: &World, career: &Career) -> Vec<Id> {
    world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect()
}

fn squad_mood(world: &World, career: &Career) -> i32 {
    let ids = squad_ids(world, career);
    if ids.is_empty() {
        return 0;
    }
    ids.iter().map(|&i| i32::from(career.talk.mood(i))).sum::<i32>() / ids.len() as i32
}

fn injured(world: &World, career: &Career) -> Vec<(String, u16)> {
    let mut v: Vec<(String, u16)> = world
        .squad(career.club_id)
        .filter_map(|p| career.players.get(&p.id).filter(|s| s.injury_days > 0).map(|s| (p.person.full_name(), s.injury_days)))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    v
}

fn confidence(career: &Career) -> f32 {
    career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0)
}

/// What makes now genuinely urgent, if anything.
pub fn crisis(world: &World, career: &Career) -> Option<String> {
    let (_, _, l) = form(career);
    if l >= 3 {
        return Some(format!("{l} defeats in the last five games"));
    }
    if active(career) && !career.seat.owner && confidence(career) < 30.0 {
        return Some("the board is losing patience".into());
    }
    if squad_mood(world, career) <= -20 {
        return Some("the dressing room is unhappy".into());
    }
    let hurt = injured(world, career).len();
    if hurt >= 5 {
        return Some(format!("{hurt} players injured"));
    }
    let d = career.date;
    if (d.month == 8 && d.day >= 29) || (d.month == 1 && d.day >= 29) {
        return Some("the transfer window is about to shut".into());
    }
    None
}

fn manager_staff(world: &World, career: &Career) -> Option<Id> {
    if career.seat.manager {
        return None;
    }
    world.club_staff(career.club_id).find(|s| s.role == StaffRole::Manager).map(|s| s.id)
}

/// Days to the next match, and whether it is a big one (a cup tie or a rival).
fn days_to_next_match(world: &World, career: &Career) -> Option<(i64, bool)> {
    let next = career.next_fixture()?;
    let opp = if next.home == career.club_id { next.away } else { next.home };
    let rival = world.club(career.club_id).is_some_and(|c| c.rival_ids.contains(&opp));
    let big = rival || matches!(next.kind, FixtureKind::Cup | FixtureKind::Playoff);
    Some((career.date.days_until(next.date), big && next.kind != FixtureKind::Friendly))
}

// ------------------------------------------------------------ invitees

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub who: Who,
    pub name: String,
    pub role: String,
    /// Invited unless the player changes it.
    pub default: bool,
}

/// Who can be invited to a meeting of this kind.
pub fn candidates(world: &World, career: &Career, kind: Kind) -> Vec<Candidate> {
    let club = career.club_id;
    let mut out: Vec<(Who, bool)> = Vec::new();
    match kind {
        Kind::TeamMeeting => {
            out.extend(squad_ids(world, career).into_iter().map(|i| (Who::Player(i), true)));
            for s in world.club_staff(club) {
                let coach = matches!(
                    s.role,
                    StaffRole::Manager | StaffRole::AssistantManager | StaffRole::Coach | StaffRole::GoalkeepingCoach | StaffRole::FitnessCoach
                );
                if coach && !(s.role == StaffRole::Manager && career.seat.manager) {
                    out.push((Who::Staff(s.id), true));
                }
            }
        }
        Kind::ClubMeeting => {
            for s in world.club_staff(club) {
                if s.role == StaffRole::Manager && career.seat.manager {
                    continue;
                }
                let head = matches!(s.role.base(), StaffRole::Manager | StaffRole::AssistantManager | StaffRole::Physio) || s.role.base() == StaffRole::Scout;
                out.push((Who::Staff(s.id), head));
            }
        }
        Kind::BoardMeeting => {
            if let Some(c) = world.club(club) {
                if !career.seat.owner {
                    out.push((Who::Owner(c.owner_id), true));
                }
            }
            if let Some(m) = manager_staff(world, career) {
                out.push((Who::Staff(m), career.seat.owner));
            }
            // The directors: the senior ones are asked by default.
            for s in world.club_board(club) {
                let senior = matches!(s.role, StaffRole::ViceChairman | StaffRole::ChiefExecutive | StaffRole::FinanceDirector);
                out.push((Who::Staff(s.id), senior));
            }
        }
        Kind::PressConference => {
            for (i, j) in world.journalists.iter().enumerate().take(12) {
                out.push((Who::Journalist(j.id), i < 5));
            }
        }
        _ => {}
    }
    out.into_iter().map(|(who, default)| Candidate { who, name: talk::name(world, career, who), role: talk::role_text(world, career, who), default }).collect()
}

// ------------------------------------------------------------ booking

/// True if the club plays on this day.
fn plays(career: &Career, date: Date) -> bool {
    match_today(career, date).is_some()
}

/// Why a slot cannot take this booking, or `Ok` if it can.
pub fn check(career: &Career, date: Date, slot: Slot, kind: Kind, urgent: bool) -> Result<(), String> {
    check_inner(career, date, slot, None, kind, urgent, false)
}

/// Why a time of day cannot take this booking, or `Ok` if it can.
pub fn check_time(career: &Career, date: Date, minute: u16, kind: Kind, urgent: bool) -> Result<(), String> {
    if !(DAY_START..=LAST_START).contains(&minute) || !minute.is_multiple_of(30) {
        return Err("Meetings start on the hour or the half hour, from 08:00 to 22:30.".into());
    }
    check_inner(career, date, Slot::at(minute), Some(minute), kind, urgent, false)
}

/// The latest a booking can start.
pub const LAST_START: u16 = 22 * 60 + 30;

/// How long an entry of this kind takes in the diary (at least half an hour).
fn span(kind: Kind) -> u16 {
    if kind == Kind::DayOff {
        DAY_END - DAY_START
    } else {
        kind.minutes().max(30)
    }
}

/// The planned entry a booking would run into, if any.
fn clash_with(career: &Career, date: Date, slot: Slot, minute: Option<u16>, kind: Kind) -> Option<&Entry> {
    career.agenda.entries.iter().find(|e| clash_with_one(e, date, slot, minute, kind))
}

#[allow(clippy::too_many_arguments)]
fn check_inner(career: &Career, date: Date, slot: Slot, minute: Option<u16>, kind: Kind, urgent: bool, routine: bool) -> Result<(), String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    let today = career.date;
    if date < today {
        return Err("That day has passed.".into());
    }
    if date == today {
        let n = now(career);
        match minute {
            Some(m) if n.day_over || m < n.minute => return Err("That time has gone.".into()),
            None if n.day_over || slot < n.slot => return Err("That part of today has gone.".into()),
            _ => {}
        }
    }
    if kind == Kind::Travel {
        return Err("Journeys are arranged for you.".into());
    }
    if date > today.add_days(180) {
        return Err("The diary only runs six months ahead.".into());
    }
    let matchday = plays(career, date);
    let allow_matchday_media = routine && kind == Kind::MediaSpot;
    if !allow_matchday_media {
        match minute {
            Some(m) if matchday => {
                let ko = ko_on(career, date);
                if m + span(kind) > ko.saturating_sub(120) && m < ko + 120 {
                    return Err(format!("The match: you are needed from {} until the final whistle.", clock(ko.saturating_sub(120))));
                }
            }
            None if matchday && slot >= Slot::at(ko_on(career, date).saturating_sub(120)) => {
                return Err(if ko_on(career, date) < 18 * 60 { "The match takes the afternoon and evening." } else { "The match takes the evening." }.into());
            }
            _ => {}
        }
    }
    if matchday && matches!(kind, Kind::Training | Kind::Academy | Kind::DayOff) {
        return Err("No training on a match day.".into());
    }
    if kind == Kind::Training && minute.is_some_and(|m| m > career.training.daily_blocks.extra_end) {
        return Err(format!("Training finishes by {} (including extra hours).", clock(career.training.daily_blocks.extra_end)));
    }
    if kind == Kind::PressConference && !career.seat.manager && !career.seat.owner && !career.seat.director {
        return Err("You have nothing to tell the press.".into());
    }
    if let Some(c) = clash_with(career, date, slot, minute, kind) {
        if !(urgent && !c.kind.meeting()) {
            let when = if c.minute.is_some() { format!(" at {}", clock(c.start())) } else { String::new() };
            return Err(format!("{}{when} is already booked then.", c.title()));
        }
    }
    if urgent {
        return Ok(());
    }
    if !routine && kind.meeting() && today.days_until(date) < kind.notice() {
        return Err(format!("A {} needs {} days' notice. Call it as urgent to hold it sooner.", kind.title().to_lowercase(), kind.notice()));
    }
    if (kind == Kind::BoardMeeting || (kind == Kind::ClubMeeting && !routine)) && date.weekday() >= 5 {
        return Err("The board and the staff meet on weekdays.".into());
    }
    if matches!(kind, Kind::BoardMeeting | Kind::ClubMeeting) && matchday {
        return Err("Not on a match day.".into());
    }
    let meetings = career.agenda.entries.iter().filter(|e| e.date == date && e.status == Status::Planned && e.kind.meeting()).count();
    let max_meetings = if routine { 3 } else { 2 };
    if kind.meeting() && meetings >= max_meetings {
        return Err("Too many meetings that day already.".into());
    }
    Ok(())
}

/// One start time a booking could take, for the time picker.
#[derive(Debug, Clone, Serialize)]
pub struct TimeOption {
    pub minute: u16,
    /// "14:30".
    pub clock: String,
    /// Why it cannot be booked then, if it cannot.
    pub why: Option<String>,
}

/// The start times for a booking on a day, from eight in the morning to
/// half past ten at night, each with the reason it is not free, if any.
pub fn times(career: &Career, date: Date, kind: Kind, urgent: bool) -> Vec<TimeOption> {
    (DAY_START..=LAST_START).step_by(30).map(|m| TimeOption { minute: m, clock: clock(m), why: check_time(career, date, m, kind, urgent).err() }).collect()
}

/// The first slots that suit a booking, from today.
pub fn suggest(career: &Career, kind: Kind, urgent: bool, count: usize) -> Vec<(Date, Slot)> {
    let mut out = Vec::new();
    let start = if urgent { career.date } else { career.date.add_days(kind.notice()) };
    let preferred: &[Slot] = match kind {
        Kind::Training => &[Slot::Morning, Slot::Afternoon],
        Kind::PressConference => &[Slot::Afternoon, Slot::Morning, Slot::Evening],
        Kind::ClubEvent => &[Slot::Evening, Slot::Afternoon],
        Kind::MediaSpot => &[Slot::Evening, Slot::Afternoon, Slot::Morning],
        _ => &[Slot::Morning, Slot::Afternoon, Slot::Evening],
    };
    for d in 0..60 {
        let date = start.add_days(d);
        for &slot in preferred {
            if check(career, date, slot, kind, urgent).is_ok() {
                out.push((date, slot));
                if out.len() >= count {
                    return out;
                }
                break;
            }
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Booking {
    pub kind: Kind,
    pub date: Date,
    pub slot: Slot,
    /// None: the usual people for this kind.
    #[serde(default)]
    pub invitees: Option<Vec<Who>>,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default)]
    pub auto: bool,
    /// The club to visit (a trip).
    #[serde(default)]
    pub club: Option<Id>,
    /// An exact start time (minutes after midnight, on the half hour from
    /// eight). Without it the booking takes the slot's usual time.
    #[serde(default)]
    pub minute: Option<u16>,
    /// A meeting called right now, where the player is, with the people
    /// who are there.
    #[serde(default)]
    pub now: bool,
}

/// Books an activity or a meeting. Returns its id.
pub fn book(world: &World, career: &mut Career, b: Booking) -> Result<u32, String> {
    refresh(career);
    if b.now {
        return call_now(world, career, b);
    }
    let slot = b.minute.map(Slot::at).unwrap_or(b.slot);
    match b.minute {
        Some(m) => check_time(career, b.date, m, b.kind, b.urgent)?,
        None => check(career, b.date, slot, b.kind, b.urgent)?,
    }
    let invitees = if b.kind.meeting() {
        let allowed: Vec<Who> = candidates(world, career, b.kind).iter().map(|c| c.who).collect();
        let picked: Vec<Who> = match b.invitees {
            Some(v) => v.into_iter().filter(|w| allowed.contains(w)).collect(),
            None => candidates(world, career, b.kind).into_iter().filter(|c| c.default).map(|c| c.who).collect(),
        };
        if picked.is_empty() && b.kind != Kind::BoardMeeting {
            return Err("Invite someone.".into());
        }
        picked
    } else {
        vec![]
    };
    if b.urgent {
        // An urgent booking moves an activity out of the way.
        let ids: Vec<u32> =
            career.agenda.entries.iter().filter(|e| !e.kind.meeting() && clash_with_one(e, b.date, slot, b.minute, b.kind)).map(|e| e.id).collect();
        for e in career.agenda.entries.iter_mut().filter(|e| ids.contains(&e.id)) {
            e.status = Status::Cancelled;
            e.outcome = Some("Moved for an urgent meeting.".into());
        }
    }
    let id = push(career, b.date, slot, b.kind, invitees, b.urgent, false, b.auto && b.kind != Kind::Trip);
    if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
        e.minute = b.minute;
    }
    if b.kind == Kind::Trip {
        let club = b.club.filter(|c| *c != career.club_id && world.club(*c).is_some());
        let Some(club) = club else {
            career.agenda.entries.retain(|e| e.id != id);
            return Err("Choose a club to visit.".into());
        };
        if !b.urgent {
            if let Some(f) = match_today(career, b.date).cloned() {
                let dest = travel::club_spot(world, club);
                let v = venue(world, career, &f);
                let back = travel::journey(&dest, &v).minutes;
                let end_min = b.minute.unwrap_or_else(|| slot.start()) + span(Kind::Trip);
                if end_min + back > f.ko() {
                    career.agenda.entries.retain(|e| e.id != id);
                    return Err(format!(
                        "You have a match at {} and could not get back from {} in time (return takes {}). Mark it urgent if you still intend to go.",
                        clock(f.ko()),
                        dest.town,
                        travel::duration(back)
                    ));
                }
            }
        }
        if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
            e.club = Some(club);
        }
        arrange_travel(world, career);
    }
    Ok(id)
}

/// Books a visit to the training of one of the academy teams. Returns its id.
pub fn book_team_visit(world: &World, career: &mut Career, b: Booking, team: SquadRole) -> Result<u32, String> {
    let label = match team {
        SquadRole::Reserve => "Watch U21 training",
        SquadRole::Youth => "Watch U18 training",
        SquadRole::Senior => return Err("Choose an academy team to watch.".into()),
    };
    let id = book(world, career, Booking { kind: Kind::Academy, now: false, ..b })?;
    if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
        (e.team, e.label) = (Some(team), Some(label.to_string()));
    }
    Ok(id)
}

/// An appointment in town that the other person has agreed to, on the half hour or right now.
pub(crate) fn book_appointment(
    career: &mut Career,
    who: Who,
    meet: super::city::plans::Meet,
    club: Option<Id>,
    date: Date,
    minute: Option<u16>,
    label: String,
) -> Result<u32, String> {
    refresh(career);
    let start = match minute {
        Some(m) => {
            check_time(career, date, m, Kind::Appointment, false)?;
            m
        }
        None => now(career).minute,
    };
    let id = push(career, date, Slot::at(start), Kind::Appointment, vec![who], false, false, false);
    if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
        (e.minute, e.club, e.label, e.meet) = (Some(start), club, Some(label), Some(meet));
    }
    Ok(id)
}

/// True if a planned entry runs into a booking at this time.
fn clash_with_one(e: &Entry, date: Date, slot: Slot, minute: Option<u16>, kind: Kind) -> bool {
    if e.date != date || e.status != Status::Planned {
        return false;
    }
    match (minute, e.minute) {
        (None, None) => e.slot == slot,
        _ => {
            let a = minute.unwrap_or_else(|| slot.start());
            let a_end = if kind == Kind::DayOff { DAY_END } else { a + span(kind) };
            let (s, s_end) = if e.kind == Kind::DayOff { (DAY_START, DAY_END) } else { (e.start(), e.end()) };
            a < s_end && s < a_end
        }
    }
}

/// A meeting called right now, where the player is. Only the people here
/// can take part; anyone elsewhere needs a meeting at a later time.
fn call_now(world: &World, career: &mut Career, b: Booking) -> Result<u32, String> {
    if !b.kind.meeting() {
        return Err("Only meetings can be called now.".into());
    }
    let n = now(career);
    if n.day_over {
        return Err("The day is over.".into());
    }
    let here = present(world, career);
    let allowed: Vec<Who> = candidates(world, career, b.kind).into_iter().map(|c| c.who).filter(|w| here.contains(w)).collect();
    let picked: Vec<Who> = match b.invitees {
        Some(v) => v.into_iter().filter(|w| allowed.contains(w)).collect(),
        None => allowed,
    };
    if picked.len() < 2 && !(b.kind == Kind::BoardMeeting && !picked.is_empty()) {
        return Err(if picked.is_empty() {
            "Nobody for this meeting is here. Pick a later time so people can come, or go to where they are.".into()
        } else {
            "A meeting needs at least two people. For one person, just talk to them.".into()
        });
    }
    if let Some(c) = clash_with(career, n.date, n.slot, Some(n.minute), b.kind) {
        if c.kind.meeting() {
            return Err(format!("{} is due now.", c.kind.title()));
        }
    }
    let id = push(career, n.date, n.slot, b.kind, picked, true, false, false);
    if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
        e.minute = Some(n.minute);
        e.at = Some(n.place);
        e.announced = true;
        e.reached = true;
    }
    Ok(id)
}

/// Who could join a meeting called now, where the player is.
pub fn candidates_here(world: &World, career: &Career, kind: Kind) -> Vec<Candidate> {
    let here = present(world, career);
    candidates(world, career, kind).into_iter().filter(|c| here.contains(&c.who)).map(|c| Candidate { default: true, ..c }).collect()
}

#[allow(clippy::too_many_arguments)]
fn push(career: &mut Career, date: Date, slot: Slot, kind: Kind, invitees: Vec<Who>, urgent: bool, routine: bool, auto: bool) -> u32 {
    career.agenda.next_id += 1;
    let id = career.agenda.next_id;
    career.agenda.entries.push(Entry {
        id,
        date,
        slot,
        kind,
        invitees,
        urgent,
        routine,
        auto,
        status: Status::Planned,
        outcome: None,
        alerted: false,
        club: None,
        fixture: None,
        reached: false,
        minute: None,
        at: None,
        announced: false,
        conv: None,
        warned: false,
        report: None,
        routine_key: None,
        label: None,
        meet: None,
        team: None,
    });
    let n = career.agenda.entries.len();
    if n > KEEP_ENTRIES {
        let today = career.date;
        let mut old = n - KEEP_ENTRIES;
        career.agenda.entries.retain(|e| {
            if old > 0 && e.date < today {
                old -= 1;
                false
            } else {
                true
            }
        });
    }
    id
}

pub fn cancel(world: &World, career: &mut Career, id: u32) -> Result<String, String> {
    let today = career.date;
    let e = career.agenda.entries.iter_mut().find(|e| e.id == id && e.status == Status::Planned).ok_or("Nothing planned with that id.")?;
    e.status = Status::Cancelled;
    let (kind, date, invitees) = (e.kind, e.date, e.invitees.clone());
    // Calling off a meeting at the last minute annoys the people invited.
    if kind.meeting() && today.days_until(date) <= 1 {
        for w in invitees {
            relations::adjust(career, w, Who::User, -1, -1, 0);
        }
        let _ = world;
        return Ok(format!("{} called off. Late notice does not go down well.", kind.title()));
    }
    if kind == Kind::Appointment {
        arrange_travel(world, career);
        return Ok(super::city::plans::called_off(world, career, &invitees, date));
    }
    Ok(format!("{} called off.", kind.title()))
}

pub fn set_auto(career: &mut Career, id: u32, auto: bool) -> Result<(), String> {
    let e = career.agenda.entries.iter_mut().find(|e| e.id == id && e.status == Status::Planned).ok_or("Nothing planned with that id.")?;
    if !e.kind.meeting() {
        return Err("Only meetings can be handed to someone else.".into());
    }
    e.auto = auto;
    Ok(())
}

// ------------------------------------------------------------ routines

fn make_routine(key: &str, kind: Kind, cadence: Cadence, slot: Slot, on: bool, auto: bool, topic: Option<Topic>) -> Routine {
    Routine { key: key.into(), kind, cadence, slot, on, auto, topic, attendance: Attendance::Always, auto_trim: false, window_boost: false }
}

/// Complete default routine schedule for the Manager seat (press, staff, squad, board, training).
fn manager_default_routines() -> Vec<Routine> {
    let mut press_pre = make_routine("press_pre_match", Kind::PressConference, Cadence::PreMatch, Slot::Afternoon, true, false, Some(Topic::FacePress));
    press_pre.attendance = Attendance::Always;

    let mut press_tunnel = make_routine("press_tunnel", Kind::MediaSpot, Cadence::MatchDay, Slot::Afternoon, true, true, Some(Topic::TunnelWord));
    press_tunnel.attendance = Attendance::BigGames;

    let mut press_milestones = make_routine("press_milestones", Kind::PressConference, Cadence::Milestones, Slot::Morning, true, false, Some(Topic::FacePress));
    press_milestones.attendance = Attendance::Always;

    let mut staff_weekly = make_routine("staff_weekly", Kind::ClubMeeting, Cadence::Weekly { weekday: 1 }, Slot::Morning, true, true, Some(Topic::TrainingReview));
    staff_weekly.auto_trim = true;

    let staff_pre = make_routine("staff_pre_match", Kind::ClubMeeting, Cadence::PreMatch, Slot::Morning, true, true, Some(Topic::MatchPrepBrief));
    let staff_post = make_routine("staff_post_match", Kind::ClubMeeting, Cadence::PostMatch, Slot::Morning, true, true, Some(Topic::MatchDebrief));

    let mut staff_recruit = make_routine("staff_recruitment", Kind::ClubMeeting, Cadence::TwiceMonthly, Slot::Afternoon, true, true, Some(Topic::Recruitment));
    staff_recruit.auto_trim = true;
    staff_recruit.window_boost = true;

    let mut staff_academy = make_routine("staff_academy", Kind::ClubMeeting, Cadence::Monthly, Slot::Afternoon, true, true, Some(Topic::YouthPathway));
    staff_academy.auto_trim = true;

    let mut squad_weekly = make_routine("squad_weekly", Kind::TeamMeeting, Cadence::WeeklyIfQuiet { weekday: 0 }, Slot::Morning, true, true, None);
    squad_weekly.auto_trim = true;

    let squad_game_plan = make_routine("squad_game_plan", Kind::TeamMeeting, Cadence::MatchPrep, Slot::Afternoon, true, true, Some(Topic::GamePlan));

    let mut squad_post_review = make_routine("squad_post_review", Kind::TeamMeeting, Cadence::PostMatchReview, Slot::Afternoon, true, true, Some(Topic::MatchReview));
    squad_post_review.auto_trim = true;

    let mut squad_leadership = make_routine("squad_leadership", Kind::TeamMeeting, Cadence::Fortnightly { weekday: 3 }, Slot::Morning, false, true, Some(Topic::LeadershipCheck));
    squad_leadership.auto_trim = true;

    let board_monthly = make_routine("board_monthly", Kind::BoardMeeting, Cadence::Monthly, Slot::Afternoon, true, true, Some(Topic::Progress));

    let training_daily = make_routine("training_daily", Kind::Training, Cadence::Weekly { weekday: 2 }, Slot::Morning, true, true, None);

    vec![
        press_pre,
        press_tunnel,
        press_milestones,
        staff_weekly,
        staff_pre,
        staff_post,
        staff_recruit,
        staff_academy,
        squad_weekly,
        squad_game_plan,
        squad_post_review,
        squad_leadership,
        board_monthly,
        training_daily,
    ]
}

fn default_routines(seat: super::Seat) -> Vec<Routine> {
    if seat.manager {
        return manager_default_routines();
    }
    let v = vec![
        make_routine("team_meeting", Kind::TeamMeeting, Cadence::Weekly { weekday: 0 }, Slot::Morning, false, true, None),
        make_routine("club_meeting", Kind::ClubMeeting, Cadence::Monthly, Slot::Morning, seat.director, true, None),
        make_routine("board_meeting", Kind::BoardMeeting, Cadence::Monthly, Slot::Afternoon, seat.owner || seat.director, true, None),
        make_routine("press_conference", Kind::PressConference, Cadence::PreMatch, Slot::Afternoon, false, true, None),
        make_routine("training", Kind::Training, Cadence::Weekly { weekday: 2 }, Slot::Morning, false, true, None),
        make_routine("academy", Kind::Academy, Cadence::Monthly, Slot::Afternoon, false, true, None),
    ];
    v
}

/// Legacy routine kinds list (used for non-manager seats and tests).
pub const ROUTINE_KINDS: [Kind; 6] = [Kind::TeamMeeting, Kind::ClubMeeting, Kind::BoardMeeting, Kind::PressConference, Kind::Training, Kind::Academy];

/// Ensures the career's routines list has every routine for the current seat,
/// migrating older saves without overwriting user edits.
fn sync_routines(seat: super::Seat, existing: Vec<Routine>) -> Vec<Routine> {
    let defaults = default_routines(seat);
    if existing.is_empty() {
        return defaults;
    }
    let mut out = Vec::with_capacity(defaults.len());
    for def in defaults {
        let found = existing
            .iter()
            .find(|r| !r.key.is_empty() && r.key == def.key)
            .or_else(|| {
                // Migrate legacy saves where routines had no key.
                let legacy_match = matches!(
                    def.key.as_str(),
                    "press_pre_match" | "staff_weekly" | "squad_weekly" | "board_monthly" | "training_daily" | "staff_academy"
                ) || !seat.manager;
                if def.key == "staff_academy" {
                    existing.iter().find(|r| r.key.is_empty() && r.kind == Kind::Academy)
                } else if legacy_match {
                    existing.iter().find(|r| r.key.is_empty() && r.kind == def.kind)
                } else {
                    None
                }
            });
        match found {
            Some(r) => {
                let mut migrated = r.clone();
                if migrated.key.is_empty() {
                    migrated.key = def.key;
                    migrated.auto_trim = def.auto_trim;
                    migrated.window_boost = def.window_boost;
                }
                if migrated.key == "staff_academy" && migrated.kind == Kind::Academy {
                    migrated.kind = Kind::ClubMeeting;
                }
                out.push(migrated);
            }
            None => out.push(def),
        }
    }
    out
}

/// True when the club has 2 or more matches within a 7-day window around `date`.
pub fn is_congested_week(career: &Career, date: Date) -> bool {
    let from = date.add_days(-3);
    let to = date.add_days(3);
    let count = career
        .season
        .fixtures
        .iter()
        .filter(|f| (f.home == career.club_id || f.away == career.club_id) && f.date >= from && f.date <= to)
        .count();
    count >= 2
}

/// True when a fixture is a big occasion (derby, knockout cup, playoff, or top-flight TV kick-off).
fn is_big_fixture(world: &World, career: &Career, f: &super::Fixture) -> bool {
    let user = career.club_id;
    let opp = if f.home == user { f.away } else { f.home };
    let is_rival = world.club(user).is_some_and(|c| c.rival_ids.contains(&opp));
    let top_flight = world.club(user).is_some_and(|c| c.tier == 1);
    f.knockout
        || is_rival
        || matches!(f.kind, FixtureKind::Cup | FixtureKind::Playoff)
        || (top_flight && f.kickoff > 0 && f.kickoff != 15 * 60)
}

/// True if the club has a scheduled or completed match within `days` after `date`.
fn match_within_days(career: &Career, date: Date, max_days: i64) -> bool {
    let to = date.add_days(max_days);
    career
        .season
        .fixtures
        .iter()
        .any(|f| (f.home == career.club_id || f.away == career.club_id) && f.date > date && f.date <= to)
}

/// True if an away match requires overnight travel (used to move European/long away pressers to the away ground).
fn needs_overnight_travel(world: &World, career: &Career, f: &super::Fixture) -> bool {
    let base = home(world, career);
    let v = venue(world, career, f);
    if v.town == base.town {
        return false;
    }
    let j = travel::journey(&base, &v);
    j.minutes > OVERNIGHT || f.ko().saturating_sub(j.minutes) < DAY_START + 60
}

fn routine_dates_for(world: &World, career: &Career, r: &Routine, from: Date, to: Date) -> Vec<(Date, Option<String>, Option<u32>, Option<Place>)> {
    let mut out: Vec<(Date, Option<String>, Option<u32>, Option<Place>)> = Vec::new();
    let user = career.club_id;

    // Transfer-window boost: recruitment steps up to weekly while a window is open.
    if r.window_boost && matches!(r.cadence, Cadence::Monthly | Cadence::TwiceMonthly | Cadence::Fortnightly { .. }) {
        let mut d = from.next_weekday(2); // Wednesday recruitment check-in during open windows
        while d <= to {
            if super::market::window_closes(d).is_some() {
                out.push((d, Some("Recruitment meeting (window active)".into()), None, None));
            }
            d = d.add_days(7);
        }
    }

    match r.cadence {
        Cadence::Weekly { weekday } => {
            let mut d = from.next_weekday(weekday.min(6));
            while d <= to {
                out.push((d, None, None, None));
                d = d.add_days(7);
            }
        }
        Cadence::WeeklyIfQuiet { weekday } => {
            let mut d = from.next_weekday(weekday.min(6));
            while d <= to {
                // Only book if no other meeting of the same kind is booked or done in the preceding 6 days.
                let quiet_from = d.add_days(-6);
                let had_recent = career.agenda.entries.iter().any(|e| {
                    e.kind == r.kind
                        && e.date >= quiet_from
                        && e.date <= d
                        && matches!(e.status, Status::Planned | Status::Done)
                        && e.routine_key.as_deref() != Some(r.key.as_str())
                });
                if !had_recent {
                    out.push((d, None, None, None));
                }
                d = d.add_days(7);
            }
        }
        Cadence::Fortnightly { weekday } => {
            let anchor = Date::new(2000, 1, 3);
            let mut d = from.next_weekday(weekday.min(6));
            if (anchor.days_until(d) / 7) % 2 != 0 {
                d = d.add_days(7);
            }
            while d <= to {
                if !out.iter().any(|(x, _, _, _)| *x == d) {
                    out.push((d, None, None, None));
                }
                d = d.add_days(14);
            }
        }
        Cadence::Monthly => {
            let mut d = Date::new(from.year, from.month, 1);
            while d <= to {
                let mut day = d;
                while day.weekday() >= 5 || plays(career, day) {
                    day = day.add_days(1);
                }
                if day >= from && day <= to && !out.iter().any(|(x, _, _, _)| *x == day) {
                    out.push((day, None, None, None));
                }
                d = if d.month == 12 { Date::new(d.year + 1, 1, 1) } else { Date::new(d.year, d.month + 1, 1) };
            }
        }
        Cadence::TwiceMonthly => {
            let mut d = Date::new(from.year, from.month, 1);
            while d <= to {
                for start_day in [1u8, 15u8] {
                    let mut day = Date::new(d.year, d.month, start_day);
                    while day.weekday() >= 5 || plays(career, day) {
                        day = day.add_days(1);
                    }
                    if day >= from && day <= to && !out.iter().any(|(x, _, _, _)| *x == day) {
                        out.push((day, None, None, None));
                    }
                }
                d = if d.month == 12 { Date::new(d.year + 1, 1, 1) } else { Date::new(d.year, d.month + 1, 1) };
            }
        }
        Cadence::PreMatch => {
            for f in career.season.fixtures.iter().filter(|f| (f.home == user || f.away == user) && f.result.is_none()) {
                // Pre-season / non-competitive friendlies do not require a pre-match press conference.
                if r.kind == Kind::PressConference && f.kind == super::FixtureKind::Friendly {
                    continue;
                }
                let d = f.date.add_days(-1);
                if d >= from && d <= to {
                    // For continental / overnight away games, pre-match press happens at the away ground.
                    let away_press_place = if r.kind == Kind::PressConference && needs_overnight_travel(world, career, f) {
                        Some(Place::Stadium)
                    } else {
                        None
                    };
                    let lbl = if r.kind == Kind::PressConference && away_press_place.is_some() {
                        Some("Away pre-match press conference".into())
                    } else {
                        None
                    };
                    out.push((d, lbl, Some(f.id), away_press_place));
                }
            }
        }
        Cadence::MatchPrep => {
            for f in career.season.fixtures.iter().filter(|f| (f.home == user || f.away == user) && f.result.is_none()) {
                // Prefer -2MD so -1MD stays clear for press & travel; fall back to -1MD if -2MD is a matchday.
                let two_before = f.date.add_days(-2);
                let d = if plays(career, two_before) { f.date.add_days(-1) } else { two_before };
                if d >= from && d <= to && !out.iter().any(|(x, _, _, _)| *x == d) {
                    out.push((d, Some("Opponent scouting & game plan".into()), Some(f.id), None));
                }
            }
        }
        Cadence::PostMatch => {
            for f in career.season.fixtures.iter().filter(|f| f.home == user || f.away == user) {
                let d = f.date.add_days(1);
                if d >= from && d <= to && !plays(career, d) && !out.iter().any(|(x, _, _, _)| *x == d) {
                    out.push((d, None, Some(f.id), None));
                }
            }
        }
        Cadence::PostMatchReview => {
            for f in career.season.fixtures.iter().filter(|f| f.home == user || f.away == user) {
                let d = f.date.add_days(1);
                // In congested weeks (another match within 2 days), review merges into next-opponent prep.
                if d >= from && d <= to && !plays(career, d) && !match_within_days(career, d, 2) && !out.iter().any(|(x, _, _, _)| *x == d) {
                    out.push((d, Some("Post-match video review".into()), Some(f.id), None));
                }
            }
        }
        Cadence::MatchDay => {
            if r.attendance == Attendance::Delegate {
                return out;
            }
            for f in career.season.fixtures.iter().filter(|f| (f.home == user || f.away == user) && f.result.is_none()) {
                if f.date >= from && f.date <= to {
                    if r.attendance == Attendance::BigGames && !is_big_fixture(world, career, f) {
                        continue;
                    }
                    let opp = world.club(if f.home == user { f.away } else { f.home }).map(|c| c.short_name.clone()).unwrap_or_else(|| "opponent".into());
                    out.push((f.date, Some(format!("Tunnel interview — vs {opp}")), Some(f.id), Some(Place::Stadium)));
                }
            }
        }
        Cadence::Milestones => {
            // 1) Start of season press conference: right before the first league match.
            if let Some(first_league) = career
                .season
                .fixtures
                .iter()
                .filter(|f| f.kind == FixtureKind::League && (f.home == user || f.away == user))
                .min_by_key(|f| f.date)
            {
                let d = first_league.date.add_days(-2);
                if d >= from && d <= to {
                    out.push((d, Some("Start-of-season press conference".into()), None, None));
                }
            }
            // 2) End of season review: day after the final league match.
            if let Some(last_league) = career
                .season
                .fixtures
                .iter()
                .filter(|f| f.kind == FixtureKind::League && (f.home == user || f.away == user))
                .max_by_key(|f| f.date)
            {
                let d = last_league.date.add_days(1);
                if d >= from && d <= to {
                    out.push((d, Some("End-of-season press conference".into()), None, None));
                }
            }
            // 3) Transfer deadline day media briefing.
            if let Some(close) = super::market::window_closes(from) {
                if close >= from && close <= to {
                    out.push((close, Some("Transfer deadline day press conference".into()), None, None));
                }
            }
            // 4) Cup final / crisis media day if a knockout final is coming up.
            for f in career
                .season
                .fixtures
                .iter()
                .filter(|f| (f.home == user || f.away == user) && f.result.is_none() && f.knockout && f.round_name.to_lowercase().contains("final"))
            {
                let d = f.date.add_days(-2);
                if d >= from && d <= to {
                    out.push((d, Some(format!("{} media day", f.round_name)), Some(f.id), None));
                }
            }
        }
    }
    out
}

fn overlaps_active_pitch(hours: &[super::training::Session], start: u16, end: u16) -> bool {
    hours.iter().enumerate().any(|(idx, s)| {
        idx < super::training::HOUR_STARTS.len() && s.is_active_player() && {
            let h_start = super::training::HOUR_STARTS[idx];
            let h_end = h_start + 60;
            start < h_end && end > h_start
        }
    })
}

/// Finds a vacant time on `date` that does not overlap an active first-team
/// pitch session or any other planned diary entry, preferring the routine's
/// default slot before falling back to other parts of the day.
fn pick_vacant_meeting_slot(
    world: &World,
    career: &Career,
    date: Date,
    preferred: Slot,
    kind: Kind,
    ignore_id: Option<u32>,
) -> Option<(Slot, Option<u16>)> {
    if !matches!(kind, Kind::PressConference | Kind::ClubMeeting | Kind::BoardMeeting) {
        return None;
    }
    let hours = super::training::day_plan(world, career, date).hourly;
    let dur = span(kind).max(30);
    let matchday = plays(career, date);
    let ko = if matchday { Some(ko_on(career, date)) } else { None };
    let candidates: [u16; 10] = match preferred {
        Slot::Morning => [9 * 60, 10 * 60, 11 * 60, 12 * 60, 8 * 60, 13 * 60, 16 * 60, 15 * 60, 14 * 60, 17 * 60],
        Slot::Afternoon => [16 * 60, 15 * 60, 14 * 60, 13 * 60, 17 * 60, 12 * 60, 8 * 60, 9 * 60, 10 * 60, 11 * 60],
        Slot::Evening => [18 * 60, 19 * 60, 20 * 60, 17 * 60, 16 * 60, 13 * 60, 12 * 60, 8 * 60, 15 * 60, 14 * 60],
    };
    for m in candidates {
        if m < DAY_START || m + dur > DAY_END {
            continue;
        }
        if overlaps_active_pitch(&hours, m, m + dur) {
            continue;
        }
        if let Some(k) = ko {
            if m + dur > k.saturating_sub(120) && m < k + 120 {
                continue;
            }
        }
        let slot = Slot::at(m);
        let ok = if let Some(eid) = ignore_id {
            !career
                .agenda
                .entries
                .iter()
                .any(|e| e.id != eid && clash_with_one(e, date, slot, Some(m), kind))
        } else {
            check_inner(career, date, slot, Some(m), kind, false, true).is_ok()
        };
        if ok {
            return Some((slot, Some(m)));
        }
    }
    None
}

/// Shifts future planned routine press/staff/recruitment/board meetings out of
/// active training hours into a vacant hour on the same day when one exists.
pub fn realign_routine_meetings(world: &World, career: &mut Career) {
    if !active(career) || !career.seat.manager {
        return;
    }
    let today = career.date;
    let to_check: Vec<(u32, Date, Slot, Kind, u16, u16)> = career
        .agenda
        .entries
        .iter()
        .filter(|e| {
            e.routine
                && e.date > today
                && e.status == Status::Planned
                && matches!(e.kind, Kind::PressConference | Kind::ClubMeeting | Kind::BoardMeeting)
        })
        .map(|e| (e.id, e.date, e.slot, e.kind, e.start(), e.end()))
        .collect();
    for (id, date, slot, kind, start, end) in to_check {
        let hours = super::training::day_plan(world, career, date).hourly;
        if !overlaps_active_pitch(&hours, start, end) {
            continue;
        }
        if let Some((new_slot, new_min)) = pick_vacant_meeting_slot(world, career, date, slot, kind, Some(id)) {
            if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
                e.slot = new_slot;
                e.minute = new_min;
            }
        }
    }
}

/// Books the routine meetings for the next four weeks.
fn fill_routines(world: &World, career: &mut Career) {
    if !career.agenda.ready {
        career.agenda.routines = default_routines(career.seat);
        career.agenda.ready = true;
    }
    let expected_len = default_routines(career.seat).len();
    if career.agenda.routines.len() != expected_len
        || career.agenda.routines.iter().any(|r| r.key.is_empty() || (r.key == "staff_academy" && r.kind == Kind::Academy))
    {
        career.agenda.routines = sync_routines(career.seat, std::mem::take(&mut career.agenda.routines));
    }
    let today = career.date;
    let to = today.add_days(ROUTINE_DAYS());
    // Self-heal existing saves: drop planned friendly press conferences and fix
    // legacy press_pre_match/press_milestones routines saved with `auto: true`.
    let friendly_fids: Vec<u32> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.kind == super::FixtureKind::Friendly)
        .map(|f| f.id)
        .collect();
    career.agenda.entries.retain(|e| {
        !(e.kind == Kind::PressConference
            && e.status == Status::Planned
            && e.date >= today
            && e.fixture.is_some_and(|fid| friendly_fids.contains(&fid)))
    });
    for r in &mut career.agenda.routines {
        if r.kind == Kind::PressConference && r.attendance != Attendance::Delegate {
            r.auto = false;
        }
    }
    let press_att_by_key: std::collections::BTreeMap<String, Attendance> = career
        .agenda
        .routines
        .iter()
        .filter(|r| r.kind == Kind::PressConference)
        .map(|r| (r.key.clone(), r.attendance))
        .collect();
    let crisis_now = crisis(world, career).is_some();
    for i in 0..career.agenda.entries.len() {
        let e = &career.agenda.entries[i];
        if e.kind == Kind::PressConference && e.routine && e.status == Status::Planned && e.date >= today && e.auto {
            let att = e
                .routine_key
                .as_deref()
                .and_then(|k| press_att_by_key.get(k).copied())
                .unwrap_or(Attendance::Always);
            let should_attend = match att {
                Attendance::Always => true,
                Attendance::BigGames => {
                    crisis_now
                        || e.fixture
                            .and_then(|fid| career.season.fixtures.iter().find(|f| f.id == fid))
                            .is_some_and(|f| is_big_fixture(world, career, f))
                }
                Attendance::Delegate => false,
            };
            if should_attend {
                career.agenda.entries[i].auto = false;
            }
        }
    }
    let routines = career.agenda.routines.clone();
    // Book matchday-relative and milestone routines before weekly fallbacks so WeeklyIfQuiet sees them.
    let mut ordered: Vec<&Routine> = routines.iter().filter(|r| r.on).collect();
    ordered.sort_by_key(|r| matches!(r.cadence, Cadence::WeeklyIfQuiet { .. }) as u8);

    for r in ordered {
        for (date, custom_label, fixture_id, custom_place) in routine_dates_for(world, career, r, today.add_days(1), to) {
            if r.auto_trim && is_congested_week(career, date) {
                continue;
            }
            let exists = career.agenda.entries.iter().any(|e| {
                e.date == date
                    && e.routine
                    && (e.routine_key.as_deref() == Some(r.key.as_str()) || (e.routine_key.is_none() && e.kind == r.kind))
            });
            if exists {
                continue;
            }
            let picked = if career.seat.manager && matches!(r.kind, Kind::PressConference | Kind::ClubMeeting | Kind::BoardMeeting) {
                pick_vacant_meeting_slot(world, career, date, r.slot, r.kind, None)
            } else {
                None
            };
            let (slot, vacant_minute) = if let Some((s, m)) = picked {
                (s, m)
            } else {
                let slots = std::iter::once(r.slot).chain(Slot::ALL.into_iter().filter(|s| *s != r.slot));
                let Some(s) = slots.into_iter().find(|&s| check_inner(career, date, s, None, r.kind, false, true).is_ok()) else { continue };
                (s, None)
            };
            let invitees = if r.kind.meeting() {
                if r.key == "squad_leadership" {
                    // Leadership group: top 3 senior leaders by leadership attribute + assistant.
                    let mut ranked: Vec<(Id, u8)> = world
                        .squad(career.club_id)
                        .filter(|p| p.squad == SquadRole::Senior)
                        .map(|p| (p.id, p.attributes.leadership))
                        .collect();
                    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                    let mut leaders: Vec<Who> = ranked.into_iter().take(3).map(|(id, _)| Who::Player(id)).collect();
                    if let Some(asst) = world.club_staff(career.club_id).find(|s| s.role == StaffRole::AssistantManager) {
                        leaders.push(Who::Staff(asst.id));
                    }
                    leaders
                } else if r.key == "staff_academy" {
                    let youth_staff: Vec<Who> = world
                        .club_staff(career.club_id)
                        .filter(|s| matches!(s.role.base(), StaffRole::YouthCoach | StaffRole::AssistantManager))
                        .map(|s| Who::Staff(s.id))
                        .collect();
                    if youth_staff.is_empty() {
                        candidates(world, career, r.kind).into_iter().filter(|c| c.default).map(|c| c.who).collect()
                    } else {
                        youth_staff
                    }
                } else {
                    candidates(world, career, r.kind).into_iter().filter(|c| c.default).map(|c| c.who).collect()
                }
            } else {
                vec![]
            };
            if r.kind.meeting() && invitees.is_empty() && r.kind != Kind::BoardMeeting {
                continue;
            }
            // Attendance rule controls whether press/media routines auto-delegate.
            let uses_attendance = r.kind == Kind::PressConference || r.key == "press_tunnel";
            let auto_cover = match r.attendance {
                Attendance::Delegate => true,
                Attendance::BigGames => {
                    let big = fixture_id
                        .and_then(|fid| career.season.fixtures.iter().find(|f| f.id == fid))
                        .is_some_and(|f| is_big_fixture(world, career, f));
                    if big || crisis(world, career).is_some() {
                        if uses_attendance { false } else { r.auto }
                    } else {
                        true
                    }
                }
                Attendance::Always => if uses_attendance { false } else { r.auto },
            };
            let id = push(career, date, slot, r.kind, invitees, false, true, auto_cover);
            let tunnel_minute = if r.kind == Kind::MediaSpot && r.cadence == Cadence::MatchDay {
                Some(ko_on(career, date).saturating_sub(75).clamp(DAY_START, DAY_END - 30))
            } else {
                vacant_minute
            };
            if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
                e.routine_key = Some(r.key.clone());
                e.label = custom_label.or_else(|| Some(routine_title(r).to_string()));
                e.fixture = fixture_id;
                if let Some(p) = custom_place {
                    e.at = Some(p);
                } else if r.key == "staff_academy" {
                    e.at = Some(Place::Academy);
                }
                if let Some(min) = tunnel_minute {
                    e.minute = Some(min);
                }
            }
        }
    }
    realign_routine_meetings(world, career);
    arrange_travel(world, career);
}

/// Where an entry happens, when not in the home town.
fn entry_town(world: &World, career: &Career, e: &Entry) -> Option<Spot> {
    if let Some(fid) = e.fixture {
        let f = career.season.fixtures.iter().find(|f| f.id == fid)?;
        let at_fixture_venue = matches!(e.kind, Kind::Travel | Kind::MediaSpot)
            || (e.kind == Kind::PressConference && (e.at == Some(Place::Stadium) || e.date == f.date));
        if at_fixture_venue {
            let v = venue(world, career, f);
            return (v.town != home(world, career).town).then_some(v);
        }
    }
    match e.kind {
        Kind::Trip | Kind::Travel | Kind::Appointment => e.club.map(|c| travel::club_spot(world, c)),
        _ => None,
    }
}

/// Books the night-before journeys: to away games and visits too far to
/// reach on the day. Cancels journeys whose reason has gone.
pub(crate) fn arrange_travel(world: &World, career: &mut Career) {
    let today = career.date;
    let base = home(world, career);
    let mut wanted: Vec<(Date, Option<Id>, Option<u32>, String)> = Vec::new();
    let user = career.club_id;
    for f in career.season.fixtures.iter().filter(|f| f.result.is_none() && (f.home == user || f.away == user)) {
        if f.date <= today || f.date > today.add_days(10) {
            continue;
        }
        let v = venue(world, career, f);
        let j = travel::journey(&base, &v);
        if j.minutes > OVERNIGHT || f.ko().saturating_sub(j.minutes) < DAY_START + 60 {
            wanted.push((f.date.add_days(-1), v.club, Some(f.id), v.town.clone()));
        }
    }
    for e in career.agenda.entries.iter().filter(|e| matches!(e.kind, Kind::Trip | Kind::Appointment) && e.status == Status::Planned && e.date > today) {
        let Some(c) = e.club else { continue };
        let v = travel::club_spot(world, c);
        let j = travel::journey(&base, &v);
        if e.start().saturating_sub(j.minutes) < DAY_START || j.minutes > OVERNIGHT {
            wanted.push((e.date.add_days(-1), Some(c), None, v.town.clone()));
        }
    }
    // Drop arranged journeys nobody needs any more.
    for e in career.agenda.entries.iter_mut().filter(|e| e.kind == Kind::Travel && e.status == Status::Planned) {
        if !wanted.iter().any(|(d, c, f, _)| *d == e.date && *c == e.club && *f == e.fixture) {
            e.status = Status::Cancelled;
            e.outcome = Some("No longer needed.".into());
        }
    }
    for (date, club, fixture, town) in wanted {
        if date < today
            || career
                .agenda
                .entries
                .iter()
                .any(|e| e.kind == Kind::Travel && e.date == date && e.club == club && e.fixture == fixture && e.status != Status::Cancelled)
        {
            continue;
        }
        let taken = |s: Slot| career.agenda.entries.iter().any(|e| e.date == date && e.slot == s && e.status == Status::Planned);
        let slot = if !taken(Slot::Evening) { Slot::Evening } else { Slot::Afternoon };
        let id = push(career, date, slot, Kind::Travel, vec![], false, true, true);
        if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
            e.club = club;
            e.fixture = fixture;
            e.outcome = Some(format!("To {town}, the night before."));
        }
    }
}

/// Replaces one routine and rebooks its future entries.
pub fn set_routine(world: &World, career: &mut Career, index: usize, routine: Routine) -> Result<(), String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    if !career.agenda.ready {
        fill_routines(world, career);
    }
    let old = career.agenda.routines.get(index).cloned().ok_or("No such routine.")?;
    if old.kind != routine.kind {
        return Err("A routine keeps its kind.".into());
    }
    let mut next_r = routine;
    if next_r.key.is_empty() {
        next_r.key = old.key.clone();
    }
    let today = career.date;
    career.agenda.entries.retain(|e| {
        let same = if !old.key.is_empty() {
            e.routine_key.as_deref() == Some(old.key.as_str()) || (e.routine_key.is_none() && e.kind == old.kind)
        } else {
            e.kind == old.kind
        };
        !(e.routine && same && e.date > today && e.status == Status::Planned)
    });
    career.agenda.routines[index] = next_r;
    fill_routines(world, career);
    Ok(())
}

/// Replaces the matching routine (by key when set, else by kind) and rebooks its future entries.
pub fn set_routine_kind(world: &World, career: &mut Career, routine: Routine) -> Result<(), String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    fill_routines(world, career);
    let index = if !routine.key.is_empty() {
        career
            .agenda
            .routines
            .iter()
            .position(|r| r.key == routine.key)
            .or_else(|| career.agenda.routines.iter().position(|r| r.kind == routine.kind))
    } else {
        career.agenda.routines.iter().position(|r| r.kind == routine.kind)
    }
    .ok_or("That cannot run on a routine.")?;
    if let Some(t) = routine.topic {
        if routine.kind.meeting() && !routine.kind.topics(career.seat).contains(&t) {
            return Err("That is not on the agenda for this meeting.".into());
        }
    }
    set_routine(world, career, index, routine)
}

/// A ready-made set of routines.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    /// What suits the job, with the meetings held for the player.
    Recommended,
    /// Everything that suits the job, and the player is expected to go.
    HandsOn,
    /// Only the meetings the job cannot do without, all held for the player.
    Light,
    /// Nothing on a routine.
    Off,
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::Recommended, Preset::HandsOn, Preset::Light, Preset::Off];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Recommended => "Recommended",
            Preset::HandsOn => "Hands-on",
            Preset::Light => "Light touch",
            Preset::Off => "Nothing regular",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Preset::Recommended => {
                "Balanced pro club schedule: matchday prep, auto-trimmed congested weeks, big-game tunnel interviews, and assistant cover if you skip."
            }
            Preset::HandsOn => "Every press event, staff brief, squad meeting and leadership check-in run by you personally. Skip one and it is missed.",
            Preset::Light => "Big-game press only, core matchday prep and monthly board/recruitment check-ins — all auto-covered with reports.",
            Preset::Off => "No regular meetings or media routines. Book what you need yourself from the Schedule.",
        }
    }
}

/// Sets every routine from a preset and rebooks the next four weeks.
pub fn apply_preset(world: &World, career: &mut Career, preset: Preset) -> Result<(), String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    fill_routines(world, career);
    let seat = career.seat;
    let mut v = default_routines(seat);
    for r in v.iter_mut() {
        match preset {
            Preset::Recommended => {}
            Preset::HandsOn => {
                r.on = true;
                r.auto = false;
                r.attendance = Attendance::Always;
            }
            Preset::Light => {
                r.auto = true;
                if seat.manager {
                    match r.key.as_str() {
                        "press_pre_match" => {
                            r.on = true;
                            r.attendance = Attendance::BigGames;
                        }
                        "press_tunnel" => {
                            r.on = false;
                            r.attendance = Attendance::Delegate;
                        }
                        "press_milestones" => {
                            r.on = true;
                            r.attendance = Attendance::Always;
                        }
                        "staff_pre_match" | "squad_game_plan" | "board_monthly" => {
                            r.on = true;
                        }
                        "staff_recruitment" => {
                            r.on = true;
                            r.cadence = Cadence::Monthly;
                        }
                        "squad_weekly" => {
                            r.on = true;
                            r.cadence = Cadence::Fortnightly { weekday: 0 };
                            r.auto_trim = true;
                        }
                        _ => {
                            r.on = false;
                        }
                    }
                } else {
                    r.on = r.on && matches!(r.kind, Kind::BoardMeeting | Kind::PressConference);
                }
            }
            Preset::Off => r.on = false,
        }
    }
    let today = career.date;
    career.agenda.entries.retain(|e| !(e.routine && e.date > today && e.status == Status::Planned && e.kind != Kind::Travel));
    career.agenda.routines = v;
    fill_routines(world, career);
    Ok(())
}

// ------------------------------------------------------------ the day

/// Called by `advance` each morning: true when a meeting the player runs is
/// on today. Each meeting stops the game once.
pub(crate) fn stop_today(world: &World, career: &mut Career) -> bool {
    if !active(career) {
        return false;
    }
    fill_routines(world, career);
    refresh(career);
    let today = career.date;
    let mut titles = Vec::new();
    let mut fresh = Vec::new();
    // Only meetings nobody holds for the player stop the old day-by-day
    // advance; Continue stops before every meeting on its own.
    let mut stop = false;
    for e in career.agenda.entries.iter_mut().filter(|e| e.date == today && e.status == Status::Planned && e.kind.meeting() && !e.alerted) {
        e.alerted = true;
        stop |= !e.auto;
        let line = format!(
            "{} at {}, {}{}",
            e.title(),
            clock(e.start()),
            e.place().title().to_lowercase(),
            if e.auto { " (held for you if you don't go)" } else { "" }
        );
        if !e.warned {
            fresh.push(line.clone());
        }
        titles.push(line);
    }
    if titles.is_empty() {
        return false;
    }
    // The day-before reminder already covered the rest.
    if !fresh.is_empty() {
        career.message(
            "Diary",
            "Meetings today",
            format!("On today:\n{}\nContinue stops before each one so you can go, or let someone hold it for you.", fresh.join("\n")),
        );
    }
    stop
}

/// The evening before: a reminder in the inbox for tomorrow's meetings.
fn warn_tomorrow(world: &World, career: &mut Career) {
    let tomorrow = career.date.add_days(1);
    let due: Vec<Entry> =
        career.agenda.entries.iter().filter(|e| e.date == tomorrow && e.status == Status::Planned && e.kind.meeting() && !e.warned).cloned().collect();
    if due.is_empty() {
        return;
    }
    let mut lines = Vec::new();
    for e in &due {
        let who = if e.invitees.is_empty() {
            String::new()
        } else {
            let names: Vec<String> = e.invitees.iter().take(4).map(|w| talk::name(world, career, *w)).collect();
            let more = e.invitees.len().saturating_sub(4);
            if more > 0 {
                format!(" with {} and {more} more", names.join(", "))
            } else {
                format!(" with {}", names.join(", "))
            }
        };
        let cover = if e.auto {
            format!("If you don't go, {} holds it and sends you a report.", chair(world, career, e.kind).0)
        } else {
            "Nobody holds it for you: if you don't go, it is missed.".to_string()
        };
        lines.push(format!("{} at {}, {}{who}. {cover}", e.title(), clock(e.start()), e.place().title().to_lowercase()));
    }
    for e in career.agenda.entries.iter_mut().filter(|e| due.iter().any(|d| d.id == e.id)) {
        e.warned = true;
    }
    let subject = if due.len() == 1 { format!("Tomorrow: {}", due[0].title().to_lowercase()) } else { format!("Tomorrow: {} meetings", due.len()) };
    career.message_replacing("Diary", "Tomorrow:", &subject, lines.join("\n"));
}

/// End of each day: planned visits happen, delegated meetings are held for
/// the player, and meetings the player skipped are missed.
pub(crate) fn end_of_day(world: &mut World, career: &mut Career) {
    if !active(career) {
        return;
    }
    let today = career.date;
    talk::chat::end_of_day(world, career);
    let due: Vec<u32> = career.agenda.entries.iter().filter(|e| e.date == today && e.status == Status::Planned).map(|e| e.id).collect();
    for id in due {
        let Some(e) = career.agenda.entries.iter().find(|e| e.id == id).cloned() else { continue };
        match e.kind {
            Kind::Training | Kind::Academy => {
                let text = visit(world, career, e.kind);
                finish(career, id, Status::Done, text);
            }
            Kind::Office | Kind::DayOff => finish(career, id, Status::Done, "As planned.".into()),
            Kind::Trip => finish(career, id, Status::Done, "Visited as planned.".into()),
            Kind::ClubEvent => {
                let text = do_club_event(world, career);
                finish(career, id, Status::Done, text);
            }
            Kind::MediaSpot => {
                let text = do_media_spot(world, career, &e);
                finish(career, id, Status::Done, text);
            }
            Kind::Travel => {
                let dest = entry_town(world, career, &e);
                let text = format!("Travelled to {}.", dest.as_ref().map(|d| d.town.as_str()).unwrap_or("the hotel"));
                if let Some(n) = career.agenda.now.as_mut() {
                    n.away = dest;
                    n.place = Place::Hotel;
                }
                finish(career, id, Status::Done, text);
            }
            Kind::Appointment => {
                super::city::plans::stood_up(world, career, &e);
            }
            _ if e.auto => {
                let _ = delegated(world, career, &e);
            }
            _ => {
                let _ = missed(world, career, &e, "You did not turn up.");
            }
        }
    }
    warn_tomorrow(world, career);
    let old = today.add_days(-VISIT_MEMORY());
    career.agenda.visits.retain(|d| *d > old);
    career.agenda.overnight = overnight(world, career);
}

/// Where the player sleeps tonight: away after a late or long trip, or
/// before a game the next day in the same town; otherwise at home.
fn overnight(world: &World, career: &Career) -> Option<Spot> {
    let today = career.date;
    let base = home(world, career);
    let n = now(career);
    // An away game today: the player went with the team.
    let game = match_today(career, today).map(|f| (f.ko(), venue(world, career, f)));
    let here = match (&n.away, game) {
        (Some(a), _) => a.clone(),
        (None, Some((ko, v))) if v.town != base.town => {
            let j = travel::journey(&v, &base);
            return (ko + 120 + j.minutes > DAY_END || j.minutes > OVERNIGHT).then_some(v);
        }
        _ => return None,
    };
    if here.town == base.town {
        return None;
    }
    if career.agenda.trip_home.stay {
        return Some(here);
    }
    let trip_tomorrow = career.agenda.entries.iter().any(|e| {
        e.date == today.add_days(1)
            && matches!(e.kind, Kind::Trip | Kind::Appointment)
            && e.status == Status::Planned
            && e.club.map(|c| travel::club_spot(world, c).town) == Some(here.town.clone())
    });
    if away_match_tomorrow(world, career, &here) || trip_tomorrow {
        return Some(here);
    }
    let j = travel::journey(&here, &base);
    let back = n.minute.max(match_today(career, today).map(|f| f.ko() + 120).unwrap_or(0));
    (back + j.minutes > DAY_END || j.minutes > OVERNIGHT).then_some(here)
}

pub(crate) fn finish(career: &mut Career, id: u32, status: Status, text: String) {
    if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
        e.status = status;
        e.outcome = Some(text);
    }
}

// ------------------------------------------------------------ continue

/// Structured details when someone knocks on the manager's office door.
#[derive(Debug, Clone, Serialize)]
pub struct KnockInfo {
    pub who: crate::talk::Who,
    pub request_id: u32,
    pub name: String,
}

/// What Continue did.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Step {
    /// Moved on to something later today.
    Event {
        text: String,
        /// The diary entry reached, if any.
        entry: Option<u32>,
        /// A meeting for the player to hold now.
        hold: bool,
        /// Optional office-door knock details so the UI can show action buttons.
        #[serde(skip_serializing_if = "Option::is_none")]
        knock: Option<KnockInfo>,
    },
    /// Something is coming up. Continue stops once to say what, where and
    /// when; Continue again goes to it.
    Upcoming(Upcoming),
    /// The player's match is next: go to the pre-match screen.
    Match { fixture_id: u32 },
    /// A meeting is under way: Continue does not move on until the player
    /// goes back in, ends it, hands it over or leaves it.
    InProgress(Ongoing),
    /// Nothing more today: the game moved to the next day (or stopped).
    Day { stop: super::Stop },
}

/// What Continue is about to take the player to.
#[derive(Debug, Clone, Serialize)]
pub struct Upcoming {
    /// The diary entry; None for the trip home.
    pub entry: Option<u32>,
    pub title: String,
    /// When it starts (or, for the trip home, when the player sets off).
    pub starts: String,
    pub place: Place,
    pub town: String,
    /// Minutes to get there from here.
    pub travel: u16,
    pub people: Vec<String>,
    pub meeting: bool,
    /// The automatic trip home from another town.
    pub home: bool,
    /// A meeting someone holds for the player if the player does not go.
    #[serde(default)]
    pub auto: bool,
    /// Who would hold the meeting instead.
    #[serde(default)]
    pub chair: Option<String>,
}

/// A meeting under way (the player arrived, or has its conversation open).
#[derive(Debug, Clone, Serialize)]
pub struct Ongoing {
    pub entry: u32,
    pub title: String,
    pub place: Place,
    pub started: String,
    pub ends: String,
    /// The meeting's conversation, while it is open.
    pub conv: Option<u32>,
    /// It is a press conference.
    pub press: bool,
    pub people: Vec<String>,
    /// Who would take it over.
    pub chair: String,
    /// Held for the player if the player does not.
    pub auto: bool,
}

/// The meeting under way now, if any.
pub fn ongoing(world: &World, career: &Career) -> Option<Ongoing> {
    if !active(career) {
        return None;
    }
    let today = career.date;
    let open = |c: u32| career.talk.conversations.iter().any(|x| x.id == c && x.open);
    let e =
        career.agenda.entries.iter().find(|e| e.date == today && e.status == Status::Planned && e.kind.meeting() && (e.reached || e.conv.is_some_and(open)))?;
    Some(Ongoing {
        entry: e.id,
        title: e.title(),
        place: e.place(),
        started: clock(e.start()),
        ends: clock(e.end().min(24 * 60 - 1)),
        conv: e.conv.filter(|c| open(*c)),
        press: e.kind == Kind::PressConference,
        people: e.invitees.iter().take(12).map(|w| talk::name(world, career, *w)).collect(),
        chair: chair(world, career, e.kind).0,
        auto: e.auto,
    })
}

/// Something still to come today.
enum Next {
    Entry(Entry),
    Match(u32),
}

fn next_today(world: &World, career: &Career) -> Option<(u16, Next)> {
    let today = career.date;
    let mut items: Vec<(u16, Next)> = career
        .agenda
        .entries
        .iter()
        .filter(|e| e.date == today && e.status == Status::Planned && e.conv.is_none() && !(e.kind.meeting() && e.reached))
        .map(|e| (e.start(), Next::Entry(e.clone())))
        .collect();
    if let Some(f) = match_today(career, today).filter(|f| f.result.is_none() && career.agenda.at_match != Some(f.id)) {
        let _ = world;
        items.push((f.ko().saturating_sub(60), Next::Match(f.id)));
    }
    items.into_iter().min_by_key(|(t, _)| *t)
}

/// True if something keeps the player in this town: a match here today
/// or tomorrow, or anything booked here in the next 24 hours.
fn kept_in_town(world: &World, career: &Career, here: &Spot) -> bool {
    let today = career.date;
    let m = now(career).minute;
    if match_today(career, today).is_some_and(|f| f.result.is_none() && venue(world, career, f).town == here.town) || away_match_tomorrow(world, career, here) {
        return true;
    }
    career.agenda.entries.iter().any(|e| {
        let soon = (e.date == today && e.start() >= m) || (e.date == today.add_days(1) && e.start() < m);
        soon && e.status == Status::Planned && entry_town(world, career, e).is_some_and(|t| t.town == here.town)
    })
}

/// The automatic trip home today, if one is due: (departure, journey minutes).
fn home_trip(world: &World, career: &Career) -> Option<(u16, u16)> {
    let n = now(career);
    let here = n.away.clone()?;
    if career.agenda.trip_home.stay || kept_in_town(world, career, &here) || next_today(world, career).is_some() {
        return None;
    }
    let busy = career.agenda.last_busy.unwrap_or(n.minute);
    let leave = (busy + HOME_AFTER() + career.agenda.trip_home.delay).max(n.minute).min(24 * 60 - 1);
    let j = travel::journey(&here, &home(world, career));
    Some((leave, j.minutes))
}

/// The trip home from another town: "now" (leave straight away), "later"
/// (an hour later) or "stay" (stay the night).
pub fn trip_home_choice(world: &World, career: &mut Career, choice: &str) -> Result<String, String> {
    refresh(career);
    let Some((leave, minutes)) = home_trip(world, career) else { return Err("No trip home is due.".into()) };
    match choice {
        "later" => {
            career.agenda.trip_home.delay += 60;
            Ok(format!("You will head home at {} instead.", clock((leave + 60).min(24 * 60 - 1))))
        }
        "stay" => {
            career.agenda.trip_home.stay = true;
            Ok(format!("You stay the night in {}.", town(world, career).town))
        }
        "now" => {
            let n = now(career);
            let from = town(world, career).town;
            let left = move_to(world, career, None, Place::Home, n.minute + minutes);
            let warn = schedule_warning(world, career);
            Ok(format!(
                "{}You leave {from} and travel home ({}), back at {}.{warn}",
                left_behind(&left),
                travel::duration(minutes),
                clock((n.minute + minutes).min(24 * 60 - 1))
            ))
        }
        _ => Err("Unknown choice.".into()),
    }
}

/// Schedules a post-match press conference in today's diary right after the final whistle
/// so pressing Continue shows a reminder popup just like pre-match press conferences.
/// Honours the manager's Press Attendance routine policy (Always / BigGames / Delegate).
pub(crate) fn ensure_post_match_press(world: &World, career: &mut Career, fixture_id: u32, start_min: u16) {
    if !active(career) || !career.seat.manager || super::duties::delegated(career, super::duties::Duty::PressConferences) {
        return;
    }
    // Pre-season / non-competitive friendlies do not require a post-match press conference.
    if career
        .season
        .fixtures
        .iter()
        .find(|f| f.id == fixture_id)
        .is_some_and(|f| f.kind == super::FixtureKind::Friendly)
    {
        career.talk.press_due = None;
        return;
    }
    let press_policy = career
        .agenda
        .routines
        .iter()
        .find(|r| r.key == "press_pre_match" || r.kind == Kind::PressConference)
        .map(|r| (r.on, r.attendance))
        .unwrap_or((true, Attendance::Always));
    if !press_policy.0 || press_policy.1 == Attendance::Delegate {
        career.talk.press_due = None;
        return;
    }
    if press_policy.1 == Attendance::BigGames {
        let is_big = career.season.fixtures.iter().find(|f| f.id == fixture_id).is_some_and(|f| {
            let gd = f
                .result
                .as_ref()
                .map(|r| if f.home == career.club_id { i32::from(r.home_goals) - i32::from(r.away_goals) } else { i32::from(r.away_goals) - i32::from(r.home_goals) })
                .unwrap_or(0);
            is_big_fixture(world, career, f) || gd <= -3 || crisis(world, career).is_some()
        });
        if !is_big {
            career.talk.press_due = None;
            return;
        }
    }
    if career.agenda.entries.iter().any(|e| e.kind == Kind::PressConference && e.fixture == Some(fixture_id)) {
        return;
    }
    career.agenda.next_id += 1;
    let id = career.agenda.next_id;
    career.agenda.entries.push(Entry {
        id,
        date: career.date,
        slot: Slot::Evening,
        kind: Kind::PressConference,
        invitees: Vec::new(),
        urgent: false,
        routine: false,
        auto: true,
        status: Status::Planned,
        outcome: None,
        alerted: false,
        club: None,
        fixture: Some(fixture_id),
        reached: false,
        minute: Some(start_min.clamp(DAY_START, DAY_END - 30)),
        at: None,
        announced: false,
        conv: None,
        warned: false,
        report: None,
        routine_key: None,
        label: Some("Post-match press conference".into()),
        meet: None,
        team: None,
    });
}

/// Schedules a one-off milestone press conference (e.g. marquee signing unveiling or appointment).
pub(crate) fn schedule_milestone_press(career: &mut Career, title: String, days_ahead: i64) {
    if !active(career) || !career.seat.manager {
        return;
    }
    let enabled = career
        .agenda
        .routines
        .iter()
        .find(|r| r.key == "press_milestones")
        .map(|r| r.on && r.attendance != Attendance::Delegate)
        .unwrap_or(true);
    if !enabled {
        return;
    }
    let date = career.date.add_days(days_ahead.max(1));
    if career.agenda.entries.iter().any(|e| e.date == date && e.kind == Kind::PressConference && e.label.as_deref() == Some(title.as_str())) {
        return;
    }
    let id = push(career, date, Slot::Morning, Kind::PressConference, Vec::new(), false, false, true);
    if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.id == id) {
        e.routine_key = Some("press_milestones".into());
        e.label = Some(title);
    }
}

/// Marks any open post-match press conference agenda entry as done (when handled via Inbox or expired).
pub(crate) fn clear_post_match_press(career: &mut Career, fixture_id: u32) {
    for e in career.agenda.entries.iter_mut() {
        if e.kind == Kind::PressConference && e.fixture == Some(fixture_id) && e.status == Status::Planned {
            e.status = Status::Done;
        }
    }
}

/// The reminder Continue shows before an entry.
fn upcoming_for(world: &World, career: &Career, e: &Entry) -> Upcoming {
    let dest = entry_town(world, career, e);
    let (travel, _) = match e.kind {
        Kind::Travel => {
            let to = dest.clone().unwrap_or_else(|| home(world, career));
            (travel::journey(&town(world, career), &to).minutes, None)
        }
        _ => route(world, career, dest.as_ref(), e.place()),
    };
    let title = match (e.kind, &dest) {
        (Kind::Trip | Kind::Travel, Some(d)) => format!("{} ({})", e.kind.title(), d.town),
        (Kind::PressConference, _) => {
            if let Some(lbl) = &e.label {
                lbl.clone()
            } else if let Some(fid) = e.fixture {
                let opp = career
                    .season
                    .fixtures
                    .iter()
                    .find(|f| f.id == fid)
                    .map(|f| if f.home == career.club_id { f.away } else { f.home })
                    .and_then(|id| world.club(id))
                    .map(|c| c.short_name.clone());
                match opp {
                    Some(name) => format!("Post-match press conference — vs {name}"),
                    None => "Post-match press conference".into(),
                }
            } else {
                let tomorrow = e.date.add_days(1);
                let opp = career
                    .season
                    .fixtures
                    .iter()
                    .find(|f| f.date == tomorrow && (f.home == career.club_id || f.away == career.club_id))
                    .map(|f| if f.home == career.club_id { f.away } else { f.home })
                    .and_then(|id| world.club(id))
                    .map(|c| c.short_name.clone());
                match opp {
                    Some(name) => format!("Pre-match press conference — {name}"),
                    None => "Pre-match press conference".into(),
                }
            }
        }
        _ => e.title(),
    };
    Upcoming {
        entry: Some(e.id),
        title,
        starts: clock(e.start()),
        place: e.place(),
        town: dest.map(|d| d.town).unwrap_or_else(|| home(world, career).town),
        travel,
        people: e.invitees.iter().take(12).map(|w| talk::name(world, career, *w)).collect(),
        meeting: e.kind.meeting(),
        home: false,
        auto: e.auto,
        chair: e.kind.meeting().then(|| chair(world, career, e.kind).0),
    }
}

const EVENING_MINUTE: u16 = 18 * 60;

/// Option A classifier: routine non-meetings and delegated routine meetings
/// run silently in the background when `auto_flow` is enabled.
fn is_auto_flow_entry(e: &Entry) -> bool {
    if e.urgent || !e.routine {
        return false;
    }
    if e.kind.meeting() {
        return e.auto;
    }
    true
}

/// Silently resolves one routine/delegated diary entry during auto-flow and
/// returns a short human-readable summary fragment for the ticker/toast.
fn run_auto_flow_entry(world: &mut World, career: &mut Career, e: &Entry, start: u16) -> Option<String> {
    if e.kind.meeting() && e.auto {
        if now(career).minute < start {
            set_minute(career, start.min(DAY_END));
        }
        let rep = delegated(world, career, e);
        return Some(format!("{} handled {}", rep.chair, e.title().to_lowercase()));
    }
    if e.kind == Kind::Appointment {
        return Some(match go_to_appointment(world, career, e) {
            Ok(_) => super::city::plans::sit_down(world, career, e.id),
            Err(why) => why,
        });
    }
    let dest = entry_town(world, career, e);
    let place = e.place();
    let (minutes, _) = match e.kind {
        Kind::Travel => {
            let to = dest.clone().unwrap_or_else(|| home(world, career));
            let j = travel::journey(&town(world, career), &to);
            (j.minutes, Some(j))
        }
        _ => route(world, career, dest.as_ref(), place),
    };
    let n = now(career);
    let arrive = if e.kind == Kind::Travel { n.minute.max(start) + minutes } else { (n.minute + minutes).max(start) };
    if arrive > DAY_END && e.kind != Kind::Travel {
        finish(career, e.id, Status::Missed, "There was no way to get there in time.".into());
        return None;
    }
    let _ = move_to(world, career, dest.clone(), place, arrive);
    match e.kind {
        Kind::Training | Kind::Academy => match attend(world, career) {
            Ok(_) => Some(format!("{} completed", e.title())),
            Err(t) => {
                finish(career, e.id, Status::Missed, t);
                None
            }
        },
        Kind::Office => {
            spend(career, e.kind.minutes());
            finish(career, e.id, Status::Done, "A day at the desk.".into());
            Some("Office work done".into())
        }
        Kind::DayOff => {
            set_minute(career, DAY_END);
            finish(career, e.id, Status::Done, "A day off.".into());
            Some("Day off taken".into())
        }
        Kind::Trip => {
            let name = e.club.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_default();
            finish(career, e.id, Status::Done, format!("Visited {name}."));
            career.agenda.last_busy = Some(arrive);
            Some(format!("Visited {name}"))
        }
        Kind::ClubEvent => {
            spend(career, e.kind.minutes());
            let outcome = do_club_event(world, career);
            finish(career, e.id, Status::Done, outcome);
            Some(format!("{} completed", e.title()))
        }
        Kind::MediaSpot => {
            let mins = if e.routine_key.as_deref() == Some("press_tunnel") { 10 } else { e.kind.minutes() };
            spend(career, mins);
            let outcome = do_media_spot(world, career, e);
            finish(career, e.id, Status::Done, outcome);
            Some("Media spot completed".into())
        }
        Kind::Travel => {
            let to = dest.as_ref().map(|d| d.town.clone()).unwrap_or_default();
            finish(career, e.id, Status::Done, format!("Travelled to {to}."));
            Some(format!("Travelled to {to}"))
        }
        _ => None,
    }
}

/// Takes the player to an appointment in town, where the other person waits.
pub(crate) fn go_to_appointment(world: &World, career: &mut Career, e: &Entry) -> Result<String, String> {
    if e.reached {
        return Ok(String::new());
    }
    let dest = entry_town(world, career, e);
    let (minutes, _) = route(world, career, dest.as_ref(), Place::Town);
    let arrive = (now(career).minute + minutes).max(e.start());
    if arrive > (e.start() + super::city::plans::PATIENCE).min(DAY_END) {
        return Err(super::city::plans::stood_up(world, career, e));
    }
    let left = left_behind(&move_to(world, career, dest, Place::Town, arrive));
    Ok(format!("{left}{}", super::city::plans::meet(world, career, e)))
}

fn format_auto_prefix(notes: &[String]) -> String {
    if notes.is_empty() {
        String::new()
    } else {
        format!("Auto-handled: {}. ", notes.join(" · "))
    }
}

/// The Continue button: smart auto-flow (Option A) with explicit evening pause (Option B).
pub fn next(world: &mut World, career: &mut Career, pack: &crate::pack::Pack) -> Step {
    next_with_mode(world, career, pack, "smart", true, true)
}

/// Advances today's diary or days with explicit Option A (`auto_flow`) and
/// Option B (`mode`: `"smart" | "evening" | "next_day" | "matchday"`, `pause_evening`).
pub fn next_with_mode(
    world: &mut World,
    career: &mut Career,
    pack: &crate::pack::Pack,
    mode: &str,
    pause_evening: bool,
    auto_flow: bool,
) -> Step {
    if !active(career) || career.sacked {
        return Step::Day { stop: super::advance(world, career, pack) };
    }
    if mode == "matchday" {
        let mut last_stop = super::Stop::Week { date: career.date };
        for _ in 0..14 {
            if !active(career) || career.sacked {
                return Step::Day { stop: super::advance(world, career, pack) };
            }
            fill_routines(world, career);
            refresh(career);
            crate::talk::life::ensure_plans(world, career);
            if let Some((text, who, request_id, name)) = crate::talk::initiative::knock_detail(world, career) {
                return Step::Event { text, entry: None, hold: false, knock: Some(KnockInfo { who, request_id, name }) };
            }
            if let Some(o) = ongoing(world, career) {
                return Step::InProgress(o);
            }
            if match_today(career, career.date).is_some_and(|f| f.result.is_none() && career.agenda.at_match != Some(f.id)) {
                return next_single_day(world, career, pack, "smart", false, true);
            }
            for _ in 0..20 {
                let Some((start, item)) = next_today(world, career) else { break };
                match item {
                    Next::Match(_) => return next_single_day(world, career, pack, "smart", false, true),
                    Next::Entry(e) => {
                        if is_auto_flow_entry(&e) {
                            let _ = run_auto_flow_entry(world, career, &e, start);
                        } else if e.kind.meeting() {
                            let _ = delegated(world, career, &e);
                        } else {
                            let _ = run_auto_flow_entry(world, career, &e, start);
                        }
                    }
                }
            }
            let stop = super::advance_day(world, career, pack);
            last_stop = stop.clone();
            if !matches!(stop, super::Stop::Week { .. }) {
                return Step::Day { stop };
            }
            if match_today(career, career.date).is_some_and(|f| f.result.is_none()) {
                return Step::Day { stop };
            }
        }
        return Step::Day { stop: last_stop };
    }
    let step = next_single_day(world, career, pack, mode, pause_evening, auto_flow);
    check_vip_arrivals(world, career);
    step
}

/// Fast-forwards the diary directly to a target `(target_date, target_minute)`.
/// Auto-flows routine blocks along the way, stops early for unplayed MatchDays or urgent
/// career stops (sacked/season end/knocks), and either delegates intervening meetings or
/// pauses at the first non-delegated meeting based on `delegate_intervening`.
pub fn fast_forward_to(
    world: &mut World,
    career: &mut Career,
    pack: &crate::pack::Pack,
    target_date: Date,
    target_minute: u16,
    delegate_intervening: bool,
) -> Step {
    if !active(career) || career.sacked {
        return Step::Day { stop: super::advance(world, career, pack) };
    }
    let clamped_min = target_minute.clamp(DAY_START, DAY_END);
    if target_date < career.date || (target_date == career.date && clamped_min <= now(career).minute) {
        return Step::Event {
            text: format!("Already at {} {}.", career.date, clock(now(career).minute)),
            entry: None,
            hold: false,
            knock: None,
        };
    }

    let mut delegated_count: usize = 0;
    for _ in 0..60 {
        if !active(career) || career.sacked {
            return Step::Day { stop: super::advance(world, career, pack) };
        }
        fill_routines(world, career);
        refresh(career);
        crate::talk::life::ensure_plans(world, career);

        if let Some((text, who, request_id, name)) = crate::talk::initiative::knock_detail(world, career) {
            return Step::Event { text, entry: None, hold: false, knock: Some(KnockInfo { who, request_id, name }) };
        }
        if let Some(o) = ongoing(world, career) {
            return Step::InProgress(o);
        }

        let is_target_day = career.date == target_date;

        // Never silently skip over an unplayed match before or at the target slot.
        if let Some(f) = match_today(career, career.date)
            .filter(|f| f.result.is_none() && career.agenda.at_match != Some(f.id))
            .cloned()
        {
            let arrival = f.ko().saturating_sub(60);
            if !is_target_day || arrival <= clamped_min {
                return next_single_day(world, career, pack, "smart", false, true);
            }
        }

        for _ in 0..24 {
            let Some((start, item)) = next_today(world, career) else { break };
            if is_target_day && start >= clamped_min {
                break;
            }
            match item {
                Next::Match(_) => return next_single_day(world, career, pack, "smart", false, true),
                Next::Entry(e) => {
                    if is_auto_flow_entry(&e) || !e.kind.meeting() {
                        let _ = run_auto_flow_entry(world, career, &e, start);
                    } else if e.auto || delegate_intervening {
                        let _ = delegated(world, career, &e);
                        delegated_count += 1;
                    } else {
                        return next_single_day(world, career, pack, "smart", false, true);
                    }
                }
            }
        }

        if is_target_day {
            if now(career).minute < clamped_min {
                set_minute(career, clamped_min);
            }
            let suffix = if delegated_count > 0 {
                format!(
                    " ({} intervening {} covered by staff.)",
                    delegated_count,
                    if delegated_count == 1 { "meeting" } else { "meetings" }
                )
            } else {
                String::new()
            };
            return Step::Event {
                text: format!("Fast-forwarded to {} at {}.{}", target_date, clock(now(career).minute), suffix),
                entry: None,
                hold: false,
                knock: None,
            };
        }

        let stop = super::advance_day(world, career, pack);
        if !matches!(stop, super::Stop::Week { .. }) {
            return Step::Day { stop };
        }
    }

    Step::Event {
        text: format!("Advanced to {} at {}.", career.date, clock(now(career).minute)),
        entry: None,
        hold: false,
        knock: None,
    }
}

fn next_single_day(
    world: &mut World,
    career: &mut Career,
    pack: &crate::pack::Pack,
    mode: &str,
    pause_evening: bool,
    auto_flow: bool,
) -> Step {
    fill_routines(world, career);
    refresh(career);
    crate::talk::life::ensure_plans(world, career);
    // Someone at the office door stops the day once.
    if let Some((text, who, request_id, name)) = crate::talk::initiative::knock_detail(world, career) {
        return Step::Event { text, entry: None, hold: false, knock: Some(KnockInfo { who, request_id, name }) };
    }
    // After the match, the clock is at the final whistle.
    if let Some(end) = match_today(career, career.date).filter(|f| f.result.is_some()).map(|f| f.ko() + 115) {
        if now(career).minute < end {
            set_minute(career, end);
        }
        career.agenda.last_busy = Some(career.agenda.last_busy.unwrap_or(0).max(end));
    }
    // A meeting under way holds Continue until the player deals with it.
    if let Some(o) = ongoing(world, career) {
        return Step::InProgress(o);
    }
    let stop_at_evening = mode == "evening" || (mode == "smart" && pause_evening);
    let mut auto_notes: Vec<String> = Vec::new();
    for _ in 0..20 {
        let Some((start, item)) = next_today(world, career) else { break };
        if stop_at_evening && !now(career).day_over && now(career).minute < EVENING_MINUTE && start > EVENING_MINUTE {
            break;
        }
        match item {
            Next::Match(fid) => {
                let f = career.season.fixtures.iter().find(|f| f.id == fid).cloned().expect("today's match");
                let v = venue(world, career, &f);
                let away = (v.town != home(world, career).town).then(|| v.clone());
                let (minutes, journey) = route(world, career, away.as_ref(), Place::Stadium);
                let presence = matchday_presence(world, career, &f);
                match presence {
                    MatchdayPresence::AtGround => {
                        let arrive = (now(career).minute + minutes).max(start);
                        move_to(world, career, away, Place::Stadium, arrive);
                    }
                    MatchdayPresence::Late { .. } => {
                        let arrive = now(career).minute + minutes;
                        move_to(world, career, away, Place::Stadium, arrive);
                    }
                    MatchdayPresence::Absent { .. } => {
                        // Too far away (or too late) to reach the ground: stay where you are
                        // and let the assistant run the match.
                    }
                }
                if super::roles::follows_matches(career) {
                    return Step::Match { fixture_id: fid };
                }
                career.agenda.at_match = Some(fid);
                set_minute(career, f.ko() + 115);
                career.agenda.last_busy = Some(f.ko() + 115);
                let opp = if f.home == career.club_id { f.away } else { f.home };
                let opp = world.club(opp).map(|c| c.name.clone()).unwrap_or_default();
                let how = journey.map(|j| format!(" after {} {}", travel::duration(j.minutes), j.mode.word())).unwrap_or_default();
                let prefix = format_auto_prefix(&auto_notes);
                let text = format!(
                    "{prefix}You arrive at {}{how} and take your seat in the directors' box for the game against {opp}. The result comes in at the end of the day.",
                    v.town
                );
                return Step::Event { text, entry: None, hold: false, knock: None };
            }
            Next::Entry(e) => {
                if (auto_flow || mode == "next_day") && is_auto_flow_entry(&e) {
                    if let Some(summary) = run_auto_flow_entry(world, career, &e, start) {
                        auto_notes.push(summary);
                    }
                    continue;
                }
                if !e.announced {
                    if let Some(x) = career.agenda.entries.iter_mut().find(|x| x.id == e.id) {
                        x.announced = true;
                    }
                    return Step::Upcoming(upcoming_for(world, career, &e));
                }
                if e.kind == Kind::Appointment {
                    let prefix = format_auto_prefix(&auto_notes);
                    let text = if e.reached {
                        super::city::plans::sit_down(world, career, e.id)
                    } else {
                        go_to_appointment(world, career, &e).unwrap_or_else(|why| why)
                    };
                    return Step::Event { text: format!("{prefix}{text}"), entry: Some(e.id), hold: false, knock: None };
                }
                let dest = entry_town(world, career, &e);
                let place = e.place();
                let (minutes, journey) = match e.kind {
                    Kind::Travel => {
                        let to = dest.clone().unwrap_or_else(|| home(world, career));
                        let j = travel::journey(&town(world, career), &to);
                        (j.minutes, Some(j))
                    }
                    _ => route(world, career, dest.as_ref(), place),
                };
                let n = now(career);
                let arrive = if e.kind == Kind::Travel { n.minute.max(start) + minutes } else { (n.minute + minutes).max(start) };
                if arrive > DAY_END && e.kind != Kind::Travel {
                    if e.kind.meeting() && e.auto {
                        let _ = delegated(world, career, &e);
                    } else if e.kind.meeting() {
                        let _ = missed(world, career, &e, "There was no way to get there in time.");
                    } else {
                        finish(career, e.id, Status::Missed, "There was no way to get there in time.".into());
                    }
                    continue;
                }
                let left = left_behind(&move_to(world, career, dest.clone(), place, arrive));
                let how = journey.map(|j| format!(" ({} {})", j.mode.word(), travel::duration(j.minutes))).unwrap_or_default();
                let at = clock(arrive.min(24 * 60 - 1));
                let prefix = format_auto_prefix(&auto_notes);
                let text = match e.kind {
                    k if k.meeting() && e.invitees.is_empty() && k != Kind::PressConference => {
                        let topic = delegate_topic(world, career, &e);
                        return match hold(world, career, e.id, topic) {
                            Ok(h) => Step::Event {
                                text: format!("{prefix}{left}{} at the {}, {at}{how}. {}", e.title(), place.title().to_lowercase(), h.text),
                                entry: Some(e.id),
                                hold: false,
                                knock: None,
                            },
                            Err(t) => {
                                finish(career, e.id, Status::Missed, t.clone());
                                Step::Event { text: format!("{prefix}{t}"), entry: Some(e.id), hold: false, knock: None }
                            }
                        };
                    }
                    k if k.meeting() => {
                        if let Some(x) = career.agenda.entries.iter_mut().find(|x| x.id == e.id) {
                            x.reached = true;
                        }
                        return Step::Event {
                            text: format!("{prefix}{left}{} at the {}, {at}{how}. Everyone is waiting.", e.title(), place.title().to_lowercase()),
                            entry: Some(e.id),
                            hold: true,
                            knock: None,
                        };
                    }
                    Kind::Training | Kind::Academy => match attend(world, career) {
                        Ok(t) => format!("{at}{how}: {t}"),
                        Err(t) => {
                            finish(career, e.id, Status::Missed, t.clone());
                            t
                        }
                    },
                    Kind::Office => {
                        spend(career, e.kind.minutes());
                        finish(career, e.id, Status::Done, "A day at the desk.".into());
                        format!("Desk work at the office from {at}.")
                    }
                    Kind::DayOff => {
                        set_minute(career, DAY_END);
                        finish(career, e.id, Status::Done, "A day off.".into());
                        "You take the day off.".into()
                    }
                    Kind::Trip => {
                        let name = e.club.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_default();
                        finish(career, e.id, Status::Done, format!("Visited {name}."));
                        career.agenda.last_busy = Some(arrive);
                        let who = present(world, career).len();
                        let live_note = e
                            .club
                            .and_then(|c| other_club_match_today(career, c))
                            .map(|_| " A live match is on here today — you can watch from the stands.")
                            .unwrap_or("");
                        format!("You arrive at {name}'s ground at {at}{how}. {who} people here to talk to.{live_note}")
                    }
                    Kind::ClubEvent => {
                        spend(career, e.kind.minutes());
                        let outcome = do_club_event(world, career);
                        finish(career, e.id, Status::Done, outcome.clone());
                        format!("{at}: {outcome}")
                    }
                    Kind::MediaSpot => {
                        let mins = if e.routine_key.as_deref() == Some("press_tunnel") { 10 } else { e.kind.minutes() };
                        spend(career, mins);
                        let outcome = do_media_spot(world, career, &e);
                        finish(career, e.id, Status::Done, outcome.clone());
                        format!("{at}: {outcome}")
                    }
                    Kind::Travel => {
                        let to = dest.as_ref().map(|d| d.town.clone()).unwrap_or_default();
                        finish(career, e.id, Status::Done, format!("Travelled to {to}."));
                        let with = if e.fixture.is_some() { " with the squad" } else { "" };
                        format!("You travel to {to}{with}{how} and check into the hotel at {at}.")
                    }
                    _ => String::new(),
                };
                return Step::Event { text: format!("{prefix}{left}{text}"), entry: Some(e.id), hold: false, knock: None };
            }
        }
    }
    // Option B: pause cleanly at 18:00 Evening instead of blindly skipping to tomorrow.
    if stop_at_evening && !now(career).day_over && now(career).minute < EVENING_MINUTE {
        set_minute(career, EVENING_MINUTE);
        let prefix = format_auto_prefix(&auto_notes);
        return Step::Event {
            text: format!("{prefix}Evening (18:00). Free time until you move to tomorrow."),
            entry: None,
            hold: false,
            knock: None,
        };
    }
    if mode == "evening" {
        let prefix = format_auto_prefix(&auto_notes);
        return Step::Event {
            text: format!("{prefix}It is already {}. Choose Next Day when you are ready for tomorrow.", clock(now(career).minute)),
            entry: None,
            hold: false,
            knock: None,
        };
    }
    // Nothing left today. In another town, head home an hour after the
    // last thing, unless something keeps the player there.
    if let Some((leave, minutes)) = home_trip(world, career) {
        let here = town(world, career).town;
        if !career.agenda.trip_home.announced {
            career.agenda.trip_home.announced = true;
            return Step::Upcoming(Upcoming {
                entry: None,
                title: "Travel home".into(),
                starts: clock(leave),
                place: Place::Home,
                town: home(world, career).town,
                travel: minutes,
                people: vec![],
                meeting: false,
                home: true,
                auto: false,
                chair: None,
            });
        }
        set_minute(career, leave);
        let arrive = leave + minutes;
        let left = left_behind(&move_to(world, career, None, Place::Home, arrive));
        let prefix = format_auto_prefix(&auto_notes);
        return Step::Event {
            text: format!(
                "{prefix}{left}You leave {here} at {} and travel home ({}), back at {}.",
                clock(leave),
                travel::duration(minutes),
                clock(arrive.min(24 * 60 - 1))
            ),
            entry: None,
            hold: false,
            knock: None,
        };
    }
    Step::Day { stop: super::advance_day(world, career, pack) }
}

/// The next thing today, for the top bar: its time and title.
pub fn coming_up(world: &World, career: &Career) -> Option<(String, String)> {
    let (t, item) = next_today(world, career)?;
    match item {
        Next::Entry(e) => {
            let title = match e.kind {
                Kind::Trip | Kind::Travel => match entry_town(world, career, &e) {
                    Some(d) => format!("{} ({})", e.kind.title(), d.town),
                    None => e.kind.title().to_string(),
                },
                Kind::Appointment => e.title(),
                _ => e.kind.title().to_string(),
            };
            Some((clock(t), title))
        }
        Next::Match(fid) => {
            let ko = career.season.fixtures.iter().find(|f| f.id == fid).map(|f| f.ko()).unwrap_or(t);
            Some((clock(ko), "Match".to_string()))
        }
    }
}

// ------------------------------------------------------------ visits

/// How much a visit to training would count for now (1 = full).
pub fn visit_factor(career: &Career) -> f32 {
    let today = career.date;
    let weight: f32 = career
        .agenda
        .visits
        .iter()
        .map(|d| {
            let ago = d.days_until(today).max(0) as f32;
            (1.0 - ago / VISIT_MEMORY() as f32).max(0.0)
        })
        .sum();
    1.0 / (1.0 + weight)
}

fn visits_in(career: &Career, days: i64) -> usize {
    let from = career.date.add_days(-days);
    career.agenda.visits.iter().filter(|d| **d > from).count()
}

/// A visit to training, the academy, scouting a live match in the stands, or unwinding at home.
pub fn attend(world: &mut World, career: &mut Career) -> Result<String, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    refresh(career);
    let n = now(career);
    if n.day_over {
        return Err("The day is over.".into());
    }
    if n.place == Place::Home && n.away.is_none() {
        set_minute(career, DAY_END);
        return Ok("You put your feet up at home and call it a day.".into());
    }
    if n.place == Place::Stadium {
        if let Some(host) = n.away.as_ref().and_then(|a| a.club) {
            if let Some(fx) = other_club_match_today(career, host).cloned() {
                return watch_live_match(world, career, &fx);
            }
        }
    }
    let kind = match n.place {
        Place::TrainingGround if n.away.is_none() => Kind::Training,
        Place::Academy if n.away.is_none() => Kind::Academy,
        _ => return Err("Go to the training ground, the academy, or an away ground with a match on.".into()),
    };
    if kind == Kind::Training && career.seat.manager {
        return Err("You run first-team training directly through the daily training schedule.".into());
    }
    if plays(career, career.date) {
        return Err("No training on a match day.".into());
    }
    let training_cutoff = career.training.daily_blocks.extra_end.max(22 * 60);
    if n.minute >= training_cutoff && kind == Kind::Training {
        return Err("Training finished for the day.".into());
    }
    if career.agenda.visits.contains(&career.date) {
        return Err("You have already watched a session today.".into());
    }
    let text = visit(world, career, kind);
    // A planned visit for this slot is now done.
    let (date, slot) = (n.date, n.slot);
    if let Some(e) = career.agenda.entries.iter_mut().find(|e| e.date == date && e.slot == slot && e.kind == kind && e.status == Status::Planned) {
        e.status = Status::Done;
        e.outcome = Some(text.clone());
    }
    spend(career, kind.minutes());
    check_vip_arrivals(world, career);
    let warn = schedule_warning(world, career);
    Ok(format!("{text}{warn}"))
}

/// Watches another club's live fixture from the stands: gains scouting knowledge,
/// notes loanees or next-opponent shapes, and can spark press rumours.
fn watch_live_match(world: &World, career: &mut Career, fx: &super::Fixture) -> Result<String, String> {
    if career.agenda.at_match == Some(fx.id) {
        return Err("You have already watched this match today.".into());
    }
    let home_name = world.club(fx.home).map(|c| c.name.clone()).unwrap_or_else(|| "Home".into());
    let away_name = world.club(fx.away).map(|c| c.name.clone()).unwrap_or_else(|| "Away".into());

    let mut watched_shortlist: Vec<String> = Vec::new();
    let mut watched_loanees: Vec<String> = Vec::new();
    let mut learned_count = 0usize;

    for cid in [fx.home, fx.away] {
        let mut squad: Vec<&crate::model::Player> = world.squad(cid).filter(|p| p.squad == SquadRole::Senior).collect();
        squad.sort_by_key(|p| std::cmp::Reverse(p.ability));
        for (idx, p) in squad.into_iter().enumerate() {
            let shortlisted = career.market.shortlist.contains(&p.id);
            let loanee = p.loan.as_ref().is_some_and(|l| l.parent_id == career.club_id);
            if shortlisted {
                super::recruit::learn(career, p.id, 18);
                *career.scouting.seen_live.entry(p.id).or_insert(0) += 1;
                watched_shortlist.push(p.person.full_name());
                learned_count += 1;
            } else if loanee {
                watched_loanees.push(p.person.full_name());
            } else if idx < 5 {
                super::recruit::learn(career, p.id, 8);
                *career.scouting.seen_live.entry(p.id).or_insert(0) += 1;
                learned_count += 1;
            }
        }
    }

    let next_opp = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.date > career.date && f.result.is_none() && (f.home == career.club_id || f.away == career.club_id))
        .min_by_key(|f| f.date)
        .map(|f| if f.home == career.club_id { f.away } else { f.home });
    let watched_next_opp = next_opp.is_some_and(|o| o == fx.home || o == fx.away);

    let mut notes = vec![format!("You watched {home_name} vs {away_name} from the directors' box.")];
    if !watched_shortlist.is_empty() {
        notes.push(format!("Close look at shortlist targets: {} (+18 knowledge).", watched_shortlist.join(", ")));
    }
    if !watched_loanees.is_empty() {
        notes.push(format!("Checked in on your loanees: {}.", watched_loanees.join(", ")));
    }
    if watched_next_opp {
        let opp_name = if next_opp == Some(fx.home) { &home_name } else { &away_name };
        notes.push(format!("Valuable live tactical notes on upcoming opponents {opp_name}."));
    }
    if learned_count > 0 && watched_shortlist.is_empty() {
        notes.push(format!("Updated scouting files on {learned_count} first-team players."));
    }

    let summary = notes.join(" ");
    career.message("Scouting notes", &format!("Watched {home_name} vs {away_name}"), summary.clone());
    if let Some(first_target) = watched_shortlist.first() {
        let my_club = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_else(|| "your club".into());
        career.message(
            "Press",
            &format!("Spotted in the stands watching {first_target}"),
            format!("Reporters noted {my_club}'s presence at {home_name} today, fuelling talk of a move for {first_target}."),
        );
    }

    career.agenda.at_match = Some(fx.id);
    spend(career, 120);
    let warn = schedule_warning(world, career);
    Ok(format!("{summary}{warn}"))
}

fn do_club_event(world: &World, career: &mut Career) -> String {
    let club = career.club_id;
    crate::career::board::shift_confidence(career, club, 1.2, "Attended a club event");
    if !career.seat.owner {
        if let Some(c) = world.club(career.club_id) {
            relations::adjust(career, Who::Owner(c.owner_id), Who::User, 1, 2, 0);
        }
    }
    for s in world.club_board(career.club_id).filter(|s| s.role == StaffRole::CommercialDirector) {
        relations::adjust(career, Who::Staff(s.id), Who::User, 2, 2, 0);
    }
    "You attended the club's sponsor and charity evening in town. Sponsors and board members appreciated the appearance.".into()
}

fn do_media_spot(world: &World, career: &mut Career, e: &Entry) -> String {
    if let Some(&jid) = crate::talk::whereabouts::club_press_pack(world, career).first() {
        relations::adjust(career, Who::Journalist(jid), Who::User, 2, 2, 0);
    }
    let club = career.club_id;
    crate::career::board::shift_confidence(career, club, 0.6, "A media appearance");
    if e.routine_key.as_deref() == Some("press_tunnel") {
        let opp = e
            .fixture
            .and_then(|fid| career.season.fixtures.iter().find(|f| f.id == fid))
            .map(|f| if f.home == career.club_id { f.away } else { f.home })
            .and_then(|cid| world.club(cid))
            .map(|c| c.short_name.clone())
            .unwrap_or_else(|| "the opposition".into());
        return format!("You gave a sharp pre-match tunnel interview to the broadcast cameras ahead of {opp}.");
    }
    "You sat down for an invited TV and radio interview, getting your message across to supporters and the media.".into()
}

fn visit(world: &mut World, career: &mut Career, kind: Kind) -> String {
    if career.seat.manager && kind == Kind::Training {
        return "You run first-team training directly through the daily training schedule.".into();
    }
    let today = career.date;
    let f = visit_factor(career);
    let too_often = visits_in(career, 14) >= TOO_OFTEN();
    career.agenda.visits.push(today);
    let who = if career.seat.owner { "owner" } else { "director" };
    if kind == Kind::Academy {
        let lift = ((if career.seat.manager { 3.5 } else { 4.0 }) * f).round() as i32;
        let mut academy_players: Vec<(Id, u8, u8, String)> = world
            .squad(career.club_id)
            .filter(|p| matches!(p.squad, SquadRole::Youth | SquadRole::Reserve))
            .map(|p| (p.id, p.hidden.potential, p.ability, p.person.full_name()))
            .collect();
        for &(id, _, _, _) in &academy_players {
            career.talk.shift_mood(id, lift);
        }
        let youth_staff: Vec<Id> = world
            .club_staff(career.club_id)
            .filter(|s| matches!(s.role.base(), StaffRole::YouthCoach | StaffRole::HeadOfYouthDevelopment))
            .map(|s| s.id)
            .collect();
        for s in youth_staff {
            relations::adjust(career, Who::Staff(s), Who::User, (2.0 * f).round() as i32, (3.0 * f).round() as i32, 0);
        }
        let pct = (f * 100.0).round();
        if career.seat.manager {
            academy_players.sort_by(|a, b| {
                let sa = u16::from(a.1) * 2 + u16::from(a.2);
                let sb = u16::from(b.1) * 2 + u16::from(b.2);
                sb.cmp(&sa).then(a.0.cmp(&b.0))
            });
            let standouts: Vec<String> = academy_players
                .iter()
                .take(3)
                .map(|(id, _, _, name)| {
                    super::recruit::learn(career, *id, (14.0 * f).round().max(4.0) as u8);
                    career.talk.shift_mood(*id, 2);
                    name.clone()
                })
                .collect();
            if standouts.is_empty() {
                return format!("You spent 90 minutes watching the academy session and speaking with the youth staff (impact {pct}%).");
            }
            return format!(
                "You spent 90 minutes at the academy (impact {pct}%). Youth morale and coaching rapport rose; standout prospects caught the eye: {}.",
                standouts.join(", ")
            );
        }
        return format!("The youngsters were thrilled to see the {who} (impact {pct}%).");
    }
    let manager = manager_staff(world, career);
    if too_often {
        if let Some(m) = manager {
            relations::adjust(career, Who::Staff(m), Who::User, -4, -2, 0);
        }
        for s in coaches(world, career) {
            relations::adjust(career, Who::Staff(s), Who::User, -1, 0, 0);
        }
        return format!("Another visit this soon. The players barely look up, and the manager feels the {who} is breathing down his neck.");
    }
    let lift = (4.0 * f).round() as i32;
    for id in squad_ids(world, career) {
        career.talk.shift_mood(id, lift);
    }
    if let Some(m) = manager {
        relations::adjust(career, Who::Staff(m), Who::User, (2.0 * f).round() as i32, (3.0 * f).round() as i32, 0);
    }
    for s in coaches(world, career) {
        relations::adjust(career, Who::Staff(s), Who::User, (1.0 * f).round() as i32, (2.0 * f).round() as i32, 0);
    }
    let pct = (f * 100.0).round();
    if f > 0.8 {
        format!("The squad raised their game with the {who} watching (impact {pct}%).")
    } else if f > 0.45 {
        format!("A good session. Your visits are becoming familiar (impact {pct}%).")
    } else {
        format!("The players are used to seeing you now; it made little difference (impact {pct}%).")
    }
}

fn coaches(world: &World, career: &Career) -> Vec<Id> {
    world
        .club_staff(career.club_id)
        .filter(|s| matches!(s.role.base(), StaffRole::AssistantManager | StaffRole::Coach | StaffRole::GoalkeepingCoach | StaffRole::FitnessCoach))
        .map(|s| s.id)
        .collect()
}

// ------------------------------------------------------------ a word in person

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Word {
    Encourage,
    Praise,
    AskHow,
    Challenge,
}

impl Word {
    pub const ALL: [Word; 4] = [Word::Encourage, Word::Praise, Word::AskHow, Word::Challenge];

    pub fn label(self) -> &'static str {
        match self {
            Word::Encourage => "Encourage",
            Word::Praise => "Praise",
            Word::AskHow => "Ask how things are",
            Word::Challenge => "Challenge",
        }
    }
}

/// A quick word with someone where the player is. In person counts for
/// more than the same word by phone, once per person per day.
pub fn have_a_word(world: &World, career: &mut Career, who: Who, word: Word) -> Result<String, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    refresh(career);
    if !face_to_face(world, career, who) {
        return Err(format!("{} is not here.", talk::name(world, career, who)));
    }
    let key = who.key();
    if career.agenda.met_today.contains(&key) {
        return Err("You have already spoken today.".into());
    }
    career.agenda.met_today.push(key);
    let name = talk::name(world, career, who);
    let first = name.split(' ').next().unwrap_or(&name).to_string();
    let k = |v: f32| (v * IN_PERSON()).round() as i32;
    let text = match who {
        Who::Player(id) => {
            let mood = career.talk.mood(id);
            let rating = career.players.get(&id).filter(|s| s.apps > 0).map(|s| s.rating_sum / f32::from(s.apps));
            let fit = career.players.get(&id).map(|s| s.condition).unwrap_or(1.0);
            match word {
                Word::Encourage => {
                    career.talk.shift_mood(id, k(3.0));
                    relations::adjust(career, who, Who::User, k(1.5), 0, 0);
                    format!("{first} nods. \"Thanks, that means a lot.\"")
                }
                Word::Praise => {
                    if rating.is_some_and(|r| r >= 6.9) {
                        career.talk.shift_mood(id, k(4.0));
                        relations::adjust(career, who, Who::User, k(1.0), k(1.0), 0);
                        format!("{first} grins. He knows he has been playing well.")
                    } else {
                        career.talk.shift_mood(id, k(1.0));
                        relations::adjust(career, who, Who::User, 0, -k(1.0), 0);
                        format!("{first} looks a little puzzled. He knows his form has not earned it.")
                    }
                }
                Word::AskHow => {
                    relations::adjust(career, who, Who::User, k(2.0), 0, 0);
                    let hurt = career.players.get(&id).map(|s| s.injury_days).unwrap_or(0);
                    let body = if hurt > 0 { format!("still {hurt} days from fit") } else { format!("feeling {}% fit", (fit * 100.0).round()) };
                    format!("{first} says he is {} and {body}.", talk::events::mood_word(mood))
                }
                Word::Challenge => {
                    if mood >= 0 {
                        career.talk.shift_mood(id, -k(1.0));
                        relations::adjust(career, who, Who::User, 0, k(2.0), 0);
                        format!("{first} takes it on board. \"I'll show you.\"")
                    } else {
                        career.talk.shift_mood(id, -k(4.0));
                        relations::adjust(career, who, Who::User, -k(2.0), 0, 0);
                        format!("{first} is already low and takes it badly.")
                    }
                }
            }
        }
        Who::Staff(id) => {
            let role = world.staff.iter().find(|s| s.id == id).map(|s| s.role).unwrap_or(StaffRole::Coach);
            match word {
                Word::Encourage => {
                    relations::adjust(career, who, Who::User, k(2.0), 0, 0);
                    format!("{first} appreciates the support.")
                }
                Word::Praise => {
                    relations::adjust(career, who, Who::User, k(1.0), k(1.5), 0);
                    format!("{first} is pleased the work is noticed.")
                }
                Word::AskHow => {
                    relations::adjust(career, who, Who::User, k(1.0), 0, 0);
                    staff_report(world, career, role, &first)
                }
                Word::Challenge => {
                    relations::adjust(career, who, Who::User, -k(1.0), k(1.5), 0);
                    format!("{first} bristles, but promises more.")
                }
            }
        }
        Who::Owner(_) => {
            let (t, r) = match word {
                Word::Encourage | Word::Praise => (k(1.0), 0),
                Word::AskHow => (k(1.0), k(1.0)),
                Word::Challenge => (-k(2.0), k(1.0)),
            };
            relations::adjust(career, who, Who::User, t, r, 0);
            format!("{first} listens. Board confidence stands at {}%.", confidence(career).round())
        }
        Who::Journalist(_) => {
            relations::adjust(career, who, Who::User, k(1.0), 0, 0);
            format!("{first} jots something down. Careful: anything said here can end up in print.")
        }
        _ => format!("{first} has nothing to add."),
    };
    Ok(text)
}

fn staff_report(world: &World, career: &Career, role: StaffRole, first: &str) -> String {
    match role {
        StaffRole::Physio | StaffRole::FitnessCoach => {
            let hurt = injured(world, career);
            if hurt.is_empty() {
                format!("{first}: \"A clean bill of health.\"")
            } else {
                let list: Vec<String> = hurt.iter().take(4).map(|(n, d)| format!("{n} ({d} days)")).collect();
                format!("{first}: \"Out at the moment: {}.\"", list.join(", "))
            }
        }
        StaffRole::Scout => {
            let n = career.recruit.assignments.len();
            format!("{first}: \"We are on {n} assignment{} at the moment.\"", if n == 1 { "" } else { "s" })
        }
        _ => {
            let mut best: Vec<(String, f32)> = world
                .squad(career.club_id)
                .filter(|p| p.squad == SquadRole::Senior)
                .filter_map(|p| career.players.get(&p.id).filter(|s| s.apps > 0).map(|s| (p.person.last_name.clone(), s.rating_sum / f32::from(s.apps))))
                .collect();
            best.sort_by(|a, b| b.1.total_cmp(&a.1));
            if best.is_empty() {
                format!("{first}: \"Everyone is working hard. Too early to pick anyone out.\"")
            } else {
                let names: Vec<String> = best.iter().take(3).map(|(n, _)| n.clone()).collect();
                format!("{first}: \"{} have looked sharpest lately.\"", names.join(", "))
            }
        }
    }
}

// ------------------------------------------------------------ meetings

fn auto_topic(world: &World, career: &Career, kind: Kind) -> Topic {
    let (w, _, l) = form(career);
    match kind {
        Kind::TeamMeeting => {
            if squad_mood(world, career) <= -15 {
                Topic::ClearTheAir
            } else if days_to_next_match(world, career).is_some_and(|(d, _)| d <= 3) {
                Topic::Rally
            } else if w >= 3 {
                Topic::PraiseEffort
            } else {
                Topic::SetTargets
            }
        }
        Kind::BoardMeeting if super::facilities::has_proposals(career) => Topic::Facilities,
        Kind::BoardMeeting => Topic::Progress,
        Kind::ClubMeeting => {
            if injured(world, career).len() >= 3 {
                Topic::Medical
            } else {
                Topic::TrainingReview
            }
        }
        Kind::PressConference => {
            if career.seat.manager {
                Topic::FacePress
            } else if l >= 3 {
                Topic::CalmThings
            } else {
                Topic::BackTheManager
            }
        }
        _ => Topic::SetTargets,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Held {
    pub text: String,
    /// Open the press conference conversation.
    pub open_press: bool,
}

/// The player holds a meeting now, with this topic.
pub fn hold(world: &mut World, career: &mut Career, id: u32, topic: Topic) -> Result<Held, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    refresh(career);
    let e = career.agenda.entries.iter().find(|e| e.id == id).cloned().ok_or("No such meeting.")?;
    if e.status != Status::Planned || !e.kind.meeting() {
        return Err("That meeting is not on.".into());
    }
    if e.date != career.date {
        return Err("That meeting is not today.".into());
    }
    let n = now(career);
    if n.day_over || n.minute > e.start() + 30 {
        // Running late: the time has passed, but the people waited.
        for w in &e.invitees {
            relations::adjust(career, *w, Who::User, -1, 0, 0);
        }
    }
    if !e.kind.topics(career.seat).contains(&topic) {
        return Err("That is not on the agenda for this meeting.".into());
    }
    // The player goes there.
    let dest = entry_town(world, career, &e);
    let (minutes, _) = route(world, career, dest.as_ref(), e.place());
    let arrive = n.minute + minutes;
    if arrive > DAY_END {
        return Err(format!("You are {} away and could not get there today.", travel::duration(minutes)));
    }
    move_to(world, career, dest, e.place(), arrive.max(e.start()));
    let open_press = topic == Topic::FacePress;
    let mut text = run_meeting(world, career, &e, topic, 1.0);
    if e.urgent {
        match crisis(world, career) {
            Some(why) => text.push_str(&format!(" Nobody minded the short notice: {why}.")),
            None => {
                for w in &e.invitees {
                    relations::adjust(career, *w, Who::User, -3, -1, 0);
                }
                text.push_str(" Some felt it could have waited; calling it as urgent cost a little trust.");
            }
        }
    }
    finish(career, id, Status::Done, text.clone());
    spend(career, e.kind.minutes());
    Ok(Held { text, open_press })
}

fn press_occasion_for_entry(e: &Entry) -> Option<String> {
    if let Some(lbl) = e.label.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let low = lbl.to_lowercase();
        if low.contains("new appointment") {
            return Some("New appointment".into());
        }
        if low.contains("signing unveiling") {
            return Some("Signing unveiling".into());
        }
        if low.contains("start-of-season") || low.contains("start of season") {
            return Some("Start of season".into());
        }
        if low.contains("end-of-season") || low.contains("end of season") {
            return Some("End of season".into());
        }
        if low.contains("deadline day") {
            return Some("Transfer deadline day".into());
        }
        if low.contains("post-match") {
            return Some("Post-match".into());
        }
        if low.contains("pre-match") {
            return Some("Pre-match".into());
        }
        return Some(lbl.trim_end_matches(" press conference").trim().to_string());
    }
    if e.routine_key.as_deref() == Some("press_pre_match") {
        return Some("Pre-match".into());
    }
    None
}

/// The player opens a meeting as a conversation with everyone there (it
/// takes an hour: half now, half when it ends). Returns the conversation.
/// Press conferences still go through [`hold`].
pub fn open_meeting(world: &mut World, career: &mut Career, id: u32) -> Result<u32, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    refresh(career);
    let e = career.agenda.entries.iter().find(|e| e.id == id).cloned().ok_or("No such meeting.")?;
    if e.kind == Kind::PressConference && e.status == Status::Planned {
        // The manager faces the reporters; anyone else makes a statement.
        let topic = if career.seat.manager { Topic::FacePress } else { auto_topic(world, career, Kind::PressConference) };
        let held = hold(world, career, id, topic)?;
        if !held.open_press {
            return Err(held.text);
        }
        let fixture = if e.routine_key.is_none() { e.fixture.or(career.talk.press_due) } else { e.fixture };
        let occasion = press_occasion_for_entry(&e);
        let kind = talk::chat::Kind::Press { fixture };
        let mut opening = talk::chat::Opening::default_for(kind);
        if occasion.as_deref() == Some("Signing unveiling") {
            opening.guest = talk::press_guest::signing(world, career, e.label.as_deref());
        }
        opening.occasion = occasion;
        return talk::chat::start_with(world, career, kind, opening);
    }
    if let Some(c) = e.conv.filter(|c| career.talk.conversations.iter().any(|x| x.id == *c && x.open)) {
        return Ok(c);
    }
    if e.status != Status::Planned || !e.kind.meeting() {
        return Err("That meeting is not on.".into());
    }
    if e.date != career.date {
        return Err("That meeting is not today.".into());
    }
    let n = now(career);
    let late = n.day_over || n.minute > e.start() + 30;
    let dest = entry_town(world, career, &e);
    let (minutes, _) = route(world, career, dest.as_ref(), e.place());
    let arrive = n.minute + minutes;
    if arrive > DAY_END {
        return Err(format!("You are {} away and could not get there today.", travel::duration(minutes)));
    }
    if e.invitees.is_empty() {
        return Err("Nobody was invited, so there is nobody to talk to.".into());
    }
    move_to(world, career, dest, e.place(), arrive.max(e.start()));
    let conv = talk::chat::open_meeting(world, career, &e)?;
    let mut notes: Vec<String> = Vec::new();
    if late {
        for w in &e.invitees {
            relations::adjust(career, *w, Who::User, -1, 0, 0);
        }
        notes.push("You are late. They waited, but they noticed.".into());
    }
    if e.urgent {
        match crisis(world, career) {
            Some(why) => notes.push(format!("Nobody minds the short notice: {why}.")),
            None => {
                for w in &e.invitees {
                    relations::adjust(career, *w, Who::User, -3, -1, 0);
                }
                notes.push("Some feel this could have waited; calling it as urgent cost a little trust.".into());
            }
        }
    }
    if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == conv) {
        for t in notes {
            c.log.push(talk::chat::LogEntry { kind: talk::chat::LogKind::Info, text: t });
        }
    }
    if let Some(x) = career.agenda.entries.iter_mut().find(|x| x.id == id) {
        x.conv = Some(conv);
        x.reached = true;
        x.announced = true;
    }
    Ok(conv)
}

/// Raises an agenda item in a meeting that is under way (up to 3 distinct items per meeting, C1.7).
/// Its effect is the same as holding the meeting on that topic.
pub fn raise(world: &mut World, career: &mut Career, conv_id: u32, topic: Topic) -> Result<String, String> {
    let c = career.talk.conversations.iter().find(|c| c.id == conv_id && c.open).ok_or("That meeting has ended.")?;
    let room = c.room.as_ref().ok_or("That is not a meeting.")?;
    if room.raised_topics.contains(&topic) {
        return Err("That agenda item has already been covered.".into());
    }
    if room.raised_topics.len() >= 3 {
        return Err("All agenda items for this meeting have been covered.".into());
    }
    let e = if room.entry == 0 && room.base == talk::chat::Kind::Team {
        Entry {
            id: 0,
            kind: Kind::TeamMeeting,
            date: career.date,
            slot: Slot::Morning,
            invitees: room.members.iter().map(|m| m.who).collect(),
            urgent: c.urgent,
            routine: false,
            auto: false,
            status: Status::Planned,
            outcome: None,
            alerted: true,
            club: Some(career.club_id),
            fixture: None,
            reached: true,
            minute: None,
            at: None,
            announced: true,
            conv: Some(conv_id),
            warned: false,
            report: None,
            routine_key: None,
            label: None,
            meet: None,
            team: None,
        }
    } else {
        career.agenda.entries.iter().find(|e| e.id == room.entry).cloned().ok_or("No such meeting.")?
    };
    if !e.kind.topics(career.seat).contains(&topic) {
        return Err("That is not on the agenda for this meeting.".into());
    }
    let weight = if room.raised_topics.is_empty() { 1.0 } else { 0.75 };
    let text = run_meeting(world, career, &e, topic, weight);
    talk::chat::note_raised(career, conv_id, topic, topic.label(), &text);
    Ok(text)
}

/// Recent meetings of this kind in the last fortnight (for diminishing returns).
fn recent(career: &Career, kind: Kind) -> usize {
    let from = career.date.add_days(-14);
    career.agenda.entries.iter().filter(|e| e.kind == kind && e.status == Status::Done && e.date > from && e.date < career.date).count()
}

fn run_meeting(world: &mut World, career: &mut Career, e: &Entry, topic: Topic, weight: f32) -> String {
    let f = weight / (1.0 + recent(career, e.kind) as f32 * 0.5);
    let k = |v: f32| (v * f).round() as i32;
    let players: Vec<Id> = e.invitees.iter().filter_map(|w| if let Who::Player(i) = w { Some(*i) } else { None }).collect();
    let staff: Vec<Id> = e.invitees.iter().filter_map(|w| if let Who::Staff(i) = w { Some(*i) } else { None }).collect();
    let (w, _, l) = form(career);
    match e.kind {
        Kind::TeamMeeting => {
            let (lift, line) = match topic {
                Topic::Rally => match days_to_next_match(world, career) {
                    Some((d, big)) if d <= 3 => (k(if big { 7.0 } else { 5.0 }), "The players leave fired up for the game."),
                    _ => (k(2.0), "A rousing talk, though the next game is a while off."),
                },
                Topic::GamePlan => {
                    // Opponent scouting & game plan sharpens tactical readiness and lifts belief.
                    if let Some(cs) = career.clubs.get(&career.club_id) {
                        let fm = cs.tactic.formation.clone();
                        let entry = career.training.familiarity.entry(fm).or_insert(0.5);
                        *entry = (*entry + 0.015 * f).min(1.0);
                    }
                    career.training.cohesion = (career.training.cohesion + 0.008 * f).min(1.0);
                    (k(3.0), "The squad walks through the opponent's threats, set pieces and match plan.")
                }
                Topic::MatchReview => {
                    career.training.cohesion = (career.training.cohesion + 0.012 * f).min(1.0);
                    if l >= 1 {
                        (k(3.0), "Honest video review: mistakes are owned and the group resets together.")
                    } else {
                        (k(2.0), "Sharp video clips reinforce what worked and keep standards high.")
                    }
                }
                Topic::LeadershipCheck => {
                    for &p in &players {
                        relations::adjust(career, Who::Player(p), Who::User, k(2.0), k(2.0), 0);
                    }
                    (k(2.0), "The senior leaders appreciate the open check-in on the dressing room mood.")
                }
                Topic::PraiseEffort if w >= 3 => (k(6.0), "The players lap it up. They know they have earned it."),
                Topic::PraiseEffort if l >= 3 => (-3, "Praise after this run rings hollow."),
                Topic::PraiseEffort => (k(3.0), "The squad appreciates the kind words."),
                Topic::DemandMore if l >= 2 => (k(4.0), "The message lands. Heads go down, then up."),
                Topic::DemandMore if w >= 3 => (-5, "After the run they have been on, the players think that was unfair."),
                Topic::DemandMore => (k(1.0), "They take it on board."),
                Topic::ClearTheAir if squad_mood(world, career) < -10 => (k(7.0), "Things are said. The air is clearer afterwards."),
                Topic::ClearTheAir => (k(1.0), "Not much to clear; the players are fairly content."),
                _ => (k(2.0), "Clear targets for the weeks ahead."),
            };
            for &p in &players {
                career.talk.shift_mood(p, lift);
            }
            for &s in &staff {
                relations::adjust(career, Who::Staff(s), Who::User, 0, k(1.0), 0);
            }
            let mut text = line.to_string();
            // An owner or director talking to the squad goes over the manager's head.
            if let Some(m) = manager_staff(world, career) {
                if weight >= 1.0 && crisis(world, career).is_none() {
                    relations::adjust(career, Who::Staff(m), Who::User, -3, -1, 0);
                    text.push_str(" The manager did not like you going over his head.");
                }
            }
            text
        }
        Kind::BoardMeeting => {
            let owner = world.club(career.club_id).map(|c| c.owner_id);
            match topic {
                Topic::Facilities => super::facilities::board_decides(world, career, weight),
                Topic::WindowStrategy => {
                    for &s in &staff {
                        relations::adjust(career, Who::Staff(s), Who::User, k(2.0), k(1.0), 0);
                    }
                    let shortlist = career.market.shortlist.len();
                    format!("Transfer strategy aligned with the board ({shortlist} targets shortlisted).")
                }
                Topic::Progress => {
                    let row = career.season.leagues.iter().find(|(_, c)| c.contains(&career.club_id)).map(|(comp, _)| *comp);
                    let pos = row.and_then(|comp| career.table(comp).iter().position(|r| r.club_id == career.club_id)).map(|p| p as f32 + 1.0);
                    let target = career.clubs.get(&career.club_id).map(|c| f32::from(c.expected_position)).unwrap_or(10.0);
                    let delta = match pos {
                        Some(p) if p + 2.0 < target => 1.5 * f,
                        Some(p) if p > target + 2.0 => -1.5 * f,
                        _ => 0.5 * f,
                    };
                    if !career.seat.owner {
                        let club = career.club_id;
                        crate::career::board::shift_confidence(career, club, delta, "A board meeting");
                    }
                    for &s in &staff {
                        relations::adjust(career, Who::Staff(s), Who::User, k(1.0), k(1.0), 0);
                    }
                    if delta > 0.6 {
                        "The board is pleased with where the club stands.".into()
                    } else if delta < 0.0 {
                        "The board wants to see the league position improve.".into()
                    } else {
                        "A routine report. The board takes note.".into()
                    }
                }
                Topic::AskFunds => {
                    let last = career.agenda.funds_asked;
                    career.agenda.funds_asked = Some(career.date);
                    let Some(oid) = owner else { return "There is no owner to ask.".into() };
                    if last.is_some_and(|d| d.days_until(career.date) < 90) {
                        relations::adjust(career, Who::Owner(oid), Who::User, -3, -2, 0);
                        return "You asked only recently. The owner refuses and is irritated.".into();
                    }
                    let conf = confidence(career);
                    let (wealth, ambition) = world.owner(oid).map(|o| (o.wealth, o.personality.ambition)).unwrap_or((0, 50));
                    if conf < 50.0 || wealth <= 0 {
                        relations::adjust(career, Who::Owner(oid), Who::User, -1, 0, 0);
                        return "The owner will not put more in until results improve.".into();
                    }
                    let amount = ((wealth as f64) * 0.02 * f64::from(ambition) / 100.0 * f64::from(conf) / 100.0 * f64::from(weight)) as i64;
                    let amount = amount / 10_000 * 10_000;
                    if amount <= 0 {
                        return "The owner has nothing more to give.".into();
                    }
                    if let Some(o) = world.owners.iter_mut().find(|o| o.id == oid) {
                        o.wealth -= amount;
                    }
                    let club = career.club_id;
                    super::credit(world, career, club, amount, |l, v| l.owner_funding += v);
                    format!("The owner agrees to put in {}.", super::market::money(amount))
                }
                _ => {
                    let conf = confidence(career);
                    if let Some(oid) = owner.filter(|_| !career.seat.owner) {
                        if conf < 30.0 {
                            relations::adjust(career, Who::Owner(oid), Who::User, -2, 0, 0);
                            return "Big plans, but the board wants results first.".into();
                        }
                        relations::adjust(career, Who::Owner(oid), Who::User, k(1.0), k(3.0), 0);
                    }
                    for &s in &staff {
                        relations::adjust(career, Who::Staff(s), Who::User, k(2.0), k(1.0), 0);
                    }
                    "The room buys into your plans.".into()
                }
            }
        }
        Kind::ClubMeeting => {
            for &s in &staff {
                relations::adjust(career, Who::Staff(s), Who::User, k(1.0), k(1.0), 0);
            }
            match topic {
                Topic::Medical => {
                    let hurt = injured(world, career);
                    if hurt.is_empty() {
                        "The physios report no injuries.".into()
                    } else {
                        let list: Vec<String> = hurt.iter().take(6).map(|(n, d)| format!("{n} ({d} days)")).collect();
                        format!("Injured: {}.", list.join(", "))
                    }
                }
                Topic::MatchPrepBrief => {
                    let hurt = injured(world, career);
                    let jaded: Vec<String> = squad_ids(world, career)
                        .into_iter()
                        .filter(|i| career.training.players.get(i).is_some_and(|pt| pt.jaded >= 0.45))
                        .filter_map(|i| world.player(i).map(|p| p.person.last_name.clone()))
                        .take(5)
                        .collect();
                    let mut msg = if hurt.is_empty() {
                        "Full squad passed fit for selection.".to_string()
                    } else {
                        format!("{} unavailable through injury.", hurt.len())
                    };
                    if !jaded.is_empty() {
                        msg.push_str(&format!(" Red-zone / tiring: {}.", jaded.join(", ")));
                    }
                    msg
                }
                Topic::MatchDebrief => {
                    let hurt = injured(world, career);
                    if hurt.is_empty() {
                        "Post-match debrief complete: no fresh knocks; recovery & non-starter top-up groups assigned.".into()
                    } else {
                        let list: Vec<String> = hurt.iter().take(4).map(|(n, d)| format!("{n} ({d}d)")).collect();
                        format!("Post-match debrief complete. Medical watching: {}.", list.join(", "))
                    }
                }
                Topic::YouthPathway => {
                    let youth_top: Vec<String> = world
                        .squad(career.club_id)
                        .filter(|p| p.squad == SquadRole::Youth)
                        .take(3)
                        .map(|p| p.person.last_name.clone())
                        .collect();
                    if youth_top.is_empty() {
                        "Academy staff reviewed the youth setup and loan pathways.".into()
                    } else {
                        format!("Academy pathway review: {} flagged for first-team training / loan tracking.", youth_top.join(", "))
                    }
                }
                Topic::Recruitment | Topic::WindowStrategy => {
                    let a = career.recruit.assignments.len();
                    let shortlisted = career.market.shortlist.len();
                    let win = if super::market::window_closes(career.date).is_some() { " (window open)" } else { "" };
                    format!(
                        "{a} scouting assignment{} running, {shortlisted} player{} on the shortlist{win}.",
                        if a == 1 { "" } else { "s" },
                        if shortlisted == 1 { "" } else { "s" }
                    )
                }
                _ => {
                    let ids = squad_ids(world, career);
                    let tired: Vec<String> = ids
                        .iter()
                        .filter(|i| career.players.get(i).is_some_and(|s| s.condition < 0.8 && s.injury_days == 0))
                        .filter_map(|i| world.player(*i).map(|p| p.person.last_name.clone()))
                        .take(6)
                        .collect();
                    let avg = if ids.is_empty() {
                        1.0
                    } else {
                        ids.iter().map(|i| career.players.get(i).map(|s| s.condition).unwrap_or(1.0)).sum::<f32>() / ids.len() as f32
                    };
                    let mut t = format!("Average condition {}%.", (avg * 100.0).round());
                    if !tired.is_empty() {
                        t.push_str(&format!(" Tired: {}.", tired.join(", ")));
                    }
                    t
                }
            }
        }
        Kind::PressConference => match topic {
            Topic::FacePress => {
                if weight < 1.0 {
                    "The usual questions, the usual answers.".into()
                } else {
                    "The reporters are waiting.".into()
                }
            }
            Topic::BackTheManager => {
                if let Some(m) = manager_staff(world, career) {
                    relations::adjust(career, Who::Staff(m), Who::User, k(4.0), k(1.0), 0);
                }
                super::news::club_story(
                    world,
                    career,
                    super::news::Category::Club,
                    "Owner backs the manager",
                    "The club's leadership publicly backed the manager today.",
                    2,
                );
                "Your support for the manager is in tomorrow's papers.".into()
            }
            Topic::Announce => {
                for p in squad_ids(world, career) {
                    career.talk.shift_mood(p, k(1.0));
                }
                super::news::club_story(
                    world,
                    career,
                    super::news::Category::Club,
                    "Big plans announced",
                    "The club set out its ambitions for the seasons ahead.",
                    2,
                );
                "Your plans make the headlines.".into()
            }
            _ => {
                let lift = if l >= 2 { k(3.0) } else { k(0.5) };
                for p in squad_ids(world, career) {
                    career.talk.shift_mood(p, lift);
                }
                super::news::club_story(world, career, super::news::Category::Club, "Club calls for calm", "The club asked supporters for patience.", 1);
                if l >= 2 {
                    "Some of the heat goes out of the situation.".into()
                } else {
                    "Few saw the need for it.".into()
                }
            }
        },
        Kind::MediaSpot => "Short tunnel interview completed for the broadcast cameras.".into(),
        _ => String::new(),
    }
}

// ------------------------------------------------------------ reports

/// What happened at a meeting the player was not at.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Report {
    /// Who ran it ("Tom Hale").
    pub chair: String,
    /// Their job ("Assistant manager").
    pub chair_role: String,
    pub present: Vec<String>,
    /// The agenda item ("Report on progress").
    pub topic: String,
    /// What was gone through.
    pub points: Vec<String>,
    /// What came of it.
    pub outcome: String,
    /// What changed: squad mood, board confidence, how people see the player.
    pub effects: Vec<String>,
    /// Things left for the player.
    pub follow_up: Vec<String>,
    /// False: nobody held it.
    pub held: bool,
}

impl Report {
    /// The report as plain text, one line each, for the inbox.
    pub fn text(&self) -> String {
        let mut out = Vec::new();
        if self.held {
            out.push(format!("Chaired by {} ({}).", self.chair, self.chair_role.to_lowercase()));
        }
        if !self.present.is_empty() {
            out.push(format!("{}: {}.", if self.held { "Present" } else { "Turned up" }, list(&self.present, 8)));
        }
        if !self.topic.is_empty() {
            out.push(format!("On the agenda: {}.", self.topic));
        }
        for p in &self.points {
            out.push(format!("• {p}"));
        }
        if !self.outcome.is_empty() {
            out.push(format!("Outcome: {}", self.outcome));
        }
        if !self.effects.is_empty() {
            out.push(format!("Effect: {}.", self.effects.join(", ")));
        }
        for f in &self.follow_up {
            out.push(format!("For you: {f}"));
        }
        out.join("\n")
    }
}

fn list(names: &[String], max: usize) -> String {
    if names.len() <= max {
        names.join(", ")
    } else {
        format!("{} and {} more", names[..max].join(", "), names.len() - max)
    }
}

/// Who holds a meeting of this kind when the player does not: their name,
/// their job, and who they are.
pub fn chair(world: &World, career: &Career, kind: Kind) -> (String, String, Option<Who>) {
    let club = career.club_id;
    let find = |roles: &[StaffRole]| -> Option<(String, String, Option<Who>)> {
        for r in roles {
            if *r == StaffRole::Manager && career.seat.manager {
                continue;
            }
            if let Some(st) = world.club_staff(club).chain(world.club_board(club)).find(|s| s.role == *r) {
                return Some((st.person.full_name(), r.title().to_string(), Some(Who::Staff(st.id))));
            }
        }
        None
    };
    use StaffRole as R;
    let pick = match kind {
        Kind::TeamMeeting if career.seat.manager => find(&[R::AssistantManager, R::Coach]),
        Kind::TeamMeeting => find(&[R::Manager, R::AssistantManager]),
        Kind::ClubMeeting if career.seat.manager => find(&[R::AssistantManager, R::DirectorOfFootball, R::Coach]),
        Kind::ClubMeeting => find(&[R::DirectorOfFootball, R::TechnicalDirector, R::Manager]),
        Kind::BoardMeeting if career.seat.owner => find(&[R::ViceChairman, R::ChiefExecutive, R::DirectorOfFootball, R::TechnicalDirector]),
        Kind::BoardMeeting => find(&[R::ChiefExecutive, R::ViceChairman, R::TechnicalDirector, R::DirectorOfFootball]),
        Kind::PressConference if career.seat.manager => find(&[R::AssistantManager, R::Coach]),
        Kind::PressConference => find(&[R::DirectorOfFootball]),
        _ => None,
    };
    pick.unwrap_or_else(|| match kind {
        Kind::BoardMeeting => ("The club secretary".into(), "Club secretary".into(), None),
        Kind::PressConference => ("The press officer".into(), "Press officer".into(), None),
        _ => ("Your assistant".into(), "Assistant".into(), None),
    })
}

/// A reading of the things a meeting changes, to report the difference.
struct Pulse {
    mood: i32,
    confidence: f32,
    /// Average trust plus respect of the people there towards the player.
    regard: i32,
}

fn pulse(world: &World, career: &Career, e: &Entry) -> Pulse {
    let regard = if e.invitees.is_empty() {
        0
    } else {
        e.invitees
            .iter()
            .map(|w| {
                let r = relations::get(world, career, *w, Who::User);
                i32::from(r.trust) + i32::from(r.respect)
            })
            .sum::<i32>()
            / e.invitees.len() as i32
    };
    Pulse { mood: squad_mood(world, career), confidence: confidence(career), regard }
}

fn effects(before: &Pulse, after: &Pulse) -> Vec<String> {
    let mut v = Vec::new();
    let sign = |x: i32| if x > 0 { format!("+{x}") } else { x.to_string() };
    if after.mood != before.mood {
        v.push(format!("squad mood {}", sign(after.mood - before.mood)));
    }
    let dc = after.confidence - before.confidence;
    if dc.abs() >= 0.1 {
        v.push(format!("board confidence {}{:.1}", if dc > 0.0 { "+" } else { "" }, dc));
    }
    if after.regard != before.regard {
        v.push(format!("how the room sees you {}", sign(after.regard - before.regard)));
    }
    if v.is_empty() {
        v.push("nothing much changed".into());
    }
    v
}

/// What the meeting went through, from how things stand.
fn briefing(world: &World, career: &Career, kind: Kind) -> Vec<String> {
    let mut v = Vec::new();
    let (w, d, l) = form(career);
    let played = w + d + l;
    let next = career.next_fixture().map(|f| {
        let home = f.home == career.club_id;
        let opp = world.club(if home { f.away } else { f.home }).map(|c| c.name.clone()).unwrap_or_default();
        (opp, home, career.date.days_until(f.date))
    });
    let next_line = next.as_ref().map(|(opp, home, days)| {
        let when = match days {
            0 => "today".to_string(),
            1 => "tomorrow".to_string(),
            n => format!("in {n} days"),
        };
        format!("Next game: {opp} ({}) {when}.", if *home { "home" } else { "away" })
    });
    let form_line = (played > 0).then(|| {
        if played == 1 {
            format!(
                "Last game: {}.",
                if w == 1 {
                    "a win"
                } else if d == 1 {
                    "a draw"
                } else {
                    "a defeat"
                }
            )
        } else {
            format!("Form: {w} won, {d} drawn, {l} lost in the last {played}.")
        }
    });
    let hurt = injured(world, career);
    match kind {
        Kind::TeamMeeting => {
            v.extend(form_line);
            v.extend(next_line);
            v.push(format!("The squad is {} on the whole.", talk::events::mood_word(squad_mood(world, career).clamp(-100, 100) as i8)));
            if !hurt.is_empty() {
                v.push(format!("{} injured, so others were told to be ready.", hurt.len()));
            }
        }
        Kind::BoardMeeting => {
            let row = career.season.leagues.iter().find(|(_, c)| c.contains(&career.club_id)).map(|(comp, _)| *comp);
            let pos = row.and_then(|comp| career.table(comp).iter().position(|r| r.club_id == career.club_id)).map(|p| p + 1);
            let target = career.clubs.get(&career.club_id).map(|c| c.expected_position);
            if let (Some(p), Some(t)) = (pos, target) {
                v.push(format!("League position: {} (the board's target is {}).", ordinal(p), ordinal(usize::from(t))));
            }
            v.extend(form_line);
            if let Some(c) = world.club(career.club_id) {
                v.push(format!("Money in the bank: {}.", super::market::money(c.finances.balance)));
            }
            if super::facilities::has_proposals(career) {
                v.push("Facility plans were waiting for the board.".into());
            }
            v.push(format!("Board confidence stands at {:.0} out of 100.", confidence(career)));
        }
        Kind::ClubMeeting => {
            if hurt.is_empty() {
                v.push("No injuries to report.".into());
            } else {
                let names: Vec<String> = hurt.iter().take(4).map(|(n, d)| format!("{n} ({d} days)")).collect();
                v.push(format!("Injured: {}.", names.join(", ")));
            }
            let a = career.recruit.assignments.len();
            v.push(format!("Scouting: {a} assignment{} running, {} on the shortlist.", if a == 1 { "" } else { "s" }, career.market.shortlist.len()));
            v.extend(next_line);
        }
        Kind::PressConference => {
            v.extend(next_line);
            v.extend(form_line);
            v.push("The questions were about form, the squad and the next game.".into());
        }
        _ => {}
    }
    v
}

fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// The topic a delegate raises: the routine's choice, else what fits.
fn delegate_topic(world: &World, career: &Career, e: &Entry) -> Topic {
    let chosen = if e.routine {
        career
            .agenda
            .routines
            .iter()
            .find(|r| e.routine_key.as_deref() == Some(r.key.as_str()) || (e.routine_key.is_none() && r.kind == e.kind))
            .and_then(|r| r.topic)
    } else {
        None
    };
    // A delegate never asks the owner for money on the player's behalf.
    chosen.filter(|t| *t != Topic::AskFunds && e.kind.topics(career.seat).contains(t)).unwrap_or_else(|| auto_topic(world, career, e.kind))
}

/// How many meetings of this kind in a row the player has now not been
/// at (held for them or missed), counting `e`.
pub fn absent_streak(career: &Career, e: &Entry) -> usize {
    let mut past: Vec<&Entry> = career
        .agenda
        .entries
        .iter()
        .filter(|x| x.kind == e.kind && x.id != e.id && x.date <= e.date && matches!(x.status, Status::Done | Status::Missed))
        .collect();
    past.sort_by_key(|x| (x.date, x.slot, x.minute));
    // An attended meeting is done without a report; held-for-you and
    // missed ones carry one.
    1 + past.iter().rev().take_while(|x| x.report.is_some()).count()
}

/// Meetings of this kind in a row the player has not been at, up to now.
pub fn absences(career: &Career, kind: Kind) -> usize {
    let mut past: Vec<&Entry> =
        career.agenda.entries.iter().filter(|x| x.kind == kind && x.date <= career.date && matches!(x.status, Status::Done | Status::Missed)).collect();
    past.sort_by_key(|x| (x.date, x.slot, x.minute));
    past.iter().rev().take_while(|x| x.report.is_some()).count()
}

/// Another meeting without the player: from [`STREAK_FROM`] in a row the
/// people there trust and respect the player less each time, whoever holds
/// it for them gains standing, and at [`PRESS_FROM`] it leaks to the papers.
/// Returns lines for the report's effects; adds follow-ups.
fn absent_again(world: &World, career: &mut Career, e: &Entry, chair_who: Option<Who>, chair_name: &str, follow_up: &mut Vec<String>) -> Vec<String> {
    if e.kind == Kind::PressConference {
        return vec![];
    }
    let streak = absent_streak(career, e);
    let what = e.kind.title().to_lowercase();
    if streak + 1 == STREAK_FROM() {
        follow_up.push(format!("That is {streak} {what}s in a row without you. Miss the next one too and people will hold it against you."));
        return vec![];
    }
    if streak < STREAK_FROM() {
        return vec![];
    }
    let over = (streak + 1 - STREAK_FROM()) as i32;
    let trust = -(STREAK_TRUST() * over).min(talk::verdict::RELATIONSHIP_TURN());
    let respect = -(STREAK_RESPECT() * over).min(talk::verdict::RESPECT_TURN());
    let mut out = Vec::new();
    for w in e.invitees.iter().filter(|w| Some(**w) != chair_who) {
        relations::adjust(career, *w, Who::User, trust, respect, 0);
        if let Some(c) = chair_who {
            relations::adjust(career, *w, c, 0, CHAIR_STANDING(), 0);
        }
    }
    out.push(format!("{streak} in a row without you: the people there respect you less"));
    if chair_who.is_some() && CHAIR_STANDING() > 0 {
        out.push(format!("{chair_name} is seen as the one running things"));
    }
    follow_up.push(format!("This is the {} {what} in a row without you. People are starting to hold it against you.", ordinal(streak)));
    if streak == PRESS_FROM() {
        let user = talk::chat::capitalise(&talk::user_title(world, career));
        let held = if chair_who.is_some() { format!(", with {chair_name} running them instead") } else { String::new() };
        let text = format!("Sources say {user} has not been at the last {streak} {what}s{held}.");
        super::news::press(world, career, "The Back Page", &text, vec![career.club_id], vec![]);
        out.push("it has reached the papers".into());
    }
    out
}

/// Someone holds the meeting for the player; the report goes to the inbox.
fn delegated(world: &mut World, career: &mut Career, e: &Entry) -> Report {
    let topic = delegate_topic(world, career, e);
    let (name, role, who) = chair(world, career, e.kind);
    let points = briefing(world, career, e.kind);
    let before = pulse(world, career, e);
    let outcome = run_meeting(world, career, e, topic, DELEGATED());
    let after = pulse(world, career, e);
    let mut follow_up = Vec::new();
    let mut streak_effects = absent_again(world, career, e, who, &name, &mut follow_up);
    if e.kind == Kind::BoardMeeting && super::facilities::has_proposals(career) {
        follow_up.push("Facility plans are still waiting (Club > Facilities).".into());
    }
    if e.kind == Kind::ClubMeeting && injured(world, career).len() >= 3 {
        follow_up.push("Several players are injured: the Medical centre has the details.".into());
    }
    let present: Vec<String> = e.invitees.iter().filter(|w| Some(**w) != who).map(|w| talk::name(world, career, *w)).collect();
    let report = Report {
        chair: name.clone(),
        chair_role: role,
        present,
        topic: topic.label().to_string(),
        points,
        outcome: outcome.clone(),
        effects: {
            let mut v = effects(&before, &after);
            v.append(&mut streak_effects);
            v
        },
        follow_up,
        held: true,
    };
    career.message(&name, &format!("Report: {} ({})", e.title(), talk::day_text(e.date)), report.text());
    let short = format!("{name} held it for you. {outcome}");
    finish(career, e.id, Status::Done, short);
    if let Some(x) = career.agenda.entries.iter_mut().find(|x| x.id == e.id) {
        x.report = Some(report.clone());
    }
    report
}

/// Nobody held the meeting: the people who came are put out, and the
/// player hears about it.
fn missed(world: &World, career: &mut Career, e: &Entry, why: &str) -> Report {
    for w in &e.invitees {
        relations::adjust(career, *w, Who::User, -3, -2, 0);
    }
    let present: Vec<String> = e.invitees.iter().map(|w| talk::name(world, career, *w)).collect();
    let mut follow_up =
        vec!["Turn on \"held for me\" for this meeting (Home > Your day > Meetings, or the Routine tab) and someone will run it when you can't.".to_string()];
    if e.kind == Kind::BoardMeeting {
        follow_up.push("The board will expect an explanation.".into());
    }
    let mut effects = vec!["the people who came think less of you".to_string()];
    effects.append(&mut absent_again(world, career, e, None, "", &mut follow_up));
    let report = Report {
        chair: String::new(),
        chair_role: String::new(),
        present,
        topic: String::new(),
        points: vec![format!("{why} Nobody was asked to run it, so the people there waited and then went back to work.")],
        outcome: "Nothing was decided.".into(),
        effects,
        follow_up,
        held: false,
    };
    career.message("Diary", &format!("Missed: {} ({})", e.title(), talk::day_text(e.date)), report.text());
    finish(career, e.id, Status::Missed, format!("{why} The people who came are not impressed."));
    if let Some(x) = career.agenda.entries.iter_mut().find(|x| x.id == e.id) {
        x.report = Some(report.clone());
    }
    report
}

/// The player lets someone else hold a meeting (before it starts, or when
/// it is under way but not opened). Returns the report.
pub fn hand_over(world: &mut World, career: &mut Career, id: u32) -> Result<Report, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    let e = career.agenda.entries.iter().find(|e| e.id == id).cloned().ok_or("No such meeting.")?;
    if e.status != Status::Planned || !e.kind.meeting() {
        return Err("That meeting is not on.".into());
    }
    if e.date != career.date {
        return Err("Only today's meetings can be handed over now. For later ones, tick \"held for me\".".into());
    }
    if e.conv.is_some_and(|c| career.talk.conversations.iter().any(|x| x.id == c && x.open)) {
        return Err("You are in this meeting. End it or walk out first.".into());
    }
    Ok(delegated(world, career, &e))
}

/// The player skips a meeting under way or about to start: it is missed.
pub fn skip(world: &World, career: &mut Career, id: u32) -> Result<Report, String> {
    if !active(career) {
        return Err("Only club seats keep a diary.".into());
    }
    let e = career.agenda.entries.iter().find(|e| e.id == id).cloned().ok_or("No such meeting.")?;
    if e.status != Status::Planned || !e.kind.meeting() {
        return Err("That meeting is not on.".into());
    }
    if let Some(c) = e.conv.filter(|c| career.talk.conversations.iter().any(|x| x.id == *c && x.open)) {
        talk::chat::walk_out(world, career, c)?;
        return Ok(Report { outcome: "You walked out before the end.".into(), held: false, ..Report::default() });
    }
    Ok(missed(world, career, &e, "You chose not to go."))
}

// ------------------------------------------------------------ view

#[derive(Debug, Clone, Serialize)]
pub struct PersonHere {
    pub who: Who,
    pub name: String,
    pub role: String,
    /// Concise role without repeating the club name (e.g. "Centre-back", "Physio").
    pub short_role: String,
    /// Sub-zone / category header inside the current location.
    pub group: String,
    /// Deterministic ordering for groups.
    pub group_order: u8,
    /// What they are currently doing (e.g. "Treatment with the physio", "Out with teammates").
    pub doing: String,
    pub injured: bool,
    pub walk_in: bool,
    pub spoken: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlaceInfo {
    pub place: Place,
    pub title: &'static str,
    pub blurb: &'static str,
    pub people: usize,
    /// Minutes to get there from where the player is.
    pub minutes: u16,
    /// In the town the player is in now (else in the home town).
    pub here_town: bool,
    /// True for event-driven rooms (boardroom, press room, stadium).
    pub situational: bool,
    /// Active or upcoming event here today (e.g. "Board meeting (14:00)").
    pub active_event: Option<String>,
    /// Helpful status when empty (e.g. "Opens at 08:30", "Only active for pressers & matchdays").
    pub status_hint: Option<String>,
    /// If there is an unplayed match today, minutes to reach the match stadium from this place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minutes_to_match_stadium: Option<u16>,
}

/// Summary of today's unplayed match for the top bar and proactive matchday guardrails.
#[derive(Debug, Clone, Serialize)]
pub struct TodayMatchInfo {
    pub fixture_id: u32,
    pub opponent: String,
    /// Actual kick-off time in minutes after midnight (e.g. 750 = 12:30).
    pub kickoff_minute: u16,
    /// Formatted kick-off time ("12:30").
    pub kickoff: String,
    /// Matchday arrival time (kick-off minus 60m, e.g. 690 = 11:30).
    pub arrival_minute: u16,
    /// Formatted arrival time ("11:30").
    pub arrival: String,
    /// Town where today's match is played.
    pub venue_town: String,
    pub away: bool,
    /// Travel minutes to reach today's match stadium from the player's current location.
    pub travel_to_stadium: u16,
    /// True if currently at today's match stadium in the match venue town.
    pub at_stadium: bool,
    /// True if the player manages the club (presence penalties apply).
    pub manages: bool,
}

/// A club the player could visit, with the journey from here.
#[derive(Debug, Clone, Serialize)]
pub struct Destination {
    pub club_id: Id,
    pub name: String,
    pub town: String,
    pub nation: String,
    pub km: u32,
    pub minutes: u16,
    pub mode: Mode,
}

/// A live or upcoming match at another ground that the player can travel to scout.
#[derive(Debug, Clone, Serialize)]
pub struct ScoutMatch {
    pub fixture_id: u32,
    pub date: Date,
    pub home_id: Id,
    pub away_id: Id,
    pub home_name: String,
    pub away_name: String,
    pub competition: String,
    pub town: String,
    pub km: u32,
    pub minutes: u16,
    pub mode: Mode,
    pub kickoff: String,
    pub today: bool,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntryView {
    #[serde(flatten)]
    pub entry: Entry,
    pub title: String,
    pub place: Place,
    pub invitee_names: Vec<String>,
    pub topics: Vec<(Topic, &'static str, &'static str)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KindInfo {
    pub kind: Kind,
    pub title: &'static str,
    pub place: Place,
    pub meeting: bool,
    pub notice: i64,
}

/// One active First Team squad schedule hour shown in the manager's personal planner.
#[derive(Debug, Clone, Serialize)]
pub struct SquadHourItem {
    pub minute: u16,
    pub title: &'static str,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DayCell {
    pub date: Date,
    /// Morning, afternoon, evening: the entry, or "match", or nothing.
    pub slots: Vec<Option<String>>,
    pub entry_ids: Vec<Option<u32>>,
    pub matchday: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub md_tag: Option<String>,
    pub rest_day: bool,
    pub squad_hours: Vec<SquadHourItem>,
    pub planned: bool,
    pub venue: String,
    pub venue_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_kickoff: Option<u16>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgendaView {
    pub active: bool,
    pub now: Now,
    pub places: Vec<PlaceInfo>,
    pub here: Vec<PersonHere>,
    /// Expected first-team squad players not currently at this venue (e.g. on leave, international duty, academy, or errand).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_here: Vec<PersonHere>,
    pub today: Vec<EntryView>,
    pub upcoming: Vec<EntryView>,
    pub recent: Vec<EntryView>,
    /// The next 14 days in three slots.
    pub week: Vec<DayCell>,
    pub routines: Vec<Routine>,
    pub kinds: Vec<KindInfo>,
    pub visit_factor: f32,
    pub visits_fortnight: usize,
    pub visit_warning: Option<String>,
    pub crisis: Option<String>,
    pub words: Vec<(Word, &'static str)>,
    /// "09:40".
    pub clock: String,
    /// The town the player is in, and the club's home town.
    pub town: String,
    pub home_town: String,
    /// Next today: (time, title).
    pub coming_up: Option<(String, String)>,
    /// Where the player will wake up tomorrow, if not at home.
    pub tonight: Option<String>,
    /// Talks face to face and meetings under way: going somewhere else
    /// walks out of them. (conversation id, who or what)
    pub in_person: Vec<(u32, String)>,
    /// The trip home from another town, when one is due today.
    pub trip_home: Option<TripHomeView>,
    /// A meeting under way now.
    pub ongoing: Option<Ongoing>,
    /// Every routine with what the routine screen needs to explain it.
    pub routine_cards: Vec<RoutineCard>,
    pub presets: Vec<(Preset, &'static str, &'static str)>,
    /// Where the day starts: legacy place field plus the structured day-start mode & tomorrow preview.
    pub start_place: Option<Place>,
    pub start_default: Place,
    pub start_places: Vec<Place>,
    pub day_start: DayStart,
    pub next_day_start: DayStartPreview,
    /// If the player is currently at another club's ground on a matchday, the live match they can scout.
    pub scout_match_here: Option<ScoutMatch>,
    /// True if the player already watched `scout_match_here` today.
    pub scouted_today: bool,
    /// Today's unplayed club match, if any, for live status and matchday guardrails.
    pub match_today: Option<TodayMatchInfo>,
    /// True when the player can watch training/youth session at their current location.
    pub can_watch: bool,
    /// Significant VIPs currently on site today (triggers assistant toast/banner & phone alert).
    pub vip_arrivals: Vec<VipArrival>,
    /// Whether routine diary/meeting reminders are sent to the Inbox Deadlines list.
    pub inbox_reminders: bool,
}

/// One routine, explained.
#[derive(Debug, Clone, Serialize)]
pub struct RoutineCard {
    pub routine: Routine,
    pub title: &'static str,
    pub category: RoutineCategory,
    pub place: Place,
    pub meeting: bool,
    /// What it is for.
    pub blurb: &'static str,
    /// Allowed cadence keys for this routine's chips.
    pub allowed_cadences: Vec<&'static str>,
    /// Supports Always / Big games & crises / Delegate attendance policy.
    pub supports_attendance: bool,
    /// Supports auto-trimming during congested 2-match weeks.
    pub supports_auto_trim: bool,
    /// Supports automatic weekly upgrade while a transfer window is open.
    pub supports_window_boost: bool,
    /// True when the transfer window boost is actively elevating this routine right now.
    pub window_boost_active: bool,
    /// Note when congested-week auto-trim is active on this routine.
    pub trimmed_note: Option<String>,
    /// What a delegate could raise.
    pub topics: Vec<(Topic, &'static str, &'static str)>,
    /// Who holds it when the player does not.
    pub chair: Option<String>,
    /// The next ones booked: "Mon 16 Nov, 10:00".
    pub next: Vec<String>,
    /// One sentence: "Every Monday morning at the training ground. ..."
    pub summary: String,
}

fn when_text(d: Date, minute: u16) -> String {
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    format!("{} {}, {}", DAYS[usize::from(d.weekday().min(6))], talk::day_text(d), clock(minute))
}

pub fn routine_title(r: &Routine) -> &'static str {
    match r.key.as_str() {
        "press_pre_match" => "Pre-match press conference",
        "press_tunnel" => "Tunnel interview",
        "press_milestones" => "Milestone & seasonal press",
        "staff_weekly" => "Weekly staff meeting",
        "staff_pre_match" => "Pre-match staff briefing",
        "staff_post_match" => "Post-match staff debrief",
        "staff_recruitment" => "Recruitment meeting",
        "staff_academy" => "Academy & youth pathway",
        "squad_weekly" => "Weekly squad check-in",
        "squad_game_plan" => "Opponent scouting & game plan",
        "squad_post_review" => "Post-match video review",
        "squad_leadership" => "Leadership group check-in",
        "board_monthly" => "Monthly board meeting",
        "training_daily" => "Training ground attendance",
        _ => r.kind.title(),
    }
}

fn routine_category(r: &Routine) -> RoutineCategory {
    match r.key.as_str() {
        "press_pre_match" | "press_tunnel" | "press_milestones" => RoutineCategory::Press,
        "staff_weekly" | "staff_pre_match" | "staff_post_match" | "staff_recruitment" | "staff_academy" => RoutineCategory::Staff,
        "squad_weekly" | "squad_game_plan" | "squad_post_review" | "squad_leadership" => RoutineCategory::Squad,
        "board_monthly" => RoutineCategory::Board,
        "training_daily" => RoutineCategory::Training,
        _ => match r.kind {
            Kind::PressConference | Kind::MediaSpot => RoutineCategory::Press,
            Kind::ClubMeeting | Kind::Academy => RoutineCategory::Staff,
            Kind::TeamMeeting => RoutineCategory::Squad,
            Kind::BoardMeeting => RoutineCategory::Board,
            _ => RoutineCategory::Training,
        },
    }
}

fn routine_allowed_cadences(r: &Routine) -> Vec<&'static str> {
    match r.key.as_str() {
        "press_pre_match" => vec!["pre_match"],
        "press_tunnel" => vec!["match_day"],
        "press_milestones" => vec!["milestones"],
        "staff_weekly" => vec!["weekly", "fortnightly"],
        "staff_pre_match" => vec!["pre_match"],
        "staff_post_match" => vec!["post_match"],
        "staff_recruitment" => vec!["twice_monthly", "monthly", "weekly"],
        "staff_academy" => vec!["monthly", "fortnightly"],
        "squad_weekly" => vec!["weekly_if_quiet", "weekly", "fortnightly"],
        "squad_game_plan" => vec!["match_prep", "pre_match"],
        "squad_post_review" => vec!["post_match_review", "post_match"],
        "squad_leadership" => vec!["fortnightly", "weekly", "monthly"],
        "board_monthly" => vec!["monthly"],
        "training_daily" => vec!["weekly", "fortnightly"],
        _ => vec!["weekly", "fortnightly", "monthly", "pre_match"],
    }
}

fn routine_blurb_for(r: &Routine) -> &'static str {
    match r.key.as_str() {
        "press_pre_match" => "Pre-match media briefing (-1MD). Moves to the away ground automatically on European or overnight trips; post-match press follows your attendance rule.",
        "press_tunnel" => "Quick 1-2 question matchday broadcast hit in the tunnel. Defaults to big games, derbies, cups and televised top-flight clashes.",
        "press_milestones" => "Event-triggered pressers for new appointment / season launch, end-of-season review, marquee signings, deadline day and cup finals.",
        "staff_weekly" => "Coaches, physios and analysts review training workload, jadedness and squad health. Auto-trimmed in congested 2-match weeks.",
        "staff_pre_match" => "Selection, medical clearance, red-zone fatigue checks and set-piece sign-off on -1MD morning.",
        "staff_post_match" => "Post-match debrief on +1MD morning covering knocks, recovery groups and non-starter top-up plans.",
        "staff_recruitment" => "Scouting assignments, shortlist and targets (once or twice a month; automatically upgrades to weekly while a transfer window is open).",
        "staff_academy" => "Monthly pathway review with youth coaches to spot U21/U18 prospects ready for first-team training or loans.",
        "squad_weekly" => "Fallback dressing-room check-in: only booked if no other squad meeting took place in the past 7 days.",
        "squad_game_plan" => "Opponent scouting & tactical game plan on -2MD (slides to -1MD in tight turnarounds so press & travel stay clear).",
        "squad_post_review" => "Post-match video review on +1MD afternoon to reinforce lessons and cohesion; merges into next-match prep in congested weeks.",
        "squad_leadership" => "Low-risk pulse check with the captain and senior leaders without risking a full-squad reaction.",
        "board_monthly" => "Monthly progress, confidence, finances, facility plans and transfer-window / seasonal vision alignment.",
        "training_daily" => "Your daily routine follows the First Team Squad Schedule by default. Excused club duties let your assistant cover cleanly; unexcused absences lower session efficiency.",
        _ => match r.kind {
            Kind::TeamMeeting => "The squad and the coaches: lift the mood, set targets, clear the air.",
            Kind::ClubMeeting => "The staff: training and fitness, the scouts' work, the injury list.",
            Kind::BoardMeeting => "The owner and the board: league position, money and plans.",
            Kind::PressConference => "Reporters before a game. What is said ends up in the papers.",
            Kind::Training => "Watch (or take) a training session at the training ground.",
            Kind::Academy => "Look in on the youth teams at the academy.",
            _ => "",
        },
    }
}

fn routine_summary(r: &Routine, chair: Option<&str>, window_active: bool) -> String {
    const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    if !r.on {
        return "Off. Nothing is booked.".into();
    }
    let slot = r.slot.title().to_lowercase();
    let when = match r.cadence {
        Cadence::Weekly { weekday } => format!("Every {} {slot}", WEEKDAYS[usize::from(weekday.min(6))]),
        Cadence::WeeklyIfQuiet { weekday } => format!("{} {slot}, only if no squad meeting occurred in the past 7 days", WEEKDAYS[usize::from(weekday.min(6))]),
        Cadence::Fortnightly { weekday } => format!("Every other {} {slot}", WEEKDAYS[usize::from(weekday.min(6))]),
        Cadence::Monthly => format!("Once a month, on the first free weekday, in the {slot}"),
        Cadence::TwiceMonthly => format!("Twice a month (1st and 3rd free weekday), in the {slot}"),
        Cadence::PreMatch => format!("The day before each match (-1MD), in the {slot}"),
        Cadence::MatchPrep => format!("Two days before each match (-2MD, or -1MD if tight), in the {slot}"),
        Cadence::PostMatch => format!("The day after each match (+1MD), in the {slot}"),
        Cadence::PostMatchReview => format!("The day after each match (+1MD) in the {slot} (merges into prep when congested)"),
        Cadence::MatchDay => "On matchday in the stadium tunnel".to_string(),
        Cadence::Milestones => "Triggered automatically at season launch, deadline day, marquee signings, finals and season end".to_string(),
    };
    let mut extras = Vec::new();
    if r.window_boost {
        if window_active {
            extras.push("Boosted to weekly right now (transfer window open).");
        } else {
            extras.push("Auto-boosts to weekly during open transfer windows.");
        }
    }
    if r.auto_trim {
        extras.push("Auto-trimmed during congested 2-match weeks.");
    }
    let attendance_note = match r.attendance {
        Attendance::Always => None,
        Attendance::BigGames => Some("Stops only for big matches, derbies, cups or crises; routine ones are auto-covered."),
        Attendance::Delegate => Some("Always delegated to your assistant with a report."),
    };
    if let Some(a) = attendance_note {
        extras.push(a);
    }
    let cover = match (r.kind.meeting(), r.auto, chair) {
        (false, _, _) => "Continue stops before it and takes you there.".to_string(),
        (true, true, Some(c)) => format!("If you don't attend, {c} handles it and sends a report."),
        (true, true, None) => "If you don't attend, someone handles it and sends a report.".to_string(),
        (true, false, _) => "You run it yourself; skip it and it is missed.".to_string(),
    };
    let tail = if extras.is_empty() { cover } else { format!("{} {cover}", extras.join(" ")) };
    format!("{when} at the {}. {tail}", r.kind.place().title().to_lowercase())
}

fn routine_cards(world: &World, career: &Career) -> Vec<RoutineCard> {
    let window_active = super::market::window_closes(career.date).is_some();
    let congested_now = is_congested_week(career, career.date.add_days(2));
    career
        .agenda
        .routines
        .iter()
        .map(|r| {
            let chair_name = r.kind.meeting().then(|| chair(world, career, r.kind).0);
            let next = career
                .agenda
                .entries
                .iter()
                .filter(|e| {
                    e.routine
                        && e.status == Status::Planned
                        && e.date >= career.date
                        && (e.routine_key.as_deref() == Some(r.key.as_str()) || (e.routine_key.is_none() && e.kind == r.kind))
                })
                .take(3)
                .map(|e| when_text(e.date, e.start()))
                .collect();
            let supports_attendance = matches!(r.key.as_str(), "press_pre_match" | "press_tunnel" | "press_milestones") || r.kind == Kind::PressConference;
            let supports_auto_trim = matches!(
                r.key.as_str(),
                "staff_weekly" | "staff_recruitment" | "staff_academy" | "squad_weekly" | "squad_post_review" | "squad_leadership"
            );
            let supports_window_boost = r.key == "staff_recruitment";
            let trimmed_note = if r.on && r.auto_trim && congested_now {
                Some("Congested week ahead — auto-trimmed to protect prep & recovery.".into())
            } else {
                None
            };
            let card_place = match r.key.as_str() {
                "staff_academy" => Place::Academy,
                "press_tunnel" => Place::Stadium,
                _ => r.kind.place(),
            };
            RoutineCard {
                routine: r.clone(),
                title: routine_title(r),
                category: routine_category(r),
                place: card_place,
                meeting: r.kind.meeting(),
                blurb: routine_blurb_for(r),
                allowed_cadences: routine_allowed_cadences(r),
                supports_attendance,
                supports_auto_trim,
                supports_window_boost,
                window_boost_active: supports_window_boost && r.window_boost && window_active,
                trimmed_note,
                topics: r
                    .kind
                    .topics(career.seat)
                    .into_iter()
                    .filter(|t| *t != Topic::AskFunds && *t != Topic::FacePress && *t != Topic::TunnelWord)
                    .map(|t| (t, t.label(), t.tip()))
                    .collect(),
                summary: routine_summary(r, chair_name.as_deref(), window_active),
                chair: chair_name,
                next,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct TripHomeView {
    /// When the player sets off, "21:00".
    pub leave: String,
    pub minutes: u16,
    pub from: String,
}

fn entry_view(world: &World, career: &Career, e: &Entry) -> EntryView {
    EntryView {
        entry: e.clone(),
        title: e.title(),
        place: e.place(),
        invitee_names: e.invitees.iter().take(40).map(|w| talk::name(world, career, *w)).collect(),
        topics: e.kind.topics(career.seat).into_iter().map(|t| (t, t.label(), t.tip())).collect(),
    }
}

fn pos_rank(p: crate::model::Position) -> u8 {
    use crate::model::Position::*;
    match p {
        GK => 0,
        LB => 1,
        CB => 2,
        RB => 3,
        DM => 4,
        CM => 5,
        LW => 6,
        AM => 7,
        RW => 8,
        ST => 9,
    }
}

fn pos_label(p: crate::model::Position) -> &'static str {
    use crate::model::Position::*;
    match p {
        GK => "Goalkeeper",
        LB => "Left-back",
        CB => "Centre-back",
        RB => "Right-back",
        DM => "Defensive midfielder",
        CM => "Central midfielder",
        LW => "Left winger",
        AM => "Attacking midfielder",
        RW => "Right winger",
        ST => "Striker",
    }
}

pub(crate) fn short_role_of(world: &World, career: &Career, w: Who) -> String {
    let my_club = career.club_id;
    match w {
        Who::Player(id) => world
            .player(id)
            .map(|p| {
                let pos = pos_label(p.position);
                if p.club_id == Some(my_club) {
                    if p.squad == SquadRole::Youth { format!("{pos} · Youth") } else { pos.to_string() }
                } else {
                    let cname = p.club_id.and_then(|c| world.club(c)).map(|c| c.name.as_str()).unwrap_or("free agent");
                    format!("{pos} · {cname}")
                }
            })
            .unwrap_or_else(|| "Player".into()),
        Who::Staff(id) => world
            .staff
            .iter()
            .find(|s| s.id == id)
            .map(|s| {
                let t = s.role.title();
                if s.club_id == Some(my_club) {
                    t.to_string()
                } else {
                    let cname = s.club_id.and_then(|c| world.club(c)).map(|c| c.name.as_str()).unwrap_or("unattached");
                    format!("{t} · {cname}")
                }
            })
            .unwrap_or_else(|| "Staff".into()),
        Who::Owner(id) => {
            if world.club(my_club).is_some_and(|c| c.owner_id == id) {
                "Club owner".into()
            } else {
                let cname = world.clubs.iter().find(|c| c.owner_id == id).map(|c| c.name.as_str()).unwrap_or("club");
                format!("Owner · {cname}")
            }
        }
        Who::Journalist(id) => world
            .journalists
            .iter()
            .find(|j| j.id == id)
            .map(|j| {
                let outlet = world.media_outlets.iter().find(|o| o.id == j.outlet_id).map(|o| o.name.as_str()).unwrap_or("Press");
                format!("Journalist · {outlet}")
            })
            .unwrap_or_else(|| "Journalist".into()),
        Who::Agent(_) => "Player agent".into(),
        Who::Referee(_) => "Referee".into(),
        Who::Guardian(_) => "Parent / guardian".into(),
        Who::User => career.seat.title().to_string(),
    }
}

fn person_here_row(
    world: &World,
    career: &Career,
    at: Place,
    minute: u16,
    walk_ins: &[Who],
    others: &[super::city::around::Out],
    cache: &crate::talk::whereabouts::WhereaboutsCache<'_>,
    w: Who,
) -> (u8, u8, PersonHere) {
    // Somebody from another club who is out in the same town.
    let other = others.iter().find(|o| o.who == w);
    let is_walk = walk_ins.contains(&w);
    let is_summoned = career
        .talk
        .summons
        .get(&w.key())
        .is_some_and(|s| s.date == career.date && s.place == at && minute < s.until);
    let wb = crate::talk::whereabouts::whereabouts_cached(world, career, w, minute, cache);
    let doing = if is_walk && !is_summoned {
        "Waiting to speak with you".to_string()
    } else if let Some(ref x) = wb {
        x.doing.clone()
    } else if let Some(o) = other {
        o.doing.to_string()
    } else if at == Place::Stadium {
        "At the ground".to_string()
    } else if at == Place::Hotel {
        "At the team hotel".to_string()
    } else {
        "Here".to_string()
    };
    let injured = matches!(w, Who::Player(id) if career.players.get(&id).is_some_and(|s| s.injury_days > 0));
    let sub_rank = match w {
        Who::Player(id) => world.player(id).map(|p| pos_rank(p.position)).unwrap_or(50),
        Who::Staff(id) => match world.staff_member(id).map(|s| s.role) {
            Some(StaffRole::Manager) => 0,
            Some(StaffRole::AssistantManager) => 1,
            Some(StaffRole::DirectorOfFootball | StaffRole::ChiefExecutive) => 2,
            Some(StaffRole::TechnicalDirector | StaffRole::FinanceDirector) => 3,
            Some(StaffRole::CommercialDirector | StaffRole::HeadOfYouthDevelopment | StaffRole::ChiefScout) => 4,
            Some(StaffRole::HeadPhysio | StaffRole::HeadOfSportsScience | StaffRole::HeadPerformanceAnalyst) => 5,
            _ => 10,
        },
        Who::Owner(_) => 0,
        _ => 20,
    };

    let (group, group_order): (&'static str, u8) = if is_walk || is_summoned {
        let label = if at == Place::Town { "Meeting you" } else { "Waiting for you" };
        (label, 0)
    } else {
        match at {
            Place::TrainingGround => match w {
                Who::Owner(_) | Who::Journalist(_) | Who::Agent(_) => ("Visitors at the training ground", 0),
                Who::Staff(id) => match world.staff.iter().find(|s| s.id == id).map(|s| s.role) {
                    Some(
                        StaffRole::DirectorOfFootball
                        | StaffRole::TechnicalDirector
                        | StaffRole::Analyst
                        | StaffRole::HeadPerformanceAnalyst,
                    ) => ("Manager's office & analysis", 1),
                    Some(
                        StaffRole::Physio
                        | StaffRole::HeadPhysio
                        | StaffRole::FitnessCoach
                        | StaffRole::SportsScientist
                        | StaffRole::HeadOfSportsScience,
                    ) => ("Medical & gym", 3),
                    _ => ("Coaching staff", 2),
                },
                Who::Player(_) => {
                    let low = doing.to_lowercase();
                    if injured || low.contains("gym") || low.contains("recovery") || low.contains("physio") {
                        ("Medical & gym", 3)
                    } else {
                        ("First-team squad · Pitches", 4)
                    }
                }
                _ => ("Others", 5),
            },
            Place::Office => match w {
                Who::Owner(_) => ("Owner & executives", 1),
                Who::Staff(id) => match world.staff.iter().find(|s| s.id == id).map(|s| s.role) {
                    Some(r) if r.is_board() || matches!(r, StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector) => ("Owner & executives", 1),
                    _ => ("Recruitment & analysis", 2),
                },
                Who::Journalist(_) | Who::Agent(_) => ("Visitors & media", 3),
                _ => ("Others", 4),
            },
            Place::Academy => match w {
                Who::Staff(_) => ("Academy staff", 1),
                Who::Player(_) => ("Youth squad", 2),
                _ => ("Visitors", 0),
            },
            Place::Town if other.is_some() => ("People from other clubs", 3),
            Place::Town => match w {
                Who::Player(_) => ("Players out in town", 1),
                Who::Staff(_) | Who::Owner(_) => ("Staff & executives", 2),
                Who::Journalist(_) | Who::Agent(_) => ("Media & agents", 4),
                _ => ("Around town", 5),
            },
            Place::Boardroom => match w {
                Who::Owner(_) | Who::Staff(_) => ("Board & executives", 1),
                _ => ("Visitors", 2),
            },
            Place::PressRoom => ("Media & press", 1),
            Place::Stadium | Place::Hotel => match w {
                Who::Owner(_) => ("Directors' box", 1),
                Who::Journalist(_) => ("Press box", 2),
                Who::Staff(id) => {
                    if world.staff.iter().find(|s| s.id == id).is_some_and(|s| s.club_id == Some(career.club_id)) {
                        ("Coaching staff", 2)
                    } else {
                        ("Directors' box", 1)
                    }
                }
                Who::Player(_) => ("Squad", 3),
                _ => ("Visitors", 4),
            },
            Place::Home => ("At home", 1),
        }
    };

    let row = PersonHere {
        who: w,
        name: talk::name(world, career, w),
        role: talk::role_text(world, career, w),
        short_role: short_role_of(world, career, w),
        group: group.to_string(),
        group_order,
        doing,
        injured,
        walk_in: is_walk || is_summoned,
        spoken: career.agenda.met_today.contains(&w.key()),
    };
    (group_order, sub_rank, row)
}

fn place_status(world: &World, career: &Career, p: Place, people: usize, away: Option<&Spot>, minute: u16) -> (Option<String>, Option<String>) {
    let today = career.date;
    let weekend = today.weekday() >= 5;
    if let Some(a) = away {
        if p == Place::Stadium {
            if let Some(fx) = match_today(career, today).filter(|f| venue(world, career, f).town == a.town) {
                let ko = fx.ko();
                let arrive = ko.saturating_sub(120);
                let hint = if people == 0 && fx.result.is_none() && minute < arrive {
                    Some(format!("Squad arrives around {}", clock(arrive)))
                } else {
                    None
                };
                return (Some(format!("Matchday · KO {}", clock(ko))), hint);
            }
            if let Some(c) = a.club {
                if let Some(fx) = other_club_match_today(career, c) {
                    let opp = world.club(fx.away).map(|x| x.name.as_str()).unwrap_or("visitors");
                    return (Some(format!("Live match vs {opp} ({})", clock(fx.ko()))), None);
                }
            }
            return (None, Some("Away club ground".into()));
        }
        if p == Place::Town && people == 0 {
            return (None, Some("Open the city map to go somewhere".into()));
        }
        if p == Place::Hotel {
            if people == 0 && away_squad_place(world, career, a, minute) == Some(Place::Stadium) {
                return (None, Some("Squad is at the stadium".into()));
            }
            if people > 0 {
                return (None, Some("Squad base for the away trip".into()));
            }
        }
        return (None, None);
    }

    let next_entry_at = |kinds: &[Kind]| -> Option<String> {
        career
            .agenda
            .entries
            .iter()
            .filter(|e| e.date == today && e.status == Status::Planned && kinds.contains(&e.kind))
            .min_by_key(|e| e.start())
            .map(|e| format!("{} at {}", e.kind.title(), clock(e.start())))
    };

    match p {
        Place::Boardroom => {
            let active_ev = crate::talk::whereabouts::boardroom_open(career, today, minute)
                .or_else(|| next_entry_at(&[Kind::BoardMeeting]));
            let hint = if people == 0 && active_ev.is_none() {
                Some("Only active for board meetings & matchdays".into())
            } else {
                None
            };
            (active_ev, hint)
        }
        Place::PressRoom => {
            let active_ev = crate::talk::whereabouts::press_room_open(world, career, today, minute)
                .or_else(|| next_entry_at(&[Kind::PressConference, Kind::MediaSpot]));
            let hint = if people == 0 && active_ev.is_none() {
                Some("Only active for pressers & matchdays".into())
            } else {
                None
            };
            (active_ev, hint)
        }
        Place::Stadium => {
            if let Some(fx) = match_today(career, today) {
                (Some(format!("Matchday · KO {}", clock(fx.ko()))), None)
            } else {
                (None, Some("Matchday venue".into()))
            }
        }
        Place::Office => {
            let active_ev = next_entry_at(&[Kind::ClubMeeting]);
            let hint = if people == 0 {
                if weekend {
                    Some("Closed for the weekend".into())
                } else if minute < crate::talk::life_tune::clock::OFFICE_IN() {
                    Some(format!("Opens at {}", clock(crate::talk::life_tune::clock::OFFICE_IN())))
                } else {
                    Some("Closed for the evening".into())
                }
            } else {
                None
            };
            (active_ev, hint)
        }
        Place::TrainingGround => {
            let active_ev = next_entry_at(&[Kind::TeamMeeting, Kind::Training]);
            let tg_start = career.training.daily_blocks.morning_start;
            let hint = if people == 0 {
                if minute < tg_start {
                    Some(format!("Training starts at {}", clock(tg_start)))
                } else {
                    Some("Finished for the day".into())
                }
            } else {
                None
            };
            (active_ev, hint)
        }
        Place::Academy => {
            let active_ev = next_entry_at(&[Kind::Academy]);
            let hint = if people == 0 { Some("Quiet for the day".into()) } else { None };
            (active_ev, hint)
        }
        Place::Town => {
            let active_ev = next_entry_at(&[Kind::ClubEvent, Kind::Appointment]);
            let hint = if people == 0 {
                Some("Open the city map to go somewhere".into())
            } else {
                None
            };
            (active_ev, hint)
        }
        Place::Home => (None, Some("Rest, unwind or make private calls".into())),
        Place::Hotel => (None, None),
    }
}

fn scout_match_from_fixture(world: &World, career: &Career, fx: &super::Fixture, here: &Spot, next_opp: Option<Id>) -> Option<ScoutMatch> {
    let home = world.club(fx.home)?;
    let away = world.club(fx.away)?;
    let spot = travel::club_spot(world, fx.home);
    let j = travel::journey(here, &spot);
    let comp = world
        .competitions
        .iter()
        .find(|c| c.id == fx.competition_id)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "Fixture".into());
    let mut tags = Vec::new();
    let is_today = fx.date == career.date;
    if is_today {
        tags.push("Today".into());
    }
    if next_opp.is_some_and(|o| o == fx.home || o == fx.away) {
        tags.push("Next opponent".into());
    }
    let has_shortlist = career.market.shortlist.iter().any(|&pid| {
        world.player(pid).is_some_and(|p| p.club_id == Some(fx.home) || p.club_id == Some(fx.away))
    });
    if has_shortlist {
        tags.push("Shortlist target".into());
    }
    let has_loanee = [fx.home, fx.away].iter().any(|&cid| {
        world
            .squad(cid)
            .any(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == career.club_id))
    });
    if has_loanee {
        tags.push("Loanee".into());
    }
    Some(ScoutMatch {
        fixture_id: fx.id,
        date: fx.date,
        home_id: fx.home,
        away_id: fx.away,
        home_name: home.name.clone(),
        away_name: away.name.clone(),
        competition: comp,
        town: home.town.clone(),
        km: j.km,
        minutes: j.minutes,
        mode: j.mode,
        kickoff: clock(fx.ko()),
        today: is_today,
        tags,
    })
}

/// Live or upcoming matches at other grounds over the next 7 days that the player can scout.
pub fn scout_matches(world: &World, career: &Career) -> Vec<ScoutMatch> {
    let here = town(world, career);
    let today = career.date;
    let until = today.add_days(7);
    let next_opp = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.date > today && f.result.is_none() && (f.home == career.club_id || f.away == career.club_id))
        .min_by_key(|f| f.date)
        .map(|f| if f.home == career.club_id { f.away } else { f.home });
    let mut list: Vec<ScoutMatch> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.date >= today && f.date <= until && f.result.is_none() && !f.neutral && f.home != career.club_id && f.away != career.club_id)
        .filter_map(|f| scout_match_from_fixture(world, career, f, &here, next_opp))
        .collect();
    list.sort_by_key(|m| {
        let interesting = m.tags.iter().any(|t| t != "Today");
        (!m.today, !interesting, m.date, m.minutes, m.home_name.clone())
    });
    list.truncate(40);
    list
}

/// Club staff, senior players, relevant agents and beat reporters who can be invited
/// to meet face-to-face at the player's current location (excluding people already here).
pub fn summon_candidates(world: &World, career: &Career) -> Vec<Candidate> {
    if !active(career) {
        return vec![];
    }
    let club = career.club_id;
    // Nobody from the club can drop into a town far away.
    if now(career).away.is_some_and(|a| place(career) == Place::Town && !super::city::at_home(world, career, &a)) {
        return vec![];
    }
    let already = present(world, career);
    let mut list: Vec<Who> = Vec::new();
    for s in world.club_staff(club) {
        if (career.seat.manager && s.role == StaffRole::Manager) || s.role == StaffRole::NationalCoach {
            continue;
        }
        list.push(Who::Staff(s.id));
    }
    for s in world.club_board(club) {
        let w = Who::Staff(s.id);
        if !list.contains(&w) {
            list.push(w);
        }
    }
    for p in world.squad(club).filter(|p| p.squad == SquadRole::Senior || career.academy.with_first_team.contains(&p.id)) {
        list.push(Who::Player(p.id));
    }
    for jid in crate::talk::whereabouts::club_press_pack(world, career) {
        list.push(Who::Journalist(jid));
    }
    for aid in crate::talk::whereabouts::relevant_agents(world, career).into_iter().take(12) {
        list.push(Who::Agent(aid));
    }
    list.into_iter()
        .filter(|w| !already.contains(w) && crate::talk::whereabouts::can_summon(world, career, *w).is_ok())
        .map(|who| Candidate {
            who,
            name: talk::name(world, career, who),
            role: short_role_of(world, career, who),
            default: false,
        })
        .collect()
}

/// Whether `who` appearing at `place` warrants a VIP arrival notification.
fn is_significant_vip(world: &World, career: &Career, who: Who, place: Place) -> bool {
    match who {
        Who::Owner(id) => {
            !career.seat.owner
                && world.club(career.club_id).is_some_and(|c| c.owner_id == id)
                && matches!(place, Place::TrainingGround | Place::Office | Place::Academy | Place::Boardroom)
        }
        Who::Staff(id) => {
            matches!(place, Place::TrainingGround | Place::Academy)
                && world.staff.iter().any(|s| {
                    s.id == id
                        && s.club_id == Some(career.club_id)
                        && matches!(
                            s.role,
                            StaffRole::ViceChairman | StaffRole::NonExecutiveDirector | StaffRole::ChiefExecutive
                        )
                })
        }
        Who::Agent(_) => matches!(place, Place::TrainingGround | Place::Office),
        _ => false,
    }
}

/// Scans club campus venues for newly arrived significant VIPs (owner, visiting board members, agents),
/// records each arrival once per day/venue, and sends a KickChat phone heads-up from club staff.
fn check_vip_arrivals(world: &World, career: &mut Career) {
    if !active(career) {
        return;
    }
    let n = now(career);
    if n.away.is_some() {
        return;
    }
    let venues = [Place::TrainingGround, Place::Office, Place::Academy, Place::Boardroom];
    let mut found: Vec<(Who, Place, String)> = Vec::new();
    {
        let cache = crate::talk::whereabouts::WhereaboutsCache::new(world, career, n.minute);
        for place in venues {
            for who in people_at_cached(world, career, place, &cache) {
                if is_significant_vip(world, career, who, place) {
                    let doing = crate::talk::whereabouts::whereabouts_cached(world, career, who, n.minute, &cache)
                        .map(|wb| wb.doing)
                        .unwrap_or_else(|| "Visiting the club".to_string());
                    found.push((who, place, doing));
                }
            }
        }
    }
    for (who, place, doing) in found {
        let id = format!("{}|{}@{}", career.date, who.key(), place.key());
        if career.agenda.vip_notified.contains(&id) {
            continue;
        }
        career.agenda.vip_notified.push(id.clone());
        let person_name = crate::talk::name(world, career, who);
        let person_role = crate::talk::role_text(world, career, who);
        let same_place = n.place == place;
        let (phone_sender, phone_sender_who) = crate::talk::phone::push_vip_arrival_message(
            world,
            career,
            who,
            &person_name,
            &person_role,
            place,
            &doing,
            n.minute,
            same_place,
        );
        let headline = if doing.trim().is_empty() {
            format!("{person_name} ({person_role}) has arrived {}.", place.at_phrase())
        } else {
            format!("{person_name} ({person_role}) has arrived {} — {doing}.", place.at_phrase())
        };
        career.agenda.vip_alerts.push(VipArrival {
            id,
            who,
            name: person_name,
            role: person_role,
            place,
            place_title: place.title().to_string(),
            doing,
            minute: n.minute,
            clock: clock(n.minute),
            same_place,
            headline,
            phone_sender,
            phone_sender_who: Some(phone_sender_who),
        });
    }
}

/// Returns true when `career.agenda` is already initialized and refreshed for `career.date`,
/// allowing read-only HUD queries under a shared `RwLock::read` lock without mutating state.
pub fn hud_ready(career: &Career) -> bool {
    if !active(career) {
        return true;
    }
    career.agenda.ready && career.agenda.now.as_ref().is_some_and(|n| n.date == career.date)
}

/// Initializes routines, today's agenda state, and VIP arrival checks once (e.g. on save load)
/// so subsequent HUD queries can run strictly under shared read locks.
pub fn ensure_today(world: &World, career: &mut Career) {
    if active(career) {
        fill_routines(world, career);
        refresh(career);
        check_vip_arrivals(world, career);
    }
}

/// Full agenda view (includes the full-season diary `week` grid, `upcoming` list, and room presence).
pub fn view(world: &World, career: &mut Career) -> AgendaView {
    ensure_today(world, career);
    view_inner(world, career, true)
}

/// Lightweight HUD agenda view for the top bar, location bar, and Continue button.
/// Skips the 370-day `week` grid, 300-entry `upcoming` list, room rosters, and routine cards.
pub fn view_hud(world: &World, career: &mut Career) -> AgendaView {
    ensure_today(world, career);
    view_inner(world, career, false)
}

/// Read-only lightweight HUD agenda view (caller verifies `hud_ready(career)` first).
pub fn view_hud_read(world: &World, career: &Career) -> AgendaView {
    view_inner(world, career, false)
}

fn view_inner(world: &World, career: &Career, include_calendar: bool) -> AgendaView {
    let on = active(career);
    let n = now(career);
    let today = career.date;
    let wb_cache = crate::talk::whereabouts::WhereaboutsCache::new(world, career, n.minute);
    let mut people_by_place: HashMap<Place, Vec<Who>> = HashMap::new();
    fn cached_people<'a>(
        map: &'a mut HashMap<Place, Vec<Who>>,
        world: &World,
        career: &Career,
        p: Place,
        wb_cache: &crate::talk::whereabouts::WhereaboutsCache<'_>,
    ) -> &'a [Who] {
        map.entry(p).or_insert_with(|| people_at_cached(world, career, p, wb_cache)).as_slice()
    }
    let here = if on && include_calendar {
        let walk_ins = crate::talk::initiative::walk_ins(career);
        let others = if n.place == Place::Town { super::city::others_out(world, career) } else { vec![] };
        let mut rows: Vec<(u8, u8, PersonHere)> = cached_people(&mut people_by_place, world, career, n.place, &wb_cache)
            .iter()
            .copied()
            .map(|w| person_here_row(world, career, n.place, n.minute, &walk_ins, &others, &wb_cache, w))
            .collect();
        rows.sort_by(|a, b| (a.0, a.1, &a.2.name).cmp(&(b.0, b.1, &b.2.name)));
        rows.into_iter().map(|(_, _, r)| r).collect()
    } else {
        vec![]
    };
    let not_here = if on && include_calendar && n.away.is_none() && n.place == Place::TrainingGround {
        let club = career.club_id;
        let here_players: std::collections::BTreeSet<Id> = here
            .iter()
            .filter_map(|r| match r.who {
                Who::Player(id) => Some(id),
                _ => None,
            })
            .collect();
        let any_player_here = !here_players.is_empty();
        let senior_tactic = career.clubs.get(&club).map(|state| &state.tactic);
        let mut rows: Vec<(u8, PersonHere)> = Vec::new();
        for p in &wb_cache.club_players {
            if here_players.contains(&p.id) {
                continue;
            }
            let expected_first_team = p.squad != SquadRole::Youth
                || career.academy.with_first_team.contains(&p.id)
                || senior_tactic.is_some_and(|t| t.lineup.contains(&Some(p.id)) || t.bench.contains(&p.id));
            if !expected_first_team {
                continue;
            }
            let w = Who::Player(p.id);
            let wb = crate::talk::whereabouts::whereabouts_cached(world, career, w, n.minute, &wb_cache);
            let on_leave = crate::talk::comms::on_leave(career, p.id);
            let on_intl = career
                .intl
                .away
                .get(&p.id)
                .is_some_and(|(from, until, _)| today >= *from && today <= *until);
            let at_other_venue = wb.as_ref().and_then(|x| x.at).is_some_and(|pl| pl != Place::TrainingGround);
            if !any_player_here && !on_leave && !on_intl && !at_other_venue {
                continue;
            }
            let doing = wb.map(|x| x.doing).unwrap_or_else(|| "Away from the training ground".to_string());
            let injured = career.players.get(&p.id).is_some_and(|s| s.injury_days > 0);
            rows.push((
                pos_rank(p.position),
                PersonHere {
                    who: w,
                    name: talk::name(world, career, w),
                    role: talk::role_text(world, career, w),
                    short_role: short_role_of(world, career, w),
                    group: "Not on site".to_string(),
                    group_order: 9,
                    doing,
                    injured,
                    walk_in: false,
                    spoken: career.agenda.met_today.contains(&w.key()),
                },
            ));
        }
        rows.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
        rows.into_iter().map(|(_, r)| r).collect()
    } else {
        vec![]
    };
    let today_fixture = if on {
        match_today(career, today)
            .filter(|f| f.result.is_none() && career.agenda.at_match != Some(f.id))
            .cloned()
    } else {
        None
    };
    let home_spot = home(world, career);
    let match_venue_spot = today_fixture.as_ref().map(|f| venue(world, career, f));
    let travel_from_to_match = |from_spot: &Spot, from_place: Place| -> Option<u16> {
        let mv = match_venue_spot.as_ref()?;
        let j = travel::journey(from_spot, mv);
        if j.mode == Mode::Local && from_spot.town == mv.town {
            Some(local_minutes(from_place, Place::Stadium))
        } else {
            Some(j.minutes)
        }
    };
    let mut places: Vec<PlaceInfo> = Vec::new();
    if let Some(a) = n.away.clone() {
        // A neutral ground is not in a town with a map.
        for p in Place::AWAY.into_iter().filter(|p| *p != Place::Town || super::city::town_now(world, career).is_some()) {
            let (minutes, _) = route(world, career, Some(&a), p);
            let people = cached_people(&mut people_by_place, world, career, p, &wb_cache).len();
            let (active_event, status_hint) = place_status(world, career, p, people, Some(&a), n.minute);
            places.push(PlaceInfo {
                place: p,
                title: p.title(),
                blurb: p.blurb(),
                people,
                minutes,
                here_town: true,
                situational: p.situational(),
                active_event,
                status_hint,
                minutes_to_match_stadium: travel_from_to_match(&a, p),
            });
        }
    }
    for p in Place::ALL {
        // Away, "stadium" means the ground in this town: the home one is
        // reached by going back first.
        if n.away.is_some() && Place::AWAY.contains(&p) {
            continue;
        }
        let (minutes, _) = route(world, career, None, p);
        let people = if n.away.is_some() { 0 } else { cached_people(&mut people_by_place, world, career, p, &wb_cache).len() };
        let (active_event, status_hint) = if n.away.is_some() {
            (None, None)
        } else {
            place_status(world, career, p, people, None, n.minute)
        };
        places.push(PlaceInfo {
            place: p,
            title: p.title(),
            blurb: p.blurb(),
            people,
            minutes,
            here_town: n.away.is_none(),
            situational: p.situational(),
            active_event,
            status_hint,
            minutes_to_match_stadium: travel_from_to_match(&home_spot, p),
        });
    }
    let mut planned: Vec<&Entry> = career.agenda.entries.iter().collect();
    planned.sort_by_key(|e| (e.date, e.start()));
    let today_list = planned.iter().filter(|e| e.date == today && e.status != Status::Cancelled).map(|e| entry_view(world, career, e)).collect();
    let upcoming = if include_calendar {
        planned.iter().filter(|e| e.date > today && e.status == Status::Planned).take(300).map(|e| entry_view(world, career, e)).collect()
    } else {
        vec![]
    };
    let recent = planned.iter().rev().filter(|e| e.date < today && e.status != Status::Cancelled).take(15).map(|e| entry_view(world, career, e)).collect();
    let week = if include_calendar {
        let season_end = super::training::season_end_date(career);
        let season_span = today.days_until(season_end).clamp(13, 370);
        let day_index = super::training::DayPlanIndex::new(career);
        let mut planned_by_slot: HashMap<(Date, Slot), &Entry> = HashMap::new();
        for e in &career.agenda.entries {
            if e.status == Status::Planned {
                planned_by_slot.entry((e.date, e.slot)).or_insert(e);
            }
        }
        (0..=season_span)
            .map(|d| {
                let date = today.add_days(d);
                let matchday = day_index.has_match_on(date);
                let mut slots = Vec::with_capacity(Slot::ALL.len());
                let mut ids = Vec::with_capacity(Slot::ALL.len());
                for s in Slot::ALL {
                    let e = planned_by_slot.get(&(date, s)).copied();
                    if matchday && s != Slot::Morning {
                        slots.push(Some("Match".to_string()));
                        ids.push(None);
                    } else {
                        slots.push(e.map(|e| e.kind.title().to_string()));
                        ids.push(e.map(|e| e.id));
                    }
                }
                let plan = super::training::day_plan_indexed(world, career, date, &day_index);
                let match_label = plan.match_today.as_ref().map(|opp| {
                    if plan.match_away {
                        format!("@ {opp}")
                    } else {
                        format!("v {opp}")
                    }
                });
                let match_kickoff = plan.match_kickoff;
                let planned = plan.planned;
                let venue = plan.venue.clone();
                let venue_key = plan.venue_key.clone();
                let (md_tag, rest_day, squad_hours) = if career.seat.manager {
                    let items: Vec<SquadHourItem> = if plan.planned {
                        plan.hourly
                            .iter()
                            .enumerate()
                            .filter_map(|(idx, s)| {
                                if idx >= super::training::HOUR_STARTS.len()
                                    || matches!(s, super::training::Session::Rest | super::training::Session::FreeEasy)
                                {
                                    return None;
                                }
                                let kind = match s {
                                    super::training::Session::Recovery => "recovery",
                                    super::training::Session::PostMatchReview
                                    | super::training::Session::GamePlanMeeting
                                    | super::training::Session::SquadMeeting => "team_meeting",
                                    super::training::Session::StaffBriefing => "club_meeting",
                                    _ => "training",
                                };
                                let detail = plan
                                    .hourly_changed
                                    .iter()
                                    .find(|(ci, _)| *ci == idx)
                                    .map(|(_, why)| why.clone());
                                Some(SquadHourItem {
                                    minute: super::training::HOUR_STARTS[idx],
                                    title: s.name(),
                                    kind,
                                    detail,
                                })
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    (plan.md_tag, plan.rest_day, items)
                } else {
                    (plan.md_tag, false, Vec::new())
                };
                DayCell {
                    date,
                    slots,
                    entry_ids: ids,
                    matchday,
                    md_tag,
                    rest_day,
                    squad_hours,
                    planned,
                    venue,
                    venue_key,
                    match_label,
                    match_kickoff,
                }
            })
            .collect()
    } else {
        vec![]
    };
    let visits_fortnight = visits_in(career, 14);
    let visit_warning = if career.seat.manager {
        None
    } else if visits_fortnight >= TOO_OFTEN() {
        Some("You have been at training a lot. Another visit now will annoy the manager.".into())
    } else if visit_factor(career) < 0.5 {
        Some("Your visits are losing their effect. Give it a little time.".into())
    } else {
        None
    };
    let scout_match_here = if on && n.place == Place::Stadium {
        n.away.as_ref().and_then(|a| a.club).and_then(|host| {
            let fx = other_club_match_today(career, host)?;
            let next_opp = career
                .season
                .fixtures
                .iter()
                .filter(|f| f.date > today && f.result.is_none() && (f.home == career.club_id || f.away == career.club_id))
                .min_by_key(|f| f.date)
                .map(|f| if f.home == career.club_id { f.away } else { f.home });
            scout_match_from_fixture(world, career, fx, &town(world, career), next_opp)
        })
    } else {
        None
    };
    let scouted_today = scout_match_here.as_ref().is_some_and(|m| career.agenda.at_match == Some(m.fixture_id));
    let match_today_info = today_fixture.as_ref().map(|f| {
        let opp_id = if f.home == career.club_id { f.away } else { f.home };
        let opponent = world.club(opp_id).map(|c| c.name.clone()).unwrap_or_else(|| "today's opponents".into());
        let ko = f.ko();
        let arrival_minute = ko.saturating_sub(60);
        let v = match_venue_spot.clone().unwrap_or_else(|| venue(world, career, f));
        let here_spot = n.away.as_ref().unwrap_or(&home_spot);
        let at_stadium = n.place == Place::Stadium && here_spot.town == v.town;
        let travel_to_stadium = if at_stadium {
            0
        } else {
            travel_from_to_match(here_spot, n.place).unwrap_or(0)
        };
        TodayMatchInfo {
            fixture_id: f.id,
            opponent,
            kickoff_minute: ko,
            kickoff: clock(ko),
            arrival_minute,
            arrival: clock(arrival_minute),
            venue_town: v.town,
            away: f.home != career.club_id,
            travel_to_stadium,
            at_stadium,
            manages: career.manages(career.club_id),
        }
    });
    let can_watch_here = n.away.is_none()
        && (n.place == Place::Academy || (n.place == Place::TrainingGround && !career.seat.manager));
    let vip_arrivals: Vec<VipArrival> = if on && n.away.is_none() {
        career
            .agenda
            .vip_alerts
            .iter()
            .filter(|a| cached_people(&mut people_by_place, world, career, a.place, &wb_cache).contains(&a.who))
            .map(|a| {
                let mut cloned = a.clone();
                cloned.same_place = a.place == n.place;
                cloned
            })
            .collect()
    } else {
        vec![]
    };
    AgendaView {
        active: on,
        now: n,
        places,
        here,
        not_here,
        today: today_list,
        upcoming,
        recent,
        week,
        routines: career.agenda.routines.clone(),
        kinds: Kind::ALL.iter().map(|&k| KindInfo { kind: k, title: k.title(), place: k.place(), meeting: k.meeting(), notice: k.notice() }).collect(),
        visit_factor: visit_factor(career),
        visits_fortnight,
        visit_warning,
        crisis: crisis(world, career),
        words: Word::ALL.iter().map(|w| (*w, w.label())).collect(),
        clock: clock(now(career).minute),
        town: town(world, career).town,
        home_town: home(world, career).town,
        coming_up: if on { coming_up(world, career) } else { None },
        tonight: career.agenda.overnight.as_ref().map(|s| s.town.clone()),
        in_person: talk::chat::open_in_person(career),
        trip_home: if on {
            home_trip(world, career).map(|(leave, minutes)| TripHomeView { leave: clock(leave), minutes, from: town(world, career).town })
        } else {
            None
        },
        ongoing: ongoing(world, career),
        routine_cards: if on && include_calendar { routine_cards(world, career) } else { vec![] },
        presets: if include_calendar { Preset::ALL.iter().map(|p| (*p, p.label(), p.tip())).collect() } else { vec![] },
        start_place: career.agenda.start_place,
        start_default: start_default(career),
        start_places: START_PLACES.to_vec(),
        day_start: day_start_setting(career),
        next_day_start: resolve_day_start(career, today.add_days(1), career.agenda.overnight.is_some() || career.agenda.trip_home.stay),
        scout_match_here,
        scouted_today,
        match_today: match_today_info,
        can_watch: can_watch_here,
        vip_arrivals,
        inbox_reminders: career.agenda.inbox_reminders,
    }
}

/// Clubs the player could visit, nearest first.
pub fn destinations(world: &World, career: &Career) -> Vec<Destination> {
    let here = town(world, career);
    let mut v: Vec<Destination> = world
        .clubs
        .iter()
        .filter(|c| c.id != career.club_id)
        .map(|c| {
            let spot = travel::club_spot(world, c.id);
            let j = travel::journey(&here, &spot);
            Destination { club_id: c.id, name: c.name.clone(), town: c.town.clone(), nation: spot.nation, km: j.km, minutes: j.minutes, mode: j.mode }
        })
        .collect();
    v.sort_by_key(|d| (d.minutes, d.name.clone()));
    v
}

/// Calendar events for the planner's entries.
pub(crate) fn calendar_entries(career: &Career, from: Date, to: Date) -> Vec<(Date, String, String, bool)> {
    career
        .agenda
        .entries
        .iter()
        .filter(|e| e.date >= from && e.date <= to && matches!(e.status, Status::Planned | Status::Done))
        .map(|e| {
            let when = if e.minute.is_some() { clock(e.start()) } else { e.slot.title().to_string() };
            let mut detail = format!("{when}, {}", e.place().title().to_lowercase());
            if e.urgent {
                detail.push_str(", urgent");
            }
            if e.auto && e.status == Status::Planned {
                detail.push_str(", held for you unless you take it");
            }
            let title = if e.kind == Kind::PressConference {
                if e.fixture.is_some() {
                    "Post-match press conference".to_string()
                } else {
                    "Pre-match press conference".to_string()
                }
            } else {
                e.kind.title().to_string()
            };
            (e.date, title, detail, e.kind.meeting())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{advance, new_career, Seat, Stop};
    use crate::Pack;

    fn setup(seat: Seat, seed: u64) -> (Pack, World, Career) {
        let pack = Pack::england();
        let mut world = crate::generate(&pack, seed);
        let club = world.competitions.iter().find(|c| c.tier == Some(2)).unwrap().club_ids[0];
        let career = new_career(&mut world, club, seat).unwrap();
        (pack, world, career)
    }

    // Starting the manager's day does not bring the squad in early.
    fn start_training(career: &mut Career) {
        set_minute(career, career.training.daily_blocks.morning_start);
    }

    /// Continue, past the reminders it shows first.
    fn go_on(world: &mut World, career: &mut Career, pack: &Pack) -> Step {
        loop {
            match next(world, career, pack) {
                Step::Upcoming(_) => continue,
                s => return s,
            }
        }
    }

    /// A day without a match, at least `ahead` days from now.
    fn free_day(career: &Career, ahead: i64) -> Date {
        let mut d = career.date.add_days(ahead);
        while plays(career, d) || d.weekday() >= 5 {
            d = d.add_days(1);
        }
        d
    }

    #[test]
    fn owner_visits_lose_their_effect() {
        let (_, mut world, mut career) = setup(Seat::club(true, false), 21);
        assert!((visit_factor(&career) - 1.0).abs() < 1e-6);
        go(&world, &mut career, Place::TrainingGround).unwrap();
        if plays(&career, career.date) {
            career.date = career.date.add_days(1);
        }
        let first = attend(&mut world, &mut career).unwrap();
        assert!(first.contains("100%"), "{first}");
        assert!(visit_factor(&career) < 0.6);
        // Three more on the next days: the last one annoys the manager.
        let manager = manager_staff(&world, &career).unwrap();
        let before = relations::get(&world, &career, Who::Staff(manager), Who::User).trust;
        for _ in 0..3 {
            career.date = career.date.add_days(1);
            while plays(&career, career.date) {
                career.date = career.date.add_days(1);
            }
            go(&world, &mut career, Place::TrainingGround).unwrap();
            attend(&mut world, &mut career).unwrap();
        }
        let after = relations::get(&world, &career, Who::Staff(manager), Who::User).trust;
        assert!(after < before + 6, "trust {before} -> {after}");
        assert!(visits_in(&career, 14) >= 4);
    }

    #[test]
    fn booking_rules_and_urgent_meetings() {
        let (_, world, mut career) = setup(Seat::club(true, false), 22);
        let soon = free_day(&career, 1);
        let b = |date, urgent| Booking {
            kind: Kind::BoardMeeting,
            date,
            slot: Slot::Morning,
            invitees: None,
            urgent,
            auto: false,
            club: None,
            minute: None,
            now: false,
        };
        let err = book(&world, &mut career, b(soon, false)).unwrap_err();
        assert!(err.contains("notice"), "{err}");
        book(&world, &mut career, b(soon, true)).unwrap();
        // The slot is now taken.
        assert!(book(&world, &mut career, b(soon, true)).is_err());
        let s = suggest(&career, Kind::BoardMeeting, false, 3);
        assert_eq!(s.len(), 3);
        assert!(s.iter().all(|(d, _)| career.date.days_until(*d) >= 7 && d.weekday() < 5));
    }

    #[test]
    fn routines_are_booked_and_held_for_the_manager() {
        let (pack, mut world, mut career) = setup(Seat::club(false, true), 23);
        let v = view(&world, &mut career);
        assert!(v.upcoming.iter().any(|e| e.entry.kind == Kind::TeamMeeting && e.entry.routine));
        assert_eq!(v.now.place, Place::TrainingGround, "a manager's day starts at the training ground");
        go(&world, &mut career, Place::Office).unwrap();
        start_training(&mut career);
        go(&world, &mut career, Place::TrainingGround).unwrap();
        let v = view(&world, &mut career);
        assert!(v.here.iter().any(|p| matches!(p.who, Who::Player(_))));
        for _ in 0..3 {
            if let Stop::MatchDay { .. } = advance(&mut world, &mut career, &pack) {
                crate::career::play_match(&mut world, &mut career, &pack, false).unwrap();
            }
        }
        assert!(career.agenda.entries.iter().any(|e| e.routine && e.status == Status::Done), "a routine meeting was held for the player");
    }

    /// Books a team meeting held for the manager on a free day, and moves
    /// the career to that morning.
    fn auto_meeting_day(seed: u64) -> (Pack, World, Career, u32) {
        let (pack, world, mut career) = setup(Seat::club(false, true), seed);
        career.extra.preseason.auto = false;
        apply_preset(&world, &mut career, Preset::Off).unwrap();
        let day = free_day(&career, 3);
        let id = book(
            &world,
            &mut career,
            Booking {
                kind: Kind::TeamMeeting,
                date: day,
                slot: Slot::Morning,
                invitees: None,
                urgent: false,
                auto: true,
                club: None,
                minute: None,
                now: false,
            },
        )
        .unwrap();
        (pack, world, career, id)
    }

    #[test]
    fn meetings_held_for_you_are_announced_and_reported() {
        let (pack, mut world, mut career, id) = auto_meeting_day(41);
        let day = career.agenda.entries.iter().find(|e| e.id == id).unwrap().date;
        // The evening before, a reminder lands in the inbox.
        while career.date < day {
            let before = career.inbox.len();
            if career.date.add_days(1) == day {
                career.agenda.now = None;
                end_of_day(&mut world, &mut career);
                assert!(career.inbox[before..].iter().any(|m| m.subject.starts_with("Tomorrow")), "warned the day before");
            }
            career.date = career.date.add_days(1);
        }
        career.agenda.now = None;
        // Continue stops before it, even though it is held for the player.
        let s = next(&mut world, &mut career, &pack);
        let Step::Upcoming(up) = s else { panic!("expected a reminder, got {s:?}") };
        assert_eq!(up.entry, Some(id));
        assert!(up.auto && up.chair.is_some());
        // Handing it over runs it now and writes a report.
        let inbox = career.inbox.len();
        let r = hand_over(&mut world, &mut career, id).unwrap();
        assert!(r.held && !r.chair.is_empty() && !r.points.is_empty() && !r.outcome.is_empty(), "{r:?}");
        let e = career.agenda.entries.iter().find(|e| e.id == id).unwrap();
        assert_eq!(e.status, Status::Done);
        assert!(e.report.is_some());
        assert!(career.inbox[inbox..].iter().any(|m| m.subject.starts_with("Report") && m.body.contains("Chaired by")));
    }

    #[test]
    fn a_skipped_auto_meeting_is_still_reported() {
        let (_, mut world, mut career, id) = auto_meeting_day(42);
        let day = career.agenda.entries.iter().find(|e| e.id == id).unwrap().date;
        career.date = day;
        career.agenda.now = None;
        let inbox = career.inbox.len();
        end_of_day(&mut world, &mut career);
        let e = career.agenda.entries.iter().find(|e| e.id == id).unwrap();
        assert_eq!(e.status, Status::Done);
        assert!(e.report.as_ref().is_some_and(|r| r.held));
        assert!(career.inbox[inbox..].iter().any(|m| m.subject.starts_with("Report")));
    }

    #[test]
    fn continue_waits_while_a_meeting_is_under_way() {
        let (pack, mut world, mut career, id) = auto_meeting_day(43);
        career.date = career.agenda.entries.iter().find(|e| e.id == id).unwrap().date;
        career.agenda.now = None;
        let s = go_on(&mut world, &mut career, &pack);
        assert!(matches!(s, Step::Event { hold: true, entry: Some(e), .. } if e == id), "{s:?}");
        // Continue again without going in: it stops and says what is on.
        for _ in 0..2 {
            let s = next(&mut world, &mut career, &pack);
            let Step::InProgress(o) = s else { panic!("expected the meeting in progress, got {s:?}") };
            assert_eq!(o.entry, id);
            assert!(ongoing(&world, &career).is_some());
        }
        // Skipping it: missed, with a note of what happened.
        let r = skip(&world, &mut career, id).unwrap();
        assert!(!r.held && !r.points.is_empty());
        assert!(ongoing(&world, &career).is_none());
        assert_eq!(career.agenda.entries.iter().find(|e| e.id == id).unwrap().status, Status::Missed);
    }

    #[test]
    fn routines_are_easy_to_set() {
        let (_, world, mut career) = setup(Seat::club(false, true), 44);
        let v = view(&world, &mut career);
        assert_eq!(v.routine_cards.len(), manager_default_routines().len(), "every manager routine has a card");
        assert!(v.routine_cards.iter().all(|c| !c.summary.is_empty()));
        // A fortnightly squad check-in on Thursdays: two weeks apart.
        let mut r = career.agenda.routines.iter().find(|r| r.key == "squad_weekly").cloned().unwrap();
        r.cadence = Cadence::Fortnightly { weekday: 3 };
        r.on = true;
        r.auto_trim = false;
        r.topic = Some(Topic::SetTargets);
        set_routine_kind(&world, &mut career, r.clone()).unwrap();
        let days: Vec<Date> = career
            .agenda
            .entries
            .iter()
            .filter(|e| e.routine && e.routine_key.as_deref() == Some("squad_weekly") && e.status == Status::Planned)
            .map(|e| e.date)
            .collect();
        assert!(!days.is_empty());
        assert!(days.iter().all(|d| d.weekday() == 3));
        for w in days.windows(2) {
            assert_eq!(w[0].days_until(w[1]), 14);
        }
        // A topic the meeting cannot have is refused.
        r.topic = Some(Topic::AskFunds);
        assert!(set_routine_kind(&world, &mut career, r).is_err());
        // Presets switch everything at once.
        apply_preset(&world, &mut career, Preset::Off).unwrap();
        assert!(career.agenda.routines.iter().all(|r| !r.on));
        assert!(!career.agenda.entries.iter().any(|e| e.routine && e.status == Status::Planned && e.kind != Kind::Travel && e.date > career.date));
        apply_preset(&world, &mut career, Preset::HandsOn).unwrap();
        assert!(career.agenda.routines.iter().filter(|r| r.on).all(|r| !r.auto));
    }

    #[test]
    fn a_meeting_stops_the_game_and_can_be_held() {
        let (pack, mut world, mut career) = setup(Seat::club(true, false), 24);
        // No pre-season friendlies, which would stop the game first.
        career.extra.preseason.auto = false;
        let day = free_day(&career, 8);
        let id = book(
            &world,
            &mut career,
            Booking {
                kind: Kind::BoardMeeting,
                date: day,
                slot: Slot::Morning,
                invitees: None,
                urgent: false,
                auto: false,
                club: None,
                minute: None,
                now: false,
            },
        )
        .unwrap();
        // The owner stops only at season's end otherwise, so the meeting is what stops him.
        let stop = advance(&mut world, &mut career, &pack);
        assert_eq!(stop, Stop::Week { date: day });
        let held = hold(&mut world, &mut career, id, Topic::Progress).unwrap();
        assert!(!held.text.is_empty());
        assert_eq!(place(&career), Place::Boardroom);
        assert_eq!(now(&career).minute, 11 * 60);
        let e = career.agenda.entries.iter().find(|e| e.id == id).unwrap();
        assert_eq!(e.status, Status::Done);
    }

    #[test]
    fn a_word_in_person_needs_the_person_there() {
        let (_, world, mut career) = setup(Seat::club(true, false), 25);
        let p = squad_ids(&world, &career)[0];
        go(&world, &mut career, Place::Boardroom).unwrap();
        assert!(have_a_word(&world, &mut career, Who::Player(p), Word::Encourage).is_err());
        start_training(&mut career);
        go(&world, &mut career, Place::TrainingGround).unwrap();
        assert!(face_to_face(&world, &career, Who::Player(p)));
        let before = career.talk.mood(p);
        have_a_word(&world, &mut career, Who::Player(p), Word::Encourage).unwrap();
        assert!(career.talk.mood(p) > before);
        assert!(have_a_word(&world, &mut career, Who::Player(p), Word::Encourage).is_err(), "once a day");
        let s = setting(&world, &career, Who::Player(p));
        assert_eq!(s.place, Place::TrainingGround);
        assert!(s.face_to_face);
    }

    #[test]
    fn a_day_starts_at_the_office_and_continue_walks_through_it() {
        let (pack, mut world, mut career) = setup(Seat::club(true, false), 26);
        let day = free_day(&career, 1);
        while career.date < day {
            career.date = career.date.add_days(1);
        }
        let v = view(&world, &mut career);
        assert_eq!(v.now.place, Place::Office);
        assert_eq!(v.now.minute, DEFAULT_START_MINUTE);
        book(
            &world,
            &mut career,
            Booking { kind: Kind::Training, date: day, slot: Slot::Morning, invitees: None, urgent: false, auto: false, club: None, minute: None, now: false },
        )
        .unwrap();
        // Continue first says what is coming up, and only then goes.
        match next(&mut world, &mut career, &pack) {
            Step::Upcoming(u) => {
                assert_eq!(u.starts, "10:00");
                assert_eq!(u.place, Place::TrainingGround);
            }
            s => panic!("expected a reminder, got {s:?}"),
        }
        assert_eq!(place(&career), Place::Office, "a reminder does not move the player");
        // The training visit: the drive takes time and the visit takes one training block.
        match next(&mut world, &mut career, &pack) {
            Step::Event { text, .. } => assert!(text.contains("10:00"), "{text}"),
            s => panic!("expected the visit, got {s:?}"),
        }
        assert_eq!(place(&career), Place::TrainingGround);
        assert_eq!(now(&career).minute, 10 * 60 + Kind::Training.minutes());
        // Then nothing more: on to tomorrow, at the office at nine.
        match next(&mut world, &mut career, &pack) {
            Step::Day { .. } => {}
            s => panic!("expected the next day, got {s:?}"),
        }
        assert_eq!(career.date, day.add_days(1));
        let n = now(&career);
        assert_eq!((n.place, n.minute, n.away.is_none()), (Place::Office, DEFAULT_START_MINUTE, true));
    }

    #[test]
    fn moving_takes_time_and_far_trips_go_the_night_before() {
        let (pack, mut world, mut career) = setup(Seat::club(true, false), 27);
        // No pre-season friendlies: a match day would hold the diary up.
        career.extra.preseason.auto = false;
        let base_min = now(&career).minute;
        go(&world, &mut career, Place::TrainingGround).unwrap();
        assert_eq!(now(&career).minute, base_min + 20);
        go(&world, &mut career, Place::Academy).unwrap();
        assert_eq!(now(&career).minute, base_min + 25);
        // The furthest club in the country, visited in the morning.
        let far = destinations(&world, &career).into_iter().filter(|d| d.nation == home(&world, &career).nation).next_back().unwrap();
        assert!(far.minutes > 120, "{far:?}");
        let day = free_day(&career, 5);
        book(
            &world,
            &mut career,
            Booking {
                kind: Kind::Trip,
                date: day,
                slot: Slot::Morning,
                invitees: None,
                urgent: false,
                auto: false,
                club: Some(far.club_id),
                minute: None,
                now: false,
            },
        )
        .unwrap();
        let journey = career.agenda.entries.iter().find(|e| e.kind == Kind::Travel && e.date == day.add_days(-1)).expect("travel arranged the night before");
        assert_eq!(journey.club, Some(far.club_id));
        // Play on to the day before and through it: the player sleeps there.
        while career.date < day.add_days(-1) {
            next(&mut world, &mut career, &pack);
        }
        let mut guard = 0;
        while career.date < day && guard < 10 {
            next(&mut world, &mut career, &pack);
            guard += 1;
        }
        let n = now(&career);
        assert_eq!(n.place, Place::Hotel);
        assert_eq!(n.away.as_ref().map(|a| a.town.clone()), Some(far.town.clone()));
        match go_on(&mut world, &mut career, &pack) {
            Step::Event { text, .. } => assert!(text.contains(&far.name), "{text}"),
            s => panic!("expected the visit, got {s:?}"),
        }
        assert!(!present(&world, &career).is_empty(), "their owner and manager are there");
    }

    #[test]
    fn away_games_are_travelled_to_and_managers_stop_for_the_match() {
        let (pack, mut world, mut career) = setup(Seat::club(false, true), 28);
        let user = career.club_id;
        let base = home(&world, &career);
        let f = career
            .season
            .fixtures
            .iter()
            .filter(|f| f.away == user && !f.neutral && f.kind == FixtureKind::League)
            .find(|f| travel::journey(&base, &travel::club_spot(&world, f.home)).minutes > OVERNIGHT)
            .cloned()
            .expect("a long away trip");
        career.date = f.date.add_days(-8);
        fill_routines(&world, &mut career);
        while career.date < f.date {
            match next(&mut world, &mut career, &pack) {
                Step::Match { .. } => {
                    crate::career::play_match(&mut world, &mut career, &pack, false).unwrap();
                }
                Step::Event { hold: true, entry: Some(id), .. } => {
                    let topic = career.agenda.entries.iter().find(|e| e.id == id).unwrap().kind.topics(career.seat)[0];
                    hold(&mut world, &mut career, id, topic).unwrap();
                }
                _ => {}
            }
        }
        let n = now(&career);
        assert_eq!(n.place, Place::Hotel, "slept near the ground");
        let venue_town = travel::club_spot(&world, f.home).town;
        assert_eq!(n.away.as_ref().map(|a| a.town.clone()), Some(venue_town));
        let mut stop = None;
        for _ in 0..6 {
            match next(&mut world, &mut career, &pack) {
                Step::Match { fixture_id } => {
                    stop = Some(fixture_id);
                    break;
                }
                Step::Event { hold: true, entry: Some(id), .. } => {
                    let topic = career.agenda.entries.iter().find(|e| e.id == id).unwrap().kind.topics(career.seat)[0];
                    hold(&mut world, &mut career, id, topic).unwrap();
                }
                _ => {}
            }
        }
        assert_eq!(stop, Some(f.id));
        assert_eq!(place(&career), Place::Stadium);
    }
    fn booking(kind: Kind, date: Date, minute: Option<u16>, urgent: bool, now: bool) -> Booking {
        Booking { kind, date, slot: Slot::Morning, invitees: None, urgent, auto: false, club: None, minute, now }
    }

    #[test]
    fn meetings_have_times_on_the_half_hour() {
        let (_, world, mut career) = setup(Seat::club(false, true), 31);
        let day = free_day(&career, 3);
        let id = book(&world, &mut career, booking(Kind::ClubMeeting, day, Some(10 * 60), false, false)).unwrap();
        let e = career.agenda.entries.iter().find(|e| e.id == id).unwrap();
        assert_eq!((e.start(), e.slot), (10 * 60, Slot::Morning));
        let t = times(&career, day, Kind::TeamMeeting, false);
        assert_eq!(t.first().map(|o| o.clock.as_str()), Some("08:00"));
        assert_eq!(t.last().map(|o| o.clock.as_str()), Some("22:30"));
        let at = |m: u16| t.iter().find(|o| o.minute == m).unwrap().why.clone();
        assert!(at(10 * 60).is_some() && at(10 * 60 + 30).is_some(), "the club meeting takes the hour");
        assert!(at(9 * 60 + 30).is_some(), "an hour from 09:30 runs into it");
        assert!(at(11 * 60).is_none(), "free again at eleven");
        assert!(check_time(&career, day, 7 * 60 + 30, Kind::TeamMeeting, false).is_err());
        assert!(check_time(&career, day, 11 * 60 + 15, Kind::TeamMeeting, false).is_err());
    }

    #[test]
    fn a_meeting_called_now_only_takes_the_people_here() {
        let (_, world, mut career) = setup(Seat::club(false, true), 32);
        let today = career.date;
        go(&world, &mut career, Place::Office).unwrap();
        let err = book(&world, &mut career, booking(Kind::TeamMeeting, today, None, true, true)).unwrap_err();
        assert!(err.contains("Nobody"), "{err}");
        start_training(&mut career);
        go(&world, &mut career, Place::TrainingGround).unwrap();
        let id = book(&world, &mut career, booking(Kind::TeamMeeting, today, None, true, true)).unwrap();
        let e = career.agenda.entries.iter().find(|e| e.id == id).unwrap().clone();
        let here = present(&world, &career);
        assert!(e.invitees.len() >= 2 && e.invitees.iter().all(|w| here.contains(w)));
        assert_eq!(e.place(), Place::TrainingGround);
    }

    #[test]
    fn a_meeting_is_a_conversation_that_takes_an_hour() {
        use crate::talk::chat;
        let (_, mut world, mut career) = setup(Seat::club(false, true), 33);
        start_training(&mut career);
        go(&world, &mut career, Place::TrainingGround).unwrap();
        let start = now(&career).minute;
        let today = career.date;
        let id = book(&world, &mut career, booking(Kind::TeamMeeting, today, None, true, true)).unwrap();
        let conv = open_meeting(&mut world, &mut career, id).unwrap();
        assert_eq!(now(&career).minute, start + MEETING_HALF());
        let c = career.talk.conversations.iter().find(|c| c.id == conv).unwrap().clone();
        let room = c.room.clone().expect("a meeting room");
        assert!(room.members.len() >= 2);
        assert!(c.patience >= 6, "meetings start with double patience");
        assert!(c.turns[0].speaker.is_some(), "replies name who is speaking");
        // Different items can be raised, but none can be repeated.
        let text = raise(&mut world, &mut career, conv, Topic::SetTargets).unwrap();
        assert!(!text.is_empty());
        assert!(raise(&mut world, &mut career, conv, Topic::Rally).is_ok());
        assert!(raise(&mut world, &mut career, conv, Topic::SetTargets).is_err());
        let v = chat::apply(&world, &mut career, conv, "", Some(chat::Approach::Motivate), None).unwrap();
        assert!(v.conv.turns.last().unwrap().speaker.is_some());
        chat::finish(&world, &mut career, conv).unwrap();
        assert_eq!(now(&career).minute, start + 2 * MEETING_HALF());
        let e = career.agenda.entries.iter().find(|e| e.id == id).unwrap();
        assert_eq!(e.status, Status::Done);
    }

    #[test]
    fn talks_face_to_face_take_half_an_hour_and_end_if_you_leave() {
        use crate::talk::chat::{self, Kind as Talk, Opening};
        use crate::talk::comms::{Method, Subject};
        let (_, world, mut career) = setup(Seat::club(false, true), 34);
        start_training(&mut career);
        go(&world, &mut career, Place::TrainingGround).unwrap();
        let ids = squad_ids(&world, &career);
        let open = |m| Opening { method: m, subject: Subject::General, urgent: true, ..Default::default() };
        let t0 = now(&career).minute;
        let a = chat::start_with(&world, &mut career, Talk::Player { player: ids[0] }, open(Method::FaceToFace)).unwrap();
        assert_eq!(now(&career).minute, t0 + CHAT_HALF());
        chat::finish(&world, &mut career, a).unwrap();
        assert_eq!(now(&career).minute, t0 + 2 * CHAT_HALF());
        // Another in person, and a phone call; then the player leaves.
        let b = chat::start_with(&world, &mut career, Talk::Player { player: ids[1] }, open(Method::FaceToFace)).unwrap();
        let c = chat::start_with(&world, &mut career, Talk::Player { player: ids[2] }, open(Method::Phone)).unwrap();
        let before = relations::get(&world, &career, Who::Player(ids[1]), Who::User).trust;
        let t1 = now(&career).minute;
        let msg = go(&world, &mut career, Place::Office).unwrap();
        assert!(msg.contains("walked out"), "{msg}");
        assert_eq!(now(&career).minute, t1 + 20, "walking out does not take the rest of the talk's time");
        let conv = |id| career.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
        assert!(!conv(b).open && conv(b).walked_out);
        assert!(conv(c).open, "a phone call carries on");
        assert!(relations::get(&world, &career, Who::Player(ids[1]), Who::User).trust < before);
    }

    #[test]
    fn the_trip_home_leaves_an_hour_after_the_last_event() {
        let (pack, mut world, mut career) = setup(Seat::club(true, false), 35);
        let near = destinations(&world, &career).into_iter().find(|d| d.minutes >= 30 && d.minutes <= 120).expect("a club nearby");
        visit_club(&world, &mut career, near.club_id).unwrap();
        career.agenda.last_busy = Some(now(&career).minute);
        let busy = now(&career).minute;
        match next(&mut world, &mut career, &pack) {
            Step::Upcoming(u) => {
                assert!(u.home);
                assert_eq!(u.starts, clock(busy + 60));
            }
            s => panic!("expected the trip home, got {s:?}"),
        }
        match next(&mut world, &mut career, &pack) {
            Step::Event { text, .. } => assert!(text.contains("travel home"), "{text}"),
            s => panic!("expected the journey, got {s:?}"),
        }
        let n = now(&career);
        assert_eq!((n.place, n.away.is_none()), (Place::Home, true));
        assert!(n.minute >= busy + 60);
        // Staying instead: the player sleeps there.
        career.date = career.date.add_days(1);
        visit_club(&world, &mut career, near.club_id).unwrap();
        trip_home_choice(&world, &mut career, "stay").unwrap();
        match next(&mut world, &mut career, &pack) {
            Step::Day { .. } => {}
            s => panic!("expected the next day, got {s:?}"),
        }
        assert_eq!(now(&career).place, Place::Hotel);
    }

    #[test]
    fn press_room_and_boardroom_are_event_driven_and_executives_work_in_office() {
        let (_, world, mut career) = setup(Seat::club(false, true), 51);
        apply_preset(&world, &mut career, Preset::Off).unwrap();
        // Pick a quiet weekday with no match today or tomorrow.
        let mut day = free_day(&career, 2);
        while day.weekday() >= 5 || plays(&career, day) || plays(&career, day.add_days(1)) {
            day = day.add_days(1);
        }
        career.date = day;
        career.agenda.now = Some(Now { date: day, slot: Slot::Morning, place: Place::Office, day_over: false, minute: 10 * 60, away: None });

        // Quiet weekday: press room and boardroom are empty; working executives are in the club office.
        assert!(people_at(&world, &career, Place::PressRoom).is_empty(), "press room should be empty without a presser/match/crisis");
        assert!(people_at(&world, &career, Place::Boardroom).is_empty(), "boardroom should be empty without a board meeting/match");
        let office = people_at(&world, &career, Place::Office);
        let has_exec = world
            .club_board(career.club_id)
            .any(|s| matches!(s.role, StaffRole::ChiefExecutive | StaffRole::FinanceDirector | StaffRole::CommercialDirector) && office.contains(&Who::Staff(s.id)));
        if world.club_board(career.club_id).any(|s| matches!(s.role, StaffRole::ChiefExecutive | StaffRole::FinanceDirector | StaffRole::CommercialDirector)) {
            assert!(has_exec, "working executives should sit in the club office on weekdays");
        }

        // Booking a board meeting at 10:30 populates the boardroom.
        book(&world, &mut career, booking(Kind::BoardMeeting, day, Some(10 * 60 + 30), true, false)).unwrap();
        assert!(!people_at(&world, &career, Place::Boardroom).is_empty(), "boardroom should populate around a board meeting");

        // Booking a press conference at 14:00 populates the press room in the afternoon window.
        book(&world, &mut career, booking(Kind::PressConference, day, Some(14 * 60), true, false)).unwrap();
        career.agenda.now.as_mut().unwrap().minute = 13 * 60 + 30;
        assert!(!people_at(&world, &career, Place::PressRoom).is_empty(), "press room should populate around a press conference");
    }

    #[test]
    fn here_with_you_groups_staff_medical_and_players_with_doing_status() {
        let (_, world, mut career) = setup(Seat::club(false, true), 52);
        let day = free_day(&career, 2);
        career.date = day;
        career.agenda.now = Some(Now { date: day, slot: Slot::Morning, place: Place::TrainingGround, day_over: false, minute: 10 * 60, away: None });
        let v = view(&world, &mut career);
        assert!(v.here.iter().any(|p| p.group == "Coaching staff"), "should have Coaching staff group");
        assert!(v.here.iter().any(|p| p.group == "First-team squad · Pitches"), "should have First-team squad · Pitches group");
        assert!(v.here.iter().all(|p| !p.doing.is_empty() && !p.short_role.is_empty()), "every person has doing & short_role");
        assert!(v.places.iter().any(|p| p.place == Place::Town), "Place::Town appears in places");
        assert!(v.places.iter().find(|p| p.place == Place::Boardroom).unwrap().situational);
        assert!(v.places.iter().find(|p| p.place == Place::PressRoom).unwrap().situational);
    }

    #[test]
    fn town_summon_home_unwind_and_live_match_scouting_work() {
        let (_, mut world, mut career) = setup(Seat::club(false, true), 53);
        let day = free_day(&career, 2);
        career.date = day;
        career.agenda.now = Some(Now { date: day, slot: Slot::Afternoon, place: Place::Town, day_over: false, minute: 14 * 60, away: None });

        // Invite someone to meet in town.
        let cands = summon_candidates(&world, &career);
        assert!(!cands.is_empty(), "should have candidates to invite");
        let target = cands[0].who;
        crate::talk::whereabouts::summon(&world, &mut career, target, Place::Town).unwrap();
        let v = view(&world, &mut career);
        let found = v.here.iter().find(|p| p.who == target).expect("summoned person appears in town");
        assert_eq!(found.group, "Meeting you");
        assert!(found.walk_in);

        // Unwind at home wraps up the day.
        go(&world, &mut career, Place::Home).unwrap();
        let msg = attend(&mut world, &mut career).unwrap();
        assert!(msg.contains("home"), "{msg}");
        assert!(now(&career).day_over);

        // Live match scouting at an away club's ground on a matchday.
        let fx = career
            .season
            .fixtures
            .iter()
            .find(|f| f.date > day && !f.neutral && f.home != career.club_id && f.away != career.club_id)
            .cloned()
            .expect("a non-club league fixture");
        career.date = fx.date;
        career.agenda.now = None;
        let matches = scout_matches(&world, &career);
        assert!(matches.iter().any(|m| m.fixture_id == fx.id && m.today), "fixture appears in scout_matches");
        let spot = travel::club_spot(&world, fx.home);
        career.agenda.now = Some(Now { date: fx.date, slot: Slot::Afternoon, place: Place::Stadium, day_over: false, minute: 14 * 60, away: Some(spot) });
        let v = view(&world, &mut career);
        assert!(v.scout_match_here.as_ref().is_some_and(|m| m.fixture_id == fx.id));
        let note = attend(&mut world, &mut career).unwrap();
        assert!(note.contains("directors' box"), "{note}");
        assert!(attend(&mut world, &mut career).is_err(), "cannot scout the same match twice");
    }

    #[test]
    fn away_matchday_squad_does_not_duplicate_between_hotel_and_stadium() {
        let (_, world, mut career) = setup(Seat::club(false, true), 54);
        let user = career.club_id;
        let fx = career
            .season
            .fixtures
            .iter()
            .find(|f| f.away == user && !f.neutral)
            .cloned()
            .expect("an away fixture");
        let spot = venue(&world, &career, &fx);
        let ko = fx.ko();
        career.date = fx.date;

        // Morning before pre-match arrival: squad is at the team hotel, not the stadium.
        career.agenda.now = Some(Now {
            date: fx.date,
            slot: Slot::Morning,
            place: Place::Stadium,
            day_over: false,
            minute: ko.saturating_sub(240),
            away: Some(spot.clone()),
        });
        assert!(people_at(&world, &career, Place::Stadium).is_empty(), "stadium empty before squad arrival");
        assert!(!people_at(&world, &career, Place::Hotel).is_empty(), "squad is at the team hotel in the morning");

        // Pre-match window (within 2h of KO): squad moves to the stadium and leaves the hotel.
        career.agenda.now.as_mut().unwrap().minute = ko.saturating_sub(90);
        assert!(!people_at(&world, &career, Place::Stadium).is_empty(), "squad is at the stadium before KO");
        assert!(people_at(&world, &career, Place::Hotel).is_empty(), "hotel is empty once squad reaches the stadium");
    }

    #[test]
    fn owner_arrival_triggers_vip_alert_and_phone_message_once() {
        let (_, mut world, mut career) = setup(Seat::club(false, true), 61);
        let owner_id = world.club(career.club_id).unwrap().owner_id;
        if let Some(o) = world.owners.iter_mut().find(|o| o.id == owner_id) {
            o.involvement = 95;
            o.interference = 90;
        }
        // Pick a weekday where the owner is present on campus at 10:00.
        for offset in 0..14 {
            let d = career.date.add_days(offset);
            if d.weekday() < 5 && !plays(&career, d) {
                career.date = d;
                career.agenda.now = Some(Now {
                    date: d,
                    slot: Slot::Morning,
                    place: Place::TrainingGround,
                    day_over: false,
                    minute: 10 * 60,
                    away: None,
                });
                let on_site = people_at(&world, &career, Place::TrainingGround).contains(&Who::Owner(owner_id))
                    || people_at(&world, &career, Place::Office).contains(&Who::Owner(owner_id));
                if on_site {
                    let before_msgs: usize = career.talk.phone.threads.iter().map(|t| t.messages.len()).sum();
                    let v1 = view(&world, &mut career);
                    assert!(v1.vip_arrivals.iter().any(|a| a.who == Who::Owner(owner_id)), "owner VIP alert emitted");
                    let after_first: usize = career.talk.phone.threads.iter().map(|t| t.messages.len()).sum();
                    assert!(after_first > before_msgs, "KickChat heads-up message pushed to phone");

                    // Second view call must NOT duplicate the alert or phone message.
                    let v2 = view(&world, &mut career);
                    let after_second: usize = career.talk.phone.threads.iter().map(|t| t.messages.len()).sum();
                    assert_eq!(after_first, after_second, "no duplicate phone message on refresh");
                    assert_eq!(v1.vip_arrivals.len(), v2.vip_arrivals.len());
                    return;
                }
            }
        }
    }

    #[test]
    fn friendly_post_match_press_is_skipped() {
        let (_, world, mut career) = setup(Seat::club(false, true), 91);
        let opp = world.clubs.iter().find(|c| c.id != career.club_id).unwrap().id;
        let fid = 99123;
        career.season.fixtures.push(crate::career::Fixture {
            id: fid,
            competition_id: world.club(career.club_id).unwrap().competition_id,
            kind: FixtureKind::Friendly,
            round: 1,
            round_name: "Pre-season friendly".into(),
            date: career.date,
            home: career.club_id,
            away: opp,
            neutral: false,
            knockout: false,
            result: None,
            leg: 0,
            venue: None,
            kickoff: 15 * 60,
            televised: false,
        });
        career.talk.press_due = Some(fid);
        ensure_post_match_press(&world, &mut career, fid, 17 * 60);
        assert!(career.talk.press_due.is_none());
        assert!(!career.agenda.entries.iter().any(|e| e.kind == Kind::PressConference && e.fixture == Some(fid)));
    }

    #[test]
    fn day_plan_indexed_matches_unindexed_day_plan() {
        let (_, world, mut career) = setup(Seat::club(false, true), 77);
        // Ensure agenda and training schedules are initialized.
        let _ = view(&world, &mut career);
        let idx = super::super::training::DayPlanIndex::new(&career);
        let start = career.date;
        for offset in 0..45 {
            let d = start.add_days(offset);
            let direct = super::super::training::day_plan(&world, &career, d);
            let indexed = super::super::training::day_plan_indexed(&world, &career, d, &idx);
            assert_eq!(
                serde_json::to_value(&direct).unwrap(),
                serde_json::to_value(&indexed).unwrap(),
                "DayPlan mismatch on offset {offset} ({d})"
            );
        }
    }

    #[test]
    fn view_hud_matches_full_view_hud_fields_and_supports_read_fast_path() {
        let (_, world, mut career) = setup(Seat::club(false, true), 83);
        let full = view(&world, &mut career);
        assert!(hud_ready(&career), "hud_ready should be true once agenda is initialized for today");

        let hud_mut = view_hud(&world, &mut career);
        let hud_read = view_hud_read(&world, &career);

        assert_eq!(hud_mut.active, full.active);
        assert_eq!(serde_json::to_value(&hud_mut.now).unwrap(), serde_json::to_value(&full.now).unwrap());
        assert_eq!(serde_json::to_value(&hud_mut.today).unwrap(), serde_json::to_value(&full.today).unwrap());
        assert_eq!(serde_json::to_value(&hud_mut.recent).unwrap(), serde_json::to_value(&full.recent).unwrap());
        assert_eq!(serde_json::to_value(&hud_mut.places).unwrap(), serde_json::to_value(&full.places).unwrap());
        assert_eq!(serde_json::to_value(&hud_mut.ongoing).unwrap(), serde_json::to_value(&full.ongoing).unwrap());
        assert_eq!(hud_mut.in_person, full.in_person);
        assert_eq!(serde_json::to_value(&hud_mut.match_today).unwrap(), serde_json::to_value(&full.match_today).unwrap());
        assert_eq!(serde_json::to_value(&hud_mut.coming_up).unwrap(), serde_json::to_value(&full.coming_up).unwrap());
        assert_eq!(serde_json::to_value(&hud_mut.trip_home).unwrap(), serde_json::to_value(&full.trip_home).unwrap());

        // Heavy calendar / whereabouts collections are skipped in HUD view.
        assert!(!full.week.is_empty(), "full view should populate week calendar");
        assert!(hud_mut.week.is_empty(), "HUD view should omit 370-day week calendar");
        assert!(hud_mut.upcoming.is_empty(), "HUD view should omit upcoming list");
        assert!(hud_mut.here.is_empty() && hud_mut.not_here.is_empty(), "HUD view should omit squad whereabouts");
        assert!(hud_mut.routine_cards.is_empty() && hud_mut.presets.is_empty());

        // Read-only fast path must match mutable view_hud byte-for-byte.
        assert_eq!(
            serde_json::to_value(&hud_mut).unwrap(),
            serde_json::to_value(&hud_read).unwrap(),
            "view_hud_read must match view_hud when hud_ready is true"
        );
    }

    #[test]
    fn day_starts_at_first_meaningful_event_with_people_present() {
        let (_, world, mut career) = setup(Seat::club(false, true), 91);
        let day = free_day(&career, 1);
        career.date = day;
        career.agenda.now = None;
        let v = view(&world, &mut career);
        assert_eq!(v.day_start, DayStart::FirstEvent);
        assert_eq!(v.now.minute, 9 * 60);
        assert_eq!(v.now.place, Place::TrainingGround);
        assert!(!v.here.is_empty(), "manager starting at 09:00 training ground should immediately see people present");
    }

    #[test]
    fn home_matchday_starts_at_0900_at_stadium_with_squad_present() {
        let (_, world, mut career) = setup(Seat::club(false, true), 92);
        let day = free_day(&career, 2);
        let opp = world.clubs.iter().find(|c| c.id != career.club_id).unwrap().id;
        let fid = career.season.fixtures.iter().map(|f| f.id).max().unwrap_or(0) + 1;
        career.season.fixtures.push(super::super::Fixture {
            id: fid,
            competition_id: 0,
            kind: super::super::FixtureKind::League,
            round: 1,
            round_name: "Matchday 1".into(),
            date: day,
            home: career.club_id,
            away: opp,
            neutral: false,
            knockout: false,
            result: None,
            leg: 0,
            venue: None,
            kickoff: 15 * 60,
            televised: false,
        });
        career.date = day;
        career.agenda.now = None;
        let v = view(&world, &mut career);
        assert_eq!(v.now.minute, 9 * 60);
        assert_eq!(v.now.place, Place::Stadium);
        assert!(!v.here.is_empty(), "home matchday at 09:00 stadium should have squad & staff present");
    }

    #[test]
    fn rest_day_and_afternoon_only_training_stay_in_the_morning() {
        let (_, world, mut career) = setup(Seat::club(false, true), 93);
        let day = free_day(&career, 3);
        // Schedule afternoon-only training (all morning slots Rest).
        let mut custom = vec![super::super::training::Session::Rest; super::super::training::HOURLY_SLOTS];
        custom[5] = super::super::training::Session::Shape; // 14:00
        career.training.date_overrides.insert(day, custom);
        career.date = day;
        career.agenda.now = None;
        let v = view(&world, &mut career);
        assert_eq!(v.now.minute, 9 * 60, "afternoon-only training day must stay in the morning");
        assert_eq!(v.now.place, Place::TrainingGround);

        // Full rest day also stays in the morning.
        let rest_day = free_day(&career, 4);
        career.training.date_overrides.insert(rest_day, vec![super::super::training::Session::Rest; super::super::training::HOURLY_SLOTS]);
        career.date = rest_day;
        career.agenda.now = None;
        let v2 = view(&world, &mut career);
        assert_eq!(v2.now.minute, 9 * 60, "rest day must stay in the morning");
        assert_eq!(v2.now.place, Place::TrainingGround);
    }

    #[test]
    fn early_non_delegated_meeting_pulls_day_start_earlier_and_custom_overrides() {
        let (_, world, mut career) = setup(Seat::club(false, true), 94);
        let day = free_day(&career, 2);
        // Book an 08:30 non-delegated club meeting at the office.
        book(
            &world,
            &mut career,
            Booking {
                kind: Kind::ClubMeeting,
                date: day,
                slot: Slot::Morning,
                invitees: None,
                urgent: true,
                auto: false,
                club: None,
                minute: Some(8 * 60 + 30),
                now: false,
            },
        )
        .unwrap();
        let resolved = resolve_day_start(&career, day, false);
        assert_eq!(resolved.minute, 8 * 60 + 30);
        assert_eq!(resolved.place, Place::Office);

        // Switching to Custom overrides FirstEvent and validates bounds.
        assert!(set_day_start(&mut career, DayStart::Custom { minute: 7 * 60, place: Place::Home }).is_err());
        assert!(set_day_start(&mut career, DayStart::Custom { minute: 8 * 60 + 15, place: Place::Home }).is_err());
        assert!(set_day_start(&mut career, DayStart::Custom { minute: 8 * 60, place: Place::Stadium }).is_err());
        set_day_start(&mut career, DayStart::Custom { minute: 8 * 60, place: Place::Home }).unwrap();

        let custom = resolve_day_start(&career, day, false);
        assert_eq!(custom.minute, 8 * 60);
        assert_eq!(custom.place, Place::Home);

        // TrainingGround empty hint at 08:00 accurately reports training start at 09:00.
        career.date = day;
        career.agenda.now = None;
        let v = view(&world, &mut career);
        assert_eq!(v.now.minute, 8 * 60);
        assert_eq!(v.now.place, Place::Home);
        let tg = v.places.iter().find(|p| p.place == Place::TrainingGround).unwrap();
        if tg.people == 0 {
            assert_eq!(tg.status_hint.as_deref(), Some("Training starts at 09:00"));
        }

        // Switching back to FirstEvent restores automatic early-meeting resolution.
        set_day_start(&mut career, DayStart::FirstEvent).unwrap();
        assert_eq!(resolve_day_start(&career, day, false).minute, 8 * 60 + 30);

        // Legacy save migration: start_place = Some(Office) with day_start = None.
        career.agenda.day_start = None;
        career.agenda.start_place = Some(Place::Office);
        assert_eq!(day_start_setting(&career), DayStart::Custom { minute: DEFAULT_START_MINUTE, place: Place::Office });
    }

    #[test]
    fn ensure_today_and_read_hud_match_mut_hud() {
        let (_, world, mut career) = setup(Seat::club(false, true), 97);
        ensure_today(&world, &mut career);
        let read_v = view_hud_read(&world, &career);
        let mut_v = view_hud(&world, &mut career);
        assert_eq!(
            serde_json::to_value(&read_v).unwrap(),
            serde_json::to_value(&mut_v).unwrap(),
            "read-only HUD after ensure_today must match mutable view_hud"
        );
    }
}
