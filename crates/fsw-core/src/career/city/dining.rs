//! A restaurant from the inside, for the 3D picture of it: which one it is, who sits
//! with whom, and whether a reporter can see the player's table.

use serde::Serialize;

use super::{elsewhere, hints, placed, town_now, trust, would_join, Errand, Here, Style, Table, Venue, FRIEND};
use crate::career::{agenda, Career};
use crate::date::Date;
use crate::model::{Id, World};
use crate::rng::hash_str;
use crate::talk::{self, Who};

/// The restaurant that the player is in.
#[derive(Debug, Clone, Serialize)]
pub struct Dining {
    pub name: &'static str,
    /// Floor plan, colours and pictures come from this number, so the place is the same on every visit.
    pub seed: u32,
    pub style: Style,
    /// How big the town is, from 0 to 100.
    pub size: u8,
    pub date: Date,
    /// 0 is Monday.
    pub weekday: u8,
    pub minute: u16,
    pub people: Vec<Seated>,
    /// A table in the corner, out of sight of the papers.
    pub quiet: bool,
}

/// Somebody from football who is in the room.
#[derive(Debug, Clone, Serialize)]
pub struct Seated {
    pub who: Who,
    pub name: String,
    pub role: String,
    /// At the player's own table.
    pub mine: bool,
    /// Those with the same number share a table.
    pub party: usize,
    /// Here with people whom the player does not know.
    pub company: bool,
    /// From the papers, and close enough to see who is with the player.
    pub press: bool,
}

/// The room around the player, or nothing when they are not in a restaurant.
pub fn view(world: &World, career: &Career) -> Option<Dining> {
    let here = Here::new(world, career, town_now(world, career)?);
    let (_, house) = here.inside.filter(|(v, _)| *v == Venue::Restaurant)?;
    let name = here.town.venue_name(Venue::Restaurant, career.date, house);
    let mut people: Vec<Seated> = vec![];
    let mut mates = None;
    for (i, &who) in here.people.iter().enumerate() {
        let came = agenda::came_to_town(world, career, who);
        let doing = placed(world, career, &here.town, &here.others, who).2.to_lowercase();
        let together = !came && doing.contains("teammates");
        // Others have their own evening: see `would_join`.
        let stranger = elsewhere(world, career, who).is_some() && trust(world, career, who) < FRIEND();
        people.push(Seated {
            who,
            name: talk::name(world, career, who),
            role: agenda::short_role_of(world, career, who),
            mine: came,
            party: if together { *mates.get_or_insert(i) } else { i },
            company: !came && (stranger || doing.contains("family")),
            press: false,
        });
    }
    // Nobody is out with teammates alone.
    if let Some(party) = mates {
        let n = people.iter().filter(|p| p.party == party).count();
        people.iter_mut().filter(|p| p.party == party && n == 1).for_each(|p| p.company = true);
    }
    if let Some(reporter) = reporter(world, career, &here, false) {
        let who = Who::Journalist(reporter);
        match people.iter_mut().find(|p| p.who == who) {
            Some(p) => p.press = !p.mine,
            None => people.push(Seated {
                who,
                name: talk::name(world, career, who),
                role: agenda::short_role_of(world, career, who),
                mine: false,
                party: people.len(),
                company: false,
                press: true,
            }),
        }
    }
    Some(Dining {
        name,
        seed: hash_str(&format!("{}/{name}", here.town.key)) as u32,
        style: here.town.style,
        size: here.town.size,
        date: career.date,
        weekday: career.date.weekday(),
        minute: agenda::minute(career),
        people,
        quiet: career.city.inside.as_ref().is_some_and(|i| i.quiet),
    })
}

/// A reporter in this restaurant who would see the player with somebody. `still` leaves out those with whom
/// the player has already sat down today: that story is written or not.
fn reporter(world: &World, career: &Career, here: &Here, still: bool) -> Option<Id> {
    here.inside.filter(|(v, _)| *v == Venue::Restaurant)?;
    let done = |who| career.city.visits.iter().any(|v| v.date == career.date && v.venue == Venue::Restaurant && v.who == Some(who));
    let joins = |who| would_join(world, career, here, Errand::Meal { table: Table::Coffee, who }, who).is_ok();
    let company = here.company(world, career, Venue::Restaurant).into_iter();
    company.filter(|w| !(still && done(*w)) && joins(*w)).find_map(|w| hints::watcher(world, career, Venue::Restaurant, w))
}

/// The reporter from whom the player can still get away.
pub(super) fn watcher(world: &World, career: &Career, here: &Here) -> Option<Id> {
    let quiet = career.city.inside.as_ref().is_some_and(|i| i.quiet);
    reporter(world, career, here, true).filter(|_| !quiet)
}

pub(super) fn move_away(world: &World, career: &mut Career, reporter: Id) -> String {
    if let Some(i) = career.city.inside.as_mut() {
        i.quiet = true;
    }
    format!("The waiter finds you a table in the corner. {} cannot see it from there.", talk::name(world, career, Who::Journalist(reporter)))
}
