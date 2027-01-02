//! Appointments: the main way to meet somebody in town.
//!
//! The player picks a person, a place and a time. They say yes or no, or name
//! another evening. An appointment is an entry in the diary (`Entry::meet`), so
//! Continue leads to it like to anything else that is planned. People also ask
//! the player.
//!
//! The player's own people nearly always come. Somebody from another club needs
//! a reason: that they have met, that they trust the player, or that a friend
//! of the player introduces them.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::around::{self, dice};
use super::{elsewhere, friends, hints, of_club, owner_of, run, town_now, trust, Errand, Inside, Table, Town, Venue, COLD, FRIEND, OWNER_GOLF};
use crate::career::agenda::{self, Entry, Kind, Place, Status};
use crate::career::{travel, Career};
use crate::date::Date;
use crate::model::{Id, SquadRole, StaffRole, World};
use crate::rng::hash_str;
use crate::talk::{self, relations, whereabouts, Who};

/// How long people wait for the player.
pub(crate) const PATIENCE: u16 = 45;
/// Days ahead for which people make plans.
const AHEAD: i64 = 7;
/// Days before somebody who said no can be asked again: the player's own people and friends, and others.
const ASK_AGAIN: [i64; 2] = [3, 14];
/// Days in which another evening with the same person from another club is a lot.
const LATELY: i64 = 10;
/// Trust from which an agent introduces a client.
const AGENT_HELPS: i8 = 20;

/// Where in town an appointment is.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Meet {
    pub venue: Venue,
    pub house: u8,
}

/// Somebody asks the player, or answers with another evening. Saved with the career.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Invitation {
    pub id: u32,
    pub who: Who,
    pub venue: Venue,
    /// The club that stands for the town, when it is not the player's own.
    #[serde(default)]
    pub club: Option<Id>,
    pub date: Date,
    pub minute: u16,
    pub sent: Date,
    /// It is an answer to the player.
    #[serde(default)]
    pub answer: bool,
}

/// Saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Plans {
    pub invitations: Vec<Invitation>,
    pub next_id: u32,
    /// Who said no, and when.
    pub refused: Vec<(Who, Date)>,
    pub tips: Vec<hints::Tip>,
}

/// What the player asks.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Ask {
    pub who: Who,
    pub venue: Venue,
    #[serde(default)]
    pub club: Option<Id>,
    pub date: Date,
    /// `None`: right now, where the player is.
    #[serde(default)]
    pub minute: Option<u16>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Yes,
    /// They named another evening. It waits with the invitations.
    Other,
    No,
}

#[derive(Debug, Clone, Serialize)]
pub struct Answer {
    pub reply: Reply,
    pub text: String,
    /// The invitation to accept, for `Reply::Other`.
    pub invitation: Option<u32>,
}

/// The four places to meet somebody.
pub(super) const PLACES: [Venue; 4] = [Venue::Restaurant, Venue::Pub, Venue::Hotel, Venue::GolfClub];

fn hours_for(venue: Venue) -> &'static [u16] {
    match venue {
        Venue::Restaurant => &[12 * 60 + 30, 19 * 60, 20 * 60 + 30],
        Venue::Pub => &[17 * 60 + 30, 20 * 60],
        Venue::GolfClub => &[10 * 60, 14 * 60],
        _ => &[12 * 60, 16 * 60, 20 * 60],
    }
}

/// What makes the place the right one.
fn about(venue: Venue) -> &'static str {
    match venue {
        Venue::Restaurant => "A meal, and time to talk. Reporters may see you.",
        Venue::Pub => "Relaxed and cheap. Fans will see you.",
        Venue::GolfClub => "The longest talk. Members only.",
        _ => "Quiet and private. Nobody sees you.",
    }
}

fn label(world: &World, career: &Career, venue: Venue, who: Who) -> String {
    let what = match venue {
        Venue::Restaurant => "Meal",
        Venue::Pub => "Drink",
        Venue::GolfClub => "Golf",
        _ => "Quiet talk",
    };
    format!("{what} with {}", talk::name(world, career, who))
}

/// "today at 19:30", "on Friday at 19:30".
fn when(today: Date, date: Date, minute: u16) -> String {
    const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let at = agenda::clock(minute);
    match today.days_until(date) {
        0 => format!("today at {at}"),
        1 => format!("tomorrow at {at}"),
        2..=6 => format!("on {} at {at}", DAYS[usize::from(date.weekday()) % 7]),
        _ => format!("on {} at {at}", super::day(date)),
    }
}

/// The town of an appointment: `None` stands for the club's own.
fn town_of(world: &World, career: &Career, club: Option<Id>) -> Option<Town> {
    of_club(world, club.unwrap_or(career.club_id))
}

// ------------------------------------------------------------ who, where and when

/// Whether this is a place for the two of them. The club's own players do not play golf with the player.
pub(super) fn suits(world: &World, career: &Career, who: Who, venue: Venue) -> bool {
    match venue {
        Venue::GolfClub => matches!(who, Who::Staff(_) | Who::Owner(_)) || elsewhere(world, career, who).is_some(),
        _ => PLACES.contains(&venue),
    }
}

/// The club that stands for the town they live in, when that is another town.
fn lives_away(world: &World, career: &Career, who: Who) -> Option<Id> {
    let club = elsewhere(world, career, who)?;
    let key = |c| of_club(world, c).map(|t| t.key);
    (key(club) != key(career.club_id)).then_some(club)
}

/// What is known about somebody's days.
struct Calendar {
    who: Who,
    /// The club's match days.
    matches: BTreeSet<Date>,
    own: bool,
}

impl Calendar {
    fn new(world: &World, career: &Career, who: Who) -> Calendar {
        let club = talk::club_of(world, career, who);
        let plays = |f: &&crate::career::Fixture| club.is_some_and(|c| f.home == c || f.away == c);
        let matches = career.season.fixtures.iter().filter(plays).map(|f| f.date).collect();
        Calendar { who, matches, own: elsewhere(world, career, who).is_none() }
    }

    /// Why they cannot come then, from what everybody can know.
    fn free(&self, career: &Career, venue: Venue, date: Date, minute: u16) -> Result<(), String> {
        let working_day = date.weekday() < 5;
        let owner = matches!(self.who, Who::Owner(_));
        let why = if self.matches.contains(&date) {
            "They have a match that day."
        } else if around::on_duty(career, self.who, date) {
            "They are away with the national team."
        } else if self.matches.contains(&date.add_days(1)) && minute >= 17 * 60 && !owner {
            "They have a match the next day."
        } else if working_day && matches!(self.who, Who::Player(_) | Who::Staff(_)) && minute < 14 * 60 {
            "They are at training."
        } else if working_day && owner && minute < 17 * 60 {
            "They are away on business."
        } else if venue == Venue::GolfClub && matches!(self.who, Who::Player(id) if career.players.get(&id).is_some_and(|s| s.injury_days > 0)) {
            "They are injured."
        } else if self.own && owner && venue == Venue::GolfClub && golfed(career, self.who, date) {
            "They have played with you in the last two weeks."
        } else {
            return Ok(());
        };
        Err(why.into())
    }

    /// Something of their own that day. They only say so when they are asked.
    fn busy(&self, career: &Career, date: Date) -> bool {
        dice(career, &format!("busy/{date}/{}", self.who.key())).chance(if self.own { 0.12 } else { 0.25 })
    }
}

fn golfed(career: &Career, who: Who, date: Date) -> bool {
    career.city.visits.iter().any(|v| v.venue == Venue::GolfClub && v.who == Some(who) && v.date.days_until(date) < OWNER_GOLF)
}

fn appointments(career: &Career) -> impl Iterator<Item = &Entry> {
    career.agenda.entries.iter().filter(|e| e.kind == Kind::Appointment)
}

/// The appointment that is going on: the player and the other person have met, but not sat down yet.
pub(super) fn guest(career: &Career) -> Option<(u32, Who)> {
    let e = appointments(career).find(|e| e.date == career.date && e.status == Status::Planned && e.reached)?;
    Some((e.id, *e.invitees.first()?))
}

/// Where in this town somebody waits for the player today.
pub(super) fn house(world: &World, career: &Career, town: &Town, venue: Venue) -> Option<u8> {
    let here = |e: &&Entry| town_of(world, career, e.club).is_some_and(|t| t.key == town.key);
    let at =
        appointments(career).filter(|e| e.date == career.date && e.status == Status::Planned).filter(here).filter_map(|e| e.meet).find(|m| m.venue == venue)?;
    Some(at.house)
}

/// Whether somebody has an appointment with the player on that day.
pub(super) fn meets(career: &Career, who: Who, date: Date) -> bool {
    appointments(career).any(|e| e.date == date && e.status != Status::Cancelled && e.invitees.contains(&who))
}

/// Whether the diaries of both allow it.
fn fits(world: &World, career: &Career, calendar: &Calendar, venue: Venue, club: Option<Id>, date: Date, minute: u16) -> Result<(), String> {
    agenda::check_time(career, date, minute, Kind::Appointment, false)?;
    if date == career.date {
        let spot = club.map(|c| travel::club_spot(world, c));
        if agenda::minute(career) + agenda::route(world, career, spot.as_ref(), Place::Town).0 > minute + PATIENCE {
            return Err("You cannot get there in time.".into());
        }
    }
    if meets(career, calendar.who, date) {
        return Err("You are already meeting that day.".into());
    }
    calendar.free(career, venue, date, minute)
}

// ------------------------------------------------------------ how likely

/// Who can introduce the player to somebody at another club.
fn introducer(world: &World, career: &Career, who: Who) -> Option<Who> {
    let club = elsewhere(world, career, who)?;
    let friend = friends(world, career).into_iter().find(|(f, c)| *c == club && *f != who).map(|(f, _)| f);
    friend.or_else(|| {
        let Who::Player(id) = who else { return None };
        let agent = Who::Agent(world.player(id)?.agent_id?);
        (trust(world, career, agent) >= AGENT_HELPS).then_some(agent)
    })
}

/// How likely a yes is, and why.
fn odds(world: &World, career: &Career, who: Who, venue: Venue, club: Option<Id>) -> (f64, Vec<String>) {
    let feels = trust(world, career, who);
    let mut why = Vec::new();
    if feels < COLD {
        return (0.02, vec!["They do not want to be seen with you.".into()]);
    }
    let Some(theirs) = elsewhere(world, career, who) else {
        let low = matches!(who, Who::Player(id) if career.talk.mood(id) <= -30);
        why.push(match who {
            Who::Agent(_) | Who::Journalist(_) => "Talking to you is part of their job.".to_string(),
            _ if low => "They are unhappy at the moment.".into(),
            _ => "They work with you every day.".into(),
        });
        return ((0.95 + f64::from(feels.min(0)) * 0.02 - if low { 0.25 } else { 0.0 }).clamp(0.05, 0.97), why);
    };
    let mut p = 0.08 + f64::from(feels) * 0.025;
    if feels >= FRIEND() {
        why.push("You are friends.".into());
    } else if relations::warmed_to_user(career, 1).contains(&who) {
        p += 0.12;
        why.push("You have met before.".to_string());
    } else {
        why.push("They do not know you yet.".to_string());
    }
    if world.club(theirs).is_some_and(|c| c.rival_ids.contains(&career.club_id)) {
        why.push("They work for a rival.".into());
    }
    if let Some(by) = introducer(world, career, who).filter(|_| feels < FRIEND()) {
        p += 0.3;
        why.push(format!("{} can introduce you.", talk::name(world, career, by)));
    }
    match venue {
        Venue::Hotel | Venue::GolfClub => {
            p += 0.08;
            why.push("Nobody will see you together there.".into());
        }
        Venue::Pub => {
            p -= 0.05;
            why.push("Everybody will see you together there.".into());
        }
        _ => {}
    }
    if club.is_none() && lives_away(world, career, who).is_some() {
        p -= if feels >= FRIEND() { 0.1 } else { 0.25 };
        why.push("They would have to travel to you.".into());
    }
    if career.city.visits.iter().any(|v| v.who == Some(who) && v.date.days_until(career.date) < LATELY) {
        p -= 0.3;
        why.push("You have seen each other only days ago.".into());
    }
    (p.clamp(0.02, 0.97), why)
}

/// Why somebody cannot be asked at all now.
fn hopeless(world: &World, career: &Career, who: Who) -> Option<String> {
    let close = elsewhere(world, career, who).is_none() || trust(world, career, who) >= FRIEND();
    let wait = ASK_AGAIN[usize::from(!close)];
    if let Some((_, d)) = career.city.plans.refused.iter().find(|(w, d)| *w == who && d.days_until(career.date) < wait) {
        return Some(format!("They have just said no. You can ask again {}.", super::day(d.add_days(wait))));
    }
    career.city.plans.invitations.iter().any(|i| i.who == who).then(|| "They are waiting for your answer to another evening.".into())
}

// ------------------------------------------------------------ the page to ask on

/// Somebody the player can ask.
#[derive(Debug, Clone, Serialize)]
pub struct Contact {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub group: &'static str,
}

/// The people the player can ask: those they know, or anybody in football whose name or club has `text` in it.
pub fn contacts(world: &World, career: &Career, text: &str) -> Vec<Contact> {
    if !agenda::active(career) {
        return vec![];
    }
    let mut all: Vec<(&'static str, Who)> = friends(world, career).into_iter().map(|(w, _)| ("Friends", w)).collect();
    let met = relations::warmed_to_user(career, 1).into_iter().filter(|w| elsewhere(world, career, *w).is_some());
    all.extend(met.map(|w| ("People you have met", w)));
    all.extend(world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior).map(|p| ("Your players", Who::Player(p.id))));
    if !career.seat.owner {
        all.push(("Your staff", owner_of(world, career)));
    }
    let mine = |s: &&crate::model::Staff| !(career.seat.manager && s.role == StaffRole::Manager) && s.role != StaffRole::NationalCoach;
    all.extend(world.club_staff(career.club_id).filter(mine).map(|s| ("Your staff", Who::Staff(s.id))));
    all.extend(world.club_board(career.club_id).map(|s| ("Your staff", Who::Staff(s.id))));
    all.extend(whereabouts::relevant_agents(world, career).into_iter().take(20).map(|a| ("Agents and reporters", Who::Agent(a))));
    all.extend(whereabouts::club_press_pack(world, career).into_iter().map(|j| ("Agents and reporters", Who::Journalist(j))));
    let find = fold(text);
    if find.chars().count() >= 3 {
        all.extend(strangers(world, career, &find).into_iter().map(|w| ("Other clubs", w)));
    }
    let mut seen = BTreeSet::new();
    all.retain(|(_, w)| seen.insert(w.key()));
    all.into_iter()
        .map(|(group, who)| Contact { who, name: talk::name(world, career, who), role: agenda::short_role_of(world, career, who), group })
        .filter(|c| c.group == "Other clubs" || find.is_empty() || fold(&c.name).contains(&find) || fold(&c.role).contains(&find))
        .collect()
}

/// Lower case and without the usual accents, so "odegaard" finds Ødegaard.
fn fold(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ì'..='ï' | 'ī' | 'ı' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ś' | 'š' | 'ş' | 'ș' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            'ł' => 'l',
            'ğ' => 'g',
            'đ' | 'ď' => 'd',
            'ť' | 'ţ' | 'ț' => 't',
            'ř' => 'r',
            c => c,
        })
        .collect()
}

/// Owners, managers, directors of football and players of other clubs, best known first.
fn strangers(world: &World, career: &Career, find: &str) -> Vec<Who> {
    const MOST: usize = 40;
    let clubs: std::collections::BTreeMap<Id, (bool, u8)> =
        world.clubs.iter().filter(|c| c.id != career.club_id && !c.is_reserve_team()).map(|c| (c.id, (fold(&c.name).contains(find), c.reputation))).collect();
    let is = |club: Option<Id>, name: String| club.and_then(|c| clubs.get(&c)).filter(|(hit, _)| *hit || fold(&name).contains(find)).map(|(_, fame)| *fame);
    let mut all: Vec<(u8, u8, Who)> = Vec::new();
    for s in world.staff.iter().filter(|s| matches!(s.role, StaffRole::Manager | StaffRole::DirectorOfFootball)) {
        all.extend(is(s.club_id, s.person.full_name()).map(|fame| (u8::from(s.role != StaffRole::Manager), fame, Who::Staff(s.id))));
    }
    for c in &world.clubs {
        all.extend(
            world.owner(c.owner_id).and_then(|o| is(Some(c.id), talk::name(world, career, Who::Owner(o.id)))).map(|fame| (1, fame, Who::Owner(c.owner_id))),
        );
    }
    for p in world.players.iter().filter(|p| p.squad == SquadRole::Senior && world.age(&p.person) >= 18) {
        all.extend(is(p.club_id, p.person.full_name()).map(|_| (2, p.ability, Who::Player(p.id))));
    }
    all.sort_by_key(|(rank, fame, who)| (*rank, std::cmp::Reverse(*fame), who.key()));
    all.truncate(MOST);
    all.into_iter().map(|(_, _, w)| w).collect()
}

/// The page to ask one person: where, when and how likely they are to come.
#[derive(Debug, Clone, Serialize)]
pub struct Form {
    pub who: Who,
    pub name: String,
    pub role: String,
    pub venue: Venue,
    pub venues: Vec<VenueChoice>,
    /// The town, by its club. One entry when there is nothing to choose.
    pub club: Option<Id>,
    pub towns: Vec<TownChoice>,
    pub days: Vec<DayChoice>,
    /// 0 (very unlikely) to 3 (nearly certain).
    pub chance: u8,
    pub chance_text: &'static str,
    pub reasons: Vec<String>,
    /// Why they cannot be asked at all.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VenueChoice {
    pub venue: Venue,
    pub title: &'static str,
    pub note: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct TownChoice {
    pub club: Option<Id>,
    pub name: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DayChoice {
    pub date: Date,
    pub label: String,
    /// Why no time of the day works.
    pub why: Option<String>,
    pub times: Vec<TimeChoice>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TimeChoice {
    /// `None`: now.
    pub minute: Option<u16>,
    pub label: String,
    pub why: Option<String>,
}

pub fn form(world: &World, career: &Career, who: Who, venue: Option<Venue>, club: Option<Id>, own_town: bool) -> Result<Form, String> {
    let home = super::home_town(world, career)?;
    known(world, career, who)?;
    let away = lives_away(world, career, who);
    let friend = trust(world, career, who) >= FRIEND();
    // Friends come to the player. For others it is easier when the player comes to them.
    let club = if own_town || away.is_none() { None } else { club.or(away).filter(|_| club.is_some() || !friend) };
    let town = town_of(world, career, club).ok_or("No such town.")?;
    let venue = venue.filter(|v| suits(world, career, who, *v)).unwrap_or(Venue::Restaurant);
    let calendar = Calendar::new(world, career, who);
    let days = (0..AHEAD).map(|d| {
        let date = career.date.add_days(d);
        let mut times: Vec<TimeChoice> = hours_for(venue)
            .iter()
            .map(|&m| TimeChoice { minute: Some(m), label: agenda::clock(m), why: fits(world, career, &calendar, venue, club, date, m).err() })
            .collect();
        if d == 0 && at_once(world, career, who, venue, club).is_ok() {
            times.insert(0, TimeChoice { minute: None, label: "Now".into(), why: None });
        }
        let why = times.iter().all(|t| t.why.is_some()).then(|| times.last().and_then(|t| t.why.clone())).flatten();
        let label = match d {
            0 => "Today".to_string(),
            1 => "Tomorrow".into(),
            _ => super::day(date).split(' ').take(2).collect::<Vec<_>>().join(" "),
        };
        DayChoice { date, label, why, times }
    });
    let days = days.collect();
    let (p, reasons) = odds(world, career, who, venue, club);
    let chance = [0.2, 0.45, 0.75].iter().filter(|x| p >= **x).count() as u8;
    let mut towns = vec![TownChoice { club: None, name: home.name, note: if away.is_some() { "They travel to you" } else { "Your town" }.into() }];
    if let Some(theirs) = away {
        let journey = travel::journey(&agenda::home(world, career), &travel::club_spot(world, theirs));
        let name = of_club(world, theirs).map_or_else(String::new, |t| t.name);
        towns.push(TownChoice { club: away, name, note: format!("You travel {} {}", travel::duration(journey.minutes), journey.mode.word()) });
    }
    Ok(Form {
        who,
        name: talk::name(world, career, who),
        role: agenda::short_role_of(world, career, who),
        venue,
        venues: PLACES
            .into_iter()
            .filter(|v| suits(world, career, who, *v))
            .map(|v| VenueChoice { venue: v, title: v.title(town.dry), note: about(v) })
            .collect(),
        club,
        towns,
        days,
        chance,
        chance_text: ["Very unlikely", "Probably not", "Could go either way", "Very likely"][usize::from(chance)],
        reasons,
        blocked: hopeless(world, career, who),
    })
}

/// Whether there is such a person to ask.
fn known(world: &World, career: &Career, who: Who) -> Result<(), String> {
    let there = match who {
        Who::Player(_) | Who::Staff(_) | Who::Owner(_) => talk::club_of(world, career, who).is_some() && !(career.seat.owner && who == owner_of(world, career)),
        Who::Agent(id) => world.agents.iter().any(|a| a.id == id),
        Who::Journalist(id) => world.journalists.iter().any(|j| j.id == id),
        _ => false,
    };
    there.then_some(()).ok_or_else(|| "You cannot meet them in town.".into())
}

/// Whether they could come straight away: the player's own people, and friends who live here.
fn at_once(world: &World, career: &Career, who: Who, venue: Venue, club: Option<Id>) -> Result<(), String> {
    let now = agenda::minute(career);
    let (opens, closes) = venue.hours();
    if agenda::place(career) != Place::Town || !(opens..closes).contains(&(now + 60)) || now + 60 > agenda::DAY_END {
        return Err("There is no time for that now.".into());
    }
    let here = town_now(world, career).ok_or("There is nothing to do here.")?;
    if club.is_some() || of_club(world, career.club_id).is_none_or(|t| t.key != here.key) {
        return Err("They are not in this town.".into());
    }
    if elsewhere(world, career, who).is_some() {
        if trust(world, career, who) < FRIEND() || lives_away(world, career, who).is_some() {
            return Err("They need more notice.".into());
        }
    } else if !matches!(who, Who::Owner(_)) {
        whereabouts::can_summon(world, career, who)?;
    }
    if appointments(career).any(|e| e.date == career.date && e.status == Status::Planned && e.start() < now + Kind::Appointment.minutes()) {
        return Err("You have another appointment.".into());
    }
    if meets(career, who, career.date) {
        return Err("You are already meeting today.".into());
    }
    Calendar::new(world, career, who).free(career, venue, career.date, now)
}

// ------------------------------------------------------------ asking and answering

/// Asks somebody. The answer comes at once.
pub fn ask(world: &World, career: &mut Career, ask: Ask) -> Result<Answer, String> {
    super::home_town(world, career)?;
    let Ask { who, venue, club, date, minute } = ask;
    known(world, career, who)?;
    if !suits(world, career, who, venue) {
        return Err("That is not a place for the two of you.".into());
    }
    if club.is_some() && club != lives_away(world, career, who) {
        return Err("They do not live there.".into());
    }
    if let Some(why) = hopeless(world, career, who) {
        return Err(why);
    }
    let calendar = Calendar::new(world, career, who);
    match minute {
        Some(m) if !hours_for(venue).contains(&m) || !(0..AHEAD).contains(&career.date.days_until(date)) => {
            return Err("People do not make plans for that time.".into());
        }
        Some(m) => fits(world, career, &calendar, venue, club, date, m)?,
        None => at_once(world, career, who, venue, club)?,
    }
    let name = talk::name(world, career, who);
    let (p, _) = odds(world, career, who, venue, club);
    // The same answer all day, whatever place the player offers.
    if !dice(career, &format!("ask/{}/{}", career.date, who.key())).chance(p) {
        career.city.plans.refused.push((who, career.date));
        let text = match trust(world, career, who) {
            t if t < 0 => format!("{name} says no, and does not say why."),
            t if t >= FRIEND() || elsewhere(world, career, who).is_none() => format!("{name} thanks you, but would rather not this week."),
            _ if introducer(world, career, who).is_some() => format!("{name} is polite, but says no. Not everybody has time for a new face."),
            _ => format!("{name} does not know you well enough. It helps to have met, or to have a friend who introduces you."),
        };
        return Ok(Answer { reply: Reply::No, text, invitation: None });
    }
    let Some(m) = minute else {
        let id = book(world, career, who, venue, club, date, None)?;
        let e = appointments(career).find(|e| e.id == id).cloned().ok_or("Nothing planned with that id.")?;
        agenda::spend_talk(career, 10);
        return Ok(Answer { reply: Reply::Yes, text: meet(world, career, &e), invitation: None });
    };
    if calendar.busy(career, date) {
        let Some((date, m)) = next_free(world, career, &calendar, venue, club, date, m) else {
            return Ok(Answer { reply: Reply::No, text: format!("{name} would like to, but has no time in the next days."), invitation: None });
        };
        let id = invite(career, Invitation { id: 0, who, venue, club, date, minute: m, sent: career.date, answer: true });
        let text = format!("{name} has something else that day. \"How about {}?\"", when(career.date, date, m).trim_start_matches("on "));
        return Ok(Answer { reply: Reply::Other, text, invitation: Some(id) });
    }
    book(world, career, who, venue, club, date, minute)?;
    Ok(Answer { reply: Reply::Yes, text: format!("{name} says yes. You meet {}.", when(career.date, date, m)), invitation: None })
}

fn next_free(world: &World, career: &Career, calendar: &Calendar, venue: Venue, club: Option<Id>, date: Date, minute: u16) -> Option<(Date, u16)> {
    let mut hours: Vec<u16> = hours_for(venue).to_vec();
    hours.sort_by_key(|h| h.abs_diff(minute));
    (1..=AHEAD)
        .map(|d| date.add_days(d))
        .filter(|d| !calendar.busy(career, *d))
        .find_map(|d| hours.iter().find(|h| fits(world, career, calendar, venue, club, d, **h).is_ok()).map(|h| (d, *h)))
}

fn invite(career: &mut Career, invitation: Invitation) -> u32 {
    let plans = &mut career.city.plans;
    plans.next_id += 1;
    let id = plans.next_id;
    plans.invitations.push(Invitation { id, ..invitation });
    id
}

/// The player answers an invitation.
pub fn answer(world: &World, career: &mut Career, id: u32, yes: bool) -> Result<String, String> {
    super::home_town(world, career)?;
    let i = career.city.plans.invitations.iter().find(|i| i.id == id).cloned().ok_or("That invitation is no longer open.")?;
    let name = talk::name(world, career, i.who);
    if yes {
        let calendar = Calendar::new(world, career, i.who);
        fits(world, career, &calendar, i.venue, i.club, i.date, i.minute)?;
        book(world, career, i.who, i.venue, i.club, i.date, Some(i.minute))?;
    }
    career.city.plans.invitations.retain(|o| o.id != id);
    Ok(if yes { format!("You meet {name} {}.", when(career.date, i.date, i.minute)) } else { format!("You tell {name} that it does not suit you.") })
}

fn book(world: &World, career: &mut Career, who: Who, venue: Venue, club: Option<Id>, date: Date, minute: Option<u16>) -> Result<u32, String> {
    let town = town_of(world, career, club).ok_or("No such town.")?;
    let house = (hash_str(&format!("table/{date}/{}", who.key())) >> 12) as u8 % town.houses(venue);
    let label = label(world, career, venue, who);
    let id = agenda::book_appointment(career, who, Meet { venue, house }, club, date, minute, label)?;
    agenda::arrange_travel(world, career);
    Ok(id)
}

// ------------------------------------------------------------ the appointment itself

/// The player and the other person are both there.
pub(crate) fn meet(world: &World, career: &mut Career, e: &Entry) -> String {
    let (Some(&who), Some(at), Some(town)) = (e.invitees.first(), e.meet, town_of(world, career, e.club)) else { return String::new() };
    let until = (agenda::minute(career) + 180).min(agenda::DAY_END);
    career.city.inside = Some(Inside { date: career.date, town: town.key.clone(), venue: at.venue, house: at.house, quiet: false });
    let doing = "Here to meet you".to_string();
    career.talk.summons.insert(who.key(), talk::SummonOverride { date: career.date, place: Place::Town, until, doing, town: Some(town.key.clone()) });
    if let Some(x) = career.agenda.entries.iter_mut().find(|x| x.id == e.id) {
        (x.reached, x.announced) = (true, true);
    }
    format!(
        "{} is waiting for you at {}. It is {}.",
        talk::name(world, career, who),
        town.venue_name(at.venue, e.date, at.house),
        agenda::clock(agenda::minute(career))
    )
}

/// The two sit down (or play) without the player choosing how.
pub(crate) fn sit_down(world: &mut World, career: &mut Career, id: u32) -> String {
    let Some(e) = appointments(career).find(|e| e.id == id && e.status == Status::Planned).cloned() else { return String::new() };
    let (Some(&who), Some(at)) = (e.invitees.first(), e.meet) else { return String::new() };
    if !agenda::people_at(world, career, Place::Town).contains(&who) || agenda::place(career) != Place::Town {
        return stood_up(world, career, &e);
    }
    let usual = match at.venue {
        Venue::Restaurant => vec![Errand::Meal { table: Table::Dinner, who }, Errand::Meal { table: Table::Coffee, who }],
        Venue::Pub => vec![Errand::Drink { who }],
        Venue::GolfClub => vec![Errand::Golf { who }],
        _ => vec![Errand::Lounge { who }],
    };
    for errand in usual {
        if let Ok(text) = run(world, career, errand) {
            return text;
        }
    }
    // No money or no time for more.
    agenda::spend_talk(career, 20);
    relations::adjust(career, who, Who::User, 1, 0, 0);
    let text = format!("You and {} only have time for a short talk.", talk::name(world, career, who));
    agenda::finish(career, id, Status::Done, text.clone());
    text
}

/// The player did not come, or left before anything was said.
pub(crate) fn stood_up(world: &World, career: &mut Career, e: &Entry) -> String {
    let Some(&who) = e.invitees.first() else { return String::new() };
    relations::adjust(career, who, Who::User, -6, -3, 0);
    let name = talk::name(world, career, who);
    let text = format!("{name} waited for {PATIENCE} minutes and went home. They will remember that.");
    agenda::finish(career, e.id, Status::Missed, text.clone());
    career.message(&name, "Where were you?", format!("I waited for {PATIENCE} minutes. Next time, tell me before I set off."));
    text
}

/// The player calls it off. On the day itself that costs some trust.
pub(crate) fn called_off(world: &World, career: &mut Career, invitees: &[Who], date: Date) -> String {
    let Some(&who) = invitees.first() else { return String::new() };
    let name = talk::name(world, career, who);
    if date > career.date {
        return format!("You tell {name} that it will not work out. There is enough time to make other plans.");
    }
    career.talk.summons.remove(&who.key());
    relations::adjust(career, who, Who::User, -2, 0, 0);
    format!("You call off the evening with {name}. They had kept the time free.")
}

// ------------------------------------------------------------ every day

/// Plans that fall through, and people who ask the player.
pub(super) fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    career.city.plans.refused.retain(|(_, d)| d.days_until(today) < ASK_AGAIN[1]);
    career.city.plans.invitations.retain(|i| i.date > today && i.sent.days_until(today) < 4);
    let coming: Vec<Entry> = appointments(career).filter(|e| e.status == Status::Planned && e.date >= today).cloned().collect();
    for e in coming {
        let (Some(&who), Some(at)) = (e.invitees.first(), e.meet) else { continue };
        let gone = known(world, career, who).is_err() || (e.club.is_some() && lives_away(world, career, who) != e.club);
        if gone || Calendar::new(world, career, who).free(career, at.venue, e.date, e.start()).is_err() {
            agenda::finish(career, e.id, Status::Cancelled, "They had to call it off.".into());
            let body =
                format!("I am sorry, I cannot make it {}. Something has come up at the club. Let us find another evening.", when(today, e.date, e.start()));
            career.message(&talk::name(world, career, who), "I have to call it off", body);
        }
    }
    asked_out(world, career);
}

/// Now and then somebody asks the player to come out.
fn asked_out(world: &World, career: &mut Career) {
    let today = career.date;
    let mut rng = dice(career, &format!("asked/{today}"));
    if !agenda::active(career) || !career.city.plans.invitations.is_empty() || !rng.chance(f64::from(super::INVITES()) / 7.0) {
        return;
    }
    let mut who: Vec<Who> = friends(world, career).into_iter().map(|(w, _)| w).collect();
    // A friend asks more often than somebody the player sees every day.
    if who.is_empty() || rng.chance(0.4) {
        let staff =
            world.club_staff(career.club_id).filter(|s| matches!(s.role, StaffRole::AssistantManager | StaffRole::DirectorOfFootball | StaffRole::Coach));
        who = staff
            .map(|s| Who::Staff(s.id))
            .filter(|w| !(career.seat.manager && matches!(w, Who::Staff(id) if world.staff.iter().any(|s| s.id == *id && s.role == StaffRole::Manager))))
            .collect();
        let senior = world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior);
        who.extend(senior.filter(|p| career.talk.mood(p.id) <= -20 || trust(world, career, Who::Player(p.id)) >= FRIEND()).map(|p| Who::Player(p.id)));
        who.extend(whereabouts::relevant_agents(world, career).into_iter().take(6).map(Who::Agent));
    }
    who.retain(|w| trust(world, career, *w) >= 0 || matches!(w, Who::Player(_)));
    if who.is_empty() {
        return;
    }
    let who = *rng.pick(&who);
    let venue = match who {
        Who::Agent(_) => Venue::Hotel,
        _ => *rng.pick(&PLACES.into_iter().filter(|v| suits(world, career, who, *v)).collect::<Vec<_>>()),
    };
    // They come to the player's town.
    let calendar = Calendar::new(world, career, who);
    let from = today.add_days(rng.range_u32(0, 2).into());
    let evening = hours_for(venue).last().copied().unwrap_or(20 * 60);
    let Some((date, minute)) = next_free(world, career, &calendar, venue, None, from, evening) else { return };
    invite(career, Invitation { id: 0, who, venue, club: None, date, minute, sent: today, answer: false });
    let place = match venue {
        Venue::Restaurant => "for a meal",
        Venue::Pub => "for a drink",
        Venue::GolfClub => "for a round of golf",
        _ => "for a quiet talk at a hotel",
    };
    let body = format!("Are you free {}? I would like to meet you in town {place}. You can answer on the city map.", when(today, date, minute));
    career.message(&talk::name(world, career, who), "Shall we meet?", body);
}

// ------------------------------------------------------------ on the city page

/// An appointment, on the city page.
#[derive(Debug, Clone, Serialize)]
pub struct Planned {
    pub entry: u32,
    pub who: Who,
    pub name: String,
    pub role: String,
    pub venue: Venue,
    pub title: String,
    /// The name of the place, and the town when it is another one.
    pub place: String,
    /// "Today, 19:30".
    pub when: String,
    pub today: bool,
    /// They are here with the player.
    pub together: bool,
    /// Go there, or wait there for them, when the player is in the right town at about the right time.
    pub go: Option<Errand>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Asked {
    pub id: u32,
    pub who: Who,
    pub name: String,
    pub role: String,
    pub venue: Venue,
    pub title: String,
    pub place: String,
    pub when: String,
    pub answer: bool,
}

fn sentence(text: String) -> String {
    let text = text.trim_start_matches("on ").replace(" at ", ", ");
    text.get(..1).map(|c| c.to_uppercase() + &text[1..]).unwrap_or(text)
}

pub(super) fn planned(world: &World, career: &Career) -> Vec<Planned> {
    let here = town_now(world, career).map(|t| t.key);
    let mut all: Vec<&Entry> = appointments(career).filter(|e| e.status == Status::Planned && e.date >= career.date).collect();
    all.sort_by_key(|e| (e.date, e.start()));
    all.into_iter()
        .filter_map(|e| {
            let (&who, at, town) = (e.invitees.first()?, e.meet?, town_of(world, career, e.club)?);
            let near = here.as_ref() == Some(&town.key) && agenda::place(career) == Place::Town;
            let together = e.reached && near && agenda::people_at(world, career, Place::Town).contains(&who);
            let place = town.venue_name(at.venue, e.date, at.house);
            Some(Planned {
                entry: e.id,
                who,
                name: talk::name(world, career, who),
                role: agenda::short_role_of(world, career, who),
                venue: at.venue,
                title: e.title(),
                place: if e.club.is_some() { format!("{place}, {}", town.name) } else { place.to_string() },
                when: sentence(when(career.date, e.date, e.start())),
                today: e.date == career.date,
                together,
                go: (near && !e.reached && in_time(career, e).is_ok()).then_some(Errand::Keep { entry: e.id }),
            })
        })
        .collect()
}

pub(super) fn asked(world: &World, career: &Career) -> Vec<Asked> {
    let card = |i: &Invitation| Asked {
        id: i.id,
        who: i.who,
        name: talk::name(world, career, i.who),
        role: agenda::short_role_of(world, career, i.who),
        venue: i.venue,
        title: label(world, career, i.venue, i.who),
        place: town_of(world, career, i.club).map_or_else(String::new, |t| format!("{}, {}", i.venue.title(t.dry), t.name)),
        when: sentence(when(career.date, i.date, i.minute)),
        answer: i.answer,
    };
    career.city.plans.invitations.iter().map(card).collect()
}

/// Whether it makes sense to go to an appointment now.
fn in_time(career: &Career, e: &Entry) -> Result<(), String> {
    let now = agenda::minute(career);
    if e.date != career.date || now + 180 < e.start() {
        return Err(format!("It is too early. You meet {}.", when(career.date, e.date, e.start())));
    }
    if now > e.start() + PATIENCE {
        return Err("You are too late.".into());
    }
    let first = |o: &&Entry| o.id != e.id && o.date == e.date && o.status == Status::Planned && (now..e.start()).contains(&o.start());
    if let Some(o) = career.agenda.entries.iter().find(first) {
        return Err(format!("{} at {} comes first.", o.title(), agenda::clock(o.start())));
    }
    Ok(())
}

/// Goes from somewhere in town to an appointment, and waits when it is early.
pub(super) fn keep(world: &World, career: &mut Career, id: u32) -> Result<String, String> {
    let e = appointments(career).find(|e| e.id == id && e.status == Status::Planned && !e.reached).cloned().ok_or("Nothing planned with that id.")?;
    let town = town_of(world, career, e.club).ok_or("No such town.")?;
    if town_now(world, career).is_none_or(|t| t.key != town.key) {
        return Err(format!("You meet in {}.", town.name));
    }
    in_time(career, &e)?;
    agenda::go_to_appointment(world, career, &e)
}
