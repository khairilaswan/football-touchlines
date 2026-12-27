//! The commercial department of the career's club: sponsorship deals, offers
//! from sponsors, and the people who find and negotiate them.
//!
//! Only the career's own club keeps explicit deals. Every other club earns
//! its commercial money from the old weekly formula. For the career's club
//! that same money is split: [`SPONSOR_SHARE`] of it is the sponsorship pot
//! that deals are priced from, and the rest is shop and hospitality income,
//! which the marketing manager can lift a little. The deals in place at the
//! start are priced from the pot, so a new career earns what it did before.
//!
//! The owner signs deals and hires the department. In any other club seat
//! the board does both on its own.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{news, Career, COMMERCIAL_PER_FAN};
use crate::date::Date;
use crate::model::{Appearance, Id, Person, World};
use crate::pack::Pack;
use crate::rng::{hash_str, Rng};

crate::knobs! {
    KNOBS in "commercial", group "finance", section "Sponsors";
    /// Share of a club's commercial income that comes from sponsors.
    pub SPONSOR_SHARE: f64 = 0.6;
    /// Offers that are not answered lapse after this many days.
    OFFER_DAYS: i64 = 21;
    /// Most open offers for one slot at a time.
    OFFERS_PER_SLOT: usize = 3;
    /// A slot looks for a new sponsor this many days before its deal ends.
    LOOK_AHEAD: i64 = 150;
    /// Share of other clubs that sell their stadium's name, by tier (top
    /// flight first). The rest keep the ground's own name.
    NAMING_SHARE: [f64; 5] = [0.45, 0.3, 0.18, 0.1, 0.06];
    /// A ground opened before this year is historic: far fewer sell its name.
    HISTORIC_BEFORE: i32 = 1950;
    /// How much less often a historic ground is renamed.
    HISTORIC_FACTOR: f64 = 0.2;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    ShirtFront,
    KitSupplier,
    StadiumNaming,
    ShirtSleeve,
    TrainingWear,
    OfficialPartner,
}

impl Slot {
    pub const ALL: [Slot; 6] = [Slot::ShirtFront, Slot::KitSupplier, Slot::StadiumNaming, Slot::ShirtSleeve, Slot::TrainingWear, Slot::OfficialPartner];

    /// Share of the sponsorship pot a typical deal in this slot is worth.
    pub fn share(self) -> f64 {
        match self {
            Slot::ShirtFront => 0.36,
            Slot::KitSupplier => 0.24,
            Slot::StadiumNaming => 0.16,
            Slot::ShirtSleeve => 0.09,
            Slot::TrainingWear => 0.08,
            Slot::OfficialPartner => 0.07,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Slot::ShirtFront => "Shirt sponsor",
            Slot::KitSupplier => "Kit supplier",
            Slot::StadiumNaming => "Stadium naming rights",
            Slot::ShirtSleeve => "Sleeve sponsor",
            Slot::TrainingWear => "Training wear sponsor",
            Slot::OfficialPartner => "Official partner",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum SponsorSize {
    Local,
    Regional,
    National,
    Global,
}

impl SponsorSize {
    fn value(self) -> f64 {
        match self {
            SponsorSize::Local => 0.8,
            SponsorSize::Regional => 0.92,
            SponsorSize::National => 1.05,
            SponsorSize::Global => 1.2,
        }
    }

    /// Whether a sponsor this big (or small) deals with a club in `tier`.
    fn suits(self, tier: u8) -> bool {
        match self {
            SponsorSize::Global => tier <= 1,
            SponsorSize::National => tier <= 2,
            SponsorSize::Regional => (1..=4).contains(&tier),
            SponsorSize::Local => tier >= 2,
        }
    }
}

/// A company that sponsors football clubs. All invented: new careers use
/// the fixed brands in [`super::brands`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sponsor {
    pub id: u32,
    pub name: String,
    pub industry: String,
    pub size: SponsorSize,
    /// Brand colours as #rrggbb, main first (for logos).
    #[serde(default)]
    pub colours: Vec<String>,
    /// A few words about the logo, for the image studio.
    #[serde(default)]
    pub logo: String,
    /// Removed from the game by the player: signs nothing new.
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BonusKind {
    /// Win the league.
    Title,
    Promotion,
    /// Win any cup.
    CupWin,
    /// Finish in the top half of the league.
    TopHalf,
    /// Stay in the division.
    Survival,
}

impl BonusKind {
    pub fn title(self) -> &'static str {
        match self {
            BonusKind::Title => "League title",
            BonusKind::Promotion => "Promotion",
            BonusKind::CupWin => "Cup win",
            BonusKind::TopHalf => "Top-half finish",
            BonusKind::Survival => "Staying up",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bonus {
    pub kind: BonusKind,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SponsorDeal {
    pub id: u32,
    pub slot: Slot,
    pub sponsor_id: u32,
    /// Pounds a year, paid weekly.
    pub annual: i64,
    pub starts: Date,
    pub ends: Date,
    pub bonuses: Vec<Bonus>,
    /// Bonuses paid so far.
    #[serde(default)]
    pub bonus_paid: i64,
}

impl SponsorDeal {
    pub fn running(&self, today: Date) -> bool {
        self.starts <= today && today <= self.ends
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SponsorOffer {
    pub id: u32,
    pub slot: Slot,
    pub sponsor_id: u32,
    pub annual: i64,
    /// Seasons, counted from the season the deal starts in.
    pub years: u8,
    pub bonuses: Vec<Bonus>,
    pub made: Date,
    pub expires: Date,
    /// The club already asked for more once.
    pub countered: bool,
    pub note: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum CommercialRole {
    /// Negotiates the deals: a better negotiator gets better terms.
    CommercialDirector,
    /// Finds sponsors: more offers, and from bigger companies.
    PartnershipsManager,
    /// Runs the shop, hospitality and the brand.
    MarketingManager,
}

impl CommercialRole {
    pub const ALL: [CommercialRole; 3] = [CommercialRole::CommercialDirector, CommercialRole::PartnershipsManager, CommercialRole::MarketingManager];

    pub fn title(self) -> &'static str {
        match self {
            CommercialRole::CommercialDirector => "Commercial director",
            CommercialRole::PartnershipsManager => "Partnerships manager",
            CommercialRole::MarketingManager => "Marketing manager",
        }
    }
}

/// Someone in (or applying to) the commercial department.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommercialStaff {
    pub id: u32,
    pub person: Person,
    pub appearance: Appearance,
    pub role: CommercialRole,
    /// 1 to 100.
    pub negotiation: u8,
    pub network: u8,
    pub marketing: u8,
    pub wage_weekly: i64,
    /// None for a candidate who has not been hired.
    pub contract_until: Option<Date>,
}

impl CommercialStaff {
    /// The skill that matters for the job.
    pub fn skill(&self) -> u8 {
        match self.role {
            CommercialRole::CommercialDirector => self.negotiation,
            CommercialRole::PartnershipsManager => self.network,
            CommercialRole::MarketingManager => self.marketing,
        }
    }
}

/// A bonus a sponsor paid, for the season review.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BonusPaid {
    pub year: i32,
    pub sponsor: String,
    pub kind: BonusKind,
    pub amount: i64,
}

/// Saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Commercial {
    /// Set once [`setup`] has run for this career.
    #[serde(default)]
    pub ready: bool,
    /// The club the user's commercial department currently belongs to (0 on legacy saves).
    #[serde(default)]
    pub club_id: Id,
    #[serde(default)]
    pub sponsors: Vec<Sponsor>,
    #[serde(default)]
    pub deals: Vec<SponsorDeal>,
    #[serde(default)]
    pub offers: Vec<SponsorOffer>,
    #[serde(default)]
    pub staff: Vec<CommercialStaff>,
    #[serde(default)]
    pub candidates: Vec<CommercialStaff>,
    #[serde(default)]
    pub bonuses: Vec<BonusPaid>,
    /// Ended deals, newest last.
    #[serde(default)]
    pub past: Vec<SponsorDeal>,
    #[serde(default)]
    pub next_id: u32,
    /// Active sponsorship deals tracked for AI-controlled clubs across the world.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_deals: BTreeMap<Id, Vec<SponsorDeal>>,
}

impl Commercial {
    fn id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    pub fn sponsor(&self, id: u32) -> Option<&Sponsor> {
        self.sponsors.iter().find(|s| s.id == id)
    }

    pub fn sponsor_name(&self, id: u32) -> String {
        self.sponsor(id).map(|s| s.name.clone()).unwrap_or_else(|| "A sponsor".into())
    }

    fn head(&self, role: CommercialRole) -> Option<&CommercialStaff> {
        self.staff.iter().find(|s| s.role == role)
    }

    /// The skill of whoever holds a role, or a low stand-in when nobody does.
    pub fn skill(&self, role: CommercialRole) -> u8 {
        self.head(role).map(|s| s.skill()).unwrap_or(20)
    }

    /// The deal in a slot today, if any.
    pub fn current(&self, slot: Slot, today: Date) -> Option<&SponsorDeal> {
        self.deals.iter().find(|d| d.slot == slot && d.running(today))
    }

    /// True when a slot has no deal now, or only one that ends soon with nothing signed to follow it.
    pub fn needs(&self, slot: Slot, today: Date) -> bool {
        let latest = self.deals.iter().filter(|d| d.slot == slot && d.ends >= today).map(|d| d.ends).max();
        match latest {
            None => true,
            Some(end) => today.days_until(end) <= LOOK_AHEAD(),
        }
    }
}

// ---------------------------------------------------------------- money

/// Baseline weekly commercial income for a club profile at a given tier.
///
/// Scales smoothly with club reputation (blended with global brand strength
/// when set), division tier, and supporter base, floored at the legacy
/// per-fan figure so smaller clubs never lose income.
pub fn weekly_for(reputation: u8, brand: u8, fan_base: u32, tier: u8) -> i64 {
    let ti = crate::worldgen::tier_index(tier);
    let legacy = (f64::from(fan_base) * COMMERCIAL_PER_FAN()[ti]) as i64;
    let rep = f64::from(reputation);
    let eff_rep = if brand > 0 {
        (rep * 0.7 + f64::from(brand) * 0.3).clamp(1.0, 100.0)
    } else {
        rep.clamp(1.0, 100.0)
    };
    let tier_scale = [1.0, 0.38, 0.16, 0.08, 0.04][ti];
    let fan_factor = 0.75 + 0.25 * (f64::from(fan_base).max(1_000.0) / 40_000.0).sqrt().clamp(0.4, 2.0);
    // Exponential curve matching real-world net football commercial revenue
    // (after unmodeled non-playing operating overhead): ~£115m-£240m/yr for
    // rep 86-93 top-flight giants, ~£20m-£55m/yr for mid-table top-flight
    // clubs, and realistic step-downs on relegation.
    let annual = (600_000.0 * 2.0_f64.powf((eff_rep - 36.0) / 6.7) * tier_scale * fan_factor).min(240_000_000.0);
    let scaled_weekly = (annual / 52.0).round() as i64;
    scaled_weekly.max(legacy)
}

/// Baseline weekly commercial income for a club at a given division tier,
/// in its nation's money.
pub fn weekly_for_tier(world: &World, club: &crate::model::Club, tier: u8) -> i64 {
    weekly_with(&super::economy::Scales::new(world), club, tier)
}

/// As [`weekly_for_tier`], with the nations' money scales already worked out.
pub fn weekly_with(scales: &super::economy::Scales, club: &crate::model::Club, tier: u8) -> i64 {
    let base = weekly_for(club.reputation, club.record.heritage.brand, club.fan_base, tier);
    (base as f64 * scales.commercial_factor(&club.nation)).round() as i64
}

/// Baseline weekly commercial income for a club in its current tier.
pub fn weekly_for_club(world: &World, club: &crate::model::Club) -> i64 {
    weekly_for_tier(world, club, club.tier)
}

/// The club's weekly commercial income.
pub fn base_weekly(world: &World, club: Id) -> i64 {
    let Some(c) = world.club(club) else { return 0 };
    weekly_for_club(world, c)
}

/// What a year of sponsorship is worth to a club, using precomputed nation scales.
pub fn pot_with(scales: &super::economy::Scales, club: &crate::model::Club) -> i64 {
    (weekly_with(scales, club, club.tier) as f64 * 52.0 * SPONSOR_SHARE()) as i64
}

/// What a year of sponsorship is worth to the club, before any one deal.
pub fn pot(world: &World, club: Id) -> i64 {
    (base_weekly(world, club) as f64 * 52.0 * SPONSOR_SHARE()) as i64
}

/// Shop and hospitality multiplier from the marketing manager: 1.0 for an
/// average one (50), 0.85 with nobody in the job.
fn marketing_factor(c: &Commercial) -> f64 {
    match c.head(CommercialRole::MarketingManager) {
        Some(m) => 0.85 + 0.3 * f64::from(m.marketing) / 100.0,
        None => 0.85,
    }
}

/// The career club's weekly commercial money: shop and hospitality,
/// sponsorship payments, and the department's wages.
pub struct Week {
    pub shop: i64,
    pub sponsorship: i64,
    pub wages: i64,
}

pub fn week(world: &World, career: &Career) -> Week {
    let c = &career.commercial;
    let base = base_weekly(world, career.club_id);
    let aff_boost = super::extra::clubhouse::commercial_affiliate_boost(world, career, career.club_id);
    let shop = (base as f64 * (1.0 - SPONSOR_SHARE()) * marketing_factor(c) * aff_boost) as i64;
    let today = career.date;
    let sponsorship = c.deals.iter().filter(|d| d.running(today)).map(|d| d.annual / 52).sum();
    let wages = c.staff.iter().map(|s| s.wage_weekly).sum();
    Week { shop, sponsorship, wages }
}

/// Weekly commercial breakdown `(shop, sponsorship)` for an AI club with
/// tracked deals, or `None` if its deals have not been seeded yet.
pub fn ai_week(scales: &super::economy::Scales, career: &Career, club: &crate::model::Club) -> Option<(i64, i64)> {
    let deals = career.commercial.ai_deals.get(&club.id)?;
    let base = weekly_with(scales, club, club.tier);
    let aff_boost = super::extra::clubhouse::ai_commercial_affiliate_boost(career, club.id);
    let shop = (base as f64 * (1.0 - SPONSOR_SHARE()) * aff_boost).round() as i64;
    let today = career.date;
    let sponsorship = deals.iter().filter(|d| d.running(today)).map(|d| d.annual / 52).sum();
    Some((shop, sponsorship))
}

/// Weekly wages of the department (for the wage bill on the club screen).
pub fn wages(career: &Career) -> i64 {
    career.commercial.staff.iter().map(|s| s.wage_weekly).sum()
}

// ---------------------------------------------------------------- set-up

/// Quality around a tier's level (1 to 100).
fn quality(rng: &mut Rng, tier: u8, spread: f64) -> u8 {
    let mean = [64.0, 55.0, 47.0, 41.0, 35.0][crate::worldgen::tier_index(tier)];
    rng.normal(mean, spread).round().clamp(5.0, 96.0) as u8
}

fn wage_for(tier: u8, skill: u8, wage_factor: f64) -> i64 {
    let base = [900.0, 260.0, 120.0, 70.0, 40.0][crate::worldgen::tier_index(tier)];
    let w = base * (0.55 + f64::from(skill) / 90.0) * wage_factor;
    (((w / 10.0).round() * 10.0) as i64).max(10)
}

fn make_person(pack: &Pack, today: Date, rng: &mut Rng, id: u32, role: CommercialRole, tier: u8, spread: f64, wage_factor: f64) -> CommercialStaff {
    let age = rng.range_u32(27, 58);
    let (person, appearance) = crate::worldgen::person_with_look(pack, today, rng, age);
    let main = quality(rng, tier, spread);
    let side = |rng: &mut Rng| rng.normal(f64::from(main) - 12.0, 12.0).round().clamp(5.0, 90.0) as u8;
    let (mut negotiation, mut network, mut marketing) = (side(rng), side(rng), side(rng));
    match role {
        CommercialRole::CommercialDirector => negotiation = main,
        CommercialRole::PartnershipsManager => network = main,
        CommercialRole::MarketingManager => marketing = main,
    }
    let mut s = CommercialStaff { id, person, appearance, role, negotiation, network, marketing, wage_weekly: 0, contract_until: None };
    s.wage_weekly = wage_for(tier, s.skill(), wage_factor);
    s
}

/// Season (starting July) a date falls in.
fn season_of(d: Date) -> i32 {
    if d.month >= 7 {
        d.year
    } else {
        d.year - 1
    }
}

/// The last day of a deal that starts on `start` and runs `years` seasons.
fn end_of(start: Date, years: u8) -> Date {
    Date::new(season_of(start) + i32::from(years), 6, 30)
}

fn tier_of(world: &World, club: Id) -> u8 {
    world.club(club).map(|c| c.tier).unwrap_or(4)
}

/// Sponsors who would sign for this club in this slot.
fn suitable(c: &Commercial, tier: u8, slot: Slot) -> Vec<u32> {
    let busy: Vec<u32> = c.deals.iter().map(|d| d.sponsor_id).collect();
    c.sponsors
        .iter()
        .filter(|s| !s.deleted && s.size.suits(tier))
        .filter(|s| fits_slot(s, slot))
        .filter(|s| !busy.contains(&s.id))
        .filter(|s| !c.offers.iter().any(|o| o.sponsor_id == s.id))
        .map(|s| s.id)
        .collect()
}

/// Bonuses a sponsor attaches for a specific club, from what it could plausibly achieve.
fn bonuses_for_club(world: &World, career: &Career, club: Id, annual: i64, rng: &mut Rng) -> Vec<Bonus> {
    let tier = tier_of(world, club);
    let expected = career.clubs.get(&club).map(|c| c.expected_position).unwrap_or(10);
    let size = world.club(club).and_then(|c| career.season.leagues.get(&c.competition_id)).map(|v| v.len()).unwrap_or(24) as u8;
    let mut kinds = Vec::new();
    if expected <= 4 {
        kinds.push(BonusKind::Title);
    }
    if tier > 1 && expected <= 8 {
        kinds.push(BonusKind::Promotion);
    }
    if expected > size.saturating_sub(6) {
        kinds.push(BonusKind::Survival);
    } else {
        kinds.push(BonusKind::TopHalf);
    }
    kinds.push(BonusKind::CupWin);
    rng.shuffle(&mut kinds);
    let n = rng.range_u32(1, 2) as usize;
    kinds
        .into_iter()
        .take(n)
        .map(|kind| {
            let pct = match kind {
                BonusKind::Title => 0.15,
                BonusKind::Promotion => 0.2,
                BonusKind::CupWin => 0.08,
                BonusKind::TopHalf => 0.06,
                BonusKind::Survival => 0.06,
            };
            Bonus { kind, amount: round_money(annual as f64 * pct) }
        })
        .collect()
}

/// Bonuses a sponsor attaches, from what the club could plausibly achieve.
fn bonuses_for(world: &World, career: &Career, annual: i64, rng: &mut Rng) -> Vec<Bonus> {
    bonuses_for_club(world, career, career.club_id, annual, rng)
}

fn round_money(v: f64) -> i64 {
    crate::worldgen::round_money(v)
}

fn active_user_club(career: &Career) -> Option<Id> {
    if career.seat.at_club() && !career.sacked {
        Some(career.club_id)
    } else {
        None
    }
}

/// Archives the current user club's running deals into `ai_deals` so they
/// continue ticking and renewing under AI control.
fn archive_user_deals_to_ai(career: &mut Career) {
    let old = if career.commercial.club_id != 0 { career.commercial.club_id } else { career.club_id };
    if old == 0 || !career.commercial.ready {
        return;
    }
    let today = career.date;
    let live: Vec<SponsorDeal> = std::mem::take(&mut career.commercial.deals).into_iter().filter(|d| d.ends >= today).collect();
    if !live.is_empty() {
        career.commercial.ai_deals.insert(old, live);
    }
    career.commercial.ready = false;
    career.commercial.club_id = 0;
}

/// Removes any active `Slot::StadiumNaming` deal for an AI club when an
/// explicit stadium renaming deal is signed via `clubhouse`, avoiding double-counting.
pub fn remove_ai_naming_slot(career: &mut Career, club: Id) {
    if let Some(deals) = career.commercial.ai_deals.get_mut(&club) {
        deals.retain(|d| d.slot != Slot::StadiumNaming);
    }
}

/// Removes any active `Slot::StadiumNaming` deal and open offers for the user's
/// club when an explicit stadium renaming deal is signed via `clubhouse`,
/// avoiding double-collection of stadium naming rights.
pub fn remove_user_naming_slot(career: &mut Career) {
    career.commercial.deals.retain(|d| d.slot != Slot::StadiumNaming);
    career.commercial.offers.retain(|o| o.slot != Slot::StadiumNaming);
}

/// Sets up the department for a career: invented sponsors, the deals already
/// in place and the staff already employed. Safe to call more than once.
pub fn setup(world: &World, career: &mut Career, pack: &Pack) {
    let club = career.club_id;
    if career.commercial.ready && (career.commercial.club_id == 0 || career.commercial.club_id == club) {
        career.commercial.club_id = club;
        return;
    }
    if career.commercial.ready && career.commercial.club_id != 0 && career.commercial.club_id != club {
        archive_user_deals_to_ai(career);
    }
    // Staff are drawn from the club's own nation and paid on its economy scale.
    let nation = world.club_nation(club);
    let wage_factor = super::economy::Scales::new(world).wage_factor(nation);
    let pack = pack.for_nation(nation);
    let tier = tier_of(world, club);
    let today = career.date;
    let mut rng = Rng::new(career.seed).fork("commercial-setup");
    let sponsors = if career.commercial.sponsors.is_empty() {
        super::brands::catalogue()
    } else {
        std::mem::take(&mut career.commercial.sponsors)
    };
    let mut ai_deals = std::mem::take(&mut career.commercial.ai_deals);
    let next_id = career.commercial.next_id.max(1000);
    let has_clubhouse_naming = career.extra.clubhouse.naming.is_some();
    let mut c = Commercial { club_id: club, sponsors, next_id, ..Commercial::default() };
    if let Some(carried) = ai_deals.remove(&club).filter(|v| !v.is_empty()) {
        c.deals = carried.into_iter().filter(|d| d.ends >= today && (!has_clubhouse_naming || d.slot != Slot::StadiumNaming)).collect();
    } else {
        let pot = pot(world, club) as f64;
        // Deals in place end over the next three summers, two each summer, so
        // the club is always renewing something.
        let mut lengths: Vec<u8> = vec![1, 1, 2, 2, 3, 3];
        rng.shuffle(&mut lengths);
        for (i, slot) in Slot::ALL.into_iter().enumerate() {
            if slot == Slot::StadiumNaming && has_clubhouse_naming {
                continue;
            }
            let choices = suitable(&c, tier, slot);
            if choices.is_empty() {
                continue;
            }
            let sponsor_id = *rng.pick(&choices);
            let annual = round_money(pot * slot.share() * rng.uniform(0.92, 1.08));
            let years = lengths[i];
            let starts = Date::new(season_of(today), 7, 1).min(today);
            let bonuses = bonuses_for_club(world, career, club, annual, &mut rng);
            let id = c.id();
            c.deals.push(SponsorDeal { id, slot, sponsor_id, annual, starts, ends: end_of(starts, years), bonuses, bonus_paid: 0 });
        }
    }
    for role in CommercialRole::ALL {
        let id = c.id();
        let mut s = make_person(pack, today, &mut rng, id, role, tier, 6.0, wage_factor);
        s.contract_until = Some(end_of(today, rng.range_u32(1, 3) as u8));
        c.staff.push(s);
    }
    c.ai_deals = ai_deals;
    c.ready = true;
    career.commercial = c;
    refresh_candidates(world, career, tier, pack);
}

/// Moves the commercial department to the newly joined club, archiving the
/// outgoing club's deals into AI tracking, preserving the brand catalogue and
/// world AI deals, and promoting the new club's running AI deals.
pub fn switch_club(world: &World, career: &mut Career, pack: &Pack) {
    if career.commercial.ready {
        archive_user_deals_to_ai(career);
    }
    let sponsors = std::mem::take(&mut career.commercial.sponsors);
    let ai_deals = std::mem::take(&mut career.commercial.ai_deals);
    let next_id = career.commercial.next_id.max(1000);
    career.commercial = Commercial { sponsors, ai_deals, next_id, ..Commercial::default() };
    setup(world, career, pack);
}

/// New people looking for work in commercial jobs (monthly).
fn refresh_candidates(world: &World, career: &mut Career, tier: u8, pack: &Pack) {
    let today = career.date;
    let wage_factor = super::economy::Scales::new(world).wage_factor(world.club_nation(career.club_id));
    let mut rng = Rng::new(career.seed).fork(&format!("commercial-candidates-{today}"));
    let mut list = Vec::new();
    for role in CommercialRole::ALL {
        for _ in 0..3 {
            let id = career.commercial.id();
            // Candidates range from a tier below to a tier above.
            let t = (i32::from(tier) + rng.range_i64(-1, 1) as i32).clamp(1, 5) as u8;
            let mut s = make_person(pack, today, &mut rng, id, role, t, 9.0, wage_factor);
            s.wage_weekly = wage_for(tier, s.skill(), wage_factor);
            list.push(s);
        }
    }
    career.commercial.candidates = list;
}

// ---------------------------------------------------------------- offers

/// Makes an offer for a slot from a suitable sponsor.
fn make_offer(world: &World, career: &mut Career, slot: Slot, rng: &mut Rng) -> Option<u32> {
    let club = career.club_id;
    let tier = tier_of(world, club);
    let today = career.date;
    let mut choices = suitable(&career.commercial, tier, slot);
    if choices.is_empty() {
        return None;
    }
    // A well-connected partnerships manager brings bigger names.
    let network = f64::from(career.commercial.skill(CommercialRole::PartnershipsManager));
    choices.sort_by_key(|id| std::cmp::Reverse(career.commercial.sponsor(*id).map(|s| s.size).unwrap_or(SponsorSize::Local)));
    let reach = ((1.0 - network / 120.0) * choices.len() as f64).round() as usize;
    let pick = rng.range_u32(0, reach.min(choices.len() - 1) as u32) as usize;
    let sponsor_id = choices[pick];
    let size = career.commercial.sponsor(sponsor_id).map(|s| s.size).unwrap_or(SponsorSize::Local);

    // Price: the pot's share for the slot, the sponsor's size, how the club
    // is doing against expectations, the negotiator, and a little luck.
    let cs = career.clubs.get(&club);
    let form = cs.map(|c| (f64::from(c.board_confidence) - 55.0) / 400.0).unwrap_or(0.0).clamp(-0.1, 0.1);
    let negotiation = f64::from(career.commercial.skill(CommercialRole::CommercialDirector));
    let price = pot(world, club) as f64 * slot.share() * size.value() * (1.0 + form) * (0.92 + 0.16 * negotiation / 100.0) * rng.uniform(0.88, 1.12);
    let annual = round_money(price.max(1_000.0));
    let years = rng.range_u32(1, if slot == Slot::StadiumNaming { 5 } else { 3 }) as u8;
    let bonuses = bonuses_for(world, career, annual, rng);
    let id = career.commercial.id();
    let name = career.commercial.sponsor_name(sponsor_id);
    let note = match size {
        SponsorSize::Global => "A global brand. They want the club's profile in front of the widest audience.",
        SponsorSize::National => "A national company looking for a stronger football presence.",
        SponsorSize::Regional => "A regional business keen to be seen with the club.",
        SponsorSize::Local => "A local firm. Small money, but loyal partners.",
    };
    career.commercial.offers.push(SponsorOffer {
        id,
        slot,
        sponsor_id,
        annual,
        years,
        bonuses,
        made: today,
        expires: today.add_days(OFFER_DAYS()),
        countered: false,
        note: note.into(),
    });
    if career.seat.owner {
        career.message(
            "Commercial department",
            &format!("Sponsorship offer: {}", slot.title().to_lowercase()),
            format!(
                "{name} have offered {} a year for {} season{} as {}. The offer stands until {}. Answer it from Club > Sponsors.",
                super::market::money(annual),
                years,
                if years == 1 { "" } else { "s" },
                slot.title().to_lowercase(),
                today.add_days(OFFER_DAYS())
            ),
        );
    }
    Some(id)
}

/// Daily upkeep: deals that end, offers that lapse, new offers, contracts,
/// (when the player is not the owner) the board's decisions, and AI club
/// commercial portfolios across the world.
pub fn daily(world: &World, career: &mut Career, pack: &Pack) {
    let today = career.date;
    if active_user_club(career).is_some() {
        if !career.commercial.ready || (career.commercial.club_id != 0 && career.commercial.club_id != career.club_id) {
            setup(world, career, pack);
        } else if career.commercial.club_id == 0 {
            career.commercial.club_id = career.club_id;
        }
        let pack = pack.for_nation(world.club_nation(career.club_id));
        let tier = tier_of(world, career.club_id);

        // Deals that ended yesterday.
        let (ended, live): (Vec<SponsorDeal>, Vec<SponsorDeal>) = std::mem::take(&mut career.commercial.deals).into_iter().partition(|d| d.ends < today);
        career.commercial.deals = live;
        for d in ended {
            let name = career.commercial.sponsor_name(d.sponsor_id);
            let follows = career.commercial.deals.iter().any(|x| x.slot == d.slot);
            if !follows {
                career.message(
                    "Commercial department",
                    &format!("{} deal has ended", d.slot.title()),
                    format!("{name}'s deal as {} has run out and nobody is signed to replace them yet.", d.slot.title().to_lowercase()),
                );
            }
            career.commercial.past.push(d);
        }

        // Offers that lapsed, or whose slot is now covered (including an active clubhouse stadium naming contract).
        let clubhouse_named = career.extra.clubhouse.naming.is_some();
        let covered: Vec<Slot> = Slot::ALL
            .iter()
            .copied()
            .filter(|s| !career.commercial.needs(*s, today) || (*s == Slot::StadiumNaming && clubhouse_named))
            .collect();
        career.commercial.offers.retain(|o| o.expires >= today && !covered.contains(&o.slot));

        // New offers on Mondays for slots that need a sponsor.
        if today.weekday() == 0 {
            let mut rng = Rng::new(career.seed ^ hash_str(&format!("sponsor-offers-{today}")));
            let network = career.commercial.head(CommercialRole::PartnershipsManager).map(|s| f64::from(s.network));
            let chance = network.map(|n| 0.25 + 0.45 * n / 100.0).unwrap_or(0.15);
            for slot in Slot::ALL {
                if slot == Slot::StadiumNaming && clubhouse_named {
                    continue;
                }
                let open = career.commercial.offers.iter().filter(|o| o.slot == slot).count();
                if career.commercial.needs(slot, today) && open < OFFERS_PER_SLOT() && rng.chance(chance) {
                    make_offer(world, career, slot, &mut rng);
                }
            }
        }

        // Staff contracts.
        let leaving: Vec<u32> = career.commercial.staff.iter().filter(|s| s.contract_until.is_some_and(|d| d < today)).map(|s| s.id).collect();
        for id in leaving {
            if career.seat.owner {
                if let Some(s) = career.commercial.staff.iter().find(|s| s.id == id) {
                    let body = format!("{}'s contract as {} has ended and they have left the club.", s.person.full_name(), s.role.title().to_lowercase());
                    career.message("Commercial department", "Contract ended", body);
                }
                career.commercial.staff.retain(|s| s.id != id);
            } else if let Some(s) = career.commercial.staff.iter_mut().find(|s| s.id == id) {
                // The board keeps its people.
                s.contract_until = Some(end_of(today, 2));
            }
        }
        if career.seat.owner {
            let due: Vec<(String, String)> = career
                .commercial
                .staff
                .iter()
                .filter_map(|s| s.contract_until.filter(|d| today.days_until(*d) == 30).map(|d| (s, d)))
                .map(|(s, d)| {
                    let body = format!(
                        "{}'s contract as {} ends on {d}. Offer an extension from Club > Commercial staff, or they will leave.",
                        s.person.full_name(),
                        s.role.title().to_lowercase()
                    );
                    (format!("{} contract ending", s.role.title()), body)
                })
                .collect();
            for (subject, body) in due {
                career.message("Commercial department", &subject, body);
            }
        }

        if today.day == 1 {
            refresh_candidates(world, career, tier, pack);
        }
        if !career.seat.owner && today.weekday() == 0 {
            board_decides(world, career);
        }
    }

    daily_ai(world, career);
}

const CORE_SLOTS: [Slot; 5] = [Slot::ShirtFront, Slot::KitSupplier, Slot::ShirtSleeve, Slot::TrainingWear, Slot::OfficialPartner];

fn ai_club_wants_naming_slot(world: &World, career: &Career, club: Id) -> bool {
    if career.extra.clubhouse.ai_naming.contains_key(&club) {
        return false;
    }
    sells_naming(world, career, club)
}

fn pick_ai_sponsor(sponsors: &[Sponsor], tier: u8, fan_base: u32, rep: u8, slot: Slot, used: &[u32], rng: &mut Rng) -> Option<(u32, SponsorSize)> {
    let mut choices: Vec<&Sponsor> = sponsors
        .iter()
        .filter(|s| !s.deleted && s.size.suits(tier) && fits_slot(s, slot) && !used.contains(&s.id))
        .collect();
    if choices.is_empty() {
        choices = sponsors.iter().filter(|s| !s.deleted && fits_slot(s, slot) && !used.contains(&s.id)).collect();
    }
    if choices.is_empty() {
        return None;
    }
    choices.sort_by(|a, b| b.size.cmp(&a.size).then(a.id.cmp(&b.id)));
    let profile = ((f64::from(fan_base) / 60_000.0).min(1.0) * 0.55 + (f64::from(rep) / 100.0) * 0.45).clamp(0.0, 1.0);
    let reach = (1.0 - profile * 0.66).max(0.34);
    let n = ((choices.len() as f64 * reach).ceil() as usize).clamp(1, choices.len());
    let pick = rng.range_u32(0, (n - 1) as u32) as usize;
    Some((choices[pick].id, choices[pick].size))
}

/// Ensures an AI club has a full set of real sponsorship deals seeded at
/// baseline commercial value.
pub fn ensure_ai_club(world: &World, career: &mut Career, scales: &super::economy::Scales, club: Id) {
    if active_user_club(career) == Some(club) || career.commercial.ai_deals.contains_key(&club) {
        return;
    }
    ensure_companies(career);
    let Some(c) = world.club(club) else { return };
    let today = career.date;
    let tier = c.tier;
    let fan_base = c.fan_base;
    let rep = c.reputation;
    let club_pot = pot_with(scales, c) as f64;
    let has_naming = ai_club_wants_naming_slot(world, career, club);
    let share_boost = if has_naming { 1.0 } else { 1.08 };
    let mut rng = Rng::new(career.seed).fork(&format!("ai-commercial-{club}"));
    let mut lengths: Vec<u8> = vec![1, 1, 2, 2, 3, 3];
    rng.shuffle(&mut lengths);
    let starts = Date::new(season_of(today), 7, 1).min(today);
    let mut deals = Vec::with_capacity(if has_naming { 6 } else { 5 });
    let mut used = Vec::with_capacity(6);
    for (i, slot) in Slot::ALL.into_iter().enumerate() {
        if slot == Slot::StadiumNaming && !has_naming {
            continue;
        }
        let Some((sponsor_id, _)) = pick_ai_sponsor(&career.commercial.sponsors, tier, fan_base, rep, slot, &used, &mut rng) else {
            continue;
        };
        used.push(sponsor_id);
        let annual = round_money((club_pot * slot.share() * share_boost * rng.uniform(0.94, 1.06)).max(1_000.0));
        let years = lengths[i];
        let bonuses = bonuses_for_club(world, career, club, annual, &mut rng);
        let id = career.commercial.id();
        deals.push(SponsorDeal { id, slot, sponsor_id, annual, starts, ends: end_of(starts, years), bonuses, bonus_paid: 0 });
    }
    career.commercial.ai_deals.insert(club, deals);
}

/// Seeds AI clubs' commercial portfolios and handles expiries and dynamic
/// renewals across the football world.
fn daily_ai(world: &World, career: &mut Career) {
    ensure_companies(career);
    let user = active_user_club(career);
    if user.is_none() && career.commercial.ready && !career.commercial.deals.is_empty() {
        archive_user_deals_to_ai(career);
    }
    let today = career.date;
    let needs_seed = world.clubs.iter().any(|c| Some(c.id) != user && !career.commercial.ai_deals.contains_key(&c.id));
    let is_renewal_day = today.weekday() == 0 || (today.month == 7 && today.day == 1);
    if !needs_seed && !is_renewal_day {
        return;
    }

    let scales = super::economy::Scales::new(world);
    let club_ids: Vec<Id> = world.clubs.iter().map(|c| c.id).filter(|&id| Some(id) != user).collect();
    if needs_seed {
        for &club in &club_ids {
            ensure_ai_club(world, career, &scales, club);
        }
    }
    if !is_renewal_day {
        return;
    }

    let user_comp = world.club(career.club_id).map(|c| c.competition_id);
    let mut news_posted = 0usize;

    for club in club_ids {
        let Some(c) = world.club(club) else { continue };
        let tier = c.tier;
        let fan_base = c.fan_base;
        let rep = c.reputation;
        let comp = c.competition_id;
        let cname = c.name.clone();
        let owner_id = c.owner_id;
        let club_pot = pot_with(&scales, c) as f64;
        let has_naming = ai_club_wants_naming_slot(world, career, club);

        // Expire finished deals and drop StadiumNaming if clubhouse took over the ground's name.
        if let Some(deals) = career.commercial.ai_deals.get_mut(&club) {
            deals.retain(|d| d.ends >= today && (d.slot != Slot::StadiumNaming || has_naming));
        }

        let needed_slots: Vec<Slot> = {
            let deals = career.commercial.ai_deals.get(&club);
            let mut missing = Vec::new();
            for slot in CORE_SLOTS {
                if !deals.is_some_and(|v| v.iter().any(|d| d.slot == slot && d.ends >= today)) {
                    missing.push(slot);
                }
            }
            if has_naming && !deals.is_some_and(|v| v.iter().any(|d| d.slot == Slot::StadiumNaming && d.ends >= today)) {
                missing.push(Slot::StadiumNaming);
            }
            missing
        };
        if needed_slots.is_empty() {
            continue;
        }

        let form = career.clubs.get(&club).map(|cs| (f64::from(cs.board_confidence) - 55.0) / 400.0).unwrap_or(0.0).clamp(-0.1, 0.1);
        let ambition = world.owner(owner_id).map(|o| o.personality.ambition).unwrap_or(50);
        let ambition_mult = if ambition >= 70 { 1.04 } else { 1.0 };
        let stress_mult = if super::extra::fairplay::club_embargo(career, club).is_some() { 0.92 } else { 1.0 };
        let share_boost = if has_naming { 1.0 } else { 1.08 };

        let mut rng = Rng::new(career.seed ^ hash_str(&format!("ai-sponsor-renew-{club}-{today}")));
        let mut used: Vec<u32> = career.commercial.ai_deals.get(&club).map(|v| v.iter().map(|d| d.sponsor_id).collect()).unwrap_or_default();

        for slot in needed_slots {
            let Some((sponsor_id, size)) = pick_ai_sponsor(&career.commercial.sponsors, tier, fan_base, rep, slot, &used, &mut rng) else {
                continue;
            };
            used.push(sponsor_id);
            let price = club_pot * slot.share() * share_boost * size.value() * (1.0 + form) * ambition_mult * stress_mult * rng.uniform(0.90, 1.10);
            let annual = round_money(price.max(1_000.0));
            let years = rng.range_u32(1, if slot == Slot::StadiumNaming { 5 } else { 3 }) as u8;
            let bonuses = bonuses_for_club(world, career, club, annual, &mut rng);
            let id = career.commercial.id();
            let ends = end_of(today, years);
            let deal = SponsorDeal { id, slot, sponsor_id, annual, starts: today, ends, bonuses, bonus_paid: 0 };
            let sponsor_name = career.commercial.sponsor_name(sponsor_id);
            career.commercial.ai_deals.entry(club).or_default().push(deal);

            let same_league = Some(comp) == user_comp;
            if news_posted < 3
                && matches!(slot, Slot::ShirtFront | Slot::KitSupplier | Slot::StadiumNaming)
                && (same_league || (tier == 1 && (rep >= 75 || slot == Slot::StadiumNaming)))
            {
                let headline = format!("{cname} agree {} deal with {sponsor_name}", slot.title().to_lowercase());
                let body = format!(
                    "{cname} have signed {sponsor_name} as their {} until {ends} in a deal worth {} a year.",
                    slot.title().to_lowercase(),
                    super::market::money(annual)
                );
                news::statement(career, news::Category::Club, club, headline, body, if same_league { 3 } else { 2 });
                news_posted += 1;
            }
        }
    }
}

/// The board runs the department when the player is not the owner: it signs
/// the best offer that has been on the table for a few days and fills
/// empty jobs with the best candidate.
fn board_decides(world: &World, career: &mut Career) {
    let (offers, hires) = picks(career);
    for id in offers {
        let _ = sign(world, career, id);
    }
    for id in hires {
        let _ = take_on(career, id);
    }
}

/// What the department would do this week: the best offer for each slot
/// that has been on the table a few days, and the best candidate for each
/// empty job.
pub(crate) fn picks(career: &Career) -> (Vec<u32>, Vec<u32>) {
    let today = career.date;
    let mut offers = Vec::new();
    for slot in Slot::ALL {
        let best = career
            .commercial
            .offers
            .iter()
            .filter(|o| o.slot == slot && o.made.days_until(today) >= 5)
            .max_by_key(|o| o.annual * i64::from(o.years.min(3)) + o.bonuses.iter().map(|b| b.amount).sum::<i64>() / 4)
            .map(|o| o.id);
        offers.extend(best);
    }
    let mut hires = Vec::new();
    for role in CommercialRole::ALL {
        if career.commercial.head(role).is_none() {
            hires.extend(career.commercial.candidates.iter().filter(|c| c.role == role).max_by_key(|c| c.skill()).map(|c| c.id));
        }
    }
    (offers, hires)
}

/// Signs an offer. If the slot still has a running deal the new one starts
/// the day after it ends.
fn sign(world: &World, career: &mut Career, offer_id: u32) -> Result<String, String> {
    let today = career.date;
    let pos = career.commercial.offers.iter().position(|o| o.id == offer_id).ok_or("That offer is no longer on the table.")?;
    let o = career.commercial.offers.remove(pos);
    let latest = career.commercial.deals.iter().filter(|d| d.slot == o.slot).map(|d| d.ends).max();
    let starts = match latest {
        Some(end) if end >= today => end.add_days(1),
        _ => today,
    };
    let id = career.commercial.id();
    let deal =
        SponsorDeal { id, slot: o.slot, sponsor_id: o.sponsor_id, annual: o.annual, starts, ends: end_of(starts, o.years), bonuses: o.bonuses, bonus_paid: 0 };
    let name = career.commercial.sponsor_name(o.sponsor_id);
    let text = format!(
        "{name} will be {}'s {} from {} to {}, worth {} a year.",
        world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default(),
        o.slot.title().to_lowercase(),
        deal.starts,
        deal.ends,
        super::market::money(deal.annual)
    );
    career.commercial.deals.push(deal);
    career.commercial.offers.retain(|x| x.slot != o.slot);
    super::news::club_story(world, career, super::news::Category::Club, &format!("{name} sign sponsorship deal"), &text, 3);
    if !career.seat.owner {
        career.message("Board", &format!("New {}", o.slot.title().to_lowercase()), text.clone());
    }
    Ok(text)
}

fn take_on(career: &mut Career, candidate_id: u32) -> Result<String, String> {
    let today = career.date;
    let pos = career.commercial.candidates.iter().position(|c| c.id == candidate_id).ok_or("That person is no longer available.")?;
    let role = career.commercial.candidates[pos].role;
    if career.commercial.head(role).is_some() {
        return Err(format!("You already have a {}. Dismiss them first.", role.title().to_lowercase()));
    }
    let mut s = career.commercial.candidates.remove(pos);
    s.contract_until = Some(end_of(today, 2));
    let text = format!(
        "{} is the new {}, on {} a week until {}.",
        s.person.full_name(),
        role.title().to_lowercase(),
        super::market::money(s.wage_weekly),
        s.contract_until.unwrap()
    );
    career.commercial.staff.push(s);
    Ok(text)
}

// ---------------------------------------------------------------- actions

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommercialAction {
    Accept {
        offer_id: u32,
    },
    Reject {
        offer_id: u32,
    },
    /// Ask for `percent` more a year.
    Counter {
        offer_id: u32,
        percent: u8,
    },
    Hire {
        candidate_id: u32,
    },
    Dismiss {
        staff_id: u32,
    },
    /// Two more years at a tenth more pay.
    Extend {
        staff_id: u32,
    },
}

/// The owner's decisions. Returns a line for the screen.
pub fn act(world: &mut World, career: &mut Career, action: CommercialAction) -> Result<String, String> {
    if !career.seat.owner || career.sacked {
        return Err("Only the owner runs the commercial side. The board handles it for you.".into());
    }
    match action {
        CommercialAction::Accept { offer_id } => sign(world, career, offer_id),
        CommercialAction::Reject { offer_id } => {
            let pos = career.commercial.offers.iter().position(|o| o.id == offer_id).ok_or("That offer is no longer on the table.")?;
            let o = career.commercial.offers.remove(pos);
            Ok(format!("You turned down {}.", career.commercial.sponsor_name(o.sponsor_id)))
        }
        CommercialAction::Counter { offer_id, percent } => counter(career, offer_id, percent),
        CommercialAction::Hire { candidate_id } => take_on(career, candidate_id),
        CommercialAction::Dismiss { staff_id } => {
            let pos = career.commercial.staff.iter().position(|s| s.id == staff_id).ok_or("Unknown member of staff.")?;
            let s = career.commercial.staff.remove(pos);
            // Three months' pay, or what is left of the contract if less.
            let weeks = s.contract_until.map(|d| (career.date.days_until(d) / 7).clamp(0, 13)).unwrap_or(0);
            let pay = s.wage_weekly * weeks;
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == career.club_id) {
                c.finances.balance -= pay;
            }
            if let Some(cs) = career.clubs.get_mut(&career.club_id) {
                cs.ledger.fees_and_bonuses += pay;
            }
            Ok(format!("{} has left. Settlement: {}.", s.person.full_name(), super::market::money(pay)))
        }
        CommercialAction::Extend { staff_id } => {
            let today = career.date;
            let s = career.commercial.staff.iter_mut().find(|s| s.id == staff_id).ok_or("Unknown member of staff.")?;
            let max_end = end_of(today, 4);
            let from = s.contract_until.unwrap_or(today).max(today);
            if from >= max_end {
                return Err(format!("{} is already under contract until {from}.", s.person.full_name()));
            }
            s.contract_until = Some(end_of(from, 2).min(max_end));
            // Exact ceiling of +10% rounded up to the next £10, minimum +£10 so lower-tier wages <£100/wk still rise.
            let target = (s.wage_weekly * 11 + 9) / 10;
            s.wage_weekly = ((target + 9) / 10 * 10).max(s.wage_weekly + 10);
            Ok(format!("{} has signed until {} on {} a week.", s.person.full_name(), s.contract_until.unwrap(), super::market::money(s.wage_weekly)))
        }
    }
}

fn counter(career: &mut Career, offer_id: u32, percent: u8) -> Result<String, String> {
    let percent = percent.clamp(1, 60);
    let negotiation = f64::from(career.commercial.skill(CommercialRole::CommercialDirector));
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("counter-{offer_id}-{}", career.date)));
    let o = career.commercial.offers.iter_mut().find(|o| o.id == offer_id).ok_or("That offer is no longer on the table.")?;
    if o.countered {
        return Err("They have already answered one request for more. Accept or decline.".into());
    }
    let p = ((1.0 - f64::from(percent) / 40.0) * (0.6 + 0.6 * negotiation / 100.0)).clamp(0.02, 0.95);
    o.countered = true;
    let name = career.commercial.sponsors.iter().find(|s| s.id == o.sponsor_id).map(|s| s.name.clone()).unwrap_or_default();
    if rng.chance(p) {
        o.annual = round_money(o.annual as f64 * (1.0 + f64::from(percent) / 100.0));
        for b in &mut o.bonuses {
            b.amount = round_money(b.amount as f64 * (1.0 + f64::from(percent) / 100.0));
        }
        o.note = format!("{name} agreed to the higher figure.");
        Ok(format!("{name} agreed: {} a year.", super::market::money(o.annual)))
    } else if rng.chance(f64::from(percent) / 50.0) {
        career.commercial.offers.retain(|x| x.id != offer_id);
        Ok(format!("{name} thought the request was too much and walked away."))
    } else {
        o.note = format!("{name} will not go higher. The original offer stands.");
        Ok(format!("{name} will not go higher, but the offer stands."))
    }
}

// ---------------------------------------------------------------- season

/// What the club achieved, for sponsors' bonuses.
pub struct Achieved {
    pub champion: bool,
    pub promoted: bool,
    pub relegated: bool,
    pub top_half: bool,
    pub cups_won: usize,
}

/// Pays the season's bonuses (before the books close).
pub fn season_bonuses(world: &mut World, career: &mut Career, got: &Achieved) {
    let year = career.season.year;
    let today = career.date;
    let mut paid: Vec<(u32, BonusKind, i64)> = Vec::new();
    for d in career.commercial.deals.iter().chain(career.commercial.past.iter()) {
        // The deal was running during the season just finished.
        if d.starts > today || d.ends < Date::new(year, 8, 1) {
            continue;
        }
        // Defense in depth: never pay season-end bonuses on a deleted company.
        if career.commercial.sponsors.iter().any(|s| s.id == d.sponsor_id && s.deleted) {
            continue;
        }
        for b in &d.bonuses {
            let earned = match b.kind {
                BonusKind::Title => got.champion,
                BonusKind::Promotion => got.promoted,
                BonusKind::CupWin => got.cups_won > 0,
                BonusKind::TopHalf => got.top_half,
                BonusKind::Survival => !got.relegated,
            };
            if earned {
                paid.push((d.id, b.kind, b.amount));
            }
        }
    }
    let mut total = 0;
    let mut lines = Vec::new();
    for (deal_id, kind, amount) in paid {
        let Some(d) = career.commercial.deals.iter_mut().chain(career.commercial.past.iter_mut()).find(|d| d.id == deal_id) else { continue };
        d.bonus_paid += amount;
        let sponsor = career.commercial.sponsors.iter().find(|s| s.id == d.sponsor_id).map(|s| s.name.clone()).unwrap_or_default();
        lines.push(format!("{sponsor}: {} bonus, {}", kind.title().to_lowercase(), super::market::money(amount)));
        career.commercial.bonuses.push(BonusPaid { year, sponsor, kind, amount });
        total += amount;
    }
    if total > 0 {
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == career.club_id) {
            c.finances.balance += total;
        }
        if let Some(cs) = career.clubs.get_mut(&career.club_id) {
            cs.ledger.sponsorship += total;
        }
        career.message("Commercial department", "Sponsors' bonuses", format!("{}.\n\nTotal {}.", lines.join("\n"), super::market::money(total)));
    }
}

/// Pays performance bonuses on AI clubs' active sponsorship deals at season end.
pub fn ai_season_bonuses(
    world: &mut World,
    career: &mut Career,
    champions: &[(Id, Id)],
    promoted: &[Id],
    relegated: &[Id],
    cup_winners: &[(Id, Id)],
    tables: &BTreeMap<Id, Vec<Id>>,
) {
    let year = career.season.year;
    let today = career.date;
    let season_start = Date::new(year, 8, 1);
    let user = active_user_club(career);
    if user.is_none() && career.commercial.ready && !career.commercial.deals.is_empty() {
        archive_user_deals_to_ai(career);
    }

    // Map each club to (position, league_size) from final tables.
    let mut pos_map: BTreeMap<Id, (usize, usize)> = BTreeMap::new();
    for order in tables.values() {
        let len = order.len();
        for (i, &club) in order.iter().enumerate() {
            pos_map.insert(club, (i + 1, len));
        }
    }

    let club_ids: Vec<Id> = career.commercial.ai_deals.keys().copied().filter(|&id| Some(id) != user).collect();
    for club in club_ids {
        let (pos, len) = pos_map.get(&club).copied().unwrap_or((0, 0));
        let got = Achieved {
            champion: champions.iter().any(|(_, c)| *c == club),
            promoted: promoted.contains(&club),
            relegated: relegated.contains(&club),
            top_half: pos > 0 && pos * 2 <= len,
            cups_won: cup_winners.iter().filter(|(_, w)| *w == club).count(),
        };
        let mut total = 0i64;
        if let Some(deals) = career.commercial.ai_deals.get_mut(&club) {
            for d in deals.iter_mut() {
                if d.starts > today || d.ends < season_start {
                    continue;
                }
                for b in &d.bonuses {
                    let earned = match b.kind {
                        BonusKind::Title => got.champion,
                        BonusKind::Promotion => got.promoted,
                        BonusKind::CupWin => got.cups_won > 0,
                        BonusKind::TopHalf => got.top_half,
                        BonusKind::Survival => !got.relegated,
                    };
                    if earned {
                        d.bonus_paid += b.amount;
                        total += b.amount;
                    }
                }
            }
        }
        if total > 0 {
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                c.finances.balance += total;
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.sponsorship += total;
            }
        }
    }
}

/// Kit makers only make kits (and training wear); everyone else takes the
/// other slots.
fn fits_slot(s: &Sponsor, slot: Slot) -> bool {
    let maker = s.industry == "Sportswear";
    match slot {
        Slot::KitSupplier => maker,
        Slot::TrainingWear => true,
        _ => !maker,
    }
}

// ---------------------------------------------------------------- other clubs

/// Who sponsors a club in a slot on a day. Both the career's club and seeded
/// AI clubs use their real active deals; before seeding, other clubs fall back
/// to a fixed deterministic draw from the same companies.
pub fn sponsor_of(world: &World, career: &Career, club: Id, slot: Slot, today: Date) -> Option<u32> {
    let c = &career.commercial;
    if active_user_club(career) == Some(club) && c.ready {
        if let Some(d) = c.current(slot, today) {
            return Some(d.sponsor_id);
        }
        if slot == Slot::StadiumNaming {
            if let Some(n) = career.extra.clubhouse.naming.as_ref() {
                if let Some(s) = c.sponsors.iter().find(|s| !s.deleted && s.name == n.sponsor) {
                    return Some(s.id);
                }
            }
        }
        return None;
    }
    if slot == Slot::StadiumNaming {
        if let Some(n) = career.extra.clubhouse.ai_naming.get(&club) {
            if let Some(s) = c.sponsors.iter().find(|s| !s.deleted && s.name == n.sponsor) {
                return Some(s.id);
            }
        }
    }
    if let Some(deals) = c.ai_deals.get(&club) {
        return deals.iter().find(|d| d.slot == slot && d.running(today)).map(|d| d.sponsor_id);
    }
    let tier = tier_of(world, club);
    if slot == Slot::StadiumNaming && !sells_naming(world, career, club) {
        return None;
    }
    let mut choices: Vec<&Sponsor> = c.sponsors.iter().filter(|s| !s.deleted && s.size.suits(tier) && fits_slot(s, slot)).collect();
    if choices.is_empty() {
        return None;
    }
    // Bigger clubs in a tier get the bigger names first.
    choices.sort_by(|a, b| b.size.cmp(&a.size).then(a.id.cmp(&b.id)));
    let key = hash_str(&format!("{}-sponsor-{club}-{slot:?}", career.seed));
    let len = 2 + (key % 3) as i32;
    let offset = ((key >> 8) % len as u64) as i32;
    let spell = (season_of(today) + offset).div_euclid(len);
    let fans = world.club(club).map(|c| f64::from(c.fan_base)).unwrap_or(10_000.0);
    // Share of the list a club this size picks from: the biggest clubs only see the top third.
    let reach = (1.0 - (fans / 60_000.0).min(1.0) * 0.66).max(0.34);
    let n = ((choices.len() as f64 * reach).ceil() as usize).clamp(1, choices.len());
    let pick = (hash_str(&format!("{key}-{spell}")) % n as u64) as usize;
    Some(choices[pick].id)
}

/// Whether a club other than the career's sells its stadium's name: a fixed
/// draw per club, rarer lower down and much rarer for an old ground.
pub fn sells_naming(world: &World, career: &Career, club: Id) -> bool {
    let Some(c) = world.club(club) else { return false };
    let mut share = NAMING_SHARE()[usize::from(c.tier.clamp(1, 5)) - 1];
    if world.stadium(c.stadium_id).is_some_and(|s| s.opened > 0 && s.opened < HISTORIC_BEFORE()) {
        share *= HISTORIC_FACTOR();
    }
    let roll = (hash_str(&format!("{}-naming-{club}", career.seed)) % 10_000) as f64 / 10_000.0;
    roll < share
}

/// The sponsor's name for a club and slot today, if there is one.
pub fn sponsor_name_of(world: &World, career: &Career, club: Id, slot: Slot) -> Option<String> {
    sponsor_of(world, career, club, slot, career.date).and_then(|id| career.commercial.sponsor(id)).map(|s| s.name.clone())
}

// ---------------------------------------------------------------- companies

/// A club a company sponsors today.
#[derive(Debug, Clone, Serialize)]
pub struct CompanyClub {
    pub club_id: Id,
    pub club: String,
    pub slot: Slot,
    pub slot_title: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompanyView {
    #[serde(flatten)]
    pub sponsor: Sponsor,
    /// Stars from 1 (local) to 4 (global).
    pub stars: u8,
    pub size_title: String,
    pub kit_maker: bool,
    pub clubs: Vec<CompanyClub>,
    /// Deals with your club now or signed to start.
    pub yours: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Companies {
    pub companies: Vec<CompanyView>,
    pub industries: Vec<String>,
    /// False for careers made before the fixed brand list.
    pub catalogue: bool,
}

impl SponsorSize {
    pub fn stars(self) -> u8 {
        match self {
            SponsorSize::Local => 1,
            SponsorSize::Regional => 2,
            SponsorSize::National => 3,
            SponsorSize::Global => 4,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SponsorSize::Local => "Local",
            SponsorSize::Regional => "Regional",
            SponsorSize::National => "National",
            SponsorSize::Global => "Global",
        }
    }
}

/// Makes sure the career has its companies, even before the department is
/// set up (a manager between jobs still sees the brands).
pub fn ensure_companies(career: &mut Career) {
    if career.commercial.sponsors.is_empty() {
        career.commercial.sponsors = super::brands::catalogue();
    }
    if career.commercial.next_id < 1000 {
        career.commercial.next_id = 1000;
    }
}

/// Every company in the career, with the clubs each one sponsors.
pub fn companies(world: &World, career: &Career) -> Companies {
    let today = career.date;
    let mut by: std::collections::BTreeMap<u32, Vec<CompanyClub>> = Default::default();
    for club in &world.clubs {
        for slot in Slot::ALL {
            if let Some(id) = sponsor_of(world, career, club.id, slot, today) {
                by.entry(id).or_default().push(CompanyClub { club_id: club.id, club: club.name.clone(), slot, slot_title: slot.title().into() });
            }
        }
    }
    let c = &career.commercial;
    let user_active = active_user_club(career).is_some();
    let mut companies: Vec<CompanyView> = c
        .sponsors
        .iter()
        .filter(|s| !s.deleted)
        .map(|s| {
            let mut clubs = by.remove(&s.id).unwrap_or_default();
            clubs.sort_by(|a, b| a.slot.cmp(&b.slot).then(a.club.cmp(&b.club)));
            let mut yours: Vec<String> = if user_active {
                c.deals.iter().filter(|d| d.sponsor_id == s.id && d.ends >= today).map(|d| format!("{} until {}", d.slot.title(), d.ends)).collect()
            } else {
                Vec::new()
            };
            if user_active {
                if let Some(n) = career.extra.clubhouse.naming.as_ref() {
                    if n.sponsor == s.name && !c.deals.iter().any(|d| d.slot == Slot::StadiumNaming && d.ends >= today) {
                        yours.push(format!("{} until {}", Slot::StadiumNaming.title(), Date::new(n.until, 6, 30)));
                    }
                }
            }
            CompanyView { sponsor: s.clone(), stars: s.size.stars(), size_title: s.size.title().into(), kit_maker: s.industry == "Sportswear", clubs, yours }
        })
        .collect();
    companies.sort_by(|a, b| b.kit_maker.cmp(&a.kit_maker).then(b.stars.cmp(&a.stars)).then(a.sponsor.name.cmp(&b.sponsor.name)));
    let mut industries: Vec<String> = c.sponsors.iter().map(|s| s.industry.clone()).collect();
    industries.sort();
    industries.dedup();
    Companies { companies, industries, catalogue: super::brands::is_catalogue(&c.sponsors) }
}

/// Changes to the companies. Anyone can edit them (it is the game's
/// database), whatever their job at the club.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CompanyAction {
    /// Edit a company, or add one when `id` is 0.
    Save { id: u32, name: String, industry: String, size: SponsorSize, colours: Vec<String>, logo: String },
    /// Remove a company. Its deals with your club end today and its offers go.
    Delete { id: u32 },
}

pub fn company_act(world: &World, career: &mut Career, action: CompanyAction) -> Result<String, String> {
    ensure_companies(career);
    let today = career.date;
    let has_user_club = active_user_club(career).is_some();
    let user_naming = career.extra.clubhouse.naming.as_ref().map(|n| (n.sponsor.clone(), n.until));
    let c = &mut career.commercial;
    match action {
        CompanyAction::Save { id, name, industry, size, colours, logo } => {
            let name = name.trim().to_string();
            if name.is_empty() {
                return Err("A company needs a name.".into());
            }
            if c.sponsors.iter().any(|s| s.id != id && !s.deleted && s.name.eq_ignore_ascii_case(&name)) {
                return Err(format!("There is already a company called {name}."));
            }
            let colours: Vec<String> = colours.into_iter().filter(|x| is_hex(x)).take(2).collect();
            let industry = if industry.trim().is_empty() { "Other".to_string() } else { industry.trim().to_string() };
            if id == 0 {
                let id = c.sponsors.iter().map(|s| s.id).max().unwrap_or(0).max(999) + 1;
                c.sponsors.push(Sponsor { id, name: name.clone(), industry, size, colours, logo: logo.trim().into(), deleted: false });
                return Ok(format!("{name} added."));
            }
            let s = c.sponsors.iter_mut().find(|s| s.id == id).ok_or("No such company.")?;
            s.name = name.clone();
            s.industry = industry;
            s.size = size;
            s.colours = colours;
            s.logo = logo.trim().into();
            Ok(format!("{name} saved."))
        }
        CompanyAction::Delete { id } => {
            let name = c.sponsors.iter().find(|s| s.id == id && !s.deleted).map(|s| s.name.clone()).ok_or("No such company.")?;
            if has_user_club {
                let active_deal = c.deals.iter().any(|d| d.sponsor_id == id && d.ends >= today);
                let active_naming = user_naming.as_ref().is_some_and(|(sp, until)| Date::new(*until, 6, 30) >= today && sp.eq_ignore_ascii_case(&name));
                if active_deal || active_naming {
                    return Err(format!("{name} currently sponsors your club. Wait for their deal to finish before removing them."));
                }
            }
            let s = c.sponsors.iter_mut().find(|s| s.id == id && !s.deleted).ok_or("No such company.")?;
            s.deleted = true;
            c.offers.retain(|o| o.sponsor_id != id);
            let (gone, keep): (Vec<SponsorDeal>, Vec<SponsorDeal>) = std::mem::take(&mut c.deals).into_iter().partition(|d| d.sponsor_id == id);
            c.deals = keep;
            for deals in c.ai_deals.values_mut() {
                deals.retain(|d| d.sponsor_id != id);
            }
            let mut ended = Vec::new();
            for mut d in gone {
                if d.starts <= today {
                    d.ends = today;
                    ended.push(d.slot.title().to_lowercase());
                    c.past.push(d);
                }
            }
            let club = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();
            if ended.is_empty() {
                Ok(format!("{name} removed."))
            } else {
                let text = format!("{name} removed. Their deal as {club}'s {} ended today.", ended.join(" and "));
                career.message("Commercial department", &format!("{name} deal ended"), text.clone());
                Ok(text)
            }
        }
    }
}

fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

// ---------------------------------------------------------------- view

#[derive(Debug, Clone, Serialize)]
pub struct DealView {
    #[serde(flatten)]
    pub deal: SponsorDeal,
    pub sponsor: String,
    pub industry: String,
    pub size: SponsorSize,
    pub slot_title: String,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OfferView {
    #[serde(flatten)]
    pub offer: SponsorOffer,
    pub sponsor: String,
    pub industry: String,
    pub size: SponsorSize,
    pub slot_title: String,
    /// Typical value of the slot, for comparison.
    pub typical: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SlotView {
    pub slot: Slot,
    pub title: String,
    pub current: Option<DealView>,
    /// A deal signed to start later.
    pub next: Option<DealView>,
    pub offers: Vec<OfferView>,
    pub needs_sponsor: bool,
    pub typical: i64,
    /// Optional explanatory note (e.g. clubhouse stadium naming rights paid annually).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StaffView {
    #[serde(flatten)]
    pub staff: CommercialStaff,
    pub name: String,
    pub age: u32,
    pub role_title: String,
    pub skill: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommercialView {
    pub can_manage: bool,
    pub pot: i64,
    pub weekly_sponsorship: i64,
    pub weekly_shop: i64,
    pub weekly_wages: i64,
    pub slots: Vec<SlotView>,
    pub staff: Vec<StaffView>,
    /// Empty jobs.
    pub vacancies: Vec<String>,
    pub candidates: Vec<StaffView>,
    pub bonuses: Vec<BonusPaid>,
    pub past: Vec<DealView>,
    /// What each role does, for tooltips.
    pub roles: Vec<(CommercialRole, String, String)>,
}

fn deal_view(c: &Commercial, d: &SponsorDeal, today: Date) -> DealView {
    let s = c.sponsor(d.sponsor_id);
    DealView {
        deal: d.clone(),
        sponsor: s.map(|s| s.name.clone()).unwrap_or_default(),
        industry: s.map(|s| s.industry.clone()).unwrap_or_default(),
        size: s.map(|s| s.size).unwrap_or(SponsorSize::Local),
        slot_title: d.slot.title().into(),
        running: d.running(today),
    }
}

fn staff_view(world: &World, s: &CommercialStaff) -> StaffView {
    StaffView { staff: s.clone(), name: s.person.full_name(), age: world.age(&s.person), role_title: s.role.title().into(), skill: s.skill() }
}

pub fn view(world: &World, career: &Career) -> CommercialView {
    let c = &career.commercial;
    let today = career.date;
    let pot = pot(world, career.club_id);
    let w = week(world, career);
    let slots = Slot::ALL
        .iter()
        .map(|&slot| {
            let typical = round_money(pot as f64 * slot.share());
            let mut note = None;
            let current = c.current(slot, today).map(|d| deal_view(c, d, today)).or_else(|| {
                if slot != Slot::StadiumNaming {
                    return None;
                }
                let n = career.extra.clubhouse.naming.as_ref()?;
                let ends = Date::new(n.until, 6, 30);
                if ends < today {
                    return None;
                }
                let s = c.sponsors.iter().find(|s| !s.deleted && s.name.eq_ignore_ascii_case(&n.sponsor));
                note = Some("Stadium naming rights deal (paid annually at season start)".into());
                Some(DealView {
                    deal: SponsorDeal {
                        id: 0,
                        slot: Slot::StadiumNaming,
                        sponsor_id: s.map(|x| x.id).unwrap_or(0),
                        annual: n.yearly,
                        starts: Date::new(season_of(today), 7, 1).min(today),
                        ends,
                        bonuses: Vec::new(),
                        bonus_paid: 0,
                    },
                    sponsor: n.sponsor.clone(),
                    industry: s.map(|x| x.industry.clone()).unwrap_or_else(|| "Stadium naming".into()),
                    size: s.map(|x| x.size).unwrap_or(SponsorSize::National),
                    slot_title: slot.title().into(),
                    running: true,
                })
            });
            SlotView {
                slot,
                title: slot.title().into(),
                current,
                next: c.deals.iter().filter(|d| d.slot == slot && d.starts > today).min_by_key(|d| d.starts).map(|d| deal_view(c, d, today)),
                offers: c
                    .offers
                    .iter()
                    .filter(|o| o.slot == slot)
                    .map(|o| {
                        let s = c.sponsor(o.sponsor_id);
                        OfferView {
                            offer: o.clone(),
                            sponsor: s.map(|s| s.name.clone()).unwrap_or_default(),
                            industry: s.map(|s| s.industry.clone()).unwrap_or_default(),
                            size: s.map(|s| s.size).unwrap_or(SponsorSize::Local),
                            slot_title: slot.title().into(),
                            typical,
                        }
                    })
                    .collect(),
                needs_sponsor: c.needs(slot, today) && !(slot == Slot::StadiumNaming && career.extra.clubhouse.naming.is_some()),
                typical,
                note,
            }
        })
        .collect();
    let mut staff: Vec<StaffView> = c.staff.iter().map(|s| staff_view(world, s)).collect();
    staff.sort_by_key(|s| s.staff.role);
    let vacancies = CommercialRole::ALL.iter().filter(|r| c.head(**r).is_none()).map(|r| r.title().to_string()).collect();
    let mut candidates: Vec<StaffView> = c.candidates.iter().map(|s| staff_view(world, s)).collect();
    candidates.sort_by(|a, b| a.staff.role.cmp(&b.staff.role).then(b.skill.cmp(&a.skill)));
    CommercialView {
        can_manage: career.seat.owner && !career.sacked,
        pot,
        weekly_sponsorship: w.sponsorship,
        weekly_shop: w.shop,
        weekly_wages: w.wages,
        slots,
        staff,
        vacancies,
        candidates,
        bonuses: c.bonuses.iter().rev().take(30).cloned().collect(),
        past: c.past.iter().rev().take(20).map(|d| deal_view(c, d, today)).collect(),
        roles: vec![
            (
                CommercialRole::CommercialDirector,
                "Negotiation".into(),
                "Prices every offer: a strong negotiator gets better terms and more yes answers when you ask for more.".into(),
            ),
            (CommercialRole::PartnershipsManager, "Network".into(), "Finds sponsors: more offers each week, and from bigger companies.".into()),
            (CommercialRole::MarketingManager, "Marketing".into(), "Runs the shop, hospitality and the brand: lifts the non-sponsor commercial income.".into()),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_shares_add_up() {
        let total: f64 = Slot::ALL.iter().map(|s| s.share()).sum();
        assert!((total - 1.0).abs() < 1e-9);
    }

    #[test]
    fn deals_end_in_june() {
        assert_eq!(end_of(Date::new(2026, 8, 8), 1), Date::new(2027, 6, 30));
        assert_eq!(end_of(Date::new(2027, 3, 1), 2), Date::new(2028, 6, 30));
    }

    #[test]
    fn commercial_scales_with_reputation_and_tier() {
        let annual_pl = weekly_for(90, 90, 50_000, 1) * 52;
        assert!(annual_pl > 80_000_000 && annual_pl < 220_000_000, "big PL annual commercial: {annual_pl}");

        let annual_champ = weekly_for(90, 90, 50_000, 2) * 52;
        assert!(annual_champ > 25_000_000 && annual_champ < annual_pl, "relegated annual commercial: {annual_champ}");

        let annual_mid = weekly_for(65, 0, 20_000, 1) * 52;
        assert!(annual_mid < annual_pl / 4, "mid-table commercial should be well below elite: {annual_mid}");
    }
}
