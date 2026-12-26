//! The expanded world database: new worlds have every record filled and
//! consistent, older saves load and get the same values on every load, and
//! nothing is invented that cannot be known (such as heritage).

use fsw_core::model::*;
use fsw_core::validate::validate;
use fsw_core::{generate, Pack};
use serde::Serialize;
use serde_json::Value;

fn keys<T: Serialize + Default>() -> Vec<String> {
    serde_json::to_value(T::default()).unwrap().as_object().unwrap().keys().cloned().collect()
}

fn strip(v: &mut Value, keys: &[String]) {
    if let Some(o) = v.as_object_mut() {
        for k in keys {
            o.remove(k);
        }
    }
}

/// Turns a world into what a save from before the expanded database looked like.
fn as_old_save(world: &World) -> World {
    let mut v = serde_json::to_value(world).unwrap();
    let (identity, dna, player, contract) = (keys::<Identity>(), keys::<VisualDna>(), keys::<PlayerRecord>(), keys::<ContractTerms>());
    for table in ["players", "staff", "owners", "referees", "agents", "journalists"] {
        for p in v[table].as_array_mut().unwrap() {
            strip(&mut p["person"], &identity);
            if p.get("appearance").is_some() {
                strip(&mut p["appearance"], &dna);
            }
            if p.get("contract").is_some_and(|c| c.is_object()) {
                strip(&mut p["contract"], &contract);
            }
            if table == "players" {
                strip(p, &player);
            }
        }
    }
    for c in v["clubs"].as_array_mut().unwrap() {
        strip(c, &keys::<ClubRecord>());
        strip(&mut c["finances"], &["debt".into(), "loans".into()]);
    }
    for s in v["stadiums"].as_array_mut().unwrap() {
        strip(s, &keys::<StadiumRecord>());
    }
    for c in v["competitions"].as_array_mut().unwrap() {
        strip(c, &keys::<CompetitionRecord>());
    }
    for n in v["nations"].as_array_mut().unwrap() {
        n.as_object_mut().unwrap().retain(|k, _| k == "code" || k == "name");
    }
    let o = v.as_object_mut().unwrap();
    o.remove("cities");
    o.remove("regions");
    o.remove("associations");
    o["meta"].as_object_mut().unwrap().remove("provenance");
    serde_json::from_value::<World>(v).unwrap()
}

#[test]
fn a_new_world_has_every_record_filled_and_consistent() {
    let world = generate(&Pack::standard(), 11);
    assert_eq!(validate(&world), Vec::<String>::new());
    assert!(world.meta.provenance.fictional);
    assert!(world.meta.provenance.source.starts_with("Generator"));

    // Nations: data, ids and a ranking without gaps.
    let mut ranks: Vec<u16> = world.nations.iter().map(|n| n.record.ranking).collect();
    ranks.sort();
    assert_eq!(ranks, (1..=world.nations.len() as u16).collect::<Vec<_>>());
    for n in &world.nations {
        assert!(n.id > 0 && n.record.reputation > 0 && !n.record.association.is_empty() && !n.record.languages.is_empty(), "{}", n.code);
    }

    // Cities from the packs' towns, every club in one.
    assert!(world.cities.len() >= world.clubs.len() / 2);
    assert!(world.cities.iter().all(|c| c.population_k.is_some() && c.region_id.is_some()));
    for c in &world.clubs {
        assert!(c.record.city_id.is_some() && c.record.status.is_some() && c.record.legal_name.is_some(), "{}", c.name);
        let s = &c.record.supporters;
        assert!(s.loyalty > 0 && s.min_attendance <= s.average_attendance && s.average_attendance <= s.max_attendance);
        let st = world.stadium(c.stadium_id).unwrap();
        assert!(st.record.seats <= st.capacity && st.record.expansion_capacity >= st.capacity && st.record.condition > 0);
        assert!(s.max_attendance <= st.capacity);
    }
    for c in &world.competitions {
        assert!(c.record.reputation > 0, "{}", c.name);
    }

    // People: visual DNA, records, birthplaces and heritage.
    for p in &world.players {
        assert!(p.appearance.dna.skin_shade > 0 && p.appearance.dna.eye_colour.is_some());
        assert!(!p.record.preferred_roles.is_empty() && p.record.trained_in.is_some());
        assert_eq!(p.person.identity.heritage.len(), 1, "generated people know their heritage");
        assert!(p.person.eligible_for(&p.person.nationality));
    }
    let with_second = world.players.iter().filter(|p| !p.person.identity.other_nationalities.is_empty()).count();
    assert!(with_second > 0, "some players hold a second nationality");
    let born = world.players.iter().filter(|p| p.person.identity.birthplace.is_some()).count();
    assert!(born > world.players.len() / 2);
}

#[test]
fn old_saves_load_and_get_the_same_values_each_time() {
    let world = generate(&Pack::standard(), 5);
    let old = as_old_save(&world);
    assert!(old.cities.is_empty() && old.players[0].appearance.dna.skin_shade == 0);

    let mut a = old.clone();
    fsw_core::database::fill_world(&mut a);
    let mut b = old.clone();
    fsw_core::database::fill_world(&mut b);
    assert_eq!(a, b, "filling is deterministic");
    let mut again = a.clone();
    fsw_core::database::fill_world(&mut again);
    assert_eq!(a, again, "filling twice changes nothing");
    assert_eq!(validate(&a), Vec::<String>::new());

    for (p, q) in a.players.iter().zip(&world.players) {
        assert_eq!(p.ability, q.ability);
        assert_eq!(p.attributes, q.attributes);
        // Visual DNA comes from the face seed, so the face matches the new world's.
        assert_eq!(p.appearance.dna, q.appearance.dna);
        // Heritage cannot be known from an old save and is not invented.
        assert!(p.person.identity.heritage.is_empty());
    }
    // Every club gets a city built from its town.
    assert!(a.clubs.iter().all(|c| c.record.city_id.is_some()));
    assert!(a.nations.iter().all(|n| n.record.reputation > 0));
}

#[test]
fn saves_keep_nations_cities_and_edits() {
    let mut world = generate(&Pack::england(), 3);
    world.players[0].person.identity.known_as = Some("Zizo".into());
    world.players[0].appearance.dna.eye_colour = Some(EyeColour::Green);
    world.clubs[0].finances.loans.push(BankLoan {
        lender: "Northern Mutual".into(),
        borrowed: 1_000_000,
        remaining: 800_000,
        interest_pct: 4.0,
        monthly_repayment: 20_000,
        taken: world.meta.start_date,
        ends: world.meta.start_date.add_days(1500),
    });
    let dir = std::env::temp_dir().join(format!("fsw-db-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("world.fsw");
    fsw_core::db::save_world(&path, &world).unwrap();
    let back = fsw_core::db::load_world(&path).unwrap();
    assert_eq!(back.nations, world.nations);
    assert_eq!(back.cities, world.cities);
    assert_eq!(back.regions, world.regions);
    assert_eq!(back.players[0].person.display_name(), "Zizo");
    assert_eq!(back.players[0].appearance.dna.eye_colour, Some(EyeColour::Green));
    assert_eq!(back.clubs[0].finances.total_debt(), 800_000);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn eligibility_follows_nationalities_and_commitment() {
    let world = generate(&Pack::england(), 9);
    let mut p = world.players[0].person.clone();
    p.nationality = "ENG".into();
    p.identity.other_nationalities = vec!["JAM".into()];
    p.identity.international_nation = None;
    assert!(p.eligible_for("ENG") && p.eligible_for("JAM") && !p.eligible_for("FRA"));
    p.identity.international_nation = Some("JAM".into());
    assert!(!p.eligible_for("ENG") && p.eligible_for("JAM"));
    // A national team the person holds no nationality of is flagged.
    p.identity.international_nation = Some("FRA".into());
    assert!(!fsw_core::database::check_person(&world, "test", &p).is_empty());
}

#[test]
fn contract_bonuses_and_competition_rules() {
    let t = ContractTerms { appearance_bonus: 500, goal_bonus: 1000, assist_bonus: 300, clean_sheet_bonus: 400, ..Default::default() };
    assert_eq!(t.match_bonus(true, 2, 1, true), 500 + 2000 + 300 + 400);
    assert_eq!(t.match_bonus(false, 2, 1, true), 0);
    let rules = CompetitionRules::default();
    assert_eq!((rules.yellow_limit(), rules.red_ban()), (5, 3));
    let rules = CompetitionRules { yellow_limit: Some(3), red_ban: Some(2), ..Default::default() };
    assert_eq!((rules.yellow_limit(), rules.red_ban()), (3, 2));
}

#[test]
fn a_new_world_has_the_deeper_database_filled() {
    let world = generate(&Pack::standard(), 21);
    assert_eq!(world.meta.provenance.database_version, fsw_core::database::DATABASE_VERSION);
    // Nations: profile, market and rules, and a confederation that exists.
    for n in &world.nations {
        let p = &n.record.profile;
        assert!(!p.short_name.is_empty() && p.team_style.is_some() && p.market.wage_level > 0, "{}", n.code);
        let conf = p.confederation.expect("every nation belongs to a confederation");
        assert!(world.associations.iter().any(|a| a.id == conf && a.kind == AssociationKind::Continental));
    }
    // One national association per nation, and a world body.
    for n in &world.nations {
        assert_eq!(world.associations.iter().filter(|a| a.nation.as_deref() == Some(n.code.as_str())).count(), 1, "{}", n.code);
    }
    assert!(world.associations.iter().any(|a| a.kind == AssociationKind::World));
    // Clubs: heritage, rivalries both ways round, operations and fans.
    for c in &world.clubs {
        let h = &c.record.heritage;
        assert!(h.local_reputation > 0 && h.board_expectation.is_some() && !h.philosophies.is_empty(), "{}", c.name);
        assert_eq!(h.rivalries.len(), c.rival_ids.len());
        let f = &c.record.supporters.culture;
        let sum = u32::from(f.hardcore_pct)
            + u32::from(f.core_pct)
            + u32::from(f.family_pct)
            + u32::from(f.fair_weather_pct)
            + u32::from(f.corporate_pct)
            + u32::from(f.casual_pct);
        assert_eq!(sum, 100, "{}", c.name);
        assert!(c.record.operations.scouting_range.is_some());
        for a in &h.affiliations {
            let other = world.club(a.club_id).unwrap();
            assert!(other.record.heritage.affiliations.iter().any(|b| b.club_id == c.id), "feeder ties run both ways");
        }
    }
    for s in &world.stadiums {
        let v = &s.record.venue;
        assert_eq!(v.stands.iter().map(|x| x.capacity).sum::<u32>(), s.capacity, "{}", s.name);
        let main = v.stands.iter().find(|x| x.name == "South Stand").unwrap();
        assert!(v.stands.iter().all(|x| x.capacity <= main.capacity), "the dugout side of {} is its main stand", s.name);
        assert!(main.roofed || v.stands.iter().all(|x| !x.roofed), "{} covers its main stand first", s.name);
        assert!(v.roof.is_some() && v.latitude.is_none(), "coordinates are not invented");
    }
    for c in &world.cities {
        assert!(c.detail.attraction > 0 && c.detail.climate.is_some());
    }
    for c in &world.competitions {
        assert!(!c.record.detail.scope.is_empty());
    }
    // People: life, plans, finer looks and style.
    for p in &world.players {
        assert!(p.person.identity.life.personal_reputation > 0);
        assert!(p.record.plans.retire_at.is_some() && p.record.plans.preferred_number.is_some());
        assert!(!p.appearance.dna.detail.natural_hair_colour.is_empty() && p.appearance.dna.style.clothing.is_some());
    }
    assert!(world.players.iter().any(|p| !p.person.identity.life.relationships.is_empty()), "compatriots abroad become friends");
    // Everything links up.
    assert_eq!(validate(&world), Vec::<String>::new());
    let report = fsw_core::editor::validation_report(&world, &Pack::standard());
    assert!(report.iter().all(|i| i.severity != "error"), "{report:?}");
}

#[test]
fn old_saves_get_the_deeper_database_the_same_way() {
    let world = generate(&Pack::england(), 8);
    let old = as_old_save(&world);
    assert!(old.associations.is_empty());
    let mut a = old.clone();
    fsw_core::database::fill_world(&mut a);
    let mut b = old.clone();
    fsw_core::database::fill_world(&mut b);
    assert_eq!(a, b);
    assert!(!a.associations.is_empty());
    for (p, q) in a.players.iter().zip(&world.players) {
        // Finer looks come from the face seed, like the rest of the DNA.
        assert_eq!(p.appearance.dna.detail, q.appearance.dna.detail);
    }
    // An edit survives a refill.
    let mut edited = a.clone();
    edited.clubs[0].record.heritage.motto = Some("Ever upward".into());
    edited.players[0].appearance.dna.detail.natural_hair_colour = "Auburn".into();
    let before = edited.clone();
    fsw_core::database::fill_world(&mut edited);
    assert_eq!(edited, before);
}

#[test]
fn looks_age_and_keep_a_history() {
    let mut world = generate(&Pack::england(), 4);
    let start = world.meta.start_date.year;
    let mut copy = world.clone();
    for y in 0..12 {
        fsw_core::database::age_looks(&mut world, start + y);
        fsw_core::database::age_looks(&mut copy, start + y);
    }
    assert_eq!(world, copy, "ageing is deterministic");
    let changed = world.players.iter().filter(|p| !p.appearance.dna.detail.look_history.is_empty()).count();
    assert!(changed > world.players.len() / 4, "only {changed} players changed their look in 12 years");
    let older = world.staff.iter().filter(|s| s.appearance.dna.detail.greying >= 50).count();
    assert!(older > 0);
    // A change by hand is logged too.
    let p = &mut world.players[0];
    let n = p.appearance.dna.detail.look_history.len();
    fsw_core::database::restyle(&mut p.appearance, start + 12, Some("Mohawk".into()), None);
    assert_eq!(p.appearance.hair_style, "Mohawk");
    assert_eq!(p.appearance.dna.detail.look_history.len(), n + 1);
}

#[test]
fn packs_merge_by_id_in_three_ways() {
    let pack = Pack::england();
    let base = generate(&pack, 6);
    let mut other = base.clone();
    other.clubs[0].name = "Renamed Town".into();
    let mut extra = other.cities[0].clone();
    extra.id = 99_999;
    extra.name = "New Harbour".into();
    other.cities.push(extra);
    let text = fsw_core::editor::export_json(&other, "test pack").unwrap();

    let mut w = base.clone();
    let r = fsw_core::editor::merge_json(&mut w, &text, MergeMode::AddOnly, &pack).unwrap();
    assert_eq!(w.clubs[0].name, base.clubs[0].name, "add-only leaves existing records alone");
    assert!(w.cities.iter().any(|c| c.name == "New Harbour"));
    assert!(r.added.iter().any(|(t, n)| *t == fsw_core::editor::Table::Cities && *n == 1));
    assert!(w.meta.provenance.merged.iter().any(|m| m.contains("test pack")));

    let mut w = base.clone();
    fsw_core::editor::merge_json(&mut w, &text, MergeMode::Merge, &pack).unwrap();
    assert_eq!(w.clubs[0].name, "Renamed Town");
    assert!(w.cities.iter().any(|c| c.name == "New Harbour"));

    let mut w = base.clone();
    w.players.truncate(10);
    fsw_core::editor::merge_json(&mut w, &text, MergeMode::Replace, &pack).unwrap();
    assert_eq!(w.players.len(), base.players.len());
}

#[test]
fn search_finds_records_by_other_names() {
    let mut world = generate(&Pack::england(), 12);
    world.clubs[3].record.heritage.aliases = vec!["The Old Lot".into()];
    let cols = vec!["id".to_string(), "name".to_string()];
    let g = fsw_core::editor::grid(&world, fsw_core::editor::Table::Clubs, &cols, Some("old lot"), 0, 10);
    assert_eq!(g.total, 1);
    assert_eq!(world.associations.len(), fsw_core::editor::table_counts(&world).iter().find(|t| t.0 == fsw_core::editor::Table::Associations).unwrap().1);
}
