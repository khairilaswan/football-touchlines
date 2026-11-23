//! Tactics: tactics saved before the roles rework load and keep their
//! meaning; saved tactics, styles and AI clubs use the same rules.

use fsw_core::career::{self, Seat, Stop};
use fsw_core::tactics::*;
use fsw_core::{generate, Pack};

#[test]
fn a_tactic_saved_before_the_rework_loads() {
    let json = include_str!("fixtures/tactic-before-roles-rework.json");
    let t: Tactic = serde_json::from_str(json).expect("old tactic loads");
    assert_eq!(t.formation, "4-3-3");
    let i = &t.instructions;
    assert_eq!(i.patience, Patience::EarlyCrosses);
    assert_eq!(i.shots, Amount::More);
    assert_eq!(i.dribbling, Amount::More);
    assert_eq!(i.support_runs, SupportRuns::OverlapLeft);
    assert_eq!(i.gk_speed, GkSpeed::Quickly);
    assert_eq!(i.cross_engagement, CrossEngagement::Stop);
    assert_eq!(i.line_behaviour, LineBehaviour::StepUp);
    // Old duties become roles: an attacking full-back is a wing-back, a
    // supporting striker drops deep.
    let t = t.validated().unwrap();
    let plans = t.slot_plans();
    assert_eq!(plans[1].role, Role::WingBack);
    assert_eq!(plans[9].role, Role::DeepLyingForward);
    // Saving it again writes no duties.
    let again = serde_json::to_string(&t).unwrap();
    assert!(!again.contains("\"duty\""));
    let back: Tactic = serde_json::from_str(&again).unwrap();
    assert_eq!(back, t);
}

#[test]
fn saved_tactics_styles_and_ai_clubs_play() {
    let pack = Pack::england();
    let mut world = generate(&pack, 21);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    // Every style is a valid tactic.
    for s in styles::styles() {
        let mut t = s.tactic.clone();
        t.auto_select = true;
        career::set_tactic(&mut c, t).unwrap_or_else(|e| panic!("{}: {e}", s.name));
    }
    let gegen = styles::by_name("Gegenpress").unwrap().tactic;
    career::set_tactic(&mut c, gegen.clone()).unwrap();
    career::save_tactic(&mut c, "Press").unwrap();
    let mut park = styles::by_name("Park the bus").unwrap().tactic;
    park.oop_formation = Some("5-3-2".into());
    career::set_tactic(&mut c, park).unwrap();
    career::save_tactic(&mut c, "Hold").unwrap();
    career::load_tactic(&mut c, "Press").unwrap();
    let view = career::view::tactic(&world, &c);
    assert_eq!(view.tactic.instructions, gegen.instructions);
    assert_eq!(view.saved.len(), 2);
    career::delete_tactic(&mut c, "Hold").unwrap();
    assert_eq!(career::view::tactic(&world, &c).saved.len(), 1);
    // A few matches with the user's tactic against AI clubs using theirs.
    let mut played = 0;
    for _ in 0..40 {
        if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
            played += 1;
            if played == 3 {
                break;
            }
        }
    }
    assert_eq!(played, 3);
    // Playing the shape teaches it.
    let view = career::view::tactic(&world, &c);
    assert!(view.familiarity > 0.0);
}
