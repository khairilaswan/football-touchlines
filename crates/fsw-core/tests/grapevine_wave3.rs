//! Regression tests for Grapevine & Free Will Wave 3 fixes:
//! - Stage >= 2 PersonalArc injection into 1-to-1 LLM prompts
//! - PersonalArc resolution via 1-to-1 talks (Reassure / Criticise / Praise),
//!   club-paid language classes, dressing-room & training mentoring, discipline,
//!   and contract renewal talks
//! - Foreign-nationality check handling nation codes, full nation names, and dual nationalities

use fsw_core::career::extra::discipline::{self, Incident, Kind as DiscKind};
use fsw_core::career::training::{self, Change};
use fsw_core::career::{self, dynamics, Career, Seat};
use fsw_core::model::{SquadRole, World};
use fsw_core::talk::chat::{self, Approach, Kind};
use fsw_core::talk::life::{self, ArcKind, Heard, PersonalArc};
use fsw_core::talk::{negotiate, prompt, Who};
use fsw_core::{generate, Pack};

fn start(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    training::ensure(&world, &mut c);
    (pack, world, c)
}

fn push_arc(c: &mut Career, player: u32, kind: ArcKind, stage: u8) {
    c.talk.life.arcs.retain(|a| a.player != player);
    c.talk.life.arcs.push(PersonalArc {
        player,
        kind,
        stage,
        started: c.date,
        note: format!("Test {kind:?} arc"),
        heard: if stage >= 2 { Some(Heard::Staff) } else { None },
    });
}

#[test]
fn stage_2_personal_arc_is_injected_into_player_prompt_while_stage_1_stays_hidden() {
    let (_, world, mut c) = start(201);
    let pid = world.squad(c.club_id).find(|p| p.squad == SquadRole::Senior).unwrap().id;

    // Stage 1: should NOT appear in 1-to-1 prompt.
    push_arc(&mut c, pid, ArcKind::Homesick, 1);
    let conv_id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == conv_id).unwrap().clone();
    let (pr1, _) = prompt::build(&world, &c, &conv, "How are you settling in?", "");
    assert!(
        !pr1.system.contains("Personal situation (stage"),
        "stage-1 arc should not be injected into prompt: {}",
        pr1.system
    );

    // Stage 2: MUST appear in 1-to-1 prompt.
    push_arc(&mut c, pid, ArcKind::Homesick, 2);
    let (pr2, _) = prompt::build(&world, &c, &conv, "How are you settling in?", "");
    assert!(
        pr2.system.contains("Personal situation (stage 2/3)") && pr2.system.contains("homesickness"),
        "stage-2 Homesick arc must appear in 1-to-1 prompt: {}",
        pr2.system
    );
}

#[test]
fn one_to_one_talks_resolve_matching_personal_arcs_and_protect_extra_grind() {
    let (_, world, mut c) = start(202);
    let seniors: Vec<u32> = world.squad(c.club_id).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).take(4).collect();
    let (p_home, p_party, p_grind, p_agent) = (seniors[0], seniors[1], seniors[2], seniors[3]);

    // 1. Reassure resolves stage-2 Homesick.
    push_arc(&mut c, p_home, ArcKind::Homesick, 2);
    let cid = chat::start(&world, &mut c, Kind::Player { player: p_home }).unwrap();
    let _ = chat::apply(&world, &mut c, cid, "We are behind you, take it step by step.", Some(Approach::Reassure), None).unwrap();
    assert!(life::active_arc(&c, p_home).is_none(), "Reassure should resolve stage-2 Homesick arc");

    // 2. Criticise resolves stage-2 PartySpiral.
    push_arc(&mut c, p_party, ArcKind::PartySpiral, 2);
    let cid = chat::start(&world, &mut c, Kind::Player { player: p_party }).unwrap();
    let _ = chat::apply(&world, &mut c, cid, "Cut out the late nights.", Some(Approach::Criticise), None).unwrap();
    assert!(life::active_arc(&c, p_party).is_none(), "Criticise should resolve stage-2 PartySpiral arc");

    // 3. Criticise must NOT wipe positive ExtraGrind, whereas Praise rewards & completes it.
    push_arc(&mut c, p_grind, ArcKind::ExtraGrind, 2);
    let cid = chat::start(&world, &mut c, Kind::Player { player: p_grind }).unwrap();
    let _ = chat::apply(&world, &mut c, cid, "Step it up.", Some(Approach::Criticise), None).unwrap();
    assert!(life::active_arc(&c, p_grind).is_some(), "Criticise must not delete positive ExtraGrind arc");
    let sharp_before = c.training.players.get(&p_grind).map(|t| t.sharpness).unwrap_or(0.5);
    let _ = chat::apply(&world, &mut c, cid, "Love the extra work you're putting in.", Some(Approach::Praise), None).unwrap();
    assert!(life::active_arc(&c, p_grind).is_none(), "Praise should complete stage-2 ExtraGrind arc");
    let sharp_after = c.training.players.get(&p_grind).map(|t| t.sharpness).unwrap_or(0.0);
    assert!(sharp_after >= sharp_before, "completing ExtraGrind via Praise should reward sharpness");

    // 4. AskFuture / Reassure resolves stage-2 AgentPush.
    push_arc(&mut c, p_agent, ArcKind::AgentPush, 2);
    let cid = chat::start(&world, &mut c, Kind::Player { player: p_agent }).unwrap();
    let _ = chat::apply(&world, &mut c, cid, "You have a big role here.", Some(Approach::Reassure), None).unwrap();
    assert!(life::active_arc(&c, p_agent).is_none(), "Reassure should resolve stage-2 AgentPush arc");
}

#[test]
fn language_class_mentoring_discipline_and_contract_talks_resolve_arcs() {
    let (_, mut world, mut c) = start(203);
    let club = c.club_id;
    let seniors: Vec<u32> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();

    // 1. Club-paid language class resolves Homesick.
    let p_lang = seniors[0];
    if let Some(p) = world.players.iter_mut().find(|p| p.id == p_lang) {
        p.person.nationality = "ESP".into();
        p.languages.clear();
    }
    push_arc(&mut c, p_lang, ArcKind::Homesick, 3);
    fsw_core::talk::start_language_course(&mut world, &mut c, Who::Player(p_lang), Some("English"), true).unwrap();
    assert!(life::active_arc(&c, p_lang).is_none(), "club-paid language class should resolve Homesick arc");

    // 2. Dressing-room mentoring resolves Homesick.
    let mentor = seniors[1];
    let mentee_dyn = seniors[2];
    push_arc(&mut c, mentee_dyn, ArcKind::Homesick, 2);
    dynamics::add_mentoring(&world, &mut c, mentor, vec![mentee_dyn]).unwrap();
    assert!(life::active_arc(&c, mentee_dyn).is_none(), "dynamics mentoring should resolve Homesick arc");

    // 3. Training mentor assignment resolves PartySpiral.
    let young_id = seniors[3];
    let senior_mentor_id = seniors[4];
    if let Some(p) = world.players.iter_mut().find(|p| p.id == young_id) {
        p.person.birth_date = fsw_core::date::Date::new(c.date.year - 20, 1, 1);
    }
    if let Some(p) = world.players.iter_mut().find(|p| p.id == senior_mentor_id) {
        p.person.birth_date = fsw_core::date::Date::new(c.date.year - 29, 1, 1);
    }
    push_arc(&mut c, young_id, ArcKind::PartySpiral, 2);
    training::apply(&world, &mut c, Change::Mentor { player: young_id, mentor: Some(senior_mentor_id) }).unwrap();
    assert!(life::active_arc(&c, young_id).is_none(), "training mentor should resolve PartySpiral arc");

    // 4. Discipline: step 0 ("Let it go") keeps PartySpiral; step 1 ("Warning") resolves it.
    let p_disc = seniors[5];
    push_arc(&mut c, p_disc, ArcKind::PartySpiral, 3);
    c.extra.discipline.incidents.push(Incident {
        id: 501,
        player: p_disc,
        date: c.date,
        kind: DiscKind::Late,
        step: None,
        outcome: String::new(),
    });
    discipline::handle(&mut world, &mut c, 501, 0).unwrap();
    assert!(life::active_arc(&c, p_disc).is_some(), "letting an incident go (step 0) should not resolve PartySpiral");

    c.extra.discipline.incidents.push(Incident {
        id: 502,
        player: p_disc,
        date: c.date,
        kind: DiscKind::Late,
        step: None,
        outcome: String::new(),
    });
    let res = discipline::handle(&mut world, &mut c, 502, 1).unwrap();
    assert!(life::active_arc(&c, p_disc).is_none(), "warning/fining (step >= 1) should resolve PartySpiral");
    assert!(res.contains("late nights"), "discipline outcome should note PartySpiral resolution: {res}");

    // 5. Opening contract renewal talks resolves AgentPush.
    let p_contract = seniors[6];
    if let Some(p) = world.players.iter_mut().find(|p| p.id == p_contract) {
        p.loan = None;
        if let Some(ct) = p.contract.as_mut() {
            ct.expires = c.date.add_days(300);
        }
    }
    push_arc(&mut c, p_contract, ArcKind::AgentPush, 2);
    negotiate::open(&world, &mut c, p_contract, None).unwrap();
    assert!(life::active_arc(&c, p_contract).is_none(), "opening contract talks should resolve AgentPush arc");
}

#[test]
fn homesick_foreign_check_handles_full_nation_names_and_dual_nationalities() {
    let (_, mut world, mut c) = start(204);
    let club = c.club_id;
    let club_code = world.club_nation(club).to_string();
    let club_full_name = world.nation_name(&club_code);
    assert_ne!(club_code, club_full_name, "test requires distinct nation code and full name");

    // Advance to a Monday so weekly_free_will runs in life::daily.
    while c.date.weekday() != 0 {
        c.date = c.date.add_days(1);
    }

    // Configure every senior player to be unhappy with low adaptability, but domestic via
    // either full nation name ("England") or dual nationality (primary "BRA", secondary "ENG").
    let seniors: Vec<u32> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    for (idx, &pid) in seniors.iter().enumerate() {
        c.talk.moods.insert(pid, -25);
        if let Some(p) = world.players.iter_mut().find(|p| p.id == pid) {
            p.hidden.personality.adaptability = 20;
            p.hidden.personality.professionalism = 55;
            p.hidden.personality.extroversion = 50;
            p.hidden.personality.ambition = 50;
            if idx % 2 == 0 {
                p.person.nationality = club_full_name.clone();
                p.person.identity.other_nationalities.clear();
            } else {
                p.person.nationality = "BRA".into();
                p.person.identity.other_nationalities = vec![club_code.clone()];
            }
        }
    }

    // Run life::daily across 30 seeds on Monday — none of these domestic/dual-national players should start Homesick.
    for seed in 1..=30u64 {
        let mut c_try = c.clone();
        c_try.seed = seed * 1009;
        c_try.talk.life.arcs.clear();
        life::daily(&world, &mut c_try);
        assert!(
            !c_try.talk.life.arcs.iter().any(|a| a.kind == ArcKind::Homesick),
            "domestic full-name or dual-national player must not trigger Homesick arc"
        );
    }
}
