//! What the Developer Studio shows: every knob with its live value.

use serde::Serialize;

use super::{all, group_info, Knob, Num, GROUPS};

#[derive(Debug, Clone, Serialize)]
pub struct KnobView {
    pub key: String,
    /// Readable name ("Shot willingness", "Tier ability · Tier 2").
    pub label: String,
    /// The name in the code (`SHOT_WILLINGNESS`), for modders and search.
    pub code: String,
    pub group: &'static str,
    pub section: &'static str,
    pub doc: String,
    pub num: Num,
    pub value: f64,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub changed: bool,
    pub affects_match: bool,
    /// Where it is declared (`career/board.rs:31`).
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupView {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub blurb: &'static str,
    pub affects_match: bool,
    pub count: usize,
    pub changed: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Catalogue {
    pub groups: Vec<GroupView>,
    pub knobs: Vec<KnobView>,
    pub total: usize,
    pub changed: usize,
}

/// "SHOT_WILLINGNESS" -> "Shot willingness".
pub fn humanise(name: &str) -> String {
    let words: Vec<String> = name
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| match w {
            "AI" | "GK" | "XG" | "PDS" | "DOF" | "TV" => w.to_string(),
            _ => w.to_ascii_lowercase(),
        })
        .collect();
    let mut s = words.join(" ");
    if let Some(f) = s.get(0..1) {
        s = f.to_ascii_uppercase() + &s[1..];
    }
    s
}

/// Nicer names for knobs whose code name reads badly.
const LABELS: &[(&str, &str)] = &[
    ("physics.k_air", "Air drag"),
    ("physics.k_roll", "Rolling resistance"),
    ("physics.skid", "Skid on bounce"),
    ("engine.max_subs", "Substitutions allowed"),
    ("quick.base_xg", "Base expected goals"),
    ("quick.strength_k", "Strength effect"),
    ("pds.sens.low", "Least sensitive"),
    ("pds.sens.high", "Most sensitive"),
    ("pds.catalyst.base", "Talk lift base"),
    ("pds.catalyst.manager", "Manager's talk weight"),
    ("pds.catalyst.captain", "Captain's weight"),
    ("pds.catalyst.trust", "Trust in the manager"),
    ("pds.reveal.told", "Told by a team-mate"),
    ("pds.reveal.reporter", "Broken by a reporter"),
    ("pds.peak.rating", "Game of his life rating"),
    ("pds.live.rush", "Adrenaline rush chance"),
    ("pds.live.zone", "In the zone chance"),
    ("pds.live.rattle", "Rattled chance"),
    ("pds.live.lapse", "Late concentration lapse"),
    ("teamtalk.opening", "First line discount"),
    ("teamtalk.restless", "Restless below"),
];

fn step_for(k: &Knob) -> f64 {
    if k.num == Num::Whole {
        return 1.0;
    }
    let d = k.default.abs();
    if d == 0.0 {
        return 0.001;
    }
    let mag = d.log10().floor() as i32 - 2;
    10f64.powi(mag.max(-4))
}

pub fn knob_view(k: &Knob) -> KnobView {
    let (min, max) = k.bounds();
    let key = k.key();
    let base = match k.index {
        Some(_) => key.rsplit_once('.').map(|(b, _)| b.to_string()).unwrap_or_else(|| key.clone()),
        None => key.clone(),
    };
    let mut label = LABELS.iter().find(|(kk, _)| *kk == base).map(|(_, l)| l.to_string()).unwrap_or_else(|| humanise(k.name));
    if let Some((i, lab)) = k.index {
        let part = if lab.is_empty() { format!("#{}", i + 1) } else { lab.to_string() };
        label = format!("{label} · {part}");
    }
    let doc = k.doc.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ").replace('`', "");
    let source = k.file.split("src/").last().unwrap_or(k.file).replace('\\', "/");
    KnobView {
        key,
        label,
        code: match k.index {
            Some((i, _)) => format!("{}[{}]", k.name, i),
            None => k.name.to_string(),
        },
        group: k.group,
        section: k.section,
        doc,
        num: k.num,
        value: k.show(k.get()),
        default: k.show(k.default),
        min: k.show(min),
        max: k.show(max),
        step: step_for(k),
        changed: k.changed(),
        affects_match: group_info(k.group).map(|g| g.affects_match).unwrap_or(false),
        source: format!("{}:{}", source, k.line),
    }
}

/// Everything the studio needs in one call.
pub fn catalogue() -> Catalogue {
    let knobs: Vec<KnobView> = all().iter().map(|k| knob_view(k)).collect();
    let groups = GROUPS
        .iter()
        .map(|g| GroupView {
            id: g.id,
            label: g.label,
            icon: g.icon,
            blurb: g.blurb,
            affects_match: g.affects_match,
            count: knobs.iter().filter(|k| k.group == g.id).count(),
            changed: knobs.iter().filter(|k| k.group == g.id && k.changed).count(),
        })
        .collect();
    let changed = knobs.iter().filter(|k| k.changed).count();
    Catalogue { total: knobs.len(), changed, groups, knobs }
}
