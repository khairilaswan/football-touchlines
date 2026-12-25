//! Phase 2 AI parity tests (World Economy & Infrastructure):
//! - AI club facilities: seeding at tier baselines, weekly wear & upkeep,
//!   wealthy repairs vs cash-strapped decay, autonomous upgrades (including
//!   stadium capacity expansion & takeover-freeze respect), live training
//!   factor & match pitch condition effects, and club-switch carryover.
//! - AI commercial deals: per-club sponsor portfolios, weekly shop/sponsorship
//!   ledger split, dynamic renewal pricing on promotion/tier change, seasonal
//!   performance bonuses, sponsor lookup, and club-switch carryover.
//! - AI stadium naming rights: renaming stadium, supporter backlash, avoiding
//!   double-counting with `commercial::Slot::StadiumNaming`, season-end renewal
//!   & reversion to original stadium name, and club-switch carryover.
//! - Legacy save deserialization with `#[serde(default)]`.

use std::collections::BTreeMap;

use fsw_core::career::commercial::{self, Bonus, BonusKind, Commercial, Slot};
use fsw_core::career::economy::Scales;
use fsw_core::career::extra::clubhouse::{self, AiBid, BidStyle, ClubHouse};
use fsw_core::career::extra::conditions;
use fsw_core::career::extra::jobs::{self, Opening, Stage};
use fsw_core::career::facilities::{self, Action, Facilities, Kind, Project};
use fsw_core::career::supporters::TerraceKind;
use fsw_core::career::{self, Career, Seat};
use fsw_core::date::Date;
use fsw_core::matchsim::Weather;
use fsw_core::model::{Id, OwnerKind, World};
use fsw_core::{generate, Pack};
use serde_json::json;

fn setup(seed: u64, tier: u8) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn pick_ai_clubs(world: &World, career: &Career, tier: u8, count: usize) -> Vec<Id> {
    world
        .clubs
        .iter()
        .filter(|c| c.tier == tier && c.id != career.club_id)
        .map(|c| c.id)
        .take(count)
        .collect()
}

fn next_sunday(mut d: Date) -> Date {
    while d.weekday() != 6 {
        d = d.add_days(1);
    }
    d
}

fn next_monday(mut d: Date) -> Date {
    while d.weekday() != 0 {
        d = d.add_days(1);
    }
    d
}

#[test]
fn ai_facilities_wear_repair_vs_cash_strapped_decay_and_live_effects() {
    let (_pack, mut world, mut c) = setup(301, 1);
    let ai = pick_ai_clubs(&world, &c, 1, 2);
    let rich_club = ai[0];
    let broke_club = ai[1];

    // Seed AI facilities on a Sunday tick.
    c.date = next_sunday(c.date);
    facilities::daily(&mut world, &mut c);
    assert!(c.facilities.ai_clubs.contains_key(&rich_club));
    assert!(c.facilities.ai_clubs.contains_key(&broke_club));
    assert_eq!(facilities::training_factor(&world, &c, rich_club), 1.0);

    // Put both clubs' TrainingGround and Pitch into worn state.
    for &club in &[rich_club, broke_club] {
        let entry = c.facilities.ai_clubs.get_mut(&club).unwrap();
        entry.items.get_mut(&Kind::Pitch).unwrap().condition = 30.0;
        entry.items.get_mut(&Kind::TrainingGround).unwrap().condition = 28.0;
    }
    world.clubs.iter_mut().find(|x| x.id == rich_club).unwrap().finances.balance = 50_000_000;
    world.clubs.iter_mut().find(|x| x.id == broke_club).unwrap().finances.balance = -2_000_000;

    // On Sunday, the wealthy club schedules a repair; the cash-strapped club defers it.
    let broke_pitch_before = c.facilities.ai_clubs[&broke_club].items[&Kind::Pitch].condition;
    c.date = c.date.add_days(7);
    facilities::daily(&mut world, &mut c);

    assert!(
        c.facilities.ai_clubs[&rich_club].projects.iter().any(|p| p.action == Action::Repair),
        "rich AI club should start a repair project when core facilities are worn"
    );
    assert!(
        c.clubs[&rich_club].ledger.facilities > 0,
        "AI repair cost should be recorded in ledger.facilities"
    );
    assert!(
        c.facilities.ai_clubs[&broke_club].projects.is_empty(),
        "cash-strapped AI club should defer maintenance"
    );
    assert!(
        c.facilities.ai_clubs[&broke_club].items[&Kind::Pitch].condition < broke_pitch_before,
        "deferred AI facility should keep wearing down"
    );

    // Live gameplay effects: decayed training ground lowers training_factor;
    // repaired vs decayed AI pitch changes match pitch_for score.
    assert!(
        facilities::training_factor(&world, &c, broke_club) < 1.0,
        "worn AI training ground should reduce training_factor"
    );

    // Finish the wealthy club's repair project.
    let done = c.facilities.ai_clubs[&rich_club].projects[0].done;
    let repaired_kind = c.facilities.ai_clubs[&rich_club].projects[0].kind;
    c.date = done;
    facilities::daily(&mut world, &mut c);
    assert!(c.facilities.ai_clubs[&rich_club].projects.is_empty());
    assert!(c.facilities.ai_clubs[&rich_club].items[&repaired_kind].condition >= 99.0);

    // Compare home pitch condition score on an actual fixture of broke_club before vs after repair.
    let fixture = c
        .season
        .fixtures
        .iter()
        .find(|f| f.home == broke_club && !f.neutral)
        .expect("broke_club has a home fixture")
        .clone();
    let score_worn = conditions::pitch_for(&world, &c, &fixture, Weather::Clear);
    c.facilities.ai_clubs.get_mut(&broke_club).unwrap().items.get_mut(&Kind::Pitch).unwrap().condition = 98.0;
    let score_pristine = conditions::pitch_for(&world, &c, &fixture, Weather::Clear);
    assert!(
        score_pristine > score_worn + 15,
        "AI pitch condition should directly drive match conditions (worn={score_worn}, pristine={score_pristine})"
    );
}

#[test]
fn ai_facilities_autonomous_upgrades_stadium_expansion_and_takeover_freeze() {
    let (_pack, mut world, mut c) = setup(302, 1);
    let ai = pick_ai_clubs(&world, &c, 1, 2);
    let ambitious = ai[0];
    let frozen = ai[1];

    // Give both clubs huge cash and ambitious owners so they qualify for level-5 upgrades.
    for &club in &[ambitious, frozen] {
        facilities::ensure_ai_club(&world, &mut c, club);
        let owner_id = world.club(club).unwrap().owner_id;
        world.clubs.iter_mut().find(|x| x.id == club).unwrap().finances.balance = 150_000_000;
        if let Some(o) = world.owners.iter_mut().find(|o| o.id == owner_id) {
            o.wealth = 500_000_000;
            o.personality.ambition = 90;
        }
    }

    // Freeze `frozen` with active AI takeover talks.
    c.extra.clubhouse.ai_bids.push(AiBid {
        club: frozen,
        name: "Northstar Capital".into(),
        kind: OwnerKind::Consortium,
        style: BidStyle::Consortium,
        announced: c.date,
        completes: c.date.add_days(400),
    });

    // Run 12 monthly 1st-of-month checks.
    let mut month_date = Date::new(c.date.year, c.date.month, 1);
    for _ in 0..18 {
        month_date = if month_date.month == 12 {
            Date::new(month_date.year + 1, 1, 1)
        } else {
            Date::new(month_date.year, month_date.month + 1, 1)
        };
        c.date = month_date;
        facilities::daily(&mut world, &mut c);
    }

    assert!(
        c.facilities.ai_clubs[&frozen].projects.is_empty(),
        "AI club under takeover freeze must not start facility upgrades"
    );

    let upgraded_any = c.facilities.ai_clubs[&ambitious].items.values().any(|f| f.level > facilities::tier_level(f.kind, 1))
        || c.facilities.ai_clubs[&ambitious].projects.iter().any(|p| p.action == Action::Upgrade);
    assert!(upgraded_any, "wealthy ambitious AI club should launch autonomous facility upgrades");

    // Verify completed AI Stadium upgrade actually expands stadium capacity.
    let sid = world.club(ambitious).unwrap().stadium_id;
    let cap_before = world.stadium(sid).unwrap().capacity;
    let cur_level = c.facilities.ai_clubs[&ambitious].items[&Kind::Stadium].level;
    let target = (cur_level + 1).min(5);
    c.facilities.ai_clubs.get_mut(&ambitious).unwrap().projects.push(Project {
        kind: Kind::Stadium,
        action: Action::Upgrade,
        to_level: target,
        cost: 1_000_000,
        started: c.date,
        done: c.date,
    });
    facilities::daily(&mut world, &mut c);
    let cap_after = world.stadium(sid).unwrap().capacity;
    if target > cur_level {
        assert!(cap_after > cap_before, "completed AI stadium upgrade must expand capacity ({cap_before} -> {cap_after})");
    }

    // Verify upgraded AI TrainingGround lifts training_factor above 1.0.
    let entry = c.facilities.ai_clubs.get_mut(&ambitious).unwrap();
    entry.items.get_mut(&Kind::TrainingGround).unwrap().level = 5;
    entry.items.get_mut(&Kind::TrainingGround).unwrap().condition = 95.0;
    entry.items.get_mut(&Kind::TrainingEquipment).unwrap().level = 5;
    entry.items.get_mut(&Kind::TrainingEquipment).unwrap().condition = 95.0;
    assert!(
        facilities::training_factor(&world, &c, ambitious) > 1.04,
        "elite AI training facilities should boost training_factor"
    );
}

#[test]
fn ai_facilities_switch_club_archives_and_promotes_state() {
    let (_pack, world, mut c) = setup(303, 1);
    let old_club = c.club_id;
    let new_club = pick_ai_clubs(&world, &c, 1, 1)[0];

    facilities::ensure(&world, &mut c);
    facilities::ensure_ai_club(&world, &mut c, new_club);

    // Mutate both clubs distinctly.
    c.facilities.items.get_mut(&Kind::Gym).unwrap().level = 5;
    c.facilities.ai_clubs.get_mut(&new_club).unwrap().items.get_mut(&Kind::TrainingGround).unwrap().level = 5;
    c.facilities.ai_clubs.get_mut(&new_club).unwrap().projects.push(Project {
        kind: Kind::Pitch,
        action: Action::Repair,
        to_level: 4,
        cost: 50_000,
        started: c.date,
        done: c.date.add_days(5),
    });

    // Switch to new_club.
    c.club_id = new_club;
    facilities::switch_club(&world, &mut c);

    assert_eq!(c.facilities.club_id, new_club);
    assert_eq!(c.facilities.items[&Kind::TrainingGround].level, 5, "AI club upgrades should carry over when user takes charge");
    assert_eq!(c.facilities.projects.len(), 1, "in-progress AI facility project should carry over");
    assert_eq!(
        c.facilities.ai_clubs[&old_club].items[&Kind::Gym].level, 5,
        "departed user club's facilities should archive into ai_clubs"
    );
}

#[test]
fn ai_commercial_deals_seed_pay_weekly_split_renew_and_award_bonuses() {
    let (pack, mut world, mut c) = setup(304, 2);
    let ai_club = pick_ai_clubs(&world, &c, 2, 1)[0];

    // Run commercial::daily once to seed AI clubs.
    commercial::daily(&world, &mut c, &pack);
    assert!(c.commercial.ai_deals.contains_key(&ai_club), "AI club should have seeded sponsorship deals");
    assert!(c.commercial.ai_deals[&ai_club].len() >= 5, "AI club should have all core sponsor slots filled");

    // Weekly split matches legacy commercial scale closely and splits shop + sponsorship.
    let scales = Scales::new(&world);
    let club_ref = world.club(ai_club).unwrap();
    let legacy = commercial::weekly_with(&scales, club_ref, club_ref.tier);
    let (shop, sponsorship) = commercial::ai_week(&scales, &c, club_ref).expect("seeded AI week");
    assert!(shop > 0 && sponsorship > 0, "AI commercial week should split into positive shop and sponsorship");
    let ratio = (shop + sponsorship) as f64 / legacy.max(1) as f64;
    assert!(
        (0.75..=1.25).contains(&ratio),
        "seeded AI weekly commercial ({} + {}) should stay close to baseline ({legacy})",
        shop,
        sponsorship
    );

    // sponsor_of reflects actual AI deals.
    let shirt_deal = c.commercial.ai_deals[&ai_club].iter().find(|d| d.slot == Slot::ShirtFront).unwrap().clone();
    assert_eq!(
        commercial::sponsor_of(&world, &c, ai_club, Slot::ShirtFront, c.date),
        Some(shirt_deal.sponsor_id)
    );

    // Simulate promotion (tier 2 -> tier 1) & reputation jump, expire shirt deal, and verify richer renewal.
    let old_annual = shirt_deal.annual;
    if let Some(cl) = world.clubs.iter_mut().find(|x| x.id == ai_club) {
        cl.tier = 1;
        cl.reputation = (cl.reputation + 15).min(90);
    }
    c.commercial
        .ai_deals
        .get_mut(&ai_club)
        .unwrap()
        .iter_mut()
        .find(|d| d.slot == Slot::ShirtFront)
        .unwrap()
        .ends = c.date.add_days(-1);
    c.date = next_monday(c.date);
    commercial::daily(&world, &mut c, &pack);

    let (renewed_annual, ai_shirt_id) = c
        .commercial
        .ai_deals[&ai_club]
        .iter()
        .find(|d| d.slot == Slot::ShirtFront)
        .map(|d| (d.annual, d.sponsor_id))
        .expect("renewed shirt deal");
    assert!(
        renewed_annual > old_annual,
        "promoted AI club should negotiate a richer shirt deal on renewal ({old_annual} -> {renewed_annual})",
    );

    // Test AI seasonal performance bonuses.
    let deals = c.commercial.ai_deals.get_mut(&ai_club).unwrap();
    for d in deals.iter_mut() {
        d.bonuses.clear();
    }
    deals[0].bonuses = vec![Bonus { kind: BonusKind::Title, amount: 250_000 }];
    let bal_before = world.club(ai_club).unwrap().finances.balance;
    let sp_before = c.clubs[&ai_club].ledger.sponsorship;
    let comp = world.club(ai_club).unwrap().competition_id;
    let mut tables = BTreeMap::new();
    tables.insert(comp, vec![ai_club]);
    commercial::ai_season_bonuses(&mut world, &mut c, &[(comp, ai_club)], &[], &[], &[], &tables);
    assert_eq!(world.club(ai_club).unwrap().finances.balance, bal_before + 250_000);
    assert_eq!(c.clubs[&ai_club].ledger.sponsorship, sp_before + 250_000);

    // Test club switching archives outgoing deals and promotes incoming AI deals.
    let old_club = c.club_id;
    c.club_id = ai_club;
    commercial::switch_club(&world, &mut c, &pack);
    assert_eq!(c.commercial.club_id, ai_club);
    assert!(c.commercial.deals.iter().any(|d| d.slot == Slot::ShirtFront && d.sponsor_id == ai_shirt_id));
    assert!(c.commercial.ai_deals.contains_key(&old_club), "departed user club deals should be archived to ai_deals");
}

#[test]
fn ai_stadium_naming_rights_rename_avoid_double_count_expire_and_carry_over() {
    let (pack, mut world, mut c) = setup(305, 1);
    commercial::daily(&world, &mut c, &pack);
    let ai_club = pick_ai_clubs(&world, &c, 1, 1)[0];

    let sid = world.club(ai_club).unwrap().stadium_id;
    let original_name = world.stadium(sid).unwrap().name.clone();
    let bal_before = world.club(ai_club).unwrap().finances.balance;
    let sentiment_before = world.club(ai_club).unwrap().record.supporters.culture.sentiment;

    let naming = clubhouse::sell_ai_naming(&mut world, &mut c, ai_club, 3).expect("AI naming deal signed");
    assert_eq!(world.stadium(sid).unwrap().name, format!("{} Stadium", naming.sponsor));
    assert_eq!(world.club(ai_club).unwrap().finances.balance, bal_before + naming.yearly);
    assert!(c.clubs[&ai_club].ledger.sponsorship >= naming.yearly);
    assert!(world.club(ai_club).unwrap().record.supporters.culture.sentiment < sentiment_before);
    assert!(
        c.supporters
            .club(ai_club)
            .is_some_and(|t| t.memories.iter().any(|m| m.kind == TerraceKind::NamingRights)),
        "supporters should remember AI stadium naming rights sale"
    );
    assert!(
        !c.commercial.ai_deals[&ai_club].iter().any(|d| d.slot == Slot::StadiumNaming),
        "Slot::StadiumNaming should be cleared from commercial.ai_deals to prevent double-counting"
    );

    // Season 2 start: deal still active -> pays year-2 installment into the new season's ledger and keeps sponsored name.
    let bal_mid = world.club(ai_club).unwrap().finances.balance;
    c.season.year += 1;
    clubhouse::new_season(&mut world, &mut c);
    assert_eq!(world.club(ai_club).unwrap().finances.balance, bal_mid + naming.yearly);
    assert_eq!(world.stadium(sid).unwrap().name, format!("{} Stadium", naming.sponsor));

    // Fast-forward season year to expiry: ground name reverts and ai_naming entry clears.
    c.season.year = naming.until;
    clubhouse::new_season(&mut world, &mut c);
    assert_eq!(world.stadium(sid).unwrap().name, original_name, "stadium name must revert when AI naming rights expire");
    assert!(!c.extra.clubhouse.ai_naming.contains_key(&ai_club));

    // Sign a fresh AI naming deal and verify clubhouse::reset carries it over on club switch.
    let carried = clubhouse::sell_ai_naming(&mut world, &mut c, ai_club, 5).expect("second AI naming deal");
    c.club_id = ai_club;
    clubhouse::reset(&mut c);
    assert_eq!(c.extra.clubhouse.naming.as_ref().map(|n| n.sponsor.as_str()), Some(carried.sponsor.as_str()));
    assert_eq!(c.extra.clubhouse.naming_club, ai_club);
    assert!(!c.extra.clubhouse.ai_naming.contains_key(&ai_club));
}

#[test]
fn legacy_phase2_json_deserializes_with_defaults() {
    let fac: Facilities = serde_json::from_value(json!({ "club_id": 1 })).expect("legacy Facilities");
    assert!(fac.ai_clubs.is_empty());

    let com: Commercial = serde_json::from_value(json!({ "ready": true })).expect("legacy Commercial");
    assert_eq!(com.club_id, 0);
    assert!(com.ai_deals.is_empty());

    let ch: ClubHouse = serde_json::from_value(json!({})).expect("legacy ClubHouse");
    assert_eq!(ch.naming_club, 0);
    assert!(ch.ai_naming.is_empty());
}

#[test]
fn legacy_commercial_club_switch_does_not_clobber_new_club_deals() {
    let (pack, mut world, mut c) = setup(306, 1);
    let old_club = c.club_id;
    let new_club = pick_ai_clubs(&world, &c, 1, 1)[0];

    // Seed both user and AI commercial portfolios, then simulate a pre-Phase 2 save
    // where commercial.ready == true but commercial.club_id == 0.
    commercial::daily(&world, &mut c, &pack);
    let old_shirt = c.commercial.deals.iter().find(|d| d.slot == Slot::ShirtFront).map(|d| (d.id, d.sponsor_id)).unwrap();
    let new_shirt = c.commercial.ai_deals[&new_club].iter().find(|d| d.slot == Slot::ShirtFront).map(|d| (d.id, d.sponsor_id)).unwrap();
    assert_ne!(old_shirt.0, new_shirt.0);
    c.commercial.club_id = 0;

    c.extra.jobs.openings.push(Opening {
        club: new_club,
        since: c.date,
        closes: c.date.add_days(14),
        approach: true,
        stage: Some(Stage::Offered),
        answers: Vec::new(),
        wage: 50_000,
        years: 2,
        reply_on: None,
    });
    jobs::take_job(&mut world, &mut c, &pack, new_club).expect("take_job succeeds");

    assert_eq!(c.commercial.club_id, new_club);
    assert_eq!(
        c.commercial.deals.iter().find(|d| d.slot == Slot::ShirtFront).map(|d| (d.id, d.sponsor_id)),
        Some(new_shirt),
        "new club should keep its own AI shirt deal instead of being clobbered by legacy user club deals"
    );
    assert_eq!(
        c.commercial.ai_deals[&old_club].iter().find(|d| d.slot == Slot::ShirtFront).map(|d| (d.id, d.sponsor_id)),
        Some(old_shirt),
        "old user club deals should archive under old_club"
    );
}

#[test]
fn promoted_ai_naming_blocks_duplicate_commercial_slot_and_handles_reset_and_sacking() {
    let (pack, mut world, mut c) = setup(307, 1);
    commercial::daily(&world, &mut c, &pack);
    let ai_club = pick_ai_clubs(&world, &c, 1, 1)[0];

    let naming = clubhouse::sell_ai_naming(&mut world, &mut c, ai_club, 5).expect("AI naming deal");
    c.club_id = ai_club;
    clubhouse::reset(&mut c);
    commercial::switch_club(&world, &mut c, &pack);

    // Promoted AI naming sponsor is visible in sponsor_of and suppresses commercial StadiumNaming offers.
    let expected_sponsor_id = c.commercial.sponsors.iter().find(|s| !s.deleted && s.name == naming.sponsor).map(|s| s.id);
    assert_eq!(commercial::sponsor_of(&world, &c, ai_club, Slot::StadiumNaming, c.date), expected_sponsor_id);
    let view = commercial::view(&world, &c);
    let naming_slot = view.slots.iter().find(|s| s.slot == Slot::StadiumNaming).unwrap();
    assert!(!naming_slot.needs_sponsor, "Slot::StadiumNaming must not show as needing a sponsor while clubhouse naming is active");

    // Advance across multiple Mondays: board_decides must never sign a duplicate Slot::StadiumNaming deal.
    for _ in 0..8 {
        c.date = next_monday(c.date.add_days(1));
        commercial::daily(&world, &mut c, &pack);
    }
    assert!(
        !c.commercial.deals.iter().any(|d| d.slot == Slot::StadiumNaming),
        "commercial::daily must not generate or sign a duplicate StadiumNaming deal"
    );
    assert!(
        !c.commercial.offers.iter().any(|o| o.slot == Slot::StadiumNaming),
        "commercial::daily must not leave open StadiumNaming offers while clubhouse naming is active"
    );

    // Calling clubhouse::reset while at the same club preserves the active naming contract.
    clubhouse::reset(&mut c);
    assert_eq!(c.extra.clubhouse.naming.as_ref().map(|n| n.sponsor.as_str()), Some(naming.sponsor.as_str()));
    assert_eq!(c.extra.clubhouse.naming_club, ai_club);

    // Sacking immediately before rollover archives naming into ai_naming and pays the former club
    // cleanly on new_season without sending user inbox messages.
    let inbox_before = c.inbox.len();
    let bal_before = world.club(ai_club).unwrap().finances.balance;
    c.sacked = true;
    c.season.year += 1;
    clubhouse::new_season(&mut world, &mut c);
    assert!(c.extra.clubhouse.naming.is_none());
    assert!(c.extra.clubhouse.ai_naming.contains_key(&ai_club));
    assert_eq!(world.club(ai_club).unwrap().finances.balance, bal_before + naming.yearly);
    assert_eq!(c.inbox.len(), inbox_before);
}

#[test]
fn archived_club_facilities_stay_readable_in_view_upkeep_and_club_info() {
    let (pack, mut world, mut c) = setup(308, 1);
    facilities::ensure(&world, &mut c);
    c.facilities.items.get_mut(&Kind::Gym).unwrap().level = 5;
    let tg_before = c.facilities.training_ground.clone();
    let upkeep_before = facilities::upkeep(&world, &c);
    assert!(upkeep_before > 0);
    c.facilities.projects.push(Project {
        kind: Kind::Pitch,
        action: Action::Repair,
        to_level: c.facilities.items[&Kind::Pitch].level,
        cost: 25_000,
        started: c.date,
        done: c.date.add_days(10),
    });

    // Sacking triggers archival of the user club into facilities.ai_clubs on the next daily tick.
    c.sacked = true;
    facilities::daily(&mut world, &mut c);
    assert_eq!(c.facilities.club_id, 0);
    assert!(c.facilities.items.is_empty());

    assert_eq!(facilities::upkeep(&world, &c), upkeep_before);
    let view = facilities::view(&world, &c);
    assert_eq!(view.training_ground, tg_before);
    assert_eq!(view.projects.len(), 1);
    assert_eq!(view.facilities.iter().find(|f| f.kind == Kind::Gym).unwrap().level, 5);
    assert_eq!(view.upkeep_weekly, upkeep_before);

    let info = facilities::club_info(&world, &c, &pack).expect("club_info");
    assert_eq!(info.training_ground, tg_before);
}

