//! What each person remembers: a short, ranked list of one-line memories.
//!
//! Every NPC at the career's club keeps at most [`MAX_PER_PERSON`] memories;
//! people elsewhere only remember what they did with the player. A memory is
//! one compact line: the day, what kind of thing it was, who else was in it,
//! a few words, how it felt (-5 to 5) and how much it mattered (1 to 10).
//!
//! Small things fade (a memory of importance 2 is gone in about two months),
//! big ones stay. Once a season the old lines of each person fold into one
//! summary line ("trusts you; still sore about being dropped v Leeds, Mar").
//! Only the few lines that matter most for the talk at hand go into a
//! language-model prompt (see [`recall`]), which keeps prompts small.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{club_of, day_text, Who};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, World};

crate::knobs! {
    KNOBS in "memory", group "people", section "Memories";
    /// Lines kept per person.
    pub MAX_PER_PERSON: usize = 16;
    /// Lines a prompt gets.
    pub RECALL: usize = 4;
}
/// Text kept per line.
const MAX_TEXT: usize = 110;
crate::knobs! {
    KNOBS_2 in "memory", group "people", section "Memories";
    /// Memories at least this important never fade.
    LASTING: u8 = 7;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Praise,
    Criticism,
    /// Left out of the side.
    Dropped,
    /// Back in the side, a debut.
    Picked,
    /// Player of the match, a big goal.
    Starred,
    Injury,
    SentOff,
    Promise,
    PromiseKept,
    PromiseBroken,
    Contract,
    /// Put up for sale, or told he can go.
    Listed,
    Leave,
    /// Asked for a word and was ignored or turned down.
    Ignored,
    /// A talk with the player.
    Talk,
    /// Something done in their own time.
    Activity,
    /// Family news, a birthday.
    Personal,
    /// A row with someone.
    Row,
    /// Time spent with a friend.
    Friendship,
    /// The folded summary of older memories.
    Summary,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Praise => "Praise",
            Kind::Criticism => "Criticism",
            Kind::Dropped => "Dropped",
            Kind::Picked => "Picked",
            Kind::Starred => "Starred",
            Kind::Injury => "Injury",
            Kind::SentOff => "Sent off",
            Kind::Promise => "Promise",
            Kind::PromiseKept => "Promise kept",
            Kind::PromiseBroken => "Promise broken",
            Kind::Contract => "Contract",
            Kind::Listed => "Listed",
            Kind::Leave => "Time off",
            Kind::Ignored => "Ignored",
            Kind::Talk => "Talk",
            Kind::Activity => "Own time",
            Kind::Personal => "Personal",
            Kind::Row => "Row",
            Kind::Friendship => "Friendship",
            Kind::Summary => "Looking back",
        }
    }
}

fn zero(n: &u8) -> bool {
    *n == 0
}

/// One memory. Field names are short because there are a lot of them in a save.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mem {
    /// When.
    pub d: Date,
    pub k: Kind,
    /// Who else was in it ([`Who::User`] when it was the player).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub w: Vec<Who>,
    /// A few words, from their point of view: "dropped v Leeds".
    pub t: String,
    /// How it felt, -5 to 5.
    pub e: i8,
    /// How much it mattered, 1 to 10.
    pub i: u8,
    /// Times it happened again since.
    #[serde(default, skip_serializing_if = "zero")]
    pub n: u8,
    /// Optional deduplication/origin key (e.g. "conv:42") so follow-up AI summaries
    /// replace the placeholder memory in-place instead of stacking duplicates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
}

impl Mem {
    pub fn involves(&self, who: Who) -> bool {
        self.w.contains(&who)
    }

    /// How strongly it is still remembered, 0 when forgotten.
    pub fn strength(&self, today: Date) -> f32 {
        let age = self.d.days_until(today).max(0) as f32;
        let i = f32::from(self.i);
        let fade = if self.i >= LASTING() || self.k == Kind::Summary {
            (1.0 - age / 1460.0).max(0.6)
        } else {
            // Importance 1 lasts about a month, 6 about half a year.
            (1.0 - age / (30.0 * i)).max(0.0)
        };
        i * fade * (1.0 + 0.15 * f32::from(self.n.min(4)))
    }

    /// "12 Mar dropped v Leeds (hurt)".
    pub fn line(&self) -> String {
        let feel = feeling(self.e);
        let again = if self.n > 0 { format!(" x{}", self.n + 1) } else { String::new() };
        let body = clean_dangling_tail(&humanize_snake_tokens(&self.t));
        if self.k == Kind::Summary {
            return body;
        }
        if feel.is_empty() {
            format!("{} {body}{again}", day_text(self.d))
        } else {
            format!("{} {body}{again} ({feel})", day_text(self.d))
        }
    }
}

/// Replaces stray internal snake_case identifiers (e.g. `track_back`, `shoot_less`)
/// in saved memories or commitments with human-readable words.
pub fn humanize_snake_tokens(s: &str) -> String {
    if !s.contains('_') {
        return s.to_string();
    }
    s.split(' ')
        .map(|tok| {
            let trimmed = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
            match trimmed.to_lowercase().as_str() {
                "track_back" => tok.replace(trimmed, "track back defensively"),
                "shoot_less" => tok.replace(trimmed, "be more selective with shots"),
                "playing_time" => tok.replace(trimmed, "more playing time"),
                "new_contract" => tok.replace(trimmed, "a new contract"),
                "no_sale" => tok.replace(trimmed, "not to sell"),
                "make_bid" => tok.replace(trimmed, "submit a transfer bid"),
                "set_pieces" => tok.replace(trimmed, "set pieces"),
                "light_technical" => tok.replace(trimmed, "light technical work"),
                "rest_tired" => tok.replace(trimmed, "rest fatigued players"),
                _ if trimmed.contains('_') && trimmed.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
                    tok.replace(trimmed, &trimmed.replace('_', " "))
                }
                _ => tok.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A word for how a memory felt.
pub fn feeling(e: i8) -> &'static str {
    match e {
        i8::MIN..=-4 => "furious",
        -3..=-2 => "hurt",
        -1 => "annoyed",
        0 => "",
        1 => "pleased",
        2..=3 => "happy",
        _ => "thrilled",
    }
}

/// Everyone's memories, saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Memories {
    /// Keyed by [`Who::key`].
    #[serde(default)]
    pub minds: BTreeMap<String, Vec<Mem>>,
    /// The career club's last starting line-up, to notice who was dropped.
    #[serde(default)]
    pub last_xi: Vec<Id>,
    /// The season whose old memories were last folded.
    #[serde(default)]
    pub folded: i32,
}

pub(crate) fn parse_key(key: &str) -> Option<Who> {
    let (kind, id) = key.split_once(':').unwrap_or((key, ""));
    let id: Id = id.parse().ok().unwrap_or_default();
    Some(match kind {
        "user" => Who::User,
        "player" => Who::Player(id),
        "staff" => Who::Staff(id),
        "owner" => Who::Owner(id),
        "agent" => Who::Agent(id),
        "journalist" => Who::Journalist(id),
        "referee" => Who::Referee(id),
        _ => return None,
    })
}

impl Memories {
    pub fn of(&self, who: Who) -> &[Mem] {
        self.minds.get(&who.key()).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// Everyone with memories.
    pub fn people(&self) -> Vec<Who> {
        self.minds.keys().filter_map(|k| parse_key(k)).collect()
    }
}

/// True when `who` keeps a full memory (people at the career's club).
/// Everyone else only remembers what they did with the player.
pub fn full(world: &World, career: &Career, who: Who) -> bool {
    who != Who::User && club_of(world, career, who) == Some(career.club_id)
}

fn clean_dangling_tail(s: &str) -> String {
    const DANGLING: &[&str] = &[
        "and", "or", "but", "with", "for", "to", "of", "in", "on", "at", "about", "by", "from", "the", "a", "an",
    ];
    let mut cur = s.trim().trim_end_matches(|c: char| matches!(c, ',' | ';' | ':' | '-' | '—' | '–')).trim_end().to_string();
    loop {
        let Some(last) = cur.split_whitespace().last() else { break };
        let clean_last = last.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        if DANGLING.contains(&clean_last.as_str()) {
            if let Some(i) = cur.rfind(char::is_whitespace) {
                cur.truncate(i);
                cur = cur.trim_end().trim_end_matches(|c: char| matches!(c, ',' | ';' | ':' | '-' | '—' | '–')).trim_end().to_string();
                continue;
            }
        }
        break;
    }
    cur
}

fn tidy_to(text: &str, max: usize) -> String {
    let t = text.trim().trim_end_matches('.');
    if t.chars().count() <= max {
        return clean_dangling_tail(t);
    }
    let mut s: String = t.chars().take(max).collect();
    if let Some(i) = s.rfind(' ') {
        s.truncate(i);
    }
    let cleaned = clean_dangling_tail(&s);
    if cleaned.is_empty() {
        s
    } else {
        format!("{cleaned}…")
    }
}

fn tidy(text: &str) -> String {
    tidy_to(text, MAX_TEXT)
}

fn norm_mem_text(s: &str) -> String {
    tidy(s).to_lowercase()
}

/// Adds a memory. Identical memories within a week strengthen the existing line
/// instead of adding another; memories sharing a `src` key (such as a single
/// conversation id) replace the existing entry in-place without inflating `n`.
pub fn remember(career: &mut Career, who: Who, kind: Kind, with: &[Who], text: &str, e: i8, i: u8) {
    remember_with_source(career, who, kind, with, text, e, i, None);
}

#[allow(clippy::too_many_arguments)]
pub fn remember_with_source(career: &mut Career, who: Who, kind: Kind, with: &[Who], text: &str, e: i8, i: u8, src: Option<String>) {
    if who == Who::User {
        return;
    }
    let today = career.date;
    let mut w: Vec<Who> = with.iter().copied().filter(|x| *x != who).collect();
    w.dedup();
    let tidied = tidy(text);

    // 1. Same origin key (e.g. AI summary upgrading the placeholder memory for `conv:42`):
    //    update in-place without incrementing `n` or triggering duplicate PDS reactions.
    if let Some(ref key) = src {
        let list = career.talk.memory.minds.entry(who.key()).or_default();
        if let Some(m) = list.iter_mut().rev().find(|m| m.src.as_deref() == Some(key.as_str())) {
            m.d = today;
            m.k = kind;
            m.w = w;
            m.t = tidied;
            m.e = e.clamp(-5, 5);
            m.i = m.i.max(i).clamp(1, 10);
            return;
        }
    }

    crate::career::pds::on_memory(career, who, kind, with, text, e);
    let list = career.talk.memory.minds.entry(who.key()).or_default();
    let norm_new = norm_mem_text(&tidied);
    // 2. Genuine repeat of the exact same event within a week (NOT first-word collisions
    //    like "a talk..." or "The manager..."): increment repeat counter `n`.
    if let Some(m) = list
        .iter_mut()
        .rev()
        .find(|m| m.k == kind && m.w == w && m.d.days_until(today) <= 7 && kind != Kind::Summary && norm_mem_text(&m.t) == norm_new)
    {
        m.n = m.n.saturating_add(1);
        m.e = (i16::from(m.e) + i16::from(e).signum()).clamp(-5, 5) as i8;
        // Repeats matter a little more, up to three steps.
        m.i = m.i.max(i).saturating_add(u8::from(m.n <= 3)).min(10);
        m.d = today;
        m.t = tidied;
        if m.src.is_none() {
            m.src = src;
        }
        return;
    }
    list.push(Mem { d: today, k: kind, w, t: tidied, e: e.clamp(-5, 5), i: i.clamp(1, 10), n: 0, src });
    forget(list, today);
}

/// Adds a memory only for people who keep full memories, or when it
/// involves the player.
#[allow(clippy::too_many_arguments)]
pub fn note(world: &World, career: &mut Career, who: Who, kind: Kind, with: &[Who], text: &str, e: i8, i: u8) {
    note_with_source(world, career, who, kind, with, text, e, i, None);
}

#[allow(clippy::too_many_arguments)]
pub fn note_with_source(world: &World, career: &mut Career, who: Who, kind: Kind, with: &[Who], text: &str, e: i8, i: u8, src: Option<String>) {
    if full(world, career, who) || with.contains(&Who::User) {
        remember_with_source(career, who, kind, with, text, e, i, src);
    }
}

fn forget(list: &mut Vec<Mem>, today: Date) {
    list.retain(|m| m.strength(today) >= 0.5);
    while list.len() > MAX_PER_PERSON() {
        let weakest = list
            .iter()
            .enumerate()
            .filter(|(_, m)| m.k != Kind::Summary)
            .min_by(|a, b| a.1.strength(today).total_cmp(&b.1.strength(today)))
            .map(|(i, _)| i)
            .unwrap_or(0);
        list.remove(weakest);
    }
}

/// Weekly: faded memories go, and people who left the world are dropped.
pub fn weekly(world: &World, career: &mut Career) {
    let today = career.date;
    let gone: Vec<String> = career
        .talk
        .memory
        .minds
        .keys()
        .filter(|k| match parse_key(k) {
            Some(Who::Player(i)) => world.player(i).is_none(),
            Some(Who::Staff(i)) => !world.staff.iter().any(|s| s.id == i),
            Some(Who::Owner(i)) => world.owner(i).is_none(),
            Some(Who::Agent(i)) => !world.agents.iter().any(|a| a.id == i),
            Some(Who::Journalist(i)) => !world.journalists.iter().any(|j| j.id == i),
            Some(Who::Referee(i)) => !world.referees.iter().any(|r| r.id == i),
            _ => false,
        })
        .cloned()
        .collect();
    for k in gone {
        career.talk.memory.minds.remove(&k);
    }
    for list in career.talk.memory.minds.values_mut() {
        forget(list, today);
    }
    career.talk.memory.minds.retain(|_, v| !v.is_empty());
}

/// How someone feels about another person from what they remember, -100 to 100.
pub fn feeling_toward(career: &Career, who: Who, other: Who) -> i32 {
    let today = career.date;
    let sum: f32 = career.talk.memory.of(who).iter().filter(|m| m.involves(other)).map(|m| f32::from(m.e) * m.strength(today)).sum();
    (sum * 2.0).round().clamp(-100.0, 100.0) as i32
}

/// The memories that matter most right now, strongest first. Memories
/// involving one of `focus` count extra.
pub fn top(career: &Career, who: Who, focus: &[Who], n: usize) -> Vec<Mem> {
    let today = career.date;
    let mut v: Vec<(f32, &Mem)> = career
        .talk
        .memory
        .of(who)
        .iter()
        .map(|m| {
            let mut s = m.strength(today);
            if focus.iter().any(|f| m.involves(*f)) {
                s += 3.0;
            }
            if m.k == Kind::Summary {
                s += 2.0;
            }
            (s, m)
        })
        .collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.into_iter().take(n).map(|(_, m)| m.clone()).collect()
}

/// One prompt line with the few memories that matter for this talk, about
/// 10 tokens a memory: "You remember: 12 Mar dropped v Leeds (hurt); ...".
pub fn recall(career: &Career, who: Who, focus: &[Who]) -> String {
    let lines: Vec<String> = top(career, who, focus, RECALL()).iter().map(|m| m.line()).collect();
    if lines.is_empty() {
        String::new()
    } else {
        format!("You remember: {}.", lines.join("; "))
    }
}

/// End of a season: each person's older, smaller memories fold into one
/// summary line. Lasting ones (promises, rows, big moments) stay as they are.
pub fn fold(world: &World, career: &mut Career) {
    let year = career.season.year;
    if career.talk.memory.folded >= year {
        return;
    }
    career.talk.memory.folded = year;
    let today = career.date;
    let keys: Vec<String> = career.talk.memory.minds.keys().cloned().collect();
    for k in keys {
        let Some(list) = career.talk.memory.minds.get(&k) else { continue };
        let (old, keep): (Vec<Mem>, Vec<Mem>) = list.iter().cloned().partition(|m| m.k == Kind::Summary || (m.d.days_until(today) > 90 && m.i < 9));
        if old.is_empty() || (old.len() == 1 && old[0].k == Kind::Summary) {
            continue;
        }
        let toward_user: f32 = old.iter().filter(|m| m.involves(Who::User)).map(|m| f32::from(m.e) * f32::from(m.i)).sum();
        let mut parts: Vec<String> = Vec::new();
        let opinion = if old.iter().any(|m| m.involves(Who::User)) {
            match toward_user as i32 {
                i32::MIN..=-20 => "wary of you",
                -19..=-5 => "unsure of you",
                -4..=4 => "neutral on you",
                5..=19 => "warming to you",
                _ => "trusts you",
            }
        } else {
            ""
        };
        if !opinion.is_empty() {
            parts.push(opinion.to_string());
        }
        let plain = |m: &Mem| -> String {
            if m.k == Kind::Summary {
                // Keep the sharpest clause of an older summary.
                m.t.split("; ").last().unwrap_or(&m.t).to_string()
            } else {
                format!("{} ({} {})", m.t, crate::talk::day_text(m.d).split(' ').nth(1).unwrap_or(""), m.d.year)
            }
        };
        let worst = old.iter().filter(|m| m.e < 0).max_by_key(|m| (i16::from(m.i) * -i16::from(m.e), m.d));
        let best = old.iter().filter(|m| m.e > 0).max_by_key(|m| (i16::from(m.i) * i16::from(m.e), m.d));
        if let Some(m) = worst {
            parts.push(format!("still sore: {}", plain(m)));
        }
        if let Some(m) = best {
            parts.push(format!("fond of: {}", plain(m)));
        }
        if parts.is_empty() {
            parts.push("nothing much stands out".into());
        }
        let e = (old.iter().map(|m| i32::from(m.e)).sum::<i32>() / old.len() as i32).clamp(-5, 5) as i8;
        let mut w: Vec<Who> = old.iter().flat_map(|m| m.w.iter().copied()).collect();
        w.sort();
        w.dedup();
        w.truncate(4);
        let text = tidy_to(&format!("Looking back on last season: {}", parts.join("; ")), 120);
        let summary = Mem { d: today, k: Kind::Summary, w, t: text, e, i: 6, n: 0, src: None };
        let mut list = keep;
        list.insert(0, summary);
        let _ = world;
        career.talk.memory.minds.insert(k, list);
    }
}

// ------------------------------------------------------------ match hooks

/// After the career club's match: who starred, who was dropped, who was hurt.
pub fn after_match(world: &World, career: &mut Career, fixture: &crate::career::Fixture, outcome: &crate::matchsim::MatchOutcome) {
    let club = career.club_id;
    if fixture.home != club && fixture.away != club {
        return;
    }
    let side = u8::from(fixture.away == club);
    let opp = if fixture.home == club { fixture.away } else { fixture.home };
    let opp = world.club(opp).map(|c| c.short_name.clone()).unwrap_or_default();
    let lines: Vec<&crate::matchsim::PlayerMatchStats> = outcome.players.iter().filter(|l| l.team == side).collect();
    let starters: Vec<Id> = lines.iter().filter(|l| l.minutes >= 45).map(|l| l.id).collect();
    let best = lines.iter().filter(|l| l.minutes >= 30).max_by(|a, b| a.rating.total_cmp(&b.rating)).map(|l| l.id);
    let user = [Who::User];
    for l in &lines {
        let who = Who::Player(l.id);
        if Some(l.id) == best && l.rating >= 7.5 {
            remember(career, who, Kind::Starred, &user, &format!("best on the pitch v {opp}"), 3, 5);
        } else if l.goals >= 2 {
            remember(career, who, Kind::Starred, &[], &format!("scored {} v {opp}", l.goals), 3, 4);
        }
        if l.red {
            remember(career, who, Kind::SentOff, &[], &format!("sent off v {opp}"), -3, 5);
        }
        if let Some(days) = l.injury_days {
            remember(career, who, Kind::Injury, &[], &format!("injured v {opp}, {days} days out"), -3, if days >= 28 { 8 } else { 5 });
        }
        if l.minutes >= 45 && !career.talk.memory.last_xi.is_empty() && !career.talk.memory.last_xi.contains(&l.id) {
            remember(career, who, Kind::Picked, &user, &format!("back in the side v {opp}"), 2, 3);
        }
    }
    // Fit regulars who started last time and did not play at all.
    let played: Vec<Id> = lines.iter().map(|l| l.id).collect();
    let dropped: Vec<Id> = career
        .talk
        .memory
        .last_xi
        .iter()
        .copied()
        .filter(|p| !played.contains(p))
        .filter(|p| world.player(*p).is_some_and(|x| x.club_id == Some(club)))
        .filter(|p| career.players.get(p).is_none_or(|s| s.injury_days == 0 && s.suspended == 0))
        .collect();
    for p in dropped {
        let pride = world.player(p).map(|x| x.hidden.personality.self_confidence.max(x.hidden.personality.ambition)).unwrap_or(50);
        let e = if pride >= 70 { -4 } else { -2 };
        remember(career, Who::Player(p), Kind::Dropped, &user, &format!("dropped v {opp}"), e, 6);
    }
    if !starters.is_empty() {
        career.talk.memory.last_xi = starters;
    }
}
