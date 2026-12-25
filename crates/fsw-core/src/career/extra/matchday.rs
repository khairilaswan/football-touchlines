//! Around the match: the briefing on the next opponent, team talks before
//! and after, a word about the opposing manager, and the cup draws.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, actions, ccell, cell, fact, facts, note, pcell, row, tab, table, Action, Block, Page};
use crate::career::{news, sheets, Career, Fixture, FixtureKind};
use crate::model::{Id, Player, SquadRole, StaffRole, World};
use crate::talk::{relations, Who};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Calm,
    Encourage,
    Demand,
    NoPressure,
    Praise,
    Criticise,
}

impl Tone {
    pub const BEFORE: [Tone; 4] = [Tone::Calm, Tone::Encourage, Tone::Demand, Tone::NoPressure];
    pub const AFTER: [Tone; 4] = [Tone::Praise, Tone::Encourage, Tone::Calm, Tone::Criticise];

    pub fn key(self) -> &'static str {
        match self {
            Tone::Calm => "calm",
            Tone::Encourage => "encourage",
            Tone::Demand => "demand",
            Tone::NoPressure => "no_pressure",
            Tone::Praise => "praise",
            Tone::Criticise => "criticise",
        }
    }

    pub fn parse(s: &str) -> Option<Tone> {
        [Tone::Calm, Tone::Encourage, Tone::Demand, Tone::NoPressure, Tone::Praise, Tone::Criticise].into_iter().find(|t| t.key() == s)
    }

    fn line(self, before: bool) -> &'static str {
        match (self, before) {
            (Tone::Calm, true) => "Stay calm, do your jobs and the result will follow.",
            (Tone::Encourage, true) => "I believe in every one of you. Go and show them what you can do.",
            (Tone::Demand, true) => "I expect a win today. Nothing less will do.",
            (Tone::NoPressure, true) => "There is no pressure on you today. Go out and enjoy it.",
            (Tone::Praise, _) => "That was excellent. You should be proud of that.",
            (Tone::Encourage, false) => "Heads up. There was plenty there to build on.",
            (Tone::Calm, false) => "It is done. We look at it properly on Monday.",
            (Tone::Criticise, _) => "That was nowhere near good enough, and you know it.",
            (Tone::Demand, false) => "I expect more than that.",
            (Tone::NoPressure, false) => "Forget it and move on.",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TalkNote {
    pub fixture: u32,
    pub before: bool,
    pub tone: Tone,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MatchDay {
    /// Fixtures already given a talk before kick-off.
    #[serde(default)]
    pub talked_before: Option<u32>,
    /// The last match played, waiting for a talk afterwards.
    #[serde(default)]
    pub awaiting: Option<u32>,
    #[serde(default)]
    pub log: Vec<TalkNote>,
    /// The fixture the manager has already spoken about the opposing manager.
    #[serde(default)]
    pub spoke_about: Option<u32>,
    /// What was said, to be judged when the match is over: 1 praise, 2 pressure.
    #[serde(default)]
    pub stance: u8,
}

fn can_talk(career: &Career) -> bool {
    career.seat.manager && !career.sacked
}

fn squad(world: &World, career: &Career) -> Vec<Id> {
    world
        .squad(career.club_id)
        .filter(|p| p.squad == SquadRole::Senior && p.loan.as_ref().is_none_or(|l| l.parent_id != career.club_id || p.club_id == Some(career.club_id)))
        .map(|p| p.id)
        .collect()
}

/// How one player takes a talk: -3 to 3.
fn reaction(p: &Player, tone: Tone, before: bool, result: i8, deserved: bool) -> i32 {
    let h = &p.hidden.personality;
    let (pressure, prof, temper, ambition, conf) =
        (i32::from(h.pressure), i32::from(h.professionalism), i32::from(h.temperament), i32::from(h.ambition), i32::from(h.self_confidence));
    if before {
        return match tone {
            Tone::Calm => i32::from(pressure < 45),
            Tone::Encourage => 1,
            Tone::Demand => {
                if pressure >= 60 {
                    2
                } else if pressure < 40 {
                    -2
                } else {
                    0
                }
            }
            Tone::NoPressure => {
                if pressure < 40 {
                    2
                } else if ambition >= 70 {
                    -1
                } else {
                    0
                }
            }
            _ => 0,
        };
    }
    match (tone, result) {
        (Tone::Praise, 1) => {
            if deserved {
                2
            } else {
                1
            }
        }
        (Tone::Praise, 0) => i32::from(deserved),
        (Tone::Praise, _) => {
            if prof >= 60 {
                -2
            } else {
                0
            }
        }
        (Tone::Encourage, -1) => {
            if conf < 50 {
                2
            } else {
                1
            }
        }
        (Tone::Encourage, _) => 1,
        (Tone::Calm, _) => 0,
        (Tone::Criticise, 1) => {
            if deserved {
                -3
            } else {
                -1
            }
        }
        (Tone::Criticise, _) => {
            if deserved {
                // A fair telling-off: professionals take it, hot heads do not.
                if prof >= 60 {
                    1
                } else if temper < 40 {
                    -3
                } else {
                    -1
                }
            } else {
                -2
            }
        }
        _ => 0,
    }
}

fn my_result(career: &Career, f: &Fixture) -> Option<(i8, u8, u8)> {
    let r = f.result.as_ref()?;
    let (gf, ga) = if f.home == career.club_id { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
    Some(((gf as i8 - ga as i8).signum(), gf, ga))
}

/// Whether the result was better than the two clubs' standing suggested.
fn better_than_expected(world: &World, career: &Career, f: &Fixture, result: i8) -> bool {
    let opp = if f.home == career.club_id { f.away } else { f.home };
    let rep = |id: Id| i32::from(world.club(id).map(|c| c.reputation).unwrap_or(40));
    let gap = rep(career.club_id) - rep(opp) + if f.home == career.club_id { 4 } else { -4 };
    match result {
        1 => gap < 12,
        0 => gap < -4,
        _ => false,
    }
}

pub fn talk(world: &World, career: &mut Career, before: bool, tone: Tone) -> Result<String, String> {
    if !can_talk(career) {
        return Err("The manager gives the team talks.".into());
    }
    let (fixture, result, deserved) = if before {
        let f = career.next_fixture().cloned().ok_or("There is no match coming up.")?;
        if f.date != career.date {
            return Err("The team talk before a match is given on the day.".into());
        }
        if career.extra.matchday.talked_before == Some(f.id) {
            return Err("You have already spoken to the players.".into());
        }
        (f, 0, false)
    } else {
        let id = career.extra.matchday.awaiting.ok_or("There is no match to talk about.")?;
        let f = career.fixture(id).cloned().ok_or("That match is gone.")?;
        let (res, _, _) = my_result(career, &f).ok_or("That match has not been played.")?;
        // "Deserved" praise is for a result better than expected; deserved
        // criticism for one that was worse.
        let good = better_than_expected(world, career, &f, res);
        let deserved = match tone {
            Tone::Criticise => !good && res <= 0,
            _ => good || res == 1,
        };
        (f, res, deserved)
    };
    let allowed: &[Tone] = if before { &Tone::BEFORE } else { &Tone::AFTER };
    if !allowed.contains(&tone) {
        return Err("That is not one of the talks.".into());
    }
    let (mut up, mut down) = (Vec::new(), Vec::new());
    for id in squad(world, career) {
        let Some(p) = world.player(id) else { continue };
        let d = reaction(p, tone, before, result, deserved);
        if d != 0 {
            career.talk.shift_mood(id, d);
        }
        crate::career::pds::match_centre_talk(world, career, id, d, before);
        if d >= 2 {
            up.push(p.person.last_name.clone());
        } else if d <= -2 {
            down.push(p.person.last_name.clone());
        }
    }
    let list = |v: &[String]| {
        let n = v.len();
        let mut names = v.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        if n > 4 {
            names.push_str(&format!(" and {} more", n - 4));
        }
        names
    };
    let mut text = format!("\u{201c}{}\u{201d}", tone.line(before));
    if up.is_empty() && down.is_empty() {
        text.push_str(" The players took it in without much reaction.");
    }
    if !up.is_empty() {
        text.push_str(&format!(" Fired up: {}.", list(&up)));
    }
    if !down.is_empty() {
        text.push_str(&format!(" Not happy: {}.", list(&down)));
    }
    if before {
        career.extra.matchday.talked_before = Some(fixture.id);
    } else {
        career.extra.matchday.awaiting = None;
    }
    career.extra.matchday.log.push(TalkNote { fixture: fixture.id, before, tone, text: text.clone() });
    if career.extra.matchday.log.len() > 40 {
        career.extra.matchday.log.remove(0);
    }
    Ok(text)
}

fn manager(world: &World, club: Id) -> Option<&crate::model::Staff> {
    world.club_staff(club).find(|s| s.role == StaffRole::Manager)
}

/// A public word about the opposing manager before the match.
pub fn speak(world: &World, career: &mut Career, stance: u8) -> Result<String, String> {
    if !can_talk(career) {
        return Err("The manager speaks for the team.".into());
    }
    let f = career.next_fixture().cloned().ok_or("There is no match coming up.")?;
    if f.kind == FixtureKind::Friendly {
        return Err("Nobody asks about a friendly.".into());
    }
    if career.extra.matchday.spoke_about == Some(f.id) {
        return Err("You have already had your say about this match.".into());
    }
    let opp = if f.home == career.club_id { f.away } else { f.home };
    let m = manager(world, opp).ok_or("They have no manager at the moment.")?;
    let (mid, name) = (m.id, m.person.full_name());
    let thick = m.personality.resilience >= 55;
    career.extra.matchday.spoke_about = Some(f.id);
    career.extra.matchday.stance = stance;
    let club = world.club(opp).map(|c| c.name.clone()).unwrap_or_default();
    Ok(match stance {
        1 => {
            relations::adjust(career, Who::Staff(mid), Who::User, 2, 3, -1);
            news::club_story(
                world,
                career,
                news::Category::Press,
                &format!("Warm words for {name}"),
                &format!("The manager praised {name} and {club} before the match."),
                30,
            );
            format!("You praised {name}. He will have noticed.")
        }
        2 => {
            relations::adjust(career, Who::Staff(mid), Who::User, -2, 0, 4);
            news::club_story(
                world,
                career,
                news::Category::Press,
                &format!("\u{201c}The pressure is all on {name}\u{201d}"),
                &format!("The manager turned up the heat on {name} and {club} before the match."),
                45,
            );
            if thick {
                format!("You put the pressure on {name}. He does not look like a man who is bothered.")
            } else {
                format!("You put the pressure on {name}. The papers say it has got to him.")
            }
        }
        _ => "You kept to your own team and said nothing about them.".into(),
    })
}

/// Called when the career club's competitive match is over.
pub fn after_match(world: &World, career: &mut Career, f: &Fixture) {
    if f.kind == FixtureKind::Friendly || !career.seat.manager {
        return;
    }
    career.extra.matchday.awaiting = Some(f.id);
    // Mind games are judged on the result.
    if career.extra.matchday.spoke_about == Some(f.id) && career.extra.matchday.stance == 2 {
        if let Some((res, _, _)) = my_result(career, f) {
            let ids = squad(world, career);
            for id in ids {
                career.talk.shift_mood(id, i32::from(res));
            }
            if res < 0 {
                news::club_story(
                    world,
                    career,
                    news::Category::Press,
                    "Words come back to bite",
                    "After the talk before the match, the defeat has not gone unnoticed in the papers.",
                    40,
                );
            }
        }
    }
    career.extra.matchday.stance = 0;
}

/// A talk not given within two days is forgotten.
pub fn daily(career: &mut Career) {
    if let Some(id) = career.extra.matchday.awaiting {
        let stale = career.fixture(id).is_none_or(|f| f.date.days_until(career.date) >= 2);
        if stale {
            career.extra.matchday.awaiting = None;
        }
    }
}

pub fn badge(career: &Career) -> usize {
    usize::from(career.seat.manager && career.extra.matchday.awaiting.is_some())
}

fn form(career: &Career, club: Id) -> String {
    let mut v: Vec<&Fixture> =
        career.season.fixtures.iter().filter(|f| f.kind != FixtureKind::Friendly && f.result.is_some() && (f.home == club || f.away == club)).collect();
    v.sort_by_key(|f| (f.date, f.id));
    v.iter()
        .rev()
        .take(5)
        .rev()
        .map(|f| {
            let r = f.result.as_ref().unwrap();
            let (gf, ga) = if f.home == club { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
            match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => "W",
                std::cmp::Ordering::Equal => "D",
                std::cmp::Ordering::Less => "L",
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn briefing(world: &World, career: &Career) -> Vec<Block> {
    let Some(f) = career.next_fixture() else { return vec![note("There is no match coming up.")] };
    let opp = if f.home == career.club_id { f.away } else { f.home };
    let Some(c) = world.club(opp) else { return vec![note("The opponent is not known yet.")] };
    let standings = career.table(c.competition_id);
    let pos = standings.iter().position(|r| r.club_id == opp);
    let rowt = pos.map(|i| &standings[i]);
    let tactic = career.clubs.get(&opp).map(|cs| cs.tactic.formation.clone()).unwrap_or_default();
    let m = manager(world, opp);
    let mut out = vec![facts(
        &format!("{} ({}), {}", c.name, if f.home == career.club_id { "home" } else { "away" }, f.date),
        vec![
            fact(
                "Competition",
                if f.kind == FixtureKind::Friendly {
                    "Friendly".to_string()
                } else {
                    world.competition(f.competition_id).map(|k| format!("{} {}", k.name, f.round_name)).unwrap_or_default()
                },
            ),
            fact(
                "League position",
                pos.map(|i| {
                    format!("{} in {}", crate::career::ordinal(i as u8 + 1), world.competition(c.competition_id).map(|k| k.name.clone()).unwrap_or_default())
                })
                .unwrap_or_else(|| "-".into()),
            ),
            fact("Form (latest last)", {
                let s = form(career, opp);
                if s.is_empty() {
                    "No matches yet".into()
                } else {
                    s
                }
            }),
            fact("Goals for and against", rowt.map(|r| format!("{} and {} in {} games", r.goals_for, r.goals_against, r.played)).unwrap_or_else(|| "-".into())),
            fact("Manager", m.map(|s| s.person.full_name()).unwrap_or_else(|| "None".into())),
            fact("Usual shape", if tactic.is_empty() { "-".to_string() } else { tactic }),
            fact("Style", m.map(|s| format!("{:?}", s.preferred_style)).unwrap_or_else(|| "-".into())),
        ],
    )];
    // Who to watch, and who is missing.
    let mut players: Vec<&Player> = world.squad(opp).filter(|p| p.squad == SquadRole::Senior).collect();
    players.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    let stats = career.season.stats.get(&c.competition_id);
    let danger: Vec<_> = players
        .iter()
        .take(5)
        .map(|p| {
            let s = stats.and_then(|m| m.get(&p.id));
            row(vec![
                pcell(world, p.id),
                cell(format!("{:?}", p.position)),
                cell(s.map(|s| s.apps.to_string()).unwrap_or_else(|| "0".into())),
                cell(s.map(|s| s.goals.to_string()).unwrap_or_else(|| "0".into())),
                cell(s.map(|s| s.assists.to_string()).unwrap_or_else(|| "0".into())),
                cell(if sheets::available_for_senior(career, p) { "Available" } else { "Out" }).tone(if sheets::available_for_senior(career, p) { "" } else { "good" }),
            ])
        })
        .collect();
    out.push(table("Their best players", &["Player", "Pos", "Games", "Goals", "Assists", "Status"], danger, "No players known."));
    let missing: Vec<String> = players.iter().filter(|p| !sheets::available_for_senior(career, p)).take(8).map(|p| p.person.full_name()).collect();
    out.push(note(if missing.is_empty() {
        "They have nobody injured or suspended.".to_string()
    } else {
        format!("Missing for them: {}.", missing.join(", "))
    }));
    // The last meeting this season.
    let last = career
        .season
        .fixtures
        .iter()
        .filter(|x| x.result.is_some() && ((x.home == opp && x.away == career.club_id) || (x.away == opp && x.home == career.club_id)))
        .max_by_key(|x| x.date);
    if let Some(x) = last {
        let r = x.result.as_ref().unwrap();
        out.push(note(format!(
            "Last meeting ({}): {} {}-{} {}.",
            x.date,
            world.club(x.home).map(|c| c.name.clone()).unwrap_or_default(),
            r.home_goals,
            r.away_goals,
            world.club(x.away).map(|c| c.name.clone()).unwrap_or_default()
        )));
    }
    out
}

fn talk_actions(tones: &[Tone], before: bool, off: Option<String>) -> Vec<Action> {
    tones.iter().map(|t| act(t.line(before), "talk").arg("when", if before { "before" } else { "after" }).arg("tone", t.key()).off(off.clone())).collect()
}

fn draws(world: &World, career: &Career, reveal: usize) -> Vec<Block> {
    // The newest undrawn-then-drawn round of each cup the club is still in.
    let mut out = Vec::new();
    for cup in &career.season.cups {
        let Some(comp) = world.competition(cup.competition_id) else { continue };
        let ties: Vec<&Fixture> = {
            let latest = career
                .season
                .fixtures
                .iter()
                .filter(|f| f.competition_id == cup.competition_id && f.kind == FixtureKind::Cup && f.result.is_none())
                .map(|f| f.round)
                .max();
            career
                .season
                .fixtures
                .iter()
                .filter(|f| f.competition_id == cup.competition_id && f.kind == FixtureKind::Cup && Some(f.round) == latest && f.leg <= 1)
                .collect()
        };
        if ties.is_empty() {
            continue;
        }
        let round = ties[0].round_name.clone();
        let shown = reveal.min(ties.len());
        let rows = ties
            .iter()
            .take(shown)
            .enumerate()
            .map(|(i, f)| {
                let mine = f.home == career.club_id || f.away == career.club_id;
                row(vec![cell((i + 1).to_string()), ccell(world, f.home), cell("v"), ccell(world, f.away), cell(f.date.to_string())]).tone(if mine {
                    "good"
                } else {
                    ""
                })
            })
            .collect();
        out.push(table(
            &format!("{}: {round} ({shown} of {} ties drawn)", comp.name, ties.len()),
            &["Tie", "Home", "", "Away", "Date"],
            rows,
            "Press the button to draw the first tie.",
        ));
        if shown < ties.len() {
            out.push(actions(
                "",
                vec![act("Draw the next tie", "show").arg("reveal", (shown + 1) as i64).primary(), act("Show the whole draw", "show").arg("reveal", 999)],
            ));
        }
    }
    if out.is_empty() {
        out.push(note("No cup draw is waiting. When a round is drawn, the ties appear here one ball at a time."));
    }
    out
}

pub fn page(world: &World, career: &Career, args: &Value) -> Page {
    let md = &career.extra.matchday;
    let next = career.next_fixture();
    let today = next.is_some_and(|f| f.date == career.date);
    let mut talks: Vec<Block> = Vec::new();
    if !career.seat.manager {
        talks.push(note("The manager gives the team talks."));
    } else {
        let off = if !today {
            Some("Given on the day of the match.".to_string())
        } else if next.is_some_and(|f| md.talked_before == Some(f.id)) {
            Some("You have already spoken to the players.".to_string())
        } else {
            None
        };
        talks.push(Block::Question {
            title: "Before the match".into(),
            text: match next {
                Some(f) if today => format!(
                    "The players are in the dressing room before {}. What do you tell them?",
                    world.club(if f.home == career.club_id { f.away } else { f.home }).map(|c| c.name.clone()).unwrap_or_default()
                ),
                Some(f) => format!("The next match is on {}. The talk is given on the day.", f.date),
                None => "There is no match coming up.".into(),
            },
            options: talk_actions(&Tone::BEFORE, true, off),
        });
        match md.awaiting.and_then(|id| career.fixture(id)) {
            Some(f) => {
                let (_, gf, ga) = my_result(career, f).unwrap_or((0, 0, 0));
                talks.push(Block::Question {
                    title: "After the match".into(),
                    text: format!("Full time: {gf}-{ga}. The players are waiting to hear from you."),
                    options: talk_actions(&Tone::AFTER, false, None),
                });
            }
            None => talks.push(note("After each match you have until the end of the next day to speak to the players about it.")),
        }
        let rows = md
            .log
            .iter()
            .rev()
            .take(12)
            .map(|n| {
                let f = career.fixture(n.fixture);
                let opp = f.map(|f| if f.home == career.club_id { f.away } else { f.home });
                row(vec![
                    cell(f.map(|f| f.date.to_string()).unwrap_or_default()),
                    opp.map(|o| ccell(world, o)).unwrap_or_else(|| cell("")),
                    cell(if n.before { "Before" } else { "After" }),
                    cell(n.text.clone()),
                ])
            })
            .collect();
        talks.push(table("Recent talks", &["Date", "Opponent", "When", "What happened"], rows, "No talks given yet."));
        talks.push(note("Each player takes a talk his own way: some need the pressure, some shrink from it; professionals accept fair criticism, hot heads do not. The effect is on morale."));
    }
    let mut mind: Vec<Block> = Vec::new();
    match next.filter(|f| f.kind != FixtureKind::Friendly) {
        Some(f) if career.seat.manager => {
            let opp = if f.home == career.club_id { f.away } else { f.home };
            let name = manager(world, opp).map(|s| s.person.full_name());
            let off = if md.spoke_about == Some(f.id) {
                Some("You have had your say about this match.".to_string())
            } else if name.is_none() {
                Some("They have no manager at the moment.".to_string())
            } else {
                None
            };
            mind.push(Block::Question {
                title: "The opposing manager".into(),
                text: format!(
                    "A reporter asks what you make of {} and {} before the match.",
                    name.clone().unwrap_or_else(|| "their manager".into()),
                    world.club(opp).map(|c| c.name.clone()).unwrap_or_default()
                ),
                options: vec![
                    act("He is doing a fine job there. It will be a hard game.", "speak").arg("stance", 1).off(off.clone()),
                    act("All the pressure is on him. They have to win; we do not.", "speak").arg("stance", 2).off(off.clone()),
                    act("I only talk about my own team.", "speak").arg("stance", 0).off(off),
                ],
            });
            mind.push(note("Praise earns his respect. Pressure makes an enemy of him, lifts your players if you then win and hurts them if you lose."));
        }
        _ => mind.push(note("There is no competitive match coming up to talk about.")),
    }
    let reveal = args.get("reveal").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let tabs = vec![
        tab("briefing", "Opponent briefing", briefing(world, career)),
        tab("talks", "Team talks", talks).badge(badge(career)),
        tab("mind", "Mind games", mind),
        tab("draws", "Cup draws", draws(world, career, reveal)),
    ];
    Page { title: "Match centre".into(), intro: "The next opponent, what you say to the players and the cup draws.".into(), tabs, ..Default::default() }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "talk" => {
            let tone = Tone::parse(pages::arg_str(args, "tone")?).ok_or("Unknown talk.")?;
            talk(world, career, pages::arg_str(args, "when")? == "before", tone)
        }
        "speak" => speak(world, career, pages::arg_i64(args, "stance")?.clamp(0, 2) as u8),
        _ => Err("Unknown match centre command.".into()),
    }
}
