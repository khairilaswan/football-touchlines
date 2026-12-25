//! The calendar: the club's fixtures and the season's key dates, the
//! player's own schedule (press conferences, board meetings, deadlines,
//! deals and sponsor talks), and reminders the player sets. A reminder can
//! stop the game on its day, which also gives "continue until a date".

use serde::{Deserialize, Serialize};

use super::calendar::SeasonDates;
use super::Career;
#[cfg(test)]
use super::FixtureKind;
use crate::date::Date;
use crate::model::{Id, SquadRole, World};

/// Most reminders kept.
const MAX_REMINDERS: usize = 300;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Reminder {
    pub id: u32,
    pub date: Date,
    pub text: String,
    /// Stop the game on this day.
    pub stop: bool,
    #[serde(default)]
    pub fired: bool,
}

/// Saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Diary {
    #[serde(default)]
    pub reminders: Vec<Reminder>,
    #[serde(default)]
    pub next_id: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Match,
    Press,
    Board,
    Window,
    Season,
    Cup,
    Award,
    Contract,
    Transfer,
    Payment,
    Scouting,
    Sponsor,
    Birthday,
    Reminder,
    /// A meeting in the player's planner.
    Meeting,
    /// A visit or other activity in the player's planner.
    Plan,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarEvent {
    pub date: Date,
    pub kind: EventKind,
    pub title: String,
    pub detail: String,
    /// Part of the player's own schedule, not just the club's or the season's.
    pub mine: bool,
    pub fixture: Option<super::view::FixtureRow>,
    pub reminder_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarDay {
    pub date: Date,
    pub weekday: u8,
    pub events: Vec<CalendarEvent>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarView {
    pub year: i32,
    pub month: u8,
    pub today: Date,
    pub days: Vec<CalendarDay>,
    /// The next four weeks, from today.
    pub agenda: Vec<CalendarEvent>,
    pub reminders: Vec<Reminder>,
    /// The season's first and last day, to bound the month picker.
    pub season_start: Date,
    pub season_end: Date,
}

fn ev(date: Date, kind: EventKind, title: impl Into<String>, detail: impl Into<String>, mine: bool) -> CalendarEvent {
    CalendarEvent { date, kind, title: title.into(), detail: detail.into(), mine, fixture: None, reminder_id: None }
}

fn club_name(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.name.clone()).unwrap_or_default()
}

/// Every event between `from` and `to`, inclusive, sorted by date.
pub fn events(world: &World, career: &Career, from: Date, to: Date) -> Vec<CalendarEvent> {
    let mut out = Vec::new();
    let user = career.club_id;
    let seat = career.seat;
    let in_range = |d: Date| d >= from && d <= to;
    let manager = seat.manager;
    let club_seat = seat.at_club();

    // The club's matches.
    for f in career.season.fixtures.iter().filter(|f| (f.home == user || f.away == user) && in_range(f.date)) {
        let home = f.home == user;
        let other = club_name(world, if home { f.away } else { f.home });
        let venue = if f.neutral {
            "N"
        } else if home {
            "H"
        } else {
            "A"
        };
        let comp = world.competition(f.competition_id).map(|c| c.short_name.clone()).unwrap_or_else(|| f.round_name.clone());
        let title = match &f.result {
            Some(r) => {
                let (gf, ga) = if home { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
                format!("{other} ({venue}) {gf}-{ga}")
            }
            None => format!("{other} ({venue})"),
        };
        let mut e = ev(f.date, EventKind::Match, title, format!("{comp}, {}", f.round_name), true);
        e.fixture = Some(super::view::fixture_row(world, f));
        out.push(e);
        if manager && f.result.is_none() {
            out.push(ev(f.date, EventKind::Press, format!("Post-match press conference ({other})"), format!("Reporters want a word after the {other} match."), true));
        }
    }

    // The season's key dates.
    let year = career.season.year;
    for y in [year - 1, year, year + 1] {
        let d = SeasonDates::new(y);
        let label = format!("{}–{:02}", y, (y + 1) % 100);
        let key = [
            (d.shield, EventKind::Season, "Season Shield".to_string(), "The champions meet the cup winners.".to_string()),
            (d.league_start, EventKind::Season, format!("{label} league season starts"), String::new()),
            (d.league_end, EventKind::Season, "Final round of league games".to_string(), String::new()),
            (d.playoff_semi(), EventKind::Season, "Play-off semi-finals".to_string(), String::new()),
            (d.cup_final(), EventKind::Cup, "Kingdom Cup final".to_string(), "At the National Stadium.".to_string()),
            (d.playoff_final(), EventKind::Season, "Play-off finals".to_string(), String::new()),
            (
                d.rollover(),
                EventKind::Season,
                format!("Season {}–{:02} begins", y + 1, (y + 2) % 100),
                "Contracts run out, promotions and relegations take effect, academy graduates step up.".to_string(),
            ),
            (
                super::academy::preview_date(y + 1),
                EventKind::Season,
                "Youth intake preview".to_string(),
                "The head of youth development says what he expects from this year's intake.".to_string(),
            ),
            (super::academy::intake_date(y + 1), EventKind::Season, "Youth intake day".to_string(), "New youngsters join the academy.".to_string()),
            (
                super::extra::gala::shortlist_date(y + 1),
                EventKind::Award,
                format!("{} Ballon d'Or shortlist", y + 1),
                "The 30 nominees for the Ballon d'Or are announced.".to_string(),
            ),
            (
                super::extra::gala::ceremony_date(y + 1),
                EventKind::Award,
                format!("{} Ballon d'Or Gala", y + 1),
                "Ballon d'Or, Kopa, Yashin, Gerd Müller, Johan Cruyff, Club of the Year and FIFPRO World XI.".to_string(),
            ),
        ];
        for (date, kind, title, detail) in key {
            if in_range(date) && !(title == "Season Shield" && out.iter().any(|e| e.date == date && e.kind == EventKind::Match)) {
                out.push(ev(date, kind, title, detail, false));
            }
        }
        // Transfer windows.
        let trades = seat.trades();
        for (date, title, detail) in [
            (Date::new(y, 7, 1), "Summer transfer window opens", "Clubs can register new signings until the end of August."),
            (Date::new(y, 8, 31), "Deadline day", "The summer window shuts tonight."),
            (Date::new(y + 1, 1, 1), "January transfer window opens", "One month to strengthen."),
            (Date::new(y + 1, 1, 31), "Deadline day", "The January window shuts tonight."),
        ] {
            if in_range(date) && !out.iter().any(|e| e.date == date && e.title == title) {
                out.push(ev(date, EventKind::Window, title, detail, trades));
            }
        }
    }

    // Cup rounds the club is still in but has no fixture for yet.
    for cup in &career.season.cups {
        if cup.winner.is_some() {
            continue;
        }
        let entering = cup.rounds.iter().any(|r| !r.drawn && r.entrants.contains(&user));
        if !cup.alive.contains(&user) && !entering {
            continue;
        }
        let name = world.competition(cup.competition_id).map(|c| c.name.clone()).unwrap_or_default();
        let n = cup.rounds.len();
        for (i, r) in cup.rounds.iter().enumerate() {
            if r.drawn || !in_range(r.date) {
                continue;
            }
            let round = if i + 1 == n { "final".to_string() } else { format!("round {}", i + 1) };
            out.push(ev(r.date, EventKind::Cup, format!("{name} {round}"), "Draw still to be made.", false));
            break;
        }
    }

    // Board meetings and awards on the first of the month.
    let mut d = Date::new(from.year, from.month, 1);
    while d <= to {
        if in_range(d) {
            if club_seat && (matches!(d.month, 10..=12) || matches!(d.month, 1..=4)) {
                let meeting = matches!(d.month, 10 | 1 | 4);
                let title = if meeting { "Board meeting" } else { "Board review" };
                let detail = if meeting { "The board reports on its confidence in you." } else { "The board checks the league position against its target." };
                out.push(ev(d, EventKind::Board, title, detail, manager || seat.director || seat.owner));
            }
            if matches!(d.month, 9..=12) || matches!(d.month, 1..=5) {
                out.push(ev(d, EventKind::Award, "Monthly awards", "Player and Manager of the Month are named.", false));
            }
        }
        d = if d.month == 12 { Date::new(d.year + 1, 1, 1) } else { Date::new(d.year, d.month + 1, 1) };
    }

    // Contracts, birthdays.
    let mut expiring: Vec<(Date, String)> = Vec::new();
    for p in world.squad(user) {
        if let Some(c) = &p.contract {
            if in_range(c.expires) && p.squad == SquadRole::Senior {
                expiring.push((c.expires, p.person.full_name()));
            }
        }
        let b = p.person.birth_date;
        for y in [from.year, to.year] {
            // A leap-day birthday is kept on 28 February in other years.
            let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
            let day = if b.month == 2 && b.day == 29 && !leap { Date::new(y, 2, 28) } else { Date::new(y, b.month, b.day) };
            if in_range(day) && !out.iter().any(|e| e.date == day && e.kind == EventKind::Birthday && e.detail.contains(&p.person.full_name())) {
                out.push(ev(day, EventKind::Birthday, format!("{} turns {}", p.person.last_name, day.year - b.year), p.person.full_name(), false));
            }
        }
    }
    expiring.sort();
    let mut i = 0;
    while i < expiring.len() {
        let date = expiring[i].0;
        let names: Vec<String> = expiring.iter().filter(|(d, _)| *d == date).map(|(_, n)| n.clone()).collect();
        i += names.len();
        let title = if names.len() == 1 { format!("{}'s contract ends", names[0]) } else { format!("{} contracts end", names.len()) };
        out.push(ev(date, EventKind::Contract, title, names.join(", "), seat.trades()));
    }

    // The market: deals that complete, instalments, scout reports.
    for deal in career.market.deals.iter().filter(|d| d.open() && (d.to == user || d.from == Some(user))) {
        if let Some(c) = deal.completes.filter(|c| in_range(*c)) {
            let what = if deal.to == user { format!("{} joins", deal.player_name) } else { format!("{} leaves", deal.player_name) };
            out.push(ev(
                c,
                EventKind::Transfer,
                what,
                format!("{} to {}", deal.from.map(|f| club_name(world, f)).unwrap_or_else(|| "Free agent".into()), club_name(world, deal.to)),
                true,
            ));
        }
    }
    for inst in career.market.installments.iter().filter(|i| in_range(i.due) && (i.from == user || i.to == user)) {
        let (title, detail) = if inst.from == user {
            (format!("Instalment due: {}", super::market::money(inst.amount)), format!("To {} for {}", club_name(world, inst.to), inst.player_name))
        } else {
            (format!("Instalment in: {}", super::market::money(inst.amount)), format!("From {} for {}", club_name(world, inst.from), inst.player_name))
        };
        out.push(ev(inst.due, EventKind::Payment, title, detail, seat.owner || seat.trades()));
    }
    for s in career.market.scouting.iter().filter(|s| in_range(s.ready)) {
        let name = world.player(s.player_id).map(|p| p.person.full_name()).unwrap_or_default();
        out.push(ev(s.ready, EventKind::Scouting, format!("Scout report: {name}"), "The full report is due.", seat.trades()));
    }
    for a in career.recruit.assignments.iter() {
        let Some(until) = a.until.filter(|u| in_range(*u)) else { continue };
        let scout = world.staff.iter().find(|s| s.id == a.scout_id).map(|s| s.person.full_name()).unwrap_or_default();
        out.push(ev(until, EventKind::Scouting, format!("Scouting assignment ends: {scout}"), format!("{} players watched so far.", a.watched), seat.trades()));
    }

    // Sponsors and the commercial department.
    let c = &career.commercial;
    for deal in c.deals.iter() {
        if in_range(deal.ends) {
            out.push(ev(deal.ends, EventKind::Sponsor, format!("{} deal ends", deal.slot.title()), c.sponsor_name(deal.sponsor_id), seat.owner));
        }
        if deal.starts > career.date && in_range(deal.starts) {
            out.push(ev(
                deal.starts,
                EventKind::Sponsor,
                format!("New {} starts", deal.slot.title().to_lowercase()),
                c.sponsor_name(deal.sponsor_id),
                seat.owner,
            ));
        }
    }
    for o in c.offers.iter().filter(|o| in_range(o.expires)) {
        out.push(ev(o.expires, EventKind::Sponsor, format!("Offer lapses: {}", c.sponsor_name(o.sponsor_id)), o.slot.title(), seat.owner));
    }
    for s in c.staff.iter() {
        if let Some(d) = s.contract_until.filter(|d| in_range(*d)) {
            out.push(ev(d, EventKind::Contract, format!("{}'s contract ends", s.person.full_name()), s.role.title(), seat.owner));
        }
    }

    // The player's reminders.
    for r in career.diary.reminders.iter().filter(|r| in_range(r.date)) {
        let mut e = ev(r.date, EventKind::Reminder, r.text.clone(), if r.stop { "The game stops on this day." } else { "" }, true);
        e.reminder_id = Some(r.id);
        out.push(e);
    }

    // The player's planner: meetings and visits.
    for (date, title, detail, meeting) in super::agenda::calendar_entries(career, from, to) {
        out.push(ev(date, if meeting { EventKind::Meeting } else { EventKind::Plan }, title, detail, true));
    }

    out.sort_by(|a, b| a.date.cmp(&b.date).then(a.kind.cmp(&b.kind)));
    out
}

/// A month of the calendar, Monday first, with the days either side that
/// complete the first and last weeks.
pub fn month(world: &World, career: &Career, year: i32, month: u8) -> CalendarView {
    let month = month.clamp(1, 12);
    let first = Date::new(year, month, 1);
    let start = first.add_days(-i64::from(first.weekday()));
    let next = if month == 12 { Date::new(year + 1, 1, 1) } else { Date::new(year, month + 1, 1) };
    let last = next.add_days(-1);
    let end = last.add_days(i64::from(6 - last.weekday()));
    let all = events(world, career, start, end);
    let mut days = Vec::new();
    let mut d = start;
    while d <= end {
        days.push(CalendarDay { date: d, weekday: d.weekday(), events: all.iter().filter(|e| e.date == d).cloned().collect() });
        d = d.add_days(1);
    }
    let today = career.date;
    let agenda = events(world, career, today, today.add_days(27));
    let dates = SeasonDates::new(career.season.year);
    let mut reminders: Vec<Reminder> = career.diary.reminders.iter().filter(|r| r.date >= today).cloned().collect();
    reminders.sort_by_key(|r| r.date);
    CalendarView {
        year,
        month,
        today,
        days,
        agenda,
        reminders,
        season_start: Date::new(career.season.year, 7, 1).min(dates.shield),
        season_end: career.season.rollover.add_days(-1),
    }
}

/// Adds a reminder. Returns its id.
pub fn add_reminder(career: &mut Career, date: Date, text: &str, stop: bool) -> Result<u32, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Write something to be reminded of.".into());
    }
    if date < career.date {
        return Err("That day has passed.".into());
    }
    if career.diary.reminders.len() >= MAX_REMINDERS {
        career.diary.reminders.retain(|r| r.date >= career.date);
    }
    career.diary.next_id += 1;
    let id = career.diary.next_id;
    let text: String = text.chars().take(200).collect();
    career.diary.reminders.push(Reminder { id, date, text, stop, fired: false });
    Ok(id)
}

pub fn remove_reminder(career: &mut Career, id: u32) {
    career.diary.reminders.retain(|r| r.id != id);
}

/// Called by `advance` each morning: true when a reminder stops the game
/// today. Each reminder stops it once.
pub(crate) fn stop_today(career: &mut Career) -> bool {
    let today = career.date;
    let mut texts = Vec::new();
    for r in career.diary.reminders.iter_mut().filter(|r| r.date == today && r.stop && !r.fired) {
        r.fired = true;
        texts.push(r.text.clone());
    }
    if texts.is_empty() {
        return false;
    }
    career.message("Calendar", "Reminder", texts.join("\n"));
    true
}

/// True if any fixture of the club is a league match on `date` (for tests).
#[cfg(test)]
fn plays_league(career: &Career, date: Date) -> bool {
    career.season.fixtures.iter().any(|f| f.date == date && f.kind == FixtureKind::League && (f.home == career.club_id || f.away == career.club_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{advance, new_career, Seat, Stop};
    use crate::Pack;

    #[test]
    fn month_grid_is_whole_weeks_and_shows_matches() {
        let pack = Pack::england();
        let mut world = crate::generate(&pack, 11);
        let club = world.competitions.iter().find(|c| c.tier == Some(2)).unwrap().club_ids[0];
        let career = new_career(&mut world, club, Seat::club(false, true)).unwrap();
        let dates = SeasonDates::new(career.season.year);
        let view = month(&world, &career, dates.league_start.year, dates.league_start.month);
        assert_eq!(view.days.len() % 7, 0);
        assert_eq!(view.days[0].weekday, 0);
        let first = view.days.iter().find(|d| d.date == dates.league_start).unwrap();
        assert_eq!(plays_league(&career, dates.league_start), first.events.iter().any(|e| e.kind == EventKind::Match));
        assert!(view.days.iter().flat_map(|d| &d.events).any(|e| e.kind == EventKind::Season));
    }

    #[test]
    fn a_reminder_stops_the_game_once() {
        let pack = Pack::england();
        let mut world = crate::generate(&pack, 12);
        let club = world.competitions.iter().find(|c| c.tier == Some(3)).unwrap().club_ids[0];
        // An owner who does not manage only stops at the season's end, so the reminder is what stops him.
        let mut career = new_career(&mut world, club, Seat::club(true, false)).unwrap();
        // No pre-season friendlies, which would stop the game first.
        career.extra.preseason.auto = false;
        let day = career.date.add_days(10);
        add_reminder(&mut career, day, "Check the accounts", true).unwrap();
        let stop = advance(&mut world, &mut career, &pack);
        assert_eq!(stop, Stop::Week { date: day });
        assert_eq!(career.date, day);
        assert!(career.inbox.iter().any(|m| m.subject == "Reminder" && m.body.contains("Check the accounts")));
        let again = advance(&mut world, &mut career, &pack);
        assert_ne!(again, Stop::Week { date: day });
        assert!(career.date > day);
    }
}
