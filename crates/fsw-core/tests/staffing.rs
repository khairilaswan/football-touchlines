//! The Staff screen: overview, renewals, job changes and the end-of-contract rules.

use fsw_core::career::staffing::{self, Department};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, StaffRole, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Id) {
    let pack = Pack::england();
    let world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    (pack, world, club)
}

fn to_season_end(world: &mut World, c: &mut Career, pack: &Pack) {
    let year = c.season.year;
    for _ in 0..800 {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
            Stop::SeasonEnd { year: y } => {
                assert_eq!(y, year);
                return;
            }
            Stop::Sacked => panic!("sacked"),
        }
    }
    panic!("season never ended");
}

#[test]
fn the_overview_covers_every_member_of_staff() {
    let (_, mut world, club) = setup(5, 2);
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let v = staffing::view(&world, &c);
    let shown: usize = v.departments.iter().map(|d| d.staff.len()).sum();
    assert_eq!(shown, world.club_staff(club).count());
    assert!(v.can_manage && v.auto_renew);
    for d in &v.departments {
        assert!(d.rank >= 1 && d.rank <= d.clubs, "{:?}", d.department);
        for r in &d.staff {
            assert_eq!(Department::of(r.role), d.department);
        }
    }
    assert_eq!(v.slots.len(), StaffRole::ALL.len());
    // A person seat cannot manage the staff.
    let (_, mut w2, club2) = setup(5, 2);
    let scout = w2.club_staff(club2).find(|s| s.role == StaffRole::Scout).unwrap().id;
    let seat = Seat::person(fsw_core::career::roles::PersonSeat::Staff { id: scout, job: fsw_core::career::roles::StaffJob::Scout });
    if let Ok(p) = career::new_career(&mut w2, club2, seat) {
        assert!(!staffing::view(&w2, &p).can_manage);
    }
}

#[test]
fn renewals_need_a_fair_offer_and_stop_after_two_refusals() {
    let (_, mut world, club) = setup(9, 3);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    let s = world.club_staff(club).find(|s| s.role == StaffRole::Coach).unwrap().clone();
    let ask = staffing::ask(&world, &c, &s);
    assert_eq!(ask.rounds_left, 2);
    let low = staffing::renew(&mut world, &mut c, s.id, ask.wage / 2, ask.years).unwrap();
    assert!(low.contains("turned it down"), "{low}");
    let low = staffing::renew(&mut world, &mut c, s.id, ask.wage / 2, ask.years).unwrap();
    assert!(low.contains("will not talk again"), "{low}");
    assert!(staffing::renew(&mut world, &mut c, s.id, ask.wage * 2, ask.years).is_err());

    let other = world.club_staff(club).find(|x| x.role == StaffRole::Physio).unwrap().clone();
    let a = staffing::ask(&world, &c, &other);
    // Make room so the budget is not what decides it.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly += a.wage * 10;
    let ok = staffing::renew(&mut world, &mut c, other.id, a.wage, a.years).unwrap();
    assert!(ok.contains("signed until"), "{ok}");
    let after = world.staff.iter().find(|x| x.id == other.id).unwrap();
    assert_eq!(after.contract.as_ref().unwrap().wage_weekly, a.wage);
}

#[test]
fn staff_can_move_to_another_job_within_the_limits() {
    let (_, mut world, club) = setup(13, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let coach = world.club_staff(club).find(|s| s.role == StaffRole::Coach).unwrap().id;
    // Only one assistant manager is allowed and the club has one.
    if world.club_staff(club).any(|s| s.role == StaffRole::AssistantManager) {
        assert!(staffing::change_role(&mut world, &mut c, coach, StaffRole::AssistantManager).is_err());
    }
    assert!(staffing::change_role(&mut world, &mut c, coach, StaffRole::Manager).is_err());
    let have = world.club_staff(club).filter(|s| s.role == StaffRole::Analyst).count();
    if have < fsw_core::career::recruit::role_limit(StaffRole::Analyst) {
        staffing::change_role(&mut world, &mut c, coach, StaffRole::Analyst).unwrap();
        assert_eq!(world.staff.iter().find(|s| s.id == coach).unwrap().role, StaffRole::Analyst);
    }
    let p = staffing::profile(&world, &c, coach).unwrap();
    assert_eq!(p.fits.len(), StaffRole::ALL.len() - 1);
}

#[test]
fn without_auto_renew_staff_leave_when_contracts_end() {
    let (pack, mut world, club) = setup(17, 3);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    staffing::set_auto_renew(&mut c, false).unwrap();
    let end = fsw_core::date::Date::new(c.season.year + 1, 6, 30);
    // Two members of staff whose deals run out this season; one is renewed.
    let mut ids: Vec<Id> = world.club_staff(club).filter(|s| s.role == StaffRole::Coach).map(|s| s.id).take(2).collect();
    assert_eq!(ids.len(), 2);
    for s in world.staff.iter_mut().filter(|s| ids.contains(&s.id)) {
        s.contract.as_mut().unwrap().expires = end;
    }
    let keep = ids.pop().unwrap();
    let gone = ids[0];
    let s = world.staff.iter().find(|s| s.id == keep).unwrap().clone();
    let a = staffing::ask(&world, &c, &s);
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly += a.wage * 10;
    staffing::renew(&mut world, &mut c, keep, a.wage, a.years).unwrap();
    to_season_end(&mut world, &mut c, &pack);
    assert_eq!(world.staff.iter().find(|s| s.id == gone).unwrap().club_id, None);
    assert_eq!(world.staff.iter().find(|s| s.id == keep).unwrap().club_id, Some(club));
    assert!(c.inbox.iter().any(|m| m.subject == "Staff left"));
    assert!(c.inbox.iter().any(|m| m.subject == "Staff contracts ending"));
}

#[test]
fn with_auto_renew_nobody_leaves() {
    let (pack, mut world, club) = setup(19, 4);
    // Owner-manager, so the board cannot end the season early.
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    let before: Vec<Id> = world.club_staff(club).filter(|s| s.role != StaffRole::Manager).map(|s| s.id).collect();
    let end = fsw_core::date::Date::new(c.season.year + 1, 6, 30);
    for s in world.staff.iter_mut().filter(|s| before.contains(&s.id)) {
        s.contract.as_mut().unwrap().expires = end;
    }
    to_season_end(&mut world, &mut c, &pack);
    for id in before {
        assert_eq!(world.staff.iter().find(|s| s.id == id).unwrap().club_id, Some(club));
    }
}
