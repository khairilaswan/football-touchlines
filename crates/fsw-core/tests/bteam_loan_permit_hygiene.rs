//! Regression tests for PR 2: B-team relegation cascade, loan caps, recalls,
//! work permits, embargoes, and unified reserve-club checks.

use fsw_core::career::extra::{clubhouse, fairplay, jobs, loans, registration};
use fsw_core::career::market::{self, Deal, DealKind, Offer, Stage, Terms};
use fsw_core::career::{self, bteams, Career, FixtureKind, FixtureResult, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Affiliation, AffiliationKind, CompetitionKind, Contract, ContractTerms, Homegrown, Id, Loan, LoanClauses, SquadRole, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

#[test]
fn bteam_loans_are_exempt_from_fifa_caps_and_send_enforces_max_age() {
    let (_pack, mut world, mut c) = setup(501, 1);
    let parent = c.club_id;
    let b_team = world.clubs.iter().find(|k| k.tier == 2).unwrap().id;
    let parent_name = world.club(parent).unwrap().short_name.clone();

    // Wire `b_team` as parent's official B team.
    if let Some(bc) = world.clubs.iter_mut().find(|k| k.id == b_team) {
        bc.name = format!("{parent_name} B");
        bc.short_name = format!("{parent_name} B");
        bc.record.heritage.affiliations.push(Affiliation {
            club_id: parent,
            kind: AffiliationKind::Parent,
            terms: "Reserve / B-team".into(),
            since: None,
        });
    }
    c.youth.b_teams = bteams::pairs(&world);
    assert_eq!(c.youth.b_teams.get(&parent), Some(&b_team));

    // Find two non-club-trained players at `parent`: make one 22 on 1 Sept (eligible for B team,
    // NOT FIFA U21-exempt!) and one 23 on 1 Sept (too old for B team).
    let year = if c.date.month >= 7 { c.date.year } else { c.date.year - 1 };
    let pids: Vec<Id> = world.squad(parent).filter(|p| p.loan.is_none() && p.contract.is_some()).take(2).map(|p| p.id).collect();
    let p22 = pids[0];
    let p23 = pids[1];
    for &(pid, age) in &[(p22, 22i32), (p23, 23i32)] {
        let p = world.players.iter_mut().find(|x| x.id == pid).unwrap();
        p.person.birth_date = Date::new(year - age, 3, 1);
        p.record.youth_club = None;
        p.record.trained_in = Some("FRA".into());
    }
    assert_ne!(world.player(p22).unwrap().homegrown_at(world.club(parent).unwrap()), Homegrown::ClubTrained);
    assert!(world.age(&world.player(p22).unwrap().person) > 21);

    // 1) Sending the 23-year-old directly must be rejected by MAX_AGE guard.
    assert!(bteams::send(&mut world, &c, p23).is_err(), "bteams::send must reject players over MAX_AGE (22)");

    // 2) Sending the 22-year-old non-club-trained player succeeds AND must count 0 toward FIFA loan caps!
    bteams::send(&mut world, &c, p22).unwrap();
    assert_eq!(registration::loans_counted(&world, parent), (0, 0, 0), "B-team send-down must not consume parent's FIFA loan-out cap");
    assert_eq!(registration::loans_counted(&world, b_team), (0, 0, 0), "B-team send-down must not consume B-team's domestic loan-in cap");

    // 3) Even if parent already has 6 external senior loans out, loan_check for its own B-team stays Ok.
    let ext_borrower = world.clubs.iter().find(|k| k.id != parent && k.id != b_team && k.tier == 2).unwrap().id;
    let mut ext_count = 0;
    for p in world.players.iter_mut() {
        if ext_count >= 6 {
            break;
        }
        if p.club_id == Some(parent) && p.id != p22 && p.id != p23 && p.loan.is_none() {
            p.person.birth_date = Date::new(year - 25, 1, 1);
            p.record.youth_club = None;
            p.club_id = Some(ext_borrower);
            p.loan = Some(Loan {
                parent_id: parent,
                until: Date::new(year + 1, 6, 30),
                wage_pct: 50,
                option_to_buy: None,
                clauses: LoanClauses::default(),
            });
            ext_count += 1;
        }
    }
    assert_eq!(registration::loans_counted(&world, parent).1, 6);
    assert!(
        registration::loan_check(&world, world.player(p23).unwrap(), parent, b_team).is_ok(),
        "internal B-team loan_check must remain exempt even when external loan-out cap is full"
    );
}

#[test]
fn loans_recall_allows_youth_at_max_seniors_and_parks_overflow_senior_in_left_out() {
    let (_pack, mut world, mut c) = setup(502, 1);
    let me = c.club_id;
    let borrower = world.clubs.iter().find(|k| k.id != me && k.tier == 2).unwrap().id;
    c.date = Date::new(c.season.year, 8, 10);
    world.meta.current_date = Some(c.date);

    // Fill `me` to MAX_SENIORS senior players.
    let adult = Date::new(c.season.year - 25, 2, 1);
    let template = world.squad(me).next().unwrap().clone();
    let mut next_id = world.players.iter().map(|p| p.id).max().unwrap() + 100;
    while world.squad(me).filter(|p| p.squad == SquadRole::Senior).count() < market::MAX_SENIORS() {
        let mut p = template.clone();
        p.id = next_id;
        next_id += 1;
        p.club_id = Some(me);
        p.loan = None;
        p.squad = SquadRole::Senior;
        p.person.birth_date = adult;
        p.record.trained_in = Some("ENG".into());
        p.contract = Some(Contract { wage_weekly: 2_000, expires: Date::new(c.season.year + 2, 6, 30), squad_number: None, release_clause: None, terms: ContractTerms::default() });
        world.players.push(p);
    }
    registration::daily(&world, &mut c);
    assert_eq!(registration::count(&world, &c).registered, 25);

    // Loan out a Youth player with an immediate recall clause -> MUST succeed despite MAX_SENIORS seniors!
    let mut youth_p = template.clone();
    youth_p.id = next_id;
    next_id += 1;
    youth_p.club_id = Some(borrower);
    youth_p.squad = SquadRole::Youth;
    youth_p.person.birth_date = Date::new(c.season.year - 18, 4, 1);
    youth_p.loan = Some(Loan {
        parent_id: me,
        until: Date::new(c.season.year + 1, 6, 30),
        wage_pct: 50,
        option_to_buy: None,
        clauses: LoanClauses { recall_from: Some(c.date), ..Default::default() },
    });
    let youth_id = youth_p.id;
    world.players.push(youth_p);
    loans::recall(&mut world, &mut c, youth_id).expect("recalling Youth player must not be blocked by MAX_SENIORS");
    assert_eq!(world.player(youth_id).unwrap().club_id, Some(me));

    // Free 1 senior slot (29 < 30, still 25 registered), recall an over-21 Senior player ->
    // recall succeeds AND parks him in `left_out` so registration stays legal!
    let drop_senior = world.squad(me).find(|p| p.squad == SquadRole::Senior && !registration::eligible(&c, p.id)).unwrap().id;
    world.players.iter_mut().find(|p| p.id == drop_senior).unwrap().club_id = None;
    let mut senior_loanee = template.clone();
    senior_loanee.id = next_id;
    senior_loanee.club_id = Some(borrower);
    senior_loanee.squad = SquadRole::Senior;
    senior_loanee.person.birth_date = adult;
    senior_loanee.loan = Some(Loan {
        parent_id: me,
        until: Date::new(c.season.year + 1, 6, 30),
        wage_pct: 50,
        option_to_buy: None,
        clauses: LoanClauses { recall_from: Some(c.date), ..Default::default() },
    });
    let senior_loanee_id = senior_loanee.id;
    world.players.push(senior_loanee);
    loans::recall(&mut world, &mut c, senior_loanee_id).expect("recalling Senior when < MAX_SENIORS must succeed");
    assert!(c.extra.registration.left_out.contains(&senior_loanee_id), "recalled over-21 senior at 25-man cap must be left unregistered");
    assert!(registration::problem(&world, &c).is_none(), "squad registration must remain legal after recall");
}

#[test]
fn permit_threshold_evaluates_national_team_reputation_and_embargo_persists_across_club_switch() {
    let (_pack, mut world, mut c) = setup(503, 1);
    let me = c.club_id;
    let other_t1 = world.clubs.iter().find(|k| k.id != me && k.tier == 1).unwrap().id;

    // Ensure ENG requires work permits with threshold 60, and set BRA (rep 90 >= 60) vs a low-rep nation (rep 30 < 60).
    if let Some(n) = world.nations.iter_mut().find(|n| n.code == "ENG") {
        n.record.profile.rules.work_permit = true;
        n.record.profile.rules.permit_threshold = 60;
    }
    if let Some(n) = world.nations.iter_mut().find(|n| n.code == "BRA") {
        n.record.reputation = 90;
    } else {
        let mut bra = world.nations[0].clone();
        bra.code = "BRA".into();
        bra.name = "Brazil".into();
        bra.record.reputation = 90;
        bra.record.profile.rules.bloc = None;
        world.nations.push(bra);
    }
    // Create a low-reputation non-EU nation in world.nations if not present.
    let low_code = "ZZZ";
    let mut low_nat = world.nations[0].clone();
    low_nat.code = low_code.into();
    low_nat.name = "Lowland".into();
    low_nat.record.reputation = 30;
    low_nat.record.profile.rules.bloc = None;
    world.nations.push(low_nat);

    let mut p = world.squad(other_t1).next().unwrap().clone();
    p.club_id = None;
    p.person.nationality = "BRA".into();
    p.person.identity = Default::default();
    p.person.birth_date = Date::new(c.season.year - 25, 1, 1);
    p.ability = 45;
    p.hidden.potential = 50;
    p.reputation.world = 10;

    // 0 caps for BRA -> still refused (no 0-cap loophole!).
    p.caps = 0;
    assert!(matches!(registration::permit(&world, &c, me, &p), registration::Permit::Refused(_)));

    // 5 caps for BRA (nation rep 90 >= 60) -> granted via national-team threshold!
    p.caps = 5;
    assert!(matches!(registration::permit(&world, &c, me, &p), registration::Permit::Granted(_)));

    // 5 caps for ZZZ (nation rep 30 < 60) -> refused!
    p.person.nationality = low_code.into();
    assert!(matches!(registration::permit(&world, &c, me, &p), registration::Permit::Refused(_)));

    // Embargo stored in `fairplay.embargoes[club_id]` must be enforced by `fairplay::embargo` and `signing_check`.
    let until = c.date.add_days(90);
    c.extra.fairplay.embargo_until = None;
    c.extra.fairplay.embargoes.insert(me, until);
    assert_eq!(fairplay::embargo(&c), Some(until));
    assert!(fairplay::signing_check(&c, 500_000).is_err(), "club-map embargo must block paid signings");
    assert!(fairplay::signing_check(&c, 0).is_ok(), "free signings remain allowed under embargo");

    // In-progress paid deal must collapse at accept_terms (`agree`) if an embargo starts after talks opened.
    let seller = world.clubs.iter().find(|k| k.id != me && k.tier == 2).unwrap().id;
    let target = world.squad(seller).find(|x| x.squad == SquadRole::Senior && x.loan.is_none()).unwrap().id;
    world.clubs.iter_mut().find(|k| k.id == me).unwrap().finances.transfer_budget = 50_000_000;
    world.clubs.iter_mut().find(|k| k.id == me).unwrap().finances.balance = 50_000_000;
    let deal_id = 7777;
    let terms = Terms {
        wage_weekly: 1_000,
        years: 2,
        signing_bonus: 0,
        release_clause: None,
        relegation_release: None,
        appearance_bonus: 0,
        goal_bonus: 0,
        role: market::Role::Rotation,
    };
    c.market.deals.push(Deal {
        id: deal_id,
        player_id: target,
        player_name: world.player(target).unwrap().person.full_name(),
        from: Some(seller),
        to: me,
        kind: DealKind::Permanent,
        stage: Stage::PersonalTerms,
        offer: Offer::fee(1_000_000),
        counter: None,
        demand: Some(terms.clone()),
        terms: None,
        agent_fee: 0,
        rounds: 1,
        terms_rounds: 0,
        created: c.date,
        updated: c.date,
        completes: None,
        note: String::new(),
        ai_next: None,
        bonuses: None,
        stalls: 0,
        preagreed: false,
    });
    market::sign_personal_terms(&mut world, &mut c, deal_id, terms).unwrap();
    let d = c.market.deals.iter().find(|d| d.id == deal_id).unwrap();
    assert_eq!(d.stage, Stage::Collapsed, "paid deal reaching agreement under active embargo must collapse");
    assert!(d.note.contains("embargo"), "collapse reason should mention embargo, got: {}", d.note);
}

#[test]
fn parent_relegation_forces_bteam_down_reprieves_club_and_blocks_same_summer_clash() {
    let (pack, mut world, mut c) = setup(504, 1);

    // Find Tiers 1, 2, and 3 leagues in England.
    let t1_comp = world.competitions.iter().find(|k| k.kind == CompetitionKind::League && k.tier == Some(1)).unwrap().id;
    let t2_comp = world.competitions.iter().find(|k| k.kind == CompetitionKind::League && k.tier == Some(2)).unwrap().id;
    let t3_comp = world.competitions.iter().find(|k| k.kind == CompetitionKind::League && k.tier == Some(3)).unwrap().id;

    let t1_size_before = world.clubs.iter().filter(|k| k.competition_id == t1_comp).count();
    let t2_size_before = world.clubs.iter().filter(|k| k.competition_id == t2_comp).count();
    let t3_size_before = world.clubs.iter().filter(|k| k.competition_id == t3_comp).count();

    // Pick a non-user Tier 1 club as `parent`, a Tier 2 club as `b_team`, and a second Tier 1 club
    // (`parent2`) + Tier 3 club (`b_team2`) for same-summer promotion collision testing.
    let t1_clubs: Vec<Id> = world.clubs.iter().filter(|k| k.competition_id == t1_comp && k.id != c.club_id).map(|k| k.id).collect();
    let parent1 = t1_clubs[0];
    let parent2 = t1_clubs[1];
    let b1 = world.clubs.iter().find(|k| k.competition_id == t2_comp).unwrap().id;
    let b2 = world.clubs.iter().find(|k| k.competition_id == t3_comp).unwrap().id;

    let p1_short = world.club(parent1).unwrap().short_name.clone();
    let p2_short = world.club(parent2).unwrap().short_name.clone();
    if let Some(bc) = world.clubs.iter_mut().find(|k| k.id == b1) {
        bc.name = format!("{p1_short} B");
        bc.short_name = format!("{p1_short} B");
        bc.record.heritage.affiliations.push(Affiliation {
            club_id: parent1,
            kind: AffiliationKind::Parent,
            terms: "Reserve / B-team".into(),
            since: None,
        });
    }
    if let Some(bc) = world.clubs.iter_mut().find(|k| k.id == b2) {
        bc.name = format!("{p2_short} B");
        bc.short_name = format!("{p2_short} B");
        bc.record.heritage.affiliations.push(Affiliation {
            club_id: parent2,
            kind: AffiliationKind::Parent,
            terms: "Reserve / B-team".into(),
            since: None,
        });
    }

    // Rig league fixture results so:
    // - `parent1` and `parent2` lose every Tier 1 match (guaranteed relegation to Tier 2).
    // - `b1` wins every Tier 2 match (safely stays up on merit, MUST be force-relegated to Tier 3!).
    // - `b2` wins every Tier 3 match (finishes 1st in Tier 3, MUST NOT promote into Tier 2 alongside `parent2`!).
    let make_res = |hg: u8, ag: u8| FixtureResult {
        home_goals: hg,
        away_goals: ag,
        extra_time: false,
        penalties: None,
        goals: vec![],
        attendance: 10_000,
        away_attendance: 500,
        stats: None,
        players: vec![],
        events: vec![],
        formations: None,
    };
    for f in &mut c.season.fixtures {
        if f.kind != FixtureKind::League {
            continue;
        }
        if f.home == parent1 || f.home == parent2 {
            f.result = Some(make_res(0, 3));
        } else if f.away == parent1 || f.away == parent2 {
            f.result = Some(make_res(3, 0));
        } else if f.home == b1 || f.home == b2 {
            f.result = Some(make_res(3, 0));
        } else if f.away == b1 || f.away == b2 {
            f.result = Some(make_res(0, 3));
        } else {
            f.result = Some(make_res(1, 1));
        }
    }
    // Remove unplayed non-league fixtures and step directly across rollover day.
    c.season.fixtures.retain(|f| f.result.is_some());
    c.date = c.season.rollover.add_days(-1);
    world.meta.current_date = Some(c.date);
    let _ = career::advance_day(&mut world, &mut c, &pack);

    let p1_after = world.club(parent1).unwrap();
    let b1_after = world.club(b1).unwrap();
    let p2_after = world.club(parent2).unwrap();
    let b2_after = world.club(b2).unwrap();

    assert_eq!(p1_after.tier, 2, "parent1 should be relegated to Tier 2");
    assert_eq!(b1_after.tier, 3, "b1 must be force-relegated to Tier 3 when parent1 drops to Tier 2");
    assert_ne!(p1_after.competition_id, b1_after.competition_id);

    assert_eq!(p2_after.tier, 2, "parent2 should be relegated to Tier 2");
    assert_eq!(b2_after.tier, 3, "b2 must be blocked from promoting into Tier 2 the same summer parent2 is relegated there");
    assert_ne!(p2_after.competition_id, b2_after.competition_id);

    // Every division must keep its exact club count!
    assert_eq!(world.clubs.iter().filter(|k| k.competition_id == t1_comp).count(), t1_size_before, "Tier 1 size preserved");
    assert_eq!(world.clubs.iter().filter(|k| k.competition_id == t2_comp).count(), t2_size_before, "Tier 2 size preserved");
    assert_eq!(world.clubs.iter().filter(|k| k.competition_id == t3_comp).count(), t3_size_before, "Tier 3 size preserved");
}

#[test]
fn parent_affiliated_reserve_club_is_excluded_uniformly() {
    let (_pack, mut world, c) = setup(505, 1);
    let parent = c.club_id;
    let res = world.clubs.iter().find(|k| k.tier == 2).unwrap().id;
    let parent_short = world.club(parent).unwrap().short_name.clone();

    // Name starts with parent's short_name (no " B" / " II" suffix!) + Parent affiliation ->
    // `is_reserve_team()` is FALSE, while `world.is_reserve_club(res)` is TRUE!
    if let Some(rc) = world.clubs.iter_mut().find(|k| k.id == res) {
        rc.name = format!("{parent_short} NextWave");
        rc.short_name = format!("{parent_short} NW");
        rc.record.heritage.affiliations.push(Affiliation {
            club_id: parent,
            kind: AffiliationKind::Parent,
            terms: "Affiliated development squad".into(),
            since: None,
        });
    }
    assert!(!world.club(res).unwrap().is_reserve_team(), "sanity: name-only check does not flag this club");
    assert!(world.is_reserve_club(res), "world.is_reserve_club must flag parent-affiliated reserve club");

    assert_eq!(clubhouse::monthly_takeover_chance(&world, &c, res), 0.0, "affiliated reserve club must not get takeover bids");
    let view = jobs::job_security_view(&world, &c);
    assert!(view.rows.iter().all(|r| r.club_id != res), "affiliated reserve club must be excluded from job security directory");
}
