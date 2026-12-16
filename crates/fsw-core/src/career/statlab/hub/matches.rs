//! Match analysis: xG timeline, shot map, pass network, heat maps, momentum,
//! pressing and danger zones, set pieces, key-moment replays and the player
//! of the match explained.

use super::*;
use crate::career::statlab::detail::{DClips, DPlayer, DShot};
use crate::career::statlab::Venue;
use crate::matchsim::analysis::{ActionKind, Phase, GRID_X, GRID_Y};

pub fn phase_word(p: Phase) -> &'static str {
    match p {
        Phase::OpenPlay => "Open play",
        Phase::Counter => "Counter-attack",
        Phase::Pressing => "Pressing",
        Phase::Cross => "Cross",
        Phase::SetPiece => "Set piece",
        Phase::Penalty => "Penalty",
    }
}

pub fn match_label(ctx: &Ctx, m: &BookMatch) -> String {
    let v = match m.venue {
        Venue::Home => "H",
        Venue::Away => "A",
        Venue::Neutral => "N",
    };
    format!("{} ({v}) {}-{}", ctx.club(m.opponent_id), m.gf, m.ga)
}

fn match_control(ctx: &Ctx, picked: &BookMatch) -> Control {
    let opts = ctx
        .detailed()
        .iter()
        .rev()
        .map(|(m, _)| Opt { value: format!("{}:{}", m.season, m.fixture_id), label: match_label(ctx, m), detail: Some(m.date.to_string()) })
        .collect();
    select("match", "Match", opts, format!("{}:{}", picked.season, picked.fixture_id))
}

fn pick<'a>(ctx: &Ctx<'a>) -> Option<(&'a BookMatch, &'a MatchDetail)> {
    let all = ctx.detailed();
    let want = ctx.arg("match");
    want.and_then(|w| all.iter().find(|(m, _)| format!("{}:{}", m.season, m.fixture_id) == w).copied()).or_else(|| all.last().copied())
}

fn short(ctx: &Ctx, id: Id) -> String {
    ctx.world.player(id).map(|p| p.person.last_name.clone()).unwrap_or_else(|| ctx.name(id))
}

fn outcome(s: &DShot) -> &'static str {
    if s.goal {
        "goal"
    } else if s.on_target {
        "saved"
    } else {
        "missed"
    }
}

/// The clip that shows a shot, if one was cut.
fn clip_of(d: &MatchDetail, shot: usize) -> Option<usize> {
    d.clips.as_ref()?.clips.iter().position(|c| c.shot == Some(shot))
}

pub fn shot_dots(ctx: &Ctx, d: &MatchDetail, us: bool) -> Vec<ShotDot> {
    d.shots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.us == us)
        .map(|(i, s)| ShotDot {
            x: s.x,
            y: s.y,
            xg: s.xg,
            outcome: outcome(s).into(),
            us,
            label: format!("{}' {} — {:.2} xG, {}{}", s.minute, short(ctx, s.player), s.xg, phase_word(s.phase), if s.header { ", header" } else { "" }),
            clip: clip_of(d, i),
        })
        .collect()
}

pub fn view(ctx: &Ctx, tab: &str) -> (Vec<Control>, Vec<Panel>) {
    let Some((m, d)) = pick(ctx) else {
        return (
            Vec::new(),
            vec![empty(
                "none",
                "No match analysed yet",
                "xl",
                "Analysis starts with the next match the club plays: shots, momentum, networks, heat maps and clips of the key moments are kept for every match from now on.",
            )],
        );
    };
    let controls = vec![match_control(ctx, m)];
    let panels = match tab {
        "shots" => shots(ctx, m, d),
        "passing" => passing(ctx, d),
        "heat" => heat(ctx, d),
        "pressing" => pressing(ctx, d),
        "set_pieces" => set_pieces(ctx, d),
        "replays" => replays(ctx, m, d),
        _ => overview(ctx, m, d),
    };
    let mut controls = controls;
    if tab == "heat" {
        let opts = d
            .players
            .iter()
            .filter(|p| p.us)
            .map(|p| Opt { value: p.id.to_string(), label: ctx.name(p.id), detail: Some(format!("{} min", p.minutes)) })
            .collect::<Vec<_>>();
        let first = opts.first().map(|o| o.value.clone()).unwrap_or_default();
        controls.push(select("player", "Player", opts, ctx.arg("player").unwrap_or(first)));
    }
    (controls, panels)
}

/// Cumulative xG per minute for both sides, with the goals marked.
pub fn xg_timeline(ctx: &Ctx, m: &BookMatch, d: &MatchDetail) -> Panel {
    let len = f32::from(m.length());
    let mut out = Vec::new();
    for us in [true, false] {
        let mut pts = vec![(0.0, 0.0)];
        let mut total = 0.0;
        for s in d.shots.iter().filter(|s| s.us == us) {
            pts.push((f32::from(s.minute), r2(total)));
            total += s.xg;
            pts.push((f32::from(s.minute), r2(total)));
        }
        pts.push((len, r2(total)));
        let mut se = series(if us { "Us" } else { "Them" }, if us { "us" } else { "them" }, pts);
        se.area = us;
        out.push(se);
    }
    let marks = d
        .shots
        .iter()
        .filter(|s| s.goal)
        .map(|s| {
            let y: f32 = d.shots.iter().filter(|x| x.us == s.us && x.minute <= s.minute).map(|x| x.xg).sum();
            Mark {
                x: f32::from(s.minute),
                y: Some(r2(y)),
                label: format!("{}' {}", s.minute, short(ctx, s.player)),
                kind: if s.us { "goal_us" } else { "goal_them" }.into(),
                hidden: false,
            }
        })
        .collect();
    // `+ 0.0` keeps an empty sum from printing as -0.00.
    let ht = |minute: f32, us: bool| -> f32 { d.shots.iter().filter(|s| s.us == us && f32::from(s.minute) <= minute).map(|s| s.xg).sum::<f32>() + 0.0 };
    panel(
        "xg",
        "xG timeline",
        "l",
        Chart::Line {
            x_label: "Minute".into(),
            y_label: "Expected goals".into(),
            series: out,
            marks,
            y_min: Some(0.0),
            y_max: None,
            x_ticks: vec![(45.0, "HT".into()), (len, "FT".into())],
            zero: false,
        },
    )
    .sub(format!("Half-time {:.2} – {:.2}, full time {:.2} – {:.2}", ht(45.0, true), ht(45.0, false), m.xg_for, m.xg_against))
    .help("1. xG timeline")
}

/// Pressure minute by minute: our share of final-third time minus theirs,
/// smoothed, with talks, substitutions and goals marked.
pub fn momentum(ctx: &Ctx, m: &BookMatch, d: &MatchDetail) -> Panel {
    let n = d.minutes.len();
    let mut pts = Vec::new();
    for i in 0..n {
        let lo = i.saturating_sub(2);
        let hi = (i + 3).min(n);
        let (mut a, mut b, mut ba, mut bb) = (0.0, 0.0, 0.0, 0.0);
        for x in &d.minutes[lo..hi] {
            a += x[2];
            b += x[3];
            ba += x[0];
            bb += x[1];
        }
        let total = a + b + 0.3 * (ba + bb);
        let v = if total > 0.0 { ((a + 0.15 * ba) - (b + 0.15 * bb)) / total * 100.0 } else { 0.0 };
        pts.push((i as f32 + 0.5, r1(v.clamp(-100.0, 100.0))));
    }
    let mut se = series("Momentum", "us", pts);
    se.area = true;
    let mut marks: Vec<Mark> = Vec::new();
    for g in &m.goals {
        marks.push(Mark {
            x: f32::from(g.minute),
            y: None,
            label: format!("{}' goal ({})", g.minute, short(ctx, g.scorer)),
            kind: if g.ours { "goal_us" } else { "goal_them" }.into(),
            hidden: false,
        });
    }
    for t in &d.talks {
        let who = t.player.map(|p| format!(" to {}", short(ctx, p))).unwrap_or_default();
        let what = if t.team_talk { "Team talk" } else { "Shout" };
        marks.push(Mark {
            x: f32::from(t.minute),
            y: None,
            label: format!("{}' {what}: {}{who}", t.minute, t.tone.replace('_', " ")),
            kind: "talk".into(),
            hidden: false,
        });
    }
    for p in m.players.iter().filter(|p| p.part == crate::career::statlab::Part::Sub && p.on > 0) {
        marks.push(Mark { x: f32::from(p.on), y: None, label: format!("{}' on: {}", p.on, short(ctx, p.id)), kind: "sub".into(), hidden: false });
    }
    for x in d.pds.iter().filter(|x| x.us && x.on) {
        let def = crate::pds::def(x.kind);
        marks.push(Mark {
            x: f32::from(x.minute),
            y: None,
            label: format!("{}' {}: {}", x.minute, short(ctx, x.player), def.name),
            kind: if def.good { "good" } else { "bad" }.into(),
            hidden: false,
        });
    }
    let mut p = panel(
        "momentum",
        "Momentum",
        "xl",
        Chart::Line {
            x_label: "Minute".into(),
            y_label: "Who was on top".into(),
            series: vec![se],
            marks,
            y_min: Some(-100.0),
            y_max: Some(100.0),
            x_ticks: vec![(45.0, "HT".into()), (f32::from(m.length()), "FT".into())],
            zero: true,
        },
    )
    .sub("Above the line we were pressing them back; below, they were. Talks, shouts, substitutions and in-match states are marked.")
    .help("5. Momentum graph");
    if d.talks.is_empty() {
        p = p.note("No shouts or talks in this match. Play a match live to see what your touchline words did.");
    } else {
        // What came right after each talk.
        let mut lines = Vec::new();
        for t in &d.talks {
            let at = usize::from(t.minute);
            let before: f32 = d.minutes.iter().skip(at.saturating_sub(5)).take(5.min(at)).map(|x| x[2] - x[3]).sum();
            let after: f32 = d.minutes.iter().skip(at + 1).take(5).map(|x| x[2] - x[3]).sum();
            let word = if after - before > 15.0 {
                "we pushed up afterwards"
            } else if before - after > 15.0 {
                "we dropped off afterwards"
            } else {
                "little changed"
            };
            lines.push(format!("{}' {}: {word}.", t.minute, t.tone.replace('_', " ")));
        }
        p = p.note(lines.join(" "));
    }
    p
}

pub fn team_rows(d: &MatchDetail) -> Vec<Row> {
    let [a, b] = &d.teams;
    let pct = |c: u16, t: u16| if t > 0 { format!("{:.0}%", f32::from(c) / f32::from(t) * 100.0) } else { "—".into() };
    let ppda = |v: Option<f32>| v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "—".into());
    vec![
        row(vec!["Possession".into(), format!("{:.0}%", a.possession), format!("{:.0}%", b.possession)]),
        row(vec!["Expected goals".into(), format!("{:.2}", a.xg), format!("{:.2}", b.xg)]),
        row(vec!["Shots (on target)".into(), format!("{} ({})", a.shots, a.on_target), format!("{} ({})", b.shots, b.on_target)]),
        row(vec![
            "Passes (completed)".into(),
            format!("{} ({})", a.passes, pct(a.passes_completed, a.passes)),
            format!("{} ({})", b.passes, pct(b.passes_completed, b.passes)),
        ]),
        row(vec!["Field tilt".into(), format!("{:.0}%", a.field_tilt), format!("{:.0}%", b.field_tilt)]),
        row(vec!["PPDA (lower = harder press)".into(), ppda(d.ppda(true)), ppda(d.ppda(false))]),
        row(vec!["High turnovers".into(), a.high_turnovers.to_string(), b.high_turnovers.to_string()]),
        row(vec!["Counter-press wins".into(), a.counter_press_wins.to_string(), b.counter_press_wins.to_string()]),
        row(vec!["Crosses / cut-backs".into(), format!("{} / {}", a.crosses, a.cutbacks), format!("{} / {}", b.crosses, b.cutbacks)]),
        row(vec!["Through balls / switches".into(), format!("{} / {}", a.through_balls, a.switches), format!("{} / {}", b.through_balls, b.switches)]),
        row(vec!["Tackles / fouls".into(), format!("{} / {}", a.tackles, a.fouls), format!("{} / {}", b.tackles, b.fouls)]),
        row(vec!["Corners / offsides".into(), format!("{} / {}", a.corners, a.offsides), format!("{} / {}", b.corners, b.offsides)]),
    ]
}

/// The best player on the day, and why.
pub fn potm(ctx: &Ctx, m: &BookMatch, d: &MatchDetail) -> Panel {
    let Some(best) = d.players.iter().filter(|p| p.minutes >= 20).max_by(|a, b| a.rating.total_cmp(&b.rating)) else {
        return empty("potm", "Player of the match", "m", "No ratings for this match.");
    };
    let team: Vec<&DPlayer> = d.players.iter().filter(|p| p.us == best.us && p.minutes >= 20 && p.pos != "GK").collect();
    let avg = |f: &dyn Fn(&DPlayer) -> f32| if team.is_empty() { 0.0 } else { team.iter().map(|p| f(p)).sum::<f32>() / team.len() as f32 };
    let mut lines = vec![line(
        format!(
            "{} ({}) rated {:.1}{}.",
            ctx.name(best.id),
            if best.us { ctx.world.club(m.club_id).map(|c| c.short_name.clone()).unwrap_or_default() } else { ctx.club(m.opponent_id) },
            best.rating,
            if best.us { "" } else { ", for the opponents" }
        ),
        "strong",
    )];
    if best.goals > 0 || best.assists > 0 {
        lines.push(line(format!("Direct hand in goals: {} scored, {} set up.", best.goals, best.assists), "good"));
    }
    if best.xg >= 0.3 {
        lines.push(line(format!("Got into scoring positions: {} shots worth {:.2} xG.", best.shots, best.xg), ""));
    }
    if best.passes >= 15 {
        let pc = f32::from(best.passes_completed) / f32::from(best.passes.max(1)) * 100.0;
        let team_pc = avg(&|p| f32::from(p.passes_completed) / f32::from(p.passes.max(1)) * 100.0);
        lines.push(line(format!("Kept the ball moving: {} of {} passes ({pc:.0}%, team {team_pc:.0}%).", best.passes_completed, best.passes), ""));
    }
    let def = best.tackles + best.interceptions;
    if def >= 3 {
        lines.push(line(format!("Won it back {def} times ({} tackles, {} interceptions).", best.tackles, best.interceptions), ""));
    }
    let dist = avg(&|p| p.distance);
    if best.distance > dist * 1.08 && best.distance > 0.0 {
        lines.push(line(format!("Covered {:.1} km, more than the team's {:.1} km average.", best.distance / 1000.0, dist / 1000.0), ""));
    }
    let touches = avg(&|p| f32::from(p.touches));
    if f32::from(best.touches) > touches * 1.25 {
        lines.push(line(format!("Always available: {} touches against a team average of {touches:.0}.", best.touches), ""));
    }
    for x in d.pds.iter().filter(|x| x.player == best.id && x.on) {
        let def = crate::pds::def(x.kind);
        lines.push(line(
            format!("Played with {} from minute {} ({}).", def.name, x.minute, if def.good { "a lift" } else { "a drop" }),
            if def.good { "good" } else { "bad" },
        ));
    }
    if let Some(st) = ctx.career.pds.players.get(&best.id) {
        for s in st.iter().filter(|s| s.known && s.from <= m.date) {
            let def = crate::pds::def(s.kind);
            lines.push(line(format!("Carried {} into the match: {}.", def.name, s.cause), if def.good { "good" } else { "bad" }));
        }
    }
    panel("potm", "Player of the match explained", "m", Chart::Text { lines }).help("10. Player of the match explained")
}

fn overview(ctx: &Ctx, m: &BookMatch, d: &MatchDetail) -> Vec<Panel> {
    let pen = m.penalties.map(|(a, b)| format!(" ({a}-{b} pens)")).unwrap_or_default();
    let ppda = d.ppda(true).map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
    let tiles = vec![
        tile(
            "Result",
            format!("{}-{}{pen}", m.gf, m.ga),
            format!("v {}", ctx.club(m.opponent_id)),
            match m.outcome() {
                1 => "good",
                -1 => "bad",
                _ => "",
            },
        ),
        tile(
            "Expected goals",
            format!("{:.2} – {:.2}", m.xg_for, m.xg_against),
            if m.xg_for > m.xg_against { "we made the better chances" } else { "they made the better chances" },
            "",
        ),
        tile("Shots", format!("{} – {}", d.teams[0].shots, d.teams[1].shots), format!("on target {} – {}", d.teams[0].on_target, d.teams[1].on_target), ""),
        tile("Possession", format!("{:.0}%", d.teams[0].possession), format!("field tilt {:.0}%", d.teams[0].field_tilt), ""),
        tile("PPDA", ppda, "passes allowed per defensive action", ""),
        tile("Tactic", d.tactic.clone(), d.rest_days.map(|r| format!("{r} days' rest")).unwrap_or_default(), ""),
    ];
    vec![
        panel("tiles", format!("{} — {}", match_label(ctx, m), m.date), "xl", Chart::Tiles { tiles }),
        xg_timeline(ctx, m, d),
        potm(ctx, m, d),
        momentum(ctx, m, d),
        panel("stats", "Team numbers", "l", Chart::Table { columns: vec!["".into(), "Us".into(), "Them".into()], rows: team_rows(d) }),
        player_table(ctx, d),
    ]
}

fn player_table(ctx: &Ctx, d: &MatchDetail) -> Panel {
    let mut ps: Vec<&DPlayer> = d.players.iter().filter(|p| p.us).collect();
    ps.sort_by(|a, b| b.rating.total_cmp(&a.rating));
    let rows = ps
        .iter()
        .map(|p| Row {
            cells: vec![
                ctx.name(p.id),
                p.pos.clone(),
                p.minutes.to_string(),
                format!("{:.1}", p.rating),
                format!("{}/{}", p.goals, p.assists),
                format!("{} ({:.2})", p.shots, p.xg),
                format!("{}/{}", p.passes_completed, p.passes),
                format!("{}", p.tackles + p.interceptions),
                format!("{:.1}", p.distance / 1000.0),
                p.sprints.to_string(),
            ],
            tone: String::new(),
            player: Some(p.id),
        })
        .collect();
    panel(
        "players",
        "Our players",
        "l",
        Chart::Table {
            columns: vec!["Player", "Pos", "Min", "Rating", "G/A", "Shots (xG)", "Passes", "Won back", "Km", "Sprints"].into_iter().map(String::from).collect(),
            rows,
        },
    )
}

fn shots(ctx: &Ctx, m: &BookMatch, d: &MatchDetail) -> Vec<Panel> {
    let legend = vec![("goal".into(), "Goal".into()), ("saved".into(), "On target".into()), ("missed".into(), "Off target".into())];
    let mk = |us: bool| {
        let dots = shot_dots(ctx, d, us);
        let xg: f32 = d.shots.iter().filter(|s| s.us == us).map(|s| s.xg).sum();
        panel(
            if us { "shots_us" } else { "shots_them" },
            if us { "Our shots" } else { "Their shots" },
            "l",
            Chart::Pitch { layers: vec![Layer::Shots { shots: dots }], legend: legend.clone() },
        )
        .sub(format!(
            "{} shots, {:.2} xG. Bigger circles were better chances; click one with a film icon to watch it.",
            d.shots.iter().filter(|s| s.us == us).count(),
            xg
        ))
        .help("2. Shot map")
    };
    let rows = d
        .shots
        .iter()
        .enumerate()
        .map(|(i, s)| Row {
            cells: vec![
                format!("{}'", s.minute),
                if s.us { "Us".into() } else { ctx.club(m.opponent_id) },
                ctx.name(s.player),
                format!("{:.2}", s.xg),
                match outcome(s) {
                    "goal" => "Goal".into(),
                    "saved" => "Saved".into(),
                    _ => "Missed".into(),
                },
                phase_word(s.phase).into(),
                if clip_of(d, i).is_some() { "▶".into() } else { String::new() },
            ],
            tone: if s.goal {
                if s.us {
                    "good".into()
                } else {
                    "bad".into()
                }
            } else {
                String::new()
            },
            player: Some(s.player),
        })
        .collect();
    vec![
        mk(true),
        mk(false),
        panel(
            "shot_list",
            "Every shot",
            "xl",
            Chart::Table { columns: vec!["Min", "Side", "Player", "xG", "Outcome", "How", "Clip"].into_iter().map(String::from).collect(), rows },
        ),
    ]
}

pub fn network(ctx: &Ctx, d: &MatchDetail, us: bool) -> Option<Layer> {
    let net = if us { &d.network } else { &d.opp_network };
    let ps: Vec<&DPlayer> = d.players.iter().filter(|p| p.us == us && p.minutes >= 30 && p.avg_in != (0.0, 0.0)).collect();
    if ps.is_empty() {
        return None;
    }
    let max_pass = ps.iter().map(|p| p.passes).max().unwrap_or(1).max(1) as f32;
    let nodes: Vec<Node> =
        ps.iter().map(|p| Node { id: p.id, label: short(ctx, p.id), x: p.avg_in.0, y: p.avg_in.1, size: f32::from(p.passes) / max_pass }).collect();
    let ids: Vec<Id> = nodes.iter().map(|n| n.id).collect();
    let mut pairs: BTreeMap<(Id, Id), u16> = BTreeMap::new();
    for (a, b, n) in net {
        if ids.contains(a) && ids.contains(b) {
            let k = if a < b { (*a, *b) } else { (*b, *a) };
            *pairs.entry(k).or_default() += n;
        }
    }
    let max = pairs.values().copied().max().unwrap_or(1).max(1) as f32;
    let edges = pairs.into_iter().filter(|(_, n)| *n >= 3).map(|((a, b), n)| (a, b, f32::from(n) / max)).collect();
    Some(Layer::Network { nodes, edges, colour: if us { String::new() } else { "them".into() } })
}

fn passing(ctx: &Ctx, d: &MatchDetail) -> Vec<Panel> {
    let mut out = Vec::new();
    for us in [true, false] {
        let key = if us { "network_us" } else { "network_them" };
        let title = if us { "Our pass network" } else { "Their pass network" };
        match network(ctx, d, us) {
            Some(l) => out.push(
                panel(key, title, "l", Chart::Pitch { layers: vec![l], legend: Vec::new() })
                    .sub("Each player at his average position with the ball; circles grow with passes made, lines with passes between the two.")
                    .help("3. Pass network")
                    .needs(&ctx.an, STANDARD),
            ),
            None => out.push(empty(key, title, "l", "No passing data for this match.")),
        }
    }
    let mut combos: Vec<(Id, Id, u16)> = d.network.clone();
    combos.sort_by(|a, b| b.2.cmp(&a.2));
    let rows = combos.iter().take(12).map(|(a, b, n)| row(vec![ctx.name(*a), ctx.name(*b), n.to_string()])).collect();
    out.push(panel("combos", "Most common passes", "l", Chart::Table { columns: vec!["From".into(), "To".into(), "Passes".into()], rows }));
    let [a, b] = &d.teams;
    out.push(panel(
        "directions",
        "Pass direction",
        "l",
        Chart::Bars {
            categories: vec!["Forward".into(), "Sideways".into(), "Backward".into()],
            series: vec![
                BarSeries { name: "Us".into(), colour: "us".into(), values: a.directions.iter().map(|x| f32::from(*x)).collect() },
                BarSeries { name: "Them".into(), colour: "them".into(), values: b.directions.iter().map(|x| f32::from(*x)).collect() },
            ],
            stacked: false,
            horizontal: false,
            unit: "passes".into(),
        },
    ));
    out
}

pub fn norm(v: &[u16]) -> Vec<f32> {
    let max = v.iter().copied().max().unwrap_or(0).max(1) as f32;
    v.iter().map(|x| r2(f32::from(*x) / max)).collect()
}

fn heat(ctx: &Ctx, d: &MatchDetail) -> Vec<Panel> {
    let Some(h) = d.heat.as_ref() else {
        return vec![empty("heat", "Heat maps", "xl", "Heat maps are kept for the latest matches only. Pick a more recent match.")];
    };
    let mk = |key: &str, title: &str, v: &[u16], colour: &str| {
        panel(
            key,
            title,
            "l",
            Chart::Pitch { layers: vec![Layer::Heat { cols: GRID_X, rows: GRID_Y, values: norm(v), colour: colour.into() }], legend: Vec::new() },
        )
        .help("4. Heat maps")
        .needs(&ctx.an, STANDARD)
    };
    let mut out = vec![mk("team_in", "Team with the ball", &h.team_in[0], "us"), mk("team_out", "Team without the ball", &h.team_out[0], "us")];
    let pid = ctx.arg_id("player").or_else(|| h.players.first().map(|p| p.0));
    if let Some((id, hin, hout)) = pid.and_then(|id| h.players.iter().find(|p| p.0 == id)) {
        let name = ctx.name(*id);
        out.push(mk("player_in", &format!("{name} with the ball"), hin, "accent"));
        out.push(mk("player_out", &format!("{name} without the ball"), hout, "accent"));
    }
    out.push(mk("opp_in", "Opponent with the ball", &h.team_in[1], "them"));
    out.push(mk("opp_out", "Opponent without the ball", &h.team_out[1], "them"));
    out
}

/// Shot danger by zone: 6 along the attacking half, 3 across.
pub fn danger_layer(shots: &[&DShot], colour: &str) -> Layer {
    let (cols, rows) = (6usize, 3usize);
    let mut xg = vec![0.0f32; cols * rows];
    let mut n = vec![0u16; cols * rows];
    for s in shots {
        let cx = (((s.x - 0.5).max(0.0) / 0.5 * cols as f32) as usize).min(cols - 1);
        let cy = ((s.y.clamp(0.0, 0.999) * rows as f32) as usize).min(rows - 1);
        xg[cy * cols + cx] += s.xg;
        n[cy * cols + cx] += 1;
    }
    let max = xg.iter().copied().fold(0.0f32, f32::max).max(0.01);
    let labels = xg.iter().zip(&n).map(|(x, c)| if *c > 0 { format!("{c} / {x:.1}") } else { String::new() }).collect();
    Layer::Zones { cols, rows, values: xg.iter().map(|x| r2(x / max)).collect(), labels, colour: colour.into() }
}

fn pressing(ctx: &Ctx, d: &MatchDetail) -> Vec<Panel> {
    let kind = |k: ActionKind| match k {
        ActionKind::Tackle => "tackle",
        ActionKind::Interception => "interception",
        ActionKind::Foul => "foul",
        ActionKind::Clearance => "clearance",
        ActionKind::Recovery => "recovery",
    };
    let dots: Vec<Dot> = d
        .actions
        .iter()
        .filter(|a| a.us)
        .map(|a| Dot { x: a.x, y: a.y, kind: kind(a.kind).into(), label: format!("{}' {}", a.minute, short(ctx, a.player)) })
        .collect();
    let high = d.actions.iter().filter(|a| a.us && a.x >= 0.6 && a.kind != ActionKind::Foul).count();
    let tiles = vec![
        tile(
            "PPDA",
            d.ppda(true).map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into()),
            format!("theirs {}", d.ppda(false).map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into())),
            "",
        ),
        tile("High turnovers", d.teams[0].high_turnovers.to_string(), format!("theirs {}", d.teams[1].high_turnovers), ""),
        tile("Counter-press wins", d.teams[0].counter_press_wins.to_string(), format!("theirs {}", d.teams[1].counter_press_wins), ""),
        tile("Won in their third", high.to_string(), "tackles and interceptions", ""),
    ];
    let against: Vec<&DShot> = d.shots.iter().filter(|s| !s.us).collect();
    let for_: Vec<&DShot> = d.shots.iter().filter(|s| s.us).collect();
    vec![
        panel("press_tiles", "Pressing", "xl", Chart::Tiles { tiles }).help("6. Pressing map and PPDA").needs(&ctx.an, ADVANCED),
        panel(
            "press_map",
            "Where we won the ball",
            "l",
            Chart::Pitch {
                layers: vec![Layer::Dots { dots }],
                legend: vec![
                    ("tackle".into(), "Tackle".into()),
                    ("interception".into(), "Interception".into()),
                    ("clearance".into(), "Clearance".into()),
                    ("recovery".into(), "Recovery".into()),
                    ("foul".into(), "Foul".into()),
                ],
            },
        )
        .sub("Our defensive actions, attacking left to right.")
        .help("6. Pressing map")
        .needs(&ctx.an, STANDARD),
        panel("danger_them", "Danger zones: where they shot from", "l", Chart::Pitch { layers: vec![danger_layer(&against, "them")], legend: Vec::new() })
            .sub("Shots and xG by zone, in their attacking direction. The darker the zone, the more danger came from it.")
            .help("7. Danger zones")
            .needs(&ctx.an, ADVANCED),
        panel("danger_us", "Danger zones: where we shot from", "l", Chart::Pitch { layers: vec![danger_layer(&for_, "us")], legend: Vec::new() })
            .help("7. Danger zones")
            .needs(&ctx.an, ADVANCED),
    ]
}

fn sp_name(kind: &str) -> &'static str {
    match kind {
        "corner" => "Corners",
        "free_kick" => "Free kicks",
        _ => "Throw-ins",
    }
}

pub fn set_piece_rows(list: &[(bool, &str, Option<&str>, bool, bool, f32)], us: bool) -> Vec<Row> {
    let mut agg: BTreeMap<String, (u32, u32, u32, f32)> = BTreeMap::new();
    for (u, kind, routine, shot, goal, xg) in list.iter().filter(|x| x.0 == us) {
        let _ = u;
        let name = routine.map(str::to_string).unwrap_or_else(|| format!("{} (no routine)", sp_name(kind)));
        let e = agg.entry(name).or_default();
        e.0 += 1;
        e.1 += u32::from(*shot);
        e.2 += u32::from(*goal);
        e.3 += xg;
    }
    let mut rows: Vec<(String, (u32, u32, u32, f32))> = agg.into_iter().collect();
    rows.sort_by(|a, b| b.1 .3.total_cmp(&a.1 .3));
    rows.into_iter()
        .map(|(n, (u, s, g, x))| Row {
            cells: vec![n, u.to_string(), s.to_string(), g.to_string(), format!("{x:.2}"), format!("{:.2}", x / u.max(1) as f32)],
            tone: if g > 0 { "good".into() } else { String::new() },
            player: None,
        })
        .collect()
}

fn set_pieces(ctx: &Ctx, d: &MatchDetail) -> Vec<Panel> {
    let cols: Vec<String> = vec!["Routine", "Taken", "Shots", "Goals", "xG", "xG each"].into_iter().map(String::from).collect();
    let this: Vec<_> = d.set_pieces.iter().map(|s| (s.us, s.kind.as_str(), s.routine.as_deref(), s.shot, s.goal, s.xg)).collect();
    let season: Vec<_> = ctx
        .detailed()
        .into_iter()
        .filter(|(m, _)| m.season == ctx.career.season.year)
        .flat_map(|(_, d)| d.set_pieces.iter())
        .map(|s| (s.us, s.kind.as_str(), s.routine.as_deref(), s.shot, s.goal, s.xg))
        .collect();
    let goals_by = |us: bool| {
        let mut v = [0.0f32; 3];
        for s in d.set_pieces.iter().filter(|s| s.us == us) {
            let i = match s.kind.as_str() {
                "corner" => 0,
                "free_kick" => 1,
                _ => 2,
            };
            v[i] += s.xg;
        }
        v.iter().map(|x| r2(*x)).collect::<Vec<_>>()
    };
    vec![
        panel("sp_match", "This match", "l", Chart::Table { columns: cols.clone(), rows: set_piece_rows(&this, true) }).help("8. Set-piece breakdown"),
        panel(
            "sp_xg",
            "Set-piece xG by type",
            "l",
            Chart::Bars {
                categories: vec!["Corners".into(), "Free kicks".into(), "Throw-ins".into()],
                series: vec![
                    BarSeries { name: "Us".into(), colour: "us".into(), values: goals_by(true) },
                    BarSeries { name: "Them".into(), colour: "them".into(), values: goals_by(false) },
                ],
                stacked: false,
                horizontal: false,
                unit: "xG".into(),
            },
        ),
        panel("sp_season", "Our routines this season", "xl", Chart::Table { columns: cols.clone(), rows: set_piece_rows(&season, true) })
            .help("8. Set-piece breakdown"),
        panel("sp_against", "What we conceded from set pieces this season", "xl", Chart::Table { columns: cols, rows: set_piece_rows(&season, false) }),
    ]
}

pub fn clips_chart(ctx: &Ctx, d: &MatchDetail, c: &DClips) -> Chart {
    let clips = c
        .clips
        .iter()
        .map(|x| ClipView {
            label: x.label.clone(),
            minute: x.minute,
            us: x.us,
            frames: x.frames.clone(),
            key_frame: x.key_frame,
            detail: x
                .shot
                .and_then(|i| d.shots.get(i))
                .map(|s| format!("{} — {:.2} xG, {}", ctx.name(s.player), s.xg, phase_word(s.phase)))
                .unwrap_or_default(),
        })
        .collect();
    Chart::Clips {
        fps: c.fps,
        frame_len: c.frame_len,
        pitch_length: c.pitch_length,
        pitch_width: c.pitch_width,
        home_colour: c.home_colour.clone(),
        away_colour: c.away_colour.clone(),
        clips,
    }
}

fn replays(ctx: &Ctx, m: &BookMatch, d: &MatchDetail) -> Vec<Panel> {
    match d.clips.as_ref().filter(|c| !c.clips.is_empty()) {
        Some(c) => vec![panel("clips", format!("Key moments: {}", match_label(ctx, m)), "xl", clips_chart(ctx, d, c))
            .sub("The goals and the biggest chances, in 2D. Pick a moment on the right; click a shot on the shot map to jump here.")
            .help("9. Key-moment replays")],
        None => vec![empty(
            "clips",
            "Key moments",
            "xl",
            "Clips are kept for the latest six matches. Pick a more recent match, or play the next one: every match is filmed now.",
        )],
    }
}
