//! Freeze the public history of each end before any match events are played.
use crate::career::{
    supporters::{credit_in_the_bank, TerraceKind},
    Career,
};
use crate::model::{Id, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Terrace {
    loyalty: u8,
    passion: u8,
    patience: u8,
    organised: bool,
    confidence: u8,
    sentiment: i8,
    credit: i8,
    board_grievance: u8,
    players: Vec<Familiar>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Familiar {
    id: Id,
    name: String,
    favourite: bool,
    academy_debut: bool,
    returning: bool,
    struggling: bool,
    former: bool,
    resented: bool,
}

fn returning(days: u16, elapsed: i64, played_since: bool) -> bool {
    days >= 21 && (0..=28).contains(&(elapsed - i64::from(days))) && !played_since
}

impl Terrace {
    pub(super) fn snapshot(world: &World, career: &Career, club: Id, opponent: Id) -> Self {
        let Some(team) = world.club(club) else { return Self::default() };
        let fans = &team.record.supporters;
        let culture = &fans.culture;
        let memory = career.supporters.club(club);
        let rivals = career.supporters.club(opponent);
        let mut board = 0;
        for m in memory.into_iter().flat_map(|t| &t.memories) {
            if matches!(m.kind, TerraceKind::NamingRights | TerraceKind::Takeover | TerraceKind::FanFavouriteSold)
                && (0..=365).contains(&m.date.days_until(career.date))
            {
                board -= i32::from(m.sentiment) * i32::from(m.importance);
            }
        }
        let mut injuries = BTreeMap::new();
        for entry in career.chronicle.injuries.iter().filter(|e| e.club_id == club && e.date <= career.date) {
            let last = injuries.entry(entry.player_id).or_insert(entry);
            if entry.date > last.date {
                *last = entry;
            }
        }
        let mut players = Vec::new();
        for p in world.squad(club) {
            let state = career.players.get(&p.id);
            let history = career.player_history.get(&p.id).into_iter().flatten();
            let favourite = memory.is_some_and(|t| t.cult_heroes.contains(&p.id));
            let resented = rivals.is_some_and(|t| t.villains.contains(&p.id));
            let former = history.clone().any(|s| s.club_id == opponent && s.apps > 0);
            let academy_debut = p.record.youth_club == Some(club)
                && p.person.birth_date.age_on(career.date) <= 21
                && state.is_none_or(|s| s.apps == 0)
                && !history.clone().any(|s| s.apps > 0);
            let struggling = state.is_some_and(|s| s.apps >= 5 && s.rating_sum > 0.0 && s.rating_sum / f32::from(s.apps) < 6.25);
            let returning = injuries.get(&p.id).is_some_and(|e| {
                state.is_some_and(|s| s.injury_days == 0 && returning(e.days, e.date.days_until(career.date), s.last_match.is_some_and(|d| d > e.date)))
            });
            if favourite || resented || former || academy_debut || returning || struggling {
                players.push(Familiar { id: p.id, name: p.person.display_name(), favourite, academy_debut, returning, struggling, former, resented });
            }
        }
        let sentiment =
            if club == career.club_id { ((i16::from(culture.sentiment) + i16::from(career.kickfeed.fan_mood)) / 2) as i8 } else { culture.sentiment };
        Self {
            loyalty: fans.loyalty,
            passion: fans.passion,
            patience: fans.patience,
            organised: !culture.groups.is_empty() || culture.hardcore_pct >= 20,
            confidence: culture.confidence,
            sentiment,
            credit: credit_in_the_bank(career, club),
            board_grievance: board.clamp(0, 100) as u8,
            players,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn applaud_only_a_first_appearance_after_a_real_layoff() {
        assert!(returning(45, 49, false));
        assert!(!returning(45, 40, false));
        assert!(!returning(45, 49, true));
        assert!(!returning(3, 5, false));
        assert!(!returning(45, 99, false));
    }
}
