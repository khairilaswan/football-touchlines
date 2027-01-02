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

/// The appearance editor: every choice is kept, and careers from before it still load.
#[test]
fn the_whole_look_is_saved() {
    use fsw_core::career::profile::Look;
    use fsw_core::model::{Build, FacialHair, Frames, Outfit, TopKind, TrouserKind};

    let old: Look = serde_json::from_str(r#"{"skin_tone":3,"hair_style":"Quiff","hair_colour":"Black","face_seed":9}"#).unwrap();
    assert_eq!((old.height_cm, old.build, old.dna.facial_hair), (0, None, None));
    let usual = old.appearance().expect("a look");
    assert_eq!((usual.height_cm, usual.build, usual.skin_tone), (180, Build::Athletic, 3));
    assert!(Look::default().appearance().is_none(), "nobody was asked yet");

    let pack = Pack::standard();
    let mut world = generate(&pack, 7);
    let club = world.clubs[0].id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let mut look = Look { height_cm: 191, build: Some(Build::Powerful), ..old };
    look.dna.facial_hair = Some(FacialHair::VanDyke);
    look.dna.detail.lines.nose_width = 80;
    look.dna.style.frames = Some(Frames::Aviator);
    look.dna.style.outfit = Some(Outfit {
        top: TopKind::Jacket,
        colour: "#22283a".into(),
        pattern: None,
        second: None,
        under: Some("#f2f2ee".into()),
        tie: Some("#8c1c2c".into()),
        trousers: TrouserKind::Wool,
        trousers_colour: "#22283a".into(),
        shoes: "#1d1f22".into(),
    });
    profile::restyle(&mut c, look.clone()).unwrap();
    let saved: Profile = serde_json::from_str(&serde_json::to_string(&c.profile).unwrap()).unwrap();
    assert_eq!(saved.look, look);

    // Nothing is taken that cannot be drawn.
    for broken in [Look { hair_style: String::new(), ..look.clone() }, Look { height_cm: 250, ..look.clone() }] {
        assert!(profile::restyle(&mut c, broken).is_err());
    }
    let mut red = look.clone();
    red.dna.style.outfit.as_mut().unwrap().tie = Some("red".into());
    assert!(profile::restyle(&mut c, red).is_err());
    assert_eq!(c.profile.look, look);
}

/// The same editor for everybody else, in the database editor.
#[test]
fn anybody_gets_a_new_look_in_the_database_editor() {
    use fsw_core::editor::{look_room, save_look, Table};
    let pack = Pack::standard();
    let mut world = generate(&pack, 7);
    let (player, staff, owner) = (world.players[0].id, world.staff[0].id, world.owners[0].id);
    for (table, id) in [(Table::Players, player), (Table::Staff, staff), (Table::Owners, owner)] {
        let room = look_room(&world, None, table, id).expect("somebody");
        assert_eq!(room.wearer.is_some(), table == Table::Players);
        let mut look = room.look;
        look.hair_style = "Space buns".into();
        save_look(&mut world, table, id, look.clone()).unwrap();
        assert_eq!(look_room(&world, None, table, id).unwrap().look, look);
        look.skin_tone = 9;
        assert!(save_look(&mut world, table, id, look).is_err());
    }
    assert!(world.meta.edited);
    assert!(look_room(&world, None, Table::Clubs, world.clubs[0].id).is_none());
}
