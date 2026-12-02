//! The club page: everything the career can see about any club (the
//! player's own or another), for the page opened by clicking a club's name.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::date::Date;
use crate::model::{Club, Finances, Id, Position, SquadRole, Stadium, StaffRole, World};
use crate::pack::Pack;
use crate::summary::OwnerView;

use super::market::{self, DealKind, MarketPlayer};
use super::view::{self, FixtureRow, KitView};
use super::{recruit, Career};

#[derive(Debug, Clone, Serialize)]
pub struct ClubPlayer {
    #[serde(flatten)]
    pub market: MarketPlayer,
    pub nationality: String,
    pub other_positions: Vec<Position>,
    pub squad_number: Option<u8>,
    pub knowledge: u8,
    pub apps: u16,
    pub goals: u16,
    pub assists: u16,
    pub average_rating: Option<f32>,
    pub injured: bool,
    /// Where a loaned player belongs, or where a loaned-out one plays.
    pub loan_club: Option<(Id, String)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClubStaffRow {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub nationality: String,
    pub role: StaffRole,
    pub reputation: u8,
    pub rating: u8,
    pub contract_expires: Option<Date>,
    pub preferred_formation: String,
    pub preferred_style: crate::model::PlayingStyle,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClubSeason {
    pub year: i32,
    pub competition_id: Option<Id>,
    pub competition: String,
    pub position: Option<u8>,
    pub champions: bool,
    pub promoted: bool,
    pub relegated: bool,
    pub cups: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Honour {
    pub competition_id: Option<Id>,
    pub competition: String,
    pub years: Vec<i32>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ClubRecords {
    /// (player_id, name, goals)
    pub top_scorer: Option<(Id, String, u16)>,
    /// (player_id, name, appearances)
    pub most_apps: Option<(Id, String, u16)>,
    /// (player_id, name, age)
    pub youngest_player: Option<(Id, String, u32)>,
    /// (player_id, name, fee, other_club)
    pub record_fee_paid: Option<(Id, String, i64, String)>,
    /// (player_id, name, fee, other_club)
    pub record_fee_received: Option<(Id, String, i64, String)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClubMove {
    pub date: Date,
    pub player_id: Id,
    pub player: String,
    pub incoming: bool,
    pub other_id: Option<Id>,
    pub other: String,
    pub kind: DealKind,
    pub fee: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Standing {
    pub competition_id: Id,
    pub competition: String,
    pub position: u8,
    pub of: u8,
    pub played: u16,
    pub points: u16,
    pub goal_difference: i32,
    pub form: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Location {
    pub town: String,
    pub region: String,
    pub country: String,
    /// Thousands of people, when the world pack knows the town.
    pub population_k: Option<u32>,
    /// "north" or "south" half of the country.
    pub half: Option<String>,
    /// Other clubs in the same region: (id, name, tier).
    pub neighbours: Vec<(Id, String, u8)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClubPage {
    pub club: Club,
    pub own: bool,
    pub kit: KitView,
    pub away_kit: KitView,
    pub competition_id: Id,
    pub competition: String,
    pub reputation_word: &'static str,
    pub standing: Option<Standing>,
    /// The board's (and pundits') expected finish.
    pub expected_position: Option<u8>,
    pub manager: Option<(Id, String)>,
    pub stadium: Option<Stadium>,
    pub owner: Option<OwnerView>,
    pub location: Location,
    pub rivals: Vec<(Id, String)>,
    /// Exact accounts for the player's own club only.
    pub finances: Option<Finances>,
    pub finance_word: &'static str,
    pub wage_bill_weekly: i64,
    pub squad_value: i64,
    pub average_age: f32,
    pub squad: Vec<ClubPlayer>,
    pub reserves: Vec<ClubPlayer>,
    pub youth: Vec<ClubPlayer>,
    pub loaned_out: Vec<ClubPlayer>,
    pub staff: Vec<ClubStaffRow>,
    pub fixtures: Vec<FixtureRow>,
    pub history: Vec<ClubSeason>,
    pub honours: Vec<Honour>,
    pub moves: Vec<ClubMove>,
    pub biggest_win: Option<FixtureRow>,
    pub worst_defeat: Option<FixtureRow>,
    pub records: ClubRecords,
    pub can_scout: bool,
    pub scouted_by: Option<String>,
}

fn reputation_word(r: u8) -> &'static str {
    match r {
        80.. => "Known around the world",
        65..=79 => "A national name",
        45..=64 => "Known across the region",
        25..=44 => "A local club",
        _ => "Barely known outside the town",
    }
}

fn finance_word(f: &Finances) -> &'static str {
    match f.balance {
        b if b < 0 => "In debt",
        b if b < 500_000 => "Struggling",
        b if b < 5_000_000 => "Getting by",
        b if b < 50_000_000 => "Secure",
        _ => "Rich",
    }
}

fn player_row(world: &World, career: &Career, p: &crate::model::Player) -> ClubPlayer {
    let mut apps = 0;
    let mut goals = 0;
    let mut assists = 0;
    let mut rating = 0.0;
    for comp in career.season.stats.values() {
        if let Some(l) = comp.get(&p.id) {
            apps += l.apps;
            goals += l.goals;
            assists += l.assists;
            rating += l.rating_sum;
        }
    }
    let loan_club = p.loan.as_ref().and_then(|l| {
        // Seen from the parent club, show the borrower; otherwise the parent.
        let other = if p.club_id == Some(l.parent_id) { None } else { Some(l.parent_id) };
        other.and_then(|o| world.club(o)).map(|c| (c.id, c.name.clone()))
    });
    ClubPlayer {
        market: market::market_player(world, career, p),
        nationality: p.person.nationality.clone(),
        other_positions: p.other_positions.clone(),
        squad_number: p.contract.as_ref().and_then(|c| c.squad_number),
        knowledge: recruit::knowledge(world, career, p),
        apps,
        goals,
        assists,
        average_rating: (apps > 0).then(|| (rating / f32::from(apps) * 100.0).round() / 100.0),
        injured: career.players.get(&p.id).is_some_and(|s| s.injury_days > 0),
        loan_club,
    }
}

fn position_order(p: Position) -> usize {
    Position::ALL.iter().position(|x| *x == p).unwrap_or(0)
}

pub fn club_page(world: &World, career: &Career, pack: &Pack, club_id: Id) -> Option<ClubPage> {
    let mut club = world.club(club_id)?.clone();
    let own = club_id == career.club_id;
    let money_word = finance_word(&club.finances);
    let finances = own.then(|| club.finances.clone());
    // Other clubs keep their books private.
    if !own {
        club.finances = Finances { balance: 0, wage_budget_weekly: 0, transfer_budget: 0, debt: 0, loans: Vec::new() };
    }
    let comp = world.competition(club.competition_id);
    let table = career.table(club.competition_id);
    let standing = table.iter().position(|r| r.club_id == club_id).map(|i| {
        let r = &table[i];
        Standing {
            competition_id: club.competition_id,
            competition: comp.map(|c| c.name.clone()).unwrap_or_default(),
            position: i as u8 + 1,
            of: table.len() as u8,
            played: r.played,
            points: r.points,
            goal_difference: i32::from(r.goals_for) - i32::from(r.goals_against),
            form: r.form.iter().collect(),
        }
    });
    let mut squad = Vec::new();
    let mut reserves = Vec::new();
    let mut youth = Vec::new();
    for p in world.squad(club_id) {
        let row = player_row(world, career, p);
        match p.squad {
            SquadRole::Senior => squad.push(row),
            SquadRole::Reserve => reserves.push(row),
            SquadRole::Youth => youth.push(row),
        }
    }
    for list in [&mut squad, &mut reserves, &mut youth] {
        list.sort_by(|a, b| {
            position_order(a.market.position)
                .cmp(&position_order(b.market.position))
                .then((u16::from(b.market.ability_lo) + u16::from(b.market.ability_hi)).cmp(&(u16::from(a.market.ability_lo) + u16::from(a.market.ability_hi))))
        });
    }
    let loaned_out: Vec<ClubPlayer> = world
        .players
        .iter()
        .filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == club_id) && p.club_id != Some(club_id))
        .map(|p| {
            let mut r = player_row(world, career, p);
            r.loan_club = p.club_id.and_then(|c| world.club(c)).map(|c| (c.id, c.name.clone()));
            r
        })
        .collect();
    let mut staff: Vec<ClubStaffRow> = world
        .club_staff(club_id)
        .map(|s| ClubStaffRow {
            id: s.id,
            name: s.person.full_name(),
            age: world.age(&s.person),
            nationality: s.person.nationality.clone(),
            role: s.role,
            reputation: s.reputation,
            rating: recruit::role_rating(s.role, &s.attributes),
            contract_expires: s.contract.as_ref().map(|c| c.expires),
            preferred_formation: s.preferred_formation.clone(),
            preferred_style: s.preferred_style,
        })
        .collect();
    staff.sort_by_key(|s| (s.role as u8, std::cmp::Reverse(s.reputation)));
    let manager = world.club_staff(club_id).find(|s| s.role == StaffRole::Manager).map(|s| (s.id, s.person.full_name()));
    let wage_bill_weekly: i64 = world
        .squad(club_id)
        .filter_map(|p| p.contract.as_ref().map(|c| c.wage_weekly))
        .chain(world.club_staff(club_id).filter_map(|s| s.contract.as_ref().map(|c| c.wage_weekly)))
        .sum();
    let seniors: Vec<&crate::model::Player> = world.squad(club_id).filter(|p| p.squad == SquadRole::Senior).collect();
    let squad_value = seniors.iter().map(|p| (p.value as f64 * career.market.inflation) as i64).sum();
    let average_age = if seniors.is_empty() { 0.0 } else { seniors.iter().map(|p| world.age(&p.person) as f32).sum::<f32>() / seniors.len() as f32 };

    // History and honours from the seasons played in this career.
    let comp_name = |id: Id| world.competition(id).map(|c| c.name.clone()).unwrap_or_default();
    let mut history = Vec::new();
    let mut honours: BTreeMap<(Option<Id>, String), Vec<i32>> = BTreeMap::new();
    for rec in &career.history {
        let league = rec.positions.get(&club_id).copied();
        let champions = rec.champions.iter().any(|&(_, c)| c == club_id);
        let cups: Vec<String> = rec.cup_winners.iter().filter(|&&(_, c)| c == club_id).map(|&(comp, _)| comp_name(comp)).collect();
        for &(comp, c) in rec.champions.iter().chain(rec.cup_winners.iter()) {
            if c == club_id {
                honours.entry((Some(comp), comp_name(comp))).or_default().push(rec.year);
            }
        }
        if rec.promoted.contains(&club_id) {
            if let Some((comp, _)) = league {
                honours.entry((Some(comp), format!("Promoted from {}", comp_name(comp)))).or_default().push(rec.year);
            }
        }
        let comp_id = league.map(|(c, _)| c).or((club_id == career.club_id).then_some(rec.user_competition));
        let competition = comp_id.map(comp_name).unwrap_or_default();
        let position = league.map(|(_, p)| p).or((club_id == career.club_id && rec.user_position > 0).then_some(rec.user_position));
        history.push(ClubSeason {
            year: rec.year,
            competition_id: comp_id,
            competition,
            position,
            champions,
            promoted: rec.promoted.contains(&club_id),
            relegated: rec.relegated.contains(&club_id),
            cups,
        });
    }
    history.reverse();
    let honours = honours
        .into_iter()
        .map(|((competition_id, competition), years)| Honour { competition_id, competition, years })
        .collect();

    // All-time club records across career history + current season.
    let mut goals_by_player: BTreeMap<Id, u16> = BTreeMap::new();
    let mut apps_by_player: BTreeMap<Id, u16> = BTreeMap::new();
    for (&pid, lines) in &career.player_history {
        for l in lines {
            if l.club_id == club_id {
                *goals_by_player.entry(pid).or_default() += l.goals;
                *apps_by_player.entry(pid).or_default() += l.apps;
            }
        }
    }
    for p in world.squad(club_id) {
        if let Some(st) = career.players.get(&p.id) {
            *goals_by_player.entry(p.id).or_default() += st.goals;
            *apps_by_player.entry(p.id).or_default() += st.apps;
        }
    }
    let player_name = |pid: Id| world.player(pid).map(|p| p.person.full_name()).unwrap_or_else(|| format!("Player #{pid}"));
    let top_scorer = goals_by_player
        .into_iter()
        .filter(|(_, g)| *g > 0)
        .max_by_key(|&(_, g)| g)
        .map(|(pid, g)| (pid, player_name(pid), g));
    let most_apps = apps_by_player
        .into_iter()
        .filter(|(_, a)| *a > 0)
        .max_by_key(|&(_, a)| a)
        .map(|(pid, a)| (pid, player_name(pid), a));
    let youngest_player = world
        .squad(club_id)
        .filter(|p| career.players.get(&p.id).is_some_and(|st| st.apps > 0))
        .min_by_key(|p| world.age(&p.person))
        .map(|p| (p.id, p.person.full_name(), world.age(&p.person)));
    let record_fee_paid = career
        .market
        .news
        .iter()
        .filter(|n| n.to == Some(club_id) && n.fee > 0)
        .max_by_key(|n| n.fee)
        .map(|n| (n.player_id, n.player_name.clone(), n.fee, n.from.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "Free".into())));
    let record_fee_received = career
        .market
        .news
        .iter()
        .filter(|n| n.from == Some(club_id) && n.fee > 0)
        .max_by_key(|n| n.fee)
        .map(|n| (n.player_id, n.player_name.clone(), n.fee, n.to.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "Free".into())));
    let records = ClubRecords { top_scorer, most_apps, youngest_player, record_fee_paid, record_fee_received };

    let moves = career
        .market
        .news
        .iter()
        .rev()
        .filter(|n| n.from == Some(club_id) || n.to == Some(club_id))
        .take(40)
        .map(|n| {
            let incoming = n.to == Some(club_id);
            let other_id = if incoming { n.from } else { n.to };
            ClubMove {
                date: n.date,
                player_id: n.player_id,
                player: n.player_name.clone(),
                incoming,
                other_id,
                other: other_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "free agency".into()),
                kind: n.kind,
                fee: n.fee,
            }
        })
        .collect();

    let fixtures = view::club_fixtures(world, career, club_id);
    let margin = |f: &FixtureRow| -> Option<i32> {
        let (h, a) = (i32::from(f.home_goals?), i32::from(f.away_goals?));
        Some(if f.home_id == club_id { h - a } else { a - h })
    };
    let biggest_win = fixtures.iter().filter(|f| margin(f).is_some_and(|m| m > 0)).max_by_key(|f| (margin(f), std::cmp::Reverse(f.date))).cloned();
    let worst_defeat = fixtures.iter().filter(|f| margin(f).is_some_and(|m| m < 0)).min_by_key(|f| (margin(f), f.date)).cloned();

    let town = pack.towns.iter().find(|t| t.name == club.town);
    let half = pack.info.regions.iter().find(|r| r.name == club.region).map(|r| r.half.clone());
    let mut neighbours: Vec<(Id, String, u8)> =
        world.clubs.iter().filter(|c| c.region == club.region && c.id != club_id).map(|c| (c.id, c.name.clone(), c.tier)).collect();
    neighbours.sort_by_key(|c| (c.2, c.0));
    neighbours.truncate(12);

    let scouting = career.recruit.assignments.iter().find(|a| a.focus == recruit::Focus::Club { id: club_id });
    Some(ClubPage {
        own,
        kit: view::kit(world, club_id, false),
        away_kit: view::kit(world, club_id, true),
        competition_id: club.competition_id,
        competition: comp.map(|c| c.name.clone()).unwrap_or_default(),
        reputation_word: reputation_word(club.reputation),
        standing,
        expected_position: career.clubs.get(&club_id).map(|c| c.expected_position).filter(|&p| p > 0),
        manager,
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
        location: Location {
            town: club.town.clone(),
            region: club.region.clone(),
            country: world.meta.country.clone(),
            population_k: town.map(|t| t.population_k),
            half,
            neighbours,
        },
        rivals: club.rival_ids.iter().filter_map(|id| world.club(*id).map(|c| (c.id, c.name.clone()))).collect(),
        finances,
        finance_word: money_word,
        wage_bill_weekly,
        squad_value,
        average_age: (average_age * 10.0).round() / 10.0,
        squad,
        reserves,
        youth,
        loaned_out,
        staff,
        fixtures,
        history,
        honours,
        moves,
        biggest_win,
        worst_defeat,
        records,
        can_scout: !own && career.seat.trades() && !career.sacked,
        scouted_by: scouting.and_then(|a| world.staff.iter().find(|s| s.id == a.scout_id)).map(|s| s.person.full_name()),
        club,
    })
}
