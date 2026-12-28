//! The analytics hub: the team against its division, when goals come,
//! which tactics work, the squad's best performers, a player comparison,
//! the squad planner, and the monthly and season awards.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{act, actions, ccell, cell, fact, facts, note, pcell, row, select, tab, table, Block, CompareRow, Page};
use crate::career::{market, Career, FixtureKind, StatLine};
use crate::model::{Id, Player, Position, SquadRole, World};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Award {
    pub year: i32,
    /// 1 to 12, or 0 for the season's eleven.
    pub month: u8,
    pub title: String,
    #[serde(default)]
    pub player: Option<Id>,
    pub club: Id,
    pub name: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Analytics {
    /// The division's figures at the start of the month: apps, goals,
    /// assists and the sum of ratings, by player.
    #[serde(default)]
    pub month_start: BTreeMap<Id, (u16, u16, u16, f32)>,
    #[serde(default)]
    pub awards: Vec<Award>,
}

fn comp_of(world: &World, career: &Career) -> Id {
    world.club(career.club_id).map(|c| c.competition_id).unwrap_or(0)
}

fn avg(l: &StatLine) -> f32 {
    l.rating_sum / f32::from(l.apps.max(1))
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// Monthly awards are now generated once in `news::monthly_awards` and stored
/// in `career.extra.awards.monthly` so every screen shows the same winners.
pub fn monthly(_world: &World, _career: &mut Career) {}

/// Season-end awards and Team of the Season are recorded once in
/// `extra::awards::season_closed`.
pub fn season_end(_world: &World, career: &mut Career) {
    career.extra.analytics.month_start.clear();
}

fn team_tab(world: &World, career: &Career) -> Vec<Block> {
    let club = career.club_id;
    let comp = comp_of(world, career);
    let t = career.table(comp);
    let n = t.len().max(1);
    let Some(me) = t.iter().find(|r| r.club_id == club) else { return vec![note("The club is not in a league this season.")] };
    if me.played == 0 {
        return vec![note("The figures appear once the league season has started.")];
    }
    let per = |v: u16, p: u16| f32::from(v) / f32::from(p.max(1));
    let rank = |f: &dyn Fn(&crate::career::TableRow) -> f32, high: bool| {
        let mine = f(me);
        1 + t.iter().filter(|r| if high { f(r) > mine } else { f(r) < mine }).count()
    };
    let lg = |f: &dyn Fn(&crate::career::TableRow) -> f32| t.iter().map(f).sum::<f32>() / n as f32;
    let line = |label: &str, f: &dyn Fn(&crate::career::TableRow) -> f32, high: bool| {
        let r = rank(f, high);
        row(vec![
            cell(label),
            cell(format!("{:.2}", f(me))),
            cell(format!("{:.2}", lg(f))),
            cell(format!("{} of {n}", crate::career::ordinal(r as u8))).tone(if r * 3 <= n {
                "good"
            } else if r * 3 > n * 2 {
                "bad"
            } else {
                ""
            }),
        ])
    };
    let mut out = vec![table(
        "Against the division, per game",
        &["", "Us", "Division average", "Rank"],
        vec![
            line("Points", &|r| per(r.points, r.played), true),
            line("Goals scored", &|r| per(r.goals_for, r.played), true),
            line("Goals conceded", &|r| per(r.goals_against, r.played), false),
        ],
        "",
    )];
    // Home and away, and when the goals come.
    let mut split = [(0u16, 0u16, 0u16, 0u16, 0u16); 2];
    let mut periods = [[0u16; 2]; 6];
    for f in career.season.fixtures.iter().filter(|f| f.kind != FixtureKind::Friendly && (f.home == club || f.away == club)) {
        let Some(r) = &f.result else { continue };
        let side = usize::from(f.away == club);
        let (gf, ga) = if side == 0 { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
        let s = &mut split[side];
        s.0 += 1;
        s.1 += u16::from(gf > ga);
        s.2 += u16::from(gf == ga);
        s.3 += u16::from(gf);
        s.4 += u16::from(ga);
        for g in &r.goals {
            let k = (usize::from(g.minute.saturating_sub(1)) / 15).min(5);
            periods[k][usize::from(usize::from(g.team) != side)] += 1;
        }
    }
    out.push(table(
        "Home and away (all competitions)",
        &["", "Played", "Won", "Drawn", "Lost", "For", "Against"],
        split
            .iter()
            .zip(["Home", "Away"])
            .map(|(s, l)| {
                row(vec![
                    cell(l),
                    cell(s.0.to_string()),
                    cell(s.1.to_string()),
                    cell(s.2.to_string()),
                    cell((s.0 - s.1 - s.2).to_string()),
                    cell(s.3.to_string()),
                    cell(s.4.to_string()),
                ])
            })
            .collect(),
        "",
    ));
    out.push(table(
        "When the goals come",
        &["Minutes", "Scored", "Conceded"],
        periods
            .iter()
            .zip(["1 to 15", "16 to 30", "31 to 45", "46 to 60", "61 to 75", "76 to the end"])
            .map(|(p, l)| {
                row(vec![
                    cell(l),
                    cell(p[0].to_string()).tone(if p[0] > p[1] { "good" } else { "" }),
                    cell(p[1].to_string()).tone(if p[1] > p[0] { "bad" } else { "" }),
                ])
            })
            .collect(),
        "",
    ));
    out
}

fn tactics_tab(career: &Career) -> Vec<Block> {
    let mut by: BTreeMap<String, (u32, u32, f32, f32, u32, u32)> = BTreeMap::new();
    for m in &career.tactics_lab.matches {
        let e = by.entry(m.formation.clone()).or_default();
        e.0 += 1;
        e.1 += match m.goals_for.cmp(&m.goals_against) {
            std::cmp::Ordering::Greater => 3,
            std::cmp::Ordering::Equal => 1,
            std::cmp::Ordering::Less => 0,
        };
        e.2 += m.xg_for;
        e.3 += m.xg_against;
        e.4 += u32::from(m.goals_for);
        e.5 += u32::from(m.goals_against);
    }
    let rows = by
        .into_iter()
        .map(|(f, (n, pts, xf, xa, gf, ga))| {
            let g = n as f32;
            // Points count for most; the balance of chances for the rest.
            let score = ((pts as f32 / g / 3.0) * 60.0 + (((xf - xa) / g + 1.5) / 3.0).clamp(0.0, 1.0) * 40.0).round();
            row(vec![
                cell(f),
                cell(n.to_string()),
                cell(format!("{:.2}", pts as f32 / g)),
                cell(format!("{gf}-{ga}")),
                cell(format!("{:.2}", xf / g)),
                cell(format!("{:.2}", xa / g)),
                cell(format!("{score:.0}")).tone(if score >= 60.0 {
                    "good"
                } else if score < 40.0 {
                    "bad"
                } else {
                    ""
                }),
            ])
        })
        .collect();
    vec![
        note("How each shape has done this season. The score out of 100 is three parts points won to two parts the balance of chances, so a shape that wins while being outplayed scores lower than its results suggest."),
        table("By formation", &["Formation", "Games", "Points per game", "Goals", "Expected for", "Expected against", "Score"], rows, "No matches recorded yet. The manager's matches are logged here."),
    ]
}

fn players_tab(world: &World, career: &Career) -> Vec<Block> {
    let comp = comp_of(world, career);
    let club = career.club_id;
    let stats = career.season.stats.get(&comp);
    let mut v: Vec<(&Id, &StatLine)> = stats.map(|m| m.iter().filter(|(_, l)| l.club_id == club && l.apps > 0).collect()).unwrap_or_default();
    v.sort_by(|a, b| avg(b.1).total_cmp(&avg(a.1)));
    let rows = v
        .iter()
        .map(|(id, l)| {
            let per90 = |x: u16| if l.minutes > 0 { format!("{:.2}", f32::from(x) * 90.0 / l.minutes as f32) } else { "-".into() };
            row(vec![
                pcell(world, **id),
                cell(l.apps.to_string()),
                cell(l.minutes.to_string()),
                cell(l.goals.to_string()),
                cell(per90(l.goals)),
                cell(l.assists.to_string()),
                cell(per90(l.assists)),
                cell(format!("{:.2}", avg(l))).tone(if avg(l) >= 7.2 {
                    "good"
                } else if avg(l) < 6.3 {
                    "bad"
                } else {
                    ""
                }),
                cell(l.best.to_string()),
            ])
        })
        .collect();
    vec![table(
        "League figures, best rating first",
        &["Player", "Games", "Minutes", "Goals", "per 90", "Assists", "per 90", "Rating", "Best on pitch"],
        rows,
        "Nobody has played in the league yet.",
    )]
}

fn pick(world: &World, args: &Value, key: &str) -> Option<Id> {
    let v = args.get(key)?;
    let id = v.as_u64().map(|x| x as Id).or_else(|| v.as_str().and_then(|s| s.parse().ok()))?;
    world.player(id).map(|p| p.id)
}

fn compare_tab(world: &World, career: &Career, args: &Value) -> Vec<Block> {
    let club = career.club_id;
    let mut pool: Vec<&Player> = world.squad(club).collect();
    pool.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    let mut options: Vec<(String, String)> = pool.iter().map(|p| (p.id.to_string(), format!("{} ({:?})", p.person.full_name(), p.position))).collect();
    for id in &career.market.shortlist {
        if let Some(p) = world.player(*id).filter(|p| p.club_id != Some(club)) {
            options.push((p.id.to_string(), format!("{} ({:?}, shortlist)", p.person.full_name(), p.position)));
        }
    }
    let (a, b) = (pick(world, args, "a"), pick(world, args, "b"));
    let mut out = vec![
        note("Set two players side by side: your own, or anyone on your shortlist. Attributes are shown for your own players; for others you see what is public."),
        actions("", vec![act("Choose players", "show").input(select("a", "First player", options.clone(), &a.map(|x| x.to_string()).unwrap_or_default())).input(select("b", "Second player", options, &b.map(|x| x.to_string()).unwrap_or_default())).primary()]),
    ];
    let (Some(a), Some(b)) = (a.and_then(|id| world.player(id)), b.and_then(|id| world.player(id))) else { return out };
    let stat = |p: &Player| {
        career.season.stats.values().filter_map(|m| m.get(&p.id)).fold(StatLine::default(), |mut acc, l| {
            acc.apps += l.apps;
            acc.goals += l.goals;
            acc.assists += l.assists;
            acc.minutes += l.minutes;
            acc.rating_sum += l.rating_sum;
            acc
        })
    };
    let (sa, sb) = (stat(a), stat(b));
    let mut rows: Vec<CompareRow> = Vec::new();
    let head = |l: &str| CompareRow { label: l.into(), heading: true, ..Default::default() };
    let num = |label: &str, x: f32, y: f32, text: &dyn Fn(f32) -> String, high: bool| CompareRow {
        label: label.into(),
        left: text(x),
        right: text(y),
        better: if (x - y).abs() < f32::EPSILON {
            0
        } else if (x > y) == high {
            -1
        } else {
            1
        },
        heading: false,
    };
    let int = |v: f32| format!("{v:.0}");
    rows.push(head("Profile"));
    rows.push(num("Age", world.age(&a.person) as f32, world.age(&b.person) as f32, &int, false));
    rows.push(CompareRow { label: "Position".into(), left: format!("{:?}", a.position), right: format!("{:?}", b.position), better: 0, heading: false });
    rows.push(num("Value", a.value as f32, b.value as f32, &|v| market::money(v as i64), true));
    rows.push(num(
        "Wage a week",
        a.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0) as f32,
        b.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0) as f32,
        &|v| market::money(v as i64),
        false,
    ));
    rows.push(CompareRow {
        label: "Contract until".into(),
        left: a.contract.as_ref().map(|c| c.expires.to_string()).unwrap_or_else(|| "-".into()),
        right: b.contract.as_ref().map(|c| c.expires.to_string()).unwrap_or_else(|| "-".into()),
        better: 0,
        heading: false,
    });
    rows.push(num("Caps", f32::from(a.caps), f32::from(b.caps), &int, true));
    rows.push(head("This season, all competitions"));
    rows.push(num("Games", f32::from(sa.apps), f32::from(sb.apps), &int, true));
    rows.push(num("Goals", f32::from(sa.goals), f32::from(sb.goals), &int, true));
    rows.push(num("Assists", f32::from(sa.assists), f32::from(sb.assists), &int, true));
    rows.push(num("Average rating", avg(&sa), avg(&sb), &|v| if v > 0.0 { format!("{v:.2}") } else { "-".into() }, true));
    if a.club_id == Some(club) && b.club_id == Some(club) {
        let flat = |p: &Player| -> BTreeMap<String, f32> {
            serde_json::to_value(&p.attributes)
                .map(|v| crate::editor::flatten(&v).into_iter().filter_map(|(k, v)| v.as_f64().map(|x| (k, x as f32))).collect())
                .unwrap_or_default()
        };
        let (fa, fb) = (flat(a), flat(b));
        rows.push(head("Attributes"));
        for (k, x) in &fa {
            if let Some(y) = fb.get(k) {
                rows.push(num(&crate::editor::flatten_label(k), *x, *y, &int, true));
            }
        }
    }
    out.push(Block::Compare { title: String::new(), left: a.person.full_name(), right: b.person.full_name(), rows });
    out
}

fn planner_tab(world: &World, career: &Career) -> Vec<Block> {
    let club = career.club_id;
    let next_summer = crate::date::Date::new(career.season.year + 1, 7, 1);
    let mut rows = Vec::new();
    let mut gaps = Vec::new();
    for pos in Position::ALL {
        let mut v: Vec<&Player> =
            world.squad(club).filter(|p| p.squad == SquadRole::Senior && (p.position == pos || p.other_positions.contains(&pos))).collect();
        v.sort_by_key(|p| (p.position != pos, std::cmp::Reverse(p.ability), p.id));
        let stays = |p: &Player| {
            p.contract.as_ref().is_some_and(|c| c.expires >= next_summer) && world.age(&p.person) < 34 && p.loan.as_ref().is_none_or(|l| l.parent_id == club)
        };
        let name = |p: &Player| {
            let mut tags = Vec::new();
            if p.position != pos {
                tags.push("cover".to_string());
            }
            if p.contract.as_ref().is_some_and(|c| c.expires < next_summer) {
                tags.push("contract ends".to_string());
            }
            if world.age(&p.person) >= 33 {
                tags.push(format!("{}", world.age(&p.person)));
            }
            if p.loan.as_ref().is_some_and(|l| l.parent_id != club) {
                tags.push("on loan here".to_string());
            }
            if tags.is_empty() {
                p.person.last_name.clone()
            } else {
                format!("{} ({})", p.person.last_name, tags.join(", "))
            }
        };
        let now: Vec<String> = v.iter().take(3).map(|p| name(p)).collect();
        let later: Vec<String> = v.iter().filter(|p| stays(p)).take(3).map(|p| p.person.last_name.clone()).collect();
        let natural_later = v.iter().filter(|p| stays(p) && p.position == pos).count();
        let need = if pos == Position::CB || pos == Position::CM { 3 } else { 2 };
        let short = natural_later < need;
        if short {
            gaps.push(format!("{pos:?}"));
        }
        // The youngster most likely to step up, as judged by the youth staff.
        let youth = world
            .squad(club)
            .filter(|p| p.squad == SquadRole::Youth && p.position == pos)
            .max_by_key(|p| (crate::career::academy::stars(world, career, club, p), p.ability, p.id))
            .map(|p| p.person.last_name.clone())
            .unwrap_or_default();
        rows.push(row(vec![
            cell(format!("{pos:?}")),
            cell(if now.is_empty() { "Nobody".into() } else { now.join(", ") }),
            cell(if later.is_empty() { "Nobody".into() } else { later.join(", ") }),
            cell(format!("{natural_later} of {need}")).tone(if short { "bad" } else { "good" }),
            cell(youth),
        ]));
    }
    vec![
        note("The depth in each position now and next season. Next season leaves out players whose contracts end before then, loans that finish and anyone who will be 34."),
        table("Depth chart", &["Position", "Now (best first)", "Next season", "Naturals next season", "Best in the youth team"], rows, ""),
        note(if gaps.is_empty() { "Every position is covered for next season.".to_string() } else { format!("Short for next season: {}. Add them to the wanted list in the Deal room.", gaps.join(", ")) }),
    ]
}

fn awards_tab(world: &World, career: &Career) -> Vec<Block> {
    let monthly = &career.extra.awards.monthly;
    let reviews = &career.extra.awards.reviews;
    let club = career.club_id;
    let mut rows = Vec::new();
    let mut mine = 0usize;

    for m in monthly.iter().rev().take(48) {
        let is_mine = m.club_id == Some(club) || m.winner == "You";
        if is_mine {
            mine += 1;
        }
        let who = match m.player_id.filter(|id| world.player(*id).is_some()) {
            Some(id) => pcell(world, id),
            None => cell(m.winner.clone()),
        };
        let club_c = match m.club_id.filter(|id| world.club(*id).is_some()) {
            Some(id) => ccell(world, id),
            None => cell(m.club.clone()),
        };
        rows.push(
            row(vec![
                cell(m.month.clone()),
                cell(format!("{} {}", m.competition, m.award)),
                who,
                club_c,
                cell(m.detail.clone()),
            ])
            .tone(if is_mine { "good" } else { "" }),
        );
    }
    for r in reviews.iter().rev().take(3) {
        let season = format!("{}/{:02}", r.year, (r.year + 1) % 100);
        for p in &r.team {
            let is_mine = p.club == club;
            if is_mine {
                mine += 1;
            }
            rows.push(
                row(vec![
                    cell(season.clone()),
                    cell(format!("{} team of the season", r.competition_name)),
                    pcell(world, p.player),
                    ccell(world, p.club),
                    cell(format!("{}, {}", p.position, p.detail)),
                ])
                .tone(if is_mine { "good" } else { "" }),
            );
        }
    }
    // Backwards compatibility for pre-unification saves that only had analytics.awards.
    if rows.is_empty() && !career.extra.analytics.awards.is_empty() {
        for x in career.extra.analytics.awards.iter().rev().take(60) {
            if x.club == club {
                mine += 1;
            }
            rows.push(
                row(vec![
                    cell(if x.month == 0 {
                        format!("{}/{}", x.year, (x.year + 1) % 100)
                    } else {
                        format!("{} {}", MONTHS[usize::from(x.month.clamp(1, 12)) - 1], x.year)
                    }),
                    cell(x.title.clone()),
                    match x.player.filter(|id| world.player(*id).is_some()) {
                        Some(id) => pcell(world, id),
                        None => cell(x.name.clone()),
                    },
                    ccell(world, x.club),
                    cell(x.detail.clone()),
                ])
                .tone(if x.club == club { "good" } else { "" }),
            );
        }
    }
    vec![
        facts("Your club", vec![fact("Awards won", mine.to_string())]),
        note("Monthly league awards and Team of the Season picks from your division. For the Ballon d'Or gala, European Golden Shoe, and full shortlists, open World → Awards."),
        table("Awards", &["When", "Award", "Winner", "Club", "For"], rows, "No awards yet. The first are made at the start of next month."),
    ]
}

pub fn page(world: &World, career: &Career, args: &Value) -> Page {
    Page {
        title: "Analytics".into(),
        intro: "The team against its division, what works, who performs, the squad for next season and the awards.".into(),
        tabs: vec![
            tab("team", "Team", team_tab(world, career)),
            tab("tactics", "Tactics", tactics_tab(career)),
            tab("players", "Players", players_tab(world, career)),
            tab("compare", "Compare", compare_tab(world, career, args)),
            tab("planner", "Squad planner", planner_tab(world, career)),
            tab("awards", "Awards", awards_tab(world, career)),
        ],
        ..Default::default()
    }
}
