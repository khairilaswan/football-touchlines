//! What the department hears: agents offering players, shady tips for sale,
//! scouts' contacts, the press finding out (prices go up), decoys, rival
//! clubs on the same target, Kickfeed clues, stories from the road and
//! other clubs trying to poach a scout.

use crate::model::{Id, Player, World};
use crate::rng::{hash_str, Rng};

use super::network;
use super::tune::{deep, intel as t};
use super::{head_name, level, opinion, people, recruit, Career, Intel, IntelKind, Rival, Story, Tag};

fn push(career: &mut Career, mut item: Intel) -> u32 {
    item.id = super::next_id(career);
    let id = item.id;
    career.scouting.intel.push(item);
    while career.scouting.intel.len() > t::KEEP() {
        // Oldest closed first.
        match career.scouting.intel.iter().position(|i| !i.open) {
            Some(i) => {
                career.scouting.intel.remove(i);
            }
            None => {
                career.scouting.intel.remove(0);
            }
        }
    }
    id
}

fn item(career: &Career, kind: IntelKind, title: String, text: String) -> Intel {
    Intel {
        id: 0,
        date: career.date,
        kind,
        player: None,
        club: None,
        from: None,
        from_name: String::new(),
        title,
        text,
        price: 0,
        open: false,
        outcome: String::new(),
        seen: false,
    }
}

/// Daily: the weekly round of things heard, heat fading and rivals moving.
pub fn daily(world: &mut World, career: &mut Career) {
    let today = career.date;
    career.scouting.heat.retain(|_, (_, until)| *until >= today);
    career.scouting.decoys.retain(|d| d.until >= today);
    expire_open(world, career);
    if today.weekday() != 2 || !career.seat.trades() {
        return;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("intel-{today}")));
    agent_offer(world, career, &mut rng);
    tip_for_sale(world, career, &mut rng);
    contacts(world, career, &mut rng);
    leaks(world, career, &mut rng);
    scouting_reactions(world, career, &mut rng);
    rivals(world, career, &mut rng);
    watched_by_rivals(world, career, &mut rng);
    ffp_opportunities(world, career, &mut rng);
    clause_alerts(world, career);
    kickfeed_clues(world, career, &mut rng);
    stories(world, career, &mut rng);
    poach(world, career, &mut rng);
}

const POACH_EXPIRY_DAYS: i64 = 10;
const AGENT_OFFER_EXPIRY_DAYS: i64 = 14;
const TIP_EXPIRY_DAYS: i64 = 7;

/// Closes unanswered time-limited intel items; unanswered poach offers let the scout walk.
fn expire_open(world: &mut World, career: &mut Career) {
    let today = career.date;
    let club = career.club_id;
    let expired: Vec<(u32, IntelKind, Option<Id>, Option<Id>, i64, String)> = career
        .scouting
        .intel
        .iter()
        .filter(|i| {
            if !i.open {
                return false;
            }
            let age = i.date.days_until(today);
            match i.kind {
                IntelKind::Poach => age >= POACH_EXPIRY_DAYS,
                IntelKind::AgentOffer => age >= AGENT_OFFER_EXPIRY_DAYS,
                IntelKind::Tip => age >= TIP_EXPIRY_DAYS,
                _ => false,
            }
        })
        .map(|i| (i.id, i.kind, i.from, i.club, i.price, i.from_name.clone()))
        .collect();
    for (id, kind, from, to_club, price, from_name) in expired {
        let outcome = match kind {
            IntelKind::Poach => {
                let still_here = from.and_then(|sid| world.staff.iter().find(|s| s.id == sid)).is_some_and(|s| s.club_id == Some(club));
                if let (true, Some(sid), Some(to)) = (still_here, from, to_club) {
                    let expires = super::super::recruit::staff_contract_end(career.date, 2);
                    if let Some(s) = world.staff.iter_mut().find(|s| s.id == sid) {
                        s.club_id = Some(to);
                        s.contract = Some(crate::model::Contract {
                            wage_weekly: price,
                            expires,
                            squad_number: None,
                            release_clause: None,
                            terms: Default::default(),
                        });
                    }
                    super::super::staffing::on_staff_departed(world, career, sid);
                    let dest = world.club(to).map(|c| c.name.clone()).unwrap_or_default();
                    let msg = format!("{from_name} heard nothing back on a counter-offer and left to join {dest}.");
                    career.message("Club secretary", "Scout departed", msg.clone());
                    msg
                } else {
                    format!("{from_name} is no longer at the club.")
                }
            }
            IntelKind::AgentOffer => "The agent moved on after hearing nothing back.".into(),
            IntelKind::Tip => "The tip went cold.".into(),
            _ => continue,
        };
        if let Some(i) = career.scouting.intel.iter_mut().find(|i| i.id == id) {
            i.open = false;
            i.outcome = outcome;
        }
    }
}

/// Whether a player is near the squad's level (`lvl` from [`level`], worked
/// out once by the caller: it ranks the whole squad).
fn level_ok(world: &World, lvl: f64, p: &Player) -> bool {
    f64::from(p.ability) >= lvl - 8.0 || (world.age(&p.person) <= 21 && f64::from(p.hidden.potential) >= lvl)
}

fn agent_offer(world: &World, career: &mut Career, rng: &mut Rng) {
    if !rng.chance(t::AGENT_OFFER()) {
        return;
    }
    let club = career.club_id;
    let lvl = level(world, career);
    let mine = world.club(club).map(|c| c.reputation).unwrap_or(50);
    // Agents push clients who want a move and might fit.
    let mut pool: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| p.agent_id.is_some() && p.club_id != Some(club) && !career.scouting.ignored.contains(&p.id))
        .filter(|p| (f64::from(p.ability) - lvl).abs() <= 8.0)
        .filter(|p| p.club_id.and_then(|c| world.club(c)).is_none_or(|c| c.reputation <= mine + 5))
        .collect();
    if pool.is_empty() {
        return;
    }
    rng.shuffle(&mut pool);
    let p = pool[0];
    let Some(agent) = p.agent_id.and_then(|a| world.agents.iter().find(|x| x.id == a)) else { return };
    let pitch = if p.club_id.is_none() {
        "He's a free agent and ready to sign tomorrow.".to_string()
    } else if p.contract.as_ref().is_some_and(|c| career.date.days_until(c.expires) < 365) {
        "His contract runs out within a year, so the price is right.".to_string()
    } else {
        "He wants a new challenge and your club is top of his list.".to_string()
    };
    let mut x = item(
        career,
        IntelKind::AgentOffer,
        format!("{} offers you {}", agent.person.full_name(), p.person.full_name()),
        format!("{} ({}, {}). {pitch}", p.person.full_name(), crate::talk::position_word(p.position), world.age(&p.person)),
    );
    x.player = Some(p.id);
    x.from = Some(agent.id);
    x.from_name = agent.person.full_name();
    x.open = true;
    push(career, x);
    // The agent's own (glowing) view goes on file.
    recruit::learn(career, p.id, 8);
    let o = opinion::form(world, career, None, p, false, &[Tag::AgentOffer]);
    let _ = o;
}

fn tip_for_sale(world: &World, career: &mut Career, rng: &mut Rng) {
    if !rng.chance(t::TIP()) {
        return;
    }
    let shady: Vec<&crate::model::Agent> = world.agents.iter().filter(|a| a.manipulativeness >= 55 || a.discretion <= 35).collect();
    if shady.is_empty() {
        return;
    }
    let agent = *rng.pick(&shady);
    // A scam names a poor player; a real tip names a hidden talent.
    let scam = rng.chance((t::SCAM() + f64::from(agent.manipulativeness) / 300.0).min(0.9));
    let lvl = level(world, career);
    let club = career.club_id;
    let mut pool: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| p.club_id != Some(club) && world.age(&p.person) <= 23)
        .filter(|p| {
            if scam {
                f64::from(p.hidden.potential) < lvl - 6.0
            } else {
                f64::from(p.hidden.potential) >= lvl + 3.0 && recruit::knowledge(world, career, p) < 40
            }
        })
        .collect();
    if pool.is_empty() {
        return;
    }
    rng.shuffle(&mut pool);
    let p = pool[0];
    let price = super::market::round_fee((10_000.0 + lvl * 400.0) * (1.0 + super::tier(world, career) as f64 * -0.15).max(0.3));
    let mut x = item(
        career,
        IntelKind::Tip,
        format!("{} has a \"guaranteed\" talent for you", agent.person.full_name()),
        "He won't say who until you pay. \"A youngster nobody else has seen. Trust me.\"".to_string(),
    );
    x.player = Some(p.id);
    x.from = Some(agent.id);
    x.from_name = agent.person.full_name();
    x.price = price;
    x.open = true;
    push(career, x);
}

fn contacts(world: &World, career: &mut Career, rng: &mut Rng) {
    let club = career.club_id;
    let lvl_now = level(world, career);
    let roles = super::super::market::RoleIndex::new(world);
    let scouts: Vec<(Id, String, u8)> =
        world.club_staff(club).filter(|s| people::is_scout(s)).map(|s| (s.id, s.person.full_name(), people::contacts(world, s))).collect();
    for (sid, name, c) in scouts {
        if !rng.chance(t::CONTACT_TIP() * f64::from(c) / 100.0) {
            continue;
        }
        // Unhappy players and bargains he hears of.
        let mut pool: Vec<&Player> = world
            .players
            .iter()
            .filter(|p| p.club_id.is_some() && p.club_id != Some(club) && level_ok(world, lvl_now, p))
            .filter(|p| {
                let ending = p.contract.as_ref().is_some_and(|k| career.date.days_until(k.expires) < 240);
                let unhappy = career.talk.mood(p.id) <= -20 || roles.role(world, p.club_id.unwrap_or(0), p) >= super::super::market::Role::Backup;
                ending || unhappy
            })
            .collect();
        if pool.is_empty() {
            continue;
        }
        rng.shuffle(&mut pool);
        let p = pool[0];
        let ending = p.contract.as_ref().is_some_and(|k| career.date.days_until(k.expires) < 240);
        let club_name = p.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_default();
        let text = if ending {
            format!("A friend at {club_name} tells me {} won't sign a new deal. He could be a bargain.", p.person.full_name())
        } else {
            format!("I hear {} isn't happy at {club_name}: he wants more football. Could be the moment to move.", p.person.full_name())
        };
        let mut x = item(career, IntelKind::Contact, format!("{name} heard something"), text);
        x.player = Some(p.id);
        x.from = Some(sid);
        x.from_name = name.clone();
        x.club = p.club_id;
        push(career, x);
        recruit::learn(career, p.id, 10);
    }
}

/// How closely the club is watching a player (reports, trips, shortlist).
fn closeness(career: &Career, id: Id) -> u32 {
    let ops = career.scouting.opinions.iter().filter(|o| o.player == id).count() as u32;
    let live = u32::from(career.scouting.seen_live.get(&id).copied().unwrap_or(0));
    let short = u32::from(career.market.shortlist.contains(&id)) * 2;
    ops + live * 2 + short
}

fn leaks(world: &World, career: &mut Career, rng: &mut Rng) {
    let today = career.date;
    let targets: Vec<Id> = career.market.shortlist.clone();
    for id in targets {
        let decoy_on = career.scouting.decoys.iter().any(|d| d.target == id && d.until >= today);
        let close = closeness(career, id);
        let chance = t::LEAK() * f64::from(close.min(6)) / 3.0 * if decoy_on { 0.3 } else { 1.0 };
        if !rng.chance(chance) {
            continue;
        }
        let Some(p) = world.player(id) else { continue };
        let Some(their) = p.club_id else { continue };
        let heat = career.scouting.heat.get(&id).map(|h| h.0).unwrap_or(0);
        if heat >= t::HEAT_MAX() {
            continue;
        }
        let outlet = outlet_name(world, rng);
        let mine = world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default();
        let text = format!("{mine} have had scouts watching {} closely, and are weighing up a bid.", p.person.full_name());
        super::super::news::press(world, career, &outlet, &text, vec![career.club_id, their], vec![id]);
        let until = career.date.add_days(t::HEAT_DAYS());
        career.scouting.heat.insert(id, (heat + 1, until));
        let mut x = item(
            career,
            IntelKind::Leak,
            format!("The press know about {}", p.person.full_name()),
            format!(
                "{outlet} ran the story. {} will ask for more now: his price is up about {}%.",
                world.club(their).map(|c| c.name.clone()).unwrap_or_default(),
                ((heat + 1) as f64 * t::HEAT_PRICE() * 100.0).round()
            ),
        );
        x.player = Some(id);
        x.club = Some(their);
        x.from_name = outlet;
        push(career, x);
    }
}

/// Repeated scouting can flatter a target at a smaller club (turning his head)
/// while high press heat can provoke his current manager to hit back publicly.
fn scouting_reactions(world: &World, career: &mut Career, rng: &mut Rng) {
    let club = career.club_id;
    let mine_rep = world.club(club).map(|c| c.reputation).unwrap_or(50);
    let mine_name = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
    let targets: Vec<Id> = career.market.shortlist.clone();
    for id in targets {
        let Some(p) = world.player(id).cloned() else { continue };
        let Some(their) = p.club_id.filter(|&c| c != club) else { continue };
        let their_rep = world.club(their).map(|c| c.reputation).unwrap_or(50);
        let close = closeness(career, id);
        if close >= 4 && their_rep + 4 <= mine_rep && rng.chance(0.20) {
            let already = career
                .scouting
                .intel
                .iter()
                .any(|i| i.player == Some(id) && i.title.contains("flattered") && i.date.days_until(career.date) < 28);
            if !already {
                career.talk.shift_interest_boost(id, 4);
                let agent_name = p
                    .agent_id
                    .and_then(|a| world.agents.iter().find(|x| x.id == a))
                    .map(|a| a.person.full_name())
                    .unwrap_or_else(|| "His representative".into());
                let mut x = item(
                    career,
                    IntelKind::Contact,
                    format!("{} is flattered by your scouting", p.person.full_name()),
                    format!("{agent_name} noticed your scouts at recent games and let it be known {} is eager to hear your pitch.", p.person.full_name()),
                );
                x.player = Some(id);
                x.club = Some(their);
                x.from_name = agent_name;
                push(career, x);
            }
        }
        let heat = career.scouting.heat.get(&id).map(|h| h.0).unwrap_or(0);
        if heat >= 2 && rng.chance(0.25) {
            if let Some(mgr) = world.club_staff(their).find(|s| s.role == crate::model::StaffRole::Manager) {
                let already = career
                    .scouting
                    .intel
                    .iter()
                    .any(|i| i.player == Some(id) && i.title.contains("warns off") && i.date.days_until(career.date) < 28);
                if !already {
                    let mgr_name = mgr.person.full_name();
                    let outlet = outlet_name(world, rng);
                    let text = format!(
                        "{mgr_name} hits back at {mine_name}: \"They need to stop unsettling {} through the press.\"",
                        p.person.full_name()
                    );
                    super::super::news::press(world, career, &outlet, &text, vec![club, their], vec![id]);
                    crate::talk::relations::adjust(career, crate::talk::Who::Staff(mgr.id), crate::talk::Who::User, -3, -1, 0);
                    let mut x = item(career, IntelKind::Leak, format!("{mgr_name} warns off your scouts"), text);
                    x.player = Some(id);
                    x.club = Some(their);
                    x.from_name = outlet;
                    push(career, x);
                }
            }
        }
    }
}

/// Reverse scouting: warn the manager when bigger AI clubs have placed one of
/// his own players on their active recruitment shortlist.
fn watched_by_rivals(world: &World, career: &mut Career, rng: &mut Rng) {
    let club = career.club_id;
    let today = career.date;
    let mut hits: Vec<(Id, Id)> = Vec::new();
    for (&ai_club, (refreshed, ids)) in &career.market.ai_shortlists {
        if ai_club == club || refreshed.days_until(today) > 14 {
            continue;
        }
        for &pid in ids {
            if world.player(pid).is_some_and(|p| p.club_id == Some(club) && p.loan.is_none()) {
                hits.push((ai_club, pid));
            }
        }
    }
    if hits.is_empty() {
        return;
    }
    rng.shuffle(&mut hits);
    for (ai_club, pid) in hits.into_iter().take(2) {
        let already = career
            .scouting
            .intel
            .iter()
            .any(|i| i.kind == IntelKind::Rival && i.player == Some(pid) && i.club == Some(ai_club) && i.date.days_until(today) < 21);
        if already {
            continue;
        }
        let Some(p) = world.player(pid) else { continue };
        let rname = world.club(ai_club).map(|c| c.name.clone()).unwrap_or_default();
        let who = head_name(world, career);
        let mut x = item(
            career,
            IntelKind::Rival,
            format!("{rname} scouts spotted watching {}", p.person.full_name()),
            format!("{who}: \"{rname} had scouts in the directors' box watching {} again. Consider a new contract or brace for a bid.\"", p.person.full_name()),
        );
        x.player = Some(pid);
        x.club = Some(ai_club);
        x.from_name = who;
        push(career, x);
    }
}

/// Tips off the manager when an AI club under FFP pressure has a player who
/// could be prised away at a fire-sale discount.
fn ffp_opportunities(world: &World, career: &mut Career, rng: &mut Rng) {
    if !rng.chance(0.35) {
        return;
    }
    let club = career.club_id;
    let today = career.date;
    let lvl = level(world, career);
    let budget = world.club(club).map(|c| c.finances.transfer_budget).unwrap_or(0).max(0);
    let mut pool: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| {
            p.club_id.is_some_and(|c| c != club && super::market::is_ffp_stressed(world, career, c))
                && p.loan.is_none()
                && level_ok(world, lvl, p)
                && super::market::asking_price_for(world, career, p, club) <= budget.max(500_000)
        })
        .collect();
    if pool.is_empty() {
        return;
    }
    rng.shuffle(&mut pool);
    let p = pool[0];
    let already = career
        .scouting
        .intel
        .iter()
        .any(|i| i.player == Some(p.id) && i.title.contains("FFP") && i.date.days_until(today) < 28);
    if already {
        return;
    }
    let cname = p.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_default();
    let ask = super::market::asking_price_for(world, career, p, club);
    let who = head_name(world, career);
    let mut x = item(
        career,
        IntelKind::Contact,
        format!("FFP fire-sale alert: {} ({cname})", p.person.full_name()),
        format!(
            "{who}: \"{cname} are under heavy FFP pressure and need to raise cash quickly. {} could be available around {}.\"",
            p.person.full_name(),
            super::market::money(ask)
        ),
    );
    x.player = Some(p.id);
    x.club = p.club_id;
    x.from_name = who;
    push(career, x);
    recruit::learn(career, p.id, 10);
}

/// Warns the manager when one of his own key players has a release clause
/// sitting dangerously close to (or below) his current market value.
fn clause_alerts(world: &World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let who = head_name(world, career);
    let mut seniors: Vec<&Player> = world
        .squad(club)
        .filter(|p| p.squad == crate::model::SquadRole::Senior && p.loan.is_none())
        .collect();
    seniors.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    for p in seniors.into_iter().take(14) {
        let Some(clause) = p.contract.as_ref().and_then(|c| c.release_clause) else { continue };
        let worth = (p.value as f64 * career.market.inflation) as i64;
        if clause > (worth as f64 * 1.15) as i64 {
            continue;
        }
        let already = career
            .scouting
            .intel
            .iter()
            .any(|i| i.player == Some(p.id) && i.title.contains("Release clause warning") && i.date.days_until(today) < 60);
        if already {
            continue;
        }
        let mut x = item(
            career,
            IntelKind::Contact,
            format!("Release clause warning: {}", p.person.full_name()),
            format!(
                "{who}: \"{}'s {} release clause is dangerously close to his {} valuation. Bigger clubs could trigger it unless we negotiate a new deal.\"",
                p.person.full_name(),
                super::market::money(clause),
                super::market::money(worth)
            ),
        );
        x.player = Some(p.id);
        x.club = Some(club);
        x.from_name = who;
        push(career, x);
        break;
    }
}

fn outlet_name(world: &World, rng: &mut Rng) -> String {
    if world.media_outlets.is_empty() {
        return "The papers".into();
    }
    rng.pick(&world.media_outlets).name.clone()
}

/// A plausible decoy player to leak to the press in place of a real target.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DecoyCandidate {
    pub id: Id,
    pub name: String,
    pub position: crate::model::Position,
    pub age: u32,
    pub club: String,
    pub value: i64,
}

/// Lists up to 5 plausible decoy players (same position, similar value and age,
/// outside your squad and shortlist) to leak to the press to cool down `target`.
pub fn decoy_candidates(world: &World, career: &Career, target: Id) -> Vec<DecoyCandidate> {
    let Some(t_player) = world.player(target) else { return Vec::new() };
    let club = career.club_id;
    let t_age = world.age(&t_player.person) as i64;
    let t_val = t_player.value.max(100_000) as f64;
    let t_rep = t_player.club_id.and_then(|c| world.club(c)).map(|c| i32::from(c.reputation)).unwrap_or(50);
    let mut scored: Vec<(f64, Id, &Player)> = world
        .players
        .iter()
        .filter(|q| q.id != target && q.club_id.is_some() && q.club_id != Some(club))
        .filter(|q| !career.market.shortlist.contains(&q.id))
        .filter(|q| q.position == t_player.position || q.other_positions.contains(&t_player.position))
        .map(|q| {
            let pos_pen = if q.position == t_player.position { 0.0 } else { 1.5 };
            let q_val = q.value.max(100_000) as f64;
            let val_diff = (q_val.ln() - t_val.ln()).abs();
            let age_diff = (world.age(&q.person) as i64 - t_age).abs() as f64 / 6.0;
            let q_rep = q.club_id.and_then(|c| world.club(c)).map(|c| i32::from(c.reputation)).unwrap_or(50);
            let rep_diff = (q_rep - t_rep).abs() as f64 / 20.0;
            (pos_pen + val_diff * 2.0 + age_diff + rep_diff, q.id, q)
        })
        .collect();
    scored.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    scored
        .into_iter()
        .take(5)
        .map(|(_, _, q)| DecoyCandidate {
            id: q.id,
            name: q.person.full_name(),
            position: q.position,
            age: world.age(&q.person),
            club: q.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_default(),
            value: (q.value as f64 * career.market.inflation) as i64,
        })
        .collect()
}

/// Plants a press story about interest in `decoy_player` (or the best plausible
/// candidate when `None`) to draw press heat and rivals away from `target`.
/// Enforces a single active decoy, a cooldown, and a real backfire risk.
pub fn decoy(world: &World, career: &mut Career, target: Id, decoy_player: Option<Id>) -> Result<String, String> {
    super::can_act(career)?;
    let today = career.date;
    let club = career.club_id;
    let t_player = world.player(target).ok_or("unknown player")?.clone();
    if t_player.club_id == Some(club) {
        return Err("He already plays for you.".into());
    }
    if career.scouting.decoys.iter().any(|d| d.until >= today) {
        return Err("You already have a decoy story running in the press. Wait for it to fade.".into());
    }
    if let Some(cd) = career.scouting.decoy_cooldown_until {
        if cd > today {
            return Err(format!("The press are still wary after your last leak. Wait until {}.", crate::talk::day_text(cd)));
        }
    }
    let decoy_id = match decoy_player {
        Some(id) => id,
        None => decoy_candidates(world, career, target)
            .first()
            .map(|c| c.id)
            .ok_or("No plausible decoy player is available in his position.")?,
    };
    if decoy_id == target {
        return Err("Pick someone else as the decoy — leaking his own name raises his price.".into());
    }
    let d_player = world.player(decoy_id).ok_or("unknown decoy player")?.clone();
    let decoy_club = d_player.club_id.ok_or("Pick a decoy player at a club.")?;
    if decoy_club == club {
        return Err("You cannot use one of your own players as a decoy.".into());
    }

    let mut rng = Rng::new(career.seed ^ hash_str(&format!("decoy-{target}-{decoy_id}-{today}")));
    let outlet = outlet_name(world, &mut rng);
    let mine = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
    let target_name = t_player.person.full_name();
    let decoy_name = d_player.person.full_name();
    let until = today.add_days(t::DECOY_DAYS());
    career.scouting.decoy_cooldown_until = Some(until);

    let target_heat = career.scouting.heat.get(&target).filter(|h| h.1 >= today).map(|h| h.0).unwrap_or(0);
    // Backfire risk rises when the press is already onto your real target.
    let backfire_chance = (0.25 + 0.12 * f64::from(target_heat)).min(0.65);
    if rng.chance(backfire_chance) {
        let new_heat = (target_heat + 2).min(t::HEAT_MAX());
        let heat_until = today.add_days(t::HEAT_DAYS());
        career.scouting.heat.insert(target, (new_heat, heat_until));
        if let Some(list) = career.scouting.rivals.get_mut(&target) {
            for r in list.iter_mut() {
                r.weeks = r.weeks.saturating_add(1);
            }
        }
        if let Some(their) = t_player.club_id {
            if let Some(mgr) = world.club_staff(their).find(|s| s.role == crate::model::StaffRole::Manager) {
                crate::talk::relations::adjust(career, crate::talk::Who::Staff(mgr.id), crate::talk::Who::User, -4, -2, 0);
            }
            let text = format!("{outlet} report {mine} tried to plant a {decoy_name} smokescreen while actively pursuing {target_name}.");
            super::super::news::press(world, career, &outlet, &text, vec![club, their], vec![target, decoy_id]);
        }
        let mut x = item(
            career,
            IntelKind::Leak,
            format!("Decoy backfired on {target_name}"),
            format!(
                "{outlet} saw through the {decoy_name} rumour and exposed your real interest in {target_name}. His asking price is up about {}%.",
                (f64::from(new_heat) * t::HEAT_PRICE() * 100.0).round()
            ),
        );
        x.player = Some(target);
        x.club = t_player.club_id;
        x.from_name = outlet.clone();
        push(career, x);
        return Ok(format!(
            "It backfired! {outlet} saw straight through the {decoy_name} leak and linked you directly to {target_name}. His price has jumped."
        ));
    }

    let text = format!("{mine} are said to be leading the race for {decoy_name}.");
    super::super::news::press(world, career, &outlet, &text, vec![club, decoy_club], vec![decoy_id]);
    career.scouting.decoys.push(super::Decoy { target, decoy: decoy_id, until });
    // Press heat lands on the decoy player, NOT the real target.
    let decoy_heat = career.scouting.heat.get(&decoy_id).filter(|h| h.1 >= today).map(|h| h.0).unwrap_or(0);
    career.scouting.heat.insert(decoy_id, ((decoy_heat + 1).min(t::HEAT_MAX()), until));
    // Cool existing press heat on the real target by 1 level.
    if target_heat > 1 {
        if let Some(h) = career.scouting.heat.get_mut(&target) {
            h.0 = target_heat - 1;
        }
    } else if target_heat == 1 {
        career.scouting.heat.remove(&target);
    }
    // Only rivals watching `target` are distracted, not the entire shortlist.
    if let Some(list) = career.scouting.rivals.get_mut(&target) {
        for r in list.iter_mut() {
            r.weeks = r.weeks.saturating_sub(2);
        }
    }
    let mut x = item(
        career,
        IntelKind::Decoy,
        format!("Decoy story: {decoy_name}"),
        format!("{outlet} ran it. For the next month the press and rival scouts watching {target_name} should look at {decoy_name} instead."),
    );
    x.player = Some(target);
    x.from_name = outlet.clone();
    push(career, x);
    Ok(format!(
        "The story is out: {outlet} say you are chasing {decoy_name}. Press and rivals on {target_name} should cool off for {} days.",
        t::DECOY_DAYS()
    ))
}

fn rivals(world: &mut World, career: &mut Career, rng: &mut Rng) {
    let club = career.club_id;
    let today = career.date;
    let window = super::super::market::window_closes(today).is_some();
    let targets: Vec<Id> = career.market.shortlist.clone();
    for id in targets {
        let Some(p) = world.player(id).cloned() else { continue };
        if p.club_id == Some(club) {
            continue;
        }
        let decoy_on = career.scouting.decoys.iter().any(|d| d.target == id && d.until >= today);
        // Rivals already on him keep watching; a target-scoped decoy lowers (not freezes) bid odds.
        let mut bid_by = None;
        if let Some(list) = career.scouting.rivals.get_mut(&id) {
            for r in list.iter_mut() {
                r.weeks = r.weeks.saturating_add(1);
                if window && !r.bid && r.weeks >= t::RIVAL_WEEKS() && bid_by.is_none() && (!decoy_on || rng.chance(0.35)) {
                    r.bid = true;
                    bid_by = Some(r.club);
                }
            }
        }
        if let Some(rc) = bid_by {
            if super::super::market::ai_bid(world, career, rc, id).is_ok() {
                let rname = world.club(rc).map(|c| c.name.clone()).unwrap_or_default();
                let mut x = item(
                    career,
                    IntelKind::Rival,
                    format!("{rname} have bid for {}", p.person.full_name()),
                    format!("{rname} had scouts on him for weeks and have now made an offer. Move fast if you want him."),
                );
                x.player = Some(id);
                x.club = Some(rc);
                push(career, x);
            }
            continue;
        }
        if !rng.chance(t::RIVAL() * if decoy_on { 0.3 } else { 1.0 }) {
            continue;
        }
        let rep = p.club_id.and_then(|c| world.club(c)).map(|c| c.reputation).unwrap_or(30);
        let already: Vec<Id> = career.scouting.rivals.get(&id).map(|l| l.iter().map(|r| r.club).collect()).unwrap_or_default();
        let mut pool: Vec<&crate::model::Club> = world
            .clubs
            .iter()
            .filter(|c| c.id != club && Some(c.id) != p.club_id && c.reputation + 10 >= rep && !already.contains(&c.id))
            .filter(|c| c.finances.transfer_budget as f64 >= p.value as f64 * 0.6)
            .collect();
        if pool.is_empty() {
            continue;
        }
        rng.shuffle(&mut pool);
        let rc = pool[0].id;
        let rname = pool[0].name.clone();
        career.scouting.rivals.entry(id).or_default().push(Rival { club: rc, since: career.date, weeks: 0, bid: false });
        let who = head_name(world, career);
        let mut x = item(
            career,
            IntelKind::Rival,
            format!("{rname} are watching {}", p.person.full_name()),
            format!("{who}: \"Their scouts were at his last two games. If we want him, we shouldn't wait too long.\""),
        );
        x.player = Some(id);
        x.club = Some(rc);
        x.from_name = who;
        push(career, x);
    }
}

fn kickfeed_clues(world: &World, career: &mut Career, rng: &mut Rng) {
    use super::super::kickfeed::{Author, Draft, PostKind, Tone};
    let club = career.club_id;
    let targets: Vec<Id> = career.market.shortlist.clone();
    for id in targets {
        if !rng.chance(t::KICKFEED_CLUE()) {
            continue;
        }
        let Some(p) = world.player(id).cloned() else { continue };
        let Some(their) = p.club_id.filter(|c| *c != club) else { continue };
        let theirs = world.club(their).map(|c| c.reputation).unwrap_or(50);
        let mine = world.club(club).map(|c| c.reputation).unwrap_or(50);
        let unhappy = career.talk.mood(id) <= -15 || super::super::market::role_at(world, their, &p) >= super::super::market::Role::Backup;
        let ambitious = p.hidden.personality.ambition >= 65 && mine > theirs;
        let name = p.person.full_name();
        if unhappy {
            let text = [
                "Not where I want to be right now. Time will tell.",
                "Hard to stay quiet sometimes. Just want to play.",
                "Some decisions I will never understand.",
            ][rng.range_u32(0, 2) as usize];
            super::super::kickfeed::publish(
                world,
                career,
                Draft::new(Author::Player(id), PostKind::Cryptic, Tone::Cryptic, text, 4).topic("unsettled at his club"),
            );
            let mut x = item(
                career,
                IntelKind::Kickfeed,
                format!("{name} sounds unsettled"),
                format!("He posted: \"{text}\" Not happy at his club, by the look of it: he could be easier to prise away."),
            );
            x.player = Some(id);
            push(career, x);
        } else if ambitious {
            // He likes the club's latest post.
            let post = career.kickfeed.posts.iter_mut().rev().find(|x| x.by == Author::Club(club));
            let liked = match post {
                Some(post) if !post.likes.contains(&Author::Player(id)) => {
                    post.likes.push(Author::Player(id));
                    true
                }
                _ => false,
            };
            if liked {
                let mut x = item(
                    career,
                    IntelKind::Kickfeed,
                    format!("{name} liked your club's post"),
                    "He liked the club's latest post on Kickfeed. Players don't do that by accident: he may be open to a move.".into(),
                );
                x.player = Some(id);
                push(career, x);
            }
        }
    }
}

fn stories(world: &World, career: &mut Career, rng: &mut Rng) {
    let club = career.club_id;
    let lvl_now = level(world, career);
    let today = career.date;
    let jobs: Vec<(u32, Id, super::recruit::Focus)> = career.recruit.assignments.iter().map(|a| (a.id, a.scout_id, a.focus.clone())).collect();
    for (aid, sid, focus) in jobs {
        if !rng.chance(t::STORY()) || career.scouting.stuck.contains_key(&sid) {
            continue;
        }
        let Some(s) = world.staff.iter().find(|s| s.id == sid) else { continue };
        let name = s.person.full_name();
        let roll = rng.range_u32(0, 2);
        let text = if roll == 0 {
            // Stuck: weather, a strike, a missed flight.
            let why = ["a rail strike", "fog grounding every flight", "a cancelled match", "a stolen hire car"][rng.range_u32(0, 3) as usize];
            career.scouting.stuck.insert(sid, today.add_days(deep::STUCK_DAYS()));
            format!("{name} is stuck after {why}. He loses a week on the road.")
        } else {
            // A chance find: someone in the area outside the brief.
            let mut pool: Vec<&Player> = world
                .players
                .iter()
                .filter(|p| p.club_id != Some(club) && super::super::recruit::in_focus(world, &focus, p) && level_ok(world, lvl_now, p))
                .filter(|p| recruit::knowledge(world, career, p) < 40)
                .collect();
            if pool.is_empty() {
                continue;
            }
            rng.shuffle(&mut pool);
            let p = pool[0].clone();
            recruit::learn(career, p.id, 35);
            opinion::form(world, career, Some(sid), &p, true, &[Tag::ChanceFind]);
            recruit::put_report(career, p.id, Some((sid, name.clone())), Some(aid));
            format!(
                "Watching someone else, {name} spotted {} ({}, {}). He's filed a report.",
                p.person.full_name(),
                crate::talk::position_word(p.position),
                world.age(&p.person)
            )
        };
        career.scouting.stories.push(Story { date: today, scout: sid, text: text.clone() });
        if career.scouting.stories.len() > 40 {
            career.scouting.stories.remove(0);
        }
        let mut x = item(career, IntelKind::Story, format!("On the road with {name}"), text);
        x.from = Some(sid);
        x.from_name = name;
        push(career, x);
    }
}

fn poach(world: &World, career: &mut Career, rng: &mut Rng) {
    let club = career.club_id;
    let scouts: Vec<&crate::model::Staff> = world.club_staff(club).filter(|s| people::is_scout(s) && s.attributes.judging_ability >= 60).collect();
    for s in scouts {
        if !rng.chance(t::POACH()) || career.scouting.intel.iter().any(|i| i.open && i.kind == IntelKind::Poach && i.from == Some(s.id)) {
            continue;
        }
        let rep = world.club(club).map(|c| c.reputation).unwrap_or(50);
        let bigger: Vec<&crate::model::Club> = world.clubs.iter().filter(|c| c.reputation > rep).collect();
        if bigger.is_empty() {
            continue;
        }
        let rc = *rng.pick(&bigger);
        let wage = s.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(500);
        let ask = ((wage as f64 * 1.25 / 50.0).round() as i64 * 50).max(wage + 100);
        let mut x = item(
            career,
            IntelKind::Poach,
            format!("{} want {}", rc.name, s.person.full_name()),
            format!(
                "{} have offered {} a job. He'd stay for {} a week (now {}).",
                rc.name,
                s.person.full_name(),
                super::market::money(ask),
                super::market::money(wage)
            ),
        );
        x.from = Some(s.id);
        x.from_name = s.person.full_name();
        x.club = Some(rc.id);
        x.price = ask;
        x.open = true;
        push(career, x);
    }
}

/// The player answers an open intel item: "yes" (pay, keep, look) or "no".
pub fn answer(world: &mut World, career: &mut Career, id: u32, yes: bool) -> Result<String, String> {
    super::can_act(career)?;
    let x = career.scouting.intel.iter().find(|i| i.id == id).cloned().ok_or("no such item")?;
    if !x.open {
        return Err("That has already been dealt with.".into());
    }
    let text = match (x.kind, yes) {
        (IntelKind::AgentOffer, true) => {
            let p = world.player(x.player.ok_or("no player")?).ok_or("unknown player")?.clone();
            if !career.market.shortlist.contains(&p.id) {
                career.market.shortlist.push(p.id);
            }
            super::work::second_look(world, career, p.id).unwrap_or_else(|_| format!("{} is on the shortlist.", p.person.full_name()))
        }
        (IntelKind::AgentOffer, false) => {
            if let Some(pid) = x.player {
                if !career.scouting.ignored.contains(&pid) {
                    career.scouting.ignored.push(pid);
                }
            }
            "You thanked the agent and passed.".into()
        }
        (IntelKind::Tip, true) => {
            network::afford(career, x.price, "The tip")?;
            network::spend(world, career, "Tips", x.price);
            let p = world.player(x.player.ok_or("no player")?).ok_or("unknown player")?.clone();
            recruit::learn(career, p.id, 30);
            let o = opinion::form(world, career, None, &p, false, &[Tag::Tip]);
            recruit::put_report(career, p.id, None, None);
            format!(
                "You paid {} for the name: {} ({}, {}). Get a scout on him before you trust it: the early view is {} now, {} later.",
                super::market::money(x.price),
                p.person.full_name(),
                crate::talk::position_word(p.position),
                world.age(&p.person),
                super::work::stars_text(o.now),
                super::work::stars_text(o.later)
            )
        }
        (IntelKind::Tip, false) => "You told him to take his tip elsewhere.".into(),
        (IntelKind::Poach, true) => {
            let sid = x.from.ok_or("no scout")?;
            let current_wage = {
                let s = world.staff.iter().find(|s| s.id == sid).ok_or("unknown scout")?;
                if s.club_id != Some(career.club_id) {
                    return Err("He no longer works for the club.".into());
                }
                s.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0)
            };
            let extra = x.price.saturating_sub(current_wage);
            let room = super::market::wage_room(world, career.club_id);
            if extra > room {
                return Err(format!(
                    "That raise would break the wage budget: only {} a week is free.",
                    super::market::money(room.max(0))
                ));
            }
            if let Some(s) = world.staff.iter_mut().find(|s| s.id == sid) {
                if let Some(c) = s.contract.as_mut() {
                    c.wage_weekly = x.price;
                }
            }
            format!("{} stays on {} a week.", x.from_name, super::market::money(x.price))
        }
        (IntelKind::Poach, false) => {
            let sid = x.from.ok_or("no scout")?;
            let to = x.club.ok_or("no club")?;
            let expires = super::super::recruit::staff_contract_end(career.date, 2);
            if let Some(s) = world.staff.iter_mut().find(|s| s.id == sid && s.club_id == Some(career.club_id)) {
                s.club_id = Some(to);
                s.contract = Some(crate::model::Contract {
                    wage_weekly: x.price,
                    expires,
                    squad_number: None,
                    release_clause: None,
                    terms: Default::default(),
                });
            }
            super::super::staffing::on_staff_departed(world, career, sid);
            format!("{} has left to join {}.", x.from_name, world.club(to).map(|c| c.name.clone()).unwrap_or_default())
        }
        _ => return Err("Nothing to answer.".into()),
    };
    if let Some(i) = career.scouting.intel.iter_mut().find(|i| i.id == id) {
        i.open = false;
        i.outcome = text.clone();
    }
    Ok(text)
}

pub fn mark_seen(career: &mut Career) {
    for i in career.scouting.intel.iter_mut() {
        i.seen = true;
    }
}
