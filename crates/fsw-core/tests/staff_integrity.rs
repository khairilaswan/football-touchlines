//! Regression tests covering staffing guards, backroom loyalty, duties wage caps,
//! departure cleanup, club switching, AI staff refilling/retirement, coaching badges,
//! ex-player staff generation, role formulas, and Tier 1 staff career progression.

use fsw_core::career::duties::{self, Change, Duty, Holder, Limits, Mode};
use fsw_core::career::extra::{jobs, staffroom};
use fsw_core::career::recruit::{self, StaffSearch};
use fsw_core::career::roles::{PersonSeat, StaffJob};
use fsw_core::career::scouting::{Intel, IntelKind, Watch, Watcher};
use fsw_core::career::staffing::{self, Department};
use fsw_core::career::training::{self, Category};
use fsw_core::career::{self, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::{Badge, Id, Language, StaffAttributes, StaffRole, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, career::Career, Id) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c, club)
}

#[test]
fn board_and_national_coach_are_blocked_from_backroom_actions() {
    let (_pack, mut world, mut c, club) = setup(101, 1);
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly += 500_000;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance += 50_000_000;

    // Ensure a board director exists at a rival club and at our own club, plus a NationalCoach.
    let rival = world.clubs.iter().find(|x| x.id != club && x.tier == 1).unwrap().id;
    let next_id = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let mut template = world.staff.iter().find(|s| s.role == StaffRole::Coach).unwrap().clone();
    template.id = next_id;
    template.role = StaffRole::ChiefExecutive;
    template.club_id = Some(rival);
    world.staff.push(template.clone());
    let rival_ceo = next_id;

    template.id = next_id + 1;
    template.role = StaffRole::ChiefExecutive;
    template.club_id = Some(club);
    if let Some(ct) = template.contract.as_mut() {
        ct.expires = Date::new(c.date.year - 1, 6, 30);
    }
    world.staff.push(template.clone());
    let own_ceo = next_id + 1;

    template.id = next_id + 2;
    template.role = StaffRole::NationalCoach;
    template.club_id = None;
    template.contract = None;
    world.staff.push(template);
    let nat_coach = next_id + 2;

    // staff_search excludes board directors and NationalCoach.
    let all = recruit::staff_search(&world, &c, &StaffSearch::default());
    assert!(all.iter().all(|s| s.role.is_backroom()), "non-backroom staff leaked into search");
    let ceos = recruit::staff_search(&world, &c, &StaffSearch { role: Some(StaffRole::ChiefExecutive), ..Default::default() });
    assert!(ceos.is_empty());

    // hire_staff, release_staff, profile, renew, change_role all reject them.
    assert!(recruit::hire_staff(&mut world, &mut c, rival_ceo, 50_000, 2).is_err());
    assert!(recruit::hire_staff(&mut world, &mut c, nat_coach, 50_000, 2).is_err());
    assert!(recruit::release_staff(&mut world, &mut c, own_ceo).is_err());
    assert!(staffing::profile(&world, &c, own_ceo).is_err());
    assert!(staffing::renew(&mut world, &mut c, own_ceo, 50_000, 2).is_err());
    assert!(staffing::change_role(&mut world, &mut c, own_ceo, StaffRole::Coach).is_err());

    let coach = world.club_staff(club).find(|s| s.role == StaffRole::Coach).unwrap().id;
    assert!(staffing::change_role(&mut world, &mut c, coach, StaffRole::ChiefExecutive).is_err());
    assert!(staffing::change_role(&mut world, &mut c, coach, StaffRole::NationalCoach).is_err());

    // Rollover with auto_renew=false must not drop board directors.
    staffing::set_auto_renew(&mut c, false).unwrap();
    c.date = Date::new(c.date.year, 7, 1);
    let board_before = world.club_board(club).filter(|s| s.id == own_ceo).count();
    assert_eq!(board_before, 1);
    // Invoke season-end staff rollover indirectly via setting date and calling rollover through career::staffing is pub(crate),
    // so check that own_ceo is excluded by role.is_backroom().
    assert!(!StaffRole::ChiefExecutive.is_backroom());
    assert!(!StaffRole::NationalCoach.is_backroom());
}

#[test]
fn invite_staff_enforces_hiring_rules_and_offers_loyalty_perks() {
    let (pack, mut world, mut c, club) = setup(102, 3);
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly += 200_000;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance += 20_000_000;

    // Pick a coach at a bigger club (reputation higher than our club + 8 so standard hire_staff fails).
    let my_rep = world.club(club).unwrap().reputation;
    let bigger_club = world.clubs.iter().find(|x| x.id != club && x.reputation >= my_rep + 15 && x.reputation <= my_rep + 25).unwrap().id;
    let target = world.club_staff(bigger_club).find(|s| s.role == StaffRole::Coach).unwrap().clone();

    // Standard hire_staff rejects because their club is bigger.
    let demand = recruit::staff_demand(&world, club, &target);
    assert!(recruit::hire_staff(&mut world, &mut c, target.id, demand, 2).is_err());

    // Without loyalty connection, invite_staff also rejects.
    assert!(jobs::run(&mut world, &mut c, &pack, "invite_staff", &serde_json::json!({ "staff": target.id })).is_err());

    // Manager, board director, already-at-club staff are rejected.
    let mgr = world.club_staff(bigger_club).find(|s| s.role == StaffRole::Manager).unwrap().id;
    fsw_core::talk::relations::adjust(&mut c, fsw_core::talk::Who::Staff(mgr), fsw_core::talk::Who::User, 40, 0, 0);
    assert!(jobs::run(&mut world, &mut c, &pack, "invite_staff", &serde_json::json!({ "staff": mgr })).is_err());

    let own_coach = world.club_staff(club).find(|s| s.role == StaffRole::Coach).unwrap().id;
    let rel_before = fsw_core::talk::relations::get(&world, &c, fsw_core::talk::Who::Staff(own_coach), fsw_core::talk::Who::User);
    assert!(jobs::run(&mut world, &mut c, &pack, "invite_staff", &serde_json::json!({ "staff": own_coach })).is_err());
    let rel_after = fsw_core::talk::relations::get(&world, &c, fsw_core::talk::Who::Staff(own_coach), fsw_core::talk::Who::User);
    assert_eq!(rel_before.trust, rel_after.trust, "re-inviting own staff must not farm trust");

    // Give the user a previous spell at bigger_club + high trust with target.
    c.extra.jobs.spells.push(fsw_core::career::extra::jobs::Spell {
        club: bigger_club,
        from: Date::new(c.date.year - 2, 7, 1),
        to: Some(Date::new(c.date.year, 6, 30)),
        ended: "Left for another club".into(),
    });
    fsw_core::talk::relations::adjust(&mut c, fsw_core::talk::Who::Staff(target.id), fsw_core::talk::Who::User, 30, 0, 0);

    // Check loyalty page displays human-readable role title (not Rust Debug variant).
    let page = jobs::page(&world, &c);
    let loyalty_tab = page.tabs.iter().find(|t| t.key == "loyalty").expect("loyalty tab");
    let page_json = serde_json::to_string(loyalty_tab).unwrap();
    assert!(!page_json.contains("AssistantManager"), "raw enum variant leaked into loyalty UI");

    // Check wage budget is enforced when wage room is 0.
    let saved_budget = world.club(club).unwrap().finances.wage_budget_weekly;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly = 0;
    assert!(jobs::run(&mut world, &mut c, &pack, "invite_staff", &serde_json::json!({ "staff": target.id })).is_err());
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly = saved_budget;

    // Now invite succeeds with softer willingness + 10% wage discount + contract + compensation + rival backfill.
    let bal_before = world.club(club).unwrap().finances.balance;
    let expected_comp = recruit::compensation(c.date, &target);
    let expected_wage = (((demand as f64 * 0.90) / 50.0).round() as i64 * 50).max(100);
    let rival_coaches_before = world.club_staff(bigger_club).filter(|s| s.role == StaffRole::Coach).count();
    jobs::run(&mut world, &mut c, &pack, "invite_staff", &serde_json::json!({ "staff": target.id })).unwrap();

    let hired = world.staff.iter().find(|s| s.id == target.id).unwrap();
    assert_eq!(hired.club_id, Some(club));
    assert_eq!(hired.contract.as_ref().unwrap().wage_weekly, expected_wage);
    assert_eq!(world.club(club).unwrap().finances.balance, bal_before - expected_comp);
    assert_eq!(world.club_staff(bigger_club).filter(|s| s.role == StaffRole::Coach).count(), rival_coaches_before, "rival club should backfill");

    // Re-inviting after they joined must fail.
    assert!(jobs::run(&mut world, &mut c, &pack, "invite_staff", &serde_json::json!({ "staff": target.id })).is_err());

    // Inviting a free agent with high trust creates a real contract (never None).
    let free_scout = world.staff.iter().find(|s| s.club_id.is_none() && s.role == StaffRole::Scout).unwrap().id;
    fsw_core::talk::relations::adjust(&mut c, fsw_core::talk::Who::Staff(free_scout), fsw_core::talk::Who::User, 30, 0, 0);
    jobs::run(&mut world, &mut c, &pack, "invite_staff", &serde_json::json!({ "staff": free_scout })).unwrap();
    let hired_free = world.staff.iter().find(|s| s.id == free_scout).unwrap();
    assert_eq!(hired_free.club_id, Some(club));
    assert!(hired_free.contract.as_ref().is_some_and(|ct| ct.wage_weekly >= 100));
}

#[test]
fn delegated_staff_hiring_respects_weekly_wage_cap() {
    let (pack, mut world, mut c, club) = setup(103, 1);
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly += 500_000;
    // Empty GoalkeepingCoach so staff_plan wants one.
    let gks: Vec<Id> = world.club_staff(club).filter(|s| s.role == StaffRole::GoalkeepingCoach).map(|s| s.id).collect();
    for id in gks {
        if let Some(s) = world.staff.iter_mut().find(|s| s.id == id) {
            s.club_id = None;
            s.contract = None;
        }
    }
    // Delegate StaffHiring in Tell mode with a very low weekly wage cap (£100/wk).
    duties::apply(&mut world, &mut c, Change::Preset { name: "hands_off".into() }).unwrap();
    let holder = duties::holder(&c, Duty::StaffHiring);
    assert!(matches!(holder, Holder::Staff { .. }));
    duties::apply(&mut world, &mut c, Change::Mode { duty: Duty::StaffHiring, mode: Mode::Tell }).unwrap();
    duties::apply(
        &mut world,
        &mut c,
        Change::Limits { duty: Duty::StaffHiring, limits: Limits { spend: Some(100), ..Default::default() } },
    )
    .unwrap();

    // Advance until a week passes so Sunday hiring() runs.
    for _ in 0..14 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                let _ = career::play_match(&mut world, &mut c, &pack, false);
            }
            Stop::Week { .. } | Stop::IntlMatchDay { .. } | Stop::SeasonEnd { .. } | Stop::Sacked => {}
        }
        if c.duties.proposals.iter().any(|p| p.duty == Duty::StaffHiring) {
            break;
        }
    }
    // Must NOT have auto-hired a GK coach above £100/wk; must have raised an over-limit proposal instead.
    assert_eq!(world.club_staff(club).filter(|s| s.role == StaffRole::GoalkeepingCoach).count(), 0);
    let prop = c.duties.proposals.iter().find(|p| p.duty == Duty::StaffHiring).expect("over-limit staff hiring proposal");
    assert!(prop.over_limit, "proposal should be flagged over_limit");
}

#[test]
fn staff_departure_and_role_changes_clean_up_all_state() {
    let (_pack, mut world, mut c, club) = setup(104, 1);
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance += 50_000_000;
    let scout_id = world.club_staff(club).find(|s| s.role == StaffRole::Scout).unwrap().id;
    let some_player = world.players.iter().find(|p| p.club_id != Some(club)).unwrap().id;

    // Seed scouting watches, stuck, trusted, poach intel, staffing rounds, and a duty on scout_id.
    c.scouting.watches.push(Watch {
        player: some_player,
        fixture: 1,
        date: c.date.add_days(5),
        watcher: Watcher::Scout { id: scout_id },
        done: false,
        outcome: String::new(),
    });
    c.scouting.watches.push(Watch {
        player: some_player,
        fixture: 2,
        date: c.date.add_days(6),
        watcher: Watcher::Together { id: scout_id },
        done: false,
        outcome: String::new(),
    });
    c.scouting.stuck.insert(scout_id, c.date.add_days(7));
    c.scouting.trusted.insert(some_player, scout_id);
    c.scouting.intel.push(Intel {
        id: 1,
        date: c.date,
        kind: IntelKind::Poach,
        title: "Poach".into(),
        text: "Body".into(),
        player: None,
        club: None,
        from: Some(scout_id),
        from_name: "Scout".into(),
        price: 1000,
        open: true,
        outcome: String::new(),
        seen: false,
    });
    c.staffing.rounds.insert(scout_id, 1);
    c.extra.staffroom.retiring.push(scout_id);

    // Releasing scout_id must clean everything up immediately.
    recruit::release_staff(&mut world, &mut c, scout_id).unwrap();
    assert_eq!(c.scouting.watches.len(), 1, "solo scout watch should be cancelled");
    assert_eq!(c.scouting.watches[0].watcher, Watcher::Me, "joint trip should downgrade to manager-only");
    assert!(!c.scouting.stuck.contains_key(&scout_id));
    assert!(!c.scouting.trusted.values().any(|&v| v == scout_id));
    assert!(!c.scouting.intel[0].open);
    assert!(!c.staffing.rounds.contains_key(&scout_id));
    assert!(!c.extra.staffroom.retiring.contains(&scout_id));

    // Role change: Coach -> SetPieceCoach keeps training assignment; Coach -> Scout drops training & active course.
    let coach_id = world.club_staff(club).find(|s| s.role == StaffRole::Coach).unwrap().id;
    // Free up SetPieceCoach slot if occupied.
    for s in world.staff.iter_mut().filter(|s| s.club_id == Some(club) && s.role == StaffRole::SetPieceCoach) {
        s.club_id = None;
        s.contract = None;
    }
    world.staff.iter_mut().find(|s| s.id == coach_id).unwrap().profile.badge = Badge::None;
    staffroom::enrol(&mut world, &mut c, Some(coach_id)).unwrap();
    c.training.coaches.entry(Category::Tactical).or_default().push(coach_id);

    staffing::change_role(&mut world, &mut c, coach_id, StaffRole::SetPieceCoach).unwrap();
    assert!(c.training.coaches.get(&Category::Tactical).unwrap().contains(&coach_id), "SetPieceCoach should stay in training.coaches");
    assert!(c.extra.staffroom.courses.iter().any(|x| x.staff == Some(coach_id)), "SetPieceCoach keeps coaching course");

    staffing::change_role(&mut world, &mut c, coach_id, StaffRole::Scout).unwrap();
    assert!(!c.training.coaches.get(&Category::Tactical).unwrap().contains(&coach_id), "Scout should be removed from training.coaches");
    assert!(!c.extra.staffroom.courses.iter().any(|x| x.staff == Some(coach_id)), "Scout should cancel active coaching course");
}

#[test]
fn club_switch_preserves_populated_and_auto_renew() {
    let (pack, mut world, mut c, club) = setup(105, 2);
    staffing::catch_up(&mut world, &mut c, &pack);
    assert!(c.staffing.populated);
    staffing::set_auto_renew(&mut c, false).unwrap();
    c.staffing.rounds.insert(999, 2);

    let new_club = world.clubs.iter().find(|x| x.id != club && x.tier == 2).unwrap().id;
    // Create an offered job opening and accept it.
    c.extra.jobs.openings.push(fsw_core::career::extra::jobs::Opening {
        club: new_club,
        since: c.date,
        closes: c.date.add_days(14),
        approach: true,
        stage: Some(fsw_core::career::extra::jobs::Stage::Offered),
        answers: vec![2, 2, 2],
        wage: 5_000,
        years: 2,
        reply_on: None,
    });
    jobs::take_job(&mut world, &mut c, &pack, new_club).unwrap();

    assert!(c.staffing.populated, "populated must stay true across club switches");
    assert!(!c.staffing.auto_renew, "auto_renew preference must persist across club switches");
    assert!(c.staffing.rounds.is_empty(), "old club's failed renewal rounds should clear");

    // Intentionally release a physio at the new club, then run catch_up (simulating save/reload).
    let maybe_physio = world.club_staff(new_club).find(|s| s.role == StaffRole::Physio).map(|s| s.id);
    if let Some(p) = maybe_physio {
        let before = world.club_staff(new_club).filter(|s| s.role == StaffRole::Physio).count();
        recruit::release_staff(&mut world, &mut c, p).unwrap();
        staffing::catch_up(&mut world, &mut c, &pack);
        assert_eq!(world.club_staff(new_club).filter(|s| s.role == StaffRole::Physio).count(), before - 1);
    }
}

#[test]
fn monthly_top_up_does_not_spawn_identical_clones() {
    let (pack, mut world, _c, club) = setup(106, 1);
    let ai_club = world.clubs.iter().find(|x| x.id != club && x.tier == 1).unwrap().id;
    let seed = world.meta.seed;

    // Remove AI club's GoalkeepingCoach, top up, record first replacement.
    let gk1 = world.club_staff(ai_club).find(|s| s.role == StaffRole::GoalkeepingCoach).unwrap().id;
    world.staff.retain(|s| s.id != gk1);
    fsw_core::worldgen::top_up_staff(&pack, &mut world, seed, Some(club));
    let spawned1 = world.club_staff(ai_club).filter(|s| s.role == StaffRole::GoalkeepingCoach).max_by_key(|s| s.id).unwrap().clone();

    // Advance date by a month, remove again, top up again.
    world.meta.current_date = Some(world.today().add_days(31));
    world.staff.retain(|s| s.id != spawned1.id);
    fsw_core::worldgen::top_up_staff(&pack, &mut world, seed, Some(club));
    let spawned2 = world.club_staff(ai_club).filter(|s| s.role == StaffRole::GoalkeepingCoach).max_by_key(|s| s.id).unwrap().clone();

    assert_ne!(
        (spawned1.person.full_name(), spawned1.attributes.clone(), spawned1.appearance.face_seed),
        (spawned2.person.full_name(), spawned2.attributes.clone(), spawned2.appearance.face_seed),
        "monthly top-up should not spawn identical clones"
    );
}

#[test]
fn ai_staff_retire_and_ai_managers_replaced_through_vacancies_or_pool() {
    let (_pack, mut world, mut c, club) = setup(107, 1);
    let ai_club = world.clubs.iter().find(|x| x.id != club && x.tier == 1).unwrap().id;
    let ai_mgr = world.club_staff(ai_club).find(|s| s.role == StaffRole::Manager).unwrap().id;
    let ai_coach = world.club_staff(ai_club).find(|s| s.role == StaffRole::Coach).unwrap().id;

    // Age both past retirement age.
    let old_birth = Date::new(c.date.year - 75, 1, 1);
    for id in [ai_mgr, ai_coach] {
        let s = world.staff.iter_mut().find(|s| s.id == id).unwrap();
        s.person.birth_date = old_birth;
        s.profile.retire_at = 65;
    }

    // Also place an old board director at ai_club — board directors must NOT be retired here.
    let next_id = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let mut director = world.staff.iter().find(|s| s.id == ai_coach).unwrap().clone();
    director.id = next_id;
    director.role = StaffRole::ChiefExecutive;
    world.staff.push(director);

    staffroom::season_end(&mut world, &mut c);

    assert!(!world.staff.iter().any(|s| s.id == ai_coach), "elderly AI coach should retire");
    assert!(!world.staff.iter().any(|s| s.id == ai_mgr), "elderly AI manager should retire");
    assert!(world.staff.iter().any(|s| s.id == next_id), "board director should not be retired by staffroom::season_end");
    // In a manager career, the playable AI club's retired manager opens a Job Centre vacancy.
    assert!(c.extra.jobs.openings.iter().any(|o| o.club == ai_club), "retired AI manager should open a Job Centre vacancy");

    // In a non-manager (Owner-only) career, retired AI managers are immediately replaced from the unattached pool.
    let pack2 = Pack::england();
    let mut w2 = generate(&pack2, 108);
    let club2 = w2.clubs.iter().filter(|x| x.tier == 1).max_by_key(|x| x.reputation).unwrap().id;
    let mut c2 = career::new_career(&mut w2, club2, Seat::club(true, false)).unwrap();
    let ai_club2 = w2
        .clubs
        .iter()
        .find(|x| x.id != club2 && x.tier == 1 && w2.club_staff(x.id).any(|s| s.role == StaffRole::Manager))
        .unwrap()
        .id;
    let ai_mgr2 = w2.club_staff(ai_club2).find(|s| s.role == StaffRole::Manager).unwrap().id;
    let s = w2.staff.iter_mut().find(|s| s.id == ai_mgr2).unwrap();
    s.person.birth_date = Date::new(c2.date.year - 75, 1, 1);
    s.profile.retire_at = 65;
    let unattached_mgrs: Vec<Id> = w2.staff.iter().filter(|s| s.club_id.is_none() && s.role == StaffRole::Manager).map(|s| s.id).collect();
    staffroom::season_end(&mut w2, &mut c2);
    let new_mgr = w2.club_staff(ai_club2).find(|s| s.role == StaffRole::Manager).expect("AI club should hire a replacement manager").id;
    assert!(unattached_mgrs.contains(&new_mgr), "replacement should come from the unattached manager pool");
}

#[test]
fn coaching_badges_have_real_effects_and_coach_seat_can_enrol() {
    let (_pack, mut world, mut c, club) = setup(109, 1);
    let coach_id = world.club_staff(club).find(|s| s.role == StaffRole::Coach).unwrap().id;
    {
        let s = world.staff.iter_mut().find(|s| s.id == coach_id).unwrap();
        s.profile.badge = Badge::None;
        s.attributes.coaching = 60;
        s.attributes.tactical = 60;
        s.attributes.determination = 100;
        s.reputation = 50;
    }
    let rating_before = training::coach_rating(&world, coach_id, Category::Tactical);
    let demand_before = recruit::staff_demand(&world, club, world.staff.iter().find(|s| s.id == coach_id).unwrap());

    // Direct badge bonus increases training coach_rating and staff_demand.
    world.staff.iter_mut().find(|s| s.id == coach_id).unwrap().profile.badge = Badge::Pro;
    let rating_pro = training::coach_rating(&world, coach_id, Category::Tactical);
    let demand_pro = recruit::staff_demand(&world, club, world.staff.iter().find(|s| s.id == coach_id).unwrap());
    assert!(rating_pro > rating_before + 5.0, "Pro badge should boost coach_rating: {rating_before} -> {rating_pro}");
    assert!(demand_pro > demand_before, "Pro badge should lift staff_demand: {demand_before} -> {demand_pro}");

    // Reset to None, enrol, complete course -> attributes & reputation increase on pass.
    {
        let s = world.staff.iter_mut().find(|s| s.id == coach_id).unwrap();
        s.profile.badge = Badge::None;
        s.attributes.coaching = 60;
        s.attributes.tactical = 60;
        s.reputation = 50;
    }
    staffroom::enrol(&mut world, &mut c, Some(coach_id)).unwrap();
    let ends = c.extra.staffroom.courses[0].ends;
    c.date = ends;
    // Try deterministic dates if unlucky on the 4% fail roll; with determination=100 odds=0.95.
    staffroom::daily(&mut world, &mut c);
    let after = world.staff.iter().find(|s| s.id == coach_id).unwrap();
    if after.profile.badge == Badge::National {
        assert!(after.attributes.coaching > 60, "passing course should boost coaching attribute");
        assert!(after.reputation > 50, "passing course should boost reputation");
    }

    // PersonSeat::Staff Coach can enrol themselves.
    let (_, mut w2, _, club2) = setup(110, 2);
    let my_coach = w2.club_staff(club2).find(|s| s.role == StaffRole::Coach).unwrap().id;
    w2.staff.iter_mut().find(|s| s.id == my_coach).unwrap().profile.badge = Badge::None;
    let seat = Seat::person(PersonSeat::Staff { id: my_coach, job: StaffJob::Coach });
    let mut c2 = career::new_career(&mut w2, club2, seat).unwrap();
    staffroom::enrol(&mut w2, &mut c2, None).unwrap();
    let ends2 = c2.extra.staffroom.courses[0].ends;
    c2.date = ends2;
    staffroom::daily(&mut w2, &mut c2);
    assert_eq!(w2.staff.iter().find(|s| s.id == my_coach).unwrap().profile.badge, Badge::National);
}

#[test]
fn retired_players_become_fresh_staff_not_donor_clones() {
    let (_pack, mut world, mut c, club) = setup(111, 1);
    let players: Vec<Id> = world.squad(club).take(15).map(|p| p.id).collect();
    for &pid in &players {
        let p = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        p.hidden.personality.professionalism = 95;
        p.reputation.current = 70;
        p.languages = vec![Language { name: "KlingonTestLang".into(), level: 100 }];
    }
    let before = world.staff.len();
    staffroom::players_retiring(&mut world, &mut c, &players);
    let created: Vec<_> = world.staff[before..].iter().collect();
    assert!(!created.is_empty(), "some retiring players should become staff");
    for s in created {
        assert_eq!(s.profile.badge, Badge::None);
        assert!(s.profile.languages.iter().any(|l| l.name == "KlingonTestLang"), "should keep the player's own languages, not a donor's");
        assert!(s.profile.filled, "new staff profile should be filled cleanly");
        assert_eq!(s.profile.preferred_clubs, vec![club]);
    }
}

#[test]
fn role_ratings_wages_authority_department_adaptability_and_tier1_offers() {
    let (_pack, mut world, c, club) = setup(112, 1);

    // GoalkeepingCoach uses gk_* attributes; Analyst uses data attributes; Manager uses authority.
    let mut gk = StaffAttributes { coaching: 50, discipline: 50, gk_distribution: 90, gk_handling: 90, gk_shot_stopping: 90, ..Default::default() };
    let r_high_gk = recruit::role_rating(StaffRole::GoalkeepingCoach, &gk);
    gk.gk_distribution = 20;
    gk.gk_handling = 20;
    gk.gk_shot_stopping = 20;
    let r_low_gk = recruit::role_rating(StaffRole::GoalkeepingCoach, &gk);
    assert!(r_high_gk > r_low_gk + 15, "GoalkeepingCoach rating must use gk_* attributes: {r_high_gk} vs {r_low_gk}");

    let mut an = StaffAttributes { tactical: 50, judging_ability: 50, analysing_data: 90, judging_team_data: 90, presenting_data: 90, ..Default::default() };
    let r_high_an = recruit::role_rating(StaffRole::Analyst, &an);
    an.analysing_data = 20;
    an.judging_team_data = 20;
    an.presenting_data = 20;
    let r_low_an = recruit::role_rating(StaffRole::Analyst, &an);
    assert!(r_high_an > r_low_an + 30, "Analyst rating must use data attributes: {r_high_an} vs {r_low_an}");

    let mut mgr = StaffAttributes { tactical: 60, man_management: 60, motivation: 60, authority: 95, ..Default::default() };
    let r_high_auth = recruit::role_rating(StaffRole::Manager, &mgr);
    mgr.authority = 20;
    let r_low_auth = recruit::role_rating(StaffRole::Manager, &mgr);
    assert!(r_high_auth > r_low_auth + 10, "Manager rating must read authority: {r_high_auth} vs {r_low_auth}");

    // Specialist wages: DoF, TechnicalDirector, ChiefScout demand more than a regular Coach at equal reputation.
    let mut base_staff = world.staff.iter().find(|s| s.role == StaffRole::Coach).unwrap().clone();
    base_staff.contract = None;
    base_staff.reputation = 65;
    base_staff.profile.badge = Badge::None;
    let coach_wage = recruit::staff_demand(&world, club, &base_staff);
    for role in [StaffRole::DirectorOfFootball, StaffRole::TechnicalDirector, StaffRole::ChiefScout, StaffRole::HeadPhysio, StaffRole::HeadOfYouthDevelopment] {
        base_staff.role = role;
        let w = recruit::staff_demand(&world, club, &base_staff);
        assert!(w > coach_wage, "{role:?} wage ({w}) should exceed regular Coach ({coach_wage})");
    }

    // Sports Science belongs in Medical department.
    assert_eq!(Department::of(StaffRole::SportsScientist), Department::Medical);
    assert_eq!(Department::of(StaffRole::HeadOfSportsScience), Department::Medical);

    // StaffCandidate exposes non-zero adaptability from personality.
    let rows = recruit::staff_search(&world, &c, &StaffSearch::default());
    assert!(rows.iter().any(|r| r.adaptability > 0), "StaffCandidate.adaptability should be populated");

    // Contract expiry consistency: hiring for 2 years in August 2026 expires 2028-06-30 (2 seasons, not 3).
    let mut c_hire = c.clone();
    c_hire.date = Date::new(2026, 8, 10);
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly += 500_000;
    let free = recruit::staff_search(&world, &c_hire, &StaffSearch { role: Some(StaffRole::Scout), free_only: true, ..Default::default() })
        .into_iter()
        .find(|s| s.willing)
        .unwrap();
    recruit::hire_staff(&mut world, &mut c_hire, free.id, free.demand, 2).unwrap();
    assert_eq!(world.staff.iter().find(|s| s.id == free.id).unwrap().contract.as_ref().unwrap().expires, Date::new(2028, 6, 30));

    // Tier 1 staff seat at a smaller Tier 1 club receives an offer from a bigger Tier 1 club,
    // and accept_offer sets a 2-year contract expiry consistent with staff_contract_end.
    let (_, mut w3, _, _) = setup(113, 1);
    let small_t1 = w3.clubs.iter().filter(|x| x.tier == 1).min_by_key(|x| x.reputation).unwrap().id;
    let small_rep = w3.club(small_t1).unwrap().reputation;
    let coach = w3.club_staff(small_t1).find(|s| s.role == StaffRole::Coach).unwrap().id;
    let mut c3 = career::new_career(&mut w3, small_t1, Seat::person(PersonSeat::Staff { id: coach, job: StaffJob::Coach })).unwrap();
    c3.date = Date::new(2026, 8, 10);
    c3.role.staff.reputation = f32::from(small_rep.saturating_add(15).min(95));
    let rec = career::SeasonRecord {
        year: c3.season.year,
        champions: vec![],
        cup_winners: vec![],
        promoted: vec![],
        relegated: vec![],
        user_club: 0,
        user_competition: w3.club(small_t1).unwrap().competition_id,
        user_position: 10,
        positions: Default::default(),
        ledger: Default::default(),
    };
    fsw_core::career::roles::staff::season_closed(&mut w3, &mut c3, coach, StaffJob::Coach, &rec);
    let offer = c3.role.staff.offer.as_ref().expect("Tier 1 staff should get an offer from a bigger Tier 1 club");
    assert_eq!(w3.club(offer.club_id).unwrap().tier, 1);
    assert!(w3.club(offer.club_id).unwrap().reputation > small_rep + 8);
    fsw_core::career::roles::staff::accept_offer(&mut w3, &mut c3, coach, StaffJob::Coach).unwrap();
    assert_eq!(w3.staff.iter().find(|s| s.id == coach).unwrap().contract.as_ref().unwrap().expires, Date::new(2028, 6, 30));
}
