//! Player Profile Opta-style analysis: enriched match engine spatial events,
//! six pitch maps, six-page percentile radars, compare mode, and match logs
//! across both own-club and rival-club players.

use fsw_core::career::statlab::detail::MatchDetail;
use fsw_core::career::statlab::hub::player_analysis;
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Position, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn run_days(world: &mut World, c: &mut Career, pack: &Pack, days: i64) {
    let until = c.date.add_days(days);
    for _ in 0..2000 {
        if c.date >= until {
            return;
        }
        match career::advance_day(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Sacked => return,
            _ => {}
        }
    }
}

#[test]
fn player_analysis_maps_radars_compare_and_match_log() {
    let (pack, mut world, mut c) = setup(51);
    run_days(&mut world, &mut c, &pack, 100);
    let club = c.club_id;

    // Pick our most-played outfield player (ideally an attacker/midfielder who takes shots & passes).
    let ours = world
        .players
        .iter()
        .filter(|p| p.club_id == Some(club) && p.position != Position::GK)
        .max_by_key(|p| c.players.get(&p.id).map(|s| s.apps).unwrap_or(0))
        .unwrap();

    // Verify enriched spatial detail is recorded by the match engine.
    let detailed: Vec<_> = c.statlab.matches.iter().filter(|m| m.club_id == club).filter_map(|m| m.detail.as_deref()).collect();
    assert!(detailed.len() >= 6, "expected at least 6 analysed matches, got {}", detailed.len());
    assert!(detailed.iter().any(|d| !d.passes.is_empty()), "passes recorded in MatchDetail");
    assert!(detailed.iter().any(|d| !d.touches.is_empty()), "touches recorded in MatchDetail");
    assert!(detailed.iter().any(|d| !d.chances.is_empty()), "chances created recorded in MatchDetail");
    assert!(detailed.iter().any(|d| d.players.iter().any(|p| p.tackles_attempted > 0 && p.poss_won > 0)));

    // Build full player analysis view for our player.
    let view = player_analysis::build(&world, &c, ours.id).unwrap();
    assert_eq!(view.player_id, ours.id);
    assert!(view.analysed_matches >= 3, "only {} analysed matches", view.analysed_matches);
    assert_eq!(view.data_source, "analysed");
    assert!(!view.passes.is_empty(), "pass map events populated");
    assert!(!view.touches.is_empty(), "touch map events populated");
    assert!(!view.heats.is_empty(), "heat map grids populated");
    assert!(!view.positions.is_empty(), "position map averages populated");
    assert!(!view.summary_by_match.is_empty(), "per-match KPI summaries populated");
    assert!(!view.competitions.is_empty(), "competition filters populated");
    assert!(!view.matches.is_empty(), "match filters populated");

    // Six radar pages, 9 metrics each, 3 groups, valid 1..=99 percentiles.
    assert_eq!(view.radar_pages.len(), 6);
    assert_eq!(view.radar_pages[0].id, "overview");
    assert_eq!(view.radar_pages[0].metrics[0].label, "GOALS");
    for page in &view.radar_pages {
        assert_eq!(page.metrics.len(), 9, "page {} should have 9 wedges", page.id);
        for m in &page.metrics {
            assert!((1..=99).contains(&m.percentile), "{} pct {}", m.key, m.percentile);
            assert!(m.group <= 2);
        }
    }

    // Match Log contains played matches (newest first) with detailed SH/SOT/TKL/PASS/FC.
    assert!(view.match_log.len() >= 3);
    assert!(view.match_log.windows(2).all(|w| w[0].date >= w[1].date), "match log sorted newest first");
    let first_played = view.match_log.iter().find(|r| r.played && r.detailed).expect("detailed played row");
    assert!(first_played.passes_att.is_some() && first_played.tackles_att.is_some() && first_played.shots.is_some());
    assert!(first_played.result_text.starts_with("W ") || first_played.result_text.starts_with("D ") || first_played.result_text.starts_with("L "));
    assert!(!first_played.home_code.is_empty() && !first_played.away_code.is_empty());

    // Head-to-head Compare mode with a peer candidate.
    assert!(!view.compare_candidates.is_empty());
    let peer_id = view.compare_candidates[0].id;
    let cmp = player_analysis::radar_compare(&world, &c, ours.id, peer_id).unwrap();
    assert_eq!(cmp.player_id, peer_id);
    assert_eq!(cmp.radar_pages.len(), 6);
    assert!(cmp.radar_pages.iter().all(|pg| pg.metrics.len() == 9));

    // Also verify a goalkeeper gets 6 GK-specific radar pages.
    let gk = world.players.iter().find(|p| p.club_id == Some(club) && p.position == Position::GK).unwrap();
    let gk_view = player_analysis::build(&world, &c, gk.id).unwrap();
    assert_eq!(gk_view.radar_pages.len(), 6);
    assert_eq!(gk_view.radar_pages[0].title, "Goalkeeper Overview");
    assert_eq!(gk_view.radar_pages[0].metrics.len(), 9);

    // Rival club player also builds cleanly with Match Log from season fixtures and 6 radar pages.
    let rival = world
        .players
        .iter()
        .filter(|p| p.club_id.is_some() && p.club_id != Some(club) && p.position == Position::ST)
        .max_by_key(|p| {
            c.season.stats.values().filter_map(|m| m.get(&p.id)).map(|l| l.minutes).sum::<u32>()
        })
        .unwrap();
    let rival_view = player_analysis::build(&world, &c, rival.id).unwrap();
    assert_eq!(rival_view.radar_pages.len(), 6);
    assert!(!rival_view.match_log.is_empty(), "rival player still gets season match log");

    // Ensure full JSON serialization succeeds cleanly.
    serde_json::to_string(&view).unwrap();
    serde_json::to_string(&cmp).unwrap();
    serde_json::to_string(&rival_view).unwrap();

    // Backwards-compatibility check: deserializing an older MatchDetail JSON without new fields.
    let legacy = r#"{"shots":[],"minutes":[],"players":[{"id":1,"us":true,"pos":"ST","minutes":90,"rating":7.4,"goals":1,"assists":0,"touches":28,"passes":14,"passes_completed":11,"tackles":1,"interceptions":0,"shots":3,"xg":0.55,"distance":9800.0,"sprints":14,"avg_in":[0.72,0.5],"avg_out":[0.55,0.5],"yellow":0,"red":false,"condition_after":0.8,"injured":false}],"network":[],"opp_network":[],"actions":[],"set_pieces":[],"teams":[{},{}],"heat":null,"talks":[],"pds":[],"opp_subs":[],"rest_days":null,"tactic":"4-3-3","mentality":50,"opp_mentality":50,"opp_style":null,"opp_manager":null,"clips":null}"#;
    let parsed: MatchDetail = serde_json::from_str(legacy).expect("legacy MatchDetail deserializes cleanly");
    assert!(parsed.chances.is_empty() && parsed.passes.is_empty() && parsed.touches.is_empty());
    assert_eq!(parsed.players[0].shots_on_target, 0);
}
