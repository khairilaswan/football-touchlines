use std::collections::BTreeMap;

use fsw_core::career::bench::{staff_on_bench_for_club, staff_station};
use fsw_core::career::duties::{self, profile, squad, Change, Duty, Guardrails, Holder, Limits};
use fsw_core::career::{self, live, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::generate;
use fsw_core::model::{StaffRole, World};
use fsw_core::pack::Pack;

fn setup(seed: u64) -> (Pack, World, career::Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, career)
}

#[test]
fn ft14_1_bench_staff_stations_and_match_visuals() {
    let (pack, mut world, mut c) = setup(1401);
    assert_eq!(staff_station(StaffRole::AssistantManager), "assistant");
    assert_eq!(staff_station(StaffRole::HeadPhysio), "physio");
    assert_eq!(staff_station(StaffRole::Physio), "physio");
    assert_eq!(staff_station(StaffRole::HeadPerformanceAnalyst), "analyst");
    assert_eq!(staff_station(StaffRole::Analyst), "analyst");
    assert_eq!(staff_station(StaffRole::Coach), "coach");
    assert_eq!(staff_station(StaffRole::GoalkeepingCoach), "coach");

    let bench = staff_on_bench_for_club(&world, c.club_id);
    assert!(!bench.is_empty(), "top-tier club should have bench staff");

    c.extra.preseason.auto = false;
    let mut reached = false;
    for _ in 0..80 {
        if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            reached = true;
            break;
        }
    }
    assert!(reached, "expected to reach a match day");
    // One of our players once played for today's opponents.
    let (_, start) = live::start(&world, &c).unwrap();
    let (ours, theirs) = if start.home.club_id == c.club_id { (&start.home, &start.away) } else { (&start.away, &start.home) };
    let old_boy = ours.starters[9].id;
    let spell: career::PastSeason = serde_json::from_value(serde_json::json!({
        "year": 2020, "club_id": theirs.club_id, "apps": 12, "goals": 3, "assists": 1, "average_rating": 6.9
    }))
    .unwrap();
    c.player_history.entry(old_boy).or_default().push(spell);
    let (_, start) = live::start(&world, &c).unwrap();
    let visuals = start.visuals.expect("live::start should populate MatchVisuals");
    assert!(visuals.returning.contains(&old_boy));
    // The daylight of the match follows from its day and its place.
    assert_eq!(visuals.date, Some(c.date));
    let place = visuals.place.as_ref().expect("an English ground is on the map");
    assert_eq!(place.nation, "ENG");
    assert!((49.0..56.5).contains(&place.latitude) && (-6.5..2.5).contains(&place.longitude));
    assert_eq!(visuals.supporter_nations, Some([start.home.club_id, start.away.club_id].map(|id| world.club_nation(id).to_owned())));
    let mut old = serde_json::to_value(&visuals).unwrap();
    old.as_object_mut().unwrap().remove("supporter_nations");
    assert!(serde_json::from_value::<career::MatchVisuals>(old).unwrap().supporter_nations.is_none());
    // Shirts and boards carry the same companies as the studio's flat kits.
    use fsw_core::studio::{kit_plan, Place, Target};
    let brands = visuals.brands.expect("live::start should name the kit makers and sponsors");
    for (sheet, brand) in [&start.home, &start.away].into_iter().zip(&brands) {
        let club = world.club(sheet.club_id).unwrap();
        assert_eq!((&brand.code, &brand.primary), (&club.code, &club.home_kit.primary));
        let (_, parts) = kit_plan(&world, Some(&c), club.id, "kit_home").unwrap();
        for (place, logo) in [(Place::Maker, &brand.maker), (Place::Chest, &brand.shirt), (Place::Sleeve, &brand.sleeve)] {
            let part = parts.iter().find(|p| p.place == place).map(|p| (p.target, p.name.as_str()));
            assert_eq!(logo.as_ref().map(|l| (Target::Sponsor(l.id), l.name.as_str())), part, "{place:?} of {}", club.name);
        }
        assert!(brand.maker.as_ref().is_some_and(|m| !m.colours.is_empty()), "{} wears somebody's kit", club.name);
    }
    let [home_staff, away_staff] = visuals.bench_staff.expect("bench_staff should be populated in MatchVisuals");
    assert!(!home_staff.is_empty(), "home bench_staff should not be empty");
    assert!(!away_staff.is_empty(), "away bench_staff should not be empty");
    for s in home_staff.iter().chain(away_staff.iter()) {
        assert!(!s.name.is_empty());
        assert!(!s.role.is_empty());
        assert!(matches!(s.station.as_str(), "assistant" | "physio" | "analyst" | "coach"));
    }
}

#[test]
fn ft14_4_loan_rules_default_to_auto_and_adapt() {
    let (_, mut world, mut c) = setup(1404);

    // Defaults are Auto for both loan rules.
    assert_eq!(c.duties.rules.loan_wage_pct, None);
    assert_eq!(profile::opt(&c, Duty::LoanListing, "recall_below"), profile::AUTO);
    let loan_opts = profile::options(Duty::LoanListing);
    let recall_opt = loan_opts.iter().find(|o| o.key == "recall_below").unwrap();
    assert!(recall_opt.supports_auto);
    assert_eq!(recall_opt.default, profile::AUTO);
    assert_eq!(recall_opt.custom_default, 25);

    // Backwards-compatible serde: old numeric saves stay custom, missing/null becomes Auto.
    let legacy: Guardrails = serde_json::from_str(r#"{"loan_wage_pct":50}"#).unwrap();
    assert_eq!(legacy.loan_wage_pct, Some(50));
    let modern: Guardrails = serde_json::from_str(r#"{}"#).unwrap();
    assert_eq!(modern.loan_wage_pct, None);

    // Pick a lower-tier loan club and a same-tier loan club.
    let same_tier_club = world.clubs.iter().find(|cl| cl.id != c.club_id && cl.tier == 1).unwrap().id;
    let lower_tier_club = world.clubs.iter().find(|cl| cl.tier >= 3).unwrap().id;

    // Build two distinct player profiles: high-upside 19yo prospect vs 25yo senior surplus.
    let squad_ids: Vec<_> = world.squad(c.club_id).map(|p| p.id).take(2).collect();
    let prospect_id = squad_ids[0];
    let senior_id = squad_ids[1];
    {
        let p = world.players.iter_mut().find(|p| p.id == prospect_id).unwrap();
        p.person.birth_date = Date::new(c.date.year - 19, 1, 15);
        p.ability = 62;
        p.hidden.potential = 82;
        if let Some(ct) = p.contract.as_mut() {
            ct.wage_weekly = 10_000;
        }
    }
    {
        let p = world.players.iter_mut().find(|p| p.id == senior_id).unwrap();
        p.person.birth_date = Date::new(c.date.year - 25, 1, 15);
        p.ability = 72;
        p.hidden.potential = 73;
        if let Some(ct) = p.contract.as_mut() {
            ct.wage_weekly = 85_000;
        }
    }

    // Auto recall threshold expects more playing time for high-potential youth loaned down a tier.
    let prospect = world.player(prospect_id).unwrap();
    let senior = world.player(senior_id).unwrap();
    let prospect_floor = squad::effective_recall_threshold(&world, &c, prospect, lower_tier_club).unwrap();
    let senior_floor = squad::effective_recall_threshold(&world, &c, senior, same_tier_club).unwrap();
    assert!(
        prospect_floor > senior_floor,
        "expected prospect floor ({prospect_floor}) > senior floor ({senior_floor})"
    );

    // Auto loan wage % asks less for a loan-listed youth prospect than for a senior high-earner or unsolicited bid.
    let prospect_wage_pct = squad::effective_loan_wage_pct(&world, &c, Some(prospect), true, true);
    let senior_wage_pct = squad::effective_loan_wage_pct(&world, &c, Some(senior), true, true);
    let unsolicited_pct = squad::effective_loan_wage_pct(&world, &c, Some(prospect), false, true);
    assert!(
        prospect_wage_pct < senior_wage_pct,
        "expected prospect loan wage % ({prospect_wage_pct}) < senior ({senior_wage_pct})"
    );
    assert!(
        unsolicited_pct >= 75,
        "expected unsolicited auto loan wage % ({unsolicited_pct}) >= 75"
    );

    // Saving Auto (-1) through Change::Limits preserves Auto rather than clamping to 0.
    let mut opts = BTreeMap::new();
    opts.insert("recall_below".to_string(), profile::AUTO);
    duties::apply(&mut world, &mut c, Change::Limits { duty: Duty::LoanListing, limits: Limits { spend: None, risk: profile::Risk::Balanced, opts } }).unwrap();
    assert_eq!(profile::opt(&c, Duty::LoanListing, "recall_below"), profile::AUTO);

    // Saving custom 0 disables recall; saving custom 30 yields 0.30.
    let mut opts_off = BTreeMap::new();
    opts_off.insert("recall_below".to_string(), 0);
    duties::apply(&mut world, &mut c, Change::Limits { duty: Duty::LoanListing, limits: Limits { spend: None, risk: profile::Risk::Balanced, opts: opts_off } }).unwrap();
    let prospect = world.player(prospect_id).unwrap();
    assert_eq!(squad::effective_recall_threshold(&world, &c, prospect, lower_tier_club), None);

    let mut opts_30 = BTreeMap::new();
    opts_30.insert("recall_below".to_string(), 30);
    duties::apply(&mut world, &mut c, Change::Limits { duty: Duty::LoanListing, limits: Limits { spend: None, risk: profile::Risk::Balanced, opts: opts_30 } }).unwrap();
    let prospect = world.player(prospect_id).unwrap();
    assert_eq!(squad::effective_recall_threshold(&world, &c, prospect, lower_tier_club), Some(0.30));

    // Saving a custom loan_wage_pct overrides Auto cleanly.
    let mut rules = c.duties.rules;
    rules.loan_wage_pct = Some(40);
    duties::apply(&mut world, &mut c, Change::Rules { rules }).unwrap();
    let prospect = world.player(prospect_id).unwrap();
    assert_eq!(squad::effective_loan_wage_pct(&world, &c, Some(prospect), true, true), 40);
    assert_eq!(squad::effective_loan_wage_pct(&world, &c, Some(prospect), false, true), 75);
    assert_eq!(squad::effective_loan_wage_pct(&world, &c, Some(prospect), false, false), 40);
}

#[test]
fn ft14_5_board_reports_title_and_locked_board_duties() {
    let (_, world, c) = setup(1405);
    assert_eq!(Duty::BoardReports.title(), "Monthly board report");
    let v = duties::view(&world, &c);
    let business = v.areas.iter().flat_map(|a| &a.duties);
    let sponsor = business.clone().find(|d| d.duty == Duty::Sponsorship).unwrap();
    assert!(!sponsor.editable);
    assert_eq!(sponsor.holder, Holder::Board);
    let report = v.areas.iter().flat_map(|a| &a.duties).find(|d| d.duty == Duty::BoardReports).unwrap();
    assert_eq!(report.title, "Monthly board report");
    assert_eq!(report.kind, "report");
}
