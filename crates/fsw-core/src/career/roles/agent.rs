//! The agent seat: a portfolio of clients. Sign players, pitch them to
//! clubs, haggle their wages, and earn a cut of every deal and wage.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::{Id, SquadRole, World};
use crate::rng::{hash_str, Rng};

use super::super::market::{self, Stage};
use super::super::Career;
use super::Line;

crate::knobs! {
    KNOBS in "agent", group "transfers", section "Agents";
    /// Share of a client's wage the agent takes each week.
    pub WAGE_CUT: f64 = 0.03;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AgentState {
    pub reputation: f32,
    pub commission: i64,
    pub season_commission: i64,
    /// 0 to 100 per client.
    pub satisfaction: BTreeMap<Id, f32>,
    /// Deals whose fee has been paid out.
    pub paid: BTreeSet<u32>,
    pub deals_done: u32,
    pub signed: u32,
    pub lost: u32,
    /// Players approached this season: each can be asked once.
    pub approached: BTreeSet<Id>,
}

fn agent(world: &World, id: Id) -> Option<&crate::model::Agent> {
    world.agents.iter().find(|a| a.id == id)
}

pub fn clients(world: &World, id: Id) -> Vec<Id> {
    world.players.iter().filter(|p| p.agent_id == Some(id)).map(|p| p.id).collect()
}

pub(crate) fn start(world: &World, career: &mut Career, id: Id) {
    let a = agent(world, id);
    let agency_rep = a.and_then(|a| world.agencies.iter().find(|g| g.id == a.agency_id)).map(|g| f32::from(g.reputation)).unwrap_or(40.0);
    career.role.agent.reputation = agency_rep;
    for c in clients(world, id) {
        career.role.agent.satisfaction.insert(c, 60.0);
    }
    let n = career.role.agent.satisfaction.len();
    career.message(
        "Agency",
        "Your client list",
        format!(
            "You look after {n} players. You earn {}% of their wages every week and a fee on every move. Sign new clients, pitch them to clubs and push for the best wage you can, but a club pushed too far walks away.",
            (WAGE_CUT() * 100.0) as i64
        ),
    );
}

pub(crate) fn daily(world: &mut World, career: &mut Career, id: Id, weekly: bool) {
    // Fees on completed moves.
    let today = career.date;
    let done: Vec<(u32, i64, String, Id)> = career
        .market
        .deals
        .iter()
        .filter(|d| d.stage == Stage::Done && !career.role.agent.paid.contains(&d.id))
        .filter(|d| world.player(d.player_id).is_some_and(|p| p.agent_id == Some(id)))
        .map(|d| (d.id, d.agent_fee, d.player_name.clone(), d.player_id))
        .collect();
    for (deal, fee, name, pid) in done {
        let st = &mut career.role.agent;
        st.paid.insert(deal);
        st.commission += fee;
        st.season_commission += fee;
        st.deals_done += 1;
        st.reputation = (st.reputation + 2.0).min(100.0);
        if let Some(s) = st.satisfaction.get_mut(&pid) {
            *s = (*s + 15.0).min(100.0);
        }
        career.message("Agency", "Fee paid", format!("{name}'s move is done. Your fee: {}.", market::money(fee)));
    }
    if !weekly {
        return;
    }
    let mine = clients(world, id);
    // The weekly cut of wages.
    let cut: i64 = mine.iter().filter_map(|c| world.player(*c)).filter_map(|p| p.contract.as_ref()).map(|c| (c.wage_weekly as f64 * WAGE_CUT()) as i64).sum();
    career.role.agent.commission += cut;
    career.role.agent.season_commission += cut;
    // Satisfaction: playing time and a contract.
    let mut leaving = Vec::new();
    for c in &mine {
        let Some(p) = world.player(*c) else { continue };
        let s = career.role.agent.satisfaction.entry(*c).or_insert(60.0);
        let ps = career.players.get(c);
        let playing = ps.map(|s| s.apps).unwrap_or(0);
        let weeks = career.season.fixtures.iter().filter(|f| f.result.is_some() && (Some(f.home) == p.club_id || Some(f.away) == p.club_id)).count();
        let share = if weeks > 0 { f32::from(playing) / weeks as f32 } else { 0.6 };
        *s += (share - 0.45) * 2.0;
        if p.club_id.is_none() {
            *s -= 3.0;
        }
        *s = s.clamp(0.0, 100.0);
        if *s < 15.0 {
            leaving.push(*c);
        }
    }
    for c in leaving {
        if let Some(p) = world.players.iter_mut().find(|p| p.id == c) {
            p.agent_id = None;
            let name = p.person.full_name();
            career.role.agent.satisfaction.remove(&c);
            career.role.agent.lost += 1;
            career.role.agent.reputation = (career.role.agent.reputation - 3.0).max(0.0);
            career.message("Agency", "Client gone", format!("{name} has left you. He felt ignored."));
        }
    }
    let _ = today;
    // Write the reputation back where other people read it.
    let rep = career.role.agent.reputation.round().clamp(1.0, 99.0) as u8;
    if let Some(a) = world.agents.iter_mut().find(|a| a.id == id) {
        a.network = a.network.max(rep / 2);
    }
}

/// Players worth approaching: good enough for the agent's reputation and
/// not yet approached this season.
pub fn prospects(world: &World, career: &Career, id: Id) -> Vec<Id> {
    let rep = career.role.agent.reputation;
    let mut v: Vec<(u8, Id)> = world
        .players
        .iter()
        .filter(|p| p.agent_id != Some(id) && p.squad == SquadRole::Senior && !career.role.agent.approached.contains(&p.id))
        .filter(|p| f32::from(p.ability) <= rep + 25.0 && f32::from(p.ability) >= rep - 20.0)
        .map(|p| (p.ability, p.id))
        .collect();
    v.sort_by(|a, b| b.cmp(a));
    v.into_iter().take(40).map(|(_, p)| p).collect()
}

/// Asks a player to sign. The chance depends on the agent's reputation and
/// network against the player's standing, and on his current agent.
pub fn approach(world: &mut World, career: &mut Career, id: Id, player_id: Id) -> Result<String, String> {
    let a = agent(world, id).ok_or("unknown agent")?.clone();
    let p = world.player(player_id).ok_or("unknown player")?.clone();
    if p.agent_id == Some(id) {
        return Err("He is already your client.".into());
    }
    if !career.role.agent.approached.insert(player_id) {
        return Err("You have already asked him this season.".into());
    }
    let rep = career.role.agent.reputation;
    let mut chance = 0.35 + f64::from(rep - f32::from(p.ability)) / 100.0 + f64::from(a.network) / 400.0;
    if p.agent_id.is_some() {
        chance -= 0.2;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("approach-{id}-{player_id}-{}", career.season.year)));
    let name = p.person.full_name();
    if rng.chance(chance.clamp(0.05, 0.9)) {
        if let Some(pl) = world.players.iter_mut().find(|x| x.id == player_id) {
            pl.agent_id = Some(id);
        }
        career.role.agent.satisfaction.insert(player_id, 65.0);
        career.role.agent.signed += 1;
        Ok(format!("{name} has signed with you."))
    } else {
        Ok(format!("{name} is staying where he is."))
    }
}

/// Stops representing a client.
pub fn release(world: &mut World, career: &mut Career, id: Id, player_id: Id) -> Result<String, String> {
    let p = world.players.iter_mut().find(|p| p.id == player_id && p.agent_id == Some(id)).ok_or("He is not your client.")?;
    p.agent_id = None;
    career.role.agent.satisfaction.remove(&player_id);
    Ok(format!("You no longer represent {}.", p.person.full_name()))
}

/// Pitches a client to a club: its director looks and may bid.
pub fn pitch(world: &mut World, career: &mut Career, id: Id, player_id: Id, club: Id) -> Result<String, String> {
    let p = world.player(player_id).filter(|p| p.agent_id == Some(id)).ok_or("He is not your client.")?;
    let name = p.person.full_name();
    let club_name = world.club(club).map(|c| c.name.clone()).ok_or("unknown club")?;
    match market::ai_bid(world, career, club, player_id) {
        Ok(()) => Ok(format!("{club_name} are interested in {name}. Watch for their offer.")),
        Err(why) => Err(format!("{club_name} passed on {name}: {why}.")),
    }
}

pub(crate) fn lines(world: &World, career: &Career, id: Id) -> Vec<Line> {
    let st = &career.role.agent;
    let mine = clients(world, id);
    let sat = if mine.is_empty() { 0.0 } else { mine.iter().map(|c| st.satisfaction.get(c).copied().unwrap_or(60.0)).sum::<f32>() / mine.len() as f32 };
    vec![
        ("Clients".into(), mine.len().to_string()),
        ("Commission this season".into(), market::money(st.season_commission)),
        ("Career commission".into(), market::money(st.commission)),
        ("Moves done".into(), st.deals_done.to_string()),
        ("Client satisfaction".into(), format!("{sat:.0}")),
        ("Reputation".into(), format!("{:.0}", st.reputation)),
    ]
}

pub(crate) fn season_closed(world: &mut World, career: &mut Career, id: Id) -> Vec<Line> {
    let out = lines(world, career, id);
    career.role.agent.season_commission = 0;
    career.role.agent.approached.clear();
    out
}
