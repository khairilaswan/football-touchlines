//! The new-game intro: the player's profile, active leagues, club choices
//! and My Profile.

use fsw_core::career::profile::{self, Background, Profile};
use fsw_core::career::{self, Seat};
use fsw_core::date::Date;
use fsw_core::model::CompetitionKind;
use fsw_core::{generate, Pack};

fn me() -> Profile {
    Profile {
        first_name: "Alex".into(),
        last_name: "Morgan".into(),
        birth_date: Date::parse("1985-04-02"),
        birth_city: "Leeds".into(),
        birth_country: "England".into(),
        background: Background::Coach,
        ..Profile::default()
    }
}

#[test]
fn leagues_clubs_and_profile() {
    let pack = Pack::standard();
    let mut world = generate(&pack, 7);

    // Leagues: every league listed, the home nation on by default.
    let leagues = profile::league_choices(&world);
    assert_eq!(leagues.len(), world.competitions.iter().filter(|c| c.kind == CompetitionKind::League).count());
    let home: Vec<_> = leagues.iter().filter(|l| l.default_on).map(|l| l.id).collect();
    assert!(!home.is_empty() && home.len() < leagues.len());

    // Clubs: only playable leagues, ranked expectations within each.
    let clubs = profile::club_choices(&world, &home);
    assert!(!clubs.is_empty());
    assert!(clubs.iter().all(|c| home.contains(&c.competition_id)));
    let top = clubs.iter().filter(|c| c.competition_id == clubs[0].competition_id).map(|c| c.expected_position).min();
    assert_eq!(top, Some(1));

    // A manager with a profile gets a contract and is named in conversation.
    let club = clubs[0].id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    assert!(me().validate(c.date).is_ok());
    let mut young = me();
    young.birth_date = Some(Date { year: c.date.year - 10, month: 1, day: 1 });
    assert!(young.validate(c.date).is_err());
    c.profile = me();
    c.active_leagues = home.clone();
    profile::start(&world, &mut c);
    assert!(c.profile.wage_weekly > 0 && c.profile.contract_until.is_some());
    assert!(fsw_core::talk::user_title(&world, &c).starts_with("Alex Morgan, the "));

    let view = profile::my_profile(&world, &c);
    assert_eq!(view.name, "Alex Morgan");
    assert_eq!(view.reputation, Background::Coach.reputation());
    assert!(!view.bonds.is_empty());
    assert!(view.owner_wealth.is_none());

    // Clubs abroad are outside the active set; the player's club never is.
    let abroad = world.clubs.iter().find(|x| !home.contains(&x.competition_id)).unwrap().id;
    assert!(!profile::is_active(&world, &c, abroad));
    assert!(profile::is_active(&world, &c, club));

    // A few weeks still run with lighter leagues abroad.
    for _ in 0..21 {
        career::advance_day(&mut world, &mut c, &pack);
    }
}
