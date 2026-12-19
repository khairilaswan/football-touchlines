//! Squads, youth players and free agents.

use super::people::PersonSpec;
use super::{clamp_u8, round_money, tier_index, Gen};
use crate::date::Date;
use crate::model::*;
use crate::rng::Rng;
use Position::*;

crate::knobs! {
    KNOBS in "worldgen.players", group "world", section "Players";
    /// Target current ability by tier for senior players.
    pub(crate) TIER_ABILITY: [f64; 5] = [66.0, 58.0, 52.0, 47.0, 41.0];
    /// Senior squad size by tier.
    SENIOR_SQUAD: [usize; 5] = [27, 26, 25, 24, 22];
    /// U21 / Reserves squad size by tier (0: no separate reserve squad).
    RESERVE_SQUAD: [usize; 5] = [18, 15, 12, 0, 0];
    /// Youth (U18) squad size by tier (0: no youth squad).
    YOUTH_SQUAD: [usize; 5] = [18, 16, 15, 14, 0];
    /// How likely a generated player is foreign, by tier (1 = normal).
    FOREIGN_MULT: [f64; 5] = [2.0, 1.4, 1.0, 0.8, 0.6];
    /// The same for academy (youth) players: academies take mostly local
    /// boys, so about four in five of a top academy's intake are home
    /// players, not the half that the senior market's mix would give.
    YOUTH_FOREIGN_MULT: [f64; 5] = [0.5, 0.45, 0.4, 0.35, 0.3];
    /// Weekly wage of a player at the tier's target ability, by tier; each point of ability above or below scales it by 1.09.
    WAGE_BASE: [f64; 5] = [22_000.0, 6_500.0, 2_400.0, 1_200.0, 350.0];
    /// Weekly U21 / Reserves wage by tier.
    RESERVE_WAGE: [f64; 5] = [3_500.0, 1_400.0, 650.0, 250.0, 120.0];
    /// Weekly youth-team wage by tier.
    YOUTH_WAGE: [f64; 5] = [1_500.0, 600.0, 300.0, 150.0, 80.0];
    /// Free agents in the home nation at the start.
    FREE_AGENTS: usize = 250;
    /// Free agents from each nation abroad.
    FREE_AGENTS_ABROAD: usize = 40;
}

/// The order squads are filled in; a squad of N takes the first N.
const SQUAD_TEMPLATE: [Position; 28] = [GK, GK, CB, CB, CB, CB, LB, RB, DM, CM, CM, CM, LW, RW, AM, ST, ST, ST, CM, GK, LB, RB, CB, DM, AM, LW, RW, CM];

/// How much a position relies on an attribute: 1 key, 0 neutral, -1 weak,
/// -2 rarely used, -3 goalkeeping skills for outfield players.
pub(crate) fn emphasis(pos: Position, attr: &str) -> i8 {
    let is_gk_attr = Attributes::is_goalkeeping(attr);
    if pos == GK {
        if is_gk_attr || ["concentration", "agility", "jumping", "composure"].contains(&attr) {
            return 1;
        }
        return match attr {
            "passing" | "first_touch" | "corners" | "decisions" => -1,
            "dribbling" | "crossing" | "finishing" | "long_shots" | "heading" | "tackling" | "marking" | "off_ball" => -2,
            _ => 0,
        };
    }
    if is_gk_attr {
        return -3;
    }
    let (key, weak): (&[&str], &[&str]) = match pos {
        CB => (
            &["tackling", "marking", "heading", "strength", "jumping", "positioning", "bravery", "concentration"],
            &["dribbling", "crossing", "finishing", "long_shots", "off_ball"],
        ),
        LB | RB => {
            (&["pace", "acceleration", "stamina", "tackling", "crossing", "marking", "work_rate", "positioning"], &["finishing", "heading", "long_shots"])
        }
        DM => (
            &["tackling", "marking", "positioning", "passing", "stamina", "work_rate", "decisions", "teamwork", "strength"],
            &["finishing", "dribbling", "crossing"],
        ),
        CM => (&["passing", "first_touch", "vision", "decisions", "stamina", "work_rate", "teamwork", "composure"], &["crossing", "heading"]),
        LW | RW => (
            &["pace", "acceleration", "dribbling", "crossing", "agility", "first_touch", "off_ball", "balance"],
            &["tackling", "marking", "heading", "strength"],
        ),
        AM => (
            &["vision", "passing", "first_touch", "dribbling", "composure", "off_ball", "long_shots", "decisions", "agility"],
            &["tackling", "marking", "heading", "strength"],
        ),
        ST => (&["finishing", "off_ball", "composure", "first_touch", "heading", "pace", "acceleration", "strength"], &["tackling", "marking", "crossing"]),
        GK => unreachable!(),
    };
    if key.contains(&attr) {
        1
    } else if weak.contains(&attr) {
        -1
    } else {
        0
    }
}

/// Personality-like attributes that do not count towards ability.
fn is_character(attr: &str) -> bool {
    matches!(attr, "aggression" | "leadership" | "bravery")
}

/// Overall ability from attributes, weighted by position. Reads only the
/// original attributes ([`Attributes::CORE`]), so the attribute expansion did
/// not move anyone's ability; the new match engine will decide the new weights.
pub fn ability_for(pos: Position, attributes: &Attributes) -> u8 {
    let (mut sum, mut weight) = (0.0, 0.0);
    for (name, value) in Attributes::NAMES.iter().zip(attributes.values()).take(Attributes::CORE) {
        if is_character(name) && pos != CB {
            continue;
        }
        let w = match emphasis(pos, name) {
            1 => 3.5,
            0 => 0.75,
            -1 => 0.15,
            _ => 0.0,
        };
        sum += w * f64::from(value);
        weight += w;
    }
    clamp_u8(sum / weight - 5.6, 1, 99)
}

pub(crate) fn attributes_for(rng: &mut Rng, pos: Position, target: f64, age: u32) -> Attributes {
    let mut values = Vec::with_capacity(Attributes::NAMES.len());
    for name in &Attributes::NAMES[..Attributes::CORE] {
        let mut v = match emphasis(pos, name) {
            1 => rng.normal(target + 9.0, 6.0),
            0 => rng.normal(target - 3.0, 7.0),
            -1 => rng.normal(target - 15.0, 7.0),
            -2 => rng.normal(target - 28.0, 6.0),
            _ => rng.uniform(3.0, 18.0),
        };
        if is_character(name) {
            v = rng.normal(50.0, 16.0);
        }
        let physical_peak = matches!(*name, "pace" | "acceleration" | "agility");
        if physical_peak && age > 30 {
            v -= f64::from(age - 30) * 2.0;
        }
        if *name == "strength" && age < 19 {
            v -= f64::from(19 - age) * 4.0;
        }
        if *name == "leadership" && age > 28 {
            v += f64::from(age - 28) * 1.5;
        }
        values.push(clamp_u8(v, 1, 99));
    }
    // The newer attributes are filled afterwards from their own random stream.
    values.resize(Attributes::NAMES.len(), 0);
    Attributes::from_values(&values)
}

fn other_positions(rng: &mut Rng, pos: Position) -> Vec<Position> {
    let options: &[Position] = match pos {
        GK => &[],
        LB => &[CB, LW],
        CB => &[DM, LB, RB],
        RB => &[CB, RW],
        DM => &[CB, CM],
        CM => &[DM, AM],
        LW => &[AM, LB, RW],
        AM => &[CM, LW, RW, ST],
        RW => &[AM, RB, LW],
        ST => &[AM, LW, RW],
    };
    if options.is_empty() || !rng.chance(0.4) {
        return Vec::new();
    }
    let first = *rng.pick(options);
    if options.len() > 1 && rng.chance(0.25) {
        let second = *rng.pick(options);
        if second != first {
            return vec![first, second];
        }
    }
    vec![first]
}

fn foot(rng: &mut Rng, pos: Position) -> Foot {
    let w = match pos {
        LB | LW => [0.25, 0.70, 0.05],
        RB | RW => [0.85, 0.10, 0.05],
        _ => [0.75, 0.20, 0.05],
    };
    [Foot::Right, Foot::Left, Foot::Both][rng.weighted_index(&w)]
}

fn height_mean(pos: Position) -> f64 {
    match pos {
        GK => 188.0,
        CB => 186.0,
        ST => 182.0,
        LW | RW | AM => 176.0,
        _ => 179.0,
    }
}

/// Applies diminishing returns to high potential rolls so 85+ potential is
/// scarce and 90+ potential remains genuinely generational across a 62-nation world.
pub(crate) fn compress_potential(ability: u8, raw: f64) -> u8 {
    let tapered = if raw <= 78.0 {
        raw
    } else if raw <= 88.0 {
        78.0 + (raw - 78.0) * 0.50
    } else {
        83.0 + (raw - 88.0) * 0.25
    };
    clamp_u8(tapered, ability, 96)
}

fn potential(rng: &mut Rng, ability: u8, age: u32) -> u8 {
    let a = f64::from(ability);
    let gain = if age <= 21 {
        rng.normal(7.0 + f64::from(21 - age) * 1.15, 5.2).max(0.0)
    } else if age <= 27 {
        rng.normal(2.5, 2.5).max(0.0)
    } else {
        0.0
    };
    compress_potential(ability, a + gain)
}

fn hidden(rng: &mut Rng, ability: u8, age: u32) -> HiddenTraits {
    let trait_ = |rng: &mut Rng, mean: f64| clamp_u8(rng.normal(mean, 18.0), 1, 100);
    let curve = [
        DevelopmentCurve::EarlyBloomer,
        DevelopmentCurve::Standard,
        DevelopmentCurve::LateBloomer,
        DevelopmentCurve::Longevity,
    ][rng.weighted_index(&[0.18, 0.52, 0.18, 0.12])];
    HiddenTraits {
        potential: potential(rng, ability, age),
        consistency: trait_(rng, 55.0),
        injury_proneness: trait_(rng, 35.0),
        development_curve: curve,
        personality: Personality {
            professionalism: trait_(rng, 55.0),
            ambition: trait_(rng, 55.0),
            temperament: trait_(rng, 55.0),
            loyalty: trait_(rng, 50.0),
            ..Personality::default()
        },
        ..HiddenTraits::default()
    }
}

/// Market value in pounds from ability, potential and age.
/// A typical weekly wage for a senior player of this ability in a tier.
pub fn wage_for(tier: u8, ability: u8) -> i64 {
    let t = tier_index(tier);
    let w = WAGE_BASE()[t] * 1.09f64.powf(f64::from(ability) - TIER_ABILITY()[t]);
    ((w / 50.0).round() as i64 * 50).max(50)
}

pub(crate) mod value {
    crate::knobs! {
        KNOBS in "value", group "transfers", section "Player value";
        /// Value of a player of ability VALUE_AT_ABILITY at the default economy scale, in pounds.
        pub BASE: f64 = 55_000.0;
        pub VALUE_AT_ABILITY: f64 = 40.0;
        /// Value grows by this factor for each point of ability.
        pub PER_POINT: f64 = 1.16;
        /// Youngsters (21 and under) and prime-age players (22 to 28): value x (1 + potential headroom / this), capped.
        pub HEADROOM_YOUNG: f64 = 20.0;
        pub HEADROOM_YOUNG_CAP: f64 = 0.45;
        pub HEADROOM_PRIME: f64 = 28.0;
        pub HEADROOM_PRIME_CAP: f64 = 0.25;
        /// Value multiplier at 30 (veteran reference) and at 34 (late-career reference).
        pub VETERAN: f64 = 0.76;
        pub OLD: f64 = 0.23;
    }
}

/// Scales player valuations with the world's money (Tier 1 wage and TV scale).
/// Equals 1.0 under the default economy; if league revenues and wages are raised
/// later, valuations follow automatically.
pub fn economy_scale() -> f64 {
    let wage_ratio = WAGE_BASE()[0] / 22_000.0;
    let tv_ratio = crate::career::TV_WEEKLY()[0] as f64 / 380_000.0;
    ((wage_ratio + tv_ratio) * 0.5).clamp(0.1, 20.0)
}

pub fn market_value(ability: u8, potential: u8, age: u32) -> i64 {
    let base = value::BASE() * economy_scale() * value::PER_POINT().powf(f64::from(ability) - value::VALUE_AT_ABILITY());
    let headroom = f64::from(potential.saturating_sub(ability));
    let vet = value::VETERAN();
    let old = value::OLD();
    let age_factor = match age {
        0..=21 => 1.0 + (headroom / value::HEADROOM_YOUNG()).min(value::HEADROOM_YOUNG_CAP()),
        22..=28 => 1.0 + (headroom / value::HEADROOM_PRIME()).min(value::HEADROOM_PRIME_CAP()),
        29 => (1.0 + vet) * 0.5,
        30 => vet,
        31 => vet * 0.82,
        32 => (vet * 0.82 + old) * 0.52,
        33 => old * 1.42,
        34 => old,
        35 => old * 0.70,
        _ => (old * 0.48).max(0.08),
    };
    round_money(base * age_factor)
}

/// Position market premium: attackers command higher transfer fees than goalkeepers.
pub fn position_value_mult(pos: Position) -> f64 {
    match pos {
        Position::ST => 1.20,
        Position::LW | Position::RW | Position::AM => 1.15,
        Position::CM | Position::DM | Position::CB => 1.00,
        Position::LB | Position::RB => 0.92,
        Position::GK => 0.72,
    }
}

/// Contract-length factor for market value: expiring deals cut resale value,
/// long deals preserve it.
pub fn contract_value_mult(p: &Player, today: Date) -> f64 {
    let Some(c) = &p.contract else {
        return 0.60;
    };
    let months = (today.days_until(c.expires) / 30).max(0);
    match months {
        ..=6 => 0.50,
        7..=12 => 0.72,
        13..=24 => 0.92,
        25..=36 => 1.00,
        _ => 1.06,
    }
}

/// Realistic market value on a specific date, incorporating position, player
/// reputation, club reputation, international caps, youth status and contract
/// years remaining.
pub fn market_value_on(p: &Player, today: Date, club_rep: Option<u8>) -> i64 {
    let age = p.person.birth_date.age_on(today);
    let base = market_value(p.ability, p.hidden.potential, age) as f64;
    let pos_mult = position_value_mult(p.position);
    let p_rep = p.reputation.current.max(p.reputation.world);
    let player_mult = if p_rep > 0 { 0.85 + 0.55 * (f64::from(p_rep) / 100.0) } else { 1.0 };
    let club_mult = club_rep.map(|r| 0.80 + 0.60 * (f64::from(r) / 100.0)).unwrap_or(0.85);
    let mut rep_mult = (player_mult * club_mult).clamp(0.65, 1.85);
    // Late-career players do not keep peak reputation premiums.
    if age >= 32 && rep_mult > 1.0 {
        rep_mult = 1.0 + (rep_mult - 1.0) * 0.5;
    }
    let caps_mult = 1.0 + (f64::from(p.caps.min(50)) / 50.0) * 0.12;
    let youth_mult = match p.squad {
        SquadRole::Youth => {
            if p.hidden.potential >= 75 {
                0.90
            } else {
                0.75
            }
        }
        SquadRole::Reserve => 0.75,
        SquadRole::Senior => 1.0,
    };
    let contract_mult = contract_value_mult(p, today);
    round_money(base * pos_mult * rep_mult * caps_mult * youth_mult * contract_mult)
}

/// Realistic market value incorporating position, player reputation, club reputation,
/// international caps, youth status and (when a contract is present) remaining term.
pub fn market_value_with_rep(p: &Player, age: u32, club_rep: Option<u8>) -> i64 {
    let approx_today = Date::new(p.person.birth_date.year + age as i32, p.person.birth_date.month, p.person.birth_date.day.min(28));
    market_value_on(p, approx_today, club_rep)
}

/// Convenience wrapper looking up the player's owning club reputation from `world`.
pub fn market_value_for(world: &World, p: &Player, age: u32) -> i64 {
    let club_rep = p.club_id.and_then(|id| world.club(id)).map(|c| c.reputation);
    market_value_with_rep(p, age, club_rep)
}

pub(crate) struct PlayerSpec {
    pub tier: usize,
    pub position: Position,
    pub target: f64,
    pub age: u32,
    pub club_id: Option<Id>,
    pub squad: SquadRole,
    pub number: Option<u8>,
}

pub(crate) fn make_player(g: &Gen, rng: &mut Rng, id: Id, spec: PlayerSpec) -> Player {
    let mult = if spec.squad == SquadRole::Youth { YOUTH_FOREIGN_MULT()[spec.tier] } else { FOREIGN_MULT()[spec.tier] };
    let drawn = g.draw_person(rng, &PersonSpec { foreign_mult: mult, age: spec.age });
    // A young senior is still short of the player he will become: start him
    // below the level so that his growth carries him to it, not past it.
    let unripe = match (spec.squad, spec.age) {
        (SquadRole::Youth | SquadRole::Reserve, _) => 0.0,
        (_, 0..=18) => 9.0,
        (_, 19) => 8.0,
        (_, 20) => 6.5,
        (_, 21) => 4.5,
        (_, 22..=23) => 1.5,
        _ => 0.0,
    };
    let attributes = attributes_for(rng, spec.position, spec.target - unripe, spec.age);
    let ability = ability_for(spec.position, &attributes);
    let hidden = hidden(rng, ability, spec.age);
    let appearance = g.appearance(rng, &drawn.culture, spec.age, height_mean(spec.position));
    let contract = spec.club_id.map(|_| {
        let t = spec.tier;
        let wage = match spec.squad {
            SquadRole::Senior => WAGE_BASE()[t] * 1.09f64.powf(f64::from(ability) - TIER_ABILITY()[t]) * rng.uniform(0.8, 1.25),
            SquadRole::Reserve => RESERVE_WAGE()[t] * rng.uniform(0.75, 1.35),
            SquadRole::Youth => YOUTH_WAGE()[t] * rng.uniform(0.7, 1.3),
        };
        let years = match spec.age {
            0..=20 => rng.range_i64(2, 4),
            21..=29 => rng.range_i64(1, 4),
            _ => rng.range_i64(1, 2),
        } as i32;
        Contract {
            wage_weekly: ((wage / 50.0).round() as i64 * 50).max(50),
            expires: Date::new(g.start.year + years - 1 + i32::from(g.start.month > 6), 6, 30),
            squad_number: spec.number,
            release_clause: None,
            terms: Default::default(),
        }
    });
    let mut value = market_value(ability, hidden.potential, spec.age);
    if spec.squad == SquadRole::Youth {
        value /= 2;
    } else if spec.squad == SquadRole::Reserve {
        value = (value * 3) / 4;
    }
    let mut player = Player {
        id,
        person: drawn.person,
        club_id: spec.club_id,
        squad: spec.squad,
        position: spec.position,
        other_positions: other_positions(rng, spec.position),
        foot: foot(rng, spec.position),
        ability,
        attributes,
        hidden,
        appearance,
        contract,
        agent_id: None,
        value,
        loan: None,
        left_foot: 0,
        right_foot: 0,
        familiarity: Default::default(),
        traits: Vec::new(),
        reputation: Reputation::default(),
        caps: 0,
        languages: Vec::new(),
        record: Default::default(),
    };
    // A separate stream, so the draws above are the same as before the expansion.
    let works_in = spec.club_id.map(|_| g.pack.info.nation_code.clone());
    crate::attrs::fill_new_player(&mut player, &rng.fork("attrs"), spec.tier as u8 + 1, works_in.as_deref(), spec.age);
    let tier_rep = [78u8, 62, 50, 40, 28][spec.tier.min(4)];
    player.value = market_value_on(&player, g.start, spec.club_id.map(|_| tier_rep));
    // Seed flat release clauses according to the nation's contract habit
    // (mandatory in Spain, common in Portugal, rare in England).
    if player.squad == SquadRole::Senior {
        if let Some(c) = player.contract.as_mut() {
            let habit = g.pack.info.release_clause_habit();
            let mut crng = rng.fork("release-clause");
            let mut share = habit.share;
            if !habit.mandatory && share > 0.0 {
                if player.hidden.personality.ambition >= 70 {
                    share *= 1.6;
                }
                if spec.age >= 31 {
                    share *= 0.4;
                }
                share = share.clamp(0.0, 0.95);
            }
            if habit.mandatory || (share > 0.0 && crng.chance(share)) {
                let (lo, hi) = habit.mult_bounds();
                let mult = crng.uniform(lo, hi);
                let floor = if spec.tier == 0 { 500_000.0 } else { 100_000.0 };
                c.release_clause = Some(round_money((player.value as f64 * mult).max(floor)));
            }
        }
    }
    // Visual DNA comes from the face seed alone, so no draws change.
    crate::database::fill_dna(&mut player.appearance, spec.age, true);
    player
}

/// How much better than its league's level a club's squad is, from its
/// reputation against the tier's usual reputation (the league's own
/// reputation shift taken off first).
fn club_strength(reputation: u8, t: usize, league: i8) -> f64 {
    (f64::from(reputation) - [78.0, 62.0, 50.0, 40.0, 28.0][t] - super::clubs::strength_reputation(league)) * 0.25
}

/// Background leagues carry no youth or reserve squads.
fn youth_size(world: &World, club: &Club) -> usize {
    let playable = world.competition(club.competition_id).map(|c| c.playable).unwrap_or(true);
    if playable {
        YOUTH_SQUAD()[tier_index(club.tier)]
    } else {
        0
    }
}

fn reserve_size(world: &World, club: &Club) -> usize {
    let playable = world.competition(club.competition_id).map(|c| c.playable).unwrap_or(true);
    if !playable {
        return 0;
    }
    let base = RESERVE_SQUAD()[tier_index(club.tier)];
    if base == 0 {
        return 0;
    }
    let rep_adj: i32 = if club.reputation >= 80 {
        3
    } else if club.reputation >= 68 {
        1
    } else if club.reputation < 52 {
        -3
    } else {
        0
    };
    (base as i32 + rep_adj).clamp(10, 22) as usize
}

/// One-time migration for saves created before U21 / Reserve squads existed:
/// if no club in the world has any `SquadRole::Reserve` players, populate them for playable clubs.
pub fn backfill_reserves(world: &mut World, pack: &crate::pack::Pack) -> usize {
    if world.players.iter().any(|p| p.squad == SquadRole::Reserve) {
        return 0;
    }
    let today = world.meta.current_date.unwrap_or(world.meta.start_date);
    let factory = super::PlayerFactory::new(pack, today);
    let mut next_id = world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let mut rng = Rng::new(world.meta.seed ^ crate::rng::hash_str("backfill-reserves-v1"));
    let clubs: Vec<(Id, u8, u8, String, usize, i8)> = world
        .clubs
        .iter()
        .map(|c| (c.id, c.tier, c.reputation, c.nation.clone(), reserve_size(world, c), world.league_strength(c.id)))
        .filter(|c| c.4 > 0)
        .collect();
    let mut added = 0usize;
    for (club_id, tier, reputation, nation, count, league) in clubs {
        let t = tier_index(tier);
        let cs = club_strength(reputation, t, league);
        let level = TIER_ABILITY()[t] + f64::from(league);
        for &position in SQUAD_TEMPLATE.iter().take(count) {
            let age = rng.range_u32(18, 21);
            let target = rng.normal(level + cs * 0.5 - 10.0 - f64::from(21 - age) * 1.5, 5.5);
            let mut p = factory.player_in(&nation, &mut rng, next_id, tier, position, target, age, Some(club_id), false);
            p.squad = SquadRole::Reserve;
            if let Some(c) = p.contract.as_mut() {
                let wage = RESERVE_WAGE()[t] * rng.uniform(0.75, 1.35);
                c.wage_weekly = ((wage / 50.0).round() as i64 * 50).max(50);
                c.squad_number = None;
            }
            p.value = (p.value * 3) / 4;
            world.players.push(p);
            next_id += 1;
            added += 1;
        }
    }
    let first = world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1 - added as Id;
    crate::career::economy::localise_new_contracts(world, first, Id::MAX);
    added
}

pub(super) fn generate_players(g: &mut Gen, world: &mut World) {
    let root = g.root.fork("players");
    let clubs: Vec<(Id, u8, u8, String, usize, usize, i8)> = world
        .clubs
        .iter()
        .map(|c| (c.id, c.tier, c.reputation, c.nation.clone(), reserve_size(world, c), youth_size(world, c), world.league_strength(c.id)))
        .collect();
    for (club_id, tier, reputation, nation, reserves, youth, league) in clubs {
        g.use_nation(&nation);
        let t = tier_index(tier);
        let mut rng = root.fork(&format!("club-{club_id}"));
        // Stronger reputations within a tier get slightly better squads.
        let club_strength = club_strength(reputation, t, league);
        let level = TIER_ABILITY()[t] + f64::from(league);
        for (i, &position) in SQUAD_TEMPLATE.iter().take(SENIOR_SQUAD()[t]).enumerate() {
            let age = rng.normal(25.5, 4.2).round().clamp(17.0, 37.0) as u32;
            let target = rng.normal(level + club_strength, 6.0);
            let id = world.players.len() as Id + 1;
            let spec = PlayerSpec { tier: t, position, target, age, club_id: Some(club_id), squad: SquadRole::Senior, number: Some(i as u8 + 1) };
            world.players.push(make_player(g, &mut rng, id, spec));
        }
        for &position in SQUAD_TEMPLATE.iter().take(youth) {
            let age = rng.range_u32(15, 18);
            let target = rng.normal(level - 16.0 - f64::from(18 - age) * 2.0, 6.0);
            let id = world.players.len() as Id + 1;
            let spec = PlayerSpec { tier: t, position, target, age, club_id: Some(club_id), squad: SquadRole::Youth, number: None };
            world.players.push(make_player(g, &mut rng, id, spec));
        }
        for &position in SQUAD_TEMPLATE.iter().take(reserves) {
            let age = rng.range_u32(18, 21);
            let target = rng.normal(level + club_strength * 0.5 - 10.0 - f64::from(21 - age) * 1.5, 5.5);
            let id = world.players.len() as Id + 1;
            let spec = PlayerSpec { tier: t, position, target, age, club_id: Some(club_id), squad: SquadRole::Reserve, number: None };
            world.players.push(make_player(g, &mut rng, id, spec));
        }
    }

    let home = g.home;
    for np in home.nations() {
        g.use_nation(&np.info.nation_code);
        let (mut rng, count) = if std::ptr::eq(np, home) {
            (root.fork("free-agents"), FREE_AGENTS())
        } else {
            (root.fork(&format!("free-agents-{}", np.info.key)), FREE_AGENTS_ABROAD())
        };
        for i in 0..count {
            let position = SQUAD_TEMPLATE[i % SQUAD_TEMPLATE.len()];
            let age = rng.normal(28.0, 5.0).round().clamp(18.0, 37.0) as u32;
            let target = rng.normal(45.0, 6.0);
            let id = world.players.len() as Id + 1;
            let spec = PlayerSpec { tier: 3, position, target, age, club_id: None, squad: SquadRole::Senior, number: None };
            world.players.push(make_player(g, &mut rng, id, spec));
        }
    }
    g.use_nation("");
}

/// A fresh squad for one club (editor generators). Ids follow the highest in use.
pub(super) fn club_squad(g: &Gen, world: &mut World, rng: &mut Rng, club_id: Id) {
    let Some(club) = world.club(club_id) else { return };
    let t = tier_index(club.tier);
    let reserves = reserve_size(world, club);
    let youth = youth_size(world, club);
    let league = world.league_strength(club_id);
    let club_strength = club_strength(club.reputation, t, league);
    let level = TIER_ABILITY()[t] + f64::from(league);
    let mut next = world.players.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    for (i, &position) in SQUAD_TEMPLATE.iter().take(SENIOR_SQUAD()[t]).enumerate() {
        let age = rng.normal(25.5, 4.2).round().clamp(17.0, 37.0) as u32;
        let target = rng.normal(level + club_strength, 6.0);
        let spec = PlayerSpec { tier: t, position, target, age, club_id: Some(club_id), squad: SquadRole::Senior, number: Some(i as u8 + 1) };
        world.players.push(make_player(g, rng, next, spec));
        next += 1;
    }
    for &position in SQUAD_TEMPLATE.iter().take(youth) {
        let age = rng.range_u32(15, 18);
        let target = rng.normal(level - 16.0 - f64::from(18 - age) * 2.0, 6.0);
        let spec = PlayerSpec { tier: t, position, target, age, club_id: Some(club_id), squad: SquadRole::Youth, number: None };
        world.players.push(make_player(g, rng, next, spec));
        next += 1;
    }
    for &position in SQUAD_TEMPLATE.iter().take(reserves) {
        let age = rng.range_u32(18, 21);
        let target = rng.normal(level + club_strength * 0.5 - 10.0 - f64::from(21 - age) * 1.5, 5.5);
        let spec = PlayerSpec { tier: t, position, target, age, club_id: Some(club_id), squad: SquadRole::Reserve, number: None };
        world.players.push(make_player(g, rng, next, spec));
        next += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ability_tracks_target() {
        let mut rng = Rng::new(3);
        for pos in Position::ALL {
            let total: u32 = (0..200).map(|_| u32::from(ability_for(pos, &attributes_for(&mut rng, pos, 60.0, 25)))).sum();
            let mean = f64::from(total) / 200.0;
            assert!((55.0..=66.0).contains(&mean), "{pos:?} mean ability {mean}");
        }
    }

    #[test]
    fn value_rises_with_ability_and_falls_with_age() {
        assert!(market_value(70, 70, 25) > market_value(60, 60, 25));
        assert!(market_value(65, 65, 33) < market_value(65, 65, 26));
        assert!(market_value(55, 75, 19) > market_value(55, 55, 19));
    }

    #[test]
    fn potential_compression_tapers_elite_tail() {
        assert_eq!(compress_potential(60, 74.0), 74);
        assert!(compress_potential(60, 92.0) < 90);
        assert!(compress_potential(60, 110.0) <= 96);
        assert_eq!(compress_potential(88, 82.0), 88);
    }
}
