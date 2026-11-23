//! Match preparation: in the three days before a match the squad can work
//! on set pieces, on the opponent, or on its own game plan, or rest. The
//! sessions run on top of the weekly training plan, and what was worked on
//! goes into the match: better deliveries, tighter marking at set pieces,
//! a closer eye on the opponent's danger man, sharper reading of their
//! shape. Each session costs a little freshness; rest gives some back.
//!
//! Only the career's club prepares this way; clubs run by the game get
//! their preparation from `training::ai_match_effects`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::conditions;
use crate::career::pages::{act, arg_str, cell, fact, facts, note, row, select, tab, table, toned, Block, Page};
use crate::career::{Career, Fixture, FixtureKind};
use crate::date::Date;
use crate::matchsim::{MatchPlayer, TeamSheet};
use crate::model::{Id, Position, StaffRole, World};
use crate::tactics::{OppInstruction, ShowFoot};

crate::knobs! {
    KNOBS in "prep", group "training", section "Match preparation";
    /// Days before a match that preparation sessions can be planned.
    pub PREP_DAYS: i64 = 3;
    /// Points added to set-piece delivery (corners, free kicks) by one attacking set-piece session.
    pub DELIVERY: f32 = 4.0;
    /// Points added to heading for attacking corners, and to marking and heading for defending set pieces.
    pub AERIAL: f32 = 2.5;
    /// Points added to penalty taking by a penalty session.
    pub PENALTIES: f32 = 5.0;
    /// Points added to anticipation and positioning by studying the opponent's shape.
    pub READING: f32 = 2.5;
    /// Points added to concentration of the defenders by a session on the opponent's key player.
    pub KEY_PLAYER: f32 = 3.0;
    /// Points added to teamwork and movement by rehearsing the game plan.
    pub REHEARSAL: f32 = 2.0;
    /// A second session on the same thing adds this share again, a third half of that.
    pub REPEAT: f32 = 0.5;
    /// Freshness (0 to 1) each working session costs the players.
    pub FATIGUE: f32 = 0.012;
    /// Freshness a rest day gives back.
    pub REST: f32 = 0.02;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Focus {
    Rest,
    AttackingCorners,
    AttackingFreeKicks,
    DefendingSetPieces,
    Penalties,
    OppositionShape,
    KeyPlayer,
    OppositionSetPieces,
    GamePlan,
}

impl Focus {
    pub const ALL: [Focus; 9] = [
        Focus::OppositionShape,
        Focus::KeyPlayer,
        Focus::OppositionSetPieces,
        Focus::GamePlan,
        Focus::AttackingCorners,
        Focus::AttackingFreeKicks,
        Focus::DefendingSetPieces,
        Focus::Penalties,
        Focus::Rest,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Focus::Rest => "rest",
            Focus::AttackingCorners => "attacking_corners",
            Focus::AttackingFreeKicks => "attacking_free_kicks",
            Focus::DefendingSetPieces => "defending_set_pieces",
            Focus::Penalties => "penalties",
            Focus::OppositionShape => "opposition_shape",
            Focus::KeyPlayer => "key_player",
            Focus::OppositionSetPieces => "opposition_set_pieces",
            Focus::GamePlan => "game_plan",
        }
    }
    pub fn from_key(k: &str) -> Option<Focus> {
        Focus::ALL.into_iter().find(|f| f.key() == k)
    }
    pub fn label(self) -> &'static str {
        match self {
            Focus::Rest => "Rest and recovery",
            Focus::AttackingCorners => "Set-piece drill: attacking corners",
            Focus::AttackingFreeKicks => "Set-piece drill: attacking free kicks",
            Focus::DefendingSetPieces => "Set-piece drill: defending set pieces",
            Focus::Penalties => "Set-piece drill: penalties",
            Focus::OppositionShape => "Opposition: study their shape",
            Focus::KeyPlayer => "Opposition: stop their key player",
            Focus::OppositionSetPieces => "Opposition: their set pieces",
            Focus::GamePlan => "Rehearse our game plan",
        }
    }
    pub fn group(self) -> &'static str {
        match self {
            Focus::Rest => "Recovery",
            Focus::AttackingCorners | Focus::AttackingFreeKicks | Focus::DefendingSetPieces | Focus::Penalties => "Set pieces",
            Focus::OppositionShape | Focus::KeyPlayer | Focus::OppositionSetPieces => "Opposition",
            Focus::GamePlan => "Tactics",
        }
    }
    pub fn effect(self) -> &'static str {
        match self {
            Focus::Rest => "Players start the match fresher. No other effect.",
            Focus::AttackingCorners => "Better corner deliveries and stronger attacking headers.",
            Focus::AttackingFreeKicks => "Better free-kick deliveries and shots from free kicks.",
            Focus::DefendingSetPieces => "Tighter marking and better headers when defending corners and free kicks.",
            Focus::Penalties => "Better penalty taking, in the match and in a shoot-out.",
            Focus::OppositionShape => "Players read the opponent's movement sooner: anticipation and positioning.",
            Focus::KeyPlayer => "The opponent's most dangerous player is marked tightly and shown onto his weaker foot; the defence keeps its concentration.",
            Focus::OppositionSetPieces => "Better marking and concentration against the opponent's set pieces.",
            Focus::GamePlan => "The team moves together better: teamwork and movement off the ball.",
        }
    }
    fn works(self) -> bool {
        self != Focus::Rest
    }
}

/// One planned day.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Day {
    pub date: Date,
    pub focus: Focus,
    /// Set by the assistant rather than the manager.
    #[serde(default)]
    pub by_assistant: bool,
    /// The session has taken place.
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Past {
    pub fixture: u32,
    pub date: Date,
    pub opponent: Id,
    pub sessions: Vec<Focus>,
    #[serde(default)]
    pub result: String,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Prep {
    /// The match the plan is for.
    #[serde(default)]
    pub fixture: Option<u32>,
    #[serde(default)]
    pub days: Vec<Day>,
    /// The opponent player the "key player" session is about (default: their best).
    #[serde(default)]
    pub key_player: Option<Id>,
    /// The assistant plans any day the manager leaves open.
    #[serde(default = "yes")]
    pub assistant: bool,
    #[serde(default)]
    pub past: Vec<Past>,
}

impl Default for Prep {
    fn default() -> Self {
        Prep { fixture: None, days: Vec::new(), key_player: None, assistant: true, past: Vec::new() }
    }
}

// ------------------------------------------------------------ helpers

/// The next competitive match of the career's club.
/// The next competitive match (friendlies get no special preparation).
fn next(career: &Career) -> Option<&Fixture> {
    let club = career.club_id;
    career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_none() && f.kind != FixtureKind::Friendly && (f.home == club || f.away == club) && f.date >= career.date)
        .min_by_key(|f| (f.date, f.id))
}

fn opponent(career: &Career, f: &Fixture) -> Id {
    if f.home == career.club_id {
        f.away
    } else {
        f.home
    }
}

/// Days the club plays another match: no preparation on those.
fn match_on(career: &Career, d: Date) -> bool {
    let club = career.club_id;
    career.season.fixtures.iter().any(|f| f.date == d && (f.home == club || f.away == club))
}

/// The opponent's most dangerous outfield player.
pub fn danger_man(world: &World, career: &Career, opp: Id) -> Option<Id> {
    let comp = world.club(opp).map(|c| c.competition_id).unwrap_or(0);
    let stats = career.season.stats.get(&comp);
    world
        .squad(opp)
        .filter(|p| p.position != Position::GK && career.players.get(&p.id).is_none_or(|s| s.injury_days == 0))
        .max_by(|a, b| {
            let score = |p: &crate::model::Player| {
                let l = stats.and_then(|s| s.get(&p.id));
                f32::from(p.ability) + l.map(|l| f32::from(l.goals) * 3.0 + f32::from(l.assists) * 2.0).unwrap_or(0.0)
            };
            score(a).total_cmp(&score(b)).then(b.id.cmp(&a.id))
        })
        .map(|p| p.id)
}

/// How good the staff running a session is: 1.0 for an average coach, up
/// to 1.3 for the best and down to 0.7 for the weakest.
fn coach_factor(world: &World, club: Id, focus: Focus) -> f32 {
    let best = world
        .club_staff(club)
        .filter(|s| {
            matches!(
                s.role,
                StaffRole::Manager
                    | StaffRole::AssistantManager
                    | StaffRole::Coach
                    | StaffRole::SetPieceCoach
                    | StaffRole::Analyst
                    | StaffRole::HeadPerformanceAnalyst
            )
        })
        .map(|s| match focus.group() {
            "Set pieces" => s.attributes.set_pieces,
            "Opposition" => s.attributes.tactical.max(s.attributes.judging_ability),
            _ => s.attributes.coaching.max(s.attributes.tactical),
        })
        .max()
        .unwrap_or(50);
    0.7 + 0.6 * f32::from(best.min(100)) / 100.0
}

/// What the assistant would do on a day left open.
fn assistant_pick(world: &World, career: &Career, f: &Fixture, day: Date) -> Focus {
    let before = day.days_until(f.date);
    // A match in the last two days: the legs need rest first.
    let club = career.club_id;
    let recent =
        career.season.fixtures.iter().any(|x| (x.home == club || x.away == club) && x.result.is_some() && day.days_until(x.date) >= -2 && x.date <= day);
    if recent && before >= 2 {
        return Focus::Rest;
    }
    let opp = opponent(career, f);
    let tall = world.squad(opp).filter(|p| p.appearance.height_cm >= 188).count();
    match before {
        1 => Focus::GamePlan,
        2 => {
            if tall >= 5 {
                Focus::OppositionSetPieces
            } else {
                Focus::KeyPlayer
            }
        }
        _ => {
            if f.knockout {
                Focus::Penalties
            } else {
                Focus::OppositionShape
            }
        }
    }
}

/// Keeps the plan on the next match: a new match clears the old plan.
fn sync(world: &World, career: &mut Career) {
    let Some(f) = next(career).cloned() else {
        career.extra.prep.days.clear();
        career.extra.prep.fixture = None;
        return;
    };
    if career.extra.prep.fixture != Some(f.id) {
        let key = danger_man(world, career, opponent(career, &f));
        let p = &mut career.extra.prep;
        p.fixture = Some(f.id);
        p.days.clear();
        p.key_player = key;
    }
}

fn plan_days(career: &Career, f: &Fixture) -> Vec<Date> {
    (1..=PREP_DAYS()).rev().map(|k| f.date.add_days(-k)).filter(|d| *d >= career.date && !match_on(career, *d)).collect()
}

/// Runs each day: today's session takes place, and the assistant fills
/// any open day if the manager lets him.
pub fn daily(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    sync(world, career);
    let Some(f) = next(career).cloned() else { return };
    if f.kind == FixtureKind::Friendly {
        return;
    }
    let today = career.date;
    if career.date.days_until(f.date) > PREP_DAYS() || match_on(career, today) {
        return;
    }
    let p = &career.extra.prep;
    if !p.days.iter().any(|d| d.date == today) && p.assistant {
        let focus = assistant_pick(world, career, &f, today);
        career.extra.prep.days.push(Day { date: today, focus, by_assistant: true, done: false });
    }
    if let Some(d) = career.extra.prep.days.iter_mut().find(|d| d.date == today) {
        d.done = true;
    }
}

/// The sessions done for a fixture.
fn sessions(career: &Career, fixture: u32) -> Vec<Focus> {
    if career.extra.prep.fixture != Some(fixture) {
        return Vec::new();
    }
    career.extra.prep.days.iter().filter(|d| d.done).map(|d| d.focus).collect()
}

/// How much of a focus was done: 1 for one session, 1.5 for two, 1.75 for three.
fn weight(done: &[Focus], f: Focus) -> f32 {
    let n = done.iter().filter(|x| **x == f).count();
    (0..n).map(|k| REPEAT().powi(k as i32)).sum()
}

fn add(v: &mut u8, by: f32) {
    *v = (f32::from(*v) + by).round().clamp(1.0, 99.0) as u8;
}

/// The preparation goes into the match: called for the career's club when
/// a fixture is prepared.
pub fn apply(world: &World, career: &Career, fixture: &Fixture, sheet: &mut TeamSheet) {
    if sheet.club_id != career.club_id || !career.seat.at_club() {
        return;
    }
    let done = sessions(career, fixture.id);
    if done.is_empty() {
        return;
    }
    let club = sheet.club_id;
    let w = |f: Focus| weight(&done, f) * coach_factor(world, club, f);
    let corners = w(Focus::AttackingCorners);
    let fks = w(Focus::AttackingFreeKicks);
    let defend = w(Focus::DefendingSetPieces) + 0.7 * w(Focus::OppositionSetPieces);
    let pens = w(Focus::Penalties);
    let shape = w(Focus::OppositionShape);
    let key = w(Focus::KeyPlayer);
    let opp_sp = w(Focus::OppositionSetPieces);
    let plan = w(Focus::GamePlan);
    let working = done.iter().filter(|f| f.works()).count() as f32;
    let rests = done.iter().filter(|f| !f.works()).count() as f32;
    let fresh = REST() * rests - FATIGUE() * working;
    let all = |p: &mut MatchPlayer| {
        let a = &mut p.attributes;
        add(&mut a.corners, DELIVERY() * corners);
        add(&mut a.free_kick_taking, DELIVERY() * fks);
        add(&mut a.heading, AERIAL() * (corners * 0.6 + defend));
        add(&mut a.marking, AERIAL() * defend);
        add(&mut a.penalty_taking, PENALTIES() * pens);
        add(&mut a.anticipation, READING() * shape);
        add(&mut a.positioning, READING() * shape * 0.8);
        add(&mut a.concentration, KEY_PLAYER() * 0.4 * opp_sp);
        add(&mut a.teamwork, REHEARSAL() * plan);
        add(&mut a.off_ball, REHEARSAL() * plan * 0.8);
        p.condition = (p.condition + fresh).clamp(0.3, 1.0);
    };
    for p in sheet.starters.iter_mut().chain(sheet.bench.iter_mut()) {
        all(p);
        if key > 0.0 && matches!(p.natural_position, Position::CB | Position::LB | Position::RB | Position::DM | Position::GK) {
            add(&mut p.attributes.concentration, KEY_PLAYER() * key);
        }
    }
    if key > 0.0 {
        let opp = opponent(career, fixture);
        if let Some(target) = career.extra.prep.key_player.or_else(|| danger_man(world, career, opp)) {
            if !sheet.opposition.iter().any(|o| o.player == Some(target)) {
                sheet.opposition.push(OppInstruction { player: Some(target), tight: true, show: ShowFoot::Weaker, ..Default::default() });
            }
        }
    }
}

/// After the match: the plan goes into the record.
pub fn after_match(world: &World, career: &mut Career, fixture: &Fixture, o: &crate::matchsim::MatchOutcome) {
    let done = sessions(career, fixture.id);
    if done.is_empty() {
        return;
    }
    let (gf, ga) = if fixture.home == career.club_id { (o.home_goals, o.away_goals) } else { (o.away_goals, o.home_goals) };
    let wdl = match gf.cmp(&ga) {
        std::cmp::Ordering::Greater => "Won",
        std::cmp::Ordering::Equal => "Drew",
        std::cmp::Ordering::Less => "Lost",
    };
    let result = format!("{wdl} {gf}-{ga}");
    let _ = world;
    let opp = opponent(career, fixture);
    let p = &mut career.extra.prep;
    p.past.push(Past { fixture: fixture.id, date: fixture.date, opponent: opp, sessions: done, result });
    if p.past.len() > 40 {
        p.past.remove(0);
    }
}

// ------------------------------------------------------------ page

fn focus_options() -> Vec<(String, String)> {
    Focus::ALL.iter().map(|f| (f.key().to_string(), f.label().to_string())).collect()
}

fn can_plan(career: &Career) -> Option<String> {
    if !career.seat.manager {
        return Some("The manager plans the preparation.".into());
    }
    None
}

fn conditions_blocks(world: &World, career: &Career, f: &Fixture) -> Vec<Block> {
    let fc = conditions::forecast(world, career, f);
    let c = &fc.conditions;
    let mut rows = vec![
        fact("Weather", format!("{}, {}°C", c.weather_label, c.temperature)).tip(if fc.days_ahead > 0 {
            format!("Forecast {}% sure, {} day{} out", fc.confidence, fc.days_ahead, if fc.days_ahead == 1 { "" } else { "s" })
        } else {
            "Today's weather".into()
        }),
        fact("Pitch", format!("{} ({}/100)", c.pitch_label, c.pitch)).tone(if c.pitch < 52 {
            "bad"
        } else if c.pitch >= 78 {
            "good"
        } else {
            ""
        }),
        fact("Referee", if fc.referee_named { format!("{} ({})", c.referee_name, c.referee_type) } else { "Not named yet".into() }),
    ];
    if fc.days_ahead > 0 {
        rows.push(fact("Forecast confidence", format!("{}%", fc.confidence)));
    }
    let mut v = vec![facts("Conditions on the day", rows)];
    for a in &c.advice {
        v.push(toned(a.clone(), "ok"));
    }
    v
}

pub fn page(world: &World, career: &Career) -> Page {
    let Some(f) = next(career) else {
        return Page {
            key: "prep".into(),
            title: "Match preparation".into(),
            intro: "Set-piece drills and work on the opponent in the days before a match.".into(),
            tabs: vec![tab("next", "Next match", vec![note("No match is coming up.")])],
        };
    };
    let opp = opponent(career, f);
    let opp_name = world.club(opp).map(|c| c.name.clone()).unwrap_or_default();
    let days_to = career.date.days_until(f.date);
    let p = &career.extra.prep;
    let same = p.fixture == Some(f.id);
    let comp = world.competition(f.competition_id).map(|c| c.name.clone()).unwrap_or_default();

    // ---- next match
    let key = if same { p.key_player } else { None }.or_else(|| danger_man(world, career, opp));
    let opp_comp = world.club(opp).map(|c| c.competition_id).unwrap_or(0);
    let pos = career.table(opp_comp).iter().position(|r| r.club_id == opp).map(|i| crate::career::ordinal(i as u8 + 1)).unwrap_or_else(|| "-".into());
    let tall = world.squad(opp).filter(|x| x.appearance.height_cm >= 188).count();
    let mut next_tab = vec![facts(
        &format!("{opp_name}, {}", if f.home == career.club_id { "at home" } else { "away" }),
        vec![
            fact("Competition", comp.clone()),
            fact("Date", crate::talk::day_text(f.date)),
            fact("Days to go", if days_to <= 0 { "Match day".into() } else { days_to.to_string() }),
            fact("Their league position", pos),
            fact(
                "Their danger man",
                key.and_then(|id| world.player(id)).map(|x| format!("{} ({:?})", x.person.full_name(), x.position)).unwrap_or_else(|| "-".into()),
            ),
            fact("Their threat in the air", format!("{tall} players 1.88 m or taller")).tone(if tall >= 6 { "bad" } else { "" }),
        ],
    )];
    next_tab.extend(conditions_blocks(world, career, f));

    // ---- the plan
    let off = can_plan(career);
    let mut rows = Vec::new();
    for k in (1..=PREP_DAYS()).rev() {
        let d = f.date.add_days(-k);
        let planned = if same { p.days.iter().find(|x| x.date == d) } else { None };
        let busy = match_on(career, d);
        let past = d < career.date;
        let (what, status, tone) = if busy {
            ("Another match".to_string(), "No session".to_string(), "")
        } else if let Some(x) = planned {
            (
                x.focus.label().to_string(),
                if x.done {
                    "Done".to_string()
                } else if x.by_assistant {
                    "Planned by your assistant".to_string()
                } else {
                    "Planned".to_string()
                },
                if x.done { "good" } else { "" },
            )
        } else if past {
            ("Nothing".to_string(), "Missed".to_string(), "bad")
        } else if p.assistant {
            ("Open".to_string(), "Your assistant will choose".to_string(), "")
        } else {
            ("Open".to_string(), "Nothing planned".to_string(), "ok")
        };
        let mut r =
            row(vec![cell(format!("{} day{} before", k, if k == 1 { "" } else { "s" })), cell(crate::talk::day_text(d)), cell(what), cell(status).tone(tone)]);
        if !busy && !past && !planned.is_some_and(|x| x.done) {
            r = r.act(
                act("Choose", "plan")
                    .arg("date", d.to_string())
                    .input(select("focus", "Session", focus_options(), planned.map(|x| x.focus.key()).unwrap_or(Focus::OppositionShape.key())))
                    .off(off.clone())
                    .primary(),
            );
            if planned.is_some() {
                r = r.act(act("Clear", "clear").arg("date", d.to_string()).off(off.clone()));
            }
        }
        rows.push(r);
    }
    let done: Vec<Focus> = if same { p.days.iter().filter(|d| d.done).map(|d| d.focus).collect() } else { vec![] };
    let mut plan_tab = vec![
        note(format!(
            "Plan up to {} sessions before the match against {opp_name}. They run on top of the weekly training plan: each working session costs a little freshness, a rest day gives some back.",
            PREP_DAYS()
        )),
        table("The days before the match", &["Day", "Date", "Session", "Status"], rows, "No days left to prepare."),
    ];
    let mut opp_players: Vec<(String, String)> =
        world.squad(opp).filter(|x| x.position != Position::GK).map(|x| (x.id.to_string(), format!("{} ({:?})", x.person.full_name(), x.position))).collect();
    opp_players.sort_by(|a, b| a.1.cmp(&b.1));
    plan_tab.push(crate::career::pages::actions(
        "Options",
        vec![
            act(if p.assistant { "Assistant plans open days: on" } else { "Assistant plans open days: off" }, "assistant")
                .arg("on", !p.assistant)
                .tip("When on, your assistant picks a session for any day you leave open.")
                .off(off.clone()),
            act("Pick the key player to stop", "key_player")
                .input(select("player", "Opposition player", opp_players, &key.map(|k| k.to_string()).unwrap_or_default()))
                .tip("The player the \"stop their key player\" session is about.")
                .off(off.clone()),
            act("Let my assistant plan everything", "auto").tip("Fills every open day with the assistant's choice.").off(off),
        ],
    ));
    let mut effect_rows = Vec::new();
    for fo in Focus::ALL {
        let n = done.iter().filter(|x| **x == fo).count();
        if n > 0 {
            effect_rows.push(row(vec![cell(fo.label()), cell(n.to_string()), cell(fo.effect())]));
        }
    }
    plan_tab.push(table(
        "Done so far, and what it brings to the match",
        &["Session", "Times", "Effect on the match"],
        effect_rows,
        "No sessions done yet for this match.",
    ));

    // ---- session guide
    let guide: Vec<_> = Focus::ALL.iter().map(|fo| row(vec![cell(fo.group()), cell(fo.label()), cell(fo.effect())])).collect();
    let guide_tab = vec![
        note("What each session does. The better the coach running it (set-piece coach, assistant, analyst), the bigger the effect. A second session on the same thing adds half as much again."),
        table("Sessions", &["Kind", "Session", "Effect on the match"], guide, ""),
    ];

    // ---- history
    let past: Vec<_> = p
        .past
        .iter()
        .rev()
        .map(|x| {
            row(vec![
                cell(crate::talk::day_text(x.date)),
                crate::career::pages::ccell(world, x.opponent),
                cell(x.sessions.iter().map(|s| s.label()).collect::<Vec<_>>().join("; ")),
                cell(x.result.clone()).tone(if x.result.starts_with("Won") {
                    "good"
                } else if x.result.starts_with("Lost") {
                    "bad"
                } else {
                    ""
                }),
            ])
        })
        .collect();
    let past_tab = vec![table("Earlier matches", &["Date", "Opponent", "Preparation", "Result"], past, "No preparation on record yet.")];

    Page {
        key: "prep".into(),
        title: "Match preparation".into(),
        intro: format!("Set-piece drills and work on {opp_name} in the days before the match. What you work on goes into the match."),
        tabs: vec![tab("next", "Next match", next_tab), tab("plan", "Plan", plan_tab), tab("guide", "Sessions", guide_tab), tab("past", "History", past_tab)],
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    if let Some(why) = can_plan(career) {
        return Err(why);
    }
    sync(world, career);
    let f = next(career).cloned().ok_or("No match is coming up.")?;
    match command {
        "plan" => {
            let date = crate::career::pages::arg_date(args, "date")?;
            let focus = Focus::from_key(arg_str(args, "focus")?).ok_or("Choose a session.")?;
            if !plan_days(career, &f).contains(&date) {
                return Err("That day cannot be planned (too late, too early or another match).".into());
            }
            let p = &mut career.extra.prep;
            if p.days.iter().any(|d| d.date == date && d.done) {
                return Err("That session has already taken place.".into());
            }
            p.days.retain(|d| d.date != date);
            p.days.push(Day { date, focus, by_assistant: false, done: false });
            p.days.sort_by_key(|d| d.date);
            Ok(format!("{}: {}.", crate::talk::day_text(date), focus.label()))
        }
        "clear" => {
            let date = crate::career::pages::arg_date(args, "date")?;
            career.extra.prep.days.retain(|d| d.date != date || d.done);
            Ok("The day is open again.".into())
        }
        "assistant" => {
            let on = args.get("on").and_then(|v| v.as_bool()).unwrap_or(true);
            career.extra.prep.assistant = on;
            Ok(if on { "Your assistant will plan any day you leave open." } else { "Days you leave open stay open." }.into())
        }
        "key_player" => {
            let id = crate::career::pages::arg_id(args, "player")?;
            let opp = opponent(career, &f);
            let p = world.player(id).filter(|p| p.club_id == Some(opp)).ok_or("Pick a player from the opponent's squad.")?;
            let name = p.person.full_name();
            career.extra.prep.key_player = Some(id);
            Ok(format!("The key-player session will be about {name}."))
        }
        "auto" => {
            let days = plan_days(career, &f);
            let mut n = 0;
            for d in days {
                if career.extra.prep.days.iter().any(|x| x.date == d) {
                    continue;
                }
                let focus = assistant_pick(world, career, &f, d);
                career.extra.prep.days.push(Day { date: d, focus, by_assistant: true, done: false });
                n += 1;
            }
            career.extra.prep.days.sort_by_key(|d| d.date);
            Ok(if n == 0 { "Every day is already planned.".into() } else { format!("Your assistant planned {n} day{}.", if n == 1 { "" } else { "s" }) })
        }
        _ => Err(format!("The preparation page has no command {command}.")),
    }
}

/// For the assistant and the home screen: the plan in one line.
pub fn summary(world: &World, career: &Career) -> Option<String> {
    let f = next(career)?;
    let opp = world.club(opponent(career, f)).map(|c| c.short_name.clone()).unwrap_or_default();
    let p = &career.extra.prep;
    let planned: Vec<&str> = if p.fixture == Some(f.id) { p.days.iter().map(|d| d.focus.label()).collect() } else { vec![] };
    Some(if planned.is_empty() { format!("Nothing planned yet for {opp}.") } else { format!("Preparation for {opp}: {}.", planned.join("; ")) })
}

/// The preparation page's badge: open days the manager could still plan.
pub fn badge(career: &Career) -> usize {
    let Some(f) = next(career) else { return 0 };
    if !career.seat.manager || career.extra.prep.assistant {
        return 0;
    }
    plan_days(career, f).iter().filter(|d| !career.extra.prep.days.iter().any(|x| x.date == **d)).count()
}
