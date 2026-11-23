//! Club vision: the owner's philosophy for the club (how it plays, how it
//! builds the squad, how it handles money) and a long-term plan of goals
//! a few seasons ahead, such as "reach the top division within three
//! seasons" or "win a trophy within five".
//!
//! The philosophy is a list of `clubhouse::Aim`s (kept in
//! `extra.clubhouse.vision`, where older saves already have them); each one
//! is judged when the season ends. The long-term goals live here and are
//! judged when the next season starts, once promotion and trophies are
//! settled. Both move the board's confidence in the manager a little.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::clubhouse::{self, Aim};
use crate::career::pages::{act, arg_str, cell, fact, facts, meter, note, row, select, tab, table, toned, Page};
use crate::career::{market, Career};
use crate::model::{Id, World};
use crate::rng::hash_str;

crate::knobs! {
    KNOBS in "vision", group "board", section "Club vision";
    /// Board confidence gained for each philosophy aim met at the season's end.
    pub AIM_MET: f32 = 2.0;
    /// Board confidence lost for each philosophy aim missed at the season's end.
    pub AIM_MISSED: f32 = 2.0;
    /// Board confidence gained when a long-term goal is reached.
    pub GOAL_MET: f32 = 4.0;
    /// Board confidence lost when a long-term goal's deadline passes unmet.
    pub GOAL_FAILED: f32 = 6.0;
    /// Board confidence the manager needs for the board to agree to change the philosophy.
    pub CHANGE_CONFIDENCE: f32 = 60.0;
    /// Board confidence lost when the board turns down a request to change the philosophy.
    pub CHANGE_REFUSED: f32 = 1.0;
    /// Most philosophy aims at once.
    pub MAX_AIMS: usize = 4;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GoalKind {
    /// Play in this division (1 = the top) or higher.
    ReachTier { tier: u8 },
    /// Stay in the current division or higher.
    StayUp { tier: u8 },
    /// Finish in the top half of the league.
    TopHalf,
    /// Qualify for a continental competition.
    Continental,
    /// Win the league.
    WinLeague,
    /// Win any trophy.
    WinTrophy,
    /// Owe nothing: no bank loans and no other debt.
    DebtFree,
    /// Club reputation at least this.
    Reputation { to: u8 },
}

impl GoalKind {
    pub fn title(self) -> String {
        match self {
            GoalKind::ReachTier { tier: 1 } => "Reach the top division".into(),
            GoalKind::ReachTier { tier } => format!("Reach tier {tier}"),
            GoalKind::StayUp { tier } => format!("Stay at tier {tier} or higher every season"),
            GoalKind::TopHalf => "Finish in the top half of the league".into(),
            GoalKind::Continental => "Qualify for continental football".into(),
            GoalKind::WinLeague => "Win the league".into(),
            GoalKind::WinTrophy => "Win a trophy".into(),
            GoalKind::DebtFree => "Clear the club's debts".into(),
            GoalKind::Reputation { to } => format!("Raise the club's standing to {to}/100"),
        }
    }
    fn key(self) -> String {
        match self {
            GoalKind::ReachTier { tier } => format!("reach_{tier}"),
            GoalKind::StayUp { tier } => format!("stay_{tier}"),
            GoalKind::TopHalf => "top_half".into(),
            GoalKind::Continental => "continental".into(),
            GoalKind::WinLeague => "win_league".into(),
            GoalKind::WinTrophy => "win_trophy".into(),
            GoalKind::DebtFree => "debt_free".into(),
            GoalKind::Reputation { to } => format!("rep_{to}"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GoalStatus {
    Open,
    Met,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Goal {
    pub kind: GoalKind,
    /// The season (starting year) it was set in.
    pub set: i32,
    /// The last season (starting year) that counts.
    pub by: i32,
    pub status: GoalStatus,
    #[serde(default)]
    pub settled: Option<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Vision {
    /// The club and owner the plan belongs to; a new club or owner brings a new plan.
    #[serde(default)]
    pub club: Id,
    #[serde(default)]
    pub owner: Id,
    #[serde(default)]
    pub goals: Vec<Goal>,
    /// The season the manager last asked the board to change the philosophy.
    #[serde(default)]
    pub asked: Option<i32>,
    /// What the owner says the club stands for.
    #[serde(default)]
    pub statement: String,
}

fn tier(world: &World, club: Id) -> u8 {
    world.club(club).map(|c| c.tier).unwrap_or(5)
}

fn owner(world: &World, club: Id) -> Option<&crate::model::Owner> {
    world.club(club).and_then(|c| world.owner(c.owner_id))
}

/// A fresh long-term plan for the club, from its division, standing and owner.
fn plan(world: &World, career: &Career) -> Vec<Goal> {
    let club = career.club_id;
    let year = career.season.year;
    let t = tier(world, club);
    let o = owner(world, club);
    let ambition = o.map(|o| o.personality.ambition).unwrap_or(50);
    let prudence = o.map(|o| o.financial_prudence).unwrap_or(50);
    let rep = world.club(club).map(|c| c.reputation).unwrap_or(40);
    let span = if ambition >= 65 { 3 } else { 5 };
    let mut v = Vec::new();
    let comp = world.club(club).map(|c| c.competition_id).unwrap_or(0);
    let size = career.season.leagues.get(&comp).map(|c| c.len()).unwrap_or(20) as u8;
    let expected = career.clubs.get(&club).map(|c| c.expected_position).unwrap_or(size / 2);
    if t > 1 {
        v.push(GoalKind::ReachTier { tier: t - 1 });
    } else if expected > size / 2 {
        v.push(GoalKind::TopHalf);
    } else if expected > 4 {
        v.push(GoalKind::Continental);
    } else {
        v.push(GoalKind::WinLeague);
    }
    if t <= 2 || ambition >= 60 {
        v.push(GoalKind::WinTrophy);
    } else {
        v.push(GoalKind::StayUp { tier: t });
    }
    let debt = world.club(club).map(|c| c.finances.total_debt()).unwrap_or(0);
    if debt > 0 && prudence >= 45 {
        v.push(GoalKind::DebtFree);
    } else {
        v.push(GoalKind::Reputation { to: (rep + 8).min(95) });
    }
    v.into_iter()
        .enumerate()
        .map(|(i, kind)| Goal { kind, set: year, by: year + if i == 0 { span - 1 } else { 4 }, status: GoalStatus::Open, settled: None })
        .collect()
}

fn statement(world: &World, career: &Career, aims: &[Aim]) -> String {
    let o = owner(world, career.club_id);
    let who = o.map(|o| o.person.full_name()).unwrap_or_else(|| "The owner".into());
    let style = aims.iter().find(|a| a.kind() == "Style of play").map(|a| a.title().to_lowercase());
    let squad = aims.iter().find(|a| a.kind() == "Squad building").map(|a| a.title().to_lowercase());
    let mut s = format!("{who}: \"");
    match (style, squad) {
        (Some(a), Some(b)) => s.push_str(&format!("I want a club that is known to {a} and to {b}.")),
        (Some(a), None) => s.push_str(&format!("I want a club that is known to {a}.")),
        (None, Some(b)) => s.push_str(&format!("I want us to {b}.")),
        (None, None) => s.push_str("I want steady progress, season after season."),
    }
    s.push_str(" Results matter, but so does how we get them.\"");
    s
}

/// Keeps the vision on the current club and owner.
pub fn daily(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let club = career.club_id;
    let owner_id = world.club(club).map(|c| c.owner_id).unwrap_or(0);
    if career.extra.clubhouse.vision.is_empty() || career.extra.clubhouse.vision_club != club {
        career.extra.clubhouse.vision = clubhouse::pick_vision(world, career);
        career.extra.clubhouse.vision_club = club;
    }
    let v = &career.extra.vision;
    if v.club != club || v.owner != owner_id || v.goals.is_empty() {
        let goals = plan(world, career);
        let st = statement(world, career, &career.extra.clubhouse.vision);
        let v = &mut career.extra.vision;
        v.club = club;
        v.owner = owner_id;
        v.goals = goals;
        v.asked = None;
        v.statement = st;
    }
}

/// Where a long-term goal stands now: met already, and a line on progress.
fn progress(world: &World, career: &Career, g: &Goal) -> (bool, String) {
    let club = career.club_id;
    let since = |y: i32| career.history.iter().filter(move |h| h.year >= y);
    match g.kind {
        GoalKind::ReachTier { tier: t } => {
            let now = tier(world, club);
            (now <= t, format!("Tier {now} now"))
        }
        GoalKind::StayUp { tier: t } => {
            let now = tier(world, club);
            (now <= t, format!("Tier {now} now"))
        }
        GoalKind::TopHalf => {
            let comp = world.club(club).map(|c| c.competition_id).unwrap_or(0);
            let table = career.table(comp);
            let pos = table.iter().position(|r| r.club_id == club).map(|i| i + 1).unwrap_or(table.len());
            let done = since(g.set).any(|h| {
                h.user_position > 0
                    && h.positions.get(&club).is_some_and(|(c, p)| *p as usize * 2 <= career.season.leagues.get(c).map(|x| x.len()).unwrap_or(20))
            });
            (done, format!("{} in the league now", crate::career::ordinal(pos as u8)))
        }
        GoalKind::Continental => {
            let now = career
                .season
                .fixtures
                .iter()
                .any(|f| (f.home == club || f.away == club) && world.competition(f.competition_id).is_some_and(|c| c.is_continental()));
            (now, if now { "In continental competition this season".into() } else { "Not in continental competition".into() })
        }
        GoalKind::WinLeague => {
            let done = since(g.set).any(|h| h.champions.iter().any(|(_, c)| *c == club));
            (done, if done { "Champions".into() } else { "Not yet".into() })
        }
        GoalKind::WinTrophy => {
            let done = since(g.set).any(|h| h.champions.iter().chain(&h.cup_winners).any(|(_, c)| *c == club));
            (done, if done { "Trophy won".into() } else { "Not yet".into() })
        }
        GoalKind::DebtFree => {
            let d = world.club(club).map(|c| c.finances.total_debt()).unwrap_or(0);
            (d <= 0, format!("{} owed", market::money(d.max(0))))
        }
        GoalKind::Reputation { to } => {
            let r = world.club(club).map(|c| c.reputation).unwrap_or(0);
            (r >= to, format!("{r}/100 now"))
        }
    }
}

/// End of season: the philosophy is judged.
pub fn season_end(world: &World, career: &mut Career) {
    if !career.seat.at_club() {
        return;
    }
    let club = career.club_id;
    let year = career.season.year;
    let aims = career.extra.clubhouse.vision.clone();
    let mut lines = Vec::new();
    let mut delta = 0.0;
    for aim in aims {
        let (met, why) = clubhouse::judge(world, career, aim);
        delta += if met { AIM_MET() } else { -AIM_MISSED() };
        lines.push(format!("{}: {} ({why}).", aim.title(), if met { "met" } else { "not met" }));
        career.extra.clubhouse.vision_past.push((year, aim, met));
    }
    if career.extra.clubhouse.vision_past.len() > 45 {
        let n = career.extra.clubhouse.vision_past.len() - 45;
        career.extra.clubhouse.vision_past.drain(0..n);
    }
    if !lines.is_empty() && !career.seat.owner {
        if let Some(cs) = career.clubs.get_mut(&club) {
            cs.board_confidence = (cs.board_confidence + delta).clamp(0.0, 100.0);
        }
        career.message("Board", "The club's philosophy this season", lines.join("\n"));
    }
}

/// Start of a season: the long-term goals are checked now that promotion,
/// trophies and the new season's competitions are settled.
pub fn new_season(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.extra.vision.club != career.club_id {
        return;
    }
    let year = career.season.year;
    let mut lines = Vec::new();
    let mut delta = 0.0;
    let goals = career.extra.vision.goals.clone();
    let mut out = Vec::new();
    for mut g in goals {
        if g.status == GoalStatus::Open {
            let (met, why) = progress(world, career, &g);
            let stay = matches!(g.kind, GoalKind::StayUp { .. });
            if stay && !met {
                g.status = GoalStatus::Failed;
            } else if met && !stay {
                g.status = GoalStatus::Met;
            } else if year > g.by {
                g.status = if met { GoalStatus::Met } else { GoalStatus::Failed };
            }
            if g.status != GoalStatus::Open {
                g.settled = Some(year - 1);
                match g.status {
                    GoalStatus::Met => {
                        delta += GOAL_MET();
                        lines.push(format!("{}: achieved ({why}).", g.kind.title()));
                    }
                    _ => {
                        delta -= GOAL_FAILED();
                        lines.push(format!("{}: the deadline has passed ({why}).", g.kind.title()));
                    }
                }
            }
        }
        out.push(g);
    }
    // A finished plan is followed by the next one.
    if out.iter().all(|g| g.status != GoalStatus::Open) {
        let mut next = plan(world, career);
        next.retain(|n| !out.iter().any(|g| g.kind == n.kind && g.status == GoalStatus::Met));
        if !next.is_empty() {
            lines.push(format!(
                "The board has set a new long-term plan: {}.",
                next.iter().map(|g| g.kind.title().to_lowercase()).collect::<Vec<_>>().join("; ")
            ));
            out.retain(|g| g.settled.is_some_and(|s| s >= year - 3));
            out.extend(next);
        }
    }
    career.extra.vision.goals = out;
    if !lines.is_empty() {
        if !career.seat.owner {
            if let Some(cs) = career.clubs.get_mut(&career.club_id) {
                cs.board_confidence = (cs.board_confidence + delta).clamp(0.0, 100.0);
            }
        }
        career.message("Board", "The long-term plan", lines.join("\n"));
    }
}

// ------------------------------------------------------------ page

fn season_name(y: i32) -> String {
    format!("{}/{:02}", y, (y + 1) % 100)
}

pub fn page(world: &World, career: &Career) -> Page {
    let club = career.club_id;
    let aims = &career.extra.clubhouse.vision;
    let v = &career.extra.vision;
    let o = owner(world, club);
    let is_owner = career.seat.owner;
    let can_ask = !is_owner && (career.seat.manager || career.seat.director);
    let year = career.season.year;
    let judged: Vec<(Aim, bool, String)> = aims
        .iter()
        .map(|a| {
            let (m, w) = clubhouse::judge(world, career, *a);
            (*a, m, w)
        })
        .collect();
    let on = judged.iter().filter(|x| x.1).count();
    let open: Vec<&Goal> = v.goals.iter().filter(|g| g.status == GoalStatus::Open).collect();
    let goals_on = open.iter().filter(|g| progress(world, career, g).0).count();
    let fit = if judged.is_empty() { 50.0 } else { on as f32 * 100.0 / judged.len() as f32 };

    // ---- overview
    let mut overview = vec![];
    if !v.statement.is_empty() {
        overview.push(toned(v.statement.clone(), "ok"));
    }
    overview.push(meter("How the board sees the club's direction", fit, format!("{on} of {} philosophy aims on course", judged.len())));
    overview.push(facts(
        "The vision",
        vec![
            fact("Owner", o.map(|o| o.person.full_name()).unwrap_or_else(|| "-".into())),
            fact("Philosophy aims", aims.len().to_string()),
            fact("On course now", format!("{on} of {}", judged.len())).tone(if on * 2 >= judged.len().max(1) { "good" } else { "bad" }),
            fact("Long-term goals open", open.len().to_string()),
            fact("Open goals already reached", format!("{goals_on} of {}", open.len())),
            fact("Goals achieved so far", v.goals.iter().filter(|g| g.status == GoalStatus::Met).count().to_string()),
        ],
    ));
    overview.push(note(format!(
        "Each philosophy aim is judged when the season ends: one met adds {} to the board's confidence in you, one missed takes {} away. A long-term goal reached adds {}; one whose deadline passes unmet takes {} away.",
        AIM_MET(),
        AIM_MISSED(),
        GOAL_MET(),
        GOAL_FAILED()
    )));

    // ---- philosophy
    let mut rows = Vec::new();
    for (a, met, why) in &judged {
        let mut r = row(vec![
            cell(a.title()),
            cell(a.kind()),
            cell(a.how()),
            cell(why.clone()),
            cell(if *met { "On course" } else { "Not on course" }).tone(if *met { "good" } else { "bad" }),
        ]);
        if is_owner {
            r = r.act(act("Remove", "remove").arg("aim", a.key()).off((aims.len() <= 1).then(|| "Keep at least one aim.".to_string())));
        } else if can_ask {
            r = r.act(
                act("Ask to drop", "ask_drop")
                    .arg("aim", a.key())
                    .confirm(format!("Ask the board to drop \"{}\"? You can ask once a season; a board with little confidence in you will say no, and will think a little less of you for asking.", a.title()))
                    .off(v.asked.filter(|y| *y == year).map(|_| "You have already asked this season.".to_string())),
            );
        }
        rows.push(r);
    }
    let available: Vec<(String, String)> =
        Aim::ALL.iter().filter(|a| !aims.contains(a)).map(|a| (a.key().to_string(), format!("{} ({})", a.title(), a.kind().to_lowercase()))).collect();
    let mut phil = vec![
        note(format!(
            "What {} wants the club to stand for: how the team plays, how the squad is built and how money is handled. These are judged every season, beyond the board's season objectives.",
            o.map(|o| o.person.full_name()).unwrap_or_else(|| "the owner".into())
        )),
        table("The club's philosophy", &["Aim", "Kind", "How it is judged", "Now", "Standing"], rows, "The owner has not set a philosophy yet."),
    ];
    if is_owner && !available.is_empty() {
        let first = available[0].0.clone();
        phil.push(crate::career::pages::actions(
            "",
            vec![act("Add an aim", "add")
                .input(select("aim", "Aim", available.clone(), &first))
                .off((aims.len() >= MAX_AIMS()).then(|| format!("At most {} aims.", MAX_AIMS())))
                .primary()],
        ));
    } else if can_ask && !available.is_empty() {
        let first = available[0].0.clone();
        phil.push(crate::career::pages::actions(
            "",
            vec![act("Propose an aim to the board", "ask_add")
                .input(select("aim", "Aim", available, &first))
                .tip("The board agrees if its confidence in you is high enough. Once a season.")
                .off(
                    v.asked
                        .filter(|y| *y == year)
                        .map(|_| "You have already asked this season.".to_string())
                        .or_else(|| (aims.len() >= MAX_AIMS()).then(|| format!("At most {} aims.", MAX_AIMS()))),
                )],
        ));
    }

    // ---- long-term plan
    let goal_rows: Vec<_> = v
        .goals
        .iter()
        .map(|g| {
            let (met, why) = progress(world, career, g);
            let (status, tone) = match g.status {
                GoalStatus::Met => ("Achieved".to_string(), "good"),
                GoalStatus::Failed => ("Missed".to_string(), "bad"),
                GoalStatus::Open if met => ("Reached: confirmed at the start of next season".to_string(), "good"),
                GoalStatus::Open => {
                    let left = g.by - year + 1;
                    (format!("{left} season{} left", if left == 1 { "" } else { "s" }), if left <= 1 { "ok" } else { "" })
                }
            };
            let mut r =
                row(vec![cell(g.kind.title()), cell(season_name(g.set)), cell(format!("End of {}", season_name(g.by))), cell(why), cell(status).tone(tone)]);
            if is_owner && g.status == GoalStatus::Open {
                r = r.act(act("Drop", "drop_goal").arg("goal", g.kind.key()));
            }
            r
        })
        .collect();
    let mut plan_tab = vec![
        note("The board's plan for the next few seasons. Goals are checked when each new season starts, once promotion, relegation and trophies are settled."),
        table("Long-term goals", &["Goal", "Set", "Deadline", "Now", "Status"], goal_rows, "No long-term plan yet."),
    ];
    if is_owner {
        let t = tier(world, club);
        let mut opts: Vec<(String, String)> = Vec::new();
        let mut push = |k: GoalKind| {
            if !v.goals.iter().any(|g| g.kind == k && g.status == GoalStatus::Open) {
                opts.push((k.key(), k.title()));
            }
        };
        if t > 1 {
            push(GoalKind::ReachTier { tier: t - 1 });
            if t > 2 {
                push(GoalKind::ReachTier { tier: 1 });
            }
        }
        push(GoalKind::StayUp { tier: t });
        push(GoalKind::TopHalf);
        push(GoalKind::Continental);
        push(GoalKind::WinLeague);
        push(GoalKind::WinTrophy);
        push(GoalKind::DebtFree);
        let rep = world.club(club).map(|c| c.reputation).unwrap_or(40);
        push(GoalKind::Reputation { to: (rep + 8).min(95) });
        if !opts.is_empty() {
            let first = opts[0].0.clone();
            plan_tab.push(crate::career::pages::actions(
                "",
                vec![act("Set a long-term goal", "set_goal")
                    .input(select("goal", "Goal", opts, &first))
                    .input(crate::career::pages::number("seasons", "Seasons to do it in", 3, 1, 6))
                    .primary()],
            ));
        }
    }

    // ---- history
    let past: Vec<_> = career
        .extra
        .clubhouse
        .vision_past
        .iter()
        .rev()
        .map(|(y, a, met)| {
            row(vec![cell(season_name(*y)), cell(a.title()), cell(if *met { "Met" } else { "Not met" }).tone(if *met { "good" } else { "bad" })])
        })
        .collect();
    let history = vec![table("Philosophy, season by season", &["Season", "Aim", "Result"], past, "No season has been judged yet.")];

    Page {
        key: "vision".into(),
        title: "Club vision".into(),
        intro: "The board's long-term plan and the owner's philosophy: how the club should play, build its squad and handle its money.".into(),
        tabs: vec![
            tab("overview", "Overview", overview),
            tab("philosophy", "Philosophy", phil),
            tab("plan", "Long-term plan", plan_tab),
            tab("history", "History", history),
        ],
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    let year = career.season.year;
    let club = career.club_id;
    let aim = || arg_str(args, "aim").ok().and_then(Aim::from_key).ok_or_else(|| "Choose an aim.".to_string());
    match command {
        "add" | "remove" | "set_goal" | "drop_goal" if !career.seat.owner => Err("Only the owner sets the club's vision.".into()),
        "add" => {
            let a = aim()?;
            let aims = &mut career.extra.clubhouse.vision;
            if aims.contains(&a) {
                return Err("That is already part of the philosophy.".into());
            }
            if aims.len() >= MAX_AIMS() {
                return Err(format!("At most {} aims.", MAX_AIMS()));
            }
            aims.push(a);
            let st = statement(world, career, &career.extra.clubhouse.vision);
            career.extra.vision.statement = st;
            Ok(format!("\"{}\" is now part of the club's philosophy.", a.title()))
        }
        "remove" => {
            let a = aim()?;
            let aims = &mut career.extra.clubhouse.vision;
            if aims.len() <= 1 {
                return Err("Keep at least one aim.".into());
            }
            aims.retain(|x| *x != a);
            let st = statement(world, career, &career.extra.clubhouse.vision);
            career.extra.vision.statement = st;
            Ok(format!("\"{}\" is no longer part of the philosophy.", a.title()))
        }
        "set_goal" => {
            let key = arg_str(args, "goal")?.to_string();
            let seasons = crate::career::pages::arg_i64(args, "seasons").unwrap_or(3).clamp(1, 6) as i32;
            let t = tier(world, club);
            let rep = world.club(club).map(|c| c.reputation).unwrap_or(40);
            let all = [
                GoalKind::ReachTier { tier: t.saturating_sub(1).max(1) },
                GoalKind::ReachTier { tier: 1 },
                GoalKind::StayUp { tier: t },
                GoalKind::TopHalf,
                GoalKind::Continental,
                GoalKind::WinLeague,
                GoalKind::WinTrophy,
                GoalKind::DebtFree,
                GoalKind::Reputation { to: (rep + 8).min(95) },
            ];
            let kind = all.into_iter().find(|k| k.key() == key).ok_or("Choose a goal.")?;
            let v = &mut career.extra.vision;
            v.goals.retain(|g| !(g.kind == kind && g.status == GoalStatus::Open));
            v.goals.push(Goal { kind, set: year, by: year + seasons - 1, status: GoalStatus::Open, settled: None });
            Ok(format!("New long-term goal: {}, by the end of {}.", kind.title().to_lowercase(), season_name(year + seasons - 1)))
        }
        "drop_goal" => {
            let key = arg_str(args, "goal")?.to_string();
            let v = &mut career.extra.vision;
            let before = v.goals.len();
            v.goals.retain(|g| !(g.kind.key() == key && g.status == GoalStatus::Open));
            if v.goals.len() == before {
                return Err("No such open goal.".into());
            }
            Ok("The goal is dropped from the plan.".into())
        }
        "ask_drop" | "ask_add" => {
            if career.seat.owner || !(career.seat.manager || career.seat.director) {
                return Err("The manager or director of football asks the board.".into());
            }
            if career.extra.vision.asked == Some(year) {
                return Err("You have already asked this season.".into());
            }
            let a = aim()?;
            career.extra.vision.asked = Some(year);
            let conf = career.clubs.get(&club).map(|c| c.board_confidence).unwrap_or(50.0);
            // A little luck either side of the line, the same however often the screen is opened.
            let luck = (hash_str(&format!("vision-ask-{}-{year}", career.seed)) % 11) as f32 - 5.0;
            if conf + luck >= CHANGE_CONFIDENCE() {
                if command == "ask_drop" {
                    if career.extra.clubhouse.vision.len() <= 1 {
                        return Err("The board will not leave the club without a philosophy.".into());
                    }
                    career.extra.clubhouse.vision.retain(|x| *x != a);
                } else {
                    if career.extra.clubhouse.vision.len() >= MAX_AIMS() {
                        return Err(format!("At most {} aims.", MAX_AIMS()));
                    }
                    career.extra.clubhouse.vision.push(a);
                }
                let st = statement(world, career, &career.extra.clubhouse.vision);
                career.extra.vision.statement = st;
                Ok(format!(
                    "The board agrees. {}",
                    if command == "ask_drop" { format!("\"{}\" is dropped.", a.title()) } else { format!("\"{}\" is added.", a.title()) }
                ))
            } else {
                if let Some(cs) = career.clubs.get_mut(&club) {
                    cs.board_confidence = (cs.board_confidence - CHANGE_REFUSED()).clamp(0.0, 100.0);
                }
                Ok("The board says no: it wants to see more from you before changing what the club stands for.".into())
            }
        }
        _ => Err(format!("The vision page has no command {command}.")),
    }
}
