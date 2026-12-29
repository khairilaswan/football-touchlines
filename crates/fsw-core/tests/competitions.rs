//! The season's cups: a calendar no club can clash in, cups that always
//! end with a winner, the real European ranking and the real 2028 grounds.

use fsw_core::career::calendar::{cup_plans, no_match_day, SeasonDates};
use fsw_core::career::{self, euro, intl, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::CupStyle;
use fsw_core::{generate, tidy, Pack};

#[test]
fn cup_rounds_never_share_a_week() {
    let world = generate(&Pack::england(), 4);
    for year in 2024..2060 {
        let dates = SeasonDates::new(year);
        let plans = cup_plans(&world, &dates);
        let home: Vec<_> = plans.iter().filter(|p| world.competition(p.competition_id).unwrap().nation == "ENG").collect();
        assert_eq!(home.len(), 3, "three home cups");
        let mut all: Vec<Date> = Vec::new();
        for p in &home {
            let days: Vec<Date> = p.rounds.iter().map(|r| r.date).collect();
            assert!(days.windows(2).all(|w| w[0] < w[1]), "{year}: rounds out of order {days:?}");
            assert!(days.iter().all(|d| !no_match_day(*d)), "{year}: a cup round at Christmas");
            all.extend(days);
        }
        all.sort_unstable();
        for w in all.windows(2) {
            assert!(w[0].days_until(w[1]) >= 3, "{year}: cup rounds on {} and {}", w[0], w[1]);
        }
        // Rounds with top-division clubs keep clear of European nights.
        let comp = |key: &str| home.iter().find(|p| world.competition(p.competition_id).unwrap().key == key).unwrap();
        let big: Vec<Date> = comp("kingdom_cup").rounds.iter().skip(2).chain(comp("pyramid_cup").rounds.iter().skip(1)).map(|r| r.date).collect();
        for level in 1..=3u8 {
            let e = dates.euro(level);
            assert_eq!(e.league.len(), euro::matchday_count(level));
            assert!(e.league.windows(2).all(|w| w[0].days_until(w[1]) >= 7));
            assert!(e.league.iter().all(|d| !no_match_day(*d)), "{year}: level {level} at Christmas");
            if level == 3 {
                assert_eq!(e.league[5].year, year, "{year}: over before the new year");
            }
            for d in e.league.iter().chain(&e.playoff).chain(&e.last16).chain(&e.quarter).chain(&e.semi).chain([&e.final_day]) {
                assert!(big.iter().all(|b| b.days_until(*d).abs() >= 2), "{year}: level {level} on {d} beside a cup round");
            }
        }
    }
}

/// A season with a second tier full of B teams: every cup ends with a
/// winner, no B team enters, and no club has two cup ties within two days.
#[test]
fn every_cup_has_a_winner() {
    let pack = Pack::standard();
    let mut world = generate(&pack, 21);
    // Enough B teams in one nation that counting them would add a round.
    let nation = world.competitions.iter().filter(|c| c.cup_style == Some(CupStyle::National)).map(|c| (c.nation.clone(), c.eligible_tiers.clone())).find_map(|(n, tiers)| {
        let field = world.clubs.iter().filter(|c| c.nation == n && tiers.contains(&c.tier)).count();
        let below = field.next_power_of_two() / 2;
        let second = world.clubs.iter().filter(|c| c.nation == n && c.tier == 2).count();
        (field > below && field - below < second).then_some((n, field - below))
    });
    let (nation, spare) = nation.expect("a nation whose cup loses a round without its B teams");
    let mut b_teams = Vec::new();
    for c in world.clubs.iter_mut().filter(|c| c.nation == nation && c.tier == 2).take(spare) {
        c.name = format!("{} NXT", c.name);
        b_teams.push(c.id);
    }
    assert!(b_teams.iter().all(|&b| world.is_reserve_club(b)));
    let club = world.clubs.iter().filter(|c| c.nation == "ENG" && c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    // Four clubs by league place and one performance spot at most: places
    // the holders leave free go to clubs from the qualifying rounds.
    let top = &c.season.euro[0];
    for n in euro::ranking(&world) {
        let k = top.league_clubs.iter().filter(|&&x| world.club_nation(x) == n).count();
        assert!(k <= 5, "{k} clubs from {n} start in the league phase");
    }
    let end = Date::new(c.season.year + 1, 6, 25);
    while c.date < end {
        match career::advance_day(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::Sacked => panic!("sacked"),
            _ => {}
        }
    }
    for cup in &c.season.cups {
        let name = &world.competition(cup.competition_id).unwrap().name;
        assert!(cup.winner.is_some() && cup.runner_up.is_some(), "{name} has no winner");
        let ties: Vec<_> = c.season.fixtures.iter().filter(|f| f.competition_id == cup.competition_id).collect();
        assert!(ties.iter().all(|f| f.result.is_some()), "{name} has unplayed ties");
        assert_eq!(ties.iter().filter(|f| f.round_name == "Final").count(), 1, "{name}");
        assert!(ties.iter().all(|f| !b_teams.contains(&f.home) && !b_teams.contains(&f.away)), "a B team in {name}");
    }
    let mut played: std::collections::BTreeMap<u32, Vec<Date>> = Default::default();
    for f in c.season.fixtures.iter().filter(|f| f.knockout || c.season.euro.iter().any(|e| e.competition_id == f.competition_id)) {
        for id in [f.home, f.away] {
            played.entry(id).or_default().push(f.date);
        }
    }
    for (id, mut days) in played {
        days.sort_unstable();
        for w in days.windows(2) {
            assert!(w[0].days_until(w[1]) >= 2, "{} has cup ties on {} and {}", world.club(id).unwrap().name, w[0], w[1]);
        }
    }
}

#[test]
fn real_worlds_get_the_real_ranking() {
    let pack = Pack::standard();
    let mut w = generate(&pack, 3);
    w.meta.start_date = Date::new(2026, 7, 1);
    let england = |w: &fsw_core::model::World| euro::nation_coefficient(w, "ENG");
    let before = england(&w);
    tidy::world(&mut w, &pack);
    assert_eq!(england(&w), before, "generated worlds keep theirs");
    w.meta.provenance.fictional = false;
    tidy::world(&mut w, &pack);
    assert_eq!(england(&w), before, "a pack with whole totals keeps them");
    // Figures the size of one season are not five-season totals.
    for (i, code) in ["ESP", "FRA", "ENG", "POR", "NED", "BEL", "GER", "ITA"].iter().enumerate() {
        let p = &mut w.nations.iter_mut().find(|n| n.code == *code).unwrap().record.profile;
        p.coefficient = 22.0 - i as f32 * 0.3;
        p.coefficient_history = (2022..2027).map(|y| (y, 21.0)).collect();
    }
    tidy::world(&mut w, &pack);
    assert_eq!(euro::ranking(&w)[..8], ["ENG", "ITA", "ESP", "GER", "FRA", "NED", "POR", "BEL"].map(String::from));
    let set = england(&w);
    tidy::world(&mut w, &pack);
    assert_eq!(england(&w), set, "a second pass changes nothing");
}

#[test]
fn the_2028_finals_go_to_the_named_grounds() {
    let mut w = generate(&Pack::standard(), 3);
    let hosts = ["ENG", "SCO", "WAL", "IRL"].map(String::from);
    let made_up = intl::comps::host_grounds(&w, "euro_crown-2028", &hosts);
    assert!(made_up.windows(2).all(|g| g[0].capacity >= g[1].capacity), "the biggest first");
    w.meta.provenance.fictional = false;
    let real = intl::comps::host_grounds(&w, "euro_crown-2028", &hosts);
    assert_eq!(real.len(), 9);
    assert_eq!(real[0].name, "Wembley Stadium, London");
    for g in &real {
        assert!(intl::comps::venue_capacity(&w, &g.name).is_some_and(|c| c >= 50_000), "{}", g.name);
    }
}
