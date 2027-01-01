//! A live match day gives the same results as playing the match in one go,
//! and the manager's changes during the match count.

use fsw_core::career::{self, live, Seat, Stop};
use fsw_core::matchsim::engine::{MatchCommand, Shout};
use fsw_core::{generate, Pack};

fn to_match_day(world: &mut fsw_core::model::World, c: &mut career::Career, pack: &Pack) {
    for _ in 0..50 {
        if let Stop::MatchDay { .. } = career::advance(world, c, pack) {
            return;
        }
    }
    panic!("no match day");
}

#[test]
fn live_match_day_matches_play_match() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut a = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    // Straight to the first league match day, with other scores to follow.
    a.extra.preseason.auto = false;
    let mut wa = world.clone();
    let mut b = a.clone();
    to_match_day(&mut wa, &mut a, &pack);
    to_match_day(&mut world, &mut b, &pack);

    let whole = career::play_match(&mut wa, &mut a, &pack, true).unwrap();
    // Mirror the app's match_start preparation. play_match always delegates
    // the touchline, so compare the same management decisions on both paths.
    career::pds::settle(&world, &mut b);
    career::duties::matchday::before_kickoff(&mut world, &mut b);
    let (mut session, start) = live::start(&world, &b).unwrap();
    assert!(start.controls);
    session.command(MatchCommand::Delegate { on: true }).unwrap();
    let visuals = start.visuals.as_ref().unwrap();
    let facts = visuals.matchday.as_ref().expect("kickoff atmosphere");
    assert_eq!(facts.kind, career::FixtureKind::League);
    assert_eq!(facts.carried, [0, 0]);
    assert_eq!(facts.reputation, [start.home.club_id, start.away.club_id].map(|id| world.club(id).unwrap().reputation));
    let mut older = serde_json::to_value(visuals).unwrap();
    older.as_object_mut().unwrap().remove("matchday");
    assert!(serde_json::from_value::<career::MatchVisuals>(older).unwrap().matchday.is_none());
    assert!(!start.others.is_empty(), "other scores today");
    let mut steps = 0;
    loop {
        let chunk = session.advance(45.0);
        steps += 1;
        if chunk.finished {
            break;
        }
    }
    assert!(steps > 100);
    let played = live::finish(&mut world, &mut b, &pack, session);
    assert_eq!(played.visuals.as_ref().unwrap().matchday.as_ref(), Some(facts));
    assert_eq!(whole.visuals.as_ref().unwrap().matchday.as_ref(), Some(facts));
    assert_eq!(played.outcome.events, whole.outcome.events);
    assert_eq!(played.outcome.players, whole.outcome.players);
    // Every other fixture today is settled, and identically.
    assert_eq!(a.date, b.date);
    let results = |c: &career::Career| c.season.fixtures.iter().map(|f| f.result.clone()).collect::<Vec<_>>();
    assert_eq!(results(&a), results(&b));
    assert_eq!(a.players, b.players);
}

#[test]
fn manager_changes_count_and_owners_only_watch() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2027);
    let club = world.clubs.iter().find(|c| c.tier == 3).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    to_match_day(&mut world, &mut c, &pack);
    let (mut session, start) = live::start(&world, &c).unwrap();
    let side = usize::from(start.side);
    let sheet = if side == 0 { &start.home } else { &start.away };
    session.advance(60.0 * 50.0);
    let off = sheet.starters[10].id;
    let on = sheet.bench.iter().find(|p| p.natural_position != fsw_core::model::Position::GK).unwrap().id;
    let (_, snap) = session.command(MatchCommand::Substitute { off, on }).unwrap();
    assert!(snap.players.iter().any(|p| p.id == on && p.on_pitch));
    let (line, _) = session.command(MatchCommand::Shout { shout: Shout::FireUp, team_talk: false }).unwrap();
    assert!(!line.is_empty());
    let played = live::finish(&mut world, &mut c, &pack, session);
    assert!(played.outcome.players.iter().any(|p| p.id == on && p.minutes > 0));

    // An owner who is not the manager can watch but not change anything.
    let mut world = generate(&pack, 2027);
    let mut owner = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    to_match_day(&mut world, &mut owner, &pack);
    let (mut session, start) = live::start(&world, &owner).unwrap();
    assert!(!start.controls);
    assert!(session.command(MatchCommand::Shout { shout: Shout::Praise, team_talk: false }).is_err());
}

#[test]
fn team_talks_before_and_after_the_match() {
    use fsw_core::career::teamtalk::{self, Phase};
    let pack = Pack::england();
    let mut world = generate(&pack, 2028);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    to_match_day(&mut world, &mut c, &pack);
    let (mut w2, mut c2) = (world.clone(), c.clone());
    let (mut session, _) = live::start(&world, &c).unwrap();
    // Before kick-off: a team talk works through the match rules and is shown on the pitch.
    let (line, snap) = session.command(MatchCommand::Shout { shout: teamtalk::read_tone("Go out and enjoy it, I believe in you"), team_talk: true }).unwrap();
    assert!(!line.is_empty());
    assert_eq!(snap.shouts.len(), 1);
    let prompt = teamtalk::build_prompt(&world, &c, &session, Phase::PreMatch, None, Shout::Encourage, "Go out and enjoy it", &line, &[], &Default::default());
    assert!(prompt.system.contains("dressing room"));
    // After the match only: one talk to the team, and it moves moods once the match is wrapped up.
    assert!(session.post_talk(Shout::Praise, None).is_err(), "not before the end");
    while !session.advance(600.0).finished {}
    let side = session.side();
    let snap = session.snapshot();
    let diff = i32::from(snap.score[side]) - i32::from(snap.score[1 - side]);
    let someone = snap.players.iter().find(|p| usize::from(p.team) == side && p.minutes > 0).unwrap().id;
    session.post_talk(Shout::Praise, None).unwrap();
    assert!(session.post_talk(Shout::Praise, None).is_err(), "one team talk");
    live::finish(&mut world, &mut c, &pack, session);
    // The same match with the same pre-match talk but nothing said afterwards.
    let (mut twin, _) = live::start(&w2, &c2).unwrap();
    twin.command(MatchCommand::Shout { shout: teamtalk::read_tone("Go out and enjoy it, I believe in you"), team_talk: true }).unwrap();
    while !twin.advance(600.0).finished {}
    live::finish(&mut w2, &mut c2, &pack, twin);
    let expected = teamtalk::after_match(Shout::Praise, diff, 6.8, false).0;
    let (with, without) = (i32::from(c.talk.mood(someone)), i32::from(c2.talk.mood(someone)));
    assert_eq!(with - without, expected, "{without} -> {with}");
}

#[test]
fn touchline_talk_commentary_notes_and_colour() {
    use fsw_core::career::{
        colour,
        teamtalk::{self, Phase},
    };
    use fsw_core::matchsim::engine::NoteKind;
    let pack = Pack::england();
    let mut world = generate(&pack, 2031);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    to_match_day(&mut world, &mut c, &pack);
    let (mut session, _) = live::start(&world, &c).unwrap();
    let mut notes = Vec::new();
    for _ in 0..40 {
        notes.extend(session.advance(60.0).notes);
    }
    // During play: the words land through the shout rules and someone answers.
    let (line, _) = session.command(MatchCommand::Shout { shout: Shout::Encourage, team_talk: false }).unwrap();
    assert!(!line.is_empty());
    let said = teamtalk::classic_reply(&world, &c, &session, Phase::InPlay, None, Shout::Encourage, true, "Come on, lads!", &Default::default());
    assert!(!said.is_empty() && said.iter().all(|s| s.speaker.is_some() && !s.text.is_empty()));
    let p = teamtalk::build_prompt(&world, &c, &session, Phase::InPlay, None, Shout::Encourage, "Come on, lads!", &line, &[], &Default::default());
    assert!(p.system.contains("touchline") && p.system.contains("Name: words"));
    // Half-time style talk to the squad: several voices, each different.
    let room = teamtalk::classic_reply(&world, &c, &session, Phase::HalfTime, None, Shout::DemandMore, true, "Not good enough", &Default::default());
    assert!(room.len() >= 2, "{room:?}");
    // Colour commentary is grounded in the match so far.
    let m = colour::Moment { kind: "goal".into(), minute: "40'".into(), text: "GOAL!".into(), recent: vec![], at_frame: None };
    let (cp, names) = colour::colour_prompt(&world, &c, &session, &m);
    assert!(cp.system.contains(session.stadium()) && names[0] != names[1]);
    let parsed = colour::parse_colour(&format!("{}: What a moment!\n{}: Defending was poor.", names[0], names[1]), &names);
    assert_eq!(parsed.len(), 2);
    // Play it out, keeping the notes (the first 40 minutes alone can pass
    // without a corner or an offside).
    loop {
        let chunk = session.advance(600.0);
        notes.extend(chunk.notes);
        if chunk.finished {
            break;
        }
    }
    // Offsides now come with a note for the commentary.
    assert!(notes.iter().any(|n| matches!(n.kind, NoteKind::Offside { .. })) || notes.iter().any(|n| matches!(n.kind, NoteKind::Corner { .. })));
}
