//! Regression tests for fog-of-war gating, medical history, masked similarity,
//! and report accuracy.

use fsw_core::career::chronicle::InjuryEntry;
use fsw_core::career::recruit;
use fsw_core::career::scouting::report::{self, SimilarMode};
use fsw_core::career::scouting::opinion;
use fsw_core::career::{self, Career, Seat};
use fsw_core::model::{Attributes, DevelopmentCurve, Id, Player, Position, StaffRole, World};
use fsw_core::{generate, Pack};

fn setup() -> (Pack, World, Career, Id) {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    career::intl::setup(&mut world, &mut career, &pack);
    (pack, world, career, club)
}

fn pmut(world: &mut World, id: Id) -> &mut Player {
    world.players.iter_mut().find(|p| p.id == id).unwrap()
}

fn low_knowledge_target(world: &World, career: &Career, club: Id, outfield: bool) -> Id {
    world
        .players
        .iter()
        .find(|p| {
            p.club_id != Some(club)
                && p.club_id.is_some()
                && ((p.position == Position::GK) != outfield)
                && recruit::knowledge(world, career, p) < recruit::GRADED()
        })
        .map(|p| p.id)
        .expect("a low-knowledge target player")
}

#[test]
fn low_knowledge_full_report_pros_cons_follow_seen_attributes() {
    let (_pack, mut world, career, club) = setup();
    let pid = low_knowledge_target(&world, &career, club, true);
    {
        let p = pmut(&mut world, pid);
        // Set all outfield stats to 60 so raw attributes have ZERO >= 62 entries,
        // while low-knowledge hash fog lifts some seen attributes above 62.
        let vals = vec![60u8; Attributes::NAMES.len()];
        p.attributes = Attributes::from_values(&vals);
    }

    let p = world.player(pid).unwrap();
    let k = recruit::knowledge(&world, &career, p);
    assert!(k < recruit::KNOWN(), "must be under fog (k={k})");

    let seen = recruit::seen_attributes(&world, &career, p).values();
    let relevant = |n: &str| !Attributes::is_goalkeeping(n) && n != "aggression";
    let mut by_seen: Vec<(&str, u8)> = Attributes::NAMES
        .iter()
        .zip(seen)
        .filter(|(n, _)| relevant(n))
        .map(|(n, v)| (*n, v))
        .collect();
    by_seen.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let say = 1 + usize::from(k >= 40) + usize::from(k >= recruit::KNOWN());
    let expected_strong: Vec<String> = by_seen
        .iter()
        .filter(|(_, v)| *v >= 62)
        .take(say)
        .map(|(n, _)| format!("Strong {}", n.replace('_', " ")))
        .collect();
    assert!(!expected_strong.is_empty(), "fog should push at least one attribute >= 62");

    let full = recruit::full_report(&world, &career, pid).unwrap();
    let actual_strong: Vec<String> = full.pros.iter().filter(|s| s.starts_with("Strong ")).cloned().collect();
    assert_eq!(actual_strong, expected_strong, "pros must derive from seen_attributes rather than raw p.attributes");
}

#[test]
fn adaptation_and_projection_are_gated_by_knowledge_and_personality_layer() {
    let (_pack, mut world, mut career, club) = setup();
    let pid = low_knowledge_target(&world, &career, club, true);
    career.recruit.knowledge.remove(&pid);
    career.scouting.opinions.retain(|o| o.player != pid);
    assert!(recruit::knowledge(&world, &career, world.player(pid).unwrap()) < recruit::GRADED());

    pmut(&mut world, pid).hidden.personality.adaptability = 10;
    pmut(&mut world, pid).hidden.personality.professionalism = 10;
    let low_a = report::deep(&world, &career, pid).unwrap();

    pmut(&mut world, pid).hidden.personality.adaptability = 95;
    pmut(&mut world, pid).hidden.personality.professionalism = 95;
    let low_b = report::deep(&world, &career, pid).unwrap();

    assert!(low_a.projection.is_empty(), "projection must be empty at low knowledge without an opinion");
    assert_eq!(low_a.adaptation.chance, low_b.adaptation.chance, "adaptation chance must not leak hidden adaptability below Layer 1");
    assert_eq!(low_a.adaptation.lines, low_b.adaptation.lines, "adaptation lines must not leak hidden adaptability below Layer 1");
    assert!(
        low_a.adaptation.lines.iter().any(|l| l.contains("Scout his character further")),
        "unrevealed adaptation should explain why character is omitted"
    );

    // Unlock Layer 1 (knowledge >= 50%).
    career.recruit.knowledge.insert(pid, 60);
    pmut(&mut world, pid).hidden.personality.adaptability = 10;
    pmut(&mut world, pid).hidden.personality.professionalism = 10;
    let known_lo = report::deep(&world, &career, pid).unwrap();

    pmut(&mut world, pid).hidden.personality.adaptability = 95;
    pmut(&mut world, pid).hidden.personality.professionalism = 95;
    let known_hi = report::deep(&world, &career, pid).unwrap();

    assert!(!known_lo.projection.is_empty(), "projection populates once graded/known");
    assert!(known_hi.adaptation.chance > known_lo.adaptation.chance, "Layer 1 unlocks real adaptability effect");
    assert!(known_lo.adaptation.lines.iter().any(|l| l.contains("Finds change hard")));
    assert!(known_hi.adaptation.lines.iter().any(|l| l.contains("Adapts easily")));
}

#[test]
fn opinion_note_gates_development_curve_until_potential_shows() {
    let (_pack, mut world, mut career, club) = setup();
    let scout = world
        .club_staff(club)
        .find(|s| matches!(s.role, StaffRole::Scout | StaffRole::ChiefScout))
        .unwrap()
        .id;
    let pid = world
        .players
        .iter()
        .find(|p| {
            p.club_id != Some(club)
                && p.club_id.is_some()
                && world.age(&p.person) <= 23
                && recruit::knowledge(&world, &career, p) < recruit::POTENTIAL_SHOWS()
        })
        .unwrap()
        .id;

    pmut(&mut world, pid).hidden.development_curve = DevelopmentCurve::LateBloomer;
    career.recruit.knowledge.insert(pid, 20);
    let p_low = world.player(pid).unwrap().clone();
    let o_low = opinion::form(&world, &mut career, Some(scout), &p_low, false, &[]);
    assert!(
        !o_low.note.contains("best years may still be ahead"),
        "development curve hint leaked below POTENTIAL_SHOWS: {}",
        o_low.note
    );

    career.recruit.knowledge.insert(pid, 65);
    let p_hi = world.player(pid).unwrap().clone();
    let o_hi = opinion::form(&world, &mut career, Some(scout), &p_hi, false, &[]);
    assert!(
        o_hi.note.contains("best years may still be ahead"),
        "development curve hint should appear once knowledge >= POTENTIAL_SHOWS: {}",
        o_hi.note
    );
}

#[test]
fn data_metrics_use_seen_attributes_when_under_fog() {
    let (_pack, mut world, mut career, club) = setup();
    let pid = low_knowledge_target(&world, &career, club, true);
    let comp_id = world.club(world.player(pid).unwrap().club_id.unwrap()).unwrap().competition_id;
    // Grant the data pack for that league without increasing player knowledge.
    career.scouting.packs.push((comp_id, career.season.year));
    // Ensure 0 season minutes so metrics rely on attribute estimates.
    for m in career.season.stats.values_mut() {
        m.remove(&pid);
    }

    // Make raw attributes uniform enough that seen_attributes differs from raw.
    {
        let p = pmut(&mut world, pid);
        let vals = vec![60u8; Attributes::NAMES.len()];
        p.attributes = Attributes::from_values(&vals);
    }

    let p = world.player(pid).unwrap();
    let k = recruit::knowledge(&world, &career, p);
    assert!(k < recruit::KNOWN());
    let seen = recruit::seen_attributes(&world, &career, p);
    assert_ne!(seen.values(), p.attributes.values(), "fog should shift at least one attribute");

    let deep = report::deep(&world, &career, pid).unwrap();
    assert!(deep.data.available);
    assert!(!deep.data.metrics.is_empty());

    let (_, _, raw_m) = report::metrics_of(&career, p);
    let mut p_seen = p.clone();
    p_seen.attributes = seen;
    let (_, _, seen_m) = report::metrics_of(&career, &p_seen);

    for (actual, (_, _, exp_seen, _)) in deep.data.metrics.iter().zip(seen_m.iter()) {
        assert!((actual.value - exp_seen).abs() < 1e-6, "metric {} must match seen_attributes", actual.key);
    }
    let differs_from_raw = deep
        .data
        .metrics
        .iter()
        .zip(raw_m.iter())
        .any(|(actual, (_, _, raw_v, _))| (actual.value - raw_v).abs() > 1e-4);
    assert!(differs_from_raw, "data metrics should reflect fogged seen_attributes rather than exact raw attributes");
}

#[test]
fn similar_masked_cosine_ignores_irrelevant_attributes() {
    let (_pack, mut world, mut career, club) = setup();
    let pid = world
        .players
        .iter()
        .find(|p| p.club_id == Some(club) && p.position != Position::GK)
        .unwrap()
        .id;
    // Give full knowledge on the target so seen_attributes == p.attributes,
    // isolating the cosine similarity math from fog noise.
    career.recruit.knowledge.insert(pid, 100);

    let set_gk_attrs = |w: &mut World, val: u8| {
        let p = pmut(w, pid);
        let mut vals = p.attributes.values();
        for (i, n) in Attributes::NAMES.iter().enumerate() {
            if Attributes::is_goalkeeping(n) {
                vals[i] = val;
            }
        }
        p.attributes = Attributes::from_values(&vals);
    };

    set_gk_attrs(&mut world, 1);
    let sim_low: Vec<Id> = report::similar(&world, &career, pid, SimilarMode::Any).unwrap().into_iter().map(|r| r.player.id).collect();
    assert!(!sim_low.is_empty());

    set_gk_attrs(&mut world, 99);
    let sim_high: Vec<Id> = report::similar(&world, &career, pid, SimilarMode::Any).unwrap().into_iter().map(|r| r.player.id).collect();

    assert_eq!(sim_low, sim_high, "mutating GK attributes on an outfielder must not distort masked cosine similarity");
}

#[test]
fn medical_injured_days_tracks_career_total_not_only_active_injury() {
    let (_pack, world, mut career, club) = setup();
    let pid = world.players.iter().find(|p| p.club_id == Some(club)).unwrap().id;
    let comp_id = world.club(club).unwrap().competition_id;
    career.chronicle.injuries.retain(|i| i.player_id != pid);
    career.players.entry(pid).or_default().injury_days = 0;

    career.chronicle.injuries.push(InjuryEntry {
        player_id: pid,
        club_id: club,
        date: career.date.add_days(-120),
        days: 21,
        competition_id: comp_id,
    });
    career.chronicle.injuries.push(InjuryEntry {
        player_id: pid,
        club_id: club,
        date: career.date.add_days(-45),
        days: 35,
        competition_id: comp_id,
    });

    let fit_rep = report::deep(&world, &career, pid).unwrap();
    assert_eq!(fit_rep.medical.injured_days, 56, "fit player with history should report total career days out");
    assert!(!fit_rep.medical.summary.contains("Injured now"), "fit player should not say Injured now");

    career.players.entry(pid).or_default().injury_days = 10;
    let inj_rep = report::deep(&world, &career, pid).unwrap();
    assert_eq!(inj_rep.medical.injured_days, 56, "career total stays >= active days");
    assert!(
        inj_rep.medical.summary.contains("Injured now: about 10 more days."),
        "active injury summary should report remaining days, got: {}",
        inj_rep.medical.summary
    );
}

#[test]
fn radar_does_not_leak_hidden_potential_at_low_knowledge() {
    let (_pack, mut world, mut career, club) = setup();
    let my_comp = world.club(club).unwrap().competition_id;
    let pid = world
        .players
        .iter()
        .find(|p| {
            p.club_id.is_some_and(|cid| cid != club && world.club(cid).is_some_and(|c| c.competition_id != my_comp))
                && p.loan.is_none()
                && world.age(&p.person) <= 21
        })
        .unwrap()
        .id;

    {
        let p = pmut(&mut world, pid);
        p.ability = 35;
        p.hidden.potential = 96;
        if let Some(c) = p.contract.as_mut() {
            c.expires = career.date.add_days(60);
        }
    }

    career.recruit.knowledge.insert(pid, 15);
    let k = recruit::knowledge(&world, &career, world.player(pid).unwrap());
    assert!((10..recruit::POTENTIAL_SHOWS()).contains(&k), "k={k}");
    let rows = report::radar(&world, &career);
    assert!(
        !rows.iter().any(|r| r.player.id == pid),
        "radar must not surface a low-ability youngster purely from unrevealed hidden potential at k={k}"
    );
}
