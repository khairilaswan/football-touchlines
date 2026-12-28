//! Charts for the game's ordinary screens: the player profile, match
//! details, the squad, the finances, the league tables and the value trend
//! of transfer targets. They are built from game data only, in the same
//! panel shapes as the Analytics hub, so the screens draw them with the
//! hub's chart kit.
//!
//! `page` names the screen; `args` carries what it shows (a player, a
//! fixture, a league).

use super::*;
use crate::career::calendar::Fixture;
use crate::career::dynamics::{self, Tier};
use crate::date::Date;
use crate::matchsim::analysis::{GRID_X, GRID_Y};
use crate::model::CompetitionKind;

/// The screens that have charts, for the assistant and the tests.
pub const PAGES: [&str; 5] = ["player", "match", "squad", "finances", "league"];

/// The charts for one screen.
pub fn page(world: &World, career: &Career, page: &str, args: &Value) -> Result<Vec<Panel>, String> {
    let an = analyst(world, career);
    let ctx = Ctx::new(world, career, an, args);
    Ok(match page {
        "player" => {
            let id = ctx.arg_id("player").ok_or("Which player?")?;
            let p = world.player(id).ok_or("There is no such player.")?;
            player(&ctx, p)
        }
        "match" => match_charts(&ctx, ctx.arg_id("fixture").ok_or("Which match?")?),
        "squad" => squad(&ctx),
        "finances" => finances(&ctx),
        "league" => {
            let comp = ctx.arg_id("competition").or_else(|| world.club(career.club_id).map(|c| c.competition_id)).ok_or("Which league?")?;
            league(&ctx, comp)
        }
        other => return Err(format!("There are no charts for {other}.")),
    })
}

/// A date as years (2026.5 is about the start of July 2026).
pub fn years(d: Date) -> f32 {
    let start = Date::new(d.year, 1, 1).to_days();
    let next = Date::new(d.year + 1, 1, 1).to_days();
    d.year as f32 + (d.to_days() - start) as f32 / (next - start) as f32
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn month_label(d: Date) -> String {
    format!("{} {:02}", MONTHS[usize::from(d.month.clamp(1, 12)) - 1], d.year.rem_euclid(100))
}

fn surname(ctx: &Ctx, id: Id) -> String {
    ctx.world.player(id).map(|p| p.person.last_name.clone()).unwrap_or_else(|| ctx.name(id))
}

fn short_club(ctx: &Ctx, id: Id) -> String {
    ctx.world.club(id).map(|c| if c.short_name.is_empty() { c.name.clone() } else { c.short_name.clone() }).unwrap_or_else(|| ctx.club(id))
}

// ------------------------------------------------------------ player

fn player(ctx: &Ctx, p: &Player) -> Vec<Panel> {
    vec![shape(ctx, p), form_line(ctx, p), heat_map(ctx, p), value_trend(ctx, p)]
}

/// The attribute shape: his attributes in groups against a typical player
/// in his position in the division. Uses what the scouts see for others.
pub fn shape(ctx: &Ctx, p: &Player) -> Panel {
    let axes = players::radar_axes(p.position);
    let a = players::seen_attrs(ctx, p);
    let pool = players::peers(ctx, p);
    let mine: Vec<f32> = axes.iter().map(|(_, names)| r1(players::axis_value(&a, names))).collect();
    let typical: Vec<f32> = axes
        .iter()
        .map(
            |(_, names)| {
                if pool.is_empty() {
                    50.0
                } else {
                    r1(pool.iter().map(|q| players::axis_value(&q.attributes, names)).sum::<f32>() / pool.len() as f32)
                }
            },
        )
        .collect();
    let group = pos_group(p.position).to_lowercase();
    let best = axes.iter().zip(&mine).max_by(|a, b| a.1.total_cmp(b.1)).map(|(x, _)| x.0).unwrap_or("");
    let worst = axes.iter().zip(&mine).min_by(|a, b| a.1.total_cmp(b.1)).map(|(x, _)| x.0).unwrap_or("");
    let ours = p.club_id == Some(ctx.career.club_id);
    let mut pn = panel(
        "shape",
        "Attribute shape",
        "l",
        Chart::Radar {
            axes: axes.iter().map(|x| x.0.to_string()).collect(),
            series: vec![
                RadarSeries { name: format!("Typical {group} in the division"), colour: "muted".into(), values: typical },
                RadarSeries { name: p.person.display_name(), colour: "accent".into(), values: mine },
            ],
        },
    )
    .sub(format!("His attributes in groups, on the 1 to 100 scale. Strongest: {}. Weakest: {}.", best.to_lowercase(), worst.to_lowercase()));
    if !ours {
        pn = pn.note("Other clubs' players are drawn from what your scouts have seen: scout him to sharpen the shape.");
    }
    pn
}

/// The ratings of a player's matches this season, every competition, oldest first.
pub fn season_ratings<'a>(ctx: &Ctx<'a>, id: Id) -> Vec<(&'a Fixture, f32, u8)> {
    let mut v: Vec<(&Fixture, f32, u8)> = ctx
        .career
        .season
        .fixtures
        .iter()
        .filter_map(|f| {
            let r = f.result.as_ref()?;
            let rp = r.players.iter().find(|x| x.id() == id && x.minutes() > 0)?;
            Some((f, rp.rating(), rp.team()))
        })
        .collect();
    v.sort_by_key(|(f, _, _)| (f.date, f.id));
    v
}

/// The last ten match ratings with the season average.
pub fn form_line(ctx: &Ctx, p: &Player) -> Panel {
    let all = season_ratings(ctx, p.id);
    if all.is_empty() {
        return empty("form", "Form", "l", "No matches this season yet.");
    }
    let avg = all.iter().map(|x| x.1).sum::<f32>() / all.len() as f32;
    let last: Vec<_> = all.iter().rev().take(10).rev().collect();
    let mut pts = Vec::new();
    let mut ticks = Vec::new();
    let mut marks = Vec::new();
    for (i, (f, rating, side)) in last.iter().enumerate() {
        let x = i as f32 + 1.0;
        pts.push((x, r1(*rating)));
        let opp = if *side == 0 { f.away } else { f.home };
        let r = f.result.as_ref().expect("played");
        let (gf, ga) = if *side == 0 { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
        ticks.push((x, format!("{} {gf}-{ga}", short_club(ctx, opp))));
        let goals = r.goals.iter().filter(|g| g.player == p.id && !g.own_goal).count();
        let assists = r.goals.iter().filter(|g| g.assist == Some(p.id)).count();
        if goals + assists > 0 {
            let mut what = Vec::new();
            if goals > 0 {
                what.push(if goals == 1 { "goal".to_string() } else { format!("{goals} goals") });
            }
            if assists > 0 {
                what.push(if assists == 1 { "assist".to_string() } else { format!("{assists} assists") });
            }
            marks.push(Mark {
                x,
                y: Some(r1(*rating)),
                label: format!("{} v {}: {}", f.date, ctx.club(opp), what.join(" and ")),
                kind: "good".into(),
                hidden: false,
            });
        }
    }
    let n = last.len() as f32;
    let mut line_avg = series("Season average", "muted", vec![(1.0, r2(avg)), (n.max(1.0), r2(avg))]);
    line_avg.dashed = true;
    let mut me = series("Rating", "accent", pts.clone());
    me.area = false;
    let recent = pts.iter().rev().take(3).map(|x| x.1).sum::<f32>() / pts.len().min(3) as f32;
    let word = if recent >= avg + 0.3 {
        "on the up"
    } else if recent <= avg - 0.3 {
        "dipping"
    } else {
        "steady"
    };
    panel(
        "form",
        "Form",
        "l",
        Chart::Line {
            x_label: "Match".into(),
            y_label: "Rating".into(),
            series: vec![me, line_avg],
            marks,
            y_min: Some(5.0),
            y_max: Some(9.5),
            x_ticks: ticks,
            zero: false,
        },
    )
    .sub(format!("His last {} ratings in every competition; the season average is {avg:.2}. Form is {word}. Goals and assists are marked.", last.len()))
}

/// Where he plays: his heat map over the club's recent analysed matches.
pub fn heat_map(ctx: &Ctx, p: &Player) -> Panel {
    let mut sum = vec![0u32; GRID_X * GRID_Y];
    let mut matches = 0;
    for (_, d) in ctx.detailed().iter().rev() {
        let Some(h) = d.heat.as_ref() else { continue };
        let Some((_, hin, hout)) = h.players.iter().find(|x| x.0 == p.id) else { continue };
        matches += 1;
        for (i, v) in hin.iter().chain(hout.iter()).enumerate() {
            if let Some(s) = sum.get_mut(i % (GRID_X * GRID_Y)) {
                *s += u32::from(*v);
            }
        }
    }
    if matches == 0 {
        let text = if p.club_id == Some(ctx.career.club_id) {
            "His heat map fills in once he plays a match for the club (the latest twelve are kept)."
        } else {
            "Heat maps come from your own club's matches: he has not played in one that is still kept."
        };
        return empty("heat", "Heat map", "l", text);
    }
    let max = sum.iter().copied().max().unwrap_or(1).max(1) as f32;
    let values = sum.iter().map(|v| r2(*v as f32 / max)).collect();
    panel(
        "heat",
        "Heat map",
        "l",
        Chart::Pitch { layers: vec![Layer::Heat { cols: GRID_X, rows: GRID_Y, values, colour: "accent".into() }], legend: Vec::new() },
    )
    .sub(format!(
        "Where he was over {matches} recent match{} with your club, with and without the ball. Attacking left to right.",
        if matches == 1 { "" } else { "es" }
    ))
    .needs(&ctx.an, STANDARD)
}

/// Market value over time: weekly for the club's own players, every other
/// week for the players it watches.
pub fn value_trend(ctx: &Ctx, p: &Player) -> Panel {
    let mut points: Vec<(Date, i64)> = if p.club_id == Some(ctx.career.club_id) {
        super::super::club_weeks(ctx.career).filter_map(|w| w.players.iter().find(|x| x.id == p.id).map(|x| (w.date, x.value))).collect()
    } else {
        ctx.career.statlab.watched.get(&p.id).cloned().unwrap_or_default()
    };
    if points.last().is_none_or(|(d, _)| *d != ctx.career.date) {
        points.push((ctx.career.date, p.value));
    }
    if points.len() < 2 {
        let text = if p.club_id == Some(ctx.career.club_id) {
            "His value is recorded every week: the trend starts next week."
        } else {
            "Shortlist him or have him scouted and his value is recorded every other week from then on."
        };
        return empty("value", "Value trend", "l", text).sub(format!("Now {}", money(p.value)));
    }
    let x0 = points[0].0;
    let pts: Vec<(f32, f32)> = points.iter().map(|(d, v)| (x0.days_until(*d) as f32, r2(*v as f32 / 1e6))).collect();
    let mut ticks = Vec::new();
    let mut last_month = (0, 0);
    for (d, _) in &points {
        if (d.year, d.month) != last_month && (ticks.is_empty() || x0.days_until(*d) as f32 - ticks.last().map(|t: &(f32, String)| t.0).unwrap_or(0.0) >= 45.0)
        {
            ticks.push((x0.days_until(*d) as f32, month_label(*d)));
            last_month = (d.year, d.month);
        }
    }
    let first = points[0].1;
    let change = p.value - first;
    let mut s = series("Value", "accent", pts);
    s.area = true;
    let mut marks = Vec::new();
    for h in ctx.career.extra.medical.history.iter().filter(|h| h.player == p.id && h.since >= x0) {
        marks.push(Mark {
            x: x0.days_until(h.since) as f32,
            y: None,
            label: format!("Injured: {} ({} days)", h.name, h.days),
            kind: "bad".into(),
            hidden: false,
        });
    }
    panel(
        "value",
        "Value trend",
        "l",
        Chart::Line { x_label: "Date".into(), y_label: "£m".into(), series: vec![s], marks, y_min: Some(0.0), y_max: None, x_ticks: ticks, zero: false },
    )
    .sub(format!("Now {}: {}{} since {}.", money(p.value), if change >= 0 { "+" } else { "" }, money(change), month_label(x0)))
}

// ------------------------------------------------------------ match

/// Charts for one match this season: the full set for the club's own
/// analysed matches, a goals race and the numbers for any other.
pub fn match_charts(ctx: &Ctx, fixture: Id) -> Vec<Panel> {
    let year = ctx.career.season.year;
    if let Some((m, d)) = ctx.detailed().into_iter().find(|(m, _)| m.fixture_id == fixture && m.season == year) {
        let mut xg = matches::xg_timeline(ctx, m, d);
        xg.title = "xG race".into();
        let mut mom = matches::momentum(ctx, m, d);
        mom.notes.clear();
        let legend = vec![("goal".into(), "Goal".into()), ("saved".into(), "On target".into()), ("missed".into(), "Off target".into())];
        let mut shots = matches::shot_dots(ctx, d, true);
        // Their shots mirrored onto the left half, so both fit one pitch.
        for mut s in matches::shot_dots(ctx, d, false) {
            s.x = 1.0 - s.x;
            s.y = 1.0 - s.y;
            shots.push(s);
        }
        for s in &mut shots {
            s.clip = None;
        }
        let ours = d.shots.iter().filter(|s| s.us).count();
        let theirs = d.shots.len() - ours;
        let mut out = vec![
            mom,
            xg,
            panel("shots", "Shot map", "l", Chart::Pitch { layers: vec![Layer::Shots { shots }], legend })
                .sub(format!("Our {ours} shots attack to the right, their {theirs} to the left. Bigger circles were better chances.")),
        ];
        for us in [true, false] {
            let title = if us { format!("{} pass network", short_club(ctx, m.club_id)) } else { format!("{} pass network", short_club(ctx, m.opponent_id)) };
            let key = if us { "network_us" } else { "network_them" };
            match matches::network(ctx, d, us) {
                Some(l) => out.push(
                    panel(key, title, "l", Chart::Pitch { layers: vec![l], legend: Vec::new() })
                        .sub("Players at their average spot with the ball; circles grow with passes made, lines with passes between them.")
                        .needs(&ctx.an, STANDARD),
                ),
                None => out.push(empty(key, &title, "l", "No passing data for this side.")),
            }
        }
        return out;
    }
    let Some(f) = ctx.career.fixture(fixture) else {
        return vec![empty("none", "Charts", "xl", "This match is not in this season's fixtures.")];
    };
    let Some(r) = f.result.as_ref() else {
        return vec![empty("none", "Charts", "xl", "Charts appear once the match is played.")];
    };
    let len = if r.extra_time { 120.0 } else { 90.0 };
    let mut out = Vec::new();
    let mut race = Vec::new();
    let mut marks = Vec::new();
    for side in [0u8, 1] {
        let mut pts = vec![(0.0, 0.0)];
        let mut n = 0.0;
        for g in r.goals.iter().filter(|g| g.team == side) {
            pts.push((f32::from(g.minute), n));
            n += 1.0;
            pts.push((f32::from(g.minute), n));
            let who = surname(ctx, g.player);
            marks.push(Mark {
                x: f32::from(g.minute),
                y: Some(n),
                label: format!("{}' {who}{}{}", crate::career::calendar::minute_text(g.minute, g.stoppage), if g.penalty { " (pen)" } else { "" }, if g.own_goal { " (og)" } else { "" }),
                kind: if side == 0 { "goal_us" } else { "goal_them" }.into(),
                hidden: false,
            });
        }
        pts.push((len, n));
        let mut s = series(&short_club(ctx, if side == 0 { f.home } else { f.away }), if side == 0 { "us" } else { "them" }, pts);
        s.step = true;
        race.push(s);
    }
    out.push(
        panel(
            "goals",
            "Goals race",
            "l",
            Chart::Line {
                x_label: "Minute".into(),
                y_label: "Goals".into(),
                series: race,
                marks,
                y_min: Some(0.0),
                y_max: Some(f32::from(r.home_goals.max(r.away_goals)).max(1.0) + 0.5),
                x_ticks: vec![(45.0, "HT".into()), (len, "FT".into())],
                zero: false,
            },
        )
        .sub("Each goal as it went in."),
    );
    if let Some([h, a]) = r.stats {
        let rows: [(&str, f32, f32); 6] = [
            ("Possession %", h.possession, a.possession),
            ("Shots", f32::from(h.shots), f32::from(a.shots)),
            ("On target", f32::from(h.on_target), f32::from(a.on_target)),
            ("Expected goals", h.xg, a.xg),
            ("Corners", f32::from(h.corners), f32::from(a.corners)),
            ("Fouls", f32::from(h.fouls), f32::from(a.fouls)),
        ];
        // Each row as shares of the pair, so very different scales sit together.
        let share = |x: f32, y: f32| if x + y > 0.0 { r1(x / (x + y) * 100.0) } else { 50.0 };
        out.push(
            panel(
                "balance",
                "Balance of play",
                "l",
                Chart::Bars {
                    categories: rows.iter().map(|r| format!("{} ({} – {})", r.0, fmt_num(r.1), fmt_num(r.2))).collect(),
                    series: vec![
                        BarSeries { name: short_club(ctx, f.home), colour: "us".into(), values: rows.iter().map(|r| share(r.1, r.2)).collect() },
                        BarSeries { name: short_club(ctx, f.away), colour: "them".into(), values: rows.iter().map(|r| share(r.2, r.1)).collect() },
                    ],
                    stacked: false,
                    horizontal: true,
                    unit: "%".into(),
                },
            )
            .sub("Each side's share of the numbers."),
        );
    }
    out.push(empty(
        "more",
        "Momentum, shot maps and pass networks",
        "xl",
        "Your analysts keep the full set (momentum, xG race, shot map and pass networks) for your own club's matches.",
    ));
    out
}

fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{:.0}", v)
    } else {
        format!("{v:.2}")
    }
}

// ------------------------------------------------------------ squad

pub fn squad(ctx: &Ctx) -> Vec<Panel> {
    vec![hierarchy_map(ctx), contract_timeline(ctx)]
}

fn tier_colour(t: Tier) -> &'static str {
    match t {
        Tier::TeamLeader => "accent",
        Tier::HighlyInfluential => "us",
        Tier::Influential => "info",
        Tier::Other => "muted",
    }
}

/// Happiness against influence in the dressing room.
pub fn hierarchy_map(ctx: &Ctx) -> Panel {
    let view = dynamics::view(ctx.world, ctx.career);
    if view.players.is_empty() {
        return empty("hierarchy", "Happiness and hierarchy", "l", "No senior players at the club.");
    }
    let cut = view.players.iter().filter(|p| p.tier != Tier::Other).map(|p| p.influence).min().unwrap_or(0);
    let points = view
        .players
        .iter()
        .map(|p| Point {
            x: p.influence as f32,
            y: f32::from(p.happiness),
            size: 0.35 + (p.years_at_club.min(8.0) / 8.0) * 0.65,
            label: p.name.clone(),
            colour: tier_colour(p.tier).into(),
            detail: format!(
                "{} · {:?}, {} · {}{} · {:.1} years at the club",
                p.tier.label(),
                p.position,
                p.age,
                p.mood_word,
                if p.captain { " · captain" } else { "" },
                p.years_at_club
            ),
            player: Some(p.id),
        })
        .collect();
    let unhappy_leaders: Vec<&str> = view.players.iter().filter(|p| p.tier != Tier::Other && p.happiness <= -12).map(|p| p.name.as_str()).take(3).collect();
    let mut pn = panel(
        "hierarchy",
        "Happiness and hierarchy",
        "l",
        Chart::Scatter {
            x_label: "Influence in the dressing room".into(),
            y_label: "Happiness".into(),
            points,
            x_ref: Some(cut as f32),
            y_ref: Some(0.0),
            quadrants: vec!["Happy, little say".into(), "Happy and influential".into(), "Unhappy on the fringe".into(), "Unhappy and influential: act".into()],
        },
    )
    .sub("Each senior player: further right has more say, higher is happier. Colour is his place in the pecking order, size his years at the club.");
    if !unhappy_leaders.is_empty() {
        pn = pn.note(format!("Influential and unhappy: {}. Their mood spreads to the rest.", unhappy_leaders.join(", ")));
    }
    pn
}

/// Every contract on one time line, soonest to run out first.
pub fn contract_timeline(ctx: &Ctx) -> Panel {
    let today = ctx.career.date;
    let now = years(today);
    let mut list: Vec<&Player> =
        ctx.world.squad(ctx.career.club_id).filter(|p| p.contract.is_some() && p.loan.as_ref().is_none_or(|l| l.parent_id == ctx.career.club_id)).collect();
    list.sort_by_key(|p| (p.contract.as_ref().map(|c| c.expires), pos_order(p.position)));
    if list.is_empty() {
        return empty("contracts", "Contract timeline", "xl", "No contracts to show.");
    }
    let last = list.iter().filter_map(|p| p.contract.as_ref().map(|c| years(c.expires))).fold(now + 1.0, f32::max);
    let end = last.ceil().max(now + 2.0);
    let rows: Vec<Span> = list
        .iter()
        .map(|p| {
            let c = p.contract.as_ref().expect("filtered");
            let to = years(c.expires);
            let left = to - now;
            let colour = if left < 1.0 {
                "bad"
            } else if left < 2.0 {
                "them"
            } else {
                "us"
            };
            Span {
                label: format!("{} ({:?})", p.person.display_name(), p.position),
                from: now,
                to,
                colour: colour.into(),
                detail: format!(
                    "Until {} · {} a week · age {}{}",
                    c.expires,
                    money(c.wage_weekly),
                    ctx.world.age(&p.person),
                    c.release_clause.map(|r| format!(" · release clause {}", money(r))).unwrap_or_default()
                ),
                end: format!("{}", c.expires.year),
                player: Some(p.id),
            }
        })
        .collect();
    let soon = rows.iter().filter(|r| r.to - now < 1.0).count();
    let ticks = ((now.floor() as i32 + 1)..=(end as i32)).map(|y| (y as f32, y.to_string())).collect();
    panel(
        "contracts",
        "Contract timeline",
        "xl",
        Chart::Timeline {
            from: now.floor(),
            to: end,
            now: Some(now),
            ticks,
            rows,
            legend: vec![("bad".into(), "Under a year".into()), ("them".into(), "One to two years".into()), ("us".into(), "Longer".into())],
        },
    )
    .sub(if soon > 0 {
        format!("{soon} contract{} run{} out within a year. Click a name for his profile.", if soon == 1 { "" } else { "s" }, if soon == 1 { "s" } else { "" })
    } else {
        "No contract runs out within a year. Click a name for his profile.".to_string()
    })
}

// ------------------------------------------------------------ finances

pub fn finances(ctx: &Ctx) -> Vec<Panel> {
    vec![money_flow(ctx), budgets(ctx)]
}

/// This season's money: where it came from and where it went.
pub fn money_flow(ctx: &Ctx) -> Panel {
    let Some(cs) = ctx.career.clubs.get(&ctx.career.club_id) else {
        return empty("flow", "Income and spending", "l", "No accounts yet.");
    };
    let l = &cs.ledger;
    let ins: [(&str, i64, &str); 8] = [
        ("Ticket sales", l.gate, "us"),
        ("Television", l.tv, "info"),
        ("Sponsorship", l.sponsorship, "accent"),
        ("Shop and hospitality", l.commercial, "good"),
        ("Prize money", l.prize, "#c9a227"),
        ("Owner investment", l.owner_funding, "#5bb0b5"),
        ("Players sold", l.transfers_in, "#7b8fd1"),
        ("Player fines", l.fines, "#a0a0a0"),
    ];
    let outs: [(&str, i64, &str); 10] = [
        ("Player wages", l.player_wages, "them"),
        ("Staff wages", l.staff_wages, "#d99a2c"),
        ("Players bought", l.transfers_out, "bad"),
        ("Bonuses and agents", l.fees_and_bonuses, "#b5654a"),
        ("Youth academy", l.academy, "#9a7bd1"),
        ("Facilities", l.facilities, "#8c8c6a"),
        ("Loan interest", l.loans, "#a0566e"),
        ("Scouting", l.scouting, "#6e8ca0"),
        ("FFP fines", l.ffp_fines, "#8c3b3b"),
        ("Tax", l.tax, "#7a7a7a"),
    ];
    let item = |(label, v, c): &(&str, i64, &str)| FlowItem { label: (*label).into(), value: *v as f32, colour: (*c).into(), detail: money(*v) };
    let mut inputs: Vec<FlowItem> = ins.iter().filter(|x| x.1 > 0).map(item).collect();
    let mut outputs: Vec<FlowItem> = outs.iter().filter(|x| x.1 > 0 && !x.0.is_empty()).map(item).collect();
    if inputs.is_empty() && outputs.is_empty() {
        return empty("flow", "Income and spending", "l", "Nothing has come in or gone out yet this season.");
    }
    let (inc, exp) = (l.income(), l.expenses());
    let net = inc - exp;
    if net > 0 {
        outputs.push(FlowItem { label: "Left over".into(), value: net as f32, colour: "good".into(), detail: money(net) });
    } else if net < 0 {
        inputs.push(FlowItem { label: "From the bank".into(), value: (-net) as f32, colour: "muted".into(), detail: money(-net) });
    }
    let top_in = ins.iter().max_by_key(|x| x.1).map(|x| x.0).unwrap_or("");
    let top_out = outs.iter().max_by_key(|x| x.1).map(|x| x.0).unwrap_or("");
    panel("flow", "Income and spending", "xl", Chart::Flow { centre: "The club".into(), inputs, outputs, unit: "£".into() }).sub(format!(
        "This season so far: {} in, {} out ({}{}). Most comes from {} and most goes on {}.",
        money(inc),
        money(exp),
        if net >= 0 { "+" } else { "" },
        money(net),
        top_in.to_lowercase(),
        top_out.to_lowercase()
    ))
}

/// The weekly wage bill against the wage budget, and the transfer money.
pub fn budgets(ctx: &Ctx) -> Panel {
    let Some(club) = ctx.world.club(ctx.career.club_id) else {
        return empty("budgets", "Wage budget", "xl", "No club.");
    };
    let (players, staff) = crate::career::market::weekly_wages(ctx.world, club.id);
    let budget = club.finances.wage_budget_weekly;
    // The wage budget covers players and backroom staff (as signings and new contracts are checked).
    let room = crate::career::market::wage_room(ctx.world, club.id);
    let wage = BudgetBar {
        label: "Wages a week".into(),
        parts: vec![("Players".into(), players as f32, "them".into()), ("Staff".into(), staff as f32, "#d99a2c".into())],
        limit: (budget > 0).then_some(budget as f32),
        limit_label: format!("Budget {}", money(budget)),
        unit: "£".into(),
        text: if room >= 0 { format!("{} a week of room in the budget", money(room)) } else { format!("{} a week over the budget", money(-room)) },
        tone: if room < 0 {
            "bad".into()
        } else if (room as f32) < budget as f32 * 0.05 {
            "ok".into()
        } else {
            "good".into()
        },
    };
    let spent = ctx.career.clubs.get(&club.id).map(|c| c.ledger.transfers_out).unwrap_or(0);
    let left = club.finances.transfer_budget.max(0);
    let transfer = BudgetBar {
        label: "Transfer money this season".into(),
        parts: vec![("Spent".into(), spent as f32, "bad".into()), ("Left to spend".into(), left as f32, "good".into())],
        limit: None,
        limit_label: String::new(),
        unit: "£".into(),
        text: format!("{} spent, {} left", money(spent), money(left)),
        tone: String::new(),
    };
    panel("budgets", "Wage budget", "xl", Chart::Budget { bars: vec![wage, transfer] }).sub(format!(
        "The weekly wage bill (players and backroom staff) against the budget the board set, about {} a season, and the transfer money.",
        money((players + staff) * 52)
    ))
}

// ------------------------------------------------------------ league

pub fn league(ctx: &Ctx, comp: Id) -> Vec<Panel> {
    let Some(c) = ctx.world.competition(comp) else {
        return vec![empty("none", "League", "xl", "There is no such league.")];
    };
    if c.kind != CompetitionKind::League {
        return vec![empty("none", "League", "xl", "Charts are for leagues.")];
    }
    let clubs = ctx.career.season.leagues.get(&comp).cloned().unwrap_or_default();
    let fixtures: Vec<&Fixture> =
        ctx.career.season.fixtures.iter().filter(|f| f.competition_id == comp && f.kind == crate::career::calendar::FixtureKind::League).collect();
    let played_rounds: Vec<u16> = {
        let mut r: Vec<u16> = fixtures.iter().filter(|f| f.result.is_some()).map(|f| f.round).collect();
        r.sort_unstable();
        r.dedup();
        r
    };
    if played_rounds.is_empty() || clubs.is_empty() {
        return vec![empty("positions", "Position over time", "xl", "The charts start after the first round of matches.")];
    }
    // The table after each round, accumulated incrementally across rounds.
    let mut by_round: BTreeMap<u16, Vec<&Fixture>> = BTreeMap::new();
    for &f in fixtures.iter().filter(|f| f.result.is_some()) {
        by_round.entry(f.round).or_default().push(f);
    }
    let mut row_map: BTreeMap<Id, crate::career::TableRow> =
        clubs.iter().map(|&c| (c, crate::career::TableRow { club_id: c, ..Default::default() })).collect();
    let mut tables: Vec<(u16, Vec<crate::career::TableRow>)> = Vec::with_capacity(played_rounds.len());
    for &r in &played_rounds {
        if let Some(mut rfix) = by_round.remove(&r) {
            rfix.sort_by_key(|f| (f.date, f.id));
            for f in rfix {
                let res = f.result.as_ref().unwrap();
                for (club, gf, ga) in [(f.home, res.home_goals, res.away_goals), (f.away, res.away_goals, res.home_goals)] {
                    let Some(row) = row_map.get_mut(&club) else { continue };
                    row.played += 1;
                    row.goals_for += u16::from(gf);
                    row.goals_against += u16::from(ga);
                    let c = match gf.cmp(&ga) {
                        std::cmp::Ordering::Greater => {
                            row.won += 1;
                            row.points += 3;
                            'W'
                        }
                        std::cmp::Ordering::Equal => {
                            row.drawn += 1;
                            row.points += 1;
                            'D'
                        }
                        std::cmp::Ordering::Less => {
                            row.lost += 1;
                            'L'
                        }
                    };
                    row.form.push(c);
                    if row.form.len() > 5 {
                        row.form.remove(0);
                    }
                }
            }
        }
        let mut t: Vec<crate::career::TableRow> = row_map.values().cloned().collect();
        t.sort_by(|a, b| {
            let gd = |x: &crate::career::TableRow| i32::from(x.goals_for) - i32::from(x.goals_against);
            b.points.cmp(&a.points).then(gd(b).cmp(&gd(a))).then(b.goals_for.cmp(&a.goals_for)).then(a.club_id.cmp(&b.club_id))
        });
        tables.push((r, t));
    }
    let focus =
        if clubs.contains(&ctx.career.club_id) { ctx.career.club_id } else { tables.last().and_then(|t| t.1.first()).map(|r| r.club_id).unwrap_or(clubs[0]) };
    let leader_now = tables.last().and_then(|t| t.1.first()).map(|r| r.club_id).unwrap_or(focus);
    let n = clubs.len() as u8;

    // Position over time.
    let mut series_list: Vec<Series> = Vec::new();
    let final_order: Vec<Id> = tables.last().map(|t| t.1.iter().map(|r| r.club_id).collect()).unwrap_or_default();
    for club in &final_order {
        let pts: Vec<(f32, f32)> =
            tables.iter().map(|(r, t)| (f32::from(*r), t.iter().position(|x| x.club_id == *club).map(|i| i as f32 + 1.0).unwrap_or(f32::from(n)))).collect();
        let colour = if *club == focus {
            "us"
        } else if *club == leader_now {
            "accent"
        } else {
            "muted"
        };
        series_list.push(series(&ctx.club(*club), colour, pts));
    }
    let mut zones = Vec::new();
    if c.tier == Some(1) {
        zones.push(Zone { from: 1, to: 1, label: "Champions".into(), tone: "good".into() });
    } else if c.auto_promotion > 0 {
        zones.push(Zone { from: 1, to: c.auto_promotion, label: "Promotion".into(), tone: "good".into() });
    }
    if let Some((a, b)) = c.playoff_places {
        zones.push(Zone { from: a, to: b, label: "Play-offs".into(), tone: "ok".into() });
    }
    if c.relegation > 0 {
        zones.push(Zone { from: n.saturating_sub(c.relegation) + 1, to: n, label: "Relegation".into(), tone: "bad".into() });
    }
    let ticks = played_rounds
        .iter()
        .filter(|r| **r == 1 || *r % 5 == 0 || Some(**r) == played_rounds.last().copied())
        .map(|r| (f32::from(*r), r.to_string()))
        .collect();
    let pos_now = final_order.iter().position(|x| *x == focus).map(|i| i + 1).unwrap_or(0);
    let best = series_list.iter().find(|s| s.colour == "us").map(|s| s.points.iter().map(|p| p.1).fold(f32::MAX, f32::min)).unwrap_or(0.0);
    let positions =
        panel("positions", "Position over time", "xl", Chart::Rank { teams: n, series: series_list, zones, x_ticks: ticks, x_label: "Round".into() }).sub(
            format!(
                "Every club's place after each round. {} is highlighted ({} now, best {}); the leaders are in the accent colour. Hover a line for its club.",
                ctx.club(focus),
                ordinal(pos_now),
                ordinal(best as usize)
            ),
        );

    // Points gap.
    let pts_of = |t: &[crate::career::TableRow], club: Id| t.iter().find(|x| x.club_id == club).map(|x| f32::from(x.points)).unwrap_or(0.0);
    let at = |t: &[crate::career::TableRow], place: u8| t.get(usize::from(place.max(1)) - 1).map(|x| f32::from(x.points)).unwrap_or(0.0);
    let mut lines = Vec::new();
    let top_label = if focus == leader_now { "Lead over second" } else { "Gap to the top" };
    lines.push(series(
        top_label,
        "accent",
        tables
            .iter()
            .map(|(r, t)| {
                let me = pts_of(t, focus);
                let other = if t.first().map(|x| x.club_id) == Some(focus) { at(t, 2) } else { at(t, 1) };
                (f32::from(*r), me - other)
            })
            .collect(),
    ));
    let target = if c.tier == Some(1) {
        None
    } else if c.auto_promotion > 0 {
        Some((c.auto_promotion, "Gap to automatic promotion"))
    } else {
        None
    };
    if let Some((place, label)) = target.filter(|(p, _)| *p > 1) {
        lines.push(series(label, "good", tables.iter().map(|(r, t)| (f32::from(*r), pts_of(t, focus) - at(t, place))).collect()));
    }
    if let Some((_, last_in)) = c.playoff_places {
        lines.push(series("Gap to the play-offs", "info", tables.iter().map(|(r, t)| (f32::from(*r), pts_of(t, focus) - at(t, last_in))).collect()));
    }
    if c.relegation > 0 && n > c.relegation {
        let first_down = n - c.relegation + 1;
        lines.push(series("Clear of relegation", "bad", tables.iter().map(|(r, t)| (f32::from(*r), pts_of(t, focus) - at(t, first_down))).collect()));
    }
    let now_t = &tables.last().expect("rounds").1;
    let gap_top = pts_of(now_t, focus) - if final_order.first() == Some(&focus) { at(now_t, 2) } else { at(now_t, 1) };
    let gap = panel(
        "gap",
        "Points gap",
        "xl",
        Chart::Line {
            x_label: "Round".into(),
            y_label: "Points".into(),
            series: lines,
            marks: Vec::new(),
            y_min: None,
            y_max: None,
            x_ticks: played_rounds.iter().filter(|r| **r == 1 || *r % 5 == 0).map(|r| (f32::from(*r), r.to_string())).collect(),
            zero: true,
        },
    )
    .sub(format!(
        "{}'s points minus the club at each line after every round: above zero is ahead of it. {}",
        ctx.club(focus),
        if final_order.first() == Some(&focus) {
            format!("Top by {} point{}.", gap_top, if gap_top == 1.0 { "" } else { "s" })
        } else {
            format!("{} point{} behind the leaders.", -gap_top, if gap_top == -1.0 { "" } else { "s" })
        }
    ));
    vec![positions, gap]
}

fn ordinal(n: usize) -> String {
    let s = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{s}")
}
