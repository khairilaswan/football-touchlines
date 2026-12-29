//! Regression tests for Live Match Talk & Commentary QA fixes:
//! - P0: Playback-frame-accurate snapshot_at / prepare_at / bench / colour_prompt never spoil future pre-simulated goals
//! - P0: sideline::resolve accepts replies prepared at an earlier playback frame without false staleness rejection
//! - P2: colour_prompt enforces neutral third-person broadcaster POV
//! - P3: One-to-one shouts with 0 mood delta return singular "<Player> listens." instead of plural team copy

use fsw_core::career::colour::{self, Moment};
use fsw_core::career::match_ai::{self, TalkVerdict};
use fsw_core::career::sideline::{self, Listener};
use fsw_core::career::teamtalk::Phase;
use fsw_core::career::{self, bench, live, Seat, Stop};
use fsw_core::matchsim::engine::Shout;
use fsw_core::matchsim::EventKind;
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
fn playback_frame_queries_do_not_spoil_pre_simulated_future_goals() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2033);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    to_match_day(&mut world, &mut c, &pack);

    let (mut session, start) = live::start(&world, &c).unwrap();
    // Advance in 35s lookahead chunks until at least one goal is scored.
    let mut goal_frame = None;
    for _ in 0..160 {
        let chunk = session.advance(35.0);
        if let Some(g) = session.events().iter().find(|e| matches!(e.kind, EventKind::Goal { .. })) {
            goal_frame = Some(g.frame);
            break;
        }
        if chunk.finished {
            break;
        }
    }
    let goal_frame = goal_frame.expect("expected at least one goal in match");
    let before = goal_frame.saturating_sub(5);

    // Engine frontier already knows the goal.
    let frontier = session.snapshot();
    assert!(frontier.score[0] + frontier.score[1] >= 1);

    // Playback snapshot at `before` must still be 0-0 with zero leaked goals.
    let view = session.snapshot_at(Some(before));
    assert_eq!(view.score, [0, 0], "playback snapshot before goal must remain 0-0");
    assert!(view.players.iter().all(|p| p.goals == 0), "no future goalscorer should appear before the goal frame");

    // Dugout staff via sideline::prepare_at must report 0–0 and still resolve cleanly against the frontier.
    let staff_id = world.club_staff(c.club_id).next().expect("club has staff").id;
    let draft = sideline::prepare_at(&world, &c, &session, Listener::Staff(staff_id), "Any tactical thoughts?", Some(before)).unwrap();
    assert!(draft.system.contains("0–0"), "sideline prompt must reflect 0-0 playback score: {}", draft.system);
    assert!(!draft.system.contains("1–0") && !draft.system.contains("0–1"), "sideline prompt must not leak future goal: {}", draft.system);
    let ex = sideline::resolve(&world, &c, &mut session, draft, None).expect("resolve must not falsely reject paused highlight playback");
    assert_eq!(ex.minute, view.minute);

    // Bench read_game_at must also see 0-0.
    let facts = bench::read_game_at(&world, &c, &session, staff_id, bench::Topic::General, Some(before));
    assert!(
        facts.iter().all(|f| !f.contains("up with") && !f.contains("down with")),
        "read_game_at leaked future lead: {facts:?}"
    );

    // Colour commentary prompt must respect at_frame AND enforce neutral third-person POV.
    let (cp, _) = colour::colour_prompt(
        &world,
        &c,
        &session,
        &Moment {
            kind: "red".into(),
            minute: format!("{}'", view.minute),
            text: "RED CARD!".into(),
            recent: vec![],
            at_frame: Some(before),
        },
    );
    assert!(cp.system.contains("Score 0-0"), "colour_prompt must use playback score 0-0: {}", cp.system);
    assert!(cp.system.contains("third person"), "colour_prompt must enforce neutral third-person POV");
    let _ = start;
}

#[test]
fn single_player_shout_with_zero_delta_uses_singular_caption() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2034);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    to_match_day(&mut world, &mut c, &pack);

    let (mut session, start) = live::start(&world, &c).unwrap();
    let side = usize::from(start.side);
    let starter = start.snapshot.players.iter().find(|p| usize::from(p.team) == side && p.on_pitch).unwrap().id;

    let verdict = TalkVerdict {
        tone: Some(Shout::Encourage),
        team_mood: 0.0,
        fire: 0.0,
        focus: 0.0,
        players: vec![],
        orders: vec![],
    };
    let landed = match_ai::apply_talk(&world, &c, &mut session, Phase::InPlay, Some(starter), &verdict).unwrap();
    assert!(!landed.line.contains("The players"), "single-player shout must not render plural caption: {}", landed.line);
    assert!(landed.line.ends_with("listens."), "expected singular '<Surname> listens.', got: {}", landed.line);
}
