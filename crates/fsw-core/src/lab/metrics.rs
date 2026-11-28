//! The lab's metric catalogue and how each metric is worked out.
//!
//! Every metric has a value for each side (home, away). The match value
//! combines the two as the catalogue says (a sum, a mean or a ratio of two
//! other metrics), and real-football bands apply to the match value. The
//! same function measures a finished match and a match in progress, so the
//! dashboard is live at any speed.

use serde::Serialize;

use super::probe::Probe;
use crate::matchsim::analysis::Phase;
use crate::matchsim::engine::{LivePlayer, Note, NoteKind};
use crate::matchsim::{EventKind, MatchAnalysis, MatchEvent, TeamStats};
use crate::model::Id;

/// How the two sides' values make the match value.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Combine {
    Sum,
    Mean,
    /// The home value (the away value is its mirror, e.g. field tilt).
    Home,
    /// sum(numerator) / sum(denominator) x scale.
    Ratio {
        num: &'static str,
        den: &'static str,
        scale: f64,
    },
}

/// One metric.
#[derive(Debug, Clone, Serialize)]
pub struct MetricDef {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    /// "n" (a count or number), "pct", "m", "km", "ms" (m/s), "xg".
    pub unit: &'static str,
    /// Decimals to show.
    pub dp: u8,
    pub combine: Combine,
    /// Real-football band for the match value, when there is one.
    pub band: Option<(f64, f64)>,
    /// Where it comes from: "stats", "analysis", "probe", "events" or "result".
    pub source: &'static str,
    pub doc: &'static str,
}

const fn m(
    id: &'static str,
    label: &'static str,
    group: &'static str,
    unit: &'static str,
    dp: u8,
    combine: Combine,
    source: &'static str,
    doc: &'static str,
) -> MetricDef {
    MetricDef { id, label, group, unit, dp, combine, band: None, source, doc }
}

const fn banded(mut d: MetricDef, lo: f64, hi: f64) -> MetricDef {
    d.band = Some((lo, hi));
    d
}

use Combine::{Home, Mean, Sum};

const fn ratio(num: &'static str, den: &'static str, scale: f64) -> Combine {
    Combine::Ratio { num, den, scale }
}

/// Every metric, in the order match rows store them.
pub static CATALOGUE: &[MetricDef] = &[
    // Result
    banded(m("goals", "Goals", "Result", "n", 2, Sum, "stats", "Goals scored."), 2.5, 3.3),
    m("goal_diff", "Goal difference", "Result", "n", 2, Mean, "result", "Goals scored minus goals conceded (the match value is 0)."),
    m("win", "Win", "Result", "pct", 1, Sum, "result", "1 for a win (after penalties): the series average is the win rate."),
    m("draw", "Draw", "Result", "pct", 1, Mean, "result", "1 for a draw before penalties."),
    m("points", "Points", "Result", "n", 2, Sum, "result", "3 for a win, 1 for a draw."),
    // Match stats
    m("xg", "Expected goals", "Match", "xg", 2, Sum, "stats", "Expected goals from every shot."),
    banded(m("shots", "Shots", "Match", "n", 1, Sum, "stats", "Shots, blocked ones included."), 20.0, 30.0),
    banded(m("on_target", "Shots on target", "Match", "n", 1, Sum, "stats", "Shots that would go in without the keeper."), 7.0, 10.5),
    m("possession", "Possession", "Match", "pct", 0, Mean, "stats", "Share of time on the ball."),
    banded(m("passes", "Passes", "Match", "n", 0, Sum, "stats", "Passes tried."), 850.0, 1000.0),
    m("passes_completed", "Passes completed", "Match", "n", 0, Sum, "stats", "Passes that reached a team-mate."),
    banded(
        m(
            "pass_pct",
            "Pass completion",
            "Match",
            "pct",
            1,
            ratio("passes_completed", "passes", 100.0),
            "stats",
            "Completed passes as a share of passes tried.",
        ),
        80.0,
        86.0,
    ),
    m("tackles", "Tackles", "Match", "n", 1, Sum, "stats", "Tackles won."),
    banded(m("fouls", "Fouls", "Match", "n", 1, Sum, "stats", "Fouls given."), 18.0, 26.0),
    banded(m("corners", "Corners", "Match", "n", 1, Sum, "stats", "Corners won."), 8.0, 12.0),
    banded(m("yellows", "Yellow cards", "Match", "n", 2, Sum, "stats", "Bookings."), 2.5, 5.0),
    banded(m("reds", "Red cards", "Match", "n", 2, Sum, "stats", "Sendings-off."), 0.0, 0.25),
    // Passing
    m("passes_short", "Short passes", "Passing", "n", 0, Sum, "analysis", "Passes under 15 m."),
    m("passes_short_lost", "Short passes lost", "Passing", "n", 0, Sum, "analysis", "Short passes that did not reach a team-mate (intercepted or out)."),
    m(
        "short_lost_pct",
        "Short passes lost %",
        "Passing",
        "pct",
        1,
        ratio("passes_short_lost", "passes_short", 100.0),
        "analysis",
        "Share of short passes lost. Real football: the safest kind.",
    ),
    m("passes_medium", "Medium passes", "Passing", "n", 0, Sum, "analysis", "Passes of 15 to 30 m."),
    m("passes_medium_lost", "Medium passes lost", "Passing", "n", 0, Sum, "analysis", "Medium passes that did not reach a team-mate."),
    m(
        "medium_lost_pct",
        "Medium passes lost %",
        "Passing",
        "pct",
        1,
        ratio("passes_medium_lost", "passes_medium", 100.0),
        "analysis",
        "Share of medium passes lost.",
    ),
    m("passes_long", "Long passes", "Passing", "n", 0, Sum, "analysis", "Passes over 30 m."),
    m("passes_long_lost", "Long passes lost", "Passing", "n", 0, Sum, "analysis", "Long passes that did not reach a team-mate."),
    m("long_lost_pct", "Long passes lost %", "Passing", "pct", 1, ratio("passes_long_lost", "passes_long", 100.0), "analysis", "Share of long passes lost."),
    banded(
        m(
            "long_share",
            "Long ball share",
            "Passing",
            "pct",
            1,
            ratio("passes_long", "passes_recorded", 100.0),
            "analysis",
            "Long passes as a share of all passes.",
        ),
        7.0,
        15.0,
    ),
    m("passes_recorded", "Passes recorded", "Passing", "n", 0, Sum, "analysis", "Passes in the analysis (open play and set pieces)."),
    m("passes_own_third", "Passes from own third", "Passing", "n", 0, Sum, "analysis", "Passes started in the side's own third."),
    m("completed_own_third", "Completed from own third", "Passing", "n", 0, Sum, "analysis", "Of those, completed."),
    banded(
        m(
            "pct_own_third",
            "Completion from own third",
            "Passing",
            "pct",
            1,
            ratio("completed_own_third", "passes_own_third", 100.0),
            "analysis",
            "Completion of passes started in the own third.",
        ),
        88.0,
        96.0,
    ),
    m("passes_mid_third", "Passes from middle third", "Passing", "n", 0, Sum, "analysis", "Passes started in the middle third."),
    m("completed_mid_third", "Completed from middle third", "Passing", "n", 0, Sum, "analysis", "Of those, completed."),
    m(
        "pct_mid_third",
        "Completion from middle third",
        "Passing",
        "pct",
        1,
        ratio("completed_mid_third", "passes_mid_third", 100.0),
        "analysis",
        "Completion of passes started in the middle third.",
    ),
    m("passes_final_third", "Passes from final third", "Passing", "n", 0, Sum, "analysis", "Passes started in the final third."),
    m("completed_final_third", "Completed from final third", "Passing", "n", 0, Sum, "analysis", "Of those, completed."),
    m(
        "pct_final_third",
        "Completion from final third",
        "Passing",
        "pct",
        1,
        ratio("completed_final_third", "passes_final_third", 100.0),
        "analysis",
        "Completion of passes started in the final third.",
    ),
    m(
        "progressive",
        "Progressive passes",
        "Passing",
        "n",
        1,
        Sum,
        "analysis",
        "Completed passes that moved the ball a tenth of the pitch towards goal into the opponent's 60%.",
    ),
    m("key_passes", "Key passes", "Passing", "n", 1, Sum, "analysis", "Passes after which the receiver shot."),
    m("crosses", "Crosses", "Passing", "n", 1, Sum, "analysis", "Crosses tried."),
    m("cutbacks", "Cut-backs", "Passing", "n", 1, Sum, "analysis", "Cut-backs tried."),
    m("switches", "Switches of play", "Passing", "n", 1, Sum, "analysis", "Long passes across the pitch."),
    m("through_balls", "Through balls", "Passing", "n", 1, Sum, "analysis", "Through balls tried."),
    m("forward_share", "Forward passes", "Passing", "pct", 1, Mean, "analysis", "Share of passes played forwards."),
    // Possession and pressing
    m("possession_lost", "Possession lost", "Possession", "n", 0, Sum, "probe", "Times the ball went from this side to the other (from the frames)."),
    m("live_possession", "Possession (frames)", "Possession", "pct", 1, Mean, "probe", "Share of frames on the ball, measured from player positions."),
    m("high_turnovers", "High turnovers", "Possession", "n", 1, Sum, "analysis", "Balls taken off a settled opponent within 40 m of their goal."),
    m("counter_press_wins", "Counter-press wins", "Possession", "n", 1, Sum, "analysis", "Balls won back within five seconds of losing them."),
    banded(
        m("ppda", "PPDA", "Possession", "n", 1, Mean, "analysis", "Opponent passes in their own 60% per defensive action there: lower means a harder press."),
        8.0,
        15.0,
    ),
    m("field_tilt", "Field tilt", "Possession", "pct", 1, Home, "analysis", "Share of final-third possession."),
    banded(m("ball_in_play", "Ball in play", "Possession", "pct", 1, Mean, "probe", "Share of match time with the ball moving."), 52.0, 66.0),
    banded(m("offsides", "Offsides", "Possession", "n", 1, Sum, "analysis", "Times caught offside."), 2.5, 6.0),
    // Shooting
    m("xg_per_shot", "xG per shot", "Shooting", "xg", 3, ratio("xg", "shots", 1.0), "stats", "Average chance quality."),
    m("conversion", "Conversion", "Shooting", "pct", 1, ratio("goals", "shots", 100.0), "stats", "Goals per shot."),
    m("shots_in_box", "Shots in the box", "Shooting", "n", 1, Sum, "analysis", "Shots from inside the penalty area."),
    m("long_shots", "Long shots", "Shooting", "n", 1, Sum, "analysis", "Shots from more than 25 m."),
    m("headers", "Headed shots", "Shooting", "n", 1, Sum, "analysis", "Shots with the head."),
    m("big_chances", "Big chances", "Shooting", "n", 2, Sum, "analysis", "Shots worth 0.35 xG or more."),
    m("big_chances_missed", "Big chances missed", "Shooting", "n", 2, Sum, "analysis", "Big chances not scored."),
    m("sp_goals", "Set-piece goals", "Shooting", "n", 2, Sum, "analysis", "Goals from corners, free kicks and throws (not penalties)."),
    banded(
        m(
            "sp_goal_share",
            "Set-piece goal share",
            "Shooting",
            "pct",
            1,
            ratio("sp_goals_all", "goals", 100.0),
            "analysis",
            "Goals from set pieces and penalties as a share of all goals (real: about 28%).",
        ),
        20.0,
        36.0,
    ),
    m("sp_goals_all", "Dead-ball goals", "Shooting", "n", 2, Sum, "analysis", "Set-piece and penalty goals."),
    m("pen_goals", "Penalty goals", "Shooting", "n", 2, Sum, "events", "Goals from penalties."),
    m("counter_goals", "Counter-attack goals", "Shooting", "n", 2, Sum, "analysis", "Goals from counter-attacks."),
    m("own_goals", "Own goals", "Shooting", "n", 2, Sum, "events", "Own goals that went this side's way."),
    m("woodwork", "Woodwork", "Shooting", "n", 2, Sum, "events", "Shots off the post or bar."),
    // Defending
    m("interceptions", "Interceptions", "Defending", "n", 1, Sum, "analysis", "Passes cut out."),
    m("clearances", "Clearances", "Defending", "n", 1, Sum, "analysis", "Clearances."),
    m("aerials_won", "Aerials won", "Defending", "n", 1, Sum, "analysis", "Headers won."),
    m("block_length", "Block length", "Defending", "m", 1, Mean, "probe", "Out of possession: deepest to highest outfielder."),
    m("block_width", "Block width", "Defending", "m", 1, Mean, "probe", "Out of possession: touchline to touchline spread."),
    m("line_height", "Line height", "Defending", "m", 1, Mean, "probe", "Out of possession: how far the last outfielder stands from his goal."),
    m("near5", "Defenders within 5 m", "Defending", "n", 2, Mean, "probe", "Out of possession: outfielders within 5 m of the ball."),
    m("near10", "Defenders within 10 m", "Defending", "n", 2, Mean, "probe", "Out of possession: outfielders within 10 m of the ball."),
    m("swarm", "Swarming", "Defending", "pct", 1, Mean, "probe", "Out of possession: four or more outfielders within 10 m of the ball."),
    banded(
        m(
            "st_own_third",
            "Strikers in own third",
            "Defending",
            "pct",
            1,
            Mean,
            "probe",
            "Strikers inside their own third while the opponent has the ball there.",
        ),
        0.0,
        25.0,
    ),
    m("def_most_adv", "Defender most advanced", "Defending", "pct", 1, Mean, "probe", "In possession: a defender is the furthest forward."),
    m("st_behind_cb", "Striker behind centre-back", "Defending", "pct", 2, Mean, "probe", "In possession: a striker is deeper than a centre-back."),
    m("team_length", "Team length (in possession)", "Defending", "m", 1, Mean, "probe", "In possession: deepest to highest outfielder."),
    m("team_width", "Team width (in possession)", "Defending", "m", 1, Mean, "probe", "In possession: touchline spread."),
    // Goalkeepers
    m("saves", "Saves", "Goalkeepers", "n", 1, Sum, "events", "Saves made."),
    m("gk_depth_ip", "Keeper depth (in possession)", "Goalkeepers", "m", 1, Mean, "probe", "Keeper's distance from his goal line while his side has the ball."),
    m(
        "gk_depth_oop",
        "Keeper depth (out of possession)",
        "Goalkeepers",
        "m",
        1,
        Mean,
        "probe",
        "Keeper's distance from his goal line while the opponent has the ball.",
    ),
    banded(m("gk_beyond25", "Keeper beyond 25 m", "Goalkeepers", "pct", 2, Mean, "probe", "Keeper more than 25 m from his line."), 0.0, 0.1),
    m("gk_out_box_calm", "Keeper out of box (calm)", "Goalkeepers", "pct", 2, Mean, "probe", "Keeper outside his box while the ball is more than 45 m away."),
    m(
        "gk_danger_off",
        "Keeper off line (danger)",
        "Goalkeepers",
        "pct",
        1,
        Mean,
        "probe",
        "Keeper more than 6 m off his line while the opponent has the ball within 30 m of goal.",
    ),
    // Physical
    banded(m("distance", "Distance per outfielder", "Physical", "km", 2, Mean, "probe", "Kilometres run per outfield player (from the frames)."), 10.0, 12.0),
    m("gk_distance", "Keeper distance", "Physical", "km", 2, Mean, "probe", "Kilometres run by the keepers."),
    m("high_speed", "High-speed running", "Physical", "pct", 2, Mean, "probe", "Share of outfield running above 5.5 m/s."),
    banded(m("sprinting", "Sprinting", "Physical", "pct", 2, Mean, "probe", "Share of outfield running above 7 m/s."), 0.0, 1.3),
    m("sprints", "Sprints", "Physical", "n", 0, Sum, "analysis", "Bursts above sprinting speed."),
    banded(m("restart_still", "Still at restarts", "Physical", "pct", 1, Mean, "probe", "Outfield players standing still while play is stopped."), 0.0, 40.0),
    m("restart_speed", "Speed at restarts", "Physical", "ms", 2, Mean, "probe", "Mean outfield speed while play is stopped."),
    m("runs", "Forward runs", "Physical", "n", 1, Sum, "probe", "Attackers' forward runs of 1.5 s or more above 5 m/s."),
    m("fitness_end", "Fitness now", "Physical", "pct", 1, Mean, "stats", "Average match fitness of the players on the pitch."),
    m("energy_end", "Energy now", "Physical", "pct", 1, Mean, "stats", "Average short-burst energy of the players on the pitch."),
    m("overdrafting", "Overdrafting", "Physical", "n", 1, Sum, "stats", "Players on the pitch pushing through on an empty tank."),
    m("subs", "Substitutions", "Physical", "n", 1, Sum, "events", "Substitutions made."),
    m("injuries", "Injuries", "Physical", "n", 2, Sum, "events", "Players injured."),
    // Referee and set pieces
    m("penalties", "Penalties awarded", "Set pieces", "n", 2, Sum, "events", "Penalties given to this side."),
    m("free_kicks", "Shooting free kicks", "Set pieces", "n", 1, Sum, "events", "Free kicks close enough to shoot from."),
    m("throw_ins", "Throw-ins", "Set pieces", "n", 1, Sum, "events", "Throw-ins taken."),
    m("goal_kicks", "Goal kicks", "Set pieces", "n", 1, Sum, "events", "Goal kicks taken."),
    m("sp_shots", "Set-piece shots", "Set pieces", "n", 1, Sum, "analysis", "Set pieces that ended in a shot."),
    m("sp_xg", "Set-piece xG", "Set pieces", "xg", 2, Sum, "analysis", "Expected goals from set pieces."),
    m("advantages", "Advantage played", "Set pieces", "n", 1, Sum, "events", "Fouls on this side waved on for advantage."),
    m("var_disallowed", "VAR disallowed", "Set pieces", "n", 2, Sum, "events", "Goals struck off after a VAR review."),
    m("tactical_fouls", "Tactical fouls", "Set pieces", "n", 2, Sum, "events", "Cynical fouls to stop a counter."),
    // Game state
    m("xg_level", "xG while level", "Game state", "xg", 2, Sum, "analysis", "Expected goals from shots taken with the scores level."),
    m("xg_ahead", "xG while ahead", "Game state", "xg", 2, Sum, "analysis", "Expected goals from shots taken while winning."),
    m("xg_behind", "xG while behind", "Game state", "xg", 2, Sum, "analysis", "Expected goals from shots taken while losing."),
    m("late_goals", "Goals after 75'", "Game state", "n", 2, Sum, "events", "Goals in the last quarter of normal time and beyond."),
];

/// The position of a metric in [`CATALOGUE`].
pub fn index(id: &str) -> Option<usize> {
    CATALOGUE.iter().position(|m| m.id == id)
}

/// Values for every metric, [home, away], in catalogue order.
pub type Values = Vec<[f32; 2]>;

/// The match value of a metric from a row of values.
pub fn match_value(values: &Values, i: usize) -> f64 {
    let d = &CATALOGUE[i];
    let v = values.get(i).copied().unwrap_or([0.0, 0.0]);
    match d.combine {
        Combine::Sum => f64::from(v[0]) + f64::from(v[1]),
        Combine::Mean => (f64::from(v[0]) + f64::from(v[1])) / 2.0,
        Combine::Home => f64::from(v[0]),
        Combine::Ratio { num, den, scale } => {
            let (Some(n), Some(dn)) = (index(num), index(den)) else { return 0.0 };
            let (a, b) = (values.get(n).copied().unwrap_or_default(), values.get(dn).copied().unwrap_or_default());
            let den = f64::from(b[0]) + f64::from(b[1]);
            if den > 0.0 {
                (f64::from(a[0]) + f64::from(a[1])) / den * scale
            } else {
                0.0
            }
        }
    }
}

/// One side's value of a metric ("home", "away", "match" or "diff").
pub fn scoped_value(values: &Values, i: usize, scope: &str) -> f64 {
    let v = values.get(i).copied().unwrap_or_default();
    match scope {
        "home" => f64::from(v[0]),
        "away" => f64::from(v[1]),
        "diff" => f64::from(v[0]) - f64::from(v[1]),
        _ => match_value(values, i),
    }
}

/// Everything a measurement reads.
pub struct Inputs<'a> {
    pub score: [u8; 2],
    pub penalties: Option<(u8, u8)>,
    pub finished: bool,
    pub stats: &'a [TeamStats; 2],
    pub analysis: Option<&'a MatchAnalysis>,
    pub probe: Option<&'a Probe>,
    pub events: &'a [MatchEvent],
    pub notes: &'a [Note],
    /// Players as the live snapshot has them (for fitness and energy).
    pub players: &'a [LivePlayer],
    pub pitch: (f32, f32),
    /// The team a player is on.
    pub team_of: &'a dyn Fn(Id) -> Option<usize>,
}

/// Works out every metric.
pub fn measure(i: &Inputs) -> Values {
    let mut out: Values = vec![[0.0, 0.0]; CATALOGUE.len()];
    let mut set = |id: &str, t: usize, v: f32| {
        if let Some(k) = index(id) {
            out[k][t] = if v.is_finite() { v } else { 0.0 };
        }
    };
    let (l, w) = i.pitch;
    let winner = if i.finished {
        if i.score[0] != i.score[1] {
            Some(usize::from(i.score[1] > i.score[0]))
        } else {
            i.penalties.map(|(h, a)| usize::from(a > h))
        }
    } else if i.score[0] != i.score[1] {
        Some(usize::from(i.score[1] > i.score[0]))
    } else {
        None
    };
    for t in 0..2 {
        let o = 1 - t;
        let s = &i.stats[t];
        let gd = f32::from(i.score[t]) - f32::from(i.score[o]);
        set("goals", t, f32::from(i.score[t]));
        set("goal_diff", t, gd);
        set("win", t, if winner == Some(t) { 1.0 } else { 0.0 });
        set("draw", t, if i.score[0] == i.score[1] { 1.0 } else { 0.0 });
        set(
            "points",
            t,
            if gd > 0.0 {
                3.0
            } else if gd == 0.0 {
                1.0
            } else {
                0.0
            },
        );
        set("xg", t, s.xg);
        set("shots", t, f32::from(s.shots));
        set("on_target", t, f32::from(s.on_target));
        set("possession", t, s.possession);
        set("passes", t, f32::from(s.passes));
        set("passes_completed", t, f32::from(s.passes_completed));
        set("pass_pct", t, if s.passes > 0 { f32::from(s.passes_completed) / f32::from(s.passes) * 100.0 } else { 0.0 });
        set("tackles", t, f32::from(s.tackles));
        set("fouls", t, f32::from(s.fouls));
        set("corners", t, f32::from(s.corners));
        set("yellows", t, f32::from(s.yellow));
        set("reds", t, f32::from(s.red));
        set("xg_per_shot", t, if s.shots > 0 { s.xg / f32::from(s.shots) } else { 0.0 });
        set("conversion", t, if s.shots > 0 { f32::from(i.score[t]) / f32::from(s.shots) * 100.0 } else { 0.0 });
    }

    if let Some(an) = i.analysis {
        let mut c = [[0f32; 16]; 2];
        for p in &an.passes {
            let t = usize::from(p.team.min(1));
            let len = (((p.x1 - p.x0) * l).powi(2) + ((p.y1 - p.y0) * w).powi(2)).sqrt();
            let band = if len < 15.0 {
                0
            } else if len <= 30.0 {
                1
            } else {
                2
            };
            c[t][band * 2] += 1.0;
            if !p.completed {
                c[t][band * 2 + 1] += 1.0;
            }
            let third = if p.x0 < 1.0 / 3.0 {
                0
            } else if p.x0 < 2.0 / 3.0 {
                1
            } else {
                2
            };
            c[t][6 + third * 2] += 1.0;
            if p.completed {
                c[t][7 + third * 2] += 1.0;
            }
            c[t][12] += 1.0;
        }
        for t in 0..2 {
            let ct = &c[t];
            let pc = |a: f32, b: f32| if b > 0.0 { a / b * 100.0 } else { 0.0 };
            set("passes_short", t, ct[0]);
            set("passes_short_lost", t, ct[1]);
            set("short_lost_pct", t, pc(ct[1], ct[0]));
            set("passes_medium", t, ct[2]);
            set("passes_medium_lost", t, ct[3]);
            set("medium_lost_pct", t, pc(ct[3], ct[2]));
            set("passes_long", t, ct[4]);
            set("passes_long_lost", t, ct[5]);
            set("long_lost_pct", t, pc(ct[5], ct[4]));
            set("passes_recorded", t, ct[12]);
            set("long_share", t, pc(ct[4], ct[12]));
            set("passes_own_third", t, ct[6]);
            set("completed_own_third", t, ct[7]);
            set("pct_own_third", t, pc(ct[7], ct[6]));
            set("passes_mid_third", t, ct[8]);
            set("completed_mid_third", t, ct[9]);
            set("pct_mid_third", t, pc(ct[9], ct[8]));
            set("passes_final_third", t, ct[10]);
            set("completed_final_third", t, ct[11]);
            set("pct_final_third", t, pc(ct[11], ct[10]));
            let ta = &an.teams[t];
            set("crosses", t, f32::from(ta.crosses));
            set("cutbacks", t, f32::from(ta.cutbacks));
            set("switches", t, f32::from(ta.switches));
            set("through_balls", t, f32::from(ta.through_balls));
            set("offsides", t, f32::from(ta.offsides));
            set("counter_press_wins", t, f32::from(ta.counter_press_wins));
            set("high_turnovers", t, f32::from(ta.high_turnovers));
            let dirs: u32 = ta.directions.iter().map(|d| u32::from(*d)).sum();
            set("forward_share", t, if dirs > 0 { f32::from(ta.directions[0]) / dirs as f32 * 100.0 } else { 0.0 });
            // PPDA: the opponent's passes in their own 60% per defensive action of ours in that area.
            let actions = an.actions.iter().filter(|a| usize::from(a.team) == t && a.x >= 0.4).count() as f32;
            let opp_build = f32::from(an.teams[1 - t].build_passes);
            set("ppda", t, if actions > 0.0 { opp_build / actions } else { opp_build });
        }
        set("field_tilt", 0, an.field_tilt);
        set("field_tilt", 1, 100.0 - an.field_tilt);
        let mut per = [[0f32; 8]; 2];
        for p in &an.players {
            let t = usize::from(p.team.min(1));
            per[t][0] += f32::from(p.progressive);
            per[t][1] += f32::from(p.key_passes);
            per[t][2] += f32::from(p.interceptions);
            per[t][3] += f32::from(p.clearances);
            per[t][4] += f32::from(p.aerials_won);
            per[t][5] += f32::from(p.sprints);
        }
        for t in 0..2 {
            set("progressive", t, per[t][0]);
            set("key_passes", t, per[t][1]);
            set("interceptions", t, per[t][2]);
            set("clearances", t, per[t][3]);
            set("aerials_won", t, per[t][4]);
            set("sprints", t, per[t][5]);
        }
        // Shots: where from, how, and the score when they were taken.
        let goal_minutes: Vec<(u16, usize)> =
            i.events.iter().filter_map(|e| matches!(e.kind, EventKind::Goal { .. }).then_some((e.minute, usize::from(e.team.min(1))))).collect();
        let mut sh = [[0f32; 12]; 2];
        for s in &an.shots {
            let t = usize::from(s.team.min(1));
            let dist = (((1.0 - s.x) * l).powi(2) + ((s.y - 0.5) * w).powi(2)).sqrt();
            let in_box = (1.0 - s.x) * l <= 16.5 && ((s.y - 0.5) * w).abs() <= 20.16;
            if in_box {
                sh[t][0] += 1.0;
            }
            if dist > 25.0 {
                sh[t][1] += 1.0;
            }
            if s.header {
                sh[t][2] += 1.0;
            }
            if s.xg >= 0.35 {
                sh[t][3] += 1.0;
                if !s.goal {
                    sh[t][4] += 1.0;
                }
            }
            if s.goal && (s.set_piece || s.phase == Phase::SetPiece) && s.phase != Phase::Penalty {
                sh[t][5] += 1.0;
            }
            if s.goal && s.phase == Phase::Counter {
                sh[t][6] += 1.0;
            }
            let mut g = [0u8; 2];
            for (m, team) in &goal_minutes {
                if *m < s.minute {
                    g[*team] += 1;
                }
            }
            let k = match g[t].cmp(&g[1 - t]) {
                std::cmp::Ordering::Equal => 7,
                std::cmp::Ordering::Greater => 8,
                std::cmp::Ordering::Less => 9,
            };
            sh[t][k] += s.xg;
        }
        for sp in &an.set_pieces {
            let t = usize::from(sp.team.min(1));
            if sp.shot {
                sh[t][10] += 1.0;
            }
            sh[t][11] += sp.xg;
        }
        for t in 0..2 {
            set("shots_in_box", t, sh[t][0]);
            set("long_shots", t, sh[t][1]);
            set("headers", t, sh[t][2]);
            set("big_chances", t, sh[t][3]);
            set("big_chances_missed", t, sh[t][4]);
            set("sp_goals", t, sh[t][5]);
            set("counter_goals", t, sh[t][6]);
            set("xg_level", t, sh[t][7]);
            set("xg_ahead", t, sh[t][8]);
            set("xg_behind", t, sh[t][9]);
            set("sp_shots", t, sh[t][10]);
            set("sp_xg", t, sh[t][11]);
        }
    }

    let mut ev = [[0f32; 8]; 2];
    for e in i.events {
        let t = usize::from(e.team.min(1));
        match &e.kind {
            EventKind::Goal { penalty, own_goal, .. } if e.team < 2 => {
                if *penalty {
                    ev[t][0] += 1.0;
                }
                if *own_goal {
                    ev[t][1] += 1.0;
                }
                if e.minute >= 75 {
                    ev[t][2] += 1.0;
                }
            }
            EventKind::Save { keeper } => {
                if let Some(k) = (i.team_of)(*keeper) {
                    ev[k][3] += 1.0;
                }
            }
            EventKind::Substitution { .. } if e.team < 2 => ev[t][4] += 1.0,
            EventKind::Injury { player } => {
                if let Some(k) = (i.team_of)(*player) {
                    ev[k][5] += 1.0;
                }
            }
            _ => {}
        }
    }
    let mut nt = [[0f32; 9]; 2];
    for n in i.notes {
        let t = usize::from(n.team.min(1));
        let o = 1 - t;
        match &n.kind {
            NoteKind::Woodwork { player, .. } => {
                if let Some(k) = (i.team_of)(*player) {
                    nt[k][0] += 1.0;
                }
            }
            NoteKind::Penalty { .. } => nt[t][1] += 1.0,
            NoteKind::FreeKick { .. } => nt[t][2] += 1.0,
            NoteKind::ThrowIn { .. } => nt[t][3] += 1.0,
            NoteKind::GoalKick { .. } => nt[t][4] += 1.0,
            // The note is about the fouling side; the advantage goes to the other.
            NoteKind::Advantage { .. } => nt[o][5] += 1.0,
            NoteKind::VarDisallowed { scorer, .. } => {
                if let Some(k) = (i.team_of)(*scorer) {
                    nt[k][6] += 1.0;
                }
            }
            NoteKind::TacticalFoul { .. } => nt[t][7] += 1.0,
            _ => {}
        }
    }
    for t in 0..2 {
        set("pen_goals", t, ev[t][0]);
        set("own_goals", t, ev[t][1]);
        set("late_goals", t, ev[t][2]);
        set("saves", t, ev[t][3]);
        set("subs", t, ev[t][4]);
        set("injuries", t, ev[t][5]);
        set("woodwork", t, nt[t][0]);
        set("penalties", t, nt[t][1]);
        set("free_kicks", t, nt[t][2]);
        set("throw_ins", t, nt[t][3]);
        set("goal_kicks", t, nt[t][4]);
        set("advantages", t, nt[t][5]);
        set("var_disallowed", t, nt[t][6]);
        set("tactical_fouls", t, nt[t][7]);
    }
    if let Some(k) = index("sp_goals") {
        let sp = out[k];
        if let Some(j) = index("sp_goals_all") {
            out[j] = [sp[0] + ev[0][0], sp[1] + ev[1][0]];
        }
    }

    // Fitness and energy of the players on the pitch now.
    let mut fe = [[0f32; 4]; 2];
    for p in i.players.iter().filter(|p| p.on_pitch) {
        let t = usize::from(p.team.min(1));
        fe[t][0] += p.fitness;
        fe[t][1] += p.energy;
        fe[t][2] += 1.0;
        if p.overdrafting {
            fe[t][3] += 1.0;
        }
    }
    let mut set = |id: &str, t: usize, v: f32| {
        if let Some(k) = index(id) {
            out[k][t] = if v.is_finite() { v } else { 0.0 };
        }
    };
    for t in 0..2 {
        if fe[t][2] > 0.0 {
            set("fitness_end", t, fe[t][0] / fe[t][2] * 100.0);
            set("energy_end", t, fe[t][1] / fe[t][2] * 100.0);
        }
        set("overdrafting", t, fe[t][3]);
    }

    if let Some(p) = i.probe {
        let bip = p.ball_in_play_pct();
        for t in 0..2 {
            let q = p.team(t);
            set("possession_lost", t, q.possession_lost);
            set("live_possession", t, q.possession_pct);
            set("ball_in_play", t, bip);
            set("block_length", t, q.block_length_m);
            set("block_width", t, q.block_width_m);
            set("line_height", t, q.line_height_m);
            set("near5", t, q.near5);
            set("near10", t, q.near10);
            set("swarm", t, q.swarm_pct);
            set("st_own_third", t, q.st_own_third_pct);
            set("def_most_adv", t, q.def_most_adv_pct);
            set("st_behind_cb", t, q.st_behind_cb_pct);
            set("team_length", t, q.team_length_ip_m);
            set("team_width", t, q.team_width_ip_m);
            set("gk_depth_ip", t, q.gk_depth_ip_m);
            set("gk_depth_oop", t, q.gk_depth_oop_m);
            set("gk_beyond25", t, q.gk_beyond25_pct);
            set("gk_out_box_calm", t, q.gk_out_box_calm_pct);
            set("gk_danger_off", t, q.gk_danger_off_pct);
            set("distance", t, q.distance_km);
            set("gk_distance", t, q.gk_distance_km);
            set("high_speed", t, q.high_speed_pct);
            set("sprinting", t, q.sprint_pct);
            set("restart_still", t, q.restart_still_pct);
            set("restart_speed", t, q.restart_speed);
            set("runs", t, q.runs);
        }
    }
    out
}

/// One player's match so far, for the player table.
#[derive(Debug, Clone, Serialize)]
pub struct PlayerRow {
    pub id: Id,
    pub team: u8,
    pub number: u8,
    pub position: crate::model::Position,
    pub on_pitch: bool,
    pub minutes: u16,
    pub rating: f32,
    pub goals: u8,
    pub assists: u8,
    pub shots: u16,
    pub xg: f32,
    pub xa: f32,
    pub passes: u16,
    pub pass_pct: f32,
    pub key_passes: u16,
    pub progressive: u16,
    pub touches: u16,
    pub dribbles: u16,
    pub tackles: u16,
    pub interceptions: u16,
    pub clearances: u16,
    pub aerials_won: u16,
    pub distance_km: f32,
    pub sprints: u16,
    pub fitness: f32,
    pub energy: f32,
    pub overdrafting: bool,
    pub yellow: u8,
    pub red: bool,
    pub injured: bool,
}

pub fn player_rows(players: &[LivePlayer], an: Option<&MatchAnalysis>) -> Vec<PlayerRow> {
    players
        .iter()
        .filter(|p| p.minutes > 0 || p.on_pitch)
        .map(|p| {
            let a = an.and_then(|a| a.players.iter().find(|x| x.id == p.id));
            let g = |f: fn(&crate::matchsim::analysis::PlayerAnalysis) -> u16| a.map(f).unwrap_or(0);
            let passes = g(|a| a.passes);
            PlayerRow {
                id: p.id,
                team: p.team,
                number: p.number,
                position: p.position,
                on_pitch: p.on_pitch,
                minutes: p.minutes,
                rating: p.rating,
                goals: p.goals,
                assists: p.assists,
                shots: g(|a| a.shots),
                xg: a.map(|a| a.xg).unwrap_or(0.0),
                xa: a.map(|a| a.xa).unwrap_or(0.0),
                passes,
                pass_pct: if passes > 0 { f32::from(g(|a| a.passes_completed)) / f32::from(passes) * 100.0 } else { 0.0 },
                key_passes: g(|a| a.key_passes),
                progressive: g(|a| a.progressive),
                touches: g(|a| a.touches),
                dribbles: g(|a| a.dribbles),
                tackles: g(|a| a.tackles),
                interceptions: g(|a| a.interceptions),
                clearances: g(|a| a.clearances),
                aerials_won: g(|a| a.aerials_won),
                distance_km: a.map(|a| a.distance / 1000.0).unwrap_or(0.0),
                sprints: g(|a| a.sprints),
                fitness: p.fitness,
                energy: p.energy,
                overdrafting: p.overdrafting,
                yellow: p.yellow,
                red: p.red,
                injured: p.injured,
            }
        })
        .collect()
}
