//! The transfer market: windows, valuations, the deal state machine that
//! every club uses (human or AI), personal terms, loans, renewals and the
//! AI directors that buy and sell on a daily tick.
//!
//! A deal moves through club talks, personal terms and a medical. It
//! completes inside a window, or at once for a free agent, and any stage can
//! end in a walk-away. Talks between two AI clubs take a step every few days
//! (see `ai_step`), so the news can report them while they are going on. The numbers come from rules here; nothing is scripted.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{Career, Ledger};
use crate::date::Date;
use crate::model::{Contract, ContractTerms, Id, Loan, Player, Position, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};

crate::knobs! {
    KNOBS in "market", group "transfers", section "Market";
    /// Most senior players a club may register.
    pub MAX_SENIORS: usize = 30;
    /// AI clubs start trimming their squads above this size.
    AI_SQUAD_TARGET: usize = 26;
    /// Days an AI club waits for an answer to a bid before moving on.
    BID_PATIENCE: i64 = 5;
    /// AI clubs offer key players new deals this many months before a contract ends.
    AI_RENEW_MONTHS: i64 = 18;
    /// How many of a club's best players count as key players for early renewals.
    AI_RENEW_TOP: usize = 14;
    /// Chance each month that an AI club gets round to an eligible player's renewal.
    AI_RENEW_CHANCE: f64 = 0.3;
}
pub(crate) mod asking {
    crate::knobs! {
        KNOBS in "market.asking", group "transfers", section "Asking prices and bids";
        /// Asking price x this by contract months left (leverage on top of player.value): 6 or fewer, up to 12, 24, 36, longer.
        pub CONTRACT: [f64; 5] = [0.70, 0.95, 1.03, 1.05, 1.08] => labels ["Up to 6 months", "Up to 12 months", "Up to 24 months", "Up to 36 months", "Longer"];
        /// Asking price x this by the player's place in his squad: top 3, 4th to 11th, 12th to 18th, the rest.
        pub IMPORTANCE: [f64; 4] = [1.45, 1.2, 1.0, 0.85] => labels ["Star", "First team", "Squad", "Fringe"];
        /// Asking price x this for a transfer-listed player.
        pub LISTED: f64 = 0.75;
        /// Clubs in debt sell cheaper: debt beyond DEEP_DEBT pounds, and any debt.
        pub DEEP_DEBT: i64 = 2_000_000;
        pub DEEP_DEBT_DISCOUNT: f64 = 0.75;
        pub DEBT_DISCOUNT: f64 = 0.88;
        /// Owners hold out for more: x (1 + ambition / this); x NO_OWNER when no owner is known.
        pub AMBITION_DIVISOR: f64 = 400.0;
        pub NO_OWNER: f64 = 1.1;
        /// Most an AI buyer pays: value x need x BUYER_MARGIN, need being BUYER_NEED for a starter and BUYER_SPARE otherwise.
        pub BUYER_NEED: f64 = 1.45;
        pub BUYER_SPARE: f64 = 1.05;
        pub BUYER_MARGIN: f64 = 1.18;
    }
}
/// News items kept.
const NEWS_KEEP: usize = 600;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DealKind {
    Permanent,
    Loan,
    /// A free agent.
    Free,
    /// A player in the last six months of a contract agrees to join next summer.
    PreContract,
}

/// The playing time a contract promises (kept with the contract as its status).
pub use crate::model::SquadStatus as Role;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Offer {
    pub fee: i64,
    /// Paid over this many seasons, 1 to 3.
    pub installments: u8,
    /// Share of the next fee the selling club keeps, 0 to 50.
    pub sell_on_pct: u8,
    /// Optional fixed fee at which the selling club can re-sign the player.
    #[serde(default)]
    pub buy_back_fee: Option<i64>,
    /// Loans only: when the player goes back.
    pub loan_until: Option<Date>,
    /// Loans only: share of the wage the borrower pays.
    pub loan_wage_pct: u8,
    /// Loans only: optional fee to make the move permanent.
    pub option_to_buy: Option<i64>,
    /// Loans only: mandatory fee to buy at the end of the loan.
    #[serde(default)]
    pub mandatory_buy: Option<i64>,
    /// Loans only: whether he may face his parent club (none: barred in every competition).
    #[serde(default)]
    pub vs_parent: Option<crate::model::ParentClause>,
    /// Loans only: a fee per match that lifts that ban (none: a plain ban).
    #[serde(default)]
    pub vs_parent_fee: Option<i64>,
}

impl Offer {
    pub fn fee(fee: i64) -> Offer {
        Offer {
            fee,
            installments: 1,
            sell_on_pct: 0,
            buy_back_fee: None,
            loan_until: None,
            loan_wage_pct: 0,
            option_to_buy: None,
            mandatory_buy: None,
            vs_parent: None,
            vs_parent_fee: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Terms {
    pub wage_weekly: i64,
    pub years: u8,
    pub signing_bonus: i64,
    pub release_clause: Option<i64>,
    #[serde(default)]
    pub relegation_release: Option<i64>,
    #[serde(default)]
    pub appearance_bonus: i64,
    #[serde(default)]
    pub goal_bonus: i64,
    pub role: Role,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// The buyer and seller are talking; `counter` holds the seller's price.
    ClubTalks,
    /// An AI club bid for one of the player's own players and waits for an answer.
    AwaitingUser,
    /// Fee agreed; the buyer and the player's agent agree a contract.
    PersonalTerms,
    /// Everything agreed; the move happens on `completes`.
    Agreed,
    Done,
    Collapsed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Deal {
    pub id: u32,
    pub player_id: Id,
    pub player_name: String,
    pub from: Option<Id>,
    pub to: Id,
    pub kind: DealKind,
    pub offer: Offer,
    pub counter: Option<Offer>,
    pub demand: Option<Terms>,
    pub terms: Option<Terms>,
    pub agent_fee: i64,
    pub stage: Stage,
    pub rounds: u8,
    pub terms_rounds: u8,
    pub created: Date,
    pub updated: Date,
    pub completes: Option<Date>,
    /// Latest word from the other side, for the player.
    pub note: String,
    /// Talks between two AI clubs: the day of their next step. Talks take
    /// days, so the news can hear of them before they finish.
    #[serde(default)]
    pub ai_next: Option<Date>,
    /// Bonuses agreed in contract talks, written into the contract when
    /// the move completes.
    #[serde(default)]
    pub bonuses: Option<ContractTerms>,
    /// Rounds of club talks in which the buyer did not raise the offer: the
    /// seller only comes down when the buyer comes up.
    #[serde(default)]
    pub stalls: u8,
    /// Agreed before the career began (a real-data pack): the buying club
    /// registers him even over the squad limit and trims later.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub preagreed: bool,
}

impl Deal {
    pub fn open(&self) -> bool {
        !matches!(self.stage, Stage::Done | Stage::Collapsed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct News {
    pub date: Date,
    pub player_id: Id,
    pub player_name: String,
    pub from: Option<Id>,
    pub to: Option<Id>,
    pub kind: DealKind,
    pub fee: i64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Installment {
    pub from: Id,
    pub to: Id,
    pub amount: i64,
    pub due: Date,
    pub player_name: String,
    /// An earlier club's sell-on share of this part of the fee: (club, percent).
    #[serde(default)]
    pub sell_on: Option<(Id, u8)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScoutReport {
    pub player_id: Id,
    pub ready: Date,
    /// Scout assigned to this targeted check (None on legacy saves).
    #[serde(default)]
    pub scout_id: Option<Id>,
}

/// A club's recruitment philosophy, derived from its owner, tier and finances.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClubIdentity {
    /// Buys high-potential youth (17-23), develops and sells with sell-on clauses.
    Developer,
    /// Ambitious contender buying prime immediate upgrades and release clauses.
    WinNow,
    /// Financially cautious: targets free agents, Bosmans, listed bargains and loans.
    BargainHunter,
    /// Favours domestic / local-culture signings and squad continuity.
    DomesticCore,
}

/// An incoming bid rejected by the user that an AI club may return to escalate.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FollowUpBid {
    pub buyer: Id,
    pub player_id: Id,
    pub last_fee: i64,
    pub attempt: u8,
    pub due: Date,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Market {
    pub deals: Vec<Deal>,
    pub next_deal_id: u32,
    pub news: Vec<News>,
    pub listed: BTreeSet<Id>,
    pub loan_listed: BTreeSet<Id>,
    pub shortlist: Vec<Id>,
    #[serde(default)]
    pub shortlists: super::shortlist::Shortlists,
    /// Player -> (club owed a share of the next fee, percent).
    pub sell_on: BTreeMap<Id, (Id, u8)>,
    /// Player -> (former club holding a buy-back clause, fixed buy-back fee).
    #[serde(default)]
    pub buy_back: BTreeMap<Id, (Id, i64)>,
    /// When each buy-back clause in `buy_back` lapses.
    #[serde(default)]
    pub buy_back_until: BTreeMap<Id, Date>,
    /// The club reputation a moved player's market value still carries: it
    /// drifts to his new club's over a few months instead of jumping.
    #[serde(default)]
    pub value_rep: BTreeMap<Id, u8>,
    pub installments: Vec<Installment>,
    /// Market-wide fee level, 1.0 at the start.
    pub inflation: f64,
    /// Fees and values of this season's permanent moves, for inflation.
    pub season_fees: i64,
    pub season_values: i64,
    pub scouting: Vec<ScoutReport>,
    /// Failed renewal talks this season, by player.
    pub renewal_rounds: BTreeMap<Id, u8>,
    /// Every completed move, oldest first. Unlike `news` it is never trimmed.
    #[serde(default)]
    pub history: Vec<News>,
    /// Tracks progress on the current deadline day: (date, current_hour 9..=23).
    #[serde(default)]
    pub deadline_clock: Option<(Date, u8)>,
    /// Players who turned down a new contract at an AI club this season:
    /// they leave when it runs out.
    #[serde(default)]
    pub ai_refused: BTreeSet<Id>,
    /// When the user's club released its recent players, for the board's
    /// patience with a clear-out.
    #[serde(default)]
    pub releases: Vec<Date>,
    /// Players whose club will not take the user's calls until a date,
    /// after an insulting bid.
    #[serde(default)]
    pub bid_cooldown: BTreeMap<Id, Date>,
    /// Domino replacement priorities after selling a key senior: club -> (position, expires).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pending_needs: BTreeMap<Id, Vec<(Position, Date)>>,
    /// Persistent AI recruitment shortlists: club -> (last refreshed, player ids).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_shortlists: BTreeMap<Id, (Date, Vec<Id>)>,
    /// Rejected bids queued for a follow-up improved offer from the buying AI club.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follow_ups: Vec<FollowUpBid>,
    /// Players whose heads were turned by a rejected bid: player -> (buyer name, fee, until).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub head_turned: BTreeMap<Id, (String, i64, Date)>,
    /// Players unsettled by a stronger positional competitor signing: player -> (arrival name, until).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rival_signed: BTreeMap<Id, (String, Date)>,
}

impl Default for Market {
    fn default() -> Self {
        Market {
            deals: Vec::new(),
            next_deal_id: 1,
            news: Vec::new(),
            listed: BTreeSet::new(),
            loan_listed: BTreeSet::new(),
            shortlist: Vec::new(),
            shortlists: Default::default(),
            sell_on: BTreeMap::new(),
            buy_back: BTreeMap::new(),
            buy_back_until: BTreeMap::new(),
            value_rep: BTreeMap::new(),
            installments: Vec::new(),
            inflation: 1.0,
            season_fees: 0,
            season_values: 0,
            scouting: Vec::new(),
            renewal_rounds: BTreeMap::new(),
            history: Vec::new(),
            deadline_clock: None,
            ai_refused: BTreeSet::new(),
            releases: Vec::new(),
            bid_cooldown: BTreeMap::new(),
            pending_needs: BTreeMap::new(),
            ai_shortlists: BTreeMap::new(),
            follow_ups: Vec::new(),
            head_turned: BTreeMap::new(),
            rival_signed: BTreeMap::new(),
        }
    }
}

// ---------------------------------------------------------------- windows

/// The last day of the window open on `date`, if one is.
pub fn window_closes(date: Date) -> Option<Date> {
    match date.month {
        7 | 8 => Some(Date::new(date.year, 8, 31)),
        1 => Some(Date::new(date.year, 1, 31)),
        _ => None,
    }
}

/// The next day a window opens, on or after `date`.
pub fn next_window_opens(date: Date) -> Date {
    if window_closes(date).is_some() {
        return date;
    }
    if date.month < 7 {
        Date::new(date.year, 7, 1)
    } else {
        Date::new(date.year + 1, 1, 1)
    }
}

/// True when the user has already ticked Deadline Day to 23:00 (window shut).
pub fn deadline_shut(career: &Career) -> bool {
    is_deadline_day(career.date) && deadline_hour(career) >= 23
}

/// The closing date of the currently open transfer window, accounting for the
/// 23:00 Deadline Day close.
pub fn window_closes_now(career: &Career) -> Option<Date> {
    if deadline_shut(career) {
        None
    } else {
        window_closes(career.date)
    }
}

/// The next day a transfer window opens for `career`, advancing past today
/// when Deadline Day has already closed at 23:00.
pub fn next_window_opens_now(career: &Career) -> Date {
    if deadline_shut(career) {
        next_window_opens(career.date.add_days(1))
    } else {
        next_window_opens(career.date)
    }
}

/// True when a player may sign a Bosman pre-contract with `buyer_club`:
/// - Foreign clubs may approach from 1 January (last 6 months of a contract ending 30 June).
/// - Domestic clubs in England (`ENG`) must wait until 1 June (last 1 month) under FA rules;
///   domestic clubs in other nations follow the 6-month Bosman window.
pub(crate) fn pre_contract_allowed_for(world: &World, p: &Player, buyer_club: Id, today: Date) -> bool {
    let Some(c) = &p.contract else { return false };
    if p.loan.is_some() || c.expires != Date::new(today.year, 6, 30) {
        return false;
    }
    let seller_nation = p.club_id.map(|id| world.club_nation(id)).unwrap_or("");
    let buyer_nation = world.club_nation(buyer_club);
    let domestic = !seller_nation.is_empty() && seller_nation == buyer_nation;
    if domestic && seller_nation == "ENG" {
        today.month == 6
    } else {
        today.month <= 6
    }
}

/// Tribunal / training compensation owed when signing an out-of-contract
/// player aged under 24 from another club (Bosman U24 rule).
pub(crate) fn u24_training_compensation(world: &World, p: &Player, seller_club: Option<Id>) -> i64 {
    let Some(seller) = seller_club else { return 0 };
    let age = world.age(&p.person);
    if age >= 24 {
        return 0;
    }
    let tier = club_tier(world, seller);
    let base: i64 = match tier {
        1 => 900_000,
        2 => 400_000,
        3 => 160_000,
        4 => 75_000,
        _ => 30_000,
    };
    let ability_mult = (f64::from(p.ability.saturating_sub(45)) / 25.0).clamp(0.4, 2.2);
    let youth_mult = (f64::from(24 - age) / 5.0).clamp(0.5, 1.5);
    round_fee(base as f64 * ability_mult * youth_mult)
}

// ------------------------------------------------------------- valuations

fn club_tier(world: &World, club: Id) -> u8 {
    world.club(club).map(|c| c.tier).unwrap_or(5)
}

/// Senior players at a club, best first.
fn ranked_seniors(world: &World, club: Id) -> Vec<&Player> {
    let mut v: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    v.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    v
}

/// Every club's senior players, best first, by id, from one pass over the
/// players (the same order as [`ranked_seniors`]).
fn all_ranks(world: &World) -> BTreeMap<Id, Vec<Id>> {
    let mut by: BTreeMap<Id, Vec<&Player>> = BTreeMap::new();
    for p in &world.players {
        if let (Some(c), SquadRole::Senior) = (p.club_id, p.squad) {
            by.entry(c).or_default().push(p);
        }
    }
    by.into_iter()
        .map(|(c, mut v)| {
            v.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
            (c, v.into_iter().map(|p| p.id).collect())
        })
        .collect()
}

/// Where a player would rank at a club.
fn rank_at(world: &World, club: Id, player: &Player) -> usize {
    ranked_seniors(world, club).iter().filter(|p| p.id != player.id && p.ability > player.ability).count()
}

/// The playing time a club can honestly offer.
pub fn role_at(world: &World, club: Id, player: &Player) -> Role {
    role_for_rank(world, rank_at(world, club, player), player)
}

/// Every club's senior abilities, best first, for asking [`role_at`] about
/// many players while the world stands still (one pass instead of one per
/// player).
pub(crate) struct RoleIndex(BTreeMap<Id, Vec<u8>>);

impl RoleIndex {
    pub(crate) fn new(world: &World) -> RoleIndex {
        let mut by: BTreeMap<Id, Vec<u8>> = BTreeMap::new();
        for p in &world.players {
            if let (Some(c), SquadRole::Senior) = (p.club_id, p.squad) {
                by.entry(c).or_default().push(p.ability);
            }
        }
        RoleIndex(by)
    }

    /// The same answer as [`role_at`].
    pub(crate) fn role(&self, world: &World, club: Id, player: &Player) -> Role {
        let rank = self.0.get(&club).map(|v| v.iter().filter(|&&a| a > player.ability).count()).unwrap_or(0);
        role_for_rank(world, rank, player)
    }
}

fn role_for_rank(world: &World, rank: usize, player: &Player) -> Role {
    let age = world.age(&player.person);
    match rank {
        0..=1 => Role::Star,
        2..=4 => Role::Key,
        5..=10 => Role::Regular,
        11..=17 => Role::Rotation,
        _ if age <= 20 => Role::Prospect,
        _ => Role::Backup,
    }
}

/// Typical level of a club's first eleven.
pub(crate) fn first_eleven_level(world: &World, club: Id) -> f64 {
    let r = ranked_seniors(world, club);
    let n = r.len().clamp(1, 11);
    r.iter().take(n).map(|p| f64::from(p.ability)).sum::<f64>() / n as f64
}

fn months_left(p: &Player, today: Date) -> i64 {
    p.contract.as_ref().map(|c| today.days_until(c.expires) / 30).unwrap_or(0)
}

/// What the owning club wants for a player.
pub fn asking_price(world: &World, career: &Career, player: &Player) -> i64 {
    asking_price_in(world, career, player, &mut BTreeMap::new())
}

/// [`asking_price`] with the owning clubs' squad rankings cached, for
/// loops over many players while the world stands still.
fn asking_price_in(world: &World, career: &Career, player: &Player, ranks: &mut BTreeMap<Id, Vec<Id>>) -> i64 {
    let Some(club_id) = player.club_id else { return 0 };
    let club_id = player.loan.as_ref().map(|l| l.parent_id).unwrap_or(club_id);
    let ranked = ranks.entry(club_id).or_insert_with(|| ranked_seniors(world, club_id).iter().map(|p| p.id).collect());
    let rank = ranked.iter().position(|&id| id == player.id).unwrap_or(30);
    asking_price_at(world, career, player, club_id, rank)
}

/// As [`asking_price_in`], with rankings built beforehand and shared (the
/// AI directors plan in parallel).
fn asking_price_shared(world: &World, career: &Career, player: &Player, ranks: &BTreeMap<Id, Vec<Id>>) -> i64 {
    let Some(club_id) = player.club_id else { return 0 };
    let club_id = player.loan.as_ref().map(|l| l.parent_id).unwrap_or(club_id);
    let rank = match ranks.get(&club_id) {
        Some(r) => r.iter().position(|&id| id == player.id),
        None => ranked_seniors(world, club_id).iter().position(|p| p.id == player.id),
    }
    .unwrap_or(30);
    asking_price_at(world, career, player, club_id, rank)
}

/// Derives a club's recruitment identity from its tier, owner personality and finances.
pub fn club_identity(world: &World, club_id: Id) -> ClubIdentity {
    let Some(c) = world.club(club_id) else {
        return ClubIdentity::DomesticCore;
    };
    let owner = world.owner(c.owner_id);
    let ambition = owner.map(|o| o.personality.ambition).unwrap_or(50);
    let patience = owner.map(|o| o.personality.patience).unwrap_or(50);
    let invest = owner.map(|o| o.willingness_to_invest).unwrap_or(50);
    let prudence = owner.map(|o| o.financial_prudence).unwrap_or(50);
    let vision = owner.map(|o| o.long_term_vision).unwrap_or(50);
    if c.tier == 1 && (c.reputation >= 74 || ambition >= 75 || invest >= 72) {
        ClubIdentity::WinNow
    } else if c.finances.balance < 0 || c.finances.transfer_budget < 250_000 || prudence >= 72 {
        ClubIdentity::BargainHunter
    } else if vision >= 62 || patience >= 65 || (c.tier <= 2 && c.reputation < 72 && ambition < 75) {
        ClubIdentity::Developer
    } else {
        ClubIdentity::DomesticCore
    }
}

/// True when an AI club is under FFP stress (embargo, repeat strikes, or
/// breach-level finances) and needs to offload players at a discount.
pub(crate) fn is_ffp_stressed(world: &World, career: &Career, club_id: Id) -> bool {
    if user_runs(career, club_id) {
        return false;
    }
    if super::extra::fairplay::club_embargo(career, club_id).is_some() {
        return true;
    }
    if career.extra.fairplay.ai_strikes.get(&club_id).copied().unwrap_or(0) > 0 {
        return true;
    }
    world.club(club_id).is_some_and(|c| c.finances.balance < -asking::DEEP_DEBT() * 2)
}

/// Markup when selling to a fierce rival, a direct top-4 competitor in the
/// same league, or a manager the selling club's manager actively dislikes.
fn rivalry_mult(world: &World, career: &Career, seller_id: Id, buyer_id: Id) -> f64 {
    rivalry_mult_with_top4(world, career, seller_id, buyer_id, None)
}

/// As [`rivalry_mult`], using precomputed top-4 club IDs for the buyer's
/// competition when available (avoids rebuilding league tables inside tight loops).
fn rivalry_mult_with_top4(world: &World, career: &Career, seller_id: Id, buyer_id: Id, pre_top4: Option<&[Id]>) -> f64 {
    let Some(seller) = world.club(seller_id) else { return 1.0 };
    let mut mult = 1.0;
    if seller.rival_ids.contains(&buyer_id) {
        mult *= 1.30;
    } else if let Some(buyer) = world.club(buyer_id) {
        if seller.competition_id == buyer.competition_id {
            let both_top4 = match pre_top4 {
                Some(top4) => top4.contains(&seller_id) && top4.contains(&buyer_id),
                None => {
                    let tbl = career.table(seller.competition_id);
                    if tbl.first().is_some_and(|r| r.played >= 10) {
                        let s_pos = tbl.iter().position(|r| r.club_id == seller_id).unwrap_or(99);
                        let b_pos = tbl.iter().position(|r| r.club_id == buyer_id).unwrap_or(99);
                        s_pos < 4 && b_pos < 4
                    } else {
                        false
                    }
                }
            };
            if both_top4 {
                mult *= 1.18;
            }
        }
    }
    if buyer_id == career.club_id {
        if let Some(m) = world.club_staff(seller_id).find(|s| s.role == StaffRole::Manager) {
            let trust = crate::talk::relations::get(world, career, crate::talk::Who::Staff(m.id), crate::talk::Who::User).trust;
            if trust <= -15 {
                mult *= 1.10;
            }
        }
    }
    mult
}

/// Deadline-day / final-48h pricing curve: listed players are discounted as
/// sellers scramble to offload them; unlisted starters carry a panic premium.
fn deadline_price_mult(career: &Career, player_id: Id, rank: usize) -> f64 {
    let today = career.date;
    let late = window_closes_now(career).is_some_and(|close| today.days_until(close) <= 1);
    if !late {
        return 1.0;
    }
    if career.market.listed.contains(&player_id) {
        0.85
    } else if rank < 11 {
        1.22
    } else {
        1.0
    }
}

/// Asking price quoted specifically to `buyer` (including rivalry/grudge markup).
pub fn asking_price_for(world: &World, career: &Career, player: &Player, buyer: Id) -> i64 {
    let Some(club_id) = player.club_id else { return 0 };
    let club_id = player.loan.as_ref().map(|l| l.parent_id).unwrap_or(club_id);
    let rank = ranked_seniors(world, club_id).iter().position(|p| p.id == player.id).unwrap_or(30);
    let base = asking_price_at(world, career, player, club_id, rank);
    round_fee(base as f64 * rivalry_mult(world, career, club_id, buyer))
}

fn asking_price_at(world: &World, career: &Career, player: &Player, club_id: Id, rank: usize) -> i64 {
    let today = career.date;
    let base = player.value as f64 * career.market.inflation;
    let [c6, c12, c24, c36, c_long] = asking::CONTRACT();
    let contract = match months_left(player, today) {
        ..=6 => c6,
        7..=12 => c12,
        13..=24 => c24,
        25..=36 => c36,
        _ => c_long,
    };
    let [i_star, i_first, i_squad, i_fringe] = asking::IMPORTANCE();
    let importance = match rank {
        0..=2 => i_star,
        3..=10 => i_first,
        11..=17 => i_squad,
        _ => i_fringe,
    };
    let listed = if career.market.listed.contains(&player.id) { asking::LISTED() } else { 1.0 };
    let club = world.club(club_id);
    let debt = match club.map(|c| c.finances.balance).unwrap_or(0) {
        b if b < -asking::DEEP_DEBT() => asking::DEEP_DEBT_DISCOUNT(),
        b if b < 0 => asking::DEBT_DISCOUNT(),
        _ => 1.0,
    };
    let ffp_sale = if is_ffp_stressed(world, career, club_id) { 0.82 } else { 1.0 };
    let stubborn =
        club.and_then(|c| world.owner(c.owner_id)).map(|o| 1.0 + f64::from(o.personality.ambition) / asking::AMBITION_DIVISOR()).unwrap_or(asking::NO_OWNER());
    let talk_adj = 1.0 + f64::from(career.talk.fee_adj(player.id)) / 100.0;
    let deadline_adj = deadline_price_mult(career, player.id, rank);
    round_fee(base * contract * importance * listed * debt * ffp_sale * stubborn * super::scouting::price_heat(career, player.id) * talk_adj * deadline_adj)
}

/// Shared maximum fee formula for an AI buyer, reused by `ai_plan` so
/// directors only shortlist targets whose asking prices they can actually meet.
fn buyer_limit_for(starter: bool, identity: ClubIdentity, age: u32, player: &Player, budget: i64, balance: i64, inflation: f64) -> i64 {
    let need = if starter { asking::BUYER_NEED() } else { asking::BUYER_SPARE() };
    let id_mult = match identity {
        ClubIdentity::WinNow => 1.14,
        ClubIdentity::Developer if age <= 22 && player.hidden.potential >= player.ability + 6 => 1.12,
        ClubIdentity::BargainHunter => 0.94,
        _ => 1.0,
    };
    let warchest_mult = if balance >= 250_000_000 {
        if starter { 1.32 } else { 1.28 }
    } else if balance >= 100_000_000 {
        if starter { 1.20 } else { 1.18 }
    } else if balance >= 35_000_000 {
        if starter { 1.08 } else { 1.10 }
    } else {
        1.0
    };
    let worth = round_fee(player.value as f64 * inflation * need * asking::BUYER_MARGIN() * id_mult * warchest_mult);
    // Keep ~12% headroom inside large transfer budgets so signing-on and agent
    // fees do not collapse an already agreed transfer in personal terms.
    let fee_cap = if budget > 500_000 { budget * 88 / 100 } else { budget.max(0) };
    worth.min(fee_cap.max(0))
}

/// The most an AI club is prepared to pay for a player.
fn buyer_limit(world: &World, career: &Career, buyer: Id, player: &Player) -> i64 {
    let starter = role_at(world, buyer, player) <= Role::Regular;
    let identity = club_identity(world, buyer);
    let age = world.age(&player.person);
    let budget = available_transfer_budget(world, career, buyer);
    let balance = world.club(buyer).map(|c| c.finances.balance).unwrap_or(0);
    buyer_limit_for(starter, identity, age, player, budget, balance, career.market.inflation)
}

pub(crate) fn round_fee(v: f64) -> i64 {
    let v = v.max(0.0);
    let step = if v >= 1_000_000.0 {
        50_000.0
    } else if v >= 100_000.0 {
        5_000.0
    } else {
        500.0
    };
    ((v / step).round() * step) as i64
}

// -------------------------------------------------------- personal terms

fn agent_greed(world: &World, p: &Player) -> f64 {
    p.agent_id.and_then(|id| world.agents.iter().find(|a| a.id == id)).map(|a| f64::from(a.greed)).unwrap_or(50.0)
}

/// Contract years a player wants at his age.
fn wanted_years(age: u32) -> u8 {
    match age {
        0..=23 => 4,
        24..=28 => 3,
        29..=31 => 2,
        _ => 1,
    }
}

/// What a player (through the agent) asks a club for.
pub fn demand(world: &World, career: &Career, club: Id, player: &Player, kind: DealKind) -> Terms {
    let tier = club_tier(world, club);
    let greed = agent_greed(world, player);
    let current = player.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
    let mut wage = super::economy::going_wage(world, club, tier, player.ability) as f64 * (1.0 + (greed - 50.0) / 250.0);
    if player.club_id != Some(club) {
        // A move should mean a rise.
        wage = wage.max(current as f64 * 1.1);
    } else {
        wage = wage.max(current as f64 * 1.05);
    }
    if kind == DealKind::Free {
        wage *= 1.1;
    }
    let wage = ((wage / 50.0).round() as i64 * 50).max(50);
    let age = world.age(&player.person);
    let nation_code = world.club(club).map(|c| c.nation.as_str()).unwrap_or("");
    let clause_habit = world
        .nations
        .iter()
        .find(|n| n.code == nation_code)
        .and_then(|n| n.record.release_clauses.clone())
        .unwrap_or_else(|| crate::model::ReleaseClauseHabit::default_for_nation(nation_code));
    let wants_clause = clause_habit.mandatory
        || (player.hidden.personality.ambition > 70 && tier > 1)
        || (clause_habit.share >= 0.4 && player.hidden.personality.ambition >= 55);
    let release_clause = if wants_clause {
        let (lo, hi) = clause_habit.mult_bounds();
        let mult = ((lo + hi) * 0.5).max(1.5);
        Some(round_fee(player.value as f64 * career.market.inflation * mult).max(100_000))
    } else {
        None
    };
    let relegation_release = if player.hidden.personality.ambition > 65 && tier <= 2 {
        Some(round_fee(player.value as f64 * career.market.inflation * 1.15).max(100_000))
    } else {
        None
    };
    let appearance_bonus = ((wage as f64 * 0.08) / 50.0).round() as i64 * 50;
    let goal_bonus = if matches!(player.position, crate::model::Position::ST | crate::model::Position::LW | crate::model::Position::RW | crate::model::Position::AM) {
        ((wage as f64 * 0.12) / 50.0).round() as i64 * 50
    } else {
        0
    };
    Terms {
        wage_weekly: wage,
        years: wanted_years(age),
        signing_bonus: round_fee(wage as f64 * 4.0 * greed / 50.0),
        release_clause,
        relegation_release,
        appearance_bonus,
        goal_bonus,
        role: role_at(world, club, player),
    }
}

fn agent_fee(fee: i64, wage: i64, kind: DealKind) -> i64 {
    match kind {
        DealKind::Free | DealKind::PreContract => round_fee(wage as f64 * 8.0),
        _ => round_fee(fee as f64 * 0.05 + wage as f64 * 4.0),
    }
}

/// What the career's club can spend on a new player: the transfer budget,
/// and the weekly wages left in the wage budget.
pub struct Spending {
    pub fee: i64,
    pub wage_room: i64,
}

impl Spending {
    pub fn of(world: &World, career: &Career) -> Spending {
        let club = career.club_id;
        let Some(c) = world.club(club) else { return Spending { fee: 0, wage_room: 0 } };
        let bill: i64 = world.squad(club).filter_map(|p| p.contract.as_ref()).map(|k| k.wage_weekly).sum();
        Spending { fee: c.finances.transfer_budget.max(0), wage_room: (c.finances.wage_budget_weekly - bill).max(0) }
    }
}

/// A realistic target for the career's club: he would talk to you, his
/// club's asking price fits the transfer budget (free agents and players
/// in the last six months of a deal cost nothing), and the wage he would
/// ask fits what is left in the wage budget (with a tenth of the budget to
/// spare for juggling). `ranks` caches clubs' squad rankings across calls.
pub fn realistic(world: &World, career: &Career, p: &Player, money: &Spending, ranks: &mut BTreeMap<Id, Vec<Id>>) -> bool {
    let club = career.club_id;
    if p.club_id == Some(club) || p.loan.is_some() || player_interest(world, career, club, p).is_err() {
        return false;
    }
    let free = p.club_id.is_none() || months_left(p, career.date) <= 6;
    if !free && asking_price_in(world, career, p, ranks) > money.fee {
        return false;
    }
    let kind = if p.club_id.is_none() {
        DealKind::Free
    } else if free {
        DealKind::PreContract
    } else {
        DealKind::Permanent
    };
    let wage = demand(world, career, club, p, kind).wage_weekly;
    let spare = world.club(club).map(|c| c.finances.wage_budget_weekly / 10).unwrap_or(0);
    wage <= money.wage_room + spare
}

/// Whether the player will talk to a club at all. Stable for a season so
/// asking twice does not change the answer, while still responding to live
/// circumstances (being unhappy/listed, European football, recent arrival,
/// compatriots, and personal talks with the manager).
fn player_interest(world: &World, career: &Career, club: Id, player: &Player) -> Result<(), String> {
    let Some(buyer) = world.club(club) else { return Err("unknown club".into()) };
    let name = player.person.full_name();
    let from_club = player.club_id.and_then(|c| world.club(c));
    let from_rep = from_club.map(|c| i32::from(c.reputation));
    let mood = career.talk.mood(player.id);
    let listed = career.market.listed.contains(&player.id) || career.market.loan_listed.contains(&player.id);
    let unhappy = mood <= -20;

    // A player who only just signed for his current club wants to settle in
    // unless he is unhappy, listed, or a much bigger club comes calling.
    if let (Some(from_c), Some(started)) = (from_club, player.contract.as_ref().and_then(|c| c.terms.started)) {
        let days_here = started.days_until(career.date);
        let big_jump = i32::from(buyer.reputation) >= i32::from(from_c.reputation) + 15;
        if (0..120).contains(&days_here) && !listed && !unhappy && !big_jump {
            return Err(format!("{name} only recently joined {} and wants to settle in.", from_c.name));
        }
    }

    let mut rng = Rng::new(career.seed ^ hash_str(&format!("interest-{}-{club}-{}", player.id, career.season.year)));
    let mut boost = if club == career.club_id { i32::from(career.talk.interest_boost(player.id)) } else { 0 };
    if club == career.club_id {
        let trust = crate::talk::relations::get(world, career, crate::talk::Who::Player(player.id), crate::talk::Who::User).trust;
        if trust >= 15 {
            boost += i32::from(trust / 5);
        }
    }
    let in_euro = career.season.euro.iter().any(|c| c.entrants.contains(&club));
    let euro_bonus = if in_euro { 6 } else { 0 };
    let home_bonus = if !buyer.nation.is_empty() && buyer.nation == player.person.nationality { 6 } else { 0 };
    let compatriots = world.squad(club).filter(|q| q.person.nationality == player.person.nationality).count();
    let comp_bonus = if compatriots >= 2 { 4 } else { 0 };
    let escape_bonus = if listed || unhappy { 16 } else if mood <= -10 { 8 } else { 0 };

    if let Some(from_rep) = from_rep {
        let eff_buyer_rep = i32::from(buyer.reputation) + euro_bonus + home_bonus + comp_bonus + escape_bonus;
        let drop = from_rep - eff_buyer_rep - boost / 2;
        let ambition = f64::from(player.hidden.personality.ambition) / 100.0;
        let hard_wall = if listed || unhappy { 38 } else { 25 };
        if drop > hard_wall || (drop > 8 && rng.chance((0.4 + 0.5 * ambition - f64::from(boost) * 0.015).clamp(0.05, 0.95))) {
            return Err(format!("{name} does not see {} as a step up and will not talk.", buyer.name));
        }
    }
    let rank = rank_at(world, club, player);
    if rank > 24 && world.age(&player.person) > 21 && boost < 8 && !listed && rng.chance(0.7) {
        return Err(format!("{name} would not get a game at {} and is not interested.", buyer.name));
    }
    Ok(())
}

/// Whether a player of another club would talk to the player's club about a move.
pub(crate) fn would_talk(world: &World, career: &Career, player: Id) -> bool {
    world.player(player).is_some_and(|p| player_interest(world, career, career.club_id, p).is_ok())
}

/// Injury history can fail a medical.
fn medical(career: &Career, player: &Player) -> bool {
    let injured = career.players.get(&player.id).map(|s| s.injury_days).unwrap_or(0);
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("medical-{}-{}", player.id, career.date)));
    let fail = f64::from(player.hidden.injury_proneness) / 100.0 * 0.12 + if injured > 30 { 0.5 } else { 0.0 };
    !rng.chance(fail)
}

// ----------------------------------------------------------------- money

fn wages_of(world: &World, club: Id) -> i64 {
    let players: i64 = world
        .players
        .iter()
        .filter_map(|p| {
            let c = p.contract.as_ref()?;
            match (&p.loan, p.club_id) {
                (Some(l), Some(at)) if at == club => Some(c.wage_weekly * i64::from(l.wage_pct) / 100),
                (Some(l), _) if l.parent_id == club => Some(c.wage_weekly * i64::from(100 - l.wage_pct.min(100)) / 100),
                (None, Some(at)) if at == club => Some(c.wage_weekly),
                _ => None,
            }
        })
        .sum();
    let staff: i64 = world.club_staff(club).filter_map(|s| s.contract.as_ref().map(|c| c.wage_weekly)).sum();
    players + staff
}

/// Weekly wages a club pays, players (own and borrowed, shared) plus staff.
pub fn weekly_wages(world: &World, club: Id) -> (i64, i64) {
    let total = wages_of(world, club);
    let staff: i64 = world.club_staff(club).filter_map(|s| s.contract.as_ref().map(|c| c.wage_weekly)).sum();
    (total - staff, staff)
}

/// [`weekly_wages`] for every club at once, in one pass over the players
/// and staff (per club it would walk the whole world each time).
pub fn all_weekly_wages(world: &World) -> std::collections::HashMap<Id, (i64, i64)> {
    let mut out: std::collections::HashMap<Id, (i64, i64)> = world.clubs.iter().map(|c| (c.id, (0, 0))).collect();
    for p in &world.players {
        let Some(c) = p.contract.as_ref() else { continue };
        match (&p.loan, p.club_id) {
            (Some(l), at) => {
                if let Some(at) = at {
                    if let Some(e) = out.get_mut(&at) {
                        e.0 += c.wage_weekly * i64::from(l.wage_pct) / 100;
                    }
                }
                if at != Some(l.parent_id) {
                    if let Some(e) = out.get_mut(&l.parent_id) {
                        e.0 += c.wage_weekly * i64::from(100 - l.wage_pct.min(100)) / 100;
                    }
                }
            }
            (None, Some(at)) => {
                if let Some(e) = out.get_mut(&at) {
                    e.0 += c.wage_weekly;
                }
            }
            _ => {}
        }
    }
    for s in &world.staff {
        let (Some(club), Some(c)) = (s.club_id, s.contract.as_ref()) else { continue };
        if s.role.is_board() {
            continue;
        }
        if let Some(e) = out.get_mut(&club) {
            e.1 += c.wage_weekly;
        }
    }
    out
}

/// Room left under the wage budget.
pub fn wage_room(world: &World, club: Id) -> i64 {
    world.club(club).map(|c| c.finances.wage_budget_weekly).unwrap_or(0) - wages_of(world, club)
}

fn pay(world: &mut World, career: &mut Career, club: Id, amount: i64, field: impl Fn(&mut Ledger, i64)) {
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= amount;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        field(&mut cs.ledger, amount);
    }
}

fn receive(world: &mut World, career: &mut Career, club: Id, amount: i64) {
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance += amount;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.transfers_in += amount;
    }
}

// ------------------------------------------------------------ the deals

/// True when the player's own club runs this club's market itself.
fn user_runs(career: &Career, club: Id) -> bool {
    club == career.club_id && career.seat.trades()
}

fn club_name(world: &World, id: Option<Id>) -> String {
    id.and_then(|i| world.club(i)).map(|c| c.name.clone()).unwrap_or_else(|| "free agency".into())
}

pub(crate) fn busy(career: &Career, player: Id) -> bool {
    career.market.deals.iter().any(|d| d.open() && d.player_id == player && d.stage == Stage::Agreed)
}

/// Plain-English description of a permanent or loan offer's structure.
fn describe_offer(offer: &Offer, kind: DealKind) -> String {
    if kind == DealKind::Loan {
        let mut parts = vec![format!("{}% wages", offer.loan_wage_pct)];
        if let Some(m) = offer.mandatory_buy {
            parts.push(format!("obligation to buy for {}", money(m)));
        } else if let Some(o) = offer.option_to_buy {
            parts.push(format!("option to buy for {}", money(o)));
        }
        format!("loan ({})", parts.join(", "))
    } else {
        let mut extras = Vec::new();
        if offer.installments > 1 {
            extras.push(format!("in {} instalments", offer.installments));
        }
        if offer.sell_on_pct > 0 {
            extras.push(format!("{}% sell-on", offer.sell_on_pct));
        }
        if let Some(bb) = offer.buy_back_fee {
            extras.push(format!("{} buy-back", money(bb)));
        }
        if extras.is_empty() {
            money(offer.fee)
        } else {
            format!("{} ({})", money(offer.fee), extras.join(", "))
        }
    }
}

/// Extra fee owed outside `offer.fee` (U24 training compensation on pre-contracts).
fn deal_extra_fee(world: &World, kind: DealKind, player_id: Id, from: Option<Id>) -> i64 {
    if kind == DealKind::PreContract {
        world.player(player_id).map(|p| u24_training_compensation(world, p, from)).unwrap_or(0)
    } else {
        0
    }
}

/// Transfer fee committed by `offer` (including a mandatory buy obligation on a loan).
fn committed_fee(kind: DealKind, offer: &Offer) -> i64 {
    if kind == DealKind::Loan {
        offer.fee + offer.mandatory_buy.unwrap_or(0).max(0)
    } else {
        offer.fee
    }
}

/// Transfer budget already committed to pending agreed signings and active
/// loans with a mandatory obligation to buy for `club`.
pub(crate) fn reserved_budget(world: &World, career: &Career, club: Id) -> i64 {
    let agreed: i64 = career
        .market
        .deals
        .iter()
        .filter(|d| d.to == club && d.stage == Stage::Agreed && !d.preagreed)
        .map(|d| {
            let fee = committed_fee(d.kind, &d.offer) + deal_extra_fee(world, d.kind, d.player_id, d.from);
            let bonus = d.terms.as_ref().map(|t| t.signing_bonus.max(0)).unwrap_or(0);
            fee + bonus + d.agent_fee.max(0)
        })
        .sum();
    let loan_obligations: i64 = world
        .squad(club)
        .filter_map(|p| p.loan.as_ref().and_then(|l| l.clauses.mandatory_buy))
        .filter(|&fee| fee > 0)
        .sum();
    agreed + loan_obligations
}

/// Weekly wages already committed to pending agreed signings for `club`.
pub(crate) fn reserved_wages(career: &Career, club: Id) -> i64 {
    career
        .market
        .deals
        .iter()
        .filter(|d| d.to == club && d.stage == Stage::Agreed && !d.preagreed)
        .map(|d| {
            let wage = d.terms.as_ref().map(|t| t.wage_weekly.max(0)).unwrap_or(0);
            if d.kind == DealKind::Loan {
                wage * i64::from(d.offer.loan_wage_pct.min(100)) / 100
            } else {
                wage
            }
        })
        .sum()
}

/// Transfer budget left after subtracting pending agreed signings.
pub(crate) fn available_transfer_budget(world: &World, career: &Career, club: Id) -> i64 {
    let tb = world.club(club).map(|c| c.finances.transfer_budget).unwrap_or(0);
    (tb - reserved_budget(world, career, club)).max(0)
}

/// Weekly wage room left after subtracting pending agreed signings.
pub(crate) fn available_wage_room(world: &World, career: &Career, club: Id) -> i64 {
    wage_room(world, club) - reserved_wages(career, club)
}

/// Checks a club's transfer budget and wage room (net of pending agreed deals)
/// without checking senior squad capacity.
fn can_afford_finances(world: &World, career: &Career, club: Id, kind: DealKind, offer: &Offer, terms: Option<&Terms>, agent_fee: i64, extra_fee: i64) -> Result<(), String> {
    let c = world.club(club).ok_or("unknown club")?;
    // The full transfer fee (including any loan obligation to buy and U24
    // compensation) is committed against the available transfer budget;
    // instalments spread only the cash flow.
    let fee = committed_fee(kind, offer) + extra_fee;
    let costs = fee + terms.map(|t| t.signing_bonus).unwrap_or(0) + agent_fee;
    let avail_tb = available_transfer_budget(world, career, club);
    if costs > avail_tb {
        return Err(format!("That needs {} from the transfer budget, which is {}.", money(costs), money(avail_tb)));
    }
    if let Some(t) = terms {
        let wage = if kind == DealKind::Loan { t.wage_weekly * i64::from(offer.loan_wage_pct) / 100 } else { t.wage_weekly };
        let room = available_wage_room(world, career, club);
        let stretch = if c.finances.balance >= 50_000_000 { c.finances.wage_budget_weekly.max(0) / 10 } else { 0 };
        if wage > room + stretch {
            return Err(format!("A wage of {}/wk would break the wage budget ({} left).", money(wage), money((room + stretch).max(0))));
        }
    }
    Ok(())
}

/// Checks a club may sign a player now (squad room, money).
fn can_afford(world: &World, career: &Career, club: Id, kind: DealKind, offer: &Offer, terms: Option<&Terms>, agent_fee: i64, extra_fee: i64) -> Result<(), String> {
    let seniors = world.squad(club).filter(|p| p.squad == SquadRole::Senior).count();
    if seniors >= MAX_SENIORS() {
        return Err(format!("The squad is full ({MAX_SENIORS} senior players). Sell or release someone first.", MAX_SENIORS = MAX_SENIORS()));
    }
    can_afford_finances(world, career, club, kind, offer, terms, agent_fee, extra_fee)
}

pub fn money(v: i64) -> String {
    let a = v.abs() as f64;
    let s = if a >= 1_000_000.0 {
        format!("£{:.1}m", a / 1_000_000.0)
    } else if a >= 1_000.0 {
        format!("£{:.0}k", a / 1_000.0)
    } else {
        format!("£{a}")
    };
    if v < 0 {
        format!("-{s}")
    } else {
        s
    }
}

enum ClubReply {
    Accept,
    Counter(Offer),
    Reject(String),
}

/// The lowest release fee that applies to a bid from `buyer`: the plain
/// release clause, one that only clubs abroad, in a higher division or in a
/// continental competition this season may trigger, or a conditional one
/// (after relegation or a missed promotion) while it is open.
pub fn release_fee_for(world: &World, career: &Career, c: &crate::model::Contract, seller: Option<Id>, buyer: Id) -> Option<i64> {
    let k = &c.terms.clauses;
    let s = seller.and_then(|id| world.club(id));
    let b = world.club(buyer);
    let abroad = matches!((s, b), (Some(s), Some(b)) if !s.nation.is_empty() && !b.nation.is_empty() && s.nation != b.nation);
    let higher = matches!((s, b), (Some(s), Some(b)) if b.tier < s.tier);
    let continental = career.season.euro.iter().any(|cup| cup.entrants.contains(&buyer));
    let live = k.live_release.filter(|_| k.live_release_until.is_some_and(|d| career.date <= d));
    [
        c.release_clause,
        k.release_foreign.filter(|_| abroad),
        k.release_higher_division.filter(|_| higher),
        k.release_international.filter(|_| continental),
        live,
    ]
    .into_iter()
    .flatten()
    .min()
}

/// The fee at which the selling club has no say in a move to `buyer`: a
/// release clause open to the buyer, or a buy-back clause the buyer holds.
/// Paid in one go, it goes straight to personal terms.
pub fn binding_fee(world: &World, career: &Career, player: &Player, buyer: Id) -> Option<i64> {
    if player.loan.is_some() {
        return None;
    }
    let clause = player.contract.as_ref().and_then(|c| release_fee_for(world, career, c, player.club_id, buyer));
    let held = career
        .market
        .buy_back
        .get(&player.id)
        .filter(|(holder, _)| *holder == buyer)
        .filter(|_| career.market.buy_back_until.get(&player.id).is_none_or(|d| career.date <= *d))
        .map(|x| x.1);
    let ours = (buyer == career.club_id)
        .then(|| career.duties.buy_backs.iter().find(|b| b.player_id == player.id && Some(b.club_id) == player.club_id && career.date <= b.until))
        .flatten()
        .map(|b| b.price);
    [clause, held, ours].into_iter().flatten().min()
}

/// How much of a sell-on share the selling club expects to see: the chance
/// he is sold on for a fee, times how that fee compares with today's. High
/// for a young player with room to grow, next to nothing for a veteran.
fn resale_weight(world: &World, player: &Player) -> f64 {
    let age = world.age(&player.person);
    let headroom = f64::from(player.hidden.potential.saturating_sub(player.ability));
    let base = match age {
        0..=21 => 0.45,
        22..=24 => 0.32,
        25..=27 => 0.18,
        28..=29 => 0.08,
        _ => 0.02,
    };
    (base + if age <= 24 { (headroom / 100.0).min(0.15) } else { 0.0 }).min(0.6)
}

/// A bid under this share of the asking price is an insult from the start.
const INSULT_SHARE: f64 = 0.25;
const INSULTED: &str = "They called the bid an insult and slammed the phone down. They won't discuss him with you for a month.";
/// Days the selling club won't talk after an insulting bid.
const INSULT_COOLDOWN: i64 = 30;

/// The selling club's answer to an offer.
/// `rounds` is how many counters there have been; `concede` how many of
/// them the buyer answered by raising his offer (the asking price only comes
/// down for those).
fn seller_reply(world: &World, career: &Career, player: &Player, offer: &Offer, kind: DealKind, rounds: u8, concede: u8, buyer: Id) -> ClubReply {
    let name = player.person.full_name();
    if player.loan.is_some() {
        return ClubReply::Reject(format!("{name} is out on loan and cannot move until the loan ends."));
    }
    // A release clause (or a buy-back the buyer holds) met in one payment:
    // the selling club has no say.
    if kind == DealKind::Permanent {
        if let Some(clause) = binding_fee(world, career, player, buyer) {
            if offer.fee >= clause && offer.installments <= 1 {
                return ClubReply::Accept;
            }
        }
    }
    if player.position == Position::GK && player.squad == SquadRole::Senior {
        let keepers = player.club_id.map(|c| world.squad(c).filter(|p| p.squad == SquadRole::Senior && p.position == Position::GK).count()).unwrap_or(3);
        if keepers <= 2 {
            return ClubReply::Reject(format!("{name} is one of only two senior goalkeepers and is not for sale."));
        }
    }
    let asking = asking_price_for(world, career, player, buyer).max(1);
    if kind == DealKind::Loan {
        let parent = player.club_id.unwrap_or(0);
        let rank = ranked_seniors(world, parent).iter().position(|p| p.id == player.id).unwrap_or(30);
        let listed = career.market.loan_listed.contains(&player.id);
        if !listed && rank < 14 && player.squad == SquadRole::Senior {
            return ClubReply::Reject(format!("{name} is part of their plans and is not available on loan."));
        }
        // An obligation to buy at the asking price is a sale in all but
        // name: the wage share matters much less then.
        let obliged = offer.mandatory_buy.is_some_and(|m| m >= asking);
        let want_pct: u8 = match (listed, obliged) {
            (_, true) => 25,
            (true, false) => 50,
            (false, false) => 75,
        };
        // The parent would rather he never faced them: letting him play
        // against them, with no fee to lift the ban, costs a bigger wage share.
        let scope = offer.vs_parent.unwrap_or_default();
        let open_to_play = match scope {
            crate::model::ParentClause::BarredAll => 0u8,
            crate::model::ParentClause::MayPlay => 15,
            _ if offer.vs_parent_fee.is_some_and(|f| f > 0) => 0,
            _ => 8,
        };
        let option_ok = obliged || offer.option_to_buy.map(|o| o >= asking).unwrap_or(true);
        if offer.loan_wage_pct >= want_pct.saturating_add(open_to_play).min(100) && option_ok {
            return ClubReply::Accept;
        }
        if rounds >= 3 {
            return ClubReply::Reject("They have heard enough and end the loan talks.".into());
        }
        let mut c = offer.clone();
        if open_to_play > 0 {
            // Their counter bars him from facing them.
            c.vs_parent = Some(crate::model::ParentClause::BarredAll);
            c.vs_parent_fee = None;
        }
        c.loan_wage_pct = c.loan_wage_pct.max(want_pct);
        if let Some(o) = c.option_to_buy {
            c.option_to_buy = Some(o.max(asking));
        }
        return ClubReply::Counter(c);
    }
    // A sell-on share is worth what the club expects to see of it; a
    // realistic buy-back (at 1× to 3× the asking price) keeps a way back, worth a little.
    let sell_on = f64::from(offer.sell_on_pct) / 100.0 * resale_weight(world, player);
    let buy_back = if offer.buy_back_fee.is_some_and(|b| b >= asking && b <= asking.saturating_mul(3)) { 0.03 } else { 0.0 };
    let worth = offer.fee as f64 * (1.0 - 0.04 * f64::from(offer.installments.saturating_sub(1))) * (1.0 + sell_on + buy_back);
    let a = asking as f64;
    if worth >= a * (1.0 - 0.03 * f64::from(concede)) {
        return ClubReply::Accept;
    }
    if rounds >= 4 {
        return ClubReply::Reject("Talks have gone on long enough; they will not sell at that price.".into());
    }
    if worth < a * INSULT_SHARE {
        return ClubReply::Reject(INSULTED.into());
    }
    if worth < a * 0.5 && rounds > 0 {
        return ClubReply::Reject("They found the offer insulting and have ended talks.".into());
    }
    let mut c = offer.clone();
    c.fee = round_fee((a * (1.0 - 0.03 * f64::from(concede))).max(offer.fee as f64));
    ClubReply::Counter(c)
}

fn new_deal(world: &World, career: &mut Career, player: &Player, to: Id, kind: DealKind, offer: Offer) -> u32 {
    let id = career.market.next_deal_id;
    career.market.next_deal_id += 1;
    let from = match kind {
        DealKind::Free => None,
        _ => player.club_id,
    };
    let _ = world;
    career.market.deals.push(Deal {
        id,
        player_id: player.id,
        player_name: player.person.full_name(),
        from,
        to,
        kind,
        offer,
        counter: None,
        demand: None,
        terms: None,
        agent_fee: 0,
        stage: Stage::ClubTalks,
        rounds: 0,
        terms_rounds: 0,
        created: career.date,
        updated: career.date,
        completes: None,
        note: String::new(),
        ai_next: None,
        bonuses: None,
        stalls: 0,
        preagreed: false,
    });
    id
}

fn deal_mut(career: &mut Career, id: u32) -> Result<&mut Deal, String> {
    career.market.deals.iter_mut().find(|d| d.id == id).ok_or_else(|| "unknown deal".into())
}

/// The kind of deal a bid makes. A player in the last months of his
/// contract can sign a pre-contract for nothing, or, while the window is
/// open, be bought now for a fee (`fee_now`).
fn kind_for(world: &World, player: &Player, buyer_club: Id, today: Date, window_open: bool, loan: bool, fee_now: bool) -> DealKind {
    if player.club_id.is_none() {
        DealKind::Free
    } else if loan {
        DealKind::Loan
    } else if pre_contract_allowed_for(world, player, buyer_club, today) && !(fee_now && window_open) {
        DealKind::PreContract
    } else {
        DealKind::Permanent
    }
}

/// Moves a deal to personal terms with the player's demand.
fn open_terms(world: &World, career: &mut Career, deal_id: u32) -> Result<(), String> {
    let d = career.market.deals.iter().find(|d| d.id == deal_id).ok_or("unknown deal")?.clone();
    let player = world.player(d.player_id).ok_or("player gone")?;
    if d.kind == DealKind::Loan {
        // A loan keeps the player's contract; no personal terms beyond agreeing to go.
        let terms = Terms {
            wage_weekly: player.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0),
            years: 0,
            signing_bonus: 0,
            release_clause: None,
            relegation_release: None,
            appearance_bonus: 0,
            goal_bonus: 0,
            role: role_at(world, d.to, player),
        };
        let deal = deal_mut(career, deal_id)?;
        deal.demand = Some(terms.clone());
        deal.terms = Some(terms);
        deal.stage = Stage::PersonalTerms;
        return Ok(());
    }
    let dem = demand(world, career, d.to, player, d.kind);
    let fee = agent_fee(d.offer.fee, dem.wage_weekly, d.kind);
    let deal = deal_mut(career, deal_id)?;
    deal.demand = Some(dem);
    deal.agent_fee = fee;
    deal.stage = Stage::PersonalTerms;
    super::extra::clubhouse::maybe_trigger_first_option(world, career, deal_id);
    Ok(())
}

/// Exercises an active first-option matching-bid right on a player at an
/// affiliated/partner club: matches the rival club's accepted fee and opens
/// PersonalTerms directly without club-to-club talks.
pub fn exercise_first_option(world: &mut World, career: &mut Career, player_id: Id) -> Result<String, String> {
    let club = user_check(career)?;
    let notice = career
        .extra
        .clubhouse
        .first_options
        .iter()
        .find(|f| f.player_id == player_id)
        .cloned()
        .ok_or("There is no active first-option notice for that player.")?;
    if notice.expires < career.date {
        career.extra.clubhouse.first_options.retain(|f| f.player_id != player_id);
        return Err("The first-option window to match that bid has expired.".into());
    }
    let p = world.player(player_id).ok_or("unknown player")?.clone();
    if p.club_id != Some(notice.seller) || p.loan.is_some() {
        career.extra.clubhouse.first_options.retain(|f| f.player_id != player_id);
        return Err("That player has already left the selling club.".into());
    }
    if career.market.deals.iter().any(|d| d.open() && d.player_id == player_id && d.to == club) {
        return Err("You already have talks running for this player.".into());
    }
    if busy(career, player_id) {
        return Err(format!("{} has already agreed terms with another club.", p.person.full_name()));
    }
    let offer = Offer::fee(notice.fee);
    validate_offer(&offer, DealKind::Permanent, career.date)?;
    super::extra::registration::permit_check(world, career, club, &p)?;
    let check_fee = committed_fee(DealKind::Permanent, &offer);
    super::extra::fairplay::signing_check(career, check_fee)?;
    super::extra::clubhouse::signing_check(career, check_fee)?;
    player_interest(world, career, club, &p)?;
    can_afford(world, career, club, DealKind::Permanent, &offer, None, 0, 0)?;
    let id = new_deal(world, career, &p, club, DealKind::Permanent, offer);
    if let Ok(deal) = deal_mut(career, id) {
        deal.note = format!("First-option bid matched at {}; open contract talks with the player.", money(notice.fee));
    }
    open_terms(world, career, id)?;
    // Give the user club a real negotiation window so the rival AI deal cannot
    // auto-complete the next morning while personal terms are underway.
    let min_rival_next = career.date.add_days(5);
    if let Some(rival) = career.market.deals.iter_mut().find(|d| d.id == notice.rival_deal_id && d.open() && d.stage != Stage::Agreed) {
        if rival.ai_next.is_none_or(|dt| dt < min_rival_next) {
            rival.ai_next = Some(min_rival_next);
        }
    }
    career.extra.clubhouse.first_options.retain(|f| f.player_id != player_id);
    Ok(format!(
        "Matched the {} bid for {} under your first-option clause. Head to Transfers to agree personal terms.",
        money(notice.fee),
        p.person.full_name()
    ))
}

pub(crate) fn collapse(career: &mut Career, deal_id: u32, why: String) {
    if let Some(d) = career.market.deals.iter_mut().find(|d| d.id == deal_id) {
        d.stage = Stage::Collapsed;
        d.counter = None;
        d.note = why;
        d.updated = career.date;
        d.ai_next = None;
    }
}

/// Clears any sell-on and buy-back clauses tied to `player_id`'s previous club
/// transfer (called on permanent moves, free/Bosman moves, mutual release, and
/// contract expiry so old clauses never leak onto a future club).
pub(crate) fn clear_resale_clauses(career: &mut Career, player_id: Id) {
    career.market.sell_on.remove(&player_id);
    career.market.buy_back.remove(&player_id);
    career.market.buy_back_until.remove(&player_id);
    career.duties.buy_backs.retain(|b| b.player_id != player_id);
}

/// Personal terms agreed: medical, then complete now or when the window opens.
fn agree(world: &mut World, career: &mut Career, deal_id: u32) -> Result<(), String> {
    let d = career.market.deals.iter().find(|d| d.id == deal_id).ok_or("unknown deal")?.clone();
    let player = world.player(d.player_id).ok_or("player gone")?.clone();
    if !d.preagreed {
        let extra_fee = deal_extra_fee(world, d.kind, d.player_id, d.from);
        let fee = committed_fee(d.kind, &d.offer) + extra_fee;
        if fee > 0 {
            if let Some(until) = super::extra::fairplay::club_embargo(career, d.to) {
                let why = format!("{} is under a transfer embargo until {until}.", club_name(world, Some(d.to)));
                collapse(career, deal_id, why.clone());
                notify(world, career, &d, "Transfer embargo", why);
                return Ok(());
            }
            if let Some(until) = super::extra::clubhouse::club_takeover_freeze(career, d.to) {
                let why = format!("Paid signings at {} are frozen during takeover talks until {until}.", club_name(world, Some(d.to)));
                collapse(career, deal_id, why.clone());
                notify(world, career, &d, "Takeover freeze", why);
                return Ok(());
            }
        }
    }
    if d.kind != DealKind::Loan && !medical(career, &player) {
        let buyer = club_name(world, Some(d.to));
        let why = format!("{} failed the medical.", player.person.full_name());
        crate::talk::memory::remember(
            career,
            crate::talk::Who::Player(player.id),
            crate::talk::memory::Kind::Injury,
            &[],
            &format!("failed a medical on a move to {buyer}"),
            -4,
            6,
        );
        if d.from == Some(career.club_id) {
            career.talk.shift_mood(player.id, -5);
            super::dynamics::note_event(
                career,
                format!("{}'s move to {buyer} collapsed after a failed medical.", player.person.full_name()),
                -1,
                Some(player.id),
            );
        }
        collapse(career, deal_id, why.clone());
        notify(world, career, &d, "Medical failed", why);
        return Ok(());
    }
    let today = career.date;
    let completes = match d.kind {
        DealKind::Free => today,
        DealKind::PreContract => Date::new(today.year, 7, 1),
        _ => next_window_opens_now(career),
    };
    {
        let deal = deal_mut(career, deal_id)?;
        deal.stage = Stage::Agreed;
        deal.completes = Some(completes);
        deal.updated = today;
    }
    if completes <= today {
        complete(world, career, deal_id);
    } else {
        let when = completes.to_string();
        let text = if d.kind == DealKind::PreContract {
            format!("{} has signed a pre-contract and joins {} on {when}.", player.person.full_name(), club_name(world, Some(d.to)))
        } else {
            format!("{} will join {} when the window opens on {when}.", player.person.full_name(), club_name(world, Some(d.to)))
        };
        deal_mut(career, deal_id)?.note = text.clone();
        notify(world, career, &d, "Deal agreed", text);
    }
    Ok(())
}

fn notify(world: &World, career: &mut Career, d: &Deal, subject: &str, body: String) {
    let user = career.club_id;
    if d.to == user || d.from == Some(user) {
        let _ = world;
        career.message("Director of football", subject, body);
    }
}

fn contract_end(today: Date, years: u8) -> Date {
    let base = if today.month >= 7 { today.year + 1 } else { today.year };
    Date::new(base + i32::from(years.max(1)) - 1, 6, 30)
}

/// When a renewal signed on `today` runs out. Because the player is already
/// signed for the season under way, a renewal adds `years` full seasons beyond
/// the current season's 30 June so every length 1..=5 ends on a distinct year.
fn renewal_end(today: Date, years: u8) -> Date {
    contract_end(today, years.max(1).saturating_add(1))
}

/// Carries out an agreed deal: money, registration and news.
fn complete(world: &mut World, career: &mut Career, deal_id: u32) {
    let Some(d) = career.market.deals.iter().find(|d| d.id == deal_id).cloned() else { return };
    let Some(idx) = world.players.iter().position(|p| p.id == d.player_id) else {
        collapse(career, deal_id, "The player is no longer available.".into());
        return;
    };
    // The player must still be where the deal found him.
    let at = world.players[idx].club_id;
    let parent = world.players[idx].loan.as_ref().map(|l| l.parent_id);
    let still_there = match d.kind {
        DealKind::Free => at.is_none(),
        DealKind::PreContract => parent.or(at) == d.from || at.is_none(),
        _ => at == d.from && parent.is_none(),
    };
    if !still_there || at == Some(d.to) {
        collapse(career, deal_id, "The player moved elsewhere first.".into());
        return;
    }
    if let (DealKind::Loan, Some(from)) = (d.kind, d.from) {
        if let Err(why) = super::extra::registration::loan_check(world, &world.players[idx], from, d.to) {
            collapse(career, deal_id, why);
            return;
        }
    }
    if !d.preagreed {
        if let Err(why) = super::extra::registration::permit_check(world, career, d.to, &world.players[idx]) {
            collapse(career, deal_id, why.clone());
            notify(world, career, &d, "Work permit refused", why);
            return;
        }
    }
    let mut seniors = world.squad(d.to).filter(|p| p.squad == SquadRole::Senior).count();
    if seniors >= MAX_SENIORS() && !d.preagreed && !user_runs(career, d.to) {
        ai_make_room(world, career, d.to, MAX_SENIORS().saturating_sub(1));
        seniors = world.squad(d.to).filter(|p| p.squad == SquadRole::Senior).count();
    }
    if seniors >= MAX_SENIORS() && !d.preagreed {
        collapse(career, deal_id, "The buying club had no room to register the player.".into());
        return;
    }
    let today = career.date;
    let terms = d.terms.clone().unwrap_or_else(|| demand(world, career, d.to, &world.players[idx], d.kind));
    let name = d.player_name.clone();
    let value = world.players[idx].value;
    // Money.
    match d.kind {
        DealKind::Permanent => {
            let seller = d.from.unwrap_or(0);
            let parts = i64::from(d.offer.installments.clamp(1, 3));
            let first = d.offer.fee - d.offer.fee / parts * (parts - 1);
            pay(world, career, d.to, first, |l, v| l.transfers_out += v);
            receive(world, career, seller, first);
            // An earlier club's sell-on share comes out of the seller's fee,
            // part by part as the fee is paid.
            let owed_share = career.market.sell_on.get(&d.player_id).copied().filter(|&(owed, _)| owed != seller);
            if let Some((owed, pct)) = owed_share {
                let share = first * i64::from(pct) / 100;
                pay(world, career, seller, share, |l, v| l.transfers_in -= v);
                receive(world, career, owed, share);
            }
            for k in 1..parts {
                career.market.installments.push(Installment {
                    from: d.to,
                    to: seller,
                    amount: d.offer.fee / parts,
                    due: Date::new(today.year + i32::from(today.month >= 7) + k as i32 - 1, 7, 1),
                    player_name: name.clone(),
                    sell_on: owed_share,
                });
            }
            let sell_on_total = owed_share.map_or(0, |(_, pct)| d.offer.fee * i64::from(pct) / 100);
            clear_resale_clauses(career, d.player_id);
            if d.offer.sell_on_pct > 0 {
                career.market.sell_on.insert(d.player_id, (seller, d.offer.sell_on_pct));
            }
            if let Some(bb) = d.offer.buy_back_fee.filter(|&v| v > 0) {
                let until = Date::new(today.year + super::duties::squad::BUY_BACK_YEARS(), today.month, today.day.min(28));
                if seller == career.club_id {
                    // Ours to use: it joins the buy-backs on the squad page.
                    career.duties.buy_backs.retain(|b| b.player_id != d.player_id);
                    career.duties.buy_backs.push(super::duties::squad::BuyBack { player_id: d.player_id, name: name.clone(), club_id: d.to, price: bb, until });
                } else {
                    career.market.buy_back.insert(d.player_id, (seller, bb));
                    career.market.buy_back_until.insert(d.player_id, until);
                }
            }
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == d.to) {
                c.finances.transfer_budget -= d.offer.fee;
            }
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == seller) {
                c.finances.transfer_budget += (d.offer.fee - sell_on_total).max(0) / 2;
            }
            career.market.season_fees += d.offer.fee;
            career.market.season_values += value;
        }
        DealKind::Loan => {
            if d.offer.fee > 0 {
                let parent = d.from.unwrap_or(0);
                pay(world, career, d.to, d.offer.fee, |l, v| l.transfers_out += v);
                receive(world, career, parent, d.offer.fee);
                if let Some(c) = world.clubs.iter_mut().find(|c| c.id == d.to) {
                    c.finances.transfer_budget -= d.offer.fee;
                }
            }
        }
        DealKind::PreContract => {
            clear_resale_clauses(career, d.player_id);
            if let Some(seller) = d.from {
                let comp = u24_training_compensation(world, &world.players[idx], Some(seller));
                if comp > 0 {
                    pay(world, career, d.to, comp, |l, v| l.transfers_out += v);
                    receive(world, career, seller, comp);
                    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == d.to) {
                        c.finances.transfer_budget -= comp;
                    }
                    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == seller) {
                        c.finances.transfer_budget += comp / 2;
                    }
                }
            }
        }
        DealKind::Free => {
            clear_resale_clauses(career, d.player_id);
        }
    }
    // Recruitment results: signings and sales of the career's club.
    if d.to == career.club_id && d.kind != DealKind::Loan {
        super::scouting::note_signing(world, career, d.player_id, d.offer.fee);
    } else if d.from == Some(career.club_id) && d.kind != DealKind::Loan {
        super::scouting::note_sale(career, d.player_id, d.offer.fee);
    }
    if d.kind == DealKind::Permanent {
        // A loyalty bonus on the old contract: his share if the club sold
        // him, nothing if he forced the move through his release clause.
        let forced = d.offer.installments <= 1
            && world.players[idx].contract.as_ref().and_then(|c| release_fee_for(world, career, c, d.from, d.to)).is_some_and(|f| d.offer.fee >= f);
        let ending = if forced { super::extra::contracts::Ending::ByPlayer } else { super::extra::contracts::Ending::ByClub };
        super::extra::contracts::settle_loyalty(world, career, d.player_id, ending);
    } else if d.kind == DealKind::PreContract {
        super::extra::contracts::settle_loyalty(world, career, d.player_id, super::extra::contracts::Ending::Served);
    }
    // His market value keeps his old club's standing for a while.
    if let Some(rep) = d.from.and_then(|c| world.club(c)).map(|c| c.reputation) {
        if d.kind != DealKind::Loan {
            career.market.value_rep.entry(d.player_id).or_insert(rep);
        }
    }
    let costs = terms.signing_bonus + d.agent_fee;
    if costs > 0 {
        pay(world, career, d.to, costs, |l, v| l.fees_and_bonuses += v);
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == d.to) {
            c.finances.transfer_budget -= costs;
        }
    }
    if d.to == career.club_id && d.agent_fee > 0 {
        super::extra::contracts::note_agent_fee(career, d.player_id, d.agent_fee);
    }
    // Pre-registration snapshots for domino needs and dressing-room reactions.
    let buyer_label = club_name(world, Some(d.to));
    let moved_pos = world.players[idx].position;
    let moved_ability = world.players[idx].ability;
    if d.kind == DealKind::Permanent {
        if let Some(seller) = d.from {
            if seller == career.club_id && career.seat.at_club() && !career.sacked {
                super::dynamics::on_leader_sold(world, career, d.player_id, &buyer_label);
                super::supporters::on_player_sold(world, career, seller, d.to, d.player_id);
            } else {
                super::dynamics::on_ai_leader_sold(world, career, seller, d.player_id);
                if !user_runs(career, seller) || career.sacked {
                    let seller_rank = ranked_seniors(world, seller).iter().position(|q| q.id == d.player_id).unwrap_or(99);
                    if seller_rank < 14 {
                        let list = career.market.pending_needs.entry(seller).or_default();
                        list.retain(|(_, exp)| *exp >= today);
                        if list.len() < 3 {
                            list.push((moved_pos, today.add_days(21)));
                        }
                    }
                }
            }
        }
    }
    let user_arrival_ctx = if d.to == career.club_id && career.seat.at_club() {
        let lvl = first_eleven_level(world, career.club_id);
        let displaced: Vec<(Id, u8, u8)> = world
            .squad(career.club_id)
            .filter(|q| {
                q.id != d.player_id
                    && q.squad == SquadRole::Senior
                    && q.position == moved_pos
                    && q.ability < moved_ability
                    && !career.market.listed.contains(&q.id)
                    && career.players.get(&q.id).is_none_or(|st| st.injury_days < 28)
                    && matches!(role_at(world, career.club_id, q), Role::Star | Role::Key | Role::Regular)
            })
            .map(|q| (q.id, q.hidden.personality.ambition, q.hidden.personality.self_confidence))
            .collect();
        Some((lvl, displaced))
    } else {
        None
    };
    // Registration.
    let p = &mut world.players[idx];
    if d.kind == DealKind::Loan {
        p.loan = Some(Loan {
            parent_id: d.from.unwrap_or(0),
            until: d.offer.loan_until.unwrap_or(Date::new(today.year + i32::from(today.month >= 7), 6, 30)),
            wage_pct: d.offer.loan_wage_pct.min(100),
            option_to_buy: d.offer.option_to_buy,
            clauses: crate::model::LoanClauses {
                mandatory_buy: d.offer.mandatory_buy,
                vs_parent: d.offer.vs_parent.unwrap_or_default(),
                vs_parent_fee: d.offer.vs_parent_fee.filter(|&f| f > 0),
                ..Default::default()
            },
        });
    } else {
        p.loan = None;
        let mut ct = d.bonuses.clone().unwrap_or_default();
        ct.started = Some(today);
        ct.agreed = Some(d.updated.min(today));
        ct.status = Some(terms.role);
        ct.signing_bonus = terms.signing_bonus;
        if terms.appearance_bonus > 0 {
            ct.appearance_bonus = terms.appearance_bonus;
        }
        if terms.goal_bonus > 0 {
            ct.goal_bonus = terms.goal_bonus;
        }
        if terms.relegation_release.is_some() {
            ct.clauses.release_on_relegation = terms.relegation_release;
        }
        p.contract = Some(Contract {
            wage_weekly: terms.wage_weekly,
            expires: contract_end(today, terms.years),
            squad_number: None,
            release_clause: terms.release_clause,
            terms: ct,
        });
        if matches!(p.squad, SquadRole::Reserve) || (p.squad == SquadRole::Youth && p.person.birth_date.age_on(today) >= 18) {
            p.squad = SquadRole::Senior;
        }
    }
    p.club_id = Some(d.to);
    if d.kind == DealKind::Loan {
        // Every non-obligation loan can be cut short from a date (see `extra::loans`).
        super::extra::loans::started_in(world, career, d.player_id, today);
    }
    career.players.entry(d.player_id).or_default();
    career.extra.registration.left_out.remove(&d.player_id);
    career.extra.registration.ai_left_out.remove(&d.player_id);
    career.extra.registration.ai_synced_day = None;
    career.market.listed.remove(&d.player_id);
    career.market.loan_listed.remove(&d.player_id);
    if d.to == career.club_id {
        career.market.shortlist.retain(|&id| id != d.player_id);
    } else if career.market.shortlist.contains(&d.player_id) {
        let buyer_name = club_name(world, Some(d.to));
        let move_desc = if d.kind == DealKind::Loan {
            format!("joined {buyer_name} on loan")
        } else if d.offer.fee > 0 {
            format!("signed for {buyer_name} for {}", money(d.offer.fee))
        } else {
            format!("signed for {buyer_name} on a free transfer")
        };
        career.message(
            "Scouting",
            "Shortlisted player moved",
            format!("{name} has {move_desc}. He remains on your shortlist so you can keep tracking him."),
        );
    }
    career.market.head_turned.remove(&d.player_id);
    career.market.rival_signed.remove(&d.player_id);
    career.market.follow_ups.retain(|f| f.player_id != d.player_id);
    // Clear any domino need this signing satisfied.
    if let Some(needs) = career.market.pending_needs.get_mut(&d.to) {
        if let Some(pos_i) = needs.iter().position(|(pos, _)| *pos == moved_pos) {
            needs.remove(pos_i);
        }
        if needs.is_empty() {
            career.market.pending_needs.remove(&d.to);
        }
    }
    // Dressing-room reactions to a new arrival at the user's club.
    if let Some((lvl_before, displaced)) = user_arrival_ctx {
        for (incumbent, ambition, self_conf) in displaced {
            let dip = if ambition >= 70 { -8 } else { -5 };
            career.talk.shift_mood(incumbent, dip);
            career.market.rival_signed.insert(incumbent, (name.clone(), today.add_days(35)));
            crate::talk::memory::remember(
                career,
                crate::talk::Who::Player(incumbent),
                crate::talk::memory::Kind::Dropped,
                &[crate::talk::Who::User],
                &format!("signed {name} in his position"),
                -3,
                5,
            );
            if ambition >= 65 || self_conf >= 70 {
                let reason = format!("Bringing {name} in puts my starting spot in doubt. Where do I stand in your plans now?");
                crate::talk::initiative::ask(
                    world,
                    career,
                    crate::talk::initiative::Ask::new(
                        crate::talk::Who::Player(incumbent),
                        crate::talk::comms::Subject::Transfer,
                        &reason,
                        format!("rival-signed-{incumbent}-{}", d.player_id),
                    )
                    .days(6),
                );
            }
        }
        if let Some(new_p) = world.player(d.player_id) {
            if rank_at(world, career.club_id, new_p) < 3 && f64::from(moved_ability) >= lvl_before + 3.0 {
                let mates: Vec<Id> = world
                    .squad(career.club_id)
                    .filter(|q| q.squad == SquadRole::Senior && q.id != d.player_id)
                    .map(|q| q.id)
                    .collect();
                for m in mates {
                    career.talk.shift_mood(m, 3);
                }
                super::dynamics::note_event(
                    career,
                    format!("The arrival of marquee signing {name} has lifted spirits across the dressing room."),
                    1,
                    Some(d.player_id),
                );
                super::supporters::remember(
                    career,
                    career.club_id,
                    super::supporters::TerraceKind::BigSigning,
                    format!("Signed marquee star {name}"),
                    6,
                    7,
                    Some(d.player_id),
                );
                super::supporters::nudge_fan_mood(career, 8);
            }
        }
    }
    // Other bids for the player are over.
    for other in career.market.deals.iter_mut().filter(|o| o.id != deal_id && o.player_id == d.player_id && o.open()) {
        other.stage = Stage::Collapsed;
        other.counter = None;
        other.ai_next = None;
        other.note = format!("{name} joined {} instead.", world.clubs.iter().find(|c| c.id == d.to).map(|c| c.name.as_str()).unwrap_or("another club"));
    }
    if let Some(deal) = career.market.deals.iter_mut().find(|x| x.id == deal_id) {
        deal.stage = Stage::Done;
        deal.updated = today;
        deal.completes = Some(today);
    }
    let fee_text = match d.kind {
        DealKind::Permanent => money(d.offer.fee),
        DealKind::Loan => "loan".into(),
        _ => "free".into(),
    };
    let text = format!("{name} joins {} from {} ({fee_text}).", club_name(world, Some(d.to)), club_name(world, d.from));
    career.market.news.push(News {
        date: today,
        player_id: d.player_id,
        player_name: name.clone(),
        from: d.from,
        to: Some(d.to),
        kind: d.kind,
        fee: if matches!(d.kind, DealKind::Loan | DealKind::Permanent) { d.offer.fee } else { 0 },
        text: text.clone(),
    });
    career.market.history.push(career.market.news.last().cloned().unwrap());
    trim_news(career);
    notify(world, career, &d, "Transfer complete", text);
}

/// A free agent signed by another club outside the usual negotiation
/// (the monthly signings of clubs short of players): it makes the
/// transfer news like any other move.
pub(crate) fn note_free_signing(world: &World, career: &mut Career, player: Id, club: Id) {
    let Some(p) = world.player(player) else { return };
    let name = p.person.full_name();
    let text = format!("{name} joins {} on a free transfer.", club_name(world, Some(club)));
    career.market.news.push(News {
        date: career.date,
        player_id: player,
        player_name: name,
        from: None,
        to: Some(club),
        kind: DealKind::Free,
        fee: 0,
        text,
    });
    career.market.history.push(career.market.news.last().cloned().unwrap());
    trim_news(career);
}

/// A free agent signed outside a deal (the season-end squad top-up): a
/// news line, so his latest move is on record like any other.
pub(crate) fn record_free_signing(world: &World, career: &mut Career, player_id: Id, club: Id) {
    let today = career.date;
    let Some(p) = world.player(player_id) else { return };
    let name = p.person.full_name();
    let text = format!("{name} joins {} on a free transfer.", club_name(world, Some(club)));
    career.market.news.push(News { date: today, player_id, player_name: name, from: None, to: Some(club), kind: DealKind::Free, fee: 0, text });
    career.market.history.push(career.market.news.last().cloned().unwrap());
    trim_news(career);
}

fn trim_news(career: &mut Career) {
    let n = career.market.news.len();
    if n > NEWS_KEEP {
        career.market.news.drain(0..n - NEWS_KEEP);
    }
}

// ------------------------------------------------------- player actions

fn user_check(career: &Career) -> Result<Id, String> {
    if career.sacked {
        return Err("the career is over".into());
    }
    if !career.seat.trades() {
        return Err(if career.seat.person.is_some() {
            "Only the club can sign or release players.".into()
        } else if career.seat.owner {
            "The manager handles signings; as owner you set the budgets.".into()
        } else {
            "Signings and releases are for the manager or the director of football.".into()
        });
    }
    Ok(career.club_id)
}

/// The owning club's view of a player before any bid.
#[derive(Debug, Clone, Serialize)]
pub struct Enquiry {
    pub player_id: Id,
    pub available: bool,
    pub reason: String,
    pub asking_price: i64,
    pub release_clause: Option<i64>,
    pub loan_available: bool,
    pub kind: DealKind,
    pub interested: bool,
    pub interest_note: String,
    pub expected_wage: i64,
    pub window_open: bool,
    pub window_note: String,
    /// A pre-contract target the club can also buy now for a fee, while the
    /// window is open: what his club asks.
    pub fee_now: Option<i64>,
}

pub fn enquire(world: &World, career: &Career, player_id: Id) -> Result<Enquiry, String> {
    let club = user_check(career)?;
    let p = world.player(player_id).ok_or("unknown player")?;
    if p.club_id == Some(club) {
        return Err("that player is already yours".into());
    }
    let window_close = window_closes_now(career);
    let window_open = window_close.is_some();
    let kind = kind_for(world, p, club, career.date, window_open, false, false);
    let comp = if kind == DealKind::PreContract { u24_training_compensation(world, p, p.club_id) } else { 0 };
    let asking = if kind == DealKind::Free {
        0
    } else if kind == DealKind::PreContract {
        comp
    } else {
        asking_price_for(world, career, p, club)
    };
    let parent = p.club_id.unwrap_or(0);
    let rank = ranked_seniors(world, parent).iter().position(|q| q.id == p.id).unwrap_or(30);
    let loan_available =
        p.club_id.is_some() && p.loan.is_none() && (career.market.loan_listed.contains(&p.id) || rank >= 14 || matches!(p.squad, SquadRole::Youth | SquadRole::Reserve));
    let domestic_eng_wait = p.loan.is_none()
        && career.date.month < 6
        && p.contract.as_ref().is_some_and(|c| c.expires == Date::new(career.date.year, 6, 30))
        && p.club_id.is_some_and(|id| world.club_nation(id) == "ENG")
        && world.club_nation(club) == "ENG";
    let rival_tax = p.club_id.is_some_and(|s| rivalry_mult(world, career, s, club) > 1.05);
    let ffp_sale = p.club_id.is_some_and(|s| is_ffp_stressed(world, career, s));
    let (available, reason) = if p.loan.is_some() {
        (false, "Out on loan until the end of the loan.".to_string())
    } else if kind == DealKind::Free {
        (true, "A free agent: no fee, just a contract.".to_string())
    } else if kind == DealKind::PreContract {
        if comp > 0 {
            (true, format!("Bosman pre-contract: joins 1 July (under-24 training compensation: {}).", money(comp)))
        } else {
            (true, "Bosman pre-contract: contract ends 30 June, joins free on 1 July.".to_string())
        }
    } else if domestic_eng_wait {
        (true, "Contract ends 30 June: domestic pre-contracts open 1 June (or bid a fee now).".to_string())
    } else if ffp_sale {
        (true, "Under FFP pressure: the club needs to raise funds and may sell at a discount.".to_string())
    } else if rival_tax {
        (true, "Rival club: they will demand a steep premium to sell to you.".to_string())
    } else if career.market.listed.contains(&p.id) {
        (true, "Transfer listed: the club wants to sell.".to_string())
    } else if rank < 3 {
        (true, "A key player: they will only sell for a big fee.".to_string())
    } else {
        (true, "They will listen to offers.".to_string())
    };
    let interest = player_interest(world, career, club, p);
    let window_note = if let Some(close) = window_close {
        format!("The window closes on {close}.")
    } else {
        format!("The window is shut until {}; an agreed deal completes then.", next_window_opens_now(career))
    };
    Ok(Enquiry {
        player_id,
        available,
        reason,
        asking_price: asking,
        release_clause: binding_fee(world, career, p, club),
        loan_available,
        kind,
        interested: interest.is_ok(),
        interest_note: interest.err().unwrap_or_else(|| "The player is open to talking.".into()),
        expected_wage: demand(world, career, club, p, kind).wage_weekly,
        window_open,
        window_note,
        fee_now: (kind == DealKind::PreContract && window_open).then(|| asking_price_for(world, career, p, club).max(comp)),
    })
}

/// Returns `(wage_limit, upfront_limit)` for a user transfer deal at personal
/// terms, matching `can_afford_finances` (remaining wage room including big-cash
/// stretch, and remaining transfer budget after committed transfer fee + U24 comp).
pub(crate) fn deal_budget_limits(world: &World, career: &Career, deal_id: u32) -> (i64, i64) {
    let club = career.club_id;
    let c = world.club(club);
    let room = available_wage_room(world, career, club);
    let stretch = c
        .filter(|x| x.finances.balance >= 50_000_000)
        .map(|x| x.finances.wage_budget_weekly.max(0) / 10)
        .unwrap_or(0);
    let avail_tb = available_transfer_budget(world, career, club);
    let fee = career
        .market
        .deals
        .iter()
        .find(|d| d.id == deal_id && d.to == club)
        .map(|d| committed_fee(d.kind, &d.offer) + deal_extra_fee(world, d.kind, d.player_id, d.from))
        .unwrap_or(0);
    ((room + stretch).max(0), (avail_tb - fee).max(0))
}

/// What staff who bid for the career's club know about a target.
pub(crate) struct Target {
    /// What his club will want: the asking price quoted to us, or his
    /// release clause when that is cheaper.
    pub price: i64,
    pub clause: Option<i64>,
    /// The most he is worth paying for ([`staff_ceiling`]).
    pub ceiling: i64,
}

/// Sizes a target up before staff bid for him. An error says why the move
/// cannot happen now, by the same checks the bid and the signing make.
pub(crate) fn size_up(world: &World, career: &Career, player: &Player) -> Result<Target, String> {
    let club = user_check(career)?;
    let name = player.person.full_name();
    if player.loan.is_some() {
        return Err(format!("{name} is out on loan and cannot move until the loan ends."));
    }
    if busy(career, player.id) {
        return Err(format!("{name} is already agreeing terms with another club."));
    }
    if career.market.bid_cooldown.get(&player.id).is_some_and(|d| *d > career.date) {
        return Err(format!("{} will not discuss {name} with us for now.", club_name(world, player.club_id)));
    }
    super::extra::registration::permit_check(world, career, club, player)?;
    player_interest(world, career, club, player)?;
    let kind = if player.club_id.is_none() {
        DealKind::Free
    } else if pre_contract_allowed_for(world, player, club, career.date) && window_closes_now(career).is_none() {
        DealKind::PreContract
    } else {
        DealKind::Permanent
    };
    let (price, clause, ceiling, offer) = match kind {
        DealKind::Free => (0, None, 0, Offer::fee(0)),
        DealKind::PreContract => {
            let comp = u24_training_compensation(world, player, player.club_id);
            super::extra::fairplay::signing_check(career, comp)?;
            super::extra::clubhouse::signing_check(career, comp)?;
            (0, None, staff_ceiling(world, career, player, None), Offer::fee(0))
        }
        _ => {
            let clause = binding_fee(world, career, player, club);
            let asking = asking_price_for(world, career, player, club);
            let price = clause.map_or(asking, |c| c.min(asking));
            super::extra::fairplay::signing_check(career, price)?;
            super::extra::clubhouse::signing_check(career, price)?;
            let ceiling = staff_ceiling(world, career, player, None);
            (price, clause, ceiling, Offer::fee(price.min(ceiling)))
        }
    };
    let terms = demand(world, career, club, player, kind);
    let agent = agent_fee(offer.fee, terms.wage_weekly, kind);
    let extra = deal_extra_fee(world, kind, player.id, player.club_id);
    can_afford(world, career, club, kind, &offer, Some(&terms), agent, extra)?;
    Ok(Target { price, clause, ceiling })
}

/// The most staff will pay for a player: what an AI club's director in the
/// same seat would, out of the money no other running talks may need.
/// `deal` is the player's own deal, left out of that sum.
pub(crate) fn staff_ceiling(world: &World, career: &Career, player: &Player, deal: Option<u32>) -> i64 {
    let club = career.club_id;
    let running: i64 = career
        .market
        .deals
        .iter()
        .filter(|d| d.to == club && Some(d.id) != deal && matches!(d.stage, Stage::ClubTalks | Stage::PersonalTerms))
        .map(|d| committed_fee(d.kind, &d.offer))
        .sum();
    let left = (available_transfer_budget(world, career, club) - running).max(0);
    // The same headroom for signing-on and agent fees as `buyer_limit_for`.
    buyer_limit(world, career, club, player).min(left * 88 / 100)
}

/// The least a new offer must add to count as a real step up.
pub(crate) fn raise_step(world: &World, career: &Career, player: &Player) -> i64 {
    (asking_price(world, career, player) / 50).max(1)
}

/// Opens a deal: a bid for a player at another club, a loan request, or
/// contract talks with a free agent.
pub fn make_offer(world: &mut World, career: &mut Career, player_id: Id, loan: bool, offer: Offer) -> Result<u32, String> {
    let club = user_check(career)?;
    let p = world.player(player_id).ok_or("unknown player")?.clone();
    if p.club_id == Some(club) {
        return Err("that player is already yours".into());
    }
    if career.market.deals.iter().any(|d| d.open() && d.player_id == player_id && d.to == club) {
        return Err("you already have talks running for this player".into());
    }
    if busy(career, player_id) {
        return Err(format!("{} is already agreeing terms with another club.", p.person.full_name()));
    }
    if let Some(until) = career.market.bid_cooldown.get(&player_id).filter(|d| **d > career.date) {
        return Err(format!("After your last bid, {} won't discuss {} with you until {until}.", club_name(world, p.club_id), p.person.full_name()));
    }
    if loan && p.club_id.is_none() {
        return Err("free agents cannot be loaned".into());
    }
    let kind = kind_for(world, &p, club, career.date, window_closes_now(career).is_some(), loan, offer.fee > 0);
    validate_offer(&offer, kind, career.date)?;
    if let (DealKind::Loan, Some(from)) = (kind, p.club_id) {
        super::extra::registration::loan_check(world, &p, from, club)?;
    }
    super::extra::registration::permit_check(world, career, club, &p)?;
    let offer = if matches!(kind, DealKind::Free | DealKind::PreContract) { Offer::fee(0) } else { offer };
    let comp = if kind == DealKind::PreContract { u24_training_compensation(world, &p, p.club_id) } else { 0 };
    let check_fee = committed_fee(kind, &offer) + comp;
    super::extra::fairplay::signing_check(career, check_fee)?;
    super::extra::clubhouse::signing_check(career, check_fee)?;
    if kind != DealKind::Loan {
        player_interest(world, career, club, &p)?;
    }
    can_afford(world, career, club, kind, &offer, None, 0, comp)?;
    let id = new_deal(world, career, &p, club, kind, offer);
    if matches!(kind, DealKind::Free | DealKind::PreContract) {
        open_terms(world, career, id)?;
        deal_mut(career, id)?.note = if comp > 0 {
            format!("Bosman pre-contract (under-24 training compensation: {}). Agree terms with the agent.", money(comp))
        } else {
            "No fee is due. Agree a contract with the player's agent.".into()
        };
        return Ok(id);
    }
    club_round(world, career, id)?;
    Ok(id)
}

fn validate_offer(offer: &Offer, kind: DealKind, today: Date) -> Result<(), String> {
    if offer.fee < 0 || offer.buy_back_fee.is_some_and(|f| f < 0) {
        return Err("fees cannot be negative".into());
    }
    if !(1..=3).contains(&offer.installments) {
        return Err("pay in one to three instalments".into());
    }
    if offer.sell_on_pct > 50 {
        return Err("a sell-on clause can be at most 50%".into());
    }
    if kind == DealKind::Loan {
        let until = offer.loan_until.ok_or("pick when the loan ends")?;
        if until <= today || today.days_until(until) > 400 {
            return Err("a loan runs for up to one season".into());
        }
        if offer.loan_wage_pct > 100 {
            return Err("wage share is 0 to 100%".into());
        }
        if offer.option_to_buy.is_some_and(|f| f < 0) || offer.mandatory_buy.is_some_and(|f| f < 0) || offer.vs_parent_fee.is_some_and(|f| f < 0) {
            return Err("fees cannot be negative".into());
        }
    }
    Ok(())
}

/// Puts the current offer to the selling club.
fn club_round(world: &mut World, career: &mut Career, deal_id: u32) -> Result<(), String> {
    let d = career.market.deals.iter().find(|d| d.id == deal_id).ok_or("unknown deal")?.clone();
    let p = world.player(d.player_id).ok_or("player gone")?.clone();
    let reply = seller_reply(world, career, &p, &d.offer, d.kind, d.rounds, d.rounds.saturating_sub(d.stalls), d.to);
    let seller = club_name(world, d.from);
    match reply {
        ClubReply::Accept => {
            open_terms(world, career, deal_id)?;
            let deal = deal_mut(career, deal_id)?;
            deal.counter = None;
            deal.note = format!("{seller} accepted. Now agree a contract with the player.");
            if d.to == career.club_id && d.kind == DealKind::Permanent {
                maybe_gazump(world, career, deal_id);
            }
        }
        ClubReply::Counter(c) => {
            let text = if d.kind == DealKind::Loan {
                format!(
                    "{seller} want you to pay {}% of the wage{}.",
                    c.loan_wage_pct,
                    c.option_to_buy.map(|o| format!(" and an option fee of at least {}", money(o))).unwrap_or_default()
                )
            } else {
                format!("{seller} want {}.", money(c.fee))
            };
            let deal = deal_mut(career, deal_id)?;
            deal.counter = Some(c);
            deal.rounds += 1;
            deal.note = text;
        }
        ClubReply::Reject(why) => {
            if why == INSULTED {
                let until = career.date.add_days(INSULT_COOLDOWN);
                career.market.bid_cooldown.insert(d.player_id, until);
                if let Some(from) = d.from {
                    if let Some(m) = world.club_staff(from).find(|s| s.role == crate::model::StaffRole::Manager).map(|s| s.id) {
                        crate::talk::relations::adjust(career, crate::talk::Who::Staff(m), crate::talk::Who::User, -4, -2, 0);
                    }
                }
            }
            collapse(career, deal_id, why)
        }
    }
    deal_mut(career, deal_id)?.updated = career.date;
    Ok(())
}

/// A new offer in running club talks.
pub fn revise_offer(world: &mut World, career: &mut Career, deal_id: u32, offer: Offer) -> Result<(), String> {
    let club = user_check(career)?;
    let d = career.market.deals.iter().find(|d| d.id == deal_id && d.to == club).ok_or("unknown deal")?.clone();
    if d.stage != Stage::ClubTalks {
        return Err("the clubs are not talking about a fee any more".into());
    }
    validate_offer(&offer, d.kind, career.date)?;
    let check_fee = committed_fee(d.kind, &offer);
    super::extra::fairplay::signing_check(career, check_fee)?;
    super::extra::clubhouse::signing_check(career, check_fee)?;
    can_afford(world, career, club, d.kind, &offer, None, 0, 0)?;
    // A new offer that is not a real step up wins no ground on the price.
    let step = world.player(d.player_id).map(|p| raise_step(world, career, p)).unwrap_or(1);
    let raised = d.kind == DealKind::Loan || offer.fee >= d.offer.fee + step;
    let deal = deal_mut(career, deal_id)?;
    if d.rounds > 0 && !raised {
        deal.stalls = deal.stalls.saturating_add(1);
    }
    deal.offer = offer;
    club_round(world, career, deal_id)
}

/// Accepts the selling club's counter-offer.
pub fn accept_counter(world: &mut World, career: &mut Career, deal_id: u32) -> Result<(), String> {
    let club = user_check(career)?;
    let d = career.market.deals.iter().find(|d| d.id == deal_id && d.to == club).ok_or("unknown deal")?.clone();
    if d.stage != Stage::ClubTalks {
        return Err("the clubs are not talking about a fee any more".into());
    }
    let counter = d.counter.clone().ok_or("there is no counter-offer")?;
    let check_fee = committed_fee(d.kind, &counter);
    super::extra::fairplay::signing_check(career, check_fee)?;
    super::extra::clubhouse::signing_check(career, check_fee)?;
    can_afford(world, career, club, d.kind, &counter, None, 0, 0)?;
    {
        let deal = deal_mut(career, deal_id)?;
        deal.offer = counter;
        deal.counter = None;
    }
    open_terms(world, career, deal_id)?;
    deal_mut(career, deal_id)?.note = format!("Fee agreed with {}. Now agree a contract with the player.", club_name(world, d.from));
    if d.kind == DealKind::Permanent {
        maybe_gazump(world, career, deal_id);
    }
    Ok(())
}

/// Confirms a loan at the contract stage: the borrower takes on the agreed
/// share of his existing wage, so there is nothing to negotiate with him.
pub fn confirm_loan(world: &mut World, career: &mut Career, deal_id: u32) -> Result<(), String> {
    let club = user_check(career)?;
    let d = career.market.deals.iter().find(|d| d.id == deal_id && d.to == club).ok_or("unknown deal")?.clone();
    if d.stage != Stage::PersonalTerms {
        return Err("this deal is not at the contract stage".into());
    }
    if d.kind != DealKind::Loan {
        return Err("a permanent move needs contract talks with the player".into());
    }
    can_afford(world, career, club, d.kind, &d.offer, d.terms.as_ref(), 0, 0)?;
    agree(world, career, deal_id)
}

pub fn withdraw(career: &mut Career, deal_id: u32) -> Result<(), String> {
    let club = user_check(career)?;
    let d = career.market.deals.iter().find(|d| d.id == deal_id && (d.to == club || d.from == Some(club))).ok_or("unknown deal")?;
    if d.to != club {
        return Err("only the buying club can withdraw an offer".into());
    }
    if !d.open() || d.stage == Stage::Agreed {
        return Err("this deal can no longer be withdrawn".into());
    }
    collapse(career, deal_id, "Withdrawn.".into());
    Ok(())
}

/// The player's answer to an AI club's bid for one of his players.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Accept,
    Reject,
    Counter,
}

pub fn answer_bid(world: &mut World, career: &mut Career, deal_id: u32, answer: Answer, fee: Option<i64>) -> Result<(), String> {
    let club = user_check(career)?;
    let d = career.market.deals.iter().find(|d| d.id == deal_id && d.from == Some(club)).ok_or("unknown deal")?.clone();
    if d.stage != Stage::AwaitingUser {
        return Err("that bid is no longer waiting for you".into());
    }
    let buyer = club_name(world, Some(d.to));
    let binding = d.kind == DealKind::Permanent
        && d.offer.installments <= 1
        && world.player(d.player_id).and_then(|p| binding_fee(world, career, p, d.to)).is_some_and(|b| d.offer.fee >= b);
    match answer {
        Answer::Reject if binding => Err(format!("{buyer} have met his release clause. The club cannot turn the bid down.")),
        Answer::Counter if binding => Err(format!("{buyer} have met his release clause. The club cannot counter-offer.")),
        Answer::Reject => {
            collapse(career, deal_id, format!("You turned down {buyer}."));
            on_bid_rejected(world, career, &d, &buyer);
            queue_follow_up(world, career, &d);
            Ok(())
        }
        Answer::Accept => {
            if !binding && on_bid_accepted_pushback(world, career, &d, &buyer) {
                collapse(career, deal_id, format!("{} refused to leave for {buyer}.", d.player_name));
                return Ok(());
            }
            ai_finish(world, career, deal_id)
        }
        Answer::Counter => {
            if d.kind != DealKind::Permanent {
                return Err("you can only counter-offer with a fee on a permanent bid".into());
            }
            let want = fee.ok_or("name a fee")?;
            if want <= 0 {
                return Err("name a positive fee".into());
            }
            let p = world.player(d.player_id).ok_or("player gone")?.clone();
            let limit = buyer_limit(world, career, d.to, &p);
            if want <= limit {
                deal_mut(career, deal_id)?.offer.fee = want;
                ai_finish(world, career, deal_id)
            } else if limit > d.offer.fee && limit as f64 >= want as f64 * 0.80 && d.rounds < 2 {
                let today = career.date;
                let age = world.age(&p.person);
                let is_listed = career.market.listed.contains(&p.id);
                let deal = deal_mut(career, deal_id)?;
                deal.offer.fee = limit;
                if age <= 24 && deal.offer.sell_on_pct < 15 {
                    deal.offer.sell_on_pct = 15;
                }
                if !is_listed && limit as f64 >= want as f64 * 0.80 && deal.offer.installments < 2 {
                    deal.offer.installments = 2;
                }
                deal.rounds += 1;
                deal.updated = today;
                let desc = describe_offer(&deal.offer, deal.kind);
                deal.note = format!("{buyer} revised their bid to {desc}. That is their final offer.");
                Ok(())
            } else {
                collapse(career, deal_id, format!("{buyer} would not go that high and have walked away."));
                Ok(())
            }
        }
    }
}

/// Emotional, social and agent fallout when the manager rejects an incoming
/// bid for one of his own players.
fn on_bid_rejected(world: &World, career: &mut Career, d: &Deal, buyer: &str) {
    if d.kind != DealKind::Permanent || !career.seat.at_club() {
        return;
    }
    let Some(p) = world.player(d.player_id) else { return };
    let our_rep = world.club(career.club_id).map(|c| i32::from(c.reputation)).unwrap_or(50);
    let buyer_rep = world.club(d.to).map(|c| i32::from(c.reputation)).unwrap_or(50);
    let step_up = buyer_rep - our_rep;
    let asking = asking_price(world, career, p).max(1);
    let serious_bid = d.offer.fee * 10 >= asking * 6;
    let mood = career.talk.mood(p.id);
    let amb = p.hidden.personality.ambition;
    let wants_move = step_up >= 4 || (amb >= 68 && step_up >= 0) || mood <= -15;
    if !serious_bid || !wants_move {
        return;
    }
    let today = career.date;
    let pid = p.id;
    let name = p.person.full_name();
    let mood_hit = -((6 + (step_up.max(0) / 4) + i32::from(amb >= 70) * 3).min(14));
    let trust_hit = -((4 + i32::from(step_up >= 10) * 3).min(8));
    career.talk.shift_mood(pid, mood_hit);
    crate::talk::relations::adjust(career, crate::talk::Who::Player(pid), crate::talk::Who::User, trust_hit, -2, 0);
    career.market.head_turned.insert(pid, (buyer.to_string(), d.offer.fee, today.add_days(28)));
    crate::talk::memory::remember(
        career,
        crate::talk::Who::Player(pid),
        crate::talk::memory::Kind::Row,
        &[crate::talk::Who::User],
        &format!("turned down a {} bid from {buyer}", money(d.offer.fee)),
        -4,
        7,
    );
    super::dynamics::note_event(
        career,
        format!("{name} is frustrated that the club rejected {buyer}'s {} bid.", money(d.offer.fee)),
        -1,
        Some(pid),
    );
    let reason = if step_up >= 6 {
        format!("Why did you turn down {buyer}? A club of their stature doesn't come knocking every day — I want to know where I stand.")
    } else {
        format!("I heard you turned down {buyer}'s {} bid for me. We need to talk about my future here.", money(d.offer.fee))
    };
    crate::talk::initiative::ask(
        world,
        career,
        crate::talk::initiative::Ask::new(
            crate::talk::Who::Player(pid),
            crate::talk::comms::Subject::Transfer,
            &reason,
            format!("bid-rejected-{pid}-{}", d.id),
        )
        .urgent()
        .walk_in()
        .days(4),
    );
    // Greedy or leaky agent leverages the rejected valuation for a pay rise or press leak.
    if let Some(ag) = p.agent_id.and_then(|aid| world.agents.iter().find(|a| a.id == aid)) {
        if ag.greed >= 55 {
            let ask_reason = format!(
                "If you're turning down {} from {buyer} for {name}, his wages should reflect that valuation. Let's talk about a new contract.",
                money(d.offer.fee)
            );
            crate::talk::initiative::ask(
                world,
                career,
                crate::talk::initiative::Ask::new(
                    crate::talk::Who::Agent(ag.id),
                    crate::talk::comms::Subject::Contract,
                    &ask_reason,
                    format!("agent-val-{pid}-{}", d.id),
                )
                .method(crate::talk::comms::Method::Phone)
                .days(6),
            );
        }
        if ag.personality.honesty < 55 {
            let text = format!("{name} is understood to be furious after {} rejected a {} bid from {buyer}.", club_name(world, Some(career.club_id)), money(d.offer.fee));
            crate::career::news::press(world, career, "Transfer Desk", &text, vec![career.club_id, d.to], vec![pid]);
        }
    }
    if p.hidden.personality.controversy >= 55 || career.talk.mood(pid) <= -25 {
        super::kickfeed::publish(
            world,
            career,
            super::kickfeed::Draft::new(
                super::kickfeed::Author::Player(pid),
                super::kickfeed::PostKind::Cryptic,
                super::kickfeed::Tone::Cryptic,
                "Funny how ambition only seems to go one way sometimes... 🤐",
                4,
            )
            .topic("frustrated after bid rejected"),
        );
    }
}

/// Queues a buying AI club to return in 3-5 days with an improved bid when
/// it still has budget headroom and hasn't exhausted its attempts.
fn queue_follow_up(world: &World, career: &mut Career, d: &Deal) {
    let Some(close) = window_closes_now(career) else { return };
    if d.kind != DealKind::Permanent {
        return;
    }
    let Some(p) = world.player(d.player_id) else { return };
    let limit = buyer_limit(world, career, d.to, p);
    if limit <= d.offer.fee * 105 / 100 {
        return;
    }
    let prev_attempt = career
        .market
        .follow_ups
        .iter()
        .filter(|f| f.buyer == d.to && f.player_id == d.player_id)
        .map(|f| f.attempt)
        .max()
        .unwrap_or(0);
    if prev_attempt >= 2 {
        return;
    }
    let mut rng = career.rng(&format!("followup-{}-{}", d.id, prev_attempt));
    let wait = if is_deadline_day(career.date) { 0 } else { i64::from(rng.range_u32(3, 5)) };
    let due = career.date.add_days(wait);
    if due > close {
        return;
    }
    career.market.follow_ups.retain(|f| !(f.buyer == d.to && f.player_id == d.player_id));
    career.market.follow_ups.push(FollowUpBid {
        buyer: d.to,
        player_id: d.player_id,
        last_fee: d.offer.fee,
        attempt: prev_attempt + 1,
        due,
    });
}

/// Returns true if a happy, loyal, unlisted player refuses to be pushed out
/// to a club that is not a clear step up.
fn on_bid_accepted_pushback(world: &World, career: &mut Career, d: &Deal, buyer: &str) -> bool {
    if d.kind != DealKind::Permanent || !career.seat.at_club() {
        return false;
    }
    if career.market.listed.contains(&d.player_id) {
        return false;
    }
    let Some(p) = world.player(d.player_id) else { return false };
    let mood = career.talk.mood(p.id);
    let loyal = p.hidden.personality.loyalty;
    if mood < 15 || loyal < 60 {
        return false;
    }
    let our_rep = world.club(career.club_id).map(|c| i32::from(c.reputation)).unwrap_or(50);
    let buyer_rep = world.club(d.to).map(|c| i32::from(c.reputation)).unwrap_or(50);
    if buyer_rep > our_rep + 3 {
        return false;
    }
    let name = p.person.full_name();
    career.talk.shift_mood(p.id, -8);
    crate::talk::relations::adjust(career, crate::talk::Who::Player(p.id), crate::talk::Who::User, -6, -2, 0);
    crate::talk::memory::remember(
        career,
        crate::talk::Who::Player(p.id),
        crate::talk::memory::Kind::Listed,
        &[crate::talk::Who::User],
        &format!("accepted a bid from {buyer} while he wanted to stay"),
        -4,
        7,
    );
    super::dynamics::note_event(
        career,
        format!("{name} refused a move to {buyer} after the club accepted their bid."),
        -1,
        Some(p.id),
    );
    crate::talk::initiative::ask(
        world,
        career,
        crate::talk::initiative::Ask::new(
            crate::talk::Who::Player(p.id),
            crate::talk::comms::Subject::Transfer,
            &format!("I love this club and never asked to leave — why did you accept {buyer}'s bid behind my back?"),
            format!("pushed-out-{}-{}", p.id, d.id),
        )
        .urgent()
        .walk_in()
        .days(4),
    );
    career.message("Director of football", &format!("{name} turned down {buyer}"), format!("You accepted {buyer}'s bid, but {name} wants to stay at the club and rejected the move."));
    true
}

/// Transfer or loan listing.
pub fn set_listing(world: &World, career: &mut Career, player_id: Id, transfer: bool, loan: bool) -> Result<(), String> {
    let club = user_check(career)?;
    let p = world.player(player_id).ok_or("unknown player")?;
    if p.club_id != Some(club) || p.loan.is_some() {
        return Err("you can only list your own players".into());
    }
    for (set, on) in [(&mut career.market.listed, transfer), (&mut career.market.loan_listed, loan)] {
        if on {
            set.insert(player_id);
        } else {
            set.remove(&player_id);
        }
    }
    Ok(())
}

/// Ends a contract early, paying half of what is left on it.
pub fn release(world: &mut World, career: &mut Career, player_id: Id) -> Result<i64, String> {
    let club = user_check(career)?;
    let p = world.player(player_id).ok_or("unknown player")?.clone();
    if p.club_id != Some(club) || p.loan.is_some() {
        return Err("you can only release your own players".into());
    }
    if busy(career, player_id) {
        return Err(format!("{} already has an agreed move in place and cannot be released.", p.person.full_name()));
    }
    let weeks = (career.date.days_until(p.contract.as_ref().map(|c| c.expires).unwrap_or(career.date)) / 7).max(0);
    let payoff = round_fee(p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0) as f64 * weeks as f64 / 2.0);
    release_check(world, career, club, &p, payoff)?;
    pay(world, career, club, payoff, |l, v| l.fees_and_bonuses += v);
    let today = career.date;
    career.market.releases.retain(|d| d.days_until(today) <= 30);
    career.market.releases.push(today);
    // The dressing room notices a senior player shown the door.
    if p.squad == SquadRole::Senior {
        let leader = super::teamtalk::dynamics_captain(world, career) == Some(player_id) || p.ability >= 70;
        if leader {
            let mates: Vec<Id> = world.squad(club).filter(|q| q.squad == SquadRole::Senior && q.id != player_id).map(|q| q.id).collect();
            for m in mates {
                career.talk.shift_mood(m, -2);
            }
        }
    }
    super::extra::contracts::settle_loyalty(world, career, player_id, super::extra::contracts::Ending::ByClub);
    let pl = world.players.iter_mut().find(|q| q.id == player_id).unwrap();
    pl.club_id = None;
    pl.contract = None;
    clear_resale_clauses(career, player_id);
    career.market.listed.remove(&player_id);
    career.market.loan_listed.remove(&player_id);
    career.message("Club secretary", "Contract terminated", format!("{} has left the club. The settlement cost {}.", p.person.full_name(), money(payoff)));
    Ok(payoff)
}

/// Senior squad size a club may not release below, and senior keepers.
const RELEASE_FLOOR: usize = 18;
const RELEASE_KEEPERS: usize = 2;
/// Releases in 30 days before the board steps in.
const RELEASE_SPREE: usize = 3;

/// Whether the club may release this player now: a squad floor, two senior
/// keepers, a settlement the club can pay, and the board's patience with a
/// clear-out.
fn release_check(world: &World, career: &Career, club: Id, p: &Player, payoff: i64) -> Result<(), String> {
    let name = p.person.full_name();
    if p.squad == SquadRole::Senior {
        let seniors: Vec<&Player> = world.squad(club).filter(|q| q.squad == SquadRole::Senior && q.loan.is_none()).collect();
        if seniors.len() <= RELEASE_FLOOR {
            return Err(format!("Releasing {name} would leave fewer than {RELEASE_FLOOR} senior players. Sign someone first."));
        }
        if p.position == Position::GK && seniors.iter().filter(|q| q.position == Position::GK).count() <= RELEASE_KEEPERS {
            return Err(format!("{name} is one of your last {RELEASE_KEEPERS} senior goalkeepers."));
        }
    }
    let today = career.date;
    let recent = career.market.releases.iter().filter(|d| d.days_until(today) <= 30).count();
    if recent >= RELEASE_SPREE && !career.seat.owner {
        return Err(format!("The board has stepped in: {recent} players released in a month is enough. Talk to them before letting anyone else go."));
    }
    if payoff > 0 {
        let c = world.club(club).ok_or("no club")?;
        let can = c.finances.balance.max(0) + c.finances.transfer_budget.max(0);
        if payoff > can {
            return Err(format!("Paying up {name}'s contract costs {}, more than the club can find ({}). The board won't sign that off.", money(payoff), money(can)));
        }
    }
    Ok(())
}

pub fn renewal_demand(world: &World, career: &Career, player_id: Id) -> Result<Terms, String> {
    let club = user_check(career)?;
    let p = world.player(player_id).ok_or("unknown player")?;
    if p.club_id != Some(club) || p.loan.is_some() {
        return Err("only your own players".into());
    }
    let mut d = demand(world, career, club, p, DealKind::Permanent);
    let rounds = career.market.renewal_rounds.get(&player_id).copied().unwrap_or(0);
    // Each failed round hardens the stance a little; talks with the agent soften it.
    let soft = i64::from(career.talk.softening.get(&player_id).copied().unwrap_or(0));
    d.wage_weekly = d.wage_weekly * (100 + 3 * i64::from(rounds) - soft) / 100;
    Ok(d)
}

/// Why a player will not discuss a new contract now, if he will not. Used by
/// the contract negotiation screen ([`crate::talk::negotiate`]).
pub fn renewal_blocker(world: &World, career: &Career, player_id: Id) -> Option<String> {
    let p = world.player(player_id)?;
    let name = p.person.full_name();
    if has_pre_contract(career, player_id) {
        return Some(format!("{name} has already agreed a pre-contract with another club."));
    }
    if career.market.renewal_rounds.get(&player_id).copied().unwrap_or(0) >= 3 {
        return Some(format!("{name} will not discuss a new contract again this season."));
    }
    refuses_renewal(world, career, career.club_id, p)
}

/// What an agent asks for himself on a new contract with the player's own
/// club: four to eight weeks' wages, by how greedy he is. Nothing for a
/// player without an agent.
pub fn renewal_agent_fee(world: &World, p: &Player, wage: i64) -> i64 {
    let Some(a) = p.agent_id else { return 0 };
    let greed = world.agents.iter().find(|x| x.id == a).map(|a| a.greed).unwrap_or(0);
    ((wage as f64 * (4.0 + 4.0 * f64::from(greed) / 100.0)) / 1000.0).round() as i64 * 1000
}

/// Writes a new contract for a player his club already holds, for any club:
/// pays the signing-on and the agent's fee, settles the loyalty bonus the
/// old deal has earned so far, and keeps the un-editable conditional release
/// fees that nothing in the new terms replaces. `extras` carries the bonuses
/// and clauses agreed beyond `terms`.
pub(crate) fn write_renewal(world: &mut World, career: &mut Career, club: Id, player_id: Id, terms: &Terms, extras: ContractTerms, agent_fee: i64) {
    let upfront = terms.signing_bonus.max(0).saturating_add(agent_fee.max(0));
    pay(world, career, club, terms.signing_bonus, |l, v| l.fees_and_bonuses += v);
    if agent_fee > 0 {
        pay(world, career, club, agent_fee, |l, v| l.fees_and_bonuses += v);
        if club == career.club_id {
            super::extra::contracts::note_agent_fee(career, player_id, agent_fee);
        }
    }
    if upfront > 0 {
        let reserved = reserved_budget(world, career, club);
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
            let unreserved = (c.finances.transfer_budget - reserved).max(0);
            c.finances.transfer_budget -= upfront.min(unreserved);
        }
    }
    // A new deal ends the old one early: the loyalty he has earned so far.
    super::extra::contracts::settle_loyalty(world, career, player_id, super::extra::contracts::Ending::ByClub);
    let today = career.date;
    let Some(pl) = world.players.iter_mut().find(|q| q.id == player_id) else { return };
    let number = pl.contract.as_ref().and_then(|c| c.squad_number);
    let old_expires = pl.contract.as_ref().map(|c| c.expires);
    let old = pl.contract.as_ref().map(|c| c.terms.clauses.clone()).unwrap_or_default();
    let mut clauses = extras.clauses.clone();
    clauses.release_on_relegation = terms.relegation_release.or(clauses.release_on_relegation);
    clauses.release_non_promotion = clauses.release_non_promotion.or(old.release_non_promotion);
    clauses.release_international = clauses.release_international.or(old.release_international);
    clauses.live_release = None;
    clauses.live_release_until = None;
    let new_expires = renewal_end(today, terms.years);
    pl.contract = Some(Contract {
        wage_weekly: terms.wage_weekly,
        expires: old_expires.map_or(new_expires, |e| new_expires.max(e)),
        squad_number: number,
        release_clause: terms.release_clause,
        terms: ContractTerms {
            started: Some(today),
            agreed: Some(today),
            status: Some(terms.role),
            signing_bonus: terms.signing_bonus,
            appearance_bonus: if extras.appearance_bonus > 0 { extras.appearance_bonus } else { terms.appearance_bonus.max(0) },
            goal_bonus: if extras.goal_bonus > 0 { extras.goal_bonus } else { terms.goal_bonus.max(0) },
            clauses,
            ..extras
        },
    });
    career.market.renewal_rounds.remove(&player_id);
}

/// Checks the club can pay the upfront signing-on and agent's fees of a renewal
/// from its cash balance or unreserved transfer budget.
pub(crate) fn renewal_upfront_check(world: &World, career: &Career, club: Id, signing_bonus: i64, agent_fee: i64) -> Result<(), String> {
    if signing_bonus < 0 || agent_fee < 0 {
        return Err("fees cannot be negative".into());
    }
    let upfront = signing_bonus.saturating_add(agent_fee);
    if upfront > 0 {
        let c = world.club(club).ok_or("no club")?;
        let avail_tb = available_transfer_budget(world, career, club);
        let can = c.finances.balance.max(avail_tb).max(0);
        if upfront > can {
            return Err(format!(
                "Signing-on and agent fees ({}) are more than the club can afford ({}).",
                money(upfront),
                money(can)
            ));
        }
    }
    Ok(())
}

/// Signs a renewal the player has agreed in talks with the career club.
pub fn sign_renewal(world: &mut World, career: &mut Career, player_id: Id, terms: &Terms, extras: ContractTerms, agent_fee: i64) -> Result<String, String> {
    let club = user_check(career)?;
    renewal_check(world, career, club, player_id, terms, agent_fee)?;
    // Only terms his side could have agreed: never far below what he asks.
    let ask = renewal_demand(world, career, player_id)?;
    if terms.wage_weekly < ask.wage_weekly * SIGN_FLOOR_PCT / 100 || terms.signing_bonus < 0 || agent_fee < 0 {
        let name = world.player(player_id).map(|p| p.person.full_name()).unwrap_or_default();
        return Err(format!("{name} will not sign for {} a week: his side asked for {}.", money(terms.wage_weekly.max(0)), money(ask.wage_weekly)));
    }
    write_renewal(world, career, club, player_id, terms, extras, agent_fee);
    let name = world.player(player_id).map(|p| p.person.full_name()).unwrap_or_default();
    Ok(format!("{name} signed a new {}-year contract.", terms.years))
}

/// The lowest wage, as a share of the player's ask, that any agreement in
/// talks can reach; anything below never came from his side.
const SIGN_FLOOR_PCT: i64 = 50;

/// Whether the club may write these terms for one of its own players now.
pub(crate) fn renewal_check(world: &World, career: &Career, club: Id, player_id: Id, terms: &Terms, agent_fee: i64) -> Result<(), String> {
    let p = world.player(player_id).ok_or("unknown player")?;
    if p.club_id != Some(club) || p.loan.is_some() {
        return Err("only your own players".into());
    }
    if has_pre_contract(career, player_id) {
        return Err(format!("{} has already agreed a pre-contract with another club.", p.person.full_name()));
    }
    if !(1..=5).contains(&terms.years) {
        return Err("a contract runs 1 to 5 years".into());
    }
    let current = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
    let extra = (terms.wage_weekly - current).max(0);
    let room = available_wage_room(world, career, club);
    if extra > 0 && extra > room {
        return Err(format!("That rise would break the wage budget ({} left).", money(room.max(0))));
    }
    renewal_upfront_check(world, career, club, terms.signing_bonus, agent_fee)?;
    Ok(())
}

/// Signs personal terms in a deal at the contract stage with terms the
/// player's side has agreed.
pub fn sign_personal_terms(world: &mut World, career: &mut Career, deal_id: u32, terms: Terms) -> Result<(), String> {
    let club = user_check(career)?;
    let d = career.market.deals.iter().find(|d| d.id == deal_id && d.to == club).ok_or("unknown deal")?.clone();
    if d.stage != Stage::PersonalTerms {
        return Err("this deal is not at the contract stage".into());
    }
    if !(1..=5).contains(&terms.years) || terms.wage_weekly < 0 || terms.signing_bonus < 0 {
        return Err("wage and bonus must be positive and the contract 1 to 5 years".into());
    }
    if let Some(dem) = &d.demand {
        if terms.wage_weekly < dem.wage_weekly * SIGN_FLOOR_PCT / 100 {
            return Err(format!("{} will not sign for {} a week: his side asked for {}.", d.player_name, money(terms.wage_weekly), money(dem.wage_weekly)));
        }
    }
    let extra_fee = deal_extra_fee(world, d.kind, d.player_id, d.from);
    can_afford(world, career, club, d.kind, &d.offer, Some(&terms), d.agent_fee, extra_fee)?;
    deal_mut(career, deal_id)?.terms = Some(terms);
    agree(world, career, deal_id)
}

/// Makes a loan permanent for the agreed option fee.
pub fn exercise_option(world: &mut World, career: &mut Career, player_id: Id) -> Result<(), String> {
    let club = user_check(career)?;
    let p = world.player(player_id).ok_or("unknown player")?.clone();
    let loan = p.loan.clone().filter(|_| p.club_id == Some(club)).ok_or("that player is not on loan with you")?;
    let fee = loan.option_to_buy.ok_or("the loan has no option to buy")?;
    if busy(career, player_id) || has_pre_contract(career, player_id) {
        return Err(format!("{} has already agreed terms with another club.", p.person.full_name()));
    }
    if window_closes_now(career).is_none() {
        return Err("The transfer window is shut. You can only take up the option while a window is open.".into());
    }
    super::extra::fairplay::signing_check(career, fee)?;
    super::extra::clubhouse::signing_check(career, fee)?;
    let terms = demand(world, career, club, &p, DealKind::Permanent);
    let ag_fee = agent_fee(fee, terms.wage_weekly, DealKind::Permanent);
    let extra_costs = terms.signing_bonus + ag_fee;
    let total_budget_cost = fee + extra_costs;
    let c = world.club(club).ok_or("no club")?;
    let own_obligation = loan.clauses.mandatory_buy.unwrap_or(0).max(0);
    let avail_tb = (c.finances.transfer_budget - (reserved_budget(world, career, club) - own_obligation).max(0)).max(0);
    if total_budget_cost > avail_tb {
        return Err(format!(
            "Taking up the option needs {} ({} fee plus fees/bonuses) from the transfer budget, which is {}.",
            money(total_budget_cost),
            money(fee),
            money(avail_tb)
        ));
    }
    let current_loan_wage = p.contract.as_ref().map(|k| k.wage_weekly * i64::from(loan.wage_pct.min(100)) / 100).unwrap_or(0);
    let extra_wage = (terms.wage_weekly - current_loan_wage).max(0);
    let room = available_wage_room(world, career, club);
    if extra_wage > room {
        return Err(format!("A wage of {}/wk would break the wage budget ({} left).", money(terms.wage_weekly), money(room.max(0))));
    }
    let today = career.date;
    let seller = loan.parent_id;
    pay(world, career, club, fee, |l, v| l.transfers_out += v);
    receive(world, career, seller, fee);
    let mut sell_on_paid = 0i64;
    if let Some((owed, pct)) = career.market.sell_on.get(&player_id).copied() {
        if owed != seller {
            let share = fee * i64::from(pct) / 100;
            pay(world, career, seller, share, |l, v| l.transfers_in -= v);
            receive(world, career, owed, share);
            sell_on_paid = share;
        }
    }
    clear_resale_clauses(career, player_id);
    if extra_costs > 0 {
        pay(world, career, club, extra_costs, |l, v| l.fees_and_bonuses += v);
    }
    if ag_fee > 0 {
        super::extra::contracts::note_agent_fee(career, player_id, ag_fee);
    }
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.transfer_budget -= total_budget_cost;
    }
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == seller) {
        c.finances.transfer_budget += (fee - sell_on_paid).max(0) / 2;
    }
    career.market.season_fees += fee;
    career.market.season_values += p.value;
    if let Some(rep) = world.club(seller).map(|c| c.reputation) {
        career.market.value_rep.entry(player_id).or_insert(rep);
    }
    super::scouting::note_signing(world, career, player_id, fee);
    let number = p.contract.as_ref().and_then(|k| k.squad_number);
    let mut ct = ContractTerms {
        started: Some(today),
        agreed: Some(today),
        status: Some(terms.role),
        signing_bonus: terms.signing_bonus,
        appearance_bonus: terms.appearance_bonus.max(0),
        goal_bonus: terms.goal_bonus.max(0),
        ..Default::default()
    };
    if terms.relegation_release.is_some() {
        ct.clauses.release_on_relegation = terms.relegation_release;
    }
    // His contract with the parent club ends early: the loyalty he earned
    // there, paid by the parent while the loan still says who that is.
    super::extra::contracts::settle_loyalty(world, career, player_id, super::extra::contracts::Ending::ByClub);
    let pl = world.players.iter_mut().find(|q| q.id == player_id).unwrap();
    pl.loan = None;
    pl.contract = Some(Contract {
        wage_weekly: terms.wage_weekly,
        expires: contract_end(today, terms.years),
        squad_number: number,
        release_clause: terms.release_clause,
        terms: ct,
    });
    career.market.listed.remove(&player_id);
    career.market.loan_listed.remove(&player_id);
    career.market.shortlist.retain(|&id| id != player_id);
    let buyer_name = club_name(world, Some(club));
    for other in career.market.deals.iter_mut().filter(|o| o.player_id == player_id && o.open()) {
        other.stage = Stage::Collapsed;
        other.counter = None;
        other.ai_next = None;
        other.note = format!("{} joined {buyer_name} permanently instead.", p.person.full_name());
    }
    let text = format!(
        "{} joins {} permanently from {} ({}).",
        p.person.full_name(),
        buyer_name,
        club_name(world, Some(seller)),
        money(fee)
    );
    career.market.news.push(News {
        date: today,
        player_id,
        player_name: p.person.full_name(),
        from: Some(seller),
        to: Some(club),
        kind: DealKind::Permanent,
        fee,
        text: text.clone(),
    });
    career.market.history.push(career.market.news.last().cloned().unwrap());
    trim_news(career);
    career.message("Director of football", "Option taken up", text);
    Ok(())
}

/// Starts a scout's targeted check on a player.
pub fn scout(world: &World, career: &mut Career, player_id: Id) -> Result<Date, String> {
    if let Some(r) = career.market.scouting.iter().find(|r| r.player_id == player_id && r.ready > career.date) {
        return Err(format!("Scouts are already watching him — report due {}.", r.ready));
    }
    let (ready, _, _) = super::scouting::work::dispatch_targeted(world, career, player_id, false)?;
    Ok(ready)
}

pub fn toggle_shortlist(world: &World, career: &mut Career, player_id: Id) -> Result<bool, String> {
    if career.sacked {
        return Err("the career is over".into());
    }
    if !career.seat.trades() {
        return Err("only the manager or director of football can edit the shortlist".into());
    }
    if let Some(i) = career.market.shortlist.iter().position(|&p| p == player_id) {
        career.market.shortlist.remove(i);
        return Ok(false);
    }
    let p = world.player(player_id).ok_or("unknown player")?;
    let own = p.club_id == Some(career.club_id) || p.loan.as_ref().is_some_and(|l| l.parent_id == career.club_id);
    if own {
        return Err("You cannot shortlist a player at your own club.".into());
    }
    career.market.shortlist.push(player_id);
    Ok(true)
}

/// Owner action: the season's transfer budget.
pub fn set_transfer_budget(world: &mut World, career: &Career, amount: i64) -> Result<(), String> {
    if !career.seat.owner || career.sacked {
        return Err("only the owner sets budgets".into());
    }
    if amount < 0 {
        return Err("budget cannot be negative".into());
    }
    let reserved = reserved_budget(world, career, career.club_id);
    if amount < reserved {
        return Err(format!("{} is already committed to agreed signings.", money(reserved)));
    }
    let (current, balance) = world
        .club(career.club_id)
        .map(|c| (c.finances.transfer_budget, c.finances.balance))
        .ok_or("no club")?;
    if amount > reserved {
        if let Some(until) = super::extra::fairplay::embargo(career) {
            return Err(format!("The club is under a transfer embargo until {until}."));
        }
        if amount > current {
            if let Some(b) = career.extra.clubhouse.takeover.as_ref() {
                return Err(format!(
                    "Transfer budget is frozen while takeover talks with {} continue (expected by {}).",
                    b.name, b.completes
                ));
            }
        }
        if balance <= 0 {
            return Err("The club is overdrawn. Clear the overdraft or invest personal wealth before setting a transfer budget.".into());
        }
        if amount > balance {
            return Err(format!(
                "Transfer budget cannot exceed the club's cash balance ({}). Invest from personal wealth first.",
                money(balance)
            ));
        }
    }
    let c = world.clubs.iter_mut().find(|c| c.id == career.club_id).ok_or("no club")?;
    c.finances.transfer_budget = amount;
    Ok(())
}

/// What the player's scouts know of a player's ability: exact for his own
/// players and well-scouted ones, otherwise a range that narrows as the
/// club learns more (see [`super::recruit`]).
pub fn known_ability(world: &World, career: &Career, p: &Player) -> (u8, u8, Option<(u8, u8)>) {
    super::recruit::estimate(world, career, p)
}

// ------------------------------------------------------------- the tick

/// Daily market upkeep: loans ending, deals completing, instalments, and
/// AI directors at work.
pub fn daily(world: &mut World, career: &mut Career) {
    let today = career.date;
    // Loans that ran out.
    end_loans(world, career);
    // Agreed deals due today.
    let due: Vec<u32> = career
        .market
        .deals
        .iter()
        .filter(|d| d.stage == Stage::Agreed && d.completes.map(|c| c <= today).unwrap_or(false) && d.kind != DealKind::PreContract)
        .map(|d| d.id)
        .collect();
    for id in due {
        crate::par::profile::span("market complete", || complete(world, career, id));
    }
    pay_installments(world, career);
    if today.day == 1 {
        drift_value_reps(world, career);
    }
    if window_closes_now(career).is_some() {
        ai_buy_backs(world, career);
    }
    // Stale bids for the player's own players.
    let stale: Vec<u32> =
        career.market.deals.iter().filter(|d| d.stage == Stage::AwaitingUser && d.updated.days_until(today) >= BID_PATIENCE()).map(|d| d.id).collect();
    for id in stale {
        collapse(career, id, "They moved on to other targets.".into());
    }
    // Talks left hanging go cold after three weeks.
    let cold: Vec<u32> = career
        .market
        .deals
        .iter()
        .filter(|d| matches!(d.stage, Stage::ClubTalks | Stage::PersonalTerms) && d.updated.days_until(today) >= 21)
        .map(|d| d.id)
        .collect();
    for id in cold {
        collapse(career, id, "Talks went cold.".into());
    }
    // Finished scout reports.
    let ready: Vec<Id> = career.market.scouting.iter().filter(|r| r.ready == today).map(|r| r.player_id).collect();
    for id in ready {
        if let Some(p) = world.player(id) {
            let name = p.person.full_name();
            let club = p.club_id.and_then(|cid| world.club(cid)).map(|c| c.name.as_str()).unwrap_or("Free agent");
            let verdict = career
                .scouting
                .opinions
                .iter()
                .rev()
                .find(|o| o.player == id)
                .map(|o| format!(" — Verdict: {}.", o.rec.label()))
                .unwrap_or_else(|| ".".into());
            career.message(
                "Chief scout",
                &format!("Report: {name}"),
                format!("The scouting report on {name} ({club}) is ready{verdict} Use View Scout Report below to inspect it right away."),
            );
        }
    }
    // Expiring contracts warning for the player's own squad.
    if career.seat.trades() && ((today.month == 1 && today.day == 2) || (today.month == 4 && today.day == 1)) {
        let end = Date::new(today.year, 6, 30);
        let names: Vec<String> = world
            .squad(career.club_id)
            .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.contract.as_ref().map(|c| c.expires == end).unwrap_or(false))
            .map(|p| p.person.full_name())
            .collect();
        if !names.is_empty() {
            career.message(
                "Club secretary",
                "Contracts ending",
                format!("These contracts end on 30 June and the players will leave unless you offer new deals from the Squad screen: {}.", names.join(", ")),
            );
        }
    }
    // Bosman pre-contract window opens on 1 January for players entering their final 6 months.
    if career.seat.trades() && today.month == 1 && today.day == 1 {
        let mut targets: Vec<&Player> = world
            .players
            .iter()
            .filter(|p| p.club_id.is_some() && p.club_id != Some(career.club_id) && pre_contract_allowed_for(world, p, career.club_id, today))
            .collect();
        targets.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
        let list: Vec<String> = targets
            .into_iter()
            .take(6)
            .map(|p| format!("{} ({})", p.person.full_name(), club_name(world, p.club_id)))
            .collect();
        if !list.is_empty() {
            career.message(
                "Chief scout",
                "Bosman pre-contract window open",
                format!(
                    "Players with contracts ending 30 June can now be approached on Bosman pre-contracts (foreign clubs from 1 January; domestic English clubs from 1 June). Notable targets available now: {}. Use the Bosman filter on Recruitment to browse all eligible players.",
                    list.join(", ")
                ),
            );
        }
    }
    // Expire temporary transfer reactions and domino needs.
    career.market.head_turned.retain(|_, (_, _, until)| *until >= today);
    career.market.rival_signed.retain(|_, (_, until)| *until >= today);
    career.market.pending_needs.retain(|_, list| {
        list.retain(|(_, exp)| *exp >= today);
        !list.is_empty()
    });
    career.market.follow_ups.retain(|f| f.due.days_until(today) <= 7);
    // Talks between AI clubs: those the window shut on, then today's steps.
    let window = window_closes_now(career);
    if window.is_none() {
        career.market.follow_ups.clear();
        let shut: Vec<u32> = career
            .market
            .deals
            .iter()
            .filter(|d| d.open() && d.ai_next.is_some() && matches!(d.kind, DealKind::Permanent | DealKind::Loan))
            .map(|d| d.id)
            .collect();
        for id in shut {
            collapse(career, id, "The window shut before a deal was done.".into());
        }
    } else {
        process_follow_ups(world, career);
    }
    run_ai_activity(world, career, "", None);
}

/// Runs due AI deal steps and a round of AI director bids. `salt` separates
/// hourly deadline-day bursts from the regular daily RNG stream.
fn run_ai_activity(world: &mut World, career: &mut Career, salt: &str, prob_override: Option<f64>) {
    let today = career.date;
    let window = window_closes_now(career);
    let mut rng = if salt.is_empty() { career.rng("market") } else { career.rng(&format!("market-{salt}")) };
    let due: Vec<u32> = career.market.deals.iter().filter(|d| d.open() && d.ai_next.is_some_and(|n| n <= today)).map(|d| d.id).collect();
    for id in due {
        crate::par::profile::span("market run_due", || run_due(world, career, id, &mut rng));
    }
    // AI directors. Each club rolls its own dice (its own stream for the
    // day/burst), so every director can plan at once on its own core; the moves
    // are then made one club at a time in club order, each checked against
    // what the clubs before it have just done.
    let deadline = window.map(|w| today.days_until(w) <= 2).unwrap_or(false);
    let acting: Vec<(Id, Rng)> = world
        .clubs
        .iter()
        .map(|c| c.id)
        .filter(|&club| !user_runs(career, club))
        .filter_map(|club| {
            let p = prob_override.unwrap_or_else(|| match window {
                Some(_) if deadline => 0.4,
                Some(_) => 0.12,
                None if today.month <= 5 => 0.02,
                None => 0.0,
            });
            // Leagues outside the player's active set trade more lightly.
            let p = if super::profile::is_active(world, career, club) { p } else { p * 0.35 };
            let mut r = if salt.is_empty() {
                career.rng(&format!("director-{club}"))
            } else {
                career.rng(&format!("director-{club}-{salt}"))
            };
            (p > 0.0 && r.chance(p)).then_some((club, r))
        })
        .collect();
    let (w, c) = (&*world, &*career);
    // Every club's ranked squad, built once for all the directors (asking
    // prices need it); with two dozen nations it was the day's biggest cost.
    let plans: Vec<AiPlan> = if acting.is_empty() {
        Vec::new()
    } else {
        crate::model::squad_index::with(w, || {
            let ranks = if window.is_some() { all_ranks(w) } else { BTreeMap::new() };
            let wages = all_weekly_wages(w);
            crate::par::map(&acting, 4, |(club, _)| {
                let room = w.club(*club).map(|x| x.finances.wage_budget_weekly).unwrap_or(0) - wages.get(club).map(|(p, s)| p + s).unwrap_or(0);
                ai_plan(w, c, *club, window.is_some(), &ranks, room)
            })
        })
    };
    for ((club, mut r), plan) in acting.into_iter().zip(plans) {
        ai_apply(world, career, club, plan, &mut r);
    }
}

/// Loans that have run out: the player goes back, unless the borrower is
/// obliged to buy him, in which case the move becomes permanent.
fn end_loans(world: &mut World, career: &mut Career) {
    let today = career.date;
    let ended: Vec<(Id, Id, Id, Option<i64>, Option<SquadRole>, String)> = world
        .players
        .iter()
        .filter_map(|p| {
            let l = p.loan.as_ref().filter(|l| l.until < today)?;
            Some((p.id, l.parent_id, p.club_id.unwrap_or(l.parent_id), l.clauses.mandatory_buy, l.clauses.original_squad, p.person.full_name()))
        })
        .collect();
    for (id, parent, borrower, obliged, orig_squad, name) in ended {
        if let Some(fee) = obliged.filter(|_| borrower != parent && world.club(borrower).is_some()) {
            loan_obligation(world, career, id, parent, borrower, fee);
            continue;
        }
        if let Some(p) = world.players.iter_mut().find(|p| p.id == id) {
            p.club_id = Some(parent);
            p.loan = None;
            if let Some(orig) = orig_squad {
                p.squad = orig;
            }
        }
        if parent == career.club_id && career.seat.at_club() {
            career.message("Director of football", "Loan over", format!("{name} is back from loan."));
        }
    }
}

/// The end of a loan with an obligation to buy: the borrower pays the fee
/// (the parent pays any earlier club's sell-on share out of it and settles any
/// earned loyalty bonus) and keeps the player on his contract, extended to a
/// full new deal if it is about to run out.
fn loan_obligation(world: &mut World, career: &mut Career, player_id: Id, parent: Id, borrower: Id, fee: i64) {
    let today = career.date;
    pay(world, career, borrower, fee, |l, v| l.transfers_out += v);
    receive(world, career, parent, fee);
    let mut sell_on_paid = 0i64;
    if let Some((owed, pct)) = career.market.sell_on.get(&player_id).copied() {
        if owed != parent {
            let share = fee * i64::from(pct) / 100;
            pay(world, career, parent, share, |l, v| l.transfers_in -= v);
            receive(world, career, owed, share);
            sell_on_paid = share;
        }
    }
    career.market.sell_on.remove(&player_id);
    career.market.buy_back.remove(&player_id);
    career.market.buy_back_until.remove(&player_id);
    career.duties.buy_backs.retain(|b| b.player_id != player_id);
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == borrower) {
        c.finances.transfer_budget -= fee;
    }
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == parent) {
        c.finances.transfer_budget += (fee - sell_on_paid).max(0) / 2;
    }
    if let Some(rep) = world.club(parent).map(|c| c.reputation) {
        career.market.value_rep.entry(player_id).or_insert(rep);
    }
    let value = world.player(player_id).map(|p| p.value).unwrap_or(0);
    career.market.season_fees += fee;
    career.market.season_values += value;
    let years = world.player(player_id).map(|p| wanted_years(world.age(&p.person))).unwrap_or(2);
    // His contract with the parent club ends early: settle the loyalty he
    // earned there while `p.loan` still names the parent club.
    super::extra::contracts::settle_loyalty(world, career, player_id, super::extra::contracts::Ending::ByClub);
    let Some(p) = world.players.iter_mut().find(|p| p.id == player_id) else { return };
    p.loan = None;
    p.club_id = Some(borrower);
    let name = p.person.full_name();
    if let Some(c) = p.contract.as_mut() {
        c.terms.clauses.live_release = None;
        c.terms.clauses.live_release_until = None;
        if c.expires < today.add_days(365) {
            c.expires = contract_end(today, years);
            c.terms.started = Some(today);
            c.terms.agreed = Some(today);
        }
    }
    career.market.listed.remove(&player_id);
    career.market.loan_listed.remove(&player_id);
    career.market.shortlist.retain(|&id| id != player_id);
    let buyer_name = club_name(world, Some(borrower));
    for other in career.market.deals.iter_mut().filter(|o| o.player_id == player_id && o.open()) {
        other.stage = Stage::Collapsed;
        other.counter = None;
        other.ai_next = None;
        other.note = format!("{name} joined {buyer_name} permanently instead.");
    }
    let text = format!("{name} joins {buyer_name} permanently from {} ({}), as the loan deal obliged.", club_name(world, Some(parent)), money(fee));
    career.market.news.push(News {
        date: today,
        player_id,
        player_name: name,
        from: Some(parent),
        to: Some(borrower),
        kind: DealKind::Permanent,
        fee,
        text: text.clone(),
    });
    career.market.history.push(career.market.news.last().cloned().unwrap());
    trim_news(career);
    if (borrower == career.club_id || parent == career.club_id) && career.seat.at_club() {
        career.message("Director of football", "Loan made permanent", text);
    }
}

/// Once a month, a moved player's market value moves a step closer to his
/// new club's standing (a quarter of the gap, at least two points), so a
/// move to a bigger club lifts it over a few months rather than overnight.
fn drift_value_reps(world: &mut World, career: &mut Career) {
    let today = career.date;
    let reps: BTreeMap<Id, u8> = world.clubs.iter().map(|c| (c.id, c.reputation)).collect();
    let entries: Vec<(Id, u8)> = career.market.value_rep.iter().map(|(&id, &r)| (id, r)).collect();
    for (id, old) in entries {
        let Some(p) = world.players.iter_mut().find(|p| p.id == id) else {
            career.market.value_rep.remove(&id);
            continue;
        };
        let Some(target) = p.loan.as_ref().map(|l| l.parent_id).or(p.club_id).and_then(|c| reps.get(&c).copied()) else {
            career.market.value_rep.remove(&id);
            continue;
        };
        let gap = i32::from(target) - i32::from(old);
        let step = (gap.abs() / 4).max(2).min(gap.abs());
        let next = (i32::from(old) + step * gap.signum()) as u8;
        if next == target {
            career.market.value_rep.remove(&id);
        } else {
            career.market.value_rep.insert(id, next);
        }
        p.value = crate::worldgen::market_value_on(p, today, Some(next));
    }
}

/// Attempts to trigger an AI club's buy-back clause for `pid` at the exact
/// agreed `fee`, validating budget, wage room, embargo/freeze, registration,
/// squad space, and player interest without falling back to a lower bid.
#[doc(hidden)]
pub fn ai_trigger_buy_back(world: &mut World, career: &mut Career, holder: Id, pid: Id, fee: i64) -> Result<(), String> {
    if user_runs(career, holder) {
        return Err("you run that club's signings yourself".into());
    }
    let p = world.player(pid).ok_or("unknown player")?.clone();
    if p.club_id.is_none() || p.club_id == Some(holder) || p.loan.is_some() {
        return Err("player is not eligible for buy-back".into());
    }
    if busy(career, pid) || career.market.deals.iter().any(|d| d.open() && d.player_id == pid && d.to == holder) {
        return Err("he is already in talks".into());
    }
    if window_closes_now(career).is_none() {
        return Err("the transfer window is shut".into());
    }
    let worth = p.value as f64 * career.market.inflation;
    if worth < fee as f64 * 1.25 {
        return Err("buy-back is not a bargain".into());
    }
    if available_transfer_budget(world, career, holder) < fee {
        return Err("buy-back fee exceeds available transfer budget".into());
    }
    if fee > 0 {
        if let Some(d) = super::extra::fairplay::club_embargo(career, holder) {
            return Err(format!("the club may not pay transfer fees until {d}"));
        }
        if let Some(d) = super::extra::clubhouse::club_takeover_freeze(career, holder) {
            return Err(format!("paid signings are frozen during takeover talks until {d}"));
        }
    }
    let seniors = world.squad(holder).filter(|q| q.squad == SquadRole::Senior).count();
    if seniors >= MAX_SENIORS() && !can_ai_make_room(world, career, holder) {
        return Err("their senior squad is full".into());
    }
    if matches!(super::extra::registration::permit(world, career, holder, &p), super::extra::registration::Permit::Refused(_)) {
        return Err("he would not get a work permit".into());
    }
    if super::extra::registration::registration_fit(world, career, holder, &p).is_none() {
        return Err("they have no foreign registration slot available".into());
    }
    let tier = club_tier(world, holder);
    let cur_wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
    let wage_need = super::economy::going_wage(world, holder, tier, p.ability).max(cur_wage * 110 / 100);
    if wage_need > available_wage_room(world, career, holder) {
        return Err("there is no room in the wage budget".into());
    }
    player_interest(world, career, holder, &p)?;
    let mut rng = career.rng(&format!("buy-back-{holder}-{pid}"));
    ai_submit_offer(world, career, holder, &p, DealKind::Permanent, Offer::fee(fee), &mut rng)
}

/// AI clubs that hold a buy-back clause use it when the player has become a
/// bargain at the agreed fee (worth a quarter more, or better) and they can
/// afford it. The current club cannot refuse; the player still has to agree.
fn ai_buy_backs(world: &mut World, career: &mut Career) {
    let today = career.date;
    let lapsed: Vec<Id> = career.market.buy_back_until.iter().filter(|(_, d)| **d < today).map(|(id, _)| *id).collect();
    for id in lapsed {
        career.market.buy_back.remove(&id);
        career.market.buy_back_until.remove(&id);
    }
    let held: Vec<(Id, Id, i64)> = career.market.buy_back.iter().map(|(&p, &(holder, fee))| (p, holder, fee)).collect();
    let mut rng = career.rng("buy-backs");
    for (pid, holder, fee) in held {
        if user_runs(career, holder) || !rng.chance(0.1) {
            continue;
        }
        let _ = ai_trigger_buy_back(world, career, holder, pid, fee);
    }
}

fn pay_installments(world: &mut World, career: &mut Career) {
    let today = career.date;
    let due: Vec<Installment> = career.market.installments.iter().filter(|i| i.due <= today).cloned().collect();
    career.market.installments.retain(|i| i.due > today);
    for i in due {
        pay(world, career, i.from, i.amount, |l, v| l.transfers_out += v);
        receive(world, career, i.to, i.amount);
        if let Some((owed, pct)) = i.sell_on {
            let share = i.amount * i64::from(pct) / 100;
            pay(world, career, i.to, share, |l, v| l.transfers_in -= v);
            receive(world, career, owed, share);
        }
    }
}

/// The close season: completes pre-contracts, settles instalments and
/// updates the market's fee level. Runs at the start of the rollover, before
/// contracts expire.
pub fn rollover_start(world: &mut World, career: &mut Career) {
    career.talk.softening.clear();
    let today = career.date;
    end_loans(world, career);
    let pre: Vec<u32> = career.market.deals.iter().filter(|d| d.stage == Stage::Agreed && d.kind == DealKind::PreContract).map(|d| d.id).collect();
    for id in pre {
        // Leave the player's existing club/contract intact until `complete`
        // succeeds (which also settles any loyalty bonus on the expiring deal),
        // so a collapsed pre-contract (e.g. full buyer squad) falls through
        // cleanly to normal season-end contract expiry instead of stranding
        // the player early.
        complete(world, career, id);
    }
    if career.market.season_values > 0 {
        let ratio = (career.market.season_fees as f64 / career.market.season_values as f64).clamp(0.6, 1.6);
        career.market.inflation = (career.market.inflation * (0.9 + 0.1 * ratio)).clamp(0.7, 1.5);
    }
    career.market.season_fees = 0;
    career.market.season_values = 0;
    career.market.renewal_rounds.clear();
    career.market.deals.retain(|d| {
        d.open()
            || d.updated.days_until(today) < 60
            || (d.stage == Stage::Done && d.kind == DealKind::Permanent && d.updated.days_until(today) <= 366)
    });
    let players: BTreeSet<Id> = world.players.iter().map(|p| p.id).collect();
    prune_players(career, &players, today);
    career.market.ai_shortlists.clear();
    career.market.follow_ups.clear();
    career.market.pending_needs.clear();
}

/// Removes references to retired or departed players from market state.
pub(crate) fn prune_players(career: &mut Career, live: &BTreeSet<Id>, today: Date) {
    career.market.listed.retain(|id| live.contains(id));
    career.market.loan_listed.retain(|id| live.contains(id));
    career.market.shortlist.retain(|id| live.contains(id));
    career.market.shortlists.prune(live);
    career.market.sell_on.retain(|id, _| live.contains(id));
    career.market.buy_back.retain(|id, _| live.contains(id));
    career.market.buy_back_until.retain(|id, _| live.contains(id));
    career.market.scouting.retain(|r| live.contains(&r.player_id));
    career.market.head_turned.retain(|id, (_, _, until)| live.contains(id) && *until >= today);
    career.market.rival_signed.retain(|id, (_, until)| live.contains(id) && *until >= today);
}

/// After the close season (loans back, graduates up), AI clubs trim down to
/// `AI_SQUAD_TARGET` (leaving open registration slots for summer signings),
/// moving eligible U21 fringe seniors to Reserves when total squad size allows
/// and releasing surplus keepers / weakest older fringe players otherwise.
pub fn trim_squads(world: &mut World, career: &mut Career) {
    let max_seniors = MAX_SENIORS();
    let ai_target = AI_SQUAD_TARGET().min(max_seniors);
    // Single O(N) pass over all players instead of scanning world.players per club.
    let mut by_club: std::collections::HashMap<Id, Vec<(usize, u8, Id, bool, bool, u32)>> = std::collections::HashMap::new();
    let mut total_by_club: std::collections::HashMap<Id, usize> = std::collections::HashMap::new();
    for (idx, p) in world.players.iter().enumerate() {
        let Some(club) = p.club_id else { continue };
        *total_by_club.entry(club).or_insert(0) += 1;
        if p.squad != SquadRole::Senior {
            continue;
        }
        by_club.entry(club).or_default().push((idx, p.ability, p.id, p.loan.is_some(), p.position == Position::GK, world.age(&p.person)));
    }
    let club_ids: Vec<Id> = world.clubs.iter().map(|c| c.id).collect();
    for club in club_ids {
        let Some(mut squad) = by_club.remove(&club) else { continue };
        if user_runs(career, club) {
            if squad.len() > max_seniors {
                career.message(
                    "Club secretary",
                    "Squad over the limit",
                    format!(
                        "The senior squad has {} players; only {max_seniors} can be registered. Sell, loan or release players before you sign anyone.",
                        squad.len(),
                    ),
                );
            }
            continue;
        }
        if squad.len() <= ai_target {
            continue;
        }
        let total_at_club = total_by_club.get(&club).copied().unwrap_or(squad.len());
        squad.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
        let excess = squad.len() - ai_target;
        // Never trim the squad below two goalkeepers, and trim excess GKs above
        // 3 first so clubs do not hoard 5-6 keepers while cutting outfield depth.
        let mut keepers = squad.iter().filter(|x| x.4).count();
        let mut out: Vec<(usize, Id, bool)> = Vec::with_capacity(excess);
        if keepers > 3 {
            for &(idx, _, id, is_loan, is_gk, age) in squad.iter().rev() {
                if out.len() >= excess || keepers <= 3 {
                    break;
                }
                if is_gk && !is_loan {
                    keepers -= 1;
                    out.push((idx, id, age <= 21 && total_at_club < 48));
                }
            }
        }
        for &(idx, _, id, is_loan, is_gk, age) in squad.iter().rev() {
            if out.len() >= excess {
                break;
            }
            if is_loan || out.iter().any(|&(_, oid, _)| oid == id) {
                continue;
            }
            if is_gk {
                if keepers <= 2 {
                    continue;
                }
                keepers -= 1;
            }
            out.push((idx, id, age <= 21 && total_at_club < 48));
        }
        for (idx, id, demote) in out {
            let p = &mut world.players[idx];
            if demote {
                p.squad = SquadRole::Reserve;
                career.market.loan_listed.insert(id);
            } else {
                p.club_id = None;
                p.contract = None;
                p.loan = None;
                career.market.listed.remove(&id);
                career.market.loan_listed.remove(&id);
            }
        }
    }
}

/// Whether an AI club at or above `MAX_SENIORS` has enough releasable or
/// demotable fringe seniors (matching [`ai_make_room`]'s rules) to free a slot
/// when a signing actually completes.
fn can_ai_make_room(world: &World, career: &Career, club: Id) -> bool {
    if user_runs(career, club) {
        return false;
    }
    let mut squad: Vec<(u8, Id, bool, bool)> = world
        .players
        .iter()
        .filter(|p| p.club_id == Some(club) && p.squad == SquadRole::Senior)
        .map(|p| (p.ability, p.id, p.loan.is_some(), p.position == Position::GK))
        .collect();
    if squad.len() < MAX_SENIORS() {
        return true;
    }
    let need = squad.len() - MAX_SENIORS() + 1;
    squad.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut keepers = squad.iter().filter(|x| x.3).count();
    let mut freed: Vec<Id> = Vec::with_capacity(need);
    if keepers > 3 {
        for &(_, id, is_loan, is_gk) in squad.iter().rev() {
            if freed.len() >= need || keepers <= 3 {
                break;
            }
            if is_gk && !is_loan {
                keepers -= 1;
                freed.push(id);
            }
        }
    }
    for &(_, id, is_loan, is_gk) in squad.iter().skip(18).rev() {
        if freed.len() >= need {
            break;
        }
        if is_loan || freed.contains(&id) {
            continue;
        }
        if is_gk {
            if keepers <= 2 {
                continue;
            }
            keepers -= 1;
        }
        freed.push(id);
    }
    freed.len() >= need
}

/// Frees senior registration slots at a full AI club at deal completion by
/// demoting eligible U21 fringe seniors to Reserves (when total squad size
/// allows) or releasing excess GKs / weakest non-loan seniors outside the top
/// 18, never dropping below 2 senior goalkeepers.
fn ai_make_room(world: &mut World, career: &mut Career, club: Id, target_seniors: usize) {
    if user_runs(career, club) {
        return;
    }
    let mut squad: Vec<(usize, u8, Id, bool, bool, u32)> = world
        .players
        .iter()
        .enumerate()
        .filter(|(_, p)| p.club_id == Some(club) && p.squad == SquadRole::Senior)
        .map(|(idx, p)| (idx, p.ability, p.id, p.loan.is_some(), p.position == Position::GK, world.age(&p.person)))
        .collect();
    if squad.len() <= target_seniors {
        return;
    }
    let total_at_club = world.players.iter().filter(|p| p.club_id == Some(club)).count();
    squad.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
    let excess = squad.len() - target_seniors;
    let mut keepers = squad.iter().filter(|x| x.4).count();
    let mut chosen: Vec<(usize, Id, bool)> = Vec::with_capacity(excess);
    if keepers > 3 {
        for &(idx, _, id, is_loan, is_gk, age) in squad.iter().rev() {
            if chosen.len() >= excess || keepers <= 3 {
                break;
            }
            if is_gk && !is_loan {
                keepers -= 1;
                chosen.push((idx, id, age <= 21 && total_at_club < 48));
            }
        }
    }
    for &(idx, _, id, is_loan, is_gk, age) in squad.iter().skip(18).rev() {
        if chosen.len() >= excess {
            break;
        }
        if is_loan || chosen.iter().any(|&(_, cid, _)| cid == id) {
            continue;
        }
        if is_gk {
            if keepers <= 2 {
                continue;
            }
            keepers -= 1;
        }
        chosen.push((idx, id, age <= 21 && total_at_club < 48));
    }
    for (idx, id, demote) in chosen {
        let p = &mut world.players[idx];
        if demote {
            p.squad = SquadRole::Reserve;
            career.market.loan_listed.insert(id);
        } else {
            p.club_id = None;
            p.contract = None;
            p.loan = None;
            career.market.listed.remove(&id);
            career.market.loan_listed.remove(&id);
        }
    }
}

/// True when a contract is about to be taken over by a pre-contract.
/// Why a player at `club` will not sign a new deal there, if he will not:
/// he is very unhappy, or far better than the club and ambitious (decided
/// once a season). The same tests the career club faces.
fn refuses_renewal(world: &World, career: &Career, club: Id, p: &Player) -> Option<String> {
    let name = p.person.full_name();
    if career.talk.mood(p.id) <= -50 {
        return Some(format!("{name} is unhappy here and will not sign a new deal."));
    }
    let club_obj = world.club(club);
    let club_rep = club_obj.map(|c| c.reputation).unwrap_or(50);
    let club_tier = club_obj.map(|c| c.tier).unwrap_or(4);
    let in_euro = career.season.euro.iter().any(|c| c.entrants.contains(&club));
    // Generational stars already at top-flight European superpowers do not
    // refuse renewal claiming they want to "play at a higher level".
    let elite_club = club_tier == 1 && (club_rep >= 84 || (club_rep >= 78 && in_euro));
    let level = first_eleven_level(world, club);
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("renew-{}-{}", p.id, career.season.year)));
    if !elite_club && f64::from(p.ability) > level + 10.0 && p.hidden.personality.ambition > 60 && rng.chance(0.6) {
        return Some(format!("{name} wants to play at a higher level and will not sign a new deal."));
    }
    None
}

/// First of the month: clubs the AI runs offer their key players new
/// contracts in the last 18 months of the old ones, as real clubs do, rather
/// than letting them walk into a pre-contract. Age cutoffs scale by role
/// (goalkeepers and top starters earn extensions well into their thirties).
/// A player who refuses leaves when his contract runs out.
pub fn ai_renewals(world: &mut World, career: &mut Career) {
    let today = career.date;
    let ranks = all_ranks(world);
    let mut rng = career.rng("ai-renewals");
    let mut todo: Vec<(Id, Id)> = Vec::new();
    for (&club, ids) in &ranks {
        if user_runs(career, club) || (club == career.club_id && career.seat.at_club()) {
            continue;
        }
        for (rank, &pid) in ids.iter().take(AI_RENEW_TOP()).enumerate() {
            let Some(p) = world.player(pid) else { continue };
            let Some(c) = &p.contract else { continue };
            let left = today.days_until(c.expires);
            if p.loan.is_some() || left <= 0 || left > AI_RENEW_MONTHS() * 365 / 12 {
                continue;
            }
            let age = world.age(&p.person);
            let max_age = if p.position == Position::GK {
                if rank < 11 { 37 } else { 35 }
            } else if rank < 5 {
                35
            } else if rank < 11 {
                33
            } else {
                31
            };
            if age >= max_age {
                continue;
            }
            if career.market.ai_refused.contains(&pid) || has_pre_contract(career, pid) || busy(career, pid) {
                continue;
            }
            if !rng.chance(AI_RENEW_CHANCE()) {
                continue;
            }
            todo.push((club, pid));
        }
    }
    for (club, pid) in todo {
        let Some(p) = world.player(pid).cloned() else { continue };
        if refuses_renewal(world, career, club, &p).is_some() {
            career.market.ai_refused.insert(pid);
            continue;
        }
        let terms = demand(world, career, club, &p, DealKind::Permanent);
        let current = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
        let extra = (terms.wage_weekly - current).max(0);
        if extra > 0 && extra > available_wage_room(world, career, club) {
            continue;
        }
        // The signing-on and the agent's fee come out of the transfer budget
        // when available, or directly from healthy cash reserves so solvent
        // clubs do not lose core players just because TB is low.
        let fee = renewal_agent_fee(world, &p, terms.wage_weekly);
        let upfront = terms.signing_bonus + fee;
        let avail_tb = available_transfer_budget(world, career, club);
        let Some(c) = world.club(club) else { continue };
        if upfront > avail_tb && upfront > c.finances.balance / 5 {
            continue;
        }
        write_renewal(world, career, club, pid, &terms, ContractTerms::default(), fee);
    }
}

pub fn has_pre_contract(career: &Career, player_id: Id) -> bool {
    career.market.deals.iter().any(|d| d.player_id == player_id && d.stage == Stage::Agreed && d.kind == DealKind::PreContract)
}

/// One AI director's turn.
/// What an AI director means to do today, worked out without changing
/// anything (so all directors can plan at once).
#[derive(Default)]
struct AiPlan {
    /// Older players to put on the transfer list and youngsters to loan out.
    list: Vec<Id>,
    loan_list: Vec<Id>,
    /// The best targets, best first (at most five).
    targets: Vec<(Id, DealKind)>,
}

fn ai_plan(world: &World, career: &Career, club: Id, window: bool, ranks: &BTreeMap<Id, Vec<Id>>, room: i64) -> AiPlan {
    let mut plan = AiPlan::default();
    let seniors: Vec<&Player> = ranked_seniors(world, club);
    // Trim a big squad: list the weakest older players and loan out youngsters.
    if window && seniors.len() > AI_SQUAD_TARGET() {
        for p in seniors.iter().skip(AI_SQUAD_TARGET() - 4) {
            if p.loan.is_some() {
                continue;
            }
            if world.age(&p.person) <= 21 {
                plan.loan_list.push(p.id);
            } else {
                plan.list.push(p.id);
            }
        }
    }
    // Proactively shed surplus senior goalkeepers beyond 3 (top 3 kept).
    if window {
        let gks: Vec<&Player> = seniors.iter().copied().filter(|p| p.position == Position::GK && p.loan.is_none()).collect();
        if gks.len() > 3 {
            for p in gks.iter().skip(3) {
                if world.age(&p.person) <= 21 {
                    if !plan.loan_list.contains(&p.id) {
                        plan.loan_list.push(p.id);
                    }
                } else if !plan.list.contains(&p.id) {
                    plan.list.push(p.id);
                }
            }
        }
    }
    // Over the wage budget: the board wants the bill back within it, so
    // the director offers the best-paid players outside the key fourteen
    // for sale (youngsters on loan, where the borrower pays half) until
    // their wages would cover the excess. A club in debt as well sells key
    // players too, the best paid first, once the fringe is not enough.
    if window && room < 0 {
        let by_wage = |v: &mut Vec<&Player>| v.sort_by_key(|p| (std::cmp::Reverse(p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0)), p.id));
        let mut fringe: Vec<&Player> = seniors.iter().skip(AI_RENEW_TOP()).filter(|p| p.loan.is_none()).copied().collect();
        by_wage(&mut fringe);
        if world.club(club).is_some_and(|c| c.finances.balance < 0) {
            let mut key: Vec<&Player> = seniors.iter().take(AI_RENEW_TOP()).filter(|p| p.loan.is_none()).copied().collect();
            by_wage(&mut key);
            fringe.extend(key);
        }
        let mut cut = 0;
        for p in fringe {
            if cut >= -room {
                break;
            }
            let wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
            let young = world.age(&p.person) <= 21;
            cut += if young { wage / 2 } else { wage };
            let already = plan.list.contains(&p.id)
                || plan.loan_list.contains(&p.id)
                || career.market.listed.contains(&p.id)
                || career.market.loan_listed.contains(&p.id);
            if already {
                continue;
            }
            if young {
                plan.loan_list.push(p.id);
            } else {
                plan.list.push(p.id);
            }
        }
    }
    // FFP-stressed AI clubs proactively list high-value/high-wage players to raise cash.
    if window && is_ffp_stressed(world, career, club) {
        let mut by_val: Vec<&Player> = seniors.iter().filter(|p| p.loan.is_none()).copied().collect();
        by_val.sort_by_key(|p| (std::cmp::Reverse(p.value), p.id));
        let mut added = 0;
        for p in by_val {
            if added >= 2 {
                break;
            }
            if !plan.list.contains(&p.id) && !career.market.listed.contains(&p.id) {
                plan.list.push(p.id);
                added += 1;
            }
        }
    }
    if seniors.len() >= MAX_SENIORS() && (!window || !can_ai_make_room(world, career, club)) {
        return plan;
    }
    // A director works on two signings at a time at most.
    if career.market.deals.iter().filter(|d| d.ai_next.is_some() && d.open() && d.to == club).count() >= 2 {
        return plan;
    }
    let tier = club_tier(world, club);
    let identity = club_identity(world, club);
    let club_obj = world.club(club);
    let club_nation = club_obj.map(|c| c.nation.as_str()).unwrap_or("");
    let club_comp = club_obj.map(|c| c.competition_id);
    let club_rep = club_obj.map(|c| c.reputation).unwrap_or(50);
    let club_ins = career.clubs.get(&club).map(|cs| &cs.tactic.instructions);
    let n = seniors.len().clamp(1, 11);
    let level = seniors.iter().take(n).map(|p| f64::from(p.ability)).sum::<f64>() / n as f64;
    let budget = available_transfer_budget(world, career, club).max(0);
    let club_balance = club_obj.map(|c| c.finances.balance).unwrap_or(0);
    let wage_stretch = if club_balance >= 50_000_000 {
        club_obj.map(|c| c.finances.wage_budget_weekly.max(0) / 10).unwrap_or(0)
    } else {
        0
    };
    let eff_room = room - reserved_wages(career, club) + wage_stretch;
    let eleventh_ability = seniors.get(10).map(|p| p.ability).unwrap_or(0);
    let rep_level = (f64::from(club_rep) - 4.0).clamp(50.0, 86.0);
    let need = need_position_for_club(career, club, &seniors, level, rep_level, budget);
    let Some((pos, upgrade, starter_level)) = need else { return plan };
    let max_fee = if budget > 500_000 { budget * 88 / 100 } else { budget };
    let rich_buyer = tier <= 2 && budget >= 20_000_000;
    let in_euro = career.season.euro.iter().any(|c| c.entrants.contains(&club));
    let euro_bonus = if in_euro { 6 } else { 0 };
    let today = career.date;
    let (mut lo, mut hi) = if upgrade {
        let floor = (starter_level + 1.5).clamp(level - 4.0, level + 1.0);
        (floor, level + 9.0)
    } else {
        (level - 6.0, level + 4.0)
    };
    // A wealthy high-reputation club whose squad dipped searches up to its
    // true reputation bracket so fallen giants actively reinvest.
    if budget >= 25_000_000 && rep_level > level {
        hi = hi.max(rep_level + 4.0);
    }
    if identity == ClubIdentity::Developer {
        lo = (lo - 5.0).max(30.0);
    }
    let prior_shortlist: &[Id] = career
        .market
        .ai_shortlists
        .get(&club)
        .filter(|(d, _)| d.days_until(today) <= 14)
        .map(|(_, v)| v.as_slice())
        .unwrap_or(&[]);
    let comp_top4: Vec<Id> = club_comp
        .map(|comp| {
            let tbl = career.table(comp);
            if tbl.first().is_some_and(|r| r.played >= 10) {
                tbl.iter().take(4).map(|r| r.club_id).collect()
            } else {
                Vec::new()
            }
        })
        .unwrap_or_default();
    let mut cands: Vec<(f64, usize, DealKind)> = Vec::new();
    // Only skip players already locked into an Agreed move or already in talks with THIS club.
    let busy_now: std::collections::HashSet<Id> = career
        .market
        .deals
        .iter()
        .filter(|d| d.open() && (d.stage == Stage::Agreed || d.to == club))
        .map(|d| d.player_id)
        .collect();
    let reg_snap = super::extra::registration::club_snapshot(world, career, club);
    for (idx, p) in world.players.iter().enumerate() {
        if p.club_id == Some(club) || p.loan.is_some() {
            continue;
        }
        let age = world.age(&p.person);
        if p.squad == SquadRole::Youth {
            // Developer clubs actively hunt high-potential U21 academy/youth prospects.
            if identity != ClubIdentity::Developer || age < 17 || f64::from(p.hidden.potential) < level + 5.0 {
                continue;
            }
        }
        if p.position != pos && !p.other_positions.contains(&pos) {
            continue;
        }
        let a = f64::from(p.ability);
        let pot = f64::from(p.hidden.potential);
        let young_gem = identity == ClubIdentity::Developer && age <= 21 && pot >= level + 5.0;
        if !young_gem && (a < lo || a > hi) {
            continue;
        }
        if busy_now.contains(&p.id) {
            continue;
        }
        if age > if identity == ClubIdentity::BargainHunter { 34 } else { 33 } {
            continue;
        }
        // AI clubs need work permits and registration room too.
        if matches!(super::extra::registration::permit(world, career, club, p), super::extra::registration::Permit::Refused(_)) {
            continue;
        }
        let Some(reg_bonus) = super::extra::registration::target_fit(world, &reg_snap, club, p) else {
            continue;
        };
        let cur_wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
        let wage = super::economy::going_wage(world, club, tier, p.ability).max(cur_wage * 110 / 100);
        // Tactical fit & live match form modifiers.
        let mut fit_bonus = 0.0;
        if let Some(ins) = club_ins {
            if ins.pressing >= 65 {
                let press_stat = (f64::from(p.attributes.work_rate) + f64::from(p.attributes.stamina)) * 0.5;
                fit_bonus += (press_stat - 55.0) * 0.05;
            }
            if ins.directness >= 65 || ins.tempo >= 65 {
                let speed = (f64::from(p.attributes.pace) + f64::from(p.attributes.acceleration)) * 0.5;
                fit_bonus += (speed - 55.0) * 0.04;
            } else if ins.directness <= 35 {
                let tech = (f64::from(p.attributes.passing) + f64::from(p.attributes.vision)) * 0.5;
                fit_bonus += (tech - 55.0) * 0.04;
            }
        }
        let form_bonus = career.players.get(&p.id).map_or(0.0, |st| {
            if st.apps >= 5 {
                let avg = f64::from(st.rating_sum) / f64::from(st.apps);
                let mut b = ((avg - 6.8) * 3.0).clamp(-1.0, 2.5);
                if st.goals >= 8 && matches!(p.position, Position::ST | Position::LW | Position::RW | Position::AM) {
                    b += 1.2;
                }
                b
            } else {
                0.0
            }
        });
        // Identity-specific age & potential curve.
        let id_age_pot = match identity {
            ClubIdentity::Developer => {
                let headroom = (pot - a).max(0.0);
                let young_bonus = if age <= 22 { 2.5 } else if age >= 28 { -2.5 } else { 0.0 };
                young_bonus + headroom * 0.35
            }
            ClubIdentity::WinNow => {
                let prime = if (23..=29).contains(&age) { 1.8 } else { -(f64::from(age as u8) - 26.0).abs() * 0.25 };
                prime + if a >= level + 2.0 { 1.5 } else { 0.0 }
            }
            ClubIdentity::BargainHunter => -(f64::from(age as u8) - 27.0).abs() * 0.12,
            ClubIdentity::DomesticCore => -(f64::from(age as u8) - 26.0).abs() * 0.15,
        };
        // Domestic / regional gravity.
        let mut geo_bonus = 0.0;
        if !club_nation.is_empty() && p.person.nationality == club_nation {
            geo_bonus += match identity {
                ClubIdentity::DomesticCore => 4.0,
                ClubIdentity::WinNow => 1.0,
                _ => 2.2,
            };
        }
        let shortlist_bonus = if prior_shortlist.contains(&p.id) { 2.0 } else { 0.0 };

        let Some(owner) = p.club_id else {
            if wage * 110 / 100 > eff_room {
                continue;
            }
            let free_bonus = if rich_buyer {
                if identity == ClubIdentity::BargainHunter { 1.4 } else { 0.5 }
            } else if identity == ClubIdentity::BargainHunter {
                3.8
            } else {
                2.0
            };
            let score = a + free_bonus + id_age_pot + fit_bonus + form_bonus + geo_bonus + shortlist_bonus + reg_bonus;
            cands.push((score, idx, DealKind::Free));
            continue;
        };
        if !window && !pre_contract_allowed_for(world, p, club, today) {
            continue;
        }
        let owner_club = world.club(owner);
        if let Some(oc) = owner_club {
            if Some(oc.competition_id) == club_comp {
                geo_bonus += 0.8;
            } else if !club_nation.is_empty() && !oc.nation.is_empty() && oc.nation != club_nation && tier >= 3 {
                geo_bonus -= 1.8;
            }
        }
        let clause = binding_fee(world, career, p, club);
        let raw_ask = if window { asking_price_shared(world, career, p, ranks) } else { 0 };
        let effective_ask = if raw_ask > 0 {
            round_fee(raw_ask as f64 * rivalry_mult_with_top4(world, career, owner, club, Some(&comp_top4)))
        } else {
            0
        };
        let is_listed = career.market.listed.contains(&p.id);
        let is_loan_listed = career.market.loan_listed.contains(&p.id);
        let kind = if !window {
            DealKind::PreContract
        } else if is_loan_listed && !is_listed && tier >= club_tier(world, owner) {
            DealKind::Loan
        } else if pre_contract_allowed_for(world, p, club, today) {
            let fee = effective_ask.min(clause.unwrap_or(i64::MAX));
            if (upgrade || a >= level) && fee <= max_fee && identity != ClubIdentity::BargainHunter {
                DealKind::Permanent
            } else {
                DealKind::PreContract
            }
        } else {
            DealKind::Permanent
        };
        let wage_cost = if kind == DealKind::Loan {
            let pct = if is_loan_listed { 50 } else { 75 };
            cur_wage * pct / 100
        } else {
            wage
        };
        if wage_cost > eff_room {
            continue;
        }
        let price = match kind {
            DealKind::Permanent => effective_ask.min(clause.unwrap_or(i64::MAX)),
            DealKind::PreContract => u24_training_compensation(world, p, Some(owner)),
            _ => 0,
        };
        if (kind == DealKind::Permanent || price > 0)
            && (max_fee <= 0
                || super::extra::fairplay::club_embargo(career, club).is_some()
                || super::extra::clubhouse::club_takeover_freeze(career, club).is_some())
        {
            continue;
        }
        if price > max_fee {
            continue;
        }
        if kind == DealKind::Permanent {
            let est_starter = p.ability >= eleventh_ability;
            let est_limit = buyer_limit_for(est_starter, identity, age, p, budget, club_balance, career.market.inflation);
            if price > (est_limit as f64 * 1.06) as i64 {
                continue;
            }
        }
        let listed = is_listed || is_loan_listed;
        // Fast O(1) interest pre-filter so unreachable superstars do not crowd
        // out realistically willing targets before exact verification below.
        let mut drop_penalty = 0.0;
        if kind != DealKind::Loan {
            if let Some(oc) = owner_club {
                let mood = career.talk.mood(p.id);
                let unhappy = mood <= -20;
                if let Some(started) = p.contract.as_ref().and_then(|c| c.terms.started) {
                    let days_here = started.days_until(today);
                    let big_jump = i32::from(club_rep) >= i32::from(oc.reputation) + 15;
                    if (0..120).contains(&days_here) && !listed && !unhappy && !big_jump {
                        continue;
                    }
                }
                let home_bonus = if !club_nation.is_empty() && club_nation == p.person.nationality { 6 } else { 0 };
                let escape_bonus = if listed || unhappy { 16 } else if mood <= -10 { 8 } else { 0 };
                let eff_buyer_rep = i32::from(club_rep) + euro_bonus + home_bonus + 4 + escape_bonus;
                let drop = i32::from(oc.reputation) - eff_buyer_rep;
                let hard_wall = if listed || unhappy { 38 } else { 25 };
                if drop > hard_wall {
                    continue;
                }
                if drop > 8 {
                    drop_penalty = (drop - 8) as f64 * 0.45;
                }
            }
        }
        let ffp_bargain = is_ffp_stressed(world, career, owner);
        let clause_snipe = clause.is_some_and(|b| b <= max_fee && (b as f64) <= (p.value as f64 * career.market.inflation * 0.92));
        let cost_weight = match identity {
            ClubIdentity::WinNow => 1.5,
            ClubIdentity::BargainHunter => 5.5,
            _ if rich_buyer => 2.2,
            _ => 4.0,
        };
        let perm_starter_bonus = if kind == DealKind::Permanent && rich_buyer && a >= level + 1.0 { 2.0 } else { 0.0 };
        let loan_penalty = if kind == DealKind::Loan && rich_buyer && upgrade { -1.5 } else { 0.0 };
        let score = a
            - (price as f64 / max_fee.max(1) as f64) * cost_weight
            - drop_penalty
            + perm_starter_bonus
            + loan_penalty
            + if listed { if identity == ClubIdentity::BargainHunter { 3.5 } else { 2.0 } } else { 0.0 }
            + if ffp_bargain { 2.2 } else { 0.0 }
            + if clause_snipe { 3.5 } else { 0.0 }
            + if kind == DealKind::PreContract && identity == ClubIdentity::BargainHunter { 2.5 } else { 0.0 }
            + id_age_pot
            + fit_bonus
            + form_bonus
            + geo_bonus
            + shortlist_bonus
            + reg_bonus;
        cands.push((score, idx, kind));
    }
    cands.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(world.players[a.1].id.cmp(&world.players[b.1].id))
    });
    let mut picked: Vec<(Id, DealKind)> = Vec::with_capacity(5);
    for (_, idx, kind) in cands.into_iter().take(60) {
        let p = &world.players[idx];
        let ok = if kind == DealKind::Loan {
            p.club_id.is_none_or(|from| super::extra::registration::loan_check(world, p, from, club).is_ok())
        } else {
            player_interest(world, career, club, p).is_ok()
        };
        if ok {
            picked.push((p.id, kind));
            if picked.len() >= 5 {
                break;
            }
        }
    }
    plan.targets = picked;
    plan
}

/// Concise, grounded recruitment briefing (squad needs + real in-world target names)
/// injected into Manager, DoF, and Scout chat prompts so they never claim to have
/// no transfer targets when asked (U1.2).
pub(crate) fn recruitment_briefing(world: &World, career: &Career, club: Id) -> Vec<String> {
    let mut out = Vec::new();
    let seniors: Vec<&Player> = ranked_seniors(world, club);
    if seniors.is_empty() {
        return out;
    }
    let n = seniors.len().clamp(1, 11);
    let level = seniors.iter().take(n).map(|p| f64::from(p.ability)).sum::<f64>() / n as f64;
    let budget = world.club(club).map(|c| c.finances.transfer_budget).unwrap_or(0).max(0);
    let rep_level = (f64::from(world.club(club).map(|c| c.reputation).unwrap_or(50)) - 4.0).clamp(50.0, 86.0);
    let room = wage_room(world, club).max(0);
    if let Some((pos, upgrade, _)) = need_position_for_club(career, club, &seniors, level, rep_level, budget) {
        let kind = if upgrade { "first-team upgrade" } else { "squad depth" };
        out.push(format!(
            "- Squad recruitment priority: {pos:?} ({kind}). Transfer budget: {}, spare wage room: {}/wk.",
            money(budget),
            money(room)
        ));
    } else {
        out.push(format!(
            "- Squad recruitment: balanced overall, open to opportunistic upgrades. Transfer budget: {}, spare wage room: {}/wk.",
            money(budget),
            money(room)
        ));
    }
    let mut picked: Vec<Id> = Vec::new();
    // 1. Existing shortlist first.
    for &id in &career.market.shortlist {
        if world.player(id).is_some_and(|p| p.club_id != Some(club)) && !picked.contains(&id) {
            picked.push(id);
        }
        if picked.len() >= 3 {
            break;
        }
    }
    // 2. Top-rated scouted opinions.
    if picked.len() < 4 {
        let mut ops: Vec<(u8, Id)> = career
            .scouting
            .opinions
            .iter()
            .filter(|o| world.player(o.player).is_some_and(|p| p.club_id != Some(club)))
            .map(|o| (o.ability.max(o.potential), o.player))
            .collect();
        ops.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, id) in ops {
            if !picked.contains(&id) {
                picked.push(id);
            }
            if picked.len() >= 4 {
                break;
            }
        }
    }
    // 3. Live AI recruitment plan targets (always gives grounded names even on Day 1!).
    if picked.len() < 5 {
        let ranks: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        let plan = ai_plan(world, career, club, true, &ranks, room.max(5_000));
        for (id, _) in plan.targets {
            if !picked.contains(&id) {
                picked.push(id);
            }
            if picked.len() >= 5 {
                break;
            }
        }
    }
    if !picked.is_empty() {
        let items: Vec<String> = picked
            .into_iter()
            .filter_map(|id| {
                let p = world.player(id)?;
                let age = p.person.birth_date.age_on(career.date);
                let club_str = p
                    .club_id
                    .and_then(|c| world.club(c))
                    .map(|c| c.short_name.as_str())
                    .unwrap_or("Free agent");
                let fee = if p.club_id.is_some() {
                    format!("~{}", money(asking_price_for(world, career, p, club)))
                } else {
                    "free".into()
                };
                Some(format!("{} ({}, {:?}, {}, {})", p.person.full_name(), age, p.position, club_str, fee))
            })
            .collect();
        if !items.is_empty() {
            out.push(format!("- Transfer targets you like right now: {}.", items.join("; ")));
        }
    }
    out
}

/// Makes a director's planned moves, in club order. Directors earlier in
/// the order may have taken a target or filled the squad since the plan was
/// made, so each move is checked again against the world as it is now.
fn ai_apply(world: &mut World, career: &mut Career, club: Id, plan: AiPlan, rng: &mut Rng) {
    // Only as many players as the club may still send out count.
    let (_, out, _) = super::extra::registration::loans_counted(world, club);
    let room = usize::from(super::extra::registration::rules(world, club).loan_limit).saturating_sub(out);
    let mut counted = 0;
    for id in plan.loan_list {
        let Some(p) = world.player(id) else { continue };
        if !super::extra::registration::loan_exempt(world, p, club) {
            if counted >= room {
                continue;
            }
            counted += 1;
        }
        career.market.loan_listed.insert(id);
    }
    career.market.listed.extend(plan.list);
    if plan.targets.is_empty() {
        return;
    }
    // Persist the club's current top targets so directors stay focused and
    // reverse scouting can detect when big clubs are watching your players.
    let target_ids: Vec<Id> = plan.targets.iter().map(|(id, _)| *id).collect();
    career.market.ai_shortlists.insert(club, (career.date, target_ids));
    let seniors = world.squad(club).filter(|p| p.squad == SquadRole::Senior).count();
    if seniors >= MAX_SENIORS() && (window_closes_now(career).is_none() || !can_ai_make_room(world, career, club)) {
        return;
    }
    if career.market.deals.iter().filter(|d| d.ai_next.is_some() && d.open() && d.to == club).count() >= 2 {
        return;
    }
    // Still free: not agreed elsewhere and not already in talks with this club.
    let free: Vec<(Id, DealKind)> = plan
        .targets
        .into_iter()
        .filter(|(id, _)| !busy(career, *id) && !career.market.deals.iter().any(|d| d.open() && d.player_id == *id && d.to == club))
        .filter(|(id, _)| world.player(*id).is_some_and(|p| p.club_id != Some(club) && p.loan.is_none()))
        .collect();
    if free.is_empty() {
        return;
    }
    // Weighted pick favouring the #1 and #2 ranked targets decisively, falling
    // through the shortlist if the chosen offer cannot proceed.
    let r = rng.f64();
    let idx = if r < 0.50 || free.len() == 1 {
        0
    } else if r < 0.78 || free.len() == 2 {
        1.min(free.len() - 1)
    } else {
        (rng.range_u32(2, free.len() as u32 - 1) as usize).min(free.len() - 1)
    };
    for offset in 0..free.len() {
        let (pid, kind) = free[(idx + offset) % free.len()];
        if ai_offer(world, career, club, pid, kind, rng).is_ok() {
            break;
        }
    }
}

/// A club asked to look at a player (a scout's report or an agent's pitch):
/// the AI director bids if the player fits the budget and the calendar.
#[doc(hidden)]
pub fn ai_bid(world: &mut World, career: &mut Career, club: Id, player_id: Id) -> Result<(), String> {
    if user_runs(career, club) {
        return Err("you run that club's signings yourself".into());
    }
    let p = world.player(player_id).ok_or("unknown player")?.clone();
    if p.club_id == Some(club) {
        return Err("he already plays there".into());
    }
    if p.loan.is_some() {
        return Err("he is currently on loan".into());
    }
    if busy(career, player_id) || career.market.deals.iter().any(|d| d.open() && d.player_id == player_id && d.to == club) {
        return Err("he is already in talks".into());
    }
    let today = career.date;
    let window = window_closes_now(career).is_some();
    let seniors = world.squad(club).filter(|q| q.squad == SquadRole::Senior).count();
    if seniors >= MAX_SENIORS() && (!window || !can_ai_make_room(world, career, club)) {
        return Err("their senior squad is full".into());
    }
    if matches!(super::extra::registration::permit(world, career, club, &p), super::extra::registration::Permit::Refused(_)) {
        return Err("he would not get a work permit".into());
    }
    if super::extra::registration::registration_fit(world, career, club, &p).is_none() {
        return Err("they have no foreign registration slot available".into());
    }
    let price = asking_price_for(world, career, &p, club).min(binding_fee(world, career, &p, club).unwrap_or(i64::MAX));
    let budget = available_transfer_budget(world, career, club);
    let fees_blocked = super::extra::fairplay::club_embargo(career, club).is_some()
        || super::extra::clubhouse::club_takeover_freeze(career, club).is_some();
    let kind = match p.club_id {
        None => DealKind::Free,
        // In the window a club that would start him pays a fee now if it can.
        Some(_) if pre_contract_allowed_for(world, &p, club, today) => {
            if window && f64::from(p.ability) >= first_eleven_level(world, club) && price <= budget && (!fees_blocked || price <= 0) {
                DealKind::Permanent
            } else {
                DealKind::PreContract
            }
        }
        Some(_) if window => DealKind::Permanent,
        Some(_) => return Err("the transfer window is shut".into()),
    };
    let tier = club_tier(world, club);
    let cur_wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
    let wage_need = super::economy::going_wage(world, club, tier, p.ability).max(cur_wage * 110 / 100);
    if wage_need > available_wage_room(world, career, club) {
        return Err("there is no room in the wage budget".into());
    }
    let cost = match kind {
        DealKind::Permanent => price,
        DealKind::PreContract => u24_training_compensation(world, &p, p.club_id),
        _ => 0,
    };
    if cost > 0 {
        if let Some(d) = super::extra::fairplay::club_embargo(career, club) {
            return Err(format!("the club may not pay transfer fees until {d}"));
        }
        if let Some(d) = super::extra::clubhouse::club_takeover_freeze(career, club) {
            return Err(format!("paid signings are frozen during takeover talks until {d}"));
        }
        if cost > budget {
            return Err("his price is beyond the budget".into());
        }
    }
    let mut rng = career.rng(&format!("bid-{club}-{player_id}"));
    ai_offer(world, career, club, player_id, kind, &mut rng)
}

/// An AI club's offer for a player, through to completion or a walk-out.
fn ai_offer(world: &mut World, career: &mut Career, club: Id, pid: Id, kind: DealKind, rng: &mut Rng) -> Result<(), String> {
    let today = career.date;
    let player = world.player(pid).ok_or("unknown player")?.clone();
    if kind != DealKind::Loan {
        player_interest(world, career, club, &player)?;
    } else if let Some(from) = player.club_id {
        super::extra::registration::loan_check(world, &player, from, club)?;
    }
    let limit = buyer_limit(world, career, club, &player);
    let identity = club_identity(world, club);
    let budget = available_transfer_budget(world, career, club).max(0);
    let listed = career.market.listed.contains(&pid);
    let age = world.age(&player.person);
    let offer = match kind {
        DealKind::Permanent => {
            let asking = asking_price_for(world, career, &player, club);
            let opening = round_fee((asking as f64 * rng.uniform(0.78, 0.96)).min(limit as f64));
            // A release clause (or a buy-back it holds) within what the club
            // would pay: it pays that in one payment, and the seller has no say.
            let offer = match binding_fee(world, career, &player, club) {
                Some(b) if b <= limit => Offer::fee(b),
                _ => {
                    // Reject £0 or derisory permanent bids for valued contracted players.
                    if asking > 0 {
                        let min_credible = round_fee((asking as f64 * 0.35).max(5_000.0));
                        if opening <= 0 || opening < min_credible {
                            return Err("cannot afford a credible permanent offer".into());
                        }
                    }
                    let mut o = Offer::fee(opening);
                    // On unlisted targets, cash-tight or savvy buyers structure deals
                    // with instalments and/or a sell-on clause for young talent.
                    if !listed {
                        if (opening > budget * 65 / 100 || identity == ClubIdentity::BargainHunter) && rng.chance(0.55) {
                            o.installments = if opening > budget * 80 / 100 { 3 } else { 2 };
                        }
                        if age <= 23 && player.hidden.potential >= player.ability + 5 && rng.chance(0.55) {
                            o.sell_on_pct = if rng.chance(0.5) { 15 } else { 10 };
                        }
                    }
                    o
                }
            };
            if asking > 0 && offer.fee <= 0 {
                return Err("cannot submit a zero-fee bid for a contracted player".into());
            }
            offer
        }
        DealKind::Loan => {
            let loan_listed = career.market.loan_listed.contains(&pid);
            let asking = asking_price_for(world, career, &player, club);
            let want_option = !loan_listed && age <= 24 && matches!(identity, ClubIdentity::BargainHunter | ClubIdentity::Developer) && rng.chance(0.45);
            Offer {
                fee: 0,
                installments: 1,
                sell_on_pct: 0,
                buy_back_fee: None,
                loan_until: Some(Date::new(today.year + i32::from(today.month >= 7), 6, 30)),
                loan_wage_pct: if loan_listed { 50 } else { 75 },
                option_to_buy: want_option.then_some(asking),
                mandatory_buy: None,
                vs_parent: None,
                vs_parent_fee: None,
            }
        }
        _ => Offer::fee(0),
    };
    ai_submit_offer(world, career, club, &player, kind, offer, rng)
}

/// Submits a constructed AI `offer`, enforcing fee embargoes/freezes and
/// routing binding clauses, user-seller prompts, or AI-to-AI scheduling.
fn ai_submit_offer(
    world: &mut World,
    career: &mut Career,
    club: Id,
    player: &Player,
    kind: DealKind,
    offer: Offer,
    rng: &mut Rng,
) -> Result<(), String> {
    if committed_fee(kind, &offer) + deal_extra_fee(world, kind, player.id, player.club_id) > 0 {
        if let Some(d) = super::extra::fairplay::club_embargo(career, club) {
            return Err(format!("the club may not pay transfer fees until {d}"));
        }
        if let Some(d) = super::extra::clubhouse::club_takeover_freeze(career, club) {
            return Err(format!("paid signings are frozen during takeover talks until {d}"));
        }
    }
    let binding = kind == DealKind::Permanent && offer.installments <= 1 && binding_fee(world, career, player, club).is_some_and(|b| offer.fee >= b);
    let id = new_deal(world, career, player, club, kind, offer.clone());
    let seller = player.club_id;
    if binding && seller == Some(career.club_id) && career.seat.at_club() {
        let buyer = club_name(world, Some(club));
        let fee = offer.fee;
        let is_bb = career.market.buy_back.get(&player.id).is_some_and(|&(h, f)| h == club && fee >= f);
        let clause_label = if is_bb { "buy-back clause" } else { "release clause" };
        let title_prefix = if is_bb { "Buy-back clause triggered" } else { "Release clause triggered" };
        let text = format!(
            "{buyer} have met the {} {clause_label} in {}'s contract. The club cannot stop it: he is now talking to them about personal terms.",
            money(fee),
            player.person.full_name()
        );
        if let Ok(d) = deal_mut(career, id) {
            d.note = text.clone();
        }
        career.message("Director of football", &format!("{title_prefix}: {}", player.person.full_name()), text);
    }
    if !binding && matches!(kind, DealKind::Permanent | DealKind::Loan) && seller.map(|s| user_runs(career, s)).unwrap_or(false) {
        // A bid for one of the player's own: wait for the answer.
        let buyer = club_name(world, Some(club));
        let desc = describe_offer(&offer, kind);
        let text = if kind == DealKind::Loan {
            format!("{buyer} have proposed a {desc} for {} until the end of the season.", player.person.full_name())
        } else {
            format!(
                "{buyer} have bid {desc} for {}. Answer from the Transfers screen within {BID_PATIENCE} days.",
                player.person.full_name(),
                BID_PATIENCE = BID_PATIENCE()
            )
        };
        if let Ok(d) = deal_mut(career, id) {
            d.stage = Stage::AwaitingUser;
            d.note = text.clone();
        }
        career.message("Director of football", &format!("Bid for {}", player.person.full_name()), text);
        return Ok(());
    }
    // AI against AI: the talks take days, a step every few days, and finish
    // the same day only on deadline day.
    schedule(career, id, rng);
    run_due(world, career, id, rng);
    Ok(())
}

/// Processes queued follow-up bids where an AI buyer returns with an improved
/// structured offer after the user rejected an earlier bid.
fn process_follow_ups(world: &mut World, career: &mut Career) {
    let today = career.date;
    let mut ready = Vec::new();
    let mut keep = Vec::new();
    for f in std::mem::take(&mut career.market.follow_ups) {
        if f.due <= today {
            ready.push(f);
        } else {
            keep.push(f);
        }
    }
    career.market.follow_ups = keep;
    for f in ready {
        if !user_runs(career, career.club_id) {
            continue;
        }
        let Some(player) = world.player(f.player_id).cloned() else { continue };
        if player.club_id != Some(career.club_id) || player.loan.is_some() {
            continue;
        }
        if busy(career, f.player_id) || career.market.deals.iter().any(|d| d.open() && d.player_id == f.player_id && d.to == f.buyer) {
            continue;
        }
        if super::extra::fairplay::club_embargo(career, f.buyer).is_some()
            || super::extra::clubhouse::club_takeover_freeze(career, f.buyer).is_some()
            || matches!(super::extra::registration::permit(world, career, f.buyer, &player), super::extra::registration::Permit::Refused(_))
            || super::extra::registration::registration_fit(world, career, f.buyer, &player).is_none()
        {
            continue;
        }
        if player_interest(world, career, f.buyer, &player).is_err() {
            continue;
        }
        let seniors = world.squad(f.buyer).filter(|q| q.squad == SquadRole::Senior).count();
        if seniors >= MAX_SENIORS() && !can_ai_make_room(world, career, f.buyer) {
            continue;
        }
        let tier = club_tier(world, f.buyer);
        let cur_wage = player.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
        let wage_need = super::economy::going_wage(world, f.buyer, tier, player.ability).max(cur_wage * 110 / 100);
        if wage_need > available_wage_room(world, career, f.buyer) {
            continue;
        }
        let avail_tb = available_transfer_budget(world, career, f.buyer).max(0);
        let limit = buyer_limit(world, career, f.buyer, &player);
        if limit <= f.last_fee * 104 / 100 {
            continue;
        }
        let clause = binding_fee(world, career, &player, f.buyer);
        let mut step_fee = if f.attempt >= 2 {
            limit
        } else {
            round_fee((f.last_fee as f64 + (limit - f.last_fee) as f64 * 0.65).min(limit as f64))
        };
        if let Some(b) = clause {
            if b <= limit && step_fee > b {
                step_fee = b;
            }
        }
        if step_fee <= f.last_fee || step_fee > avail_tb {
            continue;
        }
        let triggering_clause = clause.is_some_and(|b| step_fee >= b);
        let mut offer = Offer::fee(step_fee);
        let age = world.age(&player.person);
        if !triggering_clause && !career.market.listed.contains(&player.id) {
            if step_fee > avail_tb * 65 / 100 {
                offer.installments = 2;
            }
            if age <= 24 {
                offer.sell_on_pct = if f.attempt >= 2 { 15 } else { 10 };
            }
        }
        let binding = offer.installments <= 1 && triggering_clause;
        let deal_id = new_deal(world, career, &player, f.buyer, DealKind::Permanent, offer.clone());
        let buyer = club_name(world, Some(f.buyer));
        let desc = describe_offer(&offer, DealKind::Permanent);
        if binding {
            let text = format!("{buyer} have returned and met the {} release clause for {}!", money(offer.fee), player.person.full_name());
            if let Ok(d) = deal_mut(career, deal_id) {
                d.note = text.clone();
            }
            career.message("Director of football", &format!("Release clause met: {}", player.person.full_name()), text);
            let mut rng = career.rng(&format!("followup-bind-{deal_id}"));
            schedule(career, deal_id, &mut rng);
            run_due(world, career, deal_id, &mut rng);
        } else {
            let ordinal = if f.attempt >= 2 { "final, improved" } else { "improved" };
            let text = format!(
                "{buyer} have come back with an {ordinal} bid of {desc} for {}. Answer from the Transfers screen within {BID_PATIENCE} days.",
                player.person.full_name(),
                BID_PATIENCE = BID_PATIENCE()
            );
            if let Ok(d) = deal_mut(career, deal_id) {
                d.stage = Stage::AwaitingUser;
                d.rounds = f.attempt;
                d.note = text.clone();
            }
            career.message("Director of football", &format!("Improved bid for {}", player.person.full_name()), text);
            // On a big escalated bid, the buying club's DoF or manager reaches out by phone too.
            if let Some(rep) = world
                .club_staff(f.buyer)
                .find(|s| matches!(s.role, StaffRole::DirectorOfFootball | StaffRole::Manager))
            {
                let call_reason = format!(
                    "We've tabled an {ordinal} offer of {desc} for {}. Let's talk and get a deal done.",
                    player.person.full_name()
                );
                crate::talk::initiative::ask(
                    world,
                    career,
                    crate::talk::initiative::Ask::new(
                        crate::talk::Who::Staff(rep.id),
                        crate::talk::comms::Subject::Transfer,
                        &call_reason,
                        format!("clubrep-esc-{}-{}", f.buyer, player.id),
                    )
                    .method(crate::talk::comms::Method::Phone)
                    .days(3),
                );
            }
        }
    }
}

/// Scores how attractive a competing PersonalTerms offer is to `player`.
/// Used to settle simultaneous bidding wars and hijacks.
fn offer_appeal(world: &World, career: &Career, player: &Player, d: &Deal) -> f64 {
    let club = world.club(d.to);
    let rep = club.map(|c| f64::from(c.reputation)).unwrap_or(50.0);
    let in_euro = career.season.euro.iter().any(|c| c.entrants.contains(&d.to));
    let euro = if in_euro { 7.0 } else { 0.0 };
    let role_bonus = match d.terms.as_ref().or(d.demand.as_ref()).map(|t| t.role).unwrap_or_else(|| role_at(world, d.to, player)) {
        Role::Star => 10.0,
        Role::Key => 7.0,
        Role::Regular => 4.0,
        Role::Rotation => 1.0,
        _ => -3.0,
    };
    let dem_wage = d.demand.as_ref().map(|t| t.wage_weekly).unwrap_or(1).max(1) as f64;
    let off_wage = d.terms.as_ref().or(d.demand.as_ref()).map(|t| t.wage_weekly).unwrap_or(1) as f64;
    let wage_score = ((off_wage / dem_wage) - 1.0) * 25.0;
    let home = club.is_some_and(|c| !c.nation.is_empty() && c.nation == player.person.nationality);
    let talk_bonus = if d.to == career.club_id {
        let boost = f64::from(career.talk.interest_boost(player.id));
        let trust = f64::from(crate::talk::relations::get(world, career, crate::talk::Who::Player(player.id), crate::talk::Who::User).trust);
        boost * 0.8 + (trust * 0.15).clamp(-5.0, 8.0)
    } else {
        0.0
    };
    rep + euro + role_bonus + wage_score + if home { 4.0 } else { 0.0 } + talk_bonus
}

/// Evaluates whether `rival` can legitimately hijack a user permanent bid of
/// `user_fee` for `player`, returning the rival's concrete fee if eligible.
#[doc(hidden)]
pub fn gazump_rival_fee(world: &World, career: &Career, player: &Player, rival: Id, user_fee: i64) -> Option<i64> {
    if rival == career.club_id || Some(rival) == player.club_id || player.loan.is_some() {
        return None;
    }
    let c = world.club(rival)?;
    let our_rep = world.club(career.club_id).map(|u| u.reputation).unwrap_or(50);
    if c.reputation < our_rep.saturating_sub(2) {
        return None;
    }
    if career.market.deals.iter().any(|x| x.open() && x.player_id == player.id && x.to == rival) {
        return None;
    }
    if super::extra::fairplay::club_embargo(career, rival).is_some()
        || super::extra::clubhouse::club_takeover_freeze(career, rival).is_some()
    {
        return None;
    }
    let seniors = ranked_seniors(world, rival);
    if seniors.len() >= MAX_SENIORS() && !can_ai_make_room(world, career, rival) {
        return None;
    }
    if player.position == Position::GK && seniors.iter().filter(|q| q.position == Position::GK).count() >= 3 {
        return None;
    }
    let avail_tb = available_transfer_budget(world, career, rival).max(0);
    let n = seniors.len().clamp(1, 11);
    let level = seniors.iter().take(n).map(|q| f64::from(q.ability)).sum::<f64>() / n as f64;
    let rep_level = (f64::from(c.reputation) - 4.0).clamp(50.0, 86.0);
    let (need_pos, _, _) = need_position_for_club(career, rival, &seniors, level, rep_level, avail_tb)?;
    if player.position != need_pos && !player.other_positions.contains(&need_pos) {
        return None;
    }
    let ask = asking_price_for(world, career, player, rival);
    let raw_fee = user_fee.max(ask);
    let clause = binding_fee(world, career, player, rival);
    let fee = match clause {
        Some(b) => raw_fee.min(b),
        None => raw_fee,
    };
    let limit = buyer_limit(world, career, rival, player);
    if fee <= 0 || fee > limit || fee > avail_tb {
        return None;
    }
    let cur_wage = player.contract.as_ref().map(|k| k.wage_weekly).unwrap_or(0);
    let wage_need = super::economy::going_wage(world, rival, c.tier, player.ability).max(cur_wage * 110 / 100);
    if wage_need > available_wage_room(world, career, rival) {
        return None;
    }
    if matches!(super::extra::registration::permit(world, career, rival, player), super::extra::registration::Permit::Refused(_)) {
        return None;
    }
    if super::extra::registration::registration_fit(world, career, rival, player).is_none() {
        return None;
    }
    if player_interest(world, career, rival, player).is_err() {
        return None;
    }
    let offer = Offer::fee(fee);
    let binding = clause.is_some_and(|b| fee >= b);
    if !binding && !matches!(seller_reply(world, career, player, &offer, DealKind::Permanent, 0, 0, rival), ClubReply::Accept) {
        return None;
    }
    Some(fee)
}

/// When a user's permanent deal is accepted by the selling club, a richer
/// rival with a positional need may swoop in to hijack the transfer (especially
/// if scouting leaks drew press heat).
fn maybe_gazump(world: &mut World, career: &mut Career, deal_id: u32) {
    let Some(d) = career.market.deals.iter().find(|x| x.id == deal_id).cloned() else { return };
    if d.to != career.club_id || d.kind != DealKind::Permanent || window_closes_now(career).is_none() {
        return;
    }
    let Some(player) = world.player(d.player_id).cloned() else { return };
    let heat = super::scouting::price_heat(career, player.id);
    let chance = if heat > 1.01 { 0.22 } else if player.ability >= 72 { 0.09 } else { 0.04 };
    let mut rng = career.rng(&format!("gazump-{deal_id}-{}", career.date));
    if !rng.chance(chance) {
        return;
    }
    let mut rivals: Vec<(Id, i64)> = world
        .clubs
        .iter()
        .filter_map(|c| gazump_rival_fee(world, career, &player, c.id, d.offer.fee).map(|fee| (c.id, fee)))
        .collect();
    if rivals.is_empty() {
        return;
    }
    rng.shuffle(&mut rivals);
    let (hijacker, fee) = rivals[0];
    let hijack_id = new_deal(world, career, &player, hijacker, DealKind::Permanent, Offer::fee(fee));
    if open_terms(world, career, hijack_id).is_ok() {
        let today = career.date;
        let deadline = if is_deadline_day(today) { today } else { today.add_days(2) };
        let matched = fee == d.offer.fee;
        if let Ok(hd) = deal_mut(career, hijack_id) {
            hd.ai_next = Some(deadline);
            hd.note = if matched {
                format!("Late hijack bid matching {}.", money(fee))
            } else {
                format!("Late hijack bid of {}.", money(fee))
            };
        }
        let rname = club_name(world, Some(hijacker));
        let pname = player.person.full_name();
        let text = if matched {
            format!(
                "{rname} have swooped in and matched your {} bid for {pname}! Agree personal terms quickly—or pitch him personally—before they hijack the deal.",
                money(fee)
            )
        } else {
            format!(
                "{rname} have swooped in with a {} bid for {pname}! Agree personal terms quickly—or pitch him personally—before they hijack the deal.",
                money(fee)
            )
        };
        career.message("Director of football", &format!("Hijack alert: {pname}"), text.clone());
        crate::career::news::press(world, career, "Transfer Desk", &text, vec![career.club_id, hijacker], vec![player.id]);
    }
}

/// Sets the day of a deal's next step: one to four days on, never after the
/// window shuts for a deal that needs the window (except when held open for an
/// active affiliate first-option matching window).
fn schedule(career: &mut Career, deal_id: u32, rng: &mut Rng) {
    let today = career.date;
    let close = window_closes_now(career);
    let fo_hold = career
        .extra
        .clubhouse
        .first_options
        .iter()
        .find(|f| f.rival_deal_id == deal_id)
        .map(|f| f.expires.add_days(1));
    let mut next = today.add_days(i64::from(rng.range_u32(1, 4)));
    if let Ok(d) = deal_mut(career, deal_id) {
        if matches!(d.kind, DealKind::Permanent | DealKind::Loan) {
            if let Some(close) = close {
                next = next.min(close);
            }
        }
        if let Some(hold) = fo_hold {
            next = next.max(hold);
        }
        d.ai_next = Some(next);
        d.updated = today;
    }
}

/// Runs a deal's steps that are due today.
fn run_due(world: &mut World, career: &mut Career, deal_id: u32, rng: &mut Rng) {
    for _ in 0..8 {
        let today = career.date;
        let due = career.market.deals.iter().find(|d| d.id == deal_id).is_some_and(|d| d.open() && d.ai_next.is_some_and(|n| n <= today));
        if !due {
            return;
        }
        ai_step(world, career, deal_id, rng);
    }
}

/// One step of talks between AI clubs: a round of haggling over the fee,
/// then personal terms (including bidding-war player choice), medical and the move.
fn ai_step(world: &mut World, career: &mut Career, deal_id: u32, rng: &mut Rng) {
    let Some(d) = career.market.deals.iter().find(|d| d.id == deal_id).cloned() else { return };
    let Some(player) = world.player(d.player_id).cloned() else {
        collapse(career, deal_id, "The player is no longer available.".into());
        return;
    };
    let still_there = match d.kind {
        DealKind::Free => player.club_id.is_none(),
        _ => player.club_id == d.from && player.loan.is_none(),
    };
    if !still_there {
        collapse(career, deal_id, "The player moved elsewhere first.".into());
        return;
    }
    // Only collapse if another club has already finalized an Agreed deal.
    if career.market.deals.iter().any(|o| o.id != deal_id && o.open() && o.player_id == d.player_id && o.stage == Stage::Agreed) {
        collapse(career, deal_id, "Another club agreed a deal first.".into());
        return;
    }
    match d.stage {
        Stage::ClubTalks if d.from.is_some() && matches!(d.kind, DealKind::Permanent | DealKind::Loan) => {
            let limit = buyer_limit(world, career, d.to, &player);
            match seller_reply(world, career, &player, &d.offer, d.kind, d.rounds, d.rounds, d.to) {
                ClubReply::Accept => {
                    if open_terms(world, career, deal_id).is_ok() {
                        schedule(career, deal_id, rng);
                    }
                }
                ClubReply::Counter(c) => {
                    if d.kind == DealKind::Loan {
                        if c.loan_wage_pct > 80 || d.rounds >= 4 {
                            collapse(career, deal_id, "Too expensive.".into());
                            return;
                        }
                        if let Ok(deal) = deal_mut(career, deal_id) {
                            deal.offer = c;
                            deal.rounds += 1;
                        }
                    } else if c.fee <= limit && d.rounds < 4 {
                        if let Ok(deal) = deal_mut(career, deal_id) {
                            deal.offer = c;
                            deal.rounds += 1;
                        }
                    } else if d.rounds < 3 && limit > 0 && c.fee <= limit * 109 / 100 {
                        let mut counter = c;
                        counter.fee = limit;
                        if let Ok(deal) = deal_mut(career, deal_id) {
                            deal.offer = counter;
                            deal.rounds += 1;
                        }
                    } else {
                        collapse(career, deal_id, "Too expensive.".into());
                        return;
                    }
                    schedule(career, deal_id, rng);
                }
                ClubReply::Reject(why) => collapse(career, deal_id, why),
            }
        }
        Stage::ClubTalks => {
            // A free agent or a pre-contract: straight to personal terms.
            if open_terms(world, career, deal_id).is_ok() {
                schedule(career, deal_id, rng);
            }
        }
        Stage::PersonalTerms => {
            // Bidding war: if multiple AI clubs have accepted offers in PersonalTerms,
            // let the player choose the most appealing project!
            let rivals_in_terms: Vec<Deal> = career
                .market
                .deals
                .iter()
                .filter(|o| o.open() && o.player_id == d.player_id && o.stage == Stage::PersonalTerms && o.to != career.club_id)
                .cloned()
                .collect();
            let chosen_id = if rivals_in_terms.len() >= 2 {
                let mut scored: Vec<(f64, u32, Id)> = rivals_in_terms
                    .iter()
                    .map(|x| (offer_appeal(world, career, &player, x), x.id, x.to))
                    .collect();
                scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                let win_id = scored[0].1;
                let win_club = club_name(world, Some(scored[0].2));
                let loser_club = club_name(world, Some(scored[1].2));
                let pname = player.person.full_name();
                for &(_, lid, _) in scored.iter().skip(1) {
                    collapse(career, lid, format!("{pname} chose {win_club} in a bidding war."));
                }
                let story = format!("{pname} chose {win_club} over {loser_club} after both clubs had bids accepted.");
                crate::career::news::press(world, career, "Transfer Desk", &story, vec![scored[0].2, scored[1].2], vec![player.id]);
                win_id
            } else {
                deal_id
            };
            if let Ok(deal) = deal_mut(career, chosen_id) {
                deal.ai_next = None;
            }
            let _ = ai_terms(world, career, chosen_id);
        }
        _ => {
            if let Ok(deal) = deal_mut(career, deal_id) {
                deal.ai_next = None;
            }
        }
    }
}

/// Fee agreed: an AI buyer offers the player what he asks if it can, then
/// medical and completion.
fn ai_finish(world: &mut World, career: &mut Career, deal_id: u32) -> Result<(), String> {
    open_terms(world, career, deal_id)?;
    ai_terms(world, career, deal_id)
}

/// Personal terms for an AI buyer: it offers what the player asks if it
/// can, then medical and completion.
fn ai_terms(world: &mut World, career: &mut Career, deal_id: u32) -> Result<(), String> {
    let d = career.market.deals.iter().find(|d| d.id == deal_id).ok_or("unknown deal")?.clone();
    let terms = d.demand.clone().ok_or("no demand")?;
    let player = world.player(d.player_id).ok_or("player gone")?.clone();
    if d.kind != DealKind::Loan && player_interest(world, career, d.to, &player).is_err() {
        collapse(career, deal_id, format!("{} would not agree terms.", player.person.full_name()));
        notify(world, career, &d, "Move off", format!("{} turned down {}.", player.person.full_name(), club_name(world, Some(d.to))));
        return Ok(());
    }
    let extra_fee = deal_extra_fee(world, d.kind, d.player_id, d.from);
    if let Err(why) = can_afford_finances(world, career, d.to, d.kind, &d.offer, Some(&terms), d.agent_fee, extra_fee) {
        collapse(career, deal_id, why);
        return Ok(());
    }
    let seniors = world.squad(d.to).filter(|p| p.squad == SquadRole::Senior).count();
    if seniors >= MAX_SENIORS() && (user_runs(career, d.to) || !can_ai_make_room(world, career, d.to)) {
        collapse(
            career,
            deal_id,
            format!("The squad is full ({MAX_SENIORS} senior players). Sell or release someone first.", MAX_SENIORS = MAX_SENIORS()),
        );
        return Ok(());
    }
    if let Some(who) = person_decides(world, career, &player) {
        // The player (or his agent) is the user: wait for the answer.
        let text = format!(
            "{} have agreed a fee and offer {} {} a week for {} years, with a {} signing bonus. Answer from the {} screen.",
            club_name(world, Some(d.to)),
            player.person.full_name(),
            money(terms.wage_weekly),
            terms.years,
            money(terms.signing_bonus),
            who
        );
        let today = career.date;
        let deal = deal_mut(career, deal_id)?;
        deal.note = text.clone();
        deal.updated = today;
        career.message(&club_name(world, Some(d.to)), &format!("Offer for {}", player.person.full_name()), text);
        career.role.wake = true;
        return Ok(());
    }
    deal_mut(career, deal_id)?.terms = Some(terms);
    agree(world, career, deal_id)
}

/// The screen where the user answers personal terms for this player, if
/// the user is the player or his agent.
fn person_decides(world: &World, career: &Career, player: &Player) -> Option<&'static str> {
    use super::roles::PersonSeat;
    match career.seat.person? {
        PersonSeat::Footballer { id } if id == player.id => {
            // A footballer with an agent of his own leaves it to the agent
            // only when the agent is the user, which cannot also be true.
            let _ = world;
            Some("Career")
        }
        PersonSeat::Agent { id } if player.agent_id == Some(id) => Some("Clients"),
        _ => None,
    }
}

/// The user's answer to personal terms, as the player or his agent. An
/// ask above the offer is taken if the club can stretch to it.
pub fn answer_terms(world: &mut World, career: &mut Career, deal_id: u32, accept: bool, wage_ask: Option<i64>) -> Result<String, String> {
    let d = career.market.deals.iter().find(|d| d.id == deal_id).ok_or("unknown deal")?.clone();
    let player = world.player(d.player_id).ok_or("player gone")?.clone();
    if d.stage != Stage::PersonalTerms || d.ai_next.is_some() || person_decides(world, career, &player).is_none() {
        return Err("there is nothing to answer on this deal".into());
    }
    let name = player.person.full_name();
    let club = club_name(world, Some(d.to));
    if !accept {
        collapse(career, deal_id, format!("{name} turned the move down."));
        return Ok(format!("You turned down {club}."));
    }
    let mut terms = d.demand.clone().ok_or("no offer")?;
    if let Some(ask) = wage_ask.filter(|a| *a > terms.wage_weekly) {
        // The club's hidden ceiling: more for a player it rates.
        let mut rng = career.rng(&format!("ceiling-{deal_id}"));
        let ceiling = (terms.wage_weekly as f64 * rng.uniform(1.08, 1.3)) as i64;
        let mut stretched = terms.clone();
        stretched.wage_weekly = ask;
        let extra_fee = deal_extra_fee(world, d.kind, d.player_id, d.from);
        if ask > ceiling || can_afford_finances(world, career, d.to, d.kind, &d.offer, Some(&stretched), d.agent_fee, extra_fee).is_err() {
            let rounds = d.terms_rounds + 1;
            let today = career.date;
            let deal = deal_mut(career, deal_id)?;
            deal.terms_rounds = rounds;
            deal.updated = today;
            if rounds >= 3 {
                collapse(career, deal_id, format!("{club} walked away over the wage."));
                return Ok(format!("{club} would not go that high and have walked away."));
            }
            return Ok(format!("{club} will not pay {} a week. Their offer of {} stands.", money(ask), money(terms.wage_weekly)));
        }
        terms.wage_weekly = ask;
    }
    let deal = deal_mut(career, deal_id)?;
    deal.terms = Some(terms.clone());
    deal.demand = Some(terms);
    agree(world, career, deal_id)?;
    let note = career.market.deals.iter().find(|x| x.id == deal_id).map(|x| x.note.clone()).unwrap_or_default();
    Ok(if note.is_empty() { format!("{name} has agreed terms with {club}.") } else { note })
}

/// The position a club most needs to fill or improve.
pub fn squad_need(world: &World, club: Id) -> Option<Position> {
    let seniors = ranked_seniors(world, club);
    need_position(&seniors, first_eleven_level(world, club)).map(|(p, _)| p)
}

/// Formation-, injury-, budget-, and domino-aware squad need for a specific club.
/// Returns `(position, is_upgrade, starter_ability)`.
fn need_position_for_club(career: &Career, club: Id, seniors: &[&Player], level: f64, target_level: f64, budget: i64) -> Option<(Position, bool, f64)> {
    const MAX_SENIOR_GKS: usize = 3;
    let today = career.date;
    let senior_gks = seniors.iter().filter(|p| p.position == Position::GK).count();
    // 1. Domino replacement priority: a club that just sold a top-14 player hunts a replacement.
    if let Some(pending) = career.market.pending_needs.get(&club) {
        if let Some(&(pos, _)) = pending.iter().find(|&&(pos, exp)| exp >= today && (pos != Position::GK || senior_gks < MAX_SENIOR_GKS)) {
            return Some((pos, true, (level - 2.0).max(40.0)));
        }
    }
    // 2. Build positional quotas from the club's actual formation slots, excluding
    //    long-term injured seniors (28+ days out) so injury crises trigger cover.
    let available: Vec<&Player> = seniors
        .iter()
        .copied()
        .filter(|p| career.players.get(&p.id).is_none_or(|st| st.injury_days < 28))
        .collect();
    let Some(cs) = career.clubs.get(&club) else {
        return need_position(&available, level).map(|(p, u)| (p, u, level));
    };
    let mut slot_counts: BTreeMap<Position, i32> = BTreeMap::new();
    for slot in cs.tactic.slots() {
        *slot_counts.entry(slot.position).or_insert(0) += 1;
    }
    if slot_counts.is_empty() {
        return need_position(&available, level).map(|(p, u)| (p, u, level));
    }
    let mut wanted: Vec<(Position, i32, i32)> = Vec::new();
    for (pos, starters) in slot_counts {
        let depth = match pos {
            Position::GK => 2,
            Position::CB => (starters * 2).clamp(3, 5),
            _ => (starters * 2).clamp(2, 4),
        };
        wanted.push((pos, depth, starters));
    }
    let gaps: Vec<(Position, i32)> = wanted
        .iter()
        .map(|&(pos, n, _)| (pos, available.iter().filter(|p| p.position == pos).count() as i32 - n))
        .collect();
    if let Some(&(pos, gap)) = gaps.iter().min_by_key(|(_, g)| *g) {
        if gap < 0 && (pos != Position::GK || senior_gks < MAX_SENIOR_GKS) {
            return Some((pos, false, level));
        }
    }
    // Wealthy clubs (and hollowed-out giants below their reputation bracket)
    // actively upgrade their weakest starting slot instead of idling when the
    // XI happens to be evenly mediocre or evenly balanced.
    let upgrade_ceiling = if budget >= 100_000_000 {
        (level + 1.0).max(target_level).min(89.0)
    } else if budget >= 10_000_000 {
        (level - 3.0).max(target_level.min(86.0))
    } else {
        level - 3.0
    };
    let mut weakest: Option<(Position, f64)> = None;
    for &(pos, _, starters) in &wanted {
        if pos == Position::GK && senior_gks >= MAX_SENIOR_GKS {
            continue;
        }
        let mut by_pos: Vec<f64> = available.iter().filter(|p| p.position == pos).map(|p| f64::from(p.ability)).collect();
        by_pos.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let slot_idx = (starters.max(1) as usize) - 1;
        let starter_ability = by_pos.get(slot_idx).copied().unwrap_or(0.0);
        if starter_ability < upgrade_ceiling && weakest.map(|(_, b)| starter_ability < b).unwrap_or(true) {
            weakest = Some((pos, starter_ability));
        }
    }
    weakest.map(|(p, best)| (p, true, best))
}

fn need_position(seniors: &[&Player], level: f64) -> Option<(Position, bool)> {
    use Position::*;
    const MAX_SENIOR_GKS: usize = 3;
    let senior_gks = seniors.iter().filter(|p| p.position == GK).count();
    let wanted = [(GK, 2), (CB, 4), (LB, 2), (RB, 2), (DM, 2), (CM, 4), (LW, 2), (RW, 2), (AM, 1), (ST, 3)];
    let gaps: Vec<(Position, i32)> = wanted.iter().map(|&(pos, n)| (pos, seniors.iter().filter(|p| p.position == pos).count() as i32 - n)).collect();
    if let Some(&(pos, gap)) = gaps.iter().min_by_key(|(_, g)| *g) {
        if gap < 0 && (pos != GK || senior_gks < MAX_SENIOR_GKS) {
            return Some((pos, false));
        }
    }
    // Squad is covered: upgrade the weakest first-choice position.
    let mut weakest: Option<(Position, f64)> = None;
    for &(pos, _) in &wanted {
        if pos == GK && senior_gks >= MAX_SENIOR_GKS {
            continue;
        }
        let best = seniors.iter().filter(|p| p.position == pos).map(|p| f64::from(p.ability)).fold(0.0, f64::max);
        if best < level - 3.0 && weakest.map(|(_, b)| best < b).unwrap_or(true) {
            weakest = Some((pos, best));
        }
    }
    weakest.map(|(p, _)| (p, true))
}

// ------------------------------------------------------------------ views

#[derive(Debug, Clone, Serialize)]
pub struct MarketPlayer {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub position: Position,
    pub club_id: Option<Id>,
    pub club: String,
    pub tier: Option<u8>,
    pub ability_lo: u8,
    pub ability_hi: u8,
    pub potential: Option<(u8, u8)>,
    pub value: i64,
    pub wage: i64,
    pub contract_expires: Option<Date>,
    pub listed: bool,
    pub loan_listed: bool,
    pub on_loan: bool,
    pub shortlisted: bool,
}

/// The market value the club can see. For its own players that is the real
/// one; for anyone else it is worked out from the ability and potential its
/// scouts have seen, so an unscouted youngster's value does not give his
/// hidden potential away.
pub fn seen_value(world: &World, career: &Career, p: &Player, (lo, hi, pot): (u8, u8, Option<(u8, u8)>)) -> i64 {
    let own = p.club_id == Some(career.club_id) || p.loan.as_ref().is_some_and(|l| l.parent_id == career.club_id);
    let real = p.value as f64 * career.market.inflation;
    if own {
        return real as i64;
    }
    let age = world.age(&p.person);
    let ability = ((u16::from(lo) + u16::from(hi)) / 2) as u8;
    let potential = pot.map(|(a, b)| ((u16::from(a) + u16::from(b)) / 2) as u8).unwrap_or(ability).max(ability);
    let truth = crate::worldgen::market_value(p.ability, p.hidden.potential.max(p.ability), age).max(1) as f64;
    let seen = crate::worldgen::market_value(ability, potential, age) as f64;
    round_fee(real * seen / truth)
}

pub(crate) fn market_player_with(
    world: &World,
    career: &Career,
    p: &Player,
    (lo, hi, pot): (u8, u8, Option<(u8, u8)>),
    shown: i64,
    shortlisted: bool,
) -> MarketPlayer {
    MarketPlayer {
        id: p.id,
        name: p.person.full_name(),
        age: world.age(&p.person),
        position: p.position,
        club_id: p.club_id,
        club: club_name(world, p.club_id),
        tier: p.club_id.and_then(|c| world.club(c)).map(|c| c.tier),
        ability_lo: lo,
        ability_hi: hi,
        potential: pot,
        value: shown,
        wage: p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0),
        contract_expires: p.contract.as_ref().map(|c| c.expires),
        listed: career.market.listed.contains(&p.id),
        loan_listed: career.market.loan_listed.contains(&p.id),
        on_loan: p.loan.is_some(),
        shortlisted,
    }
}

pub fn market_player(world: &World, career: &Career, p: &Player) -> MarketPlayer {
    let est = known_ability(world, career, p);
    let shown = seen_value(world, career, p, est);
    market_player_with(world, career, p, est, shown, career.market.shortlist.contains(&p.id))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Search {
    pub name: Option<String>,
    pub position: Option<Position>,
    pub min_age: Option<u32>,
    pub max_age: Option<u32>,
    pub max_value: Option<i64>,
    pub tier: Option<u8>,
    pub min_ability: Option<u8>,
    pub free_agents: bool,
    pub listed_only: bool,
    pub shortlist: bool,
}

pub fn search(world: &World, career: &Career, s: &Search) -> Vec<MarketPlayer> {
    crate::model::squad_index::with(world, || {
        let ctx = super::recruit::EstimateCtx::new(world, career);
        let name = s.name.as_ref().map(|n| n.to_lowercase()).filter(|n| !n.is_empty());
        let mut cands: Vec<(u16, Id, usize, (u8, u8, Option<(u8, u8)>), i64)> = Vec::new();
        for (idx, p) in world.players.iter().enumerate() {
            if p.club_id == Some(career.club_id) {
                continue;
            }
            if s.shortlist && !ctx.is_shortlisted(p.id) {
                continue;
            }
            if s.free_agents && p.club_id.is_some() {
                continue;
            }
            if s.listed_only && !career.market.listed.contains(&p.id) && !career.market.loan_listed.contains(&p.id) {
                continue;
            }
            if s.position.is_some_and(|pos| p.position != pos) {
                continue;
            }
            if s.tier.is_some_and(|t| !p.club_id.and_then(|c| world.club(c)).is_some_and(|c| c.tier == t)) {
                continue;
            }
            let age = world.age(&p.person);
            if s.min_age.is_some_and(|a| age < a) || s.max_age.is_some_and(|a| age > a) {
                continue;
            }
            if name.as_deref().is_some_and(|n| !p.person.full_name().to_lowercase().contains(n)) {
                continue;
            }
            let est = ctx.estimate(world, career, p);
            if s.min_ability.is_some_and(|a| est.1 < a) {
                continue;
            }
            let shown = seen_value(world, career, p, est);
            if s.max_value.is_some_and(|v| shown > v) {
                continue;
            }
            cands.push((u16::from(est.0) + u16::from(est.1), p.id, idx, est, shown));
        }
        cands.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        cands.truncate(200);
        cands
            .into_iter()
            .map(|(_, _, idx, est, shown)| {
                let p = &world.players[idx];
                market_player_with(world, career, p, est, shown, ctx.is_shortlisted(p.id))
            })
            .collect()
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct DealView {
    #[serde(flatten)]
    pub deal: Deal,
    pub from_name: String,
    pub to_name: String,
    pub incoming: bool,
    pub binding: bool,
    pub player: Option<MarketPlayer>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NewsView {
    #[serde(flatten)]
    pub news: News,
    pub from_name: String,
    pub to_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarketView {
    pub window_open: bool,
    pub window_closes: Option<Date>,
    pub window_opens: Date,
    pub transfer_budget: i64,
    pub wage_budget: i64,
    pub wage_room: i64,
    pub can_trade: bool,
    pub inflation: f64,
    pub deals: Vec<DealView>,
    pub news: Vec<NewsView>,
    pub installments_owed: i64,
    pub installments_due_to_us: i64,
}

pub fn view(world: &World, career: &Career) -> MarketView {
    let club = career.club_id;
    let c = world.club(club);
    let today = career.date;
    let deal_view = |d: &Deal| {
        let player = world.player(d.player_id);
        let binding = d.stage == Stage::AwaitingUser
            && d.kind == DealKind::Permanent
            && d.offer.installments <= 1
            && player.and_then(|p| binding_fee(world, career, p, d.to)).is_some_and(|b| d.offer.fee >= b);
        DealView {
            deal: d.clone(),
            from_name: club_name(world, d.from),
            to_name: club_name(world, Some(d.to)),
            incoming: d.from == Some(club),
            binding,
            player: player.map(|p| market_player(world, career, p)),
        }
    };
    let mut deals: Vec<DealView> = career
        .market
        .deals
        .iter()
        .filter(|d| d.to == club || d.from == Some(club))
        .filter(|d| d.open() || d.updated.days_until(today) <= 14)
        .map(deal_view)
        .collect();
    deals.sort_by(|a, b| a.deal.open().cmp(&b.deal.open()).reverse().then(b.deal.updated.cmp(&a.deal.updated)));
    let news = career
        .market
        .news
        .iter()
        .rev()
        .take(150)
        .map(|n| NewsView { news: n.clone(), from_name: club_name(world, n.from), to_name: club_name(world, n.to) })
        .collect();
    let closes = window_closes_now(career);
    MarketView {
        window_open: closes.is_some(),
        window_closes: closes,
        window_opens: next_window_opens_now(career),
        transfer_budget: c.map(|c| c.finances.transfer_budget).unwrap_or(0) - reserved_budget(world, career, club),
        wage_budget: c.map(|c| c.finances.wage_budget_weekly).unwrap_or(0),
        wage_room: available_wage_room(world, career, club),
        can_trade: career.seat.trades() && !career.sacked,
        inflation: career.market.inflation,
        deals,
        news,
        installments_owed: career.market.installments.iter().filter(|i| i.from == club).map(|i| i.amount).sum(),
        installments_due_to_us: career.market.installments.iter().filter(|i| i.to == club).map(|i| i.amount).sum(),
    }
}

/// Best TAC1 tactical role fit for a player in the user's current formation.
#[derive(Debug, Clone, Serialize)]
pub struct TacticalFit {
    pub formation: String,
    pub best_role: String,
    pub fit_score: u8,
    pub in_formation: bool,
    pub dislikes_role: bool,
}

/// Quick squad-depth & wage anchor for comparing a target against the user's squad.
#[derive(Debug, Clone, Serialize)]
pub struct SquadFit {
    pub same_pos_count: usize,
    pub best_ability: Option<u8>,
    pub highest_wage: i64,
}

/// Negotiator representing another club for transfer talks.
#[derive(Debug, Clone, Serialize)]
pub struct ClubRepInfo {
    pub club_id: Id,
    pub name: String,
    pub role: String,
}

/// Club advisor (DoF / Chief Scout / Finance Director) available to consult in the Transfer War Room.
#[derive(Debug, Clone, Serialize)]
pub struct ConsultStaff {
    pub id: Id,
    pub name: String,
    pub role: String,
    pub whereabouts: Option<String>,
}

/// Evaluates how well `player` fits the user's current TAC1 formation roles.
pub fn tac1_role_fit_for_club(world: &World, career: &Career, player: &Player) -> Option<TacticalFit> {
    let cs = career.clubs.get(&career.club_id)?;
    let tactic = &cs.tactic;
    let slots = tactic.slots();
    let plans = tactic.slot_plans();
    let disliked = crate::tactics::roles::dislikes(player);

    let mut best_in: Option<(crate::tactics::roles::Role, u8)> = None;
    for (slot, plan) in slots.iter().zip(plans.iter()) {
        let natural = slot.position == player.position;
        let secondary = player.other_positions.contains(&slot.position);
        if !natural && !secondary {
            continue;
        }
        let raw = crate::tactics::roles::role_rating(player, plan.role);
        let score = if natural { raw } else { raw.saturating_sub(6) };
        if best_in.map_or(true, |(_, s)| score > s) {
            best_in = Some((plan.role, score));
        }
    }

    if let Some((role, score)) = best_in {
        return Some(TacticalFit {
            formation: tactic.formation.clone(),
            best_role: role.info().name.to_string(),
            fit_score: score,
            in_formation: true,
            dislikes_role: disliked.contains(&role),
        });
    }

    // Position is not in the current formation — fall back to best natural TAC1 role.
    let best_nat = crate::tactics::roles::roles_for(player.position)
        .into_iter()
        .map(|r| (r, crate::tactics::roles::role_rating(player, r)))
        .max_by_key(|(_, s)| *s)?;
    let _ = world;
    Some(TacticalFit {
        formation: tactic.formation.clone(),
        best_role: best_nat.0.info().name.to_string(),
        fit_score: best_nat.1,
        in_formation: false,
        dislikes_role: disliked.contains(&best_nat.0),
    })
}

/// Everything the player screen needs to start talks for one player.
#[derive(Debug, Clone, Serialize)]
pub struct Prospect {
    pub player: MarketPlayer,
    pub enquiry: Option<Enquiry>,
    pub enquiry_error: Option<String>,
    pub scout_ready: Option<Date>,
    /// One of the club's own players the manager may open contract talks with.
    pub can_renew: bool,
    /// Why he will not talk about a new contract now, if he will not.
    pub renew_blocker: Option<String>,
    pub own: bool,
    pub loan: Option<Loan>,
    /// User's club transfer budget & weekly wage room for live financial impact preview.
    pub transfer_budget: i64,
    pub wage_room: i64,
    /// True when direct player talks are officially permitted (free agent, Bosman, or accepted fee).
    pub has_permission: bool,
    /// Selling club's transfer negotiator (for calling the club rep directly).
    pub club_rep: Option<ClubRepInfo>,
    /// Key club staff (DoF, Chief Scout, Finance Director) available to consult in the War Room.
    pub consult_staff: Vec<ConsultStaff>,
    /// Player's best TAC1 role fit in the user's current formation.
    pub tactical_fit: Option<TacticalFit>,
    /// User's squad depth at this position and current highest earner.
    pub squad_fit: SquadFit,
    /// Active asking-price adjustment (%) from club-rep talks or tapping-up leaks.
    pub fee_adj_pct: i8,
    /// Active transfer eagerness boost from recruitment talks or role pitching.
    pub interest_boost: i8,
}

pub fn prospect(world: &World, career: &Career, player_id: Id) -> Result<Prospect, String> {
    let p = world.player(player_id).ok_or("unknown player")?;
    // `own` is true for any player currently in the club's squad, including
    // loaned-in players (so the UI shows the loan option-to-buy controls
    // instead of treating them as external transfer targets).
    let own = p.club_id == Some(career.club_id);
    let can_renew = own && p.loan.is_none();
    let (enquiry, enquiry_error) = if own || !career.seat.trades() {
        (None, None)
    } else {
        match enquire(world, career, player_id) {
            Ok(e) => (Some(e), None),
            Err(e) => (None, Some(e)),
        }
    };
    let transfer_budget = world.club(career.club_id).map(|c| c.finances.transfer_budget).unwrap_or(0) - reserved_budget(world, career, career.club_id);
    let wr = available_wage_room(world, career, career.club_id);
    let has_permission = crate::talk::chat::external_approach_legal(world, career, player_id);

    let parent_club = p.loan.as_ref().map(|l| l.parent_id).or(p.club_id);
    let club_rep = parent_club.filter(|&cid| cid != career.club_id).and_then(|cid| {
        let who = crate::talk::club_rep_for(world, cid)?;
        Some(ClubRepInfo {
            club_id: cid,
            name: crate::talk::name(world, career, who),
            role: crate::talk::role_text(world, career, who),
        })
    });

    // Pick up to 3 relevant War Room advisors at the user's club: DoF/TD, Chief Scout/Scout, Finance/CEO.
    let now_min = crate::talk::whereabouts::current_minute(career);
    let mut consult_staff = Vec::new();
    let buckets: &[&[crate::model::StaffRole]] = &[
        &[crate::model::StaffRole::DirectorOfFootball, crate::model::StaffRole::TechnicalDirector],
        &[crate::model::StaffRole::ChiefScout, crate::model::StaffRole::RecruitmentAnalyst, crate::model::StaffRole::Scout],
        &[crate::model::StaffRole::FinanceDirector, crate::model::StaffRole::ChiefExecutive],
    ];
    for roles in buckets {
        if let Some(s) = roles
            .iter()
            .find_map(|r| world.staff.iter().find(|s| s.club_id == Some(career.club_id) && s.role == *r))
        {
            let wb = crate::talk::whereabouts::whereabouts(world, career, crate::talk::Who::Staff(s.id), now_min).map(|w| w.doing);
            consult_staff.push(ConsultStaff {
                id: s.id,
                name: s.person.full_name(),
                role: s.role.title().to_string(),
                whereabouts: wb,
            });
        }
    }

    let same_pos: Vec<&Player> = world
        .squad(career.club_id)
        .filter(|q| q.squad == SquadRole::Senior && q.position == p.position)
        .collect();
    let highest_wage = world
        .squad(career.club_id)
        .filter_map(|q| q.contract.as_ref().map(|c| c.wage_weekly))
        .max()
        .unwrap_or(0);
    let squad_fit = SquadFit {
        same_pos_count: same_pos.len(),
        best_ability: same_pos.iter().map(|q| q.ability).max(),
        highest_wage,
    };

    Ok(Prospect {
        player: market_player(world, career, p),
        enquiry,
        enquiry_error,
        scout_ready: career
            .market
            .scouting
            .iter()
            .find(|r| r.player_id == player_id && r.ready > career.date)
            .map(|r| r.ready),
        can_renew: can_renew && career.seat.trades(),
        renew_blocker: if can_renew && career.seat.trades() { renewal_blocker(world, career, player_id) } else { None },
        own,
        loan: p.loan.clone(),
        transfer_budget,
        wage_room: wr,
        has_permission,
        club_rep,
        consult_staff,
        tactical_fit: tac1_role_fit_for_club(world, career, p),
        squad_fit,
        fee_adj_pct: career.talk.fee_adj(player_id),
        interest_boost: career.talk.interest_boost(player_id),
    })
}

// ---------------------------------------------------------------- Transfer Deadline Day

/// True on the final day of either transfer window (31 August or 31 January).
pub fn is_deadline_day(date: Date) -> bool {
    (date.month == 8 && date.day == 31) || (date.month == 1 && date.day == 31)
}

fn deadline_hour(career: &Career) -> u8 {
    match career.market.deadline_clock {
        Some((d, h)) if d == career.date => h.clamp(9, 23),
        _ => 9,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DeadlineDayView {
    pub date: Date,
    pub is_deadline: bool,
    pub window_name: String,
    /// Current clock hour, 9..=23 (23 = window shut).
    pub hour: u8,
    pub closed: bool,
    pub transfer_budget: i64,
    pub wage_room: i64,
    pub open_deals: Vec<DealView>,
    pub recent_moves: Vec<NewsView>,
    pub agent_tips: Vec<MarketPlayer>,
    pub ticker: Vec<String>,
}

pub fn deadline_day_view(world: &World, career: &Career, _hour: u8, ticker: Vec<String>) -> DeadlineDayView {
    let today = career.date;
    let club = career.club_id;
    let is_deadline = is_deadline_day(today);
    let hour = if is_deadline { deadline_hour(career) } else { 23 };
    let window_name = if today.month == 1 { "Winter Transfer Window" } else { "Summer Transfer Window" }.to_string();
    let mv = view(world, career);
    let budget = mv.transfer_budget.max(0);
    // Agent tips: listed, expiring, or FFP fire-sale affordable players outside your club.
    let mut tips: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| {
            p.club_id != Some(club)
                && p.loan.is_none()
                && (career.market.listed.contains(&p.id)
                    || p.club_id.is_none()
                    || pre_contract_allowed_for(world, p, club, today)
                    || p.club_id.is_some_and(|cid| is_ffp_stressed(world, career, cid)))
                && asking_price_for(world, career, p, club) <= budget.max(500_000)
        })
        .collect();
    tips.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.value.cmp(&b.value)));
    tips.truncate(10);
    DeadlineDayView {
        date: today,
        is_deadline,
        window_name,
        hour,
        closed: !is_deadline || hour >= 23,
        transfer_budget: mv.transfer_budget,
        wage_room: mv.wage_room,
        open_deals: mv.deals.into_iter().filter(|d| matches!(d.deal.stage, Stage::ClubTalks | Stage::AwaitingUser | Stage::PersonalTerms | Stage::Agreed)).collect(),
        recent_moves: mv.news.into_iter().take(20).collect(),
        agent_tips: tips.into_iter().map(|p| market_player(world, career, p)).collect(),
        ticker,
    }
}

/// Simulates one frantic hour of Transfer Deadline Day (extra AI deals + potential late bids).
pub fn deadline_day_step(world: &mut World, career: &mut Career, _hour: u8) -> DeadlineDayView {
    let today = career.date;
    if !is_deadline_day(today) {
        return deadline_day_view(world, career, 23, vec!["Deadline Day is only active on 31 August and 31 January.".into()]);
    }
    let cur = deadline_hour(career);
    if cur >= 23 {
        return deadline_day_view(world, career, 23, vec!["23:00 — The transfer window is already closed.".into()]);
    }
    let next_hour = cur.saturating_add(1).min(23);
    career.market.deadline_clock = Some((today, next_hour));
    let moves_before = career.market.news.len();
    let deals_before = career.market.deals.len();
    // Run a distinct hourly burst of AI transfer activity on Deadline Day
    // without replaying daily side effects (installments, inbox alerts, etc.).
    if next_hour < 23 {
        let due: Vec<u32> = career
            .market
            .deals
            .iter()
            .filter(|d| d.stage == Stage::Agreed && d.completes.map(|c| c <= today).unwrap_or(false) && d.kind != DealKind::PreContract)
            .map(|d| d.id)
            .collect();
        for id in due {
            complete(world, career, id);
        }
        process_follow_ups(world, career);
        run_ai_activity(world, career, &format!("deadline-{next_hour}"), Some(0.08));
    }
    let mut ticker = Vec::new();
    for n in career.market.news.iter().skip(moves_before) {
        let to = club_name(world, n.to);
        let fee_str = if n.fee > 0 { format!(" for {}", money(n.fee)) } else { " (free/loan)".into() };
        ticker.push(format!("{:02}:00 — DONE DEAL: {} joins {}{}", next_hour, n.player_name, to, fee_str));
    }
    for d in career.market.deals.iter().skip(deals_before) {
        if d.from == Some(career.club_id) && d.stage == Stage::AwaitingUser {
            let buyer = club_name(world, Some(d.to));
            let desc = describe_offer(&d.offer, d.kind);
            ticker.push(format!(
                "{:02}:00 — BREAKING: {} submit a late {} bid for {}!",
                next_hour,
                buyer,
                desc,
                d.player_name
            ));
        }
    }
    if ticker.is_empty() {
        ticker.push(if next_hour >= 23 {
            "23:00 — SLAM! The transfer window is officially closed.".into()
        } else {
            format!("{:02}:00 — Agents working the phones across the leagues; clubs weighing late approaches.", next_hour)
        });
    }
    deadline_day_view(world, career, next_hour, ticker)
}
