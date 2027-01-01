//! Talking to the bench during a match (staff advice, substitutes warming
//! up and a word before going on) and the team-talk extras: patience,
//! players named with @, and someone else speaking to the team.

use fsw_core::career::teamtalk::{self as tt, Listening, Phase};
use fsw_core::career::{self, bench, live, Seat, Stop};
use fsw_core::matchsim::engine::{MatchCommand, Shout};
use fsw_core::talk::Who;
use fsw_core::{generate, Pack};

fn to_match_day(world: &mut fsw_core::model::World, c: &mut career::Career, pack: &Pack) {
    for _ in 0..50 {
        if let Stop::MatchDay { .. } = career::advance(world, c, pack) {
            return;
        }
    }
    panic!("no match day");
}

fn setup(seed: u64) -> (fsw_core::model::World, career::Career, Pack) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.preseason.auto = false;
    to_match_day(&mut world, &mut c, &pack);
    (world, c, pack)
}

#[test]
fn bench_staff_read_the_game_and_subs_get_ready() {
    let (world, c, _) = setup(4401);
    let (mut session, start) = live::start(&world, &c).unwrap();
    let side = usize::from(start.side);
    session.advance(60.0 * 60.0);

    let people = bench::bench(&world, &c, &session);
    let staff: Vec<_> = people.iter().filter(|p| matches!(p.who, Who::Staff(_))).collect();
    let subs: Vec<_> = people.iter().filter(|p| matches!(p.who, Who::Player(_))).collect();
    assert!(!staff.is_empty(), "someone from the staff sits on the bench");
    assert!(!subs.is_empty(), "substitutes on the bench");

    // The assistant answers from the match, not from thin air.
    let Who::Staff(sid) = staff[0].who else { unreachable!() };
    let facts = bench::read_game(&world, &c, &session, sid, bench::Topic::General);
    assert!(!facts.is_empty());
    let said = bench::staff_classic(&world, sid, &facts, "what do you think?");
    assert!(said.len() > 10, "{said}");
    assert_eq!(bench::read_topic("Who should come on?", fsw_core::model::StaffRole::AssistantManager), bench::Topic::Subs);
    assert_eq!(bench::read_topic("What do you think?", fsw_core::model::StaffRole::Physio), bench::Topic::Fitness);

    // A sub warms up; after a few minutes he is ready, and a word before
    // going on is remembered until he comes on.
    let on = start_sub(&start, side);
    assert_eq!(bench::read_sub_ask("Start warming up."), bench::Ask::WarmUp);
    assert_eq!(bench::read_sub_ask("Are you ready?"), bench::Ask::Ready);
    assert_eq!(bench::read_sub_ask("Get ready, you're going on."), bench::Ask::Brief);
    assert_eq!(bench::read_sub_ask("Sit back down for now."), bench::Ask::SitDown);
    session.command(MatchCommand::WarmUp { player: on, on: true }).unwrap();
    let cold = bench::sub_classic(&world, &c, &session, on, bench::Ask::Ready, None, "x");
    assert!(!cold.is_empty());
    session.advance(60.0 * 5.0);
    let snap = session.snapshot();
    let prep = snap.bench_prep.iter().find(|b| b.player == on).expect("warming up");
    assert!(prep.ready, "warm after five minutes: {prep:?}");
    let lift = tt::brief_lift(&world, &c, &session, on, Shout::Encourage);
    assert!(lift > 0.0);
    session.command(MatchCommand::Brief { player: on, shout: Shout::Encourage, lift }).unwrap();
    assert!(session.command(MatchCommand::Brief { player: on, shout: Shout::Praise, lift }).is_err(), "one word before going on");
    let off = snap.players.iter().find(|p| usize::from(p.team) == side && p.on_pitch && p.position != fsw_core::model::Position::GK).unwrap().id;
    session.command(MatchCommand::Substitute { off, on }).unwrap();
    let snap = session.snapshot();
    assert!(snap.bench_prep.iter().all(|b| b.player != on), "the prep is used up when he comes on");
    // He is on the pitch now, so he is no longer on the bench to talk to.
    assert!(session.command(MatchCommand::WarmUp { player: on, on: true }).is_err());
}

fn start_sub(start: &live::LiveStart, side: usize) -> fsw_core::model::Id {
    let sheet = if side == 0 { &start.home } else { &start.away };
    sheet.bench.iter().find(|p| p.natural_position != fsw_core::model::Position::GK).unwrap().id
}

#[test]
fn bench_preparation_does_not_change_matches_nobody_prepares() {
    // Two identical matches: one where the manager only watches, one where a
    // sub warms up but never comes on. The result must be the same.
    let (world, c, _) = setup(4402);
    let (mut a, start) = live::start(&world, &c).unwrap();
    let (mut b, _) = live::start(&world, &c).unwrap();
    let on = start_sub(&start, usize::from(start.side));
    b.command(MatchCommand::WarmUp { player: on, on: true }).unwrap();
    loop {
        let x = a.advance(120.0);
        let y = b.advance(120.0);
        assert_eq!(x.events, y.events);
        if x.finished {
            break;
        }
    }
    assert_eq!(a.snapshot().score, b.snapshot().score);
}

#[test]
fn team_talk_patience_mentions_and_guest_speaker() {
    let (world, c, _) = setup(4403);
    let (mut session, _) = live::start(&world, &c).unwrap();

    // Patience runs down with every line and long speeches cost more.
    let key = tt::patience_key(Phase::PreMatch, None);
    let short = tt::patience_cost(&world, &c, &session, Phase::PreMatch, None, "Go out and enjoy it.", true, Shout::Encourage);
    let long_words =
        "We need to press, we need to keep the ball, we need to track runners, and we need to be brave in every duel today, lads, all of you. ".repeat(3);
    let long = tt::patience_cost(&world, &c, &session, Phase::PreMatch, None, &long_words, false, Shout::Encourage);
    assert!(long > short, "{long} vs {short}");
    let mut left = 100;
    let mut n = 0;
    while left > 0 && n < 50 {
        left = session.listen(&key, tt::patience_start(Phase::PreMatch), long).1;
        n += 1;
    }
    assert_eq!(left, 0);
    assert!(n < 10, "a room does not listen forever ({n} lines)");
    assert_eq!(tt::listening(0), Listening::TunedOut);
    assert_eq!(tt::listening(20), Listening::Restless);
    let extra = tt::Extra { mentioned: vec![], listening: Listening::TunedOut };
    let weary = tt::classic_reply(&world, &c, &session, Phase::PreMatch, None, Shout::Encourage, false, "again", &extra);
    assert!(!weary.is_empty());

    // Only real @mentions of the matchday squad count, never plain words.
    let squad = tt::squad(&session);
    let named = squad[3];
    let label = fsw_core::talk::name(&world, &c, Who::Player(named));
    let text = format!("Well done @[{label}](player:{named}), and you {label} too");
    assert_eq!(tt::mentioned(&world, &c, &session, &text), vec![named]);
    assert!(tt::mentioned(&world, &c, &session, &format!("{label} played well")).is_empty(), "a typed name is just words");
    let outsider = world.players.iter().find(|p| !squad.contains(&p.id)).unwrap().id;
    assert!(tt::mentioned(&world, &c, &session, &format!("@[X](player:{outsider})")).is_empty(), "only the matchday squad");
    assert!(session.single_out(Phase::PreMatch, named));
    assert!(!session.single_out(Phase::PreMatch, named), "once per break");
    let extra = tt::Extra { mentioned: vec![named], listening: Listening::Attentive };
    let replies = tt::classic_reply(&world, &c, &session, Phase::PreMatch, None, Shout::Praise, true, "x", &extra);
    assert_eq!(replies[0].speaker.as_deref(), Some(label.as_str()), "the named player answers first");

    // Someone else speaks: the captain or a coach, with weight by who he is.
    let options = tt::guest_options(&world, &c, &session);
    assert!(!options.is_empty());
    let g = tt::guest(&world, &c, &session, Phase::PreMatch, options[0].who).unwrap();
    assert!((0.15..=1.0).contains(&g.power));
    assert!(!g.speech.is_empty());
    let before = session.snapshot().mood;
    session.command(MatchCommand::Rally { shout: g.tone, power: g.power }).unwrap();
    assert_ne!(session.snapshot().mood, before, "the speech moves the team");
    let replies = tt::guest_reply(&world, &c, &session, Phase::PreMatch, &g);
    assert_eq!(replies[0].speaker.as_deref(), Some(g.name.as_str()));
    assert!(tt::guest(&world, &c, &session, Phase::InPlay, options[0].who).is_err());

    // Talking on after they stopped listening grates.
    let before = session.snapshot().mood;
    session.command(MatchCommand::Grate { player: None }).unwrap();
    let side = session.side();
    assert!(session.snapshot().mood[side] < before[side]);
}

/// The 3D dressing room shows these: what was said, to whom, and nobody else.
#[test]
fn everybody_feels_what_was_said_to_him() {
    let (world, c, _) = setup(4405);
    let (mut session, start) = live::start(&world, &c).unwrap();
    let side = usize::from(start.side);
    let sheet = if side == 0 { &start.home } else { &start.away };
    let (first, second) = (sheet.starters[3].id, sheet.starters[4].id);
    let sub = start_sub(&start, side);
    let of = |list: &[(u32, f32)], id: u32| list.iter().find(|x| x.0 == id).expect("in the room").1;

    let before = session.feelings();
    assert_eq!(before.len(), sheet.starters.len() + sheet.bench.len(), "the whole squad, each once");
    assert!(before.iter().all(|x| x.1 == 0.0), "nothing has been said yet");

    // A word with one starter, one with a substitute, then the whole team.
    session.command(MatchCommand::Verdict { tone: Shout::Rage, team_talk: true, mood: 0.0, fire: 0.0, focus: 0.0, players: vec![(first, -0.4)] }).unwrap();
    session.command(MatchCommand::Brief { player: sub, shout: Shout::Encourage, lift: 0.3 }).unwrap();
    let words = session.feelings();
    assert!(of(&words, first) < -0.15);
    assert!((of(&words, sub) - 0.3).abs() < 1e-4);
    assert_eq!(of(&words, second), 0.0);
    session.command(MatchCommand::Verdict { tone: Shout::Praise, team_talk: true, mood: 0.3, fire: 0.0, focus: 0.0, players: vec![] }).unwrap();
    let team = session.feelings();
    assert!(team.iter().zip(&words).all(|(now, then)| now.0 == then.0 && now.1 > then.1), "praise for the team reaches everybody");

    // After the match the talk counts for those who played, as in the career.
    while !session.finished() {
        session.advance(60.0 * 60.0);
    }
    let end = session.feelings();
    session.post_mood(None, 5).unwrap();
    let after = session.feelings();
    let idle = sheet.bench.iter().map(|p| p.id).find(|id| session.snapshot().players.iter().all(|p| p.id != *id || p.minutes == 0)).expect("somebody stays on the bench");
    assert!(of(&after, second) > of(&end, second));
    assert_eq!(of(&after, idle), of(&end, idle));
}
