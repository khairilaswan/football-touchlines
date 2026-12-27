//! Pre-season and friendlies: arranging matches that count for nothing
//! but fitness and practice, and a training camp before the season.
//!
//! A friendly is an ordinary fixture of kind `Friendly` with competition 0.
//! Its result is kept, players tire and sharpen, the home club takes a
//! small gate, and nothing else follows from it: no league table, no board
//! reaction, no statistics, no suspensions.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, ccell, cell, fact, facts, note, row, select, tab, table, toned, Page};
use crate::career::{market, Career, Fixture, FixtureKind};
use crate::date::Date;
use crate::model::{Id, World};

crate::knobs! {
    KNOBS in "preseason", group "competition", section "Pre-season";
    pub MAX_FRIENDLIES: usize = 10;
    /// Days that must be clear of other matches on each side of a friendly.
    GAP: i64 = 2;
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Camp {
    pub year: i32,
    pub place: String,
    pub from: Date,
    pub cost: i64,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Preseason {
    /// The assistant arranges a set of friendlies each summer.
    #[serde(default = "yes")]
    pub auto: bool,
    /// The season the assistant last arranged friendlies for.
    #[serde(default)]
    pub arranged: i32,
    #[serde(default)]
    pub camp: Option<Camp>,
}

fn yes() -> bool {
    true
}

impl Default for Preseason {
    fn default() -> Self {
        Preseason { auto: true, arranged: 0, camp: None }
    }
}

pub fn is_friendly(f: &Fixture) -> bool {
    f.kind == FixtureKind::Friendly
}

fn can_arrange(career: &Career) -> bool {
    (career.seat.manager || career.seat.owner || career.seat.director) && !career.sacked
}

/// The first league match of the career club this season.
pub(crate) fn league_start(career: &Career) -> Option<Date> {
    career.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && (f.home == career.club_id || f.away == career.club_id)).map(|f| f.date).min()
}

fn busy(career: &Career, club: Id, date: Date) -> bool {
    career.season.fixtures.iter().any(|f| (f.home == club || f.away == club) && f.date.days_until(date).abs() <= GAP())
}

pub fn friendlies(career: &Career) -> Vec<&Fixture> {
    let mut v: Vec<&Fixture> = career.season.fixtures.iter().filter(|f| is_friendly(f) && (f.home == career.club_id || f.away == career.club_id)).collect();
    v.sort_by_key(|f| (f.date, f.id));
    v
}

pub fn arrange(world: &World, career: &mut Career, opponent: Id, date: Date, home: bool) -> Result<String, String> {
    if !can_arrange(career) {
        return Err("Friendlies are arranged by the club's manager.".into());
    }
    book(world, career, opponent, date, home)
}

fn book(world: &World, career: &mut Career, opponent: Id, date: Date, home: bool) -> Result<String, String> {
    let club = career.club_id;
    let opp = world.club(opponent).ok_or("No such club.")?;
    if opponent == club {
        return Err("Pick another club.".into());
    }
    if career.date.days_until(date) < 2 {
        return Err("A friendly needs at least two days' notice.".into());
    }
    if date >= career.season.rollover {
        return Err("That is after the end of this season.".into());
    }
    if friendlies(career).len() >= MAX_FRIENDLIES() {
        return Err(format!("{MAX_FRIENDLIES} friendlies a season is the limit.", MAX_FRIENDLIES = MAX_FRIENDLIES()));
    }
    if busy(career, club, date) {
        return Err("You already have a match within two days of that date.".into());
    }
    if busy(career, opponent, date) {
        return Err(format!("{} have a match within two days of that date.", opp.name));
    }
    let (h, a) = if home { (club, opponent) } else { (opponent, club) };
    super::super::push_fixture(career, 0, FixtureKind::Friendly, 0, "Friendly", date, h, a, false);
    if let Some(f) = career.season.fixtures.last_mut() {
        f.knockout = false;
    }
    Ok(format!("Friendly arranged: {} on {date}, {}.", opp.name, if home { "at home" } else { "away" }))
}

pub fn cancel(career: &mut Career, fixture: u32) -> Result<String, String> {
    if !can_arrange(career) {
        return Err("Friendlies are arranged by the club's manager.".into());
    }
    let club = career.club_id;
    let today = career.date;
    let idx = career.season.fixtures.iter().position(|f| f.id == fixture && is_friendly(f) && (f.home == club || f.away == club)).ok_or("No such friendly.")?;
    if career.season.fixtures[idx].result.is_some() {
        return Err("That match has been played.".into());
    }
    if career.season.fixtures[idx].date <= today {
        return Err("It is too late to call that one off.".into());
    }
    career.season.fixtures.remove(idx);
    Ok("The friendly has been called off.".into())
}

/// Clubs worth asking, nearest in standing first.
pub fn suggestions(world: &World, career: &Career, n: usize) -> Vec<Id> {
    let Some(me) = world.club(career.club_id) else { return vec![] };
    let mut v: Vec<(i32, Id)> = world
        .clubs
        .iter()
        .filter(|c| c.id != me.id)
        .map(|c| {
            let abroad = if c.nation == me.nation { 0 } else { 12 };
            ((i32::from(c.reputation) - i32::from(me.reputation)).abs() + abroad, c.id)
        })
        .collect();
    v.sort();
    v.into_iter().take(n).map(|x| x.1).collect()
}

/// Free dates for a friendly: Saturdays and Wednesdays before the league
/// starts, or the next free ones in mid-season.
pub fn free_dates(career: &Career, n: usize) -> Vec<Date> {
    let mut out = Vec::new();
    let mut d = career.date.add_days(2);
    let end = career.season.rollover;
    while d < end && out.len() < n {
        if matches!(d.weekday(), 2 | 5) && !busy(career, career.club_id, d) {
            out.push(d);
        }
        d = d.add_days(1);
    }
    out
}

/// Books an annual pre-season friendly against an affiliate club on the next
/// mutually free friendly date (prefers pre-season dates before league start).
pub(crate) fn book_affiliate_friendly(world: &World, career: &mut Career, opponent: Id, home: bool) -> Result<String, String> {
    let mut dates = free_dates(career, 24);
    if let Some(start) = league_start(career) {
        let pre: Vec<Date> = dates.iter().copied().filter(|d| d.days_until(start) >= 4).collect();
        if !pre.is_empty() {
            let mut ordered = pre;
            for d in dates {
                if !ordered.contains(&d) {
                    ordered.push(d);
                }
            }
            dates = ordered;
        }
    }
    for date in dates {
        if !busy(career, opponent, date) {
            return book(world, career, opponent, date, home);
        }
    }
    let name = world.club(opponent).map(|c| c.name.clone()).unwrap_or_default();
    Err(format!("No mutually free date is left this season for a friendly against {name}."))
}

/// The assistant's summer programme: up to four friendlies on free
/// Saturdays and Wednesdays, starting with any agreed annual affiliate
/// friendlies and then stepping up in opposition.
fn auto_arrange(world: &World, career: &mut Career) {
    let Some(start) = league_start(career) else { return };
    let dates: Vec<Date> = free_dates(career, 12).into_iter().filter(|d| d.days_until(start) >= 4).collect();
    if dates.is_empty() {
        return;
    }
    let step = (dates.len() / 4).max(1);
    let picks: Vec<Date> = dates.iter().copied().step_by(step).take(4).collect();
    let mut opponents = suggestions(world, career, 30);
    // Weakest first, so the programme builds up.
    opponents.sort_by_key(|id| world.club(*id).map(|c| c.reputation).unwrap_or(0));

    // Priority annual affiliate friendlies: away at junior feeders, home vs senior affiliate.
    let year = career.season.year;
    let club = career.club_id;
    let mut aff_queue: Vec<(Id, bool)> = career
        .extra
        .clubhouse
        .affiliates
        .iter()
        .filter(|a| a.clauses.annual_friendly && a.friendly_year != year)
        .map(|a| (a.club, false))
        .collect();
    for (parent, a) in super::clubhouse::senior_affiliates_of(career, club) {
        if a.clauses.annual_friendly && a.friendly_year != year && !aff_queue.iter().any(|(id, _)| *id == parent) {
            aff_queue.push((parent, true));
        }
    }

    let mut made = Vec::new();
    let mut k = 0usize;
    let mut aff_idx = 0usize;
    for (i, date) in picks.iter().enumerate() {
        let mut booked = false;
        while aff_idx < aff_queue.len() {
            let (opp, home) = aff_queue[aff_idx];
            aff_idx += 1;
            if book(world, career, opp, *date, home).is_ok() {
                if let Some(a) = career.extra.clubhouse.affiliates.iter_mut().find(|a| a.club == opp) {
                    a.friendly_year = year;
                } else if let Some(list) = career.extra.clubhouse.ai_affiliates.get_mut(&opp) {
                    if let Some(a) = list.iter_mut().find(|a| a.club == club) {
                        a.friendly_year = year;
                    }
                }
                made.push(format!("{} ({date}, affiliate)", world.club(opp).map(|c| c.name.clone()).unwrap_or_default()));
                booked = true;
                break;
            }
        }
        if booked {
            continue;
        }
        while k < opponents.len() {
            let opp = opponents[k];
            k += 1;
            if book(world, career, opp, *date, i % 2 == 0).is_ok() {
                made.push(format!("{} ({date})", world.club(opp).map(|c| c.name.clone()).unwrap_or_default()));
                break;
            }
        }
        // Spread the opposition through the list.
        k = (k + opponents.len() / 5).min(opponents.len().saturating_sub(1));
    }
    if !made.is_empty() {
        career.message(
            "Assistant manager",
            "Pre-season friendlies arranged",
            format!("I have arranged these friendlies: {}. You can change them on the Pre-season screen.", made.join(", ")),
        );
    }
}

/// When a career starts (or a game is loaded in the summer with nothing
/// arranged), the summer programme is put together straight away, so the
/// first days have friendlies in them. Returns how many were arranged.
pub fn at_start(world: &World, career: &mut Career) -> usize {
    if !career.seat.at_club() || career.seat.person.is_some() || career.sacked {
        return 0;
    }
    let year = career.season.year;
    if !friendlies(career).is_empty() || career.extra.preseason.arranged == year {
        return 0;
    }
    if !league_start(career).is_some_and(|s| career.date.days_until(s) >= 6) {
        return 0;
    }
    career.extra.preseason.arranged = year;
    auto_arrange(world, career);
    friendlies(career).len()
}

pub fn daily(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.seat.person.is_some() || career.sacked {
        return;
    }
    let year = career.season.year;
    if career.extra.preseason.auto && career.extra.preseason.arranged != year {
        career.extra.preseason.arranged = year;
        if league_start(career).is_some_and(|s| career.date.days_until(s) >= 10) {
            auto_arrange(world, career);
        }
    }
    // The training camp ends after a week.
    let today = career.date;
    if let Some(camp) = career.extra.preseason.camp.as_mut().filter(|c| !c.done && c.from.days_until(today) >= 7) {
        camp.done = true;
        let place = camp.place.clone();
        let ids: Vec<Id> = world.squad(career.club_id).map(|p| p.id).collect();
        for id in ids {
            career.talk.shift_mood(id, 2);
        }
        career.message("Assistant manager", "Back from the training camp", format!("The squad is back from {place}. The week away did the group good."));
    }
}

pub(crate) const CAMPS: [(&str, i64); 3] =
    [("the club's own training ground", 0), ("a training centre in the countryside", 3), ("a warm-weather camp abroad", 8)];

pub(crate) fn camp_cost(world: &World, career: &Career, k: usize) -> i64 {
    let wages = market::weekly_wages(world, career.club_id).0;
    market::round_fee(wages as f64 * CAMPS[k].1 as f64 / 10.0)
}

pub fn book_camp(world: &mut World, career: &mut Career, k: usize) -> Result<String, String> {
    if !can_arrange(career) {
        return Err("The manager books the training camp.".into());
    }
    if k >= CAMPS.len() {
        return Err("No such camp.".into());
    }
    let year = career.season.year;
    if career.extra.preseason.camp.as_ref().is_some_and(|c| c.year == year) {
        return Err("This season's camp is already booked.".into());
    }
    let start = league_start(career).ok_or("There is no league season to prepare for.")?;
    if career.date.days_until(start) < 9 {
        return Err("It is too close to the first league match for a camp.".into());
    }
    let cost = camp_cost(world, career, k);
    let club = world.clubs.iter_mut().find(|c| c.id == career.club_id).ok_or("no club")?;
    if club.finances.balance < cost {
        return Err(format!("The club cannot afford {}.", market::money(cost)));
    }
    club.finances.balance -= cost;
    if let Some(cs) = career.clubs.get_mut(&career.club_id) {
        cs.ledger.fees_and_bonuses += cost;
    }
    career.extra.preseason.camp = Some(Camp { year, place: CAMPS[k].0.to_string(), from: career.date, cost, done: false });
    Ok(format!("A week at {} is booked{}.", CAMPS[k].0, if cost > 0 { format!(" for {}", market::money(cost)) } else { String::new() }))
}

pub fn set_auto(career: &mut Career, on: bool) -> Result<String, String> {
    if !can_arrange(career) {
        return Err("The manager decides that.".into());
    }
    career.extra.preseason.auto = on;
    Ok(if on { "Your assistant will arrange next summer's friendlies.".into() } else { "You will arrange friendlies yourself.".into() })
}

pub fn page(world: &World, career: &Career) -> Page {
    let can = can_arrange(career);
    let me = career.club_id;
    let mut rows = Vec::new();
    for f in friendlies(career) {
        let opp = if f.home == me { f.away } else { f.home };
        let score = match &f.result {
            Some(r) => {
                let (gf, ga) = if f.home == me { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
                pages::mcell(format!("{gf}-{ga}"), f.id).tone(if gf > ga {
                    "good"
                } else if gf < ga {
                    "bad"
                } else {
                    ""
                })
            }
            None => pages::mcell("v (Preview)", f.id),
        };
        let mut r = row(vec![cell(f.date.to_string()), ccell(world, opp), cell(if f.home == me { "Home" } else { "Away" }), score]);
        if can && f.result.is_none() && f.date > career.date {
            r = r.act(act("Call off", "cancel").arg("fixture", f.id).confirm("Call this friendly off?"));
        }
        rows.push(r);
    }
    let dates = free_dates(career, 10);
    let date_opts: Vec<(String, String)> = dates.iter().map(|d| (d.to_string(), d.to_string())).collect();
    let mut ask = Vec::new();
    if can && !dates.is_empty() {
        for id in suggestions(world, career, 16) {
            let Some(c) = world.club(id) else { continue };
            ask.push(row(vec![ccell(world, id), pages::compcell(world, c.competition_id), pages::ncell(world, &c.nation), cell(c.reputation.to_string())]).act(
                act("Arrange", "arrange").arg("opponent", id).input(select("date", "Date", date_opts.clone(), &date_opts[0].0)).input(select(
                    "venue",
                    "Venue",
                    vec![("home".into(), "At home".into()), ("away".into(), "Away".into())],
                    "home",
                )),
            ));
        }
    }
    let year = career.season.year;
    let camp = career.extra.preseason.camp.as_ref().filter(|c| c.year == year);
    let mut camp_blocks = Vec::new();
    match camp {
        Some(c) => camp_blocks.push(facts(
            "This season's camp",
            vec![
                fact("Where", c.place.clone()),
                fact("From", c.from.to_string()),
                fact("Cost", market::money(c.cost)),
                fact("Status", if c.done { "Finished" } else { "Under way" }),
            ],
        )),
        None => {
            camp_blocks.push(note("A week away together before the season lifts the mood of the squad. One camp a season, booked at least nine days before the first league match."));
            if can {
                let acts = (0..CAMPS.len())
                    .map(|k| {
                        let cost = camp_cost(world, career, k);
                        act(&format!("{} ({})", capital(CAMPS[k].0), if cost == 0 { "free".to_string() } else { market::money(cost) }), "camp")
                            .arg("camp", k as i64)
                    })
                    .collect();
                camp_blocks.push(pages::actions("Book a camp", acts));
            }
        }
    }
    let start = league_start(career);
    let lead = match start {
        Some(s) if s > career.date => format!("The league starts on {s}, {} days from now.", career.date.days_until(s)),
        _ => "The season is under way. Friendlies can still be played on free dates.".to_string(),
    };
    let auto = career.extra.preseason.auto;
    let mut first = vec![note(lead), table("Friendlies", &["Date", "Opponent", "Venue", "Result"], rows, "No friendlies arranged.")];
    if can {
        first.push(pages::actions(
            "Who arranges them",
            vec![if auto {
                act("Arrange them myself from now on", "auto").arg("on", false).tip("Your assistant currently arranges each summer's friendlies.")
            } else {
                act("Let my assistant arrange them", "auto").arg("on", true)
            }],
        ));
    }
    let mut arrange = vec![note("Friendlies count for nothing but fitness, sharpness and practice with your tactics. The home club keeps a small gate.")];
    if !can {
        arrange.push(toned("Only the manager arranges friendlies.", "ok"));
    } else if dates.is_empty() {
        arrange.push(toned("There is no free date left this season.", "ok"));
    }
    arrange.push(table("Clubs to ask", &["Club", "Division", "Nation", "Reputation"], ask, "Nobody to ask right now."));
    Page {
        title: "Pre-season and friendlies".into(),
        intro: "Friendly matches and the summer training camp.".into(),
        tabs: vec![tab("friendlies", "Friendlies", first), tab("arrange", "Arrange a friendly", arrange), tab("camp", "Training camp", camp_blocks)],
        ..Default::default()
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "arrange" => {
            let opp = pages::arg_id(args, "opponent")?;
            let date = pages::arg_date(args, "date")?;
            let home = pages::arg_str(args, "venue").unwrap_or("home") == "home";
            arrange(world, career, opp, date, home)
        }
        "cancel" => cancel(career, pages::arg_id(args, "fixture")?),
        "camp" => book_camp(world, career, pages::arg_i64(args, "camp")? as usize),
        "auto" => set_auto(career, args.get("on").and_then(|v| v.as_bool()).unwrap_or(true)),
        _ => Err("Unknown pre-season command.".into()),
    }
}
