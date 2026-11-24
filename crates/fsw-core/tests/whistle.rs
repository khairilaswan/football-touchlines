//! Full-time actions: the model's verdicts are faked here; the tests check
//! that the game applies them inside the caps when the match is wrapped up,
//! that a broken verdict changes nothing, that actions can be switched off
//! and that the press asks about them.

use fsw_core::career::whistle::{self, Act};
use fsw_core::career::{self, live, Career, Seat, Stop};
use fsw_core::model::World;
use fsw_core::talk::{relations, Who};
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (World, Career, Pack) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.preseason.auto = false;
    (world, c, pack)
}

fn full_time(world: &mut World, c: &mut Career, pack: &Pack) -> live::LiveSession {
    for _ in 0..50 {
        if let Stop::MatchDay { .. } = career::advance(world, c, pack) {
            let (mut s, _) = live::start(world, c).unwrap();
            while !s.finished() {
                s.advance(600.0);
            }
            return s;
        }
    }
    panic!("no match day");
}

fn opponent_manager(world: &World, c: &Career, s: &live::LiveSession) -> fsw_core::model::Id {
    let f = s.fixture(c);
    let opp = if f.home == c.club_id { f.away } else { f.home };
    fsw_core::career::pds::club_manager(world, opp).expect("the other club has a manager").id
}

#[test]
fn refused_handshake_lands_inside_the_caps() {
    let (mut world, mut c, pack) = setup(7101);
    let mut s = full_time(&mut world, &mut c, &pack);
    let mgr = opponent_manager(&world, &c, &s);
    let before_rel = relations::get(&world, &c, Who::Staff(mgr), Who::User);
    let fans_before = c.kickfeed.fan_mood;
    let names = whistle::speakers(&world, &c, &s);
    let p = whistle::prompt(&world, &c, &s, Act::RefuseHandshake, "Not after that.");
    assert!(p.system.contains("refuses to shake"), "the prompt says what he did");
    let raw = r#"{"lines":[{"speaker":"Narrator","text":"He walks straight past."}],
        "changes":{"fan_mood":99,"squad_morale":-50,"board_confidence":-40,
        "opponent_manager":{"respect":-90,"rivalry":90},"referee":{"respect":-20,"trust":-20},
        "fine":400,"headline":"Snub!","fan_post":"Loved that."}}"#;
    let (scene, v) = whistle::parse(raw, &names).unwrap();
    assert!(scene[0].speaker.is_none(), "the narrator is not a person");
    let landed = whistle::record(&world, &c, &mut s, Act::RefuseHandshake, "Not after that.", scene, v.as_ref()).unwrap();
    assert!(!landed.is_empty());
    let d = &s.whistle()[0];
    assert_eq!(d.effects.fans, whistle::FANS());
    assert_eq!(d.effects.squad, -whistle::SQUAD());
    assert_eq!(d.effects.board, -whistle::BOARD());
    assert_eq!(d.effects.rival, (-whistle::RIVAL(), whistle::RIVAL()));
    assert_eq!(d.effects.referee, (0, 0), "a handshake does not touch the referee");
    assert_eq!(d.effects.fine, 0, "no fine for a handshake");
    // Shaking hands after refusing is not on.
    assert!(whistle::check(&s, Act::ShakeHands).is_err());
    assert!(whistle::check(&s, Act::RefuseHandshake).is_err());
    assert!(whistle::check(&s, Act::ThankCrowd).is_ok());

    let played = live::finish(&mut world, &mut c, &pack, s);
    let after_rel = relations::get(&world, &c, Who::Staff(mgr), Who::User);
    assert_eq!(i32::from(after_rel.respect) - i32::from(before_rel.respect), -whistle::RIVAL());
    assert!(after_rel.rivalry > before_rel.rivalry);
    // The same day without the snub, for the fans' mood.
    let (mut world2, mut c2, _) = setup(7101);
    let s2 = full_time(&mut world2, &mut c2, &pack);
    live::finish(&mut world2, &mut c2, &pack, s2);
    let moved = i32::from(c.kickfeed.fan_mood) - i32::from(c2.kickfeed.fan_mood);
    assert!(moved == whistle::FANS() || c.kickfeed.fan_mood == 100, "fans moved {moved} (before {fans_before})");
    assert!(c.news.items.iter().any(|n| n.headline == "Snub!"), "the papers have it");
    assert!(c.talk.memory.of(Who::Staff(mgr)).iter().any(|m| m.line().contains("Refuse")), "he remembers it");
    assert_eq!(c.extra.whistle.recent.len(), 1);
    let q = whistle::press_question(&c, played.fixture.id, "them").expect("the press asks about it");
    assert!(q.0.contains("refused"));
}

#[test]
fn a_broken_verdict_changes_nothing() {
    let (mut world, mut c, pack) = setup(7102);
    let mut s = full_time(&mut world, &mut c, &pack);
    let names = whistle::speakers(&world, &c, &s);
    let raw = r#"{"lines":[{"speaker":"Narrator","text":"The crowd rises."}],"changes":"a lot"}"#;
    let (scene, v) = whistle::parse(raw, &names).unwrap();
    assert!(v.is_none());
    whistle::record(&world, &c, &mut s, Act::ThankCrowd, "", scene, v.as_ref()).unwrap();
    assert_eq!(s.whistle()[0].effects, Default::default());
    // No lines at all: not an answer (the rules decide).
    assert!(whistle::parse(r#"{"changes":{}}"#, &names).is_none());
}

#[test]
fn caps_hold_across_the_whole_whistle_and_keys_follow_the_action() {
    let (mut world, mut c, pack) = setup(7103);
    let mut s = full_time(&mut world, &mut c, &pack);
    let names = whistle::speakers(&world, &c, &s);
    let raw = r#"{"lines":[{"speaker":"Narrator","text":"Noise."}],"changes":{"fan_mood":30,"fine":999,"referee":{"respect":-99,"trust":-99}}}"#;
    let mut total = 0;
    for act in [Act::ThankCrowd, Act::CelebrateFans, Act::ComplainOfficials] {
        let (scene, v) = whistle::parse(raw, &names).unwrap();
        whistle::record(&world, &c, &mut s, act, "", scene, v.as_ref()).unwrap();
        total += s.whistle().last().unwrap().effects.fans;
    }
    assert!(total <= whistle::FANS_TOTAL(), "fans moved {total} over the whole whistle");
    let thank = &s.whistle()[0].effects;
    assert_eq!(thank.fine, 0, "thanking the crowd brings no fine");
    assert_eq!(thank.referee, (0, 0));
    let complain = s.whistle()[2].effects.clone();
    if !matches!(s.fixture(&c).kind, career::FixtureKind::Friendly) {
        assert_eq!(complain.fine, i64::from(whistle::FINE()) * 1000);
    }
    if s.conditions().referee.is_some() {
        assert_eq!(complain.referee, (-whistle::REFEREE(), -whistle::REFEREE()));
    }
    // After the tunnel, nothing else.
    whistle::record(&world, &c, &mut s, Act::StraightToTunnel, "", vec![], None).unwrap();
    assert!(whistle::check(&s, Act::ShakeHands).is_err());
    live::finish(&mut world, &mut c, &pack, s);
    assert!(c.inbox.iter().any(|m| m.subject.contains("Charge")) || complain.fine == 0);
}

#[test]
fn actions_can_be_switched_off_and_the_rules_work_without_ai() {
    let (mut world, mut c, pack) = setup(7104);
    let mut s = full_time(&mut world, &mut c, &pack);
    assert!(!whistle::offers(&s).iter().any(|o| o.act == Act::ShakeHands), "shake hands is removed from At the whistle");
    assert!(whistle::offers(&s).iter().any(|o| o.act == Act::ThankOfficials));
    fsw_core::tuning::set("whistle.on.6", 0.0).unwrap();
    let off = whistle::offers(&s);
    let blocked = whistle::check(&s, Act::ThankOfficials);
    fsw_core::tuning::set("whistle.on.6", 1.0).unwrap();
    assert!(!off.iter().any(|o| o.act == Act::ThankOfficials), "switched off: not offered");
    assert!(blocked.is_err());
    // The game's own rules, as with AI off.
    let (scene, v) = whistle::classic(&world, &c, &s, Act::ThankCrowd);
    assert!(!scene.is_empty());
    whistle::record(&world, &c, &mut s, Act::ThankCrowd, "", scene, Some(&v)).unwrap();
    assert!(s.whistle()[0].effects.fans >= 0);
    let (scene, v) = whistle::classic(&world, &c, &s, Act::ComplainOfficials);
    whistle::record(&world, &c, &mut s, Act::ComplainOfficials, "", scene, Some(&v)).unwrap();
    assert!(whistle::check(&s, Act::ThankOfficials).is_err(), "no thanks after a complaint");
}
