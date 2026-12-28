//! Opposition: the analyst's report, tendencies, head-to-head and the
//! rival manager.

use super::team::{league_numbers, Rec, REC_COLS};
use super::*;
use crate::career::calendar::FixtureKind;

fn opp_pick(ctx: &Ctx) -> Option<Id> {
    let club = ctx.career.club_id;
    ctx.arg_id("opponent").or_else(|| ctx.career.next_fixture().map(|f| if f.home == club { f.away } else { f.home }))
}

fn opp_control(ctx: &Ctx, picked: Id) -> Control {
    let club = ctx.career.club_id;
    let next: Vec<Id> = ctx
        .career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_none() && (f.home == club || f.away == club))
        .map(|f| if f.home == club { f.away } else { f.home })
        .take(5)
        .collect();
    let mut ids: Vec<Id> = next.clone();
    if let Some(comp) = ctx.world.club(club).map(|c| c.competition_id) {
        for c in ctx.career.season.leagues.get(&comp).cloned().unwrap_or_default() {
            if c != club && !ids.contains(&c) {
                ids.push(c);
            }
        }
    }
    for m in ours(ctx.career) {
        if !ids.contains(&m.opponent_id) {
            ids.push(m.opponent_id);
        }
    }
    if !ids.contains(&picked) {
        ids.insert(0, picked);
    }
    let opts = ids
        .iter()
        .map(|id| Opt {
            value: id.to_string(),
            label: ctx.club(*id),
            detail: Some(if next.first() == Some(id) {
                "next match".into()
            } else if next.contains(id) {
                "coming up".into()
            } else {
                String::new()
            }),
        })
        .collect();
    select("opponent", "Opponent", opts, picked.to_string())
}

pub fn view(ctx: &Ctx, tab: &str) -> (Vec<Control>, Vec<Panel>) {
    let Some(opp) = opp_pick(ctx) else {
        return (Vec::new(), vec![empty("none", "No opponent", "xl", "There is no next opponent. Pick one above.")]);
    };
    let controls = vec![opp_control(ctx, opp)];
    let panels = match tab {
        "tendencies" => tendencies(ctx, opp),
        "h2h" => h2h(ctx, opp),
        "manager" => manager(ctx, opp),
        _ => report(ctx, opp),
    };
    (controls, panels)
}

fn report(ctx: &Ctx, opp: Id) -> Vec<Panel> {
    let Some(r) = crate::career::tactics_lab::opposition_report(ctx.world, ctx.career, opp) else {
        return vec![empty("report", "Analyst report", "xl", "No report on this club.")];
    };
    let tiles = vec![
        tile("Shape", r.formation.clone(), r.oop_formation.clone().map(|f| format!("{f} without the ball")).unwrap_or_default(), ""),
        tile("Style", r.style.clone().unwrap_or_else(|| "Balanced".into()), r.mentality.clone(), ""),
        tile("Form", if r.form.is_empty() { "—".into() } else { r.form.clone() }, "newest last", ""),
        tile("Under pressure", r.pressing.clone(), "", ""),
    ];
    let lines = |v: &[String], tone: &str| v.iter().map(|s| line(s.clone(), tone)).collect::<Vec<_>>();
    let danger = r
        .dangerous
        .iter()
        .map(|d| Row { cells: vec![d.name.clone(), format!("{:?}", d.position), d.reason.clone()], tone: String::new(), player: Some(d.id) })
        .collect();
    // Recent changes: signings, manager, form swing.
    let mut changes = Vec::new();
    let since = ctx.career.date.to_days() - 60;
    for n in ctx.career.market.history.iter().filter(|n| n.date.to_days() >= since && (n.to == Some(opp) || n.from == Some(opp))).rev().take(6) {
        changes.push(line(format!("{}: {}", n.date, n.text), ""));
    }
    if let Some(mgr) = ctx.world.staff.iter().find(|s| s.club_id == Some(opp) && s.role == crate::model::StaffRole::Manager) {
        let prev = ctx.career.pds.managers.get(&opp);
        if prev.is_some_and(|p| *p != mgr.id) {
            changes.push(line(format!("New manager: {}.", mgr.person.display_name()), "bad"));
        }
    }
    let last5: Vec<char> = r.form.chars().rev().take(5).collect();
    let wins = last5.iter().filter(|c| **c == 'W').count();
    if last5.len() >= 4 && wins >= 4 {
        changes.push(line("On a strong run: four or more wins in their last five.", "bad"));
    } else if last5.len() >= 4 && wins == 0 {
        changes.push(line("Struggling: no win in their last five.", "good"));
    }
    if changes.is_empty() {
        changes.push(line("Nothing new: same manager and no signings in the last two months.", "muted"));
    }
    // Known & scout-uncovered opponent PDS states (Channel 5 intel).
    let mut opp_pds: Vec<Line> = Vec::new();
    if !ctx.career.pds.off {
        for s in crate::career::pds::context::standing_team(ctx.world, ctx.career, opp) {
            if s.known {
                let d = crate::pds::def(s.kind);
                opp_pds.push(line(
                    format!("Team — {}: {} ({})", d.name, s.cause, d.qualitative_effect()),
                    if d.good { "bad" } else { "good" },
                ));
            }
        }
        let known_players = crate::career::pds::view::club_states(ctx.world, ctx.career, opp);
        for (pid, states) in known_players {
            let pname = ctx.world.player(pid).map(|p| p.person.display_name()).unwrap_or_default();
            for s in states {
                opp_pds.push(line(
                    format!("{pname} — {}: {} ({})", s.name, s.cause, s.effect_qualitative),
                    if s.good { "bad" } else { "good" },
                ));
            }
        }
    }
    let mut panels = vec![
        panel("rep_tiles", format!("{} — analyst report", r.name), "xl", Chart::Tiles { tiles }).help("29. Auto analyst report"),
        panel("rep_approach", "How they play", "l", Chart::Text { lines: lines(&r.approach, "") }).help("29. Auto analyst report"),
        panel("rep_strengths", "Strengths", "l", Chart::Text { lines: lines(&r.strengths, "bad") }),
        panel("rep_weaknesses", "Weaknesses to target", "l", Chart::Text { lines: lines(&r.weaknesses, "good") }),
        panel("rep_advice", "What the analyst would tell the players", "l", Chart::Text { lines: lines(&r.advice, "") }),
        panel("rep_danger", "Key players", "l", Chart::Table { columns: vec!["Player".into(), "Pos".into(), "Why".into()], rows: danger }),
        panel("rep_changes", "Recent changes", "l", Chart::Text { lines: changes }).help("29. Recent changes"),
        panel("rep_setpieces", "Set pieces", "l", Chart::Text { lines: vec![line(r.set_pieces.clone(), "")] }),
    ];
    if !opp_pds.is_empty() {
        panels.push(panel("rep_pds", "Dressing-room & form intel", "l", Chart::Text { lines: opp_pds }));
    }
    panels
}

fn tendencies(ctx: &Ctx, opp: Id) -> Vec<Panel> {
    let fixtures: Vec<&crate::career::calendar::Fixture> =
        ctx.career.season.fixtures.iter().filter(|f| f.kind != FixtureKind::Friendly && (f.home == opp || f.away == opp) && f.result.is_some()).collect();
    if fixtures.is_empty() {
        return vec![empty("tend", "Tendencies", "xl", "They have not played this season yet.")];
    }
    let mut bands = [[0f32; 7]; 2];
    let (mut home, mut away) = (Rec::default(), Rec::default());
    let (mut first, mut behind) = ((0u32, 0u32), (0u32, 0u32)); // (games, points)
    let mut clean = 0;
    for f in &fixtures {
        let r = f.result.as_ref().unwrap();
        let side = u8::from(f.away == opp);
        let (gf, ga) = if side == 0 { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
        let pts = match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => 3,
            std::cmp::Ordering::Equal => 1,
            _ => 0,
        };
        let rec = if side == 0 { &mut home } else { &mut away };
        rec.p += 1;
        rec.gf += u32::from(gf);
        rec.ga += u32::from(ga);
        match pts {
            3 => rec.w += 1,
            1 => rec.d += 1,
            _ => rec.l += 1,
        }
        if let Some(st) = r.stats {
            rec.xgf += st[usize::from(side)].xg;
            rec.xga += st[1 - usize::from(side)].xg;
        }
        if ga == 0 {
            clean += 1;
        }
        let mut gs: Vec<&crate::career::calendar::GoalNote> = r.goals.iter().collect();
        gs.sort_by_key(|g| g.minute);
        for g in &gs {
            let b = (usize::from(g.minute.saturating_sub(1)) / 15).min(6);
            bands[usize::from(g.team != side)][b] += 1.0;
        }
        match gs.first() {
            Some(g) if g.team == side => {
                first.0 += 1;
                first.1 += pts;
            }
            Some(_) => {
                behind.0 += 1;
                behind.1 += pts;
            }
            None => {}
        }
    }
    let league = league_numbers(ctx);
    let theirs = league.iter().find(|r| r.0 == opp);
    let n = league.len().max(1) as f32;
    let avg = |f: &dyn Fn(&super::team::LeagueAvg) -> f32| league.iter().map(|r| f(&r.2)).sum::<f32>() / n;
    let mut style_rows = Vec::new();
    if let Some((_, games, a, b)) = theirs {
        let cmp: [(&str, f32, f32); 7] = [
            ("Possession %", a.possession, avg(&|s| s.possession)),
            ("Shots", a.shots, avg(&|s| s.shots)),
            ("xG", a.xg, avg(&|s| s.xg)),
            ("Pass accuracy %", a.pass_pct, avg(&|s| s.pass_pct)),
            ("Fouls", a.fouls, avg(&|s| s.fouls)),
            ("Corners", a.corners, avg(&|s| s.corners)),
            ("Shots they allow", b.shots, avg(&|s| s.shots)),
        ];
        for (label, v, l) in cmp {
            let diff = if l > 0.0 { (v - l) / l * 100.0 } else { 0.0 };
            style_rows.push(Row {
                cells: vec![label.into(), format!("{v:.1}"), format!("{l:.1}"), format!("{diff:+.0}%")],
                tone: if diff.abs() >= 15.0 { "accent".into() } else { String::new() },
                player: None,
            });
        }
        style_rows.push(row(vec!["League matches with numbers".into(), games.to_string(), String::new(), String::new()]));
    }
    let mut lines = Vec::new();
    let total = home.p + away.p;
    lines.push(line(format!("Kept {clean} clean sheets in {total} matches."), ""));
    if first.0 > 0 {
        lines.push(line(format!("When they score first: {:.2} points a game ({} matches).", first.1 as f32 / first.0 as f32, first.0), ""));
    }
    if behind.0 > 0 {
        lines.push(line(format!("When they concede first: {:.2} points a game ({} matches).", behind.1 as f32 / behind.0 as f32, behind.0), ""));
    }
    let late: f32 = bands[0][5] + bands[0][6];
    let all: f32 = bands[0].iter().sum();
    if all >= 4.0 && late / all >= 0.3 {
        lines.push(line(format!("Dangerous late: {:.0}% of their goals come after the 75th minute.", late / all * 100.0), "bad"));
    }
    let early: f32 = bands[1][0];
    let all_c: f32 = bands[1].iter().sum();
    if all_c >= 4.0 && early / all_c >= 0.25 {
        lines.push(line(format!("Slow starters: {:.0}% of the goals they concede come in the first 15 minutes.", early / all_c * 100.0), "good"));
    }
    // Their substitutions against us.
    let subs: Vec<u16> =
        ours(ctx.career).filter(|m| m.opponent_id == opp).filter_map(|m| m.detail.as_ref()).flat_map(|d| d.opp_subs.iter().map(|s| s.0)).collect();
    if !subs.is_empty() {
        let avg_sub = subs.iter().map(|x| f32::from(*x)).sum::<f32>() / subs.len() as f32;
        lines.push(line(format!("Against us they have made their changes around minute {avg_sub:.0} on average."), ""));
    }
    let rec_rows = vec![
        Row { cells: std::iter::once("Home".to_string()).chain(home.cells()).collect(), tone: String::new(), player: None },
        Row { cells: std::iter::once("Away".to_string()).chain(away.cells()).collect(), tone: String::new(), player: None },
    ];
    vec![
        panel(
            "tend_bands",
            "When they score and concede",
            "l",
            Chart::Bars {
                categories: vec!["1-15", "16-30", "31-45", "46-60", "61-75", "76-90", "ET"].into_iter().map(String::from).collect(),
                series: vec![
                    BarSeries { name: "Scored".into(), colour: "them".into(), values: bands[0].to_vec() },
                    BarSeries { name: "Conceded".into(), colour: "us".into(), values: bands[1].to_vec() },
                ],
                stacked: false,
                horizontal: false,
                unit: "goals".into(),
            },
        )
        .help("30. Tendencies"),
        panel("tend_lines", "Patterns", "l", Chart::Text { lines }).help("30. Tendencies"),
        panel(
            "tend_style",
            "Their numbers against the league",
            "l",
            Chart::Table { columns: vec!["A game".into(), "Them".into(), "League".into(), "Difference".into()], rows: style_rows },
        )
        .help("30. Tendencies"),
        panel(
            "tend_venue",
            "Home and away",
            "l",
            Chart::Table { columns: std::iter::once("Venue").chain(REC_COLS).map(String::from).collect(), rows: rec_rows },
        ),
    ]
}

fn h2h(ctx: &Ctx, opp: Id) -> Vec<Panel> {
    let ms: Vec<&BookMatch> = ours(ctx.career).filter(|m| m.opponent_id == opp).collect();
    if ms.is_empty() {
        return vec![empty("h2h", "Head to head", "xl", &format!("No meetings with {} in the book yet.", ctx.club(opp)))];
    }
    let mut rec = Rec::default();
    ms.iter().for_each(|m| rec.add(m));
    let first_us = ms.iter().filter(|m| m.goals.iter().min_by_key(|g| g.minute).is_some_and(|g| g.ours)).count();
    let late_goals = ms.iter().flat_map(|m| m.goals.iter()).filter(|g| g.minute > 75).count();
    let total_goals: usize = ms.iter().map(|m| m.goals.len()).sum();
    let mut scorers: BTreeMap<Id, u32> = BTreeMap::new();
    for g in ms.iter().flat_map(|m| m.goals.iter()).filter(|g| !g.own_goal) {
        *scorers.entry(g.scorer).or_default() += 1;
    }
    let mut sc: Vec<(Id, u32)> = scorers.into_iter().collect();
    sc.sort_by(|a, b| b.1.cmp(&a.1));
    let tiles = vec![
        tile("Meetings", rec.p.to_string(), format!("{}-{}-{}", rec.w, rec.d, rec.l), ""),
        tile("Goals", format!("{}-{}", rec.gf, rec.ga), format!("xG {:.1}-{:.1}", rec.xgf, rec.xga), ""),
        tile("We scored first", format!("{first_us} of {}", rec.p), "", ""),
        tile("Late goals", format!("{late_goals} of {total_goals}"), "after the 75th minute", ""),
    ];
    let rows = ms
        .iter()
        .rev()
        .map(|m| Row {
            cells: vec![
                m.date.to_string(),
                super::super::season_label(m.season),
                match m.venue {
                    crate::career::statlab::Venue::Home => "Home".into(),
                    crate::career::statlab::Venue::Away => "Away".into(),
                    _ => "Neutral".into(),
                },
                format!("{}-{}", m.gf, m.ga),
                format!("{:.1}-{:.1}", m.xg_for, m.xg_against),
                m.formation.clone(),
                m.opp_formation.clone(),
            ],
            tone: match m.outcome() {
                1 => "good".into(),
                -1 => "bad".into(),
                _ => String::new(),
            },
            player: None,
        })
        .collect();
    let mut lines = Vec::new();
    let by_shape: BTreeMap<String, Rec> = ms.iter().fold(BTreeMap::new(), |mut acc, m| {
        if !m.formation.is_empty() {
            acc.entry(m.formation.clone()).or_insert_with(Rec::default).add(m);
        }
        acc
    });
    for (f, r) in &by_shape {
        lines.push(line(format!("In a {f}: {}-{}-{} against them.", r.w, r.d, r.l), ""));
    }
    if let Some((id, n)) = sc.first() {
        lines.push(line(format!("Top scorer in the fixture: {} ({n}).", ctx.name(*id)), ""));
    }
    let home = ms.iter().filter(|m| m.venue == crate::career::statlab::Venue::Home).count();
    lines.push(line(format!("{home} meetings at home, {} away or neutral.", ms.len() - home), "muted"));
    vec![
        panel("h2h_tiles", format!("Against {}", ctx.club(opp)), "xl", Chart::Tiles { tiles }).help("31. Head to head"),
        panel("h2h_patterns", "Patterns", "l", Chart::Text { lines }).help("31. Head to head"),
        panel(
            "h2h_list",
            "Every meeting",
            "l",
            Chart::Table { columns: vec!["Date", "Season", "Venue", "Score", "xG", "Our shape", "Their shape"].into_iter().map(String::from).collect(), rows },
        ),
    ]
}

fn manager(ctx: &Ctx, opp: Id) -> Vec<Panel> {
    let Some(m) = ctx.world.staff.iter().find(|s| s.club_id == Some(opp) && s.role == crate::model::StaffRole::Manager) else {
        return vec![empty("mgr", "Rival manager", "xl", "They have no manager at the moment.")];
    };
    let age = m.person.birth_date.age_on(ctx.career.date);
    let tiles = vec![
        tile("Manager", m.person.display_name(), format!("{age}, {}", ctx.club(opp)), ""),
        tile("Favourite shape", m.preferred_formation.clone(), "", ""),
        tile("Favourite style", format!("{:?}", m.preferred_style), "", ""),
        tile("Reputation", m.reputation.to_string(), "", ""),
    ];
    let p = &m.personality;
    let mut traits = Vec::new();
    let mut say = |v: u8, hi: &str, lo: &str| {
        if v >= 70 {
            traits.push(line(hi.to_string(), ""));
        } else if v <= 30 && v > 0 {
            traits.push(line(lo.to_string(), ""));
        }
    };
    say(p.temperament, "Keeps a cool head on the touchline.", "Hot-headed: rises to provocation, and his teams pick up cards.");
    say(p.pressure, "Handles pressure well; big games do not rattle him.", "Feels the pressure: mind games may get to him.");
    say(p.patience, "Patient: sticks with a plan when it is not working.", "Impatient: changes things early when behind.");
    say(p.competitiveness, "Fiercely competitive: hates losing to rivals.", "Laid-back about results.");
    say(p.impulsiveness, "Impulsive: makes sudden changes.", "Measured: rarely gambles.");
    say(p.self_confidence, "Very sure of himself in the press.", "Unsure of himself in front of the press.");
    if traits.is_empty() {
        traits.push(line("No strong traits stand out.", "muted"));
    }
    // His record against us, from the book.
    let ms: Vec<&BookMatch> = ours(ctx.career).filter(|x| x.detail.as_ref().and_then(|d| d.opp_manager) == Some(m.id)).collect();
    let mut rec = Rec::default();
    ms.iter().for_each(|x| rec.add(x));
    let mut habits = Vec::new();
    let subs: Vec<u16> = ms.iter().filter_map(|x| x.detail.as_ref()).flat_map(|d| d.opp_subs.iter().map(|s| s.0)).collect();
    if !subs.is_empty() {
        habits.push(line(
            format!(
                "First change on average at minute {:.0}; {} changes a match.",
                subs.iter().map(|x| f32::from(*x)).sum::<f32>() / subs.len() as f32,
                subs.len() / ms.len().max(1)
            ),
            "",
        ));
    }
    let ment: Vec<u8> = ms.iter().filter_map(|x| x.detail.as_ref()).map(|d| d.opp_mentality).collect();
    if !ment.is_empty() {
        let a = ment.iter().map(|x| f32::from(*x)).sum::<f32>() / ment.len() as f32;
        habits.push(line(
            format!(
                "Sets his side up {} against us (mentality {a:.0}).",
                if a >= 60.0 {
                    "to attack"
                } else if a <= 40.0 {
                    "to sit deep"
                } else {
                    "balanced"
                }
            ),
            "",
        ));
    }
    if rec.p > 0 {
        habits.push(line(format!("Record against us: {}-{}-{} (ours first), goals {}-{}.", rec.w, rec.d, rec.l, rec.gf, rec.ga), ""));
    } else {
        habits.push(line("We have not faced him since the analysts started keeping records.", "muted"));
    }
    let last_seen = ms
        .last()
        .map(|x| {
            let sty = x.detail.as_ref().and_then(|d| d.opp_style.as_deref());
            (x.opp_formation.clone(), sty.map(str::to_string))
        })
        .filter(|(f, _)| !f.is_empty())
        .or_else(|| {
            ctx.career
                .season
                .fixtures
                .iter()
                .rev()
                .filter(|f| f.home == opp || f.away == opp)
                .find_map(|f| {
                    let r = f.result.as_ref()?;
                    let forms = r.formations.as_ref()?;
                    let form = if f.home == opp { &forms[0] } else { &forms[1] };
                    (!form.is_empty()).then(|| (form.clone(), None))
                })
        });
    if let Some((form, sty)) = last_seen {
        habits.push(line(format!("Last seen setup: {form}{}.", sty.map(|s| format!(", {s}")).unwrap_or_default()), ""));
    }
    vec![
        panel("mgr_tiles", "Rival manager profile", "xl", Chart::Tiles { tiles }).help("32. Rival manager profile"),
        panel("mgr_traits", "Character", "l", Chart::Text { lines: traits }).help("32. Rival manager profile").needs(&ctx.an, ADVANCED),
        panel("mgr_habits", "Habits and record against us", "l", Chart::Text { lines: habits }).help("32. Rival manager profile").needs(&ctx.an, STANDARD),
    ]
}
