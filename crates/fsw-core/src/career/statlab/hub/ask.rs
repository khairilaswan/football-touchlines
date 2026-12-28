//! Ask the analyst: a question in plain words ("how is Saka's form?",
//! "do we fade late?", "what are Arsenal's weaknesses?") answered in a few
//! sentences with the chart that shows it.

use super::*;
use crate::career::statlab::query::{self, PlayerCond, Query};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Answer {
    pub question: String,
    pub text: String,
    pub panels: Vec<Panel>,
    /// Where the full analysis lives: (screen, tab, arguments).
    pub open: Option<(String, String, Value)>,
    /// Other questions to try.
    pub suggestions: Vec<String>,
}

fn norm(s: &str) -> String {
    format!(
        " {} ",
        s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

fn has(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| t.contains(w))
}

/// Players of ours (or scouted ones) named in the question, best matches first (up to 2).
fn find_players(ctx: &Ctx, t: &str) -> Vec<Id> {
    let mut matches: Vec<(usize, Id)> = Vec::new();
    let consider = |p: &crate::model::Player, matches: &mut Vec<(usize, Id)>, bonus: usize| {
        let full = norm(&p.person.full_name());
        let last = norm(&p.person.last_name);
        let score = if full.trim().len() >= 3 && t.contains(&full) {
            100 + full.len()
        } else if last.trim().len() >= 3 && t.contains(&last) {
            50 + last.len()
        } else {
            return;
        } + bonus;
        matches.push((score, p.id));
    };
    for p in ctx.squad() {
        consider(p, &mut matches, 10);
    }
    if matches.len() < 2 {
        for p in ctx.world.players.iter().filter(|p| p.club_id != Some(ctx.career.club_id) && crate::career::recruit::knowledge(ctx.world, ctx.career, p) >= 30) {
            consider(p, &mut matches, 0);
        }
    }
    matches.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out = Vec::new();
    for (_, id) in matches {
        if !out.contains(&id) {
            out.push(id);
            if out.len() == 2 {
                break;
            }
        }
    }
    out
}

fn find_club(ctx: &Ctx, t: &str) -> Option<Id> {
    let mut best: Option<(usize, Id)> = None;
    for c in ctx.world.clubs.iter().filter(|c| c.id != ctx.career.club_id) {
        for n in [&c.name, &c.short_name] {
            let k = norm(n);
            if k.trim().len() >= 3 && t.contains(&k) && best.is_none_or(|b| k.len() > b.0) {
                best = Some((k.len(), c.id));
            }
        }
    }
    best.map(|b| b.1)
}

pub fn suggestions() -> Vec<String> {
    vec![
        "How did the last match go?".into(),
        "Are we unlucky this season?".into(),
        "Do we fade after 70 minutes?".into(),
        "Which pairs work best together?".into(),
        "What are the next opponent's weaknesses?".into(),
        "Which talks work on which players?".into(),
        "Who is overpaid for his minutes?".into(),
        "How do we score our goals?".into(),
    ]
}

/// Answers a question.
pub fn ask(world: &World, career: &Career, question: &str) -> Answer {
    let t = norm(question);
    let null = Value::Null;
    let an = analyst(world, career);
    let ctx = Ctx::new(world, career, an, &null);
    let players_found = find_players(&ctx, &t);
    let player = players_found.first().copied();
    let club = find_club(&ctx, &t);
    let next_opp = career.next_fixture().map(|f| if f.home == career.club_id { f.away } else { f.home });

    // (screen, tab, args)
    let mut route: Option<(&str, &str, Value)> = None;
    let pid = |id: Id| serde_json::json!({ "player": id.to_string() });

    if let Some(id) = player {
        // "won every game when X played" style questions go to the Stat Finder.
        if has(
            &t,
            &[
                " when he plays",
                " when he played",
                " when he starts",
                " with him",
                " without him",
                " when he doesn t",
                " record with",
                " won every",
                " lost when",
                " never lost",
            ],
        ) {
            let q = Query {
                players: vec![PlayerCond {
                    player: id,
                    mode: if has(&t, &[" without", " doesn t", " does not", " didn t"]) { "not_played".into() } else { "played".into() },
                }],
                ..Query::default()
            };
            let r = query::run(world, career, &q);
            let text = r.headline.clone();
            return Answer {
                question: question.into(),
                text,
                panels: Vec::new(),
                open: Some(("stats".into(), "finder".into(), serde_json::to_value(&q).unwrap_or(Value::Null))),
                suggestions: suggestions(),
            };
        }
        let tab = if has(&t, &[" form", " playing well", " lately", " recent", " ratings", " rating"]) {
            "form"
        } else if has(&t, &[" role", " fit", " position", " where should", " best role"]) {
            "role"
        } else if has(&t, &[" tired", " workload", " minutes", " rest", " injury risk", " fatigue", " sprints", " distance"]) {
            "workload"
        } else if has(&t, &[" value", " worth", " price"]) {
            "value"
        } else if has(&t, &[" potential", " develop", " peak", " improve", " future", " growth"]) {
            "development"
        } else if has(&t, &[" similar", " replace", " replacement", " like him", " alternative"]) {
            "similar"
        } else if has(&t, &[" consistent", " consistency", " big games", " hidden", " injury prone", " dirty"]) {
            "hidden"
        } else if has(&t, &[" compare", " versus", " vs ", " better than"]) {
            "compare"
        } else {
            "profile"
        };
        let args = if tab == "compare" && players_found.len() >= 2 {
            serde_json::json!({ "player": id.to_string(), "compare": [players_found[1].to_string()] })
        } else {
            pid(id)
        };
        route = Some(("player", tab, args));
    }
    if route.is_none() {
        let explicit_opp = has(&t, &[" opponent", " opposition", " next match", " next game", " head to head", " h2h", " record against"]);
        let opp_words = explicit_opp || has(&t, &[" them ", " their ", " weakness", " strengths", " manager"]);
        if club.is_some() || (next_opp.is_some() && (explicit_opp || (opp_words && !has(&t, &[" our ", " we "])))) {
            let opp = club.or(next_opp).unwrap();
            let tab = if has(&t, &[" head to head", " h2h", " record against", " against them", " beaten them", " beat them", " history"]) {
                "h2h"
            } else if has(&t, &[" manager", " coach", " boss"]) {
                "manager"
            } else if has(&t, &[" when do they", " tend", " late goals", " concede", " habits", " pattern"]) {
                "tendencies"
            } else {
                "report"
            };
            route = Some(("opposition", tab, serde_json::json!({ "opponent": opp.to_string() })));
        }
    }
    if route.is_none() {
        let pick = |words: &[&str]| has(&t, words);
        route = Some(if pick(&[" unlucky", " lucky", " luck", " deserve", " xg table", " expected points", " xpts"]) {
            ("team", "luck", Value::Null)
        } else if pick(&[" fade", " late", " after 70", " tired", " fatigue", " stamina", " congested", " rest days"]) {
            ("team", "fatigue", Value::Null)
        } else if pick(&[" pair", " pairs", " partnership", " together", " combination", " trio"]) {
            ("team", "lineups", Value::Null)
        } else if pick(&[" score first", " scoring first", " leading", " trailing", " behind", " ahead", " comeback", " score state"]) {
            ("team", "states", Value::Null)
        } else if pick(&[" how do we score", " goals come", " counter", " counters", " pressing goals", " crosses", " goal types", " open play"]) {
            ("team", "goals", Value::Null)
        } else if pick(&[" home", " away", " opponent style", " stronger sides", " weaker sides"]) {
            ("team", "splits", Value::Null)
        } else if pick(&[" formation", " tactic", " tactics", " system", " shape", " style works"]) {
            ("team", "tactics", Value::Null)
        } else if pick(&[" style", " fingerprint", " how do we play", " compared to the league"]) {
            ("team", "style", Value::Null)
        } else if pick(&[" set piece", " set pieces", " corner", " corners", " free kick", " routine"]) {
            ("match", "set_pieces", Value::Null)
        } else if pick(&[" momentum", " shout", " shouts"]) && !pick(&[" which talks", " talks work"]) {
            ("match", "overview", Value::Null)
        } else if pick(&[" talk", " talks", " team talk", " personalit"]) {
            ("fsw", "talks", Value::Null)
        } else if pick(&[" state", " states", " pds", " performance dynamics", " lifted", " hidden"]) {
            ("fsw", "pds", Value::Null)
        } else if pick(&[" mood", " happy", " happiness", " morale", " cohesion"]) {
            ("fsw", "mood", Value::Null)
        } else if pick(&[" fans", " kickfeed", " supporters", " sentiment"]) {
            ("fsw", "kickfeed", Value::Null)
        } else if pick(&[" wage", " wages", " overpaid", " cost", " salary", " per minute"]) {
            ("club", "wages", Value::Null)
        } else if pick(&[" transfer", " signing", " signings", " bought", " sold", " roi", " fee"]) {
            ("club", "transfers", Value::Null)
        } else if pick(&[" academy", " youth", " youngster", " pipeline", " prospects"]) {
            ("club", "academy", Value::Null)
        } else if pick(&[" injur", " injuries", " injured", " physio", " medical"]) {
            ("club", "injuries", Value::Null)
        } else if pick(&[" age", " old", " contract", " contracts", " expiring"]) {
            ("club", "age", Value::Null)
        } else if pick(&[" press", " ppda", " win the ball", " danger", " where do they shoot"]) {
            ("match", "pressing", Value::Null)
        } else if pick(&[" shot", " shots", " chances"]) {
            ("match", "shots", Value::Null)
        } else if pick(&[" pass", " passing", " network"]) {
            ("match", "passing", Value::Null)
        } else if pick(&[" heat", " positions", " where did"]) {
            ("match", "heat", Value::Null)
        } else if pick(&[" replay", " clip", " highlights", " watch", " goal again"]) {
            ("match", "replays", Value::Null)
        } else if pick(&[" last match", " last game", " the match", " player of the match", " potm", " man of the match", " xg"]) {
            ("match", "overview", Value::Null)
        } else {
            return Answer {
                question: question.into(),
                text: "I'm not sure what to look at for that. Try naming a player, an opponent, or a topic such as luck, late goals, set pieces, pairs, talks or wages.".into(),
                panels: Vec::new(),
                open: None,
                suggestions: suggestions(),
            };
        });
    }
    let (screen, tab, args) = route.unwrap();
    let Ok(view) = section(world, career, screen, tab, &args) else {
        return Answer {
            question: question.into(),
            text: "The analysts could not build that view.".into(),
            panels: Vec::new(),
            open: None,
            suggestions: suggestions(),
        };
    };
    let usable: Vec<Panel> = view.panels.iter().filter(|p| p.locked.is_none()).cloned().collect();
    let text = summarise(&usable, &view);
    // The chart: the first graphic panel, plus a table or text that explains it.
    let mut panels: Vec<Panel> = Vec::new();
    if let Some(p) = usable.iter().find(|p| !matches!(p.chart, Chart::Tiles { .. } | Chart::Text { .. } | Chart::Table { .. })) {
        panels.push(p.clone());
    }
    if let Some(p) = usable.iter().find(|p| matches!(p.chart, Chart::Tiles { .. } | Chart::Text { .. })) {
        panels.insert(0, p.clone());
    }
    if panels.is_empty() {
        panels.extend(usable.iter().take(2).cloned());
    }
    for p in &mut panels {
        p.size = if matches!(p.chart, Chart::Tiles { .. }) { "xl".into() } else { "l".into() };
    }
    Answer { question: question.into(), text, panels, open: Some((screen.into(), tab.into(), view.args.clone())), suggestions: suggestions() }
}

/// A few sentences from the panels: their tiles, lines and subtitles.
fn summarise(panels: &[Panel], view: &SectionView) -> String {
    let tab = view.tabs.iter().find(|t| t.key == view.tab).map(|t| t.label.clone()).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for p in panels {
        match &p.chart {
            Chart::Tiles { tiles } => {
                let s: Vec<String> = tiles
                    .iter()
                    .take(4)
                    .map(|t| {
                        if t.detail.is_empty() {
                            format!("{} {}", t.label.to_lowercase(), t.value)
                        } else {
                            format!("{} {} ({})", t.label.to_lowercase(), t.value, t.detail)
                        }
                    })
                    .collect();
                if !s.is_empty() {
                    out.push(capital(&s.join(", ")) + ".");
                }
            }
            Chart::Text { lines } => {
                out.extend(lines.iter().take(3).map(|l| l.text.clone()));
            }
            _ => {
                if !p.sub.is_empty() && out.len() < 4 {
                    out.push(p.sub.clone());
                }
            }
        }
        if out.len() >= 5 {
            break;
        }
    }
    if out.is_empty() {
        format!("Here is the {} view.", tab.to_lowercase())
    } else {
        out.join(" ")
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Words that make a message to the assistant an analytics question.
pub fn is_question(text: &str) -> bool {
    let t = norm(text);
    has(
        &t,
        &[
            " analyst",
            " analytics",
            " analyse",
            " analyze",
            " analysis",
            " stats on",
            " numbers on",
            " xg",
            " ppda",
            " heat map",
            " heatmap",
            " pass network",
            " shot map",
            " momentum",
            " percentile",
            " radar",
            " luck index",
            " expected points",
        ],
    ) || (has(&t, &[" how is", " how s", " how are", " why do we", " do we ", " are we ", " which ", " who is ", " what are "])
        && has(
            &t,
            &[
                " form",
                " unlucky",
                " lucky",
                " fade",
                " late goals",
                " pairs",
                " partnership",
                " weaknesses",
                " overpaid",
                " score our goals",
                " talks work",
                " concede early",
                " set pieces",
            ],
        ))
}
