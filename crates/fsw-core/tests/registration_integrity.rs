//! Regression tests for squad registration and eligibility integrity (PR 1):
//! - Reserve-squad registration bypass closed (over-21 Reserve/Youth players cannot play senior matches;
//!   promoting over-21 Reserve players while closed puts them in `left_out`; `develop::move_squad` unified).
//! - Season-anchored U21 birth-year cutoff (mid-season birthdays never trigger involuntary deregistration).
//! - 1-for-1 closed-window injury replacement slots with anti-cycling.
//! - Quota-aware atomic delegated registration swaps (and direct registration when space exists).
//! - Registration UI fixes (max_number cap, foreign-cap-only summary note, Reserve squad label).

use fsw_core::career::duties::{self, Duty, Holder, Mode};
use fsw_core::career::extra::{develop, registration};
use fsw_core::career::{self, academy, sheets, Career, FixtureKind, FixtureResult, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Contract, ContractTerms, Id, Loan, LoanClauses, Player, Position, SquadRole, World};
use fsw_core::{generate, Pack};
use serde_json::json;

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn close_registration(world: &mut World, c: &mut Career) {
    c.date = Date::new(c.season.year, 9, 10);
    world.meta.current_date = Some(c.date);
    let me = c.club_id;
    if let Some(f) = c.season.fixtures.iter_mut().find(|f| f.kind == FixtureKind::League && (f.home == me || f.away == me)) {
        f.result = Some(FixtureResult {
            home_goals: 1,
            away_goals: 0,
            extra_time: false,
            penalties: None,
            goals: vec![],
            attendance: 20_000,
            away_attendance: 1_000,
            stats: None,
            players: vec![],
            events: vec![],
            formations: None,
        });
    }
    assert!(!registration::open(c), "registration must be closed after first league match outside a window");
}

fn clone_player(template: &Player, id: Id, club: Id, squad: SquadRole, pos: Position, ability: u8, nation: &str, trained_in: Option<&str>, birth: Date) -> Player {
    let mut p = template.clone();
    p.id = id;
    p.club_id = Some(club);
    p.loan = None;
    p.squad = squad;
    p.position = pos;
    p.ability = ability;
    p.person.birth_date = birth;
    p.person.nationality = nation.to_string();
    p.person.identity = Default::default();
    p.record.youth_club = None;
    p.record.trained_in = trained_in.map(|s| s.to_string());
    p.contract = Some(Contract {
        wage_weekly: 5_000,
        expires: Date::new(2030, 6, 30),
        squad_number: None,
        release_clause: None,
        terms: ContractTerms::default(),
    });
    p
}

#[test]
fn reserve_demotion_cannot_bypass_senior_registration_and_move_squad_is_unified() {
    let (_pack, mut world, mut c) = setup(401, 1);
    let me = c.club_id;
    let opp = world.clubs.iter().find(|k| k.id != me && k.tier == 1).unwrap().id;
    let comp = world.club(me).unwrap().competition_id;
    close_registration(&mut world, &mut c);

    // Pick a star over-21 senior player and put him in a fixed first-team lineup slot.
    let star_id = world
        .squad(me)
        .filter(|p| registration::needs_place_for_season(p, c.season.year) && p.position != Position::GK)
        .max_by_key(|p| p.ability)
        .unwrap()
        .id;
    if let Some(cs) = c.clubs.get_mut(&me) {
        cs.tactic.auto_select = false;
        let slots = cs.tactic.slots().len();
        cs.tactic.lineup = vec![None; slots];
        cs.tactic.lineup[1] = Some(star_id);
        cs.tactic.bench = vec![star_id];
    }

    // Move to Reserve via `develop::run("move_squad")` — must mirror `academy::move_player_squad`
    // (strip stale lineup/bench + trigger demotion mood drop).
    let mood_before = c.talk.mood(star_id);
    develop::run(&mut world, &mut c, "move_squad", &json!({ "player": star_id, "to": "reserve" })).unwrap();
    assert_eq!(world.player(star_id).unwrap().squad, SquadRole::Reserve);
    assert!(c.talk.mood(star_id) < mood_before, "develop::move_squad must trigger demotion morale fallout");
    assert!(!c.clubs[&me].tactic.lineup.contains(&Some(star_id)), "stale first-team lineup slot must be cleared");
    assert!(!c.clubs[&me].tactic.bench.contains(&star_id), "stale first-team bench entry must be cleared");

    // Run daily registration tick: star is NOT in `left_out` (he's Reserve), yet MUST NOT be selectable
    // for senior matches even if forced back into a fixed lineup!
    registration::daily(&world, &mut c);
    assert!(!c.extra.registration.left_out.contains(&star_id));
    assert!(!sheets::available_for_senior(&c, world.player(star_id).unwrap()));
    c.clubs.get_mut(&me).unwrap().tactic.lineup[1] = Some(star_id);
    let sheet = sheets::build_sheet_vs(&world, &c, me, false, Some((opp, true, comp)));
    assert!(
        sheet.starters.iter().chain(&sheet.bench).all(|p| p.id != star_id),
        "over-21 Reserve player must never appear on a senior match sheet"
    );
    // However, he remains available for youth/U21 fixtures.
    assert!(sheets::available_for_youth(&c, star_id));

    // A U21 Reserve player MUST still be eligible for senior matches.
    let template = world.player(star_id).unwrap().clone();
    let u21_res_id = world.players.iter().map(|p| p.id).max().unwrap() + 1;
    let u21_birth = Date::new(c.season.year - 19, 5, 10);
    world.players.push(clone_player(&template, u21_res_id, me, SquadRole::Reserve, Position::ST, 95, "ENG", Some("ENG"), u21_birth));
    assert!(sheets::available_for_senior(&c, world.player(u21_res_id).unwrap()));

    // Promoting the over-21 Reserve player back to Senior while registration is CLOSED must
    // park him in `left_out` instead of sneaking him onto the registered list.
    let reg_before = registration::count(&world, &c).registered;
    academy::move_player_squad(&mut world, &mut c, star_id, SquadRole::Senior).unwrap();
    assert!(c.extra.registration.left_out.contains(&star_id), "over-21 promoted while closed must be left out");
    assert_eq!(registration::count(&world, &c).registered, reg_before, "registered count must not increase while closed");
    assert!(!sheets::available_for_senior(&c, world.player(star_id).unwrap()));

    // Loaned player must be rejected by `develop::run("move_squad")`.
    let loan_id = world.squad(me).find(|p| p.id != star_id && p.squad == SquadRole::Senior).unwrap().id;
    world.players.iter_mut().find(|p| p.id == loan_id).unwrap().loan = Some(Loan {
        parent_id: opp,
        until: Date::new(c.season.year + 1, 6, 30),
        wage_pct: 50,
        option_to_buy: None,
        clauses: LoanClauses::default(),
    });
    assert!(
        develop::run(&mut world, &mut c, "move_squad", &json!({ "player": loan_id, "to": "reserve" })).is_err(),
        "develop::move_squad must reject players currently on loan"
    );
}

#[test]
fn mid_season_birthday_does_not_trigger_involuntary_deregistration() {
    let (_pack, mut world, mut c) = setup(402, 1);
    let me = c.club_id;
    let nation = world.club_nation(me).to_string();
    let template = world.squad(me).next().unwrap().clone();
    let base_id = world.players.iter().map(|p| p.id).max().unwrap() + 100;

    // Build an exact 25-man over-21 registered squad (10 HG, 15 non-HG) + 1 U21 player born in the
    // cutoff year (`season.year - 21`) whose 22nd birthday falls on October 15 of the season.
    world.players.retain(|p| p.club_id != Some(me));
    let adult = Date::new(c.season.year - 25, 4, 1);
    for i in 0..25u32 {
        let pos = if i == 0 { Position::GK } else { Position::CM };
        let hg = if i < 10 { Some(nation.as_str()) } else { Some("FRA") };
        world.players.push(clone_player(&template, base_id + i, me, SquadRole::Senior, pos, 70 + (i as u8 % 10), &nation, hg, adult));
    }
    let birthday_kid_id = base_id + 50;
    // Born Jan 15 of the cutoff year (`season.year - 21`): age 21 in July/Sep, turns 22 on Jan 15 of the same season!
    let cutoff_birth = Date::new(c.season.year - registration::FREE_AGE() as i32, 1, 15);
    world.players.push(clone_player(&template, birthday_kid_id, me, SquadRole::Senior, Position::ST, 80, &nation, Some(&nation), cutoff_birth));

    // In September (age 21 before birthday): 25 registered, kid is exempt.
    close_registration(&mut world, &mut c);
    registration::daily(&world, &mut c);
    assert_eq!(registration::count(&world, &c).registered, 25);
    assert!(c.extra.registration.left_out.is_empty());

    // Advance past his 22nd birthday into February of the same season (live age is now 22 > FREE_AGE).
    c.date = Date::new(c.season.year + 1, 2, 10);
    world.meta.current_date = Some(c.date);
    assert!(world.age(&world.player(birthday_kid_id).unwrap().person) > registration::FREE_AGE());
    registration::daily(&world, &mut c);

    assert!(c.extra.registration.left_out.is_empty(), "mid-season birthday must not cause involuntary deregistration");
    assert_eq!(registration::count(&world, &c).registered, 25);
    assert!(sheets::available_for_senior(&c, world.player(birthday_kid_id).unwrap()));
}

#[test]
fn closed_window_injury_replacement_is_strictly_one_for_one_and_no_cycling() {
    let (_pack, mut world, mut c) = setup(403, 1);
    let me = c.club_id;
    let nation = world.club_nation(me).to_string();
    let template = world.squad(me).next().unwrap().clone();
    let base_id = world.players.iter().map(|p| p.id).max().unwrap() + 100;

    // 27 over-21 homegrown seniors -> 25 registered, 2 left out (weakest two).
    world.players.retain(|p| p.club_id != Some(me));
    let adult = Date::new(c.season.year - 26, 2, 1);
    for i in 0..27u32 {
        world.players.push(clone_player(&template, base_id + i, me, SquadRole::Senior, Position::CM, 50 + i as u8, &nation, Some(&nation), adult));
    }
    close_registration(&mut world, &mut c);
    registration::daily(&world, &mut c);
    assert_eq!(c.extra.registration.left_out.len(), 2);
    let left_out: Vec<Id> = c.extra.registration.left_out.iter().copied().collect();
    let reg_a = base_id + 10;
    let reg_b = base_id + 11;

    // 1) A 60+ day injury on an already-left-out player unlocks ZERO replacement slots.
    c.players.entry(left_out[0]).or_default().injury_days = 90;
    assert!(registration::set(&world, &mut c, left_out[1], true).is_err(), "injured left-out player must not unlock registration");
    assert!(registration::set(&world, &mut c, left_out[0], false).is_err(), "already left-out player cannot be deregistered again for a slot");
    assert_eq!(c.extra.registration.injury_slots, 0);

    // 2) Even an injured REGISTERED player who has NOT been deregistered unlocks ZERO slots
    // (free a room artificially by setting a 24-man registered squad first).
    c.extra.registration.left_out.insert(reg_b);
    c.players.entry(reg_a).or_default().injury_days = 75;
    assert!(
        registration::set(&world, &mut c, left_out[1], true).is_err(),
        "having an injured registered player must not allow registering without deregistering them first"
    );

    // 3) Deregistering `reg_a` (75 days injured) unlocks EXACTLY 1 replacement slot.
    registration::set(&world, &mut c, reg_a, false).unwrap();
    assert_eq!(c.extra.registration.injury_slots, 1);
    // Cannot re-register `reg_a` while window is closed (anti-cycling).
    assert!(registration::set(&world, &mut c, reg_a, true).is_err());
    // Can register ONE replacement (`left_out[1]`).
    registration::set(&world, &mut c, left_out[1], true).unwrap();
    assert_eq!(c.extra.registration.injury_slots, 0);
    // Cannot register a SECOND player (`reg_b`) even though squad has room (24 < 25)!
    assert!(
        registration::set(&world, &mut c, reg_b, true).is_err(),
        "second closed-window registration must be blocked after the 1-for-1 slot is spent"
    );
}

#[test]
fn delegated_registration_respects_quotas_and_executes_atomic_swaps() {
    let (pack, mut world, mut c) = setup(404, 1);
    let me = c.club_id;
    let comp = world.club(me).unwrap().competition_id;
    let nation = world.club_nation(me).to_string();
    let template = world.squad(me).next().unwrap().clone();
    let base_id = world.players.iter().map(|p| p.id).max().unwrap() + 100;

    // Enforce 25-man cap, 8 HG min, and 3-foreign cap.
    if let Some(k) = world.competitions.iter_mut().find(|k| k.id == comp) {
        k.record.rules.squad_limit = Some(25);
        k.record.rules.homegrown_min = Some(8);
        k.record.rules.foreign_limit = Some(3);
    }

    // Build squad: 1 GK (HG, ab 75), 7 weak HG outfielders (ab 55), 14 strong domestic non-HG (ab 82),
    // 3 strong foreign players (ab 85), plus 1 left-out foreign player (ab 70) who is better than the
    // 55-ability HG players but CANNOT replace them (would violate BOTH HG min and foreign cap!).
    world.players.retain(|p| p.club_id != Some(me));
    let adult = Date::new(c.season.year - 25, 3, 1);
    let gk_id = base_id;
    world.players.push(clone_player(&template, gk_id, me, SquadRole::Senior, Position::GK, 75, &nation, Some(&nation), adult));
    let mut weak_hg_ids = Vec::new();
    for i in 0..7u32 {
        let id = base_id + 1 + i;
        weak_hg_ids.push(id);
        world.players.push(clone_player(&template, id, me, SquadRole::Senior, Position::CB, 55, &nation, Some(&nation), adult));
    }
    for i in 0..14u32 {
        world.players.push(clone_player(&template, base_id + 10 + i, me, SquadRole::Senior, Position::CM, 82, &nation, Some("FRA"), adult));
    }
    for i in 0..3u32 {
        world.players.push(clone_player(&template, base_id + 30 + i, me, SquadRole::Senior, Position::ST, 85, "BRA", Some("BRA"), adult));
    }
    let foreign_out_id = base_id + 40;
    world.players.push(clone_player(&template, foreign_out_id, me, SquadRole::Senior, Position::ST, 70, "ARG", Some("ARG"), adult));
    c.extra.registration.left_out.clear();
    c.extra.registration.left_out.insert(foreign_out_id);

    // Direct `swap` of incompatible pair must fail AND roll back so neither player is left out.
    assert!(registration::swap(&world, &mut c, foreign_out_id, Some(weak_hg_ids[0])).is_err());
    assert!(registration::eligible(&c, weak_hg_ids[0]), "failed swap must roll back deregistration");
    assert!(!registration::eligible(&c, foreign_out_id));

    // Pick a real staff candidate for Duty::Registration (e.g. AssistantManager / DoF / LoanManager).
    let staff_holder = duties::candidates(&world, &c, Duty::Registration)
        .into_iter()
        .find(|h| *h != Holder::Me)
        .expect("club has a staff candidate for Duty::Registration");
    duties::apply(&mut world, &mut c, duties::Change::Assign { duty: Duty::Registration, holder: staff_holder }).unwrap();
    duties::apply(&mut world, &mut c, duties::Change::Mode { duty: Duty::Registration, mode: Mode::Quiet }).unwrap();
    assert!(duties::delegated(&c, Duty::Registration));

    // Advance on a Saturday (`weekday() == 5`) while registration is open so `duties::squad::registration` runs.
    let mut sat = Date::new(c.season.year, 7, 15);
    while sat.weekday() != 5 {
        sat = sat.add_days(1);
    }
    c.date = sat;
    world.meta.current_date = Some(c.date);
    c.season.fixtures.retain(|f| f.date != sat || (f.home != me && f.away != me));
    let _ = career::advance_day(&mut world, &mut c, &pack);
    for id in &weak_hg_ids {
        assert!(registration::eligible(&c, *id), "staff must not deregister quota-protected HG player {id}");
    }
    assert!(!registration::eligible(&c, foreign_out_id));

    // Now add a stronger HG player (ab 80) in `left_out`, switch to Ask mode, and verify approving
    // the proposal performs the FULL atomic swap (drops weak HG AND registers strong HG).
    let strong_hg_id = world.players.iter().map(|p| p.id).max().unwrap() + 1;
    world.players.push(clone_player(&template, strong_hg_id, me, SquadRole::Senior, Position::CB, 80, &nation, Some(&nation), adult));
    c.extra.registration.left_out.insert(strong_hg_id);
    duties::apply(&mut world, &mut c, duties::Change::Mode { duty: Duty::Registration, mode: Mode::Ask }).unwrap();
    c.duties.proposals.clear();
    let next_sat = sat.add_days(7);
    c.date = next_sat;
    world.meta.current_date = Some(c.date);
    c.season.fixtures.retain(|f| f.date != next_sat || (f.home != me && f.away != me));
    let _ = career::advance_day(&mut world, &mut c, &pack);
    let prop_id = c
        .duties
        .proposals
        .iter()
        .find(|p| p.duty == Duty::Registration)
        .expect("staff should propose swapping in strong HG player")
        .id;
    duties::apply(&mut world, &mut c, duties::Change::Approve { id: prop_id }).unwrap();
    assert!(registration::eligible(&c, strong_hg_id), "approving swap proposal must register strong HG player");
    assert!(
        weak_hg_ids.iter().any(|id| !registration::eligible(&c, *id)),
        "approving swap proposal must deregister one weak HG player"
    );
    assert!(registration::problem(&world, &c).is_none());

    // Direct registration when an open slot exists (deregister one domestic non-HG so 24/25 registered).
    let dom_id = base_id + 10;
    registration::set(&world, &mut c, dom_id, false).unwrap();
    let extra_hg_id = world.players.iter().map(|p| p.id).max().unwrap() + 1;
    world.players.push(clone_player(&template, extra_hg_id, me, SquadRole::Senior, Position::CM, 88, &nation, Some(&nation), adult));
    c.extra.registration.left_out.insert(extra_hg_id);
    duties::apply(&mut world, &mut c, duties::Change::Mode { duty: Duty::Registration, mode: Mode::Quiet }).unwrap();
    let reg_count_before = registration::count(&world, &c).registered;
    let third_sat = next_sat.add_days(7);
    c.date = third_sat;
    world.meta.current_date = Some(c.date);
    c.season.fixtures.retain(|f| f.date != third_sat || (f.home != me && f.away != me));
    let _ = career::advance_day(&mut world, &mut c, &pack);
    assert!(registration::eligible(&c, extra_hg_id), "staff should register best_out directly into open slot");
    assert_eq!(registration::count(&world, &c).registered, reg_count_before + 1, "direct registration must not drop another player");
}

#[test]
fn registration_ui_respects_max_number_foreign_only_note_and_reserve_label() {
    let (_pack, mut world, mut c) = setup(405, 3);
    let me = c.club_id;
    let comp = world.club(me).unwrap().competition_id;
    if let Some(k) = world.competitions.iter_mut().find(|k| k.id == comp) {
        k.record.rules.squad_limit = None;
        k.record.rules.foreign_limit = Some(4);
        k.record.rules.registration.max_squad_number = Some(40);
    }

    // Ensure at least one Reserve player exists at the club.
    let res_id = world.squad(me).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    world.players.iter_mut().find(|p| p.id == res_id).unwrap().squad = SquadRole::Reserve;

    let page = registration::page(&world, &c);
    let json_str = serde_json::to_string(&page).unwrap();
    assert!(!json_str.contains("so everyone is registered"), "foreign-cap-only league must not claim everyone is registered");
    assert!(json_str.contains("foreign players are capped"), "foreign-cap-only league should explain foreign cap");
    assert!(json_str.contains("Shirt number (1-40)"), "shirt number input must use max_number (40)");
    assert!(json_str.contains("\"Reserve\""), "Squad Numbers tab must label Reserve players as Reserve");

    // Command `set_number` must reject > max_number (40) instead of clamping to 99 or 1.
    let senior_id = world.squad(me).find(|p| p.squad == SquadRole::Senior && p.contract.is_some()).unwrap().id;
    assert!(registration::run(&mut world, &mut c, "set_number", &json!({ "player": senior_id, "number": 45 })).is_err());
    assert!(registration::run(&mut world, &mut c, "set_number", &json!({ "player": senior_id, "number": 0 })).is_err());
    assert!(registration::run(&mut world, &mut c, "set_number", &json!({ "player": senior_id, "number": 40 })).is_ok());
}
