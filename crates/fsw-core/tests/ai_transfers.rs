//! Transfers between AI clubs take days, so true rumours can come true.

use fsw_core::career::market::{DealKind, Stage};
use fsw_core::career::news::RumourStatus;
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::World;
use fsw_core::{generate, Pack};

/// Plays to the spring, after both windows and before old deals are cleared.
fn season(world: &mut World, c: &mut Career, pack: &Pack) {
    let stop = fsw_core::date::Date::new(c.date.year + 1, 4, 1);
    for _ in 0..800 {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
        if c.date >= stop {
            break;
        }
    }
}

#[test]
fn ai_talks_take_days_and_rumours_come_true() {
    let pack = Pack::england();
    let mut world = generate(&pack, 44);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    season(&mut world, &mut c, &pack);

    let ai = |d: &&fsw_core::career::market::Deal| d.to != club && d.from != Some(club) && matches!(d.kind, DealKind::Permanent | DealKind::Loan);
    let done: Vec<_> = c.market.deals.iter().filter(ai).filter(|d| d.stage == Stage::Done).collect();
    assert!(done.len() > 20, "only {} AI moves", done.len());
    let slow = done.iter().filter(|d| d.created.days_until(d.updated) >= 2).count();
    assert!(slow * 2 > done.len(), "most AI moves should take days: {slow} of {}", done.len());
    // Nothing is left mid-talks once the window has shut.
    assert!(c.market.deals.iter().filter(ai).all(|d| !d.open() || d.ai_next.is_none() || d.kind == DealKind::PreContract));

    let rumours: Vec<_> = c.news.items.iter().filter_map(|i| i.rumour.as_ref()).collect();
    let came_true = rumours.iter().filter(|r| r.true_story && r.status == RumourStatus::Confirmed).count();
    assert!(came_true > 0, "no true rumour came true out of {}", rumours.iter().filter(|r| r.true_story).count());
    for r in rumours.iter().filter(|r| r.status == RumourStatus::Confirmed) {
        assert!(c.market.news.iter().any(|n| n.player_id == r.player_id && n.to == Some(r.to)), "confirmed without a move");
    }
}
