//! International football over a full cycle: setup, the Euro Nations
//! Series, Euro Crown qualifying, play-offs and finals, Globe Cup
//! qualifying in every confederation and the 48-team finals.

use std::collections::BTreeMap;

use fsw_core::career::intl::{self, play};
use fsw_core::career::{self, Seat};
use fsw_core::date::Date;
use fsw_core::{generate, Pack};

#[test]
fn full_cycle() {
    let pack = Pack::standard();
    let mut world = generate(&pack, 11);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    let start = std::time::Instant::now();
    intl::setup(&mut world, &mut c, &pack);
    eprintln!("setup {:?}, {} nations, {} players", start.elapsed(), c.intl.teams.len(), world.players.len());
    assert!(c.intl.teams.len() >= 119);
    // Setting up again changes nothing.
    let players = world.players.len();
    intl::setup(&mut world, &mut c, &pack);
    assert_eq!(players, world.players.len());
    for code in ["FRA", "JPN", "NZL", "ARG", "USA"] {
        assert!(play::coach(&world, code).is_some(), "{code} has a coach");
    }
    let end = Date::new(2030, 8, 1);
    let mut days = 0;
    while c.date < end {
        intl::daily(&mut world, &mut c, &pack);
        // No team plays twice within two days.
        let today: Vec<&intl::IntlFixture> = c.intl.fixtures.iter().filter(|f| f.date == c.date).collect();
        let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
        for f in &today {
            assert!(f.result.is_some(), "{} {} v {} not played", f.label, f.home, f.away);
            *seen.entry(&f.home).or_default() += 1;
            *seen.entry(&f.away).or_default() += 1;
        }
        // Nobody stays away once his nation is out of a tournament.
        for (from, until, code) in c.intl.away.values() {
            if let Some(d) = c.intl.teams[code].out_on.filter(|d| d > from) {
                assert!(*until <= d.add_days(2), "{code} went out on {d}, players away until {until}");
            }
        }
        assert!(seen.values().all(|n| *n == 1), "a team plays twice on {}: {:?}", c.date, seen.iter().filter(|x| *x.1 > 1).collect::<Vec<_>>());
        c.date = c.date.add_days(1);
        days += 1;
    }
    eprintln!("{days} days in {:?}, {} fixtures", start.elapsed(), c.intl.fixtures.len());
    for e in &c.intl.editions {
        eprintln!(
            "{:<16} {:<36} done {:<5} winner {:?} qualified {} playoff {} stages {:?}",
            e.key,
            e.name,
            e.done,
            e.winner,
            e.qualified.len(),
            e.playoff.len(),
            e.stages.iter().map(|s| (s.key.as_str(), s.done)).collect::<Vec<_>>()
        );
    }
    let euro = c.intl.edition("euro_crown-2028").expect("Euro Crown 2028");
    assert!(euro.done && euro.winner.is_some());
    // The four hosts play in qualifying, in different groups, and at most
    // two of those that fail are let in all the same.
    let quali = c.intl.edition("euro_crown_q-2028").expect("Euro Crown qualifying");
    let qg = &quali.stage("groups").unwrap().groups;
    assert_eq!(euro.hosts.len(), 4);
    for h in &euro.hosts {
        assert_eq!(qg.iter().filter(|g| g.teams.contains(h)).count(), 1, "{h} plays in qualifying");
    }
    assert!(qg.iter().all(|g| g.teams.iter().filter(|t| euro.hosts.contains(t)).count() <= 1), "hosts in different groups");
    assert_eq!(quali.qualified.len(), 24);
    let on_merit = |t: &String| {
        let place = qg.iter().enumerate().find_map(|(gi, g)| {
            let rows = intl::table(&c.intl, "euro_crown_q-2028", "groups", gi as u8, &g.teams);
            rows.iter().position(|r| &r.code == t)
        });
        place.is_some_and(|p| p < 2) || quali.stage("po-final").is_some_and(|s| s.ties.iter().any(|x| x.winner.as_ref() == Some(t)))
    };
    let let_in = quali.qualified.iter().filter(|t| !on_merit(t)).collect::<Vec<_>>();
    eprintln!("let in as hosts: {let_in:?}; play-offs {:?}", quali.stages.iter().map(|s| (s.name.as_str(), s.ties.len())).collect::<Vec<_>>());
    assert!(let_in.len() <= 2 && let_in.iter().all(|t| euro.hosts.contains(t)), "{let_in:?}");
    // Grounds: no crowd bigger than its ground, no small grounds, the final
    // at the biggest.
    let ec: Vec<&intl::IntlFixture> = c.intl.fixtures.iter().filter(|f| f.edition == "euro_crown-2028").collect();
    assert_eq!(ec.len(), 51);
    let seats = |v: &str| intl::comps::venue_capacity(&world, v).unwrap_or_else(|| panic!("{v} is not a known ground"));
    for f in &ec {
        assert!(f.result.as_ref().unwrap().attendance <= seats(&f.venue), "{} at {}", f.label, f.venue);
        assert!(ec.iter().filter(|g| g.venue == f.venue && g.date == f.date).count() == 1, "two matches at {} on {}", f.venue, f.date);
    }
    let last = ec.iter().find(|f| f.stage == "final").unwrap();
    assert!(ec.iter().all(|f| seats(&f.venue) <= seats(&last.venue)), "the final at {}", last.venue);
    let groups = euro.stage("groups").unwrap();
    assert_eq!(groups.groups.iter().map(|g| g.teams.len()).sum::<usize>(), 24);
    let globe = c.intl.edition("globe_cup-2030").expect("Globe Cup 2030");
    let gg = globe.stage("groups").unwrap();
    assert_eq!(gg.groups.iter().map(|g| g.teams.len()).sum::<usize>(), 48);
    let ens = c.intl.edition("ens-2026").expect("ENS 2026");
    assert!(ens.done && ens.winner.is_some());
    assert!(c.intl.edition("ens-2028").is_some_and(|e| e.done));
    for key in ["africa_crown-2027", "north_crown-2027", "asia_crown-2027", "americas_crown-2028", "africa_crown-2028", "oceania_crown-2028", "north_crown-2029"] {
        assert!(c.intl.edition(key).is_some_and(|e| e.done && e.winner.is_some()), "{key}");
    }
    // Caps were won.
    assert!(world.players.iter().any(|p| p.caps >= 10));
    let r: Vec<String> = c.intl.ranked().into_iter().take(10).collect();
    eprintln!("top 10: {r:?}");
}

/// In a real career: windows keep top divisions free, called-up players
/// miss their club's matches in the window, the club hears about it, and
/// can ask a coach to spare a player once.
#[test]
fn call_ups_in_a_career() {
    use fsw_core::career::calendar::SeasonDates;
    use fsw_core::career::{pages, Stop};
    let pack = Pack::standard();
    let mut world = generate(&pack, 5);
    // The club with the most internationals.
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    let dates = SeasonDates::new(c.season.year);
    // No top-division match on a window match day.
    for f in &c.season.fixtures {
        let comp = world.competition(f.competition_id).unwrap();
        if comp.tier == Some(1) {
            for w in &dates.windows {
                assert!(f.date != w[0] && f.date != w[1], "{} on window day {}", comp.name, f.date);
            }
        }
    }
    let oct = dates.windows[1];
    let mut asked = false;
    let mut seen_call_up = false;
    let start = std::time::Instant::now();
    while c.date <= oct[1].add_days(2) {
        // Ask once, the first time anybody is called up before the window.
        if !asked {
            let ours: Vec<u32> =
                c.intl.away.iter().filter(|(id, a)| a.0 > c.date && world.player(**id).is_some_and(|p| p.club_id == Some(club))).map(|(id, _)| *id).collect();
            if let Some(id) = ours.first() {
                seen_call_up = true;
                let r = pages::run(&mut world, &mut c, &pack, "international", "spare", &serde_json::json!({ "player": id }));
                assert!(r.is_ok(), "{r:?}");
                eprintln!("asked: {}", r.unwrap());
                let again = pages::run(&mut world, &mut c, &pack, "international", "spare", &serde_json::json!({ "player": id }));
                assert!(again.is_err(), "only once per call-up");
                asked = true;
            }
        }
        // Players away are not available to the club.
        for (id, a) in &c.intl.away {
            if a.0 <= c.date && c.date <= a.1 {
                assert!(!fsw_core::career::sheets::available(&c, *id));
            }
        }
        match career::advance_day(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::Sacked => panic!("sacked"),
            _ => {}
        }
    }
    eprintln!("to {} in {:?}", c.date, start.elapsed());
    assert!(seen_call_up, "nobody at the biggest club was called up");
    assert!(c.inbox.iter().any(|m| m.subject == "International call-ups"));
    let played: Vec<_> = c.intl.fixtures.iter().filter(|f| f.result.is_some()).collect();
    assert!(played.len() > 150, "{} international matches", played.len());
    // The page draws.
    let p = pages::view(&world, &c, "international", &serde_json::json!({ "nation": "FRA" })).unwrap();
    assert_eq!(p.tabs[0].key, "nation");
    let p = pages::view(&world, &c, "international", &serde_json::Value::Null).unwrap();
    // Overview, my players, competitions, national teams, national jobs, ranking.
    assert!(p.tabs.len() == 6, "{} tabs", p.tabs.len());
    // Match details for a played international.
    let d = fsw_core::career::matchinfo::intl_details(&world, &c, played[0].id).unwrap();
    assert!(d.played && !d.lineups[0].is_empty());
}
