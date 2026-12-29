//! League kick-off times: TV picks spread each round over the weekend (or
//! midweek) in each nation's own pattern, clubs keep their rest days, the
//! final day kicks off at once, and old saves still load.

use std::collections::{BTreeMap, BTreeSet};

use fsw_core::career::{self, Fixture, FixtureKind, Seat, Stop};
use fsw_core::model::CompetitionKind;
use fsw_core::{generate, Pack};

#[test]
fn a_season_of_kick_off_times() {
    let pack = Pack::standard();
    let mut world = generate(&pack, 3030);
    let club = world.clubs.iter().filter(|c| c.tier == 1 && c.nation == "ENG").max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    c.extra.preseason.auto = false;
    // Before the season, only the opening weeks have times.
    let start = c.date;
    let set_now = c.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && f.kickoff > 0).count();
    let later_set = c.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && f.kickoff > 0 && start.days_until(f.date) > 90).count();
    assert!(set_now > 0, "first picks were made with the fixture list");
    assert_eq!(later_set, 0, "picks far ahead are not made yet");
    let league_end = c.season.league_end;
    let mut stops = 0;
    while c.date <= league_end.add_days(1) {
        stops += 1;
        assert!(stops < 2000);
        match career::advance_day(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => panic!("season ended early"),
            _ => {}
        }
    }
    let fixtures: Vec<Fixture> = c.season.fixtures.clone();
    for comp in world.competitions.iter().filter(|x| x.kind == CompetitionKind::League) {
        let league: Vec<&Fixture> = fixtures.iter().filter(|f| f.competition_id == comp.id && f.kind == FixtureKind::League).collect();
        assert!(league.iter().all(|f| f.result.is_some() && f.kickoff > 0), "{}: every match played with a time", comp.name);
        let last = league.iter().map(|f| f.round).max().unwrap();
        let finale: BTreeSet<_> = league.iter().filter(|f| f.round == last).map(|f| (f.date, f.kickoff)).collect();
        assert_eq!(finale.len(), 1, "{}: final day kicks off at once", comp.name);
        // How many different slots a weekend round uses, on average.
        let mut slots: BTreeMap<u16, BTreeSet<(fsw_core::date::Date, u16)>> = BTreeMap::new();
        for f in &league {
            slots.entry(f.round).or_default().insert((f.date, f.kickoff));
        }
        let avg = slots.values().map(|s| s.len()).sum::<usize>() as f64 / slots.len() as f64;
        let days: BTreeSet<u8> = league.iter().map(|f| f.date.weekday()).collect();
        let mut times: BTreeMap<(u8, u16), usize> = BTreeMap::new();
        for f in &league {
            *times.entry((f.date.weekday(), f.kickoff)).or_default() += 1;
        }
        let mut top: Vec<_> = times.iter().collect();
        top.sort_by(|a, b| b.1.cmp(a.1));
        println!(
            "{} {} tier {:?}: {:.1} slots a round, days {:?}, top {:?}",
            comp.nation,
            comp.name,
            comp.tier,
            avg,
            days,
            top.iter().take(6).map(|((d, m), n)| format!("{d}@{:02}:{:02}x{n}", m / 60, m % 60)).collect::<Vec<_>>()
        );
        if comp.tier == Some(1) {
            // A ten-club top flight fills its sure weekend slots with its
            // five games, so only a clash with a cup or European tie sends
            // one to a Friday or a Monday, and the final day all at once
            // keeps its average just under four slots.
            let small = league.len() as f64 / slots.len() as f64 <= 5.0;
            assert!(avg >= if small { 3.5 } else { 4.0 }, "{}: a top-flight round is spread ({avg:.2})", comp.name);
            assert!(days.contains(&6) && days.contains(&5), "{}: Saturday and Sunday games", comp.name);
            assert!(small || days.contains(&4) || days.contains(&0), "{}: some Friday or Monday nights", comp.name);
        } else {
            assert!(avg >= 1.2, "{}: lower leagues still get a few picks ({avg:.1})", comp.name);
        }
    }
    // England's top flight keeps most games at three on Saturday.
    let eng1 = world.competitions.iter().find(|x| x.kind == CompetitionKind::League && x.tier == Some(1) && x.nation == "ENG").unwrap().id;
    let sat3 = fixtures.iter().filter(|f| f.competition_id == eng1 && f.date.weekday() == 5 && f.kickoff == 15 * 60).count();
    let sun = fixtures.iter().filter(|f| f.competition_id == eng1 && f.date.weekday() == 6).count();
    assert!(sat3 > 100 && sun > 50, "Saturday 3pm {sat3}, Sunday {sun}");
    // Rest: no club plays on consecutive days, and moves never squeeze a
    // club below two clear days.
    let mut by_club: BTreeMap<u32, Vec<&Fixture>> = BTreeMap::new();
    for f in fixtures.iter().filter(|f| f.result.is_some()) {
        by_club.entry(f.home).or_default().push(f);
        by_club.entry(f.away).or_default().push(f);
    }
    // A league match off its round's Saturday or Tuesday was moved by the
    // picks; a move leaves two clear days either side. Only a match that a
    // late cup tie lands on, with no such day left (the club may still have
    // a European tie to come), settles for one clear day. (Clashes between
    // matches still on their original dates come from the older cup calendar
    // and are not checked here.)
    let moved = |f: &Fixture| f.kind == FixtureKind::League && f.date.weekday() != 5 && f.date.weekday() != 1;
    let mut checked = 0;
    let mut squeezed = 0;
    for (club, mut list) in by_club {
        list.sort_by_key(|f| f.date);
        for w in list.windows(2) {
            let gap = w[0].date.days_until(w[1].date);
            if moved(w[0]) || moved(w[1]) {
                checked += 1;
                let beside_a_cup_tie = w.iter().any(|f| f.kind != FixtureKind::League);
                squeezed += usize::from(gap == 2);
                assert!(gap >= 3 || (gap == 2 && beside_a_cup_tie), "club {club}: {:?} and {:?} are {gap} days apart", w[0], w[1]);
            }
        }
    }
    assert!(checked > 1000, "{checked}");
    assert!(squeezed * 200 <= checked, "one clear day is the exception: {squeezed} of {checked}");
    println!("{squeezed} of {checked} with one clear day");
    // The user heard about moves.
    assert!(c.inbox.iter().any(|m| m.from == "League office"), "inbox tells the user when their match moves");
}

#[test]
fn old_fixtures_without_a_time_still_load() {
    let json = r#"{"id":1,"competition_id":1,"kind":"league","round":1,"round_name":"Matchday 1","date":"2026-08-15","home":1,"away":2,"neutral":false,"knockout":false,"result":null}"#;
    let f: Fixture = serde_json::from_str(json).unwrap();
    assert_eq!(f.kickoff, 0);
    assert_eq!(f.ko(), 15 * 60);
    let back = serde_json::to_string(&f).unwrap();
    assert!(!back.contains("kickoff"), "no field written while unset");
}
