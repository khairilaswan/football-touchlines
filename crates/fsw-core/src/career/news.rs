//! The news desk: match reports, transfers, injuries, managers coming and
//! going, awards, and the rumour mill. Stories are written from what
//! happens in the world, attributed to the world's (invented) outlets, and
//! kept with the career so the news screen can show and filter them.
//!
//! Rumours carry a hidden truth. A true rumour comes from a real enquiry in
//! the transfer market; a false one is made up. Each rumour is settled
//! later: confirmed when the move happens, denied when the player goes
//! elsewhere, the window shuts, or the story goes quiet.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Career, FixtureKind};
use crate::date::Date;
use crate::matchsim::MatchOutcome;
use crate::model::{Id, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};

/// Stories kept; the oldest go first.
const KEEP: usize = 1200;
crate::knobs! {
    KNOBS in "news", group "transfers", section "Rumours";
    /// An open rumour that has gone this long without a move is dropped.
    RUMOUR_DAYS: i64 = 75;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Match,
    Transfer,
    Rumour,
    Injury,
    Discipline,
    /// Managers sacked and appointed.
    Manager,
    /// Titles, promotions, relegations, cup winners and draws.
    Competition,
    /// The club's own business: sponsors, statements.
    Club,
    Award,
    /// What the papers say about the dressing room and the board.
    Press,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::Match,
        Category::Transfer,
        Category::Rumour,
        Category::Injury,
        Category::Discipline,
        Category::Manager,
        Category::Competition,
        Category::Club,
        Category::Award,
        Category::Press,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::Match => "Match reports",
            Category::Transfer => "Transfers",
            Category::Rumour => "Rumours",
            Category::Injury => "Injuries",
            Category::Discipline => "Discipline",
            Category::Manager => "Managers",
            Category::Competition => "Competitions",
            Category::Club => "Club news",
            Category::Award => "Awards",
            Category::Press => "Press",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RumourStatus {
    Open,
    Confirmed,
    Denied,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rumour {
    pub player_id: Id,
    pub from: Option<Id>,
    /// The club said to be interested.
    pub to: Id,
    pub status: RumourStatus,
    /// Hidden from the screen until the rumour is settled.
    pub true_story: bool,
    /// How often the outlet is right, 1 to 100.
    pub reliability: u8,
    #[serde(default)]
    pub settled: Option<Date>,
    /// How it ended: "He joined them", "The window shut"...
    #[serde(default)]
    pub outcome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewsItem {
    pub id: u32,
    pub date: Date,
    pub category: Category,
    pub headline: String,
    pub body: String,
    /// The outlet, or "Club statement", "League office"...
    pub source: String,
    pub clubs: Vec<Id>,
    pub players: Vec<Id>,
    /// 1 (filler) to 5 (front page).
    pub importance: u8,
    pub rumour: Option<Rumour>,
    pub read: bool,
}

/// One player's numbers at the start of the month, for the monthly awards.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct MonthBase {
    pub apps: u16,
    pub rating_sum: f32,
    pub goals: u16,
    pub assists: u16,
}

/// Saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct NewsDesk {
    #[serde(default)]
    pub items: Vec<NewsItem>,
    #[serde(default)]
    pub next_id: u32,
    /// League player numbers at the start of the month, and the season/competition they belong to.
    #[serde(default)]
    pub month_base: BTreeMap<Id, MonthBase>,
    #[serde(default)]
    pub month_base_year: i32,
    #[serde(default)]
    pub month_base_comp: Id,
}

/// Clears club-scoped monthly award baselines when the manager switches clubs.
pub(crate) fn reset_club(career: &mut Career) {
    career.news.month_base.clear();
    career.news.month_base_year = 0;
    career.news.month_base_comp = 0;
}

fn club_name(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.name.clone()).unwrap_or_default()
}

fn short(world: &World, id: Id) -> String {
    world.club(id).map(|c| c.short_name.clone()).unwrap_or_default()
}

/// "Reading's", "Harrow Rovers'".
fn poss(name: &str) -> String {
    if name.ends_with('s') {
        format!("{name}'")
    } else {
        format!("{name}'s")
    }
}

fn player_name(world: &World, id: Id) -> String {
    world.player(id).map(|p| p.person.full_name()).unwrap_or_default()
}

/// An outlet's name and how reliable it is (100 minus its sensationalism).
fn outlet(world: &World, rng: &mut Rng, prefer_reliable: bool) -> (String, u8) {
    if world.media_outlets.is_empty() {
        return ("The press".into(), 50);
    }
    let weights: Vec<f64> = world
        .media_outlets
        .iter()
        .map(|o| if prefer_reliable { f64::from(101 - o.sensationalism.min(100)) } else { f64::from(o.sensationalism.max(1)) })
        .collect();
    let o = &world.media_outlets[rng.weighted_index(&weights)];
    (o.name.clone(), 100 - o.sensationalism.min(99))
}

impl NewsDesk {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push(
        &mut self,
        date: Date,
        category: Category,
        headline: String,
        body: String,
        source: String,
        clubs: Vec<Id>,
        players: Vec<Id>,
        importance: u8,
    ) -> u32 {
        self.next_id += 1;
        let id = self.next_id;
        self.items.push(NewsItem { id, date, category, headline, body, source, clubs, players, importance: importance.clamp(1, 5), rumour: None, read: false });
        if self.items.len() > KEEP {
            let n = self.items.len() - KEEP;
            self.items.drain(0..n);
        }
        id
    }
}

/// The league the career's club plays in.
fn user_league(world: &World, career: &Career) -> Option<Id> {
    world.club(career.club_id).map(|c| c.competition_id)
}

fn league_clubs(world: &World, career: &Career) -> Vec<Id> {
    user_league(world, career).and_then(|l| career.season.leagues.get(&l).cloned()).unwrap_or_default()
}

/// A story about the career's club (sponsors, statements).
pub fn club_story(world: &World, career: &mut Career, category: Category, headline: &str, body: &str, importance: u8) {
    let date = career.date;
    let club = career.club_id;
    let source = format!("{} statement", short(world, club));
    career.news.push(date, category, headline.into(), body.into(), source, vec![club], vec![], importance);
}

/// A statement from another club (not the career's own).
pub fn statement(career: &mut Career, category: Category, club: Id, headline: String, body: String, importance: u8) {
    let date = career.date;
    career.news.push(date, category, headline, body, "Club statement".into(), vec![club], vec![], importance);
}

// ---------------------------------------------------------------- matches

/// After any fixture is played.
pub fn on_result(world: &World, career: &mut Career, idx: usize, outcome: &MatchOutcome) {
    let f = career.season.fixtures[idx].clone();
    let Some(r) = f.result.clone() else { return };
    let today = career.date;
    let user = career.club_id;
    let ours = f.home == user || f.away == user;
    let league = user_league(world, career);
    let in_league = Some(f.competition_id) == league;
    let comp = world.competition(f.competition_id).map(|c| c.name.clone()).unwrap_or_default();
    let (h, a) = (club_name(world, f.home), club_name(world, f.away));
    let tier = |c: Id| world.club(c).map(|c| c.tier).unwrap_or(5);
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("report-{}", f.id)));

    let score = format!("{h} {}-{} {a}", r.home_goals, r.away_goals);
    let pens = r.penalties.map(|(ph, pa)| format!(" ({ph}-{pa} on penalties)")).unwrap_or_default();
    let winner = r.winner().map(|w| if w == 0 { f.home } else { f.away });
    let loser = r.winner().map(|w| if w == 0 { f.away } else { f.home });

    // Scorers, grouped: "Name 2 (12', 80')".
    let mut by_scorer: Vec<(Id, Vec<String>)> = Vec::new();
    for g in &r.goals {
        let m = format!("{}'{}", super::calendar::minute_text(g.minute, g.stoppage), if g.penalty { " pen" } else { "" });
        match by_scorer.iter_mut().find(|(p, _)| *p == g.player) {
            Some((_, v)) => v.push(m),
            None => by_scorer.push((g.player, vec![m])),
        }
    }
    let scorers_text = by_scorer.iter().map(|(p, m)| format!("{} ({})", player_name(world, *p), m.join(", "))).collect::<Vec<_>>().join(", ");
    let hat_trick = by_scorer.iter().find(|(_, m)| m.len() >= 3).map(|(p, m)| (*p, m.len()));
    let best = outcome.players.iter().filter(|l| l.minutes > 0).max_by(|x, y| x.rating.total_cmp(&y.rating));

    let is_final = f.kind != FixtureKind::League && f.round_name == "Final" || f.round_name == "Play-off final";
    let cup_upset = f.kind == FixtureKind::Cup && winner.zip(loser).is_some_and(|(w, l)| tier(w) >= tier(l) + 2);
    let margin = (i32::from(r.home_goals) - i32::from(r.away_goals)).abs();
    let top_clash = in_league && {
        let table = career.table(f.competition_id);
        let pos = |c: Id| table.iter().position(|row| row.club_id == c).unwrap_or(99);
        table.first().is_some_and(|t| t.played >= 5) && pos(f.home) < 4 && pos(f.away) < 4
    };
    let top_flight = tier(f.home) == 1 && tier(f.away) == 1;

    let notable = ours || is_final || cup_upset || (in_league && (margin >= 4 || top_clash || hat_trick.is_some())) || (top_flight && margin >= 4);
    if notable {
        let headline = if is_final {
            match winner {
                Some(w) => format!(
                    "{} win the {}{}",
                    club_name(world, w),
                    if f.kind == FixtureKind::Playoff { format!("{comp} play-off final") } else { comp.clone() },
                    pens
                ),
                None => format!("{score} in the {comp} final"),
            }
        } else if cup_upset {
            format!("Giant-killing! {score}{pens}")
        } else if let Some((p, n)) = hat_trick {
            format!("{} hits {} as {score}", player_name(world, p), if n == 3 { "a hat-trick".to_string() } else { format!("{n} goals") })
        } else if margin >= 4 {
            let w = winner.map(|w| club_name(world, w)).unwrap_or_default();
            let l = loser.map(|l| club_name(world, l)).unwrap_or_default();
            let verb = ["thrash", "hammer", "rout", "run riot against"][rng.range_u32(0, 3) as usize];
            format!("{w} {verb} {l} {}-{}", r.home_goals.max(r.away_goals), r.home_goals.min(r.away_goals))
        } else if top_clash {
            match winner {
                Some(w) => format!("{} win the top-of-the-table clash: {score}", club_name(world, w)),
                None => format!("Honours even at the top: {score}"),
            }
        } else {
            match (winner, ours) {
                (Some(w), true) if w == user => {
                    let verb = if margin >= 3 {
                        "cruise past"
                    } else if margin == 1 {
                        "edge"
                    } else {
                        "beat"
                    };
                    let other = if f.home == user { &a } else { &h };
                    format!("{} {verb} {other}{pens}", club_name(world, user))
                }
                (Some(w), true) => {
                    let other = club_name(world, w);
                    let verb = if margin >= 3 { "are beaten heavily by" } else { "fall to" };
                    format!("{} {verb} {other}{pens}", club_name(world, user))
                }
                _ => format!("Points shared: {score}"),
            }
        };
        let mut body = format!("{comp}, {}. {score}{pens}.", f.round_name);
        if !scorers_text.is_empty() {
            body.push_str(&format!(" Goals: {scorers_text}."));
        }
        if r.attendance > 0 {
            body.push_str(&format!(" Attendance {}.", group(r.attendance)));
        }
        if let Some(b) = best {
            body.push_str(&format!(" Best on the pitch: {} ({:.1}).", player_name(world, b.id), b.rating));
        }
        let importance = if is_final {
            5
        } else if ours || cup_upset {
            4
        } else {
            3
        };
        let (source, _) = outlet(world, &mut rng, true);
        let players: Vec<Id> = by_scorer.iter().map(|(p, _)| *p).collect();
        career.news.push(
            today,
            if is_final { Category::Competition } else { Category::Match },
            headline,
            body,
            source,
            vec![f.home, f.away],
            players,
            importance,
        );
    }

    // Injuries and red cards in the career's league (and its own cup ties).
    if !(in_league || ours) {
        return;
    }
    for line in &outcome.players {
        let club = if line.team == 0 { f.home } else { f.away };
        let mine = club == user;
        let name = player_name(world, line.id);
        if let Some(days) = line.injury_days {
            if days >= 28 || (mine && days >= 7) {
                let (source, _) = outlet(world, &mut rng, true);
                let weeks = days.div_ceil(7);
                career.news.push(
                    today,
                    Category::Injury,
                    format!("{name} faces {weeks} week{} out", if weeks == 1 { "" } else { "s" }),
                    format!(
                        "{name} of {} was hurt against {} and is expected to miss about {days} days.",
                        club_name(world, club),
                        club_name(world, if club == f.home { f.away } else { f.home })
                    ),
                    source,
                    vec![club],
                    vec![line.id],
                    if mine { 3 } else { 2 },
                );
            }
        }
        if line.red {
            let (source, _) = outlet(world, &mut rng, false);
            career.news.push(
                today,
                Category::Discipline,
                format!("Red card for {name}"),
                format!(
                    "{name} of {} was sent off against {} and faces a ban.",
                    club_name(world, club),
                    club_name(world, if club == f.home { f.away } else { f.home })
                ),
                source,
                vec![club],
                vec![line.id],
                if mine { 3 } else { 2 },
            );
        }
    }
}

fn group(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

// ---------------------------------------------------------------- daily

/// End of each day, after the market and the talking world.
pub fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    transfers(world, career);
    settle_rumours(world, career);
    let window = super::market::window_closes(today).is_some();
    let deadline = super::market::window_closes(today).is_some_and(|d| today.days_until(d) <= 3);
    // Tuesdays and Fridays, daily in the last days of a window.
    if (window && matches!(today.weekday(), 1 | 4)) || (!window && today.weekday() == 4) || deadline {
        rumour_mill(world, career);
    }
    if today.weekday() == 0 {
        round_up(world, career);
    }
    if today.day == 1 {
        monthly_awards(world, career);
    }
}

fn transfers(world: &World, career: &mut Career) {
    let today = career.date;
    let user = career.club_id;
    let league = league_clubs(world, career);
    let done: Vec<super::market::News> = career.market.news.iter().filter(|n| n.date == today).cloned().collect();
    for n in done {
        let ours = n.from == Some(user) || n.to == Some(user);
        let near = [n.from, n.to].iter().flatten().any(|c| league.contains(c));
        if !(ours || near || n.fee >= 2_000_000) {
            continue;
        }
        let importance = if ours || n.fee >= 10_000_000 {
            4
        } else if n.fee >= 1_000_000 || near {
            3
        } else {
            2
        };
        let headline = match n.to {
            Some(to) => {
                let kind = match n.kind {
                    super::market::DealKind::Loan => " on loan".to_string(),
                    super::market::DealKind::Permanent if n.fee > 0 => format!(" for {}", super::market::money(n.fee)),
                    _ => " on a free".to_string(),
                };
                format!("{} joins {}{kind}", n.player_name, club_name(world, to))
            }
            None => format!("{} leaves {}", n.player_name, n.from.map(|c| club_name(world, c)).unwrap_or_default()),
        };
        let clubs: Vec<Id> = [n.from, n.to].into_iter().flatten().collect();
        career.news.push(today, Category::Transfer, headline, n.text.clone(), "Transfer desk".into(), clubs, vec![n.player_id], importance);

        // The move settles rumours about him.
        let to = n.to;
        for item in career.news.items.iter_mut() {
            let Some(r) = item.rumour.as_mut() else { continue };
            if r.player_id != n.player_id || r.status != RumourStatus::Open {
                continue;
            }
            if Some(r.to) == to {
                r.status = RumourStatus::Confirmed;
                r.outcome = "He made the move.".into();
            } else {
                r.status = RumourStatus::Denied;
                r.outcome = match to {
                    Some(c) => format!("He went to {} instead.", club_name(world, c)),
                    None => "He left for nowhere in particular.".into(),
                };
            }
            r.settled = Some(today);
        }
    }
}

fn settle_rumours(world: &World, career: &mut Career) {
    let today = career.date;
    // The day after a window shuts, its talk dies with it.
    let shut = (today.month == 9 && today.day == 1) || (today.month == 2 && today.day == 1);
    for item in career.news.items.iter_mut() {
        let date = item.date;
        let Some(r) = item.rumour.as_mut() else { continue };
        if r.status != RumourStatus::Open {
            continue;
        }
        // A player who left the club he was at is settled by `transfers`; this
        // covers the rest.
        let moved = world.player(r.player_id).map(|p| p.club_id) != Some(r.from);
        if shut && !moved {
            r.status = RumourStatus::Denied;
            r.outcome = "The window shut without a move.".into();
            r.settled = Some(today);
        } else if date.days_until(today) > RUMOUR_DAYS() {
            r.status = RumourStatus::Denied;
            r.outcome = "The story went quiet.".into();
            r.settled = Some(today);
        }
    }
}

/// True and made-up stories about who wants whom.
fn rumour_mill(world: &World, career: &mut Career) {
    let today = career.date;
    let user = career.club_id;
    let league = league_clubs(world, career);
    if league.is_empty() {
        return;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("rumours-{today}")));
    let open = |career: &Career, player: Id, to: Id| {
        career.news.items.iter().any(|i| i.rumour.as_ref().is_some_and(|r| r.player_id == player && r.to == to && r.status == RumourStatus::Open))
    };

    // Real interest: this week's approaches that touch the league and are
    // still going. Finished moves are transfer news already.
    let deals: Vec<(Id, Option<Id>, Id)> = career
        .market
        .deals
        .iter()
        .filter(|d| d.open() && d.created.days_until(today) <= 7)
        .filter(|d| matches!(d.kind, super::market::DealKind::Permanent | super::market::DealKind::Loan))
        .filter(|d| league.contains(&d.to) || d.from.is_some_and(|f| league.contains(&f)))
        .map(|d| (d.player_id, d.from, d.to))
        .collect();
    let mut made = 0;
    let target = rng.range_u32(1, 3);
    let mut leaks: Vec<(Id, Option<Id>, Id)> = deals.into_iter().filter(|(p, _, to)| !open(career, *p, *to)).collect();
    rng.shuffle(&mut leaks);
    for (player, from, to) in leaks {
        if made >= target {
            break;
        }
        // Our own approaches leak less often: the club keeps its business quiet.
        let leak = if to == user { 0.3 } else { 0.6 };
        if !rng.chance(leak) {
            continue;
        }
        rumour(world, career, &mut rng, player, from, to, true);
        made += 1;
    }

    // Made-up stories, more of them from the louder outlets.
    while made < target {
        let to = if rng.chance(0.2) { user } else { *rng.pick(&league) };
        let pool: Vec<&crate::model::Player> = world
            .players
            .iter()
            .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none())
            .filter(|p| {
                p.club_id.is_some_and(|c| {
                    c != to && (league.contains(&c) || c == user || world.club(c).is_some_and(|x| x.tier + 1 >= world.club(to).map(|y| y.tier).unwrap_or(4)))
                })
            })
            .filter(|p| world.club(to).map(|c| u32::from(p.ability) + 8 >= u32::from(c.reputation) / 2 + 25).unwrap_or(true))
            .collect();
        if pool.is_empty() {
            break;
        }
        let p = pool[rng.range_u32(0, pool.len() as u32 - 1) as usize];
        if !open(career, p.id, to) {
            rumour(world, career, &mut rng, p.id, p.club_id, to, false);
        }
        made += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn rumour(world: &World, career: &mut Career, rng: &mut Rng, player: Id, from: Option<Id>, to: Id, true_story: bool) {
    let today = career.date;
    let (source, reliability) = outlet(world, rng, true_story);
    let name = player_name(world, player);
    let buyer = club_name(world, to);
    let seller = from.map(|c| club_name(world, c)).unwrap_or_else(|| "his current club".into());
    let phrases = [
        format!("{buyer} are weighing up a move for {name}"),
        format!("{buyer} keep tabs on {name}"),
        format!("{name} on {} shortlist", poss(&buyer)),
        format!("{buyer} scouts watch {name}"),
        format!("{buyer} ready to test {} resolve over {name}", poss(&seller)),
    ];
    let headline = phrases[rng.range_u32(0, phrases.len() as u32 - 1) as usize].clone();
    let value = world.player(player).map(|p| super::market::money(p.value)).unwrap_or_default();
    let body = format!(
        "{source} claims {buyer} are interested in {} {name} (valued around {value}). Neither club has commented. The outlet's record on stories like this: {reliability}%.",
        poss(&seller)
    );
    let user = career.club_id;
    let importance = if to == user || from == Some(user) { 4 } else { 2 };
    let mut clubs = vec![to];
    if let Some(f) = from {
        clubs.push(f);
    }
    let id = career.news.push(today, Category::Rumour, headline, body, source, clubs, vec![player], importance);
    if let Some(item) = career.news.items.iter_mut().find(|i| i.id == id) {
        item.rumour = Some(Rumour { player_id: player, from, to, status: RumourStatus::Open, true_story, reliability, settled: None, outcome: String::new() });
    }
}

/// Monday: the state of the career's league.
fn round_up(world: &World, career: &mut Career) {
    let Some(league) = user_league(world, career) else { return };
    let table = career.table(league);
    if table.len() < 3 || table[0].played < 3 {
        return;
    }
    let comp = world.competition(league).map(|c| c.name.clone()).unwrap_or_default();
    let gap = table[0].points - table[1].points;
    let headline = if gap == 0 {
        format!("{} and {} level at the top of {comp}", short(world, table[0].club_id), short(world, table[1].club_id))
    } else {
        format!("{} lead {comp} by {gap} point{}", club_name(world, table[0].club_id), if gap == 1 { "" } else { "s" })
    };
    let last = table.len() - 1;
    let user = career.club_id;
    let pos = table.iter().position(|r| r.club_id == user);
    let mut body = format!(
        "After {} games: 1. {} {} pts, 2. {} {} pts, 3. {} {} pts. Bottom: {} on {}.",
        table[0].played,
        club_name(world, table[0].club_id),
        table[0].points,
        club_name(world, table[1].club_id),
        table[1].points,
        club_name(world, table[2].club_id),
        table[2].points,
        club_name(world, table[last].club_id),
        table[last].points
    );
    if let Some(p) = pos {
        body.push_str(&format!(" {} are {} on {}.", club_name(world, user), super::ordinal(p as u8 + 1), table[p].points));
    }
    let clubs = vec![table[0].club_id, table[1].club_id];
    career.news.push(career.date, Category::Competition, headline, body, "League office".into(), clubs, vec![], 2);
}

/// On the first of the month: the league's player and manager of the month
/// for the month just gone (September to May).
fn monthly_awards(world: &World, career: &mut Career) {
    let today = career.date;
    let Some(league) = user_league(world, career) else { return };
    let current: BTreeMap<Id, MonthBase> = career
        .season
        .stats
        .get(&league)
        .map(|m| m.iter().map(|(&p, l)| (p, MonthBase { apps: l.apps, rating_sum: l.rating_sum, goals: l.goals, assists: l.assists })).collect())
        .unwrap_or_default();
    let same_scope = career.news.month_base_year == career.season.year && (career.news.month_base_comp == 0 || career.news.month_base_comp == league);
    let base = std::mem::replace(&mut career.news.month_base, current.clone());
    career.news.month_base_year = career.season.year;
    career.news.month_base_comp = league;
    if !same_scope || !(matches!(today.month, 9..=12) || matches!(today.month, 1..=5)) {
        return;
    }
    let month_start = if today.month == 1 { Date::new(today.year - 1, 12, 1) } else { Date::new(today.year, today.month - 1, 1) };
    let month_name = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
        [usize::from(month_start.month) - 1];
    let comp = world.competition(league).map(|c| c.short_name.clone()).unwrap_or_default();

    // Player & Young Player (U21): best average rating over at least three games.
    let mut best: Option<(Id, f32, u16, u16, u16)> = None;
    let mut best_young: Option<(Id, f32, u16, u16, u16)> = None;
    for (&p, now) in &current {
        let was = base.get(&p).copied().unwrap_or_default();
        let apps = now.apps.saturating_sub(was.apps);
        if apps < 3 {
            continue;
        }
        let avg = (now.rating_sum - was.rating_sum) / f32::from(apps);
        let goals = now.goals.saturating_sub(was.goals);
        let assists = now.assists.saturating_sub(was.assists);
        let score = avg + 0.05 * f32::from(goals + assists);
        if best.is_none_or(|b| score > b.1 + 0.05 * f32::from(b.3 + b.4)) {
            best = Some((p, avg, apps, goals, assists));
        }
        let is_young = world.player(p).is_some_and(|x| x.person.birth_date.age_on(today) <= 21);
        if is_young && best_young.is_none_or(|b| score > b.1 + 0.05 * f32::from(b.3 + b.4)) {
            best_young = Some((p, avg, apps, goals, assists));
        }
    }
    let month_label = format!("{month_name} {}", month_start.year);
    if let Some((p, avg, apps, goals, assists)) = best {
        let club = world.player(p).and_then(|x| x.club_id).unwrap_or(0);
        let name = player_name(world, p);
        let cname = club_name(world, club);
        let detail = format!("{avg:.2} avg ({apps} games, {goals}G {assists}A)");
        career.extra.awards.monthly.push(super::extra::awards::MonthlyAward {
            month: month_label.clone(),
            competition: comp.clone(),
            award: "Player of the Month".into(),
            winner: name.clone(),
            club: cname.clone(),
            detail: detail.clone(),
            player_id: Some(p),
            club_id: (club > 0).then_some(club),
            year: month_start.year,
            month_num: month_start.month,
        });
        career.news.push(
            today,
            Category::Award,
            format!("{name} is {comp} Player of the Month"),
            format!("{name} of {cname} averaged {avg:.2} over {apps} games in {month_name}, with {goals} goals and {assists} assists."),
            "League office".into(),
            vec![club],
            vec![p],
            if club == career.club_id { 4 } else { 3 },
        );
        if club == career.club_id {
            career.talk.shift_mood(p, 5);
            career.message("League office", "Player of the Month!", format!("{name} has been named {comp} Player of the Month for {month_name} ({detail})."));
        }
        grant_award_boost(career, p, today, &format!("named {comp} Player of the Month"));
    }
    if let Some((p, avg, apps, goals, assists)) = best_young {
        let club = world.player(p).and_then(|x| x.club_id).unwrap_or(0);
        let name = player_name(world, p);
        let cname = club_name(world, club);
        let detail = format!("{avg:.2} avg ({apps} games, {goals}G {assists}A)");
        career.extra.awards.monthly.push(super::extra::awards::MonthlyAward {
            month: month_label.clone(),
            competition: comp.clone(),
            award: "Young Player of the Month".into(),
            winner: name.clone(),
            club: cname.clone(),
            detail: detail.clone(),
            player_id: Some(p),
            club_id: (club > 0).then_some(club),
            year: month_start.year,
            month_num: month_start.month,
        });
        if club == career.club_id {
            career.talk.shift_mood(p, 4);
            career.message("League office", "Young Player of the Month!", format!("{name} has been named {comp} Young Player of the Month for {month_name} ({detail})."));
        }
        grant_award_boost(career, p, today, &format!("named {comp} Young Player of the Month"));
    }

    // Goal of the Month: best scorer weighted by technique, flair, and long shots.
    let mut best_goal: Option<(Id, f32, u16)> = None;
    for (&p, now) in &current {
        let was = base.get(&p).copied().unwrap_or_default();
        let goals = now.goals.saturating_sub(was.goals);
        if goals == 0 {
            continue;
        }
        let Some(pl) = world.player(p) else { continue };
        let flair_score = f32::from(pl.attributes.technique) * 0.4
            + f32::from(pl.attributes.flair) * 0.35
            + f32::from(pl.attributes.long_shots) * 0.25
            + f32::from(goals).min(5.0) * 4.5
            + ((p.wrapping_mul(31).wrapping_add(u32::from(month_start.month) * 17)) % 19) as f32;
        if best_goal.is_none_or(|b| flair_score > b.1) {
            best_goal = Some((p, flair_score, goals));
        }
    }
    if let Some((p, _, goals)) = best_goal {
        let club = world.player(p).and_then(|x| x.club_id).unwrap_or(0);
        let name = player_name(world, p);
        let cname = club_name(world, club);
        let detail = format!("Voted best strike ({goals} goal{} in {month_name})", if goals == 1 { "" } else { "s" });
        career.extra.awards.monthly.push(super::extra::awards::MonthlyAward {
            month: month_label.clone(),
            competition: comp.clone(),
            award: "Goal of the Month".into(),
            winner: name.clone(),
            club: cname.clone(),
            detail: detail.clone(),
            player_id: Some(p),
            club_id: (club > 0).then_some(club),
            year: month_start.year,
            month_num: month_start.month,
        });
        career.news.push(
            today,
            Category::Award,
            format!("{name} wins {comp} Goal of the Month"),
            format!("{name} of {cname} has claimed the {month_name} Goal of the Month award."),
            "League office".into(),
            vec![club],
            vec![p],
            if club == career.club_id { 4 } else { 2 },
        );
        if club == career.club_id {
            career.talk.shift_mood(p, 3);
            career.message("League office", "Goal of the Month!", format!("{name} won {comp} Goal of the Month for {month_name}!"));
        }
        grant_award_boost(career, p, today, &format!("won {comp} Goal of the Month"));
    }

    // Manager: most league points in the month.
    let clubs = league_clubs(world, career);
    let mut points: BTreeMap<Id, (u16, i32, u16)> = BTreeMap::new();
    for f in career.season.fixtures.iter().filter(|f| f.competition_id == league && f.kind == FixtureKind::League && f.date >= month_start && f.date < today) {
        let Some(r) = &f.result else { continue };
        for (c, gf, ga) in [(f.home, r.home_goals, r.away_goals), (f.away, r.away_goals, r.home_goals)] {
            let e = points.entry(c).or_default();
            e.0 += match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => 3,
                std::cmp::Ordering::Equal => 1,
                std::cmp::Ordering::Less => 0,
            };
            e.1 += i32::from(gf) - i32::from(ga);
            e.2 += 1;
        }
    }
    let top = clubs
        .iter()
        .filter_map(|c| points.get(c).map(|p| (*c, *p)))
        .filter(|(_, p)| p.2 >= 3)
        .max_by(|a, b| a.1 .0.cmp(&b.1 .0).then(a.1 .1.cmp(&b.1 .1)).then(b.0.cmp(&a.0)));
    if let Some((club, (pts, _, games))) = top {
        let manager = if club == career.club_id && career.seat.manager {
            "You".to_string()
        } else {
            world.club_staff(club).find(|s| s.role == StaffRole::Manager).map(|s| s.person.full_name()).unwrap_or_else(|| "The manager".into())
        };
        let cname = club_name(world, club);
        career.extra.awards.monthly.push(super::extra::awards::MonthlyAward {
            month: month_label,
            competition: comp.clone(),
            award: "Manager of the Month".into(),
            winner: manager.clone(),
            club: cname.clone(),
            detail: format!("{pts} pts from {games} games"),
            player_id: None,
            club_id: Some(club),
            year: month_start.year,
            month_num: month_start.month,
        });
        let headline = if manager == "You" {
            format!("You are {comp} Manager of the Month")
        } else {
            format!("{manager} of {} is {comp} Manager of the Month", short(world, club))
        };
        career.news.push(
            today,
            Category::Award,
            headline,
            format!("{cname} took {pts} points from {games} league games in {month_name}."),
            "League office".into(),
            vec![club],
            vec![],
            if club == career.club_id { 4 } else { 3 },
        );
        if manager == "You" {
            career.message("League office", "Manager of the Month", format!("Congratulations: you are the {comp} Manager of the Month for {month_name}."));
        }
    }
    if career.extra.awards.monthly.len() > 240 {
        let cut = career.extra.awards.monthly.len() - 240;
        career.extra.awards.monthly.drain(0..cut);
    }
}

fn grant_award_boost(career: &mut Career, player_id: Id, today: Date, cause: &str) {
    if career.pds.off {
        return;
    }
    let list = career.pds.players.entry(player_id).or_default();
    if !list.iter().any(|s| s.kind == crate::pds::Kind::ConfidenceBoost) {
        list.push(crate::career::pds::State {
            kind: crate::pds::Kind::ConfidenceBoost,
            stacks: 1,
            power: 1.0,
            from: today,
            until: Some(today.add_days(14)),
            matches: None,
            cause: cause.into(),
            known: true,
            with: None,
            by: None,
        });
    }
}

/// Publish a league news headline for ultra-rare U5 viral goals (Olympic Goal, Scorpion Kick, Bicycle Kick, Panenka).
pub fn viral_match_highlights(world: &World, career: &mut Career, fixture: &super::Fixture, outcome: &crate::matchsim::MatchOutcome) {
    use crate::matchsim::engine::NoteKind as NK;
    let today = career.date;
    let score = format!("{} {}-{} {}", short(world, fixture.home), outcome.home_goals, outcome.away_goals, short(world, fixture.away));
    for note in &outcome.notes {
        let hit: Option<(Id, String, String)> = match &note.kind {
            NK::OlympicGoal { taker } => {
                let name = player_name(world, *taker);
                Some((
                    *taker,
                    format!("{name} scores directly from a corner!"),
                    format!("A moment of pure magic in {score}: {name} whipped a corner straight into the far top corner for an unforgettable Olympic goal."),
                ))
            }
            NK::ScorpionKick { shooter } => {
                let name = player_name(world, *shooter);
                Some((
                    *shooter,
                    format!("Outrageous scorpion kick by {name}!"),
                    format!("{name} produced a once-in-a-lifetime backheel scorpion volley during {score}, leaving the stadium stunned."),
                ))
            }
            NK::BicycleKick { shooter } => {
                let name = player_name(world, *shooter);
                Some((
                    *shooter,
                    format!("{name} lights up {score} with an overhead kick"),
                    format!("{name} rose acrobatically for a stunning bicycle kick in {score} — an instant Goal of the Season contender."),
                ))
            }
            NK::Panenka { taker, scored: true } => {
                let name = player_name(world, *taker);
                Some((
                    *taker,
                    format!("Ice-cold Panenka from {name} in {score}"),
                    format!("{name} showed remarkable nerve from the penalty spot in {score}, delicately chipping a Panenka straight down the middle."),
                ))
            }
            _ => None,
        };
        if let Some((pid, headline, body)) = hit {
            let club = world.player(pid).and_then(|p| p.club_id).unwrap_or(fixture.home);
            career.news.push(
                today,
                Category::Match,
                headline,
                body,
                "Matchday desk".into(),
                vec![fixture.home, fixture.away],
                vec![pid],
                if club == career.club_id { 4 } else { 3 },
            );
            break;
        }
    }
}

// ---------------------------------------------------------------- hooks

/// A club changed its manager.
pub fn manager_change(world: &World, career: &mut Career, club: Id, old: Option<String>, new: Option<String>) {
    let league = league_clubs(world, career);
    let tier = world.club(club).map(|c| c.tier).unwrap_or(5);
    if !(league.contains(&club) || tier <= 1 || club == career.club_id) {
        return;
    }
    let name = club_name(world, club);
    let headline = match (&old, &new) {
        (Some(o), Some(n)) => format!("{name} part with {o}; {n} takes charge"),
        (Some(o), None) => format!("{name} sack {o}"),
        (None, Some(n)) => format!("{n} appointed {name} manager"),
        (None, None) => return,
    };
    let body = match (&old, &new) {
        (Some(o), Some(n)) => format!("{name} have dismissed {o} after a poor run and appointed {n} as manager."),
        (Some(o), None) => format!("{name} have dismissed {o}. The search for a successor is on."),
        (None, Some(n)) => format!("{n} is the new manager of {name}."),
        (None, None) => String::new(),
    };
    let importance = if club == career.club_id { 5 } else { 3 };
    let date = career.date;
    career.news.push(date, Category::Manager, headline, body, "Club statement".into(), vec![club], vec![], importance);
}

/// A cup or play-off draw that involves the career's club.
pub fn draw(career: &mut Career, headline: String, body: String, clubs: Vec<Id>) {
    let date = career.date;
    career.news.push(date, Category::Competition, headline, body, "Competitions office".into(), clubs, vec![], 3);
}

/// The season's honours, at the rollover.
pub fn season_honours(world: &World, career: &mut Career, champions: &[(Id, Id)], promoted: &[Id], relegated: &[Id]) {
    let date = career.date;
    let user = career.club_id;
    for &(comp, club) in champions {
        let c = world.competition(comp).map(|c| c.name.clone()).unwrap_or_default();
        let importance = if club == user { 5 } else { 3 };
        career.news.push(
            date,
            Category::Competition,
            format!("{} are {c} champions", club_name(world, club)),
            format!("{} finished the {}–{} season top of {c}.", club_name(world, club), career.season.year, (career.season.year + 1) % 100),
            "League office".into(),
            vec![club],
            vec![],
            importance,
        );
    }
    let league = career.season.leagues.iter().find(|(_, v)| v.contains(&user)).map(|(_, v)| v.clone()).unwrap_or_default();
    for (list, word) in [(promoted, "promoted"), (relegated, "relegated")] {
        let ours: Vec<Id> = list.iter().copied().filter(|c| league.contains(c)).collect();
        if ours.is_empty() {
            continue;
        }
        let names: Vec<String> = ours.iter().map(|c| club_name(world, *c)).collect();
        career.news.push(
            date,
            Category::Competition,
            format!("{} {word}", names.join(", ")),
            format!("Confirmed {word} this season: {}.", names.join(", ")),
            "League office".into(),
            ours.clone(),
            vec![],
            if ours.contains(&user) { 5 } else { 3 },
        );
    }
}

/// An award story from the league office.
pub fn award_story(career: &mut Career, headline: String, body: String, clubs: Vec<Id>, players: Vec<Id>, importance: u8) {
    let date = career.date;
    career.news.push(date, Category::Award, headline, body, "League office".into(), clubs, players, importance);
}

/// A story from the papers (from the talking world's press round).
pub fn press(world: &World, career: &mut Career, outlet: &str, text: &str, clubs: Vec<Id>, players: Vec<Id>) {
    let date = career.date;
    let mut headline = text.trim_end_matches('.').to_string();
    // Stories about a dressing room or a board need the club's name.
    if let Some(&c) = clubs.first() {
        let name = club_name(world, c);
        if !headline.contains(&name) {
            headline = format!("{}: {headline}", short(world, c));
        }
    }
    career.news.push(date, Category::Press, headline, text.into(), outlet.into(), clubs, players, 2);
}

// ---------------------------------------------------------------- view

#[derive(Debug, Clone, Serialize)]
pub struct RumourView {
    pub player_id: Id,
    pub player: String,
    pub from: Option<Id>,
    pub from_name: String,
    pub to: Id,
    pub to_name: String,
    pub status: RumourStatus,
    pub reliability: u8,
    pub outcome: String,
    pub settled: Option<Date>,
    /// Once settled: whether a club really did make an approach.
    pub real_interest: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NewsView {
    pub id: u32,
    pub date: Date,
    pub category: Category,
    pub headline: String,
    pub body: String,
    pub source: String,
    pub clubs: Vec<(Id, String)>,
    pub players: Vec<(Id, String)>,
    pub importance: u8,
    pub ours: bool,
    pub read: bool,
    pub rumour: Option<RumourView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NewsFeed {
    pub items: Vec<NewsView>,
    pub categories: Vec<(Category, String)>,
    pub unread_ours: usize,
    /// Rumours about the career's club, still open.
    pub open_rumours_ours: usize,
}

pub fn unread_ours(career: &Career) -> usize {
    career.news.items.iter().filter(|i| !i.read && i.clubs.contains(&career.club_id)).count()
}

pub fn feed(world: &World, career: &Career) -> NewsFeed {
    let user = career.club_id;
    let items = career
        .news
        .items
        .iter()
        .rev()
        .take(500)
        .map(|i| NewsView {
            id: i.id,
            date: i.date,
            category: i.category,
            headline: i.headline.clone(),
            body: i.body.clone(),
            source: i.source.clone(),
            clubs: i.clubs.iter().map(|&c| (c, club_name(world, c))).collect(),
            players: i.players.iter().map(|&p| (p, career.player_name(world, p))).collect(),
            importance: i.importance,
            ours: i.clubs.contains(&user),
            read: i.read,
            rumour: i.rumour.as_ref().map(|r| RumourView {
                player_id: r.player_id,
                player: career.player_name(world, r.player_id),
                from: r.from,
                from_name: r.from.map(|c| club_name(world, c)).unwrap_or_default(),
                to: r.to,
                to_name: club_name(world, r.to),
                status: r.status,
                reliability: r.reliability,
                outcome: r.outcome.clone(),
                settled: r.settled,
                real_interest: (r.status != RumourStatus::Open).then_some(r.true_story),
            }),
        })
        .collect();
    NewsFeed {
        items,
        categories: Category::ALL.iter().map(|c| (*c, c.title().to_string())).collect(),
        unread_ours: unread_ours(career),
        open_rumours_ours: career
            .news
            .items
            .iter()
            .filter(|i| i.rumour.as_ref().is_some_and(|r| r.status == RumourStatus::Open && (r.to == user || r.from == Some(user))))
            .count(),
    }
}

/// Marks one story (or all of them) read.
pub fn mark_read(career: &mut Career, id: Option<u32>) {
    for i in career.news.items.iter_mut() {
        if id.is_none_or(|x| x == i.id) {
            i.read = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::group;

    #[test]
    fn groups_thousands() {
        assert_eq!(group(950), "950");
        assert_eq!(group(12_345), "12,345");
        assert_eq!(group(1_234_567), "1,234,567");
    }
}
