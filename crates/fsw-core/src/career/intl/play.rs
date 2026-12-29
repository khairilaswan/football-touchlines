//! Squads, friendlies and the matches themselves.

use std::collections::BTreeMap;

use super::comps::{add_fixture, home_venue, venue_capacity};
use super::data::{self, confed_of};
use super::setup::eligible;
use super::{windows_of, Intl, IntlFixture, Request};
use crate::career::calendar::{FixtureResult, GoalNote};
use crate::career::Career;
use crate::date::Date;
use crate::matchsim::{self, EventKind, MatchConditions, MatchOutcome, TeamSheet, Weather};
use crate::model::{Id, Player, Position, StaffRole, World};
use crate::rng::{hash_str, Rng};

/// Days before a window's first match that squads are named.
pub const ANNOUNCE: i64 = 10;

pub fn coach<'a>(world: &'a World, code: &str) -> Option<&'a crate::model::Staff> {
    world.staff.iter().find(|s| s.role == StaffRole::NationalCoach && s.profile.national_team.as_deref() == Some(code))
}

pub fn nation_name(world: &World, code: &str) -> String {
    world
        .nations
        .iter()
        .find(|n| n.code == code)
        .map(|n| n.name.clone())
        .or_else(|| data::nation(code).map(|n| n.name.clone()))
        .unwrap_or_else(|| code.to_string())
}

/// World ranking places from the points.
pub fn rank_nations(world: &mut World, intl: &Intl) {
    for (i, code) in intl.ranked().iter().enumerate() {
        if let Some(n) = world.nations.iter_mut().find(|n| &n.code == code) {
            n.record.ranking = i as u16 + 1;
            n.record.ranking_points = intl.points(code).max(0.0).round() as u32;
        }
    }
}

pub(crate) fn group_of(p: Position) -> usize {
    match p {
        Position::GK => 0,
        Position::LB | Position::CB | Position::RB => 1,
        Position::DM | Position::CM | Position::AM => 2,
        _ => 3,
    }
}

/// The best players of each nation by primary nationality, for deciding
/// whether a dual national is wanted by his first nation.
pub(crate) fn primary_cutoffs(world: &World) -> BTreeMap<String, u8> {
    let mut by: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
    for p in &world.players {
        by.entry(p.person.nationality.as_str()).or_default().push(p.ability);
    }
    by.into_iter()
        .map(|(c, mut v)| {
            v.sort_unstable_by(|a, b| b.cmp(a));
            (c.to_string(), v.get(39).copied().unwrap_or(0))
        })
        .collect()
}

/// The coach picks a squad of `size` (23 in a window, 26 for a tournament):
/// three goalkeepers and a balance of defenders, midfielders and forwards,
/// the best available by ability and club form, with a little loyalty to
/// the players he has picked before.
pub fn pick_squad(world: &World, career: &Career, code: &str, size: usize, first_match: Date, cutoffs: &BTreeMap<String, u8>) -> Vec<Id> {
    let regulars = career.intl.teams.get(code).map(|t| t.regulars.clone()).unwrap_or_default();
    let days = career.date.days_until(first_match).max(0) as u16;
    let mut cands: Vec<(f32, &Player)> = world
        .players
        .iter()
        .filter(|p| eligible(p, code) && world.age(&p.person) >= 17)
        .filter(|p| {
            // A dual national: his first nation has first call.
            p.person.nationality == code
                || p.person.identity.international_nation.as_deref() == Some(code)
                || cutoffs.get(&p.person.nationality).is_none_or(|&c| p.ability < c)
                || !career.intl.teams.contains_key(&p.person.nationality)
        })
        .filter(|p| career.players.get(&p.id).is_none_or(|s| s.injury_days <= days + 2 && s.global_ban == 0))
        .map(|p| {
            let s = career.players.get(&p.id);
            let form = s.filter(|s| s.apps >= 3).map(|s| (s.rating_sum / f32::from(s.apps) - 6.6) * 4.0).unwrap_or(0.0).clamp(-4.0, 4.0);
            let age = world.age(&p.person);
            let old = if age >= 34 { (age - 33) as f32 * 1.5 } else { 0.0 };
            let loyal = if regulars.contains(&p.id) { 1.5 } else { 0.0 } + f32::from(p.caps.min(60)) * 0.03;
            let unattached = if p.club_id.is_none() { 3.5 } else { 0.0 };
            (f32::from(p.ability) + form + loyal - old - unattached, p)
        })
        .collect();
    cands.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    let want = if size >= 26 { [3usize, 9, 8, 6] } else { [3usize, 8, 7, 5] };
    let mut out: Vec<Id> = Vec::new();
    let mut have = [0usize; 4];
    for (_, p) in &cands {
        let g = group_of(p.position);
        if have[g] < want[g] {
            have[g] += 1;
            out.push(p.id);
        }
    }
    for (_, p) in &cands {
        if out.len() >= size {
            break;
        }
        if p.position != Position::GK && !out.contains(&p.id) {
            out.push(p.id);
        }
    }
    out.truncate(size);
    // Goalkeepers first, then by position, as squad lists are printed.
    out.sort_by_key(|id| world.player(*id).map(|p| (Position::ALL.iter().position(|x| *x == p.position).unwrap_or(9), p.id)).unwrap_or((9, *id)));
    out
}

/// Friendlies for nations with nothing on a window's match days: neighbours
/// in the ranking, mostly from their own confederation, not the same
/// opponent as last time.
fn friendlies(world: &World, career: &mut Career, w: [Date; 2]) {
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("intl-friendlies-{}", w[0])));
    // Nations at an upcoming tournament play one warm-up at most.
    let soon: Vec<String> = career
        .intl
        .fixtures
        .iter()
        .filter(|f| super::crowns::is_finals(&f.edition) && f.date > w[1] && w[1].days_until(f.date) < 21)
        .flat_map(|f| [f.home.clone(), f.away.clone()])
        .collect();
    let recent: Vec<(String, String)> =
        career.intl.fixtures.iter().filter(|f| f.edition == "friendly" && f.date.days_until(w[0]) < 400).map(|f| (f.home.clone(), f.away.clone())).collect();
    // Teams in a knockout round played in this window: the next round
    // (a final, a play-off final) is drawn only once it is played.
    let mut knockout: Vec<String> = Vec::new();
    for e in career.intl.editions.iter().filter(|e| !e.done) {
        for s in e.stages.iter().filter(|s| !s.done && !s.ties.is_empty()) {
            let here = career.intl.fixtures.iter().any(|f| f.edition == e.key && f.stage == s.key && f.date >= w[0].add_days(-4) && f.date <= w[1].add_days(3));
            if here {
                knockout.extend(s.ties.iter().flat_map(|t| [t.a.clone(), t.b.clone()]));
                // The seeds of the play-off tournament wait for the final.
                if e.key.starts_with("globe_po") {
                    knockout.extend(e.playoff.iter().cloned());
                }
            }
        }
    }
    for (k, day) in w.iter().enumerate() {
        let busy: Vec<&String> = career.intl.fixtures.iter().filter(|f| f.date.days_until(*day).abs() <= 1).flat_map(|f| [&f.home, &f.away]).collect();
        let mut free: Vec<String> =
            career.intl.ranked().into_iter().filter(|c| !busy.contains(&c) && !knockout.contains(c) && !(k == 1 && soon.contains(c))).collect();
        let mut pairs: Vec<(String, String)> = Vec::new();
        while free.len() >= 2 {
            let a = free.remove(0);
            let same = rng.chance(0.65);
            let pick = free
                .iter()
                .take(12)
                .position(|b| (!same || confed_of(b) == confed_of(&a)) && !recent.iter().any(|(x, y)| (x == &a && y == b) || (x == b && y == &a)))
                .or_else(|| free.iter().take(6).position(|_| true));
            let Some(i) = pick else { break };
            let b = free.remove(i);
            // Travel: across confederations only one in three.
            if confed_of(&a) != confed_of(&b) && !rng.chance(0.35) && free.len() > 4 {
                free.push(b);
                continue;
            }
            pairs.push(if rng.chance(0.5) { (a, b) } else { (b, a) });
        }
        for (h, a) in pairs {
            let v = home_venue(world, &h);
            add_fixture(&mut career.intl, "friendly", "friendly", "Friendly".into(), None, None, *day, &h, &a, false, v, false, 0, 10);
        }
    }
}

/// Squads for the window or tournament ahead, friendlies to fill the
/// window, and the call-ups the player's club hears about.
pub fn announce(world: &mut World, career: &mut Career) {
    let today = career.date;
    let mut named: Vec<(String, Vec<Id>, Date, Date)> = Vec::new();
    // Tournaments: 26 players, named a little over two weeks before.
    let tournaments: Vec<(String, Date, Date)> = career
        .intl
        .editions
        .iter()
        .filter(|e| super::crowns::is_finals(&e.key) && !e.done)
        .filter_map(|e| {
            let fx: Vec<&IntlFixture> = career.intl.fixtures.iter().filter(|f| f.edition == e.key).collect();
            let first = fx.iter().map(|f| f.date).min()?;
            Some((e.key.clone(), first, first.add_days(40)))
        })
        .collect();
    let cutoffs = primary_cutoffs(world);
    for (key, first, last) in &tournaments {
        if today != first.add_days(-16) {
            continue;
        }
        let teams: Vec<String> =
            career.intl.edition(key).and_then(|e| e.stage("groups")).map(|s| s.groups.iter().flat_map(|g| g.teams.clone()).collect()).unwrap_or_default();
        for code in teams {
            let squad = pick_squad(world, career, &code, 26, *first, &cutoffs);
            named.push((code, squad, first.add_days(-7), *last));
        }
    }
    for w in windows_of(today.year) {
        if today != w[0].add_days(-ANNOUNCE) {
            continue;
        }
        friendlies(world, career, w);
        let mut teams: Vec<String> =
            career.intl.fixtures.iter().filter(|f| f.date >= w[0].add_days(-2) && f.date <= w[1]).flat_map(|f| [f.home.clone(), f.away.clone()]).collect();
        teams.sort();
        teams.dedup();
        for code in teams {
            // Already named for a tournament starting soon.
            if named.iter().any(|n| n.0 == code) || career.intl.away.values().any(|a| a.2 == code && a.1 > w[1]) {
                continue;
            }
            let squad = pick_squad(world, career, &code, 23, w[0], &cutoffs);
            named.push((code, squad, w[0].add_days(-3), w[1].add_days(1)));
        }
    }
    if named.is_empty() {
        return;
    }
    let club = career.club_id;
    let mut ours: Vec<String> = Vec::new();
    for (code, squad, from, until) in named {
        for id in &squad {
            career.intl.away.insert(*id, (from, until, code.clone()));
            if world.player(*id).is_some_and(|p| p.club_id == Some(club)) {
                let name = world.player(*id).map(|p| p.person.full_name()).unwrap_or_default();
                let coach = coach(world, &code).map(|c| format!(", head coach {}", c.person.full_name())).unwrap_or_default();
                ours.push(format!("{name} ({}{coach})", nation_name(world, &code)));
            }
        }
        if let Some(t) = career.intl.teams.get_mut(&code) {
            let mut regulars = squad.clone();
            regulars.extend(t.squad.iter().copied().filter(|id| !squad.contains(id)).take(10));
            t.regulars = regulars;
            t.squad = squad;
            t.squad_for = Some(until);
        }
    }
    // The player's own national team: the assistant's squad, to change.
    if let Some(code) = career.intl.job.as_ref().map(|j| j.nation.clone()) {
        let named = career.intl.away.iter().filter(|(_, a)| a.2 == code && a.0 > today).map(|(_, a)| a.0).min();
        if let (Some(from), true) = (named, career.intl.teams.get(&code).is_some_and(|t| t.squad_for.is_some_and(|u| u >= today) && !t.squad.is_empty())) {
            if !career.intl.done.contains(&format!("squad-note:{code}:{from}")) {
                career.intl.done.push(format!("squad-note:{code}:{from}"));
                let n = career.intl.teams.get(&code).map(|t| t.squad.len()).unwrap_or(0);
                career.message(
                    "Assistant coach",
                    "The national squad",
                    format!(
                        "I have drawn up a squad of {n} for {}. Change it on the International page, under My national team, until the players meet up on {from}. Set the tactic there too.",
                        nation_name(world, &code)
                    ),
                );
            }
        }
    }
    if career.seat.at_club() && !ours.is_empty() {
        career.message(
            "Club secretary",
            "International call-ups",
            format!(
                "Called up by their countries: {}. They are away from the Monday before the first match until the day after the last, and miss our matches in between. To ask a head coach to spare a player, open International, then My players.",
                ours.join("; ")
            ),
        );
    }
}

pub(crate) fn conditions(f: &IntlFixture, intl: &Intl) -> MatchConditions {
    let aggregate = if f.leg == 2 {
        intl.fixtures
            .iter()
            .find(|g| g.edition == f.edition && g.stage == f.stage && g.tie == f.tie && g.leg == 1)
            .and_then(|g| g.result.as_ref())
            .map(|r| [r.away_goals, r.home_goals])
            .unwrap_or([0, 0])
    } else {
        [0, 0]
    };
    let summer = f.date.month >= 6 && f.date.month <= 7;
    MatchConditions {
        pitch_length: 105.0,
        pitch_width: 68.0,
        weather: if summer { Weather::Clear } else { Weather::Overcast },
        home_advantage: !f.neutral,
        referee_strictness: 50,
        referee: Default::default(),
        pitch: 80,
        temperature: if summer { 24 } else { 12 },
        knockout: f.knockout,
        seed: hash_str(&format!("intl-match-{}-{}", f.id, f.date)),
        aggregate,
    }
}

pub fn sheet_for(world: &World, career: &Career, code: &str, date: Date, competitive: bool) -> TeamSheet {
    let team = career.intl.teams.get(code);
    let fresh = team.and_then(|t| t.squad_for).is_some_and(|u| u >= date) && team.is_some_and(|t| t.squad.len() >= 16);
    let mut squad: Vec<Id> = if fresh { team.unwrap().squad.clone() } else { pick_squad(world, career, code, 23, date, &primary_cutoffs(world)) };
    squad.retain(|id| {
        let global_ok = career.players.get(id).is_none_or(|s| s.global_ban == 0);
        let intl_ok = !competitive || !career.intl.is_banned(*id);
        global_ok && intl_ok
    });
    let (p, s) = data::colours(code);
    // The player's own national team plays his tactic, with his squad.
    if let Some(j) = career.intl.job.as_ref().filter(|j| j.nation == code) {
        let name = nation_name(world, code);
        return crate::career::sheets::squad_sheet(world, career, (&name, code, 0), &squad, j.tactic_or_default(), crate::matchsim::AiCoach::default(), (&p, &s), &[]);
    }
    let extra = career.intl.stand_ins.get(code).map(Vec::as_slice).unwrap_or(&[]);
    let squad = with_stand_ins(world, career, &squad, extra, 23, competitive);
    let name = nation_name(world, code);
    crate::career::sheets::national_sheet(world, career, &name, code, &squad, coach(world, code), (&p, &s), extra)
}

/// Ticks down international and global bans for players in `f.home` / `f.away`'s
/// current squads who sat out this competitive international fixture.
pub fn serve_intl_bans(career: &mut Career, f: &IntlFixture, played_ids: &std::collections::BTreeSet<Id>) {
    if f.weight < 15 {
        return;
    }
    let squad_ids: Vec<Id> = [&f.home, &f.away]
        .iter()
        .filter_map(|code| career.intl.teams.get(*code))
        .flat_map(|t| t.squad.iter().copied())
        .collect();
    for id in squad_ids {
        if played_ids.contains(&id) {
            continue;
        }
        if let Some(n) = career.intl.bans.get_mut(&id) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                career.intl.bans.remove(&id);
            }
        }
        if let Some(s) = career.players.get_mut(&id) {
            if s.global_ban > 0 {
                s.global_ban -= 1;
            }
        }
    }
}

/// Applies yellow/red card discipline for one real player in a competitive
/// international fixture, returning the number of international ban matches
/// issued (never touches club `suspended` or `competition_bans`).
pub fn record_intl_card(career: &mut Career, f: &IntlFixture, player_id: Id, yellow: u8, red: bool) -> u8 {
    if f.weight < 15 || player_id >= super::setup::STAND_IN_BASE {
        return 0;
    }
    if red {
        let ban = if yellow >= 2 { 1 } else { 2 };
        let n = career.intl.bans.entry(player_id).or_default();
        *n = n.saturating_add(ban);
        ban
    } else if yellow > 0 {
        let yc = career.intl.yellows.entry((f.edition.clone(), player_id)).or_default();
        *yc = yc.saturating_add(1);
        if (*yc).is_multiple_of(2) {
            let n = career.intl.bans.entry(player_id).or_default();
            *n = n.saturating_add(1);
            1
        } else {
            0
        }
    } else {
        0
    }
}

/// The match-day squad of a nation with stand-ins: the best of its real
/// players and its stand-ins, by part of the team, a real player first
/// when they are level.
fn with_stand_ins(world: &World, career: &Career, squad: &[Id], extra: &[Player], size: usize, competitive: bool) -> Vec<Id> {
    if extra.is_empty() {
        return squad.to_vec();
    }
    let fit = |id: Id| {
        career.players.get(&id).is_none_or(|s| s.injury_days == 0 && s.global_ban == 0)
            && (!competitive || !career.intl.is_banned(id))
    };
    let mut all: Vec<(u8, bool, &Player)> = squad.iter().filter_map(|id| world.player(*id)).filter(|p| fit(p.id)).map(|p| (p.ability, true, p)).collect();
    all.extend(extra.iter().map(|p| (p.ability, false, p)));
    all.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.id.cmp(&b.2.id)));
    let want = if size >= 26 { [3usize, 9, 8, 6] } else { [3usize, 8, 7, 5] };
    let mut have = [0usize; 4];
    let mut out: Vec<Id> = Vec::new();
    for (_, _, p) in &all {
        let g = group_of(p.position);
        if have[g] < want[g] {
            have[g] += 1;
            out.push(p.id);
        }
    }
    for (_, _, p) in &all {
        if out.len() >= size {
            break;
        }
        if p.position != Position::GK && !out.contains(&p.id) {
            out.push(p.id);
        }
    }
    out
}

/// Plays today's international matches.
pub fn play_today(world: &mut World, career: &mut Career) {
    let today = career.date;
    let todays: Vec<usize> =
        (0..career.intl.fixtures.len()).filter(|&i| career.intl.fixtures[i].date == today && career.intl.fixtures[i].result.is_none()).collect();
    if todays.is_empty() {
        return;
    }
    let (w, c) = (&*world, &*career);
    let played: Vec<(usize, TeamSheet, TeamSheet, MatchOutcome)> = crate::par::map(&todays, 2, |&i| {
        let f = &c.intl.fixtures[i];
        let competitive = f.weight >= 15;
        let home = sheet_for(w, c, &f.home, f.date, competitive);
        let away = sheet_for(w, c, &f.away, f.date, competitive);
        let cond = conditions(f, &c.intl);
        let can_engine = home.starters.len() >= 11 && away.starters.len() >= 11;
        let outcome = if can_engine && crate::career::speed::intl_fixture_uses_engine(c, f) {
            matchsim::engine::simulate_managed(&home, &away, &cond, false, [false, false])
        } else {
            matchsim::quick::simulate(&home, &away, &cond)
        };
        (i, home, away, outcome)
    });
    let mut hurt: Vec<(Id, String, u16)> = Vec::new();
    for (i, home, away, outcome) in played {
        apply(world, career, i, &home, &away, &outcome, &mut hurt);
    }
    rank_nations(world, &career.intl);
    let club = career.club_id;
    let ours: Vec<String> = hurt
        .iter()
        .filter(|(id, _, _)| world.player(*id).is_some_and(|p| p.club_id == Some(club)))
        .map(|(id, code, days)| {
            format!(
                "{} was injured playing for {} and is out for about {} days",
                world.player(*id).map(|p| p.person.full_name()).unwrap_or_default(),
                nation_name(world, code),
                days
            )
        })
        .collect();
    if career.seat.at_club() && !ours.is_empty() {
        career.message("Head physio", "Injured on international duty", format!("{}.", ours.join("; ")));
    }
}

/// Players of nations out of a tournament come home. Called once the day's
/// results are settled, which is when a nation goes out; one that went out
/// later in the day (the player's own match) is caught the day after.
pub fn come_home(career: &mut Career) {
    let today = career.date;
    let out: Vec<String> =
        career.intl.teams.iter().filter(|(_, t)| t.out_on.is_some_and(|d| d == today || d == today.add_days(-1))).map(|(c, _)| c.clone()).collect();
    for (from, until, code) in career.intl.away.values_mut() {
        if *from <= today && out.contains(code) && *until > today {
            *until = today.add_days(1);
        }
    }
}

pub(crate) fn apply(world: &mut World, career: &mut Career, i: usize, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome, hurt: &mut Vec<(Id, String, u16)>) {
    let f = career.intl.fixtures[i].clone();
    let goals: Vec<GoalNote> = outcome
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Goal { scorer, penalty, assist, own_goal } => {
                Some(GoalNote { minute: e.minute, stoppage: e.stoppage, team: e.team, player: *scorer, penalty: *penalty, assist: *assist, own_goal: *own_goal })
            }
            _ => None,
        })
        .collect();
    let (players, events) = crate::career::result_lines(home, away, outcome);
    // The ground's own size; the home nation's stadium when the venue is
    // not a known ground.
    let national = || world.nations.iter().find(|n| n.code == f.home).map(|n| n.record.profile.national_stadium_capacity).filter(|c| *c > 0);
    let capacity = venue_capacity(world, &f.venue).or_else(national).unwrap_or(30_000);
    let fill = if f.weight >= 50 {
        0.95
    } else if f.weight >= 20 {
        0.8
    } else {
        0.6
    };
    let total_att = (f64::from(capacity) * fill) as u32;
    let away_att = if f.neutral { total_att / 2 } else { ((f64::from(total_att) * 0.08) as u32).max(200).min(total_att / 2) };
    career.intl.fixtures[i].result = Some(FixtureResult {
        home_goals: outcome.home_goals,
        away_goals: outcome.away_goals,
        extra_time: outcome.extra_time,
        penalties: outcome.penalties,
        goals,
        attendance: total_att,
        away_attendance: away_att,
        stats: Some([0, 1].map(|t| crate::career::calendar::ResultStats::of(&outcome.stats[t]))),
        players,
        events,
        formations: Some([home.formation.clone(), away.formation.clone()]),
    });
    if let Some(tm) = crate::career::calendar::TrackedMatch::from_outcome(home, away, outcome) {
        career.intl.tracked.insert(f.id, tm);
    }
    let competitive = f.weight >= 15;
    if competitive {
        let played_ids: std::collections::BTreeSet<Id> = outcome.players.iter().filter(|l| l.minutes > 0).map(|l| l.id).collect();
        serve_intl_bans(career, &f, &played_ids);
    }
    for line in &outcome.players {
        let code = if line.team == 0 { &f.home } else { &f.away };
        if let Some(p) = world.players.iter_mut().find(|p| p.id == line.id) {
            if line.minutes > 0 {
                p.caps = p.caps.saturating_add(1);
                if competitive && p.person.identity.international_nation.is_none() {
                    p.person.identity.international_nation = Some(code.clone());
                }
            }
            p.record.international_goals = p.record.international_goals.saturating_add(u16::from(line.goals));
        }
        // A stand-in lives outside the world: nothing to carry over.
        if line.id >= super::setup::STAND_IN_BASE {
            continue;
        }
        {
            let s = career.players.entry(line.id).or_default();
            if line.minutes > 0 {
                s.condition = line.condition_after.clamp(0.4, 1.0);
            }
            if let Some(days) = line.injury_days {
                s.injury_days = s.injury_days.max(days);
                hurt.push((line.id, code.clone(), days));
            }
        }
        if competitive && (line.red || line.yellow > 0) {
            record_intl_card(career, &f, line.id, line.yellow, line.red);
        }
    }
    // Ranking points, as the real ranking: P + I * (W - We).
    let (ph, pa) = (career.intl.points(&f.home), career.intl.points(&f.away));
    // No home term, as in the real formula.
    let we = 1.0 / (10f32.powf(-(ph - pa) / 600.0) + 1.0);
    let w = match (outcome.home_goals.cmp(&outcome.away_goals), outcome.penalties) {
        (std::cmp::Ordering::Greater, _) => 1.0,
        (std::cmp::Ordering::Less, _) => 0.0,
        (_, Some((h, a))) => {
            if h > a {
                0.75
            } else {
                0.5
            }
        }
        _ => 0.5,
    };
    let w_away = match (outcome.home_goals.cmp(&outcome.away_goals), outcome.penalties) {
        (std::cmp::Ordering::Greater, _) => 0.0,
        (std::cmp::Ordering::Less, _) => 1.0,
        (_, Some((h, a))) => {
            if a > h {
                0.75
            } else {
                0.5
            }
        }
        _ => 0.5,
    };
    super::job::on_result(&mut career.intl, &f.home, &f.away, (w, w_away), we, f.weight, (outcome.home_goals, outcome.away_goals));
    let imp = f32::from(f.weight.max(5));
    // A knockout loser keeps his points (as the real ranking).
    let dh = imp * (w - we);
    let da = imp * (w_away - (1.0 - we));
    let ko = f.knockout && f.leg != 1;
    for (code, d, gf, ga) in [(&f.home, dh, outcome.home_goals, outcome.away_goals), (&f.away, da, outcome.away_goals, outcome.home_goals)] {
        let t = career.intl.teams.entry(code.clone()).or_default();
        if !(ko && d < 0.0) {
            t.points += d;
        }
        t.played += 1;
        t.goals_for += u16::from(gf);
        t.goals_against += u16::from(ga);
        match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => t.won += 1,
            std::cmp::Ordering::Equal => t.drawn += 1,
            std::cmp::Ordering::Less => t.lost += 1,
        }
    }
}

// ------------------------------------------------------------ club v country

/// The window or tournament a player is called up for: the nation and the
/// first and last days away.
pub fn call_up(career: &Career, id: Id) -> Option<(String, Date, Date)> {
    career.intl.away.get(&id).filter(|a| a.1 >= career.date).map(|a| (a.2.clone(), a.0, a.1))
}

/// The club asks a national head coach to spare a player. The coach lets a
/// fringe player go, or one who is tired or carrying a knock, more readily
/// for friendlies; he keeps the players his team is built around. One
/// request per player per call-up.
pub fn ask_to_spare(world: &mut World, career: &mut Career, id: Id) -> Result<String, String> {
    let (code, from, until) = call_up(career, id).ok_or("He is not called up at the moment.")?;
    if career.date > from {
        return Err("He has already joined up with his national team.".into());
    }
    if career.intl.requests.iter().any(|r| r.player == id && r.window == from) {
        return Err("You have already asked about him for this call-up.".into());
    }
    let p = world.player(id).ok_or("Unknown player.")?;
    let name = p.person.full_name();
    // The player coaches that nation himself: there is nobody to ask.
    if career.intl.user_nation.as_deref() == Some(code.as_str()) {
        let nation = nation_name(world, &code);
        let rep = super::job::drop_player(world, career, id, true)?;
        let rep = rep.and_then(|r| world.player(r)).map(|r| format!(" {} takes his place.", r.person.full_name())).unwrap_or_default();
        return Ok(format!("You coach {nation} yourself: {name} is left out of the squad and stays with the club.{rep}"));
    }
    let squad = career.intl.teams.get(&code).map(|t| t.squad.clone()).unwrap_or_default();
    let mut ranked: Vec<(u8, Id)> = squad.iter().filter_map(|x| world.player(*x)).map(|q| (q.ability, q.id)).collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let place = ranked.iter().position(|x| x.1 == id).unwrap_or(0);
    let friendly_only = career.intl.fixtures.iter().filter(|f| f.date >= from && f.date <= until && (f.home == code || f.away == code)).all(|f| f.weight <= 10);
    let tired = career.players.get(&id).is_some_and(|s| s.condition < 0.85 || s.injury_days > 0);
    let mut chance: f64 = if place >= 16 {
        0.7
    } else if place >= 11 {
        0.4
    } else {
        0.1
    };
    if friendly_only {
        chance += 0.25;
    }
    if tired {
        chance += 0.3;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("intl-spare-{id}-{from}")));
    let agreed = rng.chance(chance.min(0.95));
    career.intl.requests.push(Request { player: id, window: from, agreed });
    let coach_name = coach(world, &code).map(|c| c.person.full_name()).unwrap_or_else(|| "The head coach".into());
    let nation = nation_name(world, &code);
    if agreed {
        career.intl.away.remove(&id);
        let cutoffs = primary_cutoffs(world);
        let mut replacement = None;
        if let Some(t) = career.intl.teams.get(&code) {
            let mut fresh = pick_squad(world, career, &code, squad.len() + 1, from.add_days(3), &cutoffs);
            fresh.retain(|x| !squad.contains(x) && *x != id);
            replacement = fresh.first().copied();
            let _ = t;
        }
        if let Some(t) = career.intl.teams.get_mut(&code) {
            t.squad.retain(|x| *x != id);
            if let Some(r) = replacement {
                t.squad.push(r);
            }
        }
        if let Some(r) = replacement {
            career.intl.away.insert(r, (from, until, code.clone()));
        }
        let rep = replacement.and_then(|r| world.player(r)).map(|r| format!(" {} takes his place.", r.person.full_name())).unwrap_or_default();
        Ok(format!("{coach_name} agrees: {name} stays with you this time and {nation} go without him.{rep}"))
    } else {
        let why = if place < 11 { "He is one of the first names on my team sheet" } else { "I need him in this squad" };
        Ok(format!("{coach_name} says no: \"{why}. He will be looked after and back with you after the window.\" {name} goes with {nation}."))
    }
}

// ------------------------------------------------------------ withdrawals

/// Players who will not be fit for any of their nation's remaining matches
/// in a call-up go back to their clubs, and the head coach calls up the
/// next man in the same part of the team. Once a nation has played at a
/// tournament its squad stays as it is (as the real rules say).
pub fn withdrawals(world: &mut World, career: &mut Career) {
    let today = career.date;
    // Each nation's matches still to play, from today.
    let mut left: BTreeMap<&str, Vec<(Date, &str)>> = BTreeMap::new();
    for f in career.intl.fixtures.iter().filter(|f| f.result.is_none() && f.date >= today) {
        left.entry(f.home.as_str()).or_default().push((f.date, f.edition.as_str()));
        left.entry(f.away.as_str()).or_default().push((f.date, f.edition.as_str()));
    }
    let mut out: Vec<(Id, String, Date, Date, Date)> = Vec::new();
    for (id, (from, until, code)) in &career.intl.away {
        if *until < today {
            continue;
        }
        let Some(days) = career.players.get(id).map(|s| s.injury_days).filter(|d| *d > 0) else { continue };
        let mine: Vec<&(Date, &str)> = left.get(code.as_str()).map(|v| v.iter().filter(|(d, _)| *d >= *from && *d <= *until).collect()).unwrap_or_default();
        let Some(last) = mine.iter().map(|(d, _)| *d).max() else { continue };
        if today.add_days(i64::from(days)) <= last {
            continue;
        }
        // At a tournament already under way the squad is fixed.
        let started = mine.iter().any(|(_, e)| {
            super::crowns::is_finals(e)
                && career.intl.fixtures.iter().any(|f| f.edition == *e && f.result.is_some() && (&f.home == code || &f.away == code))
        });
        if started {
            continue;
        }
        let first = mine.iter().map(|(d, _)| *d).min().unwrap_or(*from);
        out.push((*id, code.clone(), *from, *until, first));
    }
    drop(left);
    if out.is_empty() {
        return;
    }
    let cutoffs = primary_cutoffs(world);
    let club = career.club_id;
    for (id, code, from, until, first) in out {
        let squad = career.intl.teams.get(&code).map(|t| t.squad.clone()).unwrap_or_default();
        career.intl.away.remove(&id);
        let group = world.player(id).map(|p| group_of(p.position)).unwrap_or(3);
        let cands = pick_squad(world, career, &code, (squad.len() + 12).min(60), first, &cutoffs);
        let fresh: Vec<Id> = cands.into_iter().filter(|x| !squad.contains(x) && *x != id && !career.intl.away.contains_key(x)).collect();
        let replacement = fresh.iter().copied().find(|x| world.player(*x).is_some_and(|p| group_of(p.position) == group)).or_else(|| fresh.first().copied());
        if let Some(t) = career.intl.teams.get_mut(&code) {
            t.squad.retain(|x| *x != id);
            if let Some(r) = replacement {
                t.squad.push(r);
            }
        }
        if let Some(r) = replacement {
            career.intl.away.insert(r, (from, until, code.clone()));
        }
        let name = world.player(id).map(|p| p.person.full_name()).unwrap_or_default();
        let rep_name = replacement.and_then(|r| world.player(r)).map(|r| r.person.full_name());
        let nation = nation_name(world, &code);
        let rep_line = rep_name.as_ref().map(|r| format!(" {r} is called up in his place.")).unwrap_or_default();
        if world.player(id).is_some_and(|p| p.club_id == Some(club)) && career.seat.at_club() {
            career.message("Head physio", "Back from international duty", format!("{name} has withdrawn from the {nation} squad injured and stays with us for treatment.{rep_line}"));
        }
        if career.intl.user_nation.as_deref() == Some(code.as_str()) {
            let who = rep_name.map(|r| format!(" Your assistant has called up {r} in his place; you can change that on the International page until the squad meets up.")).unwrap_or_default();
            career.message("National team doctor", &format!("{name} withdraws from the squad"), format!("{name} will not be fit in time for {nation}'s matches and goes back to his club.{who}"));
        }
    }
}
