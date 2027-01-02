//! Lunch in the club canteen: what the food does for the players, who sits
//! with whom, and a short chat at one of the tables.
//! The seats come from the friendships in the squad. A player eats alone only
//! for a true reason, so an empty chair beside him means something.

use std::collections::BTreeMap;

use serde::Serialize;

use super::agenda::{self, Place};
use super::facilities::{self, Kind};
use super::training_ground::{self, GroundPlayer};
use super::{bench, dynamics, kit_design, training, Career, DugoutStaff, FixtureKind, MatchBrand};
use crate::date::Date;
use crate::matchsim::SheetKit;
use crate::model::{Id, Player, SquadRole, StaffRole, World};
use crate::rng::hash_str;
use crate::talk::chat::{self, Room};
use crate::talk::comms::Subject;
use crate::talk::events::mood_word;
use crate::talk::quick::MicroEncounter;
use crate::talk::whereabouts::{current_minute, is_squad_rest_day, whereabouts_on};
use crate::talk::{name, Who};

/// Chairs at a table. There is always room for one more at the end of it.
const CHAIRS: usize = 6;
/// Tables for the squad, and small tables for those who eat alone.
const TABLES: usize = 6;
const SMALL_TABLES: usize = 3;
/// A player this unhappy keeps to himself.
const KEEPS_AWAY: i8 = -40;
/// Two players with this much in common get on.
const GET_ON: i32 = 4;
/// Minutes that it takes to eat with a table.
const SIT: u16 = 15;
/// Marks the conversations that were held here.
const SETTING: &str = "Canteen";

// ---------------------------------------------------------------- the food

fn usual(world: &World, club: Id) -> u8 {
    facilities::tier_level(Kind::Canteen, world.club(club).map_or(4, |c| c.tier))
}

/// 0 = the club has no canteen.
pub fn level(world: &World, career: &Career, club: Id) -> u8 {
    facilities::facility_of(career, club, Kind::Canteen).map_or_else(|| usual(world, club), |f| f.level)
}

/// Levels above or below what is usual for a club of this size. A kitchen that falls apart costs up to one level.
fn standard(world: &World, career: &Career, club: Id) -> f32 {
    let Some(f) = facilities::facility_of(career, club, Kind::Canteen) else { return 0.0 };
    let worn = if f.level > 0 { ((40.0 - f.condition) / 40.0).max(0.0) } else { 0.0 };
    f32::from(f.level) - f32::from(usual(world, club)) - worn
}

/// Overnight recovery: 2% faster or slower for each level above or below the usual one.
pub fn recovery_factor(world: &World, career: &Career, club: Id) -> f32 {
    (1.0 + 0.02 * standard(world, career, club)).clamp(0.94, 1.06)
}

/// The clubs whose food makes a difference, with [`recovery_factor`].
pub(super) fn recovery_factors(world: &World, career: &Career) -> BTreeMap<Id, f32> {
    world.clubs.iter().map(|c| (c.id, recovery_factor(world, career, c.id))).filter(|(_, f)| *f != 1.0).collect()
}

/// Points of happiness, next to the 10 or 20 that playing time moves.
pub fn morale(world: &World, career: &Career, club: Id) -> i32 {
    standard(world, career, club).round().clamp(-2.0, 2.0) as i32
}

// ---------------------------------------------------------------- the tables

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Table {
    pub name: String,
    /// What keeps them together, or why he sits alone.
    pub note: String,
    /// Who sits here, in the order of the chairs: staff at the staff table, players at the others.
    pub seats: Vec<Id>,
    pub staff: bool,
    pub alone: bool,
    /// Average mood of the players, -100 to 100, and the word for it.
    pub mood: i8,
    pub mood_word: String,
    /// The user has already eaten here today.
    pub visited: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Canteen {
    pub club_id: Id,
    /// Name of the club.
    pub club: String,
    pub date: Date,
    /// The time now, in minutes after midnight.
    pub minute: u16,
    /// When the first team eats today.
    pub lunch: Option<u16>,
    /// Why nobody eats here today, if so.
    pub closed: Option<String>,
    /// Why the user can't join a table now, if so.
    pub not_now: Option<String>,
    pub level: u8,
    pub level_name: String,
    /// 0 to 100.
    pub condition: f32,
    /// What the food does, for [`recovery_factor`] and [`morale`].
    pub recovery: f32,
    pub morale: i32,
    pub players: Vec<GroundPlayer>,
    pub staff: Vec<DugoutStaff>,
    pub tables: Vec<Table>,
    /// Who is not here, and where he is.
    pub away: Vec<(Id, String, String)>,
    pub kit_primary: String,
    pub kit_secondary: String,
    pub kit: SheetKit,
    pub brand: Option<MatchBrand>,
}

fn closed(world: &World, career: &Career, plan: &training::DayPlan) -> Option<String> {
    let why = if level(world, career, career.club_id) == 0 {
        "The club has no canteen".to_string()
    } else if let Some(opponent) = &plan.match_today {
        format!("Match day against {opponent}")
    } else if is_squad_rest_day(plan) {
        "Squad rest day".to_string()
    } else if plan.lunch.is_some() {
        return None;
    } else if plan.hourly.iter().zip(training::HOUR_STARTS).any(|(s, start)| (12 * 60..14 * 60).contains(&start) && !s.is_active_player()) {
        "The day after a match the players go home at noon".to_string()
    } else {
        "The plan has sessions from 12:00 to 14:00, so there is no time for lunch".to_string()
    };
    Some(why)
}

/// Everybody at one table, by who gets on with whom.
fn seat_players(world: &World, career: &Career, here: &[&Player]) -> (Vec<Table>, Vec<Id>) {
    let club = career.club_id;
    let mood = |id: Id| career.talk.mood(id);
    // Another order of chairs every day.
    let chance = |id: Id| hash_str(&format!("{}-canteen-{}-{id}", career.seed, career.date));
    let like = |a: Id, b: Id| match (world.player(a), world.player(b)) {
        (Some(a), Some(b)) => dynamics::affinity_at(world, career, club, a, b),
        _ => 0,
    };
    let bond = |id: Id, seats: &[Id]| seats.iter().map(|s| like(id, *s)).sum::<i32>() as f32 / seats.len().max(1) as f32;
    let mut free: Vec<Id> = here.iter().map(|p| p.id).collect();
    free.sort_by_key(|id| chance(*id));

    // Those who eat alone: the unhappiest first, then new players who know nobody.
    let mut alone: Vec<(Id, String)> = Vec::new();
    let mut unhappy: Vec<Id> = free.iter().copied().filter(|id| mood(*id) <= KEEPS_AWAY).collect();
    unhappy.sort_by_key(|id| (mood(*id), *id));
    alone.extend(unhappy.into_iter().map(|id| (id, "He sits on his own. He has not looked happy lately.".to_string())));
    for &id in &free {
        let days = dynamics::joined_date_of(career, club, id).map(|d| d.days_until(career.date));
        let stranger = days.is_some_and(|d| d < 120) && !free.iter().any(|o| *o != id && like(id, *o) >= GET_ON);
        if stranger && !alone.iter().any(|(a, _)| *a == id) {
            alone.push((id, "He sits on his own. He is new and has not found friends here yet.".to_string()));
        }
    }
    alone.truncate(SMALL_TABLES);
    free.retain(|id| !alone.iter().any(|(a, _)| a == id));

    // Each group of friends has its own table.
    let mut tables: Vec<(String, String, Vec<Id>)> = Vec::new();
    for c in dynamics::cliques(world, career) {
        let seats: Vec<Id> = free.iter().copied().filter(|id| c.members.contains(id)).collect();
        if seats.len() > 1 {
            free.retain(|id| !seats.contains(id));
            tables.push((c.name, c.bond, seats));
        }
    }
    // The others sit where they get on best, or start a table.
    let best = |tables: &[(String, String, Vec<Id>)], id: Id| {
        (0..tables.len())
            .filter(|&t| tables[t].2.len() < CHAIRS)
            .max_by(|&a, &b| bond(id, &tables[a].2).total_cmp(&bond(id, &tables[b].2)).then(b.cmp(&a)))
    };
    let mut full = Vec::new();
    for id in free {
        match best(&tables, id) {
            Some(t) if tables.len() >= TABLES || bond(id, &tables[t].2) >= 3.0 => tables[t].2.push(id),
            _ if tables.len() < TABLES => tables.push(("Mixed table".into(), "Players from different groups.".into(), vec![id])),
            _ => full.push(id),
        }
    }
    // Nobody is left alone at a big table without a reason.
    while let Some(t) = tables.iter().position(|t| t.2.len() == 1) {
        let single = tables.remove(t);
        match best(&tables, single.2[0]) {
            Some(t) => tables[t].2.push(single.2[0]),
            None => full.push(single.2[0]),
        }
    }
    let table = |name: String, note: String, mut seats: Vec<Id>, alone: bool| {
        seats.sort_by_key(|id| chance(*id));
        let mood = (seats.iter().map(|id| i32::from(mood(*id))).sum::<i32>() / seats.len() as i32) as i8;
        Table { name, note, staff: false, alone, mood, mood_word: mood_word(mood).to_string(), visited: false, seats }
    };
    let big = tables.into_iter().map(|(name, note, seats)| table(name, note, seats, false));
    let small = alone.into_iter().map(|(id, note)| table(name(world, career, Who::Player(id)), note, vec![id], true));
    (big.chain(small).collect(), full)
}

/// The people at a table as the rest of the game knows them.
fn people(table: &Table) -> Vec<Who> {
    table.seats.iter().map(|&id| if table.staff { Who::Staff(id) } else { Who::Player(id) }).collect()
}

/// Talks that were held here today.
fn visited(career: &Career, table: &Table) -> bool {
    let people = people(table);
    career.talk.conversations.iter().filter(|c| c.date == career.date && c.micro_label.as_deref() == Some(SETTING)).any(|c| match &c.room {
        Some(room) => room.members.iter().any(|m| people.contains(&m.who)),
        None => people.contains(&c.with),
    })
}

pub fn view(world: &World, career: &Career) -> Result<Canteen, String> {
    let club = world.club(career.club_id).ok_or("No club.")?;
    let plan = training::day_plan(world, career, career.date);
    let now = current_minute(career);
    let closed = closed(world, career, &plan);
    let lunch = plan.lunch.filter(|_| closed.is_none());
    let on = lunch.is_some_and(|start| (start..start + 60).contains(&now));
    let not_now = match lunch {
        None => Some("Nobody eats here today.".to_string()),
        Some(start) if !on => Some(format!("Lunch is from {} to {}.", agenda::clock(start), agenda::clock(start + 60))),
        _ if agenda::place(career) != Place::TrainingGround => Some("Go to the training ground to join a table.".to_string()),
        _ => None,
    };
    let mut out = Canteen {
        club_id: club.id,
        club: club.name.clone(),
        date: career.date,
        minute: now,
        lunch,
        not_now,
        level: level(world, career, club.id),
        level_name: facilities::level_name(level(world, career, club.id)).to_string(),
        condition: facilities::facility_of(career, club.id, Kind::Canteen).map_or(75.0, |f| f.condition),
        recovery: recovery_factor(world, career, club.id),
        morale: morale(world, career, club.id),
        players: Vec::new(),
        staff: Vec::new(),
        tables: Vec::new(),
        away: Vec::new(),
        kit_primary: club.home_kit.primary.clone(),
        kit_secondary: club.home_kit.secondary.clone(),
        kit: SheetKit::of(&club.home_kit, &kit_design::keeper(club), crate::model::crest_seed32(club.crest_seed)),
        brand: MatchBrand::of(world, career, club.id, career.date),
        closed,
    };
    let Some(start) = lunch else { return Ok(out) };

    // Halfway through lunch, unless it is on now.
    let minute = if on { now } else { start + 30 };
    let at = |who| whereabouts_on(world, career, who, minute, Some(&plan));
    let mut here = Vec::new();
    for p in training_ground::squad(world, career, SquadRole::Senior) {
        match at(Who::Player(p.id)) {
            Some(w) if w.at == Some(Place::TrainingGround) => here.push(p),
            w => out.away.push((p.id, p.person.full_name(), w.map_or_else(|| "Away from the club".to_string(), |w| w.doing))),
        }
    }
    let (tables, full) = seat_players(world, career, &here);
    out.tables = tables;
    out.away.extend(full.into_iter().map(|id| (id, name(world, career, Who::Player(id)), "He has already eaten".to_string())));
    here.retain(|p| out.tables.iter().any(|t| t.seats.contains(&p.id)));
    out.players = here.iter().enumerate().map(|(i, p)| training_ground::person(career, p, i + 1)).collect();

    out.staff = world
        .club_staff(club.id)
        .filter(|s| !matches!(s.role.base(), StaffRole::Scout | StaffRole::YouthCoach))
        .filter(|s| at(Who::Staff(s.id)).is_some_and(|w| w.at == Some(Place::TrainingGround)))
        .take(CHAIRS)
        .map(|s| DugoutStaff {
            id: s.id,
            name: s.person.full_name(),
            role: s.role.title().to_string(),
            station: bench::staff_station(s.role).to_string(),
            look: Some(s.appearance.clone()),
        })
        .collect();
    if !out.staff.is_empty() {
        out.tables.push(Table {
            name: "Staff table".into(),
            note: "The coaches and the medical staff.".into(),
            seats: out.staff.iter().map(|s| s.id).collect(),
            staff: true,
            alone: false,
            mood: 0,
            mood_word: mood_word(0).to_string(),
            visited: false,
        });
    }
    for t in &mut out.tables {
        t.visited = visited(career, t);
    }
    Ok(out)
}

// ---------------------------------------------------------------- a chat

/// The first words when the user sits down, from what is really on their minds.
fn greeting(world: &World, career: &Career, table: &Table, lead: Who) -> String {
    if table.alone {
        return match lead {
            Who::Player(id) if career.talk.mood(id) <= KEEPS_AWAY => "Boss. I just wanted a quiet lunch today.",
            _ => "Hello, boss. Yes, sit down. I don't know many people here yet.",
        }
        .into();
    }
    if table.staff {
        return "Have a seat, boss. We were just going through the week.".into();
    }
    if table.mood <= -15 {
        return "Boss. Sit down if you like. It has been a bit quiet at this table.".into();
    }
    let club = career.club_id;
    let rival = |f: &super::Fixture| world.club(if f.home == club { f.away } else { f.home }).map(|c| c.short_name.clone());
    let ours = || career.season.fixtures.iter().filter(|f| (f.home == club || f.away == club) && f.kind != FixtureKind::Friendly);
    let last = ours().filter(|f| f.result.is_some() && (0..=4).contains(&f.date.days_until(career.date))).max_by_key(|f| f.date);
    let next = ours().filter(|f| f.result.is_none() && (1..=2).contains(&career.date.days_until(f.date))).min_by_key(|f| f.date);
    let played = last.and_then(|f| {
        let r = f.result.as_ref()?;
        let (us, them) = if f.home == club { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
        Some((us.cmp(&them), rival(f)?))
    });
    match (next.and_then(rival), played) {
        (Some(them), _) => format!("Pull up a chair, boss. We were just talking about {them}."),
        (_, Some((std::cmp::Ordering::Greater, them))) => format!("Boss! Sit down. We are still talking about the win against {them}."),
        (_, Some((std::cmp::Ordering::Less, them))) => format!("Sit down, boss. Nobody here has forgotten the defeat against {them}."),
        _ if morale(world, career, club) < 0 => "Sit down, boss. Have you tried the pasta? I would leave it.".into(),
        _ if morale(world, career, club) > 0 => "Pull up a chair, boss. You have to try the fish today.".into(),
        _ => "Pull up a chair, boss. There is room at the end.".into(),
    }
}

/// The user sits down at the table of `who` for a short chat. It takes a
/// quarter of an hour, and each table has one a day.
pub fn join(world: &World, career: &mut Career, who: Who) -> Result<u32, String> {
    let canteen = view(world, career)?;
    if let Some(why) = canteen.not_now {
        return Err(why);
    }
    let table = canteen.tables.iter().find(|t| people(t).contains(&who)).ok_or("He is not in the canteen.")?;
    if table.visited {
        return Err("You have already eaten with them today.".into());
    }
    let people = people(table);
    // The one with the most to say in the squad, or the first of the staff.
    let influence = dynamics::hierarchy(world, career);
    let lead = *people
        .iter()
        .min_by_key(|w| influence.iter().position(|(id, _, _)| **w == Who::Player(*id)).unwrap_or(usize::MAX))
        .ok_or("Nobody sits here.")?;
    let members: Vec<_> = people.iter().map(|w| chat::member(world, career, *w, false)).collect();
    let chat = MicroEncounter {
        id: "canteen".into(),
        setting: SETTING.into(),
        title: table.name.clone(),
        teaser: if table.alone { "You sit down opposite him.".into() } else { "You take the chair at the end of the table.".into() },
        who: lead,
        who_name: name(world, career, lead),
        who_role: String::new(),
        opener: greeting(world, career, table, lead),
        subject: if table.alone { Subject::Welfare } else { Subject::General },
    };
    let id = chat::start_micro_encounter(world, career, &chat)?;
    if members.len() > 1 {
        if let Some(c) = career.talk.conversations.iter_mut().find(|c| c.id == id) {
            c.room = Some(Room {
                entry: 0,
                title: "Lunch in the canteen".into(),
                base: c.kind,
                members,
                lead,
                raised: None,
                raised_topics: Vec::new(),
                pinned: None,
                addressed: None,
                last_speaker: Some(lead),
                how: None,
            });
        }
    }
    agenda::spend_talk(career, SIT);
    Ok(id)
}
