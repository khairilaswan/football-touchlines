//! Who plays for a club's youth sides: the competition's age rules, the
//! first team's regulars kept out, overage players when the kids run short,
//! and trialists for academies too thin to field a side.

use std::collections::{BTreeSet, HashSet};

use crate::career::sheets::{available_for_youth, condition};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, Player, Position, SquadRole, World, YouthCompetition};
use crate::pack::Pack;
use crate::rng::Rng;
use crate::worldgen::PlayerFactory;

/// Players a youth side wants: eleven and a bench of five.
pub const SIDE: usize = 16;
/// Players a club needs over a season to field a side every week (eleven
/// and three to rotate); fewer and trialists join.
pub const DEPTH: usize = 14;
/// Seniors a club keeps out of its youth sides (its first-team regulars).
pub const CORE: usize = 18;

/// Young enough for the competition this season: born in or after the year
/// the age limit names (an U21 league in 2026-27 takes players born in 2005
/// or later).
pub fn eligible(p: &Player, max_age: u8, year: i32) -> bool {
    p.person.birth_date.year >= year - i32::from(max_age)
}

/// A club's first-team regulars: its best seniors.
/// A club's players for its youth sides: its own squad, the young players
/// it has with its B team, and the B team's academy and reserve players (B
/// teams have no youth sides of their own).
pub fn members<'a>(world: &'a World, career: &Career, club: Id) -> Vec<&'a Player> {
    let mut out: Vec<&Player> = world.squad(club).collect();
    if let Some(&b) = career.youth.b_teams.get(&club) {
        out.extend(world.squad(b).filter(|p| p.squad != SquadRole::Senior || p.loan.as_ref().is_some_and(|l| l.parent_id == club)));
    }
    out
}

pub fn senior_core(world: &World, club: Id) -> BTreeSet<Id> {
    let mut seniors: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    seniors.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    seniors.into_iter().take(CORE).map(|p| p.id).collect()
}

fn priority(p: &Player, tier: &str) -> u8 {
    match (tier, p.squad) {
        ("youth", SquadRole::Youth) => 0,
        ("youth", SquadRole::Reserve) => 1,
        ("youth", SquadRole::Senior) => 2,
        (_, SquadRole::Youth) => 1,
        _ => 0,
    }
}

/// The players a club sends out today, best first. `used` holds players
/// already playing elsewhere today. The career club's academy picks come
/// first (its line-up and the seniors it made available for the U21s).
pub fn pick(world: &World, career: &Career, club: Id, y: &YouthCompetition, used: &BTreeSet<Id>) -> Vec<Id> {
    let year = career.youth.year;
    let core = senior_core(world, club);
    let user = club == career.club_id && career.seat.at_club();
    let offered = &career.extra.develop.u21_available;
    let cands: Vec<&Player> = members(world, career, club)
        .into_iter()
        .filter(|p| !used.contains(&p.id) && available_for_youth(career, p.id) && condition(career, p.id) >= 0.7)
        .filter(|p| !core.contains(&p.id) || (user && y.squad_tier == "reserve" && offered.contains(&p.id)))
        .collect();
    let max_age = y.eligibility.max_age;
    let mut young: Vec<&Player> = cands.iter().copied().filter(|p| eligible(p, max_age, year)).collect();
    young.sort_by(|a, b| priority(a, &y.squad_tier).cmp(&priority(b, &y.squad_tier)).then(b.ability.cmp(&a.ability)).then(a.id.cmp(&b.id)));
    let mut out: Vec<Id> = Vec::new();
    if user {
        for id in crate::career::extra::develop::user_order(world, career, y.squad_tier == "reserve") {
            if young.iter().any(|p| p.id == id) && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    for p in &young {
        if out.len() >= SIDE + 2 {
            break;
        }
        if !out.contains(&p.id) {
            out.push(p.id);
        }
    }
    // Overage players fill a short side, within the competition's limits.
    if out.len() < SIDE || !young.iter().any(|p| p.position == Position::GK) {
        let mut older: Vec<&Player> = cands.iter().copied().filter(|p| !eligible(p, max_age, year)).collect();
        older.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
        let (mut outfield, mut keepers) = (y.eligibility.overage_outfield, y.eligibility.overage_gk);
        let has_gk = |out: &Vec<Id>| out.iter().any(|id| world.player(*id).is_some_and(|p| p.position == Position::GK));
        for p in older {
            if p.position == Position::GK {
                if keepers > 0 && !has_gk(&out) {
                    keepers -= 1;
                    out.push(p.id);
                }
            } else if outfield > 0 && out.len() < SIDE {
                outfield -= 1;
                out.push(p.id);
            }
        }
    }
    out
}

/// Eligible players a club could field over the season (injuries aside).
fn depth(world: &World, career: &Career, club: Id, y: &YouthCompetition, year: i32) -> (usize, bool) {
    let core = senior_core(world, club);
    let mut n = 0;
    let mut gk = false;
    let (mut outfield, mut keepers) = (usize::from(y.eligibility.overage_outfield), usize::from(y.eligibility.overage_gk));
    for p in members(world, career, club).into_iter().filter(|p| !core.contains(&p.id)) {
        if eligible(p, y.eligibility.max_age, year) {
            n += 1;
            gk |= p.position == Position::GK;
        } else if p.position == Position::GK && keepers > 0 {
            keepers -= 1;
            n += 1;
            gk = true;
        } else if p.position != Position::GK && outfield > 0 {
            outfield -= 1;
            n += 1;
        }
    }
    (n, gk)
}

const FILL: [Position; 10] =
    [Position::CB, Position::CM, Position::ST, Position::CB, Position::LB, Position::RB, Position::DM, Position::LW, Position::RW, Position::AM];

/// Gives clubs too thin to field a side trialists for the season: young
/// players of the club's nation, named from its players' names (never a
/// real player's full name), on a contract to the end of June.
pub fn top_up(world: &mut World, career: &mut Career, pack: &Pack, entries: &[(Id, Id)]) {
    let year = career.youth.year;
    let today = career.date;
    let factory = PlayerFactory::new(pack, today);
    let mut taken: HashSet<String> = world.players.iter().map(|p| p.person.full_name()).collect();
    let mut rng = Rng::new(career.seed).fork(&format!("youth-trials-{year}"));
    let mut mine: Vec<String> = Vec::new();
    let user = career.club_id;
    // Most academies are deep enough: find the short ones in one pass.
    let short: Vec<(Id, Id)> = {
        let w = &*world;
        let cr = &*career;
        crate::model::squad_index::with(w, || {
            entries
                .iter()
                .copied()
                .filter(|&(club, comp)| super::record(w, comp).is_some_and(|y| {
                    let (have, gk) = depth(w, cr, club, y, year);
                    have < DEPTH || !gk
                }))
                .collect()
        })
    };
    for (club, comp) in short {
        let Some(y) = super::record(world, comp).cloned() else { continue };
        // Counted again: trialists for another of the club's sides may do.
        let (have, gk) = depth(world, career, club, &y, year);
        if have >= DEPTH && gk {
            continue;
        }
        let Some(c) = world.club(club) else { continue };
        let (nation, tier) = (c.nation.clone(), c.tier);
        // Trialists are about the level of the club's own young players.
        let own: Vec<u8> = members(world, career, club).into_iter().filter(|p| eligible(p, y.eligibility.max_age, year) && p.squad != SquadRole::Senior).map(|p| p.ability).collect();
        let level = if own.is_empty() {
            PlayerFactory::tier_ability(tier) - 14.0
        } else {
            own.iter().map(|&a| f64::from(a)).sum::<f64>() / own.len() as f64 - 2.0
        };
        let mut needs: Vec<Position> = Vec::new();
        if !gk {
            needs.push(Position::GK);
        }
        let mut k = 0;
        while have + needs.len() < DEPTH {
            needs.push(FILL[k % FILL.len()]);
            k += 1;
        }
        let pool = world.meta.name_pools.get(&nation).cloned();
        for position in needs {
            let id = world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1;
            let lo = u32::from(y.eligibility.max_age.saturating_sub(3)).max(16);
            let hi = u32::from(y.eligibility.max_age).max(lo);
            let age = rng.range_u32(lo, hi);
            let target = rng.normal(level, 4.0);
            let mut p = factory.player_in(&nation, &mut rng, id, tier, position, target, age, Some(club), true);
            if !eligible(&p, y.eligibility.max_age, year) {
                let b = p.person.birth_date;
                p.person.birth_date = Date::new(year - i32::from(y.eligibility.max_age), b.month, b.day.min(28));
            }
            p.person.nationality = nation.clone();
            let fresh = |r: &mut Rng| {
                let q = factory.player_in(&nation, r, id, tier, position, target, age, None, true);
                (q.person.first_name, q.person.last_name)
            };
            name_trialist(&mut p, pool.as_ref(), &taken, &mut rng, &fresh);
            taken.insert(p.person.full_name());
            p.squad = if y.squad_tier == "youth" { SquadRole::Youth } else { SquadRole::Reserve };
            if let Some(c) = p.contract.as_mut() {
                c.expires = Date::new(year + 1, 6, 30);
                c.wage_weekly = c.wage_weekly.min(250).max(50);
                c.squad_number = None;
                c.release_clause = None;
            }
            p.value /= 2;
            if club == user {
                mine.push(format!("{} ({}, {})", p.person.full_name(), position_label(position), age));
            }
            career.youth.trialists.insert(id);
            world.players.push(p);
        }
    }
    if !mine.is_empty() && career.seat.at_club() {
        career.message(
            "Head of youth",
            "Trialists join the academy",
            format!(
                "We are short of young players for our youth sides, so these trialists will play for us this season: {}. Their deals run to the end of June; renew any you want to keep.",
                mine.join(", ")
            ),
        );
    }
}

fn position_label(p: Position) -> &'static str {
    match p {
        Position::GK => "goalkeeper",
        Position::LB | Position::RB => "full-back",
        Position::CB => "centre-back",
        Position::DM | Position::CM => "midfielder",
        Position::LW | Position::RW => "winger",
        Position::AM => "attacking midfielder",
        Position::ST => "striker",
    }
}

/// A name in the style of the nation's players: a first and a last name
/// from its pool (or its nation pack, through `fresh`), never matching
/// anyone already in the world.
fn name_trialist(p: &mut Player, pool: Option<&crate::model::NamePool>, taken: &HashSet<String>, rng: &mut Rng, fresh: &dyn Fn(&mut Rng) -> (String, String)) {
    let clean = |v: &Vec<String>| -> Vec<String> { v.iter().filter(|s| crate::tidy::valid_person_name_part(s)).cloned().collect() };
    if let Some(pool) = pool {
        let (first, last) = (clean(&pool.first), clean(&pool.last));
        if !last.is_empty() {
            for _ in 0..40 {
                p.person.first_name = if first.is_empty() { String::new() } else { rng.pick(&first).clone() };
                p.person.last_name = rng.pick(&last).clone();
                if !taken.contains(&p.person.full_name()) {
                    return;
                }
            }
        }
    }
    for _ in 0..40 {
        if !taken.contains(&p.person.full_name()) {
            return;
        }
        let (f, l) = fresh(rng);
        p.person.first_name = f;
        p.person.last_name = l;
    }
}

/// Last season's trials are over: those whose deal was renewed stay as
/// ordinary academy players, the rest have left with their contracts.
pub fn end_trials(world: &World, career: &mut Career) {
    let _ = world;
    career.youth.trialists.clear();
}
