//! Ending a talk before the other side has had their say.
//!
//! When the player ends a conversation or a meeting (rather than the other
//! side ending it, or the player walking out, which has its own cost), the
//! people who came with something to say and never got to say it feel
//! unheard: a small knock to trust, respect and (for players) mood, a
//! memory of it, and they may bring it up again in the next few days.
//!
//! Someone "has something to say" when they asked for the talk, have a
//! request of their own still waiting, or (players) are unhappy enough to
//! have something on their mind. They "had their say" once the player gave
//! them a few exchanges (one to one), or they spoke in the meeting, or their
//! patience ran out (they had had enough anyway).

use super::chat::{Conversation, Kind, LogEntry, LogKind};
use super::comms::Subject;
use super::initiative::Ask;
use super::memory::{self, Kind as MemKind};
use super::{relations, Who};
use crate::career::Career;
use crate::model::World;

crate::knobs! {
    KNOBS in "early", group "talk", section "Ending talks early";
    /// Exchanges with you before someone who came with something to say feels heard (one to one).
    pub HEARD_AFTER: u8 = 2 => [0, 10];
    /// A player this unhappy (mood, -100 to 100) has something on their mind in any talk.
    pub ON_MIND_MOOD: i32 = -25 => [-100, 0];
    /// Trust lost by each person cut off before having their say (capped by "AI-led chats > relationship per reply").
    pub UNHEARD_TRUST: i32 = 2 => [0, 10];
    /// Respect lost by each person cut off (capped by "AI-led chats > respect per reply").
    pub UNHEARD_RESPECT: i32 = 1 => [0, 10];
    /// Mood lost by a player cut off (capped by "AI-led chats > morale per reply").
    pub UNHEARD_MOOD: i32 = 2 => [0, 10];
    /// 1 = someone cut off asks for another word the next day (0 = they let it go).
    pub RAISE_AGAIN: u8 = 1 => [0, 1];
    /// Days that follow-up request stays open.
    pub RAISE_DAYS: i64 = 4 => [1, 14];
}

/// What someone came to say, if anything: the reason in words.
fn point(world: &World, career: &Career, c: &Conversation, who: Who) -> Option<String> {
    if c.room.is_none() && c.with == who {
        if let Some(r) = c.request.and_then(|id| career.talk.comms.requests.iter().find(|r| r.id == id)) {
            return Some(r.reason.clone());
        }
    }
    if let Some(r) = career.talk.comms.requests.iter().find(|r| r.from == who && r.answered.is_none()) {
        return Some(r.reason.clone());
    }
    if let Who::Player(p) = who {
        if world.player(p).is_some_and(|x| x.club_id == Some(career.club_id)) && i32::from(career.talk.mood(p)) <= ON_MIND_MOOD() {
            return Some("what is on their mind".into());
        }
    }
    None
}

/// The people in an open talk who still have something to say, with what
/// it is. Empty for press conferences and talks that are over.
pub fn unheard(world: &World, career: &Career, c: &Conversation) -> Vec<(Who, String, String)> {
    if !c.open || c.micro || matches!(c.kind, Kind::Press { .. }) || !career.seat.at_club() {
        return vec![];
    }
    match &c.room {
        Some(room) => room
            .members
            .iter()
            .filter(|m| !m.left && m.patience > 0)
            .filter(|m| !c.turns.iter().any(|t| !t.user && t.speaker.as_deref() == Some(m.name.as_str())))
            .filter_map(|m| point(world, career, c, m.who).map(|p| (m.who, m.name.clone(), p)))
            .collect(),
        None => {
            let said = c.turns.iter().filter(|t| t.user).count();
            if c.patience <= 0 || c.resolution == super::quick::Resolution::Settled || said >= usize::from(HEARD_AFTER()) {
                return vec![];
            }
            point(world, career, c, c.with).map(|p| vec![(c.with, c.with_name.clone(), p)]).unwrap_or_default()
        }
    }
}

/// The player ends the talk (before it is closed): everyone still waiting
/// to have their say is put out. Returns their names.
pub fn cut_off(world: &World, career: &mut Career, conv_id: u32) -> Vec<String> {
    let Some(i) = career.talk.conversations.iter().position(|c| c.id == conv_id) else { return vec![] };
    let c = career.talk.conversations[i].clone();
    let left = unheard(world, career, &c);
    if left.is_empty() {
        return vec![];
    }
    let trust = -UNHEARD_TRUST().min(super::verdict::RELATIONSHIP_TURN());
    let respect = -UNHEARD_RESPECT().min(super::verdict::RESPECT_TURN());
    let mood = -UNHEARD_MOOD().min(super::verdict::MORALE_TURN());
    let subject = if c.room.is_none() { c.subject } else { Subject::General };
    let mut names = Vec::new();
    for (who, name, what) in &left {
        relations::adjust(career, *who, Who::User, trust, respect, 0);
        if let Who::Player(p) = who {
            career.talk.shift_mood(*p, mood);
        }
        memory::note(world, career, *who, MemKind::Criticism, &[Who::User], "ended our talk before I could say my piece", -2, 4);
        if RAISE_AGAIN() == 1 && !matches!(who, Who::Agent(_) | Who::Journalist(_) | Who::Referee(_)) {
            let key = format!("unheard-{}-{}", who.key(), career.date.to_days());
            if !career.talk.life.queue.iter().any(|q| q.key == key) {
                let mut a =
                    Ask::new(*who, subject, &format!("Still wants to talk about {what}: you ended the last talk before they could."), key).days(RAISE_DAYS());
                a.since = Some(career.date);
                career.talk.life.queue.push(a);
            }
        }
        names.push(name.clone());
    }
    let text = match names.len() {
        1 => format!("{} didn't get to say what they wanted to. They feel unheard.", names[0]),
        _ => format!("{} didn't get to say what they wanted to. They feel unheard.", join(&names)),
    };
    career.talk.conversations[i].log.push(LogEntry { kind: LogKind::Warning, text });
    names
}

/// "A, B and C".
pub fn join(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
