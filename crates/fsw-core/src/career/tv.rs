//! TV picks: the days and kick-off times of league matches.
//!
//! Fixture lists come out in summer with every match on its round's
//! Saturday (or Tuesday), kick-off to be confirmed. As in real leagues, the
//! broadcasters then pick their matches a few weeks ahead: the most
//! attractive games move to Friday night, Saturday lunchtime and evening,
//! Sunday and Monday, and the rest stay in the main slot. Each nation and
//! tier has its own pattern of slots (an English weekend keeps most games at
//! three o'clock on Saturday; a Spanish or Italian one gives nearly every
//! match its own slot). Clubs keep at least two clear days between matches,
//! so a club with a Thursday continental tie plays on Sunday, and on the
//! final day every game in a league kicks off at once.

use std::collections::BTreeMap;

use crate::date::Date;
use crate::model::{CompetitionKind, Id, World};
use crate::rng::Rng;

use super::{Career, Fixture, FixtureKind};

/// How many days ahead the broadcasters confirm kick-off times.
pub const NOTICE: i64 = 35;
/// A club's matches are at least this many days apart after a move.
const REST: i64 = 3;

/// A slot: days from the round's date (-1 Friday, 0 Saturday, 1 Sunday,
/// 2 Monday for a weekend round; 0 Tuesday, 1 Wednesday, 2 Thursday for a
/// midweek one), kick-off minute, how many games it takes and the chance it
/// is used in a given round.
#[derive(Debug, Clone, Copy)]
struct Slot {
    day: i64,
    minute: u16,
    count: u8,
    chance: f64,
}

const fn s(day: i64, h: u16, m: u16, count: u8, chance: f64) -> Slot {
    Slot { day, minute: h * 60 + m, count, chance }
}

/// A league's pattern. `picks` are in order of how much broadcasters want
/// them; `main` takes every game left over.
struct Profile {
    picks: &'static [Slot],
    main: (i64, u16),
    midweek: &'static [Slot],
    mid_main: (i64, u16),
    /// Everyone at once on the final day: days from the round's date, minute.
    last: (i64, u16),
}

const fn hm(h: u16, m: u16) -> u16 {
    h * 60 + m
}

// England: Saturday 3pm stays the heart of the weekend.
const ENG1: Profile = Profile {
    picks: &[
        s(1, 16, 30, 1, 1.0),
        s(0, 17, 30, 1, 1.0),
        s(0, 12, 30, 1, 1.0),
        s(1, 14, 0, 2, 1.0),
        s(2, 20, 0, 1, 0.5),
        s(-1, 20, 0, 1, 0.4),
        s(0, 20, 0, 1, 0.15),
    ],
    main: (0, hm(15, 0)),
    midweek: &[s(1, 20, 0, 2, 1.0), s(1, 19, 30, 3, 1.0), s(1, 20, 15, 1, 0.5), s(0, 20, 0, 1, 0.6)],
    mid_main: (0, hm(19, 30)),
    last: (0, hm(16, 0)),
};
const ENG2: Profile = Profile {
    picks: &[s(-1, 20, 0, 1, 0.9), s(0, 12, 30, 1, 0.9), s(0, 17, 30, 1, 0.4), s(1, 12, 0, 1, 0.3), s(2, 20, 0, 1, 0.15)],
    main: (0, hm(15, 0)),
    midweek: &[s(1, 19, 45, 2, 0.8), s(1, 20, 0, 1, 0.5)],
    mid_main: (0, hm(19, 45)),
    last: (0, hm(12, 30)),
};
const ENG3: Profile = Profile {
    picks: &[s(-1, 19, 45, 1, 0.5), s(0, 12, 30, 1, 0.5), s(1, 12, 0, 1, 0.2), s(0, 17, 30, 1, 0.15)],
    main: (0, hm(15, 0)),
    midweek: &[s(1, 19, 45, 1, 0.4)],
    mid_main: (0, hm(19, 45)),
    last: (0, hm(15, 0)),
};
const ENG5: Profile =
    Profile { picks: &[s(0, 12, 30, 1, 0.3), s(0, 17, 20, 1, 0.15)], main: (0, hm(15, 0)), midweek: &[], mid_main: (0, hm(19, 45)), last: (0, hm(15, 0)) };
// Spain: a match in almost every slot from Friday night to Monday night.
const ESP1: Profile = Profile {
    picks: &[
        s(1, 21, 0, 1, 1.0),
        s(0, 21, 0, 1, 1.0),
        s(0, 18, 30, 1, 1.0),
        s(1, 18, 30, 1, 1.0),
        s(0, 16, 15, 1, 1.0),
        s(1, 16, 15, 1, 1.0),
        s(-1, 21, 0, 1, 0.8),
        s(2, 21, 0, 1, 0.7),
        s(0, 14, 0, 1, 1.0),
        s(1, 14, 0, 1, 1.0),
    ],
    main: (1, hm(18, 30)),
    midweek: &[s(1, 21, 30, 1, 1.0), s(2, 21, 30, 1, 1.0), s(0, 21, 30, 1, 1.0), s(2, 19, 0, 2, 1.0), s(0, 19, 0, 2, 1.0), s(1, 19, 30, 1, 1.0)],
    mid_main: (1, hm(19, 0)),
    last: (0, hm(21, 0)),
};
const ESP2: Profile = Profile {
    picks: &[
        s(-1, 20, 30, 1, 1.0),
        s(0, 21, 0, 1, 1.0),
        s(1, 21, 0, 1, 1.0),
        s(0, 18, 30, 1, 1.0),
        s(1, 18, 30, 1, 1.0),
        s(0, 16, 15, 1, 1.0),
        s(0, 14, 0, 1, 1.0),
        s(1, 14, 0, 1, 1.0),
        s(2, 20, 30, 1, 0.7),
    ],
    main: (1, hm(16, 15)),
    midweek: &[s(0, 21, 0, 2, 1.0), s(1, 21, 0, 2, 1.0), s(0, 19, 0, 2, 1.0)],
    mid_main: (1, hm(19, 0)),
    last: (0, hm(18, 30)),
};
// Italy: lunchtime on Sunday, evenings at a quarter to nine.
const ITA1: Profile = Profile {
    picks: &[
        s(1, 20, 45, 1, 1.0),
        s(0, 20, 45, 1, 1.0),
        s(0, 18, 0, 1, 1.0),
        s(1, 18, 0, 1, 1.0),
        s(1, 12, 30, 1, 1.0),
        s(0, 15, 0, 1, 1.0),
        s(-1, 20, 45, 1, 0.7),
        s(2, 20, 45, 1, 0.7),
        s(2, 18, 30, 1, 0.3),
    ],
    main: (1, hm(15, 0)),
    midweek: &[s(1, 20, 45, 2, 1.0), s(0, 20, 45, 1, 1.0), s(1, 18, 30, 2, 1.0)],
    mid_main: (0, hm(18, 30)),
    last: (0, hm(20, 45)),
};
const ITA2: Profile = Profile {
    picks: &[s(-1, 20, 30, 1, 1.0), s(0, 17, 15, 2, 1.0), s(1, 15, 0, 2, 1.0), s(1, 17, 15, 1, 1.0), s(2, 20, 30, 1, 0.4)],
    main: (0, hm(15, 0)),
    midweek: &[s(0, 20, 30, 1, 1.0)],
    mid_main: (0, hm(19, 0)),
    last: (0, hm(20, 30)),
};
// Germany: half past three on Saturday, the big one at half past six.
const GER1: Profile = Profile {
    picks: &[s(0, 18, 30, 1, 1.0), s(-1, 20, 30, 1, 1.0), s(1, 17, 30, 1, 1.0), s(1, 15, 30, 1, 1.0), s(1, 19, 30, 1, 0.6)],
    main: (0, hm(15, 30)),
    midweek: &[s(0, 20, 30, 2, 1.0), s(1, 20, 30, 2, 1.0), s(1, 18, 30, 2, 1.0)],
    mid_main: (0, hm(18, 30)),
    last: (0, hm(15, 30)),
};
const GER2: Profile = Profile {
    picks: &[s(0, 20, 30, 1, 1.0), s(-1, 18, 30, 2, 1.0), s(1, 13, 30, 3, 1.0)],
    main: (0, hm(13, 0)),
    midweek: &[s(0, 20, 30, 2, 1.0), s(1, 20, 30, 2, 1.0)],
    mid_main: (1, hm(18, 30)),
    last: (0, hm(15, 30)),
};
// France: Sunday night is the showpiece, three games on Sunday afternoon.
const FRA1: Profile = Profile {
    picks: &[s(1, 20, 45, 1, 1.0), s(0, 21, 5, 1, 1.0), s(-1, 20, 45, 1, 1.0), s(0, 17, 0, 1, 1.0), s(0, 19, 0, 1, 1.0), s(1, 17, 15, 1, 1.0)],
    main: (1, hm(15, 0)),
    midweek: &[s(1, 21, 0, 2, 1.0), s(0, 21, 0, 1, 1.0)],
    mid_main: (1, hm(19, 0)),
    last: (0, hm(21, 0)),
};
const FRA2: Profile = Profile {
    picks: &[s(-1, 20, 45, 1, 1.0), s(0, 15, 0, 1, 0.8), s(2, 20, 45, 1, 0.6)],
    main: (0, hm(19, 0)),
    midweek: &[],
    mid_main: (0, hm(19, 0)),
    last: (0, hm(21, 0)),
};

fn profile(nation: &str, tier: u8) -> &'static Profile {
    match (nation, tier) {
        ("ESP", 1) => &ESP1,
        ("ESP", _) => &ESP2,
        ("ITA", 1) => &ITA1,
        ("ITA", _) => &ITA2,
        ("GER", 1) => &GER1,
        ("GER", _) => &GER2,
        ("FRA", 1) => &FRA1,
        ("FRA", _) => &FRA2,
        (_, 1) => &ENG1,
        (_, 2) => &ENG2,
        (_, 3 | 4) => &ENG3,
        _ => &ENG5,
    }
}

/// The usual kick-off for a day when no time has been set: three o'clock at
/// weekends, a quarter to eight in the week.
pub fn default_kickoff(date: Date) -> u16 {
    if date.weekday() >= 5 {
        15 * 60
    } else {
        19 * 60 + 45
    }
}

/// "15:00".
pub fn clock(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// Dates a club may still have to play on that are not fixtures yet: cup
/// rounds it can reach and continental knockout rounds not yet drawn.
fn maybe_busy(career: &Career, club: Id) -> Vec<Date> {
    let mut out = Vec::new();
    for cup in career.season.cups.iter().filter(|c| c.winner.is_none()) {
        for (ri, r) in cup.rounds.iter().enumerate() {
            if r.drawn {
                continue;
            }
            if cup.alive.contains(&club) || cup.rounds[..=ri].iter().any(|x| x.entrants.contains(&club)) {
                out.push(r.date);
            }
        }
    }
    for c in career.season.continental.iter().filter(|c| c.winner.is_none() && c.clubs.contains(&club)) {
        for r in c.rounds.iter().filter(|r| !r.drawn) {
            out.extend(r.dates.iter().copied());
        }
    }
    out.extend(super::euro::maybe_busy(career, club));
    out
}

/// Sets the days and kick-off times of league rounds coming up within the
/// notice period. Runs at the start of a season and every day after; does
/// nothing for rounds already set. Returns the user's fixtures that moved
/// (id, old date) so the caller can tell them.
pub fn pick(world: &World, career: &mut Career) -> Vec<(u32, Date)> {
    let today = career.date;
    // The first picks, made with the fixture list, cover the opening five
    // weeks; after that they come about five weeks ahead.
    let opening = super::calendar::SeasonDates::new(career.season.year).league_start.add_days(NOTICE);
    let horizon = today.add_days(NOTICE).max(opening);
    // League rounds with no times yet, per competition.
    let mut rounds: BTreeMap<(Id, u16), Vec<usize>> = BTreeMap::new();
    let mut last_round: BTreeMap<Id, u16> = BTreeMap::new();
    for (i, f) in career.season.fixtures.iter().enumerate() {
        if f.kind != FixtureKind::League {
            continue;
        }
        let e = last_round.entry(f.competition_id).or_insert(0);
        *e = (*e).max(f.round);
        if f.kickoff == 0 && f.result.is_none() && f.date > today && f.date <= horizon {
            rounds.entry((f.competition_id, f.round)).or_default().push(i);
        }
    }
    if rounds.is_empty() {
        return Vec::new();
    }
    let user = career.club_id;
    let mut moved = Vec::new();
    // Rounds in date order, so earlier moves are seen by later ones.
    let mut order: Vec<((Id, u16), Vec<usize>)> = rounds.into_iter().collect();
    order.sort_by_key(|((comp, round), idx)| (career.season.fixtures[idx[0]].date, *comp, *round));
    for ((comp_id, round), idx) in order {
        let Some(comp) = world.competitions.iter().find(|c| c.id == comp_id && c.kind == CompetitionKind::League) else { continue };
        let nation = if comp.nation.is_empty() { "ENG" } else { comp.nation.as_str() };
        let prof = profile(nation, comp.tier.unwrap_or(1));
        let base = career.season.fixtures[idx[0]].date;
        let mut rng = Rng::new(career.seed).fork(&format!("tv-{}-{}-{round}", career.season.year, comp.key));
        let tv_quota = super::extra::finance::TV_PICKS();
        // Most attractive games first: both clubs' standing, where they sit
        // in the table, and a little luck so the same clubs are not always
        // on.
        let table = career.table(comp_id);
        let pos = |c: Id| table.iter().position(|r| r.club_id == c).unwrap_or(table.len());
        let n = table.len().max(1) as f64;
        let mut ranked: Vec<(usize, f64)> = idx
            .iter()
            .map(|&i| {
                let f = &career.season.fixtures[i];
                let rep = |c: Id| world.club(c).map(|x| f64::from(x.reputation)).unwrap_or(50.0);
                let high = |c: Id| 1.0 - pos(c) as f64 / n;
                let appeal = rep(f.home) + rep(f.away) + 25.0 * (high(f.home) + high(f.away)) + rng.uniform(0.0, 30.0);
                (i, appeal)
            })
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        // Final day: everyone kicks off at once; the top `tv_quota` games are shown live.
        if Some(&round) == last_round.get(&comp_id) {
            for (rank, &(i, _)) in ranked.iter().enumerate() {
                let f = &mut career.season.fixtures[i];
                let old = f.date;
                f.date = base.add_days(prof.last.0);
                f.kickoff = prof.last.1;
                f.televised = rank < tv_quota;
                if (f.home == user || f.away == user) && f.date != old {
                    moved.push((f.id, old));
                }
            }
            continue;
        }
        let midweek = base.weekday() < 5;
        let (picks, main) = if midweek { (prof.midweek, prof.mid_main) } else { (prof.picks, prof.main) };
        let mut slots: Vec<(i64, u16)> = Vec::new();
        for sl in picks {
            if rng.chance(sl.chance) {
                slots.extend(std::iter::repeat((sl.day, sl.minute)).take(usize::from(sl.count)));
            }
        }
        let mut taken = vec![false; ranked.len()];
        let mut plan: BTreeMap<usize, (i64, u16)> = BTreeMap::new();
        for slot in slots {
            // The most attractive game that can be moved there.
            for (k, &(i, _)) in ranked.iter().enumerate() {
                if taken[k] {
                    continue;
                }
                if fits(career, i, base.add_days(slot.0)) {
                    taken[k] = true;
                    plan.insert(i, slot);
                    break;
                }
            }
        }
        for (k, &(i, _)) in ranked.iter().enumerate() {
            if !taken[k] {
                let slot = if fits(career, i, base.add_days(main.0)) { main } else { (0, default_kickoff(base)) };
                plan.insert(i, slot);
            }
        }
        // Apply slots in appeal order so at most `tv_quota` matches picked for
        // broadcast slots earn live television status (even in leagues like
        // Spain or Italy where every game gets its own staggered kick-off).
        let mut tv_picked = 0usize;
        for (k, &(i, _)) in ranked.iter().enumerate() {
            let (day, minute) = plan[&i];
            let f = &career.season.fixtures[i];
            let mine = f.home == user || f.away == user;
            let (was, new_date) = (f.date, base.add_days(day));
            // Never move the user's match onto a day, or away from a day,
            // that already has plans in the diary.
            if mine && new_date != was && diary_busy(career, was, new_date) {
                career.season.fixtures[i].kickoff = default_kickoff(was);
                career.season.fixtures[i].televised = false;
                continue;
            }
            let f = &mut career.season.fixtures[i];
            let old = f.date;
            f.date = new_date;
            f.kickoff = minute;
            let is_tv = taken[k] && tv_picked < tv_quota;
            f.televised = is_tv;
            if is_tv {
                tv_picked += 1;
            }
            if mine && (new_date != old || minute != default_kickoff(old)) {
                moved.push((f.id, old));
            }
        }
    }
    moved
}

/// Whether fixture `i` can be played on `date`: both clubs keep their rest
/// days around every other match they have or may have.
fn fits(career: &Career, i: usize, date: Date) -> bool {
    let f = &career.season.fixtures[i];
    if super::calendar::no_match_day(date) {
        return false;
    }
    if date == f.date {
        return true;
    }
    for club in [f.home, f.away] {
        let others = career.season.fixtures.iter().enumerate().filter(|(j, g)| *j != i && (g.home == club || g.away == club)).map(|(_, g)| g.date);
        for d in others.chain(maybe_busy(career, club)) {
            if date.days_until(d).abs() < REST {
                return false;
            }
        }
    }
    true
}

/// Whether `club`'s matches other than fixture `i`, and the dates it may
/// still have to play on, all keep `rest` days clear of `date`.
fn rested(career: &Career, i: usize, club: Id, date: Date, rest: i64) -> bool {
    let others = career.season.fixtures.iter().enumerate().filter(|(j, g)| *j != i && (g.home == club || g.away == club)).map(|(_, g)| g.date);
    others.chain(maybe_busy(career, club)).all(|d| date.days_until(d).abs() >= rest)
}

/// League matches that a European tie (or any other match) has since been
/// drawn on top of: a club cannot play twice within two days, so the
/// league moves its match to the nearest day in the week that leaves both
/// clubs their rest, or failing that puts it back to a free day later on,
/// as leagues do for their clubs in Europe. Only when the season has no
/// such day left does it settle for one clear day. Returns the user's fixtures
/// that moved (id, old date).
fn make_room(career: &mut Career) -> Vec<(u32, Date)> {
    let soon = career.date.add_days(1);
    let user = career.club_id;
    // Each club's matches in date order, to find two within two days.
    let mut by_club: BTreeMap<Id, Vec<(Date, usize)>> = BTreeMap::new();
    for (i, f) in career.season.fixtures.iter().enumerate() {
        by_club.entry(f.home).or_default().push((f.date, i));
        by_club.entry(f.away).or_default().push((f.date, i));
    }
    let movable = |i: usize| {
        let f = &career.season.fixtures[i];
        f.kind == FixtureKind::League && f.result.is_none() && f.date > soon
    };
    let mut clashing: Vec<usize> = Vec::new();
    for days in by_club.values_mut() {
        days.sort_unstable();
        for w in days.windows(2) {
            if w[0].0.days_until(w[1].0) < 2 {
                // The league match gives way, the later one if both are.
                if let Some(i) = [w[1].1, w[0].1].into_iter().find(|&i| movable(i)) {
                    clashing.push(i);
                }
            }
        }
    }
    clashing.sort_unstable();
    clashing.dedup();
    let mut moved = Vec::new();
    for i in clashing {
        let f = &career.season.fixtures[i];
        let (home, away, base, comp) = (f.home, f.away, f.date, f.competition_id);
        // An earlier move may have settled it.
        let apart = |club: Id| {
            career.season.fixtures.iter().enumerate().all(|(j, g)| j == i || (g.home != club && g.away != club) || base.days_until(g.date).abs() >= 2)
        };
        if apart(home) && apart(away) {
            continue;
        }
        let last = career.season.fixtures.iter().filter(|g| g.competition_id == comp).map(|g| g.date).max().unwrap_or(base);
        let near = [2i64, -2, 3, -3, 4, -4, 5, -5, 6, -6];
        let free = |k: i64, rest: i64| {
            let d = base.add_days(k);
            d > soon && d < last && !super::calendar::no_match_day(d) && rested(career, i, home, d, rest) && rested(career, i, away, d, rest)
        };
        // With no such day yet, wait while there is time: a tie still to be
        // settled may free one. Then one clear day has to do.
        let rested_day = near.iter().copied().chain(7..=56).find(|&k| free(k, REST));
        let waiting = career.date.days_until(base) > REST;
        let Some(k) = rested_day.or_else(|| near.iter().copied().find(|&k| !waiting && free(k, 2))) else { continue };
        let day = base.add_days(k);
        let f = &mut career.season.fixtures[i];
        f.date = day;
        // Its time is set now, so the broadcasters' picks leave it there.
        f.kickoff = default_kickoff(day);
        if f.home == user || f.away == user {
            moved.push((f.id, base));
        }
    }
    moved
}

fn diary_busy(career: &Career, a: Date, b: Date) -> bool {
    career.agenda.entries.iter().any(|e| (e.date == a || e.date == b) && e.status == super::agenda::Status::Planned && e.kind != super::agenda::Kind::Travel)
}

/// Tells the user when their match moved, and runs the picks.
pub fn daily(world: &World, career: &mut Career) {
    let room = make_room(career);
    let moved = pick(world, career);
    for &(id, old) in &room {
        let Some(f) = career.season.fixtures.iter().find(|f| f.id == id).cloned() else { continue };
        let club = career.club_id;
        let opp = if f.home == club { f.away } else { f.home };
        let opp_name = world.club(opp).map(|c| c.name.clone()).unwrap_or_default();
        let comp = world.competition(f.competition_id).map(|c| c.name.clone()).unwrap_or_default();
        let venue = if f.home == club { "at home to" } else { "away to" };
        let when = format!("{} {} {}", weekday_name(f.date), f.date, clock(f.ko()));
        let body = format!(
            "Our {comp} match {venue} {opp_name} has been moved from {} {old} to {when}, so that no club plays twice within two days. Travel, training and the diary follow the new date.",
            weekday_name(old)
        );
        career.message("League office", &format!("Fixture moved: {opp_name}"), body);
    }
    for (id, old) in moved {
        let Some(f) = career.season.fixtures.iter().find(|f| f.id == id).cloned() else { continue };
        let club = career.club_id;
        let opp = if f.home == club { f.away } else { f.home };
        let opp_name = world.club(opp).map(|c| c.name.clone()).unwrap_or_default();
        let comp = world.competition(f.competition_id).map(|c| c.name.clone()).unwrap_or_default();
        let venue = if f.home == club { "at home to" } else { "away to" };
        let when = format!("{} {} {}", weekday_name(f.date), f.date, clock(f.kickoff));
        let body = if f.date != old {
            format!(
                "Our {comp} match {venue} {opp_name} has been moved from {} {old} to {when} for live television coverage. Travel, training and the diary follow the new date.",
                weekday_name(old)
            )
        } else {
            format!("Kick-off for our {comp} match {venue} {opp_name} on {when} is confirmed by the league for the broadcasters.")
        };
        let subject = if f.date != old { format!("Fixture moved for TV: {opp_name}") } else { format!("Kick-off confirmed: {opp_name}") };
        career.message("League office", &subject, body);
    }
}

pub fn weekday_name(d: Date) -> &'static str {
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][usize::from(d.weekday().min(6))]
}

impl Fixture {
    /// Kick-off, minutes after midnight: the time set by the league, or the
    /// usual time for the day while it is still to be confirmed.
    pub fn ko(&self) -> u16 {
        if self.kickoff > 0 {
            self.kickoff
        } else {
            default_kickoff(self.date)
        }
    }
}
