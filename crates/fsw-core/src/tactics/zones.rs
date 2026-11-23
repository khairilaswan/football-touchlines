//! Zones the manager paints on the pitch: where to press and which areas to
//! protect. The pitch is cut into a grid in the team's own frame (x from its
//! own goal to the opponent's, y from the left touchline when attacking).
//! Painted press zones replace the fixed "press wide / press centrally"
//! choice; painted protect zones pull the defensive shape towards them.

use serde::{Deserialize, Serialize};

/// Cells along the pitch.
pub const ZONES_X: usize = 6;
/// Cells across the pitch.
pub const ZONES_Y: usize = 5;
pub const CELLS: usize = ZONES_X * ZONES_Y;

crate::knobs! {
    KNOBS in "tactics.zones", group "tactics", section "Painted zones";
    /// Extra players who close down when the ball is in a painted press zone.
    pub PRESS_EXTRA: usize = 1 => [0, 3];
    /// Extra pressing range in a painted press zone, in metres.
    pub PRESS_RANGE: f32 = 10.0 => [0.0, 25.0];
    /// Pressing range outside the painted press zones, as a share of the usual range.
    pub OUTSIDE_RANGE: f32 = 0.7 => [0.2, 1.0];
    /// How far the defensive shape leans across towards the painted protect zones (share of the gap).
    pub PROTECT_PULL_Y: f32 = 0.14 => [0.0, 0.5];
    /// How far the defensive shape leans up or down the pitch towards the painted protect zones.
    pub PROTECT_PULL_X: f32 = 0.06 => [0.0, 0.3];
    /// Marking reach for defenders standing in a protected zone, as a share of the usual.
    pub PROTECT_MARK: f32 = 1.15 => [1.0, 1.6];
}

/// The cell of a point in the team's frame.
pub fn cell(x: f32, y: f32) -> u8 {
    let cx = ((x.clamp(0.0, 0.9999)) * ZONES_X as f32) as usize;
    let cy = ((y.clamp(0.0, 0.9999)) * ZONES_Y as f32) as usize;
    (cy * ZONES_X + cx) as u8
}

/// The centre of a cell.
pub fn centre(c: u8) -> (f32, f32) {
    let c = usize::from(c);
    let (cx, cy) = (c % ZONES_X, c / ZONES_X);
    ((cx as f32 + 0.5) / ZONES_X as f32, (cy as f32 + 0.5) / ZONES_Y as f32)
}

/// Sorted, unique, in range.
pub fn clean(cells: &mut Vec<u8>) {
    cells.retain(|&c| usize::from(c) < CELLS);
    cells.sort_unstable();
    cells.dedup();
}

/// The middle of a set of cells, if any.
pub fn centroid(cells: &[u8]) -> Option<(f32, f32)> {
    if cells.is_empty() {
        return None;
    }
    let n = cells.len() as f32;
    let (sx, sy) = cells.iter().map(|&c| centre(c)).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    Some((sx / n, sy / n))
}

/// Share of painted cells that lie wide (outer columns across the pitch)
/// and in the opponent's half, for the quick model and the screens.
pub fn shape_of(cells: &[u8]) -> (f64, f64) {
    if cells.is_empty() {
        return (0.0, 0.0);
    }
    let n = cells.len() as f64;
    let wide = cells.iter().filter(|&&c| matches!(usize::from(c) / ZONES_X, 0 | 4)).count() as f64 / n;
    let high = cells.iter().filter(|&&c| usize::from(c) % ZONES_X >= ZONES_X / 2).count() as f64 / n;
    (wide, high)
}

/// The painted areas in words.
pub fn describe(cells: &[u8]) -> String {
    if cells.is_empty() {
        return "Nothing painted".into();
    }
    let (wide, high) = shape_of(cells);
    let lane = if wide > 0.65 {
        "on the flanks"
    } else if wide < 0.2 {
        "through the middle"
    } else {
        "across the pitch"
    };
    let depth = if high > 0.65 {
        "in their half"
    } else if high < 0.35 {
        "in our half"
    } else {
        "around halfway"
    };
    format!("{} areas {lane}, {depth}", cells.len())
}

/// Painted zones of a tactic.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Painted {
    /// Press hard when the ball is here.
    pub press: Vec<u8>,
    /// Protect these areas first when defending.
    pub protect: Vec<u8>,
}

impl Painted {
    pub fn is_empty(&self) -> bool {
        self.press.is_empty() && self.protect.is_empty()
    }
    pub(crate) fn clean(&mut self) {
        clean(&mut self.press);
        clean(&mut self.protect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_round_trip() {
        for c in 0..CELLS as u8 {
            let (x, y) = centre(c);
            assert_eq!(cell(x, y), c);
        }
        let mut v = vec![40, 3, 3, 1];
        clean(&mut v);
        assert_eq!(v, vec![1, 3]);
        assert_eq!(centroid(&[]), None);
        assert!(describe(&[5, 11, 17]).contains("3 areas"));
    }
}
