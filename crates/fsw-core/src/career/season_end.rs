//! The close season: prize money, promotion and relegation, contracts,
//! development and ageing, academy graduates, squad top-ups, then the next season.

use std::collections::BTreeMap;

use crate::model::{CompetitionKind, DevelopmentCurve, Id, Position, SquadRole, World};
use crate::pack::Pack;
use crate::rng::Rng;
use crate::worldgen::{tier_index, PlayerFactory};

use super::*;

crate::knobs! {
    KNOBS in "season_end", group "transfers", section "Summer squad rebuild";
    MIN_SENIORS: usize = 20;
    MIN_KEEPERS: usize = 2;
    MIN_FREE_AGENTS: usize = 200;
    /// Senior squad an AI club rebuilds to each summer, by tier.
    AI_SQUAD: [usize; 5] = [25, 24, 23, 22, 21];
    /// Chance an AI club renews a player it would like to keep.
    AI_RENEW: f64 = 0.9;
    /// How far over its wage budget an AI board goes to keep a key player
    /// (renewed at the going rate), as a multiple of the budget.
    AI_KEY_STRETCH: f64 = 1.15;
    /// Chance a player without a club for a whole season leaves the game.
    FREE_AGENT_DROP: f64 = 0.6;
}

pub(super) struct SettledSeason {
    tables: BTreeMap<Id, Vec<Id>>,
    champions: Vec<(Id, Id)>,
    cup_winners: Vec<(Id, Id)>,
    leagues: Vec<(Id, u8, String)>,
    projected_comp: std::collections::HashMap<Id, Id>,
    projected_tier: std::collections::HashMap<Id, u8>,
    promoted: Vec<Id>,
    relegated: Vec<Id>,
    old_user_comp: Id,
    user_position: u8,
}

/// Settles closing-season tables, TV merit, league prizes, promotion/relegation
/// outcomes (without mutating `world.clubs` divisions yet), and commercial
/// season bonuses so FFP/PSR, insolvency, corporation tax and board grading
/// run against complete closing-season accounts in the closing division.
pub(super) fn settle_prizes_and_bonuses(world: &mut World, career: &mut Career) -> SettledSeason {
    let user = career.club_id;

    // Pay held-back TV merit before closing accounts.
    super::extra::finance::season_end(world, career);

    // Final tables, prize money and champions.
    let mut tables: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    let mut champions = Vec::new();
    for &comp in career.season.leagues.clone().keys() {
        let order: Vec<Id> = career.table(comp).iter().map(|r| r.club_id).collect();
        if let Some(&c) = order.first() {
            champions.push((comp, c));
        }
        let pot = super::economy::prize_pot(world, comp);
        let n = order.len() as i64;
        let weights: i64 = (1..=n).sum();
        for (i, &club) in order.iter().enumerate() {
            let prize = pot * (n - i as i64) / weights.max(1);
            credit(world, career, club, prize, |l, v| l.prize += v);
            if club == user {
                super::extra::finance::note_league_prize(career, prize);
            }
        }
        tables.insert(comp, order);
    }
    let mut cup_winners: Vec<(Id, Id)> = career.season.cups.iter().filter_map(|c| c.winner.map(|w| (c.competition_id, w))).collect();
    cup_winners.extend(super::continental::winners(career));
    cup_winners.extend(super::euro::winners(career));

    // Promotion and relegation between neighbouring tiers of each nation.
    // Process top-down (tier 1 -> 2 -> 3 ...) on projected maps so clubs stay
    // in their closing-season divisions during FFP/tax/board judgement, and so
    // a B-team cannot promote into a division its parent is being relegated into
    // in the same summer.
    let mut leagues: Vec<(Id, u8, String)> =
        world.competitions.iter().filter(|c| c.kind == CompetitionKind::League).filter_map(|c| c.tier.map(|t| (c.id, t, c.nation.clone()))).collect();
    leagues.sort_by_key(|&(id, tier, _)| (tier, id));
    let lower_leagues = |nation: &str, t: u8| -> Vec<Id> { leagues.iter().filter(|(_, tier, n)| *tier == t && n == nation).map(|(id, _, _)| *id).collect() };
    // Snapshot reserve status and parent affiliation before applying tier moves
    // (because `world.is_reserve_club` checks `club.tier > parent.tier` for
    // parent-affiliated reserves, which would flip once both share a tier).
    let reserve_clubs: std::collections::HashSet<Id> = world.clubs.iter().filter(|c| world.is_reserve_club(c.id)).map(|c| c.id).collect();
    let reserve_parents: std::collections::HashMap<Id, Id> =
        reserve_clubs.iter().filter_map(|&id| world.parent_club(id).map(|pid| (id, pid))).collect();
    let mut projected_comp: std::collections::HashMap<Id, Id> = world.clubs.iter().map(|c| (c.id, c.competition_id)).collect();
    let mut projected_tier: std::collections::HashMap<Id, u8> = world.clubs.iter().map(|c| (c.id, c.tier)).collect();
    let club_nation: std::collections::HashMap<Id, String> = world.clubs.iter().map(|c| (c.id, c.nation.clone())).collect();

    let mut moves: Vec<(Id, Id, u8)> = Vec::new(); // club, new competition, new tier
    let mut promoted = Vec::new();
    let mut relegated = Vec::new();
    for (upper, tier, nation) in &leagues {
        let (upper, tier) = (*upper, *tier);
        let lowers = lower_leagues(nation, tier + 1);
        if lowers.is_empty() {
            continue;
        }
        let upper_comp = world.competition(upper).unwrap().clone();
        let down = usize::from(upper_comp.relegation);
        let upper_order = &tables[&upper];
        let going_down: Vec<Id> = upper_order.iter().rev().take(down).copied().collect();
        for &c in &going_down {
            projected_tier.insert(c, tier + 1);
        }
        let can_promote = |club_id: Id| -> bool {
            if !reserve_clubs.contains(&club_id) {
                return true;
            }
            // Reserve/B-teams may never enter the top flight (tier 1) or
            // promote into/above their parent club's projected tier.
            if tier <= 1 {
                return false;
            }
            reserve_parents.get(&club_id).and_then(|pid| projected_tier.get(pid)).is_none_or(|&pt| pt < tier)
        };
        // Who each league below sends up: its automatic places (skipping
        // promotion-ineligible reserve teams), then its play-off winner (or
        // the next eligible club when it held none).
        let ups: Vec<Vec<Id>> = lowers
            .iter()
            .map(|lower| {
                let lower_comp = world.competition(*lower).unwrap();
                let up_auto = usize::from(lower_comp.auto_promotion);
                let lower_order = &tables[lower];
                let eligible: Vec<Id> = lower_order.iter().copied().filter(|&c| can_promote(c)).collect();
                let mut going_up: Vec<Id> = eligible.iter().take(up_auto).copied().collect();
                let playoff_winner = career.season.playoffs.iter().find(|p| p.competition_id == *lower).and_then(|p| p.winner).filter(|&w| can_promote(w));
                match playoff_winner {
                    Some(w) if !going_up.contains(&w) => going_up.push(w),
                    _ => {
                        if let Some(&next) = eligible.get(up_auto) {
                            going_up.push(next);
                        }
                    }
                }
                going_up
            })
            .collect();
        if lowers.len() == 1 {
            // Keep league sizes: as many go up as come down.
            let mut going_up = ups.into_iter().next().unwrap_or_default();
            going_up.truncate(down);
            for &c in &going_down {
                moves.push((c, lowers[0], tier + 1));
                relegated.push(c);
            }
            for &c in &going_up {
                projected_tier.insert(c, tier);
                moves.push((c, upper, tier));
                promoted.push(c);
            }
            continue;
        }
        // Parallel leagues below (North and South): each sends up its own,
        // taken in turn while places last, and the relegated clubs go to the
        // nearest league that still has room, so every league keeps its size.
        let mut going_up: Vec<(usize, Id)> = Vec::new();
        let longest = ups.iter().map(Vec::len).max().unwrap_or(0);
        'fill: for rank in 0..longest {
            for (li, list) in ups.iter().enumerate() {
                if going_up.len() >= down {
                    break 'fill;
                }
                if let Some(&c) = list.get(rank) {
                    going_up.push((li, c));
                }
            }
        }
        let mut room: Vec<usize> = (0..lowers.len()).map(|li| going_up.iter().filter(|(l, _)| *l == li).count()).collect();
        // More going down than coming up: the extra places are shared out.
        let mut extra = going_down.len().saturating_sub(going_up.len());
        let mut li = 0;
        while extra > 0 {
            room[li % lowers.len()] += 1;
            extra -= 1;
            li += 1;
        }
        let spot = |club: Id| -> Option<(f64, f64)> {
            let c = world.club(club)?;
            let v = &world.stadium(c.stadium_id)?.record.venue;
            Some((v.latitude?, v.longitude?))
        };
        let centres: Vec<Option<(f64, f64)>> = lowers
            .iter()
            .map(|lower| {
                let pts: Vec<(f64, f64)> = tables[lower].iter().filter_map(|&c| spot(c)).collect();
                (!pts.is_empty()).then(|| {
                    let n = pts.len() as f64;
                    (pts.iter().map(|p| p.0).sum::<f64>() / n, pts.iter().map(|p| p.1).sum::<f64>() / n)
                })
            })
            .collect();
        for &c in &going_down {
            let here = spot(c);
            let dist = |li: usize| match (here, centres[li]) {
                (Some(a), Some(b)) => (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2),
                _ => li as f64,
            };
            let pick = (0..lowers.len()).filter(|&li| room[li] > 0).min_by(|&a, &b| dist(a).total_cmp(&dist(b))).unwrap_or(0);
            room[pick] = room[pick].saturating_sub(1);
            moves.push((c, lowers[pick], tier + 1));
            relegated.push(c);
        }
        for &(_, c) in &going_up {
            projected_tier.insert(c, tier);
            moves.push((c, upper, tier));
            promoted.push(c);
        }
    }
    for &(club, comp, tier) in &moves {
        projected_comp.insert(club, comp);
        projected_tier.insert(club, tier);
    }
    // Forced B-team relegation cascade on the projected division maps: if a
    // parent club was relegated into (or below) its reserve/B-team's tier,
    // force-relegate the B-team one tier down (when a lower league exists in
    // that nation) and reprieve the highest-placed relegated club from the
    // B-team's league so league sizes stay balanced.
    for _ in 0..8 {
        let mut clashes: Vec<(Id, Id, u8, String)> = reserve_parents
            .iter()
            .filter_map(|(&b_id, &p_id)| {
                let &b_comp = projected_comp.get(&b_id)?;
                let &b_tier = projected_tier.get(&b_id)?;
                let &p_tier = projected_tier.get(&p_id)?;
                let nation = club_nation.get(&b_id)?;
                (b_tier <= p_tier && !lower_leagues(nation, b_tier + 1).is_empty()).then(|| (b_id, b_comp, b_tier, nation.clone()))
            })
            .collect();
        if clashes.is_empty() {
            break;
        }
        clashes.sort_by_key(|&(id, _, tier, _)| (tier, id));
        let mut changed = false;
        for (b_id, b_comp, b_tier, nation) in clashes {
            let lowers = lower_leagues(&nation, b_tier + 1);
            if lowers.is_empty() {
                continue;
            }
            let legal_at_tier = |cid: Id, t: u8, proj_tier: &std::collections::HashMap<Id, u8>| -> bool {
                if !reserve_clubs.contains(&cid) {
                    return true;
                }
                if t <= 1 {
                    return false;
                }
                reserve_parents.get(&cid).and_then(|pid| proj_tier.get(pid)).is_none_or(|&pt| pt < t)
            };
            // Prefer reprieving the highest-placed club just relegated from `b_comp`
            // into one of `lowers`.
            let reprieve_relegated = tables.get(&b_comp).and_then(|ord| {
                ord.iter().copied().find(|&cid| {
                    cid != b_id
                        && relegated.contains(&cid)
                        && projected_comp.get(&cid).is_some_and(|c| lowers.contains(c))
                        && legal_at_tier(cid, b_tier, &projected_tier)
                })
            });
            // Fallback: if no relegated club from `b_comp` is eligible, promote the
            // highest-placed eligible club currently in `lowers`.
            let swap_up = reprieve_relegated.or_else(|| {
                lowers
                    .iter()
                    .filter_map(|l| {
                        tables.get(l).and_then(|ord| {
                            ord.iter().enumerate().find_map(|(pos, &cid)| {
                                (cid != b_id && projected_comp.get(&cid) == Some(l) && legal_at_tier(cid, b_tier, &projected_tier)).then_some((pos, cid))
                            })
                        })
                    })
                    .min_by_key(|&(pos, cid)| (pos, cid))
                    .map(|(_, cid)| cid)
            });
            let target_lower = swap_up.and_then(|cid| projected_comp.get(&cid).copied()).unwrap_or(lowers[0]);
            projected_comp.insert(b_id, target_lower);
            projected_tier.insert(b_id, b_tier + 1);
            promoted.retain(|&id| id != b_id);
            if !relegated.contains(&b_id) {
                relegated.push(b_id);
            }
            if let Some(up_id) = swap_up {
                projected_comp.insert(up_id, b_comp);
                projected_tier.insert(up_id, b_tier);
                if let Some(pos) = relegated.iter().position(|&id| id == up_id) {
                    relegated.remove(pos);
                } else if !promoted.contains(&up_id) {
                    promoted.push(up_id);
                }
            }
            changed = true;
        }
        if !changed {
            break;
        }
    }

    let current_user_comp = world.club(user).map(|c| c.competition_id).unwrap_or(0);
    let old_user_comp = career.season.leagues.iter().find(|(_, clubs)| clubs.contains(&user)).map(|(id, _)| *id).unwrap_or(current_user_comp);
    let user_position = tables.get(&old_user_comp).and_then(|o| o.iter().position(|&c| c == user)).map(|p| p as u8 + 1).unwrap_or(0);

    // Pay commercial performance bonuses into closing-season accounts before
    // FFP/PSR and corporation tax run.
    if career.seat.at_club() && !career.sacked {
        let league_size = tables.get(&old_user_comp).map(|o| o.len()).unwrap_or(0);
        let got = super::commercial::Achieved {
            champion: champions.iter().any(|(_, c)| *c == user),
            promoted: promoted.contains(&user),
            relegated: relegated.contains(&user),
            top_half: user_position > 0 && usize::from(user_position) * 2 <= league_size,
            cups_won: cup_winners.iter().filter(|(_, w)| *w == user).count(),
        };
        super::commercial::season_bonuses(world, career, &got);
    }
    super::commercial::ai_season_bonuses(world, career, &champions, &promoted, &relegated, &cup_winners, &tables);

    SettledSeason { tables, champions, cup_winners, leagues, projected_comp, projected_tier, promoted, relegated, old_user_comp, user_position }
}

pub(super) fn rollover(world: &mut World, career: &mut Career, pack: &Pack, settled: SettledSeason) {
    let SettledSeason { tables, champions, cup_winners, leagues, projected_comp, projected_tier, promoted, relegated, old_user_comp, user_position } = settled;
    let year = career.season.year;
    let mut rng = Rng::new(career.seed).fork(&format!("rollover-{year}"));
    let user = career.club_id;
    let mut notes: Vec<String> = Vec::new();
    // Going wages are in each club's nation's money.
    let scales = super::economy::Scales::new(world);
    let nation_of: BTreeMap<Id, String> = world.clubs.iter().map(|c| (c.id, c.nation.clone())).collect();
    let going_wage = |club: Id, tier: u8, ability: u8| -> i64 {
        super::economy::going_wage_with(&scales, nation_of.get(&club).map(String::as_str).unwrap_or(""), tier, ability)
    };
    let lower_leagues = |nation: &str, t: u8| -> Vec<Id> { leagues.iter().filter(|(_, tier, n)| *tier == t && n == nation).map(|(id, _, _)| *id).collect() };

    // Apply promotion/relegation moves now that closing-season FFP, tax and
    // board reviews are complete.
    for c in world.clubs.iter_mut() {
        if let Some(&comp) = projected_comp.get(&c.id) {
            c.competition_id = comp;
        }
        if let Some(&tier) = projected_tier.get(&c.id) {
            c.tier = tier;
        }
    }
    let league_set: std::collections::HashSet<Id> = leagues.iter().map(|(id, _, _)| *id).collect();
    let mut comp_idx: std::collections::HashMap<Id, usize> = std::collections::HashMap::with_capacity(world.competitions.len());
    for (i, comp) in world.competitions.iter_mut().enumerate() {
        comp_idx.insert(comp.id, i);
        if league_set.contains(&comp.id) {
            comp.club_ids.clear();
        }
    }
    for c in &world.clubs {
        if let Some(&ki) = comp_idx.get(&c.competition_id) {
            world.competitions[ki].club_ids.push(c.id);
        }
    }
    // Reputation follows the division a little.
    let promoted_set: std::collections::HashSet<Id> = promoted.iter().copied().collect();
    let relegated_set: std::collections::HashSet<Id> = relegated.iter().copied().collect();
    for c in world.clubs.iter_mut() {
        if promoted_set.contains(&c.id) {
            c.reputation = c.reputation.saturating_add(3).min(95);
        } else if relegated_set.contains(&c.id) {
            c.reputation = c.reputation.saturating_sub(3).max(5);
        }
    }

    let user_comp = world.club(user).map(|c| c.competition_id).unwrap_or(0);
    let comp_name = |id: Id| world.competition(id).map(|c| c.name.clone()).unwrap_or_default();
    if champions.iter().any(|(_, c)| *c == user) {
        super::supporters::remember(
            career,
            user,
            super::supporters::TerraceKind::Trophy,
            format!("Won the {} title", comp_name(old_user_comp)),
            10,
            10,
            None,
        );
    }
    if promoted.contains(&user) {
        notes.push(format!("Promoted to {}!", comp_name(user_comp)));
        super::supporters::remember(
            career,
            user,
            super::supporters::TerraceKind::Promotion,
            format!("Won promotion to {}", comp_name(user_comp)),
            9,
            9,
            None,
        );
    } else if relegated.contains(&user) {
        notes.push(format!("Relegated to {}.", comp_name(user_comp)));
        super::supporters::remember(
            career,
            user,
            super::supporters::TerraceKind::Relegation,
            format!("Suffered relegation to {}", comp_name(user_comp)),
            -9,
            9,
            None,
        );
    }
    for (comp, w) in &cup_winners {
        if *w == user {
            let cname = comp_name(*comp);
            notes.push(format!("Won the {cname}."));
            let already = career
                .supporters
                .club(user)
                .is_some_and(|t| t.memories.iter().any(|m| m.kind == super::supporters::TerraceKind::Trophy && m.season == career.season.year && m.headline.contains(&cname)));
            if !already {
                super::supporters::remember(
                    career,
                    user,
                    super::supporters::TerraceKind::Trophy,
                    format!("Won the {cname}"),
                    10,
                    10,
                    None,
                );
            }
        }
    }
    super::news::season_honours(world, career, &champions, &promoted, &relegated);
    career.history.push(SeasonRecord {
        year,
        champions: champions.clone(),
        cup_winners: cup_winners.clone(),
        promoted: promoted.clone(),
        relegated: relegated.clone(),
        user_club: if career.seat.at_club() && !career.sacked { user } else { 0 },
        user_competition: old_user_comp,
        user_position,
        ledger: career.clubs.get(&user).map(|c| c.ledger.clone()).unwrap_or_default(),
        positions: tables.iter().flat_map(|(&comp, order)| order.iter().enumerate().map(move |(i, &club)| (club, (comp, i as u8 + 1)))).collect(),
    });
    let record = career.history.last().cloned().unwrap();
    super::roles::season_closed(world, career, &record);
    super::chronicle::season_end(world, career, &record);
    super::extra::awards::season_closed(world, career, &record);
    super::extra::jobs::season_end(world, career);
    super::statlab::season_end(career);

    // Next season's super cups: each nation's champion against its cup
    // winner (the runner-up when the champion won both).
    let mut shields: Vec<super::SuperCup> = Vec::new();
    for sc in world.competitions.iter().filter(|c| c.is_super_cup()) {
        let top = lower_leagues(&sc.nation, 1).first().copied();
        let champion = top.and_then(|t| tables.get(&t)).and_then(|o| o.first().copied());
        let runner_up = top.and_then(|t| tables.get(&t)).and_then(|o| o.get(1).copied());
        let cup = world.competitions.iter().find(|c| c.nation == sc.nation && c.is_national_cup()).map(|c| c.id);
        let cup_winner = cup_winners.iter().find(|(c, _)| Some(*c) == cup).map(|(_, w)| *w);
        let pair = match (champion, cup_winner, runner_up) {
            (Some(a), Some(b), _) if a != b => Some((a, b)),
            (Some(a), _, Some(b)) => Some((a, b)),
            _ => None,
        };
        if let Some((a, b)) = pair {
            shields.push((sc.id, a, b));
        }
    }

    // Next season's continental entries, from the final tables and cups.
    let entries = super::euro::qualify(world, career, &tables, &cup_winners);

    // Dynamic 3-year homegrown accrual: credit youth seasons (ages 15–21) at
    // clubs and nations before expiring contracts release players.
    accrue_homegrown(world, year);

    let today = career.date;
    world.meta.current_date = Some(today);
    market::rollover_start(world, career);
    training::new_season(career);

    // AI boards set the season's budgets now, so renewals and top-ups below
    // keep to them.
    super::ai_budgets(world, career);
    super::set_ticket_prices(world, career);
    // Each club's weekly wage bill, kept up to date as contracts end, are
    // renewed and squads are topped up.
    let mut bill: BTreeMap<Id, i64> = market::all_weekly_wages(world).into_iter().map(|(c, (p, s))| (c, p + s)).collect();
    let budget: BTreeMap<Id, i64> = world.clubs.iter().map(|c| (c.id, c.finances.wage_budget_weekly)).collect();

    // Contracts that ran out. Precompute each club's median ability and
    // 14th-best key-player level once in O(N log S) instead of re-sorting per player.
    let mut squad_ability: std::collections::HashMap<Id, Vec<u8>> = std::collections::HashMap::new();
    for p in world.players.iter().filter(|p| p.squad == SquadRole::Senior) {
        if let Some(c) = p.club_id {
            squad_ability.entry(c).or_default().push(p.ability);
        }
    }
    let mut medians: std::collections::HashMap<Id, u8> = std::collections::HashMap::with_capacity(squad_ability.len());
    let mut key_levels: std::collections::HashMap<Id, u8> = std::collections::HashMap::with_capacity(squad_ability.len());
    for (club, mut v) in squad_ability {
        v.sort_unstable();
        medians.insert(club, v.get(v.len() / 2).copied().unwrap_or(40));
        let k = if v.len() >= 14 { v[v.len() - 14] } else { 0 };
        key_levels.insert(club, k);
    }
    let median = |club: Id| -> u8 { medians.get(&club).copied().unwrap_or(40) };
    let key_level = |club: Id| -> u8 { key_levels.get(&club).copied().unwrap_or(0) };
    let club_tier: std::collections::HashMap<Id, u8> = world.clubs.iter().map(|c| (c.id, c.tier)).collect();
    let mut user_left = Vec::new();
    let mut user_renewed = 0;
    // Key players an AI club over its wage budget renews at the going rate.
    let mut going_rate: std::collections::HashSet<Id> = std::collections::HashSet::new();
    let mut user_options: Vec<String> = Vec::new();
    // (player, club) for everyone released, so the top-up below does not
    // sign a player straight back to the club that just let them go.
    let mut released: std::collections::HashSet<(Id, Id)> = std::collections::HashSet::new();
    // Players who spent the whole season without a club mostly drift out of
    // the professional game, so the free agent list does not grow for ever.
    {
        let me = match career.seat.person {
            Some(super::roles::PersonSeat::Footballer { id }) => Some(id),
            _ => None,
        };
        let wanted: std::collections::BTreeSet<Id> =
            career.market.deals.iter().filter(|d| d.open()).map(|d| d.player_id).chain(career.market.shortlist.iter().copied()).collect();
        let mut gone: Vec<Id> = Vec::new();
        for p in world.players.iter().filter(|p| p.club_id.is_none() && Some(p.id) != me && !wanted.contains(&p.id)) {
            let age = world.age(&p.person);
            let fading = if age >= 30 || p.ability < 42 { 0.25 } else { 0.0 };
            let gk_glut = if p.position == Position::GK && age >= 26 { 0.20 } else { 0.0 };
            if rng.chance((FREE_AGENT_DROP() + fading + gk_glut).min(0.95)) {
                gone.push(p.id);
            }
        }
        let gone: std::collections::BTreeSet<Id> = gone.into_iter().collect();
        career.note_departed(world, gone.iter().copied());
        world.players.retain(|p| !gone.contains(&p.id));
        for id in &gone {
            career.players.remove(id);
        }
    }
    // Precompute senior GK counts per club so AI clubs do not keep renewing
    // 4th/5th/6th senior goalkeepers past contract expiry.
    let mut club_gk_top3: std::collections::HashMap<Id, Vec<Id>> = std::collections::HashMap::new();
    {
        let mut by_c: std::collections::HashMap<Id, Vec<(u8, Id)>> = std::collections::HashMap::new();
        for p in world.players.iter().filter(|p| p.squad == SquadRole::Senior && p.position == Position::GK) {
            if let Some(c) = p.club_id {
                by_c.entry(c).or_default().push((p.ability, p.id));
            }
        }
        for (c, mut list) in by_c {
            list.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            club_gk_top3.insert(c, list.into_iter().take(3).map(|(_, id)| id).collect());
        }
    }
    for i in 0..world.players.len() {
        let (club, expired, age, ability, potential, squad_role, pos) = {
            let p = &world.players[i];
            let expired = p.contract.as_ref().map(|c| c.expires < today).unwrap_or(false);
            (p.club_id, expired, world.age(&p.person), p.ability, p.hidden.potential, p.squad, p.position)
        };
        let Some(club) = club else { continue };
        if !expired {
            continue;
        }
        let youth = squad_role == SquadRole::Youth;
        let reserve = squad_role == SquadRole::Reserve;
        // Options first: an extension at the player's choice, or at the club's.
        if let Some(note) = super::extra::contracts::options_at_expiry(world, career, i, club, user, median(club)) {
            if club == user {
                user_options.push(note);
            }
            continue;
        }
        // He saw the contract out: any loyalty bonus is his.
        let pid = world.players[i].id;
        super::extra::contracts::settle_loyalty(world, career, pid, super::extra::contracts::Ending::Served);
        let keep = if youth {
            true
        } else if club == user && career.seat.trades() {
            // The manager renews contracts himself during the season.
            false
        } else if reserve {
            age <= 22 && (potential >= median(club) + 2 || ability + 8 >= median(club)) && rng.chance(AI_RENEW())
        } else if club == user {
            let max_age = if pos == Position::GK {
                37
            } else if ability >= key_level(club) {
                35
            } else {
                34
            };
            ability + 4 >= median(club) && age < max_age
        } else if career.market.ai_refused.contains(&pid) {
            // He turned down a new deal during the season.
            false
        } else if pos == Position::GK && !club_gk_top3.get(&club).is_none_or(|top| top.len() < 3 || top.contains(&pid)) && age > 21 {
            // Do not auto-renew a 4th+ senior goalkeeper at an AI club.
            false
        } else {
            // The board renews anyone it wants while the wage bill stays
            // within its budget. Over it, a key player is offered the going
            // rate, and kept if that leaves the bill within a stretch of the
            // budget; anyone else leaves.
            let tier = club_tier.get(&club).copied().unwrap_or(4);
            let old = world.players[i].contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
            let going = going_wage(club, tier, ability) * 9 / 10;
            let (now, limit) = (bill.get(&club).copied().unwrap_or(0), budget.get(&club).copied().unwrap_or(0));
            let fits = now - old + old.max(going) <= limit;
            let stretch = ability >= key_level(club) && (now - old + going) as f64 <= limit as f64 * AI_KEY_STRETCH();
            if !fits {
                going_rate.insert(pid);
            }
            let max_age = if pos == Position::GK {
                if ability >= key_level(club) { 38 } else { 36 }
            } else if ability >= key_level(club) {
                35
            } else if ability >= median(club) {
                33
            } else {
                31
            };
            age < max_age && ability + 6 >= median(club) && (fits || stretch) && rng.chance(AI_RENEW())
        };
        let tier = club_tier.get(&club).copied().unwrap_or(4);
        let p = &mut world.players[i];
        let old_wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
        if keep {
            let years = if age < 24 {
                3
            } else if age < 30 {
                2
            } else {
                1
            };
            if let Some(c) = p.contract.as_mut() {
                c.expires = crate::date::Date::new(today.year + years, 6, 30);
                c.terms.started = Some(today);
                c.terms.agreed = Some(today);
                c.terms.clauses.live_release = None;
                c.terms.clauses.live_release_until = None;
                if going_rate.contains(&p.id) {
                    c.wage_weekly = going_wage(club, tier, p.ability) * 9 / 10;
                } else if !youth && !reserve {
                    c.wage_weekly = c.wage_weekly.max(going_wage(club, tier, p.ability) * 9 / 10);
                }
                *bill.entry(club).or_insert(0) += c.wage_weekly - old_wage;
            }
            if club == user {
                user_renewed += 1;
            }
        } else {
            if club == user {
                user_left.push(p.person.full_name());
            }
            *bill.entry(club).or_insert(0) -= old_wage;
            released.insert((p.id, club));
            let released_id = p.id;
            p.club_id = None;
            p.contract = None;
            p.squad = SquadRole::Senior;
            market::clear_resale_clauses(career, released_id);
        }
    }
    career.market.ai_refused.clear();
    super::staffing::rollover(world, career);
    // Staff whose contracts ran out at other clubs sign again, for one to
    // three years rather than all on one-year rolling deals. (At the
    // player's club the auto-renew setting decided, above; with it on they
    // stay for a year.)
    let mut staff_rng = rng.fork("staff-contracts");
    for s in world.staff.iter_mut() {
        let own = s.club_id == Some(user);
        let board = s.role.is_board();
        let Some(c) = s.contract.as_mut() else { continue };
        if c.expires >= today {
            continue;
        }
        let years = if own || board { 1 } else { staff_rng.range_u32(1, 3) as i32 };
        c.expires = crate::date::Date::new(today.year + years, 6, 30);
    }
    if !user_options.is_empty() {
        career.message("Club secretary", "Contract options", user_options.join("\n"));
    }
    if !user_left.is_empty() || user_renewed > 0 {
        let left = if user_left.is_empty() {
            "Nobody left the club.".to_string()
        } else {
            format!("Released at the end of their contracts: {}.", user_left.join(", "))
        };
        career.message("Club secretary", "Contracts", format!("{user_renewed} expiring contracts were renewed. {left}"));
    }

    // Development, dynamic potential, ageing and retirement.
    let club_reps: std::collections::BTreeMap<Id, u8> = world.clubs.iter().map(|c| (c.id, c.reputation)).collect();
    let mut retired: Vec<Id> = Vec::new();
    let me = match career.seat.person {
        Some(super::roles::PersonSeat::Footballer { id }) => Some(id),
        _ => None,
    };
    for p in world.players.iter_mut() {
        let age = p.person.birth_date.age_on(today);
        // Dynamic potential (U2.5): bounded upward breakouts for standout young performers
        // and downward erosion from wasted developmental years or long-term injuries.
        let stats = career.players.get(&p.id);
        let apps = stats.map(|s| s.apps).unwrap_or(0);
        let mins = stats.map(|s| s.minutes).unwrap_or(0);
        let avg_rating = stats.filter(|s| s.apps > 0).map(|s| s.rating_sum / f32::from(s.apps)).unwrap_or(0.0);
        let long_inj = career.pds.season_long_injured.contains(&p.id) || career.pds.long_injured.contains(&p.id);
        let pds_list = career.pds.players.get(&p.id);
        let team_golden = p
            .club_id
            .and_then(|cid| career.pds.teams.get(&cid))
            .is_some_and(|v| v.iter().any(|s| s.kind == crate::pds::Kind::GoldenGeneration));
        let milestone = team_golden
            || pds_list.is_some_and(|v| {
                v.iter().any(|s| matches!(s.kind, crate::pds::Kind::TournamentHero | crate::pds::Kind::LegendNight | crate::pds::Kind::HatTrickHero))
            });
        let wasted_state = pds_list.is_some_and(|v| {
            v.iter().any(|s| matches!(s.kind, crate::pds::Kind::Exiled | crate::pds::Kind::Complacent | crate::pds::Kind::Burnout | crate::pds::Kind::WantsOut))
        });
        let prof = p.hidden.personality.professionalism;
        let amb = p.hidden.personality.ambition;
        let mut pot_delta: i32 = 0;
        let curve = p.hidden.development_curve.effective(p.id);
        let breakout_age_cap = if curve == DevelopmentCurve::LateBloomer { 26 } else { 23 };
        if age <= breakout_age_cap && mins >= 1200 && avg_rating >= 7.15 && (prof >= 55 || amb >= 60) {
            // Taper upward potential breakouts near elite tiers to prevent 90+ inflation.
            let elite_damp = if p.hidden.potential >= 88 { 0.2 } else if p.hidden.potential >= 84 { 0.5 } else { 1.0 };
            let chance = (if avg_rating >= 7.5 || milestone { 0.45 } else { 0.25 }) * elite_damp;
            if rng.chance(chance) {
                pot_delta += if (avg_rating >= 7.6 || milestone) && p.hidden.potential < 85 { 2 } else { 1 };
            }
        }
        if long_inj && rng.chance(0.45) {
            pot_delta -= if age >= 26 { 2 } else { 1 };
        }
        if (19..=23).contains(&age) && p.squad == SquadRole::Senior && apps <= 3 && (wasted_state || prof < 45) && rng.chance(0.35) {
            pot_delta -= 1;
        }
        if pot_delta != 0 {
            let cur_shift = i32::from(p.hidden.potential_shift);
            let next_shift = (cur_shift + pot_delta).clamp(-10, 6);
            let applied = next_shift - cur_shift;
            if applied != 0 {
                let floor = i32::from(p.ability);
                let ceiling = i32::from(p.hidden.potential).max(96);
                p.hidden.potential = (i32::from(p.hidden.potential) + applied).clamp(floor, ceiling) as u8;
                p.hidden.potential_shift = next_shift as i8;
            }
        }
        let club_rep = career.market.value_rep.get(&p.id).copied().or_else(|| p.club_id.and_then(|cid| club_reps.get(&cid).copied()));
        p.value = crate::worldgen::market_value_on(p, career.date, club_rep);

        // Growth and decline happen week by week in training.
        let retire = match age {
            0..=32 => false,
            33..=34 => rng.chance(if p.club_id.is_none() { 0.5 } else { 0.12 }),
            35..=36 => rng.chance(if p.club_id.is_none() { 0.8 } else { 0.4 }),
            _ => true,
        };
        // The player's own footballer retires only when he chooses to.
        if retire && Some(p.id) != me {
            retired.push(p.id);
        }
    }
    career.pds.season_long_injured.clear();
    let retired_set: std::collections::HashSet<Id> = retired.iter().copied().collect();
    let user_retired: Vec<String> = world.players.iter().filter(|p| retired_set.contains(&p.id) && p.club_id == Some(user)).map(|p| p.person.full_name()).collect();
    super::extra::staffroom::players_retiring(world, career, &retired);
    super::extra::tactics_plus::retiring(world, career, &retired);
    career.note_departed(world, retired.iter().copied());
    world.players.retain(|p| !retired_set.contains(&p.id));
    for id in &retired {
        career.players.remove(id);
    }
    let live: std::collections::BTreeSet<Id> = world.players.iter().map(|p| p.id).collect();
    market::prune_players(career, &live, today);
    recruit::prune_players(career, &live);
    scouting::prune_players(career, &live);
    super::extra::registration::prune_players(career, &live);
    if !user_retired.is_empty() {
        career.message("Club secretary", "Retirements", format!("Retired: {}.", user_retired.join(", ")));
    }

    // Youth (U18) -> U21 / Reserves or Senior graduation at age 19, and Reserve aging-out at 22+.
    let club_has_reserves: std::collections::BTreeSet<Id> = world
        .clubs
        .iter()
        .filter(|c| c.tier <= 3 && world.competition(c.competition_id).map(|l| l.playable).unwrap_or(true))
        .map(|c| c.id)
        .collect();
    let mut senior_gk_count: std::collections::HashMap<Id, usize> = std::collections::HashMap::new();
    for p in world.players.iter().filter(|p| p.squad == SquadRole::Senior && p.position == Position::GK) {
        if let Some(c) = p.club_id {
            *senior_gk_count.entry(c).or_insert(0) += 1;
        }
    }
    let mut graduates_user = Vec::new();
    let mut u21_grads_user = Vec::new();
    let mut reserve_promoted_user = Vec::new();
    // The player's academy youngsters the coaches would not have kept.
    let mut not_kept_user = Vec::new();
    let mut youth_released: Vec<Id> = Vec::new();
    for p in world.players.iter_mut() {
        let Some(club) = p.club_id else { continue };
        let age = p.person.birth_date.age_on(today);
        let gk_capped = club != user && p.position == Position::GK && senior_gk_count.get(&club).copied().unwrap_or(0) >= 3;
        if p.squad == SquadRole::Youth && age >= 19 {
            let tier = 4u8; // graduates sign a modest first deal
            let has_res = club_has_reserves.contains(&club);
            if !gk_capped && (p.ability + 4 >= median(club) || (!has_res && (p.ability + 10 >= median(club) || p.hidden.potential >= median(club) + 5))) {
                p.squad = SquadRole::Senior;
                if p.position == Position::GK {
                    *senior_gk_count.entry(club).or_insert(0) += 1;
                }
                if let Some(c) = p.contract.as_mut() {
                    c.wage_weekly = c.wage_weekly.max(going_wage(club, tier, p.ability) / 2);
                    // A first pro deal runs at least a year; a longer one stands.
                    c.expires = c.expires.max(crate::date::Date::new(today.year + 1, 6, 30));
                }
                if club == user {
                    graduates_user.push(p.person.full_name());
                }
            } else if has_res && (p.ability + 12 >= median(club) || p.hidden.potential >= median(club) + 3) {
                p.squad = SquadRole::Reserve;
                if let Some(c) = p.contract.as_mut() {
                    c.wage_weekly = c.wage_weekly.max(going_wage(club, tier, p.ability) / 3);
                    c.expires = c.expires.max(crate::date::Date::new(today.year + 2, 6, 30));
                }
                if club == user {
                    u21_grads_user.push(p.person.full_name());
                }
            } else if club == user {
                // The player's own academy: the decision is the player's. He
                // moves up with the contract he has and runs it out unless
                // he is let go from the academy screen.
                p.squad = if has_res { SquadRole::Reserve } else { SquadRole::Senior };
                not_kept_user.push(p.person.full_name());
            } else {
                p.club_id = None;
                p.contract = None;
                p.squad = SquadRole::Senior;
                youth_released.push(p.id);
            }
        } else if p.squad == SquadRole::Reserve && age >= 22 {
            if club == user || (!gk_capped && (p.ability + 6 >= median(club) || p.hidden.potential >= median(club) + 6)) {
                p.squad = SquadRole::Senior;
                if p.position == Position::GK {
                    *senior_gk_count.entry(club).or_insert(0) += 1;
                }
                if club == user {
                    reserve_promoted_user.push(p.person.full_name());
                }
            } else {
                p.club_id = None;
                p.contract = None;
                p.squad = SquadRole::Senior;
                youth_released.push(p.id);
            }
        }
    }
    for pid in youth_released {
        market::clear_resale_clauses(career, pid);
    }
    if !graduates_user.is_empty() || !u21_grads_user.is_empty() {
        let from = super::academy::head(world, career, user).map(|s| s.person.full_name()).unwrap_or_else(|| "Youth coach".into());
        let mut parts = Vec::new();
        if !graduates_user.is_empty() {
            parts.push(format!("Promoted to the first team at nineteen: {}.", graduates_user.join(", ")));
        }
        if !u21_grads_user.is_empty() {
            parts.push(format!("Moved up to U21 / Reserves at nineteen: {}.", u21_grads_user.join(", ")));
        }
        career.message(&from, "Academy graduates", parts.join(" "));
    }
    if !not_kept_user.is_empty() {
        let from = super::academy::head(world, career, user).map(|s| s.person.full_name()).unwrap_or_else(|| "Youth coach".into());
        career.message(
            &from,
            "Academy leavers to decide on",
            format!(
                "These nineteen-year-olds are not at the level we would normally offer a deal to: {}. They have moved up on the contracts they have. Release them from the squad screen if you do not want to keep them, or give them a chance or a loan.",
                not_kept_user.join(", ")
            ),
        );
    }
    if !reserve_promoted_user.is_empty() {
        career.message(
            "U21 Coach",
            "U21 / Reserves graduates",
            format!("Aged out of U21s and moved to the senior squad (review for first team, loan, or transfer): {}.", reserve_promoted_user.join(", ")),
        );
    }
    // An intake day that never ran this season (older saves) runs now.
    super::academy::catch_up(world, career, pack);
    // (club, tier, nation, plays in a background league)
    let clubs: Vec<(Id, u8, String, bool)> =
        world.clubs.iter().map(|c| (c.id, c.tier, c.nation.clone(), !world.competition(c.competition_id).map(|l| l.playable).unwrap_or(false))).collect();
    let factory = PlayerFactory::new(pack, today);
    let mut next_id = world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let first_new = next_id;

    // Squad top-ups from free agents, or new signings when nobody fits.
    // Pre-index senior positional counts and free agents by position & ability
    // once in O(P log F) so every club's top-up is O(log F) instead of scanning
    // all 68k players per signing.
    let mut user_signed = Vec::new();
    // Retirements and graduates have changed the wage bills since.
    let mut bill: BTreeMap<Id, i64> = market::all_weekly_wages(world).into_iter().map(|(c, (p, s))| (c, p + s)).collect();
    let mut senior_counts: std::collections::HashMap<Id, [usize; 10]> = std::collections::HashMap::with_capacity(clubs.len());
    let mut senior_totals: std::collections::HashMap<Id, usize> = std::collections::HashMap::with_capacity(clubs.len());
    let mut free_by_pos: [Vec<(u8, Id, usize)>; 10] = Default::default();
    for (idx, p) in world.players.iter().enumerate() {
        if p.squad != SquadRole::Senior {
            continue;
        }
        let pi = pos_index(p.position);
        if let Some(cid) = p.club_id {
            senior_counts.entry(cid).or_insert([0; 10])[pi] += 1;
            *senior_totals.entry(cid).or_insert(0) += 1;
        } else {
            free_by_pos[pi].push((p.ability, p.id, idx));
        }
    }
    for bucket in &mut free_by_pos {
        bucket.sort_unstable_by_key(|&(ab, id, _)| (ab, id));
    }
    let club_solvent: std::collections::HashMap<Id, bool> = world.clubs.iter().map(|c| (c.id, c.finances.balance >= 0)).collect();
    let club_level: std::collections::HashMap<Id, f64> = world
        .clubs
        .iter()
        .map(|c| (c.id, PlayerFactory::tier_ability(c.tier) + f64::from(world.league_strength(c.id))))
        .collect();
    for (club, tier, nation, _) in &clubs {
        let (club, tier) = (*club, *tier);
        let mut counts = senior_counts.remove(&club).unwrap_or([0; 10]);
        let mut total = senior_totals.remove(&club).unwrap_or(0);
        let solvent = club_solvent.get(&club).copied().unwrap_or(false);
        let level = club_level.get(&club).copied().unwrap_or_else(|| PlayerFactory::tier_ability(tier));
        let limit = budget.get(&club).copied().unwrap_or(0);
        let min_seniors = MIN_SENIORS();
        let min_keepers = MIN_KEEPERS();
        let ai_target = AI_SQUAD()[tier_index(tier)];
        let cheap_wage = going_wage(club, tier, (level - 3.0).clamp(1.0, 99.0) as u8);
        let lo_ab = (level - 10.0).ceil().clamp(0.0, 99.0) as u8;
        let hi_ab = (level + 4.0).floor().clamp(0.0, 99.0) as u8;
        loop {
            let keepers = counts[pos_index(Position::GK)];
            // AI clubs rebuild to a working squad while the wage budget
            // allows; nobody drops below the minimum.
            let now = bill.get(&club).copied().unwrap_or(0);
            let affordable = now + cheap_wage <= limit;
            let target = if club == user || !solvent || !affordable { min_seniors } else { ai_target };
            if total >= target && keepers >= min_keepers {
                break;
            }
            let need_pos = if keepers < min_keepers { Position::GK } else { thinnest_from_counts(&counts) };
            let pi = pos_index(need_pos);
            // Squad fillers are ordinary players for the level, not the
            // best man on the market, or every division creeps upwards. An
            // AI club that cannot afford that signs the cheapest it can use.
            let cheap = club != user && !affordable;
            let base = if cheap { level - 9.0 } else { level - 3.0 };
            let want = base + rng.normal(0.0, if cheap { 1.0 } else { 3.0 });
            let bucket = &mut free_by_pos[pi];
            let start = bucket.partition_point(|&(ab, _, _)| ab < lo_ab);
            let end = bucket.partition_point(|&(ab, _, _)| ab <= hi_ab);
            let mut best: Option<(usize, i64, usize)> = None;
            for (bi, &(ab, pid, p_idx)) in bucket[start..end].iter().enumerate() {
                if released.contains(&(pid, club)) {
                    continue;
                }
                let dist = ((f64::from(ab) - want).abs() * 10.0) as i64;
                if best.is_none_or(|(_, bd, _)| dist < bd) {
                    best = Some((start + bi, dist, p_idx));
                }
            }
            let was_free = best.is_some();
            let p_idx = match best {
                Some((bi, _, p_idx)) => {
                    bucket.remove(bi);
                    p_idx
                }
                None => {
                    let age = rng.range_u32(21, 30);
                    let target_ab = base + rng.normal(0.0, if cheap { 1.5 } else { 4.0 });
                    let p = factory.player_in(nation, &mut rng, next_id, tier, need_pos, target_ab, age, None, false);
                    career.players.insert(p.id, PlayerState::default());
                    world.players.push(p);
                    next_id += 1;
                    world.players.len() - 1
                }
            };
            let p = &mut world.players[p_idx];
            p.club_id = Some(club);
            let years = if p.person.birth_date.age_on(today) < 29 { 2 } else { 1 };
            let w = going_wage(club, tier, p.ability);
            *bill.entry(club).or_insert(0) += w;
            p.contract = Some(crate::model::Contract {
                wage_weekly: w,
                expires: crate::date::Date::new(today.year + years, 6, 30),
                squad_number: None,
                release_clause: None,
                terms: Default::default(),
            });
            counts[pos_index(p.position)] += 1;
            total += 1;
            if club == user {
                user_signed.push(format!("{} ({})", p.person.full_name(), pos_label(p.position)));
            }
            if was_free {
                let id = p.id;
                market::record_free_signing(world, career, id, club);
            }
        }
    }
    if !user_signed.is_empty() {
        career.message("Club secretary", "Squad filled", format!("To meet the minimum squad size the club signed free agents: {}.", user_signed.join(", ")));
    }
    // Keep a pool of free agents for next summer.
    // Every third new free agent comes from a nation abroad, when the
    // world has any.
    let abroad: Vec<&str> = world
        .league_nations()
        .into_iter()
        .skip(1)
        .filter_map(|n| pack.abroad.iter().find(|p| p.info.nation_code == n))
        .map(|p| p.info.nation_code.as_str())
        .collect();
    let free = world.players.iter().filter(|p| p.club_id.is_none()).count();
    for i in free..MIN_FREE_AGENTS() {
        let pos = random_position(&mut rng);
        let age = rng.range_u32(19, 31);
        let tier = [2u8, 3, 3, 4, 4, 4, 5][i % 7];
        let target = PlayerFactory::tier_ability(tier) - 2.0 + rng.normal(0.0, 5.0);
        let nation = if !abroad.is_empty() && i % 3 == 0 { abroad[(i / 3) % abroad.len()] } else { "" };
        let p = factory.player_in(nation, &mut rng, next_id, tier, pos, target, age, None, false);
        career.players.insert(p.id, PlayerState::default());
        world.players.push(p);
        next_id += 1;
    }
    for p in career.players.values_mut() {
        p.condition = 1.0;
    }
    let mut user_rollover_delta = 0.0f32;
    for (id, cs) in career.clubs.iter_mut() {
        let before = cs.board_confidence;
        let next = (before * 0.7 + 60.0 * 0.3).clamp(0.0, 100.0);
        cs.board_confidence = next;
        if *id == career.club_id {
            user_rollover_delta = next - before;
        }
    }
    if career.seat.at_club() {
        super::board::log_confidence(career, user_rollover_delta, "New season reset (70/30 carryover)");
    }

    // New signings at clubs of nations without a nation pack get names
    // from the nation's own pool (real-data worlds only).
    crate::tidy::localise_new_people(world, first_new, Id::MAX);
    market::trim_squads(world, career);
    super::start_season(world, career, year + 1, shields, entries);
    let summary = if notes.is_empty() {
        format!("The {}–{} season is over. You finished {}.", year, (year + 1) % 100, ordinal(user_position))
    } else {
        format!("The {}–{} season is over. You finished {}. {}", year, (year + 1) % 100, ordinal(user_position), notes.join(" "))
    };
    career.message("Board", "Season review", summary);
}

fn random_position(rng: &mut Rng) -> Position {
    use Position::*;
    let all = [GK, LB, CB, CB, RB, DM, CM, CM, LW, AM, RW, ST, ST];
    *rng.pick(&all)
}

fn pos_label(p: Position) -> &'static str {
    use Position::*;
    match p {
        GK => "GK",
        LB => "LB",
        CB => "CB",
        RB => "RB",
        DM => "DM",
        CM => "CM",
        LW => "LW",
        AM => "AM",
        RW => "RW",
        ST => "ST",
    }
}

/// Once a month, other clubs that are short of senior players sign free
/// agents who fit their level, their wage budget and the work-permit rules,
/// a couple at a time. Released youngsters and out-of-contract players so
/// find clubs through the season (as real ones do further down the
/// pyramid) instead of piling up until the summer.
pub(super) fn monthly_free_agents(world: &mut World, career: &mut Career) {
    let today = career.date;
    let user = career.club_id;
    let me = match career.seat.person {
        Some(super::roles::PersonSeat::Footballer { id }) => Some(id),
        _ => None,
    };
    let wanted: std::collections::HashSet<Id> =
        career.market.deals.iter().filter(|d| d.open()).map(|d| d.player_id).chain(career.market.shortlist.iter().copied()).collect();
    let scales = super::economy::Scales::new(world);
    let wages = market::all_weekly_wages(world);
    let mut counts: std::collections::HashMap<Id, [usize; 10]> = std::collections::HashMap::new();
    let mut totals: std::collections::HashMap<Id, usize> = std::collections::HashMap::new();
    let mut free_by_pos: [Vec<(u8, usize)>; 10] = Default::default();
    for (idx, p) in world.players.iter().enumerate() {
        match p.club_id {
            Some(c) if p.squad == SquadRole::Senior => {
                counts.entry(c).or_insert([0; 10])[pos_index(p.position)] += 1;
                *totals.entry(c).or_insert(0) += 1;
            }
            None if p.contract.is_none() && Some(p.id) != me && !wanted.contains(&p.id) && p.person.birth_date.age_on(today) <= 33 => {
                free_by_pos[pos_index(p.position)].push((p.ability, idx));
            }
            _ => {}
        }
    }
    for b in free_by_pos.iter_mut() {
        b.sort_unstable();
    }
    let clubs: Vec<(Id, u8, String, f64, i64)> = world
        .clubs
        .iter()
        .filter(|c| c.id != user && !world.is_reserve_club(c.id))
        .map(|c| {
            let bill = wages.get(&c.id).map(|(p, s)| p + s).unwrap_or(0);
            (c.id, c.tier, c.nation.clone(), PlayerFactory::tier_ability(c.tier) + f64::from(world.league_strength(c.id)), c.finances.wage_budget_weekly - bill)
        })
        .collect();
    let mut signed: Vec<(Id, Id)> = Vec::new();
    for (club, tier, nation, level, mut room) in clubs {
        let target = AI_SQUAD()[tier_index(tier)];
        let mut c = counts.get(&club).copied().unwrap_or([0; 10]);
        let mut total = totals.get(&club).copied().unwrap_or(0);
        let mut this_month = 0;
        while total < target && this_month < 2 {
            let pos = thinnest_from_counts(&c);
            let bucket = &mut free_by_pos[pos_index(pos)];
            let lo = (level - 10.0).max(0.0) as u8;
            let hi = (level + 3.0).min(99.0) as u8;
            let start = bucket.partition_point(|&(ab, _)| ab < lo);
            let end = bucket.partition_point(|&(ab, _)| ab <= hi);
            // The best one the club can afford and get a permit for.
            let mut pick = None;
            for bi in (start..end).rev() {
                let (ab, idx) = bucket[bi];
                let wage = super::economy::going_wage_with(&scales, &nation, tier, ab);
                if wage > room {
                    continue;
                }
                let p = &world.players[idx];
                if matches!(super::extra::registration::permit(world, career, club, p), super::extra::registration::Permit::Refused(_))
                    || super::extra::registration::registration_fit(world, career, club, p).is_none()
                {
                    continue;
                }
                pick = Some((bi, idx, wage));
                break;
            }
            let Some((bi, idx, wage)) = pick else { break };
            bucket.remove(bi);
            let years = if world.players[idx].person.birth_date.age_on(today) < 29 { 2 } else { 1 };
            let end_year = today.year + years - i32::from(today.month < 7);
            let p = &mut world.players[idx];
            p.club_id = Some(club);
            p.squad = SquadRole::Senior;
            p.contract = Some(crate::model::Contract {
                wage_weekly: wage,
                expires: crate::date::Date::new(end_year, 6, 30),
                squad_number: None,
                release_clause: None,
                terms: Default::default(),
            });
            room -= wage;
            c[pos_index(p.position)] += 1;
            total += 1;
            this_month += 1;
            signed.push((p.id, club));
        }
    }
    if !signed.is_empty() {
        career.extra.registration.ai_synced_day = None;
    }
    for (player, club) in signed {
        career.extra.registration.ai_left_out.remove(&player);
        career.extra.registration.left_out.remove(&player);
        market::note_free_signing(world, career, player, club);
    }
}

fn pos_index(p: Position) -> usize {
    use Position::*;
    match p {
        GK => 0,
        CB => 1,
        LB => 2,
        RB => 3,
        DM => 4,
        CM => 5,
        LW => 6,
        RW => 7,
        AM => 8,
        ST => 9,
    }
}

fn thinnest_from_counts(counts: &[usize; 10]) -> Position {
    use Position::*;
    // Wanted numbers for a balanced squad of 20.
    let wanted = [(GK, 2), (CB, 4), (LB, 1), (RB, 1), (DM, 1), (CM, 4), (LW, 1), (RW, 1), (AM, 1), (ST, 3)];
    wanted
        .iter()
        .map(|&(pos, n)| (pos, counts[pos_index(pos)] as i32 - n))
        .min_by_key(|&(_, gap)| gap)
        .map(|(pos, _)| pos)
        .unwrap_or(CM)
}

/// Credits one youth training season to every contracted/club player whose
/// season age is between 15 and 21 (inclusive). Reaching 3 seasons at a club
/// (counting B-team seasons towards the parent club) earns club-trained status;
/// reaching 3 seasons in a nation earns nation-trained status.
pub fn accrue_homegrown(world: &mut World, season_year: i32) {
    let club_nation: std::collections::HashMap<Id, String> = world.clubs.iter().map(|c| (c.id, c.nation.clone())).collect();
    let bteam_parent: std::collections::HashMap<Id, Id> = world
        .clubs
        .iter()
        .filter(|c| world.is_reserve_club(c.id))
        .filter_map(|c| world.parent_club(c.id).map(|parent| (c.id, parent)))
        .collect();

    for p in &mut world.players {
        let Some(cid) = p.club_id else { continue };
        let age = season_year - p.person.birth_date.year;
        if !(15..=21).contains(&age) {
            continue;
        }
        let train_club = bteam_parent.get(&cid).copied().unwrap_or(cid);
        let club_seasons = p.record.club_training_seasons.entry(train_club).or_default();
        *club_seasons = club_seasons.saturating_add(1);
        if *club_seasons >= 3 && p.record.youth_club.is_none() {
            p.record.youth_club = Some(train_club);
        }
        if let Some(nation) = club_nation.get(&cid).filter(|n| !n.is_empty()) {
            let nation_seasons = p.record.nation_training_seasons.entry(nation.clone()).or_default();
            *nation_seasons = nation_seasons.saturating_add(1);
            if *nation_seasons >= 3 && p.record.trained_in.is_none() {
                p.record.trained_in = Some(nation.clone());
            }
        }
    }
}
