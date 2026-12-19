//! AI-led Kickfeed (U2): the language model reads what the human player
//! writes and decides how people react, writes NPC posts from what really
//! happened, lets people answer each other under a post, and describes the
//! photos (with up to three people in them).
//!
//! The pattern is the one AI-led chats use ([`crate::talk::verdict`]): the
//! game gives the model the context and a list of what may change, with
//! ranges; the model writes the words and returns a verdict; the game applies
//! it inside the caps in [`KNOBS`] (Developer Studio > AI words > AI-led
//! Kickfeed), with daily caps per person on top so Kickfeed cannot be farmed.
//! A verdict the game cannot read changes nothing. When the model fails the
//! classic rules in [`super::react`] run, as with the AI off.
//!
//! What changes uses the words FM players know: morale, happiness,
//! relationship with you, respect, fan mood, the board's confidence, and
//! Performance Dynamics states such as a confidence boost or being rattled.
//! The numbers stay hidden.
//!
//! Every answer is checked for names that are not in the save and for lines
//! that repeat what the person said before; the desktop app does both
//! before calling the `apply_*` functions here.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

use super::react::{own_player, Say};
use super::{handle, name, publish, words, Author, Draft, PostKind as K, Tone, Words};
use crate::career::Career;
use crate::model::{Id, World};
use crate::pds::Kind as S;
use crate::talk::memory::{self, Kind as Mem};
use crate::talk::{fresh, grounding, prompt, relations, Who};

crate::knobs! {
    KNOBS in "kickfeed_led", group "ai", section "AI-led Kickfeed";
    /// 1 = with AI on, the model reads what you write on Kickfeed (comments and your own posts) and decides how people react, inside the caps here; 0 = the game's own rules decide, as with AI off.
    pub AI_DECIDES: u8 = 1 => [0, 1];
    /// 1 = important posts by players, staff, reporters, clubs and fans are written by the model from what happened (the game's draft is only an example), with a photo description; 0 = the model only rewords the draft.
    pub AI_WRITES: u8 = 1 => [0, 1];
    /// Most one comment or post of yours can move one player's morale.
    pub MORALE: i32 = 4 => [0, 20];
    /// Most one comment or post of yours can move someone's relationship with you (hidden, shown in words).
    pub RELATIONSHIP: i32 = 4 => [0, 20];
    /// Most one comment or post of yours can move someone's respect for you.
    pub RESPECT: i32 = 3 => [0, 20];
    /// Most one comment or post of yours can move a player's happiness from talks with you (it fades weekly like the one from chats).
    pub HAPPINESS: i32 = 2 => [0, 10];
    /// Most one comment or post of yours can move the fan mood (-100 to 100).
    pub FAN_MOOD: i32 = 6 => [0, 30];
    /// Most one post of yours can move the board's confidence.
    pub BOARD: f32 = 1.5 => [0.0, 10.0];
}

crate::knobs! {
    DAY_KNOBS in "kickfeed_led_day", group "ai", section "AI-led Kickfeed";
    /// Most Kickfeed can move one person's relationship with you in a day, all posts and comments together (stops farming).
    pub DAY_RELATIONSHIP: i32 = 8 => [0, 50];
    /// Most Kickfeed can move one player's morale in a day.
    pub DAY_MORALE: i32 = 8 => [0, 40];
    /// Most Kickfeed can move someone's respect for you in a day.
    pub DAY_RESPECT: i32 = 6 => [0, 40];
    /// Most Kickfeed can move one player's happiness in a day.
    pub DAY_HAPPINESS: i32 = 3 => [0, 20];
    /// Most your posts and comments can move the fan mood in a day.
    pub DAY_FAN_MOOD: i32 = 15 => [0, 100];
    /// Most your posts can move the board's confidence in a day.
    pub DAY_BOARD: f32 = 3.0 => [0.0, 20.0];
    /// Named people (teammates, rivals, reporters, fans) who may answer under your post or comment, written by the model.
    pub REACTIONS: u8 = 3 => [0, 6];
}

crate::knobs! {
    THREAD_KNOBS in "kickfeed_threads", group "ai", section "AI-led Kickfeed";
    /// Threads a day (people answering each other under a post, written by the model) by AI intensity: low, normal, rich.
    pub THREADS_A_DAY: [u8; 3] = [1, 3, 6];
    /// Most replies the model writes in one thread.
    pub THREAD_REPLIES: u8 = 3 => [1, 6];
    /// Importance (1 to 10) a post needs before people argue or joke under it.
    pub THREAD_FROM: u8 = 5 => [1, 10];
    /// Most a thread can move how two people feel about each other.
    pub BETWEEN: i32 = 3 => [0, 15];
    /// Most a thread between other people can move your fans' mood.
    pub THREAD_FAN_MOOD: i32 = 3 => [0, 15];
    /// People the model may put in one photo (each one with a profile picture becomes a face reference; more people need more graphics memory).
    pub PHOTO_PEOPLE: u8 = 3 => [1, 3];
}

/// Whether the model decides how people react to the human player.
pub fn on() -> bool {
    AI_DECIDES() != 0
}

/// Whether the model writes NPC posts (not only rewords them).
pub fn writes() -> bool {
    AI_WRITES() != 0
}

// ------------------------------------------------------------ the cast

/// Someone who may speak in a job, with the handle the model must use.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Member {
    pub handle: String,
    pub who: Author,
    /// One line for the prompt: who they are and how they feel.
    pub line: String,
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

fn member(world: &World, career: &Career, a: Author, about: Option<Author>) -> Member {
    let h = handle(world, career, a);
    let mut line = format!("{h} = {}, {}", name(world, career, a), super::view::role(world, career, a).replace(" · ", ", "));
    if let Some(who) = a.who() {
        if let Some(t) = prompt::personality(world, who) {
            let mut traits = Vec::new();
            if t.temperament < 35 {
                traits.push("hot-headed");
            }
            if t.controversy >= 65 {
                traits.push("outspoken");
            }
            if t.professionalism >= 70 {
                traits.push("professional");
            }
            if t.extroversion >= 70 {
                traits.push("outgoing");
            }
            if !traits.is_empty() {
                line.push_str(&format!(", {}", traits.join(", ")));
            }
        }
        if let Author::Player(i) = a {
            if world.player(i).is_some_and(|p| p.club_id == Some(career.club_id)) {
                line.push_str(&format!(", {}", crate::talk::events::mood_word(career.talk.mood(i))));
            }
        }
        if let Some((ab, b)) = about.and_then(|a| a.who().map(|w| (a, w))).filter(|(_, b)| *b != who) {
            let r = relations::get(world, career, who, b);
            line.push_str(&format!(", gets on {} with {}", feel(r.trust, r.rivalry), name(world, career, ab)));
        }
        if who != Who::User {
            let r = relations::get(world, career, who, Who::User);
            line.push_str(&format!("; relationship with the manager: {}", prompt::rel_word(r.trust)));
        }
    } else if let Author::Fan(i) = a {
        if let Some(f) = career.kickfeed.fans.iter().find(|f| f.id == i) {
            let stance = match f.stance {
                20.. => "firmly behind the manager",
                5..=19 => "warming to the manager",
                -4..=4 => "undecided on the manager",
                -19..=-5 => "sceptical of the manager",
                _ => "fed up with the manager",
            };
            line.push_str(&format!(", a {} kind of fan ({stance})", format!("{:?}", f.kind).to_lowercase()));
            if let Some(pid) = f.favourite_player {
                if let Some(p) = world.player(pid) {
                    line.push_str(&format!(", loves {}", p.person.last_name));
                }
            }
            if let Some(ref g) = f.grudge {
                line.push_str(&format!("; still bitter about: {g}"));
            }
        }
    }
    Member { handle: h, who: a, line }
}

fn feel(trust: i8, rivalry: i8) -> &'static str {
    if rivalry >= 40 {
        return "badly (a rival)";
    }
    match trust {
        40.. => "very well",
        15..=39 => "well",
        -9..=14 => "fine",
        -29..=-10 => "poorly",
        _ => "badly",
    }
}

/// The person in `cast` the model meant by `who` ("@Handle", "Handle" or a name).
pub fn find(cast: &[Member], world: &World, career: &Career, who: &str) -> Option<Author> {
    let w = who.trim().trim_start_matches('@').to_lowercase();
    if w.is_empty() {
        return None;
    }
    cast.iter()
        .find(|m| m.handle.trim_start_matches('@').to_lowercase() == w)
        .or_else(|| cast.iter().find(|m| name(world, career, m.who).to_lowercase() == w))
        .map(|m| m.who)
}

fn push(cast: &mut Vec<Member>, world: &World, career: &Career, a: Author, about: Option<Author>) {
    if a != Author::User && !cast.iter().any(|m| m.who == a) {
        cast.push(member(world, career, a, about));
    }
}

/// The people closest to a player at his own club (for photos and threads).
fn mates(world: &World, career: &Career, a: Author, n: usize) -> Vec<Author> {
    let Author::Player(id) = a else { return vec![] };
    let Some(club) = world.player(id).and_then(|p| p.club_id) else { return vec![] };
    let mut v: Vec<(i32, Id)> = world
        .squad(club)
        .filter(|p| p.id != id)
        .map(|p| {
            let r = relations::get(world, career, Who::Player(id), Who::Player(p.id));
            (i32::from(r.trust) - i32::from(r.rivalry) + (p.id % 7) as i32, p.id)
        })
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(*x));
    v.into_iter().take(n).map(|(_, p)| Author::Player(p)).collect()
}

/// The career club's people named in `text` by handle or surname.
fn named_in(world: &World, career: &Career, text: &str) -> Vec<Author> {
    let lower = text.to_lowercase();
    let mut out = Vec::new();
    for p in world.squad(career.club_id) {
        let h = handle(world, career, Author::Player(p.id)).to_lowercase();
        let last = p.person.last_name.to_lowercase();
        if lower.contains(&h) || (last.chars().count() >= 4 && lower.split(|c: char| !c.is_alphanumeric()).any(|w| w == last)) {
            out.push(Author::Player(p.id));
        }
        if out.len() >= 4 {
            break;
        }
    }
    for s in world.staff.iter().filter(|s| s.club_id == Some(career.club_id)) {
        let last = s.person.last_name.to_lowercase();
        if last.chars().count() >= 4 && lower.split(|c: char| !c.is_alphanumeric()).any(|w| w == last) {
            out.push(Author::Staff(s.id));
        }
    }
    out
}

fn cast_text(cast: &[Member]) -> String {
    cast.iter().map(|m| format!("- {}", m.line)).collect::<Vec<_>>().join("\n")
}

// ------------------------------------------------------------ answers

/// A model's answer, as JSON (see the `apply_*` functions for the keys).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    pub v: Map<String, Value>,
}

/// Reads an answer: the first JSON object in the text (thinking removed).
/// None when there is none, or it has no words in it.
pub fn parse(raw: &str) -> Option<Answer> {
    let s = crate::talk::model_text::strip_thinking(raw);
    let useful = |a: &Answer| !a.text().trim().is_empty() || a.v.contains_key("read_as");
    let v = crate::talk::model_text::find_json::<Value>(&s, |v| v.as_object().is_some_and(|o| useful(&Answer { v: o.clone() })))?;
    // Words, or at least a reading of what was written (a post may get no comments).
    Some(Answer { v: v.as_object()?.clone() })
}

fn str_of(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) => {
            let s = s.trim();
            (!s.is_empty() && s != "null" && s != "none").then(|| s.to_string())
        }
        _ => None,
    }
}

fn num_of(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().trim_start_matches('+').parse::<f64>().ok(),
        _ => None,
    }
    .filter(|x| x.is_finite())
}

/// The fields that hold words people will read.
const WORD_KEYS: &[&str] = &["reply", "text"];
/// The lists whose items hold words.
const LIST_KEYS: &[&str] = &["others", "reactions", "replies"];

impl Answer {
    /// Every word shown to the player (and the photo scene), for the name check.
    pub fn text(&self) -> String {
        let mut out: Vec<String> = WORD_KEYS.iter().filter_map(|k| str_of(self.v.get(*k))).collect();
        for k in LIST_KEYS {
            if let Some(Value::Array(a)) = self.v.get(*k) {
                out.extend(a.iter().filter_map(|x| str_of(x.get("text"))));
            }
        }
        if let Some(s) = self.v.get("photo").and_then(|p| str_of(p.get("scene"))) {
            out.push(s);
        }
        out.join(" ")
    }

    fn each_text(&mut self, f: &dyn Fn(&str) -> String) {
        for k in WORD_KEYS {
            if let Some(Value::String(s)) = self.v.get_mut(*k) {
                *s = f(s);
            }
        }
        for k in LIST_KEYS {
            if let Some(Value::Array(a)) = self.v.get_mut(*k) {
                for x in a.iter_mut() {
                    if let Some(Value::String(s)) = x.get_mut("text") {
                        *s = f(s);
                    }
                }
            }
        }
        if let Some(Value::String(s)) = self.v.get_mut("photo").and_then(|p| p.get_mut("scene")) {
            *s = f(s);
        }
    }

    /// Drops the sentences that still name people the save does not know.
    pub fn strip(&mut self, bad: &[String]) {
        if bad.is_empty() {
            return;
        }
        self.each_text(&|s| grounding::strip(s, bad));
    }

    /// Drops the sentences that only repeat what was said before.
    pub fn drop_repeats(&mut self, earlier: &[String]) {
        if earlier.is_empty() {
            return;
        }
        self.each_text(&|s| if fresh::is_repeat(s, earlier) { fresh::new_part(s, earlier) } else { s.to_string() });
    }

    fn reply(&self) -> Option<String> {
        str_of(self.v.get("reply")).and_then(|t| words::clean(&t, 140))
    }

    fn word(&self, k: &str) -> Option<String> {
        str_of(self.v.get(k)).map(|s| s.to_lowercase())
    }

    fn tone(&self) -> Option<Tone> {
        self.word("tone").and_then(|t| tone_of(&t))
    }

    /// The `changes` object: Ok(None) when there is none, Err when it is broken.
    fn changes(&self) -> Result<Option<&Map<String, Value>>, ()> {
        match self.v.get("changes") {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Object(m)) => Ok(Some(m)),
            _ => Err(()),
        }
    }

    fn list(&self, k: &str) -> Vec<(String, String, Option<String>, Option<Tone>)> {
        let Some(Value::Array(a)) = self.v.get(k) else { return vec![] };
        a.iter()
            .filter_map(|x| {
                let who = str_of(x.get("who"))?;
                let text = str_of(x.get("text")).and_then(|t| words::clean(&t, 160))?;
                let to = str_of(x.get("to"));
                let tone = str_of(x.get("tone")).and_then(|t| tone_of(&t.to_lowercase()));
                Some((who, text, to, tone))
            })
            .collect()
    }
}

fn tone_of(t: &str) -> Option<Tone> {
    Some(match t {
        "happy" | "warm" | "excited" => Tone::Happy,
        "proud" => Tone::Proud,
        "sad" => Tone::Sad,
        "angry" | "annoyed" => Tone::Angry,
        "cryptic" | "evasive" => Tone::Cryptic,
        "funny" | "banter" | "joking" => Tone::Funny,
        "critical" => Tone::Critical,
        "neutral" | "calm" => Tone::Neutral,
        _ => return None,
    })
}

// ------------------------------------------------------------ caps

use super::rules::take;

/// What the model may change for one person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Morale,
    Relationship,
    Respect,
    Happiness,
}

impl Key {
    fn name(self) -> &'static str {
        match self {
            Key::Morale => "morale",
            Key::Relationship => "relationship",
            Key::Respect => "respect",
            Key::Happiness => "happiness",
        }
    }
    fn caps(self) -> (f64, f64) {
        match self {
            Key::Morale => (f64::from(MORALE()), f64::from(DAY_MORALE())),
            Key::Relationship => (f64::from(RELATIONSHIP()), f64::from(DAY_RELATIONSHIP())),
            Key::Respect => (f64::from(RESPECT()), f64::from(DAY_RESPECT())),
            Key::Happiness => (f64::from(HAPPINESS()), f64::from(DAY_HAPPINESS())),
        }
    }
}

/// What may change for this person, and whether a state may start.
fn keys_for(world: &World, career: &Career, a: Author) -> (Vec<Key>, bool) {
    if own_player(world, career, a).is_some() {
        return (vec![Key::Morale, Key::Relationship, Key::Respect, Key::Happiness], true);
    }
    match a {
        Author::Staff(_) | Author::Owner(_) | Author::Journalist(_) | Author::Agent(_) | Author::Player(_) => (vec![Key::Relationship, Key::Respect], false),
        _ => (vec![], false),
    }
}

const STATES: &[(&str, S)] =
    &[("confidence_boost", S::ConfidenceBoost), ("rattled", S::Rattled), ("frustrated", S::Frustrated), ("point_to_prove", S::PointToProve)];

fn range(cap: f64) -> String {
    format!("-{cap:.0} to {cap:.0}")
}

fn person_rules(keys: &[Key], state: bool) -> Vec<String> {
    let mut v: Vec<String> = keys
        .iter()
        .map(|k| {
            let what = match k {
                Key::Morale => "how this changes their mood right now",
                Key::Relationship => "how much they trust and like the manager",
                Key::Respect => "how much they respect the manager as a professional",
                Key::Happiness => "a lasting change in how happy they are at the club; only for things that really matter",
            };
            format!("\"{}\": {} ({what})", k.name(), range(k.caps().0))
        })
        .collect();
    if state {
        v.push(
            "\"state\": \"confidence_boost\" (public praise really lifted them), \"rattled\" (public criticism shook them), \"frustrated\", \
             \"point_to_prove\" (criticism fires them up), \"eased\" (a kind word eased what is on their mind), or null"
                .into(),
        );
    }
    v
}

fn sign(x: f64) -> &'static str {
    if x > 0.0 {
        "up"
    } else {
        "down"
    }
}

/// Applies one person's changes. Returns lines for the player, in FM words.
#[allow(clippy::too_many_arguments)]
fn apply_person(world: &World, career: &mut Career, a: Author, ch: &Map<String, Value>, why: &str, salt: &str, hint: Option<S>, out: &mut Vec<String>) {
    let (keys, state_ok) = keys_for(world, career, a);
    let Some(who) = a.who() else { return };
    let nm = name(world, career, a);
    for k in keys {
        let Some(x) = ch.get(k.name()).and_then(num_of) else { continue };
        let (turn, day) = k.caps();
        let x = take(career, &format!("{}:{}", a.key(), k.name()), x, turn, day, false);
        if x == 0.0 {
            continue;
        }
        let xi = x as i32;
        match k {
            Key::Morale => {
                if let Some(pid) = own_player(world, career, a) {
                    career.talk.shift_mood(pid, xi);
                    out.push(format!("{nm}'s morale went {}.", sign(x)));
                }
            }
            Key::Relationship => {
                relations::adjust(career, who, Who::User, xi, 0, 0);
                out.push(if x > 0.0 { format!("Your relationship with {nm} improved.") } else { format!("Your relationship with {nm} suffered.") });
            }
            Key::Respect => {
                relations::adjust(career, who, Who::User, 0, xi, 0);
                out.push(if x > 0.0 { format!("{nm} respects you a little more.") } else { format!("{nm} respects you a little less.") });
            }
            Key::Happiness => {
                if let Some(pid) = own_player(world, career, a) {
                    let g = career.talk.glow.entry(pid).or_default();
                    *g = (i32::from(*g) + xi).clamp(-30, 30) as i8;
                    out.push(if x > 0.0 { format!("{nm} feels more settled at the club.") } else { format!("{nm} is less happy at the club.") });
                }
            }
        }
    }
    if !state_ok {
        return;
    }
    let Some(st) = str_of(ch.get("state")).map(|s| s.to_lowercase()) else { return };
    let Some(pid) = own_player(world, career, a) else { return };
    let Some(pl) = world.player(pid).cloned() else { return };
    if st == "eased" {
        if let Some(h) = hint.filter(|h| matches!(h, S::Homesick | S::Frustrated | S::FamilyWorries | S::Burnout | S::Distracted)) {
            if crate::career::pds::clear(career, pid, h, why) {
                out.push(format!("Your words eased something on {nm}'s mind."));
            }
        }
        return;
    }
    let Some((_, kind)) = STATES.iter().find(|(k, _)| *k == st) else { return };
    let started = if *kind == S::ConfidenceBoost {
        crate::career::pds::try_put(world, career, &pl, *kind, 1.0, why, Some("you".into()), salt)
    } else {
        crate::career::pds::put(world, career, &pl, *kind, 1.0, why, Some("you".into()))
    };
    if started {
        out.push(match kind {
            S::ConfidenceBoost => format!("{nm} is buzzing after that."),
            S::Rattled => format!("{nm} looks rattled."),
            S::Frustrated => format!("{nm} is frustrated."),
            _ => format!("{nm} wants to prove you wrong."),
        });
    }
}

fn fan_mood(career: &mut Career, x: f64, turn: f64, day: f64, out: &mut Vec<String>) {
    let x = take(career, "fans:mood", x, turn, day, false);
    if x == 0.0 {
        return;
    }
    crate::career::supporters::nudge_fan_mood(career, x as i32);
    crate::career::supporters::update_fan_stances(career, career.club_id, x as i32, false, None);
    out.push(if x > 0.0 { "The fans liked that.".into() } else { "The fans did not like that.".into() });
}

fn board(career: &mut Career, x: f64, out: &mut Vec<String>) {
    let x = take(career, "board:confidence", x, f64::from(BOARD()), f64::from(DAY_BOARD()), true);
    if x == 0.0 {
        return;
    }
    let club = career.club_id;
    crate::career::board::shift_confidence(career, club, x as f32, "Your Kickfeed post");
    out.push(if x > 0.0 { "The board approved.".into() } else { "The board did not enjoy reading that.".into() });
}

fn later(career: &Career, minute: u16, salt: u32, span: u16) -> u16 {
    let add = 3 + (crate::rng::hash_str(&format!("{}-{salt}", career.seed)) % u64::from(span.max(1))) as u16;
    minute.saturating_add(add).min(23 * 60 + 59)
}

fn system_for(world: &World, career: &Career, a: Author) -> String {
    grounding::with_rule(format!(
        "{}\nYou are on Kickfeed, a football social network where everyone can read what you write. Write like a real person on social media: short, \
         natural, in your own voice, at most two emojis, no hashtags unless they fit.",
        words::persona(world, career, a)
    ))
}

fn read_as_line() -> &'static str {
    "\"read_as\": how you took it: \"praise\", \"support\", \"banter\", \"criticism\", \"sarcasm\", \"mixed\" or \"neutral\""
}

fn judge_line() -> &'static str {
    "Judge what was meant, not single words: sarcasm or a backhanded line is not praise, and criticism in public stings more than in private. \
     Saying the same thing again and again works less each time. Most posts and comments change little; big swings are for big moments. \
     Use 0 or leave a key out when nothing changed."
}

/// The thread so far as a labelled record (never as chat turns).
fn thread_record(world: &World, career: &Career, p: &super::Post, n: usize) -> String {
    let lines: Vec<(String, String)> = p
        .comments
        .iter()
        .rev()
        .take(n)
        .rev()
        .map(|c| (format!("{} ({})", name(world, career, c.by), handle(world, career, c.by)), short(&c.text, 160)))
        .collect();
    if lines.is_empty() {
        return "No comments yet.".into();
    }
    fresh::transcript("Comments so far", &lines)
}

// ------------------------------------------------------------ your comments

/// What to send the model when the human player comments.
#[derive(Debug, Clone, Serialize)]
pub struct CommentPlan {
    pub post: u32,
    /// Who answers: the post's author, or the person whose comment you answered.
    pub speaker: Author,
    pub reply_to: Option<u32>,
    pub system: String,
    pub user: String,
    pub cast: Vec<Member>,
    /// What the speaker said lately: an answer repeating it is asked again.
    pub earlier: Vec<String>,
}

fn says(s: Option<Say>) -> &'static str {
    match s {
        Some(Say::Praise) => " (they marked it as praise)",
        Some(Say::Support) => " (they marked it as support)",
        Some(Say::Banter) => " (they marked it as banter)",
        Some(Say::Criticise) => " (they marked it as criticism)",
        _ => "",
    }
}

fn checked(career: &Career, post: u32, text: &str) -> Result<super::Post, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Write something first.".into());
    }
    if text.chars().count() > 280 {
        return Err("Keep it under 280 characters.".into());
    }
    let p = career.kickfeed.post(post).cloned().ok_or("That post is gone.")?;
    if p.deleted.is_some() {
        return Err("That post was deleted.".into());
    }
    Ok(p)
}

/// The plan for an AI-led answer to the human player's comment. None when
/// nobody would answer (a comment under your own post that answers nobody):
/// the classic rules then run.
pub fn comment_plan(world: &World, career: &Career, post: u32, text: &str, reply_to: Option<u32>, hint: Option<Say>) -> Result<Option<CommentPlan>, String> {
    let p = checked(career, post, text)?;
    let to = reply_to.and_then(|r| p.comments.iter().find(|c| c.id == r)).filter(|c| c.by != Author::User);
    let speaker = match to {
        Some(c) => c.by,
        None if p.by == Author::User => return Ok(None),
        None => p.by,
    };
    if speaker == Author::User {
        return Ok(None);
    }
    let mut cast = Vec::new();
    // Bystanders who may join in: tagged people, the author, teammates.
    for t in p.tags.iter().copied().chain([p.by]) {
        push(&mut cast, world, career, t, Some(speaker));
    }
    for c in p.comments.iter().rev().take(6) {
        push(&mut cast, world, career, c.by, Some(speaker));
    }
    for m in mates(world, career, speaker, 2) {
        push(&mut cast, world, career, m, Some(speaker));
    }
    let club = super::club_of(world, career, p.by).unwrap_or(career.club_id);
    for f in super::fans_of_now(career, club).into_iter().take(2) {
        push(&mut cast, world, career, Author::Fan(f), Some(speaker));
    }
    cast.retain(|m| m.who != speaker);
    cast.truncate(8);

    let (keys, state) = keys_for(world, career, speaker);
    let mut allowed = person_rules(&keys, state);
    allowed.push(format!("\"fan_mood\": {} (how your fans take the exchange)", range(f64::from(FAN_MOOD()))));
    let rival = super::club_of(world, career, speaker).is_some_and(|c| c != career.club_id) && matches!(speaker, Author::Staff(_) | Author::Player(_));
    if rival {
        allowed.push("\"rival_fired_up\": true if the manager's words wind your team up before you meet them; else false".into());
    }
    let me = handle(world, career, Author::User);
    let my_name = name(world, career, Author::User);
    let mut user = format!(
        "{} posted on Kickfeed ({}): \"{}\"\nWhat it was about: {}\n{}\n",
        name(world, career, p.by),
        p.kind.label(),
        short(&p.text, 280),
        if p.topic.is_empty() { p.kind.label().to_string() } else { short(&p.topic, 200) },
        thread_record(world, career, &p, 8),
    );
    if let Some(c) = to {
        user.push_str(&format!("{} wrote: \"{}\"\n", name(world, career, c.by), short(&c.text, 160)));
    }
    user.push_str(&format!(
        "Now {my_name} ({me}), the manager of {}, replied to you{}: \"{}\"\n",
        world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("the club"),
        says(hint),
        text.trim()
    ));
    if let Some(who) = speaker.who() {
        if super::club_of(world, career, speaker) == Some(career.club_id) {
            let focus = crate::talk::role_brief::BriefFocus { social: true, morale: true, ..Default::default() };
            user.push_str(&format!("Your situation: {}\n", prompt::situation_focused(world, career, who, focus, false)));
        }
    }
    if p.hint.is_some() && speaker == p.by {
        user.push_str("Something is on your mind that you have not said in public.\n");
    }
    if club == career.club_id {
        if let Some(lore) = crate::career::supporters::prompt_memory_line(career, club) {
            user.push_str(&format!("{lore}\n"));
        }
    }
    user.push_str(&format!(
        "\nYou decide how you react, from who you are, how you feel and what has happened. {}\nAllowed changes:\n{}\n",
        judge_line(),
        allowed.iter().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n")
    ));
    let n = REACTIONS();
    if n > 0 && !cast.is_empty() {
        user.push_str(&format!("Others who may also reply (at most {n}, only if they really would; use their handle):\n{}\n", cast_text(&cast)));
    }
    user.push_str(&format!(
        "Answer with JSON only: {{\"reply\": \"your reply comment, one short line, at most 140 characters (empty to ignore it)\", {}, \
         \"tone\": \"happy|proud|sad|angry|cryptic|funny|neutral|critical\", \"changes\": {{...}}, \
         \"others\": [{{\"who\": \"@handle\", \"text\": \"...\"}}], \
         \"liked\": true or false (do you press like on the comment), \"liked_by\": [\"@handle of the others who would like it\"]}}",
        read_as_line()
    ));
    let earlier = words::said_by(&career.kickfeed, speaker, 20);
    Ok(Some(CommentPlan { post, speaker, reply_to: to.map(|c| c.id), system: system_for(world, career, speaker), user, cast, earlier }))
}

/// Who the model said liked your comment: the speaker (`liked`) and the
/// others it named (`liked_by`), only people in the cast.
fn ai_likers(world: &World, career: &Career, plan: &CommentPlan, ans: &Answer) -> Vec<Author> {
    let mut out = Vec::new();
    if matches!(ans.v.get("liked"), Some(Value::Bool(true))) || ans.word("liked").as_deref() == Some("true") {
        out.push(plan.speaker);
    }
    if let Some(Value::Array(a)) = ans.v.get("liked_by") {
        for w in a.iter().filter_map(|x| str_of(Some(x))) {
            if let Some(who) = find(&plan.cast, world, career, &w) {
                if !out.contains(&who) {
                    out.push(who);
                }
            }
        }
    }
    out.truncate(8);
    out
}

/// What a comment or post did.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Done {
    pub said: String,
    /// The verdict could not be read, so nothing changed.
    pub broken: bool,
}

fn tone_from(read_as: Option<&str>, hint: Option<Say>) -> Tone {
    match read_as {
        Some("praise") => Tone::Proud,
        Some("support") => Tone::Sad,
        Some("banter") => Tone::Funny,
        Some("criticism" | "sarcasm") => Tone::Critical,
        Some(_) => Tone::Neutral,
        None => match hint {
            Some(Say::Praise) => Tone::Proud,
            Some(Say::Support) => Tone::Sad,
            Some(Say::Banter) => Tone::Funny,
            Some(Say::Criticise) => Tone::Critical,
            _ => Tone::Neutral,
        },
    }
}

/// Posts the human player's comment and applies the model's answer: the
/// reply, the verdict (inside the caps) and any bystanders' replies.
pub fn apply_comment(world: &World, career: &mut Career, plan: &CommentPlan, text: &str, hint: Option<Say>, ans: &Answer) -> Result<Done, String> {
    let p = checked(career, plan.post, text)?;
    let minute = crate::career::agenda::minute(career);
    let read_as = ans.word("read_as");
    let reading = super::rules::read(text);
    let tone = if reading.abuse.is_some() { Tone::Angry } else { tone_from(read_as.as_deref(), hint) };
    let cid = super::react::comment(career, plan.post, Author::User, text.trim().to_string(), tone, minute, plan.reply_to).ok_or("That post is gone.")?;
    // Your own comment is not dated on the post's day.
    if let Some(c) = career.kickfeed.post_mut(plan.post).and_then(|x| x.comments.iter_mut().find(|c| c.id == cid)) {
        c.d = career.date;
        c.likes = 0;
    }
    super::react::user_comment_wave(world, career, plan.post, cid, &ai_likers(world, career, plan, ans));
    let mut out: Vec<String> = Vec::new();
    let mut broken = false;
    match ans.changes() {
        Ok(Some(ch)) => {
            let salt = format!("kf-led-{cid}");
            let why = "what you wrote on Kickfeed";
            apply_person(world, career, plan.speaker, ch, why, &salt, if plan.speaker == p.by { p.hint } else { None }, &mut out);
            if let Some(x) = ch.get("fan_mood").and_then(num_of) {
                fan_mood(career, x, f64::from(FAN_MOOD()), f64::from(DAY_FAN_MOOD()), &mut out);
            }
            if ch.get("rival_fired_up").and_then(Value::as_bool) == Some(true) {
                if let Some(club) = super::club_of(world, career, plan.speaker).filter(|c| *c != career.club_id) {
                    if crate::career::pds::put_team(career, club, S::RivalFiredUp, 1.0, "the other manager answered back on Kickfeed") {
                        out.push(format!("{} are fired up by your words.", world.club(club).map(|c| c.short_name.as_str()).unwrap_or("They")));
                    }
                }
            }
        }
        Ok(None) => {}
        Err(()) => broken = true,
    }
    remember(world, career, plan.speaker, read_as.as_deref());
    // Swearing and the officials: the same floor as with the AI off.
    let targets = super::rules::targets(world, career, &p, plan.reply_to, &[]);
    super::rules::apply_words(world, career, &reading, &targets, false, &mut out);
    // The answer.
    let mut last = cid;
    if let Some(r) = ans.reply() {
        let rt = ans.tone().unwrap_or(Tone::Neutral);
        if let Some(rid) = super::react::comment(career, plan.post, plan.speaker, r, rt, later(career, minute, cid, 30), Some(cid)) {
            mark_ai(career, plan.post, rid);
            last = rid;
        }
    }
    others(world, career, plan.post, &plan.cast, ans, "others", plan.speaker, last, minute);
    if broken {
        out.push("The AI's verdict could not be read, so nothing changed.".into());
    }
    Ok(Done { said: if out.is_empty() { "Comment posted.".into() } else { out.join(" ") }, broken })
}

fn mark_ai(career: &mut Career, post: u32, cid: u32) {
    let today = career.date;
    if let Some(c) = career.kickfeed.post_mut(post).and_then(|x| x.comments.iter_mut().find(|c| c.id == cid)) {
        c.words = Words::Ai;
        c.d = today;
    }
}

/// Memories and public facts the way the classic rules leave them.
fn remember(world: &World, career: &mut Career, a: Author, read_as: Option<&str>) {
    let Some(pid) = own_player(world, career, a) else { return };
    let who = Who::Player(pid);
    match read_as {
        Some("praise" | "support") => memory::remember(career, who, Mem::Praise, &[Who::User], "backed in public on Kickfeed", 2, 4),
        Some("criticism" | "sarcasm") => {
            memory::remember(career, who, Mem::Criticism, &[Who::User], "criticised in public on Kickfeed", -4, 7);
            let full = world.player(pid).map(|p| p.person.full_name()).unwrap_or_default();
            career.talk.add(
                career.date,
                crate::talk::facts::Draft::new(
                    crate::talk::Topic::Media,
                    crate::talk::Scope::Public,
                    2,
                    format!("The manager criticised {full} in public on Kickfeed."),
                )
                .about(who)
                .about(Who::User)
                .club(career.club_id),
            );
        }
        _ => {}
    }
}

/// Replies by other people in the cast (never you, never `skip` twice).
#[allow(clippy::too_many_arguments)]
fn others(world: &World, career: &mut Career, post: u32, cast: &[Member], ans: &Answer, key: &str, skip: Author, to: u32, minute: u16) {
    let mut n = 0;
    let mut said: Vec<Author> = Vec::new();
    for (i, (who, text, _, tone)) in ans.list(key).into_iter().enumerate() {
        if n >= REACTIONS() {
            break;
        }
        let Some(a) = find(cast, world, career, &who) else { continue };
        if a == skip || a == Author::User || said.contains(&a) {
            continue;
        }
        let m = later(career, minute, to.wrapping_add(i as u32 * 31), 90);
        if let Some(id) = super::react::comment(career, post, a, text, tone.unwrap_or(Tone::Neutral), m, Some(to)) {
            mark_ai(career, post, id);
            said.push(a);
            n += 1;
        }
    }
}

// ------------------------------------------------------------ your posts

/// What to send the model when the human player posts.
#[derive(Debug, Clone, Serialize)]
pub struct PostPlan {
    pub system: String,
    pub user: String,
    pub cast: Vec<Member>,
    /// Own-club people the post can move (tagged or named).
    pub people: Vec<Author>,
    pub earlier: Vec<String>,
}

fn kind_hint(k: Option<super::react::OwnKind>) -> &'static str {
    use super::react::OwnKind as O;
    match k {
        Some(O::Praise) => " They chose \"praise a player\".",
        Some(O::Thanks) => " They chose \"thank the fans\".",
        Some(O::ReplyCritics) => " They chose \"answer critics\".",
        Some(O::Tease) => " They chose \"tease a signing\".",
        Some(O::Criticise) => " They chose \"criticise\".",
        _ => "",
    }
}

/// The plan for an AI-led reading of the human player's own post.
pub fn post_plan(world: &World, career: &Career, kind: Option<super::react::OwnKind>, text: &str, tags: &[Author], photo: bool) -> Result<PostPlan, String> {
    let text = super::rules::text_ok(text)?;
    super::rules::burst(career)?;
    let mut people: Vec<Author> = tags.iter().copied().filter(|t| keys_for(world, career, *t).0.len() > 2 || matches!(t, Author::Staff(_))).collect();
    for a in named_in(world, career, text) {
        if !people.contains(&a) {
            people.push(a);
        }
    }
    people.retain(|a| super::club_of(world, career, *a) == Some(career.club_id));
    people.truncate(4);
    let mut cast = Vec::new();
    for a in tags.iter().copied().chain(people.iter().copied()) {
        push(&mut cast, world, career, a, None);
    }
    if let Some(c) = crate::talk::chat::captain(world, career) {
        push(&mut cast, world, career, Author::Player(c), None);
    }
    if let Some(o) = world.club(career.club_id).map(|c| c.owner_id).filter(|o| world.owner(*o).is_some()) {
        push(&mut cast, world, career, Author::Owner(o), None);
    }
    // The next opponent's manager and a couple of reporters.
    let next = career.next_fixture().cloned();
    if let Some(f) = &next {
        let other = if f.home == career.club_id { f.away } else { f.home };
        if let Some(m) = world.staff.iter().find(|s| s.club_id == Some(other) && s.role == crate::model::StaffRole::Manager) {
            push(&mut cast, world, career, Author::Staff(m.id), None);
        }
    }
    if !world.journalists.is_empty() {
        let i = (crate::rng::hash_str(&format!("{}-{}", career.seed, career.date)) as usize) % world.journalists.len();
        push(&mut cast, world, career, Author::Journalist(world.journalists[i].id), None);
    }
    for f in super::fans_of_now(career, career.club_id).into_iter().take(3) {
        push(&mut cast, world, career, Author::Fan(f), None);
    }
    cast.truncate(10);

    let me = name(world, career, Author::User);
    let club = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();
    let mut user = format!("{me}, the manager of {club}, just posted on Kickfeed:{} \"{text}\"\n", kind_hint(kind));
    if !tags.is_empty() {
        user.push_str(&format!("Tagged: {}\n", tags.iter().map(|t| handle(world, career, *t)).collect::<Vec<_>>().join(", ")));
    }
    let mut ctx: Vec<String> = Vec::new();
    ctx.push(format!("Fan mood: {} ({}).", super::view::fan_word(career.kickfeed.fan_mood), career.kickfeed.fan_mood));
    if let Some(lore) = crate::career::supporters::prompt_memory_line(career, career.club_id) {
        ctx.push(lore);
    }
    if let Some(cs) = career.clubs.get(&career.club_id) {
        ctx.push(format!("Board confidence: {:.0}/100.", cs.board_confidence));
    }
    if let Some(f) = &next {
        let other = if f.home == career.club_id { f.away } else { f.home };
        ctx.push(format!("Next match: {} against {} on {}.", f.kind_word(), world.club(other).map(|c| c.name.as_str()).unwrap_or("?"), f.date));
    }
    let recent: Vec<String> = career
        .kickfeed
        .posts
        .iter()
        .rev()
        .filter(|p| p.by == Author::User && p.deleted.is_none())
        .take(3)
        .map(|p| format!("{}: \"{}\"", p.d, short(&p.text, 120)))
        .collect();
    if !recent.is_empty() {
        ctx.push(format!("Their last posts: {}.", recent.join("; ")));
    }
    if let Some(t) = career.kickfeed.thanked {
        ctx.push(format!("They last thanked the fans on {t}."));
    }
    user.push_str(&ctx.join(" "));
    user.push('\n');
    let mut rules = vec![
        format!("\"fan_mood\": {} (how the fans take it)", range(f64::from(FAN_MOOD()))),
        format!("\"board_confidence\": -{b:.1} to {b:.1} (only if the post touches the board, the owner or the club's ambitions)", b = BOARD()),
        "\"pledge\": \"win\" if it clearly promises to win the next match, \"signing\" if it clearly teases a new signing; else null".into(),
    ];
    if !people.is_empty() {
        let (k, s) = (vec![Key::Morale, Key::Relationship, Key::Respect, Key::Happiness], true);
        rules.push(format!(
            "\"people\": a list with one entry per person the post is about, from {}: {{\"who\": \"@handle\", {}}}",
            people.iter().map(|a| handle(world, career, *a)).collect::<Vec<_>>().join(", "),
            person_rules(&k, s).join(", ")
        ));
    }
    let photo_line = if photo {
        format!(
            "\n\"photo\": the photo for the post, for a photographer: {{\"scene\": \"the shot (wide, medium or over-the-shoulder), the body pose and what the hands are doing, the clothes, the place and the light, in at most 40 words, no names\", \
             \"with\": [up to {} handles from the people below who are in the photo with the manager]}}",
            PHOTO_PEOPLE().saturating_sub(1)
        )
    } else {
        String::new()
    };
    user.push_str(&format!(
        "\nDecide how this lands: with the fans, the board and the people it is about. {}\nAllowed changes:\n{}\n\
         People who may react in the comments (at most {}, only if they really would; use their handle):\n{}\n\
         Answer with JSON only: {{\"read_as\": \"status|praise|thanks|reply_critics|tease|criticism|promise\", \"changes\": {{...}}, \
         \"reactions\": [{{\"who\": \"@handle\", \"text\": \"one short comment\", \"tone\": \"happy|proud|sad|angry|funny|neutral|critical\"}}]{}}}{photo_line}",
        judge_line(),
        rules.iter().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n"),
        REACTIONS(),
        cast_text(&cast),
        if photo { ", \"photo\": {...}" } else { "" },
    ));
    let system = grounding::with_rule(
        "You are the voice of Kickfeed, a football social network. You read what a football manager posts and judge, like the real public would, how \
         the fans, the board and the people in the post take it, and you write the comments real people would leave."
            .to_string(),
    );
    let earlier = words::said_by(&career.kickfeed, Author::User, 6);
    Ok(PostPlan { system, user, cast, people, earlier })
}

/// Publishes the human player's post and applies the model's reading of it.
#[allow(clippy::too_many_arguments)]
pub fn apply_post(
    world: &World,
    career: &mut Career,
    plan: &PostPlan,
    kind: Option<super::react::OwnKind>,
    text: &str,
    tags: Vec<Author>,
    photo: bool,
    ans: &Answer,
) -> Result<(u32, Done), String> {
    let text = super::rules::text_ok(text)?;
    super::rules::burst(career)?;
    let minute = crate::career::agenda::minute(career);
    let read_as = ans.word("read_as");
    let reading = super::rules::read(text);
    let (pk, tone, imp) = match read_as.as_deref() {
        _ if reading.rant() => (K::Rant, Tone::Angry, 7),
        Some("praise") => (K::Praise, Tone::Proud, 5),
        Some("thanks") => (K::Thanks, Tone::Happy, 4),
        Some("reply_critics") => (K::ReplyCritics, Tone::Angry, 5),
        Some("tease") => (K::Tease, Tone::Happy, 6),
        Some("criticism") => (K::Status, Tone::Critical, 5),
        Some("promise") => (K::Status, Tone::Proud, 5),
        _ => match kind {
            Some(super::react::OwnKind::Praise) => (K::Praise, Tone::Proud, 5),
            Some(super::react::OwnKind::Thanks) => (K::Thanks, Tone::Happy, 4),
            Some(super::react::OwnKind::ReplyCritics) => (K::ReplyCritics, Tone::Angry, 5),
            Some(super::react::OwnKind::Tease) => (K::Tease, Tone::Happy, 6),
            Some(super::react::OwnKind::Criticise) => (K::Status, Tone::Critical, 5),
            _ => (K::Status, Tone::Neutral, 4),
        },
    };
    let mut full = text.to_string();
    for t in &tags {
        let h = handle(world, career, *t);
        if !full.to_lowercase().contains(&h.to_lowercase()) && full.chars().count() + h.chars().count() < 280 {
            full = format!("{full} {h}");
        }
    }
    let mut d = Draft::new(Author::User, pk, tone, full.as_str(), imp).at(minute).topic(text);
    for t in &tags {
        d = d.tag(*t);
    }
    if photo {
        let ph = ans.v.get("photo");
        let scene = ph.and_then(|p| str_of(p.get("scene"))).map(|s| short(&s, 300));
        d = d.photo(
            Author::User,
            "candid",
            scene
                .clone()
                .unwrap_or_else(|| "the manager standing on the touchline of the training ground, arms folded, watching a session, overcast daylight".into()),
        );
        if let Some(x) = d.photo.as_mut() {
            x.ai_scene = scene.is_some();
            x.with = photo_people(world, career, &plan.cast, ph, Author::User);
        }
    }
    let id = publish(world, career, d);
    let mut out: Vec<String> = Vec::new();
    let mut broken = false;
    match ans.changes() {
        Ok(Some(ch)) => {
            if let Some(x) = ch.get("fan_mood").and_then(num_of) {
                fan_mood(career, x, f64::from(FAN_MOOD()), f64::from(DAY_FAN_MOOD()), &mut out);
            }
            if let Some(x) = ch.get("board_confidence").and_then(num_of) {
                board(career, x, &mut out);
            }
            match str_of(ch.get("pledge")).map(|s| s.to_lowercase()).as_deref() {
                Some("win") => super::rules::pledge_win(career, id, &mut out),
                Some("signing") => super::rules::pledge_signing(career, id, &mut out),
                _ => {}
            }
            if let Some(Value::Array(list)) = ch.get("people") {
                for x in list.iter().take(4) {
                    let Some(o) = x.as_object() else {
                        broken = true;
                        continue;
                    };
                    let Some(a) = str_of(o.get("who")).and_then(|w| find(&plan.cast, world, career, &w)).filter(|a| plan.people.contains(a)) else { continue };
                    let salt = format!("kf-own-{id}-{}", a.key());
                    apply_person(world, career, a, o, "your Kickfeed post", &salt, None, &mut out);
                    remember(world, career, a, read_as.as_deref());
                }
            }
        }
        Ok(None) => {}
        Err(()) => broken = true,
    }
    // The promise floor, as with the AI off: a post that promises a win or
    // teases a signing is held to it even when the model's changes leave it out.
    let pledged = |c: &Career, kind: &str| c.kickfeed.pledges.iter().any(|p| p.post == id && p.kind == kind);
    if reading.promise && !pledged(career, "win") {
        super::rules::pledge_win(career, id, &mut out);
    }
    if pk == K::Tease && !pledged(career, "tease") {
        super::rules::pledge_signing(career, id, &mut out);
    }
    if read_as.as_deref() == Some("thanks") {
        career.kickfeed.thanked = Some(career.date);
    }
    // Swearing and the officials: the same floor as with the AI off (the
    // model judges what the board makes of it). Each player once, tagged or named.
    let mut at: Vec<Author> = Vec::new();
    for a in tags.iter().copied().chain(plan.people.iter().copied()) {
        if !at.contains(&a) && own_player(world, career, a).is_some() {
            at.push(a);
        }
    }
    super::rules::apply_words(world, career, &reading, &at, false, &mut out);
    // Comments by people who would react.
    let mut n = 0;
    let mut said: Vec<Author> = Vec::new();
    for (i, (who, t, _, tn)) in ans.list("reactions").into_iter().enumerate() {
        if n >= REACTIONS() {
            break;
        }
        let Some(a) = find(&plan.cast, world, career, &who) else { continue };
        if said.contains(&a) {
            continue;
        }
        if let Some(cid) = super::react::comment(career, id, a, t, tn.unwrap_or(Tone::Neutral), later(career, minute, id + i as u32 * 17, 120), None) {
            mark_ai(career, id, cid);
            said.push(a);
            n += 1;
        }
    }
    let gain = (career.kickfeed.post(id).map(|p| p.fan_likes).unwrap_or(0) / 8).max(10);
    career.kickfeed.followers += gain;
    if broken {
        out.push("The AI's verdict could not be read, so nothing changed.".into());
    }
    Ok((id, Done { said: if out.is_empty() { "Posted.".into() } else { out.join(" ") }, broken }))
}

/// The people the model put in a photo, from the cast (persons only).
fn photo_people(world: &World, career: &Career, cast: &[Member], ph: Option<&Value>, main: Author) -> Vec<Author> {
    let Some(Value::Array(list)) = ph.and_then(|p| p.get("with")) else { return vec![] };
    let mut out = Vec::new();
    for x in list {
        let Some(w) = x.as_str() else { continue };
        let Some(a) = find(cast, world, career, w) else { continue };
        if a != main && !out.contains(&a) && a.who().is_some() && !matches!(a, Author::Fan(_) | Author::Club(_)) {
            out.push(a);
        }
        if out.len() + 1 >= usize::from(PHOTO_PEOPLE()) {
            break;
        }
    }
    out
}

// ------------------------------------------------------------ NPC posts

/// People who could be in a post's photo with its author.
pub fn photo_cast(world: &World, career: &Career, p: &super::Post) -> Vec<Member> {
    let mut cast = Vec::new();
    for t in p.tags.iter().copied().filter(|t| t.who().is_some()) {
        push(&mut cast, world, career, t, Some(p.by));
    }
    if matches!(p.kind, K::NightOut | K::Social | K::Training | K::Goal | K::GreatGame | K::Charity | K::Result) {
        for m in mates(world, career, p.by, 3) {
            push(&mut cast, world, career, m, Some(p.by));
        }
    }
    cast.retain(|m| m.who != p.by);
    cast.truncate(5);
    cast
}

/// The user prompt for writing an NPC post from what happened.
pub fn write_prompt(world: &World, career: &Career, p: &super::Post) -> String {
    let club = super::club_of(world, career, p.by).and_then(|c| world.club(c)).map(|c| c.name.clone());
    let mut facts = serde_json::json!({
        "what_happened": if p.topic.is_empty() { p.kind.label().to_string() } else { short(&p.topic, 300) },
        "kind": p.kind.label(),
        "mood": format!("{:?}", p.tone).to_lowercase(),
        "date": p.d.to_string(),
        "you": format!("{} ({})", name(world, career, p.by), super::view::role(world, career, p.by).replace(" · ", ", ")),
        "your_handle": handle(world, career, p.by),
    });
    if let Some(c) = club {
        facts["your_club"] = Value::String(c);
    }
    let tags: Vec<String> = p.tags.iter().map(|t| handle(world, career, *t)).collect();
    if !tags.is_empty() {
        facts["tag_these"] = serde_json::json!(tags);
    }
    if p.hint.is_some() {
        facts["note"] = Value::String("Something is wrong that you have not said in public: keep it vague and a little cryptic.".into());
    }
    let mut s = format!(
        "Write one post for Kickfeed, a football social network, at most 220 characters, in your own voice, from these facts (JSON):\n{facts}\n\
         An example of this kind of post, only for the idea (do not copy it): \"{}\"\n\
         Keep every @handle and #hashtag you use from the facts. Use at most two emojis.\n",
        short(&p.text, 240)
    );
    let mut shape = "{\"text\": \"...\", \"tone\": \"happy|proud|sad|angry|cryptic|funny|neutral|critical\"".to_string();
    if p.photo.is_some() {
        let cast = photo_cast(world, career, p);
        s.push_str(
            "The post has a photo. Describe it for a photographer in \"photo\": \"scene\" is the shot (wide, medium or over-the-shoulder), \
             the body pose and what the hands are doing, the clothes, the place and the light, in at most 40 words, with no names; \
             a candid moment, not a posed studio portrait",
        );
        if !cast.is_empty() && PHOTO_PEOPLE() > 1 {
            s.push_str(&format!(
                "; \"with\" lists up to {} handles of people in the photo with you, only from:\n{}\n(or an empty list)",
                PHOTO_PEOPLE() - 1,
                cast_text(&cast)
            ));
            shape.push_str(", \"photo\": {\"scene\": \"...\", \"with\": [\"@handle\"]}");
        } else {
            shape.push_str(", \"photo\": {\"scene\": \"...\"}");
        }
        s.push_str(".\n");
    }
    shape.push('}');
    s.push_str(&format!("Answer with JSON only: {shape}"));
    s
}

/// Stores a written NPC post (text, tone, photo scene and people). An
/// unreadable answer keeps the game's own words.
pub fn apply_written(world: &World, career: &mut Career, post: u32, ans: Option<&Answer>) {
    let Some(ans) = ans else {
        words::apply(career, post, None, None);
        return;
    };
    let text = str_of(ans.v.get("text")).or_else(|| str_of(ans.v.get("reply")));
    let cast = career.kickfeed.post(post).map(|p| photo_cast(world, career, p)).unwrap_or_default();
    words::apply(career, post, None, text.as_deref());
    let Some(p) = career.kickfeed.post_mut(post) else { return };
    if p.words != Words::Ai {
        return;
    }
    let old_tone = p.tone;
    if let Some(t) = ans.tone() {
        // A post the game marked as a cry for help stays sad or cryptic.
        if p.hint.is_none() || matches!(t, Tone::Sad | Tone::Cryptic) {
            p.tone = t;
        }
    }
    let by = p.by;
    let ph = ans.v.get("photo").cloned();
    if p.photo.is_some() {
        let with = photo_people(world, career, &cast, ph.as_ref(), by);
        let scene = ph.as_ref().and_then(|x| str_of(x.get("scene"))).map(|s| short(&s, 300));
        if let Some(x) = career.kickfeed.post_mut(post).and_then(|p| p.photo.as_mut()) {
            if let Some(s) = scene {
                x.scene = s;
                x.ai_scene = true;
            }
            x.with = with;
        }
    }
    // The first reactions were made for the old words: likes and the
    // fans' first comments follow the post as it now reads.
    super::react::after_rewording(world, career, post, old_tone);
}

// ------------------------------------------------------------ threads

/// People answering each other under a post: one job.
#[derive(Debug, Clone, Serialize)]
pub struct ThreadJob {
    pub post: u32,
    pub system: String,
    pub user: String,
    pub earlier: Vec<String>,
}

/// Who may speak in a post's thread.
pub fn thread_cast(world: &World, career: &Career, p: &super::Post) -> Vec<Member> {
    let mut cast = Vec::new();
    push(&mut cast, world, career, p.by, None);
    for t in &p.tags {
        push(&mut cast, world, career, *t, Some(p.by));
    }
    for c in p.comments.iter().rev().take(6) {
        push(&mut cast, world, career, c.by, Some(p.by));
    }
    for m in mates(world, career, p.by, 2) {
        push(&mut cast, world, career, m, Some(p.by));
    }
    if let Some(club) = super::club_of(world, career, p.by) {
        for f in super::fans_of_now(career, club).into_iter().take(2) {
            push(&mut cast, world, career, Author::Fan(f), Some(p.by));
        }
    }
    cast.truncate(9);
    cast
}

/// Threads left today for `intensity`.
pub fn threads_left(career: &Career, intensity: u8) -> u8 {
    let kf = &career.kickfeed;
    let used = if kf.threads_today.0 == Some(career.date) { kf.threads_today.1 } else { 0 };
    THREADS_A_DAY()[usize::from(intensity.min(2))].saturating_sub(used)
}

/// The day's threads: recent, important posts with a few comments, not by
/// you and not already threaded. Most important first.
pub fn thread_jobs(world: &World, career: &Career, intensity: u8, max: usize) -> Vec<ThreadJob> {
    let kf = &career.kickfeed;
    if !kf.settings.ai_words || !writes() {
        return vec![];
    }
    let n = usize::from(threads_left(career, intensity)).min(max);
    let now = crate::career::agenda::minute(career);
    let mut posts: Vec<&super::Post> = kf
        .posts
        .iter()
        .filter(|p| {
            !p.threaded
                && p.by != Author::User
                && !p.draft
                && p.deleted.is_none()
                && p.importance >= THREAD_FROM()
                && p.words != Words::Wanted
                && !p.comments.is_empty()
                && p.d.days_until(career.date) <= 1
                && super::view::visible(career, p, now)
        })
        .collect();
    posts.sort_by_key(|p| std::cmp::Reverse((p.importance, p.d, p.id)));
    posts
        .into_iter()
        .take(n)
        .map(|p| {
            let cast = thread_cast(world, career, p);
            let lore = crate::career::supporters::prompt_memory_line(career, career.club_id)
                .map(|l| format!("\n{l}"))
                .unwrap_or_default();
            let user = format!(
                "On Kickfeed, a football social network, {} posted: \"{}\"\nWhat it was about: {}\n{}{}\n\n\
                 People who may reply (use their handle; each keeps their own voice and opinions):\n{}\n\n\
                 Write the next {} replies under the post: people answering the post or each other, agreeing, joking, arguing or backing someone up, \
                 the way real people would. Each reply one short line, at most 140 characters, at most two emojis. Do not repeat what is already said. \
                 Do not write as the manager.\n\
                 Then say what changed: \"between\" lists pairs whose feelings about each other changed, {{\"a\": \"@handle\", \"b\": \"@handle\", \
                 \"relationship\": -{b} to {b}}} (how a now feels about b; only for a real row or a real kindness), and \"fan_mood\": -{f} to {f} \
                 (how the career club's fans feel after reading it). Most threads change nothing.\n\
                 Answer with JSON only: {{\"replies\": [{{\"who\": \"@handle\", \"to\": \"@handle or null\", \"text\": \"...\", \"tone\": \
                 \"happy|proud|sad|angry|funny|neutral|critical\"}}], \"changes\": {{\"between\": [], \"fan_mood\": 0}}}}",
                name(world, career, p.by),
                short(&p.text, 280),
                if p.topic.is_empty() { p.kind.label().to_string() } else { short(&p.topic, 200) },
                thread_record(world, career, p, 8),
                lore,
                cast_text(&cast),
                THREAD_REPLIES(),
                b = BETWEEN(),
                f = THREAD_FAN_MOOD(),
            );
            let system = grounding::with_rule(
                "You write the replies under one post on Kickfeed, a football social network, playing several real people at once. Every person keeps \
                 their own voice, club loyalties and feelings about the others."
                    .to_string(),
            );
            let earlier: Vec<String> = p.comments.iter().map(|c| c.text.clone()).collect();
            ThreadJob { post: p.id, system, user, earlier }
        })
        .collect()
}

/// Counts a thread (also when the model failed: it is not asked again).
fn count_thread(career: &mut Career, post: u32) {
    let today = career.date;
    let kf = &mut career.kickfeed;
    if kf.threads_today.0 != Some(today) {
        kf.threads_today = (Some(today), 0);
    }
    kf.threads_today.1 = kf.threads_today.1.saturating_add(1);
    if let Some(p) = kf.post_mut(post) {
        p.threaded = true;
    }
}

/// Stores a thread: the replies (by people in the cast only) and the
/// changes between them, inside the caps. Returns the replies added.
pub fn apply_thread(world: &World, career: &mut Career, post: u32, ans: Option<&Answer>) -> usize {
    count_thread(career, post);
    let Some(ans) = ans else { return 0 };
    let Some(p) = career.kickfeed.post(post).cloned() else { return 0 };
    let cast = thread_cast(world, career, &p);
    let minute = p.comments.iter().map(|c| c.minute).max().unwrap_or(p.minute);
    let mut added = 0;
    let mut last_by: BTreeMap<String, u32> = BTreeMap::new();
    for c in &p.comments {
        last_by.insert(c.by.key(), c.id);
    }
    let mut prev: Option<Author> = None;
    for (i, (who, text, to, tone)) in ans.list("replies").into_iter().enumerate() {
        if added >= usize::from(THREAD_REPLIES()) {
            break;
        }
        let Some(a) = find(&cast, world, career, &who) else { continue };
        if a == Author::User || prev == Some(a) {
            continue;
        }
        let reply_to = to.and_then(|t| find(&cast, world, career, &t)).and_then(|t| last_by.get(&t.key()).copied());
        let m = minute.saturating_add(4 + i as u16 * 7).min(23 * 60 + 59);
        if let Some(id) = super::react::comment(career, post, a, text, tone.unwrap_or(Tone::Neutral), m, reply_to) {
            if let Some(c) = career.kickfeed.post_mut(post).and_then(|x| x.comments.iter_mut().find(|c| c.id == id)) {
                c.words = Words::Ai;
            }
            last_by.insert(a.key(), id);
            prev = Some(a);
            added += 1;
        }
    }
    let Ok(Some(ch)) = ans.changes() else { return added };
    if let Some(Value::Array(list)) = ch.get("between") {
        for x in list.iter().take(3) {
            let (Some(a), Some(b)) =
                (str_of(x.get("a")).and_then(|w| find(&cast, world, career, &w)), str_of(x.get("b")).and_then(|w| find(&cast, world, career, &w)))
            else {
                continue;
            };
            let (Some(wa), Some(wb)) = (a.who(), b.who()) else { continue };
            if a == b || wa == Who::User || wb == Who::User {
                continue;
            }
            let Some(r) = x.get("relationship").and_then(num_of) else { continue };
            let cap = f64::from(BETWEEN());
            let r = take(career, &format!("{}>{}:thread", a.key(), b.key()), r, cap, cap, false) as i32;
            if r == 0 {
                continue;
            }
            relations::adjust(career, wa, wb, r, 0, 0);
            let (na, nb) = (name(world, career, a), name(world, career, b));
            let ours = |x: Author| own_player(world, career, x).is_some();
            if r <= -cap as i32 && ours(a) && ours(b) {
                memory::remember(career, wa, Mem::Row, &[wb], &format!("had a spat with {nb} on Kickfeed"), -3, 5);
                super::note(career, post, format!("{na} and {nb} had a spat in the comments"));
            } else if r > 0 && ours(a) {
                memory::remember(career, wa, Mem::Friendship, &[wb], &format!("got on with {nb} on Kickfeed"), 2, 3);
            }
        }
    }
    if let Some(x) = ch.get("fan_mood").and_then(num_of) {
        let mut sink = Vec::new();
        fan_mood(career, x, f64::from(THREAD_FAN_MOOD()), f64::from(DAY_FAN_MOOD()), &mut sink);
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_json_and_rejects_empty() {
        let a = parse("<think>hm</think> Sure: {\"reply\": \"Cheers boss\", \"changes\": {\"morale\": 2}}").unwrap();
        assert_eq!(a.reply().as_deref(), Some("Cheers boss"));
        assert!(matches!(a.changes(), Ok(Some(_))));
        assert!(parse("{\"changes\": {}}").is_none());
        assert!(parse("no json here").is_none());
        let b = parse("{\"reply\": \"x\", \"changes\": \"lots\"}").unwrap();
        assert!(b.changes().is_err());
    }

    #[test]
    fn strips_unknown_names_everywhere() {
        let mut a = parse("{\"reply\": \"Like Zidane said. Great day.\", \"others\": [{\"who\": \"@a\", \"text\": \"Zidane would be proud.\"}]}").unwrap();
        a.strip(&["Zidane".to_string()]);
        assert!(!a.text().contains("Zidane"), "{}", a.text());
    }
}
