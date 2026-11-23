//! Real costs for missing meetings in a row, ending talks before people have
//! had their say, and storming out of a press conference.

use fsw_core::career::agenda::{self, Booking, Kind as Meet, Place, Slot};
use fsw_core::career::{self, Career, Seat};
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Kind};
use fsw_core::talk::{early, press, relations, Who};
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.competitions.iter().find(|c| c.tier == Some(2)).unwrap().club_ids[0];
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (world, c)
}

fn book_team_meeting(world: &mut World, c: &mut Career) -> u32 {
    let b =
        Booking { kind: Meet::TeamMeeting, date: c.date, slot: Slot::Morning, invitees: None, urgent: true, auto: false, club: None, minute: None, now: true };
    agenda::book(world, c, b).unwrap()
}

#[test]
fn missing_meetings_in_a_row_costs_more_each_time() {
    let (mut world, mut c) = setup(51);
    agenda::go(&world, &mut c, Place::TrainingGround).unwrap();
    let mut trust = Vec::new();
    let mut first = None;
    for n in 1..=5 {
        let id = book_team_meeting(&mut world, &mut c);
        let e = c.agenda.entries.iter().find(|e| e.id == id).unwrap().clone();
        let who = *e.invitees.iter().find(|w| matches!(w, Who::Player(_))).unwrap();
        first.get_or_insert(who);
        let before = relations::get(&world, &c, first.unwrap(), Who::User);
        let report = agenda::skip(&world, &mut c, id).unwrap();
        let after = relations::get(&world, &c, first.unwrap(), Who::User);
        trust.push(i32::from(after.trust) - i32::from(before.trust));
        assert_eq!(agenda::absences(&c, Meet::TeamMeeting), n);
        if n >= agenda::STREAK_FROM() {
            assert!(report.follow_up.iter().any(|f| f.contains("in a row")), "the report says so: {:?}", report.follow_up);
        }
        if n == agenda::PRESS_FROM() {
            assert!(c.news.items.iter().any(|i| i.headline.contains("has not been at the last")), "it reaches the papers");
        }
    }
    // Before the streak only the base cost; after it, more.
    assert!(trust[4] < trust[0], "the fifth miss costs more than the first: {trust:?}");
}

#[test]
fn attending_a_meeting_resets_the_streak() {
    let (mut world, mut c) = setup(52);
    agenda::go(&world, &mut c, Place::TrainingGround).unwrap();
    for _ in 0..2 {
        let id = book_team_meeting(&mut world, &mut c);
        agenda::skip(&world, &mut c, id).unwrap();
    }
    assert_eq!(agenda::absences(&c, Meet::TeamMeeting), 2);
    let id = book_team_meeting(&mut world, &mut c);
    let conv = agenda::open_meeting(&mut world, &mut c, id).unwrap();
    chat::finish(&world, &mut c, conv).unwrap();
    assert_eq!(agenda::absences(&c, Meet::TeamMeeting), 0);
}

#[test]
fn ending_a_talk_before_they_have_their_say_leaves_them_unheard() {
    let (world, mut c) = setup(53);
    // An unhappy player has something on his mind.
    let pid = world.squad(c.club_id).next().unwrap().id;
    c.talk.moods.insert(pid, -60);
    let id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    let cv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    if !cv.open {
        return; // He would not talk today: nothing to cut short.
    }
    let v = chat::view(&world, &c, &cv);
    assert_eq!(v.unheard.len(), 1, "the window can warn first");
    let before = relations::get(&world, &c, Who::Player(pid), Who::User);
    let v = chat::finish(&world, &mut c, id).unwrap();
    let after = relations::get(&world, &c, Who::Player(pid), Who::User);
    assert!(after.trust < before.trust, "he trusts you less");
    assert!(v.conv.log.iter().any(|l| l.text.contains("unheard")));
    if early::RAISE_AGAIN() == 1 {
        assert!(c.talk.life.queue.iter().any(|q| q.from == Who::Player(pid)), "he will ask again");
    }
}

#[test]
fn a_happy_player_is_not_unheard() {
    let (world, mut c) = setup(54);
    let pid = world.squad(c.club_id).next().unwrap().id;
    c.talk.moods.insert(pid, 40);
    c.talk.comms.requests.clear();
    let id = chat::start(&world, &mut c, Kind::Player { player: pid }).unwrap();
    let cv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    assert!(chat::view(&world, &c, &cv).unheard.is_empty());
}

#[test]
fn leaving_the_press_room_early_is_storming_out() {
    let (world, mut c) = setup(55);
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let cv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
    assert!(press::storming_out(&cv), "questions still to come");
    let conf = c.clubs.get(&c.club_id).unwrap().board_confidence;
    let v = chat::finish(&world, &mut c, id).unwrap();
    assert!(v.conv.walked_out);
    assert!(c.clubs.get(&c.club_id).unwrap().board_confidence <= conf);
    if press::STORM_BOARD() > 0.0 && conf > 0.0 {
        assert!(c.clubs.get(&c.club_id).unwrap().board_confidence < conf, "the board notices");
    }
    assert!(c.news.items.iter().any(|i| i.headline.contains("stormed out")), "it makes the papers");
}
