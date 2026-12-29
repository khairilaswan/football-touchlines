//! Real formats for the big youth competitions, written into the world the
//! first time a youth season starts (and on import): Premier League 2 and
//! the U18 Premier League as the Premier League runs them since 2024, and
//! the UEFA Youth League's two paths. Also youth leagues for worlds and
//! nations that have none.

use std::collections::BTreeSet;

use super::schedule::{add, add_round, bracket, tie_winner};
use super::{CompState, KoRound};
use crate::career::Career;
use crate::date::Date;
use crate::model::{CompetitionKind, Id, World, YouthCompetition, YouthEligibility, YouthEntrant, YouthFormat, YouthGroup};
use crate::pack::Pack;
use crate::rng::Rng;

/// Category One academies, which play Premier League 2 and the U18
/// Premier League (2026-27).
const CATEGORY_ONE: [&str; 31] = [
    "Arsenal",
    "Aston Villa",
    "Birmingham City",
    "Blackburn Rovers",
    "AFC Bournemouth",
    "Brentford",
    "Brighton & Hove Albion",
    "Burnley",
    "Chelsea",
    "Crystal Palace",
    "Derby County",
    "Everton",
    "Fulham",
    "Ipswich Town",
    "Leeds United",
    "Leicester City",
    "Liverpool",
    "Manchester City",
    "Manchester United",
    "Middlesbrough",
    "Newcastle United",
    "Norwich City",
    "Nottingham Forest",
    "Reading",
    "Southampton",
    "Stoke City",
    "Sunderland",
    "Tottenham Hotspur",
    "West Bromwich Albion",
    "West Ham United",
    "Wolverhampton Wanderers",
];

/// The U18 Premier League's northern group; the rest play in the south.
const U18_NORTH: [&str; 16] = [
    "Aston Villa",
    "Blackburn Rovers",
    "Burnley",
    "Derby County",
    "Everton",
    "Leeds United",
    "Liverpool",
    "Manchester City",
    "Manchester United",
    "Middlesbrough",
    "Newcastle United",
    "Nottingham Forest",
    "Stoke City",
    "Sunderland",
    "West Bromwich Albion",
    "Wolverhampton Wanderers",
];

fn english(world: &World, names: &[&str]) -> Vec<Id> {
    names.iter().filter_map(|n| world.clubs.iter().find(|c| c.nation == "ENG" && c.name == *n).map(|c| c.id)).collect()
}

fn entrants(ids: &[Id], tier: &str) -> Vec<YouthEntrant> {
    ids.iter().map(|&club_id| YouthEntrant { club_id, squad_tier: tier.into() }).collect()
}

/// Writes the real formats into the world's youth competitions. Runs once
/// per competition (`format.upgraded`), so a format edited by hand stays.
pub fn upgrade(world: &mut World) -> usize {
    let cat1 = english(world, &CATEGORY_ONE);
    let north: BTreeSet<Id> = english(world, &U18_NORTH).into_iter().collect();
    let old_pl2: Vec<Id> = world.youth_competitions.iter().find(|y| y.key == "eng_pl2").map(|y| y.entrants.iter().map(|e| e.club_id).collect()).unwrap_or_default();
    let mut changed = 0;
    for y in world.youth_competitions.iter_mut() {
        if y.format.upgraded {
            continue;
        }
        match y.key.as_str() {
            "eng_pl2" if cat1.len() >= 16 => {
                // One league of every Category One academy: 20 games each
                // from a draw, then the top 16 in single-match play-offs.
                y.entrants = entrants(&cat1, &y.squad_tier);
                y.round_robins = 1;
                y.format = YouthFormat { games: 20, playoff: 16, ..Default::default() };
            }
            "eng_u18_pl" if cat1.len() >= 8 => {
                // North and South, home and away; the two winners meet in
                // the national final.
                y.entrants = entrants(&cat1, &y.squad_tier);
                y.round_robins = 2;
                let (n, s): (Vec<Id>, Vec<Id>) = cat1.iter().partition(|c| north.contains(c));
                y.format = YouthFormat {
                    groups: vec![YouthGroup { name: "North".into(), clubs: n }, YouthGroup { name: "South".into(), clubs: s }],
                    playoff: 1,
                    ..Default::default()
                };
                // No overage outfielders; one keeper from the year above.
                y.eligibility = YouthEligibility { max_age: 18, overage_outfield: 0, overage_gk: 1 };
            }
            "eng_pdl_u21" if cat1.len() >= 16 => {
                // The Category Two academies: last season's list without the
                // Category One clubs, with those that are not Category One.
                let mut ids: Vec<Id> = y.entrants.iter().map(|e| e.club_id).filter(|c| !cat1.contains(c)).collect();
                let extra: Vec<Id> = old_pl2.iter().copied().filter(|c| !cat1.contains(c) && !ids.contains(c)).collect();
                ids.extend(extra);
                y.entrants = entrants(&ids, &y.squad_tier);
            }
            "uefa_youth_league" => {
                // The Champions League path's clubs and the domestic youth
                // champions are found each season; the list is a fallback.
                y.kind = "cup".into();
                y.format = YouthFormat { style: "uefa_youth_league".into(), final_four: true, ..Default::default() };
            }
            _ => {
                // Reserve leagues named after their nation follow the senior
                // league's clubs through promotion and relegation.
                if y.name.ends_with("Reserve League") {
                    y.follows_parent = true;
                }
            }
        }
        y.format.upgraded = true;
        changed += 1;
    }
    changed
}

/// Youth leagues where the world has none: an U21 and an U18 league for
/// every nation's top division in a world without any (seeded worlds), and
/// an U19 league in nations with a reserve league but no youth league.
pub fn fill_gaps(world: &mut World) -> usize {
    let mut next = world.competitions.iter().map(|c| c.id).chain(world.youth_competitions.iter().map(|y| y.id)).max().unwrap_or(0) + 1;
    let mut add_comp = |world: &mut World, nation: &str, parent: Id, key: &str, name: String, age: &str, tier: &str, max_age: u8, over: (u8, u8)| {
        if world.youth_competitions.iter().any(|y| y.key == key) {
            return false;
        }
        let ids: Vec<Id> = world.clubs.iter().filter(|c| c.competition_id == parent && !world.is_reserve_club(c.id)).map(|c| c.id).collect();
        if ids.len() < 4 {
            return false;
        }
        world.youth_competitions.push(YouthCompetition {
            id: next,
            key: key.into(),
            name,
            short_name: String::new(),
            kind: "league".into(),
            nation: nation.into(),
            parent_competition_id: Some(parent),
            age_group: age.into(),
            squad_tier: tier.into(),
            // Big leagues play each other once, so the season fits.
            round_robins: if ids.len() > 20 { 1 } else { 2 },
            fixture_day_offset: 0,
            eligibility: YouthEligibility { max_age, overage_outfield: over.0, overage_gk: over.1 },
            entrants: entrants(&ids, tier),
            follows_parent: true,
            format: YouthFormat { upgraded: true, ..Default::default() },
        });
        next += 1;
        true
    };
    let mut added = 0;
    let tops: Vec<(String, Id)> = {
        let mut seen = BTreeSet::new();
        world
            .competitions
            .iter()
            .filter(|c| c.kind == CompetitionKind::League && c.tier == Some(1) && !c.nation.is_empty())
            .filter(|c| seen.insert(c.nation.clone()))
            .map(|c| (c.nation.clone(), c.id))
            .collect()
    };
    if world.youth_competitions.iter().all(|y| y.key.starts_with("gen_")) {
        for (nation, parent) in &tops {
            let nname = world.nation_name(nation);
            added += usize::from(add_comp(world, nation, *parent, &format!("gen_u21_{nation}"), format!("{nname} U21 League"), "u21", "reserve", 21, (3, 1)));
            added += usize::from(add_comp(world, nation, *parent, &format!("gen_u18_{nation}"), format!("{nname} U18 League"), "u18", "youth", 18, (0, 0)));
        }
        return added;
    }
    for (nation, _) in &tops {
        let mine: Vec<&YouthCompetition> = world.youth_competitions.iter().filter(|y| y.nation == *nation).collect();
        let has_youth = mine.iter().any(|y| y.squad_tier == "youth");
        let Some(reserve) = mine.iter().find(|y| y.squad_tier == "reserve" && y.kind == "league") else { continue };
        if has_youth {
            continue;
        }
        let Some(parent) = reserve.parent_competition_id else { continue };
        let nname = world.nation_name(nation);
        added += usize::from(add_comp(world, nation, parent, &format!("gen_u19_{nation}"), format!("{nname} U19 League"), "u19", "youth", 19, (0, 0)));
    }
    added
}

/// The UEFA Youth League's state before its draws.
pub fn uyl_state(y: &YouthCompetition) -> CompState {
    CompState {
        id: y.id,
        name: y.name.clone(),
        age: y.age_group.clone(),
        tier: y.squad_tier.clone(),
        nation: y.nation.clone(),
        stage: "waiting".into(),
        weekday: 1,
        final_four: true,
        style: "uefa_youth_league".into(),
        ..Default::default()
    }
}

/// Whether the real UEFA Youth League runs this season.
pub fn continental_running(career: &Career) -> bool {
    career.youth.year == career.season.year && career.youth.comps.iter().any(|c| c.style == "uefa_youth_league" && c.stage != "waiting" && c.stage != "off")
}

/// The UEFA Youth League calendar's knockout dates (2026-27).
pub fn uyl_date(year: i32, teams: usize) -> Option<Date> {
    match teams {
        32 => Some(Date::new(year + 1, 2, 2)),
        16 => Some(Date::new(year + 1, 2, 23)),
        8 => Some(Date::new(year + 1, 3, 16)),
        4 => Some(Date::new(year + 1, 4, 16)),
        2 => Some(Date::new(year + 1, 4, 19)),
        _ => None,
    }
}

/// The domestic champions path: each round's two legs, and how many clubs
/// it leaves (the top-ranked enter later, with byes).
const PATH: [(&str, &str, u8, u8, u8, u8, usize); 3] = [
    ("dp1", "First round", 9, 16, 10, 14, 40),
    ("dp2", "Second round", 10, 28, 11, 4, 20),
    ("dp3", "Third round", 11, 25, 12, 9, 10),
];

/// The UEFA Youth League draws, once the Champions League league phase is
/// drawn: the league phase plays the Champions League's first six
/// matchdays with the same fixtures, and the domestic youth champions
/// start their path.
pub fn continental_draws(world: &mut World, career: &mut Career, pack: &Pack) {
    let Some(i) = career.youth.comps.iter().position(|c| c.style == "uefa_youth_league" && c.stage == "waiting") else { return };
    let Some(ucl) = career.season.euro.iter().find(|e| e.european() && e.level == 1) else {
        career.youth.comps[i].stage = "off".into();
        return;
    };
    if !ucl.league_drawn || ucl.league_dates.is_empty() {
        return;
    }
    let comp = career.youth.comps[i].id;
    let ucl_id = ucl.competition_id;
    let days: Vec<Date> = ucl.league_dates.iter().copied().take(6).collect();
    let clubs = ucl.league_clubs.clone();
    let matches: Vec<(usize, Id, Id, Date)> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.competition_id == ucl_id)
        .filter_map(|f| {
            // Matchdays can span a Tuesday and a Wednesday.
            let md = days.iter().position(|d| (d.days_until(f.date)).abs() <= 1)?;
            Some((md, f.home, f.away, f.date))
        })
        .collect();
    if matches.is_empty() {
        return;
    }
    for &(md, h, a, date) in &matches {
        add(career, comp, "league", 0, md as u16, None, 0, date, h, a, false, false);
    }
    let year = career.youth.year;
    // Domestic youth champions of each European nation: last season's
    // winners, else the strongest academy in its youth league.
    let mut champions: Vec<(f32, Id)> = Vec::new();
    let mut nations: Vec<String> = world.youth_competitions.iter().filter(|y| y.nation != "CON" && crate::career::intl::data::confed_of(&y.nation) == "Europe").map(|y| y.nation.clone()).collect();
    nations.sort();
    nations.dedup();
    let last_winner = |comp: Id, rank: usize| -> Option<Id> {
        career.youth.honours.iter().rev().find(|h| h.year == year - 1 && h.competition == comp).and_then(|h| if rank == 0 { Some(h.winner) } else { h.runner_up })
    };
    for nation in &nations {
        let mut league: Vec<&YouthCompetition> = world.youth_competitions.iter().filter(|y| y.nation == *nation && y.kind == "league").collect();
        league.sort_by_key(|y| (y.squad_tier != "youth", y.id));
        let Some(y) = league.first() else { continue };
        let mut order: Vec<Id> = Vec::new();
        order.extend(last_winner(y.id, 0));
        order.extend(last_winner(y.id, 1));
        let mut by_rep: Vec<Id> = y.entrants.iter().map(|e| e.club_id).filter(|c| world.club(*c).is_some()).collect();
        by_rep.sort_by_key(|c| std::cmp::Reverse(world.club(*c).map(|c| c.reputation).unwrap_or(0)));
        order.extend(by_rep.into_iter().take(2));
        // A champion already in the Champions League path hands its place
        // to the runner-up; if that club is in too, the place goes unused.
        if let Some(&c) = order.iter().take(2).find(|c| !clubs.contains(c)) {
            let coef = world.nations.iter().find(|n| n.code == *nation).map(|n| n.record.profile.coefficient).unwrap_or(0.0);
            champions.push((coef, c));
        }
    }
    champions.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let path: Vec<Id> = champions.into_iter().map(|(_, c)| c).collect();
    let c = &mut career.youth.comps[i];
    c.groups = vec![("League phase".into(), clubs.clone())];
    c.stage = "path".into();
    c.path = path.clone();
    let entries: Vec<(Id, Id)> = clubs.iter().chain(path.iter()).map(|&club| (club, comp)).collect();
    super::squads::top_up(world, career, pack, &entries);
    next_path_round(career, i);
}

/// Draws the next domestic path round that has more clubs than it keeps.
fn next_path_round(career: &mut Career, i: usize) {
    let year = career.youth.year;
    let done: Vec<String> = career.youth.comps[i].rounds.iter().map(|r| r.key.clone()).collect();
    let clubs = career.youth.comps[i].path.clone();
    let comp = career.youth.comps[i].id;
    for &(key, name, m1, d1, m2, d2, keep) in PATH.iter() {
        if done.iter().any(|k| k == key) {
            continue;
        }
        if clubs.len() <= keep {
            continue;
        }
        let ties = clubs.len() - keep;
        let byes: Vec<Id> = clubs[..clubs.len() - 2 * ties].to_vec();
        let playing: Vec<Id> = clubs[clubs.len() - 2 * ties..].to_vec();
        // The stronger half meets the weaker, drawn at random.
        let (seeded, unseeded) = playing.split_at(ties);
        let mut unseeded = unseeded.to_vec();
        let mut rng = Rng::new(career.seed).fork(&format!("uyl-{year}-{key}"));
        rng.shuffle(&mut unseeded);
        let pairs: Vec<(Id, Id)> = seeded.iter().zip(unseeded.iter()).map(|(&s, &u)| if rng.chance(0.5) { (s, u) } else { (u, s) }).collect();
        let dates = vec![Date::new(year, m1, d1), Date::new(year, m2, d2)];
        for (k, &(h, a)) in pairs.iter().enumerate() {
            add(career, comp, key, 0, 0, Some(k as u16), 1, dates[0], h, a, false, false);
            add(career, comp, key, 0, 0, Some(k as u16), 2, dates[1], a, h, false, true);
        }
        career.youth.comps[i].rounds.push(KoRound { key: key.into(), name: format!("Domestic champions path, {}", name.to_lowercase()), winners: vec![None; pairs.len()], ties: pairs, legs: 2, dates, byes });
        return;
    }
}

/// Moves the UEFA Youth League on: the domestic path's rounds, then the
/// round of 32 once both paths are over.
pub fn after_path_round(world: &World, career: &mut Career, i: usize) {
    let _ = world;
    let comp = career.youth.comps[i].id;
    // A path round whose matches are all played sends its winners on.
    if let Some(r) = career.youth.comps[i].rounds.last().cloned() {
        let pending = career.youth.fixtures.iter().any(|f| f.comp == comp && f.stage == r.key && f.result.is_none());
        let settled = r.winners.iter().all(|w| w.is_some());
        if !pending && !settled {
            let winners: Vec<Option<Id>> = (0..r.ties.len()).map(|k| tie_winner(career, comp, &r.key, k as u16)).collect();
            let mut through = r.byes.clone();
            through.extend(winners.iter().flatten().copied());
            career.youth.comps[i].rounds.last_mut().unwrap().winners = winners;
            career.youth.comps[i].path = through;
            next_path_round(career, i);
        }
    }
    let path_open = career.youth.comps[i].rounds.iter().any(|r| r.winners.iter().any(|w| w.is_none()));
    let league_open = career.youth.fixtures.iter().any(|f| f.comp == comp && f.stage == "league" && f.result.is_none());
    if path_open || league_open {
        return;
    }
    // The round of 32: league places 1-6 against 17-22, and 7-16 against
    // the ten domestic path winners; the league clubs at home.
    let table = career.youth.table(comp, 0);
    let league: Vec<Id> = table.iter().map(|r| r.club_id).collect();
    let domestic = career.youth.comps[i].path.clone();
    let mut rng = Rng::new(career.seed).fork(&format!("uyl-r32-{}", career.youth.year));
    let mut ties: Vec<(Id, Id)> = Vec::new();
    if league.len() >= 22 && domestic.len() == 10 {
        let mut low: Vec<Id> = league[16..22].to_vec();
        rng.shuffle(&mut low);
        ties.extend(league[..6].iter().copied().zip(low));
        let mut dom = domestic.clone();
        rng.shuffle(&mut dom);
        ties.extend(league[6..16].iter().copied().zip(dom));
    } else {
        // A smaller world: the largest bracket the two paths fill, seeded.
        let mut seeds: Vec<Id> = league.iter().take(22).copied().collect();
        seeds.extend(domestic.iter().copied());
        let mut size = 1;
        while size * 2 <= seeds.len() {
            size *= 2;
        }
        if size < 2 {
            if let Some(&w) = seeds.first() {
                super::crown(world, career, i, w, None);
            }
            return;
        }
        let order = bracket(size);
        ties = order.chunks(2).map(|p| (seeds[p[0] - 1], seeds[p[1] - 1])).collect();
    }
    let date = uyl_date(career.youth.year, ties.len() * 2).unwrap_or(career.date.add_days(14));
    add_round(career, i, ties, date, 1);
}
