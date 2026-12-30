//! People from other clubs who are out in a town.
//!
//! Some of those who work for a club in the town go out in most weeks. They have
//! a favourite evening and place, but they do not always keep to it, so nobody
//! can learn them by heart. When their club has a week without a match, people
//! from elsewhere come for a few days off.
//!
//! All of it follows from the people and the date. Only the player's own plans
//! change it: who meets the player goes nowhere else that day, and who left
//! early (see `hints`) is gone.

use std::collections::BTreeSet;

use super::place::{clubs_in, Town};
use super::{hints, plans, Venue, BAD_INJURY, REGULARS};
use crate::career::market::Stage;
use crate::career::Career;
use crate::date::Date;
use crate::model::{Climate, Club, Id, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};
use crate::talk::Who;

/// The best players of a club, who are known around town.
const KNOWN_PLAYERS: usize = 16;
/// Days that a visitor stays.
const STAY: i64 = 3;
/// How often people keep to the evening, or the place, that they like best.
const USUAL: f64 = 0.6;
/// Days after a transfer in which a player looks for a house.
const HOUSE_HUNT: i64 = 45;

/// Somebody from another club, on one outing.
#[derive(Debug, Clone, PartialEq)]
pub struct Out {
    pub who: Who,
    pub club: Id,
    pub venue: Venue,
    /// Which of the places of this kind (see `Town::houses`).
    pub house: u8,
    pub from: u16,
    pub until: u16,
    pub doing: &'static str,
    /// The weekday (0 = Monday) and place of the evening out that they like best.
    pub habit: Option<(u8, Venue)>,
}

/// Everyone from other clubs who goes out in `town` on `date`.
pub fn on(world: &World, career: &Career, town: &Town, date: Date) -> Vec<Out> {
    let clubs = clubs_in(world, &town.key);
    let mut all = locals(world, career, town, &clubs, date);
    all.extend(visitors(world, career, town, &clubs, date));
    all.retain(|o| !plans::meets(career, o.who, date));
    for o in &mut all {
        o.house = (hash_str(&format!("house/{date}/{:?}/{}", o.venue, o.who.key())) >> 12) as u8 % town.houses(o.venue);
        o.until = hints::left_early(career, o, date).unwrap_or(o.until);
    }
    all
}

/// Everyone from other clubs who is out in `town` at this minute of today.
pub fn at(world: &World, career: &Career, town: &Town, minute: u16) -> Vec<Out> {
    let mut seen = BTreeSet::new();
    let mut now = on(world, career, town, career.date);
    now.retain(|o| (o.from..o.until).contains(&minute) && seen.insert(o.who.key()));
    now
}

/// People on their first day of a few days off in `town`.
pub fn arriving(world: &World, career: &Career, town: &Town) -> Vec<Who> {
    if first_day(town, career.date) != career.date {
        return vec![];
    }
    guests(world, career, town, &clubs_in(world, &town.key), career.date).into_iter().map(|(who, _, _)| who).collect()
}

/// The last day of a stay in `town` that includes `date`.
pub fn leaving(town: &Town, date: Date) -> Date {
    first_day(town, date).add_days(STAY - 1)
}

/// The clubs with a match on one of these days.
pub fn playing(career: &Career, from: Date, to: Date) -> BTreeSet<Id> {
    career.season.fixtures.iter().filter(|f| f.date >= from && f.date <= to).flat_map(|f| [f.home, f.away]).collect()
}

/// With a national team on that day.
pub fn on_duty(career: &Career, who: Who, date: Date) -> bool {
    matches!(who, Who::Player(id) if career.intl.away.get(&id).is_some_and(|(from, until, _)| (*from..=*until).contains(&date)))
}

pub(super) fn dice(career: &Career, what: &str) -> Rng {
    Rng::new(career.seed ^ hash_str(what))
}

fn hurt(career: &Career, who: Who) -> u16 {
    match who {
        Who::Player(id) => career.players.get(&id).map_or(0, |s| s.injury_days),
        _ => 0,
    }
}

// ------------------------------------------------------------ those who live here

/// The faces of these clubs: owner, manager, director of football and the best players.
fn faces(world: &World, clubs: &[&Club]) -> Vec<(Who, Id)> {
    let ids: BTreeSet<Id> = clubs.iter().map(|c| c.id).collect();
    let mut all: Vec<(Who, Id)> = clubs.iter().filter(|c| world.owner(c.owner_id).is_some()).map(|c| (Who::Owner(c.owner_id), c.id)).collect();
    all.extend(
        world
            .staff
            .iter()
            .filter(|s| matches!(s.role, StaffRole::Manager | StaffRole::DirectorOfFootball))
            .filter_map(|s| s.club_id.filter(|c| ids.contains(c)).map(|c| (Who::Staff(s.id), c))),
    );
    for club in clubs {
        all.extend(best(world, club.id).into_iter().map(|id| (Who::Player(id), club.id)));
    }
    all
}

fn best(world: &World, club: Id) -> Vec<Id> {
    let mut squad: Vec<_> = world.squad(club).filter(|p| p.squad == SquadRole::Senior && world.age(&p.person) >= 18).map(|p| (p.ability, p.id)).collect();
    squad.sort_by_key(|(ability, id)| (std::cmp::Reverse(*ability), *id));
    squad.into_iter().take(KNOWN_PLAYERS).map(|(_, id)| id).collect()
}

fn locals(world: &World, career: &Career, town: &Town, clubs: &[&Club], date: Date) -> Vec<Out> {
    let clubs: Vec<&Club> = clubs.iter().copied().filter(|c| c.id != career.club_id).collect();
    let faces = faces(world, &clubs);
    if faces.is_empty() {
        return vec![];
    }
    let today = playing(career, date, date);
    let tomorrow = playing(career, date.add_days(1), date.add_days(1));
    let share = f64::from(REGULARS()) / faces.len() as f64;
    let week = date.to_days().div_euclid(7);
    let moved: BTreeSet<Id> =
        career.market.deals.iter().filter(|d| d.stage == Stage::Done && (0..HOUSE_HUNT).contains(&d.updated.days_until(date))).map(|d| d.player_id).collect();
    let mut out = Vec::new();
    for (who, club) in faces {
        if today.contains(&club) || on_duty(career, who, date) {
            continue;
        }
        let days = hurt(career, who);
        let mut go = |venue, from: u16, minutes: u16, doing, habit| out.push(Out { who, club, venue, house: 0, from, until: from + minutes, doing, habit });
        // Everything that stays the same about them.
        let mut fixed = dice(career, &format!("out/{}/{}", town.key, who.key()));
        let regular = fixed.chance(share.min(0.75));
        let errand_day = fixed.range_u32(0, 4) as u8;
        let (night, day) = (fixed.range_u32(0, 6) as u8, fixed.range_u32(0, 6) as u8);
        let (evening, afternoon) = (evening(&mut fixed, who), afternoon(&mut fixed, who));
        if errand_day == date.weekday() {
            if days >= BAD_INJURY {
                go(Venue::Hospital, 11 * 60, 120, "In for a scan", None);
            } else if matches!(who, Who::Player(id) if moved.contains(&id)) {
                go(Venue::EstateAgent, 14 * 60, 120, "Looking for a house", None);
            }
        }
        if !regular {
            continue;
        }
        let habit = Some((night, evening));
        // One week in five they stay at home, and in others they go on another day or to another place.
        let mut weekly = dice(career, &format!("week/{week}/{}", who.key()));
        let (this_night, this_day) = (weekly.chance(0.8), weekly.chance(0.8));
        let night = if weekly.chance(USUAL) { night } else { weekly.range_u32(0, 6) as u8 };
        let day = if weekly.chance(USUAL) { day } else { weekly.range_u32(0, 6) as u8 };
        let evening = if weekly.chance(USUAL) { evening } else { self::evening(&mut weekly, who) };
        let afternoon = if weekly.chance(USUAL) { afternoon } else { self::afternoon(&mut weekly, who) };
        let mut daily = dice(career, &format!("day/{date}/{}", who.key()));
        let whim = daily.chance(0.06);
        let late = daily.range_u32(0, 4) as u16 * 15;
        if day == date.weekday() && this_day && (days == 0 || !matches!(afternoon, Venue::GolfClub)) {
            let (from, minutes, doing) = daytime(afternoon);
            go(afternoon, from + late, minutes, doing, habit);
        }
        // An early night before a match, except for the owner.
        if (tomorrow.contains(&club) && !matches!(who, Who::Owner(_))) || !((night == date.weekday() && this_night) || whim) {
            continue;
        }
        go(evening, 18 * 60 + 30 + late, 150, night_out(evening, town), habit);
    }
    out
}

/// Where they like to spend an evening.
fn evening(rng: &mut Rng, who: Who) -> Venue {
    let weights = match who {
        Who::Player(_) => [0.5, 0.25, 0.25],
        Who::Staff(_) => [0.5, 0.3, 0.2],
        _ => [0.55, 0.45, 0.0],
    };
    [Venue::Restaurant, Venue::Hotel, Venue::Pub][rng.weighted_index(&weights)]
}

/// Where they like to spend a free afternoon.
fn afternoon(rng: &mut Rng, who: Who) -> Venue {
    let weights = match who {
        Who::Player(_) => [0.3, 0.35, 0.15, 0.2],
        _ => [0.25, 0.55, 0.2, 0.0],
    };
    [Venue::Restaurant, Venue::GolfClub, Venue::Hotel, Venue::CarDealer][rng.weighted_index(&weights)]
}

fn daytime(venue: Venue) -> (u16, u16, &'static str) {
    match venue {
        Venue::GolfClub => (13 * 60 + 30, 210, "Playing a round"),
        Venue::CarDealer => (14 * 60 + 30, 75, "Looking at the new models"),
        Venue::Hotel => (15 * 60, 105, "Having a coffee in the lounge"),
        _ => (12 * 60 + 30, 120, "Having lunch"),
    }
}

fn night_out(venue: Venue, town: &Town) -> &'static str {
    match venue {
        Venue::Hotel => "Sitting in the lounge",
        Venue::Pub if town.dry => "Watching a match over coffee",
        Venue::Pub => "Watching a match at the bar",
        _ => "Having dinner",
    }
}

// ------------------------------------------------------------ those on a few days off

/// The first day of the stay in `town` that includes `date`. Towns do not all change guests on the same day.
fn first_day(town: &Town, date: Date) -> Date {
    let shift = (hash_str(&town.key) >> 20) as i64 % STAY;
    date.add_days(-(date.to_days() + shift).rem_euclid(STAY))
}

/// Who spends a few days off in `town`, their club, and whether they were born here.
fn guests(world: &World, career: &Career, town: &Town, here: &[&Club], date: Date) -> Vec<(Who, Id, bool)> {
    let first = first_day(town, date);
    // Two days either side without a match as well, so it takes a real break.
    let busy = playing(career, first.add_days(-2), first.add_days(STAY + 1));
    let playable: BTreeSet<Id> = world.competitions.iter().filter(|c| c.playable).map(|c| c.id).collect();
    let away: Vec<&Club> = world
        .clubs
        .iter()
        .filter(|c| c.id != career.club_id && !c.is_reserve_team() && playable.contains(&c.competition_id))
        .filter(|c| !busy.contains(&c.id) && !here.iter().any(|h| h.id == c.id))
        .collect();
    if away.is_empty() {
        return vec![];
    }
    let near: Vec<&Club> = away.iter().copied().filter(|c| c.nation == town.nation).collect();
    let free: BTreeSet<Id> = away.iter().map(|c| c.id).collect();
    let cities: BTreeSet<Id> =
        world.cities.iter().filter(|c| c.nation == town.nation && c.name.trim().eq_ignore_ascii_case(&town.name)).map(|c| c.id).collect();
    let born: Vec<(Who, Id)> = world
        .players
        .iter()
        .filter(|p| p.squad == SquadRole::Senior && p.person.identity.birthplace.is_some_and(|b| cities.contains(&b)))
        .filter_map(|p| p.club_id.filter(|c| free.contains(c)).map(|c| (Who::Player(p.id), c)))
        .collect();
    // Friends come to the player's own town, not to wherever the player goes.
    let own = here.iter().any(|c| c.id == career.club_id);
    let friends: Vec<(Who, Id)> = if own { super::friends(world, career) } else { vec![] }.into_iter().filter(|(_, c)| free.contains(c)).collect();

    let sunny = matches!(town.climate, Some(Climate::Mediterranean | Climate::Tropical | Climate::Arid));
    let rooms = 1 + usize::from(town.size) / 25 + usize::from(sunny);
    let mut rng = dice(career, &format!("guests/{}/{first}", town.key));
    let mut out: Vec<(Who, Id, bool)> = Vec::new();
    for _ in 0..rooms * 4 {
        if out.len() == rooms {
            break;
        }
        let (who, club) = if !friends.is_empty() && rng.chance(0.3) {
            *rng.pick(&friends)
        } else if !born.is_empty() && rng.chance(0.4) {
            *rng.pick(&born)
        } else {
            let club = if near.is_empty() || rng.chance(0.25) { *rng.pick(&away) } else { *rng.pick(&near) };
            let boss = world.staff.iter().filter(|s| s.role == StaffRole::Manager && s.club_id == Some(club.id)).map(|s| Who::Staff(s.id));
            let kind = rng.range_u32(0, 9);
            let one = match kind {
                0..=6 => Some(best(world, club.id)).filter(|b| !b.is_empty()).map(|b| Who::Player(b[rng.range_u32(0, b.len() as u32 - 1) as usize])),
                7 | 8 => boss.into_iter().next(),
                _ => world.owner(club.owner_id).map(|o| Who::Owner(o.id)),
            };
            let Some(one) = one else { continue };
            (one, club.id)
        };
        if !out.iter().any(|(w, _, _)| *w == who) && !on_duty(career, who, date) && hurt(career, who) < BAD_INJURY {
            out.push((who, club, born.iter().any(|(w, _)| *w == who)));
        }
    }
    out
}

fn visitors(world: &World, career: &Career, town: &Town, here: &[&Club], date: Date) -> Vec<Out> {
    let mut out = Vec::new();
    for (who, club, born) in guests(world, career, town, here, date) {
        let doing = if born { "Back for a few days in the town they were born in" } else { "Here for a few days off" };
        let mut rng = dice(career, &format!("stay/{date}/{}/{}", town.key, who.key()));
        let late = rng.range_u32(0, 4) as u16 * 15;
        if rng.chance(0.6) {
            let venue = [Venue::GolfClub, Venue::Restaurant, Venue::Hotel][rng.weighted_index(&[0.4, 0.35, 0.25])];
            let (from, minutes, _) = daytime(venue);
            out.push(Out { who, club, venue, house: 0, from: from + late, until: from + late + minutes, doing, habit: None });
        }
        if rng.chance(0.8) {
            let venue = evening(&mut rng, who);
            out.push(Out { who, club, venue, house: 0, from: 18 * 60 + 30 + late, until: 21 * 60 + late, doing, habit: None });
        }
    }
    out
}
