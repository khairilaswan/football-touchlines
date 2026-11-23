//! Pages: a small description of a screen (tabs of notes, facts, tables,
//! meters and actions) that the core builds and the UI draws as it comes.
//! The newer club sections (medical centre, pre-season, job centre and the
//! rest in `career::extra`) are all built from these, so one React panel
//! serves every one of them.

use serde::Serialize;
use serde_json::{json, Value};

use crate::model::{Id, World};
use crate::pack::Pack;

use super::{extra, Career};

#[derive(Debug, Clone, Default, Serialize)]
pub struct Page {
    pub key: String,
    pub title: String,
    pub intro: String,
    pub tabs: Vec<Tab>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Tab {
    pub key: String,
    pub label: String,
    pub badge: u32,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    /// A paragraph. Tone: "", "good", "ok", "bad".
    Note {
        text: String,
        tone: String,
    },
    Facts {
        title: String,
        rows: Vec<Fact>,
    },
    Table {
        title: String,
        columns: Vec<String>,
        rows: Vec<Row>,
        empty: String,
    },
    /// A bar from 0 to 100.
    Meter {
        label: String,
        value: f32,
        text: String,
        tone: String,
    },
    Actions {
        title: String,
        actions: Vec<Action>,
    },
    /// A question with its answers (press conferences, interviews).
    Question {
        title: String,
        text: String,
        options: Vec<Action>,
    },
    /// Horizontal bars of amounts, scaled to the largest (money by source).
    Bars {
        title: String,
        rows: Vec<Bar>,
    },
    /// A row of headline cards (awards, key numbers): a title, a big line, a
    /// small line, and optionally the player or club it is about.
    Cards {
        title: String,
        cards: Vec<Card>,
    },
    /// Players on a pitch, by formation lines (the team of the season).
    Lineup {
        title: String,
        /// Lines from the goalkeeper forwards; each holds its players left to right.
        lines: Vec<Vec<Card>>,
    },
    /// A chart from the Analytics chart kit (see `statlab::hub::visuals`).
    Chart {
        panel: Box<crate::career::statlab::hub::Panel>,
    },
    /// Two columns of the same rows, for comparing two things.
    Compare {
        title: String,
        left: String,
        right: String,
        rows: Vec<CompareRow>,
    },
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Fact {
    pub label: String,
    pub value: String,
    pub tone: String,
    pub tip: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Bar {
    pub label: String,
    pub value: f64,
    pub text: String,
    /// "", "good", "ok" or "bad".
    pub tone: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Card {
    /// Small caps over the card ("Player of the season").
    pub title: String,
    /// The big line (a name, a number).
    pub value: String,
    /// The line under it.
    pub detail: String,
    pub tone: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub club: Option<Id>,
    /// A national team: its flag and its association's crest, in these
    /// colours (shirt, trim).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colours: Option<[String; 2]>,
}

pub fn bars(title: &str, rows: Vec<Bar>) -> Block {
    Block::Bars { title: title.into(), rows }
}

pub fn bar(label: &str, value: f64, text: impl Into<String>) -> Bar {
    Bar { label: label.into(), value, text: text.into(), tone: String::new() }
}

impl Bar {
    pub fn tone(mut self, tone: &str) -> Self {
        self.tone = tone.into();
        self
    }
}

pub fn cards(title: &str, cards: Vec<Card>) -> Block {
    Block::Cards { title: title.into(), cards }
}

pub fn card(title: impl Into<String>, value: impl Into<String>, detail: impl Into<String>) -> Card {
    Card { title: title.into(), value: value.into(), detail: detail.into(), ..Default::default() }
}

impl Card {
    pub fn player(mut self, id: Id) -> Self {
        self.player = Some(id);
        self
    }
    pub fn club(mut self, id: Id) -> Self {
        self.club = Some(id);
        self
    }
    pub fn tone(mut self, tone: &str) -> Self {
        self.tone = tone.into();
        self
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CompareRow {
    pub label: String,
    pub left: String,
    pub right: String,
    /// -1 left is better, 1 right is better, 0 level or not comparable.
    pub better: i8,
    /// A heading row between groups.
    pub heading: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Row {
    pub cells: Vec<Cell>,
    pub actions: Vec<Action>,
    pub tone: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Cell {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub club: Option<Id>,
    /// Anyone else (staff, board, owner, agent): a hover card and their profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub who: Option<crate::talk::Who>,
    /// A national team (its code): the flag, and a click opens its page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nation: Option<String>,
    /// An international match: a click opens its details or preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intl_match: Option<u32>,
    /// A club fixture (Rule #13): a click opens its match details or preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixture: Option<u32>,
    /// A club competition (Rule #14): a click opens competition details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub competition: Option<Id>,
    /// An international competition edition key (Rule #14): a click opens its details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intl_comp: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tone: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tip: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Action {
    pub label: String,
    pub command: String,
    pub args: Value,
    pub inputs: Vec<Input>,
    /// Ask before running, with this text.
    pub confirm: String,
    /// Why the button is off (empty = it is on).
    pub disabled: String,
    pub tip: String,
    /// "", "primary" or "danger".
    pub style: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Input {
    pub key: String,
    pub label: String,
    /// "number", "money", "text", "select" or "date".
    pub kind: String,
    pub value: Value,
    pub options: Vec<(String, String)>,
    pub min: Option<i64>,
    pub max: Option<i64>,
}

// ------------------------------------------------------------ builders

pub fn note(text: impl Into<String>) -> Block {
    Block::Note { text: text.into(), tone: String::new() }
}

pub fn toned(text: impl Into<String>, tone: &str) -> Block {
    Block::Note { text: text.into(), tone: tone.into() }
}

pub fn fact(label: &str, value: impl Into<String>) -> Fact {
    Fact { label: label.into(), value: value.into(), ..Default::default() }
}

impl Fact {
    pub fn tone(mut self, tone: &str) -> Self {
        self.tone = tone.into();
        self
    }
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }
}

pub fn facts(title: &str, rows: Vec<Fact>) -> Block {
    Block::Facts { title: title.into(), rows }
}

pub fn chart(panel: crate::career::statlab::hub::Panel) -> Block {
    Block::Chart { panel: Box::new(panel) }
}

pub fn table(title: &str, columns: &[&str], rows: Vec<Row>, empty: &str) -> Block {
    Block::Table { title: title.into(), columns: columns.iter().map(|s| s.to_string()).collect(), rows, empty: empty.into() }
}

pub fn meter(label: &str, value: f32, text: impl Into<String>) -> Block {
    let tone = if value >= 66.0 {
        "good"
    } else if value >= 40.0 {
        "ok"
    } else {
        "bad"
    };
    Block::Meter { label: label.into(), value: value.clamp(0.0, 100.0), text: text.into(), tone: tone.into() }
}

pub fn actions(title: &str, actions: Vec<Action>) -> Block {
    Block::Actions { title: title.into(), actions }
}

pub fn cell(text: impl Into<String>) -> Cell {
    Cell { text: text.into(), ..Default::default() }
}

impl Cell {
    pub fn tone(mut self, tone: &str) -> Self {
        self.tone = tone.into();
        self
    }
    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }
}

/// A player's name that opens his profile.
pub fn pcell(world: &World, id: Id) -> Cell {
    Cell { text: world.player(id).map(|p| p.person.full_name()).unwrap_or_else(|| "Unknown".into()), player: Some(id), ..Default::default() }
}

/// Anyone's name, linked: players open their profile, others a person card.
pub fn wcell(world: &World, career: &crate::career::Career, who: crate::talk::Who) -> Cell {
    match who {
        crate::talk::Who::Player(id) => pcell(world, id),
        crate::talk::Who::User => cell("You"),
        _ => Cell { text: crate::talk::name(world, career, who), who: Some(who), ..Default::default() },
    }
}

/// A club's name that opens its page.
pub fn ccell(world: &World, id: Id) -> Cell {
    Cell { text: world.club(id).map(|c| c.name.clone()).unwrap_or_else(|| "Unknown".into()), club: Some(id), ..Default::default() }
}

/// A club fixture score or "To play" cell that opens match details/preview (Rule #13).
pub fn mcell(text: impl Into<String>, fixture_id: u32) -> Cell {
    Cell { text: text.into(), fixture: Some(fixture_id), ..Default::default() }
}

/// A competition name that opens its details dialog (Rule #14).
pub fn compcell(world: &World, id: Id) -> Cell {
    Cell { text: world.competition(id).map(|c| c.name.clone()).unwrap_or_else(|| "Unknown".into()), competition: Some(id), ..Default::default() }
}

/// An international competition edition name that opens its details dialog (Rule #14).
pub fn icompcell(text: impl Into<String>, key: impl Into<String>) -> Cell {
    let key = key.into();
    Cell { text: text.into(), intl_comp: (!key.is_empty() && key != "friendly").then_some(key), ..Default::default() }
}

/// A nation's name with its flag; both clickable.
pub fn ncell(world: &World, code: &str) -> Cell {
    Cell { text: world.nation_name(code), nation: Some(code.to_string()), ..Default::default() }
}

pub fn row(cells: Vec<Cell>) -> Row {
    Row { cells, ..Default::default() }
}

impl Row {
    pub fn act(mut self, a: Action) -> Self {
        self.actions.push(a);
        self
    }
    pub fn tone(mut self, tone: &str) -> Self {
        self.tone = tone.into();
        self
    }
}

pub fn act(label: &str, command: &str) -> Action {
    Action { label: label.into(), command: command.into(), args: json!({}), ..Default::default() }
}

impl Action {
    pub fn arg(mut self, key: &str, value: impl Into<Value>) -> Self {
        if let Value::Object(m) = &mut self.args {
            m.insert(key.into(), value.into());
        }
        self
    }
    pub fn confirm(mut self, text: impl Into<String>) -> Self {
        self.confirm = text.into();
        self
    }
    pub fn tip(mut self, text: impl Into<String>) -> Self {
        self.tip = text.into();
        self
    }
    pub fn primary(mut self) -> Self {
        self.style = "primary".into();
        self
    }
    pub fn danger(mut self) -> Self {
        self.style = "danger".into();
        self
    }
    /// Turns the button off with a reason when `why` is Some.
    pub fn off(mut self, why: Option<String>) -> Self {
        if let Some(w) = why {
            self.disabled = w;
        }
        self
    }
    pub fn input(mut self, i: Input) -> Self {
        self.inputs.push(i);
        self
    }
}

pub fn number(key: &str, label: &str, value: i64, min: i64, max: i64) -> Input {
    Input { key: key.into(), label: label.into(), kind: "number".into(), value: json!(value), min: Some(min), max: Some(max), ..Default::default() }
}

pub fn money_input(key: &str, label: &str, value: i64) -> Input {
    Input { key: key.into(), label: label.into(), kind: "money".into(), value: json!(value), min: Some(0), ..Default::default() }
}

pub fn text_input(key: &str, label: &str, value: &str) -> Input {
    Input { key: key.into(), label: label.into(), kind: "text".into(), value: json!(value), ..Default::default() }
}

pub fn select(key: &str, label: &str, options: Vec<(String, String)>, value: &str) -> Input {
    Input { key: key.into(), label: label.into(), kind: "select".into(), value: json!(value), options, ..Default::default() }
}

pub fn date_input(key: &str, label: &str, value: crate::date::Date) -> Input {
    Input { key: key.into(), label: label.into(), kind: "date".into(), value: json!(value.to_string()), ..Default::default() }
}

pub fn tab(key: &str, label: &str, blocks: Vec<Block>) -> Tab {
    Tab { key: key.into(), label: label.into(), badge: 0, blocks }
}

impl Tab {
    pub fn badge(mut self, n: usize) -> Self {
        self.badge = n.min(999) as u32;
        self
    }
}

// ------------------------------------------------------------ arguments

pub fn arg_i64(args: &Value, key: &str) -> Result<i64, String> {
    let v = args.get(key).ok_or_else(|| format!("missing {key}"))?;
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f.round() as i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        .ok_or_else(|| format!("{key} must be a number"))
}

pub fn arg_id(args: &Value, key: &str) -> Result<Id, String> {
    let n = arg_i64(args, key)?;
    Id::try_from(n).map_err(|_| format!("{key} is not a valid id"))
}

pub fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key).and_then(|v| v.as_str()).ok_or_else(|| format!("missing {key}"))
}

pub fn arg_date(args: &Value, key: &str) -> Result<crate::date::Date, String> {
    crate::date::Date::parse(arg_str(args, key)?).ok_or_else(|| "That is not a date (use YYYY-MM-DD).".to_string())
}

// ------------------------------------------------------------ the menu

/// One entry of the career menu.
#[derive(Debug, Clone, Serialize)]
pub struct PageInfo {
    pub key: &'static str,
    pub label: &'static str,
    /// The menu group it sits in: office, team, matches, club or world.
    pub group: &'static str,
    pub tip: &'static str,
    pub badge: u32,
}

/// The pages this seat can open, with their badges.
pub fn list(world: &World, career: &Career) -> Vec<PageInfo> {
    extra::pages(world, career)
}

pub fn view(world: &World, career: &Career, key: &str, args: &Value) -> Result<Page, String> {
    let mut page = extra::view(world, career, key, args)?;
    page.key = key.to_string();
    Ok(page)
}

/// Runs a page's command and returns the line to show the player.
pub fn run(world: &mut World, career: &mut Career, pack: &Pack, key: &str, command: &str, args: &Value) -> Result<String, String> {
    extra::act(world, career, pack, key, command, args)
}
