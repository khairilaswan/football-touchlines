//! The Performance Dynamics System (PDS): temporary states that lift or drop
//! how a person performs, for players, teams and the manager.
//!
//! A state ("modifier") is triggered by something that happened: a team
//! talk, a night out, a hat-trick, a derby, a row. Each one changes some
//! attributes by a percentage (and peak states also by flat points), lasts
//! for a while, and may be hidden from the human player. This module holds
//! the shared parts: the catalogue of states ([`tuning`]) and the maths that
//! turns a set of states into the attributes a player plays with
//! ([`apply`]). The career keeps who has which state (`career::pds`); the
//! match engine keeps the states that come and go during a match.
//!
//! Every number lives in [`tuning`], so the Developer Studio can take them
//! over later without hunting through the code.

pub mod apply;
pub mod tuning;

use serde::{Deserialize, Serialize};

pub use apply::{cap_of, effective, Active};
pub use tuning::{def, DEFS};

/// Every state the system knows. Serialised by name, so new ones can be
/// added anywhere in the list.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    // ---- players: lifts
    Inspired,
    ConfidenceBoost,
    Motivated,
    PointToProve,
    ContractYear,
    SettledIn,
    FanFavourite,
    BigGameBuzz,
    FreshLegs,
    CaptainsArmband,
    ProudFather,
    HatTrickHero,
    RevengeMatch,
    LegendNight,
    TournamentHero,
    LastDance,
    HometownHero,
    FaithRestored,
    OnSong,
    MentorsWord,
    Buzzing,
    MediaDarling,
    // ---- players: drops
    Distracted,
    Homesick,
    Hungover,
    Frustrated,
    Burnout,
    FearOfInjury,
    Complacent,
    Scapegoat,
    FamilyWorries,
    WantsOut,
    Exiled,
    PressureCooker,
    Unsettled,
    OffDay,
    BigGameNerves,
    ToxicInfluence,
    // ---- between two players
    Partnership,
    Feud,
    // ---- whole team
    Momentum,
    LosingSlump,
    FortressHome,
    DerbyFever,
    SiegeMentality,
    NewManagerBounce,
    RelegationNerves,
    HolidayMode,
    TitlePressure,
    CupRunBelief,
    DividedDressingRoom,
    UnitedDressingRoom,
    EuropeanHangover,
    GoldenGeneration,
    CaptainLost,
    UnderdogSpirit,
    RivalMindGames,
    RivalFiredUp,
    ElectricAtmosphere,
    HostileCrowd,
    ToxicCrowd,
    // ---- the human manager
    Honeymoon,
    UnderPressure,
    RespectedVoice,
    CredibilityHit,
    // ---- during a match only
    Rattled,
    NervousDebut,
    AdrenalineRush,
    InTheZone,
    SecondWind,
    BookedAndCareful,
    SeeingRed,
    LeadersShout,
    ContagiousFear,
    ComplacentLead,
    ComebackMentality,
    FreshLegsSub,
    CrowdSurge,
    InspiredTalk,
    Deflated,
}

/// Who a state belongs to.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Player,
    /// Held by two players; counts only when both play.
    Pair,
    Team,
    Manager,
    /// Comes and goes inside a match.
    Live,
}

/// Who can see a state without being told.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Vis {
    /// Everyone: it is on the pitch or in the papers.
    Public,
    /// The club's own staff notice it, so the manager of his club knows.
    Staff,
    /// Only people close to him: the manager needs his trust, a team-mate
    /// telling him, or a reporter breaking it.
    Close,
    /// Nobody until it shows.
    Private,
}

/// How long a state lasts once it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    Days(u16),
    /// The holder's club's next matches.
    Matches(u8),
    /// Only the match it was found for (worked out before kick-off).
    Match,
    /// Match minutes (live states); 0 = to the end of the match.
    Minutes(u16),
    /// Until the cause goes away (checked every day).
    While,
}

/// What a state changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    All,
    Technical,
    Mental,
    Physical,
    Keeping,
    /// One attribute by its name in `Attributes::NAMES`.
    A(&'static str),
}

/// When a state counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Always,
    Home,
    Away,
    /// Cup and continental ties only.
    Cup,
}

/// One state in the catalogue.
#[derive(Debug, Clone)]
pub struct Def {
    pub kind: Kind,
    pub name: &'static str,
    /// A short icon key for the UI (it picks the glyph).
    pub icon: &'static str,
    pub scope: Scope,
    /// Lifts (true) or drops (false) performance overall.
    pub good: bool,
    /// States in one group do not stack: only the strongest lift and the
    /// strongest drop of a group count.
    pub group: &'static str,
    /// How many times it can stack on itself (1 = it does not).
    pub max_stacks: u8,
    /// Percent changes, as fractions (0.05 = +5%).
    pub effects: &'static [(Area, f32)],
    /// Flat points added on top (peak states).
    pub flat: f32,
    pub length: Length,
    pub vis: Vis,
    pub when: When,
    /// Chance it starts when its cause happens, before sensitivity and
    /// catalysts (1 = always).
    pub chance: f32,
    /// Talks, shouts and press land this much harder (manager states).
    pub talk: f32,
    /// A team-mate, captain or manager can talk him out of it.
    pub healable: bool,
    /// What it is, for the tooltip.
    pub blurb: &'static str,
}

/// Attribute families, for caps and areas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Technical,
    Mental,
    Physical,
    Keeping,
}

pub fn family(name: &str) -> Family {
    use crate::model::Attributes;
    if Attributes::PHYSICAL.contains(&name) {
        Family::Physical
    } else if Attributes::MENTAL.contains(&name) {
        Family::Mental
    } else if Attributes::GOALKEEPING.contains(&name) {
        Family::Keeping
    } else {
        Family::Technical
    }
}

impl Area {
    pub fn covers(self, name: &str) -> bool {
        match self {
            Area::All => true,
            Area::Technical => family(name) == Family::Technical,
            Area::Mental => family(name) == Family::Mental,
            Area::Physical => family(name) == Family::Physical,
            Area::Keeping => family(name) == Family::Keeping,
            Area::A(n) => n == name,
        }
    }
}

/// Passive background/identity states (separate from active mood/form states
/// so lists don't turn into icon soup).
pub fn is_passive(kind: Kind) -> bool {
    matches!(kind, Kind::CaptainsArmband | Kind::HometownHero | Kind::LastDance | Kind::ContractYear)
}

impl Def {
    /// "+6% composure, +4% decisions" for Dev Studio / detailed tooltips.
    pub fn effect_text(&self) -> String {
        let mut parts: Vec<String> = self
            .effects
            .iter()
            .map(|(a, v)| {
                let what = match a {
                    Area::All => "everything".to_string(),
                    Area::Technical => "technical".to_string(),
                    Area::Mental => "mental".to_string(),
                    Area::Physical => "physical".to_string(),
                    Area::Keeping => "goalkeeping".to_string(),
                    Area::A(n) => n.replace('_', " "),
                };
                format!("{}{:.0}% {what}", if *v >= 0.0 { "+" } else { "" }, v * 100.0)
            })
            .collect();
        if self.flat > 0.0 {
            parts.push(format!("+{:.0} points on top", self.flat));
        }
        if self.talk != 1.0 && self.talk != 0.0 {
            parts.push(format!("your talks land {}{:.0}%", if self.talk >= 1.0 { "+" } else { "" }, (self.talk - 1.0) * 100.0));
        }
        let when = match self.when {
            When::Always => "",
            When::Home => " (at home)",
            When::Away => " (away)",
            When::Cup => " (in cup ties)",
        };
        format!("{}{when}", parts.join(", "))
    }

    /// Qualitative football feel without raw percentages, e.g.
    /// "Moderate lift · composure, decisions, finishing".
    pub fn qualitative_effect(&self) -> String {
        let mut max_abs = 0.0f32;
        let mut pos_areas: Vec<String> = Vec::new();
        let mut neg_areas: Vec<String> = Vec::new();
        for (a, v) in self.effects {
            max_abs = max_abs.max(v.abs());
            let label = match a {
                Area::All => "all-round play".to_string(),
                Area::Technical => "technical play".to_string(),
                Area::Mental => "mental sharpness".to_string(),
                Area::Physical => "physicality".to_string(),
                Area::Keeping => "goalkeeping".to_string(),
                Area::A(n) => n.replace('_', " "),
            };
            if *v >= 0.0 {
                if !pos_areas.contains(&label) {
                    pos_areas.push(label);
                }
            } else if !neg_areas.contains(&label) {
                neg_areas.push(label);
            }
        }
        if self.flat > 0.0 {
            max_abs = max_abs.max(0.20);
        }
        let tier = if max_abs >= 0.14 {
            "Electric"
        } else if max_abs >= 0.08 {
            "Strong"
        } else if max_abs >= 0.05 {
            "Moderate"
        } else {
            "Slight"
        };
        let mut parts: Vec<String> = Vec::new();
        if !pos_areas.is_empty() && !neg_areas.is_empty() {
            parts.push(format!("Mixed impact · lifts {}, dips {}", pos_areas.join(", "), neg_areas.join(", ")));
        } else if !pos_areas.is_empty() {
            let word = if self.flat > 0.0 { "peak" } else { "lift" };
            parts.push(format!("{tier} {word} · {}", pos_areas.join(", ")));
        } else if !neg_areas.is_empty() {
            parts.push(format!("{tier} drop · {}", neg_areas.join(", ")));
        }
        if self.talk != 1.0 && self.talk != 0.0 {
            parts.push(if self.talk > 1.0 { "your words carry extra weight".into() } else { "your words land softer".into() });
        }
        let when = match self.when {
            When::Always => "",
            When::Home => " (at home)",
            When::Away => " (away)",
            When::Cup => " (in cup ties)",
        };
        format!("{}{when}", parts.join("; "))
    }

    pub fn length_text(&self) -> String {
        match self.length {
            Length::Days(d) if d >= 60 => format!("about {} months", (f32::from(d) / 30.0).round()),
            Length::Days(d) if d >= 14 => format!("about {} weeks", (f32::from(d) / 7.0).round()),
            Length::Days(d) => format!("{d} days"),
            Length::Matches(1) => "the next match".into(),
            Length::Matches(n) => format!("the next {n} matches"),
            Length::Match => "this match".into(),
            Length::Minutes(0) => "the rest of the match".into(),
            Length::Minutes(m) => format!("about {m} minutes"),
            Length::While => "until the cause goes away".into(),
        }
    }
}

/// How easily someone is swept up by what happens around them, 0.35 to
/// 1.65 (1 = average). From personality; hidden from the human player.
pub fn sensitivity(p: &crate::model::Personality, age: u32) -> f32 {
    use tuning::sens as s;
    let f = |v: u8, fallback: f32| if v == 0 { fallback } else { f32::from(v) / 100.0 };
    let raw = s::PRESSURE() * (1.0 - f(p.pressure, 0.5))
        + s::IMPULSIVE() * f(p.impulsiveness, 0.5)
        + s::TEMPER() * (1.0 - f(p.temperament, 0.5))
        + s::UNPROFESSIONAL() * (1.0 - f(p.professionalism, 0.5))
        + s::FRAGILE() * (1.0 - f(p.resilience, 0.5));
    let total = s::PRESSURE() + s::IMPULSIVE() + s::TEMPER() + s::UNPROFESSIONAL() + s::FRAGILE();
    let age_f = if age >= s::VETERAN_AGE() {
        s::VETERAN()
    } else if age <= s::YOUNG_AGE() {
        s::YOUNG()
    } else {
        1.0
    };
    ((s::LOW() + (s::HIGH() - s::LOW()) * raw / total) * age_f).clamp(s::LOW(), s::HIGH())
}

/// A word for a sensitivity, for people who know him well.
pub fn sensitivity_word(s: f32) -> &'static str {
    match s {
        x if x >= 1.35 => "Wears his heart on his sleeve: highs and lows hit him hard",
        x if x >= 1.1 => "Easily lifted, easily rattled",
        x if x >= 0.85 => "Takes things in his stride",
        x if x >= 0.6 => "Steady: little gets to him",
        _ => "Ice in his veins: almost nothing moves him",
    }
}
