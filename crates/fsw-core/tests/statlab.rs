//! Stat Finder: the match book, questions, with-and-without and insights.

use fsw_core::career::statlab::{self, query, query::PlayerCond, Query};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::World;
use fsw_core::{generate, Pack};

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

#[test]
fn the_book_answers_questions() {
    let (pack, mut world, mut c) = setup(31);
    run_days(&mut world, &mut c, &pack, 150);
    let club = c.club_id;
    let played: Vec<_> = c.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club || f.away == club)).collect();
    let book: Vec<_> = c.statlab.matches.iter().filter(|m| m.season == c.season.year).cloned().collect();
    assert!(played.len() >= 10, "only {} matches played", played.len());
    assert_eq!(book.len(), played.len(), "every match is kept");
    for m in &book {
        assert!(m.lineups);
        assert_eq!(m.players.iter().filter(|p| p.part == statlab::Part::Start).count(), 11);
        assert_eq!(m.goals.iter().filter(|g| g.ours).count(), usize::from(m.gf));
        assert_eq!(m.goals.iter().filter(|g| !g.ours).count(), usize::from(m.ga));
        assert!(!m.formation.is_empty() && !m.opp_formation.is_empty());
    }

    // The plain question covers every competitive match.
    let all = query::run(&world, &c, &Query::default());
    let competitive = book.iter().filter(|m| m.cat != statlab::Cat::Friendly).count() as u32;
    assert_eq!(all.n, competitive);
    let s = &all.summary;
    assert_eq!(s.w + s.d + s.l, s.n);
    assert_eq!(s.wga, s.ga, "the whole match counts every goal");
    assert!(all.baseline.is_none());
    assert_eq!(all.rows.len() as u32, all.n);

    // Halves add up to the whole match.
    let half = |from, to| query::run(&world, &c, &Query { from, to, focus: "conceded".into(), ..Query::default() }).summary;
    let (a, b) = (half(0, 45), half(46, 120));
    assert_eq!(a.wga + b.wga, s.ga);
    assert_eq!(a.wgf + b.wgf, s.gf);
    assert!(a.minutes > 0);

    // Score state splits the goals too.
    let st = |state: &str| query::run(&world, &c, &Query { state: state.into(), ..Query::default() }).summary;
    assert_eq!(st("leading").wgf + st("level").wgf + st("behind").wgf, s.gf);

    // A player's matches with and without him add up.
    let id = book[0].players[0].id;
    let with = |mode: &str| query::run(&world, &c, &Query { players: vec![PlayerCond { player: id, mode: mode.into() }], ..Query::default() });
    let (p, np) = (with("played"), with("not_played"));
    assert_eq!(p.n + np.n, all.n);
    assert!(p.baseline.is_some());
    assert!(p.headline.contains("when"), "{}", p.headline);
    let on = with("on_pitch").summary;
    let off = with("off_pitch").summary;
    assert_eq!(on.wgf + off.wgf, s.gf, "on and off the pitch split the goals");

    // Back lines and formations filter by shape.
    let shape = book[0].formation.clone();
    let f = query::run(&world, &c, &Query { formation: format!("f:{shape}"), ..Query::default() });
    assert!(f.n >= 1 && f.rows.iter().all(|r| r.formation == shape));

    // With and without.
    let imp = query::impact(&world, &c, &Query::default());
    assert_eq!(imp.n, all.n);
    for r in &imp.rows {
        assert_eq!(r.with.n + r.without.n, imp.n, "{}", r.name);
        assert_eq!(r.with.n, r.apps);
    }

    // Insights: each one re-runs to the record it claims.
    let found = statlab::insights::find(&world, &c);
    for i in &found {
        let r = query::run(&world, &c, &i.query);
        assert!(r.n > 0, "{}", i.headline);
        assert!(i.n <= r.n, "{}: {} > {}", i.headline, i.n, r.n);
        if i.query.focus == "results" && i.category != "Form" {
            assert_eq!(r.n, i.n, "{}", i.headline);
            assert_eq!(r.tone, i.tone, "{} / {}", i.headline, r.headline);
        }
    }

    // The view, saved stats and a save round trip.
    statlab::ensure(&world, &mut c);
    let v = statlab::view(&world, &c);
    assert_eq!(v.this_season as usize, book.len());
    assert!(v.players.iter().any(|p| p.apps > 0));
    let saved = statlab::save(&world, &mut c, "Clean sheets", Query { focus: "conceded".into(), ..Query::default() }).unwrap();
    assert_eq!(saved.len(), 1);
    assert!(!saved[0].headline.is_empty());
    let json = serde_json::to_string(&c).unwrap();
    let back: Career = serde_json::from_str(&json).unwrap();
    assert_eq!(back.statlab, c.statlab);
    assert!(statlab::unsave(&world, &mut c, saved[0].id).is_empty());
}

#[test]
fn old_saves_get_this_seasons_results() {
    let (pack, mut world, mut c) = setup(32);
    run_days(&mut world, &mut c, &pack, 70);
    let n = c.statlab.matches.len();
    assert!(n > 0);
    c.statlab = Default::default();
    statlab::ensure(&world, &mut c);
    assert_eq!(c.statlab.matches.len(), n);
    assert!(c.statlab.matches.iter().all(|m| !m.lineups));
    // Player questions skip them and say so; goal questions still work.
    let r = query::run(&world, &c, &Query { players: vec![PlayerCond { player: 1, mode: "played".into() }], ..Query::default() });
    assert_eq!(r.n, 0);
    assert!(r.no_lineups > 0);
    let all = query::run(&world, &c, &Query::default());
    assert!(all.n > 0);
    // Running ensure again adds nothing.
    statlab::ensure(&world, &mut c);
    assert_eq!(c.statlab.matches.len(), n);
}
