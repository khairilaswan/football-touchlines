//! Tips: "I heard the Liverpool manager is at the golf club this afternoon."
//!
//! A tip is about a real outing of that day (see `around`) and is of no use the
//! day after. Nobody makes one up, but not everybody is well informed: what a
//! reporter or a barman says can be old news, and then the person has left soon
//! after they came. A friend talks about their own evening, so that is right.
//!
//! The press is here too: who sees the player with whom, and whether they print it.

use serde::{Deserialize, Serialize};

use super::around::{self, dice, Out};
use super::{elsewhere, friends, papers, town_now, trust, Town, Venue, FRIEND, FRIEND_TELLS, TIPS};
use crate::career::{agenda, supporters, Career};
use crate::date::Date;
use crate::model::{Id, StaffRole, World};
use crate::rng::Rng;
use crate::talk::{self, relations, whereabouts, Who};

/// Tips from others in seven days, at most.
const WEEK_MOST: usize = 2;
/// Minutes somebody stays when the tip about them is old news.
const SHORT_STAY: u16 = 25;
/// Days before the same friend says again where they will be.
const FRIEND_AGAIN: i64 = 6;

/// Saved with the career.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Tip {
    pub date: Date,
    /// Who said it. `None` for somebody behind a bar.
    pub by: Option<Who>,
    pub by_name: String,
    pub who: Who,
    pub venue: Venue,
    pub house: u8,
    /// The town's key.
    pub town: String,
    pub from: u16,
    pub until: u16,
    /// Old news: they leave soon after they arrive.
    #[serde(default)]
    pub stale: bool,
    /// The player has been there to look.
    #[serde(default)]
    pub looked: bool,
}

/// When somebody leaves early, because the tip about them is old news.
pub(super) fn left_early(career: &Career, o: &Out, date: Date) -> Option<u16> {
    let of = |t: &&Tip| t.stale && t.date == date && t.who == o.who && t.venue == o.venue && t.from == o.from;
    career.city.plans.tips.iter().find(of).map(|_| (o.from + SHORT_STAY).min(o.until))
}

/// Today's tips about this town that the player has not looked into yet.
fn open<'a>(career: &'a Career, town: &'a str) -> impl Iterator<Item = &'a Tip> {
    let now = agenda::minute(career);
    career.city.plans.tips.iter().filter(move |t| t.date == career.date && t.town == town && !t.looked && now < t.until)
}

/// The house of this kind that a tip points to.
pub(super) fn house(career: &Career, town: &Town, venue: Venue) -> Option<u8> {
    let now = agenda::minute(career);
    open(career, &town.key).find(|t| t.venue == venue && now + 30 >= t.from).map(|t| t.house)
}

/// The player walks in where a tip sent them. Says so when the person is not there.
pub(super) fn look(world: &World, career: &mut Career, town: &Town, venue: Venue, house: u8, here: &[Who]) -> Option<String> {
    let now = agenda::minute(career);
    let tip = career.city.plans.tips.iter_mut().find(|t| t.date == career.date && t.town == town.key && !t.looked && (t.venue, t.house) == (venue, house))?;
    let (who, from) = (tip.who, tip.from);
    if now < from && !here.contains(&who) {
        return Some(format!("{} is not here yet.", talk::name(world, career, who)));
    }
    tip.looked = true;
    (!here.contains(&who)).then(|| format!("{} left a little while ago.", talk::name(world, career, who)))
}

// ------------------------------------------------------------ who tells

/// How often somebody has it right.
fn reliable(by: Option<Who>) -> f64 {
    match by {
        Some(Who::Staff(_)) => 0.9,
        Some(Who::Agent(_)) => 0.8,
        Some(Who::Journalist(_)) => 0.65,
        _ => 0.7,
    }
}

/// Room for one more tip this week. What friends say about themselves does not count.
fn room(career: &Career) -> bool {
    let recent = |t: &&Tip| t.by != Some(t.who) && t.date.days_until(career.date) < 7;
    career.city.plans.tips.iter().filter(recent).count() < WEEK_MOST
}

/// People talk about well-known faces: a manager more than a player, and a big club more than a small one.
fn weight(world: &World, o: &Out) -> f64 {
    let post = match o.who {
        Who::Staff(id) if world.staff.iter().any(|s| s.id == id && s.role == StaffRole::Manager) => 5.0,
        Who::Owner(_) => 3.0,
        _ => 2.0,
    };
    let fame = world.club(o.club).map_or(0.0, |c| f64::from(c.reputation) / 100.0);
    // A visitor is news.
    post * fame.powi(4).max(0.001) * if o.habit.is_none() { 2.0 } else { 1.0 }
}

fn note(career: &mut Career, town: &Town, o: &Out, by: Option<Who>, by_name: String, stale: bool) {
    career.city.plans.tips.push(Tip {
        date: career.date,
        by,
        by_name,
        who: o.who,
        venue: o.venue,
        house: o.house,
        town: town.key.clone(),
        from: o.from,
        until: o.until,
        stale,
        looked: false,
    });
}

fn place(town: &Town, date: Date, o: &Out) -> String {
    let what = match o.venue {
        Venue::Restaurant => "restaurant",
        Venue::Hotel => "hotel",
        Venue::Pub if town.dry => "café",
        Venue::Pub => "pub",
        _ => "",
    };
    let name = town.venue_name(o.venue, date, o.house);
    if what.is_empty() {
        name.to_string()
    } else {
        format!("{name} (a {what})")
    }
}

fn part_of_day(minute: u16) -> &'static str {
    if minute < 17 * 60 {
        "this afternoon"
    } else {
        "tonight"
    }
}

/// Outings of today worth a word, still to come or not over for a while.
fn worth_a_word(world: &World, career: &Career, town: &Town) -> Vec<Out> {
    let now = agenda::minute(career);
    let friends = friends(world, career);
    let social = |v| matches!(v, Venue::Restaurant | Venue::Hotel | Venue::Pub | Venue::GolfClub);
    let mut all = around::on(world, career, town, career.date);
    all.retain(|o| social(o.venue) && o.until > now + 60 && !friends.iter().any(|(f, _)| *f == o.who));
    all.retain(|o| !career.city.plans.tips.iter().any(|t| t.date == career.date && t.who == o.who));
    all
}

/// The morning's news. Called once a day.
pub(super) fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    career.city.plans.tips.retain(|t| t.date.days_until(today) < 7);
    let Some(town) = town_now(world, career).filter(|_| agenda::active(career)) else { return };
    let mut rng = dice(career, &format!("tip/{today}"));
    a_friend_tells(world, career, &town, rng.chance(f64::from(FRIEND_TELLS())));
    if !rng.chance(f64::from(TIPS()) / 7.0) || !room(career) {
        return;
    }
    let outings = worth_a_word(world, career, &town);
    let tellers = tellers(world, career);
    if outings.is_empty() || tellers.is_empty() {
        return;
    }
    let weights: Vec<f64> = outings.iter().map(|o| weight(world, o)).collect();
    let o = &outings[rng.weighted_index(&weights)];
    let by = *rng.pick(&tellers);
    note(career, &town, o, Some(by), talk::name(world, career, by), !rng.chance(reliable(Some(by))));
    let (name, role) = (talk::name(world, career, o.who), agenda::short_role_of(world, career, o.who));
    let body = format!("I heard that {name} ({role}) will be at {} {}. It may be a good moment to say hello.", place(&town, today, o), part_of_day(o.from));
    career.message(&talk::name(world, career, by), "Somebody is in town", body);
}

/// The people who hear things: the staff, agents and reporters who do not dislike the player.
fn tellers(world: &World, career: &Career) -> Vec<Who> {
    let hears = |r| matches!(r, StaffRole::AssistantManager | StaffRole::DirectorOfFootball | StaffRole::ChiefScout | StaffRole::Coach);
    let mut all: Vec<Who> = world.club_staff(career.club_id).filter(|s| hears(s.role)).take(4).map(|s| Who::Staff(s.id)).collect();
    all.extend(whereabouts::relevant_agents(world, career).into_iter().take(3).map(Who::Agent));
    all.extend(whereabouts::club_press_pack(world, career).into_iter().take(3).map(Who::Journalist));
    // The player is not on the staff list, but a director who plays sits in the director's chair.
    all.retain(|w| trust(world, career, *w) >= 0 && !(career.seat.director && is_director(world, *w)));
    all
}

fn is_director(world: &World, who: Who) -> bool {
    matches!(who, Who::Staff(id) if world.staff.iter().any(|s| s.id == id && s.role == StaffRole::DirectorOfFootball))
}

/// A friend who goes out today may say where.
fn a_friend_tells(world: &World, career: &mut Career, town: &Town, in_the_mood: bool) {
    let friends = friends(world, career);
    if friends.is_empty() || !in_the_mood {
        return;
    }
    let today = career.date;
    let now = agenda::minute(career);
    let told = |w: Who| career.city.plans.tips.iter().any(|t| t.by == Some(w) && t.who == w && t.date.days_until(today) < FRIEND_AGAIN);
    let mut out = around::on(world, career, town, today);
    out.retain(|o| o.until > now + 60 && friends.iter().any(|(f, _)| *f == o.who) && !told(o.who));
    let Some(o) = out.into_iter().next() else { return };
    let name = talk::name(world, career, o.who);
    note(career, town, &o, Some(o.who), name.clone(), false);
    let body =
        format!("I am at {} {}, from about {}. Come and say hello if you are around.", place(town, today, &o), part_of_day(o.from), agenda::clock(o.from));
    career.message(&name, "I am out in town today", body);
}

/// What the player picks up at a bar, a table or in the clubhouse.
pub(super) fn overhear(world: &World, career: &mut Career, town: &Town, venue: Venue) -> Option<String> {
    let now = agenda::minute(career);
    let mut rng = dice(career, &format!("overhear/{}/{venue:?}", career.date));
    if !rng.chance(0.3) || !room(career) {
        return None;
    }
    let inside = career.city.inside.as_ref().map(|i| (i.venue, i.house));
    let mut outings = worth_a_word(world, career, town);
    // Time enough to get there, and not somebody in this room.
    outings.retain(|o| o.from <= now + 180 && inside != Some((o.venue, o.house)));
    if outings.is_empty() {
        return None;
    }
    let weights: Vec<f64> = outings.iter().map(|o| weight(world, o)).collect();
    let o = &outings[rng.weighted_index(&weights)];
    let by = match venue {
        Venue::Pub if town.dry => "the waiter",
        Venue::Pub => "the barman",
        Venue::GolfClub => "the club secretary",
        Venue::Hotel => "the porter",
        _ => "the waiter",
    };
    note(career, town, o, None, by.into(), !rng.chance(reliable(None)));
    let (name, role) = (talk::name(world, career, o.who), agenda::short_role_of(world, career, o.who));
    let is = if o.from <= now { "is" } else { "will be" };
    Some(format!("T{} tells you that {name} ({role}) {is} at {} {}.", &by[1..], place(town, career.date, o), part_of_day(o.from)))
}

// ------------------------------------------------------------ on the city page

#[derive(Debug, Clone, Serialize)]
pub struct TipView {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub venue: Venue,
    pub place: String,
    /// "around 19:30".
    pub when: String,
    pub by: String,
    /// They said it about themselves.
    pub friend: bool,
}

pub(super) fn views(world: &World, career: &Career, town: &Town) -> Vec<TipView> {
    let view = |t: &Tip| TipView {
        who: t.who,
        name: talk::name(world, career, t.who),
        role: agenda::short_role_of(world, career, t.who),
        venue: t.venue,
        place: town.venue_name(t.venue, t.date, t.house).to_string(),
        when: format!("around {}", agenda::clock(t.from)),
        by: t.by_name.clone(),
        friend: t.by == Some(t.who),
    };
    open(career, &town.key).map(view).collect()
}

// ------------------------------------------------------------ the press

/// How much a reporter wants a story like this, from 0 to 1. It depends on who they are.
fn appetite(world: &World, career: &Career, reporter: Id) -> f64 {
    let Some(j) = world.journalists.iter().find(|j| j.id == reporter) else { return 0.0 };
    let known = |v: u8| if v == 0 { 50.0 } else { f64::from(v) };
    let nature = (known(j.sensationalism) + 100.0 - known(j.discretion)) / 200.0;
    // Somebody who trusts the player asks first.
    let loyal = if trust(world, career, Who::Journalist(reporter)) >= FRIEND() { 0.5 } else { 1.0 };
    nature * loyal
}

/// How much the papers would like to read that the player met somebody, from 0 to 1. `None` when nobody cares.
fn interest(world: &World, career: &Career, who: Who) -> Option<f64> {
    let club = elsewhere(world, career, who);
    let manager = matches!(who, Who::Staff(id) if world.staff.iter().any(|s| s.id == id && s.role == StaffRole::Manager));
    Some(match who {
        _ if rival(world, career, club) => 1.0,
        Who::Player(_) if club.is_some() => 0.8,
        Who::Agent(_) => 0.6,
        _ if club.is_none() => return None,
        _ if manager => 0.6,
        _ => 0.4,
    })
}

fn rival(world: &World, career: &Career, club: Option<Id>) -> bool {
    club.and_then(|c| world.club(c)).is_some_and(|c| c.rival_ids.contains(&career.club_id))
}

/// The reporter who is in the same place today when the player sits down with `who`, and the dice for what comes of it.
/// Hotels and golf clubs keep their guests to themselves.
fn near(world: &World, career: &Career, venue: Venue, who: Who) -> Option<(Id, Rng)> {
    let hears = match venue {
        Venue::Restaurant => 0.35,
        Venue::Pub => 0.5,
        _ => return None,
    };
    interest(world, career, who)?;
    let mut rng = dice(career, &format!("seen/{}/{}", career.date, who.key()));
    let pack = whereabouts::club_press_pack(world, career);
    if pack.is_empty() || !rng.chance(hears) {
        return None;
    }
    Some((*rng.pick(&pack), rng))
}

/// The reporter who would see the player with `who` here today.
pub(super) fn watcher(world: &World, career: &Career, venue: Venue, who: Who) -> Option<Id> {
    near(world, career, venue, who).map(|(reporter, _)| reporter)
}

/// The player sits in a public place with somebody whom the papers would like to read about.
pub(super) fn seen(world: &World, career: &mut Career, town: &Town, venue: Venue, house: u8, who: Who) -> Option<String> {
    let interest = interest(world, career, who)?;
    let (reporter, mut rng) = near(world, career, venue, who)?;
    if career.city.inside.as_ref().is_some_and(|i| i.quiet) {
        return None;
    }
    let club = elsewhere(world, career, who);
    let rival = rival(world, career, club);
    let paper = talk::name(world, career, Who::Journalist(reporter));
    if !rng.chance(appetite(world, career, reporter) * interest) {
        return Some(format!("{paper} sits two tables away, nods, and leaves you to it. That one does not write about private evenings."));
    }
    let (name, me) = (talk::name(world, career, who), talk::name(world, career, Who::User));
    let players: Vec<Id> = match who {
        Who::Player(id) => vec![id],
        Who::Agent(id) => super::clients(world, career, id).into_iter().take(1).collect(),
        _ => vec![],
    };
    let with = match who {
        Who::Agent(_) => {
            format!("the agent {name}{}", players.first().map_or_else(String::new, |p| format!(", who looks after {}", super::player_name(world, *p))))
        }
        _ => format!("{name} of {}", club.and_then(|c| world.club(c)).map_or("another club", |c| c.name.as_str())),
    };
    let ask = match who {
        Who::Player(_) => " Is a transfer on the way?",
        Who::Agent(_) => "",
        _ => " What did they have to talk about?",
    };
    papers(world, career, Some(reporter), &format!("{me} was seen at {} with {with}.{ask}", town.venue_name(venue, career.date, house)), players);
    if club.is_some() {
        relations::adjust(career, who, Who::User, -1, 0, 0);
    }
    let angry = if rival {
        supporters::nudge_fan_mood(career, -2);
        " The fans will not like whom you were with."
    } else {
        ""
    };
    Some(format!("On the way out you pass {paper}, who smiles and writes something down. It will be in the papers.{angry}"))
}
