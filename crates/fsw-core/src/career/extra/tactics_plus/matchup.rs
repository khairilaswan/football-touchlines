//! Head-to-head preview and the counter-tactic builder.
//!
//! The preview lays both teams' shapes on one pitch (ours with the ball
//! against theirs without it, and the other way round), counts the players
//! in each zone and finds the individual duels that should decide the match.
//! The counter builder reads the opponent's plan and proposes changes to
//! beat it; the manager picks the ones he wants and applies them or saves
//! the result as a new tactic. AI managers use the same counters (see
//! `memory`).

use serde::Serialize;

use crate::career::sheets::build_sheet;
use crate::career::Career;
use crate::matchsim::{MatchPlayer, TeamSheet};
use crate::model::{Id, Position, World};
use crate::tactics::zones::{self, ZONES_X, ZONES_Y};
use crate::tactics::{Amount, BuildUp, Distribution, Focus, Instructions, OnLoss, OnWin, OppInstruction, Reception, SavedTactic, Slot, Tactic};

crate::knobs! {
    KNOBS in "tactics.matchup", group "tactics", section "Head-to-head and counter tactics";
    /// How far up the pitch a side's shape sits with the ball (added to the slot depth, share of the pitch).
    pub WITH_BALL_PUSH: f32 = 0.22 => [0.0, 0.4];
    /// Attribute gap (1 to 100 scale) that makes a duel worth a mention.
    pub DUEL_EDGE: f32 = 8.0 => [1.0, 30.0];
    /// Size of each change the counter builder makes to a slider (0 to 100 scale).
    pub STEP: f32 = 15.0 => [0.0, 40.0];
}

/// One player on the preview pitch, in our frame (x towards their goal).
#[derive(Debug, Clone, Serialize)]
pub struct Dot {
    pub id: Id,
    pub name: String,
    pub number: u8,
    pub position: Position,
    pub x: f32,
    pub y: f32,
}

/// Players in one zone of a 3 x 3 grid (thirds by lanes).
#[derive(Debug, Clone, Serialize)]
pub struct ZoneCount {
    /// 0 our third, 1 middle, 2 their third.
    pub third: u8,
    /// 0 left, 1 centre, 2 right (as we attack).
    pub lane: u8,
    pub us: u8,
    pub them: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct Duel {
    pub ours: Id,
    pub our_name: String,
    pub theirs: Id,
    pub their_name: String,
    /// Where on the pitch, in words.
    pub area: String,
    /// What decides it ("pace", "in the air"...).
    pub contest: String,
    /// Positive when we have the edge.
    pub edge: f32,
    pub text: String,
}

/// A change the counter builder proposes.
#[derive(Debug, Clone, Serialize)]
pub struct Change {
    pub key: String,
    pub label: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    pub club: Id,
    pub club_name: String,
    pub formation: String,
    pub their_formation: String,
    /// Our attack against their defence.
    pub attack_us: Vec<Dot>,
    pub attack_them: Vec<Dot>,
    pub attack_zones: Vec<ZoneCount>,
    /// Their attack against our defence.
    pub defend_us: Vec<Dot>,
    pub defend_them: Vec<Dot>,
    pub defend_zones: Vec<ZoneCount>,
    pub duels: Vec<Duel>,
    pub notes: Vec<String>,
    pub counter: Vec<Change>,
    /// A manager who remembers beating... or being beaten by your plan.
    pub memory: Option<String>,
}

fn opponent(career: &Career, club: Option<Id>) -> Option<Id> {
    club.or_else(|| career.next_fixture().map(|f| if f.home == career.club_id { f.away } else { f.home }))
}

fn dots(sheet: &TeamSheet, with_ball: bool, mirror: bool) -> Vec<Dot> {
    let slots: &[Slot] = if with_ball || sheet.oop_slots.is_empty() { &sheet.slots } else { &sheet.oop_slots };
    let line = (f32::from(sheet.instructions.line_height) - 50.0) / 250.0;
    slots
        .iter()
        .zip(sheet.starters.iter())
        .map(|(s, p)| {
            let depth = if s.position == Position::GK {
                0.04
            } else if with_ball {
                (s.x + WITH_BALL_PUSH() + line * 0.5).clamp(0.05, 0.95)
            } else {
                (s.x * 0.85 + line).clamp(0.05, 0.8)
            };
            let (x, y) = if mirror { (1.0 - depth, 1.0 - s.y) } else { (depth, s.y) };
            Dot { id: p.id, name: p.name.clone(), number: p.number, position: s.position, x, y }
        })
        .collect()
}

fn grid(us: &[Dot], them: &[Dot]) -> Vec<ZoneCount> {
    let at = |d: &Dot| ((d.x.clamp(0.0, 0.999) * 3.0) as u8, (d.y.clamp(0.0, 0.999) * 3.0) as u8);
    let mut out = Vec::new();
    for third in 0..3u8 {
        for lane in 0..3u8 {
            let n = |v: &[Dot]| v.iter().filter(|d| d.position != Position::GK && at(d) == (third, lane)).count() as u8;
            out.push(ZoneCount { third, lane, us: n(us), them: n(them) });
        }
    }
    out
}

fn area(x: f32, y: f32) -> String {
    let lane = if y < 0.33 {
        "on our left"
    } else if y > 0.67 {
        "on our right"
    } else {
        "through the middle"
    };
    let depth = if x > 0.66 {
        "in their half"
    } else if x < 0.34 {
        "in our half"
    } else {
        "in midfield"
    };
    format!("{depth}, {lane}")
}

fn player<'a>(sheet: &'a TeamSheet, id: Id) -> Option<&'a MatchPlayer> {
    sheet.starters.iter().find(|p| p.id == id)
}

/// The duel between an attacker and the defender facing him.
fn duel(att: &MatchPlayer, def: &MatchPlayer, wide: bool) -> (String, f32) {
    let a = &att.attributes;
    let d = &def.attributes;
    let f = |v: u8| f32::from(v);
    let options = [
        ("pace", (f(a.pace) + f(a.acceleration)) / 2.0 - (f(d.pace) + f(d.acceleration)) / 2.0),
        ("one against one", (f(a.dribbling) + f(a.agility)) / 2.0 - (f(d.tackling) + f(d.positioning)) / 2.0),
        (
            if wide { "crosses against the full-back" } else { "in the air" },
            if wide { f(a.crossing) - f(d.marking) } else { (f(a.heading) + f(a.jumping)) / 2.0 - (f(d.heading) + f(d.jumping)) / 2.0 },
        ),
        ("movement", (f(a.off_ball) + f(a.anticipation)) / 2.0 - (f(d.marking) + f(d.concentration)) / 2.0),
    ];
    options.into_iter().max_by(|x, y| x.1.abs().total_cmp(&y.1.abs())).map(|(k, v)| (k.to_string(), v)).unwrap()
}

fn duels(ours: &TeamSheet, theirs: &TeamSheet, our_dots: &[Dot], their_dots: &[Dot], attacking: bool) -> Vec<Duel> {
    let mut out = Vec::new();
    let attackers = our_dots.iter().filter(|d| d.position != Position::GK && d.x > 0.45);
    for a in attackers {
        let Some(b) = their_dots.iter().filter(|d| d.position != Position::GK).min_by(|p, q| {
            let dp = (p.x - a.x).powi(2) + (p.y - a.y).powi(2);
            let dq = (q.x - a.x).powi(2) + (q.y - a.y).powi(2);
            dp.total_cmp(&dq)
        }) else {
            continue;
        };
        let (Some(pa), Some(pb)) = (player(ours, a.id), player(theirs, b.id)) else { continue };
        let wide = a.y < 0.25 || a.y > 0.75;
        let (contest, edge) = duel(pa, pb, wide);
        if edge.abs() < DUEL_EDGE() {
            continue;
        }
        let (x, y) = if attacking { (a.x, a.y) } else { (1.0 - a.x, 1.0 - a.y) };
        let on = if contest == "in the air" { contest.clone() } else { format!("on {contest}") };
        let text =
            if edge > 0.0 { format!("{} should beat {} {on}.", pa.name, pb.name) } else { format!("{} will struggle against {} {on}.", pa.name, pb.name) };
        let (ours, our_name, theirs_id, their_name, edge) =
            if attacking { (a.id, pa.name.clone(), b.id, pb.name.clone(), edge) } else { (b.id, pb.name.clone(), a.id, pa.name.clone(), -edge) };
        let text = if attacking {
            text
        } else if edge > 0.0 {
            format!("{our_name} should keep {their_name} quiet ({contest}).")
        } else {
            format!("Danger: {their_name} can beat {our_name} on {contest}.")
        };
        out.push(Duel { ours, our_name, theirs: theirs_id, their_name, area: area(x, y), contest, edge, text });
    }
    out
}

/// The proposed changes against a side playing these instructions.
pub fn counters(their: &Instructions, their_sheet: Option<&TeamSheet>) -> Vec<Change> {
    let mut v = Vec::new();
    let mut add = |key: &str, label: &str, why: String| v.push(Change { key: key.into(), label: label.into(), why });
    let press = u16::from(their.pressing) + u16::from(their.engagement);
    if press >= 130 {
        add(
            "bypass_press",
            "Go long over their press",
            format!("They press hard (pressing {}, engaging high): play over it and use the space behind.", their.pressing),
        );
    } else if press <= 80 {
        add("patient", "Be patient and keep the ball", "They sit off and let us have it: work it, stretch them and wait for the gap.".into());
    }
    if their.line_height >= 65 {
        add("in_behind", "Run in behind their high line", format!("Their line is high ({}): passes into space and runs beyond it.", their.line_height));
    } else if their.line_height <= 35 {
        add("shoot_more", "Shoot from distance and cross early", "Their block is deep: the space is outside the box.".into());
    }
    if their.directness <= 40 && their.tempo <= 55 {
        add("press_high", "Press them high", "They build patiently from the back: hunt the ball near their goal.".into());
    } else if their.directness >= 65 {
        add("drop_deeper", "Drop deeper and win the second balls", "They go long early: give their runners less space behind and win the knock-downs.".into());
    }
    if their.width >= 65 || matches!(their.focus, Focus::Flanks) {
        add("protect_flanks", "Protect the flanks", "They attack wide: paint the wide areas of our half as zones to protect.".into());
    }
    match their.focus {
        Focus::Left => add("protect_right", "Protect our right", "They attack down their left, our right: protect that side.".into()),
        Focus::Right => add("protect_left", "Protect our left", "They attack down their right, our left: protect that side.".into()),
        _ => {}
    }
    if matches!(their.on_win, OnWin::Counter) || u16::from(their.mentality) <= 35 {
        add("rest_defence", "Keep men back against the counter", "They break quickly when they win it: keep the shape and regroup when we lose it.".into());
    } else if matches!(their.on_loss, OnLoss::CounterPress) {
        add("counter", "Break quickly when we win it", "They throw men forward to win it back: get it forward fast when we break their press.".into());
    }
    if let Some(sheet) = their_sheet {
        let star = sheet
            .starters
            .iter()
            .zip(sheet.slots.iter())
            .filter(|(_, s)| !matches!(s.position, Position::GK | Position::CB | Position::LB | Position::RB))
            .max_by_key(|(p, s)| crate::worldgen::players::ability_for(s.position, &p.attributes));
        if let Some((p, _)) = star {
            add(&format!("mark_{}", p.id), &format!("Tight-mark {}", p.name), format!("{} is their best player: mark him tightly and close him down.", p.name));
        }
    }
    v
}

fn step(v: u8, d: f32) -> u8 {
    (f32::from(v) + d).round().clamp(1.0, 100.0) as u8
}

fn paint(cells: &mut Vec<u8>, xs: std::ops::Range<usize>, ys: &[usize]) {
    for x in xs {
        for &y in ys {
            cells.push((y * ZONES_X + x) as u8);
        }
    }
    zones::clean(cells);
}

/// Makes one change to a side's instructions; `strength` 1 is the full
/// change, AI managers who only half-remember use less.
pub fn apply(i: &mut Instructions, opposition: &mut Vec<OppInstruction>, key: &str, strength: f32) {
    let s = STEP() * strength;
    let full = strength >= 0.75;
    match key {
        "bypass_press" => {
            i.directness = step(i.directness, s);
            if full {
                i.build_up = BuildUp::Bypass;
                i.distribution = Distribution::Long;
            }
        }
        "patient" => {
            i.directness = step(i.directness, -s);
            i.tempo = step(i.tempo, -s * 0.6);
            i.width = step(i.width, s * 0.6);
            if full {
                i.patience = crate::tactics::Patience::WorkIntoBox;
            }
        }
        "in_behind" => {
            i.directness = step(i.directness, s * 0.6);
            if full {
                i.reception = Reception::Space;
            }
        }
        "shoot_more" => {
            if full {
                i.shots = Amount::More;
                i.patience = crate::tactics::Patience::EarlyCrosses;
            }
            i.width = step(i.width, s * 0.5);
        }
        "press_high" => {
            i.pressing = step(i.pressing, s);
            i.engagement = step(i.engagement, s);
            if full {
                i.on_loss = OnLoss::CounterPress;
            }
        }
        "drop_deeper" => {
            i.line_height = step(i.line_height, -s);
            i.engagement = step(i.engagement, -s * 0.5);
        }
        "protect_flanks" => paint(&mut i.advanced.painted.protect, 0..3, &[0, ZONES_Y - 1]),
        "protect_left" => paint(&mut i.advanced.painted.protect, 0..3, &[0]),
        "protect_right" => paint(&mut i.advanced.painted.protect, 0..3, &[ZONES_Y - 1]),
        "rest_defence" => {
            i.mentality = step(i.mentality, -s * 0.5);
            if full {
                i.on_loss = OnLoss::Regroup;
            }
        }
        "counter" => {
            if full {
                i.on_win = OnWin::Counter;
            }
            i.tempo = step(i.tempo, s * 0.6);
        }
        k if k.starts_with("mark_") => {
            if let Ok(id) = k[5..].parse::<Id>() {
                opposition.retain(|o| o.player != Some(id));
                opposition.push(OppInstruction { player: Some(id), tight: true, press: 1, ..Default::default() });
            }
        }
        _ => {}
    }
}

/// The preview against a club (the next opponent when none is given).
pub fn preview(world: &World, career: &Career, club: Option<Id>) -> Result<Preview, String> {
    let opp = opponent(career, club).ok_or("There is no opponent to preview: pick a club.")?;
    if opp == career.club_id {
        return Err("Pick another club.".into());
    }
    let us = build_sheet(world, career, career.club_id, false);
    let them = build_sheet(world, career, opp, true);
    let (au, at) = (dots(&us, true, false), dots(&them, false, true));
    let (du, dt) = (dots(&us, false, false), dots(&them, true, true));
    let attack_zones = grid(&au, &at);
    let defend_zones = grid(&du, &dt);
    let mut ds = duels(&us, &them, &au, &at, true);
    ds.extend(duels(
        &them,
        &us,
        &dt.iter().map(|d| Dot { x: 1.0 - d.x, y: 1.0 - d.y, ..d.clone() }).collect::<Vec<_>>(),
        &du.iter().map(|d| Dot { x: 1.0 - d.x, y: 1.0 - d.y, ..d.clone() }).collect::<Vec<_>>(),
        false,
    ));
    ds.sort_by(|a, b| b.edge.abs().total_cmp(&a.edge.abs()));
    ds.truncate(8);
    let mut notes = Vec::new();
    let mid = |z: &[ZoneCount]| z.iter().filter(|c| c.third == 1).fold((0, 0), |a, c| (a.0 + c.us, a.1 + c.them));
    let (mu, mt) = mid(&attack_zones);
    if mu > mt {
        notes.push(format!("We have the extra man in midfield with the ball ({mu} against {mt})."));
    } else if mt > mu {
        notes.push(format!("They outnumber us in midfield when we have the ball ({mt} against {mu}): go round or over them."));
    }
    for c in attack_zones.iter().filter(|c| c.third == 2 && c.us > c.them) {
        let lane = ["left", "centre", "right"][usize::from(c.lane)];
        notes.push(format!("Overload on the {lane} of their third: {} of ours against {} of theirs.", c.us, c.them));
    }
    for c in defend_zones.iter().filter(|c| c.third == 0 && c.them > c.us) {
        let lane = ["left", "centre", "right"][usize::from(c.lane)];
        notes.push(format!("They outnumber us on the {lane} of our third when they attack ({} against {}).", c.them, c.us));
    }
    let memory = super::memory::note(world, career, opp);
    Ok(Preview {
        club: opp,
        club_name: world.club(opp).map(|c| c.name.clone()).unwrap_or_default(),
        formation: us.formation.clone(),
        their_formation: them.formation.clone(),
        attack_us: au,
        attack_them: at,
        attack_zones,
        defend_us: du,
        defend_them: dt,
        defend_zones,
        duels: ds,
        notes,
        counter: counters(&them.instructions, Some(&them)),
        memory,
    })
}

/// Builds the counter-tactic: the chosen changes (all when none are given)
/// on top of the club's tactic, applied now or saved as a new tactic.
pub fn build_counter(world: &World, career: &mut Career, club: Option<Id>, keys: Option<Vec<String>>, save: bool) -> Result<String, String> {
    if !career.seat.manager {
        return Err("Only the manager sets tactics.".into());
    }
    let opp = opponent(career, club).ok_or("There is no opponent: pick a club.")?;
    let them = build_sheet(world, career, opp, true);
    let all = counters(&them.instructions, Some(&them));
    let chosen: Vec<&Change> = all.iter().filter(|c| keys.as_ref().is_none_or(|k| k.contains(&c.key))).collect();
    if chosen.is_empty() {
        return Err("Pick at least one change.".into());
    }
    let short = world.club(opp).map(|c| c.short_name.clone()).unwrap_or_else(|| "them".into());
    let club_id = career.club_id;
    let cs = career.clubs.get_mut(&club_id).ok_or("no club")?;
    let mut t: Tactic = cs.tactic.clone();
    for c in &chosen {
        apply(&mut t.instructions, &mut t.opposition, &c.key, 1.0);
    }
    let t = t.validated()?;
    if save {
        let name: String = format!("Against {short}").chars().take(40).collect();
        let mut keep = t;
        keep.lineup.clear();
        keep.bench.clear();
        keep.auto_select = true;
        let full = cs.saved_tactics.len() >= crate::tactics::MAX_SAVED();
        match cs.saved_tactics.iter_mut().find(|x| x.name == name) {
            Some(x) => x.tactic = keep,
            None if full => return Err(format!("Only {} tactics can be kept; delete one first.", crate::tactics::MAX_SAVED())),
            None => cs.saved_tactics.push(SavedTactic { name: name.clone(), tactic: keep }),
        }
        return Ok(format!("Saved as \"{name}\" with {} changes.", chosen.len()));
    }
    cs.tactic = t;
    Ok(format!("{} changes made to beat {short}.", chosen.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_and_counter() {
        let (world, mut career) = super::super::tests::setup();
        let p = preview(&world, &career, None).unwrap();
        assert_eq!(p.attack_us.len(), 11);
        assert_eq!(p.attack_zones.len(), 9);
        assert!(!p.counter.is_empty(), "there is always their best player to mark");
        let before = career.clubs[&career.club_id].tactic.clone();
        build_counter(&world, &mut career, None, None, false).unwrap();
        assert_ne!(career.clubs[&career.club_id].tactic, before);
        let mut i = Instructions::balanced();
        let mut o = Vec::new();
        apply(&mut i, &mut o, "protect_flanks", 1.0);
        assert!(!i.advanced.painted.protect.is_empty());
        let mut hi = Instructions::balanced();
        hi.pressing = 90;
        hi.engagement = 80;
        assert!(counters(&hi, None).iter().any(|c| c.key == "bypass_press"));
    }
}
