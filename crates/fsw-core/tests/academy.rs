//! Youth academy: intake day for every playable club, the preview, facility
//! upgrades through the owner or the board, academy training and the
//! manager's decisions on youngsters.

use fsw_core::career::academy::{self, Change, Facility};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8, seat: Seat) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, seat).unwrap();
    (pack, world, c)
}

/// Advances until the career date reaches `date` (match days are played).
fn until(world: &mut World, c: &mut Career, pack: &Pack, date: fsw_core::date::Date) {
    for _ in 0..800 {
        if c.date >= date {
            return;
        }
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Sacked => panic!("sacked"),
            _ => {}
        }
    }
    panic!("never reached {date}");
}

fn youth(world: &World, club: Id) -> usize {
    world.squad(club).filter(|p| p.squad == SquadRole::Youth).count()
}

#[test]
fn intake_day_brings_youngsters_to_every_playable_club_once() {
    let (pack, mut world, mut c) = setup(11, 2, Seat::club(true, true));
    let club = c.club_id;
    let year = academy::intake_year(&c);
    until(&mut world, &mut c, &pack, academy::preview_date(year).add_days(1));
    let preview = c.academy.preview.clone().expect("a preview on 1 February");
    assert_eq!(preview.year, year);
    assert!(c.inbox.iter().any(|m| m.subject == "Youth intake preview"));
    // Academy news becomes club knowledge, so youth staff can talk about it.
    assert!(c.talk.facts.iter().any(|f| f.topic == fsw_core::talk::Topic::Academy && f.text.contains("previewed")));

    let before: Vec<(Id, usize)> = world.clubs.iter().map(|cl| (cl.id, youth(&world, cl.id))).collect();
    until(&mut world, &mut c, &pack, academy::intake_date(year).add_days(1));
    assert_eq!(c.academy.last_intake, year);
    assert_eq!(c.academy.intakes.len(), 1);
    let intake = &c.academy.intakes[0];
    assert!((2..=8).contains(&intake.players.len()), "{}", intake.players.len());
    for id in &intake.players {
        let p = world.player(*id).unwrap();
        assert_eq!(p.club_id, Some(club));
        assert_eq!(p.squad, SquadRole::Youth);
        assert!((15..=16).contains(&world.age(&p.person)));
        assert!(c.players.contains_key(id) && c.training.players.contains_key(id) || c.date > intake.date);
    }
    assert!(c.inbox.iter().any(|m| m.subject == "Youth intake day"));
    for (id, n) in before {
        let now = youth(&world, id);
        if academy::has_academy(&world, id) {
            assert!(now >= n + 2, "club {id}: {n} -> {now}");
        } else {
            assert_eq!(now, n, "background club {id}");
        }
    }

    // The season's end does not run a second intake.
    let after = youth(&world, club);
    let end = c.season.rollover.add_days(1);
    until(&mut world, &mut c, &pack, end);
    assert_eq!(c.academy.intakes.len(), 1);
    assert!(youth(&world, club) <= after, "only graduations and releases at the season's end");
}

#[test]
fn an_older_save_gets_its_missed_intake_at_the_season_end() {
    let (pack, mut world, mut c) = setup(12, 3, Seat::club(false, true));
    let club = c.club_id;
    let n = youth(&world, club);
    academy::catch_up(&mut world, &mut c, &pack);
    assert_eq!(c.academy.last_intake, academy::intake_year(&c));
    assert!(youth(&world, club) >= n + 2);
    // Running it again does nothing.
    let m = youth(&world, club);
    academy::catch_up(&mut world, &mut c, &pack);
    assert_eq!(youth(&world, club), m);
}

#[test]
fn the_owner_builds_and_the_work_finishes() {
    let (pack, mut world, mut c) = setup(13, 2, Seat::club(true, false));
    let club = c.club_id;
    let level = academy::level(&world, &c, club, Facility::Training);
    let balance = world.club(club).unwrap().finances.balance;
    let cost = academy::build_cost(&world, club, level + 1);
    academy::apply(&mut world, &mut c, Change::Upgrade { facility: Facility::Training }).unwrap();
    // The club pays, or the owner puts the money in first.
    let funded = c.clubs[&club].ledger.owner_funding;
    assert_eq!(world.club(club).unwrap().finances.balance, balance + funded - cost);
    assert!(funded == 0 || funded == cost);
    assert_eq!(c.clubs[&club].ledger.academy, cost);
    let done = c.academy.project.as_ref().unwrap().done;
    // A second job waits for the first.
    assert!(academy::apply(&mut world, &mut c, Change::Upgrade { facility: Facility::Junior }).is_err());
    until(&mut world, &mut c, &pack, done.add_days(1));
    assert!(c.academy.project.is_none());
    assert_eq!(academy::level(&world, &c, club, Facility::Training), level + 1);
    assert!(academy::upkeep(&world, &c, club) > 0);
    // The owner cannot move youngsters around.
    let kid = world.squad(club).find(|p| p.squad == SquadRole::Youth).unwrap().id;
    assert!(academy::apply(&mut world, &mut c, Change::Promote { player_id: kid }).is_err());
}

#[test]
fn a_manager_asks_the_board() {
    let (pack, mut world, mut c) = setup(14, 3, Seat::club(false, true));
    let club = c.club_id;
    let balance = world.club(club).unwrap().finances.balance;
    academy::apply(&mut world, &mut c, Change::Upgrade { facility: Facility::Recruitment }).unwrap();
    assert!(c.academy.request.is_some());
    assert_eq!(world.club(club).unwrap().finances.balance, balance, "nothing is spent until the board says yes");
    assert!(academy::apply(&mut world, &mut c, Change::Upgrade { facility: Facility::Junior }).is_err());
    let day = c.date.add_days(4);
    until(&mut world, &mut c, &pack, day);
    assert!(c.academy.request.is_none());
    let answered = c.inbox.iter().any(|m| m.subject == "Academy request approved" || m.subject == "Academy request turned down");
    assert!(answered);
    assert_eq!(c.academy.project.is_some(), c.academy.refused_until.is_none());
}

#[test]
fn better_facilities_and_coaches_help() {
    let (_, mut world, mut c) = setup(15, 2, Seat::club(false, true));
    let club = c.club_id;
    let base = academy::growth_factor(&world, &c, club);
    c.academy.levels.entry(club).or_default().insert(Facility::Training, 5);
    assert!(academy::growth_factor(&world, &c, club) > base);
    // A better youth coach raises the academy's coaching.
    let q = academy::coaching_quality(&world, &c, club);
    let id = academy::head(&world, &c, club).unwrap().id;
    let s = world.staff.iter_mut().find(|s| s.id == id).unwrap();
    s.attributes.youth_development = 99;
    s.attributes.coaching = 99;
    assert!(academy::coaching_quality(&world, &c, club) > q);
}

#[test]
fn junior_coaching_lifts_the_intake() {
    let pack = Pack::england();
    let mut total = [0.0f64; 2];
    let mut count = [0usize; 2];
    for (i, junior) in [None, Some(5u8)].into_iter().enumerate() {
        let (_, mut world, mut c) = setup(16, 4, Seat::club(false, true));
        let club = c.club_id;
        if let Some(l) = junior {
            c.academy.levels.entry(club).or_default().insert(Facility::Junior, l);
        }
        for year in 0..8 {
            academy::intake(&mut world, &mut c, &pack, 2100 + year);
            let last = c.academy.intakes.last().unwrap();
            for id in &last.players {
                total[i] += f64::from(world.player(*id).unwrap().ability);
                count[i] += 1;
            }
        }
    }
    let mean = |i: usize| total[i] / count[i] as f64;
    assert!(mean(1) > mean(0) + 2.0, "{} vs {}", mean(1), mean(0));
}

#[test]
fn manager_runs_academy_training_and_decides_on_youngsters() {
    let (pack, mut world, mut c) = setup(17, 2, Seat::club(false, true));
    let club = c.club_id;
    let kids: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Youth).map(|p| p.id).take(3).collect();
    let p = world.player(kids[0]).unwrap().clone();
    assert!(academy::trains_in_academy(&c, &p));
    academy::apply(&mut world, &mut c, Change::FirstTeam { player_id: kids[0], on: true }).unwrap();
    assert!(!academy::trains_in_academy(&c, world.player(kids[0]).unwrap()));
    academy::apply(&mut world, &mut c, Change::Plan { key: "technical".into() }).unwrap();
    assert!(academy::apply(&mut world, &mut c, Change::Plan { key: "nonsense".into() }).is_err());

    // A week of training: academy players train every weekday.
    let day = c.date.add_days(8);
    until(&mut world, &mut c, &pack, day);

    academy::apply(&mut world, &mut c, Change::Promote { player_id: kids[1] }).unwrap();
    assert_eq!(world.player(kids[1]).unwrap().squad, SquadRole::Senior);
    academy::apply(&mut world, &mut c, Change::Release { player_id: kids[2] }).unwrap();
    assert_eq!(world.player(kids[2]).unwrap().club_id, None);
    assert!(academy::apply(&mut world, &mut c, Change::Release { player_id: kids[2] }).is_err());

    let v = academy::view(&world, &c);
    assert!(v.can_coach && v.can_decide && !v.owner);
    assert_eq!(v.facilities.len(), 3);
    assert!(v.players.iter().any(|r| r.id == kids[0] && r.first_team));
    assert!(v.players.iter().all(|r| (1..=5).contains(&r.stars)));
    assert_eq!(v.plan, "technical");
    assert_eq!(v.log.len(), 2);
}
