//! The career's long memory: a season leaves awards, records, accounts for
//! every club, coefficients and an injury and card log behind.

use fsw_core::career::{self, Seat, Stop};
use fsw_core::model::AwardKind;
use fsw_core::{generate, Pack};

#[test]
fn a_season_leaves_a_chronicle() {
    let pack = Pack::england();
    let mut world = generate(&pack, 31);
    let club = world.clubs.iter().find(|c| c.tier == 3).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    let year = c.season.year;
    let mut stops = 0;
    loop {
        stops += 1;
        assert!(stops < 500, "season never ended");
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => break,
            Stop::Sacked => panic!("owner cannot be sacked"),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    let ch = &c.chronicle;
    // Awards in every league that gives them.
    let leagues = world.competitions.iter().filter(|x| x.kind == fsw_core::model::CompetitionKind::League).count();
    let boots = ch.awards.iter().filter(|a| a.kind == AwardKind::GoldenBoot && a.year == year).count();
    assert_eq!(boots, leagues);
    assert_eq!(ch.awards.iter().filter(|a| a.kind == AwardKind::TeamOfSeason).count(), leagues * 11);
    // Record books and a year of accounts for every club.
    assert!(ch.records.get(&club).and_then(|r| r.biggest_win.as_ref().or(r.heaviest_defeat.as_ref())).is_some());
    assert!(world.clubs.iter().all(|x| ch.finances.get(&x.id).is_some_and(|f| f.len() == 1 && f[0].year == year)));
    // Injuries and cards: everything for the own club, only the serious
    // ones elsewhere.
    assert!(ch.discipline.iter().any(|d| d.club_id == club && !d.red));
    assert!(ch.discipline.iter().all(|d| d.club_id == club || d.red));
    assert!(ch.injuries.iter().all(|i| i.club_id == club || i.days >= 28));
    // Own squad attribute changes were tracked.
    assert!(!ch.attribute_snapshot.is_empty());
    // Fans' confidence moved off the starting value somewhere.
    assert!(world.clubs.iter().any(|x| x.record.supporters.culture.sentiment != 0));
    // Per-competition lines in the archive.
    assert!(c.player_history.values().flatten().filter(|s| s.year == year).all(|s| !s.by_competition.is_empty()));
    let total: u32 = c.player_history.values().flatten().filter(|s| s.year == year).map(|s| u32::from(s.apps)).sum();
    let split: u32 = c.player_history.values().flatten().filter(|s| s.year == year).flat_map(|s| &s.by_competition).map(|x| u32::from(x.apps)).sum();
    assert_eq!(total, split);
    // Profiles show the new facts.
    let winner = ch.awards.iter().find(|a| a.kind == AwardKind::GoldenBoot).unwrap().person.id;
    let profile = career::view::player_profile(&world, &c, winner).unwrap();
    assert!(profile.detail.background.iter().any(|f| f.group == "Honours"));
}
