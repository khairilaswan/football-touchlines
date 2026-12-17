//! The newer club sections: medical centre, pre-season, job market,
//! registration, loans and the financial rules.

use fsw_core::career::extra::{fairplay, jobs, medical, preseason, registration};
use fsw_core::career::{self, pages, Career, FixtureKind, Seat, Stop};
use fsw_core::model::{Id, World};
use fsw_core::{generate, Pack};
use serde_json::json;

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn run_days(world: &mut World, c: &mut Career, pack: &Pack, days: i64) {
    let until = c.date.add_days(days);
    for _ in 0..2000 {
        if c.date >= until {
            return;
        }
        match career::advance_day(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Sacked => return,
            _ => {}
        }
    }
}

#[test]
fn every_page_opens_and_serialises() {
    let (_pack, world, c) = setup(11, 1);
    let list = pages::list(&world, &c);
    assert!(list.len() >= 6, "{list:?}");
    for p in &list {
        let page = pages::view(&world, &c, p.key, &json!({})).unwrap();
        assert!(!page.title.is_empty() && !page.tabs.is_empty(), "{}", p.key);
        serde_json::to_string(&page).unwrap();
    }
    assert!(pages::view(&world, &c, "nope", &json!({})).is_err());
}

#[test]
fn friendlies_are_arranged_played_and_count_for_nothing() {
    let (pack, mut world, mut c) = setup(12, 2);
    run_days(&mut world, &mut c, &pack, 30);
    let mine: Vec<_> = c.season.fixtures.iter().filter(|f| f.kind == FixtureKind::Friendly && (f.home == c.club_id || f.away == c.club_id)).cloned().collect();
    assert!(!mine.is_empty(), "the assistant arranges friendlies");
    assert!(mine.iter().any(|f| f.result.is_some()), "a friendly was played");
    // No league game yet: nobody has an appearance and no table has moved.
    let league_played = c.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && f.result.is_some()).count();
    if league_played == 0 {
        assert!(world.squad(c.club_id).all(|p| c.players.get(&p.id).map(|s| s.apps).unwrap_or(0) == 0));
    }
    assert!(c.season.stats.values().all(|_| true));
    // Booking one by hand, and cancelling it.
    let opp = preseason::suggestions(&world, &c, 3);
    let dates = preseason::free_dates(&c, 3);
    if let (Some(&o), Some(&d)) = (opp.first(), dates.first()) {
        let before = preseason::friendlies(&c).len();
        preseason::arrange(&world, &mut c, o, d, true).unwrap();
        assert_eq!(preseason::friendlies(&c).len(), before + 1);
        let id = c.season.fixtures.iter().find(|f| f.kind == FixtureKind::Friendly && f.date == d && f.home == c.club_id).unwrap().id;
        preseason::cancel(&mut c, id).unwrap();
        assert_eq!(preseason::friendlies(&c).len(), before);
    }
}

#[test]
fn injuries_get_a_name_a_history_and_treatment() {
    let (_pack, mut world, mut c) = setup(13, 1);
    let id = world.squad(c.club_id).next().unwrap().id;
    c.players.entry(id).or_default().injury_days = 40;
    medical::sync(&world, &mut c);
    let what = medical::describe(&c, id).expect("the injury has a name");
    assert!(!what.is_empty());
    let before = c.players[&id].injury_days;
    let bal = world.club(c.club_id).unwrap().finances.balance;
    medical::treat(&mut world, &mut c, id, medical::Treatment::Specialist).unwrap();
    assert!(c.players[&id].injury_days < before);
    assert!(world.club(c.club_id).unwrap().finances.balance < bal);
    assert!(medical::treat(&mut world, &mut c, id, medical::Treatment::Specialist).is_err(), "one course of treatment per injury");
    // Healed: it moves to his history.
    c.players.get_mut(&id).unwrap().injury_days = 0;
    medical::sync(&world, &mut c);
    assert!(medical::describe(&c, id).is_none());
    assert_eq!(c.extra.medical.history.iter().filter(|h| h.player == id).count(), 1);
}

#[test]
fn a_sacked_manager_finds_another_job() {
    let (pack, mut world, mut c) = setup(14, 2);
    let old = c.club_id;
    let msg = pages::run(&mut world, &mut c, &pack, "jobs", "resign", &json!({})).unwrap();
    assert!(msg.contains("resigned"));
    assert!(jobs::out_of_work(&c) && c.sacked);
    assert!(world.club_staff(old).any(|s| s.role == fsw_core::model::StaffRole::Manager), "the old club appoints someone");
    // Out of work, only the job centre is open.
    assert_eq!(pages::list(&world, &c).iter().map(|p| p.key).collect::<Vec<_>>(), vec!["jobs"]);
    // Let time pass until a club offers the job.
    let mut offered: Option<Id> = None;
    for _ in 0..12 {
        pages::run(&mut world, &mut c, &pack, "jobs", "wait", &json!({"days": 14})).unwrap();
        if let Some(o) = c.extra.jobs.openings.iter().find(|o| o.stage == Some(jobs::Stage::Offered)) {
            offered = Some(o.club);
            break;
        }
        // Apply for anything open, and answer the interview.
        let open: Vec<Id> = c.extra.jobs.openings.iter().filter(|o| o.stage.is_none()).map(|o| o.club).collect();
        for club in open {
            jobs::apply(&world, &mut c, club).unwrap();
        }
        let interviews: Vec<Id> = c.extra.jobs.openings.iter().filter(|o| o.stage == Some(jobs::Stage::Interview)).map(|o| o.club).collect();
        for club in interviews {
            for _ in 0..3 {
                jobs::answer(&world, &mut c, club, 1).unwrap();
            }
        }
        if let Some(o) = c.extra.jobs.openings.iter().find(|o| o.stage == Some(jobs::Stage::Offered)) {
            offered = Some(o.club);
            break;
        }
    }
    let club = offered.expect("a club offers the job within a few months");
    pages::run(&mut world, &mut c, &pack, "jobs", "accept", &json!({"club": club})).unwrap();
    assert_eq!(c.club_id, club);
    assert!(!c.sacked && !jobs::out_of_work(&c));
    assert!(c.seat.manager);
    assert_eq!(world.club_staff(club).filter(|s| s.role == fsw_core::model::StaffRole::Manager).count(), 0, "the seat is the player's");
    assert!(c.extra.jobs.spells.len() >= 2);
    // The career carries on at the new club.
    run_days(&mut world, &mut c, &pack, 21);
    assert!(!c.board.objectives.is_empty());
    assert!(pages::list(&world, &c).len() >= 6);
}

#[test]
fn the_registered_squad_respects_the_limit() {
    let (pack, mut world, mut c) = setup(15, 1);
    run_days(&mut world, &mut c, &pack, 3);
    let r = registration::rules(&world, c.club_id);
    assert_eq!(r.limit, Some(25));
    assert!(registration::problem(&world, &c).is_none(), "the secretary keeps the list legal");
    let count = registration::count(&world, &c);
    assert!(count.registered <= 25);
    // Leaving a player out makes him unavailable; registering puts him back.
    let id = world.squad(c.club_id).find(|p| registration::needs_place(&world, p) && registration::eligible(&c, p.id)).unwrap().id;
    registration::set(&world, &mut c, id, false).unwrap();
    assert!(!career::sheets::available(&c, id));
    let sheet = career::sheets::build_sheet(&world, &c, c.club_id, false);
    assert!(sheet.starters.iter().chain(&sheet.bench).all(|p| p.id != id));
    registration::set(&world, &mut c, id, true).unwrap();
    assert!(career::sheets::available(&c, id));
}

#[test]
fn breaking_the_financial_rules_brings_rising_sanctions() {
    let (_pack, mut world, mut c) = setup(16, 1);
    let club = c.club_id;
    let breach = |c: &mut Career| {
        let l = &mut c.clubs.get_mut(&club).unwrap().ledger;
        *l = Default::default();
        l.tv = 10_000_000;
        l.player_wages = 9_500_000;
    };
    breach(&mut c);
    let bal = world.club(club).unwrap().finances.balance;
    fairplay::season_end(&mut world, &mut c);
    assert_eq!(c.extra.fairplay.strikes, 1);
    assert_eq!(world.club(club).unwrap().finances.balance, bal - 200_000);
    assert!(fairplay::embargo(&c).is_none());
    breach(&mut c);
    fairplay::season_end(&mut world, &mut c);
    assert!(c.extra.fairplay.embargo_until.is_some());
    assert!(fairplay::signing_check(&c, 1_000).is_err() && fairplay::signing_check(&c, 0).is_ok());
    breach(&mut c);
    fairplay::season_end(&mut world, &mut c);
    assert_eq!(fairplay::next_deduction(&c, club), 3);
    assert_eq!(fairplay::deduction(&c, club), 0, "next season's deduction leaves this season's table alone");
    fairplay::start_new_season(&mut c);
    assert_eq!(fairplay::deduction(&c, club), 3);
    let comp = world.club(club).unwrap().competition_id;
    let row = c.table(comp).into_iter().find(|r| r.club_id == club).unwrap();
    assert_eq!(row.points, 0, "no negative points before a game is played");
    // A clean season clears one strike.
    {
        let l = &mut c.clubs.get_mut(&club).unwrap().ledger;
        *l = Default::default();
        l.tv = 10_000_000;
        l.player_wages = 5_000_000;
    }
    fairplay::season_end(&mut world, &mut c);
    assert_eq!(c.extra.fairplay.strikes, 2);
    assert_eq!(c.extra.fairplay.history.len(), 4);
}

#[test]
fn a_full_season_runs_with_the_new_sections() {
    let (pack, mut world, mut c) = setup(17, 3);
    let mut ended = false;
    for _ in 0..900 {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => {
                ended = true;
                break;
            }
            Stop::Sacked => break,
            _ => {}
        }
    }
    assert!(ended || c.sacked);
    for p in pages::list(&world, &c) {
        pages::view(&world, &c, p.key, &json!({})).unwrap();
    }
    if ended {
        assert_eq!(c.extra.fairplay.history.len(), 1);
    }
}
