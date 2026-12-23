//! The scouting network: regional knowledge, opinions with verdicts, the
//! weekly recruitment meeting, intel, the budget, and the deep report with
//! its extras (clips, similar players, comparison, radar).

use fsw_core::career::recruit::{self, Brief, Focus, Target};
use fsw_core::career::scouting::{self, clips, network, report, view, work, Decision, Philosophy, Watcher};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, StaffRole, World};
use fsw_core::{generate, Pack};

fn setup() -> (Pack, World, Career, Id) {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    // As the game does: national teams are set up with the career.
    career::intl::setup(&mut world, &mut career, &pack);
    (pack, world, career, club)
}

fn days(world: &mut World, c: &mut Career, pack: &Pack, n: i64) {
    let end = c.date.add_days(n);
    while c.date < end {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Sacked => panic!("sacked"),
            _ => {}
        }
    }
}

fn scouts(world: &World, club: Id) -> Vec<Id> {
    world.club_staff(club).filter(|s| matches!(s.role, StaffRole::Scout | StaffRole::ChiefScout)).map(|s| s.id).collect()
}

#[test]
fn a_month_of_scouting_builds_the_network() {
    let (pack, mut world, mut c, club) = setup();
    let ids = scouts(&world, club);
    assert!(!ids.is_empty());
    let top = world.competitions.iter().find(|x| x.tier == Some(1)).unwrap().id;
    let brief = Brief { position: None, min_age: None, max_age: Some(30), max_value: None, max_wage: None, target: Target::Any };
    recruit::assign_days(&world, &mut c, ids[0], Focus::Competition { id: top }, brief.clone(), Some(60)).unwrap();
    let home = world.club(club).unwrap().nation.clone();
    let before = c.scouting.areas.get(&home).copied().unwrap_or(0.0);
    // A standing focus: scouts keep an eye out for it wherever they go.
    let focus: work::FocusInput = serde_json::from_value(serde_json::json!({
        "name": "Young centre-back", "position": "CB", "min_age": null, "max_age": 23, "max_fee": 8_000_000,
        "max_wage": null, "min_now": null, "min_later": 6, "nation": null, "foot": null
    }))
    .unwrap();
    work::save_focus(&world, &mut c, focus).unwrap();

    days(&mut world, &mut c, &pack, 35);

    // Reports carry a scout's opinion with a verdict, stars and confidence.
    let rows = view::reports(&world, &c);
    assert!(rows.len() >= 6, "{} reports", rows.len());
    assert!(rows.iter().any(|r| r.rec.is_some()), "some reports have a verdict");
    for r in rows.iter().filter(|r| r.rec.is_some()) {
        let conf = r.confidence.unwrap();
        assert!((5..=100).contains(&conf), "confidence {conf}");
    }
    // The home area is known better after a month of work.
    let after = c.scouting.areas.get(&home).copied().unwrap_or(0.0);
    assert!(after >= before, "home knowledge {before} -> {after}");
    // Money was spent on the scouts.
    let o = view::overview(&world, &c);
    assert!(o.budget.total > 0);
    assert!(o.budget.spent > 0, "a month of scouting costs money");
    assert!(!o.nations.is_empty());
    // The focus found centre-backs (by main or second position).
    let f = view::focuses(&world, &c);
    let cb = fsw_core::model::Position::CB;
    assert!(
        f[0].rows.iter().all(|r| {
            let p = world.player(r.row.player.id).unwrap();
            (p.position == cb || p.other_positions.contains(&cb)) && r.row.player.age <= 23
        }),
        "focus fits"
    );
    // A meeting was held with this week's best finds.
    let m = view::meeting(&world, &c);
    assert!(m.date.is_some(), "a weekly meeting took place");
    assert!(!m.items.is_empty(), "the meeting had an agenda");
}

#[test]
fn meeting_decisions_and_the_deep_report() {
    let (pack, mut world, mut c, club) = setup();
    let ids = scouts(&world, club);
    let top = world.competitions.iter().find(|x| x.tier == Some(1)).unwrap().id;
    let brief = Brief { position: None, min_age: None, max_age: None, max_value: None, max_wage: None, target: Target::Any };
    recruit::assign_days(&world, &mut c, ids[0], Focus::Competition { id: top }, brief, Some(30)).unwrap();
    days(&mut world, &mut c, &pack, 15);

    let m = view::meeting(&world, &c);
    let first = m.items.first().expect("an agenda").row.row.player.id;
    let text = work::decide(&mut world, &mut c, first, Decision::Shortlist).unwrap();
    assert!(!text.is_empty());
    assert!(c.market.shortlist.contains(&first), "shortlisted from the meeting");
    if let Some(second) = m.items.get(1).map(|i| i.row.row.player.id) {
        work::decide(&mut world, &mut c, second, Decision::Ignore).unwrap();
        assert!(c.scouting.ignored.contains(&second));
        work::unignore(&mut c, second);
        assert!(!c.scouting.ignored.contains(&second));
    }

    // The deep report has every section.
    let d = report::deep(&world, &c, first).unwrap();
    assert!(!d.layers.is_empty());
    assert!(!d.medical.risk.is_empty());
    assert!(d.adaptation.chance <= 100);
    assert!(d.projection.len() >= 3, "three years ahead");
    assert!(d.confidence <= 100);
    // Extras: clips, similar players, comparison, the contract radar.
    let cl = clips::clips(&world, &c, first).unwrap();
    assert!(cl.slot < 22);
    for x in &cl.clips {
        assert_eq!(x.frames.len() % cl.frame_len, 0);
        assert!(x.key_frame * cl.frame_len < x.frames.len());
    }
    let sim = report::similar(&world, &c, first, report::SimilarMode::Any).unwrap();
    assert!(sim.iter().all(|r| r.player.id != first));
    let cmp = report::compare(&world, &c, &[first]).unwrap();
    assert!(cmp.iter().any(|r| !r.own) && cmp.iter().any(|r| r.own), "a target against own players");
    let _ = report::radar(&world, &c);

    // Checks cost money from the scouting budget.
    let left = network::left(&c);
    work::medical(&mut world, &mut c, first).unwrap();
    assert!(network::left(&c) < left, "a medical costs money");
    assert!(report::deep(&world, &c, first).unwrap().medical.checked);
    let _ = work::ask_references(&mut world, &mut c, first);
    let _ = work::second_look(&world, &mut c, first);
}

#[test]
fn watching_in_person_is_booked_in_the_diary() {
    let (pack, mut world, mut c, club) = setup();
    days(&mut world, &mut c, &pack, 3);
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club && world.club(x).is_some_and(|k| k.tier == 1))).unwrap().id;
    match work::watch(&mut world, &mut c, target, Watcher::Me) {
        Ok(t) => assert!(!t.is_empty()),
        Err(e) => assert!(e.contains("match") || e.contains("busy") || e.contains("diary"), "{e}"),
    }
    let ids = scouts(&world, club);
    let _ = work::watch(&mut world, &mut c, target, Watcher::Scout { id: ids[0] });
    // Seen-in-person opinions arrive after the match.
    days(&mut world, &mut c, &pack, 25);
    let d = report::deep(&world, &c, target).unwrap();
    assert!(d.watch.booked.is_none() || !d.watch.past.is_empty() || d.watch.next_match.is_some());
}

#[test]
fn settings_partners_packs_and_schools() {
    let (_, mut world, mut c, _) = setup();
    network::ensure(&world, &mut c);
    network::set_philosophy(&mut c, Philosophy::Youth).unwrap();
    assert_eq!(c.scouting.philosophy, Philosophy::Youth);
    let top = world.competitions.iter().find(|x| x.tier == Some(1)).unwrap().id;
    let left = network::left(&c);
    network::buy_pack(&mut world, &mut c, top).unwrap();
    assert!(network::has_pack(&world, &c, top));
    assert!(network::left(&c) < left);
    assert!(network::buy_pack(&mut world, &mut c, top).is_err(), "a pack is bought once a season");
    let cands = network::partner_candidates(&world, &c);
    if let Some((id, ..)) = cands.first() {
        network::add_partner(&mut world, &mut c, *id).unwrap();
        assert_eq!(c.scouting.partners.len(), 1);
        network::drop_partner(&mut c, *id).unwrap();
        assert!(c.scouting.partners.is_empty());
    }
    network::set_schools(&mut c, 2).unwrap();
    assert_eq!(c.scouting.schools.level, 2);
    assert!(network::set_schools(&mut c, 99).is_err());
}

#[test]
fn leaked_interest_raises_the_price() {
    let (_, world, mut c, club) = setup();
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club)).unwrap().id;
    assert_eq!(scouting::price_heat(&c, target), 1.0);
    c.scouting.heat.insert(target, (2, c.date));
    assert!(scouting::price_heat(&c, target) > 1.0);
}

#[test]
fn old_saves_load_without_scouting() {
    let (_, _, c, _) = setup();
    let mut v = serde_json::to_value(&c).unwrap();
    v.as_object_mut().unwrap().remove("scouting");
    let back: Career = serde_json::from_value(v).unwrap();
    assert!(back.scouting.opinions.is_empty());
}

#[test]
fn club_switch_resets_scouting_and_market_scouting() {
    let (pack, mut world, mut c, club) = setup();
    network::ensure(&world, &mut c);
    let target = world
        .players
        .iter()
        .find(|p| p.club_id.is_some_and(|x| x != club && recruit::knowledge(&world, &c, p) < 50))
        .unwrap()
        .id;
    // Populate scouting & pending market.scouting state at the old club.
    c.recruit.knowledge.insert(target, 100);
    c.market.scouting.push(fsw_core::career::market::ScoutReport {
        player_id: target,
        ready: c.date.add_days(5),
        scout_id: None,
    });
    assert_eq!(recruit::knowledge(&world, &c, world.player(target).unwrap()), 100);
    network::set_philosophy(&mut c, Philosophy::Youth).unwrap();
    network::set_schools(&mut c, 2).unwrap();
    let cand = network::partner_candidates(&world, &c)[0].0;
    network::add_partner(&mut world, &mut c, cand).unwrap();
    c.scouting.ignored.push(target);
    c.scouting.heat.insert(target, (2, c.date.add_days(30)));

    // Switch to another club (even the old partner club!).
    let new_club = cand;
    c.extra.jobs.openings.push(fsw_core::career::extra::jobs::Opening {
        club: new_club,
        since: c.date,
        closes: c.date.add_days(14),
        approach: true,
        stage: Some(fsw_core::career::extra::jobs::Stage::Offered),
        answers: Vec::new(),
        wage: 50_000,
        years: 2,
        reply_on: None,
    });
    fsw_core::career::extra::jobs::take_job(&mut world, &mut c, &pack, new_club).unwrap();

    assert!(c.market.scouting.is_empty(), "legacy market.scouting cleared on club switch");
    assert!(c.scouting.partners.is_empty(), "old partner clubs cleared");
    assert!(c.scouting.ignored.is_empty(), "old ignored list cleared");
    assert!(c.scouting.heat.is_empty(), "old press heat cleared");
    assert_eq!(c.scouting.schools.level, 0, "old schools network reset");
    assert_eq!(c.scouting.philosophy, Philosophy::Balanced, "philosophy reset");
    assert!(!c.scouting.areas.is_empty(), "new club areas re-seeded");
    assert!(c.scouting.budget.total > 0, "new club budget re-seeded");
    assert!(recruit::knowledge(&world, &c, world.player(target).unwrap()) < 100, "old club 100% report does not carry over");
}

#[test]
fn poached_and_released_scouts_clean_up_watches_and_intel_expires() {
    let (_, mut world, mut c, club) = setup();
    network::ensure(&world, &mut c);
    let scout_ids = scouts(&world, club);
    assert!(scout_ids.len() >= 1);
    let sid = scout_ids[0];
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club)).unwrap().id;
    let rival = world.clubs.iter().find(|x| x.id != club).unwrap().id;
    let fix_id = c.season.fixtures.iter().find(|f| f.result.is_none()).unwrap().id;

    // Pending solo watch, joint watch, stuck entry, and trusted view for this scout.
    c.scouting.watches.push(scouting::Watch {
        player: target,
        fixture: fix_id,
        date: c.date.add_days(5),
        watcher: Watcher::Scout { id: sid },
        done: false,
        outcome: String::new(),
    });
    c.scouting.watches.push(scouting::Watch {
        player: target,
        fixture: fix_id,
        date: c.date.add_days(6),
        watcher: Watcher::Together { id: sid },
        done: false,
        outcome: String::new(),
    });
    c.scouting.stuck.insert(sid, c.date.add_days(7));
    c.scouting.trusted.insert(target, sid);

    // 1. Poach acceptance respects wage_room.
    let poach_id = 9001;
    c.scouting.intel.push(scouting::Intel {
        id: poach_id,
        date: c.date,
        kind: scouting::IntelKind::Poach,
        player: None,
        club: Some(rival),
        from: Some(sid),
        from_name: world.staff.iter().find(|s| s.id == sid).unwrap().person.full_name(),
        title: "Poach".into(),
        text: "Offer".into(),
        price: 10_000_000,
        open: true,
        outcome: String::new(),
        seen: false,
    });
    assert!(scouting::intel::answer(&mut world, &mut c, poach_id, true).is_err(), "cannot match wage over wage_room");

    // 2. Declining Poach moves scout, removes solo watch, downgrades Together -> Me, clears stuck/trusted.
    scouting::intel::answer(&mut world, &mut c, poach_id, false).unwrap();
    assert_eq!(world.staff.iter().find(|s| s.id == sid).unwrap().club_id, Some(rival));
    assert!(!c.scouting.watches.iter().any(|w| matches!(w.watcher, Watcher::Scout { id } if id == sid)));
    assert!(c.scouting.watches.iter().any(|w| matches!(w.watcher, Watcher::Me)));
    assert!(!c.scouting.stuck.contains_key(&sid));
    assert!(!c.scouting.trusted.contains_key(&target));

    // 3. Unanswered Poach, AgentOffer, and Tip expire cleanly.
    let agent_id = world.agents[0].id;
    let tip_id = 9002;
    c.scouting.intel.push(scouting::Intel {
        id: tip_id,
        date: c.date,
        kind: scouting::IntelKind::Tip,
        player: Some(target),
        club: None,
        from: Some(agent_id),
        from_name: "Shady Agent".into(),
        title: "Tip".into(),
        text: "Hot tip".into(),
        price: 5_000,
        open: true,
        outcome: String::new(),
        seen: false,
    });
    // Paying a tip must not store agent_id in Report.scout_id.
    scouting::intel::answer(&mut world, &mut c, tip_id, true).unwrap();
    let rep = c.recruit.reports.iter().find(|r| r.player_id == target).unwrap();
    assert_eq!(rep.scout_id, None, "paid tip must not collide agent ID with staff scout_id");

    // Unanswered tip & agent offer expire after 7 / 14 days; unanswered poach lets scout leave after 10 days.
    let offer_id = 9003;
    c.scouting.intel.push(scouting::Intel {
        id: offer_id,
        date: c.date.add_days(-15),
        kind: scouting::IntelKind::AgentOffer,
        player: Some(target),
        club: None,
        from: Some(agent_id),
        from_name: "Agent".into(),
        title: "Offer".into(),
        text: "Check him".into(),
        price: 0,
        open: true,
        outcome: String::new(),
        seen: false,
    });
    let expired_poach_id = 9004;
    if let Some(&sid2) = scout_ids.get(1) {
        c.scouting.intel.push(scouting::Intel {
            id: expired_poach_id,
            date: c.date.add_days(-10),
            kind: scouting::IntelKind::Poach,
            player: None,
            club: Some(rival),
            from: Some(sid2),
            from_name: world.staff.iter().find(|s| s.id == sid2).unwrap().person.full_name(),
            title: "Poach 2".into(),
            text: "Offer 2".into(),
            price: 5_000,
            open: true,
            outcome: String::new(),
            seen: false,
        });
        scouting::intel::daily(&mut world, &mut c);
        assert_eq!(world.staff.iter().find(|s| s.id == sid2).unwrap().club_id, Some(rival), "unanswered poach expires and scout leaves");
        assert!(!c.scouting.intel.iter().find(|i| i.id == expired_poach_id).unwrap().open);
    } else {
        scouting::intel::daily(&mut world, &mut c);
    }
    assert!(!c.scouting.intel.iter().find(|i| i.id == offer_id).unwrap().open, "old agent offer closes automatically");
}

#[test]
fn schools_intake_rolls_matching_stats_and_prevents_toggle_exploit() {
    let (pack, mut world, mut c, club) = setup();
    network::ensure(&world, &mut c);

    // Toggling level 3 without funded months gives 0 level bonus.
    network::set_schools(&mut c, 3).unwrap();
    let (extra_unfunded, lift_unfunded) = network::school_bonus(&c);
    assert_eq!((extra_unfunded, lift_unfunded), (0, 0), "unfunded schools level toggle gives no free bonus");

    // Simulate 6 funded months at level 2.
    c.scouting.schools.level = 2;
    c.scouting.schools.paid_year = c.season.year;
    c.scouting.schools.season_points = 12;
    let (extra_funded, lift_funded) = network::school_bonus(&c);
    assert!(extra_funded >= 1 && lift_funded >= 3, "funded schools network grants intake bonus");

    // Queue a GK find and a ST find for this year's intake, and run intake day.
    let year = fsw_core::career::academy::intake_year(&c);
    c.scouting.schools.finds.push(scouting::SchoolFind {
        name: "Sam Keeper".into(),
        age: 15,
        position: fsw_core::model::Position::GK,
        promise: 4,
        found: c.date,
        ready_for: year,
        joined: None,
    });
    c.scouting.schools.finds.push(scouting::SchoolFind {
        name: "Alex Striker".into(),
        age: 15,
        position: fsw_core::model::Position::ST,
        promise: 4,
        found: c.date,
        ready_for: year,
        joined: None,
    });
    c.date = fsw_core::career::academy::intake_date(year);
    fsw_core::career::academy::daily(&mut world, &mut c, &pack);

    let gk_id = c.scouting.schools.finds[0].joined.expect("GK find joined");
    let st_id = c.scouting.schools.finds[1].joined.expect("ST find joined");
    let gk = world.player(gk_id).unwrap();
    let st = world.player(st_id).unwrap();
    assert_eq!(gk.position, fsw_core::model::Position::GK);
    assert_eq!(st.position, fsw_core::model::Position::ST);
    assert_eq!(gk.club_id, Some(club));
    assert_eq!(st.club_id, Some(club));
    // GK must have real goalkeeping stats (reflexes/handling), while ST must have outfield stats (finishing) and low GK reflexes.
    assert!(gk.attributes.reflexes > gk.attributes.finishing, "GK find should have GK stats, not outfield stats");
    assert!(st.attributes.finishing > st.attributes.reflexes, "ST find should have outfield stats, not GK stats");
}

#[test]
fn references_complete_even_if_due_date_was_passed() {
    let (_, mut world, mut c, club) = setup();
    network::ensure(&world, &mut c);
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club)).unwrap().id;
    c.scouting.checks.insert(
        target,
        scouting::Checks {
            medical: None,
            references: Some(c.date.add_days(-2)),
            references_done: false,
        },
    );
    let k_before = c.recruit.knowledge.get(&target).copied().unwrap_or(0);
    scouting::work::daily(&mut world, &mut c);
    let k_after = c.recruit.knowledge.get(&target).copied().unwrap_or(0);
    assert!(c.scouting.checks[&target].references_done, "past-due references should complete");
    assert_eq!(k_after, k_before + 10);
    // Running again must not double-grant.
    scouting::work::daily(&mut world, &mut c);
    assert_eq!(c.recruit.knowledge.get(&target).copied().unwrap_or(0), k_after);
}

#[test]
fn releasing_a_scout_cancels_pending_watches() {
    let (_, mut world, mut c, club) = setup();
    network::ensure(&world, &mut c);
    let sid = scouts(&world, club)[0];
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club)).unwrap().id;
    let fix_id = c.season.fixtures.iter().find(|f| f.result.is_none()).unwrap().id;
    c.scouting.watches.push(scouting::Watch {
        player: target,
        fixture: fix_id,
        date: c.date.add_days(5),
        watcher: Watcher::Scout { id: sid },
        done: false,
        outcome: String::new(),
    });
    recruit::release_staff(&mut world, &mut c, sid).unwrap();
    assert!(!c.scouting.watches.iter().any(|w| matches!(w.watcher, Watcher::Scout { id } if id == sid)));
}

#[test]
fn loan_manager_is_not_an_assignable_scout() {
    let (_, mut world, mut c, club) = setup();
    let lm_id = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let mut lm = world.club_staff(club).next().unwrap().clone();
    lm.id = lm_id;
    lm.role = StaffRole::LoanManager;
    lm.club_id = Some(club);
    world.staff.push(lm);

    assert!(!scouting::people::is_scout(world.staff.iter().find(|s| s.id == lm_id).unwrap()));
    assert!(!recruit::view(&world, &c).scouts.iter().any(|s| s.id == lm_id));
    assert!(!view::scouts(&world, &c).iter().any(|s| s.profile.id == lm_id));
    let brief = Brief { position: None, min_age: None, max_age: None, max_value: None, max_wage: None, target: Target::Any };
    assert!(recruit::assign_days(&world, &mut c, lm_id, Focus::FreeAgents, brief, Some(30)).is_err());
}

#[test]
fn paused_abroad_stuck_and_match_scouts_are_not_billed_travel() {
    let (_, mut world, mut c, club) = setup();
    network::ensure(&world, &mut c);
    let scout_ids = scouts(&world, club);
    assert!(!scout_ids.is_empty());
    let home = world.club(club).unwrap().nation.clone();
    let foreign = world.nations.iter().find(|n| n.code != home).unwrap().code.clone();
    let brief = Brief { position: None, min_age: None, max_age: None, max_value: None, max_wage: None, target: Target::Any };

    // Exhaust the scouting budget so abroad_allowed == false.
    c.scouting.budget.spent = c.scouting.budget.total;
    assert!(!network::abroad_allowed(&c));

    // Move to a Monday so weekly() runs.
    c.date = c.date.next_weekday(0);

    // 1. Abroad scout paused by budget exhaustion costs £0.
    recruit::assign_days(&world, &mut c, scout_ids[0], Focus::Nation { code: foreign }, brief.clone(), Some(30)).unwrap();
    let spent_before = c.scouting.budget.spent;
    scouting::work::daily(&mut world, &mut c);
    assert_eq!(c.scouting.budget.spent, spent_before, "paused abroad scout must not be billed travel");

    // 2. Stuck home scout costs £0.
    let top = world.competitions.iter().find(|x| x.tier == Some(1)).unwrap().id;
    recruit::assign_days(&world, &mut c, scout_ids[0], Focus::Competition { id: top }, brief.clone(), Some(30)).unwrap();
    c.scouting.stuck.insert(scout_ids[0], c.date.add_days(5));
    scouting::work::daily(&mut world, &mut c);
    assert_eq!(c.scouting.budget.spent, spent_before, "stuck scout must not be billed travel");
    c.scouting.stuck.clear();

    // 3. One-off Focus::Match assignment costs £0 on weekly travel.
    if let Some(fix) = c.season.fixtures.iter().find(|f| f.result.is_none() && f.date > c.date && f.home != club && f.away != club) {
        let fid = fix.id;
        recruit::assign_days(&world, &mut c, scout_ids[0], Focus::Match { fixture: fid }, brief, None).unwrap();
        scouting::work::daily(&mut world, &mut c);
        assert_eq!(c.scouting.budget.spent, spent_before, "one-off match assignment must not be billed weekly travel");
    }
}

#[test]
fn focuses_require_scouts_and_monthly_schools_pause_when_budget_empty() {
    let (_, mut world, mut c, club) = setup();
    network::ensure(&world, &mut c);

    // Fire all scouts at the club.
    for s in world.staff.iter_mut().filter(|s| s.club_id == Some(club) && scouting::people::is_scout(s)) {
        s.club_id = None;
    }
    let focus: work::FocusInput = serde_json::from_value(serde_json::json!({
        "name": "Any striker", "position": "ST", "min_age": null, "max_age": 30, "max_fee": null,
        "max_wage": null, "min_now": null, "min_later": null, "nation": null, "foot": null
    }))
    .unwrap();
    work::save_focus(&world, &mut c, focus).unwrap();
    let known_before = c.recruit.knowledge.len();
    work::run_focuses(&world, &mut c);
    assert_eq!(c.recruit.knowledge.len(), known_before, "focuses must not discover players with 0 scouts");

    // Exhaust scouting budget and tick 1st of the month with schools level 2: must pause without going negative.
    network::set_schools(&mut c, 2).unwrap();
    c.scouting.budget.spent = c.scouting.budget.total;
    c.date = fsw_core::date::Date::new(c.date.year, c.date.month, 1);
    let spent_before = c.scouting.budget.spent;
    scouting::work::daily(&mut world, &mut c);
    assert_eq!(c.scouting.budget.spent, spent_before, "schools network must pause instead of driving budget negative");
    assert_eq!(c.scouting.schools.season_points, 0, "paused month must not grant schools funding points");

    // Non-trading seat cannot call trust or unignore.
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club)).unwrap().id;
    c.scouting.ignored.push(target);
    c.seat.manager = false;
    c.seat.director = false;
    work::unignore(&mut c, target);
    assert!(c.scouting.ignored.contains(&target), "non-trading seat cannot unignore");
    assert!(scouting::opinion::trust(&mut c, target, 1).is_err(), "non-trading seat cannot trust");
}

#[test]
fn targeted_scouting_and_second_look_are_timed_bounded_and_incremental() {
    let (_, mut world, mut c, club) = setup();
    network::ensure(&world, &mut c);
    let own_player = world.squad(club).next().unwrap().id;
    let targets: Vec<Id> = world
        .players
        .iter()
        .filter(|p| p.club_id.is_some_and(|x| x != club) && recruit::knowledge(&world, &c, p) <= 25)
        .take(20)
        .map(|p| p.id)
        .collect();
    assert!(targets.len() >= 10);

    // Own player rejected.
    assert!(fsw_core::career::market::scout(&world, &mut c, own_player).is_err());

    // Non-trading seat rejected.
    c.seat.manager = false;
    c.seat.director = false;
    assert!(fsw_core::career::market::scout(&world, &mut c, targets[0]).is_err());
    c.seat.manager = true;

    // second_look is timed (no Day-1 instant knowledge jump) and cannot be spammed.
    let k0 = recruit::knowledge(&world, &c, world.player(targets[0]).unwrap());
    work::second_look(&world, &mut c, targets[0]).unwrap();
    assert_eq!(recruit::knowledge(&world, &c, world.player(targets[0]).unwrap()), k0, "second_look must not grant instant knowledge");
    assert!(work::second_look(&world, &mut c, targets[0]).is_err(), "cannot spam second_look while already pending");

    // Advance past due date: knowledge rises incrementally (<100 from <=25), opinion filed, pending queue pruned.
    let due = c.market.scouting.iter().find(|r| r.player_id == targets[0]).unwrap().ready;
    c.date = due;
    recruit::daily(&world, &mut c);
    let k1 = recruit::knowledge(&world, &c, world.player(targets[0]).unwrap());
    assert!(k1 > k0 && k1 < 100, "targeted check must gain incremental knowledge (got {k0} -> {k1})");
    assert!(c.market.scouting.is_empty(), "completed targeted check must be pruned from market.scouting");

    // Concurrency cap: 3 pending checks per available scout.
    let scout_count = world.club_staff(club).filter(|s| scouting::people::is_scout(s)).count();
    let cap = scout_count * 3;
    let mut queued = 0;
    for &pid in &targets[1..] {
        if queued < cap {
            fsw_core::career::market::scout(&world, &mut c, pid).unwrap();
            queued += 1;
        } else {
            assert!(fsw_core::career::market::scout(&world, &mut c, pid).is_err(), "must enforce targeted scouting concurrency cap");
            break;
        }
    }

    // With 0 scouts, market::scout and second_look are rejected.
    c.market.scouting.clear();
    for s in world.staff.iter_mut().filter(|s| s.club_id == Some(club) && scouting::people::is_scout(s)) {
        s.club_id = None;
    }
    assert!(fsw_core::career::market::scout(&world, &mut c, targets[1]).is_err());
    assert!(work::second_look(&world, &mut c, targets[1]).is_err());
}

#[test]
fn targeted_scouting_abroad_charges_travel_and_respects_budget_pause() {
    let (_, mut world, mut c, club) = setup();
    network::ensure(&world, &mut c);
    let home = world.club(club).unwrap().nation.clone();
    let foreign_nation = world.nations.iter().find(|n| n.code != home).unwrap().code.clone();

    // Place a player at a foreign-nation club (or foreign free agent).
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club)).unwrap().id;
    let target_club = world.player(target).unwrap().club_id.unwrap();
    world.clubs.iter_mut().find(|x| x.id == target_club).unwrap().nation = foreign_nation;

    let left_before = network::left(&c);
    let bal_before = world.club(club).unwrap().finances.balance;
    fsw_core::career::market::scout(&world, &mut c, target).unwrap();
    let spent = left_before - network::left(&c);
    assert!(spent > 0, "abroad targeted check must immediately charge scouting budget");

    // Next scouting::daily flushes deferred spend to club balance & ledger.
    scouting::daily(&mut world, &mut c);
    assert_eq!(world.club(club).unwrap().finances.balance, bal_before - spent);
    assert_eq!(c.scouting.unsettled_spend, 0);

    // Exhaust scouting budget: abroad targeted check must now be rejected.
    let target2 = world.players.iter().find(|p| p.club_id == Some(target_club) && p.id != target).unwrap().id;
    c.scouting.budget.spent = c.scouting.budget.total;
    assert!(fsw_core::career::market::scout(&world, &mut c, target2).is_err(), "abroad targeted scout blocked when budget spent");
}
