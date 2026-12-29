//! Regression tests for Pre-Match Team Talk & Team News polish:
//! - LiveSnapshot exposes read-only fire/focus and LivePlayer exposes mood after talks
//! - Asterisk stage directions are stripped while [square bracket] beats stay intact
//! - Pre-match guest_prompt omits "0-0" before kick-off

use fsw_core::career::match_ai;
use fsw_core::career::teamtalk::{self, Phase};
use fsw_core::career::{self, live, Seat, Stop};
use fsw_core::matchsim::engine::{MatchCommand, Shout};
use fsw_core::{generate, Pack};

fn to_match_day(world: &mut fsw_core::model::World, c: &mut career::Career, pack: &Pack) {
    for _ in 0..60 {
        if let Stop::MatchDay { .. } = career::advance(world, c, pack) {
            return;
        }
    }
    panic!("no match day");
}

#[test]
fn asterisk_stage_directions_are_stripped_in_teamtalk_and_match_ai() {
    assert_eq!(
        teamtalk::strip_asterisk_actions("*looks down at his boots, then meets the manager's gaze* I won't drift. I'll find the gap."),
        "I won't drift. I'll find the gap."
    );
    assert_eq!(teamtalk::strip_asterisk_actions("[nods] Ready, boss."), "[nods] Ready, boss.");
    assert_eq!(teamtalk::strip_asterisk_actions("We *must* keep our shape. *claps twice*"), "We must keep our shape.");
    assert_eq!(teamtalk::strip_asterisk_actions("*sighs*"), "");

    let roster = vec![(1, "Cole Palmer".to_string()), (2, "Reece James".to_string())];
    let names = vec!["Cole Palmer".to_string(), "Reece James".to_string()];
    let raw = r#"{"lines":[{"speaker":"Cole Palmer","text":"*looks down at his boots* I won't drift. I'll find the gap."},{"speaker":"Reece James","text":"[nods] Right behind you, boss."}],"tone":"focus","changes":{"focus":4}}"#;
    let (said, _) = match_ai::parse_talk(raw, &names, &roster, None).unwrap();
    assert_eq!(said.len(), 2);
    assert_eq!(said[0].text, "I won't drift. I'll find the gap.");
    assert_eq!(said[1].text, "[nods] Right behind you, boss.");

    let parsed_plain = teamtalk::parse_reply("Cole Palmer: *taps his shin pads* Ready to go.\nReece James: [claps] Let's have it.", &names);
    assert_eq!(parsed_plain[0].text, "Ready to go.");
    assert_eq!(parsed_plain[1].text, "[claps] Let's have it.");
}

#[test]
fn prematch_talk_updates_snapshot_focus_and_player_mood_and_guest_prompt_omits_score() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2031);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    to_match_day(&mut world, &mut c, &pack);

    let (mut session, start) = live::start(&world, &c).unwrap();
    let side = usize::from(start.side);
    let starter_id = start.snapshot.players.iter().find(|p| usize::from(p.team) == side && p.on_pitch).unwrap().id;

    // Before talk: zero mood/fire/focus telemetry.
    assert_eq!(start.snapshot.focus[side], 0.0);
    assert_eq!(start.snapshot.fire[side], 0.0);
    assert_eq!(start.snapshot.players.iter().find(|p| p.id == starter_id).unwrap().mood, 0.0);

    // Apply an AI-led pre-match Focused verdict + individual lift.
    let (_, snap) = session
        .command(MatchCommand::Verdict {
            tone: Shout::Focus,
            team_talk: true,
            mood: 0.25,
            fire: 0.0,
            focus: 0.4,
            players: vec![(starter_id, 0.35)],
        })
        .unwrap();
    assert!(snap.mood[side] > 0.1, "team mood should rise");
    assert!(snap.focus[side] > 0.2, "team focus should rise");
    assert!(snap.players.iter().find(|p| p.id == starter_id).unwrap().mood > 0.15, "individual mood should rise");

    // Pre-match guest prompts should not print "the score is 0-0".
    let guests = teamtalk::guest_options(&world, &c, &session);
    assert!(!guests.is_empty());
    let g = teamtalk::guest(&world, &c, &session, Phase::PreMatch, guests[0].who).unwrap();
    let p_classic = teamtalk::guest_prompt(&world, &c, &session, Phase::PreMatch, &g);
    let (p_ai, _) = match_ai::guest_prompt(&world, &c, &session, Phase::PreMatch, &g);
    assert!(!p_classic.system.contains("0-0"), "pre-match classic guest prompt must not say 0-0");
    assert!(!p_ai.system.contains("0-0"), "pre-match AI guest prompt must not say 0-0");
    assert!(p_ai.system.contains("never use *asterisks*"));
}
