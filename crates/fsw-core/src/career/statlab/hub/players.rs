//! Player analysis: radar and percentile bars against the league in his
//! position, form with Performance Dynamics states, role fit, comparison,
//! similar players, workload, development, value and hidden-stat hints.

use super::*;
use crate::career::statlab::Part;
use crate::model::Attributes;
use crate::rng::hash_str;
use crate::tactics::roles::{roles_for, Role};

/// What the analysts saw of a player in the matches they analysed.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub matches: u32,
    pub minutes: u32,
    pub touches: u32,
    pub passes: u32,
    pub passes_completed: u32,
    pub tackles: u32,
    pub interceptions: u32,
    pub shots: u32,
    pub xg: f32,
    pub goals: u32,
    pub assists: u32,
    pub distance: f32,
    pub sprints: u32,
    pub rating_sum: f32,
}

/// Every player's numbers in the analysed matches of a season (ours and
/// opponents').
pub fn seen(ctx: &Ctx, season: Option<i32>) -> BTreeMap<Id, Seen> {
    let mut out: BTreeMap<Id, Seen> = BTreeMap::new();
    for (m, d) in ctx.detailed() {
        if season.is_some_and(|y| y != m.season) || m.cat == Cat::Friendly {
            continue;
        }
        for p in &d.players {
            let s = out.entry(p.id).or_default();
            s.matches += 1;
            s.minutes += u32::from(p.minutes);
            s.touches += u32::from(p.touches);
            s.passes += u32::from(p.passes);
            s.passes_completed += u32::from(p.passes_completed);
            s.tackles += u32::from(p.tackles);
            s.interceptions += u32::from(p.interceptions);
            s.shots += u32::from(p.shots);
            s.xg += p.xg;
            s.goals += u32::from(p.goals);
            s.assists += u32::from(p.assists);
            s.distance += p.distance;
            s.sprints += u32::from(p.sprints);
            s.rating_sum += p.rating;
        }
    }
    out
}

/// League-wide season lines (every competition added up).
#[derive(Debug, Clone, Default)]
pub struct Season {
    pub apps: u32,
    pub minutes: u32,
    pub goals: u32,
    pub assists: u32,
    pub rating_sum: f32,
    pub yellow: u32,
    pub clean_sheets: u32,
    pub best: u32,
}

pub fn season_lines(ctx: &Ctx) -> BTreeMap<Id, Season> {
    let mut out: BTreeMap<Id, Season> = BTreeMap::new();
    for table in ctx.career.season.stats.values() {
        for (id, l) in table {
            let s = out.entry(*id).or_default();
            s.apps += u32::from(l.apps);
            s.minutes += l.minutes;
            s.goals += u32::from(l.goals);
            s.assists += u32::from(l.assists);
            s.rating_sum += l.rating_sum;
            s.yellow += u32::from(l.yellow);
            s.clean_sheets += u32::from(l.clean_sheets);
            s.best += u32::from(l.best);
        }
    }
    out
}

fn player_pick<'a>(ctx: &Ctx<'a>) -> Option<&'a crate::model::Player> {
    ctx.arg_id("player").and_then(|id| ctx.world.player(id)).or_else(|| {
        let mut s = ctx.squad();
        s.sort_by_key(|p| std::cmp::Reverse(p.ability));
        s.into_iter().find(|p| p.position != Position::GK)
    })
}

/// Every player the club knows: the squad, then scouted players.
fn known_options(ctx: &Ctx) -> Vec<Opt> {
    let mut v: Vec<Opt> =
        ctx.squad().iter().map(|p| Opt { value: p.id.to_string(), label: p.person.display_name(), detail: Some(format!("{:?}, ours", p.position)) }).collect();
    let mut others: Vec<(&crate::model::Player, u8)> = ctx
        .world
        .players
        .iter()
        .filter(|p| p.club_id != Some(ctx.career.club_id) && crate::career::recruit::knowledge(ctx.world, ctx.career, p) >= 30)
        .map(|p| (p, crate::career::market::known_ability(ctx.world, ctx.career, p).0))
        .collect();
    others.sort_by_key(|(p, est)| (std::cmp::Reverse(*est), std::cmp::Reverse(p.value), p.id));
    for (p, _) in others.into_iter().take(300) {
        let club = p.club_id.map(|c| ctx.club(c)).unwrap_or_else(|| "free agent".into());
        v.push(Opt { value: p.id.to_string(), label: p.person.display_name(), detail: Some(format!("{:?}, {club} (scouted)", p.position)) });
    }
    v
}

pub fn view(ctx: &Ctx, tab: &str) -> (Vec<Control>, Vec<Panel>) {
    let Some(p) = player_pick(ctx) else {
        return (Vec::new(), vec![empty("none", "No players", "xl", "There is no squad to analyse.")]);
    };
    let known = (tab == "compare").then(|| known_options(ctx));
    let mut controls = vec![select(
        "player",
        "Player",
        known.clone().unwrap_or_else(|| ctx.player_options()),
        p.id.to_string(),
    )];
    let panels = match tab {
        "form" => form(ctx, p),
        "role" => role_fit(ctx, p),
        "compare" => {
            let mut picked = ctx.args_list("compare");
            if picked.is_empty() {
                // Default: him and the best others in his position.
                picked = ctx.squad().iter().filter(|q| q.position == p.position && q.id != p.id).take(1).map(|q| q.id.to_string()).collect();
            }
            picked.retain(|x| *x != p.id.to_string());
            picked.truncate(3);
            controls.push(Control {
                key: "compare".into(),
                label: "Compare with".into(),
                kind: "multi".into(),
                options: known.unwrap_or_default(),
                value: picked.clone(),
                max: 3,
            });
            let ids: Vec<Id> = std::iter::once(p.id).chain(picked.iter().filter_map(|x| x.parse().ok())).collect();
            compare(ctx, &ids)
        }
        "similar" => similar(ctx, p),
        "workload" => workload(ctx, p),
        "development" => development(ctx, p),
        "value" => value(ctx, p),
        "hidden" => hidden(ctx, p),
        _ => profile(ctx, p),
    };
    (controls, panels)
}

// ------------------------------------------------------------ radar, percentiles

/// Radar axes for a position: (label, attributes averaged).
pub(super) fn radar_axes(pos: Position) -> Vec<(&'static str, &'static [&'static str])> {
    if pos == Position::GK {
        return vec![
            ("Shot stopping", &["reflexes", "handling", "one_on_ones"]),
            ("Commanding", &["command_of_area", "aerial_reach", "communication"]),
            ("Positioning", &["gk_positioning", "concentration", "anticipation"]),
            ("Distribution", &["kicking", "throwing", "passing"]),
            ("Rushing out", &["rushing_out", "acceleration", "decisions"]),
            ("Composure", &["composure", "bravery", "determination"]),
        ];
    }
    vec![
        ("Finishing", &["finishing", "composure", "off_ball"]),
        ("Creating", &["vision", "passing", "technique"]),
        ("Dribbling", &["dribbling", "agility", "flair"]),
        ("Crossing", &["crossing", "corners"]),
        ("Aerial", &["heading", "jumping", "strength"]),
        ("Defending", &["tackling", "marking", "positioning"]),
        ("Pressing", &["work_rate", "aggression", "anticipation"]),
        ("Athleticism", &["pace", "acceleration", "stamina"]),
        ("Mental", &["decisions", "concentration", "teamwork"]),
    ]
}

pub(super) fn axis_value(a: &Attributes, names: &[&str]) -> f32 {
    let v: Vec<f32> = names.iter().filter_map(|n| a.get(n)).map(f32::from).collect();
    if v.is_empty() {
        50.0
    } else {
        v.iter().sum::<f32>() / v.len() as f32
    }
}

/// League players in the same position group (his division).
pub(super) fn peers<'a>(ctx: &Ctx<'a>, p: &crate::model::Player) -> Vec<&'a crate::model::Player> {
    let comp = p.club_id.and_then(|c| ctx.world.club(c)).map(|c| c.competition_id).or_else(|| ctx.world.club(ctx.career.club_id).map(|c| c.competition_id));
    let group = pos_group(p.position);
    ctx.world.players.iter().filter(|q| pos_group(q.position) == group && q.club_id.and_then(|c| ctx.world.club(c)).map(|c| c.competition_id) == comp).collect()
}

/// What the club sees of a player's attributes (exact for its own).
pub(super) fn seen_attrs(ctx: &Ctx, p: &crate::model::Player) -> Attributes {
    if p.club_id == Some(ctx.career.club_id) {
        p.attributes.clone()
    } else {
        crate::career::recruit::seen_attributes(ctx.world, ctx.career, p)
    }
}

pub fn radar_series(ctx: &Ctx, p: &crate::model::Player, colour: &str) -> (Vec<String>, RadarSeries) {
    let axes = radar_axes(p.position);
    let pool = peers(ctx, p);
    let a = seen_attrs(ctx, p);
    let values = axes
        .iter()
        .map(|(_, names)| {
            let mut v: Vec<f32> = pool.iter().map(|q| axis_value(&q.attributes, names)).collect();
            v.sort_by(f32::total_cmp);
            f32::from(pct_of(&v, axis_value(&a, names)))
        })
        .collect();
    (axes.iter().map(|x| x.0.to_string()).collect(), RadarSeries { name: p.person.display_name(), colour: colour.into(), values })
}

fn per90(v: f32, minutes: u32) -> f32 {
    if minutes == 0 {
        0.0
    } else {
        v / minutes as f32 * 90.0
    }
}

/// Percentile rows: the stat, how it is shown, its group, and the value
/// for any player (None when he has no numbers for it).
type Metric = (&'static str, &'static str, fn(&Seen, &Season) -> Option<f32>, u8);

fn metrics(pos: Position) -> Vec<Metric> {
    let mut v: Vec<Metric> = vec![
        ("Goals", "Output", |_, s| (s.minutes >= 1).then(|| per90(s.goals as f32, s.minutes)), 0),
        ("Assists", "Output", |_, s| (s.minutes >= 1).then(|| per90(s.assists as f32, s.minutes)), 0),
        ("Goals + assists", "Output", |_, s| (s.minutes >= 1).then(|| per90((s.goals + s.assists) as f32, s.minutes)), 0),
        ("Average rating", "Output", |_, s| (s.apps >= 1).then(|| s.rating_sum / s.apps as f32), 0),
        ("Player of the match awards", "Output", |_, s| (s.minutes >= 1).then(|| per90(s.best as f32, s.minutes)), ADVANCED),
        ("Shots", "Shooting", |d, _| (d.minutes >= 1).then(|| per90(d.shots as f32, d.minutes)), STANDARD),
        ("Expected goals", "Shooting", |d, _| (d.minutes >= 1).then(|| per90(d.xg, d.minutes)), STANDARD),
        ("xG per shot", "Shooting", |d, _| (d.shots >= 3).then(|| d.xg / d.shots as f32), ADVANCED),
        ("Goals minus xG", "Shooting", |d, _| (d.minutes >= 1).then(|| per90(d.goals as f32 - d.xg, d.minutes)), ELITE),
        ("Touches", "On the ball", |d, _| (d.minutes >= 1).then(|| per90(d.touches as f32, d.minutes)), STANDARD),
        ("Passes", "On the ball", |d, _| (d.minutes >= 1).then(|| per90(d.passes as f32, d.minutes)), STANDARD),
        ("Pass completion %", "On the ball", |d, _| (d.passes >= 20).then(|| d.passes_completed as f32 / d.passes as f32 * 100.0), STANDARD),
        ("Tackles", "Defending", |d, _| (d.minutes >= 1).then(|| per90(d.tackles as f32, d.minutes)), STANDARD),
        ("Interceptions", "Defending", |d, _| (d.minutes >= 1).then(|| per90(d.interceptions as f32, d.minutes)), STANDARD),
        ("Tackles + interceptions", "Defending", |d, _| (d.minutes >= 1).then(|| per90((d.tackles + d.interceptions) as f32, d.minutes)), ADVANCED),
        ("Distance (km)", "Physical", |d, _| (d.minutes >= 1).then(|| per90(d.distance / 1000.0, d.minutes)), ADVANCED),
        ("Sprints", "Physical", |d, _| (d.minutes >= 1).then(|| per90(d.sprints as f32, d.minutes)), ADVANCED),
        ("Minutes played", "Availability", |_, s| Some(s.minutes as f32), 0),
        ("Bookings (fewer is better)", "Discipline", |_, s| (s.minutes >= 1).then(|| -per90(s.yellow as f32, s.minutes)), ELITE),
    ];
    if matches!(pos, Position::GK | Position::CB | Position::LB | Position::RB | Position::DM) {
        v.push(("Clean sheets", "Defending", |_, s| (s.minutes >= 1).then(|| per90(s.clean_sheets as f32, s.minutes)), 0));
    }
    v
}

fn fmt_metric(label: &str, v: f32) -> String {
    if label.contains('%') {
        format!("{v:.0}%")
    } else if label == "Minutes played" {
        format!("{v:.0}")
    } else if label == "Average rating" || label.starts_with("Distance") {
        format!("{v:.2}")
    } else if label.starts_with("Bookings") {
        format!("{:.2}", -v)
    } else {
        format!("{v:.2}")
    }
}

pub fn percentiles(ctx: &Ctx, p: &crate::model::Player) -> (Vec<PctRow>, usize) {
    let seen = seen(ctx, Some(ctx.career.season.year));
    let lines = season_lines(ctx);
    let pool = peers(ctx, p);
    let zero_s = Seen::default();
    let zero_l = Season::default();
    let me_s = seen.get(&p.id).unwrap_or(&zero_s);
    let me_l = lines.get(&p.id).unwrap_or(&zero_l);
    let mut rows = Vec::new();
    let mut hidden = 0;
    for (label, group, f, need) in metrics(p.position) {
        if ctx.an.level < need {
            hidden += 1;
            continue;
        }
        let Some(mine) = f(me_s, me_l) else {
            rows.push(PctRow { label: label.into(), value: "—".into(), pct: None, group: group.into() });
            continue;
        };
        // Peers with enough minutes in the source the stat comes from.
        let mut vals: Vec<f32> = pool
            .iter()
            .filter_map(|q| {
                let s = seen.get(&q.id).unwrap_or(&zero_s);
                let l = lines.get(&q.id).unwrap_or(&zero_l);
                let enough = if group == "Output" || group == "Availability" || group == "Discipline" || label == "Clean sheets" {
                    l.minutes >= 270
                } else {
                    s.minutes >= 150
                };
                if enough {
                    f(s, l)
                } else {
                    None
                }
            })
            .collect();
        vals.sort_by(f32::total_cmp);
        let pct = (vals.len() >= 4).then(|| pct_of(&vals, mine));
        let lbl = if pct.is_some() { format!("{label} (n={})", vals.len()) } else { label.into() };
        rows.push(PctRow { label: lbl, value: fmt_metric(label, mine), pct, group: group.into() });
    }
    (rows, hidden)
}

fn profile(ctx: &Ctx, p: &crate::model::Player) -> Vec<Panel> {
    let (axes, me) = radar_series(ctx, p, "accent");
    let avg = RadarSeries { name: "League average".into(), colour: "muted".into(), values: vec![50.0; axes.len()] };
    let group = pos_group(p.position);
    let (rows, hidden) = percentiles(ctx, p);
    let mut pct = panel("percentiles", "Percentile bars", "l", Chart::Percentiles { rows })
        .sub(format!("Per 90 minutes, against {} in the division with enough minutes. 50 is the middle; the further right, the better.", group.to_lowercase()))
        .help("12. Percentile bars");
    if hidden > 0 {
        pct = pct.note(format!("{hidden} more stats unlock with better analysts."));
    }
    let lines = season_lines(ctx);
    let l = lines.get(&p.id).cloned().unwrap_or_default();
    let tiles = vec![
        tile("Position", format!("{:?}", p.position), group, ""),
        tile("Age", p.person.birth_date.age_on(ctx.career.date).to_string(), "", ""),
        tile("Ability", if p.club_id == Some(ctx.career.club_id) { p.ability.to_string() } else { "scouted".into() }, "", ""),
        tile("Apps", l.apps.to_string(), format!("{} minutes", l.minutes), ""),
        tile("Goals / assists", format!("{} / {}", l.goals, l.assists), "", ""),
        tile("Average rating", if l.apps > 0 { format!("{:.2}", l.rating_sum / l.apps as f32) } else { "—".into() }, "", ""),
    ];
    vec![
        panel("tiles", p.person.full_name(), "xl", Chart::Tiles { tiles }),
        panel("radar", "Radar against the league average", "l", Chart::Radar { axes, series: vec![avg, me] })
            .sub(format!("Each axis is his percentile among the division's {} (50 = league average for the position).", group.to_lowercase()))
            .help("11. Radar against the league average")
            .needs(&ctx.an, STANDARD),
        pct.needs(&ctx.an, STANDARD),
    ]
}

// ------------------------------------------------------------ form

fn form(ctx: &Ctx, p: &crate::model::Player) -> Vec<Panel> {
    let apps: Vec<&BookMatch> = ours(ctx.career).filter(|m| m.player(p.id).is_some_and(|x| x.played() && x.rating > 0.0)).collect();
    let last: Vec<&BookMatch> = apps.iter().rev().take(10).rev().copied().collect();
    if last.is_empty() {
        return vec![empty("form", "Form", "xl", "He has not played for the club yet.")];
    }
    let pts: Vec<(f32, f32)> = last.iter().enumerate().map(|(i, m)| (i as f32 + 1.0, m.player(p.id).map(|x| x.rating).unwrap_or(0.0))).collect();
    let avg = pts.iter().map(|x| x.1).sum::<f32>() / pts.len() as f32;
    let ticks = last.iter().enumerate().map(|(i, m)| (i as f32 + 1.0, format!("{} {}-{}", ctx.club(m.opponent_id), m.gf, m.ga))).collect();
    // States he carried into each match (known ones shown, hidden ones faded).
    let mut marks = Vec::new();
    let log = &ctx.career.pds.log;
    for (i, m) in last.iter().enumerate() {
        let prev = if i > 0 { Some(last[i - 1].date) } else { None };
        for e in
            log.iter().filter(|e| matches!(e.who, crate::career::pds::Holder::Player(x) if x == p.id) && e.on && e.d <= m.date && prev.is_none_or(|d| e.d > d))
        {
            let def = crate::pds::def(e.kind);
            marks.push(Mark {
                x: i as f32 + 1.0,
                y: None,
                label: if e.known { format!("{}: {}", def.name, e.cause) } else { "A state the analysts cannot name".into() },
                kind: if def.good { "good" } else { "bad" }.into(),
                hidden: !e.known,
            });
        }
        if let Some(d) = m.detail.as_ref() {
            for x in d.pds.iter().filter(|x| x.player == p.id && x.on) {
                let def = crate::pds::def(x.kind);
                marks.push(Mark {
                    x: i as f32 + 1.0,
                    y: None,
                    label: format!("{}' in the match: {}", x.minute, def.name),
                    kind: if def.good { "good" } else { "bad" }.into(),
                    hidden: false,
                });
            }
        }
    }
    let mut avg_line = series("Average", "muted", vec![(1.0, r2(avg)), (pts.len() as f32, r2(avg))]);
    avg_line.dashed = true;
    let mut chart_series = vec![series("Rating", "accent", pts.clone()), avg_line];
    chart_series[0].area = false;
    let rows = last
        .iter()
        .rev()
        .map(|m| {
            let x = m.player(p.id).unwrap();
            Row {
                cells: vec![
                    m.date.to_string(),
                    format!("{} {}-{}", ctx.club(m.opponent_id), m.gf, m.ga),
                    x.minutes.to_string(),
                    format!("{:.1}", x.rating),
                    format!("{}/{}", x.goals, x.assists),
                ],
                tone: if x.rating >= 7.5 {
                    "good".into()
                } else if x.rating < 6.2 {
                    "bad".into()
                } else {
                    String::new()
                },
                player: None,
            }
        })
        .collect();
    let trend = if pts.len() >= 4 {
        let half = pts.len() / 2;
        let a = pts[..half].iter().map(|x| x.1).sum::<f32>() / half as f32;
        let b = pts[half..].iter().map(|x| x.1).sum::<f32>() / (pts.len() - half) as f32;
        if b - a > 0.25 {
            "rising"
        } else if a - b > 0.25 {
            "falling"
        } else {
            "steady"
        }
    } else {
        "too early to tell"
    };
    vec![
        panel(
            "form",
            "Form: the last ten ratings",
            "xl",
            Chart::Line {
                x_label: "Match".into(),
                y_label: "Rating".into(),
                series: chart_series,
                marks,
                y_min: Some(5.0),
                y_max: Some(10.0),
                x_ticks: ticks,
                zero: false,
            },
        )
        .sub(format!(
            "Average {avg:.2}, form {trend}. Dots mark Performance Dynamics states: green lifts, red drops; faded ones are states nobody has told you about."
        ))
        .help("13. Form graph with PDS states"),
        panel(
            "form_table",
            "Match by match",
            "xl",
            Chart::Table { columns: vec!["Date", "Match", "Min", "Rating", "G/A"].into_iter().map(String::from).collect(), rows },
        ),
    ]
}

// ------------------------------------------------------------ role fit

pub fn role_fit_rows(ctx: &Ctx, p: &crate::model::Player) -> Vec<(Role, u8, f32, Vec<String>)> {
    let mut positions = vec![p.position];
    positions.extend(p.other_positions.iter().copied());
    let mut roles: Vec<Role> = Vec::new();
    for pos in positions {
        for r in roles_for(pos) {
            if !roles.contains(&r) {
                roles.push(r);
            }
        }
    }
    let a = seen_attrs(ctx, p);
    let mut out: Vec<(Role, u8, f32, Vec<String>)> = roles
        .into_iter()
        .map(|r| {
            let fit = crate::tactics::roles::rating_from(&a, r);
            let fam = crate::career::training::role_familiarity(&ctx.career.training, p.id, p.position, r);
            let info = r.info();
            let mut weak: Vec<(u8, &str)> =
                info.key.iter().filter_map(|k| a.get(k).map(|v| (v, *k))).filter(|(v, _)| i32::from(*v) < i32::from(fit) - 4).collect();
            weak.sort();
            let weak = weak.into_iter().take(3).map(|(v, k)| format!("{} {v}", k.replace('_', " "))).collect();
            (r, fit, fam, weak)
        })
        .collect();
    out.sort_by(|x, y| y.1.cmp(&x.1));
    out
}

fn role_fit(ctx: &Ctx, p: &crate::model::Player) -> Vec<Panel> {
    let rows = role_fit_rows(ctx, p);
    let current = ctx.career.clubs.get(&ctx.career.club_id).and_then(|c| {
        let t = &c.tactic;
        t.lineup.iter().position(|who| *who == Some(p.id)).and_then(|i| t.plans.get(i)).map(|s| s.role)
    });
    let bars = Chart::Bars {
        categories: rows.iter().map(|r| r.0.info().name.to_string()).collect(),
        series: vec![BarSeries { name: "Fit".into(), colour: "accent".into(), values: rows.iter().map(|r| f32::from(r.1)).collect() }],
        stacked: false,
        horizontal: true,
        unit: "/ 100".into(),
    };
    let table = rows
        .iter()
        .map(|(r, fit, fam, weak)| Row {
            cells: vec![
                format!("{}{}", r.info().name, if Some(*r) == current { " (now)" } else { "" }),
                fit.to_string(),
                format!("{:.0}%", fam * 100.0),
                if weak.is_empty() { "Nothing stands out".into() } else { weak.join(", ") },
            ],
            tone: if Some(*r) == current { "good".into() } else { String::new() },
            player: None,
        })
        .collect();
    let mut out = vec![
        panel("fit_bars", "Role fit", "l", bars).sub("How well his attributes suit each role he can play, 1 to 100.").help("14. Role fit score"),
        panel(
            "fit_table",
            "What holds him back",
            "l",
            Chart::Table { columns: vec!["Role", "Fit", "Familiar", "Weakest key attributes"].into_iter().map(String::from).collect(), rows: table },
        )
        .help("14. Role fit score"),
    ];
    if let (Some(cur), Some(best)) = (current, rows.first()) {
        if best.0 != cur {
            let cur_fit = rows.iter().find(|r| r.0 == cur).map(|r| r.1).unwrap_or(0);
            if best.1 > cur_fit + 3 {
                out.push(panel(
                    "fit_advice",
                    "The analysts' view",
                    "xl",
                    Chart::Text {
                        lines: vec![line(
                            format!("He fits {} ({}) better than his current role, {} ({cur_fit}).", best.0.info().name, best.1, cur.info().name),
                            "",
                        )],
                    },
                ));
            }
        }
    }
    out
}

// ------------------------------------------------------------ compare, similar

fn compare(ctx: &Ctx, ids: &[Id]) -> Vec<Panel> {
    let colours = ["accent", "them", "good", "muted"];
    let ps: Vec<&crate::model::Player> = ids.iter().filter_map(|id| ctx.world.player(*id)).take(4).collect();
    if ps.len() < 2 {
        return vec![empty("compare", "Compare", "xl", "Pick at least one more player to compare with.")];
    }
    let mut axes = Vec::new();
    let mut radar = Vec::new();
    for (i, p) in ps.iter().enumerate() {
        let (a, s) = radar_series(ctx, p, colours[i]);
        if axes.is_empty() {
            axes = a;
        }
        radar.push(s);
    }
    let lines = season_lines(ctx);
    let seen = seen(ctx, Some(ctx.career.season.year));
    let attrs: Vec<Attributes> = ps.iter().map(|p| seen_attrs(ctx, p)).collect();
    let mut rows = vec![
        row(std::iter::once("Club".to_string()).chain(ps.iter().map(|p| p.club_id.map(|c| ctx.club(c)).unwrap_or_else(|| "Free agent".into()))).collect()),
        row(std::iter::once("Age".to_string()).chain(ps.iter().map(|p| p.person.birth_date.age_on(ctx.career.date).to_string())).collect()),
        row(std::iter::once("Position".to_string()).chain(ps.iter().map(|p| format!("{:?}", p.position))).collect()),
        row(std::iter::once("Value".to_string()).chain(ps.iter().map(|p| money(p.value))).collect()),
        row(std::iter::once("Wage a week".to_string())
            .chain(ps.iter().map(|p| p.contract.as_ref().map(|c| money(c.wage_weekly)).unwrap_or_else(|| "—".into())))
            .collect()),
    ];
    let stat = |label: &str, f: &dyn Fn(Id) -> String| row(std::iter::once(label.to_string()).chain(ps.iter().map(|p| f(p.id))).collect());
    rows.push(stat("Apps (this season)", &|id| lines.get(&id).map(|l| l.apps.to_string()).unwrap_or_else(|| "0".into())));
    rows.push(stat("Goals", &|id| lines.get(&id).map(|l| l.goals.to_string()).unwrap_or_else(|| "0".into())));
    rows.push(stat("Assists", &|id| lines.get(&id).map(|l| l.assists.to_string()).unwrap_or_else(|| "0".into())));
    rows.push(stat("Average rating", &|id| {
        lines.get(&id).filter(|l| l.apps > 0).map(|l| format!("{:.2}", l.rating_sum / l.apps as f32)).unwrap_or_else(|| "—".into())
    }));
    rows.push(stat("xG per 90 (seen)", &|id| {
        seen.get(&id).filter(|s| s.minutes >= 90).map(|s| format!("{:.2}", per90(s.xg, s.minutes))).unwrap_or_else(|| "—".into())
    }));
    let keeper = ps[0].position == Position::GK;
    for n in Attributes::NAMES.iter().filter(|n| Attributes::is_goalkeeping(n) == keeper).take(30) {
        let vals: Vec<u8> = attrs.iter().map(|a| a.get(n).unwrap_or(0)).collect();
        let best = vals.iter().copied().max().unwrap_or(0);
        rows.push(Row {
            cells: std::iter::once(n.replace('_', " "))
                .chain(vals.iter().map(|v| if *v == best && vals.iter().filter(|x| **x == best).count() == 1 { format!("{v} ★") } else { v.to_string() }))
                .collect(),
            tone: String::new(),
            player: None,
        });
    }
    let mut cols = vec![String::new()];
    cols.extend(ps.iter().map(|p| p.person.display_name()));
    vec![
        panel("compare_radar", "Radars", "l", Chart::Radar { axes, series: radar }).help("15. Compare 2 to 4 players").needs(&ctx.an, STANDARD),
        panel("compare_table", "Side by side", "l", Chart::Table { columns: cols, rows })
            .sub("Scouted players show what the scouts have seen; ★ marks the best.")
            .help("15. Compare 2 to 4 players"),
    ]
}

fn similar(ctx: &Ctx, p: &crate::model::Player) -> Vec<Panel> {
    use crate::career::scouting::report::{similar as find, SimilarMode};
    let mut out = Vec::new();
    for (key, title, mode) in [
        ("similar_any", "Most similar", SimilarMode::Any),
        ("similar_cheaper", "Similar and cheaper", SimilarMode::Cheaper),
        ("similar_younger", "Similar and younger", SimilarMode::Younger),
    ] {
        let rows = find(ctx.world, ctx.career, p.id, mode).unwrap_or_default();
        let rows = rows
            .iter()
            .take(10)
            .map(|r| Row {
                cells: vec![
                    r.player.name.clone(),
                    r.player.age.to_string(),
                    format!("{:?}", r.player.position),
                    r.player.club.clone(),
                    money(r.player.value),
                    if r.graded { r.grade_text.to_string() } else { "not graded".into() },
                ],
                tone: String::new(),
                player: Some(r.player.id),
            })
            .collect();
        out.push(
            panel(
                key,
                title,
                "xl",
                Chart::Table { columns: vec!["Player", "Age", "Pos", "Club", "Value", "Scout grade"].into_iter().map(String::from).collect(), rows },
            )
            .help("16. Similar players")
            .needs(&ctx.an, ADVANCED),
        );
    }
    out
}

// ------------------------------------------------------------ workload

fn workload(ctx: &Ctx, p: &crate::model::Player) -> Vec<Panel> {
    let own = p.club_id == Some(ctx.career.club_id);
    let knowledge = if own { 100 } else { crate::career::recruit::knowledge(ctx.world, ctx.career, p) };
    if !own && knowledge < 50 {
        return vec![empty("work_locked", "Workload", "xl", "Workload and medical risk are only available for your squad or well-scouted players.")];
    }
    let ms: Vec<&BookMatch> = ours(ctx.career).filter(|m| m.season == ctx.career.season.year && m.cat != Cat::Friendly).collect();
    let mut pts_min = Vec::new();
    let mut pts_dist = Vec::new();
    let mut ticks = Vec::new();
    let mut i = 0.0;
    for m in &ms {
        let Some(x) = m.player(p.id) else { continue };
        i += 1.0;
        pts_min.push((i, f32::from(x.minutes)));
        if let Some(dp) = m.detail.as_ref().and_then(|d| d.player(p.id)) {
            pts_dist.push((i, r1(dp.distance / 1000.0)));
        }
        ticks.push((i, m.date.to_string()));
    }
    let today = ctx.career.date.to_days();
    let window =
        |days: i64| -> u32 { ms.iter().filter(|m| today - m.date.to_days() <= days).filter_map(|m| m.player(p.id)).map(|x| u32::from(x.minutes)).sum() };
    let (m14, m28) = (window(14), window(28));
    let seen = seen(ctx, Some(ctx.career.season.year));
    let s = seen.get(&p.id).cloned().unwrap_or_default();
    let cond = ctx.career.players.get(&p.id).map(|s| s.condition).unwrap_or(1.0);
    let prone = p.hidden.injury_proneness;
    let age = p.person.birth_date.age_on(ctx.career.date);
    // A simple risk read: recent load, age, condition and (for own/heavily scouted players with good analysts) proneness.
    let mut risk = (m14 as f32 / 270.0) * 35.0 + (1.0 - cond) * 60.0 + if age >= 31 { 10.0 } else { 0.0 };
    if ctx.an.level >= ADVANCED && (own || knowledge >= 75) {
        risk += f32::from(prone) * 0.25;
    }
    let risk = risk.clamp(0.0, 100.0);
    let word = if risk >= 60.0 {
        ("High", "bad")
    } else if risk >= 35.0 {
        ("Moderate", "")
    } else {
        ("Low", "good")
    };
    let tiles = vec![
        tile("Last 14 days", format!("{m14} min"), "", if m14 > 300 { "bad" } else { "" }),
        tile("Last 28 days", format!("{m28} min"), "", ""),
        tile("Condition", format!("{:.0}%", cond * 100.0), "", if cond < 0.8 { "bad" } else { "" }),
        tile("Distance per 90", if s.minutes > 0 { format!("{:.1} km", per90(s.distance / 1000.0, s.minutes)) } else { "—".into() }, "analysed matches", ""),
        tile("Sprints per 90", if s.minutes > 0 { format!("{:.1}", per90(s.sprints as f32, s.minutes)) } else { "—".into() }, "", ""),
        tile("Injury risk", word.0, format!("{risk:.0} / 100"), word.1),
    ];
    let mut out = vec![panel("work_tiles", "Workload", "xl", Chart::Tiles { tiles }).help("17. Workload")];
    out.push(
        panel(
            "work_minutes",
            "Minutes per match this season",
            "l",
            Chart::Bars {
                categories: ticks.iter().map(|t| t.1.clone()).collect(),
                series: vec![BarSeries { name: "Minutes".into(), colour: "accent".into(), values: pts_min.iter().map(|x| x.1).collect() }],
                stacked: false,
                horizontal: false,
                unit: "min".into(),
            },
        )
        .help("17. Workload"),
    );
    out.push(
        panel(
            "work_distance",
            "Distance per match",
            "l",
            Chart::Line {
                x_label: "Match".into(),
                y_label: "km".into(),
                series: vec![series("Distance", "accent", pts_dist)],
                marks: Vec::new(),
                y_min: Some(0.0),
                y_max: None,
                x_ticks: Vec::new(),
                zero: false,
            },
        )
        .help("17. Workload")
        .needs(&ctx.an, STANDARD),
    );
    let inj: Vec<Row> = ctx
        .career
        .extra
        .medical
        .history
        .iter()
        .filter(|h| h.player == p.id)
        .map(|h| row(vec![h.since.to_string(), h.name.clone(), format!("{:?}", h.part), format!("{} days", h.days)]))
        .collect();
    if !inj.is_empty() {
        out.push(panel(
            "work_injuries",
            "Injury history at the club",
            "xl",
            Chart::Table { columns: vec!["From", "Injury", "Body part", "Out"].into_iter().map(String::from).collect(), rows: inj },
        ));
    }
    out
}

// ------------------------------------------------------------ development, value

fn peak_age(pos: Position) -> f32 {
    if pos == Position::GK {
        30.0
    } else {
        27.0
    }
}

/// Blurs a hidden number using an effective accuracy level (0..=100).
fn blur_at(ctx: &Ctx, level: u8, salt: &str, id: Id, truth: u8) -> (u8, u8) {
    let err = (100u8.saturating_sub(level) / 4).max(2);
    let h = hash_str(&format!("{salt}-{id}-{}", ctx.career.season.year));
    let shift = (h % (u64::from(err) + 1)) as i32 - i32::from(err) / 2;
    let mid = (i32::from(truth) + shift).clamp(1, 99);
    let lo = (mid - i32::from(err) / 2).clamp(1, 99) as u8;
    let hi = (mid + i32::from(err) / 2).clamp(1, 99) as u8;
    (lo, hi)
}

/// The analysts' read of a hidden number: the truth blurred by their level.
pub fn blur(ctx: &Ctx, salt: &str, id: Id, truth: u8) -> (u8, u8) {
    blur_at(ctx, ctx.an.level, salt, id, truth)
}

fn development(ctx: &Ctx, p: &crate::model::Player) -> Vec<Panel> {
    let own = p.club_id == Some(ctx.career.club_id);
    let knowledge = if own { 100 } else { crate::career::recruit::knowledge(ctx.world, ctx.career, p) };
    if !own && knowledge < 30 {
        return vec![empty("development", "Development curve", "xl", "Scout this player to unlock development projections.")];
    }
    let age_now = p.person.birth_date.age_on(ctx.career.date) as f32;
    let mut hist: Vec<(f32, f32)> = Vec::new();
    let club_wks: Vec<&crate::career::statlab::detail::Snapshot> = super::super::club_weeks(ctx.career).collect();
    let start = club_wks.first().map(|w| w.date);
    if own {
        if let Some(h) = ctx.career.player_history.get(&p.id) {
            for s in h {
                if let Some(a) = s.ability {
                    hist.push((age_now - (ctx.career.season.year - s.year) as f32 + 0.5, f32::from(a)));
                }
            }
        }
        for w in &club_wks {
            if let Some(sp) = w.players.iter().find(|x| x.id == p.id) {
                let years = (ctx.career.date.to_days() - w.date.to_days()) as f32 / 365.0;
                hist.push((r2(age_now - years), f32::from(sp.ability)));
            }
        }
    }
    let cur_ability = if own { p.ability } else { crate::career::market::known_ability(ctx.world, ctx.career, p).0 };
    hist.push((age_now, f32::from(cur_ability)));
    hist.sort_by(|a, b| a.0.total_cmp(&b.0));
    hist.dedup_by(|a, b| (a.0 - b.0).abs() < 0.01);
    let eff_level = if own { ctx.an.level } else { ctx.an.level.min(knowledge) };
    let (lo, hi) = blur_at(ctx, eff_level, "pot", p.id, p.hidden.potential.max(cur_ability));
    let peak = peak_age(p.position).max(age_now);
    let mid = (f32::from(lo) + f32::from(hi)) / 2.0;
    let fc = |target: f32| -> Vec<(f32, f32)> {
        let a0 = f32::from(cur_ability);
        let target = target.max(a0);
        let mut v = Vec::new();
        let mut age = age_now;
        while age <= peak + 0.01 {
            let t = if peak > age_now { (age - age_now) / (peak - age_now) } else { 1.0 };
            v.push((r1(age), r1(a0 + (target - a0) * (1.0 - (1.0 - t).powi(2)))));
            age += 0.5;
        }
        v
    };
    let mut so_far = series("So far", "accent", hist);
    so_far.area = false;
    let mut f_mid = series("Forecast", "accent", fc(mid));
    f_mid.dashed = true;
    let mut f_lo = series("Low case", "muted", fc(f32::from(lo)));
    f_lo.dashed = true;
    let mut f_hi = series("High case", "muted", fc(f32::from(hi)));
    f_hi.dashed = true;
    let note = if !own {
        "External projection based on scouted knowledge; deeper scouting narrows the band."
    } else if start.is_none() {
        "Weekly readings start from now; earlier points come from season-end records."
    } else {
        ""
    };
    let mut pn = panel(
        "development",
        "Development curve",
        "xl",
        Chart::Line {
            x_label: "Age".into(),
            y_label: "Ability".into(),
            series: vec![so_far, f_lo, f_mid, f_hi],
            marks: Vec::new(),
            y_min: None,
            y_max: None,
            x_ticks: Vec::new(),
            zero: false,
        },
    )
    .sub(format!("Peak expected around {:.0}, at {lo} to {hi} ability by the analysts' reading (closer with better analysts).", peak))
    .help("18. Development curve with forecast");
    if !note.is_empty() {
        pn = pn.note(note);
    }
    vec![pn]
}

fn value(ctx: &Ctx, p: &crate::model::Player) -> Vec<Panel> {
    let mut pts: Vec<(f32, f32)> = Vec::new();
    let mut ticks = Vec::new();
    let weeks: Vec<(&crate::career::statlab::detail::Snapshot, &crate::career::statlab::detail::SnapPlayer)> =
        super::super::club_weeks(ctx.career).filter_map(|w| w.players.iter().find(|x| x.id == p.id).map(|sp| (w, sp))).collect();
    for (i, (w, sp)) in weeks.iter().enumerate() {
        pts.push((i as f32, r2(sp.value as f32 / 1e6)));
        if i % 4 == 0 {
            ticks.push((i as f32, w.date.to_string()));
        }
    }
    pts.push((weeks.len() as f32, r2(p.value as f32 / 1e6)));
    ticks.push((weeks.len() as f32, "Now".into()));
    let mut marks = Vec::new();
    for (i, (w, _)) in weeks.iter().enumerate() {
        let next = weeks.get(i + 1).map(|x| x.0.date);
        for h in ctx.career.extra.medical.history.iter().filter(|h| h.player == p.id && h.since >= w.date && next.is_none_or(|n| h.since < n)) {
            marks.push(Mark { x: i as f32, y: None, label: format!("Injured: {} ({} days)", h.name, h.days), kind: "bad".into(), hidden: false });
        }
    }
    // What moved it.
    let mut lines = Vec::new();
    if let (Some((w0, first)), Some(_)) = (weeks.first(), weeks.last()) {
        let change = p.value - first.value;
        lines.push(line(
            format!("{} since {} ({}{}).", money(p.value), w0.date, if change >= 0 { "+" } else { "" }, money(change)),
            if change >= 0 { "good" } else { "bad" },
        ));
        let da = i32::from(p.ability) - i32::from(first.ability);
        if da != 0 {
            lines.push(line(format!("Ability {} by {} points.", if da > 0 { "up" } else { "down" }, da.abs()), if da > 0 { "good" } else { "bad" }));
        }
    } else {
        lines.push(line("Value readings start from the next week; the line fills in as the season goes on.", "muted"));
    }
    if let Some(c) = p.contract.as_ref() {
        let days = ctx.career.date.days_until(c.expires);
        if days < 365 {
            lines.push(line(format!("Contract ends {} — under a year left pulls the value down.", c.expires), "bad"));
        }
    }
    let age = p.person.birth_date.age_on(ctx.career.date);
    if age >= 29 {
        lines.push(line(format!("At {age}, age is starting to weigh on his value."), ""));
    }
    let l = season_lines(ctx).get(&p.id).cloned().unwrap_or_default();
    if l.apps >= 5 {
        let avg = l.rating_sum / l.apps as f32;
        lines.push(line(format!("Season form {avg:.2} over {} apps, {} goals, {} assists.", l.apps, l.goals, l.assists), if avg >= 7.0 { "good" } else { "" }));
    }
    for n in ctx.career.market.history.iter().filter(|n| n.player_id == p.id).rev().take(3) {
        lines.push(line(format!("{}: {}", n.date, n.text), ""));
    }
    vec![
        panel(
            "value",
            "Market value (£m)",
            "l",
            Chart::Line {
                x_label: "Week".into(),
                y_label: "£m".into(),
                series: vec![series("Value", "accent", pts)],
                marks,
                y_min: Some(0.0),
                y_max: None,
                x_ticks: ticks,
                zero: false,
            },
        )
        .help("19. Value tracker"),
        panel("value_why", "What drove it", "l", Chart::Text { lines }).help("19. Value tracker"),
    ]
}

// ------------------------------------------------------------ hidden hints

fn hidden(ctx: &Ctx, p: &crate::model::Player) -> Vec<Panel> {
    let own = p.club_id == Some(ctx.career.club_id);
    let knowledge = if own { 100 } else { crate::career::recruit::knowledge(ctx.world, ctx.career, p) };
    if !own && knowledge < 50 {
        return vec![empty("hidden", "Hidden-stat hints", "xl", "Hidden traits require your own player or a detailed scouting report (50%+ knowledge).")];
    }
    let eff_level = if own { ctx.an.level } else { ctx.an.level.min(knowledge) };
    let h = &p.hidden;
    let items: [(&str, &str, u8, &str, bool); 5] = [
        ("Consistency", "cons", h.consistency, "How often he plays to his level.", false),
        ("Big-match temperament", "big", h.important_matches, "Raises or shrinks in finals, derbies and title deciders.", false),
        ("Injury proneness", "inj", h.injury_proneness, "Higher means more often hurt.", true),
        ("Dirtiness", "dirty", h.dirtiness, "Cynical fouls, time wasting, diving.", true),
        ("Potential", "pot", h.potential.max(p.ability), "The ceiling the analysts expect.", false),
    ];
    let mut rows = Vec::new();
    for (label, salt, truth, what, bad_high) in items {
        let (lo, hi) = blur_at(ctx, eff_level, salt, p.id, truth);
        let word = |v: u8| {
            if bad_high {
                match v {
                    0..=29 => "low",
                    30..=49 => "below average",
                    50..=64 => "average",
                    65..=79 => "high",
                    _ => "very high",
                }
            } else {
                match v {
                    0..=29 => "low",
                    30..=49 => "below average",
                    50..=64 => "average",
                    65..=79 => "good",
                    _ => "very high",
                }
            }
        };
        let mid = ((u16::from(lo) + u16::from(hi)) / 2) as u8;
        let bar_pct = if bad_high { 100u8.saturating_sub(mid) } else { mid };
        rows.push(PctRow { label: format!("{label}: {lo}–{hi} ({})", word(mid)), value: what.into(), pct: Some(bar_pct), group: String::new() });
    }
    // Evidence the analysts lean on.
    let ratings: Vec<f32> = ours(ctx.career).filter_map(|m| m.player(p.id).filter(|x| x.played() && x.rating > 0.0).map(|x| x.rating)).collect();
    let mut lines = Vec::new();
    if ratings.len() >= 5 {
        let mean = ratings.iter().sum::<f32>() / ratings.len() as f32;
        let sd = (ratings.iter().map(|r| (r - mean).powi(2)).sum::<f32>() / ratings.len() as f32).sqrt();
        lines.push(line(
            format!(
                "His ratings swing by {sd:.2} around {mean:.2} over {} matches ({}).",
                ratings.len(),
                if sd < 0.5 {
                    "steady"
                } else if sd < 0.8 {
                    "some ups and downs"
                } else {
                    "very up and down"
                }
            ),
            "",
        ));
    }
    let big: Vec<f32> = ours(ctx.career)
        .filter(|m| m.cat != Cat::League || m.opp_rep > m.our_rep + 5)
        .filter_map(|m| m.player(p.id).filter(|x| x.played() && x.rating > 0.0).map(|x| x.rating))
        .collect();
    if big.len() >= 3 {
        lines.push(line(format!("In cup ties and against stronger sides he averages {:.2}.", big.iter().sum::<f32>() / big.len() as f32), ""));
    }
    let width = (100u8.saturating_sub(eff_level) / 4).max(2);
    vec![
        panel("hidden", "Hidden-stat hints", "l", Chart::Percentiles { rows })
            .sub(format!("Ranges about {width} points wide: better analysts narrow them. Your department: {} ({}).", ctx.an.tier, ctx.an.level))
            .help("20. Hidden stat hints"),
        panel(
            "hidden_evidence",
            "What the analysts base it on",
            "l",
            Chart::Text { lines: if lines.is_empty() { vec![line("Not enough matches at the club yet.", "muted")] } else { lines } },
        ),
    ]
}

/// Used by the assistant: apps of a player for the current club.
pub fn apps(career: &Career, id: Id) -> u32 {
    ours(career).filter(|m| m.player(id).is_some_and(|x| x.part != Part::Unused && x.played())).count() as u32
}
