//! The Youth Competitions page: the club's youth leagues, every youth
//! competition in the world, national youth tournaments and honours.

use serde_json::Value;

use super::national::{self, Edition};
use super::{CompState, Youth, YFixture};
use crate::career::intl::play::nation_name;
use crate::career::pages::{act, actions, ccell, cell, fact, facts, ncell, note, pcell, row, select, tab, table, Block, Page, Row, Tab};
use crate::career::Career;
use crate::model::{Id, World};

/// The page's tabs for the real competitions, opening on the one asked for.
pub fn tabs(world: &World, career: &Career, args: &Value) -> Vec<Tab> {
    let comp = args.get("comp").and_then(|v| v.as_str()).and_then(|s| s.parse::<Id>().ok());
    let edition = args.get("edition").and_then(|v| v.as_str()).unwrap_or("");
    let mut tabs = Vec::new();
    if career.youth.year == career.season.year && !career.youth.comps.is_empty() {
        tabs.push(tab("mine", "My youth leagues", mine(world, career)));
        tabs.push(tab("all", "All competitions", all(world, career, comp)));
    }
    if national::running(career) {
        tabs.push(tab("intl", "Youth internationals", internationals(world, career, edition)));
    }
    if let Some(blocks) = crate::career::bteams::tab_blocks(world, career) {
        tabs.push(tab("bteam", "B team", blocks));
    }
    if !career.youth.honours.is_empty() || !career.youth.national.honours.is_empty() {
        tabs.push(tab("roll", "Roll of honour", roll(world, career)));
    }
    let open = if comp.is_some() {
        "all"
    } else if !edition.is_empty() {
        "intl"
    } else {
        ""
    };
    if let Some(i) = tabs.iter().position(|t| t.key == open) {
        let t = tabs.remove(i);
        tabs.insert(0, t);
    }
    tabs
}

fn score(f: &YFixture) -> String {
    match &f.result {
        Some(r) => {
            let mut s = format!("{}-{}", r.home, r.away);
            if let Some((h, a)) = r.penalties {
                s.push_str(&format!(" ({h}-{a} pens)"));
            }
            s
        }
        None => "v".into(),
    }
}

fn side(world: &World, club: Id, c: &CompState) -> crate::career::pages::Cell {
    let mut x = ccell(world, club);
    x.text = super::side_name(world, club, &c.age);
    x
}

fn table_block(world: &World, career: &Career, c: &CompState, g: usize, highlight: Id) -> Block {
    let (name, _) = &c.groups[g];
    let title = if name.is_empty() { format!("{} table", c.name) } else { format!("{} {name}", c.name) };
    let rows: Vec<Row> = career
        .youth
        .table(c.id, g as u8)
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut x = row(vec![
                cell((i + 1).to_string()),
                side(world, r.club_id, c),
                cell(r.played.to_string()),
                cell(r.won.to_string()),
                cell(r.drawn.to_string()),
                cell(r.lost.to_string()),
                cell(format!("{}-{}", r.goals_for, r.goals_against)),
                cell(format!("{:+}", r.gd())),
                cell(r.points.to_string()),
            ]);
            if r.club_id == highlight {
                x.tone = "good".into();
            } else if c.playoff > 0 && c.groups.len() == 1 && i < usize::from(c.playoff) {
                x.tone = "ok".into();
            }
            x
        })
        .collect();
    table(&title, &["#", "Team", "P", "W", "D", "L", "Goals", "GD", "Pts"], rows, "No matches yet.")
}

fn fixture_rows(world: &World, career: &Career, list: &[&YFixture]) -> Vec<Row> {
    list.iter()
        .map(|f| {
            let c = career.youth.comp(f.comp);
            let stage = c.and_then(|c| c.rounds.iter().find(|r| r.key == f.stage)).map(|r| r.name.clone()).unwrap_or_else(|| format!("Matchday {}", f.round + 1));
            let age = c.map(|c| c.age.clone()).unwrap_or_default();
            let (mut h, mut a) = (ccell(world, f.home), ccell(world, f.away));
            h.text = super::side_name(world, f.home, &age);
            a.text = super::side_name(world, f.away, &age);
            row(vec![cell(f.date.to_string()), cell(c.map(|c| c.name.clone()).unwrap_or_default()), cell(stage), h, cell(score(f)), a])
        })
        .collect()
}

fn mine(world: &World, career: &Career) -> Vec<Block> {
    let club = career.club_id;
    let y = &career.youth;
    let comps = y.comps_of(club, "");
    let mut out = Vec::new();
    if comps.is_empty() {
        out.push(note("Our youth sides are not in any youth competition this season."));
    }
    for c in &comps {
        let status = match c.stage.as_str() {
            "done" => format!("Finished. Winners: {}", c.winner.map(|w| super::side_name(world, w, &c.age)).unwrap_or_default()),
            "knockout" => format!("Knockouts: {}", c.rounds.last().map(|r| r.name.clone()).unwrap_or_default()),
            "path" => "League phase and domestic champions path".into(),
            _ => "League phase".into(),
        };
        let fmt = format_text(world, c);
        out.push(facts(&c.name, vec![fact("Age group", c.age.to_ascii_uppercase()), fact("Format", fmt), fact("Now", status)]));
        if let Some(g) = c.groups.iter().position(|(_, g)| g.contains(&club)) {
            out.push(table_block(world, career, c, g, club));
        }
    }
    let mut next: Vec<&YFixture> = y.fixtures.iter().filter(|f| f.result.is_none() && (f.home == club || f.away == club)).collect();
    next.sort_by_key(|f| (f.date, f.id));
    next.truncate(8);
    out.push(table("Next youth matches", &["Date", "Competition", "Round", "Home", "", "Away"], fixture_rows(world, career, &next), "No youth matches to come."));
    let mut last: Vec<&YFixture> = y.fixtures.iter().filter(|f| f.result.is_some() && (f.home == club || f.away == club)).collect();
    last.sort_by_key(|f| std::cmp::Reverse((f.date, f.id)));
    last.truncate(10);
    out.push(table("Recent youth results", &["Date", "Competition", "Round", "Home", "", "Away"], fixture_rows(world, career, &last), "No youth matches played yet."));
    // Our players' youth numbers this season.
    let mut lines: Vec<(Id, Id, &crate::career::StatLine)> =
        y.stats.iter().flat_map(|(comp, m)| m.iter().filter(|(_, s)| s.club_id == club).map(move |(p, s)| (*comp, *p, s))).collect();
    lines.sort_by(|a, b| b.2.minutes.cmp(&a.2.minutes));
    let rows: Vec<Row> = lines
        .iter()
        .take(40)
        .map(|(comp, p, s)| {
            let avg = if s.apps > 0 { format!("{:.2}", s.rating_sum / f32::from(s.apps)) } else { "-".into() };
            let mut name = pcell(world, *p);
            if y.is_trialist(*p) {
                name.text.push_str(" (trialist)");
            }
            row(vec![
                name,
                cell(y.comp(*comp).map(|c| c.name.clone()).unwrap_or_default()),
                cell(s.apps.to_string()),
                cell(s.minutes.to_string()),
                cell(s.goals.to_string()),
                cell(s.assists.to_string()),
                cell(avg),
            ])
        })
        .collect();
    out.push(table("Our players in youth competitions", &["Player", "Competition", "Apps", "Minutes", "Goals", "Assists", "Rating"], rows, "Nobody has played yet."));
    out
}

fn format_text(world: &World, c: &CompState) -> String {
    let _ = world;
    if c.style == "uefa_youth_league" {
        return "Champions League path (six-match league phase, top 22 through) and domestic champions path (three two-legged rounds, ten through), then single-match knockouts and a final four".into();
    }
    let teams: usize = c.groups.iter().map(|g| g.1.len()).sum();
    let mut s = if c.groups.len() > 1 {
        format!("{} regional groups ({} teams)", c.groups.len(), teams)
    } else {
        format!("One league of {teams}")
    };
    match c.playoff {
        0 => {}
        1 if c.groups.len() == 2 => s.push_str(", group winners meet in the national final"),
        n => s.push_str(&format!(", top {n} into single-match play-offs")),
    }
    s
}

fn all(world: &World, career: &Career, pick: Option<Id>) -> Vec<Block> {
    let y: &Youth = &career.youth;
    let mut sorted: Vec<&CompState> = y.comps.iter().collect();
    sorted.sort_by(|a, b| a.nation.cmp(&b.nation).then(a.name.cmp(&b.name)));
    let options: Vec<(String, String)> = sorted.iter().map(|c| (c.id.to_string(), format!("{} ({})", c.name, nation_name(world, &c.nation)))).collect();
    let current = pick.or_else(|| y.comps_of(career.club_id, "").first().map(|c| c.id)).or_else(|| sorted.first().map(|c| c.id));
    let mut out = vec![actions("", vec![act("Open", "show").input(select("comp", "Competition", options, &current.map(|c| c.to_string()).unwrap_or_default())).primary()])];
    let Some(c) = current.and_then(|id| y.comp(id)) else { return out };
    out.push(facts(&c.name, vec![fact("Nation", nation_name(world, &c.nation)), fact("Age group", c.age.to_ascii_uppercase()), fact("Format", format_text(world, c))]));
    if let Some(w) = c.winner {
        out.push(note(format!("Champions: {}", super::side_name(world, w, &c.age))));
    }
    for g in 0..c.groups.len() {
        out.push(table_block(world, career, c, g, career.club_id));
    }
    for r in c.rounds.iter().rev() {
        let list: Vec<&YFixture> = y.fixtures.iter().filter(|f| f.comp == c.id && f.stage == r.key).collect();
        out.push(table(&r.name, &["Date", "Competition", "Round", "Home", "", "Away"], fixture_rows(world, career, &list), ""));
    }
    // Top scorers.
    let mut scorers: Vec<(&Id, &crate::career::StatLine)> = y.stats.get(&c.id).map(|m| m.iter().filter(|(_, s)| s.goals > 0).collect()).unwrap_or_default();
    scorers.sort_by(|a, b| b.1.goals.cmp(&a.1.goals).then(a.1.apps.cmp(&b.1.apps)));
    let rows: Vec<Row> = scorers.iter().take(15).map(|(p, s)| row(vec![pcell(world, **p), ccell(world, s.club_id), cell(s.goals.to_string()), cell(s.apps.to_string())])).collect();
    out.push(table("Top scorers", &["Player", "Club", "Goals", "Apps"], rows, "No goals yet."));
    out
}

fn ed_stage(e: &Edition) -> String {
    match e.stage.as_str() {
        "qual" => "Qualifying".into(),
        "q1" => "Qualifying round".into(),
        "elite" => "Elite round".into(),
        "finals" => "Finals: group stage".into(),
        "ko" => format!("Finals: {}", e.rounds.last().map(|r| r.name.clone()).unwrap_or_default()),
        "done" => format!("Won by {}", e.winner.clone().unwrap_or_default()),
        _ => String::new(),
    }
}

fn internationals(world: &World, career: &Career, pick: &str) -> Vec<Block> {
    let n = &career.youth.national;
    let mut eds: Vec<&Edition> = n.editions.iter().collect();
    eds.sort_by(|a, b| b.year.cmp(&a.year).then(a.comp.cmp(&b.comp)));
    let options: Vec<(String, String)> = eds.iter().map(|e| (e.key.clone(), e.name.clone())).collect();
    let current = if pick.is_empty() { eds.iter().find(|e| e.stage != "done").or(eds.first()).map(|e| e.key.clone()).unwrap_or_default() } else { pick.to_string() };
    let mut out = vec![actions("", vec![act("Open", "show").input(select("edition", "Tournament", options, &current)).primary()])];
    // Our players' youth caps.
    let club = career.club_id;
    let mut caps: Vec<(Id, u16, u16)> = world.squad(club).filter(|p| p.record.youth_caps > 0).map(|p| (p.id, p.record.youth_caps, p.record.youth_goals)).collect();
    caps.sort_by(|a, b| b.1.cmp(&a.1));
    let rows: Vec<Row> = caps
        .iter()
        .take(20)
        .map(|(id, c, g)| row(vec![pcell(world, *id), ncell(world, &world.player(*id).map(|p| p.person.nationality.clone()).unwrap_or_default()), cell(c.to_string()), cell(g.to_string())]))
        .collect();
    let Some(e) = n.editions.iter().find(|e| e.key == current) else {
        out.push(table("Our youth internationals", &["Player", "Nation", "Youth caps", "Goals"], rows, "None of our players has a youth cap."));
        return out;
    };
    let hosts: Vec<String> = e.hosts.iter().map(|h| nation_name(world, h)).collect();
    out.push(facts(&e.name, vec![fact("Hosts", hosts.join(", ")), fact("Finals", format!("{} teams", e.size)), fact("Now", ed_stage(e))]));
    let mut groups: Vec<usize> = (0..e.groups.len()).collect();
    groups.reverse();
    for g in groups {
        let grp = &e.groups[g];
        let rows: Vec<Row> = national::table(career, &e.key, g)
            .iter()
            .enumerate()
            .map(|(i, r)| row(vec![cell((i + 1).to_string()), ncell(world, &r.code), cell(r.played.to_string()), cell(format!("{}-{}", r.gf, r.ga)), cell(r.points.to_string())]))
            .collect();
        out.push(table(&grp.name, &["#", "Team", "P", "Goals", "Pts"], rows, ""));
    }
    for r in e.rounds.iter().rev() {
        let rows: Vec<Row> = n
            .fixtures
            .iter()
            .filter(|f| f.edition == e.key && f.stage == r.key)
            .map(|f| {
                let s = f.result.as_ref().map(|r| {
                    let mut s = format!("{}-{}", r.home, r.away);
                    if let Some((h, a)) = r.penalties {
                        s.push_str(&format!(" ({h}-{a} pens)"));
                    }
                    s
                });
                row(vec![cell(f.date.to_string()), ncell(world, &f.home), cell(s.unwrap_or_else(|| "v".into())), ncell(world, &f.away)])
            })
            .collect();
        out.push(table(&r.name, &["Date", "Home", "", "Away"], rows, ""));
    }
    if !e.qualified.is_empty() {
        let rows: Vec<Row> = e.qualified.iter().map(|c| row(vec![ncell(world, c), cell(e.routes.get(c).cloned().unwrap_or_default())])).collect();
        out.push(table("Finalists", &["Team", "How"], rows, ""));
    }
    out.push(table("Our youth internationals", &["Player", "Nation", "Youth caps", "Goals"], rows, "None of our players has a youth cap."));
    out
}

fn roll(world: &World, career: &Career) -> Vec<Block> {
    let rows: Vec<Row> = career
        .youth
        .honours
        .iter()
        .rev()
        .take(150)
        .map(|h| {
            let age = career.youth.comp(h.competition).map(|c| c.age.clone()).unwrap_or_default();
            let mut w = ccell(world, h.winner);
            w.text = super::side_name(world, h.winner, &age);
            row(vec![cell(h.year.to_string()), cell(h.name.clone()), w, cell(h.runner_up.map(|r| super::side_name(world, r, &age)).unwrap_or_default())])
        })
        .collect();
    let intl: Vec<Row> = career
        .youth
        .national
        .honours
        .iter()
        .rev()
        .map(|h| row(vec![cell(h.name.clone()), ncell(world, &h.winner), cell(h.runner_up.as_ref().map(|r| nation_name(world, r)).unwrap_or_default())]))
        .collect();
    vec![
        table("Youth competition winners", &["Season", "Competition", "Winners", "Runners-up"], rows, "No winners yet."),
        table("Youth international winners", &["Tournament", "Winners", "Runners-up"], intl, "No tournaments finished yet."),
    ]
}

/// The whole page, for callers outside the academy page.
pub fn page(world: &World, career: &Career, args: &Value) -> Page {
    Page { title: "Youth Competitions".into(), tabs: tabs(world, career, args), ..Default::default() }
}
