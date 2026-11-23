//! Charts on the ordinary screens: player profile, match details, squad,
//! finances, league tables, and the value log of watched players.

use fsw_core::career::statlab::hub::{visuals, Chart, Panel};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::World;
use fsw_core::{generate, Pack};
use serde_json::json;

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
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Sacked => return,
            _ => {}
        }
    }
}

fn find<'a>(panels: &'a [Panel], key: &str) -> &'a Panel {
    panels.iter().find(|p| p.key == key).unwrap_or_else(|| panic!("no panel {key}: {:?}", panels.iter().map(|p| &p.key).collect::<Vec<_>>()))
}

#[test]
fn every_screen_gets_its_charts() {
    let (pack, mut world, mut c) = setup(41);
    // Watch a player at another club from the start, for his value trend.
    let target = world.players.iter().filter(|p| p.club_id.is_some() && p.club_id != Some(c.club_id)).max_by_key(|p| p.ability).unwrap().id;
    c.market.shortlist.push(target);
    run_days(&mut world, &mut c, &pack, 130);
    let club = c.club_id;

    // ---- player profile: one of ours who has played.
    let ours = world.players.iter().filter(|p| p.club_id == Some(club)).max_by_key(|p| c.players.get(&p.id).map(|s| s.apps).unwrap_or(0)).unwrap();
    let ps = visuals::page(&world, &c, "player", &json!({ "player": ours.id })).unwrap();
    assert_eq!(ps.iter().map(|p| p.key.as_str()).collect::<Vec<_>>(), ["shape", "form", "heat", "value"]);
    match &find(&ps, "shape").chart {
        Chart::Radar { axes, series } => {
            assert!(axes.len() >= 6);
            assert_eq!(series.len(), 2);
            assert!(series.iter().all(|s| s.values.len() == axes.len() && s.values.iter().all(|v| (1.0..=100.0).contains(v))));
        }
        other => panic!("shape is {other:?}"),
    }
    match &find(&ps, "form").chart {
        Chart::Line { series, x_ticks, .. } => {
            let n = series[0].points.len();
            assert!((2..=10).contains(&n), "{n} ratings");
            assert_eq!(x_ticks.len(), n);
            assert!(series[0].points.iter().all(|p| (1.0..=10.0).contains(&p.1)));
        }
        other => panic!("form is {other:?}"),
    }
    match &find(&ps, "heat").chart {
        Chart::Pitch { .. } => {}
        // Locked behind the analysts' level, or explained.
        Chart::Text { .. } => {}
        other => panic!("heat is {other:?}"),
    }
    match &find(&ps, "value").chart {
        Chart::Line { series, .. } => assert!(series[0].points.len() >= 10, "weekly values"),
        other => panic!("value is {other:?}"),
    }

    // ---- a watched player at another club has a value trend too.
    assert!(c.statlab.watched.get(&target).is_some_and(|v| v.len() >= 4), "watched values: {:?}", c.statlab.watched.get(&target));
    let tp = visuals::page(&world, &c, "player", &json!({ "player": target })).unwrap();
    assert!(matches!(find(&tp, "value").chart, Chart::Line { .. }));
    // Not watched, not ours: an explanation instead of a line.
    let other = world.players.iter().find(|p| p.club_id.is_some() && p.club_id != Some(club) && !c.statlab.watched.contains_key(&p.id)).unwrap();
    let op = visuals::page(&world, &c, "player", &json!({ "player": other.id })).unwrap();
    assert!(matches!(find(&op, "value").chart, Chart::Text { .. }));

    // ---- match details: our last match has the full set, another match the goals race.
    let mine = c.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club || f.away == club)).max_by_key(|f| (f.date, f.id)).unwrap();
    let mp = visuals::page(&world, &c, "match", &json!({ "fixture": mine.id })).unwrap();
    for k in ["momentum", "xg", "shots", "network_us", "network_them"] {
        find(&mp, k);
    }
    assert_eq!(find(&mp, "xg").title, "xG race");
    let elsewhere = c.season.fixtures.iter().find(|f| f.result.is_some() && f.home != club && f.away != club).unwrap();
    let ep = visuals::page(&world, &c, "match", &json!({ "fixture": elsewhere.id })).unwrap();
    match &find(&ep, "goals").chart {
        Chart::Line { series, .. } => {
            let r = elsewhere.result.as_ref().unwrap();
            assert_eq!(series[0].points.last().unwrap().1, f32::from(r.home_goals));
            assert_eq!(series[1].points.last().unwrap().1, f32::from(r.away_goals));
        }
        other => panic!("goals is {other:?}"),
    }

    // ---- squad: the hierarchy map covers the seniors; contracts run soonest first.
    let sq = visuals::page(&world, &c, "squad", &json!({})).unwrap();
    let seniors = world.squad(club).filter(|p| p.squad == fsw_core::model::SquadRole::Senior).count();
    match &find(&sq, "hierarchy").chart {
        Chart::Scatter { points, .. } => {
            assert_eq!(points.len(), seniors);
            assert!(points.iter().all(|p| p.player.is_some() && (-100.0..=100.0).contains(&p.y)));
        }
        other => panic!("hierarchy is {other:?}"),
    }
    match &find(&sq, "contracts").chart {
        Chart::Timeline { rows, from, to, .. } => {
            assert!(rows.len() >= 15);
            assert!(rows.windows(2).all(|w| w[0].to <= w[1].to));
            assert!(rows.iter().all(|r| r.to >= *from && r.to <= *to + 0.01));
        }
        other => panic!("contracts is {other:?}"),
    }

    // ---- finances: what comes in equals what goes out (with the bank or the surplus).
    let fp = visuals::page(&world, &c, "finances", &json!({})).unwrap();
    match &find(&fp, "flow").chart {
        Chart::Flow { inputs, outputs, .. } => {
            let a: f32 = inputs.iter().map(|x| x.value).sum();
            let b: f32 = outputs.iter().map(|x| x.value).sum();
            assert!((a - b).abs() <= a.max(1.0) * 1e-4, "{a} in, {b} out");
            assert!(inputs.iter().any(|x| x.label == "Television"));
        }
        other => panic!("flow is {other:?}"),
    }
    match &find(&fp, "budgets").chart {
        Chart::Budget { bars } => {
            assert!(bars[0].limit.is_some());
            assert!(!bars[0].text.is_empty());
        }
        other => panic!("budgets is {other:?}"),
    }
    // The Finances page carries the same charts.
    let page = fsw_core::career::extra::finance::page(&world, &c);
    let js = serde_json::to_string(&page).unwrap();
    assert!(js.contains("\"kind\":\"chart\"") && js.contains("\"type\":\"flow\""));

    // ---- league: a line per club, places 1 to n, and the points gap.
    let comp = world.club(club).unwrap().competition_id;
    let lp = visuals::page(&world, &c, "league", &json!({ "competition": comp })).unwrap();
    let n = c.season.leagues[&comp].len();
    match &find(&lp, "positions").chart {
        Chart::Rank { teams, series, zones, .. } => {
            assert_eq!(usize::from(*teams), n);
            assert_eq!(series.len(), n);
            assert_eq!(series.iter().filter(|s| s.colour == "us").count(), 1);
            assert!(series.iter().all(|s| s.points.iter().all(|p| p.1 >= 1.0 && p.1 <= n as f32)));
            // Each round is a full ranking.
            let rounds = series[0].points.len();
            for i in 0..rounds {
                let mut places: Vec<i32> = series.iter().map(|s| s.points[i].1 as i32).collect();
                places.sort_unstable();
                assert_eq!(places, (1..=n as i32).collect::<Vec<_>>());
            }
            assert!(!zones.is_empty());
        }
        other => panic!("positions is {other:?}"),
    }
    match &find(&lp, "gap").chart {
        Chart::Line { series, zero, .. } => {
            assert!(*zero);
            assert!(series.len() >= 2);
        }
        other => panic!("gap is {other:?}"),
    }

    assert!(visuals::page(&world, &c, "nowhere", &json!({})).is_err());
}
