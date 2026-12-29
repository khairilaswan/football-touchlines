//! Regression tests for Grapevine & Free Will Wave 2 fixes:
//! - Daily tick order (`training::daily` reads today's `life::plans` before `life::daily` prunes them)
//! - Host/guest linked plan repair & KickChat request closure in `resolve_training_clash`
//! - Tomorrow training clash pre-generation without duplicating tomorrow's plans
//! - Night-out next-morning lateness checking tomorrow's real schedule
//! - Approved personal leave skipping training and evening activities

use fsw_core::career::agenda::Place;
use fsw_core::career::extra::discipline::Kind as DiscKind;
use fsw_core::career::training::{self, Session, HOURLY_SLOTS};
use fsw_core::career::{self, Career, Seat};
use fsw_core::model::{SquadRole, World};
use fsw_core::talk::comms::{Method, Subject};
use fsw_core::talk::initiative::{self, Ask};
use fsw_core::talk::life::{self, Activity, ClashStatus, Plan};
use fsw_core::talk::Who;
use fsw_core::{generate, Pack};

fn start(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    training::ensure(&world, &mut c);
    (pack, world, c)
}

#[test]
fn training_daily_sees_todays_excused_clash_and_midday_lateness_during_end_day() {
    let (pack, mut world, mut c) = start(101);
    // Find a non-match day so advance runs a normal training day.
    while c.season.fixtures.iter().any(|f| f.date == c.date && (f.home == c.club_id || f.away == c.club_id)) {
        c.date = c.date.add_days(1);
    }
    let today = c.date;
    // Set an explicit 2-hour hourly schedule (10:00 and 14:00) for today.
    let mut hours = vec![Session::Rest; HOURLY_SLOTS];
    hours[1] = Session::Shape; // 10:00-11:00
    hours[5] = Session::AttackingPlay; // 14:00-15:00
    c.training.date_overrides.insert(today, hours);

    let seniors: Vec<u32> = world
        .squad(c.club_id)
        .filter(|p| p.squad == SquadRole::Senior)
        .map(|p| p.id)
        .take(3)
        .collect();
    let (base_id, excused_id, late_id) = (seniors[0], seniors[1], seniors[2]);
    for &id in &[base_id, excused_id, late_id] {
        let st = c.players.entry(id).or_default();
        st.condition = 1.0;
        st.injury_days = 0;
        if let Some(pt) = c.training.players.get_mut(&id) {
            pt.load = training::PlayerLoad::Normal;
            pt.focus = None;
            pt.played_on = None;
        }
    }

    // Seed today's plans: base has no clash/lateness, excused skips 14:00, late has 15m midday club lateness.
    c.talk.life.plans.retain(|p| p.d != today);
    c.talk.life.plans.push(Plan {
        d: today,
        who: Who::Player(base_id),
        a: Activity::Rest,
        with: vec![],
        host: None,
        start_min: 19 * 60,
        duration_hours: 2,
        place: Place::Home,
        late_minutes: 0,
        club_late_minutes: 0,
        clash_status: ClashStatus::None,
    });
    c.talk.life.plans.push(Plan {
        d: today,
        who: Who::Player(excused_id),
        a: Activity::Charity,
        with: vec![],
        host: None,
        start_min: 14 * 60,
        duration_hours: 2,
        place: Place::Town,
        late_minutes: 0,
        club_late_minutes: 0,
        clash_status: ClashStatus::Excused,
    });
    c.talk.life.plans.push(Plan {
        d: today,
        who: Who::Player(late_id),
        a: Activity::Agent,
        with: vec![],
        host: None,
        start_min: 13 * 60,
        duration_hours: 1,
        place: Place::Town,
        late_minutes: 0,
        club_late_minutes: 15,
        clash_status: ClashStatus::None,
    });

    // Advance one full day (runs end_day: training::daily -> talk::events::daily).
    let _ = career::advance_day(&mut world, &mut c, &pack);

    let base_load = c.training.players[&base_id].last_load;
    let excused_load = c.training.players[&excused_id].last_load;
    let late_load = c.training.players[&late_id].last_load;

    assert!(base_load > 0.0, "baseline player should have non-zero training load");
    assert!(
        excused_load < base_load * 0.85,
        "excused player should skip the 14:00 session (excused={excused_load}, base={base_load})"
    );
    assert!(
        (late_load - base_load * 0.92).abs() < 1e-3,
        "player late from midday errand should receive 0.92 load factor (late={late_load}, expected={})",
        base_load * 0.92
    );
}

#[test]
fn resolve_training_clash_repairs_linked_host_guest_plans_and_closes_request() {
    let (_, world, mut c) = start(102);
    let today = c.date;
    let seniors: Vec<u32> = world
        .squad(c.club_id)
        .filter(|p| p.squad == SquadRole::Senior)
        .map(|p| p.id)
        .take(4)
        .collect();
    let (host, g1, g2, excused_p) = (seniors[0], seniors[1], seniors[2], seniors[3]);

    c.talk.life.plans.clear();
    c.talk.life.plans.push(Plan {
        d: today,
        who: Who::Player(host),
        a: Activity::Social,
        with: vec![Who::Player(g1), Who::Player(g2)],
        host: None,
        start_min: 18 * 60,
        duration_hours: 2,
        place: Place::Town,
        late_minutes: 15,
        club_late_minutes: 0,
        clash_status: ClashStatus::Requested,
    });
    for &g in &[g1, g2] {
        c.talk.life.plans.push(Plan {
            d: today,
            who: Who::Player(g),
            a: Activity::Social,
            with: vec![],
            host: Some(Who::Player(host)),
            start_min: 18 * 60,
            duration_hours: 2,
            place: Place::Town,
            late_minutes: 15,
            club_late_minutes: 0,
            clash_status: ClashStatus::Requested,
        });
    }
    c.talk.life.plans.push(Plan {
        d: today,
        who: Who::Player(excused_p),
        a: Activity::Charity,
        with: vec![],
        host: None,
        start_min: 13 * 60,
        duration_hours: 1,
        place: Place::Town,
        late_minutes: 15,
        club_late_minutes: 15,
        clash_status: ClashStatus::Requested,
    });

    // Raise urgent KickChat clash requests like detect_training_clashes does.
    for &pid in &[host, g2, excused_p] {
        initiative::ask(
            &world,
            &mut c,
            Ask::new(Who::Player(pid), Subject::Leave, "Clash ask", format!("clash-{pid}-{today}"))
                .method(Method::KickChat)
                .urgent()
                .days(1),
        );
    }

    // 1. Cancelling the host promotes g1 to host with g2 as guest, and closes host's KickChat request.
    life::resolve_training_clash(&world, &mut c, host, today, false);
    let host_plan = life::plan_for_on(&c, Who::Player(host), today).unwrap();
    assert_eq!(host_plan.clash_status, ClashStatus::Cancelled);
    assert!(host_plan.with.is_empty());

    let g1_plan = life::plan_for_on(&c, Who::Player(g1), today).unwrap();
    assert_eq!(g1_plan.host, None, "remaining guest should be promoted to host when original host cancels");
    assert_eq!(g1_plan.with, vec![Who::Player(g2)]);

    let g2_plan = life::plan_for_on(&c, Who::Player(g2), today).unwrap();
    assert_eq!(g2_plan.host, Some(Who::Player(g1)));

    let host_req = c.talk.comms.requests.iter().find(|r| r.key == format!("clash-{host}-{today}")).unwrap();
    assert_eq!(host_req.answered, Some(true), "resolved clash request must be marked answered");

    // 2. Cancelling guest g2 removes g2 from new host g1's `with` list and closes g2's request.
    life::resolve_training_clash(&world, &mut c, g2, today, false);
    let g1_plan_after = life::plan_for_on(&c, Who::Player(g1), today).unwrap();
    assert!(g1_plan_after.with.is_empty(), "cancelled guest must be removed from host's `with` list");
    let g2_req = c.talk.comms.requests.iter().find(|r| r.key == format!("clash-{g2}-{today}")).unwrap();
    assert_eq!(g2_req.answered, Some(true));

    // 3. Excusing a player clears both late_minutes and club_late_minutes and closes his request.
    life::resolve_training_clash(&world, &mut c, excused_p, today, true);
    let exc_plan = life::plan_for_on(&c, Who::Player(excused_p), today).unwrap();
    assert_eq!(exc_plan.clash_status, ClashStatus::Excused);
    assert_eq!(exc_plan.late_minutes, 0);
    assert_eq!(exc_plan.club_late_minutes, 0);
    let exc_req = c.talk.comms.requests.iter().find(|r| r.key == format!("clash-{excused_p}-{today}")).unwrap();
    assert_eq!(exc_req.answered, Some(true));

    // Advancing past request expiry must NOT trigger ignored() penalties on resolved clashes.
    c.date = today.add_days(3);
    fsw_core::talk::comms::daily(&world, &mut c);
    assert!(
        !c.talk.memory.of(Who::Player(host)).iter().any(|m| m.k == fsw_core::talk::memory::Kind::Ignored),
        "resolved clash request must never expire into Ignored memory"
    );
}

#[test]
fn tomorrow_clash_detection_generates_plans_without_duplicating_in_daily() {
    let (_, world, mut c) = start(103);
    let today = c.date;
    let tomorrow = today.add_days(1);

    // Initially no plans exist for tomorrow.
    assert!(!c.talk.life.plans.iter().any(|p| p.d == tomorrow));

    // Editing tomorrow's training triggers detect_training_clashes(tomorrow).
    life::detect_training_clashes(&world, &mut c, tomorrow);
    let count_after_detect = c.talk.life.plans.iter().filter(|p| p.d == tomorrow).count();
    assert!(count_after_detect > 0, "detect_training_clashes(tomorrow) must pre-generate tomorrow's plans");

    // End-of-day life::daily must preserve tomorrow's plans without duplicating them.
    life::daily(&world, &mut c);
    let count_after_daily = c.talk.life.plans.iter().filter(|p| p.d == tomorrow).count();
    assert_eq!(count_after_daily, count_after_detect, "life::daily must not duplicate pre-generated tomorrow plans");
}

#[test]
fn night_out_lateness_respects_next_day_rest_schedule() {
    let (_, mut world, mut c) = start(104);
    // Find a day where tomorrow is NOT a match day.
    while c.season.fixtures.iter().any(|f| {
        (f.date == c.date || f.date == c.date.add_days(1)) && (f.home == c.club_id || f.away == c.club_id)
    }) {
        c.date = c.date.add_days(1);
    }
    let today = c.date;
    let tomorrow = today.add_days(1);

    // Make tomorrow a scheduled rest day.
    c.training.date_overrides.insert(tomorrow, vec![Session::Rest; HOURLY_SLOTS]);

    // Make every senior player wildly unprofessional and send them on a NightOut tonight.
    let seniors: Vec<u32> = world
        .squad(c.club_id)
        .filter(|p| p.squad == SquadRole::Senior)
        .map(|p| p.id)
        .collect();
    for p in world.players.iter_mut() {
        if seniors.contains(&p.id) {
            p.hidden.personality.professionalism = 5;
        }
    }
    c.talk.life.plans.clear();
    for &id in &seniors {
        c.talk.life.plans.push(Plan {
            d: today,
            who: Who::Player(id),
            a: Activity::NightOut,
            with: vec![],
            host: None,
            start_min: 20 * 60,
            duration_hours: 3,
            place: Place::Town,
            late_minutes: 0,
            club_late_minutes: 0,
            clash_status: ClashStatus::None,
        });
    }

    // Run across 25 seeds to ensure the rest-day exemption holds deterministically (0% late chance).
    for seed in 1..=25u64 {
        let mut c_try = c.clone();
        c_try.seed = seed * 997;
        life::daily(&world, &mut c_try);
        assert!(
            !c_try.extra.discipline.pending.iter().any(|(_, k)| *k == DiscKind::Late),
            "players going out before a scheduled rest day must not be flagged late for training"
        );
    }
}

#[test]
fn player_on_personal_leave_skips_training_and_evening_activities() {
    let (_, mut world, mut c) = start(105);
    while c.season.fixtures.iter().any(|f| f.date == c.date && (f.home == c.club_id || f.away == c.club_id)) {
        c.date = c.date.add_days(1);
    }
    let today = c.date;
    let mut hours = vec![Session::Rest; HOURLY_SLOTS];
    hours[1] = Session::Shape;
    c.training.date_overrides.insert(today, hours);

    let pid = world
        .squad(c.club_id)
        .find(|p| p.squad == SquadRole::Senior)
        .unwrap()
        .id;
    c.players.entry(pid).or_default().injury_days = 0;
    c.players.entry(pid).or_default().condition = 1.0;
    c.talk.comms.leave.insert(pid, today.add_days(3));
    c.talk.life.plans.clear();
    c.talk.life.plans.push(Plan {
        d: today,
        who: Who::Player(pid),
        a: Activity::Charity,
        with: vec![],
        host: None,
        start_min: 19 * 60,
        duration_hours: 2,
        place: Place::Town,
        late_minutes: 0,
        club_late_minutes: 0,
        clash_status: ClashStatus::None,
    });

    training::daily(&mut world, &mut c);
    assert_eq!(c.training.players[&pid].last_load, 0.0, "player on leave should not accumulate training load");

    life::daily(&world, &mut c);
    assert!(
        !c.talk.life.log.iter().any(|a| a.d == today && a.who == Who::Player(pid)),
        "player on leave should not run club-evening activities"
    );
}
