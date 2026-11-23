//! The medical centre: every injury gets a name and a body part, the
//! manager chooses the treatment, and the staff rate each player's risk.
//!
//! The days a player is out still live in `PlayerState::injury_days`; this
//! module only describes them and lets the player's club act on them. The
//! standard treatment changes nothing, so clubs run by the game play as
//! before.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, cell, fact, facts, note, pcell, row, tab, table, toned, Page};
use crate::career::{market, Career};
use crate::date::Date;
use crate::model::{Id, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum BodyPart {
    Head,
    Shoulder,
    Back,
    Ribs,
    Groin,
    Hip,
    Thigh,
    Hamstring,
    Knee,
    Calf,
    Ankle,
    Foot,
    General,
}

impl BodyPart {
    pub fn label(self) -> &'static str {
        match self {
            BodyPart::Head => "Head",
            BodyPart::Shoulder => "Shoulder",
            BodyPart::Back => "Back",
            BodyPart::Ribs => "Ribs",
            BodyPart::Groin => "Groin",
            BodyPart::Hip => "Hip",
            BodyPart::Thigh => "Thigh",
            BodyPart::Hamstring => "Hamstring",
            BodyPart::Knee => "Knee",
            BodyPart::Calf => "Calf",
            BodyPart::Ankle => "Ankle",
            BodyPart::Foot => "Foot",
            BodyPart::General => "General",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Treatment {
    /// The club's physios: the days the injury was given.
    #[default]
    Physio,
    /// An outside specialist: costs money, a fifth quicker.
    Specialist,
    /// Back early on painkillers: fit now, fragile for three weeks.
    Rushed,
}

impl Treatment {
    pub fn label(self) -> &'static str {
        match self {
            Treatment::Physio => "Club physios",
            Treatment::Specialist => "Specialist",
            Treatment::Rushed => "Rushed back",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Injury {
    pub name: String,
    pub part: BodyPart,
    pub total_days: u16,
    pub since: Date,
    #[serde(default)]
    pub treatment: Treatment,
    /// The same body part as an earlier injury.
    #[serde(default)]
    pub recurrence: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PastInjury {
    pub player: Id,
    pub name: String,
    pub part: BodyPart,
    pub days: u16,
    pub since: Date,
    pub treatment: Treatment,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Medical {
    /// Injuries being treated now, by player.
    #[serde(default)]
    pub open: BTreeMap<Id, Injury>,
    /// The career club's finished injuries, oldest first.
    #[serde(default)]
    pub history: Vec<PastInjury>,
    /// Players rushed back: more easily hurt until this date.
    #[serde(default)]
    pub fragile: BTreeMap<Id, Date>,
    /// Body parts each player has hurt before (every club, counts only).
    #[serde(default)]
    pub parts: BTreeMap<Id, Vec<BodyPart>>,
}

const HISTORY: usize = 300;
crate::knobs! {
    KNOBS in "medical", group "medical", section "Medical centre";
    /// Extra injury proneness while a rushed player is fragile.
    pub FRAGILE_RISK: u8 = 25;
}

/// (name, body part) by how long the injury lasts.
fn catalogue(days: u16) -> &'static [(&'static str, BodyPart)] {
    use BodyPart::*;
    match days {
        0..=4 => &[
            ("Dead leg", Thigh),
            ("Bruised shin", Calf),
            ("Tight hamstring", Hamstring),
            ("Stiff back", Back),
            ("Bruised foot", Foot),
            ("Minor knock", General),
        ],
        5..=13 => {
            &[("Twisted ankle", Ankle), ("Groin strain", Groin), ("Calf strain", Calf), ("Thigh strain", Thigh), ("Bruised ribs", Ribs), ("Cut head", Head)]
        }
        14..=34 => &[
            ("Pulled hamstring", Hamstring),
            ("Sprained ankle ligaments", Ankle),
            ("Sprained knee", Knee),
            ("Hip flexor strain", Hip),
            ("Sprained shoulder", Shoulder),
            ("Back spasm", Back),
            ("Concussion", Head),
        ],
        35..=89 => &[
            ("Torn hamstring", Hamstring),
            ("Torn calf muscle", Calf),
            ("Broken bone in the foot", Foot),
            ("Damaged knee cartilage", Knee),
            ("Hernia", Groin),
            ("Dislocated shoulder", Shoulder),
            ("Cracked ribs", Ribs),
        ],
        _ => &[("Torn knee ligaments", Knee), ("Broken leg", Calf), ("Ruptured Achilles tendon", Ankle), ("Broken ankle", Ankle), ("Torn thigh muscle", Thigh)],
    }
}

/// Gives every injured player without a record a named injury, and files
/// the ones that have healed. Safe to call at any time.
pub fn sync(world: &World, career: &mut Career) {
    let today = career.date;
    let seed = career.seed;
    let hurt: Vec<(Id, u16)> = career.players.iter().filter(|(_, s)| s.injury_days > 0).map(|(id, s)| (*id, s.injury_days)).collect();
    let m = &mut career.extra.medical;
    for (id, days) in &hurt {
        if let Some(i) = m.open.get_mut(id) {
            // A fresh, longer injury on top of the old one.
            if *days > i.total_days {
                m.open.remove(id);
            } else {
                continue;
            }
        }
        let mut rng = Rng::new(seed ^ hash_str(&format!("injury-{id}-{today}")));
        let list = catalogue(*days);
        let before = m.parts.entry(*id).or_default();
        // A body part hurt before is twice as likely to go again.
        let weights: Vec<f64> = list.iter().map(|(_, part)| if before.contains(part) { 2.0 } else { 1.0 }).collect();
        let (name, part) = list[rng.weighted_index(&weights)];
        let recurrence = before.contains(&part);
        before.push(part);
        m.open.insert(*id, Injury { name: name.to_string(), part, total_days: *days, since: today, treatment: Treatment::Physio, recurrence });
    }
    let healed: Vec<Id> = m.open.keys().copied().filter(|id| !hurt.iter().any(|(h, _)| h == id)).collect();
    for id in healed {
        let Some(i) = m.open.remove(&id) else { continue };
        if world.player(id).is_some_and(|p| p.club_id == Some(career.club_id)) {
            m.history.push(PastInjury { player: id, name: i.name, part: i.part, days: i.total_days, since: i.since, treatment: i.treatment });
        }
    }
    if m.history.len() > HISTORY {
        let cut = m.history.len() - HISTORY;
        m.history.drain(..cut);
    }
    m.fragile.retain(|_, until| *until > today);
    m.open.retain(|id, _| world.player(*id).is_some());
}

/// "a pulled hamstring" for a message, when the injury is on file.
pub fn describe(career: &Career, player: Id) -> Option<String> {
    career.extra.medical.open.get(&player).map(|i| lower_first(&i.name))
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Extra injury proneness for a player rushed back too soon.
pub fn fragile_risk(career: &Career, player: Id) -> u8 {
    if career.extra.medical.fragile.contains_key(&player) {
        FRAGILE_RISK()
    } else {
        0
    }
}

fn can_treat(career: &Career) -> bool {
    (career.seat.manager || career.seat.owner || career.seat.director) && !career.sacked
}

fn specialist_cost(world: &World, player: Id) -> i64 {
    let wage = world.player(player).and_then(|p| p.contract.as_ref()).map(|c| c.wage_weekly).unwrap_or(500);
    market::round_fee((wage * 2).max(2_000) as f64)
}

pub fn treat(world: &mut World, career: &mut Career, player: Id, treatment: Treatment) -> Result<String, String> {
    if !can_treat(career) {
        return Err("Medical decisions belong to the club's manager.".into());
    }
    let p = world.player(player).ok_or("No such player.")?;
    if p.club_id != Some(career.club_id) {
        return Err("He is not your player.".into());
    }
    let name = p.person.full_name();
    let left = career.players.get(&player).map(|s| s.injury_days).unwrap_or(0);
    let injury = career.extra.medical.open.get(&player).cloned().ok_or("He is not injured.")?;
    if injury.treatment != Treatment::Physio {
        return Err(format!("{name}'s treatment has already been changed once."));
    }
    match treatment {
        Treatment::Physio => Err("He is already with the club's physios.".into()),
        Treatment::Specialist => {
            if left < 7 {
                return Err("A specialist is only worth it for injuries with a week or more to run.".into());
            }
            let cost = specialist_cost(world, player);
            let club = world.clubs.iter_mut().find(|c| c.id == career.club_id).ok_or("no club")?;
            if club.finances.balance < cost {
                return Err(format!("The club cannot afford the {} fee.", market::money(cost)));
            }
            club.finances.balance -= cost;
            if let Some(cs) = career.clubs.get_mut(&career.club_id) {
                cs.ledger.fees_and_bonuses += cost;
            }
            let saved = (left / 5).max(1);
            if let Some(s) = career.players.get_mut(&player) {
                s.injury_days = left - saved;
            }
            if let Some(i) = career.extra.medical.open.get_mut(&player) {
                i.treatment = Treatment::Specialist;
            }
            Ok(format!("{name} has been sent to a specialist for {}. He should be back about {saved} days sooner.", market::money(cost)))
        }
        Treatment::Rushed => {
            if left > 10 || u32::from(left) * 10 > u32::from(injury.total_days) * 4 {
                return Err("He can only be rushed back in the last stretch of his recovery (10 days or fewer, and at least 60% healed).".into());
            }
            if let Some(s) = career.players.get_mut(&player) {
                s.injury_days = 0;
                s.condition = s.condition.min(0.8);
            }
            let until = career.date.add_days(21);
            career.extra.medical.fragile.insert(player, until);
            if let Some(i) = career.extra.medical.open.get_mut(&player) {
                i.treatment = Treatment::Rushed;
            }
            career.talk.shift_mood(player, -3);
            sync(world, career);
            Ok(format!("{name} is back in training early. The physios warn he is more likely to break down again until {until}."))
        }
    }
}

/// Who rates injury risk at the club, best first: 2 a sports scientist,
/// 1 a physio, 0 nobody.
fn risk_staff(world: &World, club: Id) -> u8 {
    let mut best = 0;
    for s in world.club_staff(club) {
        let level = match s.role {
            StaffRole::SportsScientist | StaffRole::HeadOfSportsScience => 2,
            StaffRole::Physio | StaffRole::HeadPhysio | StaffRole::FitnessCoach => 1,
            _ => 0,
        };
        best = best.max(level);
    }
    best
}

/// Injury risk 0 to 100 for one of the club's players.
pub fn risk(world: &World, career: &Career, player: Id, with_science: bool) -> Option<f32> {
    let p = world.player(player)?;
    let s = career.players.get(&player)?;
    let age = world.age(&p.person) as f32;
    let before = career.extra.medical.parts.get(&player).map(|v| v.len()).unwrap_or(0) as f32;
    let mut v = (1.0 - s.condition) * 90.0 + (age - 29.0).max(0.0) * 3.0 + before.min(6.0) * 5.0;
    if career.extra.medical.fragile.contains_key(&player) {
        v += f32::from(FRAGILE_RISK());
    }
    if with_science {
        // Sports scientists also know how injury-prone he is by nature.
        v += (f32::from(p.hidden.injury_proneness) - 50.0) * 0.5;
    }
    Some(v.clamp(0.0, 100.0))
}

fn risk_word(v: f32) -> (&'static str, &'static str) {
    if v >= 55.0 {
        ("High", "bad")
    } else if v >= 30.0 {
        ("Raised", "ok")
    } else {
        ("Low", "good")
    }
}

pub fn badge(world: &World, career: &Career) -> usize {
    career
        .extra
        .medical
        .open
        .iter()
        .filter(|(id, i)| {
            i.treatment == Treatment::Physio
                && world.player(**id).is_some_and(|p| p.club_id == Some(career.club_id))
                && career.players.get(*id).is_some_and(|s| s.injury_days >= 7)
        })
        .count()
}

pub fn page(world: &World, career: &Career) -> Page {
    let club = career.club_id;
    let can = can_treat(career);
    let mut injured = Vec::new();
    for p in world.squad(club) {
        let Some(s) = career.players.get(&p.id).filter(|s| s.injury_days > 0) else { continue };
        let i = career.extra.medical.open.get(&p.id);
        let mut r = row(vec![
            pcell(world, p.id),
            cell(i.map(|i| i.name.clone()).unwrap_or_else(|| "Injury".into()))
                .tone(if i.is_some_and(|i| i.recurrence) { "bad" } else { "" })
                .tip(if i.is_some_and(|i| i.recurrence) { "He has hurt this part of the body before." } else { "" }),
            cell(i.map(|i| i.part.label()).unwrap_or("")),
            cell(i.map(|i| i.since.to_string()).unwrap_or_default()),
            cell(format!("{} days", s.injury_days)),
            cell(i.map(|i| i.treatment.label()).unwrap_or("Club physios")),
        ]);
        if can && i.is_some_and(|i| i.treatment == Treatment::Physio) {
            let cost = specialist_cost(world, p.id);
            r = r.act(
                act("Specialist", "treat")
                    .arg("player", p.id)
                    .arg("treatment", "specialist")
                    .tip(format!("Costs {} and cuts the time left by a fifth.", market::money(cost)))
                    .off((s.injury_days < 7).then(|| "Only for injuries with a week or more to run.".to_string())),
            );
            let total = i.map(|i| i.total_days).unwrap_or(s.injury_days);
            let late = s.injury_days <= 10 && u32::from(s.injury_days) * 10 <= u32::from(total) * 4;
            r = r.act(
                act("Rush back", "treat")
                    .arg("player", p.id)
                    .arg("treatment", "rushed")
                    .confirm("He will be available at once, but more likely to get hurt again for three weeks, and he will not thank you for it.")
                    .tip("Available now; fragile for three weeks.")
                    .off((!late).then(|| "Only in the last stretch of a recovery.".to_string())),
            );
        }
        injured.push(r);
    }
    let level = risk_staff(world, club);
    let mut risks: Vec<(f32, crate::career::pages::Row)> = Vec::new();
    if level > 0 {
        for p in world.squad(club).filter(|p| p.squad == SquadRole::Senior) {
            let Some(v) = risk(world, career, p.id, level >= 2) else { continue };
            let (word, tone) = risk_word(v);
            let cond = career.players.get(&p.id).map(|s| s.condition).unwrap_or(1.0);
            let before = career.extra.medical.parts.get(&p.id).map(|v| v.len()).unwrap_or(0);
            let why = if career.extra.medical.fragile.contains_key(&p.id) {
                "Rushed back from injury"
            } else if cond < 0.75 {
                "Tired"
            } else if before >= 3 {
                "Injury history"
            } else if world.age(&p.person) >= 32 {
                "Age"
            } else {
                ""
            };
            risks.push((
                v,
                row(vec![pcell(world, p.id), cell(word).tone(tone), cell(format!("{}%", (cond * 100.0).round())), cell(before.to_string()), cell(why)]),
            ));
        }
    }
    risks.sort_by(|a, b| b.0.total_cmp(&a.0));
    let risk_note = match level {
        0 => toned("Nobody at the club can rate injury risk. Hire a physio, a fitness coach or a sports scientist.", "bad"),
        1 => note("Rated by the physios from fitness, age and injury history. A sports scientist would also know who is injury-prone by nature."),
        _ => note("Rated by the sports science team from fitness, age, injury history and how injury-prone each player is."),
    };
    let history: Vec<_> = career
        .extra
        .medical
        .history
        .iter()
        .rev()
        .take(80)
        .map(|h| {
            row(vec![
                pcell(world, h.player),
                cell(h.name.clone()),
                cell(h.part.label()),
                cell(h.since.to_string()),
                cell(format!("{} days", h.days)),
                cell(h.treatment.label()),
            ])
        })
        .collect();
    let mut by_part: BTreeMap<BodyPart, u32> = BTreeMap::new();
    for h in &career.extra.medical.history {
        *by_part.entry(h.part).or_default() += 1;
    }
    let mut parts: Vec<_> = by_part.into_iter().collect();
    parts.sort_by(|a, b| b.1.cmp(&a.1));
    let out = injured.len();
    Page {
        title: "Medical centre".into(),
        intro: "Who is injured, what with, and how they are being treated.".into(),
        tabs: vec![
            tab(
                "injured",
                "Injured",
                vec![
                    table("Treatment room", &["Player", "Injury", "Body part", "Since", "Time left", "Treatment"], injured, "Nobody is injured."),
                    note("The club's physios are the default and change nothing. A specialist costs money and shortens the lay-off. Rushing a player back makes him available now at a risk."),
                ],
            )
            .badge(out),
            tab("risk", "Injury risk", vec![risk_note, table("First team", &["Player", "Risk", "Condition", "Past injuries", "Main reason"], risks.into_iter().map(|r| r.1).collect(), "No ratings yet.")]),
            tab(
                "history",
                "History",
                vec![
                    facts("Injuries by body part", parts.into_iter().map(|(p, n)| fact(p.label(), n.to_string())).collect()),
                    table("Past injuries", &["Player", "Injury", "Body part", "Date", "Out for", "Treatment"], history, "No injuries on file yet."),
                ],
            ),
        ],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "treat" => {
            let player = pages::arg_id(args, "player")?;
            let t = match pages::arg_str(args, "treatment")? {
                "specialist" => Treatment::Specialist,
                "rushed" => Treatment::Rushed,
                _ => Treatment::Physio,
            };
            treat(world, career, player, t)
        }
        _ => Err("Unknown medical command.".into()),
    }
}
