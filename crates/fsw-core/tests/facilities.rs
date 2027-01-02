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
    assert!(world.clubs.iter().all(|x| facilities::gym_factor(&world, &c, x.id) == 1.0));
    assert_eq!(facilities::upkeep(&world, &c), 0);
}

#[test]
fn a_better_gym_helps_a_little() {
    let (pack, world, c) = setup(3, 2, Seat::club(true, false));
    let tired: Vec<_> = world.squad(c.club_id).map(|p| p.id).collect();
    // One night, with the same dice.
    let food = c.facilities.items[&Kind::Canteen].level;
    let run = |level: u8, condition: f32, canteen: u8| {
        let (mut w, mut c) = (world.clone(), c.clone());
        c.facilities.items.get_mut(&Kind::Canteen).unwrap().level = canteen;
        let gym = c.facilities.items.get_mut(&Kind::Gym).unwrap();
        (gym.level, gym.condition) = (level, condition);
        let factor = facilities::gym_factor(&w, &c, c.club_id);
        tired.iter().for_each(|id| c.players.entry(*id).or_default().condition = 0.5);
        day(&mut w, &mut c, &pack);
        (factor, tired.iter().map(|id| c.players[id].condition).sum::<f32>() / tired.len() as f32)
    };
    let [none, usual, best, ruin] = [(0, 80.0), (3, 80.0), (5, 80.0), (5, 0.0)].map(|(level, condition)| run(level, condition, food));
    assert!((best.0 - 1.06).abs() < 1e-9 && (ruin.0 - 1.01).abs() < 1e-9 && (none.0 - 0.91).abs() < 1e-9);
    assert!(none.1 < usual.1 && usual.1 < ruin.1 && ruin.1 < best.1, "{none:?} {usual:?} {ruin:?} {best:?}");
    // Real, but small: under a point of energy a night.
    assert!(best.1 - usual.1 < 0.012, "{usual:?} {best:?}");
    // Good food comes on top, and both together are still small.
    let (fed, both) = (run(3, 80.0, 5), run(5, 80.0, 5));
    assert!(both.1 > best.1 && both.1 > fed.1 && both.1 - usual.1 < 0.02, "{usual:?} {best:?} {fed:?} {both:?}");
}

#[test]
fn a_better_gym_makes_players_stronger_sooner() {
    let (_, world, c) = setup(3, 2, Seat::club(true, false));
    let run = |level: u8| {
        let (mut w, mut c) = (world.clone(), c.clone());
        fsw_core::career::training::ensure(&w, &mut c);
        c.facilities.items.get_mut(&Kind::Gym).unwrap().level = level;
        let ids: Vec<_> = w.squad(c.club_id).filter(|p| p.person.birth_date.age_on(c.date) < 23).map(|p| p.id).collect();
        for _ in 0..30 {
            ids.iter().for_each(|id| c.training.players.get_mut(id).unwrap().days_trained = 5);
            fsw_core::career::training::weekly(&mut w, &mut c);
        }
        let names = fsw_core::model::Attributes::NAMES;
        let sum = |name: &str| -> f64 {
            let i = names.iter().position(|n| *n == name).unwrap();
            ids.iter().map(|id| f64::from(w.player(*id).unwrap().attributes.values()[i]) + f64::from(c.training.players[id].progress[i])).sum()
        };
        (sum("strength"), sum("passing"))
    };
    let (usual, best) = (run(3), run(5));
    assert!(best.0 > usual.0 + 1.0, "{usual:?} {best:?}");
    // Who is stronger is also a little nearer to his limit, and that counts for everything.
    assert!((best.1 - usual.1).abs() < 0.1, "{usual:?} {best:?}");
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
    let ground = world.stadium(world.club(c.club_id).unwrap().stadium_id).unwrap();
    let now = ground.capacity;
    assert!(now > capacity, "{capacity} -> {now}");
    assert!(ground.bowl_view().rebuilt);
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

use facilities::stands::ChangeSet;

#[test]
fn stand_closures_follow_the_venue_and_the_replay_keeps_the_kickoff_bowl() {
    let (_, mut w, mut c) = setup(930, 1, Seat::club(true, false));
    rich(&mut w, &c);
    let first = facilities::view(&w, &c);
    let stadium = first.stadium.unwrap();
    let original = stadium.bowl();
    let mut design = original.clone();
    design.sides[1].cover = if original.sides[1].cover == 100 { 0 } else { 100 };
    design.sides[1].name = "The Railway End".into();
    let cost = first.estate.unit * 2 + 1000;
    let plan = ChangeSet { venue: stadium.id, original: original.clone(), design: design.clone() };
    let change = Change::StadiumDesign { club: c.club_id, plan, expected: cost };
    facilities::apply(&mut w, &mut c, change.clone()).unwrap();
    assert!(facilities::apply(&mut w, &mut c, change.clone()).is_err());
    assert!(facilities::apply(&mut w, &mut c, Change::Act { facility: Kind::Stadium, action: Action::Upgrade }).is_err());
    assert_eq!(first.balance - cost, w.club(c.club_id).unwrap().finances.balance);
    let s = w.stadium(stadium.id).unwrap();
    let end = s.record.venue.stand_works.as_ref().unwrap().done;
    assert_eq!(s.available(), stadium.capacity - original.sides[1].capacity / 2);
    let saved: fsw_core::model::Stadium = serde_json::from_slice(&serde_json::to_vec(s).unwrap()).unwrap();
    assert_eq!(&saved, s);
    c.date = c.season.fixtures.iter().find(|f| f.home == c.club_id && !f.neutral).unwrap().date;
    let (_, live) = career::live::start(&w, &c).unwrap();
    let visual = live.visuals.unwrap();
    assert_eq!(visual.capacity, s.available());
    assert!(live.attendance <= visual.capacity);
    assert_eq!(visual.bowl.as_ref().unwrap(), &s.bowl_view());
    assert!(!s.bowl_view().rebuilt, "the old stands stay up until the handover");
    c.date = end;
    facilities::daily(&mut w, &mut c);
    let s = w.stadium(stadium.id).unwrap();
    assert_eq!(s.bowl(), design);
    assert_eq!(s.available(), s.capacity);
    assert!(s.bowl_view().rebuilt);
    let shown = visual.bowl.unwrap();
    assert_eq!(shown.design, original);
    assert!(!shown.rebuilt);
    assert!(facilities::apply(&mut w, &mut c, change).is_err());
}

#[test]
fn only_a_new_shape_counts_as_a_rebuilt_ground() {
    let (_, w, c) = setup(934, 1, Seat::club(true, false));
    let old = w.stadium(w.club(c.club_id).unwrap().stadium_id).unwrap();
    let rebuilt = |change: fn(&mut fsw_core::model::Bowl)| {
        let (mut s, mut b) = (old.clone(), old.bowl());
        change(&mut b);
        s.rebuild(b);
        s
    };
    let painted = rebuilt(|b| {
        b.sides[0].name = "The Shed".into();
        b.sides[2].colour = "#123456".into();
        b.screens = (b.screens + 1) % 3;
        b.towers = !b.towers;
        b.dugouts = !b.dugouts;
        b.digital = !b.digital;
    });
    assert!(!painted.bowl_view().rebuilt);
    assert!(!serde_json::to_string(&painted).unwrap().contains("rebuilt"));
    assert!(rebuilt(|b| b.corners[1] = !b.corners[1]).bowl_view().rebuilt);
    assert!(rebuilt(|b| b.sides[3].capacity += 10).bowl_view().rebuilt);
    // A later coat of paint does not bring the old ground back.
    let mut s = rebuilt(|b| b.sides[1].hospitality = !b.sides[1].hospitality);
    let mut b = s.bowl();
    b.sides[0].colour = "#654321".into();
    s.rebuild(b);
    assert!(s.bowl_view().rebuilt);
}

#[test]
fn stadium_plans_check_costs_and_limits_before_board_approval() {
    let (_, mut w, mut c) = setup(931, 1, Seat::club(false, true));
    rich(&mut w, &c);
    let club = c.club_id;
    c.clubs.get_mut(&club).unwrap().board_confidence = 90.;
    let v = facilities::view(&w, &c);
    let stadium = v.stadium.unwrap();
    let original = stadium.bowl();
    let mut p = ChangeSet { venue: stadium.id, design: original.clone(), original };
    let change = |plan: ChangeSet, expected| Change::StadiumDesign { club, plan, expected };
    p.design.sides[2].capacity = u32::MAX;
    assert!(facilities::apply(&mut w, &mut c, change(p.clone(), 1)).is_err());
    p.design = p.original.clone();
    p.design.sides[2].capacity -= 100;
    assert!(facilities::apply(&mut w, &mut c, change(p.clone(), 1)).is_err());
    facilities::apply(&mut w, &mut c, change(p, 85000)).unwrap();
    assert_eq!(w.club(club).unwrap().finances.balance, v.balance);
    assert!(facilities::board_decides(&mut w, &mut c, 1.).contains("approved"));
    assert_eq!(w.club(club).unwrap().finances.balance, v.balance - 85000);
    let s = w.stadium(stadium.id).unwrap();
    c.date = s.record.venue.stand_works.as_ref().unwrap().done;
    facilities::daily(&mut w, &mut c);
    assert_eq!(w.stadium(stadium.id).unwrap().capacity, stadium.capacity - 100);
}

#[test]
fn world_editor_layouts_and_history_survive_season_and_job_changes() {
    use fsw_core::editor::{update, Table};
    let (pack, mut w, mut c) = setup(932, 1, Seat::club(true, false));
    let id = c.club_id;
    let sid = w.club(id).unwrap().stadium_id;
    update(&mut w, &pack, Table::Clubs, id, &[("estate_layout".into(), "campus".into())]).unwrap();
    update(&mut w, &pack, Table::Stadiums, sid, &[("ground_style".into(), "arena".into())]).unwrap();
    let view = facilities::view(&w, &c);
    let bowl = view.estate.bowl.unwrap();
    assert_eq!(bowl.design.style, fsw_core::model::GroundStyle::Arena);
    assert!(!bowl.rebuilt, "the editor describes a ground, it does not build one");
    assert_eq!(view.estate.state.layout.placements[&Kind::Gym].site, Site::Training);
    assert_eq!(view.estate.state.layout.placements[&Kind::Canteen].site, Site::Academy);
    let before = c.facilities.estate_history[&id][0].clone();
    c.season.year += 1;
    facilities::ensure(&w, &mut c);
    facilities::ensure(&w, &mut c);
    assert_eq!(c.facilities.estate_history[&id].len(), 2);
    c.club_id = w.clubs.iter().find(|a| a.id != id).unwrap().id;
    facilities::switch_club(&w, &mut c);
    assert_eq!(c.facilities.estate_history[&id][0], before);
    assert_eq!(facilities::view(&w, &c).estate.history.len(), 1);
}

#[test]
fn affluent_ai_club_builds_only_once_and_keeps_its_training_campus() {
    let (_, mut w, mut c) = setup(933, 1, Seat::club(true, false));
    let club = w.clubs.iter_mut().find(|x| x.tier == 1 && x.id != c.club_id && (x.id + c.season.year as u32) % 4 == 0).unwrap();
    club.finances.balance = 600_000_000;
    let id = club.id;
    facilities::ensure_ai_club(&w, &mut c, id);
    c.facilities.ai_clubs.get_mut(&id).unwrap().items.get_mut(&Kind::TrainingGround).unwrap().level = 5;
    c.date = fsw_core::date::Date::new(c.season.year, 7, 1);
    facilities::daily(&mut w, &mut c);
    let work = c.facilities.estates[&id].works.as_ref().unwrap();
    assert!(work.cost > 0);
    assert!(work.layout.land.contains(&Land::Training));
    c.date = work.done;
    facilities::daily(&mut w, &mut c);
    c.club_id = id;
    facilities::switch_club(&w, &mut c);
    let view = facilities::view(&w, &c);
    assert_eq!(view.estate.state.layout.placements[&Kind::TrainingGround].site, Site::Training);
}
