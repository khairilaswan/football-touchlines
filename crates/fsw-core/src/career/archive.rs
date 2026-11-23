//! The archive: old Kickfeed posts, inbox messages and conversations, packed
//! away by season.
//!
//! A long career piles up thousands of posts, messages and chats that no
//! screen shows any more. Each season they move into a compact pack
//! (compressed JSON) kept with the save. The game never reads a pack while
//! it plays, and loading a save does not open them either: a pack is opened
//! only when the player looks at that season in the archive (World >
//! Game speed and archive > Archive).
//!
//! What moves (when a season ends): read, unflagged inbox messages and
//! finished conversations from before last season; Kickfeed posts the feed
//! would otherwise drop when it is full (they used to be deleted).
use std::collections::BTreeMap;

use base64::Engine;
use serde::{Deserialize, Serialize};

use super::kickfeed::Post;
use super::{Career, Message};
use crate::date::Date;
use crate::talk::chat::Conversation;

/// One season's archived things, as a screen opens them.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Season {
    #[serde(default)]
    pub posts: Vec<Post>,
    #[serde(default)]
    pub messages: Vec<Message>,
    #[serde(default)]
    pub chats: Vec<Conversation>,
}

/// How much a pack holds (readable without opening it).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Counts {
    pub posts: u32,
    pub messages: u32,
    pub chats: u32,
}

/// A season packed away: compressed JSON, as base64 text in the save.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Packed {
    pub counts: Counts,
    data: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Archive {
    /// By the season's starting year.
    #[serde(default)]
    pub seasons: BTreeMap<i32, Packed>,
    /// Posts the feed let go this week, packed on Sunday.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_posts: Vec<Post>,
}

/// The season (its starting year) a date falls in; seasons start in July.
pub fn season_of(d: Date) -> i32 {
    if d.month >= 7 {
        d.year
    } else {
        d.year - 1
    }
}

fn pack(s: &Season) -> Packed {
    let json = serde_json::to_vec(s).unwrap_or_default();
    let z = zstd::bulk::compress(&json, 9).unwrap_or(json);
    Packed {
        counts: Counts { posts: s.posts.len() as u32, messages: s.messages.len() as u32, chats: s.chats.len() as u32 },
        data: base64::engine::general_purpose::STANDARD.encode(z),
    }
}

fn unpack(p: &Packed) -> Season {
    let Ok(z) = base64::engine::general_purpose::STANDARD.decode(&p.data) else { return Season::default() };
    let raw = zstd::stream::decode_all(&z[..]).unwrap_or(z);
    serde_json::from_slice(&raw).unwrap_or_default()
}

/// Opens one season's pack (the only time a pack is read).
pub fn open(career: &Career, year: i32) -> Season {
    career.archive.seasons.get(&year).map(unpack).unwrap_or_default()
}

/// Adds things to their seasons' packs.
fn put(career: &mut Career, posts: Vec<Post>, messages: Vec<Message>, chats: Vec<Conversation>) {
    let mut by: BTreeMap<i32, Season> = BTreeMap::new();
    for p in posts {
        by.entry(season_of(p.d)).or_default().posts.push(p);
    }
    for m in messages {
        by.entry(season_of(m.date)).or_default().messages.push(m);
    }
    for c in chats {
        by.entry(season_of(c.date)).or_default().chats.push(c);
    }
    for (year, add) in by {
        let mut s = open(career, year);
        s.posts.extend(add.posts);
        s.messages.extend(add.messages);
        s.chats.extend(add.chats);
        career.archive.seasons.insert(year, pack(&s));
    }
}

/// Kickfeed posts the full feed lets go: kept for the archive.
pub(crate) fn keep_posts(career: &mut Career, posts: Vec<Post>) {
    career.archive.pending_posts.extend(posts);
}

/// Weekly: the posts let go this week go into their packs.
pub fn weekly(career: &mut Career) {
    if career.archive.pending_posts.is_empty() {
        return;
    }
    let posts = std::mem::take(&mut career.archive.pending_posts);
    put(career, posts, Vec::new(), Vec::new());
}

/// When a season ends: messages and conversations from before last season
/// move into the archive.
pub fn season_end(career: &mut Career) {
    let keep_from = season_of(career.date) - 1;
    let (old, keep): (Vec<Message>, Vec<Message>) =
        std::mem::take(&mut career.inbox).into_iter().partition(|m| season_of(m.date) < keep_from && m.read && !m.flagged);
    career.inbox = keep;
    let (chats, open): (Vec<Conversation>, Vec<Conversation>) =
        std::mem::take(&mut career.talk.conversations).into_iter().partition(|c| !c.open && season_of(c.date) < keep_from);
    career.talk.conversations = open;
    let posts = std::mem::take(&mut career.archive.pending_posts);
    put(career, posts, old, chats);
}

/// Seasons in the archive, newest first, with what each holds.
pub fn list(career: &Career) -> Vec<(i32, Counts)> {
    career.archive.seasons.iter().rev().map(|(y, p)| (*y, p.counts)).collect()
}
