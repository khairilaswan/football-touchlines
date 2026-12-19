//! The board: objectives, budget requests and job security for the owner,
//! manager and director seats.

use fsw_core::career::board::{self, Answer, BoardAction, BudgetKind, ObjectiveKind, RequestOutcome, Stage};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::{Id, StaffRole, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Id) {
    let pack = Pack::england();
    let world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    (pack, world, club)
}

const DIRECTOR: Seat = Seat { owner: false, manager: false, director: true, person: None };

/// Plays to the end of the season (or a sacking), calling `act` at every stop.
fn season(world: &mut World, c: &mut Career, pack: &Pack, mut act: impl FnMut(&mut World, &mut Career)) -> bool {
    for _ in 0..800 {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                act(world, c);
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Week { .. } => act(world, c),
            Stop::IntlMatchDay { .. } => {}
            Stop::SeasonEnd { .. } => return true,
            Stop::Sacked => return false,
        }
    }
    panic!("season never ended");
}

fn league_played(c: &Career) -> usize {
    c.season.fixtures.iter().filter(|f| f.kind == career::FixtureKind::League && f.result.is_some() && (f.home == c.club_id || f.away == c.club_id)).count()
}

fn confidence(c: &Career) -> f32 {
    c.clubs[&c.club_id].board_confidence
}

fn set_confidence(c: &mut Career, v: f32) {
    let id = c.club_id;
    c.clubs.get_mut(&id).unwrap().board_confidence = v;
}

#[test]
fn every_club_seat_gets_objectives() {
    for seat in [Seat::club(false, true), Seat::club(true, false), Seat::club(true, true), DIRECTOR] {
        let (_, mut world, club) = setup(51, 2);
        let c = career::new_career(&mut world, club, seat).unwrap();
        assert_eq!(c.board.year, c.season.year);
        let league = c.board.objectives.iter().filter(|o| matches!(o.kind, ObjectiveKind::League { .. })).count();
        assert_eq!(league, 1, "one league objective for {seat:?}");
        assert!(c.board.objectives.len() >= 2, "money or cup objectives too");
        assert!(c.inbox.iter().any(|m| m.subject == "Season objectives"));
        let v = board::view(&world, &c);
        assert_eq!(v.objectives.len(), c.board.objectives.len());
        assert_eq!(v.objectives_editable, seat.owner, "only owners edit objectives");
        let judged = if seat.owner && seat.manager {
            "none"
        } else if seat.manager || seat.director && !seat.owner {
            "you"
        } else {
            "manager"
        };
        assert_eq!(v.judged, judged, "{seat:?}");
    }
}

#[test]
fn a_manager_season_is_graded_and_the_next_one_has_new_objectives() {
    let (pack, mut world, club) = setup(52, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let year = c.season.year;
    // Keep the board happy so the season is not cut short.
    let finished = season(&mut world, &mut c, &pack, |_, c| {
        if confidence(c) < 90.0 {
            set_confidence(c, 90.0);
        }
    });
    assert!(finished, "the manager survived");
    assert!(c.inbox.iter().any(|m| m.subject == "Objectives review"), "objectives graded at the end");
    assert!(!c.board.last.is_empty() && c.board.last.iter().all(|(y, _, _)| *y == year));
    assert_eq!(c.board.year, year + 1, "new objectives for the new season");
    assert!(c.board.objectives.iter().all(|o| o.graded.is_none()));
    assert!(c.board.history.len() >= 40, "weekly confidence samples: {}", c.board.history.len());
}

#[test]
fn warning_then_ultimatum_then_a_decision() {
    let (pack, mut world, club) = setup(53, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let start = c.date;
    // Move into the season, past the honeymoon and eight league games.
    while c.date.days_until(start) > -50 || league_played(&c) < 8 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::Sacked => panic!("sacked early"),
            _ => {}
        }
        if confidence(&c) < 40.0 {
            set_confidence(&mut c, 40.0);
        }
    }
    let (warn, ult) = {
        let v = board::view(&world, &c);
        (v.warn_at, v.ultimatum_at)
    };
    set_confidence(&mut c, warn - 1.0);
    let stop = career::advance(&mut world, &mut c, &pack);
    if let Stop::MatchDay { .. } = stop {
        career::play_match(&mut world, &mut c, &pack, false).unwrap();
    }
    assert!(c.inbox.iter().any(|m| m.subject == "A warning from the board"), "a warning first");
    assert!(c.board.stage != Stage::Normal);

    set_confidence(&mut c, ult - 1.0);
    let mut decided = false;
    for _ in 0..60 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::Sacked => {
                decided = true;
                assert!(c.inbox.iter().any(|m| m.subject == "You have been dismissed"));
                break;
            }
            _ => {}
        }
        if c.inbox.iter().any(|m| m.subject == "Your job is under review") {
            // Keep confidence from dropping below the dismissal line, so the
            // ultimatum itself decides.
            if confidence(&c) < 12.0 {
                set_confidence(&mut c, 12.0);
            }
        }
        if c.inbox.iter().any(|m| m.subject == "Ultimatum met") {
            decided = true;
            assert_eq!(c.board.stage, Stage::Warned);
            break;
        }
    }
    assert!(c.inbox.iter().any(|m| m.subject == "Your job is under review"), "an ultimatum came");
    assert!(decided, "the ultimatum was decided");
}

#[test]
fn rock_bottom_confidence_ends_the_job() {
    let (pack, mut world, club) = setup(54, 2);
    let mut c = career::new_career(&mut world, club, DIRECTOR).unwrap();
    c.board.appointed = Some(Date::new(c.date.year - 1, 1, 1));
    set_confidence(&mut c, 1.0);
    let mut sacked = false;
    for _ in 0..200 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::Sacked => {
                sacked = true;
                break;
            }
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            _ => {}
        }
        set_confidence(&mut c, 1.0);
    }
    assert!(sacked && c.sacked);
    assert!(board::act(&mut world, &mut c, BoardAction::Request { kind: BudgetKind::Transfer, amount: 1, reason: String::new() }).is_err());
}

#[test]
fn owners_are_never_sacked() {
    let (pack, mut world, club) = setup(55, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    c.board.appointed = Some(Date::new(c.date.year - 1, 1, 1));
    let finished = season(&mut world, &mut c, &pack, |_, c| set_confidence(c, 2.0));
    assert!(finished && !c.sacked);
}

#[test]
fn the_board_answers_budget_requests() {
    let (_, mut world, club) = setup(56, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    set_confidence(&mut c, 80.0);
    let before = world.club(club).unwrap().finances.transfer_budget;
    let ask = 100_000;
    let reply = board::act(&mut world, &mut c, BoardAction::Request { kind: BudgetKind::Transfer, amount: ask, reason: "A striker".into() }).unwrap();
    let r = c.board.requests.last().unwrap().clone();
    assert!(!reply.is_empty());
    assert_eq!(world.club(club).unwrap().finances.transfer_budget, before + r.granted, "the grant lands in the budget");
    assert!(matches!(r.outcome, RequestOutcome::Approved | RequestOutcome::Partial | RequestOutcome::Declined));
    // One request of a kind a month.
    assert!(board::act(&mut world, &mut c, BoardAction::Request { kind: BudgetKind::Transfer, amount: ask, reason: String::new() }).is_err());

    // With no confidence, the board refuses.
    set_confidence(&mut c, 20.0);
    board::act(&mut world, &mut c, BoardAction::Request { kind: BudgetKind::Wage, amount: 5_000, reason: String::new() }).unwrap();
    assert_eq!(c.board.requests.last().unwrap().outcome, RequestOutcome::Declined);

    // Owners set budgets themselves.
    let (_, mut world, club) = setup(56, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    assert!(board::act(&mut world, &mut c, BoardAction::Request { kind: BudgetKind::Wage, amount: 5_000, reason: String::new() }).is_err());
}

#[test]
fn an_owner_answers_the_manager_and_can_replace_him() {
    let (pack, mut world, club) = setup(57, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    let mut answered = 0;
    let finished = season(&mut world, &mut c, &pack, |w, c| {
        let waiting: Vec<u32> = c.board.requests.iter().filter(|r| r.outcome == RequestOutcome::Pending).map(|r| r.id).collect();
        for id in waiting {
            let before = w.club(c.club_id).unwrap().finances.transfer_budget + w.club(c.club_id).unwrap().finances.wage_budget_weekly;
            board::act(w, c, BoardAction::Answer { id, answer: Answer::Approve }).unwrap();
            let after = w.club(c.club_id).unwrap().finances.transfer_budget + w.club(c.club_id).unwrap().finances.wage_budget_weekly;
            assert!(after > before, "approving raises a budget");
            answered += 1;
        }
    });
    assert!(finished);
    assert!(answered > 0, "the AI manager asked for money at least once");
    assert!(board::alerts(&c) == 0);

    // Owner changes a target early in the new season.
    let league = c.board.objectives.iter().find(|o| matches!(o.kind, ObjectiveKind::League { .. })).unwrap().id;
    board::act(&mut world, &mut c, BoardAction::SetTarget { id: league, target: 1 }).unwrap();
    assert!(matches!(c.board.objectives.iter().find(|o| o.id == league).unwrap().kind, ObjectiveKind::League { target: 1, .. }));

    let old = world.club_staff(club).find(|s| s.role == StaffRole::Manager).unwrap().id;
    board::act(&mut world, &mut c, BoardAction::SackManager).unwrap();
    let new = world.club_staff(club).find(|s| s.role == StaffRole::Manager).unwrap().id;
    assert_ne!(old, new);
    assert_eq!(c.board.appointed, Some(c.date));
}

#[test]
fn a_director_can_sack_the_manager_but_a_manager_cannot() {
    let (_, mut world, club) = setup(58, 2);
    let mut c = career::new_career(&mut world, club, DIRECTOR).unwrap();
    assert!(board::view(&world, &c).can_sack);
    board::act(&mut world, &mut c, BoardAction::SackManager).unwrap();
    assert!(world.club_staff(club).any(|s| s.role == StaffRole::Manager));

    let (_, mut world, club) = setup(58, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    assert!(!board::view(&world, &c).can_sack);
    assert!(board::act(&mut world, &mut c, BoardAction::SackManager).is_err());
}
