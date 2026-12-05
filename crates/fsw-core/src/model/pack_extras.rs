//! Fields a real-data world pack carries on its nations, competitions,
//! clubs, players and staff that the game keeps but does not act on yet
//! (transfer windows, registration and financial rules, commercial deals,
//! affinities, contract triggers). Kept so an import drops nothing and a
//! later version can use them; see `tidy` for the ones copied into fields
//! the game already reads.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Id;

/// A nation's transfer window, as month and day ("06-14").
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransferWindow {
    pub name: String,
    pub open: String,
    pub close: String,
}

/// A league's financial rules (PSR, squad-cost ratio, salary cap).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackFinancialRules {
    /// "psr", "psr_and_scr", "uefa_scr", "domestic_ffp", "salary_cap" and so on.
    pub model: String,
    #[serde(default)]
    pub three_year_loss_limit_gbp: Option<i64>,
    #[serde(default)]
    pub squad_cost_ratio_pct: Option<u8>,
    #[serde(default)]
    pub max_points_deduction: Option<u8>,
    /// Anything else the pack writes, kept as written.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// A league's squad registration rules.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackRegistrationRules {
    #[serde(default)]
    pub max_squad_size: Option<u8>,
    #[serde(default)]
    pub min_homegrown_nation: Option<u8>,
    #[serde(default)]
    pub min_homegrown_club: Option<u8>,
    #[serde(default)]
    pub max_foreign_players: Option<u8>,
    #[serde(default)]
    pub work_permit_required: bool,
    /// Under-21s do not count towards the squad limit.
    #[serde(default)]
    pub u21_exempt: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// A club's commercial deals and prices.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubCommercial {
    #[serde(default)]
    pub match_ticket_gbp: Option<i64>,
    #[serde(default)]
    pub season_ticket_gbp: Option<i64>,
    #[serde(default)]
    pub kit_manufacturer: Option<String>,
    #[serde(default)]
    pub shirt_sponsor: Option<String>,
    #[serde(default)]
    pub sponsor_annual_gbp: Option<i64>,
}

/// Clubs and people a player likes or dislikes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Affinities {
    #[serde(default)]
    pub favoured_clubs: Vec<Id>,
    #[serde(default)]
    pub disliked_clubs: Vec<Id>,
    #[serde(default)]
    pub favoured_people: Vec<serde_json::Value>,
}

/// Where a player was trained (the pack's homegrown record).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PackHomegrown {
    #[serde(default)]
    pub trained_in_nation: Option<String>,
    #[serde(default)]
    pub trained_at_club_id: Option<Id>,
    #[serde(default)]
    pub club_trained: bool,
    #[serde(default)]
    pub nation_trained: bool,
}

/// A language a person speaks, by ISO code, fluency 0 to 100.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpokenLanguage {
    pub code: String,
    pub fluency: u8,
}

/// A wage rise after a number of appearances.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppsWageRise {
    pub apps: u16,
    pub new_wage_weekly: i64,
}

/// Contract clauses that change the deal when something happens.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ContractTriggers {
    #[serde(default)]
    pub relegation_wage_drop_pct: Option<u8>,
    #[serde(default)]
    pub promotion_wage_rise_pct: Option<u8>,
    /// Years the club may extend the deal by on its own.
    #[serde(default)]
    pub club_extension_years: Option<u8>,
    #[serde(default)]
    pub apps_wage_rise: Option<AppsWageRise>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}
