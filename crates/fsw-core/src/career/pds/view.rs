//! What the UI, chats and the assistant see of the PDS: only what the human
//! player knows, layered across midweek (qualitative + clues), matchday
//! (fixture-aware readiness), and post-match reports.

use serde::Serialize;

use super::context::{current, matchday_player, matchday_team, Tagged};
use super::*;
use crate::model::{Attributes, SquadRole};

/// One state as the UI shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StateView {
    pub kind: Kind,
    pub name: &'static str,
    pub icon: &'static str,
    pub good: bool,
    pub team: bool,
    /// Passive context/identity state (armband, hometown, contract year, last dance)
    /// vs active emotional/form state.
    pub passive: bool,
    pub cause: String,
    /// "+6% composure, +4% decisions" (for Dev Studio / Show PDS numbers).
    pub effect: String,
    /// "Moderate lift · composure, decisions, finishing" (default qualitative copy).
    pub effect_qualitative: String,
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
        passive: pds::is_passive(x.kind),
        cause: x.cause.clone(),
        effect: d.effect_text(),
        effect_qualitative: d.qualitative_effect(),
        length,
        blurb: d.blurb,
        stacks: x.stacks,
    }
}

/// A soft staff/training observation (deliberately hides the underlying `Kind`).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ClueView {
    pub date: Date,
    pub by: String,
    pub role: String,
    pub text: String,
}

/// A soft clue in the squad overview.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SquadClueView {
    pub player: Id,
    pub name: String,
    pub position: crate::model::Position,
    pub date: Date,
    pub by: String,
    pub role: String,
    pub text: String,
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

/// Directional readiness shift per attribute family on Matchday (-2 to +2).
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
pub struct AreaImpact {
    pub technical: i8,
    pub mental: i8,
    pub physical: i8,
    pub keeping: i8,
}

fn compute_area_impact(base: &Attributes, eff: &Attributes) -> AreaImpact {
    let avg_delta = |names: &[&str]| -> i8 {
        let mut sum = 0i32;
        let mut count = 0i32;
        for &n in names {
            if let (Some(b), Some(e)) = (base.get(n), eff.get(n)) {
                sum += i32::from(e) - i32::from(b);
                count += 1;
            }
        }
        if count == 0 {
            return 0;
        }
        let avg = sum as f32 / count as f32;
        if avg >= 3.5 {
            2
        } else if avg >= 0.7 {
            1
        } else if avg <= -3.5 {
            -2
        } else if avg <= -0.7 {
            -1
        } else {
            0
        }
    };
    AreaImpact {
        technical: avg_delta(&Attributes::TECHNICAL),
        mental: avg_delta(&Attributes::MENTAL),
        physical: avg_delta(&Attributes::PHYSICAL),
        keeping: avg_delta(&Attributes::GOALKEEPING),
    }
}

/// Whether today is matchday for the human club.
pub fn is_matchday(career: &Career) -> bool {
    career.next_fixture().is_some_and(|f| f.date == career.date)
}

/// The PDS part of a player's profile.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PlayerPds {
    /// Known states now (includes both active and passive; UI filters by `passive`).
    pub states: Vec<StateView>,
    /// Legacy field kept for compatibility; always false in PDS v2 (replaced by `clues`).
    pub hidden_hint: bool,
    /// Soft staff/training clues noticed by coaches or physios.
    pub clues: Vec<ClueView>,
    /// Active managerial counterplay actions available for this player's known drops.
    pub actions: Vec<CounterplayOption>,
    /// Whether today is matchday for the human club.
    pub is_matchday: bool,
    /// Directional family impact on matchday (None midweek).
    pub matchday_impact: Option<AreaImpact>,
    /// Attributes with known states applied (used on Matchday or when "Show PDS numbers" is on).
    pub effective: Attributes,
    /// How easily he is swept up, in words (own players only when close).
    pub sensitivity: Option<&'static str>,
    pub log: Vec<LogView>,
}

pub fn player(world: &World, career: &Career, id: Id) -> Option<PlayerPds> {
    let p = world.player(id)?;
    let ours = p.club_id == Some(career.club_id) && career.seat.at_club();
    let md = ours && is_matchday(career);
    let (all, ctx) = if md {
        if let Some(f) = career.next_fixture() {
            let club = career.club_id;
            let cc = super::context::club_ctx(world, career, club);
            let team = matchday_team(world, career, f, club);
            matchday_player(world, career, f, p, club, &cc, &team)
        } else {
            (current(world, career, p), pds::apply::Ctx::default())
        }
    } else {
        (current(world, career, p), pds::apply::Ctx::default())
    };
    let known: Vec<&Tagged> = all.iter().filter(|x| x.known).collect();
    let active: Vec<pds::Active> = known.iter().map(|x| pds::Active { kind: x.kind, power: x.power, stacks: x.stacks }).collect();
    let effective = pds::effective(&p.attributes, &active, ctx);
    let matchday_impact = md.then(|| compute_area_impact(&p.attributes, &effective));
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
    let clues: Vec<ClueView> = if ours {
        career
            .pds
            .clues
            .get(&id)
            .into_iter()
            .flatten()
            .map(|c| ClueView { date: c.d, by: c.by.clone(), role: c.role.clone(), text: c.text.clone() })
            .collect()
    } else {
        Vec::new()
    };
    let actions = if ours { actions::available_actions(world, career, id) } else { Vec::new() };
    Some(PlayerPds {
        states: known.iter().map(|x| view_of(x)).collect(),
        hidden_hint: false,
        clues,
        actions,
        is_matchday: md,
        matchday_impact,
        effective,
        sensitivity: knows_him.then(|| pds::sensitivity_word(sens_of(world, p))),
        log,
    })
}

/// Known active states of every senior player at a club (for squad list icons).
/// Passive identity states are excluded from list icons to prevent icon soup.
pub fn club_states(world: &World, career: &Career, club: Id) -> std::collections::BTreeMap<Id, Vec<StateView>> {
    let cc = super::context::club_ctx(world, career, club);
    let mut out = std::collections::BTreeMap::new();
    for p in world.squad(club) {
        let mut v: Vec<StateView> = career
            .pds
            .players
            .get(&p.id)
            .into_iter()
            .flatten()
            .filter(|s| {
                let key = super::events::told_key(p.id, s.kind);
                (s.known || career.pds.scouted.contains(&key)) && !pds::is_passive(s.kind)
            })
            .map(|s| view_of(&Tagged { kind: s.kind, power: s.power, stacks: s.stacks, known: true, cause: s.cause.clone() }))
            .collect();
        v.extend(
            super::context::standing_player(world, career, p, &cc)
                .iter()
                .filter(|x| x.known && !pds::is_passive(x.kind))
                .map(view_of),
        );
        if !v.is_empty() {
            out.insert(p.id, v);
        }
    }
    out
}

/// One player's fixture-aware readiness line on Matchday.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MatchdayPlayerLine {
    pub id: Id,
    pub name: String,
    pub position: crate::model::Position,
    pub states: Vec<StateView>,
    pub impact: AreaImpact,
    pub net: i8,
}

/// Full Matchday PDS readiness briefing (team mood, our squad's fixture-aware
/// states & directional readiness, and scout-uncovered opponent intel).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MatchdayOverview {
    pub fixture_id: u32,
    pub title: String,
    pub date: Date,
    pub team: Vec<StateView>,
    pub players: Vec<MatchdayPlayerLine>,
    pub opponent_name: String,
    pub opponent_team: Vec<StateView>,
    pub opponent_intel: Vec<MatchdayPlayerLine>,
}

pub fn matchday(world: &World, career: &Career, fixture_id: Option<u32>) -> Option<MatchdayOverview> {
    if career.pds.off || !career.seat.at_club() {
        return None;
    }
    let club = career.club_id;
    let f = match fixture_id {
        Some(fid) => career.season.fixtures.iter().find(|x| x.id == fid)?,
        None => career.next_fixture()?,
    };
    if f.home != club && f.away != club {
        return None;
    }
    let opp = if f.home == club { f.away } else { f.home };
    let home_name = world.club(f.home).map(|c| c.short_name.clone()).unwrap_or_default();
    let away_name = world.club(f.away).map(|c| c.short_name.clone()).unwrap_or_default();
    let opp_name = world.club(opp).map(|c| c.short_name.clone()).unwrap_or_default();

    let team_tags = matchday_team(world, career, f, club);
    let cc = super::context::club_ctx(world, career, club);
    let mut players = Vec::new();
    for p in world.squad(club).filter(|p| p.squad == SquadRole::Senior) {
        let (tags, ctx) = matchday_player(world, career, f, p, club, &cc, &team_tags);
        let indiv: Vec<&Tagged> = tags.iter().filter(|t| pds::def(t.kind).scope != Scope::Team && !pds::is_passive(t.kind)).collect();
        let active: Vec<pds::Active> = tags.iter().map(|t| pds::Active { kind: t.kind, power: t.power, stacks: t.stacks }).collect();
        let eff = pds::effective(&p.attributes, &active, ctx);
        let impact = compute_area_impact(&p.attributes, &eff);
        let net = (impact.technical + impact.mental + impact.physical + impact.keeping).clamp(-4, 4);
        if indiv.is_empty() && net == 0 {
            continue;
        }
        players.push(MatchdayPlayerLine {
            id: p.id,
            name: p.person.display_name(),
            position: p.position,
            states: indiv.into_iter().map(view_of).collect(),
            impact,
            net,
        });
    }
    players.sort_by(|a, b| b.net.abs().cmp(&a.net.abs()).then(b.states.len().cmp(&a.states.len())));

    let opp_team_tags = matchday_team(world, career, f, opp);
    let opp_cc = super::context::club_ctx(world, career, opp);
    let mut opponent_intel = Vec::new();
    for p in world.squad(opp).filter(|p| p.squad == SquadRole::Senior) {
        let (tags, ctx) = matchday_player(world, career, f, p, opp, &opp_cc, &opp_team_tags);
        let indiv: Vec<&Tagged> = tags.iter().filter(|t| pds::def(t.kind).scope != Scope::Team && !pds::is_passive(t.kind)).collect();
        if indiv.is_empty() {
            continue;
        }
        let active: Vec<pds::Active> = tags.iter().map(|t| pds::Active { kind: t.kind, power: t.power, stacks: t.stacks }).collect();
        let eff = pds::effective(&p.attributes, &active, ctx);
        let impact = compute_area_impact(&p.attributes, &eff);
        let net = (impact.technical + impact.mental + impact.physical + impact.keeping).clamp(-4, 4);
        opponent_intel.push(MatchdayPlayerLine {
            id: p.id,
            name: p.person.display_name(),
            position: p.position,
            states: indiv.into_iter().map(view_of).collect(),
            impact,
            net,
        });
    }
    opponent_intel.sort_by(|a, b| b.states.len().cmp(&a.states.len()));

    Some(MatchdayOverview {
        fixture_id: f.id,
        title: format!("{home_name} v {away_name}"),
        date: f.date,
        team: team_tags.iter().map(view_of).collect(),
        players,
        opponent_name: opp_name,
        opponent_team: opp_team_tags.iter().map(view_of).collect(),
        opponent_intel,
    })
}

/// The Dynamics overview for the human club: team states, the manager's own,
/// who is up and who is down, soft staff clues, the log and the last match reports.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Overview {
    pub available: bool,
    pub is_matchday: bool,
    pub team: Vec<StateView>,
    pub manager: Vec<StateView>,
    pub talk_power: f32,
    pub players: Vec<PlayerLine>,
    /// Soft training/medical observations from your staff.
    pub clues: Vec<SquadClueView>,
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
    let mut clues = Vec::new();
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
        let states: Vec<StateView> = all.iter().filter(|x| x.known).map(view_of).collect();
        if let Some(cs) = career.pds.clues.get(&p.id) {
            for c in cs {
                clues.push(SquadClueView {
                    player: p.id,
                    name: p.person.display_name(),
                    position: p.position,
                    date: c.d,
                    by: c.by.clone(),
                    role: c.role.clone(),
                    text: c.text.clone(),
                });
            }
        }
        if states.is_empty() {
            continue;
        }
        players.push(PlayerLine { id: p.id, name: p.person.display_name(), position: p.position, states, hidden_hint: false });
    }
    players.sort_by_key(|l| std::cmp::Reverse(l.states.iter().filter(|s| !s.passive).count()));
    clues.sort_by(|a, b| b.date.cmp(&a.date));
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
        is_matchday: is_matchday(career),
        team: team.iter().map(view_of).collect(),
        manager,
        talk_power: if career.seat.manager { talk_power(world, career) } else { 1.0 },
        players,
        clues,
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
    pub passive: bool,
    pub effect: String,
    pub effect_qualitative: String,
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
            passive: pds::is_passive(d.kind),
            effect: d.effect_text(),
            effect_qualitative: d.qualitative_effect(),
            length: d.length_text(),
            blurb: d.blurb,
        })
        .collect()
}

/// One line for the assistant's prompt: the team's states, known player
/// states, and any soft staff observations.
pub fn squad_line(world: &World, career: &Career) -> Option<String> {
    if career.pds.off || !career.seat.at_club() {
        return None;
    }
    let o = overview(world, career);
    let mut parts = Vec::new();
    if !o.team.is_empty() {
        parts.push(format!("the team: {}", o.team.iter().map(|s| format!("{} ({})", s.name, s.cause)).collect::<Vec<_>>().join(", ")));
    }
    for p in o.players.iter().filter(|p| p.states.iter().any(|s| !s.passive)).take(8) {
        let active: Vec<String> = p.states.iter().filter(|s| !s.passive).map(|s| format!("{} ({})", s.name, s.cause)).collect();
        parts.push(format!("{}: {}", p.name, active.join(", ")));
    }
    if parts.is_empty() && o.clues.is_empty() {
        return None;
    }
    let mut line = format!("- Player states you know of: {}.", if parts.is_empty() { "none".to_string() } else { parts.join("; ") });
    if !o.clues.is_empty() {
        let notes: Vec<String> = o.clues.iter().take(4).map(|c| format!("{} ({})", c.name, c.text)).collect();
        line.push_str(&format!(" Staff observations to look into: {}.", notes.join("; ")));
    }
    Some(line)
}
