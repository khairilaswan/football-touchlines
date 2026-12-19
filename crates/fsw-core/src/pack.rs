//! World packs: the editable data a world is generated from.
//!
//! A pack is a folder of JSON files (see `data/packs/england`). The default
//! English pack is compiled into the binary so the game always has one.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

use crate::model::{CompetitionKind, CupStyle, MediaReach};

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("could not read {file}: {source}")]
    Io { file: String, source: std::io::Error },
    #[error("invalid JSON in {file}: {source}")]
    Json { file: String, source: serde_json::Error },
    #[error("invalid pack: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct PackInfo {
    pub key: String,
    pub name: String,
    pub country: String,
    pub nation_code: String,
    pub start_date: String,
    pub regions: Vec<RegionDef>,
    /// Other nations' packs (sibling folders) whose leagues join this world.
    #[serde(default)]
    pub abroad: Vec<String>,
    /// The nation's five-season association coefficient when the game
    /// starts; it ranks the nations for the continental cups.
    #[serde(default)]
    pub coefficient: Option<f64>,
    /// Facts about the nation (FM-style): association, national stadium,
    /// reputation, youth rating, game importance. Copied into the world's
    /// nation record when a world is generated.
    #[serde(default)]
    pub nation: Option<NationFacts>,
}

/// A pack's facts about its own nation. Ratings are 1 to 100.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NationFacts {
    #[serde(default)]
    pub association: String,
    #[serde(default)]
    pub short_name: String,
    #[serde(default)]
    pub nickname: String,
    /// Region of the continent ("Western Europe").
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub capital: String,
    #[serde(default)]
    pub population_m: f32,
    #[serde(default)]
    pub currency: String,
    /// Units of the currency for one pound.
    #[serde(default)]
    pub exchange_rate: f32,
    /// National team reputation.
    #[serde(default)]
    pub reputation: u8,
    /// How good the young players the nation produces are.
    #[serde(default)]
    pub youth_rating: u8,
    /// How much football matters there.
    #[serde(default)]
    pub game_importance: u8,
    #[serde(default)]
    pub development: u8,
    #[serde(default)]
    pub economy: u8,
    #[serde(default)]
    pub national_stadium: Option<NationalStadiumDef>,
    #[serde(default)]
    pub release_clauses: Option<crate::model::ReleaseClauseHabit>,
}

impl PackInfo {
    /// How flat release clauses are used in this pack's nation.
    pub fn release_clause_habit(&self) -> crate::model::ReleaseClauseHabit {
        self.nation
            .as_ref()
            .and_then(|n| n.release_clauses.clone())
            .unwrap_or_else(|| crate::model::ReleaseClauseHabit::default_for_nation(&self.nation_code))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NationalStadiumDef {
    pub name: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub capacity: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegionDef {
    pub name: String,
    /// "north" or "south", used for regional cup groups and media.
    pub half: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TownDef {
    pub name: String,
    pub region: String,
    pub population_k: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CompetitionDef {
    pub key: String,
    pub name: String,
    pub short_name: String,
    pub kind: CompetitionKind,
    pub tier: Option<u8>,
    pub size: Option<u8>,
    #[serde(default)]
    pub auto_promotion: u8,
    #[serde(default)]
    pub playoff_places: Option<(u8, u8)>,
    #[serde(default)]
    pub relegation: u8,
    pub playable: bool,
    #[serde(default)]
    pub eligible_tiers: Vec<u8>,
    pub format: String,
    #[serde(default)]
    pub cup_style: Option<CupStyle>,
    /// Leagues: how many times each club meets each other (2 = home and
    /// away; small leagues play 3 or 4).
    #[serde(default)]
    pub round_robins: Option<u8>,
    /// Leagues: ability gap to England's division of the same tier (0 the
    /// same, negative weaker). Also scales reputation, crowds and money.
    #[serde(default)]
    pub strength: i8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CultureDef {
    #[serde(default)]
    pub first: Vec<String>,
    /// Borrow first names from another culture (for example English-born
    /// players of Caribbean heritage).
    #[serde(default)]
    pub first_from: Option<String>,
    /// When both `first` and `first_from` exist, the share taken from `first`.
    #[serde(default)]
    pub first_mix: Option<f64>,
    pub last: Vec<String>,
    /// Weights for skin tones 1 to 6.
    pub skin: [f64; 6],
    pub hair: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NationDef {
    pub code: String,
    pub name: String,
    pub weight: f64,
    #[serde(default)]
    pub domestic: bool,
    pub heritage: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NamesDef {
    pub cultures: BTreeMap<String, CultureDef>,
    pub nations: Vec<NationDef>,
    pub hair_styles: Vec<String>,
    pub hair_styles_bald_age: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ColourDef {
    pub name: String,
    pub hex: String,
    pub nickname: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StadiumNaming {
    pub first_words: Vec<String>,
    pub types: BTreeMap<String, f64>,
    pub surname_share: f64,
    pub national_stadium: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OutletDef {
    pub name: String,
    pub reach: MediaReach,
    pub medium: String,
    pub sensationalism: u8,
    #[serde(default)]
    pub half: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NamingDef {
    pub club_suffixes: BTreeMap<String, f64>,
    /// Suffixes written before the town ("Sporting Leeds").
    pub prefix_suffixes: Vec<String>,
    pub colours: Vec<ColourDef>,
    pub nickname_fallbacks: Vec<String>,
    pub stadium_names: StadiumNaming,
    pub formations: Vec<String>,
    pub agency_patterns: Vec<String>,
    pub agency_words: Vec<String>,
    pub media_outlets: Vec<OutletDef>,
}

/// The continental club competitions of a world with several nations.
#[derive(Debug, Clone, Deserialize)]
pub struct ContinentalDef {
    pub competitions: Vec<ContinentalCupDef>,
    #[serde(default)]
    pub super_cup: Option<ContinentalSuperDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContinentalCupDef {
    pub key: String,
    pub name: String,
    pub short_name: String,
    /// 1 Supereuro League, 2 Premieuro League, 3 Segundoeuro League.
    pub level: u8,
    pub format: String,
    /// Places per nation code (worlds made before the access list; unused).
    #[serde(default)]
    pub places: BTreeMap<String, u8>,
    /// Each nation's cup winner takes one of that nation's places.
    #[serde(default)]
    pub cup_winner_enters: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContinentalSuperDef {
    pub key: String,
    pub name: String,
    pub short_name: String,
    pub format: String,
}

/// Clubs in each continental competition of the old two-competition format.
pub const CONTINENTAL_CLUBS: usize = 16;

/// The bundled European competitions (names, formats and levels).
pub fn embedded_continental() -> Option<ContinentalDef> {
    parse::<ContinentalDef>("continental.json", EMBEDDED_CONTINENTAL).ok()
}

/// Real names the generator must never produce (`blocklist.json`). The
/// file is optional: a pack without one generates whatever its pools give,
/// which is how real-data packs work. The bundled packs all ship one.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BlocklistDef {
    #[serde(default)]
    pub clubs: Vec<String>,
    #[serde(default)]
    pub stadiums: Vec<String>,
    #[serde(default)]
    pub people: Vec<String>,
    /// Words that may not appear anywhere in a club name.
    #[serde(default)]
    pub words: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Pack {
    pub info: PackInfo,
    pub towns: Vec<TownDef>,
    pub competitions: Vec<CompetitionDef>,
    pub names: NamesDef,
    pub naming: NamingDef,
    /// Real names this nation's generator avoids.
    pub blocklist: BlocklistDef,
    /// Nations abroad, each a full pack of its own.
    pub abroad: Vec<Pack>,
    /// Continental competitions (`continental.json` of the home pack); only
    /// used when there are nations abroad.
    pub continental: Option<ContinentalDef>,
}

const FILES: [&str; 6] = ["pack.json", "towns.json", "competitions.json", "names.json", "naming.json", "blocklist.json"];

/// Files a pack folder may leave out.
const OPTIONAL: [&str; 1] = ["blocklist.json"];

const EMBEDDED_ENGLAND: [&str; 6] = [
    include_str!("../../../data/packs/england/pack.json"),
    include_str!("../../../data/packs/england/towns.json"),
    include_str!("../../../data/packs/england/competitions.json"),
    include_str!("../../../data/packs/england/names.json"),
    include_str!("../../../data/packs/england/naming.json"),
    include_str!("../../../data/packs/england/blocklist.json"),
];

macro_rules! embedded {
    ($dir:literal) => {
        [
            include_str!(concat!("../../../data/packs/", $dir, "/pack.json")),
            include_str!(concat!("../../../data/packs/", $dir, "/towns.json")),
            include_str!(concat!("../../../data/packs/", $dir, "/competitions.json")),
            include_str!(concat!("../../../data/packs/", $dir, "/names.json")),
            include_str!(concat!("../../../data/packs/", $dir, "/naming.json")),
            include_str!(concat!("../../../data/packs/", $dir, "/blocklist.json")),
        ]
    };
}

const EMBEDDED_CONTINENTAL: &str = include_str!("../../../data/packs/england/continental.json");

const EMBEDDED_ABROAD: [(&str, [&str; 6]); 24] = [
    ("italy", embedded!("italy")),
    ("spain", embedded!("spain")),
    ("germany", embedded!("germany")),
    ("france", embedded!("france")),
    ("netherlands", embedded!("netherlands")),
    ("portugal", embedded!("portugal")),
    ("belgium", embedded!("belgium")),
    ("turkey", embedded!("turkey")),
    ("czechia", embedded!("czechia")),
    ("greece", embedded!("greece")),
    ("norway", embedded!("norway")),
    ("poland", embedded!("poland")),
    ("denmark", embedded!("denmark")),
    ("austria", embedded!("austria")),
    ("switzerland", embedded!("switzerland")),
    ("scotland", embedded!("scotland")),
    ("sweden", embedded!("sweden")),
    ("croatia", embedded!("croatia")),
    ("serbia", embedded!("serbia")),
    ("hungary", embedded!("hungary")),
    ("ukraine", embedded!("ukraine")),
    ("romania", embedded!("romania")),
    ("cyprus", embedded!("cyprus")),
    ("slovakia", embedded!("slovakia")),
];

/// The name pools of every pack built into the game, by nation code: for
/// naming players of a nation whose league is not in this world.
pub fn embedded_names() -> &'static BTreeMap<String, NamesDef> {
    static CELL: std::sync::OnceLock<BTreeMap<String, NamesDef>> = std::sync::OnceLock::new();
    CELL.get_or_init(|| {
        let mut out = BTreeMap::new();
        for texts in std::iter::once(&EMBEDDED_ENGLAND).chain(EMBEDDED_ABROAD.iter().map(|(_, t)| t)) {
            if let (Ok(info), Ok(names)) = (parse::<PackInfo>(FILES[0], texts[0]), parse::<NamesDef>(FILES[3], texts[3])) {
                out.insert(info.nation_code, names);
            }
        }
        out
    })
}

fn parse<T: serde::de::DeserializeOwned>(file: &str, text: &str) -> Result<T, PackError> {
    serde_json::from_str(text).map_err(|source| PackError::Json { file: file.to_string(), source })
}

impl Pack {
    /// The English pyramid on its own.
    pub fn england() -> Pack {
        Pack::from_texts(&EMBEDDED_ENGLAND).expect("embedded England pack is valid")
    }

    /// The world that ships with the game: the English pyramid plus the
    /// nations its pack.json lists under `abroad`.
    pub fn standard() -> Pack {
        let mut home = Pack::england();
        let mut abroad = Vec::new();
        for key in &home.info.abroad {
            let texts = EMBEDDED_ABROAD.iter().find(|(k, _)| k == key).map(|(_, t)| t).expect("abroad pack is embedded");
            abroad.push(Pack::from_texts(texts).expect("embedded abroad pack is valid"));
        }
        home.attach(abroad).expect("embedded packs fit together");
        home.set_continental(parse("continental.json", EMBEDDED_CONTINENTAL).expect("embedded continental.json is valid"))
            .expect("embedded continental competitions fit the nations");
        home
    }

    /// Load a pack from a folder of JSON files, with the nations it lists
    /// under `abroad` from sibling folders.
    pub fn load(dir: &Path) -> Result<Pack, PackError> {
        let mut home = Pack::load_one(dir)?;
        let mut abroad = Vec::new();
        for key in home.info.abroad.clone() {
            let sibling = dir.parent().unwrap_or(dir).join(&key);
            abroad.push(Pack::load_one(&sibling)?);
        }
        home.attach(abroad)?;
        let path = dir.join("continental.json");
        if !home.abroad.is_empty() && path.exists() {
            let text = std::fs::read_to_string(&path).map_err(|source| PackError::Io { file: path.display().to_string(), source })?;
            home.set_continental(parse("continental.json", &text)?)?;
        }
        Ok(home)
    }

    /// Adds the continental competitions after checking them against the
    /// world's nations.
    fn set_continental(&mut self, def: ContinentalDef) -> Result<(), PackError> {
        let bad = |msg: String| Err(PackError::Invalid(msg));
        let mut levels = Vec::new();
        // Places come from the access list by association rank.
        for cup in &def.competitions {
            if levels.contains(&cup.level) || !(1..=3).contains(&cup.level) {
                return bad(format!("{} has level {}; levels are 1, 2 and 3, once each", cup.key, cup.level));
            }
            levels.push(cup.level);
        }
        if def.super_cup.is_some() && !(levels.contains(&1) && levels.contains(&2)) {
            return bad("the Supereuro Cup needs competitions at levels 1 and 2".into());
        }
        self.continental = Some(def);
        Ok(())
    }

    fn attach(&mut self, abroad: Vec<Pack>) -> Result<(), PackError> {
        let mut codes = vec![self.info.nation_code.clone()];
        for p in &abroad {
            if codes.contains(&p.info.nation_code) {
                return Err(PackError::Invalid(format!("nation {} appears twice", p.info.nation_code)));
            }
            if !p.info.abroad.is_empty() {
                return Err(PackError::Invalid(format!("{} lists nations abroad of its own", p.info.key)));
            }
            codes.push(p.info.nation_code.clone());
        }
        self.abroad = abroad;
        Ok(())
    }

    /// The name filter for clubs of nation `code` ("" or unknown is the
    /// home nation). Real clubs, grounds and players from every nation's
    /// blocklist count everywhere; reserved words only apply in their own
    /// nation ("Athletic" is reserved in Spain, not in England).
    /// Lets everything through while [`crate::names::BLOCK_REAL_NAMES`] is off.
    pub fn name_filter_for(&self, code: &str) -> crate::names::NameFilter {
        let mut all = BlocklistDef::default();
        if !crate::names::BLOCK_REAL_NAMES {
            return crate::names::NameFilter::new(&all);
        }
        for p in self.nations() {
            all.clubs.extend(p.blocklist.clubs.iter().cloned());
            all.stadiums.extend(p.blocklist.stadiums.iter().cloned());
            all.people.extend(p.blocklist.people.iter().cloned());
        }
        all.words = self.for_nation(code).blocklist.words.clone();
        crate::names::NameFilter::new(&all)
    }

    /// The home nation's name filter.
    pub fn name_filter(&self) -> crate::names::NameFilter {
        self.name_filter_for(&self.info.nation_code)
    }

    /// This pack, then each nation abroad.
    pub fn nations(&self) -> impl Iterator<Item = &Pack> {
        std::iter::once(self).chain(self.abroad.iter())
    }

    /// The pack for a nation code; this pack for its own code, an unknown
    /// code or the empty code of older worlds.
    pub fn for_nation(&self, code: &str) -> &Pack {
        self.abroad.iter().find(|p| p.info.nation_code == code).unwrap_or(self)
    }

    /// The main culture of the pack's own nation (stadium and agency names).
    pub fn home_culture(&self) -> &str {
        self.names
            .nations
            .iter()
            .find(|n| n.domestic)
            .and_then(|n| n.heritage.iter().max_by(|a, b| a.1.total_cmp(b.1)).map(|(k, _)| k.as_str()))
            .or_else(|| self.names.cultures.keys().next().map(String::as_str))
            .unwrap_or("english")
    }

    fn load_one(dir: &Path) -> Result<Pack, PackError> {
        let mut texts = Vec::with_capacity(FILES.len());
        for file in FILES {
            let path = dir.join(file);
            if OPTIONAL.contains(&file) && !path.exists() {
                texts.push(String::new());
                continue;
            }
            let text = std::fs::read_to_string(&path).map_err(|source| PackError::Io { file: path.display().to_string(), source })?;
            texts.push(text);
        }
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        Pack::from_texts(&refs)
    }

    fn from_texts(texts: &[&str]) -> Result<Pack, PackError> {
        let pack = Pack {
            info: parse(FILES[0], texts[0])?,
            towns: parse(FILES[1], texts[1])?,
            competitions: parse(FILES[2], texts[2])?,
            names: parse(FILES[3], texts[3])?,
            naming: parse(FILES[4], texts[4])?,
            blocklist: match texts.get(5) {
                Some(t) if !t.trim().is_empty() => parse(FILES[5], t)?,
                _ => BlocklistDef::default(),
            },
            abroad: Vec::new(),
            continental: None,
        };
        pack.validate()?;
        Ok(pack)
    }

    fn validate(&self) -> Result<(), PackError> {
        let bad = |msg: String| Err(PackError::Invalid(msg));
        if !self.names.nations.iter().any(|n| n.domestic && n.code == self.info.nation_code) {
            return bad(format!("{} has no domestic nation {}", self.info.key, self.info.nation_code));
        }
        for town in &self.towns {
            if !self.info.regions.iter().any(|r| r.name == town.region) {
                return bad(format!("town {} has unknown region {}", town.name, town.region));
            }
        }
        for nation in &self.names.nations {
            for culture in nation.heritage.keys() {
                if !self.names.cultures.contains_key(culture) {
                    return bad(format!("nation {} uses unknown culture {culture}", nation.code));
                }
            }
        }
        for (key, culture) in &self.names.cultures {
            if let Some(from) = &culture.first_from {
                if !self.names.cultures.contains_key(from) {
                    return bad(format!("culture {key} borrows from unknown culture {from}"));
                }
            } else if culture.first.is_empty() {
                return bad(format!("culture {key} has no first names"));
            }
            if culture.last.is_empty() {
                return bad(format!("culture {key} has no surnames"));
            }
        }
        let league_slots: usize = self.competitions.iter().filter(|c| c.kind == CompetitionKind::League).map(|c| usize::from(c.size.unwrap_or(0))).sum();
        if league_slots > self.towns.len() * 2 {
            return bad(format!("{league_slots} league places but only {} towns", self.towns.len()));
        }
        for c in &self.competitions {
            if c.round_robins.is_some_and(|r| !(1..=4).contains(&r)) {
                return bad(format!("{} plays {} round robins; 1 to 4 are allowed", c.key, c.round_robins.unwrap_or(0)));
            }
        }
        // Promotion and relegation must balance between adjacent tiers.
        let mut leagues: Vec<&CompetitionDef> = self.competitions.iter().filter(|c| c.kind == CompetitionKind::League).collect();
        leagues.sort_by_key(|c| c.tier);
        for pair in leagues.windows(2) {
            let (upper, lower) = (pair[0], pair[1]);
            let up = lower.auto_promotion + u8::from(lower.playoff_places.is_some());
            if up != upper.relegation {
                return bad(format!("{} relegates {} but {} promotes {up}", upper.key, upper.relegation, lower.key));
            }
        }
        Ok(())
    }

    /// Nations by starting coefficient, best first (packs without one last,
    /// in pack order). The continental cups use the rank.
    pub fn coefficient_ranking(&self) -> Vec<(&str, f64)> {
        let mut v: Vec<(&str, f64)> = self.nations().map(|p| (p.info.nation_code.as_str(), p.info.coefficient.unwrap_or(0.0))).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }

    pub fn region_half(&self, region: &str) -> &str {
        self.info.regions.iter().find(|r| r.name == region).map(|r| r.half.as_str()).unwrap_or("north")
    }
}
