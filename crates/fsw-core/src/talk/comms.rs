//! How and where the player talks to people: the communication methods
//! (face to face, telephone, team meeting, a go-between, social media and
//! the press), where the player is, what the talk is about, and the rules
//! that decide whether someone will talk at all, how long they will put up
//! with it, and whether a "this is urgent" was really urgent.
//!
//! The player's location comes from the agenda (`career::agenda`): this module
//! reads it through [`place_now`], which maps the agenda's places onto the
//! few categories the talk rules use. Nothing here stores a location.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::facts::{Draft, Scope, Topic};
use super::{club_of, name, relations, Who};
use crate::career::{agenda, Career};
use crate::date::Date;
use crate::model::{Id, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};

/// Where the player is.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// The office at the club.
    #[default]
    Office,
    TrainingGround,
    /// The home ground, on match days and for meetings.
    Stadium,
    /// Cafés, restaurants and pubs in town: informal or discreet talks.
    Town,
    /// Away from the club: at home, on a scouting trip, on holiday.
    Away,
}

impl Place {
    pub const ALL: [Place; 5] = [Place::Office, Place::TrainingGround, Place::Stadium, Place::Town, Place::Away];
    pub fn label(self) -> &'static str {
        match self {
            Place::Office => "Office",
            Place::TrainingGround => "Training ground",
            Place::Stadium => "Stadium",
            Place::Town => "In town",
            Place::Away => "Away from the club",
        }
    }
}

/// How the player reaches someone.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    FaceToFace,
    Phone,
    /// Instant message on KickChat (async text; may be seen or ignored, weaker than in-person).
    KickChat,
    TeamMeeting,
    /// A teammate, staff member or agent passes the message on.
    Intermediary,
    /// A public post: everyone can see it.
    SocialMedia,
    /// Through the press: an interview or a quote.
    Media,
}

impl Method {
    pub const ALL: [Method; 7] = [
        Method::FaceToFace,
        Method::Phone,
        Method::KickChat,
        Method::TeamMeeting,
        Method::Intermediary,
        Method::SocialMedia,
        Method::Media,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Method::FaceToFace => "Face to face",
            Method::Phone => "Telephone",
            Method::KickChat => "KickChat",
            Method::TeamMeeting => "Team meeting",
            Method::Intermediary => "Through someone else",
            Method::SocialMedia => "Social media",
            Method::Media => "Through the press",
        }
    }
    /// A one-way message rather than a conversation.
    pub fn one_way(self) -> bool {
        matches!(self, Method::Intermediary | Method::SocialMedia | Method::Media)
    }
    pub fn public(self) -> bool {
        matches!(self, Method::SocialMedia | Method::Media)
    }
    pub fn pros(self) -> &'static str {
        match self {
            Method::FaceToFace => "Significantly stronger effect and longest patience. Essential for serious matters.",
            Method::Phone => "Reaches saved contacts from anywhere. Good for warm wishes and genuinely urgent news.",
            Method::KickChat => "Fast, casual text from anywhere without interrupting. Great for quick check-ins and asking for contacts.",
            Method::TeamMeeting => "Talks to the whole squad at once. Best for tactics and performances.",
            Method::Intermediary => "Never refused and softens hard news. Useful when someone will not talk to you.",
            Method::SocialMedia => "Public goodwill: fans and players see it. Great for congratulations and get-well wishes.",
            Method::Media => "Sends a message to the whole club and the fans at once.",
        }
    }
    pub fn cons(self) -> &'static str {
        match self {
            Method::FaceToFace => "You have to be in the same place. Visiting too often wears thin.",
            Method::Phone => "Shorter patience, weaker impact, and annoys people during training or personal time. Serious actions are locked.",
            Method::KickChat => "Weakest impact, messages can be left on Seen or ignored, and serious matters will be pushed to face-to-face.",
            Method::TeamMeeting => "Personal matters in front of everyone embarrass people.",
            Method::Intermediary => "Weaker effect, and the message can get bent on the way.",
            Method::SocialMedia => "Everyone sees it. Criticism in public stings much more and makes headlines.",
            Method::Media => "Public and hard to take back. Agents hate contract talk in the papers.",
        }
    }
}

/// What a talk is about.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    #[default]
    General,
    Tactics,
    Performance,
    Training,
    Contract,
    Transfer,
    Scouting,
    Discipline,
    /// Time off, a holiday, a family matter.
    Leave,
    /// Birthdays, a new baby, a milestone.
    Celebration,
    /// An injury, illness or a hard time.
    Welfare,
}

impl Subject {
    pub const ALL: [Subject; 11] = [
        Subject::General,
        Subject::Tactics,
        Subject::Performance,
        Subject::Training,
        Subject::Contract,
        Subject::Transfer,
        Subject::Scouting,
        Subject::Discipline,
        Subject::Leave,
        Subject::Celebration,
        Subject::Welfare,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Subject::General => "A general chat",
            Subject::Tactics => "Tactics",
            Subject::Performance => "Performances",
            Subject::Training => "Training",
            Subject::Contract => "Contract",
            Subject::Transfer => "Transfers",
            Subject::Scouting => "Scouting",
            Subject::Discipline => "Discipline",
            Subject::Leave => "Time off",
            Subject::Celebration => "Congratulations or birthday wishes",
            Subject::Welfare => "Recovery and welfare",
        }
    }
    fn football(self) -> bool {
        matches!(self, Subject::Tactics | Subject::Performance | Subject::Training | Subject::Discipline)
    }
    fn personal(self) -> bool {
        matches!(self, Subject::Celebration | Subject::Welfare | Subject::Leave)
    }
}

/// How well a method, subject and place fit together.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Fit {
    /// Multiplies the effect of what is said: about 0.3 to 1.5.
    pub factor: f32,
    /// "good", "fair" or "poor".
    pub grade: &'static str,
    pub reasons: Vec<String>,
}

/// Someone the player has been in touch with.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Contact {
    /// Days of recent talks (the last fortnight).
    #[serde(default)]
    pub recent: Vec<Date>,
    /// "Urgent" calls that were not urgent.
    #[serde(default)]
    pub false_alarms: u8,
    /// Face-to-face visits at the training ground in the last month.
    #[serde(default)]
    pub visits: Vec<Date>,
}

/// Someone asking the player for a word.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Request {
    pub id: u32,
    pub from: Who,
    pub from_name: String,
    pub subject: Subject,
    pub reason: String,
    pub date: Date,
    pub expires: Date,
    pub urgent: bool,
    /// How they would like to talk.
    pub method: Method,
    /// What the player did: None while waiting.
    #[serde(default)]
    pub answered: Option<bool>,
    /// Ties a request to its cause so it is not asked twice ("future-12").
    #[serde(default)]
    pub key: String,
    /// They came to the office door: they can be talked to face to face there.
    #[serde(default)]
    pub walk_in: bool,
    /// Times they have asked again after being ignored.
    #[serde(default)]
    pub pressed: u8,
    /// The knock on the door has been shown.
    #[serde(default)]
    pub knocked: bool,
}

/// A promise or an action that came out of a talk.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Commitment {
    pub id: u32,
    pub who: Who,
    pub who_name: String,
    pub kind: CommitKind,
    pub text: String,
    pub made: Date,
    /// When a promise comes due.
    #[serde(default)]
    pub due: Option<Date>,
    pub status: CommitStatus,
    /// The conversation it came from.
    #[serde(default)]
    pub conv: Option<u32>,
    /// Optional structured rule so the game can verify and settle this promise automatically.
    #[serde(default)]
    pub spec: Option<PromiseSpec>,
}

/// Metric tracked for conditional performance-target promises (U7.5).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TargetMetric {
    Goals,
    Assists,
    CleanSheets,
}

/// Reward promised when a conditional performance target is hit (U7.5).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TargetReward {
    NewContract,
    StartingSpot,
}

/// Machine-checkable promise specification (U1.3, U7.5).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PromiseSpec {
    /// Drop `target` from the side for the next `games` league matches.
    DropPlayer { target: Id, games_then: u32, apps_then: u16, games: u8 },
    /// Sell / move on `target` before the due date.
    SellPlayer { target: Id },
    /// Sign a player who can play `position` before the due date.
    SignPosition { position: crate::model::Position },
    /// Open contract talks for `player` before the due date.
    NewContract { player: Id },
    /// Submit a formal transfer bid for external `player` before the due date.
    MakeBid { player: Id },
    /// Do not sell `player` before the due date.
    NoSale { player: Id },
    /// Conditional target: e.g. score `target` goals in `games` appearances for `reward`.
    PerformanceTarget {
        player: Id,
        metric: TargetMetric,
        target: u16,
        games: u16,
        apps_then: u16,
        metric_then: u16,
        reward: TargetReward,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CommitKind {
    /// A promise: more football, a new contract, not to sell, drop/sell a player, sign a position.
    Promise,
    /// Something done there and then: leave granted, a scout sent.
    Action,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CommitStatus {
    Open,
    Kept,
    Broken,
    Done,
}

/// A public post or quote, visible to everyone.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Post {
    pub id: u32,
    pub date: Date,
    pub method: Method,
    pub about: Option<Who>,
    pub about_name: Option<String>,
    pub text: String,
    /// Fan reaction counts.
    pub likes: u32,
    pub replies: Vec<String>,
}

/// Communication state saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Comms {
    /// Keyed by [`Who::key`].
    #[serde(default)]
    pub contacts: BTreeMap<String, Contact>,
    #[serde(default)]
    pub requests: Vec<Request>,
    #[serde(default)]
    pub next_request: u32,
    #[serde(default)]
    pub commitments: Vec<Commitment>,
    #[serde(default)]
    pub next_commit: u32,
    #[serde(default)]
    pub posts: Vec<Post>,
    #[serde(default)]
    pub next_post: u32,
    /// Players on leave, and the day they are back.
    #[serde(default)]
    pub leave: BTreeMap<Id, Date>,
}

const KEEP_REQUESTS: usize = 40;
const KEEP_COMMITMENTS: usize = 80;
const KEEP_POSTS: usize = 60;

// --------------------------------------------------------------- location

/// Where the player is now, from the agenda. The one place every rule reads it from.
pub fn place_now(career: &Career) -> Place {
    match agenda::place(career) {
        agenda::Place::Office | agenda::Place::Boardroom => Place::Office,
        agenda::Place::TrainingGround | agenda::Place::Academy => Place::TrainingGround,
        agenda::Place::Stadium | agenda::Place::PressRoom => Place::Stadium,
        agenda::Place::Town => Place::Town,
        agenda::Place::Home | agenda::Place::Hotel => Place::Away,
    }
}

/// Where a person normally is today, for a face-to-face talk.
pub fn place_of(world: &World, career: &Career, who: Who) -> Place {
    let at_club = club_of(world, career, who) == Some(career.club_id);
    match who {
        Who::Player(_) | Who::Staff(_) if at_club => Place::TrainingGround,
        Who::Owner(_) if at_club => Place::Office,
        _ => Place::Away,
    }
}

/// Whether the player can talk to someone in person from where they are.
pub fn can_meet(world: &World, career: &Career, who: Who) -> Result<(), String> {
    if agenda::active(career) {
        // Club seats: the person has to be in the room the player is in right now.
        if agenda::face_to_face(world, career, who) {
            return Ok(());
        }
        if agenda::place(career) == agenda::Place::Home {
            return Err("You are away from the club. Go to the club first, or use the telephone.".into());
        }
        return Err(format!("{} is not here. Go to where they are, or use the telephone.", name(world, career, who)));
    }
    // Person seats keep no diary, so the rule is the place they usually are.
    let here = place_now(career);
    let there = place_of(world, career, who);
    let ok = match (here, there) {
        (_, Place::Away) => false,
        (Place::Away, _) => false,
        // The office and the training ground share a site; the owner comes to you.
        (Place::Office | Place::TrainingGround | Place::Stadium | Place::Town, Place::TrainingGround | Place::Office) => true,
        _ => here == there,
    };
    if ok {
        Ok(())
    } else if there == Place::Away {
        Err(format!("{} is not at the club. Use the telephone or ask someone to pass on a message.", name(world, career, who)))
    } else {
        Err("You are away from the club. Go to the club first, or use the telephone.".into())
    }
}

/// The player is on leave until a date.
pub fn on_leave(career: &Career, player: Id) -> bool {
    career.talk.comms.leave.get(&player).is_some_and(|d| *d > career.date)
}

// --------------------------------------------------------------- fitness

/// How well a method, subject and place fit, and why.
pub fn fit(world: &World, career: &Career, who: Who, method: Method, subject: Subject) -> Fit {
    let here = place_now(career);
    let mut f: f32 = 1.0;
    let mut why: Vec<String> = Vec::new();
    match method {
        Method::FaceToFace => {
            // Face-to-face meetings carry significantly higher weight than remote calls or KickChat.
            f *= 1.25;
            if subject.football() {
                match here {
                    Place::TrainingGround => {
                        f *= 1.15;
                        why.push("Football matters land far better face to face at the training ground.".into());
                    }
                    Place::Office => {
                        f *= 1.05;
                        why.push("Meeting face to face gives this real weight.".into());
                    }
                    Place::Town => {
                        f *= 0.9;
                        why.push("Tactics and drills are better kept to the training ground.".into());
                    }
                    _ => {
                        f *= 0.85;
                        why.push("This is better discussed at the training ground.".into());
                    }
                }
            } else {
                why.push("Meeting face to face carries significantly higher impact.".into());
            }
            if subject == Subject::Contract && here == Place::Office {
                f *= 1.1;
                why.push("Contract talks suit the office.".into());
            }
            if here == Place::Town {
                if subject.personal() || matches!(subject, Subject::Welfare | Subject::Celebration | Subject::General) {
                    f *= 1.2;
                    why.push("An informal chat in town puts people at ease.".into());
                } else if matches!(who, Who::Agent(_)) || matches!(subject, Subject::Transfer | Subject::Contract) {
                    f *= 1.12;
                    why.push("A quiet table in town suits discreet transfer and contract talk.".into());
                }
            }
            if subject.personal() {
                f *= 1.1;
            }
            // Owners' visits wear off when they come too often.
            if career.seat.owner && !career.seat.manager && here == Place::TrainingGround {
                let n = visits(career, who, 28);
                if n >= 2 {
                    let d = (1.0 - 0.15 * (n as f32 - 1.0)).max(0.4);
                    f *= d;
                    why.push(format!("You have been around a lot lately ({n} visits this month), so it means less."));
                } else {
                    f *= 1.15;
                    why.push("A visit from the owner carries extra weight.".into());
                }
            }
        }
        Method::Phone => {
            if subject.personal() {
                f *= 0.95;
                why.push("A personal phone call is nice, though meeting in person lands much stronger.".into());
            } else if subject.football() {
                f *= 0.52;
                why.push("Tactics, performance and discipline are poor topics over the phone — meet face to face.".into());
            } else if subject == Subject::Contract && !matches!(who, Who::Agent(_)) {
                f *= 0.65;
                why.push("Players expect serious contract talk face to face or through their agent.".into());
            } else {
                f *= 0.78;
                why.push("Phone calls carry less weight than a face-to-face meeting.".into());
            }
        }
        Method::KickChat => {
            if subject.personal() {
                f *= 0.7;
                why.push("A quick KickChat message is thoughtful, though much lighter than talking in person.".into());
            } else if subject.football() || subject == Subject::Discipline {
                f *= 0.35;
                why.push("Serious football or discipline matters should be handled face to face, not on KickChat.".into());
            } else if subject == Subject::Contract || subject == Subject::Transfer {
                f *= 0.48;
                why.push("KickChat is only for light feelers — serious contract or transfer matters need a call or face-to-face.".into());
            } else {
                f *= 0.58;
                why.push("KickChat is convenient for casual check-ins, with noticeably lower impact than meeting in person.".into());
            }
        }
        Method::TeamMeeting => {
            if matches!(subject, Subject::Tactics | Subject::Performance | Subject::Training) {
                f *= 1.3;
                why.push("The whole squad hears the same message.".into());
            } else if subject.personal() || subject == Subject::Contract {
                f *= 0.5;
                why.push("Personal matters in front of the squad embarrass people.".into());
            }
            if !matches!(here, Place::TrainingGround | Place::Stadium) {
                f *= 0.85;
                why.push("Team meetings work best at the training ground.".into());
            }
        }
        Method::Intermediary => {
            f *= 0.6;
            why.push("Second-hand messages carry less weight.".into());
        }
        Method::SocialMedia => {
            if matches!(subject, Subject::Celebration | Subject::Welfare) {
                f *= 1.15;
                why.push("Public wishes are seen and appreciated by everyone.".into());
            } else if matches!(subject, Subject::Contract | Subject::Tactics | Subject::Transfer | Subject::Discipline) {
                f *= 0.3;
                why.push("This does not belong on social media.".into());
            }
        }
        Method::Media => {
            if subject == Subject::Contract || subject == Subject::Transfer {
                f *= 0.5;
                why.push("Agents and players dislike reading about contracts in the papers.".into());
            } else if subject == Subject::Performance {
                f *= 0.9;
            }
        }
    }
    // Mood: an unhappy person hears direct talk worse than a softer route.
    if let Who::Player(p) = who {
        let mood = career.talk.mood(p);
        if mood <= -30 {
            match method {
                Method::FaceToFace => f *= 0.88,
                Method::Phone => f *= 0.68,
                Method::KickChat => f *= 0.55,
                Method::Intermediary => f *= 1.2,
                _ => {}
            }
            why.push("They are unhappy, so direct talk lands less well.".into());
        } else if mood >= 30 {
            f *= 1.05;
        }
    }
    let trust = relations::get(world, career, who, Who::User).trust;
    if trust <= -30 && method == Method::Intermediary {
        f *= 1.2;
        why.push("They do not trust you, so a go-between helps.".into());
    }
    let f = f.clamp(0.25, 1.6);
    let grade = if f >= 1.05 {
        "good"
    } else if f >= 0.8 {
        "fair"
    } else {
        "poor"
    };
    Fit { factor: f, grade, reasons: why }
}

fn contact_mut<'a>(career: &'a mut Career, who: Who) -> &'a mut Contact {
    career.talk.comms.contacts.entry(who.key()).or_default()
}

/// Talks with someone in the last `days` days.
pub fn talks_lately(career: &Career, who: Who, days: i64) -> usize {
    career.talk.comms.contacts.get(&who.key()).map(|c| c.recent.iter().filter(|d| d.days_until(career.date) < days).count()).unwrap_or(0)
}

fn visits(career: &Career, who: Who, days: i64) -> usize {
    let _ = who;
    // Visits count against the whole training ground, not one person.
    career.talk.comms.contacts.get("place:training").map(|c| c.visits.iter().filter(|d| d.days_until(career.date) < days).count()).unwrap_or(0)
}

/// Records a talk (for fatigue and the owner's visits).
pub fn note_contact(career: &mut Career, who: Who, method: Method) {
    let today = career.date;
    let c = contact_mut(career, who);
    c.recent.retain(|d| d.days_until(today) < 14);
    c.recent.push(today);
    if method == Method::FaceToFace && place_now(career) == Place::TrainingGround {
        let v = career.talk.comms.contacts.entry("place:training".into()).or_default();
        v.visits.retain(|d| d.days_until(today) < 28);
        if !v.visits.contains(&today) {
            v.visits.push(today);
        }
    }
}

// ----------------------------------------------------------- willingness

/// Whether someone will talk, and why not.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Willing {
    pub yes: bool,
    pub reason: String,
}

/// Whether `who` will take this talk now. Forced (urgent) talks always go
/// ahead; one-way messages need no answer.
pub fn willing(world: &World, career: &Career, who: Who, method: Method, subject: Subject, urgent: bool) -> Willing {
    let yes = |r: &str| Willing { yes: true, reason: r.into() };
    if urgent {
        return yes("You said it was urgent.");
    }
    if method.one_way() || method == Method::TeamMeeting {
        return yes("");
    }
    if career.talk.comms.requests.iter().any(|r| r.from == who && r.answered.is_none()) {
        return yes("They asked to talk to you.");
    }
    let rel = relations::get(world, career, who, Who::User);
    let mut score: i32 = 70 + i32::from(rel.trust) / 2 + i32::from(rel.respect) / 4;
    if let Who::Player(p) = who {
        score += i32::from(career.talk.mood(p)) / 3;
        if on_leave(career, p) && !subject.personal() {
            score -= 40;
        }
    }
    match who {
        // Staff work for the club; they rarely refuse.
        Who::Staff(_) if club_of(world, career, who) == Some(career.club_id) => score += 25,
        Who::Agent(_) => {
            if subject == Subject::Contract || subject == Subject::Transfer {
                score += 15;
            }
        }
        Who::Owner(oid) => {
            if world.club(career.club_id).map(|c| c.owner_id) == Some(oid) {
                let conf = career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0);
                score += ((conf - 50.0) / 2.0) as i32;
            }
        }
        _ => {}
    }
    let lately = talks_lately(career, who, 7) as i32;
    score -= 14 * lately.saturating_sub(1);
    if method == Method::Phone {
        let avail = super::phone::availability(world, career, who);
        score -= avail.call_penalty;
        if !subject.personal() {
            score -= 8;
        }
    } else if method == Method::KickChat {
        score -= 6;
    }
    let roll = Rng::new(career.seed ^ hash_str(&format!("willing-{}-{}", who.key(), career.date))).range_u32(0, 100) as i32;
    if roll < score {
        return yes("");
    }
    let n = name(world, career, who);
    let reason = if lately >= 2 {
        format!("{n} says you have already spoken a lot this week and would rather leave it for now.")
    } else if rel.trust <= -20 {
        format!("{n} does not want to talk to you at the moment.")
    } else if method == Method::Phone {
        let avail = super::phone::availability(world, career, who);
        if let Some(warn) = avail.warning {
            format!("{n} did not pick up — {warn}")
        } else {
            format!("{n} does not pick up. Perhaps try later, on KickChat, or in person.")
        }
    } else if method == Method::KickChat {
        format!("{n} left your KickChat on Seen for now.")
    } else {
        format!("{n} is busy and asks to do this another time.")
    };
    Willing { yes: false, reason }
}

// --------------------------------------------------------------- urgency

/// Whether a matter is genuinely urgent, with the reason.
pub fn genuinely_urgent(world: &World, career: &Career, who: Who, subject: Subject) -> (bool, String) {
    let today = career.date;
    if let Some(why) = agenda::crisis(world, career) {
        return (true, format!("Things are at a point where this cannot wait: {why}."));
    }
    if career.talk.comms.requests.iter().any(|r| r.from == who && r.answered.is_none() && r.urgent) {
        return (true, "They had asked for an urgent word themselves.".into());
    }
    let player = match who {
        Who::Player(p) => Some(p),
        Who::Agent(a) => world
            .players
            .iter()
            .find(|p| p.agent_id == Some(a) && (p.club_id == Some(career.club_id) || career.talk.negotiations.iter().any(|n| n.player == p.id && n.live())))
            .map(|p| p.id),
        _ => None,
    };
    match subject {
        Subject::Contract | Subject::Transfer => {
            if let Some(p) = player {
                if career.talk.negotiations.iter().any(|n| n.player == p && n.live() && (0..=3).contains(&today.days_until(n.deadline))) {
                    return (true, "A contract deadline is days away.".into());
                }
                if let Some(c) = world.player(p).and_then(|x| x.contract.as_ref()) {
                    if today.days_until(c.expires) <= 45 {
                        return (true, "The contract is about to run out.".into());
                    }
                }
                if career.market.deals.iter().any(|d| d.player_id == p && d.open() && (d.to == career.club_id || d.from == Some(career.club_id))) {
                    if let Some(close) = crate::career::market::window_closes(today) {
                        if today.days_until(close) <= 5 {
                            return (true, "The transfer window is closing.".into());
                        }
                    }
                }
            }
        }
        Subject::Welfare => {
            if let Some(p) = player {
                if career.players.get(&p).is_some_and(|s| s.injury_days > 0) {
                    return (true, "They are injured.".into());
                }
            }
        }
        Subject::Scouting => {
            if let Some(close) = crate::career::market::window_closes(today) {
                if today.days_until(close) <= 3 {
                    return (true, "The transfer window is closing.".into());
                }
            }
        }
        _ => {}
    }
    (false, "Nothing about this needed to be done today.".into())
}

/// After a forced talk: a false alarm costs trust, more each time.
pub fn judge_urgency(world: &World, career: &mut Career, who: Who, subject: Subject) -> Option<String> {
    let (real, why) = genuinely_urgent(world, career, who, subject);
    let n = name(world, career, who);
    if real {
        relations::adjust(career, who, Who::User, 1, 1, 0);
        return Some(format!("{n} agreed it was urgent. {why}"));
    }
    let alarms = {
        let c = contact_mut(career, who);
        c.false_alarms = c.false_alarms.saturating_add(1);
        c.false_alarms
    };
    let hit = 5 + 3 * i32::from(alarms.min(5));
    relations::adjust(career, who, Who::User, -hit, -2, 0);
    Some(format!("{n} did not think that was urgent and trusts you less. {why}"))
}

// -------------------------------------------------------------- patience

/// How many exchanges someone will put up with in one talk.
pub fn patience(world: &World, career: &Career, who: Who, method: Method, urgent: bool, fit: f32) -> i32 {
    let rel = relations::get(world, career, who, Who::User);
    let mut p: i32 = match who {
        Who::Staff(_) => 8,
        Who::Agent(_) => 7,
        Who::Owner(_) => 5,
        Who::Journalist(_) => 5,
        _ => 6,
    };
    p += i32::from(rel.trust) / 20;
    if let Who::Player(i) = who {
        p += i32::from(career.talk.mood(i)) / 30;
        if let Some(pl) = world.player(i) {
            if pl.hidden.personality.temperament <= 30 {
                p -= 1;
            }
        }
    }
    if method == Method::Phone {
        p -= 2;
    } else if method == Method::KickChat {
        p -= 3;
    }
    if urgent {
        p += 1;
    }
    if fit >= 1.1 {
        p += 1;
    }
    p -= talks_lately(career, who, 7).saturating_sub(1) as i32;
    // A meeting starts with twice the patience of a talk face to face.
    if method == Method::TeamMeeting {
        return p.clamp(3, 12) * 2;
    }
    p.clamp(3, 12)
}

// -------------------------------------------------------------- requests

#[allow(clippy::too_many_arguments)]
fn push_request(world: &World, career: &mut Career, from: Who, subject: Subject, reason: String, days: i64, urgent: bool, method: Method, key: String) {
    let mut a = super::initiative::Ask::new(from, subject, &reason, key).days(days).method(method);
    a.urgent = urgent;
    super::initiative::ask(world, career, a);
}

/// Makes a request now (no daily cap: see [`super::initiative::ask`]).
/// Returns false if the same cause was asked about lately.
pub(crate) fn raise(world: &World, career: &mut Career, a: super::initiative::Ask) -> bool {
    let key = a.key.clone();
    if career.talk.comms.requests.iter().any(|r| r.key == key && (r.answered.is_none() || r.date.days_until(career.date) < 21)) {
        return false;
    }
    let from = a.from;
    let today = career.date;
    // One open request per person: asking again, or turning up at the
    // door, moves the open one on instead of adding another to the inbox.
    if let Some(r) = career.talk.comms.requests.iter_mut().find(|r| r.from == from && r.answered.is_none() && r.expires >= today) {
        let first_knock = a.walk_in && !r.walk_in;
        r.subject = a.subject;
        r.reason = a.reason.clone();
        r.key = key;
        r.urgent |= a.urgent;
        r.walk_in |= a.walk_in;
        r.pressed = r.pressed.max(a.pressed).max(1);
        r.expires = r.expires.max(today.add_days(a.days));
        r.method = a.method;
        if first_knock {
            let from_name = r.from_name.clone();
            let reason = a.reason.trim_start_matches("Came to your office: ").to_string();
            career.message(&from_name, "At your door", format!("{from_name} came to your office: {reason}"));
        }
        return true;
    }
    let id = career.talk.comms.next_request;
    career.talk.comms.next_request += 1;
    let from_name = name(world, career, from);
    career.talk.comms.requests.push(Request {
        id,
        from,
        from_name: from_name.clone(),
        subject: a.subject,
        reason: a.reason.clone(),
        date: today,
        expires: today.add_days(a.days),
        urgent: a.urgent,
        method: a.method,
        answered: None,
        key,
        walk_in: a.walk_in,
        pressed: a.pressed,
        knocked: false,
    });
    let how = if a.walk_in {
        "came to your office"
    } else if a.method == Method::Phone {
        "called"
    } else {
        "asked for a word"
    };
    let title = match (a.walk_in, a.pressed, a.urgent) {
        (true, _, _) => "At your door",
        (_, 1.., _) => "Asking again",
        (_, _, true) => "Urgent: can we talk?",
        _ => "Can we talk?",
    };
    let reason = a.reason.trim_start_matches("Came to your office: ");
    career.message(&from_name, title, format!("{from_name} {how}: {reason}"));
    let n = career.talk.comms.requests.len();
    if n > KEEP_REQUESTS {
        career.talk.comms.requests.drain(0..n - KEEP_REQUESTS);
    }
    true
}

/// Opportunities to reach out: birthdays and injured players today.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Occasion {
    pub who: Who,
    pub name: String,
    pub subject: Subject,
    pub text: String,
    /// Suggested method.
    pub method: Method,
}

pub fn occasions(world: &World, career: &Career) -> Vec<Occasion> {
    let today = career.date;
    let mut out = Vec::new();
    for p in world.squad(career.club_id) {
        let b = p.person.birth_date;
        if b.month == today.month && b.day == today.day {
            out.push(Occasion {
                who: Who::Player(p.id),
                name: p.person.full_name(),
                subject: Subject::Celebration,
                text: format!("It is {}'s birthday today ({}).", p.person.full_name(), world.age(&p.person)),
                method: Method::Phone,
            });
        }
        if career.players.get(&p.id).is_some_and(|s| s.injury_days >= 14) {
            out.push(Occasion {
                who: Who::Player(p.id),
                name: p.person.full_name(),
                subject: Subject::Welfare,
                text: format!("{} is out injured. A get-well message would be appreciated.", p.person.full_name()),
                method: Method::Phone,
            });
        }
    }
    for s in world.club_staff(career.club_id) {
        let b = s.person.birth_date;
        if b.month == today.month && b.day == today.day {
            out.push(Occasion {
                who: Who::Staff(s.id),
                name: s.person.full_name(),
                subject: Subject::Celebration,
                text: format!("It is {}'s birthday today.", s.person.full_name()),
                method: Method::Phone,
            });
        }
    }
    out.truncate(12);
    out
}

/// Daily: people ask for a word, requests expire, promises come due, leave ends.
pub fn daily(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let today = career.date;
    let club = career.club_id;

    // Ignored requests expire and cost a little trust.
    let expired: Vec<u32> = career.talk.comms.requests.iter().filter(|r| r.answered.is_none() && r.expires < today).map(|r| r.id).collect();
    for id in expired {
        let Some(r) = career.talk.comms.requests.iter_mut().find(|r| r.id == id) else { continue };
        r.answered = Some(false);
        let r = r.clone();
        relations::adjust(career, r.from, Who::User, -4, -1, 0);
        super::initiative::ignored(world, career, &r);
    }
    // Clear any stale ringing call from a previous day if they no longer have an open request.
    if let Some(inc) = career.talk.phone.incoming_call.as_ref() {
        let who = inc.who;
        let has_open_req = career.talk.comms.requests.iter().any(|r| r.from == who && r.answered.is_none());
        if !has_open_req && inc.date < today {
            career.talk.phone.incoming_call = None;
        }
    }

    // Leave ends.
    let back: Vec<Id> = career.talk.comms.leave.iter().filter(|(_, d)| **d <= today).map(|(p, _)| *p).collect();
    for p in back {
        career.talk.comms.leave.remove(&p);
    }

    // Promises.
    let league_games = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_some() && (f.home == club || f.away == club) && world.competition(f.competition_id).is_some_and(|x| x.kind == crate::model::CompetitionKind::League))
        .count() as u32;
    let mut changes: Vec<(usize, CommitStatus)> = Vec::new();
    let mut target_hits: Vec<(Id, String, u16, u16, &'static str, TargetReward)> = Vec::new();
    for (i, c) in career.talk.comms.commitments.iter().enumerate() {
        if c.status != CommitStatus::Open {
            continue;
        }
        if let Some(spec) = c.spec {
            match spec {
                PromiseSpec::DropPlayer { target, games_then, apps_then, games } => {
                    let apps_now = career.players.get(&target).map(|s| s.apps).unwrap_or(0);
                    let gone = world.player(target).is_none_or(|x| x.club_id != Some(club));
                    if apps_now > apps_then {
                        changes.push((i, CommitStatus::Broken));
                    } else if gone || league_games >= games_then + u32::from(games) || c.due.is_some_and(|d| d < today) {
                        changes.push((i, CommitStatus::Kept));
                    }
                }
                PromiseSpec::SellPlayer { target } => {
                    let gone = world.player(target).is_none_or(|x| x.club_id != Some(club));
                    if gone {
                        changes.push((i, CommitStatus::Kept));
                    } else if c.due.is_some_and(|d| d < today) {
                        // If the manager at least transfer-listed him, treat as Done; otherwise Broken.
                        let listed = career.market.listed.contains(&target);
                        changes.push((i, if listed { CommitStatus::Done } else { CommitStatus::Broken }));
                    }
                }
                PromiseSpec::SignPosition { position } => {
                    let signed = career.market.deals.iter().any(|d| {
                        d.to == club
                            && d.stage == crate::career::market::Stage::Done
                            && d.updated >= c.made
                            && world.player(d.player_id).is_some_and(|p| p.position == position || p.other_positions.contains(&position))
                    });
                    if signed {
                        changes.push((i, CommitStatus::Kept));
                    } else if c.due.is_some_and(|d| d < today) {
                        changes.push((i, CommitStatus::Broken));
                    }
                }
                PromiseSpec::NewContract { player } => {
                    let offered = career.talk.negotiations.iter().any(|n| n.player == player && n.opened >= c.made && !n.rounds.is_empty());
                    if offered {
                        changes.push((i, CommitStatus::Kept));
                    } else if c.due.is_some_and(|d| d < today) {
                        changes.push((i, CommitStatus::Broken));
                    }
                }
                PromiseSpec::MakeBid { player } => {
                    let bid_submitted = career.market.deals.iter().any(|d| d.player_id == player && d.to == club && d.created >= c.made)
                        || world.player(player).is_some_and(|x| x.club_id == Some(club));
                    if bid_submitted {
                        changes.push((i, CommitStatus::Kept));
                    } else if c.due.is_some_and(|d| d < today) {
                        changes.push((i, CommitStatus::Broken));
                    }
                }
                PromiseSpec::NoSale { player } => {
                    let gone = world.player(player).is_some_and(|x| x.club_id != Some(club));
                    if gone {
                        changes.push((i, CommitStatus::Broken));
                    } else if c.due.is_some_and(|d| d < today) {
                        changes.push((i, CommitStatus::Kept));
                    }
                }
                PromiseSpec::PerformanceTarget { player, metric, target, games, apps_then, metric_then, reward } => {
                    let gone = world.player(player).is_some_and(|x| x.club_id != Some(club));
                    if gone {
                        changes.push((i, CommitStatus::Done));
                    } else {
                        let st = career.players.get(&player);
                        let apps_now = st.map(|s| s.apps).unwrap_or(apps_then);
                        let metric_now = match metric {
                            TargetMetric::Goals => st.map(|s| s.goals).unwrap_or(metric_then),
                            TargetMetric::Assists => st.map(|s| s.assists).unwrap_or(metric_then),
                            TargetMetric::CleanSheets => career
                                .season
                                .stats
                                .values()
                                .filter_map(|m| m.get(&player))
                                .map(|l| l.clean_sheets)
                                .sum::<u16>(),
                        };
                        let gained = metric_now.saturating_sub(metric_then);
                        let played = apps_now.saturating_sub(apps_then);
                        if gained >= target {
                            changes.push((i, CommitStatus::Kept));
                            let pname = world.player(player).map(|p| p.person.full_name()).unwrap_or_else(|| "The player".into());
                            let mword = match metric {
                                TargetMetric::Goals => "goals",
                                TargetMetric::Assists => "assists",
                                TargetMetric::CleanSheets => "clean sheets",
                            };
                            target_hits.push((player, pname, gained, played.max(1), mword, reward));
                        } else if played >= games || c.due.is_some_and(|d| d < today) {
                            changes.push((i, CommitStatus::Done));
                        }
                    }
                }
            }
            continue;
        }
        let Who::Player(p) = c.who else {
            if c.due.is_some_and(|d| d < today) {
                changes.push((i, CommitStatus::Done));
            }
            continue;
        };
        if c.text.starts_with("More football") {
            if !career.talk.promises.contains_key(&p) {
                // The talking world settles playing-time promises; read its verdict.
                let broken = career.talk.facts.iter().any(|f| f.slot.as_deref() == Some(&format!("promise-{p}")) && f.date >= c.made);
                changes.push((i, if broken { CommitStatus::Broken } else { CommitStatus::Kept }));
            }
        } else if c.text.starts_with("Not to sell") {
            let gone = world.player(p).is_some_and(|x| x.club_id != Some(club));
            if gone {
                changes.push((i, CommitStatus::Broken));
            } else if c.due.is_some_and(|d| d < today) {
                changes.push((i, CommitStatus::Kept));
            }
        } else if c.text.starts_with("A new contract") {
            let offered = career.talk.negotiations.iter().any(|n| n.player == p && n.opened >= c.made && !n.rounds.is_empty());
            if offered {
                changes.push((i, CommitStatus::Kept));
            } else if c.due.is_some_and(|d| d < today) {
                changes.push((i, CommitStatus::Broken));
            }
        } else if crate::career::tactics_lab::is_role_promise(&c.text) {
            // Kept once he is in the line-up in that role; broken if not by the date.
            if crate::career::tactics_lab::role_promise_kept(career, p, &c.text) {
                changes.push((i, CommitStatus::Kept));
            } else if c.due.is_some_and(|d| d < today) {
                changes.push((i, CommitStatus::Broken));
            }
        } else if c.due.is_some_and(|d| d < today) {
            changes.push((i, CommitStatus::Done));
        }
    }
    for (i, s) in changes {
        let who = career.talk.comms.commitments[i].who;
        let kind = career.talk.comms.commitments[i].kind;
        career.talk.comms.commitments[i].status = s;
        if kind == CommitKind::Promise {
            let what = career.talk.comms.commitments[i].text.to_lowercase();
            match s {
                CommitStatus::Broken => {
                    super::memory::remember(career, who, super::memory::Kind::PromiseBroken, &[Who::User], &format!("promise broken: {what}"), -5, 10)
                }
                CommitStatus::Kept => {
                    super::memory::remember(career, who, super::memory::Kind::PromiseKept, &[Who::User], &format!("promise kept: {what}"), 4, 8)
                }
                _ => {}
            }
            // A playing-time promise was already felt when the talking world
            // settled it (talk::events), so it is not felt twice here.
            let felt = career.talk.comms.commitments[i].text.starts_with("More football");
            match s {
                CommitStatus::Broken => {
                    if !felt {
                        relations::adjust(career, who, Who::User, -12, -4, 0);
                        if let Who::Player(p) = who {
                            career.talk.shift_mood(p, -10);
                        }
                    }
                    let text = format!("Promise broken: {}", career.talk.comms.commitments[i].text);
                    career.message(&career.talk.comms.commitments[i].who_name.clone(), "You broke a promise", text);
                    if let Who::Player(p) = who {
                        let what = career.talk.comms.commitments[i].text.clone();
                        crate::career::dynamics::promise_settled(world, career, p, false, &what);
                    }
                }
                CommitStatus::Kept => {
                    if !felt {
                        relations::adjust(career, who, Who::User, 5, 2, 0);
                    }
                    if let Who::Player(p) = who {
                        let what = career.talk.comms.commitments[i].text.clone();
                        crate::career::dynamics::promise_settled(world, career, p, true, &what);
                    }
                }
                _ => {}
            }
        }
    }
    for (player, pname, gained, played, mword, reward) in target_hits {
        let rmsg = match reward {
            TargetReward::NewContract => "Remember our agreement about a new contract — I'm ready to sit down whenever you are.",
            TargetReward::StartingSpot => "I've earned my place in the starting eleven, boss.",
        };
        career.message(
            &pname,
            "Target reached!",
            format!("Boss, that's {gained} {mword} in {played} games. {rmsg}"),
        );
        if reward == TargetReward::NewContract {
            commit_with_spec(
                world,
                career,
                Who::Player(player),
                CommitKind::Promise,
                "A new contract (target achieved)".into(),
                Some(today.add_days(30)),
                None,
                Some(PromiseSpec::NewContract { player }),
            );
        }
    }

    // New requests, checked once a day in a fixed order.
    let squad: Vec<(Id, i8, Option<Date>)> = world
        .squad(club)
        .map(|p| (p.id, career.talk.mood(p.id), if p.loan.is_none() { p.contract.as_ref().map(|c| c.expires) } else { None }))
        .collect();
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("requests-{today}")));
    for (id, mood, expires) in squad {
        let who = Who::Player(id);
        if mood <= -35 && rng.chance(0.15) {
            push_request(
                world,
                career,
                who,
                Subject::Transfer,
                "I'm not happy with how things are going for me. I need to talk about my future.".into(),
                7,
                mood <= -60,
                Method::FaceToFace,
                format!("future-{id}"),
            );
        }
        if let Some(e) = expires {
            let left = today.days_until(e);
            if (30..=150).contains(&left) && rng.chance(0.04) && !career.talk.negotiations.iter().any(|n| n.player == id && n.live()) {
                if let Some(agent) = world.player(id).and_then(|p| p.agent_id) {
                    let pn = name(world, career, who);
                    push_request(
                        world,
                        career,
                        Who::Agent(agent),
                        Subject::Contract,
                        format!("{pn}'s contract has {} months left. We should talk about where this is going.", (left / 30).max(1)),
                        10,
                        left <= 60,
                        Method::Phone,
                        format!("contract-{id}"),
                    );
                }
            }
        }
        if career.talk.promises.get(&id).is_some() && mood <= -10 && rng.chance(0.05) {
            push_request(
                world,
                career,
                who,
                Subject::Performance,
                "You promised me more football. I'm still waiting.".into(),
                5,
                false,
                Method::FaceToFace,
                format!("promise-{id}"),
            );
        }
    }
    // A coach after a bad run.
    let lost3 = {
        let mut res: Vec<bool> = career
            .season
            .fixtures
            .iter()
            .filter(|f| f.result.is_some() && (f.home == club || f.away == club))
            .map(|f| {
                let r = f.result.as_ref().unwrap();
                let (us, them) = if f.home == club { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
                us < them
            })
            .collect();
        let n = res.len();
        n >= 3 && res.drain(n - 3..).all(|l| l)
    };
    if lost3 && career.seat.manager {
        if let Some(s) = world
            .club_staff(club)
            .find(|s| s.role == StaffRole::AssistantManager)
            .or_else(|| world.club_staff(club).find(|s| s.role.base() == StaffRole::Coach))
        {
            let games = career.season.fixtures.iter().filter(|f| f.result.is_some()).count();
            push_request(
                world,
                career,
                Who::Staff(s.id),
                Subject::Tactics,
                "Three defeats in a row. Can we sit down at the training ground and look at what's going wrong?".into(),
                5,
                false,
                Method::FaceToFace,
                format!("slump-{games}"),
            );
        }
    }
    // The owner, when the manager seat is on thin ice.
    if !career.seat.owner && today.day == 2 {
        let conf = career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(50.0);
        if conf < 40.0 {
            if let Some(o) = world.club(club).map(|c| c.owner_id) {
                push_request(
                    world,
                    career,
                    Who::Owner(o),
                    Subject::Performance,
                    "Results are not where they need to be. Come and see me at the office.".into(),
                    7,
                    conf < 25.0,
                    Method::FaceToFace,
                    format!("board-{}-{}", today.year, today.month),
                );
            }
        }
    }

    let n = career.talk.comms.commitments.len();
    if n > KEEP_COMMITMENTS {
        career.talk.comms.commitments.drain(0..n - KEEP_COMMITMENTS);
    }
}

/// Marks a request answered (when a talk with that person starts).
pub fn answer_requests(career: &mut Career, who: Who) -> Option<Request> {
    let r = career.talk.comms.requests.iter_mut().find(|r| r.from == who && r.answered.is_none())?;
    r.answered = Some(true);
    Some(r.clone())
}

pub fn decline_request(career: &mut Career, id: u32) -> Result<(), String> {
    let r = career.talk.comms.requests.iter_mut().find(|r| r.id == id && r.answered.is_none()).ok_or("no such request")?;
    r.answered = Some(false);
    let who = r.from;
    relations::adjust(career, who, Who::User, -3, -1, 0);
    super::memory::remember(career, who, super::memory::Kind::Ignored, &[Who::User], "asked for a word and was turned away", -2, 4);
    Ok(())
}

// ------------------------------------------------------------ commitments

pub fn commit(world: &World, career: &mut Career, who: Who, kind: CommitKind, text: String, due: Option<Date>, conv: Option<u32>) -> u32 {
    commit_with_spec(world, career, who, kind, text, due, conv, None)
}

pub fn commit_with_spec(
    world: &World,
    career: &mut Career,
    who: Who,
    kind: CommitKind,
    text: String,
    due: Option<Date>,
    conv: Option<u32>,
    spec: Option<PromiseSpec>,
) -> u32 {
    commit_with_options(world, career, who, kind, text, due, conv, spec, None, None, true)
}

/// Records a commitment while allowing the caller to supply an explicit memory
/// kind / sentiment (derived from the NPC's actual tone & verdict) or defer
/// memory creation until an AI-led reaction finishes.
#[allow(clippy::too_many_arguments)]
pub fn commit_with_options(
    world: &World,
    career: &mut Career,
    who: Who,
    kind: CommitKind,
    text: String,
    due: Option<Date>,
    conv: Option<u32>,
    spec: Option<PromiseSpec>,
    mem_kind_override: Option<super::memory::Kind>,
    sentiment_override: Option<i8>,
    record_memory: bool,
) -> u32 {
    let id = career.talk.comms.next_commit;
    career.talk.comms.next_commit += 1;
    let status = if kind == CommitKind::Action && due.is_none() { CommitStatus::Done } else { CommitStatus::Open };
    let who_name = name(world, career, who);
    if record_memory {
        let (default_mk, default_e, i) = match kind {
            CommitKind::Promise => (super::memory::Kind::Promise, 2, 8),
            CommitKind::Action if text.starts_with("Leave") || text.starts_with("Time off") => (super::memory::Kind::Leave, 0, 5),
            CommitKind::Action => (super::memory::Kind::Talk, 0, 3),
        };
        let mk = mem_kind_override.unwrap_or(default_mk);
        let e = sentiment_override.unwrap_or(default_e);
        super::memory::remember_with_source(
            career,
            who,
            mk,
            &[Who::User],
            &format!("you said: {}", text.to_lowercase()),
            e,
            i,
            Some(format!("commit:{id}")),
        );
    }
    career.talk.comms.commitments.push(Commitment { id, who, who_name, kind, text, made: career.date, due, status, conv, spec });
    id
}

// --------------------------------------------------------- one-way messages

/// The feel of a one-way message.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Praise,
    Encourage,
    Wishes,
    Support,
    Criticise,
    Demand,
}

impl Tone {
    pub const ALL: [Tone; 6] = [Tone::Praise, Tone::Encourage, Tone::Wishes, Tone::Support, Tone::Criticise, Tone::Demand];
    pub fn label(self) -> &'static str {
        match self {
            Tone::Praise => "Praise",
            Tone::Encourage => "Encourage",
            Tone::Wishes => "Good wishes",
            Tone::Support => "Back them",
            Tone::Criticise => "Criticise",
            Tone::Demand => "Demand more",
        }
    }
    fn base(self) -> (i32, i32) {
        // (mood, trust)
        match self {
            Tone::Praise => (5, 2),
            Tone::Encourage => (3, 2),
            Tone::Wishes => (4, 3),
            Tone::Support => (4, 3),
            Tone::Criticise => (-7, -4),
            Tone::Demand => (-2, 0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub to: Who,
    pub method: Method,
    pub subject: Subject,
    pub tone: Tone,
    #[serde(default)]
    pub text: String,
    /// The go-between, for [`Method::Intermediary`].
    #[serde(default)]
    pub via: Option<Who>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Sent {
    pub notes: Vec<String>,
    pub reply: Option<String>,
    pub post: Option<Post>,
    pub fit: Fit,
}

/// Who could pass a message to `to`.
pub fn go_betweens(world: &World, career: &Career, to: Who) -> Vec<(Who, String)> {
    let mut out = Vec::new();
    match to {
        Who::Player(p) => {
            if let Some(a) = world.player(p).and_then(|x| x.agent_id) {
                out.push((Who::Agent(a), format!("{} (his agent)", name(world, career, Who::Agent(a)))));
            }
            if let Some(club) = world.player(p).and_then(|x| x.club_id) {
                if club == career.club_id {
                    // Senior teammates he gets on with: the most experienced first.
                    let mut mates: Vec<&crate::model::Player> = world
                        .squad(club)
                        .filter(|m| m.id != p && m.squad == SquadRole::Senior && m.position == world.player(p).map(|x| x.position).unwrap_or(m.position))
                        .collect();
                    if mates.is_empty() {
                        mates = world.squad(club).filter(|m| m.id != p && m.squad == SquadRole::Senior).collect();
                    }
                    mates.sort_by_key(|m| std::cmp::Reverse(world.age(&m.person)));
                    for m in mates.into_iter().take(2) {
                        out.push((Who::Player(m.id), format!("{} (teammate)", m.person.full_name())));
                    }
                    if let Some(s) = world.club_staff(club).find(|s| s.role == StaffRole::AssistantManager) {
                        out.push((Who::Staff(s.id), format!("{} (assistant manager)", s.person.full_name())));
                    }
                }
            }
        }
        Who::Staff(_) | Who::Owner(_) => {
            if let Some(s) = world.club_staff(career.club_id).find(|s| s.role == StaffRole::AssistantManager && Who::Staff(s.id) != to) {
                out.push((Who::Staff(s.id), format!("{} (assistant manager)", s.person.full_name())));
            }
        }
        _ => {}
    }
    out
}

/// Sends a one-way message: a call with good wishes, a word passed on by
/// someone else, a public post or a quote to the press.
pub fn send(world: &World, career: &mut Career, msg: Message) -> Result<Sent, String> {
    if career.sacked {
        return Err("This career is over.".into());
    }
    if msg.to == Who::User {
        return Err("Pick someone to talk to.".into());
    }
    if msg.method == Method::TeamMeeting || msg.method == Method::FaceToFace {
        return Err("Start a conversation for that.".into());
    }
    if msg.method == Method::Intermediary {
        let via = msg.via.ok_or("Pick who should pass it on.")?;
        if !go_betweens(world, career, msg.to).iter().any(|(w, _)| *w == via) {
            return Err("They cannot pass a message to that person.".into());
        }
    }
    let fit = fit(world, career, msg.to, msg.method, msg.subject);
    let to_name = name(world, career, msg.to);
    let (mood, trust) = msg.tone.base();
    let mut factor = fit.factor;
    let mut notes = Vec::new();
    // Public criticism stings twice as hard.
    if msg.method.public() && msg.tone == Tone::Criticise {
        factor *= 1.8;
        notes.push("Criticism in public hurts far more than in private.".into());
    }
    // A go-between who does not trust you bends the message.
    if let (Method::Intermediary, Some(via)) = (msg.method, msg.via) {
        let vt = relations::get(world, career, via, Who::User).trust;
        if vt < -10 {
            factor *= 0.3;
            notes.push(format!("{} did not pass it on very faithfully.", name(world, career, via)));
        } else {
            notes.push(format!("{} passed your message on.", name(world, career, via)));
        }
    }
    // Repeated messages wear thin.
    let lately = talks_lately(career, msg.to, 7) as f32;
    factor *= (1.0 - 0.2 * lately).max(0.3);
    let m = (mood as f32 * factor).round() as i32;
    let t = (trust as f32 * factor).round() as i32;
    if let Who::Player(p) = msg.to {
        if m != 0 {
            career.talk.shift_mood(p, m.clamp(-12, 10));
            notes.push(if m > 0 { format!("{to_name} appreciated it.") } else { format!("{to_name} was hurt by it.") });
        }
    }
    if t != 0 {
        relations::adjust(career, msg.to, Who::User, t, 0, 0);
    }
    note_contact(career, msg.to, msg.method);

    let mut post = None;
    if msg.method.public() {
        // The squad and the press read it too.
        let squad: i32 = match msg.tone {
            Tone::Criticise => -2,
            Tone::Praise | Tone::Support | Tone::Wishes => 1,
            _ => 0,
        };
        if squad != 0 {
            let ids: Vec<Id> = world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior && Who::Player(p.id) != msg.to).map(|p| p.id).collect();
            for id in ids {
                career.talk.shift_mood(id, squad);
            }
            notes.push(if squad > 0 { "The squad noticed, and liked it.".into() } else { "The dressing room did not like seeing that in public.".into() });
        }
        let text = if msg.text.trim().is_empty() {
            default_text(msg.tone, msg.subject, &to_name)
        } else {
            super::mentions::plain(&msg.text).chars().take(280).collect()
        };
        let who = super::user_title(world, career);
        let fact = match msg.method {
            Method::SocialMedia => format!("{} posted about {to_name}: \"{text}\"", capitalise(&who)),
            _ => format!("{} told the press about {to_name}: \"{text}\"", capitalise(&who)),
        };
        let mut d =
            Draft::new(Topic::Media, Scope::Public, if msg.tone == Tone::Criticise { 3 } else { 2 }, fact).about(msg.to).about(Who::User).club(career.club_id);
        if let Some(c) = club_of(world, career, msg.to) {
            if c != career.club_id {
                d = d.club(c);
            }
        }
        career.talk.add(career.date, d);
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("post-{}-{}", career.talk.comms.next_post, career.date)));
        let rep = world.club(career.club_id).map(|c| u32::from(c.reputation)).unwrap_or(50);
        let likes = match msg.tone {
            Tone::Criticise => rng.range_u32(rep * 2, rep * 6),
            _ => rng.range_u32(rep * 10, rep * 40),
        };
        let replies = fan_replies(msg.tone, &to_name, &mut rng);
        let id = career.talk.comms.next_post;
        career.talk.comms.next_post += 1;
        let p = Post { id, date: career.date, method: msg.method, about: Some(msg.to), about_name: Some(to_name.clone()), text: text.clone(), likes, replies };
        career.talk.comms.posts.push(p.clone());
        let n = career.talk.comms.posts.len();
        if n > KEEP_POSTS {
            career.talk.comms.posts.drain(0..n - KEEP_POSTS);
        }
        if msg.method == Method::SocialMedia {
            use crate::career::kickfeed::{self, Author, Draft as KfDraft, PostKind, Tone as KfTone};
            let kf_tone = match msg.tone {
                Tone::Criticise => KfTone::Angry,
                Tone::Demand => KfTone::Critical,
                Tone::Praise | Tone::Wishes | Tone::Support | Tone::Encourage => KfTone::Happy,
            };
            let kf = KfDraft::new(Author::Club(career.club_id), PostKind::Social, kf_tone, text, 3).topic("manager post");
            kickfeed::publish(world, career, kf);
        }
        post = Some(p);
    }
    let reply = match (msg.method, msg.tone) {
        (Method::Phone, Tone::Wishes) => Some("That's really kind of you to call. Thank you.".to_string()),
        (Method::Phone, Tone::Criticise) => Some("...Right. I hear you.".to_string()),
        (Method::Phone, _) => Some("Thanks for letting me know.".to_string()),
        _ => None,
    };
    Ok(Sent { notes, reply, post, fit })
}

fn default_text(tone: Tone, subject: Subject, to: &str) -> String {
    match (tone, subject) {
        (Tone::Wishes, Subject::Welfare) => format!("Get well soon, {to}. Everyone at the club is behind you."),
        (Tone::Wishes, _) => format!("Happy birthday, {to}! Have a great day."),
        (Tone::Praise, _) => format!("Brilliant from {to} lately. Keep it up."),
        (Tone::Encourage, _) => format!("Keep going, {to}. Your time is coming."),
        (Tone::Support, _) => format!("Full support for {to}. We're right behind you."),
        (Tone::Criticise, _) => format!("{to} needs to do much better. Not good enough."),
        (Tone::Demand, _) => format!("We expect more from {to}, starting this week."),
    }
}

fn fan_replies(tone: Tone, to: &str, rng: &mut Rng) -> Vec<String> {
    let first = to.split(' ').next().unwrap_or(to);
    let pool: Vec<String> = match tone {
        Tone::Criticise => vec![
            "Wow, calling him out in public?".into(),
            "Should've kept that in the dressing room.".into(),
            format!("About time someone said it about {first}."),
            "This won't end well.".into(),
        ],
        Tone::Wishes => {
            vec![format!("Get well soon {first}!"), "Class from the club.".into(), format!("Legend. Happy birthday {first}!"), "Love to see it.".into()]
        }
        _ => vec![format!("{first} deserves it!"), "Great message.".into(), "Up the club!".into(), "Classy.".into()],
    };
    let mut v = pool;
    rng.shuffle(&mut v);
    v.truncate(2);
    v
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
