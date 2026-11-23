//! What the UI, chats and the assistant see of the PDS: only what the human
//! player knows.

use serde::Serialize;

use super::context::{current, Tagged};
use super::*;
use crate::model::Attributes;

/// One state as the UI shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StateView {
    pub kind: Kind,
    pub name: &'static str,
    pub icon: &'static str,
    pub good: bool,
    pub team: bool,
    pub cause: String,
    /// "+6% composure, +4% decisions".
    pub effect: String,
    /// How long it lasts, in words.
    pub length: String,
    pub blurb: &'static str,
    pub stacks: u8,
}

fn view_of(x: &Tagged) -> StateView {
    let d = pds::def(x.kind);
    let length = match d.length {
        Length::Match => "this match".into(),
        _ => d.length_text(),
    };
    StateView {
        kind: x.kind,
        name: d.name,
        icon: d.icon,
        good: d.good,
        team: d.scope == Scope::Team,
        cause: x.cause.clone(),
        effect: d.effect_text(),
        length,
        blurb: d.blurb,
        stacks: x.stacks,
    }
}

/// A log line as the UI shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LogView {
    pub date: Date,
    pub name: &'static str,
    pub icon: &'static str,
    pub good: bool,
    pub on: bool,
    pub cause: String,
    pub how: Option<String>,
}

/// The PDS part of a player's profile.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PlayerPds {
    /// Known states now.
    pub states: Vec<StateView>,
    /// Hidden states exist that the human player has not found out about
    /// (only said for his own players, as a hint).
    pub hidden_hint: bool,
    /// Attributes with known states applied (equal to base when none).
    pub effective: Attributes,
    /// How easily he is swept up, in words (own players only).
    pub sensitivity: Option<&'static str>,
    pub log: Vec<LogView>,
}

pub fn player(world: &World, career: &Career, id: Id) -> Option<PlayerPds> {
    let p = world.player(id)?;
    let all = current(world, career, p);
    let known: Vec<&Tagged> = all.iter().filter(|x| x.known).collect();
    let ours = p.club_id == Some(career.club_id) && career.seat.at_club();
    let active: Vec<pds::Active> = known.iter().map(|x| pds::Active { kind: x.kind, power: x.power, stacks: x.stacks }).collect();
    // Shown without home/away/cup conditions: those count only on the day.
    let effective = pds::effective(&p.attributes, &active, pds::apply::Ctx::default());
    let mut log: Vec<LogView> = career
        .pds
        .log
        .iter()
        .rev()
        .filter(|e| e.who == Holder::Player(id) && e.known)
        .take(30)
        .map(|e| {
            let d = pds::def(e.kind);
            LogView { date: e.d, name: d.name, icon: d.icon, good: d.good, on: e.on, cause: e.cause.clone(), how: e.how.clone() }
        })
        .collect();
    if let Some(club) = p.club_id {
        if club == career.club_id {
            log.extend(career.pds.log.iter().rev().filter(|e| e.who == Holder::Team(club) && e.known).take(8).map(|e| {
                let d = pds::def(e.kind);
                LogView { date: e.d, name: d.name, icon: d.icon, good: d.good, on: e.on, cause: format!("the team: {}", e.cause), how: e.how.clone() }
            }));
            log.sort_by(|a, b| b.date.cmp(&a.date));
            log.truncate(30);
        }
    }
    let knows_him = ours && crate::talk::relations::get(world, career, Who::Player(id), Who::User).trust >= t::reveal::CLOSE_TRUST() as i8;
    Some(PlayerPds {
        states: known.iter().map(|x| view_of(x)).collect(),
        hidden_hint: ours && all.iter().any(|x| !x.known),
        effective,
        sensitivity: knows_him.then(|| pds::sensitivity_word(sens_of(world, p))),
        log,
    })
}

/// Known states of every senior player at a club (for lists and cards).
pub fn club_states(world: &World, career: &Career, club: Id) -> std::collections::BTreeMap<Id, Vec<StateView>> {
    let cc = super::context::club_ctx(world, career, club);
    let team = super::context::standing_team(world, career, club);
    let mut out = std::collections::BTreeMap::new();
    for p in world.squad(club) {
        let mut v: Vec<StateView> = career
            .pds
            .players
            .get(&p.id)
            .into_iter()
            .flatten()
            .filter(|s| s.known)
            .map(|s| view_of(&Tagged { kind: s.kind, power: s.power, stacks: s.stacks, known: true, cause: s.cause.clone() }))
            .collect();
        v.extend(super::context::standing_player(world, career, p, &cc).iter().filter(|x| x.known).map(view_of));
        if !v.is_empty() {
            out.insert(p.id, v);
        }
    }
    let _ = team;
    out
}

/// The Dynamics overview for the human club: team states, the manager's own,
/// who is up and who is down, the log and the last match reports.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Overview {
    pub available: bool,
    pub team: Vec<StateView>,
    pub manager: Vec<StateView>,
    pub talk_power: f32,
    pub players: Vec<PlayerLine>,
    pub log: Vec<OverviewLog>,
    pub reports: Vec<MatchReport>,
    pub off: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PlayerLine {
    pub id: Id,
    pub name: String,
    pub position: crate::model::Position,
    pub states: Vec<StateView>,
    pub hidden_hint: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OverviewLog {
    pub date: Date,
    pub who: String,
    pub player: Option<Id>,
    pub name: &'static str,
    pub icon: &'static str,
    pub good: bool,
    pub on: bool,
    pub cause: String,
    pub how: Option<String>,
}

pub fn overview(world: &World, career: &Career) -> Overview {
    let club = career.club_id;
    let mut team: Vec<Tagged> = super::context::standing_team(world, career, club);
    for s in career.pds.teams.get(&club).into_iter().flatten() {
        team.push(Tagged { kind: s.kind, power: s.power, stacks: s.stacks, known: true, cause: s.cause.clone() });
    }
    let manager = career.pds.manager.iter().map(|s| view_of(&Tagged { kind: s.kind, power: 1.0, stacks: 1, known: true, cause: s.cause.clone() })).collect();
    let cc = super::context::club_ctx(world, career, club);
    let mut players = Vec::new();
    for p in world.squad(club).filter(|p| p.squad == crate::model::SquadRole::Senior) {
        let mut all: Vec<Tagged> = career
            .pds
            .players
            .get(&p.id)
            .into_iter()
            .flatten()
            .map(|s| Tagged { kind: s.kind, power: s.power, stacks: s.stacks, known: s.known, cause: s.cause.clone() })
            .collect();
        all.extend(super::context::standing_player(world, career, p, &cc));
        let hidden_hint = all.iter().any(|x| !x.known);
        let states: Vec<StateView> = all.iter().filter(|x| x.known).map(view_of).collect();
        if states.is_empty() && !hidden_hint {
            continue;
        }
        players.push(PlayerLine { id: p.id, name: p.person.display_name(), position: p.position, states, hidden_hint });
    }
    players.sort_by_key(|l| std::cmp::Reverse(l.states.len()));
    let name_of = |h: Holder| -> (String, Option<Id>) {
        match h {
            Holder::Player(id) => (world.player(id).map(|p| p.person.display_name()).unwrap_or_default(), Some(id)),
            Holder::Team(_) => ("The team".into(), None),
            Holder::Manager => ("You".into(), None),
        }
    };
    let log = career
        .pds
        .log
        .iter()
        .rev()
        .filter(|e| {
            e.known
                && (e.who == Holder::Manager
                    || e.who == Holder::Team(club)
                    || matches!(e.who, Holder::Player(id) if world.player(id).is_some_and(|p| p.club_id == Some(club))))
        })
        .take(60)
        .map(|e| {
            let d = pds::def(e.kind);
            let (who, player) = name_of(e.who);
            OverviewLog { date: e.d, who, player, name: d.name, icon: d.icon, good: d.good, on: e.on, cause: e.cause.clone(), how: e.how.clone() }
        })
        .collect();
    Overview {
        available: career.seat.at_club(),
        team: team.iter().map(view_of).collect(),
        manager,
        talk_power: if career.seat.manager { talk_power(world, career) } else { 1.0 },
        players,
        log,
        reports: career.pds.reports.iter().rev().cloned().collect(),
        off: career.pds.off,
    }
}

/// The report of one match, when there is one.
pub fn report(career: &Career, fixture_id: u32) -> Option<MatchReport> {
    career.pds.reports.iter().rev().find(|r| r.fixture_id == fixture_id).cloned()
}

/// One line for prompts and the assistant: the states the human player knows
/// a player has ("Rattled (missed a penalty), Confidence boost").
pub fn known_line(world: &World, career: &Career, id: Id) -> Option<String> {
    let p = world.player(id)?;
    let known: Vec<String> = current(world, career, p)
        .into_iter()
        .filter(|x| x.known && pds::def(x.kind).scope != Scope::Team)
        .map(|x| if x.cause.is_empty() { pds::def(x.kind).name.to_string() } else { format!("{} ({})", pds::def(x.kind).name, x.cause) })
        .collect();
    (!known.is_empty()).then(|| known.join(", "))
}

/// What a person feels about himself, for his own chat prompt: every state
/// he has (he knows his own mind), so he can mention it when he trusts you.
pub fn own_line(world: &World, career: &Career, id: Id) -> Option<String> {
    let p = world.player(id)?;
    let mine: Vec<String> = current(world, career, p)
        .into_iter()
        .filter(|x| pds::def(x.kind).scope != Scope::Team)
        .map(|x| format!("{} ({})", pds::def(x.kind).name.to_lowercase(), x.cause))
        .collect();
    (!mine.is_empty()).then(|| mine.join("; "))
}

/// One entry of the state catalogue (for live icons and the help page).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CatalogueEntry {
    pub kind: Kind,
    pub name: &'static str,
    pub icon: &'static str,
    pub good: bool,
    pub team: bool,
    pub effect: String,
    pub length: String,
    pub blurb: &'static str,
}

/// Every state the system knows about.
pub fn catalogue() -> Vec<CatalogueEntry> {
    pds::DEFS
        .iter()
        .map(|d| CatalogueEntry {
            kind: d.kind,
            name: d.name,
            icon: d.icon,
            good: d.good,
            team: d.scope == Scope::Team,
            effect: d.effect_text(),
            length: d.length_text(),
            blurb: d.blurb,
        })
        .collect()
}

/// One line for the assistant's prompt: the team's states and the players
/// of the human club the human player knows are lifted or down.
pub fn squad_line(world: &World, career: &Career) -> Option<String> {
    if career.pds.off || !career.seat.at_club() {
        return None;
    }
    let o = overview(world, career);
    let mut parts = Vec::new();
    if !o.team.is_empty() {
        parts.push(format!("the team: {}", o.team.iter().map(|s| format!("{} ({})", s.name, s.cause)).collect::<Vec<_>>().join(", ")));
    }
    for p in o.players.iter().filter(|p| !p.states.is_empty()).take(8) {
        parts.push(format!("{}: {}", p.name, p.states.iter().map(|s| format!("{} ({})", s.name, s.cause)).collect::<Vec<_>>().join(", ")));
    }
    let hidden = o.players.iter().filter(|p| p.hidden_hint).count();
    if parts.is_empty() && hidden == 0 {
        return None;
    }
    let mut line = format!("- Player states you know of: {}.", if parts.is_empty() { "none".to_string() } else { parts.join("; ") });
    if hidden > 0 {
        line.push_str(&format!(" Something you don't know about is affecting {hidden} of your players."));
    }
    Some(line)
}
