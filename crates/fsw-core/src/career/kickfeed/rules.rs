//! What your Kickfeed words and clicks do, the same with the AI on or off.
//!
//! Both the classic rules ([`super::react`]) and the AI-led ones
//! ([`super::led`]) go through here, so they cannot drift apart:
//!
//! - the day's caps per person and change (one ledger for both paths, see
//!   [`take`]), so likes, comments, quote-posts and posts cannot be farmed;
//! - "once per post" effects, so liking a post again after unliking it, or a
//!   second praise comment under the same post, does not count twice;
//! - the burst limit on your own posts;
//! - the rules for what you write: swearing, attacking the officials (a
//!   misconduct charge, at most one a day from Kickfeed), going after the
//!   board, and public promises.

use super::{tune, Author, Post};
use crate::career::Career;
use crate::model::{Id, World};
use crate::talk::{relations, Who};

/// The day's ledger: what Kickfeed has already moved today, by key.
fn ledger(career: &mut Career) -> &mut std::collections::BTreeMap<String, f64> {
    let today = career.date;
    let kf = &mut career.kickfeed;
    if kf.ai_day != Some(today) {
        kf.ai_day = Some(today);
        kf.ai_moved.clear();
    }
    &mut kf.ai_moved
}

/// A change inside the per-use cap `turn` and what is left of today's cap
/// `day` for this key. Records what it used and returns it.
pub(crate) fn take(career: &mut Career, key: &str, x: f64, turn: f64, day: f64, decimals: bool) -> f64 {
    let moved = ledger(career);
    let so_far = moved.get(key).copied().unwrap_or(0.0);
    let mut x = x.clamp(-turn, turn);
    x = x.clamp(-day - so_far, day - so_far);
    if (so_far >= day && x > 0.0) || (so_far <= -day && x < 0.0) {
        x = 0.0;
    }
    let x = if decimals { (x * 10.0).round() / 10.0 } else { x.round() };
    if x != 0.0 {
        *moved.entry(key.to_string()).or_default() += x;
    }
    x
}

/// True the first time `what` happens today (and records it).
pub(crate) fn first_today(career: &mut Career, what: &str) -> bool {
    let key = format!("once:{what}");
    let moved = ledger(career);
    if moved.contains_key(&key) {
        return false;
    }
    moved.insert(key, 1.0);
    true
}

/// True the first time `effect` fires for this post (and records it).
pub(crate) fn once(career: &mut Career, post: u32, effect: &str) -> bool {
    let Some(p) = career.kickfeed.post_mut(post) else { return false };
    if p.effects.iter().any(|e| e == effect) {
        return false;
    }
    p.effects.push(effect.to_string());
    true
}

fn day_relationship() -> f64 {
    f64::from(super::led::DAY_RELATIONSHIP())
}

/// Moves someone's trust in you, inside today's cap. Returns what moved.
pub(crate) fn trust(career: &mut Career, a: Author, x: i32) -> i32 {
    let Some(who) = a.who() else { return 0 };
    let x = take(career, &format!("{}:relationship", a.key()), f64::from(x), f64::from(x.abs()), day_relationship(), false) as i32;
    if x != 0 {
        relations::adjust(career, who, Who::User, x, 0, 0);
    }
    x
}

/// Moves someone's respect for you, inside today's cap.
pub(crate) fn respect(career: &mut Career, a: Author, x: i32) -> i32 {
    let Some(who) = a.who() else { return 0 };
    let x = take(career, &format!("{}:respect", a.key()), f64::from(x), f64::from(x.abs()), f64::from(super::led::DAY_RESPECT()), false) as i32;
    if x != 0 {
        relations::adjust(career, who, Who::User, 0, x, 0);
    }
    x
}

/// Moves one of your players' morale, inside today's cap.
pub(crate) fn morale(career: &mut Career, player: Id, x: i32) -> i32 {
    let key = format!("{}:morale", Author::Player(player).key());
    let x = take(career, &key, f64::from(x), f64::from(x.abs()), f64::from(super::led::DAY_MORALE()), false) as i32;
    if x != 0 {
        career.talk.shift_mood(player, x);
    }
    x
}

/// Moves the fan mood because of something you wrote or clicked, inside today's cap.
pub(crate) fn fans(career: &mut Career, x: i32) -> i32 {
    let x = take(career, "fans:mood", f64::from(x), f64::from(x.abs()), f64::from(super::led::DAY_FAN_MOOD()), false) as i32;
    if x != 0 {
        crate::career::supporters::nudge_fan_mood(career, x);
    }
    x
}

/// Moves the board's confidence because of something you wrote, inside today's cap.
pub(crate) fn board(career: &mut Career, x: f32) -> f32 {
    let x = take(career, "board:confidence", f64::from(x), f64::from(x.abs()), f64::from(super::led::DAY_BOARD()), true) as f32;
    if x != 0.0 {
        if let Some(cs) = career.clubs.get_mut(&career.club_id) {
            cs.board_confidence = (cs.board_confidence + x).clamp(0.0, 100.0);
        }
    }
    x
}

/// Too many of your own posts in the last hour: the media officer steps in.
pub(crate) fn burst(career: &Career) -> Result<(), String> {
    let minute = crate::career::agenda::minute(career);
    let today = career.date;
    let recent = career.kickfeed.posts.iter().filter(|p| p.by == Author::User && p.deleted.is_none() && p.d == today && minute.abs_diff(p.minute) < 60).count();
    if recent >= tune::own::BURST() {
        return Err("The club's media officer asks you to put the phone down for a while: that's a lot of posts in one hour.".into());
    }
    Ok(())
}

/// The length and emptiness check every post and comment of yours passes.
pub(crate) fn text_ok(text: &str) -> Result<&str, String> {
    let t = text.trim();
    if t.is_empty() {
        return Err("Write something first.".into());
    }
    if t.chars().count() > 280 {
        return Err("Keep it under 280 characters.".into());
    }
    Ok(t)
}

/// What the words themselves say, whoever judges the rest.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Reading {
    /// Strong swearing or insults (not a stray swear word).
    pub abuse: Option<crate::talk::abuse::Abuse>,
    /// Questions the officials' honesty or ability.
    pub at_officials: bool,
    /// Goes after the board or the owner.
    pub at_board: bool,
    /// Promises to win the next match.
    pub promise: bool,
}

impl Reading {
    /// It reads as a rant.
    pub fn rant(&self) -> bool {
        self.abuse.is_some() || self.at_officials
    }
}

pub(crate) fn read(text: &str) -> Reading {
    let lower = text.to_lowercase();
    let abuse = crate::talk::abuse::read(text).filter(|a| a.serious());
    let at_officials = abuse.is_some_and(|a| a.at_officials) || criticises_officials(&lower);
    let at_board = ["board", "owner", "chairman"].iter().any(|w| lower.contains(w))
        && ["disappoint", "shame", "lack", "no support", "not good enough", "embarrass", "let down"].iter().any(|w| lower.contains(w));
    Reading { abuse, at_officials, at_board, promise: promises_a_win(&lower) }
}

/// Questioning the officials' honesty or ability in public.
pub(crate) fn criticises_officials(lower: &str) -> bool {
    let officials = ["referee", "the ref", "refs", "officials", "linesman", "var ", "var.", "var!", "the var"];
    let attack = ["cheat", "bent", "corrupt", "biased", "blind", "disgrace", "incompetent", "shocking", "a joke", "robbed", "useless", "clueless", "agenda"];
    let l = format!("{lower} ");
    officials.iter().any(|w| l.contains(w)) && attack.iter().any(|w| l.contains(w))
}

/// "We will win on Saturday", "I promise you three points"; not "I can't
/// promise anything" or "no promises".
pub(crate) fn promises_a_win(lower: &str) -> bool {
    let l = lower.replace('’', "'");
    let denied = [
        "can't promise",
        "cannot promise",
        "can not promise",
        "won't promise",
        "wont promise",
        "not promising",
        "no promise",
        "don't promise",
        "dont promise",
        "never promise",
        "not going to promise",
        "no guarantee",
        "can't guarantee",
        "cannot guarantee",
        "won't guarantee",
        "not guarantee",
    ];
    if denied.iter().any(|d| l.contains(d)) {
        return false;
    }
    ["we will win", "we'll win", "promise", "guarantee"].iter().any(|w| l.contains(w))
}

/// Applies the rules for the words of a post or comment of yours: swearing
/// costs fan mood and the board's confidence, swearing at one of your
/// players costs his trust, and attacking the officials brings a misconduct
/// charge (one a day from Kickfeed). `at` are your own players the words are
/// aimed at; `post` says whether it is a post (board criticism counts there).
pub(crate) fn apply_words(world: &World, career: &mut Career, r: &Reading, at: &[Author], post: bool, out: &mut Vec<String>) {
    if let Some(a) = r.abuse {
        fans(career, if a.severe() { -6 } else { -3 });
        board(career, if a.severe() { -3.0 } else { -1.5 });
        for t in at {
            let Some(pid) = super::react::own_player(world, career, *t) else { continue };
            trust(career, *t, -12);
            respect(career, *t, -6);
            morale(career, pid, -10);
            crate::talk::memory::remember(
                career,
                Who::Player(pid),
                crate::talk::memory::Kind::Criticism,
                &[Who::User],
                "sworn at by the boss on Kickfeed",
                -6,
                10,
            );
        }
        out.push("The language makes the papers, and the board is not impressed.".into());
    }
    if r.at_officials {
        let severe = r.abuse.is_some_and(|a| a.severe() || a.level >= crate::talk::abuse::Level::Abusive);
        if first_today(career, "officials-charge") {
            crate::career::confront::charge_words(career, "comments about the officials on Kickfeed", severe);
            out.push("The competition office has seen it. Expect a misconduct charge.".into());
        } else {
            out.push("The competition office already has today's words on file.".into());
        }
    }
    if post && r.at_board {
        board(career, -tune::own::BOARD_HIT());
        out.push("The board did not enjoy being criticised in public.".into());
    }
}

/// Your public promise to win the next match: the fans will hold you to it.
pub(crate) fn pledge_win(career: &mut Career, post: u32, out: &mut Vec<String>) {
    if let Some(f) = career.next_fixture().map(|f| f.id) {
        if career.kickfeed.pledges.iter().any(|p| p.kind == "win" && p.fixture == Some(f)) {
            return;
        }
        career.kickfeed.pledges.push(super::Pledge { post, d: career.date, kind: "win".into(), fixture: Some(f), news_from: 0 });
        out.push("That reads as a promise to win the next match. The fans will hold you to it.".into());
    }
}

/// You teased a signing: one must arrive within the deadline.
pub(crate) fn pledge_signing(career: &mut Career, post: u32, out: &mut Vec<String>) {
    if career.kickfeed.pledges.iter().any(|p| p.kind == "tease") {
        out.push("The fans are still waiting for the last signing you teased.".into());
        return;
    }
    let news_from = career.news.items.iter().map(|n| n.id).max().map(|m| m + 1).unwrap_or(0);
    career.kickfeed.pledges.push(super::Pledge { post, d: career.date, kind: "tease".into(), fixture: None, news_from });
    out.push(format!("The fans are excited. Deliver a signing within {} days or they will remember.", tune::own::TEASE_DAYS()));
}

/// Your own players a post or comment is aimed at: its author (when you
/// reply under his post), the comment you answer, and anyone tagged.
pub(crate) fn targets(world: &World, career: &Career, p: &Post, reply_to: Option<u32>, tags: &[Author]) -> Vec<Author> {
    let mut v: Vec<Author> = Vec::new();
    let mut add = |a: Author| {
        if super::react::own_player(world, career, a).is_some() && !v.contains(&a) {
            v.push(a);
        }
    };
    add(p.by);
    if let Some(c) = reply_to.and_then(|r| p.comments.iter().find(|c| c.id == r)) {
        add(c.by);
    }
    for t in tags {
        add(*t);
    }
    v
}
