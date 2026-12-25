//! The old two-competition continental format, kept so a season saved under
//! way finishes as it started; new seasons use [`super::euro`].
//!
//! Two competitions (levels 1 and 2) take sixteen clubs each from the top
//! divisions of every nation: four groups of four play home and away, the
//! top two of each group go into two-legged quarter-finals and semi-finals,
//! and a one-off final is played at a host nation's national stadium. The
//! holders of the two meet in a super cup in August.

use serde::{Deserialize, Serialize};

use super::{news, Career, Fixture, FixtureKind, TableRow};
use crate::date::Date;
use crate::model::{Competition, Id, World};
use crate::rng::Rng;

pub const GROUPS: usize = 4;
pub const GROUP_SIZE: usize = 4;
/// Fixture rounds 1 to 6 are the group matchdays.
pub const GROUP_ROUNDS: u16 = 6;

/// One knockout round: two legs, or a one-off final.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KnockoutRound {
    pub name: String,
    /// One date for a one-off match, two for a two-legged tie.
    pub dates: Vec<Date>,
    /// Fixture round number of the first (or only) match.
    pub round: u16,
    /// (first-leg home, second-leg home), or (home, away) for a one-off.
    pub ties: Vec<(Id, Id)>,
    pub drawn: bool,
}

impl KnockoutRound {
    pub fn two_legged(&self) -> bool {
        self.dates.len() == 2
    }
}

/// A continental competition this season.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContinentalState {
    pub competition_id: Id,
    /// Qualified clubs, strongest first.
    pub clubs: Vec<Id>,
    pub groups: Vec<Vec<Id>>,
    pub group_dates: Vec<Date>,
    pub rounds: Vec<KnockoutRound>,
    /// Nation whose national stadium hosts the final.
    pub host: String,
    pub winner: Option<Id>,
    pub runner_up: Option<Id>,
}

/// The continental competitions, senior first.
pub fn competitions(world: &World) -> Vec<&Competition> {
    let mut out: Vec<&Competition> = world.competitions.iter().filter(|c| c.is_continental()).collect();
    out.sort_by_key(|c| (c.level, c.id));
    out
}

#[allow(clippy::too_many_arguments)]
fn add_fixture(career: &mut Career, comp: Id, round: u16, name: String, date: Date, home: Id, away: Id, leg: u8, knockout: bool, venue: Option<String>) {
    career.season.fixtures.push(Fixture {
        id: career.next_fixture_id,
        competition_id: comp,
        kind: FixtureKind::Cup,
        round,
        round_name: name,
        date,
        home,
        away,
        neutral: venue.is_some(),
        knockout,
        result: None,
        leg,
        venue,
        // European nights.
        kickoff: 20 * 60,
        televised: false,
    });
    career.next_fixture_id += 1;
}

/// A group's table: points, goal difference, goals scored.
pub fn group_table(career: &Career, state: &ContinentalState, group: usize) -> Vec<TableRow> {
    let clubs = &state.groups[group];
    let played = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.competition_id == state.competition_id && f.round <= GROUP_ROUNDS && clubs.contains(&f.home) && clubs.contains(&f.away));
    super::table_from(played, clubs)
}

/// The winner of a tie once it is decided.
fn tie_winner(career: &Career, comp: Id, round: &KnockoutRound, tie: (Id, Id)) -> Option<Id> {
    let fixtures = &career.season.fixtures;
    if round.two_legged() {
        let second = fixtures.iter().find(|f| f.competition_id == comp && f.round == round.round + 1 && f.home == tie.1 && f.away == tie.0)?;
        let r = second.result.as_ref()?;
        let (h, a) = second.aggregate(fixtures)?;
        Some(match h.cmp(&a) {
            std::cmp::Ordering::Greater => second.home,
            std::cmp::Ordering::Less => second.away,
            std::cmp::Ordering::Equal => match r.penalties {
                Some((ph, pa)) if pa > ph => second.away,
                _ => second.home,
            },
        })
    } else {
        let f = fixtures.iter().find(|f| f.competition_id == comp && f.round == round.round && f.home == tie.0 && f.away == tie.1)?;
        let r = f.result.as_ref()?;
        Some(if r.winner() == Some(1) { f.away } else { f.home })
    }
}

fn round_winners(career: &Career, comp: Id, round: &KnockoutRound) -> Option<Vec<Id>> {
    round.ties.iter().map(|&t| tie_winner(career, comp, round, t)).collect()
}

/// Quarter-final pairs: each group runner-up away first against a group
/// winner from another group (and another nation when possible).
fn quarter_pairs(world: &World, winners: &[Id], runners: &[Id], rng: &mut Rng) -> Vec<(Id, Id)> {
    let nation = |id: Id| world.club_nation(id).to_string();
    let mut best: Option<(usize, Vec<(Id, Id)>)> = None;
    for _ in 0..300 {
        let mut order: Vec<usize> = (0..winners.len()).collect();
        rng.shuffle(&mut order);
        // A winner may not meet the runner-up of its own group.
        if order.iter().enumerate().any(|(gi, &wi)| gi == wi) {
            continue;
        }
        let clashes = order.iter().enumerate().filter(|(gi, &wi)| nation(runners[*gi]) == nation(winners[wi])).count();
        let pairs: Vec<(Id, Id)> = order.iter().enumerate().map(|(gi, &wi)| (runners[gi], winners[wi])).collect();
        if best.as_ref().is_none_or(|(c, _)| clashes < *c) {
            best = Some((clashes, pairs));
        }
        if clashes == 0 {
            break;
        }
    }
    best.map(|(_, p)| p).unwrap_or_else(|| runners.iter().copied().zip(winners.iter().rev().copied()).collect())
}

/// Draws knockout rounds once the previous stage is complete and records
/// the winner after the final. Called every day before and after the
/// day's matches.
pub(crate) fn run(world: &World, career: &mut Career) {
    for si in 0..career.season.continental.len() {
        let state = career.season.continental[si].clone();
        if state.winner.is_some() {
            continue;
        }
        let comp = state.competition_id;
        let Some(ri) = state.rounds.iter().position(|r| !r.drawn) else {
            // The final is drawn: record the winner when it has been played.
            let last = state.rounds.last().unwrap();
            if let Some(&tie) = last.ties.first() {
                if let Some(w) = tie_winner(career, comp, last, tie) {
                    let st = &mut career.season.continental[si];
                    st.winner = Some(w);
                    st.runner_up = Some(if w == tie.0 { tie.1 } else { tie.0 });
                }
            }
            continue;
        };
        // The field for this round, once the stage before it is over.
        let field: Vec<Id> = if ri == 0 {
            let done = career.season.fixtures.iter().filter(|f| f.competition_id == comp && f.round <= GROUP_ROUNDS).all(|f| f.result.is_some());
            if !done {
                continue;
            }
            let tables: Vec<Vec<TableRow>> = (0..state.groups.len()).map(|g| group_table(career, &state, g)).collect();
            let winners: Vec<Id> = tables.iter().map(|t| t[0].club_id).collect();
            let runners: Vec<Id> = tables.iter().map(|t| t[1].club_id).collect();
            winners.into_iter().chain(runners).collect()
        } else {
            match round_winners(career, comp, &state.rounds[ri - 1]) {
                Some(w) => w,
                None => continue,
            }
        };
        let mut rng = career.rng(&format!("continental-draw-{comp}-{ri}"));
        let round = state.rounds[ri].clone();
        let ties: Vec<(Id, Id)> = if ri == 0 {
            let half = field.len() / 2;
            quarter_pairs(world, &field[..half], &field[half..], &mut rng)
        } else {
            let mut f = field.clone();
            rng.shuffle(&mut f);
            f.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0], c[1])).collect()
        };
        let comp_name = world.competition(comp).map(|c| c.name.clone()).unwrap_or_default();
        let first_name = if round.two_legged() { format!("{}, first leg", round.name) } else { round.name.clone() };
        for &(a, b) in &ties {
            if round.two_legged() {
                add_fixture(career, comp, round.round, first_name.clone(), round.dates[0], a, b, 1, false, None);
                add_fixture(career, comp, round.round + 1, format!("{}, second leg", round.name), round.dates[1], b, a, 2, true, None);
            } else {
                let venue = Some(world.national_stadium(&state.host));
                add_fixture(career, comp, round.round, round.name.clone(), round.dates[0], a, b, 0, true, venue);
            }
        }
        let st = &mut career.season.continental[si];
        st.rounds[ri].ties = ties.clone();
        st.rounds[ri].drawn = true;
        super::notify_draw(world, career, comp, &first_name);
        let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
        let list: Vec<String> = ties.iter().map(|&(a, b)| format!("{} v {}", name(a), name(b))).collect();
        let clubs: Vec<Id> = ties.iter().flat_map(|&(a, b)| [a, b]).collect();
        if !clubs.contains(&career.club_id) {
            news::draw(
                career,
                format!("{comp_name} {} draw", round.name.to_lowercase()),
                format!("{comp_name} {}: {}.", round.name.to_lowercase(), list.join("; ")),
                clubs,
            );
        }
    }
}

/// Whether a club is still in a continental competition.
pub fn still_in(career: &Career, st: &ContinentalState, club: Id) -> bool {
    if !st.clubs.contains(&club) || st.winner.is_some() {
        return false;
    }
    let comp = st.competition_id;
    if career.season.fixtures.iter().any(|f| f.competition_id == comp && f.result.is_none() && (f.home == club || f.away == club)) {
        return true;
    }
    match st.rounds.iter().rposition(|r| r.drawn) {
        None => st.groups.iter().position(|g| g.contains(&club)).is_some_and(|g| group_table(career, st, g).iter().take(2).any(|r| r.club_id == club)),
        Some(ri) => {
            let round = &st.rounds[ri];
            round.ties.iter().find(|t| t.0 == club || t.1 == club).is_some_and(|&t| tie_winner(career, comp, round, t) == Some(club))
        }
    }
}

/// The winners of this season's continental competitions.
pub(crate) fn winners(career: &Career) -> Vec<(Id, Id)> {
    career.season.continental.iter().filter_map(|s| s.winner.map(|w| (s.competition_id, w))).collect()
}

