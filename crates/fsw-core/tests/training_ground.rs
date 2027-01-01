//! What the 3D view of the training ground gets: today's sessions, what
//! each player does in them, and a practice match that changes nothing.

use fsw_core::career::agenda::{self, Booking, Kind, Slot, Status, Step};
use fsw_core::career::facilities;
use fsw_core::career::training::{self, Change, Session, HOUR_STARTS};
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
    let ids: Vec<_> = training_ground::view(&w, &c, SquadRole::Senior).unwrap().players.iter().map(|p| p.player.id).collect();
    let (hurt, tired) = (ids[0], ids[1]);
    c.players.entry(hurt).or_default().injury_days = 20;
    c.training.rules.rest_below = 60;
    c.players.entry(tired).or_default().condition = 0.4;
    c.talk.shift_mood(ids[2], -60);

    let v = training_ground::view(&w, &c, SquadRole::Senior).unwrap();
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
fn power_sessions_are_in_the_gym_if_the_club_has_one() {
    let (w, mut c) = setup(41, &[Session::Power, Session::Shape]);
    facilities::ensure(&w, &mut c);
    let hurt = training_ground::view(&w, &c, SquadRole::Senior).unwrap().players[0].player.id;
    c.players.entry(hurt).or_default().injury_days = 20;
    let v = training_ground::view(&w, &c, SquadRole::Senior).unwrap();
    assert_eq!((v.gym, v.sessions[0].scene, &v.sessions[0].empty), (4, Scene::Gym, &None));
    assert_eq!(v.sessions[0].tasks[0].0, Task::Physio);
    assert!(v.sessions[0].tasks.iter().filter(|(t, _)| *t == Task::Train).count() > 10);
    assert!(training_ground::visit_hours(&w, &c, SquadRole::Reserve).iter().any(|h| h.scene == Scene::Gym));

    c.facilities.items.get_mut(&facilities::Kind::Gym).unwrap().level = 0;
    let v = training_ground::view(&w, &c, SquadRole::Senior).unwrap();
    assert_eq!((v.gym, v.sessions[0].scene), (0, Scene::Indoors));
    assert!(v.sessions[0].empty.as_ref().unwrap().contains("no gym"));
    assert!(training_ground::visit_hours(&w, &c, SquadRole::Reserve).iter().all(|h| h.scene != Scene::Gym));
}

#[test]
fn a_practice_match_is_real_and_changes_nothing() {
    let (w, mut c) = setup(42, &[Session::MatchPractice, Session::Endurance]);
    let first = training_ground::view(&w, &c, SquadRole::Senior).unwrap().players[0].player.id;
    c.players.entry(first).or_default().injury_days = 9;
    let before = c.clone();
    let game = training_ground::sides(&w, &c, SquadRole::Senior, HOUR_STARTS[0]).unwrap().play().unwrap();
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
    let again = training_ground::sides(&w, &c, SquadRole::Senior, HOUR_STARTS[0]).unwrap().play().unwrap();
    assert!(again.replay.frames == game.replay.frames);
    assert!(training_ground::sides(&w, &c, SquadRole::Senior, HOUR_STARTS[1]).is_err());
}

#[test]
fn nobody_trains_on_a_rest_day() {
    let (w, c) = setup(43, &[]);
    let v = training_ground::view(&w, &c, SquadRole::Senior).unwrap();
    assert_eq!(v.closed.as_deref(), Some("Squad rest day"));
    assert!(v.sessions.is_empty());
}

#[test]
fn an_academy_team_trains_by_its_own_plan() {
    let (w, mut c) = setup(44, &[Session::Endurance]);
    let hours = |c: &Career, team| training::view_for(&w, c, team).days[0].hourly.clone();
    let first = hours(&c, None);
    // The U21s follow the first team. The U18s have the academy's week.
    assert_eq!(hours(&c, Some("reserve")), first);
    assert_ne!(hours(&c, Some("youth")), first);

    let edit = |hour_idx, session| Change::HourlyDateSession { date: c.date, hour_idx, session };
    let edits = [(Some("reserve"), edit(1, Session::MatchPractice)), (Some("youth"), edit(0, Session::Finishing))];
    for (team, change) in edits {
        let mut wanted = hours(&c, team);
        if let Change::HourlyDateSession { hour_idx, session, .. } = change {
            wanted[usize::from(hour_idx)] = session;
        }
        training::apply_for(&w, &mut c, team, change).unwrap();
        if team == Some("youth") {
            assert_eq!(hours(&c, team), wanted);
        } else {
            // From now on the U21s have a week of their own, which begins as a copy of the first team's.
            assert_eq!(hours(&c, team)[1], Session::MatchPractice);
        }
        assert_eq!(hours(&c, None), first);
    }

    // A match of the first team does not stop the U18s.
    let mut game = c.season.fixtures[0].clone();
    (game.date, game.home, game.result) = (c.date, c.club_id, None);
    c.season.fixtures.push(game);
    assert!(training_ground::view(&w, &c, SquadRole::Senior).unwrap().closed.is_some());
    let hurt = training_ground::view(&w, &c, SquadRole::Youth).unwrap().players[0].player.id;
    c.players.entry(hurt).or_default().injury_days = 5;
    let v = training_ground::view(&w, &c, SquadRole::Youth).unwrap();
    assert_eq!((v.closed, v.sessions[0].scene), (None, Scene::Ball));
    assert_eq!(v.sessions[0].tasks[0].0, Task::Physio);
    assert!(v.sessions[0].tasks[1..].iter().all(|(t, _)| *t == Task::Train));
    assert!(v.players.iter().all(|p| w.player(p.player.id).unwrap().squad == SquadRole::Youth));

    training::apply_for(&w, &mut c, Some("youth"), Change::ReplanWeek).unwrap();
    assert_ne!(hours(&c, Some("youth"))[0], Session::Finishing);
}

#[test]
fn the_first_team_never_helps_the_academy_out() {
    let (w, mut c) = setup(45, &[Session::MatchPractice]);
    let change = Change::HourlyDateSession { date: c.date, hour_idx: 0, session: Session::MatchPractice };
    for team in ["reserve", "youth"] {
        training::apply_for(&w, &mut c, Some(team), change.clone()).unwrap();
    }
    for team in [SquadRole::Reserve, SquadRole::Youth] {
        let game = training_ground::sides(&w, &c, team, HOUR_STARTS[0]).unwrap().play().unwrap();
        let squads: Vec<SquadRole> = game.replay.slot_players.iter().map(|id| w.player(*id).unwrap().squad).collect();
        assert!(squads.contains(&team) && !squads.contains(&SquadRole::Senior), "{squads:?}");
    }
}

#[test]
fn a_visit_to_an_academy_team_goes_in_the_diary() {
    let (mut w, mut c) = setup(46, &[]);
    let pack = Pack::england();
    let hours = training_ground::visit_hours(&w, &c, SquadRole::Youth);
    let hour = hours.iter().find(|h| h.date > c.date && h.scene == Scene::Ball).unwrap();
    let booking = Booking {
        kind: Kind::Academy,
        date: hour.date,
        slot: Slot::Morning,
        invitees: None,
        urgent: false,
        auto: false,
        club: None,
        minute: Some(hour.minute),
        now: false,
    };
    assert!(agenda::book_team_visit(&w, &mut c, booking.clone(), SquadRole::Senior).is_err());
    let id = agenda::book_team_visit(&w, &mut c, booking, SquadRole::Youth).unwrap();
    // That hour is taken now.
    assert!(!training_ground::visit_hours(&w, &c, SquadRole::Youth).contains(hour));

    for _ in 0..60 {
        // Nothing else is in the diary.
        c.agenda.entries.retain(|e| e.id == id);
        if let Step::Event { entry: Some(e), .. } = agenda::next(&mut w, &mut c, &pack) {
            if e == id {
                break;
            }
        }
    }
    let e = c.agenda.entries.iter().find(|e| e.id == id).unwrap();
    assert_eq!((e.status, e.title().as_str(), e.team), (Status::Done, "Watch U18 training", Some(SquadRole::Youth)));
    let now = training_ground::view(&w, &c, SquadRole::Youth).unwrap();
    assert_eq!((now.date, now.minute), (hour.date, hour.minute + 90));
}
