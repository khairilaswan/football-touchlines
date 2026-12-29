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
        tab("job", if intl.job.is_some() { "My national team" } else { "National jobs" }, job_tab(world, career)),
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
    } else if args.get("tab").and_then(|v| v.as_str()) == Some("job") || intl.job.is_some() {
        "job"
    } else {
        ""
    };
    if let Some(i) = tabs.iter().position(|t| t.key == open) {
        let t = tabs.remove(i);
        tabs.insert(0, t);
    }
    Page {
        title: "International".into(),
        intro: "National teams: the international windows, call-ups from your squad, the Euro Nations Series, the Globe Cup and every continent's crown with their qualifying, every national team and the world ranking.".into(),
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
        intl.editions.iter().filter(|e| e.winner.is_some() && (super::crowns::is_finals(&e.key) || e.comp == "ens")).collect();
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
        note("The Euro Nations Series (four leagues, promotion and relegation, Finals Four), the Euro Crown every four years, the Globe Cup two years later, the crowns of Asia, Africa, the Americas, North America and Oceania, and their qualifying. Pick one to see its groups, ties and matches."),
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
        out.push(note("You are this nation's head coach: pick the squad and the tactic under My national team."));
    } else if career.seat.at_club() && !career.sacked && intl.job.is_none() {
        let vacant = intl.vacant.contains_key(pick) || coach(world, pick).is_none();
        let label = if vacant { format!("Apply to manage {}", nation_name(world, pick)) } else { format!("Approach the {} FA", nation_name(world, pick)) };
        let why = super::job::application(world, career, pick).err();
        out.push(actions(
            "International management",
            vec![act(&label, "apply_nation")
                .arg("nation", pick)
                .confirm(if vacant {
                    "Apply to manage this national team alongside your club?"
                } else {
                    "This post has a head coach. Ask the FA to bring you in instead, alongside your club?"
                })
                .tip(why.unwrap_or_default())],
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
            super::job::appoint(world, career, &code)
        }
        "resign_nation" => {
            let name = career.intl.user_nation.as_deref().map(|c| nation_name(world, c)).ok_or("You are not currently managing a national team.")?;
            super::job::leave(world, career, "Resigned", "");
            Ok(format!("You have stepped down as head coach of {name}."))
        }
        "drop" => {
            let id = pages::arg_id(args, "player")?;
            let name = world.player(id).map(|p| p.person.full_name()).unwrap_or_default();
            super::job::drop_player(world, career, id, false)?;
            Ok(format!("{name} is left out of the squad."))
        }
        "callup" => {
            let id = pages::arg_id(args, "player")?;
            super::job::call_up(world, career, id)
        }
        "national_tactic" => {
            let formation = pages::arg_str(args, "formation")?.to_string();
            let style = pages::arg_str(args, "style")?.to_string();
            super::job::set_tactic(career, &formation, &style)
        }
        "national_club_tactic" => super::job::copy_club_tactic(career),
        "national_delegate" => {
            let on = args.get("on").and_then(|v| v.as_bool()).unwrap_or(false);
            super::job::set_delegate(career, on)
        }
        _ => Err("Unknown command.".into()),
    }
}

// ------------------------------------------------------------ the job

fn job_tab(world: &World, career: &Career) -> Vec<Block> {
    use super::job::{self, LEVELS};
    let intl = &career.intl;
    let today = career.date;
    let mut out = Vec::new();
    let Some(j) = intl.job.as_ref() else {
        out.push(note("National head coaches leave after tournaments, and their posts fall vacant for a few weeks. Apply for an open post below, or approach an FA from its page under National teams (it would let its head coach go only for a manager of real standing). You keep your club job."));
        let rows: Vec<Row> = job::vacancies(career)
            .into_iter()
            .map(|(code, since)| {
                let why = job::application(world, career, &code).err();
                row(vec![
                    ncell(world, &code),
                    cell(intl.rank_of(&code).to_string()),
                    cell(day(since)),
                    cell(format!("{}+", job::wanted_for(intl, &code))),
                ])
                .act(act("Apply", "apply_nation").arg("nation", code.clone()).confirm("Apply to manage this national team alongside your club?").off(why))
            })
            .collect();
        out.push(ptable("Vacant national posts", &["Team", "Ranking", "Vacant since", "Reputation wanted"], rows, "No national post is vacant at the moment."));
        past_jobs(world, intl, &mut out);
        coach_news(intl, &mut out);
        return out;
    };
    let code = j.nation.as_str();
    let name = nation_name(world, code);
    let team = intl.teams.get(code).cloned().unwrap_or_default();
    out.push(facts(
        &format!("Head coach of {name}"),
        vec![
            fact("Since", day(j.since)),
            fact("Contract until", day(j.until)),
            fact("The FA's view", format!("{} ({:.0} of 100)", job::confidence_word(j.confidence), j.confidence)).tone(if j.confidence >= 45.0 {
                "good"
            } else if j.confidence >= 30.0 {
                "warn"
            } else {
                "bad"
            }),
            fact("Your record", format!("Played {}, won {}, drawn {}, lost {}", j.played, j.won, j.drawn, j.lost)),
            fact("World ranking", format!("{} ({} points)", intl.rank_of(code), team.points.round() as i32)),
            fact("Matches", if j.delegate { "Your assistant takes them" } else { "You take them" }),
        ],
    ));
    out.push(pages::meter("FA confidence", j.confidence, job::confidence_word(j.confidence)));
    out.push(actions(
        "",
        vec![
            if j.delegate {
                act("Take the matches yourself", "national_delegate").arg("on", false)
            } else {
                act("Let the assistant take the matches", "national_delegate").arg("on", true)
            },
            act(&format!("Show {name}"), "show").arg("nation", code),
            act("Step down", "resign_nation").danger().confirm("Step down as national team head coach? You keep your club job."),
        ],
    ));
    // The squad.
    let open = job::squad_open(career);
    let squad: Vec<&crate::model::Player> = team.squad.iter().filter_map(|id| world.player(*id)).collect();
    let named = team.squad_for.is_some_and(|u| u >= today) && !squad.is_empty();
    if let Some((from, until, size)) = open {
        out.push(note(format!(
            "Your assistant named this squad. Change it until the players meet up on {}: up to {size} players, at least 18 and two goalkeepers. They are away from {} to {}.",
            day(from),
            day(from),
            day(until)
        )));
    } else if named {
        out.push(note("The squad has met up: only an injury changes it now (the doctor sends injured players home and your assistant calls up a replacement)."));
    } else {
        let next = [today.year, today.year + 1].iter().flat_map(|y| super::windows_of(*y)).map(|w| w[0].add_days(-play::ANNOUNCE)).find(|d| *d >= today);
        out.push(note(match next {
            Some(d) => format!("No squad named. Your assistant names the next one on {} (sixteen days before a tournament), and you can change it until the players meet up.", day(d)),
            None => "No squad named.".to_string(),
        }));
    }
    if named {
        let rows: Vec<Row> = squad
            .iter()
            .map(|p| {
                let s = career.players.get(&p.id);
                let fit = s.map(|s| s.injury_days).unwrap_or(0);
                let ban = career.intl.bans_left(p.id).max(s.map(|s| s.global_ban).unwrap_or(0));
                let club = p.club_id.map(|c| pages::ccell(world, c)).unwrap_or_else(|| cell("Free agent"));
                let status = if fit > 0 {
                    cell(format!("Injured ({fit} days)")).tone("bad")
                } else if ban > 0 {
                    cell(format!("Suspended ({ban})")).tone("bad")
                } else {
                    cell("Fit")
                };
                let mut r = row(vec![
                    cell(format!("{:?}", p.position)),
                    pcell(world, p.id),
                    cell(world.age(&p.person).to_string()),
                    club,
                    cell(p.caps.to_string()),
                    cell(p.record.international_goals.to_string()),
                    status,
                ]);
                if open.is_some() {
                    r = r.act(act("Leave out", "drop").arg("player", p.id));
                }
                r
            })
            .collect();
        out.push(ptable(&format!("Squad ({})", squad.len()), &["Pos", "Player", "Age", "Club", "Caps", "Goals", "Fitness"], rows, ""));
    }
    if open.is_some() {
        let opts: Vec<(String, String)> = job::candidates(world, career)
            .into_iter()
            .filter_map(|id| world.player(id))
            .map(|p| {
                let club = p.club_id.and_then(|c| world.club(c)).map(|c| c.short_name.clone()).unwrap_or_else(|| "Free agent".into());
                (p.id.to_string(), format!("{:?} {} ({}, {}, {} caps)", p.position, p.person.full_name(), world.age(&p.person), club, p.caps))
            })
            .collect();
        if let Some(first) = opts.first().map(|o| o.0.clone()) {
            out.push(actions("Call up a player", vec![act("Call up", "callup").input(select("player", "Player", opts, &first)).primary()]));
        }
    }
    // The tactic.
    let t = j.tactic_or_default();
    let style = t.style.clone().unwrap_or_else(|| "Your own".into());
    let forms: Vec<(String, String)> = crate::tactics::FORMATIONS.iter().map(|f| (f.to_string(), f.to_string())).collect();
    let styles: Vec<(String, String)> = crate::tactics::styles::styles().iter().map(|s| (s.name.to_string(), s.name.to_string())).collect();
    out.push(facts("National team tactic", vec![fact("Formation", t.formation.clone()), fact("Style", style.clone())]));
    out.push(actions(
        "",
        vec![
            act("Set tactic", "national_tactic")
                .input(select("formation", "Formation", forms, &t.formation))
                .input(select("style", "Playing style", styles, &style))
                .primary(),
            act("Use my club's tactic", "national_club_tactic").tip("The national team plays the formation, instructions and roles your club plays."),
        ],
    ));
    out.push(note("The best eleven of the squad on the day start, picked for the formation; your assistant makes the substitutions."));
    // Targets and verdicts.
    let rows: Vec<Row> = j
        .targets
        .iter()
        .rev()
        .map(|t| {
            let ed = intl.edition(&t.edition).map(|e| e.name.clone()).unwrap_or_else(|| t.edition.clone());
            let got = t.reached.map(|r| LEVELS[usize::from(r)].to_string()).unwrap_or_else(|| "To come".into());
            row(vec![cell(ed), cell(LEVELS[usize::from(t.aim)]), cell(got)])
        })
        .collect();
    out.push(ptable("The FA's targets", &["Tournament", "Target", "Reached"], rows, "The FA set a target when a tournament's groups are drawn."));
    let rows: Vec<Row> = j.verdicts.iter().rev().take(10).map(|(d, v)| row(vec![cell(day(*d)), cell(v.clone())])).collect();
    out.push(ptable("The FA's verdicts", &["Date", "Verdict"], rows, ""));
    let mut upcoming: Vec<&IntlFixture> = intl.fixtures.iter().filter(|f| (f.home == code || f.away == code) && f.result.is_none()).collect();
    upcoming.sort_by_key(|f| f.date);
    upcoming.truncate(8);
    out.push(fixtures_table(world, intl, "Coming up", &upcoming, true, "Nothing scheduled yet."));
    past_jobs(world, intl, &mut out);
    coach_news(intl, &mut out);
    out
}

fn past_jobs(world: &World, intl: &Intl, out: &mut Vec<Block>) {
    if intl.past.is_empty() {
        return;
    }
    let rows: Vec<Row> = intl
        .past
        .iter()
        .rev()
        .map(|p| row(vec![ncell(world, &p.nation), cell(format!("{} to {}", day(p.from), day(p.to))), cell(p.ended.clone()), cell(format!("{}-{}-{}", p.won, p.drawn, p.lost))]))
        .collect();
    out.push(ptable("Your national jobs", &["Team", "When", "How it ended", "W-D-L"], rows, ""));
}

fn coach_news(intl: &Intl, out: &mut Vec<Block>) {
    let rows: Vec<Row> = intl.coach_news.iter().rev().take(15).map(|(d, t)| row(vec![cell(day(*d)), cell(t.clone())])).collect();
    out.push(ptable("Head coaches coming and going", &["Date", "News"], rows, "No changes yet."));
}
