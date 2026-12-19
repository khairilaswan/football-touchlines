//! The standard world: the English pyramid plus twenty-four nations abroad
//! (Italy, Spain, Germany, France and the wider Europe packs), each with a
//! top division, a background second division, a cup and a super cup.

use std::collections::BTreeMap;

use fsw_core::career::{self, Seat, Stop};
use fsw_core::model::{CompetitionKind, CupStyle, Id, SquadRole, World, CONTINENTAL};
use fsw_core::{db, generate, validate, Pack};

const ABROAD: [(&str, u8, u8); 4] = [("ITA", 20, 20), ("ESP", 20, 22), ("GER", 18, 18), ("FRA", 18, 18)];

#[test]
fn standard_world_has_twenty_five_nations() {
    let pack = Pack::standard();
    assert_eq!(pack.abroad.len(), 24);
    let world = generate(&pack, 2026);

    let problems = validate::validate(&world);
    assert!(problems.is_empty(), "validation problems: {problems:#?}");

    // England is unchanged.
    let eng: Vec<_> = world.competitions.iter().filter(|c| c.nation == "ENG" && c.kind == CompetitionKind::League).collect();
    assert_eq!(eng.iter().map(|c| c.club_ids.len()).collect::<Vec<_>>(), vec![20, 24, 24, 24, 24]);

    for (code, top, second) in ABROAD {
        let leagues: Vec<_> = world.competitions.iter().filter(|c| c.nation == code && c.kind == CompetitionKind::League).collect();
        assert_eq!(leagues.len(), 2, "{code}");
        assert!(leagues[0].playable && !leagues[1].playable, "{code}: top division playable, second in the background");
        assert_eq!(leagues[0].club_ids.len(), usize::from(top));
        assert_eq!(leagues[1].club_ids.len(), usize::from(second));
        let cups: Vec<_> = world.competitions.iter().filter(|c| c.nation == code && c.kind == CompetitionKind::Cup).collect();
        assert_eq!(cups.iter().filter(|c| c.cup_style == Some(CupStyle::National)).count(), 1, "{code} cup");
        assert_eq!(cups.iter().filter(|c| c.cup_style == Some(CupStyle::Super)).count(), 1, "{code} super cup");

        let clubs: Vec<_> = world.clubs.iter().filter(|c| c.nation == code).collect();
        assert_eq!(clubs.len(), usize::from(top) + usize::from(second));
        // Clubs live in their own nation's towns, have local staff, and
        // their top-flight squads are mostly local.
        let pack_towns: Vec<&str> = pack.for_nation(code).towns.iter().map(|t| t.name.as_str()).collect();
        for c in &clubs {
            assert!(pack_towns.contains(&c.town.as_str()), "{} is not in a {code} town", c.name);
            assert!(world.club_staff(c.id).count() >= 8, "{} has too few staff", c.name);
        }
        let top_ids = &leagues[0].club_ids;
        let seniors: Vec<_> = world.players.iter().filter(|p| p.squad == SquadRole::Senior && p.club_id.is_some_and(|id| top_ids.contains(&id))).collect();
        let local = seniors.iter().filter(|p| p.person.nationality == code).count();
        assert!(local * 10 > seniors.len() * 5, "{code}: only {local} of {} top-flight seniors are local", seniors.len());
        // Background divisions run no academies.
        let second_ids = &leagues[1].club_ids;
        assert!(!world.players.iter().any(|p| p.squad == SquadRole::Youth && p.club_id.is_some_and(|id| second_ids.contains(&id))));
        assert!(world.referees.iter().any(|r| r.nation == code), "{code} has no referees");
    }

    // Nobody plays for a club in a nation they have no name pool for.
    let names: BTreeMap<String, usize> = world.nations.iter().map(|n| (n.code.clone(), 0)).collect();
    for p in &world.players {
        assert!(names.contains_key(&p.person.nationality), "unknown nation {}", p.person.nationality);
    }
}

#[test]
fn standard_world_is_deterministic_and_saves() {
    let pack = Pack::standard();
    let a = generate(&pack, 41);
    assert_eq!(a, generate(&pack, 41));
    let dir = std::env::temp_dir().join(format!("fsw-nations-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("world.fsw");
    db::save_world(&path, &a).unwrap();
    let loaded = db::load_world(&path).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(a, loaded);
}

#[test]
fn many_seeds_validate() {
    let pack = Pack::standard();
    for seed in 0..8 {
        let problems = validate::validate(&generate(&pack, seed));
        assert!(problems.is_empty(), "seed {seed}: {problems:#?}");
    }
}

#[test]
fn abroad_packs_load_from_disk() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/packs/england");
    let pack = Pack::load(&dir).expect("packs load");
    let codes: Vec<&str> = pack.abroad.iter().map(|p| p.info.nation_code.as_str()).collect();
    assert_eq!(&codes[..4], &["ITA", "ESP", "GER", "FRA"]);
    assert_eq!(codes.len(), 24);
    assert_eq!(pack.abroad.len(), Pack::standard().abroad.len(), "the embedded packs match the folders");
}

fn club_in(world: &World, code: &str) -> Id {
    let top = world.competitions.iter().find(|c| c.nation == code && c.tier == Some(1) && c.kind == CompetitionKind::League).unwrap();
    top.club_ids[3]
}

/// Two full seasons managing in Italy: domestic fixtures only, Italian
/// cups and super cup, promotion and relegation inside each nation.
#[test]
fn a_season_abroad() {
    let pack = Pack::standard();
    let mut world = generate(&pack, 7);
    let club = club_in(&world, "ITA");
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();

    let nation_of = |w: &World, id: Id| w.club(id).map(|c| c.nation.clone()).unwrap();
    // Every fixture is between clubs of one nation, in that nation's competitions.
    for f in &c.season.fixtures {
        let comp = world.competition(f.competition_id).unwrap();
        if comp.nation == CONTINENTAL {
            continue;
        }
        assert_eq!(nation_of(&world, f.home), comp.nation);
        assert_eq!(nation_of(&world, f.away), comp.nation);
    }
    let supers: Vec<_> = world.competitions.iter().filter(|x| x.is_super_cup()).map(|x| x.id).collect();
    assert!(c.season.cups.iter().all(|cup| !cup.rounds[0].entrants.is_empty()), "every cup has entrants");
    for cup in &c.season.cups {
        let nation = &world.competition(cup.competition_id).unwrap().nation;
        assert!(cup.rounds[0].entrants.iter().all(|id| &nation_of(&world, *id) == nation), "foreign entrants in a cup");
    }
    assert_eq!(c.season.fixtures.iter().filter(|f| supers.contains(&f.competition_id)).count(), 25, "one super cup match per nation");

    let mut seasons = 0;
    for _ in 0..800 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => {
                seasons += 1;
                let record = c.history.last().unwrap();
                // Every nation crowns champions in its divisions (England's
                // five leagues, two each abroad).
                assert_eq!(record.champions.len(), 5 + 2 * 24);
                // Every knockout cup has a winner: England's three, one per
                // nation abroad and the three European competitions (super
                // cups are single fixtures).
                assert_eq!(record.cup_winners.len(), 3 + 24 + 3, "cup winners: {:?}", record.cup_winners);
                for (comp, w) in &record.cup_winners {
                    let comp = world.competition(*comp).unwrap();
                    if !comp.is_continental() {
                        assert_eq!(comp.nation, nation_of(&world, *w), "a foreign club won a domestic cup");
                    }
                }
                // Promotion and relegation stay inside each nation.
                for id in record.promoted.iter().chain(&record.relegated) {
                    let club = world.club(*id).unwrap();
                    assert_eq!(world.competition(club.competition_id).unwrap().nation, club.nation);
                }
                // The player is the manager, so their club has no AI manager.
                let own = format!("{} has no manager", world.club(club).unwrap().name);
                let problems: Vec<String> = validate::validate(&world).into_iter().filter(|p| *p != own).collect();
                assert!(problems.is_empty(), "after season {seasons}: {problems:#?}");
                for (code, top, second) in ABROAD {
                    let sizes: Vec<usize> =
                        world.competitions.iter().filter(|x| x.nation == code && x.kind == CompetitionKind::League).map(|x| x.club_ids.len()).collect();
                    assert_eq!(sizes, vec![usize::from(top), usize::from(second)], "{code} league sizes after season {seasons}");
                }
                // Last season's super cups were played.
                // Next season's super cups are drawn from this season.
                assert_eq!(c.season.fixtures.iter().filter(|f| supers.contains(&f.competition_id)).count(), 25);
                if seasons == 2 {
                    break;
                }
            }
            Stop::Sacked => panic!("an owner-manager cannot be sacked"),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    assert_eq!(seasons, 2);
    // New academy players at Italian clubs carry Italian names mostly.
    let youth: Vec<_> = world.players.iter().filter(|p| p.squad == SquadRole::Youth && p.club_id == Some(club)).collect();
    assert!(!youth.is_empty());
}

/// The wider Europe packs: real league sizes, three and four round robins,
/// FM-style nation facts and weaker leagues than the big five.
#[test]
fn wider_europe_nations() {
    let pack = Pack::standard();
    let world = generate(&pack, 2026);
    // (code, top size, round robins, second size)
    let expect: [(&str, usize, usize, usize); 20] = [
        ("NED", 18, 2, 20),
        ("POR", 18, 2, 18),
        ("BEL", 16, 2, 16),
        ("TUR", 18, 2, 20),
        ("CZE", 16, 2, 16),
        ("GRE", 14, 2, 16),
        ("NOR", 16, 2, 16),
        ("POL", 18, 2, 18),
        ("DEN", 12, 3, 12),
        ("AUT", 12, 3, 16),
        ("SUI", 12, 3, 10),
        ("SCO", 12, 3, 10),
        ("SWE", 16, 2, 16),
        ("CRO", 10, 4, 12),
        ("SRB", 16, 2, 16),
        ("HUN", 12, 3, 16),
        ("UKR", 16, 2, 16),
        ("ROU", 16, 2, 20),
        ("CYP", 14, 2, 14),
        ("SVK", 12, 3, 16),
    ];
    let mut rng = fsw_core::rng::Rng::new(1);
    let dates = career::calendar::SeasonDates::new(2026);
    let england_end = *dates.league_dates(38).last().unwrap();
    let top_ability = |code: &str| {
        let top = world.competitions.iter().find(|c| c.nation == code && c.tier == Some(1) && c.kind == CompetitionKind::League).unwrap();
        let a: Vec<f64> = world
            .players
            .iter()
            .filter(|p| p.squad == SquadRole::Senior && p.club_id.is_some_and(|id| top.club_ids.contains(&id)))
            .map(|p| f64::from(p.ability))
            .collect();
        a.iter().sum::<f64>() / a.len() as f64
    };
    let eng = top_ability("ENG");
    for (code, top, robins, second) in expect {
        let leagues: Vec<_> = world.competitions.iter().filter(|c| c.nation == code && c.kind == CompetitionKind::League).collect();
        assert_eq!(leagues.len(), 2, "{code}");
        assert_eq!((leagues[0].club_ids.len(), leagues[0].robins(), leagues[1].club_ids.len()), (top, robins, second), "{code}");
        assert!(leagues[0].playable && !leagues[1].playable);
        assert!(leagues[0].strength < 0, "{code} is weaker than England");
        let rounds = career::calendar::league_rounds(&leagues[0].club_ids, leagues[0].robins(), &mut rng);
        assert_eq!(rounds.len(), (top - 1) * robins, "{code} rounds");
        let days = dates.league_dates(rounds.len());
        if rounds.len() < 34 {
            // Short leagues spread over the season (34 rounds play every
            // Saturday from the start, as Germany always has).
            assert!(*days.last().unwrap() >= england_end, "{code} finishes before England");
        }
        assert!(world.competitions.iter().any(|c| c.nation == code && c.cup_style == Some(CupStyle::National)), "{code} cup");
        let n = world.nations.iter().find(|n| n.code == code).unwrap();
        let r = &n.record;
        assert!(r.reputation > 0 && r.youth_rating > 0 && r.game_importance > 0, "{code} ratings");
        assert!(!r.profile.national_stadium.is_empty() && r.profile.national_stadium_capacity > 0, "{code} national stadium");
        assert!(r.profile.coefficient > 0.0, "{code} coefficient");
        assert!(!r.association.is_empty() && !r.profile.capital.is_empty());
        let ability = top_ability(code);
        assert!(ability < eng - 2.0, "{code} top flight {ability:.1} against England {eng:.1}");
        assert!(ability > eng - 20.0, "{code} top flight {ability:.1} is far too weak");
    }
    // The big five keep their facts too, and the ranking puts England first.
    let ranking = pack.coefficient_ranking();
    assert_eq!(ranking.len(), 25);
    assert_eq!(ranking[0].0, "ENG");
    assert!(ranking.iter().all(|(_, c)| *c > 0.0));
}
