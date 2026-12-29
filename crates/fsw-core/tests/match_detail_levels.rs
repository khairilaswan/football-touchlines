//! Integration tests for Football Manager–style Match Detail Levels:
//! - Full-engine simulation of AI matches in covered divisions/knockouts
//! - Compact TrackedMatch telemetry feeding Competition Analysis & Role Stats
//! - Parallel live::start consistency with play_day
//! - Speed & Detail Level page actions and overrides

use fsw_core::career::extra::speed_page;
use fsw_core::career::speed::{self, EngineScope, MatchDetailPreset};
use fsw_core::career::statlab::hub::competition_analysis;
use fsw_core::career::{self, FixtureKind, Seat, Stop};
use fsw_core::model::CompetitionKind;
use fsw_core::pack::Pack;
use fsw_core::worldgen::generate;
use serde_json::json;

#[test]
fn division_detail_runs_ai_matches_on_full_engine_and_feeds_competition_analysis() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let user_comp = world.club(club).unwrap().competition_id;
    let tier2_comp = world
        .competitions
        .iter()
        .find(|c| c.kind == CompetitionKind::League && c.tier == Some(2))
        .unwrap()
        .id;

    let mut career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    speed::set_preset(&mut career, MatchDetailPreset::DivisionAndKeyTies);

    // Advance until the first league matchday of the user's club.
    let mut played_league_day = false;
    for _ in 0..45 {
        let is_league_today = career.season.fixtures.iter().any(|f| {
            f.date == career.date && f.result.is_none() && f.kind == FixtureKind::League && (f.home == club || f.away == club)
        });
        match career::advance_day(&mut world, &mut career, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut career, &pack, false).unwrap();
                if is_league_today {
                    played_league_day = true;
                    break;
                }
            }
            Stop::Sacked => break,
            _ => {}
        }
    }
    assert!(played_league_day, "expected to reach and play opening league matchday");

    // Other matches in the user's division should be tracked with full-engine telemetry.
    let ai_div_fixtures: Vec<u32> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.competition_id == user_comp && f.kind == FixtureKind::League && f.result.is_some() && f.home != club && f.away != club)
        .map(|f| f.id)
        .collect();
    assert!(!ai_div_fixtures.is_empty(), "expected other division fixtures to have been played");
    for fid in &ai_div_fixtures {
        let tm = career.season.tracked.get(fid).expect("AI division fixture should have full-engine TrackedMatch telemetry");
        assert!(tm.players.len() >= 22, "expected at least 22 players tracked in full-engine match {fid}");
        assert!(tm.players.iter().any(|p| p.passes > 0 && p.distance_m > 0), "expected real full-engine movement and passing telemetry");
    }

    // Tier 2 league matches should stay on quick sim (no TrackedMatch entries).
    let tier2_played: Vec<u32> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.competition_id == tier2_comp && f.kind == FixtureKind::League && f.result.is_some())
        .map(|f| f.id)
        .collect();
    assert!(!tier2_played.is_empty(), "expected tier 2 league fixtures on opening weekend");
    for fid in &tier2_played {
        assert!(!career.season.tracked.contains_key(fid), "tier 2 quick-sim fixture {fid} should not be in tracked map");
    }

    // Competition Analysis should report tracked_matches >= 1 for AI-club players in user_comp!
    let view = competition_analysis::build(&world, &career, Some(&format!("comp:{user_comp}")), Some("players")).unwrap();
    let ai_tracked_players = view.players.iter().filter(|p| !p.is_user_club && p.tracked_matches > 0).count();
    assert!(
        ai_tracked_players >= 100,
        "expected Competition Analysis to report full-engine tracked_matches for AI players in user's division, found {ai_tracked_players}"
    );
}

#[test]
fn live_start_respects_match_detail_level_and_tracks_division_matches() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let user_comp = world.club(club).unwrap().competition_id;
    let mut career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    speed::set_preset(&mut career, MatchDetailPreset::DivisionAndKeyTies);

    // Advance to the user's opening league matchday without playing it yet.
    for _ in 0..45 {
        let is_league_today = career.season.fixtures.iter().any(|f| {
            f.date == career.date && f.result.is_none() && f.kind == FixtureKind::League && (f.home == club || f.away == club)
        });
        match career::advance_day(&mut world, &mut career, &pack) {
            Stop::MatchDay { .. } if is_league_today => break,
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut career, &pack, false).unwrap();
            }
            _ => {}
        }
    }

    // Clone state before playing to compare `live::start` + `live::finish` against `play_match` (`play_day`).
    let mut world_day = world.clone();
    let mut career_day = career.clone();
    career::play_match(&mut world_day, &mut career_day, &pack, false).unwrap();

    // Start and immediately finish a live matchday.
    let (session, start) = career::live::start(&world, &career).unwrap();
    assert!(!start.others.is_empty(), "expected other matches on the live ticker");
    career::live::finish(&mut world, &mut career, &pack, session);

    let ai_div_fixtures: Vec<u32> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.competition_id == user_comp && f.kind == FixtureKind::League && f.result.is_some() && f.home != club && f.away != club)
        .map(|f| f.id)
        .collect();
    assert!(!ai_div_fixtures.is_empty());
    for fid in &ai_div_fixtures {
        let tm_live = career
            .season
            .tracked
            .get(fid)
            .expect("live::start + finish should run division fixture on full 2D engine");
        let tm_day = career_day
            .season
            .tracked
            .get(fid)
            .expect("play_day should run division fixture on full 2D engine");
        assert_eq!(tm_live, tm_day, "live::start and play_day must produce identical AI full-engine telemetry for fixture {fid}");
    }
}

#[test]
fn speed_page_presets_and_per_competition_overrides_work() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let tier2_comp = world
        .competitions
        .iter()
        .find(|c| c.kind == CompetitionKind::League && c.tier == Some(2))
        .unwrap()
        .id;
    let mut career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();

    // Switch preset via page action.
    let msg = speed_page::run(&mut world, &mut career, "preset", &json!({ "preset": "division_and_key_ties" })).unwrap();
    assert!(msg.contains("Your division + key ties"));
    assert_eq!(career.speed.match_detail, MatchDetailPreset::DivisionAndKeyTies);

    // Override a specific competition.
    speed_page::run(&mut world, &mut career, "comp_detail", &json!({ "comp": tier2_comp, "scope": "all" })).unwrap();
    assert_eq!(speed::comp_scope(&world, &career, tier2_comp), EngineScope::All);

    // Override international detail.
    speed_page::run(&mut world, &mut career, "intl_detail", &json!({ "scope": "finals" })).unwrap();
    assert_eq!(speed::intl_scope(&career), EngineScope::Finals);

    // Toggle holiday quick-sim fallback.
    speed_page::run(
        &mut world,
        &mut career,
        "settings",
        &json!({ "detail": "full", "fast": "on", "holiday_quick": "on" }),
    )
    .unwrap();
    assert!(career.speed.holiday_quick);

    // Page renders all three tabs cleanly (Speed, Detail Level, Archive).
    let page = speed_page::page(&world, &career, &json!({}));
    assert_eq!(page.tabs.len(), 3);
    assert_eq!(page.tabs[0].key, "speed");
    assert_eq!(page.tabs[1].key, "detail");
    assert_eq!(page.tabs[2].key, "archive");
    assert!(page.tabs[1].badge > 0);

    // Clear overrides via reset_overrides.
    speed_page::run(&mut world, &mut career, "reset_overrides", &json!({})).unwrap();
    assert!(career.speed.comp_detail.is_empty());
    assert_eq!(career.speed.intl_detail, None);
    assert_eq!(speed::comp_scope(&world, &career, tier2_comp), EngineScope::None);
}
