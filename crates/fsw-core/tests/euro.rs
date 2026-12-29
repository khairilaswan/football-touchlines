//! The three European competitions over two seasons: places from the
//! association ranking, qualifying with drop-downs, the 36-club league
//! phase, knockout play-offs, the fixed bracket, finals and the Supereuro
//! Cup.

use std::collections::BTreeMap;

use fsw_core::career::euro::{matchday_count, EuroCup, Stage};
use fsw_core::career::{self, Career, Fixture, Seat, Stop};
use fsw_core::model::{Id, World, CONTINENTAL};
use fsw_core::{generate, validate, Pack};

fn comp_fixtures(c: &Career, comp: Id) -> Vec<&Fixture> {
    c.season.fixtures.iter().filter(|f| f.competition_id == comp).collect()
}

/// A season's set-up just after the start.
fn check_start(world: &World, c: &Career) {
    assert_eq!(c.season.euro.len(), 3, "three European competitions");
    let mut everyone: Vec<Id> = Vec::new();
    for cup in &c.season.euro {
        let comp = world.competition(cup.competition_id).unwrap();
        assert_eq!(comp.nation, CONTINENTAL);
        assert!(cup.size >= 24 && cup.size % 4 == 0, "{}: league phase of {}", comp.name, cup.size);
        everyone.extend(&cup.entrants);
    }
    let mut unique = everyone.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), everyone.len(), "a club starts in two competitions");
    let supers: Vec<&Fixture> = c.season.fixtures.iter().filter(|f| world.competition(f.competition_id).unwrap().is_continental_super()).collect();
    assert_eq!(supers.len(), 1, "one Supereuro Cup");
    assert!(supers[0].neutral && supers[0].knockout && supers[0].venue.is_some());
    assert_ne!(supers[0].home, supers[0].away);
}

/// A finished competition.
fn check_finished(world: &World, c: &Career, cup: &EuroCup) {
    let name = &world.competition(cup.competition_id).unwrap().name;
    let fixtures = comp_fixtures(c, cup.competition_id);
    assert!(fixtures.iter().all(|f| f.result.is_some()), "{name}: unplayed fixtures");
    // Qualifying: every round played out, losers went somewhere or out.
    for r in &cup.qualifying {
        assert!(r.done, "{name}: {} not done", r.title());
        assert_eq!(r.winners.len(), r.ties.len() + r.byes.len());
    }
    // League phase: the right number of clubs, eight matches each, four at
    // home, eight different opponents, two from each pot; at the lowest
    // level six matches, three at home, one opponent from each of six pots.
    let games = matchday_count(cup.level);
    let (pots, each) = if cup.level == 3 { (6, 1) } else { (4, 2) };
    assert_eq!(games, if cup.level == 3 { 6 } else { 8 });
    assert_eq!(cup.league_clubs.len(), cup.size, "{name}: league phase size");
    assert_eq!(cup.pots.len(), pots);
    let lp: Vec<&&Fixture> = fixtures.iter().filter(|f| Stage::of_round(f.round) == Stage::League).collect();
    assert_eq!(lp.len(), cup.size * games / 2, "{name}: league phase matches");
    let pot_of: BTreeMap<Id, usize> = cup.pots.iter().enumerate().flat_map(|(i, p)| p.iter().map(move |&c| (c, i))).collect();
    // A nation with more than half of a pot cannot be kept apart.
    let crowded = fsw_core::career::euro::crowded_nations(world, &cup.pots);
    let mut same_nation = 0;
    let mut avoidable = 0;
    for &club in &cup.league_clubs {
        let mine: Vec<&&&Fixture> = lp.iter().filter(|f| f.home == club || f.away == club).collect();
        assert_eq!(mine.len(), games, "{name}: {} plays {} league phase matches", world.club(club).unwrap().name, mine.len());
        assert_eq!(mine.iter().filter(|f| f.home == club).count(), games / 2, "{name}: half at home");
        let mut opps: Vec<Id> = mine.iter().map(|f| if f.home == club { f.away } else { f.home }).collect();
        let mut per_pot = vec![0; pots];
        for o in &opps {
            per_pot[pot_of[o]] += 1;
            if world.club_nation(*o) == world.club_nation(club) {
                same_nation += 1;
                if !crowded.contains(world.club_nation(club)) {
                    avoidable += 1;
                }
            }
        }
        assert_eq!(per_pot, vec![each; pots], "{name}: opponents from each pot");
        if cup.level == 3 {
            // One at home and one away in each pair of pots.
            for pair in 0..3 {
                let home = mine.iter().filter(|f| f.home == club && pot_of[&f.away] / 2 == pair).count();
                assert_eq!(home, 1, "{name}: one at home in each pair of pots");
            }
        }
        opps.sort_unstable();
        opps.dedup();
        assert_eq!(opps.len(), games, "{name}: different opponents");
        // One match a matchday.
        let mut days: Vec<u16> = mine.iter().map(|f| f.round).collect();
        days.sort_unstable();
        days.dedup();
        assert_eq!(days.len(), games);
    }
    // With only five nations a lower competition can hold seven clubs of
    // one nation, so a few same-nation games may be unavoidable (each game
    // is counted twice here).
    assert!(same_nation <= cup.size * 2, "{name}: {same_nation} same-nation games");
    if cup.level == 1 {
        assert_eq!(avoidable, 0, "{name}: same-nation games in the Supereuro League");
    }
    assert_eq!(cup.standings.len(), cup.size);
    // Knockout: play-offs 9th-24th, round of 16 with the top eight.
    let kpo = &cup.knockout[0];
    let mut in_kpo: Vec<Id> = kpo.ties.iter().flat_map(|&(a, b)| [a, b]).collect();
    in_kpo.sort_unstable();
    let mut want: Vec<Id> = cup.standings[8..24].to_vec();
    want.sort_unstable();
    assert_eq!(in_kpo, want, "{name}: 9th to 24th play the knockout play-offs");
    for &(first, second) in &kpo.ties {
        assert!(cup.league_position(second) < cup.league_position(first), "{name}: seeded club at home second");
    }
    let r16 = &cup.knockout[1];
    assert_eq!(r16.ties.len(), 8);
    for &(_, top) in &r16.ties {
        assert!(cup.league_position(top).unwrap() <= 8);
    }
    assert_eq!(cup.knockout[2].ties.len(), 4);
    assert_eq!(cup.knockout[3].ties.len(), 2);
    assert_eq!(cup.knockout[4].ties.len(), 1);
    // 1st and 2nd are in different halves.
    let half = |c: Id| cup.bracket.iter().position(|b| b.0 == c).unwrap() / 4;
    assert_ne!(half(cup.standings[0]), half(cup.standings[1]), "{name}: 1st and 2nd in one half");
    for f in fixtures.iter().filter(|f| f.leg == 2) {
        let r = f.result.as_ref().unwrap();
        let (h, a) = f.aggregate(&c.season.fixtures).expect("second leg has a first leg");
        assert_eq!(h == a, r.penalties.is_some(), "{name}: aggregate {h}-{a}, penalties {:?}", r.penalties);
    }
    let fin = fixtures.iter().find(|f| f.round == Stage::Final.round()).unwrap();
    assert!(fin.neutral && fin.venue.as_deref() == Some(world.national_stadium(&cup.host).as_str()));
    let w = cup.winner.expect("a winner");
    assert!(w == fin.home || w == fin.away);
}

/// No club plays a European match within two days of another match, and
/// no fixture was made after its own date.
fn check_rest(world: &World, c: &Career) {
    let euro = |f: &Fixture| world.competition(f.competition_id).is_some_and(|x| x.nation == CONTINENTAL);
    for f in c.season.fixtures.iter().filter(|f| euro(f)) {
        for club in [f.home, f.away] {
            for o in c.season.fixtures.iter().filter(|o| o.id != f.id && (o.home == club || o.away == club)) {
                assert!(f.date.days_until(o.date).abs() >= 2, "{} plays on {} ({}) and {} ({})", world.club(club).unwrap().name, f.date, f.round_name, o.date, o.round_name);
            }
        }
    }
}

fn last_final(c: &Career) -> fsw_core::date::Date {
    c.season.euro.iter().map(|s| s.knockout.last().unwrap().dates[0]).max().unwrap()
}

/// A stop two days after the last final, before the season rolls over.
fn remind(c: &mut Career) {
    let day = last_final(c).add_days(2);
    career::schedule::add_reminder(c, day, "European check", true).unwrap();
}

#[test]
fn two_european_seasons() {
    let pack = Pack::standard();
    let mut world = generate(&pack, 11);
    let club = world.clubs.iter().filter(|c| c.nation == "ENG" && c.tier == 1).max_by_key(|c| (c.reputation, std::cmp::Reverse(c.id))).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    check_start(&world, &c);
    assert!(c.season.euro[0].entrants.contains(&club), "the best-known English club starts in the Supereuro League");
    assert!(c.inbox.iter().any(|m| m.subject.contains("Supereuro League")), "the player hears where they start");

    let mut seasons = 0;
    let mut user_euro = 0;
    let mut checked: Option<i32> = None;
    let mut prize_before = 0;
    remind(&mut c);
    for _ in 0..900 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { fixture_id } => {
                let f = c.fixture(fixture_id).unwrap();
                if world.competition(f.competition_id).is_some_and(|k| k.nation == CONTINENTAL) {
                    user_euro += 1;
                }
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { year } => {
                seasons += 1;
                assert_eq!(checked, Some(year), "the finished competitions were checked");
                let record = c.history.last().unwrap().clone();
                let euro: Vec<(Id, Id)> = record.cup_winners.iter().copied().filter(|(comp, _)| world.competition(*comp).unwrap().is_continental()).collect();
                assert_eq!(euro.len(), 3, "three European winners");
                check_start(&world, &c);
                // The Supereuro Cup: last season's Supereuro and Premieuro winners.
                let sup = c.season.fixtures.iter().find(|f| world.competition(f.competition_id).unwrap().is_continental_super()).unwrap();
                let lvl = |l: u8| euro.iter().find(|(comp, _)| world.competition(*comp).unwrap().level == l).unwrap().1;
                assert!([sup.home, sup.away].contains(&lvl(1)) && [sup.home, sup.away].contains(&lvl(2)));
                // The holders are in the Supereuro League.
                assert!(c.season.euro[0].entrants.contains(&lvl(1)));
                // Coefficients moved.
                assert!(world.nations.iter().any(|n| !n.record.profile.coefficient_history.is_empty()));
                let own = format!("{} has no manager", world.club(club).unwrap().name);
                let problems: Vec<String> = validate::validate(&world).into_iter().filter(|p| *p != own).collect();
                assert!(problems.is_empty(), "{problems:#?}");
                if seasons == 2 {
                    break;
                }
                remind(&mut c);
            }
            Stop::Sacked => panic!("an owner-manager cannot be sacked"),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
        if checked != Some(c.season.year) && !c.season.euro.is_empty() && c.date > last_final(&c) {
            check_rest(&world, &c);
            for cup in c.season.euro.clone() {
                check_finished(&world, &c, &cup);
            }
            checked = Some(c.season.year);
            let m = c.extra.finance.mine.continental_prize;
            if c.season.euro.iter().any(|cup| cup.league_clubs.contains(&club)) {
                assert!(m > prize_before, "the club earned European prize money");
            }
            prize_before = 0;
        }
    }
    assert_eq!(seasons, 2);
    assert!(user_euro >= 8, "the player's club played its league phase ({user_euro})");
}

#[test]
fn england_alone_plays_no_european_matches() {
    let pack = Pack::england();
    let mut world = generate(&pack, 11);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    assert!(c.season.euro.is_empty());
    assert!(world.competitions.iter().all(|x| x.nation != CONTINENTAL));
}
