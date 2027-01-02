//! World database records added by the expanded database: identity and
//! visual DNA for people, club and stadium details, nation and competition
//! data, cities and regions, contract terms and data provenance.
//!
//! Every field here is optional or defaulted, so worlds and saves made
//! before it load unchanged; `crate::database::fill_world` fills what can be
//! worked out deterministically and leaves the rest unknown.

use serde::{Deserialize, Serialize};

use super::depth::*;
use super::Id;
use crate::date::Date;

/// A plain list-of-values enum with `ALL` and a display label.
macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $($v:ident => $label:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($v),* }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),*];
            pub fn label(self) -> &'static str {
                match self { $($name::$v => $label),* }
            }
        }
    };
}

// ---------------------------------------------------------------- identity

/// Names, nationalities, birthplace and heritage of any person. Flattened
/// into `Person`, so each field is a plain column in the editor.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Identity {
    /// Full legal name, when it is more than first and last name.
    #[serde(default)]
    pub legal_name: Option<String>,
    #[serde(default)]
    pub middle_name: Option<String>,
    /// Ids of this person in outside databases, by source ("fm" and so on),
    /// so a newer pack can be matched to the same person.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub source_ids: std::collections::BTreeMap<String, String>,
    /// Languages spoken, by ISO code (real-data packs; players also have
    /// `Player::languages`, by name).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<super::SpokenLanguage>,
    /// The common name shown in place of first and last name ("known as").
    #[serde(default)]
    pub known_as: Option<String>,
    /// What the person likes to be called face to face.
    #[serde(default)]
    pub preferred_name: Option<String>,
    #[serde(default)]
    pub nickname: Option<String>,
    /// Further nationalities, in order: the first is the second nationality.
    #[serde(default)]
    pub other_nationalities: Vec<String>,
    /// The nation the person has played for at senior level, which ties
    /// them to it. Unset means free to choose among their nationalities.
    #[serde(default)]
    pub international_nation: Option<String>,
    /// City of birth (a world city id). Unknown when unset.
    #[serde(default)]
    pub birthplace: Option<Id>,
    /// Ancestry or cultural background, kept apart from nationality. Several
    /// entries mean mixed heritage; empty means not specified. Never derived
    /// from nationality, and never invented for real people.
    #[serde(default)]
    pub heritage: Vec<String>,
    /// Language, residence, family, likes and public image.
    #[serde(flatten)]
    pub life: PersonLife,
}

// ---------------------------------------------------------------- visual DNA

choice!(EyeColour { Brown => "Brown", DarkBrown => "Dark brown", Hazel => "Hazel", Amber => "Amber", Green => "Green", Blue => "Blue", Grey => "Grey" });
choice!(EyeShape { Almond => "Almond", Round => "Round", Hooded => "Hooded", Monolid => "Monolid", Downturned => "Downturned", Upturned => "Upturned", DeepSet => "Deep-set" });
choice!(FaceShape { Oval => "Oval", Round => "Round", Square => "Square", Long => "Long", Heart => "Heart", Diamond => "Diamond", Triangular => "Triangular" });
choice!(JawShape { Soft => "Soft", Rounded => "Rounded", Square => "Square", Angular => "Angular", Wide => "Wide", Narrow => "Narrow" });
choice!(ChinShape { Rounded => "Rounded", Pointed => "Pointed", Square => "Square", Cleft => "Cleft", Receding => "Receding", Prominent => "Prominent" });
choice!(NoseShape { Straight => "Straight", Broad => "Broad", Narrow => "Narrow", Aquiline => "Aquiline", Button => "Button", Flat => "Flat", Crooked => "Crooked" });
choice!(HairLength { Shaved => "Shaved", Buzz => "Buzz cut", Short => "Short", Medium => "Medium", Long => "Long", VeryLong => "Very long" });
choice!(HairTexture { Straight => "Straight", Wavy => "Wavy", Curly => "Curly", Coily => "Coily" });
choice!(FacialHair { CleanShaven => "Clean-shaven", Stubble => "Stubble", Moustache => "Moustache", Goatee => "Goatee", ChinStrap => "Chin strap", Beard => "Beard", SoulPatch => "Soul patch", VanDyke => "Van Dyke beard", CircleBeard => "Circle beard", Anchor => "Anchor beard", Balbo => "Balbo beard", MuttonChops => "Mutton chops" });
choice!(BeardLength { Short => "Short", Medium => "Medium", Long => "Long", VeryLong => "Very long" });

/// The fixed look of a person beyond height, build, skin tone and hair.
/// Flattened into `Appearance`. Filled once from the face seed, so the same
/// seed always gives the same face in portraits, news and social images;
/// edits are kept. `skin_shade` 0 marks a record that has not been filled.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct VisualDna {
    /// Shade within the skin tone band, 1 (lighter) to 3 (deeper): with the
    /// six tones this gives 18 shades.
    #[serde(default)]
    pub skin_shade: u8,
    #[serde(default)]
    pub eye_colour: Option<EyeColour>,
    #[serde(default)]
    pub eye_shape: Option<EyeShape>,
    #[serde(default)]
    pub face_shape: Option<FaceShape>,
    #[serde(default)]
    pub jaw: Option<JawShape>,
    #[serde(default)]
    pub chin: Option<ChinShape>,
    #[serde(default)]
    pub nose: Option<NoseShape>,
    #[serde(default)]
    pub hair_length: Option<HairLength>,
    #[serde(default)]
    pub hair_texture: Option<HairTexture>,
    /// 1 (very thin) to 100 (very thick).
    #[serde(default)]
    pub hair_density: u8,
    #[serde(default)]
    pub facial_hair: Option<FacialHair>,
    /// Only for a beard or goatee.
    #[serde(default)]
    pub beard_length: Option<BeardLength>,
    /// 1 to 100.
    #[serde(default)]
    pub muscularity: u8,
    /// Body fat, percent.
    #[serde(default)]
    pub body_fat: u8,
    /// Skin, hair, face and body detail, marks and look history.
    #[serde(flatten)]
    pub detail: LookDetail,
    #[serde(flatten)]
    pub style: PersonalStyle,
}

// ---------------------------------------------------------------- players

/// Football background of a player beyond ability and the season stats.
/// Flattened into `Player`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PlayerRecord {
    /// Roles he prefers to play (tactics role keys), best first.
    #[serde(default)]
    pub preferred_roles: Vec<crate::tactics::roles::Role>,
    /// The club that trained him between 15 and 21, when known.
    #[serde(default)]
    pub youth_club: Option<Id>,
    /// Optional explicit date the player joined his current club (real-data packs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined_club: Option<Date>,
    /// The nation he was trained in between 15 and 21 (nation code).
    #[serde(default)]
    pub trained_in: Option<String>,
    /// Seasons completed at each club between ages 15 and 21 (dynamic 3-year
    /// club-trained homegrown accrual).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty", deserialize_with = "id_keys")]
    pub club_training_seasons: std::collections::BTreeMap<Id, u8>,
    /// Seasons completed at clubs in each nation between ages 15 and 21
    /// (dynamic 3-year nation-trained homegrown accrual).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub nation_training_seasons: std::collections::BTreeMap<String, u8>,
    /// Senior international goals (`caps` holds the appearances).
    #[serde(default)]
    pub international_goals: u16,
    #[serde(default)]
    pub youth_caps: u16,
    #[serde(default)]
    pub youth_goals: u16,
    /// Clubs and people he likes or dislikes (real-data packs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub affinities: Option<super::Affinities>,
    /// Has played a competitive senior match for his nation, so cannot switch.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cap_tied: bool,
    /// Where he was trained, as the pack records it (copied into
    /// `youth_club` and `trained_in` on import).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homegrown: Option<super::PackHomegrown>,
    /// The source database's potential range, low to high.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential_range: Option<(u8, u8)>,
    /// Further nationalities as the pack writes them (copied into
    /// `other_nationalities` on import).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_nationalities: Option<Vec<String>>,
    /// The pack's own trait names, when some have no match in the game
    /// yet (`traits` holds the ones that do).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_traits: Vec<String>,
    /// Squad number, retirement and ambitions.
    #[serde(flatten)]
    pub plans: CareerPlans,
}

/// Homegrown status for squad rules, worked out from where a player trained.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Homegrown {
    ClubTrained,
    NationTrained,
    No,
    Unknown,
}

impl Homegrown {
    pub fn label(self) -> &'static str {
        match self {
            Homegrown::ClubTrained => "Club-trained",
            Homegrown::NationTrained => "Trained in the nation",
            Homegrown::No => "Not homegrown",
            Homegrown::Unknown => "Unknown",
        }
    }
}

// ---------------------------------------------------------------- contracts

/// The playing time a contract promises.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum SquadStatus {
    Star,
    /// Key player: between a star and a regular starter.
    Key,
    Regular,
    Rotation,
    Backup,
    Prospect,
}

/// Dates, status and bonuses of a signed contract. Flattened into `Contract`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ContractTerms {
    /// Wage changes on relegation, promotion or appearances, and a club
    /// option to extend (real-data packs, not applied yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triggers: Option<super::ContractTriggers>,
    #[serde(default)]
    pub started: Option<Date>,
    /// The day the contract was signed (before `started` for pre-contracts).
    #[serde(default)]
    pub agreed: Option<Date>,
    /// Playing time the contract promises.
    #[serde(default)]
    pub status: Option<SquadStatus>,
    /// Paid on signing (already paid when the contract exists).
    #[serde(default)]
    pub signing_bonus: i64,
    #[serde(default)]
    pub appearance_bonus: i64,
    #[serde(default)]
    pub goal_bonus: i64,
    #[serde(default)]
    pub assist_bonus: i64,
    #[serde(default)]
    pub clean_sheet_bonus: i64,
    /// Paid if the player sees the contract out.
    #[serde(default)]
    pub loyalty_bonus: i64,
    /// Wage rise each year, percent.
    #[serde(default)]
    pub yearly_rise_pct: u8,
    /// Promotion and relegation wage clauses, conditional release fees, options.
    #[serde(flatten)]
    pub clauses: ContractClauses,
}

impl ContractTerms {
    /// What one match earns a player on top of the wage.
    pub fn match_bonus(&self, played: bool, goals: u8, assists: u8, clean_sheet: bool) -> i64 {
        if !played {
            return 0;
        }
        self.appearance_bonus
            + self.goal_bonus * i64::from(goals)
            + self.assist_bonus * i64::from(assists)
            + if clean_sheet { self.clean_sheet_bonus } else { 0 }
    }
}

// ---------------------------------------------------------------- clubs

choice!(
    /// How a club employs its players.
    ClubStatus { Professional => "Professional", SemiProfessional => "Semi-professional", Amateur => "Amateur" }
);

/// What the supporters are like, 1 to 100, and how many come.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Supporters {
    #[serde(default)]
    pub loyalty: u8,
    #[serde(default)]
    pub passion: u8,
    #[serde(default)]
    pub patience: u8,
    /// Home league attendance last season: average, lowest and highest.
    #[serde(default)]
    pub average_attendance: u32,
    #[serde(default)]
    pub min_attendance: u32,
    #[serde(default)]
    pub max_attendance: u32,
    /// Expectations, make-up and mood of the fan base.
    #[serde(flatten)]
    pub culture: FanCulture,
}

/// A bank loan the club is paying back.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BankLoan {
    pub lender: String,
    pub borrowed: i64,
    /// Still owed.
    pub remaining: i64,
    /// Yearly interest, percent.
    pub interest_pct: f32,
    /// Paid on the first day of each month until `remaining` is 0.
    pub monthly_repayment: i64,
    pub taken: Date,
    pub ends: Date,
}

/// Club details beyond the original record. Flattened into `Club`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubRecord {
    #[serde(default)]
    pub estate_layout: super::EstateLayout,
    /// Ids in outside databases, by source, for matching a newer pack.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub source_ids: std::collections::BTreeMap<String, String>,
    /// The registered company name.
    #[serde(default)]
    pub legal_name: Option<String>,
    #[serde(default)]
    pub status: Option<ClubStatus>,
    /// Image file for the badge (a world-pack asset). Unset draws the crest
    /// from `crest_seed`.
    #[serde(default)]
    pub badge: Option<String>,
    /// The club's home city (a world city id).
    #[serde(default)]
    pub city_id: Option<Id>,
    /// How much the club values its own youngsters, 1 to 100.
    #[serde(default)]
    pub youth_importance: u8,
    #[serde(default)]
    pub supporters: Supporters,
    /// Kit maker, shirt sponsor and ticket prices (real-data packs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commercial: Option<super::ClubCommercial>,
    #[serde(flatten)]
    pub heritage: ClubHeritage,
    #[serde(flatten)]
    pub operations: ClubOperations,
}

// ---------------------------------------------------------------- stadiums

choice!(StadiumOwnerKind { Club => "The club", Owner => "The club's owner", Council => "The local council", Company => "A private company", Shared => "Shared with another club" });

/// Stadium details beyond the original record. Flattened into `Stadium`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct StadiumRecord {
    /// Ids in outside databases, by source, for matching a newer pack.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub source_ids: std::collections::BTreeMap<String, String>,
    /// Optional 3D stadium bundle slug (e.g. `"old-trafford"`) overriding automatic lookup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    #[serde(default)]
    pub owner: Option<StadiumOwnerKind>,
    /// Seats; the rest of `capacity` is standing room.
    #[serde(default)]
    pub seats: u32,
    /// The largest capacity the site allows.
    #[serde(default)]
    pub expansion_capacity: u32,
    /// Condition of the stands, 1 to 100.
    #[serde(default)]
    pub condition: u8,
    /// Condition of the pitch, 1 to 100.
    #[serde(default)]
    pub pitch_condition: u8,
    #[serde(default)]
    pub city_id: Option<Id>,
    #[serde(flatten)]
    pub venue: VenueDetail,
}

// ---------------------------------------------------------------- nations

/// Football data of a nation. Flattened into `Nation`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct NationRecord {
    /// Transfer windows (real-data packs; the career keeps its own dates).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transfer_windows: Vec<super::TransferWindow>,
    /// The national football association.
    #[serde(default)]
    pub association: String,
    /// National team reputation, 1 to 100.
    #[serde(default)]
    pub reputation: u8,
    /// World ranking, 1 is best (0 = unranked).
    #[serde(default)]
    pub ranking: u16,
    #[serde(default)]
    pub ranking_points: u32,
    /// How good its young players are, 1 to 100.
    #[serde(default)]
    pub youth_rating: u8,
    /// How developed its football is, 1 to 100.
    #[serde(default)]
    pub development: u8,
    /// How much football matters there, 1 to 100.
    #[serde(default)]
    pub game_importance: u8,
    /// Economic strength, 1 to 100.
    #[serde(default)]
    pub economy: u8,
    #[serde(default)]
    pub languages: Vec<String>,
    /// Years of residence before a foreigner can be naturalised (0 = never).
    #[serde(default)]
    pub naturalisation_years: u8,
    /// Whether citizens may hold another nationality.
    #[serde(default)]
    pub dual_nationality: bool,
    #[serde(default)]
    pub continent: String,
    /// Per-nation contract release clause habit (mandatory in Spain, common in Portugal, rare in England).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_clauses: Option<ReleaseClauseHabit>,
    #[serde(flatten)]
    pub profile: NationProfile,
}

/// How flat release clauses are used in a nation's football contracts.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ReleaseClauseHabit {
    /// Every professional senior contract carries a release clause (e.g. Spain).
    #[serde(default)]
    pub mandatory: bool,
    /// Typical share of senior contracts carrying a flat release clause (0.0 to 1.0).
    #[serde(default)]
    pub share: f64,
    /// Typical clause multiple of market value: (min, max).
    #[serde(default)]
    pub mult: (f64, f64),
}

impl ReleaseClauseHabit {
    /// Realistic fallback per nation when a pack does not specify `release_clauses`.
    pub fn default_for_nation(code: &str) -> Self {
        match code {
            "ESP" => ReleaseClauseHabit { mandatory: true, share: 1.0, mult: (2.2, 4.5) },
            "POR" | "PRT" => ReleaseClauseHabit { mandatory: false, share: 0.70, mult: (1.8, 3.5) },
            "ENG" => ReleaseClauseHabit { mandatory: false, share: 0.08, mult: (1.4, 2.2) },
            "GER" | "DEU" | "ITA" | "NED" | "NLD" | "TUR" | "GRE" => {
                ReleaseClauseHabit { mandatory: false, share: 0.22, mult: (1.5, 2.5) }
            }
            "FRA" => ReleaseClauseHabit { mandatory: false, share: 0.02, mult: (1.5, 2.4) },
            _ => ReleaseClauseHabit { mandatory: false, share: 0.14, mult: (1.5, 2.4) },
        }
    }

    pub fn mult_bounds(&self) -> (f64, f64) {
        let lo = if self.mult.0 > 0.5 { self.mult.0 } else { 1.4 };
        let hi = if self.mult.1 >= lo { self.mult.1 } else { lo + 0.8 };
        (lo, hi)
    }
}

// ---------------------------------------------------------------- competitions

choice!(TieBreak { GoalDifference => "Goal difference", GoalsScored => "Goals scored", HeadToHead => "Head-to-head", Wins => "Wins", AwayGoals => "Away goals", Playoff => "Play-off" });

/// The rules a competition is played under. Unset values use the game's
/// standard rules, so editing a field changes only that competition.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CompetitionRules {
    /// Players registered for the competition (unset = no limit).
    #[serde(default)]
    pub squad_limit: Option<u8>,
    #[serde(default)]
    pub foreign_limit: Option<u8>,
    #[serde(default)]
    pub homegrown_min: Option<u8>,
    #[serde(default)]
    pub min_age: Option<u8>,
    #[serde(default)]
    pub max_age: Option<u8>,
    /// Named in the matchday squad (starters and substitutes).
    #[serde(default)]
    pub matchday_squad: Option<u8>,
    #[serde(default)]
    pub substitutions: Option<u8>,
    /// Yellow cards that bring a one-match ban (standard 5).
    #[serde(default)]
    pub yellow_limit: Option<u8>,
    /// Matches banned for a straight red card (standard 3).
    #[serde(default)]
    pub red_ban: Option<u8>,
    /// Cup ties: extra time before penalties (standard true).
    #[serde(default)]
    pub extra_time: Option<bool>,
    #[serde(default)]
    pub penalties: Option<bool>,
    #[serde(default)]
    pub away_goals: Option<bool>,
    /// League tables: order after points (standard goal difference, goals scored).
    #[serde(default)]
    pub tie_breaks: Vec<TieBreak>,
    /// Points taken off a club that goes into administration.
    #[serde(default)]
    pub administration_penalty: Option<u8>,
    /// Season dates, "MM-DD" (unset = the calendar's standard dates).
    #[serde(default)]
    pub season_start: Option<String>,
    #[serde(default)]
    pub season_end: Option<String>,
    #[serde(flatten)]
    pub registration: RegistrationRules,
}

crate::knobs! {
    KNOBS in "discipline", group "competition", section "Suspensions";
    pub STANDARD_YELLOW_LIMIT: u8 = 5;
    pub STANDARD_RED_BAN: u8 = 3;
}

impl CompetitionRules {
    pub fn yellow_limit(&self) -> u8 {
        self.yellow_limit.filter(|&n| n > 0).unwrap_or(STANDARD_YELLOW_LIMIT())
    }
    pub fn red_ban(&self) -> u8 {
        self.red_ban.unwrap_or(STANDARD_RED_BAN())
    }
}

/// Money a competition pays out. Unset values use the standard amounts for
/// its tier.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CompetitionMoney {
    /// League prize money, shared by final position (champions most).
    #[serde(default)]
    pub prize_pot: Option<i64>,
    /// Broadcasting money each club gets per week.
    #[serde(default)]
    pub tv_weekly: Option<i64>,
    /// Name of the broadcasting deal's holder, for display.
    #[serde(default)]
    pub broadcaster: Option<String>,
    #[serde(flatten)]
    pub more: MoneyDetail,
}

/// Competition details beyond the original record. Flattened into `Competition`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CompetitionRecord {
    /// Ids in outside databases, by source, for matching a newer pack.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub source_ids: std::collections::BTreeMap<String, String>,
    /// Prestige, 1 to 100.
    #[serde(default)]
    pub reputation: u8,
    /// Image file for the logo (a world-pack asset).
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub rules: CompetitionRules,
    #[serde(default)]
    pub money: CompetitionMoney,
    /// PSR, squad-cost ratio or salary cap (real-data packs, not applied yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub financial_rules: Option<super::PackFinancialRules>,
    /// Squad size, homegrown and foreign limits (real-data packs, not applied yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_rules: Option<super::PackRegistrationRules>,
    #[serde(flatten)]
    pub detail: CompetitionDetail,
}

// ---------------------------------------------------------------- places

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Region {
    pub id: Id,
    pub name: String,
    /// Nation code.
    pub nation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct City {
    pub id: Id,
    pub name: String,
    /// Nation code.
    pub nation: String,
    #[serde(default)]
    pub region_id: Option<Id>,
    /// Thousands of people (unknown when unset).
    #[serde(default)]
    pub population_k: Option<u32>,
    #[serde(flatten)]
    pub detail: CityDetail,
}

// ---------------------------------------------------------------- provenance

/// Where a world's data came from.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Provenance {
    /// True when every club, person and competition is invented.
    #[serde(default = "yes")]
    pub fictional: bool,
    /// Who or what made the data ("generator", a pack author, a database).
    #[serde(default)]
    pub source: String,
    /// The date the data describes.
    #[serde(default)]
    pub source_date: Option<Date>,
    /// Version label of the database (packs and edits bump it).
    #[serde(default)]
    pub database_version: String,
    /// Earlier sources merged into this world, oldest first.
    #[serde(default)]
    pub merged: Vec<String>,
}

fn yes() -> bool {
    true
}

impl Default for Provenance {
    fn default() -> Self {
        Provenance { fictional: true, source: String::new(), source_date: None, database_version: String::new(), merged: Vec::new() }
    }
}

/// Names a nation's people are drawn from (see `WorldMeta::name_pools`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct NamePool {
    pub first: Vec<String>,
    pub last: Vec<String>,
}

/// Reads a map keyed by id inside a flattened record. Serde hands flattened
/// fields over with their keys still as text, which a plain id map refuses
/// ("invalid type: string, expected u32"), so the keys are parsed here.
fn id_keys<'de, D: serde::Deserializer<'de>>(d: D) -> Result<std::collections::BTreeMap<Id, u8>, D::Error> {
    let raw = <std::collections::BTreeMap<String, u8> as Deserialize>::deserialize(d)?;
    raw.into_iter().map(|(k, v)| k.parse().map(|k| (k, v)).map_err(serde::de::Error::custom)).collect()
}
