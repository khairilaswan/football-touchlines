//! Conversations: press conferences, agent calls and one-to-one chats.
//!
//! The player either picks an approach (praise him, promise minutes, ask
//! about other clubs) or types freely; free text is matched to an approach.
//! The rules here decide what the approach changes, the same with or without
//! AI. A language model, if configured, words the NPC's reply and may add a
//! small, capped nudge through a validated intent; it can never touch money,
//! contracts or results.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::comms::{self, Method, Place, Subject};
use super::facts::{Draft, Scope, Topic, Truth};
use super::mentions::{self, Mention};
use super::prompt::{self, Prompt};
use super::{name, relations, role_text, Who};
use crate::career::market::{self, Role, Stage};
use crate::career::{agenda, Career, FixtureKind};
use crate::date::Date;
use crate::model::{Id, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};

crate::knobs! {
    KNOBS in "chat", group "talk", section "Private chats";
    /// Most a single conversation can move a mood (or the squad's mood).
    pub MOOD_CAP: i32 = 15;
    /// Most a single conversation can move a mood (or the squad's mood).
    pub SQUAD_CAP: i32 = 6;
    /// Most an agent will come down on wages through talk, per season.
    pub CONCESSION_CAP: u8 = 8;
}
const KEEP_CONVERSATIONS: usize = 30;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kind {
    Press {
        fixture: Option<u32>,
    },
    Agent {
        player: Id,
    },
    Player {
        player: Id,
    },
    /// One of the club's staff.
    Staff {
        staff: Id,
    },
    /// The club's owner (for a manager or director).
    Owner {
        owner: Id,
    },
    /// A team meeting with the whole senior squad.
    Team,
    /// Parent or guardian of a youth / U19 player.
    Guardian {
        player: Id,
    },
    /// Transfer negotiator representing another club (selling or buying) for a player.
    ClubRep {
        player: Id,
        club: Id,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Approach {
    PromiseMinutes,
    Praise,
    Criticise,
    AskFuture,
    Reassure,
    SellProject,
    Hardball,
    AskInterest,
    Flatter,
    Calm,
    Confident,
    BackPlayers,
    BlamePlayers,
    Deflect,
    /// Ask a coach or scout about someone (mention them with @).
    AskReport,
    /// Ask a scout to watch a player or club.
    ScoutRequest,
    /// Question a scout's rating of a player (mention him with @).
    ChallengeRating,
    DiscussTactics,
    AskBudget,
    AskSupport,
    Motivate,
    Demand,
    /// Press: a joke to take the heat out of the room.
    Humour,
    /// Press: a dig at the next opponent.
    MindGames,
    /// Swearing at or abusing the person spoken to (read from the words,
    /// never offered as a button).
    Abuse,
    Other,
    Goodbye,
}

impl Approach {
    pub fn label(self) -> &'static str {
        match self {
            Approach::PromiseMinutes => "Promise more football",
            Approach::Praise => "Praise his form",
            Approach::Criticise => "Criticise his attitude",
            Approach::AskFuture => "Ask about his future",
            Approach::Reassure => "Reassure him",
            Approach::SellProject => "Sell the club's plans",
            Approach::Hardball => "Play hardball",
            Approach::AskInterest => "Ask who else is interested",
            Approach::Flatter => "Build rapport",
            Approach::Calm => "Keep it calm",
            Approach::Confident => "Sound confident",
            Approach::BackPlayers => "Back the players",
            Approach::BlamePlayers => "Criticise the players",
            Approach::Deflect => "Deflect the question",
            Approach::AskReport => "Ask for a report",
            Approach::ScoutRequest => "Ask them to scout someone",
            Approach::ChallengeRating => "Question their rating",
            Approach::DiscussTactics => "Talk tactics",
            Approach::AskBudget => "Ask for more money",
            Approach::AskSupport => "Ask for backing",
            Approach::Motivate => "Fire them up",
            Approach::Demand => "Demand higher standards",
            Approach::Humour => "Crack a joke",
            Approach::MindGames => "Play mind games",
            Approach::Abuse => "Swear at them",
            Approach::Other => "Say something else",
            Approach::Goodbye => "End the conversation",
        }
    }
}

impl Approach {
    /// Asking about someone else can be done again for each name.
    pub fn repeatable(self) -> bool {
        matches!(self, Approach::AskReport | Approach::ScoutRequest | Approach::ChallengeRating)
    }

    /// The button label for this kind of talk.
    pub fn label_for(self, kind: Kind) -> &'static str {
        match (kind, self) {
            (Kind::Staff { .. }, Approach::Praise) => "Praise their work",
            (Kind::Staff { .. }, Approach::Criticise) => "Criticise their work",
            (Kind::Team, Approach::Praise) => "Praise the team",
            (Kind::Owner { .. }, Approach::Confident) => "Sound confident",
            (Kind::Guardian { .. }, Approach::SellProject) => "Pitch the academy pathway",
            (Kind::Guardian { .. }, Approach::Reassure) => "Reassure about welfare & education",
            (Kind::ClubRep { .. }, Approach::AskInterest) => "Ask their real price",
            (Kind::ClubRep { .. }, Approach::SellProject) => "Pitch instalments & sell-on",
            (Kind::ClubRep { .. }, Approach::Hardball) => "Hold firm on valuation",
            (Kind::ClubRep { .. }, Approach::Flatter) => "Build club rapport",
            _ => self.label(),
        }
    }
}

pub fn approaches(kind: Kind) -> Vec<Approach> {
    use Approach::*;
    match kind {
        Kind::Player { .. } => vec![PromiseMinutes, Praise, Criticise, AskFuture, Reassure, Goodbye],
        Kind::Agent { .. } => vec![SellProject, Hardball, AskInterest, Flatter, Goodbye],
        Kind::ClubRep { .. } => vec![AskInterest, SellProject, Hardball, Flatter, Goodbye],
        Kind::Press { .. } => vec![Calm, Confident, BackPlayers, BlamePlayers, Deflect, Humour, MindGames],
        Kind::Staff { .. } => vec![AskReport, ScoutRequest, ChallengeRating, DiscussTactics, Praise, Criticise, Goodbye],
        Kind::Owner { .. } => vec![Confident, AskSupport, AskBudget, Goodbye],
        Kind::Team => vec![Motivate, Demand, Praise, DiscussTactics, Goodbye],
        Kind::Guardian { .. } => vec![SellProject, Reassure, AskFuture, Flatter, Goodbye],
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Turn {
    pub user: bool,
    pub text: String,
    #[serde(default)]
    pub tone: Option<String>,
    /// Worded by a language model rather than a template.
    #[serde(default)]
    pub by_ai: bool,
    /// What changed, in words ("He looks happier.").
    #[serde(default)]
    pub note: Option<String>,
    /// Who said it, in a meeting with several people (and stamped on 1-on-1 NPC turns for immutability).
    #[serde(default)]
    pub speaker: Option<String>,
    /// Immutable speaker identity for avatar/link resolution even after a room target switch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_who: Option<Who>,
    /// How fast it was said, as the model marked it ("slow", "fast"), for the voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pace: Option<String>,
    /// How they took what was said, -2 (angry) to +2 (delighted), for the
    /// mood ring round their picture. None: no reaction to show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<i8>,
    /// Compact stat-shift pills (e.g. ("Morale", -2), ("Respect", 1)) shown below the bubble (U7.6 Slide 6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deltas: Vec<(String, i32)>,
    /// Short micro-reasons parallel to `deltas` explaining why each shift occurred.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub delta_reasons: Vec<String>,
    /// Optional previous quote being called back in a press conference (C1.21).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    /// Optional screen, profile, or comparison pulled up during this turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<super::screen::ScreenCue>,
    /// Optional transfer or loan offer proposed in chat (clickable "Load into Offer Form").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_offer: Option<super::verdict::SuggestedOffer>,
    /// Optional tactical change proposed by own-club staff (clickable "Apply tactic").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_tactic: Option<super::verdict::SuggestedTactic>,
}

/// How someone took an exchange, from what it moved: -2 (angry) to +2
/// (delighted). Wanting to wrap up or sulking shows as at least a frown.
pub fn reaction(mood: i32, trust: i32, respect: i32, squad: i32, strained: bool) -> i8 {
    let sum = mood + trust + respect + squad;
    let r: i8 = match sum {
        s if s >= 6 => 2,
        s if s >= 1 => 1,
        0 => 0,
        s if s > -6 => -1,
        _ => -2,
    };
    if strained {
        r.min(-1)
    } else {
        r
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Conversation {
    pub id: u32,
    pub kind: Kind,
    pub with: Who,
    pub with_name: String,
    pub date: Date,
    pub turns: Vec<Turn>,
    pub open: bool,
    #[serde(default)]
    pub used: Vec<Approach>,
    #[serde(default)]
    pub mood_moved: i32,
    #[serde(default)]
    pub concession: u8,
    #[serde(default)]
    pub revealed: Vec<u32>,
    /// Press questions still to ask.
    #[serde(default)]
    pub questions: Vec<String>,
    #[serde(default)]
    pub quotes: Vec<(Approach, String)>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub promised: bool,
    /// How and where the talk happens, and what it is about.
    #[serde(default)]
    pub method: Method,
    #[serde(default)]
    pub subject: Subject,
    #[serde(default)]
    pub place: Place,
    /// The player forced the talk as urgent.
    #[serde(default)]
    pub urgent: bool,
    /// Exchanges left before the other side has had enough.
    #[serde(default = "full_patience")]
    pub patience: i32,
    #[serde(default = "full_patience")]
    pub patience_max: i32,
    /// Why they would not talk, when they refused.
    #[serde(default)]
    pub refused: Option<String>,
    /// The other side ended it.
    #[serde(default)]
    pub ended_by_them: bool,
    /// With a player under contract at another club, and nobody has mentioned a move.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub small_talk: bool,
    /// Everyone and everything mentioned so far.
    #[serde(default)]
    pub mentions: Vec<Mention>,
    /// Promises made and actions taken, as they happened.
    #[serde(default)]
    pub log: Vec<LogEntry>,
    /// The request this talk answers.
    #[serde(default)]
    pub request: Option<u32>,
    /// Contract talks opened from here.
    #[serde(default)]
    pub negotiation: Option<u32>,
    /// How well the method, subject and place fit (multiplies effects).
    #[serde(default = "one")]
    pub fit: f32,
    /// Time in the diary was taken when it started (face to face), so the
    /// end takes the rest.
    #[serde(default)]
    pub timed: bool,
    /// A meeting with several people.
    #[serde(default)]
    pub room: Option<Room>,
    /// The player walked away before it ended.
    #[serde(default)]
    pub walked_out: bool,
    /// Exchanges since their patience (or the room's) ran out.
    #[serde(default)]
    pub strain: u8,
    /// How they are taking it once patience has gone ("wants to wrap up", "sulking").
    #[serde(default)]
    pub state: Option<String>,
    /// A press conference: the reporters, their questions and the room.
    #[serde(default)]
    pub presser: Option<super::press::Presser>,
    /// How far AI verdicts have moved each change in this chat (for the
    /// per-chat caps in [`super::verdict`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_moved: BTreeMap<String, f64>,
    /// Snapshot of tactical/training board taken at start or last turn so docked talks notice live edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_snapshot: Option<super::screen::BoardSnapshot>,
    /// Snapshot of open Transfer Room offer draft & live deal state so docked talks notice bid tweaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deal_snapshot: Option<super::screen::DealSnapshot>,
    /// Reactive tension (-5 warm/engaged to +5 frustrated/angry), decoupled from session length.
    #[serde(default)]
    pub tension: i32,
    /// True for collaborative working sessions (e.g. own club staff / docked sessions) without a turn countdown.
    #[serde(default)]
    pub working_session: bool,
    /// Manager asked to keep this talk private / off the record.
    #[serde(default)]
    pub confidential: bool,
    /// Tracking whether the main issue/request behind this talk has been resolved.
    #[serde(default)]
    pub resolution: super::quick::Resolution,
    /// Short label for the tracked issue (e.g. "Playing time", "Clearing the air").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution_note: Option<String>,
    /// True for brief tunnel / touchline / training-ground micro-encounters (no patience bar, no diary cost).
    #[serde(default)]
    pub micro: bool,
    /// Setting label for micro-encounters (e.g. "Match tunnel", "Physio room").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub micro_label: Option<String>,
    /// Guard preventing duplicate post-conversation AI summary memory writes for the same chat.
    #[serde(default)]
    pub ai_summarised: bool,
}

/// A meeting: several people in one conversation. Each reply comes from
/// one of them (the one mentioned, or the one the subject suits best).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Room {
    /// The diary entry (0 for ad-hoc team/mediation meetings not linked to a diary entry).
    pub entry: u32,
    pub title: String,
    /// What kind of talk the meeting is, for the approaches on offer.
    pub base: Kind,
    pub members: Vec<Member>,
    /// Who leads for the other side (the captain, the owner, the assistant).
    pub lead: Who,
    /// Summary of agenda item(s) raised in this meeting.
    #[serde(default)]
    pub raised: Option<String>,
    /// Agenda topics already raised (up to 3 per meeting, C1.7).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raised_topics: Vec<agenda::Topic>,
    /// The person the player picked to talk to in the room list.
    #[serde(default)]
    pub pinned: Option<Who>,
    /// The last person the player spoke to in particular.
    #[serde(default)]
    pub addressed: Option<Who>,
    /// Who answered last.
    #[serde(default)]
    pub last_speaker: Option<Who>,
    /// How the last speaker was chosen.
    #[serde(default)]
    pub how: Option<super::room::How>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Member {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub patience: i32,
    pub patience_max: i32,
    /// Walked out of the meeting.
    #[serde(default)]
    pub left: bool,
    /// Exchanges since their patience ran out.
    #[serde(default)]
    pub strain: u8,
    /// How they are taking it ("wants to wrap up", "sulking", "stormed out").
    #[serde(default)]
    pub state: Option<String>,
    /// Per-member verdict totals so each attendee has their own cap in a meeting (C1.6).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_moved: BTreeMap<String, f64>,
    /// Per-member mood moved in this meeting (C1.6).
    #[serde(default)]
    pub mood_moved: i32,
    /// Individual reactive tension (-5 to +5) in a meeting.
    #[serde(default)]
    pub tension: i32,
    /// Turn index in `Conversation::turns` when this member entered the room
    /// (0 for original participants / legacy saves).
    #[serde(default)]
    pub joined_at_turn: usize,
}

fn full_patience() -> i32 {
    12
}

fn one() -> f32 {
    1.0
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    /// A promise the player made.
    Promise,
    /// Something done there and then.
    Action,
    Info,
    Warning,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LogEntry {
    pub kind: LogKind,
    pub text: String,
}

/// How a talk starts.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Opening {
    #[serde(default)]
    pub method: Method,
    #[serde(default)]
    pub subject: Subject,
    /// Force the talk: they cannot refuse, but they judge whether it was urgent.
    #[serde(default)]
    pub urgent: bool,
    /// True when the other person called or approached us (e.g. answering an incoming call).
    #[serde(default)]
    pub initiated_by_them: bool,
    /// Why they called or approached us, carried from the incoming call when available.
    #[serde(default)]
    pub incoming_reason: Option<String>,
    /// Explicit press conference occasion (e.g. "New appointment", "Signing unveiling", "Pre-match").
    #[serde(default)]
    pub occasion: Option<String>,
    /// The new player whom a press conference is for.
    #[serde(default)]
    pub guest: Option<Who>,
}

impl Opening {
    pub fn default_for(kind: Kind) -> Opening {
        let (method, subject) = match kind {
            Kind::Agent { .. } | Kind::ClubRep { .. } => (Method::Phone, Subject::Contract),
            Kind::Team => (Method::TeamMeeting, Subject::Performance),
            Kind::Press { .. } => (Method::Media, Subject::Performance),
            _ => (Method::FaceToFace, Subject::General),
        };
        Opening { method, subject, urgent: false, initiated_by_them: false, incoming_reason: None, occasion: None, guest: None }
    }
}

/// A reply from a language model, before validation.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct NpcReply {
    pub reply: String,
    #[serde(default)]
    pub tone: Option<String>,
    /// How fast it is said ("slow", "normal", "fast"), for the voice.
    #[serde(default)]
    pub pace: Option<String>,
    #[serde(default)]
    pub intent: Option<Intent>,
    /// Someone else in the room chipping in, when the turn asked for it.
    #[serde(default)]
    pub aside: Option<String>,
    /// A press conference: the next question, in the reporter's words.
    #[serde(default)]
    pub question: Option<String>,
    /// AI-led chats: what changed, as the model judged it (read by
    /// [`super::verdict::read`]).
    #[serde(default)]
    pub changes: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Intent {
    pub kind: String,
    #[serde(default)]
    pub value: Option<f64>,
    #[serde(default)]
    pub fact: Option<u32>,
}

/// Everything the app needs to ask a model for the next reply.
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub approach: Approach,
    pub prompt: Prompt,
    /// The template reply, used if the model is off, slow or broken.
    pub fallback: String,
    /// The model decides the reaction and returns a verdict (see
    /// [`super::verdict`]); apply with [`apply_led`].
    #[serde(default)]
    pub led: bool,
}

/// Someone still waiting to have their say.
#[derive(Debug, Clone, Serialize)]
pub struct Unheard {
    pub who: Who,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SuggestedReply {
    pub tone: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConversationView {
    #[serde(flatten)]
    pub conv: Conversation,
    pub with_role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_name: Option<String>,
    pub approaches: Vec<(Approach, String)>,
    /// Things the player can do from here (grant leave, open contract talks).
    pub actions: Vec<super::actions::ActionDef>,
    /// In a meeting: the agenda items that can still be raised.
    pub agenda_items: Vec<(agenda::Topic, String, String)>,
    /// People who would feel unheard if the player ended it now.
    pub unheard: Vec<Unheard>,
    /// Shared language clarity: "clear", "limited", or "barrier".
    pub language_status: String,
    /// Human-readable note when there is a language barrier or translator.
    pub language_note: Option<String>,
    /// Active language course label for this NPC, if any.
    pub language_course: Option<String>,
    /// Quick tone-aware reply suggestions the user can click to send or edit.
    pub suggested_replies: Vec<SuggestedReply>,
    /// Pre-meeting Assistant Manager briefing bullets for meetings, owner talks, and negotiations (C1.22).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub briefing: Vec<String>,
    /// Context-aware reception/deal/working/room status meter replacing the raw countdown bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meter: Option<super::quick::ConversationMeter>,
    /// Standing, open promises, recent memories, and discovered personality tells for the focused person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<super::quick::StandingCard>,
    /// Live priorities checklist for Agent, ClubRep, Guardian, and transfer/contract Player talks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub priorities: Vec<super::quick::DealPriority>,
    /// Club staff and players who can be pulled straight into this conversation ("+ Bring in").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bring_in: Vec<super::quick::BringInCandidate>,
}

fn build_briefing(world: &World, career: &Career, conv: &Conversation) -> Vec<String> {
    if !conv.open || matches!(conv.kind, Kind::Press { .. }) {
        return Vec::new();
    }
    let club = career.club_id;
    let mut out = Vec::new();
    let base = base_kind(conv);
    let is_room = conv.room.is_some();
    if !is_room && !matches!(base, Kind::Owner { .. } | Kind::Agent { .. } | Kind::ClubRep { .. }) {
        return out;
    }
    match base {
        Kind::Team => {
            let unhappy = world.squad(club).filter(|p| p.squad == SquadRole::Senior && career.talk.mood(p.id) <= -20).count();
            if unhappy > 0 {
                out.push(format!("{unhappy} senior player{} currently unhappy — watch for pushback.", if unhappy == 1 { " is" } else { "s are" }));
            } else {
                let seniors: Vec<i32> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| i32::from(career.talk.mood(p.id))).collect();
                let avg = if seniors.is_empty() { 0 } else { seniors.iter().sum::<i32>() / seniors.len() as i32 };
                out.push(format!(
                    "Dressing room mood is {} (avg {:+}) — no major grievances heading in.",
                    if avg >= 20 { "high" } else if avg >= 0 { "settled" } else { "fragile" },
                    avg
                ));
            }
            let open_p = career
                .talk
                .comms
                .commitments
                .iter()
                .filter(|c| c.kind == comms::CommitKind::Promise && c.status == comms::CommitStatus::Open)
                .count();
            if open_p > 0 {
                out.push(format!("{open_p} open promise{} still being watched by the dressing room.", if open_p == 1 { " is" } else { "s are" }));
            }
            if let Some(won) = last_result(career) {
                out.push(if won {
                    "Coming off a win — heavy criticism may land poorly.".into()
                } else {
                    "Coming off a setback — the squad expects firm direction.".into()
                });
            }
        }
        Kind::Owner { .. } => {
            let conf = career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(50.0).round() as i32;
            out.push(format!(
                "Board confidence sits at {conf}% ({}).",
                if conf >= 65 { "secure" } else if conf >= 45 { "steady" } else { "fragile" }
            ));
            if let Some(cl) = world.club(club) {
                out.push(format!("Club balance: £{:.1}M.", cl.finances.balance as f64 / 1_000_000.0));
            }
        }
        Kind::Staff { .. } if is_room => {
            let injured = world.squad(club).filter(|p| career.players.get(&p.id).is_some_and(|s| s.injury_days > 0)).count();
            let fatigued = world
                .squad(club)
                .filter(|p| career.players.get(&p.id).is_some_and(|s| s.injury_days == 0 && s.condition < 0.80))
                .count();
            if injured > 0 || fatigued > 0 {
                out.push(format!("Squad fitness: {injured} injured, {fatigued} fatigued (<80%)."));
            }
            let reports = career.scouting.opinions.len();
            if reports > 0 {
                out.push(format!("{reports} scouting opinion{} on file — @mention a player for a view.", if reports == 1 { "" } else { "s" }));
            }
        }
        Kind::Agent { player } => {
            if let Some(p) = world.player(player) {
                let soften = career.talk.softening.get(&player).copied().unwrap_or(0);
                if soften > 0 {
                    out.push(format!("Agent already softened wages by {soften}% this season (cap {}%).", CONCESSION_CAP()));
                }
                if let Some(ag) = p.agent_id.and_then(|aid| world.agents.iter().find(|a| a.id == aid)) {
                    if ag.greed >= 65 {
                        out.push("Agent is money-driven — hardball risks losing trust.".into());
                    } else if ag.personality.honesty < 35 {
                        out.push("Agent has a reputation for bluffing rival interest.".into());
                    }
                }
            }
        }
        Kind::ClubRep { player, club: rep_club } => {
            if let Some(p) = world.player(player) {
                let pname = p.person.full_name();
                if p.club_id == Some(club) {
                    out.push(format!("Negotiating an outgoing move for {pname}."));
                } else {
                    let asking = crate::career::market::asking_price(world, career, p);
                    out.push(format!("Current valuation for {pname}: ~£{:.1}m.", asking as f64 / 1_000_000.0));
                    let adj = career.talk.fee_adj(player);
                    if adj < 0 {
                        out.push(format!("Their stance has softened by {}% in talks.", -adj));
                    } else if adj > 0 {
                        out.push(format!("Their stance hardened (+{adj}%) — tread carefully."));
                    }
                }
            }
            if let Some(c) = world.club(rep_club) {
                if c.finances.balance < 0 {
                    out.push(format!("{} are running a deficit — upfront cash may tempt them.", c.name));
                }
            }
        }
        Kind::Player { .. } if is_room => {
            out.push("Mediation room: address either player by name or click them in the room list.".into());
        }
        _ => {}
    }
    out.truncate(3);
    out
}

/// Resolves the active conversation target for quick-reply chips and suggestions:
/// uses the pinned room member when someone is pinned, keeps `Kind::Team` for
/// unpinned team meetings, and follows the active speaker in promoted rooms.
fn focused_room_conv(conv: &Conversation) -> Conversation {
    let Some(r) = &conv.room else {
        return conv.clone();
    };
    if let Some(pinned) = r.pinned {
        let idx = r.members.iter().position(|m| m.who == pinned && !m.left);
        let mut target = seated(conv, idx);
        if matches!(target.kind, Kind::Team) {
            target.kind = match target.with {
                Who::Player(pid) => Kind::Player { player: pid },
                Who::Staff(sid) => Kind::Staff { staff: sid },
                Who::Owner(oid) => Kind::Owner { owner: oid },
                _ => target.kind,
            };
        }
        return target;
    }
    if matches!(r.base, Kind::Team) {
        let mut team_conv = conv.clone();
        team_conv.kind = Kind::Team;
        return team_conv;
    }
    let focus_who = r.last_speaker.unwrap_or(r.lead);
    let idx = r.members.iter().position(|m| m.who == focus_who && !m.left);
    seated(conv, idx)
}

fn is_scouting_staff_role(role: StaffRole) -> bool {
    matches!(
        role,
        StaffRole::Scout
            | StaffRole::ChiefScout
            | StaffRole::RecruitmentAnalyst
            | StaffRole::DirectorOfFootball
            | StaffRole::TechnicalDirector
    )
}

fn build_suggestions(world: &World, career: &Career, conv: &Conversation) -> Vec<SuggestedReply> {
    if !conv.open {
        return Vec::new();
    }
    let focused = focused_room_conv(conv);
    let first = focused.with_name.split_whitespace().next().unwrap_or("mate");
    match focused.kind {
        Kind::Player { player } => {
            let mood = career.talk.mood(player);
            let cond = career.players.get(&player).map(|s| s.condition).unwrap_or(1.0);
            let mut out = vec![
                SuggestedReply { tone: "encouraging".into(), text: format!("You've been working hard, {first} — keep pushing and your chance is there.") },
                SuggestedReply { tone: "calm".into(), text: format!("How are you feeling about your role in the squad right now, {first}?") },
                SuggestedReply { tone: "assertive".into(), text: format!("I need more intensity from you on the training pitch — stay late for extra training this week.") },
            ];
            if cond < 0.72 || mood < -10 {
                out.push(SuggestedReply { tone: "warm".into(), text: format!("You look worn out, {first}. Take a few days off and come back fresh.") });
            } else {
                out.push(SuggestedReply { tone: "passionate".into(), text: format!("We need big performances from you in the next games, {first} — step up and lead!") });
            }
            if super::shared_language_clarity(world, career, focused.with).status != "clear" {
                out.push(SuggestedReply { tone: "calm".into(), text: format!("Let's get you enrolled in a club language course so communication gets easier.") });
            }
            out
        }
        Kind::Staff { staff } => {
            let own = world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id));
            if own {
                vec![
                    SuggestedReply { tone: "calm".into(), text: "Give me an honest assessment of where we can improve before the next match.".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "Great work on the training ground lately — keep raising the standard.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "I want sharper preparation and clearer reports heading into this week.".into() },
                ]
            } else {
                vec![
                    SuggestedReply { tone: "warm".into(), text: "Good to catch up — how are preparations going at your end?".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "I've admired the work you're doing with your squad lately.".into() },
                    SuggestedReply { tone: "calm".into(), text: "Always good to trade notes away from the touchline — best of luck for the season.".into() },
                ]
            }
        }
        Kind::Agent { .. } => vec![
            SuggestedReply { tone: "calm".into(), text: "Let's be realistic about wages and find a structure that works for both sides.".into() },
            SuggestedReply { tone: "encouraging".into(), text: "Your client will be a central part of our project here — that's worth a lot.".into() },
            SuggestedReply { tone: "assertive".into(), text: "We won't overpay. Come down on the demands or we move on to other targets.".into() },
        ],
        Kind::ClubRep { player, .. } => {
            let pname = world.player(player).map(|p| p.person.last_name.clone()).unwrap_or_else(|| "him".into());
            vec![
                SuggestedReply { tone: "calm".into(), text: format!("Tell me straight — what exact fee and structure gets a deal done for {pname}?") },
                SuggestedReply { tone: "encouraging".into(), text: format!("We're ready to structure instalments plus a sell-on clause if you can meet us on the headline fee for {pname}.") },
                SuggestedReply { tone: "assertive".into(), text: format!("Your current asking price for {pname} is above market value — meet us halfway or we move on.") },
            ]
        }
        Kind::Owner { owner } => {
            let own = world.club(career.club_id).map(|c| c.owner_id) == Some(owner);
            if own {
                vec![
                    SuggestedReply { tone: "calm".into(), text: "We're building steadily on the pitch and keeping the finances healthy.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "If we want to compete at the top, we need extra backing in the next window.".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "The dressing room is right behind the plan — stick with us and results will follow.".into() },
                ]
            } else {
                vec![
                    SuggestedReply { tone: "warm".into(), text: "Pleasure to meet you — appreciate the hospitality.".into() },
                    SuggestedReply { tone: "calm".into(), text: "You've got an ambitious project going here — how are you feeling about the season ahead?".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "Always good to speak with people running the game at the top level.".into() },
                ]
            }
        }
        Kind::Press { .. } => {
            use super::press::Angle;
            // Nobody has asked anything yet.
            if conv.presser.as_ref().is_some_and(|p| !p.hands.is_empty()) {
                return vec![];
            }
            // A question for whoever sits beside the manager: what stepping in sounds like.
            if let Some(g) = conv.presser.as_ref().filter(|p| p.current.as_ref().is_some_and(|q| q.to_guest)).and_then(|p| p.guest.as_ref()) {
                return vec![
                    SuggestedReply { tone: "calm".into(), text: format!("Let me take that one. {} is here to talk about football, and so am I.", g.first) },
                    SuggestedReply { tone: "encouraging".into(), text: format!("I'll answer that for {}. We're delighted with what we see every day.", g.first) },
                    SuggestedReply { tone: "annoyed".into(), text: format!("That's not a fair question to put to {}. Ask me instead.", g.first) },
                ];
            }
            let occ = conv.presser.as_ref().map(|p| p.occasion.to_lowercase()).unwrap_or_default();
            let is_post = occ.contains("post");
            let cur_q = conv.presser.as_ref().and_then(|p| p.current.as_ref());
            let angle = cur_q.map(|q| q.angle);
            let q_low = cur_q.map(|q| q.text.to_lowercase()).unwrap_or_default();
            let is_community_q = [
                "food bank",
                "charity",
                "community",
                "hospital",
                "school",
                "fundrais",
                "volunteer",
                "donat",
                "off the pitch",
            ]
            .iter()
            .any(|w| q_low.contains(w));
            if is_community_q {
                return vec![
                    SuggestedReply { tone: "encouraging".into(), text: "We're really proud of him — that kind of work in the community says everything about his character.".into() },
                    SuggestedReply { tone: "calm".into(), text: "Football clubs belong to their local community, and it's brilliant to see our players giving back.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "He sets a great example for the whole dressing room, both on and off the pitch.".into() },
                    SuggestedReply { tone: "cautious".into(), text: "Full credit goes to him personally — we always support the lads getting involved locally.".into() },
                ];
            }
            let mut suggestions = match angle {
                Some(Angle::Tactics) => vec![
                    SuggestedReply { tone: "calm".into(), text: "We've been refining our shape in training and we'll adapt where needed.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "We have a clear tactical plan and we're sticking to our principles.".into() },
                    SuggestedReply { tone: "cautious".into(), text: "I won't reveal our tactical tweaks before kick-off, but we have options.".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "The squad understands what we want on the ball and out of possession.".into() },
                ],
                Some(Angle::Transfers) => vec![
                    SuggestedReply { tone: "calm".into(), text: "Our scouting team is always working, and we'll act if the right player is available.".into() },
                    SuggestedReply { tone: "cautious".into(), text: "I won't name individual transfer targets out of respect to other clubs.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "Anyone we bring in has to improve the starting XI straight away.".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "Right now my focus is getting the best out of the players already here.".into() },
                ],
                Some(Angle::Player | Angle::DressingRoom | Angle::Discipline) => vec![
                    SuggestedReply { tone: "encouraging".into(), text: "He's working hard in training and knows he has my full backing.".into() },
                    SuggestedReply { tone: "calm".into(), text: "Selection and standards are always decided on the training pitch.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "Every player here knows the level required to earn and keep their shirt.".into() },
                    SuggestedReply { tone: "cautious".into(), text: "Conversations about individual players stay inside the dressing room.".into() },
                ],
                Some(Angle::Injuries) => vec![
                    SuggestedReply { tone: "calm".into(), text: "The medical team is managing recovery carefully and we won't rush anyone back.".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "It's an opportunity for other members of the squad to step up and show their quality.".into() },
                    SuggestedReply { tone: "cautious".into(), text: "We'll make a late call after the final training session.".into() },
                ],
                Some(Angle::Fixture | Angle::Rivalry) => vec![
                    SuggestedReply { tone: "calm".into(), text: "We respect the opposition, but our focus is on executing our own game plan.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "We're preparing to impose our tempo and go out there to win.".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "The lads have looked sharp in preparation and we're looking forward to kick-off.".into() },
                    SuggestedReply { tone: "cautious".into(), text: "Every fixture is a test, so we won't take anything for granted.".into() },
                ],
                Some(Angle::Human) => vec![
                    SuggestedReply { tone: "encouraging".into(), text: "I'm settling in well — the staff, players, and supporters have made me feel welcome.".into() },
                    SuggestedReply { tone: "calm".into(), text: "It's been busy getting to know everyone, and I'm focused on building strong habits.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "There's plenty of work to do, and I'm here to push this club forward.".into() },
                ],
                Some(Angle::Board | Angle::Future | Angle::Table) => vec![
                    SuggestedReply { tone: "calm".into(), text: "We're aligned on our targets and taking things step by step across the season.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "Expectations here should always be high, and we embrace that challenge.".into() },
                    SuggestedReply { tone: "cautious".into(), text: "My conversations with the board remain private, as they should be.".into() },
                ],
                _ if is_post => vec![
                    SuggestedReply { tone: "calm".into(), text: "We take it one game at a time and stay focused on what we can improve.".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "I'm proud of the lads' effort out there and the fans were right behind us.".into() },
                    SuggestedReply { tone: "cautious".into(), text: "I'll review the match closely before drawing any big conclusions.".into() },
                    SuggestedReply { tone: "passionate".into(), text: "We showed real fight out there and we'll carry that mentality into the next one!".into() },
                ],
                _ => vec![
                    SuggestedReply { tone: "calm".into(), text: "Preparation has been focused and we're clear on what we want to do on matchday.".into() },
                    SuggestedReply { tone: "encouraging".into(), text: "The squad is in good spirits and everyone is competing hard for a place.".into() },
                    SuggestedReply { tone: "cautious".into(), text: "We'll keep our focus internal and do our talking on the pitch.".into() },
                    SuggestedReply { tone: "assertive".into(), text: "We know the standards expected here and we're ready to deliver.".into() },
                ],
            };
            let said_by_manager: Vec<String> = conv.turns.iter().filter(|t| t.user).map(|t| t.text.clone()).collect();
            if !said_by_manager.is_empty() {
                let unused: Vec<SuggestedReply> = suggestions
                    .iter()
                    .filter(|s| !suggestion_matches_any(&s.text, &said_by_manager))
                    .cloned()
                    .collect();
                if !unused.is_empty() {
                    suggestions = unused;
                }
            }
            suggestions
        }
        Kind::Team => vec![
            SuggestedReply { tone: "encouraging".into(), text: "Believe in yourselves, lads — stick together and we'll get the results we deserve.".into() },
            SuggestedReply { tone: "assertive".into(), text: "Standards have to be higher every single day in training and on match day.".into() },
            SuggestedReply { tone: "calm".into(), text: "Keep our heads, trust the shape, and focus on doing the basics right.".into() },
            SuggestedReply { tone: "passionate".into(), text: "Leave everything on the pitch for this badge — no excuses!".into() },
        ],
        Kind::Guardian { .. } => vec![
            SuggestedReply { tone: "encouraging".into(), text: "We have a clear pathway into the first team and top-class youth coaching for your son.".into() },
            SuggestedReply { tone: "calm".into(), text: "His education, welfare, and settling in properly come first for us — we'll look after him.".into() },
            SuggestedReply { tone: "cautious".into(), text: "Tell me what matters most to your family when thinking about his next step.".into() },
        ],
    }
}

/// JSON schema enforced on the bundled local engine so `AI Suggest` always
/// produces a valid JSON object containing 3 tone-tagged reply suggestions.
pub fn suggestions_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "suggestions": {
                "type": "array",
                "minItems": 3,
                "maxItems": 3,
                "items": {
                    "type": "object",
                    "properties": {
                        "tone": {
                            "type": "string",
                            "enum": ["calm", "encouraging", "assertive", "cautious", "passionate"]
                        },
                        "text": { "type": "string" }
                    },
                    "required": ["tone", "text"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["suggestions"],
        "additionalProperties": false
    })
}

/// Builds a concise prompt for the LLM to generate 3 custom manager reply suggestions
/// tailored to the last turns of the conversation, returning (system, user, fallback).
pub fn suggest_replies_prompt(world: &World, career: &Career, id: u32) -> Result<(String, String, Vec<SuggestedReply>), String> {
    suggest_replies_prompt_avoiding(world, career, id, &[])
}

/// Like [`suggest_replies_prompt`], but also instructs the model not to repeat
/// or closely paraphrase replies already shown on screen or spoken by the manager.
pub fn suggest_replies_prompt_avoiding(
    world: &World,
    career: &Career,
    id: u32,
    avoid: &[String],
) -> Result<(String, String, Vec<SuggestedReply>), String> {
    let conv = career.talk.conversations.iter().find(|c| c.id == id).ok_or("Conversation not found.")?;
    let fallback = build_suggestions(world, career, conv);
    let club_name = world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("your club");
    let system = super::grounding::with_rule(
        "You suggest 3 short, natural replies a football manager could say next in British English (use British football terms like 'dressing room', 'pitch', 'match' — never 'locker room' or 'soccer'). Answer the latest line directly and never repeat what the Manager already said. Stay strictly grounded in the club context and recent lines — NEVER treat YOUR CLUB as the opponent, and never invent players, injuries, training sessions on a rest day, or loan recalls. Return ONLY a JSON object with a \"suggestions\" array of 3 objects, each with \"tone\" (one of \"calm\", \"encouraging\", \"assertive\", \"cautious\", \"passionate\") and \"text\" (1 concise sentence, no quotes around the whole sentence), e.g. {\"suggestions\": [{\"tone\": \"calm\", \"text\": \"...\"}, {\"tone\": \"encouraging\", \"text\": \"...\"}, {\"tone\": \"assertive\", \"text\": \"...\"}]}.".to_string(),
    );
    let recent: Vec<String> = conv
        .turns
        .iter()
        .rev()
        .take(4)
        .rev()
        .map(|t| format!("{}: {}", if t.user { "Manager" } else { t.speaker.as_deref().unwrap_or(&conv.with_name) }, t.text))
        .collect();
    let mut ctx_bits = vec![
        format!("YOUR CLUB (the club you manage — NEVER frame as opponent): {club_name}."),
        super::whereabouts::now_clock_line(world, career),
    ];
    if super::today_fixture(career).is_none()
        && super::whereabouts::is_squad_rest_day(&crate::career::training::day_plan(world, career, career.date))
    {
        ctx_bits.push("Today is a squad rest day (no team training).".into());
    }
    let suppress_friendly_match = conv.presser.as_ref().is_some_and(|p| {
        let next_is_friendly = career.next_fixture().is_some_and(|f| f.kind == crate::career::FixtureKind::Friendly);
        let q_about_match = p
            .current
            .as_ref()
            .is_some_and(|q| matches!(q.angle, super::press::Angle::Fixture | super::press::Angle::Rivalry | super::press::Angle::Result));
        next_is_friendly && !q_about_match
    });
    if !suppress_friendly_match {
        if let Some(m) = super::relative_match_line(world, career) {
            ctx_bits.push(m);
        }
        if let Some(f) = super::today_fixture(career).or_else(|| career.next_fixture()) {
            let opp_id = if f.home == career.club_id { f.away } else { f.home };
            if let Some(opp) = world.club(opp_id) {
                ctx_bits.push(format!("NEXT OPPONENT: {}.", opp.name));
            }
        }
    }
    let scene_line = if let Some(p) = &conv.presser {
        let mut bits = vec![format!("Press conference ({})", p.occasion)];
        if let Some(g) = &p.guest {
            bits.push(format!("{} ({}) sits beside the manager", g.name, g.role));
        }
        if let Some(q) = &p.current {
            bits.push(format!("topic: {}", q.angle.label()));
            if let Some(Who::Player(pid)) = q.about {
                if let Some(pl) = world.player(pid) {
                    bits.push(format!("about player: {}", pl.person.full_name()));
                }
            }
        }
        bits.join(" · ")
    } else if let Some(r) = &conv.room {
        let members: Vec<String> = r.members.iter().filter(|m| !m.left).map(|m| format!("{} ({})", m.name, m.role)).collect();
        let target_note = match r.pinned.and_then(|w| r.members.iter().find(|m| m.who == w && !m.left)) {
            Some(m) => format!("currently addressing {} ({})", m.name, m.role),
            None => "speaking to the whole room".into(),
        };
        format!("Room meeting with {} · {}", members.join(", "), target_note)
    } else {
        format!("1-on-1 conversation with {} ({})", conv.with_name, role_text(world, career, conv.with))
    };
    let avoid_lines: Vec<String> = avoid
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .rev()
        .take(9)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|s| {
            let clipped: String = s.chars().take(180).collect();
            format!("- {clipped}")
        })
        .collect();
    let avoid_block = if avoid_lines.is_empty() {
        String::new()
    } else {
        format!("\nAlready shown or said (write 3 genuinely different replies — do NOT repeat or closely paraphrase these):\n{}", avoid_lines.join("\n"))
    };
    let user = format!(
        "Context: {}\n{}.\nRecent lines:\n{}{}\n\nSuggest 3 distinct manager replies to the latest line with varied tones as a JSON object {{\"suggestions\": [...]}}.",
        ctx_bits.join(" "),
        scene_line,
        recent.join("\n"),
        avoid_block,
    );
    Ok((system, user, fallback))
}

fn suggestion_words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .replace('’', "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Returns true if `candidate` repeats or nearly duplicates any line in `existing`.
pub fn suggestion_matches_any(candidate: &str, existing: &[String]) -> bool {
    let cand = suggestion_words(candidate);
    if cand.is_empty() {
        return false;
    }
    let cand_set: std::collections::HashSet<&str> = cand.iter().map(String::as_str).collect();
    for ex in existing {
        let ex_words = suggestion_words(ex);
        if ex_words.is_empty() {
            continue;
        }
        if cand == ex_words {
            return true;
        }
        if cand.len() >= 5 && ex_words.len() >= 5 {
            let ex_set: std::collections::HashSet<&str> = ex_words.iter().map(String::as_str).collect();
            let inter = cand_set.intersection(&ex_set).count();
            let union = cand_set.union(&ex_set).count();
            if union > 0 && (inter * 100) / union >= 85 {
                return true;
            }
        }
    }
    false
}

fn normalize_suggestion_tone(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "encouraging" | "supportive" | "warm" | "positive" | "upbeat" | "optimistic" => "encouraging".into(),
        "assertive" | "confident" | "firm" | "direct" | "strong" | "bold" => "assertive".into(),
        "cautious" | "careful" | "guarded" | "defensive" | "evasive" => "cautious".into(),
        "passionate" | "fiery" | "intense" | "emotional" | "fired up" | "enthusiastic" => "passionate".into(),
        "calm" | "composed" | "diplomatic" | "neutral" | "relaxed" | "steady" | "measured" => "calm".into(),
        _ => "calm".into(),
    }
}

fn is_tone_key(k: &str) -> bool {
    matches!(
        k.trim().to_lowercase().as_str(),
        "encouraging"
            | "supportive"
            | "warm"
            | "positive"
            | "upbeat"
            | "optimistic"
            | "assertive"
            | "confident"
            | "firm"
            | "direct"
            | "strong"
            | "bold"
            | "cautious"
            | "careful"
            | "guarded"
            | "defensive"
            | "evasive"
            | "passionate"
            | "fiery"
            | "intense"
            | "emotional"
            | "fired up"
            | "enthusiastic"
            | "calm"
            | "composed"
            | "diplomatic"
            | "neutral"
            | "relaxed"
            | "steady"
            | "measured"
    )
}

fn clean_suggestion_text(raw: &str) -> Option<String> {
    let mut t = raw.trim();
    loop {
        let stripped = t
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| t.strip_prefix('“').and_then(|s| s.strip_suffix('”')))
            .or_else(|| t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')));
        match stripped {
            Some(inner) => t = inner.trim(),
            None => break,
        }
    }
    if t.len() < 4 {
        None
    } else {
        Some(t.to_string())
    }
}

fn extract_suggestion_item(v: &serde_json::Value, fallback_tone: Option<&str>) -> Option<SuggestedReply> {
    use serde_json::Value;
    match v {
        Value::String(s) => Some(SuggestedReply {
            tone: fallback_tone.map(normalize_suggestion_tone).unwrap_or_else(|| "calm".into()),
            text: clean_suggestion_text(s)?,
        }),
        Value::Object(map) => {
            let text_raw = map
                .get("text")
                .or_else(|| map.get("reply"))
                .or_else(|| map.get("message"))
                .or_else(|| map.get("response"))
                .and_then(Value::as_str)?;
            let text = clean_suggestion_text(text_raw)?;
            let tone = map
                .get("tone")
                .and_then(Value::as_str)
                .or(fallback_tone)
                .map(normalize_suggestion_tone)
                .unwrap_or_else(|| "calm".into());
            Some(SuggestedReply { tone, text })
        }
        _ => None,
    }
}

fn dedup_suggestions(items: Vec<SuggestedReply>) -> Vec<SuggestedReply> {
    let mut out: Vec<SuggestedReply> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for item in items {
        if !suggestion_matches_any(&item.text, &seen) {
            seen.push(item.text.clone());
            out.push(item);
            if out.len() >= 4 {
                break;
            }
        }
    }
    out
}

fn extract_suggestions_value(v: &serde_json::Value) -> Vec<SuggestedReply> {
    use serde_json::Value;
    const DEFAULT_TONES: [&str; 4] = ["calm", "encouraging", "assertive", "cautious"];
    match v {
        Value::Array(arr) => {
            let items = arr
                .iter()
                .enumerate()
                .filter_map(|(i, el)| extract_suggestion_item(el, Some(DEFAULT_TONES[i % DEFAULT_TONES.len()])))
                .collect();
            dedup_suggestions(items)
        }
        Value::Object(map) => {
            for key in ["suggestions", "replies", "options", "responses", "items", "choices"] {
                if let Some(arr) = map.get(key).filter(|x| x.is_array()) {
                    let parsed = extract_suggestions_value(arr);
                    if !parsed.is_empty() {
                        return parsed;
                    }
                }
            }
            for val in map.values() {
                if val.is_array() {
                    let parsed = extract_suggestions_value(val);
                    if !parsed.is_empty() {
                        return parsed;
                    }
                }
            }
            if let Some(single) = extract_suggestion_item(v, None) {
                return vec![single];
            }
            let mut items = Vec::new();
            for (k, val) in map {
                let k_low = k.trim().to_lowercase();
                let tone_hint = is_tone_key(&k_low).then_some(k.as_str());
                let slot_key = tone_hint.is_some()
                    || k_low.chars().all(|c| c.is_ascii_digit())
                    || k_low.starts_with("reply")
                    || k_low.starts_with("suggestion")
                    || k_low.starts_with("option")
                    || k_low.starts_with("response");
                match val {
                    Value::Object(_) => {
                        if let Some(item) = extract_suggestion_item(val, tone_hint) {
                            items.push(item);
                        }
                    }
                    Value::String(_) if slot_key => {
                        if let Some(item) = extract_suggestion_item(val, tone_hint) {
                            items.push(item);
                        }
                    }
                    _ => {}
                }
            }
            dedup_suggestions(items)
        }
        _ => Vec::new(),
    }
}

/// Parses `{suggestions: [{tone, text}, ...]}` (or legacy JSON arrays / keyed
/// suggestion objects) returned by an LLM.
pub fn parse_ai_suggestions(raw: &str) -> Option<Vec<SuggestedReply>> {
    use serde_json::Value;
    let stripped = super::model_text::strip_thinking(raw);
    let clean = stripped.trim();
    if clean.is_empty() {
        return None;
    }
    if let Ok(v) = serde_json::from_str::<Value>(clean) {
        let out = extract_suggestions_value(&v);
        if !out.is_empty() {
            return Some(out);
        }
    }
    let mut best: Vec<SuggestedReply> = Vec::new();
    // Try embedded JSON objects first, preferring multi-item wrappers (`{"suggestions":[...]}` / keyed maps)
    // over a single inner object inside an embedded bare array (`[{...}, {...}]`).
    if let Some(v) = super::model_text::find_json::<Value>(clean, |v| extract_suggestions_value(v).len() >= 2) {
        best = extract_suggestions_value(&v);
    }
    if best.len() < 2 {
        for (i, _) in clean.match_indices('[') {
            let mut it = serde_json::Deserializer::from_str(&clean[i..]).into_iter::<Value>();
            if let Some(Ok(v)) = it.next() {
                let out = extract_suggestions_value(&v);
                if out.len() > best.len() {
                    best = out;
                    if best.len() >= 2 {
                        break;
                    }
                }
            }
        }
    }
    if best.is_empty() {
        if let Some(v) = super::model_text::find_json::<Value>(clean, |v| !extract_suggestions_value(v).is_empty()) {
            best = extract_suggestions_value(&v);
        }
    }
    (!best.is_empty()).then_some(best)
}

/// Returns true if `text` mistakenly frames the user's own club as an opponent
/// (e.g. `"this friendly against Chelmsford"` when managing Chelmsford City).
pub fn suggestion_frames_own_club_as_opponent(world: &World, career: &Career, text: &str) -> bool {
    let Some(club) = world.club(career.club_id) else {
        return false;
    };
    let low = text.to_lowercase();
    let full = club.name.trim().to_lowercase();
    let mut club_forms = vec![full.clone()];
    let opp_low = super::today_fixture(career)
        .or_else(|| career.next_fixture())
        .and_then(|f| world.club(if f.home == career.club_id { f.away } else { f.home }))
        .map(|c| c.name.to_lowercase())
        .unwrap_or_default();
    for suffix in [
        " f.c.", " a.f.c.", " fc", " afc", " city", " united", " town", " rovers", " wanderers", " albion", " athletic", " county", " borough",
    ] {
        if let Some(stem) = full.strip_suffix(suffix) {
            let stem = stem.trim();
            // Avoid false positives in same-city derbies (e.g. Manchester United vs Manchester City).
            if stem.len() >= 4 && !opp_low.contains(stem) && !club_forms.iter().any(|x| x == stem) {
                club_forms.push(stem.to_string());
            }
        }
    }
    const OPP_CUES: &[&str] = &[
        "against ",
        "vs ",
        "vs. ",
        "versus ",
        "face ",
        "facing ",
        "beat ",
        "beating ",
        "play ",
        "playing ",
        "take on ",
        "taking on ",
        "away to ",
        "away at ",
        "host ",
        "hosting ",
    ];
    for cue in OPP_CUES {
        let mut from = 0;
        while let Some(pos) = low[from..].find(cue) {
            let start = from + pos;
            let ok_before = start == 0 || !low[..start].chars().last().is_some_and(|c| c.is_alphanumeric());
            let after = &low[start + cue.len()..];
            if ok_before {
                for form in &club_forms {
                    if let Some(rest) = after.strip_prefix(form.as_str()) {
                        let ok_after = rest.is_empty() || !rest.chars().next().is_some_and(|c| c.is_alphanumeric());
                        if ok_after {
                            return true;
                        }
                    }
                }
            }
            from = start + cue.len();
            if from >= low.len() {
                break;
            }
        }
    }
    false
}

/// Normalizes British football vocabulary and filters out AI suggestions that
/// mistakenly frame the manager's own club as an opponent.
pub fn sanitize_ai_suggestions(world: &World, career: &Career, items: Vec<SuggestedReply>) -> Vec<SuggestedReply> {
    items
        .into_iter()
        .filter(|s| !suggestion_frames_own_club_as_opponent(world, career, &s.text))
        .map(|mut s| {
            s.text = s
                .text
                .replace("Locker Room", "Dressing Room")
                .replace("Locker room", "Dressing room")
                .replace("locker room", "dressing room")
                .replace("Soccer", "Football")
                .replace("soccer", "football");
            s
        })
        .collect()
}

pub fn view(world: &World, career: &Career, conv: &Conversation) -> ConversationView {
    let focused = focused_room_conv(conv);
    let focus_kind = focused.kind;
    let scout_staff = match focus_kind {
        Kind::Staff { staff } => world.staff.iter().find(|s| s.id == staff).is_some_and(|s| is_scouting_staff_role(s.role)),
        _ => true,
    };
    let approaches = if conv.open {
        approaches(focus_kind)
            .into_iter()
            .filter(|a| scout_staff || !matches!(a, Approach::ScoutRequest | Approach::ChallengeRating))
            .filter(|a| *a == Approach::Goodbye || a.repeatable() || !conv.used.contains(a) || matches!(focus_kind, Kind::Press { .. }))
            .map(|a| (a, a.label_for(focus_kind).to_string()))
            .collect()
    } else {
        vec![]
    };
    let with_role = match &conv.room {
        Some(r) => format!("{} · {} people", r.title, r.members.iter().filter(|m| !m.left).count()),
        None if conv.kind == Kind::Team => "Team meeting".to_string(),
        None => role_text(world, career, conv.with),
    };
    // Contextual actions work both 1-on-1 and inside meetings (targeting the pinned or active speaker, C1.9).
    let actions = if conv.open {
        if let Some(r) = &conv.room {
            let focus_who = r.pinned.or(r.last_speaker).unwrap_or(r.lead);
            let idx = r.members.iter().position(|m| m.who == focus_who && !m.left);
            let mut target = seated(conv, idx);
            if matches!(target.kind, Kind::Team) {
                if let Who::Player(pid) = target.with {
                    target.kind = Kind::Player { player: pid };
                }
            }
            super::actions::available(world, career, &target)
        } else {
            super::actions::available(world, career, conv)
        }
    } else {
        vec![]
    };
    // A meeting's agenda: up to 3 distinct items can be raised (both scheduled and ad-hoc team meetings, C1.5/C1.7).
    let agenda_items = match &conv.room {
        Some(r) if conv.open && r.raised_topics.len() < 3 => {
            let topics = if r.entry > 0 {
                career
                    .agenda
                    .entries
                    .iter()
                    .find(|e| e.id == r.entry)
                    .map(|e| e.kind.topics(career.seat))
                    .unwrap_or_default()
            } else if r.base == Kind::Team {
                agenda::Kind::TeamMeeting.topics(career.seat)
            } else {
                Vec::new()
            };
            topics
                .into_iter()
                .filter(|t| !r.raised_topics.contains(t))
                .map(|t| (t, t.label().to_string(), t.tip().to_string()))
                .collect()
        }
        _ => vec![],
    };
    let unheard = super::early::unheard(world, career, conv).into_iter().map(|(who, name, _)| Unheard { who, name }).collect();
    let lang = super::shared_language_clarity(world, career, conv.with);
    let language_note = match lang.status {
        "limited" => Some(format!("Limited {} ({}% fluency) — some nuance may be lost.", lang.language, lang.fluency)),
        "barrier" => match &lang.translator {
            Some(tr) => Some(format!("Language barrier ({} {}%) — {} is translating.", lang.language, lang.fluency, tr)),
            None => Some(format!("Language barrier ({} {}%, no translator) — consider enrolling in classes.", lang.language, lang.fluency)),
        },
        _ => None,
    };
    let npc_langs = super::npc_languages(world, conv.with);
    let language_course = career
        .talk
        .language_courses
        .iter()
        .find(|c| {
            c.who == conv.with && {
                let target = super::canonical_language(&c.language);
                !npc_langs.iter().any(|(l, lvl)| l.eq_ignore_ascii_case(&target) && *lvl >= 80)
            }
        })
        .map(|c| format!("Studying {} ({})", c.language, if c.club_paid { "club-funded" } else { "self-funded" }));
    let suggested_replies = build_suggestions(world, career, conv);
    let briefing = build_briefing(world, career, conv);
    let meter = super::quick::build_meter(world, career, conv);
    let focus_who = conv
        .room
        .as_ref()
        .and_then(|r| r.pinned.or(r.last_speaker).or(Some(r.lead)))
        .unwrap_or(conv.with);
    let standing = if matches!(conv.kind, Kind::Press { .. }) {
        None
    } else {
        super::quick::build_standing(world, career, focus_who)
    };
    let priorities = super::quick::build_priorities(world, career, conv);
    let bring_in = super::quick::bring_in_candidates(world, career, conv);
    let user_name = career
        .seat
        .person
        .map(|p| super::name(world, career, p.who()))
        .or_else(|| career.profile.name());
    ConversationView {
        conv: conv.clone(),
        with_role,
        user_name,
        approaches,
        actions,
        agenda_items,
        unheard,
        language_status: lang.status.into(),
        language_note,
        language_course,
        suggested_replies,
        briefing,
        meter,
        standing,
        priorities,
        bring_in,
    }
}

// ------------------------------------------------------------------ start

/// Starts a talk the scripted way: whoever it is takes it (old callers and
/// tests). The game's screens use [`start_with`].
pub fn start(world: &World, career: &mut Career, kind: Kind) -> Result<u32, String> {
    begin(world, career, kind, Opening::default_for(kind), false)
}

/// Starts a talk: checks the method, place and whether they will talk at
/// all. A refusal comes back as a closed conversation with `refused` set;
/// start again with `urgent` to insist.
pub fn start_with(world: &World, career: &mut Career, kind: Kind, opening: Opening) -> Result<u32, String> {
    begin(world, career, kind, opening, true)
}

/// The team captain, who speaks for the squad in a team meeting.
pub fn captain(world: &World, career: &Career) -> Option<Id> {
    // The one given the armband on the Captaincy page, if still here.
    let picked = career.clubs.get(&career.club_id).and_then(|c| c.tactic.takers.captain);
    if let Some(id) = picked.filter(|id| world.player(*id).is_some_and(|p| p.club_id == Some(career.club_id))) {
        return Some(id);
    }
    world
        .squad(career.club_id)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none())
        .max_by_key(|p| world.age(&p.person) * 2 + u32::from(p.ability))
        .map(|p| p.id)
}

/// Whether approaching an external player directly is permitted under football rules
/// (free agent, last 6 months of contract / Bosman, or accepted transfer bid).
pub(crate) fn external_approach_legal(world: &World, career: &Career, player: Id) -> bool {
    let Some(p) = world.player(player) else { return false };
    if p.club_id.is_none() || p.club_id == Some(career.club_id) {
        return true;
    }
    let bosman = p.contract.as_ref().is_some_and(|c| career.date.days_until(c.expires) <= 185);
    let bid_accepted = career
        .market
        .deals
        .iter()
        .any(|d| d.player_id == player && d.to == career.club_id && d.stage == Stage::PersonalTerms);
    bosman || bid_accepted
}

/// An approach to a player who is under contract elsewhere may reach their club. Says what happened when it did.
pub(crate) fn tapping_up(world: &World, career: &mut Career, player: Id) -> Option<String> {
    let p = world.player(player)?;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("tapup-{}-{player}", career.date)));
    let loyalty = f64::from(p.hidden.personality.loyalty) / 100.0;
    if !rng.chance((0.12 + 0.25 * loyalty).clamp(0.10, 0.40)) {
        return None;
    }
    let cname = p.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "his club".into());
    let pname = p.person.full_name();
    let shifted = career.talk.shift_fee_adj(player, 6);
    if let Some(rep) = p.club_id.and_then(|cid| super::club_rep_for(world, cid)) {
        relations::adjust(career, rep, Who::User, -5, -4, 0);
    }
    let fee_msg = if shifted > 0 { format!(" Their asking price has hardened (+{shifted}%).") } else { String::new() };
    career.message(
        "League disciplinary",
        "Tapping-up warning",
        format!("{cname} have complained after reports of an unauthorised approach to {pname}.{fee_msg} Be careful — repeat approaches risk a fine and soured transfer relations."),
    );
    Some(format!("Word leaked to {cname} about this informal approach.{fee_msg}"))
}

/// Whether the player's line is about the other person changing clubs. Only then is small talk an approach.
fn hints_at_a_move(text: &str, approach: Option<Approach>) -> bool {
    const WORDS: [&str; 22] = [
        "join us",
        "join me",
        "join my",
        "join our",
        "joining us",
        "joining my",
        "sign for",
        "sign you",
        "signing you",
        "play for me",
        "play for us",
        "play for my",
        "come to us",
        "come to my club",
        "move to us",
        "move to my club",
        "bring you to",
        "want you at",
        "want you in my team",
        "release clause",
        "your contract",
        "leave your club",
    ];
    let t = mentions::plain(text).to_lowercase();
    matches!(approach, Some(Approach::PromiseMinutes)) || t.contains("transfer") || WORDS.iter().any(|w| t.contains(w))
}

fn begin(world: &World, career: &mut Career, kind: Kind, opening: Opening, checks: bool) -> Result<u32, String> {
    if career.sacked {
        return Err("This career is over.".into());
    }
    // A press conference left open on an earlier day (the window closed
    // without ending it) is over: close it, so the new one starts clean
    // instead of carrying the old questions and count.
    let stale: Vec<u32> = career
        .talk
        .conversations
        .iter()
        .filter(|c| c.open && matches!(c.kind, Kind::Press { .. }) && matches!(kind, Kind::Press { .. }) && (c.date != career.date || c.kind != kind))
        .map(|c| c.id)
        .collect();
    for id in stale {
        let _ = finish(world, career, id);
        if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == id) {
            c.open = false;
        }
    }
    if let Some(c) = career.talk.conversations.iter().find(|c| c.open && c.kind == kind) {
        return Ok(c.id);
    }
    if opening.method.one_way() && !matches!(kind, Kind::Press { .. }) {
        return Err("Send that as a message rather than a conversation.".into());
    }
    let user = career.club_id;
    let mut tapping_up_note: Option<String> = None;
    // Two people from football may meet and talk. It is an approach when one of them brings up a move.
    let meeting = checks && opening.method == Method::FaceToFace && !matches!(opening.subject, Subject::Contract | Subject::Transfer);
    let mut small_talk = false;
    let with = match kind {
        Kind::Player { player } => {
            let p = world.player(player).ok_or("unknown player")?;
            if p.club_id != Some(user) && !external_approach_legal(world, career, player) {
                // Informal off-the-record approach: carries a leak risk that hardens the selling club!
                small_talk = meeting;
                if !meeting {
                    tapping_up_note = tapping_up(world, career, player);
                }
            }
            Who::Player(player)
        }
        Kind::Agent { player } => {
            let p = world.player(player).ok_or("unknown player")?;
            Who::Agent(p.agent_id.ok_or("He has no agent and handles his own affairs.")?)
        }
        Kind::ClubRep { player, club } => {
            let _ = world.player(player).ok_or("unknown player")?;
            if club == user {
                return Err("You already represent your own club.".into());
            }
            super::club_rep_for(world, club).ok_or("No transfer representative is available for that club.")?
        }
        Kind::Guardian { player } => {
            let p = world.player(player).ok_or("unknown player")?;
            let age = p.person.birth_date.age_on(career.date);
            if age > 19 && p.squad != SquadRole::Youth {
                return Err("He is a senior player and handles his own career rather than through his parents.".into());
            }
            if p.club_id != Some(user) && !external_approach_legal(world, career, player) {
                let mut rng = Rng::new(career.seed ^ hash_str(&format!("tapup-guard-{}-{player}", career.date)));
                if rng.chance(0.15) {
                    let cname = p.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "his academy".into());
                    let pname = p.person.full_name();
                    let shifted = career.talk.shift_fee_adj(player, 5);
                    if let Some(rep) = p.club_id.and_then(|cid| super::club_rep_for(world, cid)) {
                        relations::adjust(career, rep, Who::User, -4, -3, 0);
                    }
                    let fee_msg = if shifted > 0 { format!(" Their stance hardened (+{shifted}%).") } else { String::new() };
                    career.message(
                        "Youth compliance",
                        "Academy approach reported",
                        format!("{cname} raised concerns after hearing of an informal call to {pname}'s family.{fee_msg}"),
                    );
                    tapping_up_note = Some(format!("{cname} caught wind of the family call.{fee_msg}"));
                }
            }
            Who::Guardian(player)
        }
        Kind::Staff { staff } => {
            let _s = world.staff.iter().find(|s| s.id == staff).ok_or("unknown staff member")?;
            Who::Staff(staff)
        }
        Kind::Owner { owner } => {
            let _o = world.owner(owner).ok_or("unknown owner")?;
            if career.seat.owner && world.club(user).map(|c| c.owner_id) == Some(owner) {
                return Err("You are the owner.".into());
            }
            Who::Owner(owner)
        }
        Kind::Team => {
            if !career.seat.manager && !career.seat.owner {
                return Err("The manager runs team meetings.".into());
            }
            Who::Player(captain(world, career).ok_or("There is no senior squad to meet.")?)
        }
        Kind::Press { .. } => {
            if !career.seat.manager {
                return Err("The manager takes the press conferences.".into());
            }
            if world.journalists.is_empty() {
                return Err("No journalists in this world.".into());
            }
            // Reporters quote today's table, not last week's.
            if career.season.fixtures.iter().any(|f| f.result.is_some()) {
                super::events::table_fact(world, career);
            }
            let mut rng = Rng::new(career.seed ^ hash_str(&format!("presser-{}", career.date)));
            Who::Journalist(rng.pick(&world.journalists).id)
        }
    };
    let mut method = opening.method;
    if kind == Kind::Team {
        method = Method::TeamMeeting;
    } else if method == Method::TeamMeeting {
        method = Method::FaceToFace;
    }
    if checks && method == Method::FaceToFace && !matches!(kind, Kind::Press { .. }) {
        comms::can_meet(world, career, with)?;
    }
    let fit = if !checks || matches!(kind, Kind::Press { .. }) {
        comms::Fit { factor: 1.0, grade: "fair", reasons: vec![] }
    } else {
        comms::fit(world, career, with, method, opening.subject)
    };
    let id = career.talk.next_conv;
    career.talk.next_conv += 1;
    let with_name = if kind == Kind::Team { "The squad".to_string() } else { name(world, career, with) };
    let patience = if !checks || matches!(kind, Kind::Press { .. }) { 12 } else { comms::patience(world, career, with, method, opening.urgent, fit.factor) };
    let mut conv = Conversation {
        id,
        kind,
        with,
        with_name,
        date: career.date,
        turns: vec![],
        open: true,
        used: vec![],
        mood_moved: 0,
        concession: 0,
        revealed: vec![],
        questions: vec![],
        quotes: vec![],
        summary: None,
        promised: false,
        method,
        subject: opening.subject,
        place: comms::place_now(career),
        urgent: opening.urgent,
        patience,
        patience_max: patience,
        refused: None,
        ended_by_them: false,
        small_talk,
        mentions: vec![],
        log: vec![],
        request: None,
        negotiation: None,
        fit: fit.factor,
        timed: false,
        room: None,
        walked_out: false,
        strain: 0,
        state: None,
        presser: None,
        ai_moved: BTreeMap::new(),
        board_snapshot: Some(super::screen::BoardSnapshot::capture(world, career)),
        deal_snapshot: None,
        tension: 0,
        working_session: matches!(kind, Kind::Staff { staff } if world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id))),
        confidential: false,
        resolution: super::quick::Resolution::None,
        resolution_note: None,
        micro: false,
        micro_label: None,
        ai_summarised: false,
    };
    for r in &fit.reasons {
        conv.log.push(LogEntry { kind: LogKind::Info, text: r.clone() });
    }
    if let Some(note) = tapping_up_note {
        conv.log.push(LogEntry { kind: LogKind::Warning, text: note });
    }

    // Will they talk at all? (If they called us, they obviously want to speak.)
    if checks && !opening.initiated_by_them && !matches!(kind, Kind::Press { .. } | Kind::Team) {
        let w = comms::willing(world, career, with, method, opening.subject, opening.urgent);
        if !w.yes {
            conv.open = false;
            conv.refused = Some(w.reason.clone());
            conv.turns.push(Turn {
                user: false,
                text: w.reason.clone(),
                tone: Some("evasive".into()),
                by_ai: false,
                note: Some("You can insist if it is urgent.".into()),
                speaker: Some(conv.with_name.clone()),
                speaker_who: Some(with),
                pace: None,
                mood: Some(-1),
                deltas: Vec::new(),
                delta_reasons: Vec::new(),
                quote: None,
                show: None,
                suggested_offer: None,
                suggested_tactic: None,
            });
            conv.summary = Some(w.reason);
            push_conv(career, conv);
            comms::note_contact(career, with, method);
            return Ok(id);
        }
    }
    let mut request_reason: Option<String> = None;
    let mut answered_request = false;
    if let Some(r) = comms::answer_requests(career, with) {
        conv.request = Some(r.id);
        answered_request = true;
        request_reason = Some(r.reason.trim_start_matches("Came to your office: ").trim().to_string());
        conv.log.push(LogEntry { kind: LogKind::Info, text: format!("Answering their request: {}", r.reason) });
    } else if opening.initiated_by_them {
        answered_request = true;
        let reason = opening
            .incoming_reason
            .as_deref()
            .map(|s| s.trim_start_matches("Came to your office: ").trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(ref r) = reason {
            conv.log.push(LogEntry { kind: LogKind::Info, text: format!("Answered their call: {r}") });
        } else {
            conv.log.push(LogEntry { kind: LogKind::Info, text: "Answered their incoming call.".into() });
        }
        request_reason = reason;
    } else if opening.urgent && checks {
        if let Some(note) = comms::judge_urgency(world, career, with, opening.subject) {
            let real = note.contains("agreed");
            conv.log.push(LogEntry { kind: if real { LogKind::Info } else { LogKind::Warning }, text: note });
        }
    }
    let (res, res_note) = super::quick::initial_resolution(world, career, kind, with, opening.subject, conv.request, false);
    conv.resolution = res;
    conv.resolution_note = res_note;
    comms::note_contact(career, with, method);
    // Face to face takes time in the diary: half now, half when it ends.
    if checks && matches!(method, Method::FaceToFace | Method::TeamMeeting) && agenda::active(career) {
        agenda::spend_talk(career, if kind == Kind::Team { agenda::MEETING_HALF() } else { agenda::CHAT_HALF() });
        conv.timed = true;
    }

    // Unify ad-hoc Team Meetings with Diary Team Meetings by populating a multi-person Room (C1.5).
    if kind == Kind::Team {
        let mut squad_ids: Vec<Id> = world
            .squad(career.club_id)
            .filter(|p| p.squad == SquadRole::Senior)
            .map(|p| p.id)
            .collect();
        // Prioritise captain, unhappy players, and highest-ability senior voices (cap at 10 for readability).
        let cap_id = captain(world, career);
        squad_ids.sort_by_key(|&pid| {
            let is_cap = Some(pid) == cap_id;
            let unhappy = career.talk.mood(pid) <= -20;
            let ability = world.player(pid).map(|p| p.ability).unwrap_or(0);
            (std::cmp::Reverse(is_cap), std::cmp::Reverse(unhappy), std::cmp::Reverse(ability))
        });
        squad_ids.truncate(10);
        let mut members: Vec<Member> = squad_ids.into_iter().map(|pid| member(world, career, Who::Player(pid), opening.urgent)).collect();
        if let Some(asst) = world.club_staff(career.club_id).find(|s| s.role == StaffRole::AssistantManager) {
            members.push(member(world, career, Who::Staff(asst.id), opening.urgent));
        }
        if !members.is_empty() {
            let lead = cap_id.map(Who::Player).filter(|w| members.iter().any(|m| m.who == *w)).unwrap_or(members[0].who);
            conv.with = lead;
            conv.with_name = name(world, career, lead);
            conv.room = Some(Room {
                entry: 0,
                title: "Team meeting".into(),
                base: Kind::Team,
                members,
                lead,
                raised: None,
                raised_topics: Vec::new(),
                pinned: None,
                addressed: None,
                last_speaker: Some(lead),
                how: None,
            });
        }
    }

    // A press conference: a room of reporters.
    if let Kind::Press { fixture } = kind {
        if let Some(p) = super::press::open_with_occasion(world, career, fixture, id, opening.occasion.as_deref()) {
            if let Some(fid) = career.talk.press_due.take() {
                crate::career::agenda::clear_post_match_press(career, fid);
            }
            conv.presser = Some(p);
            super::press_guest::unveil(world, career, &mut conv, opening.guest);
            if let Some(p) = &conv.presser {
                if let Some(r) = p.asker() {
                    conv.with = Who::Journalist(r.id);
                    conv.with_name = r.name.clone();
                }
                let lines = super::press::opening(p);
                conv.turns.extend(lines);
            }
            push_conv(career, conv);
            return Ok(id);
        }
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("conv-{id}-open")));
    let opening_line = if method == Method::Phone && opening.initiated_by_them {
        // They dialed us and we picked up: never say "Hello? You wanted to see me?" or "Thanks for seeing me".
        let own_staff = matches!(kind, Kind::Staff { staff } if world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id)));
        match (kind, request_reason.filter(|s| !s.is_empty())) {
            (Kind::Player { .. }, Some(reason)) => format!("Boss, thanks for picking up. {reason}"),
            (Kind::Player { .. }, None) => "Boss, thanks for picking up — I needed a quick word with you.".into(),
            (Kind::Staff { .. }, Some(reason)) if own_staff => format!("Boss, glad I caught you. {reason}"),
            (Kind::Staff { .. }, None) if own_staff => "Boss, glad I caught you — there's something I wanted to run by you.".into(),
            (Kind::Staff { .. }, Some(reason)) => format!("Thanks for taking my call. {reason}"),
            (Kind::Staff { .. }, None) => "Thanks for taking my call — I wanted a quick word.".into(),
            (Kind::Owner { .. }, Some(reason)) => format!("Glad I caught you. {reason}"),
            (Kind::Owner { .. }, None) => "Glad I caught you — I wanted to have a word.".into(),
            (Kind::Agent { .. }, Some(reason)) => format!("Thanks for picking up. {reason}"),
            (Kind::Agent { .. }, None) => "Thanks for picking up — there's something we need to discuss.".into(),
            (Kind::ClubRep { .. }, Some(reason)) => format!("Thanks for taking the call. {reason}"),
            (Kind::ClubRep { .. }, None) => "Thanks for taking my call — I wanted to talk business.".into(),
            (_, Some(reason)) => reason,
            (_, None) => "Thanks for picking up — I wanted a quick word.".into(),
        }
    } else if let Some(reason) = request_reason.filter(|s| !s.is_empty()) {
        // Context-aware opener: jump straight into why they asked for a word (C1.13).
        if method == Method::Phone {
            match kind {
                Kind::Player { .. } => format!("Hello? Boss, thanks for calling back. {reason}"),
                Kind::Staff { .. } => format!("Hello? Thanks for getting back to me. {reason}"),
                Kind::Owner { .. } => format!("Hello? Good to speak. {reason}"),
                Kind::Agent { .. } | Kind::ClubRep { .. } => format!("Hello? Thanks for getting back to me. {reason}"),
                _ => format!("Hello? {reason}"),
            }
        } else {
            match kind {
                Kind::Player { .. } => format!("Thanks for seeing me, boss. {reason}"),
                Kind::Staff { .. } => format!("Thanks for making time. {reason}"),
                Kind::Owner { .. } => format!("Come in. {reason}"),
                Kind::Agent { .. } => format!("Glad we could speak. {reason}"),
                Kind::ClubRep { .. } => format!("Thanks for taking the call. {reason}"),
                _ => reason,
            }
        }
    } else {
        match kind {
            Kind::Player { player } => {
                let mood = career.talk.mood(player);
                let matchday_pre = super::today_fixture(career).is_some_and(|f| f.result.is_none())
                    && world.player(player).is_some_and(|p| p.club_id == Some(career.club_id));
                let key = if mood <= -15 {
                    "player_open_unhappy"
                } else if matchday_pre {
                    "player_open_matchday"
                } else if mood >= 15 {
                    "player_open_happy"
                } else {
                    "player_open"
                };
                fill(pick(key, &mut rng), world, career, &conv, "", "")
            }
            Kind::Agent { .. } => fill(pick("agent_open", &mut rng), world, career, &conv, "", ""),
            Kind::ClubRep { player, club } => {
                let pname = world.player(player).map(|p| p.person.full_name()).unwrap_or_else(|| "the player".into());
                let cname = world.club(club).map(|c| c.name.as_str()).unwrap_or("the club");
                let ours = world.player(player).is_some_and(|p| p.club_id == Some(career.club_id));
                if ours {
                    format!("Thanks for picking up — calling from {cname} regarding our interest in {pname}. Where do we stand?")
                } else {
                    format!("Speaking on behalf of {cname}. I gather you're calling about {pname} — what did you have in mind?")
                }
            }
            Kind::Staff { staff } => {
                let s_opt = world.staff.iter().find(|s| s.id == staff);
                let own = s_opt.is_some_and(|s| s.club_id == Some(career.club_id));
                if own {
                    let matchday_pre = super::today_fixture(career).is_some_and(|f| f.result.is_none());
                    let key = if matchday_pre { "staff_open_matchday" } else { "staff_open" };
                    fill(pick(key, &mut rng), world, career, &conv, "", "")
                } else {
                    let cname = s_opt.and_then(|s| s.club_id).and_then(|c| world.club(c)).map(|c| c.name.as_str()).unwrap_or("my club");
                    if method == Method::Phone {
                        format!("Speaking. Good to hear from you — what's on your mind?")
                    } else {
                        format!("Good to see you. Always nice to catch a word before things get busy with {cname} — how are you getting on?")
                    }
                }
            }
            Kind::Owner { owner } => {
                let own = world.club(career.club_id).map(|c| c.owner_id) == Some(owner);
                if own {
                    fill(pick("owner_open", &mut rng), world, career, &conv, "", "")
                } else {
                    let cname = world.clubs.iter().find(|c| c.owner_id == owner).map(|c| c.name.as_str()).unwrap_or("our club");
                    if method == Method::Phone {
                        format!("Speaking. Good to hear from you — what can I do for you?")
                    } else {
                        format!("Good to meet you. Pleasure to have a quick word representing {cname} — what brings you over?")
                    }
                }
            }
            Kind::Team => fill(pick("team_open", &mut rng), world, career, &conv, "", ""),
            Kind::Guardian { player } => {
                let pname = world.player(player).map(|p| p.person.first_name.clone()).unwrap_or_else(|| "my son".into());
                format!("Thanks for calling. We always want what's best for {pname} — what did you have in mind?")
            }
            Kind::Press { .. } => {
                conv.questions = questions(world, career, &mut rng);
                if let Some(fid) = career.talk.press_due.take() {
                    crate::career::agenda::clear_post_match_press(career, fid);
                }
                conv.questions.remove(0)
            }
        }
    };
    let opening_line = if method == Method::Phone && !opening.initiated_by_them && !answered_request && !matches!(kind, Kind::Press { .. }) {
        format!("Hello? {opening_line}")
    } else {
        opening_line
    };
    let note = conv.log.iter().find(|l| l.kind == LogKind::Warning).map(|l| l.text.clone());
    let (opener_speaker, opener_who) = if kind == Kind::Team {
        (None, None)
    } else {
        (Some(conv.with_name.clone()), Some(conv.with))
    };
    let opener_tone = if kind == Kind::Team { Some("room".into()) } else { None };
    conv.turns.push(Turn {
        user: false,
        text: opening_line,
        tone: opener_tone,
        by_ai: false,
        note,
        speaker: opener_speaker,
        speaker_who: opener_who,
        pace: None,
        mood: None,
        deltas: Vec::new(),
        delta_reasons: Vec::new(),
        quote: None,
        show: None,
        suggested_offer: None,
        suggested_tactic: None,
    });
    push_conv(career, conv);
    Ok(id)
}

fn push_conv(career: &mut Career, conv: Conversation) {
    career.talk.conversations.push(conv);
    let n = career.talk.conversations.len();
    if n > KEEP_CONVERSATIONS {
        career.talk.conversations.drain(0..n - KEEP_CONVERSATIONS);
    }
}

/// Adds lines and a log entry to an open conversation from outside the
/// chat (contract talks, actions).
pub fn note_in(career: &mut Career, conv_id: u32, user_line: Option<String>, reply: Option<String>, log: Option<LogEntry>) {
    let target = career
        .talk
        .conversations
        .iter()
        .find(|c| c.id == conv_id)
        .map(|c| {
            c.room
                .as_ref()
                .and_then(|r| r.pinned.or(r.last_speaker).or(Some(r.lead)))
                .unwrap_or(c.with)
        })
        .unwrap_or(Who::User);
    note_in_with_reaction(career, conv_id, target, user_line, reply, log, 0, 0, 0, 0, None);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn note_in_with_reaction(
    career: &mut Career,
    conv_id: u32,
    target: Who,
    user_line: Option<String>,
    reply: Option<String>,
    log: Option<LogEntry>,
    mood_delta: i32,
    trust_delta: i32,
    respect_delta: i32,
    tension_delta: i32,
    reason: Option<&str>,
) {
    let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == conv_id && c.open) else { return };
    if tension_delta != 0 {
        if tension_delta < 0 && c.tension > 0 {
            c.tension = (c.tension + tension_delta).max(0);
        } else {
            c.tension = (c.tension + tension_delta).clamp(-5, 5);
        }
    }
    if mood_delta != 0 {
        c.mood_moved += mood_delta;
    }
    if let Some(room) = c.room.as_mut() {
        for m in room.members.iter_mut().filter(|m| !m.left) {
            if m.who == target {
                if tension_delta != 0 {
                    if tension_delta < 0 && m.tension > 0 {
                        m.tension = (m.tension + tension_delta).max(0);
                    } else {
                        m.tension = (m.tension + tension_delta).clamp(-5, 5);
                    }
                }
                if mood_delta != 0 {
                    m.mood_moved += mood_delta;
                }
            } else if tension_delta <= -2 && m.tension > 0 {
                // A major goodwill gesture in front of the room eases bystander tension slightly.
                m.tension = (m.tension - 1).max(0);
            }
        }
    }
    if let Some(u) = user_line {
        c.turns.push(Turn {
            user: true,
            text: u,
            tone: None,
            by_ai: false,
            note: None,
            speaker: None,
            speaker_who: None,
            pace: None,
            mood: None,
            deltas: Vec::new(),
            delta_reasons: Vec::new(),
            quote: None,
            show: None,
            suggested_offer: None,
            suggested_tactic: None,
        });
    }
    if let Some(r) = reply {
        let (speaker, speaker_who) = if let Some(room) = c.room.as_ref() {
            room.members
                .iter()
                .find(|m| m.who == target && !m.left)
                .or_else(|| {
                    let focus = room.pinned.or(room.last_speaker).unwrap_or(room.lead);
                    room.members.iter().find(|m| m.who == focus && !m.left)
                })
                .map(|m| (Some(m.name.clone()), Some(m.who)))
                .unwrap_or_else(|| (Some(c.with_name.clone()), Some(c.with)))
        } else if c.kind == Kind::Team {
            (None, None)
        } else {
            (Some(c.with_name.clone()), Some(c.with))
        };
        let note = log.as_ref().map(|l| l.text.clone()).filter(|t| *t != r);
        let mut deltas: Vec<(String, i32)> = Vec::new();
        let mut delta_reasons: Vec<String> = Vec::new();
        let why = reason.unwrap_or("").to_string();
        if mood_delta != 0 {
            deltas.push(("Morale".into(), mood_delta));
            delta_reasons.push(why.clone());
        }
        if trust_delta != 0 {
            deltas.push(("Relationship".into(), trust_delta));
            delta_reasons.push(why.clone());
        }
        if respect_delta != 0 {
            deltas.push(("Respect".into(), respect_delta));
            delta_reasons.push(why);
        }
        let felt = if mood_delta != 0 || trust_delta != 0 || respect_delta != 0 {
            Some(reaction(mood_delta, trust_delta, respect_delta, 0, false))
        } else {
            None
        };
        let tone = felt.and_then(|f| match f {
            2 => Some("excited".into()),
            1 => Some("warm".into()),
            -1 => Some("annoyed".into()),
            -2 => Some("angry".into()),
            _ => None,
        });
        c.turns.push(Turn {
            user: false,
            text: r,
            tone,
            by_ai: false,
            note,
            speaker,
            speaker_who,
            pace: None,
            mood: felt,
            deltas,
            delta_reasons,
            quote: None,
            show: None,
            suggested_offer: None,
            suggested_tactic: None,
        });
    }
    if let Some(l) = log {
        c.log.push(l);
    }
}

/// Up to three press questions from what is public about the club.
fn questions(world: &World, career: &Career, rng: &mut Rng) -> Vec<String> {
    let user = career.club_id;
    let club = world.club(user).map(|c| c.name.clone()).unwrap_or_default();
    let mut out = Vec::new();
    let recent = |t: Topic| {
        career.talk.facts.iter().rev().find(|f| f.topic == t && f.scope == Scope::Public && f.clubs.contains(&user) && f.date.days_until(career.date) <= 14)
    };
    if let Some(f) = recent(Topic::Result) {
        out.push(format!("{} How do you see it?", f.text));
    }
    if let Some(f) = career.talk.facts.iter().rev().find(|f| f.topic == Topic::Morale && f.scope == Scope::Public && f.clubs.contains(&user)) {
        out.push(format!("The papers say: {} Is that true?", f.text));
    }
    if let Some(f) = recent(Topic::Transfer) {
        out.push(format!("{} Is there more business to come?", f.text));
    }
    if let Some(f) = recent(Topic::Table) {
        out.push(format!("{} Where do you see this season ending?", f.text));
    }
    if let Some(next) = career.next_fixture() {
        let opp = if next.home == user { next.away } else { next.home };
        let opp = world.club(opp).map(|c| c.name.clone()).unwrap_or_default();
        let what = match next.kind {
            FixtureKind::League => "next",
            FixtureKind::Cup => "in the cup next",
            FixtureKind::Playoff => "in the play-off next",
            FixtureKind::Friendly => "in a friendly next",
        };
        out.push(format!("You face {opp} {what}. What do you expect?"));
    }
    if out.is_empty() {
        out.push(format!("How are things at {club} at the moment?"));
    }
    out.truncate(3);
    if out.len() > 1 {
        let first = out.remove(0);
        rng.shuffle(&mut out);
        out.insert(0, first);
    }
    out
}

// ------------------------------------------------------------- matching

/// Matches typed text to an approach (used with AI off, and to decide the
/// rules' effect with AI on).
pub fn classify(kind: Kind, text: &str) -> Approach {
    let t = mentions::plain(text).to_lowercase();
    // Abuse comes first: swearing at an owner who is asked for money is
    // still swearing at the owner.
    if super::abuse::is_abusive(&t) {
        return Approach::Abuse;
    }
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if has(&["bye", "that's all", "thats all", "see you", "we're done", "goodbye"]) && !matches!(kind, Kind::Press { .. }) {
        return Approach::Goodbye;
    }
    match kind {
        Kind::Player { .. } => {
            if has(&["minute", "start more", "play more", "game time", "first team", "more football", "chance", "starting"]) {
                Approach::PromiseMinutes
            } else if has(&["lazy", "poor", "disappoint", "not good enough", "sloppy", "attitude", "effort", "unacceptable", "fine", "punish", "discipline"]) {
                Approach::Criticise
            } else if has(&["well done", "great", "proud", "brilliant", "excellent", "good job", "impressed", "fantastic"]) {
                Approach::Praise
            } else if has(&["future", "leave", "happy here", "plans", "stay", "move", "other club", "unsettled"]) {
                Approach::AskFuture
            } else if has(&["worry", "patient", "trust you", "important", "part of", "believe in", "lighter", "workload", "rest", "role", "position"]) {
                Approach::Reassure
            } else {
                Approach::Other
            }
        }
        Kind::Agent { .. } => {
            if has(&["take it or leave", "final offer", "last offer", "walk away", "greedy", "too much", "won't pay", "not paying"]) {
                Approach::Hardball
            } else if has(&["other club", "interest", "anyone else", "who else", "offers", "competition"]) {
                Approach::AskInterest
            } else if has(&["project", "vision", "ambition", "role", "plans for him", "first team", "big part", "build around"]) {
                Approach::SellProject
            } else if has(&["respect", "good work", "pleasure", "great job", "well represented", "good to talk"]) {
                Approach::Flatter
            } else {
                Approach::Other
            }
        }
        Kind::ClubRep { .. } => {
            if has(&["take it or leave", "final offer", "walk away", "too much", "ridiculous", "overpriced", "won't pay"]) {
                Approach::Hardball
            } else if has(&["instalment", "installment", "sell-on", "sell on", "structure", "loan", "buy-back", "add-on", "spread"]) {
                Approach::SellProject
            } else if has(&["price", "how much", "valuation", "fee", "asking", "floor", "available", "for sale", "what would it take"]) {
                Approach::AskInterest
            } else if has(&["respect", "pleasure", "good relationship", "fair", "appreciate", "work together"]) {
                Approach::Flatter
            } else {
                Approach::Other
            }
        }
        Kind::Staff { .. } => {
            if has(&[
                "disagree",
                "wrong about",
                "overrat",
                "underrat",
                "not convinced",
                "sure about",
                "really that good",
                "second opinion",
                "too high",
                "too low",
            ]) {
                Approach::ChallengeRating
            } else if has(&["scout", "watch", "check out", "have a look", "keep an eye", "look at him", "take a look"]) {
                Approach::ScoutRequest
            } else if has(&[
                "how is",
                "how's",
                "hows",
                "doing",
                "report",
                "update on",
                "progress",
                "opinion",
                "think of",
                "rate him",
                "training lately",
                "form",
            ]) {
                Approach::AskReport
            } else if has(&["tactic", "formation", "pressing", "shape", "system", "set piece", "game plan", "approach for"]) {
                Approach::DiscussTactics
            } else if has(&["lazy", "poor", "disappoint", "not good enough", "sloppy", "unacceptable"]) {
                Approach::Criticise
            } else if has(&["well done", "great work", "proud", "brilliant", "excellent", "good job", "impressed", "thank"]) {
                Approach::Praise
            } else {
                Approach::Other
            }
        }
        Kind::Owner { .. } => {
            if has(&["budget", "money", "funds", "invest", "spend", "transfer kitty", "wage bill"]) {
                Approach::AskBudget
            } else if has(&["support", "backing", "patience", "time", "trust me", "behind me"]) {
                Approach::AskSupport
            } else if has(&["confident", "going well", "on track", "promotion", "we will", "believe"]) {
                Approach::Confident
            } else {
                Approach::Other
            }
        }
        Kind::Team => {
            if has(&["tactic", "formation", "pressing", "shape", "system", "game plan"]) {
                Approach::DiscussTactics
            } else if has(&["not good enough", "demand", "expect more", "standards", "unacceptable", "embarrass", "sloppy"]) {
                Approach::Demand
            } else if has(&["well done", "proud", "brilliant", "great", "credit", "fantastic"]) {
                Approach::Praise
            } else if has(&["come on", "believe", "together", "we can", "let's go", "fight", "lift"]) {
                Approach::Motivate
            } else {
                Approach::Other
            }
        }
        Kind::Guardian { .. } => {
            if has(&["pathway", "first team", "academy", "project", "develop", "coaching", "plan"]) {
                Approach::SellProject
            } else if has(&["school", "education", "welfare", "look after", "home", "settle", "family", "support"]) {
                Approach::Reassure
            } else if has(&["future", "stay", "leave", "join", "move", "interest"]) {
                Approach::AskFuture
            } else {
                Approach::Flatter
            }
        }
        Kind::Press { .. } => {
            if has(&["haha", "ha ha", "joke", "lol", "laugh", "only kidding", "sense of humour"]) {
                return Approach::Humour;
            }
            if has(&["they should be worried", "under pressure", "they're scared", "their manager", "bottle", "rattled", "mind games"]) {
                return Approach::MindGames;
            }
            if has(&["no comment", "not going to", "won't discuss", "speculation", "next question", "not talking about"]) {
                Approach::Deflect
            } else if has(&["not good enough", "disappoint", "unacceptable", "let us down", "let me down", "embarrass", "poor"]) {
                Approach::BlamePlayers
            } else if has(&["the lads", "my players", "credit to", "gave everything", "proud of", "back them", "behind them"]) {
                Approach::BackPlayers
            } else if has(&["confident", "we will", "promotion", "win the league", "going up", "believe", "title"]) {
                Approach::Confident
            } else {
                Approach::Calm
            }
        }
    }
}

// ------------------------------------------------------------- outcomes

#[derive(Debug, Clone, Default)]
pub(crate) struct Outcome {
    pub(crate) mood: i32,
    pub(crate) trust: i32,
    pub(crate) respect: i32,
    pub(crate) concession: u8,
    pub(crate) fee_adj: i32,
    pub(crate) interest_adj: i32,
    reveal: Option<u32>,
    bluff: Option<String>,
    pub(crate) squad: i32,
    board: f32,
    promise: bool,
    promise_games: Option<u8>,
    end: bool,
    pub(crate) key: &'static str,
    /// The fact or name a template refers to.
    subject: String,
    /// A scout is sent to watch a player or a club.
    scout_player: Option<Id>,
    scout_club: Option<Id>,
    /// A scout agrees to take another look at a player.
    second_look: Option<Id>,
}

/// Whether the club won its last game (None before the first).
fn last_result(career: &Career) -> Option<bool> {
    let club = career.club_id;
    career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club || f.away == club)).last().map(|f| {
        let r = f.result.as_ref().unwrap();
        if f.home == club {
            r.home_goals > r.away_goals
        } else {
            r.away_goals > r.home_goals
        }
    })
}

/// What a coach or scout says about a mentioned player.
fn staff_report(world: &World, career: &Career, s: &crate::model::Staff, m: &Mention) -> String {
    let Some(p) = world.player(m.id) else { return format!("I don't know much about {}.", m.label) };
    let first = p.person.first_name.clone();
    if p.club_id != Some(career.club_id) {
        // A scout speaks from his own report, or from a colleague's.
        if let Some(o) = career.scouting.opinions.iter().find(|o| o.player == p.id && o.scout == Some(s.id)) {
            let stars = crate::career::scouting::work::stars_text;
            let sure = match o.confidence {
                75.. => "and I'm sure of it",
                50..=74 => "fairly sure",
                _ => "but I'd want to see more",
            };
            return format!("I've got {first} at {} now and {} later, {sure}. {}", stars(o.now), stars(o.later), o.note);
        }
        if let Some(o) = crate::career::scouting::opinion::headline(career, p.id) {
            return format!("I haven't watched {first} myself. {}'s report says: {}", o.by, o.note);
        }
        let k = crate::career::recruit::knowledge(world, career, p);
        if k < crate::career::recruit::GRADED() {
            return format!("I haven't seen enough of {first} to say. Get a scout on him and I'll have more.");
        }
        let (lo, hi, _) = crate::career::recruit::estimate(world, career, p);
        let level = crate::career::market::first_eleven_level(world, career.club_id);
        let mid = (f64::from(lo) + f64::from(hi)) / 2.0;
        let verdict = if mid >= level + 3.0 {
            "would walk into our side"
        } else if mid >= level - 3.0 {
            "would push for a place here"
        } else {
            "isn't at our level yet"
        };
        return format!("From the reports, {first} {verdict}.");
    }
    let st = career.players.get(&p.id);
    let mut parts: Vec<String> = Vec::new();
    let tactical_staff = matches!(
        s.role,
        crate::model::StaffRole::Manager
            | crate::model::StaffRole::AssistantManager
            | crate::model::StaffRole::Coach
            | crate::model::StaffRole::Analyst
            | crate::model::StaffRole::HeadPerformanceAnalyst
            | crate::model::StaffRole::TechnicalDirector
    );
    if tactical_staff {
        if let Some(fit) = super::screen::player_tactic_fit_note(world, career, p, None) {
            parts.push(format!("{first} is {fit}"));
        }
    }
    if let Some(st) = st {
        if st.injury_days > 0 {
            parts.push(format!("{first} is still injured, about {} more days", st.injury_days));
        }
        if st.condition < 0.75 {
            parts.push("he's tired; the legs look heavy".into());
        }
    }
    if let Some(t) = career.training.players.get(&p.id) {
        if t.sharpness >= 0.75 {
            parts.push("he's sharp in training".into());
        } else if t.sharpness <= 0.4 {
            parts.push("he's lacking match sharpness".into());
        }
        if t.chronic > 0.0 && t.acute / t.chronic > 1.4 {
            parts.push("his workload is high, I'd watch that".into());
        }
        match crate::career::training::Freshness::of(t.jaded) {
            crate::career::training::Freshness::Jaded => parts.push("he looks jaded; he needs a proper rest".into()),
            crate::career::training::Freshness::Tiring => parts.push("he's starting to look a bit leggy from all the games".into()),
            _ => {}
        }
    }
    let mood = career.talk.mood(p.id);
    if mood <= -25 {
        parts.push("he's been quiet and a bit down".into());
    } else if mood >= 25 {
        parts.push("his head's in a good place".into());
    }
    let r = avg_rating(career, p.id);
    if st.map(|s| s.apps).unwrap_or(0) >= 3 {
        parts.push(if r >= 7.0 {
            "his games have been good".into()
        } else if r < 6.5 {
            "his match form has dipped".into()
        } else {
            "his games have been steady".into()
        });
    }
    if parts.is_empty() {
        parts.push(format!("{first} is ticking along, nothing to worry about"));
    }
    let mut text = parts.join(", ");
    if !text.contains(&first) {
        text = format!("On {first}: {text}");
    } else if let Some(c) = text.get(0..1) {
        text = c.to_uppercase() + &text[1..];
    }
    format!("{text}.")
}

fn league_games(career: &Career) -> u16 {
    career
        .season
        .fixtures
        .iter()
        .filter(|f| f.kind == FixtureKind::League && f.result.is_some() && (f.home == career.club_id || f.away == career.club_id))
        .count() as u16
}

fn avg_rating(career: &Career, player: Id) -> f32 {
    career.players.get(&player).map(|s| if s.apps > 0 { s.rating_sum / f32::from(s.apps) } else { 6.6 }).unwrap_or(6.6)
}

/// A secret the speaker holds about `about` (or any, when None) and whether
/// they would share it now.
fn secret(world: &World, career: &Career, holder: Who, about: Who, topics: &[Topic]) -> Option<(u32, String, bool)> {
    career.talk.facts.iter().rev().find_map(|f| {
        if !f.about.contains(&about) || !topics.contains(&f.topic) || f.scope == Scope::Public {
            return None;
        }
        let k = super::facts::knowledge(world, career, f, holder)?;
        if super::facts::knowledge(world, career, f, Who::User).is_some() {
            return None;
        }
        Some((f.id, f.text.clone(), prompt::would_share(world, career, holder, &k)))
    })
}

/// What swearing at someone does: a big trust hit everywhere, and most
/// people end the talk.
fn abuse_outcome(world: &World, conv: &Conversation) -> Outcome {
    let mut o = Outcome { key: "abuse", ..Outcome::default() };
    match conv.kind {
        Kind::Player { player } => {
            let hot = world.player(player).is_some_and(|p| p.hidden.personality.temperament <= 40);
            o.mood = if hot { -15 } else { -10 };
            o.trust = -15;
            o.respect = -6;
            o.key = if hot { "abuse_player_hot" } else { "abuse_player" };
            o.end = true;
        }
        Kind::Team => {
            o.squad = -4;
            o.respect = -3;
            o.key = "abuse_team";
        }
        Kind::Owner { .. } => {
            o.trust = -15;
            o.board = -6.0;
            o.key = "abuse_owner";
            o.end = true;
        }
        Kind::Press { .. } => {
            o.trust = -6;
            o.board = -2.0;
            o.squad = -1;
            o.key = "abuse_press";
        }
        Kind::Staff { .. } => {
            o.trust = -10;
            o.respect = -5;
            o.key = "abuse_staff";
            o.end = true;
        }
        Kind::Agent { .. } | Kind::ClubRep { .. } => {
            o.trust = -12;
            o.respect = -4;
            o.fee_adj = 5;
            o.key = "abuse_business";
            o.end = true;
        }
        Kind::Guardian { .. } => {
            o.trust = -15;
            o.interest_adj = -25;
            o.key = "abuse_guardian";
            o.end = true;
        }
    }
    o
}

fn resolve(world: &World, career: &Career, conv: &Conversation, a: Approach) -> Outcome {
    let mut o = Outcome { key: "other", ..Outcome::default() };
    if a == Approach::Goodbye {
        o.end = true;
        o.key = "bye";
        return o;
    }
    if a == Approach::Abuse {
        return abuse_outcome(world, conv);
    }
    if a != Approach::Other && !a.repeatable() && conv.used.contains(&a) && !matches!(conv.kind, Kind::Press { .. }) {
        o.key = "repeat";
        return o;
    }
    match conv.kind {
        Kind::Player { player } => {
            let Some(p) = world.player(player) else { return o };
            let mood = i32::from(career.talk.mood(player));
            match a {
                Approach::PromiseMinutes => {
                    let games = league_games(career);
                    let apps = career.players.get(&player).map(|s| s.apps).unwrap_or(0);
                    if games >= 3 && f64::from(apps) >= f64::from(games) * 0.7 {
                        o.mood = 2;
                        o.key = "minutes_already";
                    } else if career.talk.promises.contains_key(&player) {
                        o.key = "minutes_again";
                        o.trust = -2;
                    } else {
                        o.mood = 8;
                        o.trust = 3;
                        o.promise = true;
                        o.key = "minutes_promised";
                    }
                }
                Approach::Praise => {
                    if avg_rating(career, player) >= 6.9 {
                        o.mood = 4;
                        o.respect = 2;
                        o.key = "praise_good";
                    } else {
                        o.mood = 1;
                        o.key = "praise_poor";
                    }
                }
                Approach::Criticise => {
                    if p.hidden.personality.professionalism >= 65 {
                        o.mood = -2;
                        o.respect = 4;
                        o.key = "criticise_pro";
                    } else if p.hidden.personality.temperament <= 40 {
                        o.mood = -10;
                        o.trust = -6;
                        o.key = "criticise_hot";
                    } else {
                        o.mood = -5;
                        o.trust = -2;
                        o.key = "criticise";
                    }
                }
                Approach::AskFuture => match secret(world, career, conv.with, conv.with, &[Topic::Morale, Topic::Promise, Topic::Transfer]) {
                    Some((id, text, true)) => {
                        o.reveal = Some(id);
                        o.trust = 2;
                        o.subject = text;
                        o.key = "future_reveal";
                    }
                    Some((_, _, false)) => o.key = "future_evasive",
                    None => o.key = if mood <= -15 { "future_unhappy" } else { "future_happy" },
                },
                Approach::Reassure => {
                    o.mood = if mood < 0 { 4 } else { 1 };
                    o.key = if mood < 0 { "reassure_low" } else { "reassure" };
                }
                _ => {}
            }
        }
        Kind::Agent { player } => {
            let Some(p) = world.player(player) else { return o };
            let ag = match conv.with {
                Who::Agent(i) => world.agents.iter().find(|x| x.id == i),
                _ => None,
            };
            let (greed, honesty) = ag.map(|x| (x.greed, x.personality.honesty)).unwrap_or((50, 50));
            match a {
                Approach::SellProject => {
                    let role = market::role_at(world, career.club_id, p);
                    let rep = |c: Option<Id>| c.and_then(|c| world.club(c)).map(|c| c.reputation).unwrap_or(0);
                    let bigger = rep(Some(career.club_id)) >= rep(p.club_id);
                    if matches!(role, Role::Star | Role::Key | Role::Regular) || (bigger && p.club_id != Some(career.club_id)) {
                        o.concession = 3;
                        o.trust = 2;
                        o.key = "project_yes";
                    } else {
                        o.key = "project_no";
                    }
                }
                Approach::Hardball => {
                    if greed >= 60 {
                        o.trust = -8;
                        o.key = "hardball_greedy";
                    } else {
                        o.concession = 2;
                        o.trust = -4;
                        o.key = "hardball";
                    }
                }
                Approach::AskInterest => match secret(world, career, conv.with, Who::Player(player), &[Topic::Transfer, Topic::Morale]) {
                    Some((id, text, true)) => {
                        o.reveal = Some(id);
                        o.subject = text;
                        o.key = "interest_reveal";
                    }
                    _ if honesty < 35 => {
                        // A slippery agent invents interest.
                        let mut rng = Rng::new(career.seed ^ hash_str(&format!("bluff-{}-{player}", conv.id)));
                        let clubs: Vec<&crate::model::Club> = world
                            .clubs
                            .iter()
                            .filter(|c| Some(c.id) != p.club_id && c.id != career.club_id && c.tier <= world.club(career.club_id).map(|u| u.tier).unwrap_or(5))
                            .collect();
                        if let Some(c) = (!clubs.is_empty()).then(|| *rng.pick(&clubs)) {
                            o.bluff = Some(format!("{} are keen on {}.", c.name, p.person.full_name()));
                            o.subject = c.name.clone();
                            o.key = "interest_bluff";
                        } else {
                            o.key = "interest_none";
                        }
                    }
                    _ => o.key = "interest_none",
                },
                Approach::Flatter => {
                    o.trust = 4;
                    o.key = "flatter";
                }
                _ => {}
            }
        }
        Kind::Staff { staff } => {
            let Some(s) = world.staff.iter().find(|x| x.id == staff) else { return o };
            if s.club_id != Some(career.club_id) {
                match a {
                    Approach::Praise => {
                        o.trust = 2;
                        o.respect = 1;
                    }
                    Approach::Criticise => {
                        o.trust = -3;
                        o.respect = -1;
                    }
                    _ => {}
                }
                return o;
            }
            let player = conv.mentions.iter().rev().find(|m| m.kind == mentions::MentionKind::Player);
            let club = conv.mentions.iter().rev().find(|m| m.kind == mentions::MentionKind::Club);
            match a {
                Approach::AskReport => match player {
                    Some(m) => {
                        o.subject = staff_report(world, career, s, m);
                        o.trust = 1;
                        o.key = "report";
                    }
                    None => o.key = "report_who",
                },
                Approach::ScoutRequest => {
                    if s.role != crate::model::StaffRole::Scout {
                        o.key = "not_scout";
                    } else if !career.seat.trades() {
                        o.key = "scout_no_seat";
                    } else if let Some(m) = player.filter(|m| world.player(m.id).is_some_and(|p| p.club_id != Some(career.club_id))) {
                        o.scout_player = Some(m.id);
                        o.subject = m.label.clone();
                        o.key = "scout_player";
                    } else if let Some(m) = club.filter(|m| m.id != career.club_id) {
                        o.scout_club = Some(m.id);
                        o.subject = m.label.clone();
                        o.key = "scout_club";
                    } else {
                        o.key = "scout_who";
                    }
                }
                Approach::ChallengeRating => match player {
                    Some(m) => {
                        let mine = career.scouting.opinions.iter().find(|x| x.player == m.id && x.scout == Some(staff));
                        match mine {
                            None => {
                                o.key = "challenge_unseen";
                                o.subject = m.label.clone();
                            }
                            // Sure of himself and of the report: he stands by it.
                            Some(x) if x.confidence >= 60 && s.personality.self_confidence >= 50 => {
                                o.key = "challenge_firm";
                                o.subject = format!("{} at {} now", m.label, crate::career::scouting::work::stars_text(x.now));
                                o.respect = 1;
                            }
                            Some(_) => {
                                o.key = "challenge_rethink";
                                o.subject = m.label.clone();
                                o.second_look = Some(m.id);
                                o.trust = 1;
                            }
                        }
                    }
                    None => o.key = "report_who",
                },
                Approach::DiscussTactics => {
                    o.trust = 2;
                    o.respect = if conv.place == Place::TrainingGround { 3 } else { 1 };
                    o.subject = s.preferred_formation.clone();
                    o.key = if s.attributes.tactical >= 70 { "tactics_sharp" } else { "tactics" };
                }
                Approach::Praise => {
                    o.trust = 3;
                    o.respect = 1;
                    o.key = "staff_praise";
                }
                Approach::Criticise => {
                    o.trust = -4;
                    o.respect = if s.attributes.discipline >= 70 { 2 } else { -1 };
                    o.key = "staff_criticise";
                }
                _ => {}
            }
        }
        Kind::Owner { owner } => {
            if world.club(career.club_id).map(|c| c.owner_id) != Some(owner) {
                match a {
                    Approach::Praise | Approach::Flatter => {
                        o.trust = 2;
                        o.respect = 1;
                    }
                    Approach::Criticise => {
                        o.trust = -3;
                        o.respect = -1;
                    }
                    _ => {}
                }
                return o;
            }
            let conf = career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0);
            match a {
                Approach::Confident => {
                    o.board = 0.5;
                    o.key = if conf >= 50.0 { "owner_confident" } else { "owner_doubt" };
                }
                Approach::AskSupport => {
                    if conf >= 45.0 {
                        o.trust = 2;
                        o.key = "owner_support";
                    } else {
                        o.trust = -1;
                        o.key = "owner_no_support";
                    }
                }
                Approach::AskBudget => {
                    if conf >= 65.0 {
                        o.key = "owner_budget_maybe";
                    } else {
                        o.trust = -1;
                        o.key = "owner_budget_no";
                    }
                }
                _ => {}
            }
        }
        Kind::Team => {
            let won = last_result(career) == Some(true);
            match a {
                Approach::Motivate => {
                    o.squad = 3;
                    o.key = "team_motivate";
                }
                Approach::Demand => {
                    o.squad = if won { -2 } else { 1 };
                    o.respect = 2;
                    o.key = if won { "team_demand_after_win" } else { "team_demand" };
                }
                Approach::Praise => {
                    o.squad = if won { 3 } else { 1 };
                    o.key = if won { "team_praise" } else { "team_praise_flat" };
                }
                Approach::DiscussTactics => {
                    o.squad = 1;
                    o.respect = 2;
                    o.key = "team_tactics";
                }
                _ => {}
            }
        }
        Kind::Guardian { .. } => match a {
            Approach::SellProject | Approach::Reassure => {
                o.trust = 3;
                o.respect = 2;
                o.interest_adj = 4;
                o.key = "reassure";
            }
            Approach::Flatter => {
                o.trust = 2;
                o.key = "flatter";
            }
            _ => {
                o.key = "other";
            }
        },
        Kind::ClubRep { player, .. } => {
            let ours = world.player(player).is_some_and(|p| p.club_id == Some(career.club_id));
            let rel = relations::get(world, career, conv.with, Who::User);
            match a {
                Approach::AskInterest => {
                    o.trust = 1;
                    o.key = "other";
                }
                Approach::SellProject => {
                    if !ours && rel.trust >= -10 {
                        o.trust = 2;
                        o.respect = 2;
                        o.fee_adj = -3;
                    } else {
                        o.trust = 1;
                    }
                    o.key = "reassure";
                }
                Approach::Hardball => {
                    if rel.respect >= 15 {
                        o.respect = 1;
                        o.trust = -2;
                        if !ours {
                            o.fee_adj = -2;
                        }
                    } else {
                        o.trust = -4;
                        o.respect = -2;
                        if !ours {
                            o.fee_adj = 3;
                        }
                    }
                    o.key = "other";
                }
                Approach::Flatter => {
                    o.trust = 3;
                    o.respect = 1;
                    if !ours && rel.trust >= 5 {
                        o.fee_adj = -2;
                    }
                    o.key = "flatter";
                }
                _ => {
                    o.key = "other";
                }
            }
        }
        Kind::Press { .. } => {
            o.key = match a {
                Approach::Confident => {
                    o.board = 1.0;
                    o.squad = 1;
                    "press_confident"
                }
                Approach::BackPlayers => {
                    o.squad = 3;
                    o.respect = 1;
                    "press_back"
                }
                Approach::BlamePlayers => {
                    o.squad = -4;
                    o.board = 0.5;
                    "press_blame"
                }
                Approach::Deflect => {
                    o.trust = -3;
                    "press_deflect"
                }
                _ => "press_calm",
            };
        }
    }
    o
}

// ------------------------------------------------------------- the turn

fn conv_index(career: &Career, id: u32) -> Result<usize, String> {
    let i = career.talk.conversations.iter().position(|c| c.id == id).ok_or("no such conversation")?;
    if !career.talk.conversations[i].open {
        return Err("That conversation has ended.".into());
    }
    Ok(i)
}

fn turn_rng(career: &Career, conv: &Conversation) -> Rng {
    Rng::new(career.seed ^ hash_str(&format!("conv-{}-{}", conv.id, conv.turns.len())))
}

fn resolve_approach(conv: &Conversation, text: &str, approach: Option<Approach>) -> Approach {
    match approach {
        Some(a) => a,
        None if text.trim().is_empty() => Approach::Other,
        None => classify(base_kind(conv), text),
    }
}

/// What the player said, for the transcript: their text, or the approach's
/// standard line when they only clicked a button.
fn user_line(conv: &Conversation, text: &str, a: Approach) -> String {
    line_for(conv.kind, text, a)
}

fn line_for(kind: Kind, text: &str, a: Approach) -> String {
    if !text.trim().is_empty() {
        return text.trim().chars().take(600).collect();
    }
    match (kind, a) {
        (_, Approach::Goodbye) => "Thanks, that's all for now.".into(),
        (Kind::Player { .. }, Approach::PromiseMinutes) => "I want to get you more football. Your chance is coming.".into(),
        (Kind::Player { .. }, Approach::Praise) => "I've been pleased with what I've seen from you.".into(),
        (Kind::Player { .. }, Approach::Criticise) => "Your attitude has not been good enough lately.".into(),
        (Kind::Player { .. }, Approach::AskFuture) => "Tell me honestly: how do you see your future here?".into(),
        (Kind::Player { .. }, Approach::Reassure) => "You're an important part of what we're doing here.".into(),
        (Kind::Agent { .. }, Approach::SellProject) => "Let me tell you where this club is going and where he fits.".into(),
        (Kind::Agent { .. }, Approach::Hardball) => "That's as far as we go. Take it or leave it.".into(),
        (Kind::Agent { .. }, Approach::AskInterest) => "Who else has been in touch about him?".into(),
        (Kind::Agent { .. }, Approach::Flatter) => "You've always looked after your clients well. I respect that.".into(),
        (Kind::ClubRep { .. }, Approach::AskInterest) => "Give me a straight number — what fee and structure gets this done?".into(),
        (Kind::ClubRep { .. }, Approach::SellProject) => "If we spread payments over instalments and include a sell-on clause, can we meet on the fee?".into(),
        (Kind::ClubRep { .. }, Approach::Hardball) => "We're not paying over the odds. Meet us halfway or we move on.".into(),
        (Kind::ClubRep { .. }, Approach::Flatter) => "We respect how your club operates — let's find a fair deal that works for both sides.".into(),
        (Kind::Press { .. }, Approach::Confident) => "We're confident. This group can achieve something special.".into(),
        (Kind::Press { .. }, Approach::BackPlayers) => "The lads gave everything and I'm right behind them.".into(),
        (Kind::Press { .. }, Approach::BlamePlayers) => "Frankly, some of the players were not good enough.".into(),
        (Kind::Press { .. }, Approach::Deflect) => "I'm not going to get into that today.".into(),
        (Kind::Press { .. }, Approach::Humour) => "Well, if I knew that I'd be on a beach somewhere. Next question!".into(),
        (Kind::Press { .. }, Approach::MindGames) => "All the pressure is on them this week, not us. Let's see how they handle it.".into(),
        (Kind::Press { .. }, _) => "We take each game as it comes and keep working.".into(),
        (Kind::Staff { .. }, Approach::AskReport) => "How are things looking? Give me your honest view.".into(),
        (Kind::Staff { .. }, Approach::ScoutRequest) => "I want you to go and have a look for me.".into(),
        (Kind::Staff { .. }, Approach::ChallengeRating) => "Are you sure about that rating? I'm not convinced.".into(),
        (Kind::Staff { .. }, Approach::DiscussTactics) => "Let's go through the game plan and how the shape is working.".into(),
        (Kind::Staff { .. }, Approach::Praise) => "Good work lately. It's noticed.".into(),
        (Kind::Staff { .. }, Approach::Criticise) => "I expected more from your area. It's not good enough.".into(),
        (Kind::Owner { .. }, Approach::Confident) => "We're on the right track. I'm confident in this group.".into(),
        (Kind::Owner { .. }, Approach::AskSupport) => "I need to know you're behind me and the plan.".into(),
        (Kind::Owner { .. }, Approach::AskBudget) => "We need more money to compete. Can you back the squad?".into(),
        (Kind::Team, Approach::Motivate) => "Listen, lads. We go out there together and we fight for every ball.".into(),
        (Kind::Team, Approach::Demand) => "The standards have slipped. I expect more from every one of you.".into(),
        (Kind::Team, Approach::Praise) => "Credit to all of you. That's the level I want every week.".into(),
        (Kind::Team, Approach::DiscussTactics) => "Here's the plan for the next game and what I want from each line.".into(),
        _ => "...".into(),
    }
}

/// The manager's words at a press conference, or the approach's standard line.
pub fn press_line(text: &str, a: Approach) -> String {
    line_for(Kind::Press { fixture: None }, text, a)
}

/// Works out the next turn and the prompt a model would need for it.
pub fn prepare(world: &World, career: &Career, conv_id: u32, text: &str, approach: Option<Approach>) -> Result<Plan, String> {
    prepare_at(world, career, conv_id, text, approach, 1)
}

/// [`prepare`] at an AI intensity: 0 low (the main line only, asides from
/// templates, fewest facts), 1 normal, 2 rich (more facts and memory).
pub fn prepare_at(world: &World, career: &Career, conv_id: u32, text: &str, approach: Option<Approach>, level: u8) -> Result<Plan, String> {
    prepare_led(world, career, conv_id, text, approach, level, false)
}

/// Whether AI-led chats are switched on in Developer Studio.
pub fn ai_decides() -> bool {
    super::verdict::AI_DECIDES() != 0
}

/// [`prepare_at`]; with `led` (AI on and AI-led chats switched on) the model
/// reads the whole chat and decides the reaction and what changes, instead
/// of the game matching the line to an approach first. Press conferences
/// keep their own rules.
pub fn prepare_led(world: &World, career: &Career, conv_id: u32, text: &str, approach: Option<Approach>, level: u8, led: bool) -> Result<Plan, String> {
    prepare_led_with_tone(world, career, conv_id, text, approach, level, led, None)
}

/// [`prepare_led`] with an explicit delivery tone from the UI (preferred over
/// embedding `[Tone: ...]` in `text`, C1.1).
#[allow(clippy::too_many_arguments)]
pub fn prepare_led_with_tone(
    world: &World,
    career: &Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    level: u8,
    led: bool,
    user_tone: Option<&str>,
) -> Result<Plan, String> {
    prepare_led_with_context(world, career, conv_id, text, approach, level, led, user_tone, None)
}

#[allow(clippy::too_many_arguments)]
pub fn prepare_led_with_context(
    world: &World,
    career: &Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    level: u8,
    led: bool,
    user_tone: Option<&str>,
    screen_ctx: Option<&super::screen::ScreenContext>,
) -> Result<Plan, String> {
    prepare_led_with_budget(world, career, conv_id, text, approach, level, led, user_tone, screen_ctx, None)
}

#[allow(clippy::too_many_arguments)]
pub fn prepare_led_with_budget(
    world: &World,
    career: &Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    level: u8,
    led: bool,
    user_tone: Option<&str>,
    screen_ctx: Option<&super::screen::ScreenContext>,
    budget: Option<u32>,
) -> Result<Plan, String> {
    prepare_led_with_options(world, career, conv_id, text, approach, level, led, user_tone, screen_ctx, budget, None)
}

#[allow(clippy::too_many_arguments)]
pub fn prepare_led_with_options(
    world: &World,
    career: &Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    level: u8,
    led: bool,
    user_tone: Option<&str>,
    screen_ctx: Option<&super::screen::ScreenContext>,
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> Result<Plan, String> {
    let i = conv_index(career, conv_id)?;
    let (legacy_tone, clean_text) = parse_user_tone(text);
    let tone = user_tone.filter(|s| !s.trim().is_empty()).or(legacy_tone);
    if led && career.talk.conversations[i].presser.is_none() {
        return prepare_ai_led(world, career, i, clean_text, approach, level, tone, screen_ctx, budget, history_turns);
    }
    if career.talk.conversations[i].presser.is_some() {
        let conv = &career.talk.conversations[i];
        if led && super::press::ai_decides() && approach.is_none_or(|a| a != Approach::Goodbye) {
            let expanded = if clean_text.trim().is_empty() {
                approach.map(|a| press_line("", a)).unwrap_or_default()
            } else {
                clean_text.to_string()
            };
            return super::press::led_plan(world, career, conv, &expanded, level).ok_or_else(|| "The press conference is over.".to_string());
        }
        let a = approach.unwrap_or_else(|| if clean_text.trim().is_empty() { Approach::Calm } else { classify(conv.kind, clean_text) });
        return super::press::plan(world, career, conv, clean_text, a, level).ok_or_else(|| "The press conference is over.".to_string());
    }
    let mentioned = with_mentions(world, career, &career.talk.conversations[i], clean_text);
    let a = resolve_approach(&mentioned, clean_text, approach);
    let addr = super::room::address_with_film(world, career, &mentioned, clean_text, a, screen_ctx.and_then(|c| c.film_moment.as_ref()));
    let conv = &seated(&mentioned, addr.as_ref().map(|x| x.speaker));
    let o = resolve(world, career, conv, a);
    let said = user_line(conv, clean_text, a);
    let mut fallback = template_reply(world, career, conv, &o);
    let focused_slot = screen_ctx.and_then(|c| c.focused_slot);
    let mut extra = turn_extra(world, career, conv, clean_text, &o, focused_slot);
    if let Some(t) = tone {
        extra.push_str(&format!("\nThe manager spoke in a {t} tone."));
    }
    if let Some(fa) = super::film::analyze_turn(world, career, conv, clean_text, tone, screen_ctx.and_then(|c| c.film_moment.as_ref())) {
        fallback = fa.classic_reply;
        extra.push('\n');
        extra.push_str(&fa.prompt_block);
    }
    let ctx_note = super::screen::context_note(world, career, conv, screen_ctx);
    if !ctx_note.is_empty() {
        extra.push('\n');
        extra.push_str(&ctx_note);
    }
    if let (Some(ad), Some(room)) = (addr.as_ref(), mentioned.room.as_ref()) {
        if ad.how.personal() {
            extra.push_str(&format!("\nThe manager is speaking to you in particular ({}).", ad.how.label()));
        } else if ad.group {
            extra.push_str("\nThe manager spoke to the whole room; you speak up first.");
        }
        let talked_about: Vec<String> = ad.referenced.iter().filter(|&&r| r != ad.speaker).map(|&r| room.members[r].name.clone()).collect();
        if !talked_about.is_empty() {
            extra.push_str(&format!("\nThe manager was talking about {}, who is in the room.", talked_about.join(" and ")));
        }
        if level > 0 {
            if let Some(asd) = super::room::aside(world, career, &mentioned, ad, clean_text, a) {
                let m = &room.members[asd.member];
                extra.push_str(&format!(
                    "\nAfter your reply, {} ({}) chips in reacting directly to what you just said: {}. Write their one short line in \"aside\" (in the JSON, beside \"reply\").",
                    m.name, m.role, asd.gist
                ));
            }
        }
    }
    let (prompt, _shareable) = prompt::build_with_options(world, career, conv, &mentions::plain(&said), &extra, false, budget, history_turns);
    Ok(Plan { approach: a, prompt, fallback, led: false })
}

#[allow(clippy::too_many_arguments)]
fn prepare_ai_led(
    world: &World,
    career: &Career,
    i: usize,
    text: &str,
    approach: Option<Approach>,
    level: u8,
    user_tone: Option<&str>,
    screen_ctx: Option<&super::screen::ScreenContext>,
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> Result<Plan, String> {
    let mentioned = with_mentions(world, career, &career.talk.conversations[i], text);
    // No keyword reading for the verdict itself; use a lightweight topic hint purely
    // for multi-person room routing & asides (C1.2).
    let a = approach.unwrap_or(Approach::Other);
    let room_a = resolve_approach(&mentioned, text, approach);
    let addr = super::room::address_with_film(world, career, &mentioned, text, room_a, screen_ctx.and_then(|c| c.film_moment.as_ref()));
    let conv = &seated(&mentioned, addr.as_ref().map(|x| x.speaker));
    let said = user_line(conv, text, a);
    // Only used if the model fails: then the game's own rules run instead.
    let mut fallback = template_reply(world, career, conv, &resolve(world, career, conv, resolve_approach(conv, text, approach)));
    let focused_slot = screen_ctx.and_then(|c| c.focused_slot);
    let mut extra = led_extra(world, career, conv, text, approach, user_tone, focused_slot);
    if let Some(fa) = super::film::analyze_turn(world, career, conv, text, user_tone, screen_ctx.and_then(|c| c.film_moment.as_ref())) {
        fallback = fa.classic_reply;
        extra.push('\n');
        extra.push_str(&fa.prompt_block);
    }
    let ctx_note = super::screen::context_note(world, career, conv, screen_ctx);
    if !ctx_note.is_empty() {
        extra.push('\n');
        extra.push_str(&ctx_note);
    }
    let hint = super::screen::prompt_hint(world, conv);
    if !hint.is_empty() {
        extra.push('\n');
        extra.push_str(&hint);
    }
    if let (Some(ad), Some(room)) = (addr.as_ref(), mentioned.room.as_ref()) {
        if ad.how.personal() {
            extra.push_str(&format!("\nThe manager is speaking to you in particular ({}).", ad.how.label()));
        } else if ad.group {
            extra.push_str("\nThe manager spoke to the whole room; you speak up first.");
        }
        let talked_about: Vec<String> = ad.referenced.iter().filter(|&&r| r != ad.speaker).map(|&r| room.members[r].name.clone()).collect();
        if !talked_about.is_empty() {
            extra.push_str(&format!("\nThe manager was talking about {}, who is in the room.", talked_about.join(" and ")));
        }
        let will_handoff = user_named_second_room_member(world, room, conv.with, text).is_some();
        if level > 0 && !will_handoff {
            if let Some(asd) = super::room::aside(world, career, &mentioned, ad, text, room_a) {
                let m = &room.members[asd.member];
                extra.push_str(&format!(
                    "\nAfter your reply, {} ({}) may chip in reacting directly to your reply, if it fits: {}. Write their one short line in \"aside\" (in the JSON, beside \"reply\") — dialogue only, with NO speaker name prefix or wrapping quotes.",
                    m.name, m.role, asd.gist
                ));
            }
        }
    }
    let (prompt, _shareable) = prompt::build_with_options(world, career, conv, &mentions::plain(&said), &extra, true, budget, history_turns);
    Ok(Plan { approach: a, prompt, fallback, led: true })
}

/// Builds an AI-led prompt for a sidebar management action (`Grant time off`,
/// `Promise contract`, `Transfer list`, etc.) whose hard game-state mechanics
/// have already executed, letting the LLM decide the NPC's reply, tone, and
/// capped emotional/relationship verdict (`AI_DECIDES = 1`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_ai_action_plan(
    world: &World,
    career: &Career,
    conv_id: u32,
    target: Who,
    user_line_text: &str,
    action_brief: &str,
    fallback_reply: &str,
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> Result<Plan, String> {
    let i = conv_index(career, conv_id)?;
    let mentioned = with_mentions(world, career, &career.talk.conversations[i], user_line_text);
    let speaker_idx = mentioned
        .room
        .as_ref()
        .and_then(|r| r.members.iter().position(|m| m.who == target && !m.left));
    let conv = &seated(&mentioned, speaker_idx);
    let mut extra = led_extra(world, career, conv, user_line_text, None, None, None);
    let ctx_note = super::screen::context_note(world, career, conv, None);
    if !ctx_note.is_empty() {
        extra.push('\n');
        extra.push_str(&ctx_note);
    }
    if !action_brief.is_empty() {
        extra.push('\n');
        extra.push_str(action_brief);
    }
    if mentioned.room.is_some() {
        extra.push_str("\nThe manager directed this action to you in particular.");
    }
    let (prompt, _shareable) = prompt::build_with_options(world, career, conv, &mentions::plain(user_line_text), &extra, true, budget, history_turns);
    Ok(Plan { approach: Approach::Other, prompt, fallback: fallback_reply.to_string(), led: true })
}

/// The per-turn context for an AI-led reply: what the manager chose, who
/// was mentioned (with staff reports on them), the setting and the mood of
/// the talk. Nothing here decides the outcome.
fn led_extra(
    world: &World,
    career: &Career,
    conv: &Conversation,
    text: &str,
    approach: Option<Approach>,
    user_tone: Option<&str>,
    focused_slot: Option<usize>,
) -> String {
    let mut extra = String::new();
    if let Some(a) = approach.filter(|a| *a != Approach::Other) {
        extra.push_str(&format!("The manager chose to: {}.", a.label_for(conv.kind).to_lowercase()));
    }
    if let Some(t) = user_tone.filter(|t| !t.eq_ignore_ascii_case("auto") && !t.trim().is_empty()) {
        extra.push_str(&format!("\nThe manager delivered this in a {t} tone (judge whether that tone fits their words and your personality)."));
    }
    if conv.confidential || super::quick::mentions_confidential(text) {
        extra.push_str("\nThe manager asked to keep this conversation confidential / private.");
    }
    if conv.micro {
        extra.push_str("\nThis is a brief passing exchange (1-2 turns) — answer naturally and concisely.");
    }
    let joined_at = conv
        .room
        .as_ref()
        .and_then(|r| r.members.iter().find(|m| m.who == conv.with))
        .map(|m| m.joined_at_turn)
        .unwrap_or(0)
        .min(conv.turns.len());
    let mention_visible_to_speaker = |m: &Mention| -> bool {
        if joined_at == 0 {
            return true;
        }
        let lbl = m.label.to_lowercase();
        let last = lbl.split_whitespace().last().unwrap_or(&lbl);
        conv.turns[joined_at..].iter().any(|t| {
            let low = t.text.to_lowercase();
            low.contains(&lbl) || (last.len() >= 3 && low.contains(last))
        })
    };
    let now = mentions_in_text(world, career, text);
    if !now.is_empty() {
        let lines: Vec<String> = now
            .iter()
            .take(3)
            .map(|m| mentions::briefing_for_slot(world, career, m, focused_slot))
            .filter(|s| !s.is_empty())
            .collect();
        if !lines.is_empty() {
            extra.push_str(&format!("\nMentioned: {}", lines.join(" | ")));
        }
    } else if !conv.mentions.is_empty() {
        let lines: Vec<String> = conv
            .mentions
            .iter()
            .rev()
            .filter(|m| mention_visible_to_speaker(m))
            .take(2)
            .map(|m| mentions::briefing_for_slot(world, career, m, focused_slot))
            .filter(|s| !s.is_empty())
            .collect();
        if !lines.is_empty() {
            extra.push_str(&format!(
                "\nStill in focus from earlier in this chat (if the manager says \"he\"/\"him\"/\"there\"): {}",
                lines.join(" | ")
            ));
        }
    }
    if let Some(fc) = unknown_person_fact_check(world, career, text) {
        extra.push_str(&fc);
    }
    if let Kind::Staff { staff } = conv.kind {
        if let Some(s) = world.staff.iter().find(|x| x.id == staff) {
            let reports: Vec<String> = conv
                .mentions
                .iter()
                .rev()
                .filter(|m| m.kind == mentions::MentionKind::Player && mention_visible_to_speaker(m))
                .take(2)
                .map(|m| staff_report(world, career, s, m))
                .collect();
            if !reports.is_empty() {
                extra.push_str(&format!("\nYour view, if asked (say it in your own words): {}", reports.join(" ")));
            }
            let can_scout = s.role == crate::model::StaffRole::Scout && career.seat.trades();
            extra.push_str(if can_scout { "\nYou can be sent to scout someone mentioned." } else { "\nYou are not the one who scouts players." });
        }
    }
    if let Some(room) = &conv.room {
        let others: Vec<String> = room.members.iter().filter(|m| !m.left && m.who != conv.with).map(|m| format!("{} ({})", m.name, m.role)).collect();
        extra.push_str(&format!(
            "\nThis is a {} with several people in the room. You are {} and answer for yourself only, in one short turn. Also in the room: {}.",
            room.title.to_lowercase(),
            conv.with_name,
            if others.is_empty() { "nobody else".to_string() } else { others.join(", ") }
        ));
        if joined_at > 0 {
            extra.push_str("\nYou only joined this conversation mid-way — you did NOT hear anything said privately before you arrived, so only refer to what has been said since you entered.");
        }
    }
    if conv.method == Method::Phone {
        extra.push_str("\nThis is a phone call: no gestures, looks or body language.");
    }
    if conv.fit >= 1.15 {
        extra.push_str("\nThe setting suits this talk well, so it carries more weight.");
    } else if conv.fit <= 0.8 {
        extra.push_str("\nThe setting does not suit this talk, so it carries less weight.");
    }
    let sulking = match &conv.room {
        Some(r) => r.members.iter().any(|m| m.who == conv.with && m.state.as_deref() == Some("sulking")),
        None => conv.state.as_deref() == Some("sulking"),
    };
    if sulking {
        extra.push_str("\nYou are fed up and sulking: answer in a few cold words.");
    }
    let user_turns = conv.turns.iter().filter(|t| t.user).count();
    let working = super::quick::is_working_session(world, career, conv);
    let mood_cue = if conv.micro {
        "in a brief passing word"
    } else if working && conv.tension <= 1 {
        "focused and happy to collaborate"
    } else if conv.tension >= 3 {
        "frustrated and losing patience"
    } else if super::room::is_running_low(conv.patience, conv.patience_max, user_turns, conv.tension) {
        if conv.tension <= 0 { "ready to start wrapping up soon, though still polite" } else { "wearing thin and nearly out of patience" }
    } else if conv.tension >= 1 {
        "a bit guarded"
    } else {
        "happy to keep talking"
    };
    extra.push_str(&format!("\nYou are {mood_cue}."));
    extra.trim_start().to_string()
}

/// Combines explicit `@` mentions with plain-text references to own-club squad players.
fn mentions_in_text(world: &World, career: &Career, text: &str) -> Vec<Mention> {
    let mut out = mentions::parse(world, career, text);
    for m in super::grounding::plain_text_club_mentions(world, career, text) {
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// Builds explicit system fact-check lines for any unknown/nonexistent player or staff
/// name referenced by the manager (prevents roster hallucination & match confabulation).
fn unknown_person_fact_check(world: &World, career: &Career, text: &str) -> Option<String> {
    let unknowns = super::grounding::unknown_person_mentions(world, career, text);
    if unknowns.is_empty() {
        return None;
    }
    let club_name = world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("the club");
    let mut out = String::new();
    for name in unknowns {
        out.push_str(&format!(
            "\nFact check: There is NO player or staff member named '{name}' at {club_name} or in your squad. Do NOT confirm, evaluate, or invent any position, fitness, or match performance for them — tell the manager plainly you don't know who they mean or that they are not in the squad."
        ));
    }
    Some(out)
}

/// The conversation with the mentions in `text` added.
fn with_mentions(world: &World, career: &Career, conv: &Conversation, text: &str) -> Conversation {
    let mut c = conv.clone();
    for m in mentions_in_text(world, career, text) {
        c.mentions.retain(|x| x != &m);
        c.mentions.push(m);
    }
    c
}

/// The per-turn instructions for a model: what the rules decided, what was
/// mentioned, and whether patience is running out.
fn turn_extra(world: &World, career: &Career, conv: &Conversation, text: &str, o: &Outcome, focused_slot: Option<usize>) -> String {
    let mut extra = match conv.kind {
        Kind::Press { .. } => match conv.questions.first() {
            Some(q) => format!("React briefly to the answer, then ask: \"{q}\""),
            None => "React briefly to the answer and thank the manager; the press conference is over.".into(),
        },
        _ => format!("The outcome is decided: {}. Word your reply to fit it.", outcome_hint(o)),
    };
    let joined_at = conv
        .room
        .as_ref()
        .and_then(|r| r.members.iter().find(|m| m.who == conv.with))
        .map(|m| m.joined_at_turn)
        .unwrap_or(0)
        .min(conv.turns.len());
    let mention_visible = |m: &Mention| -> bool {
        if joined_at == 0 {
            return true;
        }
        let lbl = m.label.to_lowercase();
        let last = lbl.split_whitespace().last().unwrap_or(&lbl);
        conv.turns[joined_at..].iter().any(|t| {
            let low = t.text.to_lowercase();
            low.contains(&lbl) || (last.len() >= 3 && low.contains(last))
        })
    };
    let now = mentions_in_text(world, career, text);
    if !now.is_empty() {
        let lines: Vec<String> = now
            .iter()
            .take(3)
            .map(|m| mentions::briefing_for_slot(world, career, m, focused_slot))
            .filter(|s| !s.is_empty())
            .collect();
        if !lines.is_empty() {
            extra.push_str(&format!("\nMentioned: {}", lines.join(" | ")));
        }
    } else if !conv.mentions.is_empty() {
        let lines: Vec<String> = conv
            .mentions
            .iter()
            .rev()
            .filter(|m| mention_visible(m))
            .take(2)
            .map(|m| mentions::briefing_for_slot(world, career, m, focused_slot))
            .filter(|s| !s.is_empty())
            .collect();
        if !lines.is_empty() {
            extra.push_str(&format!(
                "\nStill in focus from earlier in this chat (if the manager says \"he\"/\"him\"/\"there\"): {}",
                lines.join(" | ")
            ));
        }
    }
    if let Some(fc) = unknown_person_fact_check(world, career, text) {
        extra.push_str(&fc);
    }
    if !o.subject.is_empty() && matches!(o.key, "report" | "scout_player" | "scout_club") {
        extra.push_str(&format!("\nSay this in your own words: {}", o.subject));
    }
    if let Some(room) = &conv.room {
        let others: Vec<String> = room.members.iter().filter(|m| !m.left && m.who != conv.with).map(|m| format!("{} ({})", m.name, m.role)).collect();
        extra.push_str(&format!(
            "\nThis is a {} with several people in the room. You are {} and answer for yourself only, in one short turn. Also in the room: {}.",
            room.title.to_lowercase(),
            conv.with_name,
            if others.is_empty() { "nobody else".to_string() } else { others.join(", ") }
        ));
    }
    if conv.method == Method::Phone {
        extra.push_str("\nThis is a phone call: no gestures, looks or body language.");
    }
    let sulking = match &conv.room {
        Some(r) => r.members.iter().any(|m| m.who == conv.with && m.state.as_deref() == Some("sulking")),
        None => conv.state.as_deref() == Some("sulking"),
    };
    if sulking {
        extra.push_str("\nYou are fed up and sulking: answer in a few cold words.");
    }
    let user_turns = conv.turns.iter().filter(|t| t.user).count();
    if !matches!(conv.kind, Kind::Press { .. })
        && !conv.micro
        && !super::quick::is_working_session(world, career, conv)
        && super::room::is_running_low(conv.patience, conv.patience_max, user_turns, conv.tension)
    {
        extra.push_str("\nYou are losing patience with this conversation; you may end it with intent {\"kind\": \"end\"}.");
    }
    extra
}

fn outcome_hint(o: &Outcome) -> String {
    let mut parts = Vec::new();
    match o.mood.cmp(&0) {
        std::cmp::Ordering::Greater => parts.push("you feel better about things"),
        std::cmp::Ordering::Less => parts.push("you are stung"),
        _ => {}
    }
    if o.concession > 0 {
        parts.push("you will soften your wage demand a little");
    }
    if o.trust < 0 {
        parts.push("you trust them less");
    }
    if o.reveal.is_some() {
        parts.push("you decide to share the fact marked [may share]");
    }
    if o.bluff.is_some() {
        parts.push("you claim another club is keen");
    }
    if o.key == "future_evasive" {
        parts.push("you avoid the question");
    }
    if o.end {
        parts.push("the conversation is ending");
    }
    if parts.is_empty() {
        "nothing changes".into()
    } else {
        parts.join("; ")
    }
}

/// Pulls the JSON reply out of a model's raw text. Lenient: plain text is
/// taken as the reply, unless it looks like a broken JSON answer (then
/// `None`, and the game's own reply is used). The model's thinking never
/// counts, even when it was cut off before its closing tag.
/// Strips non-JSON and trailing malformed JSON metadata leaks some local models emit, e.g.:
/// - `Sebastián: "I'm your right-hand man." tone: warm pace: slow changes:`
/// - `Not bad, boss... everything kick off soon? " {"tone": "calm", "pace": "normal",`
fn parse_loose_reply(s: &str) -> Option<NpcReply> {
    let lower = s.to_ascii_lowercase();
    let markers = [
        " tone:",
        " pace:",
        " changes:",
        " intent:",
        " aside:",
        " question:",
        "\ntone:",
        "\npace:",
        "\nchanges:",
        "\"tone\":",
        "\"pace\":",
        "\"changes\":",
        "\"intent\":",
        "\"aside\":",
        "\"question\":",
        "\"reply\":",
        "{\"tone\"",
        "{\"pace\"",
        "{\"changes\"",
        "{\"intent\"",
        "{\"reply\"",
    ];
    let mut cut = markers.iter().filter_map(|m| lower.find(m)).min();
    // If the marker started at `"tone":` right after `{`, back up to include the `{`.
    if let Some(idx) = cut {
        let before = s[..idx].trim_end();
        if let Some(stripped) = before.strip_suffix('{') {
            cut = Some(stripped.len());
        }
    }
    let (head, tail) = match cut {
        Some(idx) => (&s[..idx], Some(&s[idx..])),
        None => (s, None),
    };
    let mut tone: Option<String> = None;
    let mut pace: Option<String> = None;
    let mut changes: Option<serde_json::Value> = None;
    if let Some(meta) = tail {
        let mlow = meta.to_ascii_lowercase();
        let extract_word = |keys: &[&str]| -> Option<String> {
            for key in keys {
                let Some(pos) = mlow.find(key).map(|i| i + key.len()) else { continue };
                let rest = meta[pos..].trim_start().trim_start_matches(['"', '\'']);
                let word: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphabetic() || *c == '_' || *c == '-')
                    .collect();
                if !word.is_empty() {
                    return Some(word.to_ascii_lowercase());
                }
            }
            None
        };
        tone = extract_word(&["\"tone\":", "tone:"]);
        pace = extract_word(&["\"pace\":", "pace:"]);
        if let Some(cpos) = mlow.find("\"changes\":").or_else(|| mlow.find("changes:")) {
            let rest = &meta[cpos..];
            if let Some(brace) = rest.find('{') {
                let mut it = serde_json::Deserializer::from_str(&rest[brace..]).into_iter::<serde_json::Value>();
                if let Some(Ok(v)) = it.next() {
                    if v.is_object() {
                        changes = Some(v);
                    }
                }
            }
        }
    }
    let mut speech = head.trim();
    // Strip leading `reply:` or `SpeakerName: "..."` wrapper when present.
    if let Some(colon) = speech.find(':') {
        let prefix = speech[..colon].trim();
        let after = speech[colon + 1..].trim();
        let is_reply_key = prefix.eq_ignore_ascii_case("reply");
        let is_speaker_label = !prefix.is_empty()
            && prefix.len() <= 32
            && !prefix.contains('.')
            && !prefix.contains('!')
            && !prefix.contains('?')
            && prefix.split_whitespace().count() <= 3
            && (after.starts_with('"') || after.starts_with('\u{201c}') || cut.is_some());
        if (is_reply_key || is_speaker_label) && !after.is_empty() {
            speech = after;
        }
    }
    let speech = speech
        .trim()
        .trim_end_matches(|c: char| matches!(c, '{' | ',' | ':'))
        .trim()
        .trim_matches(|c| matches!(c, '"' | '\u{201c}' | '\u{201d}'))
        .trim();
    if speech.is_empty() {
        return None;
    }
    Some(NpcReply { reply: speech.to_string(), tone, pace, changes, ..NpcReply::default() })
}

pub fn parse_reply(raw: &str) -> Option<NpcReply> {
    use super::model_text::{find_json, looks_like_json_answer, strip_thinking};
    let s = strip_thinking(raw);
    let s = s.trim();
    if let Some(r) = find_json::<NpcReply>(s, |r| {
        !r.reply.trim().is_empty() || r.question.as_deref().is_some_and(|q| !q.trim().is_empty())
    }) {
        return Some(r);
    }
    if looks_like_json_answer(s) {
        return None;
    }
    parse_loose_reply(s)
}

/// Applies a turn: the rules' outcome, any valid model intent, and the reply.
pub fn apply(
    world: &World,
    career: &mut Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    ai: Option<NpcReply>,
) -> Result<ConversationView, String> {
    apply_led(world, career, conv_id, text, approach, ai, false)
}

/// [`apply`]. With `led` and a model reply, the model's verdict decides
/// what changes (inside the caps in [`super::verdict`]) and the game's
/// keyword rules are not used; a verdict that cannot be read changes
/// nothing. With `led` but no reply (the model failed), the game's own
/// rules run as with AI off.
pub fn apply_led(
    world: &World,
    career: &mut Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    ai: Option<NpcReply>,
    led: bool,
) -> Result<ConversationView, String> {
    apply_led_with_tone(world, career, conv_id, text, approach, ai, led, None)
}

/// [`apply_led`] with an explicit delivery tone from the UI (C1.1).
#[allow(clippy::too_many_arguments)]
pub fn apply_led_with_tone(
    world: &World,
    career: &mut Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    ai: Option<NpcReply>,
    led: bool,
    explicit_tone: Option<&str>,
) -> Result<ConversationView, String> {
    apply_led_with_context(world, career, conv_id, text, approach, ai, led, explicit_tone, None)
}

/// Derives a `memory::Mem.e` sentiment value (-2..=2) from an NPC's actual
/// applied deltas and normalized reply tone so `Recent memories` never hardcodes
/// `(pleased)` when an NPC reacted annoyed, angry, or neutrally.
pub(crate) fn sentiment_from_reaction(net_delta: i32, tone: Option<&str>) -> i8 {
    let norm = normalize_npc_tone(tone.map(str::to_string));
    if net_delta <= -4 || matches!(norm.as_deref(), Some("angry")) {
        -2
    } else if net_delta < 0 || matches!(norm.as_deref(), Some("annoyed")) {
        -1
    } else if net_delta >= 4 || matches!(norm.as_deref(), Some("excited")) {
        2
    } else if net_delta > 0 || matches!(norm.as_deref(), Some("warm")) {
        1
    } else {
        0
    }
}

/// Applies an AI-led reply to a sidebar management action (`AI_DECIDES = 1`).
/// Routes deterministically to `target`, applies the LLM's capped emotional &
/// relationship verdict, and suppresses duplicate mechanical side effects since
/// `actions::perform_mechanics` has already executed them.
pub(crate) fn apply_ai_action_reply(
    world: &World,
    career: &mut Career,
    conv_id: u32,
    target: Who,
    user_line_text: &str,
    ai: NpcReply,
) -> Result<ConversationView, String> {
    apply_led_inner(world, career, conv_id, user_line_text, None, Some(ai), true, None, None, Some(target), true)
}

/// [`apply_led_with_tone`] with live screen context (docked view & two-way evidence sharing).
#[allow(clippy::too_many_arguments)]
pub fn apply_led_with_context(
    world: &World,
    career: &mut Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    ai: Option<NpcReply>,
    led: bool,
    explicit_tone: Option<&str>,
    screen_ctx: Option<&super::screen::ScreenContext>,
) -> Result<ConversationView, String> {
    apply_led_inner(world, career, conv_id, text, approach, ai, led, explicit_tone, screen_ctx, None, false)
}

#[allow(clippy::too_many_arguments)]
fn apply_led_inner(
    world: &World,
    career: &mut Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    ai: Option<NpcReply>,
    led: bool,
    explicit_tone: Option<&str>,
    screen_ctx: Option<&super::screen::ScreenContext>,
    forced_speaker: Option<Who>,
    suppress_side_effects: bool,
) -> Result<ConversationView, String> {
    let i = conv_index(career, conv_id)?;
    let (legacy_tone, clean_text) = parse_user_tone(text);
    let user_tone = explicit_tone
        .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("auto"))
        .or(legacy_tone.filter(|s| !s.eq_ignore_ascii_case("auto")));
    if career.talk.conversations[i].presser.is_some() {
        return super::press::apply(world, career, conv_id, clean_text, approach, ai, led && super::press::ai_decides());
    }
    if !career.talk.conversations[i].confidential && super::quick::mentions_confidential(clean_text) {
        career.talk.conversations[i].confidential = true;
        career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Info, text: "Asked to keep this conversation confidential.".into() });
    }
    let mut leaked = None;
    if let (true, Kind::Player { player }) = (career.talk.conversations[i].small_talk, career.talk.conversations[i].kind) {
        if hints_at_a_move(clean_text, approach) {
            career.talk.conversations[i].small_talk = false;
            leaked = tapping_up(world, career, player);
            if let Some(text) = leaked.clone() {
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Warning, text });
            }
        }
    }
    let led = led && ai.is_some();
    let mentioned = with_mentions(world, career, &career.talk.conversations[i], clean_text);
    career.talk.conversations[i].mentions = mentioned.mentions.clone();
    let a = if led { approach.unwrap_or(Approach::Other) } else { resolve_approach(&mentioned, clean_text, approach) };
    let room_a = resolve_approach(&mentioned, clean_text, approach);
    let addr = if let Some(target_who) = forced_speaker {
        mentioned.room.as_ref().and_then(|r| {
            let idx = r.members.iter().position(|m| m.who == target_who && !m.left)?;
            Some(super::room::Addressed {
                speaker: idx,
                how: super::room::How::Pinned,
                group: false,
                referenced: Vec::new(),
            })
        })
    } else {
        super::room::address_with_film(world, career, &mentioned, clean_text, room_a, screen_ctx.and_then(|c| c.film_moment.as_ref()))
    };
    let speaker = addr.as_ref().map(|x| x.speaker);
    let conv = seated(&mentioned, speaker);
    let will_handoff = !suppress_side_effects
        && led
        && mentioned
            .room
            .as_ref()
            .is_some_and(|r| user_named_second_room_member(world, r, conv.with, clean_text).is_some());
    let aside = if will_handoff || suppress_side_effects {
        None
    } else {
        addr.as_ref().and_then(|ad| super::room::aside(world, career, &mentioned, ad, clean_text, room_a))
    };
    if conv.room.is_some() {
        let c = &mut career.talk.conversations[i];
        c.with = conv.with;
        c.with_name = conv.with_name.clone();
        c.kind = conv.kind;
        if let (Some(ad), Some(r)) = (&addr, c.room.as_mut()) {
            let w = r.members[ad.speaker].who;
            if ad.how.personal() {
                r.addressed = Some(w);
            } else if ad.group {
                r.addressed = None;
            }
            r.last_speaker = Some(w);
            r.how = Some(ad.how);
        }
    }
    let phone = conv.method == Method::Phone;
    let mut o = if led { Outcome { key: "other", ..Outcome::default() } } else { resolve(world, career, &conv, a) };
    let mut fallback = template_reply(world, career, &conv, &o);
    let said = user_line(&conv, clean_text, a);
    let mut npc_ends = false;
    let mut npc_show: Option<super::screen::ScreenCue> = None;
    let mut npc_offer: Option<super::verdict::SuggestedOffer> = None;
    let mut npc_tactic: Option<super::verdict::SuggestedTactic> = None;
    let mut had_negative_happiness = false;
    let mut v_resolved: Option<String> = None;
    let mut made_promise_or_action = o.promise || suppress_side_effects;
    let conv_target_player = match conv.kind {
        Kind::Player { player } | Kind::Agent { player } | Kind::Guardian { player } | Kind::ClubRep { player, .. } => Some(player),
        _ => screen_ctx.and_then(|ctx| ctx.prospect_id),
    };
    let own_tactical_staff = matches!(
        conv.kind,
        Kind::Staff { staff } if world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id) && is_tactical_staff_role(s.role))
    );
    // The model's verdict, read and capped (AI-led chats only).
    let mut led_patience = 0;
    let mut led_notes: Vec<String> = leaked.into_iter().collect();
    let mut explicit_imprint: Option<String> = None;
    let film_analysis = super::film::analyze_turn(world, career, &conv, clean_text, user_tone, screen_ctx.and_then(|c| c.film_moment.as_ref()));
    let (sanitized_reply, recovered_changes) = ai
        .as_ref()
        .map(|r| super::verdict::strip_leaked_verdict(&r.reply))
        .unwrap_or_default();
    if led {
        let mut verdict = ai
            .as_ref()
            .and_then(|r| r.changes.as_ref())
            .or(recovered_changes.as_ref())
            .and_then(|c| super::verdict::read(c, conv.kind));
        if suppress_side_effects {
            if let Some(v) = verdict.as_mut() {
                // Hard sidebar mechanics already executed; only keep the LLM's emotional,
                // relationship, patience, and closing verdict so nothing double-mutates or double-logs.
                v.grant_leave = None;
                v.extra_training = None;
                v.kickfeed_post = None;
                v.promise = None;
                v.action = None;
                v.contract_interest = false;
                v.training_adjust = None;
                v.suggest_tactic = None;
            }
        }
        let own_staff = matches!(conv.kind, Kind::Staff { staff } if world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id)));
        let own_training_staff = matches!(
            conv.kind,
            Kind::Staff { staff } if world.staff.iter().any(|s| {
                s.id == staff
                    && s.club_id == Some(career.club_id)
                    && matches!(
                        s.role,
                        StaffRole::Manager
                            | StaffRole::AssistantManager
                            | StaffRole::Coach
                            | StaffRole::GoalkeepingCoach
                            | StaffRole::FitnessCoach
                            | StaffRole::Physio
                            | StaffRole::HeadPhysio
                            | StaffRole::SportsScientist
                            | StaffRole::HeadOfSportsScience
                            | StaffRole::SetPieceCoach
                            | StaffRole::YouthCoach
                    )
            })
        );
        // Safety net for explicit training-intensity/session directives to own coaching staff
        // when a local model omits `changes.training_adjust` (e.g. "drop training intensity to light").
        if !suppress_side_effects && own_training_staff {
            if let Some(inferred_adj) = infer_requested_training_adjust(&said) {
                let target = verdict.get_or_insert_with(Default::default);
                if target.training_adjust.is_none() {
                    target.training_adjust = Some(inferred_adj.to_string());
                }
            }
        }
        if let Some(v) = verdict {
            v_resolved = v.resolved.clone();
            explicit_imprint = v.coaching_imprint.clone();
            if v.nums.get(&super::verdict::Change::Happiness).is_some_and(|&h| h < 0.0) {
                had_negative_happiness = true;
            }
            let training_ok = v.training_adjust.is_some() && own_staff && training_adjust_authorised(&conv, &said);
            let real_promise = v.promise.as_deref().is_some_and(|p| !is_player_directive(p));
            if real_promise || v.grant_leave.is_some() || training_ok || v.extra_training.is_some() || v.coaching_imprint.is_some() || (v.action.is_some() && own_staff) || v.contract_interest || (v.suggest_tactic.is_some() && own_tactical_staff) {
                made_promise_or_action = true;
            }
            if let Some(draft) = v.show_screen.as_ref() {
                npc_show = super::screen::resolve_cue(world, career, &conv, &draft.target, draft.reason.clone());
            }
            if let Some(mut sug) = v.suggest_offer.clone() {
                if sug.player_id == 0 {
                    if let Some(pid) = conv_target_player {
                        sug.player_id = pid;
                    }
                }
                if sug.player_id > 0 && world.player(sug.player_id).is_some() {
                    npc_offer = Some(sug);
                }
            }
            if own_tactical_staff {
                npc_tactic = v.suggest_tactic.clone();
            }
            let log_before = career.talk.conversations[i].log.len();
            let ai_tone_ref = ai.as_ref().and_then(|r| r.tone.as_deref());
            led_patience = apply_verdict(world, career, i, speaker, &conv, &said, &v, ai_tone_ref, &mut o, &mut npc_ends, &mut led_notes);
            if o.promise || career.talk.conversations[i].log.len() > log_before {
                made_promise_or_action = true;
            }
        } else if !suppress_side_effects
            && ai.as_ref().and_then(|r| r.changes.as_ref()).is_none()
            && recovered_changes.is_none()
        {
            if matches!(conv.kind, Kind::Player { .. }) && !conv.promised && !o.promise {
                if let Some(games) = detect_playing_time_promise(&said) {
                    o.promise = true;
                    o.promise_games = games;
                    made_promise_or_action = true;
                }
            } else if own_staff && detect_staff_raise_promise(&said) {
                if log_staff_raise_promise(world, career, i, conv.with, conv.id, &mut led_notes) {
                    made_promise_or_action = true;
                }
            }
        }
        // Option 1B safety net: if the manager asked tactical staff to switch formation/pressing,
        // ensure a clickable SuggestedTactic card is attached (and backfill any formation the model dropped).
        if own_tactical_staff {
            if let Some(inferred) = infer_requested_tactic(&said) {
                match npc_tactic.as_mut() {
                    Some(sug) => {
                        if sug.formation.is_none() && inferred.formation.is_some() {
                            sug.formation = inferred.formation.clone();
                        }
                        if sug.style.is_none() && inferred.style.is_some() {
                            sug.style = inferred.style.clone();
                        }
                        if sug.pressing.is_none() && inferred.pressing.is_some() {
                            sug.pressing = inferred.pressing;
                        }
                        if sug.label.is_none() {
                            sug.label = inferred.label.clone();
                        }
                    }
                    None => {
                        npc_tactic = Some(inferred);
                        made_promise_or_action = true;
                    }
                }
            }
        }
    } else if let Kind::ClubRep { player, .. } = conv.kind {
        // Apply classic ClubRep fee adjustment and generate grounded reply + clickable SuggestedOffer.
        if o.fee_adj != 0 {
            let shifted = career.talk.shift_fee_adj(player, o.fee_adj);
            o.fee_adj = i32::from(shifted);
            if shifted < 0 {
                led_notes.push(format!("Their valuation softened ({shifted}%)."));
            } else if shifted > 0 {
                led_notes.push(format!("Their valuation hardened (+{shifted}%)."));
            }
        }
        if let Some(p) = world.player(player) {
            let pname = p.person.full_name();
            let ours = p.club_id == Some(career.club_id);
            if !ours {
                let asking = crate::career::market::asking_price(world, career, p);
                match a {
                    Approach::AskInterest => {
                        let fee = asking;
                        fallback = format!("To be direct, we value {pname} around £{:.1}m upfront. Put that on the table and we'll let you speak to him.", fee as f64 / 1_000_000.0);
                        npc_offer = Some(super::verdict::SuggestedOffer {
                            player_id: player,
                            loan: false,
                            fee,
                            installments: 1,
                            sell_on_pct: 0,
                            buy_back_fee: None,
                            loan_wage_pct: 0,
                            option_to_buy: None,
                            label: Some(format!("{} asking terms", conv.with_name)),
                        });
                    }
                    Approach::SellProject => {
                        let fee = crate::career::market::round_fee(asking as f64 * 0.94);
                        fallback = format!("If you're willing to include a 15% sell-on clause, we could consider £{:.1}m across 2 yearly instalments for {pname}.", fee as f64 / 1_000_000.0);
                        npc_offer = Some(super::verdict::SuggestedOffer {
                            player_id: player,
                            loan: false,
                            fee,
                            installments: 2,
                            sell_on_pct: 15,
                            buy_back_fee: None,
                            loan_wage_pct: 0,
                            option_to_buy: None,
                            label: Some("Structured compromise".into()),
                        });
                    }
                    Approach::Hardball => {
                        fallback = if o.fee_adj < 0 {
                            format!("You drive a hard bargain. Come up to £{:.1}m and we might have something to talk about.", asking as f64 / 1_000_000.0)
                        } else {
                            format!("We have no need to sell {pname} on the cheap. Our valuation stands at £{:.1}m.", asking as f64 / 1_000_000.0)
                        };
                    }
                    Approach::Flatter => {
                        fallback = format!("We appreciate the professional approach. Around £{:.1}m gets talks moving for {pname}.", asking as f64 / 1_000_000.0);
                    }
                    _ => {}
                }
            }
        }
    } else if o.interest_adj != 0 {
        if let Some(pid) = conv_target_player {
            let shifted = career.talk.shift_interest_boost(pid, o.interest_adj);
            o.interest_adj = i32::from(shifted);
            if shifted > 0 {
                led_notes.push(format!("Interest in a move increased (+{shifted})."));
            }
        }
    }
    if let Some(fa) = film_analysis.as_ref() {
        let film_pid = match conv.kind {
            Kind::Player { player } => Some(player),
            _ => match conv.with {
                Who::Player(player) => Some(player),
                _ => None,
            },
        };
        if let Some(pid) = film_pid {
            let before_notes = led_notes.len();
            let (ft, fr, fm) = super::film::apply_consequences(world, career, pid, fa, led, explicit_imprint.as_deref(), &mut led_notes);
            if !led {
                fallback = fa.classic_reply.clone();
                o.trust += ft;
                o.respect += fr;
                o.mood += fm;
            }
            for note in &led_notes[before_notes..] {
                let kind = if note.starts_with("Factual slip") || note.starts_with("Over-coaching") {
                    LogKind::Warning
                } else {
                    LogKind::Info
                };
                career.talk.conversations[i].log.push(LogEntry { kind, text: note.clone() });
            }
        }
    }
    if npc_show.is_none() {
        // Classic mode (AI off), explicit approach button, or explicit manager command
        // ("Pull up the tactics screen") when the AI didn't emit `changes.show_screen`.
        let infer_approach = if led { approach.unwrap_or(Approach::Other) } else { a };
        if !led || matches!(infer_approach, Approach::DiscussTactics | Approach::AskReport | Approach::ScoutRequest | Approach::AskBudget) {
            npc_show = super::screen::infer_classic_cue(world, career, &conv, infer_approach, clean_text);
        } else {
            npc_show = super::screen::infer_explicit_request(world, career, &conv, clean_text);
        }
    }
    // Avoid redundantly auto-opening the exact same screen the manager is already looking at.
    if let (Some(cue), Some(ctx)) = (npc_show.as_mut(), screen_ctx) {
        if cue.target == ctx.screen && ctx.player_id.is_none() && ctx.club_id.is_none() && ctx.compare_a.is_none() && ctx.prospect_id.is_none() {
            cue.auto = false;
        }
    }
    let user_show = screen_ctx.and_then(|ctx| super::screen::user_shown_cue(world, ctx));
    // Classic-mode tone nudge only when the turn already moved something (prevents
    // spamming empty/insulting lines for free boosts or shielding trust drops, C1.4).
    if !led {
        if let Some(t) = user_tone {
            let has_effect = o.mood != 0 || o.trust != 0 || o.respect != 0 || o.squad != 0;
            if has_effect {
                match t {
                    "encouraging" | "warm" if o.mood >= 0 && o.trust >= 0 => {
                        o.mood += 1;
                    }
                    "assertive" if o.respect >= 0 => {
                        o.respect += 1;
                    }
                    "passionate" if o.mood >= 0 => {
                        o.mood += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    let lang = super::shared_language_clarity(world, career, conv.with);
    if lang.status == "barrier" && lang.translator.is_none() {
        o.mood /= 2;
        o.trust /= 2;
        led_notes.push(format!("Language barrier ({} {}%): parts of your message did not get through clearly.", lang.language, lang.fluency));
    }
    // Natural-language directives: in AI-led mode, extra_training & vacation are
    // handled by the LLM verdict while mind-games, language classes, and mentoring
    // still run here (C1.4 / Audit #2).
    if let Some(dir_note) = apply_natural_directives(world, career, i, &conv, &said, user_tone, led) {
        led_notes.push(dir_note);
    }
    let mut close = o.end;

    // A model's intent can add a small nudge, inside the same caps.
    if let Some(intent) = ai.as_ref().filter(|_| !led).and_then(|r| r.intent.clone()) {
        let v = intent.value.unwrap_or(0.0).round() as i32;
        match (intent.kind.as_str(), conv.kind) {
            ("mood", Kind::Player { .. }) if a == Approach::Other => o.mood += v.clamp(-5, 5),
            ("lower_demand", Kind::Agent { .. }) if a == Approach::Other => o.concession += v.clamp(0, 3) as u8,
            ("end", k) if !matches!(k, Kind::Press { .. }) && conv.patience <= 3 => npc_ends = true,
            ("share", _) if o.reveal.is_none() => {
                if let Some(fid) = intent.fact {
                    let (_, shareable) = prompt::build(world, career, &conv, &said, "");
                    if shareable.contains(&fid) {
                        o.reveal = Some(fid);
                    }
                }
            }
            _ => {}
        }
    }

    let mut notes: Vec<String> = led_notes;
    let who = conv.with;
    let pronoun = if matches!(who, Who::Player(_)) && (conv.kind != Kind::Team || speaker.is_some()) { "He" } else { "They" };

    // How well the method, subject and place fit scales what was said (the
    // model weighs that itself in AI-led chats).
    let had_reaction = o.mood != 0 || o.trust != 0 || o.respect != 0 || o.squad != 0;
    if !led && (conv.fit - 1.0).abs() > 0.01 {
        let f = conv.fit;
        let sc = |v: i32| (v as f32 * f).round() as i32;
        o.mood = sc(o.mood);
        o.trust = sc(o.trust);
        o.respect = sc(o.respect);
        o.squad = sc(o.squad);
    }
    // Brief contextual reason hints explaining why a reaction landed the way it did (C1.19).
    if had_reaction && !matches!(conv.kind, Kind::Press { .. }) {
        if o.key == "criticise_pro" {
            notes.push("His professionalism helped him take the criticism constructively.".into());
        } else if o.key == "criticise_hot" {
            notes.push("His fiery temperament made the criticism sting.".into());
        } else if phone && conv.fit <= 0.75 {
            notes.push("Talking by phone softened the impact — try face to face at the training ground.".into());
        } else if conv.fit >= 1.2 && conv.place == Place::TrainingGround {
            notes.push("The training ground setting gave your words extra weight.".into());
        }
    }

    // Mood, within the per-member (in meetings) or per-conversation cap (C1.3, C1.6).
    let mut applied_mood: i32 = 0;
    let player_target = match (conv.kind, conv.with) {
        (Kind::Player { player }, _) => Some(player),
        (Kind::Team, Who::Player(player)) if o.mood != 0 => Some(player),
        _ => None,
    };
    if let Some(player) = player_target {
        let moved_so_far = match speaker {
            Some(idx) => career.talk.conversations[i].room.as_ref().and_then(|r| r.members.get(idx)).map(|m| m.mood_moved).unwrap_or(0),
            None => conv.mood_moved,
        };
        let room_cap = if o.mood >= 0 { MOOD_CAP() - moved_so_far } else { -MOOD_CAP() - moved_so_far };
        let m = if o.mood >= 0 { o.mood.min(room_cap.max(0)) } else { o.mood.max(room_cap.min(0)) };
        applied_mood = m;
        if m != 0 {
            career.talk.shift_mood(player, m);
            if let Some(idx) = speaker {
                if let Some(mem) = career.talk.conversations[i].room.as_mut().and_then(|r| r.members.get_mut(idx)) {
                    mem.mood_moved += m;
                }
            } else {
                career.talk.conversations[i].mood_moved += m;
            }
            notes.push(match (m > 0, phone) {
                (true, true) => format!("{pronoun} sounds happier."),
                (true, false) => format!("{pronoun} looks happier."),
                (false, _) => format!("{pronoun} did not like that."),
            });
        }
        if o.promise && matches!(conv.kind, Kind::Player { .. }) {
            let apps = career.players.get(&player).map(|s| s.apps).unwrap_or(0);
            career.talk.promises.insert(player, (apps, league_games(career)));
            career.talk.conversations[i].promised = true;
            let (note_text, promise_text) = match o.promise_games {
                Some(1) => (
                    "You promised him a start in the next match.".to_string(),
                    "More football — start in the next match".to_string(),
                ),
                Some(n) if n != 4 => (
                    format!("You promised him starts over the next {n} matches."),
                    format!("More football over the next {n} matches"),
                ),
                _ => (
                    "You promised him more football over the next four league games.".to_string(),
                    "More football over the next four league games".to_string(),
                ),
            };
            notes.push(note_text);
            comms::commit(world, career, who, comms::CommitKind::Promise, promise_text.clone(), None, Some(conv_id));
            career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Promise, text: promise_text });
            // Non-financial commitment softens future AND active contract demands (C1.20 / Audit #4).
            let so_far = career.talk.softening.get(&player).copied().unwrap_or(0);
            let bonus = 2u8.min(CONCESSION_CAP().saturating_sub(so_far));
            if bonus > 0 {
                career.talk.softening.insert(player, so_far + bonus);
                let user = career.club_id;
                if let Some(d) = career.market.deals.iter_mut().find(|d| d.player_id == player && d.to == user && d.stage == Stage::PersonalTerms) {
                    if let Some(dem) = d.demand.as_mut() {
                        dem.wage_weekly = ((dem.wage_weekly * i64::from(100 - bonus) / 100) / 50 * 50).max(50);
                    }
                }
                for neg in career.talk.negotiations.iter_mut().filter(|n| n.player == player && n.live()) {
                    neg.ask.wage_weekly = ((neg.ask.wage_weekly * i64::from(100 - bonus) / 100) / 50 * 50).max(50);
                    neg.note = format!("Your playing-time promise softened their wage ask (-{bonus}%).");
                }
                notes.push(format!("That commitment makes his camp slightly more flexible on wages (-{bonus}%)."));
            }
        }
    }
    if o.trust != 0 || o.respect != 0 {
        relations::adjust(career, who, Who::User, o.trust, o.respect, 0);
        if o.trust < 0 && !matches!(conv.kind, Kind::Player { .. } | Kind::Team) {
            notes.push(format!("{pronoun} trust you a little less."));
        }
    }
    if let Kind::Player { player } = conv.kind {
        let intervention = match a {
            Approach::Praise => Some(super::life::ArcIntervention::TalkPraise),
            Approach::Criticise | Approach::Demand => Some(super::life::ArcIntervention::TalkFirm),
            Approach::Reassure | Approach::PromiseMinutes | Approach::AskFuture | Approach::SellProject | Approach::Flatter | Approach::Calm => {
                Some(super::life::ArcIntervention::TalkSupport)
            }
            _ if o.promise || o.mood > 0 || o.trust > 0 => Some(super::life::ArcIntervention::TalkSupport),
            _ if o.respect > 0 || o.mood < 0 => Some(super::life::ArcIntervention::TalkFirm),
            _ => None,
        };
        if let Some(via) = intervention {
            let resolved = super::life::resolve_arc(world, career, player, via).or_else(|| {
                if via == super::life::ArcIntervention::TalkSupport && o.mood >= 3 {
                    super::life::resolve_arc(world, career, player, super::life::ArcIntervention::TalkPraise)
                } else {
                    None
                }
            });
            if let Some(arc_note) = resolved {
                notes.push(format!("✓ {arc_note}"));
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: arc_note });
            }
        }
    }

    // Wage concession from an agent, capped per season.
    if let Kind::Agent { player } = conv.kind {
        if o.concession > 0 {
            let so_far = career.talk.softening.get(&player).copied().unwrap_or(0);
            let c = o.concession.min(CONCESSION_CAP().saturating_sub(so_far));
            if c > 0 {
                career.talk.softening.insert(player, so_far + c);
                career.talk.conversations[i].concession += c;
                let user = career.club_id;
                if let Some(d) = career.market.deals.iter_mut().find(|d| d.player_id == player && d.to == user && d.stage == Stage::PersonalTerms) {
                    if let Some(dem) = d.demand.as_mut() {
                        dem.wage_weekly = ((dem.wage_weekly * i64::from(100 - c) / 100) / 50 * 50).max(50);
                    }
                }
                notes.push(format!("The agent will take {c}% less in wages."));
            } else {
                notes.push("The agent will not come down any further.".into());
            }
        }
    }

    // Secrets shared, and stories made up.
    if let Some(fid) = o.reveal {
        career.talk.learn(fid, Who::User, 80, &format!("{} told you", conv.with_name));
        career.talk.conversations[i].revealed.push(fid);
        if let Some(f) = career.talk.fact(fid) {
            o.subject = f.text.clone();
        }
        notes.push("You learned something new.".into());
    }
    if let Some(b) = &o.bluff {
        let mut d = Draft::new(Topic::Transfer, Scope::Private, 2, b.clone())
            .truth(Truth::False)
            .holder(Who::User, &format!("{} said so", conv.with_name), None)
            .holder(who, "made it up", None);
        if let Kind::Agent { player } = conv.kind {
            d = d.about(Who::Player(player));
        }
        career.talk.add(career.date, d);
    }

    // A scout sent out from the chat.
    if let Some(pid) = o.scout_player {
        match crate::career::market::scout(world, career, pid) {
            Ok(ready) => {
                let text = format!("Scouting {}: a report is due on {}", o.subject, super::day_text(ready));
                comms::commit(world, career, who, comms::CommitKind::Action, text.clone(), Some(ready), Some(conv_id));
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: text.clone() });
                notes.push(format!("{text}."));
            }
            Err(e) => notes.push(e),
        }
    }
    if let Some(pid) = o.second_look {
        match crate::career::scouting::work::second_look(world, career, pid) {
            Ok(text) => {
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: text.clone() });
                notes.push(text);
            }
            Err(e) => notes.push(e),
        }
    }
    if let (Some(club), Kind::Staff { staff }) = (o.scout_club, conv.kind) {
        let brief = crate::career::recruit::Brief { position: None, min_age: None, max_age: None, max_value: None, max_wage: None, target: Default::default() };
        match crate::career::recruit::assign(world, career, staff, crate::career::recruit::Focus::Club { id: club }, brief, Some(2)) {
            Ok(()) => {
                let text = format!("Watching {} for two months", o.subject);
                comms::commit(world, career, who, comms::CommitKind::Action, text.clone(), Some(career.date.add_days(60)), Some(conv_id));
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: text.clone() });
                notes.push(format!("{text}."));
            }
            Err(e) => notes.push(e),
        }
    }

    // The board hears about it.
    if o.board != 0.0 && !matches!(conv.kind, Kind::Press { .. }) {
        let club = career.club_id;
        crate::career::board::shift_confidence(career, club, o.board, "A conversation the board heard about");
    }

    // A team meeting reaches the whole squad.
    if conv.kind == Kind::Team {
        let room = if o.squad >= 0 { SQUAD_CAP() - conv.mood_moved } else { -SQUAD_CAP() - conv.mood_moved };
        let s = if o.squad >= 0 { o.squad.min(room.max(0)) } else { o.squad.max(room.min(0)) };
        if s != 0 {
            let ids: Vec<Id> = world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
            for id in ids {
                career.talk.shift_mood(id, s);
            }
            career.talk.conversations[i].mood_moved += s;
            notes.push(if s > 0 { "The squad responded well.".into() } else { "The room went quiet. Not everyone liked that.".into() });
        }
    }

    // Press: the squad and the board read the papers.
    if let Kind::Press { .. } = conv.kind {
        let room = if o.squad >= 0 { SQUAD_CAP() - conv.mood_moved } else { -SQUAD_CAP() - conv.mood_moved };
        let s = if o.squad >= 0 { o.squad.min(room.max(0)) } else { o.squad.max(room.min(0)) };
        if s != 0 {
            let ids: Vec<Id> = world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
            for id in ids {
                career.talk.shift_mood(id, s);
            }
            career.talk.conversations[i].mood_moved += s;
            notes.push(if s > 0 { "The players will like reading that.".into() } else { "That will not go down well in the dressing room.".into() });
        }
        if o.board != 0.0 {
            let club = career.club_id;
            crate::career::board::shift_confidence(career, club, o.board, "What you said to the press");
        }
        career.talk.conversations[i].quotes.push((a, said.clone()));
    }

    // The transcript.
    let by_ai = ai.is_some();
    let cleaned_primary = strip_speaker_prefix(&sanitized_reply, &conv.with_name);
    let cleaned_primary = if by_ai { strip_filler_phrases(&cleaned_primary) } else { cleaned_primary };
    let mut reply = (!cleaned_primary.is_empty())
        .then(|| cleaned_primary.chars().take(700).collect::<String>())
        .unwrap_or(fallback.clone());
    let aside_text = ai.as_ref().and_then(|r| r.aside.clone());
    let pace = ai.as_ref().and_then(|r| r.pace.clone());
    let tone = ai.and_then(|r| r.tone);
    if let Kind::Press { .. } = conv.kind {
        let next = if career.talk.conversations[i].questions.is_empty() { None } else { Some(career.talk.conversations[i].questions.remove(0)) };
        match next {
            Some(q) if !(by_ai && (reply.contains(&q) || reply.trim_end().ends_with('?'))) => reply = format!("{reply} {q}"),
            None => close = true,
            _ => {}
        }
    }
    // Hybrid patience & tension: split session time from emotional friction.
    // - Working sessions (own club staff) don't drain on normal questions.
    // - Micro-encounters naturally wrap up after 2 exchanges with no penalty.
    // - No double-dipping between rule negative-outcome cost and LLM patience verdict.
    // - Good talks reaching time limit get a WarmWrap (zero goodwill/memory cost).
    let mut extra_turns: Vec<Turn> = Vec::new();
    let mut curt = false;
    let mut suffix: Option<String> = None;
    let mut warm_wrapped = false;
    let user_turns_now = conv.turns.iter().filter(|t| t.user).count() + 1;
    let working = super::quick::is_working_session(world, career, &conv);
    if conv.micro && !close {
        if user_turns_now >= 2 {
            close = true;
            notes.push("You head on — brief word done.".into());
        }
    } else if !matches!(conv.kind, Kind::Press { .. }) && !close {
        use super::room::{self as rm, Reaction};
        let gravity = rm::gravity(world, career, &conv);
        let seed = hash_str(&format!("strain-{}-{}", conv.id, conv.turns.len()));
        let title = conv.room.as_ref().map(|r| r.title.clone());

        let negative_outcome = o.mood < 0 || o.trust < 0 || o.respect < 0 || o.squad < 0;
        let positive_outcome = o.mood > 0 || o.trust > 0 || o.respect > 0 || o.squad > 0 || led_patience > 0;

        // Reactive tension (-5 warm/engaged .. +5 frustrated/angry).
        let mut t_delta: i32 = 0;
        if o.key == "repeat" {
            t_delta += 1;
        }
        if negative_outcome || led_patience < 0 {
            t_delta += if led_patience <= -2 || o.mood <= -3 || o.trust <= -3 { 2 } else { 1 };
        } else if positive_outcome {
            t_delta -= 1;
        }
        if conv.fit < 0.8 && !positive_outcome {
            t_delta += 1;
        }
        let next_tension = (conv.tension + t_delta).clamp(-5, 5);
        career.talk.conversations[i].tension = next_tension;

        // Session length / patience cost without double-dipping.
        let mut cost = if working { 0 } else { 1 };
        // Productive turns in a good talk don't prematurely tick down before a soft cap.
        if !working && positive_outcome && next_tension <= 0 && conv.strain == 0 && user_turns_now < (conv.patience_max as usize).max(4) {
            cost = 0;
        }
        if o.key == "repeat" {
            cost += 1;
        }
        if conv.fit < 0.8 && !working {
            cost += 1;
        }
        // Avoid double-dipping: if AI-led already returned an explicit negative/positive patience shift,
        // don't ALSO charge the rule negative_outcome penalty on top.
        if negative_outcome && !(led && led_patience != 0) {
            cost += 1;
        }
        if conv.strain > 0 && next_tension > 0 {
            cost += 1;
        }
        let effective_led = if working && led_patience > 0 { 0 } else { led_patience };
        let left = (conv.patience - cost + effective_led).min(conv.patience_max);
        career.talk.conversations[i].patience = left.max(0);
        if conv.room.is_some() {
            // The one who answered uses up their own patience & tension too (synced with led_patience).
            if let Some(idx) = speaker {
                let (who, mname, strain, mtension, empty) = {
                    let m = &mut career.talk.conversations[i].room.as_mut().unwrap().members[idx];
                    m.tension = (m.tension + t_delta).clamp(-5, 5);
                    let m_left = (m.patience - cost + effective_led).min(m.patience_max).max(0);
                    m.patience = m_left;
                    if m.patience == 0 {
                        m.strain = m.strain.saturating_add(1);
                    }
                    (m.who, m.name.clone(), m.strain, m.tension, m.patience == 0)
                };
                if empty {
                    let r = if strain == 1 && mtension <= 1 {
                        Reaction::WarmWrap
                    } else {
                        rm::react(world, career, who, strain, gravity, false, rm::chair(&conv, who))
                    };
                    if r == Reaction::WarmWrap {
                        warm_wrapped = true;
                    }
                    {
                        let m = &mut career.talk.conversations[i].room.as_mut().unwrap().members[idx];
                        m.state = Some(r.state().into());
                        if matches!(r, Reaction::Excuse | Reaction::Storm) {
                            m.left = true;
                        }
                    }
                    rm::cost(world, career, who, r, title.as_deref());
                    notes.push(rm::sight(r, &mname, false));
                    match r {
                        Reaction::Sulk => curt = true,
                        _ => suffix = Some(rm::line(r, who, true, seed).to_string()),
                    }
                    if r == Reaction::Close {
                        career.talk.conversations[i].ended_by_them = true;
                        career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Warning, text: format!("{mname} closed the meeting.") });
                        close = true;
                    }
                }
            }
            let everyone_gone = career.talk.conversations[i].room.as_ref().is_some_and(|r| r.members.iter().all(|m| m.left));
            if everyone_gone {
                career.talk.conversations[i].ended_by_them = true;
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Warning, text: "Everyone has left the meeting.".into() });
                close = true;
            } else if !close && left <= 0 {
                // The room as a whole has reached its natural time or patience limit.
                let strain = conv.strain.saturating_add(1);
                career.talk.conversations[i].strain = strain;
                let room = career.talk.conversations[i].room.clone().unwrap();
                let live: Vec<&Member> = room.members.iter().filter(|m| !m.left).collect();
                let voice = live
                    .iter()
                    .find(|m| m.who == room.lead && Some(m.who) != conv.room.as_ref().and(Some(conv.with)))
                    .or(live.first())
                    .map(|m| (m.who, m.name.clone()));
                if let Some((lead, lname)) = voice {
                    let tol = rm::tolerance(world, career, lead, gravity);
                    if strain == 1 {
                        let first_react = if next_tension <= 1 { Reaction::WarmWrap } else { Reaction::Nudge };
                        let is_warm = first_react == Reaction::WarmWrap;
                        if is_warm {
                            warm_wrapped = true;
                        }
                        extra_turns.push(Turn {
                            user: false,
                            text: rm::line(first_react, lead, true, seed).into(),
                            tone: Some("aside".into()),
                            by_ai: false,
                            note: Some(if is_warm {
                                "Good point to wrap up the meeting — no goodwill lost.".into()
                            } else {
                                "The room wants to wrap up. Carrying on will cost some goodwill.".into()
                            }),
                            speaker: Some(lname.clone()),
                            speaker_who: Some(lead),
                            pace: None,
                            mood: Some(if is_warm { 1 } else { -1 }),
                            deltas: Vec::new(),
                            delta_reasons: Vec::new(),
                            quote: None,
                            show: None,
                            suggested_offer: None,
                            suggested_tactic: None,
                        });
                        rm::cost(world, career, lead, first_react, title.as_deref());
                        career.talk.conversations[i].state = Some(first_react.state().into());
                        if let Some(m) = career.talk.conversations[i].room.as_mut().and_then(|r| r.members.iter_mut().find(|m| m.who == lead)) {
                            if m.state.is_none() {
                                m.state = Some(first_react.state().into());
                            }
                        }
                        career.talk.conversations[i].log.push(LogEntry {
                            kind: if is_warm { LogKind::Info } else { LogKind::Warning },
                            text: if is_warm {
                                format!("{lname} suggested wrapping up on a good note.")
                            } else {
                                format!("{lname} asked to wrap the meeting up.")
                            },
                        });
                    } else if i32::from(strain) <= tol + 1 {
                        notes.push(rm::restless(seed).to_string());
                        career.talk.conversations[i].state = Some("restless".into());
                        let ids: Vec<Who> = live.iter().map(|m| m.who).collect();
                        for w in ids {
                            if let Who::Player(p) = w {
                                career.talk.shift_mood(p, -1);
                            }
                        }
                        if let Some(r) = career.talk.conversations[i].room.as_mut() {
                            for m in r.members.iter_mut().filter(|m| !m.left) {
                                m.patience = (m.patience - 1).max(0);
                            }
                        }
                    } else {
                        extra_turns.push(Turn {
                            user: false,
                            text: rm::line(Reaction::Close, lead, true, seed).into(),
                            tone: Some("aside".into()),
                            by_ai: false,
                            note: None,
                            speaker: Some(lname.clone()),
                            speaker_who: Some(lead),
                            pace: None,
                            mood: Some(-2),
                            deltas: Vec::new(),
                            delta_reasons: Vec::new(),
                            quote: None,
                            show: None,
                            suggested_offer: None,
                            suggested_tactic: None,
                        });
                        let ids: Vec<Who> = live.iter().map(|m| m.who).collect();
                        for w in ids {
                            rm::cost(world, career, w, if w == lead { Reaction::Close } else { Reaction::Insist }, title.as_deref());
                        }
                        career.talk.conversations[i].ended_by_them = true;
                        career.talk.conversations[i].state = Some("closed by the room".into());
                        if let Some(m) = career.talk.conversations[i].room.as_mut().and_then(|r| r.members.iter_mut().find(|m| m.who == lead)) {
                            m.state = Some(Reaction::Close.state().into());
                        }
                        career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Warning, text: format!("{lname} brought the meeting to an end.") });
                        close = true;
                    }
                }
            } else if !working && rm::is_running_low(left, conv.patience_max, user_turns_now, next_tension) && conv.strain == 0 {
                notes.push(rm::restless(seed).to_string());
            }
        } else if left <= 0 || npc_ends {
            // One to one.
            let strain = if npc_ends { 99 } else { conv.strain.saturating_add(1) };
            career.talk.conversations[i].strain = strain;
            let who = conv.with;
            let r = if npc_ends {
                if phone {
                    Reaction::HangUp
                } else if next_tension >= 3 {
                    Reaction::Storm
                } else {
                    Reaction::Excuse
                }
            } else if strain == 1 && next_tension <= 1 {
                Reaction::WarmWrap
            } else {
                rm::react(world, career, who, strain, gravity, phone, rm::chair(&conv, who))
            };
            if r == Reaction::WarmWrap {
                warm_wrapped = true;
            }
            rm::cost(world, career, who, r, None);
            career.talk.conversations[i].state = Some(r.state().into());
            notes.push(rm::sight(r, &conv.with_name, phone));
            if r.leaves() {
                suffix = Some(rm::line(r, who, false, seed).to_string());
                career.talk.conversations[i].ended_by_them = true;
                career.talk.conversations[i].log.push(LogEntry {
                    kind: LogKind::Warning,
                    text: format!("{} ended the conversation.", conv.with_name),
                });
                close = true;
            } else if r == Reaction::Sulk {
                curt = true;
            } else if r == Reaction::WarmWrap {
                suffix = Some(rm::line(r, who, false, seed).to_string());
                career.talk.conversations[i].log.push(LogEntry {
                    kind: LogKind::Info,
                    text: format!("{} is happy to wrap up whenever you're ready.", conv.with_name),
                });
            } else {
                suffix = Some(rm::line(r, who, false, seed).to_string());
                career.talk.conversations[i]
                    .log
                    .push(LogEntry { kind: LogKind::Warning, text: format!("{} wants to finish. Carrying on will cost some goodwill.", conv.with_name) });
            }
        } else if !working && rm::is_running_low(left, conv.patience_max, user_turns_now, next_tension) && conv.strain == 0 {
            let seed = hash_str(&format!("low-{}-{}", conv.id, conv.turns.len()));
            notes.push(rm::running_low(world, conv.with, &conv.with_name, phone, seed));
        }
    }
    // How they took it, for the mood ring (the press room shows each
    // reporter's warmth instead).
    let strained_for_mood = curt || (suffix.is_some() && !warm_wrapped);
    let felt = (!matches!(conv.kind, Kind::Press { .. })).then(|| reaction(o.mood, o.trust, o.respect, o.squad, strained_for_mood));
    if curt && !by_ai {
        reply = super::room::line(super::room::Reaction::Sulk, conv.with, conv.room.is_some(), hash_str(&format!("curt-{}-{}", conv.id, conv.turns.len())))
            .to_string();
    }
    if let Some(sfx) = suffix {
        reply = format!("{} {sfx}", reply.trim_end());
    }
    // Someone else in the room chips in.
    // In AI-led mode, only emit a bystander turn when the model actually wrote an
    // aside (avoid injecting mismatched non-AI canned lines into AI conversations).
    if let Some(asd) = aside.filter(|_| !close) {
        let m = career.talk.conversations[i].room.as_ref().map(|r| r.members[asd.member].clone());
        if let Some(m) = m.filter(|m| !m.left) {
            let seed = hash_str(&format!("aside-{}-{}", conv.id, conv.turns.len()));
            let ai_line = aside_text
                .as_deref()
                .map(|t| {
                    let (clean_json, _) = super::verdict::strip_leaked_verdict(t);
                    strip_filler_phrases(&strip_speaker_prefix(&clean_json, &m.name))
                })
                .filter(|t| !t.trim().is_empty());
            let maybe_text = if led && by_ai {
                ai_line.clone()
            } else {
                Some(ai_line.clone().unwrap_or_else(|| super::room::aside_line(asd.key, seed).to_string()))
            };
            if let Some(text) = maybe_text {
                if let Who::Player(p) = m.who {
                    if asd.mood != 0 {
                        career.talk.shift_mood(p, asd.mood);
                    }
                }
                if asd.key == "aside_defend" {
                    super::memory::note(world, career, m.who, super::memory::Kind::Criticism, &[Who::User], "was criticised in front of the others", -2, 5);
                }
                extra_turns.insert(
                    0,
                    Turn {
                        user: false,
                        text,
                        tone: Some("aside".into()),
                        by_ai: ai_line.is_some(),
                        note: None,
                        speaker: Some(m.name.clone()),
                        speaker_who: Some(m.who),
                        pace: None,
                        mood: Some(asd.mood.signum() as i8),
                        deltas: Vec::new(),
                        delta_reasons: Vec::new(),
                        quote: None,
                        show: None,
                        suggested_offer: None,
                        suggested_tactic: None,
                    },
                );
            }
        }
    }
    let next_board = super::screen::BoardSnapshot::capture(world, career);
    let next_deal = super::screen::DealSnapshot::capture(career, screen_ctx);
    let said_lower = said.to_lowercase();
    {
        let c = &mut career.talk.conversations[i];
        c.board_snapshot = Some(next_board);
        if next_deal.is_some() {
            c.deal_snapshot = next_deal;
        }
        if a != Approach::Other && !c.used.contains(&a) {
            c.used.push(a);
        }
        super::quick::update_resolution(c, v_resolved.as_deref(), a, &o, made_promise_or_action, &said_lower);
        let user_addressed_to = if c.room.is_some() {
            addr.as_ref()
                .filter(|ad| !ad.group && (ad.how.personal() || matches!(ad.how, super::room::How::Subject)))
                .map(|_| conv.with_name.clone())
        } else {
            None
        };
        c.turns.push(Turn {
            user: true,
            text: said,
            tone: user_tone.map(str::to_string),
            by_ai: false,
            note: None,
            speaker: user_addressed_to,
            speaker_who: None,
            pace: None,
            mood: None,
            deltas: Vec::new(),
            delta_reasons: Vec::new(),
            quote: None,
            show: user_show,
            suggested_offer: None,
            suggested_tactic: None,
        });
        let (speaker, speaker_who) = if conv.kind == Kind::Team && c.room.is_none() {
            (None, None)
        } else {
            (Some(conv.with_name.clone()), Some(conv.with))
        };
        let npc_tone = refine_npc_tone(tone, &reply, o.mood < 0 || o.trust < 0 || o.respect < 0 || had_negative_happiness).or_else(|| {
            felt.map(|m| match m {
                2 => "excited",
                1 => "warm",
                -1 => "annoyed",
                -2 => "angry",
                _ => "calm",
            }
            .to_string())
        });
        let mut turn_deltas: Vec<(String, i32)> = Vec::new();
        if applied_mood != 0 {
            turn_deltas.push(("Morale".into(), applied_mood));
        }
        if o.trust != 0 {
            turn_deltas.push(("Relationship".into(), o.trust));
        }
        if o.respect != 0 {
            turn_deltas.push(("Respect".into(), o.respect));
        }
        if o.squad != 0 {
            turn_deltas.push(("Squad Morale".into(), o.squad));
        }
        let b_shift = o.board.round() as i32;
        if b_shift != 0 {
            turn_deltas.push(("Board".into(), b_shift));
        }
        if o.fee_adj != 0 {
            // Positive for the manager when asking price softens (negative %)
            turn_deltas.push(("Asking %".into(), o.fee_adj));
        }
        if o.interest_adj != 0 {
            turn_deltas.push(("Interest".into(), o.interest_adj));
        }
        let reasons = super::quick::delta_reasons(world, &conv, &o, &turn_deltas, made_promise_or_action, strained_for_mood);
        c.turns.push(Turn {
            user: false,
            text: reply,
            tone: npc_tone,
            by_ai,
            note: (!notes.is_empty()).then(|| notes.join(" ")),
            speaker,
            speaker_who,
            pace,
            mood: felt,
            deltas: turn_deltas,
            delta_reasons: reasons,
            quote: None,
            show: npc_show,
            suggested_offer: npc_offer,
            suggested_tactic: npc_tactic,
        });
        c.turns.extend(extra_turns);
    }
    if close {
        // Saying goodbye is the player ending it; anything else (the
        // model or the room closing it) is the other side.
        if a == Approach::Goodbye {
            finish(world, career, conv_id)?;
        } else {
            self::close(world, career, conv_id, false)?;
        }
    }
    let c = career.talk.conversations.iter().find(|c| c.id == conv_id).unwrap().clone();
    Ok(view(world, career, &c))
}

/// Extracts an optional legacy `[Tone: assertive]` prefix sent by the chat UI.
pub(crate) fn parse_user_tone(text: &str) -> (Option<&str>, &str) {
    let t = text.trim_start();
    if let Some(rest) = t.strip_prefix("[Tone:") {
        if let Some(end) = rest.find(']') {
            let tone = rest[..end].trim();
            let body = rest[end + 1..].trim_start();
            if !tone.is_empty() {
                return (Some(tone), body);
            }
        }
    }
    (None, text)
}

/// Follows natural-language management commands in classic (non-AI) talks ("stay late
/// for extra training", "take a vacation", "learn English / language class",
/// "mentor the youngsters"), and press mind-games.
fn apply_natural_directives(
    world: &World,
    career: &mut Career,
    conv_idx: usize,
    conv: &Conversation,
    text: &str,
    user_tone: Option<&str>,
    led: bool,
) -> Option<String> {
    let low = text.to_lowercase();
    let who = conv.with;

    // 0. Press conference mind games aimed at the upcoming rival manager/club
    if matches!(conv.kind, Kind::Press { .. }) {
        let is_taunt = low.contains("pressure")
            || low.contains("bottle")
            || low.contains("scared")
            || low.contains("weak")
            || low.contains("overrated")
            || low.contains("arrogant")
            || low.contains("mind games")
            || low.contains("beat them easily");
        if is_taunt {
            if let Some(note) = crate::career::pds::events::press_answer(world, career, Approach::MindGames, 5) {
                if let Some(f) = career.next_fixture().cloned() {
                    let opp = if f.home == career.club_id { f.away } else { f.home };
                    let opp_name = world.club(opp).map(|c| c.name.clone()).unwrap_or_else(|| "Rivals".into());
                    let opp_mgr = world
                        .club_staff(opp)
                        .find(|s| s.role == crate::model::StaffRole::Manager)
                        .map(|s| s.person.full_name())
                        .unwrap_or_else(|| format!("{opp_name} boss"));
                    let rattled = career.pds.mind_games.iter().any(|&(c, k)| c == opp && k == crate::pds::Kind::RivalMindGames);
                    let quote = if rattled {
                        format!("\"{opp_mgr} looked visibly irritated when asked about your comments ahead of the clash with {opp_name}.\"")
                    } else {
                        format!("\"{opp_mgr} brushed off your pre-match mind games: 'We will do our talking on the pitch.'\"")
                    };
                    crate::career::news::club_story(
                        world,
                        career,
                        crate::career::news::Category::Match,
                        &format!("Pre-match mind games spark response from {opp_mgr}"),
                        &format!("{quote} {note}"),
                        4,
                    );
                }
                career.talk.conversations[conv_idx].log.push(LogEntry { kind: LogKind::Action, text: note.clone() });
                return Some(format!("🔥 Mind games: {note}"));
            }
        }
    }

    // 0b. Explicit promise to submit a transfer bid for an external player (safety net if AI omits changes.promise, or Classic mode).
    if let Kind::Agent { player } | Kind::Player { player } = conv.kind {
        let external = world.player(player).is_some_and(|p| p.club_id != Some(career.club_id));
        if external {
            let committed_bid = [
                "make a bid",
                "make bid",
                "submit a bid",
                "put in a bid",
                "put a bid",
                "will bid",
                "i'll bid",
                "we'll bid",
                "going to bid",
                "make an offer",
                "submit an offer",
                "send an offer",
                "put in an offer",
                "table a bid",
                "lodge a bid",
            ]
            .iter()
            .any(|phrase| low.contains(phrase));
            if committed_bid {
                let already = career.talk.comms.commitments.iter().any(|c| {
                    c.status == comms::CommitStatus::Open
                        && matches!(c.spec, Some(comms::PromiseSpec::MakeBid { player: p }) if p == player)
                });
                if !already {
                    let pname = world.player(player).map(|p| p.person.full_name()).unwrap_or_else(|| "the player".into());
                    let due = career.date.add_days(14);
                    let label = format!("Submit a transfer bid for {pname} within 14 days");
                    comms::commit_with_spec(
                        world,
                        career,
                        conv.with,
                        comms::CommitKind::Promise,
                        label.clone(),
                        Some(due),
                        Some(conv.id),
                        Some(comms::PromiseSpec::MakeBid { player }),
                    );
                    career.talk.conversations[conv_idx].log.push(LogEntry { kind: LogKind::Promise, text: label.clone() });
                    return Some(format!("Promise logged: {label} (due {}).", due));
                }
            }
        }
    }

    if !matches!(who, Who::Player(_) | Who::Staff(_)) {
        return None;
    }
    let trust = relations::get(world, career, who, Who::User).trust;
    let conv_id = conv.id;

    // 0c. Calling a club staff member or player in to your office / training ground during a phone call.
    if career.talk.conversations[conv_idx].method == Method::Phone {
        let ask_summon = [
            "come to my office",
            "come to the office",
            "come into my office",
            "come see me",
            "meet me in my office",
            "meet me at the office",
            "get to my office",
            "pop into my office",
            "come to the training ground",
            "meet me at the training ground",
            "meet me in town",
            "meet for coffee",
            "meet for dinner",
            "come over here",
            "come in now",
        ]
        .iter()
        .any(|p| low.contains(p));
        if ask_summon {
            let dest = if low.contains("training") {
                crate::career::agenda::Place::TrainingGround
            } else if low.contains("boardroom") {
                crate::career::agenda::Place::Boardroom
            } else if low.contains("town") || low.contains("coffee") || low.contains("dinner") || low.contains("lunch") || low.contains("pub") {
                crate::career::agenda::Place::Town
            } else if low.contains("office") {
                crate::career::agenda::Place::Office
            } else {
                super::whereabouts::manager_place(career)
            };
            return Some(summon_in_conv(world, career, conv_idx, who, dest));
        }
    }

    // 1. Stay late / extra training (classic-only; AI-led uses Verdict::extra_training)
    if !led && (low.contains("stay late") || low.contains("extra training") || low.contains("overtime") || low.contains("extra session")) {
        if let Who::Player(pid) = who {
            let p = world.player(pid)?;
            let prof = p.hidden.personality.professionalism;
            let cond = career.players.get(&pid).map(|s| s.condition).unwrap_or(1.0);
            let harsh = matches!(user_tone, Some("assertive" | "passionate"));
            if cond < 0.45 {
                career.talk.shift_mood(pid, -3);
                return Some("✗ Pushed back: too fatigued for extra training right now.".into());
            }
            if trust >= 10 || prof >= 55 || harsh {
                if let Some(st) = career.players.get_mut(&pid) {
                    st.condition = (st.condition - 0.07).max(0.35);
                }
                if let Some(tp) = career.training.players.get_mut(&pid) {
                    // `jaded` is on a 0.0..=1.0 scale (C1.4 unit fix).
                    tp.jaded = (tp.jaded + 0.04).min(1.0);
                }
                let mood_delta = if prof >= 65 { 2 } else if harsh { -2 } else { 0 };
                if mood_delta != 0 {
                    career.talk.shift_mood(pid, mood_delta);
                }
                let msg = format!("{} agreed to stay late for extra training this week", p.person.full_name());
                comms::commit(world, career, who, comms::CommitKind::Action, msg.clone(), Some(career.date.add_days(7)), Some(conv_id));
                career.talk.conversations[conv_idx].log.push(LogEntry { kind: LogKind::Action, text: msg.clone() });
                return Some(format!("✓ {msg}."));
            } else {
                career.talk.shift_mood(pid, -2);
                return Some(format!("✗ {} pushed back on staying late (needs higher trust or professionalism).", p.person.first_name));
            }
        }
    }

    // 2. Take a vacation / rest / days off (classic-only; AI-led uses Verdict::grant_leave)
    if !led && (low.contains("take a vacation") || low.contains("take vacation") || low.contains("days off") || low.contains("take a break") || low.contains("rest now")) {
        if let Who::Player(pid) = who {
            if comms::on_leave(career, pid) {
                return Some("He is already on leave.".into());
            }
            let days = if low.contains("week") { 7 } else { 3 };
            let until = career.date.add_days(days);
            career.talk.comms.leave.insert(pid, until);
            if let Some(tp) = career.training.players.get_mut(&pid) {
                tp.jaded = (tp.jaded - 0.18).max(0.0);
            }
            career.talk.shift_mood(pid, 5);
            relations::adjust(career, who, Who::User, 3, 1, 0);
            let msg = format!("Time off until {} ({days} days away from training and matches)", super::day_text(until));
            comms::commit(world, career, who, comms::CommitKind::Action, msg.clone(), Some(until), Some(conv_id));
            career.talk.conversations[conv_idx].log.push(LogEntry { kind: LogKind::Action, text: msg.clone() });
            return Some(format!("✓ {msg}."));
        }
    }

    // 3. Language class / course
    if low.contains("language class") || low.contains("language course") || low.contains("take lessons") || low.contains("learn english") || low.contains("learn the language") {
        let club_lang = crate::attrs::native_language(world.club_nation(career.club_id)).to_string();
        let already_fluent = super::npc_languages(world, who)
            .iter()
            .any(|(l, lvl)| l.eq_ignore_ascii_case(&club_lang) && *lvl >= 80);
        if already_fluent {
            return Some(format!("Already fluent in {club_lang}."));
        }
        if !career.talk.language_courses.iter().any(|c| c.who == who && c.language.eq_ignore_ascii_case(&club_lang)) {
            career.talk.language_courses.push(super::LanguageCourse {
                who,
                language: club_lang.clone(),
                club_paid: true,
                started: career.date,
                weekly_cost: 600,
            });
            if let Who::Player(pid) = who {
                career.talk.shift_mood(pid, 4);
            }
            relations::adjust(career, who, Who::User, 3, 2, 0);
            let msg = format!("Enrolled in club-funded {club_lang} classes (£600/wk)");
            comms::commit(world, career, who, comms::CommitKind::Action, msg.clone(), None, Some(conv_id));
            career.talk.conversations[conv_idx].log.push(LogEntry { kind: LogKind::Action, text: msg.clone() });
            return Some(format!("✓ {msg}."));
        }
        return Some(format!("Already taking {club_lang} classes."));
    }

    // 4. Mentor youngsters
    if low.contains("mentor") || low.contains("help the young") || low.contains("guide the academy") {
        if let Who::Player(pid) = who {
            let p = world.player(pid)?;
            if world.age(&p.person) >= 24 && (trust >= 0 || p.hidden.personality.professionalism >= 55) {
                career.talk.shift_mood(pid, 3);
                relations::adjust(career, who, Who::User, 2, 3, 0);
                let msg = format!("{} agreed to mentor the younger players", p.person.full_name());
                comms::commit(world, career, who, comms::CommitKind::Action, msg.clone(), None, Some(conv_id));
                career.talk.conversations[conv_idx].log.push(LogEntry { kind: LogKind::Action, text: msg.clone() });
                return Some(format!("✓ {msg}."));
            }
        }
    }

    None
}

/// Calls a club staff member or player in to `dest` and upgrades the active phone call
/// into a face-to-face conversation at that location.
pub(crate) fn summon_in_conv(
    world: &World,
    career: &mut Career,
    conv_idx: usize,
    who: Who,
    dest: crate::career::agenda::Place,
) -> String {
    match super::whereabouts::summon(world, career, who, dest) {
        Ok(msg) => {
            let comms_place = match dest {
                crate::career::agenda::Place::TrainingGround => comms::Place::TrainingGround,
                crate::career::agenda::Place::Stadium => comms::Place::Stadium,
                crate::career::agenda::Place::Town => comms::Place::Town,
                _ => comms::Place::Office,
            };
            if let Some(c) = career.talk.conversations.get_mut(conv_idx) {
                c.method = Method::FaceToFace;
                c.place = comms_place;
                c.log.push(LogEntry { kind: LogKind::Action, text: msg.clone() });
            }
            msg
        }
        Err(reason) => {
            if let Some(c) = career.talk.conversations.get_mut(conv_idx) {
                c.log.push(LogEntry { kind: LogKind::Info, text: reason.clone() });
            }
            reason
        }
    }
}

/// Returns true only when the manager explicitly requested a training/recovery
/// adjustment or approved one that the staff member just proposed.
fn training_adjust_authorised(conv: &Conversation, said: &str) -> bool {
    let low = said.to_lowercase();
    let explicit_request = [
        "training",
        "recovery",
        "rest day",
        "light load",
        "lighter",
        "ease off",
        "give them a rest",
        "rest the tired",
        "rest tired",
        "session",
        "sessions",
        "schedule",
        "set piece",
        "set-piece",
        "tactical shape",
        "ball mastery",
        "light technical",
        "switch tomorrow",
        "change tomorrow",
    ]
    .iter()
    .any(|k| low.contains(k));
    if explicit_request {
        return true;
    }

    // Check whether the last NPC turn proposed a training/recovery adjustment and the manager approved it.
    let last_npc = conv.turns.iter().rev().find(|t| !t.user).map(|t| t.text.to_lowercase()).unwrap_or_default();
    let npc_proposed_training = [
        "switch",
        "change",
        "adjust",
        "suggest",
        "recommend",
        "should we",
        "want me to",
        "shall i",
        "could move",
        "move them to light",
    ]
    .iter()
    .any(|k| last_npc.contains(k))
        && ["training", "recovery", "rest", "session", "light load", "set piece", "tactical", "schedule"]
            .iter()
            .any(|k| last_npc.contains(k));
    if !npc_proposed_training {
        return false;
    }

    let approved = [
        "yes",
        "yeah",
        "yep",
        "ok",
        "okay",
        "sure",
        "do it",
        "go ahead",
        "sounds good",
        "agreed",
        "good idea",
        "fine",
        "alright",
        "all right",
        "make it",
        "sort it",
        "please do",
    ]
    .iter()
    .any(|w| {
        let mut from = 0;
        while let Some(i) = low[from..].find(w) {
            let a = from + i;
            let b = a + w.len();
            let before = low[..a].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
            let after = low[b..].chars().next().is_none_or(|c| !c.is_alphanumeric());
            if before && after {
                return true;
            }
            from = b;
        }
        false
    });
    approved
}

/// Turns the model's verdict into this turn's outcome, inside the caps.
/// Changes the outcome type cannot carry (happiness, how they see the
/// manager, a raised wage demand, other promises) are applied here.
/// Returns the patience the model added (+) or took (-).
#[allow(clippy::too_many_arguments)]
fn apply_verdict(
    world: &World,
    career: &mut Career,
    i: usize,
    speaker: Option<usize>,
    conv: &Conversation,
    said: &str,
    v: &super::verdict::Verdict,
    ai_tone: Option<&str>,
    o: &mut Outcome,
    npc_ends: &mut bool,
    notes: &mut Vec<String>,
) -> i32 {
    use super::verdict::{capped, note_moved, Change};
    // Per-member caps inside a multi-person room so one exchange does not exhaust
    // another attendee's relationship/respect allowance (C1.6).
    let moved = match speaker {
        Some(idx) => career.talk.conversations[i].room.as_ref().and_then(|r| r.members.get(idx)).map(|m| m.ai_moved.clone()).unwrap_or_default(),
        None => career.talk.conversations[i].ai_moved.clone(),
    };
    let mut track: Vec<(Change, f64)> = Vec::new();
    let mut take = |c: Change| {
        let x = capped(v, c, &moved);
        track.push((c, x));
        x
    };
    o.mood = take(Change::Morale) as i32;
    o.trust = take(Change::Relationship) as i32;
    o.respect = take(Change::Respect) as i32;
    o.squad = take(Change::SquadMorale) as i32;
    o.board = take(Change::BoardConfidence) as f32;
    let happiness = take(Change::Happiness) as i32;
    let wage = take(Change::WageDemand) as i32;
    let asking_delta = take(Change::AskingPrice) as i32;
    let interest_delta = match take(Change::TransferInterest) as i32 {
        // Nobody has asked them to come.
        up if up > 0 && conv.small_talk => 0,
        delta => delta,
    };
    let patience = take(Change::Patience) as i32;
    let who = conv.with;
    let pronoun = if matches!(who, Who::Player(_)) { "He" } else { "They" };

    // Selling club rep's asking price shift (capped per chat and globally -10..=15%).
    if let (Kind::ClubRep { player, .. }, true) = (conv.kind, asking_delta != 0) {
        let ours = world.player(player).is_some_and(|p| p.club_id == Some(career.club_id));
        if !ours {
            let shifted = career.talk.shift_fee_adj(player, asking_delta);
            if shifted != 0 {
                o.fee_adj = i32::from(shifted);
                let msg = if shifted < 0 {
                    format!("Their asking price softened ({shifted}%).")
                } else {
                    format!("Their asking price hardened (+{shifted}%).")
                };
                notes.push(msg.clone());
                career.talk.conversations[i].log.push(LogEntry {
                    kind: if shifted > 0 { LogKind::Warning } else { LogKind::Info },
                    text: msg,
                });
            }
        }
    }
    // External target's eagerness boost from tactical role pitching or persuasive talks.
    if interest_delta != 0 {
        if let Kind::Player { player } | Kind::Agent { player } | Kind::Guardian { player } = conv.kind {
            let external = world.player(player).is_some_and(|p| p.club_id != Some(career.club_id));
            if external {
                let shifted = career.talk.shift_interest_boost(player, interest_delta);
                if shifted != 0 {
                    o.interest_adj = i32::from(shifted);
                    let msg = if shifted > 0 {
                        format!("He seems keener on joining your project (+{shifted} interest).")
                    } else {
                        format!("He cooled on the move ({shifted} interest).")
                    };
                    notes.push(msg);
                }
            }
        }
    }

    // Happiness from talks: a slower, lasting change (fades weekly).
    if let (Kind::Player { player }, true) = (conv.kind, happiness != 0) {
        let g = career.talk.glow.entry(player).or_default();
        *g = (i32::from(*g) + happiness).clamp(-30, 30) as i8;
        notes.push(if happiness > 0 { format!("{pronoun} feels more settled at the club.") } else { format!("{pronoun} is less happy at the club.") });
    }
    // The agent's wage demand: softer is a concession (capped per season), harder goes on the demand.
    if let Kind::Agent { player } = conv.kind {
        if wage < 0 {
            o.concession = (-wage) as u8;
        } else if wage > 0 {
            let so_far = moved.get("wage_up").copied().unwrap_or(0.0) as i32;
            let up = wage.min((super::verdict::WAGE_UP_CHAT() - so_far).max(0));
            if up > 0 {
                let user = career.club_id;
                if let Some(d) = career.market.deals.iter_mut().find(|d| d.player_id == player && d.to == user && d.stage == Stage::PersonalTerms) {
                    if let Some(dem) = d.demand.as_mut() {
                        dem.wage_weekly = (dem.wage_weekly * i64::from(100 + up) / 100) / 50 * 50;
                    }
                }
                *career.talk.conversations[i].ai_moved.entry("wage_up".into()).or_default() += f64::from(up);
                notes.push(format!("The agent now wants {up}% more in wages."));
            }
        }
    }
    // Favoured or disliked personnel.
    if let Some(view) = v.view_of_you.as_deref() {
        let now = match view {
            "favoured" => 1,
            "disliked" => -1,
            _ => 0,
        };
        let before = career.talk.regard_of(who);
        if now != before {
            if now == 0 {
                career.talk.regard.remove(&who.key());
            } else {
                career.talk.regard.insert(who.key(), now);
            }
            let (line, mem, e) = match now {
                1 => (format!("{} now counts you among his favoured personnel.", conv.with_name), "came to count you as a favoured person", 3),
                -1 => (format!("{} now counts you among the people he dislikes.", conv.with_name), "came to dislike you", -3),
                _ => (format!("{} no longer feels strongly about you either way.", conv.with_name), "cooled on you", -1),
            };
            notes.push(line.clone());
            career.talk.conversations[i].log.push(LogEntry { kind: if now < 0 { LogKind::Warning } else { LogKind::Info }, text: line });
            super::memory::remember(career, who, super::memory::Kind::Talk, &[Who::User], mem, e, 6);
        }
    }
    // Staff training adjustment agreed to in chat (U7.2).
    // Guard against small-model hallucinations: only mutate training when the
    // manager actually requested a training change or approved one the staff proposed.
    if let Some(adj) = v.training_adjust.as_deref() {
        let own_staff = matches!(conv.kind, Kind::Staff { staff } if world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id)));
        if own_staff && training_adjust_authorised(conv, said) {
            let mut summary_msg = String::new();
            match adj {
                "recovery" | "light_technical" => {
                    let tom_idx = usize::from(career.date.add_days(1).weekday());
                    if let Some(day) = career.training.schedule.get_mut(tom_idx) {
                        let s = if adj == "recovery" {
                            crate::career::training::Session::Recovery
                        } else {
                            crate::career::training::Session::BallMastery
                        };
                        day[0] = s;
                        day[1] = crate::career::training::Session::Rest;
                    }
                    summary_msg = if adj == "recovery" {
                        "Training updated: tomorrow's sessions switched to Recovery & Rest.".into()
                    } else {
                        "Training updated: tomorrow's sessions switched to Ball Mastery (Light Technical) & Rest.".into()
                    };
                }
                "set_pieces" => {
                    let tom_idx = usize::from(career.date.add_days(1).weekday());
                    if let Some(day) = career.training.schedule.get_mut(tom_idx) {
                        day[0] = crate::career::training::Session::SetPieces;
                    }
                    summary_msg = "Training updated: tomorrow morning switched to Set Pieces.".into();
                }
                "tactical" => {
                    let tom_idx = usize::from(career.date.add_days(1).weekday());
                    if let Some(day) = career.training.schedule.get_mut(tom_idx) {
                        day[0] = crate::career::training::Session::Shape;
                    }
                    summary_msg = "Training updated: tomorrow morning switched to Tactical Shape.".into();
                }
                "rest_tired" => {
                    let mut rested = 0usize;
                    let tired_ids: Vec<Id> = world
                        .squad(career.club_id)
                        .filter(|p| career.players.get(&p.id).is_some_and(|s| s.condition < 0.82 && s.injury_days == 0))
                        .map(|p| p.id)
                        .collect();
                    for pid in tired_ids {
                        if let Some(pt) = career.training.players.get_mut(&pid) {
                            pt.load = crate::career::training::PlayerLoad::Light;
                            rested += 1;
                        }
                    }
                    summary_msg = format!("Training updated: {rested} fatigued player(s) moved to Light load.");
                }
                _ => {}
            }
            if !summary_msg.is_empty() {
                notes.push(summary_msg.clone());
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: summary_msg.clone() });
                let mem_text = match adj {
                    "recovery" => "switched tomorrow's training to Recovery & Rest".to_string(),
                    "light_technical" => "switched tomorrow's training to Ball Mastery & Rest".to_string(),
                    "set_pieces" => "switched tomorrow morning's training to Set Pieces".to_string(),
                    "tactical" => "switched tomorrow morning's training to Tactical Shape".to_string(),
                    "rest_tired" => "moved fatigued players onto a lighter training load".to_string(),
                    _ => summary_msg.trim_start_matches("Training updated: ").trim_end_matches('.').to_string(),
                };
                let src = format!("train-adj:{}:{adj}", conv.id);
                let mem_sentiment = sentiment_from_reaction(o.mood + o.trust + o.respect, ai_tone);
                super::memory::remember_with_source(
                    career,
                    who,
                    super::memory::Kind::Talk,
                    &[Who::User],
                    &mem_text,
                    mem_sentiment,
                    5,
                    Some(src),
                );
            }
        }
    }
    // Contract / pay-rise interest welcomed in chat (U1.1 + U7.3 auto-promise).
    if v.contract_interest {
        let external_no_deal = match conv.kind {
            Kind::Player { player } | Kind::Agent { player } => {
                let ours = world.player(player).is_some_and(|p| p.club_id == Some(career.club_id) && p.loan.is_none());
                let deal = career
                    .market
                    .deals
                    .iter()
                    .any(|d| d.player_id == player && d.to == career.club_id && d.stage == Stage::PersonalTerms && d.kind != crate::career::market::DealKind::Loan);
                !ours && !deal
            }
            _ => false,
        };
        let own_staff = matches!(conv.kind, Kind::Staff { staff } if world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id)));
        let msg = match conv.kind {
            Kind::Staff { .. } if own_staff => format!("{} is open to a pay rise — use 'Offer a pay rise' to formalise it.", conv.with_name),
            Kind::Staff { .. } => format!("{} hinted they could be open to an approach if your club comes calling.", conv.with_name),
            _ if external_no_deal => format!("{} indicates interest in a move — submit a transfer bid to his club to open formal talks.", conv.with_name),
            _ => format!("{} is open to improved terms — open Contract Talks to put a formal offer on the table.", conv.with_name),
        };
        notes.push(msg.clone());
        career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Info, text: msg });
        // If the manager explicitly committed to offering a new deal soon and the LLM left promise null, log it!
        if v.promise.is_none() && !external_no_deal {
            let low_said = said.to_lowercase();
            let committed = ["will", "soon", "promise", "offer", "sort", "give you", "new contract", "new deal", "pay rise", "payraise", "raise"]
                .iter()
                .any(|w| low_said.contains(w));
            if committed {
                if let Kind::Player { player } | Kind::Agent { player } = conv.kind {
                    let already = career.talk.comms.commitments.iter().any(|c| {
                        c.status == comms::CommitStatus::Open
                            && matches!(c.spec, Some(comms::PromiseSpec::NewContract { player: p }) if p == player)
                    });
                    if !already {
                        let due = career.date.add_days(30);
                        let label = "Offer a new contract".to_string();
                        comms::commit_with_spec(
                            world,
                            career,
                            conv.with,
                            comms::CommitKind::Promise,
                            label.clone(),
                            Some(due),
                            Some(conv.id),
                            Some(comms::PromiseSpec::NewContract { player }),
                        );
                        notes.push(format!("Promise logged: {label} (due {}).", due));
                        career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Promise, text: label });
                    }
                } else if own_staff {
                    log_staff_raise_promise(world, career, i, who, conv.id, notes);
                }
            }
        }
    }
    // Promises (U1.3 + U7.5 + QA P0 #2/#3): support structured drop/sell/sign/contract/no_sale/target
    // promises across chat kinds, keep player tactical directives separate from manager promises,
    // and avoid logging untrackable free-text catch-all promises (Option 2A).
    if let Some(p) = v.promise.as_deref() {
        let low = p.trim().to_lowercase();
        let parsed_pt_games: Option<Option<u8>> = if matches!(low.as_str(), "playing_time" | "playing time" | "more football" | "minutes") {
            Some(detect_playing_time_promise(said).flatten())
        } else if let Some(rest) = low.strip_prefix("playing_time:").or_else(|| low.strip_prefix("playing time:")) {
            Some(parse_small_count(rest.trim()))
        } else {
            None
        };
        if is_player_directive(&low) {
            let human = super::memory::humanize_snake_tokens(p.trim().trim_end_matches('.'));
            let human_low = human.to_lowercase();
            let log_label = format!("Tactical instruction: {}", capitalise(&human));
            let already = career.talk.conversations[i].log.iter().any(|l| l.text == log_label);
            if !already {
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Info, text: log_label });
                notes.push(format!("Tactical instruction noted: {human_low}."));
                let emo = if o.mood < 0 || happiness < 0 {
                    -2
                } else if o.mood > 0 || happiness > 0 {
                    1
                } else {
                    0
                };
                let src = format!("directive:{}:{low}", conv.id);
                super::memory::remember_with_source(
                    career,
                    who,
                    super::memory::Kind::Talk,
                    &[Who::User],
                    &format!("told me to {human_low}"),
                    emo,
                    3,
                    Some(src),
                );
            }
        } else if let Some(games) = parsed_pt_games {
            if matches!(conv.kind, Kind::Player { .. }) && !conv.promised {
                o.promise = true;
                o.promise_games = games;
            }
        } else if low.starts_with("target:") {
            if let Kind::Player { player } | Kind::Agent { player } = conv.kind {
                let parts: Vec<&str> = low.split(':').collect();
                if parts.len() >= 5 {
                    let metric = match parts[1] {
                        "assists" => comms::TargetMetric::Assists,
                        "clean_sheets" | "cleansheets" => comms::TargetMetric::CleanSheets,
                        _ => comms::TargetMetric::Goals,
                    };
                    let target = parts[2].parse::<u16>().unwrap_or(3).clamp(1, 30);
                    let games = parts[3].parse::<u16>().unwrap_or(10).clamp(1, 38);
                    let reward = if parts[4].contains("start") {
                        comms::TargetReward::StartingSpot
                    } else {
                        comms::TargetReward::NewContract
                    };
                    let st = career.players.get(&player);
                    let apps_then = st.map(|s| s.apps).unwrap_or(0);
                    let metric_then = match metric {
                        comms::TargetMetric::Goals => st.map(|s| s.goals).unwrap_or(0),
                        comms::TargetMetric::Assists => st.map(|s| s.assists).unwrap_or(0),
                        comms::TargetMetric::CleanSheets => career
                            .season
                            .stats
                            .values()
                            .filter_map(|m| m.get(&player))
                            .map(|l| l.clean_sheets)
                            .sum::<u16>(),
                    };
                    let mword = match metric {
                        comms::TargetMetric::Goals => "goals",
                        comms::TargetMetric::Assists => "assists",
                        comms::TargetMetric::CleanSheets => "clean sheets",
                    };
                    let rword = match reward {
                        comms::TargetReward::NewContract => "new contract",
                        comms::TargetReward::StartingSpot => "starting spot",
                    };
                    let label = format!("Hit {target} {mword} in {games} games for a {rword}");
                    let due = career.date.add_days(i64::from(games) * 14 + 30);
                    comms::commit_with_spec(
                        world,
                        career,
                        Who::Player(player),
                        comms::CommitKind::Promise,
                        label.clone(),
                        Some(due),
                        Some(conv.id),
                        Some(comms::PromiseSpec::PerformanceTarget {
                            player,
                            metric,
                            target,
                            games,
                            apps_then,
                            metric_then,
                            reward,
                        }),
                    );
                    notes.push(format!("Conditional promise logged: {label}."));
                    career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Promise, text: label.clone() });
                    if !career.pds.off {
                        let list = career.pds.players.entry(player).or_default();
                        if !list.iter().any(|s| s.kind == crate::pds::Kind::PointToProve) {
                            list.push(crate::career::pds::State {
                                kind: crate::pds::Kind::PointToProve,
                                stacks: 1,
                                power: 1.0,
                                from: career.date,
                                until: Some(career.date.add_days(35)),
                                matches: Some(games.min(255) as u8),
                                cause: format!("chasing {label}"),
                                known: true,
                                with: None,
                                by: None,
                            });
                        }
                    }
                }
            }
        } else {
            let resolve_squad_player = |raw_name: &str| -> Option<Id> {
                let needle = raw_name.trim().trim_start_matches('@').to_lowercase();
                if let Some(m) = conv.mentions.iter().rev().find(|m| {
                    m.kind == mentions::MentionKind::Player
                        && (needle.is_empty() || m.label.to_lowercase().contains(&needle))
                }) {
                    return Some(m.id);
                }
                if !needle.is_empty() {
                    if let Some(pl) = world
                        .squad(career.club_id)
                        .find(|pl| pl.person.full_name().to_lowercase().contains(&needle) || pl.person.last_name.to_lowercase() == needle)
                    {
                        return Some(pl.id);
                    }
                }
                match conv.kind {
                    Kind::Player { player } | Kind::Agent { player } | Kind::Guardian { player } => Some(player),
                    _ => None,
                }
            };
            let parse_pos = |raw: &str| -> Option<crate::model::Position> {
                use crate::model::Position::*;
                match raw.trim().to_lowercase().as_str() {
                    "gk" | "goalkeeper" | "keeper" => Some(GK),
                    "cb" | "centre-back" | "center-back" | "centre back" | "defender" => Some(CB),
                    "lb" | "left-back" | "left back" => Some(LB),
                    "rb" | "right-back" | "right back" => Some(RB),
                    "dm" | "defensive midfielder" | "holding midfielder" => Some(DM),
                    "cm" | "midfielder" | "central midfielder" => Some(CM),
                    "am" | "attacking midfielder" | "number 10" => Some(AM),
                    "lw" | "left winger" | "winger" => Some(LW),
                    "rw" | "right winger" => Some(RW),
                    "st" | "striker" | "forward" | "centre-forward" => Some(ST),
                    _ => None,
                }
            };
            let parsed_commit: Option<(String, Option<Date>, Option<comms::PromiseSpec>)> =
                if let Some(rest) = low.strip_prefix("drop:").or_else(|| low.strip_prefix("bench:")) {
                    resolve_squad_player(rest).map(|tid| {
                        let tname = world.player(tid).map(|x| x.person.full_name()).unwrap_or_else(|| capitalise(rest));
                        let apps_then = career.players.get(&tid).map(|s| s.apps).unwrap_or(0);
                        let games_then = u32::from(league_games(career));
                        (
                            format!("Drop {tname} for the next 3 league matches"),
                            Some(career.date.add_days(35)),
                            Some(comms::PromiseSpec::DropPlayer { target: tid, games_then, apps_then, games: 3 }),
                        )
                    })
                } else if let Some(rest) = low.strip_prefix("sell:") {
                    resolve_squad_player(rest).map(|tid| {
                        let tname = world.player(tid).map(|x| x.person.full_name()).unwrap_or_else(|| capitalise(rest));
                        (
                            format!("Sell {tname}"),
                            Some(career.date.add_days(90)),
                            Some(comms::PromiseSpec::SellPlayer { target: tid }),
                        )
                    })
                } else if let Some(rest) = low.strip_prefix("sign:") {
                    parse_pos(rest).map(|pos| {
                        (
                            format!("Sign a new {pos:?}"),
                            Some(career.date.add_days(90)),
                            Some(comms::PromiseSpec::SignPosition { position: pos }),
                        )
                    })
                } else if matches!(low.as_str(), "make_bid" | "make a bid" | "bid" | "submit_bid" | "transfer_bid") {
                    if let Kind::Agent { player } | Kind::Player { player } = conv.kind {
                        let pname = world.player(player).map(|x| x.person.full_name()).unwrap_or_else(|| "the player".into());
                        Some((
                            format!("Submit a transfer bid for {pname} within 14 days"),
                            Some(career.date.add_days(14)),
                            Some(comms::PromiseSpec::MakeBid { player }),
                        ))
                    } else {
                        Some(("Submit a transfer bid within 14 days".to_string(), Some(career.date.add_days(14)), None))
                    }
                } else if matches!(
                    low.as_str(),
                    "new_contract" | "new contract" | "pay rise" | "pay_rise" | "payraise" | "raise" | "improved_contract" | "improved contract" | "improved_terms"
                ) {
                    if matches!(conv.kind, Kind::Staff { .. } | Kind::Owner { .. }) {
                        // Never bind a staff/owner pay-rise promise to an unrelated @mentioned player,
                        // and keep the "An improved contract" prefix aligned with `actions::available`.
                        Some(("An improved contract and pay rise".to_string(), Some(career.date.add_days(30)), None))
                    } else if let Some(tid) = resolve_squad_player("") {
                        Some((
                            "A new contract offer within 30 days".to_string(),
                            Some(career.date.add_days(30)),
                            Some(comms::PromiseSpec::NewContract { player: tid }),
                        ))
                    } else {
                        Some(("An improved contract and pay rise".to_string(), Some(career.date.add_days(30)), None))
                    }
                } else if matches!(low.as_str(), "no_sale" | "not to sell" | "keep") {
                    resolve_squad_player("").map(|tid| {
                        (
                            "Not to sell him before the window shuts".to_string(),
                            Some(career.date.add_days(60)),
                            Some(comms::PromiseSpec::NoSale { player: tid }),
                        )
                    })
                } else {
                    let human = capitalise(&super::memory::humanize_snake_tokens(p.trim().trim_end_matches('.')));
                    if crate::career::tactics_lab::is_role_promise(&human) {
                        Some((human, Some(career.date.add_days(60)), None))
                    } else {
                        // Option 2A: skip untrackable free-text catch-all promises.
                        None
                    }
                };
            if let Some((text, due, spec)) = parsed_commit {
                let already = career.talk.comms.commitments.iter().any(|c| {
                    c.who == who
                        && c.status == comms::CommitStatus::Open
                        && (c.text == text || (text.starts_with("An improved contract") && c.text.starts_with("An improved contract")))
                });
                if !already {
                    comms::commit_with_spec(world, career, who, comms::CommitKind::Promise, text.clone(), due, Some(conv.id), spec);
                    career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Promise, text: text.clone() });
                    notes.push(format!("You promised: {}.", text.to_lowercase()));
                }
            }
        }
    }
    // Deterministic playing-time promise safety net when the manager clearly promises starts
    // (e.g. "Start you in the next 3 matches") and the local model omits `promise`.
    if matches!(conv.kind, Kind::Player { .. })
        && !conv.promised
        && !o.promise
        && v.promise.is_none()
        && o.mood >= 0
        && o.trust >= -1
        && happiness >= 0
    {
        if let Some(games) = detect_playing_time_promise(said) {
            o.promise = true;
            o.promise_games = games;
        }
    }
    // Deterministic staff pay-rise promise safety net when the manager explicitly commits
    // to a pay rise / improved contract face-to-face and the local model omits `promise`.
    if let Kind::Staff { staff } = conv.kind {
        let own_staff = world.staff.iter().any(|s| s.id == staff && s.club_id == Some(career.club_id));
        if own_staff && v.promise.is_none() && o.trust >= -1 && o.respect >= -1 && detect_staff_raise_promise(said) {
            log_staff_raise_promise(world, career, i, who, conv.id, notes);
        }
    }
    // NPC agreed to come meet the manager at their office / training ground during a phone call.
    if let Some(dest_key) = v.summon.as_deref() {
        if career.talk.conversations[i].method == Method::Phone
            && matches!(who, Who::Staff(_) | Who::Player(_) | Who::Agent(_) | Who::Journalist(_))
        {
            let dest = match dest_key {
                "office" => crate::career::agenda::Place::Office,
                "training_ground" => crate::career::agenda::Place::TrainingGround,
                "boardroom" => crate::career::agenda::Place::Boardroom,
                "academy" => crate::career::agenda::Place::Academy,
                "town" => crate::career::agenda::Place::Town,
                _ => super::whereabouts::manager_place(career),
            };
            notes.push(summon_in_conv(world, career, i, who, dest));
        }
    }
    // Things staff are asked to do (own club staff only).
    if let (Some(act), Kind::Staff { staff }) = (v.action.as_deref(), conv.kind) {
        if world.staff.iter().any(|x| x.id == staff && x.club_id == Some(career.club_id)) {
            let player = conv.mentions.iter().rev().find(|m| m.kind == mentions::MentionKind::Player);
            let club = conv.mentions.iter().rev().find(|m| m.kind == mentions::MentionKind::Club);
            let scout = world.staff.iter().find(|x| x.id == staff).is_some_and(|s| s.role == crate::model::StaffRole::Scout) && career.seat.trades();
            match act {
                "scout" if scout => {
                    if let Some(m) = player.filter(|m| world.player(m.id).is_some_and(|p| p.club_id != Some(career.club_id))) {
                        o.scout_player = Some(m.id);
                        o.subject = m.label.clone();
                    } else if let Some(m) = club.filter(|m| m.id != career.club_id) {
                        o.scout_club = Some(m.id);
                        o.subject = m.label.clone();
                    }
                }
                "second_look" => {
                    if let Some(m) = player.filter(|m| career.scouting.opinions.iter().any(|x| x.player == m.id && x.scout == Some(staff))) {
                        o.second_look = Some(m.id);
                        o.subject = m.label.clone();
                    }
                }
                "shortlist" if career.seat.trades() => {
                    if let Some(m) = player.filter(|m| world.player(m.id).is_some_and(|p| p.club_id != Some(career.club_id))) {
                        if !career.market.shortlist.contains(&m.id) {
                            career.market.shortlist.push(m.id);
                            let msg = format!("Added {} to the transfer shortlist.", m.label);
                            notes.push(msg.clone());
                            career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: msg });
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // Extra training agreed during a player chat or team meeting.
    if let Some(focus) = v.extra_training.as_deref() {
        let attrs: &[&str] = match focus {
            "finishing" => &["finishing", "composure", "long_shots"],
            "passing" => &["passing", "first_touch", "vision"],
            "defending" => &["tackling", "marking", "positioning"],
            "fitness" => &["stamina", "pace", "acceleration"],
            "set_pieces" => &["free_kicks", "corners", "penalties"],
            _ => &["first_touch", "passing", "stamina"],
        };
        let apply_one = |career: &mut Career, pid: Id, sharp: f32, load: f32, prog: f32| {
            let pt = career.training.players.entry(pid).or_default();
            let n = crate::model::Attributes::NAMES.len();
            if pt.progress.len() < n {
                pt.progress.resize(n, 0.0);
            }
            if pt.work.len() < n {
                pt.work.resize(n, 0.0);
            }
            pt.sharpness = (pt.sharpness + sharp).min(1.0);
            pt.acute += load;
            pt.jaded = (pt.jaded + load * 0.18).min(1.0);
            for a in attrs {
                if let Some(idx) = crate::model::Attributes::NAMES.iter().position(|x| x == a) {
                    pt.progress[idx] += prog;
                    pt.work[idx] += prog;
                }
            }
        };
        match conv.kind {
            Kind::Player { player }
                if world.player(player).is_some_and(|p| p.club_id == Some(career.club_id))
                    && career.players.get(&player).is_none_or(|s| s.injury_days == 0) =>
            {
                apply_one(career, player, 0.055, 0.12, 0.08);
                let msg = format!("{} stayed back for extra {} training today.", conv.with_name, focus.replace('_', " "));
                notes.push(msg.clone());
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: msg });
                let mem = format!("stayed back for extra {focus} training");
                super::memory::remember(career, who, super::memory::Kind::Talk, &[Who::User], &mem, 1, 5);
            }
            Kind::Team => {
                let club = career.club_id;
                let squad_ids: Vec<Id> = world
                    .players
                    .iter()
                    .filter(|p| p.club_id == Some(club) && career.players.get(&p.id).is_none_or(|s| s.injury_days == 0))
                    .map(|p| p.id)
                    .collect();
                for pid in squad_ids {
                    apply_one(career, pid, 0.035, 0.09, 0.05);
                }
                let msg = format!("The squad stayed back for an extra {} session today.", focus.replace('_', " "));
                notes.push(msg.clone());
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: msg });
            }
            _ => {}
        }
    }
    // KickFeed post a player agreed to publish during the conversation (with optional Image Studio photo!).
    if let (Some(draft), Kind::Player { player }) = (&v.kickfeed_post, conv.kind) {
        use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
        let mut d = Draft::new(Author::Player(player), PostKind::Social, Tone::Happy, draft.caption.clone(), 3).topic("manager request");
        if let Some(scene) = &draft.photo_scene {
            d = d.photo(Author::Player(player), "portrait", scene.clone());
        }
        kickfeed::publish(world, career, d);
        let msg = if draft.photo_scene.is_some() {
            format!("{} posted a new photo on KickFeed: \"{}\"", conv.with_name, draft.caption)
        } else {
            format!("{} posted on KickFeed: \"{}\"", conv.with_name, draft.caption)
        };
        notes.push(msg.clone());
        career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: msg });
        super::memory::remember(career, who, super::memory::Kind::Talk, &[Who::User], "shared a post on KickFeed at the manager's request", 1, 5);
    }
    // Days off / leave granted in chat (registers real leave in comms.leave, C1.4 / Audit #7).
    let leave_player = match (conv.kind, conv.with) {
        (Kind::Player { player }, _) => Some(player),
        (Kind::Team, Who::Player(player)) => Some(player),
        _ => None,
    };
    if let (Some(days), Some(player)) = (v.grant_leave, leave_player) {
        if world.player(player).is_some_and(|p| p.club_id == Some(career.club_id)) && !comms::on_leave(career, player) {
            let days = days.clamp(1, 14);
            let until = career.date.add_days(i64::from(days));
            career.talk.comms.leave.insert(player, until);
            if let Some(tp) = career.training.players.get_mut(&player) {
                tp.jaded = (tp.jaded - 0.18).max(0.0);
            }
            let msg = format!("Time off until {} ({days} days away from training and matches)", super::day_text(until));
            let mem_sentiment = sentiment_from_reaction(o.mood + o.trust + o.respect, ai_tone);
            comms::commit_with_options(
                world,
                career,
                who,
                comms::CommitKind::Action,
                msg.clone(),
                Some(until),
                Some(conv.id),
                None,
                Some(super::memory::Kind::Leave),
                Some(mem_sentiment),
                true,
            );
            notes.push(format!("✓ {msg}."));
            career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: msg });
            if let Some(arc_note) = super::life::resolve_arc(world, career, player, super::life::ArcIntervention::TalkSupport) {
                notes.push(format!("✓ {arc_note}"));
                career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Action, text: arc_note });
            }
        }
    }
    // A secret they chose to tell.
    if let Some(fid) = v.share {
        let (_, shareable) = prompt::build_with(world, career, conv, said, "", true);
        if shareable.contains(&fid) {
            o.reveal = Some(fid);
        }
    }
    match v.close.as_deref() {
        Some("goodbye") => {
            o.end = true;
            o.key = "bye";
        }
        Some("walk_out") => *npc_ends = true,
        _ => {}
    }
    let c = &mut career.talk.conversations[i];
    if let Some(idx) = speaker {
        if let Some(mem) = c.room.as_mut().and_then(|r| r.members.get_mut(idx)) {
            for (k, x) in track {
                note_moved(&mut mem.ai_moved, k, x);
            }
        }
    } else {
        for (k, x) in track {
            note_moved(&mut c.ai_moved, k, x);
        }
    }
    patience
}

/// Whether a verdict from the model can be read for this chat (a broken
/// one changes nothing).
pub fn verdict_readable(_world: &World, career: &Career, conv_id: u32, changes: &serde_json::Value) -> bool {
    career.talk.conversations.iter().find(|c| c.id == conv_id).is_none_or(|c| {
        if c.presser.is_some() {
            super::press::read_verdict(changes).is_some()
        } else {
            super::verdict::read(changes, c.kind).is_some()
        }
    })
}

/// Ends a conversation and remembers it as a one-line fact. Face to face,
/// the second half of its time goes in the diary.
pub fn finish(world: &World, career: &mut Career, conv_id: u32) -> Result<ConversationView, String> {
    // The player ends it: anyone still waiting to have their say feels
    // unheard (see [`super::early`]).
    super::early::cut_off(world, career, conv_id);
    close(world, career, conv_id, false)
}

/// Ends a conversation. `cut_short`: the player walked away (or the day
/// ended), so the rest of its time is not taken.
fn close(world: &World, career: &mut Career, conv_id: u32, cut_short: bool) -> Result<ConversationView, String> {
    let i = career.talk.conversations.iter().position(|c| c.id == conv_id).ok_or("no such conversation")?;
    if !career.talk.conversations[i].open {
        let c = career.talk.conversations[i].clone();
        return Ok(view(world, career, &c));
    }
    career.talk.conversations[i].open = false;
    let c = career.talk.conversations[i].clone();
    if c.timed && !cut_short && agenda::active(career) {
        agenda::spend_talk(career, if c.room.is_some() || c.kind == Kind::Team { agenda::MEETING_HALF() } else { agenda::CHAT_HALF() });
    }
    if let Some(room) = &c.room {
        if room.entry > 0 {
            let text = if c.walked_out {
                "You walked out before the end. The people there were not pleased.".to_string()
            } else {
                room.raised.clone().unwrap_or_else(|| "Talked things through.".into())
            };
            agenda::meeting_over(career, room.entry, text);
        }
    }
    let user_name = super::user_title(world, career);
    let topic_kind = c.room.as_ref().map(|r| r.base).unwrap_or(c.kind);
    let topic = match topic_kind {
        Kind::Player { .. } => "his situation",
        Kind::Agent { player } => {
            if world.player(player).map(|p| p.club_id == Some(career.club_id)).unwrap_or(false) {
                "a new contract"
            } else {
                "a move"
            }
        }
        Kind::Press { .. } => "the press conference",
        Kind::Staff { .. } => match c.subject {
            Subject::Tactics => "tactics",
            Subject::Scouting => "scouting",
            Subject::Training => "training",
            _ => "the team",
        },
        Kind::Owner { .. } => "how the club is doing",
        Kind::Team => "the team in a meeting",
        Kind::Guardian { .. } => "their son's future and development",
        Kind::ClubRep { .. } => "a transfer",
    };
    let mut result: Vec<String> = Vec::new();
    match c.mood_moved.cmp(&0) {
        std::cmp::Ordering::Greater => result.push("it went well".into()),
        std::cmp::Ordering::Less => result.push("it left a sour taste".into()),
        _ => {}
    }
    if c.concession > 0 {
        result.push(format!("the agent came down {}%", c.concession));
    }
    if c.promised {
        result.push("more football was promised".into());
    }
    if !c.revealed.is_empty() {
        result.push("a secret came out".into());
    }
    let result = if result.is_empty() { "nothing changed".to_string() } else { result.join(", ") };
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let when = format!("{} {}", c.date.day, MONTHS[usize::from(c.date.month.clamp(1, 12)) - 1]);
    let summary = if let Some(p) = &c.presser {
        let mut bits: Vec<String> = Vec::new();
        if c.walked_out || p.asked < p.planned {
            bits.push("walked out early".into());
        } else {
            bits.push(format!("the room ended {}", p.mood().to_lowercase()));
        }
        if p.caught_out > 0 {
            bits.push(if p.caught_out == 1 { "caught contradicting yourself once".into() } else { format!("caught contradicting yourself {} times", p.caught_out) });
        }
        if c.mood_moved > 0 {
            bits.push("lifted the dressing room".into());
        } else if c.mood_moved < 0 {
            bits.push("upset the dressing room".into());
        }
        for &(pid, delta) in p.player_moved.iter().take(2) {
            if let Some(pl) = world.player(pid) {
                if delta > 0 {
                    bits.push(format!("boosted {}'s morale", pl.person.last_name));
                } else if delta < 0 {
                    bits.push(format!("upset {}", pl.person.last_name));
                }
            }
        }
        if p.board_moved >= 0.5 {
            bits.push("pleased the board".into());
        } else if p.board_moved <= -0.5 {
            bits.push("concerned the board".into());
        }
        let occ = p.occasion.trim();
        let occ_label = if occ.to_lowercase().contains("press conference") {
            occ.to_lowercase()
        } else {
            format!("{} press conference", occ.to_lowercase())
        };
        format!(
            "On {when} {user_name} held a {occ_label} with {} reporter{}; {}.",
            p.reporters.len(),
            if p.reporters.len() == 1 { "" } else { "s" },
            bits.join(", ")
        )
    } else if let Some(r) = &c.room {
        format!("On {when} {user_name} held a {} with {}; {result}.", r.title.to_lowercase(), names_list(&r.members))
    } else {
        format!("On {when} {user_name} and {} talked about {topic}; {result}.", c.with_name)
    };
    let mut d = Draft::new(Topic::Conversation, Scope::Private, 2, summary.clone())
        .about(c.with)
        .about(Who::User)
        .holder(c.with, "the conversation", Some(20))
        .holder(Who::User, "the conversation", None);
    if let Some(club) = super::club_of(world, career, c.with) {
        d = d.club(club);
    }
    career.talk.add(career.date, d);

    // A press conference makes the boldest answer public.
    if let Kind::Press { .. } = c.kind {
        let pick = c.quotes.iter().find(|(a, _)| matches!(a, Approach::BlamePlayers | Approach::Confident | Approach::BackPlayers)).or(c.quotes.first());
        if let Some((_, q)) = pick {
            let q: String = q.chars().take(160).collect();
            let text = format!("{}: \"{q}\"", capitalise(&user_name));
            career.talk.add(
                career.date,
                Draft::new(Topic::Media, Scope::Public, 3, text).about(Who::User).club(career.club_id).holder(c.with, "the press conference", None),
            );
        }
    }
    if c.presser.is_some() {
        super::press::closing(world, career, conv_id);
    }
    remember_talk(world, career, &c, topic);
    let ripple_logs = super::quick::apply_ripples_and_leaks(world, career, &c);
    for (kind, text) in ripple_logs {
        career.talk.conversations[i].log.push(LogEntry { kind, text });
    }
    career.talk.conversations[i].summary = Some(summary);
    let c = career.talk.conversations[i].clone();
    Ok(view(world, career, &c))
}

/// Everyone in a talk remembers how it went.
fn remember_talk(world: &World, career: &mut Career, c: &Conversation, topic: &str) {
    use super::memory::{self, Kind as M};
    if matches!(c.kind, Kind::Press { .. }) {
        return;
    }
    let (kind, e, i, how) = if c.walked_out {
        (M::Criticism, -3, 6, "walked out on us")
    } else if c.promised {
        (M::Promise, 2, 7, "promised more football")
    } else {
        match c.mood_moved {
            m if m >= 4 => (M::Praise, 3, 5, "a good talk"),
            m if m > 0 => (M::Talk, 1, 3, "a decent talk"),
            m if m <= -4 => (M::Criticism, -3, 6, "a hard talk"),
            m if m < 0 => (M::Talk, -1, 3, "a sour talk"),
            _ => (M::Talk, 0, 2, "a talk"),
        }
    };
    let text = if c.request.is_some() { format!("{how} about {topic}, after I asked") } else { format!("{how} about {topic}") };
    let people: Vec<Who> = match &c.room {
        Some(r) => r.members.iter().map(|m| m.who).collect(),
        None => vec![c.with],
    };
    let src = format!("conv:{}", c.id);
    for who in people {
        memory::note_with_source(world, career, who, kind, &[Who::User], &text, e, i, Some(src.clone()));
    }
}

pub fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ------------------------------------------------------------ templates

fn pick(key: &str, rng: &mut Rng) -> &'static str {
    let lines: &[&str] = match key {
        "player_open" => &["You wanted to see me, boss?", "Boss. What's this about?", "{greeting}, gaffer. Everything all right?"],
        "player_open_happy" => &["Boss! Good to see you. What's up?", "{greeting}, gaffer. Loving it at the moment."],
        "player_open_matchday" => &["Big game today, boss. Ready when you are.", "{greeting}, gaffer — buzzing for kick-off today. What's up?", "Boss. Everything set for today's match?"],
        "player_open_unhappy" => &["You wanted to see me.", "Gaffer. I was hoping we'd have a word, actually."],
        "agent_open" => &[
            "{name} speaking. I assume this is about {player}?",
            "Good to hear from you. Let's talk about {player}.",
            "{name} here. My client {player} is keen to hear what you have in mind.",
        ],
        "player_open_request" => &["Thanks for seeing me, boss. There's something I need to get off my chest.", "Gaffer. Thanks for making the time."],
        "staff_open" => &["Boss. What do you need?", "{greeting}. What can I do for you?", "You wanted a word?"],
        "staff_open_matchday" => &["Big match today, boss. What do you need?", "{greeting}, boss. Everything's set for kick-off — what can I do for you?", "Ready for today's game, boss. You wanted a word?"],
        "staff_open_request" => &["Thanks for coming over. I wanted to go through a few things.", "Good, you're here. Let's talk."],
        "owner_open" => &["Come in. What's on your mind?", "You asked to see me. Go on."],
        "owner_open_request" => &["Sit down. We need to talk about where this is heading.", "Thanks for coming. Let's be frank with each other."],
        "team_open" => &["The players gather round and wait for you to speak.", "The room settles. Everyone is listening."],
        "report" => &["{fact}", "From what I've seen: {fact}", "Here's how I see it: {fact}"],
        "report_who" => &["Who do you want me to look at? Mention them with @.", "Which player do you mean?"],
        "not_scout" => &["That's one for the scouts, boss. I can pass it on.", "I'm not the one to send. Ask one of the scouts."],
        "scout_no_seat" => &["I'd need the manager or the director to sign off on that.", "That has to come from whoever runs recruitment."],
        "scout_player" => &["Leave {subject} with me. I'll get eyes on him and report back.", "I'll go and watch {subject}. You'll have a report soon."],
        "scout_club" => &["I'll spend some time at {subject} and see who stands out.", "Right, {subject} it is. I'll file reports as I go."],
        "scout_who" => &["Who am I looking at? Give me a name or a club with @.", "Point me at someone and I'll go."],
        "challenge_firm" => &["I stand by it: {subject}. I've seen enough of him.", "I know what I saw. {subject}, and I'd put my name to it again."],
        "challenge_rethink" => {
            &["Fair enough, maybe I was hasty on {subject}. I'll take another look.", "You might be right about {subject}. Let me go back and watch him again."]
        }
        "challenge_unseen" => {
            &["I haven't seen {subject} myself, boss. That rating isn't mine.", "That's not my report on {subject}. Ask whoever filed it, or send me."]
        }
        "tactics" => &["I think the {subject} suits us. We could tighten up out of possession.", "Fair points. I'll work it into the sessions this week."],
        "tactics_sharp" => {
            &["Agreed. If we press higher we'll win the ball where it hurts. I'll drill it.", "Good. I've a couple of ideas for set pieces too."]
        }
        "staff_praise" => &["Thanks, boss. The whole staff are putting the work in.", "Appreciated. It's a good group to work with."],
        "staff_criticise" => &["Understood. I'll look at what we're doing.", "That's a bit harsh, but I hear you."],
        "owner_confident" => &["Good. Keep it that way.", "That's what I want to hear."],
        "owner_doubt" => &["Confidence is one thing. Results are another.", "I'll believe it when I see it in the table."],
        "owner_support" => &["You have my backing. Don't make me regret it.", "I'm behind you. Keep going."],
        "owner_no_support" => &["Backing has to be earned. Right now I'm watching closely.", "I can't promise that while results are like this."],
        "owner_budget_maybe" => &["I'll take it to the next board meeting. No promises.", "Let me look at the numbers. Maybe there's something."],
        "owner_budget_no" => &["There's no more money. Work with what you have.", "Not a chance, not with how things are going."],
        "team_motivate" => &["The players nod. A few clap. There's a buzz in the room.", "\"Come on!\" shouts someone at the back. They look up for it."],
        "team_demand" => &["Heads go down, but they're listening. They know it's fair.", "A few players exchange looks. Nobody argues."],
        "team_demand_after_win" => &["There's some muttering. We did just win.", "The room goes quiet. A few look puzzled after a win."],
        "team_praise" => &["Smiles around the room. They feel good about themselves.", "The players enjoy that. The mood is bright."],
        "team_praise_flat" => &["They take it politely, but they know the results haven't been there.", "Polite nods. The results speak louder."],
        "team_tactics" => &["The players follow the board closely and ask a few questions.", "They're taking it in. The plan is clearer now."],
        "they_end" => {
            &["Look, I need to get on. Let's pick this up another time.", "I think we've covered enough for today.", "I've got to go. We'll talk again."]
        }
        "minutes_already" => &["I'm playing most weeks already, boss, but thanks.", "I'm in the team. I just want to keep it that way."],
        "minutes_promised" => &[
            "That's all I wanted to hear. I won't let you down.",
            "Right. I'll hold you to that, boss.",
            "Thanks, gaffer. I'll be ready when the chance comes.",
        ],
        "minutes_again" => &["You said that already, boss. I'm still waiting.", "I've heard that before."],
        "praise_good" => &["Cheers, boss. I'm feeling sharp.", "Thanks. The work in training is paying off."],
        "praise_poor" => &["Thanks, but I know I can do better than I have.", "That's kind. I haven't been at my best, though."],
        "criticise_pro" => &["Fair enough. I'll put it right.", "You're right. I'll work harder, no excuses."],
        "criticise_hot" => &["Are you joking? Look at the others before you look at me.", "That's out of order, boss. I give everything."],
        "criticise" => &["Okay. I hear you.", "I don't fully agree, but I'll take it on board."],
        "future_reveal" => &["Truth is: {fact}", "I'll be straight with you, since you asked: {fact}"],
        "future_evasive" => &["I'm just focused on the next game, boss.", "I'd rather not get into that right now."],
        "future_happy" => &["I'm happy here. I want to keep improving with this club.", "My future's here, boss. No worries there."],
        "future_unhappy" => &["I'm not happy, if I'm honest. Something has to change.", "Things need to get better for me, that's all I'll say."],
        "reassure_low" => &["Okay. That does help a bit, thanks.", "Good to know you still rate me."],
        "reassure" => &["Thanks, boss. Appreciated.", "Good to hear."],
        "project_yes" => &[
            "That's a strong pitch. He'd be a big part of it, I can see that. Leave it with me and we can be a little flexible.",
            "I like what I'm hearing. We can move a bit on the numbers.",
        ],
        "project_no" => &["Nice words, but he'd be on the bench. The numbers stay where they are.", "Every club has a plan. Show me the role and the money."],
        "hardball_greedy" => &["Then we have nothing to talk about. My client has options.", "That's not how this works. Come back with a serious offer."],
        "hardball" => &["Alright, alright. Let me see what I can do.", "You drive a hard bargain. Maybe a little room on our side."],
        "interest_reveal" => &["Between us: {fact}", "I shouldn't say, but you've been straight with me. {fact}"],
        "interest_bluff" => &["Let's just say {subject} have been on the phone.", "You're not the only ones. {subject} are very keen."],
        "interest_none" => &["Nobody else has made a move yet, if I'm honest.", "There's been nothing concrete from anyone else."],
        "flatter" => &["Kind of you. I like doing business with people I trust.", "Appreciated. Let's keep it that way."],
        "press_calm" => &["Fair enough.", "Understood.", "Right."],
        "press_confident" => &["Bold words.", "The fans will like hearing that.", "That's a big statement."],
        "press_back" => &["The players will appreciate that.", "Strong support for the squad, then."],
        "press_blame" => &["That's a strong criticism of your own players.", "Harsh words for the dressing room."],
        "press_deflect" => &["You're not giving much away.", "I'll take that as a no comment, then."],
        "press_end" => &["Thanks for your time.", "That's all from me. Thanks."],
        "abuse_player" => &["Don't talk to me like that. I'm done here.", "You can't speak to me like that, boss. We're finished for today."],
        "abuse_player_hot" => &["Say that again and see what happens. I'm out of here.", "Who do you think you're talking to? Forget it."],
        "abuse_team" => &["The room goes silent. Nobody meets your eye.", "A couple of senior players shake their heads. That crossed a line."],
        "abuse_owner" => &["I won't be spoken to like that in my own club. This meeting is over.", "Watch your language. We'll talk when you've calmed down."],
        "abuse_press" => &["Did you just swear at me? That's going in the paper.", "Charming. I think we have our headline."],
        "abuse_staff" => &["There's no need for that. I'll talk to you when you've calmed down.", "I'm not having that. We're done for today."],
        "abuse_business" => &["I don't do business with people who talk like that. Goodbye.", "We're finished. My client will hear about this."],
        "abuse_guardian" => &["I'm not having my child at a club where people speak like that.", "That tells me everything I need to know. We're leaving."],
        "repeat" => &["You've said that already.", "We've been over that."],
        "bye" => &["Okay. Speak soon.", "Right, thanks.", "Cheers."],
        _ => &["Okay.", "I see.", "Right."],
    };
    lines[rng.range_u32(0, lines.len() as u32) as usize % lines.len()]
}

fn fill(line: &str, world: &World, career: &Career, conv: &Conversation, fact: &str, subject: &str) -> String {
    let player = match conv.kind {
        Kind::Agent { player } | Kind::Player { player } => world.player(player).map(|p| p.person.full_name()).unwrap_or_default(),
        _ => String::new(),
    };
    let greeting = match crate::career::agenda::Slot::at(super::whereabouts::current_minute(career)) {
        crate::career::agenda::Slot::Morning => "Morning",
        crate::career::agenda::Slot::Afternoon => "Afternoon",
        crate::career::agenda::Slot::Evening => "Evening",
    };
    line.replace("{greeting}", greeting)
        .replace("{name}", &conv.with_name)
        .replace("{player}", &player)
        .replace("{fact}", fact)
        .replace("{subject}", subject)
        .replace("{club}", &world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default())
}

fn template_reply(world: &World, career: &Career, conv: &Conversation, o: &Outcome) -> String {
    let mut rng = turn_rng(career, conv);
    let key = if matches!(conv.kind, Kind::Press { .. }) && conv.questions.is_empty() { "press_end" } else { o.key };
    let mut fact = o.subject.clone();
    if let Some(fid) = o.reveal {
        if let Some(f) = career.talk.fact(fid) {
            fact = f.text.clone();
        }
    }
    // A written line they have already said in this chat is passed over
    // for another (a few tries; the last one stands if all were used).
    let earlier: Vec<String> = conv.turns.iter().filter(|t| !t.user).map(|t| t.text.clone()).collect();
    let mut base = fill(pick(key, &mut rng), world, career, conv, &fact, &o.subject);
    for _ in 0..6 {
        if !super::fresh::is_repeat(&base, &earlier) {
            break;
        }
        base = fill(pick(key, &mut rng), world, career, conv, &fact, &o.subject);
    }
    if matches!(conv.kind, Kind::Press { .. }) && key == "press_end" {
        let react = fill(pick(o.key, &mut rng), world, career, conv, "", "");
        return format!("{react} {base}");
    }
    base
}

// ------------------------------------------------------------ in person

/// True for an open talk that needs both sides in the same place: face to
/// face, or a meeting. Phone calls carry on wherever the player goes.
pub fn in_person(c: &Conversation) -> bool {
    c.open && (c.timed || c.room.is_some()) && !matches!(c.kind, Kind::Press { .. }) && matches!(c.method, Method::FaceToFace | Method::TeamMeeting)
}

/// The talks the player would walk out of by going somewhere else.
pub fn open_in_person(career: &Career) -> Vec<(u32, String)> {
    career
        .talk
        .conversations
        .iter()
        .filter(|c| in_person(c))
        .map(|c| (c.id, c.room.as_ref().map(|r| r.title.clone()).unwrap_or_else(|| c.with_name.clone())))
        .collect()
}

/// The player walks away from a face-to-face talk or a meeting before it
/// ends: it ends now, without the rest of its time, and the people there
/// are put out.
pub fn walk_out(world: &World, career: &mut Career, conv_id: u32) -> Result<ConversationView, String> {
    let i = conv_index(career, conv_id)?;
    let c = career.talk.conversations[i].clone();
    let people: Vec<Who> = match &c.room {
        Some(r) => r.members.iter().filter(|m| !m.left).map(|m| m.who).collect(),
        None => vec![c.with],
    };
    for w in people {
        relations::adjust(career, w, Who::User, -3, -1, 0);
        if let Who::Player(p) = w {
            career.talk.shift_mood(p, -3);
        }
    }
    {
        let c = &mut career.talk.conversations[i];
        c.walked_out = true;
        c.log.push(LogEntry { kind: LogKind::Warning, text: "You walked away before the end. They were not pleased.".into() });
        c.turns.push(Turn {
            user: false,
            text: "You leave before the end.".into(),
            tone: None,
            by_ai: false,
            note: Some("Walking out like that put them out a little.".into()),
            speaker: None,
            speaker_who: None,
            pace: None,
            mood: None,
            deltas: Vec::new(),
            delta_reasons: Vec::new(),
            quote: None,
            show: None,
            suggested_offer: None,
            suggested_tactic: None,
        });
    }
    close(world, career, conv_id, true)
}

/// Walks out of every face-to-face talk and meeting (the player is going
/// somewhere else). Returns who was left behind.
pub fn leave_in_person(world: &World, career: &mut Career) -> Vec<String> {
    let open = open_in_person(career);
    for (id, _) in &open {
        let _ = walk_out(world, career, *id);
    }
    open.into_iter().map(|(_, n)| n).collect()
}

/// The day is over: face-to-face talks still open end where they are.
pub fn end_of_day(world: &World, career: &mut Career) {
    for (id, _) in open_in_person(career) {
        if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == id) {
            c.log.push(LogEntry { kind: LogKind::Info, text: "The day ended.".into() });
        }
        let _ = close(world, career, id, true);
    }
}

// ------------------------------------------------------------ meetings

fn names_list(members: &[Member]) -> String {
    let names: Vec<&str> = members.iter().map(|m| m.name.as_str()).collect();
    match names.len() {
        0 => "nobody".into(),
        1..=3 => names.join(", "),
        n => format!("{}, {} and {} others", names[0], names[1], n - 2),
    }
}

pub(crate) fn member(world: &World, career: &Career, who: Who, urgent: bool) -> Member {
    let p = comms::patience(world, career, who, Method::FaceToFace, urgent, 1.0);
    Member {
        who,
        name: name(world, career, who),
        role: role_text(world, career, who),
        patience: p,
        patience_max: p,
        left: false,
        strain: 0,
        state: None,
        ai_moved: BTreeMap::new(),
        mood_moved: 0,
        tension: 0,
        joined_at_turn: 0,
    }
}

fn staff_role(world: &World, who: Who) -> Option<StaffRole> {
    match who {
        Who::Staff(id) => world.staff.iter().find(|s| s.id == id).map(|s| s.role),
        _ => None,
    }
}

/// The conversation kind for one person in the room.
fn kind_for(base: Kind, who: Who) -> Kind {
    match (base, who) {
        (Kind::Team, _) => Kind::Team,
        (_, Who::Staff(staff)) => Kind::Staff { staff },
        (_, Who::Owner(owner)) => Kind::Owner { owner },
        (_, Who::Player(player)) => Kind::Player { player },
        _ => base,
    }
}

/// Opens a diary meeting as a conversation with everyone who came. Takes
/// half an hour now, and another half hour when the player ends it.
pub fn open_meeting(world: &World, career: &mut Career, e: &agenda::Entry) -> Result<u32, String> {
    if let Some(c) = career.talk.conversations.iter().find(|c| c.open && c.room.as_ref().is_some_and(|r| r.entry == e.id)) {
        return Ok(c.id);
    }
    if e.invitees.is_empty() {
        return Err("Nobody was invited, so there is nobody to talk to.".into());
    }
    let members: Vec<Member> = e.invitees.iter().map(|&w| member(world, career, w, e.urgent)).collect();
    let find = |test: &dyn Fn(Who) -> bool| members.iter().map(|m| m.who).find(|w| test(*w));
    let (base, lead) = match e.kind {
        agenda::Kind::TeamMeeting => {
            let cap = captain(world, career).map(Who::Player).filter(|w| e.invitees.contains(w));
            let lead = cap.or_else(|| find(&|w| matches!(w, Who::Player(_)))).unwrap_or(members[0].who);
            (Kind::Team, lead)
        }
        agenda::Kind::BoardMeeting => match find(&|w| matches!(w, Who::Owner(_))) {
            Some(Who::Owner(owner)) => (Kind::Owner { owner }, Who::Owner(owner)),
            _ => (kind_for(Kind::Owner { owner: 0 }, members[0].who), members[0].who),
        },
        agenda::Kind::ClubMeeting => {
            let lead = find(&|w| staff_role(world, w) == Some(StaffRole::AssistantManager))
                .or_else(|| find(&|w| staff_role(world, w) == Some(StaffRole::Manager)))
                .unwrap_or(members[0].who);
            (kind_for(Kind::Staff { staff: 0 }, lead), lead)
        }
        _ => return Err("A press conference is held from the diary, not opened as a meeting.".into()),
    };
    let lead_patience = members.iter().find(|m| m.who == lead).map(|m| m.patience).unwrap_or(6);
    let id = career.talk.next_conv;
    career.talk.next_conv += 1;
    let title = e.kind.title().to_string();
    let lead_name = name(world, career, lead);
    let method = if base == Kind::Team { Method::TeamMeeting } else { Method::FaceToFace };
    let patience = lead_patience * 2;
    let is_club_staff_meeting = matches!(e.kind, agenda::Kind::ClubMeeting);
    let mut conv = Conversation {
        id,
        kind: base,
        with: lead,
        with_name: lead_name.clone(),
        date: career.date,
        turns: vec![],
        open: true,
        used: vec![],
        mood_moved: 0,
        concession: 0,
        revealed: vec![],
        questions: vec![],
        quotes: vec![],
        summary: None,
        promised: false,
        method,
        subject: if base == Kind::Team { Subject::Performance } else { Subject::General },
        place: comms::place_now(career),
        urgent: e.urgent,
        patience,
        patience_max: patience,
        refused: None,
        ended_by_them: false,
        small_talk: false,
        mentions: vec![],
        log: vec![],
        request: None,
        negotiation: None,
        fit: 1.0,
        timed: true,
        room: Some(Room {
            entry: e.id,
            title,
            base,
            members,
            raised: None,
            raised_topics: Vec::new(),
            lead,
            pinned: None,
            addressed: None,
            last_speaker: Some(lead),
            how: None,
        }),
        walked_out: false,
        strain: 0,
        state: None,
        presser: None,
        ai_moved: BTreeMap::new(),
        board_snapshot: Some(super::screen::BoardSnapshot::capture(world, career)),
        deal_snapshot: None,
        tension: 0,
        working_session: is_club_staff_meeting,
        confidential: false,
        resolution: super::quick::Resolution::None,
        resolution_note: None,
        micro: false,
        micro_label: None,
        ai_summarised: false,
    };
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("conv-{id}-open")));
    let key = match base {
        Kind::Team => "team_open",
        Kind::Owner { .. } => "owner_open",
        _ => "staff_open",
    };
    let line = fill(pick(key, &mut rng), world, career, &conv, "", "");
    conv.turns.push(Turn {
        user: false,
        text: line,
        tone: None,
        by_ai: false,
        note: None,
        speaker: Some(lead_name),
        speaker_who: Some(lead),
        pace: None,
        mood: None,
        deltas: Vec::new(),
        delta_reasons: Vec::new(),
        quote: None,
        show: None,
        suggested_offer: None,
        suggested_tactic: None,
    });
    push_conv(career, conv);
    agenda::spend_talk(career, agenda::MEETING_HALF());
    Ok(id)
}

/// Starts a two-player mediation / mentoring meeting in the manager's office (C1.23).
pub fn start_mediation(world: &World, career: &mut Career, player_a: Id, player_b: Id, reason: Option<&str>) -> Result<u32, String> {
    if career.sacked {
        return Err("This career is over.".into());
    }
    if player_a == player_b {
        return Err("Pick two different players for a mediation meeting.".into());
    }
    let pa = world.player(player_a).ok_or("Unknown first player.")?;
    let pb = world.player(player_b).ok_or("Unknown second player.")?;
    if pa.club_id != Some(career.club_id) || pb.club_id != Some(career.club_id) {
        return Err("Both players must be at your club.".into());
    }
    let wa = Who::Player(player_a);
    let wb = Who::Player(player_b);
    let members = vec![member(world, career, wa, false), member(world, career, wb, false)];
    let id = career.talk.next_conv;
    career.talk.next_conv += 1;
    let lead = wa;
    let lead_name = pa.person.full_name();
    let other_name = pb.person.full_name();
    let patience = (members[0].patience.max(members[1].patience) * 2).clamp(8, 18);
    let topic = reason.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("clearing the air and working together");
    let mut conv = Conversation {
        id,
        kind: Kind::Player { player: player_a },
        with: lead,
        with_name: lead_name.clone(),
        date: career.date,
        turns: vec![],
        open: true,
        used: vec![],
        mood_moved: 0,
        concession: 0,
        revealed: vec![],
        questions: vec![],
        quotes: vec![],
        summary: None,
        promised: false,
        method: Method::FaceToFace,
        subject: Subject::General,
        place: comms::place_now(career),
        urgent: false,
        patience,
        patience_max: patience,
        refused: None,
        ended_by_them: false,
        small_talk: false,
        mentions: vec![],
        log: vec![LogEntry { kind: LogKind::Info, text: format!("Mediation with {lead_name} and {other_name}: {topic}") }],
        request: None,
        negotiation: None,
        fit: 1.15,
        timed: agenda::active(career),
        room: Some(Room {
            entry: 0,
            title: format!("Mediation: {} & {}", pa.person.last_name, pb.person.last_name),
            base: Kind::Player { player: player_a },
            members,
            raised: None,
            raised_topics: Vec::new(),
            lead,
            pinned: None,
            addressed: None,
            last_speaker: Some(lead),
            how: None,
        }),
        walked_out: false,
        strain: 0,
        state: None,
        presser: None,
        ai_moved: BTreeMap::new(),
        board_snapshot: Some(super::screen::BoardSnapshot::capture(world, career)),
        deal_snapshot: None,
        tension: 0,
        working_session: false,
        confidential: true,
        resolution: super::quick::Resolution::Open,
        resolution_note: Some("Mediation".into()),
        micro: false,
        micro_label: None,
        ai_summarised: false,
    };
    conv.turns.push(Turn {
        user: false,
        text: format!("{lead_name} and {other_name} take seats across from your desk ({topic})."),
        tone: Some("room".into()),
        by_ai: false,
        note: None,
        speaker: None,
        speaker_who: None,
        pace: None,
        mood: None,
        deltas: Vec::new(),
        delta_reasons: Vec::new(),
        quote: None,
        show: None,
        suggested_offer: None,
        suggested_tactic: None,
    });
    conv.turns.push(Turn {
        user: false,
        text: format!("You wanted to see both of us together, boss?"),
        tone: None,
        by_ai: false,
        note: None,
        speaker: Some(lead_name),
        speaker_who: Some(lead),
        pace: None,
        mood: None,
        deltas: Vec::new(),
        delta_reasons: Vec::new(),
        quote: None,
        show: None,
        suggested_offer: None,
        suggested_tactic: None,
    });
    if conv.timed {
        agenda::spend_talk(career, agenda::CHAT_HALF());
    }
    push_conv(career, conv);
    Ok(id)
}

/// The conversation as seen by the person answering in a meeting.
pub(crate) fn seated(conv: &Conversation, speaker: Option<usize>) -> Conversation {
    let mut c = conv.clone();
    if let (Some(room), Some(i)) = (&conv.room, speaker) {
        let m = &room.members[i];
        c.with = m.who;
        c.with_name = m.name.clone();
        c.kind = kind_for(room.base, m.who);
    }
    c
}

/// The meeting's kind of talk (its approaches), or the talk's own.
fn base_kind(conv: &Conversation) -> Kind {
    conv.room.as_ref().map(|r| r.base).unwrap_or(conv.kind)
}

/// Adds an agenda item's outcome to a meeting, supporting up to 3 agenda items
/// and rendering third-person narrator outcomes as stage directions (C1.7).
pub fn note_raised(career: &mut Career, conv_id: u32, topic: agenda::Topic, item: &str, outcome: &str) {
    let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == conv_id && c.open) else { return };
    c.turns.push(Turn {
        user: true,
        text: format!("On the agenda: {item}."),
        tone: None,
        by_ai: false,
        note: None,
        speaker: None,
        speaker_who: None,
        pace: None,
        mood: None,
        deltas: Vec::new(),
        delta_reasons: Vec::new(),
        quote: None,
        show: None,
        suggested_offer: None,
        suggested_tactic: None,
    });
    c.turns.push(Turn {
        user: false,
        text: outcome.to_string(),
        tone: Some("room".into()),
        by_ai: false,
        note: None,
        speaker: None,
        speaker_who: None,
        pace: None,
        mood: None,
        deltas: Vec::new(),
        delta_reasons: Vec::new(),
        quote: None,
        show: super::screen::cue_for_topic(topic),
        suggested_offer: None,
        suggested_tactic: None,
    });
    c.log.push(LogEntry { kind: LogKind::Action, text: format!("{item}: {outcome}") });
    // Agenda-aware pacing: advancing to a new agenda item refreshes room attention.
    c.patience = (c.patience + 3).min(c.patience_max);
    c.tension = (c.tension - 1).max(-5);
    if let Some(r) = c.room.as_mut() {
        for m in r.members.iter_mut().filter(|m| !m.left) {
            m.patience = (m.patience + 2).min(m.patience_max);
            m.tension = (m.tension - 1).max(-5);
        }
        if !r.raised_topics.contains(&topic) {
            r.raised_topics.push(topic);
        }
        r.raised = Some(match &r.raised {
            Some(prev) if !prev.is_empty() => format!("{prev} | {item}: {outcome}"),
            _ => format!("{item}: {outcome}"),
        });
    }
}

/// Builds a concise background prompt to distil a finished conversation into
/// one concrete takeaway memory line (C1.12).
pub fn summary_prompt(world: &World, career: &Career, conv_id: u32) -> Option<(String, String)> {
    let conv = career.talk.conversations.iter().find(|c| c.id == conv_id && !c.open)?;
    if conv.ai_summarised || matches!(conv.kind, Kind::Press { .. }) {
        return None;
    }
    let user_turns = conv.turns.iter().filter(|t| t.user).count();
    if user_turns < 2 {
        return None;
    }
    let mut transcript: Vec<String> = conv
        .turns
        .iter()
        .filter(|t| t.tone.as_deref() != Some("room"))
        .rev()
        .take(10)
        .map(|t| {
            let who = if t.user {
                "Manager".to_string()
            } else {
                t.speaker.clone().unwrap_or_else(|| conv.with_name.clone())
            };
            format!("{who}: {}", t.text.chars().take(180).collect::<String>())
        })
        .collect();
    transcript.reverse();
    if transcript.is_empty() {
        return None;
    }
    let actions: Vec<String> = conv
        .log
        .iter()
        .filter(|l| matches!(l.kind, LogKind::Action | LogKind::Promise))
        .map(|l| l.text.clone())
        .collect();
    let actions_line = if actions.is_empty() {
        String::new()
    } else {
        format!("\nExecuted actions/promises: {}", actions.join("; "))
    };
    let club = world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("the club");
    let system = "Summarise this football club conversation in ONE concrete sentence (max 140 chars) capturing what was actually discussed, agreed, changed (e.g. training updates), or argued about. Plain text only, no quotes or markdown.".to_string();
    let user = format!("Club: {club}. Participants: Manager and {}.{actions_line}\nTranscript:\n{}", conv.with_name, transcript.join("\n"));
    Some((system, user))
}

/// Stores an AI-distilled takeaway into the finished conversation's summary,
/// conversation fact, and participants' memories (C1.12). Replaces the generic
/// close-time placeholder memory in place via `conv:{id}` source keying so it
/// never duplicates (`x2`/`x3`).
pub fn apply_ai_summary(world: &World, career: &mut Career, conv_id: u32, raw: &str) {
    let clean = raw
        .trim()
        .trim_matches('"')
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .chars()
        .take(160)
        .collect::<String>();
    if clean.len() < 12 {
        return;
    }
    let Some(conv) = career.talk.conversations.iter_mut().find(|c| c.id == conv_id) else { return };
    if conv.ai_summarised {
        return;
    }
    conv.ai_summarised = true;
    conv.summary = Some(clean.clone());
    let people: Vec<Who> = match &conv.room {
        Some(r) => r.members.iter().map(|m| m.who).collect(),
        None => vec![conv.with],
    };
    let with = conv.with;
    let date = conv.date;
    let mood_moved = conv.mood_moved;
    // Update the latest matching Conversation fact so future prompt::summary() recalls real substance.
    if let Some(f) = career
        .talk
        .facts
        .iter_mut()
        .rev()
        .find(|f| f.topic == Topic::Conversation && f.date == date && f.about.contains(&with) && f.about.contains(&Who::User))
    {
        f.text = format!("On {}: {clean}", super::day_text(date));
    }
    let feeling: i8 = if mood_moved >= 4 { 2 } else if mood_moved <= -4 { -2 } else { 0 };
    let src = Some(format!("conv:{conv_id}"));
    for who in people {
        super::memory::note_with_source(world, career, who, super::memory::Kind::Talk, &[Who::User], &clean, feeling, 5, src.clone());
    }
}

/// Picks who the player is talking to in a meeting (None: the whole room).
pub fn pin(world: &World, career: &mut Career, conv_id: u32, who: Option<Who>) -> Result<ConversationView, String> {
    let i = conv_index(career, conv_id)?;
    let c = &mut career.talk.conversations[i];
    let room = c.room.as_mut().ok_or("Only in a meeting.")?;
    if let Some(w) = who {
        if !room.members.iter().any(|m| m.who == w && !m.left) {
            return Err("They are not in the room.".into());
        }
    }
    room.pinned = who;
    let c = c.clone();
    Ok(view(world, career, &c))
}

/// Toggles confidentiality on an open non-press conversation.
pub fn set_confidential(world: &World, career: &mut Career, conv_id: u32, confidential: bool) -> Result<ConversationView, String> {
    let i = conv_index(career, conv_id)?;
    let c = &mut career.talk.conversations[i];
    if matches!(c.kind, Kind::Press { .. }) {
        return Err("Press conferences are on the record.".into());
    }
    if c.confidential != confidential {
        c.confidential = confidential;
        c.log.push(LogEntry {
            kind: LogKind::Info,
            text: if confidential {
                "Marked confidential — asked to keep this between you.".into()
            } else {
                "Confidentiality lifted — normal club discussion.".into()
            },
        });
    }
    let c = c.clone();
    Ok(view(world, career, &c))
}

/// Pulls another club staff member or player directly into an active 1-on-1 or room
/// without closing the conversation.
pub fn bring_into_room(world: &World, career: &mut Career, conv_id: u32, who: Who) -> Result<ConversationView, String> {
    let i = conv_index(career, conv_id)?;
    if matches!(career.talk.conversations[i].kind, Kind::Press { .. }) {
        return Err("Cannot pull someone into a press conference.".into());
    }
    if career.talk.conversations[i].micro {
        return Err("Too brief for a group chat — open a full conversation to bring others in.".into());
    }
    let already = career.talk.conversations[i].with == who
        || career.talk.conversations[i].room.as_ref().is_some_and(|r| r.members.iter().any(|m| m.who == who));
    if already {
        return Err("They are already part of this conversation.".into());
    }
    let mut newcomer = member(world, career, who, career.talk.conversations[i].urgent);
    newcomer.joined_at_turn = career.talk.conversations[i].turns.len();
    let newcomer_name = newcomer.name.clone();
    let newcomer_role = newcomer.role.clone();
    let phone = career.talk.conversations[i].method == Method::Phone;

    // Promote 1-on-1 into a Room if needed, or append to existing Room.
    if career.talk.conversations[i].room.is_none() {
        let orig_who = career.talk.conversations[i].with;
        let orig_kind = career.talk.conversations[i].kind;
        let orig_name = career.talk.conversations[i].with_name.clone();
        let mut orig_member = member(world, career, orig_who, career.talk.conversations[i].urgent);
        // Carry over per-chat caps & tension so promoting a 1-on-1 does not reset limits.
        orig_member.ai_moved = career.talk.conversations[i].ai_moved.clone();
        orig_member.mood_moved = career.talk.conversations[i].mood_moved;
        orig_member.tension = career.talk.conversations[i].tension;
        orig_member.patience = career.talk.conversations[i].patience.min(orig_member.patience_max);
        let new_max = (career.talk.conversations[i].patience_max.max(newcomer.patience) * 2).clamp(10, 20);
        let title = if phone {
            format!("Conference call: {orig_name} & {newcomer_name}")
        } else {
            format!("Room: {orig_name} & {newcomer_name}")
        };
        let c = &mut career.talk.conversations[i];
        // Backfill immutable speaker identity on any earlier 1-on-1 NPC turns so
        // switching `c.with` to the newcomer never mutates historical bubbles/avatars.
        for t in &mut c.turns {
            if !t.user && t.tone.as_deref() != Some("room") {
                if t.speaker.is_none() {
                    t.speaker = Some(orig_name.clone());
                }
                if t.speaker_who.is_none() {
                    t.speaker_who = Some(orig_who);
                }
            }
        }
        c.patience_max = new_max;
        c.patience = (c.patience + 4).min(new_max);
        c.room = Some(Room {
            entry: 0,
            title,
            base: orig_kind,
            members: vec![orig_member, newcomer],
            lead: orig_who,
            raised: None,
            raised_topics: Vec::new(),
            pinned: Some(who),
            addressed: Some(who),
            last_speaker: Some(who),
            how: None,
        });
    } else {
        let c = &mut career.talk.conversations[i];
        if let Some(r) = c.room.as_mut() {
            r.members.push(newcomer);
            r.pinned = Some(who);
            r.addressed = Some(who);
            r.last_speaker = Some(who);
        }
        c.patience = (c.patience + 2).min(c.patience_max);
    }
    // Recompute working_session: stays true only if all members in the room are own club staff.
    let all_own_staff = career.talk.conversations[i].room.as_ref().is_some_and(|r| {
        !r.members.is_empty()
            && r.members.iter().all(|m| match m.who {
                Who::Staff(sid) => world.staff.iter().any(|s| s.id == sid && s.club_id == Some(career.club_id)),
                _ => false,
            })
    });
    career.talk.conversations[i].working_session = all_own_staff;

    let stage_text = if phone {
        format!("{newcomer_name} ({newcomer_role}) joins the call.")
    } else {
        format!("{newcomer_name} ({newcomer_role}) steps into the room.")
    };
    let greeting = if phone {
        "Hi boss — I'm on the line. Catch me up?"
    } else {
        "You called for me, boss? What are we looking at?"
    };
    {
        let c = &mut career.talk.conversations[i];
        c.with = who;
        c.with_name = newcomer_name.clone();
        c.turns.push(Turn {
            user: false,
            text: stage_text.clone(),
            tone: Some("room".into()),
            by_ai: false,
            note: None,
            speaker: None,
            speaker_who: None,
            pace: None,
            mood: None,
            deltas: Vec::new(),
            delta_reasons: Vec::new(),
            quote: None,
            show: None,
            suggested_offer: None,
            suggested_tactic: None,
        });
        c.turns.push(Turn {
            user: false,
            text: greeting.into(),
            tone: None,
            by_ai: false,
            note: None,
            speaker: Some(newcomer_name),
            speaker_who: Some(who),
            pace: None,
            mood: None,
            deltas: Vec::new(),
            delta_reasons: Vec::new(),
            quote: None,
            show: None,
            suggested_offer: None,
            suggested_tactic: None,
        });
        c.log.push(LogEntry { kind: LogKind::Info, text: stage_text });
    }
    let c = career.talk.conversations[i].clone();
    Ok(view(world, career, &c))
}

/// Starts a brief 1–2 exchange tunnel / touchline / training-ground micro-encounter
/// with zero diary time cost and no patience bar.
pub fn start_micro_encounter(world: &World, career: &mut Career, enc: &super::quick::MicroEncounter) -> Result<u32, String> {
    if career.sacked {
        return Err("This career is over.".into());
    }
    let kind = match enc.who {
        Who::Player(player) => Kind::Player { player },
        Who::Staff(staff) => Kind::Staff { staff },
        Who::Owner(owner) => Kind::Owner { owner },
        Who::Agent(a) => {
            let pid = world.players.iter().find(|p| p.agent_id == Some(a)).map(|p| p.id).unwrap_or(0);
            Kind::Agent { player: pid }
        }
        _ => return Err("Cannot start a passing encounter with that person.".into()),
    };
    let id = career.talk.next_conv;
    career.talk.next_conv += 1;
    let mut conv = Conversation {
        id,
        kind,
        with: enc.who,
        with_name: enc.who_name.clone(),
        date: career.date,
        turns: vec![],
        open: true,
        used: vec![],
        mood_moved: 0,
        concession: 0,
        revealed: vec![],
        questions: vec![],
        quotes: vec![],
        summary: None,
        promised: false,
        method: Method::FaceToFace,
        subject: enc.subject,
        place: comms::place_now(career),
        urgent: false,
        patience: 4,
        patience_max: 4,
        refused: None,
        ended_by_them: false,
        small_talk: false,
        mentions: vec![],
        log: vec![LogEntry { kind: LogKind::Info, text: format!("{}: {}", enc.setting, enc.title) }],
        request: None,
        negotiation: None,
        fit: 1.15,
        timed: false,
        room: None,
        walked_out: false,
        strain: 0,
        state: None,
        presser: None,
        ai_moved: BTreeMap::new(),
        board_snapshot: None,
        deal_snapshot: None,
        tension: 0,
        working_session: false,
        confidential: false,
        resolution: super::quick::Resolution::None,
        resolution_note: None,
        micro: true,
        micro_label: Some(enc.setting.clone()),
        ai_summarised: false,
    };
    conv.turns.push(Turn {
        user: false,
        text: format!("{} — {}", enc.setting, enc.teaser),
        tone: Some("room".into()),
        by_ai: false,
        note: None,
        speaker: None,
        speaker_who: None,
        pace: None,
        mood: None,
        deltas: Vec::new(),
        delta_reasons: Vec::new(),
        quote: None,
        show: None,
        suggested_offer: None,
        suggested_tactic: None,
    });
    conv.turns.push(Turn {
        user: false,
        text: enc.opener.clone(),
        tone: None,
        by_ai: false,
        note: None,
        speaker: Some(enc.who_name.clone()),
        speaker_who: Some(enc.who),
        pace: None,
        mood: None,
        deltas: Vec::new(),
        delta_reasons: Vec::new(),
        quote: None,
        show: None,
        suggested_offer: None,
        suggested_tactic: None,
    });
    push_conv(career, conv);
    Ok(id)
}

fn is_tactical_staff_role(role: StaffRole) -> bool {
    matches!(
        role,
        StaffRole::AssistantManager
            | StaffRole::Coach
            | StaffRole::Analyst
            | StaffRole::HeadPerformanceAnalyst
            | StaffRole::SetPieceCoach
            | StaffRole::TechnicalDirector
    )
}

/// Normalizes model-emitted NPC tone values into the UI's supported emotion badge set,
/// preventing pace words like `"normal"` from rendering as tone pills.
fn normalize_npc_tone(tone: Option<String>) -> Option<String> {
    let raw = tone?;
    let t = raw.trim().to_ascii_lowercase();
    let mapped = match t.as_str() {
        "calm" | "normal" | "neutral" | "steady" | "measured" | "composed" => "calm",
        "warm" | "pleased" | "friendly" | "positive" | "grateful" | "encouraging" | "happy" => "warm",
        "excited" | "enthusiastic" | "delighted" | "thrilled" | "passionate" | "fired_up" => "excited",
        "annoyed" | "frustrated" | "tense" | "irritated" | "blunt" | "sarcastic" | "assertive" | "stern" | "sharp" => "annoyed",
        "angry" | "furious" | "hostile" | "livid" => "angry",
        "evasive" | "defensive" | "guarded" | "cautious" | "nervous" | "sceptical" | "skeptical" => "evasive",
        _ => return None,
    };
    Some(mapped.to_string())
}

/// Strips leaked script-style speaker prefixes (e.g. `Leo Sery: "Fair enough..."`)
/// and outer wrapping quotation marks from NPC replies and room asides.
pub(crate) fn strip_speaker_prefix(raw: &str, speaker_name: &str) -> String {
    let mut s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    let mut stripped_label = false;
    if let Some(colon) = s.find(':') {
        let prefix = s[..colon].trim().trim_matches(|c| matches!(c, '*' | '_' | '[' | ']' | '"'));
        let after = s[colon + 1..].trim();
        let name_low = speaker_name.trim().to_ascii_lowercase();
        let pref_low = prefix.to_ascii_lowercase();
        let parts: Vec<&str> = name_low.split_whitespace().collect();
        let matches_speaker = !pref_low.is_empty()
            && !name_low.is_empty()
            && (pref_low == name_low
                || parts.iter().any(|p| p.len() >= 2 && pref_low == *p)
                || pref_low == "aside"
                || pref_low == "reply");
        if matches_speaker && !after.is_empty() {
            s = after;
            stripped_label = true;
        }
    }
    // Strip wrapping straight/curly double quotes when they enclose the whole line.
    loop {
        let trimmed = s.trim();
        let next = if let Some(inner) = trimmed.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
            inner.trim()
        } else if let Some(inner) = trimmed.strip_prefix('\u{201c}').and_then(|x| x.strip_suffix('\u{201d}')) {
            inner.trim()
        } else if stripped_label {
            trimmed.trim_matches(|c| matches!(c, '"' | '\u{201c}' | '\u{201d}')).trim()
        } else {
            break;
        };
        if next.len() == trimmed.len() {
            break;
        }
        s = next;
        stripped_label = false;
    }
    s.trim().to_string()
}

/// Surgically strips unambiguous filler discourse markers (`"Honestly, "`,
/// `" and honestly, "`, `", to be honest, "`, `"To be fair, "`, etc.) from AI
/// replies while leaving meaningful phrases like `"an honest answer"` untouched.
pub(crate) fn strip_filler_phrases(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if s.is_empty() {
        return s;
    }
    // 1. Mid-sentence parentheticals and conjunctions (case-insensitive ASCII).
    const MID_REPLACES: &[(&str, &str)] = &[
        (", honestly, ", ", "),
        (" and honestly, ", " and "),
        (" but honestly, ", " but "),
        (" — honestly, ", " — "),
        (", to be honest, ", ", "),
        (" and to be honest, ", " and "),
        (" but to be honest, ", " but "),
        (", to be fair, ", ", "),
        (" and to be fair, ", " and "),
        (" but to be fair, ", " but "),
        (", honestly.", "."),
        (", honestly!", "!"),
        (", honestly?", "?"),
        (", to be honest.", "."),
        (", to be honest!", "!"),
        (", to be honest?", "?"),
        (", to be fair.", "."),
        (", to be fair!", "!"),
        (", to be fair?", "?"),
    ];
    for &(pat, rep) in MID_REPLACES {
        loop {
            let low = s.to_ascii_lowercase();
            let Some(pos) = low.find(pat) else { break };
            s.replace_range(pos..pos + pat.len(), rep);
        }
    }
    // 2. Leading / sentence-start filler openers ("Honestly, ...", "To be fair, ...", "To be honest, ...").
    const OPENERS: &[&str] = &[
        "honestly, ",
        "honestly — ",
        "honestly - ",
        "to be honest, ",
        "to be honest — ",
        "to be fair, ",
        "to be fair — ",
    ];
    let cap_at = |text: &mut String, idx: usize| {
        if let Some(ch) = text[idx..].chars().next() {
            if ch.is_ascii_lowercase() {
                let up = ch.to_ascii_uppercase().to_string();
                text.replace_range(idx..idx + ch.len_utf8(), &up);
            }
        }
    };
    loop {
        let low = s.to_ascii_lowercase();
        let mut changed = false;
        // Start of entire reply.
        for &op in OPENERS {
            if low.starts_with(op) && s.len() > op.len() {
                s.replace_range(0..op.len(), "");
                cap_at(&mut s, 0);
                changed = true;
                break;
            }
        }
        if changed {
            continue;
        }
        // Start of a subsequent sentence after `. `, `! `, or `? `.
        for sep in [". ", "! ", "? "] {
            for &op in OPENERS {
                let needle = format!("{sep}{op}");
                if let Some(pos) = low.find(&needle) {
                    let after = pos + sep.len();
                    if s.len() > pos + needle.len() {
                        s.replace_range(after..after + op.len(), "");
                        cap_at(&mut s, after);
                        changed = true;
                        break;
                    }
                }
            }
            if changed {
                break;
            }
        }
        if !changed {
            break;
        }
    }
    s.trim().to_string()
}

/// Remaps misclassified "evasive" or overly sticky "calm" tone badges to match
/// sharp/sarcastic refusals or clear negative reaction deltas.
pub(crate) fn refine_npc_tone(tone: Option<String>, reply: &str, negative_reaction: bool) -> Option<String> {
    let normalized = normalize_npc_tone(tone);
    let t = normalized.as_deref();
    if t == Some("evasive") {
        let low = reply.to_lowercase();
        let sharp_refusal = [
            "i'm a goalkeeper",
            "i'm the goalkeeper",
            "i am a goalkeeper",
            "don't score",
            "do not score",
            "not a striker",
            "no chance",
            "not happening",
            "ridiculous",
            "are you serious",
            "joking",
            "come on",
            "forget it",
            "keep them out",
            "stop shots",
        ]
        .iter()
        .any(|k| low.contains(k));
        if negative_reaction || sharp_refusal {
            return Some("annoyed".into());
        }
    }
    if negative_reaction && matches!(t, Some("calm") | None) {
        return Some("annoyed".into());
    }
    normalized
}

/// Returns true if a model-emitted `promise` string is actually a tactical
/// directive / coaching instruction given TO a player rather than a manager-to-player promise.
pub(crate) fn is_player_directive(raw: &str) -> bool {
    let low = raw.trim().to_lowercase();
    if low.is_empty() {
        return false;
    }
    if matches!(low.as_str(), "track_back" | "track back" | "shoot_less" | "shoot less") || low.starts_with("pass_to:") {
        return true;
    }
    [
        "track back",
        "track_back",
        "defend more",
        "work harder",
        "no freelancing",
        "stick to the plan",
        "follow tactics",
        "defensive duty",
        "defensive work",
        "press harder",
        "stay disciplined",
        "drop back",
    ]
    .iter()
    .any(|k| low.contains(k))
}

/// Detects clear, unconditional manager commitments to start/play a player
/// (e.g. "Start you in the next 3 matches") when the local model omits `promise`.
/// Returns `Some(games_opt)` where `games_opt` is `Some(n)` if a specific count 1..=10 was named.
pub(crate) fn detect_playing_time_promise(said: &str) -> Option<Option<u8>> {
    let trimmed = said.trim();
    let low = trimmed.to_lowercase();
    if low.is_empty() {
        return None;
    }
    if trimmed.ends_with('?')
        && ["do ", "would ", "will ", "can ", "should ", "why ", "are you "]
            .iter()
            .any(|p| low.starts_with(p))
    {
        return None;
    }
    let blocked = [
        "if you",
        "unless ",
        "once you",
        "when you",
        "provided ",
        "score ",
        "goals",
        "assists",
        "clean sheet",
        "new contract",
        "earn it",
        "earn your",
        "prove yourself",
        "win your place",
        "we'll see",
        "can't guarantee",
        "cannot guarantee",
        "no guarantee",
        "won't start",
        "will not start",
        "not starting",
        "won't play",
        "not going to start",
        "can't promise",
        "cannot promise",
        "don't expect",
        "drop you",
        "bench you",
        "on the bench",
    ];
    if blocked.iter().any(|k| low.contains(k)) {
        return None;
    }
    let direct_triggers = [
        "start you",
        "you'll start",
        "you will start",
        "you're starting",
        "you are starting",
        "start the next",
        "starting the next",
        "play you in the next",
        "play you for the next",
        "play the next",
        "you'll play the next",
        "you will play the next",
        "give you starts",
        "give you a start",
        "give you more minutes",
        "give you more football",
        "give you game time",
        "give you a run",
        "get a run in the team",
        "guarantee you starts",
        "guaranteed starts",
    ];
    let has_trigger = direct_triggers.iter().any(|k| low.contains(k))
        || ((low.contains("starting xi") || low.contains("starting spot") || low.contains("first xi"))
            && ["in the", "give you", "yours", "keep your", "start you", "you're in", "you are in", "put you in"]
                .iter()
                .any(|k| low.contains(k))
            && !low.contains("not in")
            && !low.contains("out of"));
    if !has_trigger {
        return None;
    }
    let mut games: Option<u8> = None;
    let tokens: Vec<String> = low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    for win in tokens.windows(3) {
        if matches!(win[0].as_str(), "next" | "first") {
            let n = parse_small_count(&win[1]);
            let is_match_word = matches!(win[2].as_str(), "match" | "matches" | "game" | "games" | "fixture" | "fixtures" | "start" | "starts");
            if let (Some(n), true) = (n, is_match_word) {
                games = Some(n);
                break;
            }
        }
    }
    if games.is_none() {
        for win in tokens.windows(2) {
            let n = parse_small_count(&win[0]);
            let is_match_word = matches!(win[1].as_str(), "starts" | "matches" | "games");
            if let (Some(n), true) = (n, is_match_word) {
                games = Some(n);
                break;
            }
        }
    }
    Some(games)
}

fn parse_small_count(tok: &str) -> Option<u8> {
    if let Ok(n) = tok.parse::<u8>() {
        if (1..=10).contains(&n) {
            return Some(n);
        }
    }
    match tok {
        "one" => Some(1),
        "two" | "couple" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "nine" => Some(9),
        "ten" => Some(10),
        _ => None,
    }
}

/// Detects clear, unconditional manager commitments to offer a staff member
/// a pay rise or improved contract (e.g. "I'll sort you out with a pay rise")
/// when a local model omits `changes.promise`.
pub(crate) fn detect_staff_raise_promise(said: &str) -> bool {
    let trimmed = said.trim();
    let low = trimmed.to_lowercase();
    if low.is_empty() {
        return false;
    }
    if trimmed.ends_with('?') {
        return false;
    }
    let blocked = [
        "if you",
        "if we",
        "unless ",
        "can't",
        "cannot",
        "won't",
        "will not",
        "no pay rise",
        "no raise",
        "not yet",
        "earn it",
        "we'll see",
    ];
    if blocked.iter().any(|k| low.contains(k)) {
        return false;
    }
    let mentions_raise = [
        "pay rise",
        "payraise",
        "salary increase",
        "wage rise",
        "wage increase",
        "improved contract",
        "improved terms",
        "better contract",
        "new contract",
        "new deal",
        "a raise",
    ]
    .iter()
    .any(|k| low.contains(k));
    if !mentions_raise {
        return false;
    }
    [
        "i'll",
        "i will",
        "we'll",
        "we will",
        "sort you out",
        "give you",
        "offer you",
        "get you",
        "promise",
        "draw up",
        "arrange",
        "put forward",
    ]
    .iter()
    .any(|k| low.contains(k))
}

fn log_staff_raise_promise(
    world: &World,
    career: &mut Career,
    conv_idx: usize,
    who: Who,
    conv_id: u32,
    notes: &mut Vec<String>,
) -> bool {
    let already = career.talk.comms.commitments.iter().any(|c| {
        c.who == who && c.status == comms::CommitStatus::Open && c.text.starts_with("An improved contract")
    });
    if already {
        return false;
    }
    let label = "An improved contract and pay rise".to_string();
    let due = career.date.add_days(30);
    comms::commit_with_spec(world, career, who, comms::CommitKind::Promise, label.clone(), Some(due), Some(conv_id), None);
    career.talk.conversations[conv_idx].log.push(LogEntry { kind: LogKind::Promise, text: label.clone() });
    notes.push(format!("You promised: {}.", label.to_lowercase()));
    true
}

/// Extracts an explicit imperative training-schedule/intensity order to own coaching staff
/// (e.g. "drop training intensity to light", "switch tomorrow's training to recovery")
/// when a local model omits `changes.training_adjust`.
pub(crate) fn infer_requested_training_adjust(said: &str) -> Option<&'static str> {
    let trimmed = said.trim();
    let low = trimmed.to_lowercase();
    if low.is_empty() || trimmed.ends_with('?') {
        return None;
    }
    let has_training_word = ["training", "session", "sessions", "workload", "intensity", "drill", "drills"]
        .iter()
        .any(|k| low.contains(k));
    if !has_training_word {
        return None;
    }
    let has_order = [
        "drop ",
        "lower ",
        "cut ",
        "reduce ",
        "ease ",
        "lighten",
        "switch ",
        "change ",
        "set ",
        "make ",
        "move ",
        "focus ",
        "put ",
    ]
    .iter()
    .any(|k| low.contains(k));
    if !has_order {
        return None;
    }
    if low.contains("recovery") || low.contains("rest day") {
        return Some("recovery");
    }
    if low.contains("light") || low.contains("lighter") || low.contains("ease off") || low.contains("ball mastery") {
        return Some("light_technical");
    }
    if low.contains("set piece") || low.contains("set-piece") {
        return Some("set_pieces");
    }
    if low.contains("tactical") || low.contains("shape") {
        return Some("tactical");
    }
    if low.contains("rest tired") || low.contains("rest the tired") {
        return Some("rest_tired");
    }
    None
}

/// Extracts an explicit tactical-change request from the manager's message so
/// own-club tactical staff can always surface a clickable `SuggestedTactic` card
/// (Option 1B) instead of making unbacked verbal promises.
pub(crate) fn infer_requested_tactic(said: &str) -> Option<super::verdict::SuggestedTactic> {
    let low = said.to_lowercase();
    let asks_change = [
        "switch to",
        "switch us to",
        "change to",
        "change us to",
        "move to",
        "move us to",
        "shift to",
        "shift us to",
        "put us in",
        "line up in",
        "line us up",
        "go to",
        "go with",
        "play a ",
        "play in a ",
        "set up in",
        "set us up",
        "try a ",
        "use a ",
        "adopt ",
        "let's play",
        "lets play",
        "let's switch",
        "lets switch",
        "let's press",
        "lets press",
        "higher press",
        "high press",
        "high-press",
        "press higher",
        "drop deeper",
        "low block",
        "park the bus",
    ]
    .iter()
    .any(|k| low.contains(k));
    if !asks_change {
        return None;
    }
    let formation = super::verdict::normalize_formation(said);
    let style = super::verdict::normalize_style(said);
    let pressing = if style.as_deref() == Some("High press") {
        Some(85)
    } else if style.as_deref() == Some("Gegenpress") {
        Some(90)
    } else if low.contains("higher press") || low.contains("press higher") {
        Some(82)
    } else if low.contains("less press") || low.contains("drop off") {
        Some(35)
    } else {
        None
    };
    let line_height = if low.contains("high line") || low.contains("higher line") {
        Some(80)
    } else if low.contains("deep line") || low.contains("deeper line") || low.contains("drop deeper") {
        Some(28)
    } else {
        None
    };
    let mentality = if low.contains("attacking") || low.contains("go for it") {
        Some(75)
    } else if low.contains("defensive") || low.contains("cautious") {
        Some(30)
    } else {
        None
    };
    if formation.is_none() && style.is_none() && pressing.is_none() && line_height.is_none() && mentality.is_none() {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    if let Some(ref f) = formation {
        parts.push(f.clone());
    }
    if let Some(ref s) = style {
        parts.push(s.clone());
    } else if let Some(p) = pressing {
        parts.push(format!("Pressing {p}"));
    }
    let label = (!parts.is_empty()).then(|| parts.join(" · "));
    Some(super::verdict::SuggestedTactic {
        formation,
        style,
        mentality,
        pressing,
        line_height,
        label,
    })
}

/// Applies a staff-suggested tactical tweak (`SuggestedTactic`) directly to the
/// user club's active tactic, validates it, and records it in the conversation log.
pub fn apply_suggested_tactic(
    world: &World,
    career: &mut Career,
    conv_id: Option<u32>,
    sug: &super::verdict::SuggestedTactic,
) -> Result<String, String> {
    let club_id = career.club_id;
    let Some(cs) = career.clubs.get(&club_id) else {
        return Err("No active club tactic found.".into());
    };
    let mut tactic = cs.tactic.clone();
    let orig_formation = tactic.formation.clone();
    let mut parts: Vec<String> = Vec::new();

    if let Some(ref style_name) = sug.style {
        if let Some(st) = crate::tactics::styles::by_name(style_name) {
            tactic.instructions = st.tactic.instructions.clone();
            tactic.style = Some(st.name.to_string());
            let target_formation = sug.formation.as_deref().unwrap_or(&st.tactic.formation);
            if crate::tactics::FORMATIONS.contains(&target_formation) {
                tactic.formation = target_formation.to_string();
                tactic.shape.clear();
                tactic.oop_shape.clear();
                let ip = tactic.slots();
                let oop = tactic.oop_slots();
                tactic.plans = st.plans_for(&ip, &oop);
            }
            parts.push(st.name.to_string());
        }
    }

    if let Some(ref formation) = sug.formation {
        if crate::tactics::FORMATIONS.contains(&formation.as_str()) {
            let changed_now = tactic.formation != *formation;
            tactic.formation = formation.clone();
            if changed_now {
                tactic.shape.clear();
                tactic.oop_shape.clear();
                tactic.plans = crate::tactics::plans_for(formation, &tactic.plans);
            }
            parts.push(formation.clone());
        }
    }

    if tactic.formation != orig_formation {
        tactic.lineup = vec![None; 11];
    }

    if let Some(m) = sug.mentality {
        let clamped = m.clamp(5, 95);
        tactic.instructions.mentality = clamped;
        parts.push(format!("{} mentality", crate::tactics::mentality_name(clamped).to_lowercase()));
    }
    if let Some(p) = sug.pressing {
        let clamped = p.clamp(5, 95);
        tactic.instructions.pressing = clamped;
        if clamped >= 75 {
            tactic.instructions.engagement = tactic.instructions.engagement.max(75);
            tactic.instructions.on_loss = crate::tactics::OnLoss::CounterPress;
        }
        parts.push(format!("pressing {clamped}"));
    }
    if let Some(lh) = sug.line_height {
        let clamped = lh.clamp(5, 95);
        tactic.instructions.line_height = clamped;
        parts.push(format!("line {clamped}"));
    }

    if parts.is_empty() {
        return Err("No valid tactical settings to apply.".into());
    }

    crate::career::set_tactic_for(career, None, tactic)?;
    let summary = format!("Tactics updated: {}.", parts.join(" · "));
    if let Some(cid) = conv_id {
        let snap = super::screen::BoardSnapshot::capture(world, career);
        if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == cid) {
            c.log.push(LogEntry { kind: LogKind::Action, text: summary.clone() });
            c.board_snapshot = Some(snap);
        }
    }
    Ok(summary)
}

fn name_in_text(world: &World, hay_low: &str, who: Who, fallback_name: &str) -> bool {
    let check_token = |tok: &str| -> bool {
        let t = tok.trim().to_lowercase();
        if t.len() < 3 {
            return false;
        }
        let mut from = 0;
        while let Some(i) = hay_low[from..].find(&t) {
            let a = from + i;
            let b = a + t.len();
            let ok_before = a == 0 || !hay_low[..a].chars().last().is_some_and(|c| c.is_alphanumeric());
            let ok_after = b >= hay_low.len() || !hay_low[b..].chars().next().is_some_and(|c| c.is_alphanumeric());
            if ok_before && ok_after {
                return true;
            }
            from = b;
        }
        false
    };
    if let Some(p) = super::room::person(world, who) {
        check_token(&p.full_name()) || check_token(&p.first_name) || check_token(&p.last_name)
    } else {
        check_token(fallback_name)
    }
}

/// Returns the second live room member named alongside `primary_who` in the
/// manager's message, when a 1-hop room handoff should give them their own turn.
fn user_named_second_room_member(world: &World, room: &Room, primary_who: Who, user_text: &str) -> Option<Who> {
    let user_low = mentions::plain(user_text).to_lowercase();
    let user_named_primary = room
        .members
        .iter()
        .find(|m| m.who == primary_who && !m.left)
        .is_some_and(|m| name_in_text(world, &user_low, m.who, &m.name));
    if !user_named_primary {
        return None;
    }
    room.members
        .iter()
        .filter(|m| !m.left && m.who != primary_who && m.strain < 2)
        .find(|m| name_in_text(world, &user_low, m.who, &m.name))
        .map(|m| m.who)
}

/// Checks if a multi-NPC room turn warrants a single 1-hop automatic reply from
/// another live room member — either because the primary speaker directly addressed
/// them with a question (e.g. "Look, Kamani... Are you happy with it?") OR because
/// the manager vocatively addressed two room members in the same turn.
/// Never returns someone who already spoke (e.g. via an aside) on this same turn.
pub fn handoff_target(
    world: &World,
    career: &Career,
    conv_id: u32,
    user_text: &str,
    primary_reply: &str,
) -> Option<Who> {
    let conv = career.talk.conversations.iter().find(|c| c.id == conv_id && c.open)?;
    let room = conv.room.as_ref()?;
    let primary_who = room.last_speaker.unwrap_or(conv.with);
    // Deduplicate against anyone who already spoke (primary or aside) since the last user turn.
    let last_user_idx = conv.turns.iter().rposition(|t| t.user);
    let already_spoke: Vec<Who> = match last_user_idx {
        Some(idx) => conv.turns[idx + 1..]
            .iter()
            .filter(|t| !t.user && t.tone.as_deref() != Some("room"))
            .filter_map(|t| t.speaker_who)
            .collect(),
        None => Vec::new(),
    };
    let others: Vec<&Member> = room
        .members
        .iter()
        .filter(|m| !m.left && m.who != primary_who && m.strain < 2 && !already_spoke.contains(&m.who))
        .collect();
    if others.is_empty() {
        return None;
    }

    // Case A: Primary speaker explicitly addressed another room member AND asked a question.
    let reply_low = primary_reply.to_lowercase();
    if primary_reply.contains('?') {
        for m in &others {
            if name_in_text(world, &reply_low, m.who, &m.name) {
                return Some(m.who);
            }
        }
    }

    // Case B: The manager's message named both the primary speaker and another room member.
    if let Some(second) = user_named_second_room_member(world, room, primary_who, user_text) {
        if others.iter().any(|m| m.who == second) {
            return Some(second);
        }
    }

    None
}

/// Builds an AI-led prompt for a 1-hop room handoff reply from `target_who`
/// directly following the primary speaker's turn.
pub fn prepare_handoff(
    world: &World,
    career: &Career,
    conv_id: u32,
    target_who: Who,
    screen_ctx: Option<&super::screen::ScreenContext>,
) -> Result<Plan, String> {
    prepare_handoff_with_budget(world, career, conv_id, target_who, screen_ctx, None)
}

pub fn prepare_handoff_with_budget(
    world: &World,
    career: &Career,
    conv_id: u32,
    target_who: Who,
    screen_ctx: Option<&super::screen::ScreenContext>,
    budget: Option<u32>,
) -> Result<Plan, String> {
    prepare_handoff_with_options(world, career, conv_id, target_who, screen_ctx, budget, None)
}

pub fn prepare_handoff_with_options(
    world: &World,
    career: &Career,
    conv_id: u32,
    target_who: Who,
    screen_ctx: Option<&super::screen::ScreenContext>,
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> Result<Plan, String> {
    let i = conv_index(career, conv_id)?;
    let conv_base = &career.talk.conversations[i];
    let room = conv_base.room.as_ref().ok_or("Not in a room conversation.")?;
    let speaker_idx = room
        .members
        .iter()
        .position(|m| m.who == target_who && !m.left)
        .ok_or("Handoff target is not active in the room.")?;
    let conv = seated(conv_base, Some(speaker_idx));
    let last_npc = conv_base
        .turns
        .iter()
        .rev()
        .find(|t| {
            !t.user
                && t.tone.as_deref() != Some("room")
                && t.tone.as_deref() != Some("aside")
                && t.speaker_who != Some(target_who)
        })
        .map(|t| (t.speaker.clone().unwrap_or_else(|| "Someone".into()), t.text.clone()))
        .unwrap_or_else(|| ("Someone".into(), String::new()));
    let last_user = conv_base
        .turns
        .iter()
        .rev()
        .find(|t| t.user)
        .map(|t| t.text.clone())
        .unwrap_or_default();
    let trigger = format!("{} just spoke in front of the manager: \"{}\"", last_npc.0, last_npc.1);
    let fallback = template_reply(world, career, &conv, &Outcome { key: "other", ..Outcome::default() });
    let focused_slot = screen_ctx.and_then(|c| c.focused_slot);
    let mut extra = led_extra(world, career, &conv, &last_user, None, None, focused_slot);
    extra.push_str(&format!(
        "\n{} just spoke right after the manager's line (\"{}\"). Answer directly in character in 1-2 short sentences (do NOT ask for another turn from anyone else, and do NOT prefix your reply with your own name), and set your own reaction changes accurately.",
        last_npc.0,
        last_user.chars().take(140).collect::<String>()
    ));
    let (prompt, _shareable) = prompt::build_with_options(world, career, &conv, &trigger, &extra, true, budget, history_turns);
    Ok(Plan { approach: Approach::Other, prompt, fallback, led: true })
}

/// Applies the 1-hop room handoff reply from `target_who` without duplicating the user turn.
pub fn apply_handoff(
    world: &World,
    career: &mut Career,
    conv_id: u32,
    target_who: Who,
    ai: NpcReply,
    _screen_ctx: Option<&super::screen::ScreenContext>,
) -> Result<ConversationView, String> {
    let i = conv_index(career, conv_id)?;
    let speaker_idx = career.talk.conversations[i]
        .room
        .as_ref()
        .and_then(|r| r.members.iter().position(|m| m.who == target_who && !m.left))
        .ok_or("Handoff target is not active in the room.")?;
    let conv = seated(&career.talk.conversations[i], Some(speaker_idx));
    let last_user = career.talk.conversations[i]
        .turns
        .iter()
        .rev()
        .find(|t| t.user)
        .map(|t| t.text.clone())
        .unwrap_or_default();
    let (stripped_verdict, recovered_changes) = super::verdict::strip_leaked_verdict(&ai.reply);
    let sanitized_reply = strip_filler_phrases(&strip_speaker_prefix(&stripped_verdict, &conv.with_name));
    if sanitized_reply.trim().is_empty() {
        let c = career.talk.conversations[i].clone();
        return Ok(view(world, career, &c));
    }
    let mut o = Outcome { key: "other", ..Outcome::default() };
    let mut npc_ends = false;
    let mut notes: Vec<String> = Vec::new();
    let mut applied_mood = 0i32;
    let mut had_negative_happiness = false;
    if let Some(v) = ai
        .changes
        .as_ref()
        .or(recovered_changes.as_ref())
        .and_then(|c| super::verdict::read(c, conv.kind))
    {
        if v.nums.get(&super::verdict::Change::Happiness).is_some_and(|&h| h < 0.0) {
            had_negative_happiness = true;
        }
        let _ = apply_verdict(world, career, i, Some(speaker_idx), &conv, &last_user, &v, ai.tone.as_deref(), &mut o, &mut npc_ends, &mut notes);
    }
    if let Kind::Player { player } = conv.kind {
        let moved_so_far = career.talk.conversations[i]
            .room
            .as_ref()
            .and_then(|r| r.members.get(speaker_idx))
            .map(|m| m.mood_moved)
            .unwrap_or(0);
        let room_cap = if o.mood >= 0 { MOOD_CAP() - moved_so_far } else { -MOOD_CAP() - moved_so_far };
        let m = if o.mood >= 0 { o.mood.min(room_cap.max(0)) } else { o.mood.max(room_cap.min(0)) };
        applied_mood = m;
        if m != 0 {
            career.talk.shift_mood(player, m);
            if let Some(mem) = career.talk.conversations[i].room.as_mut().and_then(|r| r.members.get_mut(speaker_idx)) {
                mem.mood_moved += m;
            }
            notes.push(if m > 0 { "He looks happier.".into() } else { "He did not like that.".into() });
        }
    }
    if o.trust != 0 || o.respect != 0 {
        relations::adjust(career, conv.with, Who::User, o.trust, o.respect, 0);
    }
    let felt = Some(reaction(o.mood, o.trust, o.respect, o.squad, false));
    let mut turn_deltas: Vec<(String, i32)> = Vec::new();
    if applied_mood != 0 {
        turn_deltas.push(("Morale".into(), applied_mood));
    }
    if o.trust != 0 {
        turn_deltas.push(("Relationship".into(), o.trust));
    }
    if o.respect != 0 {
        turn_deltas.push(("Respect".into(), o.respect));
    }
    let reasons = super::quick::delta_reasons(world, &conv, &o, &turn_deltas, false, false);
    let npc_tone = refine_npc_tone(ai.tone, &sanitized_reply, o.mood < 0 || o.trust < 0 || o.respect < 0 || had_negative_happiness)
        .or_else(|| {
            felt.map(|m| match m {
                2 => "excited",
                1 => "warm",
                -1 => "annoyed",
                -2 => "angry",
                _ => "calm",
            }
            .to_string())
        });
    {
        let c = &mut career.talk.conversations[i];
        c.with = conv.with;
        c.with_name = conv.with_name.clone();
        c.kind = conv.kind;
        if let Some(r) = c.room.as_mut() {
            r.last_speaker = Some(conv.with);
            r.addressed = Some(conv.with);
        }
        c.turns.push(Turn {
            user: false,
            text: sanitized_reply.chars().take(700).collect(),
            tone: npc_tone,
            by_ai: true,
            note: (!notes.is_empty()).then(|| notes.join(" ")),
            speaker: Some(conv.with_name.clone()),
            speaker_who: Some(conv.with),
            pace: ai.pace,
            mood: felt,
            deltas: turn_deltas,
            delta_reasons: reasons,
            quote: None,
            show: None,
            suggested_offer: None,
            suggested_tactic: None,
        });
    }
    let c = career.talk.conversations[i].clone();
    Ok(view(world, career, &c))
}
