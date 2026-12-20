//! Phase 1 AI parity tests:
//! - AI squad registration enforcement (25-man limit, homegrown minimum, foreign
//!   cap, GK protection, matchday exclusion, club-switch promotion) & transfer
//!   registration-fit scoring.
//! - AI fatigue, jadedness, sharpness, match-day penalties, squad rotation,
//!   daily decay + training-ground knocks (with medical sync), summer reset,
//!   and legacy save deserialization.

use fsw_core::career::extra::medical;
use fsw_core::career::extra::registration::{self, Registration};
use fsw_core::career::sheets;
use fsw_core::career::training::{self, Freshness};
use fsw_core::career::view;
use fsw_core::career::{self, Career, PlayerState, Seat};
use fsw_core::date::Date;
use fsw_core::matchsim::{MatchOutcome, PlayerMatchStats, TeamStats};
use fsw_core::model::{Id, Player, Position, SquadRole, World};
use fsw_core::{generate, Pack};
use serde_json::json;

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn pick_ai_club(world: &World, career: &Career, tier: u8) -> Id {
    world
        .clubs
        .iter()
        .find(|c| c.tier == tier && c.id != career.club_id)
        .expect("ai club exists")
        .id
}

fn clone_senior_player(template: &Player, new_id: Id, club: Id, pos: Position, ability: u8, nation: &str, hg_nation: Option<&str>, birth: Date) -> Player {
    let mut p = template.clone();
    p.id = new_id;
    p.club_id = Some(club);
    p.loan = None;
    p.squad = SquadRole::Senior;
    p.position = pos;
    p.ability = ability;
    p.person.birth_date = birth;
    p.person.nationality = nation.to_string();
    p.person.identity = Default::default();
    p.record.youth_club = None;
    p.record.trained_in = hg_nation.map(|s| s.to_string());
    p
}

#[test]
fn ai_registration_enforces_limits_excludes_from_sheet_and_protects_sole_gk() {
    let (_pack, mut world, mut c) = setup(201, 1);
    let ai_club = pick_ai_club(&world, &c, 1);
    let nation = world.club_nation(ai_club).to_string();
    let template = world.squad(ai_club).next().unwrap().clone();
    let next_id_base = world.players.iter().map(|p| p.id).max().unwrap_or(10_000) + 100;

    // Replace AI club's senior squad with a controlled 28-man over-21 roster:
    // 1 weak sole senior GK (ability 55), 10 homegrown seniors (75..84),
    // and 17 non-homegrown seniors (50..66) -> 3 players must be left out to hit 25.
    world.players.retain(|p| p.club_id != Some(ai_club));
    let adult_birth = Date::new(c.date.year - 25, 3, 15);
    let sole_gk_id = next_id_base;
    world.players.push(clone_senior_player(&template, sole_gk_id, ai_club, Position::GK, 55, &nation, Some(&nation), adult_birth));
    for i in 0..10u32 {
        let pos = match i % 4 {
            0 => Position::CB,
            1 => Position::CM,
            2 => Position::LW,
            _ => Position::ST,
        };
        world.players.push(clone_senior_player(
            &template,
            next_id_base + 1 + i,
            ai_club,
            pos,
            75 + i as u8,
            &nation,
            Some(&nation),
            adult_birth,
        ));
    }
    let mut weakest_ids = Vec::new();
    for i in 0..17u32 {
        let id = next_id_base + 20 + i;
        let ability = 50 + i as u8;
        if i < 3 {
            weakest_ids.push(id);
        }
        let pos = match i % 5 {
            0 => Position::CB,
            1 => Position::LB,
            2 => Position::RB,
            3 => Position::CM,
            _ => Position::RW,
        };
        world.players.push(clone_senior_player(&template, id, ai_club, pos, ability, "ESP", Some("ESP"), adult_birth));
    }

    registration::sync_ai_registrations(&world, &mut c);

    assert!(registration::problem_for(&world, &c, ai_club).is_none(), "AI club squad must satisfy registration rules");
    let count = registration::count_club(&world, &c, ai_club);
    assert_eq!(count.registered, 25, "AI club must register exactly 25 senior players");
    assert!(registration::eligible(&c, sole_gk_id), "sole senior GK must be protected from omission");
    for wid in &weakest_ids {
        assert!(c.extra.registration.ai_left_out.contains(wid), "weakest surplus player {wid} should be left out");
        assert!(!registration::eligible(&c, *wid));
        assert!(!sheets::available(&c, *wid));
    }

    let sheet = sheets::build_sheet(&world, &c, ai_club, false);
    for wid in &weakest_ids {
        assert!(
            !sheet.starters.iter().chain(sheet.bench.iter()).any(|p| p.id == *wid),
            "unregistered AI player {wid} must never appear on a matchday sheet"
        );
    }

    // Club switch: reset_club preserves ai_left_out; take_over_club promotes
    // the newly joined club's exclusions into left_out cleanly.
    let ai_left_before = c.extra.registration.ai_left_out.len();
    registration::reset_club(&mut c);
    assert_eq!(c.extra.registration.ai_left_out.len(), ai_left_before, "reset_club must not wipe AI registration lists");
    assert!(c.extra.registration.ai_synced_day.is_none());

    c.club_id = ai_club;
    registration::take_over_club(&world, &mut c);
    for wid in &weakest_ids {
        assert!(c.extra.registration.left_out.contains(wid), "take_over_club should promote AI club exclusions into user left_out");
        assert!(!c.extra.registration.ai_left_out.contains(wid));
    }
    assert!(registration::problem(&world, &c).is_none(), "promoted user club registration must remain legal");
}

#[test]
fn ai_registration_fit_blocks_foreign_at_cap_and_rewards_homegrown_and_u21() {
    let (_pack, mut world, mut c) = setup(202, 1);
    let ai_club = pick_ai_club(&world, &c, 1);
    let comp_id = world.club(ai_club).unwrap().competition_id;
    let nation = world.club_nation(ai_club).to_string();
    let template = world.squad(ai_club).next().unwrap().clone();
    let next_id_base = world.players.iter().map(|p| p.id).max().unwrap_or(10_000) + 200;

    // Impose a strict 3-foreign-player cap and 8-homegrown minimum on the AI club's league.
    if let Some(comp) = world.competitions.iter_mut().find(|k| k.id == comp_id) {
        comp.record.rules.foreign_limit = Some(3);
        comp.record.rules.squad_limit = Some(25);
        comp.record.rules.homegrown_min = Some(8);
    }

    // Build an AI squad with 3 foreign players (ability 70), 5 homegrown (short by 3 -> lost = 3, room = 22),
    // and 14 domestic non-homegrown players (total registered = 22, at squad cap and at foreign cap).
    world.players.retain(|p| p.club_id != Some(ai_club));
    let adult = Date::new(c.date.year - 25, 4, 10);
    for i in 0..3u32 {
        world.players.push(clone_senior_player(&template, next_id_base + i, ai_club, Position::CM, 70, "BRA", Some("BRA"), adult));
    }
    for i in 0..5u32 {
        world.players.push(clone_senior_player(&template, next_id_base + 10 + i, ai_club, Position::CB, 72, &nation, Some(&nation), adult));
    }
    for i in 0..14u32 {
        world.players.push(clone_senior_player(&template, next_id_base + 20 + i, ai_club, Position::ST, 71, &nation, Some("FRA"), adult));
    }
    registration::sync_ai_registrations(&world, &mut c);

    // 1) Over-21 foreign target who is NOT a clear upgrade over ability 70 (72 <= 70 + 3) -> blocked (None).
    let foreign_avg = clone_senior_player(&template, next_id_base + 90, 999_999, Position::CM, 72, "ARG", Some("ARG"), adult);
    assert!(
        registration::registration_fit(&world, &c, ai_club, &foreign_avg).is_none(),
        "non-upgrade foreign target must be blocked when foreign cap is full"
    );

    // 2) Over-21 foreign star who clearly upgrades (> 70 + 3) -> allowed, though penalized.
    let foreign_star = clone_senior_player(&template, next_id_base + 91, 999_999, Position::CM, 80, "ARG", Some("ARG"), adult);
    assert!(
        registration::registration_fit(&world, &c, ai_club, &foreign_star).is_some(),
        "clear foreign upgrade should remain signable"
    );

    // 3) U21 foreign talent -> exempt from cap and receives a positive bonus.
    let youth_birth = Date::new(c.date.year - 19, 6, 1);
    let foreign_u21 = clone_senior_player(&template, next_id_base + 92, 999_999, Position::CM, 68, "ARG", Some("ARG"), youth_birth);
    let u21_fit = registration::registration_fit(&world, &c, ai_club, &foreign_u21).expect("U21 foreign player is exempt");
    assert!(u21_fit > 0.0, "U21 signing should get positive registration fit when club is tight on quotas");

    // 4) Homegrown target when short of homegrown_min gets strong bonus; domestic non-HG gets penalized.
    let hg_target = clone_senior_player(&template, next_id_base + 93, 999_999, Position::CB, 72, &nation, Some(&nation), adult);
    let non_hg_dom = clone_senior_player(&template, next_id_base + 94, 999_999, Position::CB, 72, &nation, Some("FRA"), adult);
    let hg_fit = registration::registration_fit(&world, &c, ai_club, &hg_target).unwrap();
    let non_hg_fit = registration::registration_fit(&world, &c, ai_club, &non_hg_dom).unwrap();
    assert!(hg_fit > 2.5, "homegrown target should be valued highly when short of quota, got {hg_fit}");
    assert!(non_hg_fit < 0.0, "non-homegrown target at squeezed squad cap should be penalized, got {non_hg_fit}");
}

#[test]
fn ai_fatigue_accumulates_penalizes_match_sheet_and_rotates_jaded_starter() {
    let (_pack, mut world, mut c) = setup(203, 1);
    let ai_club = pick_ai_club(&world, &c, 1);
    if let Some(cs) = c.clubs.get_mut(&ai_club) {
        cs.tactic.formation = "4-3-3".into();
    }
    let sheet = sheets::build_sheet(&world, &c, ai_club, false);
    let star_id = sheet
        .starters
        .iter()
        .find(|p| p.natural_position == Position::ST)
        .or_else(|| sheet.starters.iter().find(|p| p.natural_position != Position::GK))
        .expect("outfield starter")
        .id;
    let outsider_id = world.squad(c.club_id).next().unwrap().id;

    let make_outcome = |ids: &[Id]| MatchOutcome {
        home_goals: 1,
        away_goals: 0,
        extra_time: false,
        penalties: None,
        events: vec![],
        stats: [TeamStats::default(), TeamStats::default()],
        players: ids
            .iter()
            .map(|&id| PlayerMatchStats {
                id,
                team: 0,
                minutes: 90,
                rating: 7.0,
                goals: 0,
                assists: 0,
                yellow: 0,
                red: false,
                injury_days: None,
                condition_after: 0.78,
            })
            .collect(),
        replay: None,
        analysis: None,
        pds: vec![],
        notes: vec![],
        sub_clashes: vec![],
    };

    // Match 1: star plays 90 mins; outsider (different club) is also in outcome.players and must be ignored.
    c.players.entry(star_id).or_default().sharpness = 0.6;
    let outcome1 = make_outcome(&[star_id, outsider_id]);
    training::ai_after_match(&mut c, &sheet, &outcome1);

    let j1 = training::player_jaded(&c, star_id);
    assert!(j1 > 0.0, "AI starter should gain jadedness after 90 minutes");
    assert!(training::player_sharpness(&c, star_id) > 0.8, "AI starter should gain match sharpness");
    assert_eq!(c.players.get(&star_id).unwrap().last_match, Some(c.date));
    assert_eq!(training::player_jaded(&c, outsider_id), 0.0, "ai_after_match must ignore players not on sheet");

    // Match 2 two days later (congested): should add strictly more jadedness than Match 1.
    c.date = c.date.add_days(2);
    training::ai_after_match(&mut c, &sheet, &outcome1);
    let j2 = training::player_jaded(&c, star_id);
    assert!(j2 - j1 > j1 * 1.2, "congested fixture should add congestion bonus jadedness: j1={j1}, j2={j2}");

    // Match-day effects: compare fresh/sharp sheet vs jaded/rusty sheet for the AI club.
    let mut fresh_sheet = sheets::build_sheet(&world, &c, ai_club, false);
    {
        let s = c.players.entry(star_id).or_default();
        s.jaded = 0.0;
        s.sharpness = 1.0;
    }
    training::match_effects(&world, &c, &mut fresh_sheet);
    let fresh_star = fresh_sheet.starters.iter().find(|p| p.id == star_id).unwrap().attributes.clone();

    let mut fatigued_sheet = sheets::build_sheet(&world, &c, ai_club, false);
    {
        let s = c.players.entry(star_id).or_default();
        s.jaded = 0.95;
        s.sharpness = 0.35;
    }
    training::match_effects(&world, &c, &mut fatigued_sheet);
    let fatigued_star = fatigued_sheet.starters.iter().find(|p| p.id == star_id).unwrap().attributes.clone();
    assert!(
        fatigued_star.stamina < fresh_star.stamina
            || fatigued_star.work_rate < fresh_star.work_rate
            || fatigued_star.acceleration < fresh_star.acceleration,
        "jaded AI player must suffer match-day physical/jadedness penalty"
    );
    assert!(
        fatigued_star.composure < fresh_star.composure
            || fatigued_star.passing < fresh_star.passing
            || fatigued_star.first_touch < fresh_star.first_touch,
        "rusty AI player must suffer match-day sharpness penalty"
    );

    // Opponent squad view exposes real freshness tag.
    let rows = view::squad(&world, &c, ai_club);
    let star_row = rows.iter().find(|r| r.id == star_id).expect("star in squad view");
    assert_eq!(star_row.freshness, Freshness::Jaded, "opponent squad view should show Jaded freshness");

    // Squad rotation: when a starter is fresh, he starts ahead of a slightly
    // weaker deputy; when heavily jaded, build_sheet rotates the fresh deputy in.
    let star_pos = world.player(star_id).unwrap().position;
    let star_ability = world.player(star_id).unwrap().ability;
    let deputy_id = world.players.iter().map(|p| p.id).max().unwrap_or(10_000) + 500;
    let mut deputy = world.player(star_id).unwrap().clone();
    deputy.id = deputy_id;
    deputy.position = star_pos;
    deputy.ability = star_ability.saturating_sub(2);
    deputy.attributes.finishing = deputy.attributes.finishing.saturating_sub(3);
    deputy.attributes.off_ball = deputy.attributes.off_ball.saturating_sub(3);
    deputy.attributes.composure = deputy.attributes.composure.saturating_sub(3);
    deputy.attributes.passing = deputy.attributes.passing.saturating_sub(3);
    deputy.attributes.pace = deputy.attributes.pace.saturating_sub(3);
    deputy.attributes.dribbling = deputy.attributes.dribbling.saturating_sub(3);
    deputy.attributes.tackling = deputy.attributes.tackling.saturating_sub(3);
    deputy.attributes.positioning = deputy.attributes.positioning.saturating_sub(3);
    world.players.push(deputy);
    {
        let s = c.players.entry(star_id).or_default();
        s.condition = 1.0;
        s.jaded = 0.0;
        let d = c.players.entry(deputy_id).or_default();
        d.condition = 1.0;
        d.jaded = 0.0;
    }
    let baseline = sheets::build_sheet(&world, &c, ai_club, false);
    assert!(baseline.starters.iter().any(|p| p.id == star_id), "fresh starter should start");

    {
        let s = c.players.entry(star_id).or_default();
        s.condition = 0.78;
        s.jaded = 0.98;
    }
    let rotated = sheets::build_sheet(&world, &c, ai_club, false);
    assert!(
        rotated.starters.iter().any(|p| p.id == deputy_id),
        "AI manager should rotate fresh deputy into starting XI ahead of heavily jaded starter"
    );
    assert!(
        !rotated.starters.iter().any(|p| p.id == star_id) || !baseline.starters.iter().any(|p| p.id == deputy_id),
        "jadedness should cause rotation relative to fresh baseline"
    );
}

#[test]
fn ai_daily_decays_jadedness_produces_training_knocks_and_summer_resets() {
    let (_pack, mut world, mut c) = setup(204, 1);
    let ai_club = pick_ai_club(&world, &c, 1);
    let ai_seniors: Vec<Id> = world.squad(ai_club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    assert!(!ai_seniors.is_empty());

    // Ensure training state belongs to user's club so ai_daily runs on ai_club.
    training::ensure(&world, &mut c);

    // 1) Daily decay on a quiet weekday.
    let first = ai_seniors[0];
    {
        let s = c.players.entry(first).or_default();
        s.jaded = 0.60;
        s.sharpness = 0.90;
    }
    c.date = Date::new(c.date.year, 9, 1).next_weekday(1); // Tuesday in September
    c.season.fixtures.clear();
    training::ai_daily(&world, &mut c);
    assert!(training::player_jaded(&c, first) < 0.60, "ai_daily should decay jadedness");
    assert!(training::player_sharpness(&c, first) < 0.90, "ai_daily should drift sharpness on non-match days");

    // 2) Overloaded, tired, injury-prone AI seniors pick up training knocks that medical::sync diagnoses.
    for p in world.players.iter_mut().filter(|p| p.club_id == Some(ai_club) && p.squad == SquadRole::Senior) {
        p.hidden.injury_proneness = 95;
        let s = c.players.entry(p.id).or_default();
        s.condition = 0.45;
        s.jaded = 0.90;
        s.injury_days = 0;
    }
    let mut injured_id = None;
    for day_offset in 0..30 {
        let d = Date::new(c.date.year, 10, 1).add_days(day_offset);
        if d.weekday() >= 5 {
            continue;
        }
        c.date = d;
        training::ai_daily(&world, &mut c);
        if let Some(&id) = ai_seniors.iter().find(|id| c.players.get(id).is_some_and(|s| s.injury_days > 0)) {
            injured_id = Some(id);
            break;
        }
    }
    let injured_id = injured_id.expect("overloaded AI seniors should suffer at least one training knock over a month");
    medical::sync(&world, &mut c);
    assert!(
        medical::describe(&c, injured_id).is_some(),
        "AI training injury should receive a medical diagnosis via medical::sync"
    );

    // 3) Returning fit AI player with low sharpness rebuilds training sharpness toward 0.50 on active weekdays.
    {
        let s = c.players.entry(first).or_default();
        s.injury_days = 0;
        s.sharpness = 0.25;
        s.last_match = None;
    }
    c.date = Date::new(c.date.year, 9, 1).next_weekday(2); // Wednesday
    training::ai_daily(&world, &mut c);
    let rebuilt = training::player_sharpness(&c, first);
    assert!(rebuilt > 0.25 && rebuilt <= 0.50, "fit returning AI player should rebuild training sharpness toward 0.50, got {rebuilt}");

    // 4) Summer rollover freshens AI players just like user-club players.
    {
        let s = c.players.entry(first).or_default();
        s.jaded = 0.85;
        s.sharpness = 0.95;
    }
    training::new_season(&mut c);
    let s = c.players.get(&first).unwrap();
    assert!(s.jaded <= training::jaded::TIRING_FROM() * 0.5 + 1e-5, "summer reset must clear AI jadedness");
    assert!(s.sharpness <= 0.75 + 1e-5, "summer reset must trim AI match sharpness");

    // 5) Once sacked, the former club is handled by AI daily training rather than stale user training.
    let former_player = world.squad(c.club_id).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    c.sacked = true;
    {
        let s = c.players.entry(former_player).or_default();
        s.jaded = 0.70;
        s.sharpness = 0.88;
        s.injury_days = 0;
    }
    c.date = Date::new(c.date.year, 9, 1).next_weekday(3); // Thursday
    training::daily(&mut world, &mut c);
    assert!(
        training::player_jaded(&c, former_player) < 0.70,
        "sacked user's former club should fall back to AI daily training"
    );
}

#[test]
fn ai_registration_never_drops_weak_homegrown_over_strong_non_homegrown_when_at_minimum() {
    let (_pack, mut world, mut c) = setup(205, 1);
    let ai_club = pick_ai_club(&world, &c, 1);
    let nation = world.club_nation(ai_club).to_string();
    let template = world.squad(ai_club).next().unwrap().clone();
    let next_id_base = world.players.iter().map(|p| p.id).max().unwrap_or(10_000) + 800;

    // 6 homegrown players (short of 8 -> lost = 2, room = 23), including one weak long-injured HG (ability 42),
    // plus 18 high-ability non-homegrown players (82..99) -> total 24 > room 23.
    // Must drop the weakest non-homegrown (ability 82), NOT the weak homegrown player!
    world.players.retain(|p| p.club_id != Some(ai_club));
    let adult = Date::new(c.date.year - 25, 2, 12);
    let weak_hg_id = next_id_base;
    world.players.push(clone_senior_player(&template, weak_hg_id, ai_club, Position::CM, 42, &nation, Some(&nation), adult));
    c.players.entry(weak_hg_id).or_default().injury_days = 90;
    for i in 1..6u32 {
        world.players.push(clone_senior_player(&template, next_id_base + i, ai_club, Position::CB, 78, &nation, Some(&nation), adult));
    }
    let weakest_non_hg_id = next_id_base + 20;
    for i in 0..18u32 {
        let pos = if i == 0 { Position::CM } else if i == 1 { Position::GK } else { Position::ST };
        world.players.push(clone_senior_player(
            &template,
            next_id_base + 20 + i,
            ai_club,
            pos,
            (82 + i as u8).min(99),
            "ESP",
            Some("ESP"),
            adult,
        ));
    }

    registration::sync_ai_registrations(&world, &mut c);
    assert!(registration::problem_for(&world, &c, ai_club).is_none(), "squad must become legal");
    assert!(registration::eligible(&c, weak_hg_id), "weak homegrown player must not be dropped when at/below homegrown_min");
    assert!(!registration::eligible(&c, weakest_non_hg_id), "weakest non-homegrown player should be dropped to free a real slot");
}

#[test]
fn legacy_registration_and_player_state_deserialize_with_defaults() {
    let reg: Registration = serde_json::from_value(json!({
        "left_out": [42],
        "appeals": {},
        "appeals_year": 2025
    }))
    .expect("legacy Registration JSON deserializes");
    assert!(reg.left_out.contains(&42));
    assert!(reg.ai_left_out.is_empty());
    assert!(reg.ai_synced_day.is_none());

    let ps: PlayerState = serde_json::from_value(json!({
        "condition": 0.92,
        "injury_days": 0,
        "suspended": 0,
        "yellows": 1,
        "apps": 5,
        "goals": 2,
        "assists": 1,
        "rating_sum": 35.0,
        "minutes": 450
    }))
    .expect("legacy PlayerState JSON deserializes");
    assert_eq!(ps.jaded, 0.0);
    assert!((ps.sharpness - 0.85).abs() < 1e-6);
    assert!(ps.last_match.is_none());
}
