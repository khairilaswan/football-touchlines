//! "Use in main game": the only place the lab writes outside itself.
//!
//! Three things can be taken from the lab into the game, each previewed
//! first and each with an undo:
//! - a side's tactic, added to the club's saved tactics (never replacing
//!   the one in use, and within the saved-tactic limit);
//! - the lab's engine numbers, which replace the game's numbers (the caller
//!   keeps the old ones as a backup preset);
//! - attribute edits on real players, written through the database editor
//!   and clipped to the game's 1 to 100 scale.
//!
//! Lab-made players, the 101 to 200 range and the other tweaks (fitness,
//! height, feet, traits, mood) stay in the lab: the game has no room for them.

use serde::{Deserialize, Serialize};

use super::side::{self, Pool, SideSetup, VIRTUAL_BASE};
use crate::career::tactics_lab::shareable;
use crate::career::Career;
use crate::editor::{self, Table};
use crate::model::{Attributes, Id, World};
use crate::pack::Pack;
use crate::tactics::{SavedTactic, Tactic, MAX_SAVED};
use crate::tuning::{self, Diff, TuningSet};

/// The highest attribute value the game holds.
pub const GAME_MAX: u8 = 100;

/// One attribute change for the game.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerChange {
    pub player: Id,
    pub name: String,
    pub club: String,
    pub attr: String,
    pub from: u8,
    pub to: u8,
    /// The lab value, when it was above 100 and had to be clipped.
    pub wanted: Option<u8>,
}

/// What applying a side's player edits would do.
#[derive(Debug, Clone, Default, Serialize)]
pub struct PlayerPreview {
    pub changes: Vec<PlayerChange>,
    /// Players whose ability would move, (id, name, before, after).
    pub ability: Vec<(Id, String, u8, u8)>,
    pub warnings: Vec<String>,
}

/// The attribute edits of these sides as game changes.
pub fn preview_players(pool: Pool, sides: &[&SideSetup]) -> PlayerPreview {
    let mut out = PlayerPreview::default();
    let mut virtual_edits = 0;
    let mut tweaks = 0;
    for s in sides {
        tweaks += s.tweaks.len();
        for e in &s.edits {
            if e.player >= VIRTUAL_BASE {
                virtual_edits += 1;
                continue;
            }
            let Some(p) = pool.world.player(e.player) else { continue };
            let Some(i) = side::attr_index(&e.attr) else { continue };
            let from = p.attributes.values()[i];
            let to = e.value.clamp(1, GAME_MAX);
            if to == from {
                continue;
            }
            let wanted = (e.value > GAME_MAX).then_some(e.value);
            let club = p.club_id.and_then(|c| pool.world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "No club".into());
            if let Some(prev) = out.changes.iter_mut().find(|c| c.player == e.player && c.attr == e.attr) {
                if prev.to != to {
                    out.warnings.push(format!("{} has two different {} edits; the away side's is used.", p.person.full_name(), editor::flatten_label(&e.attr)));
                }
                prev.to = to;
                prev.wanted = wanted;
                continue;
            }
            out.changes.push(PlayerChange { player: e.player, name: p.person.full_name(), club, attr: e.attr.clone(), from, to, wanted });
        }
    }
    let mut ids: Vec<Id> = out.changes.iter().map(|c| c.player).collect();
    ids.dedup();
    for id in ids {
        let Some(p) = pool.world.player(id) else { continue };
        let mut a = p.attributes.clone();
        for c in out.changes.iter().filter(|c| c.player == id) {
            side::set_attr(&mut a, &c.attr, c.to);
        }
        let after = crate::worldgen::ability_for(p.position, &a);
        if after != p.ability {
            out.ability.push((id, p.person.full_name(), p.ability, after));
        }
    }
    let clipped = out.changes.iter().filter(|c| c.wanted.is_some()).count();
    if clipped > 0 {
        out.warnings.push(format!("{clipped} value(s) above 100 will be set to 100: the game's scale ends there."));
    }
    if virtual_edits > 0 {
        out.warnings.push(format!("{virtual_edits} edit(s) on lab-made players stay in the lab."));
    }
    if tweaks > 0 {
        out.warnings.push("Fitness, height, feet, traits and other tweaks stay in the lab.".into());
    }
    out
}

/// What it takes to put players back: their attributes, ability,
/// potential and value from before.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PlayerUndo {
    pub players: Vec<PlayerBefore>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerBefore {
    pub id: Id,
    pub name: String,
    pub attributes: Attributes,
    pub ability: u8,
    pub potential: u8,
    pub value: i64,
    /// The attributes right after the change (undo only touches a player
    /// who still has them).
    pub after: Attributes,
}

/// Writes the changes into the world through the database editor (which
/// recomputes ability, potential and value). Returns the undo.
pub fn apply_players(world: &mut World, pack: &Pack, changes: &[PlayerChange]) -> Result<(PlayerUndo, Vec<String>), String> {
    let mut undo = PlayerUndo::default();
    let mut warnings = Vec::new();
    let mut ids: Vec<Id> = changes.iter().map(|c| c.player).collect();
    ids.sort_unstable();
    ids.dedup();
    for id in ids {
        let p = world.player(id).ok_or_else(|| format!("Player {id} is no longer in the world."))?.clone();
        let edits: Vec<(String, serde_json::Value)> = changes
            .iter()
            .filter(|c| c.player == id && side::attr_index(&c.attr).is_some())
            .map(|c| (format!("attributes.{}", c.attr), serde_json::Value::from(c.to.clamp(1, GAME_MAX))))
            .collect();
        if edits.is_empty() {
            continue;
        }
        let r = editor::update(world, pack, Table::Players, id, &edits)?;
        warnings.extend(r.warnings);
        let after = world.player(id).map(|q| q.attributes.clone()).unwrap_or_else(|| p.attributes.clone());
        undo.players.push(PlayerBefore {
            id,
            name: p.person.full_name(),
            attributes: p.attributes,
            ability: p.ability,
            potential: p.hidden.potential,
            value: p.value,
            after,
        });
    }
    world.meta.edited = true;
    warnings.dedup();
    Ok((undo, warnings))
}

/// Puts players back. A player whose attributes changed again since (in
/// training or by another edit) is left alone and named in the result.
pub fn undo_players(world: &mut World, undo: &PlayerUndo) -> (u32, Vec<String>) {
    let mut done = 0;
    let mut skipped = Vec::new();
    for b in &undo.players {
        let Some(p) = world.players.iter_mut().find(|p| p.id == b.id) else {
            skipped.push(format!("{} is no longer in the world.", b.name));
            continue;
        };
        if p.attributes != b.after {
            skipped.push(format!("{} has changed since, so was left as he is.", b.name));
            continue;
        }
        p.attributes = b.attributes.clone();
        p.ability = b.ability;
        p.hidden.potential = b.potential;
        p.value = b.value;
        done += 1;
    }
    (done, skipped)
}

// ------------------------------------------------------------ tactics

/// A side's tactic as the game would keep it: the plan, without the lab's
/// line-up and player-specific orders.
pub fn tactic_for_game(side: &SideSetup) -> Result<Tactic, String> {
    shareable(&side.tactic).validated()
}

/// What adding a tactic to a club's saved tactics would do.
#[derive(Debug, Clone, Serialize)]
pub struct TacticPreview {
    pub club_id: Id,
    pub club: String,
    /// The name it will be saved under.
    pub name: String,
    pub formation: String,
    /// The club's saved tactics now, and the limit.
    pub saved: Vec<String>,
    pub limit: usize,
    /// It would replace a saved tactic of the same name.
    pub replaces: bool,
    pub allowed: bool,
    pub problem: Option<String>,
}

pub fn preview_tactic(world: &World, career: &Career, side: &SideSetup, name: &str) -> TacticPreview {
    let club_id = career.club_id;
    let club = world.club(club_id).map(|c| c.name.clone()).unwrap_or_default();
    let name = clean_name(name);
    let saved: Vec<String> = career.clubs.get(&club_id).map(|c| c.saved_tactics.iter().map(|t| t.name.clone()).collect()).unwrap_or_default();
    let replaces = saved.contains(&name);
    let limit = MAX_SAVED();
    let tactic = tactic_for_game(side);
    let problem = if !career.seat.manager {
        Some("Only the manager keeps tactics.".to_string())
    } else if let Err(e) = &tactic {
        Some(format!("The tactic is not valid: {e}."))
    } else if name.is_empty() {
        Some("Give the tactic a name.".into())
    } else if !replaces && saved.len() >= limit {
        Some(format!("The club already keeps {limit} tactics, the most it can. Delete one in Tactics first."))
    } else {
        None
    };
    TacticPreview {
        club_id,
        club,
        formation: side.tactic.formation.clone(),
        name,
        saved,
        limit,
        replaces,
        allowed: problem.is_none(),
        problem,
    }
}

fn clean_name(name: &str) -> String {
    let n = name.trim();
    let n = if n.is_empty() { "Lab tactic" } else { n };
    n.chars().take(40).collect()
}

/// What it takes to undo a tactic: the saved tactic it replaced, if any.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TacticUndo {
    pub club_id: Id,
    pub name: String,
    pub replaced: Option<Tactic>,
}

/// Adds the tactic to the club's saved tactics (the one in use is untouched).
pub fn apply_tactic(world: &World, career: &mut Career, side: &SideSetup, name: &str) -> Result<TacticUndo, String> {
    let p = preview_tactic(world, career, side, name);
    if let Some(e) = p.problem {
        return Err(e);
    }
    let tactic = tactic_for_game(side)?;
    let cs = career.clubs.get_mut(&p.club_id).ok_or("no club")?;
    let replaced = match cs.saved_tactics.iter_mut().find(|t| t.name == p.name) {
        Some(t) => Some(std::mem::replace(&mut t.tactic, tactic)),
        None => {
            cs.saved_tactics.push(SavedTactic { name: p.name.clone(), tactic });
            None
        }
    };
    Ok(TacticUndo { club_id: p.club_id, name: p.name, replaced })
}

pub fn undo_tactic(career: &mut Career, undo: &TacticUndo) -> Result<(), String> {
    let cs = career.clubs.get_mut(&undo.club_id).ok_or("The club is not in this career.")?;
    match &undo.replaced {
        Some(t) => match cs.saved_tactics.iter_mut().find(|s| s.name == undo.name) {
            Some(s) => s.tactic = t.clone(),
            None => cs.saved_tactics.push(SavedTactic { name: undo.name.clone(), tactic: t.clone() }),
        },
        None => cs.saved_tactics.retain(|s| s.name != undo.name),
    }
    Ok(())
}

// ------------------------------------------------------------ numbers

/// The game numbers that would change, game value (a) against lab value (b).
pub fn preview_numbers(lab: &TuningSet) -> Vec<Diff> {
    tuning::compare(&tuning::current(), &lab.cleaned().0)
}

/// Replaces the game's numbers with the lab's. Returns the numbers from
/// before (keep them as a backup preset) and keys the game did not know.
pub fn apply_numbers(lab: &TuningSet) -> (TuningSet, Vec<String>) {
    let before = tuning::current();
    let (clean, _) = lab.cleaned();
    let unknown = tuning::apply(&clean);
    (before, unknown)
}

pub fn undo_numbers(before: &TuningSet) -> Vec<String> {
    tuning::apply(before)
}
