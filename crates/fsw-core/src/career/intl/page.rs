//! The International page: windows and call-ups, the competitions with
//! their tables and ties, every national team, and the world ranking.

use serde_json::Value;

use super::comps::display_name;
use super::data::{self, confed_body, confed_of};
use super::play::{self, call_up, coach, nation_name};
use super::{table, Edition, Intl, IntlFixture};
use crate::career::pages::{self, act, actions, cell, fact, facts, note, pcell, row, select, tab, table as ptable, wcell, Block, Cell, Page, Row};
use crate::career::Career;
use crate::date::Date;
use crate::model::World;
use crate::talk::Who;

const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

pub fn day(d: Date) -> String {
    format!("{} {} {} {}", DAYS[usize::from(d.weekday() % 7)], d.day, MONTHS[usize::from(d.month.clamp(1, 12) - 1)], d.year)
}

/// A national team's name with its flag; a click opens its page.
pub fn ncell(world: &World, code: &str) -> Cell {
    Cell { text: nation_name(world, code), nation: Some(code.to_string()), ..Default::default() }
}

/// The score (or "v" before the match) that opens the match details.
pub fn score_cell(f: &IntlFixture) -> Cell {
    let text = match &f.result {
        Some(r) => {
            let mut s = format!("{}-{}", r.home_goals, r.away_goals);
            if let Some((h, a)) = r.penalties {
                s.push_str(&format!(" ({h}-{a} pens)"));
            } else if r.extra_time {
                s.push_str(" aet");
            }
            s
        }
        None => "v".into(),
    };
    Cell { text, intl_match: Some(f.id), ..Default::default() }
}

fn fixture_row(world: &World, f: &IntlFixture, with_comp: bool) -> Row {
    let mut cells = vec![cell(day(f.date))];
    if with_comp {
        cells.push(cell(f.edition.clone()));
    }
    cells.extend([cell(f.label.clone()), ncell(world, &f.home), score_cell(f), ncell(world, &f.away), cell(f.venue.clone())]);
    row(cells)
}

fn edition_label(intl: &Intl, key: &str) -> String {
    intl.edition(key).map(|e| e.name.clone()).unwrap_or_else(|| if key == "friendly" { "Friendly".into() } else { key.into() })
}

fn fixtures_table(world: &World, intl: &Intl, title: &str, list: &[&IntlFixture], with_comp: bool, empty: &str) -> Block {
    let mut cols = vec!["Date"];
    if with_comp {
        cols.push("Competition");
    }
    cols.extend(["Round", "Home", "Score", "Away", "Venue"]);
    let rows = list
        .iter()
        .map(|f| {
            let mut r = fixture_row(world, f, false);
            if with_comp {
                r.cells.insert(1, pages::icompcell(edition_label(intl, &f.edition), &f.edition));
            }
            r
        })
        .collect();
    ptable(title, &cols, rows, empty)
}

pub fn page(world: &World, career: &Career, args: &Value) -> Page {
    let intl = &career.intl;
    let nation = args.get("nation").and_then(|v| v.as_str()).unwrap_or("");
    let edition = args.get("edition").and_then(|v| v.as_str()).unwrap_or("");
    let mut tabs = vec![
        tab("overview", "Overview", overview(world, career)),
        tab("players", "My players", my_players(world, career)),
        tab("competitions", "Competitions", competitions(world, intl, edition)),
        tab("nation", "National teams", nation_tab(world, career, nation)),
        tab("ranking", "World ranking", ranking(world, intl)),
    ];
    if let Some(t) = tabs.iter_mut().find(|t| t.key == "players") {
        t.badge = intl.away.iter().filter(|(id, a)| a.1 >= career.date && world.player(**id).is_some_and(|p| p.club_id == Some(career.club_id))).count() as u32;
    }
    // Asked for a nation or a competition: open on that tab.
    let open = if !nation.is_empty() {
        "nation"
    } else if !edition.is_empty() {
        "competitions"
    } else {
        ""
    };
    if let Some(i) = tabs.iter().position(|t| t.key == open) {
        let t = tabs.remove(i);
        tabs.insert(0, t);
    }
    Page {
        title: "International".into(),
        intro: "National teams: the international windows, call-ups from your squad, the Euro Nations Series, the Euro Crown and the Globe Cup with their qualifying, every national team and the world ranking.".into(),
        tabs,
        ..Default::default()
    }
}

fn overview(world: &World, career: &Career) -> Vec<Block> {
    let intl = &career.intl;
    let today = career.date;
    if !intl.ready {
        return vec![note("International football starts with the next day.")];
    }
    let mut out = Vec::new();
    let next: Vec<[Date; 2]> = [today.year, today.year + 1].iter().flat_map(|y| super::windows_of(*y)).filter(|w| w[1] >= today).take(3).collect();
    let mut rows = Vec::new();
    for w in &next {
        let squads = w[0].add_days(-play::ANNOUNCE);
        rows.push(fact(
            &format!("{} to {}", day(w[0]), day(w[1])),
            if squads > today { format!("Squads named {}", day(squads)) } else { "Squads named".into() },
        ));
    }
    out.push(note("In each international window national teams play two matches, and the clubs of the top divisions do not play league matches. Players called up leave their clubs on the Monday before and come back the day after the last match. Players out with an injury are not called up."));
    out.push(facts("Next international windows", rows));
    // Competitions under way.
    let live: Vec<&Edition> = intl.editions.iter().filter(|e| !e.done).collect();
    let mut comp_rows: Vec<Row> = live
        .iter()
        .map(|e| {
            let stage = e.stages.iter().rev().find(|s| !s.done).or(e.stages.last()).map(|s| s.name.clone()).unwrap_or_else(|| "Draw to come".into());
            row(vec![cell(e.name.clone()), cell(stage), cell(display_name(world, &e.comp))]).act(act("Open", "show").arg("edition", e.key.clone()))
        })
        .collect();
    comp_rows.truncate(14);
    out.push(ptable("Competitions under way", &["Edition", "Stage", "Competition"], comp_rows, "Nothing under way."));
    let mut soon: Vec<&IntlFixture> = intl.fixtures.iter().filter(|f| f.result.is_none() && f.date >= today && f.weight >= 15).collect();
    soon.sort_by_key(|f| (f.date, std::cmp::Reverse(intl.points(&f.home) as i32 + intl.points(&f.away) as i32)));
    soon.truncate(16);
    out.push(fixtures_table(world, intl, "Biggest matches coming up", &soon, true, "No competitive matches scheduled yet."));
    let mut recent: Vec<&IntlFixture> = intl.fixtures.iter().filter(|f| f.result.is_some() && f.date.days_until(today) <= 45).collect();
    recent.sort_by_key(|f| (std::cmp::Reverse(f.date), std::cmp::Reverse(intl.points(&f.home) as i32 + intl.points(&f.away) as i32)));
    recent.truncate(20);
    out.push(fixtures_table(world, intl, "Recent results", &recent, true, "No international matches in the last weeks."));
    // Past winners.
    let mut won: Vec<&Edition> =
        intl.editions.iter().filter(|e| e.winner.is_some() && (e.comp == "euro_crown" || e.comp == "globe_cup" || e.comp == "ens")).collect();
    won.sort_by(|a, b| b.year.cmp(&a.year));
    if !won.is_empty() {
        let rows = won
            .iter()
            .map(|e| {
                let mut r = row(vec![cell(e.name.clone()), ncell(world, e.winner.as_deref().unwrap_or(""))]);
                r.cells.push(e.runner_up.as_deref().map(|c| ncell(world, c)).unwrap_or_else(|| cell("")));
                r
            })
            .collect();
        out.push(ptable("Winners", &["Edition", "Winners", "Runners-up"], rows, ""));
    }
    out
}

fn my_players(world: &World, career: &Career) -> Vec<Block> {
    let club = career.club_id;
    let intl = &career.intl;
    let mut squad: Vec<&crate::model::Player> = world.players.iter().filter(|p| p.club_id == Some(club)).collect();
    squad.sort_by(|a, b| b.caps.cmp(&a.caps).then(b.ability.cmp(&a.ability)));
    let mut called = Vec::new();
    let mut others = Vec::new();
    for p in squad {
        let nation = p.person.identity.international_nation.clone().unwrap_or_else(|| p.person.nationality.clone());
        if let Some((code, from, until)) = call_up(career, p.id) {
            let asked = intl.requests.iter().find(|r| r.player == p.id && r.window == from);
            let why = if asked.is_some() {
                Some("You have already asked about him for this call-up.".to_string())
            } else if career.date > from {
                Some("He has already joined up.".to_string())
            } else if !career.seat.at_club() {
                Some("Only his club can ask.".to_string())
            } else {
                None
            };
            let mut r = row(vec![
                pcell(world, p.id),
                ncell(world, &code),
                cell(format!("{} to {}", day(from), day(until))),
                cell(p.caps.to_string()),
                cell(p.record.international_goals.to_string()),
            ]);
            r = r.act(
                act("Ask to spare him", "spare")
                    .arg("player", p.id)
                    .confirm("Ask the national head coach to leave him out of this call-up? Coaches let fringe players and tired players go more readily, and hardly ever their key men. You can ask once per call-up.")
                    .off(why),
            );
            if let Some(c) = coach(world, &code) {
                r = r.act(act("Talk to the head coach", "talk").arg("who", serde_json::to_value(Who::Staff(c.id)).unwrap_or_default()));
            }
            called.push(r);
        } else if p.caps > 0 || p.person.identity.international_nation.is_some() {
            others.push(row(vec![pcell(world, p.id), ncell(world, &nation), cell(p.caps.to_string()), cell(p.record.international_goals.to_string())]));
        }
    }
    let mut out = vec![note("Your players called up by their national teams, and those with caps. A player who has played a competitive match for a nation is tied to it. Asking a head coach to spare a player is a request: the coach decides.")];
    out.push(ptable("Called up", &["Player", "Nation", "Away", "Caps", "Goals"], called, "Nobody from your squad is called up at the moment."));
    out.push(ptable("Internationals", &["Player", "Nation", "Caps", "Goals"], others, "Nobody in your squad has played for a national team."));
    let past: Vec<Row> = career
        .intl
        .requests
        .iter()
        .rev()
        .take(10)
        .filter(|r| world.player(r.player).is_some())
        .map(|r| {
            row(vec![
                pcell(world, r.player),
                cell(day(r.window)),
                cell(if r.agreed { "Spared" } else { "Refused" }).tone(if r.agreed { "good" } else { "bad" }),
            ])
        })
        .collect();
    if !past.is_empty() {
        out.push(ptable("Requests to national coaches", &["Player", "Call-up", "Answer"], past, ""));
    }
    out
}

fn competitions(world: &World, intl: &Intl, pick: &str) -> Vec<Block> {
    let mut eds: Vec<&Edition> = intl.editions.iter().collect();
    eds.sort_by(|a, b| a.done.cmp(&b.done).then(b.year.cmp(&a.year)).then(a.key.cmp(&b.key)));
    let options: Vec<(String, String)> = eds.iter().map(|e| (e.key.clone(), e.name.clone())).collect();
    let pick = if pick.is_empty() { eds.first().map(|e| e.key.as_str()).unwrap_or("") } else { pick };
    let mut out = vec![
        note("The Euro Nations Series (four leagues, promotion and relegation, Finals Four), the Euro Crown every four years, the Globe Cup two years later, and their qualifying. Pick one to see its groups, ties and matches."),
        actions("", vec![act("Open", "show").input(select("edition", "Competition", options, pick)).primary()]),
    ];
    let Some(e) = intl.edition(pick) else {
        out.push(note("No competitions yet."));
        return out;
    };
    let mut info = vec![fact("Competition", display_name(world, &e.comp))];
    if !e.hosts.is_empty() {
        info.push(fact("Hosts", e.hosts.iter().map(|h| nation_name(world, h)).collect::<Vec<_>>().join(", ")));
    }
    if let Some(w) = &e.winner {
        info.push(fact("Winners", nation_name(world, w)).tone("good"));
    }
    if !e.qualified.is_empty() && e.comp != "ens" {
        info.push(fact("Qualified", e.qualified.iter().map(|h| nation_name(world, h)).collect::<Vec<_>>().join(", ")));
    }
    if !e.playoff.is_empty() {
        info.push(fact("To the play-offs", e.playoff.iter().map(|h| nation_name(world, h)).collect::<Vec<_>>().join(", ")));
    }
    out.push(facts(&e.name, info));
    for s in e.stages.iter().rev() {
        for (gi, g) in s.groups.iter().enumerate() {
            let rows = table(intl, &e.key, &s.key, gi as u8, &g.teams)
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let tone = if e.qualified.contains(&r.code) || e.winner.as_ref() == Some(&r.code) {
                        "good"
                    } else if e.playoff.contains(&r.code) {
                        "ok"
                    } else {
                        ""
                    };
                    row(vec![
                        cell((i + 1).to_string()),
                        ncell(world, &r.code),
                        cell(r.played.to_string()),
                        cell(r.won.to_string()),
                        cell(r.drawn.to_string()),
                        cell(r.lost.to_string()),
                        cell(format!("{}-{}", r.goals_for, r.goals_against)),
                        cell(format!("{:+}", r.gd())),
                        cell(r.points.to_string()),
                    ])
                    .tone(tone)
                })
                .collect();
            out.push(ptable(&format!("{}, {}", s.name, g.name), &["", "Team", "P", "W", "D", "L", "Goals", "GD", "Pts"], rows, ""));
        }
        if !s.ties.is_empty() {
            let rows = s
                .ties
                .iter()
                .map(|t| {
                    let stakes =
                        t.stakes.map(|(w, l)| format!("Winner to League {}, loser to League {}", league_letter(w), league_letter(l))).unwrap_or_default();
                    row(vec![
                        cell(t.label.clone()),
                        ncell(world, &t.a),
                        ncell(world, &t.b),
                        t.winner.as_deref().map(|w| ncell(world, w)).unwrap_or_else(|| cell("To play")),
                        cell(stakes),
                    ])
                })
                .collect();
            out.push(ptable(&s.name, &["Tie", "Team", "Team", "Through", "At stake"], rows, ""));
        }
    }
    let mut fx: Vec<&IntlFixture> = intl.fixtures.iter().filter(|f| f.edition == e.key).collect();
    fx.sort_by_key(|f| (f.date, f.id));
    out.push(fixtures_table(world, intl, "Matches", &fx, false, "No matches scheduled yet."));
    out
}

fn league_letter(l: u8) -> &'static str {
    match l {
        1 => "A",
        2 => "B",
        3 => "C",
        _ => "D",
    }
}

fn nation_tab(world: &World, career: &Career, pick: &str) -> Vec<Block> {
    let intl = &career.intl;
    let mut all: Vec<(String, String)> = data::data().nations.iter().map(|n| (n.code.clone(), nation_name(world, &n.code))).collect();
    all.sort_by(|a, b| a.1.cmp(&b.1));
    let mine = world.club(career.club_id).map(|c| c.nation.clone()).unwrap_or_default();
    let pick = if pick.is_empty() { mine.as_str() } else { pick };
    let mut out = vec![actions("", vec![act("Open", "show").input(select("nation", "National team", all, pick)).primary()])];
    let Some(def) = data::nation(pick) else {
        out.push(note("Pick a national team."));
        return out;
    };
    let managing_this = intl.user_nation.as_deref() == Some(pick);
    if managing_this {
        out.push(actions(
            "Your national team role",
            vec![act("Step down as national coach", "resign_nation").danger().confirm("Step down as national team head coach? You will keep your club job.")],
        ));
    } else if career.seat.at_club() && !career.sacked {
        let label = format!("Apply to manage {}", nation_name(world, pick));
        out.push(actions(
            "International management",
            vec![act(&label, "apply_nation")
                .arg("nation", pick)
                .confirm("Apply to dual-manage this national team alongside your club?")],
        ));
    }
    let team = intl.teams.get(pick).cloned().unwrap_or_default();
    let n = world.nations.iter().find(|n| n.code == pick);
    let mut rows = vec![
        fact("Confederation", format!("{} ({})", confed_body(&def.confed), def.confed)),
        fact("World ranking", format!("{} ({} points)", intl.rank_of(pick), team.points.round() as i32)),
        fact(
            "Record",
            format!("Played {}, won {}, drawn {}, lost {}, goals {}-{}", team.played, team.won, team.drawn, team.lost, team.goals_for, team.goals_against),
        ),
    ];
    if team.league > 0 {
        rows.push(fact("Euro Nations Series", format!("League {}", league_letter(team.league))));
    }
    if !def.nickname.is_empty() {
        rows.push(fact("Nickname", def.nickname.clone()));
    }
    rows.push(fact("Home ground", super::comps::home_venue(world, pick)));
    if n.is_none_or(|n| n.record.profile.national_stadium.is_empty()) && def.shadow {
        rows.push(fact("Leagues", "No league in this world: its players play abroad."));
    }
    let (shirt, trim) = data::colours(pick);
    let badge = pages::Card {
        title: format!("{} national team", def.confed),
        value: nation_name(world, pick),
        detail: if def.nickname.is_empty() { confed_body(&def.confed).to_string() } else { def.nickname.clone() },
        nation: Some(pick.to_string()),
        colours: Some([shirt, trim]),
        ..Default::default()
    };
    out.push(pages::cards("", vec![badge]));
    out.push(facts("", rows));
    if let Some(c) = coach(world, pick) {
        out.push(ptable(
            "Head coach",
            &["Name", "Nationality", "Age"],
            vec![row(vec![wcell(world, career, Who::Staff(c.id)), ncell(world, &c.person.nationality), cell(world.age(&c.person).to_string())])],
            "",
        ));
    }
    // Honours.
    let honours: Vec<Row> = intl
        .editions
        .iter()
        .filter(|e| e.winner.as_deref() == Some(pick) || e.runner_up.as_deref() == Some(pick))
        .map(|e| row(vec![pages::icompcell(e.name.clone(), &e.key), cell(if e.winner.as_deref() == Some(pick) { "Winners" } else { "Runners-up" })]))
        .collect();
    if !honours.is_empty() {
        out.push(ptable("Honours", &["Competition", "Finish"], honours, ""));
    }
    // The squad: the latest named, or who the coach would pick now.
    let squad = team.squad.clone();
    let title = match team.squad_for {
        Some(d) if d >= career.date => format!("Squad (until {})", day(d)),
        Some(_) => "Last squad".to_string(),
        None => "Squad".to_string(),
    };
    let rows: Vec<Row> = squad
        .iter()
        .filter_map(|id| world.player(*id))
        .map(|p| {
            let club = p.club_id.map(|c| pages::ccell(world, c)).unwrap_or_else(|| cell("Free agent"));
            row(vec![
                cell(format!("{:?}", p.position)),
                pcell(world, p.id),
                cell(world.age(&p.person).to_string()),
                club,
                cell(p.caps.to_string()),
                cell(p.record.international_goals.to_string()),
            ])
        })
        .collect();
    out.push(ptable(
        &title,
        &["Pos", "Player", "Age", "Club", "Caps", "Goals"],
        rows,
        "No squad named yet: the head coach names one ten days before each window.",
    ));
    let mut upcoming: Vec<&IntlFixture> = intl.fixtures.iter().filter(|f| (f.home == pick || f.away == pick) && f.result.is_none()).collect();
    upcoming.sort_by_key(|f| f.date);
    upcoming.truncate(10);
    out.push(fixtures_table(world, intl, "Coming up", &upcoming, true, "Nothing scheduled yet."));
    let mut past: Vec<&IntlFixture> = intl.fixtures.iter().filter(|f| (f.home == pick || f.away == pick) && f.result.is_some()).collect();
    past.sort_by_key(|f| std::cmp::Reverse(f.date));
    past.truncate(20);
    out.push(fixtures_table(world, intl, "Results", &past, true, "No matches yet."));
    out
}

fn ranking(world: &World, intl: &Intl) -> Vec<Block> {
    let rows = intl
        .ranked()
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let t = &intl.teams[c];
            row(vec![cell((i + 1).to_string()), ncell(world, c), cell(confed_of(c)), cell((t.points.round() as i32).to_string()), cell(t.played.to_string())])
        })
        .collect();
    vec![
        note("Every national team, by ranking points. Teams gain points for beating teams ranked above them, more in competitive matches and most at the finals; a knockout defeat costs nothing."),
        ptable("World ranking", &["", "Team", "Confederation", "Points", "Played"], rows, ""),
    ]
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "spare" => {
            if !career.seat.at_club() {
                return Err("Only his club can ask.".into());
            }
            let id = pages::arg_id(args, "player")?;
            if world.player(id).is_none_or(|p| p.club_id != Some(career.club_id)) {
                return Err("He is not one of your players.".into());
            }
            play::ask_to_spare(world, career, id)
        }
        "apply_nation" => {
            let code = args.get("nation").and_then(|v| v.as_str()).ok_or("Missing nation code.")?.to_string();
            let nation_name = world.nations.iter().find(|n| n.code == code).map(|n| n.name.clone()).unwrap_or_else(|| code.clone());
            let pts = career.intl.teams.get(&code).map(|t| t.points).unwrap_or(1400.0);
            let club_rep = world.club(career.club_id).map(|c| c.reputation).unwrap_or(50);
            let needed = if pts >= 1850.0 { 72 } else if pts >= 1650.0 { 55 } else { 35 };
            if club_rep < needed && career.history.len() < 2 {
                return Err(format!(
                    "The {} FA thanked you for your interest, but wants a manager with higher standing (reputation {needed}+ or more seasons).",
                    nation_name
                ));
            }
            career.intl.user_nation = Some(code.clone());
            crate::career::news::club_story(
                world,
                career,
                crate::career::news::Category::Club,
                &format!("Dual role: {} appoint new national team boss", nation_name),
                &format!("The {} FA have appointed you to manage the national side alongside your club duties.", nation_name),
                4,
            );
            Ok(format!("Appointed head coach of {} (dual-managing alongside your club).", nation_name))
        }
        "resign_nation" => {
            if let Some(code) = career.intl.user_nation.take() {
                let nation_name = world.nations.iter().find(|n| n.code == code).map(|n| n.name.clone()).unwrap_or(code);
                Ok(format!("You have stepped down as head coach of {}.", nation_name))
            } else {
                Err("You are not currently managing a national team.".into())
            }
        }
        _ => Err("Unknown command.".into()),
    }
}
