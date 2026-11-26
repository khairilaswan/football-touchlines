//! Opta-style Competition Analysis ("STATS") integration tests:
//! verifies Players, Clubs and Nations across domestic leagues, cups,
//! all-club scope, and international competitions with strict statistical
//! invariants and clean JSON serialization.

use fsw_core::career::statlab::hub::competition_analysis;
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::World;
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    career::intl::setup(&mut world, &mut c, &pack);
    (pack, world, c)
}

fn run_days(world: &mut World, c: &mut Career, pack: &Pack, days: i64) {
    let until = c.date.add_days(days);
    for _ in 0..3000 {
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

fn assert_player_invariants(p: &competition_analysis::PlayerStatRow) {
    assert!(p.apps > 0 && p.minutes > 0, "player {} must have apps & minutes", p.name);
    assert_eq!(p.np_goals + p.pen_goals, p.goals, "player {} goal split", p.name);
    assert!(p.shots >= p.shots_on_target, "player {} shots >= sot", p.name);
    assert!(p.shots_on_target >= p.goals, "player {} sot >= goals", p.name);
    assert!(p.shots >= p.np_shots, "player {} shots >= np_shots", p.name);
    assert!(p.xg.is_finite() && p.np_xg.is_finite() && p.xg >= p.np_xg - 0.02, "player {} xg invariants", p.name);
    assert!(p.passes >= p.passes_completed, "player {} passes >= completed", p.name);
    assert!(p.tackles_attempted >= p.tackles, "player {} tackles_att >= tackles", p.name);
    assert!(p.dribbles_attempted >= p.dribbles, "player {} drib_att >= drib", p.name);
    assert!(p.touches >= p.touches_in_box as u32, "player {} touches >= box touches", p.name);
    assert!(p.xa.is_finite() && p.xg_faced.is_finite() && p.avg_rating.is_finite());
    assert_eq!(p.saves + p.goals_conceded, p.shots_faced, "player {} GK saves+gc == shots_faced", p.name);
}

fn assert_team_invariants(t: &competition_analysis::TeamStatRow) {
    assert!(t.played > 0, "team {} must have played > 0", t.name);
    assert_eq!(t.np_goals + t.pen_goals, t.goals, "team {} goal split", t.name);
    assert!(t.shots >= t.shots_on_target, "team {} shots >= sot", t.name);
    assert!(t.passes >= t.passes_completed, "team {} passes >= completed", t.name);
    assert!(t.tackles_attempted >= t.tackles, "team {} tackles_att >= tackles", t.name);
    assert!(t.dribbles_attempted >= t.dribbles, "team {} drib_att >= drib", t.name);
    assert!(t.xg.is_finite() && t.np_xg.is_finite() && t.xga.is_finite() && t.xa.is_finite() && t.xg_faced.is_finite());
    assert_eq!(t.saves + u32::from(t.goals_against), t.shots_faced, "team {} saves+ga == shots_faced", t.name);
}

#[test]
fn competition_analysis_players_clubs_and_nations() {
    let (pack, mut world, mut c) = setup(73);
    // Advance ~130 days so domestic league, cups, and at least one international window have played.
    run_days(&mut world, &mut c, &pack, 130);

    // 1. Default view (user's domestic top-flight league), full entity fetch.
    let league_view = competition_analysis::build(&world, &c, None, None).unwrap();
    assert!(league_view.selected_key.starts_with("comp:"));
    assert!(!league_view.is_international);
    assert_eq!(league_view.clubs_mode, "club_teams");
    assert_eq!(league_view.nations_mode, "nationality_breakdown");
    assert!(league_view.matches_played >= 20, "expected >= 20 league matches, got {}", league_view.matches_played);
    assert!(league_view.competitions.iter().any(|co| co.key == "all_club"));
    assert!(league_view.competitions.iter().any(|co| co.key == "all_intl"));
    assert!(league_view.competitions.iter().any(|co| co.group == "domestic_league"));
    assert!(league_view.competitions.iter().any(|co| co.group == "domestic_cup"));

    // Players, Clubs, and Nations (nationality breakdown) are all populated and valid.
    assert!(league_view.players.len() >= 100, "expected >= 100 league players, got {}", league_view.players.len());
    assert!(league_view.clubs.len() >= 10, "expected >= 10 league clubs, got {}", league_view.clubs.len());
    assert!(!league_view.nations.is_empty(), "expected nationality breakdown rows");
    assert!(league_view.players.iter().any(|p| p.tracked_matches > 0), "expected tracked matches for user club");
    assert!(league_view.players.iter().any(|p| p.position == "GK" && p.shots_faced > 0), "expected GK stats");

    for p in &league_view.players {
        assert_player_invariants(p);
    }
    for cl in &league_view.clubs {
        assert_team_invariants(cl);
    }
    for nat in &league_view.nations {
        assert!(nat.players_count > 0 && nat.minutes > 0);
        assert_eq!(nat.np_goals + nat.pen_goals, nat.goals);
    }

    // 2. Entity-filtered requests only return the requested slice.
    let only_clubs = competition_analysis::build(&world, &c, Some(&league_view.selected_key), Some("clubs")).unwrap();
    assert!(only_clubs.players.is_empty());
    assert!(!only_clubs.clubs.is_empty());
    assert!(only_clubs.nations.is_empty());

    // 3. All Club Competitions scope aggregates cleanly.
    let all_club = competition_analysis::build(&world, &c, Some("all_club"), Some("clubs")).unwrap();
    assert_eq!(all_club.selected_key, "all_club");
    assert!(all_club.matches_played >= league_view.matches_played);
    assert!(all_club.clubs.len() >= league_view.clubs.len());

    // 4. International competitions: National Teams, Players, and Club Representation.
    let intl_view = competition_analysis::build(&world, &c, Some("all_intl"), None).unwrap();
    assert_eq!(intl_view.selected_key, "all_intl");
    assert!(intl_view.is_international);
    assert_eq!(intl_view.nations_mode, "national_teams");
    assert_eq!(intl_view.clubs_mode, "club_representation");
    assert!(intl_view.matches_played > 0, "expected played international fixtures after 130 days");
    assert!(!intl_view.nations.is_empty(), "expected national team rows");
    assert!(!intl_view.players.is_empty(), "expected international player rows");
    assert!(!intl_view.clubs.is_empty(), "expected club representation rows");

    for n in &intl_view.nations {
        assert_team_invariants(n);
    }
    for p in &intl_view.players {
        assert_player_invariants(p);
    }

    // 5. Full JSON serialization round-trip check.
    serde_json::to_string(&league_view).unwrap();
    serde_json::to_string(&intl_view).unwrap();
}
