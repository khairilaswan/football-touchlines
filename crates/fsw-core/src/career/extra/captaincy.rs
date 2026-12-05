//! Captaincy: the club captain, vice-captain and third captain, who leads
//! the set pieces, and what the captain does for the manager.
//!
//! The captain is the one picked on the tactics screen (`takers.captain`), so
//! there is one armband in the game. Picking someone matters: the new captain
//! is proud, a captain who loses the armband remembers it, and both count in
//! the dressing-room hierarchy. Every Monday a good captain who is happy
//! settles unhappy team-mates; an unhappy captain drags the mood down. The
//! manager can ask the captain to pass a message on to the squad once a week,
//! and how well it lands depends on the captain's leadership and how much he
//! trusts the manager.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::dynamics::{self, Tier};
use crate::career::pages::{self, act, arg_id, arg_str, cell, fact, facts, note, pcell, row, select, tab, table, toned, Block, Page};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, SquadRole, World};
use crate::talk::{self, memory, relations, Who};

const LOG_KEPT: usize = 30;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Captaincy {
    pub vice: Option<Id>,
    pub third: Option<Id>,
    /// When the current captain was given the armband by the player.
    pub since: Option<Date>,
    /// Appointments and what the captain did, newest last.
    pub log: Vec<(Date, String)>,
    /// The last day the captain passed a message on.
    pub relayed: Option<Date>,
}

/// The three captains, the vice and third only while still at the club.
pub fn leaders(world: &World, career: &Career) -> (Option<Id>, Option<Id>, Option<Id>) {
    let ours = |id: &Id| world.player(*id).is_some_and(|p| p.club_id == Some(career.club_id));
    let cap = dynamics::captain(world, career);
    let c = &career.extra.captaincy;
    let vice = c.vice.filter(ours).filter(|v| Some(*v) != cap);
    let third = c.third.filter(ours).filter(|t| Some(*t) != cap && Some(*t) != vice);
    (cap, vice, third)
}

pub fn is_vice(world: &World, career: &Career, id: Id) -> bool {
    leaders(world, career).1 == Some(id)
}

/// How well suited a player is to the armband, 0 to 100.
pub fn suitability(world: &World, career: &Career, id: Id) -> u8 {
    let Some(p) = world.player(id) else { return 0 };
    let age = world.age(&p.person) as f64;
    let lead = f64::from(p.attributes.leadership);
    let pro = f64::from(p.hidden.personality.professionalism);
    let tenure = dynamics::tenure_years(career, id).min(6.0);
    let s = 0.5 * lead + 0.2 * pro + 2.0 * (age - 20.0).clamp(0.0, 10.0) + 2.5 * tenure;
    s.clamp(0.0, 100.0).round() as u8
}

fn stars(v: u8) -> &'static str {
    match v {
        0..=34 => "★",
        35..=49 => "★★",
        50..=64 => "★★★",
        65..=79 => "★★★★",
        _ => "★★★★★",
    }
}

fn can_choose(career: &Career) -> bool {
    career.seat.manager && !career.sacked
}

fn log(career: &mut Career, text: String) {
    let d = career.date;
    let l = &mut career.extra.captaincy.log;
    l.push((d, text));
    if l.len() > LOG_KEPT {
        l.remove(0);
    }
}

fn first(world: &World, id: Id) -> String {
    world.player(id).map(|p| p.person.first_name.clone()).unwrap_or_default()
}

/// Gives a player one of the three armbands.
pub fn appoint(world: &World, career: &mut Career, id: Id, which: &str) -> Result<String, String> {
    if !can_choose(career) {
        return Err("The manager picks the captains.".into());
    }
    let p = world.player(id).filter(|p| p.club_id == Some(career.club_id)).ok_or("He is not one of your players.")?;
    if p.squad == SquadRole::Youth {
        return Err("Academy players cannot captain the first team.".into());
    }
    let name = p.person.full_name();
    let (cap, vice, third) = leaders(world, career);
    let club = career.club_id;
    let me = Who::Player(id);
    match which {
        "captain" => {
            if cap == Some(id) && career.clubs.get(&club).is_some_and(|c| c.tactic.takers.captain == Some(id)) {
                return Err(format!("{name} is already the captain."));
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.tactic.takers.captain = Some(id);
            }
            if vice == Some(id) {
                career.extra.captaincy.vice = None;
            }
            if third == Some(id) {
                career.extra.captaincy.third = None;
            }
            career.extra.captaincy.since = Some(career.date);
            career.talk.shift_mood(id, 8);
            relations::adjust(career, me, Who::User, 4, 3, 0);
            memory::remember(career, me, memory::Kind::Praise, &[Who::User], "Made club captain", 3, 8);
            let mut text = format!("{name} is the new club captain.");
            if let Some(old) = cap.filter(|o| *o != id) {
                let ego = world.player(old).map(|o| i32::from(o.hidden.personality.ambition)).unwrap_or(50);
                career.talk.shift_mood(old, -(6 + ego / 15));
                relations::adjust(career, Who::Player(old), Who::User, -5, -2, 0);
                memory::remember(career, Who::Player(old), memory::Kind::Criticism, &[Who::User, me], "Lost the captaincy", -3, 8);
                text.push_str(&format!(" {} has lost the armband and will not forget it.", talk::name(world, career, Who::Player(old))));
            }
            log(career, text.clone());
            Ok(text)
        }
        "vice" | "third" => {
            if cap == Some(id) {
                return Err(format!("{name} is the captain."));
            }
            let (now, other) = if which == "vice" { (vice, third) } else { (third, vice) };
            if now == Some(id) {
                return Err(format!("{name} already has that role."));
            }
            if other == Some(id) {
                if which == "vice" {
                    career.extra.captaincy.third = None;
                } else {
                    career.extra.captaincy.vice = None;
                }
            }
            if which == "vice" {
                career.extra.captaincy.vice = Some(id);
            } else {
                career.extra.captaincy.third = Some(id);
            }
            let bump = if which == "vice" { 4 } else { 2 };
            career.talk.shift_mood(id, bump);
            relations::adjust(career, me, Who::User, 2, 1, 0);
            let title = if which == "vice" { "vice-captain" } else { "third captain" };
            memory::remember(career, me, memory::Kind::Praise, &[Who::User], &format!("Made {title}"), 2, 6);
            let mut text = format!("{name} is the {title}.");
            if let Some(old) = now {
                career.talk.shift_mood(old, -bump);
                memory::remember(career, Who::Player(old), memory::Kind::Criticism, &[Who::User], &format!("Replaced as {title}"), -2, 5);
                text.push_str(&format!(" {} steps aside.", talk::name(world, career, Who::Player(old))));
            }
            log(career, text.clone());
            Ok(text)
        }
        _ => Err("No such role.".into()),
    }
}

/// The messages the captain can pass on, with what they are for.
pub const MESSAGES: [(&str, &str, &str); 4] = [
    ("standards", "Keep standards high in training", "Lifts the professionals, irritates the ones who are coasting."),
    ("calm", "Stay calm, results will come", "Settles a nervous dressing room after a bad run."),
    ("together", "Look after each other and the new lads", "Helps players who are low or new to the club."),
    ("hungry", "Nobody's place is safe", "Fires up the squad players; the regulars may bristle."),
];

/// The captain passes a message on to the squad. Once a week.
pub fn relay(world: &World, career: &mut Career, key: &str) -> Result<String, String> {
    if !can_choose(career) {
        return Err("Only the manager briefs the captain.".into());
    }
    let (cap, _, _) = leaders(world, career);
    let cap = cap.ok_or("There is no captain to pass the message on.")?;
    if career.extra.captaincy.relayed.is_some_and(|d| d.days_until(career.date) < 7) {
        return Err("The captain passed a message on this week already. Give it a few days.".into());
    }
    let (_, label, _) = MESSAGES.iter().find(|m| m.0 == key).ok_or("No such message.")?;
    let p = world.player(cap).ok_or("no captain")?;
    let lead = i32::from(p.attributes.leadership);
    let rel = relations::get(world, career, Who::Player(cap), Who::User);
    let mood = i32::from(career.talk.mood(cap));
    // How well it lands: leadership, trust in the manager, and whether he believes it.
    let reach = lead / 20 + i32::from(rel.trust) / 25 + mood / 30;
    let squad: Vec<(Id, i8, u8, u8, bool)> = world
        .squad(career.club_id)
        .filter(|x| x.squad == SquadRole::Senior && x.id != cap)
        .map(|x| {
            let new = dynamics::tenure_years(career, x.id) < 0.5;
            (x.id, career.talk.mood(x.id), x.hidden.personality.professionalism, x.ability, new)
        })
        .collect();
    let regular = |id: Id| {
        world.player(id).is_some_and(|x| {
            matches!(crate::career::market::role_at(world, career.club_id, x), crate::career::market::Role::Star | crate::career::market::Role::Key | crate::career::market::Role::Regular)
        })
    };
    let mut up = 0;
    let mut down = 0;
    for (id, m, pro, _, new) in squad {
        let d = match key {
            "standards" => {
                if pro >= 60 {
                    1 + reach / 3
                } else if pro < 35 {
                    -1
                } else {
                    0
                }
            }
            "calm" => {
                if m < -10 {
                    1 + reach / 2
                } else {
                    0
                }
            }
            "together" => {
                if m < 0 || new {
                    1 + reach / 3
                } else {
                    0
                }
            }
            _ => {
                if regular(id) {
                    -1
                } else {
                    1 + reach / 3
                }
            }
        }
        .clamp(-3, 4);
        if reach < 0 && d > 0 {
            continue;
        }
        if d != 0 {
            career.talk.shift_mood(id, d);
            if d > 0 {
                up += 1;
            } else {
                down += 1;
            }
        }
    }
    career.extra.captaincy.relayed = Some(career.date);
    relations::adjust(career, Who::Player(cap), Who::User, 1, 1, 0);
    let cname = p.person.full_name();
    let how = if reach >= 4 {
        "The squad listened."
    } else if reach >= 1 {
        "Most of them took it on board."
    } else {
        "It did not carry much weight coming from him."
    };
    let text =
        format!("{cname} passed on \"{label}\". {how} {up} players were lifted{}.", if down > 0 { format!(", {down} did not like it") } else { String::new() });
    log(career, text.clone());
    Ok(text)
}

/// Every Monday: what the captain does in the dressing room on his own.
pub fn daily(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.seat.person.is_some() || career.date.weekday() != 0 {
        return;
    }
    let (cap, vice, _) = leaders(world, career);
    let Some(cap) = cap else { return };
    let Some(p) = world.player(cap) else { return };
    let lead = i32::from(p.attributes.leadership);
    let mood = i32::from(career.talk.mood(cap));
    let squad: Vec<(Id, i8)> =
        world.squad(career.club_id).filter(|x| x.squad == SquadRole::Senior && x.id != cap).map(|x| (x.id, career.talk.mood(x.id))).collect();
    let name = p.person.full_name();
    if mood >= 0 && lead >= 55 {
        // A good, happy captain settles the unhappy ones.
        let low: Vec<Id> = squad.iter().filter(|(_, m)| *m <= -25).map(|(i, _)| *i).collect();
        if !low.is_empty() {
            let step = if lead >= 75 { 2 } else { 1 };
            for id in &low {
                career.talk.shift_mood(*id, step);
            }
            let names: Vec<String> = low.iter().take(3).map(|i| talk::name(world, career, Who::Player(*i))).collect();
            log(career, format!("{name} had a quiet word with {} to keep the dressing room steady.", names.join(", ")));
        }
    } else if mood <= -30 {
        // An unhappy captain's mood spreads.
        for (id, m) in &squad {
            if *m > 0 {
                career.talk.shift_mood(*id, -1);
            }
        }
        let extra = vice.and_then(|v| world.player(v)).filter(|v| v.attributes.leadership >= 60 && career.talk.mood(v.id) >= 0);
        match extra {
            Some(v) => {
                for (id, m) in &squad {
                    if *m < -20 {
                        career.talk.shift_mood(*id, 1);
                    }
                }
                log(
                    career,
                    format!("{name} is unhappy and it shows in the dressing room. The vice-captain, {}, is holding things together.", v.person.full_name()),
                );
            }
            None => log(career, format!("{name} is unhappy and it is spreading through the dressing room.")),
        }
    }
}

pub fn badge(world: &World, career: &Career) -> usize {
    usize::from(can_choose(career) && leaders(world, career).1.is_none() && world.squad(career.club_id).any(|p| p.squad == SquadRole::Senior))
}

fn person_row(world: &World, career: &Career, role: &str, id: Option<Id>, tiers: &[(Id, Tier, i32)]) -> pages::Row {
    match id {
        Some(id) => {
            let mood = career.talk.mood(id);
            let p = world.player(id);
            let tier = tiers.iter().find(|t| t.0 == id).map(|t| t.1.label()).unwrap_or("Other");
            row(vec![
                cell(role),
                pcell(world, id),
                cell(p.map(|p| world.age(&p.person).to_string()).unwrap_or_default()),
                cell(p.map(|p| p.attributes.leadership.to_string()).unwrap_or_default()),
                cell(tier),
                cell(crate::talk::events::mood_word(mood)).tone(if mood <= -25 {
                    "bad"
                } else if mood >= 25 {
                    "good"
                } else {
                    ""
                }),
            ])
        }
        None => row(vec![cell(role), cell("Nobody"), cell(""), cell(""), cell(""), cell("")]).tone("warn"),
    }
}

pub fn page(world: &World, career: &Career) -> Page {
    let (cap, vice, third) = leaders(world, career);
    let tiers = dynamics::hierarchy(world, career);
    let chooses = can_choose(career);
    let picked = career.clubs.get(&career.club_id).and_then(|c| c.tactic.takers.captain).is_some();

    let mut group = vec![
        note(
            "The captain leads the dressing room. A good captain who is happy settles unhappy team-mates every week and passes your \
             messages on; an unhappy one drags the mood down. The vice-captain steps in when the captain is out or struggling, and \
             both count in the squad hierarchy. Giving someone the armband makes him proud; taking it away is remembered.",
        ),
        table(
            "Leadership group",
            &["Role", "Player", "Age", "Leadership", "Hierarchy", "Mood"],
            vec![
                person_row(world, career, "Captain", cap, &tiers),
                person_row(world, career, "Vice-captain", vice, &tiers),
                person_row(world, career, "Third captain", third, &tiers),
            ],
            "",
        ),
    ];
    if cap.is_some() && !picked {
        group.push(toned("Nobody has been given the armband yet, so the most senior player wears it. Pick a captain below.", "warn"));
    }
    if let Some(since) = career.extra.captaincy.since.filter(|_| cap.is_some()) {
        group.push(note(format!("Captain since {}.", crate::talk::day_text(since))));
    }
    if chooses {
        let relay_off = career
            .extra
            .captaincy
            .relayed
            .filter(|d| d.days_until(career.date) < 7)
            .map(|_| "Once a week. The captain passed a message on in the last seven days.".to_string());
        let options: Vec<(String, String)> = MESSAGES.iter().map(|m| (m.0.to_string(), format!("{}: {}", m.1, m.2))).collect();
        group.push(pages::actions(
            "Through the captain",
            vec![act("Ask the captain to pass a message on", "relay")
                .input(select("message", "Message", options, MESSAGES[0].0))
                .tip("How well it lands depends on his leadership, his trust in you and his own mood.")
                .off(relay_off.or_else(|| cap.is_none().then(|| "There is no captain.".to_string())))],
        ));
    } else {
        group.push(toned("The manager picks the captains.", "ok"));
    }

    // Candidates, best suited first.
    let mut cands: Vec<(u8, Id)> =
        world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none()).map(|p| (suitability(world, career, p.id), p.id)).collect();
    cands.sort_by_key(|(s, id)| (std::cmp::Reverse(*s), *id));
    let rows: Vec<pages::Row> = cands
        .iter()
        .take(18)
        .map(|&(s, id)| {
            let p = world.player(id);
            let role = if cap == Some(id) {
                "Captain"
            } else if vice == Some(id) {
                "Vice-captain"
            } else if third == Some(id) {
                "Third captain"
            } else {
                ""
            };
            let tier = tiers.iter().find(|t| t.0 == id).map(|t| t.1.label()).unwrap_or("Other");
            let mut r = row(vec![
                pcell(world, id),
                cell(p.map(|p| world.age(&p.person).to_string()).unwrap_or_default()),
                cell(p.map(|p| p.attributes.leadership.to_string()).unwrap_or_default()),
                cell(format!("{:.1} yrs", dynamics::tenure_years(career, id))),
                cell(tier),
                cell(stars(s)).tip(format!("Suited to the armband: {s} of 100 (leadership, professionalism, experience and years at the club)")),
                cell(role).tone(if role.is_empty() { "" } else { "good" }),
            ]);
            if chooses {
                if cap != Some(id) {
                    r = r.act(act("Captain", "appoint").arg("player", id).arg("role", "captain").confirm(format!(
                        "Give {} the armband?{}",
                        first(world, id),
                        cap.map(|c| format!(" {} will lose it and will not be pleased.", talk::name(world, career, Who::Player(c)))).unwrap_or_default()
                    )));
                }
                if cap != Some(id) && vice != Some(id) {
                    r = r.act(act("Vice", "appoint").arg("player", id).arg("role", "vice"));
                }
                if cap != Some(id) && third != Some(id) {
                    r = r.act(act("Third", "appoint").arg("player", id).arg("role", "third"));
                }
            }
            r
        })
        .collect();
    let candidates = vec![
        note("Who the squad would follow. Stars show how suited each player is to the armband."),
        table("Candidates", &["Player", "Age", "Leadership", "At the club", "Hierarchy", "Suited", "Now"], rows, "No senior players."),
    ];

    // Set-piece leaders, from the tactic.
    let takers = career.clubs.get(&career.club_id).map(|c| c.tactic.takers.clone()).unwrap_or_default();
    let who = |id: Option<Id>| -> pages::Cell {
        match id {
            Some(i) => pcell(world, i),
            None => cell("Best on the pitch").tone("ok"),
        }
    };
    let pens = takers.penalty_order.first().copied().or(takers.penalties);
    let sp_rows = vec![
        row(vec![cell("Penalties"), who(pens)]),
        row(vec![cell("Direct free kicks"), who(takers.free_kicks)]),
        row(vec![cell("Crossed free kicks"), who(takers.free_kicks_indirect)]),
        row(vec![cell("Corners (left)"), who(takers.corners_left.or(takers.corners))]),
        row(vec![cell("Corners (right)"), who(takers.corners_right.or(takers.corners))]),
        row(vec![cell("Long throws"), who(takers.long_throws)]),
    ];
    let set_pieces: Vec<Block> =
        vec![note("Who takes the set pieces. Change them on Tactics, Set pieces."), table("Set-piece leaders", &["Set piece", "Taker"], sp_rows, "")];

    let hist: Vec<pages::Row> = career.extra.captaincy.log.iter().rev().map(|(d, t)| row(vec![cell(crate::talk::day_text(*d)), cell(t)])).collect();
    let mut history_blocks = vec![table("What has happened", &["Date", "Event"], hist, "Nothing yet.")];
    if let Some(c) = cap.and_then(|c| world.player(c)) {
        history_blocks.insert(
            0,
            facts(
                "The captain",
                vec![
                    fact("Name", c.person.full_name()),
                    fact("Leadership", c.attributes.leadership.to_string()),
                    fact("Trust in you", relations::get(world, career, Who::Player(c.id), Who::User).trust.to_string()),
                    fact("Mood", crate::talk::events::mood_word(career.talk.mood(c.id))),
                ],
            ),
        );
    }

    Page {
        key: "captaincy".into(),
        title: "Captaincy".into(),
        intro: "The club captain, vice-captain and third captain, the set-piece leaders, and what the captain does for you.".into(),
        tabs: vec![
            tab("group", "Leadership group", group).badge(badge(world, career)),
            tab("candidates", "Choose captains", candidates),
            tab("setpieces", "Set-piece leaders", set_pieces),
            tab("history", "The captain's log", history_blocks),
        ],
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "appoint" => {
            let id = arg_id(args, "player")?;
            let role = arg_str(args, "role")?.to_string();
            appoint(world, career, id, &role)
        }
        "relay" => {
            let m = arg_str(args, "message")?.to_string();
            relay(world, career, &m)
        }
        _ => Err(format!("Unknown command {command}.")),
    }
}
