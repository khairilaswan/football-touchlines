//! Regression tests for unified scouting delegation (`Duty::Scouting`) and
//! unified headline star ratings across reports, tables, meetings, and compare.

use fsw_core::career::duties::{self, Change, Duty, Holder};
use fsw_core::career::recruit::{Focus, Target};
use fsw_core::career::scouting::{network, opinion, report, view, work, Opinion, Philosophy, Rec};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, StaffRole, World};
use fsw_core::{generate, Pack};

fn setup() -> (Pack, World, Career, Id) {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    career::intl::setup(&mut world, &mut career, &pack);
    (pack, world, career, club)
}

#[test]
fn scouting_delegate_toggle_is_unified_with_duty_scouting() {
    let (_pack, mut world, mut career, _club) = setup();
    duties::ensure(&world, &mut career);
    assert!(!duties::delegated(&career, Duty::Scouting));
    assert!(!view::overview(&world, &career).delegate);

    network::set_delegate(&world, &mut career, true).unwrap();
    assert!(duties::delegated(&career, Duty::Scouting), "set_delegate(true) must delegate Duty::Scouting");
    assert!(view::overview(&world, &career).delegate, "Overview.delegate must reflect Duty::Scouting");
    assert!(!career.scouting.delegate, "legacy scouting.delegate flag stays cleared");

    // Reclaiming Duty::Scouting from the Duties screen must update Overview.delegate too.
    duties::apply(&mut world, &mut career, Change::Assign { duty: Duty::Scouting, holder: Holder::Me }).unwrap();
    assert!(!duties::delegated(&career, Duty::Scouting));
    assert!(!view::overview(&world, &career).delegate, "reclaiming Duty::Scouting must turn off Overview.delegate");

    // And delegating via set_delegate(true) then turning off via set_delegate(false) stays in sync.
    network::set_delegate(&world, &mut career, true).unwrap();
    assert!(duties::delegated(&career, Duty::Scouting));
    network::set_delegate(&world, &mut career, false).unwrap();
    assert!(!duties::delegated(&career, Duty::Scouting));
    assert!(!view::overview(&world, &career).delegate);
}

#[test]
fn legacy_scouting_delegate_flag_migrates_into_duty_scouting_once() {
    let (_pack, mut world, mut career, _club) = setup();
    duties::ensure(&world, &mut career);
    assert!(!duties::delegated(&career, Duty::Scouting));

    // Simulate loading a legacy save that had career.scouting.delegate = true.
    career.scouting.delegate = true;
    network::ensure(&world, &mut career);

    assert!(duties::delegated(&career, Duty::Scouting), "legacy flag must migrate to Duty::Scouting");
    assert!(!career.scouting.delegate, "legacy flag must be cleared after migration");

    // Reclaiming Duty::Scouting afterwards must stick across ensure().
    duties::apply(&mut world, &mut career, Change::Assign { duty: Duty::Scouting, holder: Holder::Me }).unwrap();
    duties::ensure(&world, &mut career);
    assert!(!duties::delegated(&career, Duty::Scouting), "reclaimed Duty::Scouting must not re-enable");
}

#[test]
fn delegated_scouting_honors_youth_philosophy_and_meeting_delegation() {
    let (pack, mut world, mut career, club) = setup();
    career.recruit.assignments.clear();
    network::set_philosophy(&mut career, Philosophy::Youth).unwrap();
    network::set_delegate(&world, &mut career, true).unwrap();

    // Advance until Monday duties::weekly assigns the idle scouts (at most 7 days).
    let end = career.date.add_days(7);
    while career.date < end && career.recruit.assignments.is_empty() {
        match career::advance(&mut world, &mut career, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut career, &pack, false).unwrap();
            }
            Stop::Sacked => panic!("sacked"),
            _ => {}
        }
    }

    assert!(!career.recruit.assignments.is_empty(), "Duty::Scouting should assign idle scouts on Monday");
    assert!(
        career.recruit.assignments.iter().all(|a| a.brief.max_age == Some(21) && a.brief.target == Target::Prospect),
        "Youth philosophy should set max_age=21 and Target::Prospect on delegated briefs"
    );
    assert!(
        career.recruit.assignments.iter().any(|a| matches!(a.focus, Focus::Youth)),
        "Youth philosophy should send scouts to Focus::Youth"
    );

    // Seed two distinct targets with strong opinions so both meetings have fresh candidates.
    let targets: Vec<Id> = world
        .players
        .iter()
        .filter(|p| p.club_id != Some(club) && p.club_id.is_some() && !career.market.shortlist.contains(&p.id))
        .take(2)
        .map(|p| p.id)
        .collect();
    for &tid in &targets {
        let p = world.player(tid).unwrap().clone();
        opinion::form(&world, &mut career, None, &p, false, &[]);
        career.recruit.knowledge.insert(tid, 60);
    }

    work::hold_meeting(&world, &mut career);
    assert!(career.scouting.meeting.as_ref().is_some_and(|m| m.delegated), "meeting should be delegated when Duty::Scouting is delegated");

    // Clear shortlist & previous meeting and turn off Duty::Scouting -> next meeting is manual.
    career.market.shortlist.clear();
    career.scouting.meeting = None;
    network::set_delegate(&world, &mut career, false).unwrap();
    work::hold_meeting(&world, &mut career);
    assert!(
        career.scouting.meeting.as_ref().is_some_and(|m| !m.delegated),
        "meeting should not be delegated when Duty::Scouting is back with the user"
    );
}

#[test]
fn headline_stars_and_trust_stay_consistent_across_row_deep_and_compare() {
    let (_pack, world, mut career, club) = setup();
    let scouts: Vec<(Id, String)> = world
        .club_staff(club)
        .filter(|s| matches!(s.role, StaffRole::Scout | StaffRole::ChiefScout | StaffRole::RecruitmentAnalyst))
        .map(|s| (s.id, s.person.full_name()))
        .collect();
    assert!(scouts.len() >= 2, "club needs at least two scouts for disagreement test");
    let (scout_a, name_a) = scouts[0].clone();
    let (scout_b, name_b) = scouts[1].clone();

    let target = world.players.iter().find(|p| p.club_id != Some(club) && p.club_id.is_some()).unwrap().id;
    career.scouting.opinions.retain(|o| o.player != target);
    career.recruit.knowledge.insert(target, 60);
    career.market.shortlist.push(target);

    career.scouting.opinions.push(Opinion {
        player: target,
        scout: Some(scout_a),
        by: name_a.clone(),
        date: career.date,
        ability: 78,
        potential: 84,
        now: 8,
        later: 9,
        rec: Rec::Sign,
        confidence: 75,
        in_person: true,
        bias: None,
        note: "Star signing.".into(),
        tags: vec![],
    });
    career.scouting.opinions.push(Opinion {
        player: target,
        scout: Some(scout_b),
        by: name_b.clone(),
        date: career.date,
        ability: 52,
        potential: 58,
        now: 3,
        later: 4,
        rec: Rec::Avoid,
        confidence: 70,
        in_person: false,
        bias: None,
        note: "Not good enough.".into(),
        tags: vec![],
    });

    // Trust scout_a -> every surface shows 8 / 9 and Sign.
    opinion::trust(&mut career, target, scout_a).unwrap();
    let p = world.player(target).unwrap();
    let row_a = view::row(&world, &career, p);
    let sl_a = view::shortlist(&world, &career).into_iter().find(|r| r.row.player.id == target).unwrap();
    let deep_a = report::deep(&world, &career, target).unwrap();
    let cmp_a = report::compare(&world, &career, &[target]).unwrap();
    let cmp_target_a = cmp_a.iter().find(|r| r.row.player.id == target).unwrap();

    assert_eq!((row_a.row.current_stars, row_a.row.potential_stars), (8, 9));
    assert_eq!((sl_a.row.current_stars, sl_a.row.potential_stars), (8, 9));
    assert_eq!(row_a.rec, Some(Rec::Sign));
    assert_eq!((deep_a.base.row.current_stars, deep_a.base.row.potential_stars), (8, 9));
    assert_eq!(deep_a.rec, Some(Rec::Sign));
    assert_eq!((cmp_target_a.row.current_stars, cmp_target_a.row.potential_stars), (8, 9));
    assert_eq!(cmp_target_a.rec, Some("Sign"));

    // Trust scout_b -> every surface switches to 3 / 4 and Avoid.
    opinion::trust(&mut career, target, scout_b).unwrap();
    let row_b = view::row(&world, &career, p);
    let deep_b = report::deep(&world, &career, target).unwrap();
    let cmp_b = report::compare(&world, &career, &[target]).unwrap();
    let cmp_target_b = cmp_b.iter().find(|r| r.row.player.id == target).unwrap();

    assert_eq!((row_b.row.current_stars, row_b.row.potential_stars), (3, 4));
    assert_eq!(row_b.rec, Some(Rec::Avoid));
    assert_eq!((deep_b.base.row.current_stars, deep_b.base.row.potential_stars), (3, 4));
    assert_eq!(deep_b.rec, Some(Rec::Avoid));
    assert_eq!((cmp_target_b.row.current_stars, cmp_target_b.row.potential_stars), (3, 4));
    assert_eq!(cmp_target_b.rec, Some("Avoid"));

    // Own player added alongside target in compare (no opinion) still keeps EstimateCtx stars.
    if let Some(own_row) = cmp_b.iter().find(|r| r.own) {
        assert!(own_row.row.current_stars > 0, "own player keeps EstimateCtx stars");
    }
}
