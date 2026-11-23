//! Touchline confrontations: the model's verdicts are faked here; the tests
//! check that the game caps them, that cards are the game's own roll (not
//! the model's), that a sending-off takes the manager's voice away, and that
//! fines, bans, the papers and the press follow after the match.

use fsw_core::career::confront::{self, Sanction, Target};
use fsw_core::career::{self, live, Career, FixtureKind, Seat, Stop};
use fsw_core::matchsim::engine::{MatchCommand, Shout};
use fsw_core::model::World;
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (World, Career, Pack) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.preseason.auto = false;
    (world, c, pack)
}

/// The next match day's session, a little way into the first half. With
/// `competitive`, friendlies are played through first.
fn kick_off(world: &mut World, c: &mut Career, pack: &Pack, competitive: bool) -> live::LiveSession {
    for _ in 0..80 {
        if let Stop::MatchDay { .. } = career::advance(world, c, pack) {
            let (mut s, _) = live::start(world, c).unwrap();
            if competitive && s.fixture(c).kind == FixtureKind::Friendly {
                while !s.finished() {
                    s.advance(600.0);
                }
                live::finish(world, c, pack, s);
                continue;
            }
            s.advance(60.0 * 20.0);
            return s;
        }
    }
    panic!("no match day");
}

#[test]
fn verdicts_are_capped_and_cards_are_the_games_roll() {
    let (mut world, mut c, pack) = setup(8101);
    let mut s = kick_off(&mut world, &mut c, &pack, false);
    let names = confront::speakers(&world, &c, &s);
    let p = confront::prompt(&world, &c, &s, Target::TheirManager, "mind", "Enjoy it while it lasts.").unwrap();
    assert!(p.system.contains("mind games"), "the prompt says what he did");
    assert!(p.system.contains("Do NOT decide any warning"), "the model is told the game decides cards");
    let raw = r#"{"lines":[{"speaker":"Narrator","text":"He turns, eyebrows raised."}],"heat":0,
        "changes":{"our_team":{"mood":9,"fire":9,"focus":9},"their_team":{"mood":-9,"fire":-9,"focus":-9},
        "fan_mood":50,"board_confidence":-40,"opponent_manager":{"respect":-90,"rivalry":90},
        "referee":{"respect":-50,"trust":-50},"headline":"Mind games!","fan_post":"Love it","their_fan_post":"Classless"}}"#;
    let (scene, v) = confront::parse(raw, &names).unwrap();
    let out = confront::record(&world, &c, &mut s, Target::TheirManager, "mind", "Enjoy it while it lasts.", scene, v.as_ref()).unwrap();
    let e = &out.clash.effects;
    assert_eq!(e.squad, [confront::SQUAD(); 3]);
    assert_eq!(e.them, [-confront::THEM(); 3]);
    assert_eq!(e.fans, confront::FANS());
    assert!(e.board <= 0 && e.board >= -confront::BOARD() - 1);
    assert_eq!(e.rival, (-confront::RIVAL(), confront::RIVAL()));
    assert_eq!(e.referee.0, 0, "mind games with the manager do not touch the referee's respect");
    // The model's heat of 0 is kept near the approach's own (35).
    assert!(out.clash.heat as i32 >= 35 - confront::HEAT_SPREAD());
    assert!(!out.landed.is_empty());
    // Too soon for another.
    assert!(confront::check(&s, Some(Target::Referee)).is_err(), "cooldown");
    // Within the half, the caps hold over several moments.
    s.advance(60.0 * 4.0);
    let (scene, v) = confront::parse(raw, &names).unwrap();
    let again = confront::record(&world, &c, &mut s, Target::TheirManager, "mind", "", scene, v.as_ref()).unwrap();
    for i in 0..3 {
        assert!(e.squad[i] + again.clash.effects.squad[i] <= confront::HALF());
    }
    assert!(e.fans + again.clash.effects.fans <= confront::FANS_TOTAL());
}

#[test]
fn a_broken_verdict_changes_nothing_but_the_officials_still_judge() {
    let (mut world, mut c, pack) = setup(8102);
    let mut s = kick_off(&mut world, &mut c, &pack, false);
    let names = confront::speakers(&world, &c, &s);
    let raw = r#"{"lines":[{"speaker":"Narrator","text":"The fourth official nods."}],"heat":5,"changes":"lots"}"#;
    let (scene, v) = confront::parse(raw, &names).unwrap();
    assert!(v.is_none());
    let out = confront::record(&world, &c, &mut s, Target::FourthOfficial, "question", "", scene, None).unwrap();
    assert_eq!(out.clash.effects.squad, [0; 3]);
    assert_eq!(out.clash.effects.fans, 0);
    assert_eq!(out.clash.sanction, Sanction::None, "a calm question is safe");
    assert!(confront::parse(r#"{"heat":40}"#, &names).is_none(), "no lines: the rules decide");
    // The classic rules work too.
    s.advance(60.0 * 4.0);
    let (scene, v) = confront::classic(&world, &c, &s, Target::OurFans, "rally", "").unwrap();
    let out = confront::record(&world, &c, &mut s, Target::OurFans, "rally", "", scene, Some(&v)).unwrap();
    assert!(out.clash.effects.squad.iter().sum::<i32>() > 0, "the crowd lifts the players");
    assert_eq!(out.clash.sanction, Sanction::None);
}

#[test]
fn sent_to_the_stands_then_banned_for_the_next_match() {
    let (mut world, mut c, pack) = setup(8103);
    let mut s = kick_off(&mut world, &mut c, &pack, true);
    let names = confront::speakers(&world, &c, &s);
    // Make it certain: every reckless moment is a red.
    fsw_core::tuning::set("confront.risk", 300.0).unwrap();
    fsw_core::tuning::set("confront.red_share", 100.0).unwrap();
    let raw = r#"{"lines":[{"speaker":"Narrator","text":"He is out of his area, finger pointing."}],"heat":100,"changes":{}}"#;
    let mut red = false;
    for _ in 0..6 {
        let (scene, v) = confront::parse(raw, &names).unwrap();
        let out = confront::record(&world, &c, &mut s, Target::Referee, "storm", "That is a disgrace!", scene, v.as_ref()).unwrap();
        if out.clash.sanction == Sanction::Red {
            red = true;
            break;
        }
        s.advance(60.0 * 4.0);
    }
    fsw_core::tuning::set("confront.risk", 100.0).unwrap();
    fsw_core::tuning::set("confront.red_share", 20.0).unwrap();
    assert!(red, "storming onto the pitch got him sent off");
    assert!(s.touch().in_stands());
    assert!(confront::check(&s, Some(Target::FourthOfficial)).is_err(), "nothing more from the stands");
    assert!(confront::voice_blocked(&s, false).is_some());
    let shout = s.command(MatchCommand::Shout { shout: Shout::Encourage, team_talk: false });
    assert!(shout.is_err(), "no shouts from the stands");
    // Subs and tactics still get through.
    assert!(s.command(MatchCommand::Revert).is_ok());
    let view = confront::view(&world, &c, &s);
    assert!(view.sent_off.is_some() && view.blocked.is_some());

    while !s.finished() {
        s.advance(600.0);
    }
    assert!(fsw_core::career::whistle::check(&s, fsw_core::career::whistle::Act::ShakeHands).is_err(), "not on the pitch at the whistle");
    let played = live::finish(&mut world, &mut c, &pack, s);
    let b = &c.extra.touchline;
    assert_eq!(b.bans_left as i32, confront::BAN_RED());
    assert_eq!(b.sent_off, 1);
    assert!(b.fines >= i64::from(confront::FINE_RED()) * 1000, "fined");
    assert!(c.inbox.iter().any(|m| m.subject.contains("Touchline ban")), "the competition office writes");
    assert!(c.news.items.iter().any(|n| n.headline.contains("sent to the stands")), "the papers have it");
    let q = confront::press_question(&c, played.fixture.id, "them").expect("the press asks");
    assert!(q.0.contains("sent to the stands"));
    assert!(confront::record_line(&c).is_some_and(|l| l.contains("ban")));

    // The next competitive match: in the stands from kick-off.
    let s2 = kick_off(&mut world, &mut c, &pack, true);
    assert!(s2.touch().banned, "serving the ban");
    assert!(confront::voice_blocked(&s2, false).is_some());
    let mut s2 = s2;
    while !s2.finished() {
        s2.advance(600.0);
    }
    live::finish(&mut world, &mut c, &pack, s2);
    assert_eq!(c.extra.touchline.bans_left, 0, "ban served");
}

#[test]
fn targets_can_be_switched_off() {
    let (mut world, mut c, pack) = setup(8104);
    let s = kick_off(&mut world, &mut c, &pack, false);
    assert!(confront::view(&world, &c, &s).targets.iter().any(|t| t.target == Target::BallBoys));
    fsw_core::tuning::set("confront.on.8", 0.0).unwrap();
    let off = confront::view(&world, &c, &s);
    let blocked = confront::check(&s, Some(Target::BallBoys));
    fsw_core::tuning::set("confront.on.8", 1.0).unwrap();
    assert!(!off.targets.iter().any(|t| t.target == Target::BallBoys));
    assert!(blocked.is_err());
}
