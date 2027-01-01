//! What hangs behind the manager at a press conference.

use fsw_core::career::{self, commercial, press_board, Seat};
use fsw_core::{generate, Pack};

#[test]
fn the_board_shows_the_managers_own_club_and_its_sponsors() {
    let pack = Pack::england();
    let mut world = generate(&pack, 7);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    commercial::setup(&world, &mut career, &pack);
    let board = press_board::view(&world, &career).unwrap();
    let own = world.club(club).unwrap();
    assert_eq!((board.club_id, &board.name, board.reputation), (club, &own.name, own.reputation));
    assert_eq!(board.kit_primary, own.home_kit.primary);
    let brand = board.brand.unwrap();
    assert_eq!(brand.code, own.code);
    assert!(brand.shirt.is_some_and(|s| !s.name.is_empty()), "a top club has a shirt sponsor");
}
