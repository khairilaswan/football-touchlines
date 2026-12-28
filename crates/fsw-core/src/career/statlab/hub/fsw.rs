//! What only FSW can show: Performance Dynamics states against results,
//! mood and morale against performance, which talks work on which
//! personalities, and the fans' mood on Kickfeed.

use super::*;
use crate::career::kickfeed::{Author, Tone};
use crate::career::pds::Holder;
use crate::date::Date;
use crate::pds::Kind;

pub fn view(ctx: &Ctx, tab: &str) -> (Vec<Control>, Vec<Panel>) {
    let panels = match tab {
        "mood" => mood(ctx),
        "talks" => talks(ctx),
        "kickfeed" => kickfeed(ctx),
        _ => pds(ctx),
    };
    (Vec::new(), panels)
}

/// When each state was on: (holder, kind, from, until, known).
pub fn intervals(ctx: &Ctx) -> Vec<(Holder, Kind, Date, Option<Date>, bool)> {
    let mut open: Vec<(Holder, Kind, Date, bool)> = Vec::new();
    let mut out = Vec::new();
    for e in &ctx.career.pds.log {
        if e.on {
            open.push((e.who, e.kind, e.d, e.known));
        } else if let Some(i) = open.iter().position(|o| o.0 == e.who && o.1 == e.kind) {
            let o = open.remove(i);
            out.push((o.0, o.1, o.2, Some(e.d), o.3 || e.known));
        }
    }
    out.extend(open.into_iter().map(|o| (o.0, o.1, o.2, None, o.3)));
    out
}

fn active(iv: &(Holder, Kind, Date, Option<Date>, bool), d: Date) -> bool {
    iv.2 <= d && iv.3.is_none_or(|u| d <= u)
}

fn pds(ctx: &Ctx) -> Vec<Panel> {
    let ivs = intervals(ctx);
    let ms: Vec<&BookMatch> = ours(ctx.career).filter(|m| m.cat != Cat::Friendly && m.lineups).collect();
    if ivs.is_empty() || ms.is_empty() {
        return vec![empty("pds", "Player states", "xl", "No Performance Dynamics states logged at the club yet.")];
    }
    // kind -> (known, matches, rating delta sum, starts)
    let mut by_kind: BTreeMap<Kind, (bool, u32, f32, u32)> = BTreeMap::new();
    for iv in ivs.iter() {
        let Holder::Player(pid) = iv.0 else { continue };
        let e = by_kind.entry(iv.1).or_insert((false, 0, 0.0, 0));
        e.0 |= iv.4;
        e.3 += 1;
        // Baseline: player's matches while NOT carrying this active state.
        let (mut base_sum, mut base_n) = (0.0f32, 0u32);
        let mut active_ratings = Vec::new();
        for m in &ms {
            let Some(x) = m.player(pid).filter(|x| x.played() && x.rating > 0.0) else { continue };
            if active(iv, m.date) {
                active_ratings.push(x.rating);
            } else {
                base_sum += x.rating;
                base_n += 1;
            }
        }
        if base_n < 3 {
            continue;
        }
        let base = base_sum / base_n as f32;
        for r in active_ratings {
            e.1 += 1;
            e.2 += r - base;
        }
    }
    let gate = ctx.an.level >= ADVANCED;
    let mut rows: Vec<(f32, Row, String, bool)> = by_kind
        .iter()
        .map(|(k, (known, n, d, starts))| {
            let def = crate::pds::def(*k);
            let shown = *known || ctx.an.level >= ELITE;
            let name = if shown { def.name.to_string() } else { format!("Hidden {}", if def.good { "lift" } else { "drop" }) };
            let eff = if *n > 0 { d / *n as f32 } else { 0.0 };
            let eff_txt = if *n == 0 {
                "—".into()
            } else if shown || gate {
                format!("{eff:+.2}")
            } else {
                // Blurred: only the direction.
                if eff > 0.05 {
                    "up".into()
                } else if eff < -0.05 {
                    "down".into()
                } else {
                    "flat".into()
                }
            };
            (
                eff,
                Row {
                    cells: vec![name.clone(), if def.good { "Lift".into() } else { "Drop".into() }, starts.to_string(), n.to_string(), eff_txt],
                    tone: if !shown {
                        "muted".into()
                    } else if def.good {
                        "good".into()
                    } else {
                        "bad".into()
                    },
                    player: None,
                },
                name,
                shown,
            )
        })
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let with_n: Vec<&(f32, Row, String, bool)> = rows.iter().filter(|r| r.1.cells[3] != "0").collect();
    let bars = Chart::Bars {
        categories: with_n.iter().map(|r| r.2.clone()).collect(),
        series: vec![BarSeries { name: "Rating against his average".into(), colour: "accent".into(), values: with_n.iter().map(|r| r2(r.0)).collect() }],
        stacked: false,
        horizontal: true,
        unit: "rating".into(),
    };
    // Team results by the balance of states on the squad.
    let mut bands: BTreeMap<&str, super::team::Rec> = BTreeMap::new();
    for m in &ms {
        let ids: Vec<Id> = m.players.iter().filter(|p| p.part == crate::career::statlab::Part::Start).map(|p| p.id).collect();
        let mut bal = 0i32;
        for iv in ivs.iter().filter(|iv| active(iv, m.date)) {
            if let Holder::Player(p) = iv.0 {
                if ids.contains(&p) {
                    bal += if crate::pds::def(iv.1).good { 1 } else { -1 };
                }
            } else if iv.0 == Holder::Team(ctx.career.club_id) {
                bal += if crate::pds::def(iv.1).good { 2 } else { -2 };
            }
        }
        let k = if bal >= 2 {
            "More lifts than drops (2+)"
        } else if bal <= -2 {
            "More drops than lifts (2+)"
        } else {
            "Balanced"
        };
        bands.entry(k).or_default().add(m);
    }
    let hidden_n = rows.iter().filter(|r| !r.3).count();
    let mut out = vec![
        panel("pds_bars", "What each state did to ratings", "l", bars)
            .sub("Ratings while a player carried the state, against his own average.")
            .help("38. PDS analytics"),
        panel(
            "pds_table",
            "States at the club",
            "l",
            Chart::Table {
                columns: vec!["State", "Type", "Times", "Matches played with it", "Rating effect"].into_iter().map(String::from).collect(),
                rows: rows.iter().map(|r| r.1.clone()).collect(),
            },
        )
        .help("38. PDS analytics"),
        panel(
            "pds_results",
            "Results by the starting eleven's states",
            "l",
            Chart::Table {
                columns: std::iter::once("Starting eleven").chain(super::team::REC_COLS).map(String::from).collect(),
                rows: bands
                    .iter()
                    .map(|(k, r)| Row { cells: std::iter::once(k.to_string()).chain(r.cells()).collect(), tone: String::new(), player: None })
                    .collect(),
            },
        )
        .help("38. PDS analytics"),
    ];
    if hidden_n > 0 {
        out[1] = out[1].clone().note(format!("{hidden_n} hidden states are blurred: nobody has told you about them. Elite analysts can name them."));
    }
    // States on the squad right now.
    let now: Vec<Line> = ctx
        .squad()
        .iter()
        .flat_map(|p| ctx.career.pds.players.get(&p.id).into_iter().flatten().map(move |s| (p, s)))
        .map(|(p, s)| {
            let def = crate::pds::def(s.kind);
            if s.known {
                line(format!("{}: {} — {}", p.person.display_name(), def.name, s.cause), if def.good { "good" } else { "bad" })
            } else {
                line(format!("{}: something is {} him (hidden)", p.person.display_name(), if def.good { "lifting" } else { "weighing on" }), "muted")
            }
        })
        .collect();
    out.push(panel(
        "pds_now",
        "Right now",
        "l",
        Chart::Text { lines: if now.is_empty() { vec![line("No states on the squad today.", "muted")] } else { now } },
    ));
    out
}

fn mood(ctx: &Ctx) -> Vec<Panel> {
    let weeks: Vec<&crate::career::statlab::detail::Snapshot> = super::super::club_weeks(ctx.career).collect();
    let dweeks = &ctx.career.dynamics.weeks;
    let mut team = Vec::new();
    let mut coh = Vec::new();
    let mut ticks = Vec::new();
    for (i, w) in dweeks.iter().enumerate() {
        team.push((i as f32, f32::from(w.happiness)));
        coh.push((i as f32, f32::from(w.cohesion)));
        if i % 6 == 0 {
            ticks.push((i as f32, w.date.to_string()));
        }
    }
    // Results marked on the same weeks.
    let mut marks = Vec::new();
    for m in ours(ctx.career).filter(|m| m.cat != Cat::Friendly) {
        if let Some(i) = dweeks.iter().position(|w| w.date >= m.date) {
            marks.push(Mark {
                x: i as f32,
                y: None,
                label: format!("{} {}-{}", ctx.club(m.opponent_id), m.gf, m.ga),
                kind: match m.outcome() {
                    1 => "good",
                    -1 => "bad",
                    _ => "info",
                }
                .into(),
                hidden: false,
            });
        }
    }
    let mut coh_s = series("Cohesion", "muted", coh);
    coh_s.dashed = true;
    // Per player: average mood against average rating.
    let mut pts = Vec::new();
    for p in ctx.squad() {
        let moods: Vec<f32> = weeks.iter().filter_map(|w| w.players.iter().find(|x| x.id == p.id)).map(|x| f32::from(x.mood)).collect();
        let rs: Vec<f32> = ours(ctx.career)
            .filter(|m| m.season == ctx.career.season.year)
            .filter_map(|m| m.player(p.id).filter(|x| x.played() && x.rating > 0.0).map(|x| x.rating))
            .collect();
        if rs.len() < 3 {
            continue;
        }
        let mood = if moods.is_empty() { f32::from(ctx.career.talk.mood(p.id)) } else { moods.iter().sum::<f32>() / moods.len() as f32 };
        pts.push(Point {
            x: r1(mood),
            y: r2(rs.iter().sum::<f32>() / rs.len() as f32),
            size: 0.5,
            label: p.person.display_name(),
            colour: "accent".into(),
            detail: format!("{} matches", rs.len()),
            player: Some(p.id),
        });
    }
    // Correlation.
    let corr = if pts.len() >= 5 {
        let n = pts.len() as f32;
        let (mx, my) = (pts.iter().map(|p| p.x).sum::<f32>() / n, pts.iter().map(|p| p.y).sum::<f32>() / n);
        let cov: f32 = pts.iter().map(|p| (p.x - mx) * (p.y - my)).sum();
        let (vx, vy): (f32, f32) = (pts.iter().map(|p| (p.x - mx).powi(2)).sum(), pts.iter().map(|p| (p.y - my).powi(2)).sum());
        (vx > 0.0 && vy > 0.0).then(|| cov / (vx.sqrt() * vy.sqrt()))
    } else {
        None
    };
    // Results by the squad's mood that week.
    let mut bands: BTreeMap<&str, super::team::Rec> = BTreeMap::new();
    for m in ours(ctx.career).filter(|m| m.cat != Cat::Friendly) {
        let Some(w) = dweeks.iter().rev().find(|w| w.date <= m.date) else { continue };
        let k = if w.happiness >= 20 {
            "Happy squad"
        } else if w.happiness <= -10 {
            "Unhappy squad"
        } else {
            "Settled squad"
        };
        bands.entry(k).or_default().add(m);
    }
    let corr_text = match corr {
        Some(c) if c >= 0.3 => format!("Happier players have rated higher this season (correlation {c:.2})."),
        Some(c) if c <= -0.3 => format!("Oddly, the happier players have rated lower (correlation {c:.2})."),
        Some(c) => format!("Little link between mood and ratings so far (correlation {c:.2})."),
        None => "Needs a few more players with three or more matches.".into(),
    };
    vec![
        panel(
            "mood_line",
            "Squad happiness and cohesion",
            "xl",
            Chart::Line {
                x_label: "Week".into(),
                y_label: "Happiness / cohesion".into(),
                series: vec![series("Happiness", "accent", team), coh_s],
                marks,
                y_min: None,
                y_max: None,
                x_ticks: ticks,
                zero: true,
            },
        )
        .sub("Weekly readings, with results marked.")
        .help("39. Mood and morale vs performance"),
        panel(
            "mood_scatter",
            "Mood against ratings",
            "l",
            Chart::Scatter {
                x_label: "Average happiness".into(),
                y_label: "Average rating".into(),
                points: pts,
                x_ref: Some(0.0),
                y_ref: None,
                quadrants: vec![
                    "Unhappy but playing well".into(),
                    "Happy and playing well".into(),
                    "Unhappy and struggling".into(),
                    "Happy but struggling".into(),
                ],
            },
        )
        .sub(corr_text)
        .help("39. Mood and morale vs performance"),
        panel(
            "mood_results",
            "Results by squad mood",
            "l",
            Chart::Table {
                columns: std::iter::once("Mood that week").chain(super::team::REC_COLS).map(String::from).collect(),
                rows: bands
                    .iter()
                    .map(|(k, r)| Row { cells: std::iter::once(k.to_string()).chain(r.cells()).collect(), tone: String::new(), player: None })
                    .collect(),
            },
        )
        .help("39. Mood and morale vs performance"),
    ]
}

/// A broad personality type, for grouping talk reactions.
pub fn personality_type(p: &crate::model::Player) -> &'static str {
    let x = &p.hidden.personality;
    if x.temperament > 0 && x.temperament < 35 {
        "Volatile"
    } else if x.resilience > 0 && x.resilience < 35 || x.self_confidence > 0 && x.self_confidence < 35 {
        "Sensitive"
    } else if x.ambition >= 70 && x.competitiveness >= 60 {
        "Driven"
    } else if x.professionalism >= 70 {
        "Professional"
    } else {
        "Easy-going"
    }
}

fn tone_word(t: &str) -> String {
    let s = t.replace('_', " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn talks(ctx: &Ctx) -> Vec<Panel> {
    let ms: Vec<(&BookMatch, &crate::career::statlab::detail::MatchDetail)> = ctx.detailed();
    let all: Vec<_> = ms.iter().flat_map(|(m, d)| d.talks.iter().map(move |t| (*m, *d, t))).collect();
    if all.is_empty() {
        return vec![empty(
            "talks",
            "Talk effectiveness",
            "xl",
            "No talks or shouts recorded yet. Play a match live: every shout, team talk and word with a player is logged and measured here.",
        )];
    }
    // Tone: (uses, momentum change sum)
    let mut by_tone: BTreeMap<String, (u32, f32)> = BTreeMap::new();
    // (personality, tone): (uses, rating delta sum)
    let mut grid: BTreeMap<(&str, String), (u32, f32)> = BTreeMap::new();
    let mut season_avg: BTreeMap<Id, (f32, u32)> = BTreeMap::new();
    for m in ours(ctx.career).filter(|m| m.cat != Cat::Friendly && m.season == ctx.career.season.year) {
        for p in m.players.iter().filter(|p| p.played() && p.rating > 0.0) {
            let e = season_avg.entry(p.id).or_default();
            e.0 += p.rating;
            e.1 += 1;
        }
    }
    for (m, d, t) in &all {
        let at = usize::from(t.minute);
        let before: f32 = d.minutes.iter().skip(at.saturating_sub(5)).take(5.min(at)).map(|x| x[2] - x[3]).sum();
        let after: f32 = d.minutes.iter().skip(at + 1).take(5).map(|x| x[2] - x[3]).sum();
        let e = by_tone.entry(t.tone.clone()).or_default();
        e.0 += 1;
        e.1 += after - before;
        let targets: Vec<Id> = match t.player {
            Some(p) => vec![p],
            None => m.players.iter().filter(|p| p.on_at(t.minute.max(1))).map(|p| p.id).collect(),
        };
        for id in targets {
            let (Some(pl), Some(x)) = (ctx.world.player(id), m.player(id)) else { continue };
            let Some((s, n)) = season_avg.get(&id).copied().filter(|a| a.1 >= 3) else { continue };
            if x.rating <= 0.0 {
                continue;
            }
            let g = grid.entry((personality_type(pl), t.tone.clone())).or_default();
            g.0 += 1;
            g.1 += x.rating - s / n as f32;
        }
    }
    let tones: Vec<String> = by_tone.keys().cloned().collect();
    let bars = Chart::Bars {
        categories: tones.iter().map(|t| tone_word(t)).collect(),
        series: vec![BarSeries {
            name: "Pressure change in the next 5 minutes".into(),
            colour: "accent".into(),
            values: tones.iter().map(|t| by_tone.get(t).map(|(n, s)| r1(s / *n as f32)).unwrap_or(0.0)).collect(),
        }],
        stacked: false,
        horizontal: true,
        unit: "seconds in their third".into(),
    };
    let types = ["Professional", "Driven", "Easy-going", "Sensitive", "Volatile"];
    let rows = types
        .iter()
        .map(|ty| {
            let mut cells = vec![ty.to_string()];
            for t in &tones {
                cells.push(match grid.get(&(*ty, t.clone())) {
                    Some((n, s)) if *n > 0 => format!("{:+.2} ({n})", s / *n as f32),
                    _ => "—".into(),
                });
            }
            row(cells)
        })
        .collect();
    let mut best = Vec::new();
    for ty in types {
        if let Some((t, (n, s))) = grid
            .iter()
            .filter(|((p, _), (n, _))| *p == ty && *n >= 2)
            .map(|((_, t), v)| (t, v))
            .max_by(|a, b| (a.1 .1 / a.1 .0 as f32).total_cmp(&(b.1 .1 / b.1 .0 as f32)))
        {
            best.push(line(format!("{ty} players respond best to “{}” ({:+.2} rating, {n} times).", tone_word(t), s / *n as f32), "good"));
        }
    }
    if best.is_empty() {
        best.push(line("Needs a few more talks before patterns show.", "muted"));
    }
    let mut cols = vec!["Personality".to_string()];
    cols.extend(tones.iter().map(|t| tone_word(t)));
    vec![
        panel("talk_tones", "What each tone did on the pitch", "l", bars)
            .sub(format!("{} talks and shouts over {} matches.", all.len(), ms.len()))
            .help("40. Talk effectiveness"),
        panel("talk_best", "What works on whom", "l", Chart::Text { lines: best })
            .help("40. Talk effectiveness")
            .needs(&ctx.an, STANDARD),
        panel("talk_grid", "Rating against his average, by personality and tone", "xl", Chart::Table { columns: cols, rows })
            .help("40. Talk effectiveness")
            .needs(&ctx.an, STANDARD),
    ]
}

fn kickfeed(ctx: &Ctx) -> Vec<Panel> {
    let kf = &ctx.career.kickfeed;
    let weeks: Vec<&crate::career::statlab::detail::Snapshot> = super::super::club_weeks(ctx.career).collect();
    let mut mood = Vec::new();
    let mut ticks = Vec::new();
    for (i, w) in weeks.iter().enumerate() {
        mood.push((i as f32, f32::from(w.fan_mood)));
        if i % 6 == 0 {
            ticks.push((i as f32, w.date.to_string()));
        }
    }
    mood.push((weeks.len() as f32, f32::from(kf.fan_mood)));
    ticks.push((weeks.len() as f32, "Now".into()));
    let mut marks = Vec::new();
    for m in ours(ctx.career).filter(|m| m.cat != Cat::Friendly) {
        if let Some(i) = weeks.iter().position(|w| w.date >= m.date) {
            marks.push(Mark {
                x: i as f32,
                y: None,
                label: format!("{} {}-{}", ctx.club(m.opponent_id), m.gf, m.ga),
                kind: if m.outcome() > 0 {
                    "good"
                } else if m.outcome() < 0 {
                    "bad"
                } else {
                    "info"
                }
                .into(),
                hidden: false,
            });
        }
    }
    // Fans' posts by week: share that is positive.
    let mut by_week: BTreeMap<i64, (u32, u32)> = BTreeMap::new();
    let mut tones: BTreeMap<&str, u32> = BTreeMap::new();
    for p in kf.posts.iter().filter(|p| matches!(p.by, Author::Fan(_))) {
        let wk = p.d.to_days() / 7;
        let e = by_week.entry(wk).or_default();
        let (pos, neg) = match p.tone {
            Tone::Happy | Tone::Proud | Tone::Funny => (1, 0),
            Tone::Sad | Tone::Angry | Tone::Critical => (0, 1),
            _ => (0, 0),
        };
        e.0 += pos;
        e.1 += neg;
        *tones
            .entry(match p.tone {
                Tone::Happy => "Happy",
                Tone::Proud => "Proud",
                Tone::Funny => "Funny",
                Tone::Sad => "Sad",
                Tone::Angry => "Angry",
                Tone::Critical => "Critical",
                Tone::Cryptic => "Cryptic",
                Tone::Neutral => "Neutral",
            })
            .or_default() += 1;
    }
    let first = by_week.keys().next().copied().unwrap_or(0);
    let sent: Vec<(f32, f32)> =
        by_week.iter().filter(|(_, (a, b))| a + b > 0).map(|(w, (a, b))| ((w - first) as f32, r1(*a as f32 / (*a + *b) as f32 * 100.0 - 50.0) * 2.0)).collect();
    let tiles = vec![
        tile(
            "Fan mood",
            format!("{:+}", kf.fan_mood),
            "-100 to 100",
            if kf.fan_mood >= 20 {
                "good"
            } else if kf.fan_mood <= -20 {
                "bad"
            } else {
                ""
            },
        ),
        tile("Your followers", kf.followers.to_string(), "", ""),
        tile("Fan posts", tones.values().sum::<u32>().to_string(), "on Kickfeed", ""),
    ];
    vec![
        panel("kf_tiles", "Kickfeed sentiment", "xl", Chart::Tiles { tiles }).help("41. Kickfeed sentiment"),
        panel(
            "kf_mood",
            "Fan mood over time",
            "l",
            Chart::Line {
                x_label: "Week".into(),
                y_label: "Fan mood".into(),
                series: vec![series("Fan mood", "accent", mood)],
                marks,
                y_min: Some(-100.0),
                y_max: Some(100.0),
                x_ticks: ticks,
                zero: true,
            },
        )
        .help("41. Kickfeed sentiment"),
        panel(
            "kf_sent",
            "Tone of fan posts, week by week",
            "l",
            Chart::Line {
                x_label: "Week".into(),
                y_label: "Positive minus negative".into(),
                series: vec![series("Sentiment", "us", sent)],
                marks: Vec::new(),
                y_min: Some(-100.0),
                y_max: Some(100.0),
                x_ticks: Vec::new(),
                zero: true,
            },
        )
        .help("41. Kickfeed sentiment"),
        panel(
            "kf_tones",
            "Fan posts by tone",
            "l",
            Chart::Bars {
                categories: tones.keys().map(|s| s.to_string()).collect(),
                series: vec![BarSeries { name: "Posts".into(), colour: "accent".into(), values: tones.values().map(|v| *v as f32).collect() }],
                stacked: false,
                horizontal: true,
                unit: String::new(),
            },
        ),
    ]
}
