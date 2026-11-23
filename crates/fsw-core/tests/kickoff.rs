//! Start-of-game top-up (owner as the player, the board, the academy,
//! friendlies), captaincy and the match plan switch.

use fsw_core::career::extra::{captaincy, preseason};
use fsw_core::career::{self, kickoff, Career, Seat};
use fsw_core::model::{SquadRole, World};
use fsw_core::talk::{self, Who};
use fsw_core::{generate, Pack};

fn setup(seat: Seat) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, 41);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, seat).unwrap();
    c.profile.first_name = "Alex".into();
    c.profile.last_name = "Morgan".into();
    (pack, world, c)
}

#[test]
fn owner_is_the_player_and_board_academy_and_friendlies_are_filled_once() {
    let (pack, mut world, mut c) = setup(Seat::club(true, true));
    let club = c.club_id;
    // Empty the academy to see it filled.
    let youth: Vec<_> = world.squad(club).filter(|p| p.squad == SquadRole::Youth).map(|p| p.id).collect();
    for id in &youth {
        if let Some(p) = world.players.iter_mut().find(|p| p.id == *id) {
            p.club_id = None;
        }
    }
    assert_eq!(world.club_board(club).count(), 0);
    let done = kickoff::prepare(&mut world, &mut c, &pack);
    assert!(done.owner_renamed);
    let owner = world.club(club).unwrap().owner_id;
    assert_eq!(talk::name(&world, &c, Who::Owner(owner)), "Alex Morgan");
    assert!(done.board.len() >= 4, "board filled: {:?}", done.board);
    assert!(world.club_board(club).count() >= 4);
    // Board members are not backroom staff.
    assert!(world.club_staff(club).all(|s| !s.role.is_board()));
    assert!(done.academy.len() >= 10, "academy filled: {}", done.academy.len());
    assert!(done.friendlies > 0, "friendlies arranged");
    assert_eq!(preseason::friendlies(&c).len(), done.friendlies);
    // A second run (loading the game again) adds nothing.
    let again = kickoff::prepare(&mut world, &mut c, &pack);
    assert!(!again.owner_renamed && again.board.is_empty() && again.academy.is_empty() && again.friendlies == 0);
    // The board sits in board meetings.
    let cands = career::agenda::candidates(&world, &c, career::agenda::Kind::BoardMeeting);
    assert!(cands.iter().any(|x| matches!(x.who, Who::Staff(id) if world.club_board(club).any(|s| s.id == id))));
}

#[test]
fn a_manager_does_not_rename_the_owner() {
    let (pack, mut world, mut c) = setup(Seat::club(false, true));
    let owner = world.club(c.club_id).unwrap().owner_id;
    let before = talk::name(&world, &c, Who::Owner(owner));
    kickoff::prepare(&mut world, &mut c, &pack);
    assert_eq!(talk::name(&world, &c, Who::Owner(owner)), before);
}

#[test]
fn captaincy_appointments_count_and_are_remembered() {
    let (_pack, world, mut c) = setup(Seat::club(false, true));
    let club = c.club_id;
    let seniors: Vec<_> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    let (a, b, d) = (seniors[0], seniors[1], seniors[2]);
    captaincy::appoint(&world, &mut c, a, "captain").unwrap();
    assert_eq!(career::dynamics::captain(&world, &c), Some(a));
    assert_eq!(talk::chat::captain(&world, &c), Some(a));
    let mood_a = c.talk.mood(a);
    captaincy::appoint(&world, &mut c, b, "vice").unwrap();
    assert_eq!(captaincy::leaders(&world, &c).1, Some(b));
    // A new captain: the old one is unhappy.
    captaincy::appoint(&world, &mut c, d, "captain").unwrap();
    assert!(c.talk.mood(a) < mood_a);
    assert_eq!(captaincy::leaders(&world, &c).0, Some(d));
    assert!(captaincy::appoint(&world, &mut c, d, "vice").is_err());
    // The captain passes a message on once a week.
    captaincy::relay(&world, &mut c, "together").unwrap();
    assert!(captaincy::relay(&world, &mut c, "calm").is_err());
    // The page draws.
    let page = captaincy::page(&world, &c);
    assert_eq!(page.tabs.len(), 4);
}

#[test]
fn a_switched_off_match_plan_is_kept_but_not_used() {
    let (_pack, world, mut c) = setup(Seat::club(false, true));
    let club = c.club_id;
    let t = &mut c.clubs.get_mut(&club).unwrap().tactic;
    t.match_plan.rules = fsw_core::tactics::advanced::MatchPlan::templates();
    t.match_plan.off = true;
    let plan = t.match_plan.in_use();
    assert!(plan.rules.is_empty() && !plan.delegate);
    assert_eq!(c.clubs[&club].tactic.match_plan.rules.len(), 5);
    let _ = world;
}
