//! Recruitment and the club page: scouting assignments raise knowledge and
//! write graded reports, staff can be hired and released, and every club
//! has a page, with a history once a season has been played.

use fsw_core::career::recruit::{self, Brief, Focus, PlayerSearch, StaffSearch, Target};
use fsw_core::career::{self, club_page, Career, Seat, Stop};
use fsw_core::model::{Id, StaffRole, World};
use fsw_core::{generate, Pack};

fn setup() -> (Pack, World, Career, Id) {
    setup_seed(2026)
}

fn setup_seed(seed: u64) -> (Pack, World, Career, Id) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, career, club)
}

fn days(world: &mut World, c: &mut Career, pack: &Pack, n: i64) {
    let end = c.date.add_days(n);
    while c.date < end {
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
fn assignments_write_reports_and_narrow_ranges() {
    let (pack, mut world, mut c, club) = setup();
    let scouts: Vec<Id> = world.club_staff(club).filter(|s| s.role == StaffRole::Scout).map(|s| s.id).collect();
    assert!(!scouts.is_empty(), "a division two club has scouts");
    let top = world.competitions.iter().find(|x| x.tier == Some(1)).unwrap().id;
    let brief = Brief { position: None, min_age: None, max_age: Some(30), max_value: None, max_wage: None, target: Target::Any };
    recruit::assign(&world, &mut c, scouts[0], Focus::Competition { id: top }, brief.clone(), Some(3)).unwrap();
    // Our own club cannot be an assignment, and only scouts take them.
    assert!(recruit::assign(&world, &mut c, scouts[0], Focus::Club { id: club }, brief.clone(), None).is_err());
    let manager = world.club_staff(club).find(|s| s.role == StaffRole::Coach).map(|s| s.id).unwrap();
    assert!(recruit::assign(&world, &mut c, manager, Focus::FreeAgents, brief, None).is_err());

    let before = recruit::view(&world, &c).reports.len();
    assert_eq!(before, 0);
    days(&mut world, &mut c, &pack, 30);
    let v = recruit::view(&world, &c);
    assert!(v.reports.len() >= 6, "four weeks of scouting gave {} reports", v.reports.len());
    for r in &v.reports {
        let p = world.player(r.player.id).unwrap();
        let tier1 = p.club_id.and_then(|x| world.club(x)).map(|x| x.competition_id) == Some(top);
        assert!(tier1 || p.club_id.is_none(), "{} is outside the assignment", r.player.name);
        assert!(r.knowledge > 25);
        assert!(r.player.ability_lo <= p.ability && p.ability <= r.player.ability_hi, "the range holds the truth");
        assert!((1..=10).contains(&r.current_stars));
        let full = recruit::full_report(&world, &c, r.player.id).unwrap();
        assert!(!full.verdict.is_empty());
    }
    // Knowledge narrows the range: well-known players are exact.
    let known = v.reports.iter().filter(|r| r.knowledge >= recruit::KNOWN()).count();
    let exact = v.reports.iter().filter(|r| r.knowledge >= recruit::KNOWN() && r.player.ability_lo == r.player.ability_hi).count();
    assert_eq!(known, exact);
    assert!(c.inbox.iter().any(|m| m.from == "Chief scout") || v.reports.iter().all(|r| r.grade > recruit::Grade::B));

    // The recruitment search finds the same players with filters.
    let q: PlayerSearch = serde_json::from_str(r#"{"min_knowledge": 30, "competition_id": null}"#).unwrap();
    let rows = recruit::player_search(&world, &c, &q);
    assert!(rows.iter().all(|r| r.row.knowledge >= 30));
    assert!(!rows.is_empty());

    // Cancelling ends the assignment.
    let id = c.recruit.assignments[0].id;
    recruit::cancel(&mut c, id).unwrap();
    assert!(c.recruit.assignments.is_empty());
}

#[test]
fn staff_can_be_hired_and_released() {
    let (_pack, mut world, mut c, club) = setup();
    let q = StaffSearch { role: Some(StaffRole::Scout), free_only: true, ..Default::default() };
    let free = recruit::staff_search(&world, &c, &q);
    assert!(!free.is_empty(), "unattached scouts exist");
    let pick = free.iter().find(|s| s.willing).expect("a willing scout");
    // A wage far below the demand is turned down.
    assert!(recruit::hire_staff(&mut world, &mut c, pick.id, pick.demand / 3, 2).is_err());
    // Make room in the wage budget, then hire.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly += 100_000;
    let before = world.club_staff(club).filter(|s| s.role == StaffRole::Scout).count();
    recruit::hire_staff(&mut world, &mut c, pick.id, pick.demand, 2).unwrap();
    assert_eq!(world.club_staff(club).filter(|s| s.role == StaffRole::Scout).count(), before + 1);
    // Managers are not hired here.
    let mgr = world.staff.iter().find(|s| s.role == StaffRole::Manager && s.club_id.is_none()).unwrap().id;
    assert!(recruit::hire_staff(&mut world, &mut c, mgr, 1_000_000, 2).is_err());

    // Poaching from another club costs compensation and that club refills the job.
    let balance = world.club(club).unwrap().finances.balance;
    let target = recruit::staff_search(&world, &c, &StaffSearch { role: Some(StaffRole::Physio), ..Default::default() })
        .into_iter()
        .find(|s| s.willing && s.club_id.is_some() && s.compensation > 0 && s.compensation < balance)
        .expect("a physio to poach");
    let from = target.club_id.unwrap();
    let had = world.club_staff(from).filter(|s| s.role == StaffRole::Physio).count();
    let free_physios = world.staff.iter().filter(|s| s.club_id.is_none() && s.role == StaffRole::Physio).count();
    recruit::hire_staff(&mut world, &mut c, target.id, target.demand, 3).unwrap();
    assert_eq!(world.club(club).unwrap().finances.balance, balance - target.compensation);
    let now = world.club_staff(from).filter(|s| s.role == StaffRole::Physio).count();
    assert_eq!(now, if free_physios > 0 { had } else { had - 1 });

    // Release the new scout.
    recruit::release_staff(&mut world, &mut c, pick.id).unwrap();
    assert!(world.staff.iter().find(|s| s.id == pick.id).unwrap().club_id.is_none());
}

#[test]
fn every_club_has_a_page_and_history_after_a_season() {
    // A seed where an untouched manager lasts the season (match engine
    // changes moved the old one).
    let (pack, mut world, mut c, club) = setup_seed(2028);
    for x in world.clubs.iter().map(|x| x.id).collect::<Vec<_>>() {
        let page = club_page::club_page(&world, &c, &pack, x).expect("a page");
        assert!(!page.squad.is_empty());
        assert!(page.stadium.is_some());
        assert_eq!(page.own, x == club);
        assert_eq!(page.finances.is_some(), x == club);
        if x != club {
            assert_eq!(page.club.finances.balance, 0, "other clubs' books stay private");
        }
    }
    // A full season fills the history for every club.
    let year = c.season.year;
    loop {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => break,
            Stop::Sacked => panic!("sacked"),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    let rec = c.history.last().unwrap();
    assert_eq!(rec.year, year);
    let champion = rec.champions[0].1;
    let page = club_page::club_page(&world, &c, &pack, champion).unwrap();
    assert_eq!(page.history.len(), 1);
    assert_eq!(page.history[0].position, Some(1));
    assert!(page.history[0].champions);
    assert!(!page.honours.is_empty());
    // Every league club has a finishing place.
    let league_clubs: usize = world.competitions.iter().filter(|x| x.kind == fsw_core::model::CompetitionKind::League).map(|x| x.club_ids.len()).sum();
    assert_eq!(rec.positions.len(), league_clubs);
}

#[test]
fn unknown_players_show_attribute_ranges() {
    let (pack, mut world, mut c, club) = setup();
    // Our own players are known exactly.
    let mine = world.squad(club).next().unwrap().id;
    let own = fsw_core::career::view::player_profile(&world, &c, mine).unwrap();
    assert!(own.attribute_ranges.is_none() && own.ability_range.is_none());
    assert_eq!(own.detail.player.attributes, world.player(mine).unwrap().attributes);

    // A player in another country: wide ranges that hold the true numbers.
    let far = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club && recruit::knowledge(&world, &c, p) < recruit::KNOWN())).unwrap().id;
    let check = |world: &World, c: &Career| {
        let prof = fsw_core::career::view::player_profile(world, c, far).unwrap();
        let p = world.player(far).unwrap();
        let ranges = prof.attribute_ranges.clone().expect("ranges for a player we hardly know");
        for (n, v) in fsw_core::model::Attributes::NAMES.iter().zip(p.attributes.values()) {
            let (lo, hi) = ranges[n];
            assert!(lo <= v && v <= hi, "{n}: {v} outside {lo}-{hi}");
        }
        let (lo, hi) = prof.ability_range.unwrap();
        assert!(lo <= p.ability && p.ability <= hi);
        ranges.values().map(|(lo, hi)| u32::from(hi - lo)).sum::<u32>()
    };
    let before = check(&world, &c);
    // Searching by an attribute works on what the club can see.
    let q = PlayerSearch { attribute: Some(("pace".into(), 1)), ..Default::default() };
    assert!(!recruit::player_search(&world, &c, &q).is_empty());

    // A scout's look narrows the ranges; a full report shows exact numbers.
    let scout = world.club_staff(club).find(|s| s.role == StaffRole::Scout).unwrap().id;
    let brief = Brief { position: None, min_age: None, max_age: None, max_value: None, max_wage: None, target: Target::Any };
    recruit::assign(&world, &mut c, scout, Focus::Club { id: world.player(far).unwrap().club_id.unwrap() }, brief, Some(4)).unwrap();
    days(&mut world, &mut c, &pack, 10);
    let k = recruit::knowledge(&world, &c, world.player(far).unwrap());
    if k < recruit::KNOWN() && world.player(far).unwrap().club_id.is_some() {
        assert!(check(&world, &c) <= before, "ranges never widen as knowledge grows");
    }
    fsw_core::career::market::scout(&world, &mut c, far).unwrap();
    days(&mut world, &mut c, &pack, 30);
    let prof = fsw_core::career::view::player_profile(&world, &c, far).unwrap();
    if world.player(far).unwrap().club_id != Some(club) {
        assert!(prof.attribute_ranges.is_none(), "a finished report shows exact numbers");
        assert_eq!(prof.detail.player.attributes, world.player(far).unwrap().attributes);
    }
}
