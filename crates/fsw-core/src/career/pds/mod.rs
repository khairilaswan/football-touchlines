//! The Performance Dynamics System in a career: who carries which state,
//! where states come from (results, talks, press, chats, life away from the
//! pitch, the fixture itself), who knows about them, and how they reach the
//! match.
//!
//! Three kinds of state:
//! - **event states**, started by something that happened and kept here with
//!   a length (days or matches): a confidence boost after a great game, a
//!   hangover, a point to prove;
//! - **standing states**, worked out from the situation whenever needed (a
//!   contract year, a winning run, relegation nerves), see [`context`];
//! - **match states**, found for one fixture before kick-off (a derby, a big
//!   occasion, an off day), also in [`context`].
//!
//! Catalogue and numbers: [`crate::pds::tuning`].

pub mod actions;
pub mod context;
pub mod events;
pub mod view;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::Career;
use crate::date::Date;
use crate::model::{Id, Player, World};
use crate::pds::{self, tuning as t, Kind, Length, Scope, Vis};
use crate::talk::Who;

pub use actions::{available_actions, perform_action, ActionOutcome, CounterplayAction, CounterplayOption};
pub use context::apply_to_sheet;
pub use events::{after_match, daily, match_centre_talk, on_memory, press_answer, scout_opponent, settle};

/// A state someone carries.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub kind: Kind,
    #[serde(default = "one")]
    pub stacks: u8,
    /// Strength, 0.5 to 1.6.
    pub power: f32,
    pub from: Date,
    /// Last day it counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Date>,
    /// Matches of the holder's club it still counts for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matches: Option<u8>,
    /// What started it, in a few words.
    pub cause: String,
    /// The human player knows about it.
    #[serde(default)]
    pub known: bool,
    /// The other player of a pair state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Id>,
    /// Who sparked it (a catalyst), for the tooltip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

fn one() -> u8 {
    1
}

/// Who a log line is about.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Holder {
    Player(Id),
    Team(Id),
    Manager,
}

/// One line of the PDS log: a state started or ended.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LogEntry {
    pub d: Date,
    pub who: Holder,
    pub kind: Kind,
    pub on: bool,
    pub cause: String,
    #[serde(default)]
    pub known: bool,
    /// How the human player found out, when he did later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub how: Option<String>,
}

/// A standout or nightmare performance and why it happened.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PeakLine {
    pub player: Id,
    pub name: String,
    pub team: u8,
    pub rating: f32,
    pub goals: u8,
    pub assists: u8,
    /// "Played the game of his life", "Had a night to remember", "Had a nightmare".
    pub headline: String,
    /// The states behind it (known ones only for the other side).
    pub causes: Vec<String>,
    /// The game of his life (rating at least `peak::RATING`).
    pub peak: bool,
    /// A poor/nightmare display (rating at most `peak::FLOP`).
    #[serde(default)]
    pub flop: bool,
}

/// A soft staff/training observation hinting something is off before the
/// underlying hidden state is confirmed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SoftClue {
    pub d: Date,
    pub by: String,
    pub role: String,
    pub text: String,
    /// Underlying hidden state kind (internal; not exposed directly to UI).
    pub kind: Kind,
}

/// What the states did in one of the human club's matches.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchReport {
    pub fixture_id: u32,
    pub date: Date,
    pub title: String,
    pub lines: Vec<PeakLine>,
    /// States that started or ended during the match, as sentences.
    #[serde(default)]
    pub swings: Vec<String>,
}

/// A memory waiting to be turned into a state (memories are written where
/// the world is not at hand).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pending {
    pub who: Id,
    pub kind: crate::talk::memory::Kind,
    pub text: String,
    pub e: i8,
    pub with_user: bool,
}

/// Everything the PDS keeps in a save.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Pds {
    /// Event states by player.
    #[serde(default)]
    pub players: BTreeMap<Id, Vec<State>>,
    /// Event states by club.
    #[serde(default)]
    pub teams: BTreeMap<Id, Vec<State>>,
    /// The human player's own states.
    #[serde(default)]
    pub manager: Vec<State>,
    /// What started and ended (the human club, and what he knows elsewhere).
    #[serde(default)]
    pub log: Vec<LogEntry>,
    /// The last matches of the human club.
    #[serde(default)]
    pub reports: Vec<MatchReport>,
    #[serde(default)]
    pub pending: Vec<Pending>,
    /// Minutes played, by day, for the last few weeks (burnout).
    #[serde(default)]
    pub minutes: BTreeMap<Id, Vec<(Date, u16)>>,
    /// Players out for a long time, to notice when they return.
    #[serde(default)]
    pub long_injured: BTreeSet<Id>,
    /// Players who suffered a long-term injury at any point this season (cleared at season rollover, U2.5).
    #[serde(default)]
    pub season_long_injured: BTreeSet<Id>,
    /// Strong cup performances this season: (player, competition) -> count.
    #[serde(default)]
    pub cup_form: BTreeMap<String, u8>,
    /// Clubs that knocked a club out of a cup: (club, opponent, until).
    #[serde(default)]
    pub grudges: Vec<(Id, Id, Date)>,
    /// Mind games from the press: (club, state) for its next match.
    #[serde(default)]
    pub mind_games: Vec<(Id, Kind)>,
    /// Standing states of the human club last time, to log changes.
    #[serde(default)]
    pub standing_seen: BTreeMap<String, Vec<Kind>>,
    /// Manager of each club last seen, to notice a new one.
    #[serde(default)]
    pub managers: BTreeMap<Id, Id>,
    /// Homesick players at the human club yesterday (to notice settling).
    #[serde(default)]
    pub homesick: BTreeSet<Id>,
    /// Hidden standing states the human player has been told about ("id:Kind").
    #[serde(default)]
    pub told: BTreeSet<String>,
    /// Soft staff/training clues noticed for players with hidden states.
    #[serde(default)]
    pub clues: BTreeMap<Id, Vec<SoftClue>>,
    /// Hidden opponent states uncovered by opposition scouting ("id:Kind").
    #[serde(default)]
    pub scouted: BTreeSet<String>,
    /// Players given light duties / rest from training until this date.
    #[serde(default)]
    pub rested_until: BTreeMap<Id, Date>,
    /// Cooldowns for active counterplay actions ("player_id:action" -> until).
    #[serde(default)]
    pub action_cooldown: BTreeMap<String, Date>,
    /// Turned off in the options: no states start (existing ones fade).
    #[serde(default)]
    pub off: bool,
}

const LOG_MAX: usize = 400;
const REPORTS_MAX: usize = 12;

// ------------------------------------------------------------- people

/// A player's sensitivity, from personality and age.
pub fn sens_of(world: &World, p: &Player) -> f32 {
    pds::sensitivity(&p.hidden.personality, world.age(&p.person))
}

fn trait01(v: u8) -> f32 {
    if v == 0 {
        0.5
    } else {
        f32::from(v) / 100.0
    }
}

/// Chance multiplier for a lift or a drop, from sensitivity and character.
pub fn chance_mult(world: &World, p: &Player, good: bool) -> f32 {
    let c = &p.hidden.personality;
    let s = sens_of(world, p);
    let tr = if good { trait01(c.competitiveness) } else { 1.0 - trait01(c.resilience) };
    s * (t::sens::TRAIT_BASE() + t::sens::TRAIT_SPAN() * tr)
}

/// The manager of a club (staff), if any.
pub fn club_manager(world: &World, club: Id) -> Option<&crate::model::Staff> {
    world.club_staff(club).find(|s| s.role == crate::model::StaffRole::Manager)
}

/// How much a manager's word sparks lifts at a club: from his man management
/// and motivation (the human player's own skills when it is his club).
pub fn manager_catalyst(world: &World, career: &Career, club: Id) -> f32 {
    let (mm, mo) = if club == career.club_id && career.seat.manager {
        human_skills(career)
    } else {
        club_manager(world, club).map(|m| (m.attributes.man_management, m.attributes.motivation)).unwrap_or((50, 50))
    };
    t::catalyst::BASE() + t::catalyst::MANAGER() * (f32::from(mm) + f32::from(mo)) / 200.0
}

/// The human manager's man management and motivation, from his background.
pub fn human_skills(career: &Career) -> (u8, u8) {
    use super::profile::Background::*;
    match career.profile.background {
        ExPro => (64, 72),
        Coach => (70, 64),
        Business => (58, 60),
        Newcomer => (52, 55),
    }
}

/// The captain of a club and his leadership.
pub fn captain_of(world: &World, career: &Career, club: Id) -> Option<(Id, u8)> {
    if club == career.club_id {
        if let Some(c) = super::dynamics::captain(world, career) {
            return world.player(c).map(|p| (c, p.attributes.leadership));
        }
    }
    world.squad(club).filter(|p| p.squad == crate::model::SquadRole::Senior).map(|p| (p.id, p.attributes.leadership)).max_by_key(|x| x.1)
}

/// How hard the human player's talks land: his manager states and how much
/// the squad trusts him.
pub fn talk_power(world: &World, career: &Career) -> f32 {
    let states: f32 = active_manager(career).iter().map(|s| pds::def(s.kind).talk).product();
    let trust = squad_trust(world, career);
    (states * (1.0 + t::catalyst::TRUST() * trust / 100.0)).clamp(0.6, 1.5)
}

/// Average trust of the human club's senior players in him, -100 to 100.
pub fn squad_trust(world: &World, career: &Career) -> f32 {
    let ids: Vec<Id> = world.squad(career.club_id).filter(|p| p.squad == crate::model::SquadRole::Senior).map(|p| p.id).collect();
    if ids.is_empty() {
        return 0.0;
    }
    let sum: i32 = ids.iter().map(|&id| i32::from(crate::talk::relations::get(world, career, Who::Player(id), Who::User).trust)).sum();
    sum as f32 / ids.len() as f32
}

// ------------------------------------------------------------- visibility

/// Whether the human player sees a state on this player without being told.
pub fn visible(world: &World, career: &Career, player: Id, club: Option<Id>, vis: Vis) -> bool {
    let ours = club == Some(career.club_id) && career.seat.at_club();
    match vis {
        Vis::Public => true,
        Vis::Staff => ours,
        Vis::Close => ours && crate::talk::relations::get(world, career, Who::Player(player), Who::User).trust >= t::reveal::CLOSE_TRUST() as i8,
        Vis::Private => false,
    }
}

/// Visibility including opposition scout reveals and told standing states.
pub fn visible_kind(world: &World, career: &Career, player: Id, club: Option<Id>, kind: Kind, vis: Vis) -> bool {
    if visible(world, career, player, club, vis) {
        return true;
    }
    let key = events::told_key(player, kind);
    career.pds.told.contains(&key) || career.pds.scouted.contains(&key)
}

/// Drops any soft clues tied to `(player, kind)` once revealed or ended.
pub fn clear_clues_for(career: &mut Career, player: Id, kind: Kind) {
    if let Some(list) = career.pds.clues.get_mut(&player) {
        list.retain(|c| c.kind != kind);
        if list.is_empty() {
            career.pds.clues.remove(&player);
        }
    }
}

// ------------------------------------------------------------- event states

fn length_into(def: &pds::Def, today: Date) -> (Option<Date>, Option<u8>) {
    match def.length {
        Length::Days(d) => (Some(today.add_days(i64::from(d))), None),
        Length::Matches(n) => (None, Some(n)),
        Length::Match => (None, Some(1)),
        Length::Minutes(_) => (None, Some(1)),
        Length::While => (None, None),
    }
}

/// Starts (or refreshes) an event state on a player without a roll.
/// `power` is the strength before the player's own sensitivity.
pub fn put(world: &World, career: &mut Career, p: &Player, kind: Kind, power: f32, cause: &str, by: Option<String>) -> bool {
    put_with(world, career, p, kind, power, cause, by, None)
}

#[allow(clippy::too_many_arguments)]
pub fn put_with(world: &World, career: &mut Career, p: &Player, kind: Kind, power: f32, cause: &str, by: Option<String>, with: Option<Id>) -> bool {
    if career.pds.off {
        return false;
    }
    let def = pds::def(kind);
    let today = career.date;
    let power = (power * (0.6 + 0.4 * sens_of(world, p))).clamp(t::POWER_MIN(), t::POWER_MAX);
    let known = visible_kind(world, career, p.id, p.club_id, kind, def.vis);
    let (until, matches) = length_into(def, today);
    let list = career.pds.players.entry(p.id).or_default();
    if let Some(s) = list.iter_mut().find(|s| s.kind == kind && s.with == with) {
        if s.stacks < def.max_stacks {
            s.stacks += 1;
        }
        s.power = s.power.max(power);
        s.until = match (s.until, until) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        s.matches = match (s.matches, matches) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        s.cause = cause.to_string();
        return false;
    }
    list.push(State { kind, stacks: 1, power, from: today, until, matches, cause: cause.to_string(), known, with, by });
    if p.club_id == Some(career.club_id) {
        log(career, Holder::Player(p.id), kind, true, cause, known);
    }
    true
}

/// Rolls for an event state: the catalogue chance x the player's character
/// x `mult` (catalysts). Returns true when it starts.
pub fn try_put(world: &World, career: &mut Career, p: &Player, kind: Kind, mult: f32, cause: &str, by: Option<String>, salt: &str) -> bool {
    if career.pds.off {
        return false;
    }
    let def = pds::def(kind);
    let chance = (def.chance * chance_mult(world, p, def.good) * mult).clamp(0.0, 0.97);
    let mut rng = career.rng(&format!("pds-{salt}-{}-{:?}", p.id, kind));
    if !rng.chance(f64::from(chance)) {
        return false;
    }
    put(world, career, p, kind, mult.clamp(0.7, 1.4), cause, by)
}

/// Ends an event state on a player.
pub fn clear(career: &mut Career, player: Id, kind: Kind, why: &str) -> bool {
    let Some(list) = career.pds.players.get_mut(&player) else { return false };
    let before = list.len();
    let known = list.iter().any(|s| s.kind == kind && s.known);
    list.retain(|s| s.kind != kind);
    if list.len() == before {
        return false;
    }
    if list.is_empty() {
        career.pds.players.remove(&player);
    }
    clear_clues_for(career, player, kind);
    career.pds.scouted.remove(&events::told_key(player, kind));
    if career.pds.log.iter().any(|e| e.who == Holder::Player(player) && e.kind == kind) {
        log(career, Holder::Player(player), kind, false, why, known);
    }
    true
}

pub fn has(career: &Career, player: Id, kind: Kind) -> bool {
    career.pds.players.get(&player).is_some_and(|l| l.iter().any(|s| s.kind == kind))
}

/// Starts a team state on a club.
pub fn put_team(career: &mut Career, club: Id, kind: Kind, power: f32, cause: &str) -> bool {
    if career.pds.off {
        return false;
    }
    let def = pds::def(kind);
    let today = career.date;
    let (until, matches) = length_into(def, today);
    let list = career.pds.teams.entry(club).or_default();
    if let Some(s) = list.iter_mut().find(|s| s.kind == kind) {
        s.until = until.or(s.until);
        s.matches = matches.or(s.matches);
        return false;
    }
    list.push(State {
        kind,
        stacks: 1,
        power: power.clamp(t::POWER_MIN(), t::POWER_MAX),
        from: today,
        until,
        matches,
        cause: cause.into(),
        known: true,
        with: None,
        by: None,
    });
    if club == career.club_id {
        log(career, Holder::Team(club), kind, true, cause, true);
    }
    true
}

pub fn clear_team(career: &mut Career, club: Id, kind: Kind, why: &str) {
    if let Some(list) = career.pds.teams.get_mut(&club) {
        let before = list.len();
        list.retain(|s| s.kind != kind);
        if list.len() != before && club == career.club_id {
            log(career, Holder::Team(club), kind, false, why, true);
        }
    }
}

/// Starts a state on the human manager.
pub fn put_manager(career: &mut Career, kind: Kind, cause: &str) {
    if career.pds.off || !career.seat.manager {
        return;
    }
    let def = pds::def(kind);
    let today = career.date;
    let (until, _) = length_into(def, today);
    if let Some(s) = career.pds.manager.iter_mut().find(|s| s.kind == kind) {
        s.until = until;
        return;
    }
    // A new standing replaces the old one of the same group.
    career.pds.manager.retain(|s| pds::def(s.kind).group != def.group);
    career.pds.manager.push(State { kind, stacks: 1, power: 1.0, from: today, until, matches: None, cause: cause.into(), known: true, with: None, by: None });
    log(career, Holder::Manager, kind, true, cause, true);
}

pub fn clear_manager(career: &mut Career, kind: Kind, why: &str) {
    let before = career.pds.manager.len();
    career.pds.manager.retain(|s| s.kind != kind);
    if career.pds.manager.len() != before {
        log(career, Holder::Manager, kind, false, why, true);
    }
}

pub fn active_manager(career: &Career) -> Vec<&State> {
    career.pds.manager.iter().collect()
}

pub(crate) fn log(career: &mut Career, who: Holder, kind: Kind, on: bool, cause: &str, known: bool) {
    // Only the human club's people and what he knows go in the log.
    career.pds.log.push(LogEntry { d: career.date, who, kind, on, cause: cause.to_string(), known, how: None });
    if career.pds.log.len() > LOG_MAX {
        let extra = career.pds.log.len() - LOG_MAX;
        career.pds.log.drain(0..extra);
    }
}

/// Marks a player's hidden states as known, saying how.
pub fn reveal(career: &mut Career, player: Id, how: &str, private_too: bool) -> Vec<Kind> {
    let mut found = Vec::new();
    if let Some(list) = career.pds.players.get_mut(&player) {
        for s in list.iter_mut().filter(|s| !s.known) {
            let v = pds::def(s.kind).vis;
            if v == Vis::Private && !private_too {
                continue;
            }
            s.known = true;
            found.push(s.kind);
        }
    }
    for k in &found {
        clear_clues_for(career, player, *k);
        if let Some(e) = career.pds.log.iter_mut().rev().find(|e| e.who == Holder::Player(player) && e.kind == *k && e.on && !e.known) {
            e.known = true;
            e.how = Some(how.to_string());
        }
    }
    found
}

/// The match-day ends: event states counted in matches tick down for the
/// club's players and the club itself.
pub(crate) fn match_played(career: &mut Career, club: Id, players: &[Id]) {
    let mut ended: Vec<(Id, Kind, bool)> = Vec::new();
    for id in players {
        if let Some(list) = career.pds.players.get_mut(id) {
            for s in list.iter_mut() {
                if let Some(m) = s.matches.as_mut() {
                    *m = m.saturating_sub(1);
                    if *m == 0 {
                        ended.push((*id, s.kind, s.known));
                    }
                }
            }
            list.retain(|s| s.matches != Some(0));
        }
    }
    for (id, k, known) in ended {
        if career.pds.players.get(&id).is_some_and(|l| l.is_empty()) {
            career.pds.players.remove(&id);
        }
        clear_clues_for(career, id, k);
        career.pds.scouted.remove(&events::told_key(id, k));
        if known && career.pds.log.iter().any(|e| e.who == Holder::Player(id) && e.kind == k) {
            log(career, Holder::Player(id), k, false, "wore off after the match", true);
        }
    }
    if let Some(list) = career.pds.teams.get_mut(&club) {
        let mut gone = Vec::new();
        for s in list.iter_mut() {
            if let Some(m) = s.matches.as_mut() {
                *m = m.saturating_sub(1);
                if *m == 0 {
                    gone.push(s.kind);
                }
            }
        }
        list.retain(|s| s.matches != Some(0));
        if club == career.club_id {
            for k in gone {
                log(career, Holder::Team(club), k, false, "wore off after the match", true);
            }
        }
    }
}

/// Removes states whose days are up.
pub(crate) fn expire(career: &mut Career) {
    let today = career.date;
    let mut ended: Vec<(Id, Kind, bool)> = Vec::new();
    for (id, list) in career.pds.players.iter_mut() {
        for s in list.iter() {
            if s.until.is_some_and(|u| u < today) {
                ended.push((*id, s.kind, s.known));
            }
        }
        list.retain(|s| !s.until.is_some_and(|u| u < today));
    }
    career.pds.players.retain(|_, l| !l.is_empty());
    for (id, k, known) in ended {
        clear_clues_for(career, id, k);
        career.pds.scouted.remove(&events::told_key(id, k));
        if known && career.pds.log.iter().any(|e| e.who == Holder::Player(id) && e.kind == k) {
            log(career, Holder::Player(id), k, false, "wore off", true);
        }
    }
    let ours = career.club_id;
    let mut team_gone = Vec::new();
    for (club, list) in career.pds.teams.iter_mut() {
        for s in list.iter().filter(|s| s.until.is_some_and(|u| u < today)) {
            if *club == ours {
                team_gone.push(s.kind);
            }
        }
        list.retain(|s| !s.until.is_some_and(|u| u < today));
    }
    career.pds.teams.retain(|_, l| !l.is_empty());
    for k in team_gone {
        log(career, Holder::Team(ours), k, false, "wore off", true);
    }
    let gone: Vec<Kind> = career.pds.manager.iter().filter(|s| s.until.is_some_and(|u| u < today)).map(|s| s.kind).collect();
    for k in gone {
        clear_manager(career, k, "wore off");
    }
    career.pds.grudges.retain(|g| g.2 >= today);
    career.pds.rested_until.retain(|_, until| *until >= today);
    career.pds.action_cooldown.retain(|_, until| *until >= today);
    for list in career.pds.clues.values_mut() {
        list.retain(|c| c.d.days_until(today) <= 14);
    }
    career.pds.clues.retain(|_, l| !l.is_empty());
}

/// Scope check used by views.
pub fn is_team(kind: Kind) -> bool {
    pds::def(kind).scope == Scope::Team
}
