//! Nov 22 fixes: academy staff know the academy, built-in formations start
//! on the board's named spots, only some clubs sell naming rights, and the
//! player chooses where the day starts.

use fsw_core::career::agenda::{self, Place};
use fsw_core::career::commercial::{self, Slot};
use fsw_core::career::{self, academy, Seat};
use fsw_core::model::StaffRole;
use fsw_core::tactics::{formation_slots, FORMATIONS, PITCH_SPOTS};
use fsw_core::{generate, Pack};

#[test]
fn youth_staff_know_the_academy_and_others_do_not() {
    let pack = Pack::england();
    let mut world = generate(&pack, 5);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let youth = world.club_staff(club).find(|s| s.role.base() == StaffRole::YouthCoach).expect("a youth coach");
    let lines = academy::talk_lines(&world, &c, youth.id);
    assert!(lines.iter().any(|l| l.starts_with("- Academy: ")), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("Next intake day")), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("Best prospects")), "{lines:?}");
    let physio = world.club_staff(club).find(|s| s.role.base() == StaffRole::Physio).expect("a physio");
    assert!(academy::talk_lines(&world, &c, physio.id).is_empty());
}

#[test]
fn built_in_formations_sit_on_named_spots() {
    for f in FORMATIONS {
        let slots = formation_slots(f);
        assert_eq!(slots.len(), 11, "{f}");
        let mut used = Vec::new();
        for s in &slots {
            let spot = PITCH_SPOTS.iter().position(|(_, p, x, y)| *p == s.position && *x == s.x && *y == s.y);
            let i = spot.unwrap_or_else(|| panic!("{f}: {:?} at {},{} is not a named spot", s.position, s.x, s.y));
            assert!(!used.contains(&i), "{f}: two players on {}", PITCH_SPOTS[i].0);
            used.push(i);
        }
    }
}

#[test]
fn only_some_clubs_sell_naming_rights() {
    let pack = Pack::england();
    let mut world = generate(&pack, 9);
    let club = world.clubs[0].id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    commercial::setup(&world, &mut c, &pack);
    let others: Vec<_> = world.clubs.iter().filter(|cl| cl.id != club).collect();
    let named = others.iter().filter(|cl| commercial::sponsor_of(&world, &c, cl.id, Slot::StadiumNaming, c.date).is_some()).count();
    assert!(named > 0, "nobody sells naming rights");
    assert!(named * 2 < others.len(), "{named} of {} clubs sell naming rights", others.len());
    // The other slots still have sponsors everywhere.
    assert!(others.iter().all(|cl| commercial::sponsor_of(&world, &c, cl.id, Slot::ShirtFront, c.date).is_some()));
}

#[test]
fn the_day_starts_where_the_player_chooses() {
    let pack = Pack::england();
    let mut world = generate(&pack, 3);
    let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
    let mut manager = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    assert_eq!(agenda::start_default(&manager), Place::TrainingGround);
    assert_eq!(agenda::view(&world, &mut manager).now.place, Place::TrainingGround);
    agenda::set_start_place(&mut manager, Some(Place::Home)).unwrap();
    assert!(agenda::set_start_place(&mut manager, Some(Place::Hotel)).is_err());
    let day = manager.date;
    for _ in 0..20 {
        if manager.date != day {
            break;
        }
        career::advance(&mut world, &mut manager, &pack);
    }
    assert_ne!(manager.date, day);
    assert_eq!(agenda::view(&world, &mut manager).now.place, Place::Home);

    let mut world = generate(&pack, 3);
    let mut owner = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    assert_eq!(agenda::view(&world, &mut owner).now.place, Place::Office);
}
