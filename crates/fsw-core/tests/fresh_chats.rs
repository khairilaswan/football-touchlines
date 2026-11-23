//! No repeating in AI chats, friendlies called friendlies, and the
//! performance analyst's live numbers on the bench.

use fsw_core::career::{self, analyst, bench, live, FixtureKind, Seat, Stop};
use fsw_core::model::StaffRole;
use fsw_core::talk::{fresh, Who};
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

fn todays_fixture(c: &mut career::Career) -> &mut career::Fixture {
    let (date, club) = (c.date, c.club_id);
    c.season.fixtures.iter_mut().find(|f| f.date == date && f.result.is_none() && (f.home == club || f.away == club)).unwrap()
}

#[test]
fn a_friendly_is_called_a_friendly() {
    let (world, mut c, _) = setup(7101);
    todays_fixture(&mut c).kind = FixtureKind::Friendly;
    let f = todays_fixture(&mut c).clone();
    let line = fsw_core::talk::events::fixture_line(&world, &f);
    assert!(line.contains("friendly") && !line.contains("cup"), "{line}");

    let (mut session, start) = live::start(&world, &c).unwrap();
    assert_eq!(start.competition, "Friendly");
    assert!(session.occasion().starts_with("a friendly"), "{}", session.occasion());
    session.advance(60.0 * 30.0);
    let staff = bench::staff_on_bench(&world, &c)[0].0;
    let p = bench::bench_prompt(&world, &c, &session, Who::Staff(staff), bench::Ask::Advice, &["it's level".into()], "", "How's it going?", &[]);
    assert!(p.system.contains("a friendly") && !p.system.contains("cup tie"), "{}", p.system);

    // A league match says which league.
    let (world, c, _) = setup(7102);
    let (session, _) = live::start(&world, &c).unwrap();
    assert!(!session.occasion().contains("friendly"), "{}", session.occasion());
}

#[test]
fn bench_chat_keeps_earlier_lines_out_of_the_turns_and_drops_repeats() {
    let (world, c, _) = setup(7103);
    let (mut session, _) = live::start(&world, &c).unwrap();
    session.advance(60.0 * 40.0);
    let staff = bench::staff_on_bench(&world, &c)[0].0;
    let name = fsw_core::talk::name(&world, &c, Who::Staff(staff));
    let said = "They're not creating much, but they're pressing high and disrupting our build-up.";
    let history = vec![(false, "What do you see?".to_string()), (true, said.to_string())];
    let p = bench::bench_prompt(&world, &c, &session, Who::Staff(staff), bench::Ask::Advice, &["it's level".into()], "", "Where are we losing it?", &history);
    assert!(p.history.is_empty(), "earlier lines are a record, not the model's own turns");
    assert!(p.system.contains(said) && p.system.contains(&name));

    // The model copying the earlier line: the copy goes, the new part stays.
    let earlier = fresh::theirs(&history);
    let again = format!("In the final third. {said} Kayode's booking is a worry.");
    let kept = fresh::new_part(&again, &earlier);
    assert!(!kept.contains("pressing high") && kept.contains("booking"), "{kept}");

    // Classic replies skip what was already said.
    let facts = vec!["we've had 55% of the ball".to_string(), "Smith is our best player so far (7.4)".to_string()];
    let history = vec![(true, format!("{name}: We've had 55% of the ball."))];
    assert_eq!(bench::unsaid(facts.clone(), &history), vec![facts[1].clone()]);
    let all = vec![(true, "We've had 55% of the ball. Smith is our best player so far (7.4).".to_string())];
    assert_eq!(bench::unsaid(facts, &all).len(), 1, "one 'nothing has changed' line");
}

#[test]
fn the_analyst_has_the_numbers_and_better_analysts_have_more() {
    let (mut world, c, _) = setup(7104);
    let club = c.club_id;
    // Make sure the club has an analyst.
    if !analyst::club_has_one(&world, &c) {
        let s = world.staff.iter_mut().find(|s| s.club_id == Some(club) && s.role == StaffRole::Scout).expect("a scout to retrain");
        s.role = StaffRole::Analyst;
    }
    let aid = analyst::on_bench(&world, &c).expect("the analyst sits on the bench");
    let (mut session, _) = live::start(&world, &c).unwrap();
    session.advance(60.0 * 50.0);

    let set = |world: &mut fsw_core::model::World, v: u8| {
        let s = world.staff.iter_mut().find(|s| s.id == aid).unwrap();
        let a = &mut s.attributes;
        (a.analysing_data, a.judging_team_data, a.judging_player_data, a.presenting_data) = (v, v, v, v);
    };
    set(&mut world, 30);
    let low = analyst::match_numbers(&world, &c, &session, aid);
    set(&mut world, 90);
    let high = analyst::match_numbers(&world, &c, &session, aid);
    assert!(low.iter().any(|l| l.starts_with("passes:")) && low.iter().any(|l| l.starts_with("possession:")), "{low:?}");
    assert!(high.len() > low.len() + 4, "a better analyst sees more: {} vs {}", high.len(), low.len());
    assert!(high.iter().any(|l| l.starts_with("pressing:")), "{high:?}");
    // Every number is the engine's: the possession line matches the live stats.
    let snap = session.snapshot();
    let side = session.side();
    let us = snap.stats[side].possession / (snap.stats[0].possession + snap.stats[1].possession) * 100.0;
    assert!(low[0].contains(&format!("us {:.0}%", us.round())), "{} vs {us}", low[0]);

    // The AI-led facts for the analyst carry them; others' do not.
    let facts = fsw_core::career::match_ai::staff_facts(&world, &c, &session, aid);
    assert!(facts.iter().any(|f| f.starts_with("passes:")));
    let other = bench::staff_on_bench(&world, &c).into_iter().find(|(_, r)| !analyst::is_analyst(*r)).unwrap().0;
    let theirs = fsw_core::career::match_ai::staff_facts(&world, &c, &session, other);
    assert!(!theirs.iter().any(|f| f.starts_with("passes:") || f.contains("xG")), "{theirs:?}");

    // Asked for detail, the others send you to the analyst.
    let r = analyst::referral(&world, &c, other, "How many passes have we completed?");
    let an = fsw_core::talk::name(&world, &c, Who::Staff(aid));
    assert!(r.iter().any(|l| l.contains(&an)), "{r:?}");
    assert!(analyst::referral(&world, &c, other, "Who should come on?").is_empty());
}

#[test]
fn no_analyst_means_a_coach_asks_for_one() {
    let (mut world, mut c, _) = setup(7105);
    let club = c.club_id;
    for s in world.staff.iter_mut().filter(|s| s.club_id == Some(club) && analyst::is_analyst(s.role)) {
        s.role = StaffRole::Scout;
    }
    let am = world.staff.iter_mut().find(|s| s.club_id == Some(club) && s.role == StaffRole::AssistantManager).expect("an assistant manager");
    am.personality.self_confidence = 90;
    let am = am.id;
    let r = analyst::referral(&world, &c, am, "What's our pass completion?");
    assert!(r[0].contains("no performance analyst"), "{r:?}");
    assert!(r.iter().any(|l| l.contains("hire")), "{r:?}");
    let before = c.talk.comms.requests.len() + c.talk.life.queue.len();
    analyst::ask_for_one(&world, &mut c, am, "What's our pass completion?");
    analyst::ask_for_one(&world, &mut c, am, "And our xG?");
    let after = c.talk.comms.requests.len() + c.talk.life.queue.len();
    assert_eq!(after, before + 1, "one request about hiring an analyst, not one per question");
}
