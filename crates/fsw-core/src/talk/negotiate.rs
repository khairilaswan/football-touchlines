//! Contract negotiation: drafts, offers, counteroffers, deadlines and a
//! final decision that can wait.
//!
//! A negotiation covers a new contract for one of the club's own players or
//! personal terms in a transfer at the contract stage. The club keeps a
//! draft it can change without sending; each offer it sends gets an answer
//! from the player's side straight away (accept, a counteroffer that stands
//! until a deadline, or walking away). A counteroffer, or terms the agent
//! has agreed, wait for the player's signature until the deadline, so the
//! final decision can be made later. Missing a deadline lets the talks
//! lapse.

use serde::{Deserialize, Serialize};

use super::{name, relations, Who};
use crate::career::market::{self, DealKind, Role, Stage, Terms};
use crate::career::Career;
use crate::date::Date;
use crate::model::{ContractTerms, Id, Position, World};

const KEEP: usize = 40;
crate::knobs! {
    KNOBS in "negotiate", group "transfers", section "Negotiation";
    /// Offers the agent will look at before giving up.
    MAX_ROUNDS: usize = 5;
    /// The largest loyalty bonus a contract can carry, in weeks of its wage.
    pub LOYALTY_CAP_WEEKS: i64 = 52;
    /// What a release clause the player asked for loses in his eyes when the
    /// club writes in a bigger fee: nothing at his figure, all of it at this
    /// many times his figure (or more).
    pub RELEASE_SIZE_LIMIT: f64 = 2.0;
}

/// What the player's side knows about the club when it weighs an offer:
/// his position (for bonuses), what his image is worth, and whether a
/// promotion rise or a relegation cut could ever come into play there.
#[derive(Debug, Clone, Copy)]
pub struct Ctx {
    pub pos: Position,
    pub image_weekly: f64,
    /// 0 when the club cannot be promoted (top division), else 1.
    pub promotion: f64,
    /// 0 when the club cannot be relegated (bottom division), else 1.
    pub relegation: f64,
}

impl Ctx {
    pub fn of(world: &World, club: Id, player: Id) -> Ctx {
        let p = world.player(player);
        let c = world.club(club);
        let tier = c.map(|c| c.tier).unwrap_or(1);
        let lowest = c.and_then(|c| world.clubs.iter().filter(|o| o.nation == c.nation).map(|o| o.tier).max()).unwrap_or(tier);
        Ctx {
            pos: p.map(|p| p.position).unwrap_or(Position::CM),
            image_weekly: p.map(|p| crate::career::extra::contracts::image_weekly(world, p)).unwrap_or(0.0),
            promotion: if tier > 1 { 1.0 } else { 0.0 },
            relegation: if tier < lowest { 1.0 } else { 0.0 },
        }
    }
}

/// How much more than the starting wage a contract pays on average, with
/// the yearly rise compounding on each anniversary (a deal of `years`
/// years gets `years - 1` rises).
pub fn rise_factor(pct: u8, years: u8) -> f64 {
    let n = years.max(1);
    let r = 1.0 + f64::from(pct) / 100.0;
    (0..n).map(|k| r.powi(i32::from(k))).sum::<f64>() / f64::from(n)
}

/// How much of a wanted release clause the offered one leaves: 1 when the
/// fee is at or below the asked figure (or absent from the ask), falling to
/// 0 at `RELEASE_SIZE_LIMIT` times it; none offered also counts as 0.
fn clause_kept(ask: Option<i64>, offer: Option<i64>) -> f64 {
    match (ask, offer) {
        (None, _) => 1.0,
        (Some(_), None) => 0.0,
        (Some(a), Some(o)) => {
            let over = o as f64 / a.max(1) as f64 - 1.0;
            (1.0 - over.max(0.0) / (RELEASE_SIZE_LIMIT() - 1.0).max(0.01)).clamp(0.0, 1.0)
        }
    }
}

/// Everything in a contract offer. Match bonuses are paid after each match,
/// image rights monthly, the yearly rise on each anniversary of the deal and
/// the loyalty bonus when the contract ends (see `extra::contracts`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Package {
    pub wage_weekly: i64,
    pub years: u8,
    pub signing_bonus: i64,
    #[serde(default)]
    pub release_clause: Option<i64>,
    pub role: Role,
    /// Paid for each appearance.
    #[serde(default)]
    pub appearance_fee: i64,
    /// Paid for each goal.
    #[serde(default)]
    pub goal_bonus: i64,
    /// Wage rise each year, percent.
    #[serde(default)]
    pub yearly_rise_pct: u8,
    /// Paid if he sees the contract out.
    #[serde(default)]
    pub loyalty_bonus: i64,
    /// Paid for each assist.
    #[serde(default)]
    pub assist_bonus: i64,
    /// Paid for each clean sheet he plays most of.
    #[serde(default)]
    pub clean_sheet_bonus: i64,
    /// Paid by the club to the player's agent when the contract is signed.
    #[serde(default)]
    pub agent_fee: i64,
    /// Share of his image-rights value the player keeps, percent (paid monthly by the club).
    #[serde(default)]
    pub image_rights_pct: u8,
    /// Wage rise if the club is promoted, percent.
    #[serde(default)]
    pub promotion_rise_pct: u8,
    /// Wage cut if the club is relegated, percent.
    #[serde(default)]
    pub relegation_cut_pct: u8,
    /// A release fee only clubs abroad may pay.
    #[serde(default)]
    pub release_foreign: Option<i64>,
    /// A release fee only clubs in a higher division may pay.
    #[serde(default)]
    pub release_higher: Option<i64>,
    /// Extra years the club may add at the end.
    #[serde(default)]
    pub club_option_years: u8,
    /// Extra years the player may add at the end.
    #[serde(default)]
    pub player_option_years: u8,
    /// A release fee any club may pay once the club is relegated.
    #[serde(default)]
    pub relegation_release: Option<i64>,
}

impl Package {
    pub fn from_terms(t: &Terms) -> Package {
        Package {
            wage_weekly: t.wage_weekly,
            years: t.years,
            signing_bonus: t.signing_bonus,
            release_clause: t.release_clause,
            role: t.role,
            appearance_fee: 0,
            goal_bonus: 0,
            yearly_rise_pct: 0,
            loyalty_bonus: 0,
            assist_bonus: 0,
            clean_sheet_bonus: 0,
            agent_fee: 0,
            image_rights_pct: 0,
            promotion_rise_pct: 0,
            relegation_cut_pct: 0,
            release_foreign: None,
            release_higher: None,
            club_option_years: 0,
            player_option_years: 0,
            relegation_release: t.relegation_release,
        }
    }
    /// The bonuses a signed contract keeps.
    pub fn bonuses(&self) -> ContractTerms {
        ContractTerms {
            appearance_bonus: self.appearance_fee,
            goal_bonus: self.goal_bonus,
            assist_bonus: self.assist_bonus,
            clean_sheet_bonus: self.clean_sheet_bonus,
            yearly_rise_pct: self.yearly_rise_pct,
            loyalty_bonus: self.loyalty_bonus,
            clauses: crate::model::ContractClauses {
                promotion_rise_pct: self.promotion_rise_pct,
                relegation_cut_pct: self.relegation_cut_pct,
                release_foreign: self.release_foreign,
                release_higher_division: self.release_higher,
                release_on_relegation: self.relegation_release,
                club_option_years: self.club_option_years,
                player_option_years: self.player_option_years,
                image_rights_pct: self.image_rights_pct,
                ..Default::default()
            },
            ..Default::default()
        }
    }
    pub fn terms(&self) -> Terms {
        Terms {
            wage_weekly: self.wage_weekly,
            years: self.years,
            signing_bonus: self.signing_bonus,
            release_clause: self.release_clause,
            relegation_release: self.relegation_release,
            appearance_bonus: self.appearance_fee,
            goal_bonus: self.goal_bonus,
            role: self.role,
        }
    }
    fn check(&self) -> Result<(), String> {
        if !(1..=5).contains(&self.years) {
            return Err("A contract runs 1 to 5 years.".into());
        }
        if self.wage_weekly < 0 || self.signing_bonus < 0 || self.appearance_fee < 0 || self.goal_bonus < 0 || self.loyalty_bonus < 0 {
            return Err("Money in a contract cannot be negative.".into());
        }
        if self.yearly_rise_pct > 25 {
            return Err("A yearly rise is at most 25%.".into());
        }
        if self.release_clause.is_some_and(|c| c <= 0) || self.release_foreign.is_some_and(|c| c <= 0) || self.release_higher.is_some_and(|c| c <= 0)
            || self.relegation_release.is_some_and(|c| c <= 0)
        {
            return Err("A release clause must be a positive fee.".into());
        }
        if self.assist_bonus < 0 || self.clean_sheet_bonus < 0 || self.agent_fee < 0 {
            return Err("Money in a contract cannot be negative.".into());
        }
        if self.image_rights_pct > 60 {
            return Err("A player keeps at most 60% of his image rights.".into());
        }
        if self.promotion_rise_pct > 100 || self.relegation_cut_pct > 75 {
            return Err("A promotion rise is at most 100% and a relegation cut at most 75%.".into());
        }
        if self.club_option_years > 2 || self.player_option_years > 2 {
            return Err("An option adds at most 2 years.".into());
        }
        if self.loyalty_bonus > self.wage_weekly.max(0) * LOYALTY_CAP_WEEKS() {
            return Err(format!("A loyalty bonus is at most {} weeks of the wage.", LOYALTY_CAP_WEEKS()));
        }
        Ok(())
    }
    /// Plain words: "£12K/wk, 3 years, £50K signing-on".
    pub fn summary(&self) -> String {
        let mut s = format!("{}/wk for {} year{}", market::money(self.wage_weekly), self.years, if self.years == 1 { "" } else { "s" });
        if self.signing_bonus > 0 {
            s.push_str(&format!(", {} signing-on", market::money(self.signing_bonus)));
        }
        if self.appearance_fee > 0 {
            s.push_str(&format!(", {} an appearance", market::money(self.appearance_fee)));
        }
        if self.goal_bonus > 0 {
            s.push_str(&format!(", {} a goal", market::money(self.goal_bonus)));
        }
        if self.yearly_rise_pct > 0 {
            s.push_str(&format!(", {}% rise a year", self.yearly_rise_pct));
        }
        if self.loyalty_bonus > 0 {
            s.push_str(&format!(", {} loyalty bonus", market::money(self.loyalty_bonus)));
        }
        if self.assist_bonus > 0 {
            s.push_str(&format!(", {} an assist", market::money(self.assist_bonus)));
        }
        if self.clean_sheet_bonus > 0 {
            s.push_str(&format!(", {} a clean sheet", market::money(self.clean_sheet_bonus)));
        }
        if self.image_rights_pct > 0 {
            s.push_str(&format!(", {}% image rights", self.image_rights_pct));
        }
        if self.promotion_rise_pct > 0 {
            s.push_str(&format!(", {}% rise on promotion", self.promotion_rise_pct));
        }
        if self.relegation_cut_pct > 0 {
            s.push_str(&format!(", {}% cut on relegation", self.relegation_cut_pct));
        }
        if let Some(c) = self.release_clause {
            s.push_str(&format!(", release clause {}", market::money(c)));
        }
        if let Some(c) = self.release_foreign {
            s.push_str(&format!(", {} release clause for clubs abroad", market::money(c)));
        }
        if let Some(c) = self.release_higher {
            s.push_str(&format!(", {} release clause for bigger leagues", market::money(c)));
        }
        if let Some(c) = self.relegation_release {
            s.push_str(&format!(", {} release clause on relegation", market::money(c)));
        }
        if self.club_option_years > 0 {
            s.push_str(&format!(", club option of {} more year{}", self.club_option_years, if self.club_option_years == 1 { "" } else { "s" }));
        }
        if self.player_option_years > 0 {
            s.push_str(&format!(", player option of {} more year{}", self.player_option_years, if self.player_option_years == 1 { "" } else { "s" }));
        }
        if self.agent_fee > 0 {
            s.push_str(&format!(", {} to the agent", market::money(self.agent_fee)));
        }
        s
    }

    /// Everything the contract is expected to cost the club over its length:
    /// wages with rises, the signing-on and agent fees, the loyalty bonus,
    /// expected match bonuses and image-rights payments.
    pub fn total_cost(&self, pos: Position, image_weekly: f64) -> i64 {
        let years = f64::from(self.years.max(1));
        let rise = rise_factor(self.yearly_rise_pct, self.years);
        let weeks = 52.0 * years;
        let apps = share(self.role) * 0.9;
        let bonuses = self.appearance_fee as f64 * apps
            + self.goal_bonus as f64 * apps * goals_a_game(pos)
            + self.assist_bonus as f64 * apps * assists_a_game(pos)
            + self.clean_sheet_bonus as f64 * apps * clean_sheets_a_game(pos);
        let image = image_weekly * f64::from(self.image_rights_pct) / 100.0;
        ((self.wage_weekly as f64 * rise + bonuses + image) * weeks) as i64 + self.signing_bonus + self.agent_fee + self.loyalty_bonus
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum About {
    /// A new contract for one of the club's own players.
    Renewal,
    /// Personal terms in a transfer.
    Transfer { deal: u32 },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Nothing sent yet.
    Draft,
    /// The player's side made a counteroffer that stands until the deadline.
    Countered,
    /// The player's side accepted; it waits for the club's signature.
    Agreed,
    Signed,
    /// The player's side walked away.
    Collapsed,
    /// The deadline passed.
    Expired,
    Withdrawn,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Round {
    pub date: Date,
    /// Sent by the club (true) or the player's side.
    pub club: bool,
    pub package: Package,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Negotiation {
    pub id: u32,
    pub player: Id,
    pub player_name: String,
    /// Who speaks for the player.
    pub rep: Who,
    pub rep_name: String,
    pub about: About,
    pub status: Status,
    /// The club's working draft.
    pub draft: Package,
    /// What the player's side wants now.
    pub ask: Package,
    pub rounds: Vec<Round>,
    /// The ask (or the agreed terms) stands until this day.
    pub deadline: Date,
    pub opened: Date,
    /// The conversation it was opened from.
    #[serde(default)]
    pub conv: Option<u32>,
    /// The latest word from the player's side.
    pub note: String,
}

impl Negotiation {
    pub fn live(&self) -> bool {
        matches!(self.status, Status::Draft | Status::Countered | Status::Agreed)
    }
}

/// A negotiation with what the screen needs alongside it.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    #[serde(flatten)]
    pub neg: Negotiation,
    /// The current contract, for a renewal.
    pub current: Option<Package>,
    /// How far the draft is from the ask, 0 to 100 (100 = would be accepted).
    pub gap: u8,
    pub days_left: i64,
    pub wage_room: i64,
    pub roles: Vec<(Role, String)>,
    /// What the draft would cost the club over the whole contract.
    pub draft_cost: i64,
    /// What the player's side's terms would cost.
    pub ask_cost: i64,
    /// The player's image is worth this much a week (image rights).
    pub image_weekly: i64,
    /// Whether an agent speaks for the player (and wants a fee).
    pub has_agent: bool,
    /// What the agent cares about most, in plain words.
    pub priorities: Vec<String>,
    /// The club's money for fees right now.
    pub transfer_budget: i64,
    /// The most the club can pay upfront (signing-on + agent fee) on a renewal.
    pub renewal_upfront_limit: i64,
    /// Wage limit (available room + stretch) for an incoming transfer signing.
    pub transfer_wage_limit: i64,
    /// Upfront limit (signing-on + agent fee) left after the deal's committed fee.
    pub transfer_upfront_limit: i64,
}

pub fn role_label(r: Role) -> &'static str {
    match r {
        Role::Star => "Star player",
        Role::Key => "Key player",
        Role::Regular => "Regular starter",
        Role::Rotation => "Squad rotation",
        Role::Backup => "Backup",
        Role::Prospect => "Prospect",
    }
}

pub fn view(world: &World, career: &Career, neg: &Negotiation) -> View {
    let current = match neg.about {
        About::Renewal => world.player(neg.player).and_then(|p| p.contract.as_ref()).map(|c| {
            let years = (career.date.days_until(c.expires) / 365).clamp(0, 5) as u8;
            Package {
                wage_weekly: c.wage_weekly,
                years,
                signing_bonus: 0,
                release_clause: c.release_clause,
                role: world.player(neg.player).map(|p| market::role_at(world, career.club_id, p)).unwrap_or(Role::Rotation),
                appearance_fee: c.terms.appearance_bonus,
                goal_bonus: c.terms.goal_bonus,
                yearly_rise_pct: c.terms.yearly_rise_pct,
                loyalty_bonus: c.terms.loyalty_bonus,
                assist_bonus: c.terms.assist_bonus,
                clean_sheet_bonus: c.terms.clean_sheet_bonus,
                agent_fee: 0,
                image_rights_pct: c.terms.clauses.image_rights_pct,
                promotion_rise_pct: c.terms.clauses.promotion_rise_pct,
                relegation_cut_pct: c.terms.clauses.relegation_cut_pct,
                release_foreign: c.terms.clauses.release_foreign,
                release_higher: c.terms.clauses.release_higher_division,
                club_option_years: c.terms.clauses.club_option_years,
                player_option_years: c.terms.clauses.player_option_years,
                relegation_release: c.terms.clauses.release_on_relegation,
            }
        }),
        About::Transfer { .. } => None,
    };
    let ctx = Ctx::of(world, career.club_id, neg.player);
    let (pos, image) = (ctx.pos, ctx.image_weekly);
    let want = wanted(&neg.ask, &neg.draft, &ctx);
    let have = value(&neg.draft, &ctx);
    let gap = if want <= 0.0 { 100 } else { ((have / (want * 0.97)).min(1.0) * 100.0).round() as u8 };
    let avail_tb = market::available_transfer_budget(world, career, career.club_id);
    let balance = world.club(career.club_id).map(|c| c.finances.balance).unwrap_or(0);
    let (transfer_wage_limit, transfer_upfront_limit) = match neg.about {
        About::Transfer { deal } => market::deal_budget_limits(world, career, deal),
        About::Renewal => (market::available_wage_room(world, career, career.club_id).max(0), balance.max(avail_tb).max(0)),
    };
    View {
        neg: neg.clone(),
        current,
        gap,
        days_left: career.date.days_until(neg.deadline),
        wage_room: market::available_wage_room(world, career, career.club_id),
        roles: [Role::Star, Role::Key, Role::Regular, Role::Rotation, Role::Backup, Role::Prospect].into_iter().map(|r| (r, role_label(r).to_string())).collect(),
        draft_cost: neg.draft.total_cost(pos, image),
        ask_cost: neg.ask.total_cost(pos, image),
        image_weekly: image.round() as i64,
        has_agent: matches!(neg.rep, Who::Agent(_)),
        priorities: priorities(world, neg),
        transfer_budget: avail_tb,
        renewal_upfront_limit: balance.max(avail_tb).max(0),
        transfer_wage_limit,
        transfer_upfront_limit,
    }
}

/// What the player's side cares about most, from the agent and the player.
fn priorities(world: &World, neg: &Negotiation) -> Vec<String> {
    let mut v = Vec::new();
    let p = world.player(neg.player);
    if let Who::Agent(a) = neg.rep {
        if let Some(a) = world.agents.iter().find(|x| x.id == a) {
            if a.greed >= 65 {
                v.push(format!("{} is greedy: cutting his fee makes the whole deal harder.", a.person.full_name()));
            } else if a.greed <= 35 {
                v.push(format!("{} is reasonable about his own fee.", a.person.full_name()));
            }
        }
    }
    if let Some(p) = p {
        let h = &p.hidden.personality;
        if h.ambition > 65 {
            v.push("Ambitious: wants a way out if a bigger club comes (a release clause).".into());
        }
        if h.loyalty > 65 {
            v.push("Loyal: values a long contract and a loyalty bonus.".into());
        }
        if neg.ask.image_rights_pct > 0 {
            v.push(format!("Well known: wants to keep {}% of his image rights.", neg.ask.image_rights_pct));
        }
    }
    if neg.ask.release_higher.is_some() {
        v.push("Wants a release clause for clubs in a higher division.".into());
    }
    if v.is_empty() {
        v.push("Mostly about the wage and his role in the squad.".into());
    }
    v
}

// ----------------------------------------------------------------- value

fn share(role: Role) -> f64 {
    match role {
        Role::Star => 0.9,
        Role::Key => 0.82,
        Role::Regular => 0.75,
        Role::Rotation => 0.5,
        Role::Backup => 0.25,
        Role::Prospect => 0.15,
    }
}

fn goals_a_game(pos: Position) -> f64 {
    use Position::*;
    match pos {
        ST => 0.45,
        LW | RW | AM => 0.25,
        CM | DM => 0.08,
        _ => 0.03,
    }
}

fn assists_a_game(pos: Position) -> f64 {
    use Position::*;
    match pos {
        LW | RW | AM => 0.25,
        ST => 0.15,
        CM => 0.12,
        LB | RB | DM => 0.07,
        _ => 0.02,
    }
}

fn clean_sheets_a_game(pos: Position) -> f64 {
    use Position::*;
    match pos {
        GK | CB | LB | RB => 0.3,
        DM => 0.15,
        _ => 0.0,
    }
}

/// What a package is worth to the player, in pounds a week.
pub fn value(p: &Package, ctx: &Ctx) -> f64 {
    let (pos, image_weekly) = (ctx.pos, ctx.image_weekly);
    let years = f64::from(p.years.max(1));
    let weeks = 52.0 * years;
    let rise = rise_factor(p.yearly_rise_pct, p.years);
    let games_a_week = 0.9;
    let apps = share(p.role) * games_a_week;
    let wage = p.wage_weekly as f64 * rise;
    wage + p.appearance_fee as f64 * apps * 0.8
        + p.goal_bonus as f64 * apps * goals_a_game(pos) * 0.7
        + p.assist_bonus as f64 * apps * assists_a_game(pos) * 0.7
        + p.clean_sheet_bonus as f64 * apps * clean_sheets_a_game(pos) * 0.7
        + p.signing_bonus as f64 / weeks
        + p.loyalty_bonus as f64 * 0.6 / weeks
        + image_weekly * f64::from(p.image_rights_pct) / 100.0 * 0.9
        // A wage rise on promotion is worth a little; a cut on relegation
        // costs. Neither counts at a club where it can never happen.
        + wage * (f64::from(p.promotion_rise_pct) * ctx.promotion - f64::from(p.relegation_cut_pct) * ctx.relegation) / 100.0 * 0.12
        // Options: more years at his choice are worth something; at the club's, they cost.
        + wage * (0.015 * f64::from(p.player_option_years) - 0.025 * f64::from(p.club_option_years))
}

/// What the player's side needs an offer to be worth, given how it is shaped.
/// How much the agent leans on his client when his own fee is cut (1 = not at all).
fn agent_lean(ask: &Package, offer: &Package) -> f64 {
    if ask.agent_fee <= 0 {
        return 1.0;
    }
    let short = (1.0 - offer.agent_fee as f64 / ask.agent_fee as f64).clamp(0.0, 1.0);
    1.0 + 0.3 * short
}

fn wanted(ask: &Package, offer: &Package, ctx: &Ctx) -> f64 {
    let mut want = value(ask, ctx);
    // A way out he asked for is worth less the higher the club sets the fee:
    // a clause far above his figure is no way out at all.
    want *= 1.0 + 0.1 * (1.0 - clause_kept(ask.release_clause, offer.release_clause));
    want *= 1.0 + 0.04 * (1.0 - clause_kept(ask.release_foreign, offer.release_foreign));
    want *= 1.0 + 0.05 * (1.0 - clause_kept(ask.release_higher, offer.release_higher));
    want *= 1.0 + 0.04 * (1.0 - clause_kept(ask.relegation_release, offer.relegation_release));
    // The agent leans on his client when his own fee is cut.
    want *= agent_lean(ask, offer);
    if offer.years + 1 < ask.years {
        want *= 1.05;
    }
    // A bigger role than asked for is worth something; a smaller one costs.
    let diff = ask.role as i32 - offer.role as i32;
    want *= 1.0 - 0.03 * f64::from(diff);
    want
}

enum Answer {
    Accept,
    Counter(Package, String),
    Walk(String),
}

fn judge(world: &World, career: &Career, neg: &Negotiation, offer: &Package) -> Answer {
    let ctx = Ctx::of(world, career.club_id, neg.player);
    let want = wanted(&neg.ask, offer, &ctx);
    let have = value(offer, &ctx);
    if have >= want * 0.97 {
        return Answer::Accept;
    }
    let (greed, honesty) = match neg.rep {
        Who::Agent(a) => world.agents.iter().find(|x| x.id == a).map(|x| (x.greed, x.personality.honesty)).unwrap_or((50, 50)),
        _ => (50, 50),
    };
    let sent = neg.rounds.iter().filter(|r| r.club).count();
    // Whether the talks end at all is about the player's own terms; a cut
    // agent's fee makes him harder to please but does not end talks alone.
    let ratio = have / (want / agent_lean(&neg.ask, offer));
    let floor = 0.65 + f64::from(greed) / 1000.0;
    if sent + 1 >= MAX_ROUNDS() || ratio < floor || (ratio < 0.85 && sent >= 3) {
        return Answer::Walk(format!("{} says the offer is too far from what {} wants and ends the talks.", neg.rep_name, neg.player_name));
    }
    // Meet part of the way, keeping the shape of the club's offer.
    let trust = relations::get(world, career, neg.rep, Who::User).trust;
    let give = (0.3 + f64::from(trust.max(0)) / 400.0 + f64::from(100 - greed.min(100)) / 1000.0).clamp(0.2, 0.5);
    let target = have + (want - have) * (1.0 - give);
    let mut next = offer.clone();
    let rise = rise_factor(next.yearly_rise_pct, next.years);
    next.wage_weekly = ((next.wage_weekly as f64 + (target - have) / rise) / 50.0).round() as i64 * 50;
    // The way out he asked for, at no more than his figure.
    for (ask, offer) in [
        (neg.ask.release_clause, &mut next.release_clause),
        (neg.ask.release_foreign, &mut next.release_foreign),
        (neg.ask.release_higher, &mut next.release_higher),
        (neg.ask.relegation_release, &mut next.relegation_release),
    ] {
        if let Some(a) = ask {
            if offer.is_none_or(|o| o > a) {
                *offer = Some(a);
            }
        }
    }
    if next.signing_bonus < neg.ask.signing_bonus * 3 / 4 {
        next.signing_bonus = neg.ask.signing_bonus * 3 / 4;
    }
    // The agent does not give up much of his own fee.
    if next.agent_fee < neg.ask.agent_fee * 9 / 10 {
        next.agent_fee = neg.ask.agent_fee * 9 / 10;
    }
    if neg.ask.release_higher.is_some() && next.release_higher.is_none() {
        next.release_higher = neg.ask.release_higher;
    }
    let honest = if honesty < 35 { " There are other clubs asking, you know." } else { "" };
    let note = format!("{} comes back with {}.{honest}", neg.rep_name, next.summary());
    Answer::Counter(next, note)
}

// ---------------------------------------------------------------- actions

fn find(career: &Career, id: u32) -> Result<usize, String> {
    career.talk.negotiations.iter().position(|n| n.id == id).ok_or_else(|| "no such negotiation".into())
}

fn live(career: &Career, id: u32) -> Result<usize, String> {
    let i = find(career, id)?;
    if !career.talk.negotiations[i].live() {
        return Err("These talks are over.".into());
    }
    Ok(i)
}

fn can_negotiate(career: &Career) -> Result<(), String> {
    if career.sacked {
        return Err("This career is over.".into());
    }
    if !career.seat.trades() {
        return Err("The manager or director of football handles contracts; as owner you set the budgets.".into());
    }
    Ok(())
}

/// Opens contract talks for a player (or returns the open ones).
pub fn open(world: &World, career: &mut Career, player: Id, conv: Option<u32>) -> Result<u32, String> {
    can_negotiate(career)?;
    open_talks(world, career, player, conv)
}

fn open_talks(world: &World, career: &mut Career, player: Id, conv: Option<u32>) -> Result<u32, String> {
    if let Some(n) = career.talk.negotiations.iter_mut().find(|n| n.player == player && n.live()) {
        if conv.is_some() {
            n.conv = conv;
        }
        return Ok(n.id);
    }
    let p = world.player(player).ok_or("unknown player")?;
    let club = career.club_id;
    let today = career.date;
    let (about, ask, deadline) = if p.club_id == Some(club) && p.loan.is_none() {
        if let Some(why) = market::renewal_blocker(world, career, player) {
            return Err(why);
        }
        let dem = market::renewal_demand(world, career, player)?;
        let mut deadline = today.add_days(14);
        if let Some(c) = &p.contract {
            if c.expires < deadline && c.expires > today {
                deadline = c.expires;
            }
        }
        (About::Renewal, Package::from_terms(&dem), deadline)
    } else {
        let d = career
            .market
            .deals
            .iter()
            .find(|d| d.player_id == player && d.to == club && d.stage == Stage::PersonalTerms && d.kind != DealKind::Loan)
            .ok_or("Contract talks need a deal at the personal-terms stage, or one of your own players.")?;
        let dem = d.demand.clone().ok_or("no demand on the deal")?;
        (About::Transfer { deal: d.id }, Package::from_terms(&dem), today.add_days(7))
    };
    let rep = match p.agent_id {
        Some(a) => Who::Agent(a),
        None => Who::Player(player),
    };
    let mut ask = ask;
    shape_ask(world, career, p, about, &mut ask);
    // A first draft a little under the ask, built from the current deal.
    let mut draft = ask.clone();
    let current = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
    draft.wage_weekly = ((ask.wage_weekly as f64 * 0.9).max(current as f64) / 50.0).round() as i64 * 50;
    draft.wage_weekly = draft.wage_weekly.min(ask.wage_weekly);
    draft.signing_bonus = ask.signing_bonus * 3 / 4;
    draft.agent_fee = ask.agent_fee * 3 / 4;
    draft.image_rights_pct = ask.image_rights_pct / 2;
    let id = career.talk.next_neg;
    career.talk.next_neg += 1;
    let rep_name = name(world, career, rep);
    let note = format!("{rep_name} wants {}. That stands until {}.", ask.summary(), super::day_text(deadline));
    career.talk.negotiations.push(Negotiation {
        id,
        player,
        player_name: p.person.full_name(),
        rep,
        rep_name,
        about,
        status: Status::Draft,
        draft,
        ask,
        rounds: vec![],
        deadline,
        opened: today,
        conv,
        note,
    });
    let n = career.talk.negotiations.len();
    if n > KEEP {
        // Drop the oldest finished talks first.
        if let Some(i) = career.talk.negotiations.iter().position(|n| !n.live()) {
            career.talk.negotiations.remove(i);
        }
    }
    if matches!(about, About::Renewal) {
        super::life::resolve_arc(world, career, player, super::life::ArcIntervention::ContractTalk);
    }
    Ok(id)
}

/// What the player's side asks for beyond wage and length: the agent's fee,
/// bonuses that suit the position, image rights for a well-known player and
/// a way out for an ambitious one.
fn shape_ask(world: &World, career: &Career, p: &crate::model::Player, about: About, ask: &mut Package) {
    if p.agent_id.is_some() {
        ask.agent_fee = match about {
            About::Transfer { deal } => career.market.deals.iter().find(|d| d.id == deal).map(|d| d.agent_fee).unwrap_or(0),
            About::Renewal => 0,
        };
        if ask.agent_fee == 0 {
            ask.agent_fee = market::renewal_agent_fee(world, p, ask.wage_weekly);
        }
    }
    let wage = ask.wage_weekly as f64;
    let round = |v: f64| ((v / 50.0).round() as i64) * 50;
    use Position::*;
    match p.position {
        ST | LW | RW | AM => {
            if ask.goal_bonus == 0 {
                ask.goal_bonus = round(wage * 0.08);
            }
            if ask.assist_bonus == 0 && p.position != ST {
                ask.assist_bonus = round(wage * 0.05);
            }
        }
        CM => {
            if ask.assist_bonus == 0 {
                ask.assist_bonus = round(wage * 0.05);
            }
        }
        GK | CB | LB | RB | DM => {
            if ask.clean_sheet_bonus == 0 {
                ask.clean_sheet_bonus = round(wage * 0.06);
            }
        }
    }
    let rep = p.reputation.current.max(p.reputation.world);
    if rep >= 60 {
        ask.image_rights_pct = (((f32::from(rep) - 55.0) * 0.8).round() as u8).clamp(5, 40);
    }
    let tier = p.club_id.and_then(|c| world.club(c)).map(|c| c.tier).unwrap_or(3);
    if p.hidden.personality.ambition > 65 && tier > 1 && ask.release_higher.is_none() {
        ask.release_higher = Some(((p.value.max(100_000) as f64 * 1.6) / 100_000.0).round() as i64 * 100_000);
    }
    if p.hidden.personality.loyalty > 70 && ask.loyalty_bonus == 0 {
        ask.loyalty_bonus = ((wage * 10.0) / 1000.0).round() as i64 * 1000;
    }
}

/// Saves the club's draft without sending it.
pub fn save_draft(career: &mut Career, id: u32, package: Package) -> Result<(), String> {
    let i = live(career, id)?;
    package.check()?;
    career.talk.negotiations[i].draft = package;
    Ok(())
}

/// What happened to an offer, for the chat transcript.
#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub status: Status,
    pub message: String,
}

/// Sends an offer. The answer comes straight away.
pub fn send(world: &World, career: &mut Career, id: u32, package: Package) -> Result<Outcome, String> {
    can_negotiate(career)?;
    send_offer(world, career, id, package)
}

fn send_offer(world: &World, career: &mut Career, id: u32, package: Package) -> Result<Outcome, String> {
    let i = live(career, id)?;
    package.check()?;
    let neg = career.talk.negotiations[i].clone();
    if neg.status == Status::Agreed {
        return Err("Terms are already agreed. Sign them or withdraw.".into());
    }
    if let About::Transfer { deal } = neg.about {
        let ok = career.market.deals.iter().any(|d| d.id == deal && d.stage == Stage::PersonalTerms);
        if !ok {
            career.talk.negotiations[i].status = Status::Withdrawn;
            return Err("That transfer is no longer at the contract stage.".into());
        }
    } else {
        if market::has_pre_contract(career, neg.player) {
            career.talk.negotiations[i].status = Status::Withdrawn;
            return Err(format!("{} has already agreed a pre-contract with another club.", neg.player_name));
        }
        let current = world.player(neg.player).and_then(|p| p.contract.as_ref()).map(|c| c.wage_weekly).unwrap_or(0);
        let extra = (package.wage_weekly - current).max(0);
        let room = market::available_wage_room(world, career, career.club_id);
        if extra > 0 && extra > room {
            return Err(format!("That rise would break the wage budget ({} left).", market::money(room.max(0))));
        }
        market::renewal_upfront_check(world, career, career.club_id, package.signing_bonus, package.agent_fee)?;
    }
    let today = career.date;
    let answer = judge(world, career, &neg, &package);
    let n = &mut career.talk.negotiations[i];
    n.draft = package.clone();
    n.rounds.push(Round { date: today, club: true, package: package.clone(), note: String::new() });
    let out = match answer {
        Answer::Accept => {
            n.status = Status::Agreed;
            n.ask = package.clone();
            n.deadline = today.add_days(7);
            n.note = format!("{} accepts. The terms wait for your signature until {}.", n.rep_name, super::day_text(n.deadline));
            Outcome { status: Status::Agreed, message: n.note.clone() }
        }
        Answer::Counter(next, note) => {
            n.status = Status::Countered;
            let days = 5 + (n.rounds.len() as i64 % 3) * 2;
            n.deadline = today.add_days(days);
            n.note = format!("{note} The offer stands until {}.", super::day_text(n.deadline));
            n.ask = next.clone();
            n.rounds.push(Round { date: today, club: false, package: next, note: note.clone() });
            Outcome { status: Status::Countered, message: n.note.clone() }
        }
        Answer::Walk(why) => {
            n.status = Status::Collapsed;
            n.note = why.clone();
            Outcome { status: Status::Collapsed, message: why }
        }
    };
    // Each round hardens a renewal a little, as before.
    if neg.about == About::Renewal && out.status == Status::Countered {
        let r = career.market.renewal_rounds.entry(neg.player).or_insert(0);
        *r = (*r + 1).min(2);
    }
    if out.status == Status::Collapsed {
        match neg.about {
            About::Renewal => {
                career.market.renewal_rounds.insert(neg.player, 3);
            }
            // The player walking out of personal terms ends the move.
            About::Transfer { deal } => market::collapse(career, deal, out.message.clone()),
        }
        relations::adjust(career, neg.rep, Who::User, -3, 0, 0);
    }
    Ok(out)
}

/// Signs: the agreed terms, or the latest counteroffer.
pub fn sign(world: &mut World, career: &mut Career, id: u32) -> Result<Outcome, String> {
    can_negotiate(career)?;
    sign_talks(world, career, id)
}

fn sign_talks(world: &mut World, career: &mut Career, id: u32) -> Result<Outcome, String> {
    let i = live(career, id)?;
    let neg = career.talk.negotiations[i].clone();
    if neg.status == Status::Draft {
        return Err("Send an offer first.".into());
    }
    if neg.about == About::Renewal && market::has_pre_contract(career, neg.player) {
        career.talk.negotiations[i].status = Status::Withdrawn;
        return Err(format!("{} has already agreed a pre-contract with another club.", neg.player_name));
    }
    let pkg = neg.ask.clone();
    let prev_agent_fee = if let About::Transfer { deal } = neg.about {
        // The agent's fee agreed here is the one the club pays on completion.
        career.market.deals.iter_mut().find(|d| d.id == deal).map(|d| {
            let prev = d.agent_fee;
            d.agent_fee = pkg.agent_fee;
            prev
        })
    } else {
        None
    };
    let msg = match neg.about {
        About::Renewal => market::sign_renewal(world, career, neg.player, &pkg.terms(), pkg.bonuses(), pkg.agent_fee)?,
        About::Transfer { deal } => {
            if let Err(err) = market::sign_personal_terms(world, career, deal, pkg.terms()) {
                if let Some(prev) = prev_agent_fee {
                    if let Some(d) = career.market.deals.iter_mut().find(|d| d.id == deal) {
                        d.agent_fee = prev;
                    }
                }
                return Err(err);
            }
            career
                .market
                .deals
                .iter()
                .find(|d| d.id == deal)
                .map(|d| d.note.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("{} agreed terms.", neg.player_name))
        }
    };
    let collapsed = matches!(
        neg.about,
        About::Transfer { deal }
            if career.market.deals.iter().find(|d| d.id == deal).is_some_and(|d| d.stage == Stage::Collapsed)
    );
    if collapsed {
        let n = &mut career.talk.negotiations[i];
        n.status = Status::Collapsed;
        n.note = msg.clone();
        return Ok(Outcome { status: Status::Collapsed, message: msg });
    }
    let bonuses = pkg.bonuses();
    match neg.about {
        // The renewal wrote them already.
        About::Renewal => {}
        About::Transfer { deal } => {
            if let Some(d) = career.market.deals.iter_mut().find(|d| d.id == deal) {
                d.bonuses = Some(bonuses.clone());
            }
            // The move may already have completed.
            if let Some(c) = world
                .players
                .iter_mut()
                .find(|p| p.id == neg.player && p.contract.as_ref().is_some_and(|c| c.terms.started == Some(career.date)))
                .and_then(|p| p.contract.as_mut())
            {
                c.terms =
                    ContractTerms { started: c.terms.started, agreed: c.terms.agreed, status: c.terms.status, signing_bonus: c.terms.signing_bonus, ..bonuses };
            }
        }
    }
    let today = career.date;
    let n = &mut career.talk.negotiations[i];
    n.status = Status::Signed;
    n.note = msg.clone();
    n.rounds.push(Round { date: today, club: true, package: pkg, note: "Signed.".into() });
    relations::adjust(career, neg.rep, Who::User, 3, 1, 0);
    Ok(Outcome { status: Status::Signed, message: msg })
}

/// The opening package for a renewal: what the player's side would ask in
/// talks, wage and signing-on scaled by `factor` (a good negotiator talks
/// them down a little). For the assistant's proposals.
pub fn renewal_ask(world: &World, career: &Career, player: Id, factor: f64) -> Result<Package, String> {
    let p = world.player(player).ok_or("unknown player")?;
    let dem = market::renewal_demand(world, career, player)?;
    let mut pkg = Package::from_terms(&dem);
    shape_ask(world, career, p, About::Renewal, &mut pkg);
    pkg.wage_weekly = ((pkg.wage_weekly as f64 * factor) / 50.0).round() as i64 * 50;
    pkg.signing_bonus = (pkg.signing_bonus as f64 * factor) as i64;
    Ok(pkg)
}

/// What a renewal package would cost over the contract, for a proposal card.
pub fn package_cost(world: &World, career: &Career, player: Id, pkg: &Package) -> i64 {
    let ctx = Ctx::of(world, career.club_id, player);
    pkg.total_cost(ctx.pos, ctx.image_weekly)
}

/// The assistant renews a contract through the same talks the manager
/// would hold: it sends `package`, signs if the player's side accepts, and
/// signs a counteroffer only inside the club's rules (`max_rise` percent on
/// the current wage, `max_years`). Anything else is left open for the
/// manager. Returns what happened.
pub fn assistant_renew(world: &mut World, career: &mut Career, player: Id, package: Package, max_rise: u8, max_years: u8) -> Result<String, String> {
    if career.talk.negotiations.iter().any(|n| n.player == player && n.live()) {
        return Err("talks with him are already open".into());
    }
    if let Some(why) = market::renewal_blocker(world, career, player) {
        return Err(why);
    }
    let id = open_talks(world, career, player, None)?;
    let out = send_offer(world, career, id, package)?;
    let name = career.talk.negotiations.iter().find(|n| n.id == id).map(|n| n.player_name.clone()).unwrap_or_default();
    match out.status {
        Status::Agreed => Ok(sign_talks(world, career, id)?.message),
        Status::Countered => {
            let ask = career.talk.negotiations.iter().find(|n| n.id == id).map(|n| n.ask.clone()).ok_or("talks gone")?;
            let current = world.player(player).and_then(|p| p.contract.as_ref()).map(|c| c.wage_weekly).unwrap_or(0).max(1);
            let rise = (ask.wage_weekly - current) * 100 / current;
            if rise <= i64::from(max_rise) && ask.years <= max_years {
                Ok(sign_talks(world, career, id)?.message)
            } else {
                Ok(format!("{name}'s side countered with {}, outside your limits. The talks are open for you in Contracts.", ask.summary()))
            }
        }
        _ => Ok(out.message),
    }
}

/// The opening package for a signing at the contract stage, wage and
/// signing-on scaled by `factor`, and the wage the player's side asks (the
/// most staff will pay).
pub(crate) fn signing_ask(world: &World, career: &Career, deal: u32, factor: f64) -> Result<(Package, i64), String> {
    let d = career.market.deals.iter().find(|d| d.id == deal).ok_or("unknown deal")?;
    let p = world.player(d.player_id).ok_or("unknown player")?;
    let mut pkg = Package::from_terms(d.demand.as_ref().ok_or("no demand on the deal")?);
    shape_ask(world, career, p, About::Transfer { deal }, &mut pkg);
    // Years count the season under way: a one-year deal signed in January
    // ends in June, and the fee would buy half a season.
    if career.date.month < 7 {
        pkg.years = pkg.years.max(2);
    }
    let wage = pkg.wage_weekly;
    pkg.wage_weekly = (((wage as f64 * factor) / 50.0).round() as i64 * 50).min(wage);
    pkg.signing_bonus = (pkg.signing_bonus as f64 * factor.min(1.0)) as i64;
    Ok((pkg, wage))
}

/// Staff agree a signing's contract through the same talks the manager
/// would hold: they send `package`, and sign what comes back when its wage
/// is within `max_wage`. If it is not, they offer what he first asked for.
pub(crate) fn staff_sign(world: &mut World, career: &mut Career, player: Id, package: Package, max_wage: i64) -> Result<String, String> {
    if career.talk.negotiations.iter().any(|n| n.player == player && n.live()) {
        return Err("contract talks with him are already open".into());
    }
    let id = open_talks(world, career, player, None)?;
    let mut first = career.talk.negotiations.iter().find(|n| n.id == id).map(|n| n.ask.clone()).ok_or("talks gone")?;
    first.years = package.years;
    let mut out = match send_offer(world, career, id, package) {
        Ok(o) => o,
        Err(e) => {
            let _ = withdraw(career, id);
            return Err(e);
        }
    };
    if out.status == Status::Countered {
        let asks = career.talk.negotiations.iter().find(|n| n.id == id).map(|n| n.ask.wage_weekly).unwrap_or(i64::MAX);
        if asks > max_wage {
            if first.wage_weekly > max_wage {
                let _ = withdraw(career, id);
                return Err(format!("his side want {} a week", market::money(asks)));
            }
            out = match send_offer(world, career, id, first) {
                Ok(o) => o,
                Err(e) => {
                    let _ = withdraw(career, id);
                    return Err(e);
                }
            };
        }
    }
    match out.status {
        Status::Agreed | Status::Countered => match sign_talks(world, career, id) {
            Ok(o) => Ok(o.message),
            Err(e) => {
                let _ = withdraw(career, id);
                Err(e)
            }
        },
        _ => Ok(out.message),
    }
}

pub fn withdraw(career: &mut Career, id: u32) -> Result<Outcome, String> {
    let i = live(career, id)?;
    let n = &mut career.talk.negotiations[i];
    let had_offer = !n.rounds.is_empty();
    n.status = Status::Withdrawn;
    n.note = "You ended the talks.".into();
    let rep = n.rep;
    if had_offer {
        relations::adjust(career, rep, Who::User, -2, 0, 0);
    }
    Ok(Outcome { status: Status::Withdrawn, message: "You ended the talks.".into() })
}

/// Daily: deadlines pass.
pub fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    let mut lapsed = Vec::new();
    for n in career.talk.negotiations.iter_mut() {
        if !n.live() {
            continue;
        }
        // A transfer that moved on or fell through ends the talks.
        if let About::Transfer { deal } = n.about {
            if !career.market.deals.iter().any(|d| d.id == deal && d.stage == Stage::PersonalTerms) {
                n.status = Status::Withdrawn;
                n.note = "The transfer moved on without these talks.".into();
                continue;
            }
        }
        if today > n.deadline {
            let had = n.status;
            n.status = Status::Expired;
            n.note = format!("The deadline passed and {} moved on.", n.rep_name);
            lapsed.push((n.rep, n.player, n.player_name.clone(), had, n.about));
        }
    }
    for (rep, player, pname, had, about) in lapsed {
        if had != Status::Draft {
            relations::adjust(career, rep, Who::User, -4, -1, 0);
        }
        if about == About::Renewal {
            let r = career.market.renewal_rounds.entry(player).or_insert(0);
            *r = (*r + 1).min(3);
        }
        let from = name(world, career, rep);
        career.message(&from, "Contract talks lapsed", format!("The deadline in the talks about {pname} passed without an answer."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{new_career, Seat};
    use crate::model::SquadRole;
    use crate::{generate, Pack};

    #[test]
    fn staff_sign_withdraws_talks_when_wage_exceeds_cap() {
        let pack = Pack::england();
        let mut world = generate(&pack, 305);
        let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
        let mut career = new_career(&mut world, club, Seat::club(true, true)).unwrap();

        let pid = world
            .squad(club)
            .find(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.contract.is_some())
            .unwrap()
            .id;
        let mut offer = renewal_ask(&world, &career, pid, 1.0).unwrap();
        let ask_wage = offer.wage_weekly;
        offer.wage_weekly = (ask_wage * 85 / 100).max(1);
        let max_wage = (ask_wage * 90 / 100).max(1);
        let res = staff_sign(&mut world, &mut career, pid, offer, max_wage);
        assert!(res.is_err(), "staff_sign must fail when counter-demand exceeds max_wage: {res:?}");
        assert!(
            !career.talk.negotiations.iter().any(|n| n.player == pid && n.live()),
            "failed staff_sign must withdraw the opened negotiation instead of leaving it live"
        );
        assert!(
            career.talk.negotiations.iter().any(|n| n.player == pid && n.status == Status::Withdrawn),
            "failed staff_sign must record the negotiation as Withdrawn"
        );
    }
}
