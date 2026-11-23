//! Tuning sets and presets: what the studio saves, loads, exports and shares.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{all, knob};

/// Numbers that differ from the defaults, by key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TuningSet {
    #[serde(default)]
    pub values: BTreeMap<String, f64>,
}

impl TuningSet {
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Drops keys the game does not know and values equal to the default,
    /// and clamps the rest into range.
    pub fn cleaned(&self) -> (TuningSet, Vec<String>) {
        let mut values = BTreeMap::new();
        let mut unknown = Vec::new();
        for (key, &v) in &self.values {
            match knob(key) {
                Some(k) => {
                    let (lo, hi) = k.bounds();
                    let mut v = if v.is_finite() { v.clamp(lo, hi) } else { k.default };
                    if k.num == super::Num::Whole {
                        v = v.round();
                    }
                    if v.to_bits() != k.default.to_bits() && k.show(v) != k.show(k.default) {
                        values.insert(key.clone(), v);
                    }
                }
                None => unknown.push(key.clone()),
            }
        }
        (TuningSet { values }, unknown)
    }

    /// The value this set gives a knob (its default when the set leaves it alone).
    pub fn value_of(&self, key: &str) -> Option<f64> {
        self.values.get(key).copied().or_else(|| knob(key).map(|k| k.default))
    }
}

/// A saved, named tuning set: what the studio's preset list and mod files hold.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    /// File format, for future changes.
    #[serde(default = "format_one")]
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    /// Free tags (e.g. "realistic", "arcade", "mod").
    #[serde(default)]
    pub tags: Vec<String>,
    /// Date it was saved (game-agnostic text, e.g. 2026-11-15).
    #[serde(default)]
    pub saved: String,
    #[serde(flatten)]
    pub set: TuningSet,
}

fn format_one() -> u32 {
    1
}

/// One difference between two sets.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Diff {
    pub key: String,
    pub a: f64,
    pub b: f64,
}

/// Every knob where two sets give different values.
pub fn compare(a: &TuningSet, b: &TuningSet) -> Vec<Diff> {
    all()
        .iter()
        .filter_map(|k| {
            let key = k.key();
            let va = a.values.get(&key).copied().unwrap_or(k.default);
            let vb = b.values.get(&key).copied().unwrap_or(k.default);
            (k.show(va) != k.show(vb)).then(|| Diff { key, a: k.show(va), b: k.show(vb) })
        })
        .collect()
}
