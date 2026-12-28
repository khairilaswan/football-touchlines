//! Team analysis: style fingerprint, tactics, line-up combinations, score
//! states, goal types, fatigue, home/away and opponent styles, and the xG
//! table with the luck index.

use super::*;
use crate::career::calendar::{FixtureKind, ResultStats};
use crate::career::statlab::{Part, Venue};
use crate::matchsim::analysis::Phase;

pub fn view(ctx: &Ctx, tab: &str) -> (Vec<Control>, Vec<Panel>) {
    let controls = if matches!(tab, "style" | "luck") { Vec::new() } else { vec![ctx.season_control()] };
    let panels = match tab {
        "tactics" => tactics(ctx),
        "lineups" => lineups(ctx),
        "states" => states(ctx),
        "goals" => goal_types(ctx),
        "fatigue" => fatigue(ctx),
        "splits" => splits(ctx),
        "luck" => luck(ctx),
        _ => style(ctx),
    };
    (controls, panels)
}

/// Points, wins, draws and losses of a set of matches.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rec {
    pub p: u32,
    pub w: u32,
    pub d: u32,
    pub l: u32,
    pub gf: u32,
    pub ga: u32,
    pub xgf: f32,
    pub xga: f32,
}

impl Rec {
    pub fn add(&mut self, m: &BookMatch) {
        self.p += 1;
        match m.outcome() {
            1 => self.w += 1,
            0 => self.d += 1,
            _ => self.l += 1,
        }
        self.gf += u32::from(m.gf);
        self.ga += u32::from(m.ga);
        self.xgf += m.xg_for;
        self.xga += m.xg_against;
    }
    pub fn ppg(&self) -> f32 {
        if self.p == 0 {
            0.0
        } else {
            (3 * self.w + self.d) as f32 / self.p as f32
        }
    }
    pub fn cells(&self) -> Vec<String> {
        vec![
            self.p.to_string(),
            format!("{}-{}-{}", self.w, self.d, self.l),
            format!("{:.2}", self.ppg()),
            format!("{}-{}", self.gf, self.ga),
            format!("{:.1}-{:.1}", self.xgf, self.xga),
        ]
    }
}

pub const REC_COLS: [&str; 5] = ["Played", "W-D-L", "Pts/game", "Goals", "xG"];

fn cols(first: &[&str]) -> Vec<String> {
    first.iter().chain(REC_COLS.iter()).map(|s| s.to_string()).collect()
}

fn tone(r: &Rec) -> String {
    if r.ppg() >= 2.0 {
        "good".into()
    } else if r.ppg() < 1.0 {
        "bad".into()
    } else {
        String::new()
    }
}

// ------------------------------------------------------------ style

/// Per-game float averages for one club across league matches with recorded stats.
#[derive(Debug, Clone, Copy, Default)]
pub struct LeagueAvg {
    pub possession: f32,
    pub shots: f32,
    pub on_target: f32,
    pub xg: f32,
    pub passes: f32,
    pub pass_pct: f32,
    pub tackles: f32,
    pub fouls: f32,
    pub corners: f32,
}

/// Every league club's average numbers this season, from all results.
pub fn league_numbers(ctx: &Ctx) -> Vec<(Id, u32, LeagueAvg, LeagueAvg)> {
    let Some(comp) = ctx.world.club(ctx.career.club_id).map(|c| c.competition_id) else { return Vec::new() };
    let clubs = ctx.career.season.leagues.get(&comp).cloned().unwrap_or_default();
    let mut acc: BTreeMap<Id, (u32, [f32; 9], [f32; 9])> = BTreeMap::new();
    let vec = |s: &ResultStats| {
        [
            s.possession,
            f32::from(s.shots),
            f32::from(s.on_target),
            s.xg,
            f32::from(s.passes),
            s.pass_pct,
            f32::from(s.tackles),
            f32::from(s.fouls),
            f32::from(s.corners),
        ]
    };
    for f in ctx.career.season.fixtures.iter().filter(|f| f.competition_id == comp && f.kind == FixtureKind::League) {
        let Some(st) = f.result.as_ref().and_then(|r| r.stats) else { continue };
        for (club, mine, theirs) in [(f.home, &st[0], &st[1]), (f.away, &st[1], &st[0])] {
            let e = acc.entry(club).or_insert((0, [0.0; 9], [0.0; 9]));
            e.0 += 1;
            for (i, v) in vec(mine).iter().enumerate() {
                e.1[i] += v;
            }
            for (i, v) in vec(theirs).iter().enumerate() {
                e.2[i] += v;
            }
        }
    }
    let back = |n: u32, v: [f32; 9]| {
        let k = n.max(1) as f32;
        LeagueAvg {
            possession: v[0] / k,
            shots: v[1] / k,
            on_target: v[2] / k,
            xg: v[3] / k,
            passes: v[4] / k,
            pass_pct: v[5] / k,
            tackles: v[6] / k,
            fouls: v[7] / k,
            corners: v[8] / k,
        }
    };
    clubs.iter().filter_map(|c| acc.get(c).map(|(n, a, b)| (*c, *n, back(*n, *a), back(*n, *b)))).collect()
}

fn style(ctx: &Ctx) -> Vec<Panel> {
    let rows = league_numbers(ctx);
    let me = ctx.career.club_id;
    if rows.len() < 4 {
        return vec![empty(
            "style",
            "Style fingerprint",
            "xl",
            "The fingerprint needs a few league rounds with recorded numbers. Check back after the next matchday.",
        )];
    }
    let pt = |id: Id, x: f32, y: f32, n: u32| Point {
        x: r1(x),
        y: r2(y),
        size: 1.0,
        label: ctx.club(id),
        colour: if id == me { "accent".into() } else { "muted".into() },
        detail: format!("{n} league matches"),
        player: None,
    };
    let poss: Vec<Point> = rows.iter().map(|(id, n, a, _)| pt(*id, a.possession, a.passes, *n)).collect();
    let xg: Vec<Point> = rows.iter().map(|(id, n, a, b)| pt(*id, a.xg, b.xg, *n)).collect();
    let press: Vec<Point> = rows.iter().map(|(id, n, a, b)| pt(*id, a.tackles + a.fouls, b.pass_pct, *n)).collect();
    let avg = |f: &dyn Fn(&LeagueAvg) -> f32| rows.iter().map(|r| f(&r.2)).sum::<f32>() / rows.len() as f32;
    // Our fingerprint: percentile on each axis among the league.
    let axes: [(&str, fn(&LeagueAvg, &LeagueAvg) -> f32); 8] = [
        ("Possession", |a, _| a.possession),
        ("Passing volume", |a, _| a.passes),
        ("Pass accuracy", |a, _| a.pass_pct),
        ("Shots", |a, _| a.shots),
        ("Chance quality", |a, _| if a.shots > 0.0 { a.xg / a.shots } else { 0.0 }),
        ("Aggression", |a, _| a.tackles + a.fouls),
        ("Set-piece threat", |a, _| a.corners),
        ("Shots allowed (fewer)", |_, b| -b.shots),
    ];
    let mut values = Vec::new();
    let mut avg_vals = Vec::new();
    for (_, f) in &axes {
        let mut v: Vec<f32> = rows.iter().map(|r| f(&r.2, &r.3)).collect();
        v.sort_by(f32::total_cmp);
        let mine = rows.iter().find(|r| r.0 == me).map(|r| f(&r.2, &r.3)).unwrap_or(0.0);
        values.push(f32::from(pct_of(&v, mine)));
        avg_vals.push(50.0);
    }
    let name = ctx.world.club(me).map(|c| c.short_name.clone()).unwrap_or_default();
    // Closest in style.
    let me_v = rows.iter().find(|r| r.0 == me).map(|r| axes.iter().map(|(_, f)| f(&r.2, &r.3)).collect::<Vec<f32>>());
    let mut close: Vec<(f32, Id)> = Vec::new();
    if let Some(mv) = me_v.as_ref() {
        let sd: Vec<f32> = axes
            .iter()
            .map(|(_, f)| {
                let v: Vec<f32> = rows.iter().map(|r| f(&r.2, &r.3)).collect();
                let m = v.iter().sum::<f32>() / v.len() as f32;
                (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt().max(0.01)
            })
            .collect();
        for r in rows.iter().filter(|r| r.0 != me) {
            let d: f32 = axes.iter().enumerate().map(|(i, (_, f))| ((f(&r.2, &r.3) - mv[i]) / sd[i]).powi(2)).sum::<f32>().sqrt();
            close.push((d, r.0));
        }
        close.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let close_text = close.iter().take(3).map(|(_, id)| ctx.club(*id)).collect::<Vec<_>>().join(", ");
    vec![
        panel(
            "fingerprint",
            "Our style fingerprint",
            "l",
            Chart::Radar {
                axes: axes.iter().map(|a| a.0.to_string()).collect(),
                series: vec![
                    RadarSeries { name: "League middle".into(), colour: "muted".into(), values: avg_vals },
                    RadarSeries { name, colour: "accent".into(), values },
                ],
            },
        )
        .sub(format!("Percentile among the {} league clubs on each axis. Closest in style: {close_text}.", rows.len()))
        .help("21. Style fingerprint"),
        panel(
            "style_poss",
            "Possession and passing",
            "l",
            Chart::Scatter {
                x_label: "Possession %".into(),
                y_label: "Passes a game".into(),
                points: poss,
                x_ref: Some(avg(&|s| s.possession)),
                y_ref: Some(avg(&|s| s.passes)),
                quadrants: vec!["Few passes, much ball".into(), "Patient possession".into(), "Direct".into(), "Lots of passes, less ball".into()],
            },
        )
        .help("21. Style fingerprint"),
        panel(
            "style_xg",
            "Chances made and allowed",
            "l",
            Chart::Scatter {
                x_label: "xG for a game".into(),
                y_label: "xG against a game".into(),
                points: xg,
                x_ref: Some(avg(&|s| s.xg)),
                y_ref: None,
                quadrants: vec!["Poor at both ends".into(), "Open games".into(), "Tight games".into(), "Dominant".into()],
            },
        )
        .sub("Down and to the right is best.")
        .help("21. Style fingerprint"),
        panel(
            "style_press",
            "Aggression and what opponents manage",
            "l",
            Chart::Scatter {
                x_label: "Tackles + fouls a game".into(),
                y_label: "Opponents' pass accuracy %".into(),
                points: press,
                x_ref: None,
                y_ref: None,
                quadrants: vec!["Passive".into(), "".into(), "".into(), "Disruptive".into()],
            },
        )
        .help("21. Style fingerprint"),
    ]
}

// ------------------------------------------------------------ tactics

fn tactics(ctx: &Ctx) -> Vec<Panel> {
    let ms = ctx.season_matches();
    let mut by_tactic: BTreeMap<String, Rec> = BTreeMap::new();
    let mut by_shape: BTreeMap<String, Rec> = BTreeMap::new();
    let mut by_style: BTreeMap<String, Rec> = BTreeMap::new();
    for m in &ms {
        if let Some(d) = m.detail.as_ref() {
            by_tactic.entry(d.tactic.clone()).or_default().add(m);
        }
        if !m.formation.is_empty() {
            by_shape.entry(m.formation.clone()).or_default().add(m);
        }
        by_style.entry(m.style.clone().unwrap_or_else(|| "No style set".into())).or_default().add(m);
    }
    let table = |key: &str, title: &str, first: &str, map: &BTreeMap<String, Rec>| {
        let mut v: Vec<(&String, &Rec)> = map.iter().collect();
        v.sort_by(|a, b| b.1.p.cmp(&a.1.p));
        let rows = v.iter().map(|(k, r)| Row { cells: std::iter::once(k.to_string()).chain(r.cells()).collect(), tone: tone(r), player: None }).collect();
        panel(key, title, "xl", Chart::Table { columns: cols(&[first]), rows }).help("22. Tactic effectiveness")
    };
    let bars = {
        let mut v: Vec<(&String, &Rec)> = by_shape.iter().filter(|(_, r)| r.p >= 1).collect();
        v.sort_by(|a, b| b.1.ppg().total_cmp(&a.1.ppg()));
        Chart::Bars {
            categories: v.iter().map(|x| format!("{} ({})", x.0, x.1.p)).collect(),
            series: vec![
                BarSeries { name: "Points a game".into(), colour: "accent".into(), values: v.iter().map(|x| r2(x.1.ppg())).collect() },
                BarSeries {
                    name: "xG difference a game".into(),
                    colour: "muted".into(),
                    values: v.iter().map(|x| r2((x.1.xgf - x.1.xga) / x.1.p.max(1) as f32)).collect(),
                },
            ],
            stacked: false,
            horizontal: true,
            unit: String::new(),
        }
    };
    vec![
        table("by_tactic", "By saved tactic", "Tactic", &by_tactic),
        panel("by_shape_bars", "Formations compared", "l", bars).help("22. Tactic effectiveness"),
        table("by_shape", "By formation", "Formation", &by_shape),
        table("by_style", "By playing style", "Style", &by_style),
    ]
}

// ------------------------------------------------------------ combinations

fn lineups(ctx: &Ctx) -> Vec<Panel> {
    let ms: Vec<&BookMatch> = ctx.season_matches().into_iter().filter(|m| m.lineups).collect();
    let mut pairs: BTreeMap<(Id, Id), Rec> = BTreeMap::new();
    let mut trios: BTreeMap<(Id, Id, Id), Rec> = BTreeMap::new();
    for m in &ms {
        let st: Vec<Id> = m.players.iter().filter(|p| p.part == Part::Start).map(|p| p.id).collect();
        for i in 0..st.len() {
            for j in i + 1..st.len() {
                let (a, b) = if st[i] < st[j] { (st[i], st[j]) } else { (st[j], st[i]) };
                pairs.entry((a, b)).or_default().add(m);
                if ctx.an.level >= ADVANCED {
                    for k in j + 1..st.len() {
                        let mut t = [st[i], st[j], st[k]];
                        t.sort_unstable();
                        trios.entry((t[0], t[1], t[2])).or_default().add(m);
                    }
                }
            }
        }
    }
    let min = if ms.len() >= 15 { 5 } else { 3 };
    let mut pv: Vec<((Id, Id), Rec)> = pairs.into_iter().filter(|(_, r)| r.p >= min).collect();
    let mut tv: Vec<((Id, Id, Id), Rec)> = trios.into_iter().filter(|(_, r)| r.p >= min).collect();
    pv.sort_by(|a, b| b.1.ppg().total_cmp(&a.1.ppg()).then(b.1.p.cmp(&a.1.p)));
    tv.sort_by(|a, b| b.1.ppg().total_cmp(&a.1.ppg()).then(b.1.p.cmp(&a.1.p)));
    let base = {
        let mut r = Rec::default();
        ms.iter().for_each(|m| r.add(m));
        r
    };
    let pair_rows = |v: &[((Id, Id), Rec)]| {
        v.iter()
            .map(|((a, b), r)| Row {
                cells: std::iter::once(format!("{} + {}", ctx.name(*a), ctx.name(*b))).chain(r.cells()).collect(),
                tone: tone(r),
                player: None,
            })
            .collect::<Vec<_>>()
    };
    let trio_rows = |v: &[((Id, Id, Id), Rec)]| {
        v.iter()
            .map(|((a, b, c), r)| Row {
                cells: std::iter::once(format!("{}, {}, {}", ctx.name(*a), ctx.name(*b), ctx.name(*c))).chain(r.cells()).collect(),
                tone: tone(r),
                player: None,
            })
            .collect::<Vec<_>>()
    };
    let worst: Vec<((Id, Id), Rec)> = pv.iter().rev().take(8).cloned().collect();
    vec![
        panel(
            "pairs_best",
            "Best pairs (both started)",
            "l",
            Chart::Table { columns: cols(&["Pair"]), rows: pair_rows(&pv.iter().take(12).cloned().collect::<Vec<_>>()) },
        )
        .sub(format!("At least {min} starts together. The team's average: {:.2} points a game.", base.ppg()))
        .help("23. Lineup combinations")
        .needs(&ctx.an, STANDARD),
        panel("pairs_worst", "Pairs that struggle together", "l", Chart::Table { columns: cols(&["Pair"]), rows: pair_rows(&worst) })
            .help("23. Lineup combinations")
            .needs(&ctx.an, STANDARD),
        panel("trios", "Best trios", "xl", Chart::Table { columns: cols(&["Trio"]), rows: trio_rows(&tv.iter().take(12).cloned().collect::<Vec<_>>()) })
            .help("23. Lineup combinations")
            .needs(&ctx.an, ADVANCED),
    ]
}

// ------------------------------------------------------------ score states

fn states(ctx: &Ctx) -> Vec<Panel> {
    let ms = ctx.season_matches();
    // minutes, detail_minutes, goals for, goals against, xG for, xG against: leading, level, trailing
    let mut acc = [[0f32; 6]; 3];
    let (mut led, mut trailed) = (Rec::default(), Rec::default());
    let (mut scored_first, mut conceded_first) = (Rec::default(), Rec::default());
    for m in &ms {
        let mut goals: Vec<(u16, bool)> = m.goals.iter().map(|g| (g.minute, g.ours)).collect();
        goals.sort_by_key(|g| g.0);
        let len = m.length();
        let has_detail = m.detail.is_some();
        let state = |gf: i32, ga: i32| {
            if gf > ga {
                0
            } else if gf == ga {
                1
            } else {
                2
            }
        };
        let (mut gf, mut ga) = (0i32, 0i32);
        let mut last = 0u16;
        let (mut was_ahead, mut was_behind) = (false, false);
        for (minute, ours) in &goals {
            let minute = (*minute).min(len);
            let span = f32::from(minute.saturating_sub(last));
            let st = state(gf, ga);
            acc[st][0] += span;
            if has_detail {
                acc[st][1] += span;
            }
            last = minute;
            acc[st][if *ours { 2 } else { 3 }] += 1.0;
            if *ours {
                gf += 1;
            } else {
                ga += 1;
            }
            was_ahead |= gf > ga;
            was_behind |= ga > gf;
        }
        let rem = f32::from(len.saturating_sub(last));
        let st = state(gf, ga);
        acc[st][0] += rem;
        if has_detail {
            acc[st][1] += rem;
        }
        if was_ahead {
            led.add(m);
        }
        if was_behind {
            trailed.add(m);
        }
        match goals.first() {
            Some((_, true)) => scored_first.add(m),
            Some((_, false)) => conceded_first.add(m),
            None => {}
        }
        if let Some(d) = m.detail.as_ref() {
            for s in &d.shots {
                let (mut f, mut a) = (0, 0);
                for (mi, o) in &goals {
                    if *mi < s.minute {
                        if *o {
                            f += 1
                        } else {
                            a += 1
                        }
                    }
                }
                acc[state(f, a)][if s.us { 4 } else { 5 }] += s.xg;
            }
        }
    }
    let names = ["Leading", "Level", "Trailing"];
    let rows = (0..3)
        .map(|i| {
            let [mins, dmins, gf, ga, xf, xa] = acc[i];
            let per = |v: f32, m: f32| if m > 0.0 { format!("{:.2}", v / m * 90.0) } else { "—".into() };
            row(vec![names[i].into(), format!("{:.0}", mins), format!("{gf:.0}"), format!("{ga:.0}"), per(gf, mins), per(ga, mins), per(xf, dmins), per(xa, dmins)])
        })
        .collect();
    let total: f32 = acc.iter().map(|a| a[0]).sum::<f32>().max(1.0);
    let share = Chart::Bars {
        categories: names.iter().map(|s| s.to_string()).collect(),
        series: vec![BarSeries { name: "Share of minutes".into(), colour: "accent".into(), values: acc.iter().map(|a| r1(a[0] / total * 100.0)).collect() }],
        stacked: false,
        horizontal: false,
        unit: "%".into(),
    };
    let rec_rows = vec![
        Row { cells: std::iter::once("Scored first".to_string()).chain(scored_first.cells()).collect(), tone: tone(&scored_first), player: None },
        Row { cells: std::iter::once("Conceded first".to_string()).chain(conceded_first.cells()).collect(), tone: tone(&conceded_first), player: None },
        Row { cells: std::iter::once("Led at some point".to_string()).chain(led.cells()).collect(), tone: tone(&led), player: None },
        Row { cells: std::iter::once("Trailed at some point".to_string()).chain(trailed.cells()).collect(), tone: tone(&trailed), player: None },
    ];
    vec![
        panel("state_share", "Time in each state", "l", share).help("24. Score-state stats"),
        panel("state_results", "How games finish", "l", Chart::Table { columns: cols(&["When we…"]), rows: rec_rows }).help("24. Score-state stats"),
        panel(
            "state_table",
            "Goals and xG per 90 in each state",
            "xl",
            Chart::Table {
                columns: vec!["State", "Minutes", "Scored", "Conceded", "Scored /90", "Conceded /90", "xG for /90", "xG against /90"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                rows,
            },
        )
        .sub("xG per state counts analysed matches only.")
        .help("24. Score-state stats"),
    ]
}

// ------------------------------------------------------------ goal types

pub fn phase_index(p: Phase) -> usize {
    match p {
        Phase::OpenPlay => 0,
        Phase::Counter => 1,
        Phase::Pressing => 2,
        Phase::Cross => 3,
        Phase::SetPiece => 4,
        Phase::Penalty => 5,
    }
}

pub const PHASES: [&str; 6] = ["Open play", "Counter-attacks", "Pressing", "Crosses", "Set pieces", "Penalties"];

fn goal_types(ctx: &Ctx) -> Vec<Panel> {
    let ms = ctx.season_matches();
    let mut goals = [[0f32; 6]; 2];
    let mut xg = [[0f32; 6]; 2];
    let mut n = 0;
    for m in &ms {
        let Some(d) = m.detail.as_ref() else { continue };
        n += 1;
        for s in &d.shots {
            let side = usize::from(!s.us);
            let i = phase_index(s.phase);
            xg[side][i] += s.xg;
            if s.goal {
                goals[side][i] += 1.0;
            }
        }
    }
    if n == 0 {
        return vec![empty("goal_types", "Goals by phase", "xl", "Needs analysed matches: they start with the next match.")];
    }
    let mk = |key: &str, title: &str, v: &[[f32; 6]; 2], unit: &str| {
        panel(
            key,
            title,
            "l",
            Chart::Bars {
                categories: PHASES.iter().map(|s| s.to_string()).collect(),
                series: vec![
                    BarSeries { name: "For".into(), colour: "us".into(), values: v[0].iter().map(|x| r2(*x)).collect() },
                    BarSeries { name: "Against".into(), colour: "them".into(), values: v[1].iter().map(|x| r2(*x)).collect() },
                ],
                stacked: false,
                horizontal: true,
                unit: unit.into(),
            },
        )
        .help("25. Goals by phase")
    };
    // By 15-minute band, all matches.
    let mut bands = [[0f32; 7]; 2];
    for m in &ms {
        for g in &m.goals {
            let b = (usize::from(g.minute.saturating_sub(1)) / 15).min(6);
            bands[usize::from(!g.ours)][b] += 1.0;
        }
    }
    vec![
        mk("phase_goals", "Goals by phase", &goals, "goals").sub(format!("{n} analysed matches.")),
        mk("phase_xg", "xG by phase", &xg, "xG"),
        panel(
            "bands",
            "Goals by 15-minute spell",
            "xl",
            Chart::Bars {
                categories: vec!["1-15", "16-30", "31-45", "46-60", "61-75", "76-90", "Extra time"].into_iter().map(String::from).collect(),
                series: vec![
                    BarSeries { name: "Scored".into(), colour: "us".into(), values: bands[0].to_vec() },
                    BarSeries { name: "Conceded".into(), colour: "them".into(), values: bands[1].to_vec() },
                ],
                stacked: false,
                horizontal: false,
                unit: "goals".into(),
            },
        ),
    ]
}

// ------------------------------------------------------------ fatigue

fn fatigue(ctx: &Ctx) -> Vec<Panel> {
    let ms = ctx.season_matches();
    // Goals and xG per 90, before and after the 70th minute.
    let (mut early, mut late) = ([0f32; 4], [0f32; 4]);
    let (mut early_min, mut late_min) = (0f32, 0f32);
    let (mut early_dmin, mut late_dmin) = (0f32, 0f32);
    for m in &ms {
        let len = f32::from(m.length());
        early_min += 70.0;
        late_min += len - 70.0;
        for g in &m.goals {
            let t = if g.minute > 70 { &mut late } else { &mut early };
            t[usize::from(!g.ours)] += 1.0;
        }
        if let Some(d) = m.detail.as_ref() {
            early_dmin += 70.0;
            late_dmin += len - 70.0;
            for s in &d.shots {
                let t = if s.minute > 70 { &mut late } else { &mut early };
                t[2 + usize::from(!s.us)] += s.xg;
            }
        }
    }
    let p90 = |v: f32, mins: f32| if mins > 0.0 { r2(v / mins * 90.0) } else { 0.0 };
    let cats = vec!["Scored".to_string(), "Conceded".into(), "xG for".into(), "xG against".into()];
    let bars = Chart::Bars {
        categories: cats,
        series: vec![
            BarSeries {
                name: "Minutes 1-70".into(),
                colour: "us".into(),
                values: vec![p90(early[0], early_min), p90(early[1], early_min), p90(early[2], early_dmin), p90(early[3], early_dmin)],
            },
            BarSeries {
                name: "After 70".into(),
                colour: "bad".into(),
                values: vec![p90(late[0], late_min), p90(late[1], late_min), p90(late[2], late_dmin), p90(late[3], late_dmin)],
            },
        ],
        stacked: false,
        horizontal: false,
        unit: "per 90".into(),
    };
    // Rest between matches.
    let mut by_rest: BTreeMap<u8, Rec> = BTreeMap::new();
    for m in &ms {
        let Some(r) = m.detail.as_ref().and_then(|d| d.rest_days) else { continue };
        let k = if r <= 3 {
            0
        } else if r <= 5 {
            1
        } else {
            2
        };
        by_rest.entry(k).or_default().add(m);
    }
    let rest_names = ["3 days or fewer", "4 or 5 days", "6 days or more"];
    let rows = by_rest
        .iter()
        .map(|(k, r)| Row { cells: std::iter::once(rest_names[usize::from(*k)].to_string()).chain(r.cells()).collect(), tone: tone(r), player: None })
        .collect();
    // Players' late-game running: distance per 90 in congested weeks.
    vec![
        panel("late", "Before and after 70 minutes", "l", bars).sub("Per 90 minutes of each spell.").help("26. Fatigue impact"),
        panel("rest", "Results by days of rest", "l", Chart::Table { columns: cols(&["Rest before the match"]), rows })
            .sub("Congested weeks are the top row.")
            .help("26. Fatigue impact"),
    ]
}

// ------------------------------------------------------------ splits

fn splits(ctx: &Ctx) -> Vec<Panel> {
    let ms = ctx.season_matches();
    let mut venue: BTreeMap<&str, Rec> = BTreeMap::new();
    let mut opp_style: BTreeMap<String, Rec> = BTreeMap::new();
    let mut opp_level: BTreeMap<&str, Rec> = BTreeMap::new();
    for m in &ms {
        venue
            .entry(match m.venue {
                Venue::Home => "Home",
                Venue::Away => "Away",
                Venue::Neutral => "Neutral",
            })
            .or_default()
            .add(m);
        let st = m.detail.as_ref().and_then(|d| d.opp_style.clone()).unwrap_or_else(|| "Unknown style".into());
        opp_style.entry(st).or_default().add(m);
        let lvl = if m.opp_rep > m.our_rep + 5 {
            "Stronger sides"
        } else if m.opp_rep + 5 < m.our_rep {
            "Weaker sides"
        } else {
            "Similar sides"
        };
        opp_level.entry(lvl).or_default().add(m);
    }
    let table = |key: &str, title: &str, first: &str, rows: Vec<(String, Rec)>| {
        panel(
            key,
            title,
            "l",
            Chart::Table {
                columns: cols(&[first]),
                rows: rows.iter().map(|(k, r)| Row { cells: std::iter::once(k.clone()).chain(r.cells()).collect(), tone: tone(r), player: None }).collect(),
            },
        )
        .help("27. Home/away and opponent styles")
    };
    let v = venue.iter().map(|(k, r)| (k.to_string(), *r)).collect::<Vec<_>>();
    let ppg = Chart::Bars {
        categories: v.iter().map(|x| x.0.clone()).collect(),
        series: vec![BarSeries { name: "Points a game".into(), colour: "accent".into(), values: v.iter().map(|x| r2(x.1.ppg())).collect() }],
        stacked: false,
        horizontal: false,
        unit: String::new(),
    };
    vec![
        table("venue", "Home and away", "Venue", v.clone()),
        panel("venue_bars", "Points a game by venue", "l", ppg).help("27. Home/away split"),
        table("opp_style", "Against each opponent style", "Their style", opp_style.into_iter().collect()),
        table("opp_level", "Against stronger and weaker sides", "Opponents", opp_level.into_iter().map(|(k, r)| (k.to_string(), r)).collect()),
    ]
}

// ------------------------------------------------------------ xG table

/// Expected points from two xG totals (independent Poisson goals).
pub fn xpts(xf: f32, xa: f32) -> f32 {
    let pois = |l: f32| -> Vec<f32> {
        let l = l.max(0.01);
        let mut v = Vec::with_capacity(10);
        let mut p = (-l).exp();
        for k in 0..10 {
            v.push(p);
            p *= l / (k as f32 + 1.0);
        }
        v
    };
    let (a, b) = (pois(xf), pois(xa));
    let (mut w, mut d) = (0.0, 0.0);
    for i in 0..10 {
        for j in 0..10 {
            let p = a[i] * b[j];
            if i > j {
                w += p;
            } else if i == j {
                d += p;
            }
        }
    }
    3.0 * w + d
}

fn luck(ctx: &Ctx) -> Vec<Panel> {
    let Some(comp) = ctx.world.club(ctx.career.club_id).map(|c| c.competition_id) else { return Vec::new() };
    let table = ctx.career.table(comp);
    // (matches with xG, actual pts in those matches, xG for, xG against, xPts)
    let mut acc: BTreeMap<Id, (u32, u32, f32, f32, f32)> = BTreeMap::new();
    for f in ctx.career.season.fixtures.iter().filter(|f| f.competition_id == comp && f.kind == FixtureKind::League) {
        let Some(r) = f.result.as_ref() else { continue };
        let Some(st) = r.stats else { continue };
        let (hp, ap) = match r.home_goals.cmp(&r.away_goals) {
            std::cmp::Ordering::Greater => (3u32, 0u32),
            std::cmp::Ordering::Equal => (1u32, 1u32),
            std::cmp::Ordering::Less => (0u32, 3u32),
        };
        for (club, pts, a, b) in [(f.home, hp, st[0].xg, st[1].xg), (f.away, ap, st[1].xg, st[0].xg)] {
            let e = acc.entry(club).or_default();
            e.0 += 1;
            e.1 += pts;
            e.2 += a;
            e.3 += b;
            e.4 += xpts(a, b);
        }
    }
    if acc.is_empty() {
        return vec![empty("xg_table", "xG table", "xl", "The xG table fills in once league results with recorded numbers come in.")];
    }
    let mut rows: Vec<(usize, &crate::career::TableRow, (u32, u32, f32, f32, f32))> =
        table.iter().enumerate().map(|(i, r)| (i + 1, r, acc.get(&r.club_id).copied().unwrap_or_default())).collect();
    let mut by_xpts = rows.clone();
    by_xpts.sort_by(|a, b| b.2 .4.total_cmp(&a.2 .4));
    let xrank = |id: Id| by_xpts.iter().position(|r| r.1.club_id == id).map(|p| p + 1).unwrap_or(0);
    let me = ctx.career.club_id;
    let out_rows = rows
        .iter_mut()
        .map(|(pos, r, (n, pts_xg, xf, xa, xp))| {
            let luck = *pts_xg as f32 - *xp;
            Row {
                cells: vec![
                    pos.to_string(),
                    ctx.club(r.club_id),
                    r.played.to_string(),
                    r.points.to_string(),
                    format!("{:.1}", xp),
                    format!("{}{:.1}", if luck >= 0.0 { "+" } else { "" }, luck),
                    format!("{}-{}", r.goals_for, r.goals_against),
                    format!("{:.1}-{:.1}", xf, xa),
                    xrank(r.club_id).to_string(),
                    n.to_string(),
                ],
                tone: if r.club_id == me { "accent".into() } else { String::new() },
                player: None,
            }
        })
        .collect();
    let points: Vec<Point> = rows
        .iter()
        .map(|(_, r, (_, pts_xg, _, _, xp))| Point {
            x: r1(*xp),
            y: *pts_xg as f32,
            size: 1.0,
            label: ctx.club(r.club_id),
            colour: if r.club_id == me { "accent".into() } else { "muted".into() },
            detail: format!("luck {:+.1}", *pts_xg as f32 - xp),
            player: None,
        })
        .collect();
    let mine = rows.iter().find(|r| r.1.club_id == me);
    let mut tiles = Vec::new();
    if let Some((pos, r, (_, pts_xg, xf, xa, xp))) = mine {
        let luck = *pts_xg as f32 - xp;
        tiles = vec![
            tile("Position", pos.to_string(), format!("{} on expected points", xrank(me)), ""),
            tile("Points", r.points.to_string(), format!("expected {xp:.1}"), ""),
            tile(
                "Luck index",
                format!("{luck:+.1}"),
                if luck > 2.0 {
                    "results ahead of the chances"
                } else if luck < -2.0 {
                    "results behind the chances"
                } else {
                    "about what we deserve"
                },
                if luck > 2.0 {
                    "good"
                } else if luck < -2.0 {
                    "bad"
                } else {
                    ""
                },
            ),
            tile("Goals vs xG", format!("{}-{}", r.goals_for, r.goals_against), format!("xG {xf:.1}-{xa:.1}"), ""),
        ];
    }
    vec![
        panel("luck_tiles", "Luck index", "xl", Chart::Tiles { tiles }).help("28. xG table and luck index"),
        panel(
            "xg_table",
            "xG and expected points table",
            "xl",
            Chart::Table {
                columns: vec!["Pos", "Club", "P", "Pts", "xPts", "Luck", "Goals", "xG", "xPts rank", "Matches with xG"].into_iter().map(String::from).collect(),
                rows: out_rows,
            },
        )
        .sub("Expected points come from each match's xG. Luck is points minus expected points.")
        .help("28. xG table and luck index"),
        panel(
            "luck_scatter",
            "Points against expected points",
            "xl",
            Chart::Scatter { x_label: "Expected points".into(), y_label: "Points".into(), points, x_ref: None, y_ref: None, quadrants: Vec::new() },
        )
        .sub("Clubs above the diagonal have more points than their chances deserve."),
    ]
}
