//! Club facilities: setup at the tier's usual level, weekly wear, small jobs
//! on the spot, big works through a board meeting, the manager's limits,
//! situations on a visit, and the club info sheet.

use fsw_core::career::agenda::{self, Place, Topic};
use fsw_core::career::facilities::{self, Action, Answer, Change, Kind};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::World;
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8, seat: Seat) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, seat).unwrap();
    facilities::ensure(&world, &mut c);
    (pack, world, c)
}

fn day(world: &mut World, c: &mut Career, pack: &Pack) {
    match career::advance_day(world, c, pack) {
        Stop::MatchDay { .. } => {
            career::play_match(world, c, pack, false).unwrap();
        }
        Stop::Sacked => panic!("sacked"),
        _ => {}
    }
}

fn until(world: &mut World, c: &mut Career, pack: &Pack, date: fsw_core::date::Date) {
    for _ in 0..900 {
        if c.date >= date {
            return;
        }
        day(world, c, pack);
    }
    panic!("never reached {date}");
}

fn rich(world: &mut World, c: &Career) {
    let id = c.club_id;
    world.clubs.iter_mut().find(|x| x.id == id).unwrap().finances.balance = 500_000_000;
}

#[test]
fn starts_at_the_tier_level_and_neutral() {
    let (_, world, c) = setup(3, 2, Seat::club(true, false));
    assert_eq!(c.facilities.club_id, c.club_id);
    assert_eq!(c.facilities.items.len(), Kind::ALL.len());
    for f in c.facilities.items.values() {
        assert_eq!(f.level, facilities::tier_level(f.kind, 2), "{:?}", f.kind);
        assert!((50.0..=95.0).contains(&f.condition));
    }
    assert!(!c.facilities.training_ground.is_empty());
    assert_eq!(facilities::training_factor(&world, &c, c.club_id), 1.0);
    assert_eq!(facilities::upkeep(&world, &c), 0);
}

#[test]
fn condition_wears_down_each_week() {
    let (pack, mut world, mut c) = setup(4, 3, Seat::club(true, false));
    let before = c.facilities.items[&Kind::Pitch].condition;
    let end = c.date.add_days(28);
    until(&mut world, &mut c, &pack, end);
    let after = c.facilities.items[&Kind::Pitch].condition;
    assert!(after < before - 3.0, "{before} -> {after}");
}

#[test]
fn owner_repairs_on_the_spot() {
    let (pack, mut world, mut c) = setup(5, 2, Seat::club(true, false));
    c.facilities.items.get_mut(&Kind::TrainingEquipment).unwrap().condition = 30.0;
    assert!(facilities::training_factor(&world, &c, c.club_id) < 1.0);
    let balance = world.club(c.club_id).unwrap().finances.balance;
    let msg = facilities::apply(&mut world, &mut c, Change::Act { facility: Kind::TrainingEquipment, action: Action::Repair }).unwrap();
    assert!(msg.starts_with("Done"), "{msg}");
    assert!(world.club(c.club_id).unwrap().finances.balance < balance);
    assert_eq!(c.facilities.projects.len(), 1);
    let done = c.facilities.projects[0].done;
    until(&mut world, &mut c, &pack, done.add_days(1));
    assert!(c.facilities.projects.is_empty());
    assert!(c.facilities.items[&Kind::TrainingEquipment].condition >= 99.0);
    assert!(c.clubs[&c.club_id].ledger.facilities > 0);
}

#[test]
fn stadium_expansion_goes_through_a_board_meeting() {
    let (pack, mut world, mut c) = setup(6, 2, Seat { owner: false, manager: false, director: true, person: None });
    rich(&mut world, &c);
    c.clubs.get_mut(&c.club_id).unwrap().board_confidence = 70.0;
    let capacity = world.stadium(world.club(c.club_id).unwrap().stadium_id).unwrap().capacity;
    assert!(facilities::major(&world, &c, Kind::Stadium, Action::Upgrade));
    let msg = facilities::apply(&mut world, &mut c, Change::Act { facility: Kind::Stadium, action: Action::Upgrade }).unwrap();
    assert!(msg.contains("board"), "{msg}");
    assert!(c.facilities.projects.is_empty());
    let p = c.facilities.proposals[0].clone();
    let meeting = p.meeting.expect("a board meeting is booked");
    let entry = c.agenda.entries.iter().find(|e| e.id == meeting).unwrap().clone();
    assert_eq!(entry.kind, agenda::Kind::BoardMeeting);
    // A second request for the stadium waits behind the first.
    assert!(facilities::apply(&mut world, &mut c, Change::Act { facility: Kind::Stadium, action: Action::Upgrade }).is_err());

    until(&mut world, &mut c, &pack, entry.date);
    // This case exercises handover after approval. A generated takeover can
    // otherwise freeze the meeting (the freeze is exercised in takeovers.rs).
    c.extra.clubhouse.takeover = None;
    let held = agenda::hold(&mut world, &mut c, meeting, Topic::Facilities).unwrap();
    assert!(held.text.contains("approved"), "{}", held.text);
    assert!(c.facilities.proposals.is_empty());
    let work = c.facilities.projects.iter().find(|w| w.kind == Kind::Stadium).unwrap().clone();
    until(&mut world, &mut c, &pack, work.done.add_days(1));
    let now = world.stadium(world.club(c.club_id).unwrap().stadium_id).unwrap().capacity;
    assert!(now > capacity, "{capacity} -> {now}");
    assert_eq!(c.facilities.items[&Kind::Stadium].level, facilities::tier_level(Kind::Stadium, 2) + 1);
}

#[test]
fn a_delegate_presents_plans_at_a_missed_auto_meeting() {
    let (pack, mut world, mut c) = setup(7, 3, Seat::club(true, false));
    rich(&mut world, &c);
    facilities::apply(&mut world, &mut c, Change::Act { facility: Kind::GuestHouse, action: Action::Upgrade }).unwrap();
    let id = c.facilities.proposals[0].meeting.unwrap();
    // Let a delegate run it.
    c.agenda.entries.iter_mut().find(|e| e.id == id).unwrap().auto = true;
    let date = c.agenda.entries.iter().find(|e| e.id == id).unwrap().date;
    until(&mut world, &mut c, &pack, date.add_days(1));
    assert!(c.facilities.proposals.is_empty());
    assert!(c.facilities.projects.iter().any(|p| p.kind == Kind::GuestHouse));
}

#[test]
fn the_manager_only_handles_small_football_jobs() {
    let (_, mut world, mut c) = setup(8, 2, Seat::club(false, true));
    rich(&mut world, &c);
    c.facilities.items.get_mut(&Kind::Pitch).unwrap().condition = 60.0;
    c.facilities.items.get_mut(&Kind::ClubShop).unwrap().condition = 60.0;
    assert!(facilities::on_the_spot(&world, &c, Kind::Pitch, Action::Repair));
    assert!(!facilities::on_the_spot(&world, &c, Kind::ClubShop, Action::Repair));
    assert!(!facilities::on_the_spot(&world, &c, Kind::Office, Action::Upgrade));
    let msg = facilities::apply(&mut world, &mut c, Change::Act { facility: Kind::ClubShop, action: Action::Repair }).unwrap();
    assert!(msg.contains("board"), "{msg}");
    assert!(facilities::apply(&mut world, &mut c, Change::Act { facility: Kind::Stadium, action: Action::Remove }).is_err());
}

#[test]
fn visits_bring_situations_and_answers_matter() {
    let (pack, mut world, mut c) = setup(9, 2, Seat::club(true, true));
    rich(&mut world, &c);
    for f in c.facilities.items.values_mut() {
        f.condition = 15.0;
    }
    let mut found = None;
    for _ in 0..40 {
        agenda::go(&world, &mut c, Place::TrainingGround).ok();
        if let Some(text) = facilities::on_arrival(&world, &mut c, Place::TrainingGround) {
            found = Some(text);
            break;
        }
        // Only one roll a day.
        assert!(facilities::on_arrival(&world, &mut c, Place::TrainingGround).is_none());
        day(&mut world, &mut c, &pack);
    }
    let text = found.expect("a worn training complex brings a problem within 40 days");
    assert!(text.contains("Facilities screen"));
    let s = c.facilities.situations[0].clone();
    assert!(Kind::ALL.contains(&s.kind));
    assert!(fsw_core::career::inbox::decisions(&world, &c).iter().any(|i| i.key == format!("facility{}", s.id)));
    let before = c.facilities.items[&s.kind].condition;
    facilities::apply(&mut world, &mut c, Change::Answer { id: s.id, answer: Answer::Fix }).unwrap();
    assert!(c.facilities.items[&s.kind].condition > before + 30.0);
    assert!(c.facilities.situations.is_empty());
}

#[test]
fn an_unanswered_situation_is_left_as_it_is() {
    let (pack, mut world, mut c) = setup(10, 2, Seat::club(true, false));
    for f in c.facilities.items.values_mut() {
        f.condition = 15.0;
    }
    let mut got = false;
    for _ in 0..40 {
        agenda::go(&world, &mut c, Place::Stadium).ok();
        if facilities::on_arrival(&world, &mut c, Place::Stadium).is_some() {
            got = true;
            break;
        }
        day(&mut world, &mut c, &pack);
    }
    assert!(got);
    let s = c.facilities.situations[0].clone();
    until(&mut world, &mut c, &pack, s.expires.add_days(2));
    assert!(!c.facilities.situations.iter().any(|x| x.id == s.id));
    assert!(c.facilities.log.iter().any(|(_, t)| t.contains("left as it is")));
}

#[test]
fn club_info_has_the_facts() {
    let (pack, world, c) = setup(12, 1, Seat::club(true, true));
    let info = facilities::club_info(&world, &c, &pack).unwrap();
    let club = world.club(c.club_id).unwrap();
    assert_eq!(info.founded, club.founded);
    assert_eq!(info.stadium.as_ref().unwrap().capacity, world.stadium(club.stadium_id).unwrap().capacity);
    assert!(info.people.iter().any(|p| p.role == "Manager"));
    assert!(info.people.iter().any(|p| p.role == "Owner and chairman"));
    assert!(!info.facilities.is_empty());
    assert_eq!(info.town, club.town);
}

use facilities::estate::{Feature, Item, Land, Layout, Pose, Site};

fn design(c: &Career, layout: Layout, cost: i64) -> Change {
    Change::Masterplan { club: c.club_id, revision: 0, layout, expected: cost }
}

#[test]
fn estate_layout_lands_once_survives_serialization_and_follows_the_club() {
    let (_, mut w, mut c) = setup(500, 1, Seat::club(true, false));
    rich(&mut w, &c);
    let initial = facilities::view(&w, &c);
    let budget = initial.balance;
    let id = c.club_id;
    let before = initial.estate.state.layout;
    let mut layout = before.clone();
    layout.land.insert(Land::Training);
    layout.placements.insert(Kind::TrainingGround, Pose { site: Site::Training, x: 0, z: 0, turn: 1 });
    for feature in [Feature::Road, Feature::Power] {
        layout.items.push(Item { feature, pose: Pose { site: Site::Training, x: 0, z: 76, turn: 0 }, length: 100 });
    }
    let rules = serde_json::to_value(initial.estate.rules).unwrap();
    let price = rules["prices"]["training"].as_i64().unwrap()
        + rules["moves"]["training_ground"].as_i64().unwrap()
        + (rules["features"]["road"][1].as_i64().unwrap() + rules["features"]["power"][1].as_i64().unwrap()) * 100;
    let plan = design(&c, layout.clone(), price);
    let decoded: Change = serde_json::from_value(serde_json::to_value(&plan).unwrap()).unwrap();
    facilities::apply(&mut w, &mut c, decoded).unwrap();
    assert_eq!(facilities::view(&w, &c).estate.state.layout, before);
    assert!(facilities::apply(&mut w, &mut c, plan.clone()).is_err());
    assert!(facilities::apply(&mut w, &mut c, Change::Act { facility: Kind::TrainingGround, action: Action::Upgrade }).is_err());
    assert_eq!(w.club(id).unwrap().finances.balance, budget - price);
    assert_eq!(c.clubs[&id].ledger.facilities, price);
    c.facilities = serde_json::from_slice(&serde_json::to_vec(&c.facilities).unwrap()).unwrap();
    let done = c.facilities.estates[&id].works.as_ref().unwrap().done;
    c.club_id = w.clubs.iter().find(|club| club.id != id).unwrap().id;
    facilities::switch_club(&w, &mut c);
    assert!(facilities::view(&w, &c).estate.state.layout.land.is_empty());
    c.date = done;
    facilities::daily(&mut w, &mut c);
    c.club_id = id;
    facilities::switch_club(&w, &mut c);
    let state = facilities::view(&w, &c).estate.state;
    assert_eq!(state.layout, layout);
    assert!(state.works.is_none());
    assert!(facilities::apply(&mut w, &mut c, plan).is_err());
}

#[test]
fn estate_invalid_or_unfunded_plans_never_spend() {
    let (_, mut w, mut c) = setup(501, 1, Seat::club(true, false));
    let v = facilities::view(&w, &c);
    let base = v.estate.state.layout;
    for pose in [
        base.placements[&Kind::Office],
        Pose { x: 0, z: 0, site: Site::Home, turn: 0 },
        Pose { x: 260, z: 0, site: Site::Home, turn: 0 },
        Pose { x: 0, z: 0, site: Site::Academy, turn: 0 },
        Pose { x: i16::MIN, z: 0, site: Site::Home, turn: 0 },
    ] {
        let mut bad = base.clone();
        bad.placements.insert(Kind::Gym, pose);
        let change = design(&c, bad, 0);
        let err = facilities::apply(&mut w, &mut c, change).unwrap_err();
        assert!(err.contains("clear plot"), "{err}");
    }
    let mut bad = base.clone();
    bad.placements.remove(&Kind::Office);
    let change = design(&c, bad, 0);
    assert!(facilities::apply(&mut w, &mut c, change).is_err());
    let mut land = base.clone();
    land.land.insert(Land::West);
    let cheap = design(&c, land.clone(), 1);
    assert!(facilities::apply(&mut w, &mut c, cheap).unwrap_err().contains("quote"));
    assert_eq!(w.club(c.club_id).unwrap().finances.balance, v.balance);
    w.clubs.iter_mut().find(|club| club.id == c.club_id).unwrap().finances.balance = 0;
    let change = design(&c, land, 800_000);
    assert!(facilities::apply(&mut w, &mut c, change).unwrap_err().contains("cash"));
    assert!(c.facilities.estates.is_empty());
    let legacy: facilities::Facilities = serde_json::from_str("{}").unwrap();
    assert!(legacy.estates.is_empty());
}

#[test]
fn estate_manager_can_withdraw_or_present_a_plan_without_charging_in_advance() {
    let (_, mut w, mut c) = setup(502, 1, Seat::club(false, true));
    rich(&mut w, &c);
    c.clubs.get_mut(&c.club_id).unwrap().board_confidence = 85.;
    let v = facilities::view(&w, &c);
    let mut land = v.estate.state.layout;
    land.land.insert(Land::East);
    let plan = design(&c, land, 1_200_000);
    facilities::apply(&mut w, &mut c, plan.clone()).unwrap();
    assert_eq!(w.club(c.club_id).unwrap().finances.balance, v.balance);
    let p = facilities::view(&w, &c).proposals.remove(0);
    assert!(p.meeting.is_some() && facilities::has_proposals(&c));
    facilities::apply(&mut w, &mut c, Change::Withdraw { id: p.id }).unwrap();
    assert!(!facilities::has_proposals(&c));
    facilities::apply(&mut w, &mut c, plan).unwrap();
    assert!(facilities::board_decides(&mut w, &mut c, 1.).contains("approved"));
    assert_eq!(w.club(c.club_id).unwrap().finances.balance, v.balance - 1_200_000);
    assert!(!facilities::has_proposals(&c));
}

#[test]
fn estate_approval_rechecks_takeover_and_finances_before_payment() {
    use fsw_core::career::extra::clubhouse::{Bid, BidStyle};
    let (_, mut w, mut c) = setup(503, 1, Seat::club(false, true));
    rich(&mut w, &c);
    c.clubs.get_mut(&c.club_id).unwrap().board_confidence = 90.;
    let v = facilities::view(&w, &c);
    let mut layout = v.estate.state.layout;
    layout.land.insert(Land::West);
    let change = design(&c, layout, 800_000);
    facilities::apply(&mut w, &mut c, change.clone()).unwrap();
    c.extra.clubhouse.takeover = Some(Bid {
        name: "Incoming board".into(),
        kind: fsw_core::model::OwnerKind::Investor,
        style: BidStyle::Tycoon,
        announced: c.date,
        completes: c.date.add_days(30),
        wants_own_manager: false,
    });
    assert!(facilities::board_decides(&mut w, &mut c, 1.).contains("takeover"));
    assert!(facilities::apply(&mut w, &mut c, change.clone()).is_err());
    assert_eq!(w.club(c.club_id).unwrap().finances.balance, v.balance);
    c.extra.clubhouse.takeover = None;
    facilities::apply(&mut w, &mut c, change).unwrap();
    w.clubs.iter_mut().find(|club| club.id == c.club_id).unwrap().finances.balance = 100;
    assert!(facilities::board_decides(&mut w, &mut c, 1.).contains("cash"));
    assert!(c.facilities.estates.is_empty());
}
