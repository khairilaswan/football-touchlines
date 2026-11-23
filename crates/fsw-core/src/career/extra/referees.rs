//! Referees: who takes charge of the next match, what each referee is
//! like, their numbers this season, the club's record under each one, and
//! what the manager says about them afterwards.
//!
//! How a referee changes a match lives in the engine (fouls, advantage,
//! cards, penalty calls); his style comes from `conditions::style`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::conditions::{self, persona, style};
use crate::career::pages::{act, arg_str, cell, fact, facts, meter, note, row, tab, table, toned, Block, Page};
use crate::career::{market, Career, Fixture, FixtureKind};
use crate::date::Date;
use crate::matchsim::{EventKind, MatchOutcome};
use crate::model::{Id, Referee, World};
use crate::rng::hash_str;

crate::knobs! {
    KNOBS in "referees", group "match", section "Referees";
    /// Chance the league fines a manager for strong public criticism of a referee.
    pub CRITICISE_FINE_CHANCE: f64 = 0.6;
    /// Chance of a warning (no fine) for questioning a referee's decisions.
    pub QUESTION_WARN_CHANCE: f64 = 0.2;
    /// The fine for criticising a referee, by division (top first).
    pub FINE: [i64; 5] = [40_000, 20_000, 8_000, 3_000, 1_000] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
    /// Days after a match the manager can still talk about its referee.
    pub COMMENT_DAYS: i64 = 3;
    /// Matches of the club's own kept in the log.
    pub KEEP_MINE: usize = 150;
}

/// A referee's numbers.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Line {
    pub matches: u32,
    pub yellows: u32,
    pub reds: u32,
    pub fouls: u32,
    pub penalty_goals: u32,
    pub home_wins: u32,
    pub away_wins: u32,
}

impl Line {
    fn add(&mut self, o: &MatchOutcome) {
        self.matches += 1;
        self.yellows += u32::from(o.stats[0].yellow + o.stats[1].yellow);
        self.reds += u32::from(o.stats[0].red + o.stats[1].red);
        self.fouls += u32::from(o.stats[0].fouls + o.stats[1].fouls);
        self.penalty_goals += o.events.iter().filter(|e| matches!(e.kind, EventKind::Goal { penalty: true, .. })).count() as u32;
        match o.home_goals.cmp(&o.away_goals) {
            std::cmp::Ordering::Greater => self.home_wins += 1,
            std::cmp::Ordering::Less => self.away_wins += 1,
            _ => {}
        }
    }
    fn per(&self, v: u32) -> f32 {
        v as f32 / self.matches.max(1) as f32
    }
}

/// One of the club's own matches and its referee.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mine {
    pub fixture: u32,
    pub date: Date,
    pub referee: Id,
    pub opponent: Id,
    pub home: bool,
    pub goals_for: u8,
    pub goals_against: u8,
    pub yellows_for: u8,
    pub reds_for: u8,
    pub yellows_against: u8,
    pub reds_against: u8,
    /// What the manager said about him: "", "praised", "quiet", "questioned", "criticised".
    #[serde(default)]
    pub comment: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Referees {
    /// The season the `season` numbers belong to.
    #[serde(default)]
    pub year: i32,
    #[serde(default)]
    pub season: BTreeMap<Id, Line>,
    /// Every season of the career together.
    #[serde(default)]
    pub career: BTreeMap<Id, Line>,
    #[serde(default)]
    pub mine: Vec<Mine>,
    /// Fines paid for comments on referees.
    #[serde(default)]
    pub fines: i64,
}

/// Notes a competitive match's referee. Called for every match.
pub fn record(world: &World, career: &mut Career, f: &Fixture, c: &conditions::Conditions, o: &MatchOutcome) {
    let _ = world;
    let Some(r) = c.referee else { return };
    if f.kind == FixtureKind::Friendly {
        return;
    }
    let year = career.season.year;
    let store = &mut career.extra.referees;
    if store.year != year {
        store.year = year;
        store.season.clear();
    }
    store.season.entry(r).or_default().add(o);
    store.career.entry(r).or_default().add(o);
    let club = career.club_id;
    if f.home == club || f.away == club {
        let side = usize::from(f.away == club);
        let (gf, ga) = if side == 0 { (o.home_goals, o.away_goals) } else { (o.away_goals, o.home_goals) };
        store.mine.push(Mine {
            fixture: f.id,
            date: f.date,
            referee: r,
            opponent: if side == 0 { f.away } else { f.home },
            home: side == 0,
            goals_for: gf,
            goals_against: ga,
            yellows_for: o.stats[side].yellow.min(255) as u8,
            reds_for: o.stats[side].red.min(255) as u8,
            yellows_against: o.stats[1 - side].yellow.min(255) as u8,
            reds_against: o.stats[1 - side].red.min(255) as u8,
            comment: String::new(),
        });
        let keep = KEEP_MINE();
        if store.mine.len() > keep {
            let cut = store.mine.len() - keep;
            store.mine.drain(..cut);
        }
    }
}

fn referee(world: &World, id: Id) -> Option<&Referee> {
    world.referees.iter().find(|r| r.id == id)
}

fn name(world: &World, id: Id) -> String {
    referee(world, id).map(|r| r.person.full_name()).unwrap_or_else(|| "Unknown referee".into())
}

fn level(v: u8) -> &'static str {
    match v {
        0..=24 => "Very low",
        25..=42 => "Low",
        43..=58 => "Average",
        59..=75 => "High",
        _ => "Very high",
    }
}

/// The club's record under one referee: won, drawn, lost.
fn record_with(career: &Career, r: Id) -> (u32, u32, u32) {
    let mut v = (0, 0, 0);
    for m in career.extra.referees.mine.iter().filter(|m| m.referee == r) {
        match m.goals_for.cmp(&m.goals_against) {
            std::cmp::Ordering::Greater => v.0 += 1,
            std::cmp::Ordering::Equal => v.1 += 1,
            std::cmp::Ordering::Less => v.2 += 1,
        }
    }
    v
}

fn profile(world: &World, career: &Career, r: &Referee) -> Vec<Block> {
    let s = style(r);
    let (kind, line) = persona(r);
    let season = career.extra.referees.season.get(&r.id).cloned().unwrap_or_default();
    let (w, d, l) = record_with(career, r.id);
    let mut v = vec![
        toned(format!("{}: {kind}. {line}", r.person.full_name()), "ok"),
        meter("Strictness", f32::from(100 - r.strictness.min(100)), format!("{} ({})", level(r.strictness), r.strictness)),
        meter("Lets play go on (advantage)", f32::from(s.advantage), format!("{} ({})", level(s.advantage), s.advantage)),
        meter("Consistency", f32::from(s.consistency), format!("{} ({})", level(s.consistency), s.consistency)),
        meter("Accuracy", f32::from(s.accuracy), format!("{} ({})", level(s.accuracy), s.accuracy)),
        meter(
            "Resists the home crowd",
            f32::from(100 - s.home_bias.min(100)),
            if s.home_bias >= 64 { "Swayed by it".to_string() } else { "Not swayed".to_string() },
        ),
        facts(
            "This season",
            vec![
                fact("Matches", season.matches.to_string()),
                fact("Yellow cards a match", format!("{:.1}", season.per(season.yellows))),
                fact("Red cards", season.reds.to_string()),
                fact("Fouls a match", format!("{:.1}", season.per(season.fouls))),
                fact("Penalties scored", season.penalty_goals.to_string()),
                fact("Your record with him", if w + d + l == 0 { "No matches yet".into() } else { format!("Won {w}, drawn {d}, lost {l}") }),
            ],
        ),
    ];
    let _ = world;
    v.push(note(
        "Strictness sets how soon he books a player; a fussy whistle gives more fouls; advantage lets play run on after a foul; low consistency makes his cards a lottery; low accuracy means penalty calls are missed; and a referee the crowd sways gives the home side more of the close calls.",
    ));
    v
}

fn comment_action(m: &Mine) -> Vec<crate::career::pages::Action> {
    let mk = |label: &str, how: &str, tip: &str| act(label, "comment").arg("fixture", m.fixture).arg("how", how).tip(tip);
    vec![
        mk("Praise him", "praise", "Good relations with officials. Nothing to lose."),
        mk("Question decisions", "question", "Measured words: the fans like it; a small chance of a warning."),
        mk("Criticise him", "criticise", "Strong words: the players and fans like it, but a fine is likely.").danger(),
    ]
}

pub fn page(world: &World, career: &Career) -> Page {
    let store = &career.extra.referees;
    // Next match.
    let mut next = Vec::new();
    match career.next_fixture() {
        Some(f) => {
            let fc = conditions::forecast(world, career, f);
            let opp = if f.home == career.club_id { f.away } else { f.home };
            let opp_name = world.club(opp).map(|c| c.name.clone()).unwrap_or_default();
            next.push(facts(
                "Next match",
                vec![
                    fact("Opponent", format!("{opp_name} ({})", if f.home == career.club_id { "home" } else { "away" })),
                    fact("Date", crate::talk::day_text(f.date)),
                    fact(
                        "Referee",
                        if fc.referee_named {
                            fc.conditions.referee_name.clone()
                        } else {
                            format!("Named {} days before the match", conditions::REFEREE_NAMED_DAYS())
                        },
                    ),
                ],
            ));
            if let Some(r) = fc.conditions.referee.and_then(|id| referee(world, id)) {
                next.extend(profile(world, career, r));
            } else {
                next.push(note("The league names the referee two days before the match. Until then, look up the referees of your division on the next tab."));
            }
        }
        None => next.push(note("No match is coming up.")),
    }
    // The league's referees.
    let tier = world.club(career.club_id).map(|c| c.tier).unwrap_or(5);
    let nation = world.club(career.club_id).map(|c| c.nation.clone()).unwrap_or_default();
    let mut refs: Vec<&Referee> = world.referees.iter().filter(|r| r.top_tier <= tier && (r.nation == nation || nation.is_empty())).collect();
    refs.sort_by(|a, b| {
        let ma = store.season.get(&a.id).map(|l| l.matches).unwrap_or(0);
        let mb = store.season.get(&b.id).map(|l| l.matches).unwrap_or(0);
        mb.cmp(&ma).then(a.person.full_name().cmp(&b.person.full_name()))
    });
    let rows: Vec<_> = refs
        .iter()
        .take(60)
        .map(|r| {
            let l = store.season.get(&r.id).cloned().unwrap_or_default();
            let (kind, line) = persona(r);
            let (w, d, lo) = record_with(career, r.id);
            row(vec![
                cell(r.person.full_name()),
                cell(kind).tip(line),
                cell(level(r.strictness)).tone(if r.strictness >= 66 {
                    "bad"
                } else if r.strictness <= 34 {
                    "good"
                } else {
                    ""
                }),
                cell(l.matches.to_string()),
                cell(if l.matches > 0 { format!("{:.1}", l.per(l.yellows)) } else { "-".into() }),
                cell(l.reds.to_string()),
                cell(l.penalty_goals.to_string()),
                cell(if w + d + lo == 0 { "-".into() } else { format!("{w}-{d}-{lo}") }).tip("Your won, drawn and lost under him"),
            ])
            .act(act("Profile", "show").arg("referee", r.id))
        })
        .collect();
    // Your matches.
    let mine: Vec<_> = store
        .mine
        .iter()
        .rev()
        .take(40)
        .map(|m| {
            let res = match m.goals_for.cmp(&m.goals_against) {
                std::cmp::Ordering::Greater => ("W", "good"),
                std::cmp::Ordering::Equal => ("D", "ok"),
                std::cmp::Ordering::Less => ("L", "bad"),
            };
            let mut r = row(vec![
                cell(crate::talk::day_text(m.date)),
                crate::career::pages::ccell(world, m.opponent),
                cell(format!("{} {}-{}", res.0, m.goals_for, m.goals_against)).tone(res.1),
                cell(name(world, m.referee)),
                cell(format!("{} / {}", m.yellows_for, m.reds_for)).tip("Yellow / red cards for your side"),
                cell(format!("{} / {}", m.yellows_against, m.reds_against)).tip("Yellow / red cards for the opponent"),
                cell(match m.comment.as_str() {
                    "" => "-",
                    "praise" => "You praised him",
                    "question" => "You questioned decisions",
                    "criticise" => "You criticised him",
                    _ => "-",
                }),
            ]);
            if m.comment.is_empty() && career.date.days_until(m.date) >= -COMMENT_DAYS() {
                for a in comment_action(m) {
                    r = r.act(a);
                }
            }
            r
        })
        .collect();
    let mut tabs = vec![
        tab("next", "Next match", next),
        tab(
            "league",
            "Referees",
            vec![
                note("The referees who can take your matches, with their numbers this season. Hover over a referee's type for what it means."),
                table(
                    "Referees",
                    &["Referee", "Type", "Strictness", "Matches", "Yellows a match", "Reds", "Penalties", "Your record (W-D-L)"],
                    rows,
                    "No referees in this world.",
                ),
            ],
        ),
        tab(
            "mine",
            "Your matches",
            vec![
                note(format!(
                    "Your matches and who refereed them. For {} days after a match you can say something about the referee. Fines paid so far: {}.",
                    COMMENT_DAYS(),
                    market::money(store.fines)
                )),
                table("Matches", &["Date", "Opponent", "Result", "Referee", "Your cards", "Their cards", "What you said"], mine, "No matches yet."),
            ],
        ),
    ];
    let _ = &mut tabs;
    Page {
        key: "referees".into(),
        title: "Referees".into(),
        intro: "Who referees your next match and what he is like, every referee's numbers this season, and your record under each one.".into(),
        tabs,
        ..Default::default()
    }
}

/// The page when one referee is picked from the list.
pub fn page_with(world: &World, career: &Career, args: &Value) -> Page {
    let mut p = page(world, career);
    if let Some(id) = args.get("referee").and_then(|v| v.as_u64()) {
        if let Some(r) = referee(world, id as Id) {
            let mut blocks = vec![act_back()];
            blocks.extend(profile(world, career, r));
            p.tabs.insert(0, tab("profile", &r.person.full_name(), blocks));
        }
    }
    p
}

fn act_back() -> Block {
    crate::career::pages::actions("", vec![act("Back to the list", "show").arg("referee", Value::Null)])
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "comment" => {
            let fixture = crate::career::pages::arg_i64(args, "fixture")? as u32;
            let how = arg_str(args, "how")?.to_string();
            let i = career.extra.referees.mine.iter().position(|m| m.fixture == fixture).ok_or("That match is not on record.")?;
            let m = career.extra.referees.mine[i].clone();
            if !m.comment.is_empty() {
                return Err("You have already spoken about that referee.".into());
            }
            if career.date.days_until(m.date) < -COMMENT_DAYS() {
                return Err("That match was too long ago to bring up now.".into());
            }
            let rname = name(world, m.referee);
            let roll = (hash_str(&format!("refcomment-{}-{}", career.seed, fixture)) % 1000) as f64 / 1000.0;
            let tier = world.club(career.club_id).map(|c| c.tier).unwrap_or(5);
            let fine = FINE()[crate::worldgen::tier_index(tier)];
            let msg = match how.as_str() {
                "praise" => format!("You praise {rname}'s handling of the match. The league notes it."),
                "question" => {
                    if roll < QUESTION_WARN_CHANCE() {
                        career.message("League office", "A reminder about comments on officials", format!("The league has written to remind you of the rules on comments about match officials after your remarks about {rname}. No further action."));
                        format!("You question some of {rname}'s decisions. The league sends a warning letter.")
                    } else {
                        format!("You question some of {rname}'s decisions. The supporters agree with you.")
                    }
                }
                "criticise" => {
                    if roll < CRITICISE_FINE_CHANCE() {
                        pay_fine(world, career, fine);
                        career.extra.referees.fines += fine;
                        career.message(
                            "League office",
                            "Fined for comments on a referee",
                            format!("You have been fined {} for your public criticism of {rname}.", market::money(fine)),
                        );
                        format!("You criticise {rname} in strong terms. The league fines you {}.", market::money(fine))
                    } else {
                        format!("You criticise {rname} in strong terms. The players appreciate you standing up for them; the league lets it go this time.")
                    }
                }
                _ => return Err("Choose praise, question or criticise.".into()),
            };
            // Supporters like a manager who stands up for the team.
            if how != "praise" {
                let club = career.club_id;
                if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                    let s = &mut c.record.supporters.culture.sentiment;
                    *s = (*s as i16 + if how == "criticise" { 4 } else { 2 }).clamp(-100, 100) as i8;
                }
            }
            career.extra.referees.mine[i].comment = how;
            Ok(msg)
        }
        _ => Err(format!("The referees page has no command {command}.")),
    }
}

fn pay_fine(world: &mut World, career: &mut Career, fine: i64) {
    let club = career.club_id;
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= fine;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += fine;
    }
}
