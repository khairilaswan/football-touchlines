//! People coming to the player: asking for a word through the inbox,
//! calling, asking for a meeting, or turning up at the office door.
//!
//! Requests themselves live in `comms` ([`super::comms::Request`]). This
//! module adds the rules around them:
//! - a daily cap, so the inbox is not flooded; requests over the cap wait in
//!   a queue and are asked on a later day, urgent ones go straight through;
//! - pressing: a request that is ignored comes back more urgently, then as a
//!   knock on the office door, and a third time it has a cost (mood, a story);
//! - walk-ins: someone at the office door, who is there to talk face to face.

use serde::{Deserialize, Serialize};

use super::comms::{self, Method, Request, Subject};
use super::facts::{Draft, Scope, Topic, Truth};
use super::memory::{self, Kind as MemKind};
use super::{day_text, name, relations, Who};
use crate::career::{agenda, Career};
use crate::model::World;

crate::knobs! {
    KNOBS in "initiative", group "talk", section "People who come to you";
    /// New requests a day, unless the player sets another number.
    pub DEFAULT_CAP: u8 = 3;
    /// Days a held-back request waits before it is dropped.
    QUEUE_DAYS: i64 = 5;
    /// How many times someone presses before giving up.
    MAX_PRESS: u8 = 2;
}

/// A request someone wants to make.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Ask {
    pub from: Who,
    pub subject: Subject,
    pub reason: String,
    pub days: i64,
    pub urgent: bool,
    pub method: Method,
    pub key: String,
    #[serde(default)]
    pub walk_in: bool,
    #[serde(default)]
    pub pressed: u8,
    /// The day it was first wanted (for the queue).
    #[serde(default)]
    pub since: Option<crate::date::Date>,
}

impl Ask {
    pub fn new(from: Who, subject: Subject, reason: &str, key: String) -> Ask {
        Ask { from, subject, reason: reason.into(), days: 5, urgent: false, method: Method::FaceToFace, key, walk_in: false, pressed: 0, since: None }
    }
    pub fn days(mut self, d: i64) -> Self {
        self.days = d;
        self
    }
    pub fn urgent(mut self) -> Self {
        self.urgent = true;
        self
    }
    pub fn method(mut self, m: Method) -> Self {
        self.method = m;
        self
    }
    pub fn walk_in(mut self) -> Self {
        self.walk_in = true;
        self.method = Method::FaceToFace;
        self
    }
}

/// The most new requests a day.
pub fn cap(career: &Career) -> usize {
    usize::from(if career.talk.life.cap == 0 { DEFAULT_CAP() } else { career.talk.life.cap })
}

/// All requests made today (ordinary and urgent).
pub fn asked_today(career: &Career) -> usize {
    career.talk.comms.requests.iter().filter(|r| r.date == career.date).count()
}

/// Ordinary (non-urgent) requests made today, counted against the daily cap.
pub fn ordinary_asked_today(career: &Career) -> usize {
    career.talk.comms.requests.iter().filter(|r| r.date == career.date && !r.urgent).count()
}

/// True when another ordinary request may be made today.
pub fn room_today(career: &Career) -> bool {
    ordinary_asked_today(career) < cap(career)
}

/// Makes a request now, or holds it for a later day when today's cap is
/// reached. Urgent requests always go through. Returns true if asked now.
pub fn ask(world: &World, career: &mut Career, mut a: Ask) -> bool {
    if !career.seat.at_club() || career.sacked {
        return false;
    }
    if !a.urgent && !room_today(career) {
        if !career.talk.life.queue.iter().any(|q| q.key == a.key) {
            a.since.get_or_insert(career.date);
            career.talk.life.queue.push(a);
        }
        return false;
    }
    comms::raise(world, career, a)
}

/// Daily, after the day's other requests: held-back requests are asked
/// while there is room, oldest first; stale ones are dropped.
pub fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    if crate::career::speed::quiet(career) {
        // Fast-forward (a holiday): requests wait in the queue, not dropped.
        return;
    }
    career.talk.life.queue.retain(|q| q.since.is_none_or(|d| d.days_until(today) <= QUEUE_DAYS()));
    while room_today(career) && !career.talk.life.queue.is_empty() {
        let a = career.talk.life.queue.remove(0);
        comms::raise(world, career, a);
    }
}

/// A request ran out without an answer: they remember, and press again.
pub fn ignored(world: &World, career: &mut Career, r: &Request) {
    let who = r.from;
    let pressed = r.pressed;
    memory::remember(career, who, MemKind::Ignored, &[Who::User], "asked for a word and was ignored", -2 - pressed.min(2) as i8, 4 + 2 * pressed);
    let still_here = memory::full(world, career, who) || matches!(who, Who::Agent(_));
    let matters =
        r.urgent || matches!(r.subject, Subject::Transfer | Subject::Performance | Subject::Contract | Subject::Leave | Subject::Welfare | Subject::Discipline);
    if !still_here || !matters {
        return;
    }
    if pressed < MAX_PRESS() {
        let base = r.reason.rsplit("heard nothing. ").next().unwrap_or(&r.reason).trim_start_matches("Came to your office: ").to_string();
        let mut a =
            Ask::new(who, r.subject, &format!("I asked for a word on {} and heard nothing. {base}", day_text(r.date)), format!("{}~{}", r.key, pressed + 1));
        a.pressed = pressed + 1;
        a.urgent = true;
        a.days = 3;
        a.method = r.method;
        // The second time, people at the club come to the office.
        if a.pressed >= 2 && memory::full(world, career, who) {
            a = a.walk_in();
            a.reason = format!("Came to your office: {}", a.reason);
        }
        comms::raise(world, career, a);
        return;
    }
    // Given up: it costs something.
    let n = name(world, career, who);
    relations::adjust(career, who, Who::User, -6, -3, 0);
    if let Who::Player(p) = who {
        career.talk.shift_mood(p, -6);
        let text = format!("{n} is said to be frustrated that the manager will not make time for him.");
        career
            .talk
            .add(career.date, Draft::new(Topic::Morale, Scope::Public, 2, text.clone()).about(who).about(Who::User).club(career.club_id).truth(Truth::Rumour));
        crate::career::news::press(world, career, "Local press", &text, vec![career.club_id], vec![p]);
    }
    memory::remember(career, who, MemKind::Ignored, &[Who::User], "gave up asking for a word", -4, 8);
}

/// People at the office door today, who can be talked to face to face.
pub fn walk_ins(career: &Career) -> Vec<Who> {
    let today = career.date;
    career.talk.comms.requests.iter().filter(|r| r.walk_in && r.answered.is_none() && r.expires >= today).map(|r| r.from).collect()
}

/// The knock on the door, once, while the player is in the office.
/// Returns `(message, who, request_id, display_name)`.
pub fn knock_detail(world: &World, career: &mut Career) -> Option<(String, Who, u32, String)> {
    if !agenda::active(career) || agenda::place(career) != agenda::Place::Office {
        return None;
    }
    let today = career.date;
    let r = career.talk.comms.requests.iter_mut().find(|r| r.walk_in && !r.knocked && r.answered.is_none() && r.expires >= today)?;
    r.knocked = true;
    let r = r.clone();
    let n = name(world, career, r.from);
    let why = r.reason.trim_start_matches("Came to your office: ");
    let text = format!("{n} knocks on your office door: \"{why}\" They are here now: talk to them face to face, or turn them away in Contacts.");
    Some((text, r.from, r.id, n))
}

/// The knock on the door, once, while the player is in the office.
pub fn knock(world: &World, career: &mut Career) -> Option<String> {
    knock_detail(world, career).map(|x| x.0)
}

/// A short line on where someone stands with the player, for NPC cards and
/// the assistant: from what they remember.
pub fn standing(career: &Career, who: Who) -> Option<String> {
    let m = memory::top(career, who, &[Who::User], 1).into_iter().find(|m| m.involves(Who::User))?;
    let f = memory::feeling_toward(career, who, Who::User);
    let word = match f {
        i32::MIN..=-25 => "holds a grudge",
        -24..=-6 => "is wary",
        -5..=5 => "is neutral",
        6..=24 => "is warm",
        _ => "is very warm",
    };
    Some(format!("{word}; remembers {}", m.line()))
}
