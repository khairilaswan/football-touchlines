//! Notable facts the Stat Finder finds by itself: it asks hundreds of
//! questions (each player, shape, venue, half-time score, minute window)
//! and keeps the perfect records and striking streaks, the kind a TV
//! graphic would show.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::query::{condition_words, current_run, join_clauses, select, summarise, window_words, Names, PlayerCond, Query, Summary};
use super::{back_line, ours, Part};
use crate::career::Career;
use crate::model::{Id, World};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Insight {
    pub id: String,
    /// Players, Tactics, Venue, Opposition, Match flow, Timing, Form, Team.
    pub category: String,
    /// "good" or "bad".
    pub tone: String,
    pub headline: String,
    /// The comparison that makes it stand out.
    pub detail: String,
    pub n: u32,
    pub score: f32,
    /// Opens the question in the Stat Finder.
    pub query: Query,
}

/// How many insights the screen shows at most.
const MAX: usize = 30;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fact {
    AllWon,
    Unbeaten,
    NeverWon,
    AllLost,
    NeverConceded,
    AlwaysScored,
    NeverScored,
}

const WINDOWS: [(u16, u16); 5] = [(0, 120), (0, 15), (76, 90), (0, 45), (46, 90)];

struct Cond {
    category: &'static str,
    key: String,
    player: Option<Id>,
    apply: Box<dyn Fn(&mut Query)>,
}

impl Cond {
    /// Conditions about the score itself make some facts true by
    /// definition ("we scored in every match when we scored first"): those
    /// only say something about results or the second half.
    fn allows(&self, f: Fact, w: (u16, u16)) -> bool {
        let scoreline = self.key.starts_with("ht ") || self.key.starts_with("first ") || self.key.starts_with("scored ");
        if !scoreline {
            return true;
        }
        let results = matches!(f, Fact::AllWon | Fact::Unbeaten | Fact::NeverWon | Fact::AllLost);
        results || (!self.key.starts_with("scored ") && w.0 >= 46)
    }
}

fn cond(category: &'static str, key: impl Into<String>, apply: impl Fn(&mut Query) + 'static) -> Cond {
    Cond { category, key: key.into(), player: None, apply: Box::new(apply) }
}

/// Conditions worth asking about in one season scope.
fn conditions(career: &Career, base: &Query) -> Vec<Cond> {
    let (list, _, _) = select(career, base);
    let n = list.len();
    let mut out = vec![cond("Team", "none", |_| {})];
    if n < 3 {
        return out;
    }
    out.push(cond("Venue", "home", |q| q.venue = "home".into()));
    out.push(cond("Venue", "away", |q| q.venue = "away".into()));
    for c in ["league", "cup", "continental"] {
        out.push(cond("Competition", c, move |q| q.competition = c.into()));
    }
    let mut forms: BTreeMap<String, u32> = BTreeMap::new();
    let mut backs: BTreeMap<u8, u32> = BTreeMap::new();
    let mut opp_backs: BTreeMap<u8, u32> = BTreeMap::new();
    for m in &list {
        if !m.formation.is_empty() {
            *forms.entry(m.formation.clone()).or_default() += 1;
        }
        if let Some(b) = back_line(m.defending_shape()) {
            *backs.entry(b).or_default() += 1;
        }
        if let Some(b) = back_line(&m.opp_formation) {
            *opp_backs.entry(b).or_default() += 1;
        }
    }
    // Only shapes that were not used every time (otherwise it is the team
    // fact). Back lines first: they read better than a formation name.
    for (b, c) in backs {
        if c >= 3 && (c as usize) < n {
            let v = format!("back:{b}");
            out.push(cond("Tactics", v.clone(), move |q| q.formation = v.clone()));
        }
    }
    for (f, c) in forms {
        if c >= 3 && (c as usize) < n {
            let v = format!("f:{f}");
            out.push(cond("Tactics", v.clone(), move |q| q.formation = v.clone()));
        }
    }
    for (b, c) in opp_backs {
        if c >= 3 && (c as usize) < n {
            let v = format!("back:{b}");
            out.push(cond("Opposition", format!("opp {v}"), move |q| q.opp_shape = v.clone()));
        }
    }
    for o in ["stronger", "weaker"] {
        out.push(cond("Opposition", o, move |q| q.opponent = o.into()));
    }
    for h in ["leading", "level", "behind"] {
        out.push(cond("Match flow", format!("ht {h}"), move |q| q.half_time = h.into()));
    }
    for f in ["us", "them"] {
        out.push(cond("Match flow", format!("first {f}"), move |q| q.first_goal = f.into()));
    }
    // Players: appearances, starts, goals, and absences of regulars.
    let with_lineups = list.iter().filter(|m| m.lineups).count() as u32;
    let mut apps: BTreeMap<Id, (u32, u32, u32)> = BTreeMap::new();
    for m in &list {
        for p in m.players.iter().filter(|p| p.played()) {
            let e = apps.entry(p.id).or_default();
            e.0 += 1;
            e.1 += u32::from(p.part == Part::Start);
        }
        let mut scorers: Vec<Id> = m.goals.iter().filter(|g| g.ours && !g.own_goal).map(|g| g.scorer).collect();
        scorers.sort_unstable();
        scorers.dedup();
        for s in scorers {
            apps.entry(s).or_default().2 += 1;
        }
    }
    for (id, (a, s, g)) in apps {
        let mut add = |mode: &'static str| {
            let mut c = cond("Players", format!("{mode} {id}"), move |q| q.players = vec![PlayerCond { player: id, mode: mode.into() }]);
            c.player = Some(id);
            out.push(c);
        };
        if a >= 3 && a < with_lineups {
            add("played");
        }
        if s >= 3 && s < a {
            add("started");
        }
        if g >= 3 {
            add("scored");
        }
        if with_lineups >= 6 && a * 10 >= with_lineups * 6 && with_lineups - a >= 3 {
            add("not_played");
        }
    }
    out
}

fn weight(f: Fact, window: (u16, u16)) -> f32 {
    let short = window.1 - window.0 <= 20;
    let full = window == (0, 120);
    match f {
        Fact::AllWon => 3.0,
        Fact::Unbeaten => 2.0,
        Fact::NeverWon => 1.8,
        Fact::AllLost => 2.2,
        Fact::NeverConceded if full => 3.0,
        Fact::NeverConceded if short => 1.6,
        Fact::NeverConceded => 2.2,
        Fact::AlwaysScored if full => 1.5,
        Fact::AlwaysScored if short => 3.0,
        Fact::AlwaysScored => 2.0,
        Fact::NeverScored if full => 2.5,
        Fact::NeverScored if short => 0.8,
        Fact::NeverScored => 1.5,
    }
}

/// Which facts hold for this summary, with the matches they cover.
fn facts(s: &Summary, window: (u16, u16)) -> Vec<(Fact, u32)> {
    let mut out = Vec::new();
    let full = window == (0, 120);
    let short = window.1 - window.0 <= 20;
    if full {
        if s.n >= 3 && s.w == s.n {
            out.push((Fact::AllWon, s.n));
        } else if s.n >= 5 && s.l == 0 {
            out.push((Fact::Unbeaten, s.n));
        }
        if s.n >= 3 && s.l == s.n {
            out.push((Fact::AllLost, s.n));
        } else if s.n >= 4 && s.w == 0 && s.l > 0 {
            // All draws reads as unbeaten (as the query's headline says).
            out.push((Fact::NeverWon, s.n));
        }
    }
    let e = s.exposed;
    if e >= if full { 3 } else { 4 } && s.wga == 0 {
        out.push((Fact::NeverConceded, e));
    }
    if e >= if short { 3 } else { 4 } && s.scored_in == e {
        out.push((Fact::AlwaysScored, e));
    }
    if e >= if short {
        6
    } else if full {
        3
    } else {
        4
    } && s.wgf == 0
    {
        out.push((Fact::NeverScored, e));
    }
    out
}

fn focus(f: Fact) -> &'static str {
    match f {
        Fact::NeverConceded => "conceded",
        Fact::AlwaysScored | Fact::NeverScored => "scored",
        _ => "results",
    }
}

fn good(f: Fact) -> bool {
    matches!(f, Fact::AllWon | Fact::Unbeaten | Fact::NeverConceded | Fact::AlwaysScored)
}

fn sentence(f: Fact, s: &Summary, cond: &str, window: &str) -> String {
    let c = if cond.is_empty() { String::new() } else { format!(" {cond}") };
    let w = if window.is_empty() { String::new() } else { format!(" {window}") };
    let (n, e) = (s.n, s.exposed);
    match f {
        Fact::AllWon => format!("We have won all {n} matches{c}."),
        Fact::Unbeaten => format!("We are unbeaten in all {n} matches{c} ({} won, {} drawn).", s.w, s.d),
        Fact::NeverWon => format!("We have not won any of the {n} matches{c} ({} drawn, {} lost).", s.d, s.l),
        Fact::AllLost => format!("We have lost all {n} matches{c}."),
        Fact::NeverConceded if w.is_empty() => format!("We have kept a clean sheet in all {e} matches{c}."),
        Fact::NeverConceded => format!("We have not conceded{w} in any of our {e} matches{c}."),
        Fact::AlwaysScored => format!("We have scored{w} in every one of our {e} matches{c}."),
        Fact::NeverScored if w.is_empty() => format!("We have failed to score in all {e} matches{c}."),
        Fact::NeverScored => format!("We have not scored{w} in any of our {e} matches{c}."),
    }
}

fn detail(f: Fact, base: &Summary, window: &str, scope: &str) -> String {
    if base.n == 0 {
        return String::new();
    }
    let w = if window.is_empty() { String::new() } else { format!(" {window}") };
    match focus(f) {
        "results" => format!("Overall {scope}: {}-{}-{} from {} matches, {:.2} points a game.", base.w, base.d, base.l, base.n, base.ppg),
        "conceded" => format!("Overall {scope}: conceded{w} in {} of {} matches.", base.conceded_in, base.exposed),
        _ => format!("Overall {scope}: scored{w} in {} of {} matches.", base.scored_in, base.exposed),
    }
}

/// How far the record is from the team's usual, 0 to 1.
fn contrast(f: Fact, s: &Summary, base: &Summary) -> f32 {
    let rate = |x: u32, n: u32| if n == 0 { 0.0 } else { x as f32 / n as f32 };
    match f {
        Fact::AllWon => 1.0 - rate(base.w, base.n),
        Fact::Unbeaten => rate(base.l, base.n),
        Fact::NeverWon | Fact::AllLost => rate(base.w, base.n),
        Fact::NeverConceded => rate(base.conceded_in, base.exposed),
        Fact::AlwaysScored => 1.0 - rate(base.scored_in, base.exposed),
        Fact::NeverScored => rate(base.scored_in, base.exposed),
    }
    .max(0.0)
        * if s.n == 0 { 0.0 } else { 1.0 }
}

pub fn find(world: &World, career: &Career) -> Vec<Insight> {
    let names = Names::new(world, career);
    let year = career.season.year;
    let earlier = ours(career).any(|m| m.season < year);
    let mut scopes = vec!["this"];
    if earlier {
        scopes.push("all");
    }
    // (fact, window, condition) -> matches it covered, per scope.
    let mut held: BTreeMap<(Fact, (u16, u16), String), BTreeMap<&str, u32>> = BTreeMap::new();
    let mut found: Vec<(Insight, Fact, (u16, u16), String, &str, Option<Id>)> = Vec::new();
    let mut seen = BTreeSet::new();

    for scope in &scopes {
        let base = Query { season: (*scope).into(), ..Query::default() };
        let scope_words = if *scope == "all" { "across all seasons" } else { "this season" };
        let conds = conditions(career, &base);
        // The team's own record in each window, for contrast and pruning.
        let mut team: BTreeMap<(u16, u16), Summary> = BTreeMap::new();
        for w in WINDOWS {
            let q = Query { from: w.0, to: w.1, ..base.clone() };
            let (list, _, _) = select(career, &q);
            team.insert(w, summarise(&q, &list));
        }
        for c in &conds {
            let mut q0 = base.clone();
            (c.apply)(&mut q0);
            for w in WINDOWS {
                let q = Query { from: w.0, to: w.1, ..q0.clone() };
                let (list, _, _) = select(career, &q);
                if list.is_empty() {
                    break;
                }
                let s = summarise(&q, &list);
                let base_s = &team[&w];
                // Same matches as a condition already asked (a 5-3-2 that is
                // the only back five): say it once.
                let sig = (list.iter().map(|m| (m.season, m.fixture_id)).collect::<Vec<_>>(), w, *scope);
                if !seen.insert(sig) {
                    continue;
                }
                for (f, n) in facts(&s, w) {
                    if !c.allows(f, w) {
                        continue;
                    }
                    // A perfect record for the whole team makes every subset
                    // perfect too: keep only the team fact.
                    if c.key != "none" && facts(base_s, w).iter().any(|(bf, _)| *bf == f) {
                        continue;
                    }
                    held.entry((f, w, c.key.clone())).or_default().insert(scope, n);
                    let q = Query { focus: focus(f).into(), ..q.clone() };
                    let window = window_words(&q);
                    let clauses = condition_words(&names, &q);
                    let mut score = weight(f, w) * n as f32 + 6.0 * contrast(f, &s, base_s);
                    if c.key == "none" {
                        score += 3.0;
                    }
                    let id = format!("{:?}|{}|{}|{}-{}", focus(f), scope, c.key, w.0, w.1);
                    found.push((
                        Insight {
                            id,
                            category: if c.key == "none" && w != (0, 120) { "Timing".into() } else { c.category.into() },
                            tone: if good(f) { "good".into() } else { "bad".into() },
                            headline: sentence(f, &s, &join_clauses(&clauses), &window),
                            detail: if c.key == "none" { String::new() } else { detail(f, base_s, &window, scope_words) },
                            n,
                            score,
                            query: q,
                        },
                        f,
                        w,
                        c.key.clone(),
                        scope,
                        c.player,
                    ));
                }
            }
        }
    }

    // A fact that holds across all seasons over more matches than this
    // season says more; when the counts match, "this season" reads better.
    found.retain(|(_, f, w, key, scope, _)| {
        let by = &held[&(*f, *w, key.clone())];
        match (*scope, by.get("this"), by.get("all")) {
            ("this", Some(t), Some(a)) => a <= t,
            ("all", Some(t), Some(a)) => a > t,
            _ => true,
        }
    });
    // A clean sheet every game already says no goals in any window.
    let full_clean: BTreeSet<(String, &str)> =
        found.iter().filter(|(_, f, w, ..)| *f == Fact::NeverConceded && *w == (0, 120)).map(|(_, _, _, k, s, _)| (k.clone(), *s)).collect();
    let full_blank: BTreeSet<(String, &str)> =
        found.iter().filter(|(_, f, w, ..)| *f == Fact::NeverScored && *w == (0, 120)).map(|(_, _, _, k, s, _)| (k.clone(), *s)).collect();
    found.retain(|(_, f, w, k, s, _)| {
        *w == (0, 120)
            || !(*f == Fact::NeverConceded && full_clean.contains(&(k.clone(), *s)) || *f == Fact::NeverScored && full_blank.contains(&(k.clone(), *s)))
    });
    // A whole half without conceding covers its first or last 15 minutes.
    let halves: BTreeSet<(Fact, String, &str, u16)> =
        found.iter().filter(|(_, _, w, ..)| *w == (0, 45) || *w == (46, 90)).map(|(_, f, w, k, s, _)| (*f, k.clone(), *s, w.0)).collect();
    found.retain(|(_, f, w, k, s, _)| match *w {
        (0, 15) => !halves.contains(&(*f, k.clone(), *s, 0)),
        (76, 90) => !halves.contains(&(*f, k.clone(), *s, 46)),
        _ => true,
    });

    found.sort_by(|a, b| b.0.score.total_cmp(&a.0.score).then(a.0.id.cmp(&b.0.id)));
    let mut per_player: BTreeMap<Id, u32> = BTreeMap::new();
    let mut per_cat: BTreeMap<String, u32> = BTreeMap::new();
    let mut out: Vec<Insight> = Vec::new();
    for (ins, _, _, _, _, player) in found {
        if let Some(p) = player {
            let c = per_player.entry(p).or_default();
            if *c >= 2 {
                continue;
            }
            *c += 1;
        }
        let c = per_cat.entry(ins.category.clone()).or_default();
        if *c >= 8 {
            continue;
        }
        *c += 1;
        out.push(ins);
        if out.len() >= MAX {
            break;
        }
    }

    // The current run.
    let q = Query::default();
    let (list, _, _) = select(career, &q);
    let run = current_run(&list);
    let streak = list.iter().rev().take_while(|m| m.outcome() >= 0).count().max(list.iter().rev().take_while(|m| m.outcome() <= 0).count());
    if streak >= 4 && !run.is_empty() {
        let good = list.last().is_some_and(|m| m.outcome() >= 0) && !run.starts_with("Without") && !run.starts_with("Lost");
        out.insert(
            0,
            Insight {
                id: "form|run".into(),
                category: "Form".into(),
                tone: if good { "good" } else { "bad" }.into(),
                headline: format!("Current run: {run}."),
                detail: format!("In {} competitive matches this season.", list.len()),
                n: streak as u32,
                score: 100.0,
                query: q,
            },
        );
    }
    out
}
