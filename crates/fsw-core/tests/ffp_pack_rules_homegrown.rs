use std::collections::BTreeMap;

use fsw_core::career::extra::{fairplay, registration};
use fsw_core::career::{self, euro, sheets, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Affiliation, AffiliationKind, CompetitionKind, CupStyle, Homegrown, Id, PackFinancialRules, PackRegistrationRules, CONTINENTAL};
use fsw_core::pack::Pack;
use fsw_core::tidy;
use fsw_core::worldgen::generate;

fn new_test_career(seed: u64) -> (fsw_core::model::World, career::Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[0];
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (world, c)
}

#[test]
fn ffp_cash_safe_is_revenue_relative_and_rolling_psr_tracks_three_years() {
    // 1. Revenue-relative cash-safe thresholds work across tiers without hardcoded £25M / £150M floors.
    // Small lower-tier club: £2M rev, £5M cash (2.5x rev), loss within allowance -> cash-safe!
    assert!(fairplay::is_cash_safe(5_000_000, 2_000_000, 100_000, 300_000));
    // Small club with deep reserves (3.5x rev, >5x loss) -> cash-safe!
    assert!(fairplay::is_cash_safe(7_000_000, 2_000_000, 1_000_000, 300_000));
    // Big club with shallow reserves (£30M cash on £100M rev = 0.3x rev) -> NOT cash-safe.
    assert!(!fairplay::is_cash_safe(30_000_000, 100_000_000, 0, 15_000_000));
    // Overdrawn club is never cash-safe.
    assert!(!fairplay::is_cash_safe(-1_000_000, 10_000_000, 0, 1_500_000));

    // 2. Rolling 3-year PSR: a Year 1 profit offsets a Year 2 loss within the 3-year window.
    let (mut world, mut c) = new_test_career(51);
    let club = c.club_id;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 5_000_000;

    // Season 1: £50M revenue, £30M wages -> £20M operating profit (net_loss = -20M).
    {
        let l = &mut c.clubs.get_mut(&club).unwrap().ledger;
        *l = Default::default();
        l.tv = 50_000_000;
        l.player_wages = 30_000_000;
    }
    fairplay::season_end(&mut world, &mut c);
    assert_eq!(c.extra.fairplay.strikes, 0);
    assert_eq!(c.extra.fairplay.rolling[&club].len(), 1);
    assert_eq!(c.extra.fairplay.rolling[&club][0].net_loss, -20_000_000);

    // Season 2: £50M revenue, £30M wages, £32M fees -> single-season loss = £12M (> 15% = £7.5M),
    // BUT rolling 2-year net loss is -£20M + £12M = -£8M (clamped to 0) <= allowance -> NO breach!
    c.season.year += 1;
    {
        let l = &mut c.clubs.get_mut(&club).unwrap().ledger;
        *l = Default::default();
        l.tv = 50_000_000;
        l.player_wages = 30_000_000;
        l.fees_and_bonuses = 32_000_000;
    }
    fairplay::season_end(&mut world, &mut c);
    assert_eq!(c.extra.fairplay.strikes, 0, "prior profit in rolling 3-year PSR window must offset next-season loss");

    // 3. PackFinancialRules caps: squad_cost_ratio_pct, three_year_loss_limit_gbp, max_points_deduction.
    let comp_id = world.club(club).unwrap().competition_id;
    world.competitions.iter_mut().find(|k| k.id == comp_id).unwrap().record.financial_rules = Some(PackFinancialRules {
        model: "psr_and_scr".into(),
        three_year_loss_limit_gbp: Some(20_000_000),
        squad_cost_ratio_pct: Some(65),
        max_points_deduction: Some(5),
        extra: BTreeMap::new(),
    });
    assert_eq!(fairplay::wage_limit(&world, club), 65);
    c.extra.fairplay.rolling.clear();
    c.season.year += 1;
    {
        let l = &mut c.clubs.get_mut(&club).unwrap().ledger;
        *l = Default::default();
        l.tv = 40_000_000;
        l.player_wages = 25_000_000; // 62.5% <= 65%
        l.fees_and_bonuses = 80_000_000; // net_loss = 65M >> 20M PSR cap -> Extreme breach!
    }
    fairplay::season_end(&mut world, &mut c);
    let pts = fairplay::next_deduction(&c, club);
    assert!(pts > 0 && pts <= 5, "max_points_deduction=5 must cap extreme PSR deduction; got {pts}");
}

#[test]
fn euro_qualify_excludes_ffp_sanctioned_clubs_and_separates_mco_owners() {
    let (mut world, mut c) = new_test_career(52);
    // Ensure we have Supereuro (level 1) and Premieuro (level 2) competitions.
    let base_id = world.competitions.iter().map(|x| x.id).max().unwrap_or(0) + 1;
    let template = world.competitions[0].clone();
    for (offset, (name, short, level)) in [("Supereuro League", "SEL", 1u8), ("Premieuro League", "PEL", 2u8)].into_iter().enumerate() {
        if !world.competitions.iter().any(|k| k.is_continental() && k.level == level) {
            let mut comp = template.clone();
            comp.id = base_id + offset as Id;
            comp.name = name.into();
            comp.short_name = short.into();
            comp.nation = CONTINENTAL.into();
            comp.kind = CompetitionKind::Cup;
            comp.cup_style = Some(CupStyle::Continental);
            comp.tier = None;
            comp.level = level;
            world.competitions.push(comp);
        }
    }
    // Clone tier-1 clubs into a second nation ("ESP") so the continental pool >= 40 and both level 1 & level 2 are live.
    let eng_comp = world.competitions.iter().find(|k| k.tier == Some(1) && k.nation == "ENG").unwrap().clone();
    let eng_clubs: Vec<Id> = eng_comp.club_ids.clone();
    let mut esp_comp = eng_comp.clone();
    esp_comp.id = world.competitions.iter().map(|x| x.id).max().unwrap_or(0) + 1;
    esp_comp.nation = "ESP".into();
    esp_comp.name = "Primera".into();
    esp_comp.club_ids.clear();
    let mut next_cid = world.clubs.iter().map(|x| x.id).max().unwrap_or(0) + 1;
    let mut next_oid = world.owners.iter().map(|x| x.id).max().unwrap_or(0) + 1;
    for &src_id in &eng_clubs {
        let mut clone = world.club(src_id).unwrap().clone();
        clone.id = next_cid;
        next_cid += 1;
        clone.nation = "ESP".into();
        clone.competition_id = esp_comp.id;
        clone.owner_id = next_oid;
        next_oid += 1;
        esp_comp.club_ids.push(clone.id);
        world.clubs.push(clone);
    }
    let esp_clubs = esp_comp.club_ids.clone();
    world.competitions.push(esp_comp.clone());
    if !world.nations.iter().any(|n| n.code == "ESP") {
        let mut esp_nat = world.nations[0].clone();
        esp_nat.code = "ESP".into();
        esp_nat.name = "Spain".into();
        world.nations.push(esp_nat);
    }

    let mut tables: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    tables.insert(eng_comp.id, eng_clubs.clone());
    tables.insert(esp_comp.id, esp_clubs.clone());

    // 1. FFP exclusion: give ENG #1 club a next-season FFP points deduction.
    let ffp_club = eng_clubs[0];
    c.extra.fairplay.next_deductions.insert(ffp_club, 6);
    assert!(!euro::financially_licensed(Some(&c), ffp_club));

    // 2. MCO separation: give ENG #2 and ESP #1 the SAME controlling owner_id.
    let mco_club_a = eng_clubs[1];
    let mco_club_b = esp_clubs[0];
    let shared_owner = world.club(mco_club_a).unwrap().owner_id;
    assert_ne!(shared_owner, 0);
    world.clubs.iter_mut().find(|x| x.id == mco_club_b).unwrap().owner_id = shared_owner;

    let by_level = euro::qualify_clubs_by_level(&world, &c, &tables, &[]);
    let all_euro: Vec<Id> = by_level.values().flatten().copied().collect();
    assert!(!all_euro.contains(&ffp_club), "club with severe FFP deduction must be excluded from European qualification");

    // No single European competition tier may contain two clubs with the same controlling owner.
    for (&level, clubs) in &by_level {
        let shared_in_tier = clubs.iter().filter(|&&id| world.club(id).is_some_and(|x| x.owner_id == shared_owner)).count();
        assert!(shared_in_tier <= 1, "level {level} must not contain two clubs with shared owner {shared_owner}; got {clubs:?}");
    }
    let level1 = by_level.get(&1).cloned().unwrap_or_default();
    let level2 = by_level.get(&2).cloned().unwrap_or_default();
    assert!(
        level1.contains(&mco_club_a) ^ level1.contains(&mco_club_b),
        "exactly one of the two shared-owner clubs should remain in Supereuro level 1"
    );
    if !level2.is_empty() {
        let other = if level1.contains(&mco_club_a) { mco_club_b } else { mco_club_a };
        assert!(level2.contains(&other), "clashing MCO club should drop into Premieuro level 2");
    }
}

#[test]
fn pack_registration_and_financial_rules_wired_by_tidy_and_runtime() {
    let (mut world, _c) = new_test_career(53);
    let comp_id = world.competitions.iter().find(|k| k.tier == Some(1)).unwrap().id;
    let club_id = world.competition(comp_id).unwrap().club_ids[0];
    {
        let comp = world.competitions.iter_mut().find(|k| k.id == comp_id).unwrap();
        comp.record.rules.squad_limit = None;
        comp.record.rules.homegrown_min = None;
        comp.record.rules.foreign_limit = None;
        comp.record.rules.registration.work_permits = false;
        comp.record.rules.registration.wage_ratio_pct = None;
        comp.record.registration_rules = Some(PackRegistrationRules {
            max_squad_size: Some(22),
            min_homegrown_nation: Some(6),
            min_homegrown_club: Some(4),
            max_foreign_players: Some(5),
            work_permit_required: true,
            u21_exempt: true,
            extra: BTreeMap::new(),
        });
        comp.record.financial_rules = Some(PackFinancialRules {
            model: "psr".into(),
            three_year_loss_limit_gbp: Some(90_000_000),
            squad_cost_ratio_pct: Some(68),
            max_points_deduction: Some(9),
            extra: BTreeMap::new(),
        });
    }

    // Even before tidy(), runtime helpers honor PackRegistrationRules and PackFinancialRules.
    let reg = registration::rules(&world, club_id);
    assert_eq!(reg.limit, Some(22));
    assert_eq!(reg.homegrown_min, 6);
    assert_eq!(reg.foreign_limit, Some(5));
    assert!(reg.permits);
    assert_eq!(fairplay::wage_limit(&world, club_id), 68);

    // After tidy::world(), pack fields are copied onto CompetitionRules directly.
    let pack = Pack::england();
    let _notes = tidy::world(&mut world, &pack);
    let comp = world.competition(comp_id).unwrap();
    assert_eq!(comp.record.rules.squad_limit, Some(22));
    assert_eq!(comp.record.rules.homegrown_min, Some(6));
    assert_eq!(comp.record.rules.foreign_limit, Some(5));
    assert!(comp.record.rules.registration.work_permits);
    assert_eq!(comp.record.rules.registration.wage_ratio_pct, Some(68));
}

#[test]
fn competition_matchday_squad_controls_bench_size() {
    let (mut world, mut c) = new_test_career(54);
    let club = c.club_id;
    let comp_id = world.club(club).unwrap().competition_id;
    let opp = world.competition(comp_id).unwrap().club_ids.iter().copied().find(|&id| id != club).unwrap();

    // Ensure every player at club is fit so bench fills cleanly.
    for p in world.squad(club) {
        let s = c.players.entry(p.id).or_default();
        s.injury_days = 0;
        s.suspended = 0;
        s.global_ban = 0;
    }

    // 20-man matchday squad => 11 starters + 9 subs.
    world.competitions.iter_mut().find(|k| k.id == comp_id).unwrap().record.rules.matchday_squad = Some(20);
    assert_eq!(sheets::bench_size_for(&world, Some(comp_id)), 9);
    let sheet20 = sheets::build_sheet_vs(&world, &c, club, false, Some((opp, true, comp_id)));
    assert_eq!(sheet20.starters.len(), 11);
    assert_eq!(sheet20.bench.len(), 9, "20-man matchday_squad must yield a 9-man bench");

    // 16-man matchday squad => 11 starters + 5 subs.
    world.competitions.iter_mut().find(|k| k.id == comp_id).unwrap().record.rules.matchday_squad = Some(16);
    assert_eq!(sheets::bench_size_for(&world, Some(comp_id)), 5);
    let sheet16 = sheets::build_sheet_vs(&world, &c, club, false, Some((opp, true, comp_id)));
    assert_eq!(sheet16.starters.len(), 11);
    assert_eq!(sheet16.bench.len(), 5, "16-man matchday_squad must yield a 5-man bench");
}

#[test]
fn dynamic_three_year_homegrown_accrual_for_youth_and_bteams() {
    let pack = Pack::england();
    let (mut world, mut c) = new_test_career(55);
    let comp = world.competitions.iter().find(|k| k.tier == Some(1)).unwrap();
    let club_a_id = comp.club_ids[0];
    let club_b_id = comp.club_ids[1];
    let tier2_comp = world.competitions.iter().find(|k| k.tier == Some(2)).unwrap();
    let bteam_id = tier2_comp.club_ids[0];
    // Mark bteam_id as a B-team of club_a_id.
    world.clubs.iter_mut().find(|c| c.id == bteam_id).unwrap().record.heritage.affiliations.push(Affiliation {
        club_id: club_a_id,
        kind: AffiliationKind::Parent,
        terms: "Reserve / B-team".into(),
        since: None,
    });

    // Pick three players: a 17yo foreign youth at club_a, a 17yo foreign youth at bteam, and a 23yo foreign senior at club_a.
    let ids: Vec<Id> = world.squad(club_a_id).take(3).map(|p| p.id).collect();
    let (youth_id, bteam_youth_id, older_id) = (ids[0], ids[1], ids[2]);
    let base_year = c.season.year;
    for (pid, age, cid) in [(youth_id, 17i32, club_a_id), (bteam_youth_id, 17i32, bteam_id), (older_id, 23i32, club_a_id)] {
        let p = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        p.club_id = Some(cid);
        p.person.nationality = "BRA".into();
        p.person.birth_date = Date::new(base_year - age, 5, 1);
        p.record.youth_club = None;
        p.record.trained_in = Some("BRA".into());
        p.record.club_training_seasons.clear();
        p.record.nation_training_seasons.clear();
        if let Some(con) = &mut p.contract {
            con.expires = Date::new(base_year + 6, 6, 30);
        }
    }

    let step_season = |world: &mut fsw_core::model::World, c: &mut career::Career| {
        // Keep test players at their clubs across rollover (no transfer/release interference).
        for (pid, cid) in [(youth_id, club_a_id), (bteam_youth_id, bteam_id), (older_id, club_a_id)] {
            if let Some(p) = world.players.iter_mut().find(|p| p.id == pid) {
                p.club_id = Some(cid);
                if let Some(con) = &mut p.contract {
                    con.expires = Date::new(c.season.year + 5, 6, 30);
                }
            }
        }
        c.season.fixtures.clear();
        c.date = c.season.rollover.add_days(-1);
        world.meta.current_date = Some(c.date);
        let _ = career::advance_day(world, c, &pack);
    };

    let club_a = world.club(club_a_id).unwrap().clone();
    let club_b = world.club(club_b_id).unwrap().clone();

    // After 2 completed seasons (ages 17, 18): still not yet homegrown.
    step_season(&mut world, &mut c);
    step_season(&mut world, &mut c);
    assert_eq!(world.player(youth_id).unwrap().homegrown_at(&club_a), Homegrown::No);
    assert_eq!(world.player(bteam_youth_id).unwrap().homegrown_at(&club_a), Homegrown::No);

    // After 3rd completed season (age 19): both youth players earn ClubTrained at club_a and NationTrained at club_b!
    step_season(&mut world, &mut c);
    assert_eq!(world.player(youth_id).unwrap().homegrown_at(&club_a), Homegrown::ClubTrained);
    assert_eq!(world.player(youth_id).unwrap().homegrown_at(&club_b), Homegrown::NationTrained);
    assert_eq!(
        world.player(bteam_youth_id).unwrap().homegrown_at(&club_a),
        Homegrown::ClubTrained,
        "B-team training seasons must accrue towards parent club's club-trained homegrown status"
    );
    assert_eq!(world.player(bteam_youth_id).unwrap().homegrown_at(&club_b), Homegrown::NationTrained);

    // Older signing (ages 23, 24, 25) must NOT accrue homegrown status.
    assert_eq!(world.player(older_id).unwrap().homegrown_at(&club_a), Homegrown::No);
    assert_eq!(world.player(older_id).unwrap().homegrown_at(&club_b), Homegrown::No);
}
