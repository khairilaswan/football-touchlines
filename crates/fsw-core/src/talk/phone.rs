//! The unified manager's Phone: Contacts book (with personal roots and
//! situational multi-hop contact discovery), KickChat (1-on-1 DMs, auto-managed
//! club groups, custom groups where NPCs can accept or reject, and NPC group
//! invites), and Calls (availability/disturbance etiquette, missed calls,
//! voicemails, and incoming calls).
//!
//! All rules here are deterministic and work without AI. When AI is configured,
//! the Tauri layer can reword KickChat replies while keeping all state transitions,
//! seen/ignored outcomes, contact cards, and meeting escalations grounded here.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::comms::{self, Method, Subject};
use super::{club_of, name, relations, role_text, whereabouts, Who};
use crate::career::agenda::{self, Booking, Kind as AgendaKind, Slot};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, StaffRole, World};
use crate::rng::{hash_str, Rng};

// ------------------------------------------------------------------ enums

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContactSource {
    /// Current club squad, staff, board, or players' agents.
    Club,
    /// Personal roots: home country, birthplace, former teammates or local contacts.
    PersonalRoots,
    /// Obtained via someone in your network (1-hop, 2-hop, or N-hop chain).
    Introduced,
    /// Met through deals, previous talks, or career history.
    CareerHistory,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CoreGroupCode {
    CoachingStaff,
    TransferRoom,
    FirstTeam,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ThreadKind {
    Direct { who: Who },
    CoreGroup { code: CoreGroupCode },
    CustomGroup { creator: Who },
    NpcGroup { creator: Who },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MsgStatus {
    Sent,
    Delivered,
    Seen,
    Ignored,
    Replied,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InviteStatus {
    Pending,
    Accepted,
    Declined,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CallDirection {
    Outgoing,
    Incoming,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CallOutcome {
    Answered,
    Missed,
    DeclinedBusy,
    Voicemail,
    DeclinedByUser,
    WantsFaceToFace,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityState {
    Available,
    InTraining,
    Social,
    Busy,
    Sleeping,
    MatchPrep,
    OnLeave,
}

// --------------------------------------------------------------- persisted state

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContactEntry {
    pub who: Who,
    pub source: ContactSource,
    #[serde(default)]
    pub referred_by: Option<Who>,
    /// Full multi-hop referral trail leading to this contact (unlimited hops).
    #[serde(default)]
    pub chain: Vec<Who>,
    #[serde(default)]
    pub note: String,
    pub saved_on: Date,
    /// Optional player id when this contact is an agent or guardian for a specific player.
    #[serde(default)]
    pub represents: Option<Id>,
    /// Warm-intro bonus (0..=25) boosting pickup and reply odds.
    #[serde(default)]
    pub warmth: i8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContactCard {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub club: String,
    #[serde(default)]
    pub represents: Option<Id>,
    pub note: String,
    #[serde(default)]
    pub referred_by: Option<Who>,
    #[serde(default)]
    pub chain: Vec<Who>,
    #[serde(default)]
    pub saved: bool,
    /// True when this card is an intermediate stepping-stone toward a further target.
    #[serde(default)]
    pub stepping_stone_for: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeetingSuggestion {
    pub who: Who,
    pub subject: Subject,
    pub label: String,
    #[serde(default)]
    pub booked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KickMessage {
    pub id: u32,
    pub from: Who,
    pub from_name: String,
    pub date: Date,
    pub minute: u16,
    pub text: String,
    pub status: MsgStatus,
    #[serde(default)]
    pub subject: Option<Subject>,
    #[serde(default)]
    pub contact_card: Option<ContactCard>,
    #[serde(default)]
    pub suggest_meeting: Option<MeetingSuggestion>,
    #[serde(default)]
    pub system: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KickChatThread {
    pub id: String,
    pub kind: ThreadKind,
    pub title: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub members: Vec<Who>,
    #[serde(default)]
    pub messages: Vec<KickMessage>,
    #[serde(default)]
    pub unread: u16,
    #[serde(default)]
    pub muted: bool,
    pub last_date: Date,
    #[serde(default)]
    pub last_minute: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GroupInvite {
    pub id: u32,
    pub title: String,
    pub topic: String,
    pub from: Who,
    pub from_name: String,
    pub members: Vec<Who>,
    pub reason: String,
    pub date: Date,
    pub status: InviteStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CallRecord {
    pub id: u32,
    pub who: Who,
    pub name: String,
    pub direction: CallDirection,
    pub outcome: CallOutcome,
    pub date: Date,
    pub minute: u16,
    pub note: String,
    #[serde(default)]
    pub conv_id: Option<u32>,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default)]
    pub unread: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IncomingCall {
    pub id: u32,
    pub who: Who,
    pub name: String,
    pub role: String,
    pub subject: Subject,
    pub reason: String,
    pub urgent: bool,
    pub date: Date,
    pub minute: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PendingLookup {
    pub id: u32,
    pub via: Who,
    pub target: Who,
    #[serde(default)]
    pub target_player: Option<Id>,
    pub chain: Vec<Who>,
    pub deliver_on: Date,
    pub thread_id: String,
}

/// Complete phone state saved on `Career.talk.phone`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Phone {
    pub bootstrapped: bool,
    pub silent: bool,
    pub contacts: BTreeMap<String, ContactEntry>,
    pub threads: Vec<KickChatThread>,
    pub group_invites: Vec<GroupInvite>,
    pub calls: Vec<CallRecord>,
    pub incoming_call: Option<IncomingCall>,
    pub pending_lookups: Vec<PendingLookup>,
    pub next_msg_id: u32,
    pub next_group_id: u32,
    pub next_call_id: u32,
    pub next_invite_id: u32,
    pub next_lookup_id: u32,
    /// Last date we generated ambient NPC phone events (to avoid spamming on reload).
    pub last_daily: Option<Date>,
    /// The day each contact last felt a KickChat message (by `Who::key`): a
    /// text moves someone once a day, however many follow it.
    pub felt: BTreeMap<String, Date>,
}

// ------------------------------------------------------------------ view DTOs

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Availability {
    pub state: AvailabilityState,
    pub label: String,
    pub dislikes_calls_now: bool,
    pub call_penalty: i32,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ContactView {
    pub who: Who,
    pub key: String,
    pub name: String,
    pub role: String,
    pub club: String,
    pub nation: String,
    /// "club", "staff", "board", "agents", "personal", "external"
    pub category: &'static str,
    pub source: ContactSource,
    pub note: String,
    pub referred_by_name: Option<String>,
    pub chain_names: Vec<String>,
    pub represents: Option<Id>,
    pub trust: i8,
    pub mood: Option<i8>,
    pub availability: Availability,
    pub wants_talk: bool,
    pub can_meet_in_person: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ThreadMemberView {
    pub who: Who,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ThreadView {
    pub id: String,
    pub kind: ThreadKind,
    pub title: String,
    pub topic: String,
    pub members: Vec<ThreadMemberView>,
    pub messages: Vec<KickMessage>,
    pub unread: u16,
    pub muted: bool,
    pub last_date: Date,
    pub last_minute: u16,
    pub availability: Option<Availability>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PhoneView {
    pub date: Date,
    pub minute: u16,
    pub clock: String,
    pub place: String,
    pub silent: bool,
    pub unread_kickchat: u32,
    pub unread_calls: u32,
    pub pending_invites: u32,
    pub unread_news: u32,
    pub contacts: Vec<ContactView>,
    pub threads: Vec<ThreadView>,
    pub group_invites: Vec<GroupInvite>,
    pub calls: Vec<CallRecord>,
    pub incoming_call: Option<IncomingCall>,
    pub pending_lookups: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CallAttemptResult {
    pub outcome: CallOutcome,
    pub note: String,
    pub record: CallRecord,
    pub talk_kind: Option<super::chat::Kind>,
    pub thread_id: Option<String>,
    pub suggest_meeting: Option<MeetingSuggestion>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SendKickChatResult {
    pub thread_id: String,
    pub user_msg: KickMessage,
    pub replies: Vec<KickMessage>,
    pub status: MsgStatus,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InviteeDecision {
    pub who: Who,
    pub name: String,
    pub accepted: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CreateGroupResult {
    pub thread: Option<ThreadView>,
    pub decisions: Vec<InviteeDecision>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AskContactResult {
    pub thread_id: String,
    pub outcome: &'static str,
    pub summary: String,
    pub card: Option<ContactCard>,
    pub pending_until: Option<Date>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BridgeHint {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub strength: &'static str,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WorldTarget {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub club: String,
    pub nation: String,
    pub age: Option<u8>,
    pub has_contact: bool,
    pub guardian: Option<(Who, String, bool)>,
    pub agent: Option<(Who, String, bool)>,
    pub suggested_bridges: Vec<BridgeHint>,
}

// ------------------------------------------------------------------ helpers

const KEEP_MESSAGES_PER_THREAD: usize = 80;
const KEEP_CALLS: usize = 60;

fn next_msg_id(phone: &mut Phone) -> u32 {
    phone.next_msg_id += 1;
    phone.next_msg_id
}

fn next_call_id(phone: &mut Phone) -> u32 {
    phone.next_call_id += 1;
    phone.next_call_id
}

fn next_group_id(phone: &mut Phone) -> u32 {
    phone.next_group_id += 1;
    phone.next_group_id
}

fn next_invite_id(phone: &mut Phone) -> u32 {
    phone.next_invite_id += 1;
    phone.next_invite_id
}

fn next_lookup_id(phone: &mut Phone) -> u32 {
    phone.next_lookup_id += 1;
    phone.next_lookup_id
}

pub fn dm_thread_id(who: Who) -> String {
    format!("dm:{}", who.key())
}

fn core_group_id(code: CoreGroupCode) -> String {
    match code {
        CoreGroupCode::CoachingStaff => "core:staff".into(),
        CoreGroupCode::TransferRoom => "core:transfers".into(),
        CoreGroupCode::FirstTeam => "core:squad".into(),
    }
}

/// Nation of any `Who` in the world.
pub fn nation_of(world: &World, career: &Career, who: Who) -> String {
    match who {
        Who::User => {
            if !career.profile.nationality.trim().is_empty() {
                career.profile.nationality.clone()
            } else if !career.profile.birth_country.trim().is_empty() {
                career.profile.birth_country.clone()
            } else {
                world.club(career.club_id).map(|c| c.nation.clone()).unwrap_or_default()
            }
        }
        Who::Player(id) | Who::Guardian(id) => world.player(id).map(|p| p.person.nationality.clone()).unwrap_or_default(),
        Who::Staff(id) => world.staff_member(id).map(|s| s.person.nationality.clone()).unwrap_or_default(),
        Who::Owner(id) => world.owner(id).map(|o| o.person.nationality.clone()).unwrap_or_default(),
        Who::Agent(id) => world.agent(id).map(|a| a.person.nationality.clone()).unwrap_or_default(),
        Who::Journalist(id) => world.journalist(id).map(|j| j.person.nationality.clone()).unwrap_or_default(),
        Who::Referee(id) => world.referee(id).map(|r| r.person.nationality.clone()).unwrap_or_default(),
    }
}

fn club_name_of(world: &World, career: &Career, who: Who) -> String {
    match who {
        Who::Guardian(pid) => world
            .player(pid)
            .and_then(|p| p.club_id)
            .and_then(|cid| world.club(cid))
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Unattached".into()),
        _ => club_of(world, career, who)
            .and_then(|cid| world.club(cid))
            .map(|c| c.name.clone())
            .unwrap_or_default(),
    }
}

/// Rough UTC-offset difference (in hours) relative to the user's club nation, for timezone call etiquette.
fn timezone_offset_hours(nation: &str) -> i32 {
    let n = nation.to_lowercase();
    if n.contains("brazil") || n.contains("argentina") || n.contains("uruguay") || n.contains("chile") {
        -3
    } else if n.contains("colombia") || n.contains("peru") || n.contains("ecuador") || n.contains("united states") || n.contains("usa") || n.contains("mexico") || n.contains("canada") {
        -5
    } else if n.contains("japan") || n.contains("korea") {
        9
    } else if n.contains("malaysia") || n.contains("china") || n.contains("singapore") || n.contains("australia") || n.contains("indonesia") || n.contains("thailand") {
        8
    } else if n.contains("saudi") || n.contains("qatar") || n.contains("turkey") || n.contains("russia") || n.contains("egypt") {
        3
    } else if n.contains("england") || n.contains("scotland") || n.contains("wales") || n.contains("ireland") || n.contains("portugal") || n.contains("ghana") || n.contains("senegal") {
        0
    } else {
        1 // Continental Europe / West-Central Africa baseline
    }
}

fn region_of(nation: &str) -> &'static str {
    let n = nation.to_lowercase();
    if ["brazil", "argentina", "uruguay", "colombia", "chile", "paraguay", "ecuador", "peru", "venezuela", "bolivia"].iter().any(|k| n.contains(k)) {
        "south_america"
    } else if ["england", "scotland", "wales", "ireland", "northern ireland"].iter().any(|k| n.contains(k)) {
        "british_isles"
    } else if ["spain", "portugal", "france", "italy", "germany", "netherlands", "belgium", "switzerland", "austria"].iter().any(|k| n.contains(k)) {
        "west_europe"
    } else if ["sweden", "norway", "denmark", "finland", "iceland"].iter().any(|k| n.contains(k)) {
        "nordic"
    } else if ["poland", "czech", "slovakia", "hungary", "romania", "croatia", "serbia", "ukraine", "greece", "turkey", "bulgaria", "slovenia"].iter().any(|k| n.contains(k)) {
        "east_europe"
    } else if ["nigeria", "ghana", "senegal", "ivory", "cameroon", "morocco", "egypt", "algeria", "tunisia", "mali", "south africa"].iter().any(|k| n.contains(k)) {
        "africa"
    } else if ["united states", "usa", "canada", "mexico", "costa rica", "jamaica"].iter().any(|k| n.contains(k)) {
        "north_america"
    } else {
        "asia_pacific"
    }
}

fn contact_personality_call_tolerance(world: &World, who: Who) -> i32 {
    // Positive = welcomes phone calls; Negative = hates unexpected calls.
    match who {
        Who::Agent(id) => world.agent(id).map(|a| 12 + (i32::from(a.network) - 50) / 5).unwrap_or(10),
        Who::Journalist(id) => world.journalist(id).map(|j| 10 + (i32::from(j.persistence) - 50) / 5).unwrap_or(8),
        Who::Owner(id) => world
            .owner(id)
            .map(|o| (i32::from(o.involvement) - 50) / 4 - if o.personality.patience < 40 { 8 } else { 0 })
            .unwrap_or(-5),
        Who::Player(id) => world
            .player(id)
            .map(|p| {
                let mut t = 0;
                if p.hidden.personality.temperament <= 35 {
                    t -= 10;
                }
                if p.hidden.personality.professionalism >= 75 {
                    t -= 6; // focused on routine/training
                }
                if p.hidden.personality.controversy >= 65 {
                    t -= 4;
                }
                t
            })
            .unwrap_or(0),
        Who::Staff(id) => world
            .staff_member(id)
            .map(|s| if s.personality.professionalism >= 70 { 4 } else { 0 })
            .unwrap_or(2),
        Who::Guardian(_) => -6, // parents/guardians prefer scheduled or polite texts first
        _ => 0,
    }
}

/// Live availability and phone-call etiquette for `who` right now.
pub fn availability(world: &World, career: &Career, who: Who) -> Availability {
    availability_inner(world, career, who, None)
}

fn availability_cached(world: &World, career: &Career, who: Who, cache: &whereabouts::WhereaboutsCache<'_>) -> Availability {
    availability_inner(world, career, who, Some(cache))
}

fn availability_inner(
    world: &World,
    career: &Career,
    who: Who,
    cache: Option<&whereabouts::WhereaboutsCache<'_>>,
) -> Availability {
    let now = whereabouts::current_minute(career);
    let my_nation = world.club(career.club_id).map(|c| c.nation.as_str()).unwrap_or("England");
    let their_nation = nation_of(world, career, who);
    let is_club_agent = match who {
        Who::Agent(a) => match cache {
            Some(c) => c.club_agent_ids.contains(&a),
            None => world.squad(career.club_id).any(|p| p.agent_id == Some(a)),
        },
        _ => false,
    };
    let is_external = club_of(world, career, who) != Some(career.club_id) && !is_club_agent;

    // Local time for external abroad contacts.
    let local_minute = if is_external && !their_nation.is_empty() && !their_nation.eq_ignore_ascii_case(my_nation) {
        let diff_min = (timezone_offset_hours(&their_nation) - timezone_offset_hours(my_nation)) * 60;
        let m = (now as i32 + diff_min).rem_euclid(24 * 60) as u16;
        m
    } else {
        now
    };

    if let Who::Player(pid) = who {
        if comms::on_leave(career, pid) {
            return Availability {
                state: AvailabilityState::OnLeave,
                label: "On leave".into(),
                dislikes_calls_now: true,
                call_penalty: 32,
                warning: Some("On leave — strongly dislikes work phone calls. Better to send a brief KickChat.".into()),
            };
        }
    }

    // Sleeping / very late hours.
    if local_minute >= 22 * 60 + 30 || local_minute < 7 * 60 + 30 {
        let abroad = local_minute != now;
        let label = if abroad {
            format!("Late night in {} ({})", their_nation, agenda::clock(local_minute))
        } else {
            "Late at night".into()
        };
        let agent_ok = matches!(who, Who::Agent(_));
        return Availability {
            state: AvailabilityState::Sleeping,
            label,
            dislikes_calls_now: !agent_ok,
            call_penalty: if agent_ok { 10 } else { 38 },
            warning: Some(if agent_ok {
                "It's late — agents may still answer for real business, otherwise drop a KickChat.".into()
            } else {
                "It's late at night — calling now will likely be missed or irritate them. Try KickChat.".into()
            }),
        };
    }

    // Check actual live whereabouts from the world simulation.
    let wb = match cache {
        Some(c) => whereabouts::whereabouts_cached(world, career, who, now, c),
        None => whereabouts::whereabouts(world, career, who, now),
    };
    if let Some(wb) = wb {
        let doing = wb.doing.clone();
        let lower = doing.to_lowercase();
        if lower.contains("training") || lower.contains("pitch") || lower.contains("recovery") || lower.contains("session") || lower.contains("drill") {
            return Availability {
                state: AvailabilityState::InTraining,
                label: doing,
                dislikes_calls_now: true,
                call_penalty: 34,
                warning: Some("In training — dislikes being disturbed by calls. Meet at the training ground or message later.".into()),
            };
        }
        if lower.contains("match") || lower.contains("warm") || lower.contains("tactics") || lower.contains("dressing") || lower.contains("stadium") {
            return Availability {
                state: AvailabilityState::MatchPrep,
                label: doing,
                dislikes_calls_now: true,
                call_penalty: 30,
                warning: Some("Focused on matchday preparation — poor time for a phone call.".into()),
            };
        }
        if lower.contains("town") || lower.contains("night") || lower.contains("social") || lower.contains("dinner") || lower.contains("family") || lower.contains("charity") || lower.contains("leisure") || lower.contains("home") && now >= 19 * 60 {
            return Availability {
                state: AvailabilityState::Social,
                label: doing,
                dislikes_calls_now: true,
                call_penalty: 24,
                warning: Some("Personal / social time — dislikes unexpected calls. Use KickChat unless truly urgent.".into()),
            };
        }
        if lower.contains("meeting") || lower.contains("board") || lower.contains("press") || lower.contains("interview") || lower.contains("scouting") {
            return Availability {
                state: AvailabilityState::Busy,
                label: doing,
                dislikes_calls_now: true,
                call_penalty: 18,
                warning: Some("Currently busy — may not pick up right away.".into()),
            };
        }
        return Availability {
            state: AvailabilityState::Available,
            label: doing,
            dislikes_calls_now: false,
            call_penalty: (-contact_personality_call_tolerance(world, who)).max(0),
            warning: None,
        };
    }

    // External contacts without local club whereabouts: estimate from local clock & role.
    if (9 * 60 + 30..=12 * 60 + 30).contains(&local_minute) && matches!(who, Who::Player(_) | Who::Staff(_)) {
        return Availability {
            state: AvailabilityState::InTraining,
            label: "Likely in training".into(),
            dislikes_calls_now: true,
            call_penalty: 26,
            warning: Some("Likely on the training pitch right now — better to send a KickChat or call in the afternoon.".into()),
        };
    }
    if local_minute >= 19 * 60 + 30 && !matches!(who, Who::Agent(_) | Who::Journalist(_)) {
        return Availability {
            state: AvailabilityState::Social,
            label: "Evening / personal time".into(),
            dislikes_calls_now: true,
            call_penalty: 20,
            warning: Some("Evening personal time — may prefer a KickChat over a phone call.".into()),
        };
    }

    let tol = contact_personality_call_tolerance(world, who);
    Availability {
        state: AvailabilityState::Available,
        label: "Available".into(),
        dislikes_calls_now: tol <= -8,
        call_penalty: (-tol).max(0),
        warning: (tol <= -8).then(|| "Prefers planned talks or KickChat over surprise calls.".into()),
    }
}

/// The words of a message, lower case, split on anything that is not a
/// letter, digit or apostrophe ("That's fine!" -> ["that's", "fine"]).
fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).filter(|w| !w.is_empty()).map(|w| w.replace('’', "'")).collect()
}

/// Whether the words hold any of `cues`, matched as whole words: a cue of
/// several words matches them in a row, and a cue ending in `*` matches any
/// word starting with it ("tactic*" matches "tactics" and "tactical").
fn says(words: &[String], cues: &[&str]) -> bool {
    cues.iter().any(|cue| {
        let parts: Vec<&str> = cue.split(' ').collect();
        if parts.len() > words.len() {
            return false;
        }
        words.windows(parts.len()).any(|win| {
            win.iter().zip(&parts).all(|(w, c)| match c.strip_suffix('*') {
                Some(stem) => w.starts_with(stem),
                None => w == c,
            })
        })
    })
}

const PRAISE: &[&str] = &[
    "well done",
    "congrats",
    "congratulations",
    "congratulate*",
    "happy birthday",
    "brilliant",
    "great job",
    "good job",
    "great game",
    "great match",
    "great performance",
    "great goal",
    "proud",
    "superb",
    "fantastic",
    "amazing",
    "outstanding",
    "impressed",
    "impressive",
    "top drawer",
    "magnificent",
    "class",
    "excellent",
    "man of the match",
    "player of the match",
    "keep it up",
    "keep going",
];
const CRITICISM: &[&str] = &[
    "poor",
    "bad",
    "awful",
    "terrible",
    "sloppy",
    "lazy",
    "not good enough",
    "disappointed",
    "disappointing",
    "unacceptable",
    "embarrassing",
    "shocking",
    "rubbish",
    "useless",
];

/// A message that praises and does not also criticise.
fn praising(words: &[String]) -> bool {
    says(words, PRAISE) && !says(words, CRITICISM)
}

/// Whether a subject is considered serious enough that many NPCs insist on face-to-face.
pub fn is_serious_subject(subject: Subject, text: &str) -> bool {
    if matches!(subject, Subject::Discipline | Subject::Contract | Subject::Tactics | Subject::Performance) {
        return true;
    }
    let words = words_of(text);
    // Praise is never a matter for the office ("congrats on the armband").
    if subject == Subject::Celebration || praising(&words) {
        return false;
    }
    const SERIOUS_WORDS: &[&str] = &[
        "fined",
        "a fine",
        "fine you",
        "discipline*",
        "disciplinary",
        "unacceptable",
        "dropped",
        "benched",
        "bench",
        "transfer list",
        "sell you",
        "selling you",
        "new contract",
        "wage",
        "wages",
        "salary",
        "captain",
        "captaincy",
        "armband",
        "sacked",
        "ultimatum",
        "resign",
        "resignation",
        "termination",
    ];
    says(&words, SERIOUS_WORDS)
}

fn infer_subject(explicit: Option<Subject>, text: &str) -> Subject {
    if let Some(s) = explicit {
        return s;
    }
    let w = words_of(text);
    let w = &w[..];
    if says(
        w,
        &[
            "fined",
            "fining",
            "a fine",
            "fine you",
            "discipline*",
            "disciplinary",
            "unacceptable",
            "lateness",
            "late again",
            "was late",
            "were late",
            "turned up late",
            "be late",
            "being late",
        ],
    ) {
        Subject::Discipline
    } else if says(w, &["contract*", "wage", "wages", "salary", "deal", "renewal", "renew", "extension"]) {
        Subject::Contract
    } else if says(w, &["transfer*", "sign", "signing", "signings", "signed", "bid", "bids", "move", "sell", "selling", "sold", "loan"]) {
        Subject::Transfer
    } else if praising(w) {
        // "Great match today!" is praise, not a talk about his form.
        Subject::Celebration
    } else if says(w, &["tactic*", "formation*", "press", "pressing", "shape", "set piece*", "set-piece*", "game plan", "gameplan"]) {
        Subject::Tactics
    } else if says(w, &["train", "training", "trained", "session*", "drill*"]) {
        Subject::Training
    } else if says(w, &["scout*", "report", "reports", "watch", "watched", "watching"]) {
        Subject::Scouting
    } else if says(w, &["bench", "benched", "dropped", "performance*", "form", "match", "game"]) {
        Subject::Performance
    } else if says(
        w,
        &["day off", "days off", "time off", "holiday*", "rest day", "a rest", "some rest", "leave of absence", "compassionate leave", "annual leave"],
    ) {
        Subject::Leave
    } else if says(w, &["injury", "injured", "recover*", "okay", "ok", "family", "how are you", "how're you", "feeling", "alright"]) {
        Subject::Welfare
    } else {
        Subject::General
    }
}

/// Whether the user currently has `who` saved in their phone (or they are at the user's club).
pub fn has_contact(world: &World, career: &Career, who: Who) -> bool {
    if who == Who::User {
        return true;
    }
    if career.talk.phone.contacts.contains_key(&who.key()) {
        return true;
    }
    // Current club members and their agents are always reachable.
    if club_of(world, career, who) == Some(career.club_id) {
        return true;
    }
    if let Who::Agent(aid) = who {
        if world.squad(career.club_id).any(|p| p.agent_id == Some(aid)) {
            return true;
        }
    }
    if let Who::Guardian(pid) = who {
        if world.player(pid).is_some_and(|p| p.club_id == Some(career.club_id)) {
            return true;
        }
    }
    false
}

/// Ensures the phone contacts book and 3 core auto-managed KickChat groups are initialized and in sync.
pub fn ensure_initialized(world: &World, career: &mut Career) {
    let today = career.date;
    let club = career.club_id;

    // 1. Always sync current club members into Contacts.
    if !career.seat.owner {
        if let Some(o) = world.club(club).map(|c| c.owner_id) {
            upsert_contact(career, Who::Owner(o), ContactSource::Club, None, vec![], "Club owner / Chairman".into(), None, 10, today);
        }
    }
    for s in world.club_board(club) {
        upsert_contact(career, Who::Staff(s.id), ContactSource::Club, None, vec![], "Club board".into(), None, 8, today);
    }
    for s in world.club_staff(club) {
        upsert_contact(career, Who::Staff(s.id), ContactSource::Club, None, vec![], "Club staff".into(), None, 12, today);
    }
    let mut squad: Vec<&crate::model::Player> = world.squad(club).collect();
    squad.sort_by_key(|p| std::cmp::Reverse(p.ability));
    for p in &squad {
        upsert_contact(career, Who::Player(p.id), ContactSource::Club, None, vec![], "First-team squad".into(), None, 10, today);
        if let (Some(aid), None) = (p.agent_id, &p.loan) {
            upsert_contact(
                career,
                Who::Agent(aid),
                ContactSource::Club,
                None,
                vec![],
                format!("Agent for {}", p.person.display_name()),
                Some(p.id),
                6,
                today,
            );
        }
        if p.person.birth_date.age_on(today) <= 19 {
            upsert_contact(
                career,
                Who::Guardian(p.id),
                ContactSource::Club,
                None,
                vec![],
                format!("Parent / guardian of {}", p.person.display_name()),
                Some(p.id),
                8,
                today,
            );
        }
    }
    // Active transfer deal agents.
    let deal_agents: Vec<(Id, Id)> = career
        .market
        .deals
        .iter()
        .filter(|d| d.to == club && d.open())
        .filter_map(|d| world.player(d.player_id).and_then(|p| p.agent_id).map(|a| (a, d.player_id)))
        .collect();
    for (aid, pid) in deal_agents {
        let pname = world.player(pid).map(|p| p.person.display_name()).unwrap_or_else(|| "Target".into());
        upsert_contact(career, Who::Agent(aid), ContactSource::CareerHistory, None, vec![], format!("Transfer talks ({pname})"), Some(pid), 8, today);
    }

    // 2. First-time bootstrap: Personal roots (home country / birthplace) + beat journalists + 3 core groups!
    if !career.talk.phone.bootstrapped {
        career.talk.phone.bootstrapped = true;
        seed_personal_roots(world, career);
        seed_core_groups(world, career);
    } else {
        sync_core_group_members(world, career);
    }
}

fn upsert_contact(
    career: &mut Career,
    who: Who,
    source: ContactSource,
    referred_by: Option<Who>,
    chain: Vec<Who>,
    note: String,
    represents: Option<Id>,
    warmth: i8,
    saved_on: Date,
) {
    let key = who.key();
    career.talk.phone.contacts.entry(key).or_insert_with(|| ContactEntry {
        who,
        source,
        referred_by,
        chain,
        note,
        saved_on,
        represents,
        warmth,
    });
}

/// Seeds realistic external contacts from the manager's home country, birthplace, and career background!
fn seed_personal_roots(world: &World, career: &mut Career) {
    let today = career.date;
    let club_id = career.club_id;
    let home_nation = {
        if !career.profile.nationality.trim().is_empty() {
            career.profile.nationality.clone()
        } else if !career.profile.birth_country.trim().is_empty() {
            career.profile.birth_country.clone()
        } else {
            world.club(club_id).map(|c| c.nation.clone()).unwrap_or_else(|| "England".into())
        }
    };
    let birth_city = career.profile.birth_city.trim().to_string();
    let home_label = if !birth_city.is_empty() {
        format!("{birth_city} / {home_nation}")
    } else {
        home_nation.clone()
    };

    let bg = career.profile.background;
    let extra_ex_pro = matches!(bg, crate::career::profile::Background::ExPro);
    let extra_coach = matches!(bg, crate::career::profile::Background::Coach);

    // Beat journalists covering the club.
    for jid in whereabouts::club_press_pack(world, career).into_iter().take(2) {
        upsert_contact(career, Who::Journalist(jid), ContactSource::Club, None, vec![], "Club beat reporter".into(), None, 6, today);
    }

    // External staff (coaches / scouts / directors) from home country.
    let mut home_staff: Vec<&crate::model::Staff> = world
        .staff
        .iter()
        .filter(|s| s.club_id != Some(club_id) && s.person.nationality.eq_ignore_ascii_case(&home_nation))
        .collect();
    home_staff.sort_by_key(|s| hash_str(&format!("{}-root-staff-{}", career.seed, s.id)));
    let staff_count = if extra_coach { 4 } else { 2 };
    for s in home_staff.into_iter().take(staff_count) {
        let note = if extra_coach {
            format!("Coaching badges classmate ({home_label})")
        } else {
            format!("Football contact from {home_label}")
        };
        upsert_contact(career, Who::Staff(s.id), ContactSource::PersonalRoots, None, vec![], note, None, 15, today);
    }

    // External players from home country (former teammates / hometown lads).
    let mut home_players: Vec<&crate::model::Player> = world
        .players
        .iter()
        .filter(|p| p.club_id != Some(club_id) && p.person.nationality.eq_ignore_ascii_case(&home_nation) && p.person.birth_date.age_on(today) >= 22)
        .collect();
    home_players.sort_by_key(|p| hash_str(&format!("{}-root-player-{}", career.seed, p.id)));
    let player_count = if extra_ex_pro { 4 } else { 2 };
    for p in home_players.into_iter().take(player_count) {
        let note = if extra_ex_pro {
            format!("Former teammate ({home_label})")
        } else {
            format!("Acquaintance from {home_label}")
        };
        upsert_contact(career, Who::Player(p.id), ContactSource::PersonalRoots, None, vec![], note, None, 14, today);
    }

    // External agents from home country (or same region if few match exact nation).
    let mut home_agents: Vec<&crate::model::Agent> = world
        .agents
        .iter()
        .filter(|a| {
            !career.talk.phone.contacts.contains_key(&Who::Agent(a.id).key())
                && (a.person.nationality.eq_ignore_ascii_case(&home_nation) || region_of(&a.person.nationality) == region_of(&home_nation))
        })
        .collect();
    home_agents.sort_by_key(|a| {
        let exact = if a.person.nationality.eq_ignore_ascii_case(&home_nation) { 0u64 } else { 1u64 };
        (exact, hash_str(&format!("{}-root-agent-{}", career.seed, a.id)))
    });
    for a in home_agents.into_iter().take(2) {
        let note = if a.person.nationality.eq_ignore_ascii_case(&home_nation) {
            format!("Agent from {home_label}")
        } else {
            format!("Regional agent contact ({})", a.person.nationality)
        };
        upsert_contact(career, Who::Agent(a.id), ContactSource::PersonalRoots, None, vec![], note, None, 12, today);
    }

    // Home country journalist.
    let mut home_journos: Vec<&crate::model::Journalist> = world
        .journalists
        .iter()
        .filter(|j| !career.talk.phone.contacts.contains_key(&Who::Journalist(j.id).key()) && j.person.nationality.eq_ignore_ascii_case(&home_nation))
        .collect();
    home_journos.sort_by_key(|j| hash_str(&format!("{}-root-journo-{}", career.seed, j.id)));
    if let Some(j) = home_journos.first() {
        upsert_contact(
            career,
            Who::Journalist(j.id),
            ContactSource::PersonalRoots,
            None,
            vec![],
            format!("Journalist from {home_label}"),
            None,
            10,
            today,
        );
    }
}

fn core_group_members(world: &World, career: &Career, code: CoreGroupCode) -> Vec<Who> {
    let club = career.club_id;
    match code {
        CoreGroupCode::CoachingStaff => world
            .club_staff(club)
            .filter(|s| {
                matches!(
                    s.role,
                    StaffRole::AssistantManager
                        | StaffRole::Coach
                        | StaffRole::GoalkeepingCoach
                        | StaffRole::FitnessCoach
                        | StaffRole::Physio
                        | StaffRole::HeadPhysio
                        | StaffRole::Analyst
                        | StaffRole::HeadPerformanceAnalyst
                        | StaffRole::HeadOfYouthDevelopment
                )
            })
            .map(|s| Who::Staff(s.id))
            .collect(),
        CoreGroupCode::TransferRoom => {
            let mut m = Vec::new();
            if !career.seat.owner {
                if let Some(o) = world.club(club).map(|c| c.owner_id) {
                    m.push(Who::Owner(o));
                }
            }
            for s in world.club_staff(club) {
                if matches!(
                    s.role,
                    StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector | StaffRole::ChiefScout | StaffRole::Scout | StaffRole::AssistantManager
                ) {
                    m.push(Who::Staff(s.id));
                }
            }
            for s in world.club_board(club) {
                if !m.contains(&Who::Staff(s.id)) {
                    m.push(Who::Staff(s.id));
                }
            }
            m.truncate(8);
            m
        }
        CoreGroupCode::FirstTeam => {
            let mut squad: Vec<&crate::model::Player> = world.squad(club).collect();
            squad.sort_by_key(|p| std::cmp::Reverse(p.ability));
            squad.into_iter().take(16).map(|p| Who::Player(p.id)).collect()
        }
    }
}

fn seed_core_groups(world: &World, career: &mut Career) {
    let today = career.date;
    let now = whereabouts::current_minute(career);
    let club_name = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_else(|| "Club".into());

    let specs = [
        (
            CoreGroupCode::CoachingStaff,
            "Coaching Staff".to_string(),
            "Daily training, fitness updates & match prep".to_string(),
            "Morning boss — coaching group is all set here for quick updates between sessions.",
        ),
        (
            CoreGroupCode::TransferRoom,
            format!("{club_name} Recruitment"),
            "Scouting leads, targets & transfer room".to_string(),
            "Transfer room group is live. Drop any targets or agent leads in here whenever you need us.",
        ),
        (
            CoreGroupCode::FirstTeam,
            format!("{club_name} First Team"),
            "Squad announcements & dressing room".to_string(),
            "Lads, gaffer's in the group now — keep it tidy!",
        ),
    ];

    for (code, title, topic, opener) in specs {
        let id = core_group_id(code);
        if career.talk.phone.threads.iter().any(|t| t.id == id) {
            continue;
        }
        let members = core_group_members(world, career, code);
        let mut messages = Vec::new();
        if let Some(&first) = members.first() {
            let mid = next_msg_id(&mut career.talk.phone);
            messages.push(KickMessage {
                id: mid,
                from: first,
                from_name: name(world, career, first),
                date: today,
                minute: now,
                text: opener.into(),
                status: MsgStatus::Delivered,
                subject: Some(Subject::General),
                contact_card: None,
                suggest_meeting: None,
                system: false,
            });
        }
        career.talk.phone.threads.push(KickChatThread {
            id,
            kind: ThreadKind::CoreGroup { code },
            title,
            topic,
            members,
            messages,
            unread: 0,
            muted: false,
            last_date: today,
            last_minute: now,
        });
    }
}

fn sync_core_group_members(world: &World, career: &mut Career) {
    for code in [CoreGroupCode::CoachingStaff, CoreGroupCode::TransferRoom, CoreGroupCode::FirstTeam] {
        let id = core_group_id(code);
        let members = core_group_members(world, career, code);
        if let Some(t) = career.talk.phone.threads.iter_mut().find(|t| t.id == id) {
            t.members = members;
        }
    }
}

fn ensure_dm_thread<'a>(world: &World, career: &'a mut Career, who: Who) -> &'a mut KickChatThread {
    let id = dm_thread_id(who);
    if !career.talk.phone.threads.iter().any(|t| t.id == id) {
        let title = name(world, career, who);
        let topic = role_text(world, career, who);
        let today = career.date;
        let now = whereabouts::current_minute(career);
        career.talk.phone.threads.push(KickChatThread {
            id: id.clone(),
            kind: ThreadKind::Direct { who },
            title,
            topic,
            members: vec![who],
            messages: Vec::new(),
            unread: 0,
            muted: false,
            last_date: today,
            last_minute: now,
        });
    }
    career.talk.phone.threads.iter_mut().find(|t| t.id == id).expect("just inserted")
}

fn push_msg(thread: &mut KickChatThread, msg: KickMessage, is_unread: bool) {
    thread.last_date = msg.date;
    thread.last_minute = msg.minute;
    if is_unread && !thread.muted {
        thread.unread = thread.unread.saturating_add(1);
    }
    thread.messages.push(msg);
    if thread.messages.len() > KEEP_MESSAGES_PER_THREAD {
        let drain = thread.messages.len() - KEEP_MESSAGES_PER_THREAD;
        thread.messages.drain(0..drain);
    }
}

/// Pushes an in-world KickChat heads-up from the assistant manager (or senior club staff)
/// when a significant VIP (such as the club owner or visiting board member) arrives on site.
/// Returns `(sender_label, messenger_who)` so the UI can jump directly into the KickChat DM.
pub fn push_vip_arrival_message(
    world: &World,
    career: &mut Career,
    vip_who: Who,
    vip_name: &str,
    vip_role: &str,
    place: agenda::Place,
    doing: &str,
    minute: u16,
    same_place: bool,
) -> (String, Who) {
    ensure_initialized(world, career);
    let club = career.club_id;
    let messenger = world
        .club_staff(club)
        .find(|s| s.role == StaffRole::AssistantManager)
        .or_else(|| world.club_staff(club).find(|s| s.role == StaffRole::DirectorOfFootball))
        .or_else(|| world.club_board(club).find(|s| s.role == StaffRole::ChiefExecutive))
        .or_else(|| world.club_staff(club).next())
        .map(|s| Who::Staff(s.id))
        .unwrap_or(vip_who);

    let sender_name = name(world, career, messenger);
    let sender_role = role_text(world, career, messenger);
    let doing_clause = if doing.trim().is_empty() {
        String::new()
    } else {
        format!(" — {}", doing.trim().to_lowercase())
    };
    let text = if messenger == vip_who {
        format!(
            "Just arrived {}{}. Drop by if you have a minute.",
            place.at_phrase(),
            doing_clause
        )
    } else if same_place {
        format!(
            "Heads up boss — {vip_name} ({vip_role}) just arrived {}{}. Thought you should know straight away.",
            place.at_phrase(),
            doing_clause
        )
    } else {
        format!(
            "Heads up boss — {vip_name} ({vip_role}) just turned up {}{}. Might be worth heading over to greet them.",
            place.at_phrase(),
            doing_clause
        )
    };

    let today = career.date;
    let mid = next_msg_id(&mut career.talk.phone);
    let thread = ensure_dm_thread(world, career, messenger);
    push_msg(
        thread,
        KickMessage {
            id: mid,
            from: messenger,
            from_name: sender_name.clone(),
            date: today,
            minute,
            text,
            status: MsgStatus::Delivered,
            subject: Some(Subject::General),
            contact_card: None,
            suggest_meeting: None,
            system: false,
        },
        true,
    );

    let label = if sender_role.is_empty() {
        sender_name
    } else {
        format!("{sender_name} ({sender_role})")
    };
    (label, messenger)
}

/// Maps a `Who` onto a `chat::Kind` so an answered phone call can open the live talk dialog.
pub fn talk_kind_for(world: &World, career: &Career, who: Who) -> Option<super::chat::Kind> {
    match who {
        Who::Player(player) => Some(super::chat::Kind::Player { player }),
        Who::Staff(staff) => Some(super::chat::Kind::Staff { staff }),
        Who::Owner(owner) => Some(super::chat::Kind::Owner { owner }),
        Who::Journalist(_) => Some(super::chat::Kind::Press { fixture: None }),
        Who::Guardian(player) => Some(super::chat::Kind::Guardian { player }),
        Who::Agent(aid) => {
            // Prefer represented player from contact book, then club squad, then any client.
            let pid = career
                .talk
                .phone
                .contacts
                .get(&who.key())
                .and_then(|c| c.represents)
                .or_else(|| world.squad(career.club_id).find(|p| p.agent_id == Some(aid)).map(|p| p.id))
                .or_else(|| world.players.iter().find(|p| p.agent_id == Some(aid)).map(|p| p.id))?;
            Some(super::chat::Kind::Agent { player: pid })
        }
        Who::Referee(_) | Who::User => None,
    }
}

// ------------------------------------------------------------------ phone view

/// Lightweight phone FAB / notification summary (no contacts or thread rendering).
#[derive(Debug, Clone, Serialize)]
pub struct PhoneBadge {
    pub clock: String,
    pub silent: bool,
    pub unread_kickchat: u32,
    pub unread_calls: u32,
    pub pending_invites: u32,
    pub unread_news: u32,
    pub incoming_call: Option<IncomingCall>,
}

/// Fast read-only unread & incoming-call summary for the closed Phone FAB.
pub fn badge(career: &Career) -> PhoneBadge {
    let now = whereabouts::current_minute(career);
    let unread_kickchat: u32 = career.talk.phone.threads.iter().filter(|t| !t.muted).map(|t| u32::from(t.unread)).sum();
    let unread_calls: u32 = career.talk.phone.calls.iter().filter(|c| c.unread).count() as u32
        + if career.talk.phone.incoming_call.is_some() { 1 } else { 0 };
    let pending_invites: u32 = career.talk.phone.group_invites.iter().filter(|g| g.status == InviteStatus::Pending).count() as u32;
    let unread_news: u32 = crate::career::news::unread_ours(career) as u32;
    PhoneBadge {
        clock: agenda::clock(now),
        silent: career.talk.phone.silent,
        unread_kickchat,
        unread_calls,
        pending_invites,
        unread_news,
        incoming_call: career.talk.phone.incoming_call.clone(),
    }
}

/// True when the phone contacts and core groups have already been bootstrapped.
pub fn is_ready(career: &Career) -> bool {
    career.talk.phone.bootstrapped && !career.talk.phone.contacts.is_empty()
}

pub fn view(world: &World, career: &mut Career) -> PhoneView {
    ensure_initialized(world, career);
    view_read(world, career)
}

/// Read-only phone view using a single shared `WhereaboutsCache` and precomputed
/// `present_here` set so building contacts and threads is O(contacts), not O(contacts * world).
pub fn view_read(world: &World, career: &Career) -> PhoneView {
    let club = career.club_id;
    let now = whereabouts::current_minute(career);
    let wb_cache = whereabouts::WhereaboutsCache::new(world, career, now);
    let agenda_active = agenda::active(career);
    let present_here: std::collections::HashSet<Who> = if agenda_active {
        agenda::present_cached(world, career, &wb_cache).into_iter().collect()
    } else {
        std::collections::HashSet::new()
    };
    let wants_talk_set: std::collections::HashSet<Who> = career
        .talk
        .comms
        .requests
        .iter()
        .filter(|r| r.answered.is_none())
        .map(|r| r.from)
        .collect();

    let mut contacts: Vec<ContactView> = career
        .talk
        .phone
        .contacts
        .values()
        .map(|entry| {
            let who = entry.who;
            let at_club = club_of(world, career, who) == Some(club);
            let category = match entry.source {
                ContactSource::PersonalRoots => "personal",
                ContactSource::Introduced => "external",
                _ => match who {
                    Who::Owner(_) => if at_club { "board" } else { "external" },
                    Who::Staff(sid) => {
                        if wb_cache.club_board_ids.contains(&sid) {
                            "board"
                        } else if at_club {
                            "staff"
                        } else {
                            "external"
                        }
                    }
                    Who::Player(_) => if at_club { "club" } else { "external" },
                    Who::Agent(_) | Who::Guardian(_) => "agents",
                    Who::Journalist(_) => if at_club { "club" } else { "external" },
                    _ => "external",
                },
            };
            let rel = relations::get(world, career, who, Who::User);
            let mood = match who {
                Who::Player(pid) => Some(career.talk.mood(pid)),
                _ => None,
            };
            let can_meet_in_person = if agenda_active {
                present_here.contains(&who)
            } else {
                comms::can_meet(world, career, who).is_ok()
            };
            ContactView {
                who,
                key: who.key(),
                name: name(world, career, who),
                role: role_text(world, career, who),
                club: club_name_of(world, career, who),
                nation: nation_of(world, career, who),
                category,
                source: entry.source,
                note: entry.note.clone(),
                referred_by_name: entry.referred_by.map(|r| name(world, career, r)),
                chain_names: entry.chain.iter().map(|r| name(world, career, *r)).collect(),
                represents: entry.represents,
                trust: rel.trust,
                mood,
                availability: availability_cached(world, career, who, &wb_cache),
                wants_talk: wants_talk_set.contains(&who),
                can_meet_in_person,
            }
        })
        .collect();

    contacts.sort_by(|a, b| a.name.cmp(&b.name));

    let mut threads: Vec<ThreadView> = career
        .talk
        .phone
        .threads
        .iter()
        .map(|t| thread_to_view_cached(world, career, t, Some(&wb_cache)))
        .collect();
    threads.sort_by(|a, b| (b.last_date, b.last_minute, b.unread).cmp(&(a.last_date, a.last_minute, a.unread)));

    let summary = badge(career);

    PhoneView {
        date: career.date,
        minute: now,
        clock: summary.clock,
        place: agenda::place(career).title().into(),
        silent: summary.silent,
        unread_kickchat: summary.unread_kickchat,
        unread_calls: summary.unread_calls,
        pending_invites: summary.pending_invites,
        unread_news: summary.unread_news,
        contacts,
        threads,
        group_invites: career.talk.phone.group_invites.iter().rev().cloned().collect(),
        calls: career.talk.phone.calls.iter().rev().take(40).cloned().collect(),
        incoming_call: summary.incoming_call,
        pending_lookups: career.talk.phone.pending_lookups.len(),
    }
}

fn thread_to_view(world: &World, career: &Career, t: &KickChatThread) -> ThreadView {
    thread_to_view_cached(world, career, t, None)
}

fn thread_to_view_cached(
    world: &World,
    career: &Career,
    t: &KickChatThread,
    cache: Option<&whereabouts::WhereaboutsCache<'_>>,
) -> ThreadView {
    let availability = match t.kind {
        ThreadKind::Direct { who } => Some(match cache {
            Some(c) => availability_cached(world, career, who, c),
            None => availability(world, career, who),
        }),
        _ => None,
    };
    ThreadView {
        id: t.id.clone(),
        kind: t.kind.clone(),
        title: t.title.clone(),
        topic: t.topic.clone(),
        members: t
            .members
            .iter()
            .map(|&m| ThreadMemberView { who: m, name: name(world, career, m), role: role_text(world, career, m) })
            .collect(),
        messages: t.messages.clone(),
        unread: t.unread,
        muted: t.muted,
        last_date: t.last_date,
        last_minute: t.last_minute,
        availability,
    }
}

pub fn mark_thread_read(career: &mut Career, thread_id: &str) {
    if let Some(t) = career.talk.phone.threads.iter_mut().find(|t| t.id == thread_id) {
        t.unread = 0;
    }
}

pub fn mark_calls_read(career: &mut Career) {
    for c in &mut career.talk.phone.calls {
        c.unread = false;
    }
}

pub fn set_silent(career: &mut Career, silent: bool) {
    career.talk.phone.silent = silent;
}

// ------------------------------------------------------------------ calling

/// Places an outgoing call from the manager's phone, enforcing contact ownership,
/// availability/disturbance etiquette, and serious-matter face-to-face escalation.
pub fn place_call(world: &World, career: &mut Career, who: Who, subject: Subject, urgent: bool) -> Result<CallAttemptResult, String> {
    ensure_initialized(world, career);
    if !has_contact(world, career, who) {
        let who_name = name(world, career, who);
        return Err(format!(
            "You don't have {who_name}'s number. Ask someone in your network on KickChat to get their contact (or their agent/guardian's contact)."
        ));
    }

    let today = career.date;
    let now = whereabouts::current_minute(career);
    let target_name = name(world, career, who);
    let avail = availability(world, career, who);
    let rel = relations::get(world, career, who, Who::User);
    let warmth = career.talk.phone.contacts.get(&who.key()).map(|c| i32::from(c.warmth)).unwrap_or(0);
    let at_club = club_of(world, career, who) == Some(career.club_id);

    // Determine whether they pick up.
    let mut pickup_score = 72 + i32::from(rel.trust) / 2 + warmth - avail.call_penalty;
    if let Who::Player(pid) = who {
        pickup_score += i32::from(career.talk.mood(pid)) / 3;
    }
    if career.talk.comms.requests.iter().any(|r| r.from == who && r.answered.is_none()) {
        pickup_score += 35;
    }
    if urgent {
        pickup_score += 28;
    }
    if !at_club && matches!(who, Who::Player(_)) {
        // Cold-calling an external club's player is much harder to get answered.
        pickup_score -= 22;
    }

    let roll = Rng::new(career.seed ^ hash_str(&format!("call-{}-{}-{}-{}", who.key(), today, now, career.talk.phone.next_call_id))).range_u32(0, 100) as i32;

    // 1. Dislikes being disturbed right now and doesn't answer.
    if roll >= pickup_score {
        let outcome = if avail.dislikes_calls_now { CallOutcome::DeclinedBusy } else { CallOutcome::Missed };
        let (note, quick_text) = match avail.state {
            AvailabilityState::InTraining => (
                format!("{target_name} declined your call ({}). They hate taking calls during training.", avail.label),
                Some("On the pitch right now boss — can't take calls during training. Send me a KickChat or catch me after.".to_string()),
            ),
            AvailabilityState::Social => (
                format!("{target_name} didn't pick up ({}). They prefer not to be disturbed in personal time.", avail.label),
                Some("Out with family / friends right now, sorry I missed your call. Drop me a message on KickChat?".to_string()),
            ),
            AvailabilityState::Sleeping => (
                format!("{target_name} didn't answer ({}). Went straight to voicemail.", avail.label),
                None,
            ),
            AvailabilityState::MatchPrep => (
                format!("{target_name} silenced your call ({}). Focused on the match.", avail.label),
                Some("Focused on match prep right now boss — talk after the game.".to_string()),
            ),
            AvailabilityState::OnLeave => (
                format!("{target_name} ignored your call — they are away on leave."),
                Some("Away on leave at the moment boss, let's speak when I'm back unless it's an emergency.".to_string()),
            ),
            _ => (
                format!("{target_name} did not pick up. Went to voicemail."),
                None,
            ),
        };

        // Calling during training/social/leave without a real emergency slightly annoys them.
        if avail.dislikes_calls_now && !urgent {
            relations::adjust(career, who, Who::User, -2, 0, 0);
        }

        let cid = next_call_id(&mut career.talk.phone);
        let rec = CallRecord {
            id: cid,
            who,
            name: target_name.clone(),
            direction: CallDirection::Outgoing,
            outcome,
            date: today,
            minute: now,
            note: note.clone(),
            conv_id: None,
            urgent,
            unread: false,
        };
        push_call(&mut career.talk.phone, rec.clone());

        // Optional realistic KickChat bounce-back message!
        let mut thread_id = None;
        if let Some(qt) = quick_text {
            let mid = next_msg_id(&mut career.talk.phone);
            let t = ensure_dm_thread(world, career, who);
            thread_id = Some(t.id.clone());
            push_msg(
                t,
                KickMessage {
                    id: mid,
                    from: who,
                    from_name: target_name,
                    date: today,
                    minute: now,
                    text: qt,
                    status: MsgStatus::Delivered,
                    subject: Some(subject),
                    contact_card: None,
                    suggest_meeting: None,
                    system: false,
                },
                false,
            );
        }

        return Ok(CallAttemptResult { outcome, note, record: rec, talk_kind: None, thread_id, suggest_meeting: None });
    }

    // 2. They picked up — check if they were disturbed anyway (false alarm / annoyed).
    let mut disturb_note = String::new();
    if avail.dislikes_calls_now {
        let (truly_urgent, _) = comms::genuinely_urgent(world, career, who, subject);
        if !truly_urgent {
            relations::adjust(career, who, Who::User, -3, -1, 0);
            disturb_note = format!(" ({target_name} sounded irritated at being called during {}.)", avail.label.to_lowercase());
        }
    }

    // 3. Serious-matter face-to-face insistence check (for club players/staff/owners on heavy topics).
    let wants_f2f = at_club
        && matches!(who, Who::Player(_) | Who::Staff(_) | Who::Owner(_))
        && matches!(subject, Subject::Discipline | Subject::Contract | Subject::Tactics)
        && !urgent;
    if wants_f2f {
        let label = format!("Meet {target_name} face to face ({})", subject.label());
        let note = format!(
            "{target_name} picked up briefly but insisted on discussing {} face to face rather than over the phone.{disturb_note}",
            subject.label().to_lowercase()
        );
        let suggestion = MeetingSuggestion { who, subject, label: label.clone(), booked: false };
        let cid = next_call_id(&mut career.talk.phone);
        let rec = CallRecord {
            id: cid,
            who,
            name: target_name.clone(),
            direction: CallDirection::Outgoing,
            outcome: CallOutcome::WantsFaceToFace,
            date: today,
            minute: now,
            note: note.clone(),
            conv_id: None,
            urgent,
            unread: false,
        };
        push_call(&mut career.talk.phone, rec.clone());

        // Drop a short KickChat confirmation with a 1-tap Book Face-to-Face button.
        let mid = next_msg_id(&mut career.talk.phone);
        let t = ensure_dm_thread(world, career, who);
        let tid = t.id.clone();
        push_msg(
            t,
            KickMessage {
                id: mid,
                from: who,
                from_name: target_name,
                date: today,
                minute: now,
                text: format!(
                    "Boss, I don't want to talk about {} over the phone. Let's sit down face to face when we're at the club.",
                    subject.label().to_lowercase()
                ),
                status: MsgStatus::Delivered,
                subject: Some(subject),
                contact_card: None,
                suggest_meeting: Some(suggestion.clone()),
                system: false,
            },
            false,
        );
        return Ok(CallAttemptResult {
            outcome: CallOutcome::WantsFaceToFace,
            note,
            record: rec,
            talk_kind: None,
            thread_id: Some(tid),
            suggest_meeting: Some(suggestion),
        });
    }

    // 4. Connected!
    let cid = next_call_id(&mut career.talk.phone);
    let note = format!("Connected call with {target_name} ({}).{disturb_note}", subject.label());
    let rec = CallRecord {
        id: cid,
        who,
        name: target_name,
        direction: CallDirection::Outgoing,
        outcome: CallOutcome::Answered,
        date: today,
        minute: now,
        note: note.clone(),
        conv_id: None,
        urgent,
        unread: false,
    };
    push_call(&mut career.talk.phone, rec.clone());

    Ok(CallAttemptResult {
        outcome: CallOutcome::Answered,
        note,
        record: rec,
        talk_kind: talk_kind_for(world, career, who),
        thread_id: None,
        suggest_meeting: None,
    })
}

pub fn answer_incoming_call(world: &World, career: &mut Career) -> Result<CallAttemptResult, String> {
    let inc = career.talk.phone.incoming_call.take().ok_or_else(|| "No incoming call is ringing.".to_string())?;
    let cid = next_call_id(&mut career.talk.phone);
    let note = format!("Answered incoming call from {}: {}", inc.name, inc.reason);
    let rec = CallRecord {
        id: cid,
        who: inc.who,
        name: inc.name.clone(),
        direction: CallDirection::Incoming,
        outcome: CallOutcome::Answered,
        date: career.date,
        minute: whereabouts::current_minute(career),
        note: note.clone(),
        conv_id: None,
        urgent: inc.urgent,
        unread: false,
    };
    push_call(&mut career.talk.phone, rec.clone());
    Ok(CallAttemptResult {
        outcome: CallOutcome::Answered,
        note,
        record: rec,
        talk_kind: talk_kind_for(world, career, inc.who),
        thread_id: None,
        suggest_meeting: None,
    })
}

pub fn decline_incoming_call(world: &World, career: &mut Career, quick_text: Option<String>) -> Result<CallRecord, String> {
    let inc = career.talk.phone.incoming_call.take().ok_or_else(|| "No incoming call is ringing.".to_string())?;
    let today = career.date;
    let now = whereabouts::current_minute(career);
    let cid = next_call_id(&mut career.talk.phone);
    let note = if quick_text.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        format!("Declined call from {} and sent a quick KickChat.", inc.name)
    } else {
        format!("Declined incoming call from {} ({}).", inc.name, inc.reason)
    };
    if inc.urgent && quick_text.is_none() {
        relations::adjust(career, inc.who, Who::User, -3, -1, 0);
    }
    let rec = CallRecord {
        id: cid,
        who: inc.who,
        name: inc.name.clone(),
        direction: CallDirection::Incoming,
        outcome: CallOutcome::DeclinedByUser,
        date: today,
        minute: now,
        note,
        conv_id: None,
        urgent: inc.urgent,
        unread: false,
    };
    push_call(&mut career.talk.phone, rec.clone());

    if let Some(qt) = quick_text.filter(|s| !s.trim().is_empty()) {
        let mid1 = next_msg_id(&mut career.talk.phone);
        let mid2 = next_msg_id(&mut career.talk.phone);
        let t = ensure_dm_thread(world, career, inc.who);
        push_msg(
            t,
            KickMessage {
                id: mid1,
                from: Who::User,
                from_name: "You".into(),
                date: today,
                minute: now,
                text: qt,
                status: MsgStatus::Seen,
                subject: Some(inc.subject),
                contact_card: None,
                suggest_meeting: None,
                system: false,
            },
            false,
        );
        push_msg(
            t,
            KickMessage {
                id: mid2,
                from: inc.who,
                from_name: inc.name,
                date: today,
                minute: now,
                text: format!("No worries — it was about {}. Catch me when you have a minute.", inc.reason.to_lowercase()),
                status: MsgStatus::Delivered,
                subject: Some(inc.subject),
                contact_card: None,
                suggest_meeting: None,
                system: false,
            },
            true,
        );
    }
    Ok(rec)
}

fn push_call(phone: &mut Phone, rec: CallRecord) {
    phone.calls.push(rec);
    if phone.calls.len() > KEEP_CALLS {
        let drain = phone.calls.len() - KEEP_CALLS;
        phone.calls.drain(0..drain);
    }
}

// ------------------------------------------------------------------ KickChat

/// Sends a message to a KickChat DM or Group thread.
pub fn send_kickchat(
    world: &World,
    career: &mut Career,
    thread_id: &str,
    text: &str,
    explicit_subject: Option<Subject>,
) -> Result<SendKickChatResult, String> {
    ensure_initialized(world, career);
    let clean = text.trim();
    if clean.is_empty() {
        return Err("Type a message first.".into());
    }

    // If the caller passed a `dm:...` thread id that hasn't been created yet, resolve it cleanly.
    if !career.talk.phone.threads.iter().any(|t| t.id == thread_id) {
        if let Some(who) = career.talk.phone.contacts.get(thread_id.strip_prefix("dm:").unwrap_or("")).map(|c| c.who) {
            ensure_dm_thread(world, career, who);
        } else {
            return Err("KickChat thread not found.".into());
        }
    }

    let today = career.date;
    let now = whereabouts::current_minute(career);
    let subject = infer_subject(explicit_subject, clean);
    let serious = is_serious_subject(subject, clean);

    let thread_kind = career
        .talk
        .phone
        .threads
        .iter()
        .find(|t| t.id == thread_id)
        .map(|t| (t.kind.clone(), t.members.clone()))
        .ok_or_else(|| "KickChat thread not found.".to_string())?;

    match thread_kind.0 {
        ThreadKind::Direct { who } => send_dm(world, career, thread_id, who, clean, subject, serious, today, now),
        _ => send_group(world, career, thread_id, &thread_kind.1, clean, subject, today, now),
    }
}

/// Starts or opens a DM thread with a saved contact.
pub fn open_dm(world: &World, career: &mut Career, who: Who) -> Result<ThreadView, String> {
    ensure_initialized(world, career);
    if !has_contact(world, career, who) {
        let n = name(world, career, who);
        return Err(format!("You don't have {n}'s KickChat contact yet. Ask someone in your network first."));
    }
    let id = {
        let t = ensure_dm_thread(world, career, who);
        t.unread = 0;
        t.id.clone()
    };
    let t = career.talk.phone.threads.iter().find(|t| t.id == id).expect("exists");
    Ok(thread_to_view(world, career, t))
}

#[allow(clippy::too_many_arguments)]
fn send_dm(
    world: &World,
    career: &mut Career,
    thread_id: &str,
    who: Who,
    clean: &str,
    subject: Subject,
    serious: bool,
    today: Date,
    now: u16,
) -> Result<SendKickChatResult, String> {
    if !has_contact(world, career, who) {
        return Err(format!("You don't have {}'s contact saved.", name(world, career, who)));
    }

    let target_name = name(world, career, who);
    let rel = relations::get(world, career, who, Who::User);
    let avail = availability(world, career, who);
    let at_club = club_of(world, career, who) == Some(career.club_id);
    let warmth = career.talk.phone.contacts.get(&who.key()).map(|c| i32::from(c.warmth)).unwrap_or(0);
    let mood = match who {
        Who::Player(pid) => i32::from(career.talk.mood(pid)),
        _ => 10,
    };

    // Fit impact is deliberately much smaller on KickChat than Face-to-Face.
    let fit = comms::fit(world, career, who, Method::KickChat, subject);

    // 1. Check whether the message gets IGNORED / SEEN ONLY!
    let mut reply_score: i32 = 76 + i32::from(rel.trust) / 2 + mood / 4 + warmth;
    if matches!(avail.state, AvailabilityState::InTraining | AvailabilityState::Sleeping | AvailabilityState::MatchPrep | AvailabilityState::OnLeave) {
        reply_score -= 22;
    }
    if serious && !matches!(who, Who::Agent(_)) {
        reply_score -= 10;
    }
    if !at_club && matches!(who, Who::Player(_)) {
        // Direct-texting a contracted player at another club carries a high ghost/tapping-up risk!
        reply_score -= 28;
    }
    if rel.trust <= -25 {
        reply_score -= 25;
    }

    // Each message rolls on its own: sending the same thing again is a new roll.
    let user_msg_id = next_msg_id(&mut career.talk.phone);
    let roll = Rng::new(career.seed ^ hash_str(&format!("kc-{}-{}-{}-{}-{user_msg_id}", who.key(), today, now, clean.len()))).range_u32(0, 100) as i32;
    let ignored = roll >= reply_score;

    let mut note: Option<String> = None;

    if ignored {
        let status = if roll >= reply_score + 18 && matches!(avail.state, AvailabilityState::Sleeping | AvailabilityState::InTraining) {
            MsgStatus::Delivered
        } else if rel.trust <= -15 || (!at_club && matches!(who, Who::Player(_))) {
            MsgStatus::Ignored
        } else {
            MsgStatus::Seen
        };
        // Tapping-up risk when messaging another club's player directly and getting ghosted.
        if !at_club {
            if let Who::Player(pid) = who {
                if world.player(pid).and_then(|p| p.club_id).is_some() && warmth < 14 {
                    let bump = career.talk.club_fee_adj.entry(pid).or_insert(0);
                    *bump = (*bump + 3).min(15);
                    note = Some(format!(
                        "{target_name} left your message on Seen — reaching out directly to another club's player without their agent can raise eyebrows."
                    ));
                }
            }
        }
        if note.is_none() {
            note = Some(match status {
                MsgStatus::Delivered => format!("Delivered — {target_name} hasn't opened KickChat yet ({}).", avail.label),
                MsgStatus::Ignored => format!("{target_name} read your message and chose not to reply."),
                _ => format!("✓✓ Seen by {target_name} — no reply."),
            });
        }
        let user_msg = KickMessage {
            id: user_msg_id,
            from: Who::User,
            from_name: "You".into(),
            date: today,
            minute: now,
            text: clean.into(),
            status,
            subject: Some(subject),
            contact_card: None,
            suggest_meeting: None,
            system: false,
        };
        let t = ensure_dm_thread(world, career, who);
        push_msg(t, user_msg.clone(), false);
        return Ok(SendKickChatResult { thread_id: thread_id.into(), user_msg, replies: Vec::new(), status, note });
    }

    // 2. They reply! Check if this is a serious matter where they demand face-to-face.
    let mut suggest_meeting = None;
    let reply_text = if serious && at_club && matches!(who, Who::Player(_) | Who::Staff(_) | Who::Owner(_)) {
        suggest_meeting = Some(MeetingSuggestion {
            who,
            subject,
            label: format!("Book face-to-face with {target_name}"),
            booked: false,
        });
        // Small hit if trying to discipline or criticise over text.
        if subject == Subject::Discipline {
            relations::adjust(career, who, Who::User, -2, -1, 0);
            note = Some("Handling discipline over KickChat rubs players the wrong way — face-to-face has far more impact.".into());
        } else {
            note = Some(format!("{target_name} wants to talk about this face to face (impact on KickChat is limited)."));
        }
        match subject {
            Subject::Discipline => "Boss, if there's an issue with my discipline, tell me face to face — not on KickChat. Let's meet at the club.".into(),
            Subject::Contract => "I'd rather not talk contracts over KickChat, gaffer. Let's sit down properly in your office or speak to my agent.".into(),
            Subject::Tactics => "Hard to go through tactics properly over text boss — let's pull up the board at the training ground.".into(),
            _ => "This feels too important for KickChat, boss. Can we sit down face to face when you're at the club?".into(),
        }
    } else {
        // Apply light KickChat impact (much smaller than face-to-face!).
        apply_light_kickchat_effect(world, career, who, subject, clean, fit.factor);
        deterministic_dm_reply(world, career, who, subject, clean, at_club)
    };

    let user_msg = KickMessage {
        id: user_msg_id,
        from: Who::User,
        from_name: "You".into(),
        date: today,
        minute: now,
        text: clean.into(),
        status: MsgStatus::Replied,
        subject: Some(subject),
        contact_card: None,
        suggest_meeting: None,
        system: false,
    };
    let reply_id = next_msg_id(&mut career.talk.phone);
    let reply_msg = KickMessage {
        id: reply_id,
        from: who,
        from_name: target_name,
        date: today,
        minute: now,
        text: reply_text,
        status: MsgStatus::Delivered,
        subject: Some(subject),
        contact_card: None,
        suggest_meeting,
        system: false,
    };
    let t = ensure_dm_thread(world, career, who);
    push_msg(t, user_msg.clone(), false);
    push_msg(t, reply_msg.clone(), false);

    Ok(SendKickChatResult {
        thread_id: thread_id.into(),
        user_msg,
        replies: vec![reply_msg],
        status: MsgStatus::Replied,
        note,
    })
}

fn apply_light_kickchat_effect(world: &World, career: &mut Career, who: Who, subject: Subject, text: &str, fit_factor: f32) {
    let words = words_of(text);
    let warm = !says(&words, CRITICISM)
        && (matches!(subject, Subject::Celebration | Subject::Welfare)
            || says(&words, PRAISE)
            || says(&words, &["great", "thanks", "thank you", "cheers", "proud"]));
    let harsh = says(&words, CRITICISM);

    // Deliberately light (+1/+2 vs face-to-face's larger swings).
    let delta = if warm {
        (2.0 * fit_factor).round().clamp(1.0, 2.0) as i32
    } else if harsh {
        -(3.0 * (1.2 - fit_factor).max(0.5)).round().clamp(1.0, 4.0) as i32
    } else {
        0
    };
    // A text lands once a day: the fifth "well done" in an afternoon is
    // read, not felt (a cap on spamming, not on the reply itself).
    let today = career.date;
    let key = who.key();
    let felt_today = career.talk.phone.felt.get(&key) == Some(&today);
    if delta != 0 && !felt_today {
        career.talk.phone.felt.retain(|_, d| d.days_until(today) < 2);
        career.talk.phone.felt.insert(key, today);
        relations::adjust(career, who, Who::User, delta, if delta > 0 { 1 } else { -1 }, 0);
        if let Who::Player(pid) = who {
            if world.player(pid).and_then(|p| p.club_id) == Some(career.club_id) {
                let m = career.talk.mood(pid);
                career.talk.moods.insert(pid, (i32::from(m) + delta).clamp(-100, 100) as i8);
            }
        }
    }
    comms::note_contact(career, who, Method::KickChat);
}

fn deterministic_dm_reply(world: &World, career: &Career, who: Who, subject: Subject, text: &str, at_club: bool) -> String {
    let lower = text.to_lowercase();
    if lower.contains("meet") || lower.contains("office") || lower.contains("coffee") || lower.contains("tomorrow") {
        return "Sounds good boss — stick it in the diary and I'll be there.".into();
    }
    let asking_recs = lower.contains("recommend") || lower.contains("suggest") || lower.contains("target") || lower.contains("any idea");
    match who {
        Who::Agent(_) => {
            if asking_recs {
                let brief = super::role_brief::build(world, career, who);
                if let Some(client) = brief.facts.iter().find(|l| l.trim_start().starts_with("* ")) {
                    let clean_client = client.trim_start().trim_start_matches("* ").trim();
                    return format!("I've got someone on my books worth a look: {clean_client}. Want me to sound out terms?");
                }
                return "Tell me what position and budget you're working with and I'll check who on my books is available.".into();
            }
            match subject {
                Subject::Transfer | Subject::Contract => {
                    "Got your message. Let's jump on a quick call or meet properly when you're ready to talk concrete numbers.".into()
                }
                _ => "Received — appreciate you staying in touch. Let me know if you're looking for a player or want to talk terms.".into(),
            }
        }
        Who::Guardian(_) => {
            "Thank you for reaching out. His development and wellbeing come first for our family — happy to speak further properly when the time is right.".into()
        }
        Who::Owner(_) => match subject {
            Subject::Transfer | Subject::Contract => "Noted. Bring the full figures to the office when we next meet.".into(),
            _ => "Thanks for the update. Keep me posted on how the squad is shaping up.".into(),
        },
        Who::Journalist(_) => "Interesting — off the record for now? Let me know if you want to give me a proper quote later.".into(),
        Who::Staff(_) => {
            if asking_recs {
                let brief = super::role_brief::build(world, career, who);
                if let Some(first_fact) = brief.facts.first() {
                    return format!("From my side: {}", first_fact.trim_start_matches("- ").trim());
                }
            }
            match subject {
                Subject::Training => "Copy that boss, I'll tweak the drills and we can review on the grass.".into(),
                Subject::Scouting => "On it — I'll pull the latest scouting shortlist together for your desk.".into(),
                _ => "Got it boss, speak soon at the training ground.".into(),
            }
        }
        Who::Player(_) if !at_club => {
            let club = club_name_of(world, career, who);
            if club.is_empty() {
                "Thanks for the message! Always good to hear from you — my agent handles the formal side if anything's brewing.".into()
            } else {
                format!("Appreciate the message — focused on {club} right now, though it's always good to stay in touch.")
            }
        }
        Who::Player(_) => match subject {
            Subject::Celebration => "Thanks boss! Really appreciate that, feeling good right now 🙌".into(),
            Subject::Welfare => "Cheers gaffer, means a lot that you checked in. Feeling better already.".into(),
            Subject::Leave => "Thanks boss, I'll make sure I'm fresh when I'm back — let's confirm at the club.".into(),
            _ => "Got it boss 👍 see you at the training ground.".into(),
        },
        _ => "Message received, thanks.".into(),
    }
}

fn group_member_relevance(world: &World, career: &Career, who: Who, lower_msg: &str) -> i32 {
    let mut score = 0;
    // Direct name match (first or last name) jumps straight to the top!
    let full = name(world, career, who).to_lowercase();
    for part in full.split_whitespace().filter(|p| p.len() >= 3) {
        if lower_msg.contains(part) {
            score += 100;
        }
    }
    // Role-topic match so recruitment questions wake Scouts/DoF, fitness/injury questions wake Physio/Fitness Coach, etc.
    match who {
        Who::Staff(sid) => {
            if let Some(s) = world.staff.iter().find(|x| x.id == sid) {
                match s.role {
                    StaffRole::Scout | StaffRole::ChiefScout | StaffRole::RecruitmentAnalyst => {
                        if ["scout", "shortlist", "recommend", "suggest", "sign", "transfer", "target", "winger", "striker", "midfield", "defender"]
                            .iter()
                            .any(|k| lower_msg.contains(k))
                        {
                            score += 45;
                        }
                    }
                    StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector | StaffRole::LoanManager => {
                        if ["budget", "fee", "deal", "bid", "contract", "loan", "transfer", "sign", "recommend"].iter().any(|k| lower_msg.contains(k)) {
                            score += 40;
                        }
                    }
                    StaffRole::Physio | StaffRole::HeadPhysio => {
                        if ["injur", "physio", "rehab", "fit", "knock", "hamstring", "rest", "medical"].iter().any(|k| lower_msg.contains(k)) {
                            score += 45;
                        }
                    }
                    StaffRole::FitnessCoach | StaffRole::SportsScientist | StaffRole::HeadOfSportsScience => {
                        if ["stamina", "fitness", "tired", "fatigue", "load", "conditioning", "sharp"].iter().any(|k| lower_msg.contains(k)) {
                            score += 45;
                        }
                    }
                    StaffRole::Analyst | StaffRole::HeadPerformanceAnalyst => {
                        if ["data", "stat", "opponent", "video", "clip", "tactic", "analysis", "xg"].iter().any(|k| lower_msg.contains(k)) {
                            score += 45;
                        }
                    }
                    StaffRole::GoalkeepingCoach => {
                        if ["keeper", "gk", "goalkeeper", "save"].iter().any(|k| lower_msg.contains(k)) {
                            score += 45;
                        }
                    }
                    StaffRole::SetPieceCoach => {
                        if ["corner", "free kick", "set piece", "penalty"].iter().any(|k| lower_msg.contains(k)) {
                            score += 45;
                        }
                    }
                    StaffRole::HeadOfYouthDevelopment | StaffRole::YouthCoach => {
                        if ["youth", "academy", "u18", "u21", "kid", "prospect"].iter().any(|k| lower_msg.contains(k)) {
                            score += 45;
                        }
                    }
                    StaffRole::AssistantManager => score += 10,
                    _ => {}
                }
            }
        }
        Who::Agent(_) => {
            if ["client", "agent", "recommend", "available", "fee", "wage", "contract", "deal"].iter().any(|k| lower_msg.contains(k)) {
                score += 40;
            }
        }
        Who::Owner(_) => {
            if ["budget", "board", "money", "finance", "owner", "chairman"].iter().any(|k| lower_msg.contains(k)) {
                score += 35;
            }
        }
        _ => {}
    }
    score
}

/// True for brief acknowledgements ("ok", "thanks", "👍", etc.) that in a real
/// group chat usually get left on Seen or earn at most one quick reaction.
pub fn is_short_ack(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 18 {
        return false;
    }
    let clean: String = trimmed
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || matches!(*c, '👍' | '👌' | '🙏' | '💪' | '✅' | '🔥' | '👏'))
        .collect();
    let norm = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    const ACKS: &[&str] = &[
        "ok",
        "okay",
        "k",
        "kk",
        "cool",
        "nice",
        "great",
        "good",
        "thanks",
        "thank you",
        "thx",
        "ty",
        "cheers",
        "got it",
        "noted",
        "roger",
        "alright",
        "aight",
        "sure",
        "yup",
        "yep",
        "yes",
        "yeah",
        "no",
        "nah",
        "np",
        "sorted",
        "fine",
        "copy",
        "👍",
        "👌",
        "🙏",
        "💪",
        "✅",
        "🔥",
        "👏",
    ];
    ACKS.contains(&norm.as_str())
}

fn send_group(
    world: &World,
    career: &mut Career,
    thread_id: &str,
    members: &[Who],
    clean: &str,
    subject: Subject,
    today: Date,
    now: u16,
) -> Result<SendKickChatResult, String> {
    let user_msg_id = next_msg_id(&mut career.talk.phone);
    let user_msg = KickMessage {
        id: user_msg_id,
        from: Who::User,
        from_name: "You".into(),
        date: today,
        minute: now,
        text: clean.into(),
        status: MsgStatus::Seen,
        subject: Some(subject),
        contact_card: None,
        suggest_meeting: None,
        system: false,
    };

    // Short acknowledgements ("ok", "thanks", "👍") are mostly ✓✓ Seen only, with an occasional 1-person brief ack!
    let lower_msg = clean.to_lowercase();
    let short_ack = is_short_ack(clean);
    let mut respondents: Vec<Who> = members.to_vec();
    respondents.sort_by_key(|m| {
        (
            std::cmp::Reverse(group_member_relevance(world, career, *m, &lower_msg)),
            hash_str(&format!("{}-grp-resp-{}-{}-{}-{}", career.seed, thread_id, m.key(), clean.len(), user_msg_id)),
        )
    });

    let mut replies = Vec::new();
    let max_replies = if short_ack {
        let ack_roll = Rng::new(career.seed ^ hash_str(&format!("grp-ack-{thread_id}-{today}-{now}-{user_msg_id}"))).range_u32(0, 100);
        if ack_roll < 70 { 0 } else { 1.min(respondents.len()) }
    } else if respondents.len() >= 3 {
        2
    } else {
        respondents.len()
    };

    for (idx, who) in respondents.into_iter().take(max_replies).enumerate() {
        let rel = relations::get(world, career, who, Who::User);
        if rel.trust <= -25 {
            continue;
        }
        let rname = name(world, career, who);
        let rtext = if short_ack {
            const SHORT_REPLIES: &[&str] = &["👍", "👌", "👍 Got it boss.", "Cheers boss 👍", "See you on the pitch 👍"];
            let pick = (hash_str(&format!("{}-ack-txt-{}-{}", career.seed, who.key(), user_msg_id)) as usize) % SHORT_REPLIES.len();
            SHORT_REPLIES[pick].to_string()
        } else {
            match (idx, who) {
                (0, Who::Staff(_)) => "Noted boss — we'll get straight on that.".into(),
                (0, Who::Owner(_)) => "Good to see everyone aligned. Keep me updated.".into(),
                (0, Who::Agent(_)) => "Read and noted — message me privately if you want to go into specifics.".into(),
                (0, Who::Player(_)) => "Heard you loud and clear gaffer 💪".into(),
                (_, Who::Staff(_)) => "Agreed, I'll prep my side before tomorrow's session.".into(),
                (_, Who::Player(_)) => "👍 All good boss, see you tomorrow.".into(),
                _ => "Sounds good, thanks for the heads-up.".into(),
            }
        };
        let rid = next_msg_id(&mut career.talk.phone);
        replies.push(KickMessage {
            id: rid,
            from: who,
            from_name: rname,
            date: today,
            minute: now,
            text: rtext,
            status: MsgStatus::Delivered,
            subject: Some(subject),
            contact_card: None,
            suggest_meeting: None,
            system: false,
        });
    }

    let status = if replies.is_empty() { MsgStatus::Seen } else { MsgStatus::Replied };
    let mut final_user_msg = user_msg;
    final_user_msg.status = status;

    if let Some(t) = career.talk.phone.threads.iter_mut().find(|t| t.id == thread_id) {
        push_msg(t, final_user_msg.clone(), false);
        for r in &replies {
            push_msg(t, r.clone(), false);
        }
    }

    let note = if replies.is_empty() {
        Some("✓✓ Seen by the group.".into())
    } else {
        None
    };

    Ok(SendKickChatResult {
        thread_id: thread_id.into(),
        user_msg: final_user_msg,
        replies,
        status,
        note,
    })
}

// ------------------------------------------------------------------ custom groups & invites

/// User creates a custom KickChat group. Each invited NPC can ACCEPT or REJECT!
pub fn create_group(world: &World, career: &mut Career, title: &str, topic: &str, invitees: Vec<Who>) -> Result<CreateGroupResult, String> {
    ensure_initialized(world, career);
    let title = title.trim();
    if title.is_empty() {
        return Err("Give the group a name first.".into());
    }
    let mut unique: Vec<Who> = Vec::new();
    for w in invitees {
        if w != Who::User && !unique.contains(&w) {
            if !has_contact(world, career, w) {
                return Err(format!("You don't have {} in your contacts.", name(world, career, w)));
            }
            unique.push(w);
        }
    }
    if unique.is_empty() {
        return Err("Invite at least one contact to the group.".into());
    }

    let club = career.club_id;
    let has_players = unique.iter().any(|w| matches!(w, Who::Player(_)));
    let has_agents = unique.iter().any(|w| matches!(w, Who::Agent(_)));
    let agent_count = unique.iter().filter(|w| matches!(w, Who::Agent(_))).count();
    let has_journalist = unique.iter().any(|w| matches!(w, Who::Journalist(_)));
    let topic_lower = format!("{} {}", title.to_lowercase(), topic.to_lowercase());

    let mut accepted_members = Vec::new();
    let mut decisions = Vec::new();

    for who in &unique {
        let n = name(world, career, *who);
        let rel = relations::get(world, career, *who, Who::User);
        let at_club = club_of(world, career, *who) == Some(club);
        let mood = match *who {
            Who::Player(pid) => i32::from(career.talk.mood(pid)),
            _ => 10,
        };

        // Situational rejection rules!
        let reject_reason: Option<String> = if rel.trust <= -20 {
            Some("Declined — doesn't trust you enough to join your group right now.".into())
        } else if matches!(*who, Who::Player(_)) && mood <= -35 {
            Some("Declined — currently unhappy and not in the mood for group chats.".into())
        } else if matches!(*who, Who::Owner(_)) && has_players && !topic_lower.contains("board") && !topic_lower.contains("leadership") {
            Some("Declined — the owner prefers not to sit in player group chats.".into())
        } else if matches!(*who, Who::Agent(_)) && agent_count > 1 {
            Some("Declined — agents won't share a group chat with rival agents.".into())
        } else if has_journalist && !matches!(*who, Who::Journalist(_)) && (has_players || matches!(*who, Who::Owner(_) | Who::Staff(_))) {
            Some("Declined — won't join an internal group chat with a journalist in it.".into())
        } else if matches!(*who, Who::Guardian(_)) && unique.len() > 3 {
            Some("Declined — prefers private 1-on-1 messages rather than a big group chat.".into())
        } else if !at_club && matches!(*who, Who::Player(_)) && has_agents {
            Some("Declined — uncomfortable being added to a group with club officials/agents.".into())
        } else {
            // Personality / roll check for edge cases.
            let mut accept_score = 78 + i32::from(rel.trust) / 2 + mood / 4;
            if !at_club {
                accept_score -= 18;
            }
            if matches!(*who, Who::Owner(_)) {
                accept_score -= 12;
            }
            let roll = Rng::new(career.seed ^ hash_str(&format!("grp-inv-{}-{}-{}", title, who.key(), career.date))).range_u32(0, 100) as i32;
            if roll >= accept_score {
                Some("Declined — prefers keeping things 1-on-1 rather than another group chat.".into())
            } else {
                None
            }
        };

        if let Some(reason) = reject_reason {
            decisions.push(InviteeDecision { who: *who, name: n, accepted: false, reason });
        } else {
            accepted_members.push(*who);
            decisions.push(InviteeDecision { who: *who, name: n, accepted: true, reason: "Joined the group.".into() });
        }
    }

    if accepted_members.is_empty() {
        return Ok(CreateGroupResult {
            thread: None,
            decisions,
            summary: "Nobody accepted the group invite — try inviting different contacts or messaging them 1-on-1.".into(),
        });
    }

    let today = career.date;
    let now = whereabouts::current_minute(career);
    let gid = next_group_id(&mut career.talk.phone);
    let tid = format!("grp:{gid}");
    let mut messages = Vec::new();

    let sys_id = next_msg_id(&mut career.talk.phone);
    let joined_names: Vec<String> = decisions.iter().filter(|d| d.accepted).map(|d| d.name.clone()).collect();
    let declined_names: Vec<String> = decisions.iter().filter(|d| !d.accepted).map(|d| format!("{} ({})", d.name, d.reason)).collect();
    let mut sys_text = format!("You created \"{title}\". Joined: {}.", joined_names.join(", "));
    if !declined_names.is_empty() {
        sys_text.push_str(&format!(" Declined: {}.", declined_names.join("; ")));
    }
    messages.push(KickMessage {
        id: sys_id,
        from: Who::User,
        from_name: "KickChat".into(),
        date: today,
        minute: now,
        text: sys_text,
        status: MsgStatus::Delivered,
        subject: None,
        contact_card: None,
        suggest_meeting: None,
        system: true,
    });

    if let Some(&first) = accepted_members.first() {
        let mid = next_msg_id(&mut career.talk.phone);
        messages.push(KickMessage {
            id: mid,
            from: first,
            from_name: name(world, career, first),
            date: today,
            minute: now,
            text: "Thanks for setting this up boss — I'm in.".into(),
            status: MsgStatus::Delivered,
            subject: Some(Subject::General),
            contact_card: None,
            suggest_meeting: None,
            system: false,
        });
    }

    let thread = KickChatThread {
        id: tid.clone(),
        kind: ThreadKind::CustomGroup { creator: Who::User },
        title: title.into(),
        topic: topic.trim().into(),
        members: accepted_members,
        messages,
        unread: 0,
        muted: false,
        last_date: today,
        last_minute: now,
    };
    let tv = thread_to_view(world, career, &thread);
    career.talk.phone.threads.push(thread);

    let accepted_n = decisions.iter().filter(|d| d.accepted).count();
    let rejected_n = decisions.len() - accepted_n;
    let summary = if rejected_n == 0 {
        format!("Created \"{title}\" with {accepted_n} member(s).")
    } else {
        format!("Created \"{title}\": {accepted_n} joined, {rejected_n} declined.")
    };

    Ok(CreateGroupResult { thread: Some(tv), decisions, summary })
}

/// Accept or decline a group chat invite sent by an NPC.
pub fn respond_group_invite(world: &World, career: &mut Career, invite_id: u32, accept: bool) -> Result<Option<ThreadView>, String> {
    ensure_initialized(world, career);
    let idx = career
        .talk
        .phone
        .group_invites
        .iter()
        .position(|g| g.id == invite_id && g.status == InviteStatus::Pending)
        .ok_or_else(|| "Group invite not found or already answered.".to_string())?;

    let inv = career.talk.phone.group_invites[idx].clone();
    career.talk.phone.group_invites[idx].status = if accept { InviteStatus::Accepted } else { InviteStatus::Declined };

    if !accept {
        relations::adjust(career, inv.from, Who::User, -1, 0, 0);
        return Ok(None);
    }

    let today = career.date;
    let now = whereabouts::current_minute(career);
    let gid = next_group_id(&mut career.talk.phone);
    let tid = format!("grp:{gid}");
    let mid = next_msg_id(&mut career.talk.phone);
    let thread = KickChatThread {
        id: tid,
        kind: ThreadKind::NpcGroup { creator: inv.from },
        title: inv.title.clone(),
        topic: inv.topic.clone(),
        members: inv.members.clone(),
        messages: vec![KickMessage {
            id: mid,
            from: inv.from,
            from_name: inv.from_name.clone(),
            date: today,
            minute: now,
            text: format!("Glad you joined, boss! {}", inv.reason),
            status: MsgStatus::Delivered,
            subject: Some(Subject::General),
            contact_card: None,
            suggest_meeting: None,
            system: false,
        }],
        unread: 0,
        muted: false,
        last_date: today,
        last_minute: now,
    };
    relations::adjust(career, inv.from, Who::User, 2, 1, 0);
    let tv = thread_to_view(world, career, &thread);
    career.talk.phone.threads.push(thread);
    Ok(Some(tv))
}

// ------------------------------------------------------------------ multi-hop contact discovery

/// Searches the world for people the user wants to reach, showing whether they already
/// have the contact, who represents them (guardian/agent), and best network bridges to ask.
pub fn search_world_targets(world: &World, career: &mut Career, query: &str) -> Vec<WorldTarget> {
    ensure_initialized(world, career);
    let q = query.trim().to_lowercase();
    if q.len() < 2 {
        return Vec::new();
    }

    let mut out = Vec::new();
    let today = career.date;

    // Players (prioritising wonderkids/external targets as well as exact matches).
    for p in &world.players {
        let pname = p.person.display_name();
        let full = p.person.full_name();
        let club_str = p.club_id.and_then(|cid| world.club(cid)).map(|c| c.name.as_str()).unwrap_or("");
        if pname.to_lowercase().contains(&q)
            || full.to_lowercase().contains(&q)
            || p.person.nationality.to_lowercase().contains(&q)
            || club_str.to_lowercase().contains(&q)
        {
            let who = Who::Player(p.id);
            let age = p.person.birth_date.age_on(today) as u8;
            let guardian = (age <= 19).then(|| {
                let gw = Who::Guardian(p.id);
                (gw, name(world, career, gw), has_contact(world, career, gw))
            });
            let agent = p.agent_id.map(|aid| {
                let aw = Who::Agent(aid);
                (aw, name(world, career, aw), has_contact(world, career, aw))
            });
            let suggested_bridges = suggest_bridges(world, career, who, Some(p.id));
            out.push(WorldTarget {
                who,
                name: pname,
                role: format!("{:?} · {}yo", p.position, age),
                club: club_str.into(),
                nation: p.person.nationality.clone(),
                age: Some(age),
                has_contact: has_contact(world, career, who),
                guardian,
                agent,
                suggested_bridges,
            });
            if out.len() >= 18 {
                break;
            }
        }
    }

    // Agents.
    for a in &world.agents {
        let aname = a.person.full_name();
        if aname.to_lowercase().contains(&q) || a.person.nationality.to_lowercase().contains(&q) {
            let who = Who::Agent(a.id);
            out.push(WorldTarget {
                who,
                name: aname,
                role: role_text(world, career, who),
                club: String::new(),
                nation: a.person.nationality.clone(),
                age: None,
                has_contact: has_contact(world, career, who),
                guardian: None,
                agent: None,
                suggested_bridges: suggest_bridges(world, career, who, None),
            });
            if out.len() >= 24 {
                break;
            }
        }
    }

    // Staff / Managers.
    for s in &world.staff {
        let sname = s.person.full_name();
        if sname.to_lowercase().contains(&q) {
            let who = Who::Staff(s.id);
            out.push(WorldTarget {
                who,
                name: sname,
                role: role_text(world, career, who),
                club: club_name_of(world, career, who),
                nation: s.person.nationality.clone(),
                age: None,
                has_contact: has_contact(world, career, who),
                guardian: None,
                agent: None,
                suggested_bridges: suggest_bridges(world, career, who, None),
            });
            if out.len() >= 28 {
                break;
            }
        }
    }

    out
}

/// Evaluates how strongly `via` (someone already in your contacts) connects to `target`.
/// Returns `(score 0..=100, human reason)`.
fn bridge_score(world: &World, career: &Career, via: Who, target: Who, target_player: Option<Id>) -> (i32, String) {
    if via == target {
        return (0, String::new());
    }
    let target_nation = nation_of(world, career, target);
    let via_nation = nation_of(world, career, via);
    let target_club = club_of(world, career, target);
    let via_club = club_of(world, career, via);
    let target_region = region_of(&target_nation);
    let via_region = region_of(&via_nation);

    let mut score = 0i32;
    let mut reasons = Vec::new();

    // Direct representation link!
    if let (Who::Agent(aid), Some(pid)) = (via, target_player) {
        if world.player(pid).and_then(|p| p.agent_id) == Some(aid) {
            score += 95;
            reasons.push("Represents this player".into());
        }
    }
    // Same agency between agents!
    if let (Who::Agent(a1), Who::Agent(a2)) = (via, target) {
        let ag1 = world.agents.iter().find(|a| a.id == a1).map(|a| a.agency_id);
        let ag2 = world.agents.iter().find(|a| a.id == a2).map(|a| a.agency_id);
        if ag1.is_some() && ag1 == ag2 {
            score += 85;
            reasons.push("Same agency".into());
        }
    }
    // Same club!
    if target_club.is_some() && target_club == via_club {
        score += 80;
        reasons.push("At the same club".into());
    }
    // Exact same nationality!
    if !target_nation.is_empty() && via_nation.eq_ignore_ascii_case(&target_nation) {
        score += 48;
        reasons.push(format!("Same nationality ({target_nation})"));
    } else if !target_nation.is_empty() && via_region == target_region {
        score += 24;
        reasons.push("Same football region".into());
    }
    // Role-based network reach!
    match via {
        Who::Staff(sid) => {
            if let Some(s) = world.staff.iter().find(|x| x.id == sid) {
                match s.role {
                    StaffRole::Scout | StaffRole::ChiefScout => {
                        let knows_area = career.scouting.areas.get(&target_nation).copied().unwrap_or(0.0);
                        score += 26 + (knows_area as i32) / 3;
                        reasons.push(if knows_area > 25.0 {
                            format!("Club scout covering {target_nation}")
                        } else {
                            "Scouting network".into()
                        });
                    }
                    StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector | StaffRole::HeadOfYouthDevelopment => {
                        score += 30;
                        reasons.push("Wide recruitment & academy contacts".into());
                    }
                    StaffRole::AssistantManager | StaffRole::Manager => {
                        score += 18;
                        reasons.push("Coaching circle".into());
                    }
                    _ => {}
                }
            }
        }
        Who::Agent(aid) => {
            if let Some(a) = world.agents.iter().find(|x| x.id == aid) {
                score += 22 + i32::from(a.network) / 3;
                reasons.push("Agent network".into());
            }
        }
        Who::Journalist(jid) => {
            if let Some(j) = world.journalists.iter().find(|x| x.id == jid) {
                score += 18 + i32::from(j.contacts) / 4;
                reasons.push("Media & press contacts".into());
            }
        }
        Who::Player(pid) => {
            if let Some(p) = world.player(pid) {
                // Check if this player's agent is in the target's nation/agency.
                if let Some(aid) = p.agent_id {
                    if let Some(a) = world.agents.iter().find(|x| x.id == aid) {
                        if a.person.nationality.eq_ignore_ascii_case(&target_nation) {
                            score += 15;
                            reasons.push("Agent operates in that market".into());
                        }
                    }
                }
            }
        }
        _ => {}
    }

    // Factor in existing chain depth (contacts already closer to that nation/market are stronger bridges!).
    if let Some(entry) = career.talk.phone.contacts.get(&via.key()) {
        if !entry.chain.is_empty() && via_nation.eq_ignore_ascii_case(&target_nation) {
            score += 16;
            reasons.push("Local market intermediary".into());
        }
    }

    (score.clamp(0, 100), reasons.join(" · "))
}

/// Returns top contacts in your phone who might help obtain `target`'s contact.
pub fn suggest_bridges(world: &World, career: &Career, target: Who, target_player: Option<Id>) -> Vec<BridgeHint> {
    let mut ranked: Vec<(i32, BridgeHint)> = career
        .talk
        .phone
        .contacts
        .values()
        .filter(|c| c.who != target)
        .filter_map(|c| {
            let (score, reason) = bridge_score(world, career, c.who, target, target_player);
            if score < 18 {
                return None;
            }
            let strength = if score >= 68 {
                "Strong"
            } else if score >= 40 {
                "Good"
            } else {
                "Possible"
            };
            Some((
                score,
                BridgeHint {
                    who: c.who,
                    name: name(world, career, c.who),
                    role: role_text(world, career, c.who),
                    strength,
                    reason,
                },
            ))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    ranked.into_iter().take(6).map(|(_, h)| h).collect()
}

/// Picks the realistic contactable gatekeeper for `target` (e.g. a 17yo wonderkid's
/// Guardian or Agent rather than cold-giving a teenager's private mobile!).
fn resolve_final_contact(world: &World, career: &Career, target: Who, target_player: Option<Id>, via: Who) -> (Who, Option<Id>, String) {
    match target {
        Who::Player(pid) => {
            if let Some(p) = world.player(pid) {
                let age = p.person.birth_date.age_on(career.date);
                let via_same_club = club_of(world, career, via) == p.club_id && p.club_id.is_some();
                let via_close_compatriot = matches!(via, Who::Player(_)) && nation_of(world, career, via).eq_ignore_ascii_case(&p.person.nationality);
                if age <= 19 {
                    // Wonderkid / youth player: steer to Agent (if they have one) or Parent/Guardian!
                    if let Some(aid) = p.agent_id {
                        if !has_contact(world, career, Who::Agent(aid)) {
                            return (Who::Agent(aid), Some(pid), format!("Agent representing {} ({}yo)", p.person.display_name(), age));
                        }
                    }
                    return (
                        Who::Guardian(pid),
                        Some(pid),
                        format!("Parent / guardian of {} ({}yo)", p.person.display_name(), age),
                    );
                }
                if !via_same_club && !via_close_compatriot {
                    if let Some(aid) = p.agent_id {
                        if !has_contact(world, career, Who::Agent(aid)) {
                            return (Who::Agent(aid), Some(pid), format!("Agent for {}", p.person.display_name()));
                        }
                    }
                }
                return (Who::Player(pid), Some(pid), format!("Direct contact for {}", p.person.display_name()));
            }
            (target, target_player, "Contact".into())
        }
        Who::Guardian(pid) => {
            let pname = world.player(pid).map(|p| p.person.display_name()).unwrap_or_else(|| "player".into());
            (Who::Guardian(pid), Some(pid), format!("Parent / guardian of {pname}"))
        }
        Who::Agent(aid) => {
            let note = target_player
                .and_then(|pid| world.player(pid))
                .map(|p| format!("Agent for {}", p.person.display_name()))
                .unwrap_or_else(|| "Licensed football agent".into());
            (Who::Agent(aid), target_player, note)
        }
        _ => (target, target_player, role_text(world, career, target)),
    }
}

/// Finds a stepping-stone intermediary closer to `target` who isn't already in your contacts or chain.
/// Supports unlimited situational hops!
fn find_stepping_stone(world: &World, career: &Career, via: Who, target: Who, chain: &[Who]) -> Option<(Who, String)> {
    let target_nation = nation_of(world, career, target);
    let target_region = region_of(&target_nation);
    let target_club = club_of(world, career, target);
    let mut visited: BTreeSet<String> = chain.iter().map(|w| w.key()).collect();
    visited.insert(via.key());
    visited.insert(target.key());

    // Priority 1: Someone at the target's club (scout/coach/staff) if target is at a club.
    if let Some(cid) = target_club {
        for s in world.club_staff(cid) {
            let w = Who::Staff(s.id);
            if !visited.contains(&w.key()) && !has_contact(world, career, w) {
                return Some((w, format!("Works inside {}'s setup", club_name_of(world, career, w))));
            }
        }
    }

    // Priority 2: An agent from the target's exact nation (who knows local families/agents).
    let mut agents: Vec<&crate::model::Agent> = world
        .agents
        .iter()
        .filter(|a| {
            let w = Who::Agent(a.id);
            !visited.contains(&w.key())
                && !has_contact(world, career, w)
                && (a.person.nationality.eq_ignore_ascii_case(&target_nation) || region_of(&a.person.nationality) == target_region)
        })
        .collect();
    agents.sort_by_key(|a| {
        let exact = if a.person.nationality.eq_ignore_ascii_case(&target_nation) { 0u64 } else { 1u64 };
        (exact, std::cmp::Reverse(a.network), hash_str(&format!("{}-step-{}", career.seed, a.id)))
    });
    if let Some(a) = agents.first() {
        return Some((Who::Agent(a.id), format!("Well-connected agent in {}", a.person.nationality)));
    }

    // Priority 3: A coach/scout from the target's nation.
    let mut staff: Vec<&crate::model::Staff> = world
        .staff
        .iter()
        .filter(|s| {
            let w = Who::Staff(s.id);
            !visited.contains(&w.key())
                && !has_contact(world, career, w)
                && s.person.nationality.eq_ignore_ascii_case(&target_nation)
        })
        .collect();
    staff.sort_by_key(|s| hash_str(&format!("{}-step-s-{}", career.seed, s.id)));
    if let Some(s) = staff.first() {
        return Some((Who::Staff(s.id), format!("Football contact in {}", s.person.nationality)));
    }

    // Priority 4: A journalist from that nation/region.
    let mut journos: Vec<&crate::model::Journalist> = world
        .journalists
        .iter()
        .filter(|j| {
            let w = Who::Journalist(j.id);
            !visited.contains(&w.key())
                && !has_contact(world, career, w)
                && (j.person.nationality.eq_ignore_ascii_case(&target_nation) || region_of(&j.person.nationality) == target_region)
        })
        .collect();
    journos.sort_by_key(|j| (std::cmp::Reverse(j.contacts), hash_str(&format!("{}-step-j-{}", career.seed, j.id))));
    if let Some(j) = journos.first() {
        return Some((Who::Journalist(j.id), format!("Reporter covering {}", j.person.nationality)));
    }

    None
}

/// Asks a saved contact (`via`) on KickChat for `target`'s contact (or their agent/guardian/person-in-charge).
/// Completely situational: can succeed immediately, take 1–2 days to ask around, hand you a
/// stepping-stone contact card (supporting unlimited N-hop chains!), or politely refuse.
pub fn ask_for_contact(
    world: &World,
    career: &mut Career,
    via: Who,
    target: Who,
    target_player: Option<Id>,
) -> Result<AskContactResult, String> {
    ensure_initialized(world, career);
    if !has_contact(world, career, via) {
        return Err(format!("You don't have {} in your contacts.", name(world, career, via)));
    }
    if has_contact(world, career, target) {
        return Err(format!("You already have {}'s contact saved.", name(world, career, target)));
    }

    let today = career.date;
    let now = whereabouts::current_minute(career);
    let via_name = name(world, career, via);
    let target_name = name(world, career, target);
    let rel = relations::get(world, career, via, Who::User);
    let (score, _reason) = bridge_score(world, career, via, target, target_player);

    // Build existing referral chain leading up to `via`, plus `via` itself.
    let mut chain = career
        .talk
        .phone
        .contacts
        .get(&via.key())
        .map(|c| c.chain.clone())
        .unwrap_or_default();
    if !chain.contains(&via) {
        chain.push(via);
    }

    // Post the user's ask into their KickChat DM with `via`.
    let ask_msg_id = next_msg_id(&mut career.talk.phone);
    let tid = {
        let t = ensure_dm_thread(world, career, via);
        let ask_text = if let Who::Player(pid) = target {
            if world.player(pid).is_some_and(|p| p.person.birth_date.age_on(today) <= 19) {
                format!("Hey {via_name}, any chance you have contact details for {target_name} — or his agent / parents / person in charge?")
            } else {
                format!("Hey {via_name}, do you have a contact for {target_name} or his representative?")
            }
        } else {
            format!("Hey {via_name}, could you help me get {target_name}'s contact details?")
        };
        push_msg(
            t,
            KickMessage {
                id: ask_msg_id,
                from: Who::User,
                from_name: "You".into(),
                date: today,
                minute: now,
                text: ask_text,
                status: MsgStatus::Replied,
                subject: Some(Subject::Scouting),
                contact_card: None,
                suggest_meeting: None,
                system: false,
            },
            false,
        );
        t.id.clone()
    };

    // 1. Refusal due to low trust.
    if rel.trust <= -25 {
        let rid = next_msg_id(&mut career.talk.phone);
        let reply = "Sorry, I'm not comfortable sharing personal contacts with you right now.".to_string();
        let t = ensure_dm_thread(world, career, via);
        push_msg(
            t,
            KickMessage {
                id: rid,
                from: via,
                from_name: via_name,
                date: today,
                minute: now,
                text: reply.clone(),
                status: MsgStatus::Delivered,
                subject: Some(Subject::Scouting),
                contact_card: None,
                suggest_meeting: None,
                system: false,
            },
            false,
        );
        return Ok(AskContactResult { thread_id: tid, outcome: "refused", summary: reply, card: None, pending_until: None });
    }

    // 2. Zero connection to that circle -> honest dead-end + helpful pointer.
    if score < 16 {
        let target_nat = nation_of(world, career, target);
        let hint = if !target_nat.is_empty() {
            format!("No clue who represents {target_name} in {target_nat}, boss — try asking a scout, an agent, or someone in the squad with links to {target_nat}.")
        } else {
            format!("Sorry boss, I don't know anyone in {target_name}'s circle. Try your Chief Scout or an agent.")
        };
        let rid = next_msg_id(&mut career.talk.phone);
        let t = ensure_dm_thread(world, career, via);
        push_msg(
            t,
            KickMessage {
                id: rid,
                from: via,
                from_name: via_name,
                date: today,
                minute: now,
                text: hint.clone(),
                status: MsgStatus::Delivered,
                subject: Some(Subject::Scouting),
                contact_card: None,
                suggest_meeting: None,
                system: false,
            },
            false,
        );
        return Ok(AskContactResult { thread_id: tid, outcome: "no_lead", summary: hint, card: None, pending_until: None });
    }

    // 3. Strong direct connection (score >= 62, or already hopped deep enough into the local circle) -> share direct/gatekeeper Contact Card!
    if score >= 62 || (score >= 42 && chain.len() >= 2) {
        let (final_who, rep_pid, note) = resolve_final_contact(world, career, target, target_player, via);
        // Sometimes takes 1 day to check before sharing if score is moderate.
        if score < 75 && !matches!(via, Who::Staff(_)) {
            let deliver_on = today.add_days(1);
            let lid = next_lookup_id(&mut career.talk.phone);
            career.talk.phone.pending_lookups.push(PendingLookup {
                id: lid,
                via,
                target: final_who,
                target_player: rep_pid,
                chain,
                deliver_on,
                thread_id: tid.clone(),
            });
            let rid = next_msg_id(&mut career.talk.phone);
            let msg = format!("Let me check with them first before passing the number over — I'll message you back tomorrow ({}).", deliver_on);
            let t = ensure_dm_thread(world, career, via);
            push_msg(
                t,
                KickMessage {
                    id: rid,
                    from: via,
                    from_name: via_name,
                    date: today,
                    minute: now,
                    text: msg.clone(),
                    status: MsgStatus::Delivered,
                    subject: Some(Subject::Scouting),
                    contact_card: None,
                    suggest_meeting: None,
                    system: false,
                },
                false,
            );
            return Ok(AskContactResult { thread_id: tid, outcome: "pending", summary: msg, card: None, pending_until: Some(deliver_on) });
        }

        let card = build_contact_card(world, career, final_who, rep_pid, note, via, chain, None);
        let rid = next_msg_id(&mut career.talk.phone);
        let reply = format!(
            "Here you go boss — that's {} ({}). Mention my name when you reach out.",
            card.name, card.role
        );
        let t = ensure_dm_thread(world, career, via);
        push_msg(
            t,
            KickMessage {
                id: rid,
                from: via,
                from_name: via_name,
                date: today,
                minute: now,
                text: reply.clone(),
                status: MsgStatus::Delivered,
                subject: Some(Subject::Scouting),
                contact_card: Some(card.clone()),
                suggest_meeting: None,
                system: false,
            },
            false,
        );
        return Ok(AskContactResult { thread_id: tid, outcome: "shared", summary: reply, card: Some(card), pending_until: None });
    }

    // 4. Intermediate situational link (unlimited multi-hop!) -> share a stepping-stone Contact Card!
    if let Some((step_who, step_note)) = find_stepping_stone(world, career, via, target, &chain) {
        let card = build_contact_card(world, career, step_who, None, step_note, via, chain, Some(target_name.clone()));
        let rid = next_msg_id(&mut career.talk.phone);
        let reply = format!(
            "I don't have {target_name}'s details directly, boss — but talk to {} ({}). They're much closer to that circle. Save their contact and tell them I sent you.",
            card.name, card.role
        );
        let t = ensure_dm_thread(world, career, via);
        push_msg(
            t,
            KickMessage {
                id: rid,
                from: via,
                from_name: via_name,
                date: today,
                minute: now,
                text: reply.clone(),
                status: MsgStatus::Delivered,
                subject: Some(Subject::Scouting),
                contact_card: Some(card.clone()),
                suggest_meeting: None,
                system: false,
            },
            false,
        );
        return Ok(AskContactResult { thread_id: tid, outcome: "stepping_stone", summary: reply, card: Some(card), pending_until: None });
    }

    // Fallback: ask around for 2 days to dig up the gatekeeper directly.
    let (final_who, rep_pid, _note) = resolve_final_contact(world, career, target, target_player, via);
    let deliver_on = today.add_days(2);
    let lid = next_lookup_id(&mut career.talk.phone);
    career.talk.phone.pending_lookups.push(PendingLookup {
        id: lid,
        via,
        target: final_who,
        target_player: rep_pid,
        chain,
        deliver_on,
        thread_id: tid.clone(),
    });
    let rid = next_msg_id(&mut career.talk.phone);
    let msg = format!("Don't have the number to hand, boss — give me a couple of days to make a few calls and I'll send it over.");
    let t = ensure_dm_thread(world, career, via);
    push_msg(
        t,
        KickMessage {
            id: rid,
            from: via,
            from_name: via_name,
            date: today,
            minute: now,
            text: msg.clone(),
            status: MsgStatus::Delivered,
            subject: Some(Subject::Scouting),
            contact_card: None,
            suggest_meeting: None,
            system: false,
        },
        false,
    );
    Ok(AskContactResult { thread_id: tid, outcome: "pending", summary: msg, card: None, pending_until: Some(deliver_on) })
}

fn build_contact_card(
    world: &World,
    career: &Career,
    who: Who,
    represents: Option<Id>,
    note: String,
    referred_by: Who,
    chain: Vec<Who>,
    stepping_stone_for: Option<String>,
) -> ContactCard {
    ContactCard {
        who,
        name: name(world, career, who),
        role: role_text(world, career, who),
        club: club_name_of(world, career, who),
        represents,
        note,
        referred_by: Some(referred_by),
        chain,
        saved: has_contact(world, career, who),
        stepping_stone_for,
    }
}

/// Saves a shared Contact Card from a KickChat message into the user's Phone Contacts.
pub fn save_contact_card(world: &World, career: &mut Career, thread_id: &str, msg_id: u32) -> Result<ContactEntry, String> {
    ensure_initialized(world, career);
    let card = {
        let t = career
            .talk
            .phone
            .threads
            .iter_mut()
            .find(|t| t.id == thread_id)
            .ok_or_else(|| "Thread not found.".to_string())?;
        let m = t
            .messages
            .iter_mut()
            .find(|m| m.id == msg_id)
            .ok_or_else(|| "Message not found.".to_string())?;
        let c = m.contact_card.as_mut().ok_or_else(|| "No contact card on this message.".to_string())?;
        c.saved = true;
        c.clone()
    };

    let via_names: Vec<String> = card.chain.iter().map(|w| name(world, career, *w)).collect();
    let intro_note = if via_names.is_empty() {
        card.note.clone()
    } else {
        format!("{} · via {}", card.note, via_names.join(" → "))
    };
    let warmth = (14 + (card.referred_by.is_some() as i8) * 4).min(24);
    let entry = ContactEntry {
        who: card.who,
        source: ContactSource::Introduced,
        referred_by: card.referred_by,
        chain: card.chain,
        note: intro_note,
        saved_on: career.date,
        represents: card.represents,
        warmth,
    };
    career.talk.phone.contacts.insert(card.who.key(), entry.clone());
    Ok(entry)
}

/// Schedules a face-to-face meeting right from a KickChat or Call escalation button!
pub fn book_meeting_from_phone(
    world: &World,
    career: &mut Career,
    who: Who,
    subject: Subject,
    thread_id: Option<&str>,
    msg_id: Option<u32>,
) -> Result<String, String> {
    ensure_initialized(world, career);
    let who_name = name(world, career, who);

    // If they are at the club and can be summoned right now, or book onto the diary!
    let outcome = if agenda::active(career) {
        let kind = match who {
            Who::Owner(_) => AgendaKind::BoardMeeting,
            Who::Staff(_) => AgendaKind::ClubMeeting,
            _ => AgendaKind::Office,
        };
        let tomorrow = career.date.add_days(1);
        let booking = Booking {
            kind,
            date: tomorrow,
            slot: Slot::Morning,
            invitees: Some(vec![who]),
            urgent: matches!(subject, Subject::Discipline | Subject::Contract),
            auto: false,
            club: None,
            minute: None,
            now: false,
        };
        match agenda::book(world, career, booking) {
            Ok(_) => format!("Face-to-face meeting booked with {who_name} for tomorrow morning ({}).", tomorrow),
            Err(_) => {
                // Try afternoon if morning is full.
                let b2 = Booking {
                    kind,
                    date: tomorrow,
                    slot: Slot::Afternoon,
                    invitees: Some(vec![who]),
                    urgent: false,
                    auto: false,
                    club: None,
                    minute: None,
                    now: false,
                };
                match agenda::book(world, career, b2) {
                    Ok(_) => format!("Face-to-face meeting booked with {who_name} for tomorrow afternoon ({}).", tomorrow),
                    Err(e) => return Err(e),
                }
            }
        }
    } else {
        format!("Arranged to meet {who_name} face to face at the club.")
    };

    if let (Some(tid), Some(mid)) = (thread_id, msg_id) {
        if let Some(t) = career.talk.phone.threads.iter_mut().find(|t| t.id == tid) {
            if let Some(m) = t.messages.iter_mut().find(|m| m.id == mid) {
                if let Some(s) = m.suggest_meeting.as_mut() {
                    s.booked = true;
                }
            }
        }
    }

    // Confirm in KickChat!
    let today = career.date;
    let now = whereabouts::current_minute(career);
    let cid = next_msg_id(&mut career.talk.phone);
    let t = ensure_dm_thread(world, career, who);
    push_msg(
        t,
        KickMessage {
            id: cid,
            from: Who::User,
            from_name: "KickChat".into(),
            date: today,
            minute: now,
            text: outcome.clone(),
            status: MsgStatus::Delivered,
            subject: Some(subject),
            contact_card: None,
            suggest_meeting: None,
            system: true,
        },
        false,
    );

    Ok(outcome)
}

// ------------------------------------------------------------------ daily tick

/// Runs once per simulated day: syncs contacts/groups, resolves delayed multi-hop
/// contact lookups, surfaces occasional incoming calls, and generates NPC group invites.
pub fn daily(world: &World, career: &mut Career) {
    ensure_initialized(world, career);
    let today = career.date;
    if career.talk.phone.last_daily == Some(today) {
        return;
    }
    career.talk.phone.last_daily = Some(today);
    let now = 9 * 60 + 30;

    // 1. Resolve pending contact lookups due today!
    let mut ready = Vec::new();
    let mut keep = Vec::new();
    for p in std::mem::take(&mut career.talk.phone.pending_lookups) {
        if p.deliver_on <= today {
            ready.push(p);
        } else {
            keep.push(p);
        }
    }
    career.talk.phone.pending_lookups = keep;

    for p in ready {
        let via_name = name(world, career, p.via);
        let note = match p.target {
            Who::Guardian(pid) => format!("Parent / guardian of {}", name(world, career, Who::Player(pid))),
            Who::Agent(_) => p
                .target_player
                .map(|pid| format!("Agent for {}", name(world, career, Who::Player(pid))))
                .unwrap_or_else(|| "Football agent".into()),
            _ => role_text(world, career, p.target),
        };
        let card = build_contact_card(world, career, p.target, p.target_player, note, p.via, p.chain, None);
        let mid = next_msg_id(&mut career.talk.phone);
        let t = ensure_dm_thread(world, career, p.via);
        push_msg(
            t,
            KickMessage {
                id: mid,
                from: p.via,
                from_name: via_name,
                date: today,
                minute: now,
                text: format!("Got it for you boss — here's {}'s contact card. Mention my name when you message or call.", card.name),
                status: MsgStatus::Delivered,
                subject: Some(Subject::Scouting),
                contact_card: Some(card),
                suggest_meeting: None,
                system: false,
            },
            true,
        );
    }

    // 2. Surface an incoming phone call when an urgent/phone request is waiting and phone isn't silent.
    if career.talk.phone.incoming_call.is_none() && !career.talk.phone.silent {
        let req = career
            .talk
            .comms
            .requests
            .iter()
            .rev()
            .find(|r| r.answered.is_none() && (r.method == Method::Phone || r.urgent) && has_contact(world, career, r.from))
            .cloned();
        if let Some(r) = req {
            // Avoid ringing the same person twice in a row on the same day.
            let already_rang = career.talk.phone.calls.iter().any(|c| c.who == r.from && c.date == today && c.direction == CallDirection::Incoming);
            if !already_rang {
                let cid = next_call_id(&mut career.talk.phone);
                career.talk.phone.incoming_call = Some(IncomingCall {
                    id: cid,
                    who: r.from,
                    name: r.from_name,
                    role: role_text(world, career, r.from),
                    subject: r.subject,
                    reason: r.reason,
                    urgent: r.urgent,
                    date: today,
                    minute: now,
                });
            }
        }
    }

    // 3. Occasional organic NPC group chat invite (about once every ~18 days, max 2 pending).
    let pending_inv = career.talk.phone.group_invites.iter().filter(|g| g.status == InviteStatus::Pending).count();
    let roll = Rng::new(career.seed ^ hash_str(&format!("phone-npc-inv-{today}"))).range_u32(0, 100);
    if pending_inv < 2 && roll < 6 {
        maybe_spawn_npc_group_invite(world, career, today);
    }
}

fn maybe_spawn_npc_group_invite(world: &World, career: &mut Career, today: Date) {
    let club = career.club_id;
    let existing_titles: BTreeSet<String> = career
        .talk
        .phone
        .threads
        .iter()
        .map(|t| t.title.clone())
        .chain(career.talk.phone.group_invites.iter().map(|g| g.title.clone()))
        .collect();

    // Candidate 1: Senior Leadership Group (captain / senior players).
    if !existing_titles.contains("Leadership Group") {
        let mut leaders: Vec<&crate::model::Player> = world.squad(club).collect();
        leaders.sort_by_key(|p| std::cmp::Reverse(p.ability));
        let members: Vec<Who> = leaders.into_iter().take(4).map(|p| Who::Player(p.id)).collect();
        if let Some(&captain) = members.first() {
            let id = next_invite_id(&mut career.talk.phone);
            career.talk.phone.group_invites.push(GroupInvite {
                id,
                title: "Leadership Group".into(),
                topic: "Senior players & dressing-room pulse".into(),
                from: captain,
                from_name: name(world, career, captain),
                members,
                reason: "The senior lads set up a quiet group to keep you looped in on the dressing room.".into(),
                date: today,
                status: InviteStatus::Pending,
            });
            return;
        }
    }

    // Candidate 2: Hometown / Personal Football Circle.
    let home_circle = "Home Football Circle";
    if !existing_titles.contains(home_circle) {
        let roots: Vec<Who> = career
            .talk
            .phone
            .contacts
            .values()
            .filter(|c| c.source == ContactSource::PersonalRoots)
            .map(|c| c.who)
            .take(4)
            .collect();
        if let Some(&host) = roots.first() {
            let id = next_invite_id(&mut career.talk.phone);
            career.talk.phone.group_invites.push(GroupInvite {
                id,
                title: home_circle.into(),
                topic: "Old friends, coaches & football gossip from back home".into(),
                from: host,
                from_name: name(world, career, host),
                members: roots,
                reason: "A few of us from back home keep a KickChat going to swap rumours and player tips.".into(),
                date: today,
                status: InviteStatus::Pending,
            });
        }
    }
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{career::Seat, generate, Pack};

    fn fixture() -> (World, Career) {
        let mut world = generate(&Pack::standard(), 77);
        let club_id = world.clubs[0].id;
        let mut career = crate::career::new_career(&mut world, club_id, Seat::club(false, true)).unwrap();
        career.profile.nationality = world.clubs[0].nation.clone();
        career.profile.birth_country = world.clubs[0].nation.clone();
        career.profile.birth_city = world.clubs[0].town.clone();
        career.talk.phone = Phone::default();
        ensure_initialized(&world, &mut career);
        (world, career)
    }

    #[test]
    fn bootstraps_club_personal_roots_and_three_core_groups() {
        let (world, mut career) = fixture();
        let v = view(&world, &mut career);
        assert!(v.threads.iter().any(|t| matches!(t.kind, ThreadKind::CoreGroup { code: CoreGroupCode::CoachingStaff })));
        assert!(v.threads.iter().any(|t| matches!(t.kind, ThreadKind::CoreGroup { code: CoreGroupCode::TransferRoom })));
        assert!(v.threads.iter().any(|t| matches!(t.kind, ThreadKind::CoreGroup { code: CoreGroupCode::FirstTeam })));
        assert!(v.contacts.iter().any(|c| c.source == ContactSource::Club));
        assert!(v.contacts.iter().any(|c| c.source == ContactSource::PersonalRoots));
    }

    #[test]
    fn external_contact_requires_discovery_before_calling() {
        let (world, mut career) = fixture();
        let external = world
            .players
            .iter()
            .find(|p| p.club_id != Some(career.club_id) && !has_contact(&world, &career, Who::Player(p.id)))
            .expect("external player exists");
        let err = place_call(&world, &mut career, Who::Player(external.id), Subject::Transfer, false).unwrap_err();
        assert!(err.contains("don't have"));
    }

    #[test]
    fn ask_for_contact_can_share_or_step_and_save_card() {
        let (world, mut career) = fixture();
        let external = world
            .players
            .iter()
            .find(|p| p.club_id != Some(career.club_id) && !has_contact(&world, &career, Who::Player(p.id)))
            .expect("external player");
        let bridges = suggest_bridges(&world, &career, Who::Player(external.id), Some(external.id));
        if let Some(b) = bridges.first() {
            let res = ask_for_contact(&world, &mut career, b.who, Who::Player(external.id), Some(external.id)).unwrap();
            assert!(matches!(res.outcome, "shared" | "stepping_stone" | "pending" | "no_lead" | "refused"));
            if let Some(card) = res.card {
                let thread = career.talk.phone.threads.iter().find(|t| t.id == res.thread_id).unwrap();
                let msg_id = thread.messages.iter().rev().find(|m| m.contact_card.is_some()).unwrap().id;
                save_contact_card(&world, &mut career, &res.thread_id, msg_id).unwrap();
                assert!(has_contact(&world, &career, card.who));
            }
        }
    }

    #[test]
    fn custom_group_allows_npc_accept_and_reject() {
        let (world, mut career) = fixture();
        let owner = Who::Owner(world.club(career.club_id).unwrap().owner_id);
        let player = Who::Player(world.squad(career.club_id).next().unwrap().id);
        let res = create_group(&world, &mut career, "Lads Banter", "Casual chat", vec![owner, player]).unwrap();
        let owner_dec = res.decisions.iter().find(|d| d.who == owner).unwrap();
        assert!(!owner_dec.accepted, "owner should reject casual player group chat");
    }

    #[test]
    fn npc_group_invite_can_be_accepted() {
        let (world, mut career) = fixture();
        let today = career.date;
        maybe_spawn_npc_group_invite(&world, &mut career, today);
        let inv_id = career.talk.phone.group_invites[0].id;
        let tv = respond_group_invite(&world, &mut career, inv_id, true).unwrap();
        assert!(tv.is_some());
    }

    #[test]
    fn serious_kickchat_suggests_face_to_face() {
        let (world, mut career) = fixture();
        let pid = world.squad(career.club_id).next().unwrap().id;
        let who = Who::Player(pid);
        relations::adjust(&mut career, who, Who::User, 40, 20, 0);
        let dm = open_dm(&world, &mut career, who).unwrap();
        let res = send_kickchat(&world, &mut career, &dm.id, "We need to talk about your discipline and fine.", Some(Subject::Discipline)).unwrap();
        if res.status == MsgStatus::Replied {
            assert!(res.replies[0].suggest_meeting.is_some());
        }
    }

    #[test]
    fn face_to_face_has_higher_fit_than_phone_and_kickchat() {
        let (world, career) = fixture();
        let pid = world.squad(career.club_id).next().unwrap().id;
        let who = Who::Player(pid);
        let f2f = comms::fit(&world, &career, who, Method::FaceToFace, Subject::Performance);
        let ph = comms::fit(&world, &career, who, Method::Phone, Subject::Performance);
        let kc = comms::fit(&world, &career, who, Method::KickChat, Subject::Performance);
        assert!(f2f.factor > ph.factor);
        assert!(ph.factor > kc.factor);
    }

    #[test]
    fn short_ack_in_group_returns_zero_or_one_reply() {
        assert!(is_short_ack("ok"));
        assert!(is_short_ack("Thanks!"));
        assert!(is_short_ack("👍"));
        assert!(!is_short_ack("What do you think about Liverpool's high press?"));
        let (world, mut career) = fixture();
        let group_id = core_group_id(CoreGroupCode::CoachingStaff);
        for _ in 0..5 {
            let res = send_kickchat(&world, &mut career, &group_id, "ok", None).unwrap();
            assert!(res.replies.len() <= 1, "short ack in group should produce 0 or 1 reply, got {}", res.replies.len());
        }
    }

    #[test]
    fn subjects_are_read_from_whole_words() {
        let cases = [
            ("See you later!", Subject::General),
            ("That's fine, no rush", Subject::General),
            ("Really impressed with you today!", Subject::Celebration),
            ("Great match today!", Subject::Celebration),
            ("Good form lately, keep it up", Subject::Celebration),
            ("Love the new kit design", Subject::General),
            ("Grab a chocolate on the way in", Subject::General),
            ("Any interest in that restaurant?", Subject::General),
            ("You were late again this morning.", Subject::Discipline),
            ("You'll be fined for that.", Subject::Discipline),
            ("We need to talk about your contract", Subject::Contract),
            ("Can we sign him in January?", Subject::Transfer),
            ("Work on the high press tomorrow", Subject::Tactics),
            ("Your form has been poor", Subject::Performance),
            ("Take a day off, you've earned it", Subject::Leave),
            ("How are you feeling after the knock?", Subject::Welfare),
        ];
        for (text, want) in cases {
            assert_eq!(infer_subject(None, text), want, "{text}");
        }
        assert!(!is_serious_subject(Subject::General, "That's fine, see you later"));
        assert!(!is_serious_subject(Subject::Celebration, "Congrats on the captain's armband!"));
        assert!(is_serious_subject(Subject::General, "I'm taking the armband off you."));
        assert!(!is_serious_subject(Subject::General, "Nice benchmark numbers in the gym"));
    }

    #[test]
    fn warm_texts_move_someone_once_a_day() {
        let (world, mut career) = fixture();
        let pid = world.squad(career.club_id).next().unwrap().id;
        let who = Who::Player(pid);
        relations::adjust(&mut career, who, Who::User, 60, 20, 0);
        let dm = open_dm(&world, &mut career, who).unwrap();
        let before = relations::get(&world, &career, who, Who::User);
        let mut replied = 0;
        for _ in 0..30 {
            let res = send_kickchat(&world, &mut career, &dm.id, "Well done today, thanks!", None).unwrap();
            if res.status == MsgStatus::Replied {
                replied += 1;
            }
        }
        let after = relations::get(&world, &career, who, Who::User);
        assert!(replied > 0, "a trusted player should answer some of 30 texts");
        assert!(after.trust - before.trust <= 2, "trust moved {} -> {}", before.trust, after.trust);
        assert!(after.respect - before.respect <= 1, "respect moved {} -> {}", before.respect, after.respect);
    }

    #[test]
    fn view_read_and_badge_match_full_view() {
        let (world, mut career) = fixture();
        ensure_initialized(&world, &mut career);
        assert!(is_ready(&career));
        let rv = view_read(&world, &career);
        let mv = view(&world, &mut career);
        assert_eq!(
            serde_json::to_value(&rv).unwrap(),
            serde_json::to_value(&mv).unwrap(),
            "phone::view_read must match phone::view after ensure_initialized"
        );
        let b = badge(&career);
        assert_eq!(b.clock, rv.clock);
        assert_eq!(b.silent, rv.silent);
        assert_eq!(b.unread_kickchat, rv.unread_kickchat);
        assert_eq!(b.unread_calls, rv.unread_calls);
        assert_eq!(b.pending_invites, rv.pending_invites);
        assert_eq!(b.unread_news, rv.unread_news);
        assert_eq!(b.incoming_call.is_some(), rv.incoming_call.is_some());
    }
}

