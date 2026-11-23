//! One Stat Finder question: which matches count (season, competition,
//! venue, players, shapes, opponent, how the match went), which part of the
//! match counts (a minute window, the score at the time, who was on the
//! pitch), and what the answer is in plain words.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{back_line, ours, season_label, BookMatch, Cat, Part, Venue};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, World};

/// A condition on one player.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerCond {
    pub player: Id,
    /// played, started, sub, not_played, not_started, scored, assisted,
    /// on_pitch, off_pitch.
    pub mode: String,
}

/// A question. Every field is a plain string so the screen can fill it from
/// dropdowns; anything unknown counts as "any".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Query {
    /// "this", "all" or a season's starting year.
    pub season: String,
    /// "competitive", "all", "league", "cup", "continental", "playoff",
    /// "friendly" or "c:<competition id>".
    pub competition: String,
    /// "any", "home", "away", "neutral".
    pub venue: String,
    pub players: Vec<PlayerCond>,
    /// Our shape: "any", "f:<formation>" or "back:<n>".
    pub formation: String,
    /// "any", "c:<club id>", "stronger", "similar", "weaker".
    pub opponent: String,
    /// The opponent's shape: "any", "f:<formation>" or "back:<n>".
    pub opp_shape: String,
    /// "any", "won", "drew", "lost", "unbeaten", "winless".
    pub result: String,
    /// "any", "leading", "level", "behind".
    pub half_time: String,
    /// "any", "us", "them", "none".
    pub first_goal: String,
    /// The score at the time: "any", "leading", "level", "behind",
    /// "not_behind", "not_leading".
    pub state: String,
    /// Minute window, inclusive. 0 to 120 is the whole match.
    pub from: u16,
    pub to: u16,
    /// What the headline is about: "results", "scored", "conceded".
    pub focus: String,
}

impl Default for Query {
    fn default() -> Self {
        Query {
            season: "this".into(),
            competition: "competitive".into(),
            venue: "any".into(),
            players: Vec::new(),
            formation: "any".into(),
            opponent: "any".into(),
            opp_shape: "any".into(),
            result: "any".into(),
            half_time: "any".into(),
            first_goal: "any".into(),
            state: "any".into(),
            from: 0,
            to: 120,
            focus: "results".into(),
        }
    }
}

fn any(s: &str) -> bool {
    s.is_empty() || s == "any"
}

impl Query {
    pub fn whole_match(&self) -> bool {
        self.from == 0 && self.to >= 120
    }

    /// Only part of each match counts for goals.
    pub fn windowed(&self) -> bool {
        !self.whole_match() || !any(&self.state) || self.players.iter().any(|p| p.mode == "on_pitch" || p.mode == "off_pitch")
    }

    /// The same season and competition, nothing else.
    pub fn baseline(&self) -> Query {
        Query {
            season: self.season.clone(),
            competition: self.competition.clone(),
            focus: self.focus.clone(),
            from: self.from,
            to: self.to,
            ..Query::default()
        }
    }

    fn needs_lineups(&self) -> bool {
        self.players.iter().any(|p| !matches!(p.mode.as_str(), "scored" | "assisted"))
    }
}

// ------------------------------------------------------------- results

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Summary {
    pub n: u32,
    pub w: u32,
    pub d: u32,
    pub l: u32,
    pub gf: u32,
    pub ga: u32,
    pub clean: u32,
    pub blank: u32,
    pub btts: u32,
    pub ppg: f32,
    pub win_pct: f32,
    /// Goals for and against in the part of the match that counts.
    pub wgf: u32,
    pub wga: u32,
    /// Matches with any time in that part.
    pub exposed: u32,
    /// Of those: scored in it, conceded in it.
    pub scored_in: u32,
    pub conceded_in: u32,
    /// Minutes in that part, over all matches.
    pub minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Band {
    pub label: String,
    pub scored: u32,
    pub conceded: u32,
    /// The band is inside the chosen window.
    pub in_window: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScorerRow {
    pub id: Id,
    pub name: String,
    pub goals: u32,
    pub assists: u32,
    pub apps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GoalRow {
    pub minute: String,
    pub ours: bool,
    pub name: String,
    pub counted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchRow {
    pub fixture_id: u32,
    pub date: Date,
    pub season: String,
    pub competition: String,
    pub cat: Cat,
    pub round: String,
    pub opponent_id: Id,
    pub opponent: String,
    pub venue: Venue,
    pub gf: u8,
    pub ga: u8,
    pub penalties: Option<(u8, u8)>,
    pub result: String,
    pub half_time: (u8, u8),
    pub formation: String,
    pub opp_formation: String,
    pub wgf: u32,
    pub wga: u32,
    pub exposed: bool,
    pub goals: Vec<GoalRow>,
    pub lineups: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Runs {
    pub best_wins: u32,
    pub best_unbeaten: u32,
    pub current: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueryResult {
    pub headline: String,
    /// "good", "bad" or "neutral".
    pub tone: String,
    /// The conditions in words, one chip each.
    pub conditions: Vec<String>,
    /// The part of the match in words ("" for the whole match).
    pub window: String,
    pub windowed: bool,
    pub n: u32,
    pub summary: Summary,
    /// The same season and competition without the other filters.
    pub baseline: Option<Summary>,
    pub bands: Vec<Band>,
    pub scorers: Vec<ScorerRow>,
    pub runs: Runs,
    pub rows: Vec<MatchRow>,
    /// Matches left out because their line-ups were not recorded.
    pub no_lineups: u32,
    /// Matches left out because their shape was not recorded.
    pub no_shape: u32,
}

// ------------------------------------------------------------ evaluation

fn shape_ok(want: &str, shape: &str) -> Option<bool> {
    if any(want) {
        return Some(true);
    }
    if shape.is_empty() {
        return None;
    }
    if let Some(f) = want.strip_prefix("f:") {
        return Some(f == shape);
    }
    if let Some(n) = want.strip_prefix("back:") {
        return Some(n.parse::<u8>().ok() == back_line(shape));
    }
    Some(true)
}

fn state_ok(state: &str, diff: i32) -> bool {
    match state {
        "leading" => diff > 0,
        "level" => diff == 0,
        "behind" => diff < 0,
        "not_behind" => diff >= 0,
        "not_leading" => diff <= 0,
        _ => true,
    }
}

pub(crate) enum Fit {
    Yes,
    No,
    NoLineups,
    NoShape,
}

/// Does the match count at all?
pub(crate) fn fits(career: &Career, q: &Query, m: &BookMatch) -> Fit {
    let ok = match q.season.as_str() {
        "this" | "" => m.season == career.season.year,
        "all" => true,
        y => y.parse::<i32>().ok() == Some(m.season),
    };
    if !ok {
        return Fit::No;
    }
    let ok = match q.competition.as_str() {
        "all" => true,
        "league" => m.cat == Cat::League,
        "cup" => m.cat == Cat::Cup,
        "continental" => m.cat == Cat::Continental,
        "playoff" => m.cat == Cat::Playoff,
        "friendly" => m.cat == Cat::Friendly,
        c => match c.strip_prefix("c:") {
            Some(id) => id.parse::<Id>().ok() == Some(m.competition_id),
            None => m.cat != Cat::Friendly,
        },
    };
    if !ok {
        return Fit::No;
    }
    let ok = match q.venue.as_str() {
        "home" => m.venue == Venue::Home,
        "away" => m.venue == Venue::Away,
        "neutral" => m.venue == Venue::Neutral,
        _ => true,
    };
    if !ok {
        return Fit::No;
    }
    let ok = match q.opponent.as_str() {
        "stronger" => i32::from(m.opp_rep) >= i32::from(m.our_rep) + 5,
        "weaker" => i32::from(m.opp_rep) + 5 <= i32::from(m.our_rep),
        "similar" => (i32::from(m.opp_rep) - i32::from(m.our_rep)).abs() < 5,
        o => o.strip_prefix("c:").and_then(|id| id.parse::<Id>().ok()).is_none_or(|id| id == m.opponent_id),
    };
    if !ok {
        return Fit::No;
    }
    let (ht_f, ht_a) = m.half_time();
    let ok = match q.half_time.as_str() {
        "leading" => ht_f > ht_a,
        "level" => ht_f == ht_a,
        "behind" => ht_f < ht_a,
        _ => true,
    };
    if !ok {
        return Fit::No;
    }
    let ok = match q.first_goal.as_str() {
        "us" => m.goals.first().is_some_and(|g| g.ours),
        "them" => m.goals.first().is_some_and(|g| !g.ours),
        "none" => m.goals.is_empty(),
        _ => true,
    };
    if !ok {
        return Fit::No;
    }
    let ok = match q.result.as_str() {
        "won" => m.outcome() > 0,
        "drew" => m.outcome() == 0,
        "lost" => m.outcome() < 0,
        "unbeaten" => m.outcome() >= 0,
        "winless" => m.outcome() <= 0,
        _ => true,
    };
    if !ok {
        return Fit::No;
    }
    // Goal-only player conditions work without line-ups.
    for c in &q.players {
        let ok = match c.mode.as_str() {
            "scored" => m.goals.iter().any(|g| g.ours && !g.own_goal && g.scorer == c.player),
            "assisted" => m.goals.iter().any(|g| g.ours && g.assist == Some(c.player)),
            _ => true,
        };
        if !ok {
            return Fit::No;
        }
    }
    match (shape_ok(&q.formation, m.defending_shape_for(&q.formation)), shape_ok(&q.opp_shape, &m.opp_formation)) {
        (Some(false), _) | (_, Some(false)) => return Fit::No,
        (None, _) | (_, None) => return Fit::NoShape,
        _ => {}
    }
    if q.needs_lineups() {
        if !m.lineups {
            return Fit::NoLineups;
        }
        for c in &q.players {
            let p = m.player(c.player);
            let played = p.is_some_and(|p| p.played());
            let ok = match c.mode.as_str() {
                "played" | "on_pitch" => played,
                "started" => p.is_some_and(|p| p.part == Part::Start),
                "sub" => p.is_some_and(|p| p.part == Part::Sub && p.played()),
                "not_played" => !played,
                "not_started" => !p.is_some_and(|p| p.part == Part::Start),
                _ => true,
            };
            if !ok {
                return Fit::No;
            }
        }
    }
    Fit::Yes
}

impl BookMatch {
    /// "back:" questions are about the back line without the ball; a named
    /// shape is the kick-off shape.
    fn defending_shape_for(&self, want: &str) -> &str {
        if want.starts_with("back:") {
            self.defending_shape()
        } else {
            &self.formation
        }
    }
}

/// The part of one match that counts: goals for and against in it, its
/// minutes, and which goals counted.
pub(crate) struct Part2 {
    pub wgf: u32,
    pub wga: u32,
    pub minutes: u32,
    pub counted: Vec<bool>,
    /// Goals that pass every minute condition except the window, for the
    /// minute bands.
    pub any_window: Vec<bool>,
}

pub(crate) fn part(q: &Query, m: &BookMatch) -> Part2 {
    let on_ok = |minute: u16| {
        q.players.iter().all(|c| match c.mode.as_str() {
            "on_pitch" => m.player(c.player).is_some_and(|p| p.on_at(minute)),
            "off_pitch" => !m.player(c.player).is_some_and(|p| p.on_at(minute)),
            _ => true,
        })
    };
    let len = m.length();
    let mut minutes = 0;
    for minute in q.from.max(1)..=q.to.min(len) {
        let diff: i32 = m.goals.iter().filter(|g| g.minute < minute).map(|g| if g.ours { 1 } else { -1 }).sum();
        if state_ok(&q.state, diff) && on_ok(minute) {
            minutes += 1;
        }
    }
    let (mut wgf, mut wga) = (0, 0);
    let mut counted = Vec::with_capacity(m.goals.len());
    let mut any_window = Vec::with_capacity(m.goals.len());
    let mut diff = 0i32;
    for g in &m.goals {
        let base = state_ok(&q.state, diff) && on_ok(g.minute.max(1));
        let inside = base && g.minute >= q.from && g.minute <= q.to;
        any_window.push(base);
        counted.push(inside);
        if inside {
            if g.ours {
                wgf += 1;
            } else {
                wga += 1;
            }
        }
        diff += if g.ours { 1 } else { -1 };
    }
    Part2 { wgf, wga, minutes, counted, any_window }
}

pub(crate) fn summarise(q: &Query, list: &[&BookMatch]) -> Summary {
    let mut s = Summary::default();
    for m in list {
        s.n += 1;
        match m.outcome() {
            1 => s.w += 1,
            0 => s.d += 1,
            _ => s.l += 1,
        }
        s.gf += u32::from(m.gf);
        s.ga += u32::from(m.ga);
        s.clean += u32::from(m.ga == 0);
        s.blank += u32::from(m.gf == 0);
        s.btts += u32::from(m.gf > 0 && m.ga > 0);
        let p = part(q, m);
        s.wgf += p.wgf;
        s.wga += p.wga;
        s.minutes += p.minutes;
        if p.minutes > 0 || p.wgf + p.wga > 0 {
            s.exposed += 1;
            s.scored_in += u32::from(p.wgf > 0);
            s.conceded_in += u32::from(p.wga > 0);
        }
    }
    if s.n > 0 {
        s.ppg = (3 * s.w + s.d) as f32 / s.n as f32;
        s.win_pct = 100.0 * s.w as f32 / s.n as f32;
    }
    s
}

/// The matches that count, oldest first, and how many were left out.
pub(crate) fn select<'a>(career: &'a Career, q: &Query) -> (Vec<&'a BookMatch>, u32, u32) {
    let (mut list, mut no_l, mut no_s) = (Vec::new(), 0, 0);
    for m in ours(career) {
        match fits(career, q, m) {
            Fit::Yes => list.push(m),
            Fit::NoLineups => no_l += 1,
            Fit::NoShape => no_s += 1,
            Fit::No => {}
        }
    }
    list.sort_by_key(|m| (m.date, m.fixture_id));
    (list, no_l, no_s)
}

// ----------------------------------------------------------------- words

pub struct Names<'a> {
    world: &'a World,
    career: &'a Career,
}

impl<'a> Names<'a> {
    pub fn new(world: &'a World, career: &'a Career) -> Self {
        Names { world, career }
    }

    pub fn player(&self, id: Id) -> String {
        self.world.player(id).map(|p| p.person.display_name()).or_else(|| self.career.statlab.names.get(&id).cloned()).unwrap_or_else(|| "someone".into())
    }

    pub fn club(&self, id: Id) -> String {
        self.career.statlab.clubs.get(&id).cloned().or_else(|| self.world.club(id).map(|c| c.short_name.clone())).unwrap_or_else(|| "them".into())
    }

    pub fn comp(&self, id: Id) -> String {
        self.career.statlab.comps.get(&id).cloned().or_else(|| self.world.competition(id).map(|c| c.name.clone())).unwrap_or_else(|| "competition".into())
    }
}

fn number_word(n: u8) -> String {
    match n {
        2 => "two".into(),
        3 => "three".into(),
        4 => "four".into(),
        5 => "five".into(),
        6 => "six".into(),
        _ => n.to_string(),
    }
}

fn shape_words(want: &str, ours: bool) -> Option<String> {
    if let Some(f) = want.strip_prefix("f:") {
        return Some(if ours { format!("in a {f}") } else { format!("against a {f}") });
    }
    if let Some(n) = want.strip_prefix("back:").and_then(|n| n.parse::<u8>().ok()) {
        let n = number_word(n);
        return Some(if ours { format!("with a back {n}") } else { format!("against a back {n}") });
    }
    None
}

/// The window and score state in words, e.g. "in the first 15 minutes while
/// leading".
pub fn window_words(q: &Query) -> String {
    let w = match (q.from, q.to) {
        (0, t) if t >= 120 => String::new(),
        (0 | 1, 45) => "in the first half".into(),
        (46, 90) => "in the second half".into(),
        (46, t) if t >= 120 => "after half-time".into(),
        (91, _) => "in extra time".into(),
        (0 | 1, t) => format!("in the first {t} minutes"),
        (f, 90) => format!("in the last {} minutes", 91 - f),
        (f, t) if t >= 120 => format!("from the {}th minute on", f),
        (f, t) => format!("between the {f}th and {t}th minute"),
    };
    let s = match q.state.as_str() {
        "leading" => "while ahead",
        "level" => "while level",
        "behind" => "while behind",
        "not_behind" => "while not behind",
        "not_leading" => "while not ahead",
        _ => "",
    };
    [w.as_str(), s].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ")
}

/// The conditions in words, one clause each (season last).
pub fn condition_words(names: &Names, q: &Query) -> Vec<String> {
    let mut out = Vec::new();
    for c in &q.players {
        let n = names.player(c.player);
        out.push(match c.mode.as_str() {
            "started" => format!("when {n} started"),
            "sub" => format!("when {n} came off the bench"),
            "not_played" => format!("without {n}"),
            "not_started" => format!("when {n} did not start"),
            "scored" => format!("when {n} scored"),
            "assisted" => format!("when {n} set up a goal"),
            "on_pitch" => format!("with {n} on the pitch"),
            "off_pitch" => format!("with {n} off the pitch"),
            _ => format!("when {n} played"),
        });
    }
    if let Some(s) = shape_words(&q.formation, true) {
        out.push(s);
    }
    match q.venue.as_str() {
        "home" => out.push("at home".into()),
        "away" => out.push("away from home".into()),
        "neutral" => out.push("at neutral grounds".into()),
        _ => {}
    }
    match q.opponent.as_str() {
        "stronger" => out.push("against stronger sides".into()),
        "weaker" => out.push("against weaker sides".into()),
        "similar" => out.push("against sides of our level".into()),
        o => {
            if let Some(id) = o.strip_prefix("c:").and_then(|id| id.parse::<Id>().ok()) {
                out.push(format!("against {}", names.club(id)));
            }
        }
    }
    if let Some(s) = shape_words(&q.opp_shape, false) {
        out.push(s);
    }
    match q.half_time.as_str() {
        "leading" => out.push("when ahead at half-time".into()),
        "level" => out.push("when level at half-time".into()),
        "behind" => out.push("when behind at half-time".into()),
        _ => {}
    }
    match q.first_goal.as_str() {
        "us" => out.push("when we scored first".into()),
        "them" => out.push("when we conceded first".into()),
        "none" => out.push("in goalless matches".into()),
        _ => {}
    }
    match q.result.as_str() {
        "won" => out.push("in matches we won".into()),
        "drew" => out.push("in matches we drew".into()),
        "lost" => out.push("in matches we lost".into()),
        "unbeaten" => out.push("in matches we did not lose".into()),
        "winless" => out.push("in matches we did not win".into()),
        _ => {}
    }
    match q.competition.as_str() {
        "league" => out.push("in the league".into()),
        "cup" => out.push("in domestic cups".into()),
        "continental" => out.push("in continental competition".into()),
        "playoff" => out.push("in the play-offs".into()),
        "friendly" => out.push("in friendlies".into()),
        "all" => out.push("including friendlies".into()),
        c => {
            if let Some(id) = c.strip_prefix("c:").and_then(|id| id.parse::<Id>().ok()) {
                out.push(format!("in the {}", names.comp(id)));
            }
        }
    }
    out.push(match q.season.as_str() {
        "all" => "across all seasons".into(),
        "this" | "" => "this season".into(),
        y => y.parse::<i32>().map(|y| format!("in {}", season_label(y))).unwrap_or_default(),
    });
    out
}

/// Joins clauses into one phrase: a second "when ..." becomes "and ...".
pub fn join_clauses(clauses: &[String]) -> String {
    let mut out = String::new();
    let mut seen_when = false;
    for c in clauses.iter().filter(|c| !c.is_empty()) {
        let c = if let Some(rest) = c.strip_prefix("when ") {
            if seen_when {
                format!("and {rest}")
            } else {
                seen_when = true;
                c.clone()
            }
        } else {
            c.clone()
        };
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&c);
    }
    out
}

fn matches_word(n: u32) -> String {
    if n == 1 {
        "1 match".into()
    } else {
        format!("{n} matches")
    }
}

fn goals_word(n: u32) -> String {
    if n == 1 {
        "1 goal".into()
    } else {
        format!("{n} goals")
    }
}

/// The answer in one sentence, and whether it is good news.
pub fn headline(q: &Query, s: &Summary, cond: &str, window: &str) -> (String, &'static str) {
    let c = if cond.is_empty() { String::new() } else { format!(" {cond}") };
    if s.n == 0 {
        return ("No matches fit these filters yet.".into(), "neutral");
    }
    let n = s.n;
    match q.focus.as_str() {
        "conceded" | "scored" => {
            let scored = q.focus == "scored";
            let win = if window.is_empty() { String::new() } else { format!(" {window}") };
            let e = s.exposed;
            if e == 0 {
                return (format!("None of the {}{c} had any time{win} to judge.", matches_word(n)), "neutral");
            }
            let of = if e == n { matches_word(e) } else { format!("{} (of {n})", matches_word(e)) };
            if scored {
                if s.scored_in == e && e > 1 {
                    (format!("We have scored{win} in every one of our {of}{c}, {} in all.", goals_word(s.wgf)), "good")
                } else if s.wgf == 0 {
                    (format!("We have not scored{win} in any of our {of}{c}."), "bad")
                } else {
                    (format!("We have scored {}{win} in {of}{c}, finding the net in {} of them.", goals_word(s.wgf), s.scored_in), "neutral")
                }
            } else if s.wga == 0 {
                (format!("We have not conceded{win} in any of our {of}{c}."), "good")
            } else if s.conceded_in == e && e > 1 {
                (format!("We have conceded{win} in every one of our {of}{c}, {} in all.", goals_word(s.wga)), "bad")
            } else {
                (format!("We have conceded {}{win} in {of}{c}, keeping them out in {}.", goals_word(s.wga), e - s.conceded_in), "neutral")
            }
        }
        _ => {
            if s.w == n {
                if n == 1 {
                    (format!("We won the only match{c}."), "good")
                } else {
                    (format!("We have won all {n} matches{c}."), "good")
                }
            } else if s.l == 0 {
                (format!("We are unbeaten in all {n} matches{c} ({} won, {} drawn).", s.w, s.d), "good")
            } else if s.l == n {
                if n == 1 {
                    (format!("We lost the only match{c}."), "bad")
                } else {
                    (format!("We have lost all {n} matches{c}."), "bad")
                }
            } else if s.w == 0 {
                (format!("We have not won any of the {n} matches{c} ({} drawn, {} lost).", s.d, s.l), "bad")
            } else {
                (format!("We have won {} of {n} matches{c} ({}-{}-{}), {:.2} points a game.", s.w, s.w, s.d, s.l, s.ppg), "neutral")
            }
        }
    }
}

fn minute_label(minute: u16, stoppage: u16) -> String {
    if stoppage > 0 {
        format!("{minute}+{stoppage}'")
    } else {
        format!("{minute}'")
    }
}

const BANDS: [(u16, u16, &str); 7] =
    [(0, 15, "0-15"), (16, 30, "16-30"), (31, 45, "31-45"), (46, 60, "46-60"), (61, 75, "61-75"), (76, 90, "76-90"), (91, 120, "Extra time")];

pub fn run(world: &World, career: &Career, q: &Query) -> QueryResult {
    let names = Names::new(world, career);
    let (list, no_lineups, no_shape) = select(career, q);
    let summary = summarise(q, &list);
    let clauses = condition_words(&names, q);
    let window = window_words(q);
    let (headline, tone) = headline(q, &summary, &join_clauses(&clauses), &window);

    let base_q = q.baseline();
    let baseline = (base_q != *q).then(|| {
        let (b, _, _) = select(career, &base_q);
        summarise(&base_q, &b)
    });

    // Minute bands, scorers, rows.
    let mut bands: Vec<Band> =
        BANDS.iter().map(|(a, b, l)| Band { label: (*l).into(), scored: 0, conceded: 0, in_window: *a <= q.to && *b >= q.from && !q.whole_match() }).collect();
    let mut scorers: BTreeMap<Id, (u32, u32, u32)> = BTreeMap::new();
    let mut rows = Vec::new();
    for m in &list {
        let p = part(q, m);
        for (i, g) in m.goals.iter().enumerate() {
            if p.any_window[i] {
                let b = BANDS.iter().position(|(a, b, _)| g.minute >= *a && g.minute <= *b).unwrap_or(6);
                if g.ours {
                    bands[b].scored += 1;
                } else {
                    bands[b].conceded += 1;
                }
            }
            if p.counted[i] && g.ours {
                if !g.own_goal {
                    scorers.entry(g.scorer).or_default().0 += 1;
                }
                if let Some(a) = g.assist {
                    scorers.entry(a).or_default().1 += 1;
                }
            }
        }
        for pl in m.players.iter().filter(|p| p.played()) {
            if let Some(e) = scorers.get_mut(&pl.id) {
                e.2 += 1;
            }
        }
        rows.push(MatchRow {
            fixture_id: m.fixture_id,
            date: m.date,
            season: season_label(m.season),
            competition: names.comp(m.competition_id),
            cat: m.cat,
            round: m.round.clone(),
            opponent_id: m.opponent_id,
            opponent: names.club(m.opponent_id),
            venue: m.venue,
            gf: m.gf,
            ga: m.ga,
            penalties: m.penalties,
            result: match m.outcome() {
                1 => "W",
                0 => "D",
                _ => "L",
            }
            .into(),
            half_time: m.half_time(),
            formation: m.formation.clone(),
            opp_formation: m.opp_formation.clone(),
            wgf: p.wgf,
            wga: p.wga,
            exposed: p.minutes > 0,
            goals: m
                .goals
                .iter()
                .enumerate()
                .map(|(i, g)| GoalRow {
                    minute: minute_label(g.minute, g.stoppage),
                    ours: g.ours,
                    name: format!(
                        "{}{}",
                        names.player(g.scorer),
                        if g.own_goal {
                            " (og)"
                        } else if g.penalty {
                            " (pen)"
                        } else {
                            ""
                        }
                    ),
                    counted: p.counted[i],
                })
                .collect(),
            lineups: m.lineups,
        });
    }
    if !list.iter().any(|m| m.extra_time) {
        bands.pop();
    }
    // Scorers who scored in a match without line-ups still count once.
    let mut scorers: Vec<ScorerRow> = scorers
        .into_iter()
        .filter(|(_, (g, a, _))| g + a > 0)
        .map(|(id, (g, a, apps))| ScorerRow { id, name: names.player(id), goals: g, assists: a, apps })
        .collect();
    scorers.sort_by(|a, b| b.goals.cmp(&a.goals).then(b.assists.cmp(&a.assists)).then(a.name.cmp(&b.name)));
    scorers.truncate(10);

    // Runs inside the matches that count.
    let (mut wins, mut unbeaten, mut best_w, mut best_u) = (0u32, 0u32, 0u32, 0u32);
    for m in &list {
        let o = m.outcome();
        wins = if o > 0 { wins + 1 } else { 0 };
        unbeaten = if o >= 0 { unbeaten + 1 } else { 0 };
        best_w = best_w.max(wins);
        best_u = best_u.max(unbeaten);
    }
    let current = current_run(&list);
    rows.reverse();

    QueryResult {
        headline,
        tone: tone.into(),
        conditions: clauses,
        window,
        windowed: q.windowed(),
        n: summary.n,
        summary,
        baseline,
        bands,
        scorers,
        runs: Runs { best_wins: best_w, best_unbeaten: best_u, current },
        rows,
        no_lineups,
        no_shape,
    }
}

/// The run the club is on, in words ("Unbeaten in 5").
pub(crate) fn current_run(list: &[&BookMatch]) -> String {
    let Some(last) = list.last() else { return String::new() };
    let count = |f: &dyn Fn(i8) -> bool| list.iter().rev().take_while(|m| f(m.outcome())).count();
    let (n, what) = if last.outcome() > 0 {
        (count(&|o| o > 0), "Won")
    } else if last.outcome() == 0 {
        let u = count(&|o| o >= 0);
        let wl = count(&|o| o <= 0);
        if u >= wl {
            (u, "Unbeaten in")
        } else {
            (wl, "Without a win in")
        }
    } else {
        (count(&|o| o < 0), "Lost")
    };
    let u = count(&|o| o >= 0);
    if what == "Won" && u > n {
        return format!("Unbeaten in {u} ({n} wins in a row)");
    }
    let wl = count(&|o| o <= 0);
    if what == "Lost" && wl > n {
        return format!("Without a win in {wl} ({n} defeats in a row)");
    }
    if what == "Won" || what == "Lost" {
        format!("{what} {n} in a row")
    } else {
        format!("{what} {n}")
    }
}

// ------------------------------------------------------- with and without

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImpactRow {
    pub id: Id,
    pub name: String,
    pub position: String,
    pub current: bool,
    pub apps: u32,
    pub starts: u32,
    pub minutes: u32,
    pub goals: u32,
    pub assists: u32,
    pub rating: f32,
    pub with: Summary,
    pub without: Summary,
    /// Points a game with him minus without him.
    pub ppg_diff: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImpactView {
    pub n: u32,
    pub scope: String,
    pub no_lineups: u32,
    pub rows: Vec<ImpactRow>,
}

/// Every player's record with and without him, inside the question's match
/// filters (player conditions and the minute window are ignored).
pub fn impact(world: &World, career: &Career, q: &Query) -> ImpactView {
    let names = Names::new(world, career);
    let scope = Query { players: Vec::new(), from: 0, to: 120, state: "any".into(), ..q.clone() };
    let (all, _, _) = select(career, &scope);
    let list: Vec<&BookMatch> = all.iter().copied().filter(|m| m.lineups).collect();
    let no_lineups = (all.len() - list.len()) as u32;
    let mut ids: Vec<Id> = list.iter().flat_map(|m| m.players.iter().filter(|p| p.played()).map(|p| p.id)).collect();
    ids.sort_unstable();
    ids.dedup();
    let mut rows = Vec::new();
    for id in ids {
        let (with, without): (Vec<&BookMatch>, Vec<&BookMatch>) = list.iter().copied().partition(|m| m.player(id).is_some_and(|p| p.played()));
        let mine: Vec<_> = with.iter().filter_map(|m| m.player(id)).collect();
        let apps = mine.len() as u32;
        let rated: Vec<f32> = mine.iter().map(|p| p.rating).filter(|r| *r > 0.0).collect();
        let ws = summarise(&scope, &with);
        let wo = summarise(&scope, &without);
        let p = world.player(id);
        rows.push(ImpactRow {
            id,
            name: names.player(id),
            position: p.map(|p| format!("{:?}", p.position)).unwrap_or_default(),
            current: p.is_some_and(|p| p.club_id == Some(career.club_id)),
            apps,
            starts: mine.iter().filter(|p| p.part == Part::Start).count() as u32,
            minutes: mine.iter().map(|p| u32::from(p.minutes)).sum(),
            goals: with.iter().map(|m| m.goals.iter().filter(|g| g.ours && !g.own_goal && g.scorer == id).count() as u32).sum(),
            assists: with.iter().map(|m| m.goals.iter().filter(|g| g.ours && g.assist == Some(id)).count() as u32).sum(),
            rating: if rated.is_empty() { 0.0 } else { rated.iter().sum::<f32>() / rated.len() as f32 },
            ppg_diff: if wo.n > 0 { ws.ppg - wo.ppg } else { 0.0 },
            with: ws,
            without: wo,
        });
    }
    rows.sort_by(|a, b| b.apps.cmp(&a.apps).then(a.name.cmp(&b.name)));
    let clauses = condition_words(&names, &scope);
    ImpactView { n: list.len() as u32, scope: join_clauses(&clauses), no_lineups, rows }
}
