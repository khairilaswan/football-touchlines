//! Regression tests for Phase 1 of the club affiliation unification & hardening:
//! - Heritage <-> clubhouse <-> scouting partner sync and career seeding
//! - Per-club & AI persistence across club switches and season rollovers
//! - Promotion/relegation termination + rival & B-team exclusion
//! - `clubhouse::send()` alignment (registration, embargo, intl duty, active deals, contract/age, history)
//! - Affiliates UI fog-of-war fix (no `hidden.potential` sort) and role/takeover guards
//! - `AffiliationKind::Reserve` vs independent regional feeder classification
//! - Cooldown preservation on unaffordable requests, owner coverage, and lump-sum projection math

use fsw_core::career::extra::{clubhouse, jobs};
use fsw_core::career::market::{Deal, DealKind, Offer, Stage};
use fsw_core::career::roles::PersonSeat;
use fsw_core::career::scouting::network;
use fsw_core::career::{self, pages, Career, Seat};
use fsw_core::date::Date;
use fsw_core::model::{Affiliation, AffiliationKind, Id, OwnerKind, World};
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
fn heritage_feeders_seed_on_start_and_sync_bidirectionally_on_link_and_unlink() {
    let (_pack, mut world) = make_world(701);
    let user_club = pick_club(&world, 1);
    let ai_club = world
        .clubs
        .iter()
        .find(|c| c.id != user_club && c.tier == 1 && !world.is_reserve_club(c.id))
        .unwrap()
        .id;
    let user_feeder = find_valid_lower_club(&world, user_club, 3, &[]);
    let ai_feeder = find_valid_lower_club(&world, ai_club, 3, &[user_feeder]);
    let second_feeder = find_valid_lower_club(&world, user_club, 2, &[user_feeder, ai_feeder]);

    // Pre-seed heritage affiliations before career start (as worldgen / database packs do).
    for (p, f) in [(user_club, user_feeder), (ai_club, ai_feeder)] {
        world.clubs.iter_mut().find(|c| c.id == p).unwrap().record.heritage.affiliations.push(Affiliation {
            club_id: f,
            kind: AffiliationKind::Feeder,
            since: Some(2023),
            terms: "Loans and first option on young players".into(),
        });
        world.clubs.iter_mut().find(|c| c.id == f).unwrap().record.heritage.affiliations.push(Affiliation {
            club_id: p,
            kind: AffiliationKind::Parent,
            since: Some(2023),
            terms: "Loans and first option on young players".into(),
        });
    }

    let mut c = career::new_career(&mut world, user_club, Seat::club(true, true)).unwrap();

    // User's heritage feeder is imported into clubhouse.affiliates; AI's into ai_affiliates.
    assert!(
        c.extra.clubhouse.affiliates.iter().any(|a| a.club == user_feeder),
        "pre-existing heritage feeder must be imported into clubhouse.affiliates"
    );
    assert!(
        c.extra.clubhouse.ai_affiliates.get(&ai_club).is_some_and(|v| v.iter().any(|a| a.club == ai_feeder)),
        "pre-existing AI heritage feeder must be imported into clubhouse.ai_affiliates"
    );

    // Cannot pay to re-link the already-imported feeder.
    world.clubs.iter_mut().find(|x| x.id == user_club).unwrap().finances.balance = 5_000_000;
    assert!(clubhouse::link(&mut world, &mut c, user_feeder).is_err(), "must not allow paying to re-link an existing heritage feeder");

    // Linking a new club updates heritage.affiliations on both clubs.
    clubhouse::link(&mut world, &mut c, second_feeder).unwrap();
    assert!(
        world.club(user_club).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == second_feeder && a.kind == AffiliationKind::Feeder),
        "link() must record Feeder on parent heritage"
    );
    assert!(
        world.club(second_feeder).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == user_club && a.kind == AffiliationKind::Parent),
        "link() must record reciprocal Parent on feeder heritage"
    );

    // Unlinking removes from both clubhouse and heritage, and rejects unlinking a non-affiliate.
    clubhouse::unlink(&mut world, &mut c, second_feeder).unwrap();
    assert!(!c.extra.clubhouse.affiliates.iter().any(|a| a.club == second_feeder));
    assert!(!world.club(user_club).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == second_feeder && a.kind == AffiliationKind::Feeder));
    assert!(!world.club(second_feeder).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == user_club && a.kind == AffiliationKind::Parent));
    assert!(clubhouse::unlink(&mut world, &mut c, second_feeder).is_err(), "unlinking a non-affiliate must return Err");
}

#[test]
fn affiliates_and_scouting_partners_persist_across_club_switch_and_renew_for_ai() {
    let (pack, mut world) = make_world(702);
    let club_a = pick_club(&world, 1);
    let club_b = world
        .clubs
        .iter()
        .find(|c| c.id != club_a && c.tier == 1 && !world.is_reserve_club(c.id))
        .unwrap()
        .id;
    let feeder_a = find_valid_lower_club(&world, club_a, 3, &[]);

    let mut c = career::new_career(&mut world, club_a, Seat::club(false, true)).unwrap();
    network::ensure(&world, &mut c);
    world.clubs.iter_mut().find(|x| x.id == club_a).unwrap().finances.balance = 10_000_000;
    clubhouse::link(&mut world, &mut c, feeder_a).unwrap();
    let aff_yearly = c.extra.clubhouse.affiliates.iter().find(|a| a.club == feeder_a).unwrap().yearly;

    let partner_a = network::partner_candidates(&world, &c)[0].0;
    let partner_bal_before = world.club(partner_a).unwrap().finances.balance;
    let partner_comm_before = c.clubs[&partner_a].ledger.commercial;
    network::add_partner(&mut world, &mut c, partner_a).unwrap();
    let partner_fee = network::partner_price(&world, &c);
    assert_eq!(
        world.club(partner_a).unwrap().finances.balance - partner_bal_before,
        partner_fee,
        "adding a scouting partner must credit the partner club's balance"
    );
    assert_eq!(
        c.clubs[&partner_a].ledger.commercial - partner_comm_before,
        partner_fee,
        "adding a scouting partner must credit the partner club's commercial ledger"
    );
    assert!(
        world.club(club_a).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == partner_a && a.kind == AffiliationKind::Partner),
        "add_partner must sync heritage.affiliations"
    );

    // Switch to club_b.
    let offer_job = |career: &mut Career, target: Id| {
        career.extra.jobs.openings.push(jobs::Opening {
            club: target,
            since: career.date,
            closes: career.date.add_days(14),
            approach: true,
            stage: Some(jobs::Stage::Offered),
            answers: Vec::new(),
            wage: 50_000,
            years: 2,
            reply_on: None,
        });
    };
    offer_job(&mut c, club_b);
    jobs::take_job(&mut world, &mut c, &pack, club_b).unwrap();

    // Club A's affiliate, cooldown, and scouting partners are preserved in AI maps; Club B does not inherit them.
    assert!(c.extra.clubhouse.affiliates.iter().all(|a| a.club != feeder_a));
    assert!(c.extra.clubhouse.ai_affiliates.get(&club_a).is_some_and(|v| v.iter().any(|a| a.club == feeder_a)));
    assert!(c.extra.clubhouse.ai_affiliate_asked.contains_key(&club_a));
    assert!(c.extra.clubhouse.ai_partners.get(&club_a).is_some_and(|v| v.iter().any(|p| p.club == partner_a)));

    // Season rollover renews AI Club A's affiliate and books both ledgers.
    c.clubs.get_mut(&club_a).unwrap().ledger = Default::default();
    c.clubs.get_mut(&feeder_a).unwrap().ledger = Default::default();
    c.season.year += 1;
    clubhouse::new_season(&mut world, &mut c);
    assert_eq!(c.clubs[&club_a].ledger.fees_and_bonuses, aff_yearly, "AI affiliate renewal must debit parent ledger");
    assert_eq!(c.clubs[&feeder_a].ledger.commercial, aff_yearly, "AI affiliate renewal must credit feeder ledger");

    // Switch back to club_a: affiliates, cooldown, and scouting partners return!
    offer_job(&mut c, club_a);
    jobs::take_job(&mut world, &mut c, &pack, club_a).unwrap();
    assert!(c.extra.clubhouse.affiliates.iter().any(|a| a.club == feeder_a), "Club A affiliates restored on return");
    assert!(c.extra.clubhouse.affiliate_asked.is_some(), "Club A board cooldown restored on return");
    assert!(c.scouting.partners.iter().any(|p| p.club == partner_a), "Club A scouting partners restored on return");
}

#[test]
fn promotion_relegation_terminates_affiliate_and_suitable_excludes_rivals_and_bteams() {
    let (_pack, mut world) = make_world(703);
    let club = pick_club(&world, 1);
    let rival_t2 = find_valid_lower_club(&world, club, 2, &[]);
    let bteam_t2 = find_valid_lower_club(&world, club, 2, &[rival_t2]);
    let clean_t2 = find_valid_lower_club(&world, club, 2, &[rival_t2, bteam_t2]);

    // Mark rival_t2 as a rival and bteam_t2 as a Reserve/B-team.
    world.clubs.iter_mut().find(|c| c.id == club).unwrap().rival_ids.push(rival_t2);
    world.clubs.iter_mut().find(|c| c.id == bteam_t2).unwrap().record.heritage.affiliations.push(Affiliation {
        club_id: club,
        kind: AffiliationKind::Reserve,
        since: Some(2015),
        terms: "Reserve / B-team".into(),
    });

    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    network::ensure(&world, &mut c);
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 10_000_000;

    assert!(clubhouse::link(&mut world, &mut c, rival_t2).is_err(), "rivals must be excluded from affiliates");
    assert!(clubhouse::link(&mut world, &mut c, bteam_t2).is_err(), "reserve/B-teams must be excluded from affiliates");
    assert!(network::add_partner(&mut world, &mut c, rival_t2).is_err(), "rivals must be excluded from scouting partners");
    assert!(network::add_partner(&mut world, &mut c, bteam_t2).is_err(), "reserve/B-teams must be excluded from scouting partners");

    // Link a valid lower-tier club, then simulate it being promoted into our division.
    clubhouse::link(&mut world, &mut c, clean_t2).unwrap();
    world.clubs.iter_mut().find(|x| x.id == clean_t2).unwrap().tier = 1;

    // Mid-season send() must also refuse a same-tier affiliate.
    let kid = world.squad(club).find(|p| p.loan.is_none() && p.contract.is_some() && (17..=23).contains(&world.age(&p.person))).unwrap().id;
    assert!(clubhouse::send(&mut world, &mut c, kid, clean_t2).is_err(), "send() must reject same-division affiliate");

    // Rollover automatically ends the link, cleans heritage, and sends an inbox message.
    let inbox_before = c.inbox.len();
    c.season.year += 1;
    clubhouse::new_season(&mut world, &mut c);
    assert!(!c.extra.clubhouse.affiliates.iter().any(|a| a.club == clean_t2), "same-division affiliate must terminate at rollover");
    assert!(!world.club(club).unwrap().record.heritage.affiliations.iter().any(|a| a.club_id == clean_t2 && a.kind == AffiliationKind::Feeder));
    assert!(
        c.inbox[inbox_before..].iter().any(|m| m.subject == "Affiliate link ended" && m.body.contains("division")),
        "user must receive an inbox message when promotion/relegation terminates an affiliate link"
    );
}

#[test]
fn send_enforces_eligibility_guards_cleans_registration_and_logs_transfer_history() {
    let (_pack, mut world) = make_world(704);
    let club = pick_club(&world, 1);
    let feeder = find_valid_lower_club(&world, club, 3, &[]);

    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    // Ensure we are inside the summer transfer window.
    c.date = Date::new(c.season.year, 7, 15);
    world.meta.current_date = Some(c.date);
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 10_000_000;
    clubhouse::link(&mut world, &mut c, feeder).unwrap();

    let kid = world
        .squad(club)
        .find(|p| {
            p.loan.is_none()
                && p.contract.is_some()
                && (18..=22).contains(&world.age(&p.person))
                && clubhouse::loan_willingness(&world, club, feeder, p) != clubhouse::LoanWillingness::Refuses
        })
        .unwrap()
        .id;

    // 1. Transfer embargo at affiliate blocks send().
    c.extra.fairplay.embargoes.insert(feeder, c.date.add_days(30));
    assert!(clubhouse::send(&mut world, &mut c, kid, feeder).is_err(), "affiliate embargo must block send()");
    c.extra.fairplay.embargoes.remove(&feeder);

    // 2. International duty blocks send().
    c.intl.away.insert(kid, (c.date.add_days(-1), c.date.add_days(5), "ENG".into()));
    assert!(clubhouse::send(&mut world, &mut c, kid, feeder).is_err(), "international duty must block send()");
    c.intl.away.remove(&kid);

    // 3. Active negotiation blocks send().
    c.market.deals.push(Deal {
        id: 999,
        player_id: kid,
        player_name: "Test".into(),
        from: Some(club),
        to: feeder,
        kind: DealKind::Loan,
        offer: Offer::fee(0),
        counter: None,
        demand: None,
        terms: None,
        agent_fee: 0,
        stage: Stage::ClubTalks,
        rounds: 1,
        terms_rounds: 0,
        created: c.date,
        updated: c.date,
        completes: None,
        ai_next: None,
        note: String::new(),
        bonuses: None,
        stalls: 0,
        preagreed: false,
    });
    assert!(clubhouse::send(&mut world, &mut c, kid, feeder).is_err(), "active deal must block send()");
    c.market.deals.clear();

    // 4. Uncontracted player is blocked.
    let saved_contract = world.players.iter_mut().find(|p| p.id == kid).unwrap().contract.take();
    assert!(clubhouse::send(&mut world, &mut c, kid, feeder).is_err(), "uncontracted player must be blocked");
    world.players.iter_mut().find(|p| p.id == kid).unwrap().contract = saved_contract;

    // 5. Under-17 player is blocked (age floor matches UI's 17..=23).
    let saved_dob = world.player(kid).unwrap().person.birth_date;
    world.players.iter_mut().find(|p| p.id == kid).unwrap().person.birth_date = Date::new(c.date.year - 16, 1, 1);
    assert!(clubhouse::send(&mut world, &mut c, kid, feeder).is_err(), "under-17 player must be blocked");
    world.players.iter_mut().find(|p| p.id == kid).unwrap().person.birth_date = saved_dob;

    // 6. Successful send clears registration left_out/ai_left_out/ai_synced_day, ensures player entry, and logs market.history.
    c.extra.registration.left_out.insert(kid);
    c.extra.registration.ai_left_out.insert(kid);
    c.extra.registration.ai_synced_day = Some(c.date);
    c.players.remove(&kid);
    let hist_before = c.market.history.len();

    clubhouse::send(&mut world, &mut c, kid, feeder).unwrap();

    assert!(!c.extra.registration.left_out.contains(&kid), "left_out must be cleared on affiliate loan");
    assert!(!c.extra.registration.ai_left_out.contains(&kid), "ai_left_out must be cleared on affiliate loan");
    assert!(c.extra.registration.ai_synced_day.is_none(), "ai_synced_day must be invalidated on affiliate loan");
    assert!(c.players.contains_key(&kid), "career.players entry must exist after affiliate loan");
    assert_eq!(c.market.history.len(), hist_before + 1, "affiliate loan must append to career.market.history");
    let rec = c.market.history.last().unwrap();
    assert_eq!(rec.player_id, kid);
    assert_eq!(rec.from, Some(club));
    assert_eq!(rec.to, Some(feeder));
    assert_eq!(rec.kind, DealKind::Loan);
}

#[test]
fn affiliates_ui_does_not_leak_hidden_potential_and_enforces_role_and_takeover_guards() {
    let (_pack, mut world) = make_world(705);
    let club = pick_club(&world, 1);
    let feeder = find_valid_lower_club(&world, club, 3, &[]);

    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 10_000_000;
    clubhouse::link(&mut world, &mut c, feeder).unwrap();

    // Pick two young contracted players and give one higher visible ability / low PA,
    // and the other lower visible ability / max hidden PA.
    let kids: Vec<Id> = world
        .squad(club)
        .filter(|p| p.loan.is_none() && p.contract.is_some() && (17..=23).contains(&world.age(&p.person)))
        .take(2)
        .map(|p| p.id)
        .collect();
    assert_eq!(kids.len(), 2);
    let (high_ca, high_pa) = (kids[0], kids[1]);
    let dob = Date::new(c.date.year - 19, 1, 1);
    for p in world.players.iter_mut() {
        if p.id == high_ca {
            p.person.birth_date = dob;
            p.ability = 95;
            p.hidden.potential = 50;
        } else if p.id == high_pa {
            p.person.birth_date = dob;
            p.ability = 90;
            p.hidden.potential = 99;
        }
    }

    let page = pages::view(&world, &c, "clubhouse", &json!({})).unwrap();
    let aff_tab = page.tabs.iter().find(|t| t.key == "affiliates").unwrap();
    let tab_json = serde_json::to_string(aff_tab).unwrap();
    let high_ca_name = world.player(high_ca).unwrap().person.full_name();
    let high_pa_name = world.player(high_pa).unwrap().person.full_name();
    let pos_ca = tab_json.find(&high_ca_name).expect("high_ca player in affiliates table");
    let pos_pa = tab_json.find(&high_pa_name).expect("high_pa player in affiliates table");
    assert!(pos_ca < pos_pa, "affiliates UI must sort by visible ability rather than hidden.potential");

    // Takeover freeze blocks link and unlink for non-owner club seats.
    c.seat = Seat::club(false, true);
    c.extra.clubhouse.takeover = Some(clubhouse::Bid {
        name: "Consortium".into(),
        kind: OwnerKind::Consortium,
        style: Default::default(),
        announced: c.date,
        completes: c.date.add_days(20),
        wants_own_manager: false,
    });
    let second = find_valid_lower_club(&world, club, 2, &[feeder]);
    assert!(clubhouse::link(&mut world, &mut c, second).is_err(), "takeover freeze must block link()");
    assert!(clubhouse::unlink(&mut world, &mut c, feeder).is_err(), "takeover freeze must block unlink()");
    c.extra.clubhouse.takeover = None;

    // Player-career seat (seat.person.is_some()) cannot link or unlink even if at_club flags were set.
    c.seat.person = Some(PersonSeat::Footballer { id: high_ca });
    assert!(clubhouse::link(&mut world, &mut c, second).is_err(), "player-career user must not be able to link affiliates");
    assert!(clubhouse::unlink(&mut world, &mut c, feeder).is_err(), "player-career user must not be able to unlink affiliates");
}

#[test]
fn regional_feeder_sharing_name_prefix_is_not_misclassified_as_bteam() {
    let (_pack, mut world) = make_world(706);
    let parent = pick_club(&world, 1);
    let feeder = find_valid_lower_club(&world, parent, 3, &[]);
    let reserve = find_valid_lower_club(&world, parent, 3, &[feeder]);

    // Give parent a >=4-char short_name and give the independent regional feeder a name sharing that prefix.
    {
        let p = world.clubs.iter_mut().find(|c| c.id == parent).unwrap();
        p.name = "Northbridge United".into();
        p.short_name = "Northbridge".into();
    }
    {
        let f = world.clubs.iter_mut().find(|c| c.id == feeder).unwrap();
        f.name = "Northbridge Rovers".into();
        f.short_name = "N. Rovers".into();
        f.record.heritage.affiliations.push(Affiliation {
            club_id: parent,
            kind: AffiliationKind::Parent,
            since: Some(2020),
            terms: "Loans and first option on young players".into(),
        });
    }
    {
        let r = world.clubs.iter_mut().find(|c| c.id == reserve).unwrap();
        r.name = "Northbridge Academy XI".into();
        r.short_name = "N. Acad".into();
        r.record.heritage.affiliations.push(Affiliation {
            club_id: parent,
            kind: AffiliationKind::Reserve,
            since: Some(2020),
            terms: "Second squad".into(),
        });
    }

    assert!(
        !world.is_reserve_club(feeder),
        "independent regional feeder sharing town/name prefix must NOT be classified as a reserve/B-team"
    );
    assert!(world.is_reserve_club(reserve), "AffiliationKind::Reserve club must be classified as a reserve/B-team");
    assert_eq!(world.parent_club(reserve), Some(parent));
}

#[test]
fn cooldown_preserved_when_unaffordable_owner_covers_shortfall_and_projection_not_inflated() {
    let (_pack, mut world) = make_world(707);
    let club = pick_club(&world, 1);
    let feeder = find_valid_lower_club(&world, club, 3, &[]);
    let second = find_valid_lower_club(&world, club, 2, &[feeder]);

    // Non-owner manager with empty bank balance: unaffordable link must NOT burn the 90-day cooldown.
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.extra.clubhouse.affiliates.clear();
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 0;
    assert!(clubhouse::link(&mut world, &mut c, feeder).is_err());
    assert!(c.extra.clubhouse.affiliate_asked.is_none(), "unaffordable request must not burn 90-day board cooldown");

    // Once funds exist, proposing the same day succeeds.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 5_000_000;
    clubhouse::link(&mut world, &mut c, feeder).unwrap();
    assert!(c.extra.clubhouse.affiliate_asked.is_some());

    // Early-season projection (week 1) must NOT extrapolate the lump-sum annual affiliate fee by ~50x.
    c.date = Date::new(c.season.year, 7, 2);
    let aff_yearly = c.extra.clubhouse.affiliates.iter().find(|a| a.club == feeder).unwrap().yearly;
    c.clubs.get_mut(&club).unwrap().ledger = Default::default();
    c.clubs.get_mut(&club).unwrap().ledger.fees_and_bonuses = aff_yearly;
    let page = pages::view(&world, &c, "clubhouse", &json!({})).unwrap();
    let money_tab = page.tabs.iter().find(|t| t.key == "money").unwrap();
    let money_json = serde_json::to_string(money_tab).unwrap();
    // Both "So far" and "Full season at this rate" should show the same single yearly fee (not 50x).
    let formatted = fsw_core::career::market::money(-aff_yearly);
    let count = money_json.matches(&formatted).count();
    assert!(
        count >= 2,
        "expected lump-sum annual affiliate fee ({formatted}) to appear un-extrapolated in both 'So far' and 'Full season' columns; json={money_json}"
    );

    // Non-owner club unable to pay at rollover drops the link and receives an inbox notice.
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 0;
    let inbox_before = c.inbox.len();
    c.season.year += 1;
    clubhouse::new_season(&mut world, &mut c);
    assert!(c.extra.clubhouse.affiliates.is_empty());
    assert!(
        c.inbox[inbox_before..].iter().any(|m| m.subject == "Affiliate link ended" && m.body.contains("afford")),
        "lapsing affiliate due to insufficient funds must notify the inbox"
    );

    // Owner seat with 0 club balance but sufficient personal wealth can fund link() and rollover renewal.
    c.seat = Seat::club(true, true);
    let owner_id = world.club(club).unwrap().owner_id;
    world.owners.iter_mut().find(|o| o.id == owner_id).unwrap().wealth = 50_000_000;
    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 0;
    clubhouse::link(&mut world, &mut c, second).unwrap();
    assert!(c.extra.clubhouse.affiliates.iter().any(|a| a.club == second), "owner personal wealth must cover affiliate link fee");

    world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 0;
    c.season.year += 1;
    clubhouse::new_season(&mut world, &mut c);
    assert!(c.extra.clubhouse.affiliates.iter().any(|a| a.club == second), "owner personal wealth must cover affiliate renewal fee");
}
