//! Integration tests for Phase 3 (Depth & World Polish) of the FM-style club affiliation system:
//! 1. Work-permit / citizenship bridge affiliates + monthly residency accrual & citizenship grant
//! 2. Overseas commercial & merchandising affiliates (weekly shop boost, brand/followers lift, rollover survival)
//! 3. Foreign affiliate / partner / sister club youth intake pipeline (March 15 intake)
//! 4. Multi-club / Sister clubs (shared owner_id & AffiliationKind::Sister, free scouting knowledge, 0%-wage loans, UI)
//! 5. Living world AI affiliates (July 24 / Jan 24 surplus youth loaning & July 5 autonomous link formation)

use fsw_core::career::extra::{clubhouse, registration};
use fsw_core::career::scouting::network;
use fsw_core::career::{self, academy, commercial, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Affiliation, AffiliationKind, CompetitionKind, Id, SquadRole, World};
use fsw_core::{generate, Pack};

fn make_world(seed: u64) -> (Pack, World) {
    let pack = Pack::england();
    let world = generate(&pack, seed);
    (pack, world)
}

fn pick_club(world: &World, tier: u8) -> Id {
    world
        .clubs
        .iter()
        .filter(|c| c.tier == tier && !world.is_reserve_club(c.id))
        .max_by_key(|c| c.reputation)
        .unwrap()
        .id
}

/// Adds a foreign nation, its top-flight competition, and one independent club to `world`.
fn add_foreign_club(
    world: &mut World,
    nation_code: &str,
    nation_name: &str,
    permits: bool,
    naturalisation_years: u8,
    club_id: Id,
    comp_id: Id,
    club_name: &str,
    tier: u8,
    reputation: u8,
) -> Id {
    if !world.nations.iter().any(|n| n.code == nation_code) {
        let mut nation = world.nations[0].clone();
        nation.code = nation_code.into();
        nation.name = nation_name.into();
        nation.record.naturalisation_years = naturalisation_years;
        nation.record.youth_rating = 75;
        nation.record.profile.rules.work_permit = permits;
        nation.record.profile.rules.bloc = Some("EU".into());
        nation.record.profile.rules.treated_as_domestic.clear();
        world.nations.push(nation);
    }

    if !world.competitions.iter().any(|k| k.id == comp_id) {
        let mut comp = world
            .competitions
            .iter()
            .find(|k| k.kind == CompetitionKind::League && k.tier == Some(1))
            .unwrap()
            .clone();
        comp.id = comp_id;
        comp.key = format!("{}-{}", nation_code.to_ascii_lowercase(), tier);
        comp.name = format!("{nation_name} Division {tier}");
        comp.nation = nation_code.into();
        comp.tier = Some(tier);
        comp.record.rules.registration.work_permits = permits;
        if let Some(pr) = comp.record.registration_rules.as_mut() {
            pr.work_permit_required = permits;
        }
        comp.club_ids = vec![club_id];
        world.competitions.push(comp);
    }

    let mut club = world
        .clubs
        .iter()
        .find(|c| c.tier == 1 && !world.is_reserve_club(c.id))
        .unwrap()
        .clone();
    club.id = club_id;
    club.name = club_name.into();
    club.short_name = club_name.into();
    club.nation = nation_code.into();
    club.competition_id = comp_id;
    club.tier = tier;
    club.reputation = reputation;
    club.owner_id = world.owners.iter().map(|o| o.id).max().unwrap_or(0) + 100 + club_id;
    club.rival_ids.clear();
    club.record.heritage.affiliations.clear();
    club.finances.balance = 5_000_000;
    world.clubs.push(club);
    club_id
}

#[test]
fn work_permit_bridge_search_loan_and_monthly_residency_citizenship() {
    let (_pack, mut world) = make_world(901);
    let eng_club = pick_club(&world, 1);
    // Ensure England requires work permits for non-domestic players.
    if let Some(eng) = world.nations.iter_mut().find(|n| n.code == "ENG") {
        eng.record.profile.rules.work_permit = true;
    }
    let bel_club = add_foreign_club(&mut world, "BEL", "Belgium", false, 2, 91_001, 91_101, "Antwerp Bridge FC", 1, 68);

    let mut c = career::new_career(&mut world, eng_club, Seat::club(true, true)).unwrap();
    c.extra.clubhouse.affiliates.clear();
    c.date = Date::new(c.season.year, 7, 10);
    world.meta.current_date = Some(c.date);
    world.clubs.iter_mut().find(|x| x.id == eng_club).unwrap().finances.balance = 20_000_000;

    // 1. Board search for a work-permit bridge affiliate returns the Belgian club.
    clubhouse::request_affiliate_search(&world, &mut c, clubhouse::AffiliatePurpose::WorkPermit).unwrap();
    c.date = c.extra.clubhouse.affiliate_search.as_ref().unwrap().ready_on;
    world.meta.current_date = Some(c.date);
    clubhouse::daily(&mut world, &mut c);

    let search = c.extra.clubhouse.affiliate_search.as_ref().expect("shortlist ready");
    assert!(search.done && search.candidates.iter().any(|x| x.club == bel_club));

    // 2. Pick the Belgian bridge club -> clauses set, heritage synced, domestic feeder slots untouched.
    clubhouse::pick_search_candidate(&mut world, &mut c, bel_club).unwrap();
    let aff = c.extra.clubhouse.affiliates.iter().find(|a| a.club == bel_club).expect("bridge affiliate stored");
    assert!(aff.clauses.work_permit_bridge && aff.clauses.loans && aff.clauses.youth_pipeline && aff.clauses.recall_anytime);
    assert!(world
        .club(eng_club)
        .unwrap()
        .record
        .heritage
        .affiliations
        .iter()
        .any(|a| a.club_id == bel_club && a.kind == AffiliationKind::Affiliate));

    // 3. Create a 25-year-old non-domestic player who failed a work-permit appeal / is unregistered.
    let pid = world.squad(eng_club).find(|p| p.loan.is_none() && p.contract.is_some()).unwrap().id;
    {
        let p = world.players.iter_mut().find(|p| p.id == pid).unwrap();
        p.person.nationality = "ARG".into();
        p.person.identity.other_nationalities.clear();
        p.person.birth_date = Date::new(c.date.year - 25, 3, 10);
        p.ability = 82; // High enough that loan_willingness would normally be Refuses!
        p.caps = 0;
        p.squad = SquadRole::Senior;
        if let Some(ct) = p.contract.as_mut() {
            ct.wage_weekly = 2_000;
        }
    }
    c.extra.registration.appeals.insert(pid, false);
    c.extra.registration.left_out.insert(pid);

    // 4. Send the 25-year-old foreign player to the Belgian bridge club on a 0%-wage loan.
    clubhouse::send(&mut world, &mut c, pid, bel_club).expect("bridge loan must succeed for age-25 unregistered/appeal-failed foreign player");
    let loaned = world.player(pid).unwrap();
    assert_eq!(loaned.club_id, Some(bel_club));
    assert_eq!(loaned.loan.as_ref().unwrap().wage_pct, 0);
    assert!(!c.extra.registration.left_out.contains(&pid), "loan clears stale left_out flag");

    // 5. Accrue 25 months of residency (25 * 30 = 750 >= 2 * 365 = 730 days) -> gains Belgian citizenship + inbox notice.
    let inbox_before = c.inbox.len();
    for _ in 0..25 {
        registration::monthly_residency(&mut world, &mut c);
    }
    let p_after = world.player(pid).unwrap();
    assert!(
        p_after.person.identity.other_nationalities.iter().any(|n| n == "BEL"),
        "player must gain Belgian second nationality after 2 years of residency"
    );
    assert!(
        !c.extra.registration.residency_days.contains_key(&(pid, "BEL".into())),
        "residency counter clears once citizenship is granted"
    );
    assert!(
        c.inbox[inbox_before..].iter().any(|m| m.subject.starts_with("Citizenship granted:")),
        "user club must receive a citizenship granted inbox notice for their loaned player"
    );
}

#[test]
fn commercial_affiliate_boosts_weekly_shop_income_brand_and_survives_rollover() {
    let (pack, mut world) = make_world(902);
    let eng_club = pick_club(&world, 1);
    let jpn_club = add_foreign_club(&mut world, "JPN", "Japan", false, 5, 92_001, 92_101, "Tokyo Bay FC", 1, 82);

    let mut c = career::new_career(&mut world, eng_club, Seat::club(true, true)).unwrap();
    commercial::setup(&world, &mut c, &pack);
    c.extra.clubhouse.affiliates.clear();
    c.date = Date::new(c.season.year, 7, 10);
    world.meta.current_date = Some(c.date);
    world.clubs.iter_mut().find(|x| x.id == eng_club).unwrap().finances.balance = 30_000_000;
    world.clubs.iter_mut().find(|x| x.id == eng_club).unwrap().record.heritage.brand = 70;

    let shop_before = commercial::week(&world, &c).shop;
    let brand_before = world.club(eng_club).unwrap().record.heritage.brand;
    let followers_before = world.club(eng_club).unwrap().record.heritage.followers_k;

    // 1. Request and pick the overseas Commercial affiliate.
    clubhouse::request_affiliate_search(&world, &mut c, clubhouse::AffiliatePurpose::Commercial).unwrap();
    c.date = c.extra.clubhouse.affiliate_search.as_ref().unwrap().ready_on;
    world.meta.current_date = Some(c.date);
    clubhouse::daily(&mut world, &mut c);
    let cand = c.extra.clubhouse.affiliate_search.as_ref().unwrap().candidates.iter().find(|x| x.club == jpn_club).expect("JPN commercial candidate");
    let annual_fee = cand.yearly;
    clubhouse::pick_search_candidate(&mut world, &mut c, jpn_club).unwrap();

    // 2. Weekly shop income, brand, and followers all rise immediately.
    let boost = clubhouse::commercial_affiliate_boost(&world, &c, eng_club);
    assert!(boost >= 1.08 && boost <= 1.20, "expected commercial boost in [1.08, 1.20], got {boost}");
    let shop_after = commercial::week(&world, &c).shop;
    assert!(shop_after > shop_before, "weekly shop income must increase ({shop_before} -> {shop_after})");
    assert!(world.club(eng_club).unwrap().record.heritage.brand >= brand_before + 3);
    assert!(world.club(eng_club).unwrap().record.heritage.followers_k > followers_before);

    // 3. Commercial affiliate does not accept player loans.
    let youth = world
        .squad(eng_club)
        .find(|p| p.loan.is_none() && p.contract.is_some() && (17..=23).contains(&world.age(&p.person)))
        .unwrap()
        .id;
    assert!(
        clubhouse::send(&mut world, &mut c, youth, jpn_club).is_err(),
        "commercial-only affiliate must reject player loans"
    );

    // 4. Season rollover renews the Tier-1 foreign commercial affiliate (not dropped for tier equality!).
    let bal_before_rollover = world.club(eng_club).unwrap().finances.balance;
    c.season.year += 1;
    clubhouse::new_season(&mut world, &mut c);
    assert!(
        c.extra.clubhouse.affiliates.iter().any(|a| a.club == jpn_club && a.clauses.commercial_merch),
        "tier-1 foreign commercial affiliate must survive season rollover"
    );
    assert_eq!(
        world.club(eng_club).unwrap().finances.balance,
        bal_before_rollover - annual_fee,
        "commercial affiliate annual renewal fee must be billed at rollover"
    );
}

#[test]
fn foreign_affiliate_and_sister_clubs_feed_annual_youth_intake() {
    let (pack, mut world) = make_world(903);
    let eng_club = pick_club(&world, 1);
    let esp_club = add_foreign_club(&mut world, "ESP", "Spain", false, 2, 93_001, 93_101, "Valencia Norte CF", 1, 74);

    // Link as multi-club sister via shared owner_id -> automatically enters youth pipeline.
    let shared_owner = world.club(eng_club).unwrap().owner_id;
    world.clubs.iter_mut().find(|c| c.id == esp_club).unwrap().owner_id = shared_owner;

    let mut c = career::new_career(&mut world, eng_club, Seat::club(true, true)).unwrap();
    c.date = Date::new(c.season.year + 1, 3, 15);
    world.meta.current_date = Some(c.date);

    let mut esp_intake_count = 0usize;
    for offset in 0..8 {
        let year = c.season.year + 1 + offset;
        let before_ids: std::collections::BTreeSet<Id> = world.squad(eng_club).map(|p| p.id).collect();
        academy::intake(&mut world, &mut c, &pack, year);
        esp_intake_count += world
            .squad(eng_club)
            .filter(|p| !before_ids.contains(&p.id) && p.person.nationality == "ESP")
            .count();
    }
    assert!(
        esp_intake_count > 0,
        "foreign sister/affiliate club must feed Spanish prospects into annual March 15 youth intakes"
    );
}

#[test]
fn sister_clubs_share_scouting_knowledge_allow_free_loans_and_render_in_ui() {
    let (_pack, mut world) = make_world(904);
    let eng_club = pick_club(&world, 1);
    let fra_club = add_foreign_club(&mut world, "FRA", "France", false, 5, 94_001, 94_101, "Lyon Sud FC", 1, 72);

    // Share owner_id with the French club and add an explicit AffiliationKind::Sister on a domestic club.
    let owner_id = world.club(eng_club).unwrap().owner_id;
    world.clubs.iter_mut().find(|c| c.id == fra_club).unwrap().owner_id = owner_id;
    let dom_sister = world
        .clubs
        .iter()
        .find(|c| {
            c.id != eng_club
                && c.id != fra_club
                && c.nation == "ENG"
                && !world.is_reserve_club(c.id)
                && !world.club(eng_club).unwrap().rival_ids.contains(&c.id)
                && !c.rival_ids.contains(&eng_club)
        })
        .unwrap()
        .id;
    world
        .clubs
        .iter_mut()
        .find(|c| c.id == eng_club)
        .unwrap()
        .record
        .heritage
        .affiliations
        .push(Affiliation {
            club_id: dom_sister,
            kind: AffiliationKind::Sister,
            since: Some(2024),
            terms: "Multi-club sister".into(),
        });

    let sisters = clubhouse::sister_clubs_of(&world, eng_club);
    assert!(sisters.contains(&fra_club), "shared owner_id must detect sister club");
    assert!(sisters.contains(&dom_sister), "explicit AffiliationKind::Sister must detect sister club");

    let mut c = career::new_career(&mut world, eng_club, Seat::club(true, true)).unwrap();
    network::ensure(&world, &mut c);
    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);

    // 1. Weekly scouting knowledge grows automatically for the sister club's nation with zero fee.
    let fra_before = c.scouting.areas.get("FRA").copied().unwrap_or(0.0);
    network::weekly(&world, &mut c, &[]);
    let fra_after = c.scouting.areas.get("FRA").copied().unwrap_or(0.0);
    assert!(fra_after > fra_before, "sister club must share nation scouting knowledge ({fra_before} -> {fra_after})");

    // 2. Instant 0%-wage youth loan to the French sister club (across borders and same tier!).
    let youth = world
        .squad(eng_club)
        .find(|p| p.loan.is_none() && p.contract.is_some() && (17..=23).contains(&world.age(&p.person)))
        .unwrap()
        .id;
    // Ensure player is willing to go to the sister club.
    world.players.iter_mut().find(|p| p.id == youth).unwrap().ability = 62;
    let hist_before = c.market.history.len();
    clubhouse::send(&mut world, &mut c, youth, fra_club).expect("sister club loan must succeed");
    let loaned = world.player(youth).unwrap();
    assert_eq!(loaned.club_id, Some(fra_club));
    assert_eq!(loaned.loan.as_ref().unwrap().wage_pct, 0);
    assert_eq!(loaned.loan.as_ref().unwrap().clauses.recall_from, Some(c.date));
    assert!(c.market.history.len() > hist_before);

    // 3. Affiliates UI tab renders the Sister clubs section.
    let page = clubhouse::page(&world, &c);
    let aff_tab = page.tabs.iter().find(|t| t.key == "affiliates").expect("affiliates tab");
    let rendered = serde_json::to_string(aff_tab).unwrap();
    assert!(rendered.contains("Sister club: Lyon Sud FC"), "UI must display sister club section");
    assert!(rendered.contains("Multi-club ownership / Sister club"));
}

#[test]
fn ai_affiliates_loan_surplus_youths_and_form_new_links_autonomously() {
    let (_pack, mut world) = make_world(905);
    let user_club = pick_club(&world, 3);
    let ai_parent = pick_club(&world, 1);
    let ai_feeder = world
        .clubs
        .iter()
        .find(|c| {
            c.id != user_club
                && c.id != ai_parent
                && c.tier == 3
                && c.nation == "ENG"
                && !world.is_reserve_club(c.id)
                && !world.club(ai_parent).unwrap().rival_ids.contains(&c.id)
                && !c.rival_ids.contains(&ai_parent)
        })
        .unwrap()
        .id;

    let mut c = career::new_career(&mut world, user_club, Seat::club(false, true)).unwrap();
    c.extra.clubhouse.ai_affiliates.clear();
    c.extra.clubhouse.affiliates_seeded = true;

    // Link ai_parent -> ai_feeder AND ai_parent -> user_club.
    c.extra.clubhouse.ai_affiliates.insert(
        ai_parent,
        vec![
            clubhouse::Affiliate {
                club: ai_feeder,
                since: Date::new(c.season.year, 7, 1),
                yearly: 15_000,
                clauses: clubhouse::AffiliateClauses::default(),
                friendly_year: 0,
            },
            clubhouse::Affiliate {
                club: user_club,
                since: Date::new(c.season.year, 7, 1),
                yearly: 15_000,
                clauses: clubhouse::AffiliateClauses::default(),
                friendly_year: 0,
            },
        ],
    );

    // Ensure ai_parent has at least 22 players with low-ability U23 surplus youths ready to loan.
    let mut parent_squad: Vec<(u8, Id)> = world
        .squad(ai_parent)
        .filter(|p| p.loan.is_none() && p.contract.is_some())
        .map(|p| (p.ability, p.id))
        .collect();
    parent_squad.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, pid) in parent_squad.iter().skip(18).take(3) {
        if let Some(p) = world.players.iter_mut().find(|x| x.id == *pid) {
            p.person.birth_date = Date::new(c.season.year - 19, 5, 1);
            p.ability = 55;
        }
    }

    // 1. Tick clubhouse::daily on July 24 -> AI parent sends 1-2 surplus U23s to ai_feeder, never forcing loans onto user_club.
    c.date = Date::new(c.season.year, 7, 24);
    world.meta.current_date = Some(c.date);
    let user_loans_before = world.squad(user_club).filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == ai_parent)).count();
    clubhouse::daily(&mut world, &mut c);

    let ai_loans_at_feeder = world.squad(ai_feeder).filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == ai_parent)).count();
    assert!(
        (1..=2).contains(&ai_loans_at_feeder),
        "AI parent should loan 1-2 surplus U23 prospects to its AI feeder on July 24, got {ai_loans_at_feeder}"
    );
    let user_loans_after = world.squad(user_club).filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == ai_parent)).count();
    assert_eq!(
        user_loans_after, user_loans_before,
        "AI parent must not force unsolicited affiliate loans onto the active user club"
    );

    // 2. Autonomous July 5 AI affiliate formation creates valid domestic links with heritage sync.
    c.extra.clubhouse.ai_affiliates.clear();
    for cl in world.clubs.iter_mut().filter(|x| x.tier <= 2) {
        cl.finances.balance = 15_000_000;
    }
    let mut total_formed = 0usize;
    for yr in 0..4 {
        c.date = Date::new(c.season.year + yr, 7, 5);
        world.meta.current_date = Some(c.date);
        let before: usize = c.extra.clubhouse.ai_affiliates.values().map(|v| v.len()).sum();
        clubhouse::daily(&mut world, &mut c);
        let after: usize = c.extra.clubhouse.ai_affiliates.values().map(|v| v.len()).sum();
        assert!(after - before <= 2, "summer autonomous formation must be capped at 2 per year");
        total_formed += after - before;
    }
    assert!(total_formed > 0, "well-funded Tier 1-2 AI clubs must autonomously form domestic feeder links on July 5");
    // Every formed link must be valid and synced to heritage.affiliations.
    for (&parent, links) in &c.extra.clubhouse.ai_affiliates {
        let p_club = world.club(parent).unwrap();
        for a in links {
            let f_club = world.club(a.club).unwrap();
            assert_eq!(f_club.nation, p_club.nation);
            assert!(f_club.tier > p_club.tier);
            assert!(!world.is_reserve_club(f_club.id));
            assert!(!p_club.rival_ids.contains(&f_club.id));
            assert!(
                p_club.record.heritage.affiliations.iter().any(|h| h.club_id == f_club.id && h.kind == AffiliationKind::Feeder),
                "autonomously formed AI affiliate link must sync to heritage.affiliations"
            );
        }
    }
}
