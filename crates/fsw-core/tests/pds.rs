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
    let p = world.squad(club).find(|p| p.position != fsw_core::model::Position::GK).unwrap().clone();
    // A hangover nobody told the manager about.
    assert!(cpds::put(&world, &mut c, &p, Kind::Hungover, 1.0, "out late the night before", None));
    let view = cpds::view::player(&world, &c, p.id).unwrap();
    assert!(!view.states.iter().any(|s| s.kind == Kind::Hungover), "hidden");
    assert!(view.hidden_hint, "the profile hints something is up");
    assert_eq!(view.effective.stamina, p.attributes.stamina, "hidden states show base values");
    // A confidence boost staff can see is shown, with its effect.
    cpds::put(&world, &mut c, &p, Kind::ConfidenceBoost, 1.0, "rated 8.4 v Town", None);
    let view = cpds::view::player(&world, &c, p.id).unwrap();
    let s = view.states.iter().find(|s| s.kind == Kind::ConfidenceBoost).expect("staff-visible state shown");
    assert!(s.effect.contains("composure"));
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
