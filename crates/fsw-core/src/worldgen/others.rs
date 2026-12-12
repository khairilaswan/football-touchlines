//! Staff, referees, agents, media and journalists.

use super::people::PersonSpec;
use super::{clamp_u8, tier_index, Gen};
use crate::date::Date;
use crate::model::*;
use crate::rng::Rng;

crate::knobs! {
    KNOBS in "worldgen.people", group "world", section "Staff, agents and referees";
    STAFF_QUALITY: [f64; 5] = [70.0, 60.0, 52.0, 45.0, 38.0];
    MANAGER_WAGE: [f64; 5] = [40_000.0, 9_000.0, 3_500.0, 1_800.0, 500.0];
    REFEREES_PER_TIER: [usize; 5] = [15, 15, 15, 15, 20];
    AGENCIES: usize = 14;
    AGENTS: usize = 60;
    /// Each nation abroad: referees for its two divisions, agencies, agents,
    /// and unattached staff (see `FREE_AGENTS`).
    REFEREES_ABROAD: [usize; 2] = [14, 14];
    /// Each nation abroad: referees for its two divisions, agencies, agents,
    /// and unattached staff (see `FREE_AGENTS`).
    AGENCIES_ABROAD: usize = 3;
    /// Each nation abroad: referees for its two divisions, agencies, agents,
    /// and unattached staff (see `FREE_AGENTS`).
    AGENTS_ABROAD: usize = 12;
    /// Each nation abroad: referees for its two divisions, agencies, agents,
    /// and unattached staff (see `FREE_AGENTS`).
    AGENT_CHANCE: [f64; 5] = [1.0, 0.95, 0.8, 0.6, 0.3];
}

pub(super) fn staff_counts(t: usize) -> Vec<(StaffRole, usize)> {
    use StaffRole::*;
    let league = t < 4;
    vec![
        (Manager, 1),
        (AssistantManager, 1),
        (Coach, [4, 3, 2, 2, 1][t]),
        (GoalkeepingCoach, 1),
        (FitnessCoach, usize::from(t < 3)),
        (Physio, [2, 2, 1, 1, 1][t]),
        (Scout, [4, 3, 2, 1, 0][t]),
        (Analyst, usize::from(t < 2)),
        (YouthCoach, usize::from(league)),
    ]
}

/// Specialist jobs and the club reputation (stature) at which half the
/// clubs fill them, with the reputation for a second post where a club can
/// have two. Small clubs leave most of them empty; the biggest fill nearly all.
const SPECIALISTS: [(StaffRole, f64, Option<f64>); 11] = [
    (StaffRole::ChiefScout, 50.0, None),
    (StaffRole::SportsScientist, 53.0, Some(76.0)),
    (StaffRole::HeadPhysio, 55.0, None),
    (StaffRole::HeadOfYouthDevelopment, 57.0, None),
    (StaffRole::DirectorOfFootball, 60.0, None),
    (StaffRole::HeadPerformanceAnalyst, 62.0, None),
    (StaffRole::RecruitmentAnalyst, 64.0, Some(80.0)),
    (StaffRole::LoanManager, 66.0, None),
    (StaffRole::SetPieceCoach, 68.0, None),
    (StaffRole::HeadOfSportsScience, 71.0, None),
    (StaffRole::TechnicalDirector, 74.0, None),
];

/// Unattached staff per job in the home nation, for clubs to hire from,
/// and per nation abroad.
pub const FREE_AGENTS: [(StaffRole, usize, usize); 20] = [
    (StaffRole::Manager, 15, 5),
    (StaffRole::AssistantManager, 8, 2),
    (StaffRole::Coach, 15, 4),
    (StaffRole::GoalkeepingCoach, 6, 1),
    (StaffRole::FitnessCoach, 6, 1),
    (StaffRole::Physio, 8, 2),
    (StaffRole::Scout, 10, 3),
    (StaffRole::Analyst, 6, 1),
    (StaffRole::YouthCoach, 6, 1),
    (StaffRole::DirectorOfFootball, 4, 1),
    (StaffRole::TechnicalDirector, 3, 1),
    (StaffRole::HeadOfYouthDevelopment, 3, 1),
    (StaffRole::LoanManager, 3, 1),
    (StaffRole::ChiefScout, 4, 1),
    (StaffRole::RecruitmentAnalyst, 4, 1),
    (StaffRole::HeadPerformanceAnalyst, 3, 1),
    (StaffRole::SetPieceCoach, 3, 1),
    (StaffRole::SportsScientist, 4, 1),
    (StaffRole::HeadOfSportsScience, 3, 1),
    (StaffRole::HeadPhysio, 4, 1),
];

/// How many of each specialist job a club of this stature fills.
pub(crate) fn specialist_counts(rng: &mut Rng, reputation: u8, academy: bool) -> Vec<(StaffRole, usize)> {
    let rep = f64::from(reputation);
    let likely = |mid: f64| 1.0 / (1.0 + (-(rep - mid) / 4.0).exp());
    SPECIALISTS
        .iter()
        .map(|&(role, mid, second)| {
            // Draw both rolls every time so one club's plan never shifts another's.
            let (a, b) = (rng.uniform(0.0, 1.0), rng.uniform(0.0, 1.0));
            let mut n = usize::from(a < likely(mid));
            if n == 1 && second.is_some_and(|m| b < likely(m)) {
                n += 1;
            }
            if role == StaffRole::HeadOfYouthDevelopment && !academy {
                n = 0;
            }
            (role, n)
        })
        .collect()
}

fn wage_share(role: StaffRole) -> f64 {
    use StaffRole::*;
    match role {
        Manager => 1.0,
        DirectorOfFootball => 0.8,
        TechnicalDirector => 0.6,
        AssistantManager => 0.4,
        HeadOfYouthDevelopment | ChiefScout | HeadOfSportsScience | HeadPerformanceAnalyst | HeadPhysio => 0.3,
        Coach | Analyst | SetPieceCoach | LoanManager => 0.25,
        _ => 0.2,
    }
}

fn staff_attributes(rng: &mut Rng, role: StaffRole, q: f64) -> StaffAttributes {
    use StaffRole::*;
    let mut a = |boost: bool| clamp_u8(rng.normal(q + if boost { 10.0 } else { -4.0 }, 9.0), 1, 99);
    // Specialists draw on the strengths of the job they grew out of.
    let base = role.base();
    let head = matches!(role, DirectorOfFootball | TechnicalDirector | HeadOfYouthDevelopment | HeadOfSportsScience | HeadPhysio | ChiefScout);
    StaffAttributes {
        coaching: a(matches!(base, AssistantManager | Coach | GoalkeepingCoach | YouthCoach) || role == TechnicalDirector),
        tactical: a(matches!(base, Manager | Coach | Analyst) || role == TechnicalDirector),
        man_management: a(matches!(base, Manager | AssistantManager) || head),
        motivation: a(matches!(base, Manager)),
        judging_ability: a(matches!(base, Scout | Analyst) || role == DirectorOfFootball),
        judging_potential: a(matches!(base, Scout | YouthCoach) || role == DirectorOfFootball),
        medical: a(matches!(base, Physio)),
        fitness: a(matches!(base, FitnessCoach | Physio)),
        youth_development: a(matches!(base, YouthCoach)),
        discipline: a(false),
        adaptability: a(false),
        ..StaffAttributes::default()
    }
}

pub(super) fn make_staff(g: &Gen, rng: &mut Rng, id: Id, role: StaffRole, t: usize, club_id: Option<Id>) -> Staff {
    let q = rng.normal(STAFF_QUALITY()[t], 6.0);
    let age = rng.normal(46.0, 8.0).round().clamp(28.0, 72.0) as u32;
    let drawn = g.draw_person(rng, &PersonSpec { foreign_mult: 0.6, age });
    let appearance = g.appearance(rng, &drawn.culture, age, 178.0);
    let styles = [PlayingStyle::Possession, PlayingStyle::Direct, PlayingStyle::Counter, PlayingStyle::Pressing, PlayingStyle::Balanced];
    let contract = club_id.map(|_| {
        let wage = MANAGER_WAGE()[t] * wage_share(role) * rng.uniform(0.75, 1.3);
        Contract {
            wage_weekly: ((wage / 50.0).round() as i64 * 50).max(50),
            expires: Date::new(g.start.year + rng.range_i64(1, 3) as i32, 6, 30),
            squad_number: None,
            release_clause: None,
            terms: Default::default(),
        }
    });
    Staff {
        id,
        person: drawn.person,
        club_id,
        role,
        reputation: clamp_u8(q + rng.normal(0.0, 5.0), 1, 99),
        attributes: staff_attributes(rng, role, q),
        preferred_formation: rng.pick(&g.pack.naming.formations).clone(),
        preferred_style: *rng.pick(&styles),
        contract,
        appearance,
        profile: StaffProfile::default(),
        fm_role: None,
        personality: Personality::default(),
    }
}

pub(super) fn generate_staff(g: &mut Gen, world: &mut World) {
    let root = g.root.fork("staff");
    let clubs: Vec<(Id, u8, String, u8)> = world.clubs.iter().map(|c| (c.id, c.tier, c.nation.clone(), c.reputation)).collect();
    for (club_id, tier, nation, reputation) in clubs {
        g.use_nation(&nation);
        let t = tier_index(tier);
        let mut rng = root.fork(&format!("club-{club_id}"));
        for (role, count) in staff_counts(t) {
            for _ in 0..count {
                let id = world.staff.len() as Id + 1;
                world.staff.push(make_staff(g, &mut rng, id, role, t, Some(club_id)));
            }
        }
        let mut rng = root.fork(&format!("specialists-{club_id}"));
        for (role, count) in specialist_counts(&mut rng, reputation, t < 4) {
            for _ in 0..count {
                let id = world.staff.len() as Id + 1;
                world.staff.push(make_staff(g, &mut rng, id, role, t, Some(club_id)));
            }
        }
    }
    // A pool of unattached staff in every job for clubs to hire from.
    g.use_nation("");
    let mut rng = root.fork("unattached");
    for (role, count, _) in FREE_AGENTS {
        for _ in 0..count {
            let t = rng.range_u32(1, 4) as usize;
            let id = world.staff.len() as Id + 1;
            world.staff.push(make_staff(g, &mut rng, id, role, t, None));
        }
    }
    let home = g.home;
    for np in &home.abroad {
        g.use_nation(&np.info.nation_code);
        let mut rng = root.fork(&format!("unattached-{}", np.info.key));
        for (role, _, count) in FREE_AGENTS {
            for _ in 0..count {
                let t = rng.range_u32(0, 2) as usize;
                let id = world.staff.len() as Id + 1;
                world.staff.push(make_staff(g, &mut rng, id, role, t, None));
            }
        }
    }
    g.use_nation("");
}

pub(super) fn generate_officials_and_media(g: &mut Gen, world: &mut World) {
    let home = g.home;
    for np in home.nations() {
        g.use_nation(&np.info.nation_code);
        let abroad = !std::ptr::eq(np, home);
        nation_officials_and_media(g, world, abroad);
    }
    g.use_nation("");
}

fn nation_officials_and_media(g: &mut Gen, world: &mut World, abroad: bool) {
    let nation = g.pack.info.nation_code.clone();
    let referees: &[usize] = if abroad { &REFEREES_ABROAD() } else { &REFEREES_PER_TIER() };
    let mut rng = g.nation_rng("referees");
    for (t, count) in referees.iter().enumerate() {
        for _ in 0..*count {
            let age = rng.range_u32(27, 50);
            let drawn = g.draw_person(&mut rng, &PersonSpec { foreign_mult: 0.15, age });
            let q = STAFF_QUALITY()[t] + 5.0;
            world.referees.push(Referee {
                id: world.referees.len() as Id + 1,
                person: drawn.person,
                top_tier: t as u8 + 1,
                nation: nation.clone(),
                accuracy: clamp_u8(rng.normal(q, 8.0), 1, 99),
                strictness: clamp_u8(rng.normal(50.0, 18.0), 1, 99),
                consistency: clamp_u8(rng.normal(q, 10.0), 1, 99),
                advantage: clamp_u8(rng.normal(50.0, 15.0), 1, 99),
                decision_making: 0,
                positioning: 0,
                fitness: 0,
                communication: 0,
                authority: 0,
                concentration: 0,
                var: 0,
                big_match: 0,
                neutrality: 0,
                personality: Personality::default(),
            });
        }
    }

    let mut rng = g.nation_rng("agents");
    let naming = &g.pack.naming;
    let surnames = &g.pack.names.cultures[g.pack.home_culture()].last;
    let mut used: std::collections::HashSet<String> = world.agencies.iter().map(|a| a.name.clone()).collect();
    let first_agency = world.agencies.len() as u32 + 1;
    let target = world.agencies.len() + if abroad { AGENCIES_ABROAD() } else { AGENCIES() };
    while world.agencies.len() < target {
        let pattern = rng.pick(&naming.agency_patterns);
        let name = pattern.replace("{surname}", rng.pick(surnames).as_str()).replace("{word}", rng.pick(&naming.agency_words).as_str());
        if used.insert(name.clone()) {
            world.agencies.push(Agency {
                id: world.agencies.len() as Id + 1,
                name,
                reputation: clamp_u8(rng.normal(55.0, 18.0), 1, 99),
                record: Default::default(),
            });
        }
    }
    let last_agency = world.agencies.len() as u32;
    for _ in 0..if abroad { AGENTS_ABROAD() } else { AGENTS() } {
        let age = rng.range_u32(28, 64);
        let drawn = g.draw_person(&mut rng, &PersonSpec { foreign_mult: 1.0, age });
        world.agents.push(Agent {
            id: world.agents.len() as Id + 1,
            person: drawn.person,
            agency_id: rng.range_u32(first_agency, last_agency),
            negotiation: clamp_u8(rng.normal(55.0, 16.0), 1, 99),
            greed: clamp_u8(rng.normal(55.0, 20.0), 1, 99),
            network: clamp_u8(rng.normal(50.0, 18.0), 1, 99),
            personality: Personality { honesty: clamp_u8(rng.normal(55.0, 20.0), 1, 99), ..Personality::default() },
            influence: 0,
            reputation: 0,
            discretion: 0,
            manipulativeness: 0,
            conflict_tolerance: 0,
            client_management: 0,
            market_knowledge: 0,
        });
    }

    let mut rng = g.nation_rng("media");
    let first_outlet = world.media_outlets.len();
    for def in &g.pack.naming.media_outlets {
        let region = def.half.as_ref().map(|h| if h == "north" { "North".to_string() } else { "South".to_string() });
        world.media_outlets.push(MediaOutlet {
            id: world.media_outlets.len() as Id + 1,
            name: def.name.clone(),
            reach: def.reach,
            medium: def.medium.clone(),
            sensationalism: def.sensationalism,
            region,
            record: Default::default(),
        });
    }
    let outlets: Vec<(Id, MediaReach, Option<String>)> = world.media_outlets[first_outlet..].iter().map(|o| (o.id, o.reach, o.region.clone())).collect();
    for (outlet_id, reach, region) in outlets {
        let (count, beats): (usize, Vec<String>) = match reach {
            MediaReach::National => (4, vec!["Division 1".into(), "Transfers".into(), "Lower leagues".into(), "Investigations".into()]),
            MediaReach::Regional => (4, vec![format!("{} clubs", region.unwrap_or_default())]),
            MediaReach::Fan => (2, vec!["Fans".into()]),
        };
        for i in 0..count {
            let age = rng.range_u32(23, 62);
            let drawn = g.draw_person(&mut rng, &PersonSpec { foreign_mult: 0.4, age });
            world.journalists.push(Journalist {
                id: world.journalists.len() as Id + 1,
                person: drawn.person,
                outlet_id,
                credibility: clamp_u8(rng.normal(55.0, 18.0), 1, 99),
                contacts: clamp_u8(rng.normal(50.0, 18.0), 1, 99),
                writing: clamp_u8(rng.normal(55.0, 15.0), 1, 99),
                beat: beats[i % beats.len()].clone(),
                bias: 0,
                persistence: 0,
                investigation: 0,
                sensationalism: 0,
                discretion: 0,
                influence: 0,
                trustworthiness: 0,
                relationships: 0,
                personality: Personality::default(),
            });
        }
    }
}

pub(super) fn assign_agents(g: &mut Gen, world: &mut World) {
    let mut rng = g.root.fork("agent-clients");
    let tiers: std::collections::HashMap<Id, usize> = world.clubs.iter().map(|c| (c.id, tier_index(c.tier))).collect();
    let agent_count = world.agents.len() as u32;
    for p in &mut world.players {
        let t = p.club_id.and_then(|id| tiers.get(&id).copied()).unwrap_or(3);
        let chance = match p.squad {
            SquadRole::Senior => AGENT_CHANCE()[t],
            SquadRole::Reserve => AGENT_CHANCE()[t] * 0.65,
            SquadRole::Youth if world.meta.start_date.year - p.person.birth_date.year >= 17 => 0.3,
            SquadRole::Youth => 0.0,
        };
        if rng.chance(chance) {
            p.agent_id = Some(rng.range_u32(1, agent_count));
        }
    }
}

/// Staff for one new club (editor generators).
pub(super) fn club_staff(g: &Gen, world: &mut World, rng: &mut Rng, club_id: Id) {
    let Some(club) = world.club(club_id) else { return };
    let t = tier_index(club.tier);
    let reputation = club.reputation;
    let mut next = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let mut plan = staff_counts(t);
    plan.extend(specialist_counts(rng, reputation, t < 4));
    for (role, count) in plan {
        for _ in 0..count {
            world.staff.push(make_staff(g, rng, next, role, t, Some(club_id)));
            next += 1;
        }
    }
}

/// What [`top_up_staff`] added.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StaffTopUp {
    pub hired: usize,
    pub free_agents: usize,
}

/// Hires new random people into a club's empty jobs, up to its plan.
/// Returns how many joined.
fn fill_club(
    g: &Gen,
    world: &mut World,
    root: &Rng,
    have: &std::collections::HashMap<(Id, StaffRole), usize>,
    (club_id, tier, reputation): (Id, u8, u8),
    manager: bool,
    next: &mut Id,
) -> usize {
    let t = tier_index(tier);
    let mut rng = root.fork(&format!("specialists-{club_id}"));
    let mut plan = specialist_counts(&mut rng, reputation, t < 4);
    plan.extend(staff_counts(t));
    let mut rng = root.fork(&format!("top-up-{club_id}"));
    let mut added = 0;
    for (role, want) in plan {
        if role == StaffRole::Manager && !manager {
            continue;
        }
        for _ in have.get(&(club_id, role)).copied().unwrap_or(0)..want {
            world.staff.push(make_staff(g, &mut rng, *next, role, t, Some(club_id)));
            *next += 1;
            added += 1;
        }
    }
    added
}

/// Fills one club's empty jobs (a new manager only if `manager`).
pub(super) fn top_up_club(g: &mut Gen, world: &mut World, seed: u64, club_id: Id, manager: bool) -> usize {
    let Some(c) = world.club(club_id) else { return 0 };
    let key = (club_id, c.tier, c.reputation);
    let nation = c.nation.clone();
    let mut have = std::collections::HashMap::new();
    for s in world.club_staff(club_id) {
        *have.entry((club_id, s.role)).or_insert(0) += 1;
    }
    let mut next = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    g.use_nation(&nation);
    let n = fill_club(g, world, &Rng::new(seed).fork("staff"), &have, key, manager, &mut next);
    g.use_nation("");
    n
}

/// Fills empty staff jobs: each club (except `skip`) gets the core
/// backroom its tier calls for and the specialists its stature calls for,
/// as new random people, never more than it already has. The unattached pool
/// is stocked with people in every job. A world made by this generator,
/// untouched, gets nothing new.
pub(super) fn top_up_staff(g: &mut Gen, world: &mut World, seed: u64, skip: Option<Id>) -> StaffTopUp {
    // The same streams as a new world, so a club gets the plan it would have had.
    let root = Rng::new(seed).fork("staff");
    let mut out = StaffTopUp::default();
    let mut next = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let mut have: std::collections::HashMap<(Id, StaffRole), usize> = std::collections::HashMap::new();
    for s in &world.staff {
        if let Some(c) = s.club_id {
            *have.entry((c, s.role)).or_insert(0) += 1;
        }
    }
    let clubs: Vec<(Id, u8, String, u8)> = world.clubs.iter().map(|c| (c.id, c.tier, c.nation.clone(), c.reputation)).collect();
    for (club_id, tier, nation, reputation) in clubs {
        if Some(club_id) == skip {
            continue;
        }
        g.use_nation(&nation);
        out.hired += fill_club(g, world, &root, &have, (club_id, tier, reputation), true, &mut next);
    }
    g.use_nation("");
    let nations = 1 + g.home.abroad.len();
    let mut rng = root.fork(&format!("unattached-top-up-{next}"));
    for (role, home, abroad) in FREE_AGENTS {
        let want = home + abroad * (nations - 1);
        let n = world.staff.iter().filter(|s| s.club_id.is_none() && s.role == role).count();
        for _ in n..want {
            let t = rng.range_u32(0, 4) as usize;
            world.staff.push(make_staff(g, &mut rng, next, role, t, None));
            next += 1;
            out.free_agents += 1;
        }
    }
    out
}

/// The seats on a board for a club of this tier (0 = top).
pub fn board_plan(t: usize) -> Vec<(StaffRole, usize)> {
    let neds = match t {
        0 => 3,
        1 => 2,
        _ => 1,
    };
    let mut plan = vec![(StaffRole::ViceChairman, 1), (StaffRole::FinanceDirector, 1)];
    if t <= 3 {
        plan.push((StaffRole::ChiefExecutive, 1));
        plan.push((StaffRole::CommercialDirector, 1));
    }
    plan.push((StaffRole::NonExecutiveDirector, neds));
    plan
}

/// Fills the empty seats on one club's board with new random people.
/// Returns the ids of those who joined.
pub(super) fn top_up_board(g: &mut Gen, world: &mut World, seed: u64, club_id: Id) -> Vec<Id> {
    let Some(c) = world.club(club_id) else { return Vec::new() };
    let t = tier_index(c.tier);
    let nation = c.nation.clone();
    let mut have: std::collections::HashMap<StaffRole, usize> = std::collections::HashMap::new();
    for s in world.club_board(club_id) {
        *have.entry(s.role).or_insert(0) += 1;
    }
    let mut next = world.staff.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let mut rng = Rng::new(seed).fork("board").fork(&format!("club-{club_id}-{next}"));
    g.use_nation(&nation);
    let mut added = Vec::new();
    for (role, want) in board_plan(t) {
        for _ in have.get(&role).copied().unwrap_or(0)..want {
            let mut s = make_staff(g, &mut rng, next, role, t, Some(club_id));
            // Directors are older, and the outside directors are paid a fee rather than a wage.
            let age = rng.normal(55.0, 8.0).round().clamp(36.0, 78.0) as i32;
            s.person.birth_date = Date::new(g.start.year - age, s.person.birth_date.month, s.person.birth_date.day.min(28));
            if let Some(ct) = s.contract.as_mut() {
                let share = match role {
                    StaffRole::ChiefExecutive => 0.9,
                    StaffRole::FinanceDirector | StaffRole::CommercialDirector => 0.5,
                    _ => 0.1,
                };
                ct.wage_weekly = (((ct.wage_weekly as f64) * share / 50.0).round() as i64 * 50).max(50);
                // Directors serve until they stand down, not on a staff contract.
                ct.expires = Date::new(g.start.year + 10, 6, 30);
            }
            world.staff.push(s);
            added.push(next);
            next += 1;
        }
    }
    g.use_nation("");
    added
}
