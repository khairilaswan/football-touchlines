//! Captaincy: the club captain, vice-captain and third captain, who leads
//! the set pieces, and what the captain does for the manager.
//!
//! The captain is the one picked on the tactics screen (`takers.captain`), so
//! there is one armband in the game. Picking someone matters: the new captain
//! is proud, a captain who loses the armband remembers it, and both count in
//! the dressing-room hierarchy. Every Monday a good captain who is happy
//! settles unhappy team-mates; an unhappy captain drags the mood down. The
//! manager can ask the captain to pass a message on to the squad once a week,
//! and how well it lands depends on the captain's leadership and how much he
//! trusts the manager.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::dynamics::{self, Tier};
use crate::career::news;
use crate::career::pages::{self, act, arg_id, arg_str, cell, fact, facts, note, pcell, row, select, tab, table, toned, Block, Page};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, Player, SquadRole, World};
use crate::talk::{self, memory, relations, Who};

const LOG_KEPT: usize = 30;

/// Leadership group persisted for an AI-controlled club.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiCaptaincy {
    pub captain: Option<Id>,
    pub vice: Option<Id>,
    pub third: Option<Id>,
    pub since: Option<Date>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Captaincy {
    pub club_id: Id,
    pub vice: Option<Id>,
    pub third: Option<Id>,
    /// When the current captain was given the armband by the player.
    pub since: Option<Date>,
    /// Appointments and what the captain did, newest last.
    pub log: Vec<(Date, String)>,
    /// The last day the captain passed a message on.
    pub relayed: Option<Date>,
    /// Leadership groups tracked for AI-controlled clubs across the world.
    pub ai_clubs: BTreeMap<Id, AiCaptaincy>,
}

fn active_user_club(career: &Career) -> Option<Id> {
    if career.seat.at_club() && !career.sacked {
        Some(career.club_id)
    } else {
        None
    }
}

fn archive_user_to_ai(career: &mut Career) {
    let old = if career.extra.captaincy.club_id != 0 {
        career.extra.captaincy.club_id
    } else {
        career.club_id
    };
    if old == 0 {
        return;
    }
    let cap = career.clubs.get(&old).and_then(|c| c.tactic.takers.captain);
    let vice = career.extra.captaincy.vice.take();
    let third = career.extra.captaincy.third.take();
    let since = career.extra.captaincy.since.take();
    if cap.is_some() || vice.is_some() || third.is_some() {
        career.extra.captaincy.ai_clubs.insert(old, AiCaptaincy { captain: cap, vice, third, since });
    }
    career.extra.captaincy.relayed = None;
    career.extra.captaincy.club_id = 0;
}

/// Switches captaincy tracking to `career.club_id`, archiving the departed
/// club's leadership group into `ai_clubs` and promoting the newly joined
/// club's existing leadership group.
pub fn reset_club(career: &mut Career) {
    let new_club = career.club_id;
    let old_club = career.extra.captaincy.club_id;
    let mut ai_clubs = std::mem::take(&mut career.extra.captaincy.ai_clubs);
    let old_vice = career.extra.captaincy.vice.take();
    let old_third = career.extra.captaincy.third.take();
    let old_since = career.extra.captaincy.since.take();

    let (vice, third, since) = if old_club == new_club && (old_vice.is_some() || old_third.is_some() || old_since.is_some()) {
        (old_vice, old_third, old_since)
    } else {
        if old_club != 0 {
            let old_cap = career.clubs.get(&old_club).and_then(|c| c.tactic.takers.captain);
            if old_cap.is_some() || old_vice.is_some() || old_third.is_some() {
                ai_clubs.insert(old_club, AiCaptaincy { captain: old_cap, vice: old_vice, third: old_third, since: old_since });
            }
        }
        if let Some(promoted) = ai_clubs.remove(&new_club) {
            if let Some(cap) = promoted.captain {
                if let Some(cs) = career.clubs.get_mut(&new_club) {
                    cs.tactic.takers.captain = Some(cap);
                }
            }
            (promoted.vice, promoted.third, promoted.since)
        } else {
            (None, None, None)
        }
    };

    career.extra.captaincy = Captaincy {
        club_id: new_club,
        vice,
        third,
        since,
        log: Vec::new(),
        relayed: None,
        ai_clubs,
    };
}

/// The three captains for any club (user or AI), only while still at the club.
pub fn leaders_of(world: &World, career: &Career, club: Id) -> (Option<Id>, Option<Id>, Option<Id>) {
    let ours = |id: &Id| world.player(*id).is_some_and(|p| p.club_id == Some(club));
    if active_user_club(career) == Some(club) {
        let cap = dynamics::captain(world, career);
        let c = &career.extra.captaincy;
        let vice = c.vice.filter(ours).filter(|v| Some(*v) != cap);
        let third = c.third.filter(ours).filter(|t| Some(*t) != cap && Some(*t) != vice);
        return (cap, vice, third);
    }
    let cap = dynamics::captain_of(world, career, club);
    if let Some(ai) = career.extra.captaincy.ai_clubs.get(&club) {
        let cap = ai.captain.filter(ours).or(cap);
        let vice = ai.vice.filter(ours).filter(|v| Some(*v) != cap);
        let third = ai.third.filter(ours).filter(|t| Some(*t) != cap && Some(*t) != vice);
        (cap, vice, third)
    } else {
        (cap, None, None)
    }
}

/// The three captains, the vice and third only while still at the club.
pub fn leaders(world: &World, career: &Career) -> (Option<Id>, Option<Id>, Option<Id>) {
    leaders_of(world, career, career.club_id)
}

pub fn is_vice(world: &World, career: &Career, id: Id) -> bool {
    leaders(world, career).1 == Some(id)
}

/// How well suited a player is to the armband at `club`, 0 to 100.
pub fn suitability_at(world: &World, career: &Career, club: Id, id: Id) -> u8 {
    let Some(p) = world.player(id) else { return 0 };
    let age = world.age(&p.person) as f64;
    let lead = f64::from(p.attributes.leadership);
    let pro = f64::from(p.hidden.personality.professionalism);
    let tenure = dynamics::tenure_years_at(career, club, id).min(6.0);
    let s = 0.5 * lead + 0.2 * pro + 2.0 * (age - 20.0).clamp(0.0, 10.0) + 2.5 * tenure;
    s.clamp(0.0, 100.0).round() as u8
}

/// How well suited a player is to the armband, 0 to 100.
pub fn suitability(world: &World, career: &Career, id: Id) -> u8 {
    suitability_at(world, career, career.club_id, id)
}

fn stars(v: u8) -> &'static str {
    match v {
        0..=34 => "★",
        35..=49 => "★★",
        50..=64 => "★★★",
        65..=79 => "★★★★",
        _ => "★★★★★",
    }
}

fn can_choose(career: &Career) -> bool {
    career.seat.manager && !career.sacked
}

fn log(career: &mut Career, text: String) {
    let d = career.date;
    let l = &mut career.extra.captaincy.log;
    l.push((d, text));
    if l.len() > LOG_KEPT {
        l.remove(0);
    }
}

fn first(world: &World, id: Id) -> String {
    world.player(id).map(|p| p.person.first_name.clone()).unwrap_or_default()
}

/// Gives a player one of the three armbands.
pub fn appoint(world: &World, career: &mut Career, id: Id, which: &str) -> Result<String, String> {
    if !can_choose(career) {
        return Err("The manager picks the captains.".into());
    }
    let p = world.player(id).filter(|p| p.club_id == Some(career.club_id)).ok_or("He is not one of your players.")?;
    if p.squad == SquadRole::Youth {
        return Err("Academy players cannot captain the first team.".into());
    }
    let name = p.person.full_name();
    let (cap, vice, third) = leaders(world, career);
    let club = career.club_id;
    career.extra.captaincy.club_id = club;
    let me = Who::Player(id);
    match which {
        "captain" => {
            if cap == Some(id) && career.clubs.get(&club).is_some_and(|c| c.tactic.takers.captain == Some(id)) {
                return Err(format!("{name} is already the captain."));
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.tactic.takers.captain = Some(id);
            }
            if vice == Some(id) {
                career.extra.captaincy.vice = None;
            }
            if third == Some(id) {
                career.extra.captaincy.third = None;
            }
            career.extra.captaincy.since = Some(career.date);
            career.talk.shift_mood(id, 8);
            relations::adjust(career, me, Who::User, 4, 3, 0);
            memory::remember(career, me, memory::Kind::Praise, &[Who::User], "Made club captain", 3, 8);
            let mut text = format!("{name} is the new club captain.");
            if let Some(old) = cap.filter(|o| *o != id) {
                let ego = world.player(old).map(|o| i32::from(o.hidden.personality.ambition)).unwrap_or(50);
                career.talk.shift_mood(old, -(6 + ego / 15));
                relations::adjust(career, Who::Player(old), Who::User, -5, -2, 0);
                memory::remember(career, Who::Player(old), memory::Kind::Criticism, &[Who::User, me], "Lost the captaincy", -3, 8);
                text.push_str(&format!(" {} has lost the armband and will not forget it.", talk::name(world, career, Who::Player(old))));
            }
            log(career, text.clone());
            Ok(text)
        }
        "vice" | "third" => {
            if cap == Some(id) {
                return Err(format!("{name} is the captain."));
            }
            let (now, other) = if which == "vice" { (vice, third) } else { (third, vice) };
            if now == Some(id) {
                return Err(format!("{name} already has that role."));
            }
            if other == Some(id) {
                if which == "vice" {
                    career.extra.captaincy.third = None;
                } else {
                    career.extra.captaincy.vice = None;
                }
            }
            if which == "vice" {
                career.extra.captaincy.vice = Some(id);
            } else {
                career.extra.captaincy.third = Some(id);
            }
            let bump = if which == "vice" { 4 } else { 2 };
            career.talk.shift_mood(id, bump);
            relations::adjust(career, me, Who::User, 2, 1, 0);
            let title = if which == "vice" { "vice-captain" } else { "third captain" };
            memory::remember(career, me, memory::Kind::Praise, &[Who::User], &format!("Made {title}"), 2, 6);
            let mut text = format!("{name} is the {title}.");
            if let Some(old) = now {
                career.talk.shift_mood(old, -bump);
                memory::remember(career, Who::Player(old), memory::Kind::Criticism, &[Who::User], &format!("Replaced as {title}"), -2, 5);
                text.push_str(&format!(" {} steps aside.", talk::name(world, career, Who::Player(old))));
            }
            log(career, text.clone());
            Ok(text)
        }
        _ => Err("No such role.".into()),
    }
}

/// The messages the captain can pass on, with what they are for.
pub const MESSAGES: [(&str, &str, &str); 4] = [
    ("standards", "Keep standards high in training", "Lifts the professionals, irritates the ones who are coasting."),
    ("calm", "Stay calm, results will come", "Settles a nervous dressing room after a bad run."),
    ("together", "Look after each other and the new lads", "Helps players who are low or new to the club."),
    ("hungry", "Nobody's place is safe", "Fires up the squad players; the regulars may bristle."),
];

/// The captain passes a message on to the squad. Once a week.
pub fn relay(world: &World, career: &mut Career, key: &str) -> Result<String, String> {
    if !can_choose(career) {
        return Err("Only the manager briefs the captain.".into());
    }
    let (cap, _, _) = leaders(world, career);
    let cap = cap.ok_or("There is no captain to pass the message on.")?;
    if career.extra.captaincy.relayed.is_some_and(|d| d.days_until(career.date) < 7) {
        return Err("The captain passed a message on this week already. Give it a few days.".into());
    }
    let (_, label, _) = MESSAGES.iter().find(|m| m.0 == key).ok_or("No such message.")?;
    let p = world.player(cap).ok_or("no captain")?;
    let lead = i32::from(p.attributes.leadership);
    let rel = relations::get(world, career, Who::Player(cap), Who::User);
    let mood = i32::from(career.talk.mood(cap));
    // How well it lands: leadership, trust in the manager, and whether he believes it.
    let reach = lead / 20 + i32::from(rel.trust) / 25 + mood / 30;
    let squad: Vec<(Id, i8, u8, u8, bool)> = world
        .squad(career.club_id)
        .filter(|x| x.squad == SquadRole::Senior && x.id != cap)
        .map(|x| {
            let new = dynamics::tenure_years(career, x.id) < 0.5;
            (x.id, career.talk.mood(x.id), x.hidden.personality.professionalism, x.ability, new)
        })
        .collect();
    let regular = |id: Id| {
        world.player(id).is_some_and(|x| {
            matches!(crate::career::market::role_at(world, career.club_id, x), crate::career::market::Role::Star | crate::career::market::Role::Key | crate::career::market::Role::Regular)
        })
    };
    let mut up = 0;
    let mut down = 0;
    for (id, m, pro, _, new) in squad {
        let d = match key {
            "standards" => {
                if pro >= 60 {
                    1 + reach / 3
                } else if pro < 35 {
                    -1
                } else {
                    0
                }
            }
            "calm" => {
                if m < -10 {
                    1 + reach / 2
                } else {
                    0
                }
            }
            "together" => {
                if m < 0 || new {
                    1 + reach / 3
                } else {
                    0
                }
            }
            _ => {
                if regular(id) {
                    -1
                } else {
                    1 + reach / 3
                }
            }
        }
        .clamp(-3, 4);
        if reach < 0 && d > 0 {
            continue;
        }
        if d != 0 {
            career.talk.shift_mood(id, d);
            if d > 0 {
                up += 1;
            } else {
                down += 1;
            }
        }
    }
    career.extra.captaincy.relayed = Some(career.date);
    relations::adjust(career, Who::Player(cap), Who::User, 1, 1, 0);
    let cname = p.person.full_name();
    let how = if reach >= 4 {
        "The squad listened."
    } else if reach >= 1 {
        "Most of them took it on board."
    } else {
        "It did not carry much weight coming from him."
    };
    let text =
        format!("{cname} passed on \"{label}\". {how} {up} players were lifted{}.", if down > 0 { format!(", {down} did not like it") } else { String::new() });
    log(career, text.clone());
    Ok(text)
}

fn ranked_candidates(world: &World, career: &Career, club: Id, seniors: &[&Player]) -> Vec<(u8, Id)> {
    let mut pool: Vec<(u8, Id)> = seniors
        .iter()
        .filter(|p| p.loan.is_none())
        .map(|p| (suitability_at(world, career, club, p.id), p.id))
        .collect();
    if pool.len() < 3 {
        pool = seniors.iter().map(|p| (suitability_at(world, career, club, p.id), p.id)).collect();
    }
    pool.sort_by_key(|&(s, id)| (std::cmp::Reverse(s), id));
    pool
}

/// Ensures an AI club has its captain, vice-captain, and third captain seeded
/// and synced onto `career.clubs[club].tactic.takers.captain`.
pub fn ensure_ai_club(world: &World, career: &mut Career, club: Id) {
    if active_user_club(career) == Some(club) {
        return;
    }
    let seniors: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    if seniors.is_empty() {
        return;
    }
    let existing = career.extra.captaincy.ai_clubs.get(&club).cloned();
    if existing.as_ref().is_some_and(|e| e.captain.is_some_and(|id| seniors.iter().any(|p| p.id == id))) {
        return;
    }
    let ranked = ranked_candidates(world, career, club, &seniors);
    let cap = ranked.first().map(|x| x.1);
    let vice = ranked.get(1).map(|x| x.1);
    let third = ranked.get(2).map(|x| x.1);
    career.extra.captaincy.ai_clubs.insert(club, AiCaptaincy { captain: cap, vice, third, since: None });
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.tactic.takers.captain = cap;
    }
}

fn tick_ai_captaincy(world: &World, career: &mut Career) {
    let today = career.date;
    let user = active_user_club(career);
    let user_comp = world.club(career.club_id).map(|c| c.competition_id);

    // Single-pass senior squad index for all AI clubs.
    let mut seniors_by_club: BTreeMap<Id, Vec<&Player>> = BTreeMap::new();
    for p in &world.players {
        if p.squad != SquadRole::Senior {
            continue;
        }
        let Some(c) = p.club_id else { continue };
        if Some(c) == user {
            continue;
        }
        seniors_by_club.entry(c).or_default().push(p);
    }

    let club_ids: Vec<Id> = world.clubs.iter().map(|c| c.id).filter(|&id| Some(id) != user).collect();
    let mut news_posted = 0usize;

    for club in club_ids {
        let Some(seniors) = seniors_by_club.get(&club) else { continue };
        if seniors.is_empty() {
            continue;
        }
        let in_squad = |id: Id| seniors.iter().any(|p| p.id == id);
        let prev = career.extra.captaincy.ai_clubs.get(&club).cloned();
        let seeded_before = prev.is_some();
        let mut entry = prev.unwrap_or_default();

        let prev_cap = entry.captain;
        if entry.captain.is_some_and(|id| !in_squad(id)) {
            entry.captain = None;
        }
        if entry.vice.is_some_and(|id| !in_squad(id) || Some(id) == entry.captain) {
            entry.vice = None;
        }
        if entry.third.is_some_and(|id| !in_squad(id) || Some(id) == entry.captain || Some(id) == entry.vice) {
            entry.third = None;
        }

        let ranked = ranked_candidates(world, career, club, seniors);

        // 1. Seed initial leadership group, or handle captain departure succession.
        if entry.captain.is_none() {
            let next_cap = entry.vice.or_else(|| ranked.first().map(|x| x.1));
            entry.captain = next_cap;
            if entry.vice == next_cap {
                entry.vice = entry.third.take();
            }
            if seeded_before && prev_cap.is_some() {
                if let Some(new_cap) = next_cap {
                    entry.since = Some(today);
                    career.talk.shift_mood(new_cap, 8);
                    if news_posted < 2 {
                        if let Some(c) = world.club(club) {
                            let same_league = Some(c.competition_id) == user_comp;
                            if same_league || c.tier == 1 {
                                let pname = world.player(new_cap).map(|p| p.person.full_name()).unwrap_or_default();
                                let cname = c.name.clone();
                                news::statement(
                                    career,
                                    news::Category::Club,
                                    club,
                                    format!("{pname} named {cname} captain"),
                                    format!("{cname} have handed the captain's armband to {pname}."),
                                    if same_league { 3 } else { 2 },
                                );
                                news_posted += 1;
                            }
                        }
                    }
                }
            }
        } else if let Some(cur_cap) = entry.captain {
            // 2. Strip armband if the captain is openly revolting and a steady replacement is ready.
            let settled = entry.since.is_none_or(|d| d.days_until(today) >= 60);
            if settled && career.talk.mood(cur_cap) <= -40 {
                let replacement = entry
                    .vice
                    .filter(|&v| career.talk.mood(v) >= 0 && suitability_at(world, career, club, v) >= 45)
                    .or_else(|| {
                        ranked
                            .iter()
                            .find(|&&(s, id)| id != cur_cap && s >= 45 && career.talk.mood(id) >= 0)
                            .map(|&(_, id)| id)
                    });
                if let Some(new_cap) = replacement {
                    let ego = world.player(cur_cap).map(|p| i32::from(p.hidden.personality.ambition)).unwrap_or(50);
                    career.talk.shift_mood(cur_cap, -(6 + ego / 15));
                    career.talk.shift_mood(new_cap, 8);
                    entry.captain = Some(new_cap);
                    if entry.vice == Some(new_cap) {
                        entry.vice = entry.third.take();
                    }
                    if entry.third == Some(new_cap) {
                        entry.third = None;
                    }
                    entry.since = Some(today);
                    if news_posted < 2 {
                        if let Some(c) = world.club(club) {
                            let same_league = Some(c.competition_id) == user_comp;
                            if same_league || c.tier == 1 {
                                let old_name = world.player(cur_cap).map(|p| p.person.full_name()).unwrap_or_default();
                                let new_name = world.player(new_cap).map(|p| p.person.full_name()).unwrap_or_default();
                                let cname = c.name.clone();
                                news::statement(
                                    career,
                                    news::Category::Club,
                                    club,
                                    format!("{cname} strip {old_name} of captaincy"),
                                    format!("{cname} have taken the armband off {old_name} and named {new_name} as club captain."),
                                    if same_league { 3 } else { 2 },
                                );
                                news_posted += 1;
                            }
                        }
                    }
                }
            }
        }

        // Fill vacant vice / third captain slots.
        if entry.vice.is_none() {
            entry.vice = ranked.iter().map(|&(_, id)| id).find(|&id| Some(id) != entry.captain && Some(id) != entry.third);
        }
        if entry.third.is_none() {
            entry.third = ranked.iter().map(|&(_, id)| id).find(|&id| Some(id) != entry.captain && Some(id) != entry.vice);
        }

        let cap = entry.captain;
        let vice = entry.vice;
        career.extra.captaincy.ai_clubs.insert(club, entry);
        if let Some(cs) = career.clubs.get_mut(&club) {
            cs.tactic.takers.captain = cap;
        }

        // 3. Monday dressing-room leadership effect (same rules as the user club).
        let Some(cap_id) = cap else { continue };
        let Some(cap_player) = seniors.iter().find(|p| p.id == cap_id).copied() else { continue };
        let lead = i32::from(cap_player.attributes.leadership);
        let mood = i32::from(career.talk.mood(cap_id));
        let mates: Vec<(Id, i8)> = seniors.iter().filter(|x| x.id != cap_id).map(|x| (x.id, career.talk.mood(x.id))).collect();
        if mood >= 0 && lead >= 55 {
            let step = if lead >= 75 { 2 } else { 1 };
            for (id, m) in &mates {
                if *m <= -25 {
                    career.talk.shift_mood(*id, step);
                }
            }
        } else if mood <= -30 {
            for (id, m) in &mates {
                if *m > 0 {
                    career.talk.shift_mood(*id, -1);
                }
            }
            let steady_vice = vice
                .and_then(|v| seniors.iter().find(|p| p.id == v).copied())
                .is_some_and(|v| v.attributes.leadership >= 60 && career.talk.mood(v.id) >= 0);
            if steady_vice {
                for (id, m) in &mates {
                    if *m < -20 {
                        career.talk.shift_mood(*id, 1);
                    }
                }
            }
        }
    }
}

/// Every Monday: what the captain does in the dressing room on his own (user club and AI clubs).
pub fn daily(world: &World, career: &mut Career) {
    if career.date.weekday() != 0 {
        return;
    }
    if active_user_club(career).is_some() && career.seat.person.is_none() {
        career.extra.captaincy.club_id = career.club_id;
        let (cap, vice, _) = leaders(world, career);
        if let Some((cap, p)) = cap.and_then(|c| world.player(c).map(|p| (c, p))) {
            let lead = i32::from(p.attributes.leadership);
            let mood = i32::from(career.talk.mood(cap));
            let squad: Vec<(Id, i8)> =
                world.squad(career.club_id).filter(|x| x.squad == SquadRole::Senior && x.id != cap).map(|x| (x.id, career.talk.mood(x.id))).collect();
            let name = p.person.full_name();
            if mood >= 0 && lead >= 55 {
                // A good, happy captain settles the unhappy ones.
                let low: Vec<Id> = squad.iter().filter(|(_, m)| *m <= -25).map(|(i, _)| *i).collect();
                if !low.is_empty() {
                    let step = if lead >= 75 { 2 } else { 1 };
                    for id in &low {
                        career.talk.shift_mood(*id, step);
                    }
                    let names: Vec<String> = low.iter().take(3).map(|i| talk::name(world, career, Who::Player(*i))).collect();
                    log(career, format!("{name} had a quiet word with {} to keep the dressing room steady.", names.join(", ")));
                }
            } else if mood <= -30 {
                // An unhappy captain's mood spreads.
                for (id, m) in &squad {
                    if *m > 0 {
                        career.talk.shift_mood(*id, -1);
                    }
                }
                let extra = vice.and_then(|v| world.player(v)).filter(|v| v.attributes.leadership >= 60 && career.talk.mood(v.id) >= 0);
                match extra {
                    Some(v) => {
                        for (id, m) in &squad {
                            if *m < -20 {
                                career.talk.shift_mood(*id, 1);
                            }
                        }
                        log(
                            career,
                            format!("{name} is unhappy and it shows in the dressing room. The vice-captain, {}, is holding things together.", v.person.full_name()),
                        );
                    }
                    None => log(career, format!("{name} is unhappy and it is spreading through the dressing room.")),
                }
            }
        }
    } else if active_user_club(career).is_none()
        && (career.extra.captaincy.club_id != 0
            || career.extra.captaincy.vice.is_some()
            || career.extra.captaincy.third.is_some()
            || career.extra.captaincy.since.is_some())
    {
        archive_user_to_ai(career);
    }

    tick_ai_captaincy(world, career);
}

pub fn badge(world: &World, career: &Career) -> usize {
    usize::from(can_choose(career) && leaders(world, career).1.is_none() && world.squad(career.club_id).any(|p| p.squad == SquadRole::Senior))
}

fn person_row(world: &World, career: &Career, role: &str, id: Option<Id>, tiers: &[(Id, Tier, i32)]) -> pages::Row {
    match id {
        Some(id) => {
            let mood = career.talk.mood(id);
            let p = world.player(id);
            let tier = tiers.iter().find(|t| t.0 == id).map(|t| t.1.label()).unwrap_or("Other");
            row(vec![
                cell(role),
                pcell(world, id),
                cell(p.map(|p| world.age(&p.person).to_string()).unwrap_or_default()),
                cell(p.map(|p| p.attributes.leadership.to_string()).unwrap_or_default()),
                cell(tier),
                cell(crate::talk::events::mood_word(mood)).tone(if mood <= -25 {
                    "bad"
                } else if mood >= 25 {
                    "good"
                } else {
                    ""
                }),
            ])
        }
        None => row(vec![cell(role), cell("Nobody"), cell(""), cell(""), cell(""), cell("")]).tone("warn"),
    }
}

pub fn page(world: &World, career: &Career) -> Page {
    let (cap, vice, third) = leaders(world, career);
    let tiers = dynamics::hierarchy(world, career);
    let chooses = can_choose(career);
    let picked = career.clubs.get(&career.club_id).and_then(|c| c.tactic.takers.captain).is_some();

    let mut group = vec![
        note(
            "The captain leads the dressing room. A good captain who is happy settles unhappy team-mates every week and passes your \
             messages on; an unhappy one drags the mood down. The vice-captain steps in when the captain is out or struggling, and \
             both count in the squad hierarchy. Giving someone the armband makes him proud; taking it away is remembered.",
        ),
        table(
            "Leadership group",
            &["Role", "Player", "Age", "Leadership", "Hierarchy", "Mood"],
            vec![
                person_row(world, career, "Captain", cap, &tiers),
                person_row(world, career, "Vice-captain", vice, &tiers),
                person_row(world, career, "Third captain", third, &tiers),
            ],
            "",
        ),
    ];
    if cap.is_some() && !picked {
        group.push(toned("Nobody has been given the armband yet, so the most senior player wears it. Pick a captain below.", "warn"));
    }
    if let Some(since) = career.extra.captaincy.since.filter(|_| cap.is_some()) {
        group.push(note(format!("Captain since {}.", crate::talk::day_text(since))));
    }
    if chooses {
        let relay_off = career
            .extra
            .captaincy
            .relayed
            .filter(|d| d.days_until(career.date) < 7)
            .map(|_| "Once a week. The captain passed a message on in the last seven days.".to_string());
        let options: Vec<(String, String)> = MESSAGES.iter().map(|m| (m.0.to_string(), format!("{}: {}", m.1, m.2))).collect();
        group.push(pages::actions(
            "Through the captain",
            vec![act("Ask the captain to pass a message on", "relay")
                .input(select("message", "Message", options, MESSAGES[0].0))
                .tip("How well it lands depends on his leadership, his trust in you and his own mood.")
                .off(relay_off.or_else(|| cap.is_none().then(|| "There is no captain.".to_string())))],
        ));
    } else {
        group.push(toned("The manager picks the captains.", "ok"));
    }

    // Candidates, best suited first.
    let mut cands: Vec<(u8, Id)> =
        world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).map(|p| (suitability(world, career, p.id), p.id)).collect();
    cands.sort_by_key(|(s, id)| (std::cmp::Reverse(*s), *id));
    let rows: Vec<pages::Row> = cands
        .iter()
        .take(18)
        .map(|&(s, id)| {
            let p = world.player(id);
            let role = if cap == Some(id) {
                "Captain"
            } else if vice == Some(id) {
                "Vice-captain"
            } else if third == Some(id) {
                "Third captain"
            } else {
                ""
            };
            let tier = tiers.iter().find(|t| t.0 == id).map(|t| t.1.label()).unwrap_or("Other");
            let mut r = row(vec![
                pcell(world, id),
                cell(p.map(|p| world.age(&p.person).to_string()).unwrap_or_default()),
                cell(p.map(|p| p.attributes.leadership.to_string()).unwrap_or_default()),
                cell(format!("{:.1} yrs", dynamics::tenure_years(career, id))),
                cell(tier),
                cell(stars(s)).tip(format!("Suited to the armband: {s} of 100 (leadership, professionalism, experience and years at the club)")),
                cell(role).tone(if role.is_empty() { "" } else { "good" }),
            ]);
            if chooses {
                if cap != Some(id) {
                    r = r.act(act("Captain", "appoint").arg("player", id).arg("role", "captain").confirm(format!(
                        "Give {} the armband?{}",
                        first(world, id),
                        cap.map(|c| format!(" {} will lose it and will not be pleased.", talk::name(world, career, Who::Player(c)))).unwrap_or_default()
                    )));
                }
                if cap != Some(id) && vice != Some(id) {
                    r = r.act(act("Vice", "appoint").arg("player", id).arg("role", "vice"));
                }
                if cap != Some(id) && third != Some(id) {
                    r = r.act(act("Third", "appoint").arg("player", id).arg("role", "third"));
                }
            }
            r
        })
        .collect();
    let candidates = vec![
        note("Who the squad would follow. Stars show how suited each player is to the armband."),
        table("Candidates", &["Player", "Age", "Leadership", "At the club", "Hierarchy", "Suited", "Now"], rows, "No senior players."),
    ];

    // Set-piece leaders, from the tactic.
    let takers = career.clubs.get(&career.club_id).map(|c| c.tactic.takers.clone()).unwrap_or_default();
    let who = |id: Option<Id>| -> pages::Cell {
        match id {
            Some(i) => pcell(world, i),
            None => cell("Best on the pitch").tone("ok"),
        }
    };
    let pens = takers.penalty_order.first().copied().or(takers.penalties);
    let sp_rows = vec![
        row(vec![cell("Penalties"), who(pens)]),
        row(vec![cell("Direct free kicks"), who(takers.free_kicks)]),
        row(vec![cell("Crossed free kicks"), who(takers.free_kicks_indirect)]),
        row(vec![cell("Corners (left)"), who(takers.corners_left.or(takers.corners))]),
        row(vec![cell("Corners (right)"), who(takers.corners_right.or(takers.corners))]),
        row(vec![cell("Long throws"), who(takers.long_throws)]),
    ];
    let set_pieces: Vec<Block> =
        vec![note("Who takes the set pieces. Change them on Tactics, Set pieces."), table("Set-piece leaders", &["Set piece", "Taker"], sp_rows, "")];

    let hist: Vec<pages::Row> = career.extra.captaincy.log.iter().rev().map(|(d, t)| row(vec![cell(crate::talk::day_text(*d)), cell(t)])).collect();
    let mut history_blocks = vec![table("What has happened", &["Date", "Event"], hist, "Nothing yet.")];
    if let Some(c) = cap.and_then(|c| world.player(c)) {
        history_blocks.insert(
            0,
            facts(
                "The captain",
                vec![
                    fact("Name", c.person.full_name()),
                    fact("Leadership", c.attributes.leadership.to_string()),
                    fact("Trust in you", relations::get(world, career, Who::Player(c.id), Who::User).trust.to_string()),
                    fact("Mood", crate::talk::events::mood_word(career.talk.mood(c.id))),
                ],
            ),
        );
    }

    Page {
        key: "captaincy".into(),
        title: "Captaincy".into(),
        intro: "The club captain, vice-captain and third captain, the set-piece leaders, and what the captain does for you.".into(),
        tabs: vec![
            tab("group", "Leadership group", group).badge(badge(world, career)),
            tab("candidates", "Choose captains", candidates),
            tab("setpieces", "Set-piece leaders", set_pieces),
            tab("history", "The captain's log", history_blocks),
        ],
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "appoint" => {
            let id = arg_id(args, "player")?;
            let role = arg_str(args, "role")?.to_string();
            appoint(world, career, id, &role)
        }
        "relay" => {
            let m = arg_str(args, "message")?.to_string();
            relay(world, career, &m)
        }
        _ => Err(format!("Unknown command {command}.")),
    }
}
