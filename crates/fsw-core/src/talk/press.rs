//! Press conferences as a room full of reporters.
//!
//! Three to six named journalists from different outlets come in, each with
//! a style (hostile, probing, fair, friendly, tabloid) and an angle of their
//! own (results, transfers, the dressing room, the board, the fans). They
//! ask four to eight questions between them, built from what is public about
//! the club: the last result, the table, injuries, rumours, a player's form,
//! the derby next week. They follow up when the manager dodges, pounce on a
//! bold line, and remember: say "we're going up" in October and "we just want
//! to survive" in December, and someone will read your old quote back to you.
//!
//! With AI on (U1), the model judges each answer: how it came across, what
//! it does to the squad's morale, the board's confidence, the asking
//! reporter's view of the manager, the room's temperature and a player
//! asked about, whether the asker presses the point, and the angle the
//! papers take; the game applies it inside the caps in [`LED_KNOBS`]. A
//! broken verdict changes nothing. Without a model (or when it fails) the
//! rules decide what each answer does and the templates word it all.
//!
//! One person from the club may sit beside the manager: see [`guest`].

use serde::{Deserialize, Serialize};

use super::press_guest as guest;
use super::chat::{self, Approach, Conversation, ConversationView, LogEntry, LogKind, NpcReply, Plan, Turn};
use super::facts::{Draft, Scope, Topic, Truth};
use super::prompt::{self, estimate, Prompt};
use super::{memory, mentions, relations, Who};
use crate::career::{agenda, news, Career, FixtureKind};
use crate::date::Date;
use crate::model::{Id, MediaReach, SquadRole, World};
use crate::rng::{hash_str, Rng};

/// Lines kept in the press book (what the manager has told the papers).
const KEEP_SAID: usize = 40;
crate::knobs! {
    KNOBS in "press", group "talk", section "Press conferences";
    /// How far back a reporter digs for an old quote.
    MEMORY_DAYS: i64 = 150;
    /// How far back a reporter digs for an old quote.
    pub MAX_FOLLOW_UPS: u8 = 3;
}

crate::knobs! {
    FLOOR_KNOBS in "press_floor", group "talk", section "Who asks next at a press conference";
    /// Questions that the reporters bring beyond what there is time for. Whoever you call on takes somebody else's place.
    pub SPARE_QUESTIONS: u8 = 2 => [0, 4];
    /// Trust lost in you by a reporter whose hand you keep passing over while you call on others again (once per conference).
    pub SNUB_TRUST: i32 = 1 => [0, 10];
}

crate::knobs! {
    STORM_KNOBS in "press_storm", group "talk", section "Storming out of the press room";
    /// Board confidence lost when you leave before the last question (capped by "AI-led press conferences > board per conference").
    pub STORM_BOARD: f32 = 1.0 => [0.0, 10.0];
    /// Trust every reporter in the room loses in you (those still waiting to ask also remember it).
    pub STORM_TRUST: i32 = 2 => [0, 10];
    /// Squad morale lost when the papers make a story of it (capped by "AI-led press conferences > squad per conference").
    pub STORM_SQUAD: i32 = 1 => [0, 10];
}

/// True while a press conference still has questions to come: leaving now
/// counts as storming out.
pub fn storming_out(c: &chat::Conversation) -> bool {
    c.open && c.presser.as_ref().is_some_and(|p| p.asked < p.planned)
}

crate::knobs! {
    LED_KNOBS in "press_led", group "ai", section "AI-led press conferences";
    /// 1 = with AI on, the model judges each answer at a press conference and decides what it does (inside the caps here); 0 = the game's own rules decide.
    pub AI_DECIDES: u8 = 1 => [0, 1];
    /// Most one answer can move the squad's morale (they read the papers).
    pub SQUAD_ANSWER: i32 = 3 => [0, 10];
    /// Most a whole press conference can move the squad's morale.
    pub SQUAD_CONFERENCE: i32 = 6 => [0, 20];
    /// Most one answer can move the board's confidence.
    pub BOARD_ANSWER: f32 = 1.0 => [0.0, 5.0];
    /// Most a whole press conference can move the board's confidence.
    pub BOARD_CONFERENCE: f32 = 3.0 => [0.0, 10.0];
    /// Most one answer can move the asking reporter's opinion of you.
    pub REPORTER_ANSWER: i32 = 2 => [0, 5];
    /// Most one answer can raise or cool the room's temperature.
    pub HEAT_ANSWER: i32 = 2 => [0, 5];
    /// Most one answer about a player can move his morale.
    pub PLAYER_ANSWER: i32 = 6 => [0, 15];
}

/// The model's verdict on one answer at a press conference.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PressVerdict {
    /// How the answer came across, as one of the familiar press approaches.
    pub read_as: Option<Approach>,
    pub squad: f64,
    pub board: f64,
    pub reporter: f64,
    pub heat: f64,
    pub player: f64,
    /// The asker presses the point.
    pub follow_up: bool,
    /// The angle the papers will take, in a few words.
    pub headline: Option<String>,
}

fn approach_key(a: Approach) -> &'static str {
    match a {
        Approach::Confident => "confident",
        Approach::BackPlayers => "back_players",
        Approach::BlamePlayers => "blame_players",
        Approach::Deflect => "deflect",
        Approach::Humour => "humour",
        Approach::MindGames => "mind_games",
        Approach::Abuse => "abuse",
        _ => "calm",
    }
}

const PRESS_APPROACHES: [Approach; 7] =
    [Approach::Calm, Approach::Confident, Approach::BackPlayers, Approach::BlamePlayers, Approach::Deflect, Approach::Humour, Approach::MindGames];

fn parse_read_as(raw: &str) -> Option<Approach> {
    let t = raw.trim().to_lowercase().replace([' ', '-'], "_");
    if let Some(a) = PRESS_APPROACHES.iter().find(|a| approach_key(**a) == t) {
        return Some(*a);
    }
    match t.as_str() {
        "cautious" | "measured" | "professional" | "neutral" | "diplomatic" | "composed" => Some(Approach::Calm),
        "bold" | "ambitious" | "assertive" | "optimistic" => Some(Approach::Confident),
        "back_player" | "backing" | "supportive" | "praise" | "praise_players" | "defend_players" | "defend_player" => Some(Approach::BackPlayers),
        "blame_player" | "blame" | "critical" | "criticise" | "criticize" | "criticise_players" | "criticize_players" => Some(Approach::BlamePlayers),
        "dodge" | "evasive" | "defensive" | "no_comment" => Some(Approach::Deflect),
        "humor" | "joke" | "funny" | "lighthearted" => Some(Approach::Humour),
        "mindgames" | "provocative" | "taunt" => Some(Approach::MindGames),
        "abuse" | "abusive" => Some(Approach::Abuse),
        _ => None,
    }
}

/// Reads the `changes` of a model's answer. Individual malformed fields are
/// skipped rather than discarding the entire verdict; returns `None` only when
/// `v` is not a JSON object or every present press field was invalid.
pub fn read_verdict(v: &serde_json::Value) -> Option<PressVerdict> {
    use serde_json::Value;
    let o = v.as_object()?;
    let mut valid_fields = 0usize;
    let mut bad_fields = 0usize;
    let read_as = match o.get("read_as") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => match parse_read_as(s) {
            Some(a) => {
                valid_fields += 1;
                Some(a)
            }
            None => {
                bad_fields += 1;
                None
            }
        },
        _ => {
            bad_fields += 1;
            None
        }
    };
    let follow_up = match o.get("follow_up") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => {
            valid_fields += 1;
            *b
        }
        Some(Value::String(s)) => match s.trim().to_lowercase().as_str() {
            "true" | "yes" => {
                valid_fields += 1;
                true
            }
            "false" | "no" => {
                valid_fields += 1;
                false
            }
            _ => {
                bad_fields += 1;
                false
            }
        },
        _ => {
            bad_fields += 1;
            false
        }
    };
    let headline = match o.get("headline") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            let clean: String = s.trim().trim_matches('"').chars().take(90).collect();
            if !clean.is_empty() && clean != "null" && clean != "none" {
                valid_fields += 1;
                Some(clean)
            } else {
                None
            }
        }
        _ => {
            bad_fields += 1;
            None
        }
    };
    let mut num = |k: &str| -> f64 {
        match o.get(k) {
            None | Some(Value::Null) => 0.0,
            Some(Value::Number(n)) => match n.as_f64().filter(|x| x.is_finite()) {
                Some(x) => {
                    valid_fields += 1;
                    x
                }
                None => {
                    bad_fields += 1;
                    0.0
                }
            },
            Some(Value::String(s)) => match s.trim().trim_start_matches('+').parse::<f64>().ok().filter(|x| x.is_finite()) {
                Some(x) => {
                    valid_fields += 1;
                    x
                }
                None => {
                    let low = s.trim().to_lowercase();
                    if low.is_empty() || low == "none" || low == "null" {
                        0.0
                    } else {
                        bad_fields += 1;
                        0.0
                    }
                }
            },
            _ => {
                bad_fields += 1;
                0.0
            }
        }
    };
    let squad = num("squad_morale");
    let board = num("board_confidence");
    let reporter = num("reporter");
    let heat = num("heat");
    let player = num("player_morale");
    if valid_fields == 0 && bad_fields > 0 {
        return None;
    }
    Some(PressVerdict { read_as, squad, board, reporter, heat, player, follow_up, headline })
}

/// Whether the model judges press answers (with AI on).
pub fn ai_decides() -> bool {
    AI_DECIDES() == 1
}

// ------------------------------------------------------------------ types

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Hostile,
    Probing,
    Fair,
    Friendly,
    Tabloid,
}

impl Style {
    pub fn label(self) -> &'static str {
        match self {
            Style::Hostile => "Hostile",
            Style::Probing => "Probing",
            Style::Fair => "Fair",
            Style::Friendly => "Friendly",
            Style::Tabloid => "Tabloid",
        }
    }

    fn brief(self) -> &'static str {
        match self {
            Style::Hostile => "sceptical of the manager, pointed",
            Style::Probing => "dogged, wants a straight answer",
            Style::Fair => "measured and professional",
            Style::Friendly => "warm, on good terms with the club",
            Style::Tabloid => "chasing a headline, cheeky",
        }
    }
}

/// What a question is about.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Angle {
    Result,
    Fixture,
    Rivalry,
    Table,
    Tactics,
    Transfers,
    Player,
    Injuries,
    DressingRoom,
    Discipline,
    Board,
    Future,
    Fans,
    Callback,
    Human,
}

impl Angle {
    pub fn label(self) -> &'static str {
        match self {
            Angle::Result => "The result",
            Angle::Fixture => "Next match",
            Angle::Rivalry => "Rivalry",
            Angle::Table => "The table",
            Angle::Tactics => "Tactics",
            Angle::Transfers => "Transfers",
            Angle::Player => "A player",
            Angle::Injuries => "Injuries",
            Angle::DressingRoom => "Dressing room",
            Angle::Discipline => "Discipline",
            Angle::Board => "The board",
            Angle::Future => "Your future",
            Angle::Fans => "The fans",
            Angle::Callback => "Your own words",
            Angle::Human => "Personal",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Reporter {
    pub id: Id,
    pub name: String,
    pub outlet: String,
    pub outlet_id: Id,
    /// Newspaper, radio, TV, fan site.
    pub medium: String,
    pub style: Style,
    /// What they want to talk about.
    pub angle: Angle,
    /// How they feel about the manager today, -10 to 10.
    pub warmth: i32,
    pub asked: u8,
    /// 1 sober to 100 sensational (their outlet's and their own).
    pub sensational: u8,
    /// How often the manager called on somebody else while this hand was up
    /// for a first question.
    #[serde(default)]
    pub passed: u8,
    /// The room has noticed that this one is passed over. Once is enough.
    #[serde(default)]
    pub snubbed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Question {
    /// Index into the reporters.
    pub by: usize,
    pub angle: Angle,
    pub text: String,
    /// The person it is about.
    #[serde(default)]
    pub about: Option<Who>,
    /// A follow-up to the last answer.
    #[serde(default)]
    pub follow_up: bool,
    /// The manager's old words, read back to him.
    #[serde(default)]
    pub quote: Option<String>,
    /// The model's words for it, as long as it is the next one in line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worded: Option<String>,
    /// Asked of whoever sits beside the manager, not of the manager.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub to_guest: bool,
    /// The guest has given a view on it already.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub viewed: bool,
}

impl Question {
    pub fn new(by: usize, angle: Angle, text: String) -> Question {
        Question { by, angle, text, about: None, follow_up: false, quote: None, worded: None, to_guest: false, viewed: false }
    }
}

/// The next morning's papers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Headline {
    pub outlet: String,
    pub medium: String,
    pub text: String,
    /// "glowing", "neutral", "critical" or "sensational".
    pub tone: String,
    /// The line it was built on.
    pub quote: String,
    #[serde(default)]
    pub by_ai: bool,
    /// Whose words they are, when it is not the manager's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Presser {
    pub reporters: Vec<Reporter>,
    /// Questions still to ask. There are more than the press officer allows,
    /// so whoever is called on takes the place of somebody else.
    pub queue: Vec<Question>,
    pub current: Option<Question>,
    /// Reporters with a hand up, in the order in which the press officer
    /// would take them. Only between two questions, when nobody has the floor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hands: Vec<usize>,
    /// Main questions asked so far (excluding follow-ups).
    pub asked: u8,
    /// Main questions the press officer allows.
    pub planned: u8,
    pub follow_ups: u8,
    /// The room's temperature, -10 (warm) to 10 (hostile).
    pub heat: i32,
    /// "Pre-match", "Post-match", "New appointment", "Under pressure"...
    pub occasion: String,
    #[serde(default)]
    pub headlines: Vec<Headline>,
    /// Stances taken this time: (key, stance, quote).
    #[serde(default)]
    pub stances: Vec<(String, i8, String)>,
    /// The manager contradicted something said before.
    #[serde(default)]
    pub caught_out: u8,
    /// Angles the reporters took from the answers (AI-led), newest last.
    #[serde(default)]
    pub angles: Vec<String>,
    /// Board confidence moved by this conference so far (AI-led).
    #[serde(default)]
    pub board_moved: f32,
    /// Structured Q&A log for headline generation: (topic_label, manager_quote).
    #[serde(default)]
    pub qa_log: Vec<(String, String)>,
    /// Players who already received a press memory in this conference (prevents double-stamping on follow-ups).
    #[serde(default)]
    pub player_memories: Vec<Id>,
    /// Net player morale deltas recorded in this conference: (player_id, delta).
    #[serde(default)]
    pub player_moved: Vec<(Id, i32)>,
    /// Nobody has sat down yet: the manager may still bring somebody along.
    /// The first answer settles it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub seating: bool,
    /// Who sits beside the manager.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<guest::Guest>,
    /// Who was asked to come along and said no.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declined: Vec<Who>,
}

impl Presser {
    pub fn asker(&self) -> Option<&Reporter> {
        self.current.as_ref().and_then(|q| self.reporters.get(q.by))
    }

    pub fn mood(&self) -> &'static str {
        match self.heat {
            h if h >= 6 => "Hostile",
            h if h >= 3 => "Tense",
            h if h >= -1 => "Lively",
            h if h >= -4 => "Relaxed",
            _ => "Warm",
        }
    }
}

/// Something the manager told the press.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Said {
    pub date: Date,
    pub journalist: Id,
    pub outlet: String,
    /// "ambition", "player:12", "transfers", "sell:12", "future", "harmony".
    pub key: String,
    /// +1 or -1.
    pub stance: i8,
    pub text: String,
}

/// What the press remember, saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Book {
    #[serde(default)]
    pub said: Vec<Said>,
}

// ------------------------------------------------------------------ helpers

pub(super) fn club_name(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.name.clone()).unwrap_or_default()
}

pub(super) fn short_quote(s: &str, n: usize) -> String {
    let plain = mentions::plain(s);
    let t = plain.trim();
    if t.chars().count() <= n {
        return t.to_string();
    }
    let mut out: String = t.chars().take(n).collect();
    if let Some(i) = out.rfind(' ') {
        out.truncate(i);
    }
    out.push('…');
    out
}

pub(super) fn pick<'a>(rng: &mut Rng, l: &[&'a str]) -> &'a str {
    l[rng.range_u32(0, l.len() as u32 - 1) as usize]
}

/// The career club's last played match: (fixture, goals for, goals against).
pub(super) fn last_match(career: &Career) -> Option<(&crate::career::Fixture, u8, u8)> {
    let club = career.club_id;
    career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club || f.away == club)).max_by_key(|f| (f.date, f.id)).map(|f| {
        let r = f.result.as_ref().unwrap();
        if f.home == club {
            (f, r.home_goals, r.away_goals)
        } else {
            (f, r.away_goals, r.home_goals)
        }
    })
}

/// Compact verified match-film moments from the last match so press prompts stay grounded.
fn film_press_context(world: &World, career: &Career) -> Option<String> {
    let (f, _, _) = last_match(career)?;
    let film = super::film::match_film_view(world, career, Some(f.id));
    let lines: Vec<String> = film
        .highlights
        .iter()
        .filter(|h| matches!(h.verdict_tag.as_str(), "CLEAR_MISS" | "OFF_BALL_LAPSE" | "PRAISE_GROUNDED"))
        .take(3)
        .map(|h| format!("- {}': {} ({}) — {}", h.minute, h.actor_name, h.category, short_quote(&h.detail, 120)))
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(format!("Verified match-film moments vs {} ({}):\n{}\n", film.opponent, film.score, lines.join("\n")))
}

/// Position, points, form in the league.
fn standing(world: &World, career: &Career) -> Option<(usize, usize, Vec<char>, u16)> {
    let league = world.club(career.club_id)?.competition_id;
    let rows = career.table(league);
    let pos = rows.iter().position(|r| r.club_id == career.club_id)?;
    let r = &rows[pos];
    if r.played == 0 {
        return None;
    }
    Some((pos + 1, rows.len(), r.form.clone(), r.goals_against))
}

fn ordinal(n: usize) -> String {
    let s = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{s}")
}

pub(super) fn first(world: &World, who: Who) -> String {
    super::room::person(world, who).map(|p| p.last_name.clone()).unwrap_or_default()
}

// --------------------------------------------------------------- the room

fn style_of(world: &World, career: &Career, j: &crate::model::Journalist, sensational: u8) -> Style {
    let rel = relations::get(world, career, Who::Journalist(j.id), Who::User);
    if sensational >= 65 {
        Style::Tabloid
    } else if rel.trust <= -15 || j.bias >= 70 {
        Style::Hostile
    } else if rel.trust >= 25 || j.relationships >= 75 {
        Style::Friendly
    } else if j.persistence >= 65 || j.investigation >= 70 {
        Style::Probing
    } else {
        Style::Fair
    }
}

fn angle_of(j: &crate::model::Journalist, reach: MediaReach, style: Style) -> Angle {
    let beat = j.beat.to_lowercase();
    if beat.contains("transfer") {
        Angle::Transfers
    } else if beat.contains("investigat") {
        Angle::DressingRoom
    } else if beat.contains("fan") || reach == MediaReach::Fan {
        Angle::Fans
    } else if style == Style::Tabloid {
        Angle::Player
    } else if beat.contains("lower") || beat.contains("clubs") {
        Angle::Tactics
    } else {
        Angle::Result
    }
}

/// Resolves the club's nation code (uppercase, e.g. `"ENG"`).
fn club_nation_code(world: &World, club_id: Id) -> String {
    if let Some(c) = world.club(club_id) {
        if !c.nation.trim().is_empty() {
            return c.nation.trim().to_uppercase();
        }
    }
    world
        .nations
        .first()
        .map(|n| n.code.trim().to_uppercase())
        .unwrap_or_default()
}

fn is_uk_sibling(a: &str, b: &str) -> bool {
    const UK: &[&str] = &["ENG", "SCO", "WAL", "NIR", "IRL", "GBR"];
    UK.contains(&a) && UK.contains(&b)
}

/// Classifies how closely a journalist/outlet matches `club_id`'s nation:
/// `0` = domestic, `1` = close neighbour (e.g. UK/Ireland), `2` = foreign.
pub(crate) fn journalist_nation_tier(world: &World, club_id: Id, j: &crate::model::Journalist) -> u8 {
    let club_code = club_nation_code(world, club_id);
    if club_code.is_empty() {
        return 0;
    }
    let club_nation_name = world
        .nations
        .iter()
        .find(|n| n.code.eq_ignore_ascii_case(&club_code))
        .map(|n| n.name.to_lowercase())
        .unwrap_or_default();
    let club_region = world
        .club(club_id)
        .map(|c| c.region.trim().to_lowercase())
        .unwrap_or_default();
    let j_nat = j.person.nationality.trim().to_uppercase();
    let outlet = world.media_outlets.iter().find(|o| o.id == j.outlet_id);
    let outlet_region = outlet.and_then(|o| o.region.as_deref()).unwrap_or("").trim().to_lowercase();
    let outlet_name = outlet.map(|o| o.name.to_lowercase()).unwrap_or_default();

    // Detect an explicitly foreign outlet (e.g. "FTBL Australia", region "CRC", ".ua").
    let foreign_outlet = world.nations.iter().any(|n| {
        let nc = n.code.trim().to_uppercase();
        if nc.is_empty() || nc == club_code || is_uk_sibling(&nc, &club_code) {
            return false;
        }
        let nn = n.name.trim().to_lowercase();
        let region_foreign = !outlet_region.is_empty()
            && (outlet_region == nc.to_lowercase() || (!nn.is_empty() && outlet_region == nn));
        let name_foreign = nn.len() >= 4
            && outlet_name
                .split(|c: char| !c.is_alphanumeric())
                .any(|tok| tok == nn);
        region_foreign || name_foreign
    });
    if foreign_outlet {
        return 2;
    }

    let outlet_domestic = !outlet_region.is_empty()
        && (outlet_region == club_code.to_lowercase()
            || (!club_nation_name.is_empty() && outlet_region == club_nation_name)
            || (!club_region.is_empty() && outlet_region == club_region));

    if j_nat == club_code || (outlet_domestic && (j_nat.is_empty() || is_uk_sibling(&j_nat, &club_code))) {
        0
    } else if is_uk_sibling(&j_nat, &club_code) {
        1
    } else {
        2
    }
}

/// Picks the reporters who turn up, filtered by the club's nation and
/// weighted by club reputation / tier (local/regional press for lower-league
/// clubs, national press for top-flight clubs).
fn reporters(world: &World, career: &Career, n: usize, rng: &mut Rng) -> Vec<Reporter> {
    let club = world.club(career.club_id);
    let lower_tier = club.is_some_and(|c| c.tier >= 3 || c.reputation < 55);
    let club_name_low = club.map(|c| c.name.to_lowercase()).unwrap_or_default();
    let club_town_low = club.map(|c| c.town.to_lowercase()).unwrap_or_default();
    let club_region_low = club.map(|c| c.region.to_lowercase()).unwrap_or_default();

    let clean_all: Vec<&crate::model::Journalist> = world
        .journalists
        .iter()
        .filter(|j| {
            !crate::database::depth::is_placeholder_journalist_name(&j.person.last_name)
                && !crate::database::depth::is_placeholder_journalist_name(&j.person.first_name)
        })
        .collect();
    let source: Vec<&crate::model::Journalist> = if clean_all.len() >= n {
        clean_all
    } else {
        world.journalists.iter().collect()
    };

    let mut domestic: Vec<&crate::model::Journalist> = Vec::new();
    let mut nearby: Vec<&crate::model::Journalist> = Vec::new();
    let mut foreign: Vec<&crate::model::Journalist> = Vec::new();
    for j in source {
        match journalist_nation_tier(world, career.club_id, j) {
            0 => domestic.push(j),
            1 => nearby.push(j),
            _ => foreign.push(j),
        }
    }

    // Build the active pool strictly domestic-first; only fall back to sibling
    // or foreign journalists if the world lacks enough domestic reporters.
    let mut pool: Vec<&crate::model::Journalist> = domestic;
    if pool.len() < n {
        pool.extend(nearby);
    }
    if pool.len() < n {
        pool.extend(foreign);
    }

    let mut out: Vec<Reporter> = Vec::new();
    let mut outlets: Vec<Id> = Vec::new();
    while out.len() < n && !pool.is_empty() {
        let weights: Vec<f64> = pool
            .iter()
            .map(|j| {
                let o = world.media_outlets.iter().find(|o| o.id == j.outlet_id);
                let reach = if lower_tier {
                    match o.map(|o| o.reach) {
                        Some(MediaReach::Regional) => 3.5,
                        Some(MediaReach::Fan) => 2.5,
                        Some(MediaReach::National) => 1.4,
                        None => 1.5,
                    }
                } else {
                    match o.map(|o| o.reach) {
                        Some(MediaReach::National) => 3.2,
                        Some(MediaReach::Regional) => 2.0,
                        _ => 1.4,
                    }
                };
                let beat_low = j.beat.to_lowercase();
                let local_beat = if (!club_name_low.is_empty() && beat_low.contains(&club_name_low))
                    || (!club_town_low.is_empty() && beat_low.contains(&club_town_low))
                    || (lower_tier && (beat_low.contains("lower") || (!club_region_low.is_empty() && beat_low.contains(&club_region_low))))
                {
                    1.8
                } else {
                    1.0
                };
                let fresh = if outlets.contains(&j.outlet_id) { 0.15 } else { 1.0 };
                // Reporters who know the manager turn up more often.
                let known = if career.talk.memory.of(Who::Journalist(j.id)).is_empty() { 1.0 } else { 1.8 };
                let nation_bonus = match journalist_nation_tier(world, career.club_id, j) {
                    0 => 4.0,
                    1 => 1.5,
                    _ => 0.35,
                };
                (reach + f64::from(j.influence) / 40.0) * local_beat * fresh * known * nation_bonus
            })
            .collect();
        let k = rng.weighted_index(&weights);
        let j = pool.remove(k);
        let o = world.media_outlets.iter().find(|o| o.id == j.outlet_id);
        let sensational = ((u32::from(o.map(|o| o.sensationalism).unwrap_or(40)) + u32::from(j.sensationalism.max(1))) / 2) as u8;
        let style = style_of(world, career, j, sensational);
        let angle = angle_of(j, o.map(|o| o.reach).unwrap_or(MediaReach::National), style);
        let rel = relations::get(world, career, Who::Journalist(j.id), Who::User);
        let warmth = (i32::from(rel.trust) / 10).clamp(-5, 5)
            + match style {
                Style::Friendly => 2,
                Style::Hostile => -2,
                _ => 0,
            };
        outlets.push(j.outlet_id);
        out.push(Reporter {
            id: j.id,
            name: j.person.full_name(),
            outlet: o.map(|o| o.name.clone()).unwrap_or_else(|| "Freelance".into()),
            outlet_id: j.outlet_id,
            medium: o.map(|o| o.medium.clone()).unwrap_or_else(|| "newspaper".into()),
            style,
            angle,
            warmth,
            asked: 0,
            sensational,
            passed: 0,
            snubbed: false,
        });
    }
    out
}

/// A question idea: what it is about, who it suits, how much it matters.
struct Idea {
    angle: Angle,
    text: String,
    about: Option<Who>,
    weight: f64,
    quote: Option<String>,
    /// Warm/community/praise angle: steer toward Fair/Friendly reporters instead of Hostile/Probing.
    friendly: bool,
}

pub(super) fn wrap(style: Style, text: &str, is_first: bool, rng: &mut Rng) -> String {
    let lead = match style {
        Style::Hostile => pick(rng, &["", "Be honest with us. ", "People are asking: ", "With respect, "]),
        Style::Probing => pick(rng, &["", "Can I press you on something? ", "Let me ask you directly. "]),
        Style::Friendly if is_first => pick(rng, &["", "Morning. ", "Thanks for this. "]),
        Style::Friendly => "",
        Style::Tabloid => pick(rng, &["", "Our readers want to know: ", "Go on then. "]),
        Style::Fair => "",
    };
    format!("{lead}{text}")
}

/// True when a `Topic::Media` public fact is a negative/unrest story rather than
/// a positive community/charity or praise piece.
fn is_negative_media_fact(f: &super::facts::Fact) -> bool {
    if f.truth != Truth::True {
        return true;
    }
    let low = f.text.to_lowercase();
    ["unhapp", "clash", "bust-up", "row", "furious", "refus", "stormed out", "contradict", "criticis", "slammed", "angry", "fine", "dropped"]
        .iter()
        .any(|w| low.contains(w))
}

/// Everything worth asking about today.
fn ideas(world: &World, career: &Career, fixture: Option<u32>, explicit_occasion: Option<&str>, rng: &mut Rng) -> (Vec<Idea>, String, i32) {
    let user = career.club_id;
    let mut out: Vec<Idea> = Vec::new();
    let mut heat = 0;
    let cleaned_explicit = explicit_occasion.map(str::trim).filter(|s| !s.is_empty());
    let has_explicit_occasion = cleaned_explicit.is_some();
    let mut occasion = cleaned_explicit.unwrap_or("Press conference").to_string();
    let today = career.date;
    let add = |out: &mut Vec<Idea>, angle: Angle, text: String, about: Option<Who>, weight: f64| {
        out.push(Idea { angle, text, about, weight, quote: None, friendly: false })
    };
    let add_friendly = |out: &mut Vec<Idea>, angle: Angle, text: String, about: Option<Who>, weight: f64| {
        out.push(Idea { angle, text, about, weight, quote: None, friendly: true })
    };

    // Milestone-specific lead questions so launch/unveiling/deadline pressers feel on-topic.
    let occ_low = occasion.to_lowercase();
    if occ_low.contains("appointment") {
        add_friendly(
            &mut out,
            Angle::Human,
            format!("Welcome to {}. What's your vision for this club and what can the supporters expect?", club_name(world, user)),
            None,
            8.5,
        );
    } else if occ_low.contains("unveiling") {
        add_friendly(
            &mut out,
            Angle::Transfers,
            "A new arrival through the door. What made you move for him and where do you see him fitting in?".into(),
            None,
            8.5,
        );
    } else if occ_low.contains("start of season") || occ_low.contains("start-of-season") {
        add(
            &mut out,
            Angle::Table,
            format!("The new season is almost here. What does success look like for {} this year?", club_name(world, user)),
            None,
            8.0,
        );
    } else if occ_low.contains("deadline day") {
        add(&mut out, Angle::Transfers, "Deadline day is here. Are we expecting any late business before the window shuts?".into(), None, 9.0);
    }

    // The last match, if it was recent (or the one this conference follows).
    let post = fixture.and_then(|f| career.fixture(f)).filter(|f| f.result.is_some()).map(|f| f.id);
    let pre_fixture = fixture.and_then(|f| career.fixture(f)).filter(|f| f.result.is_none());
    let allow_post_occasion = post.is_some() || (!has_explicit_occasion && pre_fixture.is_none());
    if let Some((f, gf, ga)) = last_match(career).filter(|(f, ..)| Some(f.id) == post || f.date.days_until(today) <= 3) {
        let opp = club_name(world, if f.home == user { f.away } else { f.home });
        if allow_post_occasion {
            occasion = "Post-match".into();
        }
        let score = format!("{gf}-{ga}");
        let friendly = f.kind == FixtureKind::Friendly;
        let t = match gf.cmp(&ga) {
            _ if friendly => pick(
                rng,
                &[
                    "{score} in the friendly with {opp}. What did you learn from it?",
                    "A {score} friendly against {opp}. Who caught your eye?",
                    "{score} with {opp}, only a friendly, but how far off full fitness are they?",
                ],
            ),
            std::cmp::Ordering::Greater => {
                heat -= 2;
                pick(
                    rng,
                    &[
                        "A {score} win over {opp}. How pleased are you with that?",
                        "{score} against {opp}. Was that the performance you've been waiting for?",
                        "Three points and {gf} goals against {opp}. Where did you win it?",
                    ],
                )
            }
            std::cmp::Ordering::Less => {
                heat += 3;
                pick(
                    rng,
                    &[
                        "Beaten {score} by {opp}. What went wrong out there?",
                        "A {score} defeat to {opp}. Is that acceptable at this club?",
                        "{opp} beat you {score}. The fans left angry. What do you say to them?",
                    ],
                )
            }
            std::cmp::Ordering::Equal => pick(rng, &["{score} with {opp}. A point gained or two dropped?", "A {score} draw with {opp}. How do you sum it up?"]),
        };
        let text = t.replace("{score}", &score).replace("{opp}", &opp).replace("{gf}", &gf.to_string());
        add(&mut out, Angle::Result, text, None, if allow_post_occasion { 10.0 } else { 4.5 });
        // What the manager did at the final whistle.
        if let Some((q, h)) = crate::career::whistle::press_question(career, f.id, &opp) {
            heat += h;
            add(&mut out, if h > 0 { Angle::Discipline } else { Angle::Fans }, q, None, 9.0);
        }
        // What happened on the touchline.
        if let Some((q, h)) = crate::career::confront::press_question(career, f.id, &opp) {
            heat += h;
            add(&mut out, Angle::Discipline, q, None, 9.5);
        }
        // Manager arrived late or missed kick-off altogether.
        if let Some((q, h)) = crate::career::agenda::absence_press_question(career, f.id, &opp) {
            heat += h;
            add(&mut out, Angle::Discipline, q, None, 9.8);
        }
        if ga >= 3 && !friendly {
            add(&mut out, Angle::Tactics, format!("You've shipped {ga} today. Is the defence a worry?"), None, 5.0);
        }
        if friendly {
            // Nobody boos a friendly.
        } else if gf > ga {
            add(&mut out, Angle::Fans, "The fans were in great voice today. What does that support mean to the players?".into(), None, 2.5);
        } else if gf < ga {
            add(&mut out, Angle::Fans, "There were boos at the final whistle. Do the fans have a point?".into(), None, 4.0);
        }
        // The man of the moment: a scorer.
        if let Some(r) = &f.result {
            if let Some(g) = r.goals.iter().rev().find(|g| world.player(g.player).is_some_and(|p| p.club_id == Some(user))) {
                let n = first(world, Who::Player(g.player));
                add(&mut out, Angle::Player, format!("{n} got on the scoresheet. How important is he to this side?"), Some(Who::Player(g.player)), 3.5);
            }
        }
        // Match-film grounded questions: journalists call out specific mistakes and standout plays.
        let film = super::film::match_film_view(world, career, Some(f.id));
        if let Some(h) = film.highlights.iter().find(|h| h.verdict_tag == "CLEAR_MISS" || h.verdict_tag == "OFF_BALL_LAPSE") {
            let actor = first(world, Who::Player(h.actor_id));
            let min = h.minute;
            let q = match (h.category.as_str(), h.target_id) {
                ("wasteful_shot", Some(tid)) => {
                    let target = first(world, Who::Player(tid));
                    format!("In minute {min}, {actor} went for goal himself when {target} was wide open. Was that the wrong decision?")
                }
                ("missed_pass", Some(tid)) => {
                    let target = first(world, Who::Player(tid));
                    format!("Looking back at minute {min}, {actor} overlooked {target} in a dangerous area and lost it. Do your players need to be sharper in the final third?")
                }
                ("off_ball_lapse", _) => {
                    format!("Fans noticed {actor} was slow to track back in minute {min} as {opp} broke into your half. Are you satisfied with the work rate off the ball?")
                }
                _ => {
                    format!("There was a costly lapse from {actor} in minute {min} against {opp}. Will you be reviewing that clip with him?")
                }
            };
            if gf <= ga {
                heat += 1;
            }
            add(&mut out, Angle::Player, q, Some(Who::Player(h.actor_id)), if gf <= ga { 6.8 } else { 5.4 });
        }
        if let Some(h) = film.highlights.iter().find(|h| h.verdict_tag == "PRAISE_GROUNDED") {
            let actor = first(world, Who::Player(h.actor_id));
            let min = h.minute;
            let q = match (h.action_kind.as_deref(), h.target_id) {
                (Some("key_pass"), Some(tid)) => {
                    let target = first(world, Who::Player(tid));
                    format!("That pass from {actor} to pick out {target} in minute {min} had the press box talking. How pleased were you with his vision today?")
                }
                _ => {
                    format!("{actor}'s clinical finish in minute {min} really caught the eye. How impressed were you with his composure in that moment?")
                }
            };
            add_friendly(&mut out, Angle::Player, q, Some(Who::Player(h.actor_id)), if gf >= ga { 5.6 } else { 4.2 });
        }
    }

    // The next match.
    if let Some(next) = pre_fixture.or_else(|| career.next_fixture()) {
        let opp_id = if next.home == user { next.away } else { next.home };
        let opp = club_name(world, opp_id);
        let rival = world.club(user).is_some_and(|c| c.rival_ids.contains(&opp_id));
        let days = today.days_until(next.date);
        // Never relabel a general/milestone presser as "Pre-match" for a non-competitive friendly.
        if occasion == "Press conference" && days <= 3 && next.kind != FixtureKind::Friendly {
            occasion = "Pre-match".into();
        }
        if rival && next.kind != FixtureKind::Friendly {
            add(
                &mut out,
                Angle::Rivalry,
                format!("It's {opp} next. The derby. What does this one mean to you, and to the city?"),
                None,
                if days <= 7 { 8.0 } else { 3.0 },
            );
            add(
                &mut out,
                Angle::Rivalry,
                format!("Their camp have been saying {opp} will be too strong for you. Any response?"),
                None,
                if days <= 7 { 4.0 } else { 1.0 },
            );
        } else {
            let what = match next.kind {
                FixtureKind::League => "next",
                FixtureKind::Cup => "in the cup",
                FixtureKind::Playoff => "in the play-off",
                FixtureKind::Friendly => "in a friendly",
            };
            let w = if next.kind == FixtureKind::Friendly {
                if has_explicit_occasion { 1.5 } else if days <= 4 { 3.0 } else { 1.5 }
            } else if days <= 4 {
                7.0
            } else {
                2.5
            };
            add(&mut out, Angle::Fixture, format!("{opp} {what}. What are you expecting from them?"), None, w);
        }
    }

    // The table and the form.
    if let Some((pos, of, form, ga)) = standing(world, career) {
        let lost = form.iter().rev().take(5).filter(|c| **c == 'L').count();
        let won = form.iter().rev().take(5).filter(|c| **c == 'W').count();
        if lost >= 3 {
            heat += 3;
            if !has_explicit_occasion && occasion == "Press conference" {
                occasion = "Under pressure".into();
            }
            add(&mut out, Angle::Table, format!("That's {lost} defeats in five. How worried are you?"), None, 8.0);
        } else if won >= 4 {
            heat -= 2;
            add(&mut out, Angle::Table, format!("{won} wins from five. Can anyone stop this side?"), None, 6.0);
        }
        let top = pos <= 2;
        let bottom = pos + 3 > of;
        let t = if top {
            format!("You're {} in the table. Is this a title challenge now?", ordinal(pos))
        } else if bottom {
            heat += 1;
            format!("{} in the table. Are you in a relegation fight?", ordinal(pos))
        } else {
            format!("You sit {} in the table. Where does this season end?", ordinal(pos))
        };
        add(&mut out, Angle::Table, t, None, 5.0);
        if ga >= 15 && usize::from(ga) > of {
            add(&mut out, Angle::Tactics, format!("{ga} goals conceded already. Are you set up too openly?"), None, 3.0);
        }
    }

    // Injuries.
    let hurt: Vec<(Id, u16)> = world
        .squad(user)
        .filter(|p| p.squad == SquadRole::Senior)
        .filter_map(|p| career.players.get(&p.id).filter(|s| s.injury_days > 0).map(|s| (p.id, s.injury_days)))
        .collect();
    if let Some(&(pid, days)) = hurt.iter().max_by_key(|(id, d)| (*d, world.player(*id).map(|p| p.ability).unwrap_or(0))) {
        let n = first(world, Who::Player(pid));
        let t = if hurt.len() >= 4 {
            format!("{} players in the treatment room. Is your training to blame?", hurt.len())
        } else if days >= 28 {
            format!("{n} looks set for a long spell out. How big a blow is that?")
        } else {
            format!("Any news on {n}? When will he be back?")
        };
        add(&mut out, Angle::Injuries, t, Some(Who::Player(pid)), 4.0);
    }

    // Top scorer, and the big names.
    let star = world
        .squad(user)
        .filter(|p| p.squad == SquadRole::Senior)
        .max_by_key(|p| (career.players.get(&p.id).map(|s| s.goals).unwrap_or(0), p.ability));
    if let Some(p) = star {
        let goals = career.players.get(&p.id).map(|s| s.goals).unwrap_or(0);
        let n = p.person.last_name.clone();
        if goals >= 3 {
            add(&mut out, Angle::Player, format!("{n} has {goals} goals already. Big clubs will be watching. Is he for sale?"), Some(Who::Player(p.id)), 4.5);
        } else {
            add(&mut out, Angle::Player, format!("What do you need from {n} this season?"), Some(Who::Player(p.id)), 1.5);
        }
    }

    // A player whose ups and downs are out in the open (Performance Dynamics).
    let mut public: Vec<(Id, crate::pds::Kind, String, f32)> = Vec::new();
    for p in world.squad(user).filter(|p| p.squad == SquadRole::Senior) {
        for st in career.pds.players.get(&p.id).into_iter().flatten() {
            let d = crate::pds::def(st.kind);
            if st.known && d.vis == crate::pds::Vis::Public && d.scope == crate::pds::Scope::Player {
                public.push((p.id, st.kind, st.cause.clone(), st.power * if d.good { 1.0 } else { 1.2 }));
            }
        }
    }
    if let Some((pid, kind, cause, _)) = public.into_iter().max_by(|a, b| a.3.total_cmp(&b.3)) {
        let n = first(world, Who::Player(pid));
        let d = crate::pds::def(kind);
        if d.good {
            add_friendly(&mut out, Angle::Player, format!("{n} has really caught the eye lately ({cause}). What's got into him?"), Some(Who::Player(pid)), 4.0);
        } else {
            add(&mut out, Angle::Player, format!("Things haven't been easy for {n} lately ({cause}). Is he struggling?"), Some(Who::Player(pid)), 4.0);
        }
    }

    // Public club/player stories from the last fortnight.
    for f in career.talk.facts.iter().rev().filter(|f| f.scope == Scope::Public && f.clubs.contains(&user) && f.date.days_until(today) <= 14).take(30) {
        let about = f.about.iter().copied().find(|w| matches!(w, Who::Player(_)));
        match f.topic {
            Topic::Morale => add(&mut out, Angle::DressingRoom, format!("The papers say: {} Is that true?", f.text.trim_end_matches('.')), about, 5.0),
            Topic::Discipline if about.is_some() => {
                add(&mut out, Angle::Discipline, format!("{} Will there be consequences?", f.text.trim()), about, 4.5);
            }
            Topic::Media if about.is_some() && !f.about.contains(&Who::User) => {
                if is_negative_media_fact(f) {
                    add(&mut out, Angle::DressingRoom, format!("{} Is everything settled behind the scenes?", f.text.trim()), about, 4.5);
                } else {
                    add_friendly(
                        &mut out,
                        Angle::Player,
                        format!("{} Nice to see that off the pitch — how pleased are you with him?", f.text.trim()),
                        about,
                        2.5,
                    );
                }
            }
            Topic::Transfer => {
                let rumour = f.truth != Truth::True;
                let t = if rumour {
                    format!("The talk is that {} Anything in it?", lower_first(f.text.trim()))
                } else {
                    format!("{} Any more business to come?", f.text.trim())
                };
                add(&mut out, Angle::Transfers, t, about, if rumour { 5.0 } else { 3.5 });
            }
            _ => {}
        }
    }
    // Unhappy players the reporters have heard of through the grapevine.
    if let Some(p) = world
        .squad(user)
        .filter(|p| p.squad == SquadRole::Senior && career.talk.mood(p.id) <= -35)
        .max_by_key(|p| (p.ability, std::cmp::Reverse(career.talk.mood(p.id))))
    {
        let n = p.person.last_name.clone();
        add(&mut out, Angle::DressingRoom, format!("We're hearing {n} isn't happy at the club. Can you shed any light on that?"), Some(Who::Player(p.id)), 4.0);
    }

    // The window.
    let d = today;
    if d.month == 1 || d.month == 7 || d.month == 8 {
        add(&mut out, Angle::Transfers, "The window's open. Are you in the market, and who are you looking at?".into(), None, 4.0);
    }

    // The board, and the manager's own future.
    let conf = career.clubs.get(&user).map(|c| c.board_confidence).unwrap_or(50.0);
    if conf < 35.0 {
        heat += 2;
        add(&mut out, Angle::Future, "There are reports the board are losing patience. Is your job under threat?".into(), None, 7.0);
    } else if conf >= 75.0 {
        add(&mut out, Angle::Future, "You're being linked with bigger jobs. Would you ever be tempted away?".into(), None, 2.5);
    }
    if agenda::crisis(world, career).is_some() {
        heat += 1;
    }

    // Callbacks: the manager's own words.
    for s in career.talk.press.said.iter().rev().filter(|s| s.date.days_until(today) <= MEMORY_DAYS() && s.date.days_until(today) >= 7).take(6) {
        let when = super::day_text(s.date);
        let t = format!("On {when} you told us \"{}\". Do you still stand by that?", short_quote(&s.text, 90));
        out.push(Idea { angle: Angle::Callback, text: t, about: None, weight: 3.0 + rng.f64() * 2.0, quote: Some(s.text.clone()), friendly: false });
    }

    // Fillers.
    let played = career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == user || f.away == user)).count();
    if played <= 2 && !occ_low.contains("appointment") {
        add_friendly(&mut out, Angle::Human, format!("How are you settling in at {}?", club_name(world, user)), None, 3.0);
    }
    add_friendly(&mut out, Angle::Human, "Away from football, how do you switch off at the moment?".into(), None, 0.8);
    add(&mut out, Angle::Tactics, "Is there anything you want to change in the way the side plays?".into(), None, 1.2);
    add_friendly(&mut out, Angle::Fans, "What's your message to the supporters this week?".into(), None, 1.0);
    if out.iter().all(|i| i.angle != Angle::Table) {
        add(&mut out, Angle::Table, format!("How are things at {} at the moment?", club_name(world, user)), None, 1.0);
    }
    (out, occasion, heat)
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f)
            if !s.starts_with(|c: char| {
                c.is_uppercase() && s.split_whitespace().next().is_some_and(|w| w.len() > 1 && w.chars().nth(1).is_some_and(|x| x.is_uppercase()))
            }) =>
        {
            // Leave names alone: only lower an opening "The"/"A".
            let w = s.split_whitespace().next().unwrap_or("");
            if ["The", "A", "An", "There", "It"].contains(&w) {
                f.to_lowercase().collect::<String>() + c.as_str()
            } else {
                s.to_string()
            }
        }
        _ => s.to_string(),
    }
}

/// Sets up the room for a press conference.
pub fn open(world: &World, career: &Career, fixture: Option<u32>, conv_id: u32) -> Option<Presser> {
    open_with_occasion(world, career, fixture, conv_id, None)
}

/// Sets up the room for a press conference with an optional explicit occasion
/// (e.g. `"New appointment"`, `"Signing unveiling"`, `"Start of season"`, `"Pre-match"`).
pub fn open_with_occasion(world: &World, career: &Career, fixture: Option<u32>, conv_id: u32, explicit_occasion: Option<&str>) -> Option<Presser> {
    if world.journalists.is_empty() {
        return None;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("presser-{}-{conv_id}", career.date)));
    let (mut ideas, occasion, heat) = ideas(world, career, fixture, explicit_occasion, &mut rng);
    let big = ideas.iter().any(|i| matches!(i.angle, Angle::Rivalry) && i.weight >= 4.0);
    let mut planned: i32 = 4;
    if occasion == "Post-match" {
        planned += 1;
    }
    if occasion == "Under pressure" || heat >= 4 {
        planned += 1;
    }
    if big {
        planned += 1;
    }
    planned += rng.range_i64(0, 1) as i32;
    let planned = planned.clamp(4, 8) as u8;
    let n = (usize::from(planned) / 2 + 2).clamp(3, 6).min(world.journalists.len());
    let reps = reporters(world, career, n, &mut rng);

    // Best ideas first, with some chance; one per angle mostly.
    for i in ideas.iter_mut() {
        i.weight *= 0.75 + rng.f64() * 0.5;
    }
    ideas.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    let mut chosen: Vec<Idea> = Vec::new();
    for idea in ideas {
        if chosen.len() >= usize::from(planned + SPARE_QUESTIONS()) {
            break;
        }
        let same = chosen.iter().filter(|c| c.angle == idea.angle).count();
        if same >= 1 && !matches!(idea.angle, Angle::Player | Angle::Callback) || same >= 2 {
            continue;
        }
        if idea.about.is_some() && chosen.iter().any(|c| c.about == idea.about) {
            continue;
        }
        chosen.push(idea);
    }
    // Who asks what: the reporter whose angle it is, or whoever has asked least.
    let mut asked = vec![0u8; reps.len()];
    let mut queue: Vec<Question> = Vec::new();
    for (k, idea) in chosen.into_iter().enumerate() {
        let by = reps
            .iter()
            .enumerate()
            .min_by_key(|(i, r)| {
                let fit = if r.angle == idea.angle { 0 } else { 2 };
                let style_fit = if idea.friendly {
                    match r.style {
                        Style::Friendly => -2,
                        Style::Fair => -1,
                        Style::Hostile | Style::Probing => 2,
                        Style::Tabloid => 1,
                    }
                } else if matches!(idea.angle, Angle::Future | Angle::Callback | Angle::Discipline)
                    && matches!(r.style, Style::Hostile | Style::Probing | Style::Tabloid)
                {
                    -1
                } else {
                    0
                };
                // The cameras open with the question of the day.
                let opens = if k == 0 && turn_of(&r.medium) == 0 { -8 } else { 0 };
                (i32::from(asked[*i]) * 3 + fit + style_fit + opens, *i)
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        asked[by] += 1;
        let wrap_style = if idea.friendly && matches!(reps[by].style, Style::Hostile | Style::Probing) {
            Style::Fair
        } else {
            reps[by].style
        };
        let text = wrap(wrap_style, &idea.text, queue.is_empty(), &mut rng);
        queue.push(Question { about: idea.about, quote: idea.quote, ..Question::new(by, idea.angle, text) });
    }
    let base = reps.iter().map(|r| -r.warmth).sum::<i32>() / reps.len().max(1) as i32;
    // On a quiet day there are fewer questions than time.
    let planned = planned.min(queue.len().clamp(1, 8) as u8);
    let mut p = Presser {
        reporters: reps,
        queue,
        current: None,
        hands: vec![],
        asked: 0,
        planned,
        follow_ups: 0,
        heat: (heat + base).clamp(-10, 10),
        occasion,
        headlines: vec![],
        stances: vec![],
        caught_out: 0,
        angles: Vec::new(),
        board_moved: 0.0,
        qa_log: Vec::new(),
        player_memories: Vec::new(),
        player_moved: Vec::new(),
        seating: true,
        guest: None,
        declined: Vec::new(),
    };
    next(&mut p);
    Some(p)
}

/// The order of a real press room: television first, then the papers, then
/// radio and everybody else.
fn turn_of(medium: &str) -> u8 {
    let m = medium.to_lowercase();
    if m.contains("tv") || m.contains("television") {
        0
    } else if m.contains("paper") {
        1
    } else {
        2
    }
}

/// Everybody who still has a question, in the order in which the press
/// officer takes them: whoever has asked least, and then by [`turn_of`].
pub(super) fn waiting(p: &Presser) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for q in &p.queue {
        if q.by < p.reporters.len() && !out.contains(&q.by) {
            out.push(q.by);
        }
    }
    out.sort_by_key(|&i| (p.reporters[i].asked, turn_of(&p.reporters[i].medium)));
    out
}

/// Gives the floor to a reporter who has a question, or to the one whom the
/// press officer would take.
pub(super) fn give_floor(p: &mut Presser, reporter: Option<usize>) -> bool {
    let Some(by) = reporter.or_else(|| waiting(p).first().copied()) else {
        p.hands.clear();
        p.current = None;
        return false;
    };
    let Some(pos) = p.queue.iter().position(|q| q.by == by) else { return false };
    let q = p.queue.remove(pos);
    // The words of the model fitted this moment only.
    for other in &mut p.queue {
        other.worded = None;
    }
    p.reporters[by].asked += 1;
    p.asked += 1;
    p.hands.clear();
    p.current = Some(q);
    true
}

/// Moves on to the question that the press officer would take.
fn next(p: &mut Presser) -> bool {
    give_floor(p, None)
}

/// The conference with somebody on the floor. Whoever speaks while the hands
/// are up answers the one whom the press officer points at.
fn on_the_floor(p: &Presser) -> Presser {
    let mut p = p.clone();
    if p.current.is_none() && !p.hands.is_empty() {
        next(&mut p);
    }
    p
}

/// A line of the conference, for the transcript.
pub(super) fn line(speaker: Option<&Reporter>, text: String, tone: Option<&str>) -> Turn {
    Turn {
        user: false,
        text,
        tone: tone.map(Into::into),
        by_ai: false,
        note: None,
        speaker: speaker.map(self::speaker),
        speaker_who: speaker.map(|r| Who::Journalist(r.id)),
        pace: None,
        mood: None,
        deltas: Vec::new(),
        delta_reasons: Vec::new(),
        quote: None,
        show: None,
        suggested_offer: None,
        suggested_tactic: None,
    }
}

/// What the press officer says.
pub(super) fn officer(text: &str) -> Turn {
    Turn { speaker: Some("Press officer".into()), ..line(None, text.into(), Some("room")) }
}

/// The reporter on the floor asks.
fn ask(c: &mut Conversation) {
    let Some(p) = c.presser.as_mut() else { return };
    let (Some(r), Some(q)) = (p.asker().cloned(), p.current.as_mut()) else { return };
    let by_ai = q.worded.is_some();
    if let Some(words) = q.worded.take() {
        q.text = words;
    }
    let turn = Turn { by_ai, quote: q.quote.clone(), ..line(Some(&r), q.text.clone(), None) };
    c.turns.push(turn);
    c.with = Who::Journalist(r.id);
    c.with_name = r.name;
}

/// "Name (Outlet)", for the transcript.
pub fn speaker(r: &Reporter) -> String {
    format!("{} · {}", r.name, r.outlet)
}

/// The opening lines: the press officer starts things, the first reporter asks.
pub fn opening(p: &Presser) -> Vec<Turn> {
    let room: Vec<String> = p.reporters.iter().map(|r| r.outlet.clone()).collect();
    const COUNT: [&str; 9] = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight"];
    let text = format!(
        "{} reporters are in: {}. The press officer opens: \"Right, we'll make a start. {} question{} today, please.\"",
        p.reporters.len(),
        room.join(", "),
        COUNT[usize::from(p.planned).min(8)],
        if p.planned == 1 { "" } else { "s" }
    );
    let mut out = vec![line(None, text, Some("room"))];
    if let Some(g) = &p.guest {
        let role = if g.signing { "your new signing".to_string() } else { format!("your {}", g.role.to_lowercase()) };
        let with = g.interpreter.as_ref().map(|i| format!(", with {i} to translate")).unwrap_or_default();
        out.push(line(None, format!("{}, {role}, sits down beside you{with}.", g.name), Some("room")));
    }
    if let (Some(q), Some(r)) = (&p.current, p.asker()) {
        out.push(Turn { quote: q.quote.clone(), ..line(Some(r), q.text.clone(), None) });
    }
    out
}

// ------------------------------------------------------------------ stances

/// What the answer commits the manager to, if anything: (key, stance).
fn stance(q: &Question, a: Approach, said: &str) -> Option<(String, i8)> {
    let t = mentions::plain(said).to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    match q.angle {
        Angle::Table | Angle::Result | Angle::Rivalry | Angle::Fixture | Angle::Callback => {
            if has(&["title", "promotion", "win the league", "going up", "top two", "champions", "trophy", "win everything", "top of the"])
                || a == Approach::Confident
            {
                Some(("ambition".into(), 1))
            } else if has(&["survival", "stay up", "realistic", "consolidate", "rebuild", "mid-table", "transition", "not our level"]) {
                Some(("ambition".into(), -1))
            } else {
                None
            }
        }
        Angle::Player | Angle::DressingRoom | Angle::Discipline | Angle::Injuries => {
            if let Some(Who::Player(who)) = q.about {
                let sale = has(&["for sale", "sell", "leave", "offers", "price", "staying", "going nowhere", "not going anywhere"]);
                if sale {
                    let s = if has(&["not for sale", "staying", "going nowhere", "not going anywhere", "won't sell", "will not sell", "isn't for sale"]) {
                        -1
                    } else {
                        1
                    };
                    return Some((format!("sell:{who}"), s));
                }
                if a == Approach::BackPlayers
                    || has(&["proud", "brilliant", "class", "important", "fantastic", "trust him", "love him", "happy with him", "top player"])
                {
                    return Some((format!("player:{who}"), 1));
                } else if a == Approach::BlamePlayers
                    || has(&[
                        "not good enough",
                        "isn't good enough",
                        "disappoint",
                        "poor",
                        "needs to improve",
                        "unacceptable",
                        "let us down",
                        "lazy",
                        "unprofessional",
                        "replace him",
                        "drop him",
                        "not up to",
                    ])
                {
                    return Some((format!("player:{who}"), -1));
                }
            }
            if a == Approach::BlamePlayers
                || has(&["not good enough", "isn't good enough", "aren't good enough", "lazy", "unprofessional", "let us down", "unacceptable"])
            {
                Some(("squad".into(), -1))
            } else if a == Approach::BackPlayers {
                Some(("squad".into(), 1))
            } else {
                None
            }
        }
        Angle::Transfers => {
            if has(&["no more", "happy with the squad", "not looking", "nobody is leaving", "no one is leaving", "done our business", "not in the market"]) {
                Some(("transfers".into(), -1))
            } else if has(&["looking", "more to come", "want to add", "strengthen", "in the market", "targets", "one or two"]) {
                Some(("transfers".into(), 1))
            } else {
                None
            }
        }
        Angle::Future | Angle::Board => {
            if has(&["committed", "staying", "not going anywhere", "here for the long", "love this club", "finish the job"]) || a == Approach::Confident {
                Some(("future".into(), 1))
            } else if has(&["never say never", "we'll see", "can't promise", "who knows", "ambitions elsewhere"]) {
                Some(("future".into(), -1))
            } else {
                None
            }
        }
        _ => {
            if a == Approach::BlamePlayers
                || has(&["half this squad", "squad isn't good enough", "players aren't good enough", "lazy in training", "need to replace him"])
            {
                Some(("squad".into(), -1))
            } else {
                None
            }
        }
    }
}

fn stance_words(key: &str, s: i8) -> &'static str {
    match (key.split(':').next().unwrap_or(""), s > 0) {
        ("ambition", true) => "aiming high",
        ("ambition", false) => "playing expectations down",
        ("player", true) => "backing him",
        ("player", false) => "criticising him",
        ("squad", true) => "backing the squad",
        ("squad", false) => "criticising the squad",
        ("sell", true) => "open to selling",
        ("sell", false) => "saying he is not for sale",
        ("transfers", true) => "wanting more signings",
        ("transfers", false) => "saying the business is done",
        ("future", true) => "committed to the club",
        ("future", false) => "keeping options open",
        _ => "",
    }
}

/// An old line that says the opposite.
fn contradiction(career: &Career, key: &str, s: i8) -> Option<Said> {
    career.talk.press.said.iter().rev().find(|x| x.key == key && x.stance == -s && x.date.days_until(career.date) <= MEMORY_DAYS()).cloned()
}

// ------------------------------------------------------------------ a turn

/// What one answer does, worked out before anything changes (so the prompt
/// for a model and the result agree).
#[derive(Debug, Clone)]
pub struct Answer {
    pub approach: Approach,
    pub said: String,
    pub stance: Option<(String, i8)>,
    pub caught: Option<Said>,
    /// The asker's reaction (template key) and the room's.
    pub reaction: &'static str,
    pub room: Option<String>,
    pub heat: i32,
    pub warmth: i32,
    pub squad: i32,
    pub board: f32,
    /// A player's mood, for a question about him.
    pub player: Option<(Id, i32)>,
    /// The next question (a follow-up, or the next in the queue), or None when done.
    pub next: Option<Question>,
    pub follow_up: bool,
    pub last: bool,
}

fn reaction_key(a: Approach, q: &Question, r: &Reporter) -> &'static str {
    match a {
        Approach::Confident => "confident",
        Approach::BackPlayers => "back",
        Approach::BlamePlayers => "blame",
        Approach::Deflect => {
            if matches!(r.style, Style::Hostile | Style::Probing) {
                "deflect_hard"
            } else {
                "deflect"
            }
        }
        Approach::Humour => "humour",
        Approach::MindGames => "mind_games",
        Approach::Abuse => "abuse",
        _ if q.angle == Angle::Human => "human",
        _ => "calm",
    }
}

fn room_line(a: Approach, heat: i32, will_follow_up: bool, rng: &mut Rng) -> Option<String> {
    let l: &[&str] = match a {
        Approach::BlamePlayers => {
            &["Pens scribble furiously.", "A murmur goes round the room. That's tomorrow's back page.", "Several reporters look up at once."]
        }
        Approach::Confident => &["Cameras flash.", "A couple of reporters exchange glances. Bold.", "That gets the room's attention."],
        Approach::Humour => &["A ripple of laughter round the room.", "Even the press officer smiles.", "The room relaxes a little."],
        Approach::Deflect if heat >= 3 && will_follow_up => {
            &["A groan from the back of the room.", "Hands shoot up for a follow-up.", "Someone mutters \"answer the question\"."]
        }
        Approach::Deflect if heat >= 3 => {
            &["A groan from the back of the room.", "Someone mutters \"answer the question\".", "A few reporters exchange sceptical looks."]
        }
        Approach::MindGames => &["Phones come out. That will be online in minutes.", "The room buzzes.", "A reporter at the back grins."],
        Approach::Abuse => &["A stunned silence. Then every pen moves at once.", "The press officer winces and reaches for the microphone.", "Gasps around the room."],
        Approach::BackPlayers => &["Heads nod around the room.", "A few reporters underline that line."],
        _ => {
            return if rng.chance(0.25) {
                Some(pick(rng, &["Keyboards clatter.", "The room waits for the next question.", "A few hands go up."]).to_string())
            } else {
                None
            }
        }
    };
    if rng.chance(0.75) {
        Some(pick(rng, l).to_string())
    } else {
        None
    }
}

/// A follow-up to a dodge, or a pounce on a bold line.
fn follow_up(p: &Presser, a: Approach, said: &str, q: &Question, rng: &mut Rng) -> Option<Question> {
    if p.follow_ups >= MAX_FOLLOW_UPS() || q.follow_up {
        return None;
    }
    let r = p.reporters.get(q.by)?;
    let words = mentions::plain(said).split_whitespace().count();
    // A dodge, or a one-line brush-off.
    let dodged = a == Approach::Deflect || words <= 3 && q.angle != Angle::Human;
    if dodged && (matches!(r.style, Style::Hostile | Style::Probing | Style::Tabloid) || p.heat >= 3) && rng.chance(0.75) {
        let t = pick(
            rng,
            &[
                "Sorry, but you haven't really answered that. {q}",
                "With respect, that's not an answer. Let me try again: {q}",
                "I'll ask it another way, then. Yes or no?",
                "Come on. The supporters deserve a straight answer to that.",
            ],
        );
        let short = short_quote(&q.text, 110);
        return Some(Question { about: q.about, follow_up: true, ..Question::new(q.by, q.angle, t.replace("{q}", &short)) });
    }
    // A bold line: the tabloids want more.
    let tab = p.reporters.iter().position(|x| x.style == Style::Tabloid).unwrap_or(q.by);
    if a == Approach::BlamePlayers && rng.chance(0.7) {
        let t = match q.about {
            Some(_) => "So is he going to be dropped?",
            None => pick(rng, &["Which players are you talking about?", "Strong words. Are you saying some of them aren't good enough for this club?"]),
        };
        return Some(Question { about: q.about, follow_up: true, ..Question::new(tab, Angle::DressingRoom, t.into()) });
    }
    if a == Approach::Confident && matches!(q.angle, Angle::Table | Angle::Result | Angle::Rivalry) && rng.chance(0.45) {
        let t = pick(rng, &["So you're guaranteeing it?", "Is that a promise to the fans?", "Will you put your job on that?"]);
        return Some(Question { follow_up: true, ..Question::new(tab, q.angle, t.into()) });
    }
    if a == Approach::MindGames && rng.chance(0.5) {
        return Some(Question { follow_up: true, ..Question::new(tab, Angle::Rivalry, "Are you trying to get under their skin?".into()) });
    }
    None
}

/// Works out an answer: effects, reactions and the next question.
pub fn answer(world: &World, career: &Career, conv: &Conversation, text: &str, a: Approach) -> Option<Answer> {
    answer_with(world, career, conv, text, a, None)
}

/// [`answer`], with `follow` deciding whether the asker presses the point
/// (the model's call in AI-led press conferences; `None`: the rules').
fn answer_with(world: &World, career: &Career, conv: &Conversation, text: &str, a: Approach, follow: Option<bool>) -> Option<Answer> {
    let p = &on_the_floor(conv.presser.as_ref()?);
    let q = p.current.clone()?;
    let r = p.reporters.get(q.by)?.clone();
    let (_, clean) = chat::parse_user_tone(text);
    let said = chat::press_line(clean, a);
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("press-{}-{}", conv.id, conv.turns.len())));
    let mut ans = Answer {
        approach: a,
        said: said.clone(),
        stance: stance(&q, a, &said),
        caught: None,
        reaction: reaction_key(a, &q, &r),
        room: None,
        heat: 0,
        warmth: 0,
        squad: 0,
        board: 0.0,
        player: None,
        next: None,
        follow_up: false,
        last: false,
    };
    // What it does, by approach.
    match a {
        Approach::Confident => {
            ans.board = 1.0;
            ans.squad = 1;
            ans.heat = 1;
        }
        Approach::BackPlayers => {
            ans.squad = 3;
            ans.heat = -1;
            ans.warmth = if r.style == Style::Friendly { 1 } else { 0 };
        }
        Approach::BlamePlayers => {
            ans.squad = -4;
            ans.board = 0.5;
            ans.heat = 2;
            ans.warmth = if r.style == Style::Tabloid { 2 } else { 0 };
        }
        Approach::Deflect => {
            ans.heat = 1;
            ans.warmth = -2;
        }
        Approach::Humour => {
            ans.heat = -2;
            ans.warmth = 2;
        }
        Approach::MindGames => {
            ans.board = 0.5;
            ans.squad = 1;
            ans.heat = 2;
            ans.warmth = if r.style == Style::Tabloid { 2 } else { 0 };
        }
        Approach::Abuse => {
            ans.board = -2.0;
            ans.squad = -1;
            ans.heat = 4;
            ans.warmth = -4;
        }
        _ => {
            ans.heat = -1;
            ans.warmth = 1;
        }
    }
    // A question about one player: he reads it.
    if let Some(Who::Player(pid)) = q.about {
        if world.player(pid).is_some_and(|pl| pl.club_id == Some(career.club_id)) {
            let m = match (a, ans.stance.as_ref().map(|(k, s)| (k.starts_with("player"), *s))) {
                (Approach::BlamePlayers, _) | (_, Some((true, -1))) => -6,
                (Approach::BackPlayers, _) | (_, Some((true, 1))) => 3,
                _ => 0,
            };
            if m != 0 {
                ans.player = Some((pid, m));
            }
        }
    }
    // Said the opposite before? Someone will notice.
    if let Some((k, s)) = &ans.stance {
        if let Some(old) = contradiction(career, k, *s) {
            ans.caught = Some(old);
            ans.heat += 2;
            ans.board -= 0.5;
        }
        if let Some((_, s2, _)) = p.stances.iter().find(|(k2, ..)| k2 == k) {
            if *s2 != *s && ans.caught.is_none() {
                ans.caught = Some(Said {
                    date: career.date,
                    journalist: r.id,
                    outlet: r.outlet.clone(),
                    key: k.clone(),
                    stance: *s2,
                    text: "earlier in this press conference".into(),
                });
                ans.heat += 1;
            }
        }
    }
    // What comes next.
    let mut p2 = p.clone();
    if let Some(old) = &ans.caught {
        let by = p2.reporters.iter().position(|x| x.id == old.journalist).unwrap_or(q.by);
        let when = if old.date == career.date { "A minute ago".to_string() } else { format!("On {}", super::day_text(old.date)) };
        let t = if old.text == "earlier in this press conference" {
            format!("Hang on. {when} you were {}. Now you're {}. Which is it?", stance_words(&old.key, old.stance), stance_words(&old.key, -old.stance))
        } else {
            format!(
                "Hold on. {when} you told {} \"{}\". That's not what you're saying now. Which is it?",
                if by < p2.reporters.len() && p2.reporters[by].id == old.journalist { "me".to_string() } else { old.outlet.clone() },
                short_quote(&old.text, 90)
            )
        };
        let quote_meta = format!("{} ({}) — \"{}\"", super::day_text(old.date), old.outlet, old.text);
        ans.next = Some(Question { about: q.about, follow_up: true, quote: Some(quote_meta), ..Question::new(by, Angle::Callback, t) });
        ans.follow_up = true;
    } else if let Some(fq) = match follow {
        None => follow_up(&p2, a, &said, &q, &mut rng),
        Some(true) if p2.follow_ups < MAX_FOLLOW_UPS() && !q.follow_up => {
            let t = format!("Can I just press you on that? {}", short_quote(&q.text, 110));
            Some(Question { about: q.about, follow_up: true, ..Question::new(q.by, q.angle, t) })
        }
        Some(_) => None,
    } {
        ans.next = Some(fq);
        ans.follow_up = true;
    } else if p2.asked >= p2.planned || !next(&mut p2) {
        ans.next = None;
    } else {
        ans.next = p2.current.clone();
    }
    ans.room = room_line(a, p.heat + ans.heat, ans.follow_up, &mut rng);
    ans.last = ans.next.as_ref().is_some_and(|n| !n.follow_up) && p2.asked >= p2.planned;
    Some(ans)
}

fn reaction_line(key: &str, r: &Reporter, rng: &mut Rng) -> String {
    let l: &[&str] = match (key, r.style) {
        ("confident", Style::Tabloid) => &["Now that's a headline.", "Bold. I like it.", "Lovely. The back page writes itself."],
        ("confident", Style::Hostile) => &["We'll see.", "Big words, given recent weeks.", "Brave. We'll hold you to that."],
        ("confident", _) => &["Bold words.", "That's a big statement.", "The fans will like hearing that."],
        ("back", _) => &["Strong support for the squad, then.", "The players will appreciate that.", "Loyal to the end."],
        ("blame", Style::Tabloid) => &["Ooh. That's going to sting in the dressing room.", "Now we're talking."],
        ("blame", _) => &["That's a strong criticism of your own players.", "Harsh words for the dressing room.", "That's quite something to say in public."],
        ("deflect_hard", _) => &["That's not really an answer.", "You're not giving much away.", "I'll take that as a no comment, then."],
        ("deflect", _) => &["Fair enough.", "Understood. Moving on.", "Okay, we'll leave that one."],
        ("humour", _) => &["Ha. Very good.", "Fair play.", "You should do stand-up."],
        ("mind_games", _) => &["They'll have read that before you've left the building.", "Fighting talk.", "Let the games begin."],
        ("abuse", _) => &["Did you just swear at me? That's going in the paper.", "Charming. I think we have our headline.", "I'll take that as a yes, then."],
        ("human", _) => &["Thanks, that's nice to hear.", "Appreciated.", "Good to hear."],
        _ => &["Thanks.", "Right.", "Understood.", "Okay."],
    };
    pick(rng, l).to_string()
}

/// Who sits beside the manager, for a prompt.
fn beside(p: &Presser) -> String {
    p.guest.as_ref().map(|g| format!("{} ({}) sits beside the manager.\n", g.name, g.role.to_lowercase())).unwrap_or_default()
}

/// Whom a question is for, for a prompt.
fn asked_of(p: &Presser, q: &Question) -> String {
    match p.guest.as_ref().filter(|_| q.to_guest) {
        Some(g) => format!("{}, who sits beside the manager, by the name {},", g.name, g.first),
        None => "the manager directly (using \"you\")".into(),
    }
}

/// The prompt for a model to word the asker's reaction and the next question.
pub fn plan(world: &World, career: &Career, conv: &Conversation, text: &str, a: Approach, rich: u8) -> Option<Plan> {
    let ans = answer(world, career, conv, text, a)?;
    let p = &on_the_floor(conv.presser.as_ref()?);
    let q = p.current.as_ref()?;
    let r = p.reporters.get(q.by)?;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("press-r-{}-{}", conv.id, conv.turns.len())));
    let fallback = reaction_line(ans.reaction, r, &mut rng);
    let club = club_name(world, career.club_id);
    let me = super::user_title(world, career);
    let mut system = format!(
        "You voice an independent journalist at a football press conference interviewing {me} of {club}, {} on {}. The room is {}.\n\
         POV & addressee rules: you are an independent reporter speaking DIRECTLY to the manager as \"you\" — NEVER say \"we\", \"us\", or \"our\" to refer to {club} (say \"{club}\", \"your club\", or \"your squad\"), NEVER address another journalist by name, and NEVER talk about \"the manager\" in the third person as if asking a colleague.\n",
        p.occasion.to_lowercase(),
        career.date,
        p.mood().to_lowercase()
    );
    system.push_str(&beside(p));
    let next_idx = ans.next.as_ref().map(|n| n.by.min(p.reporters.len() - 1));
    system.push_str("Active reporter(s):\n");
    system.push_str(&format!("- {} ({}, {}): {}; cares about {}.\n", r.name, r.outlet, r.medium, r.style.brief(), r.angle.label().to_lowercase()));
    if let Some(ni) = next_idx.filter(|&ni| ni != q.by) {
        let nr = &p.reporters[ni];
        system.push_str(&format!("- Next asker — {} ({}, {}): {}; cares about {}.\n", nr.name, nr.outlet, nr.medium, nr.style.brief(), nr.angle.label().to_lowercase()));
    }
    // Public facts the asker knows.
    let n_facts = match rich {
        0 => 3,
        1 => 5,
        _ => 8,
    };
    let people: Vec<Who> = q.about.into_iter().collect();
    let facts = prompt::ranked_facts(
        world,
        career,
        Who::Journalist(r.id),
        &people,
        &[career.club_id],
        &[Topic::Result, Topic::Table, Topic::Transfer, Topic::Morale, Topic::Injury, Topic::Discipline, Topic::Media],
    );
    let lines: Vec<String> =
        facts.iter().filter(|(f, _)| f.scope == Scope::Public).take(n_facts).map(|(f, _)| format!("- {}", short_quote(&f.text, 140))).collect();
    if !lines.is_empty() {
        system.push_str("Public facts:\n");
        system.push_str(&lines.join("\n"));
        system.push('\n');
    }
    if p.occasion == "Post-match" {
        if let Some(ctx) = film_press_context(world, career) {
            system.push_str(&ctx);
        }
    }
    if rich > 0 {
        let old: Vec<String> = career
            .talk
            .press
            .said
            .iter()
            .rev()
            .take(if rich >= 2 { 3 } else { 2 })
            .map(|s| format!("\"{}\" ({})", short_quote(&s.text, 80), super::day_text(s.date)))
            .collect();
        if !old.is_empty() {
            system.push_str(&format!("The manager told the press before: {}\n", old.join("; ")));
        }
    }
    let gist = match ans.reaction {
        "confident" => "a bold claim",
        "back" => "backing the players",
        "blame" => "criticising the players in public",
        "deflect" | "deflect_hard" => "a dodge",
        "humour" => "a joke",
        "mind_games" => "mind games aimed at the opponent",
        "abuse" => "swearing and abuse",
        _ => "a measured answer",
    };
    let mut task = format!("The manager just answered {} with {gist}. ", r.name);
    match &ans.next {
        Some(n) => {
            let nr = &p.reporters[n.by.min(p.reporters.len() - 1)];
            task.push_str(&format!(
                "1) In \"reply\", {} reacts in one short line, in character. 2) In \"question\", {} of {} asks {}, in their own words and style, one or two sentences: \"{}\"{}",
                r.name,
                nr.name,
                nr.outlet,
                asked_of(p, n),
                n.text,
                if n.follow_up { " (a follow-up: press the manager on the point)" } else { "" }
            ));
            if ans.last {
                task.push_str(" It is the last question.");
            }
        }
        None => {
            task.push_str(&format!("In \"reply\", {} reacts in one short line; the press officer then closes the conference. \"question\" is null.", r.name))
        }
    }
    system.push_str(&task);
    system.push_str(
        "\nBritish English, sharp and real, like the football press. Never invent fees, injuries, off-pitch incidents, quotes or people beyond the facts. \
         Answer with JSON only: {\"reply\": \"...\", \"question\": \"...\", \"tone\": \"calm|warm|annoyed|excited|sceptical\"}",
    );
    let mut lines: Vec<(String, String)> = conv
        .turns
        .iter()
        .rev()
        .filter(|t| t.tone.as_deref() != Some("room"))
        .take(if rich >= 2 { 4 } else { 2 })
        .map(|t| {
            let label = if t.user {
                "Manager".to_string()
            } else if t.speaker_who == Some(Who::Journalist(r.id)) {
                r.name.clone()
            } else if let Some(g) = p.guest.as_ref().filter(|g| t.speaker_who == Some(g.who)) {
                format!("{} (beside the manager)", g.name)
            } else {
                "Press".to_string()
            };
            (label, short_quote(&t.text, 200))
        })
        .collect();
    lines.reverse();
    // A labelled record, not the model's own turns (it would copy them).
    system.push_str(&super::fresh::transcript("The conference so far", &lines));
    let history: Vec<(bool, String)> = Vec::new();
    let user = format!("The manager answers: \"{}\"", short_quote(&ans.said, 400));
    let tokens = estimate(&system) + estimate(&user) + 12;
    Some(Plan { approach: a, prompt: Prompt { system: super::grounding::with_rule(system), history, user, tokens, big: true }, fallback, led: false })
}

/// The prompt for an AI-led answer: the model judges how the answer comes
/// across and what it does (inside the caps), whether the asker presses
/// the point, and words the reaction and the next question.
pub fn led_plan(world: &World, career: &Career, conv: &Conversation, text: &str, rich: u8) -> Option<Plan> {
    let p = &on_the_floor(conv.presser.as_ref()?);
    let q = p.current.clone()?;
    let r = p.reporters.get(q.by)?;
    // Fallback (model fails): the rules, reading the words as before.
    let rules = plan(world, career, conv, text, chat::classify(conv.kind, text), rich)?;
    let club = club_name(world, career.club_id);
    let me = super::user_title(world, career);
    // What comes next if the asker does not press.
    let mut p2 = p.clone();
    let queued = if p2.asked >= p2.planned || !next(&mut p2) { None } else { p2.current.clone() };
    let next_idx = queued.as_ref().map(|n| n.by.min(p.reporters.len() - 1));
    let mut system = format!(
        "You run a football press conference interviewing {me} of {club}, {} on {}. The room is {}.\n\
         STRICT POV & ADDRESSEE RULES:\n\
         - You are an independent journalist speaking DIRECTLY to the manager of {club} (\"you\").\n\
         - NEVER use \"we\", \"us\", or \"our\" to refer to {club} — say \"{club}\", \"your club\", or \"your squad\" (\"we\" may only mean your newspaper/readers).\n\
         - NEVER address another journalist by name, and NEVER talk about \"the manager\" in the third person as if asking a colleague.\n\
         Active reporter(s):\n",
        p.occasion.to_lowercase(),
        career.date,
        p.mood().to_lowercase()
    );
    system.push_str(&format!("- {} ({}, {}): {}; cares about {}.\n", r.name, r.outlet, r.medium, r.style.brief(), r.angle.label().to_lowercase()));
    if let Some(ni) = next_idx.filter(|&ni| ni != q.by) {
        let nr = &p.reporters[ni];
        system.push_str(&format!("- Next asker — {} ({}, {}): {}; cares about {}.\n", nr.name, nr.outlet, nr.medium, nr.style.brief(), nr.angle.label().to_lowercase()));
    }
    system.push_str(&beside(p));
    let next_is_friendly = career.next_fixture().is_some_and(|f| f.kind == FixtureKind::Friendly);
    let wants_fixture_ctx = !next_is_friendly
        || matches!(q.angle, Angle::Fixture | Angle::Rivalry | Angle::Result)
        || p.occasion == "Pre-match"
        || p.occasion == "Post-match";
    if wants_fixture_ctx {
        if let Some(m) = super::relative_match_line(world, career) {
            system.push_str(&format!("Fixture context: {m}\n"));
        }
    }
    let n_facts = match rich {
        0 => 3,
        1 => 5,
        _ => 8,
    };
    let people: Vec<Who> = q.about.into_iter().collect();
    let facts = prompt::ranked_facts(
        world,
        career,
        Who::Journalist(r.id),
        &people,
        &[career.club_id],
        &[Topic::Result, Topic::Table, Topic::Transfer, Topic::Morale, Topic::Injury, Topic::Discipline, Topic::Media],
    );
    let lines: Vec<String> =
        facts.iter().filter(|(f, _)| f.scope == Scope::Public).take(n_facts).map(|(f, _)| format!("- {}", short_quote(&f.text, 140))).collect();
    if !lines.is_empty() {
        system.push_str(&format!("Public facts:\n{}\n", lines.join("\n")));
    }
    if p.occasion == "Post-match" {
        if let Some(ctx) = film_press_context(world, career) {
            system.push_str(&ctx);
        }
    }
    let old: Vec<String> = career
        .talk
        .press
        .said
        .iter()
        .rev()
        .take(if rich >= 2 { 4 } else { 2 })
        .map(|s| format!("\"{}\" ({})", short_quote(&s.text, 80), super::day_text(s.date)))
        .collect();
    if !old.is_empty() {
        system.push_str(&format!("The manager told the press before: {}\n", old.join("; ")));
    }
    let about = match q.about {
        Some(Who::Player(pid)) if world.player(pid).is_some_and(|pl| pl.club_id == Some(career.club_id)) => Some(first(world, Who::Player(pid))),
        _ => None,
    };
    match p.guest.as_ref().filter(|_| q.to_guest) {
        Some(g) => system.push_str(&format!("{} ({}) asked {}, and the manager answers instead: \"{}\"\n", r.name, r.outlet, g.name, short_quote(&q.text, 200))),
        None => system.push_str(&format!("{} ({}) asked the manager: \"{}\"\n", r.name, r.outlet, short_quote(&q.text, 200))),
    }
    if q.angle == Angle::Transfers {
        if (career.date.month == 7 || career.date.month == 1) && career.date.day <= 7 {
            system.push_str("Window context: the transfer window has only just opened; do not claim the club is falling behind the rest of the league.\n");
        }
        system.push_str(
            "Transfer-talk note: declining to name targets or saying you only comment once a signing is official is a standard measured (\"calm\") football answer, not a hostile dodge (\"deflect\").\n",
        );
    }
    let can_press = p.follow_ups < MAX_FOLLOW_UPS() && !q.follow_up;
    system.push_str(&format!(
        "Judge the manager's answer as the room would: what he actually said and meant, not single words. A dodge, a joke, a bold claim, backing or blaming players, mind games at the opponent, or a measured answer. Then:\n\
         1) In \"reply\", {} reacts in one short, specific STATEMENT (never a question — no '?' in \"reply\"), in character, as an independent reporter addressing the manager directly about what he actually just said — vary the wording every turn and never repeat a stock phrase or an earlier reporter's reaction. \
         If \"follow_up\" is true, leave \"reply\" as \"\" (empty string) and put the entire reaction and follow-up question to the manager (ending in '?') together in \"question\" so the reporter does not speak twice in a row. \
         Only set \"follow_up\": true if \"question\" ends with an actual direct question ('?'); a sceptical remark without a question must have \"follow_up\": false. \
         You only ever speak as the reporters. The manager has already answered; never answer the question for him, never repeat or expand his answer, never speak as the club (no \"we\", \"us\" or \"our\" meaning {club}), and never address another journalist.\n",
        r.name
    ));
    match (&queued, can_press) {
        (Some(n), true) => {
            let nr = &p.reporters[n.by.min(p.reporters.len() - 1)];
            system.push_str(&format!(
                "2) If {} presses the point (a dodge, a bold line worth more, something to dig into), set \"follow_up\": true, set \"reply\": \"\", and write the full follow-up directly to the manager (using \"you\", ending in '?') in \"question\". Otherwise \"follow_up\": false and in \"question\" {} of {} asks {}, in their own words (without repeating \"Morning.\"): \"{}\"\n",
                r.name, nr.name, nr.outlet, asked_of(p, n), n.text
            ));
        }
        (Some(n), false) => {
            let nr = &p.reporters[n.by.min(p.reporters.len() - 1)];
            system.push_str(&format!("2) In \"question\", {} of {} asks {}, in their own words (without repeating \"Morning.\"): \"{}\". \"follow_up\" is false (and \"reply\" must be a short statement, NOT a question).\n", nr.name, nr.outlet, asked_of(p, n), n.text));
        }
        (None, true) => system.push_str(&format!(
            "2) If {} presses the point, set \"follow_up\": true and write a direct question to the manager (using \"you\", ending in '?') in \"question\"; otherwise \"follow_up\": false, \"question\" is null and the press officer closes the conference.\n",
            r.name
        )),
        (None, false) => system.push_str("2) \"question\" is null and \"follow_up\" false; the press officer closes the conference.\n"),
    }
    let player_line = match &about {
        Some(n) => format!(
            ", \"player_morale\": -{k} to {k} (how {n} reacts to the MANAGER'S words only: + if the manager backed or praised him, 0 if neutral/deflected/off-topic, - ONLY if the manager criticised or blamed him; never negative because of the reporter's sceptical tone)",
            k = PLAYER_ANSWER()
        ),
        None => String::new(),
    };
    system.push_str(&format!(
        "3) Decide what the answer does. Most answers change little; big swings are for big moments. Saying the same thing again works less.\n\
         British English, sharp and real, like the football press. Never invent fees, injuries, off-pitch incidents (such as leaving training early, fines, or rows), quotes or people beyond the facts.\n\
         Answer with JSON only: {{\"reply\": \"...\", \"question\": \"...\" or null, \"tone\": \"calm|warm|annoyed|excited|sceptical\", \"changes\": {{\"read_as\": \"calm|confident|back_players|blame_players|deflect|humour|mind_games\", \
         \"follow_up\": true or false, \"squad_morale\": -{s} to {s} (0 if off-topic, dodge, or unrealistic transfer talk; + only when genuinely backing/motivating the squad; - when criticising/blaming players), \"board_confidence\": -{b:.1} to {b:.1}, \"reporter\": -{rp} to {rp} (how {} now sees the manager), \"heat\": -{h} to {h} (+ the room gets more hostile, - it relaxes){player_line}, \"headline\": \"the angle the papers take, a few words\"}}}}",
        r.name,
        s = SQUAD_ANSWER(),
        b = BOARD_ANSWER(),
        rp = REPORTER_ANSWER(),
        h = HEAT_ANSWER(),
    ));
    // The conference so far, as a labelled transcript rather than chat
    // turns: anonymize other journalists as "Press" so the model never
    // mistakenly addresses a colleague instead of the manager.
    let mut so_far: Vec<(String, String)> = conv
        .turns
        .iter()
        .rev()
        .filter(|t| t.tone.as_deref() != Some("room"))
        .take(if rich >= 2 { 6 } else { 4 })
        .map(|t| {
            let who = if t.user {
                "Manager".to_string()
            } else if t.speaker_who == Some(Who::Journalist(r.id)) {
                r.name.clone()
            } else if let Some(g) = p.guest.as_ref().filter(|g| t.speaker_who == Some(g.who)) {
                format!("{} (beside the manager)", g.name)
            } else {
                "Press".to_string()
            };
            (who, short_quote(&t.text, 200))
        })
        .collect();
    so_far.reverse();
    system.push_str(&super::fresh::transcript("The conference so far", &so_far));
    let history: Vec<(bool, String)> = Vec::new();
    let (_, clean_text) = chat::parse_user_tone(text);
    let user = format!(
        "The manager answers {}: \"{}\"\nNow write only the reporters' side as JSON, speaking directly to the manager (\"you\"). Do not answer for him or address another journalist.",
        r.name,
        short_quote(&mentions::plain(clean_text.trim()), 600)
    );
    let tokens = estimate(&system) + estimate(&user) + 12;
    Some(Plan {
        approach: Approach::Other,
        prompt: Prompt { system: super::grounding::with_rule(system), history, user, tokens, big: true },
        fallback: rules.fallback,
        led: true,
    })
}

/// True when a line meant for a reporter talks as the club ("we respect
/// them", "our lads", "we don't have that kind of budget"): the model slipped
/// into club POV instead of independent journalist POV.
pub fn speaks_for_club(line: &str) -> bool {
    let lower = line.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    let club = words.iter().filter(|w| matches!(**w, "we" | "we're" | "we've" | "we'll" | "we'd" | "us" | "our" | "ours" | "ourselves")).count();
    if club >= 1 && !lower.contains('?') || club >= 2 {
        return true;
    }
    if club >= 1 {
        const CLUB_POV_PHRASES: &[&str] = &[
            "we don't have",
            "we do not have",
            "we haven't got",
            "we can't afford",
            "we cannot afford",
            "we need to sign",
            "we won't sign",
            "we're signing",
            "we're going to sign",
            "our budget",
            "our squad",
            "our players",
            "our dressing room",
            "our training",
            "our club",
            "our transfer",
            "our fans",
            "our season",
            "our form",
            "our team",
        ];
        if CLUB_POV_PHRASES.iter().any(|p| lower.contains(p)) {
            return true;
        }
    }
    false
}

/// True when a reporter's line addresses another journalist in the room instead
/// of the manager (e.g. `"Omar, do you believe the manager is backing his players?"`).
pub fn addresses_other_reporter(line: &str, reporters: &[Reporter], active_idx: usize) -> bool {
    let trimmed = line.trim().trim_start_matches(['"', '\'', '“', '‘']);
    let low = trimmed.to_lowercase();
    for (idx, rep) in reporters.iter().enumerate() {
        if idx == active_idx {
            continue;
        }
        let full = rep.name.trim().to_lowercase();
        let first = rep.name.split_whitespace().next().unwrap_or("").to_lowercase();
        for name in [full.as_str(), first.as_str()] {
            if name.len() < 3 {
                continue;
            }
            // Leading vocative: "Omar, ..." or "Omar: ..."
            if let Some(rest) = low.strip_prefix(name) {
                if rest.starts_with(',') || rest.starts_with(':') || rest.starts_with(" —") || rest.starts_with(" -") {
                    return true;
                }
            }
            // Talking to another reporter about "the manager" in third person.
            if low.contains("the manager")
                && low
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|tok| tok == name)
            {
                return true;
            }
        }
    }
    false
}

/// True when a reporter reaction actually ends in a direct question, which
/// would otherwise hang unanswered if the floor immediately moves on.
pub fn ends_with_question(line: &str) -> bool {
    line.trim().trim_end_matches(['"', '\'', '”', '’', ')']).ends_with('?')
}

/// Strips a trailing question sentence from a reaction statement, returning
/// the preceding statement if one remains.
pub fn strip_trailing_question(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if !ends_with_question(trimmed) {
        return Some(trimmed.to_string());
    }
    let before_q = trimmed.trim_end_matches(['?', '"', '\'', '”', '’', ')']);
    let split_at = before_q.rfind(['.', '!']).map(|idx| idx + 1)?;
    let prefix = trimmed[..split_at].trim();
    if prefix.len() >= 4 { Some(prefix.to_string()) } else { None }
}

/// True when a manager's transfer-question reply states the standard football
/// boundary ("only comment once official" / "won't name targets out of respect").
fn is_professional_transfer_boundary(text: &str) -> bool {
    let low = mentions::plain(text).to_lowercase();
    [
        "official",
        "officially",
        "in our shirt",
        "respect to other",
        "won't name",
        "will not name",
        "not naming",
        "don't discuss rumour",
        "don't discuss rumor",
        "do not discuss rumour",
        "do not discuss rumor",
        "signed and",
        "dotted line",
    ]
    .iter()
    .any(|w| low.contains(w))
}

/// Applies an answer.
pub fn apply(
    world: &World,
    career: &mut Career,
    conv_id: u32,
    text: &str,
    approach: Option<Approach>,
    ai: Option<NpcReply>,
    led: bool,
) -> Result<ConversationView, String> {
    let i = career.talk.conversations.iter().position(|c| c.id == conv_id && c.open).ok_or("That conversation has ended.")?;
    let c = &mut career.talk.conversations[i];
    if approach != Some(Approach::Goodbye) && c.presser.as_ref().is_some_and(|p| !p.hands.is_empty()) {
        c.presser.as_mut().map(next);
        ask(c);
    }
    let conv = career.talk.conversations[i].clone();
    let (_, clean_text) = chat::parse_user_tone(text);
    // AI-led with an answer from the model: its verdict decides (a broken
    // one changes nothing). Otherwise the rules read the words.
    let verdict = match (&ai, led) {
        (Some(x), true) => Some(x.changes.as_ref().and_then(read_verdict)),
        _ => None,
    };
    let explicit_button = clean_text.trim().is_empty() && approach.is_some();
    let mut a = match &verdict {
        Some(v) => {
            if explicit_button {
                approach.unwrap()
            } else {
                approach.filter(|a| *a == Approach::Goodbye).or(v.as_ref().and_then(|v| v.read_as)).unwrap_or(Approach::Calm)
            }
        }
        None => approach.unwrap_or_else(|| if clean_text.trim().is_empty() { Approach::Calm } else { chat::classify(conv.kind, clean_text) }),
    };
    if a == Approach::Goodbye {
        return chat::finish(world, career, conv_id);
    }
    let cur_angle = conv.presser.as_ref().and_then(|pr| pr.current.as_ref()).map(|q| q.angle);
    let calm_transfer_boundary = cur_angle == Some(Angle::Transfers)
        && a == Approach::Deflect
        && !clean_text.trim().is_empty()
        && is_professional_transfer_boundary(clean_text);
    if calm_transfer_boundary {
        a = Approach::Calm;
    }
    let active_reporters = conv.presser.as_ref().map(|pr| pr.reporters.as_slice()).unwrap_or(&[]);
    let active_by = conv.presser.as_ref().and_then(|pr| pr.current.as_ref()).map(|q| q.by).unwrap_or(0);
    let strip_mid_greeting = |s: String| -> String {
        let mut t = s.trim().to_string();
        for prefix in ["Good morning. ", "Good morning, ", "Morning. ", "Morning, ", "Good afternoon. ", "Good evening. "] {
            if let Some(rest) = t.strip_prefix(prefix) {
                let rest = rest.trim();
                if rest.len() > 8 {
                    t = rest.to_string();
                    break;
                }
            }
        }
        t
    };
    let raw_ai_reply = ai
        .as_ref()
        .map(|x| x.reply.trim().chars().take(300).collect::<String>())
        .filter(|s| !s.is_empty() && !speaks_for_club(s) && !addresses_other_reporter(s, active_reporters, active_by));
    let raw_ai_question = ai
        .as_ref()
        .and_then(|x| x.question.clone())
        .map(|s| strip_mid_greeting(s.trim().chars().take(400).collect::<String>()))
        .filter(|s| s.len() > 8 && !speaks_for_club(s) && !addresses_other_reporter(s, active_reporters, active_by));
    let can_press = conv
        .presser
        .as_ref()
        .is_some_and(|pr| pr.follow_ups < MAX_FOLLOW_UPS() && pr.current.as_ref().is_some_and(|q| !q.follow_up));
    let raw_follow = verdict.as_ref().map(|v| v.as_ref().is_some_and(|v| v.follow_up));
    // A follow-up must actually ask a question: if the model wrote a sarcastic
    // remark without '?' while setting `follow_up: true`, demote it to a normal
    // reaction so the floor moves cleanly to the next reporter.
    let follow_candidate = raw_ai_question.as_deref().or(raw_ai_reply.as_deref());
    let demoted_statement_follow = raw_follow == Some(true) && follow_candidate.is_some_and(|s| !ends_with_question(s));
    // If the reporter asked a direct question inside `reply` while setting
    // `follow_up: false`, promote it into a real follow-up so the manager can
    // actually answer it instead of another reporter cutting in.
    let promoted_follow = raw_follow != Some(true) && can_press && raw_ai_reply.as_deref().is_some_and(ends_with_question);
    let follow = if demoted_statement_follow {
        Some(false)
    } else if promoted_follow {
        Some(true)
    } else {
        raw_follow
    };
    let mut ans = answer_with(world, career, &conv, clean_text, a, follow).ok_or("The press conference is over.")?;
    let guest = conv.presser.as_ref().and_then(|p| p.guest.clone());
    let mut angle = None;
    let mut board_cap = None;
    if let Some(v) = &verdict {
        let pr = conv.presser.as_ref().ok_or("not a press conference")?;
        match v {
            Some(v) => {
                let k = |x: f64, cap: i32| (x.clamp(-f64::from(cap), f64::from(cap))).round() as i32;
                ans.squad = k(v.squad, SQUAD_ANSWER());
                let b = f64::from(BOARD_ANSWER());
                let left = f64::from(BOARD_CONFERENCE()) - f64::from(pr.board_moved.abs());
                ans.board = ((v.board.clamp(-b, b).clamp(-left.max(0.0), left.max(0.0)) * 10.0).round() / 10.0) as f32;
                board_cap = Some(ans.board);
                ans.warmth = k(v.reporter, REPORTER_ANSWER());
                // A contradiction still heats the room, on top of the verdict.
                ans.heat = k(v.heat, HEAT_ANSWER()) + if ans.caught.is_some() { 2 } else { 0 };
                ans.player = match ans.player.map(|x| x.0).or(match pr.current.as_ref().and_then(|q| q.about) {
                    Some(Who::Player(pid)) if world.player(pid).is_some_and(|pl| pl.club_id == Some(career.club_id)) => Some(pid),
                    _ => None,
                }) {
                    Some(pid) => Some((pid, k(v.player, PLAYER_ANSWER()))).filter(|x| x.1 != 0),
                    None => None,
                };
                angle = v.headline.clone().filter(|h| super::grounding::verify_headline(world, career, "", h).is_ok());
            }
            None => {
                ans.squad = 0;
                ans.board = if ans.caught.is_some() { -0.5 } else { 0.0 };
                ans.warmth = 0;
                ans.heat = if ans.caught.is_some() { 2 } else { 0 };
                ans.player = None;
            }
        }
    }
    if calm_transfer_boundary {
        ans.heat = ans.heat.min(0);
        ans.warmth = ans.warmth.max(0);
    }
    let p = conv.presser.clone().ok_or("not a press conference")?;
    let q = p.current.clone().ok_or("No question is waiting.")?;
    let r = p.reporters[q.by].clone();
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("press-r-{}-{}", conv.id, conv.turns.len())));
    let mut notes: Vec<String> = Vec::new();

    // Consistency guard on player_morale: backing a player (or standing by a
    // player you already backed on a follow-up) can never make him feel
    // criticised because the reporter was sceptical.
    let backed_now = a == Approach::BackPlayers || ans.stance.as_ref().is_some_and(|(k, s)| k.starts_with("player:") && *s > 0);
    let blamed_now = matches!(a, Approach::BlamePlayers | Approach::Abuse)
        || ans.stance.as_ref().is_some_and(|(k, s)| (k.starts_with("player:") || k == "squad") && *s < 0);
    if let Some((pid, ref mut m)) = ans.player {
        let backed_earlier = p.stances.iter().any(|(k, s, _)| k == &format!("player:{pid}") && *s > 0);
        if backed_now && *m < 0 {
            *m = if p.player_memories.contains(&pid) { 0 } else { 2 };
        } else if !blamed_now && backed_earlier && q.follow_up && *m < 0 {
            *m = 0;
        } else if blamed_now && *m > 0 {
            *m = if p.player_memories.contains(&pid) { 0 } else { -2 };
        }
    }
    if ans.player.is_some_and(|(_, m)| m == 0) {
        ans.player = None;
    }

    // Ensure harsh public player/squad criticism logs symmetrically to ON THE RECORD TODAY
    // (even when the question angle wasn't originally `Player` or `q.about` was None).
    if blamed_now || ans.squad <= -2 || ans.player.is_some_and(|(_, m)| m < 0) {
        let low_said = mentions::plain(&ans.said).to_lowercase();
        let named_own_player = match q.about {
            Some(Who::Player(pid)) if world.player(pid).is_some_and(|pl| pl.club_id == Some(career.club_id)) => Some(pid),
            _ => world.squad(career.club_id).find_map(|pl| {
                let full = pl.person.full_name().to_lowercase();
                let last = pl.person.last_name.to_lowercase();
                if low_said.contains(&full)
                    || (last.chars().count() >= 4
                        && low_said.split(|c: char| !c.is_alphanumeric()).any(|tok| tok == last))
                {
                    Some(pl.id)
                } else {
                    None
                }
            }),
        };
        if let Some(pid) = named_own_player {
            if ans.player.is_none() {
                ans.player = Some((pid, -PLAYER_ANSWER().min(4)));
            }
            if ans.stance.as_ref().is_none_or(|(k, s)| !k.starts_with("player:") || *s >= 0) {
                ans.stance = Some((format!("player:{pid}"), -1));
            }
        } else if ans.stance.is_none() {
            ans.stance = Some(("squad".into(), -1));
        }
    } else if ans.stance.is_none() && (backed_now || ans.player.is_some_and(|(_, m)| m > 0)) {
        if let Some((pid, _)) = ans.player {
            ans.stance = Some((format!("player:{pid}"), 1));
        } else if a == Approach::BackPlayers {
            ans.stance = Some(("squad".into(), 1));
        }
    }

    // Dodging a non-player question (e.g. tactics or transfers) irritates the
    // press room rather than alienating the dressing room.
    if a == Approach::Deflect && ans.squad < 0 && !matches!(q.angle, Angle::DressingRoom | Angle::Player) {
        ans.squad = 0;
    }

    // Off-topic, dodged, or sceptically-received transfer talk (e.g. ignoring a question
    // about an existing player to talk up an unaffordable external signing) must not
    // falsely award "The players will like reading that."
    let reporter_sceptical = ai
        .as_ref()
        .and_then(|x| x.tone.as_deref())
        .is_some_and(|t| matches!(t.trim().to_ascii_lowercase().as_str(), "sceptical" | "annoyed" | "angry"));
    let low_said_check = mentions::plain(&ans.said).to_lowercase();
    let mentions_signing = ["sign ", "signing", "buy ", "bring in", "transfer", "bid for"]
        .iter()
        .any(|w| low_said_check.contains(w));
    let off_topic_transfer_on_player_q = matches!(q.angle, Angle::Player | Angle::DressingRoom) && mentions_signing && !backed_now;
    if ans.squad > 0
        && (a == Approach::Deflect
            || off_topic_transfer_on_player_q
            || (reporter_sceptical && !backed_now && a != Approach::BackPlayers))
    {
        ans.squad = 0;
    }

    // The squad and the board read the papers (capped per conference).
    let cap = SQUAD_CONFERENCE();
    let moved = conv.mood_moved;
    let s = if ans.squad >= 0 { ans.squad.min((cap - moved).max(0)) } else { ans.squad.max((-cap - moved).min(0)) };
    if s != 0 {
        let ids: Vec<Id> = world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
        for id in ids {
            career.talk.shift_mood(id, s);
        }
        career.talk.conversations[i].mood_moved += s;
        notes.push(if s > 0 { "The players will like reading that.".into() } else { "That will not go down well in the dressing room.".into() });
    }
    if ans.board != 0.0 {
        let club = career.club_id;
        crate::career::board::shift_confidence(career, club, ans.board, "An answer at the press conference");
    }
    if let Some(n) = crate::career::pds::press_answer(world, career, a, p.heat) {
        notes.push(n);
    }
    if let Some(n) = guest::step_in(world, career, i, &q) {
        notes.push(n);
    }
    let mut stamped_player_memory: Option<Id> = None;
    if let Some((pid, m)) = ans.player {
        career.talk.shift_mood(pid, m);
        let n = first(world, Who::Player(pid));
        let hears = guest.as_ref().is_some_and(|g| g.who == Who::Player(pid));
        let already_remembered = p.player_memories.contains(&pid);
        if m < 0 {
            notes.push(if hears { format!("{n} sits right beside you and hears every word.") } else { format!("{n} will read that. He won't be happy.") });
            if !already_remembered && (blamed_now || m <= -2) {
                memory::note(world, career, Who::Player(pid), memory::Kind::Criticism, &[Who::User], "criticised me in front of the press", -3, 6);
                stamped_player_memory = Some(pid);
            }
        } else {
            notes.push(if hears { format!("{n} smiles beside you.") } else { format!("{n} will enjoy reading that.") });
            if !already_remembered {
                memory::note(world, career, Who::Player(pid), memory::Kind::Praise, &[Who::User], "backed me in the press", 2, 4);
                stamped_player_memory = Some(pid);
            }
        }
    }
    if ans.warmth != 0 {
        relations::adjust(career, Who::Journalist(r.id), Who::User, ans.warmth, 0, 0);
    }
    if let Some(old) = &ans.caught {
        notes.push(format!(
            "Caught out: you said the opposite {}.",
            if old.text == "earlier in this press conference" { "earlier on".to_string() } else { format!("on {}", super::day_text(old.date)) }
        ));
        for x in &p.reporters {
            relations::adjust(career, Who::Journalist(x.id), Who::User, -1, -1, 0);
        }
        career.talk.conversations[i]
            .log
            .push(LogEntry { kind: LogKind::Warning, text: format!("Contradicted yourself on {}.", stance_words(&old.key, old.stance)) });
    }

    // The words: the reporter's reaction and the next question.
    let same_reporter_follow = ans.next.as_ref().is_some_and(|n| n.follow_up && n.by == q.by);
    let effective_ai_reply = if demoted_statement_follow {
        raw_ai_reply.clone().or_else(|| raw_ai_question.clone())
    } else {
        raw_ai_reply.clone()
    };
    let cleaned_ai_reply = effective_ai_reply.as_deref().and_then(|s| {
        if same_reporter_follow {
            None
        } else if ends_with_question(s) {
            strip_trailing_question(s)
        } else {
            Some(s.to_string())
        }
    });
    let by_ai = cleaned_ai_reply.is_some();
    let reaction = cleaned_ai_reply.unwrap_or_else(|| reaction_line(ans.reaction, &r, &mut rng));
    let ai_question = if demoted_statement_follow {
        None
    } else if promoted_follow {
        raw_ai_reply.clone()
    } else {
        raw_ai_question
            .clone()
            .or_else(|| if same_reporter_follow { raw_ai_reply.clone() } else { None })
    };
    // Words for a question to the guest have to be to the guest.
    let ai_question = ai_question.filter(|s| {
        let to = ans.next.as_ref().filter(|n| n.to_guest).and(guest.as_ref());
        to.is_none_or(|g| s.to_lowercase().contains(&g.first.to_lowercase()))
    });
    let merged_note = (!notes.is_empty()).then(|| notes.join(" "));
    let ai_tone = ai.as_ref().and_then(|x| x.tone.clone()).map(|t| {
        let low = t.trim().to_ascii_lowercase();
        match low.as_str() {
            "normal" | "neutral" | "steady" => "calm".into(),
            _ => low,
        }
    });
    let qa_topic = match q.about {
        Some(Who::Player(pid)) => {
            let pname = world.player(pid).map(|pl| pl.person.full_name()).unwrap_or_else(|| first(world, Who::Player(pid)));
            format!("{pname} ({})", q.angle.label().to_lowercase())
        }
        _ => q.angle.label().to_string(),
    };

    // Book-keeping.
    let mut stance_saved = None;
    {
        let c = &mut career.talk.conversations[i];
        // Attach player/squad reaction notes to the manager's answer bubble so it is
        // unmistakable they are reacting to what the manager said, not the reporter's snark.
        c.turns.push(Turn {
            user: true,
            text: ans.said.clone(),
            tone: None,
            by_ai: false,
            note: merged_note.clone(),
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
        // When the same reporter immediately pushes with a follow-up, merge
        // into one punchy follow-up turn instead of double-posting two bubbles.
        if !same_reporter_follow {
            c.turns.push(Turn {
                user: false,
                text: reaction,
                tone: ai_tone.clone(),
                by_ai,
                note: None,
                speaker: Some(speaker(&r)),
                speaker_who: Some(Who::Journalist(r.id)),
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
        if let Some(room) = &ans.room {
            c.turns.push(Turn { user: false, text: room.clone(), tone: Some("room".into()), by_ai: false, note: None, speaker: None, speaker_who: None, pace: None, mood: None, deltas: Vec::new(), delta_reasons: Vec::new(), quote: None, show: None, suggested_offer: None, suggested_tactic: None });
        }
        // Journalist cross-talk: on heated/bold/blaming answers, another reporter chimes in (C1.21).
        let fiery = matches!(a, Approach::BlamePlayers | Approach::MindGames | Approach::Confident) || ans.caught.is_some();
        if fiery && p.reporters.len() > 1 && rng.chance(if ans.caught.is_some() { 0.7 } else { 0.35 }) {
            let other = p
                .reporters
                .iter()
                .enumerate()
                .filter(|(idx, _)| *idx != q.by)
                .max_by_key(|(_, rep)| match rep.style {
                    Style::Tabloid => 4,
                    Style::Hostile => 3,
                    Style::Probing => 2,
                    _ => 1,
                })
                .map(|(_, rep)| rep);
            if let Some(orep) = other {
                let quip = match a {
                    Approach::BlamePlayers => pick(&mut rng, &["That's going straight on the back page.", "Won't go down quietly in that dressing room.", "Strong words about your own players."]),
                    Approach::MindGames => pick(&mut rng, &["They'll be pinning that on the away dressing-room wall.", "Plenty of spice ahead of kick-off now.", "Fighting talk — let's see if they bite."]),
                    Approach::Confident => pick(&mut rng, &["We'll keep a note of that quote for May.", "Big promise for the supporters there.", "Bold — let's see if the pitch matches it."]),
                    _ => pick(&mut rng, &["That's quite a change of tune from earlier.", "Interesting — our readers will remember what you said before."]),
                };
                c.turns.push(Turn {
                    user: false,
                    text: quip.into(),
                    tone: Some("aside".into()),
                    by_ai: false,
                    note: None,
                    speaker: Some(speaker(orep)),
                    speaker_who: Some(Who::Journalist(orep.id)),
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
        }
        c.quotes.push((a, ans.said.clone()));
        if a != Approach::Other && !c.used.contains(&a) {
            c.used.push(a);
        }
        let pr = c.presser.as_mut().unwrap();
        pr.seating = false;
        pr.qa_log.push((qa_topic, ans.said.clone()));
        if let Some(pid) = stamped_player_memory {
            if !pr.player_memories.contains(&pid) {
                pr.player_memories.push(pid);
            }
        }
        if let Some((pid, m)) = ans.player {
            if let Some((_, total)) = pr.player_moved.iter_mut().find(|(id, _)| *id == pid) {
                *total += m;
            } else {
                pr.player_moved.push((pid, m));
            }
        }
        pr.heat = (pr.heat + ans.heat).clamp(-10, 10);
        if let Some(rep) = pr.reporters.get_mut(q.by) {
            rep.warmth = (rep.warmth + ans.warmth).clamp(-10, 10);
        }
        if let Some(b) = board_cap {
            pr.board_moved += b;
        }
        if let Some(a) = angle.take() {
            pr.angles.push(a);
        }
        if let Some((k, s)) = &ans.stance {
            pr.stances.retain(|(k2, ..)| k2 != k);
            pr.stances.push((k.clone(), *s, ans.said.clone()));
            stance_saved = Some((k.clone(), *s));
        }
        if ans.caught.is_some() {
            pr.caught_out += 1;
        }
        let tone = if same_reporter_follow { ai_tone.clone() } else { None };
        advance(c, ans.next.as_ref(), ans.last, ai_question, tone);
    }
    if let Some((k, s)) = stance_saved {
        let said = &mut career.talk.press.said;
        said.push(Said { date: career.date, journalist: r.id, outlet: r.outlet.clone(), key: k, stance: s, text: short_quote(&ans.said, 160) });
        let n = said.len();
        if n > KEEP_SAID {
            said.drain(0..n - KEEP_SAID);
        }
    }
    wind_up(world, career, i)
}

/// What the room turns to once a question is dealt with if nobody presses the
/// point: the question that comes next, and whether it is the last one.
pub(super) fn upcoming(p: &Presser) -> (Option<Question>, bool) {
    let mut p = p.clone();
    if p.asked >= p.planned || !next(&mut p) {
        return (None, false);
    }
    let last = p.asked >= p.planned;
    (p.current, last)
}

/// A question is dealt with: somebody presses the point, the hands go up
/// again, or it is over. `words` are the model's for the next question, and
/// `tone` how it is said.
pub(super) fn advance(c: &mut Conversation, next_question: Option<&Question>, last: bool, words: Option<String>, tone: Option<String>) {
    let Some(pr) = c.presser.as_mut() else { return };
    match next_question {
        // Follow-ups do not take the place of a planned question.
        Some(n) if n.follow_up => {
            pr.follow_ups += 1;
            let by_ai = words.is_some();
            let text = words.unwrap_or_else(|| n.text.clone());
            pr.current = Some(Question { text: text.clone(), ..n.clone() });
            let Some(r) = pr.reporters.get(n.by).cloned() else { return };
            c.turns.push(Turn { by_ai, tone, quote: n.quote.clone(), ..line(Some(&r), text, None) });
            c.with = Who::Journalist(r.id);
            c.with_name = r.name;
        }
        Some(_) => {
            pr.current = None;
            let hands = waiting(pr);
            // The model has worded the question of whoever is first in line.
            if let (Some(words), Some(first)) = (words, hands.first()) {
                if let Some(q) = pr.queue.iter_mut().find(|q| q.by == *first) {
                    q.worded = Some(words);
                }
            }
            // With one hand up there is nothing to choose.
            let choose = hands.len() > 1;
            pr.hands = hands;
            if last {
                c.turns.push(officer("Last question, please."));
            }
            if !choose {
                c.presser.as_mut().map(next);
                ask(c);
            }
        }
        None => pr.current = None,
    }
}

/// Closes the conference when nobody has anything left to ask.
pub(super) fn wind_up(world: &World, career: &mut Career, i: usize) -> Result<ConversationView, String> {
    let c = &mut career.talk.conversations[i];
    if c.presser.as_ref().is_some_and(|p| p.current.is_none() && p.hands.is_empty()) {
        c.turns.push(officer("Thank you, everyone. That's all for today."));
        let id = c.id;
        return chat::finish(world, career, id);
    }
    let c = career.talk.conversations[i].clone();
    Ok(chat::view(world, career, &c))
}

/// Who asks next, while the hands are up: the reporter the manager calls on,
/// or with `None` the one whom the press officer points at. Once somebody has
/// the floor the question stands, and the manager can only answer it.
pub fn call_on(world: &World, career: &mut Career, conv_id: u32, reporter: Option<usize>) -> Result<ConversationView, String> {
    let i = career.talk.conversations.iter().position(|c| c.id == conv_id && c.open).ok_or("That press conference has ended.")?;
    let c = &mut career.talk.conversations[i];
    let pr = c.presser.as_mut().ok_or("Not a press conference.")?;
    if pr.hands.is_empty() {
        return Err("Somebody has the floor already. Answer first, then call on the next one.".into());
    }
    let mut snubbed: Vec<Reporter> = Vec::new();
    if let Some(by) = reporter {
        if !pr.hands.contains(&by) {
            return Err("They have no question for you.".into());
        }
        // Calling on the same people again and again while others never get a word in is noticed.
        let again = pr.reporters[by].asked > 0;
        for k in pr.hands.clone() {
            let r = &mut pr.reporters[k];
            if k == by || r.asked > 0 {
                continue;
            }
            r.passed = r.passed.saturating_add(1);
            if again && r.passed >= 2 && !r.snubbed {
                r.snubbed = true;
                r.warmth = (r.warmth - 1).max(-10);
                snubbed.push(r.clone());
            }
        }
        if !snubbed.is_empty() {
            pr.heat = (pr.heat + 1).min(10);
            let names: Vec<&str> = snubbed.iter().map(|r| r.name.as_str()).collect();
            let who = match names.split_last() {
                Some((last, rest)) if !rest.is_empty() => format!("{} and {last} are", rest.join(", ")),
                _ => format!("{} is", names[0]),
            };
            let text = format!("You call on {} again. {who} still waiting for a first question, and the room notices.", pr.reporters[by].name);
            c.turns.push(line(None, text, Some("room")));
        }
    }
    let pr = c.presser.as_mut().ok_or("Not a press conference.")?;
    give_floor(pr, reporter);
    ask(c);
    for r in &snubbed {
        relations::adjust(career, Who::Journalist(r.id), Who::User, -SNUB_TRUST(), 0, 0);
    }
    let c = career.talk.conversations[i].clone();
    Ok(chat::view(world, career, &c))
}

// --------------------------------------------------------------- headlines

/// The next morning's headlines from the conference, from the outlets in
/// the room (the tabloid gets the boldest line).
pub fn headlines(world: &World, career: &Career, c: &Conversation) -> Vec<Headline> {
    let Some(p) = &c.presser else { return vec![] };
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("headlines-{}", c.id)));
    let club = world.club(career.club_id).map(|x| x.short_name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| club_name(world, career.club_id));
    let me = super::user_title(world, career);
    let boss = me.split_whitespace().last().unwrap_or("Boss").to_string();
    let rank = |a: Approach| match a {
        Approach::Abuse => 6,
        Approach::BlamePlayers => 5,
        Approach::MindGames => 4,
        Approach::Confident => 3,
        Approach::BackPlayers => 2,
        Approach::Humour => 2,
        Approach::Deflect => 1,
        _ => 0,
    };
    let mut quotes: Vec<(Approach, String)> = c.quotes.clone();
    quotes.sort_by_key(|(a, _)| std::cmp::Reverse(rank(*a)));
    let mut out: Vec<Headline> = Vec::new();
    let mut outlets: Vec<&Reporter> = Vec::new();
    for r in &p.reporters {
        if !outlets.iter().any(|x| x.outlet_id == r.outlet_id) {
            outlets.push(r);
        }
    }
    outlets.sort_by_key(|r| std::cmp::Reverse(r.sensational));
    let left = p.planned.saturating_sub(p.asked);
    let mut neutral_pool = vec!["{boss}: \"We keep working\"", "Calm {boss} focused on the next game", "{boss} keeps {club} grounded"];
    for (k, r) in outlets.iter().take(3).enumerate() {
        let (a, q) = quotes.get(k.min(quotes.len().saturating_sub(1))).cloned().unwrap_or((Approach::Calm, String::new()));
        let qs = short_quote(&q, 70);
        let ai_angle = if k == 0 { p.angles.last() } else { p.angles.iter().rev().nth(k) };
        let walkout = c.walked_out.then(|| match (k, r.style) {
            (0, _) => (format!("WALKOUT! {boss} storms out with {left} question{} to go", if left == 1 { "" } else { "s" }), "sensational"),
            (_, Style::Tabloid) => (format!("Touchy {boss} can't take the heat"), "sensational"),
            (_, Style::Hostile) => (format!("{boss} walkout shows the pressure is telling at {club}"), "critical"),
            _ => (format!("{boss} cuts short his press conference"), "critical"),
        });
        let (text, tone) = if let Some(w) = walkout {
            w
        } else if let (Some(a), true) = (ai_angle, p.caught_out == 0 || k > 0) {
            (a.clone(), if k == 0 { "sensational" } else { "neutral" })
        } else if p.caught_out > 0 && k == 0 {
            (format!("U-TURN! {boss} contradicts himself in fiery press conference"), "sensational")
        } else {
            match (a, r.style) {
                (Approach::BlamePlayers, Style::Tabloid) => (format!("{boss} SLAMS flops: \"{qs}\""), "sensational"),
                (Approach::BlamePlayers, _) => (format!("{boss} turns on his {club} players"), "critical"),
                (Approach::Confident, Style::Tabloid) => (format!("{boss}'s bold vow: \"{qs}\""), "sensational"),
                (Approach::Confident, Style::Hostile) => (format!("Brave words from {boss}, but can {club} deliver?"), "critical"),
                (Approach::Confident, _) => (format!("{boss} sets out {club}'s ambition"), "glowing"),
                (Approach::BackPlayers, _) => (format!("{boss} stands by his {club} squad"), "glowing"),
                (Approach::MindGames, _) => (format!("Game on! {boss} fires the first shot"), "sensational"),
                (Approach::Humour, _) => (format!("Relaxed {boss} all smiles as {club} build up"), "glowing"),
                (Approach::Deflect, _) => (format!("Tight-lipped {boss} gives little away"), "neutral"),
                (Approach::Abuse, Style::Tabloid) => (format!("FOUL-MOUTHED {boss} LOSES IT"), "sensational"),
                (Approach::Abuse, _) => (format!("{boss}'s foul-mouthed outburst at the press"), "critical"),
                _ => {
                    // Each outlet writes its own line: no two the same.
                    let i = rng.range_u32(0, neutral_pool.len().max(1) as u32) as usize % neutral_pool.len().max(1);
                    let line = if neutral_pool.is_empty() { "{boss} looks ahead" } else { neutral_pool.remove(i) };
                    (line.replace("{boss}", &boss).replace("{club}", &club), "neutral")
                }
            }
        };
        out.push(Headline { outlet: r.outlet.clone(), medium: r.medium.clone(), text, tone: tone.into(), quote: q, by_ai: false, by: None });
    }
    // One paper writes about the guest: the first, when that is the better story.
    let boldest = quotes.first().map(|(a, _)| rank(*a)).unwrap_or(0);
    let leads = !c.walked_out && p.caught_out == 0;
    for (k, r) in outlets.iter().take(out.len()).enumerate() {
        let Some((h, story)) = guest::headline(world, career, p, r) else { break };
        if (k == 0 && leads && story > boldest) || (k == 1 && story >= 2) {
            out[k] = h;
            break;
        }
    }
    out
}

/// A rewritten headline from the AI, optionally paired with the index of the
/// manager quote it was built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewrittenHeadline {
    pub text: String,
    pub quote_idx: Option<usize>,
}

/// The prompt for a model to write the headlines.
pub fn headline_prompt(world: &World, career: &Career, c: &Conversation) -> Option<Prompt> {
    let p = c.presser.as_ref()?;
    let club = club_name(world, career.club_id);
    let me = super::user_title(world, career);
    let mut system = format!(
        "Write tomorrow's football newspaper headlines after a {} press conference by {me}, manager of {club}.\nOutlets, one headline each:\n",
        p.occasion.to_lowercase()
    );
    for h in p.headlines.iter().filter(|h| h.by.is_none()) {
        let r = p.reporters.iter().find(|r| r.outlet == h.outlet);
        system.push_str(&format!("- {} ({}; {})\n", h.outlet, h.medium, r.map(|r| r.style.brief()).unwrap_or("fair")));
    }
    let exchanges: Vec<String> = if !p.qa_log.is_empty() {
        p.qa_log
            .iter()
            .enumerate()
            .take(8)
            .map(|(idx, (topic, q))| format!("[{idx}] ({topic}): \"{}\"", short_quote(q, 130)))
            .collect()
    } else {
        c.quotes
            .iter()
            .enumerate()
            .take(8)
            .map(|(idx, (_, q))| format!("[{idx}]: \"{}\"", short_quote(q, 130)))
            .collect()
    };
    if !exchanges.is_empty() {
        system.push_str(&format!("Numbered manager quotes (by topic):\n{}\n", exchanges.join("\n")));
    }
    if p.caught_out > 0 {
        system.push_str("He contradicted something he said before.\n");
    }
    if c.walked_out {
        system.push_str(&format!("He stormed out with {} questions still to come: every headline is about the walkout.\n", p.planned.saturating_sub(p.asked)));
    }
    if c.quotes.iter().any(|(a, _)| *a == Approach::Abuse) {
        system.push_str("He swore at the reporters.\n");
    }
    if !p.angles.is_empty() {
        system.push_str(&format!("Angles the reporters took: {}\n", p.angles.iter().rev().take(4).cloned().collect::<Vec<_>>().join("; ")));
    }
    system.push_str(
        "Rules: Each headline at most 12 words, punchy, in that outlet's voice; tabloids may use capitals and puns. \
         Each headline must focus on ONE numbered quote/topic only — never combine two different questions into one headline. \
         Pick a different quote_idx for each outlet where possible. \
         Never invent facts or fabricate words inside quotes ('...' or \"...\"): only put exact words the manager said inside quotation marks, or omit quotation marks. \
         Answer with JSON only: {\"headlines\": [{\"text\": \"...\", \"quote_idx\": 0}, ...]} in the outlets' order.",
    );
    let tokens = estimate(&system) + 24;
    Some(Prompt { system: super::grounding::with_rule(system), history: vec![], user: "Write the headlines.".into(), tokens, big: false })
}

/// Reads the model's structured headlines (also accepting legacy string-array JSON).
pub fn parse_headlines_structured(raw: &str) -> Vec<RewrittenHeadline> {
    use serde_json::Value;
    let stripped = super::model_text::strip_thinking(raw);
    let s = stripped.trim();
    let Some(v) = super::model_text::find_json::<Value>(s, |v| v.get("headlines").is_some_and(Value::is_array)) else {
        return vec![];
    };
    let Some(arr) = v.get("headlines").and_then(Value::as_array) else {
        return vec![];
    };
    let mut out = Vec::new();
    for entry in arr {
        match entry {
            Value::String(text) => {
                let clean: String = text.trim().trim_matches('"').chars().take(140).collect();
                if !clean.is_empty() {
                    out.push(RewrittenHeadline { text: clean, quote_idx: None });
                }
            }
            Value::Object(obj) => {
                let text = obj
                    .get("text")
                    .or_else(|| obj.get("headline"))
                    .and_then(Value::as_str)
                    .map(|t| t.trim().trim_matches('"').chars().take(140).collect::<String>())
                    .unwrap_or_default();
                let quote_idx = obj.get("quote_idx").and_then(Value::as_u64).map(|n| n as usize);
                if !text.is_empty() {
                    out.push(RewrittenHeadline { text, quote_idx });
                }
            }
            _ => {}
        }
    }
    out
}

/// Reads the model's headlines as plain strings.
pub fn parse_headlines(raw: &str) -> Vec<String> {
    parse_headlines_structured(raw).into_iter().map(|h| h.text).collect()
}

/// Extracts multi-word quoted snippets (`'...'` or `"..."`) from a headline,
/// ignoring apostrophes inside contractions and possessives (`Adam's`, `can't`).
fn extract_quoted_spans(headline: &str) -> Vec<String> {
    let chars: Vec<char> = headline.chars().collect();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let is_open_single = matches!(ch, '\'' | '‘') && (i == 0 || !chars[i - 1].is_alphanumeric());
        let is_open_double = matches!(ch, '"' | '“');
        if is_open_single || is_open_double {
            let mut j = i + 1;
            while j < chars.len() {
                let close = if is_open_double {
                    matches!(chars[j], '"' | '”')
                } else {
                    matches!(chars[j], '\'' | '’') && (j + 1 == chars.len() || !chars[j + 1].is_alphanumeric())
                };
                if close {
                    let snippet: String = chars[i + 1..j].iter().collect();
                    if snippet.split_whitespace().count() >= 2 {
                        spans.push(snippet);
                    }
                    i = j;
                    break;
                }
                j += 1;
            }
        }
        i += 1;
    }
    spans
}

/// True when any quoted speech inside a headline (`'...'` / `"..."`) is grounded
/// in the manager's actual words rather than fabricated.
pub fn headline_quotes_grounded(headline: &str, manager_quotes: &[String]) -> bool {
    let spans = extract_quoted_spans(headline);
    if spans.is_empty() || manager_quotes.is_empty() {
        return true;
    }
    let quote_word_sets: Vec<Vec<String>> = manager_quotes
        .iter()
        .map(|q| {
            mentions::plain(q)
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(String::from)
                .collect()
        })
        .collect();
    for span in spans {
        let words: Vec<String> = span
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 3 && !matches!(*w, "the" | "and" | "for" | "are" | "our" | "not" | "but" | "you" | "all" | "its"))
            .map(String::from)
            .collect();
        if words.is_empty() {
            continue;
        }
        let grounded = quote_word_sets.iter().any(|qwords| {
            let hits = words.iter().filter(|w| qwords.iter().any(|qw| qw == *w || (w.len() >= 5 && qw.starts_with(w.as_str())))).count();
            hits * 10 >= words.len() * 6
        });
        if !grounded {
            return false;
        }
    }
    true
}

/// Leaving before the last question counts as storming out: every reporter
/// trusts the manager a little less, the board notices, it makes the papers
/// (and Kickfeed), and the squad read about it. Inside the conference caps.
fn storm_out(world: &World, career: &mut Career, i: usize, p: &Presser) {
    let trust = -STORM_TRUST().min(super::verdict::RELATIONSHIP_TURN());
    for r in &p.reporters {
        super::relations::adjust(career, Who::Journalist(r.id), Who::User, trust, 0, 0);
    }
    let board = STORM_BOARD().min((BOARD_CONFERENCE() - p.board_moved.abs()).max(0.0));
    let club = career.club_id;
    if board > 0.0 {
        crate::career::board::shift_confidence(career, club, -board, "Walked out of the press conference");
    }
    let moved = career.talk.conversations[i].mood_moved.abs();
    let squad = STORM_SQUAD().min((SQUAD_CONFERENCE() - moved).max(0));
    if squad > 0 {
        let ids: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
        for id in ids {
            career.talk.shift_mood(id, -squad);
        }
    }
    let user = chat::capitalise(&super::user_title(world, career));
    let left = p.planned.saturating_sub(p.asked);
    let text = format!("{user} stormed out of the press conference with {left} question{} still to come.", if left == 1 { "" } else { "s" });
    news::press(world, career, "The Back Page", &text, vec![club], vec![]);
    let c = &mut career.talk.conversations[i];
    c.walked_out = true;
    c.log.push(LogEntry { kind: LogKind::Warning, text: "You left before the last question. It looks like you stormed out.".into() });
}

/// Picks the manager quote that best matches a newspaper headline by word overlap.
fn best_quote_for_headline(headline: &str, quotes: &[(Approach, String)], used: &[bool]) -> Option<(usize, String)> {
    let h_words: Vec<String> = headline
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 4 && !matches!(*w, "that" | "this" | "with" | "from" | "have" | "will" | "been" | "were" | "what" | "when" | "boss" | "manager" | "club"))
        .map(String::from)
        .collect();
    let mut best: Option<(usize, usize)> = None;
    for (idx, (_, q)) in quotes.iter().enumerate() {
        if q.trim().is_empty() {
            continue;
        }
        let ql = q.to_lowercase();
        let overlap = h_words.iter().filter(|w| ql.contains(w.as_str())).count();
        let score = overlap * 10 + usize::from(!used.get(idx).copied().unwrap_or(false));
        if overlap > 0 && best.is_none_or(|(_, bs)| score > bs) {
            best = Some((idx, score));
        }
    }
    best.map(|(idx, _)| (idx, quotes[idx].1.clone()))
}

fn apply_news_headline_swaps(career: &mut Career, swaps: &[(String, String, String)]) {
    for item in career.news.items.iter_mut().rev().take(20) {
        if let Some((_, old, new)) = swaps.iter().find(|(outlet, old, _)| item.source == *outlet && item.headline.ends_with(old.as_str())) {
            let prefix = item.headline.strip_suffix(old.as_str()).unwrap_or("");
            item.headline = if !prefix.is_empty() && !new.to_lowercase().contains(prefix.trim_end_matches(": ").to_lowercase().as_str()) {
                format!("{prefix}{new}")
            } else {
                new.clone()
            };
            item.body = new.clone();
        }
    }
}

/// Puts the model's headlines in place of the template ones (and in the news),
/// validating names and quoted speech, and pairing each card with its matched quote.
pub fn reword_headlines_structured(world: &World, career: &mut Career, conv_id: u32, items: Vec<RewrittenHeadline>) {
    let Some(c) = career.talk.conversations.iter().find(|c| c.id == conv_id).cloned() else { return };
    let quotes = c.quotes.clone();
    let quote_texts: Vec<String> = quotes.iter().map(|(_, q)| q.clone()).collect();
    let context = format!("{} {}", club_name(world, career.club_id), quote_texts.join(" "));
    let valid_flags: Vec<bool> = items
        .iter()
        .map(|item| super::grounding::verify_headline(world, career, &context, &item.text).is_ok() && headline_quotes_grounded(&item.text, &quote_texts))
        .collect();
    let Some(c_mut) = career.talk.conversations.iter_mut().find(|c| c.id == conv_id) else { return };
    let Some(p) = c_mut.presser.as_mut() else { return };
    let mut swaps: Vec<(String, String, String)> = Vec::new();
    let mut used = vec![false; quotes.len()];
    for ((h, item), ok) in p.headlines.iter_mut().filter(|h| h.by.is_none()).zip(items).zip(valid_flags) {
        if !ok {
            continue;
        }
        swaps.push((h.outlet.clone(), h.text.clone(), item.text.clone()));
        if let Some(idx) = item.quote_idx.filter(|&i| i < quotes.len() && !quotes[i].1.trim().is_empty()) {
            used[idx] = true;
            h.quote = quotes[idx].1.clone();
        } else if let Some((idx, matched_q)) = best_quote_for_headline(&item.text, &quotes, &used) {
            used[idx] = true;
            h.quote = matched_q;
        }
        h.text = item.text;
        h.by_ai = true;
    }
    apply_news_headline_swaps(career, &swaps);
}

/// Puts the model's headlines in place of the template ones (and in the news),
/// re-matching each card's pull-quote so it fits the rewritten headline.
pub fn reword_headlines(career: &mut Career, conv_id: u32, lines: Vec<String>) {
    let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == conv_id) else { return };
    let quotes = c.quotes.clone();
    let quote_texts: Vec<String> = quotes.iter().map(|(_, q)| q.clone()).collect();
    let Some(p) = c.presser.as_mut() else { return };
    let mut swaps: Vec<(String, String, String)> = Vec::new();
    let mut used = vec![false; quotes.len()];
    for (h, l) in p.headlines.iter_mut().filter(|h| h.by.is_none()).zip(lines) {
        if !headline_quotes_grounded(&l, &quote_texts) {
            continue;
        }
        swaps.push((h.outlet.clone(), h.text.clone(), l.clone()));
        if let Some((idx, matched_q)) = best_quote_for_headline(&l, &quotes, &used) {
            used[idx] = true;
            h.quote = matched_q;
        }
        h.text = l;
        h.by_ai = true;
    }
    apply_news_headline_swaps(career, &swaps);
}

/// When the conference ends: headlines, the papers, and what each reporter
/// remembers.
pub fn closing(world: &World, career: &mut Career, conv_id: u32) {
    let Some(i) = career.talk.conversations.iter().position(|c| c.id == conv_id) else { return };
    let mut c = career.talk.conversations[i].clone();
    // Leaving before the last question is a walkout: the papers lead on it.
    if c.presser.as_ref().is_some_and(|p| p.asked < p.planned) {
        c.walked_out = true;
    }
    let Some(p) = &c.presser else { return };
    let hs = headlines(world, career, &c);
    for h in &hs {
        let about = match p.guest.as_ref().map(|g| g.who) {
            Some(Who::Player(id)) if h.by.is_some() => vec![id],
            _ => vec![],
        };
        news::press(world, career, &h.outlet, &h.text, vec![career.club_id], about);
    }
    if let Some(pr) = career.talk.conversations[i].presser.as_mut() {
        pr.headlines = hs;
    }
    // Each reporter remembers how it went.
    for r in &p.reporters {
        if r.asked == 0 {
            continue;
        }
        let (e, how) = match r.warmth {
            w if w >= 3 => (2, "a good-humoured press conference"),
            w if w <= -3 => (-2, "a prickly press conference, he dodged us"),
            _ => (0, "a press conference"),
        };
        let how = if p.caught_out > 0 { "a press conference where he contradicted himself" } else { how };
        memory::note(world, career, Who::Journalist(r.id), memory::Kind::Talk, &[Who::User], how, e, 4);
    }
    // Walking out before the questions were done: the reporters still
    // waiting take it badly, and it makes a small story of its own.
    if p.asked < p.planned {
        for r in p.reporters.iter().filter(|r| r.asked == 0) {
            memory::note(
                world,
                career,
                Who::Journalist(r.id),
                memory::Kind::Talk,
                &[Who::User],
                "walked out of the press conference before my question",
                -2,
                4,
            );
        }
        let user = super::user_title(world, career);
        career.talk.add(
            career.date,
            Draft::new(Topic::Media, Scope::Public, 2, format!("{} cut the press conference short and walked out.", chat::capitalise(&user)))
                .about(Who::User)
                .club(career.club_id),
        );
        storm_out(world, career, i, p);
    }
    // A contradiction makes its own story.
    if p.caught_out > 0 {
        let user = super::user_title(world, career);
        career.talk.add(
            career.date,
            Draft::new(Topic::Media, Scope::Public, 3, format!("{} was caught contradicting himself at a press conference.", chat::capitalise(&user)))
                .about(Who::User)
                .club(career.club_id),
        );
    }
}
