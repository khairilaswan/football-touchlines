//! Lab sides: where a side's players come from (a club, a custom XI or a
//! synthetic side), its tactic, line-up, attribute edits and other tweaks,
//! and the [`TeamSheet`] built from them.
//!
//! Every edit is kept next to the player's original value, so the 200% limit
//! and the percentage view always start from the same place. Edits only ever
//! change the lab's copy of the team sheet.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::career::view::{FitCandidate, OpponentPlayer, OpponentView, SlotFit, TacticView};
use crate::career::{kit_design, sheets, Career};
use crate::matchsim::{Drill, MatchPlayer, SheetKit, SidePds, StateTag, TeamSheet};
use crate::model::{crest_seed32, Attributes, Foot, Id, Player, PlayerTrait, Position, World};
use crate::tactics::{self, roles, Instructions, Slot, SlotPlan, Tactic, FORMATIONS};

/// Ids from here up are lab-only players (synthetic sides and copies). They
/// never enter the world.
pub const VIRTUAL_BASE: Id = 3_000_000_000;

/// The highest value an attribute can be edited to: 200% of the original
/// (any value up to 200 when there is no original, as for synthetic sides).
pub fn cap(original: u8, synthetic: bool) -> u8 {
    if synthetic || original == 0 {
        200
    } else {
        (u16::from(original) * 2).min(255) as u8
    }
}

/// Where a side's players come from.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SideSource {
    /// A club's squad.
    Club { club_id: Id },
    /// Any players from the world (and lab copies of them).
    Custom { players: Vec<Id> },
    /// Made-up players with every attribute at one level.
    Synthetic { level: u8, players: Vec<Id> },
}

/// One attribute of one player set to a value for the lab.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AttrEdit {
    pub player: Id,
    /// A name from [`Attributes::NAMES`].
    pub attr: String,
    pub value: u8,
}

/// Everything else about a player the lab can change for a match.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tweak {
    pub player: Id,
    /// Match fitness at kick-off, 0 to 1.
    pub condition: Option<f32>,
    pub height_cm: Option<u8>,
    pub left_foot: Option<u8>,
    pub right_foot: Option<u8>,
    pub discipline: Option<u8>,
    pub injury_proneness: Option<u8>,
    pub traits: Option<Vec<PlayerTrait>>,
    /// How easily he is swept up by Performance Dynamics, 0.35 to 1.65.
    pub pds_sensitivity: Option<f32>,
    /// States of mind he brings into the match.
    pub states: Option<Vec<crate::pds::Kind>>,
    pub hothead: Option<bool>,
    pub debut: Option<bool>,
}

impl Tweak {
    fn is_empty(&self) -> bool {
        *self == Tweak { player: self.player, ..Default::default() }
    }
}

/// A side's mood, fire and focus at kick-off, each -1 to +1 (0 = neutral).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Mood {
    pub mood: f32,
    pub fire: f32,
    pub focus: f32,
}

fn yes() -> bool {
    true
}

fn full() -> f32 {
    1.0
}

/// One side of a lab match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SideSetup {
    pub source: SideSource,
    /// Display name (a club's own name when empty).
    #[serde(default)]
    pub name: String,
    pub tactic: Tactic,
    /// Drop a role a player does badly for his position's standard role, as
    /// AI managers do. Off once roles are edited by hand.
    #[serde(default = "yes")]
    pub auto_roles: bool,
    /// Work out corner and free-kick routines when the tactic has none.
    #[serde(default = "yes")]
    pub auto_set_pieces: bool,
    /// Player in each formation slot; `None` (or an empty list) picks the best available.
    #[serde(default)]
    pub lineup: Vec<Option<Id>>,
    #[serde(default)]
    pub bench: Vec<Id>,
    #[serde(default)]
    pub edits: Vec<AttrEdit>,
    #[serde(default)]
    pub tweaks: Vec<Tweak>,
    #[serde(default)]
    pub drill: Drill,
    #[serde(default)]
    pub pds: SidePds,
    #[serde(default)]
    pub mood: Mood,
    /// The AI manager runs the touchline (substitutions, shouts, plan changes).
    #[serde(default = "yes")]
    pub ai: bool,
    /// Injured, suspended and tired players can be picked and start fresh.
    #[serde(default = "yes")]
    pub ignore_availability: bool,
    /// Kick-off fitness for everyone when availability is ignored, 0.3 to 1.
    #[serde(default = "full")]
    pub condition: f32,
}

impl SideSetup {
    pub fn players(&self) -> Option<&[Id]> {
        match &self.source {
            SideSource::Club { .. } => None,
            SideSource::Custom { players } | SideSource::Synthetic { players, .. } => Some(players),
        }
    }

    pub fn club_id(&self) -> Option<Id> {
        match self.source {
            SideSource::Club { club_id } => Some(club_id),
            _ => None,
        }
    }

    pub fn synthetic(&self) -> bool {
        matches!(self.source, SideSource::Synthetic { .. })
    }

    pub fn tweak(&self, id: Id) -> Option<&Tweak> {
        self.tweaks.iter().find(|t| t.player == id)
    }

    /// Sets one attribute edit (a value equal to the original removes it).
    pub fn set_edit(&mut self, id: Id, attr: &str, value: u8, original: u8) {
        self.edits.retain(|e| !(e.player == id && e.attr == attr));
        let value = value.clamp(1, cap(original, self.synthetic()));
        if value != original {
            self.edits.push(AttrEdit { player: id, attr: attr.to_string(), value });
        }
    }

    /// Replaces one player's tweak (an empty tweak removes it).
    pub fn set_tweak(&mut self, t: Tweak) {
        self.tweaks.retain(|x| x.player != t.player);
        if !t.is_empty() {
            self.tweaks.push(t);
        }
    }
}

/// Where the lab finds players: the world, then its own made-up ones.
#[derive(Clone, Copy)]
pub struct Pool<'a> {
    pub world: &'a World,
    pub extras: &'a [Player],
}

impl<'a> Pool<'a> {
    pub fn get(&self, id: Id) -> Option<&'a Player> {
        if id >= VIRTUAL_BASE {
            self.extras.iter().find(|p| p.id == id)
        } else {
            self.world.player(id)
        }
    }

    /// The players a side can pick from.
    pub fn squad(&self, side: &SideSetup) -> Vec<&'a Player> {
        match side.players() {
            None => side.club_id().map(|c| self.world.squad(c).collect()).unwrap_or_default(),
            Some(ids) => {
                let mut out: Vec<&Player> = Vec::new();
                for id in ids {
                    if let Some(p) = self.get(*id) {
                        if !out.iter().any(|q| q.id == p.id) {
                            out.push(p);
                        }
                    }
                }
                out
            }
        }
    }
}

/// The index of an attribute in [`Attributes::NAMES`].
pub fn attr_index(name: &str) -> Option<usize> {
    Attributes::NAMES.iter().position(|n| *n == name)
}

/// Sets one attribute by name.
pub fn set_attr(a: &mut Attributes, name: &str, value: u8) -> bool {
    let Some(i) = attr_index(name) else { return false };
    let mut v = a.values();
    v[i] = value;
    *a = Attributes::from_values(&v);
    true
}

/// The attributes in a group: technical, mental, physical or goalkeeping.
pub fn group(name: &str) -> &'static [&'static str] {
    match name {
        "technical" => &Attributes::TECHNICAL,
        "mental" => &Attributes::MENTAL,
        "physical" => &Attributes::PHYSICAL,
        "goalkeeping" => &Attributes::GOALKEEPING,
        _ => &[],
    }
}

pub const GROUPS: [&str; 4] = ["technical", "mental", "physical", "goalkeeping"];

/// The group an attribute belongs to.
pub fn group_of(attr: &str) -> &'static str {
    GROUPS.iter().copied().find(|g| group(g).contains(&attr)).unwrap_or("other")
}

/// Where the engine stops getting more out of an attribute, as far as is
/// known. Sweeps find the rest; the UI marks these on the sliders.
#[derive(Debug, Clone, Serialize)]
pub struct Ceiling {
    pub attr: &'static str,
    /// The value past which more does nothing (or little).
    pub at: u16,
    pub note: &'static str,
}

pub fn ceilings() -> Vec<Ceiling> {
    // Measured on the V3 engine with default numbers. Ceilings apply to the
    // value the engine plays (attribute x tiredness x home x mood), so a tired
    // player reaches them later. Attributes with no ceiling under 150
    // (composure, dribbling, agility, aerial reach, one-on-ones, vision,
    // reflexes and handling for shots) are left out.
    vec![
        Ceiling {
            attr: "passing",
            at: 135,
            note: "Pass direction stops improving at a blend of about 114 (75% passing, 25% technique); length, pace and the passer's judgement keep improving to about 135.",
        },
        Ceiling {
            attr: "finishing",
            at: 137,
            note: "Aiming nearer the post stops at about 110 (open goals 117); shot error keeps falling to about 137.",
        },
        Ceiling { attr: "long_shots", at: 137, note: "Aiming nearer the post stops at about 110; shot error keeps falling to about 137." },
        Ceiling { attr: "heading", at: 137, note: "Aiming a header nearer the post stops at about 108; shot error keeps falling to about 137." },
        Ceiling { attr: "penalty_taking", at: 137, note: "Aiming nearer the post stops at about 110; shot error keeps falling to about 137." },
        Ceiling { attr: "free_kick_taking", at: 137, note: "Aiming nearer the post stops at about 110; shot error keeps falling to about 137." },
        Ceiling {
            attr: "first_touch",
            at: 138,
            note: "Clean control tops out at about 100 (99%); above that it only cuts how exposed he is while settling the ball, to about 138.",
        },
        Ceiling { attr: "marking", at: 130, note: "The gap when marking tightly stops shrinking at 130." },
        Ceiling {
            attr: "determination",
            at: 130,
            note: "Softening tiredness reaches its floor (loss halved) at 121; power kept when running on empty stops at 100; the comeback lift grows to 130.",
        },
        Ceiling {
            attr: "leadership",
            at: 130,
            note: "His chance to speak up tops out (95%) at 90; clearing rattled, fear, nerves or deflation reads at most 100; shout strength grows to 130.",
        },
        Ceiling { attr: "natural_fitness", at: 130, note: "Capped at 1.3 where it speeds recovery." },
        Ceiling { attr: "stamina", at: 130, note: "Sprint and action energy drain stop improving at 124; the engine reads stamina up to 130." },
        Ceiling { attr: "gk_positioning", at: 140, note: "Dive aim stops improving at 96; reading a cross keeps improving to 140." },
    ]
}

// ------------------------------------------------------------ made-up players

/// The lab's own players: synthetic sides and copies of real players.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Extras {
    pub players: Vec<Player>,
    #[serde(default)]
    pub next: Id,
}

impl Extras {
    fn alloc(&mut self) -> Id {
        let id = VIRTUAL_BASE.max(self.next).max(self.players.iter().map(|p| p.id + 1).max().unwrap_or(0));
        self.next = id + 1;
        id
    }

    /// Drops players no side uses any more.
    pub fn retain_used(&mut self, used: &[Id]) {
        self.players.retain(|p| used.contains(&p.id));
    }

    /// Adds `n` copies of a player (from the world or the lab) and returns their ids.
    pub fn copy_player(&mut self, world: &World, id: Id, n: usize) -> Result<Vec<Id>, String> {
        let src = if id >= VIRTUAL_BASE { self.players.iter().find(|p| p.id == id).cloned() } else { world.player(id).cloned() };
        let src = src.ok_or("There is no such player.")?;
        let base = src.person.last_name.split(" (copy").next().unwrap_or(&src.person.last_name).to_string();
        let mut out = Vec::new();
        for k in 0..n {
            let mut p = src.clone();
            p.id = self.alloc();
            p.club_id = None;
            p.contract = None;
            p.loan = None;
            p.agent_id = None;
            p.person.last_name = format!("{base} (copy {})", self.players.len() + k + 1);
            out.push(p.id);
            self.players.push(p);
        }
        Ok(out)
    }

    /// Makes an 18-player synthetic squad with every attribute at `level`
    /// (1 to 200), a neutral build and feet, and no traits.
    pub fn synthetic(&mut self, world: &World, level: u8, label: &str) -> Result<Vec<Id>, String> {
        let template = world.players.first().ok_or("The world has no players to copy a build from.")?;
        let level = level.clamp(1, 200);
        use Position::*;
        let shape = [GK, LB, CB, CB, RB, DM, CM, CM, LW, RW, ST, GK, CB, LB, CM, AM, RW, ST];
        let mut out = Vec::new();
        for (k, pos) in shape.iter().enumerate() {
            let mut p = template.clone();
            p.id = self.alloc();
            p.person.first_name = label.to_string();
            p.person.last_name = format!("{pos:?} {}", k + 1);
            p.person.aliases.clear();
            p.club_id = None;
            p.contract = None;
            p.loan = None;
            p.agent_id = None;
            p.value = 0;
            p.position = *pos;
            p.other_positions.clear();
            p.familiarity = BTreeMap::from([(*pos, 100)]);
            p.attributes = Attributes::from_values(&vec![level; Attributes::NAMES.len()]);
            p.ability = crate::worldgen::ability_for(*pos, &p.attributes);
            p.hidden.potential = p.ability;
            p.hidden.injury_proneness = 30;
            p.traits.clear();
            let left = matches!(pos, LB | LW);
            p.foot = if left { Foot::Left } else { Foot::Right };
            (p.left_foot, p.right_foot) = if left { (80, 45) } else { (45, 80) };
            p.appearance.height_cm = match pos {
                GK => 190,
                CB => 187,
                ST => 184,
                _ => 180,
            };
            out.push(p.id);
            self.players.push(p);
        }
        Ok(out)
    }
}

// ------------------------------------------------------------ default sides

/// A club's side as the game would field it: its tactic (the career's for
/// the club the player manages, else its AI manager's), the best line-up and
/// no edits.
pub fn club_side(world: &World, career: Option<&Career>, club_id: Id) -> Result<SideSetup, String> {
    let club = world.club(club_id).ok_or("There is no such club.")?;
    let tactic = match career {
        Some(c) => sheets::club_tactic(world, c, club_id),
        None => sheets::ai_tactic(world, club_id),
    };
    let user = career.is_some_and(|c| c.manages(club_id));
    Ok(SideSetup {
        source: SideSource::Club { club_id },
        name: club.name.clone(),
        auto_roles: !user,
        tactic: Tactic { lineup: Vec::new(), bench: Vec::new(), auto_select: true, ..tactic },
        auto_set_pieces: true,
        lineup: Vec::new(),
        bench: Vec::new(),
        edits: Vec::new(),
        tweaks: Vec::new(),
        drill: Drill::default(),
        pds: SidePds::default(),
        mood: Mood::default(),
        ai: true,
        ignore_availability: true,
        condition: 1.0,
    })
}

/// A side made of the given players, playing a plain balanced 4-4-2 (or `formation`).
pub fn custom_side(name: &str, players: Vec<Id>, formation: &str, synthetic_level: Option<u8>) -> SideSetup {
    SideSetup {
        source: match synthetic_level {
            Some(level) => SideSource::Synthetic { level, players },
            None => SideSource::Custom { players },
        },
        name: name.to_string(),
        tactic: Tactic::new(formation, Instructions::balanced()),
        auto_roles: true,
        auto_set_pieces: true,
        lineup: Vec::new(),
        bench: Vec::new(),
        edits: Vec::new(),
        tweaks: Vec::new(),
        drill: Drill::default(),
        pds: SidePds::default(),
        mood: Mood::default(),
        ai: true,
        ignore_availability: true,
        condition: 1.0,
    }
}

// ------------------------------------------------------------ building the sheet

/// One player as the lab's side panels show him.
#[derive(Debug, Clone, Serialize)]
pub struct PoolPlayer {
    pub id: Id,
    pub name: String,
    pub club: String,
    pub position: Position,
    pub other_positions: Vec<Position>,
    pub age: u32,
    /// Ability from the original attributes.
    pub ability: u8,
    /// Ability with the lab's edits (above 99 is shown as 99).
    pub lab_ability: u8,
    /// Attributes in [`Attributes::NAMES`] order: the world's values, the
    /// lab's values and the most each may be edited to.
    pub original: Vec<u8>,
    pub value: Vec<u8>,
    pub cap: Vec<u8>,
    pub condition: f32,
    /// Could play today in the career (always true without one).
    pub available: bool,
    pub height_cm: u8,
    pub left_foot: u8,
    pub right_foot: u8,
    pub discipline: u8,
    pub injury_proneness: u8,
    pub traits: Vec<PlayerTrait>,
    pub tweak: Option<Tweak>,
    /// A lab-only player (synthetic or a copy).
    #[serde(rename = "virtual")]
    pub is_virtual: bool,
    pub edited: bool,
}

/// What the side panels need to show a side.
#[derive(Debug, Clone, Serialize)]
pub struct SideView {
    pub name: String,
    pub short_name: String,
    pub kit: (String, String),
    pub players: Vec<PoolPlayer>,
    /// The line-up the match uses, by formation slot, and the bench.
    pub lineup: Vec<Option<Id>>,
    pub bench: Vec<Id>,
    /// The tactic as the game's tactics screens read it.
    pub tactic: TacticView,
    /// Average ability of the eleven, with and without edits.
    pub xi_ability: f32,
    pub xi_lab_ability: f32,
    pub warnings: Vec<String>,
}

/// A built side: the team sheet the engine plays and the view for the UI.
#[derive(Debug, Clone)]
pub struct Built {
    pub sheet: TeamSheet,
    pub view: SideView,
}

fn edited_attributes(p: &Player, side: &SideSetup) -> Attributes {
    let mut a = p.attributes.clone();
    let synthetic = side.synthetic() || p.id >= VIRTUAL_BASE;
    for e in side.edits.iter().filter(|e| e.player == p.id) {
        if let Some(i) = attr_index(&e.attr) {
            let orig = p.attributes.values()[i];
            set_attr(&mut a, &e.attr, e.value.clamp(1, cap(orig, synthetic)));
        }
    }
    a
}

fn apply_tweak(mp: &mut MatchPlayer, t: &Tweak) {
    if let Some(v) = t.condition {
        mp.condition = v.clamp(0.05, 1.0);
    }
    if let Some(v) = t.height_cm {
        mp.height_cm = v.clamp(140, 230);
    }
    if let Some(v) = t.left_foot {
        mp.left_foot = v.clamp(1, 100);
    }
    if let Some(v) = t.right_foot {
        mp.right_foot = v.clamp(1, 100);
    }
    if let Some(v) = t.discipline {
        mp.discipline = v.clamp(1, 100);
    }
    if let Some(v) = t.injury_proneness {
        mp.injury_proneness = v.min(100);
    }
    if let Some(v) = &t.traits {
        mp.traits = v.clone();
    }
    if let Some(v) = t.pds_sensitivity {
        mp.pds.sensitivity = v.clamp(0.35, 1.65);
    }
    if let Some(v) = &t.states {
        mp.pds.states = v.iter().map(|k| StateTag { kind: *k, known: true, cause: "Set in the Match lab".into() }).collect();
    }
    if let Some(v) = t.hothead {
        mp.pds.hothead = v;
    }
    if let Some(v) = t.debut {
        mp.pds.debut = v;
    }
}

/// Builds the team sheet for a side. `opponent` (the other side's squad)
/// fills the opposition list the tactic editors show.
pub fn build(pool: &Pool, career: Option<&Career>, side: &SideSetup, away: bool, opponent: Option<(&str, &[&Player])>) -> Result<Built, String> {
    let world = pool.world;
    let mut warnings = Vec::new();
    let squad = pool.squad(side);
    if squad.is_empty() {
        return Err("This side has no players.".into());
    }
    let tactic = match side.tactic.clone().validated() {
        Ok(t) => t,
        Err(e) => {
            warnings.push(format!("The tactic was not valid ({e}), so a balanced 4-4-2 is used."));
            Tactic::new("4-4-2", Instructions::balanced())
        }
    };
    let slots = tactic.slots();
    let oop = tactic.oop_slots();
    let in_squad = |id: Id| squad.iter().any(|p| p.id == id);
    let available = |id: Id| side.ignore_availability || career.is_none_or(|c| sheets::available(c, id));
    let condition = |id: Id| {
        if let Some(c) = side.tweak(id).and_then(|t| t.condition) {
            return c.clamp(0.05, 1.0);
        }
        match career {
            Some(c) if !side.ignore_availability => sheets::condition(c, id),
            _ => side.condition.clamp(0.3, 1.0),
        }
    };
    let auto = tactics::auto_select_slots(&slots, &squad, available, condition);

    // The line-up: the chosen players where they are in the squad, the rest picked.
    let mut lineup: Vec<Option<Id>> = vec![None; slots.len()];
    let mut used: Vec<Id> = Vec::new();
    if side.lineup.len() == slots.len() {
        for (k, id) in side.lineup.iter().enumerate() {
            if let Some(id) = id.filter(|id| in_squad(*id) && !used.contains(id)) {
                if !available(id) {
                    warnings.push(format!("{} is not available in the career but plays here.", pool.get(id).map(|p| p.person.full_name()).unwrap_or_default()));
                }
                lineup[k] = Some(id);
                used.push(id);
            }
        }
    } else if !side.lineup.is_empty() {
        warnings.push("The line-up was for another formation, so it was picked again.".into());
    }
    for k in 0..slots.len() {
        if lineup[k].is_none() {
            let pick = auto.starters.get(k).copied().flatten().filter(|id| !used.contains(id)).or_else(|| {
                auto.starters.iter().flatten().chain(auto.bench.iter()).copied().find(|id| !used.contains(id)).or_else(|| {
                    // A side short of players: anyone left, keepers last.
                    squad
                        .iter()
                        .filter(|p| !used.contains(&p.id))
                        .min_by_key(|p| u8::from((p.position == Position::GK) != (slots[k].position == Position::GK)))
                        .map(|p| p.id)
                })
            });
            if let Some(id) = pick {
                lineup[k] = Some(id);
                used.push(id);
            }
        }
    }
    let bench_size = tactics::BENCH_SIZE();
    let mut bench: Vec<Id> = side.bench.iter().copied().filter(|id| in_squad(*id) && !used.contains(id)).collect();
    bench.dedup();
    if side.bench.is_empty() {
        for id in auto.starters.iter().flatten().chain(auto.bench.iter()).copied() {
            if bench.len() >= bench_size {
                break;
            }
            if !used.contains(&id) && !bench.contains(&id) {
                bench.push(id);
            }
        }
    }
    bench.truncate(bench_size.max(1) * 2);

    // Roles: as the tactic says, or as an AI manager would fit them to the players.
    let mut plans = tactic.slot_plans();
    if side.auto_roles {
        let players: Vec<Option<&Player>> = lineup.iter().map(|s| s.and_then(|id| pool.get(id))).collect();
        sheets::ai_roles(&mut plans, &slots, &players);
    }

    let edited: Vec<(Id, Player)> = squad
        .iter()
        .map(|p| {
            let mut q = (*p).clone();
            q.attributes = edited_attributes(p, side);
            (p.id, q)
        })
        .collect();
    let lab_player = |id: Id| edited.iter().find(|(i, _)| *i == id).map(|(_, p)| p);

    let mut sheet_slots = Vec::new();
    let mut sheet_oop = Vec::new();
    let mut sheet_plans = Vec::new();
    let mut starters: Vec<MatchPlayer> = Vec::new();
    for (k, id) in lineup.iter().enumerate() {
        if let Some(p) = id.and_then(lab_player) {
            sheet_slots.push(slots[k]);
            sheet_oop.push(oop[k]);
            sheet_plans.push(plans[k].clone());
            starters.push(sheets::match_player(p, condition(p.id), k as u8 + 1));
        }
    }
    if starters.len() < 7 {
        return Err(format!("{} has only {} players for the eleven.", side_name(world, side), starters.len()));
    }

    let mut set_pieces = tactic.set_pieces.clone();
    let mut takers = tactic.takers.clone();
    if side.auto_set_pieces && set_pieces.routines.is_empty() {
        let eleven: Vec<(Slot, &Player)> = starters.iter().zip(&sheet_slots).filter_map(|(mp, s)| lab_player(mp.id).map(|p| (*s, p))).collect();
        let k_of = |id: Id| starters.iter().position(|mp| mp.id == id).map(|k| k as u8);
        let (sp, tk, _) = crate::career::tactics_lab::recommend(&eleven, &sheet_slots, &k_of);
        set_pieces = sp;
        if takers == Default::default() {
            takers = tk;
        }
    }

    let mut match_plan = tactic.match_plan.in_use();
    if let (Some(c), Some(club)) = (career, side.club_id()) {
        if let Some(cs) = c.clubs.get(&club) {
            for rule in &mut match_plan.rules {
                let Some(name) = rule.then.tactic.clone() else { continue };
                rule.then.switch = cs.saved_tactics.iter().find(|s| s.name == name).map(|s| {
                    Box::new(tactics::TacticSwitch {
                        name: name.clone(),
                        formation: s.tactic.formation.clone(),
                        instructions: s.tactic.instructions.clone(),
                        slots: s.tactic.slots(),
                        plans: s.tactic.slot_plans(),
                    })
                });
            }
        }
    }

    // Role chemistry, as in the game.
    let links = tactics::chemistry::links(&sheet_slots, &sheet_oop, &sheet_plans);
    for (k, d) in tactics::chemistry::effects(&links, starters.len()).into_iter().enumerate() {
        if d != 0 {
            let a = &mut starters[k].attributes;
            let shift = |v: u8| (i16::from(v) + d).clamp(1, 99) as u8;
            a.teamwork = shift(a.teamwork);
            a.off_ball = shift(a.off_ball);
        }
    }

    let mut bench_players: Vec<MatchPlayer> =
        bench.iter().filter_map(|&id| lab_player(id)).enumerate().map(|(i, p)| sheets::match_player(p, condition(p.id), 12 + i as u8)).collect();
    // Hand edits win over chemistry, and tweaks go on last.
    for mp in starters.iter_mut().chain(bench_players.iter_mut()) {
        for e in side.edits.iter().filter(|e| e.player == mp.id) {
            if let Some(p) = lab_player(mp.id) {
                if let Some(i) = attr_index(&e.attr) {
                    let v = p.attributes.values()[i];
                    set_attr(&mut mp.attributes, &e.attr, v);
                    if let Some(base) = mp.pds.base.as_mut() {
                        set_attr(base, &e.attr, v);
                    }
                }
            }
        }
        if let Some(t) = side.tweak(mp.id) {
            apply_tweak(mp, t);
        }
        if mp.id >= VIRTUAL_BASE && mp.discipline == 0 {
            mp.discipline = 70;
        }
    }
    // Shirt numbers must differ for the replay viewer.
    let mut taken: Vec<u8> = Vec::new();
    for mp in starters.iter_mut().chain(bench_players.iter_mut()) {
        if taken.contains(&mp.number) || mp.number == 0 {
            mp.number = (1..=99).find(|n| !taken.contains(n)).unwrap_or(99);
        }
        taken.push(mp.number);
    }

    let (name, short_name, kit) = match side.club_id().and_then(|c| world.club(c)) {
        Some(club) => {
            let k = if away { &club.away_kit } else { &club.home_kit };
            let name = if side.name.is_empty() { club.name.clone() } else { side.name.clone() };
            let short = if side.name.is_empty() || side.name == club.name { club.short_name.clone() } else { short(&side.name) };
            (name, short, (k.primary.clone(), k.secondary.clone()))
        }
        None => {
            let name = if side.name.is_empty() { side_name(world, side) } else { side.name.clone() };
            let kit = if away { ("#f4f4f4".to_string(), "#1d3557".to_string()) } else { ("#c0392b".to_string(), "#ffffff".to_string()) };
            (name.clone(), short(&name), kit)
        }
    };

    let sheet = TeamSheet {
        club_id: side.club_id().unwrap_or(if away { 0 } else { 1 }),
        name: name.clone(),
        short_name: short_name.clone(),
        kit_primary: kit.0.clone(),
        kit_secondary: kit.1.clone(),
        kit: side
            .club_id()
            .and_then(|c| world.club(c))
            .map(|c| SheetKit::of(if away { &c.away_kit } else { &c.home_kit }, &kit_design::keeper(c), crest_seed32(c.crest_seed)))
            .unwrap_or_default(),
        formation: tactic.formation.clone(),
        instructions: tactic.instructions.clone(),
        slots: sheet_slots,
        starters,
        bench: bench_players,
        plans: sheet_plans,
        position_plans: Vec::new(),
        personalized: tactic.personalized.clone(),
        takers,
        oop_slots: sheet_oop,
        set_pieces,
        opposition: tactic.opposition.clone(),
        match_plan,
        drill: side.drill,
        pds: side.pds,
        ai: Default::default(),
        refused_orders: Vec::new(),
        manager_name: None,
        captain_id: None,
        changes_in: Vec::new(),
        changes_out: Vec::new(),
    };

    // The view.
    let today = world.today();
    let players: Vec<PoolPlayer> = squad
        .iter()
        .map(|p| {
            let synthetic = side.synthetic() || p.id >= VIRTUAL_BASE;
            let original = p.attributes.values();
            let lab = lab_player(p.id).map(|q| q.attributes.values()).unwrap_or_else(|| original.clone());
            let cap: Vec<u8> = original.iter().map(|v| cap(*v, synthetic)).collect();
            let lab_attrs = Attributes::from_values(&lab);
            let club = p.club_id.and_then(|c| world.club(c)).map(|c| c.short_name.clone()).unwrap_or_else(|| {
                if p.id >= VIRTUAL_BASE {
                    "Lab".into()
                } else {
                    "Free agent".into()
                }
            });
            let t = side.tweak(p.id).cloned();
            PoolPlayer {
                id: p.id,
                name: p.person.full_name(),
                club,
                position: p.position,
                other_positions: p.other_positions.clone(),
                age: p.person.birth_date.age_on(today),
                ability: p.ability,
                lab_ability: crate::worldgen::ability_for(p.position, &lab_attrs),
                edited: lab != original,
                original,
                value: lab,
                cap,
                condition: condition(p.id),
                available: career.is_none_or(|c| sheets::available(c, p.id)),
                height_cm: t.as_ref().and_then(|t| t.height_cm).unwrap_or(p.appearance.height_cm),
                left_foot: t.as_ref().and_then(|t| t.left_foot).unwrap_or(p.left_foot),
                right_foot: t.as_ref().and_then(|t| t.right_foot).unwrap_or(p.right_foot),
                discipline: t.as_ref().and_then(|t| t.discipline).unwrap_or_else(|| sheets::discipline(p)),
                injury_proneness: t.as_ref().and_then(|t| t.injury_proneness).unwrap_or(p.hidden.injury_proneness),
                traits: t.as_ref().and_then(|t| t.traits.clone()).unwrap_or_else(|| p.traits.clone()),
                tweak: t,
                is_virtual: p.id >= VIRTUAL_BASE,
            }
        })
        .collect();
    let xi: Vec<&PoolPlayer> = lineup.iter().flatten().filter_map(|id| players.iter().find(|p| p.id == *id)).collect();
    let avg = |f: &dyn Fn(&PoolPlayer) -> u8| if xi.is_empty() { 0.0 } else { xi.iter().map(|p| f32::from(f(p))).sum::<f32>() / xi.len() as f32 };
    let xi_ability = avg(&|p| p.ability);
    let xi_lab_ability = avg(&|p| p.lab_ability);

    let mut view_tactic = tactic.clone();
    view_tactic.plans = plans.clone();
    view_tactic.lineup = lineup.clone();
    view_tactic.bench = bench.clone();
    let tactic_view = tactic_view(&squad, view_tactic, &slots, &oop, &plans, &lineup, &bench, opponent);

    Ok(Built { sheet, view: SideView { name, short_name, kit, players, lineup, bench, tactic: tactic_view, xi_ability, xi_lab_ability, warnings } })
}

fn short(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() >= 2 {
        words.iter().filter_map(|w| w.chars().next()).take(3).collect::<String>().to_uppercase()
    } else {
        name.chars().take(3).collect::<String>().to_uppercase()
    }
}

/// A side's name when it has none of its own.
pub fn side_name(world: &World, side: &SideSetup) -> String {
    match &side.source {
        SideSource::Club { club_id } => world.club(*club_id).map(|c| c.name.clone()).unwrap_or_else(|| "Unknown club".into()),
        SideSource::Custom { .. } => "Custom XI".into(),
        SideSource::Synthetic { level, .. } => format!("All-{level} XI"),
    }
}

/// The tactic as the game's tactics editors read it, for a lab side: no
/// training or familiarity (the lab plays every shape as if drilled).
#[allow(clippy::too_many_arguments)]
fn tactic_view(
    squad: &[&Player],
    tactic: Tactic,
    slots: &[Slot],
    oop: &[Slot],
    plans: &[SlotPlan],
    lineup: &[Option<Id>],
    bench: &[Id],
    opponent: Option<(&str, &[&Player])>,
) -> TacticView {
    let role_ratings = squad.iter().map(|p| (p.id, tactics::Role::ALL.iter().map(|&r| (r, roles::role_rating(p, r))).collect())).collect();
    let chemistry = tactics::chemistry::links(slots, oop, plans);
    let likes = squad.iter().map(|p| (p.id, p.record.preferred_roles.clone())).collect();
    let dislikes = squad.iter().map(|p| (p.id, roles::dislikes(p))).collect();
    let mut fit = Vec::new();
    for (k, slot) in slots.iter().enumerate() {
        let Some(plan) = plans.get(k) else { continue };
        let oop_role = plan.oop(oop.get(k).unwrap_or(slot).position);
        let keeper = slot.position == Position::GK;
        let candidate = |p: &Player| {
            let f = if keeper || oop_role == plan.role {
                roles::role_rating(p, plan.role)
            } else {
                ((u16::from(roles::role_rating(p, plan.role)) + u16::from(roles::role_rating(p, oop_role))) / 2) as u8
            };
            let d = roles::dislikes(p);
            FitCandidate {
                id: p.id,
                name: p.person.full_name(),
                position: p.position,
                fit: f,
                familiarity: 1.0,
                likes: p.record.preferred_roles.contains(&plan.role),
                dislikes: d.contains(&plan.role) || d.contains(&oop_role),
                available: true,
            }
        };
        let mut best: Vec<FitCandidate> = squad.iter().filter(|p| (p.position == Position::GK) == keeper).map(|p| candidate(p)).collect();
        best.sort_by(|a, b| b.fit.cmp(&a.fit));
        best.truncate(3);
        let current = lineup.get(k).copied().flatten().and_then(|id| squad.iter().find(|p| p.id == id)).map(|p| candidate(p));
        let warning = current.as_ref().filter(|c| c.fit < 55).map(|c| format!("{} is a weak fit here ({}).", c.name, c.fit));
        fit.push(SlotFit { slot: k as u8, role: plan.role, oop_role, current, best, warning });
    }
    let opponent = opponent.map(|(name, players)| {
        let mut players: Vec<OpponentPlayer> =
            players.iter().map(|p| OpponentPlayer { id: p.id, name: p.person.full_name(), position: p.position, ability: p.ability, foot: p.foot }).collect();
        players.sort_by_key(|p| (p.position as u8, std::cmp::Reverse(p.ability)));
        OpponentView { club_id: 0, name: name.to_string(), formation: String::new(), players }
    });
    TacticView {
        tactic,
        role_ratings,
        formations: FORMATIONS.iter().map(|s| s.to_string()).collect(),
        slots: slots.to_vec(),
        oop_slots: oop.to_vec(),
        lineup: lineup.to_vec(),
        bench: bench.to_vec(),
        editable: true,
        familiarity: 1.0,
        role_familiarity: lineup.iter().map(|id| id.map(|_| (1.0, 1.0))).collect(),
        saved: Vec::new(),
        opponent,
        chemistry,
        objections: Vec::new(),
        fit,
        likes,
        dislikes,
        areas: crate::career::familiarity::FamiliarityView { shape: 100.0, pressing: 100.0, passing: 100.0, set_pieces: 100.0 },
        custom_roles: Vec::new(),
        player_profiles: std::collections::BTreeMap::new(),
    }
}

// ------------------------------------------------------------ bulk edits

/// Which players a bulk edit reaches.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayerScope {
    One {
        id: Id,
    },
    /// Every player whose natural position is one of these.
    Positions {
        positions: Vec<Position>,
    },
    /// The eleven in the line-up.
    Lineup,
    /// Everyone in the squad.
    All,
}

/// Which attributes a bulk edit reaches.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AttrScope {
    One { name: String },
    Group { group: String },
    All,
}

/// What a bulk edit does.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    /// A share of the original value (100 = unchanged, 200 = double).
    Percent {
        pct: f32,
    },
    Value {
        value: u8,
    },
    /// Back to the original.
    Reset,
}

/// Applies a bulk edit to a side's edit list ("150% physical for the whole
/// away side", "80% decisions for both centre-backs").
pub fn bulk_edit(pool: &Pool, side: &mut SideSetup, lineup: &[Option<Id>], players: &PlayerScope, attrs: &AttrScope, change: Change) -> usize {
    let squad: Vec<Player> = pool.squad(side).into_iter().cloned().collect();
    let names: Vec<&str> = match attrs {
        AttrScope::One { name } => Attributes::NAMES.iter().copied().filter(|n| *n == name).collect(),
        AttrScope::Group { group: g } => group(g).to_vec(),
        AttrScope::All => Attributes::NAMES.to_vec(),
    };
    let mut n = 0;
    for p in squad.iter().filter(|p| match players {
        PlayerScope::One { id } => p.id == *id,
        PlayerScope::Positions { positions } => positions.contains(&p.position),
        PlayerScope::Lineup => lineup.contains(&Some(p.id)),
        PlayerScope::All => true,
    }) {
        let values = p.attributes.values();
        for name in &names {
            let Some(i) = attr_index(name) else { continue };
            let orig = values[i];
            let target = match change {
                Change::Percent { pct } => (f32::from(orig.max(1)) * pct.clamp(0.0, 200.0) / 100.0).round().clamp(1.0, 255.0) as u8,
                Change::Value { value } => value,
                Change::Reset => orig,
            };
            side.set_edit(p.id, name, target, orig);
            n += 1;
        }
    }
    n
}
