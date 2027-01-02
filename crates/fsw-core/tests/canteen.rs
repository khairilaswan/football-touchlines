//! Lunch at the club: who sits where, what the food does, and a chat at a table.

use fsw_core::career::agenda::{self, Place};
use fsw_core::career::facilities::{self, Kind};
use fsw_core::career::training::{self, Session, HOUR_STARTS};
use fsw_core::career::{self, canteen, dynamics, Career, Seat};
use fsw_core::model::{Id, World};
use fsw_core::talk::{self, chat, Who};
use fsw_core::{generate, Pack};

/// A manager on a plain day of `hours`, with no match near.
fn setup(seed: u64, hours: &[Session]) -> (World, Career) {
    let mut world = generate(&Pack::england(), seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    facilities::ensure(&world, &mut c);
    c.season.fixtures.retain(|f| f.home != club && f.away != club);
    let mut day = vec![Session::Rest; HOUR_STARTS.len()];
    day[..hours.len()].copy_from_slice(hours);
    c.training.date_overrides.insert(c.date, day);
    (world, c)
}

fn plain(seed: u64) -> (World, Career) {
    setup(seed, &[Session::Shape, Session::Shape, Session::Shape, Session::FreeEasy, Session::FreeEasy, Session::Endurance])
}

fn eat_at(c: &mut Career, minute: u16) {
    c.agenda.now = Some(agenda::Now { date: c.date, slot: agenda::Slot::at(minute), place: Place::TrainingGround, day_over: false, minute, away: None });
}

fn set_level(c: &mut Career, level: u8, condition: f32) {
    let f = c.facilities.items.get_mut(&Kind::Canteen).unwrap();
    (f.level, f.condition) = (level, condition);
}

#[test]
fn lunch_is_the_first_free_hour_at_midday() {
    use Session::{Endurance, FreeEasy, Shape};
    let (w, c) = plain(51);
    assert_eq!(training::day_plan(&w, &c, c.date).lunch, Some(12 * 60));
    let (w, c) = setup(51, &[Shape, Shape, Shape, Endurance, FreeEasy, Shape]);
    assert_eq!(training::day_plan(&w, &c, c.date).lunch, Some(13 * 60));
    let (w, c) = setup(51, &[Shape, Shape, Shape, Endurance, Endurance]);
    assert_eq!(training::day_plan(&w, &c, c.date).lunch, None);
    assert!(canteen::view(&w, &c).unwrap().closed.unwrap().contains("no time for lunch"));
    let (w, c) = setup(51, &[]);
    assert_eq!(canteen::view(&w, &c).unwrap().closed.as_deref(), Some("Squad rest day"));
}

#[test]
fn friends_share_a_table_and_everybody_has_one_chair() {
    let (w, c) = plain(52);
    let v = canteen::view(&w, &c).unwrap();
    let mut seated: Vec<Id> = v.tables.iter().filter(|t| !t.staff).flat_map(|t| t.seats.clone()).collect();
    assert!(v.tables.iter().all(|t| !t.seats.is_empty() && t.seats.len() <= 6));
    assert!(v.tables.iter().all(|t| t.alone == (t.seats.len() == 1 && !t.staff)), "{:?}", v.tables);
    assert_eq!(seated.len(), v.players.len());
    seated.sort_unstable();
    seated.dedup();
    assert_eq!(seated.len(), v.players.len());
    for group in dynamics::cliques(&w, &c) {
        let here: Vec<Id> = group.members.iter().copied().filter(|m| seated.contains(m) && !v.tables.iter().any(|t| t.alone && t.seats[0] == *m)).collect();
        assert!(v.tables.iter().any(|t| here.iter().all(|m| t.seats.contains(m))), "{} is split", group.name);
    }
    assert!(v.tables.iter().any(|t| t.staff));
}

#[test]
fn an_unhappy_player_eats_alone() {
    let (w, mut c) = plain(53);
    let leader = dynamics::cliques(&w, &c)[0].leader;
    assert!(!canteen::view(&w, &c).unwrap().tables.iter().any(|t| t.alone && t.seats == [leader]));
    c.talk.shift_mood(leader, -80);
    let v = canteen::view(&w, &c).unwrap();
    let table = v.tables.iter().find(|t| t.seats.contains(&leader)).unwrap();
    assert!(table.alone && table.note.contains("not looked happy"), "{table:?}");
}

#[test]
fn the_food_does_a_little() {
    let (w, mut c) = plain(54);
    let club = c.club_id;
    let usual = facilities::tier_level(Kind::Canteen, 1);
    set_level(&mut c, usual, 80.0);
    assert_eq!((canteen::recovery_factor(&w, &c, club), canteen::morale(&w, &c, club)), (1.0, 0));
    set_level(&mut c, usual + 1, 80.0);
    assert!((canteen::recovery_factor(&w, &c, club) - 1.02).abs() < 1e-4);
    assert_eq!(canteen::morale(&w, &c, club), 1);
    let p = w.player(dynamics::cliques(&w, &c)[0].leader).unwrap();
    let factors = |c: &Career| dynamics::factors(&w, c, &dynamics::Context::new(&w, c), p);
    assert!(factors(&c).iter().any(|f| f.key == "canteen" && f.value == 1));
    set_level(&mut c, 1, 5.0);
    assert!(canteen::recovery_factor(&w, &c, club) >= 0.94);
    assert_eq!(canteen::morale(&w, &c, club), -2);
    set_level(&mut c, 0, 0.0);
    assert!(canteen::view(&w, &c).unwrap().closed.unwrap().contains("no canteen"));
}

#[test]
fn better_food_helps_overnight() {
    let pack = Pack::england();
    let night = |level: u8| {
        let (mut w, mut c) = plain(55);
        set_level(&mut c, level, 80.0);
        let p = dynamics::cliques(&w, &c)[0].leader;
        c.players.entry(p).or_default().condition = 0.5;
        // The day before is done: only the night counts.
        let club = c.club_id;
        c.training.date_overrides.insert(c.date, vec![Session::Rest; HOUR_STARTS.len()]);
        career::advance_day(&mut w, &mut c, &pack);
        assert_eq!(c.club_id, club);
        c.players[&p].condition
    };
    let (poor, usual, good) = (night(3), night(4), night(5));
    assert!(poor < usual && usual < good, "{poor} {usual} {good}");
    assert!(good - poor < 0.02, "{poor} {good}");
}

#[test]
fn a_table_has_one_short_chat_a_day() {
    let (w, mut c) = plain(56);
    let v = canteen::view(&w, &c).unwrap();
    let table = v.tables.iter().find(|t| !t.alone && !t.staff).unwrap().clone();
    let who = Who::Player(table.seats[0]);
    eat_at(&mut c, 10 * 60);
    assert!(canteen::join(&w, &mut c, who).unwrap_err().contains("12:00"));
    eat_at(&mut c, 12 * 60 + 5);
    assert_eq!(talk::whereabouts::whereabouts(&w, &c, who, 12 * 60 + 5).unwrap().doing, "Lunch in the canteen");

    let id = canteen::join(&w, &mut c, who).unwrap();
    assert_eq!(c.agenda.now.as_ref().unwrap().minute, 12 * 60 + 20);
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    assert!(conv.micro && conv.open);
    assert_eq!(conv.room.as_ref().unwrap().members.len(), table.seats.len());
    assert!(canteen::join(&w, &mut c, Who::Player(table.seats[1])).unwrap_err().contains("already"));
    assert!(canteen::view(&w, &c).unwrap().tables.iter().any(|t| t.visited));

    // Two things said, and lunch goes on.
    for text in ["How are you all feeling about the week?", "Good. Enjoy your lunch."] {
        chat::apply(&w, &mut c, id, text, None, None).unwrap();
    }
    assert!(!c.talk.conversations.iter().find(|x| x.id == id).unwrap().open);
}

#[test]
fn a_chat_with_somebody_who_eats_alone_is_just_the_two_of_you() {
    let (w, mut c) = plain(57);
    let who = dynamics::cliques(&w, &c)[0].leader;
    c.talk.shift_mood(who, -80);
    eat_at(&mut c, 12 * 60 + 5);
    let id = canteen::join(&w, &mut c, Who::Player(who)).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    assert!(conv.room.is_none());
    assert_eq!(conv.with, Who::Player(who));
}
