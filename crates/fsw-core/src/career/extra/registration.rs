//! Squad registration: the squad limit, homegrown places, foreign-player
//! limits and work permits.
//!
//! Limits come from the competition's rules where the database sets them;
//! otherwise the top two divisions use the usual 25 with 8 homegrown.
//! Players aged 21 or under need no place. Both the career's club and
//! AI-run clubs enforce the competition's registration limits.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, cell, fact, facts, note, pcell, row, tab, table, toned, Page};
use crate::career::{market, Career, FixtureKind};
use crate::date::Date;
use crate::model::{Homegrown, Id, Player, Position, SquadRole, World};
use crate::rng::{hash_str, Rng};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Registration {
    /// The career club's senior players left out of the registered squad.
    #[serde(default)]
    pub left_out: BTreeSet<Id>,
    /// AI clubs' senior players left out of their registered squads.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub ai_left_out: BTreeSet<Id>,
    /// Last date AI club registrations were synced across the world.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_synced_day: Option<Date>,
    /// Work permit appeals this season: player to the answer.
    #[serde(default)]
    pub appeals: BTreeMap<Id, bool>,
    #[serde(default)]
    pub appeals_year: i32,
    /// Closed-window injury replacement slots earned by deregistering a 60+ day injured player.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub injury_slots: u8,
    /// Registered players deregistered outside a window due to a 60+ day injury
    /// (cannot be re-registered until registration reopens, preventing slot-cycling).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub injury_deregistered: BTreeSet<Id>,
    /// Cumulative days a player has resided at a club in each foreign nation:
    /// `(player_id, nation_code) -> days`. Grants naturalised second nationality
    /// once `NationRecord::naturalisation_years * 365` days are reached.
    /// Saved as a list (see `residency_as_list`), because JSON object keys must be strings.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "residency_as_list")]
    pub residency_days: BTreeMap<(Id, String), u16>,
    /// Players who have already received a classic shirt-number (#1/#9/#10)
    /// mood boost at this club, preventing repeated reassignment farming.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub number_boosted: BTreeSet<Id>,
}

/// JSON object keys must be text, so the `(player_id, nation_code)` residency map
/// is stored as a list of `[player_id, nation_code, days]` entries.
mod residency_as_list {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::model::Id;

    pub fn serialize<S: Serializer>(map: &BTreeMap<(Id, String), u16>, s: S) -> Result<S::Ok, S::Error> {
        let list: Vec<(Id, &str, u16)> = map.iter().map(|((player, nation), days)| (*player, nation.as_str(), *days)).collect();
        list.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<(Id, String), u16>, D::Error> {
        let list: Vec<(Id, String, u16)> = Vec::deserialize(d)?;
        Ok(list.into_iter().map(|(player, nation, days)| ((player, nation), days)).collect())
    }
}

fn is_zero_u8(n: &u8) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    pub limit: Option<u8>,
    pub homegrown_min: u8,
    pub foreign_limit: Option<u8>,
    pub permits: bool,
    /// Most loans in, and separately out, at any one time (FIFA: 6).
    pub loan_limit: u8,
    /// Most loans in from clubs in the same nation at any one time (top divisions).
    pub loan_limit_domestic: Option<u8>,
    /// Highest squad number.
    pub max_number: u8,
}

crate::knobs! {
    KNOBS in "registration", group "competition", section "Registration";
    pub FREE_AGE: u32 = 21;
    /// Most loans in, and separately out, at one time where the league sets none (FIFA's rule).
    pub LOAN_LIMIT: u8 = 6;
    /// Most loans in from clubs in the same nation, top divisions, where the league sets none.
    pub LOAN_LIMIT_DOMESTIC: u8 = 2;
}

pub fn rules(world: &World, club: Id) -> Rules {
    let Some(c) = world.club(club) else {
        return Rules { limit: None, homegrown_min: 0, foreign_limit: None, permits: false, loan_limit: LOAN_LIMIT(), loan_limit_domestic: None, max_number: 99 };
    };
    let comp = world.competition(c.competition_id);
    let r = comp.map(|k| &k.record.rules);
    let pr = comp.and_then(|k| k.record.registration_rules.as_ref());
    let top = c.tier <= 2;
    let limit = r.and_then(|r| r.squad_limit).or_else(|| pr.and_then(|p| p.max_squad_size)).or(top.then_some(25));
    let homegrown_min = r.and_then(|r| r.homegrown_min).or_else(|| pr.and_then(|p| p.min_homegrown_nation)).unwrap_or(if top { 8 } else { 0 });
    let foreign_limit = r.and_then(|r| r.foreign_limit).or_else(|| pr.and_then(|p| p.max_foreign_players));
    let nation_permits = world.nations.iter().find(|n| n.code == c.nation).is_some_and(|n| n.record.profile.rules.work_permit);
    let comp_permits = r.is_some_and(|r| r.registration.work_permits) || pr.is_some_and(|p| p.work_permit_required);
    Rules {
        limit,
        homegrown_min,
        foreign_limit,
        permits: (nation_permits && top) || comp_permits,
        loan_limit: r.and_then(|r| r.registration.loan_limit).unwrap_or(LOAN_LIMIT()),
        loan_limit_domestic: r.and_then(|r| r.registration.loan_limit_same_league).or((c.tier <= 1).then(LOAN_LIMIT_DOMESTIC)),
        max_number: r.and_then(|r| r.registration.max_squad_number).unwrap_or(99).clamp(1, 99),
    }
}

// ------------------------------------------------------------------ loans

/// FIFA leaves out of the loan count players aged 21 or under and players
/// the parent club trained.
pub(crate) fn loan_exempt(world: &World, p: &Player, parent: Id) -> bool {
    world.age(&p.person) <= 21 || world.club(parent).is_some_and(|c| p.homegrown_at(c) == Homegrown::ClubTrained)
}

/// Internal assignments between a parent club and its own reserve / B-team do
/// not count against FIFA's external loan caps.
fn is_bteam_loan(world: &World, parent: Id, borrower: Id) -> bool {
    world.is_reserve_club(borrower) && world.parent_club(borrower) == Some(parent)
}

/// Loans that count against a club's limits now: (in, out, in from clubs in
/// the same nation).
pub fn loans_counted(world: &World, club: Id) -> (usize, usize, usize) {
    let nation = world.club_nation(club);
    let (mut inn, mut out, mut dom) = (0, 0, 0);
    for p in &world.players {
        let Some(l) = &p.loan else { continue };
        if p.club_id.is_some_and(|at| is_bteam_loan(world, l.parent_id, at)) || loan_exempt(world, p, l.parent_id) {
            continue;
        }
        if p.club_id == Some(club) {
            inn += 1;
            if world.club_nation(l.parent_id) == nation {
                dom += 1;
            }
        } else if l.parent_id == club {
            out += 1;
        }
    }
    (inn, out, dom)
}

/// Whether `player` may go on loan from `parent` to `borrower` under both
/// clubs' loan limits.
pub fn loan_check(world: &World, player: &Player, parent: Id, borrower: Id) -> Result<(), String> {
    if is_bteam_loan(world, parent, borrower) || loan_exempt(world, player, parent) {
        return Ok(());
    }
    let name = |c: Id| world.club(c).map(|c| c.name.clone()).unwrap_or_default();
    let (inn, _, dom) = loans_counted(world, borrower);
    let rb = rules(world, borrower);
    if inn >= usize::from(rb.loan_limit) {
        return Err(format!("{} already have {} players on loan, the most the rules allow.", name(borrower), rb.loan_limit));
    }
    if let Some(d) = rb.loan_limit_domestic {
        if world.club_nation(parent) == world.club_nation(borrower) && dom >= usize::from(d) {
            return Err(format!("{} already have {d} players on loan from clubs at home, the most the rules allow.", name(borrower)));
        }
    }
    let (_, out, _) = loans_counted(world, parent);
    let rp = rules(world, parent);
    if out >= usize::from(rp.loan_limit) {
        return Err(format!("{} already have {} players out on loan, the most the rules allow.", name(parent), rp.loan_limit));
    }
    Ok(())
}

/// Counts as domestic in the club's nation (own nationals, neighbours the
/// rules name, and the same trading bloc).
pub fn domestic(world: &World, p: &Player, nation: &str) -> bool {
    let n = world.nations.iter().find(|n| n.code == nation);
    let rules = n.map(|n| &n.record.profile.rules);
    p.person.nationalities().any(|code| {
        code == nation
            || rules.is_some_and(|r| r.treated_as_domestic.iter().any(|t| t == code))
            || rules
                .and_then(|r| r.bloc.as_ref())
                .is_some_and(|b| world.nations.iter().find(|x| x.code == code).and_then(|x| x.record.profile.rules.bloc.as_ref()) == Some(b))
    })
}

fn homegrown(p: &Player, world: &World, club: Id) -> bool {
    world.club(club).is_some_and(|c| matches!(p.homegrown_at(c), Homegrown::ClubTrained | Homegrown::NationTrained))
}

/// Season start year for registration age cutoffs (seasons run July–June).
pub fn season_year_on(today: Date) -> i32 {
    if today.month >= 7 { today.year } else { today.year - 1 }
}

/// Whether `p` is exempt from squad registration under the U21 rule for `season_year`
/// (born in or after `season_year - FREE_AGE`, matching `youth::squads::eligible`).
/// Anchoring to the season year prevents mid-season birthdays from triggering
/// involuntary deregistrations while the window is closed.
pub fn is_u21_exempt(p: &Player, season_year: i32) -> bool {
    p.person.birth_date.year >= season_year - FREE_AGE() as i32
}

/// Needs one of the limited places in `season_year`: a senior player over the free age.
pub fn needs_place_for_season(p: &Player, season_year: i32) -> bool {
    p.squad == SquadRole::Senior && !is_u21_exempt(p, season_year)
}

/// Needs one of the limited places: a senior player over the free age for the current season.
pub fn needs_place(world: &World, p: &Player) -> bool {
    needs_place_for_season(p, season_year_on(world.today()))
}

/// Whether a player is registered and eligible to be picked.
pub fn eligible(career: &Career, player: Id) -> bool {
    !career.extra.registration.left_out.contains(&player) && !career.extra.registration.ai_left_out.contains(&player)
}

/// Whether `p` may be selected for a senior team sheet under registration rules:
/// either U21-exempt for the season, or in the Senior squad and not left out.
/// Demoting an over-21 player to Reserve/Youth does not bypass registration.
pub fn senior_match_eligible(career: &Career, p: &Player) -> bool {
    is_u21_exempt(p, career.season.year) || (p.squad == SquadRole::Senior && eligible(career, p.id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count {
    pub registered: usize,
    pub homegrown: usize,
    pub foreign: usize,
    /// Places the homegrown rule takes away (too few homegrown players).
    pub lost: usize,
}

/// Counts registered senior players, homegrown places and foreign players for `club`.
pub fn count_club(world: &World, career: &Career, club: Id) -> Count {
    let nation = world.club_nation(club).to_string();
    let r = rules(world, club);
    let year = career.season.year;
    let reg: Vec<&Player> = world.squad(club).filter(|p| needs_place_for_season(p, year) && eligible(career, p.id)).collect();
    let hg = reg.iter().filter(|p| homegrown(p, world, club)).count();
    let foreign = reg.iter().filter(|p| !domestic(world, p, &nation)).count();
    Count { registered: reg.len(), homegrown: hg, foreign, lost: usize::from(r.homegrown_min).saturating_sub(hg) }
}

pub fn count(world: &World, career: &Career) -> Count {
    count_club(world, career, career.club_id)
}

/// Why `club`'s registered squad breaks the rules, if it does.
pub fn problem_for(world: &World, career: &Career, club: Id) -> Option<String> {
    let r = rules(world, club);
    let c = count_club(world, career, club);
    if let Some(limit) = r.limit {
        let room = usize::from(limit).saturating_sub(c.lost);
        if c.registered > room {
            return Some(if c.lost > 0 {
                format!("{} players are registered, but with only {} homegrown the squad may hold {room}.", c.registered, c.homegrown)
            } else {
                format!("{} players are registered; the limit is {limit}.", c.registered)
            });
        }
    }
    if let Some(f) = r.foreign_limit {
        if c.foreign > usize::from(f) {
            return Some(format!("{} foreign players are registered; the limit is {f}.", c.foreign));
        }
    }
    None
}

/// Why the registered squad breaks the rules, if it does.
pub fn problem(world: &World, career: &Career) -> Option<String> {
    problem_for(world, career, career.club_id)
}

/// Whether registering `player` (currently left out at the career club) would fit
/// within squad, homegrown, and foreign limits without dropping anyone.
pub fn can_register_without_drop(world: &World, career: &Career, player: Id) -> bool {
    let club = career.club_id;
    let Some(p) = world.player(player).filter(|p| p.club_id == Some(club)) else {
        return false;
    };
    if !needs_place_for_season(p, career.season.year) || eligible(career, player) {
        return false;
    }
    let r = rules(world, club);
    let c = count(world, career);
    let nation = world.club_nation(club);
    let new_reg = c.registered + 1;
    let new_hg = c.homegrown + usize::from(homegrown(p, world, club));
    let new_foreign = c.foreign + usize::from(!domestic(world, p, nation));
    let new_lost = usize::from(r.homegrown_min).saturating_sub(new_hg);
    let fits_limit = r.limit.is_none_or(|l| new_reg <= usize::from(l).saturating_sub(new_lost));
    let fits_foreign = r.foreign_limit.is_none_or(|f| new_foreign <= usize::from(f));
    fits_limit && fits_foreign
}

/// Whether deregistering `drop` and registering `register` at the career club
/// satisfies squad, homegrown, and foreign limits.
pub fn can_swap(world: &World, career: &Career, register: Id, drop: Id) -> bool {
    if register == drop {
        return false;
    }
    let club = career.club_id;
    let year = career.season.year;
    let Some(reg_p) = world.player(register).filter(|p| p.club_id == Some(club) && needs_place_for_season(p, year) && !eligible(career, p.id)) else {
        return false;
    };
    let Some(drop_p) = world.player(drop).filter(|p| p.club_id == Some(club) && needs_place_for_season(p, year) && eligible(career, p.id)) else {
        return false;
    };
    let r = rules(world, club);
    let c = count(world, career);
    let nation = world.club_nation(club);
    let new_hg = c.homegrown.saturating_sub(usize::from(homegrown(drop_p, world, club))) + usize::from(homegrown(reg_p, world, club));
    let new_foreign = c.foreign.saturating_sub(usize::from(!domestic(world, drop_p, nation))) + usize::from(!domestic(world, reg_p, nation));
    let new_lost = usize::from(r.homegrown_min).saturating_sub(new_hg);
    let fits_limit = r.limit.is_none_or(|l| c.registered <= usize::from(l).saturating_sub(new_lost));
    let fits_foreign = r.foreign_limit.is_none_or(|f| new_foreign <= usize::from(f));
    fits_limit && fits_foreign
}

/// Precomputed registration state for a club, used by AI transfer targeting
/// to score homegrown and foreign-quota fit in O(1) per candidate.
#[derive(Debug, Clone)]
pub struct ClubRegSnapshot {
    pub rules: Rules,
    pub count: Count,
    pub nation: String,
    pub season_year: i32,
    pub weakest_foreign_ability: Option<u8>,
}

pub fn club_snapshot(world: &World, career: &Career, club: Id) -> ClubRegSnapshot {
    let nation = world.club_nation(club).to_string();
    let r = rules(world, club);
    let year = career.season.year;
    let mut registered = 0usize;
    let mut hg = 0usize;
    let mut foreign = 0usize;
    let mut weakest_foreign: Option<u8> = None;
    for p in world.squad(club).filter(|p| needs_place_for_season(p, year) && eligible(career, p.id)) {
        registered += 1;
        if homegrown(p, world, club) {
            hg += 1;
        }
        if !domestic(world, p, &nation) {
            foreign += 1;
            weakest_foreign = Some(weakest_foreign.map_or(p.ability, |w| w.min(p.ability)));
        }
    }
    let count = Count { registered, homegrown: hg, foreign, lost: usize::from(r.homegrown_min).saturating_sub(hg) };
    ClubRegSnapshot { rules: r, count, nation, season_year: year, weakest_foreign_ability: weakest_foreign }
}

/// Evaluates how well `player` fits `club`'s registration quotas.
/// Returns `None` if signing them would breach a full foreign-player cap without
/// clearly upgrading on the weakest registered foreign player; otherwise returns
/// a score modifier rewarding homegrown cover and exempt U21 signings.
pub fn target_fit(world: &World, snap: &ClubRegSnapshot, club: Id, player: &Player) -> Option<f64> {
    let r = snap.rules;
    let c = &snap.count;
    let at_squad_cap = r.limit.is_some_and(|l| c.registered >= usize::from(l).saturating_sub(c.lost));
    let at_foreign_cap = r.foreign_limit.is_some_and(|f| c.foreign >= usize::from(f));
    if is_u21_exempt(player, snap.season_year) {
        return Some(if at_squad_cap || at_foreign_cap || c.lost > 0 { 1.0 } else { 0.0 });
    }
    let is_dom = domestic(world, player, &snap.nation);
    let mut bonus = 0.0;
    if at_foreign_cap && !is_dom {
        if snap.weakest_foreign_ability.is_none_or(|w| player.ability <= w.saturating_add(3)) {
            return None;
        }
        bonus -= 2.0;
    }
    if r.homegrown_min > 0 {
        if homegrown(player, world, club) {
            if c.lost > 0 {
                bonus += 3.5;
            } else if c.homegrown <= usize::from(r.homegrown_min) + 1 {
                bonus += 1.2;
            }
        } else if c.lost > 0 && at_squad_cap {
            bonus -= 2.5;
        }
    }
    Some(bonus)
}

/// Convenience wrapper around [`club_snapshot`] and [`target_fit`] for single-target checks.
pub fn registration_fit(world: &World, career: &Career, club: Id, player: &Player) -> Option<f64> {
    let snap = club_snapshot(world, career, club);
    target_fit(world, &snap, club, player)
}

/// Clears only the user club's registration state on a club switch while
/// keeping AI clubs' registration lists intact.
pub fn reset_club(career: &mut Career) {
    let r = &mut career.extra.registration;
    r.left_out.clear();
    r.appeals.clear();
    r.appeals_year = 0;
    r.injury_slots = 0;
    r.injury_deregistered.clear();
    r.number_boosted.clear();
    r.ai_synced_day = None;
}

/// Removes retired or departed players from registration tracking maps.
pub(crate) fn prune_players(career: &mut Career, live: &BTreeSet<Id>) {
    let r = &mut career.extra.registration;
    r.left_out.retain(|id| live.contains(id));
    r.ai_left_out.retain(|id| live.contains(id));
    r.injury_deregistered.retain(|id| live.contains(id));
    r.appeals.retain(|id, _| live.contains(id));
    r.number_boosted.retain(|id| live.contains(id));
    r.residency_days.retain(|(id, _), _| live.contains(id));
}

/// Promotes the newly joined club's existing AI registration exclusions into
/// the user's `left_out` set and reconciles the rest of the world immediately.
pub fn take_over_club(world: &World, career: &mut Career) {
    let club = career.club_id;
    let year = career.season.year;
    let squad_ids: BTreeSet<Id> = world.squad(club).filter(|p| needs_place_for_season(p, year)).map(|p| p.id).collect();
    let r = &mut career.extra.registration;
    for id in &squad_ids {
        if r.ai_left_out.remove(id) {
            r.left_out.insert(*id);
        }
    }
    sync_ai_registrations(world, career);
}

/// Registration is open in a transfer window and before the first league match.
pub fn open(career: &Career) -> bool {
    let started =
        career.season.fixtures.iter().any(|f| f.kind == FixtureKind::League && f.result.is_some() && (f.home == career.club_id || f.away == career.club_id));
    !started || market::window_closes_now(career).is_some()
}

fn can_edit(career: &Career) -> bool {
    (career.seat.manager || career.seat.director) && !career.sacked
}

pub fn set(world: &World, career: &mut Career, player: Id, registered: bool) -> Result<String, String> {
    if !can_edit(career) {
        return Err("The manager or the director of football registers the squad.".into());
    }
    let p = world.player(player).filter(|p| p.club_id == Some(career.club_id)).ok_or("He is not your player.")?;
    let name = p.person.full_name();
    if !needs_place_for_season(p, career.season.year) {
        return Err(format!("{name} needs no place: he is {FREE_AGE} or under, or not in the senior squad.", FREE_AGE = FREE_AGE()));
    }
    let is_open = open(career);
    if is_open {
        career.extra.registration.injury_slots = 0;
        career.extra.registration.injury_deregistered.clear();
    }
    // Outside a window a place can only change hands 1-for-1 for a long injury (60+ days):
    // deregistering a currently registered 60+-day injured player earns one replacement slot,
    // and that deregistered player cannot be re-registered until registration reopens.
    let self_long_injury = career.players.get(&player).is_some_and(|s| s.injury_days >= 60);
    let currently_registered = eligible(career, player);
    if !is_open && registered {
        if currently_registered {
            return Ok(format!("{name} is already registered."));
        }
        if career.extra.registration.injury_deregistered.contains(&player) {
            return Err(format!("{name} was deregistered for a long-term injury and cannot be re-registered until registration reopens."));
        }
        if career.extra.registration.injury_slots == 0 {
            return Err(
                "Registration is closed until the next transfer window (deregister a registered player out for 60+ days first to unlock a replacement slot)."
                    .into(),
            );
        }
    }
    if !is_open && !registered {
        if !currently_registered {
            return Err(format!("{name} is already left out of the registered squad."));
        }
        if !self_long_injury {
            return Err("Players can only be taken off the list while registration is open (unless injured for two months or more).".into());
        }
    }
    if registered {
        career.extra.registration.left_out.remove(&player);
        career.extra.registration.ai_left_out.remove(&player);
        if let Some(why) = problem(world, career) {
            career.extra.registration.left_out.insert(player);
            return Err(format!("There is no room for {name}: {why}"));
        }
        if !is_open {
            career.extra.registration.injury_slots = career.extra.registration.injury_slots.saturating_sub(1);
        }
        Ok(format!("{name} is registered."))
    } else {
        career.extra.registration.left_out.insert(player);
        if !is_open && career.extra.registration.injury_deregistered.insert(player) {
            career.extra.registration.injury_slots = career.extra.registration.injury_slots.saturating_add(1);
            return Ok(format!("{name} is left out of the registered squad due to long-term injury; one replacement registration slot is now available."));
        }
        Ok(format!("{name} is left out of the registered squad and cannot play until he is put back."))
    }
}

/// Atomically registers `register` (optionally deregistering `drop` first).
/// If registering `register` fails for any reason (e.g., homegrown or foreign quota),
/// the squad registration state is rolled back so neither player is left stranded.
pub fn swap(world: &World, career: &mut Career, register: Id, drop: Option<Id>) -> Result<String, String> {
    let Some(drop_id) = drop else {
        return set(world, career, register, true);
    };
    let snap_left = career.extra.registration.left_out.clone();
    let snap_ai = career.extra.registration.ai_left_out.clone();
    let snap_slots = career.extra.registration.injury_slots;
    let snap_inj = career.extra.registration.injury_deregistered.clone();
    let reg_name = world.player(register).map(|p| p.person.full_name()).unwrap_or_default();
    let drop_name = world.player(drop_id).map(|p| p.person.full_name()).unwrap_or_default();
    set(world, career, drop_id, false)?;
    match set(world, career, register, true) {
        Ok(_) => Ok(format!("{reg_name} is registered in place of {drop_name}.")),
        Err(why) => {
            career.extra.registration.left_out = snap_left;
            career.extra.registration.ai_left_out = snap_ai;
            career.extra.registration.injury_slots = snap_slots;
            career.extra.registration.injury_deregistered = snap_inj;
            Err(why)
        }
    }
}

/// Reconciles every AI-managed club's registered squad against its competition's
/// squad limit, homegrown minimum and foreign-player cap in a single pass.
pub fn sync_ai_registrations(world: &World, career: &mut Career) {
    let user_club = (career.seat.at_club() && career.seat.person.is_none() && !career.sacked).then_some(career.club_id);
    let year = career.season.year;
    let mut by_club: BTreeMap<Id, Vec<&Player>> = BTreeMap::new();
    for p in &world.players {
        let Some(cid) = p.club_id else { continue };
        if Some(cid) == user_club || !needs_place_for_season(p, year) {
            continue;
        }
        by_club.entry(cid).or_default().push(p);
    }

    struct Cand {
        id: Id,
        score: i32,
        is_hg: bool,
        is_dom: bool,
        is_gk: bool,
        left_out: bool,
    }

    let mut ai_left = BTreeSet::new();
    for (club_id, players) in by_club {
        let r = rules(world, club_id);
        if r.limit.is_none() && r.foreign_limit.is_none() {
            continue;
        }
        let nation = world.club_nation(club_id).to_string();
        let mut cands: Vec<Cand> = players
            .into_iter()
            .map(|p| {
                let long_injury = career.players.get(&p.id).is_some_and(|s| s.injury_days >= 60);
                let score = i32::from(p.ability) - if long_injury { 30 } else { 0 };
                Cand {
                    id: p.id,
                    score,
                    is_hg: homegrown(p, world, club_id),
                    is_dom: domestic(world, p, &nation),
                    is_gk: p.position == Position::GK,
                    left_out: false,
                }
            })
            .collect();

        for _ in 0..cands.len() {
            let mut reg_count = 0usize;
            let mut hg_count = 0usize;
            let mut foreign_count = 0usize;
            let mut gk_count = 0usize;
            for c in &cands {
                if c.left_out {
                    continue;
                }
                reg_count += 1;
                if c.is_hg {
                    hg_count += 1;
                }
                if !c.is_dom {
                    foreign_count += 1;
                }
                if c.is_gk {
                    gk_count += 1;
                }
            }
            let lost = usize::from(r.homegrown_min).saturating_sub(hg_count);
            let over_foreign = r.foreign_limit.is_some_and(|f| foreign_count > usize::from(f));
            let over_limit = r.limit.is_some_and(|l| reg_count > usize::from(l).saturating_sub(lost));
            if !over_foreign && !over_limit {
                break;
            }
            let protect_hg = !over_foreign && hg_count <= usize::from(r.homegrown_min);
            let has_non_hg = protect_hg && cands.iter().any(|c| !c.left_out && !c.is_hg);
            let pick_idx = cands
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.left_out && (!over_foreign || !c.is_dom) && (!has_non_hg || !c.is_hg))
                .min_by_key(|(_, c)| {
                    let gk_bonus = if c.is_gk && gk_count <= 1 { 200 } else { 0 };
                    (c.score + gk_bonus, c.id)
                })
                .map(|(idx, _)| idx);
            let Some(idx) = pick_idx else { break };
            cands[idx].left_out = true;
            ai_left.insert(cands[idx].id);
        }
    }
    career.extra.registration.ai_left_out = ai_left;
    career.extra.registration.ai_synced_day = Some(career.date);
}

/// Keeps the list legal: forgets players who left, and when the squad is
/// over the limit leaves out the weakest until it fits. Also enforces
/// competition registration rules across AI clubs.
pub fn daily(world: &World, career: &mut Career) {
    let club = career.club_id;
    let year = career.season.year;
    let user_active = career.seat.at_club() && career.seat.person.is_none() && !career.sacked;
    let mine: BTreeSet<Id> = world.squad(club).filter(|p| needs_place_for_season(p, year)).map(|p| p.id).collect();
    career.extra.registration.left_out.retain(|id| mine.contains(id));
    if open(career) {
        career.extra.registration.injury_slots = 0;
        career.extra.registration.injury_deregistered.clear();
    }
    if user_active {
        let user_squad: BTreeSet<Id> = world.squad(club).map(|p| p.id).collect();
        career.extra.registration.ai_left_out.retain(|id| !user_squad.contains(id));
    }
    if career.extra.registration.appeals_year != career.season.year {
        career.extra.registration.appeals_year = career.season.year;
        career.extra.registration.appeals.clear();
    }
    let need_ai_sync = market::window_closes(career.date).is_some()
        || career.extra.registration.ai_synced_day.is_none_or(|d| d.days_until(career.date) >= 14);
    if need_ai_sync {
        sync_ai_registrations(world, career);
    }
    if !user_active {
        career.extra.registration.left_out.clear();
        return;
    }
    let mut dropped = Vec::new();
    let nation = world.club_nation(club).to_string();
    for _ in 0..40 {
        if problem(world, career).is_none() {
            break;
        }
        let r = rules(world, club);
        let c = count(world, career);
        let over_foreign = r.foreign_limit.is_some_and(|f| c.foreign > usize::from(f));
        // Weakest first; never drop a homegrown player while at or below the minimum
        // if any non-homegrown player can be dropped instead (dropping a homegrown
        // player costs a squad slot and makes zero progress toward compliance).
        let protect_hg = !over_foreign && c.homegrown <= usize::from(r.homegrown_min);
        let has_non_hg = protect_hg
            && world
                .squad(club)
                .any(|p| needs_place_for_season(p, year) && eligible(career, p.id) && !homegrown(p, world, club));
        let pick = world
            .squad(club)
            .filter(|p| needs_place_for_season(p, year) && eligible(career, p.id))
            .filter(|p| !over_foreign || !domestic(world, p, &nation))
            .filter(|p| !has_non_hg || !homegrown(p, world, club))
            .min_by_key(|p| (u32::from(p.ability), p.id))
            .map(|p| (p.id, p.person.full_name()));
        let Some((id, name)) = pick else { break };
        career.extra.registration.left_out.insert(id);
        dropped.push(name);
    }
    if !dropped.is_empty() {
        career.message(
            "Club secretary",
            "Squad registration",
            format!("The squad is over the registration limit, so I have left out: {}. You can change the list on the Registration screen while registration is open.", dropped.join(", ")),
        );
    }
}

/// Years of continuous/cumulative club residence needed to gain citizenship in `nation`
/// (`0` when the nation does not naturalise foreign players).
pub fn naturalisation_years(world: &World, nation: &str) -> u8 {
    world
        .nations
        .iter()
        .find(|n| n.code == nation)
        .map(|n| n.record.naturalisation_years)
        .unwrap_or(0)
}

/// Monthly residency tracker (called on day 1 of each month): accrues 30 days
/// for every player currently registered at a club in a foreign nation, and
/// grants naturalised second nationality once `naturalisation_years * 365` days
/// have been reached.
pub fn monthly_residency(world: &mut World, career: &mut Career) {
    let club_nations: BTreeMap<Id, String> = world.clubs.iter().map(|c| (c.id, c.nation.clone())).collect();
    let nat_days: BTreeMap<String, u16> = world
        .nations
        .iter()
        .filter(|n| n.record.naturalisation_years > 0)
        .map(|n| (n.code.clone(), u16::from(n.record.naturalisation_years).saturating_mul(365)))
        .collect();
    if nat_days.is_empty() {
        return;
    }
    let user_club = (career.seat.at_club() && career.seat.person.is_none() && !career.sacked).then_some(career.club_id);
    let mut granted: Vec<(Id, String, String, bool)> = Vec::new();
    for p in world.players.iter_mut() {
        let Some(cid) = p.club_id else { continue };
        let Some(nation) = club_nations.get(&cid) else { continue };
        let Some(&needed) = nat_days.get(nation) else { continue };
        if p.person.nationalities().any(|n| n == nation) {
            continue;
        }
        let key = (p.id, nation.clone());
        let entry = career.extra.registration.residency_days.entry(key.clone()).or_insert(0);
        *entry = entry.saturating_add(30);
        if *entry >= needed {
            p.person.identity.other_nationalities.push(nation.clone());
            career.extra.registration.residency_days.remove(&key);
            let ours = Some(cid) == user_club || p.loan.as_ref().is_some_and(|l| Some(l.parent_id) == user_club);
            if ours {
                granted.push((p.id, p.person.full_name(), nation.clone(), p.loan.is_some()));
            }
        }
    }
    for (_pid, pname, nation, on_loan) in granted {
        let nname = world.nation_name(&nation);
        let note = if on_loan {
            format!("{pname} has completed his residency while on loan and gained {nname} citizenship. He now holds {nname} nationality for registration and work-permit rules.")
        } else {
            format!("{pname} has completed his residency and gained {nname} citizenship. He now counts as a {nname} national for registration and work-permit rules.")
        };
        career.message("Club secretary", &format!("Citizenship granted: {pname}"), note);
    }
}

// ------------------------------------------------------------ work permits

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Permit {
    NotNeeded,
    Granted(String),
    Refused(String),
}

/// Whether `player` may be signed by `club` under the work permit rules.
pub fn permit(world: &World, career: &Career, club: Id, player: &Player) -> Permit {
    let r = rules(world, club);
    let nation = world.club_nation(club).to_string();
    if !r.permits || domestic(world, player, &nation) || player.club_id.is_some_and(|c| world.club_nation(c) == nation) {
        return Permit::NotNeeded;
    }
    // Appeals are the career club's own cases.
    if let Some(ok) = career.extra.registration.appeals.get(&player.id).filter(|_| club == career.club_id) {
        return if *ok { Permit::Granted("granted on appeal".into()) } else { Permit::Refused("refused, and the appeal failed".into()) };
    }
    let threshold = world.nations.iter().find(|n| n.code == nation).map(|n| n.record.profile.rules.permit_threshold).unwrap_or(60);
    let intl_code = player.person.identity.international_nation.as_deref().unwrap_or(&player.person.nationality);
    let player_nation_rep = world.nations.iter().find(|n| n.code == intl_code).map(|n| n.record.reputation).unwrap_or(0);
    let tier = world.club(club).map(|c| c.tier).unwrap_or(1);
    // An established international (fewer caps required for top-ranked nations
    // meeting the nation's permit_threshold), a well-known player, or one clearly
    // good enough for the division.
    let bar = if tier <= 1 { 62 } else { 54 };
    if player.caps >= 10 {
        Permit::Granted(format!("{} caps", player.caps))
    } else if player.caps >= 5 && player_nation_rep >= threshold.max(1) {
        Permit::Granted(format!("{} caps for a top nation", player.caps))
    } else if player.reputation.world >= 60 {
        Permit::Granted("an established name".into())
    } else if player.ability >= bar {
        Permit::Granted("good enough for the division".into())
    } else if world.age(&player.person) <= 21 && player.hidden.potential >= bar + 12 {
        Permit::Granted("an exceptional young talent".into())
    } else {
        Permit::Refused("too few caps and not established enough".into())
    }
}

/// The check the transfer market makes before the player's club opens talks.
pub fn permit_check(world: &World, career: &Career, club: Id, player: &Player) -> Result<(), String> {
    match permit(world, career, club, player) {
        Permit::Refused(why) => {
            Err(format!("{} would not get a work permit ({why}). You can appeal once a season on the Registration screen.", player.person.full_name()))
        }
        _ => Ok(()),
    }
}

pub fn appeal(world: &World, career: &mut Career, player: Id) -> Result<String, String> {
    if !career.seat.trades() || career.sacked {
        return Err("Whoever runs the club's transfers makes the appeal.".into());
    }
    let p = world.player(player).ok_or("No such player.")?;
    let name = p.person.full_name();
    if career.extra.registration.appeals.contains_key(&player) {
        return Err(format!("{name}'s case has already been heard this season."));
    }
    if !matches!(permit(world, career, career.club_id, p), Permit::Refused(_)) {
        return Err(format!("{name} does not need an appeal."));
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("permit-{player}-{}", career.season.year)));
    // The closer he is to the standard, the better the case.
    let odds = (0.2 + f64::from(p.ability.saturating_sub(40)) / 60.0 + f64::from(p.caps) / 30.0).clamp(0.1, 0.75);
    let ok = rng.chance(odds);
    career.extra.registration.appeals.insert(player, ok);
    Ok(if ok { format!("The panel has granted {name} a work permit.") } else { format!("The panel has turned down the appeal for {name}.") })
}

pub fn badge(world: &World, career: &Career) -> usize {
    usize::from(career.seat.at_club() && problem(world, career).is_some())
}

pub fn page(world: &World, career: &Career) -> Page {
    let club = career.club_id;
    let year = career.season.year;
    let r = rules(world, club);
    let c = count(world, career);
    let nation = world.club_nation(club).to_string();
    let can = can_edit(career);
    let is_open = open(career);
    let mut rows = Vec::new();
    let mut squad: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    squad.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    for p in squad {
        let age = world.age(&p.person);
        let free = !needs_place_for_season(p, year);
        let reg = eligible(career, p.id);
        let status = if free {
            cell(format!("No place needed ({FREE_AGE} or under)", FREE_AGE = FREE_AGE())).tone("good")
        } else if reg {
            cell("Registered")
        } else {
            cell("Left out").tone("bad")
        };
        let hg = world.club(club).map(|k| p.homegrown_at(k).label()).unwrap_or("");
        let mut rw = row(vec![
            pcell(world, p.id),
            cell(format!("{:?}", p.position).to_uppercase()),
            cell(age.to_string()),
            cell(world.nation_name(&p.person.nationality)),
            cell(hg),
            cell(if domestic(world, p, &nation) { "Domestic" } else { "Foreign" }),
            status,
        ]);
        if can && !free {
            let injured_long = career.players.get(&p.id).is_some_and(|s| s.injury_days >= 60);
            rw = rw.act(if reg {
                act("Leave out", "set")
                    .arg("player", p.id)
                    .arg("on", false)
                    .off((!is_open && !injured_long).then(|| "Registration is closed (only players out for 60+ days can be taken off).".to_string()))
            } else {
                let off_reason = if is_open {
                    None
                } else if career.extra.registration.injury_deregistered.contains(&p.id) {
                    Some("Deregistered for a long-term injury; wait for registration to reopen.".to_string())
                } else if career.extra.registration.injury_slots == 0 {
                    Some("Registration is closed (deregister a registered player out for 60+ days first).".to_string())
                } else {
                    None
                };
                act("Register", "set").arg("player", p.id).arg("on", true).primary().off(off_reason)
            });
        }
        rows.push(rw);
    }
    let mut summary = vec![
        fact(
            "Squad limit",
            r.limit
                .map(|l| format!("{} of {l} places used", c.registered))
                .unwrap_or_else(|| format!("No limit in this division ({} registered)", c.registered)),
        ),
        fact(
            "Homegrown",
            if r.homegrown_min > 0 { format!("{} of the {} required", c.homegrown, r.homegrown_min) } else { format!("{} (no minimum)", c.homegrown) },
        )
        .tone(if c.lost > 0 { "bad" } else { "" })
        .tip("Trained at this club or in this nation. Each one short of the minimum costs a place in the squad."),
        fact("Foreign players", r.foreign_limit.map(|f| format!("{} of {f} allowed", c.foreign)).unwrap_or_else(|| format!("{} (no limit)", c.foreign))),
        fact("Registration", if is_open { "Open" } else { "Closed until the next transfer window" }).tone(if is_open { "good" } else { "" }),
        fact("Work permits", if r.permits { "Needed for players from outside the nation" } else { "Not needed here" }),
    ];
    if r.limit.is_none() && r.foreign_limit.is_none() {
        summary.push(fact("Note", "This division has no squad limit, so everyone is registered."));
    } else if r.limit.is_none() && r.foreign_limit.is_some() {
        summary.push(fact("Note", "This division has no overall squad limit, but foreign players are capped."));
    }
    let mut first = vec![facts("This season's rules", summary)];
    if let Some(why) = problem(world, career) {
        first.push(toned(why, "bad"));
    }
    first.push(table("Senior squad", &["Player", "Pos", "Age", "Nation", "Trained", "Status", "Registration"], rows, "No senior players."));
    first.push(note(
        "A player left out cannot be picked. Outside a window, a place can only be given to replace a registered player injured for two months or more.",
    ));
    // Work permits for the shortlist.
    let mut permits = Vec::new();
    if r.permits {
        for id in &career.market.shortlist {
            let Some(p) = world.player(*id) else { continue };
            let (text, tone, appealable) = match permit(world, career, club, p) {
                Permit::NotNeeded => continue,
                Permit::Granted(why) => (format!("Would be granted ({why})"), "good", false),
                Permit::Refused(why) => (format!("Would be refused ({why})"), "bad", !career.extra.registration.appeals.contains_key(id)),
            };
            let mut rw = row(vec![pcell(world, *id), cell(world.nation_name(&p.person.nationality)), cell(p.caps.to_string()), cell(text).tone(tone)]);
            if appealable && career.seat.trades() {
                rw = rw.act(act("Appeal", "appeal").arg("player", *id).confirm("Each player's case is heard once a season. Appeal now?"));
            }
            permits.push(rw);
        }
    }
    let permit_blocks = if r.permits {
        vec![
            note("Players from outside the nation need a work permit to sign. Established internationals, well-known players and those clearly good enough for the division get one; others are refused and can appeal once a season."),
            table("Foreign players on your shortlist", &["Player", "Nation", "Caps", "Work permit"], permits, "Nobody on your shortlist needs a permit."),
        ]
    } else {
        vec![note("Work permits are not needed in this division.")]
    };
    // Squad numbers tab (assign/auto-assign 1..=max_number before registration or anytime a player joins).
    let max_num = r.max_number;
    let squad_rank = |s: SquadRole| match s {
        SquadRole::Senior => 0u8,
        SquadRole::Reserve => 1u8,
        SquadRole::Youth => 2u8,
    };
    let mut all_squad: Vec<&Player> = world.squad(club).collect();
    all_squad.sort_by(|a, b| {
        let sa = squad_rank(a.squad);
        let sb = squad_rank(b.squad);
        let na = a.contract.as_ref().and_then(|c| c.squad_number).unwrap_or(100);
        let nb = b.contract.as_ref().and_then(|c| c.squad_number).unwrap_or(100);
        sa.cmp(&sb).then(na.cmp(&nb)).then(b.ability.cmp(&a.ability)).then(a.id.cmp(&b.id))
    });
    let num_rows: Vec<pages::Row> = all_squad
        .into_iter()
        .map(|p| {
            let cur = p.contract.as_ref().and_then(|c| c.squad_number);
            let cur_str = cur.map(|n| format!("#{n}")).unwrap_or_else(|| "Unassigned".into());
            let squad_label = match p.squad {
                SquadRole::Senior => "Senior",
                SquadRole::Reserve => "Reserve",
                SquadRole::Youth => "Youth",
            };
            let mut rw = row(vec![
                pcell(world, p.id),
                cell(format!("{:?}", p.position)),
                cell(squad_label),
                cell(cur_str).tone(if cur.is_some() { "good" } else { "warn" }),
            ]);
            if career.seat.at_club() && !career.sacked {
                rw = rw.act(
                    act("Set #", "set_number")
                        .arg("player", p.id)
                        .input(pages::number("number", &format!("Shirt number (1-{max_num})"), i64::from(cur.unwrap_or(1).min(max_num)), 1, i64::from(max_num))),
                );
            }
            rw
        })
        .collect();
    let numbers_blocks = vec![
        note(format!("Assign squad shirt numbers (1–{max_num}) before registering your squad, or use Auto-assign to fill missing numbers by position.")),
        pages::actions("Quick actions", vec![act("Auto-assign missing numbers", "auto_numbers")]),
        table("Squad numbers", &["Player", "Pos", "Squad", "Shirt #"], num_rows, "No players at the club."),
    ];
    Page {
        title: "Squad registration".into(),
        intro: "Who is registered to play, squad shirt numbers, and the rules on homegrown and foreign players.".into(),
        tabs: vec![
            tab("squad", "Registered squad", first).badge(badge(world, career)),
            tab("numbers", "Squad numbers", numbers_blocks),
            tab("permits", "Work permits", permit_blocks),
        ],
        ..Default::default()
    }
}

fn set_number(world: &mut World, career: &mut Career, player_id: Id, num: u8) -> Result<String, String> {
    if !career.seat.at_club() || career.sacked {
        return Err("Only club management can assign squad numbers.".into());
    }
    let club = career.club_id;
    let max = rules(world, club).max_number;
    if !(1..=max).contains(&num) {
        return Err(format!("Shirt number must be between 1 and {max}."));
    }
    if world.player(player_id).is_some_and(|p| p.contract.is_none()) {
        return Err("He has no contract with the club to wear a number under.".into());
    }
    // Clear the number from any teammate currently wearing it.
    let mut swapped_from: Option<String> = None;
    for p in world.players.iter_mut().filter(|p| p.club_id == Some(club) && p.id != player_id) {
        if let Some(c) = p.contract.as_mut() {
            if c.squad_number == Some(num) {
                c.squad_number = None;
                swapped_from = Some(p.person.full_name());
            }
        }
    }
    let Some(p) = world.players.iter_mut().find(|p| p.id == player_id && p.club_id == Some(club)) else {
        return Err("Player is not at your club.".into());
    };
    let name = p.person.full_name();
    let prev_num = p.contract.as_ref().and_then(|c| c.squad_number);
    if let Some(c) = p.contract.as_mut() {
        c.squad_number = Some(num);
    }
    // Classic #9 / #10 / #1 boost for key players (once per player per club).
    if prev_num != Some(num)
        && ((num == 1 && p.position == crate::model::Position::GK)
            || (matches!(num, 9 | 10) && matches!(p.position, crate::model::Position::ST | crate::model::Position::AM)))
        && career.extra.registration.number_boosted.insert(player_id)
    {
        career.talk.shift_mood(player_id, 2);
    }
    Ok(match swapped_from {
        Some(other) => format!("{name} assigned #{num} (unassigned from {other})."),
        None => format!("{name} assigned #{num}."),
    })
}

fn auto_numbers(world: &mut World, career: &mut Career) -> Result<String, String> {
    if !career.seat.at_club() || career.sacked {
        return Err("Only club management can assign squad numbers.".into());
    }
    let club = career.club_id;
    let max = rules(world, club).max_number;
    let mut used: BTreeSet<u8> = world
        .players
        .iter()
        .filter(|p| p.club_id == Some(club))
        .filter_map(|p| p.contract.as_ref().and_then(|c| c.squad_number))
        .collect();
    let mut order: Vec<(Id, u8, crate::model::Position, u8)> = world
        .players
        .iter()
        .filter(|p| p.club_id == Some(club) && p.contract.as_ref().is_some_and(|c| c.squad_number.is_none()))
        .map(|p| {
            let rank = match p.squad {
                SquadRole::Senior => 0,
                SquadRole::Reserve => 1,
                SquadRole::Youth => 2,
            };
            (p.id, rank, p.position, p.ability)
        })
        .collect();
    order.sort_by(|a, b| a.1.cmp(&b.1).then(b.3.cmp(&a.3)).then(a.0.cmp(&b.0)));
    let mut assigned = 0usize;
    for (pid, _, pos, _) in order {
        use crate::model::Position::*;
        let prefs: &[u8] = match pos {
            GK => &[1, 13, 23, 30],
            RB => &[2, 12, 22],
            LB => &[3, 15, 25],
            CB => &[4, 5, 6, 14, 16],
            DM => &[6, 4, 16, 18],
            CM => &[8, 6, 14, 18, 20],
            AM => &[10, 8, 20, 21],
            LW => &[11, 7, 17, 19],
            RW => &[7, 11, 17, 21],
            ST => &[9, 10, 19, 29],
        };
        let pick = prefs
            .iter()
            .copied()
            .find(|n| !used.contains(n))
            .filter(|&n| n <= max)
            .or_else(|| (1u8..=max).find(|n| !used.contains(n)));
        if let Some(n) = pick {
            used.insert(n);
            if let Some(c) = world.players.iter_mut().find(|x| x.id == pid).and_then(|p| p.contract.as_mut()) {
                c.squad_number = Some(n);
                assigned += 1;
            }
        }
    }
    Ok(if assigned == 0 {
        "Every player already has a squad number.".into()
    } else {
        format!("Assigned squad numbers to {assigned} players.")
    })
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "set" => set(world, career, pages::arg_id(args, "player")?, args.get("on").and_then(|v| v.as_bool()).unwrap_or(true)),
        "appeal" => appeal(world, career, pages::arg_id(args, "player")?),
        "set_number" => {
            let pid = pages::arg_id(args, "player")?;
            let n = args.get("number").and_then(|v| v.as_i64()).or_else(|| args.get("number").and_then(|v| v.as_str()).and_then(|s| s.parse().ok())).ok_or("Missing shirt number.")?;
            set_number(world, career, pid, n.clamp(0, i64::from(u8::MAX)) as u8)
        }
        "auto_numbers" => auto_numbers(world, career),
        _ => Err("Unknown registration command.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn residency_days_json_round_trip() {
        let mut reg = Registration::default();
        reg.residency_days.insert((42, "ENG".into()), 365);
        reg.residency_days.insert((108, "ESP".into()), 1200);

        let json = serde_json::to_string(&reg).expect("Registration with residency_days must serialize to JSON");
        let decoded: Registration = serde_json::from_str(&json).expect("Registration with residency_days must deserialize from JSON");
        assert_eq!(decoded, reg);
    }

    #[test]
    fn empty_residency_days_omitted_and_defaults() {
        let reg = Registration::default();
        let json = serde_json::to_string(&reg).expect("empty Registration must serialize to JSON");
        assert!(!json.contains("residency_days"));
        let decoded: Registration = serde_json::from_str(&json).expect("empty Registration must deserialize from JSON");
        assert_eq!(decoded, reg);
    }

    #[test]
    fn prune_players_removes_retired_entries() {
        let pack = crate::Pack::england();
        let mut world = crate::generate(&pack, 301);
        let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
        let mut career = crate::career::new_career(&mut world, club, crate::career::Seat::club(true, true)).unwrap();

        let live_id = world.squad(club).next().unwrap().id;
        let gone_id = 999_999;
        let reg = &mut career.extra.registration;
        reg.residency_days.insert((live_id, "ENG".into()), 400);
        reg.residency_days.insert((gone_id, "ENG".into()), 900);
        reg.number_boosted.insert(live_id);
        reg.number_boosted.insert(gone_id);
        reg.left_out.insert(live_id);
        reg.left_out.insert(gone_id);
        reg.ai_left_out.insert(gone_id);
        reg.injury_deregistered.insert(gone_id);
        reg.appeals.insert(live_id, true);
        reg.appeals.insert(gone_id, false);

        let live: BTreeSet<Id> = [live_id].into_iter().collect();
        prune_players(&mut career, &live);

        let reg = &career.extra.registration;
        assert!(reg.residency_days.contains_key(&(live_id, "ENG".into())));
        assert!(!reg.residency_days.contains_key(&(gone_id, "ENG".into())));
        assert!(reg.number_boosted.contains(&live_id));
        assert!(!reg.number_boosted.contains(&gone_id));
        assert!(reg.left_out.contains(&live_id));
        assert!(!reg.left_out.contains(&gone_id));
        assert!(!reg.ai_left_out.contains(&gone_id));
        assert!(!reg.injury_deregistered.contains(&gone_id));
        assert!(reg.appeals.contains_key(&live_id));
        assert!(!reg.appeals.contains_key(&gone_id));
    }

    #[test]
    fn shirt_number_mood_boost_fires_once() {
        let pack = crate::Pack::england();
        let mut world = crate::generate(&pack, 302);
        let club = world.clubs.iter().find(|c| c.tier == 1).unwrap().id;
        let mut career = crate::career::new_career(&mut world, club, crate::career::Seat::club(true, true)).unwrap();

        let st = world.squad(club).find(|p| p.position == crate::model::Position::ST && p.contract.is_some()).unwrap().id;
        if let Some(c) = world.players.iter_mut().find(|p| p.id == st).and_then(|p| p.contract.as_mut()) {
            c.squad_number = Some(19);
        }
        let mood0 = career.talk.mood(st);
        set_number(&mut world, &mut career, st, 9).unwrap();
        let mood1 = career.talk.mood(st);
        assert_eq!(mood1, mood0 + 2, "first assignment to #9 should boost mood once");

        // Re-assigning #9 or toggling #9 -> #19 -> #9 must not keep farming mood.
        set_number(&mut world, &mut career, st, 9).unwrap();
        set_number(&mut world, &mut career, st, 19).unwrap();
        set_number(&mut world, &mut career, st, 9).unwrap();
        assert_eq!(career.talk.mood(st), mood1, "repeated #9 assignments must not farm mood");
    }
}
