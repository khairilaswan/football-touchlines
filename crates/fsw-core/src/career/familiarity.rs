//! Tactical familiarity in four parts: the shape (the formation, kept in
//! `Training.familiarity` as before), the pressing scheme, the passing game
//! and the set pieces. Each part is learned on its own: shape work teaches
//! the shape, pressing drills the pressing, build-up and attacking sessions
//! the passing, set-piece sessions the routines, and matches a little of
//! everything. Changing one part of the tactic (a new press, a new passing
//! style, new routines) loses some of that part only.
//!
//! A part below the familiar level makes the side less drilled in the
//! matching area on match day, which the engines already read.

use serde::{Deserialize, Serialize};

use super::training::{Session, Training};
use super::Career;
use crate::matchsim::TeamSheet;
use crate::tactics::Tactic;

crate::knobs! {
    KNOBS in "training.familiarity", group "training", section "Familiarity by part of the tactic";
    /// Share of a part's familiarity kept when that part of the tactic changes.
    pub KEEP_ON_CHANGE: f32 = 0.6 => [0.0, 1.0];
    /// The lowest a part's familiarity falls to.
    pub FLOOR: f32 = 0.3 => [0.0, 0.8];
    /// Gain from one matching session (pressing drills for the press, build-up or attacking shape for the passing, set pieces for the routines).
    pub SESSION_GAIN: f32 = 0.03 => [0.0, 0.2];
    /// Gain to every part from a practice match in training.
    pub PRACTICE_GAIN: f32 = 0.01 => [0.0, 0.1];
    /// Gain to every part from a competitive match.
    pub MATCH_GAIN: f32 = 0.02 => [0.0, 0.1];
    /// Below this familiarity a part costs drilling on match day.
    pub FAMILIAR_FROM: f32 = 0.75 => [0.2, 1.0];
    /// Most drilling lost (at zero familiarity) in the matching area.
    pub PENALTY: f32 = 0.45 => [0.0, 1.0];
}

/// One part's familiarity, and the settings it was learned for.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Part {
    pub value: f32,
    /// A fingerprint of the settings; 0 until first seen.
    pub sig: u64,
}

impl Default for Part {
    fn default() -> Self {
        Part { value: 1.0, sig: 0 }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Areas {
    pub pressing: Part,
    pub passing: Part,
    pub set_pieces: Part,
}

fn hash(parts: &[u64]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in p.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h.max(1)
}

fn text(s: &str) -> u64 {
    hash(&s.bytes().map(u64::from).collect::<Vec<_>>())
}

/// Fingerprints of the pressing, passing and set-piece parts of a tactic.
/// Sliders are bucketed, so a small nudge is not a new scheme.
pub fn signatures(t: &Tactic) -> [u64; 3] {
    let i = &t.instructions;
    let a = &i.advanced;
    let b = |v: u8, step: u8| u64::from(v / step);
    let dbg = |v: &dyn std::fmt::Debug| text(&format!("{v:?}"));
    let pressing = hash(&[
        b(i.pressing, 20),
        b(i.engagement, 20),
        b(i.line_height, 25),
        dbg(&i.on_loss),
        dbg(&i.trap),
        dbg(&a.press_zone),
        dbg(&a.painted.press),
        dbg(&a.marking),
        u64::from(a.counter_press_secs > 0),
    ]);
    let passing =
        hash(&[b(i.tempo, 20), b(i.directness, 20), b(i.width, 25), dbg(&i.build_up), dbg(&i.reception), dbg(&i.focus), dbg(&i.patience), dbg(&i.phases)]);
    let sp = &t.set_pieces;
    let set_pieces = hash(&[
        dbg(&sp.routines.iter().map(|r| (&r.name, r.kind, r.delivery)).collect::<Vec<_>>()),
        dbg(&[sp.corner_left, sp.corner_right, sp.free_kick_left, sp.free_kick_right, sp.throw_left, sp.throw_right]),
        dbg(&sp.corner_marking),
    ]);
    [pressing, passing, set_pieces]
}

fn parts(a: &mut Areas) -> [&mut Part; 3] {
    [&mut a.pressing, &mut a.passing, &mut a.set_pieces]
}

/// A change of tactic costs the parts that changed.
pub fn notice(t: &mut Training, tactic: &Tactic) {
    for (p, sig) in parts(&mut t.areas).into_iter().zip(signatures(tactic)) {
        if p.sig == 0 {
            p.sig = sig;
        } else if p.sig != sig {
            p.sig = sig;
            p.value = (p.value * KEEP_ON_CHANGE()).max(FLOOR());
        }
    }
}

/// One day of training.
pub fn daily(t: &mut Training, tactic: Option<&Tactic>, sessions: &[Session], rate: f32) {
    if let Some(tac) = tactic {
        notice(t, tac);
    }
    let count = |want: &[Session]| sessions.iter().filter(|s| want.contains(s)).count() as f32;
    let practice = count(&[Session::MatchPractice]) * PRACTICE_GAIN();
    let gains = [
        count(&[Session::PressingDrills, Session::DefensiveShape]) * SESSION_GAIN(),
        count(&[Session::BuildUpPlay, Session::AttackingShape, Session::AttackingPlay]) * SESSION_GAIN(),
        count(&[Session::SetPieces]) * SESSION_GAIN(),
    ];
    for (p, g) in parts(&mut t.areas).into_iter().zip(gains) {
        p.value = (p.value + (g + practice) * rate).clamp(FLOOR(), 1.0);
    }
}

/// After a competitive match.
pub fn after_match(t: &mut Training) {
    for p in parts(&mut t.areas) {
        p.value = (p.value + MATCH_GAIN()).min(1.0);
    }
}

fn factor(v: f32) -> f32 {
    1.0 - ((FAMILIAR_FROM() - v).max(0.0) / FAMILIAR_FROM().max(0.01)) * PENALTY()
}

/// Match day: a part the players do not know yet costs drilling.
pub fn effects(t: &Training, sheet: &mut TeamSheet) {
    apply(t, &mut sheet.drill);
}

fn apply(t: &Training, d: &mut crate::matchsim::Drill) {
    let a = &t.areas;
    let (press, pass, sp) = (factor(a.pressing.value), factor(a.passing.value), factor(a.set_pieces.value));
    d.pressing *= press;
    d.out_of_possession *= 0.5 + 0.5 * press;
    d.in_possession *= pass;
    d.build_up *= pass;
    d.set_pieces *= sp;
}

/// The four parts for the screens, 0 to 100.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FamiliarityView {
    pub shape: f32,
    pub pressing: f32,
    pub passing: f32,
    pub set_pieces: f32,
}

pub fn view(career: &Career) -> FamiliarityView {
    let t = &career.training;
    let tactic = career.clubs.get(&career.club_id).map(|c| &c.tactic);
    let shape = tactic.map(|c| super::training::team_familiarity(t, &c.formation, c.oop_formation.as_deref())).unwrap_or(1.0);
    // A change made today shows straight away.
    let mut a = t.areas;
    if let Some(tac) = tactic {
        for (p, sig) in parts(&mut a).into_iter().zip(signatures(tac)) {
            if p.sig != 0 && p.sig != sig {
                p.value = (p.value * KEEP_ON_CHANGE()).max(FLOOR());
            }
        }
    }
    let pct = |v: f32| (v * 100.0).round();
    FamiliarityView { shape: pct(shape), pressing: pct(a.pressing.value), passing: pct(a.passing.value), set_pieces: pct(a.set_pieces.value) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tactics::Instructions;

    #[test]
    fn parts_are_learned_and_lost_separately() {
        let mut t = Training::default();
        let mut tac = Tactic::new("4-4-2", Instructions::balanced());
        notice(&mut t, &tac);
        assert_eq!(t.areas.pressing.value, 1.0);
        tac.instructions.pressing = 90;
        tac.instructions.engagement = 90;
        notice(&mut t, &tac);
        assert!(t.areas.pressing.value < 1.0);
        assert_eq!(t.areas.passing.value, 1.0);
        let before = t.areas.pressing.value;
        daily(&mut t, Some(&tac), &[Session::PressingDrills, Session::PressingDrills], 1.0);
        assert!(t.areas.pressing.value > before);
        let mut d = crate::matchsim::Drill::default();
        t.areas.passing.value = 0.3;
        t.areas.set_pieces.value = 1.0;
        apply(&t, &mut d);
        assert!(d.in_possession < 1.0 && d.set_pieces == 1.0);
    }
}
