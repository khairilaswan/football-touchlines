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

// ============================================================================
// Structured Broadcast V4 Hub View
// ============================================================================

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthTableRowView {
    pub position: u16,
    pub club_id: Id,
    pub team: String,
    pub kit: crate::career::view::KitView,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub gd: i32,
    pub points: u16,
    pub form: Vec<char>,
    pub is_mine: bool,
    pub in_playoff: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthGroupTableView {
    pub name: String,
    pub rows: Vec<YouthTableRowView>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthFixtureView {
    pub id: u32,
    pub date: String,
    pub round: u16,
    pub stage: String,
    pub round_label: String,
    pub group: u8,
    pub home_id: Id,
    pub home_name: String,
    pub home_kit: crate::career::view::KitView,
    pub away_id: Id,
    pub away_name: String,
    pub away_kit: crate::career::view::KitView,
    pub home_goals: Option<u8>,
    pub away_goals: Option<u8>,
    pub penalties: Option<(u8, u8)>,
    pub extra_time: bool,
    pub involves_mine: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthStatLeaderView {
    pub player_id: Id,
    pub player_name: String,
    pub club_id: Id,
    pub club_name: String,
    pub position: String,
    pub age: u32,
    pub apps: u16,
    pub minutes: u32,
    pub goals: u16,
    pub assists: u16,
    pub avg_rating: Option<f32>,
    pub is_mine: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthOurPlayerView {
    pub player_id: Id,
    pub player_name: String,
    pub position: String,
    pub age: u32,
    pub comp_id: Id,
    pub comp_name: String,
    pub apps: u16,
    pub minutes: u32,
    pub goals: u16,
    pub assists: u16,
    pub avg_rating: Option<f32>,
    pub trialist: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthKoRoundView {
    pub key: String,
    pub name: String,
    pub fixtures: Vec<YouthFixtureView>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthCompDetailView {
    pub id: Id,
    pub name: String,
    pub age: String,
    pub tier: String,
    pub nation: String,
    pub nation_name: String,
    pub format_text: String,
    pub stage: String,
    pub stage_label: String,
    pub playoff: u8,
    pub is_mine: bool,
    pub winner_name: Option<String>,
    pub groups: Vec<YouthGroupTableView>,
    pub fixtures: Vec<YouthFixtureView>,
    pub knockouts: Vec<YouthKoRoundView>,
    pub top_scorers: Vec<YouthStatLeaderView>,
    pub top_assists: Vec<YouthStatLeaderView>,
    pub top_ratings: Vec<YouthStatLeaderView>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthIntlGroupRowView {
    pub position: u16,
    pub code: String,
    pub name: String,
    pub played: u16,
    pub gf: u16,
    pub ga: u16,
    pub points: u16,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthIntlGroupView {
    pub name: String,
    pub rows: Vec<YouthIntlGroupRowView>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthIntlMatchView {
    pub date: String,
    pub stage: String,
    pub home_code: String,
    pub home_name: String,
    pub away_code: String,
    pub away_name: String,
    pub score: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthIntlEditionView {
    pub key: String,
    pub name: String,
    pub year: i32,
    pub stage_label: String,
    pub hosts: String,
    pub size: usize,
    pub winner: Option<String>,
    pub groups: Vec<YouthIntlGroupView>,
    pub matches: Vec<YouthIntlMatchView>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthCapView {
    pub player_id: Id,
    pub player_name: String,
    pub nation: String,
    pub nation_name: String,
    pub caps: u16,
    pub goals: u16,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthHonourView {
    pub year: i32,
    pub comp_id: Id,
    pub competition: String,
    pub winner_id: Id,
    pub winner: String,
    pub runner_up: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthIntlHonourView {
    pub year: i32,
    pub tournament: String,
    pub winner_code: String,
    pub winner: String,
    pub runner_up: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct YouthCompsHubView {
    pub my_club_id: Id,
    pub my_club_name: String,
    pub season: i32,
    pub comps: Vec<YouthCompDetailView>,
    pub our_players: Vec<YouthOurPlayerView>,
    pub internationals: Vec<YouthIntlEditionView>,
    pub our_youth_caps: Vec<YouthCapView>,
    pub club_honours: Vec<YouthHonourView>,
    pub intl_honours: Vec<YouthIntlHonourView>,
}

fn club_form_in(fixtures: &[&YFixture], club_id: Id) -> Vec<char> {
    let mut played: Vec<&YFixture> = fixtures
        .iter()
        .copied()
        .filter(|f| f.result.is_some() && (f.home == club_id || f.away == club_id))
        .collect();
    played.sort_by_key(|f| (f.date, f.id));
    let start = played.len().saturating_sub(5);
    played[start..]
        .iter()
        .filter_map(|f| {
            let r = f.result.as_ref()?;
            let (gf, ga) = if f.home == club_id { (r.home, r.away) } else { (r.away, r.home) };
            Some(match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => 'W',
                std::cmp::Ordering::Equal => 'D',
                std::cmp::Ordering::Less => 'L',
            })
        })
        .collect()
}

fn build_fixture_view(world: &World, c: &CompState, f: &YFixture, my_club: Id) -> YouthFixtureView {
    let round_label = c
        .rounds
        .iter()
        .find(|r| r.key == f.stage)
        .map(|r| r.name.clone())
        .unwrap_or_else(|| format!("Matchday {}", f.round + 1));
    YouthFixtureView {
        id: f.id,
        date: f.date.to_string(),
        round: f.round + 1,
        stage: f.stage.clone(),
        round_label,
        group: f.group,
        home_id: f.home,
        home_name: super::side_name(world, f.home, &c.age),
        home_kit: crate::career::view::kit(world, f.home, false),
        away_id: f.away,
        away_name: super::side_name(world, f.away, &c.age),
        away_kit: crate::career::view::kit(world, f.away, false),
        home_goals: f.result.as_ref().map(|r| r.home),
        away_goals: f.result.as_ref().map(|r| r.away),
        penalties: f.result.as_ref().and_then(|r| r.penalties),
        extra_time: f.result.as_ref().is_some_and(|r| r.extra_time),
        involves_mine: f.home == my_club || f.away == my_club,
    }
}

/// Builds the full Broadcast V4 Youth Competitions Hub view.
pub fn hub_view(world: &World, career: &Career) -> YouthCompsHubView {
    let my_club = career.club_id;
    let my_club_name = world.club(my_club).map(|c| c.name.clone()).unwrap_or_default();
    let y = &career.youth;
    let mut comps_out = Vec::new();

    let mut ordered_comps: Vec<&CompState> = y.comps.iter().collect();
    ordered_comps.sort_by(|a, b| {
        let a_mine = a.groups.iter().any(|(_, g)| g.contains(&my_club))
            || a.rounds.iter().any(|r| r.ties.iter().any(|t| t.0 == my_club || t.1 == my_club))
            || a.path.contains(&my_club);
        let b_mine = b.groups.iter().any(|(_, g)| g.contains(&my_club))
            || b.rounds.iter().any(|r| r.ties.iter().any(|t| t.0 == my_club || t.1 == my_club))
            || b.path.contains(&my_club);
        b_mine.cmp(&a_mine).then(a.nation.cmp(&b.nation)).then(a.name.cmp(&b.name))
    });

    for c in ordered_comps {
        let is_mine = c.groups.iter().any(|(_, g)| g.contains(&my_club))
            || c.rounds.iter().any(|r| r.ties.iter().any(|t| t.0 == my_club || t.1 == my_club))
            || c.path.contains(&my_club);

        let comp_fixtures: Vec<&YFixture> = y.fixtures.iter().filter(|f| f.comp == c.id).collect();
        let league_fixtures: Vec<&YFixture> = comp_fixtures.iter().copied().filter(|f| f.stage == "league").collect();

        let mut groups = Vec::new();
        for (g_idx, (g_name, _)) in c.groups.iter().enumerate() {
            let group_fix: Vec<&YFixture> = league_fixtures.iter().copied().filter(|f| f.group == g_idx as u8).collect();
            let table_rows = y.table(c.id, g_idx as u8);
            let rows = table_rows
                .into_iter()
                .enumerate()
                .map(|(idx, r)| YouthTableRowView {
                    position: idx as u16 + 1,
                    club_id: r.club_id,
                    team: super::side_name(world, r.club_id, &c.age),
                    kit: crate::career::view::kit(world, r.club_id, false),
                    played: r.played,
                    won: r.won,
                    drawn: r.drawn,
                    lost: r.lost,
                    goals_for: r.goals_for,
                    goals_against: r.goals_against,
                    gd: r.gd(),
                    points: r.points,
                    form: club_form_in(&group_fix, r.club_id),
                    is_mine: r.club_id == my_club,
                    in_playoff: c.playoff > 0 && idx < usize::from(c.playoff),
                })
                .collect();
            groups.push(YouthGroupTableView {
                name: if g_name.is_empty() { c.name.clone() } else { g_name.clone() },
                rows,
            });
        }

        let mut sorted_fix: Vec<&YFixture> = comp_fixtures.clone();
        sorted_fix.sort_by_key(|f| (f.date, f.id));
        let fixtures: Vec<YouthFixtureView> = sorted_fix.iter().map(|f| build_fixture_view(world, c, f, my_club)).collect();

        let knockouts: Vec<YouthKoRoundView> = c
            .rounds
            .iter()
            .rev()
            .map(|r| {
                let mut rf: Vec<&YFixture> = comp_fixtures.iter().copied().filter(|f| f.stage == r.key).collect();
                rf.sort_by_key(|f| (f.date, f.id));
                YouthKoRoundView {
                    key: r.key.clone(),
                    name: r.name.clone(),
                    fixtures: rf.into_iter().map(|f| build_fixture_view(world, c, f, my_club)).collect(),
                }
            })
            .collect();

        // Leaders: top scorers, top assists, best average ratings
        let mut all_stats: Vec<YouthStatLeaderView> = y
            .stats
            .get(&c.id)
            .map(|m| {
                m.iter()
                    .filter(|(_, s)| s.apps > 0)
                    .map(|(pid, s)| {
                        let pl = world.player(*pid);
                        YouthStatLeaderView {
                            player_id: *pid,
                            player_name: career.player_name(world, *pid),
                            club_id: s.club_id,
                            club_name: super::side_name(world, s.club_id, &c.age),
                            position: pl.map(|p| format!("{:?}", p.position)).unwrap_or_default(),
                            age: pl.map(|p| world.age(&p.person)).unwrap_or(18),
                            apps: s.apps,
                            minutes: s.minutes,
                            goals: s.goals,
                            assists: s.assists,
                            avg_rating: (s.apps > 0).then(|| s.rating_sum / f32::from(s.apps)),
                            is_mine: s.club_id == my_club,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();

        all_stats.sort_by(|a, b| b.goals.cmp(&a.goals).then(a.apps.cmp(&b.apps)).then(b.assists.cmp(&a.assists)));
        let top_scorers: Vec<YouthStatLeaderView> = all_stats.iter().filter(|s| s.goals > 0).take(15).cloned().collect();

        all_stats.sort_by(|a, b| b.assists.cmp(&a.assists).then(b.goals.cmp(&a.goals)).then(a.apps.cmp(&b.apps)));
        let top_assists: Vec<YouthStatLeaderView> = all_stats.iter().filter(|s| s.assists > 0).take(15).cloned().collect();

        all_stats.sort_by(|a, b| {
            b.avg_rating
                .unwrap_or(0.0)
                .total_cmp(&a.avg_rating.unwrap_or(0.0))
                .then(b.apps.cmp(&a.apps))
        });
        let top_ratings: Vec<YouthStatLeaderView> = all_stats.iter().filter(|s| s.apps >= 2).take(15).cloned().collect();

        let stage_label = match c.stage.as_str() {
            "done" => format!("Finished · Winner: {}", c.winner.map(|w| super::side_name(world, w, &c.age)).unwrap_or_default()),
            "knockout" => format!("Knockouts · {}", c.rounds.last().map(|r| r.name.clone()).unwrap_or_default()),
            "path" => "League phase & champions path".into(),
            "waiting" => "Awaiting draw".into(),
            _ => "League phase".into(),
        };

        comps_out.push(YouthCompDetailView {
            id: c.id,
            name: c.name.clone(),
            age: c.age.to_ascii_uppercase(),
            tier: c.tier.clone(),
            nation: c.nation.clone(),
            nation_name: nation_name(world, &c.nation),
            format_text: format_text(world, c),
            stage: c.stage.clone(),
            stage_label,
            playoff: c.playoff,
            is_mine,
            winner_name: c.winner.map(|w| super::side_name(world, w, &c.age)),
            groups,
            fixtures,
            knockouts,
            top_scorers,
            top_assists,
            top_ratings,
        });
    }

    // Our academy players' stats across all youth competitions
    let mut our_lines: Vec<(Id, Id, &crate::career::StatLine)> = y
        .stats
        .iter()
        .flat_map(|(comp, m)| m.iter().filter(|(_, s)| s.club_id == my_club).map(move |(p, s)| (*comp, *p, s)))
        .collect();
    our_lines.sort_by(|a, b| b.2.minutes.cmp(&a.2.minutes).then(b.2.goals.cmp(&a.2.goals)));
    let our_players: Vec<YouthOurPlayerView> = our_lines
        .into_iter()
        .take(50)
        .map(|(comp_id, pid, s)| {
            let pl = world.player(pid);
            YouthOurPlayerView {
                player_id: pid,
                player_name: career.player_name(world, pid),
                position: pl.map(|p| format!("{:?}", p.position)).unwrap_or_default(),
                age: pl.map(|p| world.age(&p.person)).unwrap_or(18),
                comp_id,
                comp_name: y.comp(comp_id).map(|c| c.name.clone()).unwrap_or_default(),
                apps: s.apps,
                minutes: s.minutes,
                goals: s.goals,
                assists: s.assists,
                avg_rating: (s.apps > 0).then(|| s.rating_sum / f32::from(s.apps)),
                trialist: y.is_trialist(pid),
            }
        })
        .collect();

    // Youth internationals
    let n = &y.national;
    let mut eds: Vec<&Edition> = n.editions.iter().collect();
    eds.sort_by(|a, b| b.year.cmp(&a.year).then(a.comp.cmp(&b.comp)));
    let internationals: Vec<YouthIntlEditionView> = eds
        .into_iter()
        .map(|e| {
            let hosts = e.hosts.iter().map(|h| nation_name(world, h)).collect::<Vec<_>>().join(", ");
            let groups = (0..e.groups.len())
                .rev()
                .map(|g| YouthIntlGroupView {
                    name: e.groups[g].name.clone(),
                    rows: national::table(career, &e.key, g)
                        .into_iter()
                        .enumerate()
                        .map(|(i, r)| YouthIntlGroupRowView {
                            position: i as u16 + 1,
                            code: r.code.clone(),
                            name: nation_name(world, &r.code),
                            played: r.played,
                            gf: r.gf,
                            ga: r.ga,
                            points: r.points,
                        })
                        .collect(),
                })
                .collect();
            let matches: Vec<YouthIntlMatchView> = n
                .fixtures
                .iter()
                .filter(|f| f.edition == e.key)
                .take(40)
                .map(|f| {
                    let s = f
                        .result
                        .as_ref()
                        .map(|r| {
                            let mut txt = format!("{}-{}", r.home, r.away);
                            if let Some((h, a)) = r.penalties {
                                txt.push_str(&format!(" ({h}-{a}p)"));
                            }
                            txt
                        })
                        .unwrap_or_else(|| "v".into());
                    YouthIntlMatchView {
                        date: f.date.to_string(),
                        stage: f.stage.clone(),
                        home_code: f.home.clone(),
                        home_name: nation_name(world, &f.home),
                        away_code: f.away.clone(),
                        away_name: nation_name(world, &f.away),
                        score: s,
                    }
                })
                .collect();
            YouthIntlEditionView {
                key: e.key.clone(),
                name: e.name.clone(),
                year: e.year,
                stage_label: ed_stage(e),
                hosts,
                size: e.size,
                winner: e.winner.as_ref().map(|w| nation_name(world, w)),
                groups,
                matches,
            }
        })
        .collect();

    let mut caps: Vec<(Id, u16, u16)> = world
        .squad(my_club)
        .filter(|p| p.record.youth_caps > 0)
        .map(|p| (p.id, p.record.youth_caps, p.record.youth_goals))
        .collect();
    caps.sort_by(|a, b| b.1.cmp(&a.1));
    let our_youth_caps: Vec<YouthCapView> = caps
        .into_iter()
        .take(24)
        .map(|(pid, c, g)| {
            let nat = world.player(pid).map(|p| p.person.nationality.clone()).unwrap_or_default();
            YouthCapView {
                player_id: pid,
                player_name: career.player_name(world, pid),
                nation: nat.clone(),
                nation_name: nation_name(world, &nat),
                caps: c,
                goals: g,
            }
        })
        .collect();

    let club_honours: Vec<YouthHonourView> = y
        .honours
        .iter()
        .rev()
        .take(100)
        .map(|h| {
            let age = y.comp(h.competition).map(|c| c.age.clone()).unwrap_or_default();
            YouthHonourView {
                year: h.year,
                comp_id: h.competition,
                competition: h.name.clone(),
                winner_id: h.winner,
                winner: super::side_name(world, h.winner, &age),
                runner_up: h.runner_up.map(|r| super::side_name(world, r, &age)).unwrap_or_default(),
            }
        })
        .collect();

    let intl_honours: Vec<YouthIntlHonourView> = y
        .national
        .honours
        .iter()
        .rev()
        .map(|h| YouthIntlHonourView {
            year: h.year,
            tournament: h.name.clone(),
            winner_code: h.winner.clone(),
            winner: nation_name(world, &h.winner),
            runner_up: h.runner_up.as_ref().map(|r| nation_name(world, r)).unwrap_or_default(),
        })
        .collect();

    YouthCompsHubView {
        my_club_id: my_club,
        my_club_name,
        season: y.year,
        comps: comps_out,
        our_players,
        internationals,
        our_youth_caps,
        club_honours,
        intl_honours,
    }
}
