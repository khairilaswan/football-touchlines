//! The national teams' data: confederation, strength, colours, name
//! cultures and facts, from `data/international/nations.json` (written by
//! `data/packs/tools/build_international.py`).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::pack::CultureDef;

#[derive(Debug, Clone, Deserialize)]
pub struct NationDef {
    pub code: String,
    pub name: String,
    /// "Europe", "South America", "North America", "Africa", "Asia" or "Oceania".
    pub confed: String,
    /// A nation with a national team and a player pool but no league.
    #[serde(default)]
    pub shadow: bool,
    /// A small national team that lives on its stand-ins: no pool of players
    /// at clubs here and no yearly youngsters, so that adding it doesn't
    /// change the clubs' world.
    #[serde(default)]
    pub light: bool,
    /// About the ability of its best players (0: from the players already
    /// in the world).
    #[serde(default)]
    pub strength: u8,
    #[serde(default)]
    pub reputation: u8,
    #[serde(default)]
    pub development: u8,
    #[serde(default)]
    pub economy: u8,
    #[serde(default)]
    pub game_importance: u8,
    #[serde(default)]
    pub capital: String,
    #[serde(default)]
    pub stadium: String,
    #[serde(default)]
    pub capacity: u32,
    #[serde(default)]
    pub nickname: String,
    /// Shirt and trim.
    pub colours: [String; 2],
    /// Name cultures and their weights.
    #[serde(default)]
    pub cultures: BTreeMap<String, f64>,
    #[serde(default)]
    pub language: String,
    /// Where its players go abroad (league nation codes), best first.
    #[serde(default)]
    pub leagues: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct IntlData {
    pub nations: Vec<NationDef>,
    pub cultures: BTreeMap<String, CultureDef>,
}

pub fn data() -> &'static IntlData {
    static DATA: OnceLock<IntlData> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../../../../../data/international/nations.json")).expect("international nations parse"))
}

pub fn nation(code: &str) -> Option<&'static NationDef> {
    data().nations.iter().find(|n| n.code == code)
}

/// Confederations in the order the game lists them.
pub const CONFEDS: [&str; 6] = ["Europe", "South America", "North America", "Africa", "Asia", "Oceania"];

/// The (fictional) body that runs each confederation's football.
pub fn confed_body(confed: &str) -> &'static str {
    match confed {
        "Europe" => "European Football Union",
        "South America" => "South American Football Union",
        "North America" => "North and Central American Football Union",
        "Africa" => "Pan-African Football Union",
        "Asia" => "Asian Football Union",
        "Oceania" => "Oceania Football Union",
        _ => "World Football Federation",
    }
}

pub fn confed_of(code: &str) -> &'static str {
    nation(code).map(|n| n.confed.as_str()).unwrap_or("Europe")
}

/// Shirt colours of a national team.
pub fn colours(code: &str) -> (String, String) {
    nation(code).map(|n| (n.colours[0].clone(), n.colours[1].clone())).unwrap_or_else(|| ("#FFFFFF".into(), "#000000".into()))
}
