//! Free will, memory and initiative: NPCs live in their own time, remember
//! what matters, and come to the player.

use fsw_core::career::{self, agenda, pages, Career, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Kind};
use fsw_core::talk::comms::Subject;
use fsw_core::talk::initiative::{self, Ask};
use fsw_core::talk::memory::{self, Kind as M, MAX_PER_PERSON};
use fsw_core::talk::prompt::{self, MAX_TOKENS};
use fsw_core::talk::Who;
use fsw_core::{generate, Pack};

fn start(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (pack, world, c)
}

fn play_until(world: &mut World, c: &mut Career, pack: &Pack, until: Date) {
    while c.date < until {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                if c.date >= until {
                    break;
                }
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
}

fn a_player(world: &World, c: &Career) -> u32 {
    world.squad(c.club_id).filter(|p| p.loan.is_none()).max_by_key(|p| p.ability).unwrap().id
}

#[test]
fn people_live_their_own_lives_and_remember() {
    let (pack, mut world, mut c) = start(11);
    let until = c.date.add_days(70);
    play_until(&mut world, &mut c, &pack, until);
    let log = &c.talk.life.log;
    assert!(log.len() >= 20, "only {} things done in 70 days", log.len());
    let kinds: std::collections::BTreeSet<_> = log.iter().map(|a| a.a).collect();
    assert!(kinds.len() >= 4, "too little variety: {kinds:?}");
    assert!(log.iter().any(|a| a.heard.is_some()), "nothing ever reaches the player");
    assert!(log.iter().any(|a| a.heard.is_none()), "everything reaches the player");
    assert!(c.inbox.iter().any(|m| m.subject == "Around the club this week"), "no staff report");
    // Memories: plenty of people, none over the cap, lines short.
    assert!(c.talk.memory.minds.len() >= 10, "{} people remember anything", c.talk.memory.minds.len());
    for (k, list) in &c.talk.memory.minds {
        assert!(list.len() <= MAX_PER_PERSON(), "{k} keeps {} memories", list.len());
        for m in list {
            assert!(m.t.chars().count() <= 64 || m.k == M::Summary, "long memory: {}", m.t);
        }
    }
    // Matches leave memories about the player's choices.
    assert!(c.talk.memory.minds.values().flatten().any(|m| matches!(m.k, M::Dropped | M::Picked | M::Starred | M::Injury)), "matches left no memories");
}

#[test]
fn memory_merges_fades_and_folds() {
    let (_, world, mut c) = start(3);
    let p = Who::Player(a_player(&world, &c));
    memory::remember(&mut c, p, M::Praise, &[Who::User], "praised after the derby", 3, 5);
    memory::remember(&mut c, p, M::Praise, &[Who::User], "praised again", 3, 5);
    assert_eq!(c.talk.memory.of(p).len(), 1, "same thing in a week strengthens one line");
    assert_eq!(c.talk.memory.of(p)[0].n, 1);
    for i in 0..30 {
        memory::remember(&mut c, p, M::Activity, &[], &format!("thing {i}"), 0, 1 + (i % 3) as u8);
    }
    memory::remember(&mut c, p, M::PromiseBroken, &[Who::User], "promise broken: more football", -5, 10);
    assert!(c.talk.memory.of(p).len() <= MAX_PER_PERSON());
    assert!(c.talk.memory.of(p).iter().any(|m| m.k == M::PromiseBroken), "the big one stays");
    // Small things fade; big ones stay.
    c.date = c.date.add_days(200);
    memory::weekly(&world, &mut c);
    let left = c.talk.memory.of(p);
    assert!(left.iter().all(|m| m.i >= 5 || m.k == M::Summary), "small memories outlived 200 days: {left:?}");
    assert!(left.iter().any(|m| m.k == M::PromiseBroken));
    assert!(memory::feeling_toward(&c, p, Who::User) < 0);
    let line = memory::recall(&c, p, &[Who::User]);
    assert!(line.starts_with("You remember:") && line.contains("promise broken"), "{line}");
    assert!(prompt::estimate(&line) < 60, "recall too long: {line}");
    // Season end folds older lines into one summary.
    memory::remember(&mut c, p, M::Dropped, &[Who::User], "dropped v Leeds", -3, 6);
    c.date = c.date.add_days(120);
    memory::remember(&mut c, p, M::Praise, &[Who::User], "praised in training", 2, 5);
    c.season.year += 1;
    memory::fold(&world, &mut c);
    let list = c.talk.memory.of(p);
    assert_eq!(list.iter().filter(|m| m.k == M::Summary).count(), 1, "{list:?}");
    assert!(list[0].t.contains("still sore"), "{}", list[0].t);
}

#[test]
fn memories_reach_the_prompt_within_budget() {
    let (_, world, mut c) = start(4);
    let id = a_player(&world, &c);
    let p = Who::Player(id);
    memory::remember(&mut c, p, M::Dropped, &[Who::User], "dropped v Leeds", -4, 6);
    let conv = chat::start(&world, &mut c, Kind::Player { player: id }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == conv).unwrap().clone();
    let (pr, _) = prompt::build(&world, &c, &conv, "How are you feeling?", "");
    assert!(pr.system.contains("You remember:") && pr.system.contains("dropped v Leeds"), "{}", pr.system);
    assert!(pr.tokens <= MAX_TOKENS());
}

#[test]
fn a_daily_cap_holds_requests_back() {
    let (_, world, mut c) = start(5);
    let squad: Vec<u32> = world.squad(c.club_id).map(|p| p.id).take(8).collect();
    for (i, id) in squad.iter().enumerate() {
        initiative::ask(&world, &mut c, Ask::new(Who::Player(*id), Subject::General, "A word?", format!("t-{i}")));
    }
    let cap = initiative::cap(&c);
    assert_eq!(initiative::asked_today(&c), cap);
    assert_eq!(c.talk.life.queue.len(), squad.len() - cap);
    // Urgent ones come through anyway.
    initiative::ask(&world, &mut c, Ask::new(Who::Player(squad[0]), Subject::Welfare, "Now, please.", "urgent".into()).urgent());
    assert_eq!(initiative::asked_today(&c), cap + 1);
    // Tomorrow the queue moves.
    c.date = c.date.add_days(1);
    initiative::daily(&world, &mut c);
    assert_eq!(initiative::asked_today(&c), cap);
}

#[test]
fn ignored_requests_come_back_then_knock_on_the_door() {
    let (_, world, mut c) = start(6);
    let id = a_player(&world, &c);
    let who = Who::Player(id);
    initiative::ask(&world, &mut c, Ask::new(who, Subject::Performance, "Why am I not playing?", "why".into()).days(1));
    for _ in 0..3 {
        c.date = c.date.add_days(5);
        fsw_core::talk::comms::daily(&world, &mut c);
    }
    let reqs: Vec<_> = c.talk.comms.requests.iter().filter(|r| r.from == who).collect();
    assert!(reqs.iter().any(|r| r.pressed == 1 && r.urgent), "{reqs:?}");
    assert!(reqs.iter().any(|r| r.pressed == 2 && r.walk_in), "{reqs:?}");
    assert!(c.talk.memory.of(who).iter().any(|m| m.k == M::Ignored));
    assert!(memory::feeling_toward(&c, who, Who::User) < 0);
    // On the day they come to the door, they are in the office.
    let mut c2 = c.clone();
    let walk = c2.talk.comms.requests.iter().position(|r| r.walk_in).unwrap();
    c2.talk.comms.requests[walk].answered = None;
    c2.talk.comms.requests[walk].expires = c2.date.add_days(1);
    assert!(initiative::walk_ins(&c2).contains(&who));
    assert!(agenda::people_at(&world, &c2, agenda::Place::Office).contains(&who));
    if agenda::active(&c2) && agenda::place(&c2) == agenda::Place::Office {
        let text = initiative::knock(&world, &mut c2).expect("a knock");
        assert!(text.contains("knocks on your office door"));
        assert!(initiative::knock(&world, &mut c2).is_none(), "knocks once");
    }
}

#[test]
fn the_page_and_saves() {
    let (pack, mut world, mut c) = start(7);
    let until = c.date.add_days(30);
    play_until(&mut world, &mut c, &pack, until);
    assert!(pages::list(&world, &c).iter().any(|p| p.key == "grapevine"));
    let page = pages::view(&world, &c, "grapevine", &serde_json::json!({})).unwrap();
    assert_eq!(page.tabs.len(), 5);
    pages::run(&mut world, &mut c, &pack, "grapevine", "cap", &serde_json::json!({"cap": 1})).unwrap();
    assert_eq!(initiative::cap(&c), 1);
    let json = serde_json::to_string(&c.talk).unwrap();
    let back: fsw_core::talk::Talk = serde_json::from_str(&json).unwrap();
    assert_eq!(back, c.talk);
    // Older saves without the new fields still load.
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v.as_object_mut().unwrap().remove("memory");
    v.as_object_mut().unwrap().remove("life");
    let _: fsw_core::talk::Talk = serde_json::from_value(v).unwrap();
}

#[test]
fn urgent_requests_do_not_consume_ordinary_daily_cap() {
    let (_, world, mut c) = start(21);
    let squad: Vec<u32> = world.squad(c.club_id).map(|p| p.id).take(8).collect();
    let cap = initiative::cap(&c);
    // Raise `cap` urgent requests first; they should not block ordinary asks.
    for i in 0..cap {
        assert!(initiative::ask(
            &world,
            &mut c,
            Ask::new(Who::Player(squad[i]), Subject::Leave, "Urgent clash", format!("urg-{i}")).urgent()
        ));
    }
    assert_eq!(initiative::ordinary_asked_today(&c), 0);
    assert!(initiative::room_today(&c));
    // Ordinary requests should still come through up to `cap`.
    for i in 0..cap {
        let p = squad[cap + i];
        assert!(initiative::ask(&world, &mut c, Ask::new(Who::Player(p), Subject::General, "A quick word?", format!("ord-{i}"))));
    }
    assert_eq!(initiative::ordinary_asked_today(&c), cap);
    assert_eq!(initiative::asked_today(&c), cap * 2);
    assert!(!initiative::room_today(&c));
}

#[test]
fn toggle_free_time_clears_plans_and_restores_on_reenable() {
    let (pack, mut world, mut c) = start(22);
    fsw_core::talk::life::ensure_plans(&world, &mut c);
    let pid = a_player(&world, &c);
    assert!(!c.talk.life.plans.is_empty());
    assert!(fsw_core::talk::life::plan_for(&c, Who::Player(pid)).is_some());

    pages::run(&mut world, &mut c, &pack, "grapevine", "toggle", &serde_json::json!({})).unwrap();
    assert!(c.talk.life.off);
    assert!(c.talk.life.plans.is_empty());
    assert!(fsw_core::talk::life::plan_for(&c, Who::Player(pid)).is_none());

    pages::run(&mut world, &mut c, &pack, "grapevine", "toggle", &serde_json::json!({})).unwrap();
    assert!(!c.talk.life.off);
    assert!(!c.talk.life.plans.is_empty());
}

#[test]
fn memory_people_sorts_before_truncating_to_60() {
    let (_, world, mut c) = start(23);
    // Fill > 60 agents with mild positive memories (keys "agent:..." sort before "player:...").
    for a in world.agents.iter().take(70) {
        memory::remember(&mut c, Who::Agent(a.id), M::Talk, &[Who::User], "pleasant chat", 2, 5);
    }
    let pid = a_player(&world, &c);
    let pname = world.player(pid).unwrap().person.full_name();
    memory::remember(&mut c, Who::Player(pid), M::PromiseBroken, &[Who::User], "broke a major promise", -5, 10);

    let page = pages::view(&world, &c, "grapevine", &serde_json::json!({})).unwrap();
    let mem_tab = page.tabs.iter().find(|t| t.key == "memory").unwrap();
    let rows = mem_tab
        .blocks
        .iter()
        .find_map(|b| match b {
            pages::Block::Table { rows, .. } => Some(rows),
            _ => None,
        })
        .unwrap();
    assert!(rows.len() <= 60);
    assert_eq!(
        rows[0].cells[0].text, pname,
        "club player with deepest grudge must appear first even with >60 remembered agents"
    );
}

#[test]
fn free_will_pulse_uses_snake_case_arc_kind_effective_plans_and_resolved_xi() {
    let (_, mut world, mut c) = start(24);
    let club = c.club_id;
    let sheet = career::sheets::build_sheet(&world, &c, club, false);
    let st_idx = sheet.slots.iter().position(|s| s.position == fsw_core::model::Position::ST).unwrap();
    let st_id = sheet.starters[st_idx].id;
    // Configure attacker to object to ShootLess and add a stage-2 ExtraGrind arc.
    {
        let p = world.players.iter_mut().find(|p| p.id == st_id).unwrap();
        p.hidden.personality.self_confidence = 90;
        p.hidden.personality.cooperativeness = 30;
    }
    fsw_core::talk::relations::adjust(&mut c, Who::Player(st_id), Who::User, -30, 0, 0);
    c.talk.life.arcs.push(fsw_core::talk::life::PersonalArc {
        player: st_id,
        kind: fsw_core::talk::life::ArcKind::ExtraGrind,
        stage: 2,
        started: c.date,
        note: "Working late on finishing".into(),
        heard: Some(fsw_core::talk::life::Heard::Staff),
    });
    // Leave auto_select = true and lineup empty, and apply a personalized ShootLess override.
    if let Some(cs) = c.clubs.get_mut(&club) {
        cs.tactic.auto_select = true;
        cs.tactic.lineup.clear();
        let mut custom = fsw_core::tactics::SlotPlan::default_for(fsw_core::model::Position::ST);
        custom.instructions.shooting = -1;
        cs.tactic.personalized.push(fsw_core::tactics::PersonalizedPlan {
            player: st_id,
            position: fsw_core::model::Position::ST,
            plan: custom,
        });
    }

    let pulse = fsw_core::talk::life::free_will_pulse(&world, &c);
    assert_eq!(pulse.arcs.len(), 1);
    let arc_json = serde_json::to_value(&pulse.arcs[0]).unwrap();
    assert_eq!(arc_json["kind"], serde_json::json!("extra_grind"));
    assert!(
        pulse.objections.iter().any(|o| o.player == st_id && o.refuse == career::will::Refuse::ShootLess),
        "free_will_pulse should resolve auto_select XI and apply personalized effective_plans"
    );
}

#[test]
fn set_piece_ego_respects_designated_taker_and_will_uses_club_fixture_and_captain() {
    let (_, mut world, mut c) = start(25);
    let user_club = c.club_id;
    let ai_club = world.clubs.iter().find(|cl| cl.id != user_club && cl.tier == 2).unwrap().id;
    let st_id = world
        .squad(user_club)
        .find(|p| p.position == fsw_core::model::Position::ST)
        .unwrap()
        .id;
    let other_id = world.squad(user_club).find(|p| p.id != st_id && p.position != fsw_core::model::Position::GK).unwrap().id;
    let third_id = world
        .squad(user_club)
        .find(|p| p.id != st_id && p.id != other_id && p.position != fsw_core::model::Position::GK)
        .unwrap()
        .id;
    {
        let p = world.players.iter_mut().find(|p| p.id == st_id).unwrap();
        p.hidden.personality.self_confidence = 90;
        p.hidden.personality.cooperativeness = 30;
        p.attributes.leadership = 40;
    }
    {
        let p = world.players.iter_mut().find(|p| p.id == other_id).unwrap();
        p.attributes.leadership = 45;
    }
    {
        let p = world.players.iter_mut().find(|p| p.id == third_id).unwrap();
        p.attributes.leadership = 96;
    }

    // 1. SetPieceEgo suppressed when already designated penalty + FK taker.
    let slots = vec![
        fsw_core::tactics::Slot { x: 0.8, y: 0.5, position: fsw_core::model::Position::ST },
        fsw_core::tactics::Slot { x: 0.5, y: 0.5, position: fsw_core::model::Position::CM },
        fsw_core::tactics::Slot { x: 0.3, y: 0.5, position: fsw_core::model::Position::CB },
    ];
    let mut plan_st = fsw_core::tactics::SlotPlan::default_for(fsw_core::model::Position::ST);
    plan_st.instructions.shooting = -1;
    let plans = vec![
        plan_st,
        fsw_core::tactics::SlotPlan::default_for(fsw_core::model::Position::CM),
        fsw_core::tactics::SlotPlan::default_for(fsw_core::model::Position::CB),
    ];
    let ins = fsw_core::tactics::Instructions::balanced();
    let lineup = vec![Some(st_id), Some(other_id), Some(third_id)];

    let mut takers = fsw_core::tactics::SetPieceTakers::default();
    takers.penalty_order = vec![st_id];
    takers.free_kicks = Some(st_id);
    let objs = career::will::objections(&world, &c, user_club, &slots, &plans, &ins, &takers, &lineup);
    assert!(
        !objs.iter().any(|o| o.refuse == career::will::Refuse::SetPieceEgo),
        "designated penalty & FK taker should not get SetPieceEgo"
    );

    // 2. Captain bonus follows the actual on-pitch captain (not max leadership on the pitch).
    // Set striker trust to 44 (needs +6 to reach TRUST_TO_OBEY=50):
    // other_id has leadership 45 -> +0 bonus -> defies; third_id has leadership 96 -> +12 bonus -> obeys.
    for _ in 0..4 {
        let cur_trust = fsw_core::talk::relations::get(&world, &c, Who::Player(st_id), Who::User).trust;
        if cur_trust == 44 {
            break;
        }
        fsw_core::talk::relations::adjust(&mut c, Who::Player(st_id), Who::User, 44 - i32::from(cur_trust), 0, 0);
    }
    assert_eq!(fsw_core::talk::relations::get(&world, &c, Who::Player(st_id), Who::User).trust, 44);
    c.season.fixtures.retain(|f| f.date != c.date);
    takers.captain = Some(other_id);
    let objs_low_cap = career::will::objections(&world, &c, user_club, &slots, &plans, &ins, &takers, &lineup);
    let sl_low = objs_low_cap.iter().find(|o| o.refuse == career::will::Refuse::ShootLess).unwrap();
    assert!(!sl_low.follows, "low-leadership captain should not grant high-leadership teammate's bonus");

    takers.captain = Some(third_id);
    let objs_hi_cap = career::will::objections(&world, &c, user_club, &slots, &plans, &ins, &takers, &lineup);
    let sl_hi = objs_hi_cap.iter().find(|o| o.refuse == career::will::Refuse::ShootLess).unwrap();
    assert!(sl_hi.follows, "high-leadership on-pitch captain should raise discipline bonus");

    // 3. Big-match +8 bonus checks `club_id`, not `career.club_id`.
    let ai_st = world.squad(ai_club).find(|p| p.position == fsw_core::model::Position::ST).unwrap().id;
    {
        let p = world.players.iter_mut().find(|p| p.id == ai_st).unwrap();
        p.hidden.personality.self_confidence = 90;
        p.hidden.personality.cooperativeness = 30;
        p.hidden.personality.professionalism = 50;
        p.attributes.leadership = 50;
    }
    if let Some(m) = world.staff.iter_mut().find(|s| s.club_id == Some(ai_club) && s.role == fsw_core::model::StaffRole::Manager) {
        m.reputation = 50;
    }
    c.players.entry(ai_st).or_default().apps = 10; // played_bonus = +14 -> base trust 25 + 14 = 39
    c.talk.moods.insert(ai_st, 10); // +5 -> trust = 44 (needs +6 from big match to reach 50)
    let ai_slots = vec![fsw_core::tactics::Slot { x: 0.8, y: 0.5, position: fsw_core::model::Position::ST }];
    let mut ai_plan = fsw_core::tactics::SlotPlan::default_for(fsw_core::model::Position::ST);
    ai_plan.instructions.shooting = -1;
    let ai_plans = vec![ai_plan];
    let ai_lineup = vec![Some(ai_st)];
    let ai_takers = fsw_core::tactics::SetPieceTakers::default();
    let comp_id = world.clubs.iter().find(|cl| cl.id == user_club).unwrap().competition_id;
    // User club has a Cup match today, AI club does NOT.
    c.season.fixtures.push(career::Fixture {
        id: 999_001,
        competition_id: comp_id,
        kind: career::FixtureKind::Cup,
        round: 1,
        round_name: "Round 1".into(),
        date: c.date,
        home: user_club,
        away: world.clubs.iter().find(|cl| cl.id != user_club && cl.id != ai_club).unwrap().id,
        neutral: false,
        knockout: true,
        result: None,
        leg: 0,
        venue: None,
        kickoff: 15 * 60,
        televised: false,
    });
    let ai_no_cup = career::will::objections(&world, &c, ai_club, &ai_slots, &ai_plans, &ins, &ai_takers, &ai_lineup);
    assert!(
        !ai_no_cup.iter().find(|o| o.refuse == career::will::Refuse::ShootLess).unwrap().follows,
        "AI club should NOT receive user club's Cup +8 discipline bonus"
    );
    // Now give AI club its own Cup match today.
    c.season.fixtures.push(career::Fixture {
        id: 999_002,
        competition_id: comp_id,
        kind: career::FixtureKind::Cup,
        round: 1,
        round_name: "Round 1".into(),
        date: c.date,
        home: ai_club,
        away: world.clubs.iter().find(|cl| cl.id != user_club && cl.id != ai_club).unwrap().id,
        neutral: false,
        knockout: true,
        result: None,
        leg: 0,
        venue: None,
        kickoff: 15 * 60,
        televised: false,
    });
    let ai_own_cup = career::will::objections(&world, &c, ai_club, &ai_slots, &ai_plans, &ins, &ai_takers, &ai_lineup);
    assert!(
        ai_own_cup.iter().find(|o| o.refuse == career::will::Refuse::ShootLess).unwrap().follows,
        "AI club should receive +8 discipline bonus for its own Cup match"
    );
}

#[test]
fn club_reset_clears_summons_and_language_courses_and_weekly_prunes_departed() {
    let (_, mut world, mut c) = start(26);
    let pid = a_player(&world, &c);
    let other_club = world.clubs.iter().find(|cl| cl.id != c.club_id).unwrap().id;

    c.talk.summons.insert(
        Who::Player(pid).key(),
        fsw_core::talk::SummonOverride {
            date: c.date,
            place: agenda::Place::Office,
            until: 18 * 60,
            doing: "Meeting the manager".into(),
            town: None,
        },
    );
    c.talk.language_courses.push(fsw_core::talk::LanguageCourse {
        who: Who::Player(pid),
        language: "Spanish".into(),
        club_paid: true,
        started: c.date,
        weekly_cost: 600,
    });

    // If a player leaves the club, weekly language courses drop him without billing the club.
    let bal_before = world.club(c.club_id).unwrap().finances.balance;
    world.players.iter_mut().find(|p| p.id == pid).unwrap().club_id = Some(other_club);
    fsw_core::talk::language_courses_weekly(&mut world, &mut c);
    assert!(c.talk.language_courses.is_empty(), "departed player's language course must be pruned");
    assert_eq!(world.club(c.club_id).unwrap().finances.balance, bal_before, "departed player must not bill current club");

    // Resetting club clears summons and language courses.
    c.talk.language_courses.push(fsw_core::talk::LanguageCourse {
        who: Who::Player(pid),
        language: "French".into(),
        club_paid: true,
        started: c.date,
        weekly_cost: 600,
    });
    fsw_core::talk::life::reset_club(&mut c);
    assert!(c.talk.summons.is_empty());
    assert!(c.talk.language_courses.is_empty());
}

