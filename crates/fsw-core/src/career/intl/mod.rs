//! International football: national teams, the international windows, the
//! Euro Nations Series, Euro Crown and Globe Cup with their qualifying and
//! play-offs, the other continents' crowns, and friendlies. Real formats; only the names are the game's.
//!
//! National teams are not clubs: their fixtures live here, apart from the
//! club season, and are played with the same match engine (the quick model,
//! like every match nobody is watching). National head coaches pick the
//! squads; called-up players are away from their clubs for the window.

pub mod comps;
pub mod crowns;
pub mod data;
pub mod job;
pub mod page;
pub mod play;
pub mod setup;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::calendar::{FixtureResult, SeasonDates};
use super::Career;
use crate::date::Date;
use crate::model::{Id, World};
use crate::pack::Pack;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Intl {
    /// Set up for this career (teams, rankings, the first editions).
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub teams: BTreeMap<String, Team>,
    #[serde(default)]
    pub fixtures: Vec<IntlFixture>,
    #[serde(default)]
    pub editions: Vec<Edition>,
    #[serde(default)]
    pub next_id: u32,
    /// Players away with their national team: from, until, nation.
    #[serde(default)]
    pub away: BTreeMap<Id, (Date, Date, String)>,
    /// What the player's club asked of national coaches, by player and window.
    #[serde(default)]
    pub requests: Vec<Request>,
    /// Scheduled steps already taken ("ens-2026", "draw-2028"...).
    #[serde(default)]
    pub done: Vec<String>,
    /// National team currently managed by the player (dual-management alongside club job).
    #[serde(default)]
    pub user_nation: Option<String>,
    /// The player's national job: contract, the FA's confidence, targets,
    /// the national tactic. Set whenever `user_nation` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<job::Job>,
    /// National posts with no head coach, and the day each fell vacant.
    #[serde(default)]
    pub vacant: BTreeMap<String, Date>,
    /// What happened to national head coaches, newest last ("France part
    /// company with ..."), for the International page.
    #[serde(default)]
    pub coach_news: Vec<(Date, String)>,
    /// National jobs the player has held.
    #[serde(default)]
    pub past: Vec<job::PastJob>,
    /// Each finals tournament's nations by ranking when its groups were
    /// drawn: the seeding the FA judge targets by.
    #[serde(default)]
    pub seeding: BTreeMap<String, Vec<String>>,
    /// Stand-ins for nations whose league is not in this world: the
    /// players they would pick from the leagues they really play in. Kept
    /// out of the world (no club, no market), filling only the places in a
    /// match-day squad its real players cannot (`setup::supply`).
    #[serde(default)]
    pub stand_ins: BTreeMap<String, Vec<crate::model::Player>>,
    /// Competitive international matches still to sit out, by player id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bans: BTreeMap<Id, u8>,
    /// Yellow cards accumulated in competitive international editions,
    /// keyed by `(edition_key, player_id)`. Saved as a list (see
    /// `yellows_as_list`), because a save's JSON can't use a pair as a key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "yellows_as_list")]
    pub yellows: BTreeMap<(String, Id), u8>,
    /// Compact per-player telemetry for international fixtures simulated on the
    /// full 2D engine, keyed by `IntlFixture::id`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tracked: BTreeMap<u32, crate::career::calendar::TrackedMatch>,
}

/// JSON object keys must be text, so the `(edition, player)` yellow card map
/// is stored as a list of `[edition, player, cards]` entries.
mod yellows_as_list {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::model::Id;

    pub fn serialize<S: Serializer>(map: &BTreeMap<(String, Id), u8>, s: S) -> Result<S::Ok, S::Error> {
        let list: Vec<(&str, Id, u8)> = map.iter().map(|((edition, player), n)| (edition.as_str(), *player, *n)).collect();
        list.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<(String, Id), u8>, D::Error> {
        let list: Vec<(String, Id, u8)> = Vec::deserialize(d)?;
        Ok(list.into_iter().map(|(edition, player, n)| ((edition, player), n)).collect())
    }
}

impl Intl {
    /// Whether `id` is suspended for the next competitive international match.
    pub fn is_banned(&self, id: Id) -> bool {
        self.bans_left(id) > 0
    }

    /// Competitive international matches still to sit out for `id`.
    pub fn bans_left(&self, id: Id) -> u8 {
        self.bans.get(&id).copied().unwrap_or(0)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Team {
    /// World ranking points (Elo, as the real ranking).
    pub points: f32,
    /// The squad for the current or next window.
    #[serde(default)]
    pub squad: Vec<Id>,
    /// The first match day that squad is for.
    #[serde(default)]
    pub squad_for: Option<Date>,
    /// Euro Nations Series league: 1 A, 2 B, 3 C, 4 D (0 outside Europe).
    #[serde(default)]
    pub league: u8,
    #[serde(default)]
    pub played: u16,
    #[serde(default)]
    pub won: u16,
    #[serde(default)]
    pub drawn: u16,
    #[serde(default)]
    pub lost: u16,
    #[serde(default)]
    pub goals_for: u16,
    #[serde(default)]
    pub goals_against: u16,
    /// Out of the current tournament on this date.
    #[serde(default)]
    pub out_on: Option<Date>,
    /// Earlier squads' players, for "dropped" moods and loyalty.
    #[serde(default)]
    pub regulars: Vec<Id>,
    /// The nation's footballing strength when international football began
    /// (about the ability of its fifth-best player): the level its player
    /// supply is kept at. 0 on older saves until first needed.
    #[serde(default)]
    pub base: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IntlFixture {
    pub id: u32,
    /// Edition key ("ens-2026", "euro_crown-2028", "friendly").
    pub edition: String,
    /// Stage key inside the edition ("groups", "qf", "final").
    pub stage: String,
    /// "League A, Group 2, Matchday 3", "Quarter-final, 1st leg".
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie: Option<u16>,
    pub date: Date,
    pub home: String,
    pub away: String,
    #[serde(default)]
    pub neutral: bool,
    #[serde(default)]
    pub venue: String,
    #[serde(default)]
    pub knockout: bool,
    /// 1 or 2 for a two-legged tie, 0 for a single match.
    #[serde(default)]
    pub leg: u8,
    /// How much it counts in the ranking (5 friendly to 60 tournament knockout).
    #[serde(default)]
    pub weight: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<FixtureResult>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Group {
    pub name: String,
    pub teams: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Tie {
    pub label: String,
    pub a: String,
    pub b: String,
    /// 1 single match, 2 home and away.
    pub legs: u8,
    #[serde(default)]
    pub winner: Option<String>,
    /// Euro Nations Series play-offs: the leagues the winner and the loser
    /// play in next time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stakes: Option<(u8, u8)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Stage {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub ties: Vec<Tie>,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Edition {
    /// "ens-2026", "euro_crown_q-2028", "globe_cup-2030".
    pub key: String,
    /// Competition key (see `setup::COMPETITIONS`).
    pub comp: String,
    /// "Euro Nations Series 2026-27", "Globe Cup 2030".
    pub name: String,
    /// The tournament year it leads to (qualifying), or its own year.
    pub year: i32,
    #[serde(default)]
    pub hosts: Vec<String>,
    #[serde(default)]
    pub stages: Vec<Stage>,
    /// Through to the finals (qualifying) or the winners' places.
    #[serde(default)]
    pub qualified: Vec<String>,
    /// On to a play-off.
    #[serde(default)]
    pub playoff: Vec<String>,
    #[serde(default)]
    pub winner: Option<String>,
    #[serde(default)]
    pub runner_up: Option<String>,
    #[serde(default)]
    pub done: bool,
    /// Euro Nations Series: each nation's league for the next edition.
    #[serde(default)]
    pub next_league: BTreeMap<String, u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Request {
    pub player: Id,
    pub window: Date,
    pub agreed: bool,
}

impl Edition {
    pub fn stage(&self, key: &str) -> Option<&Stage> {
        self.stages.iter().find(|s| s.key == key)
    }
}

impl Intl {
    pub fn edition(&self, key: &str) -> Option<&Edition> {
        self.editions.iter().find(|e| e.key == key)
    }

    pub fn fixture(&self, id: u32) -> Option<&IntlFixture> {
        self.fixtures.iter().find(|f| f.id == id)
    }

    /// Whether a player is away with his national team today.
    pub fn is_away(&self, id: Id, today: Date) -> bool {
        self.away.get(&id).is_some_and(|(from, until, _)| *from <= today && today <= *until)
    }

    pub fn points(&self, code: &str) -> f32 {
        self.teams.get(code).map(|t| t.points).unwrap_or(1000.0)
    }

    /// Nation codes by ranking, best first.
    pub fn ranked(&self) -> Vec<String> {
        let mut v: Vec<(&String, f32)> = self.teams.iter().map(|(c, t)| (c, t.points)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        v.into_iter().map(|(c, _)| c.clone()).collect()
    }

    pub fn rank_of(&self, code: &str) -> usize {
        self.ranked().iter().position(|c| c == code).map(|i| i + 1).unwrap_or(999)
    }
}

/// One international window in a calendar year: its two match days.
pub fn window(year: i32, month: u8) -> [Date; 2] {
    let (season, idx) = match month {
        9 => (year, 0),
        10 => (year, 1),
        11 => (year, 2),
        3 => (year - 1, 3),
        _ => (year - 1, 4),
    };
    SeasonDates::new(season).windows[idx]
}

/// Every window of a calendar year, in date order (March, June,
/// September, October, November).
pub fn windows_of(year: i32) -> Vec<[Date; 2]> {
    [3u8, 6, 9, 10, 11].iter().map(|&m| window(year, m)).collect()
}

/// A tournament year's kind: Euro Crown in years divisible by four, the
/// Globe Cup two years later.
pub fn tournament_of(year: i32) -> Option<&'static str> {
    if year % 2 != 0 {
        None
    } else if year % 4 == 0 {
        Some("euro_crown")
    } else {
        Some("globe_cup")
    }
}

/// A row of a group table.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Row {
    pub code: String,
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
    /// Points, goal difference and goals per game, for comparing teams in
    /// groups of different sizes.
    pub fn per_game(&self) -> (f32, f32, f32) {
        let g = f32::from(self.played.max(1));
        (f32::from(self.points) / g, self.gd() as f32 / g, f32::from(self.goals_for) / g)
    }
}

/// A group's table: points, goal difference, goals scored, then ranking.
pub fn table(intl: &Intl, edition: &str, stage: &str, group: u8, teams: &[String]) -> Vec<Row> {
    let mut rows: Vec<Row> = teams.iter().map(|c| Row { code: c.clone(), ..Default::default() }).collect();
    for f in intl.fixtures.iter().filter(|f| f.edition == edition && f.stage == stage && f.group == Some(group)) {
        let Some(r) = &f.result else { continue };
        for (code, gf, ga) in [(&f.home, r.home_goals, r.away_goals), (&f.away, r.away_goals, r.home_goals)] {
            if let Some(row) = rows.iter_mut().find(|x| &x.code == code) {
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
    }
    rows.sort_by(|a, b| {
        b.points.cmp(&a.points).then(b.gd().cmp(&a.gd())).then(b.goals_for.cmp(&a.goals_for)).then(intl.points(&b.code).total_cmp(&intl.points(&a.code)))
    });
    rows
}

/// A double round robin by the circle method: rounds of (home, away); an
/// odd group rests one team each round.
pub fn round_robin(teams: &[String], double: bool) -> Vec<Vec<(String, String)>> {
    let mut v: Vec<Option<String>> = teams.iter().cloned().map(Some).collect();
    if v.len() % 2 == 1 {
        v.push(None);
    }
    let n = v.len();
    if n < 2 {
        return Vec::new();
    }
    let mut rounds = Vec::new();
    for r in 0..n - 1 {
        let mut round = Vec::new();
        for i in 0..n / 2 {
            let (a, b) = (&v[i], &v[n - 1 - i]);
            if let (Some(a), Some(b)) = (a, b) {
                if (r + i) % 2 == 0 {
                    round.push((a.clone(), b.clone()));
                } else {
                    round.push((b.clone(), a.clone()));
                }
            }
        }
        rounds.push(round);
        let last = v.pop().unwrap();
        v.insert(1, last);
    }
    if double {
        let back: Vec<Vec<(String, String)>> = rounds.iter().map(|r| r.iter().map(|(h, a)| (a.clone(), h.clone())).collect()).collect();
        rounds.extend(back);
    }
    rounds
}

/// The round in which a team rests in a round robin (first half), if any.
pub fn rest_round(rounds: &[Vec<(String, String)>], code: &str) -> Option<usize> {
    let half = rounds.len() / 2;
    (0..half.max(1).min(rounds.len())).find(|&r| !rounds[r].iter().any(|(h, a)| h == code || a == code))
}

/// Sets up international football for a career: the world's shadow
/// nations, coaches and pools, the ranking, and the first editions.
pub fn setup(world: &mut World, career: &mut Career, pack: &Pack) {
    if career.intl.ready && setup::is_complete(world) {
        return;
    }
    // Everything, or for a save under way the nations that are new to it.
    let codes: Vec<String> = data::data().nations.iter().map(|n| n.code.clone()).filter(|c| !career.intl.teams.contains_key(c)).collect();
    if !setup::setup_world(world, pack, career.seed, career.date, career.club_id) && !setup::is_complete(world) {
        setup::top_up(world, pack, career.seed, career.date, &codes);
    }
    for code in codes {
        let base = setup::strength(world, &code);
        let s = f32::from(base);
        career.intl.teams.entry(code).or_insert_with(|| Team { points: 900.0 + (s - 40.0) * 22.0, base, ..Default::default() });
    }
    career.intl.ready = true;
    play::rank_nations(world, &career.intl);
    comps::plan(world, career);
}

/// The day's international football: scheduled draws, squads, friendlies,
/// matches and what follows them. Called once a day before the clubs'
/// recovery and market.
pub fn daily(world: &mut World, career: &mut Career, pack: &Pack) {
    if !career.intl.ready {
        setup(world, career, pack);
    }
    comps::plan(world, career);
    setup::yearly_supply(world, career, pack);
    job::daily_before(world, career, pack);
    play::announce(world, career);
    play::withdrawals(world, career);
    play::play_today(world, career);
    comps::settle(world, career);
    play::come_home(career);
    job::daily_after(world, career, pack);
    let today = career.date;
    career.intl.away.retain(|_, (_, until, _)| *until >= today);
}
