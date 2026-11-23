//! Player development outside the weekly plan: learning (or dropping) a
//! preferred move, and the youth team's own matches.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, cell, fact, facts, note, pcell, row, select, tab, table, Page};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, Player, PlayerTrait, Position, SquadRole, World};
use crate::rng::{hash_str, Rng};

pub const TRAITS: [PlayerTrait; 26] = {
    use PlayerTrait::*;
    [
        CutsInside,
        HugsLine,
        RunsWithBall,
        TriesKillerBalls,
        PlaysShortPasses,
        LikesToSwitchPlay,
        ShootsFromDistance,
        PlacesShots,
        PowersShots,
        TriesFirstTimeShots,
        LobsKeeper,
        GetsForward,
        StaysBack,
        ArrivesLateInBox,
        PlaysWithBackToGoal,
        BeatsOffsideTrap,
        DivesIntoTackles,
        StaysOnFeet,
        MarksTightly,
        DwellsOnBall,
        TriesTricks,
        ArguesWithOfficials,
        WindsUpOpponents,
        ComesOffLine,
        PunchesRatherThanCatches,
        DistributesQuickly,
    ]
};

/// Moves that cannot be held together.
const CLASH: [(PlayerTrait, PlayerTrait); 6] = {
    use PlayerTrait::*;
    [
        (CutsInside, HugsLine),
        (PlacesShots, PowersShots),
        (GetsForward, StaysBack),
        (DivesIntoTackles, StaysOnFeet),
        (PlaysShortPasses, TriesKillerBalls),
        (PlaysShortPasses, LikesToSwitchPlay),
    ]
};

fn key(t: PlayerTrait) -> String {
    serde_json::to_value(t).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

fn parse(s: &str) -> Option<PlayerTrait> {
    TRAITS.into_iter().find(|t| key(*t) == s)
}

/// Whether a move makes sense for his position.
fn suits(t: PlayerTrait, pos: Position) -> bool {
    use PlayerTrait::*;
    let gk = pos == Position::GK;
    match t {
        ComesOffLine | PunchesRatherThanCatches | DistributesQuickly => gk,
        ArguesWithOfficials | WindsUpOpponents => true,
        _ if gk => false,
        CutsInside | HugsLine => matches!(pos, Position::LW | Position::RW | Position::LB | Position::RB | Position::AM),
        PlaysWithBackToGoal | BeatsOffsideTrap | LobsKeeper => matches!(pos, Position::ST | Position::AM),
        MarksTightly | DivesIntoTackles | StaysOnFeet | StaysBack => !matches!(pos, Position::ST),
        _ => true,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Lesson {
    pub player: Id,
    pub move_: PlayerTrait,
    /// Dropping the move rather than learning it.
    #[serde(default)]
    pub unlearn: bool,
    pub since: Date,
    pub ends: Date,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct YouthLine {
    pub apps: u16,
    pub goals: u16,
    pub rating_sum: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct YouthMatch {
    pub date: Date,
    pub opponent: Id,
    pub home: bool,
    pub goals_for: u8,
    pub goals_against: u8,
    pub scorers: Vec<Id>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Develop {
    #[serde(default)]
    pub lessons: Vec<Lesson>,
    #[serde(default)]
    pub log: Vec<(Date, String)>,
    /// The youth team's season.
    #[serde(default)]
    pub youth_matches: Vec<YouthMatch>,
    #[serde(default)]
    pub youth_lines: BTreeMap<Id, YouthLine>,
    #[serde(default)]
    pub youth_year: i32,
}

crate::knobs! {
    KNOBS in "develop", group "training", section "Individual lessons";
    pub MAX_MOVES: usize = 6;
    pub MAX_LESSONS: usize = 6;
}

fn can_coach(career: &Career) -> bool {
    career.seat.manager && !career.sacked
}

/// Weeks a lesson takes: quicker for the professional and the adaptable.
fn weeks(p: &Player) -> i64 {
    let h = &p.hidden;
    (16 - i64::from(h.personality.professionalism) / 20 - i64::from(h.versatility) / 25).clamp(8, 16)
}

/// The chance the lesson sticks.
fn odds(world: &World, p: &Player, unlearn: bool) -> f64 {
    let age = world.age(&p.person) as f64;
    let base = 0.55 + f64::from(p.hidden.personality.professionalism) / 250.0 + f64::from(p.hidden.versatility) / 400.0 - (age - 24.0).max(0.0) * 0.03;
    (if unlearn { base - 0.1 } else { base }).clamp(0.15, 0.92)
}

pub fn start(world: &World, career: &mut Career, player: Id, mv: PlayerTrait, unlearn: bool) -> Result<String, String> {
    if !can_coach(career) {
        return Err("The manager decides what the players work on.".into());
    }
    let p = world.player(player).filter(|p| p.club_id == Some(career.club_id)).ok_or("He is not your player.")?;
    let name = p.person.full_name();
    if career.extra.develop.lessons.iter().any(|l| l.player == player) {
        return Err(format!("{name} is already working on something."));
    }
    if career.extra.develop.lessons.len() >= MAX_LESSONS() {
        return Err(format!("The coaches can run {MAX_LESSONS} of these at a time.", MAX_LESSONS = MAX_LESSONS()));
    }
    let has = p.traits.contains(&mv);
    if unlearn && !has {
        return Err(format!("{name} does not do that."));
    }
    if !unlearn {
        if has {
            return Err(format!("{name} already does that."));
        }
        if p.traits.len() >= MAX_MOVES() {
            return Err(format!("{name} has as many habits as a player can hold. Drop one first."));
        }
        if !suits(mv, p.position) {
            return Err(format!("That makes no sense for a {:?}.", p.position));
        }
        if let Some((a, b)) = CLASH.iter().find(|(a, b)| (*a == mv && p.traits.contains(b)) || (*b == mv && p.traits.contains(a))) {
            let other = if *a == mv { b } else { a };
            return Err(format!("It clashes with \u{201c}{}\u{201d}, which he already does.", other.label()));
        }
    }
    let w = weeks(p);
    let today = career.date;
    career.extra.develop.lessons.push(Lesson { player, move_: mv, unlearn, since: today, ends: today.add_days(w * 7) });
    Ok(format!("{name} will work with the coaches on {} \u{201c}{}\u{201d} for about {w} weeks.", if unlearn { "dropping" } else { "learning" }, mv.label()))
}

pub fn stop(career: &mut Career, player: Id) -> Result<String, String> {
    if !can_coach(career) {
        return Err("The manager decides what the players work on.".into());
    }
    let n = career.extra.develop.lessons.len();
    career.extra.develop.lessons.retain(|l| l.player != player);
    if career.extra.develop.lessons.len() == n {
        return Err("He is not working on anything.".into());
    }
    Ok("The extra work has been stopped.".into())
}

fn youth(world: &World, club: Id) -> Vec<&Player> {
    world.squad(club).filter(|p| p.squad == SquadRole::Youth).collect()
}

fn youth_strength(world: &World, club: Id) -> f64 {
    let mut a: Vec<f64> = youth(world, club).iter().map(|p| f64::from(p.ability)).collect();
    a.sort_by(|x, y| y.total_cmp(x));
    let top: Vec<f64> = a.into_iter().take(11).collect();
    if top.is_empty() {
        25.0
    } else {
        top.iter().sum::<f64>() / top.len() as f64
    }
}

/// One youth-team match a week in season, against a club from the division.
fn youth_match(world: &World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let kids = youth(world, club);
    if kids.len() < 7 {
        return;
    }
    let comp = world.club(club).map(|c| c.competition_id).unwrap_or(0);
    let opponents: Vec<Id> = career.season.leagues.get(&comp).map(|v| v.iter().copied().filter(|c| *c != club).collect()).unwrap_or_default();
    if opponents.is_empty() {
        return;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("youth-{today}")));
    let n = career.extra.develop.youth_matches.len();
    let opponent = opponents[n % opponents.len()];
    let home = n % 2 == 0;
    let (mine, theirs) = (youth_strength(world, club), youth_strength(world, opponent));
    let edge = (mine - theirs) / 12.0 + if home { 0.15 } else { -0.15 };
    let goals = |rng: &mut Rng, mean: f64| -> u8 {
        let mut g = 0u8;
        for _ in 0..9 {
            if rng.chance((mean / 9.0).clamp(0.02, 0.6)) {
                g += 1;
            }
        }
        g
    };
    let gf = goals(&mut rng, (1.5 + edge).max(0.3));
    let ga = goals(&mut rng, (1.5 - edge).max(0.3));
    // The best eleven play; attackers score most.
    let mut eleven: Vec<&Player> = kids.clone();
    eleven.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    eleven.truncate(11);
    let weights: Vec<f64> = eleven
        .iter()
        .map(|p| match p.position {
            Position::ST => 6.0,
            Position::AM | Position::LW | Position::RW => 3.5,
            Position::CM => 1.5,
            Position::GK => 0.0,
            _ => 0.6,
        })
        .collect();
    let mut scorers = Vec::new();
    for _ in 0..gf {
        if weights.iter().sum::<f64>() > 0.0 {
            scorers.push(eleven[rng.weighted_index(&weights)].id);
        }
    }
    let result = (gf as i32 - ga as i32).signum();
    for p in &eleven {
        let line = career.extra.develop.youth_lines.entry(p.id).or_default();
        line.apps += 1;
        let g = scorers.iter().filter(|s| **s == p.id).count() as u16;
        line.goals += g;
        line.rating_sum += (6.4 + 0.35 * result as f32 + 0.8 * g as f32 + rng.uniform(-0.6, 0.6) as f32).clamp(4.0, 10.0);
    }
    career.extra.develop.youth_matches.push(YouthMatch { date: today, opponent, home, goals_for: gf, goals_against: ga, scorers });
}

pub fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let today = career.date;
    if career.extra.develop.youth_year != career.season.year {
        career.extra.develop.youth_year = career.season.year;
        career.extra.develop.youth_matches.clear();
        career.extra.develop.youth_lines.clear();
    }
    // Lessons that end today.
    let done: Vec<Lesson> = career.extra.develop.lessons.iter().filter(|l| l.ends <= today).cloned().collect();
    career.extra.develop.lessons.retain(|l| l.ends > today);
    for l in done {
        let Some(p) = world.players.iter().find(|p| p.id == l.player && p.club_id == Some(career.club_id)) else { continue };
        let name = p.person.full_name();
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("lesson-{}-{}", l.player, l.since)));
        let ok = rng.chance(odds(world, p, l.unlearn));
        let label = l.move_.label();
        let text = match (ok, l.unlearn) {
            (true, false) => format!("{name} has learned \u{201c}{label}\u{201d}."),
            (true, true) => format!("{name} has dropped \u{201c}{label}\u{201d}."),
            (false, false) => format!("{name} could not pick up \u{201c}{label}\u{201d}. He can try again."),
            (false, true) => format!("{name} could not shake \u{201c}{label}\u{201d}. He can try again."),
        };
        if ok {
            if let Some(p) = world.players.iter_mut().find(|p| p.id == l.player) {
                if l.unlearn {
                    p.traits.retain(|t| *t != l.move_);
                } else if !p.traits.contains(&l.move_) {
                    p.traits.push(l.move_);
                }
            }
        }
        career.message("Coaching staff", "Extra work finished", text.clone());
        career.extra.develop.log.push((today, text));
    }
    if career.extra.develop.log.len() > 40 {
        let n = career.extra.develop.log.len() - 40;
        career.extra.develop.log.drain(0..n);
    }
    // The youth team plays on Saturdays from September to April.
    if today.weekday() == 5 && (today.month >= 9 || today.month <= 4) {
        youth_match(world, career);
    }
}

pub fn page(world: &World, career: &Career, args: &Value) -> Page {
    let d = &career.extra.develop;
    let can = can_coach(career);
    let club = career.club_id;
    let lessons = d
        .lessons
        .iter()
        .map(|l| {
            let mut r = row(vec![
                pcell(world, l.player),
                cell(if l.unlearn { "Dropping" } else { "Learning" }),
                cell(l.move_.label()),
                cell(l.since.to_string()),
                cell(l.ends.to_string()),
                cell(world.player(l.player).map(|p| format!("{}%", (odds(world, p, l.unlearn) * 100.0).round())).unwrap_or_default()),
            ]);
            if can {
                r = r.act(act("Stop", "stop").arg("player", l.player));
            }
            r
        })
        .collect();
    // Pick a player to see what he does and could learn.
    let mut squad: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    squad.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    let chosen = args
        .get("player")
        .and_then(|v| v.as_u64())
        .map(|v| v as Id)
        .or_else(|| args.get("player").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()))
        .and_then(|id| world.player(id))
        .filter(|p| p.club_id == Some(club));
    let mut moves = vec![
        note("A preferred move is a habit a player brings to every match. Coaches can teach one or train one out; it takes two to four months and does not always work. The current match engine does not read these habits yet, so for now they are part of a player's profile and of his value to scouts."),
        table("Extra work under way", &["Player", "", "Move", "Since", "Until", "Chance"], lessons, "Nobody is working on a move."),
        crate::career::pages::actions(
            "Choose a player",
            vec![act("Pick player", "show").input(select("player", "Player", squad.iter().map(|p| (p.id.to_string(), format!("{} ({:?})", p.person.full_name(), p.position))).collect(), &chosen.map(|p| p.id.to_string()).unwrap_or_default()))],
        ),
    ];
    if let Some(p) = chosen {
        let busy = d.lessons.iter().any(|l| l.player == p.id);
        let has = p
            .traits
            .iter()
            .map(|t| {
                let mut r = row(vec![cell(t.label())]);
                if can {
                    r = r.act(
                        act("Train it out", "start")
                            .arg("player", p.id)
                            .arg("move", key(*t))
                            .arg("unlearn", true)
                            .off(busy.then(|| "He is already working on something.".to_string())),
                    );
                }
                r
            })
            .collect();
        moves.push(table(&format!("{}: what he does now", p.person.full_name()), &["Move"], has, "He has no preferred moves."));
        let could = TRAITS
            .iter()
            .filter(|t| !p.traits.contains(t) && suits(**t, p.position))
            .map(|t| {
                let clash = CLASH.iter().any(|(a, b)| (a == t && p.traits.contains(b)) || (b == t && p.traits.contains(a)));
                let mut r = row(vec![
                    cell(t.label()),
                    cell(format!("{} weeks", weeks(p))),
                    cell(format!("{}%", (odds(world, p, false) * 100.0).round())),
                    cell(if clash { "Clashes with a move he has" } else { "" }).tone("bad"),
                ]);
                if can {
                    let why = if busy {
                        Some("He is already working on something.".to_string())
                    } else if clash {
                        Some("It clashes with a move he already has.".to_string())
                    } else if p.traits.len() >= MAX_MOVES() {
                        Some("He has as many as a player can hold.".to_string())
                    } else {
                        None
                    };
                    r = r.act(act("Teach", "start").arg("player", p.id).arg("move", key(*t)).arg("unlearn", false).off(why));
                }
                r
            })
            .collect();
        moves.push(table("What he could learn", &["Move", "Takes", "Chance", ""], could, "Nothing more suits his position."));
    }
    let log = d.log.iter().rev().map(|(date, t)| row(vec![cell(date.to_string()), cell(t.clone())])).collect();
    moves.push(table("Results", &["Date", "What happened"], log, "No extra work has finished yet."));
    // The youth team.
    let (w, dr, l) = d.youth_matches.iter().fold((0, 0, 0), |(w, dr, l), m| match m.goals_for.cmp(&m.goals_against) {
        std::cmp::Ordering::Greater => (w + 1, dr, l),
        std::cmp::Ordering::Equal => (w, dr + 1, l),
        std::cmp::Ordering::Less => (w, dr, l + 1),
    });
    let results = d
        .youth_matches
        .iter()
        .rev()
        .take(12)
        .map(|m| {
            let names: Vec<String> = m.scorers.iter().filter_map(|id| world.player(*id).map(|p| p.person.last_name.clone())).collect();
            row(vec![
                cell(m.date.to_string()),
                cell(if m.home { "H" } else { "A" }),
                cell(format!("{} youth", world.club(m.opponent).map(|c| c.short_name.clone()).unwrap_or_default())),
                cell(format!("{}-{}", m.goals_for, m.goals_against)).tone(match m.goals_for.cmp(&m.goals_against) {
                    std::cmp::Ordering::Greater => "good",
                    std::cmp::Ordering::Equal => "",
                    std::cmp::Ordering::Less => "bad",
                }),
                cell(names.join(", ")),
            ])
        })
        .collect();
    let mut lines: Vec<(&Id, &YouthLine)> = d.youth_lines.iter().filter(|(id, _)| world.player(**id).is_some_and(|p| p.club_id == Some(club))).collect();
    lines.sort_by(|a, b| {
        b.1.goals.cmp(&a.1.goals).then((b.1.rating_sum / f32::from(b.1.apps.max(1))).total_cmp(&(a.1.rating_sum / f32::from(a.1.apps.max(1)))))
    });
    let players = lines
        .into_iter()
        .take(25)
        .map(|(id, l)| {
            let p = world.player(*id);
            row(vec![
                pcell(world, *id),
                cell(p.map(|p| format!("{:?}", p.position)).unwrap_or_default()),
                cell(p.map(|p| world.age(&p.person).to_string()).unwrap_or_default()),
                cell(l.apps.to_string()),
                cell(l.goals.to_string()),
                cell(format!("{:.2}", l.rating_sum / f32::from(l.apps.max(1)))),
            ])
        })
        .collect();
    let youth_tab = vec![
        note("The youth team plays a match most Saturdays from September to April against the youth sides of your division. The matches are worked out quickly from the youngsters' ability; they show who is doing well, and count for nothing else."),
        facts("This season", vec![fact("Played", d.youth_matches.len().to_string()), fact("Won", w.to_string()), fact("Drawn", dr.to_string()), fact("Lost", l.to_string()), fact("Players in the youth squad", youth(world, club).len().to_string())]),
        table("Results", &["Date", "", "Opponent", "Score", "Scorers"], results, "No youth matches yet this season."),
        table("Players", &["Player", "Pos", "Age", "Games", "Goals", "Rating"], players, "Nobody has played yet."),
    ];
    Page {
        title: "Development".into(),
        intro: "Preferred moves and the youth team's matches. Position retraining is on each player's page in Training.".into(),
        tabs: vec![tab("moves", "Preferred moves", moves).badge(0), tab("youth", "Youth team", youth_tab)],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "start" => {
            let mv = parse(pages::arg_str(args, "move")?).ok_or("Unknown move.")?;
            start(world, career, pages::arg_id(args, "player")?, mv, args.get("unlearn").and_then(|v| v.as_bool()).unwrap_or(false))
        }
        "stop" => stop(career, pages::arg_id(args, "player")?),
        _ => Err("Unknown development command.".into()),
    }
}
