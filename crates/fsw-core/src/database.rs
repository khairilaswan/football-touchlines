//! The expanded world database: fills nation data, cities and regions,
//! club, stadium and competition details, visual DNA and player records.
//!
//! `fill_world` runs after world generation, when a save loads and after a
//! world-pack import. It only fills values that are still unset, from a
//! random stream of their own (world seed plus the record), so the result is
//! the same on every load and never overwrites an edit. Values that cannot
//! be worked out, such as a person's heritage in an older save, stay unknown.

use std::collections::BTreeMap;

use crate::model::*;
use crate::pack::Pack;
use crate::rng::Rng;
use crate::tactics::roles::{role_rating, roles_for};

pub mod depth;
pub use depth::{age_looks, distance_km, fill_look, prune_links, restyle};

/// Facts about each nation the packs use: continent, dual nationality
/// allowed, years to naturalise, and starting football ratings
/// (national team reputation, development, economy, how much football
/// matters). The ratings are the game's own, not real rankings.
const NATIONS: &[(&str, &str, bool, u8, u8, u8, u8, u8)] = &[
    ("ENG", "Europe", true, 5, 86, 92, 88, 95),
    ("SCO", "Europe", true, 5, 62, 72, 80, 90),
    ("WAL", "Europe", true, 5, 64, 66, 76, 85),
    ("NIR", "Europe", true, 5, 55, 62, 74, 82),
    ("IRL", "Europe", true, 5, 60, 66, 84, 78),
    ("FRA", "Europe", true, 5, 90, 92, 86, 88),
    ("ESP", "Europe", false, 10, 88, 92, 82, 94),
    ("GER", "Europe", false, 8, 86, 93, 90, 92),
    ("ITA", "Europe", true, 10, 84, 88, 80, 95),
    ("NED", "Europe", false, 5, 82, 86, 88, 90),
    ("POR", "Europe", true, 6, 85, 84, 74, 94),
    ("BEL", "Europe", true, 5, 80, 82, 86, 84),
    ("SUI", "Europe", true, 10, 72, 78, 94, 78),
    ("AUT", "Europe", false, 10, 70, 76, 88, 80),
    ("POL", "Europe", true, 8, 68, 70, 72, 82),
    ("DEN", "Europe", true, 9, 74, 80, 92, 84),
    ("NOR", "Europe", true, 7, 66, 74, 94, 80),
    ("SWE", "Europe", true, 5, 68, 76, 90, 80),
    ("CRO", "Europe", true, 8, 80, 78, 66, 92),
    ("SRB", "Europe", true, 3, 70, 72, 58, 90),
    ("MNE", "Europe", true, 5, 58, 62, 46, 88),
    ("BIH", "Europe", true, 8, 60, 60, 50, 88),
    ("TUR", "Europe", true, 5, 72, 72, 66, 94),
    ("BRA", "South America", true, 4, 88, 84, 62, 99),
    ("ARG", "South America", true, 2, 89, 82, 56, 99),
    ("URU", "South America", true, 3, 78, 74, 64, 97),
    ("COL", "South America", true, 5, 76, 70, 58, 95),
    ("MEX", "North America", true, 5, 74, 72, 64, 94),
    ("JAM", "North America", true, 5, 52, 52, 48, 80),
    ("NGA", "Africa", true, 15, 70, 60, 50, 95),
    ("GHA", "Africa", true, 5, 66, 58, 48, 94),
    ("SEN", "Africa", true, 5, 74, 62, 42, 95),
    ("MLI", "Africa", true, 5, 62, 54, 36, 92),
    ("CIV", "Africa", true, 5, 70, 60, 46, 95),
    ("ANG", "Africa", true, 5, 56, 50, 40, 90),
    ("CPV", "Africa", true, 5, 58, 52, 34, 92),
    ("CMR", "Africa", false, 5, 66, 56, 42, 94),
    ("MAR", "Africa", true, 5, 78, 66, 56, 96),
    ("ALG", "Africa", true, 7, 68, 58, 54, 94),
    ("TUN", "Africa", true, 5, 64, 58, 52, 92),
];

/// Languages spoken in a nation, the main one first.
pub fn nation_languages(code: &str) -> Vec<String> {
    let extra: &[&str] = match code {
        "SUI" => &["French", "Italian"],
        "BEL" => &["French"],
        "CMR" => &["English"],
        "MAR" | "ALG" | "TUN" => &["French"],
        "IRL" => &["Irish"],
        "WAL" => &["Welsh"],
        _ => &[],
    };
    std::iter::once(crate::attrs::native_language(code)).chain(extra.iter().copied()).map(String::from).collect()
}

fn r(rng: &mut Rng, mean: f64, sd: f64) -> u8 {
    rng.normal(mean, sd).round().clamp(1.0, 99.0) as u8
}

/// Fills every unset value in the world. Cheap enough to run on each load.
/// Version of the world database layout. Raised when fields are added, so a
/// pack or save records which layout its data was filled to.
pub const DATABASE_VERSION: &str = "2";

pub fn fill_world(world: &mut World) {
    // The first fill of a world (generation or import) stamps the version;
    // later fills (every load) only fill what is missing.
    let first_fill = world.meta.provenance.database_version.is_empty();
    world.meta.provenance.database_version = DATABASE_VERSION.into();
    if world.meta.provenance.source.is_empty() {
        world.meta.provenance.source = if world.meta.edited { "Generator, edited".into() } else { "Generator".into() };
    }
    fill_nations(world);
    fill_places(world);
    fill_clubs(world);
    fill_competitions(world);
    fill_people(world, first_fill);
    depth::fill(world);
}

// ---------------------------------------------------------------- nations

fn fill_nations(world: &mut World) {
    let mut next = world.nations.iter().map(|n| n.id).max().unwrap_or(0);
    let seed = world.meta.seed;
    let mut ranked = false;
    for n in world.nations.iter_mut() {
        if n.id == 0 {
            next += 1;
            n.id = next;
        }
        // A nation's ratings come from its pack (FM-style nation facts) or,
        // for every other nation, from the table above. A pack nation is
        // marked by its national stadium (only pack facts set it); its other
        // blanks are still filled here. (Not by reputation: that is set by
        // this fill too, and a second fill on load must change nothing.)
        let from_pack = !n.record.profile.national_stadium.is_empty();
        if from_pack && !n.record.languages.is_empty() && !n.record.continent.is_empty() && n.record.naturalisation_years != 0 {
            continue;
        }
        ranked |= !from_pack;
        let mut rng = Rng::new(seed).fork(&format!("db-nation-{}", n.code));
        let fact = NATIONS.iter().find(|f| f.0 == n.code);
        let (continent, dual, years, rep, dev, eco, imp) = match fact {
            Some(&(_, c, d, y, rep, dev, eco, imp)) => (c, d, y, rep, dev, eco, imp),
            None => ("", true, 5, 50, 50, 50, 80),
        };
        let rec = &mut n.record;
        if rec.association.is_empty() {
            rec.association = format!("{} Football Association", n.name);
        }
        let youth = r(&mut rng, f64::from(dev) - 4.0, 5.0);
        if !from_pack {
            rec.reputation = rep;
            rec.youth_rating = youth;
            rec.development = dev;
            rec.economy = eco;
            rec.game_importance = imp;
        }
        for (slot, v) in [(&mut rec.youth_rating, youth), (&mut rec.development, dev), (&mut rec.economy, eco), (&mut rec.game_importance, imp)] {
            if *slot == 0 {
                *slot = v;
            }
        }
        if rec.languages.is_empty() {
            rec.languages = nation_languages(&n.code);
        }
        if rec.naturalisation_years == 0 {
            rec.naturalisation_years = years;
        }
        rec.dual_nationality = dual;
        if rec.continent.is_empty() {
            rec.continent = if continent.is_empty() && from_pack { "Europe".to_string() } else { continent.to_string() };
        }
    }
    // A world ranking from reputation, once any nation needed filling.
    if ranked || world.nations.iter().any(|n| n.record.ranking == 0) {
        let mut order: Vec<(u8, String)> = world.nations.iter().map(|n| (n.record.reputation, n.code.clone())).collect();
        order.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for (i, (rep, code)) in order.iter().enumerate() {
            let n = world.nations.iter_mut().find(|n| &n.code == code).unwrap();
            if n.record.ranking == 0 {
                n.record.ranking = i as u16 + 1;
            }
            if n.record.ranking_points == 0 {
                n.record.ranking_points = u32::from(*rep) * 20 + (order.len() - i) as u32 * 3;
            }
        }
    }
}

// ---------------------------------------------------------------- places

/// Regions and cities from a pack's towns, with populations. Used when a
/// world is generated; older worlds build theirs from club towns instead.
pub fn places_from_pack(world: &mut World, pack: &Pack) {
    for np in pack.nations() {
        let nation = np.info.nation_code.clone();
        for reg in &np.info.regions {
            region_id(world, &nation, &reg.name);
        }
        for town in &np.towns {
            let rid = region_id(world, &nation, &town.region);
            let id = city_id(world, &nation, &town.name, Some(rid));
            if let Some(c) = world.cities.iter_mut().find(|c| c.id == id) {
                c.population_k.get_or_insert(town.population_k);
            }
        }
    }
}

fn region_id(world: &mut World, nation: &str, name: &str) -> Id {
    if let Some(r) = world.regions.iter().find(|r| r.nation == nation && r.name == name) {
        return r.id;
    }
    let id = world.regions.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    world.regions.push(Region { id, name: name.to_string(), nation: nation.to_string() });
    id
}

fn city_id(world: &mut World, nation: &str, name: &str, region: Option<Id>) -> Id {
    if let Some(c) = world.cities.iter().find(|c| c.nation == nation && c.name == name) {
        return c.id;
    }
    let id = world.cities.iter().map(|c| c.id).max().unwrap_or(0) + 1;
    world.cities.push(City { id, name: name.to_string(), nation: nation.to_string(), region_id: region, population_k: None, detail: Default::default() });
    id
}

/// The home nation of a world made before clubs had nations.
fn club_nation(world: &World, club: &Club) -> String {
    if club.nation.is_empty() {
        world.league_nations().into_iter().find(|n| !n.is_empty()).unwrap_or_else(|| world.meta.country.chars().take(3).collect::<String>().to_uppercase())
    } else {
        club.nation.clone()
    }
}

fn fill_places(world: &mut World) {
    // Every club town becomes a city, linked to the club and its stadium.
    let links: Vec<(usize, String, String, String, Id)> = world
        .clubs
        .iter()
        .enumerate()
        .filter(|(_, c)| c.record.city_id.is_none() || world.stadium(c.stadium_id).is_some_and(|s| s.record.city_id.is_none()))
        .map(|(i, c)| (i, club_nation(world, c), c.town.clone(), c.region.clone(), c.stadium_id))
        .collect();
    for (i, nation, town, region, stadium) in links {
        let rid = if region.is_empty() { None } else { Some(region_id(world, &nation, &region)) };
        let cid = city_id(world, &nation, &town, rid);
        world.clubs[i].record.city_id.get_or_insert(cid);
        if let Some(s) = world.stadiums.iter_mut().find(|s| s.id == stadium) {
            if s.record.city_id.is_none() && s.town == town {
                s.record.city_id = Some(cid);
            }
        }
    }
}

/// Cities of a nation with a weight for drawing birthplaces.
fn birth_cities(world: &World) -> BTreeMap<String, (Vec<Id>, Vec<f64>)> {
    let mut out: BTreeMap<String, (Vec<Id>, Vec<f64>)> = BTreeMap::new();
    for c in &world.cities {
        let e = out.entry(c.nation.clone()).or_default();
        e.0.push(c.id);
        e.1.push(f64::from(c.population_k.unwrap_or(100)).max(10.0));
    }
    out
}

// ---------------------------------------------------------------- clubs

fn fill_clubs(world: &mut World) {
    let any_club = world.clubs.iter().any(|c| {
        let rec = &c.record;
        !(rec.status.is_some() && rec.youth_importance != 0 && rec.supporters.loyalty != 0)
    });
    let any_stadium = world.stadiums.iter().any(|st| st.record.condition == 0);
    if !any_club && !any_stadium {
        return;
    }
    let seed = world.meta.seed;
    let stadium_of: BTreeMap<Id, (u32, u8, u8)> =
        world.clubs.iter().filter_map(|c| world.stadium(c.stadium_id).map(|s| (c.stadium_id, (s.capacity, c.tier, c.reputation)))).collect();
    for club in world.clubs.iter_mut() {
        let rec = &mut club.record;
        if rec.status.is_some() && rec.youth_importance != 0 && rec.supporters.loyalty != 0 {
            continue;
        }
        let mut rng = Rng::new(seed).fork(&format!("db-club-{}", club.id));
        let status = *rec.status.get_or_insert(match club.tier {
            1..=4 => ClubStatus::Professional,
            5 => ClubStatus::SemiProfessional,
            _ => ClubStatus::Amateur,
        });
        if rec.legal_name.is_none() {
            let base = if club.name.ends_with(" FC") || club.name.ends_with(" AFC") { club.name.clone() } else { format!("{} Football Club", club.name) };
            rec.legal_name = Some(match status {
                ClubStatus::Professional => format!("{base} Ltd"),
                _ => base,
            });
        }
        if rec.youth_importance == 0 {
            rec.youth_importance = r(&mut rng, 40.0 + f64::from(club.tier) * 6.0, 12.0);
        }
        let s = &mut rec.supporters;
        if s.loyalty == 0 {
            let rep = f64::from(club.reputation);
            s.loyalty = r(&mut rng, 55.0 + rep * 0.15, 12.0);
            s.passion = r(&mut rng, 50.0 + rep * 0.2, 14.0);
            // Big clubs' fans expect more and wait less.
            s.patience = r(&mut rng, 68.0 - rep * 0.3, 12.0);
        }
        if s.average_attendance == 0 {
            if let Some(&(cap, _, rep)) = stadium_of.get(&club.stadium_id) {
                let fill = (0.45 + f64::from(rep) / 220.0 + rng.uniform(-0.06, 0.06)).clamp(0.3, 0.97);
                let avg = (f64::from(cap) * fill) as u32;
                s.average_attendance = avg;
                s.min_attendance = (f64::from(avg) * rng.uniform(0.7, 0.88)) as u32;
                s.max_attendance = ((f64::from(avg) * rng.uniform(1.08, 1.25)) as u32).min(cap);
            }
        }
    }
    for st in world.stadiums.iter_mut() {
        if st.record.condition != 0 {
            continue;
        }
        let mut rng = Rng::new(seed).fork(&format!("db-stadium-{}", st.id));
        let tier = stadium_of.get(&st.id).map(|x| x.1).unwrap_or(5);
        let rec = &mut st.record;
        rec.owner.get_or_insert(match rng.uniform(0.0, 1.0) {
            x if x < 0.72 => StadiumOwnerKind::Club,
            x if x < 0.84 => StadiumOwnerKind::Owner,
            x if x < 0.96 => StadiumOwnerKind::Council,
            _ => StadiumOwnerKind::Company,
        });
        if rec.seats == 0 {
            let share = match tier {
                1 | 2 => 1.0,
                3 => rng.uniform(0.75, 1.0),
                4 => rng.uniform(0.45, 0.85),
                _ => rng.uniform(0.15, 0.55),
            };
            rec.seats = ((f64::from(st.capacity) * share) as u32 / 10 * 10).min(st.capacity);
        }
        if rec.expansion_capacity == 0 {
            rec.expansion_capacity = (f64::from(st.capacity) * rng.uniform(1.0, 1.45)) as u32 / 100 * 100;
            rec.expansion_capacity = rec.expansion_capacity.max(st.capacity);
        }
        rec.condition = r(&mut rng, 74.0, 10.0);
        if rec.pitch_condition == 0 {
            rec.pitch_condition = r(&mut rng, 80.0 - f64::from(tier) * 2.0, 8.0);
        }
    }
}

// ---------------------------------------------------------------- competitions

fn fill_competitions(world: &mut World) {
    let rep_of: BTreeMap<String, u8> = world.nations.iter().map(|n| (n.code.clone(), n.record.reputation)).collect();
    for c in world.competitions.iter_mut() {
        if c.record.reputation != 0 {
            continue;
        }
        let nation = f64::from(rep_of.get(&c.nation).copied().filter(|&x| x > 0).unwrap_or(70));
        let rep = if c.nation == CONTINENTAL {
            if c.level <= 1 {
                96.0
            } else {
                84.0
            }
        } else {
            match (c.kind, c.tier) {
                (CompetitionKind::League, Some(t)) => nation - f64::from(t - 1) * 13.0,
                _ if c.eligible_tiers.contains(&1) => nation - 8.0,
                _ => nation - 30.0,
            }
        };
        c.record.reputation = rep.round().clamp(5.0, 99.0) as u8;
    }
}

// ---------------------------------------------------------------- people

fn fill_people(world: &mut World, first_fill: bool) {
    let today = world.today();
    let seed = world.meta.seed;
    let need_birthplace = world.players.iter().any(|p| p.person.identity.birthplace.is_none())
        || world.staff.iter().any(|s| s.person.identity.birthplace.is_none());
    let need_trained = world.players.iter().any(|p| p.record.trained_in.is_none());
    let cities = if need_birthplace { birth_cities(world) } else { BTreeMap::new() };
    let club_nation: BTreeMap<Id, String> =
        if need_trained { world.clubs.iter().map(|c| (c.id, c.nation.clone())).collect() } else { BTreeMap::new() };
    let birthplace = |rng: &mut Rng, nation: &str| -> Option<Id> {
        let (ids, w) = cities.get(nation)?;
        Some(ids[rng.weighted_index(w)])
    };

    let mut players = std::mem::take(&mut world.players);
    crate::par::each_mut(&mut players, 256, |p| {
        let age = p.person.birth_date.age_on(today);
        fill_dna(&mut p.appearance, age, true);
        // A player who arrives with caps (a fresh import or a generated
        // world) is tied to the nation he has played for. Only on the world's
        // first fill: caps won later in friendlies deliberately leave him
        // free (intl/play.rs), and loading a save must not tie him.
        if first_fill && p.caps > 0 && p.person.identity.international_nation.is_none() {
            p.person.identity.international_nation = Some(p.person.nationality.clone());
        }
        if p.person.identity.birthplace.is_some() && p.record.trained_in.is_some() {
            return;
        }
        let mut rng = Rng::new(seed).fork(&format!("db-player-{}", p.id));
        if p.person.identity.birthplace.is_none() {
            p.person.identity.birthplace = birthplace(&mut rng, &p.person.nationality);
        }
        if p.record.trained_in.is_some() {
            return;
        }
        // A fresh record: where he trained, roles, international goals.
        let home = p.club_id.and_then(|c| club_nation.get(&c)).cloned().unwrap_or_default();
        let youth_here = p.squad == SquadRole::Youth || (age <= 21 && rng.chance(0.35)) || rng.chance(0.08);
        if youth_here {
            p.record.youth_club = p.club_id;
            p.record.trained_in = Some(if home.is_empty() { p.person.nationality.clone() } else { home });
        } else {
            p.record.trained_in = Some(if rng.chance(0.85) || home.is_empty() { p.person.nationality.clone() } else { home });
        }
        if p.record.preferred_roles.is_empty() {
            let mut roles: Vec<(u8, crate::tactics::roles::Role)> = roles_for(p.position).into_iter().map(|role| (role_rating(p, role), role)).collect();
            roles.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            p.record.preferred_roles = roles.into_iter().take(2).map(|x| x.1).collect();
        }
        if p.caps > 0 && p.record.international_goals == 0 {
            let rate = match p.position {
                Position::ST => 0.35,
                Position::AM | Position::LW | Position::RW => 0.18,
                Position::CM | Position::DM => 0.06,
                Position::GK => 0.0,
                _ => 0.03,
            };
            p.record.international_goals = (f64::from(p.caps) * rate * rng.uniform(0.5, 1.5)).round() as u16;
        }
        if p.record.youth_caps == 0 && p.ability >= 55 && rng.chance(f64::from(p.ability - 50) / 50.0) {
            p.record.youth_caps = rng.range_u32(1, 30) as u16;
            if !matches!(p.position, Position::GK) {
                p.record.youth_goals = (f64::from(p.record.youth_caps) * rng.uniform(0.0, 0.35)).round() as u16;
            }
        }
    });
    world.players = players;

    let mut staff = std::mem::take(&mut world.staff);
    crate::par::each_mut(&mut staff, 256, |s| {
        fill_dna(&mut s.appearance, s.person.birth_date.age_on(today), false);
        if s.person.identity.birthplace.is_none() {
            let mut rng = Rng::new(seed).fork(&format!("db-staff-{}", s.id));
            s.person.identity.birthplace = birthplace(&mut rng, &s.person.nationality);
        }
    });
    world.staff = staff;

    for o in world.owners.iter_mut() {
        fill_dna(&mut o.appearance, o.person.birth_date.age_on(today), false);
    }
}

/// Fills the visual DNA from the face seed, so a face is the same wherever
/// it is drawn. Leaves a filled or edited record alone.
pub fn fill_dna(a: &mut Appearance, age: u32, athlete: bool) {
    if a.dna.skin_shade != 0 {
        return;
    }
    let mut rng = Rng::new(a.face_seed).fork("dna");
    let tone = a.skin_tone.clamp(1, 6);
    let d = &mut a.dna;
    d.skin_shade = rng.range_u32(1, 3) as u8;
    let style = a.hair_style.to_lowercase();
    let light_hair = matches!(a.hair_colour.as_str(), "Blonde" | "Fair" | "Red" | "Ginger" | "Light brown");
    d.eye_colour = Some({
        use EyeColour::*;
        let (opts, w): (&[EyeColour], &[f64]) = if tone >= 4 {
            (&[DarkBrown, Brown, Hazel, Amber], &[5.0, 4.0, 0.6, 0.4])
        } else if tone == 3 {
            (&[Brown, DarkBrown, Hazel, Green, Amber, Blue], &[5.0, 2.0, 2.0, 0.8, 0.6, 0.4])
        } else if light_hair {
            (&[Blue, Grey, Green, Hazel, Brown], &[5.0, 1.5, 2.0, 1.5, 1.5])
        } else {
            (&[Brown, Blue, Hazel, Green, Grey], &[4.0, 3.0, 2.0, 1.2, 0.8])
        };
        opts[rng.weighted_index(w)]
    });
    d.eye_shape = Some(*rng.pick(EyeShape::ALL));
    d.face_shape = Some(*rng.pick(FaceShape::ALL));
    d.jaw = Some(*rng.pick(JawShape::ALL));
    d.chin = Some(*rng.pick(ChinShape::ALL));
    d.nose = Some(*rng.pick(NoseShape::ALL));
    let bald = style.contains("shaved") || style.contains("bald");
    d.hair_length = Some(match style.as_str() {
        s if bald || s.contains("shaved") => HairLength::Shaved,
        s if ["short locs", "pixie", "bowl", "mop top", "mullet", "curtains", "bro flow"].iter().any(|k| s.contains(k)) => HairLength::Medium,
        s if ["braids", "locs", "long", "bun", "ponytail", "plait", "half up", "top knot", "bob", "shag"].iter().any(|k| s.contains(k)) => HairLength::Long,
        s if ["quiff", "curly", "twists", "afro", "fringe", "slicked", "pompadour", "undercut"].iter().any(|k| s.contains(k)) => HairLength::Medium,
        s if s.contains("buzz") || s.contains("fade") || s.contains("induction") => HairLength::Buzz,
        _ => HairLength::Short,
    });
    d.hair_texture = Some({
        use HairTexture::*;
        if ["twists", "locs", "afro", "braids"].iter().any(|k| style.contains(k)) {
            Coily
        } else if style.contains("curly") {
            Curly
        } else {
            let w: &[f64] = match tone {
                5 | 6 => &[0.3, 0.6, 3.0, 6.0],
                3 | 4 => &[3.5, 3.5, 2.5, 0.5],
                _ => &[5.5, 3.5, 1.0, 0.1],
            };
            [Straight, Wavy, Curly, Coily][rng.weighted_index(w)]
        }
    });
    d.hair_density = if bald || style.contains("receding") {
        rng.range_u32(15, 45) as u8
    } else {
        (rng.range_u32(55, 95) as i64 - i64::from(age.saturating_sub(35)) / 2).clamp(20, 99) as u8
    };
    d.facial_hair = Some({
        use FacialHair::*;
        let w: &[f64] = if age < 20 {
            &[7.0, 2.5, 0.1, 0.3, 0.2, 0.4]
        } else if athlete {
            &[3.5, 3.0, 0.3, 0.8, 0.5, 2.0]
        } else {
            &[3.5, 2.0, 1.0, 1.0, 0.3, 2.5]
        };
        [CleanShaven, Stubble, Moustache, Goatee, ChinStrap, Beard][rng.weighted_index(w)]
    });
    if matches!(d.facial_hair, Some(FacialHair::Beard | FacialHair::Goatee)) {
        d.beard_length = Some(BeardLength::ALL[rng.weighted_index(&[5.0, 3.0, 1.0])]);
    }
    let base = match a.build {
        Build::Slim => 32.0,
        Build::Lean => 46.0,
        Build::Athletic => 64.0,
        Build::Stocky => 60.0,
        Build::Powerful => 80.0,
    };
    d.muscularity = r(&mut rng, if athlete { base } else { base - 22.0 }, 7.0);
    // Body fat from body mass index and age (Deurenberg), athletes kept lean.
    let h = f64::from(a.height_cm.max(140)) / 100.0;
    let bmi = f64::from(a.weight_kg) / (h * h);
    let fat = 1.2 * bmi + 0.23 * f64::from(age) - 16.2;
    d.body_fat = if athlete { (fat * 0.6).clamp(6.0, 16.0) } else { fat.clamp(8.0, 40.0) }.round() as u8;
}

/// Extra identity data for a newly generated world, which knows each
/// person's heritage: some get the nationality their heritage points to.
/// Copies each pack's nation facts (association, ratings, national stadium,
/// starting coefficient) into the world's nations. Only for a world fresh
/// from the generator; `fill_nations` then fills whatever a pack leaves out.
pub fn nation_facts_from_pack(world: &mut World, pack: &Pack) {
    for np in pack.nations() {
        let code = &np.info.nation_code;
        let Some(n) = world.nations.iter_mut().find(|n| &n.code == code) else { continue };
        let rec = &mut n.record;
        if let Some(c) = np.info.coefficient {
            rec.profile.coefficient = c as f32;
        }
        let Some(f) = &np.info.nation else { continue };
        let text = |slot: &mut String, v: &str| {
            if slot.is_empty() && !v.is_empty() {
                *slot = v.to_string();
            }
        };
        text(&mut rec.association, &f.association);
        text(&mut rec.profile.short_name, &f.short_name);
        text(&mut rec.profile.nickname, &f.nickname);
        text(&mut rec.profile.region, &f.region);
        text(&mut rec.profile.capital, &f.capital);
        text(&mut rec.profile.currency, &f.currency);
        if rec.profile.population_m == 0.0 {
            rec.profile.population_m = f.population_m;
        }
        if rec.profile.exchange_rate == 0.0 {
            rec.profile.exchange_rate = f.exchange_rate;
        }
        for (slot, v) in [
            (&mut rec.reputation, f.reputation),
            (&mut rec.youth_rating, f.youth_rating),
            (&mut rec.game_importance, f.game_importance),
            (&mut rec.development, f.development),
            (&mut rec.economy, f.economy),
        ] {
            if *slot == 0 {
                *slot = v.min(100);
            }
        }
        let stadium = f.national_stadium.as_ref();
        let name = stadium.map(|s| s.name.as_str()).filter(|s| !s.is_empty()).unwrap_or(&np.naming.stadium_names.national_stadium);
        text(&mut rec.profile.national_stadium, name);
        if let Some(s) = stadium {
            text(&mut rec.profile.national_stadium_city, &s.city);
            if rec.profile.national_stadium_capacity == 0 {
                rec.profile.national_stadium_capacity = s.capacity;
            }
        }
        if rec.release_clauses.is_none() {
            rec.release_clauses = Some(np.info.release_clause_habit());
        }
    }
}

pub fn enrich_generated(world: &mut World, pack: &Pack) {
    // The nation where each culture is most at home.
    let mut origin: BTreeMap<String, (String, f64)> = BTreeMap::new();
    for np in pack.nations() {
        for n in &np.names.nations {
            let total: f64 = n.heritage.values().sum();
            for (culture, w) in &n.heritage {
                let share = if total > 0.0 { w / total } else { 0.0 };
                let e = origin.entry(culture.clone()).or_insert((n.code.clone(), 0.0));
                if share > e.1 {
                    *e = (n.code.clone(), share);
                }
            }
        }
    }
    let seed = world.meta.seed;
    let second = |kind: &str, id: Id, person: &mut Person| {
        if !person.identity.other_nationalities.is_empty() {
            return;
        }
        let Some(culture) = person.identity.heritage.first() else { return };
        let Some((nation, share)) = origin.get(culture) else { return };
        // Only a culture that clearly belongs to one nation gives a passport.
        if *nation == person.nationality || *share < 0.5 {
            return;
        }
        let mut rng = Rng::new(seed).fork(&format!("db-second-{kind}-{id}"));
        if rng.chance(0.35) {
            person.identity.other_nationalities.push(nation.clone());
        }
    };
    for p in world.players.iter_mut() {
        second("player", p.id, &mut p.person);
    }
    for s in world.staff.iter_mut() {
        second("staff", s.id, &mut s.person);
    }
    world.meta.provenance = Provenance {
        fictional: true,
        source: format!("Generator ({})", pack.info.key),
        source_date: Some(world.meta.start_date),
        database_version: String::new(),
        merged: Vec::new(),
    };
}

/// A readable label for a heritage key such as "west_african".
pub fn heritage_label(key: &str) -> String {
    let words: Vec<String> = key
        .split('_')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect();
    words.join(" ")
}

// ---------------------------------------------------------------- checks

/// Problems in a person's identity: unknown nations or cities, or a
/// national team the person holds no nationality of.
pub fn check_person(world: &World, who: &str, person: &Person) -> Vec<String> {
    let mut out = Vec::new();
    let known = |code: &str| world.nations.is_empty() || world.nations.iter().any(|n| n.code == code);
    for code in &person.identity.other_nationalities {
        if !known(code) {
            out.push(format!("{who} has an unknown nationality {code}"));
        }
        if *code == person.nationality {
            out.push(format!("{who} lists {code} twice"));
        }
    }
    if let Some(n) = &person.identity.international_nation {
        if !person.nationalities().any(|x| x == n) {
            out.push(format!("{who} plays for {n} without its nationality"));
        }
    }
    if let Some(c) = person.identity.birthplace {
        if !world.cities.iter().any(|x| x.id == c) {
            out.push(format!("{who} was born in a missing city {c}"));
        }
    }
    out
}

/// Referential checks for the expanded database, added to `validate`.
pub fn check(world: &World, problems: &mut Vec<String>) {
    let mut ids = std::collections::HashSet::new();
    for n in &world.nations {
        if n.id != 0 && !ids.insert(n.id) {
            problems.push(format!("duplicate nation id {}", n.id));
        }
    }
    let region_ok = |id: Id| world.regions.iter().any(|r| r.id == id);
    let city_ok = |id: Id| world.cities.iter().any(|c| c.id == id);
    for c in &world.cities {
        if let Some(r) = c.region_id {
            if !region_ok(r) {
                problems.push(format!("city {} is in a missing region", c.name));
            }
        }
    }
    for club in &world.clubs {
        if let Some(c) = club.record.city_id {
            if !city_ok(c) {
                problems.push(format!("{} is in a missing city", club.name));
            }
        }
        for l in &club.finances.loans {
            if l.remaining < 0 || l.monthly_repayment < 0 {
                problems.push(format!("{} has a loan with a negative amount", club.name));
            }
        }
    }
    for s in &world.stadiums {
        if s.record.seats > s.capacity {
            problems.push(format!("{} has more seats than capacity", s.name));
        }
        if s.record.expansion_capacity != 0 && s.record.expansion_capacity < s.capacity {
            problems.push(format!("{} can expand to less than its capacity", s.name));
        }
        if let Some(c) = s.record.city_id {
            if !city_ok(c) {
                problems.push(format!("{} is in a missing city", s.name));
            }
        }
    }
    for p in &world.players {
        problems.extend(check_person(world, &format!("player {}", p.id), &p.person));
        if let Some(c) = &p.contract {
            if c.terms.started.is_some_and(|d| d > c.expires) {
                problems.push(format!("player {} has a contract that ends before it starts", p.id));
            }
        }
        if let Some(y) = p.record.youth_club {
            if world.club(y).is_none() {
                problems.push(format!("player {} was trained at a missing club", p.id));
            }
        }
    }
    for s in &world.staff {
        problems.extend(check_person(world, &format!("staff {}", s.id), &s.person));
    }
    depth::check(world, problems);
}

/// Oddities worth a look that do not stop the game, for the editor's
/// validation report.
pub fn soft_checks(world: &World) -> Vec<(crate::editor::Table, String)> {
    depth::soft_checks(world)
}

// ---------------------------------------------------------------- display

/// One line of a background panel.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Fact {
    /// "Identity", "Football" or "Looks".
    pub group: String,
    pub label: String,
    pub value: String,
}

pub(crate) fn fact(out: &mut Vec<Fact>, group: &str, label: &str, value: impl Into<String>) {
    let value = value.into();
    if !value.is_empty() {
        out.push(Fact { group: group.into(), label: label.into(), value });
    }
}

/// Identity, football background and looks for the player screens.
pub fn player_background(world: &World, p: &Player) -> Vec<Fact> {
    let mut out = Vec::new();
    let id = &p.person.identity;
    let opt = |o: &Option<String>| o.clone().unwrap_or_default();
    fact(&mut out, "Identity", "Known as", opt(&id.known_as));
    fact(
        &mut out,
        "Identity",
        "Full name",
        id.legal_name.clone().unwrap_or_else(|| match &id.middle_name {
            Some(m) => format!("{} {m} {}", p.person.first_name, p.person.last_name),
            None => p.person.full_name(),
        }),
    );
    fact(&mut out, "Identity", "Preferred name", opt(&id.preferred_name));
    fact(&mut out, "Identity", "Nickname", opt(&id.nickname));
    let nats: Vec<String> = p.person.nationalities().map(|c| world.nation_name(c)).collect();
    fact(&mut out, "Identity", if nats.len() > 1 { "Nationalities" } else { "Nationality" }, nats.join(", "));
    let place = id.birthplace.and_then(|c| world.cities.iter().find(|x| x.id == c)).map(|c| format!("{}, {}", c.name, world.nation_name(&c.nation)));
    fact(&mut out, "Identity", "Born in", place.unwrap_or_else(|| "Unknown".into()));
    fact(
        &mut out,
        "Identity",
        "Heritage",
        if id.heritage.is_empty() { "Not specified".to_string() } else { id.heritage.iter().map(|h| heritage_label(h)).collect::<Vec<_>>().join(", ") },
    );
    let intl = match &id.international_nation {
        Some(n) => format!("Committed to {}", world.nation_name(n)),
        None => {
            let open: Vec<String> = p.person.nationalities().map(|c| world.nation_name(c)).collect();
            format!("Eligible for {}", open.join(" or "))
        }
    };
    fact(&mut out, "Football", "International", intl);
    if p.caps > 0 || p.record.international_goals > 0 {
        fact(&mut out, "Football", "Caps / goals", format!("{} / {}", p.caps, p.record.international_goals));
    }
    if p.record.youth_caps > 0 {
        fact(&mut out, "Football", "Youth caps / goals", format!("{} / {}", p.record.youth_caps, p.record.youth_goals));
    }
    if let Some(club) = p.club_id.and_then(|c| world.club(c)) {
        fact(&mut out, "Football", "Homegrown", p.homegrown_at(club).label());
    }
    if let Some(y) = p.record.youth_club.and_then(|c| world.club(c)) {
        fact(&mut out, "Football", "Youth club", y.name.clone());
    }
    if let Some(t) = &p.record.trained_in {
        fact(&mut out, "Football", "Trained in", world.nation_name(t));
    }
    if !p.record.preferred_roles.is_empty() {
        let names: Vec<&str> = p.record.preferred_roles.iter().map(|r| r.info().name).collect();
        fact(&mut out, "Football", "Preferred roles", names.join(", "));
    }
    if let Some(c) = &p.contract {
        if let Some(d) = c.terms.started {
            fact(&mut out, "Contract", "Joined", d.to_string());
        }
        if let Some(st) = c.terms.status {
            fact(&mut out, "Contract", "Squad status", crate::talk::negotiate::role_label(st));
        }
        let money = crate::career::market::money;
        let t = &c.terms;
        for (label, v) in [
            ("Appearance bonus", t.appearance_bonus),
            ("Goal bonus", t.goal_bonus),
            ("Assist bonus", t.assist_bonus),
            ("Clean sheet bonus", t.clean_sheet_bonus),
            ("Loyalty bonus", t.loyalty_bonus),
        ] {
            if v > 0 {
                fact(&mut out, "Contract", label, money(v));
            }
        }
        if t.yearly_rise_pct > 0 {
            fact(&mut out, "Contract", "Yearly rise", format!("{}%", t.yearly_rise_pct));
        }
    }
    let a = &p.appearance;
    let d = &a.dna;
    let lab = |x: Option<&'static str>| x.unwrap_or("").to_string();
    fact(&mut out, "Looks", "Skin", format!("Tone {} (shade {})", a.skin_tone, d.skin_shade.max(1)));
    fact(&mut out, "Looks", "Eyes", [d.eye_colour.map(|x| x.label()), d.eye_shape.map(|x| x.label())].iter().flatten().copied().collect::<Vec<_>>().join(", "));
    fact(
        &mut out,
        "Looks",
        "Face",
        [d.face_shape.map(|x| x.label()), d.jaw.map(|x| x.label()), d.chin.map(|x| x.label())]
            .iter()
            .flatten()
            .map(|s| s.to_lowercase())
            .collect::<Vec<_>>()
            .join(", "),
    );
    fact(&mut out, "Looks", "Nose", lab(d.nose.map(|x| x.label())));
    let hair = [d.hair_length.map(|x| x.label().to_lowercase()), d.hair_texture.map(|x| x.label().to_lowercase()), Some(a.hair_colour.to_lowercase())];
    fact(&mut out, "Looks", "Hair", format!("{} ({})", a.hair_style, hair.iter().flatten().cloned().collect::<Vec<_>>().join(", ")));
    let beard = match (d.facial_hair, d.beard_length) {
        (Some(f), Some(l)) => format!("{} ({})", f.label(), l.label().to_lowercase()),
        (Some(f), None) => f.label().to_string(),
        _ => String::new(),
    };
    fact(&mut out, "Looks", "Facial hair", beard);
    if d.muscularity > 0 {
        fact(&mut out, "Looks", "Body", format!("Muscularity {}, body fat {}%", d.muscularity, d.body_fat));
    }
    depth::person_facts(world, &mut out, &p.person, &p.appearance);
    depth::player_facts(world, &mut out, p);
    out
}

/// Club, supporter, finance and stadium details for the club info screen.
pub fn club_background(world: &World, c: &Club) -> Vec<Fact> {
    let mut out = Vec::new();
    let rec = &c.record;
    let money = crate::career::market::money;
    fact(&mut out, "Club", "Registered name", rec.legal_name.clone().unwrap_or_default());
    fact(&mut out, "Club", "Status", rec.status.map(|s| s.label()).unwrap_or(""));
    if let Some(n) = world.nations.iter().find(|n| n.code == c.nation) {
        fact(&mut out, "Club", "Association", n.record.association.clone());
    }
    if let Some(city) = rec.city_id.and_then(|id| world.cities.iter().find(|x| x.id == id)) {
        let pop = city.population_k.map(|k| format!(" (about {k},000 people)")).unwrap_or_default();
        fact(&mut out, "Club", "City", format!("{}{pop}", city.name));
    }
    if rec.youth_importance > 0 {
        fact(&mut out, "Club", "Youth importance", format!("{} / 100", rec.youth_importance));
    }
    let s = &rec.supporters;
    if s.loyalty > 0 {
        fact(&mut out, "Supporters", "Loyalty", format!("{} / 100", s.loyalty));
        fact(&mut out, "Supporters", "Passion", format!("{} / 100", s.passion));
        fact(&mut out, "Supporters", "Patience", format!("{} / 100", s.patience));
    }
    if s.average_attendance > 0 {
        fact(&mut out, "Supporters", "Last season's crowds", format!("{} average, {} to {}", s.average_attendance, s.min_attendance, s.max_attendance));
    }
    let f = &c.finances;
    fact(&mut out, "Money owed", "Total debt", money(f.total_debt()));
    for l in &f.loans {
        fact(
            &mut out,
            "Money owed",
            &format!("Loan from {}", l.lender),
            format!("{} left, {} a month until {}", money(l.remaining), money(l.monthly_repayment), l.ends),
        );
    }
    if let Some(st) = world.stadium(c.stadium_id) {
        let r = &st.record;
        fact(&mut out, "Stadium", "Owner", r.owner.map(|o| o.label()).unwrap_or(""));
        if r.seats > 0 {
            fact(&mut out, "Stadium", "Seated / standing", format!("{} / {}", r.seats, st.standing()));
        }
        if r.expansion_capacity > st.capacity {
            fact(&mut out, "Stadium", "Room to expand to", r.expansion_capacity.to_string());
        }
    }
    depth::club_facts(world, &mut out, c);
    out
}
