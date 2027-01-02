//! The footballer seat: one player's career, match by match. The AI manager
//! picks the team; the player chooses how he trains and lives, who
//! represents him, what he asks his manager for, and which moves he takes.

use serde::{Deserialize, Serialize};

use crate::model::{Id, World};
use crate::rng::{hash_str, Rng};

use super::super::{market, Career, SeasonRecord};
use super::{train, Line, TrainingFocus};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Lifestyle {
    /// Early nights and extra sessions: faster growth, slower to recover from a night out.
    Professional,
    #[default]
    Balanced,
    /// Spends and enjoys it: happier, but trains worse and tires sooner.
    Socialite,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BossAsk {
    /// More time on the pitch.
    Minutes,
    /// Put me on the transfer list.
    Transfer,
    /// A new contract.
    NewContract,
    /// Tell the manager you are committed to the club.
    Commit,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FootballerState {
    pub training: TrainingFocus,
    pub lifestyle: Lifestyle,
    /// Gross wages and bonuses this career.
    pub earnings: i64,
    pub season_earnings: i64,
    pub gains: u32,
    pub trophies: Vec<String>,
    /// 0 to 100: how the manager sees him.
    pub standing: f32,
    /// Last day he asked the manager something, so he cannot nag.
    #[serde(default)]
    pub last_ask: Option<crate::date::Date>,
    pub retired: bool,
    /// Career totals over closed seasons.
    pub apps: u32,
    pub goals: u32,
}

pub(crate) fn start(world: &World, career: &mut Career, id: Id) {
    career.role.footballer.standing = 50.0;
    let (name, club) = match world.player(id) {
        Some(p) => (p.person.full_name(), p.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_default()),
        None => return,
    };
    career.message(
        "Agent",
        "Your career starts",
        format!(
            "{name}, you play for {club}. The manager picks the team: train well, look after yourself and ask for what you want. Clubs will come for you if you play well, and every offer is yours to take or turn down."
        ),
    );
}

pub(crate) fn daily(world: &mut World, career: &mut Career, id: Id, weekly: bool) {
    let Some(p) = world.player(id) else { return };
    if let Some(c) = p.club_id {
        career.club_id = c;
    }
    let wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
    if !weekly || career.role.footballer.retired {
        return;
    }
    let st = &mut career.role.footballer;
    st.earnings += wage;
    st.season_earnings += wage;
    let (lifestyle, focus) = (st.lifestyle, st.training);
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("footballer-{}", career.date)));
    // Training: professionalism and lifestyle decide how often a week counts.
    let prof = world.player(id).map(|p| f64::from(p.hidden.personality.professionalism)).unwrap_or(50.0);
    let chance = 0.18
        + prof / 500.0
        + match lifestyle {
            Lifestyle::Professional => 0.12,
            Lifestyle::Balanced => 0.0,
            Lifestyle::Socialite => -0.1,
        };
    let mut gained = false;
    if let Some(p) = world.players.iter_mut().find(|p| p.id == id) {
        if rng.chance(chance) && train(p, focus, &mut rng).is_some() {
            gained = true;
        }
    }
    if gained {
        career.role.footballer.gains += 1;
    }
    if let Some(s) = career.players.get_mut(&id) {
        match lifestyle {
            Lifestyle::Socialite => s.condition = (s.condition - 0.04).max(0.5),
            Lifestyle::Professional if focus == TrainingFocus::Fitness => s.condition = (s.condition + 0.05).min(1.0),
            _ => {}
        }
    }
    // Form moves his standing with the manager.
    let form = career.players.get(&id).filter(|s| s.apps > 0).map(|s| s.rating_sum / f32::from(s.apps)).unwrap_or(6.5);
    let st = &mut career.role.footballer;
    st.standing = (st.standing + (form - 6.6) * 0.6 + if lifestyle == Lifestyle::Professional { 0.2 } else { 0.0 }).clamp(0.0, 100.0);
}

/// His rank among the club's senior players at his position (1 = first choice).
fn depth(world: &World, id: Id) -> Option<(usize, usize)> {
    let p = world.player(id)?;
    let club = p.club_id?;
    let mut same: Vec<(u8, Id)> = world.squad(club).filter(|q| q.position == p.position).map(|q| (q.ability, q.id)).collect();
    same.sort_by(|a, b| b.cmp(a));
    Some((same.iter().position(|(_, q)| *q == id)? + 1, same.len()))
}

/// Asks the manager for something. The answer depends on his standing,
/// his ability and how he has been playing.
pub fn ask_boss(world: &mut World, career: &mut Career, id: Id, ask: BossAsk) -> Result<String, String> {
    let today = career.date;
    if career.role.footballer.retired {
        return Err("You have retired.".into());
    }
    let p = world.player(id).ok_or("unknown player")?.clone();
    let club = p.club_id.ok_or("You are without a club.")?;
    if let Some(last) = career.role.footballer.last_ask {
        if last.days_until(today) < 14 {
            return Err("You spoke to the manager less than two weeks ago. Give it time.".into());
        }
    }
    career.role.footballer.last_ask = Some(today);
    let standing = career.role.footballer.standing;
    let (rank, _) = depth(world, id).unwrap_or((1, 1));
    let answer = match ask {
        BossAsk::Minutes => {
            if rank <= 2 && standing >= 45.0 {
                career.role.footballer.standing = (standing + 2.0).min(100.0);
                "\"Keep training like this and you will play. You are close.\"".to_string()
            } else if standing < 35.0 {
                career.role.footballer.standing = (standing - 4.0).max(0.0);
                "\"Earn it on the training pitch first.\" He did not like being asked.".into()
            } else {
                "\"There are players ahead of you. Your chance will come.\"".into()
            }
        }
        BossAsk::Transfer => {
            career.market.listed.insert(id);
            career.role.footballer.standing = (standing - 8.0).max(0.0);
            "\"If that is what you want, we will listen to offers.\" You are on the transfer list.".into()
        }
        BossAsk::NewContract => {
            if p.loan.is_some() {
                "\"You're only on loan here — your parent club handles your contract.\"".into()
            } else if market::has_pre_contract(career, id) {
                "\"You've already signed a pre-contract elsewhere. There's nothing to discuss.\"".into()
            } else {
                let recently_signed = p
                    .contract
                    .as_ref()
                    .and_then(|c| c.terms.started)
                    .is_some_and(|s| s.days_until(today) < 180);
                let level = {
                    let mut a: Vec<u8> = world.squad(club).map(|q| q.ability).collect();
                    a.sort_unstable_by(|x, y| y.cmp(x));
                    a.iter().take(11).map(|&x| f32::from(x)).sum::<f32>() / a.len().clamp(1, 11) as f32
                };
                let years_left = p.contract.as_ref().map(|c| c.expires.year - today.year).unwrap_or(0);
                if recently_signed {
                    "\"You only just signed a new deal. Give it a season before asking again.\"".into()
                } else if f32::from(p.ability) + standing / 10.0 < level - 2.0 {
                    "\"Not now. Show me more and we will talk.\"".into()
                } else if years_left >= 3 {
                    "\"You have plenty of time left on your deal.\"".into()
                } else {
                    let mut terms = market::demand(world, career, club, &p, market::DealKind::Permanent);
                    let cur_wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
                    terms.wage_weekly = cur_wage.max(terms.wage_weekly);
                    terms.years = terms.years.clamp(1, 5);
                    if market::renewal_check(world, career, club, id, &terms, 0).is_err() {
                        "\"The club's finances are too tight for a new deal right now.\"".into()
                    } else {
                        market::write_renewal(world, career, club, id, &terms, crate::model::ContractTerms::default(), 0);
                        career.role.footballer.earnings += terms.signing_bonus;
                        career.role.footballer.season_earnings += terms.signing_bonus;
                        career.market.listed.remove(&id);
                        let ends_year = world.player(id).and_then(|q| q.contract.as_ref()).map(|c| c.expires.year).unwrap_or(today.year + 1);
                        format!(
                            "\"We want you here.\" New deal: {} a week until {}, with a {} bonus.",
                            market::money(terms.wage_weekly),
                            ends_year,
                            market::money(terms.signing_bonus)
                        )
                    }
                }
            }
        }
        BossAsk::Commit => {
            career.market.listed.remove(&id);
            career.role.footballer.standing = (standing + 5.0).min(100.0);
            "\"Good. That is what I want to hear.\"".into()
        }
    };
    Ok(answer)
}

/// Picks (or drops, with `None`) the agent who represents him.
pub fn choose_agent(world: &mut World, career: &mut Career, id: Id, agent_id: Option<Id>) -> Result<String, String> {
    if let Some(a) = agent_id {
        world.agents.iter().find(|x| x.id == a).ok_or("unknown agent")?;
    }
    let p = world.players.iter_mut().find(|p| p.id == id).ok_or("unknown player")?;
    p.agent_id = agent_id;
    let _ = career;
    Ok(match agent_id.and_then(|a| world.agents.iter().find(|x| x.id == a)) {
        Some(a) => format!("{} now represents you.", a.person.full_name()),
        None => "You now represent yourself.".into(),
    })
}

/// Ends the playing career.
pub fn retire(world: &World, career: &mut Career, id: Id) -> Result<String, String> {
    let p = world.player(id).ok_or("unknown player")?;
    if world.age(&p.person) < 30 {
        return Err("You are too young to retire.".into());
    }
    career.role.footballer.retired = true;
    Ok("You will retire at the end of the season.".into())
}

pub(crate) fn lines(world: &World, career: &Career, id: Id) -> Vec<Line> {
    let st = &career.role.footballer;
    let ps = career.players.get(&id).cloned().unwrap_or_default();
    let rating = if ps.apps > 0 { format!("{:.2}", ps.rating_sum / f32::from(ps.apps)) } else { "-".into() };
    let ability = world.player(id).map(|p| p.ability.to_string()).unwrap_or_default();
    vec![
        ("Appearances".into(), ps.apps.to_string()),
        ("Goals".into(), ps.goals.to_string()),
        ("Assists".into(), ps.assists.to_string()),
        ("Average rating".into(), rating),
        ("Ability".into(), ability),
        ("Earnings this season".into(), market::money(st.season_earnings)),
        ("Career earnings".into(), market::money(st.earnings)),
        ("Trophies".into(), if st.trophies.is_empty() { "none yet".into() } else { st.trophies.join(", ") }),
    ]
}

pub(crate) fn season_closed(world: &mut World, career: &mut Career, id: Id, record: &SeasonRecord) -> Vec<Line> {
    let club = career.club_id;
    let comp = |cid: Id| world.competitions.iter().find(|c| c.id == cid).map(|c| c.name.clone()).unwrap_or_default();
    let mut won: Vec<String> = Vec::new();
    for (c, winner) in record.champions.iter().chain(record.cup_winners.iter()) {
        if *winner == club {
            won.push(format!("{} {}", comp(*c), record.year));
        }
    }
    career.role.footballer.trophies.extend(won);
    let ps = career.players.get(&id).cloned().unwrap_or_default();
    career.role.footballer.apps += u32::from(ps.apps);
    career.role.footballer.goals += u32::from(ps.goals);
    let out = lines(world, career, id);
    career.role.footballer.season_earnings = 0;
    if career.role.footballer.retired {
        if let Some(p) = world.players.iter_mut().find(|p| p.id == id) {
            p.club_id = None;
            p.contract = None;
        }
        career.sacked = true;
        let st = &career.role.footballer;
        career.message(
            "Agent",
            "Retired",
            format!("You hang up your boots after {} appearances and {} goals, with {} earned.", st.apps, st.goals, market::money(st.earnings)),
        );
    }
    out
}
