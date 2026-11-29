//! Lab tests: sides build, extremes stay safe, matches replay exactly,
//! runs and reports work, files round-trip and the game changes undo.

use std::sync::{Arc, OnceLock};

use super::live::{self, Frames, LabMatch, Segment};
use super::run::{self, Control, Group, Job, Layout, Seeds, Settle, Sim, Stop};
use super::side::{self, Extras, Pool};
use super::watch::{Rules, Severity, RULES};
use super::*;
use crate::model::{Attributes, Id, World};
use crate::{generate, Pack};

fn world() -> &'static World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| generate(&Pack::standard(), 7))
}

fn top_two(w: &World) -> (Id, Id) {
    let mut top: Vec<&crate::model::Club> = w.clubs.iter().filter(|c| c.tier == 1).collect();
    top.sort_by_key(|c| c.id);
    (top[0].id, top[1].id)
}

fn setup(w: &World) -> Setup {
    let (a, b) = top_two(w);
    Setup {
        home: side::club_side(w, None, a).expect("home"),
        away: side::club_side(w, None, b).expect("away"),
        conditions: default_conditions(1),
        knobs: Default::default(),
        switches: Vec::new(),
    }
}

fn seg_of(w: &World, extras: &[crate::model::Player], s: &Setup, id: u32) -> Segment {
    let pool = Pool { world: w, extras };
    segment(&pool, None, s, &Rules::default(), id, "test").expect("segment").0
}

#[test]
fn switches_name_real_numbers() {
    for s in SWITCHES {
        for (key, _) in s.knobs {
            assert!(crate::tuning::knob(key).is_some(), "switch {} names an unknown number {key}", s.id);
        }
    }
}

#[test]
fn ids_are_unique() {
    let mut ids: Vec<&str> = metrics::CATALOGUE.iter().map(|m| m.id).collect();
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n, "metric ids repeat");
    let mut rules: Vec<&str> = RULES.iter().map(|r| r.id).collect();
    let n = rules.len();
    rules.sort_unstable();
    rules.dedup();
    assert_eq!(rules.len(), n, "rule ids repeat");
    for m in metrics::CATALOGUE {
        if let metrics::Combine::Ratio { num, den, .. } = m.combine {
            assert!(metrics::index(num).is_some() && metrics::index(den).is_some(), "{} divides unknown metrics", m.id);
        }
    }
}

#[test]
fn club_sides_build_full_sheets() {
    let w = world();
    let s = setup(w);
    let pool = Pool { world: w, extras: &[] };
    let (seg, views) = segment(&pool, None, &s, &Rules::default(), 0, "x").expect("segment");
    for t in 0..2 {
        assert_eq!(seg.sheets[t].starters.len(), 11);
        assert!(seg.sheets[t].bench.len() <= crate::tactics::BENCH_SIZE());
        assert_eq!(views[t].lineup.len(), 11);
    }
}

#[test]
fn custom_and_synthetic_sides_build() {
    let w = world();
    let mut extras = Extras::default();
    let ids = extras.synthetic(w, 150, "Lab").expect("synthetic");
    assert_eq!(ids.len(), 18);
    let (a, _) = top_two(w);
    let squad: Vec<Id> = w.squad(a).map(|p| p.id).take(16).collect();
    let copies = extras.copy_player(w, squad[0], 2).expect("copies");
    let mut custom = squad.clone();
    custom.extend(copies);
    let s = Setup {
        home: side::custom_side("Custom", custom, "4-3-3", None),
        away: side::custom_side("Synthetic", ids, "4-4-2", Some(150)),
        conditions: default_conditions(3),
        knobs: Default::default(),
        switches: Vec::new(),
    };
    let seg = seg_of(w, &extras.players, &s, 0);
    assert_eq!(seg.sheets[0].starters.len(), 11);
    assert_eq!(seg.sheets[1].starters.len(), 11);
    // Synthetic attributes are past the game's scale.
    assert!(seg.sheets[1].starters.iter().all(|p| p.attributes.values().iter().all(|v| *v == 150)));
}

#[test]
fn same_seed_plays_the_same_however_it_is_run() {
    let w = world();
    let seg = seg_of(w, &[], &setup(w), 0);
    let a = live::play(&seg, 42, false);
    let b = live::play(&seg, 42, false);
    assert_eq!([a.outcome.home_goals, a.outcome.away_goals], [b.outcome.home_goals, b.outcome.away_goals]);
    assert_eq!(a.metrics, b.metrics);
    // Watched in small steps with frames, as the viewer does.
    let mut m = LabMatch::new(&seg, 42);
    let mut steps = 0;
    while !m.finished() && steps < 10_000 {
        m.step(7.0, Frames::Thin(4), steps % 5 == 0);
        steps += 1;
    }
    let c = m.finish(false);
    assert_eq!([c.outcome.home_goals, c.outcome.away_goals], [a.outcome.home_goals, a.outcome.away_goals]);
    assert_eq!(c.metrics, a.metrics, "watching a match changed how it played");
    let (d, replay) = live::replay(&seg, 42);
    assert_eq!(d.metrics, a.metrics);
    assert!(replay.is_some_and(|r| !r.frames.is_empty()));
}

#[test]
fn extremes_stay_safe() {
    let w = world();
    let mut s = setup(w);
    let pool = Pool { world: w, extras: &[] };
    let n = side::bulk_edit(&pool, &mut s.home, &[], &side::PlayerScope::All, &side::AttrScope::All, side::Change::Percent { pct: 200.0 });
    assert!(n > 0);
    side::bulk_edit(&pool, &mut s.away, &[], &side::PlayerScope::All, &side::AttrScope::All, side::Change::Value { value: 1 });
    let seg = seg_of(w, &[], &s, 0);
    let f = live::play(&seg, 9, false);
    for (i, v) in f.metrics.iter().enumerate() {
        assert!(v[0].is_finite() && v[1].is_finite(), "{} is not a number", metrics::CATALOGUE[i].id);
    }
    assert!(f.outcome.home_goals >= f.outcome.away_goals, "a side at 200% lost to a side at 1%");
    let odd: Vec<_> = f.marks.iter().filter(|m| m.severity == Severity::Impossible && m.rule != "superhuman" && m.rule != "goal_fest").collect();
    assert!(odd.is_empty(), "impossible moments at the extremes: {odd:?}");
}

#[test]
fn normal_matches_raise_no_impossible_marks() {
    let w = world();
    let s = setup(w);
    let pool = Pool { world: w, extras: &[] };
    let all = Rules { on: RULES.iter().map(|r| r.id.to_string()).collect(), ..Default::default() };
    let seg = segment(&pool, None, &s, &all, 0, "all rules").unwrap().0;
    let mut seen = Vec::new();
    let mut marks = 0;
    for seed in 100..103 {
        let f = live::play(&seg, seed, false);
        marks += f.marks.len();
        seen.extend(f.marks.into_iter().filter(|m| m.severity == Severity::Impossible).map(|m| (seed, m.rule, m.minute, m.text)));
    }
    assert!(marks > 0, "no moment was bookmarked in three matches");
    assert!(seen.is_empty(), "the detector fired on normal matches: {seen:?}");
}

#[test]
fn grid_runs_pair_seeds_and_report() {
    let w = world();
    let s = setup(w);
    let a = seg_of(w, &[], &s, 0);
    let mut sb = s.clone();
    sb.switches = vec!["fouls".into()];
    let b = seg_of(w, &[], &sb, 1);
    let job = Job {
        layout: Layout::Grid,
        groups: vec![
            Group { id: 0, label: "A".into(), x: None, segment: Arc::new(a) },
            Group { id: 1, label: "No fouls".into(), x: None, segment: Arc::new(b) },
        ],
        per_group: Some(2),
        seeds: Seeds::Each { base: 500 },
        stop: Stop::default(),
        sim: Sim::Engine,
        threads: 2,
        carry: None,
    };
    let ctrl = Control::new(&job);
    run::run(ctrl.clone(), job);
    let p = ctrl.poll(0, 0);
    assert!(p.finished);
    assert_eq!(p.rows.len(), 4);
    let fouls = metrics::index("fouls").unwrap();
    let d = report::difference(&p.rows, 0, 1, fouls, "match");
    assert_eq!(d.pairs, 2);
    assert_eq!(d.b.mean, 0.0, "fouls happened with fouls switched off");
    let sums = report::summarize(&p.rows, &p.groups);
    assert_eq!(sums.len(), 2);
    assert!(!report::gates(&p.rows, 0).is_empty());
    let csv = report::csv(&p.rows, &p.groups, None, true);
    assert_eq!(csv.lines().count(), 5);
}

#[test]
fn series_settles_and_takes_changes() {
    let w = world();
    let seg = seg_of(w, &[], &setup(w), 0);
    let job = Job {
        layout: Layout::Series,
        groups: vec![Group { id: 0, label: "Start".into(), x: None, segment: Arc::new(seg.clone()) }],
        per_group: None,
        seeds: Seeds::Same { seed: 3 },
        stop: Stop { settle: Some(Settle { metric: "goals".into(), scope: "match".into(), error: 0.01, min_matches: 5 }), ..Default::default() },
        sim: Sim::Quick,
        threads: 1,
        carry: None,
    };
    let ctrl = Control::new(&job);
    let id = ctrl.change("Changed", seg).expect("change");
    run::run(ctrl.clone(), job);
    let p = ctrl.poll(0, 0);
    assert!(p.finished);
    assert!(p.rows.len() >= 5 && p.rows.len() < 50, "the series did not settle: {} rows", p.rows.len());
    assert!(p.rows.iter().all(|r| r.group == id));
    assert!(p.reason.unwrap_or_default().contains("settled"));
    let g = report::stat(&p.rows.iter().map(|r| metrics::match_value(&r.metrics, 0)).collect::<Vec<_>>());
    assert_eq!(g.sd, 0.0, "the same seed gave different results");
}

#[test]
fn report_maths() {
    let s = report::stat(&[1.0, 2.0, 3.0, 4.0]);
    assert_eq!(s.n, 4);
    assert!((s.mean - 2.5).abs() < 1e-12);
    assert!((s.sd - 1.290_994).abs() < 1e-5);
    assert!((s.se - 0.645_497).abs() < 1e-5);
    assert_eq!(report::stat(&[]).n, 0);
    let h = report::histogram(&[0.0, 1.0, 2.0, 3.0], 2);
    assert_eq!(h.counts, vec![2, 2]);
}

#[test]
fn files_round_trip_and_refuse_bad_input() {
    let w = world();
    let mut s = setup(w);
    let pool = Pool { world: w, extras: &[] };
    let squad = pool.squad(&s.home);
    let p = squad[0];
    let orig = p.attributes.values()[0];
    s.home.set_edit(p.id, Attributes::NAMES[0], orig.saturating_add(20), orig);
    s.knobs.values.insert("engine.foul_rate".into(), 0.5);
    s.knobs.values.insert("engine.no_such_number".into(), 1.0);
    let extras = Extras::default();
    let input = file::SaveInput {
        about: file::About { name: "Test".into(), ..Default::default() },
        setup: &s,
        world: w,
        extras: &extras,
        rules: None,
        run: None,
        dashboard: None,
        bands: None,
    };
    let f = file::build(input, file::Parts::default());
    let text = file::to_text(&f).unwrap();
    let back = file::parse(&text).unwrap();
    let mut ex = Extras::default();
    let r = file::resolve(back, w, &mut ex);
    let home = r.home.expect("home side");
    assert_eq!(home.edits, s.home.edits);
    assert_eq!(home.source, s.home.source);
    assert_eq!(r.unknown_numbers, vec!["engine.no_such_number".to_string()]);
    assert!(r.knobs.unwrap().values.contains_key("engine.foul_rate"));
    assert!(r.missing.is_empty());
    assert!(file::parse("{\"fsw_lab\": 99}").is_err());
    assert!(file::parse("not json").is_err());
    assert!(file::parse("{\"fsw_tactic\": 1}").is_err());
}

#[test]
fn player_edits_apply_clipped_and_undo() {
    let mut w = world().clone();
    let mut s = setup(&w);
    let (id, i, orig) = {
        let pool = Pool { world: &w, extras: &[] };
        let i = Attributes::NAMES.iter().position(|n| *n == "finishing").unwrap();
        let p = pool.squad(&s.home).into_iter().max_by_key(|p| p.attributes.values()[i]).unwrap();
        (p.id, i, p.attributes.values()[i])
    };
    assert!(orig > 50, "need a player whose 200% passes the game's scale");
    let value = side::cap(orig, false);
    s.home.set_edit(id, "finishing", value, orig);
    let before = w.player(id).unwrap().clone();
    let preview = apply::preview_players(Pool { world: &w, extras: &[] }, &[&s.home]);
    assert_eq!(preview.changes.len(), 1);
    assert_eq!(preview.changes[0].to, 100);
    let (undo, _) = apply::apply_players(&mut w, &Pack::standard(), &preview.changes).unwrap();
    assert_eq!(w.player(id).unwrap().attributes.values()[i], 100);
    assert!(w.meta.edited);
    let (done, skipped) = apply::undo_players(&mut w, &undo);
    assert_eq!((done, skipped.len()), (1, 0));
    let after = w.player(id).unwrap();
    assert_eq!(after.attributes, before.attributes);
    assert_eq!(after.ability, before.ability);
    assert_eq!(after.value, before.value);
}

#[test]
fn ceilings_name_real_attributes() {
    let names = Attributes::NAMES;
    let mut seen = Vec::new();
    for c in side::ceilings() {
        assert!(names.contains(&c.attr), "{} is not an attribute", c.attr);
        assert!(!seen.contains(&c.attr), "{} is listed twice", c.attr);
        assert!((100..=200).contains(&c.at), "{} ceiling {} is outside 100 to 200", c.attr, c.at);
        seen.push(c.attr);
    }
}

#[test]
fn moments_after_a_substitution_name_the_player_on() {
    use crate::matchsim::EventKind;
    let w = world();
    let s = setup(w);
    let pool = Pool { world: w, extras: &[] };
    let all = Rules { on: RULES.iter().map(|r| r.id.to_string()).collect(), ..Default::default() };
    let seg = segment(&pool, None, &s, &all, 0, "all rules").unwrap().0;
    let (mut subs, mut checked) = (0, 0);
    let mut wrong = Vec::new();
    for seed in 100..106 {
        // Background runs play in long steps, so most substitutions fall inside one.
        let f = live::play(&seg, seed, false);
        let changes: Vec<(u32, Id, Id)> = f
            .outcome
            .events
            .iter()
            .filter_map(|e| match e.kind {
                EventKind::Substitution { off, on } => Some((e.frame, off, on)),
                _ => None,
            })
            .collect();
        subs += changes.len();
        for m in &f.marks {
            let Some(p) = m.player else { continue };
            for &(at, off, on) in &changes {
                if (p == off && m.frame > at) || (p == on && m.frame < at) {
                    wrong.push((seed, m.rule.clone(), m.minute, p));
                }
                if m.frame > at && (p == on || p == off) {
                    checked += 1;
                }
            }
        }
    }
    assert!(subs > 0, "no substitutions in six matches");
    assert!(checked > 0, "no moment named a player after a substitution in six matches");
    assert!(wrong.is_empty(), "moments named a player who was not on: {wrong:?}");
}

#[test]
fn ball_placed_twice_for_a_new_half_is_not_a_fast_ball() {
    use super::watch::Tracker;
    use crate::matchsim::PeriodMark;
    let w = world();
    let seg = seg_of(w, &[], &setup(w), 0);
    let all = Rules { on: RULES.iter().map(|r| r.id.to_string()).collect(), ..Default::default() };
    // Still players, and the ball still on the centre spot except where given.
    let frames = |jumps: &[(usize, (i16, i16))]| {
        let mut out = Vec::new();
        for k in 0..40 {
            let ball = jumps.iter().find(|j| j.0 == k).map(|j| j.1).unwrap_or((525, 340));
            out.extend([ball.0, ball.1, 0]);
            for s in 0..22i16 {
                out.extend([100 + 40 * s, 100 + 20 * (s % 11)]);
            }
        }
        out
    };
    // The half ends with the ball placed for a goal kick, then it goes on the
    // centre spot for the kick-off on the next frame.
    let placed = frames(&[(19, (995, 290))]);
    let fast = |periods: &[PeriodMark]| {
        let mut t = Tracker::new(&all, &seg.sheets, (105.0, 68.0), 10.0, 47);
        t.add_periods(periods);
        t.feed(&placed, &[], &[]);
        t.take().iter().filter(|m| m.rule == "ball_too_fast").count()
    };
    let half = PeriodMark { frame: 20, start_minute: 45, length_minutes: 45 };
    assert_eq!(fast(&[half]), 0, "two placements for a new half were taken for a fast ball");
    // The same two jumps in play still count.
    assert_eq!(fast(&[]), 1, "a ball jumping twice in play went unnoticed");
}

#[test]
fn a_wall_at_a_free_kick_is_not_a_swarm() {
    use super::watch::Tracker;
    let w = world();
    let seg = seg_of(w, &[], &setup(w), 0);
    let all = Rules { on: RULES.iter().map(|r| r.id.to_string()).collect(), ..Default::default() };
    // Home's number 9 on the ball 15 m from goal, six away outfielders
    // within 10 m of it, everyone else well away. `rolling` moves the ball
    // (and its taker) a little each frame, so it is in play.
    let frames = |rolling: bool| {
        let mut out = Vec::new();
        for k in 0..40i16 {
            let bx = if rolling { 900 + k } else { 900 };
            out.extend([bx, 340, 0]);
            for s in 0..22i16 {
                let (x, y) = match s {
                    9 => (bx, 345),
                    12..=17 => (870 + 10 * (s - 12), 300),
                    11 => (1030, 340),
                    _ if s < 11 => (200 + 30 * s, 100 + 40 * (s % 5)),
                    _ => (400 + 30 * (s - 11), 600),
                };
                out.extend([x, y]);
            }
        }
        out
    };
    let swarms = |rolling: bool| {
        let mut t = Tracker::new(&all, &seg.sheets, (105.0, 68.0), 10.0, 47);
        t.feed(&frames(rolling), &[], &[]);
        t.take().iter().filter(|m| m.rule == "swarm").count()
    };
    assert_eq!(swarms(false), 0, "a wall round a dead ball was taken for a swarm");
    assert_eq!(swarms(true), 1, "six round the ball in play went unnoticed");
}

#[test]
fn player_roles_and_instructions_reach_the_match() {
    use crate::matchsim::engine::MatchCommand;
    use crate::model::Position;
    use crate::tactics::roles::{default_role, Role};
    use crate::tactics::SlotPlan;
    let w = world();
    let base = seg_of(w, &[], &setup(w), 0);
    // Every outfielder shoots more and presses harder, and the striker plays
    // a role that is not his position's standard one.
    let mut s = setup(w);
    let slots = s.home.tactic.slots();
    let mut plans = s.home.tactic.slot_plans();
    for (p, sl) in plans.iter_mut().zip(&slots) {
        if sl.position != Position::GK {
            p.instructions.shooting = 1;
            p.instructions.pressing = 1;
        }
    }
    let k = slots.iter().rposition(|sl| sl.position != Position::GK).unwrap();
    let pos = slots[k].position;
    let alt = Role::ALL.iter().copied().find(|r| r.fits(pos) && r.in_possession() && *r != default_role(pos)).expect("a second role");
    plans[k].role = alt;
    s.home.tactic.plans = plans;
    s.home.auto_roles = false;
    let seg = seg_of(w, &[], &s, 0);
    let sheet = &seg.sheets[0];
    for (p, sl) in sheet.plans.iter().zip(&sheet.slots) {
        if sl.position != Position::GK {
            assert_eq!((p.instructions.shooting, p.instructions.pressing), (1, 1), "a player instruction did not reach the match");
        }
    }
    assert!(sheet.plans.iter().any(|p| p.role == alt), "the picked role did not reach the match");
    // They change how the match is played.
    assert_ne!(live::play(&seg, 42, false).metrics, live::play(&base, 42, false).metrics, "player instructions changed nothing");
    // And a watched match takes a new plan for a player from the touchline.
    let mut m = LabMatch::new(&base, 42);
    m.step(60.0, Frames::None, false);
    let p = m.snapshot().players.into_iter().find(|p| p.team == 0 && p.on_pitch && p.position != Position::GK).unwrap();
    let mut plan = SlotPlan::new(p.role, Some(p.oop_role));
    plan.instructions = p.instructions.clone();
    plan.instructions.dribbling = 1;
    m.command(0, MatchCommand::Plan { player: p.id, plan }).expect("plan command");
    let after = m.snapshot().players.into_iter().find(|q| q.id == p.id).unwrap();
    assert_eq!(after.instructions.dribbling, 1, "the touchline's player instruction did not take");
}
