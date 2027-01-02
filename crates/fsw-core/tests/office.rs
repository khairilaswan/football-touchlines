//! Sponsorship, the news desk and the calendar over a full season.

use fsw_core::career::commercial::{self, CommercialAction, Slot};
use fsw_core::career::news::{self, Category, RumourStatus};
use fsw_core::career::{self, schedule, Career, FixtureKind, Seat, Stop};
use fsw_core::model::{Id, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Id) {
    let pack = Pack::england();
    let world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    (pack, world, club)
}

/// Plays to the end of the season, calling `act` at every stop.
fn season(world: &mut World, c: &mut Career, pack: &Pack, mut act: impl FnMut(&mut World, &mut Career)) {
    let year = c.season.year;
    for _ in 0..800 {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                act(world, c);
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Week { .. } => act(world, c),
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
fn deals_in_place_earn_what_the_old_formula_did() {
    let (pack, mut world, club) = setup(41, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    commercial::setup(&world, &mut c, &pack);
    assert_eq!(c.commercial.deals.len(), Slot::ALL.len(), "every slot starts with a sponsor");
    assert_eq!(c.commercial.staff.len(), 3);
    let w = commercial::week(&world, &c);
    let old = commercial::base_weekly(&world, club);
    let new = w.shop + w.sponsorship;
    let ratio = new as f64 / old as f64;
    assert!((0.88..=1.12).contains(&ratio), "weekly commercial money {new} against {old} before");
    // Every sponsor is invented and no name repeats.
    let mut names: Vec<&str> = c.commercial.sponsors.iter().map(|s| s.name.as_str()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), c.commercial.sponsors.len());
}

#[test]
fn owner_runs_the_commercial_side_for_a_season() {
    let (pack, mut world, club) = setup(42, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    commercial::setup(&world, &mut c, &pack);
    let mut accepted = 0;
    let mut countered = 0;
    let mut hired = false;
    season(&mut world, &mut c, &pack, |w, c| {
        // Sack the marketing manager once and hire the best candidate.
        if !hired && c.date.month == 10 {
            let id = c.commercial.staff.iter().find(|s| s.role == commercial::CommercialRole::MarketingManager).unwrap().id;
            commercial::act(w, c, CommercialAction::Dismiss { staff_id: id }).unwrap();
            let best =
                c.commercial.candidates.iter().filter(|s| s.role == commercial::CommercialRole::MarketingManager).max_by_key(|s| s.marketing).unwrap().id;
            commercial::act(w, c, CommercialAction::Hire { candidate_id: best }).unwrap();
            hired = true;
        }
        let offers: Vec<u32> = c.commercial.offers.iter().map(|o| o.id).collect();
        for id in offers {
            if countered == 0 {
                commercial::act(w, c, CommercialAction::Counter { offer_id: id, percent: 10 }).unwrap();
                countered += 1;
                // A second request is refused.
                if c.commercial.offers.iter().any(|o| o.id == id) {
                    assert!(commercial::act(w, c, CommercialAction::Counter { offer_id: id, percent: 10 }).is_err());
                }
                continue;
            }
            if c.commercial.offers.iter().any(|o| o.id == id) && commercial::act(w, c, CommercialAction::Accept { offer_id: id }).is_ok() {
                accepted += 1;
            }
        }
    });
    assert!(hired);
    assert!(accepted >= 1, "no sponsor offers were accepted all season");
    let ledger = &c.history.last().unwrap().ledger;
    assert!(ledger.sponsorship > 0, "sponsorship money reached the books");
    assert!(ledger.commercial > 0, "shop money reached the books");
    // Slots never hold two deals at the same time.
    for slot in Slot::ALL {
        let mut deals: Vec<_> = c.commercial.deals.iter().filter(|d| d.slot == slot).collect();
        deals.sort_by_key(|d| d.starts);
        for pair in deals.windows(2) {
            assert!(pair[0].ends < pair[1].starts, "{slot:?} deals overlap");
        }
    }
}

#[test]
fn the_board_signs_sponsors_for_a_manager() {
    let (pack, mut world, club) = setup(49, 3);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    // This test is about sponsors, not results: keep the board patient so a
    // bad run of form cannot end the season early. (It used to hunt for a
    // seed where an untouched manager lasted the season, and every match
    // engine change moved that seed.)
    season(&mut world, &mut c, &pack, |_, c| {
        if let Some(cs) = c.clubs.get_mut(&club) {
            cs.board_confidence = cs.board_confidence.max(60.0);
        }
    });
    assert!(commercial::act(&mut world, &mut c, CommercialAction::Reject { offer_id: 1 }).is_err(), "only the owner decides");
    // Deals that ended in the first season were replaced.
    let today = c.date;
    let covered = Slot::ALL.iter().filter(|s| c.commercial.current(**s, today).is_some()).count();
    assert!(covered >= 4, "only {covered} slots have a sponsor after a season");
    assert!(c.commercial.staff.len() == 3, "the board keeps the department staffed");
}

#[test]
fn the_news_desk_covers_a_season() {
    let (pack, mut world, club) = setup(44, 2);
    // An owner-manager cannot be sacked, so the whole season is reported.
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    let mut league_days = Vec::new();
    season(&mut world, &mut c, &pack, |_, c| {
        let ours = c.season.fixtures.iter().filter(|f| f.kind == FixtureKind::League && (f.home == club || f.away == club));
        league_days = ours.map(|f| f.date).collect();
    });
    let items = &c.news.items;
    let count = |cat: Category| items.iter().filter(|i| i.category == cat).count();
    let ours = items.iter().filter(|i| i.category == Category::Match && i.clubs.contains(&club)).count();
    // The desk keeps its last stories only, and a busy season has more than that.
    let oldest = items[0].date;
    let league_games = league_days.iter().filter(|d| **d > oldest).count();
    assert!(league_games >= 36, "stories go back only to {oldest:?}");
    assert!(ours >= league_games, "only {ours} reports of our {league_games}+ matches");
    for cat in [Category::Transfer, Category::Rumour, Category::Competition, Category::Award] {
        assert!(count(cat) > 0, "no {cat:?} stories");
    }
    let rumours: Vec<_> = items.iter().filter_map(|i| i.rumour.as_ref()).collect();
    assert!(rumours.iter().any(|r| r.true_story) && rumours.iter().any(|r| !r.true_story), "true and false rumours");
    assert!(rumours.iter().any(|r| r.status != RumourStatus::Open), "rumours get settled");
    // A confirmed rumour means the player really joined that club.
    for r in rumours.iter().filter(|r| r.status == RumourStatus::Confirmed) {
        assert!(c.market.news.iter().any(|n| n.player_id == r.player_id && n.to == Some(r.to)), "confirmed without a move");
    }
    let feed = news::feed(&world, &c);
    assert!(feed.items.len() <= 500);
    assert!(feed.items.windows(2).all(|w| w[0].id > w[1].id), "newest first");
    news::mark_read(&mut c, None);
    assert_eq!(news::unread_ours(&c), 0);
}

#[test]
fn calendar_lists_the_season() {
    let (pack, mut world, club) = setup(45, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    commercial::setup(&world, &mut c, &pack);
    let year = c.season.year;
    let mut fixtures = 0;
    for (y, m) in (7..=12).map(|m| (year, m)).chain((1..=6).map(|m| (year + 1, m))) {
        let v = schedule::month(&world, &c, y, m);
        fixtures += v.days.iter().filter(|d| d.date.month == m).flat_map(|d| &d.events).filter(|e| e.kind == schedule::EventKind::Match).count();
    }
    let ours = c.season.fixtures.iter().filter(|f| f.home == club || f.away == club).count();
    assert_eq!(fixtures, ours, "every fixture on its day, once");
    let v = schedule::month(&world, &c, year, 8);
    assert!(v.days.iter().flat_map(|d| &d.events).any(|e| e.title == "Deadline day"));
    assert!(!v.agenda.is_empty());
    let today = c.date;
    assert!(schedule::add_reminder(&mut c, today.add_days(-1), "late", false).is_err());
    let id = schedule::add_reminder(&mut c, today.add_days(3), "Call the bank", false).unwrap();
    assert!(schedule::month(&world, &c, c.date.year, c.date.month).reminders.iter().any(|r| r.id == id));
    schedule::remove_reminder(&mut c, id);
    assert!(c.diary.reminders.is_empty());
}
