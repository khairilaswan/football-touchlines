//! Youth fixtures: league phases (round robins, a set number of games from
//! a draw, regional groups), then single-match knockouts.

use std::collections::{BTreeMap, BTreeSet};

use super::{crown, CompState, KoRound, YFixture};
use crate::career::calendar::round_robin;
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, World, YouthCompetition};
use crate::rng::Rng;

/// Sets up a league competition's season: its groups and league fixtures.
pub fn league(world: &World, career: &mut Career, y: &YouthCompetition, entrants: &[Id], today: Date, rng: &mut Rng) -> CompState {
    let _ = world;
    let weekday = if y.squad_tier == "youth" { 5 } else { 0 };
    let groups: Vec<(String, Vec<Id>)> = if y.format.groups.is_empty() {
        vec![(String::new(), entrants.to_vec())]
    } else {
        let mut gs: Vec<(String, Vec<Id>)> =
            y.format.groups.iter().map(|g| (g.name.clone(), g.clubs.iter().copied().filter(|c| entrants.contains(c)).collect::<Vec<Id>>())).filter(|g| g.1.len() >= 2).collect();
        // Entrants missing from every group join the smallest.
        for &c in entrants {
            if !gs.iter().any(|g| g.1.contains(&c)) {
                if let Some(g) = gs.iter_mut().min_by_key(|g| g.1.len()) {
                    g.1.push(c);
                }
            }
        }
        if gs.is_empty() {
            vec![(String::new(), entrants.to_vec())]
        } else {
            gs
        }
    };
    let robins = if y.round_robins == 0 { 2 } else { usize::from(y.round_robins) };
    let per_group: Vec<Vec<Vec<(Id, Id)>>> = groups
        .iter()
        .map(|(_, clubs)| if y.format.games > 0 { games_rounds(clubs, usize::from(y.format.games), rng) } else { crate::career::calendar::league_rounds(clubs, robins, rng) })
        .collect();
    let n_rounds = per_group.iter().map(|r| r.len()).max().unwrap_or(0);
    let year = career.season.year;
    let dates = league_dates(year, today, weekday, n_rounds, y.format.playoff > 0);
    for (g, rounds) in per_group.iter().enumerate() {
        for (r, pairs) in rounds.iter().enumerate() {
            let Some(&date) = dates.get(r) else { continue };
            for &(home, away) in pairs {
                add(career, y.id, "league", g as u8, r as u16, None, 0, date, home, away, false, false);
            }
        }
    }
    CompState {
        id: y.id,
        name: y.name.clone(),
        age: y.age_group.clone(),
        tier: y.squad_tier.clone(),
        nation: y.nation.clone(),
        groups,
        stage: "league".into(),
        weekday,
        playoff: y.format.playoff,
        final_four: y.format.final_four,
        style: y.format.style.clone(),
        ..Default::default()
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn add(career: &mut Career, comp: Id, stage: &str, group: u8, round: u16, tie: Option<u16>, leg: u8, date: Date, home: Id, away: Id, neutral: bool, knockout: bool) {
    career.youth.next_id += 1;
    let id = career.youth.next_id;
    career.youth.fixtures.push(YFixture { id, comp, stage: stage.into(), group, round, tie, leg, date, home, away, neutral, knockout, result: None });
}

/// Rounds where each club plays `games` matches against different
/// opponents (Premier League 2: 20 from a league of 31). The opening rounds
/// of a shuffled round robin, plus one round for the clubs a bye left a
/// match short.
pub fn games_rounds(clubs: &[Id], games: usize, rng: &mut Rng) -> Vec<Vec<(Id, Id)>> {
    let full = round_robin(clubs, rng);
    let single = full.len() / 2;
    if games >= single {
        return full.into_iter().take(single).collect();
    }
    let mut rounds: Vec<Vec<(Id, Id)>> = full.into_iter().take(games).collect();
    let mut played: BTreeMap<Id, usize> = clubs.iter().map(|&c| (c, 0)).collect();
    let mut met: BTreeSet<(Id, Id)> = BTreeSet::new();
    for r in &rounds {
        for &(h, a) in r {
            *played.entry(h).or_default() += 1;
            *played.entry(a).or_default() += 1;
            met.insert((h.min(a), h.max(a)));
        }
    }
    let short: Vec<Id> = played.iter().filter(|(_, n)| **n < games).map(|(c, _)| *c).collect();
    // Pair the clubs a game short with clubs they have not met (a small
    // search); only if there is no such pairing, allow a repeat.
    fn search(left: &mut Vec<Id>, met: &BTreeSet<(Id, Id)>, out: &mut Vec<(Id, Id)>, budget: &mut u32) -> bool {
        let Some(a) = left.pop() else { return true };
        for k in 0..left.len() {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            let b = left[k];
            if met.contains(&(a.min(b), a.max(b))) {
                continue;
            }
            left.remove(k);
            out.push((a, b));
            if search(left, met, out, budget) {
                return true;
            }
            out.pop();
            left.insert(k, b);
        }
        left.push(a);
        false
    }
    let mut order = short;
    rng.shuffle(&mut order);
    // With an odd number short, one club stays a game short.
    if order.len() % 2 == 1 {
        order.pop();
    }
    let mut best: Vec<(Id, Id)> = Vec::new();
    let mut budget = 200_000;
    if !search(&mut order.clone(), &met, &mut best, &mut budget) {
        best.clear();
        let mut left = order;
        while left.len() >= 2 {
            let a = left.pop().unwrap_or_default();
            let k = left.iter().position(|&b| !met.contains(&(a.min(b), a.max(b)))).unwrap_or(0);
            best.push((a, left.remove(k)));
        }
    }
    let extra: Vec<(Id, Id)> = best.into_iter().map(|(a, b)| if rng.chance(0.5) { (a, b) } else { (b, a) }).collect();
    if !extra.is_empty() {
        let at = rounds.len() / 2;
        rounds.insert(at, extra);
    }
    rounds
}

/// `n` league dates on a weekday, spread from mid-August to the end of
/// April (to mid-April when play-offs follow), with a second midweek slot
/// when there are more rounds than weeks. None over Christmas.
pub fn league_dates(year: i32, today: Date, weekday: u8, n: usize, playoffs: bool) -> Vec<Date> {
    if n == 0 {
        return Vec::new();
    }
    let start = Date::new(year, 8, 16).max(today.add_days(1));
    let end = if playoffs { Date::new(year + 1, 4, 12) } else { Date::new(year + 1, 5, 3) };
    let end = end.max(start.add_days(7 * n as i64 / 2 + 7));
    let christmas = |d: Date| (d.month == 12 && d.day >= 21) || (d.month == 1 && d.day <= 3);
    let mut slots: Vec<Date> = Vec::new();
    let mut d = start.next_weekday(weekday);
    while d <= end {
        if !christmas(d) {
            slots.push(d);
        }
        d = d.add_days(7);
    }
    if slots.len() < n {
        let mid = (weekday + 3) % 7;
        let mut d = start.next_weekday(mid);
        while d <= end {
            if !christmas(d) {
                slots.push(d);
            }
            d = d.add_days(7);
        }
        slots.sort();
    }
    while slots.len() < n {
        let last = *slots.last().unwrap_or(&start);
        slots.push(last.add_days(7));
    }
    // Spread the rounds evenly over the slots.
    let m = slots.len();
    (0..n).map(|i| slots[(i * m) / n]).collect()
}

/// Bracket order for a seeded knockout of `n` (a power of two): seed 1
/// meets seed n, and the top two can only meet in the final.
pub fn bracket(n: usize) -> Vec<usize> {
    let mut order = vec![1usize];
    while order.len() < n {
        let size = order.len() * 2;
        order = order.iter().flat_map(|&s| [s, size + 1 - s]).collect();
    }
    order
}

pub fn round_key(teams: usize) -> (&'static str, &'static str) {
    match teams {
        2 => ("final", "Final"),
        4 => ("sf", "Semi-finals"),
        8 => ("qf", "Quarter-finals"),
        16 => ("r16", "Round of 16"),
        32 => ("r32", "Round of 32"),
        _ => ("r64", "Round of 64"),
    }
}

/// After the league phase: the play-offs, or the champions.
pub fn after_league(world: &World, career: &mut Career, i: usize) {
    let c = career.youth.comps[i].clone();
    let tables: Vec<Vec<super::Row>> = (0..c.groups.len()).map(|g| career.youth.table(c.id, g as u8)).collect();
    if c.playoff == 0 {
        let top = tables.first().and_then(|t| t.first()).map(|r| r.club_id);
        let second = tables.first().and_then(|t| t.get(1)).map(|r| r.club_id);
        if let Some(w) = top {
            crown(world, career, i, w, second);
        }
        return;
    }
    // Qualifiers in seed order: group winners first, then runners-up...
    let per = usize::from(c.playoff);
    let mut seeds: Vec<Id> = Vec::new();
    for place in 0..per {
        let mut rank: Vec<&super::Row> = tables.iter().filter_map(|t| t.get(place)).collect();
        rank.sort_by(|a, b| b.points.cmp(&a.points).then(b.gd().cmp(&a.gd())).then(b.goals_for.cmp(&a.goals_for)));
        seeds.extend(rank.into_iter().map(|r| r.club_id));
    }
    let mut size = 1;
    while size * 2 <= seeds.len() {
        size *= 2;
    }
    seeds.truncate(size);
    if seeds.len() < 2 {
        if let Some(&w) = seeds.first() {
            crown(world, career, i, w, None);
        }
        return;
    }
    let order = bracket(size);
    let ties: Vec<(Id, Id)> = order.chunks(2).map(|p| (seeds[p[0] - 1], seeds[p[1] - 1])).collect();
    let last = career.youth.fixtures.iter().filter(|f| f.comp == c.id).map(|f| f.date).max().unwrap_or(career.date);
    let mut rng = crate::rng::Rng::new(career.seed).fork(&format!("youth-ko-{}-{}", c.id, career.youth.year));
    // Two group winners: a national final, at home to whoever the draw picks.
    let ties = if size == 2 && c.groups.len() > 1 && rng.chance(0.5) { vec![(ties[0].1, ties[0].0)] } else { ties };
    add_round(career, i, ties, next_slot(last, c.weekday), 1);
}

/// The next match day on the competition's weekday, a week on.
pub fn next_slot(after: Date, weekday: u8) -> Date {
    after.add_days(5).next_weekday(weekday)
}

/// Adds a knockout round with its fixtures.
pub fn add_round(career: &mut Career, i: usize, ties: Vec<(Id, Id)>, date: Date, legs: u8) {
    let c = &career.youth.comps[i];
    let (id, final_four) = (c.id, c.final_four);
    let (key, name) = round_key(ties.len() * 2);
    let neutral = final_four && ties.len() <= 2;
    let dates: Vec<Date> = if legs == 2 { vec![date, date.add_days(7)] } else { vec![date] };
    for (k, &(h, a)) in ties.iter().enumerate() {
        if legs == 2 {
            add(career, id, key, 0, 0, Some(k as u16), 1, dates[0], h, a, false, false);
            add(career, id, key, 0, 0, Some(k as u16), 2, dates[1], a, h, false, true);
        } else {
            add(career, id, key, 0, 0, Some(k as u16), 0, date, h, a, neutral, true);
        }
    }
    let c = &mut career.youth.comps[i];
    c.stage = "knockout".into();
    c.rounds.push(KoRound { key: key.into(), name: name.into(), winners: vec![None; ties.len()], ties, legs, dates, byes: Vec::new() });
}

/// Who went through a tie.
pub fn tie_winner(career: &Career, comp: Id, stage: &str, tie: u16) -> Option<Id> {
    let legs: Vec<&YFixture> = career.youth.fixtures.iter().filter(|f| f.comp == comp && f.stage == stage && f.tie == Some(tie)).collect();
    let last = legs.iter().max_by_key(|f| f.leg)?;
    let r = last.result.as_ref()?;
    if legs.len() == 1 {
        return Some(if r.home > r.away || r.penalties.is_some_and(|(h, a)| h > a) { last.home } else { last.away });
    }
    // Two legs: aggregate, then the second leg's penalties.
    let first = legs.iter().find(|f| f.leg == 1)?.result.as_ref()?;
    let second_home = last.home;
    let home_total = u16::from(r.home) + u16::from(first.away);
    let away_total = u16::from(r.away) + u16::from(first.home);
    Some(match home_total.cmp(&away_total) {
        std::cmp::Ordering::Greater => second_home,
        std::cmp::Ordering::Less => last.away,
        std::cmp::Ordering::Equal => {
            if r.penalties.is_some_and(|(h, a)| h > a) {
                second_home
            } else {
                last.away
            }
        }
    })
}

/// After a knockout round: the next round, or the champions.
pub fn after_round(world: &World, career: &mut Career, i: usize) {
    let c = career.youth.comps[i].clone();
    let Some(round) = c.rounds.last() else { return };
    let winners: Vec<Id> = (0..round.ties.len()).filter_map(|k| tie_winner(career, c.id, &round.key, k as u16)).collect();
    if let Some(r) = career.youth.comps[i].rounds.last_mut() {
        r.winners = winners.iter().copied().map(Some).collect();
    }
    let mut through: Vec<Id> = round.byes.clone();
    through.extend(winners.iter().copied());
    if round.ties.len() == 1 && round.byes.is_empty() {
        let w = winners.first().copied();
        let (h, a) = round.ties[0];
        if let Some(w) = w {
            let ru = if w == h { a } else { h };
            crown(world, career, i, w, Some(ru));
        }
        return;
    }
    if through.len() < 2 {
        if let Some(&w) = through.first() {
            crown(world, career, i, w, None);
        }
        return;
    }
    let last_date = round.dates.last().copied().unwrap_or(career.date);
    let mut rng = crate::rng::Rng::new(career.seed).fork(&format!("youth-draw-{}-{}-{}", c.id, career.youth.year, round.key));
    // The UEFA Youth League draws its rounds openly; other knockouts keep
    // the bracket.
    let ties: Vec<(Id, Id)> = if c.style == "uefa_youth_league" {
        let mut pool = through.clone();
        rng.shuffle(&mut pool);
        pool.chunks(2).filter(|p| p.len() == 2).map(|p| (p[0], p[1])).collect()
    } else {
        through.chunks(2).filter(|p| p.len() == 2).map(|p| (p[0], p[1])).collect()
    };
    let date = if c.style == "uefa_youth_league" {
        super::formats::uyl_date(career.youth.year, ties.len() * 2).unwrap_or_else(|| next_slot(last_date, c.weekday))
    } else {
        next_slot(last_date, c.weekday)
    };
    add_round(career, i, ties, date, 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pl2_gives_every_club_twenty_games() {
        let clubs: Vec<Id> = (1..=31).collect();
        let mut rng = Rng::new(7);
        let rounds = games_rounds(&clubs, 20, &mut rng);
        let mut games: BTreeMap<Id, usize> = BTreeMap::new();
        let mut pairs = BTreeSet::new();
        for r in &rounds {
            let mut seen = BTreeSet::new();
            for &(h, a) in r {
                assert!(seen.insert(h) && seen.insert(a), "a club plays twice in one round");
                *games.entry(h).or_default() += 1;
                *games.entry(a).or_default() += 1;
                assert!(pairs.insert((h.min(a), h.max(a))), "two clubs meet twice");
            }
        }
        // 31 is odd, so one club is left with 19.
        assert_eq!(games.len(), 31);
        assert!(games.values().all(|&n| n == 20 || n == 19));
        assert!(games.values().filter(|&&n| n == 19).count() <= 1);
    }

    #[test]
    fn seeded_bracket_keeps_top_two_apart() {
        assert_eq!(bracket(4), vec![1, 4, 2, 3]);
        let b = bracket(16);
        assert_eq!(b.len(), 16);
        let one = b.iter().position(|&s| s == 1).unwrap();
        let two = b.iter().position(|&s| s == 2).unwrap();
        assert!(one < 8 && two >= 8);
    }

    #[test]
    fn league_dates_skip_christmas_and_stay_in_order() {
        let dates = league_dates(2026, Date::new(2026, 7, 1), 6, 30, true);
        assert_eq!(dates.len(), 30);
        assert!(dates.windows(2).all(|w| w[0] <= w[1]));
        assert!(dates.iter().all(|d| !((d.month == 12 && d.day >= 21) || (d.month == 1 && d.day <= 3))));
        assert!(*dates.last().unwrap() <= Date::new(2027, 4, 12));
    }
}
