//! Phase 1 gate: a full season plays from first fixture to rollover with
//! realistic results, and the next season is set up correctly.

use fsw_core::career::{self, FixtureKind, Seat, Stop};
use fsw_core::model::CompetitionKind;
use fsw_core::{generate, Pack};

#[test]
fn a_full_season_plays_and_rolls_over() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    let year = c.season.year;
    let mut user_matches = 0;
    let mut stops = 0;
    let finished_season = loop {
        stops += 1;
        assert!(stops < 400, "season never ended");
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                let played = career::play_match(&mut world, &mut c, &pack, user_matches % 10 == 0).unwrap();
                if user_matches % 10 == 0 {
                    let replay = played.outcome.replay.as_ref().expect("watched match has a replay");
                    assert!(replay.frames.len() / replay.frame_len > 5000);
                }
                user_matches += 1;
            }
            Stop::SeasonEnd { year } => break year,
            Stop::Sacked => panic!("owner-manager cannot be sacked"),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    };
    assert_eq!(finished_season, year);
    let record = c.history.last().expect("season recorded");
    // Every league fixture of the finished season was played: 46 or 38 per club.
    assert!(user_matches >= 46, "user club played {user_matches}");
    // Promotion and relegation kept every league at its size.
    for comp in world.competitions.iter().filter(|c| c.kind == CompetitionKind::League) {
        assert_eq!(comp.club_ids.len(), usize::from(comp.size.unwrap()), "{}", comp.name);
        for id in &comp.club_ids {
            let club = world.club(*id).unwrap();
            assert_eq!(club.competition_id, comp.id);
            assert_eq!(Some(club.tier), comp.tier);
        }
    }
    assert_eq!(record.promoted.len(), 3 + 3 + 4 + 2);
    assert_eq!(record.relegated.len(), 3 + 3 + 4 + 2);
    assert_eq!(record.champions.len(), 5);
    assert_eq!(record.cup_winners.len(), 3, "kingdom, pyramid and lower trophy finished");
    // Next season is ready.
    assert_eq!(c.season.year, year + 1);
    let next_league = c.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League).count();
    assert_eq!(next_league, 20 * 19 + 4 * 24 * 23);
    // Squads are valid for the new season.
    for club in &world.clubs {
        let seniors = world.squad(club.id).filter(|p| p.squad == fsw_core::model::SquadRole::Senior).count();
        assert!(seniors >= 20, "{} has {seniors}", club.name);
    }
    let user_name = world.club(club).unwrap().name.clone();
    let problems: Vec<String> = fsw_core::validate::validate(&world).into_iter().filter(|p| *p != format!("{user_name} has no manager")).collect();
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn league_results_are_realistic() {
    let pack = Pack::england();
    let mut world = generate(&pack, 77);
    let club = world.clubs.iter().find(|c| c.tier == 4).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    // Play until the end of the league season.
    let end = c.season.league_end;
    while c.date <= end {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                // Owner-only seats can take a quick result.
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            _ => break,
        }
    }
    let league: Vec<&career::Fixture> = c.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && f.result.is_some()).collect();
    assert!(league.len() > 2000, "{} league games played", league.len());
    let goals: u32 = league
        .iter()
        .map(|f| {
            let r = f.result.as_ref().unwrap();
            u32::from(r.home_goals + r.away_goals)
        })
        .sum();
    let per_game = goals as f64 / league.len() as f64;
    assert!((2.2..=3.3).contains(&per_game), "goals per game {per_game}");
    let home_wins = league
        .iter()
        .filter(|f| {
            let r = f.result.as_ref().unwrap();
            r.home_goals > r.away_goals
        })
        .count();
    let away_wins = league
        .iter()
        .filter(|f| {
            let r = f.result.as_ref().unwrap();
            r.home_goals < r.away_goals
        })
        .count();
    assert!(home_wins > away_wins);
    // The champions of each division earn sensible points totals.
    for comp in c.season.leagues.keys() {
        let table = c.table(*comp);
        let top = table[0].points;
        let bottom = table.last().unwrap().points;
        let games = table[0].played;
        assert!(games >= 38);
        // Champions on main range from 1.67 to 1.80 points a game over seeds
        // 77 to 82, so the floor sits below that spread rather than inside it.
        assert!(top as f64 / games as f64 > 1.6 && (top as f64 / (games as f64)) < 2.8, "top {top} from {games}");
        assert!((bottom as f64 / games as f64) < 1.2, "bottom {bottom} from {games}");
    }
}

#[test]
fn career_saves_and_loads() {
    let pack = Pack::england();
    let mut world = generate(&pack, 5);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    for _ in 0..3 {
        if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
        }
    }
    let dir = std::env::temp_dir().join(format!("fsw-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("career.fsw");
    fsw_core::db::save_career(&path, &world, &c).unwrap();
    let (w2, c2) = fsw_core::db::load_career(&path).unwrap();
    let c2 = c2.expect("career stored");
    // The last watched match stays in memory only.
    c.last_match = None;
    assert_eq!(c2, c);
    assert_eq!(w2, world);
    // A plain world save has no career.
    let plain = dir.join("world.fsw");
    fsw_core::db::save_world(&plain, &world).unwrap();
    assert!(fsw_core::db::load_career(&plain).unwrap().1.is_none());
    std::fs::remove_dir_all(&dir).ok();
}
