//! Presentation facts only. Never read the result of the fixture being shown.
use super::{Career, Fixture, FixtureKind, TableRow};
use crate::model::{Id, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod terrace;
pub use terrace::Terrace;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Occasion {
    pub kind: FixtureKind,
    pub round: String,
    pub neutral: bool,
    pub knockout: bool,
    pub continental: bool,
    pub leg: u8,
    /// First leg in today's home/away order, never the eventual aggregate.
    pub carried: [u8; 2],
    pub reputation: [u8; 2],
    pub races: [Option<Race>; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terraces: Option<[Terrace; 2]>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Prize {
    Title,
    Promotion,
    Playoff,
    Survival,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Race {
    pub prize: Prize,
    pub remaining: usize,
    /// Signed points separating us from the other side of the cut.
    pub gap: i32,
}

impl Occasion {
    pub(super) fn at_kickoff(world: &World, career: &Career, f: &Fixture) -> Self {
        let clubs = [f.home, f.away];
        let fixtures = &career.season.fixtures;
        let mut races = [None, None];
        if let Some(comp) = world.competition(f.competition_id).filter(|_| f.kind == FixtureKind::League) {
            let table = career.table(f.competition_id);
            let mut left = BTreeMap::new();
            for game in fixtures.iter().filter(|g| g.kind == FixtureKind::League && g.competition_id == f.competition_id && g.result.is_none()) {
                for id in [game.home, game.away] {
                    *left.entry(id).or_default() += 1;
                }
            }
            let cuts = [
                (Prize::Title, 1),
                (Prize::Promotion, usize::from(comp.auto_promotion)),
                (Prize::Playoff, comp.playoff_places.map_or(0, |(_, end)| usize::from(end))),
                (Prize::Survival, table.len().saturating_sub(usize::from(comp.relegation))),
            ];
            races = clubs.map(|id| run_in(id, &table, &left, &cuts));
        }
        Self {
            kind: f.kind,
            round: f.round_name.clone(),
            neutral: f.neutral,
            knockout: f.knockout,
            continental: career.season.euro.iter().any(|e| e.competition_id == f.competition_id),
            leg: f.leg,
            carried: f.carried(fixtures),
            reputation: clubs.map(|id| world.club(id).map_or(50, |c| c.reputation)),
            races,
            terraces: Some([Terrace::snapshot(world, career, f.home, f.away), Terrace::snapshot(world, career, f.away, f.home)]),
        }
    }
}

/// A race is close when at most two wins separate the sides and the
/// chasing club has enough games left to catch up, including games in hand.
fn run_in(id: Id, table: &[TableRow], left: &BTreeMap<Id, usize>, cuts: &[(Prize, usize)]) -> Option<Race> {
    let remaining = *left.get(&id)?;
    let index = table.iter().position(|row| row.club_id == id)?;
    if remaining > 6 || remaining > usize::from(table[index].played) {
        return None;
    }
    for &(prize, cut) in cuts {
        if cut == 0 || cut >= table.len() {
            continue;
        }
        let chasing = index >= cut;
        let other = if chasing { &table[cut - 1] } else { &table[cut] };
        let gap = i32::from(table[index].points) - i32::from(other.points);
        let games = if chasing { remaining } else { left.get(&other.club_id).copied().unwrap_or(0) };
        if games > 0 && gap.unsigned_abs() as usize <= 6.min(3 * games) {
            return Some(Race { prize, remaining, gap });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supporter_history_is_frozen_at_kickoff_and_old_recordings_still_load() {
        let mut world = crate::generate(&crate::Pack::england(), 41);
        let club = world.clubs.iter().find(|c| c.tier == 2).unwrap().id;
        let mut career = crate::career::new_career(&mut world, club, crate::career::Seat::club(true, true)).unwrap();
        let f = career.season.fixtures.iter().find(|f| f.home == club).unwrap().clone();
        let player = world.squad(club).next().unwrap().id;
        career.supporters.club_mut(club).cult_heroes.push(player);
        career.supporters.club_mut(f.away).villains.push(player);
        let facts = Occasion::at_kickoff(&world, &career, &f);
        career.supporters.club_mut(club).cult_heroes.clear();
        let mut saved = serde_json::to_value(&facts).unwrap();
        let home = saved["terraces"][0]["players"].as_array().unwrap();
        let familiar = home.iter().find(|p| p["id"] == player).unwrap();
        assert_eq!(familiar["favourite"], true);
        assert_eq!(familiar["resented"], true);
        assert_eq!(serde_json::from_value::<Occasion>(saved.clone()).unwrap(), facts);
        saved.as_object_mut().unwrap().remove("terraces");
        assert!(serde_json::from_value::<Occasion>(saved).unwrap().terraces.is_none());
    }

    #[test]
    fn stakes_follow_the_club_and_its_games_in_hand() {
        let table: Vec<_> = [76, 72, 55, 52, 41, 40, 36, 20]
            .into_iter()
            .enumerate()
            .map(|(i, points)| TableRow { club_id: i as Id, points, played: 30, ..Default::default() })
            .collect();
        let mut left = BTreeMap::from([(0, 1), (1, 1), (2, 2), (3, 2), (4, 2), (5, 2), (6, 2), (7, 2)]);
        let cuts = [(Prize::Title, 1), (Prize::Promotion, 3), (Prize::Survival, 6)];
        let race = |id, games: &BTreeMap<_, _>| run_in(id, &table, games, &cuts).map(|r| (r.prize, r.gap));
        assert_eq!(race(0, &left), None);
        left.insert(1, 2);
        assert_eq!(race(0, &left), Some((Prize::Title, 4)));
        assert_eq!(race(1, &left), Some((Prize::Title, -4)));
        assert_eq!(race(3, &left), Some((Prize::Promotion, -3)));
        assert_eq!(race(5, &left), Some((Prize::Survival, 4)));
        assert_eq!(race(6, &left), Some((Prize::Survival, -4)));
        assert_eq!(race(7, &left), None);
        left.insert(6, 7);
        assert_eq!(race(6, &left), None);
    }
}
