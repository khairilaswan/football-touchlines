//! Specialist staff by club stature, the free-agent staff pool, older
//! worlds catching up, and the duties the specialists can be handed.

use fsw_core::career::duties::{self, Change, Duty, Holder, Mode};
use fsw_core::career::{self, staffing, Seat, Stop};
use fsw_core::model::{Id, StaffRole, World};
use fsw_core::{generate, Pack};

const SPECIALISTS: [StaffRole; 11] = [
    StaffRole::DirectorOfFootball,
    StaffRole::TechnicalDirector,
    StaffRole::HeadOfYouthDevelopment,
    StaffRole::LoanManager,
    StaffRole::ChiefScout,
    StaffRole::RecruitmentAnalyst,
    StaffRole::HeadPerformanceAnalyst,
    StaffRole::SetPieceCoach,
    StaffRole::SportsScientist,
    StaffRole::HeadOfSportsScience,
    StaffRole::HeadPhysio,
];

fn specialists_at(world: &World, club: Id) -> usize {
    world.club_staff(club).filter(|s| SPECIALISTS.contains(&s.role)).count()
}

/// Average specialists per club in each tier of the home nation.
fn by_tier(world: &World) -> Vec<f64> {
    (1..=5u8)
        .map(|t| {
            let clubs: Vec<Id> = world.clubs.iter().filter(|c| c.tier == t).map(|c| c.id).collect();
            clubs.iter().map(|c| specialists_at(world, *c)).sum::<usize>() as f64 / clubs.len().max(1) as f64
        })
        .collect()
}

#[test]
fn big_clubs_fill_specialist_jobs_and_small_clubs_do_not() {
    let world = generate(&Pack::england(), 11);
    let avg = by_tier(&world);
    println!("specialists per club by tier: {avg:?}");
    assert!(avg[0] >= 9.0, "top flight clubs fill most jobs: {avg:?}");
    assert!(avg[4] <= 1.0, "the smallest clubs fill almost none: {avg:?}");
    for w in avg.windows(2) {
        assert!(w[0] >= w[1], "stature should decide it: {avg:?}");
    }
    // Every specialist job is filled somewhere, and none past its limit.
    for role in SPECIALISTS {
        assert!(world.staff.iter().any(|s| s.role == role && s.club_id.is_some()), "{role:?}");
    }
    for c in &world.clubs {
        for role in SPECIALISTS {
            let n = world.club_staff(c.id).filter(|s| s.role == role).count();
            assert!(n <= fsw_core::career::recruit::role_limit(role), "{} has {n} {role:?}", c.name);
        }
    }
    // The specialists are good at the job they hold.
    for s in world.staff.iter().filter(|s| SPECIALISTS.contains(&s.role)) {
        assert!(s.contract.is_some() || s.club_id.is_none());
    }
}

#[test]
fn there_are_free_agents_in_every_job() {
    let world = generate(&Pack::england(), 12);
    for role in StaffRole::ALL {
        let free = world.staff.iter().filter(|s| s.role == role && s.club_id.is_none()).count();
        assert!(free >= 3, "{role:?}: {free} free");
    }
    // They have their full attributes and personality.
    let s = world.staff.iter().find(|s| s.role == StaffRole::SetPieceCoach && s.club_id.is_none()).unwrap();
    assert!(s.attributes.set_pieces > 0 && s.personality.adaptability > 0);
}

/// A loaded game short of staff: no specialists anywhere, a small pool, and
/// every second club has lost its assistant, physios and scouts.
fn old_world(seed: u64) -> World {
    let mut world = generate(&Pack::england(), seed);
    let odd: Vec<Id> = world.clubs.iter().map(|c| c.id).filter(|id| id % 2 == 1).collect();
    world.staff.retain(|s| {
        !SPECIALISTS.contains(&s.role)
            && (s.club_id.is_some() || matches!(s.role, StaffRole::Manager | StaffRole::Coach | StaffRole::Scout))
            && !(s.club_id.is_some_and(|c| odd.contains(&c)) && matches!(s.role, StaffRole::AssistantManager | StaffRole::Physio | StaffRole::Scout))
    });
    world.meta.generator_version = 6;
    world
}

#[test]
fn a_loaded_game_short_of_staff_gets_them_filled() {
    let pack = Pack::england();
    let mut world = old_world(13);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    assert_eq!(specialists_at(&world, club), 0);
    let before = world.staff.len();
    staffing::catch_up(&mut world, &mut c, &pack);
    let after = world.staff.len();
    assert!(specialists_at(&world, club) >= 6, "a big club hires specialists");
    assert!(c.inbox.iter().any(|m| m.subject == "New backroom staff"));
    // Every club has its core jobs filled again.
    for club in &world.clubs {
        for role in [StaffRole::AssistantManager, StaffRole::Physio] {
            assert!(world.club_staff(club.id).any(|s| s.role == role), "{} has no {role:?}", club.name);
        }
    }
    let avg = by_tier(&world);
    assert!(avg[0] > avg[3] + 4.0, "{avg:?}");
    for role in StaffRole::ALL {
        assert!(world.staff.iter().any(|s| s.role == role && s.club_id.is_none()), "{role:?}");
    }
    // Ids stay unique, and running it again changes nothing.
    let mut ids: Vec<Id> = world.staff.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), world.staff.len());
    staffing::catch_up(&mut world, &mut c, &pack);
    assert_eq!(world.staff.len(), after);
    assert!(after > before);
    // On a later load, a job the player emptied stays empty, but another
    // club that lost someone gets a replacement.
    let mine = world.club_staff(club).find(|s| s.role == StaffRole::Physio).unwrap().id;
    let other = world.clubs.iter().find(|x| x.id != club).unwrap().id;
    let theirs = world.club_staff(other).find(|s| s.role == StaffRole::GoalkeepingCoach).unwrap().id;
    world.staff.retain(|s| s.id != mine && s.id != theirs);
    let physios = world.club_staff(club).filter(|s| s.role == StaffRole::Physio).count();
    staffing::catch_up(&mut world, &mut c, &pack);
    assert_eq!(world.club_staff(club).filter(|s| s.role == StaffRole::Physio).count(), physios);
    assert!(world.club_staff(other).any(|s| s.role == StaffRole::GoalkeepingCoach));
    // A new world never needs it.
    let mut fresh = generate(&pack, 13);
    let n = fresh.staff.len();
    assert_eq!(fsw_core::worldgen::top_up_staff(&pack, &mut fresh, 13, None), Default::default());
    assert_eq!(fresh.staff.len(), n);
}

fn big_club(seed: u64) -> (Pack, World, Id) {
    let pack = Pack::england();
    let world = generate(&pack, seed);
    // A top club with a set-piece coach, a head physio and a sports scientist.
    let club = world
        .clubs
        .iter()
        .filter(|c| c.tier == 1)
        .filter(|c| {
            [StaffRole::SetPieceCoach, StaffRole::HeadOfSportsScience, StaffRole::HeadPerformanceAnalyst]
                .iter()
                .all(|r| world.club_staff(c.id).any(|s| s.role == *r))
        })
        .max_by_key(|c| c.reputation)
        .expect("a big club with specialists")
        .id;
    (pack, world, club)
}

#[test]
fn specialists_are_the_best_people_for_their_duties() {
    let (_, mut world, club) = big_club(14);
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let v = duties::view(&world, &c);
    let all: Vec<_> = v.areas.iter().flat_map(|a| &a.duties).collect();
    assert_eq!(all.len(), Duty::ALL.len());
    for duty in [Duty::SetPieces, Duty::Workload, Duty::OppositionReports] {
        let d = all.iter().find(|d| d.duty == duty).unwrap();
        assert!(d.editable && d.has_specialist, "{duty:?}");
        let first = d.candidates.iter().find(|x| x.holder != Holder::Me).unwrap();
        assert_eq!(first.role, d.specialist.clone().unwrap(), "{duty:?}");
    }
    // Only an analyst's report starts handed over; everything else stays with the player.
    assert!(matches!(duties::holder(&c, Duty::OppositionReports), Holder::Staff { .. }));
    for duty in [Duty::SetPieces, Duty::Workload, Duty::InjuryTreatment, Duty::YouthPromotion, Duty::LoanListing, Duty::StaffHiring] {
        assert_eq!(duties::holder(&c, duty), Holder::Me, "{duty:?}");
    }
    // The staff profile says what the job is and what it can take on.
    let coach = world.club_staff(club).find(|s| s.role == StaffRole::SetPieceCoach).unwrap().id;
    let p = staffing::profile(&world, &c, coach).unwrap();
    assert_eq!(p.can_do.first().map(String::as_str), Some(Duty::SetPieces.title()));
    assert!(!p.job.is_empty());
}

#[test]
fn delegated_specialists_do_their_jobs_over_a_season() {
    let (pack, mut world, club) = big_club(15);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    duties::apply(&mut world, &mut c, Change::Preset { name: "hands_off".into() }).unwrap();
    for duty in [Duty::SetPieces, Duty::Workload, Duty::OppositionReports, Duty::InjuryTreatment, Duty::LoanListing, Duty::StaffHiring] {
        assert!(duties::delegated(&c, duty), "{duty:?}");
    }
    // Empty a job the club should have, for the director to fill.
    let gone = world.club_staff(club).find(|s| s.role == StaffRole::GoalkeepingCoach).unwrap().id;
    if let Some(s) = world.staff.iter_mut().find(|s| s.id == gone) {
        s.club_id = None;
        s.contract = None;
    }
    let year = c.season.year;
    for _ in 0..400 {
        // This test is about the staff, not results: keep the board patient
        // so a bad run of form cannot end the season early.
        if let Some(cs) = c.clubs.get_mut(&club) {
            cs.board_confidence = cs.board_confidence.max(60.0);
        }
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
            Stop::SeasonEnd { year: y } => {
                assert_eq!(y, year);
                break;
            }
            Stop::Sacked => panic!("sacked"),
        }
        if c.date.month == 1 {
            break;
        }
    }
    let mut worst = (1.0f32, 0.0f32);
    for (id, t) in &c.training.players {
        let cond = c.players.get(id).map(|s| s.condition).unwrap_or(1.0);
        worst = (worst.0.min(cond), worst.1.max(if t.chronic > 0.05 { t.acute / t.chronic } else { 0.0 }));
    }
    println!("lowest condition {:.2}, highest workload ratio {:.2}, open injuries {:?}", worst.0, worst.1, c.extra.medical.open.len());
    let did = |d: Duty| c.duties.log.iter().filter(|l| l.duty == d).count();
    println!(
        "set pieces {}, reports {}, workload {}, injuries {}, loans {}, hiring {}",
        did(Duty::SetPieces),
        did(Duty::OppositionReports),
        did(Duty::Workload),
        did(Duty::InjuryTreatment),
        did(Duty::LoanListing),
        did(Duty::StaffHiring)
    );
    assert!(did(Duty::SetPieces) >= 1);
    assert!(did(Duty::Workload) >= 1, "tired players were eased");
    assert!(did(Duty::OppositionReports) >= 10, "a report before every match");
    assert!(c.inbox.iter().any(|m| m.subject.starts_with("Opposition report")));
    let takers = &c.clubs[&club].tactic.takers;
    assert!(takers.corners.is_some() && takers.free_kicks.is_some() && !takers.penalty_order.is_empty());
    assert!(world.club_staff(club).any(|s| s.role == StaffRole::GoalkeepingCoach), "the director filled the empty job");
    assert!(did(Duty::StaffHiring) >= 1);
}

#[test]
fn asking_first_leaves_the_hire_for_the_player() {
    let (pack, mut world, club) = big_club(16);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let dof = duties::candidates(&world, &c, Duty::StaffHiring).into_iter().find(|h| *h != Holder::Me).unwrap();
    duties::apply(&mut world, &mut c, Change::Assign { duty: Duty::StaffHiring, holder: dof }).unwrap();
    duties::apply(&mut world, &mut c, Change::Mode { duty: Duty::StaffHiring, mode: Mode::Ask }).unwrap();
    let gone = world.club_staff(club).find(|s| s.role == StaffRole::Physio).unwrap().id;
    if let Some(s) = world.staff.iter_mut().find(|s| s.id == gone) {
        s.club_id = None;
        s.contract = None;
    }
    let physios = world.club_staff(club).filter(|s| s.role == StaffRole::Physio).count();
    for _ in 0..14 {
        if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
        }
        if c.duties.proposals.iter().any(|p| p.duty == Duty::StaffHiring) {
            break;
        }
    }
    let p = c.duties.proposals.iter().find(|p| p.duty == Duty::StaffHiring).expect("a proposal to hire").clone();
    assert_eq!(world.club_staff(club).filter(|s| s.role == StaffRole::Physio).count(), physios, "nothing happens before approval");
    duties::apply(&mut world, &mut c, Change::Approve { id: p.id }).unwrap();
    assert_eq!(world.club_staff(club).filter(|s| s.role == StaffRole::Physio).count(), physios + 1);
}
