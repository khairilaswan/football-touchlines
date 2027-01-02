//! B teams: a parent club's young players registered with its second team
//! (Jong Ajax, Benfica B, Real Sociedad B) to play senior league football.
//!
//! A player sent down stays the parent's: he moves on a loan to the B team
//! for the season, with the parent paying his wage, and comes back when it
//! runs out (30 June) or when he is called up. He can still play for the
//! parent's youth sides (see `youth::squads::members`).
//!
//! The staff reshuffle each AI parent's young players twice a season: in
//! late July, before the leagues start, and in late January. The user's own
//! club does it by hand on the Youth Competitions page, unless the manager
//! hands it to the staff.

use std::collections::{BTreeMap, BTreeSet};

use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, Loan, LoanClauses, Player, SquadRole, World};

/// Oldest a player sent down may be on 1 September (an under-23 side).
pub const MAX_AGE: u32 = 22;
/// Youngest: under-17s stay in the academy.
const MIN_AGE: u32 = 17;
/// Senior players the parent keeps however young they are.
const PARENT_CORE: usize = 22;
/// Senior players a B team can hold before the staff stop sending more.
const B_SQUAD: usize = 34;
/// Players the staff move each way in one window.
const MOVES: usize = 5;

/// B teams by parent club.
pub fn pairs(world: &World) -> BTreeMap<Id, Id> {
    let mut out = BTreeMap::new();
    for c in &world.clubs {
        // Only real second teams (Jong Ajax, Benfica B), not feeder clubs
        // with a parent affiliation.
        if !world.is_reserve_club(c.id) {
            continue;
        }
        if let Some(parent) = world.parent_club(c.id).filter(|p| world.club(*p).is_some_and(|pc| pc.tier < c.tier || pc.tier == 1)) {
            // One B team per parent: the highest placed one.
            let keep = match out.get(&parent).and_then(|b: &Id| world.club(*b)) {
                Some(old) => c.tier < old.tier,
                None => true,
            };
            if keep {
                out.insert(parent, c.id);
            }
        }
    }
    out
}

/// The parent of a B team, when the club is one.
pub fn parent_of(career: &Career, b_team: Id) -> Option<Id> {
    career.youth.b_teams.iter().find(|(_, b)| **b == b_team).map(|(p, _)| *p)
}

/// Whether a player is with his parent club's B team.
pub fn sent_down(career: &Career, p: &Player) -> bool {
    match (&p.loan, p.club_id) {
        (Some(l), Some(at)) => career.youth.b_teams.get(&l.parent_id) == Some(&at),
        _ => false,
    }
}

fn age_sept(p: &Player, today: Date) -> u32 {
    let year = if today.month >= 7 { today.year } else { today.year - 1 };
    p.person.birth_date.age_on(Date::new(year, 9, 1))
}

/// Players the parent could send down: young, under contract, not one of
/// its best seniors, not already away or in active transfer talks.
pub fn candidates<'a>(world: &'a World, career: &Career, parent: Id) -> Vec<&'a Player> {
    let today = career.date;
    let mut squad: Vec<&Player> = world.squad(parent).filter(|p| p.loan.is_none()).collect();
    squad.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    let core: BTreeSet<Id> = squad.iter().filter(|p| p.squad == SquadRole::Senior).take(PARENT_CORE).map(|p| p.id).collect();
    squad
        .into_iter()
        .filter(|p| !core.contains(&p.id) && (MIN_AGE..=MAX_AGE).contains(&age_sept(p, today)) && p.contract.is_some())
        .filter(|p| !career.intl.is_away(p.id, today))
        .filter(|p| !has_active_deal(career, p.id))
        .collect()
}

fn has_active_deal(career: &Career, player: Id) -> bool {
    career
        .market
        .deals
        .iter()
        .any(|d| d.player_id == player && !matches!(d.stage, crate::career::market::Stage::Done | crate::career::market::Stage::Collapsed))
}

/// The parent's players with its B team now.
pub fn with_b_team<'a>(world: &'a World, career: &Career, parent: Id) -> Vec<&'a Player> {
    let Some(&b) = career.youth.b_teams.get(&parent) else { return Vec::new() };
    world.squad(b).filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == parent)).collect()
}

fn season_end(today: Date) -> Date {
    let year = if today.month >= 7 { today.year + 1 } else { today.year };
    Date::new(year, 6, 30)
}

/// Sends a player to his club's B team until the end of the season.
pub fn send(world: &mut World, career: &Career, player: Id) -> Result<String, String> {
    let p = world.player(player).ok_or("No such player.")?;
    let parent = p.club_id.ok_or("He has no club.")?;
    let b = *career.youth.b_teams.get(&parent).ok_or("The club has no B team.")?;
    if p.loan.is_some() {
        return Err(format!("{} is out on loan.", p.person.full_name()));
    }
    if p.contract.is_none() {
        return Err(format!("{} must be under contract to join the B team.", p.person.full_name()));
    }
    if has_active_deal(career, player) {
        return Err(format!("{} has an active transfer or loan deal in progress.", p.person.full_name()));
    }
    if age_sept(p, career.date) > MAX_AGE {
        return Err(format!("{} is too old for the B team (must be {MAX_AGE} or under on 1 September).", p.person.full_name()));
    }
    let name = p.person.full_name();
    let b_name = world.club(b).map(|c| c.name.clone()).unwrap_or_default();
    let until = season_end(career.date);
    let pl = world.players.iter_mut().find(|p| p.id == player).ok_or("No such player.")?;
    pl.club_id = Some(b);
    pl.loan = Some(Loan { parent_id: parent, until, wage_pct: 0, option_to_buy: None, clauses: LoanClauses { recall_from: Some(career.date), ..Default::default() } });
    if pl.squad == SquadRole::Youth && age_sept(pl, career.date) >= 18 {
        pl.squad = SquadRole::Reserve;
    }
    Ok(format!("{name} joins {b_name} until {until}."))
}

/// Brings a player back from the B team.
pub fn recall(world: &mut World, career: &Career, player: Id) -> Result<String, String> {
    let p = world.player(player).ok_or("No such player.")?;
    if !sent_down(career, p) {
        return Err(format!("{} is not with the B team.", p.person.full_name()));
    }
    let parent = p.loan.as_ref().map(|l| l.parent_id).unwrap_or_default();
    if p.squad == SquadRole::Senior && world.squad(parent).filter(|q| q.squad == SquadRole::Senior).count() >= crate::career::market::MAX_SENIORS() {
        return Err(format!(
            "The senior squad is full ({} senior players). Make room before recalling him.",
            crate::career::market::MAX_SENIORS()
        ));
    }
    let name = p.person.full_name();
    let club = world.club(parent).map(|c| c.name.clone()).unwrap_or_default();
    let pl = world.players.iter_mut().find(|p| p.id == player).ok_or("No such player.")?;
    pl.club_id = Some(parent);
    pl.loan = None;
    Ok(format!("{name} is back with {club}."))
}

/// The staff's reshuffle: B-team players good enough for the first team go
/// up (a few each window); young players the parent has no room for, and
/// who would get a game at the B team, go down.
fn reshuffle(world: &mut World, career: &mut Career, parent: Id, b: Id) -> (Vec<String>, Vec<String>) {
    let (mut up, mut down) = (Vec::new(), Vec::new());
    let today = career.date;
    // The first team's level: its 18th best senior.
    let mut seniors: Vec<u8> = world.squad(parent).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).map(|p| p.ability).collect();
    seniors.sort_unstable_by(|a, b| b.cmp(a));
    let bar = seniors.get(17).copied().unwrap_or(0);
    let mut promote: Vec<(u8, Id)> = world
        .squad(b)
        .filter(|p| p.ability > bar && bar > 0 && p.person.birth_date.age_on(today) <= 23)
        .filter(|p| p.loan.as_ref().is_none_or(|l| l.parent_id == parent))
        .filter(|p| !has_active_deal(career, p.id))
        .map(|p| (p.ability, p.id))
        .collect();
    promote.sort_by(|a, b| b.cmp(a));
    for (_, id) in promote.into_iter().take(MOVES) {
        let ok = if world.player(id).is_some_and(|p| p.loan.is_some()) {
            recall(world, career, id).is_ok()
        } else {
            // One of the B team's own players: an internal promotion on his
            // contract, respecting senior squad capacity and wage room.
            let fits = world.player(id).is_some_and(|p| {
                let senior_ok = p.squad != SquadRole::Senior
                    || world.squad(parent).filter(|q| q.squad == SquadRole::Senior).count() < crate::career::market::MAX_SENIORS();
                let wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
                let wage_ok = wage <= crate::career::market::available_wage_room(world, career, parent);
                senior_ok && wage_ok
            });
            if fits {
                let moved = world.players.iter_mut().find(|p| p.id == id).map(|p| p.club_id = Some(parent)).is_some();
                if moved {
                    career.extra.registration.ai_left_out.remove(&id);
                    career.extra.registration.ai_synced_day = None;
                }
                moved
            } else {
                false
            }
        };
        if ok {
            up.push(world.player(id).map(|p| p.person.full_name()).unwrap_or_default());
        }
    }
    // The B team's level: the middle of its best eighteen.
    let mut b_seniors: Vec<u8> = world.squad(b).filter(|p| p.squad == SquadRole::Senior).map(|p| p.ability).collect();
    b_seniors.sort_unstable_by(|a, b| b.cmp(a));
    let b_bar = b_seniors.get(8.min(b_seniors.len().saturating_sub(1))).copied().unwrap_or(0).saturating_sub(4);
    let room = B_SQUAD.saturating_sub(b_seniors.len()).min(MOVES);
    let mut sends: Vec<(u8, Id)> = candidates(world, career, parent).iter().filter(|p| p.ability >= b_bar).map(|p| (p.ability, p.id)).collect();
    sends.sort_by(|a, b| b.cmp(a));
    for (_, id) in sends.into_iter().take(room) {
        if send(world, career, id).is_ok() {
            down.push(world.player(id).map(|p| p.person.full_name()).unwrap_or_default());
        }
    }
    (up, down)
}

/// Twice a season the staff move players between each parent and its B
/// team.
pub fn daily(world: &mut World, career: &mut Career) {
    let d = career.date;
    if !((d.month == 7 && d.day == 25) || (d.month == 1 && d.day == 20)) {
        return;
    }
    if career.youth.b_teams.is_empty() {
        career.youth.b_teams = pairs(world);
    }
    let user = career.club_id;
    let list: Vec<(Id, Id)> = career.youth.b_teams.iter().map(|(p, b)| (*p, *b)).collect();
    for (parent, b) in list {
        let users = parent == user || b == user;
        if parent == user && !career.youth.b_auto {
            continue;
        }
        let (up, down) = reshuffle(world, career, parent, b);
        if users && (!up.is_empty() || !down.is_empty()) {
            let b_name = world.club(b).map(|c| c.name.clone()).unwrap_or_default();
            let mut body = String::new();
            if !down.is_empty() {
                body.push_str(&format!("Sent to {b_name}: {}. ", down.join(", ")));
            }
            if !up.is_empty() {
                body.push_str(&format!("Called up from {b_name}: {}.", up.join(", ")));
            }
            career.message("Academy manager", "B team squad", body.trim().to_string());
        }
    }
}

/// Page commands for the user's B team.
pub fn run(world: &mut World, career: &mut Career, command: &str, args: &serde_json::Value) -> Result<String, String> {
    if !career.seat.manager || career.sacked {
        return Err("Only the manager decides who plays for the B team.".into());
    }
    let user = career.club_id;
    if !career.youth.b_teams.contains_key(&user) {
        return Err("The club has no B team.".into());
    }
    match command {
        "bteam_auto" => {
            career.youth.b_auto = !career.youth.b_auto;
            Ok(if career.youth.b_auto {
                "The academy staff will move players to and from the B team in July and January.".into()
            } else {
                "You pick the B team's young players yourself.".into()
            })
        }
        "bteam_send" => {
            let id = crate::career::pages::arg_id(args, "player")?;
            if world.player(id).and_then(|p| p.club_id) != Some(user) {
                return Err("He is not one of our players.".into());
            }
            send(world, career, id)
        }
        "bteam_recall" => {
            let id = crate::career::pages::arg_id(args, "player")?;
            if world.player(id).and_then(|p| p.loan.as_ref()).map(|l| l.parent_id) != Some(user) {
                return Err("He is not one of our players.".into());
            }
            recall(world, career, id)
        }
        _ => Err(format!("unknown command {command}")),
    }
}

/// The B team tab for the user's club.
pub fn tab_blocks(world: &World, career: &Career) -> Option<Vec<crate::career::pages::Block>> {
    use crate::career::pages::{act, actions, cell, note, pcell, row, select, table};
    let user = career.club_id;
    let &b = career.youth.b_teams.get(&user)?;
    let b_name = world.club(b).map(|c| c.name.clone()).unwrap_or_default();
    let mut out = vec![note(format!(
        "Young players sent to {b_name} play senior league football there and can still play for our youth sides. They stay ours: we pay their wages and they come back on 30 June, or when you call them up."
    ))];
    let down = with_b_team(world, career, user);
    let mut acts = vec![
        act("Delegate B-team selection to staff", "bteam_auto").arg("checked", career.youth.b_auto),
    ];
    let cands = candidates(world, career, user);
    if !cands.is_empty() {
        let opts: Vec<(String, String)> = cands.iter().map(|p| (p.id.to_string(), format!("{} ({:?}, {})", p.person.full_name(), p.position, p.ability))).collect();
        let first = opts[0].0.clone();
        acts.push(act("Send to B team", "bteam_send").input(select("player", "Player", opts, &first)).primary());
    }
    if !down.is_empty() {
        let opts: Vec<(String, String)> = down.iter().map(|p| (p.id.to_string(), p.person.full_name())).collect();
        let first = opts[0].0.clone();
        acts.push(act("Call up", "bteam_recall").input(select("player", "Player", opts, &first)));
    }
    out.push(actions(&b_name, acts));
    let rows = down
        .iter()
        .map(|p| row(vec![pcell(world, p.id), cell(format!("{:?}", p.position)), cell(p.person.birth_date.age_on(career.date).to_string()), cell(p.ability.to_string()), cell(career.players.get(&p.id).map(|s| s.apps.to_string()).unwrap_or_default())]))
        .collect();
    out.push(table(&format!("Our players at {b_name}"), &["Player", "Position", "Age", "Ability", "Apps"], rows, "Nobody is with the B team."));
    Some(out)
}
