//! The club's business beyond the weekly books: where the season's money
//! is heading, moving money between the budgets, stadium naming rights,
//! affiliated clubs, the club's vision, the supporters and takeovers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, ccell, cell, fact, facts, meter, money_input, note, pcell, row, select, tab, table, toned, Block, Page};
use crate::career::{market, news, Career, Fixture, FixtureKind};
use crate::date::Date;
use crate::matchsim::MatchOutcome;
use crate::model::{Affiliation, AffiliationKind, BankLoan, Id, Loan, LoanClauses, Owner, OwnerKind, Personality, Player, Shareholding, SquadRole, World};
use crate::rng::{hash_str, Rng};

crate::knobs! {
    KNOBS in "clubhouse", group "finance", section "Budget swaps";
    /// A pound a week on the wage budget is worth this much transfer budget.
    pub WAGE_TO_TRANSFER: i64 = 50;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Naming {
    pub sponsor: String,
    pub old_name: String,
    pub yearly: i64,
    pub until: i32,
}

fn default_true() -> bool {
    true
}

/// Structured clauses agreed between an affiliated parent and junior club.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct AffiliateClauses {
    /// Parent may send young players on 0%-wage loans (and junior may request them).
    #[serde(default = "default_true")]
    pub loans: bool,
    /// Parent holds a first-option right to match accepted bids for the junior club's players.
    #[serde(default = "default_true")]
    pub first_option: bool,
    /// Parent plays an annual pre-season friendly at the junior club's ground (junior keeps 100% gate).
    #[serde(default = "default_true")]
    pub annual_friendly: bool,
    /// Parent shares scouting knowledge of the junior club's nation/region.
    #[serde(default = "default_true")]
    pub shared_scouting: bool,
    /// Affiliate loans may be recalled in any open transfer window without a 90-day lock.
    #[serde(default = "default_true")]
    pub recall_anytime: bool,
    /// Foreign affiliate in a non-permit / low-residency nation used to loan players for citizenship/work-permit eligibility.
    #[serde(default)]
    pub work_permit_bridge: bool,
    /// Foreign commercial/merchandising affiliate that lifts weekly shop revenue and international following.
    #[serde(default)]
    pub commercial_merch: bool,
    /// Foreign affiliate that occasionally sends youngsters into the parent's annual youth intake.
    #[serde(default)]
    pub youth_pipeline: bool,
}

impl Default for AffiliateClauses {
    fn default() -> Self {
        Self {
            loans: true,
            first_option: true,
            annual_friendly: true,
            shared_scouting: true,
            recall_anytime: true,
            work_permit_bridge: false,
            commercial_merch: false,
            youth_pipeline: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Affiliate {
    pub club: Id,
    pub since: Date,
    pub yearly: i64,
    #[serde(default)]
    pub clauses: AffiliateClauses,
    /// Season year the annual pre-season friendly was last arranged/played.
    #[serde(default)]
    pub friendly_year: i32,
}

/// What kind of affiliation the manager/board is looking to establish.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AffiliatePurpose {
    /// Lower-division domestic feeder for player loans, first option, and annual friendly.
    DomesticLoans,
    /// Higher-division domestic senior affiliate (for lower-league / mid-table clubs).
    SeniorAffiliate,
    /// Domestic or foreign scouting and youth-recruitment partner club.
    ScoutingYouth,
    /// Foreign affiliate in a nation without strict work permits for citizenship/residency loans.
    WorkPermit,
    /// Foreign commercial & merchandising link that lifts shop income and brand reach.
    Commercial,
}

impl AffiliatePurpose {
    pub fn key(self) -> &'static str {
        match self {
            Self::DomesticLoans => "domestic_loans",
            Self::SeniorAffiliate => "senior_affiliate",
            Self::ScoutingYouth => "scouting_youth",
            Self::WorkPermit => "work_permit",
            Self::Commercial => "commercial",
        }
    }

    pub fn from_key(k: &str) -> Option<Self> {
        match k {
            "domestic_loans" => Some(Self::DomesticLoans),
            "senior_affiliate" => Some(Self::SeniorAffiliate),
            "scouting_youth" => Some(Self::ScoutingYouth),
            "work_permit" => Some(Self::WorkPermit),
            "commercial" => Some(Self::Commercial),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DomesticLoans => "Domestic loan feeder",
            Self::SeniorAffiliate => "Senior affiliate",
            Self::ScoutingYouth => "Scouting & youth partner",
            Self::WorkPermit => "Work-permit bridge affiliate",
            Self::Commercial => "Commercial & merchandising affiliate",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AffiliateCandidate {
    pub club: Id,
    pub yearly: i64,
    pub training_level: u8,
    pub fit_note: String,
}

/// An in-flight board search for a new affiliated club.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AffiliateSearch {
    pub purpose: AffiliatePurpose,
    pub requested: Date,
    pub ready_on: Date,
    #[serde(default)]
    pub candidates: Vec<AffiliateCandidate>,
    #[serde(default)]
    pub done: bool,
}

/// A live first-option matching-bid opportunity triggered when a third club has
/// a permanent bid accepted for a player at one of your affiliated/partner clubs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FirstOptionNotice {
    pub player_id: Id,
    pub player_name: String,
    pub seller: Id,
    pub rival_buyer: Id,
    pub rival_deal_id: u32,
    pub fee: i64,
    pub expires: Date,
}

/// How a player feels about going on loan to an affiliated club.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoanWillingness {
    Keen,
    Willing,
    Reluctant,
    Refuses,
}

impl LoanWillingness {
    pub fn label(self) -> &'static str {
        match self {
            Self::Keen => "Keen",
            Self::Willing => "Willing",
            Self::Reluctant => "Reluctant",
            Self::Refuses => "Refuses",
        }
    }

    pub fn tone(self) -> &'static str {
        match self {
            Self::Keen => "good",
            Self::Willing => "",
            Self::Reluctant => "warn",
            Self::Refuses => "bad",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Aim {
    /// Minutes for players the club trained itself.
    Youth,
    /// Sign players aged 24 or under.
    SignYoung,
    /// Score more than most of the division.
    Attack,
    /// Keep wages inside the budget.
    Wages,
    /// Finish above the board's expected position.
    Climb,
    /// Keep the ball: more possession than the opponent on average.
    Possession,
    /// Concede fewer goals than most of the division.
    Defence,
    /// Sell for more than the club spends on fees.
    DevelopSell,
    /// Most league minutes for players from the club's own country.
    Homegrown,
}

impl Aim {
    pub const ALL: [Aim; 9] =
        [Aim::Attack, Aim::Possession, Aim::Defence, Aim::Youth, Aim::SignYoung, Aim::Homegrown, Aim::DevelopSell, Aim::Wages, Aim::Climb];
    pub fn key(self) -> &'static str {
        match self {
            Aim::Youth => "youth",
            Aim::SignYoung => "sign_young",
            Aim::Attack => "attack",
            Aim::Wages => "wages",
            Aim::Climb => "climb",
            Aim::Possession => "possession",
            Aim::Defence => "defence",
            Aim::DevelopSell => "develop_sell",
            Aim::Homegrown => "homegrown",
        }
    }
    pub fn from_key(k: &str) -> Option<Aim> {
        Aim::ALL.into_iter().find(|a| a.key() == k)
    }
    /// Playing style, squad building or money.
    pub fn kind(self) -> &'static str {
        match self {
            Aim::Attack | Aim::Possession | Aim::Defence => "Style of play",
            Aim::Youth | Aim::SignYoung | Aim::Homegrown => "Squad building",
            Aim::DevelopSell | Aim::Wages => "Money",
            Aim::Climb => "Results",
        }
    }
}

impl Aim {
    pub fn title(self) -> &'static str {
        match self {
            Aim::Possession => "Keep the ball: possession football",
            Aim::Defence => "Be hard to beat",
            Aim::DevelopSell => "Develop players and sell at a profit",
            Aim::Homegrown => "Build around players from our own country",
            Aim::Youth => "Give minutes to players the club trained",
            Aim::SignYoung => "Sign players aged 24 or under",
            Aim::Attack => "Play attacking football",
            Aim::Wages => "Keep the wage bill inside the budget",
            Aim::Climb => "Finish above where the squad is expected to",
        }
    }
    pub fn how(self) -> &'static str {
        match self {
            Aim::Possession => "The team averages more than 52% of the ball in its matches this season.",
            Aim::Defence => "The team is in the top half of the division for fewest goals conceded.",
            Aim::DevelopSell => "Transfer fees received this season are at least what the club pays out.",
            Aim::Homegrown => "At least half of all league minutes go to players from the club's own country.",
            Aim::Youth => "At least a tenth of all league minutes go to club-trained players.",
            Aim::SignYoung => "The average age of the season's signings is 24 or under.",
            Aim::Attack => "The team is in the top half of the division for goals scored.",
            Aim::Wages => "Weekly wages are at or under the wage budget when the season ends.",
            Aim::Climb => "The final league position beats the board's expectation.",
        }
    }
}

/// Financial and managerial character of a takeover bidder.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum BidStyle {
    /// Deep-pocketed investment fund: big wealth, ambitious, impatient, day-one war chest.
    Tycoon,
    /// Private-equity / debt-backed buyout: adds a club loan, sharp scrutiny, low fan goodwill.
    Leveraged,
    /// Balanced consortium: clears overdraft, steady backing.
    #[default]
    Consortium,
    /// Local business group: prudent, community-rooted, modest stabilisation cash.
    Local,
    /// Supporters' trust: low personal wealth, patient, high goodwill and stability.
    FanTrust,
}

impl BidStyle {
    pub fn label(self) -> &'static str {
        match self {
            BidStyle::Tycoon => "Ambitious investor",
            BidStyle::Leveraged => "Leveraged buyout",
            BidStyle::Consortium => "Consortium",
            BidStyle::Local => "Local business",
            BidStyle::FanTrust => "Supporters' trust",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bid {
    pub name: String,
    pub kind: OwnerKind,
    #[serde(default)]
    pub style: BidStyle,
    pub announced: Date,
    pub completes: Date,
    /// True when the incoming buyers are rumoured to want their own manager.
    #[serde(default)]
    pub wants_own_manager: bool,
}

/// Short proving spell after a demanding new owner takes over the club.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Probation {
    pub owner_name: String,
    pub started: Date,
    pub matches_required: u8,
    pub matches_played: u8,
    pub points_earned: u8,
    pub target_points: u8,
    pub min_confidence: f32,
}

/// Active takeover talks at an AI-controlled club.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiBid {
    pub club: Id,
    pub name: String,
    pub kind: OwnerKind,
    #[serde(default)]
    pub style: BidStyle,
    pub announced: Date,
    pub completes: Date,
}

/// Completed takeover recorded in the world feed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorldTakeover {
    pub date: Date,
    pub club: Id,
    pub club_name: String,
    pub summary: String,
    #[serde(default)]
    pub style: BidStyle,
}

/// Summary returned when a takeover completes on any club.
#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverOutcome {
    pub owner_id: Id,
    pub owner_name: String,
    pub style: BidStyle,
    pub overdraft_cleared: i64,
    pub cash_injected: i64,
    pub transfer_budget_added: i64,
    pub wage_budget_added: i64,
    pub buyout_loan_added: i64,
    pub probation_started: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ClubHouse {
    #[serde(default)]
    pub naming: Option<Naming>,
    /// Club that `naming` belongs to (0 on legacy saves before backfill).
    #[serde(default)]
    pub naming_club: Id,
    /// Active stadium naming-rights deals at AI-controlled clubs.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_naming: BTreeMap<Id, Naming>,
    #[serde(default)]
    pub affiliates: Vec<Affiliate>,
    /// Club that `affiliates` and `affiliate_asked` belong to (0 on legacy saves before backfill).
    #[serde(default)]
    pub affiliates_club: Id,
    /// Active loan affiliations at AI-controlled clubs (parent club -> links).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_affiliates: BTreeMap<Id, Vec<Affiliate>>,
    #[serde(default)]
    pub affiliate_asked: Option<Date>,
    /// Board affiliate request cooldowns per AI club (preserved across club switches).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_affiliate_asked: BTreeMap<Id, Date>,
    /// Scouting partner clubs at AI-controlled clubs (preserved across club switches).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_partners: BTreeMap<Id, Vec<crate::career::scouting::Partner>>,
    /// Whether pre-existing `Club.record.heritage.affiliations` have been imported into this career.
    #[serde(default)]
    pub affiliates_seeded: bool,
    /// In-flight board search for a new affiliated club (FM-style shortlist workflow).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub affiliate_search: Option<AffiliateSearch>,
    /// Active first-option matching-bid notices for players at affiliated/partner clubs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub first_options: Vec<FirstOptionNotice>,
    #[serde(default)]
    pub vision: Vec<Aim>,
    #[serde(default)]
    pub vision_club: Id,
    /// Past seasons: year, aim, met.
    #[serde(default)]
    pub vision_past: Vec<(i32, Aim, bool)>,
    #[serde(default)]
    pub takeover: Option<Bid>,
    #[serde(default)]
    pub takeovers: Vec<(Date, String)>,
    #[serde(default)]
    pub probation: Option<Probation>,
    #[serde(default)]
    pub cooldown_until: Option<Date>,
    #[serde(default)]
    pub ai_bids: Vec<AiBid>,
    #[serde(default)]
    pub ai_cooldowns: BTreeMap<Id, Date>,
    #[serde(default)]
    pub world_takeovers: Vec<WorldTakeover>,
}

const SPONSORS: [&str; 8] =
    ["Northlight Energy", "Calder and Wren", "Harbourline", "Brightwater Foods", "Kestrel Air", "Oakfield Motors", "Tallow Bank", "Redmere Telecom"];

fn tier_of(world: &World, club: Id) -> usize {
    crate::worldgen::tier_index(world.club(club).map(|c| c.tier).unwrap_or(5))
}

// ------------------------------------------------------------ projection

struct Projection {
    weeks_done: i64,
    weeks_left: i64,
    rows: Vec<(&'static str, i64, i64)>,
    balance: i64,
    end_balance: i64,
}

fn projection(world: &World, career: &Career) -> Projection {
    let club = career.club_id;
    let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
    let start = Date::new(career.season.year, 7, 1);
    let weeks_done = (start.days_until(career.date) / 7).max(1);
    let weeks_left = (career.date.days_until(career.season.rollover) / 7).max(0);
    // Home games still to come scale the gate; the rest runs week by week.
    let home_played = career.season.fixtures.iter().filter(|f| f.home == club && f.result.is_some() && f.kind != FixtureKind::Friendly).count() as i64;
    let home_left = career.season.fixtures.iter().filter(|f| f.home == club && f.result.is_none() && f.kind != FixtureKind::Friendly).count() as i64;
    let weekly = |v: i64| v + v * weeks_left / weeks_done;
    // Annual lump-sum payments (naming rights, affiliate fees) happen once per
    // season, so only extrapolate the recurring remainder above the lump sum.
    let weekly_plus_lump = |v: i64, lump: i64| {
        let once = lump.clamp(0, v.max(0));
        once + weekly(v - once)
    };
    let h = &career.extra.clubhouse;
    let annual_naming_in = h.naming.as_ref().filter(|_| h.naming_club == 0 || h.naming_club == club).map(|n| n.yearly).unwrap_or(0);
    let annual_aff_out: i64 = h.affiliates.iter().map(|a| a.yearly).sum();
    let annual_aff_in: i64 = h.ai_affiliates.values().flat_map(|v| v.iter()).filter(|a| a.club == club).map(|a| a.yearly).sum();
    let gate = if home_played > 0 { l.gate + l.gate / home_played * home_left } else { l.gate };
    let months_left = (career.date.days_until(career.season.rollover) / 30).max(0);
    let future_principal: i64 = world
        .club(club)
        .map(|c| {
            c.finances
                .loans
                .iter()
                .filter(|ln| ln.remaining > 0)
                .map(|ln| {
                    let monthly_interest = (ln.remaining as f64 * f64::from(ln.interest_pct.max(0.0)) / 1200.0).round() as i64;
                    let monthly_principal = if ln.monthly_repayment <= monthly_interest {
                        let days_left = career.date.days_until(ln.ends);
                        if days_left > 0 {
                            let months = (days_left / 30).clamp(1, 360);
                            (ln.remaining / months).max(1)
                        } else {
                            (ln.borrowed.max(ln.remaining) / 12).max(1)
                        }
                    } else {
                        ln.monthly_repayment - monthly_interest
                    };
                    (monthly_principal * months_left).min(ln.remaining)
                })
                .sum()
        })
        .unwrap_or(0);
    let rows = vec![
        ("Gate", l.gate, gate),
        ("Television", l.tv, weekly(l.tv)),
        ("Commercial", l.commercial, weekly_plus_lump(l.commercial, annual_aff_in)),
        ("Sponsorship", l.sponsorship, weekly_plus_lump(l.sponsorship, annual_naming_in)),
        ("Prize money", l.prize, l.prize),
        ("Owner funding", l.owner_funding, l.owner_funding),
        ("Transfers in", l.transfers_in, l.transfers_in),
        ("Player fines", l.fines, l.fines),
        ("Player wages", -l.player_wages, -weekly(l.player_wages)),
        ("Staff wages", -l.staff_wages, -weekly(l.staff_wages)),
        ("Transfers out", -l.transfers_out, -l.transfers_out),
        ("Fees and bonuses", -l.fees_and_bonuses, -weekly_plus_lump(l.fees_and_bonuses, annual_aff_out)),
        ("Academy", -l.academy, -weekly(l.academy)),
        ("Scouting", -l.scouting, -weekly(l.scouting)),
        ("Facilities", -l.facilities, -weekly(l.facilities)),
        ("Loan interest and fees", -l.loans, -weekly(l.loans)),
        ("Loan principal repaid", -l.loan_principal, -(l.loan_principal + future_principal)),
        ("Financial rules fines", -l.ffp_fines, -l.ffp_fines),
        ("Tax", -l.tax, -l.tax),
    ];
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    let so_far: i64 = rows.iter().map(|r| r.1).sum();
    let full: i64 = rows.iter().map(|r| r.2).sum();
    Projection { weeks_done, weeks_left, rows, balance, end_balance: balance + (full - so_far) }
}

// ------------------------------------------------------------ budgets

pub fn shift_budget(world: &mut World, career: &mut Career, to_wages: bool, amount: i64) -> Result<String, String> {
    if !(career.seat.trades() || career.seat.owner) || career.sacked {
        return Err("Whoever runs the club's transfers moves money between the budgets.".into());
    }
    if amount <= 0 {
        return Err("Enter an amount to move.".into());
    }
    let avail_tb = market::available_transfer_budget(world, career, career.club_id);
    let avail_wage = market::available_wage_room(world, career, career.club_id);
    let c = world.clubs.iter_mut().find(|c| c.id == career.club_id).ok_or("No club.")?;
    if to_wages {
        // `amount` of transfer budget becomes weekly wage budget.
        if amount > avail_tb {
            return Err(format!("Only {} of the transfer budget is unspent.", market::money(avail_tb.max(0))));
        }
        let weekly = amount / WAGE_TO_TRANSFER();
        if weekly <= 0 {
            return Err(format!("Move at least {}.", market::money(WAGE_TO_TRANSFER())));
        }
        c.finances.transfer_budget -= weekly * WAGE_TO_TRANSFER();
        c.finances.wage_budget_weekly += weekly;
        Ok(format!("{} of transfer budget is now {} a week of wage budget.", market::money(weekly * WAGE_TO_TRANSFER()), market::money(weekly)))
    } else {
        // `amount` a week of spare wage budget becomes transfer budget.
        if amount > avail_wage {
            return Err(format!("Only {} a week of the wage budget is unspent.", market::money(avail_wage.max(0))));
        }
        c.finances.wage_budget_weekly -= amount;
        c.finances.transfer_budget += amount * WAGE_TO_TRANSFER();
        Ok(format!("{} a week of wage budget is now {} of transfer budget.", market::money(amount), market::money(amount * WAGE_TO_TRANSFER())))
    }
}

// ------------------------------------------------------------ naming rights

fn naming_yearly_for(world: &World, club: Id) -> i64 {
    let t = tier_of(world, club);
    let cap = world.club(club).and_then(|c| world.stadium(c.stadium_id)).map(|s| i64::from(s.capacity)).unwrap_or(5_000);
    let per_seat = [45, 18, 8, 4, 2][t];
    let rep = i64::from(world.club(club).map(|c| c.reputation).unwrap_or(40));
    let factor = world.club(club).map(|c| crate::career::economy::commercial_factor(world, c)).unwrap_or(1.0);
    market::round_fee((cap * per_seat * (50 + rep) / 100) as f64 * factor).max(1_000)
}

fn pick_naming_sponsor(world: &World, career: &Career, club: Id, salt: &str) -> String {
    let tier = world.club(club).map(|c| c.tier).unwrap_or(4);
    let shirt_sponsor = crate::career::commercial::sponsor_of(world, career, club, crate::career::commercial::Slot::ShirtFront, career.date);
    let fallback;
    let sponsors: &[crate::career::commercial::Sponsor] = if career.commercial.sponsors.is_empty() {
        fallback = crate::career::brands::catalogue();
        &fallback
    } else {
        &career.commercial.sponsors
    };
    let mut pool: Vec<&str> = sponsors
        .iter()
        .filter(|s| !s.deleted && s.industry != "Sportswear" && Some(s.id) != shirt_sponsor)
        .filter(|s| match s.size {
            crate::career::commercial::SponsorSize::Global => tier <= 1,
            crate::career::commercial::SponsorSize::National => tier <= 2,
            crate::career::commercial::SponsorSize::Regional => (1..=4).contains(&tier),
            crate::career::commercial::SponsorSize::Local => tier >= 2,
        })
        .map(|s| s.name.as_str())
        .collect();
    if !pool.is_empty() {
        pool.sort();
        let k = (hash_str(&format!("{}-{salt}-{club}-{}", career.seed, career.season.year)) % pool.len() as u64) as usize;
        return pool[k].to_string();
    }
    let k = (hash_str(&format!("naming-{club}-{}", career.season.year)) % SPONSORS.len() as u64) as usize;
    SPONSORS[k].to_string()
}

fn naming_offer(world: &World, career: &Career) -> (String, i64) {
    let club = career.club_id;
    let yearly = naming_yearly_for(world, club);
    let sponsor = pick_naming_sponsor(world, career, club, "user-naming-brand");
    (sponsor, yearly)
}

fn ai_naming_sponsor(world: &World, career: &Career, club: Id) -> String {
    pick_naming_sponsor(world, career, club, "ai-naming-brand")
}

/// Signs a stadium naming-rights contract for an AI-controlled club: renames
/// the stadium, pays year one, applies supporter sentiment backlash, removes
/// any overlapping `commercial::Slot::StadiumNaming` deal, and posts news for
/// notable clubs.
pub fn sell_ai_naming(world: &mut World, career: &mut Career, club: Id, years: i32) -> Option<Naming> {
    if career.extra.clubhouse.ai_naming.contains_key(&club) {
        return None;
    }
    crate::career::commercial::ensure_companies(career);
    let years = years.clamp(3, 10);
    let sid = world.club(club).map(|c| c.stadium_id)?;
    let old = world.stadiums.iter().find(|s| s.id == sid).map(|s| s.name.clone())?;
    let sponsor = ai_naming_sponsor(world, career, club);
    let yearly = naming_yearly_for(world, club);
    let new_name = format!("{sponsor} Stadium");
    if let Some(s) = world.stadiums.iter_mut().find(|s| s.id == sid) {
        s.name = new_name.clone();
    }
    let (cname, tier, comp) = if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance += yearly;
        let f = &mut c.record.supporters.culture;
        f.sentiment = (i32::from(f.sentiment) - 15 - i32::from(f.hardcore_pct) / 4).clamp(-100, 100) as i8;
        (c.name.clone(), c.tier, c.competition_id)
    } else {
        return None;
    };
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.sponsorship += yearly;
    }
    crate::career::commercial::remove_ai_naming_slot(career, club);
    let naming = Naming { sponsor: sponsor.clone(), old_name: old.clone(), yearly, until: career.season.year + years };
    career.extra.clubhouse.ai_naming.insert(club, naming.clone());
    crate::career::supporters::remember(
        career,
        club,
        crate::career::supporters::TerraceKind::NamingRights,
        format!("Sold naming rights of {old} to {sponsor}"),
        -6,
        8,
        None,
    );
    let user_comp = world.club(career.club_id).map(|c| c.competition_id);
    let same_league = Some(comp) == user_comp;
    if same_league || tier <= 2 {
        news::statement(
            career,
            news::Category::Club,
            club,
            format!("{old} renamed the {new_name}"),
            format!(
                "{cname} have sold the naming rights of {old} to {sponsor} in a {years}-year deal worth {} a year.",
                market::money(yearly)
            ),
            if same_league { 4 } else { 3 },
        );
    }
    Some(naming)
}

fn tick_ai_naming(world: &mut World, career: &mut Career) {
    let today = career.date;
    if today.day != 1 {
        return;
    }
    let user = (career.seat.at_club() && !career.sacked).then_some(career.club_id);
    let club_ids: Vec<Id> = world.clubs.iter().map(|c| c.id).filter(|&id| Some(id) != user).collect();
    let mut signed_this_month = 0usize;
    for club in club_ids {
        if signed_this_month >= 2 {
            break;
        }
        if career.extra.clubhouse.ai_naming.contains_key(&club) {
            continue;
        }
        if club_takeover_freeze(career, club).is_some() {
            continue;
        }
        let Some(c) = world.club(club) else { continue };
        let Some(st) = world.stadium(c.stadium_id) else { continue };
        let tier = c.tier;
        let balance = c.finances.balance;
        let hardcore = c.record.supporters.culture.hardcore_pct;
        let opened = st.opened;
        let owner_ambition = world.owner(c.owner_id).map(|o| o.personality.ambition).unwrap_or(50);
        let embargoed = super::fairplay::club_embargo(career, club).is_some();

        // Monthly probability of an AI board monetising stadium naming rights.
        let mut p: f64 = match tier {
            1 => 0.008,
            2 => 0.005,
            3 => 0.003,
            _ => 0.0015,
        };
        if balance < 0 || embargoed {
            p *= 2.5;
        }
        if owner_ambition >= 68 {
            p *= 1.4;
        }
        if opened >= 1995 {
            p *= 1.5;
        } else if opened > 0 && opened < 1950 {
            p *= 0.2;
        }
        if hardcore >= 65 {
            p *= 0.55;
        }
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("ai-naming-roll-{club}-{today}")));
        if rng.chance(p.min(0.06)) {
            let years = *rng.pick(&[3, 5, 8]);
            if sell_ai_naming(world, career, club, years).is_some() {
                signed_this_month += 1;
            }
        }
    }
}

pub fn sell_naming(world: &mut World, career: &mut Career, years: i64) -> Result<String, String> {
    if !career.seat.owner && !career.seat.director || career.sacked {
        return Err("The owner or the director of football signs commercial deals of this size.".into());
    }
    if career.extra.clubhouse.naming.is_some() {
        return Err("The stadium's name is already sold.".into());
    }
    crate::career::commercial::ensure_companies(career);
    let years = years.clamp(3, 10) as i32;
    let (sponsor, yearly) = naming_offer(world, career);
    let club = career.club_id;
    let sid = world.club(club).map(|c| c.stadium_id).ok_or("No club.")?;
    let old = world.stadiums.iter().find(|s| s.id == sid).map(|s| s.name.clone()).ok_or("The club has no stadium.")?;
    let new_name = format!("{sponsor} Stadium");
    if let Some(s) = world.stadiums.iter_mut().find(|s| s.id == sid) {
        s.name = new_name.clone();
    }
    // The first year is paid on signing.
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance += yearly;
        // Traditional supporters do not like it.
        let f = &mut c.record.supporters.culture;
        f.sentiment = (i32::from(f.sentiment) - 15 - i32::from(f.hardcore_pct) / 4).clamp(-100, 100) as i8;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.sponsorship += yearly;
    }
    career.extra.clubhouse.naming = Some(Naming { sponsor: sponsor.clone(), old_name: old.clone(), yearly, until: career.season.year + years });
    career.extra.clubhouse.naming_club = club;
    crate::career::commercial::remove_user_naming_slot(career);
    crate::career::supporters::remember(
        career,
        club,
        crate::career::supporters::TerraceKind::NamingRights,
        format!("Sold naming rights of {old} to {sponsor}"),
        -6,
        8,
        None,
    );
    news::club_story(
        world,
        career,
        news::Category::Club,
        &format!("{old} renamed the {new_name}"),
        &format!("The club has sold the naming rights to its ground to {sponsor} for {years} years. Not every supporter is pleased."),
        55,
    );
    Ok(format!("{old} is now the {new_name}: {} a year for {years} years. The supporters are not all pleased.", market::money(yearly)))
}

// ------------------------------------------------------------ affiliates

const FEEDER_TERMS: &str = "Loans and first option on young players";

pub(crate) fn is_rival(world: &World, a: Id, b: Id) -> bool {
    world.club(a).is_some_and(|c| c.rival_ids.contains(&b)) || world.club(b).is_some_and(|c| c.rival_ids.contains(&a))
}

fn can_manage_affiliates(career: &Career) -> bool {
    career.seat.at_club() && career.seat.person.is_none() && !career.sacked
}

fn owner_covers_club(world: &mut World, career: &mut Career, club: Id, amount: i64) -> bool {
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    if balance >= amount {
        return true;
    }
    let need = amount - balance.max(0);
    let owner_id = world.club(club).map(|c| c.owner_id);
    let Some(o) = world.owners.iter_mut().find(|o| Some(o.id) == owner_id) else { return false };
    if o.wealth < need {
        return false;
    }
    o.wealth -= need;
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance += need;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.owner_funding += need;
    }
    true
}

fn reciprocal_kind(kind: AffiliationKind) -> AffiliationKind {
    match kind {
        AffiliationKind::Feeder => AffiliationKind::Parent,
        AffiliationKind::Parent => AffiliationKind::Feeder,
        AffiliationKind::Partner => AffiliationKind::Partner,
        AffiliationKind::Affiliate => AffiliationKind::Affiliate,
        AffiliationKind::Reserve => AffiliationKind::Reserve,
        AffiliationKind::Sister => AffiliationKind::Sister,
    }
}

fn is_reserve_terms(terms: &str) -> bool {
    let t = terms.trim().to_ascii_lowercase();
    t.contains("reserve") || t.contains("b team") || t.contains("b-team") || t.contains("second team") || t.contains("development squad")
}

/// Keeps `Club.record.heritage.affiliations` in sync on both sides when a
/// career affiliation or scouting partnership is agreed.
pub(crate) fn sync_heritage_link(world: &mut World, parent: Id, other: Id, kind: AffiliationKind, since_year: i32, terms: &str) {
    if parent == other {
        return;
    }
    let recip = reciprocal_kind(kind);
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == parent) {
        if !c.record.heritage.affiliations.iter().any(|a| a.club_id == other && a.kind == kind) {
            c.record.heritage.affiliations.push(Affiliation {
                club_id: other,
                kind,
                since: Some(since_year),
                terms: terms.into(),
            });
        }
    }
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == other) {
        if !c.record.heritage.affiliations.iter().any(|a| a.club_id == parent && a.kind == recip) {
            c.record.heritage.affiliations.push(Affiliation {
                club_id: parent,
                kind: recip,
                since: Some(since_year),
                terms: terms.into(),
            });
        }
    }
}

/// Removes a voluntary career affiliation / partnership from both clubs'
/// `Club.record.heritage.affiliations`, never disturbing reserve/B-team links.
pub(crate) fn remove_heritage_link(world: &mut World, parent: Id, other: Id, kind: AffiliationKind) {
    let recip = reciprocal_kind(kind);
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == parent) {
        c.record.heritage.affiliations.retain(|a| !(a.club_id == other && a.kind == kind));
    }
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == other) {
        c.record
            .heritage
            .affiliations
            .retain(|a| !(a.club_id == parent && a.kind == recip && !(recip == AffiliationKind::Parent && is_reserve_terms(&a.terms))));
    }
}

fn valid_feeder_pair(world: &World, parent: Id, other: Id) -> bool {
    let (Some(me), Some(c)) = (world.club(parent), world.club(other)) else { return false };
    me.id != c.id
        && c.nation == me.nation
        && c.tier > me.tier
        && c.tier <= me.tier + 3
        && !world.is_reserve_club(me.id)
        && !world.is_reserve_club(c.id)
        && !is_rival(world, me.id, c.id)
}

/// Imports pre-existing world/database `heritage.affiliations` into career
/// `clubhouse.affiliates` / `ai_affiliates` and `scouting.partners` /
/// `ai_partners` once per career (idempotent for new careers and legacy saves).
pub(crate) fn seed_affiliates_from_heritage(world: &World, career: &mut Career) {
    if career.extra.clubhouse.affiliates_seeded {
        return;
    }
    career.extra.clubhouse.affiliates_seeded = true;
    let user_club = can_manage_affiliates(career).then_some(career.club_id);
    if career.extra.clubhouse.affiliates_club == 0 && !career.extra.clubhouse.affiliates.is_empty() {
        career.extra.clubhouse.affiliates_club = career.club_id;
    }
    let season_year = career.season.year;
    for c in &world.clubs {
        for a in &c.record.heritage.affiliations {
            match a.kind {
                AffiliationKind::Feeder if valid_feeder_pair(world, c.id, a.club_id) => {
                    let aff = Affiliate {
                        club: a.club_id,
                        since: Date::new(a.since.unwrap_or(season_year), 7, 1),
                        yearly: affiliate_fee(world, a.club_id),
                        clauses: AffiliateClauses::default(),
                        friendly_year: 0,
                    };
                    if Some(c.id) == user_club {
                        if !career.extra.clubhouse.affiliates.iter().any(|x| x.club == aff.club) && career.extra.clubhouse.affiliates.len() < 2 {
                            career.extra.clubhouse.affiliates.push(aff);
                            career.extra.clubhouse.affiliates_club = c.id;
                        }
                    } else {
                        let list = career.extra.clubhouse.ai_affiliates.entry(c.id).or_default();
                        if !list.iter().any(|x| x.club == aff.club) && list.len() < 2 {
                            list.push(aff);
                        }
                    }
                }
                AffiliationKind::Partner
                    if c.id != a.club_id
                        && !world.is_reserve_club(c.id)
                        && !world.is_reserve_club(a.club_id)
                        && !is_rival(world, c.id, a.club_id)
                        && world.club(a.club_id).is_some_and(|o| o.reputation <= c.reputation && (o.nation != c.nation || o.tier > c.tier)) =>
                {
                    let partner = crate::career::scouting::Partner {
                        club: a.club_id,
                        since: Date::new(a.since.unwrap_or(season_year), 7, 1),
                        paid: season_year,
                    };
                    if Some(c.id) == user_club {
                        if !career.scouting.partners.iter().any(|p| p.club == partner.club) {
                            career.scouting.partners.push(partner);
                        }
                    } else {
                        let list = career.extra.clubhouse.ai_partners.entry(c.id).or_default();
                        if !list.iter().any(|p| p.club == partner.club) {
                            list.push(partner);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn affiliate_fee(world: &World, club: Id) -> i64 {
    let base = [60_000, 25_000, 10_000, 5_000, 2_000][tier_of(world, club)] as f64;
    let factor = world.club(club).map(|c| crate::career::economy::commercial_factor(world, c)).unwrap_or(1.0);
    market::round_fee(base * factor).max(1_000)
}

/// Training facilities level (0..=5) for any club (career or AI).
pub fn training_level_of(world: &World, career: &Career, club: Id) -> u8 {
    use crate::career::facilities::{self, Kind};
    if club == career.club_id && career.facilities.club_id == club {
        if let Some(f) = career.facilities.items.get(&Kind::Pitch) {
            return f.level;
        }
    }
    if let Some(ai) = career.facilities.ai_clubs.get(&club) {
        if let Some(f) = ai.items.get(&Kind::Pitch) {
            return f.level;
        }
    }
    let tier = world.club(club).map(|c| c.tier).unwrap_or(4);
    facilities::tier_level(Kind::Pitch, tier)
}

/// Average ability of a club's top 16 senior/squad players.
fn squad_avg_ability(world: &World, club: Id) -> i32 {
    let mut ab: Vec<i32> = world.squad(club).map(|p| i32::from(p.ability)).collect();
    if ab.is_empty() {
        let tier = world.club(club).map(|c| c.tier).unwrap_or(4);
        return match tier {
            1 => 74,
            2 => 66,
            3 => 59,
            4 => 53,
            _ => 47,
        };
    }
    ab.sort_by(|a, b| b.cmp(a));
    let n = ab.len().min(16);
    ab[..n].iter().sum::<i32>() / n as i32
}

/// Evaluates how willing a player at `from` is to go on loan to `to`.
pub fn loan_willingness(world: &World, from: Id, to: Id, player: &Player) -> LoanWillingness {
    let target_avg = squad_avg_ability(world, to);
    let gap = i32::from(player.ability) - target_avg;
    let mut parent_squad: Vec<(u8, Id)> = world.squad(from).filter(|p| p.loan.is_none()).map(|p| (p.ability, p.id)).collect();
    parent_squad.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let in_parent_core = parent_squad.iter().take(14).any(|(_, id)| *id == player.id);
    let ambition = player.hidden.personality.ambition;

    if gap >= 18 || (in_parent_core && player.squad == SquadRole::Senior && gap >= 12) || (in_parent_core && gap >= 10 && ambition >= 75) {
        LoanWillingness::Refuses
    } else if gap >= 7 {
        LoanWillingness::Reluctant
    } else if gap >= -6 {
        LoanWillingness::Keen
    } else {
        LoanWillingness::Willing
    }
}

/// Active Senior Affiliates (parent clubs) of `club`, derived from the unified
/// `ai_affiliates` map (and user `affiliates` if checking an AI club).
pub fn senior_affiliates_of(career: &Career, club: Id) -> Vec<(Id, Affiliate)> {
    let mut out = Vec::new();
    for (&parent, links) in &career.extra.clubhouse.ai_affiliates {
        if parent == club {
            continue;
        }
        if let Some(a) = links.iter().find(|a| a.club == club) {
            out.push((parent, a.clone()));
        }
    }
    if career.club_id != club && career.extra.clubhouse.affiliates_club == career.club_id {
        if let Some(a) = career.extra.clubhouse.affiliates.iter().find(|a| a.club == club) {
            out.push((career.club_id, a.clone()));
        }
    }
    out
}

/// Whether `club` currently has an active first-option clause on `seller`
/// (either via a domestic Feeder affiliate or a Scouting partner club).
pub fn has_first_option_on(career: &Career, club: Id, seller: Id) -> bool {
    if club == career.club_id && can_manage_affiliates(career) {
        if career.extra.clubhouse.affiliates.iter().any(|a| a.club == seller && a.clauses.first_option) {
            return true;
        }
        if career.scouting.partners.iter().any(|p| p.club == seller) {
            return true;
        }
    }
    if career.extra.clubhouse.ai_affiliates.get(&club).is_some_and(|v| v.iter().any(|a| a.club == seller && a.clauses.first_option)) {
        return true;
    }
    career.extra.clubhouse.ai_partners.get(&club).is_some_and(|v| v.iter().any(|p| p.club == seller))
}

/// Whether the current user seat has enough authority / board trust to nominate
/// a specific club directly (otherwise they use the FM board shortlist flow).
pub fn direct_nomination_allowed(career: &Career) -> bool {
    if !can_manage_affiliates(career) {
        return false;
    }
    career.seat.owner
        || career.seat.director
        || career.clubs.get(&career.club_id).map(|c| c.board_confidence).unwrap_or(50.0) >= 75.0
}

/// Independent sister clubs sharing ownership (multi-club network) or an
/// explicit `AffiliationKind::Sister` tie with `club`.
pub fn sister_clubs_of(world: &World, club: Id) -> Vec<Id> {
    let Some(me) = world.club(club) else { return Vec::new() };
    if world.is_reserve_club(club) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for c in &world.clubs {
        if c.id == club || world.is_reserve_club(c.id) || is_rival(world, club, c.id) {
            continue;
        }
        let shared_owner = me.owner_id != 0 && c.owner_id == me.owner_id;
        let explicit_sister = me.record.heritage.affiliations.iter().any(|a| a.club_id == c.id && a.kind == AffiliationKind::Sister)
            || c.record.heritage.affiliations.iter().any(|a| a.club_id == club && a.kind == AffiliationKind::Sister);
        if shared_owner || explicit_sister {
            out.push(c.id);
        }
    }
    out
}

/// Weekly shop/merchandise multiplier from foreign commercial affiliates (1.0 when none, up to 1.20).
pub fn commercial_affiliate_boost(world: &World, career: &Career, club: Id) -> f64 {
    let links: &[Affiliate] = if club == career.club_id && can_manage_affiliates(career) {
        &career.extra.clubhouse.affiliates
    } else if let Some(v) = career.extra.clubhouse.ai_affiliates.get(&club) {
        v.as_slice()
    } else {
        return 1.0;
    };
    let mut bonus = 0.0f64;
    for a in links.iter().filter(|a| a.clauses.commercial_merch) {
        let rep = world.club(a.club).map(|c| f64::from(c.reputation)).unwrap_or(50.0);
        let factor = world.club(a.club).map(|c| crate::career::economy::commercial_factor(world, c)).unwrap_or(1.0);
        bonus += (0.06 + (rep / 100.0) * 0.06 + factor.clamp(0.4, 1.5) * 0.03).clamp(0.08, 0.16);
    }
    (1.0 + bonus).min(1.20)
}

/// Fast commercial affiliate boost for AI weekly commercial calculations without `&World`.
pub fn ai_commercial_affiliate_boost(career: &Career, club: Id) -> f64 {
    let count = career
        .extra
        .clubhouse
        .ai_affiliates
        .get(&club)
        .map(|v| v.iter().filter(|a| a.clauses.commercial_merch).count())
        .unwrap_or(0);
    if count == 0 {
        1.0
    } else {
        (1.0 + 0.10 * count as f64).min(1.20)
    }
}

/// Foreign partner/affiliate/sister nations that may feed 1 prospect into
/// `club`'s annual March 15 youth intake (deduplicated by nation, capped at 2).
pub(crate) fn youth_pipeline_nations(world: &World, career: &Career, club: Id) -> Vec<(String, String)> {
    let Some(me) = world.club(club) else { return Vec::new() };
    let mut out: Vec<(String, String)> = Vec::new();
    let mut push_club = |other_id: Id| {
        if out.len() >= 2 {
            return;
        }
        let Some(other) = world.club(other_id) else { return };
        if other.nation.is_empty() || other.nation == me.nation {
            return;
        }
        if !out.iter().any(|(n, _)| *n == other.nation) {
            out.push((other.nation.clone(), other.name.clone()));
        }
    };
    if club == career.club_id && can_manage_affiliates(career) {
        for p in &career.scouting.partners {
            push_club(p.club);
        }
        for a in &career.extra.clubhouse.affiliates {
            if a.clauses.youth_pipeline {
                push_club(a.club);
            }
        }
    } else {
        if let Some(ps) = career.extra.clubhouse.ai_partners.get(&club) {
            for p in ps {
                push_club(p.club);
            }
        }
        if let Some(affs) = career.extra.clubhouse.ai_affiliates.get(&club) {
            for a in affs {
                if a.clauses.youth_pipeline {
                    push_club(a.club);
                }
            }
        }
    }
    for sid in sister_clubs_of(world, club) {
        push_club(sid);
    }
    out
}

fn is_domestic_feeder(a: &Affiliate) -> bool {
    !a.clauses.work_permit_bridge && !a.clauses.commercial_merch
}

fn domestic_feeder_count(affiliates: &[Affiliate]) -> usize {
    affiliates.iter().filter(|a| is_domestic_feeder(a)).count()
}

fn commercial_affiliate_fee(world: &World, parent: Id, target: Id) -> i64 {
    let parent_tier = tier_of(world, parent);
    let base = [180_000, 90_000, 45_000, 20_000, 10_000][parent_tier] as f64;
    let factor = world.club(target).map(|c| crate::career::economy::commercial_factor(world, c)).unwrap_or(1.0);
    market::round_fee(base * factor.max(0.6)).max(15_000)
}

fn valid_work_permit_bridge(world: &World, parent: Id, other: Id) -> bool {
    let (Some(me), Some(c)) = (world.club(parent), world.club(other)) else { return false };
    if me.id == c.id || c.nation.is_empty() || c.nation == me.nation {
        return false;
    }
    if world.is_reserve_club(me.id) || world.is_reserve_club(c.id) || is_rival(world, me.id, c.id) {
        return false;
    }
    let nat_years = super::registration::naturalisation_years(world, &c.nation);
    if nat_years == 0 {
        return false;
    }
    let has_permits = super::registration::rules(world, c.id).permits;
    !has_permits && c.reputation <= me.reputation.saturating_add(5)
}

fn valid_commercial_partner(world: &World, parent: Id, other: Id) -> bool {
    let (Some(me), Some(c)) = (world.club(parent), world.club(other)) else { return false };
    if me.id == c.id || c.nation.is_empty() || c.nation == me.nation {
        return false;
    }
    if world.is_reserve_club(me.id) || world.is_reserve_club(c.id) || is_rival(world, me.id, c.id) {
        return false;
    }
    c.tier <= 2 && c.reputation >= 45
}

fn suitable(world: &World, career: &Career, other: Id) -> bool {
    valid_feeder_pair(world, career.club_id, other) && !career.extra.clubhouse.affiliates.iter().any(|a| a.club == other)
}

fn suitable_senior(world: &World, career: &Career, parent: Id) -> bool {
    let club = career.club_id;
    valid_feeder_pair(world, parent, club)
        && !senior_affiliates_of(career, club).iter().any(|(p, _)| *p == parent)
        && career.extra.clubhouse.ai_affiliates.get(&parent).map(|v| domestic_feeder_count(v)).unwrap_or(0) < 2
}

/// The best few in each of the divisions below.
fn affiliate_options(world: &World, career: &Career) -> Vec<Id> {
    let mut v: Vec<(u8, std::cmp::Reverse<u8>, std::cmp::Reverse<u8>, Id)> = world
        .clubs
        .iter()
        .filter(|c| suitable(world, career, c.id))
        .map(|c| (c.tier, std::cmp::Reverse(training_level_of(world, career, c.id)), std::cmp::Reverse(c.reputation), c.id))
        .collect();
    v.sort();
    let mut out = Vec::new();
    let mut per: std::collections::BTreeMap<u8, usize> = Default::default();
    for (tier, _, _, id) in v {
        let n = per.entry(tier).or_default();
        if *n < 5 {
            *n += 1;
            out.push(id);
        }
    }
    out
}

fn build_search_shortlist(world: &World, career: &Career, purpose: AffiliatePurpose) -> Vec<AffiliateCandidate> {
    let club = career.club_id;
    match purpose {
        AffiliatePurpose::DomesticLoans => {
            let mut pool: Vec<(u8, u8, u8, Id)> = world
                .clubs
                .iter()
                .filter(|c| suitable(world, career, c.id))
                .map(|c| {
                    let tr = training_level_of(world, career, c.id);
                    (tr, c.reputation, 10u8.saturating_sub(c.tier), c.id)
                })
                .collect();
            pool.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.3.cmp(&b.3)));
            pool.into_iter()
                .take(4)
                .map(|(tr, _, _, id)| {
                    let avg = squad_avg_ability(world, id);
                    AffiliateCandidate {
                        club: id,
                        yearly: affiliate_fee(world, id),
                        training_level: tr,
                        fit_note: format!(
                            "Loans, first option & friendly · {} training · avg squad {avg}",
                            crate::career::facilities::level_name(tr)
                        ),
                    }
                })
                .collect()
        }
        AffiliatePurpose::SeniorAffiliate => {
            let mut pool: Vec<(u8, u8, Id)> = world
                .clubs
                .iter()
                .filter(|c| suitable_senior(world, career, c.id))
                .map(|c| (c.reputation, training_level_of(world, career, c.id), c.id))
                .collect();
            pool.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
            let yearly = affiliate_fee(world, club);
            pool.into_iter()
                .take(4)
                .map(|(_, tr, id)| {
                    let youths = parent_loan_candidates(world, career, id).len();
                    AffiliateCandidate {
                        club: id,
                        yearly,
                        training_level: tr,
                        fit_note: format!("Pays you {}/yr · ~{youths} U23s available on free loan · home friendly", market::money(yearly)),
                    }
                })
                .collect()
        }
        AffiliatePurpose::ScoutingYouth => {
            let price = crate::career::scouting::network::partner_price(world, career);
            let me_nation = world.club(club).map(|c| c.nation.as_str()).unwrap_or("");
            let mut pool = crate::career::scouting::network::partner_candidates(world, career);
            // Prefer foreign markets slightly so scouting partners broaden international reach.
            pool.sort_by_key(|(id, _, _, tier)| {
                let c = world.club(*id);
                let foreign_bonus = if c.is_some_and(|x| x.nation != me_nation) { 0u8 } else { 1u8 };
                let rep = c.map(|x| x.reputation).unwrap_or(0);
                (foreign_bonus, std::cmp::Reverse(rep), *tier, *id)
            });
            pool.into_iter()
                .take(4)
                .map(|(id, _, nation, _)| {
                    let tr = training_level_of(world, career, id);
                    AffiliateCandidate {
                        club: id,
                        yearly: price,
                        training_level: tr,
                        fit_note: format!("Scouting knowledge in {nation} · first option, youth intake & reports"),
                    }
                })
                .collect()
        }
        AffiliatePurpose::WorkPermit => {
            let mut pool: Vec<(u8, std::cmp::Reverse<u8>, std::cmp::Reverse<u8>, Id)> = world
                .clubs
                .iter()
                .filter(|c| valid_work_permit_bridge(world, club, c.id) && !career.extra.clubhouse.affiliates.iter().any(|a| a.club == c.id))
                .map(|c| {
                    let yrs = super::registration::naturalisation_years(world, &c.nation);
                    let tr = training_level_of(world, career, c.id);
                    (yrs, std::cmp::Reverse(tr), std::cmp::Reverse(c.reputation), c.id)
                })
                .collect();
            pool.sort();
            pool.into_iter()
                .take(4)
                .map(|(yrs, std::cmp::Reverse(tr), _, id)| {
                    let nation = world.club(id).map(|c| world.nation_name(&c.nation)).unwrap_or_default();
                    AffiliateCandidate {
                        club: id,
                        yearly: affiliate_fee(world, id),
                        training_level: tr,
                        fit_note: format!("Work-permit bridge ({nation}) · {yrs}-yr citizenship · {} training", crate::career::facilities::level_name(tr)),
                    }
                })
                .collect()
        }
        AffiliatePurpose::Commercial => {
            let mut pool: Vec<(i64, u8, Id)> = world
                .clubs
                .iter()
                .filter(|c| valid_commercial_partner(world, club, c.id) && !career.extra.clubhouse.affiliates.iter().any(|a| a.club == c.id))
                .map(|c| {
                    let score = (f64::from(c.reputation) * crate::career::economy::commercial_factor(world, c) * 100.0) as i64;
                    (score, training_level_of(world, career, c.id), c.id)
                })
                .collect();
            pool.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.cmp(&b.2)));
            pool.into_iter()
                .take(4)
                .map(|(_, tr, id)| {
                    let nation = world.club(id).map(|c| world.nation_name(&c.nation)).unwrap_or_default();
                    let fee = commercial_affiliate_fee(world, club, id);
                    AffiliateCandidate {
                        club: id,
                        yearly: fee,
                        training_level: tr,
                        fit_note: format!("Merchandising & brand boost in {nation} · lifts weekly shop income +8–15%"),
                    }
                })
                .collect()
        }
    }
}

/// FM-style board request: ask the board to search for an affiliated club for a
/// specific purpose (`DomesticLoans`, `SeniorAffiliate`, `ScoutingYouth`, `WorkPermit`, or `Commercial`).
pub fn request_affiliate_search(world: &World, career: &mut Career, purpose: AffiliatePurpose) -> Result<String, String> {
    if !can_manage_affiliates(career) {
        return Err("Only someone running the club can request an affiliation.".into());
    }
    if takeover_freeze(career).is_some() {
        return Err("Club partnerships are frozen while takeover talks are underway.".into());
    }
    seed_affiliates_from_heritage(world, career);
    let club = career.club_id;
    if world.is_reserve_club(club) {
        return Err("Reserve and B-teams cannot establish independent club affiliations.".into());
    }
    if career.extra.clubhouse.affiliate_search.is_some() {
        return Err("The board is already looking into an affiliate club request.".into());
    }
    let today = career.date;
    let check_afford = |min_fee: i64| -> bool {
        let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
        if career.seat.owner {
            balance >= min_fee
                || world
                    .club(club)
                    .and_then(|c| world.owner(c.owner_id))
                    .is_some_and(|o| o.wealth >= min_fee - balance.max(0))
        } else {
            balance >= min_fee
        }
    };
    match purpose {
        AffiliatePurpose::DomesticLoans => {
            if domestic_feeder_count(&career.extra.clubhouse.affiliates) >= 2 {
                return Err("The club already has two domestic loan affiliates.".into());
            }
            let cands = build_search_shortlist(world, career, purpose);
            let Some(min_fee) = cands.iter().map(|x| x.yearly).min() else {
                return Err("There are no suitable lower-division clubs available to affiliate with.".into());
            };
            if !check_afford(min_fee) {
                return Err(format!("The club cannot afford the annual fee (at least {}) for a loan affiliate.", market::money(min_fee)));
            }
        }
        AffiliatePurpose::SeniorAffiliate => {
            if !senior_affiliates_of(career, club).is_empty() {
                return Err("The club already has a senior affiliate.".into());
            }
            if world.club(club).map(|c| c.tier).unwrap_or(1) <= 1 {
                return Err("Top-division clubs cannot link with a higher domestic senior affiliate.".into());
            }
            if build_search_shortlist(world, career, purpose).is_empty() {
                return Err("No suitable higher-division clubs are open to taking on a junior affiliate right now.".into());
            }
        }
        AffiliatePurpose::ScoutingYouth => {
            if career.scouting.partners.len() >= crate::career::scouting::tune::club::MAX_PARTNERS() {
                return Err("The club already has the maximum number of scouting partner clubs.".into());
            }
            let price = crate::career::scouting::network::partner_price(world, career);
            crate::career::scouting::network::afford(career, price, "A scouting partnership")?;
            if build_search_shortlist(world, career, purpose).is_empty() {
                return Err("No suitable scouting partner clubs are available right now.".into());
            }
        }
        AffiliatePurpose::WorkPermit => {
            if career.extra.clubhouse.affiliates.iter().any(|a| a.clauses.work_permit_bridge) {
                return Err("The club already has a work-permit bridge affiliate.".into());
            }
            let cands = build_search_shortlist(world, career, purpose);
            let Some(min_fee) = cands.iter().map(|x| x.yearly).min() else {
                return Err("No suitable foreign clubs without work-permit barriers are available right now.".into());
            };
            if !check_afford(min_fee) {
                return Err(format!("The club cannot afford the annual fee (at least {}) for a work-permit bridge affiliate.", market::money(min_fee)));
            }
        }
        AffiliatePurpose::Commercial => {
            if career.extra.clubhouse.affiliates.iter().any(|a| a.clauses.commercial_merch) {
                return Err("The club already has a commercial & merchandising affiliate.".into());
            }
            if world.club(club).map(|c| c.tier).unwrap_or(5) > 2 {
                return Err("Commercial overseas partnerships are only viable for top-two-tier clubs.".into());
            }
            let cands = build_search_shortlist(world, career, purpose);
            let Some(min_fee) = cands.iter().map(|x| x.yearly).min() else {
                return Err("No suitable overseas commercial partner clubs are available right now.".into());
            };
            if !check_afford(min_fee) {
                return Err(format!("The club cannot afford the annual fee (at least {}) for a commercial affiliate.", market::money(min_fee)));
            }
        }
    }

    if !career.seat.owner {
        if career.extra.clubhouse.affiliate_asked.is_some_and(|d| d.days_until(today) < 90) {
            return Err("The board has dealt with an affiliation request recently. Ask again in a few months.".into());
        }
        career.extra.clubhouse.affiliate_asked = Some(today);
        career.extra.clubhouse.affiliates_club = club;
        let conf = career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(50.0);
        let youth_vision = career.extra.clubhouse.vision.iter().any(|a| matches!(a, Aim::Youth | Aim::SignYoung));
        let threshold = match purpose {
            AffiliatePurpose::SeniorAffiliate => 30.0,
            AffiliatePurpose::Commercial => 48.0,
            _ if youth_vision => 32.0,
            _ => 42.0,
        };
        if conf < threshold {
            return Err("The board has turned the request down: it wants to see stronger results before pursuing a new club partnership.".into());
        }
    }

    let ready_on = today.add_days(14);
    career.extra.clubhouse.affiliate_search = Some(AffiliateSearch {
        purpose,
        requested: today,
        ready_on,
        candidates: Vec::new(),
        done: false,
    });
    career.extra.clubhouse.affiliates_club = club;
    Ok(format!(
        "The board has agreed to look for a {}. Expect a shortlist of recommendations around {ready_on}.",
        purpose.label().to_ascii_lowercase()
    ))
}

/// Daily tick for an active board affiliate search: populates the shortlist on `ready_on`.
fn tick_affiliate_search(world: &World, career: &mut Career) {
    if !can_manage_affiliates(career) {
        return;
    }
    let today = career.date;
    let Some(search) = career.extra.clubhouse.affiliate_search.as_ref() else { return };
    if search.done || today < search.ready_on {
        return;
    }
    let purpose = search.purpose;
    let candidates = build_search_shortlist(world, career, purpose);
    if candidates.is_empty() {
        career.extra.clubhouse.affiliate_search = None;
        career.message(
            "Board",
            "No affiliate clubs found",
            format!(
                "We sounded out clubs for a {} partnership, but none were suitable right now. You can ask again later.",
                purpose.label().to_ascii_lowercase()
            ),
        );
        return;
    }
    let names: Vec<String> = candidates.iter().filter_map(|c| world.club(c.club).map(|x| x.name.clone())).collect();
    if let Some(s) = career.extra.clubhouse.affiliate_search.as_mut() {
        s.candidates = candidates;
        s.done = true;
    }
    career.message(
        "Board",
        "Affiliate shortlist ready",
        format!(
            "The board has returned with {} options ({}): review them and choose your preferred partner on the Club business > Affiliates screen.",
            purpose.label().to_ascii_lowercase(),
            names.join(", ")
        ),
    );
}

pub fn cancel_affiliate_search(career: &mut Career) -> Result<String, String> {
    if !can_manage_affiliates(career) {
        return Err("Only someone running the club can cancel an affiliation search.".into());
    }
    if career.extra.clubhouse.affiliate_search.take().is_none() {
        return Err("There is no active affiliate search to cancel.".into());
    }
    Ok("The board's affiliate search has been cancelled.".into())
}

/// Picks a club from the board's completed shortlist and finalises the partnership.
pub fn pick_search_candidate(world: &mut World, career: &mut Career, target: Id) -> Result<String, String> {
    if !can_manage_affiliates(career) {
        return Err("Only someone running the club can confirm an affiliation.".into());
    }
    if takeover_freeze(career).is_some() {
        return Err("Club partnerships are frozen while takeover talks are underway.".into());
    }
    let Some(search) = career.extra.clubhouse.affiliate_search.clone() else {
        return Err("There is no active affiliate shortlist.".into());
    };
    if !search.done {
        return Err(format!("The board's shortlist will be ready on {}.", search.ready_on));
    }
    let Some(cand) = search.candidates.iter().find(|c| c.club == target).cloned() else {
        return Err("That club is not on the board's shortlist.".into());
    };
    let club = career.club_id;
    let today = career.date;
    let target_name = world.club(target).map(|c| c.name.clone()).unwrap_or_default();

    let result = match search.purpose {
        AffiliatePurpose::DomesticLoans => finalize_feeder_link(world, career, target, cand.yearly),
        AffiliatePurpose::SeniorAffiliate => {
            if !suitable_senior(world, career, target) {
                return Err(format!("{target_name} are no longer eligible to become your senior affiliate."));
            }
            if !senior_affiliates_of(career, club).is_empty() {
                return Err("The club already has a senior affiliate.".into());
            }
            let yearly = cand.yearly;
            if !world.club(target).is_some_and(|c| c.finances.balance >= yearly) {
                return Err(format!("{target_name} pulled out of talks because they were unwilling to commit {} a year.", market::money(yearly)));
            }
            if let Some(p) = world.clubs.iter_mut().find(|c| c.id == target) {
                p.finances.balance -= yearly;
            }
            if let Some(m) = world.clubs.iter_mut().find(|c| c.id == club) {
                m.finances.balance += yearly;
            }
            if let Some(cs) = career.clubs.get_mut(&target) {
                cs.ledger.fees_and_bonuses += yearly;
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.commercial += yearly;
            }
            let aff = Affiliate {
                club,
                since: today,
                yearly,
                clauses: AffiliateClauses::default(),
                friendly_year: 0,
            };
            career.extra.clubhouse.ai_affiliates.entry(target).or_default().push(aff);
            sync_heritage_link(world, target, club, AffiliationKind::Feeder, today.year, FEEDER_TERMS);
            news::club_story(
                world,
                career,
                news::Category::Club,
                &format!("Senior affiliate agreed with {target_name}"),
                &format!(
                    "The club has agreed to become a junior affiliate of {target_name}, receiving {} a year plus access to free youth loans and a summer friendly.",
                    market::money(yearly)
                ),
                45,
            );
            Ok(format!(
                "{target_name} are now your senior affiliate ({} a year paid to you). You can request 0%-wage youth loans from them and host an annual friendly.",
                market::money(yearly)
            ))
        }
        AffiliatePurpose::ScoutingYouth => crate::career::scouting::network::add_partner(world, career, target),
        AffiliatePurpose::WorkPermit => finalize_special_affiliate(
            world,
            career,
            target,
            cand.yearly,
            AffiliateClauses {
                loans: true,
                first_option: true,
                annual_friendly: false,
                shared_scouting: true,
                recall_anytime: true,
                work_permit_bridge: true,
                commercial_merch: false,
                youth_pipeline: true,
            },
            AffiliationKind::Affiliate,
            "Work-permit residency loans and youth exchange",
        ),
        AffiliatePurpose::Commercial => {
            let res = finalize_special_affiliate(
                world,
                career,
                target,
                cand.yearly,
                AffiliateClauses {
                    loans: false,
                    first_option: false,
                    annual_friendly: true,
                    shared_scouting: true,
                    recall_anytime: false,
                    work_permit_bridge: false,
                    commercial_merch: true,
                    youth_pipeline: false,
                },
                AffiliationKind::Affiliate,
                "Overseas commercial & merchandising partnership",
            );
            if res.is_ok() {
                if let Some(me) = world.clubs.iter_mut().find(|c| c.id == club) {
                    me.record.heritage.brand = me.record.heritage.brand.saturating_add(3).min(100);
                    let extra_k = (me.record.heritage.followers_k / 20).max(5);
                    me.record.heritage.followers_k = me.record.heritage.followers_k.saturating_add(extra_k);
                }
            }
            res
        }
    };
    if result.is_ok() {
        career.extra.clubhouse.affiliate_search = None;
    }
    result
}

fn finalize_special_affiliate(
    world: &mut World,
    career: &mut Career,
    other: Id,
    yearly: i64,
    clauses: AffiliateClauses,
    heritage_kind: AffiliationKind,
    terms: &str,
) -> Result<String, String> {
    let club = career.club_id;
    let today = career.date;
    if career.extra.clubhouse.affiliates.iter().any(|a| a.club == other) {
        return Err("That club is already an affiliated club.".into());
    }
    if clauses.work_permit_bridge && !valid_work_permit_bridge(world, club, other) {
        return Err("That club is no longer eligible as a work-permit bridge affiliate.".into());
    }
    if clauses.commercial_merch && !valid_commercial_partner(world, club, other) {
        return Err("That club is no longer eligible as a commercial affiliate.".into());
    }
    if career.seat.owner {
        if !owner_covers_club(world, career, club, yearly) {
            return Err(format!("The club cannot afford the {} a year the link would cost.", market::money(yearly)));
        }
    } else if !world.club(club).is_some_and(|c| c.finances.balance >= yearly) {
        return Err(format!("The club cannot afford the {} a year the link would cost.", market::money(yearly)));
    }
    let c = world.clubs.iter_mut().find(|c| c.id == club).ok_or("No club.")?;
    c.finances.balance -= yearly;
    if let Some(o) = world.clubs.iter_mut().find(|c| c.id == other) {
        o.finances.balance += yearly;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += yearly;
    }
    if let Some(cs) = career.clubs.get_mut(&other) {
        cs.ledger.commercial += yearly;
    }
    career.extra.clubhouse.affiliates.push(Affiliate {
        club: other,
        since: today,
        yearly,
        clauses,
        friendly_year: 0,
    });
    career.extra.clubhouse.affiliates_club = club;
    sync_heritage_link(world, club, other, heritage_kind, today.year, terms);
    let name = world.club(other).map(|c| c.name.clone()).unwrap_or_default();
    let kind_label = if clauses.work_permit_bridge {
        "work-permit bridge affiliate"
    } else {
        "commercial & merchandising affiliate"
    };
    news::club_story(
        world,
        career,
        news::Category::Club,
        &format!("Link agreed with {name}"),
        &format!("The club has agreed a {kind_label} partnership with {name} ({terms})."),
        42,
    );
    Ok(format!("{name} are now a {kind_label} for {} a year.", market::money(yearly)))
}

/// Shared settlement for agreeing a domestic junior loan feeder link (used by
/// both direct `link()` and `pick_search_candidate()`).
fn finalize_feeder_link(world: &mut World, career: &mut Career, other: Id, yearly: i64) -> Result<String, String> {
    let club = career.club_id;
    let today = career.date;
    if domestic_feeder_count(&career.extra.clubhouse.affiliates) >= 2 {
        return Err("The club already has two domestic loan affiliates.".into());
    }
    if !suitable(world, career, other) {
        return Err("That club is not a suitable affiliate: it must be an independent non-rival club from this country in a lower division.".into());
    }
    if career.seat.owner {
        if !owner_covers_club(world, career, club, yearly) {
            return Err(format!("The club cannot afford the {} a year the link would cost.", market::money(yearly)));
        }
    } else if !world.club(club).is_some_and(|c| c.finances.balance >= yearly) {
        return Err(format!("The club cannot afford the {} a year the link would cost.", market::money(yearly)));
    }
    let c = world.clubs.iter_mut().find(|c| c.id == club).ok_or("No club.")?;
    c.finances.balance -= yearly;
    if let Some(o) = world.clubs.iter_mut().find(|c| c.id == other) {
        o.finances.balance += yearly;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += yearly;
    }
    if let Some(cs) = career.clubs.get_mut(&other) {
        cs.ledger.commercial += yearly;
    }
    career.extra.clubhouse.affiliates.push(Affiliate {
        club: other,
        since: today,
        yearly,
        clauses: AffiliateClauses::default(),
        friendly_year: 0,
    });
    career.extra.clubhouse.affiliates_club = club;
    sync_heritage_link(world, club, other, AffiliationKind::Feeder, today.year, FEEDER_TERMS);
    let name = world.club(other).map(|c| c.name.clone()).unwrap_or_default();
    news::club_story(
        world,
        career,
        news::Category::Club,
        &format!("Link agreed with {name}"),
        &format!("The club has agreed a partnership with {name}, covering youth loans, first option on their players, and an annual friendly."),
        40,
    );
    Ok(format!(
        "{name} are now an affiliated club for {} a year. You can send young players there on loan, hold first option on their players, and arrange an annual friendly.",
        market::money(yearly)
    ))
}

pub fn link(world: &mut World, career: &mut Career, other: Id) -> Result<String, String> {
    if !can_manage_affiliates(career) {
        return Err("Only someone running the club can propose an affiliation.".into());
    }
    if takeover_freeze(career).is_some() {
        return Err("Club partnerships are frozen while takeover talks are underway.".into());
    }
    seed_affiliates_from_heritage(world, career);
    let today = career.date;
    if domestic_feeder_count(&career.extra.clubhouse.affiliates) >= 2 {
        return Err("The club already has two affiliated clubs.".into());
    }
    if !suitable(world, career, other) {
        return Err("That club is not a suitable affiliate: it must be an independent non-rival club from this country in a lower division.".into());
    }
    let yearly = affiliate_fee(world, other);
    let club = career.club_id;
    let can_afford = if career.seat.owner {
        let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
        if balance >= yearly {
            true
        } else {
            let need = yearly - balance.max(0);
            world.club(club).and_then(|c| world.owner(c.owner_id)).is_some_and(|o| o.wealth >= need)
        }
    } else {
        world.club(club).is_some_and(|c| c.finances.balance >= yearly)
    };
    if !can_afford {
        return Err(format!("The club cannot afford the {} a year the link would cost.", market::money(yearly)));
    }
    if !career.seat.owner {
        if career.extra.clubhouse.affiliate_asked.is_some_and(|d| d.days_until(today) < 90) {
            return Err("The board has dealt with this recently. Ask again in a few months.".into());
        }
        career.extra.clubhouse.affiliate_asked = Some(today);
        career.extra.clubhouse.affiliates_club = club;
        // The board weighs the cost against how it sees the manager.
        let conf = career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(50.0);
        if conf < 40.0 {
            return Err("The board has turned the idea down: it wants to see results before spending on a partner club.".into());
        }
    }
    finalize_feeder_link(world, career, other, yearly)
}

pub fn unlink(world: &mut World, career: &mut Career, other: Id) -> Result<String, String> {
    if !can_manage_affiliates(career) {
        return Err("Only someone running the club can end an affiliation.".into());
    }
    if takeover_freeze(career).is_some() {
        return Err("Club partnerships are frozen while takeover talks are underway.".into());
    }
    seed_affiliates_from_heritage(world, career);
    let removed = career.extra.clubhouse.affiliates.iter().find(|a| a.club == other).cloned();
    let Some(removed) = removed else {
        return Err("That club is not an affiliated club.".into());
    };
    career.extra.clubhouse.affiliates.retain(|a| a.club != other);
    career.extra.clubhouse.first_options.retain(|f| f.seller != other);
    let hkind = if removed.clauses.work_permit_bridge || removed.clauses.commercial_merch {
        AffiliationKind::Affiliate
    } else {
        AffiliationKind::Feeder
    };
    remove_heritage_link(world, career.club_id, other, hkind);
    Ok("The link has been ended. Players on loan there stay until their loans finish.".into())
}

/// Ends an active link with one of your Senior Affiliates (from the junior club's side).
pub fn unlink_senior(world: &mut World, career: &mut Career, parent: Id) -> Result<String, String> {
    if !can_manage_affiliates(career) {
        return Err("Only someone running the club can end a senior affiliation.".into());
    }
    if takeover_freeze(career).is_some() {
        return Err("Club partnerships are frozen while takeover talks are underway.".into());
    }
    seed_affiliates_from_heritage(world, career);
    let club = career.club_id;
    let Some(list) = career.extra.clubhouse.ai_affiliates.get_mut(&parent) else {
        return Err("That club is not your senior affiliate.".into());
    };
    let before = list.len();
    list.retain(|a| a.club != club);
    if list.len() == before {
        return Err("That club is not your senior affiliate.".into());
    }
    if list.is_empty() {
        career.extra.clubhouse.ai_affiliates.remove(&parent);
    }
    remove_heritage_link(world, parent, club, AffiliationKind::Feeder);
    let name = world.club(parent).map(|c| c.name.clone()).unwrap_or_default();
    Ok(format!("Ended the senior affiliation with {name}. Existing loans continue until their end date."))
}

/// Eligible U23 surplus players at a Senior Affiliate whom the junior club may
/// request on a 0%-wage loan (sorted by visible ability & age, never `hidden.potential`).
pub fn parent_loan_candidates<'a>(world: &'a World, career: &Career, parent: Id) -> Vec<&'a Player> {
    let today = career.date;
    let mut squad: Vec<&Player> = world.squad(parent).filter(|p| p.loan.is_none()).collect();
    squad.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    // Senior club retains its matchday core (top 18 by ability).
    let core: std::collections::BTreeSet<Id> = squad.iter().take(18).map(|p| p.id).collect();
    let mut out: Vec<&Player> = squad
        .into_iter()
        .filter(|p| {
            !core.contains(&p.id)
                && p.contract.is_some()
                && (17..=23).contains(&world.age(&p.person))
                && !career.intl.is_away(p.id, today)
        })
        .collect();
    out.sort_by(|a, b| b.ability.cmp(&a.ability).then(world.age(&a.person).cmp(&world.age(&b.person))).then(a.id.cmp(&b.id)));
    out.truncate(20);
    out
}

/// Shared execution for an instant affiliate loan from `from` (parent) to `to` (junior).
fn complete_affiliate_loan(world: &mut World, career: &mut Career, player: Id, from: Id, to: Id, recall_anytime: bool) -> Result<String, String> {
    let until = Date::new(career.season.year + 1, 6, 30);
    let today = career.date;
    let p = world
        .players
        .iter_mut()
        .find(|p| p.id == player && p.club_id == Some(from) && p.loan.is_none())
        .ok_or("That player is not available to loan.")?;
    let name = p.person.full_name();
    let prev_squad = p.squad;
    p.club_id = Some(to);
    p.squad = SquadRole::Senior;
    p.loan = Some(Loan {
        parent_id: from,
        until,
        wage_pct: 0,
        option_to_buy: None,
        clauses: LoanClauses {
            recall_from: recall_anytime.then_some(today),
            vs_parent: crate::model::ParentClause::BarredAll,
            original_squad: (prev_squad != SquadRole::Senior).then_some(prev_squad),
            ..Default::default()
        },
    });
    super::loans::started_in(world, career, player, today);
    career.players.entry(player).or_default();
    career.extra.registration.left_out.remove(&player);
    career.extra.registration.ai_left_out.remove(&player);
    career.extra.registration.ai_synced_day = None;
    career.market.loan_listed.remove(&player);
    career.market.listed.remove(&player);
    career.market.head_turned.remove(&player);
    career.market.follow_ups.retain(|f| f.player_id != player);
    let other = world.club(to).map(|c| c.name.clone()).unwrap_or_default();
    let from_name = world.club(from).map(|c| c.name.clone()).unwrap_or_default();
    let move_news = market::News {
        date: today,
        player_id: player,
        player_name: name.clone(),
        from: Some(from),
        to: Some(to),
        kind: market::DealKind::Loan,
        fee: 0,
        text: format!("{name} joins {other} from {from_name} (loan)."),
    };
    career.market.news.push(move_news.clone());
    career.market.history.push(move_news);
    Ok(name)
}

/// Sends a player to an affiliated club (domestic feeder, work-permit bridge) or
/// a sister club until the season ends.
pub fn send(world: &mut World, career: &mut Career, player: Id, to: Id) -> Result<String, String> {
    if !career.seat.trades() || career.seat.person.is_some() || career.sacked {
        return Err("Whoever runs the club's transfers sends players on loan.".into());
    }
    seed_affiliates_from_heritage(world, career);
    let club = career.club_id;
    let aff = career.extra.clubhouse.affiliates.iter().find(|a| a.club == to).cloned();
    let is_sister = sister_clubs_of(world, club).contains(&to);
    if aff.is_none() && !is_sister {
        return Err("That is not an affiliated or sister club.".into());
    }
    if let Some(ref a) = aff {
        if !a.clauses.loans && !is_sister {
            return Err("This affiliation agreement does not include player loans.".into());
        }
    }
    let (Some(me_club), Some(to_club)) = (world.club(club).cloned(), world.club(to).cloned()) else {
        return Err("Club not found.".into());
    };
    let is_wp_bridge = aff.as_ref().is_some_and(|a| a.clauses.work_permit_bridge);
    let recall_anytime = is_sister || aff.as_ref().is_some_and(|a| a.clauses.recall_anytime);
    if is_sister {
        // Multi-club sister loans work across tiers and borders.
    } else if is_wp_bridge {
        if to_club.nation.is_empty() || to_club.nation == me_club.nation {
            return Err("Work-permit bridge loans require an affiliated club in another country.".into());
        }
    } else if to_club.tier <= me_club.tier || to_club.nation != me_club.nation {
        return Err("Players can only be sent to an affiliated club in a lower domestic division.".into());
    }
    let today = career.date;
    if market::window_closes_now(career).is_none() {
        return Err(format!("Loans need the transfer window open; it opens on {}.", market::next_window_opens_now(career)));
    }
    if let Some(embargo_until) = super::fairplay::club_embargo(career, to) {
        return Err(format!("{} are under a transfer embargo until {embargo_until} and cannot take players on loan.", to_club.name));
    }
    if let Some(freeze_until) = club_takeover_freeze(career, to) {
        return Err(format!("{} are under a takeover freeze until {freeze_until} and cannot take players on loan.", to_club.name));
    }
    if world.squad(to).filter(|p| p.squad == SquadRole::Senior).count() >= market::MAX_SENIORS() {
        return Err("Their squad is full.".into());
    }
    if career.intl.is_away(player, today) {
        return Err("He is away on international duty and cannot complete a loan move right now.".into());
    }
    if career.market.deals.iter().any(|d| d.player_id == player && !matches!(d.stage, market::Stage::Done | market::Stage::Collapsed)) {
        return Err("He already has an active transfer or loan negotiation in progress.".into());
    }
    let age = world.player(player).map(|p| world.age(&p.person)).unwrap_or(99);
    {
        let p = world.players.iter().find(|p| p.id == player && p.club_id == Some(club) && p.loan.is_none()).ok_or("He is not yours to loan.")?;
        if p.contract.is_none() {
            return Err("Only contracted players can be sent on loan.".into());
        }
        let non_domestic = is_wp_bridge && !super::registration::domestic(world, p, &me_club.nation);
        let needs_permit_loan = non_domestic
            && (career.extra.registration.appeals.get(&p.id) == Some(&false) || !super::registration::eligible(career, p.id));
        let max_age = if non_domestic { 28 } else { 23 };
        if !(17..=max_age).contains(&age) {
            return Err(if is_wp_bridge {
                "Work-permit bridge loans take contracted players aged 17 to 23 (or up to 28 for foreign players building residency).".into()
            } else {
                "Affiliated clubs take contracted players aged 17 to 23.".into()
            });
        }
        if is_sister && !to_club.nation.is_empty() && to_club.nation != me_club.nation {
            super::registration::permit_check(world, career, to, p)?;
        }
        if !needs_permit_loan && loan_willingness(world, club, to, p) == LoanWillingness::Refuses {
            return Err(format!("{} turned down the loan move to {}: he feels he belongs at a higher level.", p.person.full_name(), to_club.name));
        }
        super::registration::loan_check(world, p, club, to)?;
    }
    let until = Date::new(career.season.year + 1, 6, 30);
    let name = complete_affiliate_loan(world, career, player, club, to, recall_anytime)?;
    let other = to_club.name;
    Ok(format!("{name} joins {other} on loan until {until}. The club keeps paying his wages."))
}

/// Requests a 0%-wage loan of an eligible U23 surplus player from one of your Senior Affiliates.
pub fn request_parent_loan(world: &mut World, career: &mut Career, player: Id, parent: Id) -> Result<String, String> {
    if !career.seat.trades() || career.seat.person.is_some() || career.sacked {
        return Err("Whoever runs the club's transfers requests players on loan.".into());
    }
    seed_affiliates_from_heritage(world, career);
    let club = career.club_id;
    let Some((_, aff)) = senior_affiliates_of(career, club).into_iter().find(|(p, _)| *p == parent) else {
        return Err("That club is not your senior affiliate.".into());
    };
    if !aff.clauses.loans {
        return Err("This senior affiliation does not include loan access.".into());
    }
    let (Some(me_tier), Some(parent_tier)) = (world.club(club).map(|c| c.tier), world.club(parent).map(|c| c.tier)) else {
        return Err("Club not found.".into());
    };
    if me_tier <= parent_tier || world.club(club).map(|c| c.nation.as_str()) != world.club(parent).map(|c| c.nation.as_str()) {
        return Err("Parent loans require your club to be in a lower domestic division than your senior affiliate.".into());
    }
    let today = career.date;
    if market::window_closes_now(career).is_none() {
        return Err(format!("Loans need the transfer window open; it opens on {}.", market::next_window_opens_now(career)));
    }
    if let Some(embargo_until) = super::fairplay::club_embargo(career, club) {
        return Err(format!("Your club is under a transfer embargo until {embargo_until} and cannot bring in loan players."));
    }
    if takeover_freeze(career).is_some() {
        return Err("Incoming loan moves are frozen while takeover talks are underway.".into());
    }
    if world.squad(club).filter(|p| p.squad == SquadRole::Senior).count() >= market::MAX_SENIORS() {
        return Err("Your senior squad is full.".into());
    }
    if career.intl.is_away(player, today) {
        return Err("He is away on international duty and cannot complete a loan move right now.".into());
    }
    if career.market.deals.iter().any(|d| d.player_id == player && !matches!(d.stage, market::Stage::Done | market::Stage::Collapsed)) {
        return Err("He already has an active transfer or loan negotiation in progress.".into());
    }
    let eligible_ids: Vec<Id> = parent_loan_candidates(world, career, parent).into_iter().map(|p| p.id).collect();
    if !eligible_ids.contains(&player) {
        let pname = world.club(parent).map(|c| c.name.clone()).unwrap_or_default();
        return Err(format!("{pname} are not willing to loan that player out right now."));
    }
    {
        let p = world.players.iter().find(|p| p.id == player && p.club_id == Some(parent) && p.loan.is_none()).ok_or("Player not available.")?;
        if loan_willingness(world, parent, club, p) == LoanWillingness::Refuses {
            return Err(format!("{} turned down the loan move: he feels he is ready for a higher level.", p.person.full_name()));
        }
        super::registration::loan_check(world, p, parent, club)?;
    }
    let until = Date::new(career.season.year + 1, 6, 30);
    let name = complete_affiliate_loan(world, career, player, parent, club, aff.clauses.recall_anytime)?;
    let pname = world.club(parent).map(|c| c.name.clone()).unwrap_or_default();
    Ok(format!("{name} joins on loan from {pname} until {until} with 0% wage contribution."))
}

/// Arranges the annual pre-season friendly covered by an affiliate agreement:
/// away at your junior affiliate (feeder keeps 100% gate) or at home against
/// your senior affiliate (your club keeps 100% gate).
pub fn arrange_affiliate_friendly(world: &World, career: &mut Career, other: Id) -> Result<String, String> {
    if !can_manage_affiliates(career) {
        return Err("Only someone running the club can arrange affiliate friendlies.".into());
    }
    seed_affiliates_from_heritage(world, career);
    let club = career.club_id;
    let year = career.season.year;
    let is_junior = career.extra.clubhouse.affiliates.iter().find(|a| a.club == other).cloned();
    let is_senior = senior_affiliates_of(career, club).into_iter().find(|(p, _)| *p == other).map(|(_, a)| a);
    let (home, aff) = match (is_junior, is_senior) {
        (Some(a), _) => (false, a),
        (None, Some(a)) => (true, a),
        (None, None) => return Err("That club is not one of your affiliates.".into()),
    };
    if !aff.clauses.annual_friendly {
        return Err("This affiliation agreement does not include an annual friendly.".into());
    }
    if aff.friendly_year == year
        || super::preseason::friendlies(career)
            .iter()
            .any(|f| (f.home == club && f.away == other) || (f.home == other && f.away == club))
    {
        return Err("This season's affiliate friendly is already arranged or played.".into());
    }
    let msg = super::preseason::book_affiliate_friendly(world, career, other, home)?;
    if let Some(a) = career.extra.clubhouse.affiliates.iter_mut().find(|a| a.club == other) {
        a.friendly_year = year;
    } else if let Some(list) = career.extra.clubhouse.ai_affiliates.get_mut(&other) {
        if let Some(a) = list.iter_mut().find(|a| a.club == club) {
            a.friendly_year = year;
        }
    }
    Ok(msg)
}

/// Called from `market::open_terms` whenever a permanent transfer bid is accepted
/// for a player: if the user's club holds a first-option clause on the selling
/// club, notifies the user and opens a matching-bid window.
pub(crate) fn maybe_trigger_first_option(world: &World, career: &mut Career, deal_id: u32) {
    if !career.seat.trades() || career.seat.person.is_some() || career.sacked {
        return;
    }
    let user = career.club_id;
    let Some(d) = career.market.deals.iter().find(|d| d.id == deal_id).cloned() else { return };
    if d.kind != market::DealKind::Permanent || d.to == user {
        return;
    }
    let Some(seller) = d.from else { return };
    if !has_first_option_on(career, user, seller) {
        return;
    }
    if career.extra.clubhouse.first_options.iter().any(|f| f.player_id == d.player_id) {
        return;
    }
    if career.market.deals.iter().any(|o| o.open() && o.player_id == d.player_id && o.to == user) {
        return;
    }
    let today = career.date;
    let expires = today.add_days(5);
    // Give the user club the full advertised matching window before the AI buyer
    // can close terms (at least 1 day past `expires`).
    if let Some(deal) = career.market.deals.iter_mut().find(|x| x.id == deal_id) {
        let min_next = expires.add_days(1);
        if deal.ai_next.is_none_or(|dt| dt < min_next) {
            deal.ai_next = Some(min_next);
        }
    }
    let seller_name = world.club(seller).map(|c| c.name.clone()).unwrap_or_default();
    let buyer_name = world.club(d.to).map(|c| c.name.clone()).unwrap_or_default();
    career.extra.clubhouse.first_options.push(FirstOptionNotice {
        player_id: d.player_id,
        player_name: d.player_name.clone(),
        seller,
        rival_buyer: d.to,
        rival_deal_id: deal_id,
        fee: d.offer.fee,
        expires,
    });
    career.message(
        &seller_name,
        &format!("First option: {}", d.player_name),
        format!(
            "{seller_name} have accepted a {} bid from {buyer_name} for {}. Under our affiliation agreement you may match the bid until {expires} on the Affiliates screen.",
            market::money(d.offer.fee),
            d.player_name
        ),
    );
}

pub fn decline_first_option(career: &mut Career, player_id: Id) -> Result<String, String> {
    if !career.seat.trades() || career.seat.person.is_some() || career.sacked {
        return Err("Whoever runs the club's transfers answers first-option notices.".into());
    }
    let before = career.extra.clubhouse.first_options.len();
    career.extra.clubhouse.first_options.retain(|f| f.player_id != player_id);
    if career.extra.clubhouse.first_options.len() == before {
        return Err("That first-option notice is no longer open.".into());
    }
    Ok("Declined the first-option right to match the bid.".into())
}

fn prune_first_options(world: &World, career: &mut Career) {
    let today = career.date;
    let deals = &career.market.deals;
    career.extra.clubhouse.first_options.retain(|f| {
        if f.expires < today {
            return false;
        }
        let still_at_seller = world.player(f.player_id).is_some_and(|p| p.club_id == Some(f.seller));
        let rival_open = deals.iter().any(|d| d.id == f.rival_deal_id && d.open() && d.stage != market::Stage::Agreed);
        still_at_seller && rival_open
    });
}

// ------------------------------------------------------------ vision

pub(super) fn pick_vision(world: &World, career: &Career) -> Vec<Aim> {
    let club = world.club(career.club_id);
    let owner = club.and_then(|c| world.owner(c.owner_id));
    let mut scored: Vec<(i32, Aim)> = vec![
        (i32::from(club.map(|c| c.record.youth_importance).unwrap_or(50)), Aim::Youth),
        (i32::from(owner.map(|o| o.long_term_vision).unwrap_or(50)), Aim::SignYoung),
        (i32::from(owner.map(|o| o.fan_relations).unwrap_or(50)), Aim::Attack),
        (i32::from(owner.map(|o| o.financial_prudence).unwrap_or(50)) + 5, Aim::Wages),
        (i32::from(owner.map(|o| o.personality.ambition).unwrap_or(50)), Aim::Climb),
        (i32::from(club.map(|c| c.reputation).unwrap_or(50)) - 8 + (hash_str(&format!("aim-poss-{}", career.club_id)) % 15) as i32, Aim::Possession),
        (45 + (hash_str(&format!("aim-def-{}", career.club_id)) % 20) as i32, Aim::Defence),
        (i32::from(owner.map(|o| o.financial_prudence).unwrap_or(50)) - 10 + (hash_str(&format!("aim-sell-{}", career.club_id)) % 15) as i32, Aim::DevelopSell),
        (40 + (hash_str(&format!("aim-home-{}", career.club_id)) % 25) as i32, Aim::Homegrown),
    ];
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().take(3).map(|x| x.1).collect()
}

/// Where an aim stands now: met, and a line saying why.
pub(super) fn judge(world: &World, career: &Career, aim: Aim) -> (bool, String) {
    let club = career.club_id;
    let comp = world.club(club).map(|c| c.competition_id).unwrap_or(0);
    match aim {
        Aim::Youth => {
            let (mut own, mut all) = (0u64, 0u64);
            if let (Some(c), Some(stats)) = (world.club(club), career.season.stats.get(&comp)) {
                for (id, line) in stats.iter().filter(|(_, l)| l.club_id == club) {
                    all += u64::from(line.minutes);
                    if world.player(*id).is_some_and(|p| matches!(p.homegrown_at(c), crate::model::Homegrown::ClubTrained)) {
                        own += u64::from(line.minutes);
                    }
                }
            }
            let pct = if all > 0 { own * 100 / all } else { 0 };
            (pct >= 10, format!("{pct}% of league minutes so far"))
        }
        Aim::SignYoung => {
            let start = Date::new(career.season.year, 7, 1);
            let ages: Vec<u32> = career
                .market
                .history
                .iter()
                .filter(|n| n.to == Some(club) && n.date >= start)
                .filter_map(|n| world.player(n.player_id))
                .map(|p| world.age(&p.person))
                .collect();
            if ages.is_empty() {
                (true, "No signings this season".into())
            } else {
                let avg = ages.iter().sum::<u32>() as f32 / ages.len() as f32;
                (avg <= 24.5, format!("Average age of {} signings: {avg:.1}", ages.len()))
            }
        }
        Aim::Attack => {
            let t = career.table(comp);
            let mut goals: Vec<(u16, Id)> = t.iter().map(|r| (r.goals_for, r.club_id)).collect();
            goals.sort_by(|a, b| b.0.cmp(&a.0));
            let rank = goals.iter().position(|x| x.1 == club).map(|i| i + 1).unwrap_or(goals.len());
            (rank * 2 <= goals.len().max(1), format!("{} for goals scored in the division", crate::career::ordinal(rank as u8)))
        }
        Aim::Wages => {
            let w = market::weekly_wages(world, club);
            let b = world.club(club).map(|c| c.finances.wage_budget_weekly).unwrap_or(0);
            (w.0 + w.1 <= b, format!("{} a week against a budget of {}", market::money(w.0 + w.1), market::money(b)))
        }
        Aim::Possession => {
            let year = career.season.year;
            let v: Vec<f32> =
                career.statlab.matches.iter().filter(|m| m.season == year && m.club_id == club && m.possession > 0.0).map(|m| m.possession).collect();
            if v.is_empty() {
                (false, "No matches yet".into())
            } else {
                let avg = v.iter().sum::<f32>() / v.len() as f32;
                (avg > 52.0, format!("{avg:.0}% of the ball on average in {} match{}", v.len(), if v.len() == 1 { "" } else { "es" }))
            }
        }
        Aim::Defence => {
            let t = career.table(comp);
            let mut conceded: Vec<(u16, Id)> = t.iter().map(|r| (r.goals_against, r.club_id)).collect();
            conceded.sort_by(|a, b| a.0.cmp(&b.0));
            let rank = conceded.iter().position(|x| x.1 == club).map(|i| i + 1).unwrap_or(conceded.len());
            (rank * 2 <= conceded.len().max(1), format!("{} for fewest goals conceded in the division", crate::career::ordinal(rank as u8)))
        }
        Aim::DevelopSell => {
            let l = career.clubs.get(&club).map(|c| c.ledger.clone()).unwrap_or_default();
            (l.transfers_in >= l.transfers_out, format!("{} received, {} paid out", market::money(l.transfers_in), market::money(l.transfers_out)))
        }
        Aim::Homegrown => {
            let nation = world.club(club).map(|c| c.nation.clone()).unwrap_or_default();
            let (mut own, mut all) = (0u64, 0u64);
            if let Some(stats) = career.season.stats.get(&comp) {
                for (id, line) in stats.iter().filter(|(_, l)| l.club_id == club) {
                    all += u64::from(line.minutes);
                    if world.player(*id).is_some_and(|p| nation.is_empty() || p.person.nationality == nation) {
                        own += u64::from(line.minutes);
                    }
                }
            }
            let pct = if all > 0 { own * 100 / all } else { 0 };
            (all > 0 && pct >= 50, format!("{pct}% of league minutes so far"))
        }
        Aim::Climb => {
            let pos = career.table(comp).iter().position(|r| r.club_id == club).map(|i| i as u8 + 1).unwrap_or(0);
            let exp = career.clubs.get(&club).map(|c| c.expected_position).unwrap_or(0);
            (pos > 0 && pos < exp, format!("{} now, expected {}", crate::career::ordinal(pos), crate::career::ordinal(exp)))
        }
    }
}

// ------------------------------------------------------------ takeover

const MAX_AI_BIDS: usize = 3;
const MAX_WORLD_TAKEOVERS: usize = 40;

const BIDDERS: [(&str, OwnerKind, BidStyle); 7] = [
    ("an overseas investment fund", OwnerKind::Investor, BidStyle::Tycoon),
    ("a sports investment group", OwnerKind::Investor, BidStyle::Tycoon),
    ("a private equity group", OwnerKind::Investor, BidStyle::Leveraged),
    ("a consortium of former players", OwnerKind::Consortium, BidStyle::Consortium),
    ("a family-owned holding company", OwnerKind::Consortium, BidStyle::Consortium),
    ("a local business group", OwnerKind::LocalBusiness, BidStyle::Local),
    ("a supporters' trust", OwnerKind::FanTrust, BidStyle::FanTrust),
];

/// Active takeover bid freezing paid transfers and major board spend at the career club.
pub fn takeover_freeze(career: &Career) -> Option<&Bid> {
    if !career.seat.at_club() || career.seat.owner || career.sacked {
        return None;
    }
    career.extra.clubhouse.takeover.as_ref()
}

/// Active takeover completion target freezing paid signings for any club (career or AI).
pub fn club_takeover_freeze(career: &Career, club: Id) -> Option<Date> {
    if club == career.club_id && career.seat.at_club() && !career.sacked {
        return takeover_freeze(career).map(|b| b.completes);
    }
    career.extra.clubhouse.ai_bids.iter().find(|b| b.club == club).map(|b| b.completes)
}

/// Blocks paid signings while takeover talks are live at the career club.
/// Free agents and zero-fee loans remain allowed.
pub fn signing_check(career: &Career, fee: i64) -> Result<(), String> {
    if fee <= 0 {
        return Ok(());
    }
    if let Some(b) = takeover_freeze(career) {
        return Err(format!(
            "Paid signings are frozen while takeover talks with {} continue (decision expected by {}). Free agents and loans without a fee are still allowed.",
            b.name, b.completes
        ));
    }
    Ok(())
}

/// Tier cushion used for gauging deep financial distress and takeover package scale.
fn tier_cushion(t: usize) -> i64 {
    [15_000_000, 3_500_000, 800_000, 200_000, 50_000][t.min(4)]
}

/// Monthly probability that a club attracts a serious takeover approach,
/// driven by financial distress, owner fatigue, supporter unrest and prestige.
pub fn monthly_takeover_chance(world: &World, career: &Career, club: Id) -> f64 {
    let Some(c) = world.club(club) else { return 0.0 };
    if world.is_reserve_club(club) {
        return 0.0;
    }
    let today = career.date;
    let is_active_user = club == career.club_id && career.seat.at_club() && !career.sacked;
    if is_active_user {
        if career.extra.clubhouse.cooldown_until.is_some_and(|d| today < d) {
            return 0.0;
        }
    } else if career.extra.clubhouse.ai_cooldowns.get(&club).is_some_and(|d| today < *d) {
        return 0.0;
    }

    let t = tier_of(world, club);
    let cushion = tier_cushion(t);
    let owner = world.owner(c.owner_id);
    let mut chance = 0.006_f64;

    if c.finances.balance < 0 {
        chance += 0.015;
    }
    if c.finances.balance < -cushion || super::fairplay::club_embargo(career, club).is_some() {
        chance += 0.020;
    }
    if let Some(o) = owner {
        let age = o.person.birth_date.age_on(today);
        if age >= 68 {
            chance += 0.008;
        }
        if c.finances.balance < 0 && o.willingness_to_invest <= 35 {
            chance += 0.010;
        }
    }
    let sentiment = c.record.supporters.culture.sentiment;
    let credit = crate::career::supporters::credit_in_the_bank(career, club);
    if sentiment <= -30 || credit <= -12 {
        chance += 0.008;
    }
    if c.tier <= 2 && c.reputation >= 70 && c.finances.balance >= 0 {
        chance += 0.004;
    }

    chance.clamp(0.003, 0.08)
}

fn pick_bidder(world: &World, career: &Career, club: Id, rng: &mut Rng) -> (&'static str, OwnerKind, BidStyle) {
    let Some(c) = world.club(club) else {
        return BIDDERS[3];
    };
    let t = tier_of(world, club);
    let distressed = c.finances.balance < 0 || super::fairplay::club_embargo(career, club).is_some();
    let angry_fans = c.record.supporters.culture.sentiment <= -25 || crate::career::supporters::credit_in_the_bank(career, club) <= -10;

    let weights: Vec<f64> = BIDDERS
        .iter()
        .map(|(_, _, style)| match style {
            BidStyle::Tycoon => {
                let base = [3.2, 2.2, 1.0, 0.5, 0.35][t];
                if c.reputation >= 72 { base * 1.4 } else { base }
            }
            BidStyle::Leveraged => {
                let base = [2.4, 1.8, 0.9, 0.4, 0.2][t];
                if distressed { base * 1.35 } else { base }
            }
            BidStyle::Consortium => {
                let base = [2.2, 2.4, 2.2, 1.6, 1.2][t];
                if distressed { base * 1.2 } else { base }
            }
            BidStyle::Local => {
                let base = [0.7, 1.6, 2.8, 3.6, 4.0][t];
                if distressed { base * 1.3 } else { base }
            }
            BidStyle::FanTrust => {
                let mut w = [0.2, 0.6, 1.4, 2.2, 3.0][t];
                if distressed {
                    w *= 2.0;
                }
                if angry_fans {
                    w *= 1.8;
                }
                w
            }
        })
        .collect();
    BIDDERS[rng.weighted_index(&weights)]
}

fn wants_own_manager_chance(style: BidStyle, conf: f32) -> f64 {
    let base: f64 = match style {
        BidStyle::Tycoon => 0.45,
        BidStyle::Leveraged => 0.40,
        BidStyle::Consortium => 0.20,
        BidStyle::Local => 0.10,
        BidStyle::FanTrust => 0.0,
    };
    if conf < 40.0 {
        (base + 0.25).min(0.85)
    } else if conf >= 75.0 {
        base * 0.55
    } else {
        base
    }
}

fn takeover_person(world: &World, rng: &mut Rng) -> Option<(crate::model::Person, crate::model::Appearance)> {
    // A name put together from two people in the game, so it fits the world.
    let pool: Vec<&crate::model::Staff> = world.staff.iter().filter(|s| world.age(&s.person) >= 45).collect();
    if pool.len() < 2 {
        return None;
    }
    let (a, b) = (rng.pick(&pool), rng.pick(&pool));
    let mut person = a.person.clone();
    person.last_name = b.person.last_name.clone();
    person.aliases.clear();
    person.identity = Default::default();
    Some((person, a.appearance.clone()))
}

fn build_takeover_owner(
    id: Id,
    old: &Owner,
    person: crate::model::Person,
    appearance: crate::model::Appearance,
    kind: OwnerKind,
    style: BidStyle,
    tier: u8,
    rng: &mut Rng,
) -> Owner {
    let t = crate::worldgen::tier_index(tier);
    let (tier_lo, tier_hi) = [(50e6_f64, 2e9_f64), (10e6, 200e6), (2e6, 40e6), (5e5, 10e6), (5e4, 2e6)][t];
    let old_w = (old.wealth.max(50_000)) as f64;
    let raw_wealth = match style {
        BidStyle::Tycoon => (old_w * rng.uniform(1.8, 3.5)).max(tier_hi * rng.uniform(0.45, 1.25)),
        BidStyle::Leveraged => (old_w * rng.uniform(1.1, 2.0)).max((tier_lo + tier_hi * 0.35) * rng.uniform(0.8, 1.4)),
        BidStyle::Consortium => (old_w * rng.uniform(1.0, 1.7)).max(tier_lo * rng.uniform(1.2, 3.0)),
        BidStyle::Local => (old_w * rng.uniform(0.75, 1.35)).clamp(tier_lo * 0.5, tier_hi * 0.45),
        BidStyle::FanTrust => tier_lo * rng.uniform(0.05, 0.18),
    };
    let wealth = market::round_fee(raw_wealth).max(25_000);

    // Freshly roll every personality trait instead of cloning the outgoing owner's traits.
    let mut personality = Personality::default();
    for (_, slot) in personality.fields_mut() {
        *slot = rng.range_u32(35, 70) as u8;
    }

    let (
        involvement,
        business_acumen,
        willingness_to_invest,
        interference,
        risk_tolerance,
        financial_prudence,
        decision_making,
        trust_in_management,
        long_term_vision,
        fan_relations,
        negotiating,
        ambition,
        patience,
        loyalty,
    ) = match style {
        BidStyle::Tycoon => (
            rng.range_u32(55, 88),
            rng.range_u32(55, 86),
            rng.range_u32(68, 94),
            rng.range_u32(50, 84),
            rng.range_u32(58, 88),
            rng.range_u32(28, 58),
            rng.range_u32(50, 82),
            rng.range_u32(28, 58),
            rng.range_u32(38, 72),
            rng.range_u32(32, 62),
            rng.range_u32(58, 88),
            rng.range_u32(74, 96),
            rng.range_u32(20, 52),
            rng.range_u32(25, 55),
        ),
        BidStyle::Leveraged => (
            rng.range_u32(45, 78),
            rng.range_u32(68, 92),
            rng.range_u32(32, 58),
            rng.range_u32(45, 76),
            rng.range_u32(42, 72),
            rng.range_u32(60, 86),
            rng.range_u32(58, 85),
            rng.range_u32(30, 56),
            rng.range_u32(35, 65),
            rng.range_u32(20, 48),
            rng.range_u32(68, 92),
            rng.range_u32(60, 85),
            rng.range_u32(22, 50),
            rng.range_u32(20, 45),
        ),
        BidStyle::Consortium => (
            rng.range_u32(42, 75),
            rng.range_u32(50, 80),
            rng.range_u32(48, 76),
            rng.range_u32(35, 65),
            rng.range_u32(42, 70),
            rng.range_u32(48, 76),
            rng.range_u32(48, 78),
            rng.range_u32(48, 76),
            rng.range_u32(52, 82),
            rng.range_u32(48, 78),
            rng.range_u32(48, 78),
            rng.range_u32(56, 84),
            rng.range_u32(42, 74),
            rng.range_u32(48, 76),
        ),
        BidStyle::Local => (
            rng.range_u32(45, 76),
            rng.range_u32(45, 76),
            rng.range_u32(35, 62),
            rng.range_u32(28, 58),
            rng.range_u32(28, 56),
            rng.range_u32(62, 88),
            rng.range_u32(46, 75),
            rng.range_u32(55, 84),
            rng.range_u32(56, 84),
            rng.range_u32(62, 88),
            rng.range_u32(44, 74),
            rng.range_u32(45, 74),
            rng.range_u32(56, 86),
            rng.range_u32(65, 92),
        ),
        BidStyle::FanTrust => (
            rng.range_u32(35, 65),
            rng.range_u32(40, 70),
            rng.range_u32(22, 46),
            rng.range_u32(15, 40),
            rng.range_u32(18, 42),
            rng.range_u32(72, 94),
            rng.range_u32(46, 74),
            rng.range_u32(64, 90),
            rng.range_u32(68, 92),
            rng.range_u32(78, 98),
            rng.range_u32(38, 66),
            rng.range_u32(42, 72),
            rng.range_u32(68, 94),
            rng.range_u32(80, 98),
        ),
    };

    personality.ambition = ambition as u8;
    personality.patience = patience as u8;
    personality.loyalty = loyalty as u8;
    personality.controversy = match style {
        BidStyle::Tycoon | BidStyle::Leveraged => rng.range_u32(45, 82) as u8,
        BidStyle::FanTrust => rng.range_u32(15, 45) as u8,
        _ => rng.range_u32(25, 62) as u8,
    };

    let mut owner = Owner {
        id,
        person,
        kind,
        wealth,
        involvement: involvement as u8,
        appearance,
        business_acumen: business_acumen as u8,
        willingness_to_invest: willingness_to_invest as u8,
        interference: interference as u8,
        risk_tolerance: risk_tolerance as u8,
        financial_prudence: financial_prudence as u8,
        decision_making: decision_making as u8,
        trust_in_management: trust_in_management as u8,
        long_term_vision: long_term_vision as u8,
        fan_relations: fan_relations as u8,
        negotiating: negotiating as u8,
        reputation: 50,
        personality,
    };
    owner.reputation = ((f64::from(owner.financial_resources()) * 0.6 + (5.0 - f64::from(tier.min(5))) * 6.0 + 10.0).round().clamp(10.0, 98.0)) as u8;
    owner
}

fn sync_shareholders(world: &mut World, club: Id, owner_id: Id, owner_name: &str, kind: OwnerKind, rng: &mut Rng) {
    let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) else { return };
    c.record.operations.shareholders = match kind {
        OwnerKind::FanTrust => vec![
            Shareholding { holder: "Supporters' trust".into(), owner_id: Some(owner_id), pct: 60 },
            Shareholding { holder: "Local investors".into(), owner_id: None, pct: 40 },
        ],
        OwnerKind::Consortium => vec![
            Shareholding { holder: owner_name.to_string(), owner_id: Some(owner_id), pct: 55 },
            Shareholding { holder: "Consortium partners".into(), owner_id: None, pct: 45 },
        ],
        OwnerKind::Investor | OwnerKind::LocalBusiness => vec![Shareholding {
            holder: owner_name.to_string(),
            owner_id: Some(owner_id),
            pct: rng.range_u32(80, 100) as u8,
        }],
    };
}

/// Applies archetype-specific day-one cash injections, overdraft clearance,
/// budget boosts, or leveraged buyout debt on takeover completion.
fn apply_takeover_finances(
    world: &mut World,
    career: &mut Career,
    club: Id,
    owner_id: Id,
    bid_name: &str,
    style: BidStyle,
    rng: &mut Rng,
) -> (i64, i64, i64, i64, i64) {
    let t = tier_of(world, club);
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    let owner_wealth = world.owner(owner_id).map(|o| o.wealth.max(0)).unwrap_or(0);
    let embargoed = super::fairplay::club_embargo(career, club).is_some();

    let mut overdraft_cleared = 0_i64;
    let mut cash_injected = 0_i64;
    let mut transfer_budget_added = 0_i64;
    let mut wage_budget_added = 0_i64;
    let mut buyout_loan_added = 0_i64;

    if style == BidStyle::Leveraged {
        let (lo, hi) = [(22e6_f64, 55e6_f64), (5e6, 14e6), (1.0e6, 3.0e6), (250e3, 750e3), (75e3, 200e3)][t];
        let principal = market::round_fee(rng.uniform(lo, hi)).max(50_000);
        let rate = 6.5_f64;
        let years = 10_i64;
        let monthly = super::finance::monthly_payment(principal, rate, years);
        let today = career.date;
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
            c.finances.loans.push(BankLoan {
                lender: format!("Buyout facility ({})", capital(bid_name)),
                borrowed: principal,
                remaining: principal,
                interest_pct: rate as f32,
                monthly_repayment: monthly,
                taken: today,
                ends: today.add_days(years * 365),
            });
        }
        buyout_loan_added = principal;
        return (overdraft_cleared, cash_injected, transfer_budget_added, wage_budget_added, buyout_loan_added);
    }

    // 1) Overdraft clearance.
    if balance < 0 {
        let (cover_share, wealth_cap) = match style {
            BidStyle::Tycoon => (1.0, 0.15),
            BidStyle::Consortium => (0.75, 0.10),
            BidStyle::Local => (0.45, 0.08),
            BidStyle::FanTrust => (0.25, 0.25),
            BidStyle::Leveraged => (0.0, 0.0),
        };
        let raw = ((-balance) as f64 * cover_share).min(owner_wealth as f64 * wealth_cap);
        let clear = market::round_fee(raw);
        if clear >= 10_000 {
            overdraft_cleared = clear;
            if let Some(o) = world.owners.iter_mut().find(|o| o.id == owner_id) {
                o.wealth = (o.wealth - clear).max(0);
            }
            crate::career::credit(world, career, club, clear, |l, v| l.owner_funding += v);
        }
    }

    // 2) Fresh capital injection & transfer/wage budget boost.
    let remaining_wealth = world.owner(owner_id).map(|o| o.wealth.max(0)).unwrap_or(0);
    let (inj_range, wealth_cap, tb_share, wage_bump_pct) = match style {
        BidStyle::Tycoon => ([(20e6_f64, 60e6_f64), (5e6, 15e6), (1.2e6, 3.8e6), (300e3, 950e3), (80e3, 240e3)][t], 0.12, 0.60, 0.12),
        BidStyle::Consortium => ([(6e6, 16e6), (1.4e6, 4.2e6), (350e3, 1.1e6), (80e3, 280e3), (25e3, 75e3)][t], 0.06, 0.45, 0.05),
        BidStyle::Local => {
            if balance < tier_cushion(t) {
                ([(1.8e6, 4.5e6), (450e3, 1.3e6), (120e3, 360e3), (30e3, 90e3), (10e3, 30e3)][t], 0.04, 0.30, 0.0)
            } else {
                ((0.0, 0.0), 0.0, 0.0, 0.0)
            }
        }
        BidStyle::FanTrust | BidStyle::Leveraged => ((0.0, 0.0), 0.0, 0.0, 0.0),
    };

    if inj_range.1 > 0.0 && remaining_wealth > 0 {
        let raw = rng.uniform(inj_range.0, inj_range.1).min(remaining_wealth as f64 * wealth_cap);
        let inj = market::round_fee(raw);
        if inj >= 10_000 {
            cash_injected = inj;
            if let Some(o) = world.owners.iter_mut().find(|o| o.id == owner_id) {
                o.wealth = (o.wealth - inj).max(0);
            }
            crate::career::credit(world, career, club, inj, |l, v| l.owner_funding += v);
            if !embargoed {
                let tb = market::round_fee(inj as f64 * tb_share);
                if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                    if tb > 0 {
                        c.finances.transfer_budget += tb;
                        transfer_budget_added = tb;
                    }
                    if wage_bump_pct > 0.0 && c.finances.wage_budget_weekly > 0 {
                        let bump = ((c.finances.wage_budget_weekly as f64 * wage_bump_pct) / 50.0).round() as i64 * 50;
                        if bump > 0 {
                            c.finances.wage_budget_weekly += bump;
                            wage_budget_added = bump;
                        }
                    }
                }
            }
        }
    }

    (overdraft_cleared, cash_injected, transfer_budget_added, wage_budget_added, buyout_loan_added)
}

fn finance_sentence(o: &TakeoverOutcome) -> String {
    let mut parts = Vec::new();
    if o.buyout_loan_added > 0 {
        parts.push(format!("a {} buyout loan has been placed on the club's books", market::money(o.buyout_loan_added)));
    }
    if o.overdraft_cleared > 0 {
        parts.push(format!("{} put in to clear the overdraft", market::money(o.overdraft_cleared)));
    }
    if o.cash_injected > 0 {
        parts.push(format!("{} injected into club funds", market::money(o.cash_injected)));
    }
    if o.transfer_budget_added > 0 {
        parts.push(format!("{} added to the transfer budget", market::money(o.transfer_budget_added)));
    }
    if o.wage_budget_added > 0 {
        parts.push(format!("{} a week added to the wage budget", market::money(o.wage_budget_added)));
    }
    if parts.is_empty() {
        "No immediate cash injection was announced.".into()
    } else {
        format!("Finances: {}.", parts.join(", "))
    }
}

fn probation_target_points(world: &World, career: &Career, club: Id, matches: u8) -> u8 {
    let comp = world.club(club).map(|c| c.competition_id).unwrap_or(0);
    let size = career.season.leagues.get(&comp).map(|v| v.len()).unwrap_or(20).max(4);
    let exp = usize::from(career.clubs.get(&club).map(|cs| cs.expected_position).unwrap_or((size / 2) as u8));
    let ppg = if exp <= size / 4 {
        1.85
    } else if exp <= size / 2 {
        1.45
    } else if exp <= (size * 3) / 4 {
        1.15
    } else {
        0.95
    };
    ((f64::from(matches) * ppg).round() as u8).clamp(matches.saturating_sub(2), matches * 3 - 2)
}

/// Completes a takeover on any club (user or AI), creating the new owner NPC,
/// syncing shareholders, applying archetype finances, recording terrace memory,
/// and updating news / board jeopardy.
#[allow(clippy::too_many_arguments)]
pub fn complete_takeover_for_club(
    world: &mut World,
    career: &mut Career,
    club: Id,
    bid_name: &str,
    kind: OwnerKind,
    style: BidStyle,
    announced: Date,
    wants_own_manager: bool,
) -> Option<TakeoverOutcome> {
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("takeover-{club}-{announced}")));
    let old = world.club(club).and_then(|c| world.owner(c.owner_id)).cloned()?;
    let tier = world.club(club).map(|c| c.tier).unwrap_or(3);
    let was_overdrawn = world.club(club).is_some_and(|c| c.finances.balance < 0);
    let (person, appearance) = takeover_person(world, &mut rng)?;
    let id = world.owners.iter().map(|o| o.id).max().unwrap_or(0) + 1;

    let new = build_takeover_owner(id, &old, person, appearance, kind, style, tier, &mut rng);
    let name = new.person.full_name();
    let new_patience = new.personality.patience;
    let new_interference = new.interference;
    world.owners.push(new);

    let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.owner_id = id;
    }
    sync_shareholders(world, club, id, &name, kind, &mut rng);

    let (overdraft_cleared, cash_injected, transfer_budget_added, wage_budget_added, buyout_loan_added) =
        apply_takeover_finances(world, career, club, id, bid_name, style, &mut rng);

    // Supporter reaction and terrace memory.
    let hardcore = world.club(club).map(|c| c.record.supporters.culture.hardcore_pct).unwrap_or(20);
    let (sent_delta, conf_delta, mem_sent, mem_imp, mem_line) = match style {
        BidStyle::FanTrust => (18, 10, 8, 9, format!("Supporters' trust led by {name} completed a community takeover")),
        BidStyle::Tycoon => {
            let s = if hardcore >= 50 { 4 } else { 12 };
            let ms = if hardcore >= 50 { 3 } else { 6 };
            (s, 6, ms, 9, format!("{name} ({bid_name}) completed an ambitious takeover"))
        }
        BidStyle::Consortium => {
            let s = if was_overdrawn { 10 } else { 5 };
            (s, 4, if was_overdrawn { 5 } else { 2 }, 8, format!("{name} led a consortium takeover of {cname}"))
        }
        BidStyle::Local => {
            let s = if was_overdrawn { 10 } else { 6 };
            (s, 4, if was_overdrawn { 5 } else { 3 }, 8, format!("Local business group fronted by {name} bought {cname}"))
        }
        BidStyle::Leveraged => (-16, -8, -7, 8, format!("Leveraged buyout by {name} saddled {cname} with buyout debt")),
    };
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        let f = &mut c.record.supporters.culture;
        f.sentiment = (i32::from(f.sentiment) + sent_delta).clamp(-100, 100) as i8;
        f.confidence = (i32::from(f.confidence) + conf_delta).clamp(0, 100) as u8;
    }
    crate::career::supporters::remember(career, club, crate::career::supporters::TerraceKind::Takeover, mem_line, mem_sent, mem_imp, None);

    let is_user = club == career.club_id && career.seat.at_club() && !career.sacked;
    let mut probation_started = false;

    if is_user {
        let demanding = wants_own_manager || (new_patience <= 40 && new_interference >= 60);
        if let Some(conf) = career.clubs.get(&club).map(|cs| cs.board_confidence) {
            if demanding && career.seat.manager && !career.seat.owner {
                // Demanding buyers scrutinise the incumbent rather than gifting goodwill.
                let mut delta = (44.0 - conf) * 0.55;
                if conf < 46.0 {
                    delta = delta.min((46.0 - conf).max(0.0));
                }
                crate::career::board::shift_confidence(career, club, delta, "Demanding new owner took over");
                let matches_required = 6_u8;
                let target_points = probation_target_points(world, career, club, matches_required);
                career.extra.clubhouse.probation = Some(Probation {
                    owner_name: name.clone(),
                    started: career.date,
                    matches_required,
                    matches_played: 0,
                    points_earned: 0,
                    target_points,
                    min_confidence: 62.0,
                });
                probation_started = true;
            } else {
                // Supportive or neutral buyers start fresh without punishing a thriving manager.
                let delta = if conf > 65.0 && matches!(style, BidStyle::FanTrust | BidStyle::Local | BidStyle::Consortium) {
                    (65.0 - conf) * 0.25
                } else {
                    (58.0 - conf) * 0.45
                };
                crate::career::board::shift_confidence(career, club, delta, "A new owner took over");
                career.extra.clubhouse.probation = None;
            }
        }
        career.extra.clubhouse.vision.clear();
        career.extra.clubhouse.cooldown_until = Some(career.date.add_days(3 * 365));
    } else {
        career.extra.clubhouse.ai_cooldowns.insert(club, career.date.add_days(4 * 365));
    }

    let outcome = TakeoverOutcome {
        owner_id: id,
        owner_name: name.clone(),
        style,
        overdraft_cleared,
        cash_injected,
        transfer_budget_added,
        wage_budget_added,
        buyout_loan_added,
        probation_started,
    };

    let fin_line = finance_sentence(&outcome);
    let summary = format!("{name} ({bid_name}, {}) bought the club from {}. {fin_line}", style.label(), old.person.full_name());

    career.extra.clubhouse.world_takeovers.push(WorldTakeover {
        date: career.date,
        club,
        club_name: cname.clone(),
        summary: summary.clone(),
        style,
    });
    if career.extra.clubhouse.world_takeovers.len() > MAX_WORLD_TAKEOVERS {
        let extra = career.extra.clubhouse.world_takeovers.len() - MAX_WORLD_TAKEOVERS;
        career.extra.clubhouse.world_takeovers.drain(0..extra);
    }

    if is_user {
        career.extra.clubhouse.takeovers.push((career.date, summary));
        news::club_story(
            world,
            career,
            news::Category::Club,
            &format!("{cname} takeover complete"),
            &format!("{name}, of {bid_name}, is the new owner of {cname}. {fin_line}"),
            5,
        );
        let job_note = if let Some(p) = &career.extra.clubhouse.probation {
            format!(
                " The new regime had been weighing its own managerial appointment: you have {} competitive matches to earn at least {} points and prove you are the right person for the job.",
                p.matches_required, p.target_points
            )
        } else {
            " Your position is being looked at afresh and the new owner will set out a revised club vision.".into()
        };
        career.message(
            "Board",
            "New owner",
            format!("The takeover is complete. {name} ({bid_name}) is the club's new owner. {fin_line}{job_note}"),
        );
    } else {
        let user_comp = world.club(career.club_id).map(|c| c.competition_id);
        let same_league = world.club(club).is_some_and(|c| Some(c.competition_id) == user_comp);
        let importance = if same_league || tier == 1 { 4 } else { 3 };
        news::statement(
            career,
            news::Category::Club,
            club,
            format!("{cname} takeover complete"),
            format!("{name}, of {bid_name}, has completed a takeover of {cname}. {fin_line}"),
            importance,
        );
    }

    Some(outcome)
}

fn finish_probation(world: &World, career: &mut Career, p: Probation, passed: bool) {
    let club = career.club_id;
    let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
    if passed {
        crate::career::board::shift_confidence(career, club, 8.0, "Won over the new owner during probation");
        news::club_story(
            world,
            career,
            news::Category::Press,
            &format!("{} backs {cname} boss", p.owner_name),
            &format!("After taking {} points from {} games under the new regime, the manager has earned {}'s backing.", p.points_earned, p.matches_played, p.owner_name),
            4,
        );
        career.message(
            "Board",
            "New owner backs you",
            format!(
                "{}: you took {} points from your first {} matches under our ownership (target {}). You have our full backing going forward.",
                p.owner_name, p.points_earned, p.matches_played, p.target_points
            ),
        );
    } else {
        crate::career::board::shift_confidence(career, club, -12.0, "Failed to convince the new owner");
        news::club_story(
            world,
            career,
            news::Category::Press,
            &format!("Pressure mounts on {cname} manager under new owner"),
            &format!(
                "{} is unconvinced after {} points from {} matches since the takeover, with the manager's position under serious scrutiny.",
                p.owner_name, p.points_earned, p.matches_played
            ),
            4,
        );
        career.message(
            "Board",
            "New owner unconvinced",
            format!(
                "{}: {} points from {} matches fell short of the {} we asked to see. Your position is now under serious review.",
                p.owner_name, p.points_earned, p.matches_played, p.target_points
            ),
        );
    }
}

/// Tracks competitive match results during a new-owner probation spell.
pub fn after_match(world: &mut World, career: &mut Career, fixture: &Fixture, outcome: &MatchOutcome) {
    if fixture.kind == FixtureKind::Friendly || !career.seat.at_club() || career.seat.owner || career.sacked {
        return;
    }
    let club = career.club_id;
    if fixture.home != club && fixture.away != club {
        return;
    }
    let Some(mut p) = career.extra.clubhouse.probation.clone() else { return };
    let (gf, ga) = if fixture.home == club { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
    let pts = match gf.cmp(&ga) {
        std::cmp::Ordering::Greater => 3,
        std::cmp::Ordering::Equal => 1,
        std::cmp::Ordering::Less => 0,
    };
    p.matches_played = p.matches_played.saturating_add(1);
    p.points_earned = p.points_earned.saturating_add(pts);

    let conf = career.clubs.get(&club).map(|cs| cs.board_confidence).unwrap_or(50.0);
    if p.matches_played >= p.matches_required {
        career.extra.clubhouse.probation = None;
        let passed = p.points_earned >= p.target_points || conf >= p.min_confidence;
        finish_probation(world, career, p, passed);
    } else {
        career.extra.clubhouse.probation = Some(p);
    }
}

fn tick_ai_takeovers(world: &mut World, career: &mut Career) {
    let today = career.date;
    let active_user_club = (career.seat.at_club() && !career.sacked).then_some(career.club_id);
    let user_comp = active_user_club.and_then(|id| world.club(id)).map(|c| c.competition_id);
    let user_nation = active_user_club.and_then(|id| world.club(id)).map(|c| c.nation.clone()).unwrap_or_default();

    // 1) Resolve due AI takeover bids.
    let mut still_active = Vec::new();
    let due: Vec<AiBid> = career
        .extra
        .clubhouse
        .ai_bids
        .drain(..)
        .filter(|b| {
            if b.completes <= today {
                true
            } else {
                still_active.push(b.clone());
                false
            }
        })
        .collect();
    career.extra.clubhouse.ai_bids = still_active;

    for bid in due {
        if Some(bid.club) == active_user_club || world.club(bid.club).is_none() {
            continue;
        }
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("ai-takeover-end-{}-{}", bid.club, bid.announced)));
        if rng.chance(0.65) {
            complete_takeover_for_club(world, career, bid.club, &bid.name, bid.kind, bid.style, bid.announced, false);
        } else {
            career.extra.clubhouse.ai_cooldowns.insert(bid.club, today.add_days(365));
            let (cname, tier, same_league) = world
                .club(bid.club)
                .map(|c| (c.name.clone(), c.tier, Some(c.competition_id) == user_comp))
                .unwrap_or_default();
            if same_league || tier == 1 {
                news::statement(
                    career,
                    news::Category::Club,
                    bid.club,
                    format!("{cname} takeover collapses"),
                    format!("Takeover talks between {cname} and {} have ended without a deal.", bid.name),
                    if same_league { 3 } else { 2 },
                );
            }
        }
    }

    // 2) On the 1st of each month, potentially open a new AI club takeover saga.
    if today.day != 1 || career.extra.clubhouse.ai_bids.len() >= MAX_AI_BIDS {
        return;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("ai-takeover-{today}")));
    let mut candidates: Vec<(Id, f64)> = Vec::new();
    for c in &world.clubs {
        if Some(c.id) == active_user_club || world.is_reserve_club(c.id) {
            continue;
        }
        if career.extra.clubhouse.ai_bids.iter().any(|b| b.club == c.id) {
            continue;
        }
        let p = monthly_takeover_chance(world, career, c.id);
        if p <= 0.0 {
            continue;
        }
        // Slightly favour the user's nation and top divisions so the world feels connected.
        let focus = if c.nation == user_nation { 2.0 } else { 0.8 } * if c.tier <= 2 { 1.5 } else { 0.7 };
        candidates.push((c.id, p * focus));
    }
    if candidates.is_empty() {
        return;
    }
    // Scale monthly world trigger rate smoothly (~3-4 AI bids/year across a full world).
    let total_pressure: f64 = candidates.iter().map(|(_, w)| *w).sum();
    let world_chance = (1.0 - (-total_pressure * 0.35).exp()).clamp(0.08, 0.36);
    if !rng.chance(world_chance) {
        return;
    }
    let weights: Vec<f64> = candidates.iter().map(|(_, w)| *w).collect();
    let club = candidates[rng.weighted_index(&weights)].0;
    let (name, kind, style) = pick_bidder(world, career, club, &mut rng);
    let completes = today.add_days(i64::from(rng.range_u32(21, 50)));
    career.extra.clubhouse.ai_bids.push(AiBid {
        club,
        name: name.to_string(),
        kind,
        style,
        announced: today,
        completes,
    });
    let (cname, tier, same_league) = world
        .club(club)
        .map(|c| (c.name.clone(), c.tier, Some(c.competition_id) == user_comp))
        .unwrap_or_default();
    if same_league || tier <= 2 {
        news::statement(
            career,
            news::Category::Club,
            club,
            format!("Takeover talks at {cname}"),
            format!("{} is in talks to buy {cname}. Paid signings are on hold while discussions continue.", capital(name)),
            if same_league { 4 } else { 3 },
        );
    }
}

// ------------------------------------------------------------ hooks

fn archive_user_naming_if_inactive(career: &mut Career) {
    if (!career.seat.at_club() || career.sacked) && career.extra.clubhouse.naming.is_some() {
        let old = if career.extra.clubhouse.naming_club != 0 {
            career.extra.clubhouse.naming_club
        } else {
            career.club_id
        };
        if let Some(n) = career.extra.clubhouse.naming.take() {
            if old != 0 {
                career.extra.clubhouse.ai_naming.insert(old, n);
            }
        }
        career.extra.clubhouse.naming_club = 0;
    }
}

/// Living world AI affiliates:
/// - July 24 & Jan 24 (open windows): AI parent clubs loan 1-2 surplus U23 prospects
///   to their domestic loan feeders (skipping when the feeder is the active user club).
/// - July 5: up to 2 well-funded Tier 1-2 AI clubs autonomously form new domestic
///   loan feeder partnerships.
pub fn tick_ai_affiliates(world: &mut World, career: &mut Career) {
    let today = career.date;
    let is_loan_day = (today.month == 7 || today.month == 1) && today.day == 24;
    let is_form_day = today.month == 7 && today.day == 5;
    if !is_loan_day && !is_form_day {
        return;
    }
    seed_affiliates_from_heritage(world, career);
    let active_user = (career.seat.at_club() && !career.sacked).then_some(career.club_id);

    if is_loan_day && market::window_closes_now(career).is_some() {
        let entries: Vec<(Id, Vec<Affiliate>)> = career.extra.clubhouse.ai_affiliates.iter().map(|(&p, v)| (p, v.clone())).collect();
        for (parent, links) in entries {
            if Some(parent) == active_user {
                continue;
            }
            for a in links {
                if !a.clauses.loans || !is_domestic_feeder(&a) || Some(a.club) == active_user {
                    continue;
                }
                if !valid_feeder_pair(world, parent, a.club) {
                    continue;
                }
                if super::fairplay::club_embargo(career, a.club).is_some() || club_takeover_freeze(career, a.club).is_some() {
                    continue;
                }
                let feeder_seniors = world.squad(a.club).filter(|p| p.squad == SquadRole::Senior).count();
                if feeder_seniors >= market::MAX_SENIORS().saturating_sub(2) {
                    continue;
                }
                let existing = world
                    .squad(a.club)
                    .filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == parent))
                    .count();
                if existing >= 3 {
                    continue;
                }
                let max_send = (3 - existing).min(2);
                let picks: Vec<Id> = parent_loan_candidates(world, career, parent)
                    .into_iter()
                    .filter(|p| {
                        !career
                            .market
                            .deals
                            .iter()
                            .any(|d| d.player_id == p.id && !matches!(d.stage, market::Stage::Done | market::Stage::Collapsed))
                            && loan_willingness(world, parent, a.club, p) != LoanWillingness::Refuses
                            && super::registration::loan_check(world, p, parent, a.club).is_ok()
                    })
                    .take(max_send)
                    .map(|p| p.id)
                    .collect();
                for pid in picks {
                    let cur_seniors = world.squad(a.club).filter(|p| p.squad == SquadRole::Senior).count();
                    if cur_seniors >= market::MAX_SENIORS() {
                        break;
                    }
                    let ok_loan = world
                        .player(pid)
                        .is_some_and(|p| super::registration::loan_check(world, p, parent, a.club).is_ok());
                    if !ok_loan {
                        continue;
                    }
                    let _ = complete_affiliate_loan(world, career, pid, parent, a.club, a.clauses.recall_anytime);
                }
            }
        }
    }

    if is_form_day {
        let mut formed = 0usize;
        let parents: Vec<Id> = world
            .clubs
            .iter()
            .filter(|c| {
                Some(c.id) != active_user
                    && c.tier <= 2
                    && !world.is_reserve_club(c.id)
                    && c.finances.balance >= 200_000
                    && club_takeover_freeze(career, c.id).is_none()
                    && career
                        .extra
                        .clubhouse
                        .ai_affiliates
                        .get(&c.id)
                        .map(|v| domestic_feeder_count(v))
                        .unwrap_or(0)
                        < 2
            })
            .map(|c| c.id)
            .collect();

        for parent in parents {
            if formed >= 2 {
                break;
            }
            let mut rng = Rng::new(career.seed ^ hash_str(&format!("ai-aff-form-{parent}-{today}")));
            if !rng.chance(0.08) {
                continue;
            }
            let mut cands: Vec<(u8, u8, Id)> = world
                .clubs
                .iter()
                .filter(|f| {
                    Some(f.id) != active_user
                        && valid_feeder_pair(world, parent, f.id)
                        && !career
                            .extra
                            .clubhouse
                            .ai_affiliates
                            .get(&parent)
                            .is_some_and(|v| v.iter().any(|a| a.club == f.id))
                        && senior_affiliates_of(career, f.id).is_empty()
                })
                .map(|f| (training_level_of(world, career, f.id), f.reputation, f.id))
                .collect();
            if cands.is_empty() {
                continue;
            }
            cands.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
            cands.truncate(5);
            let feeder = rng.pick(&cands).2;
            let fee = affiliate_fee(world, feeder);
            if !world.club(parent).is_some_and(|c| c.finances.balance >= fee * 8) {
                continue;
            }
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == parent) {
                c.finances.balance -= fee;
            }
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == feeder) {
                c.finances.balance += fee;
            }
            if let Some(cs) = career.clubs.get_mut(&parent) {
                cs.ledger.fees_and_bonuses += fee;
            }
            if let Some(cs) = career.clubs.get_mut(&feeder) {
                cs.ledger.commercial += fee;
            }
            career.extra.clubhouse.ai_affiliates.entry(parent).or_default().push(Affiliate {
                club: feeder,
                since: today,
                yearly: fee,
                clauses: AffiliateClauses::default(),
                friendly_year: 0,
            });
            sync_heritage_link(world, parent, feeder, AffiliationKind::Feeder, today.year, FEEDER_TERMS);
            formed += 1;
        }
    }
}

pub fn daily(world: &mut World, career: &mut Career) {
    if career.seat.at_club() && !career.sacked {
        let club = career.club_id;
        if career.extra.clubhouse.naming.is_none() {
            if let Some(n) = career.extra.clubhouse.ai_naming.remove(&club) {
                career.extra.clubhouse.naming = Some(n);
                career.extra.clubhouse.naming_club = club;
            }
        }
        if career.seat.owner {
            career.extra.clubhouse.ai_bids.retain(|b| b.club != club);
        } else if let Some(pos) = career.extra.clubhouse.ai_bids.iter().position(|b| b.club == club) {
            let b = career.extra.clubhouse.ai_bids.remove(pos);
            if career.extra.clubhouse.takeover.is_none() {
                career.extra.clubhouse.takeover = Some(Bid {
                    name: b.name,
                    kind: b.kind,
                    style: b.style,
                    announced: b.announced,
                    completes: b.completes,
                    wants_own_manager: false,
                });
            }
        }
    }

    // AI clubs across the football world can change hands, sell naming rights, and work their affiliate links regardless of the user's seat.
    archive_user_naming_if_inactive(career);
    tick_ai_takeovers(world, career);
    tick_ai_naming(world, career);
    tick_ai_affiliates(world, career);

    if !career.seat.at_club() || career.sacked {
        return;
    }
    let today = career.date;
    let club = career.club_id;
    tick_affiliate_search(world, career);
    prune_first_options(world, career);
    if career.extra.clubhouse.vision.is_empty() || career.extra.clubhouse.vision_club != club {
        career.extra.clubhouse.vision = pick_vision(world, career);
        career.extra.clubhouse.vision_club = club;
    }
    // Takeovers: never while the player owns the club.
    if career.seat.owner {
        career.extra.clubhouse.takeover = None;
        career.extra.clubhouse.probation = None;
        return;
    }
    if let Some(bid) = career.extra.clubhouse.takeover.clone() {
        if bid.completes <= today {
            career.extra.clubhouse.takeover = None;
            let mut rng = Rng::new(career.seed ^ hash_str(&format!("takeover-end-{}", bid.announced)));
            if rng.chance(0.65) {
                complete_takeover_for_club(world, career, club, &bid.name, bid.kind, bid.style, bid.announced, bid.wants_own_manager);
            } else {
                career.extra.clubhouse.cooldown_until = Some(today.add_days(180));
                let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
                news::club_story(
                    world,
                    career,
                    news::Category::Club,
                    &format!("{cname} takeover collapses"),
                    &format!("Talks with {} have ended without a deal. The transfer freeze is lifted and the club stays in the same hands.", bid.name),
                    4,
                );
                career.message(
                    "Board",
                    "Takeover talks over",
                    format!("The talks with {} have ended without a deal. The transfer freeze has been lifted and nothing changes.", bid.name),
                );
            }
        }
    } else if today.day == 1 {
        let chance = monthly_takeover_chance(world, career, club);
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("takeover-{today}")));
        if chance > 0.0 && rng.chance(chance) {
            let (name, kind, style) = pick_bidder(world, career, club, &mut rng);
            let conf = career.clubs.get(&club).map(|cs| cs.board_confidence).unwrap_or(55.0);
            let wants_own_manager = career.seat.manager && !career.seat.owner && rng.chance(wants_own_manager_chance(style, conf));
            let completes = today.add_days(i64::from(rng.range_u32(21, 50)));
            career.extra.clubhouse.takeover = Some(Bid {
                name: name.to_string(),
                kind,
                style,
                announced: today,
                completes,
                wants_own_manager,
            });
            let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
            let rumour = if wants_own_manager {
                " Reports suggest the prospective buyers are already sounding out their own managerial candidates."
            } else {
                ""
            };
            news::club_story(
                world,
                career,
                news::Category::Club,
                &format!("Takeover talks at {cname}"),
                &format!("{} is in talks to buy {cname}. Paid signings are frozen while discussions continue.{rumour}", capital(name)),
                4,
            );
            career.message(
                "Board",
                "Takeover talks",
                format!(
                    "You should hear this from us first: {name} ({}) is in talks to buy the club. We expect a decision by {completes}. Paid transfer signings and major facility approvals are paused until talks conclude.{rumour}",
                    style.label()
                ),
            );
        }
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The season's end: resolve probation and archive inactive user naming.
/// Next season's naming-rights installments and affiliate fees run in
/// [`new_season`] once the new season's ledgers have been reset.
pub fn season_end(world: &mut World, career: &mut Career) {
    archive_user_naming_if_inactive(career);
    if !career.seat.at_club() {
        return;
    }
    let club = career.club_id;
    // Resolve a probation spell at season end if at least half of it was played.
    if !career.sacked {
        if let Some(p) = career.extra.clubhouse.probation.clone() {
            if p.matches_played >= 3 {
                career.extra.clubhouse.probation = None;
                let conf = career.clubs.get(&club).map(|cs| cs.board_confidence).unwrap_or(50.0);
                let scaled_target = ((u16::from(p.target_points) * u16::from(p.matches_played)) / u16::from(p.matches_required.max(1))) as u8;
                let passed = p.points_earned >= scaled_target || conf >= p.min_confidence;
                finish_probation(world, career, p, passed);
            }
        }
    }
}

fn archive_user_affiliates_if_inactive(career: &mut Career) {
    if can_manage_affiliates(career) {
        return;
    }
    let old_club = if career.extra.clubhouse.affiliates_club != 0 {
        career.extra.clubhouse.affiliates_club
    } else {
        career.club_id
    };
    if old_club != 0 {
        let links = std::mem::take(&mut career.extra.clubhouse.affiliates);
        if !links.is_empty() {
            career.extra.clubhouse.ai_affiliates.insert(old_club, links);
        }
        if let Some(d) = career.extra.clubhouse.affiliate_asked.take() {
            career.extra.clubhouse.ai_affiliate_asked.insert(old_club, d);
        }
    } else {
        career.extra.clubhouse.affiliates.clear();
        career.extra.clubhouse.affiliate_asked = None;
    }
    career.extra.clubhouse.affiliates_club = 0;
}

/// Renews a club's affiliate links at season rollover, dropping any whose
/// division separation has collapsed (promotion/relegation) or that cannot be
/// afforded, syncing `heritage.affiliations`, and messaging the user club.
fn renew_affiliates_for(world: &mut World, career: &mut Career, parent: Id, links: Vec<Affiliate>, is_user: bool) -> Vec<Affiliate> {
    let mut kept = Vec::with_capacity(links.len());
    for a in links {
        let is_special_intl = a.clauses.work_permit_bridge || a.clauses.commercial_merch;
        let hkind = if is_special_intl {
            AffiliationKind::Affiliate
        } else {
            AffiliationKind::Feeder
        };
        let Some(other_club) = world.club(a.club).cloned() else {
            remove_heritage_link(world, parent, a.club, hkind);
            continue;
        };
        let Some(me_club) = world.club(parent).cloned() else {
            continue;
        };
        let junior_is_user = !is_user && can_manage_affiliates(career) && a.club == career.club_id;
        let invalid = if is_special_intl {
            other_club.nation.is_empty()
                || other_club.nation == me_club.nation
                || world.is_reserve_club(parent)
                || world.is_reserve_club(a.club)
                || is_rival(world, parent, a.club)
        } else {
            // Domestic loan feeders require division separation to still hold after promotion / relegation.
            other_club.nation != me_club.nation
                || other_club.tier <= me_club.tier
                || world.is_reserve_club(parent)
                || world.is_reserve_club(a.club)
                || is_rival(world, parent, a.club)
        };
        if invalid {
            remove_heritage_link(world, parent, a.club, hkind);
            if is_user {
                let why = if !is_special_intl && other_club.tier <= me_club.tier {
                    format!(
                        "Our partnership with {} has ended automatically because both clubs are no longer separated by division.",
                        other_club.name
                    )
                } else {
                    format!("Our partnership with {} is no longer eligible and has been ended.", other_club.name)
                };
                career.message("Board", "Affiliate link ended", why);
            } else if junior_is_user {
                let why = if !is_special_intl && other_club.tier <= me_club.tier {
                    format!(
                        "Our senior affiliation with {} has ended automatically because both clubs are no longer separated by division.",
                        me_club.name
                    )
                } else {
                    format!("Our senior affiliation with {} is no longer eligible and has been ended.", me_club.name)
                };
                career.message("Board", "Senior affiliate link ended", why);
            }
            continue;
        }
        let can_pay = if is_user && career.seat.owner {
            owner_covers_club(world, career, parent, a.yearly)
        } else {
            world.club(parent).is_some_and(|c| c.finances.balance >= a.yearly)
        };
        if !can_pay {
            remove_heritage_link(world, parent, a.club, hkind);
            if is_user {
                career.message(
                    "Board",
                    "Affiliate link ended",
                    format!(
                        "The club could not afford the {} yearly renewal fee for {}, so the affiliation has lapsed.",
                        market::money(a.yearly),
                        other_club.name
                    ),
                );
            } else if junior_is_user {
                career.message(
                    "Board",
                    "Senior affiliate link ended",
                    format!(
                        "{} could not cover the {} yearly renewal fee, so our senior affiliation with them has lapsed.",
                        me_club.name,
                        market::money(a.yearly)
                    ),
                );
            }
            continue;
        }
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == parent) {
            c.finances.balance -= a.yearly;
        }
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == a.club) {
            c.finances.balance += a.yearly;
        }
        if let Some(cs) = career.clubs.get_mut(&parent) {
            cs.ledger.fees_and_bonuses += a.yearly;
        }
        if let Some(cs) = career.clubs.get_mut(&a.club) {
            cs.ledger.commercial += a.yearly;
        }
        kept.push(a);
    }
    kept
}

/// Start of the new season (after ledgers are cleared and `career.season.year`
/// has advanced): pay the new season's stadium naming-rights installments (or
/// revert expired grounds) and renew affiliate fees into the new season's books.
pub fn new_season(world: &mut World, career: &mut Career) {
    seed_affiliates_from_heritage(world, career);
    archive_user_naming_if_inactive(career);
    archive_user_affiliates_if_inactive(career);
    let year = career.season.year;
    let user_active = (career.seat.at_club() && !career.sacked).then_some(career.club_id);
    let user_aff_active = can_manage_affiliates(career).then_some(career.club_id);

    // AI stadium naming-rights contracts: pay this season's fee, or revert the ground's name.
    let ai_entries: Vec<(Id, Naming)> = career.extra.clubhouse.ai_naming.iter().map(|(&c, n)| (c, n.clone())).collect();
    for (ai_club, n) in ai_entries {
        if Some(ai_club) == user_active {
            continue;
        }
        if year >= n.until {
            let sid = world.club(ai_club).map(|c| c.stadium_id).unwrap_or(0);
            if let Some(s) = world.stadiums.iter_mut().find(|s| s.id == sid) {
                s.name = n.old_name.clone();
            }
            career.extra.clubhouse.ai_naming.remove(&ai_club);
        } else {
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == ai_club) {
                c.finances.balance += n.yearly;
            }
            if let Some(cs) = career.clubs.get_mut(&ai_club) {
                cs.ledger.sponsorship += n.yearly;
            }
        }
    }

    // AI club affiliations: renew or lapse cleanly on promotion/relegation or funds.
    let ai_aff_entries: Vec<(Id, Vec<Affiliate>)> = career.extra.clubhouse.ai_affiliates.iter().map(|(&c, v)| (c, v.clone())).collect();
    for (ai_club, links) in ai_aff_entries {
        if Some(ai_club) == user_aff_active {
            continue;
        }
        let kept = renew_affiliates_for(world, career, ai_club, links, false);
        if kept.is_empty() {
            career.extra.clubhouse.ai_affiliates.remove(&ai_club);
        } else {
            career.extra.clubhouse.ai_affiliates.insert(ai_club, kept);
        }
    }

    if !career.seat.at_club() || career.sacked {
        return;
    }
    let club = career.club_id;
    // Naming rights: this season's payment, or the name comes back.
    if let Some(n) = career.extra.clubhouse.naming.clone() {
        if year >= n.until {
            let sid = world.club(club).map(|c| c.stadium_id).unwrap_or(0);
            if let Some(s) = world.stadiums.iter_mut().find(|s| s.id == sid) {
                s.name = n.old_name.clone();
            }
            career.extra.clubhouse.naming = None;
            career.extra.clubhouse.naming_club = 0;
            career.message(
                "Commercial director",
                "Naming rights ended",
                format!("The deal with {} has run out. The ground is {} again.", n.sponsor, n.old_name),
            );
        } else {
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                c.finances.balance += n.yearly;
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.sponsorship += n.yearly;
            }
        }
    }
    // User club affiliates: check division separation & renew (owner may cover shortfall).
    if can_manage_affiliates(career) {
        let links = std::mem::take(&mut career.extra.clubhouse.affiliates);
        let kept = renew_affiliates_for(world, career, club, links, true);
        career.extra.clubhouse.affiliates = kept;
        career.extra.clubhouse.affiliates_club = if career.extra.clubhouse.affiliates.is_empty() && career.extra.clubhouse.affiliate_asked.is_none() {
            0
        } else {
            club
        };
    }
}

/// The new club's business is its own; world takeover history, AI sagas,
/// AI stadium naming-rights contracts, and per-club affiliations continue.
pub fn reset(career: &mut Career) {
    let past = std::mem::take(&mut career.extra.clubhouse.takeovers);
    let mut ai_bids = std::mem::take(&mut career.extra.clubhouse.ai_bids);
    let mut ai_cooldowns = std::mem::take(&mut career.extra.clubhouse.ai_cooldowns);
    let world_takeovers = std::mem::take(&mut career.extra.clubhouse.world_takeovers);
    let mut ai_naming = std::mem::take(&mut career.extra.clubhouse.ai_naming);
    let old_naming = career.extra.clubhouse.naming.take();
    let old_naming_club = career.extra.clubhouse.naming_club;
    let mut ai_affiliates = std::mem::take(&mut career.extra.clubhouse.ai_affiliates);
    let mut ai_affiliate_asked = std::mem::take(&mut career.extra.clubhouse.ai_affiliate_asked);
    let ai_partners = std::mem::take(&mut career.extra.clubhouse.ai_partners);
    let affiliates_seeded = career.extra.clubhouse.affiliates_seeded;
    let old_affiliates = std::mem::take(&mut career.extra.clubhouse.affiliates);
    let old_affiliates_club = career.extra.clubhouse.affiliates_club;
    let old_affiliate_asked = career.extra.clubhouse.affiliate_asked.take();
    let club = career.club_id;
    let promoted_naming = match old_naming {
        Some(n) if old_naming_club == club => Some(n),
        Some(n) => {
            if old_naming_club != 0 {
                ai_naming.insert(old_naming_club, n);
            }
            ai_naming.remove(&club)
        }
        None => ai_naming.remove(&club),
    };
    let naming_club = if promoted_naming.is_some() { club } else { 0 };
    let promoted_affiliates = if old_affiliates_club == club {
        old_affiliates
    } else {
        if old_affiliates_club != 0 {
            if old_affiliates.is_empty() {
                ai_affiliates.remove(&old_affiliates_club);
            } else {
                ai_affiliates.insert(old_affiliates_club, old_affiliates);
            }
        }
        ai_affiliates.remove(&club).unwrap_or_default()
    };
    let promoted_affiliate_asked = if old_affiliates_club == club {
        old_affiliate_asked
    } else {
        if old_affiliates_club != 0 {
            if let Some(d) = old_affiliate_asked {
                ai_affiliate_asked.insert(old_affiliates_club, d);
            }
        }
        ai_affiliate_asked.remove(&club)
    };
    let affiliates_club = if !promoted_affiliates.is_empty() || promoted_affiliate_asked.is_some() { club } else { 0 };
    let promoted = if !career.seat.owner {
        ai_bids.iter().position(|b| b.club == club).map(|i| {
            let b = ai_bids.remove(i);
            Bid {
                name: b.name,
                kind: b.kind,
                style: b.style,
                announced: b.announced,
                completes: b.completes,
                wants_own_manager: false,
            }
        })
    } else {
        ai_bids.retain(|b| b.club != club);
        None
    };
    let cooldown_until = ai_cooldowns.remove(&club);
    career.extra.clubhouse = ClubHouse {
        naming: promoted_naming,
        naming_club,
        ai_naming,
        affiliates: promoted_affiliates,
        affiliates_club,
        ai_affiliates,
        affiliate_asked: promoted_affiliate_asked,
        ai_affiliate_asked,
        ai_partners,
        affiliates_seeded,
        takeover: promoted,
        takeovers: past,
        cooldown_until,
        ai_bids,
        ai_cooldowns,
        world_takeovers,
        ..Default::default()
    };
}

fn ownership_badge(career: &Career) -> usize {
    usize::from(career.extra.clubhouse.takeover.is_some()) + usize::from(career.extra.clubhouse.probation.is_some())
}

fn affiliates_badge(career: &Career) -> usize {
    usize::from(career.extra.clubhouse.affiliate_search.as_ref().is_some_and(|s| s.done)) + career.extra.clubhouse.first_options.len()
}

pub fn badge(career: &Career) -> usize {
    ownership_badge(career) + affiliates_badge(career)
}

pub fn page(world: &World, career: &Career) -> Page {
    let h = &career.extra.clubhouse;
    let club = career.club_id;
    let c = world.club(club);
    // Projection.
    let p = projection(world, career);
    let rows = p
        .rows
        .iter()
        .map(|(label, now, full)| {
            row(vec![
                cell(*label),
                cell(market::money(*now)).tone(if *now < 0 { "bad" } else { "" }),
                cell(market::money(*full)).tone(if *full < 0 { "bad" } else { "" }),
            ])
        })
        .collect();
    let money_tab = vec![
        facts(
            "Where the season is heading",
            vec![
                fact("In the bank now", market::money(p.balance)).tone(if p.balance < 0 { "bad" } else { "" }),
                fact("Expected at the season's end", market::money(p.end_balance))
                    .tone(if p.end_balance < 0 { "bad" } else { "good" })
                    .tip("Today's balance plus what the rest of the season should bring in and cost, at the rate so far."),
                fact("Weeks played and left", format!("{} and {}", p.weeks_done, p.weeks_left)),
            ],
        ),
        table("The season's books", &["", "So far", "Full season at this rate"], rows, ""),
        note(
            "Weekly lines run on at the rate so far. The gate follows the home games still to play. Transfers and prize money are counted only as they stand.",
        ),
    ];
    // Budgets.
    let fin = c.map(|c| c.finances.clone());
    let wages = market::weekly_wages(world, club);
    let spare = fin.as_ref().map(|f| f.wage_budget_weekly - wages.0 - wages.1).unwrap_or(0);
    let can_shift = (career.seat.trades() || career.seat.owner) && !career.sacked;
    let mut budget_tab = vec![
        facts(
            "Budgets",
            vec![
                fact("Transfer budget", market::money(fin.as_ref().map(|f| f.transfer_budget).unwrap_or(0))),
                fact("Wage budget", format!("{} a week", market::money(fin.as_ref().map(|f| f.wage_budget_weekly).unwrap_or(0)))),
                fact("Wages paid", format!("{} a week", market::money(wages.0 + wages.1))),
                fact("Wage budget unspent", format!("{} a week", market::money(spare))).tone(if spare < 0 { "bad" } else { "" }),
            ],
        ),
        note(format!(
            "Money can be moved between the two budgets: {} of transfer budget is worth {} a week of wages, and back again.",
            market::money(WAGE_TO_TRANSFER()),
            market::money(1)
        )),
    ];
    if can_shift {
        budget_tab.push(crate::career::pages::actions(
            "",
            vec![
                act("Move transfer budget into wages", "to_wages").input(money_input(
                    "amount",
                    "Transfer budget to give up",
                    (fin.as_ref().map(|f| f.transfer_budget).unwrap_or(0) / 4).max(0),
                )),
                act("Move wage budget into transfers", "to_transfers")
                    .input(money_input("amount", "Weekly wage budget to give up", spare.max(0) / 2))
                    .off((spare <= 0).then(|| "None of the wage budget is unspent.".to_string())),
            ],
        ));
    }
    // Season tickets: an estimate from the supporters' make-up.
    let culture = c.map(|c| c.record.supporters.culture.clone()).unwrap_or_default();
    let cap = c.and_then(|c| world.stadium(c.stadium_id)).map(|s| s.capacity).unwrap_or(0);
    let home: Vec<u32> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.home == club && f.kind == FixtureKind::League)
        .filter_map(|f| f.result.as_ref().map(|r| r.attendance))
        .collect();
    let avg = if home.is_empty() { c.map(|c| c.record.supporters.average_attendance).unwrap_or(0) } else { home.iter().sum::<u32>() / home.len() as u32 };
    let loyal = u32::from(culture.hardcore_pct) + u32::from(culture.core_pct) + u32::from(culture.family_pct) / 2;
    let holders = (avg * loyal.clamp(20, 80) / 100).min(cap);
    let price = career.clubs.get(&club).map(|x| x.ticket_price).unwrap_or_else(|| crate::career::economy::normal_ticket(world, club));
    budget_tab.push(facts(
        "The gate",
        vec![
            fact("Average home league crowd", avg.to_string()),
            fact("Season-ticket holders (estimate)", holders.to_string())
                .tip("Worked out from the share of committed supporters. Shown for information: gate income is still counted match by match."),
            fact("Match-by-match buyers", avg.saturating_sub(holders).to_string()),
            fact("Ticket price", market::money(price)),
            fact("Stadium capacity", cap.to_string()),
        ],
    ));
    // Naming rights.
    let mut naming_tab: Vec<Block> = Vec::new();
    match &h.naming {
        Some(n) => naming_tab.push(facts(
            "Naming rights",
            vec![
                fact("Sponsor", n.sponsor.clone()),
                fact("Paid each year", market::money(n.yearly)),
                fact("Runs until", format!("the end of the {}/{} season", n.until - 1, n.until % 100)),
                fact("The ground's own name", n.old_name.clone()),
            ],
        )),
        None => {
            let (sponsor, yearly) = naming_offer(world, career);
            naming_tab.push(note(format!("{sponsor} would pay {} a year to put its name on the ground. The money is paid each summer. Supporters, the most committed above all, will not like it.", market::money(yearly))));
            let who = career.seat.owner || career.seat.director;
            naming_tab.push(crate::career::pages::actions(
                "",
                vec![act("Sell the naming rights", "naming")
                    .input(select(
                        "years",
                        "For how long",
                        vec![("3".into(), "3 years".into()), ("5".into(), "5 years".into()), ("10".into(), "10 years".into())],
                        "5",
                    ))
                    .confirm("The stadium takes the sponsor's name for the length of the deal. Sell?")
                    .off((!who).then(|| "The owner or the director of football decides this.".to_string()))],
            ));
        }
    }
    // Affiliates.
    let mut aff_tab: Vec<Block> = vec![note(
        "Manage senior and junior affiliate links: ask the board to find a partner for youth loans, a senior affiliate, or scouting reach. Agreements cover 0%-wage youth loans, first-option matching bids, and an annual pre-season friendly.",
    )];
    let can_aff = can_manage_affiliates(career);
    let can_trade = career.seat.trades() && career.seat.person.is_none() && !career.sacked;
    let frozen = takeover_freeze(career).is_some();
    let aff_off = if !can_aff {
        Some("Only someone running the club can manage affiliations.".to_string())
    } else if frozen {
        Some("Club partnerships are frozen while takeover talks are underway.".to_string())
    } else {
        None
    };

    // 1) Active first-option matching-bid notices.
    if !h.first_options.is_empty() {
        let rows = h
            .first_options
            .iter()
            .map(|f| {
                let mut r = row(vec![
                    pcell(world, f.player_id),
                    ccell(world, f.seller),
                    ccell(world, f.rival_buyer),
                    cell(market::money(f.fee)),
                    cell(f.expires.to_string()),
                ]);
                if can_trade {
                    r = r
                        .act(
                            act("Match bid", "match_first_option")
                                .arg("player", f.player_id)
                                .confirm(format!("Match the {} bid for {} under your first-option clause?", market::money(f.fee), f.player_name)),
                        )
                        .act(act("Decline", "decline_first_option").arg("player", f.player_id).danger());
                }
                r
            })
            .collect();
        aff_tab.push(table(
            "First-option rights triggered",
            &["Player", "Affiliate", "Rival bidder", "Accepted fee", "Expires"],
            rows,
            "",
        ));
    }

    // 2) FM Board affiliate search / shortlist workflow.
    match &h.affiliate_search {
        Some(search) if !search.done => {
            aff_tab.push(toned(
                format!(
                    "Board search in progress ({}): recommendations are expected by {}.",
                    search.purpose.label(),
                    search.ready_on
                ),
                "good",
            ));
            aff_tab.push(crate::career::pages::actions(
                "",
                vec![act("Cancel board search", "cancel_search").danger().off(aff_off.clone())],
            ));
        }
        Some(search) => {
            let fee_heading = if search.purpose == AffiliatePurpose::SeniorAffiliate { "Yearly income" } else { "Yearly fee" };
            let rows = search
                .candidates
                .iter()
                .map(|cand| {
                    let div = world
                        .club(cand.club)
                        .and_then(|cl| world.competition(cl.competition_id))
                        .map(|k| k.name.clone())
                        .unwrap_or_default();
                    row(vec![
                        ccell(world, cand.club),
                        cell(div),
                        cell(crate::career::facilities::level_name(cand.training_level)),
                        cell(market::money(cand.yearly)),
                        cell(cand.fit_note.clone()),
                    ])
                    .act(
                        act("Agree link", "pick_affiliate")
                            .arg("club", cand.club)
                            .confirm(format!("Confirm this {} partnership?", search.purpose.label().to_ascii_lowercase()))
                            .off(aff_off.clone()),
                    )
                })
                .collect();
            aff_tab.push(table(
                &format!("Board shortlist — {}", search.purpose.label()),
                &["Club", "Division", "Training", fee_heading, "Terms & fit"],
                rows,
                "No suitable candidates found.",
            ));
            aff_tab.push(crate::career::pages::actions(
                "",
                vec![act("Dismiss shortlist", "cancel_search").danger().off(aff_off.clone())],
            ));
        }
        None => {
            let my_tier = c.map(|x| x.tier).unwrap_or(1);
            let has_senior = !senior_affiliates_of(career, club).is_empty();
            let has_wp = h.affiliates.iter().any(|a| a.clauses.work_permit_bridge);
            let has_comm = h.affiliates.iter().any(|a| a.clauses.commercial_merch);
            let multi_nation = world.nations.len() > 1;
            let mut req_acts = Vec::new();
            if domestic_feeder_count(&h.affiliates) < 2 {
                req_acts.push(
                    act("Ask board: domestic loan feeder", "search_affiliate")
                        .arg("purpose", AffiliatePurpose::DomesticLoans.key())
                        .confirm("Ask the board to find a lower-division loan affiliate?")
                        .off(aff_off.clone()),
                );
            }
            if my_tier > 1 && !has_senior {
                req_acts.push(
                    act("Ask board: senior affiliate", "search_affiliate")
                        .arg("purpose", AffiliatePurpose::SeniorAffiliate.key())
                        .confirm("Ask the board to find a higher-division senior affiliate?")
                        .off(aff_off.clone()),
                );
            }
            if career.scouting.partners.len() < crate::career::scouting::tune::club::MAX_PARTNERS() {
                req_acts.push(
                    act("Ask board: scouting & youth partner", "search_affiliate")
                        .arg("purpose", AffiliatePurpose::ScoutingYouth.key())
                        .confirm("Ask the board to find a scouting & youth partner club?")
                        .off(aff_off.clone()),
                );
            }
            if multi_nation && !has_wp {
                req_acts.push(
                    act("Ask board: work-permit bridge", "search_affiliate")
                        .arg("purpose", AffiliatePurpose::WorkPermit.key())
                        .confirm("Ask the board to find a foreign club where players can play without a work permit and gain citizenship?")
                        .off(aff_off.clone()),
                );
            }
            if multi_nation && my_tier <= 2 && !has_comm {
                req_acts.push(
                    act("Ask board: commercial affiliate", "search_affiliate")
                        .arg("purpose", AffiliatePurpose::Commercial.key())
                        .confirm("Ask the board to find an overseas commercial & merchandising partner club?")
                        .off(aff_off.clone()),
                );
            }
            if !req_acts.is_empty() {
                aff_tab.push(crate::career::pages::actions("Board affiliation requests", req_acts));
            }
        }
    }

    // 3) Senior Affiliates (when managing a lower/mid-tier club linked to a parent).
    let year = career.season.year;
    let arranged_friendlies = super::preseason::friendlies(career);
    let friendly_status = |other: Id, recorded_year: i32| -> (bool, String) {
        if let Some(f) = arranged_friendlies.iter().find(|f| (f.home == club && f.away == other) || (f.home == other && f.away == club)) {
            if f.result.is_some() {
                (true, format!("Played ({})", f.date))
            } else {
                (true, format!("Arranged for {}", f.date))
            }
        } else if recorded_year == year {
            (true, "Arranged this season".into())
        } else {
            (false, "Not arranged yet".into())
        }
    };

    for (parent, a) in senior_affiliates_of(career, club) {
        let pname = world.club(parent).map(|x| x.name.clone()).unwrap_or_default();
        let tr = training_level_of(world, career, parent);
        let (has_fr, fr_label) = friendly_status(parent, a.friendly_year);
        aff_tab.push(facts(
            &format!("Senior affiliate: {pname}"),
            vec![
                fact("Since", a.since.to_string()),
                fact("Annual income", market::money(a.yearly)).tone("good"),
                fact("Their division", world.club(parent).and_then(|x| world.competition(x.competition_id)).map(|k| k.name.clone()).unwrap_or_default()),
                fact("Their training", crate::career::facilities::level_name(tr)),
                fact("Annual home friendly", fr_label),
            ],
        ));
        let loan_rows: Vec<_> = parent_loan_candidates(world, career, parent)
            .into_iter()
            .map(|p| {
                let will = loan_willingness(world, parent, club, p);
                let mut r = row(vec![
                    pcell(world, p.id),
                    cell(format!("{:?}", p.position)),
                    cell(world.age(&p.person).to_string()),
                    cell(will.label()).tone(will.tone()),
                ]);
                if can_trade {
                    r = r.act(
                        act("Request free loan", "parent_loan")
                            .arg("player", p.id)
                            .arg("parent", parent)
                            .confirm(format!("Bring {} in on loan from {pname} for 0% wages?", p.person.full_name()))
                            .off((will == LoanWillingness::Refuses).then(|| "He is not willing to drop down to this level.".to_string())),
                    );
                }
                r
            })
            .collect();
        aff_tab.push(table(
            &format!("Available U23 loans from {pname} (0% wages)"),
            &["Player", "Pos", "Age", "Interest"],
            loan_rows,
            "No surplus U23 players currently available from your senior affiliate.",
        ));
        let mut s_acts = Vec::new();
        if a.clauses.annual_friendly && !has_fr {
            s_acts.push(
                act("Arrange annual home friendly", "affiliate_friendly")
                    .arg("club", parent)
                    .confirm(format!("Arrange a home friendly against {pname} (you keep 100% of gate receipts)?"))
                    .off(aff_off.clone()),
            );
        }
        s_acts.push(
            act("End senior link", "unlink_senior")
                .arg("club", parent)
                .danger()
                .confirm("End the senior affiliation?")
                .off(aff_off.clone()),
        );
        aff_tab.push(crate::career::pages::actions("", s_acts));
    }

    // 4) Affiliated clubs (domestic loan feeders, work-permit bridge, commercial partner).
    let my_nation = c.map(|x| x.nation.as_str()).unwrap_or("");
    let young: Vec<&Player> = {
        let mut v: Vec<&Player> = world
            .squad(club)
            .filter(|p| p.loan.is_none() && p.contract.is_some() && world.age(&p.person) <= 23 && world.age(&p.person) >= 17)
            .collect();
        v.sort_by(|a, b| b.ability.cmp(&a.ability).then(world.age(&a.person).cmp(&world.age(&b.person))).then(a.id.cmp(&b.id)));
        v.truncate(25);
        v
    };
    for a in &h.affiliates {
        let aclub = world.club(a.club);
        let aname = aclub.map(|x| x.name.clone()).unwrap_or_default();
        let tr = training_level_of(world, career, a.club);
        let (has_fr, fr_label) = friendly_status(a.club, a.friendly_year);
        let role_label = if a.clauses.work_permit_bridge {
            "Work-permit bridge"
        } else if a.clauses.commercial_merch {
            "Commercial & merchandising"
        } else {
            "Domestic loan feeder"
        };
        let mut f_items = vec![
            fact("Type", role_label),
            fact("Since", a.since.to_string()),
            fact("Costs each year", market::money(a.yearly)),
            fact("Their division", aclub.and_then(|cl| world.competition(cl.competition_id)).map(|k| k.name.clone()).unwrap_or_default()),
        ];
        if let Some(ac) = aclub {
            if !ac.nation.is_empty() && ac.nation != my_nation {
                f_items.push(fact("Nation", world.nation_name(&ac.nation)));
            }
            if a.clauses.work_permit_bridge {
                let yrs = super::registration::naturalisation_years(world, &ac.nation);
                f_items.push(fact("Citizenship residency", format!("{yrs} years")));
            }
        }
        if a.clauses.commercial_merch {
            let pct = ((commercial_affiliate_boost(world, career, club) - 1.0) * 100.0).round() as i64;
            f_items.push(fact("Shop & merch boost", format!("+{pct}% weekly")).tone("good"));
        } else {
            f_items.push(fact("Training facilities", crate::career::facilities::level_name(tr)));
            f_items.push(fact("First option", if a.clauses.first_option { "Active" } else { "None" }));
        }
        if a.clauses.annual_friendly {
            f_items.push(fact("Annual away friendly", fr_label));
        }
        aff_tab.push(facts(&aname, f_items));

        if a.clauses.loans {
            // Players currently on loan at this affiliate, with direct Recall action.
            let on_loan_rows: Vec<_> = world
                .squad(a.club)
                .filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == club))
                .map(|p| {
                    let s = career.players.get(&p.id);
                    let avg_rating = s
                        .filter(|st| st.apps > 0)
                        .map(|st| format!("{:.2}", st.rating_sum / f32::from(st.apps)))
                        .unwrap_or_else(|| "-".into());
                    let mut r = row(vec![
                        pcell(world, p.id),
                        cell(s.map(|st| st.apps.to_string()).unwrap_or_else(|| "0".into())),
                        cell(s.map(|st| st.goals.to_string()).unwrap_or_else(|| "0".into())),
                        cell(avg_rating),
                    ]);
                    if can_trade {
                        r = r.act(
                            act("Recall", "recall_affiliate")
                                .arg("player", p.id)
                                .confirm(format!("Recall {} from his loan at {aname}?", p.person.full_name())),
                        );
                    }
                    r
                })
                .collect();
            if !on_loan_rows.is_empty() {
                aff_tab.push(table("Players currently on loan there", &["Player", "Apps", "Goals", "Avg rating"], on_loan_rows, ""));
            }

            let loan_pool: Vec<&Player> = if a.clauses.work_permit_bridge {
                let mut v: Vec<&Player> = world
                    .squad(club)
                    .filter(|p| {
                        let age = world.age(&p.person);
                        p.loan.is_none()
                            && p.contract.is_some()
                            && ((17..=23).contains(&age) || ((17..=28).contains(&age) && !super::registration::domestic(world, p, my_nation)))
                    })
                    .collect();
                v.sort_by(|x, y| y.ability.cmp(&x.ability).then(world.age(&x.person).cmp(&world.age(&y.person))).then(x.id.cmp(&y.id)));
                v.truncate(25);
                v
            } else {
                young.clone()
            };

            let rows = loan_pool
                .iter()
                .map(|p| {
                    let needs_permit_loan = a.clauses.work_permit_bridge
                        && !super::registration::domestic(world, p, my_nation)
                        && (career.extra.registration.appeals.get(&p.id) == Some(&false) || !super::registration::eligible(career, p.id));
                    let will = loan_willingness(world, club, a.club, p);
                    let (wlabel, wtone) = if needs_permit_loan {
                        ("Needs permit", "good")
                    } else {
                        (will.label(), will.tone())
                    };
                    let mut r = row(vec![
                        pcell(world, p.id),
                        cell(format!("{:?}", p.position)),
                        cell(world.age(&p.person).to_string()),
                        cell(wlabel).tone(wtone),
                    ]);
                    if can_trade {
                        r = r.act(
                            act("Send on loan", "send")
                                .arg("player", p.id)
                                .arg("to", a.club)
                                .confirm("He goes there until the end of the season; the club keeps paying him. Send him?")
                                .off((!needs_permit_loan && will == LoanWillingness::Refuses).then(|| "He is not willing to drop down to this level.".to_string())),
                        );
                    }
                    r
                })
                .collect();
            let heading = if a.clauses.work_permit_bridge {
                "Players eligible for residency / development loan"
            } else {
                "Young players who could go"
            };
            aff_tab.push(table(heading, &["Player", "Pos", "Age", "Willingness"], rows, "No eligible players to send."));
        }

        let mut j_acts = Vec::new();
        if a.clauses.annual_friendly && !has_fr {
            j_acts.push(
                act("Arrange annual away friendly", "affiliate_friendly")
                    .arg("club", a.club)
                    .confirm(format!("Arrange a pre-season friendly away at {aname}?"))
                    .off(aff_off.clone()),
            );
        }
        j_acts.push(act("End this link", "unlink").arg("club", a.club).danger().confirm("End the partnership?").off(aff_off.clone()));
        aff_tab.push(crate::career::pages::actions("", j_acts));
    }

    // 4b) Multi-club network: Sister clubs (shared ownership or explicit Sister link).
    let sisters = sister_clubs_of(world, club);
    for sid in sisters {
        let sclub = world.club(sid);
        let sname = sclub.map(|x| x.name.clone()).unwrap_or_default();
        let tr = training_level_of(world, career, sid);
        let nation_label = sclub.map(|x| world.nation_name(&x.nation)).unwrap_or_default();
        aff_tab.push(facts(
            &format!("Sister club: {sname}"),
            vec![
                fact("Network", "Multi-club ownership / Sister club").tone("good"),
                fact("Nation", nation_label),
                fact("Division", sclub.and_then(|cl| world.competition(cl.competition_id)).map(|k| k.name.clone()).unwrap_or_default()),
                fact("Training facilities", crate::career::facilities::level_name(tr)),
                fact("Terms", "Shared scouting · 0%-wage youth loans · Free"),
            ],
        ));
        let on_loan_rows: Vec<_> = world
            .squad(sid)
            .filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == club))
            .map(|p| {
                let s = career.players.get(&p.id);
                let avg_rating = s
                    .filter(|st| st.apps > 0)
                    .map(|st| format!("{:.2}", st.rating_sum / f32::from(st.apps)))
                    .unwrap_or_else(|| "-".into());
                let mut r = row(vec![
                    pcell(world, p.id),
                    cell(s.map(|st| st.apps.to_string()).unwrap_or_else(|| "0".into())),
                    cell(s.map(|st| st.goals.to_string()).unwrap_or_else(|| "0".into())),
                    cell(avg_rating),
                ]);
                if can_trade {
                    r = r.act(
                        act("Recall", "recall_affiliate")
                            .arg("player", p.id)
                            .confirm(format!("Recall {} from his loan at {sname}?", p.person.full_name())),
                    );
                }
                r
            })
            .collect();
        if !on_loan_rows.is_empty() {
            aff_tab.push(table("Players currently on loan at sister club", &["Player", "Apps", "Goals", "Avg rating"], on_loan_rows, ""));
        }
        let rows = young
            .iter()
            .map(|p| {
                let will = loan_willingness(world, club, sid, p);
                let mut r = row(vec![
                    pcell(world, p.id),
                    cell(format!("{:?}", p.position)),
                    cell(world.age(&p.person).to_string()),
                    cell(will.label()).tone(will.tone()),
                ]);
                if can_trade {
                    r = r.act(
                        act("Send on loan", "send")
                            .arg("player", p.id)
                            .arg("to", sid)
                            .confirm(format!("Send {} on a 0%-wage loan to sister club {sname}?", p.person.full_name()))
                            .off((will == LoanWillingness::Refuses).then(|| "He is not willing to make this loan move.".to_string())),
                    );
                }
                r
            })
            .collect();
        aff_tab.push(table(
            &format!("Young players who could go to {sname}"),
            &["Player", "Pos", "Age", "Willingness"],
            rows,
            "No young players to send.",
        ));
    }

    // 5) Direct nomination table (Owner, DoF, or high-trust managers).
    if domestic_feeder_count(&h.affiliates) < 2 && direct_nomination_allowed(career) {
        let rows = affiliate_options(world, career)
            .into_iter()
            .map(|id| {
                let tr = training_level_of(world, career, id);
                let avg = squad_avg_ability(world, id);
                row(vec![
                    ccell(world, id),
                    cell(world.club(id).and_then(|c| world.competition(c.competition_id)).map(|k| k.name.clone()).unwrap_or_default()),
                    cell(crate::career::facilities::level_name(tr)),
                    cell(avg.to_string()),
                    cell(market::money(affiliate_fee(world, id))),
                ])
                .act(
                    act("Propose a link", "link")
                        .arg("club", id)
                        .confirm(if career.seat.owner {
                            "Agree the partnership?"
                        } else {
                            "Ask the board to agree this partnership?"
                        })
                        .off(aff_off.clone()),
                )
            })
            .collect();
        aff_tab.push(table(
            "Nominate a domestic loan affiliate directly",
            &["Club", "Division", "Training", "Squad avg", "Yearly fee"],
            rows,
            "No suitable clubs.",
        ));
    }
    // Supporters.
    let exp = culture.expectation.map(|e| e.label().to_string()).unwrap_or_else(|| "Not known".into());
    let base = crate::career::economy::normal_ticket(world, club);
    let mut views = Vec::new();
    views.push(if culture.confidence >= 65 {
        ("Results", "Pleased with how the season is going.", "good")
    } else if culture.confidence >= 40 {
        ("Results", "Content, no more than that.", "")
    } else {
        ("Results", "Unhappy with results.", "bad")
    });
    views.push(if price > base * 13 / 10 {
        ("Ticket prices", "Think the club charges too much.", "bad")
    } else if price < base * 9 / 10 {
        ("Ticket prices", "Glad the club keeps prices down.", "good")
    } else {
        ("Ticket prices", "See the prices as fair.", "")
    });
    views.push(if h.naming.is_some() { ("The ground", "Still call it by its old name.", "bad") } else { ("The ground", "Proud of its name.", "") });
    if let Some(b) = &h.takeover {
        let (msg, tone) = match b.style {
            BidStyle::FanTrust => ("Excited about the supporters' trust takeover bid.", "good"),
            BidStyle::Tycoon => ("Buzzing about the prospect of major investment.", "good"),
            BidStyle::Leveraged => ("Worried a leveraged buyout could saddle the club with debt.", "bad"),
            BidStyle::Consortium | BidStyle::Local => ("Nervous about the takeover talks.", "ok"),
        };
        views.push(("Ownership", msg, tone));
    }
    let view_rows = views.into_iter().map(|(a, b, tone)| row(vec![cell(a), cell(b).tone(tone)])).collect();
    let groups = [
        ("Hardcore", culture.hardcore_pct),
        ("Core", culture.core_pct),
        ("Families", culture.family_pct),
        ("Fair-weather", culture.fair_weather_pct),
        ("Corporate", culture.corporate_pct),
        ("Casual", culture.casual_pct),
    ]
    .into_iter()
    .filter(|g| g.1 > 0)
    .map(|(n, v)| row(vec![cell(n), cell(format!("{v}%"))]))
    .collect();
    let credit = crate::career::supporters::credit_in_the_bank(career, club);
    let credit_label = if credit >= 15 {
        format!("Strong goodwill (+{credit})")
    } else if credit >= 5 {
        format!("Positive (+{credit})")
    } else if credit <= -15 {
        format!("Deep resentment ({credit})")
    } else if credit <= -5 {
        format!("Sceptical ({credit})")
    } else {
        "Neutral (0)".into()
    };
    let mem_rows: Vec<_> = crate::career::supporters::recall(career, club, 8)
        .into_iter()
        .map(|m| {
            let tone = if m.sentiment >= 4 {
                "good"
            } else if m.sentiment <= -4 {
                "bad"
            } else {
                ""
            };
            let tag = if m.importance >= 8 { "Club lore" } else { "Recent" };
            row(vec![cell(m.date.to_string()), cell(m.headline.clone()).tone(tone), cell(tag)])
        })
        .collect();
    let fans_tab = vec![
        meter("Supporter confidence", f32::from(culture.confidence), format!("{} of 100", culture.confidence)),
        facts(
            "The support",
            vec![
                fact("What they expect", exp),
                fact(
                    "Mood after recent results",
                    if culture.sentiment >= 25 {
                        "Buoyant"
                    } else if culture.sentiment <= -25 {
                        "Angry"
                    } else {
                        "Steady"
                    },
                )
                .tone(if culture.sentiment >= 25 {
                    "good"
                } else if culture.sentiment <= -25 {
                    "bad"
                } else {
                    ""
                }),
                fact("Credit in the bank", credit_label).tone(if credit >= 5 {
                    "good"
                } else if credit <= -5 {
                    "bad"
                } else {
                    ""
                }),
                fact("Fan base", c.map(|c| c.fan_base.to_string()).unwrap_or_default()),
            ],
        ),
        table("What they still remember", &["Date", "Memory", "Standing"], mem_rows, "No defining terrace memories yet."),
        table("What they think", &["About", "View"], view_rows, ""),
        table("Who they are", &["Group", "Share"], groups, "The make-up of the support is not recorded."),
    ];
    // Ownership.
    let mut own_tab: Vec<Block> = Vec::new();
    let owner = c.and_then(|c| world.owner(c.owner_id));
    if let Some(o) = owner {
        own_tab.push(facts(
            "The owner",
            vec![
                fact("Name", o.person.full_name()),
                fact("Kind", format!("{:?}", o.kind)),
                fact("Wealth", market::money(o.wealth)),
                fact("Ambition", o.personality.ambition.to_string()),
                fact("Patience", o.personality.patience.to_string()),
                fact("Willingness to invest", o.willingness_to_invest.to_string()),
            ],
        ));
    }
    match &h.takeover {
        Some(b) => {
            let rumour = if b.wants_own_manager {
                " Reports suggest the buyers are considering bringing in their own manager."
            } else {
                ""
            };
            own_tab.push(toned(
                format!(
                    "Takeover talks ({}): {} is in talks to buy the club. Decision expected by {}. Paid transfer signings and major facility approvals are frozen until talks conclude.{rumour}",
                    b.style.label(),
                    b.name,
                    b.completes
                ),
                if b.wants_own_manager || b.style == BidStyle::Leveraged { "bad" } else { "ok" },
            ));
        }
        None => own_tab.push(note(if career.seat.owner {
            "You own the club, so nobody can buy it from under you."
        } else {
            "Nobody is trying to buy the club. Takeovers depend on club finances, supporter mood and owner appetite; a new owner brings a new vision and may reshape the club's finances."
        })),
    }
    if let Some(p) = &h.probation {
        own_tab.push(toned(
            format!(
                "New-owner probation: {} is evaluating your position over {} competitive matches — {} played, {} of {} points earned.",
                p.owner_name, p.matches_required, p.matches_played, p.points_earned, p.target_points
            ),
            "bad",
        ));
    }
    let past = h.takeovers.iter().rev().map(|(d, t)| row(vec![cell(d.to_string()), cell(t.clone())])).collect();
    own_tab.push(table("Changes of owner", &["Date", "What happened"], past, "The club has not changed hands in your time."));

    if !h.ai_bids.is_empty() {
        let active_world = h
            .ai_bids
            .iter()
            .map(|b| {
                row(vec![
                    ccell(world, b.club),
                    cell(format!("{} ({})", b.name, b.style.label())),
                    cell(b.completes.to_string()),
                ])
            })
            .collect();
        own_tab.push(table("Active talks around the world", &["Club", "Bidder", "Decision due"], active_world, ""));
    }
    let world_past = h
        .world_takeovers
        .iter()
        .rev()
        .take(15)
        .map(|w| row(vec![cell(w.date.to_string()), ccell(world, w.club), cell(w.style.label()), cell(w.summary.clone())]))
        .collect();
    own_tab.push(table(
        "Around the football world",
        &["Date", "Club", "Type", "What happened"],
        world_past,
        "No club takeovers have completed around the football world yet.",
    ));
    Page {
        title: "Club business".into(),
        intro: "Where the money is heading, the budgets, naming rights, affiliated clubs, the supporters and who owns the club. The club's vision has its own screen.".into(),
        tabs: vec![
            tab("money", "Projection", money_tab),
            tab("budgets", "Budgets and gate", budget_tab),
            tab("fans", "Supporters", fans_tab),
            tab("affiliates", "Affiliates", aff_tab).badge(affiliates_badge(career)),
            tab("naming", "Naming rights", naming_tab),
            tab("owner", "Ownership", own_tab).badge(ownership_badge(career)),
        ],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "to_wages" => shift_budget(world, career, true, pages::arg_i64(args, "amount")?),
        "to_transfers" => shift_budget(world, career, false, pages::arg_i64(args, "amount")?),
        "naming" => sell_naming(world, career, pages::arg_i64(args, "years")?),
        "link" => link(world, career, pages::arg_id(args, "club")?),
        "unlink" => unlink(world, career, pages::arg_id(args, "club")?),
        "unlink_senior" => unlink_senior(world, career, pages::arg_id(args, "club")?),
        "send" => send(world, career, pages::arg_id(args, "player")?, pages::arg_id(args, "to")?),
        "parent_loan" => request_parent_loan(world, career, pages::arg_id(args, "player")?, pages::arg_id(args, "parent")?),
        "recall_affiliate" => super::loans::recall(world, career, pages::arg_id(args, "player")?),
        "search_affiliate" => {
            let key = pages::arg_str(args, "purpose")?;
            let purpose = AffiliatePurpose::from_key(key).ok_or_else(|| format!("Unknown affiliation purpose: {key}"))?;
            request_affiliate_search(world, career, purpose)
        }
        "pick_affiliate" => pick_search_candidate(world, career, pages::arg_id(args, "club")?),
        "cancel_search" => cancel_affiliate_search(career),
        "affiliate_friendly" => arrange_affiliate_friendly(world, career, pages::arg_id(args, "club")?),
        "match_first_option" => market::exercise_first_option(world, career, pages::arg_id(args, "player")?),
        "decline_first_option" => decline_first_option(career, pages::arg_id(args, "player")?),
        _ => Err("Unknown club command.".into()),
    }
}
