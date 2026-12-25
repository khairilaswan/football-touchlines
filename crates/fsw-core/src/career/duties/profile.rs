//! Delegation profiles: how far each duty is handed over (do it, ask first,
//! or only suggest), the spending and risk limits staff work within, the
//! duty's own rules, and the trust the player builds in each person.
//!
//! Staff who act on their own judgement sometimes get it wrong. A weaker
//! person makes more mistakes, a bold limit makes them likelier, and a
//! person the player has come to trust makes fewer. Every mistake is
//! reported in the inbox and costs trust; every job done well earns a
//! little, and trust grows with time on the job.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Id, World};

use super::{Duty, Holder};
use crate::career::Career;

crate::knobs! {
    TRUST in "duties.trust", group "club", section "Delegation: trust and mistakes";
    /// Trust a new member of staff starts with, 0 to 100.
    pub START: i32 = 40;
    /// Trust gained for each job done well on their own.
    pub GOOD_JOB: i32 = 1;
    /// Trust gained each month someone holds duties without a mistake.
    pub MONTHLY: i32 = 2;
    /// Trust lost for a mistake.
    pub MISTAKE: i32 = 8;
    /// Chance of a mistake for a person of middling ability (50) acting on
    /// their own, before risk and trust.
    pub BASE_CHANCE: f64 = 0.06;
    /// How much faster the chance of a mistake rises as ability falls (power).
    pub ABILITY_CURVE: f64 = 1.6;
    /// Mistake chance multiplier for a cautious, balanced and bold limit.
    pub RISK_FACTOR: [f64; 3] = [0.6, 1.0, 1.5] => labels ["Cautious", "Balanced", "Bold"];
    /// Mistake chance multiplier at no trust; full trust gives (2 - this).
    pub DISTRUST_FACTOR: f64 = 1.3;
    /// Trust at which staff are "trusted", and at which they are your right hand.
    pub TRUSTED: i32 = 60;
    /// Trust at which someone becomes your right hand.
    pub RIGHT_HAND: i32 = 80;
}

const MISTAKES_KEPT: usize = 60;

/// How much staff may risk on the player's behalf.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Cautious,
    #[default]
    Balanced,
    Bold,
}

impl Risk {
    pub fn index(self) -> usize {
        match self {
            Risk::Cautious => 0,
            Risk::Balanced => 1,
            Risk::Bold => 2,
        }
    }

    /// -1, 0 or 1.
    pub fn sign(self) -> i8 {
        self.index() as i8 - 1
    }
}

/// The limits and rules of one duty.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    /// Most they may spend on one thing; `None` uses the club's own budget.
    pub spend: Option<i64>,
    pub risk: Risk,
    /// The duty's own settings, by key (see [`Opt`]).
    pub opts: BTreeMap<String, i64>,
}

/// Sentinel value for duty options running in automatic mode.
pub const AUTO: i64 = -1;

/// A setting of one duty, shown in its profile.
#[derive(Debug, Clone, Serialize)]
pub struct Opt {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub min: i64,
    pub max: i64,
    pub default: i64,
    /// "%", "min", "players", ... or "" for a plain number.
    pub unit: &'static str,
    /// On/off when true (0 or 1).
    pub toggle: bool,
    /// Names for each value from `min`, when the setting is a choice.
    pub choices: &'static [&'static str],
    /// Whether the setting can run in Auto mode (`AUTO`, i.e. `-1`).
    pub supports_auto: bool,
    /// Value pre-filled when switching from Auto to Custom.
    pub custom_default: i64,
    /// Explanation shown when Auto mode is selected.
    pub auto_help: &'static str,
}

const fn num(key: &'static str, label: &'static str, help: &'static str, min: i64, max: i64, default: i64, unit: &'static str) -> Opt {
    Opt {
        key,
        label,
        help,
        min,
        max,
        default,
        unit,
        toggle: false,
        choices: &[],
        supports_auto: false,
        custom_default: default,
        auto_help: "",
    }
}

const fn num_auto(
    key: &'static str,
    label: &'static str,
    help: &'static str,
    auto_help: &'static str,
    min: i64,
    max: i64,
    custom_default: i64,
    unit: &'static str,
) -> Opt {
    Opt {
        key,
        label,
        help,
        min,
        max,
        default: AUTO,
        unit,
        toggle: false,
        choices: &[],
        supports_auto: true,
        custom_default,
        auto_help,
    }
}

const fn toggle(key: &'static str, label: &'static str, help: &'static str, on: bool) -> Opt {
    Opt {
        key,
        label,
        help,
        min: 0,
        max: 1,
        default: on as i64,
        unit: "",
        toggle: true,
        choices: &[],
        supports_auto: false,
        custom_default: on as i64,
        auto_help: "",
    }
}

const fn choice(key: &'static str, label: &'static str, help: &'static str, default: i64, choices: &'static [&'static str]) -> Opt {
    Opt {
        key,
        label,
        help,
        min: 0,
        max: choices.len() as i64 - 1,
        default,
        unit: "",
        toggle: false,
        choices,
        supports_auto: false,
        custom_default: default,
        auto_help: "",
    }
}

/// The settings each duty has.
pub fn options(duty: Duty) -> Vec<Opt> {
    match duty {
        Duty::Rotation => vec![
            num(
                "rest_below",
                "Rest players below",
                "Starters whose condition is below this are rested (a cautious limit rests a little earlier, a bold one later).",
                60,
                95,
                80,
                "%",
            ),
            num(
                "cup_changes",
                "Changes for cup ties",
                "How many regulars to rest for early cup rounds and games with nothing riding on them.",
                0,
                6,
                3,
                "players",
            ),
        ],
        Duty::MatchSubs => vec![
            num(
                "from_minute",
                "No changes before",
                "Substitutions for tiredness start at this minute. Injured players are replaced at once.",
                30,
                85,
                60,
                "min",
            ),
            num("tired_below", "Replace players below", "A player whose fitness falls below this comes off.", 40, 95, 75, "%"),
            num("max_subs", "Most changes", "The bench never makes more substitutions than this; the rest are yours.", 1, 5, 5, "subs"),
            toggle("keep_one", "Keep one change for an injury", "Until late on, one substitution is held back in case someone gets hurt.", true),
        ],
        Duty::Shouts => vec![],
        Duty::TeamTalks => vec![
            toggle("before", "Before the match", "The pre-match talk in the dressing room, if you have not given one.", true),
            toggle("half_time", "At half time", "The half-time talk during the match.", true),
            toggle("after", "After the match", "A few words after the final whistle, if you have not spoken.", true),
        ],
        Duty::SetPieces => vec![toggle(
            "routines",
            "Work out routines for each opponent",
            "Corner and free-kick routines set for the next opponent's height and marking.",
            true,
        )],
        Duty::OppositionReports => vec![toggle(
            "orders",
            "Also set opposition instructions",
            "Tight marking, showing onto the weaker foot and closing down for the opponent's key players.",
            false,
        )],
        Duty::YouthPromotion => vec![num("quota", "Promotions a season", "Most academy players moved up to the senior squad each season.", 0, 8, 3, "players")],
        Duty::LoanListing => vec![num_auto(
            "recall_below",
            "Recall loanees playing under",
            "A player out on loan who plays less than this share of his club's games is brought back.",
            "Auto sets the playing-time floor per loanee from his age, potential and the loan club's level.",
            0,
            60,
            25,
            "%",
        )],
        Duty::TicketPrices => {
            vec![num("target_fill", "Aim for a ground this full", "Prices go up when crowds beat this and down when they fall well short.", 60, 100, 92, "%")]
        }
        Duty::Discipline => vec![choice(
            "strictness",
            "How strict",
            "Lenient: warnings first. Fair: by how serious it is. Strict: fines for everything.",
            1,
            &["Lenient", "Fair", "Strict"],
        )],
        Duty::TeamBonding => {
            vec![num("cohesion_below", "Hold an event when cohesion falls below", "Team bonding when the dressing room starts to split.", 20, 80, 50, "")]
        }
        Duty::Promises => {
            vec![toggle("start", "Pick players to keep playing-time promises", "Promised players are put in the side before the promise runs out.", true)]
        }
        Duty::SquadPlan => {
            vec![toggle("needs", "Add gaps to the recruitment list", "Positions the plan says will be short go on the deal room's list of needs.", true)]
        }
        Duty::SellSurplus => vec![num("min_age", "Only list players aged", "Younger players are kept to develop, or loaned instead.", 18, 35, 24, "and over")],
        Duty::Mentoring => vec![num("pairs", "Most mentoring pairs", "How many young players get an experienced mentor at once.", 1, 8, 4, "pairs")],
        Duty::Media => vec![
            toggle("posts", "Post on the club's Kickfeed account", "Match previews, results and news on the club account.", true),
            toggle("rumours", "Warn me about rumours", "Tell you when a story about our players is going round.", true),
        ],
        Duty::Friendlies => vec![toggle("camp", "Book a pre-season training camp", "Within the spending limit.", true)],
        Duty::FacilityUpkeep => {
            vec![num("repair_below", "Repair facilities worn below", "Facilities in worse condition than this are put right.", 30, 90, 60, "%")]
        }
        Duty::Welfare => {
            vec![toggle("family", "Help new signings and their families settle", "A family liaison for players who moved from abroad or far away.", true)]
        }
        _ => vec![],
    }
}

/// Whether the duty spends money, so has a spending limit.
pub fn spends(duty: Duty) -> bool {
    matches!(
        duty,
        Duty::TransferBids
            | Duty::StaffHiring
            | Duty::InjuryTreatment
            | Duty::TeamBonding
            | Duty::Community
            | Duty::FacilityUpkeep
            | Duty::Friendlies
            | Duty::Renewals
    )
}

/// What the spending limit means for a duty.
pub fn spend_label(duty: Duty) -> &'static str {
    match duty {
        Duty::TransferBids => "Largest bid",
        Duty::StaffHiring => "Highest weekly wage",
        Duty::Renewals => "Highest weekly wage",
        Duty::InjuryTreatment => "Most on one treatment",
        Duty::TeamBonding => "Most on one event",
        Duty::Community => "Most a month",
        Duty::FacilityUpkeep => "Most on one repair",
        Duty::Friendlies => "Most on a training camp",
        _ => "Spending limit",
    }
}

/// Whether the duty has a risk setting.
pub fn risky(duty: Duty) -> bool {
    matches!(
        duty,
        Duty::Rotation
            | Duty::MatchSubs
            | Duty::ReturnFromInjury
            | Duty::TransferBids
            | Duty::YouthPromotion
            | Duty::Workload
            | Duty::SellSurplus
            | Duty::IncomingBids
    )
}

/// What cautious and bold mean for a duty.
pub fn risk_help(duty: Duty) -> &'static str {
    match duty {
        Duty::Rotation => "Cautious rests players earlier; bold keeps the strongest side out longer.",
        Duty::MatchSubs => "Cautious makes like-for-like changes only; bold sends on another forward when we are behind.",
        Duty::ReturnFromInjury => {
            "Cautious eases players back with light training; bold rushes regulars back for big games (fit now, fragile for three weeks)."
        }
        Duty::TransferBids => "Cautious opens low; bold bids close to or above the asking price to get it done.",
        Duty::YouthPromotion => "Cautious waits until a player is clearly ready; bold gives youngsters a chance earlier.",
        Duty::Workload => "Cautious rests players at the first sign of fatigue; bold lets them play through it.",
        Duty::SellSurplus => "Cautious lists only clear surplus; bold also lists fringe players.",
        Duty::IncomingBids => "Cautious holds out for more; bold takes good offers sooner.",
        _ => "",
    }
}

/// A default spending limit when the player has set none.
pub fn default_spend(world: &World, career: &Career, duty: Duty) -> Option<i64> {
    let club = world.club(career.club_id)?;
    let tier = crate::worldgen::tier_index(club.tier);
    Some(match duty {
        Duty::TransferBids => club.finances.transfer_budget.max(0),
        Duty::StaffHiring | Duty::Renewals => crate::career::market::wage_room(world, career.club_id).max(0),
        Duty::InjuryTreatment => [60_000, 25_000, 10_000, 5_000, 3_000][tier],
        Duty::TeamBonding => [80_000, 30_000, 12_000, 5_000, 2_500][tier],
        Duty::Community => [40_000, 15_000, 6_000, 2_500, 1_000][tier],
        Duty::FacilityUpkeep => crate::career::facilities::spot_limit(world, career),
        Duty::Friendlies => [400_000, 150_000, 60_000, 25_000, 10_000][tier],
        _ => return None,
    })
}

/// The spending limit in force for a duty.
pub fn spend(world: &World, career: &Career, duty: Duty) -> Option<i64> {
    career.duties.assigned.get(&duty).and_then(|a| a.limits.spend).or_else(|| default_spend(world, career, duty))
}

pub fn risk(career: &Career, duty: Duty) -> Risk {
    career.duties.assigned.get(&duty).map(|a| a.limits.risk).unwrap_or_default()
}

/// A duty's setting, or its default.
pub fn opt(career: &Career, duty: Duty, key: &str) -> i64 {
    let spec = options(duty).into_iter().find(|o| o.key == key);
    let default = spec.as_ref().map(|o| o.default).unwrap_or(0);
    let v = career.duties.assigned.get(&duty).and_then(|a| a.limits.opts.get(key)).copied().unwrap_or(default);
    match spec {
        Some(o) if o.supports_auto && v < 0 => AUTO,
        Some(o) => v.clamp(o.min, o.max),
        None => v,
    }
}

pub fn on(career: &Career, duty: Duty, key: &str) -> bool {
    opt(career, duty, key) != 0
}

// ------------------------------------------------------------------ trust

/// What the player has seen of one person's work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trust {
    pub score: i32,
    #[serde(default)]
    pub good: u32,
    #[serde(default)]
    pub mistakes: u32,
    #[serde(default)]
    pub last_mistake: Option<Date>,
    /// Milestones already announced (60, 80).
    #[serde(default)]
    pub told: u8,
}

impl Default for Trust {
    fn default() -> Self {
        Trust { score: START(), good: 0, mistakes: 0, last_mistake: None, told: 0 }
    }
}

pub fn trust(career: &Career, id: Id) -> Trust {
    career.duties.trust.get(&id).cloned().unwrap_or_default()
}

pub fn trust_word(score: i32) -> &'static str {
    if score >= RIGHT_HAND() {
        "Your right hand"
    } else if score >= TRUSTED() {
        "Trusted"
    } else if score >= 30 {
        "Proving themselves"
    } else {
        "On thin ice"
    }
}

fn staff_id(h: Holder) -> Option<Id> {
    match h {
        Holder::Staff { id } => Some(id),
        _ => None,
    }
}

/// A job done well on their own.
pub(crate) fn earned(world: &World, career: &mut Career, h: Holder) {
    let Some(id) = staff_id(h) else { return };
    let t = career.duties.trust.entry(id).or_default();
    t.good += 1;
    t.score = (t.score + GOOD_JOB()).min(100);
    milestone(world, career, id);
}

/// Monthly: trust grows for everyone who held duties without a mistake
/// this month.
pub(crate) fn monthly(world: &World, career: &mut Career) {
    let today = career.date;
    let mut holders: Vec<Id> = career.duties.assigned.values().filter_map(|a| staff_id(a.holder)).collect();
    holders.sort_unstable();
    holders.dedup();
    for id in holders {
        let t = career.duties.trust.entry(id).or_default();
        if t.last_mistake.is_none_or(|d| d.days_until(today) > 30) {
            t.score = (t.score + MONTHLY()).min(100);
        }
        milestone(world, career, id);
    }
}

fn milestone(world: &World, career: &mut Career, id: Id) {
    let t = career.duties.trust.get(&id).cloned().unwrap_or_default();
    let step = if t.score >= RIGHT_HAND() {
        2
    } else if t.score >= TRUSTED() {
        1
    } else {
        0
    };
    if step <= t.told {
        return;
    }
    if let Some(x) = career.duties.trust.get_mut(&id) {
        x.told = step;
    }
    let Some(s) = world.staff.iter().find(|s| s.id == id) else { return };
    let name = s.person.full_name();
    let held: Vec<&str> = career.duties.assigned.iter().filter(|(_, a)| a.holder == Holder::Staff { id }).map(|(d, _)| d.title()).collect();
    let body = if step == 2 {
        format!(
            "{name} has become someone you can rely on completely: {} jobs done well and {} mistakes. You could let them do more without asking you first.",
            t.good, t.mistakes
        )
    } else {
        format!(
            "{name} has earned your trust ({} jobs done well, {} mistakes). They look after: {}. You could hand them more, or let them act without asking.",
            t.good,
            t.mistakes,
            held.join(", ").to_lowercase()
        )
    };
    career.message("Club secretary", &format!("{name} has earned your trust"), body);
}

// --------------------------------------------------------------- mistakes

/// A mistake staff made acting on the player's behalf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mistake {
    pub date: Date,
    pub duty: Duty,
    pub who: String,
    #[serde(default)]
    pub staff: Option<Id>,
    pub text: String,
    /// Money it cost, if any.
    #[serde(default)]
    pub cost: i64,
}

/// The chance a holder gets a duty wrong when acting alone.
pub fn mistake_chance(career: &Career, duty: Duty, competence: u8, h: Holder) -> f64 {
    let ability = f64::from(competence.clamp(1, 100));
    let base = BASE_CHANCE() * ((100.0 - ability) / 50.0).powf(ABILITY_CURVE());
    let risk = RISK_FACTOR()[risk(career, duty).index()];
    let trust = staff_id(h).map(|id| trust(career, id).score).unwrap_or(START());
    let distrust = DISTRUST_FACTOR() - (DISTRUST_FACTOR() - 1.0) * 2.0 * f64::from(trust.clamp(0, 100)) / 100.0;
    (base * risk * distrust).clamp(0.0, 0.6)
}

/// Rolls for a mistake: the same day, duty and subject always give the same answer.
pub(crate) fn slips(career: &Career, duty: Duty, competence: u8, h: Holder, subject: &str) -> bool {
    let p = mistake_chance(career, duty, competence, h);
    p > 0.0 && career.rng(&format!("slip-{duty:?}-{subject}")).chance(p)
}

/// Records a mistake: the log, the inbox and lost trust. The person owns
/// up if they are professional about it; otherwise the assistant tells you.
pub(crate) fn record(world: &World, career: &mut Career, duty: Duty, h: Holder, who: &str, text: String, cost: i64) {
    let staff = staff_id(h);
    let honest = staff.and_then(|id| world.staff.iter().find(|s| s.id == id)).is_some_and(|s| s.personality.professionalism >= 55);
    let today = career.date;
    if let Some(id) = staff {
        let t = career.duties.trust.entry(id).or_default();
        t.mistakes += 1;
        t.score = (t.score - MISTAKE()).max(0);
        t.last_mistake = Some(today);
    }
    career.duties.mistakes.push(Mistake { date: today, duty, who: who.into(), staff, text: text.clone(), cost });
    if career.duties.mistakes.len() > MISTAKES_KEPT {
        career.duties.mistakes.remove(0);
    }
    let (from, body) = if honest || staff.is_none() {
        (who.to_string(), format!("I got this one wrong, and I would rather you heard it from me: {}", lower_first(&text)))
    } else {
        let reporter = world
            .club_staff(career.club_id)
            .find(|s| s.role == crate::model::StaffRole::AssistantManager && Some(s.id) != staff)
            .map(|s| s.person.full_name())
            .unwrap_or_else(|| "Club secretary".into());
        (reporter, format!("A word about {who}'s work on \"{}\": {}", duty.title().to_lowercase(), lower_first(&text)))
    };
    career.message(&from, &format!("A mistake: {}", duty.title().to_lowercase()), body);
    super::log(career, duty, who, format!("Mistake: {text}"));
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
