//! Analytics hub: the per-match detail, every screen and tab, Ask the
//! analyst, pins and alerts.

use fsw_core::career::statlab::hub::{self, Chart};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::World;
use fsw_core::{generate, Pack};
use serde_json::{json, Value};

fn setup(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn run_days(world: &mut World, c: &mut Career, pack: &Pack, days: i64) {
    let until = c.date.add_days(days);
    for _ in 0..2000 {
        if c.date >= until {
            return;
        }
        match career::advance_day(world, c, pack) {
            Stop::MatchDay { .. } => {
                let played = career::play_match(world, c, pack, false).unwrap();
                assert!(played.outcome.replay.is_none(), "frames go to the screen only when watched");
            }
            Stop::Sacked => return,
            _ => {}
        }
    }
}

#[test]
fn every_screen_builds_from_real_matches() {
    let (pack, mut world, mut c) = setup(44);
    run_days(&mut world, &mut c, &pack, 120);
    let club = c.club_id;

    // Detail on every match of ours, heat and clips on the latest ones only.
    let ours: Vec<_> = c.statlab.matches.iter().filter(|m| m.club_id == club).collect();
    assert!(ours.len() >= 8, "only {} matches", ours.len());
    let detailed: Vec<_> = ours.iter().filter_map(|m| m.detail.as_ref()).collect();
    assert_eq!(detailed.len(), ours.len(), "every match is analysed");
    for d in &detailed {
        assert!(!d.shots.is_empty() && !d.minutes.is_empty() && !d.players.is_empty());
        assert!(d.players.iter().any(|p| p.us) && d.players.iter().any(|p| !p.us));
        assert!(d.players.iter().filter(|p| p.us).all(|p| p.distance > 0.0 || p.minutes < 5), "distance is sampled");
    }
    let with_clips = detailed.iter().filter(|d| d.clips.is_some()).count();
    assert!(with_clips > 0 && with_clips <= fsw_core::career::statlab::detail::KEEP_CLIPS, "clips on the latest matches only ({with_clips})");
    assert!(detailed.iter().filter(|d| d.heat.is_some()).count() <= 12);
    let last = detailed.last().unwrap();
    let clips = last.clips.as_ref().unwrap();
    let goals = ours.last().unwrap().goals.len();
    assert!(goals == 0 || !clips.clips.is_empty(), "goals are filmed");
    for clip in &clips.clips {
        assert_eq!(clip.frames.len() % clips.frame_len, 0);
        assert!(clip.key_frame < clip.frames.len() / clips.frame_len);
    }
    // Goals in the detail match the score.
    let m = ours.last().unwrap();
    assert_eq!(
        last.shots.iter().filter(|s| s.us && s.goal).count() + m.goals.iter().filter(|g| g.ours && g.own_goal).count(),
        usize::from(m.gf),
        "every goal is a shot"
    );

    // Every league result keeps both sides' numbers.
    let league_results = c.season.fixtures.iter().filter(|f| f.result.is_some() && f.kind == career::calendar::FixtureKind::League).count();
    let with_stats = c.season.fixtures.iter().filter(|f| f.result.as_ref().is_some_and(|r| r.stats.is_some())).count();
    assert!(league_results > 20 && with_stats >= league_results);
    assert!(c.statlab.weeks.len() >= 10, "weekly snapshots: {}", c.statlab.weeks.len());

    // Every screen and tab builds, and its panels serialise.
    let mut panels = 0;
    for (key, _, tabs) in hub::sections() {
        for t in tabs {
            let v = hub::section(&world, &c, key, &t.key, &Value::Null).unwrap_or_else(|e| panic!("{key}/{}: {e}", t.key));
            assert_eq!(v.tab, t.key);
            assert!(!v.panels.is_empty(), "{key}/{} has panels", t.key);
            let keys: std::collections::BTreeSet<&str> = v.panels.iter().map(|p| p.key.as_str()).collect();
            assert_eq!(keys.len(), v.panels.len(), "{key}/{}: panel keys are unique", t.key);
            serde_json::to_string(&v).unwrap();
            panels += v.panels.len();
        }
    }
    assert!(panels >= 100, "{panels} panels");

    // The xG timeline ends at the match's xG.
    let ov = hub::section(&world, &c, "match", "overview", &Value::Null).unwrap();
    let xg = ov.panels.iter().find(|p| p.key == "xg").unwrap();
    if let Chart::Line { series, .. } = &xg.chart {
        let end = series[0].points.last().unwrap().1;
        assert!((end - m.xg_for).abs() < 0.05, "{end} vs {}", m.xg_for);
    } else {
        panic!("the xG timeline is a line chart");
    }

    // A picked player and a comparison.
    let pid = world.players.iter().find(|p| p.club_id == Some(club) && p.position == fsw_core::model::Position::ST).unwrap().id;
    let other =
        world.players.iter().find(|p| p.club_id == Some(club) && p.position == fsw_core::model::Position::ST && p.id != pid).map(|p| p.id).unwrap_or(pid);
    let v = hub::section(&world, &c, "player", "compare", &json!({ "player": pid.to_string(), "compare": [other.to_string()] })).unwrap();
    assert_eq!(v.args["player"], pid.to_string());
    let v = hub::section(&world, &c, "player", "form", &json!({ "player": pid.to_string() })).unwrap();
    assert!(v.panels.iter().any(|p| p.key == "form"));

    // Ask the analyst.
    for q in [
        "How did the last match go?",
        "Are we unlucky this season?",
        "Do we fade after 70 minutes?",
        "Which pairs work best together?",
        "What are the next opponent's weaknesses?",
        "Who is overpaid for his minutes?",
    ] {
        let a = hub::ask::ask(&world, &c, q);
        assert!(!a.text.is_empty() && a.open.is_some(), "{q}: {}", a.text);
        assert!(!a.panels.is_empty(), "{q} comes with a chart");
    }
    let name = world.player(pid).unwrap().person.last_name.clone();
    let a = hub::ask::ask(&world, &c, &format!("How is {name}'s form?"));
    assert_eq!(a.open.as_ref().map(|o| (o.0.as_str(), o.1.as_str())), Some(("player", "form")), "{}", a.text);
    assert!(hub::ask::is_question("what's our xG lately"));

    // Pins and alerts.
    hub::pin(&mut c, "team", "luck", "luck_tiles", Value::Null, "Luck").unwrap();
    hub::pin(&mut c, "player", "form", "form", json!({ "player": pid.to_string() }), "Form").unwrap();
    let d = hub::dashboard(&world, &c);
    assert_eq!(d.pins.len(), 2);
    assert_eq!(d.pins[1].1.key, "form");
    hub::add_alert(&mut c, "losing_run", None, 1.0).unwrap();
    hub::add_alert(&mut c, "no_goals", Some(pid), 1.0).unwrap();
    assert!(hub::add_alert(&mut c, "no_goals", None, 1.0).is_err(), "player alerts need a player");
    let before = c.inbox.len();
    run_days(&mut world, &mut c, &pack, 30);
    let d = hub::dashboard(&world, &c);
    assert_eq!(d.alerts.len(), 2);
    let fired = c.inbox[before..].iter().filter(|m| m.subject == "Analytics alert").count();
    assert!(fired <= 2 + 4, "alerts fire once per streak ({fired})");
}

#[test]
fn analysts_unlock_more() {
    let (pack, mut world, mut c) = setup(45);
    run_days(&mut world, &mut c, &pack, 40);
    let club = c.club_id;
    for s in world
        .staff
        .iter_mut()
        .filter(|s| s.club_id == Some(club) && matches!(s.role, fsw_core::model::StaffRole::HeadPerformanceAnalyst | fsw_core::model::StaffRole::Analyst))
    {
        s.club_id = None;
    }
    let basic = hub::analyst(&world, &c);
    assert_eq!(basic.tier, "Basic");
    let v = hub::section(&world, &c, "match", "pressing", &Value::Null).unwrap();
    assert!(v.panels.iter().any(|p| p.locked.is_some()), "basic analysts cannot see pressing maps");
    let locked = |w: &World| hub::section(w, &c, "match", "passing", &Value::Null).unwrap().panels.iter().filter(|p| p.locked.is_some()).count();
    let before = locked(&world);
    let staff = world.staff.iter_mut().find(|s| s.role == fsw_core::model::StaffRole::HeadPerformanceAnalyst).unwrap();
    staff.club_id = Some(club);
    let a = &mut staff.attributes;
    for v in [&mut a.tactical, &mut a.analysing_data, &mut a.judging_team_data, &mut a.presenting_data, &mut a.man_management] {
        *v = 95;
    }
    assert_eq!(hub::analyst(&world, &c).tier, "Elite");
    let after = locked(&world);
    assert!(after < before, "{after} locked after, {before} before");
}
