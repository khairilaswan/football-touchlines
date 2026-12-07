//! Discipline: incidents (a straight red card, late for training, a
//! training-ground bust-up, criticising the club in public), what the
//! manager does about each, and a code of conduct that deals with them
//! automatically.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, cell, fact, facts, meter, note, pcell, row, select, tab, table, Page};
use crate::career::{market, Career};
use crate::date::Date;
use crate::model::{Id, SquadRole, World};
use crate::rng::{hash_str, Rng};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    RedCard,
    Late,
    BustUp,
    Criticism,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::RedCard, Kind::Late, Kind::BustUp, Kind::Criticism];
    pub fn key(self) -> &'static str {
        match self {
            Kind::RedCard => "red_card",
            Kind::Late => "late",
            Kind::BustUp => "bust_up",
            Kind::Criticism => "criticism",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::RedCard => "Sent off for violent conduct or dissent",
            Kind::Late => "Late for training",
            Kind::BustUp => "Training-ground bust-up",
            Kind::Criticism => "Criticised the club in public",
        }
    }
    /// The punishment most of the dressing room would call fair (see `Step`).
    fn fair(self, repeat: bool) -> u8 {
        let base = match self {
            Kind::Late => 1,
            Kind::RedCard | Kind::BustUp | Kind::Criticism => 2,
        };
        base + u8::from(repeat)
    }
}

/// 0 let it go, 1 a warning, 2 a week's wages, 3 two weeks' wages.
pub const STEPS: [&str; 4] = ["Let it go", "Warning", "Fine: one week's wages", "Fine: two weeks' wages"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Incident {
    pub id: u32,
    pub player: Id,
    pub date: Date,
    pub kind: Kind,
    #[serde(default)]
    pub step: Option<u8>,
    #[serde(default)]
    pub outcome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Discipline {
    #[serde(default)]
    pub incidents: Vec<Incident>,
    #[serde(default)]
    pub next_id: u32,
    /// The code of conduct: the step applied without asking, per kind
    /// (in `Kind::ALL` order); None asks the manager each time.
    #[serde(default)]
    pub code: [Option<u8>; 4],
    /// How well the squad keeps to the rules, 0 to 100.
    #[serde(default = "sixty")]
    pub standard: f32,
    #[serde(default)]
    pub fines: i64,
    /// Incidents from people's own time, raised the next time the day runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending: Vec<(Id, Kind)>,
}

fn sixty() -> f32 {
    60.0
}

impl Default for Discipline {
    fn default() -> Self {
        Discipline { incidents: vec![], next_id: 0, code: [None; 4], standard: 60.0, fines: 0, pending: vec![] }
    }
}

fn can(career: &Career) -> bool {
    career.seat.manager && !career.sacked
}

fn repeat(career: &Career, player: Id, kind: Kind, before: u32) -> bool {
    career.extra.discipline.incidents.iter().any(|i| i.player == player && i.kind == kind && i.id != before && i.date.days_until(career.date) <= 365)
}

fn raise(world: &mut World, career: &mut Career, player: Id, kind: Kind) {
    if world.player(player).is_none_or(|p| p.club_id != Some(career.club_id)) {
        return;
    }
    let d = &mut career.extra.discipline;
    d.next_id += 1;
    let id = d.next_id;
    let date = career.date;
    d.incidents.push(Incident { id, player, date, kind, step: None, outcome: String::new() });
    if d.incidents.len() > 60 {
        d.incidents.remove(0);
    }
    let idx = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    let name = world.player(player).map(|p| p.person.full_name()).unwrap_or_default();
    match career.extra.discipline.code[idx] {
        Some(step) if career.seat.manager => {
            let text = apply(world, career, id, step).unwrap_or_default();
            career.message(
                "Assistant manager",
                &format!("Discipline: {name}"),
                format!("{}: {name}. Dealt with under the code of conduct. {text}", kind.label()),
            );
        }
        _ if career.seat.manager => {
            career.message(
                "Assistant manager",
                &format!("Discipline: {name}"),
                format!("{}: {name}. What do you want to do about it? See the Discipline screen.", kind.label()),
            );
        }
        _ => {}
    }
}

fn apply(world: &mut World, career: &mut Career, id: u32, step: u8) -> Result<String, String> {
    let step = step.min(3);
    let inc = career.extra.discipline.incidents.iter().find(|i| i.id == id && i.step.is_none()).cloned().ok_or("That has already been dealt with.")?;
    let p = world.player(inc.player).ok_or("He has left the club.")?.clone();
    let name = p.person.full_name();
    let fair = inc.kind.fair(repeat(career, inc.player, inc.kind, id)).min(3);
    let h = &p.hidden.personality;
    let wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
    let fine = match step {
        2 => wage,
        3 => wage * 2,
        _ => 0,
    };
    // How he takes it, and what it does to the standard of the group.
    let (mood, standard, text) = if step > fair {
        let d = -(3 * i32::from(step - fair)) - i32::from(h.temperament < 40) * 2;
        (d, 1.0, format!("{name} thinks that is harsh and has taken it badly."))
    } else if step == fair {
        if h.professionalism >= 55 {
            (0, 3.0, format!("{name} accepts it and has apologised."))
        } else {
            (-1, 3.0, format!("{name} is not pleased, but the squad thinks it fair."))
        }
    } else if step == 0 {
        (1, -4.0, format!("{name} is relieved. Some of the senior players wonder where the line is."))
    } else {
        (0, -1.0, format!("{name} got off lightly, and knows it."))
    };
    career.talk.shift_mood(inc.player, mood);
    // Punished harder than he thinks fair: he trusts the manager less,
    // remembers the harsh fine, and may knock on the door to complain; a
    // fair punishment earns some respect.
    if step > fair {
        let over = i32::from(step - fair);
        let who = crate::talk::Who::Player(inc.player);
        crate::talk::relations::adjust(career, who, crate::talk::Who::User, -4 * over, -over, 0);
        let what = format!("given a harsh punishment ({}) for {}", STEPS[usize::from(step)].to_lowercase(), inc.kind.label().to_lowercase());
        crate::talk::memory::remember(career, who, crate::talk::memory::Kind::Criticism, &[crate::talk::Who::User], &what, (-3 * over).clamp(-8, -1) as i8, 7);
        if over >= 2 || h.temperament < 45 {
            let reason = format!("{name} feels his punishment ({}) was unfair and wants to speak with you.", STEPS[usize::from(step)].to_lowercase());
            crate::talk::initiative::ask(
                world,
                career,
                crate::talk::initiative::Ask::new(who, crate::talk::comms::Subject::Discipline, &reason, format!("discipline-{}-{id}", inc.player)),
            );
        }
    } else if step == fair && step > 0 {
        crate::talk::relations::adjust(career, crate::talk::Who::Player(inc.player), crate::talk::Who::User, 0, 2, 0);
    }
    let d = &mut career.extra.discipline;
    d.standard = (d.standard + standard).clamp(0.0, 100.0);
    d.fines += fine;
    if fine > 0 {
        let club = career.club_id;
        // Fines go to the club.
        if let Some(cs) = career.clubs.get_mut(&club) {
            cs.ledger.fines += fine;
        }
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
            c.finances.balance += fine;
        }
    }
    let outcome = format!("{}. {text}", STEPS[usize::from(step)]);
    if let Some(i) = career.extra.discipline.incidents.iter_mut().find(|i| i.id == id) {
        i.step = Some(step);
        i.outcome = outcome.clone();
    }
    Ok(if fine > 0 { format!("{outcome} The fine is {}.", market::money(fine)) } else { outcome })
}

pub fn handle(world: &mut World, career: &mut Career, id: u32, step: u8) -> Result<String, String> {
    if !can(career) {
        return Err("The manager deals with discipline.".into());
    }
    apply(world, career, id, step)
}

pub fn set_code(career: &mut Career, kind: usize, step: Option<u8>) -> Result<String, String> {
    if !can(career) {
        return Err("The manager sets the code of conduct.".into());
    }
    if kind >= 4 {
        return Err("Unknown rule.".into());
    }
    career.extra.discipline.code[kind] = step.map(|s| s.min(3));
    Ok("The code of conduct has been updated.".into())
}

/// A straight red card in a competitive match (called per player).
pub fn sent_off(world: &mut World, career: &mut Career, player: Id) {
    if career.seat.at_club() && !career.sacked {
        raise(world, career, player, Kind::RedCard);
    }
}

/// An incident from someone's own time (late after a night out, a row in
/// town), raised when the day's discipline runs.
pub fn queue(career: &mut Career, player: Id, kind: Kind) {
    if career.extra.discipline.pending.len() < 20 {
        career.extra.discipline.pending.push((player, kind));
    }
}

pub fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        career.extra.discipline.pending.clear();
        return;
    }
    for (player, kind) in std::mem::take(&mut career.extra.discipline.pending) {
        raise(world, career, player, kind);
    }
    let today = career.date;
    // Left for a week, an incident is let go.
    let stale: Vec<u32> = career.extra.discipline.incidents.iter().filter(|i| i.step.is_none() && i.date.days_until(today) >= 7).map(|i| i.id).collect();
    for id in stale {
        let _ = apply(world, career, id, 0);
    }
    if today.weekday() != 0 {
        return;
    }
    // Monday: what happened in the week. A slack squad offends more often.
    let slack = f64::from(1.4 - career.extra.discipline.standard / 100.0);
    let ids: Vec<Id> = world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior && p.club_id == Some(career.club_id)).map(|p| p.id).collect();
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("discipline-{today}")));
    for id in ids {
        let Some(h) = world.player(id).map(|p| p.hidden.personality.clone()) else { continue };
        let mood = career.talk.mood(id);
        let kind = if h.professionalism < 40 && rng.chance(crate::talk::life_tune::variety::MONDAY_LATE() * slack) {
            Some(Kind::Late)
        } else if h.temperament < 35 && rng.chance(0.01 * slack) {
            Some(Kind::BustUp)
        } else if mood < -40 && h.controversy > 60 && rng.chance(0.03 * slack) {
            Some(Kind::Criticism)
        } else {
            None
        };
        if let Some(k) = kind {
            raise(world, career, id, k);
        }
    }
    // Standards drift back to the middle.
    let d = &mut career.extra.discipline;
    d.standard += (60.0 - d.standard) * 0.02;
}

pub fn badge(career: &Career) -> usize {
    if !career.seat.manager {
        return 0;
    }
    career.extra.discipline.incidents.iter().filter(|i| i.step.is_none()).count()
}

pub fn page(world: &World, career: &Career) -> Page {
    let d = &career.extra.discipline;
    let ok = can(career);
    let open = d
        .incidents
        .iter()
        .filter(|i| i.step.is_none())
        .map(|i| {
            let again = repeat(career, i.player, i.kind, i.id);
            let mut r = row(vec![
                cell(i.date.to_string()),
                pcell(world, i.player),
                cell(i.kind.label()),
                cell(if again { "Not the first time this year" } else { "First time" }).tone(if again { "bad" } else { "" }),
            ]);
            if ok {
                for (s, label) in STEPS.iter().enumerate() {
                    r = r.act(act(label, "handle").arg("id", i.id).arg("step", s as i64));
                }
            }
            r
        })
        .collect();
    let past = d
        .incidents
        .iter()
        .rev()
        .filter(|i| i.step.is_some())
        .take(25)
        .map(|i| row(vec![cell(i.date.to_string()), pcell(world, i.player), cell(i.kind.label()), cell(i.outcome.clone())]))
        .collect();
    let rules = Kind::ALL
        .iter()
        .enumerate()
        .map(|(k, kind)| {
            let cur = d.code[k];
            let mut r = row(vec![
                cell(kind.label()),
                cell(cur.map(|s| STEPS[usize::from(s)]).unwrap_or("Ask me each time")),
                cell(format!("Usually seen as fair: {}", STEPS[usize::from(kind.fair(false))].to_lowercase())),
            ]);
            if ok {
                let mut options = vec![("ask".to_string(), "Ask me each time".to_string())];
                options.extend(STEPS.iter().enumerate().map(|(s, l)| (s.to_string(), l.to_string())));
                r = r.act(act("Change", "code").arg("kind", k as i64).input(select(
                    "step",
                    "When this happens",
                    options,
                    &cur.map(|s| s.to_string()).unwrap_or_else(|| "ask".into()),
                )));
            }
            r
        })
        .collect();
    Page {
        title: "Discipline".into(),
        intro: "What players have done, what you did about it, and the rules that deal with it for you.".into(),
        tabs: vec![
            tab(
                "open",
                "Incidents",
                vec![
                    meter("Standards in the squad", d.standard, format!("{:.0} of 100", d.standard)),
                    note("Punish fairly and standards rise, so less goes wrong. Let things go and they slip. Too harsh, and the player's morale pays for it; the hot-headed take it worst. An incident left for a week is let go."),
                    table("Waiting for you", &["Date", "Player", "What happened", "History"], open, "Nothing is waiting."),
                    table("Dealt with", &["Date", "Player", "What happened", "Outcome"], past, "Nothing yet."),
                ],
            )
            .badge(badge(career)),
            tab(
                "code",
                "Code of conduct",
                vec![
                    note("Set a punishment here and it is applied as soon as the thing happens, without asking you."),
                    table("Rules", &["When a player is", "The club will", ""], rules, ""),
                    facts("This season", vec![fact("Fines collected", market::money(d.fines))]),
                ],
            ),
        ],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "handle" => handle(world, career, pages::arg_i64(args, "id")? as u32, pages::arg_i64(args, "step")?.clamp(0, 3) as u8),
        "code" => {
            let step = match args.get("step").and_then(|v| v.as_str()) {
                Some("ask") | None => None,
                Some(s) => Some(s.parse::<u8>().map_err(|_| "Unknown step.")?),
            };
            set_code(career, pages::arg_i64(args, "kind")?.clamp(0, 3) as usize, step)
        }
        _ => Err("Unknown discipline command.".into()),
    }
}
