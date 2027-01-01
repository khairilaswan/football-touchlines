//! The world model: every entity the game simulates.
//!
//! Money is whole pounds sterling (`i64`). Ratings use FSW's own 1 to 100
//! scale. Ids are unique within their entity type.

use crate::date::Date;
use serde::{Deserialize, Serialize};

pub type Id = u32;

mod depth;
mod history;
mod pack_extras;
pub(crate) mod records;
pub use depth::*;
mod ground;
pub use ground::*;
pub use history::*;
pub use pack_extras::*;
pub use records::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct World {
    pub meta: WorldMeta,
    pub nations: Vec<Nation>,
    pub competitions: Vec<Competition>,
    pub clubs: Vec<Club>,
    pub stadiums: Vec<Stadium>,
    pub players: Vec<Player>,
    pub staff: Vec<Staff>,
    pub owners: Vec<Owner>,
    pub referees: Vec<Referee>,
    pub agencies: Vec<Agency>,
    pub agents: Vec<Agent>,
    pub media_outlets: Vec<MediaOutlet>,
    pub journalists: Vec<Journalist>,
    #[serde(default)]
    pub regions: Vec<Region>,
    #[serde(default)]
    pub cities: Vec<City>,
    /// Football associations and confederations.
    #[serde(default)]
    pub associations: Vec<Association>,
    // History and opening-day state from a real-data pack (see
    // `model::history`); empty in a generated world.
    /// Past seasons of each player, by player id.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub player_history: std::collections::BTreeMap<Id, Vec<PackSeason>>,
    /// Past seasons of each member of staff, by staff id.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub staff_history: std::collections::BTreeMap<Id, Vec<PackStaffSeason>>,
    /// Completed moves before the start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transfer_history: Vec<PastTransfer>,
    /// Past winners of each competition, by competition id.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub competition_history: std::collections::BTreeMap<Id, Vec<CompetitionYear>>,
    /// All-time records of each club, by club id.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub club_records: std::collections::BTreeMap<Id, ClubRecords>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub past_awards: Vec<PastAward>,
    /// Moves agreed before the start that complete later.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub future_transfers: Vec<FutureTransfer>,
    #[serde(default, skip_serializing_if = "ActiveClauses::is_empty")]
    pub active_clauses: ActiveClauses,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starting_injuries: Vec<StartingInjury>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starting_bans: Vec<StartingBan>,
    /// Points deductions and embargoes clubs start under.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starting_sanctions: Vec<StartingSanction>,
    /// Youth and reserve competitions (not played yet).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub youth_competitions: Vec<YouthCompetition>,
}

impl World {
    /// Whether the world carries any history or opening-day section.
    pub fn has_history(&self) -> bool {
        !(self.player_history.is_empty()
            && self.staff_history.is_empty()
            && self.transfer_history.is_empty()
            && self.competition_history.is_empty()
            && self.club_records.is_empty()
            && self.past_awards.is_empty()
            && self.future_transfers.is_empty()
            && self.active_clauses.is_empty()
            && self.starting_injuries.is_empty()
            && self.starting_bans.is_empty()
            && self.starting_sanctions.is_empty()
            && self.youth_competitions.is_empty())
    }

    /// The history sections, borrowed (saving).
    pub fn history_ref(&self) -> HistoryRef<'_> {
        HistoryRef {
            player_history: &self.player_history,
            staff_history: &self.staff_history,
            transfer_history: &self.transfer_history,
            competition_history: &self.competition_history,
            club_records: &self.club_records,
            past_awards: &self.past_awards,
            future_transfers: &self.future_transfers,
            active_clauses: &self.active_clauses,
            starting_injuries: &self.starting_injuries,
            starting_bans: &self.starting_bans,
            starting_sanctions: &self.starting_sanctions,
            youth_competitions: &self.youth_competitions,
        }
    }

    /// Puts read-back history sections in place (loading a save).
    pub fn set_history(&mut self, h: HistoryOwned) {
        self.player_history = h.player_history;
        self.staff_history = h.staff_history;
        self.transfer_history = h.transfer_history;
        self.competition_history = h.competition_history;
        self.club_records = h.club_records;
        self.past_awards = h.past_awards;
        self.future_transfers = h.future_transfers;
        self.active_clauses = h.active_clauses;
        self.starting_injuries = h.starting_injuries;
        self.starting_bans = h.starting_bans;
        self.starting_sanctions = h.starting_sanctions;
        self.youth_competitions = h.youth_competitions;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorldMeta {
    pub seed: u64,
    pub generator_version: u32,
    pub pack: String,
    pub country: String,
    pub start_date: Date,
    /// True once the database editor has changed this world.
    pub edited: bool,
    /// The in-game date once a career is running; ages are measured from it.
    #[serde(default)]
    pub current_date: Option<Date>,
    /// Where each nation's finals are played, by nation code.
    #[serde(default)]
    pub national_stadiums: std::collections::BTreeMap<String, String>,
    /// Where the data came from and whether it is fictional.
    #[serde(default)]
    pub provenance: Provenance,
    /// First and last names of each nation that has no nation pack, taken
    /// from the world's own players when a real-data pack is imported, so
    /// new youngsters and staff there are named like the nation.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub name_pools: std::collections::BTreeMap<String, NamePool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Nation {
    /// Editor id (filled for older worlds).
    #[serde(default)]
    pub id: Id,
    pub code: String,
    pub name: String,
    #[serde(flatten)]
    pub record: NationRecord,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum CompetitionKind {
    League,
    Cup,
    /// A national-team competition (qualifiers, World Cup, continental
    /// finals). The club season builder skips these. Any kind this build
    /// does not know also loads as this, so a world or save written by a
    /// newer or locally changed build still opens instead of failing.
    #[serde(other)]
    International,
}

/// Cups the season builder treats specially, wherever they are.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum CupStyle {
    /// A nation's main knockout cup; its winner plays in the super cup.
    National,
    /// One match before the season: league champion against the cup winner.
    Super,
    /// A continental club competition: groups of four, two-legged knockout
    /// rounds and a one-off final at a host nation's national stadium.
    Continental,
    /// One match before the season between the holders of the two
    /// continental competitions.
    ContinentalSuper,
}

/// Nation code of the continental competitions, which belong to no nation.
pub const CONTINENTAL: &str = "CON";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Competition {
    pub id: Id,
    pub key: String,
    /// Nation code ("ENG", "ITA"); empty in worlds made before nations.
    #[serde(default)]
    pub nation: String,
    pub name: String,
    pub short_name: String,
    pub kind: CompetitionKind,
    /// League tier, 1 is the top division.
    pub tier: Option<u8>,
    pub size: Option<u8>,
    #[serde(default)]
    pub auto_promotion: u8,
    /// Inclusive table positions that enter the promotion play-offs.
    #[serde(default)]
    pub playoff_places: Option<(u8, u8)>,
    #[serde(default)]
    pub relegation: u8,
    /// Background leagues are simulated but not offered to the player.
    pub playable: bool,
    /// Tiers whose clubs enter a cup.
    #[serde(default)]
    pub eligible_tiers: Vec<u8>,
    pub format: String,
    #[serde(default)]
    pub cup_style: Option<CupStyle>,
    /// Clubs in a league this season (empty for cups until the draw).
    #[serde(default)]
    pub club_ids: Vec<Id>,
    /// Continental competitions: places per nation code.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub places: std::collections::BTreeMap<String, u8>,
    /// Continental competitions: 1 for the senior one, 2 for the next.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level: u8,
    /// Continental competitions: each nation's cup winner takes one of its places.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cup_winner_enters: bool,
    /// Leagues: how many times each pair of clubs meets (0 = the standard
    /// two, home and away). Small leagues play three or four.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub round_robins: u8,
    /// Leagues: ability gap to England's division of the same tier (0 the
    /// same, negative weaker). New players and youth intakes follow it.
    #[serde(default, skip_serializing_if = "is_zero_i8")]
    pub strength: i8,
    /// Reputation, logo, rules and money.
    #[serde(flatten)]
    pub record: CompetitionRecord,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

fn is_zero_i8(v: &i8) -> bool {
    *v == 0
}

impl Competition {
    /// Times each pair of league clubs meets in a season.
    pub fn robins(&self) -> usize {
        if self.round_robins == 0 {
            2
        } else {
            usize::from(self.round_robins)
        }
    }

    /// League matches each club plays in a season.
    pub fn league_matches(&self) -> usize {
        self.club_ids.len().saturating_sub(1) * self.robins()
    }

    /// The one-match super cup before the season (the English Shield in
    /// worlds made before cup styles).
    pub fn is_super_cup(&self) -> bool {
        self.cup_style == Some(CupStyle::Super) || (self.cup_style.is_none() && self.key == "season_shield")
    }

    /// The nation's main cup, whose winner plays in the super cup.
    pub fn is_national_cup(&self) -> bool {
        self.cup_style == Some(CupStyle::National) || (self.cup_style.is_none() && self.key == "kingdom_cup")
    }

    /// A continental club competition (groups, then knockouts).
    pub fn is_continental(&self) -> bool {
        self.cup_style == Some(CupStyle::Continental)
    }

    /// The match between the two continental holders.
    pub fn is_continental_super(&self) -> bool {
        self.cup_style == Some(CupStyle::ContinentalSuper)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KitPattern {
    Plain,
    Stripes,
    Hoops,
    Halves,
    Sash,
    Chevron,
    Pinstripes,
    ContrastSleeves,
}

/// The crest seed folded to 32 bits, so the UI can use it exactly.
pub fn crest_seed32(seed: u64) -> u32 {
    (seed ^ (seed >> 32)) as u32
}

pub const KIT_PATTERNS: [KitPattern; 8] = [
    KitPattern::Plain,
    KitPattern::Stripes,
    KitPattern::Hoops,
    KitPattern::Halves,
    KitPattern::Sash,
    KitPattern::Chevron,
    KitPattern::Pinstripes,
    KitPattern::ContrastSleeves,
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Kit {
    pub primary: String,
    pub secondary: String,
    pub pattern: KitPattern,
    /// Shorts colour (#rrggbb); empty means the secondary colour.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shorts: String,
    /// Socks colour; empty means the primary colour.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub socks: String,
}

impl Kit {
    pub fn new(primary: String, secondary: String, pattern: KitPattern) -> Kit {
        Kit { primary, secondary, pattern, shorts: String::new(), socks: String::new() }
    }

    pub fn shorts_colour(&self) -> &str {
        if self.shorts.is_empty() {
            &self.secondary
        } else {
            &self.shorts
        }
    }

    pub fn socks_colour(&self) -> &str {
        if self.socks.is_empty() {
            &self.primary
        } else {
            &self.socks
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Finances {
    pub balance: i64,
    pub wage_budget_weekly: i64,
    pub transfer_budget: i64,
    /// Money owed apart from bank loans (to owners, the tax office, suppliers).
    #[serde(default)]
    pub debt: i64,
    #[serde(default)]
    pub loans: Vec<BankLoan>,
}

impl Finances {
    pub fn new(balance: i64, wage_budget_weekly: i64, transfer_budget: i64) -> Finances {
        Finances { balance, wage_budget_weekly, transfer_budget, debt: 0, loans: Vec::new() }
    }

    /// Everything the club owes.
    pub fn total_debt(&self) -> i64 {
        self.debt + self.loans.iter().map(|l| l.remaining).sum::<i64>()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Club {
    pub id: Id,
    pub name: String,
    pub short_name: String,
    pub code: String,
    pub nickname: String,
    pub town: String,
    pub region: String,
    /// Nation code of the club's league system; empty in older worlds.
    #[serde(default)]
    pub nation: String,
    pub founded: i32,
    pub tier: u8,
    pub competition_id: Id,
    pub stadium_id: Id,
    pub owner_id: Id,
    pub reputation: u8,
    pub fan_base: u32,
    pub colours: Vec<String>,
    pub home_kit: Kit,
    pub away_kit: Kit,
    /// Designed in the kit designer; None until then (pictures make one up).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub third_kit: Option<Kit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeper_kit: Option<Kit>,
    /// Seed for the procedural crest, so it can be redrawn identically.
    pub crest_seed: u64,
    pub finances: Finances,
    pub rival_ids: Vec<Id>,
    /// Legal name, status, badge, city and supporters.
    #[serde(flatten)]
    pub record: ClubRecord,
}

impl Club {
    /// True when the club is a reserve, B-team, or youth affiliate squad that
    /// should not be promoted to the top flight or enter continental cups.
    pub fn is_reserve_team(&self) -> bool {
        if self.record.heritage.affiliations.iter().any(|a| {
            a.kind == AffiliationKind::Reserve
                || (a.kind == AffiliationKind::Parent && {
                    let t = a.terms.to_ascii_lowercase();
                    t.contains("reserve") || t.contains("b team") || t.contains("b-team") || t.contains("second team")
                })
        }) {
            return true;
        }
        is_reserve_club_name(&self.name) || is_reserve_club_name(&self.short_name)
    }
}

/// True when an affiliation's `terms` text describes a reserve / B-team /
/// development squad rather than an independent feeder partnership.
fn is_reserve_affiliation_terms(terms: &str) -> bool {
    let t = terms.trim().to_ascii_lowercase();
    t.is_empty()
        || t.contains("reserve")
        || t.contains("b team")
        || t.contains("b-team")
        || t.contains("second team")
        || t.contains("development squad")
        || t.contains("u23")
        || t.contains("u21")
        || t.contains("u19")
}

/// Name-based detector for reserve / B-team / youth-team clubs across world
/// databases (e.g. `RC Celta Fortuna`, `Real Madrid Castilla`, `Barcelona B`,
/// `Bayern München II`, `Jong Ajax`, `Juventus Next Gen`, `Milan Futuro`).
pub fn is_reserve_club_name(raw: &str) -> bool {
    let name = raw.trim();
    if name.is_empty() {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("jong ") {
        return true;
    }
    const SUFFIXES: &[&str] = &[
        " b",
        " c",
        " ii",
        " iii",
        " u23",
        " u21",
        " u20",
        " u19",
        " u-23",
        " u-21",
        " u-20",
        " u-19",
        " reserves",
        " reserve",
        " youth",
        " castilla",
        " mestalla",
        " vetusta",
        " promesas",
        " fabril",
        " mirandilla",
        " next gen",
        " futuro",
        " fortuna",
        " b-team",
        " ii fc",
        " b fc",
        // Club Brugge and Anderlecht.
        " nxt",
        " futures",
    ];
    if SUFFIXES.iter().any(|s| lower.ends_with(s)) {
        return true;
    }
    // Well-known Spanish / European B-teams whose suffix is unique to reserves.
    const KNOWN_RESERVES: &[&str] = &[
        "barça atlètic",
        "barca atletic",
        "barcelona atlètic",
        "barcelona atletic",
        "bilbao athletic",
        "sevilla atlético",
        "sevilla atletico",
        "atlético malagueño",
        "atletico malagueno",
        "betis deportivo",
        "real sociedad sanse",
        "sporting atlético",
        "sporting atletico",
        "atlético baleares b",
    ];
    if KNOWN_RESERVES.iter().any(|k| lower == *k || lower.contains(k)) {
        return true;
    }
    // Check parenthesised reserve markers like "Club (B)" or "Club (II)".
    lower.ends_with("(b)") || lower.ends_with("(ii)") || lower.ends_with("(reserves)")
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Grass,
    Hybrid,
    Artificial,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stadium {
    pub id: Id,
    pub name: String,
    pub town: String,
    pub capacity: u32,
    pub pitch_length_m: u8,
    pub pitch_width_m: u8,
    pub surface: Surface,
    /// Share of seats under a roof, 0 to 100.
    pub covered_pct: u8,
    pub opened: i32,
    /// Owner, seats, expansion room and condition.
    #[serde(flatten)]
    pub record: StadiumRecord,
}

impl Stadium {
    /// Standing room: the part of the capacity without seats.
    pub fn standing(&self) -> u32 {
        if self.record.seats == 0 {
            0
        } else {
            self.capacity.saturating_sub(self.record.seats)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Person {
    pub first_name: String,
    pub last_name: String,
    pub birth_date: Date,
    pub nationality: String,
    /// Other names the person goes by, such as nicknames supplied by a world pack.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Legal and common names, other nationalities, birthplace and heritage.
    #[serde(flatten)]
    pub identity: Identity,
}

impl Person {
    /// First and last name; one of them alone for one-name players.
    pub fn full_name(&self) -> String {
        match (self.first_name.trim().is_empty(), self.last_name.trim().is_empty()) {
            (true, _) => self.last_name.clone(),
            (_, true) => self.first_name.clone(),
            _ => format!("{} {}", self.first_name, self.last_name),
        }
    }

    /// The name shown in lists: the common name when there is one.
    pub fn display_name(&self) -> String {
        match &self.identity.known_as {
            Some(n) if !n.trim().is_empty() => n.clone(),
            _ => self.full_name(),
        }
    }

    /// Every nationality, the main one first.
    pub fn nationalities(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.nationality.as_str()).chain(self.identity.other_nationalities.iter().map(|s| s.as_str()))
    }

    /// Whether the person may play for a nation's senior team.
    pub fn eligible_for(&self, nation: &str) -> bool {
        match &self.identity.international_nation {
            Some(n) => n == nation,
            None => self.nationalities().any(|n| n == nation),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Position {
    GK,
    LB,
    CB,
    RB,
    DM,
    CM,
    LW,
    AM,
    RW,
    ST,
}

impl Position {
    pub const ALL: [Position; 10] =
        [Position::GK, Position::LB, Position::CB, Position::RB, Position::DM, Position::CM, Position::LW, Position::AM, Position::RW, Position::ST];
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Foot {
    Left,
    Right,
    Both,
}

macro_rules! attributes {
    ($($(#[$meta:meta])* $name:ident),* $(,)?) => {
        /// Player attributes on FSW's 1 to 100 scale. A value of 0 means
        /// "not set yet" (an older save); [`crate::attrs::fill_world`] fills it.
        #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
        pub struct Attributes {
            $($(#[$meta])* pub $name: u8,)*
        }

        impl Attributes {
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];

            pub fn values(&self) -> Vec<u8> {
                vec![$(self.$name),*]
            }

            pub fn from_values(values: &[u8]) -> Self {
                assert_eq!(values.len(), Self::NAMES.len(), "attribute count");
                let mut it = values.iter().copied();
                Attributes { $($name: it.next().unwrap(),)* }
            }

            /// One attribute by its name in [`Self::NAMES`].
            pub fn get(&self, name: &str) -> Option<u8> {
                match name {
                    $(stringify!($name) => Some(self.$name),)*
                    _ => None,
                }
            }
        }
    };
}

// The order matters: training progress is saved by position in this list,
// so new attributes are only ever added at the end.
attributes!(
    // technical
    passing,
    first_touch,
    dribbling,
    crossing,
    finishing,
    long_shots,
    heading,
    tackling,
    marking,
    /// Was "set pieces" before it was split into corners, free kicks and penalties.
    #[serde(alias = "set_pieces")]
    corners,
    // physical
    pace,
    acceleration,
    stamina,
    strength,
    agility,
    jumping,
    balance,
    // mental
    vision,
    decisions,
    composure,
    positioning,
    off_ball,
    work_rate,
    aggression,
    bravery,
    leadership,
    concentration,
    teamwork,
    // goalkeeping
    handling,
    reflexes,
    /// Was "aerial command" before it was split into reach and command of area.
    #[serde(alias = "aerial_command")]
    aerial_reach,
    one_on_ones,
    kicking,
    gk_positioning,
    // added with the attribute expansion (all default to 0 in older saves)
    #[serde(default)]
    technique,
    #[serde(default)]
    free_kick_taking,
    #[serde(default)]
    penalty_taking,
    #[serde(default)]
    long_throws,
    #[serde(default)]
    anticipation,
    #[serde(default)]
    determination,
    #[serde(default)]
    flair,
    #[serde(default)]
    natural_fitness,
    #[serde(default)]
    command_of_area,
    #[serde(default)]
    communication,
    #[serde(default)]
    eccentricity,
    #[serde(default)]
    rushing_out,
    #[serde(default)]
    tendency_to_punch,
    #[serde(default)]
    throwing,
);

impl Attributes {
    /// The attributes that existed before the expansion, in their old order.
    /// Overall ability and world generation still read only these, so the
    /// expansion leaves ability and generated worlds as they were.
    pub const CORE: usize = 34;
    pub const GOALKEEPING: [&'static str; 12] = [
        "handling",
        "reflexes",
        "aerial_reach",
        "command_of_area",
        "communication",
        "eccentricity",
        "one_on_ones",
        "rushing_out",
        "tendency_to_punch",
        "kicking",
        "throwing",
        "gk_positioning",
    ];
    pub const TECHNICAL: [&'static str; 14] = [
        "corners",
        "crossing",
        "dribbling",
        "finishing",
        "first_touch",
        "free_kick_taking",
        "heading",
        "long_shots",
        "long_throws",
        "marking",
        "passing",
        "penalty_taking",
        "tackling",
        "technique",
    ];
    pub const MENTAL: [&'static str; 14] = [
        "aggression",
        "anticipation",
        "bravery",
        "composure",
        "concentration",
        "decisions",
        "determination",
        "flair",
        "leadership",
        "off_ball",
        "positioning",
        "teamwork",
        "vision",
        "work_rate",
    ];
    pub const PHYSICAL: [&'static str; 8] = ["acceleration", "agility", "balance", "jumping", "natural_fitness", "pace", "stamina", "strength"];

    pub fn is_goalkeeping(name: &str) -> bool {
        Self::GOALKEEPING.contains(&name)
    }

    /// The old combined "set pieces" rating: the mean of the three takers' skills.
    pub fn set_pieces(&self) -> u8 {
        ((u16::from(self.corners) + u16::from(self.free_kick_taking) + u16::from(self.penalty_taking)) / 3) as u8
    }

    /// The old combined "aerial command" rating.
    pub fn aerial_command(&self) -> u8 {
        ((u16::from(self.aerial_reach) + u16::from(self.command_of_area)) / 2) as u8
    }
}

/// How a player develops and ages relative to his position's typical curve.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DevelopmentCurve {
    /// Hits ceiling early (20-22), peaks 22-26, declines slightly earlier.
    EarlyBloomer,
    #[default]
    Standard,
    /// Keeps developing strongly into 25-27 and peaks later (27-31).
    LateBloomer,
    /// Holds peak 2-4 years longer into the mid-30s.
    Longevity,
}

impl DevelopmentCurve {
    /// Deterministic curve for players loaded from older saves where the field defaulted.
    pub fn effective(self, player_id: Id) -> Self {
        if self != Self::Standard {
            return self;
        }
        match player_id % 10 {
            0 | 1 => Self::EarlyBloomer,
            2 | 3 => Self::LateBloomer,
            4 => Self::Longevity,
            _ => Self::Standard,
        }
    }
}

/// Traits the player cannot see directly; revealed through scouting later.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct HiddenTraits {
    pub potential: u8,
    pub consistency: u8,
    pub injury_proneness: u8,
    /// Raises the game for big matches (finals, derbies, title deciders).
    #[serde(default)]
    pub important_matches: u8,
    /// Willingness to bend the rules: cynical fouls, time wasting, diving.
    #[serde(default)]
    pub dirtiness: u8,
    /// How quickly the player gets comfortable in new positions.
    #[serde(default)]
    pub versatility: u8,
    /// Individual development/aging archetype (early bloomer, standard, late bloomer, longevity).
    #[serde(default)]
    pub development_curve: DevelopmentCurve,
    /// Cumulative dynamic potential shift over the player's career (bounded -10..=+8, U2.5).
    #[serde(default)]
    pub potential_shift: i8,
    /// Character. Flattened so older saves (which kept professionalism,
    /// ambition, temperament and loyalty here) load unchanged.
    #[serde(flatten)]
    pub personality: Personality,
}

macro_rules! personality {
    ($($(#[$meta:meta])* $name:ident),* $(,)?) => {
        /// Character shared by every person in the world: players, staff,
        /// owners, agents, journalists and referees. Permanent traits on the
        /// 1 to 100 scale (0 = not set yet, filled on load). Moods and other
        /// states that change day to day live in the career, not here.
        #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
        pub struct Personality {
            $($(#[$meta])* #[serde(default)] pub $name: u8,)*
        }

        impl Personality {
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];

            pub fn values(&self) -> Vec<u8> {
                vec![$(self.$name),*]
            }

            pub fn get(&self, name: &str) -> Option<u8> {
                match name {
                    $(stringify!($name) => Some(self.$name),)*
                    _ => None,
                }
            }

            pub(crate) fn fields_mut(&mut self) -> Vec<(&'static str, &mut u8)> {
                vec![$((stringify!($name), &mut self.$name)),*]
            }

            pub(crate) fn is_complete(&self) -> bool {
                $(self.$name != 0 &&)* true
            }
        }
    };
}

personality!(
    // core
    ambition,
    professionalism,
    loyalty,
    /// Keeping a cool head; low means flare-ups, red cards and rows.
    temperament,
    /// Coping with pressure and expectation.
    pressure,
    /// Settling in a new country, club or role.
    adaptability,
    sportsmanship,
    /// Likelihood of saying or doing something that makes headlines.
    controversy,
    // advanced
    extroversion,
    empathy,
    sociability,
    patience,
    honesty,
    self_confidence,
    resilience,
    curiosity,
    competitiveness,
    impulsiveness,
    cooperativeness,
    independence,
);

impl Personality {
    /// The eight traits every NPC shows; the rest are the advanced set.
    pub const CORE: usize = 8;
}

/// A player trait: something he likes to do on the pitch.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum PlayerTrait {
    CutsInside,
    HugsLine,
    RunsWithBall,
    TriesKillerBalls,
    PlaysShortPasses,
    LikesToSwitchPlay,
    ShootsFromDistance,
    PlacesShots,
    PowersShots,
    TriesFirstTimeShots,
    LobsKeeper,
    GetsForward,
    StaysBack,
    ArrivesLateInBox,
    PlaysWithBackToGoal,
    BeatsOffsideTrap,
    DivesIntoTackles,
    StaysOnFeet,
    MarksTightly,
    DwellsOnBall,
    TriesTricks,
    ArguesWithOfficials,
    WindsUpOpponents,
    ComesOffLine,
    PunchesRatherThanCatches,
    DistributesQuickly,
}

impl PlayerTrait {
    pub fn label(self) -> &'static str {
        use PlayerTrait::*;
        match self {
            CutsInside => "Cuts inside",
            HugsLine => "Hugs the touchline",
            RunsWithBall => "Runs with the ball often",
            TriesKillerBalls => "Tries killer balls often",
            PlaysShortPasses => "Plays short simple passes",
            LikesToSwitchPlay => "Likes to switch the play",
            ShootsFromDistance => "Shoots from distance",
            PlacesShots => "Places shots",
            PowersShots => "Powers shots",
            TriesFirstTimeShots => "Tries first-time shots",
            LobsKeeper => "Tries to lob the keeper",
            GetsForward => "Gets forward whenever possible",
            StaysBack => "Stays back at all times",
            ArrivesLateInBox => "Arrives late in the box",
            PlaysWithBackToGoal => "Plays with back to goal",
            BeatsOffsideTrap => "Tries to beat the offside trap",
            DivesIntoTackles => "Dives into tackles",
            StaysOnFeet => "Stays on feet",
            MarksTightly => "Marks opponent tightly",
            DwellsOnBall => "Dwells on the ball",
            TriesTricks => "Tries tricks",
            ArguesWithOfficials => "Argues with officials",
            WindsUpOpponents => "Winds up opponents",
            ComesOffLine => "Comes off his line",
            PunchesRatherThanCatches => "Punches rather than catches",
            DistributesQuickly => "Distributes the ball quickly",
        }
    }
}

/// How well known a person is: at home, in the place they work now, and worldwide.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Reputation {
    #[serde(default)]
    pub home: u8,
    #[serde(default)]
    pub current: u8,
    #[serde(default)]
    pub world: u8,
}

/// A language someone speaks, with fluency 1 to 100 (100 = native).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Language {
    pub name: String,
    pub level: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Build {
    Slim,
    Lean,
    Athletic,
    Stocky,
    Powerful,
}

/// Look of a person, shared by portraits and the match viewers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Appearance {
    pub height_cm: u8,
    pub weight_kg: u8,
    pub build: Build,
    /// 1 (lightest) to 6 (darkest).
    pub skin_tone: u8,
    pub hair_style: String,
    pub hair_colour: String,
    pub face_seed: u64,
    /// Eyes, face shape, hair detail, facial hair and body.
    #[serde(flatten)]
    pub dna: VisualDna,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Contract {
    pub wage_weekly: i64,
    pub expires: Date,
    pub squad_number: Option<u8>,
    /// A fee any club can pay to trigger a transfer.
    #[serde(default)]
    pub release_clause: Option<i64>,
    /// Dates, promised status and bonuses.
    #[serde(flatten)]
    pub terms: ContractTerms,
}

/// A player out on loan: `club_id` is the borrowing club while it runs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Loan {
    pub parent_id: Id,
    pub until: Date,
    /// Share of the wage the borrowing club pays, 0 to 100.
    pub wage_pct: u8,
    /// Fee for which the borrower may make the move permanent.
    pub option_to_buy: Option<i64>,
    /// Recall, obligation to buy and playing-time clauses.
    #[serde(flatten)]
    pub clauses: LoanClauses,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SquadRole {
    Senior,
    Reserve,
    Youth,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Player {
    pub id: Id,
    pub person: Person,
    pub club_id: Option<Id>,
    pub squad: SquadRole,
    pub position: Position,
    pub other_positions: Vec<Position>,
    pub foot: Foot,
    /// Overall current ability, 1 to 100, derived from attributes and position.
    pub ability: u8,
    pub attributes: Attributes,
    pub hidden: HiddenTraits,
    pub appearance: Appearance,
    pub contract: Option<Contract>,
    pub agent_id: Option<Id>,
    pub value: i64,
    #[serde(default)]
    pub loan: Option<Loan>,
    /// Ability with each foot, 1 to 100. `foot` stays as the preferred foot.
    #[serde(default)]
    pub left_foot: u8,
    #[serde(default)]
    pub right_foot: u8,
    /// How comfortable he is in each position he can play, 1 to 100 (the
    /// natural position is 100). `other_positions` lists those of 75 or more.
    #[serde(default)]
    pub familiarity: std::collections::BTreeMap<Position, u8>,
    /// Preferred moves.
    #[serde(default)]
    pub traits: Vec<PlayerTrait>,
    #[serde(default)]
    pub reputation: Reputation,
    /// Senior international appearances.
    #[serde(default)]
    pub caps: u16,
    #[serde(default)]
    pub languages: Vec<Language>,
    /// Preferred roles, where he trained and international goals.
    #[serde(flatten)]
    pub record: PlayerRecord,
}

impl Player {
    /// Homegrown status at a club, from where the player trained (static pack
    /// records or dynamically accrued 3+ seasons between ages 15 and 21).
    pub fn homegrown_at(&self, club: &Club) -> Homegrown {
        if self.record.youth_club == Some(club.id) || self.record.club_training_seasons.get(&club.id).copied().unwrap_or(0) >= 3 {
            return Homegrown::ClubTrained;
        }
        if !club.nation.is_empty() && self.record.nation_training_seasons.get(&club.nation).copied().unwrap_or(0) >= 3 {
            return Homegrown::NationTrained;
        }
        match &self.record.trained_in {
            Some(n) if *n == club.nation || club.nation.is_empty() => Homegrown::NationTrained,
            Some(_) => Homegrown::No,
            None => Homegrown::Unknown,
        }
    }
}

impl Player {
    /// Comfort in a position, 1 to 100.
    pub fn familiarity_in(&self, pos: Position) -> u8 {
        if pos == self.position {
            return 100;
        }
        if let Some(v) = self.familiarity.get(&pos) {
            return *v;
        }
        if self.other_positions.contains(&pos) {
            return 80;
        }
        1
    }
}

crate::knobs! {
    KNOBS in "staff", group "club", section "Staff";
    /// The level at which a position counts as one the player can play.
    pub ACCOMPLISHED: u8 = 75;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum StaffRole {
    Manager,
    AssistantManager,
    Coach,
    GoalkeepingCoach,
    FitnessCoach,
    Physio,
    Scout,
    /// Performance analyst.
    Analyst,
    YouthCoach,
    DirectorOfFootball,
    TechnicalDirector,
    HeadOfYouthDevelopment,
    LoanManager,
    ChiefScout,
    RecruitmentAnalyst,
    HeadPerformanceAnalyst,
    SetPieceCoach,
    SportsScientist,
    HeadOfSportsScience,
    HeadPhysio,
    /// Board members: they sit on the club's board, not in the backroom.
    ViceChairman,
    ChiefExecutive,
    FinanceDirector,
    CommercialDirector,
    NonExecutiveDirector,
    /// Head coach of a national team (`profile.national_team` names it).
    NationalCoach,
}

impl StaffRole {
    pub const ALL: [StaffRole; 20] = [
        StaffRole::Manager,
        StaffRole::AssistantManager,
        StaffRole::Coach,
        StaffRole::GoalkeepingCoach,
        StaffRole::FitnessCoach,
        StaffRole::Physio,
        StaffRole::Scout,
        StaffRole::Analyst,
        StaffRole::YouthCoach,
        StaffRole::DirectorOfFootball,
        StaffRole::TechnicalDirector,
        StaffRole::HeadOfYouthDevelopment,
        StaffRole::LoanManager,
        StaffRole::ChiefScout,
        StaffRole::RecruitmentAnalyst,
        StaffRole::HeadPerformanceAnalyst,
        StaffRole::SetPieceCoach,
        StaffRole::SportsScientist,
        StaffRole::HeadOfSportsScience,
        StaffRole::HeadPhysio,
    ];

    pub fn title(self) -> &'static str {
        use StaffRole::*;
        match self {
            Manager => "Manager",
            AssistantManager => "Assistant manager",
            Coach => "Coach",
            GoalkeepingCoach => "Goalkeeping coach",
            FitnessCoach => "Fitness coach",
            Physio => "Physio",
            Scout => "Scout",
            Analyst => "Performance analyst",
            YouthCoach => "Youth coach",
            DirectorOfFootball => "Director of football",
            TechnicalDirector => "Technical director",
            HeadOfYouthDevelopment => "Head of youth development",
            LoanManager => "Loan manager",
            ChiefScout => "Chief scout",
            RecruitmentAnalyst => "Recruitment analyst",
            HeadPerformanceAnalyst => "Head performance analyst",
            SetPieceCoach => "Set-piece coach",
            SportsScientist => "Sports scientist",
            HeadOfSportsScience => "Head of sports science",
            HeadPhysio => "Head physio",
            ViceChairman => "Vice-chairman",
            ChiefExecutive => "Chief executive",
            FinanceDirector => "Finance director",
            CommercialDirector => "Commercial director",
            NonExecutiveDirector => "Non-executive director",
            NationalCoach => "National team head coach",
        }
    }

    /// The seats on a club's board below the owner, who chairs it.
    pub const BOARD: [StaffRole; 5] =
        [StaffRole::ViceChairman, StaffRole::ChiefExecutive, StaffRole::FinanceDirector, StaffRole::CommercialDirector, StaffRole::NonExecutiveDirector];

    /// A board member rather than backroom staff.
    pub fn is_board(self) -> bool {
        Self::BOARD.contains(&self)
    }

    /// A club backroom staff role (excludes board directors and national team coaches).
    pub fn is_backroom(self) -> bool {
        !self.is_board() && self != StaffRole::NationalCoach
    }

    /// Weekly wage share relative to the club's manager wage for this role.
    pub fn wage_share(self) -> f64 {
        use StaffRole::*;
        match self {
            Manager => 1.0,
            DirectorOfFootball => 0.8,
            TechnicalDirector => 0.6,
            AssistantManager => 0.4,
            HeadOfYouthDevelopment | ChiefScout | HeadOfSportsScience | HeadPerformanceAnalyst | HeadPhysio => 0.3,
            Coach | Analyst | SetPieceCoach | LoanManager => 0.25,
            _ => 0.2,
        }
    }

    /// The role whose day-to-day work this one does, for systems that only
    /// know the original nine roles (training, scouting, medical, duties).
    pub fn base(self) -> StaffRole {
        use StaffRole::*;
        match self {
            HeadOfYouthDevelopment => YouthCoach,
            LoanManager | ChiefScout | RecruitmentAnalyst => Scout,
            HeadPerformanceAnalyst => Analyst,
            SetPieceCoach => Coach,
            SportsScientist | HeadOfSportsScience => FitnessCoach,
            HeadPhysio => Physio,
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlayingStyle {
    Possession,
    Direct,
    Counter,
    Pressing,
    Balanced,
}

/// Staff attributes, 1 to 100 (0 = not set yet in an older save).
/// `coaching` is general coaching ability; the specialist ratings say where
/// it is strongest. `tactical` is tactical knowledge and `medical` is physiotherapy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct StaffAttributes {
    pub coaching: u8,
    pub tactical: u8,
    pub man_management: u8,
    pub motivation: u8,
    pub judging_ability: u8,
    pub judging_potential: u8,
    pub medical: u8,
    pub fitness: u8,
    pub youth_development: u8,
    pub discipline: u8,
    /// Older saves kept adaptability here; it now lives in the personality.
    #[serde(default, skip_serializing)]
    pub adaptability: u8,
    // coaching specialisms
    #[serde(default)]
    pub attacking: u8,
    #[serde(default)]
    pub defending: u8,
    #[serde(default)]
    pub possession: u8,
    #[serde(default)]
    pub technical: u8,
    #[serde(default)]
    pub set_pieces: u8,
    #[serde(default)]
    pub gk_distribution: u8,
    #[serde(default)]
    pub gk_handling: u8,
    #[serde(default)]
    pub gk_shot_stopping: u8,
    // mental and management
    #[serde(default)]
    pub determination: u8,
    #[serde(default)]
    pub authority: u8,
    #[serde(default)]
    pub judging_staff: u8,
    #[serde(default)]
    pub negotiating: u8,
    // data
    #[serde(default)]
    pub analysing_data: u8,
    #[serde(default)]
    pub judging_player_data: u8,
    #[serde(default)]
    pub judging_team_data: u8,
    #[serde(default)]
    pub presenting_data: u8,
    // medical
    #[serde(default)]
    pub sports_science: u8,
}

impl StaffAttributes {
    /// Goalkeeping coaching: the mean of the three goalkeeping specialisms.
    pub fn goalkeeping(&self) -> u8 {
        ((u16::from(self.gk_distribution) + u16::from(self.gk_handling) + u16::from(self.gk_shot_stopping)) / 3) as u8
    }
}

/// Coaching badges, lowest to highest.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Default)]
#[serde(rename_all = "snake_case")]
pub enum Badge {
    #[default]
    None,
    National,
    C,
    B,
    A,
    Pro,
}

impl Badge {
    /// Numeric qualification level from 0 (`None`) to 5 (`Pro`).
    pub fn level(self) -> u8 {
        match self {
            Badge::None => 0,
            Badge::National => 1,
            Badge::C => 2,
            Badge::B => 3,
            Badge::A => 4,
            Badge::Pro => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mentality {
    VeryDefensive,
    Defensive,
    #[default]
    Balanced,
    Positive,
    Attacking,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Pressing {
    Low,
    #[default]
    Mid,
    High,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DefensiveApproach {
    DeepBlock,
    #[default]
    Standard,
    HighLine,
}

/// What a staff member wants from the rest of their career.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CareerAim {
    #[default]
    SteadyJob,
    ClimbTheLadder,
    TopJob,
    Management,
    YouthWork,
    WindDown,
}

/// A staff member's football preferences and background.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct StaffProfile {
    /// The national team a national head coach runs (nation code).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub national_team: Option<String>,
    #[serde(default)]
    pub secondary_formation: String,
    #[serde(default)]
    pub attacking_formation: String,
    #[serde(default)]
    pub defensive_formation: String,
    #[serde(default)]
    pub mentality: Mentality,
    #[serde(default)]
    pub pressing: Pressing,
    #[serde(default)]
    pub defending: DefensiveApproach,
    #[serde(default)]
    pub badge: Badge,
    /// Nations (codes, "" = home) whose football they know, with depth 1 to 100.
    #[serde(default)]
    pub nation_knowledge: Vec<(String, u8)>,
    /// Regions or towns they know well.
    #[serde(default)]
    pub regions: Vec<String>,
    #[serde(default)]
    pub languages: Vec<Language>,
    #[serde(default)]
    pub aim: CareerAim,
    #[serde(default)]
    pub preferred_roles: Vec<StaffRole>,
    #[serde(default)]
    pub preferred_clubs: Vec<Id>,
    #[serde(default)]
    pub preferred_nations: Vec<String>,
    /// Age at which they plan to retire.
    #[serde(default)]
    pub retire_at: u8,
    /// Set once the profile has been filled (older saves have none).
    #[serde(default)]
    pub filled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Staff {
    pub id: Id,
    pub person: Person,
    pub club_id: Option<Id>,
    pub role: StaffRole,
    pub reputation: u8,
    pub attributes: StaffAttributes,
    pub preferred_formation: String,
    pub preferred_style: PlayingStyle,
    pub contract: Option<Contract>,
    pub appearance: Appearance,
    #[serde(default)]
    pub profile: StaffProfile,
    /// The job as the source database names it ("first_team_coach" and so
    /// on), finer than `role`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fm_role: Option<String>,
    #[serde(flatten)]
    pub personality: Personality,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OwnerKind {
    LocalBusiness,
    Consortium,
    Investor,
    FanTrust,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Owner {
    pub id: Id,
    pub person: Person,
    pub kind: OwnerKind,
    /// Private wealth available to the club, in pounds.
    pub wealth: i64,
    pub involvement: u8,
    pub appearance: Appearance,
    #[serde(default)]
    pub business_acumen: u8,
    #[serde(default)]
    pub willingness_to_invest: u8,
    /// Meddling in football matters (team selection, signings).
    #[serde(default)]
    pub interference: u8,
    #[serde(default)]
    pub risk_tolerance: u8,
    #[serde(default)]
    pub financial_prudence: u8,
    #[serde(default)]
    pub decision_making: u8,
    #[serde(default)]
    pub trust_in_management: u8,
    #[serde(default)]
    pub long_term_vision: u8,
    #[serde(default)]
    pub fan_relations: u8,
    #[serde(default)]
    pub negotiating: u8,
    #[serde(default)]
    pub reputation: u8,
    /// Ambition, patience (both kept from older saves), loyalty to the club and the rest.
    #[serde(flatten)]
    pub personality: Personality,
}

impl Owner {
    /// Financial resources on the 1 to 100 scale, from wealth.
    pub fn financial_resources(&self) -> u8 {
        let w = (self.wealth.max(1) as f64).log10();
        // £100k = 1, £10bn = 100.
        ((w - 5.0) / 5.0 * 99.0 + 1.0).round().clamp(1.0, 100.0) as u8
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Referee {
    pub id: Id,
    pub person: Person,
    /// Highest tier this referee is trusted with.
    pub top_tier: u8,
    /// The league system the referee works in; empty in older worlds.
    #[serde(default)]
    pub nation: String,
    pub accuracy: u8,
    pub strictness: u8,
    pub consistency: u8,
    pub advantage: u8,
    #[serde(default)]
    pub decision_making: u8,
    #[serde(default)]
    pub positioning: u8,
    #[serde(default)]
    pub fitness: u8,
    #[serde(default)]
    pub communication: u8,
    #[serde(default)]
    pub authority: u8,
    #[serde(default)]
    pub concentration: u8,
    #[serde(default)]
    pub var: u8,
    #[serde(default)]
    pub big_match: u8,
    #[serde(default)]
    pub neutrality: u8,
    /// Temperament and pressure handling are personality traits.
    #[serde(flatten)]
    pub personality: Personality,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Agency {
    pub id: Id,
    pub name: String,
    pub reputation: u8,
    #[serde(flatten)]
    pub record: AgencyRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Agent {
    pub id: Id,
    pub person: Person,
    pub agency_id: Id,
    pub negotiation: u8,
    pub greed: u8,
    pub network: u8,
    #[serde(default)]
    pub influence: u8,
    #[serde(default)]
    pub reputation: u8,
    #[serde(default)]
    pub discretion: u8,
    #[serde(default)]
    pub manipulativeness: u8,
    #[serde(default)]
    pub conflict_tolerance: u8,
    #[serde(default)]
    pub client_management: u8,
    #[serde(default)]
    pub market_knowledge: u8,
    /// Honesty (kept from older saves), loyalty to clients, patience, ambition and the rest.
    #[serde(flatten)]
    pub personality: Personality,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaReach {
    National,
    Regional,
    Fan,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaOutlet {
    pub id: Id,
    pub name: String,
    pub reach: MediaReach,
    pub medium: String,
    /// 1 = sober, 100 = sensational.
    pub sensationalism: u8,
    pub region: Option<String>,
    #[serde(flatten)]
    pub record: MediaRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Journalist {
    pub id: Id,
    pub person: Person,
    pub outlet_id: Id,
    pub credibility: u8,
    pub contacts: u8,
    pub writing: u8,
    pub beat: String,
    #[serde(default)]
    pub bias: u8,
    #[serde(default)]
    pub persistence: u8,
    #[serde(default)]
    pub investigation: u8,
    #[serde(default)]
    pub sensationalism: u8,
    #[serde(default)]
    pub discretion: u8,
    #[serde(default)]
    pub influence: u8,
    #[serde(default)]
    pub trustworthiness: u8,
    #[serde(default)]
    pub relationships: u8,
    #[serde(flatten)]
    pub personality: Personality,
}

impl World {
    pub fn club(&self, id: Id) -> Option<&Club> {
        // Clubs are kept in id order; the scan is the fallback for a list an
        // editor left out of order.
        match self.clubs.binary_search_by_key(&id, |c| c.id) {
            Ok(i) => Some(&self.clubs[i]),
            Err(_) => self.clubs.iter().find(|c| c.id == id),
        }
    }

    /// A city by id. Most worlds number them from 1, in order.
    pub fn city(&self, id: Id) -> Option<&City> {
        let at = (id as usize).wrapping_sub(1);
        self.cities.get(at).filter(|c| c.id == id).or_else(|| self.cities.iter().find(|c| c.id == id))
    }

    pub fn stadium(&self, id: Id) -> Option<&Stadium> {
        match self.stadiums.binary_search_by_key(&id, |s| s.id) {
            Ok(i) => Some(&self.stadiums[i]),
            Err(_) => self.stadiums.iter().find(|s| s.id == id),
        }
    }

    pub fn owner(&self, id: Id) -> Option<&Owner> {
        match self.owners.binary_search_by_key(&id, |o| o.id) {
            Ok(i) => Some(&self.owners[i]),
            Err(_) => self.owners.iter().find(|o| o.id == id),
        }
    }

    pub fn competition(&self, id: Id) -> Option<&Competition> {
        match self.competitions.binary_search_by_key(&id, |c| c.id) {
            Ok(i) => Some(&self.competitions[i]),
            Err(_) => self.competitions.iter().find(|c| c.id == id),
        }
    }

    pub fn staff_member(&self, id: Id) -> Option<&Staff> {
        match self.staff.binary_search_by_key(&id, |s| s.id) {
            Ok(i) => Some(&self.staff[i]),
            Err(_) => self.staff.iter().find(|s| s.id == id),
        }
    }

    pub fn agent(&self, id: Id) -> Option<&Agent> {
        match self.agents.binary_search_by_key(&id, |a| a.id) {
            Ok(i) => Some(&self.agents[i]),
            Err(_) => self.agents.iter().find(|a| a.id == id),
        }
    }

    pub fn agency(&self, id: Id) -> Option<&Agency> {
        match self.agencies.binary_search_by_key(&id, |g| g.id) {
            Ok(i) => Some(&self.agencies[i]),
            Err(_) => self.agencies.iter().find(|g| g.id == id),
        }
    }

    pub fn journalist(&self, id: Id) -> Option<&Journalist> {
        match self.journalists.binary_search_by_key(&id, |j| j.id) {
            Ok(i) => Some(&self.journalists[i]),
            Err(_) => self.journalists.iter().find(|j| j.id == id),
        }
    }

    pub fn media_outlet(&self, id: Id) -> Option<&MediaOutlet> {
        match self.media_outlets.binary_search_by_key(&id, |o| o.id) {
            Ok(i) => Some(&self.media_outlets[i]),
            Err(_) => self.media_outlets.iter().find(|o| o.id == id),
        }
    }

    pub fn referee(&self, id: Id) -> Option<&Referee> {
        match self.referees.binary_search_by_key(&id, |r| r.id) {
            Ok(i) => Some(&self.referees[i]),
            Err(_) => self.referees.iter().find(|r| r.id == id),
        }
    }

    /// The nation whose league system a club plays in.
    pub fn club_nation(&self, club_id: Id) -> &str {
        self.club(club_id).map(|c| c.nation.as_str()).unwrap_or("")
    }

    /// The `strength` of a club's league (0 for English-level leagues and
    /// clubs outside any league). Guarded against mis-scaled 0..100 values.
    pub fn league_strength(&self, club_id: Id) -> i8 {
        let raw = self.club(club_id).and_then(|c| self.competition(c.competition_id)).map(|c| c.strength).unwrap_or(0);
        if raw > 15 {
            (i16::from(raw) - 75).clamp(-25, 5) as i8
        } else {
            raw.clamp(-25, 5)
        }
    }

    /// The senior parent club of a reserve/B-team, when recorded via a
    /// same-nation `Reserve` / reserve-`Parent` affiliation or matched by name stem.
    pub fn parent_club(&self, club_id: Id) -> Option<Id> {
        let club = self.club(club_id)?;
        if let Some(aff) = club.record.heritage.affiliations.iter().find(|a| {
            a.kind == AffiliationKind::Reserve
                && self.club(a.club_id).is_some_and(|p| p.id != club.id && p.nation == club.nation)
        }) {
            return Some(aff.club_id);
        }
        if let Some(aff) = club.record.heritage.affiliations.iter().find(|a| {
            a.kind == AffiliationKind::Parent
                && (club.is_reserve_team() || is_reserve_affiliation_terms(&a.terms))
                && self.club(a.club_id).is_some_and(|p| p.id != club.id && p.nation == club.nation)
        }) {
            return Some(aff.club_id);
        }
        if !club.is_reserve_team() {
            return None;
        }
        let lower = club.name.trim().to_ascii_lowercase();
        let stem = [
            " b", " c", " ii", " iii", " u23", " u21", " u19", " reserves", " reserve", " castilla", " mestalla",
            " vetusta", " promesas", " fabril", " mirandilla", " next gen", " futuro", " fortuna",
        ]
        .iter()
        .find_map(|s| lower.strip_suffix(s))
        .or_else(|| lower.strip_prefix("jong "))
        .map(str::trim)
        .filter(|s| s.len() >= 3)?;
        self.clubs
            .iter()
            .find(|other| {
                other.id != club.id
                    && other.nation == club.nation
                    && !other.is_reserve_team()
                    && (other.name.to_ascii_lowercase().contains(stem) || other.short_name.to_ascii_lowercase().contains(stem))
            })
            .map(|c| c.id)
    }

    /// True when `club_id` is a reserve / B-team / second squad.
    pub fn is_reserve_club(&self, club_id: Id) -> bool {
        let Some(club) = self.club(club_id) else { return false };
        if club.is_reserve_team() {
            return true;
        }
        club.record.heritage.affiliations.iter().any(|a| {
            let valid_parent = self.club(a.club_id).is_some_and(|parent| {
                parent.id != club.id && parent.nation == club.nation && !parent.is_reserve_team() && club.tier > parent.tier
            });
            if !valid_parent {
                return false;
            }
            if a.kind == AffiliationKind::Reserve {
                return true;
            }
            a.kind == AffiliationKind::Parent
                && is_reserve_affiliation_terms(&a.terms)
                && self.club(a.club_id).is_some_and(|parent| {
                    let pn = parent.short_name.trim().to_ascii_lowercase();
                    pn.len() >= 4 && club.name.to_ascii_lowercase().starts_with(&pn)
                })
        })
    }

    /// A nation's display name; the world's country for older worlds.
    pub fn nation_name(&self, code: &str) -> String {
        if code.is_empty() {
            return self.meta.country.clone();
        }
        if code == CONTINENTAL {
            return "Continental".to_string();
        }
        self.nations.iter().find(|n| n.code == code).map(|n| n.name.clone()).unwrap_or_else(|| code.to_string())
    }

    /// Where a nation's finals are played.
    pub fn national_stadium(&self, code: &str) -> String {
        self.meta.national_stadiums.get(code).cloned().unwrap_or_else(|| "National Stadium".to_string())
    }

    /// The nations that have league systems, in competition order.
    pub fn league_nations(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        // National-team tournaments (nation "INT") are no league nation.
        for c in self.competitions.iter().filter(|c| c.nation != CONTINENTAL && c.kind != CompetitionKind::International) {
            if !out.contains(&c.nation) {
                out.push(c.nation.clone());
            }
        }
        out
    }

    pub fn squad(&self, club_id: Id) -> impl Iterator<Item = &Player> {
        match squad_index::lookup(self, club_id) {
            Some(list) => SquadIter::Indexed { players: &self.players, list, at: 0 },
            None => SquadIter::Scan { players: self.players.iter(), club_id },
        }
    }

    /// A club's backroom staff (board members are not staff; see `club_board`).
    pub fn club_staff(&self, club_id: Id) -> impl Iterator<Item = &Staff> {
        self.staff.iter().filter(move |s| s.club_id == Some(club_id) && !s.role.is_board())
    }

    /// The directors on a club's board, below the owner who chairs it.
    pub fn club_board(&self, club_id: Id) -> impl Iterator<Item = &Staff> {
        self.staff.iter().filter(move |s| s.club_id == Some(club_id) && s.role.is_board())
    }

    pub fn today(&self) -> Date {
        self.meta.current_date.unwrap_or(self.meta.start_date)
    }

    pub fn age(&self, person: &Person) -> u32 {
        person.birth_date.age_on(self.today())
    }

    pub fn player(&self, id: Id) -> Option<&Player> {
        // Players are kept in id order (new ones get the next id); the scan
        // is the fallback for a list an editor left out of order.
        match self.players.binary_search_by_key(&id, |p| p.id) {
            Ok(i) => Some(&self.players[i]),
            Err(_) => self.players.iter().find(|p| p.id == id),
        }
    }
}

/// The players of one club, in the order they sit in `World::players`.
enum SquadIter<'a> {
    Scan { players: std::slice::Iter<'a, Player>, club_id: Id },
    Indexed { players: &'a [Player], list: std::sync::Arc<Vec<u32>>, at: usize },
}

impl<'a> Iterator for SquadIter<'a> {
    type Item = &'a Player;

    fn next(&mut self) -> Option<&'a Player> {
        match self {
            SquadIter::Scan { players, club_id } => players.find(|p| p.club_id == Some(*club_id)),
            SquadIter::Indexed { players, list, at } => {
                let i = *list.get(*at)? as usize;
                *at += 1;
                players.get(i)
            }
        }
    }
}

/// A club-by-club index of the players, for stretches of work that only read
/// the world (a matchday's preparation on every core). While it is in place
/// `World::squad` answers from it instead of scanning every player; the
/// answers and their order are exactly the same.
pub mod squad_index {
    use std::collections::HashMap;
    use std::sync::{Arc, RwLock};

    use super::{Id, World};

    type Index = HashMap<Id, Arc<Vec<u32>>>;

    /// (address of the world, its player count, the index).
    static INDEX: RwLock<Option<(usize, usize, Arc<Index>)>> = RwLock::new(None);

    pub(super) fn lookup(world: &World, club: Id) -> Option<Arc<Vec<u32>>> {
        let guard = INDEX.read().ok()?;
        let (at, n, index) = guard.as_ref()?;
        if *at != world as *const World as usize || *n != world.players.len() {
            return None;
        }
        Some(index.get(&club).cloned().unwrap_or_default())
    }

    /// Runs `f` with the index in place. The world cannot change meanwhile:
    /// it is borrowed for the whole call.
    pub fn with<T>(world: &World, f: impl FnOnce() -> T) -> T {
        let at = world as *const World as usize;
        if INDEX.read().is_ok_and(|g| g.as_ref().is_some_and(|(a, n, _)| *a == at && *n == world.players.len())) {
            return f();
        }
        let mut by: HashMap<Id, Vec<u32>> = HashMap::new();
        for (i, p) in world.players.iter().enumerate() {
            if let Some(c) = p.club_id {
                by.entry(c).or_default().push(i as u32);
            }
        }
        let index: Index = by.into_iter().map(|(k, v)| (k, Arc::new(v))).collect();
        // On the way out, only take down our own index, and never put back
        // another world's: by then that world may have changed (two worlds
        // in use at once, as in parallel tests, used to see stale squads).
        struct Guard(usize, Arc<Index>);
        impl Drop for Guard {
            fn drop(&mut self) {
                if let Ok(mut g) = INDEX.write() {
                    if g.as_ref().is_some_and(|(a, _, i)| *a == self.0 && Arc::ptr_eq(i, &self.1)) {
                        *g = None;
                    }
                }
            }
        }
        let index = Arc::new(index);
        if let Ok(mut g) = INDEX.write() {
            *g = Some((at, world.players.len(), index.clone()));
        }
        let _guard = Guard(at, index);
        f()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_club_name_detection() {
        assert!(is_reserve_club_name("RC Celta Fortuna"));
        assert!(is_reserve_club_name("Real Madrid Castilla"));
        assert!(is_reserve_club_name("Valencia Mestalla"));
        assert!(is_reserve_club_name("Jong Ajax"));
        assert!(is_reserve_club_name("Borussia Dortmund II"));
        assert!(is_reserve_club_name("FC Barcelona B"));
        assert!(is_reserve_club_name("Barça Atlètic"));
        assert!(is_reserve_club_name("Bilbao Athletic"));
        assert!(is_reserve_club_name("Juventus Next Gen"));
        assert!(is_reserve_club_name("Chelsea U21"));

        // Must NOT false-positive on senior clubs with overlapping words.
        assert!(!is_reserve_club_name("Fortuna Düsseldorf"));
        assert!(!is_reserve_club_name("Fortuna Sittard"));
        assert!(!is_reserve_club_name("Athletic Club"));
        assert!(!is_reserve_club_name("Charlton Athletic"));
        assert!(!is_reserve_club_name("Atlético Madrid"));
        assert!(!is_reserve_club_name("Chelsea"));
    }
}
