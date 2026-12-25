use std::collections::{BTreeMap, BTreeSet};

use fsw_core::career::intl::{self, IntlFixture, Team};
use fsw_core::career::{self, matchinfo, sheets, Fixture, FixtureKind, Seat};
use fsw_core::date::Date;
use fsw_core::model::{CompetitionKind, CupStyle, Id, SquadRole, CONTINENTAL};
use fsw_core::pack::Pack;
use fsw_core::worldgen::generate;

fn new_test_career(seed: u64) -> (fsw_core::model::World, career::Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[0];
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (world, c)
}

fn ensure_euro_comp(world: &mut fsw_core::model::World) -> Id {
    if let Some(c) = world.competitions.iter().find(|c| c.is_continental()) {
        return c.id;
    }
    let id = world.competitions.iter().map(|c| c.id).max().unwrap_or(0) + 1;
    let mut comp = world.competitions[0].clone();
    comp.id = id;
    comp.name = "Supereuro League".into();
    comp.short_name = "SEL".into();
    comp.nation = CONTINENTAL.into();
    comp.kind = CompetitionKind::Cup;
    comp.cup_style = Some(CupStyle::Continental);
    comp.tier = None;
    comp.level = 1;
    world.competitions.push(comp);
    id
}

fn open_user_intl_window(c: &mut career::Career, nation: &str, squad: Vec<Id>, from: Date, until: Date) {
    c.intl.user_nation = Some(nation.into());
    c.intl.job = Some(intl::job::Job {
        nation: nation.into(),
        since: c.date,
        until: c.date.add_days(365),
        confidence: 70.0,
        delegate: false,
        tactic: None,
        targets: Vec::new(),
        verdicts: Vec::new(),
        played: 0,
        won: 0,
        drawn: 0,
        lost: 0,
    });
    let team = c.intl.teams.entry(nation.into()).or_insert_with(Team::default);
    team.squad = squad.clone();
    team.squad_for = Some(from.add_days(3));
    c.intl.away.clear();
    for id in squad {
        c.intl.away.insert(id, (from, until, nation.into()));
    }
}

#[test]
fn continental_and_domestic_bans_are_isolated() {
    let (mut world, mut c) = new_test_career(41);
    let club = c.club_id;
    let league_comp = world.club(club).unwrap().competition_id;
    let opp = world.competition(league_comp).unwrap().club_ids.iter().copied().find(|&id| id != club).unwrap();
    let euro_comp = ensure_euro_comp(&mut world);
    assert!(career::is_continental_comp(&world, euro_comp));
    assert!(!career::is_continental_comp(&world, league_comp));

    // Pick our two highest-ability outfield senior players so they always make the XI when eligible.
    let mut seniors: Vec<_> = world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Senior && p.position != fsw_core::model::Position::GK)
        .collect();
    seniors.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    let dom_banned = seniors[0].id;
    let euro_banned = seniors[1].id;

    // Clear injuries / condition so both would normally start.
    for id in [dom_banned, euro_banned] {
        let s = c.players.entry(id).or_default();
        s.injury_days = 0;
        s.condition = 1.0;
    }

    // 1. Straight red in domestic league -> domestic suspended = 3, no competition_bans.
    let ban_dom = career::record_club_card(&world, &mut c, league_comp, dom_banned, 0, true);
    assert!(ban_dom >= 1);
    assert_eq!(c.players[&dom_banned].suspended, ban_dom);
    assert!(c.players[&dom_banned].competition_bans.is_empty());

    // 2. Straight red in continental competition -> competition_bans[euro_comp], domestic suspended == 0.
    let ban_euro = career::record_club_card(&world, &mut c, euro_comp, euro_banned, 0, true);
    assert!(ban_euro >= 1);
    assert_eq!(c.players[&euro_banned].suspended, 0);
    assert_eq!(c.players[&euro_banned].competition_bans.get(&euro_comp), Some(&ban_euro));

    // Domestic league sheet: dom_banned is OUT, euro_banned is IN.
    let dom_sheet = sheets::build_sheet_vs(&world, &c, club, false, Some((opp, true, league_comp)));
    let dom_ids: BTreeSet<_> = dom_sheet.starters.iter().chain(&dom_sheet.bench).map(|p| p.id).collect();
    assert!(!dom_ids.contains(&dom_banned), "domestically suspended player must miss domestic league match");
    assert!(dom_ids.contains(&euro_banned), "European-banned player must remain eligible for domestic league match");

    // Continental sheet: dom_banned is IN, euro_banned is OUT.
    let euro_sheet = sheets::build_sheet_vs(&world, &c, club, false, Some((opp, false, euro_comp)));
    let euro_ids: BTreeSet<_> = euro_sheet.starters.iter().chain(&euro_sheet.bench).map(|p| p.id).collect();
    assert!(euro_ids.contains(&dom_banned), "domestically suspended player must remain eligible for European match");
    assert!(!euro_ids.contains(&euro_banned), "European-banned player must miss European match");

    // Match preview (`matchinfo::details`) respects the same separation.
    let next_id = c.season.fixtures.iter().map(|f| f.id).max().unwrap_or(0) + 1;
    c.season.fixtures.push(Fixture {
        id: next_id,
        competition_id: euro_comp,
        kind: FixtureKind::Cup,
        round: 1,
        round_name: "League phase".into(),
        date: c.date.add_days(3),
        home: club,
        away: opp,
        neutral: false,
        knockout: false,
        leg: 0,
        venue: None,
        kickoff: 0,
        televised: false,
        result: None,
    });
    let info = matchinfo::details(&world, &c, next_id).expect("euro match details");
    assert!(!info.absent[0].iter().any(|a| a.id == dom_banned), "matchinfo must not mark domestically banned player absent for Europe");
    assert!(info.absent[0].iter().any(|a| a.id == euro_banned), "matchinfo must mark European-banned player absent for Europe");

    // Serving a European match ticks down ONLY euro_banned's European ban, NOT dom_banned's domestic ban.
    let squads = [world.squad(club).map(|p| p.id).collect(), world.squad(opp).map(|p| p.id).collect()];
    career::serve_club_bans(&world, &mut c, euro_comp, &squads);
    assert_eq!(c.players[&dom_banned].suspended, ban_dom, "domestic ban must not tick down during a European fixture");
    assert_eq!(
        c.players[&euro_banned].competition_bans.get(&euro_comp).copied().unwrap_or(0),
        ban_euro - 1,
        "European ban must tick down on a European fixture"
    );

    // Serving a domestic match ticks down ONLY dom_banned's domestic ban, NOT euro_banned's European ban.
    career::serve_club_bans(&world, &mut c, league_comp, &squads);
    assert_eq!(c.players[&dom_banned].suspended, ban_dom - 1);
    assert_eq!(
        c.players[&euro_banned].competition_bans.get(&euro_comp).copied().unwrap_or(0),
        ban_euro - 1,
        "European ban must not tick down during a domestic fixture"
    );
}

#[test]
fn yellow_card_accumulation_is_per_competition() {
    let (mut world, mut c) = new_test_career(42);
    let club = c.club_id;
    let league_comp = world.club(club).unwrap().competition_id;
    let cup_comp = world
        .competitions
        .iter()
        .find(|comp| comp.nation == world.club(club).unwrap().nation && comp.id != league_comp && !comp.is_continental())
        .expect("domestic cup")
        .id;
    let euro_comp = ensure_euro_comp(&mut world);
    let yellow_limit = world.competition(league_comp).unwrap().record.rules.yellow_limit().max(1);
    assert!(yellow_limit >= 2, "expected yellow_limit >= 2, got {yellow_limit}");

    let pid = world.squad(club).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    c.players.entry(pid).or_default();

    // Pick up (yellow_limit - 1) yellows in the league + 1 yellow in the cup + 1 yellow in Europe.
    for _ in 0..(yellow_limit - 1) {
        assert_eq!(career::record_club_card(&world, &mut c, league_comp, pid, 1, false), 0);
    }
    assert_eq!(career::record_club_card(&world, &mut c, cup_comp, pid, 1, false), 0);
    assert_eq!(career::record_club_card(&world, &mut c, euro_comp, pid, 1, false), 0);

    let s = &c.players[&pid];
    assert_eq!(s.yellows, yellow_limit + 1, "total season yellows still tracks all bookings");
    assert_eq!(s.suspended, 0, "cross-competition yellows must not trigger a ban");
    assert!(s.competition_bans.is_empty(), "cross-competition yellows must not trigger a competition ban");

    // One more yellow in the league hits the league threshold and bans ONLY in the league.
    assert_eq!(career::record_club_card(&world, &mut c, league_comp, pid, 1, false), 1);
    let s = &c.players[&pid];
    assert_eq!(s.suspended, 0, "league yellow-card ban must be scoped to league, not global domestic suspended");
    assert_eq!(s.competition_bans.get(&league_comp), Some(&1));
    assert!(s.banned_in_scope(Some(league_comp), false));
    assert!(!s.banned_in_scope(Some(cup_comp), false), "league yellow ban must not bar domestic cup appearance");
    assert!(!s.banned_in_scope(Some(euro_comp), true), "league yellow ban must not bar European appearance");
}

#[test]
fn free_agents_are_eligible_for_international_selection_and_callup() {
    let (mut world, mut c) = new_test_career(43);
    // Find the best English outfield player and make him a free agent.
    let star_id = world
        .players
        .iter()
        .filter(|p| p.person.nationality == "ENG" && world.age(&p.person) >= 18 && world.age(&p.person) <= 30)
        .max_by_key(|p| p.ability)
        .expect("english star")
        .id;
    {
        let p = world.players.iter_mut().find(|p| p.id == star_id).unwrap();
        p.ability = 95;
        p.club_id = None;
        p.contract = None;
    }

    let first_match = c.date.add_days(10);
    let squad = intl::play::pick_squad(&world, &c, "ENG", 23, first_match, &BTreeMap::new());
    assert!(squad.contains(&star_id), "high-ability free agent must be eligible for pick_squad");

    // Also verify user national-team call_up accepts a free agent.
    let from = c.date.add_days(5);
    let until = c.date.add_days(14);
    let mut reduced = squad.clone();
    reduced.retain(|&id| id != star_id);
    reduced.truncate(20);
    open_user_intl_window(&mut c, "ENG", reduced, from, until);
    let res = intl::job::call_up(&world, &mut c, star_id);
    assert!(res.is_ok(), "intl::job::call_up must allow calling up a free agent: {res:?}");
    assert!(c.intl.teams["ENG"].squad.contains(&star_id));
}

#[test]
fn global_ban_blocks_international_callup_and_sheets() {
    let (mut world, mut c) = new_test_career(44);
    let star_id = world
        .players
        .iter()
        .filter(|p| p.person.nationality == "ENG" && world.age(&p.person) >= 18 && world.age(&p.person) <= 30)
        .max_by_key(|p| p.ability)
        .expect("english star")
        .id;
    world.players.iter_mut().find(|p| p.id == star_id).unwrap().ability = 96;
    c.players.entry(star_id).or_default().global_ban = 2;

    let first_match = c.date.add_days(10);
    let squad = intl::play::pick_squad(&world, &c, "ENG", 23, first_match, &BTreeMap::new());
    assert!(!squad.contains(&star_id), "player serving FIFA global_ban must be excluded by pick_squad");

    // Direct call_up must also refuse.
    let from = c.date.add_days(5);
    let until = c.date.add_days(14);
    let mut base = squad.clone();
    base.truncate(20);
    open_user_intl_window(&mut c, "ENG", base, from, until);
    let err = intl::job::call_up(&world, &mut c, star_id).unwrap_err();
    assert!(err.to_lowercase().contains("ban"), "expected ban error, got: {err}");

    // Even if manually forced into team.squad, sheet_for (and underlying squad_sheet) must exclude him.
    c.intl.teams.get_mut("ENG").unwrap().squad.push(star_id);
    let sheet_comp = intl::play::sheet_for(&world, &c, "ENG", from.add_days(3), true);
    let sheet_friendly = intl::play::sheet_for(&world, &c, "ENG", from.add_days(3), false);
    assert!(!sheet_comp.starters.iter().chain(&sheet_comp.bench).any(|p| p.id == star_id));
    assert!(!sheet_friendly.starters.iter().chain(&sheet_friendly.bench).any(|p| p.id == star_id));
}

#[test]
fn international_cards_suspend_for_competitive_intl_matches_only() {
    let (mut world, mut c) = new_test_career(45);
    let date = Date::new(2026, 10, 10);
    let squad = intl::play::pick_squad(&world, &c, "ENG", 23, date, &BTreeMap::new());
    let star_id = squad
        .iter()
        .copied()
        .filter(|id| world.player(*id).is_some_and(|p| p.position != fsw_core::model::Position::GK))
        .max_by_key(|id| world.player(*id).unwrap().ability)
        .expect("outfield star");
    world.players.iter_mut().find(|p| p.id == star_id).unwrap().ability = 96;

    c.intl.teams.entry("ENG".into()).or_insert_with(Team::default).squad = squad.clone();
    c.intl.teams.get_mut("ENG").unwrap().squad_for = Some(date.add_days(5));

    let comp_fixture = IntlFixture {
        id: 9001,
        edition: "ens-2026".into(),
        stage: "groups".into(),
        label: "Group 1".into(),
        group: Some(0),
        tie: None,
        date,
        home: "ENG".into(),
        away: "FRA".into(),
        neutral: false,
        venue: "National Stadium".into(),
        knockout: false,
        leg: 0,
        weight: 25,
        result: None,
    };

    // 1. Two yellow cards in the same competitive edition -> 1-match international ban, zero club bans.
    assert_eq!(intl::play::record_intl_card(&mut c, &comp_fixture, star_id, 1, false), 0);
    assert!(!c.intl.is_banned(star_id));
    assert_eq!(intl::play::record_intl_card(&mut c, &comp_fixture, star_id, 1, false), 1);
    assert_eq!(c.intl.bans_left(star_id), 1);
    assert_eq!(c.players.get(&star_id).map(|s| s.suspended).unwrap_or(0), 0, "international cards must not create club bans");
    assert!(c.players.get(&star_id).is_none_or(|s| s.competition_bans.is_empty()));

    // Excluded from competitive international sheet, still eligible for friendly sheet.
    let comp_sheet = intl::play::sheet_for(&world, &c, "ENG", date, true);
    assert!(!comp_sheet.starters.iter().chain(&comp_sheet.bench).any(|p| p.id == star_id));
    let friendly_sheet = intl::play::sheet_for(&world, &c, "ENG", date, false);
    assert!(friendly_sheet.starters.iter().chain(&friendly_sheet.bench).any(|p| p.id == star_id));

    // Sitting out the next competitive international match serves the 1-match ban.
    intl::play::serve_intl_bans(&mut c, &comp_fixture, &BTreeSet::new());
    assert_eq!(c.intl.bans_left(star_id), 0);

    // 2. Straight red in competitive international match -> 2-match international ban.
    assert_eq!(intl::play::record_intl_card(&mut c, &comp_fixture, star_id, 0, true), 2);
    assert_eq!(c.intl.bans_left(star_id), 2);
    // Friendly fixture does NOT serve a competitive international ban.
    let mut friendly_fixture = comp_fixture.clone();
    friendly_fixture.weight = 5;
    friendly_fixture.edition = "friendly".into();
    intl::play::serve_intl_bans(&mut c, &friendly_fixture, &BTreeSet::new());
    assert_eq!(c.intl.bans_left(star_id), 2);
}
