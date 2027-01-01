//! The talking world (phase 3): who knows what (facts and the Johari rules),
//! how people feel about each other (the relationship graph), and
//! conversations with NPCs.
//!
//! Everything here is deterministic and works with AI switched off. A
//! language model, when one is configured, only words the replies: the
//! numbers and what a conversation is allowed to change are decided here.

pub mod abuse;
pub mod actions;
pub mod cards;
pub mod chat;
pub mod comms;
pub mod early;
pub mod events;
pub mod facts;
pub mod film;
pub mod fresh;
pub mod grounding;
pub mod initiative;
pub mod life;
pub mod life_tune;
pub mod memory;
pub mod mentions;
pub mod model_text;
pub mod negotiate;
pub mod phone;
pub mod press;
pub mod press_guest;
mod press_guest_words;
pub mod prompt;
pub mod quick;
pub mod relations;
pub mod role_brief;
pub mod room;
pub mod screen;
pub mod speech;
pub mod verdict;
pub mod voice;
pub mod whereabouts;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::career::Career;
use crate::model::{Id, StaffRole, World};

pub use facts::{Fact, Group, Knows, Scope, Topic, Truth};
pub use relations::Rel;

/// A person in the world. The career's own seat is [`Who::User`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Who {
    User,
    Player(Id),
    Staff(Id),
    Owner(Id),
    Agent(Id),
    Journalist(Id),
    Referee(Id),
    /// Parent or guardian representing a youth / U19 player (id = player id).
    Guardian(Id),
}

impl Who {
    pub fn key(&self) -> String {
        match self {
            Who::User => "user".into(),
            Who::Player(i) => format!("player:{i}"),
            Who::Staff(i) => format!("staff:{i}"),
            Who::Owner(i) => format!("owner:{i}"),
            Who::Agent(i) => format!("agent:{i}"),
            Who::Journalist(i) => format!("journalist:{i}"),
            Who::Referee(i) => format!("referee:{i}"),
            Who::Guardian(i) => format!("guardian:{i}"),
        }
    }
}

/// Talking-world state saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Talk {
    #[serde(default)]
    pub facts: Vec<Fact>,
    #[serde(default)]
    pub next_fact: u32,
    /// Changes to how one person feels about another, keyed "a>b". The
    /// starting point comes from the world (see [`relations::get`]).
    #[serde(default)]
    pub rels: BTreeMap<String, Rel>,
    /// Happiness of the players at the career's club, -100 to 100.
    #[serde(default)]
    pub moods: BTreeMap<Id, i8>,
    #[serde(default)]
    pub conversations: Vec<chat::Conversation>,
    #[serde(default)]
    pub next_conv: u32,
    /// Wage concession (percent) an agent agreed to in talks this season.
    #[serde(default)]
    pub softening: BTreeMap<Id, u8>,
    /// Promises of playing time: player id to (his apps, the club's games) when promised.
    #[serde(default)]
    pub promises: BTreeMap<Id, (u16, u16)>,
    /// The fixture whose press conference is on offer.
    #[serde(default)]
    pub press_due: Option<u32>,
    /// Number of post-match press conferences skipped/expired without attending.
    #[serde(default)]
    pub press_snubs: u16,
    /// Where the player is, who asked for a word, promises made, public posts.
    #[serde(default)]
    pub comms: comms::Comms,
    /// Contract talks.
    #[serde(default)]
    pub negotiations: Vec<negotiate::Negotiation>,
    #[serde(default)]
    pub next_neg: u32,
    /// Bonuses agreed in contract talks by older saves. New contracts keep
    /// their bonuses in `Contract::terms`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub contract_extras: BTreeMap<Id, negotiate::Package>,
    /// What people remember (see [`memory`]).
    #[serde(default)]
    pub memory: memory::Memories,
    /// What people do in their own time, and requests held back (see [`life`]).
    #[serde(default)]
    pub life: life::Life,
    /// What the manager has told the press (see [`press`]).
    #[serde(default)]
    pub press: press::Book,
    /// Lasting happiness from talks with the manager, per player (the AI
    /// verdict's "happiness"; fades weekly, see [`verdict`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub glow: BTreeMap<Id, i8>,
    /// Whether someone counts the manager among their favoured (1) or
    /// disliked (-1) personnel, keyed by [`Who::key`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub regard: BTreeMap<String, i8>,
    /// Active language classes (club-paid or self-initiated) for players and staff.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub language_courses: Vec<LanguageCourse>,
    /// Temporary location overrides when the manager calls a staff member or player in to meet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub summons: BTreeMap<String, SummonOverride>,
    /// Per-player asking price percentage adjustment (-10..=15) from club-rep talks or tapping-up leaks.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub club_fee_adj: BTreeMap<Id, i8>,
    /// Per-player transfer eagerness shift (-15..=20) from tactical role pitching, player talks, or agent work.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub transfer_interest_boost: BTreeMap<Id, i8>,
    /// Manager's post-match film-room credibility ("ball knowledge", -50..=50).
    #[serde(default)]
    pub film_credibility: i8,
    /// Active short-term behavioral imprints from film-room coaching per player.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub coaching_imprints: BTreeMap<Id, Vec<crate::matchsim::CoachingImprint>>,
    /// The manager's Phone: contacts book, KickChat threads, group invites, call history and multi-hop lookups.
    #[serde(default)]
    pub phone: phone::Phone,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SummonOverride {
    pub date: crate::date::Date,
    pub place: crate::career::agenda::Place,
    pub until: u16,
    pub doing: String,
    /// The city they came to, by its key. `None` is the club's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub town: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LanguageCourse {
    pub who: Who,
    pub language: String,
    pub club_paid: bool,
    pub started: crate::date::Date,
    pub weekly_cost: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LanguageClarity {
    pub language: String,
    pub fluency: u8,
    /// "clear" (>= 70), "limited" (35..70), or "barrier" (< 35).
    pub status: &'static str,
    pub translator: Option<String>,
}

impl Talk {
    /// 1 when `who` counts the manager among their favoured personnel, -1
    /// when among the disliked, 0 otherwise.
    pub fn regard_of(&self, who: Who) -> i8 {
        self.regard.get(&who.key()).copied().unwrap_or(0)
    }

    pub fn mood(&self, player: Id) -> i8 {
        self.moods.get(&player).copied().unwrap_or(0)
    }

    pub fn shift_mood(&mut self, player: Id, delta: i32) {
        let m = (i32::from(self.mood(player)) + delta).clamp(-100, 100) as i8;
        self.moods.insert(player, m);
    }

    /// Percentage asking-price adjustment for `player` (-10..=15).
    pub fn fee_adj(&self, player: Id) -> i8 {
        self.club_fee_adj.get(&player).copied().unwrap_or(0)
    }

    pub fn shift_fee_adj(&mut self, player: Id, delta: i32) -> i8 {
        let cur = i32::from(self.fee_adj(player));
        let next = (cur + delta).clamp(-10, 15) as i8;
        if next == 0 {
            self.club_fee_adj.remove(&player);
        } else {
            self.club_fee_adj.insert(player, next);
        }
        next - (cur as i8)
    }

    /// Transfer eagerness boost for `player` (-15..=20).
    pub fn interest_boost(&self, player: Id) -> i8 {
        self.transfer_interest_boost.get(&player).copied().unwrap_or(0)
    }

    pub fn shift_interest_boost(&mut self, player: Id, delta: i32) -> i8 {
        let cur = i32::from(self.interest_boost(player));
        let next = (cur + delta).clamp(-15, 20) as i8;
        if next == 0 {
            self.transfer_interest_boost.remove(&player);
        } else {
            self.transfer_interest_boost.insert(player, next);
        }
        next - (cur as i8)
    }
}

/// Picks the best transfer negotiator representing `club_id`: Sporting Director / DoF,
/// Technical Director, Chief Executive, Vice Chairman, Finance Director, Manager, or Owner.
pub fn club_rep_for(world: &World, club_id: Id) -> Option<Who> {
    let priority = |r: StaffRole| -> Option<u8> {
        match r {
            StaffRole::DirectorOfFootball => Some(0),
            StaffRole::TechnicalDirector => Some(1),
            StaffRole::ChiefExecutive => Some(2),
            StaffRole::ViceChairman => Some(3),
            StaffRole::FinanceDirector => Some(4),
            StaffRole::Manager => Some(5),
            _ => None,
        }
    };
    if let Some(s) = world
        .staff
        .iter()
        .filter(|s| s.club_id == Some(club_id))
        .filter_map(|s| priority(s.role).map(|p| (p, s.id)))
        .min_by_key(|(p, id)| (*p, *id))
    {
        return Some(Who::Staff(s.1));
    }
    world.club(club_id).map(|c| Who::Owner(c.owner_id))
}

/// "20 Nov" for player-facing text.
pub fn day_text(d: crate::date::Date) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {}", d.day, MONTHS[usize::from(d.month.clamp(1, 12)) - 1])
}

/// "Saturday 15 Aug 2026" — unambiguous human-readable date for LLM prompts.
pub fn date_with_weekday(d: crate::date::Date) -> String {
    const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let wd = DAYS[usize::from(d.weekday() % 7)];
    format!("{wd} {} {}", day_text(d), d.year)
}

/// The career club's fixture scheduled for today (played or unplayed), if any.
pub fn today_fixture(career: &Career) -> Option<&crate::career::Fixture> {
    let club = career.club_id;
    career.season.fixtures.iter().find(|f| f.date == career.date && (f.home == club || f.away == club))
}

/// Canonical, pre-computed relative match status line so local LLMs never have to
/// do calendar arithmetic or guess whether a fixture is today/tomorrow or home/away.
pub fn relative_match_line(world: &World, career: &Career) -> Option<String> {
    let club = career.club_id;
    let club_name = world.club(club).map(|c| c.name.as_str()).unwrap_or("the club");
    let venue_of = |f: &crate::career::Fixture| -> String {
        world
            .club(f.home)
            .and_then(|c| world.stadium(c.stadium_id))
            .map(|s| s.name.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "the stadium".into())
    };

    if let Some(f) = today_fixture(career) {
        let opp_id = if f.home == club { f.away } else { f.home };
        let opp = world.club(opp_id).map(|c| c.name.as_str()).unwrap_or("the opposition");
        let venue = venue_of(f);
        let occasion = f.occasion(world);
        if let Some(res) = &f.result {
            let (us, them) = if f.home == club { (res.home_goals, res.away_goals) } else { (res.away_goals, res.home_goals) };
            let loc = if f.neutral {
                format!("neutral venue at {venue}")
            } else if f.home == club {
                format!("HOME at {venue}")
            } else {
                format!("AWAY at {venue}")
            };
            return Some(format!(
                "MATCH ALREADY PLAYED TODAY ({}): {club_name} {us}-{them} {opp} ({loc}, {occasion}).",
                date_with_weekday(f.date)
            ));
        }
        let ko = f.ko();
        let ko_str = crate::career::tv::clock(ko);
        let now_min = whereabouts::current_minute(career);
        let countdown = if now_min < ko {
            let diff = ko - now_min;
            if diff <= 15 {
                "kick-off imminent".to_string()
            } else if diff < 60 {
                format!("in {diff}m")
            } else if diff % 60 == 0 {
                format!("in {}h", diff / 60)
            } else {
                format!("in {}h {}m", diff / 60, diff % 60)
            }
        } else {
            "kick-off time reached".to_string()
        };
        let loc = if f.neutral {
            format!("NEUTRAL venue at {venue}")
        } else if f.home == club {
            format!("HOME at {venue} — NOT an away trip")
        } else {
            format!("AWAY at {venue} ({opp}'s ground)")
        };
        let friendly_note = if f.kind == crate::career::FixtureKind::Friendly {
            " NON-COMPETITIVE FRIENDLY (pre-season/fitness run-out — never call it an away leg, cup tie, or high-stakes fixture, never claim players need to be recalled for it, and never frame transfer signings around it)."
        } else {
            ""
        };
        return Some(format!(
            "MATCHDAY TODAY ({}): {club_name} vs {opp} ({loc}), kick-off {ko_str} ({countdown}), {occasion}. Today's match is TODAY, NOT tomorrow.{friendly_note}",
            date_with_weekday(f.date)
        ));
    }

    let f = career.next_fixture()?;
    let opp_id = if f.home == club { f.away } else { f.home };
    let opp = world.club(opp_id).map(|c| c.name.as_str()).unwrap_or("the opposition");
    let venue = venue_of(f);
    let occasion = f.occasion(world);
    let ko_str = crate::career::tv::clock(f.ko());
    let days = career.date.days_until(f.date);
    let when = match days {
        ..=0 => "TODAY".to_string(),
        1 => "TOMORROW".to_string(),
        d => format!("in {d} days"),
    };
    let loc = if f.neutral {
        format!("NEUTRAL venue at {venue}")
    } else if f.home == club {
        format!("HOME at {venue}")
    } else {
        format!("AWAY at {venue}")
    };
    let friendly_note = if f.kind == crate::career::FixtureKind::Friendly {
        " NON-COMPETITIVE FRIENDLY (fitness & rotation run-out — never call it an away leg, cup tie, or high-stakes fixture, never claim players need to be recalled for it, and never frame transfer signings around it)."
    } else {
        ""
    };
    Some(format!(
        "NEXT MATCH ({when}, {}): {club_name} vs {opp} ({loc}), kick-off {ko_str}, {occasion}.{friendly_note}",
        date_with_weekday(f.date)
    ))
}

/// A person's display name.
pub fn name(world: &World, career: &Career, who: Who) -> String {
    match who {
        Who::User => Some(user_title(world, career)),
        Who::Player(i) => world.player(i).map(|p| p.person.full_name()),
        Who::Staff(i) => world.staff.iter().find(|s| s.id == i).map(|s| s.person.full_name()),
        Who::Owner(i) => world.owner(i).map(|o| o.person.full_name()),
        Who::Agent(i) => world.agents.iter().find(|a| a.id == i).map(|a| a.person.full_name()),
        Who::Journalist(i) => world.journalists.iter().find(|j| j.id == i).map(|j| j.person.full_name()),
        Who::Referee(i) => world.referees.iter().find(|r| r.id == i).map(|r| r.person.full_name()),
        Who::Guardian(i) => world.player(i).map(|p| {
            let title = if i % 2 == 0 { "Mr." } else { "Mrs." };
            format!("{title} {}", p.person.last_name)
        }),
    }
    .unwrap_or_else(|| "someone".into())
}

/// "the Swindon FC manager", "the Swindon FC owner and manager".
pub fn user_title(world: &World, career: &Career) -> String {
    let club = world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("club");
    if let Some(person) = career.seat.person {
        let me = name(world, career, person.who());
        return match person {
            crate::career::roles::PersonSeat::Staff { job, .. } => format!("{me}, {club} {}", job.title().to_lowercase()),
            crate::career::roles::PersonSeat::Footballer { .. } => format!("{me} of {club}"),
            crate::career::roles::PersonSeat::Agent { .. } => format!("{me}, the agent"),
            crate::career::roles::PersonSeat::Journalist { .. } => format!("{me}, the reporter"),
        };
    }
    let role = match (career.seat.owner, career.seat.director, career.seat.manager) {
        (true, _, true) => "owner and manager",
        (true, true, false) => "owner and director of football",
        (true, false, false) => "owner",
        (false, true, false) => "director of football",
        _ => "manager",
    };
    match career.profile.name() {
        Some(me) => format!("{me}, the {club} {role}"),
        None => format!("the {club} {role}"),
    }
}

/// The club a person belongs to, if any.
pub fn club_of(world: &World, career: &Career, who: Who) -> Option<Id> {
    match who {
        Who::User => Some(career.club_id),
        Who::Player(i) => world.player(i).and_then(|p| p.club_id),
        Who::Staff(i) => world.staff.iter().find(|s| s.id == i).and_then(|s| s.club_id),
        Who::Owner(i) => world.clubs.iter().find(|c| c.owner_id == i).map(|c| c.id),
        _ => None,
    }
}

/// A short job description: "striker at Swindon FC", "agent at Northgate Sports".
pub fn role_text(world: &World, career: &Career, who: Who) -> String {
    let club_name = |c: Option<Id>| c.and_then(|c| world.club(c)).map(|c| c.name.clone());
    match who {
        Who::User => user_title(world, career),
        Who::Player(i) => match world.player(i) {
            Some(p) => {
                let pos = position_word(p.position);
                match club_name(p.club_id) {
                    Some(c) => format!("{pos} at {c}"),
                    None => format!("{pos} without a club"),
                }
            }
            None => "player".into(),
        },
        Who::Staff(i) => match world.staff.iter().find(|s| s.id == i) {
            Some(s) => format!("{} at {}", staff_word(s.role), club_name(s.club_id).unwrap_or_else(|| "no club".into())),
            None => "coach".into(),
        },
        Who::Owner(i) => format!("owner of {}", club_name(club_of(world, career, Who::Owner(i))).unwrap_or_else(|| "a club".into())),
        Who::Agent(i) => {
            let agency = world.agents.iter().find(|a| a.id == i).and_then(|a| world.agencies.iter().find(|g| g.id == a.agency_id)).map(|g| g.name.clone());
            format!("players' agent at {}", agency.unwrap_or_else(|| "a small agency".into()))
        }
        Who::Journalist(i) => {
            let outlet =
                world.journalists.iter().find(|j| j.id == i).and_then(|j| world.media_outlets.iter().find(|o| o.id == j.outlet_id)).map(|o| o.name.clone());
            format!("football reporter for {}", outlet.unwrap_or_else(|| "a local paper".into()))
        }
        Who::Referee(_) => "referee".into(),
        Who::Guardian(i) => match world.player(i) {
            Some(p) => format!("parent and guardian of {}", p.person.full_name()),
            None => "player's parent".into(),
        },
    }
}

pub fn position_word(p: crate::model::Position) -> &'static str {
    use crate::model::Position::*;
    match p {
        GK => "goalkeeper",
        RB | LB => "full-back",
        CB => "centre-back",
        DM => "defensive midfielder",
        CM => "midfielder",
        AM => "attacking midfielder",
        RW | LW => "winger",
        ST => "striker",
    }
}

pub fn staff_word(r: StaffRole) -> String {
    r.title().to_lowercase()
}

/// Languages the human manager speaks fluently (club nation's primary language
/// plus their own nationality's native language).
pub fn manager_languages(world: &World, career: &Career) -> Vec<String> {
    let mut out = Vec::new();
    let club_nat = world.club_nation(career.club_id);
    if !club_nat.is_empty() {
        out.push(crate::attrs::native_language(club_nat).to_string());
    }
    if !career.profile.nationality.is_empty() {
        let own = crate::attrs::native_language(&career.profile.nationality).to_string();
        if !out.contains(&own) {
            out.push(own);
        }
    }
    if out.is_empty() {
        out.push("English".into());
    }
    out
}

/// Normalizes common ISO codes and language name variants to the canonical
/// language names used across the game (e.g. `"en"`/`"ENG"` -> `"English"`).
pub(crate) fn canonical_language(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "en" | "eng" | "gb" | "gbr" | "english" => "English".into(),
        "es" | "esp" | "spa" | "spanish" | "espanol" | "español" => "Spanish".into(),
        "fr" | "fra" | "fre" | "french" | "francais" | "français" => "French".into(),
        "de" | "deu" | "ger" | "german" | "deutsch" => "German".into(),
        "it" | "ita" | "italian" | "italiano" => "Italian".into(),
        "pt" | "por" | "portuguese" | "portugues" | "português" => "Portuguese".into(),
        "nl" | "nld" | "dut" | "ned" | "dutch" | "flemish" => "Dutch".into(),
        "pl" | "pol" | "polish" => "Polish".into(),
        "tr" | "tur" | "turkish" => "Turkish".into(),
        "ar" | "ara" | "arabic" => "Arabic".into(),
        "hr" | "hrv" | "cro" | "croatian" => "Croatian".into(),
        "sr" | "srp" | "srb" | "serbian" => "Serbian".into(),
        "sv" | "swe" | "swedish" => "Swedish".into(),
        "no" | "nor" | "norwegian" => "Norwegian".into(),
        "da" | "dan" | "den" | "danish" => "Danish".into(),
        "cs" | "ces" | "cze" | "czech" => "Czech".into(),
        "sk" | "slk" | "svk" | "slovak" => "Slovak".into(),
        "el" | "ell" | "gre" | "greek" => "Greek".into(),
        "hu" | "hun" | "hungarian" => "Hungarian".into(),
        "ro" | "ron" | "rou" | "romanian" => "Romanian".into(),
        "ukr" | "ukrainian" => "Ukrainian".into(),
        "bs" | "bos" | "bih" | "bosnian" => "Bosnian".into(),
        "ja" | "jpn" | "japanese" => "Japanese".into(),
        "ko" | "kor" | "korean" => "Korean".into(),
        _ => trimmed.to_string(),
    }
}

fn merge_languages(nationality: &str, stored: &[crate::model::Language]) -> Vec<(String, u8)> {
    let mut out: Vec<(String, u8)> = Vec::new();
    let mut upsert = |raw: &str, level: u8| {
        let name = canonical_language(raw);
        if name.is_empty() {
            return;
        }
        if let Some((_, cur)) = out.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            *cur = (*cur).max(level);
        } else {
            out.push((name, level));
        }
    };
    // A person always speaks their native language fluently, even if `stored` was
    // incomplete or seeded with an erroneous low-level entry by an older save.
    upsert(crate::attrs::native_language(nationality), 100);
    for l in stored {
        upsert(&l.name, l.level);
    }
    out
}

pub(crate) fn npc_languages(world: &World, who: Who) -> Vec<(String, u8)> {
    match who {
        Who::Player(id) => world
            .player(id)
            .map(|p| merge_languages(&p.person.nationality, &p.languages))
            .unwrap_or_default(),
        Who::Staff(id) => world
            .staff
            .iter()
            .find(|s| s.id == id)
            .map(|s| merge_languages(&s.person.nationality, &s.profile.languages))
            .unwrap_or_default(),
        _ => vec![("English".into(), 100)],
    }
}

/// Evaluates how clearly the manager and `who` can communicate based on shared
/// language fluency, and looks for a bilingual teammate or coach to translate
/// when there is a barrier.
pub fn shared_language_clarity(world: &World, career: &Career, who: Who) -> LanguageClarity {
    if !matches!(who, Who::Player(_) | Who::Staff(_)) {
        return LanguageClarity { language: "English".into(), fluency: 100, status: "clear", translator: None };
    }
    let mgr_langs = manager_languages(world, career);
    let npc_langs = npc_languages(world, who);
    let mut best_lang = mgr_langs[0].clone();
    let mut best_fluency = 0u8;
    for ml in &mgr_langs {
        if let Some((_, fl)) = npc_langs.iter().find(|(n, _)| n.eq_ignore_ascii_case(ml)) {
            if *fl > best_fluency {
                best_fluency = *fl;
                best_lang = ml.clone();
            }
        }
    }
    let status = if best_fluency >= 70 {
        "clear"
    } else if best_fluency >= 35 {
        "limited"
    } else {
        "barrier"
    };
    let translator = if status == "barrier" {
        let npc_native = npc_langs.iter().max_by_key(|(_, f)| *f).map(|(n, _)| n.clone()).unwrap_or_default();
        // Check staff first, then squad teammates at the user's club who speak both languages.
        world
            .club_staff(career.club_id)
            .filter(|s| Who::Staff(s.id) != who)
            .find(|s| {
                let ls = npc_languages(world, Who::Staff(s.id));
                ls.iter().any(|(n, f)| *f >= 65 && mgr_langs.iter().any(|m| m.eq_ignore_ascii_case(n)))
                    && ls.iter().any(|(n, f)| *f >= 65 && n.eq_ignore_ascii_case(&npc_native))
            })
            .map(|s| format!("{} ({})", s.person.full_name(), s.role.title()))
            .or_else(|| {
                world
                    .squad(career.club_id)
                    .filter(|p| Who::Player(p.id) != who)
                    .find(|p| {
                        let ls = npc_languages(world, Who::Player(p.id));
                        ls.iter().any(|(n, f)| *f >= 65 && mgr_langs.iter().any(|m| m.eq_ignore_ascii_case(n)))
                            && ls.iter().any(|(n, f)| *f >= 65 && n.eq_ignore_ascii_case(&npc_native))
                    })
                    .map(|p| format!("{} (teammate)", p.person.full_name()))
            })
    } else {
        None
    };
    LanguageClarity { language: best_lang, fluency: best_fluency, status, translator }
}

/// Enrolls a player or staff member in a language class (club-paid or self-funded).
pub fn start_language_course(world: &mut World, career: &mut Career, who: Who, language: Option<&str>, club_paid: bool) -> Result<String, String> {
    if !matches!(who, Who::Player(_) | Who::Staff(_)) {
        return Err("Only players and staff can be enrolled in language classes.".into());
    }
    let club_lang = crate::attrs::native_language(world.club_nation(career.club_id)).to_string();
    let lang = language
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(canonical_language)
        .unwrap_or(club_lang);
    let already_fluent = npc_languages(world, who).iter().any(|(n, f)| n.eq_ignore_ascii_case(&lang) && *f >= 75);
    if already_fluent {
        return Err(format!("{} already speaks {lang} fluently.", name(world, career, who)));
    }
    if career.talk.language_courses.iter().any(|c| c.who == who && canonical_language(&c.language).eq_ignore_ascii_case(&lang)) {
        return Err(format!("{} is already taking {lang} classes.", name(world, career, who)));
    }
    let weekly_cost = if club_paid { 600 } else { 0 };
    career.talk.language_courses.push(LanguageCourse {
        who,
        language: lang.clone(),
        club_paid,
        started: career.date,
        weekly_cost,
    });
    // Ensure the language entry exists on the person so progress shows immediately.
    let ensure_lang = |langs: &mut Vec<crate::model::Language>| {
        if !langs.iter().any(|l| l.name.eq_ignore_ascii_case(&lang)) {
            langs.push(crate::model::Language { name: lang.clone(), level: 8 });
        }
    };
    match who {
        Who::Player(id) => {
            if let Some(p) = world.players.iter_mut().find(|p| p.id == id) {
                ensure_lang(&mut p.languages);
            }
            if club_paid {
                career.talk.shift_mood(id, 4);
                relations::adjust(career, who, Who::User, 3, 2, 0);
                life::resolve_arc(world, career, id, life::ArcIntervention::LanguageClass);
            }
        }
        Who::Staff(id) => {
            if let Some(s) = world.staff.iter_mut().find(|s| s.id == id) {
                ensure_lang(&mut s.profile.languages);
            }
            if club_paid {
                relations::adjust(career, who, Who::User, 3, 2, 0);
            }
        }
        _ => {}
    }
    let person = name(world, career, who);
    if club_paid {
        Ok(format!("{person} has been enrolled in club-funded {lang} classes (£{weekly_cost}/wk)."))
    } else {
        Ok(format!("{person} has started studying {lang} independently."))
    }
}

/// Weekly language learning tick: advances active courses, deducts club-paid fees,
/// and lets professional/adaptable foreign NPCs self-enroll on their own initiative.
pub fn language_courses_weekly(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        career.talk.language_courses.clear();
        return;
    }
    let club = career.club_id;
    let club_lang = crate::attrs::native_language(world.club_nation(club)).to_string();
    // Drop courses for people who have left the club so they stop billing the current club.
    career.talk.language_courses.retain(|c| match c.who {
        Who::Player(id) => world.player(id).is_some_and(|p| p.club_id == Some(club)),
        Who::Staff(id) => world.staff.iter().any(|s| s.id == id && s.club_id == Some(club)),
        _ => false,
    });
    // Self-heal: remove any bogus active courses where the person already speaks
    // the language fluently (e.g. native speakers enrolled by older saves) and
    // restore their stored fluency to 100.
    career.talk.language_courses.retain(|c| {
        let lang = canonical_language(&c.language);
        let native_fluent = match c.who {
            Who::Player(id) => world.players.iter_mut().find(|p| p.id == id).is_some_and(|p| {
                let nat = crate::attrs::native_language(&p.person.nationality);
                if nat.eq_ignore_ascii_case(&lang) {
                    if let Some(l) = p.languages.iter_mut().find(|l| canonical_language(&l.name).eq_ignore_ascii_case(&lang)) {
                        l.name = lang.clone();
                        l.level = 100;
                    } else {
                        p.languages.push(crate::model::Language { name: lang.clone(), level: 100 });
                    }
                    true
                } else {
                    false
                }
            }),
            Who::Staff(id) => world.staff.iter_mut().find(|s| s.id == id).is_some_and(|s| {
                let nat = crate::attrs::native_language(&s.person.nationality);
                if nat.eq_ignore_ascii_case(&lang) {
                    if let Some(l) = s.profile.languages.iter_mut().find(|l| canonical_language(&l.name).eq_ignore_ascii_case(&lang)) {
                        l.name = lang.clone();
                        l.level = 100;
                    } else {
                        s.profile.languages.push(crate::model::Language { name: lang.clone(), level: 100 });
                    }
                    true
                } else {
                    false
                }
            }),
            _ => true,
        };
        !native_fluent
    });

    // Self-initiated enrollment for professional players at the user's club who don't speak the local language.
    let candidates: Vec<(Who, String)> = world
        .squad(club)
        .filter(|p| {
            let who = Who::Player(p.id);
            p.hidden.personality.professionalism >= 58
                && !npc_languages(world, who).iter().any(|(l, lvl)| l.eq_ignore_ascii_case(&club_lang) && *lvl >= 65)
                && !career.talk.language_courses.iter().any(|c| c.who == who && canonical_language(&c.language).eq_ignore_ascii_case(&club_lang))
        })
        .map(|p| (Who::Player(p.id), p.person.full_name()))
        .collect();
    let mut rng = crate::rng::Rng::new(career.seed).fork(&format!("lang-enroll-{}", career.date.to_days()));
    for (who, pname) in candidates {
        if rng.chance(0.08) {
            let _ = start_language_course(world, career, who, Some(&club_lang), false);
            career.message(
                "Assistant manager",
                &format!("{pname} taking {club_lang} classes"),
                format!("{pname} has enrolled in {club_lang} classes off his own bat to settle in faster."),
            );
        }
    }

    let mut total_fee = 0i64;
    let mut graduated: Vec<(Who, String)> = Vec::new();
    let courses = career.talk.language_courses.clone();
    for c in &courses {
        let gain: u8 = if c.club_paid { 4 } else { 2 };
        if c.club_paid {
            total_fee += c.weekly_cost;
        }
        let mut new_fluency = 0u8;
        match c.who {
            Who::Player(id) => {
                if let Some(p) = world.players.iter_mut().find(|p| p.id == id) {
                    if let Some(l) = p.languages.iter_mut().find(|l| l.name.eq_ignore_ascii_case(&c.language)) {
                        l.level = l.level.saturating_add(gain).min(95);
                        new_fluency = l.level;
                    } else {
                        p.languages.push(crate::model::Language { name: c.language.clone(), level: 10 + gain });
                        new_fluency = 10 + gain;
                    }
                }
            }
            Who::Staff(id) => {
                if let Some(s) = world.staff.iter_mut().find(|s| s.id == id) {
                    if let Some(l) = s.profile.languages.iter_mut().find(|l| l.name.eq_ignore_ascii_case(&c.language)) {
                        l.level = l.level.saturating_add(gain).min(95);
                        new_fluency = l.level;
                    } else {
                        s.profile.languages.push(crate::model::Language { name: c.language.clone(), level: 10 + gain });
                        new_fluency = 10 + gain;
                    }
                }
            }
            _ => {}
        }
        if new_fluency >= 75 {
            graduated.push((c.who, c.language.clone()));
        }
    }
    if total_fee > 0 {
        if let Some(cl) = world.clubs.iter_mut().find(|cl| cl.id == club) {
            cl.finances.balance -= total_fee;
        }
    }
    for (who, lang) in graduated {
        career.talk.language_courses.retain(|c| !(c.who == who && c.language.eq_ignore_ascii_case(&lang)));
        let person = name(world, career, who);
        if let Who::Player(id) = who {
            career.talk.shift_mood(id, 5);
        }
        career.message(
            "Assistant manager",
            &format!("{person} now speaks {lang}"),
            format!("{person} has completed {lang} classes and can now communicate comfortably with the squad and staff."),
        );
    }
}
