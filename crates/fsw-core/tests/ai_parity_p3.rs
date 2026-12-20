//! Phase 3 AI parity tests (Squad Culture):
//! - AI dressing-room dynamics: join dates, hierarchy & cliques, weekly mood
//!   drift, squad cohesion, PDS Divided/UnitedDressingRoom & Homesick hooks,
//!   match-day teamwork cohesion effects, board confidence unrest pressure,
//!   and leader-sale clique fallout.
//! - AI captaincy & leadership groups: seeding captain/vice/third, syncing
//!   `tactic.takers.captain` and `pds::captain_of`, Monday dressing-room mood
//!   effects, captaincy stripping on revolt, and departure succession.
//! - AI discipline: strict vs lenient AI manager punishments, straight red
//!   card fines & ledger/balance accounting, repeat-offender escalation, and
//!   club standards.
//! - Club-switch carryover (including legacy `club_id == 0` backfill) and
//!   preservation of world-wide player moods (`career.talk.moods`).
//! - Legacy save deserialization with `#[serde(default)]`.

use fsw_core::career::dynamics::{self, Dynamics, Tier};
use fsw_core::career::extra::captaincy::{self, Captaincy};
use fsw_core::career::extra::discipline::{self, AiClubDiscipline, AiIncident, Discipline, Kind as DisciplineKind};
use fsw_core::career::extra::jobs::{self, Opening, Stage};
use fsw_core::career::{self, pds, sheets, training, Career, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Id, SquadRole, StaffRole, World};
use fsw_core::pds::Kind as PdsKind;
use fsw_core::{generate, Pack};
use serde_json::json;

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn pick_ai_clubs(world: &World, career: &Career, tier: u8, count: usize) -> Vec<Id> {
    world
        .clubs
        .iter()
        .filter(|c| c.tier == tier && c.id != career.club_id)
        .map(|c| c.id)
        .take(count)
        .collect()
}

fn next_monday(mut d: Date) -> Date {
    while d.weekday() != 0 {
        d = d.add_days(1);
    }
    d
}

#[test]
fn ai_dynamics_weekly_moods_cohesion_pds_match_effects_and_unrest() {
    let (_pack, mut world, mut c) = setup(401, 1);
    let ai_club = pick_ai_clubs(&world, &c, 1, 1)[0];

    // Weekly dynamics seeds join dates, builds hierarchy/cliques, and records cohesion for AI clubs.
    dynamics::weekly(&world, &mut c);
    assert!(c.dynamics.ai_clubs.contains_key(&ai_club));
    assert!(!c.dynamics.ai_clubs[&ai_club].joined.is_empty());
    assert!(dynamics::club_cohesion(&c, ai_club).is_some());
    assert!(!dynamics::hierarchy_for(&world, &c, ai_club).is_empty());
    assert!(!dynamics::cliques_for(&world, &c, ai_club).is_empty());

    // A senior AI player with expiring contract & heavy jadedness should drift downward in mood.
    let seniors: Vec<Id> = world.squad(ai_club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    let stressed = seniors[0];
    if let Some(p) = world.players.iter_mut().find(|p| p.id == stressed) {
        p.hidden.personality.ambition = 85;
        if let Some(con) = &mut p.contract {
            con.expires = c.date.add_days(90);
        }
    }
    c.players.entry(stressed).or_default().jaded = 0.85;
    c.talk.moods.insert(stressed, 0);
    dynamics::weekly(&world, &mut c);
    assert!(
        c.talk.mood(stressed) < 0,
        "AI player with expiring contract and high jadedness should lose morale on weekly tick"
    );

    // Low AI cohesion triggers PDS DividedDressingRoom and penalizes AI match-day teamwork.
    c.dynamics.ai_clubs.get_mut(&ai_club).unwrap().cohesion = 25;
    let divided = pds::context::standing_team(&world, &c, ai_club);
    assert!(
        divided.iter().any(|t| t.kind == PdsKind::DividedDressingRoom),
        "low AI cohesion should emit PDS DividedDressingRoom"
    );

    let mut low_sheet = sheets::build_sheet(&world, &c, ai_club, false);
    for p in low_sheet.starters.iter_mut() {
        p.attributes.teamwork = 80;
    }
    training::match_effects(&world, &c, &mut low_sheet);

    // High AI cohesion + happy squad triggers PDS UnitedDressingRoom and removes teamwork penalty.
    c.dynamics.ai_clubs.get_mut(&ai_club).unwrap().cohesion = 85;
    for &id in &seniors {
        c.talk.moods.insert(id, 30);
    }
    let united = pds::context::standing_team(&world, &c, ai_club);
    assert!(
        united.iter().any(|t| t.kind == PdsKind::UnitedDressingRoom),
        "high AI cohesion and happy squad should emit PDS UnitedDressingRoom"
    );

    let mut high_sheet = sheets::build_sheet(&world, &c, ai_club, false);
    for p in high_sheet.starters.iter_mut() {
        p.attributes.teamwork = 80;
    }
    training::match_effects(&world, &c, &mut high_sheet);
    assert!(
        low_sheet.starters[0].attributes.teamwork < high_sheet.starters[0].attributes.teamwork,
        "divided AI dressing room should reduce match-day teamwork compared to united dressing room"
    );

    // AI join dates feed PDS Homesick for a newly signed, isolated, low-adaptability foreigner.
    let newcomer = seniors[1];
    if let Some(p) = world.players.iter_mut().find(|p| p.id == newcomer) {
        p.person.nationality = "Iceland".into();
        p.hidden.personality.adaptability = 20;
    }
    c.dynamics.ai_clubs.get_mut(&ai_club).unwrap().joined.insert(newcomer, c.date.add_days(-30));
    let cc = pds::context::club_ctx(&world, &c, ai_club);
    let p_ref = world.player(newcomer).unwrap();
    let states = pds::context::standing_player(&world, &c, p_ref, &cc);
    assert!(
        states.iter().any(|t| t.kind == PdsKind::Homesick),
        "recently joined isolated foreign AI player should trigger PDS Homesick"
    );

    // Severe dressing-room unrest lowers AI board confidence and logs throttled unrest news.
    for &id in &seniors {
        c.talk.moods.insert(id, -45);
    }
    let conf_before = c.clubs[&ai_club].board_confidence;
    let news_before = c.news.len();
    dynamics::weekly(&world, &mut c);
    assert!(
        c.clubs[&ai_club].board_confidence < conf_before,
        "severe AI dressing-room unrest should erode board confidence"
    );
    assert!(
        c.dynamics.ai_clubs[&ai_club].last_unrest_news.is_some() && c.news.len() > news_before,
        "severe AI dressing-room unrest at a tier-1/same-league club should generate news"
    );
}

#[test]
fn ai_leader_sale_triggers_clique_and_squad_fallout() {
    let (_pack, world, mut c) = setup(402, 1);
    let ai_club = pick_ai_clubs(&world, &c, 1, 1)[0];

    dynamics::ensure_ai_club(&world, &mut c, ai_club);
    let order = dynamics::hierarchy_for(&world, &c, ai_club);
    let leader_id = order
        .iter()
        .find(|(_, tier, _)| *tier == Tier::TeamLeader)
        .map(|(id, _, _)| *id)
        .expect("AI squad should have at least one TeamLeader");
    let groups = dynamics::cliques_for(&world, &c, ai_club);
    let clique_friends: Vec<Id> = dynamics::clique_of(&groups, leader_id)
        .map(|g| g.members.iter().copied().filter(|&id| id != leader_id).collect())
        .unwrap_or_default();

    let others: Vec<Id> = world
        .squad(ai_club)
        .filter(|p| p.squad == SquadRole::Senior && p.id != leader_id)
        .map(|p| p.id)
        .collect();
    for &id in &others {
        c.talk.moods.insert(id, 0);
    }

    dynamics::on_ai_leader_sold(&world, &mut c, ai_club, leader_id);

    assert!(
        others.iter().all(|&id| c.talk.mood(id) < 0),
        "selling an AI TeamLeader should unsettle remaining senior squad members"
    );
    for &f in &clique_friends {
        assert!(
            c.talk.mood(f) <= -5,
            "clique friends of a sold AI TeamLeader should take at least a -5 morale hit"
        );
    }
}

#[test]
fn ai_captaincy_seeding_monday_mood_strip_and_departure_succession() {
    let (_pack, mut world, mut c) = setup(403, 1);
    let ai_club = pick_ai_clubs(&world, &c, 1, 1)[0];

    c.date = next_monday(c.date);
    captaincy::daily(&world, &mut c);

    let (cap, vice, third) = captaincy::leaders_of(&world, &c, ai_club);
    let cap = cap.expect("AI club should seed a captain");
    let vice = vice.expect("AI club should seed a vice-captain");
    assert!(third.is_some(), "AI club should seed a third captain");
    assert_ne!(cap, vice);
    assert_eq!(c.clubs[&ai_club].tactic.takers.captain, Some(cap));
    assert_eq!(pds::captain_of(&world, &c, ai_club).map(|x| x.0), Some(cap));

    // A happy, high-leadership AI captain lifts unhappy teammates on Monday.
    let teammate = world
        .squad(ai_club)
        .find(|p| p.squad == SquadRole::Senior && p.id != cap && p.id != vice)
        .unwrap()
        .id;
    world.players.iter_mut().find(|p| p.id == cap).unwrap().attributes.leadership = 85;
    c.talk.moods.insert(cap, 35);
    c.talk.moods.insert(teammate, -35);

    c.date = c.date.add_days(7);
    captaincy::daily(&world, &mut c);
    assert!(
        c.talk.mood(teammate) > -35,
        "happy strong AI captain should lift unhappy teammates on Monday"
    );

    // If the captain revolts (mood <= -40) and a steady vice is ready, the AI club strips the armband.
    world.players.iter_mut().find(|p| p.id == vice).unwrap().attributes.leadership = 85;
    c.talk.moods.insert(cap, -45);
    c.talk.moods.insert(vice, 20);
    c.extra.captaincy.ai_clubs.get_mut(&ai_club).unwrap().since = None;

    c.date = c.date.add_days(7);
    captaincy::daily(&world, &mut c);

    let (after_strip_cap, _, _) = captaincy::leaders_of(&world, &c, ai_club);
    assert_eq!(after_strip_cap, Some(vice), "vice-captain should take over when AI captain revolts");
    assert_eq!(c.clubs[&ai_club].tactic.takers.captain, Some(vice));
    assert!(c.talk.mood(cap) < -45, "stripped AI captain should suffer morale fallout");
    assert!(c.talk.mood(vice) >= 28, "newly appointed AI captain should receive +8 pride boost");

    // If the active AI captain departs the club, succession promotes the next leader.
    world.players.iter_mut().find(|p| p.id == vice).unwrap().club_id = None;
    c.date = c.date.add_days(7);
    captaincy::daily(&world, &mut c);

    let (after_depart_cap, _, _) = captaincy::leaders_of(&world, &c, ai_club);
    assert!(after_depart_cap.is_some() && after_depart_cap != Some(vice));
    assert_eq!(c.clubs[&ai_club].tactic.takers.captain, after_depart_cap);
}

#[test]
fn ai_discipline_strict_vs_lenient_fines_ledger_and_repeat_offenders() {
    let (_pack, mut world, mut c) = setup(404, 1);
    let ai = pick_ai_clubs(&world, &c, 1, 2);
    let strict_club = ai[0];
    let lenient_club = ai[1];

    // Configure one strict AI manager (discipline 85) and one lenient AI manager (discipline 25).
    for s in world.staff.iter_mut().filter(|s| s.role == StaffRole::Manager) {
        if s.club_id == Some(strict_club) {
            s.attributes.discipline = 85;
        } else if s.club_id == Some(lenient_club) {
            s.attributes.discipline = 25;
        }
    }

    let p_strict = world
        .squad(strict_club)
        .find(|p| p.squad == SquadRole::Senior && p.contract.as_ref().is_some_and(|con| con.wage_weekly > 0))
        .unwrap()
        .id;
    let strict_wage = world.player(p_strict).unwrap().contract.as_ref().unwrap().wage_weekly;
    let strict_bal_before = world.club(strict_club).unwrap().finances.balance;
    let news_before = c.news.len();
    c.talk.moods.insert(p_strict, 0);

    // Strict manager deals harshly with a training-ground bust-up (fair 2 -> step 3, two weeks' wages).
    let (step, fine) = discipline::ai_incident(&mut world, &mut c, strict_club, p_strict, DisciplineKind::BustUp)
        .expect("strict AI incident applied");
    assert_eq!(step, 3);
    assert_eq!(fine, strict_wage * 2);
    assert_eq!(c.clubs[&strict_club].ledger.fines, strict_wage * 2);
    assert_eq!(world.club(strict_club).unwrap().finances.balance, strict_bal_before + strict_wage * 2);
    assert!(c.talk.mood(p_strict) <= -3, "harsh AI punishment should hurt player mood");
    assert!((discipline::standard_of(&c, strict_club) - 61.0).abs() < 0.01);
    assert!(c.news.len() > news_before, "notable AI bust-up at a tier-1/same-league club should make the news");

    // Lenient manager lets a first-offence straight red off with a warning (fair 2 -> step 1, no fine),
    // which erodes squad standards.
    let p_lenient = world
        .squad(lenient_club)
        .find(|p| p.squad == SquadRole::Senior && p.contract.as_ref().is_some_and(|con| con.wage_weekly > 0))
        .unwrap()
        .id;
    let lenient_wage = world.player(p_lenient).unwrap().contract.as_ref().unwrap().wage_weekly;
    discipline::ai_sent_off(&mut world, &mut c, lenient_club, p_lenient);
    assert_eq!(c.clubs[&lenient_club].ledger.fines, 0);
    assert!((discipline::standard_of(&c, lenient_club) - 59.0).abs() < 0.01);

    // A repeat straight red card within 365 days escalates to a two-week fine even under a lenient manager.
    c.date = c.date.add_days(14);
    discipline::ai_sent_off(&mut world, &mut c, lenient_club, p_lenient);
    assert_eq!(c.clubs[&lenient_club].ledger.fines, lenient_wage * 2);
    assert!((discipline::standard_of(&c, lenient_club) - 62.0).abs() < 0.01);
}

#[test]
fn club_switch_carries_over_phase3_culture_and_preserves_world_moods() {
    let (pack, mut world, mut c) = setup(405, 1);
    let old_club = c.club_id;
    let ai = pick_ai_clubs(&world, &c, 1, 2);
    let new_club = ai[0];
    let third_club = ai[1];

    // Seed dynamics and captaincy across user and AI clubs.
    dynamics::weekly(&world, &mut c);
    c.date = next_monday(c.date);
    captaincy::daily(&world, &mut c);

    // Customize old user club state and simulate legacy club_id == 0 before switching.
    let old_cap = world.squad(old_club).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    let old_vice = world.squad(old_club).filter(|p| p.squad == SquadRole::Senior).nth(1).unwrap().id;
    c.clubs.get_mut(&old_club).unwrap().tactic.takers.captain = Some(old_cap);
    c.extra.captaincy.vice = Some(old_vice);
    c.extra.discipline.standard = 78.0;
    c.extra.discipline.fines = 12_000;

    // Customize new AI club state.
    c.dynamics.ai_clubs.get_mut(&new_club).unwrap().cohesion = 41;
    let new_leaders = captaincy::leaders_of(&world, &c, new_club);
    let new_p = world.squad(new_club).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    c.extra.discipline.ai_clubs.insert(
        new_club,
        AiClubDiscipline {
            standard: 48.0,
            fines: 9_500,
            recent: vec![AiIncident { player: new_p, date: c.date, kind: DisciplineKind::Late, step: 1 }],
        },
    );

    // Set distinctive moods across old club, new club, and a third AI club.
    let third_p = world.squad(third_club).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    c.talk.moods.insert(old_cap, -22);
    c.talk.moods.insert(new_p, 31);
    c.talk.moods.insert(third_p, -18);

    // Simulate pre-Phase-3 save where club_id fields were 0.
    c.dynamics.club_id = 0;
    c.extra.captaincy.club_id = 0;
    c.extra.discipline.club_id = 0;

    c.extra.jobs.openings.push(Opening {
        club: new_club,
        since: c.date,
        closes: c.date.add_days(14),
        approach: true,
        stage: Some(Stage::Offered),
        answers: Vec::new(),
        wage: 50_000,
        years: 2,
        reply_on: None,
    });
    jobs::take_job(&mut world, &mut c, &pack, new_club).expect("take_job succeeds");

    // 1. World-wide player moods survive club switching.
    assert_eq!(c.talk.mood(old_cap), -22);
    assert_eq!(c.talk.mood(new_p), 31);
    assert_eq!(c.talk.mood(third_p), -18);

    // 2. Dynamics archived old club and promoted new club.
    assert_eq!(c.dynamics.club_id, new_club);
    assert!(c.dynamics.ai_clubs.contains_key(&old_club));
    assert!(!c.dynamics.ai_clubs.contains_key(&new_club));
    assert!(c.dynamics.joined.contains_key(&new_p));

    // 3. Captaincy archived old club and promoted new club's leadership group.
    assert_eq!(c.extra.captaincy.club_id, new_club);
    assert_eq!(captaincy::leaders_of(&world, &c, new_club), new_leaders);
    assert_eq!(c.clubs[&new_club].tactic.takers.captain, new_leaders.0);
    let archived_cap = &c.extra.captaincy.ai_clubs[&old_club];
    assert_eq!(archived_cap.captain, Some(old_cap));
    assert_eq!(archived_cap.vice, Some(old_vice));

    // 4. Discipline archived old club and promoted new club's standards, fines, and history.
    assert_eq!(c.extra.discipline.club_id, new_club);
    assert!((c.extra.discipline.standard - 48.0).abs() < 0.01);
    assert_eq!(c.extra.discipline.fines, 9_500);
    assert_eq!(c.extra.discipline.incidents.len(), 1);
    let archived_disc = &c.extra.discipline.ai_clubs[&old_club];
    assert!((archived_disc.standard - 78.0).abs() < 0.01);
    assert_eq!(archived_disc.fines, 12_000);
}

#[test]
fn sacked_manager_archives_former_club_without_double_drift_or_clobber_on_new_job() {
    let (pack, mut world, mut c) = setup(406, 1);
    let old_club = c.club_id;
    let new_club = pick_ai_clubs(&world, &c, 1, 1)[0];

    // Seed while employed, then customize old_club leadership and discipline standard.
    dynamics::weekly(&world, &mut c);
    c.date = next_monday(c.date);
    captaincy::daily(&world, &mut c);
    let old_seniors: Vec<Id> = world.squad(old_club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    let old_cap = old_seniors[0];
    let old_vice = old_seniors[1];
    c.clubs.get_mut(&old_club).unwrap().tactic.takers.captain = Some(old_cap);
    c.extra.captaincy.vice = Some(old_vice);
    c.extra.discipline.standard = 74.0;

    // Sack the manager and advance to an even-week Monday (when assistant dressing-room reports fire).
    c.sacked = true;
    let mut mon = next_monday(c.date.add_days(1));
    while (mon.to_days() / 7) % 2 != 0 {
        mon = mon.add_days(7);
    }
    c.date = mon;
    for &id in &old_seniors {
        c.talk.moods.insert(id, -60);
    }
    let inbox_before = c.inbox.len();

    // Clone before running talk::events::daily so we can prove former-club players drift exactly once.
    let mut single_drift = c.clone();
    dynamics::weekly(&world, &mut single_drift);

    fsw_core::talk::events::daily(&world, &mut c);

    // 1. No double mood drift on the former club, and no stale assistant dressing-room report.
    assert_eq!(
        c.talk.mood(old_seniors[2]),
        single_drift.talk.mood(old_seniors[2]),
        "sacked manager's former club must drift once via weekly_ai, not twice via weekly_moods + weekly_ai"
    );
    assert!(
        !c.inbox[inbox_before..].iter().any(|m| m.subject == "Dressing room report"),
        "sacked manager must not receive assistant dressing-room reports from former club"
    );

    captaincy::daily(&world, &mut c);
    discipline::daily(&mut world, &mut c);

    // 2. Former club archived cleanly into AI maps and treated as AI in PDS standing_team.
    assert!(c.dynamics.ai_clubs.contains_key(&old_club));
    assert!(c.extra.discipline.ai_clubs.contains_key(&old_club));
    let archived_cap_before = c.extra.captaincy.ai_clubs.get(&old_club).cloned().expect("former club archived in captaincy.ai_clubs");
    assert!(archived_cap_before.captain.is_some());
    assert!(archived_cap_before.vice.is_some());
    assert!(archived_cap_before.third.is_some());

    c.dynamics.ai_clubs.get_mut(&old_club).unwrap().cohesion = 25;
    let old_team_states = pds::context::standing_team(&world, &c, old_club);
    let divided = old_team_states.iter().find(|t| t.kind == PdsKind::DividedDressingRoom).expect("archived former club emits DividedDressingRoom");
    assert!(!divided.known, "former club should be evaluated via the AI cohesion branch after sacking");

    // 3. Taking a new job later must NOT clobber the former club's archived AI leadership or discipline.
    c.extra.jobs.openings.push(Opening {
        club: new_club,
        since: c.date,
        closes: c.date.add_days(14),
        approach: true,
        stage: Some(Stage::Offered),
        answers: Vec::new(),
        wage: 50_000,
        years: 2,
        reply_on: None,
    });
    jobs::take_job(&mut world, &mut c, &pack, new_club).expect("take_job succeeds");

    let archived_cap_after = &c.extra.captaincy.ai_clubs[&old_club];
    assert_eq!(archived_cap_after.captain, archived_cap_before.captain);
    assert_eq!(archived_cap_after.vice, archived_cap_before.vice, "post-sacking club switch must not wipe former club's AI vice-captain");
    assert_eq!(archived_cap_after.third, archived_cap_before.third, "post-sacking club switch must not wipe former club's AI third captain");
    assert!(
        c.extra.discipline.ai_clubs[&old_club].standard > 70.0,
        "post-sacking club switch must preserve former club's archived discipline standard"
    );
}

#[test]
fn legacy_phase3_json_deserializes_with_defaults() {
    let dyn_state: Dynamics = serde_json::from_value(json!({})).expect("legacy Dynamics");
    assert_eq!(dyn_state.club_id, 0);
    assert!(dyn_state.ai_clubs.is_empty());

    let cap_state: Captaincy = serde_json::from_value(json!({})).expect("legacy Captaincy");
    assert_eq!(cap_state.club_id, 0);
    assert!(cap_state.ai_clubs.is_empty());

    let disc_state: Discipline = serde_json::from_value(json!({})).expect("legacy Discipline");
    assert_eq!(disc_state.club_id, 0);
    assert!((disc_state.standard - 60.0).abs() < 0.01);
    assert!(disc_state.ai_clubs.is_empty());
}
