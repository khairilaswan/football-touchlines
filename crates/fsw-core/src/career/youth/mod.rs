//! Youth and reserve football for every club: the world's youth
//! competitions (Premier League 2, the U18 Premier League, Primavera, the
//! UEFA Youth League and the rest) with real fixtures, tables, knockouts and
//! a stat line for every player who plays, national youth teams, and B
//! teams.
//!
//! Matches use the instant model (`matchsim::quick`), like every senior
//! match nobody is watching. Each club's side is picked from its own
//! players by the competition's age rules; clubs too thin to field a side
//! take on trialists, named like their nation's players.

pub mod formats;
pub mod national;
pub mod page;
pub mod play;
pub mod schedule;
pub mod squads;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{Career, StatLine};
use crate::date::Date;
use crate::model::{Id, World, YouthCompetition};
use crate::pack::Pack;

/// Every club's youth and reserve season.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Youth {
    /// The season the competitions below are for (0 before the first).
    #[serde(default)]
    pub year: i32,
    #[serde(default)]
    pub comps: Vec<CompState>,
    #[serde(default)]
    pub fixtures: Vec<YFixture>,
    #[serde(default)]
    pub next_id: u32,
    /// Player numbers this season, by competition then player.
    #[serde(default)]
    pub stats: BTreeMap<Id, BTreeMap<Id, StatLine>>,
    /// Players on trial at a club for this season (thin academies).
    #[serde(default)]
    pub trialists: BTreeSet<Id>,
    /// B teams by parent club, found at the start of each season.
    #[serde(default)]
    pub b_teams: BTreeMap<Id, Id>,
    /// Whether the staff move players between the user's club and its B
    /// team (the manager does it by hand when off).
    #[serde(default)]
    pub b_auto: bool,
    /// Winners of every youth competition, every season.
    #[serde(default)]
    pub honours: Vec<Honour>,
    /// Finished youth seasons by player.
    #[serde(default)]
    pub history: BTreeMap<Id, Vec<YouthSeason>>,
    /// National youth teams.
    #[serde(default)]
    pub national: national::National,
}

/// One competition's season.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CompState {
    pub id: Id,
    pub name: String,
    /// "u18" to "u23".
    pub age: String,
    /// "reserve" or "youth".
    pub tier: String,
    pub nation: String,
    /// League phase tables: one, or a regional group each.
    pub groups: Vec<(String, Vec<Id>)>,
    /// "league", "knockout" or "done". The UEFA Youth League also has
    /// "waiting" (for the Champions League draw).
    pub stage: String,
    #[serde(default)]
    pub rounds: Vec<KoRound>,
    #[serde(default)]
    pub winner: Option<Id>,
    #[serde(default)]
    pub runner_up: Option<Id>,
    /// Day of the week its league matches are played (0 Monday).
    #[serde(default)]
    pub weekday: u8,
    /// Clubs into the knockouts (top N, or of each group).
    #[serde(default)]
    pub playoff: u8,
    #[serde(default)]
    pub final_four: bool,
    /// A named special format ("uefa_youth_league"), or empty.
    #[serde(default)]
    pub style: String,
    /// The UEFA Youth League's domestic champions path: clubs still in it.
    #[serde(default)]
    pub path: Vec<Id>,
}

/// A knockout round.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct KoRound {
    pub key: String,
    pub name: String,
    /// Home (first leg) then away.
    pub ties: Vec<(Id, Id)>,
    /// 1 or 2.
    pub legs: u8,
    pub dates: Vec<Date>,
    #[serde(default)]
    pub winners: Vec<Option<Id>>,
    /// Clubs that skip this round (byes), carried to the next.
    #[serde(default)]
    pub byes: Vec<Id>,
}

/// A youth match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct YFixture {
    pub id: u32,
    pub comp: Id,
    /// "league" or a knockout round key.
    pub stage: String,
    /// League phase group (index into `CompState::groups`).
    #[serde(default)]
    pub group: u8,
    /// Matchday in the league phase.
    #[serde(default)]
    pub round: u16,
    /// Tie in a knockout round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie: Option<u16>,
    /// 1 or 2 for a two-legged tie, 0 for one match.
    #[serde(default)]
    pub leg: u8,
    pub date: Date,
    pub home: Id,
    pub away: Id,
    #[serde(default)]
    pub neutral: bool,
    #[serde(default)]
    pub knockout: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<YResult>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct YResult {
    pub home: u8,
    pub away: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penalties: Option<(u8, u8)>,
    #[serde(default)]
    pub extra_time: bool,
    /// Scorers: side (0 home), player, minute.
    #[serde(default)]
    pub goals: Vec<(u8, Id, u16)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Honour {
    pub year: i32,
    pub competition: Id,
    pub name: String,
    pub winner: Id,
    #[serde(default)]
    pub runner_up: Option<Id>,
}

/// A player's season in one youth competition.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct YouthSeason {
    pub year: i32,
    pub competition: Id,
    pub club_id: Id,
    pub apps: u16,
    pub minutes: u32,
    pub goals: u16,
    pub assists: u16,
    pub average_rating: Option<f32>,
}

/// A table row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub club_id: Id,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub points: u16,
}

impl Row {
    pub fn gd(&self) -> i32 {
        i32::from(self.goals_for) - i32::from(self.goals_against)
    }
}

impl Youth {
    pub fn comp(&self, id: Id) -> Option<&CompState> {
        self.comps.iter().find(|c| c.id == id)
    }

    /// The league phase table of a group.
    pub fn table(&self, comp: Id, group: u8) -> Vec<Row> {
        let Some(c) = self.comp(comp) else { return Vec::new() };
        let Some((_, clubs)) = c.groups.get(usize::from(group)) else { return Vec::new() };
        let mut rows: BTreeMap<Id, Row> = clubs.iter().map(|&id| (id, Row { club_id: id, ..Default::default() })).collect();
        for f in self.fixtures.iter().filter(|f| f.comp == comp && f.stage == "league" && f.group == group) {
            let Some(r) = &f.result else { continue };
            for (club, gf, ga) in [(f.home, r.home, r.away), (f.away, r.away, r.home)] {
                let row = rows.entry(club).or_insert_with(|| Row { club_id: club, ..Default::default() });
                row.played += 1;
                row.goals_for += u16::from(gf);
                row.goals_against += u16::from(ga);
                match gf.cmp(&ga) {
                    std::cmp::Ordering::Greater => {
                        row.won += 1;
                        row.points += 3;
                    }
                    std::cmp::Ordering::Equal => {
                        row.drawn += 1;
                        row.points += 1;
                    }
                    std::cmp::Ordering::Less => row.lost += 1,
                }
            }
        }
        let mut out: Vec<Row> = rows.into_values().collect();
        out.sort_by(|a, b| b.points.cmp(&a.points).then(b.gd().cmp(&a.gd())).then(b.goals_for.cmp(&a.goals_for)).then(a.club_id.cmp(&b.club_id)));
        out
    }

    /// The competitions a club plays in this season, of one squad tier
    /// ("youth", "reserve") or any ("").
    pub fn comps_of(&self, club: Id, tier: &str) -> Vec<&CompState> {
        self.comps
            .iter()
            .filter(|c| tier.is_empty() || c.tier == tier)
            .filter(|c| c.groups.iter().any(|(_, g)| g.contains(&club)) || c.rounds.iter().any(|r| r.ties.iter().any(|t| t.0 == club || t.1 == club)))
            .collect()
    }

    /// The domestic league (not the continental cup) a club plays in, for a
    /// squad tier.
    pub fn league_of(&self, world: &World, club: Id, tier: &str) -> Option<&CompState> {
        let nation = world.club(club).map(|c| c.nation.as_str()).unwrap_or("");
        self.comps_of(club, tier).into_iter().find(|c| c.nation == nation)
    }

    /// Youth minutes this season, weighted as match experience: U18 and
    /// U19 minutes count a little over half a senior minute, reserve
    /// minutes about three quarters (as the academy has always counted
    /// them).
    pub fn credit_minutes(&self, player: Id) -> u32 {
        let mut total = 0.0;
        for (comp, lines) in &self.stats {
            let Some(line) = lines.get(&player) else { continue };
            let w = if self.comp(*comp).is_some_and(|c| c.tier == "youth") { 0.55 } else { 0.72 };
            total += f64::from(line.minutes) * w;
        }
        total as u32
    }

    pub fn is_trialist(&self, player: Id) -> bool {
        self.trialists.contains(&player)
    }
}

/// A competition's world record.
pub fn record(world: &World, id: Id) -> Option<&YouthCompetition> {
    world.youth_competitions.iter().find(|y| y.id == id)
}

/// Whether the career club plays in a real league of this squad tier
/// ("youth" for the U18 side, "reserve" for the U21 side), so the academy's
/// own divisional rounds step aside.
pub fn runs_for(world: &World, career: &Career, tier: &str) -> bool {
    career.youth.year == career.season.year && career.youth.league_of(world, career.club_id, tier).is_some()
}

/// Whether the career club is in the UEFA Youth League this season.
pub fn in_continental(career: &Career) -> bool {
    career.youth.year == career.season.year
        && career.youth.comps.iter().any(|c| c.style == "uefa_youth_league" && (c.groups.iter().any(|(_, g)| g.contains(&career.club_id)) || c.path.contains(&career.club_id)))
}

/// Daily: starts the youth season, plays today's matches and moves every
/// competition on.
pub fn daily(world: &mut World, career: &mut Career, pack: &Pack) {
    if career.youth.year != career.season.year {
        start_season(world, career, pack);
    }
    if career.youth.year == career.season.year {
        formats::continental_draws(world, career, pack);
        play::play_today(world, career);
        progress(world, career);
    }
    national::daily(world, career);
    crate::career::bteams::daily(world, career);
}

/// Archives last season, renews trials and sets up every competition with
/// its fixtures.
pub fn start_season(world: &mut World, career: &mut Career, pack: &Pack) {
    archive(world, career);
    formats::upgrade(world);
    formats::fill_gaps(world);
    refresh_entrants(world, &career.season);
    squads::end_trials(world, career);
    career.youth.b_teams = crate::career::bteams::pairs(world);
    let year = career.season.year;
    career.youth.year = year;
    career.youth.comps.clear();
    career.youth.fixtures.clear();
    career.youth.stats.clear();
    let comps: Vec<YouthCompetition> = world.youth_competitions.clone();
    let today = career.date;
    let mut rng = crate::rng::Rng::new(career.seed).fork(&format!("youth-season-{year}"));
    let mut trial_clubs: Vec<(Id, Id)> = Vec::new();
    for y in &comps {
        if !playable(world, y) {
            continue;
        }
        if y.format.style == "uefa_youth_league" {
            career.youth.comps.push(formats::uyl_state(y));
            continue;
        }
        if y.kind == "cup" {
            // Continental youth cups other than the UEFA Youth League sit
            // in another confederation (their senior cup is set aside).
            continue;
        }
        let entrants: Vec<Id> = y.entrants.iter().map(|e| e.club_id).filter(|c| world.club(*c).is_some()).collect();
        if entrants.len() < 2 {
            continue;
        }
        trial_clubs.extend(entrants.iter().map(|&c| (c, y.id)));
        let state = schedule::league(world, career, y, &entrants, today, &mut rng);
        career.youth.comps.push(state);
    }
    squads::top_up(world, career, pack, &trial_clubs);
}

/// A youth competition runs when its parent competition does (a youth cup
/// of a continental competition set aside for this world does not).
fn playable(world: &World, y: &YouthCompetition) -> bool {
    match y.parent_competition_id.and_then(|c| world.competition(c)) {
        Some(parent) if y.kind == "cup" => parent.cup_style.is_some(),
        _ => true,
    }
}

/// Reserve leagues that follow their senior league take its clubs.
fn refresh_entrants(world: &mut World, season: &super::Season) {
    for i in 0..world.youth_competitions.len() {
        let y = &world.youth_competitions[i];
        if !y.follows_parent {
            continue;
        }
        let Some(parent) = y.parent_competition_id else { continue };
        let clubs: Vec<Id> = match season.leagues.get(&parent) {
            Some(list) if !list.is_empty() => list.clone(),
            _ => world.clubs.iter().filter(|c| c.competition_id == parent).map(|c| c.id).collect(),
        };
        if clubs.len() < 2 {
            continue;
        }
        let tier = world.youth_competitions[i].squad_tier.clone();
        world.youth_competitions[i].entrants = clubs.into_iter().filter(|c| !world.club(*c).is_some_and(|k| k.is_reserve_team())).map(|club_id| crate::model::YouthEntrant { club_id, squad_tier: tier.clone() }).collect();
    }
}

/// Moves on every competition whose round is over.
fn progress(world: &World, career: &mut Career) {
    for i in 0..career.youth.comps.len() {
        let id = career.youth.comps[i].id;
        let pending = |stage: &str| career.youth.fixtures.iter().any(|f| f.comp == id && f.stage == stage && f.result.is_none());
        let stage = career.youth.comps[i].stage.clone();
        match stage.as_str() {
            "league" => {
                let any = career.youth.fixtures.iter().any(|f| f.comp == id && f.stage == "league");
                if any && !pending("league") {
                    schedule::after_league(world, career, i);
                }
            }
            "knockout" => {
                let Some(last) = career.youth.comps[i].rounds.last().map(|r| r.key.clone()) else { continue };
                let played = career.youth.fixtures.iter().any(|f| f.comp == id && f.stage == last);
                if played && !pending(&last) {
                    schedule::after_round(world, career, i);
                }
            }
            "path" => formats::after_path_round(world, career, i),
            _ => {}
        }
    }
}

/// Crowns a competition's winner.
pub(crate) fn crown(world: &World, career: &mut Career, i: usize, winner: Id, runner_up: Option<Id>) {
    let year = career.youth.year;
    let c = &mut career.youth.comps[i];
    c.stage = "done".into();
    c.winner = Some(winner);
    c.runner_up = runner_up;
    let (id, name) = (c.id, c.name.clone());
    career.youth.honours.push(Honour { year, competition: id, name: name.clone(), winner, runner_up });
    let club = career.club_id;
    let wname = world.club(winner).map(|c| c.name.clone()).unwrap_or_default();
    if career.seat.at_club() {
        if winner == club {
            career.message("Head of youth", &format!("{name} champions!"), format!("We have won the {name}. A proud day for the academy."));
        } else if runner_up == Some(club) {
            career.message("Head of youth", &format!("{name}: runners-up"), format!("We finished runners-up in the {name}. {wname} took the title."));
        }
    }
    // The academy's honours list keeps every youth title the club wins.
    if winner == club {
        career.extra.develop.honours.push(crate::career::extra::develop::YouthHonour {
            year,
            competition: name,
            winner: wname,
            note: "Champions".into(),
        });
    }
}

/// Moves last season's numbers into each player's youth history.
fn archive(world: &World, career: &mut Career) {
    let year = career.youth.year;
    if year == 0 {
        return;
    }
    // Leagues that never reached their end are settled on the table.
    for i in 0..career.youth.comps.len() {
        if career.youth.comps[i].stage != "done" && career.youth.comps[i].winner.is_none() && career.youth.comps[i].groups.len() == 1 {
            let id = career.youth.comps[i].id;
            let table = career.youth.table(id, 0);
            if let Some(top) = table.first().filter(|r| r.played > 0) {
                let second = table.get(1).map(|r| r.club_id);
                crown(world, career, i, top.club_id, second);
            }
        }
    }
    let stats = std::mem::take(&mut career.youth.stats);
    for (comp, lines) in stats {
        for (player, s) in lines {
            if s.apps == 0 {
                continue;
            }
            career.youth.history.entry(player).or_default().push(YouthSeason {
                year,
                competition: comp,
                club_id: s.club_id,
                apps: s.apps,
                minutes: s.minutes,
                goals: s.goals,
                assists: s.assists,
                average_rating: (s.apps > 0).then(|| s.rating_sum / f32::from(s.apps)),
            });
        }
    }
    // Only players still in the world keep a history.
    let alive: BTreeSet<Id> = world.players.iter().map(|p| p.id).collect();
    career.youth.history.retain(|id, _| alive.contains(id));
}

/// The name a club's side goes by in a youth competition ("Arsenal U21").
pub fn side_name(world: &World, club: Id, age: &str) -> String {
    let base = world.club(club).map(|c| c.short_name.clone()).unwrap_or_default();
    format!("{base} {}", age.to_ascii_uppercase())
}
