//! Playing the day's youth matches: both sides picked one fixture at a time
//! (nobody plays twice in a day), then every match simulated at once with
//! the instant model, then the results applied in fixture order.

use std::collections::BTreeSet;

use super::{record, side_name, squads, YFixture, YResult};
use crate::career::sheets::{ai_tactic_in, club_tactic, squad_sheet};
use crate::career::Career;
use crate::matchsim::{self, EventKind, MatchConditions, MatchOutcome, TeamSheet, Weather};
use crate::model::{Id, World};
use crate::rng::hash_str;
use crate::tactics::{Instructions, Tactic};

/// Fewer players than this and a side does not turn up (the match is
/// awarded 3-0).
const MIN_PLAYERS: usize = 9;

pub fn play_today(world: &mut World, career: &mut Career) {
    let today = career.date;
    let todays: Vec<usize> = (0..career.youth.fixtures.len()).filter(|&i| career.youth.fixtures[i].date == today && career.youth.fixtures[i].result.is_none()).collect();
    if todays.is_empty() {
        return;
    }
    let (w, c) = (&*world, &*career);
    let sides: Vec<(usize, Vec<Id>, Vec<Id>)> = crate::model::squad_index::with(w, || {
        let mut used: BTreeSet<Id> = BTreeSet::new();
        let mut out = Vec::new();
        for &i in &todays {
            let f = &c.youth.fixtures[i];
            let Some(y) = record(w, f.comp) else { continue };
            let home = squads::pick(w, c, f.home, y, &used);
            used.extend(home.iter().copied());
            let away = squads::pick(w, c, f.away, y, &used);
            used.extend(away.iter().copied());
            out.push((i, home, away));
        }
        out
    });
    let played: Vec<(usize, Option<(TeamSheet, TeamSheet, MatchOutcome)>)> = crate::par::map(&sides, 4, |(i, home, away)| {
        let f = &c.youth.fixtures[*i];
        if home.len() < MIN_PLAYERS || away.len() < MIN_PLAYERS {
            return (*i, None);
        }
        let age = c.youth.comp(f.comp).map(|s| s.age.clone()).unwrap_or_default();
        let hs = sheet(w, c, f.home, &age, home);
        let aw = sheet(w, c, f.away, &age, away);
        let cond = conditions(f, c);
        let outcome = matchsim::quick::simulate(&hs, &aw, &cond);
        (*i, Some((hs, aw, outcome)))
    });
    for (i, result) in played {
        match result {
            Some((hs, aw, outcome)) => apply(world, career, i, &hs, &aw, &outcome),
            None => walkover(career, i, &sides),
        }
    }
}

/// A side that cannot raise a team loses 3-0.
fn walkover(career: &mut Career, i: usize, sides: &[(usize, Vec<Id>, Vec<Id>)]) {
    let Some((_, h, a)) = sides.iter().find(|s| s.0 == i) else { return };
    let (hg, ag) = match (h.len() >= MIN_PLAYERS, a.len() >= MIN_PLAYERS) {
        (true, false) => (3, 0),
        (false, true) => (0, 3),
        _ => (0, 0),
    };
    let knockout = career.youth.fixtures[i].knockout;
    let penalties = (knockout && hg == ag).then_some((1, 0));
    career.youth.fixtures[i].result = Some(YResult { home: hg, away: ag, penalties, extra_time: false, goals: Vec::new() });
}

/// A club's youth side: the academy's tactic for the career club, the
/// club's own style for everyone else.
pub(crate) fn sheet(world: &World, career: &Career, club: Id, age: &str, ids: &[Id]) -> TeamSheet {
    let user = club == career.club_id && career.seat.at_club();
    let reserve = age != "u18" && age != "u19" && age != "u17";
    let tactic = if user {
        let d = &career.extra.develop;
        let (custom, cfg) = if reserve { (&d.u21_tactic, &d.u21_config) } else { (&d.u18_tactic, &d.u18_config) };
        match custom {
            Some(t) => t.clone(),
            None if cfg.mirror_tactic => club_tactic(world, career, club),
            None => {
                let mut i = Instructions::balanced();
                i.mentality = match cfg.mentality.as_str() {
                    "Cautious" => 35,
                    "Positive" => 60,
                    "Attacking" => 72,
                    _ => 50,
                };
                Tactic::new(&cfg.formation, i)
            }
        }
    } else {
        ai_tactic_in(world, club, career.season.year)
    };
    let name = side_name(world, club, age);
    let short = world.club(club).map(|c| c.short_name.clone()).unwrap_or_default();
    let kit = world.club(club).map(|c| (c.home_kit.primary.clone(), c.home_kit.secondary.clone())).unwrap_or_default();
    squad_sheet(world, career, (&name, &short, club), ids, tactic, Default::default(), (&kit.0, &kit.1), &[])
}

fn conditions(f: &YFixture, career: &Career) -> MatchConditions {
    let aggregate = if f.leg == 2 {
        career
            .youth
            .fixtures
            .iter()
            .find(|g| g.comp == f.comp && g.stage == f.stage && g.tie == f.tie && g.leg == 1)
            .and_then(|g| g.result.as_ref())
            .map(|r| [r.away, r.home])
            .unwrap_or([0, 0])
    } else {
        [0, 0]
    };
    let winter = matches!(f.date.month, 11 | 12 | 1 | 2);
    MatchConditions {
        pitch_length: 102.0,
        pitch_width: 66.0,
        weather: if winter { Weather::Overcast } else { Weather::Clear },
        home_advantage: !f.neutral,
        referee_strictness: 50,
        referee: Default::default(),
        pitch: 70,
        temperature: if winter { 6 } else { 16 },
        knockout: f.knockout,
        seed: hash_str(&format!("youth-match-{}-{}-{}", f.id, f.comp, f.date)),
        aggregate,
    }
}

fn apply(world: &mut World, career: &mut Career, i: usize, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome) {
    let f = career.youth.fixtures[i].clone();
    let goals: Vec<(u8, Id, u16)> = outcome
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Goal { scorer, .. } => Some((e.team.min(1), *scorer, e.minute)),
            _ => None,
        })
        .collect();
    career.youth.fixtures[i].result =
        Some(YResult { home: outcome.home_goals, away: outcome.away_goals, penalties: outcome.penalties, extra_time: outcome.extra_time, goals: goals.clone() });
    let best = outcome.players.iter().filter(|l| l.minutes > 0).max_by(|a, b| a.rating.total_cmp(&b.rating)).map(|l| l.id);
    let conceded = [outcome.away_goals, outcome.home_goals];
    let table = career.youth.stats.entry(f.comp).or_default();
    for line in outcome.players.iter().filter(|l| l.minutes > 0) {
        let side = usize::from(line.team).min(1);
        let sheet = if side == 0 { home } else { away };
        let s = table.entry(line.id).or_default();
        s.club_id = sheet.club_id;
        s.apps += 1;
        s.starts += u16::from(sheet.starters.iter().any(|p| p.id == line.id));
        s.minutes += u32::from(line.minutes);
        s.goals += u16::from(line.goals);
        s.assists += u16::from(line.assists);
        s.rating_sum += line.rating;
        s.yellow += u16::from(line.yellow.min(1));
        s.red += u16::from(line.red);
        if conceded[side] == 0 && line.minutes >= 60 {
            s.clean_sheets += 1;
        }
        if Some(line.id) == best {
            s.best += 1;
        }
    }
    for line in &outcome.players {
        let st = career.players.entry(line.id).or_default();
        if line.minutes > 0 {
            st.condition = st.condition.min(line.condition_after.clamp(0.45, 1.0));
        }
        if let Some(days) = line.injury_days {
            st.injury_days = st.injury_days.max(days);
        }
    }
    // The career club's academy: its own records, reports and sharpness.
    let club = career.club_id;
    if career.seat.at_club() && (f.home == club || f.away == club) {
        let at_home = f.home == club;
        let side = if at_home { 0u8 } else { 1 };
        let (gf, ga) = if at_home { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
        let played: Vec<(Id, f32)> = outcome.players.iter().filter(|l| l.team.min(1) == side && l.minutes > 0).map(|l| (l.id, l.rating)).collect();
        let scorers: Vec<Id> = goals.iter().filter(|g| g.0 == side).map(|g| g.1).collect();
        let reserve = career.youth.comp(f.comp).is_some_and(|c| c.tier == "reserve");
        let opponent = if at_home { f.away } else { f.home };
        crate::career::extra::develop::real_match(world, career, reserve, opponent, at_home, gf, ga, &played, &scorers);
    }
}
