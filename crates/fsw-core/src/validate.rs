//! Consistency checks for a world, used by tests, the CLI and the editor.

use std::collections::{HashMap, HashSet};

use crate::model::*;

/// Returns a list of problems; an empty list means the world is consistent.
pub fn validate(world: &World) -> Vec<String> {
    let mut problems = Vec::new();
    let mut fail = |msg: String| problems.push(msg);

    let ids_unique = |name: &str, ids: Vec<Id>, fail: &mut dyn FnMut(String)| {
        let set: HashSet<Id> = ids.iter().copied().collect();
        if set.len() != ids.len() {
            fail(format!("duplicate {name} ids"));
        }
    };
    ids_unique("club", world.clubs.iter().map(|c| c.id).collect(), &mut fail);
    ids_unique("player", world.players.iter().map(|p| p.id).collect(), &mut fail);
    ids_unique("staff", world.staff.iter().map(|s| s.id).collect(), &mut fail);
    ids_unique("stadium", world.stadiums.iter().map(|s| s.id).collect(), &mut fail);

    let club_ids: HashSet<Id> = world.clubs.iter().map(|c| c.id).collect();
    let mut league_of: HashMap<Id, Id> = HashMap::new();
    for comp in world.competitions.iter().filter(|c| c.kind == CompetitionKind::League) {
        if let Some(size) = comp.size {
            if comp.club_ids.len() != usize::from(size) {
                fail(format!("{} has {} clubs, expected {size}", comp.name, comp.club_ids.len()));
            }
        }
        for id in &comp.club_ids {
            if league_of.insert(*id, comp.id).is_some() {
                fail(format!("club {id} is in more than one league"));
            }
        }
    }

    let mut names = HashSet::new();
    for club in &world.clubs {
        if !names.insert(club.name.as_str()) {
            fail(format!("duplicate club name {}", club.name));
        }

        if league_of.get(&club.id) != Some(&club.competition_id) {
            fail(format!("{} is not listed in its league", club.name));
        }
        if let Some(comp) = world.competition(club.competition_id) {
            if comp.tier != Some(club.tier) {
                fail(format!("{} tier does not match its league", club.name));
            }
        }
        match world.stadium(club.stadium_id) {
            None => fail(format!("{} has no stadium", club.name)),
            _ => {}
        }
        if world.owner(club.owner_id).is_none() {
            fail(format!("{} has no owner", club.name));
        }
        for r in &club.rival_ids {
            if !club_ids.contains(r) || *r == club.id {
                fail(format!("{} has an invalid rival", club.name));
            }
        }
        let squad: Vec<&Player> = world.squad(club.id).filter(|p| p.squad == SquadRole::Senior).collect();
        if squad.iter().filter(|p| p.position == Position::GK).count() < 2 {
            fail(format!("{} has fewer than two senior goalkeepers", club.name));
        }
        if squad.len() < 18 {
            fail(format!("{} has only {} senior players", club.name, squad.len()));
        }
        if !world.club_staff(club.id).any(|s| s.role == StaffRole::Manager) {
            fail(format!("{} has no manager", club.name));
        }
    }

    for p in &world.players {
        if let Some(c) = p.club_id {
            if !club_ids.contains(&c) {
                fail(format!("player {} belongs to a missing club", p.id));
            }
        }
        if p.hidden.potential < p.ability {
            fail(format!("player {} has potential below ability", p.id));
        }
    }
    check_history(world, &mut problems);
    crate::database::check(world, &mut problems);
    problems
}

/// The history and opening-day sections of a real-data pack: every id
/// they name exists, and the numbers make sense. One line per kind of
/// problem, with a count, so a big pack does not bury the list.
pub fn check_history(world: &World, problems: &mut Vec<String>) {
    if !world.has_history() {
        return;
    }
    let players: HashMap<Id, &Player> = world.players.iter().map(|p| (p.id, p)).collect();
    let clubs: HashSet<Id> = world.clubs.iter().map(|c| c.id).collect();
    let comps: HashSet<Id> = world.competitions.iter().map(|c| c.id).collect();
    let staff: HashSet<Id> = world.staff.iter().map(|s| s.id).collect();
    let mut counts: std::collections::BTreeMap<&'static str, usize> = std::collections::BTreeMap::new();
    let mut bad = |what: &'static str| *counts.entry(what).or_default() += 1;
    let club_ok = |c: Option<Id>| c.is_none_or(|c| clubs.contains(&c));

    for (id, seasons) in &world.player_history {
        if !players.contains_key(id) {
            bad("player history for a player not in the world");
        }
        for s in seasons {
            if !club_ok(s.club_id) {
                bad("player history seasons at a club not in the world (use club_name)");
            }
            if s.competition_id.is_some_and(|c| !comps.contains(&c)) {
                bad("player history seasons in a competition not in the world");
            }
        }
    }
    for (id, seasons) in &world.staff_history {
        if !staff.contains(id) {
            bad("staff history for staff not in the world");
        }
        if seasons.iter().any(|s| !club_ok(s.club_id)) {
            bad("staff history seasons at a club not in the world (use club_name)");
        }
    }
    for t in &world.transfer_history {
        if !players.contains_key(&t.player_id) {
            bad("past transfers of a player not in the world");
        }
        if !club_ok(t.from_club_id) || !club_ok(t.to_club_id) {
            bad("past transfers naming a club not in the world (use the _name field)");
        }
        if t.from_club_id.is_none() && t.from_club_name.is_none() || t.to_club_id.is_none() && t.to_club_name.is_none() {
            bad("past transfers with no club id or name");
        }
    }
    for (id, years) in &world.competition_history {
        if !comps.contains(id) {
            bad("competition history for a competition not in the world");
        }
        for y in years {
            if !club_ok(y.winner_id) || !club_ok(y.runner_up_id) {
                bad("competition history naming a club not in the world (use the _name field)");
            }
            if y.top_scorer_player_id.is_some_and(|p| !players.contains_key(&p)) {
                bad("competition history top scorers not in the world");
            }
        }
    }
    if world.club_records.keys().any(|c| !clubs.contains(c)) {
        bad("club records for a club not in the world");
    }
    for a in &world.past_awards {
        let known = match a.person.kind.as_str() {
            "player" => players.contains_key(&a.person.id),
            "staff" => staff.contains(&a.person.id),
            _ => false,
        };
        if !known {
            bad("past awards to someone not in the world (person.kind is player or staff)");
        }
        if a.competition_id.is_some_and(|c| !comps.contains(&c)) || !club_ok(a.club_id) {
            bad("past awards naming a club or competition not in the world");
        }
    }
    let mut moving = HashSet::new();
    for f in &world.future_transfers {
        match players.get(&f.player_id) {
            None => bad("agreed moves of a player not in the world"),
            Some(p) if p.club_id != Some(f.from_club_id) => bad("agreed moves whose player is not at the selling club"),
            _ => {}
        }
        if !clubs.contains(&f.to_club_id) || f.to_club_id == f.from_club_id {
            bad("agreed moves to a missing club or to the same club");
        }
        if f.completes < f.agreed {
            bad("agreed moves completing before they were agreed");
        }
        if f.completes < world.meta.start_date {
            bad("agreed moves completing before the start date");
        }
        if !(1..=3).contains(&f.installments) || f.sell_on_pct > 50 || f.contract_years == 0 || f.wage_weekly <= 0 {
            bad("agreed moves with installments outside 1 to 3, a sell-on over 50%, no contract years or no wage");
        }
        if !moving.insert(f.player_id) {
            bad("players with more than one agreed move");
        }
    }
    let c = &world.active_clauses;
    for s in &c.sell_on {
        if !players.contains_key(&s.player_id) || !clubs.contains(&s.beneficiary_club_id) || s.pct == 0 || s.pct > 50 {
            bad("sell-on clauses with a missing player or club, or a share outside 1 to 50%");
        }
    }
    for b in &c.buy_back {
        if !players.contains_key(&b.player_id) || !clubs.contains(&b.club_id) || b.fee <= 0 {
            bad("buy-back clauses with a missing player or club, or no fee");
        }
        if b.until < world.meta.start_date {
            bad("buy-back clauses that ran out before the start");
        }
    }
    for i in &c.installments {
        if !clubs.contains(&i.from_club_id) || !clubs.contains(&i.to_club_id) || i.amount <= 0 {
            bad("installments with a missing club or no amount");
        }
        if i.due < world.meta.start_date {
            bad("installments due before the start");
        }
    }
    let mut hurt = HashSet::new();
    for i in &world.starting_injuries {
        if !players.contains_key(&i.player_id) {
            bad("injuries of a player not in the world");
        }
        if i.days_remaining == 0 || i.days_remaining > i.total_days {
            bad("injuries with no days left or more days left than in total");
        }
        if !hurt.insert(i.player_id) {
            bad("players with more than one starting injury");
        }
    }
    for b in &world.starting_bans {
        match players.get(&b.player_id) {
            None => bad("bans of a player not in the world"),
            Some(p) if b.scope == BanScope::Domestic && p.club_id.is_none() => bad("domestic bans of a player with no club"),
            _ => {}
        }
        if b.matches == 0 {
            bad("bans of no matches");
        }
        match (b.scope, b.competition_id) {
            (BanScope::Competition, None) => bad("competition bans with no competition_id"),
            (BanScope::Competition, Some(c)) if !comps.contains(&c) => bad("competition bans in a competition not in the world"),
            _ => {}
        }
    }
    for s in &world.starting_sanctions {
        if !clubs.contains(&s.club_id) || !comps.contains(&s.competition_id) {
            bad("sanctions naming a club or competition not in the world");
        }
        if s.points_deduction > 0 {
            bad("sanctions with a positive points deduction (write deductions as negative)");
        }
    }
    let mut youth_ids = HashSet::new();
    for y in &world.youth_competitions {
        if comps.contains(&y.id) || !youth_ids.insert(y.id) {
            bad("youth competitions whose id is used by another competition");
        }
        if y.parent_competition_id.is_some_and(|c| !comps.contains(&c)) || y.entrants.iter().any(|e| !clubs.contains(&e.club_id)) {
            bad("youth competitions naming a club or parent competition not in the world");
        }
    }
    for (what, n) in counts {
        problems.push(format!("History: {n} {what}"));
    }
}
