//! What the 3D view of the training ground gets: today's sessions, what
//! each player does in them, and a practice match that changes nothing.

use fsw_core::career::training::{Session, HOUR_STARTS};
use fsw_core::career::training_ground::{self, Scene, Task};
use fsw_core::career::{self, Career, Seat};
use fsw_core::model::{SquadRole, World};
use fsw_core::{generate, Pack};

/// A manager on a plain day of `hours`, with no match near.
fn setup(seed: u64, hours: &[Session]) -> (World, Career) {
    let mut world = generate(&Pack::england(), seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.season.fixtures.retain(|f| f.home != club && f.away != club);
    let mut day = vec![Session::Rest; HOUR_STARTS.len()];
    day[..hours.len()].copy_from_slice(hours);
    c.training.date_overrides.insert(c.date, day);
    (world, c)
}

#[test]
fn every_player_does_what_his_state_allows() {
    let (w, mut c) = setup(41, &[Session::Shape, Session::GamePlanMeeting, Session::Recovery]);
    let ids: Vec<_> = training_ground::view(&w, &c).unwrap().players.iter().map(|p| p.player.id).collect();
    let (hurt, tired) = (ids[0], ids[1]);
    c.players.entry(hurt).or_default().injury_days = 20;
    c.training.rules.rest_below = 60;
    c.players.entry(tired).or_default().condition = 0.4;
    c.talk.shift_mood(ids[2], -60);

    let v = training_ground::view(&w, &c).unwrap();
    assert_eq!(v.closed, None);
    let [shape, meeting, recovery, rest] = [0, 1, 2, 3].map(|i| &v.sessions[i]);
    assert_eq!([shape.scene, meeting.scene, recovery.scene, rest.scene], [Scene::Ball, Scene::Indoors, Scene::Recovery, Scene::Break]);
    assert_eq!([shape, meeting, recovery, rest].map(|s| s.empty.is_some()), [false, true, false, true]);
    assert_eq!(shape.tasks.len(), v.players.len());
    assert_eq!(shape.tasks[0].0, Task::Physio);
    assert_eq!(shape.tasks[1].0, Task::Recover);
    assert!(shape.tasks.iter().filter(|(t, _)| *t == Task::Train).count() > 10);
    assert!(recovery.tasks[1..].iter().all(|(t, _)| *t != Task::Train));
    assert_eq!(v.players[2].mood_word, "very unhappy");
    assert!(v.staff.iter().any(|s| s.station == "physio"));
}

#[test]
fn a_practice_match_is_real_and_changes_nothing() {
    let (w, mut c) = setup(42, &[Session::MatchPractice, Session::Endurance]);
    let first = training_ground::view(&w, &c).unwrap().players[0].player.id;
    c.players.entry(first).or_default().injury_days = 9;
    let before = c.clone();
    let game = training_ground::sides(&w, &c, HOUR_STARTS[0]).unwrap().play().unwrap();
    assert!(c == before);

    let mut ids = game.replay.slot_players.clone();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 22);
    assert!(!ids.contains(&first), "an injured player played");
    let frames = game.replay.frames.len() / game.replay.frame_len;
    assert!((7100..=7300).contains(&frames), "{frames} frames");
    // Only reserves and youngsters help out.
    for g in &game.guests {
        assert_ne!(w.player(g.player.id).unwrap().squad, SquadRole::Senior);
    }
    // The same session shows the same game.
    let again = training_ground::sides(&w, &c, HOUR_STARTS[0]).unwrap().play().unwrap();
    assert!(again.replay.frames == game.replay.frames);
    assert!(training_ground::sides(&w, &c, HOUR_STARTS[1]).is_err());
}

#[test]
fn nobody_trains_on_a_rest_day() {
    let (w, c) = setup(43, &[]);
    let v = training_ground::view(&w, &c).unwrap();
    assert_eq!(v.closed.as_deref(), Some("Squad rest day"));
    assert!(v.sessions.is_empty());
}
