//! Lightweight views of a world for the UI and the CLI.

use serde::Serialize;

use crate::model::*;

#[derive(Debug, Clone, Serialize)]
pub struct WorldSummary {
    pub seed: u64,
    pub generator_version: u32,
    pub country: String,
    /// Names of the nations with league systems, home first.
    pub nations: Vec<String>,
    pub start_date: String,
    pub competitions: usize,
    pub league_clubs: usize,
    pub clubs: usize,
    pub players: usize,
    pub senior_players: usize,
    pub youth_players: usize,
    pub free_agents: usize,
    pub staff: usize,
    pub owners: usize,
    pub referees: usize,
    pub agents: usize,
    pub journalists: usize,
}

pub fn summarize(world: &World) -> WorldSummary {
    WorldSummary {
        seed: world.meta.seed,
        generator_version: world.meta.generator_version,
        country: world.meta.country.clone(),
        nations: world.league_nations().iter().map(|n| world.nation_name(n)).collect(),
        start_date: world.meta.start_date.to_string(),
        competitions: world.competitions.len(),
        league_clubs: world.clubs.iter().filter(|c| world.competition(c.competition_id).is_some_and(|l| l.playable)).count(),
        clubs: world.clubs.len(),
        players: world.players.len(),
        senior_players: world.players.iter().filter(|p| p.club_id.is_some() && p.squad == SquadRole::Senior).count(),
        youth_players: world.players.iter().filter(|p| p.squad == SquadRole::Youth).count(),
        free_agents: world.players.iter().filter(|p| p.club_id.is_none()).count(),
        staff: world.staff.len(),
        owners: world.owners.len(),
        referees: world.referees.len(),
        agents: world.agents.len(),
        journalists: world.journalists.len(),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ClubRow {
    pub id: Id,
    pub name: String,
    pub code: String,
    pub town: String,
    pub region: String,
    pub reputation: u8,
    pub stadium: String,
    pub capacity: u32,
    pub average_ability: u8,
    pub squad_value: i64,
    pub colours: [String; 2],
    pub crest: u32,
    pub pattern: crate::model::KitPattern,
}

pub fn club_rows(world: &World, competition_id: Id) -> Vec<ClubRow> {
    let Some(comp) = world.competition(competition_id) else {
        return Vec::new();
    };
    crate::model::squad_index::with(world, || {
        let stadiums: std::collections::HashMap<Id, (&str, u32)> =
            world.stadiums.iter().map(|s| (s.id, (s.name.as_str(), s.capacity))).collect();
        let mut rows: Vec<ClubRow> = comp
            .club_ids
            .iter()
            .filter_map(|id| world.club(*id))
            .map(|c| {
                let mut abilities: Vec<u8> = Vec::with_capacity(32);
                let mut squad_value: i64 = 0;
                for p in world.squad(c.id) {
                    if p.squad == SquadRole::Senior {
                        abilities.push(p.ability);
                        squad_value += p.value;
                    }
                }
                abilities.sort_unstable_by(|a, b| b.cmp(a));
                let top_n = abilities.len().min(16);
                let avg = if top_n == 0 {
                    0
                } else {
                    (abilities.iter().take(top_n).map(|a| u32::from(*a)).sum::<u32>() / top_n as u32) as u8
                };
                let (stadium, capacity) = stadiums.get(&c.stadium_id).copied().unwrap_or(("", 0));
                ClubRow {
                    id: c.id,
                    name: c.name.clone(),
                    code: c.code.clone(),
                    town: c.town.clone(),
                    region: c.region.clone(),
                    reputation: c.reputation,
                    stadium: stadium.to_string(),
                    capacity,
                    average_ability: avg,
                    squad_value,
                    colours: [c.home_kit.primary.clone(), c.home_kit.secondary.clone()],
                    crest: crate::model::crest_seed32(c.crest_seed),
                    pattern: c.home_kit.pattern,
                }
            })
            .collect();
        rows.sort_by(|a, b| b.reputation.cmp(&a.reputation).then(a.name.cmp(&b.name)));
        rows
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct CompetitionRow {
    pub id: Id,
    /// Nation code and name; competitions are listed nation by nation.
    pub nation: String,
    pub nation_name: String,
    pub name: String,
    pub short_name: String,
    pub kind: CompetitionKind,
    pub tier: Option<u8>,
    pub playable: bool,
    pub clubs: usize,
    pub format: String,
}

pub fn competition_rows(world: &World) -> Vec<CompetitionRow> {
    world
        .competitions
        .iter()
        .map(|c| CompetitionRow {
            id: c.id,
            nation: c.nation.clone(),
            nation_name: world.nation_name(&c.nation),
            name: c.name.clone(),
            short_name: c.short_name.clone(),
            kind: c.kind,
            tier: c.tier,
            playable: c.playable,
            clubs: if c.kind == CompetitionKind::League {
                c.club_ids.len()
            } else if c.is_continental() {
                usize::from(c.size.unwrap_or(0))
            } else if c.is_continental_super() {
                2
            } else {
                world.clubs.iter().filter(|club| club.nation == c.nation && c.eligible_tiers.contains(&club.tier)).count()
            },
            format: c.format.clone(),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerRow {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub nationality: String,
    pub position: Position,
    pub other_positions: Vec<Position>,
    pub squad_number: Option<u8>,
    pub ability: u8,
    pub potential: u8,
    pub value: i64,
    pub wage_weekly: Option<i64>,
    pub contract_expires: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StaffRow {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub nationality: String,
    pub role: StaffRole,
    pub reputation: u8,
    pub preferred_formation: String,
    pub preferred_style: PlayingStyle,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClubDetail {
    pub club: Club,
    pub competition: String,
    pub nation_name: String,
    pub stadium: Option<Stadium>,
    pub owner: Option<OwnerView>,
    pub rivals: Vec<(Id, String)>,
    pub squad: Vec<PlayerRow>,
    pub reserves: Vec<PlayerRow>,
    pub youth: Vec<PlayerRow>,
    pub staff: Vec<StaffRow>,
    pub wage_bill_weekly: i64,
    pub crest: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnerView {
    /// The owner's id, for the hover card and profile link.
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub nationality: String,
    pub kind: OwnerKind,
    pub wealth: i64,
    pub ambition: u8,
    pub patience: u8,
    pub involvement: u8,
}

pub fn player_row(world: &World, p: &Player) -> PlayerRow {
    PlayerRow {
        id: p.id,
        name: p.person.full_name(),
        age: world.age(&p.person),
        nationality: p.person.nationality.clone(),
        position: p.position,
        other_positions: p.other_positions.clone(),
        squad_number: p.contract.as_ref().and_then(|c| c.squad_number),
        ability: p.ability,
        potential: p.hidden.potential,
        value: p.value,
        wage_weekly: p.contract.as_ref().map(|c| c.wage_weekly),
        contract_expires: p.contract.as_ref().map(|c| c.expires.to_string()),
    }
}

fn position_order(p: Position) -> usize {
    Position::ALL.iter().position(|x| *x == p).unwrap_or(0)
}

pub fn club_detail(world: &World, club_id: Id) -> Option<ClubDetail> {
    let club = world.club(club_id)?.clone();
    let mut squad: Vec<PlayerRow> = Vec::new();
    let mut reserves: Vec<PlayerRow> = Vec::new();
    let mut youth: Vec<PlayerRow> = Vec::new();
    for p in world.squad(club_id) {
        let row = player_row(world, p);
        match p.squad {
            SquadRole::Senior => squad.push(row),
            SquadRole::Reserve => reserves.push(row),
            SquadRole::Youth => youth.push(row),
        }
    }
    for list in [&mut squad, &mut reserves, &mut youth] {
        list.sort_by(|a, b| position_order(a.position).cmp(&position_order(b.position)).then(b.ability.cmp(&a.ability)));
    }
    let staff: Vec<StaffRow> = world
        .club_staff(club_id)
        .map(|s| StaffRow {
            id: s.id,
            name: s.person.full_name(),
            age: world.age(&s.person),
            nationality: s.person.nationality.clone(),
            role: s.role,
            reputation: s.reputation,
            preferred_formation: s.preferred_formation.clone(),
            preferred_style: s.preferred_style,
        })
        .collect();
    let wage_bill_weekly = world
        .squad(club_id)
        .filter_map(|p| p.contract.as_ref().map(|c| c.wage_weekly))
        .chain(world.club_staff(club_id).filter_map(|s| s.contract.as_ref().map(|c| c.wage_weekly)))
        .sum();
    Some(ClubDetail {
        nation_name: world.nation_name(&club.nation),
        competition: world.competition(club.competition_id).map(|c| c.name.clone()).unwrap_or_default(),
        stadium: world.stadium(club.stadium_id).cloned(),
        owner: world.owner(club.owner_id).map(|o| OwnerView {
            id: o.id,
            name: o.person.full_name(),
            age: world.age(&o.person),
            nationality: o.person.nationality.clone(),
            kind: o.kind,
            wealth: o.wealth,
            ambition: o.personality.ambition,
            patience: o.personality.patience,
            involvement: o.involvement,
        }),
        rivals: club.rival_ids.iter().filter_map(|id| world.club(*id).map(|c| (c.id, c.name.clone()))).collect(),
        crest: crate::model::crest_seed32(club.crest_seed),
        club,
        squad,
        reserves,
        youth,
        staff,
        wage_bill_weekly,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerDetail {
    pub player: Player,
    pub age: u32,
    pub club: Option<(Id, String)>,
    pub agent: Option<String>,
    pub attribute_names: Vec<&'static str>,
    /// The club's home colours, for the shirt in the face picture.
    pub kit: Option<[String; 2]>,
    /// Identity, career background and looks as label/value rows.
    #[serde(default)]
    pub background: Vec<crate::database::Fact>,
}

pub fn player_detail(world: &World, player_id: Id) -> Option<PlayerDetail> {
    let p = world.players.iter().find(|p| p.id == player_id)?;
    Some(PlayerDetail {
        age: world.age(&p.person),
        club: p.club_id.and_then(|id| world.club(id)).map(|c| (c.id, c.name.clone())),
        agent: p.agent_id.and_then(|id| world.agents.iter().find(|a| a.id == id)).map(|a| a.person.full_name()),
        attribute_names: Attributes::NAMES.to_vec(),
        kit: p.club_id.and_then(|id| world.club(id)).map(|c| [c.home_kit.primary.clone(), c.home_kit.secondary.clone()]),
        background: crate::database::player_background(world, p),
        player: p.clone(),
    })
}
