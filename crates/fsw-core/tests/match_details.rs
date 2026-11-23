//! Match details: every result in the world keeps its line-ups, ratings,
//! cards, substitutions and assists; a match to come shows a preview; old
//! results without them still load; the assistant answers from the results.

use fsw_core::career::{self, assistant, matchinfo, FixtureKind, Seat, Stop};
use fsw_core::{generate, Pack};

fn play_days(world: &mut fsw_core::model::World, c: &mut career::Career, pack: &Pack, days: usize) {
    for _ in 0..days {
        if let Stop::MatchDay { .. } = career::advance_day(world, c, pack) {
            career::play_match(world, c, pack, false).unwrap();
        }
    }
}

#[test]
fn played_and_upcoming_details() {
    let pack = Pack::england();
    let mut world = generate(&pack, 4242);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.preseason.auto = false;
    // Play into the season until a few league rounds are done.
    let start = c.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League).map(|f| f.date).min().unwrap();
    let days = c.date.days_until(start).max(0) as usize + 25;
    play_days(&mut world, &mut c, &pack, days);

    // A league match between two other clubs.
    let f = c
        .season
        .fixtures
        .iter()
        .find(|f| f.kind == FixtureKind::League && f.result.is_some() && f.home != club && f.away != club)
        .expect("an AI v AI result")
        .clone();
    let d = matchinfo::details(&world, &c, f.id).unwrap();
    assert!(d.played);
    let r = f.result.as_ref().unwrap();
    assert_eq!(d.goals.len(), usize::from(r.home_goals + r.away_goals));
    for side in 0..2 {
        assert_eq!(d.lineups[side].iter().filter(|l| l.started).count(), 11, "eleven starters each side");
        assert!(d.lineups[side].iter().all(|l| !l.name.is_empty()));
    }
    assert!(d.player_of_match.is_some());
    assert!(d.stats.is_some());
    assert!(d.formations.is_some());
    assert!(d.conditions.is_some());
    assert!(d.half_time.is_some());
    // Every substitute who came on is in the line-up with his minute.
    for e in d.events.iter().filter(|e| e.kind == "sub") {
        let on = e.other_id.unwrap();
        let line = d.lineups[usize::from(e.team)].iter().find(|l| l.id == on).expect("sub in the line-up");
        assert_eq!(line.on, Some(e.minute));
    }
    // Some match somewhere had an assist and a card recorded.
    let all: Vec<_> = c.season.fixtures.iter().filter_map(|f| f.result.as_ref()).collect();
    assert!(all.iter().any(|r| r.goals.iter().any(|g| g.assist.is_some())));
    assert!(all.iter().any(|r| r.events.iter().any(|e| e.2 == 1)));

    // A match still to come.
    let next = c.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && f.result.is_none()).min_by_key(|f| f.date).unwrap().clone();
    let p = matchinfo::details(&world, &c, next.id).unwrap();
    assert!(!p.played);
    assert!(p.lineups[0].is_empty() && p.goals.is_empty());
    assert!(!p.kickoff.is_empty() && !p.venue.is_empty());
    assert!(p.standing[0].is_some() && p.standing[1].is_some());
    assert!(p.standing[0].as_ref().unwrap().played > 0);

    // Results saved before this update (no line-ups) still load and show.
    let mut json = serde_json::to_value(r).unwrap();
    let o = json.as_object_mut().unwrap();
    o.remove("players");
    o.remove("events");
    o.remove("formations");
    for g in o.get_mut("goals").unwrap().as_array_mut().unwrap() {
        g.as_object_mut().unwrap().remove("assist");
    }
    let old: career::calendar::FixtureResult = serde_json::from_value(json).unwrap();
    assert!(old.players.is_empty() && old.events.is_empty());
    let i = c.season.fixtures.iter().position(|x| x.id == f.id).unwrap();
    c.season.fixtures[i].result = Some(old);
    let d = matchinfo::details(&world, &c, f.id).unwrap();
    assert!(d.lineups[0].is_empty());
    assert!(!d.notes.is_empty(), "says line-ups were not kept");

    // The assistant answers from the game's own results.
    let home = world.club(next.home).unwrap().name.clone();
    let away = world.club(next.away).unwrap().name.clone();
    let reply = assistant::handle(&world, &mut c, &format!("when is {home} v {away}?"), &[]);
    assert!(reply.text.contains(&home) && reply.text.contains(&away), "{}", reply.text);
    let fh = world.club(f.home).unwrap().name.clone();
    let reply = assistant::handle(&world, &mut c, &format!("what was the score for {fh} last time?"), &[]);
    assert!(reply.text.contains(&fh) && reply.text.contains('-'), "{}", reply.text);
}
