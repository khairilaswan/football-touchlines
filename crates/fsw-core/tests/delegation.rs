//! Delegation profiles: the bench running substitutions within your limits,
//! trust and mistakes, the squad plan, the promise tracker and suggestions.

use fsw_core::career::duties::{self, promises, squad, Change, Duty, Holder, Limits, Mode};
use fsw_core::career::{self, live, Career, Seat, Stop};
use fsw_core::matchsim::EventKind;
use fsw_core::model::World;
use fsw_core::{generate, Pack};

fn to_match_day(world: &mut World, c: &mut Career, pack: &Pack) {
    for _ in 0..60 {
        if let Stop::MatchDay { .. } = career::advance(world, c, pack) {
            return;
        }
    }
    panic!("no match day");
}

fn setup(seed: u64) -> (World, Career, Pack) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.preseason.auto = false;
    (world, c, pack)
}

fn hand_to_staff(world: &mut World, c: &mut Career, duty: Duty) {
    let v = duties::view(world, c);
    let d = v.areas.iter().flat_map(|a| &a.duties).find(|d| d.duty == duty).unwrap();
    let h = d.candidates.iter().find(|x| matches!(x.holder, Holder::Staff { .. })).expect("someone on the staff").holder;
    duties::apply(world, c, Change::Assign { duty, holder: h }).unwrap();
}

/// Substitutions a side made, leaving out injured players being replaced
/// (that happens whoever runs the bench, once the treatment time is up).
fn subs_made(session: &live::LiveSession, side: usize) -> usize {
    let hurt: Vec<_> = session.events().iter().filter_map(|e| if let EventKind::Injury { player } = e.kind { Some(player) } else { None }).collect();
    session.events().iter().filter(|e| e.team as usize == side && matches!(e.kind, EventKind::Substitution { off, .. } if !hurt.contains(&off))).count()
}

#[test]
fn the_bench_makes_substitutions_within_your_limits() {
    let (mut world, mut c, pack) = setup(5101);
    to_match_day(&mut world, &mut c, &pack);
    // Nobody on the bench is allowed to change things: no subs at all.
    let (mut own, start) = live::start(&world, &c).unwrap();
    let side = usize::from(start.side);
    play_out(&mut own);
    assert_eq!(subs_made(&own, side), 0, "a side the player runs makes no subs on its own");

    hand_to_staff(&mut world, &mut c, Duty::MatchSubs);
    let mut limits = Limits::default();
    limits.opts.insert("max_subs".into(), 2);
    limits.opts.insert("from_minute".into(), 55);
    duties::apply(&mut world, &mut c, Change::Limits { duty: Duty::MatchSubs, limits }).unwrap();
    let (mut bench, start) = live::start(&world, &c).unwrap();
    let side = usize::from(start.side);
    let t = start_sheet(&start, side).match_plan.touchline.clone().expect("the bench has its orders");
    assert!(t.subs && t.max_subs == 2 && t.from_minute == 55);
    play_out(&mut bench);
    let n = subs_made(&bench, side);
    assert!((1..=2).contains(&n), "the bench made {n} subs with a limit of two");
    let first = bench.events().iter().filter(|e| e.team as usize == side && matches!(e.kind, EventKind::Substitution { .. })).map(|e| e.minute).min().unwrap();
    // Injuries are the only reason to go early.
    assert!(first >= 55 || bench.events().iter().any(|e| e.team as usize == side && matches!(e.kind, EventKind::Injury { .. })), "first sub at {first}");
}

fn play_out(s: &mut live::LiveSession) {
    for _ in 0..40 {
        if s.finished() {
            return;
        }
        s.advance(10.0 * 60.0);
    }
}

fn start_sheet(start: &live::LiveStart, side: usize) -> &fsw_core::matchsim::TeamSheet {
    if side == 0 {
        &start.home
    } else {
        &start.away
    }
}

#[test]
fn suggestions_wait_without_blocking_and_limits_are_checked() {
    let (mut world, mut c, _) = setup(5102);
    hand_to_staff(&mut world, &mut c, Duty::MatchSubs);
    // A setting out of range is clamped, an unknown one dropped.
    let mut limits = Limits::default();
    limits.opts.insert("max_subs".into(), 40);
    limits.opts.insert("nonsense".into(), 1);
    duties::apply(&mut world, &mut c, Change::Limits { duty: Duty::MatchSubs, limits }).unwrap();
    let got = &c.duties.assigned[&Duty::MatchSubs].limits.opts;
    assert!(got.get("max_subs").is_some_and(|v| *v <= 5));
    assert!(!got.contains_key("nonsense"));
    // "Just suggest" is a mode for decisions, not for live jobs.
    assert!(duties::apply(&mut world, &mut c, Change::Mode { duty: Duty::MatchSubs, mode: Mode::Suggest }).is_err());
    hand_to_staff(&mut world, &mut c, Duty::Mentoring);
    duties::apply(&mut world, &mut c, Change::Mode { duty: Duty::Mentoring, mode: Mode::Suggest }).unwrap();
    assert_eq!(c.duties.assigned[&Duty::Mentoring].mode, Mode::Suggest);
}

#[test]
fn the_squad_plan_looks_three_seasons_ahead() {
    let (world, c, _) = setup(5103);
    let p = squad::plan(&world, &c);
    assert_eq!(p.seasons.len(), 3);
    assert_eq!(p.rows.len(), 6);
    assert!(p.rows.iter().all(|r| r.seasons.len() == 3));
    assert!(p.rows.iter().any(|r| !r.seasons[0].players.is_empty()));
    assert!(p.gaps.iter().all(|g| p.rows.iter().any(|r| r.key == g.group || r.label == g.group)));
}

#[test]
fn a_delegated_season_builds_trust_and_reports_mistakes() {
    // A seed where the hands-off season does not end in the sack: results
    // are luck-sensitive (fixture dates and kick-offs change the draws),
    // and the test is about trust and mistakes, not survival.
    let (mut world, mut c, pack) = setup(5105);
    duties::apply(&mut world, &mut c, Change::Preset { name: "hands_off".into() }).unwrap();
    let year = c.season.year;
    for _ in 0..800 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { year: y } => {
                assert_eq!(y, year);
                break;
            }
            Stop::Sacked => panic!("sacked"),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    assert!(!c.duties.trust.is_empty(), "the player saw the staff's work");
    let v = duties::view(&world, &c);
    let staff: Vec<_> = v.people.iter().filter(|p| p.trust.is_some()).collect();
    assert!(!staff.is_empty());
    assert!(staff.iter().all(|p| p.trust_word.is_some()));
    if !c.duties.mistakes.is_empty() {
        let m = &c.duties.mistakes[0];
        assert!(c.inbox.iter().any(|x| x.body.contains(&m.text)), "a mistake is reported in the inbox");
    }
    // Match-day jobs happened.
    let did = |d: Duty| c.duties.log.iter().filter(|l| l.duty == d).count();
    assert!(did(Duty::TeamTalks) > 0 && did(Duty::MatchReview) > 0, "talks and reviews");
    // The analyst never strays far from the plan.
    assert!(c.duties.drift.values().all(|d| d.abs() <= 20), "{:?}", c.duties.drift);
    // The promise tracker reads every promise.
    let pv = promises::view(&world, &c);
    assert_eq!(pv.open.len() + pv.settled.len() <= c.talk.comms.commitments.len(), true);
    // Saved and loaded, everything survives.
    let json = serde_json::to_string(&c).unwrap();
    let back: Career = serde_json::from_str(&json).unwrap();
    assert_eq!(back.duties, c.duties);
}
