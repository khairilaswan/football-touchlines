//! The Performance Dynamics System: states start from what happens, reach
//! the match, stay hidden until found out, and the engine copes with
//! attributes above 100.

use fsw_core::career::{self, pds as cpds, Seat, Stop};
use fsw_core::matchsim::engine::{self, LiveMatch};
use fsw_core::matchsim::{MatchConditions, MatchPlayer, TeamSheet, Weather};
use fsw_core::model::{Attributes, Id};
use fsw_core::pds::{self, Kind};
use fsw_core::tactics::formation_slots;
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (fsw_core::model::World, career::Career, Pack) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.preseason.auto = false;
    (world, c, pack)
}

fn sheet(id: Id, value: u8) -> TeamSheet {
    let slots = formation_slots("4-4-2");
    let starters = slots
        .iter()
        .enumerate()
        .map(|(i, s)| MatchPlayer {
            id: id * 100 + i as Id,
            name: format!("P{i}"),
            number: i as u8 + 1,
            natural_position: s.position,
            ability: 0,
            attributes: Attributes::from_values(&vec![value; Attributes::NAMES.len()]),
            condition: 1.0,
            injury_proneness: 30,
            height_cm: 182,
            left_foot: 40,
            right_foot: 80,
            discipline: 0,
            traits: Vec::new(),
            pds: Default::default(),
            sub_reluctant: false,
            imprints: Vec::new(),
        })
        .collect();
    TeamSheet { club_id: id, name: format!("T{id}"), short_name: format!("T{id}"), formation: "4-4-2".into(), slots, starters, ..TeamSheet::default() }
}

fn cond(seed: u64) -> MatchConditions {
    MatchConditions {
        pitch_length: 105.0,
        pitch_width: 68.0,
        weather: Weather::Clear,
        home_advantage: true,
        referee_strictness: 50,
        referee: Default::default(),
        pitch: fsw_core::matchsim::NEUTRAL_PITCH,
        temperature: 14,
        knockout: false,
        seed,
        aggregate: [0, 0],
    }
}

#[test]
fn the_engine_copes_with_attributes_far_above_100() {
    // Two sides of 130s: nothing breaks, chances are still missed and saved.
    let (mut goals, mut shots, mut saves) = (0u32, 0u32, 0u32);
    for seed in 0..12 {
        let o = engine::simulate_with(&sheet(1, 130), &sheet(2, 130), &cond(seed), false);
        goals += u32::from(o.home_goals + o.away_goals);
        shots += u32::from(o.stats[0].shots + o.stats[1].shots);
        saves += o.events.iter().filter(|e| matches!(e.kind, fsw_core::matchsim::EventKind::Save { .. })).count() as u32;
        assert!(o.home_goals < 15 && o.away_goals < 15);
    }
    assert!(shots > 0 && goals < shots, "goals {goals} shots {shots}");
    assert!(saves > 0, "keepers still save");
    // A side lifted past 100 beats the same side at 100 more often than not.
    let (mut up, mut down) = (0, 0);
    for seed in 0..30 {
        let o = engine::simulate_with(&sheet(1, 100), &sheet(2, 120), &cond(100 + seed), false);
        if o.away_goals > o.home_goals {
            up += 1;
        } else if o.home_goals > o.away_goals {
            down += 1;
        }
    }
    assert!(up > down, "lifted side won {up}, lost {down}");
}

#[test]
fn a_nervous_debut_shows_at_kick_off_and_wears_off() {
    let mut home = sheet(1, 60);
    home.starters[9].pds.debut = true;
    home.starters[9].pds.sensitivity = 1.4;
    let mut live = LiveMatch::new(home, sheet(2, 60), cond(7), [false; 2]);
    let id = 109;
    let has = |live: &LiveMatch| live.snapshot().players.iter().any(|p| p.id == id && p.states.contains(&Kind::NervousDebut));
    assert!(has(&live), "nerves at kick-off");
    live.advance(40.0 * 60.0);
    assert!(!has(&live), "gone after half an hour");
    let o = live.finish();
    assert!(o.pds.iter().any(|m| m.player == id && m.kind == Kind::NervousDebut && m.on));
}

#[test]
fn sensitive_people_are_swept_up_more_than_steady_ones() {
    let mut calm = fsw_core::model::Personality::default();
    calm.pressure = 90;
    calm.temperament = 90;
    calm.professionalism = 90;
    calm.resilience = 90;
    calm.impulsiveness = 10;
    let mut wild = calm.clone();
    wild.pressure = 15;
    wild.temperament = 15;
    wild.professionalism = 20;
    wild.resilience = 20;
    wild.impulsiveness = 90;
    assert!(pds::sensitivity(&wild, 24) > 1.3);
    assert!(pds::sensitivity(&calm, 33) < 0.6);
}

#[test]
fn states_start_reach_the_sheet_and_stay_hidden_until_found_out() {
    let (mut world, mut c, pack) = setup(5151);
    let club = c.club_id;
    // A regular starter, so that he plays the match the state is for.
    let first = fsw_core::career::sheets::build_sheet(&world, &c, club, false).starters.iter().find(|m| m.natural_position != fsw_core::model::Position::GK).unwrap().id;
    let p = world.player(first).unwrap().clone();
    // A hangover nobody told the manager about.
    assert!(cpds::put(&world, &mut c, &p, Kind::Hungover, 1.0, "out late the night before", None));
    let view = cpds::view::player(&world, &c, p.id).unwrap();
    assert!(!view.states.iter().any(|s| s.kind == Kind::Hungover), "hidden");
    assert!(!view.hidden_hint, "PDS v2 removes the magic '?' radar badge");
    assert_eq!(view.effective.stamina, p.attributes.stamina, "hidden states show base values");
    // A confidence boost staff can see is shown, with both qualitative and exact effect.
    cpds::put(&world, &mut c, &p, Kind::ConfidenceBoost, 1.0, "rated 8.4 v Town", None);
    let view = cpds::view::player(&world, &c, p.id).unwrap();
    let s = view.states.iter().find(|s| s.kind == Kind::ConfidenceBoost).expect("staff-visible state shown");
    assert!(s.effect.contains("composure"));
    assert!(s.effect_qualitative.contains("composure") && !s.effect_qualitative.contains('%'), "qualitative text omits raw %");
    assert!(view.effective.composure > p.attributes.composure);
    // Being told reveals it.
    cpds::reveal(&mut c, p.id, "his room-mate told you", true);
    let view = cpds::view::player(&world, &c, p.id).unwrap();
    assert!(view.states.iter().any(|s| s.kind == Kind::Hungover));

    // On match day the sheet carries the states, the attributes change, and
    // the match counts it down.
    for _ in 0..50 {
        if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            break;
        }
    }
    let in_squad = fsw_core::career::sheets::build_sheet(&world, &c, club, false)
        .starters
        .iter()
        .chain(fsw_core::career::sheets::build_sheet(&world, &c, club, false).bench.iter())
        .any(|m| m.id == p.id);
    let played = career::play_match(&mut world, &mut c, &pack, false).unwrap();
    let side = if played.home.club_id == club { &played.home } else { &played.away };
    if in_squad {
        let mp = side.starters.iter().chain(side.bench.iter()).find(|m| m.id == p.id).expect("in the squad");
        assert!(mp.pds.states.iter().any(|s| s.kind == Kind::Hungover));
        assert!(mp.pds.base.is_some(), "attributes changed for the match");
        assert!(mp.attributes.stamina < mp.pds.base.as_ref().unwrap().stamina);
    }
    assert!(!cpds::has(&c, p.id, Kind::Hungover), "one match only");
    assert!(c.pds.reports.iter().any(|r| r.fixture_id == played.fixture.id), "a match report");
}

#[test]
fn pds_v2_counterplay_actions_and_cooldowns() {
    let (world, mut c, _pack) = setup(7171);
    let club = c.club_id;
    let p = world.squad(club).find(|p| p.position != fsw_core::model::Position::GK).unwrap().clone();
    // Give Burnout (Staff-visible) and verify RestFromTraining counterplay clears it and sets FreshLegs rest.
    assert!(cpds::put(&world, &mut c, &p, Kind::Burnout, 1.0, "650 minutes in four weeks", None));
    let opts = cpds::available_actions(&world, &c, p.id);
    assert!(opts.iter().any(|o| o.action == cpds::CounterplayAction::RestFromTraining && !o.on_cooldown));
    let out = cpds::perform_action(&world, &mut c, p.id, cpds::CounterplayAction::RestFromTraining);
    assert!(out.ok);
    assert!(out.cleared.contains(&Kind::Burnout));
    assert!(!cpds::has(&c, p.id, Kind::Burnout));
    assert!(c.pds.rested_until.contains_key(&p.id));
    // Re-running immediately is blocked by cooldown.
    let again = cpds::perform_action(&world, &mut c, p.id, cpds::CounterplayAction::RestFromTraining);
    assert!(!again.ok);

    // Public backing clears Scapegoat and lifts confidence.
    assert!(cpds::put(&world, &mut c, &p, Kind::Scapegoat, 1.0, "blamed in the press", None));
    let back = cpds::perform_action(&world, &mut c, p.id, cpds::CounterplayAction::PublicBacking);
    assert!(back.ok);
    assert!(back.cleared.contains(&Kind::Scapegoat));
    assert!(cpds::has(&c, p.id, Kind::ConfidenceBoost));

    // Matchday preview works for the upcoming fixture.
    let md = cpds::view::matchday(&world, &c, None);
    assert!(md.is_some());
}

#[test]
fn pds_v2_passive_filtering_low_trust_brushoff_and_opponent_scouting() {
    let (mut world, mut c, _pack) = setup(8181);
    let club = c.club_id;
    let p = world.squad(club).find(|p| p.position != fsw_core::model::Position::GK).unwrap().clone();
    // Passive states are marked passive and omitted from compact club_states list.
    assert!(pds::is_passive(Kind::CaptainsArmband));
    assert!(pds::is_passive(Kind::HometownHero));
    assert!(!pds::is_passive(Kind::ConfidenceBoost));
    let club_map = cpds::view::club_states(&world, &c, club);
    for states in club_map.values() {
        assert!(states.iter().all(|s| !s.passive), "club_states excludes passive context chips");
    }

    // Low-trust player brushes off face-to-face chat instead of revealing Close states.
    fsw_core::talk::relations::adjust(&mut c, fsw_core::talk::Who::Player(p.id), fsw_core::talk::Who::User, -60, 0, 0);
    assert!(cpds::put(&world, &mut c, &p, Kind::Distracted, 1.0, "agent talks", None));
    cpds::on_memory(&mut c, fsw_core::talk::Who::Player(p.id), fsw_core::talk::memory::Kind::Talk, &[fsw_core::talk::Who::User], "checked in", 0);
    cpds::settle(&world, &mut c);
    let view = cpds::view::player(&world, &c, p.id).unwrap();
    assert!(!view.states.iter().any(|s| s.kind == Kind::Distracted), "low-trust player brushed off chat");

    // Opposition scouting uncovers hidden opponent states when scout quality is high.
    let opp = world.clubs.iter().find(|x| x.id != club && x.tier == 2).unwrap().id;
    let opp_p = world.squad(opp).find(|x| x.squad == fsw_core::model::SquadRole::Senior).unwrap().clone();
    assert!(cpds::put(&world, &mut c, &opp_p, Kind::Unsettled, 1.0, "unhappy in training", None));
    // Boost our chief scout / scout to guarantee high scouting quality.
    for s in world.staff.iter_mut().filter(|s| s.club_id == Some(club)) {
        if matches!(s.role, fsw_core::model::StaffRole::ChiefScout | fsw_core::model::StaffRole::Scout | fsw_core::model::StaffRole::Analyst) {
            s.attributes.judging_ability = 95;
            s.attributes.tactical = 95;
        }
    }
    let mut uncovered = false;
    for _ in 0..8 {
        if !cpds::scout_opponent(&world, &mut c, opp).is_empty() {
            uncovered = true;
            break;
        }
        c.date = c.date.add_days(1);
    }
    if uncovered {
        let opp_view = cpds::view::player(&world, &c, opp_p.id).unwrap();
        assert!(opp_view.states.iter().any(|s| s.kind == Kind::Unsettled), "scouted opponent state becomes visible");
    }
}

#[test]
fn pds_v2_behavioral_modifiers_affect_match_stats() {
    // SeeingRed / RevengeMatch defenders foul more than FearOfInjury cautious defenders.
    let (mut reckless_fouls, mut cautious_fouls) = (0u32, 0u32);
    for seed in 0..8 {
        let mut s_reckless = sheet(1, 65);
        for mp in &mut s_reckless.starters {
            mp.pds.states.push(fsw_core::matchsim::StateTag { kind: Kind::RevengeMatch, known: true, cause: "grudge".into() });
        }
        let mut s_cautious = sheet(1, 65);
        for mp in &mut s_cautious.starters {
            mp.pds.states.push(fsw_core::matchsim::StateTag { kind: Kind::FearOfInjury, known: true, cause: "return".into() });
        }
        let opp = sheet(2, 65);
        let o_r = engine::simulate_with(&s_reckless, &opp, &cond(900 + seed), false);
        let o_c = engine::simulate_with(&s_cautious, &opp, &cond(900 + seed), false);
        reckless_fouls += u32::from(o_r.stats[0].fouls);
        cautious_fouls += u32::from(o_c.stats[0].fouls);
    }
    assert!(reckless_fouls > cautious_fouls, "reckless fouls ({reckless_fouls}) should exceed cautious fouls ({cautious_fouls})");
}

#[test]
fn a_few_months_of_football_bring_states_and_reports() {
    let (mut world, mut c, pack) = setup(6262);
    let mut matches = 0;
    for _ in 0..400 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
                matches += 1;
                if matches >= 14 {
                    break;
                }
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            _ => {}
        }
    }
    assert!(matches >= 10);
    let states: usize = c.pds.players.values().map(|v| v.len()).sum();
    assert!(states > 0 || !c.pds.log.is_empty(), "states started");
    assert!(!c.pds.reports.is_empty());
    let ov = cpds::view::overview(&world, &c);
    assert!(ov.available);
    assert!(ov.talk_power > 0.5 && ov.talk_power < 1.6);
    // AI clubs are no longer all fully drilled.
    let other = world.clubs.iter().find(|x| x.id != c.club_id && x.tier == 2).unwrap().id;
    let mut s = fsw_core::career::sheets::build_sheet(&world, &c, other, false);
    fsw_core::career::training::match_effects(&world, &c, &mut s);
    assert!(s.drill.in_possession < 1.0, "AI drill {}", s.drill.in_possession);
}
