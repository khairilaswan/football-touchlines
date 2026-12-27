//! Integration tests for Phase 2 of the FM-style club affiliation system:
//! - Board request -> 14-day shortlist -> candidate selection (`DomesticLoans`, `SeniorAffiliate`, `ScoutingYouth`)
//! - Senior Affiliate support for lower-tier clubs (annual income, 0%-wage U23 parent loans, rollover notices, unlink)
//! - Player loan willingness / refusal guard, immediate window recall clause, and active loanees UI
//! - Real First-Option matching-bid trigger in `market.rs` + exercising/declining notices
//! - Annual pre-season friendly clause (away at junior feeder, home vs senior affiliate, auto-arrange priority)

use fsw_core::career::extra::{clubhouse, loans, preseason};
use fsw_core::career::market::{self, Deal, DealKind, Offer, Stage};
use fsw_core::career::scouting::network;
use fsw_core::career::{self, pages, FixtureKind, Seat};
use fsw_core::date::Date;
use fsw_core::model::{AffiliationKind, Id, ParentClause, SquadRole, World};
use fsw_core::{generate, Pack};
use serde_json::json;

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

fn find_valid_lower_club(world: &World, parent: Id, target_tier: u8, exclude: &[Id]) -> Id {
    let me = world.club(parent).unwrap();
    world
        .clubs
        .iter()
        .find(|c| {
            c.id != parent
                && !exclude.contains(&c.id)
                && c.nation == me.nation
                && c.tier == target_tier
                && !world.is_reserve_club(c.id)
                && !me.rival_ids.contains(&c.id)
                && !c.rival_ids.contains(&parent)
        })
        .unwrap()
        .id
}

#[test]
fn board_search_shortlist_workflow_for_domestic_loans_and_scouting_partner() {
    let (_pack, mut world) = make_world(801);
    let club = pick_club(&world, 1);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    network::ensure(&world, &mut c);
    c.extra.clubhouse.affiliates.clear();
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 10_000_000;

    // 1. Ask board for a domestic loan feeder.
    clubhouse::request_affiliate_search(&world, &mut c, clubhouse::AffiliatePurpose::DomesticLoans).unwrap();
    let ready_on = c.extra.clubhouse.affiliate_search.as_ref().unwrap().ready_on;
    assert_eq!(ready_on, c.date.add_days(14));
    assert!(!c.extra.clubhouse.affiliate_search.as_ref().unwrap().done);
    assert_eq!(clubhouse::badge(&c), 0, "in-progress search should not badge yet");

    // 2. Advance to ready_on and tick clubhouse::daily -> shortlist arrives + inbox message + badge.
    let inbox_before = c.inbox.len();
    c.date = ready_on;
    world.meta.current_date = Some(c.date);
    clubhouse::daily(&mut world, &mut c);

    let search = c.extra.clubhouse.affiliate_search.as_ref().expect("shortlist ready");
    assert!(search.done);
    assert!(!search.candidates.is_empty() && search.candidates.len() <= 4);
    assert!(clubhouse::badge(&c) >= 1, "ready shortlist must show a badge");
    assert!(
        c.inbox[inbox_before..].iter().any(|m| m.subject == "Affiliate shortlist ready"),
        "board must send shortlist inbox notice"
    );

    // 3. Pick top candidate -> settles fee, syncs heritage, clears search, sets clauses.
    let chosen = search.candidates[0].club;
    clubhouse::pick_search_candidate(&mut world, &mut c, chosen).unwrap();
    assert!(c.extra.clubhouse.affiliate_search.is_none());
    let link = c.extra.clubhouse.affiliates.iter().find(|a| a.club == chosen).expect("chosen affiliate added");
    assert!(link.clauses.loans && link.clauses.first_option && link.clauses.annual_friendly && link.clauses.recall_anytime);
    assert!(world.club(club).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == chosen && a.kind == AffiliationKind::Feeder));

    // 4. Owner seat can also run a ScoutingYouth search immediately (no 90-day cooldown) and pick a partner.
    c.seat = Seat::club(true, true);
    clubhouse::request_affiliate_search(&world, &mut c, clubhouse::AffiliatePurpose::ScoutingYouth).unwrap();
    c.date = c.extra.clubhouse.affiliate_search.as_ref().unwrap().ready_on;
    world.meta.current_date = Some(c.date);
    clubhouse::daily(&mut world, &mut c);
    let partner_id = c.extra.clubhouse.affiliate_search.as_ref().unwrap().candidates[0].club;
    clubhouse::pick_search_candidate(&mut world, &mut c, partner_id).unwrap();
    assert!(c.scouting.partners.iter().any(|p| p.club == partner_id), "scouting partner must be registered");
    assert!(
        world.club(club).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == partner_id && a.kind == AffiliationKind::Partner),
        "scouting partner must sync to heritage.affiliations"
    );
}

#[test]
fn senior_affiliate_workflow_provides_income_free_parent_loans_and_rollover_notices() {
    let (_pack, mut world) = make_world(802);
    let club = pick_club(&world, 3);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.date = Date::new(c.season.year, 7, 10);
    world.meta.current_date = Some(c.date);

    // Clear any pre-existing senior affiliates on this tier-3 club so we test from scratch.
    for links in c.extra.clubhouse.ai_affiliates.values_mut() {
        links.retain(|a| a.club != club);
    }

    // Request a Senior Affiliate via board search.
    clubhouse::request_affiliate_search(&world, &mut c, clubhouse::AffiliatePurpose::SeniorAffiliate).unwrap();
    c.date = c.extra.clubhouse.affiliate_search.as_ref().unwrap().ready_on;
    world.meta.current_date = Some(c.date);
    clubhouse::daily(&mut world, &mut c);

    let search = c.extra.clubhouse.affiliate_search.as_ref().unwrap();
    assert!(search.done && !search.candidates.is_empty());
    let parent = search.candidates[0].club;
    let expected_income = search.candidates[0].yearly;
    world.clubs.iter_mut().find(|x| x.id == parent).unwrap().finances.balance = 50_000_000;

    let my_bal_before = world.club(club).unwrap().finances.balance;
    let my_comm_before = c.clubs[&club].ledger.commercial;
    clubhouse::pick_search_candidate(&mut world, &mut c, parent).unwrap();

    // Senior club pays annual fee to our tier-3 club and records heritage on both sides.
    assert_eq!(world.club(club).unwrap().finances.balance - my_bal_before, expected_income);
    assert_eq!(c.clubs[&club].ledger.commercial - my_comm_before, expected_income);
    assert!(clubhouse::senior_affiliates_of(&c, club).iter().any(|(p, _)| *p == parent));
    assert!(world.club(parent).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == club && a.kind == AffiliationKind::Feeder));
    assert!(world.club(club).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == parent && a.kind == AffiliationKind::Parent));

    // Request a 0%-wage U23 loan from the Senior Affiliate's surplus players.
    let cands = clubhouse::parent_loan_candidates(&world, &c, parent);
    assert!(!cands.is_empty(), "top-tier senior affiliate should have U23 surplus loan candidates");
    let loanee_id = cands[0].id;
    let hist_before = c.market.history.len();
    clubhouse::request_parent_loan(&mut world, &mut c, loanee_id, parent).unwrap();

    let loanee = world.player(loanee_id).unwrap();
    assert_eq!(loanee.club_id, Some(club));
    let loan = loanee.loan.as_ref().expect("loan active");
    assert_eq!(loan.parent_id, parent);
    assert_eq!(loan.wage_pct, 0, "senior affiliate loan must have 0% wage contribution");
    assert_eq!(loan.clauses.vs_parent, ParentClause::BarredAll);
    assert_eq!(c.market.history.len(), hist_before + 1);

    // Rollover renews the Senior Affiliate payment into our new season commercial ledger.
    c.clubs.get_mut(&club).unwrap().ledger = Default::default();
    c.season.year += 1;
    clubhouse::new_season(&mut world, &mut c);
    assert_eq!(c.clubs[&club].ledger.commercial, expected_income, "senior affiliate renewal must credit junior club's new-season ledger");

    // If our club is promoted into the senior club's tier, rollover terminates it and notifies our inbox.
    let parent_tier = world.club(parent).unwrap().tier;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().tier = parent_tier;
    let inbox_before = c.inbox.len();
    c.season.year += 1;
    clubhouse::new_season(&mut world, &mut c);
    assert!(clubhouse::senior_affiliates_of(&c, club).is_empty(), "same-tier senior affiliate must end at rollover");
    assert!(
        c.inbox[inbox_before..].iter().any(|m| m.subject == "Senior affiliate link ended"),
        "junior user club must receive inbox notice when senior affiliate lapses"
    );
}

#[test]
fn player_willingness_blocks_star_demotion_allows_prospect_with_immediate_recall_and_shows_loanees() {
    let (_pack, mut world) = make_world(803);
    let club = pick_club(&world, 1);
    let feeder = find_valid_lower_club(&world, club, 3, &[]);

    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);
    c.extra.clubhouse.affiliates.clear();
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 10_000_000;
    clubhouse::link(&mut world, &mut c, feeder).unwrap();

    let kids: Vec<Id> = world
        .squad(club)
        .filter(|p| p.loan.is_none() && p.contract.is_some() && (18..=22).contains(&world.age(&p.person)))
        .take(2)
        .map(|p| p.id)
        .collect();
    assert_eq!(kids.len(), 2);
    let (star_id, prospect_id) = (kids[0], kids[1]);

    // Make star_id a 92-rated ambitious first-team senior player; prospect_id a 58-rated youngster.
    for p in world.players.iter_mut() {
        if p.id == star_id {
            p.squad = SquadRole::Senior;
            p.ability = 92;
            p.hidden.personality.ambition = 85;
        } else if p.id == prospect_id {
            p.ability = 58;
            p.hidden.personality.ambition = 55;
        }
    }

    // Star player refuses to drop down to Tier 3.
    assert_eq!(
        clubhouse::loan_willingness(&world, club, feeder, world.player(star_id).unwrap()),
        clubhouse::LoanWillingness::Refuses
    );
    assert!(clubhouse::send(&mut world, &mut c, star_id, feeder).is_err(), "refusing star player must block affiliate loan");

    // Prospect accepts, gets immediate window recall clause, and appears on the Affiliates UI with Recall.
    assert_ne!(
        clubhouse::loan_willingness(&world, club, feeder, world.player(prospect_id).unwrap()),
        clubhouse::LoanWillingness::Refuses
    );
    clubhouse::send(&mut world, &mut c, prospect_id, feeder).unwrap();
    let p_after = world.player(prospect_id).unwrap();
    assert_eq!(p_after.club_id, Some(feeder));
    assert_eq!(p_after.loan.as_ref().unwrap().clauses.recall_from, Some(c.date), "affiliate loan allows immediate window recall");

    let page = pages::view(&world, &c, "clubhouse", &json!({})).unwrap();
    let aff_tab = page.tabs.iter().find(|t| t.key == "affiliates").unwrap();
    let tab_json = serde_json::to_string(aff_tab).unwrap();
    assert!(tab_json.contains("Players currently on loan there"), "affiliates card must show active loanees table");
    assert!(tab_json.contains(&p_after.person.full_name()), "loaned player must appear in active loanees table");

    // Can recall immediately inside the open transfer window without waiting 90 days.
    loans::recall(&mut world, &mut c, prospect_id).unwrap();
    assert_eq!(world.player(prospect_id).unwrap().club_id, Some(club));
    assert!(world.player(prospect_id).unwrap().loan.is_none());
}

#[test]
fn first_option_matching_bid_triggers_on_rival_acceptance_and_opens_personal_terms() {
    let (_pack, mut world) = make_world(804);
    let club = pick_club(&world, 1);
    let feeder = find_valid_lower_club(&world, club, 3, &[]);
    let rival_buyer = world
        .clubs
        .iter()
        .find(|x| x.id != club && x.id != feeder && x.tier == 2 && !world.is_reserve_club(x.id))
        .unwrap()
        .id;

    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);
    c.extra.clubhouse.affiliates.clear();
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 50_000_000;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.transfer_budget = 20_000_000;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.wage_budget_weekly = 2_000_000;
    clubhouse::link(&mut world, &mut c, feeder).unwrap();

    // Pick a contracted player at the feeder club and give a rival club a generous permanent bid ready to accept.
    let target = world
        .squad(feeder)
        .find(|p| p.loan.is_none() && p.contract.is_some() && world.age(&p.person) <= 23)
        .unwrap()
        .clone();
    let target_id = target.id;
    let generous_fee = 2_000_000;
    world.clubs.iter_mut().find(|x| x.id == rival_buyer).unwrap().finances.balance = generous_fee * 4;
    world.clubs.iter_mut().find(|x| x.id == rival_buyer).unwrap().finances.transfer_budget = generous_fee * 4;

    let rival_deal_id = 77_001;
    c.market.deals.push(Deal {
        id: rival_deal_id,
        player_id: target_id,
        player_name: target.person.full_name(),
        from: Some(feeder),
        to: rival_buyer,
        kind: DealKind::Permanent,
        offer: Offer::fee(generous_fee),
        counter: None,
        demand: None,
        terms: None,
        agent_fee: 0,
        stage: Stage::ClubTalks,
        rounds: 1,
        terms_rounds: 0,
        created: c.date.add_days(-1),
        updated: c.date.add_days(-1),
        completes: None,
        ai_next: Some(c.date),
        note: String::new(),
        bonuses: None,
        stalls: 0,
        preagreed: false,
    });

    // Tick market::daily -> feeder accepts rival's generous bid -> open_terms triggers first-option notice!
    let inbox_before = c.inbox.len();
    market::daily(&mut world, &mut c);

    let rival_deal = c.market.deals.iter().find(|d| d.id == rival_deal_id).unwrap();
    assert_eq!(rival_deal.stage, Stage::PersonalTerms, "rival deal should move to PersonalTerms");
    assert!(
        rival_deal.ai_next.is_some_and(|dt| dt >= c.date.add_days(4)),
        "rival AI deal must wait so user has a window to match the first-option bid"
    );
    let notice = c
        .extra
        .clubhouse
        .first_options
        .iter()
        .find(|f| f.player_id == target_id)
        .expect("first-option notice must be triggered");
    assert_eq!(notice.seller, feeder);
    assert_eq!(notice.fee, generous_fee);
    assert!(clubhouse::badge(&c) >= 1);
    assert!(c.inbox[inbox_before..].iter().any(|m| m.subject.starts_with("First option:")));

    // Exercise matching bid via clubhouse command -> immediately opens a PersonalTerms deal at matched fee.
    clubhouse::run(&mut world, &mut c, "match_first_option", &json!({ "player": target_id })).unwrap();
    assert!(c.extra.clubhouse.first_options.is_empty(), "first-option notice cleared once matched");
    let matched = c
        .market
        .deals
        .iter()
        .find(|d| d.player_id == target_id && d.to == club && d.open())
        .expect("matched deal created for user club");
    assert_eq!(matched.stage, Stage::PersonalTerms, "matched first-option bid must skip club talks straight to PersonalTerms");
    assert_eq!(matched.offer.fee, generous_fee);
}

#[test]
fn annual_affiliate_friendly_schedules_away_for_feeder_home_for_senior_and_in_auto_arrange() {
    let (_pack, mut world) = make_world(805);
    let top_club = pick_club(&world, 1);
    let feeder = find_valid_lower_club(&world, top_club, 3, &[]);

    // 1. Parent club arranging annual friendly against junior feeder -> AWAY at feeder's ground.
    let mut c = career::new_career(&mut world, top_club, Seat::club(true, true)).unwrap();
    c.date = Date::new(c.season.year, 7, 2);
    world.meta.current_date = Some(c.date);
    c.extra.clubhouse.affiliates.clear();
    world.clubs.iter_mut().find(|x| x.id == top_club).unwrap().finances.balance = 10_000_000;
    clubhouse::link(&mut world, &mut c, feeder).unwrap();

    clubhouse::arrange_affiliate_friendly(&world, &mut c, feeder).unwrap();
    let f = c
        .season
        .fixtures
        .iter()
        .find(|f| f.kind == FixtureKind::Friendly && f.home == feeder && f.away == top_club)
        .expect("junior affiliate friendly must be hosted by the feeder club (away for parent)");
    assert!(f.date > c.date);
    assert!(clubhouse::arrange_affiliate_friendly(&world, &mut c, feeder).is_err(), "cannot book two annual friendlies in same season");

    // 2. Auto-arrange in preseason prioritizes the annual affiliate friendly when not yet booked.
    c.season.fixtures.retain(|x| x.kind != FixtureKind::Friendly);
    c.extra.clubhouse.affiliates[0].friendly_year = 0;
    c.extra.preseason.arranged = 0;
    let arranged = preseason::at_start(&world, &mut c);
    assert!(arranged > 0);
    assert!(
        c.season.fixtures.iter().any(|f| f.kind == FixtureKind::Friendly && f.home == feeder && f.away == top_club),
        "preseason::at_start must prioritize scheduling the annual affiliate friendly"
    );

    // 3. Junior club arranging annual friendly against its Senior Affiliate -> HOME at junior club's ground.
    let mut c_jr = career::new_career(&mut world, feeder, Seat::club(true, true)).unwrap();
    c_jr.date = Date::new(c_jr.season.year, 7, 2);
    world.meta.current_date = Some(c_jr.date);
    clubhouse::arrange_affiliate_friendly(&world, &mut c_jr, top_club).unwrap();
    assert!(
        c_jr.season.fixtures.iter().any(|f| f.kind == FixtureKind::Friendly && f.home == feeder && f.away == top_club),
        "senior affiliate friendly must be hosted by the junior club (home for junior)"
    );
}
