//! The unified inbox: messages, decisions and deadlines in one list.

use fsw_core::career::inbox::{self, Category, Change, Kind};
use fsw_core::career::{self, commercial, schedule, Career, Seat, Stop};
use fsw_core::model::{Id, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Id) {
    let pack = Pack::england();
    let world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    (pack, world, club)
}

fn days(world: &mut World, c: &mut Career, pack: &Pack, n: usize) {
    for _ in 0..n {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Sacked => panic!("sacked"),
            _ => {}
        }
    }
}

#[test]
fn every_message_is_in_the_inbox_once_and_sorted() {
    let (pack, mut world, club) = setup(7, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    commercial::setup(&world, &mut c, &pack);
    days(&mut world, &mut c, &pack, 12);
    let v = inbox::view(&world, &c);
    let messages: Vec<_> = v.items.iter().filter(|i| i.kind == Kind::Message).collect();
    assert_eq!(messages.len(), c.inbox.len());
    let mut keys: Vec<_> = v.items.iter().map(|i| i.key.clone()).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), v.items.len(), "keys are unique");
    // Decisions come before deadlines, which come before messages.
    let kinds: Vec<Kind> = v.items.iter().filter(|i| !i.flagged).map(|i| i.kind).collect();
    assert!(kinds.windows(2).all(|w| w[0] <= w[1]), "{kinds:?}");
    let order = |k: Kind| [Kind::Decision, Kind::Deadline, Kind::Message].iter().position(|x| *x == k).unwrap();
    assert!(kinds.windows(2).all(|w| order(w[0]) <= order(w[1])), "decisions first, messages last: {kinds:?}");
    // Messages are newest first.
    assert!(messages.windows(2).all(|w| w[0].date >= w[1].date));
    // Deadlines are within the window and in date order.
    let deadlines: Vec<_> = v.items.iter().filter(|i| i.kind == Kind::Deadline).collect();
    assert!(!deadlines.is_empty(), "the next match at least");
    assert!(deadlines.iter().all(|d| d.days_left.is_some_and(|n| (0..=inbox::DEADLINE_DAYS()).contains(&n))));
    assert!(deadlines.windows(2).all(|w| w[0].due <= w[1].due));
    assert_eq!(v.unread, c.inbox.iter().filter(|m| !m.read).count());
}

#[test]
fn flag_archive_and_read_change_the_stored_messages() {
    let (pack, mut world, club) = setup(8, 3);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    days(&mut world, &mut c, &pack, 6);
    assert!(c.inbox.len() >= 2);
    let first = c.inbox[0].id;
    let second = c.inbox[1].id;

    inbox::apply(&mut c, Change::Flag { id: first, flagged: true }).unwrap();
    let v = inbox::view(&world, &c);
    assert!(v.items[0].flagged && v.items[0].message_id == Some(first), "flagged goes to the top");
    assert_eq!(v.flagged, 1);

    inbox::apply(&mut c, Change::Archive { id: second, archived: true }).unwrap();
    let m = c.inbox.iter().find(|m| m.id == second).unwrap();
    assert!(m.archived && m.read && !m.flagged);
    assert_eq!(inbox::view(&world, &c).archived, 1);

    inbox::apply(&mut c, Change::Read { id: first, read: false }).unwrap();
    assert!(!c.inbox.iter().find(|m| m.id == first).unwrap().read);
    inbox::apply(&mut c, Change::ReadAll).unwrap();
    assert!(c.inbox.iter().all(|m| m.read));
    inbox::apply(&mut c, Change::ArchiveRead).unwrap();
    assert!(c.inbox.iter().all(|m| m.archived || m.flagged));
    assert!(!c.inbox.iter().find(|m| m.id == first).unwrap().archived, "flagged stays out of the archive");
    assert!(inbox::apply(&mut c, Change::Flag { id: 99_999, flagged: true }).is_err());

    // The flags survive a save.
    let json = serde_json::to_string(&c).unwrap();
    let back: Career = serde_json::from_str(&json).unwrap();
    assert_eq!(back.inbox, c.inbox);
}

#[test]
fn old_saves_without_flags_still_load() {
    let raw = r#"{"id":1,"date":"2026-07-01","from":"Board","subject":"Welcome","body":"Hi","read":false}"#;
    let m: career::Message = serde_json::from_str(raw).unwrap();
    assert!(!m.flagged && !m.archived);
}

#[test]
fn reminders_show_as_deadlines_and_sponsor_offers_as_decisions() {
    let (pack, mut world, club) = setup(9, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    commercial::setup(&world, &mut c, &pack);
    let when = c.date.add_days(3);
    schedule::add_reminder(&mut c, when, "Call the bank", false).unwrap();
    let v = inbox::view(&world, &c);
    let r = v.items.iter().find(|i| i.kind == Kind::Deadline && i.subject.contains("Call the bank")).expect("reminder listed");
    assert_eq!(r.days_left, Some(3));
    assert_eq!(r.category, Category::Diary);
    assert_eq!(r.screen.as_deref(), Some("schedule"));

    // Play on until a sponsor offers something, then it must be a decision.
    for _ in 0..60 {
        if !c.commercial.offers.is_empty() {
            break;
        }
        days(&mut world, &mut c, &pack, 1);
    }
    let v = inbox::view(&world, &c);
    assert_eq!(v.items.iter().filter(|i| i.key.starts_with("sponsor")).count(), c.commercial.offers.len());
    assert!(v.items.iter().filter(|i| i.kind == Kind::Decision).all(|i| i.screen.is_some() && i.action.is_some()));
    assert_eq!(inbox::waiting(&world, &c), v.decisions);
}

#[test]
fn messages_land_in_sensible_categories() {
    assert_eq!(inbox::classify("Medical team", "Smith injured"), Category::Squad);
    assert_eq!(inbox::classify("Director of football", "Bid for Jones"), Category::Transfers);
    assert_eq!(inbox::classify("Chief scout", "Scouting reports"), Category::Scouting);
    assert_eq!(inbox::classify("Commercial department", "New sponsor"), Category::Money);
    assert_eq!(inbox::classify("Board", "Board confidence"), Category::Board);
    assert_eq!(inbox::classify("Press office", "What the papers say"), Category::Media);
    assert_eq!(inbox::classify("Diary", "Meetings today"), Category::Diary);
    assert_eq!(inbox::classify("Competitions", "Cup draw"), Category::Matches);
    assert_eq!(inbox::classify("Youth coach", "Youth intake"), Category::Staff);
}
