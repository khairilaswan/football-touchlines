//! The Analytics hub: match, player, team, opposition, club and FSW-only
//! analysis, an analyst that answers questions in plain words, and a
//! dashboard of pinned panels and alerts.
//!
//! Every screen is a list of [`Panel`]s, each holding one [`Chart`] in a
//! small set of shapes (tiles, lines, bars, pitch layers, radar, percentile
//! bars, scatter, tables, text, clips). The UI draws them all with one chart
//! kit, so a panel can be pinned to the dashboard, exported, or returned as
//! the answer to a question without a screen of its own.
//!
//! What the analysts can see depends on the club's analysts ([`Analyst`]):
//! a better department unlocks panels and makes hidden-stat hints sharper.

pub mod ask;
pub mod club;
pub mod competition_analysis;
pub mod fsw;
pub mod matches;
pub mod opposition;
pub mod player_analysis;
pub mod players;
pub mod team;
pub mod visuals;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::detail::MatchDetail;
use super::{ours, BookMatch, Cat, Opt};
use crate::career::Career;
use crate::model::{Id, Player, Position, StaffRole, World};

// ------------------------------------------------------------ chart kit

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Tile {
    pub label: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// "good", "bad" or "".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tone: String,
}

pub fn tile(label: &str, value: impl Into<String>, detail: impl Into<String>, tone: &str) -> Tile {
    Tile { label: label.into(), value: value.into(), detail: detail.into(), tone: tone.into() }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Series {
    pub name: String,
    /// "us", "them", "accent", "muted", "good", "bad" or a CSS colour.
    pub colour: String,
    pub points: Vec<(f32, f32)>,
    /// Draw as steps (cumulative totals).
    #[serde(default)]
    pub step: bool,
    #[serde(default)]
    pub dashed: bool,
    /// Fill the area under the line.
    #[serde(default)]
    pub area: bool,
}

pub fn series(name: &str, colour: &str, points: Vec<(f32, f32)>) -> Series {
    Series { name: name.into(), colour: colour.into(), points, ..Series::default() }
}

/// A marker on a line chart: a goal, a talk, a state starting.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Mark {
    pub x: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f32>,
    pub label: String,
    /// "goal_us", "goal_them", "talk", "sub", "red", "good", "bad", "info".
    pub kind: String,
    /// Shown faded: a state the player has not been told about.
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BarSeries {
    pub name: String,
    pub colour: String,
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ShotDot {
    pub x: f32,
    pub y: f32,
    pub xg: f32,
    /// "goal", "saved", "missed".
    pub outcome: String,
    pub us: bool,
    pub label: String,
    /// Clip index in the panel's match, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<usize>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Node {
    pub id: Id,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
}

/// One layer on a pitch drawing (attacking left to right).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "layer", rename_all = "snake_case")]
pub enum Layer {
    Heat {
        cols: usize,
        rows: usize,
        values: Vec<f32>,
        colour: String,
    },
    Shots {
        shots: Vec<ShotDot>,
    },
    Network {
        nodes: Vec<Node>,
        edges: Vec<(Id, Id, f32)>,
        /// The side's colour key ("us" or "them"); "us" when empty.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        colour: String,
    },
    Dots {
        dots: Vec<Dot>,
    },
    /// Labelled zones, `cols` along the pitch and `rows` across it.
    Zones {
        cols: usize,
        rows: usize,
        values: Vec<f32>,
        labels: Vec<String>,
        colour: String,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RadarSeries {
    pub name: String,
    pub colour: String,
    /// 0 to 100 on each axis.
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PctRow {
    pub label: String,
    /// The value per 90 (or as stated) as shown.
    pub value: String,
    /// Percentile 0 to 100; None when there is not enough to compare.
    pub pct: Option<u8>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub label: String,
    /// Colour key: "us", "them", "good", "bad", "muted", "accent".
    pub colour: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<Id>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Row {
    pub cells: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tone: String,
    /// A player the row opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<Id>,
}

pub fn row(cells: Vec<String>) -> Row {
    Row { cells, ..Row::default() }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Line {
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tone: String,
}

pub fn line(text: impl Into<String>, tone: &str) -> Line {
    Line { text: text.into(), tone: tone.into() }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClipView {
    pub label: String,
    pub minute: u16,
    pub us: bool,
    pub frames: Vec<i16>,
    pub key_frame: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// A shaded band of table places on a [`Chart::Rank`] chart.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Zone {
    pub from: u8,
    pub to: u8,
    pub label: String,
    /// "good", "ok" or "bad".
    pub tone: String,
}

/// One stream of money on a [`Chart::Flow`] chart.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FlowItem {
    pub label: String,
    pub value: f32,
    pub colour: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// One bar on a [`Chart::Budget`] chart: parts stacked up to a limit.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BudgetBar {
    pub label: String,
    /// (name, value, colour key).
    pub parts: Vec<(String, f32, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<f32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub limit_label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// The line under the bar ("£12k a week left").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tone: String,
}

/// One bar on a [`Chart::Timeline`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Span {
    pub label: String,
    pub from: f32,
    pub to: f32,
    pub colour: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// Text drawn at the end of the bar.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub end: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Chart {
    Tiles {
        tiles: Vec<Tile>,
    },
    Line {
        x_label: String,
        y_label: String,
        series: Vec<Series>,
        #[serde(default)]
        marks: Vec<Mark>,
        #[serde(default)]
        y_min: Option<f32>,
        #[serde(default)]
        y_max: Option<f32>,
        /// Labels along the x axis: (x, text).
        #[serde(default)]
        x_ticks: Vec<(f32, String)>,
        /// Draw a line at y = 0 (diverging charts).
        #[serde(default)]
        zero: bool,
    },
    Bars {
        categories: Vec<String>,
        series: Vec<BarSeries>,
        #[serde(default)]
        stacked: bool,
        #[serde(default)]
        horizontal: bool,
        #[serde(default)]
        unit: String,
    },
    Pitch {
        layers: Vec<Layer>,
        #[serde(default)]
        legend: Vec<(String, String)>,
    },
    Radar {
        axes: Vec<String>,
        series: Vec<RadarSeries>,
    },
    Percentiles {
        rows: Vec<PctRow>,
    },
    Scatter {
        x_label: String,
        y_label: String,
        points: Vec<Point>,
        #[serde(default)]
        x_ref: Option<f32>,
        #[serde(default)]
        y_ref: Option<f32>,
        /// Labels of the four corners: top-left, top-right, bottom-left, bottom-right.
        #[serde(default)]
        quadrants: Vec<String>,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Row>,
    },
    Text {
        lines: Vec<Line>,
    },
    /// Places in a league over time (1 at the top), with the table's zones
    /// shaded. The series' points are (round, position).
    Rank {
        teams: u8,
        series: Vec<Series>,
        #[serde(default)]
        zones: Vec<Zone>,
        #[serde(default)]
        x_ticks: Vec<(f32, String)>,
        x_label: String,
    },
    /// Money in on the left, through the club, out on the right.
    Flow {
        centre: String,
        inputs: Vec<FlowItem>,
        outputs: Vec<FlowItem>,
        #[serde(default)]
        unit: String,
    },
    /// Stacked bars against a limit (wages against the budget).
    Budget {
        bars: Vec<BudgetBar>,
    },
    /// Bars from one date to another on a shared time axis (contracts).
    /// Times are in years (2026.5 is about the start of July 2026).
    Timeline {
        from: f32,
        to: f32,
        #[serde(default)]
        now: Option<f32>,
        #[serde(default)]
        ticks: Vec<(f32, String)>,
        rows: Vec<Span>,
        #[serde(default)]
        legend: Vec<(String, String)>,
    },
    Clips {
        fps: f32,
        frame_len: usize,
        pitch_length: f32,
        pitch_width: f32,
        home_colour: String,
        away_colour: String,
        clips: Vec<ClipView>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Panel {
    /// Unique within its screen; with the screen and its arguments it makes
    /// the pin key.
    pub key: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sub: String,
    /// "s" (a quarter), "m" (a third), "l" (half), "xl" (the full width).
    pub size: String,
    pub chart: Chart,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Why the panel is hidden: the analysts are not good enough yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<String>,
    /// Which idea it shows, for the menu of what the hub can do.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub help: String,
}

pub fn panel(key: &str, title: impl Into<String>, size: &str, chart: Chart) -> Panel {
    Panel { key: key.into(), title: title.into(), sub: String::new(), size: size.into(), chart, notes: Vec::new(), locked: None, help: String::new() }
}

impl Panel {
    pub fn sub(mut self, s: impl Into<String>) -> Self {
        self.sub = s.into();
        self
    }
    pub fn note(mut self, s: impl Into<String>) -> Self {
        self.notes.push(s.into());
        self
    }
    pub fn help(mut self, s: impl Into<String>) -> Self {
        self.help = s.into();
        self
    }
    /// Hides the panel behind the analysts' level.
    pub fn needs(mut self, an: &Analyst, level: u8) -> Self {
        if an.level < level {
            self.locked = Some(format!(
                "Your analysts are not good enough for this yet (needs {}; yours: {}). Hire or develop a better head of performance analysis.",
                tier_name(level),
                tier_name(an.level)
            ));
            self.chart = Chart::Text { lines: Vec::new() };
            self.notes.clear();
        }
        self
    }
}

pub fn empty(key: &str, title: &str, size: &str, text: &str) -> Panel {
    panel(key, title, size, Chart::Text { lines: vec![line(text, "muted")] })
}

// ------------------------------------------------------------ screens

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TabDef {
    pub key: String,
    pub label: String,
    pub tip: String,
}

fn tab(key: &str, label: &str, tip: &str) -> TabDef {
    TabDef { key: key.into(), label: label.into(), tip: tip.into() }
}

/// A picker above the panels: a match, a player, players to compare, an
/// opponent, a season.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Control {
    pub key: String,
    pub label: String,
    /// "select" (one, searchable) or "multi" (up to `max`).
    pub kind: String,
    pub options: Vec<Opt>,
    pub value: Vec<String>,
    #[serde(default)]
    pub max: usize,
}

pub fn select(key: &str, label: &str, options: Vec<Opt>, value: String) -> Control {
    Control { key: key.into(), label: label.into(), kind: "select".into(), options, value: vec![value], max: 1 }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SectionView {
    pub section: String,
    pub title: String,
    pub tabs: Vec<TabDef>,
    pub tab: String,
    pub controls: Vec<Control>,
    pub panels: Vec<Panel>,
    pub analyst: Analyst,
    /// The arguments the panels were built with (for pins).
    pub args: Value,
}

/// The screens and their tabs, in menu order.
pub fn sections() -> Vec<(&'static str, &'static str, Vec<TabDef>)> {
    vec![
        (
            "match",
            "Match analysis",
            vec![
                tab("overview", "Overview", "xG timeline, momentum, player of the match"),
                tab("shots", "Shots", "Shot map sized by xG and coloured by outcome"),
                tab("passing", "Passing", "Pass network: who passes to whom"),
                tab("heat", "Heat maps", "Where the team and each player was, with and without the ball"),
                tab("pressing", "Pressing", "Where we won the ball, PPDA and danger zones"),
                tab("set_pieces", "Set pieces", "Every routine and what it produced"),
                tab("replays", "Key moments", "2D replays of the goals and big chances"),
            ],
        ),
        (
            "player",
            "Player analysis",
            vec![
                tab("profile", "Profile", "Radar and percentile bars against the league's players in his position"),
                tab("form", "Form", "Last ten ratings with the states he carried"),
                tab("role", "Role fit", "How he suits each role and what holds him back"),
                tab("compare", "Compare", "Two to four players side by side, scouted ones too"),
                tab("similar", "Similar players", "Players with the closest profile"),
                tab("workload", "Workload", "Minutes, distance, sprints and injury risk"),
                tab("development", "Development", "Ability so far and a forecast to his peak"),
                tab("value", "Value", "Market value over time and what moved it"),
                tab("hidden", "Hidden hints", "What the analysts read of his hidden traits"),
            ],
        ),
        (
            "team",
            "Team analysis",
            vec![
                tab("style", "Style", "Our style fingerprint against every club in the league"),
                tab("tactics", "Tactics", "How each tactic and formation has done"),
                tab("lineups", "Combinations", "Pairs and trios: results when they play together"),
                tab("states", "Score states", "Leading, level and trailing: what happens next"),
                tab("goals", "Goal types", "How goals come: open play, counters, set pieces, pressing, crosses"),
                tab("fatigue", "Fatigue", "After 70 minutes and in congested weeks"),
                tab("splits", "Home and away", "Home and away, and results against each opponent style"),
                tab("luck", "xG table", "Expected goals and points table, and the luck index"),
            ],
        ),
        (
            "opposition",
            "Opposition",
            vec![
                tab("report", "Analyst report", "Shape, key players, weaknesses and recent changes"),
                tab("tendencies", "Tendencies", "When they score and concede, how they change games"),
                tab("h2h", "Head to head", "Every meeting and the patterns in them"),
                tab("manager", "Rival manager", "Their manager's habits and record against us"),
            ],
        ),
        (
            "club",
            "Club and squad",
            vec![
                tab("age", "Age and ability", "Age against ability, sized by wage, with contracts"),
                tab("wages", "Wage efficiency", "What each player costs per minute, goal and point"),
                tab("transfers", "Transfer return", "What signings cost and what they gave"),
                tab("academy", "Academy pipeline", "Youngsters on the way and when they could be ready"),
                tab("injuries", "Injuries", "Injuries by body part, month and player"),
            ],
        ),
        (
            "fsw",
            "FSW insights",
            vec![
                tab("pds", "Player states", "What Performance Dynamics states did to results and ratings"),
                tab("mood", "Mood and morale", "Happiness and morale against performance"),
                tab("talks", "Talk effectiveness", "Which talks work on which personalities"),
                tab("kickfeed", "Kickfeed sentiment", "The fans' mood over time and what moved it"),
            ],
        ),
    ]
}

/// One screen.
pub fn section(world: &World, career: &Career, key: &str, tab: &str, args: &Value) -> Result<SectionView, String> {
    let list = sections();
    let (k, title, tabs) = list.into_iter().find(|s| s.0 == key).ok_or_else(|| format!("There is no analytics screen called {key}."))?;
    let tab = if tabs.iter().any(|t| t.key == tab) { tab.to_string() } else { tabs[0].key.clone() };
    let an = analyst(world, career);
    let ctx = Ctx::new(world, career, an.clone(), args);
    let (controls, panels) = match k {
        "match" => matches::view(&ctx, &tab),
        "player" => players::view(&ctx, &tab),
        "team" => team::view(&ctx, &tab),
        "opposition" => opposition::view(&ctx, &tab),
        "club" => club::view(&ctx, &tab),
        _ => fsw::view(&ctx, &tab),
    };
    // The arguments as picked, so a pin rebuilds the same panel.
    let mut used = serde_json::Map::new();
    for c in &controls {
        if c.kind == "multi" {
            used.insert(c.key.clone(), Value::from(c.value.clone()));
        } else if let Some(v) = c.value.first() {
            used.insert(c.key.clone(), Value::from(v.clone()));
        }
    }
    Ok(SectionView { section: k.into(), title: title.into(), tabs, tab, controls, panels, analyst: an, args: Value::Object(used) })
}

pub struct Ctx<'a> {
    pub world: &'a World,
    pub career: &'a Career,
    pub an: Analyst,
    pub args: &'a Value,
    squad_cache: std::cell::OnceCell<Vec<&'a Player>>,
}

impl<'a> Ctx<'a> {
    pub fn new(world: &'a World, career: &'a Career, an: Analyst, args: &'a Value) -> Self {
        Self { world, career, an, args, squad_cache: std::cell::OnceCell::new() }
    }
    pub fn arg(&self, key: &str) -> Option<String> {
        match self.args.get(key)? {
            Value::String(s) if !s.is_empty() => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }
    pub fn arg_id(&self, key: &str) -> Option<Id> {
        self.arg(key).and_then(|s| s.parse().ok())
    }
    pub fn args_list(&self, key: &str) -> Vec<String> {
        match self.args.get(key) {
            Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_string).or_else(|| v.as_u64().map(|n| n.to_string()))).collect(),
            Some(Value::String(s)) if !s.is_empty() => s.split(',').map(str::to_string).collect(),
            _ => Vec::new(),
        }
    }
    pub fn name(&self, id: Id) -> String {
        super::query::Names::new(self.world, self.career).player(id)
    }
    pub fn club(&self, id: Id) -> String {
        super::query::Names::new(self.world, self.career).club(id)
    }
    /// The club's matches with detail, oldest first.
    pub fn detailed(&self) -> Vec<(&'a BookMatch, &'a MatchDetail)> {
        ours(self.career).filter_map(|m| m.detail.as_deref().map(|d| (m, d))).collect()
    }
    /// The season picked ("this", "all" or a year).
    pub fn season(&self) -> String {
        self.arg("season").unwrap_or_else(|| "this".into())
    }
    pub fn in_season(&self, m: &BookMatch) -> bool {
        match self.season().as_str() {
            "all" => true,
            "this" => m.season == self.career.season.year,
            y => y.parse::<i32>().map(|y| y == m.season).unwrap_or(true),
        }
    }
    pub fn season_control(&self) -> Control {
        let mut years: Vec<i32> = ours(self.career).map(|m| m.season).collect();
        years.push(self.career.season.year);
        years.sort_unstable();
        years.dedup();
        let mut opts = vec![super::opt("this", "This season"), super::opt("all", "All seasons")];
        for y in years.iter().rev().filter(|y| **y != self.career.season.year) {
            opts.push(super::opt(y.to_string(), super::season_label(*y)));
        }
        select("season", "Season", opts, self.season())
    }
    /// Competitive matches in the chosen season (friendlies left out).
    pub fn season_matches(&self) -> Vec<&'a BookMatch> {
        ours(self.career).filter(|m| m.cat != Cat::Friendly && self.in_season(m)).collect()
    }
    pub fn squad(&self) -> Vec<&'a Player> {
        self.squad_cache
            .get_or_init(|| {
                let mut v: Vec<&Player> = self.world.squad(self.career.club_id).collect();
                v.sort_by_key(|p| (pos_order(p.position), std::cmp::Reverse(p.ability)));
                v
            })
            .clone()
    }
    /// The squad as picker options (current players first, then others in the book).
    pub fn player_options(&self) -> Vec<Opt> {
        self.squad()
            .iter()
            .map(|p| Opt {
                value: p.id.to_string(),
                label: p.person.display_name(),
                detail: Some(format!("{:?}, {}", p.position, p.person.birth_date.age_on(self.career.date))),
            })
            .collect()
    }
}

pub fn pos_order(p: Position) -> u8 {
    Position::ALL.iter().position(|x| *x == p).unwrap_or(0) as u8
}

/// The broad group players are compared within.
pub fn pos_group(p: Position) -> &'static str {
    match p {
        Position::GK => "Goalkeepers",
        Position::CB => "Centre-backs",
        Position::LB | Position::RB => "Full-backs",
        Position::DM | Position::CM => "Midfielders",
        Position::AM | Position::LW | Position::RW => "Attacking midfielders and wingers",
        Position::ST => "Strikers",
    }
}

pub fn r1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}
pub fn r2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

pub fn money(v: i64) -> String {
    let a = v.abs() as f64;
    let s = if a >= 1e6 {
        format!("£{:.1}m", a / 1e6)
    } else if a >= 1e3 {
        format!("£{:.0}k", a / 1e3)
    } else {
        format!("£{a:.0}")
    };
    if v < 0 {
        format!("-{s}")
    } else {
        s
    }
}

pub fn pct_of(sorted: &[f32], v: f32) -> u8 {
    if sorted.is_empty() {
        return 50;
    }
    let below = sorted.iter().filter(|x| **x < v).count() as f32;
    let eq = sorted.iter().filter(|x| **x == v).count() as f32;
    (((below + eq * 0.5) / sorted.len() as f32) * 100.0).round().clamp(0.0, 100.0) as u8
}

// ------------------------------------------------------------ analysts

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Analyst {
    /// 0 to 100.
    pub level: u8,
    pub tier: String,
    /// Head of the department, when the club has one.
    pub head: Option<String>,
    pub analysts: u8,
    /// What the next tier unlocks.
    pub next: String,
}

pub const BASIC: u8 = 0;
pub const STANDARD: u8 = 40;
pub const ADVANCED: u8 = 58;
pub const ELITE: u8 = 74;

pub fn tier_name(level: u8) -> &'static str {
    if level >= ELITE {
        "Elite"
    } else if level >= ADVANCED {
        "Advanced"
    } else if level >= STANDARD {
        "Standard"
    } else {
        "Basic"
    }
}

/// The club's analysis department: the head's rating, plus a little for
/// each further analyst. Without one the manager's own eye (Basic).
pub fn analyst(world: &World, career: &Career) -> Analyst {
    let club = career.club_id;
    let staff: Vec<_> =
        world.staff.iter().filter(|s| s.club_id == Some(club) && matches!(s.role, StaffRole::HeadPerformanceAnalyst | StaffRole::Analyst)).collect();
    let mut ratings: Vec<(u8, &crate::model::Staff)> = staff.iter().map(|s| (crate::career::recruit::role_rating(s.role, &s.attributes), *s)).collect();
    ratings.sort_by(|a, b| b.0.cmp(&a.0));
    let level = match ratings.first() {
        None => 30,
        Some((best, _)) => (u32::from(*best) + 4 * (ratings.len() as u32 - 1)).min(100) as u8,
    };
    let head = staff.iter().find(|s| s.role == StaffRole::HeadPerformanceAnalyst).or(ratings.first().map(|r| &r.1)).map(|s| s.person.display_name());
    let tier = tier_name(level).to_string();
    let next = if level < STANDARD {
        "Standard analysts add heat maps, pass networks, radars and percentile bars."
    } else if level < ADVANCED {
        "Advanced analysts add pressing maps and PPDA, danger zones, similar players, combinations and closer hidden-stat hints."
    } else if level < ELITE {
        "Elite analysts add the full set of percentile stats, the rival manager profile and near-exact hidden-stat hints."
    } else {
        "Your analysts see everything the hub offers."
    };
    Analyst { level, tier, head, analysts: ratings.len() as u8, next: next.into() }
}

// ------------------------------------------------------------ dashboard

/// A panel pinned to the dashboard.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pin {
    pub id: u32,
    pub section: String,
    pub tab: String,
    pub panel: String,
    pub args: Value,
    pub title: String,
}

/// A watch that posts to the inbox when it triggers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Alert {
    pub id: u32,
    /// "form_drop", "no_goals", "xg_under", "workload", "losing_run", "conceding_early".
    pub kind: String,
    #[serde(default)]
    pub player: Option<Id>,
    /// Matches (or minutes for workload, or xG for xg_under).
    pub n: f32,
    /// The last match it triggered on, so it fires once per streak.
    #[serde(default)]
    pub fired: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AlertView {
    pub id: u32,
    pub kind: String,
    pub text: String,
    /// Triggered now.
    pub on: bool,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Dashboard {
    pub pins: Vec<(Pin, Panel)>,
    pub alerts: Vec<AlertView>,
    pub analyst: Analyst,
    pub players: Vec<Opt>,
    pub kinds: Vec<Opt>,
    /// The latest match and its numbers.
    pub summary: Vec<Panel>,
}

pub fn alert_kinds() -> Vec<Opt> {
    vec![
        super::opt("form_drop", "A player's rating falls N matches in a row"),
        super::opt("no_goals", "A player goes N matches without a goal"),
        super::opt("workload", "A player plays more than N minutes in 14 days"),
        super::opt("losing_run", "The team goes N matches without a win"),
        super::opt("xg_under", "The team's xG is under N for three matches in a row"),
        super::opt("conceding_early", "We concede in the first 15 minutes N matches in a row"),
    ]
}

fn needs_player(kind: &str) -> bool {
    matches!(kind, "form_drop" | "no_goals" | "workload")
}

fn alert_text(ctx: &Ctx, a: &Alert) -> String {
    let who = a.player.map(|p| ctx.name(p)).unwrap_or_else(|| "a player".into());
    let n = a.n;
    match a.kind.as_str() {
        "form_drop" => format!("Warn me if {who}'s rating falls {n:.0} matches in a row"),
        "no_goals" => format!("Warn me if {who} goes {n:.0} matches without a goal"),
        "workload" => format!("Warn me if {who} plays more than {n:.0} minutes in 14 days"),
        "losing_run" => format!("Warn me if we go {n:.0} matches without a win"),
        "xg_under" => format!("Warn me if our xG is under {n:.1} three matches in a row"),
        _ => format!("Warn me if we concede in the first 15 minutes {n:.0} matches in a row"),
    }
}

/// Whether the alert holds now, and a status line.
fn alert_state(ctx: &Ctx, a: &Alert) -> (bool, String) {
    let ms: Vec<&BookMatch> = ours(ctx.career).filter(|m| m.cat != Cat::Friendly).collect();
    let n = a.n.max(1.0) as usize;
    match a.kind.as_str() {
        "form_drop" | "no_goals" => {
            let Some(p) = a.player else { return (false, String::new()) };
            let apps: Vec<(f32, u8)> = ms.iter().filter_map(|m| m.player(p).filter(|x| x.played()).map(|x| (x.rating, x.goals))).collect();
            if a.kind == "no_goals" {
                let run = apps.iter().rev().take_while(|x| x.1 == 0).count();
                return (run >= n, format!("{run} without a goal now"));
            }
            let mut falls = 0;
            for w in apps.windows(2).rev() {
                if w[1].0 < w[0].0 {
                    falls += 1;
                } else {
                    break;
                }
            }
            (falls >= n, format!("{falls} falls in a row now"))
        }
        "workload" => {
            let Some(p) = a.player else { return (false, String::new()) };
            let from = ctx.career.date.to_days() - 14;
            let mins: u32 = ms.iter().filter(|m| m.date.to_days() > from).filter_map(|m| m.player(p)).map(|x| u32::from(x.minutes)).sum();
            (mins as f32 > a.n, format!("{mins} minutes in the last 14 days"))
        }
        "losing_run" => {
            let run = ms.iter().rev().take_while(|m| m.outcome() <= 0).count();
            (run >= n, format!("{run} without a win now"))
        }
        "xg_under" => {
            let last: Vec<f32> = ms.iter().rev().take(3).map(|m| m.xg_for).collect();
            let on = last.len() == 3 && last.iter().all(|x| *x < a.n);
            (on, format!("last three: {}", last.iter().rev().map(|x| format!("{x:.1}")).collect::<Vec<_>>().join(", ")))
        }
        _ => {
            let run = ms.iter().rev().take_while(|m| m.goals.iter().any(|g| !g.ours && g.minute <= 15)).count();
            (run >= n, format!("{run} in a row now"))
        }
    }
}

pub fn dashboard(world: &World, career: &Career) -> Dashboard {
    let an = analyst(world, career);
    let null = Value::Null;
    let ctx = Ctx::new(world, career, an.clone(), &null);
    let mut cache: BTreeMap<String, SectionView> = BTreeMap::new();
    let mut pins = Vec::new();
    for pin in &career.statlab.pins {
        let k = format!("{}|{}|{}", pin.section, pin.tab, pin.args);
        if !cache.contains_key(&k) {
            if let Ok(v) = section(world, career, &pin.section, &pin.tab, &pin.args) {
                cache.insert(k.clone(), v);
            }
        }
        let p = cache
            .get(&k)
            .and_then(|v| v.panels.iter().find(|p| p.key == pin.panel).cloned())
            .unwrap_or_else(|| empty(&pin.panel, &pin.title, "m", "Nothing to show for this pin any more."));
        pins.push((pin.clone(), p));
    }
    let alerts = career
        .statlab
        .alerts
        .iter()
        .map(|a| {
            let (on, status) = alert_state(&ctx, a);
            AlertView { id: a.id, kind: a.kind.clone(), text: alert_text(&ctx, a), on, status }
        })
        .collect();
    let mut summary = Vec::new();
    if let Ok(v) = section(world, career, "match", "overview", &null) {
        summary.extend(v.panels.into_iter().filter(|p| p.key == "tiles" || p.key == "xg"));
    }
    Dashboard { pins, alerts, analyst: an, players: ctx.player_options(), kinds: alert_kinds(), summary }
}

pub fn pin(career: &mut Career, section: &str, tab: &str, panel: &str, args: Value, title: &str) -> Result<(), String> {
    let lab = &mut career.statlab;
    if lab.pins.len() >= 24 {
        return Err("The dashboard holds up to 24 panels. Unpin one first.".into());
    }
    if lab.pins.iter().any(|p| p.section == section && p.tab == tab && p.panel == panel && p.args == args) {
        return Ok(());
    }
    lab.next_alert += 1;
    let id = lab.next_alert;
    lab.pins.push(Pin { id, section: section.into(), tab: tab.into(), panel: panel.into(), args, title: title.chars().take(80).collect() });
    Ok(())
}

pub fn unpin(career: &mut Career, id: u32) {
    career.statlab.pins.retain(|p| p.id != id);
}

/// Moves a pin one place (`up` towards the top).
pub fn move_pin(career: &mut Career, id: u32, up: bool) {
    let pins = &mut career.statlab.pins;
    if let Some(i) = pins.iter().position(|p| p.id == id) {
        let j = if up { i.checked_sub(1) } else { (i + 1 < pins.len()).then_some(i + 1) };
        if let Some(j) = j {
            pins.swap(i, j);
        }
    }
}

pub fn add_alert(career: &mut Career, kind: &str, player: Option<Id>, n: f32) -> Result<(), String> {
    if !alert_kinds().iter().any(|k| k.value == kind) {
        return Err("Unknown alert.".into());
    }
    if needs_player(kind) && player.is_none() {
        return Err("Pick a player for this alert.".into());
    }
    let lab = &mut career.statlab;
    if lab.alerts.len() >= 20 {
        return Err("Up to 20 alerts. Remove one first.".into());
    }
    lab.next_alert += 1;
    let id = lab.next_alert;
    lab.alerts.push(Alert { id, kind: kind.into(), player: if needs_player(kind) { player } else { None }, n: n.max(0.1), fired: None });
    Ok(())
}

pub fn remove_alert(career: &mut Career, id: u32) {
    career.statlab.alerts.retain(|a| a.id != id);
}

/// After each match: alerts that have just triggered post to the inbox.
pub(crate) fn check_alerts(world: &World, career: &mut Career) {
    let Some(last) = ours(career).filter(|m| m.cat != Cat::Friendly).last().map(|m| m.fixture_id) else { return };
    let null = Value::Null;
    let mut fired = Vec::new();
    {
        let ctx = Ctx::new(world, career, Analyst::default(), &null);
        for a in &career.statlab.alerts {
            let (on, status) = alert_state(&ctx, a);
            if !on {
                fired.push((a.id, String::new()));
            } else if a.fired.is_none() {
                fired.push((a.id, format!("{}.\n\nIt has triggered: {status}. Open Analytics > Dashboard to see your watches.", alert_text(&ctx, a))));
            }
        }
    }
    let from = analyst(world, career).head.unwrap_or_else(|| "Performance analysis".into());
    for (id, body) in fired {
        if let Some(a) = career.statlab.alerts.iter_mut().find(|a| a.id == id) {
            // Fires once when a streak starts; clears when it ends.
            a.fired = if body.is_empty() { None } else { Some(last) };
        }
        if !body.is_empty() {
            career.message(&from, "Analytics alert", body);
        }
    }
}
