//! The bundled world must stay fictional: no real club, ground or famous
//! player name may come out of the generator. Real country and town names
//! are fine; "Chelsea FC" (a London district plus "FC") is not.
//!
//! The block is off for now (`names::BLOCK_REAL_NAMES`), so the checks that
//! need it are ignored. Turn the flag on and remove the `#[ignore]`s before
//! the public release.

use fsw_core::{generate, Pack};

#[test]
fn every_bundled_pack_ships_a_blocklist() {
    let pack = Pack::standard();
    for p in pack.nations() {
        let b = &p.blocklist;
        assert!(!b.clubs.is_empty() && !b.stadiums.is_empty() && !b.people.is_empty(), "{} has an empty blocklist", p.info.key);
    }
}

#[test]
#[ignore = "real names allowed until release: turn on names::BLOCK_REAL_NAMES"]
fn the_filter_catches_the_names_seen_in_play() {
    let filter = Pack::standard().name_filter();
    for real in ["Chelsea FC", "Middlesbrough FC", "Liverpool", "Fulham FC", "Manchester United", "Tottenham Hotspur"] {
        assert!(!filter.club_allowed(real), "{real} should be blocked");
    }
    assert!(filter.club_allowed("Chelsea Rovers"));
}

#[test]
#[ignore = "real names allowed until release: turn on names::BLOCK_REAL_NAMES"]
fn generated_worlds_use_no_real_names() {
    let pack = Pack::standard();
    let filter = pack.name_filter();
    for seed in [1, 7, 42, 2026] {
        let world = generate(&pack, seed);
        let mut real = Vec::new();
        for c in &world.clubs {
            if !filter.club_allowed(&c.name) || !filter.club_allowed(&c.short_name) && c.short_name != c.town {
                real.push(format!("club {}", c.name));
            }
        }
        for s in &world.stadiums {
            if !filter.stadium_allowed(&s.name) {
                real.push(format!("stadium {}", s.name));
            }
        }
        for p in &world.players {
            if !filter.person_allowed(&p.person.first_name, &p.person.last_name) {
                real.push(format!("player {}", p.person.full_name()));
            }
        }
        for s in &world.staff {
            if !filter.person_allowed(&s.person.first_name, &s.person.last_name) {
                real.push(format!("staff {}", s.person.full_name()));
            }
        }
        assert!(real.is_empty(), "seed {seed} produced real names: {real:#?}");
    }
}

#[test]
#[ignore = "real names allowed until release: turn on names::BLOCK_REAL_NAMES"]
fn competition_names_are_not_real_clubs() {
    let pack = Pack::standard();
    let filter = pack.name_filter();
    for p in pack.nations() {
        for c in &p.competitions {
            assert!(filter.club_allowed(&c.name), "{} looks like a real name", c.name);
        }
    }
}
