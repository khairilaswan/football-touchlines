//! End-to-end tests for:
//! - Unified monthly awards (no duplicate generation in `analytics`)
//! - Global match-by-match Club Elo & real-world club reputation drift
//! - Exposed UEFA-style Club Coefficients (`CupView::club_ranking` + World Hub)
//! - Full Ballon d'Or Gala (early-September 30-man shortlist -> late-October ceremony)
//! - European Golden Shoe & Continental/International tournament awards

use serde_json::{json, Value};

use fsw_core::career::extra::gala::{ceremony_date, shortlist_date};
use fsw_core::career::{self, elo, pages, schedule, view, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::{generate, Pack};

fn advance_until(world: &mut fsw_core::model::World, career: &mut career::Career, pack: &Pack, target: Date) {
    let mut guard = 0;
    while career.date <= target {
        guard += 1;
        assert!(guard < 800, "stuck advancing to {target}, currently at {}", career.date);
        match career::advance_day(world, career, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, career, pack, false).unwrap();
            }
            Stop::IntlMatchDay { .. } => {
                career::intl::job::play_match(world, career, false).unwrap();
            }
            Stop::Sacked => panic!("owner cannot be sacked"),
            Stop::SeasonEnd { .. } | Stop::Week { .. } => {}
        }
    }
}

#[test]
fn full_gala_golden_shoe_club_elo_and_unified_monthly_awards() {
    let pack = Pack::england();
    let mut world = generate(&pack, 42);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    career.speed.skipping = true;
    let start_year = career.season.year;

    // 1. Club Elo seeded cleanly on career start.
    assert!(!career.club_elo.clubs.is_empty());
    let initial_elo = elo::rating(&world, &career, club);
    assert!(initial_elo > 950.0 && initial_elo < 2100.0);

    // 2. Calendar exposes both early-September shortlist and last-Monday-of-October ceremony.
    let sl_date = shortlist_date(start_year + 1);
    let cer_date = ceremony_date(start_year + 1);
    assert_eq!(sl_date.month, 9);
    assert_eq!(sl_date.weekday(), 0); // Monday
    assert_eq!(cer_date.month, 10);
    assert_eq!(cer_date.weekday(), 0); // Monday
    assert!(cer_date.day >= 25);

    let cal = schedule::events(&world, &career, Date::new(start_year + 1, 9, 1), Date::new(start_year + 1, 10, 31));
    assert!(cal.iter().any(|e| e.kind == schedule::EventKind::Award && e.date == sl_date && e.title.contains("Ballon d'Or shortlist")));
    assert!(cal.iter().any(|e| e.kind == schedule::EventKind::Award && e.date == cer_date && e.title.contains("Ballon d'Or Gala")));

    // 3. Play through season 1 rollover.
    let mut stops = 0;
    loop {
        stops += 1;
        assert!(stops < 600, "season 1 never ended");
        match career::advance(&mut world, &mut career, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut career, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => break,
            Stop::Sacked => panic!("owner cannot be sacked"),
            Stop::Week { .. } | Stop::IntlMatchDay { .. } => {}
        }
    }

    // Monthly awards unified: populated in extra.awards.monthly with player_id, never duplicated in analytics.awards.
    assert!(!career.extra.awards.monthly.is_empty(), "monthly awards should be populated");
    assert!(career.extra.analytics.awards.is_empty(), "legacy analytics.awards should no longer duplicate monthly awards");
    assert!(
        career
            .extra
            .awards
            .monthly
            .iter()
            .any(|m| m.award == "Player of the Month" && m.player_id.is_some() && m.club_id.is_some()),
        "monthly player awards should carry player_id and club_id"
    );

    // Club Elo updated across matches and snapshotted at season end.
    assert!(career.club_elo.clubs.values().any(|e| e.matches >= 30));
    assert_eq!(career.club_elo.history.len(), 1);
    assert_eq!(career.club_elo.history[0].0, start_year);

    // European Golden Shoe recorded at season end.
    let shoe = career.extra.awards.global.golden_shoes.last().expect("Golden Shoe winner recorded");
    assert_eq!(shoe.year, start_year);
    assert!(!shoe.entries.is_empty());
    let shoe_winner = &shoe.entries[0];
    assert!(shoe_winner.goals > 0 && shoe_winner.points > 0.0);
    assert!((shoe_winner.points - f32::from(shoe_winner.goals) * shoe_winner.multiplier).abs() < 0.2);

    // Cycle snapshot captured for the upcoming autumn Ballon d'Or gala.
    assert!(career.extra.awards.global.pending_cycle.as_ref().is_some_and(|c| c.season_year == start_year));

    // 4. Advance to early-September 30-man shortlist.
    advance_until(&mut world, &mut career, &pack, sl_date);
    let sl = career.extra.awards.global.shortlist.as_ref().expect("Ballon d'Or 30-man shortlist should be announced");
    assert_eq!(sl.year, start_year + 1);
    assert_eq!(sl.nominees.len(), 30, "shortlist should contain 30 nominees");

    // 5. Advance to last-Monday-of-October Ballon d'Or Ceremony.
    advance_until(&mut world, &mut career, &pack, cer_date);
    let gala = career.extra.awards.global.galas.last().expect("Ballon d'Or Gala should have run");
    assert_eq!(gala.year, start_year + 1);
    assert_eq!(gala.season_year, start_year);
    assert_eq!(gala.ballon_dor.len(), 30, "Ballon d'Or should rank Top 30");
    assert_eq!(gala.ballon_dor.iter().map(|b| u32::from(b.first_place_votes)).sum::<u32>(), 100, "100-journalist jury votes");
    assert!(gala.ballon_dor.windows(2).all(|w| w[0].points >= w[1].points), "votes must be descending");
    assert!(!gala.kopa.is_empty(), "Kopa Trophy awarded");
    assert!(!gala.yashin.is_empty(), "Yashin Trophy awarded");
    assert!(!gala.gerd_muller.is_empty(), "Gerd Müller Trophy awarded");
    assert!(!gala.johan_cruyff.is_empty(), "Johan Cruyff Trophy awarded");
    assert!(!gala.club_of_year.is_empty(), "Club of the Year awarded");
    assert_eq!(gala.world_xi.len(), 11, "FIFPRO World XI has 11 players");

    // Ballon d'Or winner's profile lists the honour and counts it in awards_won.
    let winner_id = gala.ballon_dor[0].player;
    let prof = view::player_profile(&world, &career, winner_id).expect("winner profile");
    assert!(prof.detail.background.iter().any(|f| f.group == "Honours" && f.label.contains("Ballon d'Or")));
    assert!(prof.awards_won >= 1);

    // Club profile lists Global Club Elo.
    let club_facts = career::chronicle::club_facts(&world, &career, club);
    assert!(club_facts.iter().any(|f| f.group == "Rankings" && f.label == "Global Club Elo"));

    // world_club competition detail uses Global Club Elo Top 16.
    let wc = view::competition_detail(&world, &career, None, Some("world_club")).expect("world_club detail");
    let wc_rows = &wc.table.expect("world_club table").rows;
    assert_eq!(wc_rows.len(), 16);
    assert!(wc_rows[0].club.contains("Elo "));

    // Pages render cleanly: Awards (gala, global, race, monthly), World Hub (club_elo, club_coeff), Analytics.
    let awards_page = pages::view(&world, &career, "awards", &Value::Null).unwrap();
    for key in ["gala", "global", "race", "review", "awards", "team", "monthly", "past"] {
        assert!(awards_page.tabs.iter().any(|t| t.key == key), "missing awards tab {key}");
    }
    let world_page = pages::view(&world, &career, "world", &json!({"tab": "club_elo"})).unwrap();
    assert!(world_page.tabs.iter().any(|t| t.key == "club_elo"));
    assert!(world_page.tabs.iter().any(|t| t.key == "club_coeff"));
    let _analytics_page = pages::view(&world, &career, "analytics", &Value::Null).unwrap();

    // Save round-trip preserves Club Elo and Gala state identically.
    let raw = serde_json::to_string(&career).unwrap();
    let back: career::Career = serde_json::from_str(&raw).unwrap();
    assert_eq!(back.club_elo, career.club_elo);
    assert_eq!(back.extra.awards.global, career.extra.awards.global);
}

#[test]
fn european_cups_expose_club_coefficient_ranking() {
    let pack = Pack::standard();
    let mut world = generate(&pack, 19);
    let club = world.clubs.iter().find(|c| c.tier == 1 && world.competition(c.competition_id).is_some_and(|k| k.playable)).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();

    let cups = view::cups_for(&world, &career, Some("Continental"));
    let euro_cup = cups.iter().find(|c| c.level == 1).expect("Supereuro League present");
    assert!(!euro_cup.ranking.is_empty(), "association ranking present");
    assert!(!euro_cup.club_ranking.is_empty(), "club coefficient ranking present");
    assert!(euro_cup.club_ranking.windows(2).all(|w| w[0].coefficient >= w[1].coefficient));
    assert_eq!(euro_cup.club_ranking[0].pot, Some(1));
}

#[test]
fn club_elo_updates_and_reputation_drifts_like_real_world() {
    let pack = Pack::england();
    let mut world = generate(&pack, 23);
    let top_clubs: Vec<_> = world.clubs.iter().filter(|c| c.tier == 1).take(2).map(|c| c.id).collect();
    let (home, away) = (top_clubs[0], top_clubs[1]);
    let mut career = career::new_career(&mut world, home, Seat::club(true, true)).unwrap();

    let h_before = elo::rating(&world, &career, home);
    let a_before = elo::rating(&world, &career, away);
    let comp_id = world.club(home).unwrap().competition_id;

    // Competitive league win moves winner up and loser down.
    let fx = career::Fixture {
        id: 9001,
        competition_id: comp_id,
        kind: career::FixtureKind::League,
        round: 1,
        round_name: "Matchday 1".into(),
        date: Date::new(2026, 8, 15),
        home,
        away,
        neutral: false,
        knockout: false,
        result: None,
        leg: 0,
        venue: None,
        kickoff: 15 * 60,
        televised: false,
    };
    elo::on_result(&world, &mut career, &fx, 3, 0, None);
    let h_after = elo::rating(&world, &career, home);
    let a_after = elo::rating(&world, &career, away);
    assert!(h_after > h_before, "winner Elo should increase");
    assert!(a_after < a_before, "loser Elo should decrease");
    assert!(((h_after - h_before) + (a_after - a_before)).abs() < 0.25, "domestic Elo exchange should be zero-sum");

    // Friendly match does not affect Elo.
    let friendly = career::Fixture { kind: career::FixtureKind::Friendly, ..fx };
    elo::on_result(&world, &mut career, &friendly, 5, 0, None);
    assert_eq!(elo::rating(&world, &career, home), h_after);

    // Winning a top-flight title as an underdog nudges club reputation upward at season end.
    let underdog = world.clubs.iter().filter(|c| c.tier == 1 && c.reputation < 85).min_by_key(|c| c.reputation).unwrap().id;
    let rep_before = world.club(underdog).unwrap().reputation;
    career.clubs.get_mut(&underdog).unwrap().expected_position = 16;
    let rec = career::SeasonRecord {
        year: career.season.year,
        champions: vec![(world.club(underdog).unwrap().competition_id, underdog)],
        cup_winners: vec![],
        promoted: vec![],
        relegated: vec![],
        user_club: home,
        user_competition: comp_id,
        user_position: 4,
        ledger: Default::default(),
        positions: Default::default(),
    };
    elo::season_end(&mut world, &mut career, &rec);
    assert!(world.club(underdog).unwrap().reputation > rep_before, "underdog league champions should gain reputation");
}

#[test]
fn international_tournament_awards_populate_golden_ball_and_best_xi() {
    let pack = Pack::england();
    let mut world = generate(&pack, 29);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();

    // Pick 11 real players from England + 11 from another nation and synthesize 3 Globe Cup results.
    let eng_squad: Vec<_> = world
        .players
        .iter()
        .filter(|p| p.person.nationality == "ENG")
        .take(11)
        .map(|p| (p.id, p.position))
        .collect();
    assert_eq!(eng_squad.len(), 11);
    let star_id = eng_squad[9].0;
    let ed_key = "globe_cup-2026".to_string();
    career.intl.editions.push(career::intl::Edition {
        key: ed_key.clone(),
        comp: "globe_cup".into(),
        name: "Globe Cup 2026".into(),
        year: 2026,
        winner: Some("ENG".into()),
        runner_up: Some("FRA".into()),
        done: true,
        ..Default::default()
    });
    for m in 0..3u32 {
        let players: Vec<career::calendar::ResultPlayer> = eng_squad
            .iter()
            .enumerate()
            .map(|(idx, &(pid, pos))| {
                let pos_idx = fsw_core::model::Position::ALL.iter().position(|x| *x == pos).unwrap_or(0) as u8;
                let rating10 = if pid == star_id { 88 } else { 72 };
                career::calendar::ResultPlayer(pid, 0, 1, pos_idx, (idx + 1) as u8, 90, rating10)
            })
            .collect();
        career.intl.fixtures.push(career::intl::IntlFixture {
            id: 5000 + m,
            edition: ed_key.clone(),
            stage: if m == 2 { "final".into() } else { "groups".into() },
            label: format!("Match {}", m + 1),
            group: None,
            tie: None,
            date: Date::new(2026, 6, 15 + m as u8 * 5),
            home: "ENG".into(),
            away: "FRA".into(),
            neutral: true,
            venue: "National Stadium".into(),
            knockout: m == 2,
            leg: 0,
            weight: 60,
            result: Some(career::FixtureResult {
                home_goals: 2,
                away_goals: 0,
                extra_time: false,
                penalties: None,
                goals: vec![
                    career::GoalNote { minute: 20, stoppage: 0, team: 0, player: star_id, penalty: false, assist: Some(eng_squad[6].0), own_goal: false },
                    career::GoalNote { minute: 70, stoppage: 0, team: 0, player: star_id, penalty: false, assist: None, own_goal: false },
                ],
                attendance: 80_000,
                away_attendance: 40_000,
                stats: None,
                players,
                events: vec![],
                formations: None,
            }),
        });
    }

    fsw_core::career::extra::gala::on_intl_tournament_finished(&world, &mut career, &ed_key);
    let rec = career.extra.awards.global.tournaments.iter().find(|t| t.key == ed_key).expect("Globe Cup awards recorded");
    assert_eq!(rec.scope, "international");
    let gb = rec.awards.iter().find(|a| a.title == "Golden Ball").and_then(|a| a.winner()).expect("Golden Ball winner");
    assert_eq!(gb.player, Some(star_id));
    let boot = rec.awards.iter().find(|a| a.title == "Golden Boot").and_then(|a| a.winner()).expect("Golden Boot winner");
    assert_eq!(boot.player, Some(star_id));
    assert!(!rec.team.is_empty(), "Team of the Tournament populated");

    let prof = view::player_profile(&world, &career, star_id).expect("star profile");
    assert!(prof.detail.background.iter().any(|f| f.group == "Honours" && f.label.contains("Globe Cup 2026")));
    assert!(prof.awards_won >= 2);
}

#[test]
fn gala_shortlist_ceremony_golden_shoe_and_pages_fast() {
    let pack = Pack::england();
    let mut world = generate(&pack, 77);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    let season_year = career.season.year;
    let comp_id = world.club(club).unwrap().competition_id;

    // Populate a realistic completed top-flight season of player stats across all tier-1 clubs.
    let mut comp_stats = std::collections::BTreeMap::new();
    let top_clubs: Vec<_> = world.clubs.iter().filter(|c| c.competition_id == comp_id).map(|c| c.id).collect();
    let mut positions = std::collections::BTreeMap::new();
    for (rank_i, &cid) in top_clubs.iter().enumerate() {
        positions.insert(cid, (comp_id, (rank_i + 1) as u8));
        let mut squad: Vec<_> = world.squad(cid).collect();
        squad.sort_by(|a, b| b.ability.cmp(&a.ability));
        let mut gave_28 = false;
        for (pi, p) in squad.into_iter().take(14).enumerate() {
            let is_champ = rank_i == 0;
            let goals = match p.position {
                fsw_core::model::Position::ST => {
                    if is_champ && !gave_28 {
                        gave_28 = true;
                        28
                    } else {
                        12u16.saturating_sub(rank_i as u16 / 3)
                    }
                }
                fsw_core::model::Position::LW | fsw_core::model::Position::RW => if is_champ { 14 } else { 6 },
                fsw_core::model::Position::AM | fsw_core::model::Position::CM => if is_champ { 8 } else { 3 },
                _ => 1,
            };
            let assists = if pi <= 5 { 9u16.saturating_sub(rank_i as u16 / 4) } else { 2 };
            let apps = 34u16;
            let rating = if is_champ && pi == 0 { 7.75 } else { 7.25 - (rank_i as f32) * 0.03 - (pi as f32) * 0.02 };
            let cs = if p.position == fsw_core::model::Position::GK { 18u16.saturating_sub(rank_i as u16 / 2) } else { 12 };
            let line = career::StatLine {
                club_id: cid,
                apps,
                starts: apps,
                minutes: u32::from(apps) * 86,
                goals,
                assists,
                rating_sum: rating * f32::from(apps),
                yellow: 3,
                red: 0,
                clean_sheets: cs,
                best: if pi == 0 { 8 } else { 1 },
            };
            comp_stats.insert(p.id, line.clone());
            career.player_history.entry(p.id).or_default().push(career::PastSeason {
                year: season_year,
                club_id: cid,
                apps,
                goals,
                assists,
                average_rating: Some(rating),
                by_competition: vec![career::CompetitionSeason {
                    competition_id: comp_id,
                    apps,
                    starts: apps,
                    minutes: u32::from(apps) * 86,
                    goals,
                    assists,
                    yellow: 3,
                    red: 0,
                    clean_sheets: cs,
                    average_rating: Some(rating),
                }],
                ..Default::default()
            });
        }
    }
    career.season.stats.insert(comp_id, comp_stats);

    let record = career::SeasonRecord {
        year: season_year,
        champions: vec![(comp_id, top_clubs[0])],
        cup_winners: vec![],
        promoted: vec![],
        relegated: vec![],
        user_club: club,
        user_competition: comp_id,
        user_position: 1,
        ledger: Default::default(),
        positions,
    };
    career.history.push(record.clone());

    // 1. Season rollover awards: European Golden Shoe + cycle snapshot.
    career::extra::awards::season_closed(&world, &mut career, &record);
    let shoe = career.extra.awards.global.golden_shoes.last().expect("Golden Shoe recorded");
    assert_eq!(shoe.year, season_year);
    assert_eq!(shoe.entries[0].goals, 28);
    assert!((shoe.entries[0].points - 28.0 * shoe.entries[0].multiplier).abs() < 0.2);
    assert!(career.extra.awards.global.pending_cycle.as_ref().is_some_and(|c| c.season_year == season_year));

    // 2. Early-September 30-man shortlist.
    let sl_date = shortlist_date(season_year + 1);
    career.date = sl_date;
    career::extra::awards::daily(&world, &mut career);
    let sl = career.extra.awards.global.shortlist.as_ref().expect("30-man shortlist announced");
    assert_eq!(sl.year, season_year + 1);
    assert_eq!(sl.nominees.len(), 30);

    // 3. Last-Monday-of-October Ballon d'Or Gala.
    let cer_date = ceremony_date(season_year + 1);
    career.date = cer_date;
    career::extra::awards::daily(&world, &mut career);
    let gala = career.extra.awards.global.galas.last().expect("Ballon d'Or Gala held");
    assert_eq!(gala.year, season_year + 1);
    assert_eq!(gala.ballon_dor.len(), 30);
    assert_eq!(gala.ballon_dor.iter().map(|b| u32::from(b.first_place_votes)).sum::<u32>(), 100);
    assert!(gala.ballon_dor.windows(2).all(|w| w[0].points >= w[1].points));
    assert!(!gala.kopa.is_empty(), "Kopa Trophy awarded");
    assert!(!gala.yashin.is_empty(), "Yashin Trophy awarded");
    assert!(!gala.gerd_muller.is_empty(), "Gerd Müller Trophy awarded");
    assert!(!gala.johan_cruyff.is_empty(), "Johan Cruyff Trophy awarded");
    assert!(!gala.club_of_year.is_empty(), "Club of the Year awarded");
    assert_eq!(gala.world_xi.len(), 11, "FIFPRO World XI has 11 players");

    // 4. Calendar, PlayerProfile, ClubFacts, world_club, Pages, and JSON round-trip.
    let cal = schedule::events(&world, &career, Date::new(season_year + 1, 9, 1), Date::new(season_year + 1, 10, 31));
    assert!(cal.iter().any(|e| e.kind == schedule::EventKind::Award && e.date == sl_date));
    assert!(cal.iter().any(|e| e.kind == schedule::EventKind::Award && e.date == cer_date));

    let winner_id = gala.ballon_dor[0].player;
    let prof = view::player_profile(&world, &career, winner_id).expect("winner profile");
    assert!(prof.detail.background.iter().any(|f| f.group == "Honours" && f.label.contains("Ballon d'Or")));
    assert!(prof.awards_won >= 1);

    let cfacts = career::chronicle::club_facts(&world, &career, club);
    assert!(cfacts.iter().any(|f| f.group == "Rankings" && f.label == "Global Club Elo"));

    let wc = view::competition_detail(&world, &career, None, Some("world_club")).expect("world_club");
    assert_eq!(wc.table.unwrap().rows.len(), 16);

    let awards_page = pages::view(&world, &career, "awards", &Value::Null).unwrap();
    for key in ["gala", "global", "race", "review", "monthly", "past"] {
        assert!(awards_page.tabs.iter().any(|t| t.key == key), "missing awards tab {key}");
    }
    let world_page = pages::view(&world, &career, "world", &json!({"tab": "club_elo"})).unwrap();
    assert!(world_page.tabs.iter().any(|t| t.key == "club_elo"));
    assert!(world_page.tabs.iter().any(|t| t.key == "club_coeff"));
    let _analytics_page = pages::view(&world, &career, "analytics", &Value::Null).unwrap();

    let raw = serde_json::to_string(&career).unwrap();
    let back: career::Career = serde_json::from_str(&raw).unwrap();
    assert_eq!(back.club_elo, career.club_elo);
    assert_eq!(back.extra.awards.global, career.extra.awards.global);
}
