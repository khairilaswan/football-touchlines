//! Regression tests for the analytics, StatLab, and quick-sim audit fixes.

use fsw_core::career::statlab::{self, hub};
use fsw_core::career::{self, Seat};
use fsw_core::matchsim::{self, EventKind, MatchConditions, MatchPlayer, TeamSheet, Weather};
use fsw_core::model::{Attributes, Id};
use fsw_core::pack::Pack;
use fsw_core::tactics::formation_slots;
use fsw_core::worldgen::generate;
use serde_json::json;

fn test_sheet(id: Id) -> TeamSheet {
    let slots = formation_slots("4-4-2");
    let starters: Vec<MatchPlayer> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| MatchPlayer {
            id: id * 100 + i as Id,
            name: format!("P{i}"),
            number: i as u8 + 1,
            natural_position: s.position,
            ability: 65,
            attributes: Attributes::from_values(&vec![65; Attributes::NAMES.len()]),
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
    let bench = starters
        .iter()
        .take(7)
        .enumerate()
        .map(|(i, p)| {
            let mut b = p.clone();
            b.id = id * 100 + 50 + i as Id;
            b.name = format!("B{i}");
            b.number = 12 + i as u8;
            b
        })
        .collect();
    TeamSheet { club_id: id, formation: "4-4-2".into(), slots, starters, bench, ..TeamSheet::default() }
}

#[test]
fn quick_sim_keeps_departed_subs_sums_possession_and_emits_et_shots() {
    let (home, away) = (test_sheet(1), test_sheet(2));
    let mut saw_departed_sub = false;
    let mut saw_et_goal = false;
    for seed in 1u64..=400 {
        let cond = MatchConditions {
            pitch_length: 105.0,
            pitch_width: 68.0,
            weather: Weather::Clear,
            home_advantage: true,
            referee_strictness: 95,
            referee: Default::default(),
            pitch: 20,
            temperature: 14,
            knockout: seed % 4 == 0,
            seed: seed * 7919 + 1,
            aggregate: [0, 0],
        };
        let o = matchsim::quick::simulate(&home, &away, &cond);
        assert_eq!(o.stats[0].possession + o.stats[1].possession, 100.0, "seed {seed} possession sum");
        let mut subbed_on: Vec<Id> = Vec::new();
        for e in &o.events {
            match e.kind {
                EventKind::Substitution { off, on } => {
                    subbed_on.push(on);
                    if subbed_on.contains(&off) {
                        saw_departed_sub = true;
                    }
                }
                EventKind::Red { player } | EventKind::Injury { player } => {
                    if subbed_on.contains(&player) {
                        saw_departed_sub = true;
                    }
                }
                EventKind::Goal { scorer, .. } if e.minute > 90 => {
                    saw_et_goal = true;
                    assert!(
                        o.events.iter().any(|se| se.minute == e.minute && matches!(se.kind, EventKind::Shot { player, on_target: true, .. } if player == scorer)),
                        "seed {seed} ET goal missing Shot event"
                    );
                }
                _ => {}
            }
        }
        for id in &subbed_on {
            assert!(
                o.players.iter().any(|p| p.id == *id && p.minutes > 0),
                "seed {seed} sub {id} was dropped from outcome.players"
            );
        }
    }
    assert!(saw_departed_sub, "expected at least one sub to depart across 400 seeds");
    assert!(saw_et_goal, "expected at least one ET goal across 400 seeds");
}

#[test]
fn statlab_fog_of_war_polarity_and_ask_routing() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();

    // Pick an unscouted rival player from another club.
    let rival = world
        .players
        .iter()
        .find(|p| p.club_id.is_some() && p.club_id != Some(club))
        .unwrap()
        .id;

    // Hidden, development, and workload tabs must not leak hidden data for an unscouted rival.
    let hidden_view = hub::section(&world, &career, "player", "hidden", &json!({ "player": rival })).unwrap();
    assert_eq!(hidden_view.panels.len(), 1);
    assert!(matches!(hidden_view.panels[0].chart, hub::Chart::Text { .. }), "unscouted rival hidden tab should be gated");

    let dev_view = hub::section(&world, &career, "player", "development", &json!({ "player": rival })).unwrap();
    assert!(matches!(dev_view.panels[0].chart, hub::Chart::Text { .. }), "unscouted rival development tab should be gated");

    let work_view = hub::section(&world, &career, "player", "workload", &json!({ "player": rival })).unwrap();
    assert!(matches!(work_view.panels[0].chart, hub::Chart::Text { .. }), "unscouted rival workload tab should be gated");

    // Own player with high injury proneness / dirtiness should NOT be labeled "(good)".
    let own_id = world.squad(club).next().unwrap().id;
    if let Some(p) = world.players.iter_mut().find(|p| p.id == own_id) {
        p.hidden.injury_proneness = 75;
        p.hidden.dirtiness = 75;
    }
    let own_hidden = hub::section(&world, &career, "player", "hidden", &json!({ "player": own_id })).unwrap();
    if let hub::Chart::Percentiles { rows } = &own_hidden.panels[0].chart {
        for r in rows.iter().filter(|r| r.label.starts_with("Injury proneness") || r.label.starts_with("Dirtiness")) {
            assert!(!r.label.contains("(good)"), "negative trait mislabeled as good: {}", r.label);
            assert!(r.pct.unwrap_or(100) < 50, "high negative trait should invert bar polarity: {:?}", r);
        }
    } else {
        panic!("expected Percentiles chart for own player hidden tab");
    }

    // "our next opponent" should route to opposition report even with "our" in the question.
    let ans = hub::ask::ask(&world, &career, "What are our next opponent's weaknesses?");
    assert_eq!(ans.open.as_ref().map(|o| o.0.as_str()), Some("opposition"));

    // Two-player compare question should pass both players.
    let mut squad_iter = world.squad(club).filter(|p| p.person.last_name.len() >= 4);
    let p1 = squad_iter.next().unwrap();
    let p2 = squad_iter.find(|p| p.person.last_name != p1.person.last_name).unwrap();
    let q = format!("Compare {} and {}", p1.person.full_name(), p2.person.full_name());
    let cmp = hub::ask::ask(&world, &career, &q);
    let open = cmp.open.expect("compare question should produce route");
    assert_eq!(open.0, "player");
    assert_eq!(open.1, "compare");
    assert!(open.2.get("compare").and_then(|v| v.as_array()).is_some_and(|a| !a.is_empty()), "compare args missing second player: {:?}", open.2);
}

#[test]
fn statlab_club_switch_and_backfill_preserve_integrity() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let mut clubs = world.clubs.iter().filter(|c| c.tier == 1).map(|c| c.id);
    let club_a = clubs.next().unwrap();
    let club_b = clubs.next().unwrap();
    let mut career = career::new_career(&mut world, club_a, Seat::club(true, false)).unwrap();

    career.statlab.backfilled = true;
    career.statlab.weeks.push(statlab::detail::Snapshot {
        club_id: 0, // legacy snapshot without club_id
        date: career.date,
        season: career.season.year,
        fan_mood: 10,
        cohesion: 60,
        players: Vec::new(),
    });
    career.news.month_base_year = career.season.year;
    career.news.month_base_comp = world.club(club_a).unwrap().competition_id;
    career.news.month_base.insert(1, career::news::MonthBase { apps: 4, rating_sum: 28.0, goals: 2, assists: 1 });

    // Simulate switching clubs via take_job offer.
    career.extra.jobs.openings.push(career::extra::jobs::Opening {
        club: club_b,
        since: career.date,
        closes: career.date.add_days(14),
        stage: Some(career::extra::jobs::Stage::Offered),
        reply_on: None,
        answers: Vec::new(),
        wage: 10_000,
        years: 2,
        approach: false,
    });
    career::extra::jobs::take_job(&mut world, &mut career, &pack, club_b).unwrap();

    assert_eq!(career.club_id, club_b);
    assert!(!career.statlab.backfilled, "backfilled should reset on club switch");
    assert!(career.news.month_base.is_empty(), "news.month_base should clear on club switch");
    assert_eq!(career.news.month_base_comp, 0);
    // Legacy snapshot from club_a must be stamped to club_a, not blended into club_b.
    assert_eq!(career.statlab.weeks[0].club_id, club_a);
}

#[test]
fn statlab_team_denominators_luck_and_header_threat_units() {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let mut clubs = world.clubs.iter().filter(|c| c.tier == 1).map(|c| c.id);
    let club = clubs.next().unwrap();
    let opp = clubs.next().unwrap();
    let mut career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();

    // 1. Two matches: one with MatchDetail (1.8 xG, 90 min level) and one backfilled without detail.
    // states() and fatigue() must divide xG by detail_mins (90), not full-sample minutes (180).
    let mut d = statlab::detail::MatchDetail::default();
    d.shots.push(statlab::detail::DShot {
        us: true,
        player: 1,
        minute: 40,
        x: 0.9,
        y: 0.5,
        xg: 1.8,
        on_target: true,
        goal: false,
        header: true,
        phase: fsw_core::matchsim::analysis::Phase::OpenPlay,
    });
    let base_match = statlab::BookMatch {
        fixture_id: 9001,
        club_id: club,
        season: career.season.year,
        date: career.date,
        competition_id: world.club(club).unwrap().competition_id,
        cat: statlab::Cat::League,
        round: "1".into(),
        opponent_id: opp,
        venue: statlab::Venue::Home,
        gf: 0,
        ga: 0,
        extra_time: false,
        penalties: None,
        formation: "4-4-2".into(),
        oop_formation: None,
        opp_formation: "4-4-2".into(),
        style: None,
        our_rep: 70,
        opp_rep: 70,
        xg_for: 1.8,
        xg_against: 0.0,
        shots_for: 1,
        shots_against: 0,
        possession: 50.0,
        goals: Vec::new(),
        players: Vec::new(),
        reds: Vec::new(),
        lineups: true,
        detail: Some(Box::new(d)),
    };
    let mut no_detail = base_match.clone();
    no_detail.fixture_id = 9002;
    no_detail.detail = None;
    career.statlab.matches.push(base_match);
    career.statlab.matches.push(no_detail);

    let states_view = hub::section(&world, &career, "team", "states", &json!({})).unwrap();
    let table = states_view.panels.iter().find(|p| p.key == "state_table").unwrap();
    if let hub::Chart::Table { rows, .. } = &table.chart {
        let level_row = rows.iter().find(|r| r.cells[0] == "Level").unwrap();
        // 1.8 xG over 90 detail minutes = 1.80 / 90 (not 0.90 / 90).
        assert_eq!(level_row.cells[6], "1.80", "states xG/90 should divide by detail_mins only");
    } else {
        panic!("expected Table for state_table");
    }

    // 2. player_analysis header_threat unit parity: a player with 2 headed shots in 90 min
    // should not collapse to 1st percentile against attribute-projected peers.
    let striker = world.squad(club).find(|p| p.position == fsw_core::model::Position::ST).unwrap().id;
    if let Some(d) = career.statlab.matches[0].detail.as_mut() {
        d.shots[0].player = striker;
        let mut s2 = d.shots[0].clone();
        s2.minute = 65;
        d.shots.push(s2);
        d.players.push(statlab::detail::DPlayer {
            id: striker,
            us: true,
            pos: "ST".into(),
            minutes: 90,
            rating: 7.4,
            shots: 2,
            xg: 0.6,
            ..Default::default()
        });
    }
    let pa = hub::player_analysis::build(&world, &career, striker).unwrap();
    let header_metric = pa
        .radar_pages
        .iter()
        .flat_map(|pg| &pg.metrics)
        .find(|m| m.key == "header_threat")
        .expect("header_threat metric present");
    assert!(
        header_metric.percentile >= 30,
        "header_threat with 2 headed shots/90 should not collapse due to unit mismatch: got p{}",
        header_metric.percentile
    );

    // 3. insights::find must not double-count non-consecutive braces (A, B, A) in one match.
    let mut brace_match = career.statlab.matches[1].clone();
    brace_match.fixture_id = 9003;
    brace_match.gf = 3;
    brace_match.ga = 0;
    brace_match.goals = vec![
        statlab::BookGoal { minute: 10, stoppage: 0, ours: true, scorer: striker, assist: None, penalty: false, own_goal: false },
        statlab::BookGoal { minute: 20, stoppage: 0, ours: true, scorer: striker + 1, assist: None, penalty: false, own_goal: false },
        statlab::BookGoal { minute: 30, stoppage: 0, ours: true, scorer: striker, assist: None, penalty: false, own_goal: false },
    ];
    career.statlab.matches.push(brace_match);
    // Only 1 match with striker scoring; if dedup failed without sort, 2 non-consecutive goals would look like 2 matches.
    let ins = statlab::insights::find(&world, &career);
    assert!(
        !ins.iter().any(|i| i.query.players.iter().any(|pc| pc.player == striker && pc.mode == "scored")),
        "a single match brace must not trigger the 3-match scored insight"
    );
}

