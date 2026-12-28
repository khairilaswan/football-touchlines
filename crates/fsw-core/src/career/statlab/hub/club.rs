//! Club and squad: age against ability, wage efficiency, transfer return,
//! the academy pipeline and injury analytics.

use super::players::{blur, season_lines};
use super::*;
use crate::model::SquadRole;

pub fn view(ctx: &Ctx, tab: &str) -> (Vec<Control>, Vec<Panel>) {
    let panels = match tab {
        "wages" => wages(ctx),
        "transfers" => transfers(ctx),
        "academy" => academy(ctx),
        "injuries" => injuries(ctx),
        _ => age(ctx),
    };
    (Vec::new(), panels)
}

fn years_left(ctx: &Ctx, p: &crate::model::Player) -> f32 {
    p.contract.as_ref().map(|c| ctx.career.date.days_until(c.expires) as f32 / 365.0).unwrap_or(0.0)
}

fn age(ctx: &Ctx) -> Vec<Panel> {
    let squad: Vec<&crate::model::Player> = ctx.squad().into_iter().filter(|p| p.squad == SquadRole::Senior).collect();
    let max_wage = squad.iter().filter_map(|p| p.contract.as_ref().map(|c| c.wage_weekly)).max().unwrap_or(1).max(1) as f32;
    let points = squad
        .iter()
        .map(|p| {
            let y = years_left(ctx, p);
            let wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
            Point {
                x: p.person.birth_date.age_on(ctx.career.date) as f32,
                y: f32::from(p.ability),
                size: 0.25 + 0.75 * (wage as f32 / max_wage).sqrt(),
                label: p.person.display_name(),
                colour: if y < 1.0 {
                    "bad".into()
                } else if y < 2.0 {
                    "them".into()
                } else {
                    "good".into()
                },
                detail: format!("{:?}, {} a week, contract {:.1} years", p.position, money(wage), y),
                player: Some(p.id),
            }
        })
        .collect();
    let avg_ab = squad.iter().map(|p| f32::from(p.ability)).sum::<f32>() / squad.len().max(1) as f32;
    let rows = squad
        .iter()
        .map(|p| {
            let y = years_left(ctx, p);
            Row {
                cells: vec![
                    p.person.display_name(),
                    format!("{:?}", p.position),
                    p.person.birth_date.age_on(ctx.career.date).to_string(),
                    p.ability.to_string(),
                    p.contract.as_ref().map(|c| money(c.wage_weekly)).unwrap_or_default(),
                    p.contract.as_ref().map(|c| c.expires.to_string()).unwrap_or_default(),
                    money(p.value),
                ],
                tone: if y < 1.0 { "bad".into() } else { String::new() },
                player: Some(p.id),
            }
        })
        .collect();
    let ages: Vec<u32> = squad.iter().map(|p| p.person.birth_date.age_on(ctx.career.date)).collect();
    let mean_age = ages.iter().sum::<u32>() as f32 / ages.len().max(1) as f32;
    let expiring = squad.iter().filter(|p| years_left(ctx, p) < 1.0).count();
    let old = ages.iter().filter(|a| **a >= 30).count();
    vec![
        panel(
            "age_tiles",
            "Squad profile",
            "xl",
            Chart::Tiles {
                tiles: vec![
                    tile("Players", squad.len().to_string(), "senior squad", ""),
                    tile("Average age", format!("{mean_age:.1}"), "", ""),
                    tile("30 or older", old.to_string(), "", if old >= 8 { "bad" } else { "" }),
                    tile("Contracts ending within a year", expiring.to_string(), "", if expiring >= 5 { "bad" } else { "" }),
                ],
            },
        ),
        panel(
            "age_scatter",
            "Age against ability",
            "xl",
            Chart::Scatter {
                x_label: "Age".into(),
                y_label: "Ability".into(),
                points,
                x_ref: Some(27.0),
                y_ref: Some(r1(avg_ab)),
                quadrants: vec!["Young and ready".into(), "Prime and ready".into(), "Developing".into(), "Fading".into()],
            },
        )
        .sub("Circle size is the wage. Green: two years or more on the contract; amber: one to two; red: under a year.")
        .help("33. Age vs ability scatter"),
        panel(
            "age_table",
            "Contracts",
            "xl",
            Chart::Table {
                columns: vec!["Player", "Pos", "Age", "Ability", "Wage a week", "Contract ends", "Value"].into_iter().map(String::from).collect(),
                rows,
            },
        ),
    ]
}

fn wages(ctx: &Ctx) -> Vec<Panel> {
    let lines = season_lines(ctx);
    let ms: Vec<&BookMatch> = ours(ctx.career).filter(|m| m.season == ctx.career.season.year && m.cat != Cat::Friendly).collect();
    let weeks = ms.first().map(|m| ((ctx.career.date.to_days() - m.date.to_days()) as f32 / 7.0).max(1.0)).unwrap_or(1.0);
    let mut rows: Vec<(f32, Row, String, f32)> = Vec::new();
    for p in ctx.squad().into_iter().filter(|p| p.squad == SquadRole::Senior) {
        let wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
        let cost = wage as f32 * weeks;
        let l = lines.get(&p.id).cloned().unwrap_or_default();
        // Points from matches he played, by his share of the minutes.
        let pts: f32 = ms
            .iter()
            .filter_map(|m| {
                m.player(p.id).filter(|x| x.minutes > 0).map(|x| {
                    let pts = match m.outcome() {
                        1 => 3.0,
                        0 => 1.0,
                        _ => 0.0,
                    };
                    pts * f32::from(x.minutes) / f32::from(m.length())
                })
            })
            .sum();
        let per_min = if l.minutes > 0 { cost / l.minutes as f32 } else { f32::INFINITY };
        let ga = l.goals + l.assists;
        rows.push((
            per_min,
            Row {
                cells: vec![
                    p.person.display_name(),
                    money(wage),
                    money(cost as i64),
                    l.minutes.to_string(),
                    if per_min.is_finite() { money(per_min as i64) } else { "no minutes".into() },
                    if ga > 0 { money((cost / ga as f32) as i64) } else { "—".into() },
                    format!("{pts:.1}"),
                    if pts > 0.1 { money((cost / pts) as i64) } else { "—".into() },
                ],
                tone: if !per_min.is_finite() && wage > 0 { "bad".into() } else { String::new() },
                player: Some(p.id),
            },
            p.person.display_name(),
            wage as f32,
        ));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let finite: Vec<&(f32, Row, String, f32)> = rows.iter().filter(|r| r.0.is_finite()).collect();
    let bars = Chart::Bars {
        categories: finite.iter().take(15).map(|r| r.2.clone()).collect(),
        series: vec![BarSeries { name: "Cost per minute played".into(), colour: "them".into(), values: finite.iter().take(15).map(|r| r.0.round()).collect() }],
        stacked: false,
        horizontal: true,
        unit: "£".into(),
    };
    vec![
        panel("wage_bars", "Most expensive minutes", "l", bars)
            .sub(format!("Wages paid over the {weeks:.0} weeks since the season's first match, per minute played."))
            .help("34. Wage efficiency"),
        panel(
            "wage_table",
            "Wage efficiency",
            "xl",
            Chart::Table {
                columns: vec!["Player", "Wage a week", "Paid this season", "Minutes", "Per minute", "Per goal or assist", "Points share", "Per point"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                rows: rows.into_iter().map(|r| r.1).collect(),
            },
        )
        .sub("Points share: the points won in his matches, by his share of the minutes.")
        .help("34. Wage efficiency"),
    ]
}

fn transfers(ctx: &Ctx) -> Vec<Panel> {
    let club = ctx.career.club_id;
    let mut ins = Vec::new();
    let mut outs = Vec::new();
    let mut points = Vec::new();
    for n in ctx.career.market.history.iter().filter(|n| n.to == Some(club) || n.from == Some(club)) {
        let p = ctx.world.player(n.player_id);
        let apps: Vec<&crate::career::statlab::BookPlayer> =
            ours(ctx.career).filter(|m| m.date >= n.date).filter_map(|m| m.player(n.player_id)).filter(|x| x.played()).collect();
        let goals: u32 = apps.iter().map(|x| u32::from(x.goals)).sum();
        let rating = if apps.is_empty() { 0.0 } else { apps.iter().map(|x| x.rating).sum::<f32>() / apps.len() as f32 };
        let now = p.map(|p| p.value).unwrap_or(0);
        if n.to == Some(club) {
            let still = p.is_some_and(|p| p.club_id == Some(club));
            let roi = now - n.fee;
            ins.push(Row {
                cells: vec![
                    n.date.to_string(),
                    n.player_name.clone(),
                    n.from.map(|c| ctx.club(c)).unwrap_or_else(|| "free agent".into()),
                    format!("{:?}", n.kind),
                    money(n.fee),
                    apps.len().to_string(),
                    goals.to_string(),
                    if rating > 0.0 { format!("{rating:.2}") } else { "—".into() },
                    money(now),
                    if still { format!("{}{}", if roi >= 0 { "+" } else { "" }, money(roi)) } else { "left".into() },
                ],
                tone: if !still { String::new() } else if roi >= 0 { "good".into() } else { "bad".into() },
                player: Some(n.player_id),
            });
            points.push(Point {
                x: n.fee as f32 / 1e6,
                y: if rating > 0.0 { rating } else { 6.0 },
                size: 0.3 + (apps.len() as f32 / 30.0).min(0.7),
                label: n.player_name.clone(),
                colour: if !still { "muted".into() } else if roi >= 0 { "good".into() } else { "bad".into() },
                detail: if still { format!("{} apps, value now {}", apps.len(), money(now)) } else { format!("{} apps (left)", apps.len()) },
                player: Some(n.player_id),
            });
        } else {
            outs.push(Row {
                cells: vec![
                    n.date.to_string(),
                    n.player_name.clone(),
                    n.to.map(|c| ctx.club(c)).unwrap_or_else(|| "released".into()),
                    format!("{:?}", n.kind),
                    money(n.fee),
                    money(now),
                ],
                tone: String::new(),
                player: Some(n.player_id),
            });
        }
    }
    let spent: i64 = ctx.career.market.history.iter().filter(|n| n.to == Some(club)).map(|n| n.fee).sum();
    let got: i64 = ctx.career.market.history.iter().filter(|n| n.from == Some(club)).map(|n| n.fee).sum();
    ins.reverse();
    outs.reverse();
    vec![
        panel(
            "tr_tiles",
            "Transfer return",
            "xl",
            Chart::Tiles {
                tiles: vec![
                    tile("Spent", money(spent), format!("{} signings", ins.len()), ""),
                    tile("Received", money(got), format!("{} sales", outs.len()), ""),
                    tile("Net", money(got - spent), "", if got >= spent { "good" } else { "" }),
                ],
            },
        )
        .help("35. Transfer ROI"),
        panel(
            "tr_scatter",
            "Fee against performance",
            "l",
            Chart::Scatter {
                x_label: "Fee (£m)".into(),
                y_label: "Average rating for us".into(),
                points,
                x_ref: None,
                y_ref: Some(6.8),
                quadrants: vec!["Bargains".into(), "Paid off".into(), "Low risk".into(), "Expensive misses".into()],
            },
        )
        .help("35. Transfer ROI"),
        panel(
            "tr_in",
            "Signings",
            "xl",
            Chart::Table {
                columns: vec!["Date", "Player", "From", "Deal", "Fee", "Apps", "Goals", "Avg rating", "Value now", "Value minus fee"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                rows: ins,
            },
        )
        .help("35. Transfer ROI"),
        panel(
            "tr_out",
            "Departures",
            "xl",
            Chart::Table { columns: vec!["Date", "Player", "To", "Deal", "Fee", "Value now"].into_iter().map(String::from).collect(), rows: outs },
        ),
    ]
}

fn academy(ctx: &Ctx) -> Vec<Panel> {
    let club = ctx.career.club_id;
    let first_team: Vec<u8> = {
        let mut v: Vec<u8> = ctx.world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.ability).collect();
        v.sort_unstable_by(|a, b| b.cmp(a));
        v.into_iter().take(18).collect()
    };
    let bar = first_team.last().copied().unwrap_or(50);
    let young: Vec<&crate::model::Player> =
        ctx.world.squad(club).filter(|p| p.squad == SquadRole::Youth || p.person.birth_date.age_on(ctx.career.date) <= 20).collect();
    let mut rows = Vec::new();
    let mut points = Vec::new();
    for p in &young {
        let age = p.person.birth_date.age_on(ctx.career.date);
        let (lo, hi) = blur(ctx, "pot", p.id, p.hidden.potential.max(p.ability));
        let mid = (f32::from(lo) + f32::from(hi)) / 2.0;
        // A rough path: half the gap to the ceiling closes every two years.
        let gap = (mid - f32::from(p.ability)).max(0.0);
        let need = f32::from(bar) - f32::from(p.ability);
        let eta = if need <= 0.0 {
            "Ready now".to_string()
        } else if gap <= need {
            "Unlikely".to_string()
        } else {
            let years = -2.0 * (1.0 - need / gap).ln() / std::f32::consts::LN_2;
            format!("about {:.1} years", years.max(0.3))
        };
        rows.push(Row {
            cells: vec![
                p.person.display_name(),
                format!("{:?}", p.position),
                age.to_string(),
                p.ability.to_string(),
                format!("{lo}-{hi}"),
                eta,
                if p.squad == SquadRole::Youth { "Youth".into() } else { "First team".into() },
            ],
            tone: if need <= 0.0 { "good".into() } else { String::new() },
            player: Some(p.id),
        });
        points.push(Point {
            x: age as f32,
            y: f32::from(p.ability),
            size: 0.3 + (mid / 100.0) * 0.7,
            label: p.person.display_name(),
            colour: if mid >= f32::from(bar) + 5.0 { "good".into() } else { "muted".into() },
            detail: format!("potential {lo}-{hi}"),
            player: Some(p.id),
        });
    }
    let mut by_pos: BTreeMap<String, u32> = BTreeMap::new();
    for p in &young {
        *by_pos.entry(pos_group(p.position).to_string()).or_default() += 1;
    }
    let intakes = ctx.career.academy.intakes.len();
    vec![
        panel(
            "acad_scatter",
            "Youngsters on the way",
            "l",
            Chart::Scatter { x_label: "Age".into(), y_label: "Ability".into(), points, x_ref: None, y_ref: Some(f32::from(bar)), quadrants: Vec::new() },
        )
        .sub(format!("The line is the first team's 18th best ({bar}). Bigger circles have a higher ceiling; green ones should pass the line."))
        .help("36. Academy pipeline"),
        panel(
            "acad_pos",
            "Pipeline by position",
            "l",
            Chart::Bars {
                categories: by_pos.keys().cloned().collect(),
                series: vec![BarSeries { name: "Youngsters".into(), colour: "accent".into(), values: by_pos.values().map(|v| *v as f32).collect() }],
                stacked: false,
                horizontal: true,
                unit: String::new(),
            },
        )
        .sub(format!("{intakes} intakes so far.")),
        panel(
            "acad_table",
            "When they could be ready",
            "xl",
            Chart::Table {
                columns: vec!["Player", "Pos", "Age", "Ability", "Potential (analysts)", "First-team ready", "Squad"].into_iter().map(String::from).collect(),
                rows,
            },
        )
        .help("36. Academy pipeline"),
    ]
}

fn injuries(ctx: &Ctx) -> Vec<Panel> {
    let hist = &ctx.career.extra.medical.history;
    if hist.is_empty() && ctx.career.extra.medical.open.is_empty() {
        return vec![empty("inj", "Injuries", "xl", "No injuries recorded at the club yet.")];
    }
    let mut parts: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut months = [0f32; 12];
    let mut players: BTreeMap<Id, (String, u32, u32)> = BTreeMap::new();
    for h in hist {
        let e = parts.entry(format!("{:?}", h.part)).or_default();
        e.0 += 1;
        e.1 += u32::from(h.days);
        months[usize::from(h.since.month.saturating_sub(1)).min(11)] += 1.0;
        let p = players.entry(h.player).or_insert((ctx.name(h.player), 0, 0));
        p.1 += 1;
        p.2 += u32::from(h.days);
    }
    let mut pv: Vec<(String, (u32, u32))> = parts.into_iter().collect();
    pv.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
    let mut pl: Vec<(Id, (String, u32, u32))> = players.into_iter().collect();
    pl.sort_by(|a, b| b.1 .2.cmp(&a.1 .2));
    let days: u32 = hist.iter().map(|h| u32::from(h.days)).sum();
    let open = ctx.career.extra.medical.open.len();
    vec![
        panel(
            "inj_tiles",
            "Injury analytics",
            "xl",
            Chart::Tiles {
                tiles: vec![
                    tile("Injuries", hist.len().to_string(), "finished, at the club", ""),
                    tile("Days lost", days.to_string(), "", ""),
                    tile("Out now", open.to_string(), "", if open >= 4 { "bad" } else { "" }),
                ],
            },
        )
        .help("37. Injury analytics"),
        panel(
            "inj_parts",
            "By body part",
            "l",
            Chart::Bars {
                categories: pv.iter().map(|x| x.0.clone()).collect(),
                series: vec![
                    BarSeries { name: "Injuries".into(), colour: "bad".into(), values: pv.iter().map(|x| x.1 .0 as f32).collect() },
                    BarSeries { name: "Days out / 10".into(), colour: "muted".into(), values: pv.iter().map(|x| r1(x.1 .1 as f32 / 10.0)).collect() },
                ],
                stacked: false,
                horizontal: true,
                unit: String::new(),
            },
        )
        .help("37. Injury analytics"),
        panel(
            "inj_months",
            "By month",
            "l",
            Chart::Bars {
                categories: vec!["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].into_iter().map(String::from).collect(),
                series: vec![BarSeries { name: "Injuries".into(), colour: "bad".into(), values: months.to_vec() }],
                stacked: false,
                horizontal: false,
                unit: String::new(),
            },
        ),
        panel(
            "inj_players",
            "By player",
            "l",
            Chart::Table {
                columns: vec!["Player".into(), "Injuries".into(), "Days out".into()],
                rows: pl
                    .iter()
                    .take(15)
                    .map(|(id, (n, c, d))| Row { cells: vec![n.clone(), c.to_string(), d.to_string()], tone: String::new(), player: Some(*id) })
                    .collect(),
            },
        ),
    ]
}
