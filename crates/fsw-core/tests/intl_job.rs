//! The player's national team job: appointment, the squad he changes, his
//! matches stopping the calendar, the FA; and (ignored, on demand) five
//! years of a dual role with the world's player supply measured.

use std::collections::BTreeMap;

use fsw_core::career::intl::{self, job, play};
use fsw_core::career::{self, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::World;
use fsw_core::{generate, Pack};

fn start(seed: u64) -> (Pack, World, career::Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    intl::setup(&mut world, &mut c, &pack);
    (pack, world, c)
}

/// Plays on to `until` (a day at a time with `daily`, else stop to stop),
/// playing every match; returns the national matches
/// that stopped the calendar.
fn run(world: &mut World, c: &mut career::Career, pack: &Pack, until: Date, daily: bool, mut on_day: impl FnMut(&mut World, &mut career::Career)) -> u32 {
    let mut stops = 0;
    while c.date < until {
        on_day(world, c);
        let stop = if daily { career::advance_day(world, c, pack) } else { career::advance(world, c, pack) };
        match stop {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::IntlMatchDay { fixture_id } => {
                let played = job::play_match(world, c, false).unwrap();
                assert_eq!(played.fixture.id, fixture_id);
                stops += 1;
            }
            Stop::Sacked => panic!("sacked by the club"),
            _ => {}
        }
    }
    stops
}

#[test]
fn national_job_basics() {
    let (pack, mut world, mut c) = start(5);
    // Not good enough at first for a top nation with a coach in post.
    if let Some(club) = world.clubs.iter_mut().find(|x| x.id == c.club_id) {
        club.reputation = 30;
    }
    assert!(job::appoint(&mut world, &mut c, "ENG").is_err());
    if let Some(club) = world.clubs.iter_mut().find(|x| x.id == c.club_id) {
        club.reputation = 95;
    }
    let had = play::coach(&world, "ENG").map(|s| s.id).expect("England have a coach");
    job::appoint(&mut world, &mut c, "ENG").unwrap();
    assert!(play::coach(&world, "ENG").is_none(), "the AI coach makes way");
    assert!(world.staff.iter().any(|s| s.id == had && s.profile.national_team.is_none()));
    assert_eq!(c.intl.user_nation.as_deref(), Some("ENG"));
    assert!(job::set_tactic(&mut c, "4-3-3", "Balanced").is_ok() || job::copy_club_tactic(&mut c).is_ok());
    let mut changed = false;
    let stops = run(&mut world, &mut c, &pack, Date::new(2026, 10, 20), true, |w, c| {
        if changed || job::squad_open(c).is_none() {
            return;
        }
        let squad = c.intl.teams["ENG"].squad.clone();
        let out = *squad.last().unwrap();
        let cand = job::candidates(w, c);
        assert!(!cand.is_empty(), "players to call up");
        job::call_up(w, c, cand[0]).unwrap_or_else(|e| {
            // A full squad: leave someone out first.
            job::drop_player(w, c, out, false).unwrap();
            job::call_up(w, c, cand[0]).unwrap();
            e
        });
        assert!(c.intl.teams["ENG"].squad.contains(&cand[0]));
        assert!(c.intl.away.contains_key(&cand[0]));
        changed = true;
    });
    assert!(changed, "the squad could be changed before the window");
    assert!(stops >= 2, "England's matches stopped the calendar ({stops})");
    let j = c.intl.job.as_ref().unwrap();
    assert_eq!(u32::from(j.played), stops);
    eprintln!("record {}-{}-{}, confidence {:.1}", j.won, j.drawn, j.lost, j.confidence);
    // Stepping down leaves the post vacant; it is filled later.
    job::leave(&world, &mut c, "Resigned", "");
    assert!(c.intl.job.is_none() && c.intl.user_nation.is_none());
    assert!(c.intl.vacant.contains_key("ENG"));
    run(&mut world, &mut c, &pack, Date::new(2027, 1, 20), false, |_, _| {});
    assert!(play::coach(&world, "ENG").is_some(), "England appoint a new coach");
    assert!(!c.intl.vacant.contains_key("ENG"));
}

/// The good players eligible for a nation (aged 31 or less, at its level).
fn good(world: &World, c: &career::Career, code: &str) -> usize {
    let base = c.intl.teams.get(code).map(|t| t.base).filter(|b| *b > 0).unwrap_or_else(|| intl::setup::strength(world, code));
    world
        .players
        .iter()
        .filter(|p| p.club_id.is_some() && intl::setup::eligible(p, code) && world.age(&p.person) <= 31 && i32::from(p.ability) >= i32::from(base) - 18)
        .count()
}

/// Five years as club manager and England head coach (about 15 minutes in
/// a release build): `cargo test --release --test intl_job -- --ignored --nocapture`.
#[test]
#[ignore]
fn five_years_dual_role() {
    let (pack, mut world, mut c) = start(7);
    if let Some(club) = world.clubs.iter_mut().find(|x| x.id == c.club_id) {
        club.reputation = 95;
    }
    job::appoint(&mut world, &mut c, "ENG").unwrap();
    let watch = ["ENG", "SCO", "NIR", "IRL", "WAL", "FRA", "NGA", "SEN", "BRA", "ARG", "URU", "JPN", "GER", "ESP"];
    let before: BTreeMap<&str, usize> = watch.iter().map(|c2| (*c2, good(&world, &c, c2))).collect();
    let mut stops = 0;
    let mut injured_in_squads = 0;
    for year in 2027..=2031 {
        stops += run(&mut world, &mut c, &pack, Date::new(year, 7, 2), false, |w, c| {
            // An injured player in a national squad on a match day.
            for f in c.intl.fixtures.iter().filter(|f| f.date == c.date && f.result.is_none()) {
                for code in [&f.home, &f.away] {
                    if let Some(t) = c.intl.teams.get(code) {
                        injured_in_squads += t.squad.iter().filter(|id| c.players.get(id).is_some_and(|s| s.injury_days > 2)).count();
                    }
                }
            }
            let _ = w;
        });
        let top: Vec<String> = c.intl.ranked().into_iter().take(10).collect();
        let j = c.intl.job.as_ref();
        eprintln!(
            "{year}: top 10 {:?}; ENG #{} ({:.0}); job {:?}",
            top,
            c.intl.rank_of("ENG"),
            c.intl.points("ENG"),
            j.map(|j| (j.nation.clone(), j.played, j.won, j.drawn, j.lost, j.confidence.round()))
        );
    }
    eprintln!("national matches that stopped the calendar: {stops}");
    eprintln!("injured players in squads on match days (out over 2 more days): {injured_in_squads}");
    for code in watch {
        eprintln!("{code}: good players {} -> {}, stand-ins {}", before[code], good(&world, &c, code), c.intl.stand_ins.get(code).map_or(0, Vec::len));
    }
    for e in c.intl.editions.iter().filter(|e| e.winner.is_some()) {
        eprintln!("{:<28} winner {:?}", e.name, e.winner);
    }
    if let Some(j) = &c.intl.job {
        for (d, v) in &j.verdicts {
            eprintln!("verdict {d}: {v}");
        }
    }
    for p in &c.intl.past {
        eprintln!("past job {:?}", p);
    }
    for (d, n) in c.intl.coach_news.iter().rev().take(20) {
        eprintln!("coach news {d}: {n}");
    }
    let scheduled = c.intl.fixtures.iter().filter(|f| f.date < c.date).count();
    let unplayed = c.intl.fixtures.iter().filter(|f| f.date < c.date && f.result.is_none()).count();
    eprintln!("fixtures before today {scheduled}, unplayed {unplayed}");
    assert_eq!(unplayed, 0);
    assert!(stops > 30);
}

/// What the first supply does in the England-only world and the standard
/// one: young players added, and stand-ins for nations short of good
/// players (`-- --ignored --nocapture`).
#[test]
#[ignore]
fn supply_by_world() {
    for (label, pack) in [("england", Pack::england()), ("standard", Pack::standard())] {
        let mut world = generate(&pack, 7);
        let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
        let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
        intl::setup(&mut world, &mut c, &pack);
        let codes: Vec<String> = c.intl.teams.keys().cloned().collect();
        let short = codes.iter().filter(|x| good(&world, &c, x) < 18).count();
        let players = world.players.len();
        let added = intl::setup::supply(&mut world, &mut c, &pack);
        let stand_ins: usize = c.intl.stand_ins.values().map(Vec::len).sum();
        eprintln!(
            "{label}: {} clubs, {short} nations short of good players; {} young players added ({} -> {}); {stand_ins} stand-ins for {} nations; BRA {}, ARG {}, GER {}",
            world.clubs.len(),
            added.values().sum::<usize>(),
            players,
            world.players.len(),
            c.intl.stand_ins.len(),
            c.intl.stand_ins.get("BRA").map_or(0, Vec::len),
            c.intl.stand_ins.get("ARG").map_or(0, Vec::len),
            c.intl.stand_ins.get("GER").map_or(0, Vec::len),
        );
        // Stand-ins never join the world.
        assert!(world.players.iter().all(|p| p.id < intl::setup::STAND_IN_BASE));
        assert!(c.intl.stand_ins.values().flatten().all(|p| p.club_id.is_none() && p.id >= intl::setup::STAND_IN_BASE));
    }
}
